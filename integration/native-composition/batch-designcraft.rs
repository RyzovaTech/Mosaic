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
    fn native_tabs(&self)->Option<NativeTabs>{
        let s=&self.0.session;
        Some(NativeTabs{active:s.active().map(|d|d.uid),ids:s.documents().iter().map(|d|d.uid).collect()})
    }
    fn dirty(&self)->bool{self.0.session.documents().iter().any(|d|d.is_dirty())}
    fn close_saved_document(&mut self,dir:&Path)->bool{
        let s=&mut self.0.session;
        let saved=dir.join("selected.designcraft");
        if !confirmed_fixture_file(&saved)||s.documents().len()!=1||s.documents().iter().any(|d|d.is_dirty()){return false;}
        if s.active().and_then(|d|d.path.as_deref())!=saved.to_str(){return false;}
        let Some(i)=s.active_index()else{return false;};
        s.close_document(i);s.documents().is_empty()
    }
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
    fn m1_save(&mut self,_:&Context,path:&Path){
        let s=&mut self.0.session;
        let uid=s.doc().unwrap().uid;let previous=s.doc().unwrap().path.clone();
        let occupied=path.with_file_name("occupied.designcraft");
        std::fs::write(&occupied,b"existing bytes").unwrap();
        // Native Save a Copy creates an explicitly self-contained copy. It must
        // not mark the original document saved or retarget its live identity.
        let stage=path.with_file_name("copy-stage");std::fs::create_dir(&stage).unwrap();
        let source=stage.join("copy.designcraft");
        s.execute("file.saveACopy",&json!({"path":source,"embedLinks":true})).unwrap();
        let bytes=std::fs::read(&source).unwrap();
        assert!(publish_fixture_bytes(Workspace::Design,&occupied,&bytes).is_err());
        assert_eq!(std::fs::read(&occupied).unwrap(),b"existing bytes");
        let copy=path.with_file_name("safe-copy.designcraft");
        publish_fixture_bytes(Workspace::Design,&copy,&bytes).unwrap();
        assert_eq!(std::fs::read(&copy).unwrap(),bytes);
        assert!(s.doc().unwrap().is_dirty());assert_eq!(s.doc().unwrap().uid,uid);assert_eq!(s.doc().unwrap().path,previous);
        assert_eq!(s.execute("document.inspect",&json!({})).unwrap()["stories"],*self.1.as_ref().unwrap());
        std::fs::remove_dir_all(stage).unwrap();
        println!("MOSAIC_M24_DESIGN_SAFE_COPY_PASS");
        // The ordinary native Save As remains fixture-only; no claim of
        // atomic no-clobber Save As for Design's linked-document format.
        s.execute("file.saveAs",&json!({"path":path})).unwrap();
    }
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
