use super::*;
use lightcraft_ui_egui::{LightcraftApp,Services};
pub struct Editor(LightcraftApp);
impl NativeEditor for Editor{
    const WORKSPACE:Workspace=Workspace::Light;
    const NAME:&'static str="lightcraft";
    fn new(_: &Context,dir:&Path)->Self{
        let mut s=lightcraft_engine::Session::new();let path=dir.join("catalog");
        assert!(!path.exists());s.open_library(&path,true).unwrap();
        Self(LightcraftApp::new(s,Services::default()))
    }
    fn raw(&mut self,c:&Context,r:&mut RawInput){self.0.raw_input_hook(c,r);}
    fn logic(&mut self,c:&Context,_:&mut Frame){self.0.logic(c);}
    fn draw(&mut self,u:&mut Ui,_:&mut Frame){self.0.ui(u);}
    fn dirty(&self)->bool{self.0.session.unsaved().is_some()}
    fn verify_fixture(&mut self,_:&Context,dir:&Path){
        let s=&mut self.0.session;
        s.persist().unwrap();s.flush_log().unwrap();assert!(s.unsaved().is_none());
        s.close_library().unwrap();let path=dir.join("catalog");
        assert!(lightcraft_engine::library::is_library(&path));
        s.open_library(&path,false).unwrap();assert!(s.unsaved().is_none());
        s.close_library().unwrap();
    }
    fn shutdown(&mut self){assert!(self.0.shutdown(std::time::Duration::from_secs(30)));}
}
