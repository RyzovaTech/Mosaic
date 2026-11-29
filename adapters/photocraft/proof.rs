mod adapter_contract;
use adapter_contract::*;
use photocraft_engine::Session;
use serde_json::json;
use std::path::Path;

struct PhotoAdapter { slot: Slot, native: Session }
impl PhotoAdapter {
    fn new() -> Result<Self> { Ok(Self { slot: Slot::new(EngineKind::Photo)?, native: Session::new() }) }
}
impl EngineAdapter for PhotoAdapter {
    fn kind(&self) -> EngineKind { EngineKind::Photo }
    fn capabilities(&self) -> &'static [Capability] { PROOF_CAPABILITIES }
    fn commands(&self) -> &'static [&'static str] { &["layer.new.layer", "edit.fill"] }
    fn create(&mut self, title: &str) -> Result<DocumentToken> {
        self.slot.can_admit()?; check_title(title)?;
        let mut candidate = Session::new();
        candidate.execute("file.new", json!({"name":title,"width":32,"height":24})).map_err(native_error)?;
        self.native = candidate; self.slot.admit()
    }
    fn open(&mut self, path: &Path) -> Result<DocumentToken> {
        self.slot.can_admit()?;
        let name = native_path(path, "pcraft")?;
        let bytes = std::fs::read(path).map_err(native_error)?;
        let mut candidate = Session::new();
        photocraft_engine::file_cmds::open_bytes_as(&mut candidate, name, &bytes, None, Some(name.to_owned())).map_err(native_error)?;
        self.native = candidate; self.slot.admit()
    }
    fn save_new(&mut self, doc: DocumentToken, path: &Path) -> Result<()> {
        self.slot.require(doc)?;
        let name = native_path(path, "pcraft")?;
        if path.symlink_metadata().is_ok() { return Err(AdapterError::InvalidInput); }
        self.native.execute("file.saveACopy", json!({"path":name})).map_err(native_error)?;
        if !path.is_file() { return Err(AdapterError::Native("native save produced no file".into())); }
        self.native.saved_to(name.to_owned());
        Ok(())
    }
    fn dirty(&self, doc: DocumentToken) -> Result<bool> {
        self.slot.require(doc)?;
        Ok(self.native.active().ok_or(AdapterError::MissingDocument)?.is_dirty())
    }
    fn execute(&mut self, doc: DocumentToken, id: &str, params: &str) -> Result<String> {
        self.slot.require(doc)?; check_command(id, params, self.commands())?;
        let value: serde_json::Value = serde_json::from_str(params).map_err(native_error)?;
        if !value.is_object() { return Err(AdapterError::InvalidInput); }
        self.native.execute(id, value).map(|v| v.to_string()).map_err(native_error)
    }
    fn preview(&self, doc: DocumentToken) -> Result<Preview> {
        self.slot.require(doc)?;
        let state = self.native.active().ok_or(AdapterError::MissingDocument)?;
        let (width,height) = (state.doc.size.width, state.doc.size.height);
        checked_pixels(width,height)?;
        let bytes = photocraft_io::export(&state.doc, "preview.png", &Default::default()).map_err(native_error)?.bytes;
        let p = Preview { width, height, encoding: PreviewEncoding::Png, bytes };
        p.validate()?; Ok(p)
    }
    fn close(&mut self, doc: DocumentToken, policy: ClosePolicy) -> Result<()> {
        self.slot.check_close(doc, self.dirty(doc)?, policy)?;
        self.native.execute("file.close", json!({})).map_err(native_error)?;
        self.slot.closed(doc)
    }
}

