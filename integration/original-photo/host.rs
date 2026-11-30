//! Private acceptance experiment: original frontend in a Mosaic-owned host.
//! Staged in the original desktop crate so its pinned GUI types remain intact.
use eframe::{App,Frame};
use egui::{Context,RawInput,Ui,ViewportCommand};
use photocraft_engine::Session;
use photocraft_ui_egui::{PhotocraftApp,Services};
use serde_json::json;
use std::path::Path;

struct OriginalPhotoHost{
    editor:Box<PhotocraftApp>,
    close_refused:bool,
    frames:usize,
    smoke:bool,
    smoke_done:bool,
}
impl OriginalPhotoHost{
    fn new(ctx:&Context,smoke:bool)->Self{
        let mut session=Session::new();
        session.edit_prefs(|p|p.general.auto_show_home_screen=false);
        PhotocraftApp::setup_context(ctx,Default::default());
        // No upstream desktop settings store, updater, native file service or
        // external control listener is installed by this proof.
        let mut editor=PhotocraftApp::with_context(ctx.clone(),session,Services::default());
        editor.run("file.new",json!({"name":"Mosaic host proof","width":64,"height":64,"background":"white"})).expect("native fixture");
        Self{editor,close_refused:false,frames:0,smoke,smoke_done:false}
    }
    fn dirty(&self)->bool{self.editor.session.documents().iter().any(|d|d.is_dirty())}
    fn request_close(&mut self,ctx:&Context){
        self.close_refused=self.dirty();
        if self.close_refused{ctx.request_repaint();}
        else{ctx.send_viewport_cmd(ViewportCommand::Close);}
    }
    fn guard_native_close(&mut self,ctx:&Context){
        if ctx.input(|i|i.viewport().close_requested())&&self.dirty(){
            self.close_refused=true;
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
    }
    fn pixels(&self)->Vec<u8>{
        let state=self.editor.session.active().expect("active native document");
        let bytes=photocraft_io::export(&state.doc,"proof.png",&Default::default()).expect("native PNG").bytes;
        photocraft_codecs::decode(&bytes).expect("decode native PNG").data().to_vec()
    }
    // Test fixture only; this is not a production file service or UI Save implementation.
    fn save_reopen_fixture(&mut self,path:&Path){
        assert!(path.is_absolute()&&!path.exists());
        let name=path.to_str().expect("UTF8 fixture path").to_owned();
        let pixels=self.pixels();
        self.editor.session.execute("file.saveACopy",json!({"path":name})).expect("native save");
        assert!(path.is_file());
        self.editor.session.saved_to(name.clone());
        assert!(!self.dirty());
        self.editor.session.execute("file.close",json!({})).expect("native close");
        assert!(self.editor.session.documents().is_empty());
        let bytes=std::fs::read(path).expect("read saved native fixture");
        photocraft_engine::file_cmds::open_bytes_as(&mut self.editor.session,&name,&bytes,None,Some(name.clone())).expect("native reopen");
        assert_eq!(self.editor.session.documents().len(),1);
        assert!(!self.dirty());
        assert_eq!(self.pixels(),pixels,"saved/reopened native pixels");
    }
}
impl App for OriginalPhotoHost{
    fn raw_input_hook(&mut self,ctx:&Context,raw:&mut RawInput){
        self.editor.raw_input_hook(ctx,raw);
    }
    fn logic(&mut self,ctx:&Context,frame:&mut Frame){
        self.guard_native_close(ctx);
        self.editor.logic(ctx,frame);
        self.guard_native_close(ctx);
    }
    fn ui(&mut self,ui:&mut Ui,frame:&mut Frame){
        let ctx=ui.ctx().clone();
        // The host owns navigation; every original editor control is drawn by the
        // upstream App, in the same window and with its authoritative Session.
        ui.horizontal(|ui|{
            ui.heading("Mosaic");
            ui.separator();
            ui.label("Photo workspace — original frontend proof");
            if ui.button("Close Mosaic proof").clicked(){self.request_close(&ctx);}
        });
        if self.close_refused{ui.label("Host close refused: unsaved native document.");}
        ui.separator();
        ui.scope(|editor_ui|{self.editor.ui(editor_ui,frame);});
        self.guard_native_close(&ctx);
        self.frames+=1;
        if self.smoke&&!self.smoke_done{
            if self.frames>=8{
                let dir=std::env::var_os("MOSAIC_PROOF_DIR").expect("private proof directory");
                self.save_reopen_fixture(&std::path::PathBuf::from(dir).join("window-roundtrip.pcraft"));
                self.smoke_done=true;
                println!("MOSAIC_ORIGINAL_PHOTO_WINDOW_PASS original frontend drawn in host window; native fixture roundtrip");
                self.request_close(&ctx);
            }else{ctx.request_repaint();}
        }
    }
    fn on_exit(&mut self){
        self.editor.on_exit();
        if self.smoke{assert!(self.smoke_done);println!("MOSAIC_ORIGINAL_PHOTO_EXIT_PASS");}
    }
}
fn main()->eframe::Result{
    assert!(std::env::args().any(|a|a=="--private-proof-window"),"private proof only");
    assert!(std::env::var_os("MOSAIC_PROOF_DIR").is_some(),"private proof directory");
    let options=eframe::NativeOptions{
        viewport:egui::ViewportBuilder::default().with_inner_size([1440.0,900.0]).with_title("Mosaic — Original frontend proof"),
        ..Default::default()
    };
    eframe::run_native("Mosaic — Original frontend proof",options,Box::new(|cc|Ok(Box::new(OriginalPhotoHost::new(&cc.egui_ctx,true)))))
}

#[cfg(test)]
mod tests{
    use super::*;
    use egui_kittest::{Harness,kittest::Queryable};
    #[test]
    fn original_panel_gesture_edits_hosted_session(){
        let mut h=Harness::builder().with_size(egui::vec2(1440.0,900.0)).with_max_steps(64)
            .build_eframe(|cc|OriginalPhotoHost::new(&cc.egui_ctx,false));
        h.run_steps(6);
        assert_eq!(h.state().editor.session.documents().len(),1);
        assert!(h.query_all_by_label_contains("Move Tool").next().is_some(),"original toolbar present");
        let close_rect=h.get_by_label("Close Mosaic proof").rect();
        let before=h.state().editor.session.active().unwrap().doc.layers.len();
        let layer=h.query_by_label_contains("Create a new layer").expect("original Layers panel");
        assert!(layer.rect().min.y>close_rect.max.y,"host navigation and original panel have separate layout regions");
        layer.click();
        h.run_steps(6);
        assert_eq!(h.state().editor.session.active().unwrap().doc.layers.len(),before+1,"original panel click mutated the same native session");
        assert!(h.state().dirty());
        h.get_by_label("Close Mosaic proof").click();
        h.run_steps(3);
        assert!(h.state().close_refused&&h.state().dirty(),"host refuses dirty close");
        let before=h.state().pixels();
        h.state_mut().editor.run("edit.fill",json!({"color":"#336699"})).expect("original command dispatch");
        h.run_steps(4);
        let after=h.state().pixels();assert_ne!(before,after,"native pixel change");
        let dir=tempfile::tempdir().unwrap();
        h.state_mut().save_reopen_fixture(&dir.path().join("original-ui.pcraft"));
        h.run_steps(4);
        assert_eq!(h.state().pixels(),after);
        assert!(!h.state().dirty());
        assert_eq!(h.state().editor.session.documents().len(),1);
        assert!(h.query_all_by_label_contains("Create a new layer").next().is_some());
        println!("MOSAIC_ORIGINAL_PHOTO_GESTURE_PASS original Layers panel click, shared Session, dirty refusal, native pixel persistence");
    }
}
