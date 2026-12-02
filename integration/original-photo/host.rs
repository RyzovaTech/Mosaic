//! Private acceptance experiment: original frontend in a Mosaic-owned host.
//! Staged in the original desktop crate so its pinned GUI types remain intact.
use eframe::{App,Frame};
use egui::{Context,RawInput,Ui,ViewportCommand};
use photocraft_engine::Session;
use photocraft_ui_egui::{PhotocraftApp,Services};
use serde_json::json;
use std::path::Path;
#[path="mosaic_chrome/workspace.rs"] mod workspace;
use workspace::Workspace;
#[path="mosaic_chrome/chrome.rs"] mod chrome;
use chrome::{Chrome,Page,NativeDocument,Snapshot,CloseState};
#[path="mosaic_chrome/surface.rs"] mod surface;
use surface::{SurfaceRegistry,SurfaceId,Extent};

struct OriginalPhotoHost{
    editor:Box<PhotocraftApp>,
    chrome:Chrome,
    surface:SurfaceRegistry,
    surface_id:SurfaceId,
    chooser:bool,
    workspace_message:String,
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
        let mut chrome=Chrome::new(&[Workspace::Photo]);
        chrome.open(Workspace::Photo).expect("available original editor");
        let mut surface=SurfaceRegistry::default();
        let surface_id=surface.attach(Workspace::Photo,Extent{width:1440,height:900}).unwrap();surface.focus(Some(surface_id)).unwrap();
        Self{editor,chrome,surface,surface_id,chooser:false,workspace_message:String::new(),close_refused:false,frames:0,smoke,smoke_done:false}
    }
    fn photo_visible(&self)->bool{self.chrome.active()==Page::Editor(Workspace::Photo)}
    fn snapshot(&self)->Option<Snapshot>{
        let docs=self.editor.session.documents().iter().map(|d|NativeDocument{id:d.doc.id.0,title:d.doc.name.clone(),dirty:d.is_dirty()}).collect();
        Snapshot::new(docs,self.editor.session.active().map(|d|d.doc.id.0))
    }
    fn close_workspace(&mut self){
        // This experiment has no certified job-idle seam. Until R.4 audits that seam,
        // never claim an empty session can be destroyed. Nonempty and unknown refuse.
        let state=match self.snapshot(){Some(s) if !s.documents().is_empty()=>CloseState::DocumentsPresent,_=>CloseState::Unknown};
        if let Err(e)=self.chrome.close(Workspace::Photo,state){self.workspace_message=format!("Workspace close refused: {e:?}. Close native documents first; host shutdown integration is pending.");}
    }
    fn navigation(&mut self,ui:&mut Ui){
        let mut page=None;let mut close=false;let mut open=None;
        ui.horizontal(|ui|{
            ui.heading("Mosaic");
            ui.separator();
            if ui.selectable_label(self.chrome.active()==Page::Home,"Mosaic Home").clicked(){page=Some(Page::Home);}
            for &w in self.chrome.open_tabs(){
                let label=format!("{} workspace",w.name());
                if ui.selectable_label(self.chrome.active()==Page::Editor(w),label).clicked(){page=Some(Page::Editor(w));}
                if w==Workspace::Photo&&ui.button("Close Photo workspace").clicked(){close=true;}
            }
            if ui.button("+ Workspace").clicked(){self.chooser=!self.chooser;}
        });
        if let Some(page)=page{self.chrome.focus(page).expect("open workspace");self.chooser=false;self.workspace_message.clear();}
        if close{self.close_workspace();}
        if self.chooser{
            ui.horizontal_wrapped(|ui|{
                for w in Workspace::ALL{
                    let available=self.chrome.available(w);
                    let label=if available{w.name().to_owned()}else{format!("{} (not integrated)",w.name())};
                    if ui.add_enabled(available,egui::Button::new(label)).clicked(){open=Some(w);}
                }
            });
        }
        if let Some(w)=open{self.chrome.open(w).expect("available workspace");self.chooser=false;}
        self.surface.focus(if self.photo_visible(){Some(self.surface_id)}else{None}).expect("attached native surface");
        if let Some(s)=self.snapshot(){
            ui.horizontal(|ui|{
                ui.label(format!("{} native Photo documents",s.documents().len()));
                if s.dirty(){ui.label("Unsaved changes");}
            });
        }else{ui.label("Native document state unavailable");}
        if !self.workspace_message.is_empty(){ui.label(&self.workspace_message);}
    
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
        if self.photo_visible()&&self.surface.accepts_input(self.surface_id).is_ok(){self.editor.raw_input_hook(ctx,raw);}
    }
    fn logic(&mut self,ctx:&Context,frame:&mut Frame){
        self.guard_native_close(ctx);
        if self.photo_visible(){self.editor.logic(ctx,frame);}
        self.guard_native_close(ctx);
    }
    fn ui(&mut self,ui:&mut Ui,frame:&mut Frame){
        let ctx=ui.ctx().clone();
        // The host owns navigation; every original editor control is drawn by the
        // upstream App, in the same window and with its authoritative Session.
        self.navigation(ui);
        if ui.button("Close Mosaic proof").clicked(){self.request_close(&ctx);}
        if self.close_refused{ui.label("Host close refused: unsaved native document.");}
        ui.separator();
        if self.photo_visible(){
            // Reuse the native document strip as sub-tabs; never create a second copy.
            ui.scope(|editor_ui|{self.editor.ui(editor_ui,frame);});
        }else{
            ui.heading("Mosaic Home");
            ui.label("Your creative workspaces. Select Photo above to return to its existing native documents.");
            ui.label("Original frontend integration experiment — other editors are not loaded.");
        }
        self.guard_native_close(&ctx);
        self.frames+=1;
        if self.smoke&&!self.smoke_done{
            if self.frames==2{self.chrome.focus(Page::Home).unwrap();}
            if self.frames==4{self.chrome.focus(Page::Editor(Workspace::Photo)).unwrap();}
            if self.frames>=8{
                assert!(self.photo_visible());assert_eq!(self.snapshot().unwrap().documents().len(),1);
                let dir=std::env::var_os("MOSAIC_PROOF_DIR").expect("private proof directory");
                self.save_reopen_fixture(&std::path::PathBuf::from(dir).join("window-roundtrip.pcraft"));
                self.smoke_done=true;
                println!("MOSAIC_ORIGINAL_PHOTO_WINDOW_PASS original frontend drawn in host window; native fixture roundtrip");
                println!("MOSAIC_NATIVE_SHELL_WINDOW_PASS Home and Photo in the same native host");
                self.request_close(&ctx);
            }else{ctx.request_repaint();}
        }
    }
    fn on_exit(&mut self){
        self.editor.on_exit();
        self.surface.detach(self.surface_id).expect("native host exited");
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

#[cfg(test)]
mod shell_tests{
    use super::*;
    use egui_kittest::{Harness,kittest::{Queryable,NodeT}};
    #[test]
    fn native_workspace_and_document_switching(){
        let mut h=Harness::builder().with_size(egui::vec2(1440.0,900.0)).with_max_steps(64)
            .build_eframe(|cc|OriginalPhotoHost::new(&cc.egui_ctx,false));
        h.run_steps(6);
        let first=h.state().snapshot().unwrap().active().unwrap();
        h.state_mut().editor.run("layer.new.layer",json!({"name":"First document layer"})).unwrap();
        h.state_mut().editor.run("edit.fill",json!({"color":"#336699"})).unwrap();
        let pixels_first=h.state().pixels();
        h.state_mut().editor.run("file.new",json!({"name":"Mosaic native second","width":64,"height":64,"background":"white"})).unwrap();
        h.run_steps(6);
        let second=h.state().snapshot().unwrap().active().unwrap();assert_ne!(first,second);
        assert_eq!(h.state().snapshot().unwrap().documents().len(),2);
        let pixels_second=h.state().pixels();assert_ne!(pixels_first,pixels_second);
        {
            // The original Tab contains its own Close button with the same title.
            // Match the native accessibility Tab role, not its child Button.
            let mut matches=h.query_all_by_label_contains("Mosaic host proof @").filter(|n|n.accesskit_node().role()==egui::accesskit::Role::Tab);
            let tab=matches.next().expect("original first document sub-tab");
            assert!(matches.next().is_none(),"unique native document tab");tab.click();
        }
        h.run_steps(6);
        assert_eq!(h.state().snapshot().unwrap().active(),Some(first));assert_eq!(h.state().pixels(),pixels_first);
        h.get_by_label("Close Photo workspace").click();h.run_steps(3);
        assert!(h.state().workspace_message.contains("DocumentsPresent"));assert!(h.state().photo_visible());
        h.get_by_label("Mosaic Home").click();h.run_steps(4);
        assert_eq!(h.state().chrome.active(),Page::Home);
        assert!(h.query_all_by_label_contains("Create a new layer").next().is_none(),"hidden editor not painted");
        assert_eq!(h.state().snapshot().unwrap().active(),Some(first));
        assert_eq!(h.state().snapshot().unwrap().documents().len(),2);assert!(h.state().snapshot().unwrap().dirty());
        h.get_by_label("Photo workspace").click();h.run_steps(6);
        assert!(h.state().photo_visible());
        assert_eq!(h.state().snapshot().unwrap().active(),Some(first));assert_eq!(h.state().pixels(),pixels_first);
        {
            // The original Tab contains its own Close button with the same title.
            // Match the native accessibility Tab role, not its child Button.
            let mut matches=h.query_all_by_label_contains("Mosaic native second @").filter(|n|n.accesskit_node().role()==egui::accesskit::Role::Tab);
            let tab=matches.next().expect("original second document sub-tab");
            assert!(matches.next().is_none(),"unique native document tab");tab.click();
        }
        h.run_steps(6);
        assert_eq!(h.state().snapshot().unwrap().active(),Some(second));assert_eq!(h.state().pixels(),pixels_second);
        assert!(h.query_all_by_label_contains("Create a new layer").next().is_some());
        println!("MOSAIC_NATIVE_SHELL_TABS_PASS host navigation, original native sub-tabs, two independent documents, preserved state and close refusal");
    }
}
