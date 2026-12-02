use super::*;
use serde_json::json;
use designcraft_ui_egui::{DesignApp,Services};
pub struct Editor(DesignApp);
impl NativeEditor for Editor{
    const WORKSPACE:Workspace=Workspace::Design;
    const NAME:&'static str="designcraft";
    fn new(_: &Context,_:&Path)->Self{
        let mut s=designcraft_engine::Session::new();
        s.execute("file.new",&json!({"pages":1})).unwrap();
        Self(DesignApp::new(s,Services::default()))
    }
    fn raw(&mut self,c:&Context,r:&mut RawInput){self.0.raw_input_hook(c,r);}
    fn logic(&mut self,c:&Context,_:&mut Frame){self.0.logic(c);}
    fn draw(&mut self,u:&mut Ui,_:&mut Frame){self.0.ui(u);}
    fn dirty(&self)->bool{self.0.session.documents().iter().any(|d|d.is_dirty())}
    fn verify_fixture(&mut self,_:&Context,dir:&Path){
        let s=&mut self.0.session;
        s.execute("frame.create",&json!({"rect":[0,0,100,100],"content":"text","text":"Mosaic hosted frame","caret":false})).unwrap();
        assert!(s.doc().unwrap().is_dirty());
        let path=dir.join("design.designcraft");assert!(!path.exists());
        s.execute("file.saveAs",&json!({"path":path})).unwrap();assert!(path.is_file());assert!(!s.doc().unwrap().is_dirty());
        let i=s.active_index().unwrap();s.close_document(i);
        s.execute("file.open",&json!({"path":path})).unwrap();assert!(!s.doc().unwrap().is_dirty());
        let i=s.active_index().unwrap();s.close_document(i);
    }
    fn shutdown(&mut self){assert!(self.0.session.documents().is_empty());}
}
