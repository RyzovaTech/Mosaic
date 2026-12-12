use super::*;
use serde_json::json;
use effectcraft_ui_egui::EffectcraftApp;
pub struct Editor(EffectcraftApp,Option<serde_json::Value>);
impl NativeEditor for Editor{
    const WORKSPACE:Workspace=Workspace::Effects;
    const NAME:&'static str="effectcraft";
    fn new(c: &Context,_:&Path)->Self{
        effectcraft_ui_egui::framework::install(c).expect("original Effects UI runtime");
        EffectcraftApp::install_ime_reset_hooks(c);
        let mut s=effectcraft_engine::Session::default();
        s.execute("comp.new",json!({"name":"Mosaic effects fixture","width":128,"height":96,"frameRate":30,"duration":2})).unwrap();
        Self(EffectcraftApp::new(s),None)
    }
    fn raw(&mut self,c:&Context,r:&mut RawInput){self.0.raw_input_hook(c,r);}
    fn logic(&mut self,c:&Context,f:&mut Frame){self.0.logic(c,f);}
    fn draw(&mut self,u:&mut Ui,f:&mut Frame){self.0.ui(u,f);}
    fn dirty(&self)->bool{self.0.session.is_dirty()}
    fn preview_file_ready(&self)->bool{
        let s=&self.0.session;
        s.render_job.is_none()&&s.track_job.is_none()&&s.mask_job.is_none()
            &&s.warp_job.is_none()&&s.camera_job.is_none()&&s.roto_job.is_none()
            &&s.warp_pending.is_empty()&&s.camera_pending.is_empty()&&s.roto_pending.is_empty()
            &&s.offloaded.is_empty()&&s.tasks.is_empty()
    }
    fn close_saved_container(&mut self,dir:&Path)->bool{
        if !self.preview_file_ready(){return false;}
        let s=&mut self.0.session;
        let Some(active)=s.path.as_deref().map(PathBuf::from)else{return false;};
        let Some(name)=active.file_name().and_then(|n|n.to_str())else{return false;};
        let Ok(path)=file_admission::preview_native_path(Workspace::Effects,dir,name)else{return false;};
        // The original Effects close command does not guard dirty state.
        // Recheck the authoritative native state before invoking it.
        if s.is_dirty()||active!=path||!confirmed_fixture_file(&path){return false;}
        s.execute("file.closeProject",json!({})).is_ok()&&s.path.is_none()&&!s.is_dirty()
    }
    fn verify_fixture(&mut self,_:&Context,dir:&Path){
        let s=&mut self.0.session;
        s.execute("layer.newSolid",json!({"name":"Mosaic hosted solid"})).unwrap();assert!(s.is_dirty());
        let path=dir.join("effect.ecproj");assert!(!path.exists());
        s.execute("file.saveAs",json!({"path":path})).unwrap();assert!(path.is_file());assert!(!s.is_dirty());
        s.execute("file.closeProject",json!({})).unwrap();
        s.execute("file.open",json!({"path":path})).unwrap();assert!(!s.is_dirty());
        s.execute("file.closeProject",json!({})).unwrap();
    }
    fn live_file(&mut self,op:FileOperation,path:&Path)->Result<(),FileFault>{document_service::execute(self,op,path)}
    fn recovery_evidence(&mut self)->Vec<u8>{
        let info=self.0.session.execute("comp.info",json!({})).unwrap();
        assert!(info["layers"].is_array());
        info["layers"].to_string().into_bytes()
    }
    fn draft_copy(&mut self,_:&Context,path:&Path)->Result<(),FileFault>{
        if !self.preview_file_ready()||!NativeEditor::dirty(self){return Err(FileFault::Unsupported);}
        let evidence=self.recovery_evidence();
        let s=&mut self.0.session;
        let prior=s.path.clone();let revision=s.revision;let saved=s.saved_revision;
        let original=std::sync::Arc::clone(&s.services);
        s.services=std::sync::Arc::new(FixtureEffectsWriter{original:std::sync::Arc::clone(&original),target:path.into()});
        let result=s.execute("file.saveCopy",json!({"path":path}));
        s.services=original;
        result.map_err(|_|FileFault::Native)?;
        if s.path!=prior||s.revision!=revision||s.saved_revision!=saved||!s.is_dirty(){return Err(FileFault::NotClean);}
        if self.recovery_evidence()!=evidence{return Err(FileFault::NotClean);}
        Ok(())
    }
    fn gesture(&mut self)->&'static str{
        let Some(expected)=self.1.as_ref()else{return "unsupported";};
        match self.0.session.execute("comp.info",json!({})){
            Ok(info) if &info["layers"]==expected=>"redo",_=>"other",
        }
    }
    fn m1_edit(&mut self){
        let s=&mut self.0.session;s.execute("layer.newSolid",json!({"name":"Mosaic M1 native solid"})).unwrap();
        let info=s.execute("comp.info",json!({})).unwrap();
        assert!(info["layers"].to_string().contains("Mosaic M1 native solid"));self.1=Some(info["layers"].clone());
    }
    fn m1_save(&mut self,_:&Context,path:&Path){
        let s=&mut self.0.session;let prior=s.path.clone();let revision=s.saved_revision;
        let occupied=path.with_file_name("occupied.ecproj");std::fs::write(&occupied,b"existing bytes").unwrap();
        assert!(save_native(s,&occupied).is_err());assert_eq!(std::fs::read(&occupied).unwrap(),b"existing bytes");
        assert!(s.is_dirty());assert_eq!(s.path,prior);assert_eq!(s.saved_revision,revision);
        assert_eq!(s.execute("comp.info",json!({})).unwrap()["layers"],*self.1.as_ref().unwrap());
        save_native(s,path).unwrap();assert!(!s.is_dirty());assert_eq!(s.path.as_deref(),path.to_str());
        println!("MOSAIC_M2_EFFECT_SAVE_ACK_PASS");
    }
    fn m1_open(&mut self,_:&Context,path:&Path){
        let s=&mut self.0.session;assert!(!s.is_dirty());let prior=s.path.clone();let revision=s.revision;
        let invalid=path.with_file_name("invalid.ecproj");std::fs::write(&invalid,b"invalid native effects payload").unwrap();
        assert!(s.execute("file.open",json!({"path":invalid})).is_err());
        assert_eq!(s.path,prior);assert_eq!(s.revision,revision);assert!(!s.is_dirty());
        assert_eq!(s.execute("comp.info",json!({})).unwrap()["layers"],*self.1.as_ref().unwrap());
        // Native decoder validates before replacement; do not close first.
        s.execute("file.open",json!({"path":path})).unwrap();
        let info=s.execute("comp.info",json!({})).unwrap();assert_eq!(info["layers"],*self.1.as_ref().unwrap());
        println!("MOSAIC_M2_NATIVE_OPEN_PRESERVED_PASS effectcraft");
    }
    fn m1_close(&mut self){self.0.session.execute("file.closeProject",json!({})).unwrap();}
    fn shutdown(&mut self){self.0.on_exit();}
}

