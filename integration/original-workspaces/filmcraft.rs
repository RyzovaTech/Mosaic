use super::*;
use serde_json::json;
use filmcraft_ui_egui::FilmcraftApp;
pub struct Editor(FilmcraftApp);
impl NativeEditor for Editor{
    const WORKSPACE:Workspace=Workspace::Film;
    const NAME:&'static str="filmcraft";
    fn new(c: &Context,_:&Path)->Self{
        filmcraft_ui_egui::framework::install(c,"mosaic-film-proof").expect("original Film UI runtime");
        filmcraft_ui_egui::install_ime_reset_callbacks(c);
        let mut s=filmcraft_engine::Session::default();
        s.execute("file.newProject",json!({"name":"Mosaic film fixture"})).unwrap();
        s.execute("file.newSequence",json!({"name":"Native sequence"})).unwrap();
        Self(FilmcraftApp::new(s))
    }
    fn raw(&mut self,c:&Context,r:&mut RawInput){self.0.raw_input_hook(c,r);}
    fn logic(&mut self,c:&Context,f:&mut Frame){self.0.logic(c,f);}
    fn draw(&mut self,u:&mut Ui,f:&mut Frame){self.0.ui(u,f);}
    fn dirty(&self)->bool{self.0.session.is_dirty()}
    fn verify_fixture(&mut self,_:&Context,dir:&Path){
        let s=&mut self.0.session;
        s.execute("markers.add",json!({"frame":0,"name":"Mosaic hosted marker"})).unwrap();assert!(s.is_dirty());
        let path=dir.join("film.fcproj");assert!(!path.exists());
        s.execute("file.saveAs",json!({"path":path})).unwrap();assert!(path.is_file());assert!(!s.is_dirty());
        s.execute("file.closeProject",json!({"force":false})).unwrap();
        s.execute("file.open",json!({"path":path})).unwrap();
        let info=s.execute("sequence.inspect",json!({})).unwrap();assert!(info.to_string().contains("Mosaic hosted marker"));
        s.execute("file.closeProject",json!({"force":false})).unwrap();
    }
    fn shutdown(&mut self){self.0.on_exit();}
}
