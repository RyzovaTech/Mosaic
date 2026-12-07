use super::*;
use serde_json::json;
use designcraft_ui_egui::{DesignApp,Services};
pub struct Editor(DesignApp,Option<serde_json::Value>);
impl NativeEditor for Editor{
    const WORKSPACE:Workspace=Workspace::Design;
    const NAME:&'static str="designcraft";
    fn new(_: &Context,_:&Path)->Self{
        let mut s=designcraft_engine::Session::new();
        s.execute("file.new",&json!({"pages":1})).unwrap();
        Self(DesignApp::new(s,Services::default()),None)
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
    fn m1_edit(&mut self){
        let s=&mut self.0.session;
        s.execute("frame.create",&json!({"rect":[0,0,100,100],"content":"text","text":"Mosaic M1 native frame","caret":false})).unwrap();
        let info=s.execute("document.inspect",&json!({})).unwrap();
        assert!(info["stories"].to_string().contains("Mosaic M1 native frame"));self.1=Some(info["stories"].clone());
    }
    fn m1_save(&mut self,_:&Context,path:&Path){self.0.session.execute("file.saveAs",&json!({"path":path})).unwrap();}
    fn m1_open(&mut self,_:&Context,path:&Path){
        let s=&mut self.0.session;let i=s.active_index().unwrap();let uid=s.doc().unwrap().uid;
        let invalid=path.with_file_name("invalid.designcraft");std::fs::write(&invalid,b"invalid native design payload").unwrap();
        assert!(s.execute("file.open",&json!({"path":invalid})).is_err());
        assert_eq!(s.documents().len(),1);assert_eq!(s.doc().unwrap().uid,uid);assert!(!s.doc().unwrap().is_dirty());
        assert_eq!(s.execute("document.inspect",&json!({})).unwrap()["stories"],*self.1.as_ref().unwrap());
        s.execute("file.open",&json!({"path":path})).unwrap();
        assert_eq!(s.documents().len(),2);assert_ne!(s.doc().unwrap().uid,uid);
        assert_eq!(s.execute("document.inspect",&json!({})).unwrap()["stories"],*self.1.as_ref().unwrap());
        s.close_document(i);assert_eq!(s.documents().len(),1);
        println!("MOSAIC_M2_NATIVE_OPEN_PRESERVED_PASS designcraft");
    }
    fn m1_close(&mut self){let s=&mut self.0.session;let i=s.active_index().unwrap();s.close_document(i);assert!(s.documents().is_empty());}
    fn shutdown(&mut self){assert!(self.0.session.documents().is_empty());}
}
