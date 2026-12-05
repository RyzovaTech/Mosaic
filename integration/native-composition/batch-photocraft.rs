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
    fn dirty(&self)->bool{self.app.session.documents().iter().any(|d|d.is_dirty())}
    fn edit(&mut self){
        let before=self.pixels();
        self.app.run("layer.new.layer",json!({"name":"Composition proof layer"})).unwrap();
        self.app.run("edit.fill",json!({"color":"#336699"})).unwrap();
        let after=self.pixels();assert_ne!(before,after);self.expected=Some(after);self.before=Some(before);
    }
    fn assert_edited(&mut self){assert_eq!(&self.pixels(),self.expected.as_ref().unwrap());assert_eq!(self.app.session.documents().len(),1);}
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
        use std::io::Write;
        let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(folder.join("artwork.png")).unwrap();
        file.write_all(&bytes).unwrap();file.sync_all().unwrap();
        assert!(!NativeEditor::dirty(self));
    }
    fn live_file(&mut self,op:FileOperation,path:&Path)->Result<(),FileFault>{document_service::execute(self,op,path)}
    fn close_restored(&mut self){
        self.assert_edited();assert!(!NativeEditor::dirty(self));
        self.app.session.execute("file.close",json!({})).unwrap();
        assert!(self.app.session.documents().is_empty());
    }
    fn shutdown(&mut self){self.app.on_exit();}
}

impl LiveNativeDocument for Editor{
    fn dirty(&self)->bool{NativeEditor::dirty(self)}
    fn save_new(&mut self,path:&Path)->Result<(),FileFault>{
        let name=path.to_str().ok_or(FileFault::InvalidPath)?.to_owned();
        self.app.session.execute("file.saveACopy",json!({"path":name})).map_err(|_|FileFault::Native)?;
        if !path.is_file(){return Err(FileFault::MissingFile);}
        self.app.session.saved_to(name);Ok(())
    }
    fn reopen_saved(&mut self,path:&Path)->Result<(),FileFault>{
        let name=path.to_str().ok_or(FileFault::InvalidPath)?.to_owned();
        let bytes=std::fs::read(path).map_err(|_|FileFault::Native)?;
        self.app.session.execute("file.close",json!({})).map_err(|_|FileFault::Native)?;
        photocraft_engine::file_cmds::open_bytes_as(&mut self.app.session,&name,&bytes,None,Some(name.clone())).map_err(|_|FileFault::Native)?;
        Ok(())
    }
}
