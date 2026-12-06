use super::*;
use serde_json::json;
use vectorcraft_ui_egui::{VectorcraftApp,Services};
use craft::ui::{InstallSpec,shell::embed};
use craft::host::target::{Backend,ShellInfo};
use craft::window::system::SystemWindows;
use std::sync::Arc;
pub struct Editor(VectorcraftApp,Option<serde_json::Value>);
impl NativeEditor for Editor{
    const WORKSPACE:Workspace=Workspace::Vector;
    const NAME:&'static str="vectorcraft";
    fn new(c: &Context,_:&Path)->Self{
        let spec=InstallSpec::new(ShellInfo::default().backend(Backend::from_env()),Arc::new(SystemWindows)).app_id("mosaic-vector-proof");
        embed::install(c,spec,&vectorcraft_ui_egui::ui_fonts()).expect("original Vector UI runtime");
        let mut s=vectorcraft_engine::Session::new();
        s.execute("file.new",&json!({"name":"Mosaic vector fixture","width":128,"height":96})).unwrap();
        Self(VectorcraftApp::new(s,Services::default()),None)
    }
    fn raw(&mut self,c:&Context,r:&mut RawInput){self.0.raw_input(c,r);embed::before_input(c,|out|self.0.frame_input(out));}
    fn logic(&mut self,c:&Context,_:&mut Frame){self.0.tick(c);}
    fn draw(&mut self,u:&mut Ui,f:&mut Frame){embed::before_ui(u.ctx(),f);self.0.ui(u);}
    fn dirty(&self)->bool{self.0.session.documents().iter().any(|d|d.is_dirty())}
    fn verify_fixture(&mut self,_:&Context,dir:&Path){
        let s=&mut self.0.session;
        s.execute("shape.rectangle",&json!({"x":10,"y":10,"width":50,"height":40})).unwrap();
        assert!(s.doc().unwrap().is_dirty());
        let before=s.execute("document.serialize",&json!({"format":"png","scale":0.25})).unwrap();
        let path=dir.join("vector.vectorcraft");assert!(!path.exists());
        s.execute("document.save",&json!({"path":path})).unwrap();assert!(path.is_file());assert!(!s.doc().unwrap().is_dirty());
        s.execute("file.close",&json!({})).unwrap();
        s.execute("document.open",&json!({"path":path})).unwrap();
        assert_eq!(s.execute("document.serialize",&json!({"format":"png","scale":0.25})).unwrap(),before);
        s.execute("file.close",&json!({})).unwrap();
    }
    fn m1_edit(&mut self){
        let s=&mut self.0.session;
        s.execute("shape.rectangle",&json!({"x":10,"y":10,"width":50,"height":40})).unwrap();
        assert!(s.doc().unwrap().is_dirty());
        self.1=Some(s.execute("document.serialize",&json!({"format":"png","scale":0.25})).unwrap());
    }
    fn m1_save(&mut self,_:&Context,path:&Path){
        let s=&mut self.0.session;
        s.execute("document.save",&json!({"path":path})).unwrap();
        assert_eq!(s.execute("document.serialize",&json!({"format":"png","scale":0.25})).unwrap(),*self.1.as_ref().unwrap());
    }
    fn m1_open(&mut self,_:&Context,path:&Path){
        let s=&mut self.0.session;s.execute("file.close",&json!({})).unwrap();
        s.execute("document.open",&json!({"path":path})).unwrap();
        assert_eq!(s.execute("document.serialize",&json!({"format":"png","scale":0.25})).unwrap(),*self.1.as_ref().unwrap());
    }
    fn m1_close(&mut self){self.0.session.execute("file.close",&json!({})).unwrap();assert!(self.0.session.documents().is_empty());}
    fn shutdown(&mut self){let _=self.0.close_decision();}
}
