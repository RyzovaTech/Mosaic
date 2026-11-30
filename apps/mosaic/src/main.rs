mod controller;
mod preview;
mod claims;
mod tabs;
mod photo;
mod vector;
use claims::PathClaims;
use tabs::{Tabs,TabId,MAX_TABS,MAX_PER_WORKSPACE};
use controller::{Action,Controller,extension};
use eframe::egui;
use mosaic_core::{Workspace,adapter::{Capability,ClosePolicy}};
use std::{path::PathBuf,time::Duration};

struct Pane{
    workspace:Workspace,controller:Option<Controller>,texture:Option<egui::TextureHandle>,
    path:String,title:String,message:String,confirm_discard:bool,confirm_lost:bool,retiring:bool,photo:photo::PhotoUi,vector:vector::VectorUi,
}
impl Pane{
    fn submit(&mut self,a:Action){
        if let Some(c)=&mut self.controller{
            match c.submit(a){Ok(())=>self.message="Working…".into(),Err(e)=>self.message=e}
        }
    }
    fn poll(&mut self,ctx:&egui::Context,id:TabId){
        let Some(c)=&mut self.controller else{return;};
        while let Some(e)=c.poll(){
            self.message=e.message;
            self.texture=None;self.photo.cancel();self.vector.cancel();
            if let Some(p)=e.preview{
                match preview::rgba(p){
                    Ok((size,rgba))=>self.texture=Some(ctx.load_texture(format!("native-tab-{}",id.value()),egui::ColorImage::from_rgba_unmultiplied(size,&rgba),egui::TextureOptions::LINEAR)),
                    Err(e)=>self.message.push_str(&format!(" Preview decode: {e}")),
                }
            }
        }
    }
}
struct Mosaic{active:Workspace,tabs:Tabs<Pane>,claims:PathClaims,worker_root:PathBuf,quit_message:String,smoke:bool,frames:u32}
impl Mosaic{
    fn new(ctx:&egui::Context,smoke:bool)->Self{
        // Never search PATH or download executables. The user/developer chooses a trusted
        // directory before starting Mosaic; no untrusted document controls this location.
        let worker_root=std::env::var_os("MOSAIC_WORKER_DIR").map(PathBuf::from).unwrap_or_else(||std::env::current_exe().ok().and_then(|p|p.parent().map(|p|p.join("workers"))).unwrap_or_default());
        let _=ctx;
        Self{active:Workspace::Photo,tabs:Tabs::default(),claims:PathClaims::default(),worker_root,quit_message:String::new(),smoke,frames:0}
    }
    fn add_tab(&mut self,ctx:&egui::Context){
        let w=self.active;
        if !self.tabs.can_add(w){self.quit_message="Experimental tab limit reached.".into();return;}
        let repaint=ctx.clone();
        let controller=match Controller::with_claims(&self.worker_root,w,Duration::from_secs(60),self.claims.clone(),move||repaint.request_repaint()){
            Ok(c)=>c,Err(e)=>{self.quit_message=format!("Controller unavailable: {e}");return;}
        };
        let pane=Pane{workspace:w,controller:Some(controller),texture:None,path:String::new(),title:format!("Untitled {}",w.name()),message:String::new(),confirm_discard:false,confirm_lost:false,retiring:false,photo:photo::PhotoUi::default(),vector:vector::VectorUi::default()};
        if let Err(e)=self.tabs.add(w,pane){self.quit_message=e.into();}
    }
    fn poll_tabs(&mut self,ctx:&egui::Context){
        let mut remove=Vec::new();
        for t in self.tabs.items_mut(){
            let p=&mut t.data;p.poll(ctx,t.id);
            if !p.retiring{continue;}
            let Some(c)=&p.controller else{remove.push(t.id);continue;};
            if c.busy{continue;}
            if c.state.title.is_some(){p.retiring=false;continue;}
            if c.state.connected{p.submit(Action::Disconnect);}
            else{remove.push(t.id);}
        }
        for id in remove{self.tabs.remove(id);}
    }
    fn guard_quit(&mut self,ctx:&egui::Context){
        if !ctx.input(|i|i.viewport().close_requested()){return;}
        let busy=self.tabs.items().iter().any(|t|t.data.controller.as_ref().is_some_and(|c|c.busy));
        let docs=self.tabs.items().iter().any(|t|t.data.controller.as_ref().is_some_and(|c|c.state.title.is_some()));
        if busy||docs{
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.quit_message="Finish running operations and close or acknowledge every native document before quitting.".into();return;
        }
        let mut disconnect=false;
        for t in self.tabs.items_mut(){
            let p=&mut t.data;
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
        Workspace::Photo=>&[("Add layer","layer.new.layer",r#"{"name":"Mosaic layer"}"#)],
        Workspace::Vector=>&[],
        Workspace::Film=>&[("Add marker","markers.add",r#"{"frame":0,"name":"Mosaic marker"}"#)],
        Workspace::Effects=>&[("Add solid layer","layer.newSolid",r#"{"name":"Mosaic solid"}"#)],
        Workspace::Light=>&[("Rate 4 stars","photo.rate",r#"{"rating":4}"#),("Flush catalog","catalog.flush","{}")],
        Workspace::Design=>&[("Add text frame","frame.create",r#"{"rect":[0,0,100,100],"content":"text","text":"Mosaic","caret":false}"#)],
        Workspace::Pdf=>&[("Rotate first page 90°","page.rotate",r#"{"degrees":90}"#)],
    }
}
impl eframe::App for Mosaic{
    fn update(&mut self,ctx:&egui::Context,_frame:&mut eframe::Frame){
        self.poll_tabs(ctx);
        self.guard_quit(ctx);
        egui::TopBottomPanel::top("workspaces").show(ctx,|ui|{
            ui.horizontal(|ui|{ui.heading("Mosaic");ui.label("Experimental native workspace · 2D.4");});
            egui::ScrollArea::horizontal().id_salt("workspace-tabs").show(ui,|ui|{
                ui.horizontal(|ui|{
                    for w in Workspace::ALL{
                        let count=self.tabs.items().iter().filter(|t|t.workspace==w).count();
                        if ui.selectable_label(self.active==w,format!("{} ({count})",w.name())).clicked(){self.active=w;}
                    }
                });
            });
        });
        egui::TopBottomPanel::bottom("status").show(ctx,|ui|{
            ui.horizontal_wrapped(|ui|{
                let connected=self.tabs.items().iter().filter(|t|t.data.controller.as_ref().is_some_and(|c|c.state.connected)).count();
                ui.label(format!("{} / {MAX_TABS} tabs · {connected} connected workers · experimental",self.tabs.items().len()));
                if !self.quit_message.is_empty(){ui.separator();ui.label(&self.quit_message);}
            });
        });
        let mut add=false;let mut focus=None;
        egui::TopBottomPanel::top("document-tabs").show(ctx,|ui|{
            egui::ScrollArea::horizontal().id_salt("native-document-tabs").show(ui,|ui|{
                ui.horizontal(|ui|{
                    for t in self.tabs.items().iter().filter(|t|t.workspace==self.active){
                        let c=t.data.controller.as_ref();
                        let title=c.and_then(|c|c.state.title.as_deref()).unwrap_or("New session");
                        let mark=if t.data.retiring{" (closing)"}else if c.is_some_and(|c|c.busy){" …"}else if c.is_some_and(|c|c.state.lost){" !"}else if c.is_some_and(|c|c.state.title.is_some()&&c.state.dirty!=Some(false)){" *"}else{""};
                        ui.push_id(t.id.value(),|ui|{
                            if ui.selectable_label(self.tabs.active(self.active)==Some(t.id),format!("{title}{mark}")).clicked(){focus=Some(t.id);}
                        });
                    }
                    if ui.add_enabled(self.tabs.can_add(self.active),egui::Button::new("+ New tab")).clicked(){add=true;}
                });
            });
        });
        egui::SidePanel::right("registry").default_width(220.0).show(ctx,|ui|{
            ui.heading("Open documents");ui.separator();
            for t in self.tabs.items(){
                if let Some(c)=&t.data.controller{
                    if let Some(title)=&c.state.title{
                        let suffix=if c.state.lost{" [lost]"}else if c.state.dirty!=Some(false){" *"}else{""};
                        ui.push_id(t.id.value(),|ui|{if ui.button(format!("{} · {title}{suffix}",t.workspace.name())).clicked(){focus=Some(t.id);}});
                    }
                }
            }
            ui.separator();ui.label(format!("Up to {MAX_PER_WORKSPACE} tabs per workspace, {MAX_TABS} total."));
            ui.label("Live Linking is not implemented.");
            ui.collapsing("Worker configuration",|ui|{ui.label(self.worker_root.display().to_string());ui.label("Set MOSAIC_WORKER_DIR before launch. Only use trusted local executables.");});
        });
        if let Some(id)=focus{if let Some(w)=self.tabs.focus(id){self.active=w;}}
        if add{self.add_tab(ctx);}
        let active_id=self.tabs.active(self.active);
        for t in self.tabs.items_mut(){if Some(t.id)!=active_id{t.data.photo.cancel();t.data.vector.cancel();}}
        let Some(id)=active_id else{
            egui::CentralPanel::default().show(ctx,|ui|{ui.heading(format!("{} workspace",self.active.name()));ui.label("No native session tabs. Create a tab, then connect its engine.");});
            self.frame_smoke(ctx);return;
        };
        let p=self.tabs.get_mut(id).expect("active tab exists");
        let Some(c)=&p.controller else{egui::CentralPanel::default().show(ctx,|ui|{ui.label(&p.message);});return;};
        let state=c.state.clone();let idle=!c.busy&&!p.retiring;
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
                if ui.add_enabled(idle&&!state.lost,egui::Button::new("Close tab")).clicked(){
                    p.retiring=true;
                    if live{action=Some(Action::Close(ClosePolicy::RefuseDirty));}
                    else if state.connected{action=Some(Action::Disconnect);}
                    ctx.request_repaint();
                }
            });
        });
        egui::SidePanel::left("tools").default_width(180.0).show(ctx,|ui|{
            ui.heading("Native tools");
            for &(label,id,params) in fixed_commands(p.workspace){
                let enabled=idle&&live&&state.supports(Capability::Command)&&state.commands.iter().any(|s|s==id);
                if ui.add_enabled(enabled,egui::Button::new(label)).clicked(){action=Some(Action::Command{id:id.into(),params:params.into()});}
            }
            if p.workspace==Workspace::Photo{
                let info=state.photo_info.as_deref().and_then(photo::parse_info);
                if let Some(a)=p.photo.tools(ui,idle&&live,&state.commands,info.as_ref()){if action.is_none(){action=Some(a);}}
            }
            if p.workspace==Workspace::Vector{
                let info=state.vector_info.as_deref().and_then(vector::parse);
                if let Some(a)=p.vector.tools(ui,idle&&live,&state.commands,info.as_ref()){if action.is_none(){action=Some(a);}}
            }
            ui.separator();ui.label("Other tools are not wired yet.");
            for tool in p.workspace.tools(){ui.add_enabled(false,egui::Button::new(*tool));}
        });
        egui::CentralPanel::default().show(ctx,|ui|{
            ui.heading(format!("{} workspace",p.workspace.name()));
            if !idle{ui.horizontal(|ui|{ui.spinner();ui.label("Engine operation running; other tabs remain available.");});}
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
                if p.workspace==Workspace::Photo{
                    let enabled=idle&&live&&state.commands.iter().any(|s|s=="paint.stroke")&&action.is_none()&&!p.confirm_discard&&!p.confirm_lost;
                    if let Some(a)=p.photo.canvas(ui,t,enabled){action=Some(a);}
                }else if p.workspace==Workspace::Vector{
                    let info=state.vector_info.as_deref().and_then(vector::parse);
                    let enabled=idle&&live&&action.is_none()&&!p.confirm_discard&&!p.confirm_lost;
                    if let Some(a)=p.vector.canvas(ui,t,enabled,&state.commands,info.as_ref()){action=Some(a);}
                }else{
                    ui.label("Native engine preview · not an interactive full-resolution canvas yet");
                    ui.centered_and_justified(|ui|{ui.add(egui::Image::new((t.id(),native*scale)));});
                }
            }else if live&&!state.supports(Capability::Preview){ui.label("This adapter does not expose a preview.");}
            else if live{ui.label("No current preview. Refresh after the engine operation.");}
        });
        if p.confirm_discard{
            egui::Window::new("Discard unsaved edits?").id(egui::Id::new(("discard",id.value()))).collapsible(false).show(ctx,|ui|{
                ui.label("Changes since the last save may be lost. This cannot be undone.");
                ui.horizontal(|ui|{if ui.button("Cancel").clicked(){p.confirm_discard=false;}if ui.add_enabled(idle,egui::Button::new("Discard and close")).clicked(){p.confirm_discard=false;p.retiring=true;action=Some(Action::Close(ClosePolicy::Discard));}});
            });
        }
        if p.confirm_lost{
            egui::Window::new("Acknowledge lost document").id(egui::Id::new(("lost",id.value()))).collapsible(false).show(ctx,|ui|{
                ui.label("The old process is gone. This clears only the lost session entry, not any saved file.");
                ui.horizontal(|ui|{if ui.button("Cancel").clicked(){p.confirm_lost=false;}if ui.add_enabled(idle,egui::Button::new("Acknowledge")).clicked(){p.confirm_lost=false;action=Some(Action::ForgetLost);}});
            });
        }
        if let Some(a)=action{p.submit(a);}
        self.frame_smoke(ctx);
    }
}
impl Mosaic{
    fn frame_smoke(&mut self,ctx:&egui::Context){
        if !self.smoke{return;}
        self.frames+=1;
        match self.frames{
            1=>{self.add_tab(ctx);self.add_tab(ctx);assert_eq!(self.tabs.items().len(),2);ctx.request_repaint();}
            2=>{let first=self.tabs.items()[0].id;assert_eq!(self.tabs.focus(first),Some(Workspace::Photo));assert_eq!(self.tabs.active(Workspace::Photo),Some(first));for t in self.tabs.items_mut(){t.data.retiring=true;}ctx.request_repaint();}
            _=>{assert!(self.tabs.items().is_empty());println!("MOSAIC_DESKTOP_TABS_FRAME_PASS");println!("MOSAIC_DESKTOP_FRAME_PASS");ctx.send_viewport_cmd(egui::ViewportCommand::Close);}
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