impl LiveNativeDocument for Editor{
    fn dirty(&self)->bool{NativeEditor::dirty(self)}
    fn save_new(&mut self,path:&Path)->Result<(),FileFault>{
        if !self.preview_file_ready(){return Err(FileFault::Unsupported);}
        let s=&mut self.0.session;
        save_native(s,path).map_err(|_|FileFault::Native)?;
        if s.is_dirty()||s.path.as_deref()!=path.to_str(){return Err(FileFault::NotClean);}
        Ok(())
    }
    fn reopen_saved(&mut self,path:&Path)->Result<(),FileFault>{
        if !self.preview_file_ready(){return Err(FileFault::Unsupported);}
        let s=&mut self.0.session;
        if s.is_dirty(){return Err(FileFault::Dirty);}
        // The original decoder validates the candidate before replacing the
        // current project. Never close the original first.
        s.execute("file.open",json!({"path":path})).map_err(|_|FileFault::Native)?;
        if s.is_dirty()||s.path.as_deref()!=path.to_str(){return Err(FileFault::NotClean);}
        Ok(())
    }
}

struct FixtureEffectsWriter{original:std::sync::Arc<dyn effectcraft_engine::Services>,target:PathBuf}
impl effectcraft_engine::Services for FixtureEffectsWriter{
    fn read_file(&self,path:&str)->std::io::Result<Vec<u8>>{self.original.read_file(path)}
    fn read_file_bounded(&self,path:&str,max:u64)->std::io::Result<Vec<u8>>{self.original.read_file_bounded(path,max)}
    fn write_file(&self,path:&str,bytes:&[u8])->std::io::Result<()>{
        if Path::new(path)!=self.target{return Err(std::io::Error::other("unexpected fixture save target"));}
        publish_fixture_bytes(Workspace::Effects,&self.target,bytes)
    }
}
fn save_native(s:&mut effectcraft_engine::Session,path:&Path)->effectcraft_engine::Result<serde_json::Value>{
    let original=std::sync::Arc::clone(&s.services);
    s.services=std::sync::Arc::new(FixtureEffectsWriter{original:std::sync::Arc::clone(&original),target:path.into()});
    let result=s.execute("file.saveAs",json!({"path":path}));
    s.services=original;result
}
