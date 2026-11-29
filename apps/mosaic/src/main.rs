mod controller;
mod preview;
use controller::{Action,Controller,extension};
use eframe::egui;
use mosaic_core::{Workspace,adapter::{Capability,ClosePolicy}};
use std::{path::PathBuf,time::Duration};

struct Pane{
    workspace:Workspace,controller:Option<Controller>,texture:Option<egui::TextureHandle>,
    path:String,title:String,message:String,confirm_discard:bool,confirm_lost:bool,
}
impl Pane{
    fn submit(&mut self,a:Action){
        if let Some(c)=&mut self.controller{
            match c.submit(a){Ok(())=>self.message="Working…".into(),Err(e)=>self.message=e}
        }
    }
    fn poll(&mut self,ctx:&egui::Context){
        let Some(c)=&mut self.controller else{return;};
        while let Some(e)=c.poll(){
            self.message=e.message;
            self.texture=None;
            if let Some(p)=e.preview{
                match preview::rgba(p){
                    Ok((size,rgba))=>self.texture=Some(ctx.load_texture(format!("native-{}",self.workspace.name()),egui::ColorImage::from_rgba_unmultiplied(size,&rgba),egui::TextureOptions::LINEAR)),
                    Err(e)=>self.message.push_str(&format!(" Preview decode: {e}")),
                }
            }
        }
    }
}
struct Mosaic{active:Workspace,panes:Vec<Pane>,worker_root:PathBuf,quit_message:String,smoke:bool,frames:u32}
impl Mosaic{
    fn new(ctx:&egui::Context,smoke:bool)->Self{
        // Never search PATH or download executables. The user/developer chooses a trusted
        // directory before starting Mosaic; no untrusted document controls this location.
        let worker_root=std::env::var_os("MOSAIC_WORKER_DIR").map(PathBuf::from).unwrap_or_else(||std::env::current_exe().ok().and_then(|p|p.parent().map(|p|p.join("workers"))).unwrap_or_default());
        let panes=Workspace::ALL.iter().map(|&workspace|{
            let repaint=ctx.clone();
            let (controller,message)=match Controller::new(&worker_root,workspace,Duration::from_secs(60),move||repaint.request_repaint()){
                Ok(c)=>(Some(c),String::new()),Err(e)=>(None,format!("Controller unavailable: {e}")),
            };
            Pane{workspace,controller,texture:None,path:String::new(),title:format!("Untitled {}",workspace.name()),message,confirm_discard:false,confirm_lost:false}
        }).collect();
        Self{active:Workspace::Photo,panes,worker_root,quit_message:String::new(),smoke,frames:0}
    }
    fn guard_quit(&mut self,ctx:&egui::Context){
        if !ctx.input(|i|i.viewport().close_requested()){return;}
        let busy=self.panes.iter().any(|p|p.controller.as_ref().is_some_and(|c|c.busy));
        let docs=self.panes.iter().any(|p|p.controller.as_ref().is_some_and(|c|c.state.title.is_some()));
        if busy||docs{
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.quit_message="Finish running operations and close or acknowledge every native document before quitting.".into();return;
        }
        let mut disconnect=false;
        for p in &mut self.panes{
            if p.controller.as_ref().is_some_and(|c|c.state.connected){p.submit(Action::Disconnect);disconnect=true;}
        }
        if disconnect{
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.quit_message="Stopping idle workers. Close the window again after they disconnect.".into();
        }
    }
}
fn fixed_commands(w:Workspace)->&'static [(&'static str,&'static str,&'static str)]{
    match w{
        Workspace::Photo=>&[("Add layer","layer.new.layer",r#"{"name":"Mosaic layer"}"#),("Fill blue","edit.fill",r##"{"color":"#336699"}"##)],
        Workspace::Vector=>&[("Add rectangle","shape.rectangle",r#"{"x":10,"y":10,"width":50,"height":40}"#),("Add ellipse","shape.ellipse",r#"{"x":15,"y":15,"width":35,"height":25}"#)],
        Workspace::Film=>&[("Add marker","markers.add",r#"{"frame":0,"name":"Mosaic marker"}"#)],
        Workspace::Effects=>&[("Add solid layer","layer.newSolid",r#"{"name":"Mosaic solid"}"#)],
        Workspace::Light=>&[("Rate 4 stars","photo.rate",r#"{"rating":4}"#),("Flush catalog","catalog.flush","{}")],
        Workspace::Design=>&[("Add text frame","frame.create",r#"{"rect":[0,0,100,100],"content":"text","text":"Mosaic","caret":false}"#)],
        Workspace::Pdf=>&[("Rotate first page 90°","page.rotate",r#"{"degrees":90}"#)],
    }
}
impl eframe::App for Mosaic{
    fn update(&mut self,ctx:&egui::Context,_frame:&mut eframe::Frame){
        for p in &mut self.panes{p.poll(ctx);}
        self.guard_quit(ctx);
        egui::TopBottomPanel::top("workspaces").show(ctx,|ui|{
            ui.horizontal(|ui|{ui.heading("Mosaic");ui.label("Experimental native workspace · 2D.1");});
            egui::ScrollArea::horizontal().id_salt("workspace-tabs").show(ui,|ui|{
                ui.horizontal(|ui|{
                    for p in &self.panes{
                        let mark=match &p.controller{Some(c) if c.busy=>" …",Some(c) if c.state.lost=>" !",Some(c) if c.state.connected=>" •",_=>""};
                        if ui.selectable_label(self.active==p.workspace,format!("{}{mark}",p.workspace.name())).clicked(){self.active=p.workspace;}
                    }
                });
            });
        });
        egui::TopBottomPanel::bottom("status").show(ctx,|ui|{
            ui.horizontal_wrapped(|ui|{
                let connected=self.panes.iter().filter(|p|p.controller.as_ref().is_some_and(|c|c.state.connected)).count();
                ui.label(format!("{connected}/7 connected · local worker IPC · experimental"));
                if !self.quit_message.is_empty(){ui.separator();ui.label(&self.quit_message);}
            });
        });
        egui::SidePanel::right("registry").default_width(220.0).show(ctx,|ui|{
            ui.heading("Open documents");ui.separator();
            for p in &self.panes{
                if let Some(c)=&p.controller{
                    if let Some(title)=&c.state.title{
                        let suffix=if c.state.lost{" [lost]"}else if c.state.dirty!=Some(false){" *"}else{""};
                        if ui.button(format!("{} · {title}{suffix}",p.workspace.name())).clicked(){self.active=p.workspace;}
                    }
                }
            }
            ui.separator();ui.label("One native document per workspace in this preview.");
            ui.label("Live Linking is not implemented.");
            ui.collapsing("Worker configuration",|ui|{ui.label(self.worker_root.display().to_string());ui.label("Set MOSAIC_WORKER_DIR before launch. Only use trusted local executables.");});
        });
        let p=self.panes.iter_mut().find(|p|p.workspace==self.active).expect("seven workspaces");
        let Some(c)=&p.controller else{egui::CentralPanel::default().show(ctx,|ui|{ui.label(&p.message);});return;};
        let state=c.state.clone();let idle=!c.busy;
        let live=state.title.is_some()&&!state.lost&&state.connected;
        let mut action=None;
        egui::TopBottomPanel::top("native-document").show(ctx,|ui|{
            ui.horizontal_wrapped(|ui|{
                if !state.connected&&!state.lost{
                    if ui.add_enabled(idle,egui::Button::new("Connect engine")).clicked(){action=Some(Action::Connect);}
                }else if state.connected{
                    if ui.add_enabled(idle&&state.title.is_none(),egui::Button::new("Disconnect")).clicked(){action=Some(Action::Disconnect);}
                }
                if let Some(title)=&state.title{
                    ui.strong(title);
                    ui.label(if state.lost{"Worker lost"}else{match state.dirty{Some(true)=>"Unsaved",Some(false)=>"Saved / clean",None=>"Save status unknown"}});
                }else{ui.label("No native document");}
                if ui.add_enabled(idle&&live&&state.supports(Capability::Close),egui::Button::new("Close document")).clicked(){action=Some(Action::Close(ClosePolicy::RefuseDirty));}
            });
        });
        egui::SidePanel::left("tools").default_width(180.0).show(ctx,|ui|{
            ui.heading("Native tools");
            for &(label,id,params) in fixed_commands(p.workspace){
                let enabled=idle&&live&&state.supports(Capability::Command)&&state.commands.iter().any(|s|s==id);
                if ui.add_enabled(enabled,egui::Button::new(label)).clicked(){action=Some(Action::Command{id:id.into(),params:params.into()});}
            }
            ui.separator();ui.label("Other tools are not wired yet.");
            for tool in p.workspace.tools(){ui.add_enabled(false,egui::Button::new(*tool));}
        });
        egui::CentralPanel::default().show(ctx,|ui|{
            ui.heading(format!("{} workspace",p.workspace.name()));
            if !idle{ui.horizontal(|ui|{ui.spinner();ui.label("Engine operation running; other workspaces remain available.");});}
            if !p.message.is_empty(){ui.label(&p.message);}
            if state.lost{
                ui.colored_label(egui::Color32::YELLOW,"Native process disconnected. Unsaved changes may be lost.");
                if let Some(path)=&state.saved{ui.label(format!("Last saved/opened path: {}",path.display()));if ui.button("Use saved path").clicked(){p.path=path.display().to_string();}}
                if ui.add_enabled(idle,egui::Button::new("Acknowledge lost document")).clicked(){p.confirm_lost=true;}
                return;
            }
            if !state.connected{ui.label("Connect this engine to start. No placeholder document is created.");return;}
            if state.title.is_none(){
                ui.horizontal(|ui|{ui.label("Title");ui.text_edit_singleline(&mut p.title);
                    if ui.add_enabled(idle&&state.supports(Capability::Create),egui::Button::new("New native document")).clicked(){action=Some(Action::Create(p.title.clone()));}});
            }
            ui.label(format!("Absolute {} path",extension(p.workspace)));
            ui.text_edit_singleline(&mut p.path);
            ui.horizontal_wrapped(|ui|{
                if ui.add_enabled(idle&&!live&&state.supports(Capability::OpenNative),egui::Button::new("Open")).clicked(){action=Some(Action::Open(PathBuf::from(&p.path)));}
                if ui.add_enabled(idle&&live&&state.supports(Capability::SaveNewNative),egui::Button::new("Save as new file")).clicked(){action=Some(Action::SaveNew(PathBuf::from(&p.path)));}
                if ui.add_enabled(idle&&live,egui::Button::new("Refresh")).clicked(){action=Some(Action::Refresh);}
                if ui.add_enabled(idle&&live&&p.workspace!=Workspace::Light,egui::Button::new("Discard and close…")).clicked(){p.confirm_discard=true;}
            });
            if let Some(path)=&state.saved{ui.label(format!("Native path: {}",path.display()));}
            ui.separator();
            if let Some(t)=&p.texture{
                let native=t.size_vec2();let available=ui.available_size().max(egui::vec2(1.0,1.0));
                let scale=(available.x/native.x).min(available.y/native.y).min(4.0);
                ui.label("Native engine preview · not an interactive full-resolution canvas yet");
                ui.centered_and_justified(|ui|{ui.add(egui::Image::new((t.id(),native*scale)));});
            }else if live&&!state.supports(Capability::Preview){ui.label("This adapter does not expose a preview.");}
            else if live{ui.label("No current preview. Refresh after the engine operation.");}
        });
        if p.confirm_discard{
            egui::Window::new("Discard unsaved edits?").collapsible(false).show(ctx,|ui|{
                ui.label("Changes since the last save may be lost. This cannot be undone.");
                ui.horizontal(|ui|{if ui.button("Cancel").clicked(){p.confirm_discard=false;}if ui.add_enabled(idle,egui::Button::new("Discard and close")).clicked(){p.confirm_discard=false;action=Some(Action::Close(ClosePolicy::Discard));}});
            });
        }
        if p.confirm_lost{
            egui::Window::new("Acknowledge lost document").collapsible(false).show(ctx,|ui|{
                ui.label("The old process is gone. This clears only the lost session entry, not any saved file.");
                ui.horizontal(|ui|{if ui.button("Cancel").clicked(){p.confirm_lost=false;}if ui.add_enabled(idle,egui::Button::new("Acknowledge")).clicked(){p.confirm_lost=false;action=Some(Action::ForgetLost);}});
            });
        }
        if let Some(a)=action{p.submit(a);}
        if self.smoke{
            self.frames+=1;
            if self.frames>=3{println!("MOSAIC_DESKTOP_FRAME_PASS");ctx.send_viewport_cmd(egui::ViewportCommand::Close);}
            else{ctx.request_repaint();}
        }
    }
}
fn main()->eframe::Result<()>{
    let smoke=std::env::args().any(|a|a=="--ci-frame-smoke");
    let options=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([1150.0,760.0]).with_min_inner_size([760.0,480.0]),..Default::default()};
    eframe::run_native("Mosaic — Experimental workspace",options,Box::new(move|cc|{
        cc.egui_ctx.set_visuals(egui::Visuals::dark());Ok(Box::new(Mosaic::new(&cc.egui_ctx,smoke)))
    }))
}
