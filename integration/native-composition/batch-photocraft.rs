use super::*;
use photocraft_engine::Session;
use photocraft_ui_egui::{PhotocraftApp,Services};
use serde_json::json;

pub struct Editor{app:Box<PhotocraftApp>,expected:Option<Vec<u8>>,before:Option<Vec<u8>>}
impl Editor{
    fn pixels(&self)->Vec<u8>{
        let state=self.app.session.active().expect("active native Photo document");
        let bytes=photocraft_io::export(&state.doc,"fixture.png",&Default::default()).expect("native PNG").bytes;
        photocraft_codecs::decode(&bytes).expect("decode PNG").data().to_vec()
    }
}
impl NativeEditor for Editor{
    const WORKSPACE:Workspace=Workspace::Photo;
    const NAME:&'static str="photocraft";
    fn new(ctx:&Context,dir:&Path)->Self{
        let mut session=Session::new();session.edit_prefs(|p|p.general.auto_show_home_screen=false);
        PhotocraftApp::setup_context(ctx,Default::default());
        let mut app=PhotocraftApp::with_context(ctx.clone(),session,Services::default());
        let inputs=dir.join("restored-input");
        if inputs.is_dir(){
            let path=inputs.join("composition.pcraft");
            let name=path.to_str().unwrap().to_owned();
            let bytes=std::fs::read(&path).unwrap();
            photocraft_engine::file_cmds::open_bytes_as(&mut app.session,&name,&bytes,None,Some(name.clone())).unwrap();
            let expected=std::fs::read(inputs.join("photo-pixels.bin")).unwrap();
            let mut editor=Self{app,expected:Some(expected),before:None};
            editor.assert_edited();assert!(!NativeEditor::dirty(&editor));
            editor
        }else{
            app.run("file.new",json!({"name":"Mosaic composition Photo","width":64,"height":64,"background":"white"})).unwrap();
            Self{app,expected:None,before:None}
        }
    }
    fn raw(&mut self,c:&Context,r:&mut RawInput){self.app.raw_input_hook(c,r);}
    fn logic(&mut self,c:&Context,f:&mut Frame){self.app.logic(c,f);}
    fn draw(&mut self,u:&mut Ui,f:&mut Frame){self.app.ui(u,f);}
    fn native_tabs(&self)->Option<NativeTabs>{
        let s=&self.app.session;
        Some(NativeTabs{active:s.active().map(|d|d.doc.id.0),ids:s.documents().iter().map(|d|d.doc.id.0).collect()})
    }
    fn dirty(&self)->bool{self.app.session.documents().iter().any(|d|d.is_dirty())}
    fn close_saved_document(&mut self,dir:&Path)->bool{
        // Explicit internal preview action: only the single, clean, already
        // published synthetic native document. Never save or discard implicitly.
        if NativeEditor::dirty(self)||self.app.session.documents().len()!=1{return false;}
        let Some(active)=self.app.session.active().and_then(|d|d.path.as_deref()).map(PathBuf::from)else{return false;};
        let Some(name)=active.file_name().and_then(|v|v.to_str())else{return false;};
        let Ok(saved)=file_admission::preview_photo_path(dir,name)else{return false;};
        if active!=saved||!confirmed_fixture_file(&saved){return false;}
        self.app.run("file.close",json!({})).is_ok()&&self.app.session.documents().is_empty()
    }
    fn edit(&mut self){
        let before=self.pixels();
        self.app.run("layer.new.layer",json!({"name":"Composition proof layer"})).unwrap();
        self.app.run("edit.fill",json!({"color":"#336699"})).unwrap();
        let after=self.pixels();assert_ne!(before,after);self.expected=Some(after);self.before=Some(before);
    }
    fn assert_edited(&mut self){assert_eq!(&self.pixels(),self.expected.as_ref().unwrap());assert_eq!(self.app.session.documents().len(),1);}
    fn recovery_evidence(&mut self)->Vec<u8>{self.pixels()}
    fn draft_copy(&mut self,_:&Context,path:&Path)->Result<(),FileFault>{
        if self.app.session.documents().len()!=1||!NativeEditor::dirty(self){return Err(FileFault::Unsupported);}
        let state=self.app.session.active().ok_or(FileFault::Native)?;
        let id=state.doc.id;let prior=state.path.clone();let pixels=self.pixels();
        let stage=path.with_extension("draft-stage");
        std::fs::create_dir(&stage).map_err(|_|FileFault::Native)?;
        let result=(||{
            let source=stage.join("draft.pcraft");
            self.app.session.execute("file.saveACopy",json!({"path":source.to_str().ok_or(FileFault::InvalidPath)?})).map_err(|_|FileFault::Native)?;
            let selected=file_admission::SelectedFile::from_picker(Workspace::Photo,file_admission::PickPurpose::SaveNew,path.into()).map_err(|_|FileFault::InvalidPath)?;
            match save_publication::publish_new(Workspace::Photo,selected,&source,128*1024*1024){
                Ok(save_publication::Publication::Published(_))=>{},
                _=>return Err(FileFault::Native),
            }
            let current=self.app.session.active().ok_or(FileFault::Native)?;
            if current.doc.id!=id||current.path!=prior||!current.is_dirty()||self.pixels()!=pixels{return Err(FileFault::NotClean);}
            Ok(())
        })();
        if let Err(e)=std::fs::remove_dir_all(&stage){eprintln!("private draft staging cleanup: {e}");}
        result
    }
    fn gesture(&mut self)->&'static str{
        let pixels=self.pixels();
        if self.before.as_ref()==Some(&pixels){"undo"}else if self.expected.as_ref()==Some(&pixels){"redo"}else{"other"}
    }
    fn verify_fixture(&mut self,_:&Context,dir:&Path){
        let path=dir.join("composition.pcraft");assert!(!path.exists());
        let name=path.to_str().unwrap().to_owned();
        self.app.session.execute("file.saveACopy",json!({"path":name})).unwrap();assert!(path.is_file());
        std::fs::write(dir.join("photo-pixels.bin"),self.expected.as_ref().unwrap()).unwrap();
        self.app.session.saved_to(name.clone());assert!(!NativeEditor::dirty(self));
        self.app.session.execute("file.close",json!({})).unwrap();assert!(self.app.session.documents().is_empty());
        let bytes=std::fs::read(path).unwrap();
        photocraft_engine::file_cmds::open_bytes_as(&mut self.app.session,&name,&bytes,None,Some(name.clone())).unwrap();
        self.assert_edited();assert!(!NativeEditor::dirty(self));
        self.app.session.execute("file.close",json!({})).unwrap();
    }
    fn link_edit(&mut self){
        let previous=self.pixels();
        self.app.run("edit.fill",json!({"color":"#bb4422"})).unwrap();
        let after=self.pixels();assert_ne!(previous,after);
        self.expected=Some(after);self.before=Some(previous);
        assert!(NativeEditor::dirty(self));
    }
    fn link_publish(&mut self,dir:&Path,revision:u64){
        assert!(matches!(revision,1|2));
        self.assert_edited();
        self.live_file(FileOperation::SaveNew,&dir.join(format!("source-{revision}.pcraft"))).unwrap();
        let state=self.app.session.active().unwrap();
        let bytes=photocraft_io::export(&state.doc,"artwork.png",&Default::default()).unwrap().bytes;
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n")&&bytes.len()<=1024*1024);
        let package=dir.parent().unwrap().join("linked-assets");
        let folder=package.join(format!("revision-{revision}"));
        std::fs::create_dir_all(&package).unwrap();std::fs::create_dir(&folder).unwrap();
        publish_fixture_bytes(Workspace::Photo,&folder.join("artwork.png"),&bytes).unwrap();
        assert!(!NativeEditor::dirty(self));
    }
    fn live_file(&mut self,op:FileOperation,path:&Path)->Result<(),FileFault>{document_service::execute(self,op,path)}
    fn close_restored(&mut self){
        self.assert_edited();assert!(!NativeEditor::dirty(self));
        self.app.session.execute("file.close",json!({})).unwrap();
        assert!(self.app.session.documents().is_empty());
    }
    fn m1_edit(&mut self){self.edit();self.assert_edited();}
    fn m1_save(&mut self,_:&Context,path:&Path){
        let collision=path.with_file_name("occupied.pcraft");
        std::fs::write(&collision,b"existing user bytes").unwrap();
        let id=self.app.session.active().unwrap().doc.id;
        let previous=self.app.session.active().unwrap().path.clone();
        // Exercise the actual adapter (not only the service's precheck).
        assert_eq!(LiveNativeDocument::save_new(self,&collision),Err(FileFault::AlreadyExists));
        assert_eq!(std::fs::read(&collision).unwrap(),b"existing user bytes");
        assert!(NativeEditor::dirty(self));
        assert_eq!(self.app.session.active().unwrap().doc.id,id);
        assert_eq!(self.app.session.active().unwrap().path,previous);
        self.assert_edited();
        self.live_file(FileOperation::SaveNew,path).unwrap();
        assert_eq!(self.app.session.active().unwrap().doc.id,id);
        assert_eq!(self.app.session.active().unwrap().path.as_deref(),path.to_str());
        assert!(!NativeEditor::dirty(self));self.assert_edited();
        // An actual upstream PNG export becomes a shared project asset.
        let state=self.app.session.active().unwrap();
        let bytes=photocraft_io::export(&state.doc,"shared.png",&Default::default()).unwrap().bytes;
        assert_eq!(photocraft_codecs::decode(&bytes).unwrap().data().to_vec(),self.pixels());
        std::fs::write(path.with_file_name("shared.png"),bytes).unwrap();
        println!("MOSAIC_M3_NATIVE_ASSET_EXPORT_PASS");
        println!("MOSAIC_M2_PHOTO_SAVE_ACK_PASS");
    }
    fn m1_open(&mut self,_:&Context,path:&Path){
        let invalid=path.with_file_name("invalid.pcraft");
        std::fs::write(&invalid,b"not a native PhotoCraft document").unwrap();
        let id=self.app.session.active().unwrap().doc.id;
        let previous=self.app.session.active().unwrap().path.clone();
        assert_eq!(self.live_file(FileOperation::ReopenSaved,&invalid),Err(FileFault::Native));
        assert_eq!(self.app.session.active().unwrap().doc.id,id);
        assert_eq!(self.app.session.active().unwrap().path,previous);
        assert!(!NativeEditor::dirty(self));self.assert_edited();
        println!("MOSAIC_M2_PHOTO_FAILED_OPEN_PRESERVED_PASS");
        // Open a second real native tab in the original UI-owned session, then
        // select each by native identity and prove independent edits.
        let name=path.to_str().unwrap().to_owned();
        let bytes=std::fs::read(path).unwrap();
        photocraft_engine::file_cmds::open_bytes_as(&mut self.app.session,&name,&bytes,Some("pcraft"),Some(name.clone())).unwrap();
        assert_eq!(self.app.session.documents().len(),2);
        let second=self.app.session.active().unwrap().doc.id;
        assert_ne!(id,second);
        assert_eq!(&self.pixels(),self.expected.as_ref().unwrap());
        self.app.run("layer.new.layer",json!({"name":"Independent second document"})).unwrap();
        self.app.run("edit.fill",json!({"color":"#EE3322"})).unwrap();
        let second_pixels=self.pixels();assert_ne!(&second_pixels,self.expected.as_ref().unwrap());
        let first_index=self.app.session.documents().iter().position(|d|d.doc.id==id).unwrap();
        assert!(self.app.session.set_active(first_index));
        assert_eq!(&self.pixels(),self.expected.as_ref().unwrap());
        assert!(!self.app.session.active().unwrap().is_dirty());
        let second_index=self.app.session.documents().iter().position(|d|d.doc.id==second).unwrap();
        assert!(self.app.session.set_active(second_index));
        assert_eq!(self.pixels(),second_pixels);
        assert!(self.app.session.active().unwrap().is_dirty());
        // Save the second tab before closing it; never implicitly discard edits.
        let copy=path.with_file_name("second.pcraft");
        LiveNativeDocument::save_new(self,&copy).unwrap();
        assert!(!self.app.session.active().unwrap().is_dirty());
        self.app.session.close(second_index).unwrap();
        assert!(self.app.session.set_active(0));self.assert_edited();
        println!("MOSAIC_M2_PHOTO_TWO_NATIVE_DOCUMENTS_PASS");
        self.live_file(FileOperation::ReopenSaved,path).unwrap();self.assert_edited();
    }
    fn m1_close(&mut self){self.close_restored();}
    fn shutdown(&mut self){self.app.on_exit();}
}

