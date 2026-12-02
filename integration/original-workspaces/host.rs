//! Private compatibility harness. Each build links one original frontend under its own lock.
//! Not a cross-process compositor, launcher, or release application.
use eframe::{App,Frame};
use egui::{Context,RawInput,Ui,ViewportCommand};
use std::path::{Path,PathBuf};
#[path="mosaic_host/workspace.rs"] mod workspace;
use workspace::Workspace;
#[path="mosaic_host/chrome.rs"] mod chrome;
use chrome::{Chrome,Page};
#[path="mosaic_host/surface.rs"] mod surface;
use surface::{SurfaceRegistry,Extent,SurfaceId};
#[path="mosaic_host/engine.rs"] mod engine;

trait NativeEditor: Sized {
    const WORKSPACE:Workspace;
    const NAME:&'static str;
    fn new(ctx:&Context,dir:&Path)->Self;
    fn raw(&mut self,ctx:&Context,raw:&mut RawInput);
    fn logic(&mut self,ctx:&Context,frame:&mut Frame);
    fn draw(&mut self,ui:&mut Ui,frame:&mut Frame);
    fn dirty(&self)->bool;
    fn verify_fixture(&mut self,ctx:&Context,dir:&Path);
    fn shutdown(&mut self);
}
struct Host {
    editor:engine::Editor,
    nav:Chrome,
    surface:SurfaceRegistry,
    id:SurfaceId,
    dir:PathBuf,
    frame:u64,
    painted:u64,
    complete:bool,
}
impl Host{
    fn new(ctx:&Context,dir:PathBuf)->Self{
        let editor=engine::Editor::new(ctx,&dir);
        let w=engine::Editor::WORKSPACE;
        let mut nav=Chrome::new(&[w]);nav.open(w).unwrap();
        let mut surface=SurfaceRegistry::default();
        let id=surface.attach(w,Extent{width:1440,height:900}).unwrap();surface.focus(Some(id)).unwrap();
        Self{editor,nav,surface,id,dir,frame:0,painted:0,complete:false}
    }
    fn visible(&self)->bool{self.nav.active()==Page::Editor(engine::Editor::WORKSPACE)}
    fn focus(&mut self,page:Page){
        self.nav.focus(page).unwrap();self.surface.focus(if self.visible(){Some(self.id)}else{None}).unwrap();
    }
    fn exit(&mut self){
        assert!(self.complete,"proof stopped before verified native fixture");
        assert!(!self.editor.dirty(),"dirty native fixture at exit");
        self.editor.shutdown();self.surface.detach(self.id).unwrap();
        println!("MOSAIC_HOST_EXIT_PASS {}",engine::Editor::NAME);
    }
}
impl App for Host {
    fn raw_input_hook(&mut self,ctx:&Context,raw:&mut RawInput){
        if self.visible()&&!self.complete&&self.surface.accepts_input(self.id).is_ok(){self.editor.raw(ctx,raw);}
    }
    fn logic(&mut self,ctx:&Context,frame:&mut Frame){
        if ctx.input(|i|i.viewport().close_requested())&&!self.complete{ctx.send_viewport_cmd(ViewportCommand::CancelClose);}
        if self.visible()&&!self.complete{self.editor.logic(ctx,frame);}
    }
    fn ui(&mut self,ui:&mut Ui,frame:&mut Frame){
        let ctx=ui.ctx().clone();
        if self.complete{return;}
        ui.horizontal(|ui|{
            ui.heading("Mosaic");ui.separator();
            ui.label("Private original workspace proof");ui.label(engine::Editor::NAME);
        });
        ui.separator();
        if self.visible(){
            // Original native content, no substitute preview or rebuilt tool panel.
            ui.scope(|ui|self.editor.draw(ui,frame));
            let size=ctx.input(|i|i.viewport().inner_rect.map(|r|r.size()).unwrap_or(egui::vec2(1440.0,900.0)));
            let extent=Extent{width:size.x.max(1.0).round() as u32,height:size.y.max(1.0).round() as u32};
            self.surface.resize(self.id,extent).unwrap();
            self.painted+=1;self.surface.frame(self.id,self.painted,extent).unwrap();
        }else{
            ui.heading("Mosaic Home");
            ui.label("Original editor remains owned by its native session.");
            assert!(self.surface.accepts_input(self.id).is_err());
        }
        self.frame+=1;
        // Controlled fixture only; no production background suspension policy.
        if self.frame==8{self.focus(Page::Home);}
        if self.frame==11{self.focus(Page::Editor(engine::Editor::WORKSPACE));}
        if self.frame>=24{
            assert!(self.visible()&&self.painted>=16);
            self.editor.verify_fixture(&ctx,&self.dir);
            assert!(!self.editor.dirty());
            self.complete=true;
            println!("MOSAIC_HOST_FIXTURE_PASS {}",engine::Editor::NAME);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }else{ctx.request_repaint();}
    }
    EXIT_HOOK
}
fn main()->eframe::Result{
    assert!(std::env::args().any(|a|a=="--private-proof-window"));
    let dir=PathBuf::from(std::env::var_os("MOSAIC_PROOF_DIR").expect("private directory"));
    assert!(dir.is_absolute()&&dir.is_dir());
    let options=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_title("Mosaic — native workspace proof").with_inner_size([1440.0,900.0]),..Default::default()};
    eframe::run_native("Mosaic — native workspace proof",options,Box::new(move|cc|Ok(Box::new(Host::new(&cc.egui_ctx,dir)))))
}
