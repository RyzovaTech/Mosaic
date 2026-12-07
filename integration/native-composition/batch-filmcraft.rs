use super::*;
use filmcraft_ui_egui::FilmcraftApp;
use serde_json::json;
pub struct Editor(FilmcraftApp);
impl NativeEditor for Editor{
    const WORKSPACE:Workspace=Workspace::Film;
    const NAME:&'static str="filmcraft";
    fn new(c:&Context,dir:&Path)->Self{
        filmcraft_ui_egui::framework::install(c,"mosaic-composition-film").expect("original Film runtime");
        filmcraft_ui_egui::install_ime_reset_callbacks(c);
        let mut s=filmcraft_engine::Session::default();
        let inputs=dir.join("restored-input");
        if inputs.is_dir(){
            s.execute("file.open",json!({"path":inputs.join("composition.fcproj")})).unwrap();
            let mut editor=Self(FilmcraftApp::new(s));editor.assert_edited();assert!(!NativeEditor::dirty(&editor));
            editor
        }else{
            s.execute("file.newProject",json!({"name":"Mosaic composition Film"})).unwrap();
            s.execute("file.newSequence",json!({"name":"Native sequence"})).unwrap();
            Self(FilmcraftApp::new(s))
        }
    }
    fn raw(&mut self,c:&Context,r:&mut RawInput){self.0.raw_input_hook(c,r);}
    fn logic(&mut self,c:&Context,f:&mut Frame){self.0.logic(c,f);}
    fn draw(&mut self,u:&mut Ui,f:&mut Frame){self.0.ui(u,f);}
    fn dirty(&self)->bool{self.0.session.is_dirty()}
    fn edit(&mut self){self.0.session.execute("markers.add",json!({"frame":0,"name":"Mosaic composition marker"})).unwrap();}
    fn assert_edited(&mut self){
        let info=self.0.session.execute("sequence.inspect",json!({})).unwrap();
        assert!(info.to_string().contains("Mosaic composition marker"),"native marker survives switching");
    }
    fn gesture(&mut self)->&'static str{
        let info=self.0.session.execute("sequence.inspect",json!({})).expect("active original Film sequence");
        if info.to_string().contains("Mosaic composition marker"){"redo"}else{"undo"}
    }
    fn verify_fixture(&mut self,_:&Context,dir:&Path){
        let s=&mut self.0.session;
        let info=s.execute("sequence.inspect",json!({})).unwrap();assert!(info.to_string().contains("Mosaic composition marker"));
        let path=dir.join("composition.fcproj");assert!(!path.exists());
        s.execute("file.saveAs",json!({"path":path})).unwrap();assert!(path.is_file());assert!(!s.is_dirty());
        s.execute("file.closeProject",json!({"force":false})).unwrap();
        s.execute("file.open",json!({"path":path})).unwrap();
        let info=s.execute("sequence.inspect",json!({})).unwrap();assert!(info.to_string().contains("Mosaic composition marker"));assert!(!s.is_dirty());
        s.execute("file.closeProject",json!({"force":false})).unwrap();
    }
    fn live_file(&mut self,op:FileOperation,path:&Path)->Result<(),FileFault>{document_service::execute(self,op,path)}
    fn close_restored(&mut self){
        self.assert_edited();assert!(!NativeEditor::dirty(self));
        self.0.session.execute("file.closeProject",json!({"force":false})).unwrap();
    }
    fn m1_edit(&mut self){self.edit();self.assert_edited();}
    fn m1_save(&mut self,_:&Context,path:&Path){
        use filmcraft_engine::Services;
        let occupied=path.with_file_name("occupied.fcproj");std::fs::write(&occupied,b"existing bytes").unwrap();
        let s=&mut self.0.session;let prior=s.path.clone();let revision=s.saved_revision;
        // Native Save a Copy does not retarget or acknowledge the active project.
        let original=std::sync::Arc::clone(&s.services);
        s.services=std::sync::Arc::new(FixtureFilmWriter{original:std::sync::Arc::clone(&original),target:occupied.clone()});
        let refused=s.execute("file.saveCopy",json!({"path":occupied}));
        s.services=original;
        assert!(refused.is_err());assert_eq!(std::fs::read(&occupied).unwrap(),b"existing bytes");
        assert!(s.is_dirty());assert_eq!(s.path,prior);assert_eq!(s.saved_revision,revision);
        let before=std::sync::Arc::clone(&s.project);let before_revision=s.revision;
        // Exercise the real Save As failure too: upstream renames before write.
        assert_eq!(LiveNativeDocument::save_new(self,&occupied),Err(FileFault::Native));
        let s=&self.0.session;
        assert!(std::sync::Arc::ptr_eq(&before,&s.project));
        assert_eq!(s.revision,before_revision);assert_eq!(s.saved_revision,revision);
        assert_eq!(s.path,prior);assert!(s.is_dirty());
        assert_eq!(std::fs::read(&occupied).unwrap(),b"existing bytes");
        self.assert_edited();println!("MOSAIC_M24_FILM_SAVE_AS_ROLLBACK_PASS");
        self.live_file(FileOperation::SaveNew,path).unwrap();self.assert_edited();
        assert_eq!(self.0.session.path.as_deref(),path.to_str());assert!(!self.0.session.is_dirty());
        println!("MOSAIC_M2_FILM_SAVE_ACK_PASS");
    }
    fn m1_open(&mut self,_:&Context,path:&Path){
        let invalid=path.with_file_name("invalid.fcproj");std::fs::write(&invalid,b"invalid native film payload").unwrap();
        let prior=self.0.session.path.clone();let revision=self.0.session.revision;
        assert_eq!(self.live_file(FileOperation::ReopenSaved,&invalid),Err(FileFault::Native));
        assert_eq!(self.0.session.path,prior);assert_eq!(self.0.session.revision,revision);
        assert!(!self.0.session.is_dirty());self.assert_edited();
        self.live_file(FileOperation::ReopenSaved,path).unwrap();self.assert_edited();
        println!("MOSAIC_M2_NATIVE_OPEN_PRESERVED_PASS filmcraft");
    }
    fn m1_close(&mut self){self.close_restored();}
    fn shutdown(&mut self){self.0.on_exit();}
}

