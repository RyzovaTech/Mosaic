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
        self.0.session.execute("file.saveAs",json!({"path":path})).unwrap();
    }
    fn m1_open(&mut self,_:&Context,path:&Path){
        let s=&mut self.0.session;s.execute("file.closeProject",json!({})).unwrap();s.execute("file.open",json!({"path":path})).unwrap();
        let info=s.execute("comp.info",json!({})).unwrap();assert_eq!(info["layers"],*self.1.as_ref().unwrap());
    }
    fn m1_close(&mut self){self.0.session.execute("file.closeProject",json!({})).unwrap();}
    fn shutdown(&mut self){self.0.on_exit();}
}
