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
    fn native_tabs(&self)->Option<NativeTabs>{
        let s=&self.0.session;
        Some(NativeTabs{active:s.active_index().and_then(|i|s.documents().get(i)).map(|d|d.uid),ids:s.documents().iter().map(|d|d.uid).collect()})
    }
    fn dirty(&self)->bool{self.0.session.documents().iter().any(|d|d.is_dirty())}
    fn close_saved_document(&mut self,dir:&Path)->bool{
        let s=&mut self.0.session;
        let Some(active)=s.doc().ok().and_then(|d|d.path.as_deref()).map(PathBuf::from)else{return false;};
        let Some(name)=active.file_name().and_then(|n|n.to_str())else{return false;};
        let Ok(saved)=file_admission::preview_native_path(Workspace::Vector,dir,name)else{return false;};
        if active!=saved||!confirmed_fixture_file(&saved)||s.documents().len()!=1||s.documents().iter().any(|d|d.is_dirty()){return false;}
        s.execute("file.close",&json!({})).is_ok()&&s.documents().is_empty()
    }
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
    fn live_file(&mut self,op:FileOperation,path:&Path)->Result<(),FileFault>{document_service::execute(self,op,path)}
    fn recovery_evidence(&mut self)->Vec<u8>{
        let image=self.0.session.execute("document.serialize",&json!({"format":"png","scale":0.25})).unwrap();
        assert!(image["dataBase64"].as_str().is_some_and(|s|!s.is_empty()));
        image.to_string().into_bytes()
    }
    fn draft_copy(&mut self,_:&Context,path:&Path)->Result<(),FileFault>{
        if self.0.session.documents().len()!=1||!NativeEditor::dirty(self){return Err(FileFault::Unsupported);}
        let evidence=self.recovery_evidence();
        let s=&mut self.0.session;
        let doc=s.doc().map_err(|_|FileFault::Native)?;
        let uid=doc.uid;let prior=doc.path.clone();let active=s.active_index();
        write_native(s,path,vectorcraft_engine::cmd::fileio::SaveMode::Copy).map_err(|_|FileFault::Native)?;
        let doc=s.doc().map_err(|_|FileFault::Native)?;
        if doc.uid!=uid||doc.path!=prior||!doc.is_dirty()||s.active_index()!=active||s.documents().len()!=1{
            return Err(FileFault::NotClean);
        }
        if self.recovery_evidence()!=evidence{return Err(FileFault::NotClean);}
        Ok(())
    }
    fn gesture(&mut self)->&'static str{
        let Some(expected)=self.1.as_ref()else{return "unsupported";};
        match self.0.session.execute("document.serialize",&json!({"format":"png","scale":0.25})){
            Ok(actual) if &actual==expected=>"redo",_=>"other",
        }
    }
    fn m1_edit(&mut self){
        let s=&mut self.0.session;
        s.execute("shape.rectangle",&json!({"x":10,"y":10,"width":50,"height":40})).unwrap();
        assert!(s.doc().unwrap().is_dirty());
        self.1=Some(s.execute("document.serialize",&json!({"format":"png","scale":0.25})).unwrap());
    }
    fn m1_save(&mut self,_:&Context,path:&Path){
        let s=&mut self.0.session;
        let uid=s.doc().unwrap().uid;let previous=s.doc().unwrap().path.clone();
        let occupied=path.with_file_name("occupied.vectorcraft");
        std::fs::write(&occupied,b"existing bytes").unwrap();
        assert!(save_native(s,&occupied).is_err());
        assert_eq!(std::fs::read(&occupied).unwrap(),b"existing bytes");
        assert!(s.doc().unwrap().is_dirty());assert_eq!(s.doc().unwrap().uid,uid);
        assert_eq!(s.doc().unwrap().path,previous);
        assert_eq!(s.execute("document.serialize",&json!({"format":"png","scale":0.25})).unwrap(),*self.1.as_ref().unwrap());
        save_native(s,path).unwrap();assert!(!s.doc().unwrap().is_dirty());
        assert_eq!(s.doc().unwrap().uid,uid);assert_eq!(s.doc().unwrap().path.as_deref(),path.to_str());
        assert_eq!(s.execute("document.serialize",&json!({"format":"png","scale":0.25})).unwrap(),*self.1.as_ref().unwrap());
        println!("MOSAIC_M2_VECTOR_SAVE_ACK_PASS");
    }
    fn m1_open(&mut self,_:&Context,path:&Path){
        let s=&mut self.0.session;let old=s.active_index().unwrap();let uid=s.doc().unwrap().uid;
        let invalid=path.with_file_name("invalid.vectorcraft");std::fs::write(&invalid,b"invalid native vector payload").unwrap();
        assert!(s.execute("document.open",&json!({"path":invalid})).is_err());
        assert_eq!(s.documents().len(),1);assert_eq!(s.doc().unwrap().uid,uid);assert!(!s.doc().unwrap().is_dirty());
        assert_eq!(s.execute("document.serialize",&json!({"format":"png","scale":0.25})).unwrap(),*self.1.as_ref().unwrap());
        s.execute("document.open",&json!({"path":path})).unwrap();
        assert_eq!(s.documents().len(),2);assert_ne!(s.doc().unwrap().uid,uid);
        assert_eq!(s.execute("document.serialize",&json!({"format":"png","scale":0.25})).unwrap(),*self.1.as_ref().unwrap());
        assert!(s.close_document(old));assert_eq!(s.documents().len(),1);
        println!("MOSAIC_M2_NATIVE_OPEN_PRESERVED_PASS vectorcraft");
    }
    fn m1_close(&mut self){self.0.session.execute("file.close",&json!({})).unwrap();assert!(self.0.session.documents().is_empty());}
    fn shutdown(&mut self){let _=self.0.close_decision();}
}

