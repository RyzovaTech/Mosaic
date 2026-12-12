use super::*;
use filmcraft_ui_egui::FilmcraftApp;
use serde_json::json;
pub struct Editor(FilmcraftApp,Option<u64>);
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
            let mut editor=Self(FilmcraftApp::new(s),None);editor.assert_edited();assert!(!NativeEditor::dirty(&editor));
            editor
        }else{
            s.execute("file.newProject",json!({"name":"Mosaic composition Film"})).unwrap();
            if dir.parent().unwrap().join("link-fixture").is_file(){
                s.execute("file.newSequence",json!({"name":"Native sequence","width":64,"height":64,"fps":24})).unwrap();
            }else{s.execute("file.newSequence",json!({"name":"Native sequence"})).unwrap();}
            Self(FilmcraftApp::new(s),None)
        }
    }
    fn raw(&mut self,c:&Context,r:&mut RawInput){self.0.raw_input_hook(c,r);}
    fn logic(&mut self,c:&Context,f:&mut Frame){self.0.logic(c,f);}
    fn draw(&mut self,u:&mut Ui,f:&mut Frame){self.0.ui(u,f);}
    fn dirty(&self)->bool{self.0.session.is_dirty()}
    fn preview_file_ready(&self)->bool{
        let s=&self.0.session;
        s.jobs.is_empty()&&s.media_jobs.is_empty()&&s.mask_jobs.is_empty()&&s.scene_jobs.is_empty()&&s.stepped.is_empty()
    }
    fn close_saved_container(&mut self,dir:&Path)->bool{
        let s=&mut self.0.session;
        let Some(active)=s.path.as_deref().map(PathBuf::from)else{return false;};
        let Some(name)=active.file_name().and_then(|n|n.to_str())else{return false;};
        let Ok(path)=file_admission::preview_native_path(Workspace::Film,dir,name)else{return false;};
        // Film's close replaces the project with an untitled session. Never
        // use a fabricated tab ID or force-close dirty work.
        if s.is_dirty()||active!=path||!confirmed_fixture_file(&path)
            ||!s.jobs.is_empty()||!s.media_jobs.is_empty()||!s.mask_jobs.is_empty()
            ||!s.scene_jobs.is_empty()||!s.stepped.is_empty(){return false;}
        s.execute("file.closeProject",json!({"force":false})).is_ok_and(|v|v["closed"]==true)
            &&s.path.is_none()&&!s.is_dirty()
    }
    fn edit(&mut self){self.0.session.execute("markers.add",json!({"frame":0,"name":"Mosaic composition marker"})).unwrap();}
    fn assert_edited(&mut self){
        let info=self.0.session.execute("sequence.inspect",json!({})).unwrap();
        assert!(info.to_string().contains("Mosaic composition marker"),"native marker survives switching");
    }
    fn draft_copy(&mut self,_:&Context,path:&Path)->Result<(),FileFault>{
        if !self.preview_file_ready()||!NativeEditor::dirty(self){return Err(FileFault::Unsupported);}
        let s=&mut self.0.session;
        let prior=s.path.clone();let revision=s.revision;let saved=s.saved_revision;
        let project=std::sync::Arc::clone(&s.project);
        let before=s.execute("sequence.inspect",json!({})).map_err(|_|FileFault::Native)?;
        let original=std::sync::Arc::clone(&s.services);
        s.services=std::sync::Arc::new(FixtureFilmWriter{original:std::sync::Arc::clone(&original),target:path.into()});
        let result=s.execute("file.saveCopy",json!({"path":path}));
        s.services=original;
        result.map_err(|_|FileFault::Native)?;
        if s.path!=prior||s.revision!=revision||s.saved_revision!=saved||!s.is_dirty()||!std::sync::Arc::ptr_eq(&project,&s.project)
            ||s.execute("sequence.inspect",json!({})).map_err(|_|FileFault::Native)?!=before{return Err(FileFault::NotClean);}
        Ok(())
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
    fn link_apply(&mut self,dir:&Path,revision:u64)->bool{
        assert!(matches!(revision,1|2));
        let path=dir.parent().unwrap().join("linked-assets").join(format!("revision-{revision}")).join("artwork.png");
        if !path.is_file()||NativeEditor::dirty(self){return false;}
        let s=&mut self.0.session;
        if revision==1{
            assert!(self.1.is_none());
            let imported=s.execute("file.import",json!({"paths":[path],"imageSequence":false})).unwrap();
            assert_eq!(imported["errors"].as_array().unwrap().len(),0);
            let items=imported["items"].as_array().unwrap();assert_eq!(items.len(),1);
            let item=items[0].as_u64().unwrap();
            s.execute("timeline.place",json!({"item":item,"track":"V1","audio":false})).unwrap();
            self.1=Some(item);
        }else{
            let item=self.1.expect("existing linked native media item");
            let before=s.execute("sequence.inspect",json!({})).unwrap();
            // An explicitly linked revision intentionally changes the content fingerprint.
            // Retain native duration, size, extension and filename checks. Never force or
            // cascade to unrelated media, or auto-confirm script footage review.
            let response=s.execute("media.relink",json!({"item":item,"path":path,"force":false,
                "match":{"clipId":false},"relinkOthers":false,"alignTimecode":false})).unwrap();
            let rows=response["relinked"].as_array().unwrap();assert_eq!(rows.len(),1);assert_eq!(rows[0]["item"].as_u64(),Some(item));
            let after=s.execute("sequence.inspect",json!({})).unwrap();
            for field in ["id","settings","video","audio","markers","duration"]{assert_eq!(before[field],after[field],"native timeline changed at {field}");}
        }
        let info=s.execute("sequence.inspect",json!({})).unwrap();
        let item=self.1.unwrap();
        assert!(info["video"].as_array().unwrap().iter().any(|t|t["items"].as_array().unwrap().iter().any(|c|c["item"].as_u64()==Some(item))));
        assert!(info.to_string().contains("Mosaic composition marker"));
        let output=dir.join(format!("program-{revision}.png"));
        assert!(!output.exists());
        let frame=s.execute("file.exportFrame",json!({"target":"program","time":0,"path":output})).unwrap();
        assert_eq!(frame["width"].as_u64(),Some(64));assert_eq!(frame["height"].as_u64(),Some(64));assert!(output.is_file());
        let saved=dir.join(format!("linked-{revision}.fcproj"));
        assert!(!saved.exists());
        // Use the current M2 no-clobber save adapter rather than the old direct write.
        LiveNativeDocument::save_new(self,&saved).unwrap();assert!(saved.is_file()&&!NativeEditor::dirty(self));
        true
    }
    fn link_reopen(&mut self,dir:&Path){
        let s=&mut self.0.session;
        assert!(!s.is_dirty());let before=s.execute("sequence.inspect",json!({})).unwrap();
        s.execute("file.open",json!({"path":dir.join("linked-2.fcproj")})).unwrap();
        let after=s.execute("sequence.inspect",json!({})).unwrap();
        for field in ["id","settings","video","audio","markers","duration"]{assert_eq!(before[field],after[field]);}
        let output=dir.join("program-reopened.png");
        s.execute("file.exportFrame",json!({"target":"program","time":0,"path":output})).unwrap();
        assert!(output.is_file()&&!s.is_dirty());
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