impl LiveNativeDocument for Editor{
    fn dirty(&self)->bool{NativeEditor::dirty(self)}
    fn save_new(&mut self,path:&Path)->Result<(),FileFault>{
        let s=&mut self.0.session;
        let original=std::sync::Arc::clone(&s.services);
        s.services=std::sync::Arc::new(FixtureFilmWriter{original:std::sync::Arc::clone(&original),target:path.into()});
        let before=std::sync::Arc::clone(&s.project);
        let result=s.execute("file.saveAs",json!({"path":path}));
        s.services=original;
        if result.is_err(){
            // Original Save As changes project/root name before the writer is
            // called. Keep the exact prior allocation, including all edits.
            s.project=before;
            return Err(FileFault::Native);
        }
        Ok(())
    }
    fn reopen_saved(&mut self,path:&Path)->Result<(),FileFault>{
        if self.0.session.is_dirty(){return Err(FileFault::Dirty);}
        // Original file.open decodes before replacing the existing project.
        self.0.session.execute("file.open",json!({"path":path})).map_err(|_|FileFault::Native)?;Ok(())
    }
}

struct FixtureFilmWriter{original:std::sync::Arc<dyn filmcraft_engine::Services>,target:PathBuf}
impl filmcraft_engine::Services for FixtureFilmWriter{
    fn read_file(&self,path:&str)->std::io::Result<Vec<u8>>{self.original.read_file(path)}
    fn read_file_bounded(&self,path:&str,max:u64)->std::io::Result<Vec<u8>>{self.original.read_file_bounded(path,max)}
    fn write_file(&self,path:&str,bytes:&[u8])->std::io::Result<()>{
        if Path::new(path)!=self.target{return Err(std::io::Error::other("unexpected fixture save target"));}
        publish_fixture_bytes(Workspace::Film,&self.target,bytes)
    }
}
