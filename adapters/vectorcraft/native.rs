mod adapter_contract;
use adapter_contract::*;
use vectorcraft_engine::Session;
use serde_json::{Value,json};
use std::{cell::RefCell,path::Path};

struct VectorAdapter { slot:Slot, native:RefCell<Session> }
impl VectorAdapter { fn new()->Result<Self>{Ok(Self{slot:Slot::new(EngineKind::Vector)?,native:RefCell::new(Session::new())})} }
impl EngineAdapter for VectorAdapter {
    fn kind(&self)->EngineKind{EngineKind::Vector}
    fn capabilities(&self)->&'static [Capability]{PROOF_CAPABILITIES}
    fn commands(&self)->&'static [&'static str]{&["shape.rectangle","shape.ellipse"]}
    fn create(&mut self,title:&str)->Result<DocumentToken>{
        self.slot.can_admit()?;check_title(title)?;
        let mut s=Session::new();
        s.execute("file.new",&json!({"name":title,"width":128,"height":96})).map_err(native_error)?;
        self.native=RefCell::new(s);self.slot.admit()
    }
    fn open(&mut self,path:&Path)->Result<DocumentToken>{
        self.slot.can_admit()?;let p=native_path(path,"vectorcraft")?;
        let mut s=Session::new();s.execute("document.open",&json!({"path":p})).map_err(native_error)?;
        self.native=RefCell::new(s);self.slot.admit()
    }
    fn save_new(&mut self,d:DocumentToken,path:&Path)->Result<()>{
        self.slot.require(d)?;let p=native_path(path,"vectorcraft")?;
        if path.symlink_metadata().is_ok(){return Err(AdapterError::InvalidInput);}
        self.native.get_mut().execute("document.save",&json!({"path":p})).map_err(native_error)?;
        if !path.is_file(){return Err(AdapterError::Native("no native file".into()));}Ok(())
    }
    fn dirty(&self,d:DocumentToken)->Result<bool>{
        self.slot.require(d)?;Ok(self.native.borrow().doc().map_err(native_error)?.is_dirty())
    }
    fn execute(&mut self,d:DocumentToken,id:&str,params:&str)->Result<String>{
        self.slot.require(d)?;check_command(id,params,self.commands())?;
        let p:Value=serde_json::from_str(params).map_err(native_error)?;
        if !p.is_object(){return Err(AdapterError::InvalidInput);}
        self.native.get_mut().execute(id,&p).map(|v|v.to_string()).map_err(native_error)
    }
    fn preview(&self,d:DocumentToken)->Result<Preview>{
        self.slot.require(d)?;
        let mut s=self.native.borrow_mut();
        let r=s.execute("document.serialize",&json!({"format":"png","scale":0.25})).map_err(native_error)?;
        let text=r["dataBase64"].as_str().ok_or(AdapterError::InvalidInput)?;
        if text.len()>MAX_PREVIEW_BYTES*4/3+4{return Err(AdapterError::PreviewLimit);}
        let bytes=vectorcraft_format::base64_decode(text).ok_or(AdapterError::InvalidInput)?;
        if bytes.len()<24||&bytes[12..16]!=b"IHDR"{return Err(AdapterError::InvalidInput);}
        let width=u32::from_be_bytes(bytes[16..20].try_into().map_err(|_|AdapterError::InvalidInput)?);
        let height=u32::from_be_bytes(bytes[20..24].try_into().map_err(|_|AdapterError::InvalidInput)?);
        let p=Preview{width,height,encoding:PreviewEncoding::Png,bytes};p.validate()?;Ok(p)
    }
    fn close(&mut self,d:DocumentToken,policy:ClosePolicy)->Result<()>{
        self.slot.check_close(d,self.dirty(d)?,policy)?;
        self.native.get_mut().execute("file.close",&json!({})).map_err(native_error)?;
        self.slot.closed(d)
    }
}
