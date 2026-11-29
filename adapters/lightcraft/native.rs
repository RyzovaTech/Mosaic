mod adapter_contract;
use adapter_contract::*;
use lightcraft_engine::Session;
use serde_json::{Value,json};
use std::path::Path;
// Catalogs persist in place. Never pretend a catalog directory is a SaveAs file.
struct LightAdapter{slot:Slot,native:Session,pending:bool}
impl LightAdapter{
    fn new()->Result<Self>{Ok(Self{slot:Slot::new(EngineKind::Light)?,native:Session::new(),pending:false})}
    fn flush(&mut self)->Result<()>{
        self.native.persist().map_err(native_error)?;
        self.native.flush_log().map_err(native_error)?;
        if self.native.unsaved().is_some(){return Err(AdapterError::Native("catalog has unsaved changes".into()));}
        self.pending=false;Ok(())
    }
}
impl EngineAdapter for LightAdapter{
    fn kind(&self)->EngineKind{EngineKind::Light}
    fn capabilities(&self)->&'static [Capability]{&[Capability::OpenNative,Capability::Close,Capability::DirtyState,Capability::Command]}
    fn commands(&self)->&'static [&'static str]{&["photo.rate","catalog.inspectRating","catalog.flush"]}
    fn create(&mut self,_:&str)->Result<DocumentToken>{Err(AdapterError::Unsupported)}
    fn open(&mut self,path:&Path)->Result<DocumentToken>{
        self.slot.can_admit()?;
        if !path.is_absolute()||!path.is_dir()||!lightcraft_engine::library::is_library(path){return Err(AdapterError::InvalidInput);}
        let mut s=Session::new();s.open_library(path,false).map_err(native_error)?;
        self.native=s;self.pending=false;self.slot.admit()
    }
    fn save_new(&mut self,_:DocumentToken,_:&Path)->Result<()>{Err(AdapterError::Unsupported)}
    fn dirty(&self,d:DocumentToken)->Result<bool>{self.slot.require(d)?;Ok(self.pending||self.native.unsaved().is_some())}
    fn execute(&mut self,d:DocumentToken,id:&str,params:&str)->Result<String>{
        self.slot.require(d)?;check_command(id,params,self.commands())?;
        let p:Value=serde_json::from_str(params).map_err(native_error)?;
        match id{
            "photo.rate"=>{
                let rating=p.get("rating").and_then(Value::as_u64).filter(|n|*n<=5).ok_or(AdapterError::InvalidInput)?;
                if p!=json!({"rating":rating}){return Err(AdapterError::InvalidInput);}
                if self.native.active().is_none(){return Err(AdapterError::Unsupported);}
                self.pending=true;
                let r=self.native.execute(id,&p).map_err(native_error)?;
                self.flush()?;Ok(r.to_string())
            }
            "catalog.flush"=>{if p!=json!({}){return Err(AdapterError::InvalidInput);}self.flush()?;Ok("{}".into())}
            "catalog.inspectRating"=>{
                if p!=json!({}){return Err(AdapterError::InvalidInput);}
                let id=self.native.active().ok_or(AdapterError::Unsupported)?;
                let photo=self.native.catalog.photo(id).ok_or(AdapterError::MissingDocument)?;
                Ok(json!({"rating":photo.rating}).to_string())
            }
            _=>Err(AdapterError::Unsupported)
        }
    }
    fn preview(&self,_:DocumentToken)->Result<Preview>{Err(AdapterError::Unsupported)}
    fn close(&mut self,d:DocumentToken,_:ClosePolicy)->Result<()>{
        self.slot.require(d)?;
        // Catalog edits may already be durable; discard is not a rollback operation.
        if self.dirty(d)?{return Err(AdapterError::DirtyDocument);}
        self.native.close_library().map_err(native_error)?;
        self.native=Session::new();self.slot.closed(d)
    }
}
// CI fixture only. Called by the build harness, never by an IPC operation.
fn seed_test_catalog(path:&Path)->Result<()>{
    if !path.is_absolute()||path.exists(){return Err(AdapterError::InvalidInput);}
    let mut s=Session::new();
    s.open_library(path,true).map_err(native_error)?;
    s.persist().map_err(native_error)?;s.flush_log().map_err(native_error)?;
    s.close_library().map_err(native_error)?;Ok(())
}
