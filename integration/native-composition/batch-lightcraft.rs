use super::*;
use lightcraft_ui_egui::{LightcraftApp,Services};
pub struct Editor(LightcraftApp,Option<u64>);
impl NativeEditor for Editor{
    const WORKSPACE:Workspace=Workspace::Light;
    const NAME:&'static str="lightcraft";
    fn new(_: &Context,dir:&Path)->Self{
        let mut s=lightcraft_engine::Session::new();let path=dir.join("catalog");
        let recovered=dir.parent().unwrap().join("qa-preview").is_file()&&dir.join("recovered-catalog").is_file();
        if recovered{
            assert!(lightcraft_engine::library::is_library(&path));
            assert!(!path.join("catalog.lock.owner").exists());
            s.open_library(&path,false).unwrap();
            assert!(s.unsaved().is_none());
            let id=s.active().or_else(||s.catalog.photos().next().map(|p|p.id)).expect("recovered procedural photo");
            return Self(LightcraftApp::new(s,Services::default()),Some(id.0));
        }
        assert!(!path.exists());s.open_library(&path,true).unwrap();
        Self(LightcraftApp::new(s,Services::default()),None)
    }
    fn raw(&mut self,c:&Context,r:&mut RawInput){self.0.raw_input_hook(c,r);}
    fn logic(&mut self,c:&Context,_:&mut Frame){self.0.logic(c);}
    fn draw(&mut self,u:&mut Ui,_:&mut Frame){self.0.ui(u);}
    fn dirty(&self)->bool{self.0.session.unsaved().is_some()}
    fn close_saved_container(&mut self,dir:&Path)->bool{
        let s=&mut self.0.session;let path=dir.join("catalog");
        // Catalogs autosave and close by flushing a journal/snapshot, not
        // by pretending a photo is a document tab. A failed flush refuses.
        if s.unsaved().is_some()||!std::fs::symlink_metadata(&path).is_ok_and(|m|m.is_dir())
            ||!s.library.as_ref().is_some_and(|lib|lib.on_disk&&lib.dir==path)
            ||!lightcraft_engine::library::is_library(&path){return false;}
        s.close_library().is_ok()&&s.unsaved().is_none()
        // Keep the lock until normal peer destruction; shutdown still drains
        // the original renderer before a clean exit is acknowledged.
    }
    fn verify_fixture(&mut self,_:&Context,dir:&Path){
        let s=&mut self.0.session;
        s.persist().unwrap();s.flush_log().unwrap();assert!(s.unsaved().is_none());
        s.close_library().unwrap();let path=dir.join("catalog");
        assert!(lightcraft_engine::library::is_library(&path));
        s.open_library(&path,false).unwrap();assert!(s.unsaved().is_none());
        s.close_library().unwrap();
    }
    fn preview_file_ready(&self)->bool{self.0.session.library.as_ref().is_some_and(|lib|lib.on_disk)}
    fn recovery_evidence(&mut self)->Vec<u8>{
        let mut rows:Vec<_>=self.0.session.catalog.photos().map(|p|(p.id.0,p.develop.light.exposure)).collect();
        assert!(!rows.is_empty());
        rows.sort_by_key(|row|row.0);
        rows.iter().map(|(id,exposure)|format!("{id} {exposure}\n")).collect::<Vec<_>>().concat().into_bytes()
    }
    fn draft_copy(&mut self,_:&Context,path:&Path)->Result<(),FileFault>{
        // Light's committed catalog edits use native journal persistence, not
        // document dirty/save semantics. Never compact just to make this copy.
        let evidence=self.recovery_evidence();
        let s=&mut self.0.session;
        s.persist().map_err(|_|FileFault::Native)?;
        s.flush_log().map_err(|_|FileFault::Native)?;
        if s.unsaved().is_some(){return Err(FileFault::NotClean);}
        let lib=s.library.as_ref().ok_or(FileFault::Unsupported)?;
        if !lib.on_disk||lib.journal().snapshot_running()||lib.dir!=path.parent().ok_or(FileFault::InvalidPath)?.join("catalog"){return Err(FileFault::Unsupported);}
        let mut builder=std::fs::DirBuilder::new();
        use std::os::unix::fs::DirBuilderExt;builder.mode(0o700);
        builder.create(path).map_err(|_|FileFault::Native)?;
        file_admission::copy_preview_catalog_journal(&lib.dir,path,128*1024*1024).map_err(|_|FileFault::Native)?;
        if self.recovery_evidence()!=evidence{return Err(FileFault::NotClean);}
        Ok(())
    }
    fn gesture(&mut self)->&'static str{
        if self.0.session.catalog.photos().any(|p|Some(p.id.0)==self.1&&p.develop.light.exposure==1.25){"redo"}else{"other"}
    }
    fn preview_file(&mut self,_:&Context,op:FileOperation,path:&Path)->Result<(),FileFault>{
        let s=&mut self.0.session;
        if !std::fs::symlink_metadata(path).is_ok_and(|m|m.is_dir())||!s.library.as_ref().is_some_and(|lib|lib.on_disk&&lib.dir==path)
            ||!lightcraft_engine::library::is_library(path){return Err(FileFault::InvalidPath);}
        match op{
            FileOperation::SaveNew=>{
                s.persist().map_err(|_|FileFault::Native)?;s.flush_log().map_err(|_|FileFault::Native)?;
                // Only the installed private catalog preview requests a
                // synchronous full snapshot before acknowledging flush.
                if path.parent().and_then(Path::parent).is_some_and(|root|root.join("qa-preview").is_file()){
                    s.compact_library().map_err(|_|FileFault::Native)?;
                    s.flush_log().map_err(|_|FileFault::Native)?;
                    if !s.snapshot_holds_everything(){return Err(FileFault::NotClean);}
                }
            },
            FileOperation::ReopenSaved=>{if s.unsaved().is_some(){return Err(FileFault::Dirty);}s.open_library(path,false).map_err(|_|FileFault::Native)?;},
        }
        if s.unsaved().is_some(){return Err(FileFault::NotClean);}
        Ok(())
    }
    fn m1_edit(&mut self){
        let s=&mut self.0.session;let id=s.active().expect("nonempty procedural catalog");
        let mut settings=(*s.develop_of(id).unwrap()).clone();let before=settings.light.exposure;
        settings.light.exposure=1.25;assert_ne!(before,settings.light.exposure);
        s.set_develop(id,settings,"Mosaic M1 develop edit").unwrap();self.1=Some(id.0);
        assert_eq!(s.develop_of(id).unwrap().light.exposure,1.25);
    }
    fn m1_save(&mut self,_:&Context,path:&Path){
        assert!(lightcraft_engine::library::is_library(path));self.0.session.persist().unwrap();self.0.session.flush_log().unwrap();
    }
    fn m1_open(&mut self,_:&Context,path:&Path){
        let s=&mut self.0.session;
        // A catalog is a directory with journal/lock semantics, not a file.
        let invalid=path.with_file_name("not-a-library.txt");std::fs::write(&invalid,b"not a catalog").unwrap();
        assert!(s.check_library(&invalid).is_err());
        assert!(s.open_library(&invalid,false).is_err());
        let photo=s.catalog.photos().find(|p|Some(p.id.0)==self.1).expect("current catalog retained");
        assert_eq!(photo.develop.light.exposure,1.25);
        assert!(s.unsaved().is_none());
        // Same-library native reopen retains the lock, flushes the journal,
        // and rehydrates the catalog without closing first.
        s.open_library(path,false).unwrap();
        let photo=s.catalog.photos().find(|p|Some(p.id.0)==self.1).expect("persisted edited photo");
        assert_eq!(photo.develop.light.exposure,1.25);assert!(s.unsaved().is_none());
        println!("MOSAIC_M2_NATIVE_OPEN_PRESERVED_PASS lightcraft");
    }
    fn m1_close(&mut self){self.0.session.close_library().unwrap();}
    fn shutdown(&mut self){assert!(self.0.shutdown(std::time::Duration::from_secs(30)));}
}
