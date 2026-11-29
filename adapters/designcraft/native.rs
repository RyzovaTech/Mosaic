mod adapter_contract;
use adapter_contract::*;
use designcraft_engine::Session;
use serde_json::{Value,json};
use std::path::Path;
struct DesignAdapter{slot:Slot,native:Session}
impl DesignAdapter{fn new()->Result<Self>{Ok(Self{slot:Slot::new(EngineKind::Design)?,native:Session::new()})}}
impl EngineAdapter for DesignAdapter{
    fn kind(&self)->EngineKind{EngineKind::Design}
    fn capabilities(&self)->&'static [Capability]{PROOF_CAPABILITIES}
    fn commands(&self)->&'static [&'static str]{&["frame.create"]}
    fn create(&mut self,title:&str)->Result<DocumentToken>{
        self.slot.can_admit()?;check_title(title)?;
        let mut s=Session::new();s.execute("file.new",&json!({"pages":1})).map_err(native_error)?;
        self.native=s;self.slot.admit()
    }
    fn open(&mut self,path:&Path)->Result<DocumentToken>{
        self.slot.can_admit()?;let p=native_path(path,"designcraft")?;
        let mut s=Session::new();s.execute("file.open",&json!({"path":p})).map_err(native_error)?;
        self.native=s;self.slot.admit()
    }
    fn save_new(&mut self,d:DocumentToken,path:&Path)->Result<()>{
        self.slot.require(d)?;let p=native_path(path,"designcraft")?;
        if path.symlink_metadata().is_ok(){return Err(AdapterError::InvalidInput);}
        self.native.execute("file.saveAs",&json!({"path":p})).map_err(native_error)?;
        if !path.is_file(){return Err(AdapterError::Native("no native file".into()));}Ok(())
    }
    fn dirty(&self,d:DocumentToken)->Result<bool>{self.slot.require(d)?;Ok(self.native.doc().map_err(native_error)?.is_dirty())}
    fn execute(&mut self,d:DocumentToken,id:&str,params:&str)->Result<String>{
        self.slot.require(d)?;check_command(id,params,self.commands())?;
        let p:Value=serde_json::from_str(params).map_err(native_error)?;
        if !p.is_object(){return Err(AdapterError::InvalidInput);}
        self.native.execute(id,&p).map(|v|v.to_string()).map_err(native_error)
    }
    fn preview(&self,d:DocumentToken)->Result<Preview>{
        self.slot.require(d)?;
        let doc=&self.native.doc().map_err(native_error)?.doc;
        let (si,pi)=doc.page_loc(0).ok_or(AdapterError::Unsupported)?;
        let bounds=doc.spreads[si].pages[pi].bounds();
        let side=bounds.width().max(bounds.height());
        if !side.is_finite()||side<=0.0{return Err(AdapterError::PreviewLimit);}
        let scale=(256.0/side).min(1.0);
        let rendered=designcraft_render::Renderer::new().render_page(doc,&self.native.cache,0,scale,false,&Default::default()).ok_or(AdapterError::Unsupported)?;
        let p=Preview{width:rendered.width,height:rendered.height,encoding:PreviewEncoding::Png,bytes:rendered.to_png()};p.validate()?;Ok(p)
    }
    fn close(&mut self,d:DocumentToken,policy:ClosePolicy)->Result<()>{
        self.slot.check_close(d,self.dirty(d)?,policy)?;
        let i=self.native.active_index().ok_or(AdapterError::MissingDocument)?;
        self.native.close_document(i);self.slot.closed(d)
    }
}
