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
        let Some(active)=s.active().and_then(|d|d.path.as_deref()).map(PathBuf::from)else{return false;};
        let Some(name)=active.file_name().and_then(|n|n.to_str())else{return false;};
        let Ok(saved)=file_admission::preview_native_path(Workspace::Design,dir,name)else{return false;};
        if active!=saved||!confirmed_fixture_file(&saved)||s.documents().len()!=1||s.documents().iter().any(|d|d.is_dirty()){return false;}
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
    fn recovery_evidence(&mut self)->Vec<u8>{
        let info=self.0.session.execute("document.inspect",&json!({})).unwrap();
        assert!(!info["stories"].is_null());
        info["stories"].to_string().into_bytes()
    }
    fn gesture(&mut self)->&'static str{
        let Some(expected)=self.1.as_ref()else{return "unsupported";};
        match self.0.session.execute("document.inspect",&json!({})){
            Ok(info) if &info["stories"]==expected=>"redo",_=>"other",
        }
    }
    fn draft_copy(&mut self,c:&Context,path:&Path)->Result<(),FileFault>{
        if !NativeEditor::dirty(self)||self.0.session.documents().len()!=1{return Err(FileFault::Unsupported);}
        let evidence=self.recovery_evidence();
        // This existing self-contained native Save Copy adapter preserves the
        // original UID/path/dirty state and never acknowledges a normal save.
        self.preview_file(c,FileOperation::SaveNew,path)?;
        if !NativeEditor::dirty(self)||self.recovery_evidence()!=evidence{return Err(FileFault::NotClean);}
        Ok(())
    }
    fn preview_file(&mut self,_:&Context,op:FileOperation,path:&Path)->Result<(),FileFault>{
        let s=&mut self.0.session;
        if s.documents().len()!=1{return Err(FileFault::Unsupported);}
        let old=s.active_index().ok_or(FileFault::Native)?;
        let doc=s.doc().map_err(|_|FileFault::Native)?;
        let uid=doc.uid;let prior=doc.path.clone();let dirty=doc.is_dirty();
        match op{
            FileOperation::SaveNew=>{
                match path.symlink_metadata(){Ok(_)=>return Err(FileFault::AlreadyExists),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(_)=>return Err(FileFault::InvalidPath)}
                let stage=path.with_extension("mosaic-copy-stage");
                std::fs::create_dir(&stage).map_err(|_|FileFault::Native)?;
                let result=(||{
                    let source=stage.join("copy.designcraft");
                    s.execute("file.saveACopy",&json!({"path":source,"embedLinks":true})).map_err(|_|FileFault::Native)?;
                    use std::io::Read;
                    let mut bytes=Vec::new();
                    std::fs::File::open(&source).map_err(|_|FileFault::Native)?.take(128*1024*1024+1).read_to_end(&mut bytes).map_err(|_|FileFault::Native)?;
                    if bytes.is_empty()||bytes.len()>128*1024*1024{return Err(FileFault::Native);}
                    publish_fixture_bytes(Workspace::Design,path,&bytes).map_err(|e|if e.kind()==std::io::ErrorKind::AlreadyExists{FileFault::AlreadyExists}else{FileFault::Native})?;
                    let current=s.doc().map_err(|_|FileFault::Native)?;
                    if current.uid!=uid||current.path!=prior||current.is_dirty()!=dirty{return Err(FileFault::NotClean);}
                    Ok(())
                })();
                if let Err(e)=std::fs::remove_dir_all(stage){eprintln!("private Design copy cleanup: {e}");}
                result
            },
            FileOperation::ReopenSaved=>{
                if dirty{return Err(FileFault::Dirty);}
                s.execute("file.open",&json!({"path":path})).map_err(|_|FileFault::Native)?;
                if s.documents().len()!=2||s.active_index()==Some(old)||s.doc().map_or(true,|d|d.uid==uid||d.is_dirty()||d.path.as_deref()!=path.to_str()){return Err(FileFault::NotClean);}
                s.close_document(old);
                if s.documents().len()!=1{return Err(FileFault::Native);}
                Ok(())
            },
        }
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
