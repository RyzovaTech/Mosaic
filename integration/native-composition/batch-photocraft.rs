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
    fn new(ctx:&Context,_:&Path)->Self{
        let mut session=Session::new();session.edit_prefs(|p|p.general.auto_show_home_screen=false);
        PhotocraftApp::setup_context(ctx,Default::default());
        let mut app=PhotocraftApp::with_context(ctx.clone(),session,Services::default());
        app.run("file.new",json!({"name":"Mosaic composition Photo","width":64,"height":64,"background":"white"})).unwrap();
        Self{app,expected:None,before:None}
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
        self.app.session.saved_to(name.clone());assert!(!self.dirty());
        self.app.session.execute("file.close",json!({})).unwrap();assert!(self.app.session.documents().is_empty());
        let bytes=std::fs::read(path).unwrap();
        photocraft_engine::file_cmds::open_bytes_as(&mut self.app.session,&name,&bytes,None,Some(name.clone())).unwrap();
        self.assert_edited();assert!(!self.dirty());
        self.app.session.execute("file.close",json!({})).unwrap();
    }
    fn shutdown(&mut self){self.app.on_exit();}
}
