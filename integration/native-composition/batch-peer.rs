//! R.12 batch fixture peer; independently pinned original live frontend.
#![cfg(target_os="linux")]
use eframe::{App,Frame};
use egui::{Context,RawInput,Ui,ViewportCommand};
use std::{path::{Path,PathBuf},time::{Duration,Instant}};
use winit::raw_window_handle::{HasWindowHandle,RawWindowHandle};
use winit::platform::x11::EventLoopBuilderExtX11;
#[path="mosaic_composition/editor.rs"] mod editor;
use editor::Editor;
#[path="mosaic_composition/workspace.rs"] mod workspace;
use workspace::Workspace;
#[path="mosaic_composition/document_service.rs"] mod document_service;
use document_service::{FileOperation,FileFault,LiveNativeDocument};

trait NativeEditor: Sized {
    const WORKSPACE:Workspace;
    const NAME:&'static str;
    fn new(ctx:&Context,dir:&Path)->Self;
    fn raw(&mut self,ctx:&Context,raw:&mut RawInput);
    fn logic(&mut self,ctx:&Context,frame:&mut Frame);
    fn draw(&mut self,ui:&mut Ui,frame:&mut Frame);
    fn dirty(&self)->bool;
    fn edit(&mut self){panic!("not a staged edit fixture");}
    fn assert_edited(&mut self){panic!("not a staged edit fixture");}
    fn gesture(&mut self)->&'static str{"unsupported"}
    fn verify_fixture(&mut self,ctx:&Context,dir:&Path);
    fn close_restored(&mut self){panic!("not a restart fixture");}
    fn live_file(&mut self,_:FileOperation,_:&Path)->Result<(),FileFault>{Err(FileFault::Unsupported)}
    fn link_edit(&mut self){panic!("unsupported fixture source");}
    fn link_publish(&mut self,_:&Path,_:u64){panic!("unsupported fixture source");}
    fn link_apply(&mut self,_:&Path,_:u64){panic!("unsupported fixture target");}
    fn link_reopen(&mut self,_:&Path){panic!("unsupported fixture target");}
    fn shutdown(&mut self);
}
fn publish(dir:&Path,name:&str,value:&str){
    let tmp=dir.join(format!("{name}.tmp"));
    std::fs::write(&tmp,value).expect("private peer record");
    std::fs::rename(tmp,dir.join(name)).expect("publish peer record");
}
fn wait_attach(dir:&Path){
    let deadline=Instant::now()+Duration::from_secs(45);
    while !dir.join("attached").is_file(){
        assert!(Instant::now()<deadline,"parent attachment timed out");
        std::thread::sleep(Duration::from_millis(20));
    }
}
struct Peer{
    editor:Editor,dir:PathBuf,seq:u64,frames:u64,pointer:u64,keys:u64,edited:bool,finished:bool,
}
impl Peer {
    fn command(&mut self,ctx:&Context){
        let file=self.dir.join("request");
        let Ok(meta)=std::fs::metadata(&file) else{return};
        assert!(meta.is_file()&&meta.len()<=64,"bounded private request");
        let req=std::fs::read_to_string(&file).expect("request");
        assert!(req.len()<=64,"invalid proof request");
        let (seq,op)=req.trim().split_once(' ').expect("sequence and operation");
        let seq:u64=seq.parse().expect("sequence");
        if seq==self.seq{return;}
        assert_eq!(seq,self.seq+1,"out of order proof request");
        let status=match op{
            "state"=>{if self.edited{self.editor.assert_edited();}"state"},
            "edit"=>{assert!(!self.edited);self.editor.edit();self.editor.assert_edited();assert!(NativeEditor::dirty(&self.editor));self.edited=true;"edited"},
            "close"=>{assert!(NativeEditor::dirty(&self.editor),"test must exercise dirty refusal");"refused"},
            "probe"=>self.editor.gesture(),
            "link_edit"|"link_publish_1"|"link_publish_2"|"link_apply_1"|"link_apply_2"|"link_reopen"=>{
                assert!(self.dir.parent().unwrap().join("link-fixture").is_file()&&self.edited,"private edited link fixture only");
                match op{
                    "link_edit"=>{self.editor.link_edit();"link_edited"},
                    "link_publish_1"|"link_publish_2"=>{self.editor.link_publish(&self.dir,if op.ends_with('1'){1}else{2});"link_published"},
                    "link_apply_1"|"link_apply_2"=>{self.editor.link_apply(&self.dir,if op.ends_with('1'){1}else{2});"link_applied"},
                    "link_reopen"=>{self.editor.link_reopen(&self.dir);"link_reopened"},
                    _=>unreachable!(),
                }
            },
            "save_live"|"reopen_live"=>{
                let name=match Editor::WORKSPACE{Workspace::Photo=>"live-save.pcraft",Workspace::Film=>"live-save.fcproj",_=>panic!("unsupported live file fixture")};
                let op=if op=="save_live"{FileOperation::SaveNew}else{FileOperation::ReopenSaved};
                assert!(self.edited,"real native edit required");
                self.editor.live_file(op,&self.dir.join(name)).expect("native file boundary");
                self.editor.assert_edited();assert!(!NativeEditor::dirty(&self.editor));
                if op==FileOperation::SaveNew{"live_saved"}else{"live_reopened"}
            },
            "save_close"=>{assert!(self.edited);self.editor.assert_edited();self.editor.verify_fixture(ctx,&self.dir);assert!(!NativeEditor::dirty(&self.editor));self.finished=true;"saved"},
            "restored_close"=>{assert!(self.dir.join("restored-input").is_dir());assert!(!self.edited);self.editor.close_restored();assert!(!NativeEditor::dirty(&self.editor));self.finished=true;"saved"},
            "verify_close"=>{assert!(!self.edited);self.editor.verify_fixture(ctx,&self.dir);assert!(!NativeEditor::dirty(&self.editor));self.finished=true;"saved"},
            _=>panic!("unsupported proof operation"),
        };
        self.seq=seq;
        publish(&self.dir,"reply",&format!("{seq} {status} {} {} {} {} {}\n",self.frames,self.pointer,self.keys,u8::from(NativeEditor::dirty(&self.editor)),u8::from(self.edited)));
        if self.finished{ctx.send_viewport_cmd(ViewportCommand::Close);}
    }
}
impl App for Peer{
    fn raw_input_hook(&mut self,ctx:&Context,raw:&mut RawInput){
        self.pointer+=raw.events.iter().filter(|event|matches!(event,egui::Event::PointerMoved(_)|egui::Event::PointerButton{..})).count() as u64;
        self.keys+=raw.events.iter().filter(|event|matches!(event,egui::Event::Key{..})).count() as u64;
        // Verify a real OS clipboard text paste reached the original focused
        // peer. Only the exact synthetic fixture marker is acknowledged; no
        // arbitrary user clipboard contents are collected or written.
        if self.dir.parent().unwrap().join("link-fixture").is_file()&&
            raw.events.iter().any(|event|matches!(event,egui::Event::Paste(text) if text=="Mosaic clipboard fixture")){
            publish(&self.dir,"clipboard-fixture","received\n");
        }
        self.editor.raw(ctx,raw);
    }
    fn logic(&mut self,ctx:&Context,frame:&mut Frame){
        if self.finished{return;}
        if ctx.input(|i|i.viewport().close_requested()){ctx.send_viewport_cmd(ViewportCommand::CancelClose);}
        self.editor.logic(ctx,frame);
    }
    fn ui(&mut self,ui:&mut Ui,frame:&mut Frame){
        if self.finished{return;}
        let ctx=ui.ctx().clone();
        // Only the original editor draws here. Mosaic's test tab bar is in the parent.
        self.editor.draw(ui,frame);
        self.frames+=1;
        if self.frames==1{publish(&self.dir,"drawn","1\n");}
        self.command(&ctx);
        if !self.finished{ctx.request_repaint_after(Duration::from_millis(40));}
    }
    EXIT_HOOK
        assert!(self.finished&&!NativeEditor::dirty(&self.editor),"unexpected peer exit");
        self.editor.shutdown();
        publish(&self.dir,"exit","clean\n");
        println!("MOSAIC_COMPOSITION_PEER_EXIT_PASS");
    }
}
fn main()->eframe::Result{
    assert!(std::env::args().any(|a|a=="--private-composition-peer"));
    let dir=PathBuf::from(std::env::var_os("MOSAIC_PEER_DIR").expect("private proof directory"));
    assert!(dir.is_absolute()&&dir.is_dir());
    let options=eframe::NativeOptions{
        viewport:egui::ViewportBuilder::default().with_title("Mosaic private rendering peer").with_decorations(false).with_visible(false).with_inner_size([1280.0,800.0]),
        event_loop_builder:Some(Box::new(|builder|{builder.with_x11();})),
        ..Default::default()
    };
    eframe::run_native("Mosaic private rendering peer",options,Box::new(move|cc|{
        let xid=match cc.window_handle().expect("native X11 handle").as_raw(){
            RawWindowHandle::Xlib(h)=>h.window as u64,
            RawWindowHandle::Xcb(h)=>u64::from(h.window.get()),
            _=>panic!("non-X11 backend"),
        };
        assert!(xid!=0);
        publish(&dir,"xid",&format!("{xid}\n"));
        // The parent verifies the peer has never been mapped as a top-level window,
        // then attaches it to its private slot before allowing any editor paint.
        wait_attach(&dir);
        cc.egui_ctx.set_embed_viewports(true);
        let editor=Editor::new(&cc.egui_ctx,&dir);
        cc.egui_ctx.set_embed_viewports(true);
        cc.egui_ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        cc.egui_ctx.request_repaint();
        Ok(Box::new(Peer{editor,dir,seq:0,frames:0,pointer:0,keys:0,edited:false,finished:false}))
    }))
}
