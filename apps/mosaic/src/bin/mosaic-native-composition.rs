//! Private native-composition acceptance shell. Not a user-file editor or shipping binary.
#[cfg(not(target_os="linux"))]
fn main(){eprintln!("Native composition experiment is Linux/X11 only.");}
#[cfg(target_os="linux")]
fn main()->eframe::Result{linux::run()}

#[cfg(target_os="linux")]
mod linux {
use eframe::egui;
use mosaic_core::{Workspace,chrome::{Chrome,Page,CloseState},surface::{SurfaceRegistry,SurfaceId,Extent}};
use raw_window_handle::{HasWindowHandle,RawWindowHandle};
use std::{fs,path::{Path,PathBuf},process::{Child,Command,Stdio},time::{Duration,Instant}};
use x11rb::{connection::Connection,protocol::xproto::*,rust_connection::RustConnection};

fn slug(w:Workspace)->&'static str{match w{Workspace::Photo=>"photocraft",Workspace::Vector=>"vectorcraft",Workspace::Film=>"filmcraft",Workspace::Effects=>"effectcraft",Workspace::Light=>"lightcraft",Workspace::Design=>"designcraft",Workspace::Pdf=>"pdfcraft"}}
fn publish(dir:&Path,name:&str,value:&str){
    let path=dir.join(name);let tmp=dir.join(format!("{name}.tmp"));
    fs::write(&tmp,value).expect("private host record");fs::rename(tmp,path).expect("publish host record");
}
fn bounded(dir:&Path,name:&str,max:u64)->Option<String>{
    let path=dir.join(name);let meta=fs::metadata(&path).ok()?;
    assert!(meta.is_file()&&meta.len()<=max,"invalid private record {name}");
    Some(fs::read_to_string(path).expect("read private record"))
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Region{x:i16,y:i16,w:u16,h:u16}
impl Region{
    fn from_rect(r:egui::Rect,ppp:f32)->Self{
        assert!(ppp.is_finite()&&ppp>0.0);
        let x=(r.min.x*ppp).ceil().max(0.0);let y=(r.min.y*ppp).ceil().max(0.0);
        let w=((r.max.x*ppp).floor()-x).clamp(1.0,4096.0);
        let h=((r.max.y*ppp).floor()-y).clamp(1.0,4096.0);
        Self{x:x.clamp(0.0,16000.0) as i16,y:y.clamp(0.0,16000.0) as i16,w:w as u16,h:h as u16}
    }
    fn extent(self)->Extent{Extent{width:u32::from(self.w),height:u32::from(self.h)}}
}
fn parse_request(s:&str)->(u64,&str){
    let mut fields=s.split_whitespace();let seq=fields.next().expect("sequence").parse().expect("sequence number");
    let op=fields.next().expect("operation");assert!(fields.next().is_none());
    assert!(matches!(op,"state"|"edit"|"close"|"probe"|"finish"|"quit"),"unknown fixture operation");
    (seq,op)
}
struct Peer{
    w:Workspace,dir:PathBuf,child:Child,slot:u32,xid:Option<u32>,id:Option<SurfaceId>,
    started:Instant,ready:bool,seq:u64,mapped:bool,region:Option<Region>,
}
impl Drop for Peer{
    fn drop(&mut self){
        // Private synthetic documents only. Never use this abort policy with user files.
        if self.child.try_wait().ok().flatten().is_none(){let _=self.child.kill();let _=self.child.wait();}
    }
}
struct Pending{host_seq:u64,peer_seq:u64,w:Workspace,op:String,deadline:Instant,reply:Option<String>}
struct Host{
    conn:RustConnection,root:u32,window:u32,dir:PathBuf,bins:PathBuf,
    chrome:Chrome,surfaces:SurfaceRegistry,peers:Vec<Peer>,chooser:bool,
    region:Region,focus_needed:bool,last_request:u64,pending:Option<Pending>,quitting:bool,
}
impl Host{
    fn new(cc:&eframe::CreationContext<'_>,dir:PathBuf,bins:PathBuf)->Self{
        let window=match cc.window_handle().expect("root native handle").as_raw(){
            RawWindowHandle::Xlib(h)=>u32::try_from(h.window).expect("Xlib window id"),
            RawWindowHandle::Xcb(h)=>h.window.get(),_=>panic!("private X11 backend required"),
        };
        let (conn,screen)=x11rb::connect(None).expect("connect private display");
        let root=conn.setup().roots[screen].root;
        assert_eq!(conn.query_tree(window).unwrap().reply().unwrap().parent,root,"private display without window manager required");
        publish(&dir,"root",&format!("{window}\n"));
        Self{conn,root,window,dir,bins,chrome:Chrome::new(&Workspace::ALL),surfaces:SurfaceRegistry::default(),
            peers:Vec::new(),chooser:false,region:Region{x:0,y:60,w:1280,h:760},focus_needed:false,last_request:0,pending:None,quitting:false}
    }
    fn active(&self)->Option<Workspace>{match self.chrome.active(){Page::Home=>None,Page::Editor(w)=>Some(w)}}
    fn open(&mut self,w:Workspace){
        if self.peers.iter().any(|p|p.w==w){self.chrome.open(w).unwrap();self.focus_needed=true;return;}
        assert!(self.peers.len()<2,"private experiment admits at most two live peers");
        let dir=self.dir.join(slug(w));fs::create_dir(&dir).expect("fresh peer directory");
        // Only these fixed synthetic inputs cross into the second process.
        let restart=self.dir.join("restart-fixtures");
        if restart.is_dir(){
            let names:&[&str]=match w{
                Workspace::Photo=>&["composition.pcraft","photo-pixels.bin"],
                Workspace::Film=>&["composition.fcproj"],
                _=>panic!("unsupported restart fixture"),
            };
            let inputs=dir.join("restored-input");fs::create_dir(&inputs).unwrap();
            for name in names{fs::copy(restart.join(name),inputs.join(name)).unwrap();}
        }
        let profile=dir.join("profile");fs::create_dir(&profile).unwrap();
        let slot=self.conn.generate_id().unwrap();
        self.conn.create_window(x11rb::COPY_DEPTH_FROM_PARENT,slot,self.window,self.region.x,self.region.y,self.region.w,self.region.h,0,
            WindowClass::INPUT_OUTPUT,x11rb::COPY_FROM_PARENT,&CreateWindowAux::new().background_pixel(0x111111)).unwrap().check().unwrap();
        let binary=self.bins.join(slug(w)).canonicalize().expect("trusted staged peer binary");
        assert!(binary.starts_with(&self.bins)&&binary.is_file());
        let log=fs::File::create(dir.join("peer.log")).unwrap();
        let mut cmd=Command::new(binary);
        cmd.arg("--private-composition-peer").env("MOSAIC_PEER_DIR",&dir).env("HOME",&profile).env_remove("WAYLAND_DISPLAY")
            .env("WGPU_BACKEND","vulkan").stdin(Stdio::null()).stdout(Stdio::from(log.try_clone().unwrap())).stderr(Stdio::from(log));
        for (key,name) in [("XDG_CONFIG_HOME","config"),("XDG_DATA_HOME","data"),("XDG_CACHE_HOME","cache"),("XDG_STATE_HOME","state"),("TMPDIR","tmp")]{
            let path=profile.join(name);fs::create_dir(&path).unwrap();cmd.env(key,path);
        }
        let child=cmd.spawn().expect("start private original peer");
        self.peers.push(Peer{w,dir,child,slot,xid:None,id:None,started:Instant::now(),ready:false,seq:0,mapped:false,region:None});
        self.chrome.open(w).unwrap();self.focus_needed=true;
    }
    fn set_page(&mut self,page:Page){self.chrome.focus(page).unwrap();self.chooser=false;self.focus_needed=true;}
    fn poll_attach(&mut self){
        let active=self.active();
        for p in &mut self.peers{
            if p.xid.is_some(){continue;}
            assert!(p.started.elapsed()<Duration::from_secs(75),"native peer startup timed out");
            assert!(p.child.try_wait().unwrap().is_none(),"native peer exited before attachment");
            let Some(s)=bounded(&p.dir,"xid",32) else{continue};
            let xid:u32=s.trim().parse().expect("valid native XID");assert!(xid!=0&&xid!=self.window);
            assert_eq!(self.conn.query_tree(xid).unwrap().reply().unwrap().parent,self.root);
            assert_eq!(self.conn.get_window_attributes(xid).unwrap().reply().unwrap().map_state,MapState::UNMAPPED);
            self.conn.reparent_window(xid,p.slot,0,0).unwrap().check().unwrap();
            self.conn.configure_window(xid,&ConfigureWindowAux::new().x(0).y(0).width(u32::from(self.region.w)).height(u32::from(self.region.h)).border_width(0)).unwrap().check().unwrap();
            assert_eq!(self.conn.query_tree(xid).unwrap().reply().unwrap().parent,p.slot);
            assert_eq!(self.conn.get_window_attributes(xid).unwrap().reply().unwrap().map_state,MapState::UNMAPPED);
            p.id=Some(self.surfaces.attach(p.w,self.region.extent()).unwrap());p.xid=Some(xid);
            // The peer is still blocked before original UI construction; attach before admitting paint.
            if active==Some(p.w){self.conn.map_window(p.slot).unwrap().check().unwrap();self.conn.map_window(xid).unwrap().check().unwrap();p.mapped=true;}
            publish(&p.dir,"attached","yes\n");
            println!("MOSAIC_R12_ATTACH_PASS {}",slug(p.w));
            self.focus_needed=true;
        }
        for p in &mut self.peers{
            if !p.ready && p.xid.is_some(){
                assert!(p.started.elapsed()<Duration::from_secs(100),"original UI first frame timeout");
                p.ready=bounded(&p.dir,"drawn",16).is_some();
                if p.ready{self.focus_needed=true;}
            }
        }
    }
    fn sync_surfaces(&mut self){
        let active=self.active();
        let mut focused=None;let mut native_focus=None;
        for p in &mut self.peers{
            let Some(xid)=p.xid else{continue};
            if p.region!=Some(self.region){
                self.conn.configure_window(p.slot,&ConfigureWindowAux::new().x(i32::from(self.region.x)).y(i32::from(self.region.y)).width(u32::from(self.region.w)).height(u32::from(self.region.h))).unwrap().check().unwrap();
                self.conn.configure_window(xid,&ConfigureWindowAux::new().x(0).y(0).width(u32::from(self.region.w)).height(u32::from(self.region.h))).unwrap().check().unwrap();
                self.surfaces.resize(p.id.unwrap(),self.region.extent()).unwrap();
                p.region=Some(self.region);
            }
            let visible=active==Some(p.w);
            if visible&&!p.mapped{
                self.conn.map_window(p.slot).unwrap().check().unwrap();self.conn.map_window(xid).unwrap().check().unwrap();p.mapped=true;
            }else if !visible&&p.mapped{
                self.conn.unmap_window(p.slot).unwrap().check().unwrap();p.mapped=false;
            }
            if visible&&p.ready{focused=p.id;native_focus=Some(xid);}
        }
        self.surfaces.focus(focused).unwrap();
        if self.focus_needed{
            if let Some(xid)=native_focus{
                self.conn.set_input_focus(InputFocus::PARENT,xid,x11rb::CURRENT_TIME).unwrap().check().unwrap();self.focus_needed=false;
            }else if active.is_none(){
                self.conn.set_input_focus(InputFocus::PARENT,self.window,x11rb::CURRENT_TIME).unwrap().check().unwrap();self.focus_needed=false;
            }
        }
        self.conn.flush().unwrap();
    }
    fn request(&mut self,ctx:&egui::Context){
        if self.pending.is_some(){return;}
        let Some(req)=bounded(&self.dir,"request",64) else{return};
        let (seq,op)=parse_request(&req);
        if seq==self.last_request{return;}
        assert_eq!(seq,self.last_request+1);self.last_request=seq;
        if op=="quit"{
            assert!(self.peers.is_empty(),"host must not close live editors");
            self.quitting=true;publish(&self.dir,"reply",&format!("{seq} quit\n"));ctx.send_viewport_cmd(egui::ViewportCommand::Close);return;
        }
        let w=self.active().expect("active editor");
        let p=self.peers.iter_mut().find(|p|p.w==w&&p.ready).expect("ready native editor");
        self.surfaces.accepts_input(p.id.unwrap()).expect("active surface");
        let peer_op=if op=="finish"{
            if p.dir.join("restored-input").is_dir(){"restored_close"}
            else if matches!(w,Workspace::Photo|Workspace::Film){"save_close"}else{"verify_close"}
        }else{op};
        p.seq+=1;publish(&p.dir,"request",&format!("{} {peer_op}\n",p.seq));
        self.pending=Some(Pending{host_seq:seq,peer_seq:p.seq,w,op:op.into(),deadline:Instant::now()+Duration::from_secs(75),reply:None});
    }
    fn poll_pending(&mut self){
        let Some(mut pending)=self.pending.take() else{return};
        assert!(Instant::now()<pending.deadline,"native command/exit timeout");
        let i=self.peers.iter().position(|p|p.w==pending.w).expect("pending peer");
        let p=&mut self.peers[i];
        if pending.reply.is_none(){
            if let Some(reply)=bounded(&p.dir,"reply",160){
                let fields:Vec<_>=reply.split_whitespace().collect();
                assert_eq!(fields.len(),7,"native reply shape");
                if fields[0].parse::<u64>().unwrap()==pending.peer_seq{
                    let expected=match pending.op.as_str(){"state"=>"state","edit"=>"edited","close"=>"refused","finish"=>"saved","probe"=>fields[1],_=>unreachable!()};
                    assert_eq!(fields[1],expected);
                    assert!(matches!(fields[1],"state"|"edited"|"refused"|"saved"|"undo"|"redo"|"other"|"unsupported"));
                    for field in &fields[2..]{let _:u64=field.parse().unwrap();}
                    pending.reply=Some(fields[1..].join(" "));
                }
            }
        }
        if pending.op=="finish"{
            if let Some(status)=p.child.try_wait().unwrap(){
                assert!(status.success(),"native editor exit failure");assert_eq!(bounded(&p.dir,"exit",16).as_deref(),Some("clean\n"));
                // The app verified and closed its fixture before acknowledging shutdown.
                let reply=pending.reply.as_ref().expect("missing native completion");
                self.surfaces.detach(p.id.unwrap()).unwrap();
                self.conn.destroy_window(p.slot).unwrap().check().unwrap();
                println!("MOSAIC_R12_CLEAN_EXIT_PASS {}",slug(p.w));
                self.peers.remove(i);self.chrome.close(pending.w,CloseState::EmptyAndIdle).unwrap();
                self.focus_needed=true;publish(&self.dir,"reply",&format!("{} {reply}\n",pending.host_seq));return;
            }
        }else{
            assert!(p.child.try_wait().unwrap().is_none(),"native peer died");
            if let Some(reply)=pending.reply.as_ref(){publish(&self.dir,"reply",&format!("{} {reply}\n",pending.host_seq));return;}
        }
        self.pending=Some(pending);
    }
    fn write_status(&self){
        let mut status=format!("active {}\n",self.active().map(slug).unwrap_or("home"));
        for p in &self.peers{
            status.push_str(&format!("peer {} {} {} {}\n",slug(p.w),p.xid.unwrap_or(0),p.slot,u8::from(p.ready)));
        }
        publish(&self.dir,"status",&status);
    }
}
fn record(layout:&mut String,key:&str,r:&egui::Response,ppp:f32){
    let pos=r.rect.center();layout.push_str(&format!("{key} {} {}\n",(pos.x*ppp).round() as i32,(pos.y*ppp).round() as i32));
}
impl eframe::App for Host{
    fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
        if self.quitting{return;}
        if ctx.input(|i|i.viewport().close_requested()){ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);}
        self.poll_pending();
        // Never query a native window after its owner has exited.
        for p in &mut self.peers{
            if self.pending.as_ref().is_some_and(|q|q.w==p.w&&q.op=="finish"){continue;}
            assert!(p.child.try_wait().unwrap().is_none(),"unexpected original editor exit");
        }
        self.poll_attach();
        let ppp=ctx.pixels_per_point();let mut layout=String::new();let mut page=None;let mut open=None;
        egui::TopBottomPanel::top("mosaic_native_tabs").show(ctx,|ui|{
            ui.horizontal(|ui|{
                ui.heading("Mosaic");
                let r=ui.selectable_label(self.chrome.active()==Page::Home,"Home");record(&mut layout,"home",&r,ppp);
                if r.clicked(){page=Some(Page::Home);}
                for &w in self.chrome.open_tabs(){
                    let r=ui.selectable_label(self.active()==Some(w),w.name());record(&mut layout,&format!("tab_{}",slug(w)),&r,ppp);
                    if r.clicked(){page=Some(Page::Editor(w));}
                }
                let r=ui.add_enabled(self.peers.len()<2&&self.pending.is_none(),egui::Button::new("+ Workspace"));record(&mut layout,"plus",&r,ppp);
                if r.clicked(){self.chooser=!self.chooser;}
                ui.label("Native composition • private fixture");
            });
            if self.chooser{
                ui.horizontal_wrapped(|ui|{
                    for w in Workspace::ALL{
                        let r=ui.button(w.name());record(&mut layout,&format!("open_{}",slug(w)),&r,ppp);
                        if r.clicked(){open=Some(w);}
                    }
                });
            }
        });
        if self.pending.is_none(){
            if let Some(page)=page{self.set_page(page);}
            if let Some(w)=open{self.open(w);self.chooser=false;}
        }
        egui::CentralPanel::default().show(ctx,|ui|{
            self.region=Region::from_rect(ui.max_rect(),ppp);
            if self.active().is_none(){ui.heading("Mosaic Home");ui.label("Open an original workspace to run the private native integration proof.");}
            else if !self.peers.iter().any(|p|Some(p.w)==self.active()&&p.ready){ui.spinner();ui.label("Starting original editor…");}
        });
        // During acknowledged fixture close, the child may have destroyed its XID.
        // Do not issue any native requests until the close acknowledgement is consumed.
        if !self.pending.as_ref().is_some_and(|p|p.op=="finish"){self.sync_surfaces();}
        publish(&self.dir,"layout",&layout);self.write_status();
        self.request(ctx);
        ctx.request_repaint_after(Duration::from_millis(40));
    }
    fn on_exit(&mut self,_:Option<&eframe::glow::Context>){
        assert!(self.quitting&&self.peers.is_empty(),"host exited with native editors");
        publish(&self.dir,"exit","clean\n");println!("MOSAIC_R12_RUST_SHELL_EXIT_PASS");
    }
}
pub fn run()->eframe::Result{
    assert!(std::env::args().any(|a|a=="--private-native-composition"));
    assert_eq!(std::env::var("MOSAIC_PRIVATE_XVFB").as_deref(),Ok("1"));
    let dir=PathBuf::from(std::env::var_os("MOSAIC_BATCH_DIR").expect("private batch directory")).canonicalize().unwrap();
    let bins=PathBuf::from(std::env::var_os("MOSAIC_PEER_BIN_DIR").expect("trusted binary directory")).canonicalize().unwrap();
    let options=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([1280.,840.]).with_title("Mosaic — native composition experiment"),..Default::default()};
    eframe::run_native("Mosaic native composition",options,Box::new(move|cc|Ok(Box::new(Host::new(cc,dir,bins)))))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn physical_content_region(){let r=egui::Rect::from_min_max(egui::pos2(2.25,40.25),egui::pos2(642.75,480.75));assert_eq!(Region::from_rect(r,2.0),Region{x:5,y:81,w:1280,h:880});}
    #[test]fn request_allowlist(){assert_eq!(parse_request("12 finish\n"),(12,"finish"));}
    #[test]#[should_panic]fn no_arbitrary_paths(){parse_request("1 open /tmp/user");}
    #[test]#[should_panic]fn no_unknown_operation(){parse_request("1 arbitrary");}
}
}