impl LiveNativeDocument for Editor{
    fn dirty(&self)->bool{NativeEditor::dirty(self)}
    fn save_new(&mut self,path:&Path)->Result<(),FileFault>{
        let name=path.to_str().ok_or(FileFault::InvalidPath)?.to_owned();
        // The original session serializes a copy without acknowledging a save.
        // The staging directory is exclusively owned by this private fixture.
        let stage=path.with_extension("mosaic-stage");
        std::fs::create_dir(&stage).map_err(|_|FileFault::Native)?;
        let result=(||{
            let source=stage.join("native.pcraft");
            let source_name=source.to_str().ok_or(FileFault::InvalidPath)?;
            self.app.session.execute("file.saveACopy",json!({"path":source_name})).map_err(|_|FileFault::Native)?;
            let selected=file_admission::SelectedFile::from_picker(Workspace::Photo,file_admission::PickPurpose::SaveNew,path.into()).map_err(|_|FileFault::InvalidPath)?;
            match save_publication::publish_new(Workspace::Photo,selected,&source,128*1024*1024){
                Ok(save_publication::Publication::Published(_))=>{
                    // Only durable publication may mark this authoritative document saved.
                    self.app.session.saved_to(name);Ok(())
                }
                Ok(save_publication::Publication::PublishedDurabilityUnknown(_))=>Err(FileFault::NotClean),
                Err(save_publication::SaveError::Io(e)) if e.kind()==std::io::ErrorKind::AlreadyExists=>Err(FileFault::AlreadyExists),
                Err(_)=>Err(FileFault::Native),
            }
        })();
        // A cleanup failure cannot turn a completed publication into an unpublished save.
        if let Err(e)=std::fs::remove_dir_all(&stage){eprintln!("private Photo staging cleanup: {e}");}
        result
    }
    fn reopen_saved(&mut self,path:&Path)->Result<(),FileFault>{
        let name=path.to_str().ok_or(FileFault::InvalidPath)?.to_owned();
        if self.app.session.documents().len()!=1{return Err(FileFault::Unsupported);}
        let old=self.app.session.active_index().ok_or(FileFault::Native)?;
        // Open the candidate in the SAME original session before closing anything.
        // The native .pcraft decoder admits a document only after parsing succeeds.
        use std::io::Read;
        let mut bytes=Vec::new();
        std::fs::File::open(path).map_err(|_|FileFault::Native)?.take(128*1024*1024+1).read_to_end(&mut bytes).map_err(|_|FileFault::Native)?;
        if bytes.len()>128*1024*1024{return Err(FileFault::Native);}
        if let Err(_)=photocraft_engine::file_cmds::open_bytes_as(&mut self.app.session,&name,&bytes,Some("pcraft"),Some(name.clone())){
            // A failed import must leave the original tab intact. No implicit discard.
            if self.app.session.documents().len()==1{self.app.session.set_active(old);}
            return Err(FileFault::Native);
        }
        if self.app.session.documents().len()!=2||self.app.session.active_index()==Some(old){return Err(FileFault::Native);}
        if self.app.session.active().is_none_or(|d|d.is_dirty()){return Err(FileFault::NotClean);}
        self.app.session.close(old).ok_or(FileFault::Native)?;
        Ok(())
    }
}
