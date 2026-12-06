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
    fn m1_save(&mut self,_:&Context,path:&Path){self.live_file(FileOperation::SaveNew,path).unwrap();self.assert_edited();}
    fn m1_open(&mut self,_:&Context,path:&Path){self.live_file(FileOperation::ReopenSaved,path).unwrap();self.assert_edited();}
    fn m1_close(&mut self){self.close_restored();}
    fn shutdown(&mut self){self.0.on_exit();}
}

impl LiveNativeDocument for Editor{
    fn dirty(&self)->bool{NativeEditor::dirty(self)}
    fn save_new(&mut self,path:&Path)->Result<(),FileFault>{
        self.0.session.execute("file.saveAs",json!({"path":path})).map_err(|_|FileFault::Native)?;Ok(())
    }
    fn reopen_saved(&mut self,path:&Path)->Result<(),FileFault>{
        self.0.session.execute("file.closeProject",json!({"force":false})).map_err(|_|FileFault::Native)?;
        self.0.session.execute("file.open",json!({"path":path})).map_err(|_|FileFault::Native)?;Ok(())
    }
}
