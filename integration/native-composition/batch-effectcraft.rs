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
    fn close_saved_container(&mut self,dir:&Path)->bool{
        let s=&mut self.0.session;let path=dir.join("selected.ecproj");
        // The original Effects close command does not guard dirty state.
        // Recheck the authoritative native state before invoking it.
        if s.is_dirty()||s.path.as_deref()!=path.to_str()||!confirmed_fixture_file(&path)
            ||s.render_job.is_some()||s.track_job.is_some()||s.mask_job.is_some()
            ||s.warp_job.is_some()||s.camera_job.is_some()||s.roto_job.is_some()
            ||!s.warp_pending.is_empty()||!s.camera_pending.is_empty()||!s.roto_pending.is_empty()
            ||!s.offloaded.is_empty()||!s.tasks.is_empty(){return false;}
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