#[test]
fn native_photo_adapter_roundtrip() {
    let mut a = PhotoAdapter::new().unwrap();
    assert_eq!(a.kind(), EngineKind::Photo);
    assert!(a.capabilities().contains(&Capability::Preview));
    let d = a.create("Mosaic photo").unwrap();
    assert_eq!(a.create("another"), Err(AdapterError::Busy));
    let before = a.preview(d).unwrap();
    a.execute(d,"layer.new.layer",r#"{"name":"Mosaic layer"}"#).unwrap();
    a.execute(d,"edit.fill",r##"{"color":"#336699"}"##).unwrap();
    let after = a.preview(d).unwrap();
    assert_eq!((after.width,after.height),(32,24));
    assert_ne!(photocraft_codecs::decode(&before.bytes).unwrap().data(),photocraft_codecs::decode(&after.bytes).unwrap().data());
    assert_eq!(a.execute(d,"file.close","{}"),Err(AdapterError::Unsupported));
    assert!(a.dirty(d).unwrap());
    assert_eq!(a.close(d,ClosePolicy::RefuseDirty),Err(AdapterError::DirtyDocument));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("photo.pcraft");
    a.save_new(d,&path).unwrap();
    assert!(!a.dirty(d).unwrap());
    assert_eq!(a.save_new(d,&path),Err(AdapterError::InvalidInput));
    a.close(d,ClosePolicy::RefuseDirty).unwrap();
    let next = a.open(&path).unwrap();
    assert_ne!(d,next);
    assert_eq!(a.dirty(d),Err(AdapterError::StaleDocument));
    let reopened = a.preview(next).unwrap();
    assert_eq!(photocraft_codecs::decode(&after.bytes).unwrap().data(),photocraft_codecs::decode(&reopened.bytes).unwrap().data());
    assert!(a.native.active().unwrap().doc.walk().iter().any(|(_,_,l)|l.name=="Mosaic layer"));
    a.close(next,ClosePolicy::RefuseDirty).unwrap();
}

#[path = "adapter_contract/bridge.rs"]
mod bridge;
use adapter_contract as adapter;

#[test]
fn native_bridge_wire_roundtrip(){
    use bridge::{Bridge,Operation,Payload,Fault,FilePurpose,Request,VERSION,wire};
    let mut b=Bridge::new().unwrap();
    let engine=EngineKind::Photo;
    b.attach(Box::new(PhotoAdapter::new().unwrap())).unwrap();
    let mut id=0;
    let mut send=|b:&mut Bridge,operation:Operation|{
        id+=1;
        let req=Request{version:VERSION,session:b.session(),id,engine,operation};
        let reply=wire::decode_reply(&wire::exchange(b,&wire::encode_request(&req).unwrap()).unwrap()).unwrap();
        assert_eq!(reply.id,id);assert_eq!(reply.session,b.session());reply.result
    };
    assert!(matches!(send(&mut b,Operation::Discover),Ok(Payload::Discovery{..})));
    let d=match send(&mut b,Operation::Create{title:"Mosaic bridge".into()}).unwrap(){Payload::Document(d)=>d,_=>panic!("document")};
    send(&mut b,Operation::Command{document:d,id:"layer.new.layer".into(),params:r##"{"name":"Bridge layer"}"##.into()}).unwrap();
    send(&mut b,Operation::Command{document:d,id:"edit.fill".into(),params:r##"{"color":"#336699"}"##.into()}).unwrap();
    assert!(matches!(send(&mut b,Operation::Dirty{document:d}),Ok(Payload::Dirty(true))));
    assert!(matches!(send(&mut b,Operation::Close{document:d,policy:ClosePolicy::RefuseDirty}),Err(Fault::DirtyDocument)));
    let preview=match send(&mut b,Operation::Preview{document:d}).unwrap(){Payload::Preview(p)=>p,_=>panic!("preview")};
    let dir=tempfile::tempdir().unwrap();let path=dir.path().join("bridge.pcraft");
    let grant=b.grant(engine,FilePurpose::SaveNew,path.clone()).unwrap();
    send(&mut b,Operation::SaveNew{document:d,grant}).unwrap();
    assert!(matches!(send(&mut b,Operation::SaveNew{document:d,grant}),Err(Fault::InvalidGrant)));
    send(&mut b,Operation::Close{document:d,policy:ClosePolicy::RefuseDirty}).unwrap();
    let grant=b.grant(engine,FilePurpose::Open,path).unwrap();
    let n=match send(&mut b,Operation::Open{grant}).unwrap(){Payload::Document(d)=>d,_=>panic!("document")};
    assert_ne!(d,n);
    assert!(matches!(send(&mut b,Operation::Preview{document:d}),Err(Fault::StaleDocument)));
    let reopened=match send(&mut b,Operation::Preview{document:n}).unwrap(){Payload::Preview(p)=>p,_=>panic!("preview")};
    assert_eq!((preview.width,preview.height,preview.encoding),(reopened.width,reopened.height,reopened.encoding));
    assert_eq!(photocraft_codecs::decode(&preview.bytes).unwrap().data(),photocraft_codecs::decode(&reopened.bytes).unwrap().data());
    send(&mut b,Operation::Close{document:n,policy:ClosePolicy::RefuseDirty}).unwrap();
    b.detach(engine).unwrap();
}
