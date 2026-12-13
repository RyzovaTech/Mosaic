//! Private native-composition acceptance shell. Not a user-file editor or shipping binary.
#[cfg(not(target_os="linux"))]
fn main(){eprintln!("Mosaic native preview currently requires an authorized isolated Linux/X11 session. The legacy worker shell is available explicitly as --bin mosaic.");std::process::exit(2);}
#[cfg(target_os="linux")]
fn main()->eframe::Result{
    let args:Vec<_>=std::env::args_os().skip(1).collect();
    if args.len()==1&&args[0]=="--help"{
        println!("Mosaic — default native creative workspace (private synthetic QA only)");
        println!("Use the documented staged launcher on an authorized isolated Linux/X11 display. See docs/m13-native-installation.md.");
        println!("Legacy worker shell: cargo run -p mosaic --bin mosaic");
        return Ok(());
    }
    let explicit=args.len()==1&&args[0]=="--private-native-composition";
    let installed=args.is_empty()&&std::env::var_os("MOSAIC_BATCH_DIR").is_some_and(|p|std::path::PathBuf::from(p).join("qa-preview").is_file());
    if !(explicit||installed)||std::env::var("MOSAIC_PRIVATE_XVFB").as_deref()!=Ok("1")
        ||std::env::var_os("DISPLAY").is_none()||std::env::var_os("MOSAIC_BATCH_DIR").is_none()||std::env::var_os("MOSAIC_PEER_BIN_DIR").is_none(){
        eprintln!("Mosaic native launch refused: authorized isolated synthetic session and trusted staged binaries required. Use the documented QA launcher; no public installer or real-file mode.");
        std::process::exit(2);
    }
    println!("MOSAIC_M13E_NATIVE_ENTRY {}",if explicit{"explicit-fixture"}else{"default-installed"});
    linux::run()
}

