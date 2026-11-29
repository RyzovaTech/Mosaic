mod adapter_contract;
use adapter_contract::*;
use effectcraft_engine::Session;
use serde_json::{Value,json};
use std::path::Path;
struct EffectsAdapter{slot:Slot,native:Session}
impl EffectsAdapter{fn new()->Result<Self>{Ok(Self{slot:Slot::new(EngineKind::Effects)?,native:Session::default()})}}
impl EngineAdapter for EffectsAdapter{
    fn kind(&self)->EngineKind{EngineKind::Effects}
    fn capabilities(&self)->&'static [Capability]{PROOF_CAPABILITIES}
    fn commands(&self)->&'static [&'static str]{&["layer.newSolid"]}
    fn create(&mut self,title:&str)->Result<DocumentToken>{
        self.slot.can_admit()?;check_title(title)?;
        let mut s=Session::default();
        s.execute("comp.new",json!({"name":title,"width":128,"height":96,"frameRate":30,"duration":2})).map_err(native_error)?;
        self.native=s;self.slot.admit()
    }
    fn open(&mut self,path:&Path)->Result<DocumentToken>{
        self.slot.can_admit()?;let p=native_path(path,"ecproj")?;
        let mut s=Session::default();s.execute("file.open",json!({"path":p})).map_err(native_error)?;
        self.native=s;self.slot.admit()
    }
    fn save_new(&mut self,d:DocumentToken,path:&Path)->Result<()>{
        self.slot.require(d)?;let p=native_path(path,"ecproj")?;
        if path.symlink_metadata().is_ok(){return Err(AdapterError::InvalidInput);}
        self.native.execute("file.saveAs",json!({"path":p})).map_err(native_error)?;
        if !path.is_file(){return Err(AdapterError::Native("no native file".into()));}Ok(())
    }
    fn dirty(&self,d:DocumentToken)->Result<bool>{self.slot.require(d)?;Ok(self.native.is_dirty())}
    fn execute(&mut self,d:DocumentToken,id:&str,params:&str)->Result<String>{
        self.slot.require(d)?;check_command(id,params,self.commands())?;
        let p:Value=serde_json::from_str(params).map_err(native_error)?;
        if !p.is_object(){return Err(AdapterError::InvalidInput);}
        self.native.execute(id,p).map(|v|v.to_string()).map_err(native_error)
    }
    fn preview(&self,d:DocumentToken)->Result<Preview>{
        self.slot.require(d)?;
        let c=self.native.active_comp_id().ok_or(AdapterError::Unsupported)?;
        let (width,height,bytes)=self.native.render_rgba8(c,self.native.time(),256).map_err(native_error)?;
        let p=Preview{width,height,encoding:PreviewEncoding::Rgba8,bytes};p.validate()?;Ok(p)
    }
    fn close(&mut self,d:DocumentToken,policy:ClosePolicy)->Result<()>{
        self.slot.check_close(d,self.dirty(d)?,policy)?;
        self.native.execute("file.closeProject",json!({})).map_err(native_error)?;
        self.slot.closed(d)
    }
}