impl LiveNativeDocument for Editor{
    fn dirty(&self)->bool{NativeEditor::dirty(self)}
    fn save_new(&mut self,path:&Path)->Result<(),FileFault>{
        let s=&mut self.0.session;
        if s.documents().len()!=1{return Err(FileFault::Unsupported);}
        let uid=s.doc().map_err(|_|FileFault::Native)?.uid;
        save_native(s,path).map_err(|_|FileFault::Native)?;
        let doc=s.doc().map_err(|_|FileFault::Native)?;
        if doc.uid!=uid||doc.path.as_deref()!=path.to_str()||doc.is_dirty(){return Err(FileFault::NotClean);}
        Ok(())
    }
    fn reopen_saved(&mut self,path:&Path)->Result<(),FileFault>{
        let s=&mut self.0.session;
        if s.documents().len()!=1{return Err(FileFault::Unsupported);}
        if s.documents().iter().any(|d|d.is_dirty()){return Err(FileFault::Dirty);}
        let old=s.active_index().ok_or(FileFault::Native)?;
        let uid=s.doc().map_err(|_|FileFault::Native)?.uid;
        // Use the original decoder on the same session. Never close the old
        // document until the new document has actually been admitted cleanly.
        s.execute("document.open",&json!({"path":path})).map_err(|_|FileFault::Native)?;
        if s.documents().len()!=2||s.active_index()==Some(old)
            ||s.doc().map_or(true,|d|d.uid==uid||d.is_dirty()||d.path.as_deref()!=path.to_str()){
            return Err(FileFault::NotClean);
        }
        if !s.close_document(old)||s.documents().len()!=1{return Err(FileFault::Native);}
        Ok(())
    }
}

fn save_native(s:&mut vectorcraft_engine::Session,path:&Path)->vectorcraft_engine::Result<()>{
    write_native(s,path,vectorcraft_engine::cmd::fileio::SaveMode::SaveAs)
}

fn write_native(s:&mut vectorcraft_engine::Session,path:&Path,mode:vectorcraft_engine::cmd::fileio::SaveMode)->vectorcraft_engine::Result<()>{
    use vectorcraft_engine::{EngineError,cmd::fileio::{save_plan,save_job}};
    let name=path.to_str().ok_or_else(||EngineError::Other("invalid native path".into()))?;
    let plan=save_plan(s,mode,&json!({"path":name,"format":"vectorcraft"}))?;
    let uid=s.doc()?.uid;let job=save_job(s,plan)?;
    // Refuse companion-file output before writing ANY bytes. The native
    // writer calculates filenames relative to the real destination.
    let result=job.write_unless(|paths| {
        if paths.len()==1&&paths[0]==name{None}else{Some(json!({"mosaic_refused":true}))}
    },|p,bytes|publish_fixture_bytes(Workspace::Vector,Path::new(p),bytes).map_err(|e|EngineError::Other(e.to_string())))?;
    if result.get("mosaic_refused").is_some(){return Err(EngineError::Other("multi-file publication unsupported".into()));}
    job.complete(s,uid);Ok(())
}