#[cfg(target_os="linux")]
#[path="../branding.rs"] mod branding;
#[cfg(target_os="linux")]
mod linux {
use super::branding::{self,Mark};
use eframe::egui;
use mosaic_core::{Workspace,chrome::{Chrome,Page,CloseState},surface::{SurfaceRegistry,SurfaceId,Extent},lifecycle::{Attempt,Attempts},session_manifest::SessionManifest};
use raw_window_handle::{HasWindowHandle,RawWindowHandle};
use mosaic_core::native_ui::{parse_native_tabs,FocusOwner,focus_owner};
use mosaic_core::{document_service::FileOperation,file_admission::{preview_native_path,import_preview_photo,import_preview_photo_as,preview_photo_dialog_name,copy_preview_native,copy_preview_catalog_snapshot,copy_preview_catalog_journal}};
use mosaic_core::{live_linking::{Coordinator,Ticket,Completion,Fault as LinkFault},universal_project::{UniversalProject,NodeId,LinkId,LinkMode,Representation}};
use mosaic_core::resources::{Activity,activity,host_poll_ms,parse_rss_kib};
use mosaic_core::output_center::{History,Readiness,package_readiness,native_frame_readiness,publish_package_png,publish_saved_png};
use mosaic_core::split_view::{Axis as SplitAxis,Split,Rect as SplitRect};
use mosaic_core::shelf::{Shelf,Filter as ShelfFilter,Command as ShelfCommand,Context as ShelfContext,commands as shelf_commands};
use mosaic_core::link_navigator::{Navigator,Route,ConnectionView,Direction,route_status};
struct LinkFixture{coordinator:Coordinator,photo:NodeId,film:NodeId,link:LinkId,inflight:Option<Ticket>,blocked:bool}

use mosaic_core::{project_package::{Package,Entry,Availability,ProjectMode},universal_project::{NodeKind,AssetKind}};
fn fixture_project(root:&Path)->std::io::Result<Package>{
    let mut entries=Vec::new();
    for (w,folder,name) in [
        (Workspace::Photo,"photo","selected.pcraft"),(Workspace::Vector,"vector","selected.vectorcraft"),
        (Workspace::Film,"film","selected.fcproj"),(Workspace::Effects,"effects","selected.ecproj"),
        (Workspace::Light,"light","catalog"),(Workspace::Design,"design","selected.designcraft"),(Workspace::Pdf,"pdf","selected.pdf"),
    ]{
        let peer=root.join(slug(w));
        if fs::read_to_string(peer.join("exit"))?!="clean\n"{return Err(std::io::Error::other("native close not acknowledged"));}
        entries.push(Entry{kind:NodeKind::Document(w),title:format!("{} native document",w.name()),relative:format!("documents/{folder}/{name}"),source:peer.join(name)});
    }
    entries.push(Entry{kind:NodeKind::Asset(AssetKind::Raster),title:"Shared native artwork".into(),relative:"assets/shared.png".into(),source:root.join("photocraft/shared.png")});
    let project=Package::create(&root.join("fixture-project"),1,"Universal native project",&entries,Some(0))?;
    let portable=project.copy_portable(&root.join("portable-project"))?;
    assert_eq!(project.project(),portable.project());
    for n in portable.project().nodes(){assert_eq!(portable.availability(n.id()),Availability::Present);}
    // The original package and source remain intact while a copied project's
    // missing asset is reported. Restore only the synthetic copied PNG.
    let asset=portable.assets(Some(AssetKind::Raster))[0];
    let path=portable.root().join("assets/shared.png");let bytes=fs::read(&path)?;
    fs::remove_file(&path)?;
    assert_eq!(portable.availability(asset),Availability::Missing);
    assert!(portable.copy_portable(&root.join("must-not-copy")).is_err());
    assert!(!root.join("must-not-copy").exists());
    fs::write(&path,bytes)?;
    let reopened=Package::open(portable.root())?;
    assert_eq!(reopened.project(),project.project());
    assert_eq!(reopened.availability(asset),Availability::Present);
    println!("MOSAIC_M3_PORTABLE_PROJECT_PASS");
    Ok(reopened)
}
use std::{fs,path::{Path,PathBuf},process::{Child,Command,Stdio},time::{Duration,Instant}};
use x11rb::{connection::Connection,protocol::xproto::*,rust_connection::RustConnection};

fn slug(w:Workspace)->&'static str{match w{Workspace::Photo=>"photocraft",Workspace::Vector=>"vectorcraft",Workspace::Film=>"filmcraft",Workspace::Effects=>"effectcraft",Workspace::Light=>"lightcraft",Workspace::Design=>"designcraft",Workspace::Pdf=>"pdfcraft"}}
fn publish(dir:&Path,name:&str,value:&str){
    let path=dir.join(name);let tmp=dir.join(format!("{name}.tmp"));
    fs::write(&tmp,value).expect("private host record");fs::rename(tmp,path).expect("publish host record");
}
fn publish_observation(dir:&Path,name:&str,value:&str){
    if fs::read_to_string(dir.join(name)).is_ok_and(|old|old==value){return;}
    publish(dir,name,value);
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
    assert!(matches!(op,"state"|"edit"|"close"|"probe"|"finish"|"quit"|"crash"|"save_live"|"reopen_live"|"m1_edit"|"m1_save"|"m1_open"|"m1_finish"|"link_edit"|"link_reopen"|"recovery_edit"|"recovery_evidence"),"unknown fixture operation");
    (seq,op)
}
// Private opt-in policy: bounded attempts, no silent deletion of prior recovery.
const AUTO_DRAFT_INTERVAL:Duration=Duration::from_secs(10);
const AUTO_DRAFT_LIMIT:u8=3;
struct Peer{
    w:Workspace,attempt:Attempt,dir:PathBuf,child:Child,slot:u32,xid:Option<u32>,id:Option<SurfaceId>,
    started:Instant,ready:bool,seq:u64,mapped:bool,region:Option<Region>,activity:Option<(Activity,bool)>,startup_ms:Option<u128>,checkpoint:Option<PathBuf>,auto_due:Option<Instant>,auto_attempts:u8,
}
impl Drop for Peer{
    fn drop(&mut self){
        // Private synthetic documents only. Never use this abort policy with user files.
        if self.child.try_wait().ok().flatten().is_none(){let _=self.child.kill();let _=self.child.wait();}
    }
}
struct Pending{host_seq:u64,peer_seq:u64,w:Workspace,op:String,deadline:Instant,reply:Option<String>}
struct Host{
    conn:RustConnection,root:u32,window:u32,dir:PathBuf,bins:PathBuf,managed_x11:bool,
    chrome:Chrome,surfaces:SurfaceRegistry,attempts:Attempts,peers:Vec<Peer>,faults:Vec<(Workspace,String)>,chooser:bool,
    region:Region,focus_needed:bool,last_request:u64,pending:Option<Pending>,quitting:bool,
    saved:SessionManifest,restore_queue:Vec<Workspace>,restore_active:Option<Workspace>,restore_running:bool,
    project_mode:ProjectMode,project_message:String,
    link:Option<LinkFixture>,navigator:Option<Navigator>,
    about:Option<u8>,reduce_motion:bool,reveal_started:Option<Instant>,close_message:String,
    file_picker:Option<FileOperation>,file_name:String,import_picker:bool,os_dialog:Option<Child>,photo_recovery:Option<(u64,PathBuf)>,film_recovery:Option<(u64,PathBuf)>,other_recovery:Vec<(Workspace,u64,PathBuf)>,recover_light_start:bool,
    input_frame:u64,split:Option<Split>,low_resource:bool,resource_sample:Option<Instant>,resource_text:String,tabs_cache:Option<(Workspace,String,Option<usize>)>,output_open:bool,history:History,output_message:String,output_count:u64,restore_count:u64,
    shelf:Shelf,shelf_open:bool,shelf_query:String,shelf_filter:ShelfFilter,shelf_selected:Option<NodeId>,palette:bool,shelf_focus:bool,
}
impl Host{
    fn new(cc:&eframe::CreationContext<'_>,dir:PathBuf,bins:PathBuf)->Self{
        let window=match cc.window_handle().expect("root native handle").as_raw(){
            RawWindowHandle::Xlib(h)=>u32::try_from(h.window).expect("Xlib window id"),
            RawWindowHandle::Xcb(h)=>h.window.get(),_=>panic!("private X11 backend required"),
        };
        let (conn,screen)=x11rb::connect(None).expect("connect private display");
        let root=conn.setup().roots[screen].root;
        let managed_x11=dir.join("qa-preview").is_file()&&std::env::var("MOSAIC_MANAGED_X11").as_deref()==Ok("1");
        if managed_x11{
            // Only the staged, explicitly admitted private mode may accept a
            // reparenting window manager. The unmapped editor peers must still
            // originate directly under the server root before attachment.
            let atom=conn.intern_atom(true,b"_NET_SUPPORTING_WM_CHECK").unwrap().reply().unwrap().atom;
            assert_ne!(atom,0,"managed preview requires EWMH window manager");
            let property=conn.get_property(false,root,atom,AtomEnum::WINDOW,0,1).unwrap().reply().unwrap();
            assert!(property.value32().and_then(|mut v|v.next()).is_some_and(|w|w!=0),"managed preview requires active window manager");
            println!("MOSAIC_M13E_MANAGED_X11_ADMITTED");
        }else{
            assert_eq!(conn.query_tree(window).unwrap().reply().unwrap().parent,root,"private display without window manager required");
        }
        publish(&dir,"root",&format!("{window}\n"));
        // Only the explicit private automatic-restore run admits this package.
        // Manifest metadata is never interpreted as unrestricted filesystem authority.
        let mut restore_queue=Vec::new();let mut restore_active=None;
        let restore_running=std::env::var("MOSAIC_FIXTURE_AUTO_RESTORE").as_deref()==Ok("1");
        if restore_running{
            let manifest=SessionManifest::read(&dir.join("restart-fixtures/session.manifest")).expect("valid saved fixture manifest");
            assert_eq!(manifest.documents().len(),2);
            for d in manifest.documents(){
                assert!(matches!((d.workspace,d.filename.as_str()),(Workspace::Photo,"composition.pcraft")|(Workspace::Film,"composition.fcproj")));
                assert!(!restore_queue.contains(&d.workspace));
                assert!(dir.join("restart-fixtures").join(&d.filename).is_file());
                restore_queue.push(d.workspace);
            }
            restore_queue.reverse();restore_active=manifest.active_workspace();
            assert!(restore_active.is_some());
        }
        // Only the installed launcher may explicitly admit a copied saved
        // checkpoint into a fresh synthetic session. Never resume old IPC.
        let restart_kind=std::env::var("MOSAIC_QA_RESTART_RECOVERY").ok();
        let photo_recovery=if dir.join("qa-preview").is_file()&&matches!(restart_kind.as_deref(),Some("1"|"photo-draft")){
            let source=dir.join(if restart_kind.as_deref()==Some("photo-draft"){"qa-photo-draft-restart/recovery.pcraft"}else{"qa-photo-restart/recovery.pcraft"});
            if fs::symlink_metadata(&source).is_ok_and(|m|m.is_file()&&m.len()>0&&m.len()<=128*1024*1024){
                publish_observation(&dir,"ui-recovery-status","available\n");
                Some((0,source))
            }else{publish_observation(&dir,"ui-recovery-status","refused\n");None}
        }else{None};
        let mut film_recovery=None;let mut other_recovery=Vec::new();
        if dir.join("qa-preview").is_file(){
            for (w,kind,leaf) in [(Workspace::Film,"film","recovery.fcproj"),(Workspace::Vector,"vectorcraft","recovery.vectorcraft"),(Workspace::Effects,"effectcraft","recovery.ecproj"),(Workspace::Design,"designcraft","recovery.designcraft"),(Workspace::Pdf,"pdfcraft","recovery.pdf"),(Workspace::Light,"lightcraft","catalog.snap")]{
                if restart_kind.as_deref()!=Some(format!("{kind}-draft").as_str()){continue;}
                let source=dir.join(format!("qa-{kind}-draft-restart")).join(leaf);
                let valid=fs::symlink_metadata(&source).is_ok_and(|m|m.is_file()&&m.len()>0&&m.len()<=128*1024*1024)
                    &&(w!=Workspace::Light||fs::symlink_metadata(source.with_file_name("catalog.log")).is_ok_and(|m|m.is_file()&&m.len()>0&&m.len()<=128*1024*1024));
                if valid{
                    if w==Workspace::Film{film_recovery=Some((0,source));}else{other_recovery.push((w,0,source));}
                    publish_observation(&dir,&format!("ui-{}-recovery-status",if w==Workspace::Film{"film"}else{slug(w)}),"available\n");
                }
            }
        }
        Self{conn,root,window,dir,bins,managed_x11,chrome:Chrome::new(&Workspace::ALL),surfaces:SurfaceRegistry::default(),attempts:Attempts::default(),
            peers:Vec::new(),faults:Vec::new(),chooser:false,region:Region{x:0,y:60,w:1280,h:760},focus_needed:false,last_request:0,pending:None,quitting:false,saved:SessionManifest::default(),restore_queue,restore_active,restore_running,project_mode:ProjectMode::Standalone,project_message:String::new(),link:None,navigator:None,about:None,reduce_motion:true,reveal_started:None,close_message:String::new(),file_picker:None,file_name:String::new(),import_picker:false,os_dialog:None,photo_recovery,film_recovery,other_recovery,recover_light_start:false,input_frame:0,split:None,low_resource:false,resource_sample:None,resource_text:String::new(),tabs_cache:None,output_open:false,history:History::default(),output_message:String::new(),output_count:0,restore_count:0,shelf:Shelf::default(),shelf_open:false,shelf_query:String::new(),shelf_filter:ShelfFilter::All,shelf_selected:None,palette:false,shelf_focus:false}
    }
    fn active(&self)->Option<Workspace>{match self.chrome.active(){Page::Home=>None,Page::Editor(w)=>Some(w)}}
    fn open(&mut self,w:Workspace){
        self.file_picker=None;self.import_picker=false;self.about=None;
        if self.split.is_some_and(|s|!s.contains(w)){self.split=None;}
        if self.peers.iter().any(|p|p.w==w){self.chrome.open(w).unwrap();self.focus_needed=true;return;}
        // One attempt per workspace, not the previous global two-peer limit.
        let attempt=self.attempts.start(w).expect("new workspace attempt");
        self.chrome.open(w).unwrap();self.focus_needed=true;
        self.faults.retain(|(kind,_)|*kind!=w);
        match self.launch(attempt){
            Ok(peer)=>{
                let name=peer.dir.file_name().unwrap().to_str().unwrap();
                publish(&self.dir,&format!("directory-{}",slug(w)),name);
                self.peers.push(peer);
            }
            Err(err)=>{
                self.attempts.lost(attempt).unwrap();
                self.faults.push((w,format!("Could not start editor: {err}")));
            }
        }
    }
    fn launch(&self,attempt:Attempt)->Result<Peer,Box<dyn std::error::Error>>{
        let w=attempt.workspace;
        let name=if attempt.generation==1{slug(w).to_owned()}else{format!("{}-{}",slug(w),attempt.generation)};
        let dir=self.dir.join(name);fs::create_dir(&dir)?;
        if w==Workspace::Light&&self.recover_light_start{
            if !self.dir.join("qa-preview").is_file(){return Err("private catalog recovery only".into());}
            let (_,generation,source)=self.other_recovery.iter().find(|(kind,g,_)|*kind==w&&attempt.generation>*g)
                .ok_or("no lost catalog checkpoint")?;
            let folder=source.parent().ok_or("missing catalog checkpoint folder")?;
            if folder.parent()!=Some(self.dir.as_path()){return Err("invalid catalog checkpoint folder".into());}
            let catalog=dir.join("catalog");fs::create_dir(&catalog)?;
            if folder.file_name().and_then(|v|v.to_str()).is_some_and(|v|v.starts_with("qa-lightcraft-draft-")){
                copy_preview_catalog_journal(folder,&catalog,128*1024*1024)?;
            }else{copy_preview_catalog_snapshot(folder,&catalog,128*1024*1024)?;}
            publish(&dir,"recovered-catalog",&format!("{generation}\n"));
        }
        let restart=self.dir.join("restart-fixtures");
        if restart.is_dir(){
            let names:&[&str]=match w{
                Workspace::Photo=>&["composition.pcraft","photo-pixels.bin"],
                Workspace::Film=>&["composition.fcproj"],
                _=>return Err("unsupported restart fixture".into()),
            };
            let inputs=dir.join("restored-input");fs::create_dir(&inputs)?;
            for name in names{fs::copy(restart.join(name),inputs.join(name))?;}
        }
        let profile=dir.join("profile");fs::create_dir(&profile)?;
        let binary=self.bins.join(slug(w)).canonicalize()?;
        if !binary.starts_with(&self.bins)||!binary.is_file(){return Err("invalid staged binary".into());}
        let log=fs::File::create(dir.join("peer.log"))?;
        let mut cmd=Command::new(binary);
        cmd.arg("--private-composition-peer").env("MOSAIC_PEER_DIR",&dir).env("HOME",&profile).env_remove("WAYLAND_DISPLAY")
            .env("WGPU_BACKEND","vulkan").stdin(Stdio::null()).stdout(Stdio::from(log.try_clone()?)).stderr(Stdio::from(log));
        for (key,name) in [("XDG_CONFIG_HOME","config"),("XDG_DATA_HOME","data"),("XDG_CACHE_HOME","cache"),("XDG_STATE_HOME","state"),("TMPDIR","tmp")]{
            let path=profile.join(name);fs::create_dir(&path)?;cmd.env(key,path);
        }
        let slot=self.conn.generate_id()?;
        self.conn.create_window(x11rb::COPY_DEPTH_FROM_PARENT,slot,self.window,self.region.x,self.region.y,self.region.w,self.region.h,0,
            WindowClass::INPUT_OUTPUT,x11rb::COPY_FROM_PARENT,&CreateWindowAux::new().background_pixel(0x111111))?.check()?;
        let child=match cmd.spawn(){
            Ok(child)=>child,
            Err(err)=>{let _=self.conn.destroy_window(slot).and_then(|c|{let _=c.check();Ok(())});return Err(err.into());}
        };
        Ok(Peer{w,attempt,dir,child,slot,xid:None,id:None,started:Instant::now(),ready:false,seq:0,mapped:false,region:None,activity:None,startup_ms:None,checkpoint:None,auto_due:None,auto_attempts:0})
    }
    // Called only after try_wait observed termination. Do not turn loss into clean close.
    fn lose(&mut self,i:usize,message:String){
        let p=self.peers.remove(i);
        if p.w==Workspace::Photo&&self.dir.join("qa-preview").is_file(){
            // The recovery candidate originates from the lost attempt's own
            // verified native ACK, never a manifest or a directory scan.
            self.photo_recovery=p.checkpoint.clone().map(|path|(p.attempt.generation,path));
            publish_observation(&self.dir,"ui-recovery-status",if self.photo_recovery.is_some(){"available\n"}else{"unavailable\n"});
        }
        if p.w==Workspace::Film&&self.dir.join("qa-preview").is_file(){
            self.film_recovery=p.checkpoint.clone().map(|path|(p.attempt.generation,path));
            publish_observation(&self.dir,"ui-film-recovery-status",if self.film_recovery.is_some(){"available\n"}else{"unavailable\n"});
        }
        if !matches!(p.w,Workspace::Photo|Workspace::Film)&&self.dir.join("qa-preview").is_file(){
            self.other_recovery.retain(|(w,_,_)|*w!=p.w);
            if let Some(path)=p.checkpoint.clone(){self.other_recovery.push((p.w,p.attempt.generation,path));}
            publish_observation(&self.dir,&format!("ui-{}-recovery-status",slug(p.w)),if p.checkpoint.is_some(){"available\n"}else{"unavailable\n"});
        }
        if self.split.is_some_and(|s|s.contains(p.w)){self.split=None;}
        if matches!(p.w,Workspace::Photo|Workspace::Film){
            if let Some(l)=self.link.as_mut(){
                if let Some(ticket)=l.inflight.take(){l.coordinator.complete(&ticket,Completion::Unknown).unwrap();}
                l.blocked=true;publish(&self.dir,"link-state","unknown\n");
            }
        }
        self.attempts.lost(p.attempt).unwrap();
        if let Some(id)=p.id{self.surfaces.abandon(id).unwrap();}
        if let Ok(cookie)=self.conn.destroy_window(p.slot){let _=cookie.check();}
        self.faults.retain(|(w,_)|*w!=p.w);
        self.faults.push((p.w,message));
        if let Some(q)=self.pending.take(){
            if q.w==p.w{
                if matches!(q.op.as_str(),"ui_close"|"ui_close_document"){self.close_message="Editor lost during close; clean shutdown was not confirmed.".into();publish_observation(&self.dir,if q.op=="ui_close"{"ui-close-status"}else{"ui-document-close-status"},"lost\n");}
                else if matches!(q.op.as_str(),"ui_photo_draft"|"ui_auto_draft"){publish_observation(&self.dir,if q.op=="ui_auto_draft"{"ui-auto-draft-status"}else{"ui-draft-status"},"lost\n");}
                else if matches!(q.op.as_str(),"ui_save_native"|"ui_reopen_native"){self.close_message="File operation outcome unknown; inspect retained files before retry.".into();publish_observation(&self.dir,"ui-file-status","lost\n");}
                else{publish(&self.dir,"reply",&format!("{} lost\n",q.host_seq));}
            }
            else{self.pending=Some(q);}
        }
        self.focus_needed=true;
        println!("MOSAIC_R13_PEER_LOST {}",slug(p.w));
    }
    fn poll_losses(&mut self){
        let mut lost=Vec::new();
        for (i,p) in self.peers.iter_mut().enumerate(){
            // The command handler validates acknowledged exits and handles failed exits.
            if self.pending.as_ref().is_some_and(|q|q.w==p.w&&matches!(q.op.as_str(),"finish"|"m1_finish"|"ui_close")){continue;}
            if let Ok(Some(status))=p.child.try_wait(){lost.push((i,format!("Editor exited ({status}). Unsaved changes may be lost. Retry starts a fresh fixture.")));}
        }
        for (i,message) in lost.into_iter().rev(){self.lose(i,message);}
    }
    fn set_page(&mut self,page:Page){
        self.file_picker=None;self.import_picker=false;self.about=None;
        if self.split.is_some_and(|s|!matches!(page,Page::Editor(w) if s.contains(w))){self.split=None;}
        self.chrome.focus(page).unwrap();self.chooser=false;self.navigator=None;self.shelf_open=false;self.output_open=false;self.focus_needed=true;
    }
    fn region_part(&self,part:SplitRect)->Region{
        Region{x:self.region.x+i16::try_from(part.x).unwrap(),y:self.region.y+i16::try_from(part.y).unwrap(),w:part.w,h:part.h}
    }
    fn observe_split_focus(&mut self){
        if self.focus_needed||self.pending.is_some()||self.chooser||self.navigator.is_some()||self.shelf_open||self.output_open{return;}
        let Some(split)=self.split else{return};
        // Adopt only a real X11 focus transition to a ready member of this pair.
        // Pointer delivery itself remains native; no synthetic input forwarding.
        if let Ok(cookie)=self.conn.get_input_focus(){if let Ok(reply)=cookie.reply(){
            if let Some(w)=self.peers.iter().find(|p|p.ready&&split.contains(p.w)&&p.xid==Some(reply.focus)).map(|p|p.w){
                if self.active()!=Some(w){self.chrome.focus(Page::Editor(w)).unwrap();}
            }
        }}
    }
    fn poll_attach(&mut self){
        let active=self.active();
        for p in &mut self.peers{
            if p.xid.is_some(){continue;}
            assert!(p.started.elapsed()<Duration::from_secs(75),"native peer startup timed out");
            if p.child.try_wait().unwrap().is_some(){continue;}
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
                if p.ready{
                    self.attempts.ready(p.attempt).unwrap();self.focus_needed=true;
                    p.startup_ms=Some(p.started.elapsed().as_millis());
                    println!("MOSAIC_M9_NATIVE_STARTUP_MS {} {}",slug(p.w),p.startup_ms.unwrap());
                }
            }
        }
    }
    fn owns_x11_focus(&self)->bool{
        // X11 special focus values (None/PointerRoot) and unrelated clients
        // cannot authorize us to take focus. Bound the ancestor walk.
        let Some(mut xid)=self.conn.get_input_focus().ok().and_then(|c|c.reply().ok()).map(|r|r.focus)else{return false;};
        for _ in 0..16{
            if xid==self.window{return true;}
            if xid<=1||xid==self.root{return false;}
            let Some(parent)=self.conn.query_tree(xid).ok().and_then(|c|c.reply().ok()).map(|r|r.parent)else{return false;};
            if parent==xid{return false;}xid=parent;
        }
        false
    }
    fn sync_surfaces(&mut self){
        // Capture ownership before hiding a formerly focused peer. In managed
        // mode an unrelated application must not lose its focus to Mosaic.
        let may_focus=!self.managed_x11||self.owns_x11_focus();
        let active=self.active();let navigator_open=self.navigator.is_some()||self.shelf_open||self.output_open||self.file_picker.is_some()||self.import_picker;
        let split=self.split.and_then(|s|s.partition(self.region.w,self.region.h).map(|p|(s,self.region_part(p.first),self.region_part(p.second))));
        if self.split.is_some()&&split.is_none(){self.split=None;self.focus_needed=true;}
        let mut focused=None;let mut native_focus=None;
        for p in &mut self.peers{
            let Some(xid)=p.xid else{continue};
            let pane=split.and_then(|(s,a,b)|if s.first==p.w{Some(a)}else if s.second==p.w{Some(b)}else{None});
            let region=pane.unwrap_or(self.region);
            let visible=!navigator_open&&(active==Some(p.w)||pane.is_some());
            // Preserve the native resize contract for every attached peer,
            // including hidden sessions. Only skip unchanged geometry. Hidden
            // repaint cadence is a separate cooperative optimization.
            if p.region!=Some(region){
                self.conn.configure_window(p.slot,&ConfigureWindowAux::new().x(i32::from(region.x)).y(i32::from(region.y)).width(u32::from(region.w)).height(u32::from(region.h))).unwrap().check().unwrap();
                self.conn.configure_window(xid,&ConfigureWindowAux::new().x(0).y(0).width(u32::from(region.w)).height(u32::from(region.h))).unwrap().check().unwrap();
                self.surfaces.resize(p.id.unwrap(),region.extent()).unwrap();
                p.region=Some(region);
            }
            let role=(activity(p.ready,visible),self.low_resource);
            if p.activity!=Some(role){
                publish(&p.dir,"host-activity",&format!("{} {}\n",role.0.label(),u8::from(role.1)));
                p.activity=Some(role);
            }
            if visible&&!p.mapped{
                self.conn.map_window(p.slot).unwrap().check().unwrap();self.conn.map_window(xid).unwrap().check().unwrap();p.mapped=true;
            }else if !visible&&p.mapped{
                self.conn.unmap_window(p.slot).unwrap().check().unwrap();p.mapped=false;
            }
            if visible&&p.ready&&active==Some(p.w){focused=p.id;native_focus=Some(xid);}
        }
        self.surfaces.focus(focused).unwrap();
        if self.focus_needed&&may_focus&&(!self.managed_x11||self.conn.get_window_attributes(self.window).ok().and_then(|c|c.reply().ok()).is_some_and(|r|r.map_state==MapState::VIEWABLE)){
            let blocked=active.is_none()||self.faults.iter().any(|(w,_)|Some(*w)==active);
            match focus_owner(active,self.chooser||navigator_open,blocked,native_focus.is_some()){
                FocusOwner::Chrome=>{
                    self.conn.set_input_focus(InputFocus::PARENT,self.window,x11rb::CURRENT_TIME).unwrap().check().unwrap();self.focus_needed=false;
                }
                FocusOwner::Native(_)=>{
                    self.conn.set_input_focus(InputFocus::PARENT,native_focus.expect("ready native focus"),x11rb::CURRENT_TIME).unwrap().check().unwrap();self.focus_needed=false;
                }
            }
        }
        self.conn.flush().unwrap();
    }
    fn restore_step(&mut self){
        if !self.restore_running||!self.faults.is_empty()||self.peers.iter().any(|p|!p.ready){return;}
        if self.conn.get_window_attributes(self.window).unwrap().reply().unwrap().map_state!=MapState::VIEWABLE{return;}
        if let Some(w)=self.restore_queue.pop(){self.open(w);return;}
        if let Some(w)=self.restore_active.take(){
            self.set_page(Page::Editor(w));self.restore_running=false;
            println!("MOSAIC_R13_AUTO_RESTORE_ADMITTED");
        }
    }
    // Only explicit private fixture publication can create this connection.
    // Native target updates are admitted on activation, never broadcast.
    fn link_step(&mut self){
        if self.pending.is_some()||self.chooser||self.navigator.is_some()||self.shelf_open||self.output_open||self.active()!=Some(Workspace::Film){return;}
        let Some(l)=self.link.as_mut() else{return};
        if l.blocked||l.inflight.is_some()||l.coordinator.unknown(){return;}
        // Avoid filesystem probes and graph planning for an already applied,
        // paused, snapshot or independent route. Still recheck missing pending
        // sources on subsequent eligible frames.
        let Some(link)=l.coordinator.graph().link(l.link)else{return;};
        if !l.coordinator.enabled()||l.coordinator.paused(l.link)||link.mode()!=LinkMode::Live||
            l.coordinator.graph().export_ready(l.film).unwrap_or(false){return;}
        let revision=l.coordinator.graph().node(l.photo).unwrap().revision();
        let source=self.dir.join(format!("linked-assets/revision-{revision}/artwork.png"));
        let present=fs::symlink_metadata(&source).is_ok_and(|m|m.file_type().is_file()&&m.len()<=1024*1024);
        let Some(p)=self.peers.iter_mut().find(|p|p.w==Workspace::Film&&p.ready)else{return};
        if self.surfaces.accepts_input(p.id.unwrap()).is_err(){return;}
        // The peer checks authoritative dirty state immediately before mutation.
        match l.coordinator.begin(l.film,present,true){
            Ok(Some(ticket))=>{
                assert_eq!(ticket.plan().inputs().len(),1);
                assert_eq!(ticket.plan().inputs()[0].revision,revision);
                assert!(matches!(revision,1|2));
                p.seq+=1;let op=format!("link_apply_{revision}");
                publish(&p.dir,"request",&format!("{} {op}\n",p.seq));
                l.inflight=Some(ticket);
                self.pending=Some(Pending{host_seq:0,peer_seq:p.seq,w:Workspace::Film,op,deadline:Instant::now()+Duration::from_secs(75),reply:None});
            }
            Err(LinkFault::MissingSource)=>publish(&self.dir,"link-state","missing\n"),
            Err(LinkFault::Paused)=>{},
            Ok(None)=>{},
            Err(_)=>{l.blocked=true;publish(&self.dir,"link-state","blocked\n");}
        }
    }
    fn shelf_context(&self)->ShelfContext{
        ShelfContext{idle:self.pending.is_none(),links:self.dir.join("link-fixture").is_file(),
            project:matches!(self.project_mode,ProjectMode::Project(_)),
            can_link:self.dir.join("link-fixture").is_file()&&self.link.is_none()&&self.can_publish_artwork()}
    }
    fn show_shelf(&mut self,palette:bool){
        self.about=None;self.navigator=None;self.chooser=false;self.output_open=false;self.shelf_open=true;self.palette=palette;
        self.shelf_query.clear();self.shelf_filter=ShelfFilter::All;self.shelf_selected=None;
        self.shelf_focus=true;self.focus_needed=true;
        if let ProjectMode::Project(p)=&self.project_mode{self.shelf.bind(p.project());}
    }
    fn linked_frame(&self)->(Readiness,Option<PathBuf>){
        let Some(l)=self.link.as_ref()else{return (Readiness::Unsupported,None)};
        // Only a committed M4 frame paired with a live applied revision. Never
        // describe this as the current unsaved editor render.
        let Some(link)=l.coordinator.graph().link(l.link)else{return (Readiness::Unsupported,None)};
        if link.mode()!=LinkMode::Live{return (Readiness::Unsupported,None);}
        let rev=link.applied_revision();
        let path=self.dir.join(format!("filmcraft/program-{rev}.png"));
        let source=self.dir.join(format!("linked-assets/revision-{rev}/artwork.png"));
        let saved=self.dir.join(format!("filmcraft/linked-{rev}.fcproj"));
        let present=rev>0&&[&path,&source,&saved].iter().all(|p|fs::symlink_metadata(p).is_ok_and(|m|m.file_type().is_file()));
        let ready=native_frame_readiness(l.coordinator.graph(),l.film,present,l.blocked||l.coordinator.unknown()||self.pending.is_some());
        (ready,(ready==Readiness::Ready).then_some(path))
    }
    fn output_readiness(&self)->Readiness{
        match &self.project_mode{
            ProjectMode::Project(p) if self.peers.is_empty()&&self.pending.is_none()=>package_readiness(p),
            ProjectMode::Project(_)=>Readiness::BusyOrUnknown,
            ProjectMode::Standalone=>self.linked_frame().0,
        }
    }
    fn connection_view(&self)->Option<ConnectionView>{
        let l=self.link.as_ref()?;
        let link=l.coordinator.graph().link(l.link);
        let state=bounded(&self.dir,"link-state",64).unwrap_or_default();
        Some(ConnectionView{exists:link.is_some(),snapshot:link.is_some_and(|v|v.mode()==LinkMode::Snapshot),
            applied:link.map_or(0,|v|v.applied_revision()),source_revision:l.coordinator.graph().node(l.photo).unwrap().revision(),
            enabled:l.coordinator.enabled(),paused:l.coordinator.paused(l.link),missing:state.trim()=="missing",
            conflict:l.blocked&&state.trim()!="unknown",unknown:l.coordinator.unknown()||state.trim()=="unknown",busy:self.pending.is_some()})
    }
    fn can_publish_artwork(&self)->bool{
        self.active()==Some(Workspace::Photo)&&self.pending.is_none()&&
        self.peers.iter().any(|p|p.w==Workspace::Photo&&p.ready)&&
        self.peers.iter().any(|p|p.w==Workspace::Film&&p.ready)&&
        self.dir.join("filmcraft/live-save.fcproj").is_file()&&
        self.link.as_ref().is_none_or(|l|!l.blocked&&l.coordinator.graph().link(l.link).is_some_and(|v|v.mode()==LinkMode::Live)&&
            l.coordinator.graph().node(l.photo).unwrap().revision()==1&&l.coordinator.graph().export_ready(l.film).unwrap())
    }
    fn link_published(&mut self,revision:u64){
        assert!(self.dir.join("link-fixture").is_file());
        assert!(self.dir.join(format!("photocraft/source-{revision}.pcraft")).is_file());
        assert!(self.dir.join(format!("linked-assets/revision-{revision}/artwork.png")).is_file());
        if revision==1{
            assert!(self.link.is_none()&&self.dir.join("filmcraft/live-save.fcproj").is_file());
            let mut graph=UniversalProject::new(0x4c494e4b,"Native linked campaign").unwrap();
            let photo=graph.register(NodeKind::Document(Workspace::Photo),"Artwork","photocraft/source-1.pcraft").unwrap();
            let film=graph.register(NodeKind::Document(Workspace::Film),"Film","filmcraft/live-save.fcproj").unwrap();
            let mut coordinator=Coordinator::new(graph);let link=coordinator.connect(photo,film,Representation::Png).unwrap();
            self.link=Some(LinkFixture{coordinator,photo,film,link,inflight:None,blocked:false});
        }else{
            let l=self.link.as_mut().unwrap();
            assert_eq!(l.coordinator.publish(l.photo,1,"Artwork","photocraft/source-2.pcraft").unwrap(),2);
        }
        publish(&self.dir,"link-state",&format!("pending {revision}\n"));
    }
    fn link_applied(&mut self,refused:bool){
        let l=self.link.as_mut().unwrap();let ticket=l.inflight.take().unwrap();
        let revision=ticket.plan().inputs()[0].revision;
        if refused{
            l.coordinator.complete(&ticket,Completion::RefusedBeforeMutation).unwrap();
            l.blocked=true;publish(&self.dir,"link-state","conflict\n");return;
        }
        assert!(self.dir.join(format!("filmcraft/program-{revision}.png")).is_file());
        assert!(self.dir.join(format!("filmcraft/linked-{revision}.fcproj")).is_file());
        l.coordinator.complete(&ticket,Completion::Committed).unwrap();
        l.coordinator.relocate_committed(l.film,"Film",&format!("filmcraft/linked-{revision}.fcproj")).unwrap();
        assert!(l.coordinator.graph().export_ready(l.film).unwrap());
        l.coordinator.graph().write_checkpoint(&self.dir.join(format!("project-{revision}.mosaic"))).unwrap();
        publish(&self.dir,"link-state",&format!("current {revision}\n"));
        println!("MOSAIC_NATIVE_LINK_REVISION_PASS {revision}");
    }
    fn request(&mut self,ctx:&egui::Context){
        if self.pending.is_some()||self.navigator.is_some()||self.shelf_open||self.output_open{return;}
        let Some(req)=bounded(&self.dir,"request",64) else{return};
        let (seq,op)=parse_request(&req);
        if seq==self.last_request{return;}
        assert_eq!(seq,self.last_request+1);self.last_request=seq;
        if op=="quit"{
            assert!(self.peers.is_empty(),"host must not close live editors");
            if !self.saved.documents().is_empty(){
                self.saved.write_new(&self.dir.join("session.manifest")).expect("publish clean saved-document snapshot");
            }
            self.quitting=true;publish(&self.dir,"reply",&format!("{seq} quit\n"));ctx.send_viewport_cmd(egui::ViewportCommand::Close);return;
        }
        let w=self.active().expect("active editor");
        if op.starts_with("m1_"){
            let installed_test=self.dir.join("qa-preview").is_file()&&self.dir.join("qa-lifecycle-fixture").is_file()
                &&(matches!(w,Workspace::Vector|Workspace::Design|Workspace::Pdf|Workspace::Film|Workspace::Effects|Workspace::Light)&&matches!(op,"m1_edit"|"m1_save")||w==Workspace::Light&&op=="m1_open");
            assert!(self.dir.join("m1-fixture").is_file()||installed_test);
        }
        if op.starts_with("link_"){assert!(self.dir.join("link-fixture").is_file());assert_eq!(w,if op=="link_reopen"{Workspace::Film}else{Workspace::Photo});}
        if op=="recovery_evidence"{
            assert!(matches!(w,Workspace::Photo|Workspace::Vector|Workspace::Effects|Workspace::Design|Workspace::Pdf|Workspace::Light)
                &&self.dir.join("qa-preview").is_file()&&self.dir.join("qa-lifecycle-fixture").is_file(),
                "private native recovery evidence only");
        }
        if op=="recovery_edit"{
            assert!(w==Workspace::Photo&&self.dir.join("qa-preview").is_file()
                &&self.dir.join("qa-lifecycle-fixture").is_file()
                &&self.photo_recovery.as_ref().is_some_and(|(g,_)|self.peers.iter().any(|p|p.w==w&&p.ready&&p.attempt.generation>*g)),
                "private lost-attempt recovery fixture only");
        }
        let p=self.peers.iter_mut().find(|p|p.w==w&&p.ready).expect("ready native editor");
        self.surfaces.accepts_input(p.id.unwrap()).expect("active surface");
        if op=="crash"{
            // Synthetic CI fault injection only: never terminate a production document owner.
            p.child.kill().expect("inject private fixture process loss");
            self.pending=Some(Pending{host_seq:seq,peer_seq:p.seq,w,op:op.into(),deadline:Instant::now()+Duration::from_secs(20),reply:None});return;
        }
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
        if pending.op=="crash"{self.pending=Some(pending);return;}
        if pending.reply.is_none(){
            if let Some(reply)=bounded(&p.dir,"reply",160){
                let fields:Vec<_>=reply.split_whitespace().collect();
                assert_eq!(fields.len(),7,"native reply shape");
                if fields[0].parse::<u64>().unwrap()==pending.peer_seq{
                    let expected=match pending.op.as_str(){"state"=>"state","edit"=>"edited","close"=>"refused","finish"=>"saved","save_live"=>"live_saved","reopen_live"=>"live_reopened","m1_edit"=>"m1_edited","m1_save"=>"m1_saved","m1_open"|"m1_finish"=>fields[1],"ui_close"=>{assert!(matches!(fields[1],"ui_dirty"|"ui_documents"|"ui_unknown"|"ui_closed"));fields[1]},"ui_close_document"=>{assert!(matches!(fields[1],"ui_dirty"|"ui_documents"|"ui_unknown"|"ui_doc_closed"));fields[1]},"ui_save_native"|"ui_reopen_native"=>{assert!(matches!(fields[1],"ui_file_saved"|"ui_file_copied"|"ui_file_flushed"|"ui_file_opened"|"ui_file_dirty"|"ui_file_exists"|"ui_file_invalid"|"ui_file_failed"));fields[1]},"ui_photo_draft"|"ui_auto_draft"=>{assert!(matches!(fields[1],"ui_draft_copied"|"ui_draft_refused"));fields[1]},"probe"=>fields[1],"recovery_edit"=>"recovery_edited","recovery_evidence"=>"recovery_observed","link_edit"=>"link_edited","link_publish_1"|"link_publish_2"=>"link_published","link_apply_1"|"link_apply_2"=>{assert!(matches!(fields[1],"link_applied"|"link_refused"));fields[1]},"link_reopen"=>"link_reopened",_=>unreachable!()};
                    assert_eq!(fields[1],expected);
                    assert!(matches!(fields[1],"state"|"edited"|"refused"|"saved"|"undo"|"redo"|"other"|"unsupported"|"live_saved"|"live_reopened"|"m1_edited"|"m1_saved"|"m1_opened"|"m1_closed"|"m1_dirty"|"m1_order"|"ui_dirty"|"ui_documents"|"ui_unknown"|"ui_closed"|"ui_doc_closed"|"ui_file_saved"|"ui_file_copied"|"ui_file_flushed"|"ui_file_opened"|"ui_file_dirty"|"ui_file_exists"|"ui_file_invalid"|"ui_file_failed"|"ui_draft_copied"|"ui_draft_refused"|"recovery_edited"|"recovery_observed"|"link_edited"|"link_published"|"link_applied"|"link_refused"|"link_reopened"));
                    for field in &fields[2..]{let _:u64=field.parse().unwrap();}
                    pending.reply=Some(fields[1..].join(" "));
                }
            }
        }
        let closing=pending.op=="finish"||(pending.op=="m1_finish"&&pending.reply.as_ref().is_some_and(|s|s.starts_with("m1_closed ")))||
            (pending.op=="ui_close"&&pending.reply.as_ref().is_some_and(|s|s.starts_with("ui_closed ")));
        if closing{
            if let Some(status)=p.child.try_wait().unwrap(){
                if !status.success()||bounded(&p.dir,"exit",16).as_deref()!=Some("clean\n")||pending.reply.is_none(){
                    self.pending=Some(pending);self.lose(i,format!("Editor exited without clean acknowledgment ({status})."));return;
                }
                // The app verified and closed its fixture before acknowledging shutdown.
                let reply=pending.reply.as_ref().expect("missing native completion");
                // Only acknowledged saved fixtures may enter the persisted snapshot.
                // Restoration of copies never records a false new save.
                if pending.op=="finish"&&!p.dir.join("restored-input").is_dir(){
                    let filename=match p.w{Workspace::Photo=>Some("composition.pcraft"),Workspace::Film=>Some("composition.fcproj"),_=>None};
                    if let Some(name)=filename{
                        assert!(p.dir.join(name).is_file());
                        let id=self.saved.record_saved(p.w,name).expect("saved document identity");
                        self.saved.select(Some(id)).unwrap();
                    }
                }
                self.attempts.closed(p.attempt).unwrap();
                self.surfaces.detach(p.id.unwrap()).unwrap();
                self.conn.destroy_window(p.slot).unwrap().check().unwrap();
                println!("MOSAIC_R12_CLEAN_EXIT_PASS {}",slug(p.w));
                self.peers.remove(i);if self.split.is_some_and(|s|s.contains(pending.w)){self.split=None;}
                self.chrome.close(pending.w,CloseState::EmptyAndIdle).unwrap();
                self.focus_needed=true;
                if pending.op=="ui_close"{self.close_message="Workspace closed after native lifecycle acknowledgment.".into();publish_observation(&self.dir,"ui-close-status","closed\n");}
                else{publish(&self.dir,"reply",&format!("{} {reply}\n",pending.host_seq));}
                return;
            }
        }else{
            if let Some(status)=p.child.try_wait().unwrap(){self.pending=Some(pending);self.lose(i,format!("Editor exited during request ({status})."));return;}
            if let Some(reply)=pending.reply.as_ref(){
                match pending.op.as_str(){
                    "ui_close"=>{
                        let (label,message)=if reply.starts_with("ui_dirty "){("dirty","Unsaved changes. Save or close documents using the original editor first.")}
                        else if reply.starts_with("ui_documents "){("documents","Close all documents in the original editor first.")}
                        else{("unknown","The native empty-session state could not be confirmed.")};
                        self.close_message=message.into();self.focus_needed=true;
                        publish_observation(&self.dir,"ui-close-status",&format!("{label}\n"));
                    },
                    "ui_close_document"=>{
                        let (label,message)=if reply.starts_with("ui_doc_closed "){("closed","Saved native document closed. Workspace remains open.")}
                        else if reply.starts_with("ui_dirty "){("dirty","Unsaved changes. Save the document first.")}
                        else if reply.starts_with("ui_documents "){("documents","Exactly one saved native document required.")}
                        else{("unknown","Native document close could not be confirmed.")};
                        self.close_message=message.into();self.focus_needed=true;
                        publish_observation(&self.dir,"ui-document-close-status",&format!("{label}\n"));
                    },
                    "ui_photo_draft"|"ui_auto_draft"=>{
                        let automatic=pending.op=="ui_auto_draft";
                        let label=if reply.starts_with("ui_draft_copied "){
                            let result=(||->std::io::Result<PathBuf>{
                                let (kind,suffix)=match pending.w{Workspace::Photo=>("photo","pcraft"),Workspace::Pdf=>("pdfcraft","pdf"),Workspace::Design=>("designcraft","designcraft"),Workspace::Vector=>("vectorcraft","vectorcraft"),Workspace::Film=>("film","fcproj"),Workspace::Effects=>("effectcraft","ecproj"),Workspace::Light=>("lightcraft","catalog")};
                                let name=format!("draft-{}.{suffix}",pending.peer_seq);
                                let folder=self.dir.join(format!("qa-{kind}-draft-{}-{}",p.attempt.generation,pending.peer_seq));
                                let mut builder=fs::DirBuilder::new();
                                #[cfg(unix)]{
                                    use std::os::unix::fs::DirBuilderExt;builder.mode(0o700);
                                }
                                builder.create(&folder)?;
                                let copy=if pending.w==Workspace::Light{
                                    copy_preview_catalog_journal(&p.dir.join(&name),&folder,128*1024*1024)?
                                }else{copy_preview_native(pending.w,&p.dir,&folder,&name,&name,128*1024*1024)?};
                                // Distinct durable receipts for explicit restart admission.
                                {
                                    use std::io::Write;
                                    let mut options=fs::OpenOptions::new();options.write(true).create_new(true);
                                    #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;options.mode(0o600);}
                                    let mut receipt=options.open(folder.join("draft.ready"))?;
                                    if pending.w==Workspace::Photo{
                                        writeln!(receipt,"MOSAIC_PHOTO_DRAFT 1 {name} {}",fs::metadata(&copy)?.len())?;
                                    }else if pending.w==Workspace::Light{
                                        writeln!(receipt,"MOSAIC_NATIVE_DRAFT 1 {kind} catalog.snap {} {}",fs::metadata(&copy)?.len(),fs::metadata(folder.join("catalog.log"))?.len())?;
                                    }else{
                                        writeln!(receipt,"MOSAIC_NATIVE_DRAFT 1 {kind} {name} {}",fs::metadata(&copy)?.len())?;
                                    }
                                    receipt.sync_all()?;
                                }
                                fs::File::open(&folder)?.sync_all()?;
                                fs::File::open(&self.dir)?.sync_all()?;
                                Ok(copy)
                            })();
                            match result{
                                Ok(copy)=>{p.checkpoint=Some(copy);"protected"},
                                Err(err)=>{eprintln!("{} draft checkpoint not confirmed: {err}",pending.w.name());"failed"},
                            }
                        }else{"refused"};
                        self.close_message=if pending.w==Workspace::Light{format!("Catalog journal checkpoint: {label}. Native journal flush, not a document draft.")}
                        else{format!("{} draft: {label}. This is not a normal Save; unsaved changes remain dirty.",pending.w.name())};
                        if !automatic{self.focus_needed=true;}
                        publish_observation(&self.dir,if automatic{"ui-auto-draft-status"}else{"ui-draft-status"},&format!("{label}\n"));
                    },
                    "ui_save_native"|"ui_reopen_native"=>{
                        let label=match reply.split_whitespace().next().unwrap_or(""){
                            "ui_file_saved"=>"saved","ui_file_copied"=>"copied","ui_file_flushed"=>"flushed","ui_file_opened"=>"opened","ui_file_dirty"=>"dirty","ui_file_exists"=>"exists","ui_file_invalid"=>"invalid",_=>"failed",
                        };
                        self.close_message=format!("Native {} file operation: {label}.",pending.w.name());
                        // A sequence-matched native publication ACK only:
                        // Design copy does NOT mark the original saved; Light
                        // acknowledges a compacted catalog, not a file save.
                        let checkpoint_ack=match pending.w{
                            Workspace::Design=>label=="copied",
                            Workspace::Light=>label=="flushed",
                            _=>label=="saved",
                        };
                        if pending.op=="ui_save_native"&&checkpoint_ack{
                            let (kind,receipt_kind,status_key)=match pending.w{
                                Workspace::Photo=>("photo","MOSAIC_PHOTO_CHECKPOINT","ui-checkpoint-status".to_owned()),
                                Workspace::Film=>("film","MOSAIC_FILM_CHECKPOINT","ui-film-checkpoint-status".to_owned()),
                                w=>(slug(w),"MOSAIC_NATIVE_CHECKPOINT",format!("ui-{}-checkpoint-status",slug(w))),
                            };
                            let checkpoint=(||->std::io::Result<PathBuf>{
                                let record=bounded(&p.dir,"ui-file-selection",120).ok_or_else(||std::io::Error::other("missing save selection"))?;
                                let (ticket,name)=record.trim_end().split_once(' ').ok_or_else(||std::io::Error::other("invalid save selection"))?;
                                if ticket.parse::<u64>().ok()!=Some(pending.peer_seq){return Err(std::io::Error::other("stale save selection"));}
                                let folder=self.dir.join(format!("qa-{kind}-checkpoint-{}-{}",p.attempt.generation,pending.peer_seq));
                                fs::create_dir(&folder)?;
                                #[cfg(unix)]{
                                    use std::os::unix::fs::PermissionsExt;
                                    fs::set_permissions(&folder,fs::Permissions::from_mode(0o700))?;
                                }
                                let result=if pending.w==Workspace::Light{
                                    let catalog=preview_native_path(Workspace::Light,&p.dir,name)?;
                                    let log=fs::symlink_metadata(catalog.join("catalog.log"))?;
                                    if !log.is_file()||log.len()!=0{return Err(std::io::Error::other("catalog must have empty compacted journal"));}
                                    copy_preview_catalog_snapshot(&catalog,&folder,128*1024*1024)
                                }else{copy_preview_native(pending.w,&p.dir,&folder,name,name,128*1024*1024)};
                                if result.is_err(){let _=fs::remove_dir(&folder);}
                                let copy=result?;
                                // Durable per-checkpoint receipt, after durable
                                // payload publication and before acknowledging.
                                // A crash before this receipt leaves no admitted
                                // restart candidate for this attempt.
                                use std::io::Write;
                                let mut options=fs::OpenOptions::new();options.write(true).create_new(true);
                                #[cfg(unix)]{
                                    use std::os::unix::fs::OpenOptionsExt;
                                    options.mode(0o600);
                                }
                                let mut receipt=options.open(folder.join("checkpoint.ready"))?;
                                let leaf=copy.file_name().and_then(|v|v.to_str()).ok_or_else(||std::io::Error::other("checkpoint leaf"))?;
                                writeln!(receipt,"{receipt_kind} 1 {leaf} {}",fs::metadata(&copy)?.len())?;
                                receipt.sync_all()?;drop(receipt);
                                fs::File::open(&folder)?.sync_all()?;
                                fs::File::open(&self.dir)?.sync_all()?;
                                Ok(copy)
                            })();
                            match checkpoint{
                                Ok(copy)=>{
                                    p.checkpoint=Some(copy.clone());
                                    let relative=copy.strip_prefix(&self.dir).expect("private checkpoint").to_str().expect("portable checkpoint");
                                    publish_observation(&self.dir,&status_key,&format!("saved {relative}\n"));
                                    self.close_message.push_str(" Independent saved checkpoint retained.");
                                },
                                Err(err)=>{
                                    eprintln!("{} checkpoint not confirmed: {err}",pending.w.name());
                                    publish_observation(&self.dir,&status_key,"failed\n");
                                    self.close_message.push_str(" Recovery copy not confirmed; original save acknowledged.");
                                },
                            }
                        }
                        self.focus_needed=true;publish_observation(&self.dir,"ui-file-status",&format!("{label}\n"));
                    },
                    "link_publish_1"=>self.link_published(1),
                    "link_publish_2"=>self.link_published(2),
                    "link_apply_1"|"link_apply_2"=>{self.link_applied(reply.starts_with("link_refused "));return;},
                    _=>{},
                }
                if pending.host_seq!=0{publish(&self.dir,"reply",&format!("{} {reply}\n",pending.host_seq));}return;
            }
        }
        self.pending=Some(pending);
    }
    fn start_os_photo_dialog(&mut self){
        if self.os_dialog.is_some()||!self.dir.join("qa-preview").is_file()||self.pending.is_some()
            ||self.active()!=Some(Workspace::Photo)||self.chooser||self.navigator.is_some()||self.shelf_open||self.output_open||self.split.is_some(){return;}
        let inbox=self.dir.join("qa-photo-inbox");
        if !fs::symlink_metadata(&inbox).is_ok_and(|m|m.is_dir())||inbox.canonicalize().ok().as_ref()!=Some(&inbox){
            publish_observation(&self.dir,"ui-os-dialog-status","refused\n");return;
        }
        self.file_picker=None;self.import_picker=true;self.file_name.clear();self.focus_needed=true;
        self.sync_surfaces();
        // Fixed executable and arguments; no shell or IPC-supplied command.
        // Timeout bounds the helper lifetime; this is Linux/X11 private QA.
        // Explicit GTK3 set_current_folder/set_filter, rather than the
        // Zenity CLI's version-dependent initial filename interpretation.
        // The embedded helper has no arbitrary command or auto-accept mode.
        match Command::new("/usr/bin/timeout").arg("--foreground").arg("90s").arg("/usr/bin/python3")
            .args(["-I","-c",include_str!("private-photo-dialog.py")]).arg(&inbox).current_dir(&inbox)
            .env("GDK_BACKEND","x11").env("GTK_USE_PORTAL","0").env("LC_ALL","C.UTF-8")
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn(){
            Ok(child)=>{self.os_dialog=Some(child);publish_observation(&self.dir,"ui-import-status","selecting\n");publish_observation(&self.dir,"ui-os-dialog-status","selecting\n");},
            Err(_)=>{self.import_picker=false;self.focus_needed=true;self.close_message="System file dialog unavailable.".into();publish_observation(&self.dir,"ui-os-dialog-status","unavailable\n");self.sync_surfaces();}
        }
    }
    fn poll_os_photo_dialog(&mut self)->bool{
        let Some(child)=self.os_dialog.as_mut()else{return false;};
        match child.try_wait(){
            Ok(None)=>return true,
            Err(_)=>{let _=child.kill();let _=child.wait();},
            Ok(Some(_))=>{},
        }
        let output=self.os_dialog.take().unwrap().wait_with_output();
        self.import_picker=false;self.focus_needed=true;
        self.poll_losses();self.sync_surfaces();
        let label=match output{
            Ok(out) if out.status.success()&&out.stdout.len()<=4096=>{
                let name=std::str::from_utf8(&out.stdout).ok().and_then(|v|v.strip_suffix('\n'))
                    .and_then(|v|preview_photo_dialog_name(&self.dir.join("qa-photo-inbox"),Path::new(v)).ok());
                if let Some(name)=name{
                    self.file_name=name;
                    publish_observation(&self.dir,"ui-import-status","pending\n");
                    match self.ui_import_photo(){
                        "imported"|"exists"=>"selection-processed",
                        _=>"refused",
                    }
                }else{"refused"}
            },
            Ok(out) if out.status.code()==Some(1)=>"cancelled",
            _=>"failed",
        };
        if label!="selection-processed"{self.close_message=format!("System Photo dialog: {label}. No file was imported.");publish_observation(&self.dir,"ui-import-status",&format!("{label}\n"));}
        publish_observation(&self.dir,"ui-os-dialog-status",&format!("{label}\n"));
        false
    }
    fn ui_import_photo(&mut self)->&'static str{
        if !self.dir.join("qa-preview").is_file()||self.pending.is_some()||self.active()!=Some(Workspace::Photo)
            ||self.chooser||self.navigator.is_some()||self.shelf_open||self.output_open||self.split.is_some(){publish_observation(&self.dir,"ui-import-status","refused\n");return "refused";}
        let Some(p)=self.peers.iter().find(|p|p.w==Workspace::Photo&&p.ready)else{publish_observation(&self.dir,"ui-import-status","refused\n");return "refused";};
        if self.surfaces.accepts_input(p.id.unwrap()).is_err(){publish_observation(&self.dir,"ui-import-status","refused\n");return "refused";}
        let result=import_preview_photo(&self.dir.join("qa-photo-inbox"),&p.dir,&self.file_name,128*1024*1024);
        let label=match result{
            Ok(_)=>"imported",
            Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>"exists",
            Err(_)=>"refused",
        };
        self.close_message=format!("Private Photo import: {label}. No document was opened or replaced.");
        publish_observation(&self.dir,"ui-import-status",&format!("{label}\n"));
        self.focus_needed=true;
        label
    }
    fn ui_recover_photo_copy(&mut self){
        let result=(||->std::io::Result<PathBuf>{
            if !self.dir.join("qa-preview").is_file()||self.pending.is_some()||self.active()!=Some(Workspace::Photo)
                ||self.chooser||self.navigator.is_some()||self.shelf_open||self.output_open||self.split.is_some()
                ||self.file_picker.is_some()||self.import_picker||self.os_dialog.is_some(){
                return Err(std::io::Error::other("recovery not admitted"));
            }
            let (generation,source)=self.photo_recovery.as_ref().ok_or_else(||std::io::Error::other("no acknowledged lost-attempt checkpoint"))?;
            let p=self.peers.iter().find(|p|p.w==Workspace::Photo&&p.ready&&p.attempt.generation>*generation)
                .ok_or_else(||std::io::Error::other("fresh Photo attempt required"))?;
            if self.surfaces.accepts_input(p.id.unwrap()).is_err(){return Err(std::io::Error::other("inactive recovery surface"));}
            let folder=source.parent().ok_or_else(||std::io::Error::other("missing checkpoint directory"))?;
            if folder.parent()!=Some(self.dir.as_path()){return Err(std::io::Error::other("invalid checkpoint directory"));}
            let name=source.file_name().and_then(|v|v.to_str()).ok_or_else(||std::io::Error::other("invalid checkpoint name"))?;
            import_preview_photo_as(folder,&p.dir,name,"recovered.pcraft",128*1024*1024)
        })();
        let label=match result{Ok(_)=>"copied",Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>"exists",Err(_)=>"refused"};
        self.close_message=format!("Photo recovery copy: {label}. Reopen recovered.pcraft separately after saving current changes.");
        self.focus_needed=true;
        publish_observation(&self.dir,"ui-recovery-status",&format!("{label}\n"));
    }
    fn ui_recover_film_copy(&mut self){
        let result=(||->std::io::Result<PathBuf>{
            if !self.dir.join("qa-preview").is_file()||self.pending.is_some()||self.active()!=Some(Workspace::Film)
                ||self.chooser||self.navigator.is_some()||self.shelf_open||self.output_open||self.split.is_some()
                ||self.file_picker.is_some()||self.import_picker||self.os_dialog.is_some(){
                return Err(std::io::Error::other("Film recovery not admitted"));
            }
            let (generation,source)=self.film_recovery.as_ref().ok_or_else(||std::io::Error::other("no acknowledged Film checkpoint"))?;
            let p=self.peers.iter().find(|p|p.w==Workspace::Film&&p.ready&&p.attempt.generation>*generation)
                .ok_or_else(||std::io::Error::other("fresh Film attempt required"))?;
            if self.surfaces.accepts_input(p.id.unwrap()).is_err(){return Err(std::io::Error::other("inactive recovery surface"));}
            let folder=source.parent().ok_or_else(||std::io::Error::other("missing checkpoint directory"))?;
            if folder.parent()!=Some(self.dir.as_path()){return Err(std::io::Error::other("invalid checkpoint directory"));}
            let name=source.file_name().and_then(|v|v.to_str()).ok_or_else(||std::io::Error::other("invalid checkpoint name"))?;
            copy_preview_native(Workspace::Film,folder,&p.dir,name,"recovered.fcproj",128*1024*1024)
        })();
        let label=match result{Ok(_)=>"copied",Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>"exists",Err(_)=>"refused"};
        self.close_message=format!("Film project recovery copy: {label}. Reopen recovered.fcproj separately. Linked media is not recovered.");
        self.focus_needed=true;
        publish_observation(&self.dir,"ui-film-recovery-status",&format!("{label}\n"));
    }
    fn ui_recover_other_copy(&mut self,w:Workspace){
        let result=(||->std::io::Result<PathBuf>{
            if !matches!(w,Workspace::Vector|Workspace::Effects|Workspace::Design|Workspace::Pdf)
                ||!self.dir.join("qa-preview").is_file()||self.pending.is_some()||self.active()!=Some(w)
                ||self.chooser||self.navigator.is_some()||self.shelf_open||self.output_open||self.split.is_some()
                ||self.file_picker.is_some()||self.import_picker||self.os_dialog.is_some(){
                return Err(std::io::Error::other("recovery not admitted"));
            }
            let (_,generation,source)=self.other_recovery.iter().find(|(kind,_,_)|*kind==w)
                .ok_or_else(||std::io::Error::other("missing lost checkpoint"))?;
            let p=self.peers.iter().find(|p|p.w==w&&p.ready&&p.attempt.generation>*generation)
                .ok_or_else(||std::io::Error::other("fresh attempt required"))?;
            if self.surfaces.accepts_input(p.id.unwrap()).is_err(){return Err(std::io::Error::other("inactive recovery surface"));}
            let folder=source.parent().ok_or_else(||std::io::Error::other("missing checkpoint folder"))?;
            if folder.parent()!=Some(self.dir.as_path()){return Err(std::io::Error::other("invalid checkpoint folder"));}
            let name=source.file_name().and_then(|v|v.to_str()).ok_or_else(||std::io::Error::other("invalid checkpoint name"))?;
            let destination=match w{Workspace::Vector=>"recovered.vectorcraft",Workspace::Effects=>"recovered.ecproj",Workspace::Design=>"recovered.designcraft",Workspace::Pdf=>"recovered.pdf",_=>unreachable!()};
            copy_preview_native(w,folder,&p.dir,name,destination,128*1024*1024)
        })();
        let label=match result{Ok(_)=>"copied",Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>"exists",Err(_)=>"refused"};
        self.close_message=format!("{} recovery copy: {label}. Reopen separately; current document unchanged.",w.name());
        self.focus_needed=true;
        publish_observation(&self.dir,&format!("ui-{}-recovery-status",slug(w)),&format!("{label}\n"));
    }
    fn ui_photo_draft(&mut self){self.request_draft(false);}
    fn request_draft(&mut self,automatic:bool){
        let Some(w)=self.active()else{return;};
        if !self.dir.join("qa-preview").is_file()||!matches!(w,Workspace::Photo|Workspace::Pdf|Workspace::Design|Workspace::Vector|Workspace::Film|Workspace::Effects|Workspace::Light)||self.pending.is_some()
            ||self.chooser||self.navigator.is_some()||self.shelf_open||self.output_open||self.split.is_some()
            ||self.file_picker.is_some()||self.import_picker||self.os_dialog.is_some(){return;}
        let Some(p)=self.peers.iter_mut().find(|p|p.w==w&&p.ready)else{return;};
        if self.surfaces.accepts_input(p.id.unwrap()).is_err(){return;}
        if automatic{
            if p.auto_attempts>=AUTO_DRAFT_LIMIT||!p.auto_due.is_some_and(|due|Instant::now()>=due){return;}
            p.auto_attempts+=1;
            p.auto_due=(p.auto_attempts<AUTO_DRAFT_LIMIT).then(||Instant::now()+AUTO_DRAFT_INTERVAL);
        }
        p.seq+=1;publish(&p.dir,"request",&format!("{} ui_photo_draft\n",p.seq));
        self.pending=Some(Pending{host_seq:0,peer_seq:p.seq,w,op:if automatic{"ui_auto_draft"}else{"ui_photo_draft"}.into(),deadline:Instant::now()+Duration::from_secs(75),reply:None});
        publish_observation(&self.dir,if automatic{"ui-auto-draft-status"}else{"ui-draft-status"},"pending\n");
    }
    fn toggle_auto_draft(&mut self){
        if !self.dir.join("qa-preview").is_file()||self.pending.is_some(){return;}
        let Some(w)=self.active()else{return;};
        let Some(p)=self.peers.iter_mut().find(|p|p.w==w&&p.ready)else{return;};
        if p.auto_due.is_some(){p.auto_due=None;publish_observation(&self.dir,"ui-auto-draft-status","off\n");}
        else if p.auto_attempts<AUTO_DRAFT_LIMIT{
            p.auto_due=Some(Instant::now()+AUTO_DRAFT_INTERVAL);
            publish_observation(&self.dir,"ui-auto-draft-status","armed\n");
        }
    }
    fn ui_native_file(&mut self,op:FileOperation){
        if !self.dir.join("qa-preview").is_file()||self.pending.is_some()
            ||self.chooser||self.navigator.is_some()||self.shelf_open||self.output_open||self.split.is_some(){return;}
        let Some(w)=self.active()else{return;};
        let Some(p)=self.peers.iter_mut().find(|p|p.w==w&&p.ready)else{return;};
        if self.surfaces.accepts_input(p.id.unwrap()).is_err(){return;}
        if preview_native_path(w,&p.dir,&self.file_name).is_err(){
            self.close_message="Choose a portable native filename for the active workspace inside the private preview folder.".into();
            publish_observation(&self.dir,"ui-file-status","invalid\n");return;
        }
        let command=match op{FileOperation::SaveNew=>"ui_save_native",FileOperation::ReopenSaved=>"ui_reopen_native"};
        p.seq+=1;
        publish(&p.dir,"ui-file-selection",&format!("{} {}\n",p.seq,self.file_name));
        publish(&p.dir,"request",&format!("{} {command}\n",p.seq));
        self.pending=Some(Pending{host_seq:0,peer_seq:p.seq,w,op:command.into(),deadline:Instant::now()+Duration::from_secs(75),reply:None});
        self.close_message="Checking native file operation…".into();publish_observation(&self.dir,"ui-file-status","pending\n");
    }
    fn ui_close(&mut self,document:bool){
        if !self.dir.join("qa-preview").is_file()||self.pending.is_some()||self.chooser||self.navigator.is_some()||self.shelf_open||self.output_open||self.split.is_some(){return;}
        let Some(w)=self.active()else{return;};
        if document&&!matches!(w,Workspace::Photo|Workspace::Vector|Workspace::Design|Workspace::Pdf){
            self.close_message="Empty-session close is not yet qualified for this engine.".into();return;
        }
        let Some(p)=self.peers.iter_mut().find(|p|p.w==w&&p.ready)else{return;};
        if self.surfaces.accepts_input(p.id.unwrap()).is_err(){return;}
        let op=if document{"ui_close_document"}else{"ui_close"};
        p.seq+=1;publish(&p.dir,"request",&format!("{} {op}\n",p.seq));
        self.pending=Some(Pending{host_seq:0,peer_seq:p.seq,w,op:op.into(),deadline:Instant::now()+Duration::from_secs(75),reply:None});
        self.close_message="Checking native session…".into();publish_observation(&self.dir,if document{"ui-document-close-status"}else{"ui-close-status"},"pending\n");
    }
    fn sample_resources(&mut self){
        if self.resource_sample.is_some_and(|t|t.elapsed()<Duration::from_secs(1)){return;}
        self.resource_sample=Some(Instant::now());
        let rss=|pid:u32|fs::read_to_string(format!("/proc/{pid}/status")).ok().and_then(|s|parse_rss_kib(&s));
        let mut record=format!("host {}\n",rss(std::process::id()).map_or("unknown".into(),|v|v.to_string()));
        for p in &self.peers{
            record.push_str(&format!("{} {} {} {} {}\n",slug(p.w),p.child.id(),
                p.activity.map_or("starting",|v|v.0.label()),
                rss(p.child.id()).map_or("unknown".into(),|v|v.to_string()),
                p.startup_ms.map_or("unknown".into(),|v|v.to_string())));
        }
        self.resource_text=record;publish(&self.dir,"resource-sample",&self.resource_text);
    }
    fn write_status(&self){
        let mut status=format!("active {}\n",self.active().map(slug).unwrap_or("home"));
        for p in &self.peers{
            status.push_str(&format!("peer {} {} {} {}\n",slug(p.w),p.xid.unwrap_or(0),p.slot,u8::from(p.ready)));
        }
        publish_observation(&self.dir,"status",&status);
    }
}
fn record(layout:&mut String,key:&str,r:&egui::Response,ppp:f32){
    let pos=r.rect.center();layout.push_str(&format!("{key} {} {}\n",(pos.x*ppp).round() as i32,(pos.y*ppp).round() as i32));
}
impl eframe::App for Host{
    fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
        if self.quitting{return;}
        // Do not process host commands or accept underlying UI actions while the native dialog owns input.
        if self.poll_os_photo_dialog(){ctx.request_repaint_after(Duration::from_millis(50));return;}
        if ctx.input(|i|i.viewport().close_requested()){ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);}
        self.poll_losses();
        self.poll_pending();
        self.poll_attach();
        self.restore_step();self.observe_split_focus();
        let ppp=ctx.pixels_per_point();let mut layout=String::new();let mut page=None;let mut open=None;let mut chrome_publish=None;let mut shelf_command=None;let mut close_workspace=false;let mut close_document=false;let mut exit_preview=false;let mut file_confirm=None;let mut import_confirm=false;let mut os_dialog_open=false;let mut recover_photo=false;let mut protect_draft=false;let mut toggle_auto_draft=false;let mut recover_film=false;let mut recover_other=None;let mut recover_light=false;
        egui::TopBottomPanel::top("mosaic_native_tabs").show(ctx,|ui|{
            ui.horizontal_wrapped(|ui|{
                let mark=branding::logo(ui,20.,self.active().map_or(Mark::Full,Mark::Active));
                record(&mut layout,"brand_mark",&mark,ppp);
                ui.heading("Mosaic");
                let r=ui.selectable_label(self.chrome.active()==Page::Home,"Home");record(&mut layout,"home",&r,ppp);
                if r.clicked(){page=Some(Page::Home);}
                for &w in self.chrome.open_tabs(){
                    let r=ui.selectable_label(self.active()==Some(w),w.name());record(&mut layout,&format!("tab_{}",slug(w)),&r,ppp);
                    branding::underline(ui,&r,w,self.active()==Some(w));
                    if r.clicked(){page=Some(Page::Editor(w));}
                }
                let r=ui.add_enabled(self.peers.len()<Workspace::ALL.len()&&self.pending.is_none(),egui::Button::new("+ Workspace"));record(&mut layout,"plus",&r,ppp);
                if r.clicked(){
                    self.about=None;self.chooser=!self.chooser;self.navigator=None;self.shelf_open=false;self.output_open=false;self.split=None;
                    // The host owns chooser input while it is visible. Do not
                    // let the currently selected peer retain keyboard focus.
                    self.focus_needed=true;
                }
                ui.label("Native composition • private fixture");
            });
            if self.dir.join("m1-fixture").is_file()||self.dir.join("link-fixture").is_file(){
                ui.horizontal(|ui|{
                    let r=ui.add_enabled(self.pending.is_none(),egui::Button::new("Search / Commands"));record(&mut layout,"command_palette",&r,ppp);
                    if r.clicked(){self.show_shelf(true);}
                    let r=ui.add_enabled(self.pending.is_none()&&matches!(self.project_mode,ProjectMode::Project(_)),egui::Button::new("Shelf"));record(&mut layout,"asset_shelf",&r,ppp);
                    if r.clicked(){self.show_shelf(false);}
                    let r=ui.add_enabled(self.pending.is_none()&&(matches!(self.project_mode,ProjectMode::Project(_))||self.link.is_some()),egui::Button::new("Outputs"));record(&mut layout,"output_center",&r,ppp);
                    if r.clicked(){self.about=None;self.output_open=true;self.shelf_open=false;self.navigator=None;self.chooser=false;self.focus_needed=true;self.output_message.clear();}
                });
            }
            if self.dir.join("link-fixture").is_file(){
                let available=self.can_publish_artwork()&&self.navigator.is_none()&&!self.shelf_open&&!self.output_open;
                ui.horizontal_wrapped(|ui|{
                    let r=ui.add_enabled(self.pending.is_none(),egui::Button::new("Links"));record(&mut layout,"link_navigator",&r,ppp);
                    if r.clicked(){
                        self.about=None;self.navigator=if self.navigator.is_some(){None}else{Some(Navigator::new(self.active().unwrap_or(Workspace::Photo)))};
                        self.chooser=false;self.shelf_open=false;self.output_open=false;self.focus_needed=true;
                    }
                    let r=ui.add_enabled(available,egui::Button::new(if self.link.is_none(){"Link to Film"}else{"Publish changes"}));record(&mut layout,"publish_artwork",&r,ppp);
                    if r.clicked(){chrome_publish=Some(if self.link.is_none(){1}else{2});}
                    if let Some(l)=self.link.as_mut(){
                        let idle=self.pending.is_none()&&!l.blocked&&!l.coordinator.unknown();
                        let enabled=l.coordinator.enabled();
                        let r=ui.add_enabled(idle,egui::Button::new(if enabled{"Live ON"}else{"Live OFF"}));record(&mut layout,"link_toggle",&r,ppp);
                        if r.clicked(){l.coordinator.set_enabled(!enabled).unwrap();}
                        publish_observation(&self.dir,"link-policy",&format!("{} {}\n",u8::from(l.coordinator.enabled()),u8::from(l.coordinator.paused(l.link))));
                    }
                    if let Some(v)=self.connection_view(){ui.label(v.status().label());}
                });
            }
            // Private native split controls; no extra native top-level window.
            if self.dir.join("link-fixture").is_file(){
                let idle=self.pending.is_none()&&!self.chooser&&self.navigator.is_none()&&!self.shelf_open&&!self.output_open;
                if let Some(mut s)=self.split{
                    if !self.peers.iter().any(|p|p.w==s.first&&p.ready)||!self.peers.iter().any(|p|p.w==s.second&&p.ready){self.split=None;self.focus_needed=true;}
                    else{
                        ui.horizontal_wrapped(|ui|{
                            let a=ui.add_enabled(idle,egui::Button::new(format!("Focus {}",s.first.name())).selected(self.active()==Some(s.first)));record(&mut layout,"split_first",&a,ppp);
                            if a.clicked(){page=Some(Page::Editor(s.first));}
                            let b=ui.add_enabled(idle,egui::Button::new(format!("Focus {}",s.second.name())).selected(self.active()==Some(s.second)));record(&mut layout,"split_second",&b,ppp);
                            if b.clicked(){page=Some(Page::Editor(s.second));}
                            let r=ui.add_enabled(idle,egui::Button::new("Side by side").selected(s.axis==SplitAxis::Horizontal));record(&mut layout,"split_horizontal",&r,ppp);
                            if r.clicked(){s.axis=SplitAxis::Horizontal;}
                            let r=ui.add_enabled(idle,egui::Button::new("Stacked").selected(s.axis==SplitAxis::Vertical));record(&mut layout,"split_vertical",&r,ppp);
                            if r.clicked(){s.axis=SplitAxis::Vertical;}
                            let r=ui.add_enabled(idle,egui::Button::new("Single view"));record(&mut layout,"split_close",&r,ppp);
                            if r.clicked(){self.split=None;self.focus_needed=true;}else{self.split=Some(s);}
                        });
                    }
                }else if idle{
                    if let Some(active)=self.active(){
                        let others:Vec<_>=self.peers.iter().filter(|p|p.w!=active&&p.ready).map(|p|p.w).collect();
                        if self.peers.iter().any(|p|p.w==active&&p.ready){
                            ui.horizontal_wrapped(|ui|{
                                for target in others{
                                    let route=Route{source:active,target};
                                    let reverse=Route{source:target,target:active};
                                    let r=ui.button(format!("Split with {}",target.name())).on_hover_text(if route.candidate()||reverse.candidate(){"Native link route available"}else{"View side by side; no qualified link route"});
                                    record(&mut layout,&format!("split_with_{}",slug(target)),&r,ppp);
                                    if r.clicked(){self.split=Split::new(active,target);self.focus_needed=true;}
                                }
                            });
                        }
                    }
                }
            }
            if self.dir.join("resource-fixture").is_file(){
                ui.horizontal(|ui|{
                    let r=ui.checkbox(&mut self.low_resource,"Low-resource mode");record(&mut layout,"low_resource",&r,ppp);
                    ui.label(format!("{} / 7 engines loaded",self.peers.len()));
                });
            }
            if self.dir.join("qa-preview").is_file(){
                ui.horizontal_wrapped(|ui|{
                    let w=self.active();
                    let supported=w.is_some_and(|v|matches!(v,Workspace::Photo|Workspace::Vector|Workspace::Design|Workspace::Pdf));
                    let ready=self.peers.iter().any(|p|Some(p.w)==w&&p.ready);
                    let idle=self.pending.is_none()&&!self.chooser&&self.navigator.is_none()&&!self.shelf_open&&!self.output_open&&self.split.is_none();
                    let close_label=match w{Some(Workspace::Film|Workspace::Effects)=>"Close saved project and workspace",Some(Workspace::Light)=>"Flush catalog and close workspace",_=>"Close empty workspace"};
                    let r=ui.add_enabled(w.is_some()&&ready&&idle&&self.file_picker.is_none()&&!self.import_picker,egui::Button::new(close_label));record(&mut layout,"ui_close_workspace",&r,ppp);
                    if r.clicked(){close_workspace=true;}
                    let r=ui.add_enabled(supported&&ready&&idle&&self.file_picker.is_none()&&!self.import_picker,egui::Button::new("Close saved native document"));record(&mut layout,"ui_close_document",&r,ppp);
                    if r.clicked(){close_document=true;}
                    let r=ui.add_enabled(self.peers.is_empty()&&self.pending.is_none(),egui::Button::new("Exit preview"));record(&mut layout,"ui_exit_preview",&r,ppp);
                    if r.clicked(){exit_preview=true;}
                    if !self.close_message.is_empty(){ui.label(&self.close_message);}
                });
                if let Some(w)=self.active().filter(|w|self.peers.iter().any(|p|p.w==*w&&p.ready)
                    &&self.pending.is_none()&&!self.chooser&&self.navigator.is_none()&&!self.shelf_open&&!self.output_open&&self.split.is_none()){
                    ui.horizontal_wrapped(|ui|{
                        let save_label=match w{Workspace::Design=>"Save self-contained Design copy…".into(),Workspace::Light=>"Flush current catalog…".into(),_=>format!("Save new {} file…",w.name())};
                        let r=ui.button(save_label);record(&mut layout,"ui_file_save",&r,ppp);
                        if r.clicked(){self.import_picker=false;self.file_picker=Some(FileOperation::SaveNew);self.file_name=match w{Workspace::Photo=>"live-save.pcraft",Workspace::Film=>"live-save.fcproj",Workspace::Vector=>"live-save.vectorcraft",Workspace::Effects=>"live-save.ecproj",Workspace::Design=>"live-copy.designcraft",Workspace::Pdf=>"live-save.pdf",Workspace::Light=>"catalog"}.into();self.focus_needed=true;}
                        let open_label=if w==Workspace::Light{"Reopen current catalog…".into()}else{format!("Reopen {} file…",w.name())};
                        let r=ui.button(open_label);record(&mut layout,"ui_file_open",&r,ppp);
                        if r.clicked(){self.import_picker=false;self.file_picker=Some(FileOperation::ReopenSaved);self.file_name=if w==Workspace::Light{"catalog".into()}else{String::new()};self.focus_needed=true;}
                        if matches!(w,Workspace::Photo|Workspace::Pdf|Workspace::Design|Workspace::Vector|Workspace::Film|Workspace::Effects|Workspace::Light){
                            let r=ui.add_enabled(self.file_picker.is_none()&&!self.import_picker,egui::Button::new(if w==Workspace::Light{"Protect catalog journal"}else{"Protect unsaved draft"}));
                            record(&mut layout,"ui_photo_draft",&r,ppp);
                            if r.clicked(){protect_draft=true;}
                            if let Some(p)=self.peers.iter().find(|p|p.w==w&&p.ready){
                                let label=if p.auto_attempts>=AUTO_DRAFT_LIMIT{"Auto protection: limit reached"}else if p.auto_due.is_some(){"Auto protection: on"}else{"Auto protection: off"};
                                let r=ui.add_enabled(p.auto_attempts<AUTO_DRAFT_LIMIT&&self.file_picker.is_none()&&!self.import_picker,egui::Button::new(label));
                                record(&mut layout,"ui_auto_draft",&r,ppp);
                                if r.clicked(){toggle_auto_draft=true;}
                            }
                        }
                        if w==Workspace::Photo{
                            if let Some((generation,source))=&self.photo_recovery{
                                if self.peers.iter().any(|p|p.w==w&&p.attempt.generation>*generation){
                                    let r=ui.add_enabled(self.file_picker.is_none()&&!self.import_picker,
                                        egui::Button::new(if source.parent().and_then(Path::file_name).and_then(|v|v.to_str()).is_some_and(|v|v.starts_with("qa-photo-draft-")){
                                            if *generation==0{"Copy protected draft from previous session".into()}else{format!("Copy protected draft (attempt {generation})")}
                                        }else if *generation==0{"Copy saved recovery from previous session".into()}else{format!("Copy saved recovery (attempt {generation})")}));
                                    record(&mut layout,"ui_recover_photo",&r,ppp);
                                    if r.clicked(){recover_photo=true;}
                                }
                            }
                        }
                        if w==Workspace::Film{
                            if let Some((generation,source))=&self.film_recovery{
                                if self.peers.iter().any(|p|p.w==w&&p.attempt.generation>*generation){
                                    let r=ui.add_enabled(self.file_picker.is_none()&&!self.import_picker,
                                        egui::Button::new(if source.parent().and_then(Path::file_name).and_then(|v|v.to_str()).is_some_and(|v|v.starts_with("qa-film-draft-")){format!("Copy protected Film draft (attempt {generation})")}else{format!("Copy saved Film recovery (attempt {generation})")}));
                                    record(&mut layout,"ui_recover_film",&r,ppp);
                                    if r.clicked(){recover_film=true;}
                                }
                            }
                        }
                        if matches!(w,Workspace::Vector|Workspace::Effects|Workspace::Design|Workspace::Pdf){
                            if let Some((_,generation,source))=self.other_recovery.iter().find(|(kind,_,_)|*kind==w){
                                if self.peers.iter().any(|p|p.w==w&&p.attempt.generation>*generation){
                                    let is_draft=source.parent().and_then(Path::file_name).and_then(|v|v.to_str()).is_some_and(|v|v.starts_with(&format!("qa-{}-draft-",slug(w))));
                                    let r=ui.add_enabled(self.file_picker.is_none()&&!self.import_picker,
                                        egui::Button::new(if is_draft{format!("Copy protected {} draft",w.name())}else{format!("Copy saved {} recovery",w.name())}));
                                    record(&mut layout,"ui_recover_other",&r,ppp);
                                    if r.clicked(){recover_other=Some(w);}
                                }
                            }
                        }
                        if w==Workspace::Photo&&self.dir.join("qa-photo-inbox").is_dir(){
                            let r=ui.button("Import private Photo copy…");record(&mut layout,"ui_import_photo",&r,ppp);
                            if r.clicked(){self.file_picker=None;self.import_picker=true;self.file_name.clear();self.focus_needed=true;}
                            let r=ui.button("System file dialog…");record(&mut layout,"ui_os_photo_dialog",&r,ppp);
                            if r.clicked(){os_dialog_open=true;}
                        }
                    });
                    if self.import_picker{
                        ui.label("Synthetic inbox only — copy without opening or replacing the current document");
                        let inbox=self.dir.join("qa-photo-inbox");
                        let mut names:Vec<String>=fs::read_dir(&inbox).into_iter().flatten().take(64)
                            .filter_map(Result::ok).filter(|e|e.file_type().is_ok_and(|ft|ft.is_file()))
                            .filter_map(|e|e.file_name().into_string().ok())
                            .filter(|name|preview_native_path(Workspace::Photo,&inbox,name).is_ok()).collect();
                        names.sort();
                        ui.horizontal_wrapped(|ui|{for name in names{
                            let r=ui.selectable_label(self.file_name==name,&name);record(&mut layout,&format!("ui_import_choice_{name}"),&r,ppp);
                            if r.clicked(){self.file_name=name;}
                        }});
                        ui.horizontal(|ui|{
                            let r=ui.add_enabled(!self.file_name.is_empty(),egui::Button::new("Confirm import copy"));record(&mut layout,"ui_import_confirm",&r,ppp);
                            if r.clicked(){self.import_picker=false;import_confirm=true;self.focus_needed=true;}
                            let r=ui.button("Cancel");record(&mut layout,"ui_import_cancel",&r,ppp);
                            if r.clicked(){self.import_picker=false;self.file_name.clear();self.focus_needed=true;publish_observation(&self.dir,"ui-import-status","cancelled\n");}
                        });
                    }
                    if let Some(op)=self.file_picker{
                        ui.label("Private synthetic QA folder — no external user files");
                        if w==Workspace::Light{ui.label("Current private catalog only. Native journal and lock retained.");}
                        else if op==FileOperation::SaveNew{
                            ui.horizontal(|ui|{
                                ui.label("New filename");
                                let r=ui.add(egui::TextEdit::singleline(&mut self.file_name).id_salt("private-native-filename").char_limit(80));
                                record(&mut layout,"ui_file_name",&r,ppp);
                            });
                        }else if let Some(p)=self.peers.iter().find(|p|p.w==w){
                            let mut names:Vec<String>=fs::read_dir(&p.dir).into_iter().flatten().take(64)
                                .filter_map(Result::ok).filter(|entry|entry.file_type().is_ok_and(|ft|ft.is_file()))
                                .filter_map(|entry|entry.file_name().into_string().ok())
                                .filter(|name|preview_native_path(w,&p.dir,name).is_ok()).collect();
                            names.sort();
                            ui.horizontal_wrapped(|ui|{for name in names{
                                let r=ui.selectable_label(self.file_name==name,&name);record(&mut layout,&format!("ui_file_choice_{name}"),&r,ppp);
                                if r.clicked(){self.file_name=name;}
                            }});
                        }
                        ui.horizontal(|ui|{
                            let r=ui.add_enabled(!self.file_name.is_empty(),egui::Button::new("Confirm filename"));record(&mut layout,"ui_file_confirm",&r,ppp);
                            if r.clicked(){file_confirm=self.file_picker.take();self.focus_needed=true;}
                            let r=ui.button("Cancel");record(&mut layout,"ui_file_cancel",&r,ppp);
                            if r.clicked(){self.file_picker=None;self.file_name.clear();self.focus_needed=true;publish_observation(&self.dir,"ui-file-status","cancelled\n");}
                        });
                    }
                }else{self.file_picker=None;self.import_picker=false;}
            }
            // Original document tabs stay in the original editor. A compact
            // count is derived from its live session, not from fixture commands.
            if let Some(p)=self.peers.iter().find(|p|Some(p.w)==self.active()&&p.ready){
                if let Some(record)=bounded(&p.dir,"native-tabs",4096){
                    if self.tabs_cache.as_ref().is_none_or(|(w,old,_)|*w!=p.w||old!=&record){
                        let count=parse_native_tabs(&record).ok().flatten().map(|tabs|tabs.ids.len());
                        self.tabs_cache=Some((p.w,record,count));
                    }
                    if let Some((_,_,Some(count)))=&self.tabs_cache{ui.label(format!("{count} native document(s)"));}
                }
            }
        });
        // Keep the transient chooser in a distinct panel with its own
        // persistent widget IDs. Do not append its buttons to the changing
        // toolbar allocation on the frame that opens the chooser.
        let mut chooser_input=String::new();
        if self.chooser{
            egui::TopBottomPanel::top("mosaic_workspace_chooser").resizable(false).show(ctx,|ui|{
                ui.horizontal_wrapped(|ui|{
                    for w in Workspace::ALL{
                        let r=ui.push_id(("workspace-chooser",slug(w)),|ui|ui.button(w.name())).inner;
                        record(&mut layout,&format!("open_{}",slug(w)),&r,ppp);
                        // Observation only: the real egui response remains the
                        // sole authority for opening an editor.
                        chooser_input.push_str(&format!("{} {} {} {}\n",slug(w),u8::from(r.hovered()),u8::from(r.is_pointer_button_down_on()),u8::from(r.clicked())));
                        if r.clicked(){open=Some(w);}
                    }
                });
            });
        }
        if self.pending.is_none(){
            if let Some(page)=page{self.set_page(page);}
            if let Some(w)=open.take(){
                println!("MOSAIC_CHROME_CHOOSER_ADMITTED {}",slug(w));
                self.open(w);self.chooser=false;
            }
        }
        if let Some(op)=file_confirm{self.sync_surfaces();self.ui_native_file(op);}
        if import_confirm{self.sync_surfaces();self.ui_import_photo();}
        if protect_draft{self.sync_surfaces();self.ui_photo_draft();}
        if toggle_auto_draft{self.toggle_auto_draft();}
        if recover_photo{self.sync_surfaces();self.ui_recover_photo_copy();}
        if recover_film{self.sync_surfaces();self.ui_recover_film_copy();}
        if let Some(w)=recover_other{self.sync_surfaces();self.ui_recover_other_copy(w);}
        if close_workspace{self.ui_close(false);}
        if close_document{self.ui_close(true);}
        if exit_preview&&self.peers.is_empty()&&self.pending.is_none(){
            publish_observation(&self.dir,"ui-exit-admitted","accepted\n");
            self.quitting=true;ctx.send_viewport_cmd(egui::ViewportCommand::Close);return;
        }
        // Ctrl+K belongs to Mosaic only when its chrome already owns input.
        // No global X11 grab or interception of original editor shortcuts.
        if self.pending.is_none()&&(self.dir.join("m1-fixture").is_file()||self.dir.join("link-fixture").is_file())&&
            (self.active().is_none()||self.chooser||self.navigator.is_some()||self.shelf_open)&&
            ctx.input_mut(|i|i.consume_key(egui::Modifiers::CTRL,egui::Key::K)){
            // Match the modifiers attached to the actual key-press event, not
            // the final modifier state after a rapid Ctrl+K press/release.
            self.show_shelf(true);
            println!("MOSAIC_M6_CHROME_SHORTCUT_ADMITTED");
        }
        if self.about.is_some()&&ctx.input(|i|i.key_pressed(egui::Key::Escape)){self.about=None;self.focus_needed=true;}
        if self.output_open&&ctx.input(|i|i.key_pressed(egui::Key::Escape)){self.output_open=false;self.focus_needed=true;}
        if self.shelf_open&&ctx.input(|i|i.key_pressed(egui::Key::Escape)){self.shelf_open=false;self.focus_needed=true;}
        if self.navigator.is_some()&&ctx.input(|i|i.key_pressed(egui::Key::Escape)){
            self.navigator=None;self.focus_needed=true;
        }
        egui::CentralPanel::default().show(ctx,|ui|{
            self.region=Region::from_rect(ui.max_rect(),ppp);
            if self.output_open{
                ui.horizontal(|ui|{
                    ui.heading("Output Center");
                    let r=ui.button("Back");record(&mut layout,"output_back",&r,ppp);
                    if r.clicked(){self.output_open=false;self.focus_needed=true;}
                });
                let readiness=self.output_readiness();
                ui.label(format!("Saved output readiness: {readiness:?}"));
                ui.label("Only committed native files. No unsaved editor state is exported.");
                if let ProjectMode::Project(p)=&self.project_mode{
                    for w in Workspace::ALL{ui.label(format!("{} • {} saved document(s)",w.name(),p.documents(w).len()));}
                    for id in p.assets(Some(AssetKind::Raster)){
                        let r=ui.add_enabled(readiness==Readiness::Ready,egui::Button::new("Publish saved native PNG"));record(&mut layout,&format!("output_png_{}",id.value()),&r,ppp);
                        if r.clicked(){
                            let path=self.dir.join(format!("output-{}.png",self.output_count+1));
                            match publish_package_png(p,id,&path){
                                Ok(())=>{self.output_count+=1;self.output_message="PNG published".into();},
                                Err(e)=>self.output_message=format!("Output refused: {e}"),
                            }
                        }
                    }
                    let r=ui.add_enabled(readiness==Readiness::Ready,egui::Button::new("Create checkpoint"));record(&mut layout,"checkpoint_create",&r,ppp);
                    if r.clicked(){match self.history.capture(p,&self.dir){
                        Ok(n)=>self.output_message=format!("Checkpoint {n} saved"),
                        Err(e)=>self.output_message=format!("Checkpoint refused: {e}"),
                    }}
                    let r=ui.add_enabled(readiness==Readiness::Ready,egui::Button::new("Copy portable project"));record(&mut layout,"output_portable",&r,ppp);
                    if r.clicked(){
                        match p.copy_portable(&self.dir.join("output-portable-project")){
                            Ok(_)=>self.output_message="Portable project saved".into(),
                            Err(e)=>self.output_message=format!("Copy refused: {e}"),
                        }
                    }
                    ui.separator();ui.label("Checkpoint history • restore to a new copy");
                    for rev in self.history.entries().iter().filter(|v|v.project==p.project().id()){
                        ui.horizontal(|ui|{
                            ui.label(format!("Checkpoint {} • graph epoch {}",rev.number,rev.epoch));
                            let r=ui.add_enabled(self.peers.is_empty()&&self.pending.is_none(),egui::Button::new("Restore copy"));record(&mut layout,&format!("checkpoint_restore_{}",rev.number),&r,ppp);
                            if r.clicked(){
                                let dest=self.dir.join(format!("restored-checkpoint-{}",self.restore_count+1));
                                match self.history.restore_copy(p.project().id(),rev.number,&dest){
                                    Ok(_)=>{self.restore_count+=1;self.output_message="Checkpoint restored to a new package".into();},
                                    Err(e)=>self.output_message=format!("Restore refused: {e}"),
                                }
                            }
                        });
                    }
                }else{
                    let (_,path)=self.linked_frame();
                    let r=ui.add_enabled(path.is_some(),egui::Button::new("Publish committed Film preview PNG"));record(&mut layout,"output_film_frame",&r,ppp);
                    if r.clicked(){
                        if let Some(path)=path{
                            let dest=self.dir.join(format!("output-{}.png",self.output_count+1));
                            match publish_saved_png(&path,&dest,Workspace::Film){
                                Ok(())=>{self.output_count+=1;self.output_message="Committed Film frame published".into();},
                                Err(e)=>self.output_message=format!("Output refused: {e}"),
                            }
                        }
                    }
                    ui.label("Linked saved frame only. Full video export is not enabled.");
                }
                ui.label(&self.output_message);
            }else if self.shelf_open{
                ui.horizontal(|ui|{
                    ui.heading(if self.palette{"Command Palette"}else{"Project Shelf"});
                    let r=ui.button("Back");record(&mut layout,"shelf_back",&r,ppp);
                    if r.clicked(){self.shelf_open=false;self.focus_needed=true;}
                });
                let r=ui.add(egui::TextEdit::singleline(&mut self.shelf_query).hint_text("Search documents, assets, commands").char_limit(120).desired_width(420.));
                record(&mut layout,"shelf_search",&r,ppp);
                if self.shelf_focus{r.request_focus();self.shelf_focus=false;}
                let available_commands=shelf_commands(&self.shelf_query,self.shelf_context());
                if self.palette{
                    ui.label("Available commands");
                    for command in &available_commands{
                        let key=match command{ShelfCommand::Home=>"home",ShelfCommand::Links=>"links",ShelfCommand::Shelf=>"shelf",ShelfCommand::LinkArtwork=>"link_artwork"};
                        let r=ui.button(command.label());record(&mut layout,&format!("command_{key}"),&r,ppp);
                        if r.clicked(){shelf_command=Some(*command);}
                    }
                    if ctx.input(|i|i.key_pressed(egui::Key::Enter))&&available_commands.len()==1&&
                        !self.shelf_query.trim().is_empty(){shelf_command=available_commands.first().copied();}
                    ui.separator();
                }
                if let ProjectMode::Project(p)=&self.project_mode{
                    self.shelf.bind(p.project());
                    ui.horizontal(|ui|{
                        for (filter,label,key) in [(ShelfFilter::All,"All","all"),(ShelfFilter::Documents,"Documents","documents"),(ShelfFilter::Assets,"Assets","assets"),(ShelfFilter::Pinned,"Pinned","pinned"),(ShelfFilter::Recent,"Recent","recent")]{
                            let r=ui.selectable_label(self.shelf_filter==filter,label);record(&mut layout,&format!("shelf_{key}"),&r,ppp);
                            if r.clicked(){self.shelf_filter=filter;}
                        }
                    });
                    let rows=self.shelf.items(p.project(),&self.shelf_query,self.shelf_filter);
                    ui.label(format!("{} item(s) • Recent means inspected this session",rows.len()));
                    egui::ScrollArea::vertical().max_height(340.).show(ui,|ui|{
                        for item in &rows{
                            ui.horizontal(|ui|{
                                let available=p.availability(item.id);
                                let r=ui.selectable_label(self.shelf_selected==Some(item.id),format!("{}  •  {}  •  {:?}",item.title,item.category(),available));
                                record(&mut layout,&format!("shelf_item_{}",item.id.value()),&r,ppp);
                                if r.clicked(){self.shelf_selected=Some(item.id);self.shelf.visit(p.project(),item.id).unwrap();}
                                let r=ui.button(if item.pinned{"Unpin"}else{"Pin"});
                                record(&mut layout,&format!("shelf_pin_{}",item.id.value()),&r,ppp);
                                if r.clicked(){let _=self.shelf.pin(p.project(),item.id);}
                            });
                        }
                    });
                    if let Some(id)=self.shelf_selected{
                        if let Some(n)=p.project().node(id){
                            ui.separator();ui.label(format!("Selected: {} • revision {}",n.title(),n.revision()));
                            ui.label("Saved project metadata only. Native reopening and direct asset insertion are not enabled.");
                        }
                    }
                }else{ui.label("No saved project open. Available commands only.");}
            }else if let Some(mut nav)=self.navigator.take(){
                let view=self.connection_view();
                let mut close=false;
                ui.horizontal(|ui|{
                    ui.heading("Live Link Navigator");
                    let r=ui.button("Back to editor");record(&mut layout,"navigator_back",&r,ppp);
                    close=r.clicked();
                });
                ui.label("Choose a source and destination. Unsupported routes cannot create a connection.");
                ui.label("Arrow keys: select route. Escape: return. Right-click connection: options.");
                for (key,direction) in [(egui::Key::ArrowLeft,Direction::Left),(egui::Key::ArrowRight,Direction::Right),(egui::Key::ArrowUp,Direction::Up),(egui::Key::ArrowDown,Direction::Down)]{
                    if ctx.input(|i|i.key_pressed(key)){nav.step(direction);}
                }
                egui::Grid::new("live_route_matrix").spacing([6.0,5.0]).show(ui,|ui|{
                    ui.label("From / To");
                    for w in Workspace::ALL{ui.label(w.name());}ui.end_row();
                    for source in Workspace::ALL{
                        ui.label(source.name());
                        for target in Workspace::ALL{
                            let route=Route{source,target};let status=route_status(route,view);
                            let r=ui.add_sized([66.,30.],egui::Button::new(status.symbol()).selected(nav.selected==route));
                            record(&mut layout,&format!("route_{}_{}",slug(source),slug(target)),&r,ppp);
                            let clicked=r.clicked();let secondary=r.secondary_clicked();
                            r.on_hover_text(format!("{} to {}: {}",source.name(),target.name(),status.label()));
                            if clicked||secondary{nav.select(route);nav.context_open=secondary&&route.candidate()&&view.is_some_and(|v|v.exists);}
                        }
                        ui.end_row();
                    }
                });
                ui.separator();
                let status=route_status(nav.selected,view);
                ui.heading(format!("{} → {}",nav.selected.source.name(),nav.selected.target.name()));
                ui.label(status.label());
                if nav.selected.candidate(){
                    if self.link.is_none(){
                        let r=ui.add_enabled(self.can_publish_artwork(),egui::Button::new("Link artwork to Film"));record(&mut layout,"navigator_connect",&r,ppp);
                        if r.clicked(){chrome_publish=Some(1);close=true;}
                        ui.label("Use the saved Film destination and current Photo artwork.");
                    }else if let Some(v)=view{
                        let r=ui.add_enabled(v.exists,egui::Button::new("Artwork → Film • Connection options"));
                        record(&mut layout,"connection_row",&r,ppp);
                        if r.clicked()||r.secondary_clicked(){nav.context_open=!nav.context_open;}
                        if nav.context_open{
                            if let Some(l)=self.link.as_mut(){
                                let r=ui.add_enabled(v.can_pause(),egui::Button::new(if v.paused{"Resume link"}else{"Pause link"}));record(&mut layout,"link_pause",&r,ppp);
                                if r.clicked(){l.coordinator.set_paused(l.link,!v.paused).unwrap();nav.context_open=false;}
                                let r=ui.add_enabled(v.can_freeze(),egui::Button::new("Keep snapshot"));record(&mut layout,"link_snapshot",&r,ppp);
                                if r.clicked(){l.coordinator.freeze(l.link).unwrap();publish(&self.dir,"link-state","snapshot\n");nav.context_open=false;}
                                let r=ui.add_enabled(v.can_independent(),egui::Button::new("Make independent"));record(&mut layout,"link_independent",&r,ppp);
                                if r.clicked(){l.coordinator.independent(l.link).unwrap();publish(&self.dir,"link-state","independent\n");nav.context_open=false;}
                            }
                        }
                    }
                }else{ui.label("Select an available route to create a connection.");}
                if close{self.focus_needed=true;}else{self.navigator=Some(nav);}
            }else if let Some(mut split)=self.split{
                if let Some(partition)=split.partition(self.region.w,self.region.h){
                    let divider=self.region_part(partition.divider);
                    let rect=egui::Rect::from_min_size(egui::pos2(f32::from(divider.x)/ppp,f32::from(divider.y)/ppp),egui::vec2(f32::from(divider.w)/ppp,f32::from(divider.h)/ppp));
                    let response=ui.interact(rect,egui::Id::new("mosaic-native-split-divider"),egui::Sense::drag());
                    record(&mut layout,"split_divider",&response,ppp);
                    ui.painter().rect_filled(rect,2.0,ui.visuals().widgets.inactive.bg_fill);
                    let response=response.on_hover_cursor(match split.axis{SplitAxis::Horizontal=>egui::CursorIcon::ResizeHorizontal,SplitAxis::Vertical=>egui::CursorIcon::ResizeVertical});
                    if self.pending.is_none()&&response.dragged(){
                        if let Some(pos)=response.interact_pointer_pos(){
                            let (offset,length)=match split.axis{
                                SplitAxis::Horizontal=>(pos.x*ppp-f32::from(self.region.x)-6.,f32::from(self.region.w)-12.),
                                SplitAxis::Vertical=>(pos.y*ppp-f32::from(self.region.y)-6.,f32::from(self.region.h)-12.),
                            };
                            split.set_share((offset/length*100.).round().clamp(25.,75.) as u8);
                            self.split=Some(split);
                        }
                    }
                }else{self.split=None;self.focus_needed=true;}
            }else if self.active().is_none(){
                if let Some(view)=self.about{
                    ui.horizontal(|ui|{
                        ui.heading("About Mosaic");
                        let r=ui.button("Back to Home");record(&mut layout,"about_back",&r,ppp);
                        if r.clicked(){self.about=None;self.focus_needed=true;}
                    });
                    ui.horizontal_wrapped(|ui|{
                        for (index,label,key) in [(0,"Overview","about_overview"),(1,"Apache 2.0","about_license"),(2,"NOTICE","about_notice")]{
                            let r=ui.selectable_label(view==index,label);record(&mut layout,key,&r,ppp);
                            if r.clicked(){self.about=Some(index);}
                        }
                    });
                    egui::ScrollArea::vertical().id_salt(("mosaic-legal",view)).show(ui,|ui|{
                        match view{
                            1=>{ui.heading("Apache License, Version 2.0");ui.label(branding::LICENSE);},
                            2=>{ui.heading("Mosaic NOTICE");ui.label(branding::NOTICE);},
                            _=>{
                                branding::logo(ui,76.,Mark::Full);
                                ui.heading(format!("Mosaic {}",env!("CARGO_PKG_VERSION")));
                                ui.label(branding::TAGLINE);ui.label("by Ryzova");ui.label(branding::ATTRIBUTION);
                                ui.label("Independent experimental workspace; no ArtCraft endorsement or affiliation is claimed.");
                                ui.label("Mosaic-owned contributions: Apache-2.0. Original engines: MIT OR Apache-2.0 (subject to separate assets and trademark terms).");
                                for w in Workspace::ALL{
                                    ui.horizontal(|ui|{ui.colored_label(branding::accent(w),"●");ui.label(branding::craft_name(w));ui.label("Original source, license and NOTICE retained");});
                                }
                                ui.label("Full upstream license and attribution files: apps/<engine>/LICENSE-MIT, LICENSE-APACHE, NOTICE and additional asset notices in the source repository.");
                                ui.label("Public distribution blocked: third-party rights, complete notices and platform readiness remain under review.");
                            }
                        }
                    });
                }else{
                ui.horizontal(|ui|{
                    let n=self.reveal_started.map_or(7,|t|branding::revealed(t.elapsed().as_millis(),self.reduce_motion));
                    let mark=branding::logo(ui,76.,Mark::Reveal(n));
                    record(&mut layout,"welcome_mark",&mark,ppp);
                    if n<7{ctx.request_repaint_after(Duration::from_millis(40));}
                    ui.vertical(|ui|{
                        ui.heading("M O S A I C");
                        ui.label(branding::TAGLINE);
                        ui.label("by Ryzova");
                        ui.label(branding::ATTRIBUTION);
                    });
                });
                ui.horizontal_wrapped(|ui|{
                    let r=ui.button("About Mosaic");record(&mut layout,"about_open",&r,ppp);
                    if r.clicked(){self.about=Some(0);self.chooser=false;self.focus_needed=true;}
                    let r=ui.checkbox(&mut self.reduce_motion,"Reduce motion");record(&mut layout,"reduce_motion",&r,ppp);
                    if r.changed(){self.reveal_started=None;}
                    let r=ui.add_enabled(!self.reduce_motion,egui::Button::new("Play welcome animation"));record(&mut layout,"welcome_replay",&r,ppp);
                    if r.clicked(){self.reveal_started=Some(Instant::now());}
                });
                ui.separator();
                ui.label("Open source. Connected creativity. • Private native experiment");
                if self.dir.join("resource-fixture").is_file(){
                    ui.label("Resource monitor • RSS KiB per process, not unique RAM or GPU memory");
                    ui.monospace(&self.resource_text);
                }
                match &self.project_mode{
                    ProjectMode::Standalone=>{
                        ui.label("Standalone mode — open an original workspace without a project.");
                    }
                    ProjectMode::Project(p)=>{
                        ui.heading(p.project().title());
                        for w in Workspace::ALL{
                            let count=p.documents(w).len();
                            ui.label(format!("{}: {count} saved document(s)",w.name()));
                        }
                        ui.label(format!("Shared assets: {}",p.assets(None).len()));
                        ui.label("Private saved project snapshot — production document opening is not enabled.");
                        let r=ui.button("Return to standalone");record(&mut layout,"project_standalone",&r,ppp);
                        if r.clicked(){self.project_mode=ProjectMode::Standalone;self.shelf.clear();self.shelf_selected=None;}
                    }
                }
                if self.dir.join("m1-fixture").is_file()&&self.peers.is_empty()&&
                    Workspace::ALL.iter().all(|w|self.dir.join(slug(*w)).join("exit").is_file())&&
                    matches!(self.project_mode,ProjectMode::Standalone){
                    let r=ui.button("Open saved fixture project");record(&mut layout,"project_open",&r,ppp);
                    if r.clicked(){
                        let result=if self.dir.join("portable-project/project.mosaic").is_file(){
                            Package::open(&self.dir.join("portable-project"))
                        }else{fixture_project(&self.dir)};
                        match result{
                            Ok(p)=>{self.project_mode=ProjectMode::Project(p);self.project_message="Saved native project opened".into();}
                            Err(e)=>self.project_message=format!("Project unavailable: {e}"),
                        }
                    }
                }
                if self.peers.is_empty()&&self.other_recovery.iter().any(|(w,g,_)|*w==Workspace::Light&&*g==0){
                    let r=ui.button("Start new catalog from previous session journal");record(&mut layout,"ui_recover_light",&r,ppp);
                    if r.clicked(){recover_light=true;}
                }
                if !self.project_message.is_empty(){ui.label(&self.project_message);}
                }
            }
            else if let Some((w,message))=self.faults.iter().find(|(w,_)|Some(*w)==self.active()){
                ui.heading("Workspace unavailable");ui.label(message);
                let r=ui.button("Retry with fresh fixture");record(&mut layout,"retry",&r,ppp);
                if r.clicked(){open=Some(*w);}
                if *w==Workspace::Light&&self.other_recovery.iter().any(|(kind,_,_)|*kind==*w){
                    let journal=self.other_recovery.iter().find(|(kind,_,_)|*kind==*w).and_then(|(_,_,p)|p.parent()).and_then(Path::file_name).and_then(|v|v.to_str()).is_some_and(|v|v.starts_with("qa-lightcraft-draft-"));
                    let r=ui.button(if journal{"Start new catalog from protected journal"}else{"Start new catalog from saved snapshot"});record(&mut layout,"ui_recover_light",&r,ppp);
                    if r.clicked(){recover_light=true;}
                }
            }else if !self.peers.iter().any(|p|Some(p.w)==self.active()&&p.ready){ui.spinner();ui.label("Starting original editor…");}
        });
        if self.pending.is_none(){
            // The retry button lives in the content panel rather than the tab strip.
            if recover_light&&((self.active()==Some(Workspace::Light)&&self.faults.iter().any(|(w,_)|*w==Workspace::Light))
                ||(self.active().is_none()&&self.peers.is_empty()&&self.other_recovery.iter().any(|(w,g,_)|*w==Workspace::Light&&*g==0))){
                self.recover_light_start=true;
                self.open(Workspace::Light);
                self.recover_light_start=false;
            }else if let Some(w)=open{if self.faults.iter().any(|(kind,_)|*kind==w){self.open(w);}}
        }
        if let Some(command)=shelf_command{
            if command.available(self.shelf_context()){
                match command{
                    ShelfCommand::Home=>self.set_page(Page::Home),
                    ShelfCommand::Shelf=>self.show_shelf(false),
                    ShelfCommand::Links=>{self.shelf_open=false;self.navigator=Some(Navigator::new(self.active().unwrap_or(Workspace::Photo)));self.focus_needed=true;},
                    ShelfCommand::LinkArtwork=>{self.shelf_open=false;self.focus_needed=true;chrome_publish=Some(1);},
                }
            }
        }
        // During acknowledged fixture close, the child may have destroyed its XID.
        // Do not issue any native requests until the close acknowledgement is consumed.
        if !self.pending.as_ref().is_some_and(|p|matches!(p.op.as_str(),"finish"|"crash"|"m1_finish"|"ui_close")){self.sync_surfaces();}
        publish_observation(&self.dir,"layout",&layout);self.write_status();
        if self.dir.join("resource-fixture").is_file(){
            let n=self.reveal_started.map_or(7,|t|branding::revealed(t.elapsed().as_millis(),self.reduce_motion));
            publish_observation(&self.dir,"brand-status",&format!("{} {} {}\n",self.about.map_or("home",|v|match v{1=>"license",2=>"notice",_=>"about"}),u8::from(self.reduce_motion),n));
        }
        if self.dir.join("link-fixture").is_file(){
            let status=self.split.map_or_else(||"single\n".to_owned(),|s|format!("{} {} {} {} {}\n",s.axis.label(),slug(s.first),slug(s.second),s.share(),self.active().map(slug).unwrap_or("home")));
            publish_observation(&self.dir,"split-status",&status);
        }
        // Private test observation only. No synthesized events or command
        // acceptance: report the actual egui pointer state after this frame.
        // This allows the X11 driver to synchronize with the UI rather than
        // guessing that a fixed sleep gave the application a chance to paint.
        self.input_frame=self.input_frame.checked_add(1).unwrap();
        let input_record=ctx.input(|i|{
            let (x,y)=i.pointer.latest_pos().map_or((-1,-1),|p|((p.x*ppp).round() as i32,(p.y*ppp).round() as i32));
            format!("{} {x} {y} {} {}\n",self.input_frame,
                u8::from(i.pointer.button_down(egui::PointerButton::Primary)),
                u8::from(i.pointer.button_down(egui::PointerButton::Secondary)))
        });
        // Publish response observations before the same frame's pointer
        // record, so the driver can correlate rather than guess hit testing.
        publish_observation(&self.dir,"chooser-input",&format!("{}\n{chooser_input}",self.input_frame));
        publish(&self.dir,"chrome-input-frame",&input_record);
        if self.dir.join("link-fixture").is_file(){
            let nav_status=match self.navigator{
                Some(n)=>format!("open {} {} {} {}\n",slug(n.selected.source),slug(n.selected.target),u8::from(n.context_open),route_status(n.selected,self.connection_view()).label()),
                None=>"closed\n".into(),
            };
            publish_observation(&self.dir,"navigator-status",&nav_status);
        }
        let project_status=match &self.project_mode{
            ProjectMode::Standalone=>"standalone\n".to_owned(),
            ProjectMode::Project(p)=>format!("project {} {}\n",p.project().nodes().count(),p.assets(None).len()),
        };
        publish_observation(&self.dir,"project-status",&project_status);
        if self.dir.join("m1-fixture").is_file()||self.dir.join("link-fixture").is_file(){
            let status=if self.output_open{format!("open {:?} {} {} {}\n",self.output_readiness(),self.history.entries().len(),self.output_count,self.restore_count)}else{"closed\n".into()};
            publish_observation(&self.dir,"output-status",&status);
            publish_observation(&self.dir,"output-message",&self.output_message);
        }
        if self.dir.join("m1-fixture").is_file()||self.dir.join("link-fixture").is_file(){
            let status=if self.shelf_open{
                let count=match &self.project_mode{ProjectMode::Project(p)=>self.shelf.items(p.project(),&self.shelf_query,self.shelf_filter).len(),_=>0};
                format!("{} {:?} {} {}\n",if self.palette{"palette"}else{"shelf"},self.shelf_filter,count,self.shelf_selected.map_or(0,|id|id.value()))
            }else{"closed\n".into()};
            publish_observation(&self.dir,"shelf-status",&status);
        }
        self.request(ctx);
        if let Some(revision)=chrome_publish{
            if self.navigator.is_none()&&!self.shelf_open&&!self.output_open&&self.can_publish_artwork(){
                let p=self.peers.iter_mut().find(|p|p.w==Workspace::Photo&&p.ready).unwrap();
                p.seq+=1;let op=format!("link_publish_{revision}");
                publish(&p.dir,"request",&format!("{} {op}\n",p.seq));
                self.pending=Some(Pending{host_seq:0,peer_seq:p.seq,w:Workspace::Photo,op,deadline:Instant::now()+Duration::from_secs(75),reply:None});
            }
        }
        self.link_step();
        if os_dialog_open{self.start_os_photo_dialog();}
        // Do not compete with host requests, file operations, modal surfaces,
        // links or split-view input. The existing native peer validates state.
        if self.pending.is_none()&&!close_workspace&&!close_document&&!exit_preview&&self.link.is_none()&&self.about.is_none(){
            self.request_draft(true);
        }
        let urgent=self.pending.is_some()||self.restore_running||self.focus_needed||
            self.peers.iter().any(|p|!p.ready)||self.split.is_some()||self.chooser||
            self.navigator.is_some()||self.shelf_open||self.output_open||
            self.link.as_ref().is_some_and(|l|!l.coordinator.graph().export_ready(l.film).unwrap_or(false));
        let interval=host_poll_ms(urgent,self.peers.iter().any(|p|p.mapped),self.low_resource);
        if self.dir.join("resource-fixture").is_file(){
            self.sample_resources();
            publish_observation(&self.dir,"resource-policy",&format!("{} {interval} {}\n",u8::from(self.low_resource),self.peers.len()));
        }
        ctx.request_repaint_after(Duration::from_millis(interval));
    }
    fn on_exit(&mut self,_:Option<&eframe::glow::Context>){
        assert!(self.quitting&&self.peers.is_empty(),"host exited with native editors");
        publish(&self.dir,"exit","clean\n");println!("MOSAIC_R12_RUST_SHELL_EXIT_PASS");
    }
}
pub fn run()->eframe::Result{
    // main admits the explicit legacy fixture route or the staged default route.
    assert_eq!(std::env::var("MOSAIC_PRIVATE_XVFB").as_deref(),Ok("1"));
    let dir=PathBuf::from(std::env::var_os("MOSAIC_BATCH_DIR").expect("private batch directory")).canonicalize().unwrap();
    let bins=PathBuf::from(std::env::var_os("MOSAIC_PEER_BIN_DIR").expect("trusted binary directory")).canonicalize().unwrap();
    let options=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([1280.,840.]).with_title("Mosaic — native composition experiment").with_icon(std::sync::Arc::new(branding::icon())),..Default::default()};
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
