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
    fn link_apply(&mut self,dir:&Path,revision:u64){
        assert!(matches!(revision,1|2));
        let path=dir.parent().unwrap().join("linked-assets").join(format!("revision-{revision}")).join("artwork.png");
        assert!(path.is_file()&&!NativeEditor::dirty(self),"committed source and clean target required");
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
        assert!(!saved.exists());s.execute("file.saveAs",json!({"path":saved})).unwrap();assert!(saved.is_file()&&!s.is_dirty());
    }
    fn link_reopen(&mut self,dir:&Path){
        let s=&mut self.0.session;
        assert!(!s.is_dirty());let before=s.execute("sequence.inspect",json!({})).unwrap();
        s.execute("file.closeProject",json!({"force":false})).unwrap();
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
