mod adapter_contract;
use adapter_contract::*;
use filmcraft_engine::Session;
use serde_json::json;
use std::path::Path;

struct FilmAdapter { slot: Slot, native: Session }
impl FilmAdapter {
    fn new() -> Result<Self> { Ok(Self { slot: Slot::new(EngineKind::Film)?, native: Session::default() }) }
}
impl EngineAdapter for FilmAdapter {
    fn kind(&self) -> EngineKind { EngineKind::Film }
    fn capabilities(&self) -> &'static [Capability] { PROOF_CAPABILITIES }
    fn commands(&self) -> &'static [&'static str] { &["markers.add", "sequence.inspect"] }
    fn create(&mut self, title: &str) -> Result<DocumentToken> {
        self.slot.can_admit()?; check_title(title)?;
        let mut candidate = Session::default();
        candidate.execute("file.newProject", json!({"name":title})).map_err(native_error)?;
        candidate.execute("file.newSequence", json!({"name":"Mosaic sequence"})).map_err(native_error)?;
        self.native = candidate; self.slot.admit()
    }
    fn open(&mut self, path: &Path) -> Result<DocumentToken> {
        self.slot.can_admit()?;
        let name = native_path(path,"fcproj")?;
        let mut candidate = Session::default();
        candidate.execute("file.open",json!({"path":name})).map_err(native_error)?;
        self.native = candidate; self.slot.admit()
    }
    fn save_new(&mut self, doc: DocumentToken, path: &Path) -> Result<()> {
        self.slot.require(doc)?;
        let name = native_path(path,"fcproj")?;
        if path.symlink_metadata().is_ok() { return Err(AdapterError::InvalidInput); }
        self.native.execute("file.saveAs",json!({"path":name})).map_err(native_error)?;
        if !path.is_file() { return Err(AdapterError::Native("native save produced no file".into())); }
        Ok(())
    }
    fn dirty(&self, doc: DocumentToken) -> Result<bool> { self.slot.require(doc)?; Ok(self.native.is_dirty()) }
    fn execute(&mut self, doc: DocumentToken, id: &str, params: &str) -> Result<String> {
        self.slot.require(doc)?; check_command(id,params,self.commands())?;
        let value: serde_json::Value=serde_json::from_str(params).map_err(native_error)?;
        if !value.is_object() { return Err(AdapterError::InvalidInput); }
        self.native.execute(id,value).map(|v|v.to_string()).map_err(native_error)
    }
    fn preview(&self, doc: DocumentToken) -> Result<Preview> {
        self.slot.require(doc)?;
        let s=self.native.active_sequence().ok_or(AdapterError::Unsupported)?;
        let longest=s.settings.width.max(s.settings.height);
        if longest==0 { return Err(AdapterError::PreviewLimit); }
        let scale=(256.0/longest as f32).min(1.0);
        let image=self.native.render_program(scale).ok_or(AdapterError::Unsupported)?;
        let width=u32::try_from(image.w).map_err(native_error)?;
        let height=u32::try_from(image.h).map_err(native_error)?;
        checked_pixels(width,height)?;
        let p=Preview{width,height,encoding:PreviewEncoding::Rgba8,bytes:image.to_rgba8()};
        p.validate()?; Ok(p)
    }
    fn close(&mut self, doc: DocumentToken, policy: ClosePolicy) -> Result<()> {
        self.slot.check_close(doc,self.dirty(doc)?,policy)?;
        self.native.execute("file.closeProject",json!({"force":policy==ClosePolicy::Discard})).map_err(native_error)?;
        self.slot.closed(doc)
    }
}

#[test]
fn native_film_adapter_roundtrip() {
    let mut a=FilmAdapter::new().unwrap();
    assert_eq!(a.kind(),EngineKind::Film);
    assert!(a.capabilities().contains(&Capability::Preview));
    let d=a.create("Mosaic film").unwrap();
    a.execute(d,"markers.add",r#"{"frame":0,"name":"Mosaic marker"}"#).unwrap();
    assert!(a.dirty(d).unwrap());
    assert_eq!(a.close(d,ClosePolicy::RefuseDirty),Err(AdapterError::DirtyDocument));
    assert_eq!(a.execute(d,"file.open","{}"),Err(AdapterError::Unsupported));
    let p=a.preview(d).unwrap();
    assert!(p.width<=256 && p.height<=256);
    let dir=tempfile::tempdir().unwrap();
    let path=dir.path().join("film.fcproj");
    a.save_new(d,&path).unwrap();
    assert!(!a.dirty(d).unwrap());
    assert_eq!(a.save_new(d,&path),Err(AdapterError::InvalidInput));
    a.close(d,ClosePolicy::RefuseDirty).unwrap();
    let next=a.open(&path).unwrap();
    assert_ne!(d,next);
    assert_eq!(a.dirty(d),Err(AdapterError::StaleDocument));
    let info:serde_json::Value=serde_json::from_str(&a.execute(next,"sequence.inspect","{}").unwrap()).unwrap();
    assert_eq!(info["markers"][0]["name"],"Mosaic marker");
    let reopened=a.preview(next).unwrap();
    assert_eq!((p.width,p.height,p.bytes),(reopened.width,reopened.height,reopened.bytes));
    a.close(next,ClosePolicy::RefuseDirty).unwrap();
}
