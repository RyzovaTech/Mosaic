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
#[path="mosaic_composition/file_admission.rs"] mod file_admission;
#[path="mosaic_composition/native_document_flow.rs"] mod native_document_flow;
#[path="mosaic_composition/save_publication.rs"] mod save_publication;
use native_document_flow::{Action,Flow,Fault as FlowFault};

// Fixture-only serialization boundary. Native callers provide the bytes for the
// selected FINAL path; do not rebase linked assets through a staging filename.
// The caller must acknowledge only a confirmed durable publication.
#[allow(dead_code)]
fn publish_fixture_bytes(workspace:Workspace,path:&Path,bytes:&[u8])->std::io::Result<()>{
    use std::io::{Error,ErrorKind,Write};
    const MAX:usize=128*1024*1024;
    if bytes.len()>MAX{return Err(Error::new(ErrorKind::InvalidData,"native payload too large"));}
    let pick=file_admission::SelectedFile::from_picker(workspace,file_admission::PickPurpose::SaveNew,path.into())?;
    let stage=path.with_extension("mosaic-bytes-stage");
    std::fs::create_dir(&stage)?;
    let result=(||{
        let source=stage.join("payload");
        let mut out=std::fs::OpenOptions::new().write(true).create_new(true).open(&source)?;
        out.write_all(bytes)?;out.sync_all()?;drop(out);
        match save_publication::publish_new(workspace,pick,&source,MAX as u64){
            Ok(save_publication::Publication::Published(_))=>Ok(()),
            Ok(save_publication::Publication::PublishedDurabilityUnknown(_))=>Err(Error::other("published; durability unknown; do not retry blindly")),
            Err(save_publication::SaveError::Io(e))=>Err(e),
            Err(e)=>Err(Error::other(format!("{e:?}"))),
        }
    })();
    if let Err(e)=std::fs::remove_dir_all(&stage){eprintln!("private native staging cleanup: {e}");}
    result
}

// Read-only metadata from the original live session. No titles, paths, or
// clipboard contents cross this private proof channel. Other project/catalog
// engines intentionally report unsupported rather than invented document IDs.
#[derive(Clone,Debug,PartialEq,Eq)]
struct NativeTabs{active:Option<u64>,ids:Vec<u64>}
impl NativeTabs{
    fn record(&self)->String{
        let mut ids=self.ids.clone();ids.sort_unstable();ids.dedup();
        assert_eq!(ids.len(),self.ids.len());
        assert_eq!(self.active.is_none(),ids.is_empty());
        assert!(self.active.is_none_or(|id|ids.contains(&id)));
        format!("{} {}\n",self.active.map_or("-".into(),|id|id.to_string()),self.ids.iter().map(u64::to_string).collect::<Vec<_>>().join(" "))
    }
}
trait NativeEditor: Sized {
    const WORKSPACE:Workspace;
    const NAME:&'static str;
    fn new(ctx:&Context,dir:&Path)->Self;
    fn raw(&mut self,ctx:&Context,raw:&mut RawInput);
    fn logic(&mut self,ctx:&Context,frame:&mut Frame);
    fn draw(&mut self,ui:&mut Ui,frame:&mut Frame);
    fn dirty(&self)->bool;
    fn native_tabs(&self)->Option<NativeTabs>{None}
    fn close_saved_document(&mut self,_:&Path)->bool{false}
    fn close_saved_container(&mut self,_:&Path)->bool{false}
    fn preview_file_ready(&self)->bool{
        self.native_tabs().is_some_and(|t|t.ids.len()==1&&t.active.is_some())
    }
    fn edit(&mut self){panic!("not a staged edit fixture");}
    fn assert_edited(&mut self){panic!("not a staged edit fixture");}
    fn gesture(&mut self)->&'static str{"unsupported"}
    // Independent observation of actual live native content; never use the
    // freshly edited peer's expected-value cache as a recovery oracle.
    fn recovery_evidence(&mut self)->Vec<u8>{panic!("unsupported recovery evidence")}
    fn draft_copy(&mut self,_:&Context,_:&Path)->Result<(),FileFault>{Err(FileFault::Unsupported)}
    fn verify_fixture(&mut self,ctx:&Context,dir:&Path);
    fn close_restored(&mut self){panic!("not a restart fixture");}
    fn live_file(&mut self,_:FileOperation,_:&Path)->Result<(),FileFault>{Err(FileFault::Unsupported)}
    fn preview_file(&mut self,_:&Context,op:FileOperation,path:&Path)->Result<(),FileFault>{self.live_file(op,path)}
    fn link_edit(&mut self){panic!("unsupported fixture source");}
    fn link_publish(&mut self,_:&Path,_:u64){panic!("unsupported fixture source");}
    fn link_apply(&mut self,_:&Path,_:u64)->bool{panic!("unsupported fixture target");}
    fn link_reopen(&mut self,_:&Path){panic!("unsupported fixture target");}
    fn m1_edit(&mut self);
    fn m1_save(&mut self,ctx:&Context,path:&Path);
    fn m1_open(&mut self,ctx:&Context,path:&Path);
    fn m1_close(&mut self);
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
// Restrict the installed close action to the exact saved synthetic file.
fn confirmed_fixture_file(path:&Path)->bool{
    use std::os::unix::fs::MetadataExt;
    std::fs::symlink_metadata(path).is_ok_and(|m|m.is_file()&&m.nlink()==1&&m.len()>0&&m.len()<=128*1024*1024)
}
fn m1_name(w:Workspace)->&'static str{match w{
    Workspace::Photo=>"selected.pcraft",Workspace::Vector=>"selected.vectorcraft",Workspace::Film=>"selected.fcproj",
    Workspace::Effects=>"selected.ecproj",Workspace::Light=>"catalog",Workspace::Design=>"selected.designcraft",Workspace::Pdf=>"selected.pdf",
}}
struct Peer{
    editor:Editor,dir:PathBuf,flow:Flow,seq:u64,frames:u64,pointer:u64,keys:u64,edited:bool,finished:bool,last_tabs:Option<String>,
    last_resource_sample:Option<Instant>,
}
impl Peer {
    fn m1(&mut self,ctx:&Context,op:&str)->&'static str{
        let root=self.dir.parent().unwrap();
        let installed_test=root.join("qa-preview").is_file()&&root.join("qa-lifecycle-fixture").is_file()
            &&(matches!(Editor::WORKSPACE,Workspace::Vector|Workspace::Design|Workspace::Pdf|Workspace::Film|Workspace::Effects|Workspace::Light)&&matches!(op,"m1_edit"|"m1_save")||Editor::WORKSPACE==Workspace::Light&&op=="m1_open");
        assert!(root.join("m1-fixture").is_file()||installed_test,"private synthetic document gate");
        let action=match op{"m1_edit"=>Action::Edit,"m1_save"=>Action::SaveNew,"m1_open"=>Action::OpenSelected,"m1_finish"=>Action::Close,_=>unreachable!()};
        let dirty=NativeEditor::dirty(&self.editor);
        if let Err(fault)=self.flow.check(action,dirty){
            return match fault{FlowFault::Dirty=>"m1_dirty",FlowFault::Order=>"m1_order",_=>unreachable!()};
        }
        let name=m1_name(Editor::WORKSPACE);let original=self.dir.join(name);
        match action{
            Action::Edit=>self.editor.m1_edit(),
            Action::SaveNew=>{
                if Editor::WORKSPACE!=Workspace::Light{assert!(!original.exists());}
                self.editor.m1_save(ctx,&original);
                if Editor::WORKSPACE!=Workspace::Light{assert!(original.is_file());}
            }
            Action::OpenSelected=>{
                if Editor::WORKSPACE==Workspace::Light{
                    // A native journal directory is not a single document file.
                    self.editor.m1_open(ctx,&original);
                }else{
                    let admitted=self.dir.join("admitted");std::fs::create_dir(&admitted).unwrap();
                    let pick=file_admission::SelectedFile::from_picker(Editor::WORKSPACE,file_admission::PickPurpose::OpenNative,original.clone()).unwrap();
                    let path=file_admission::import_selected(pick,&admitted,name,128*1024*1024).unwrap();
                    let original_bytes=std::fs::read(&original).unwrap();
                    assert_eq!(original_bytes,std::fs::read(&path).unwrap());
                    self.editor.m1_open(ctx,&path);
                    assert_eq!(original_bytes,std::fs::read(&original).unwrap(),"native source file modified");
                    // M2 publication proof: real native bytes, distinct selected output.
                    // This does not bind the editor to the published copy or clear its dirty state.
                    let target=self.dir.join("published");std::fs::create_dir(&target).unwrap();
                    let dest=target.join(name);
                    let pick=file_admission::SelectedFile::from_picker(Editor::WORKSPACE,file_admission::PickPurpose::SaveNew,dest.clone()).unwrap();
                    let outcome=save_publication::publish_new(Editor::WORKSPACE,pick,&path,128*1024*1024).unwrap();
                    assert_eq!(outcome,save_publication::Publication::Published(dest.clone()));
                    assert_eq!(std::fs::read(&dest).unwrap(),original_bytes);
                    let pick=file_admission::SelectedFile::from_picker(Editor::WORKSPACE,file_admission::PickPurpose::SaveNew,dest.clone()).unwrap();
                    assert!(save_publication::publish_new(Editor::WORKSPACE,pick,&path,128*1024*1024).is_err());
                    assert_eq!(std::fs::read(&dest).unwrap(),original_bytes);
                    println!("MOSAIC_M2_NATIVE_PUBLICATION_PASS {}",Editor::NAME);
                }
            }
            Action::Close=>{self.editor.m1_close();self.finished=true;}
        }
        self.flow.complete(action,NativeEditor::dirty(&self.editor)).unwrap();
        match action{Action::Edit=>"m1_edited",Action::SaveNew=>"m1_saved",Action::OpenSelected=>"m1_opened",Action::Close=>"m1_closed"}
    }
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
            "m1_edit"|"m1_save"|"m1_open"|"m1_finish"=>self.m1(ctx,op),
            "state"=>{if self.edited{self.editor.assert_edited();}"state"},
            "edit"=>{assert!(!self.edited);self.editor.edit();self.editor.assert_edited();assert!(NativeEditor::dirty(&self.editor));self.edited=true;"edited"},
            "close"=>{assert!(NativeEditor::dirty(&self.editor),"test must exercise dirty refusal");"refused"},
            "ui_close"=>{
                assert!(self.dir.parent().unwrap().join("qa-preview").is_file(),"internal preview only");
                if NativeEditor::dirty(&self.editor){"ui_dirty"}
                else if let Some(tabs)=self.editor.native_tabs(){
                    if tabs.ids.is_empty()&&tabs.active.is_none(){self.finished=true;"ui_closed"}
                    else{"ui_documents"}
                }else if matches!(Editor::WORKSPACE,Workspace::Film|Workspace::Effects|Workspace::Light)
                    &&self.editor.close_saved_container(&self.dir)&&!NativeEditor::dirty(&self.editor){
                    self.finished=true;"ui_closed"
                }else{"ui_unknown"}
            },
            "ui_close_document"=>{
                assert!(self.dir.parent().unwrap().join("qa-preview").is_file(),"internal preview only");
                if NativeEditor::dirty(&self.editor){"ui_dirty"}
                else if let Some(tabs)=self.editor.native_tabs(){
                    if tabs.ids.len()!=1||tabs.active.is_none(){"ui_documents"}
                    else if self.editor.close_saved_document(&self.dir)&&!NativeEditor::dirty(&self.editor)&&self.editor.native_tabs().is_some_and(|s|s.ids.is_empty()&&s.active.is_none()){
                        self.edited=false;"ui_doc_closed"
                    }else{"ui_unknown"}
                }else{"ui_unknown"}
            },
            "ui_photo_draft"=>{
                assert!(matches!(Editor::WORKSPACE,Workspace::Photo|Workspace::Pdf|Workspace::Design|Workspace::Vector|Workspace::Film|Workspace::Effects|Workspace::Light)&&self.dir.parent().unwrap().join("qa-preview").is_file(),"private native draft only");
                if !self.editor.preview_file_ready()||(Editor::WORKSPACE!=Workspace::Light&&!NativeEditor::dirty(&self.editor)){"ui_draft_refused"}
                else{
                    let suffix=match Editor::WORKSPACE{Workspace::Photo=>"pcraft",Workspace::Pdf=>"pdf",Workspace::Design=>"designcraft",Workspace::Vector=>"vectorcraft",Workspace::Film=>"fcproj",Workspace::Effects=>"ecproj",Workspace::Light=>"catalog"};
                    let path=self.dir.join(format!("draft-{seq}.{suffix}"));
                    match self.editor.draft_copy(ctx,&path){
                        Ok(()) if Editor::WORKSPACE==Workspace::Light||NativeEditor::dirty(&self.editor)=>"ui_draft_copied",
                        _=>"ui_draft_refused",
                    }
                }
            },
            "ui_save_native"|"ui_reopen_native"=>{
                assert!(self.dir.parent().unwrap().join("qa-preview").is_file() ,"private supported native picker only");
                let selection=self.dir.join("ui-file-selection");
                let path=(||{
                    let m=std::fs::symlink_metadata(&selection).ok()?;
                    if !m.is_file()||m.len()>120{return None;}
                    let record=std::fs::read_to_string(&selection).ok()?;
                    let (ticket,name)=record.trim_end().split_once(' ')?;
                    if ticket.parse::<u64>().ok()?!=seq{return None;}
                    file_admission::preview_native_path(Editor::WORKSPACE,&self.dir,name).ok()
                })();
                let operation=if op=="ui_save_native"{FileOperation::SaveNew}else{FileOperation::ReopenSaved};
                if operation==FileOperation::ReopenSaved&&NativeEditor::dirty(&self.editor){"ui_file_dirty"}
                else if !self.editor.preview_file_ready(){"ui_file_invalid"}
                else if let Some(path)=path{
                    if Editor::WORKSPACE!=Workspace::Light&&operation==FileOperation::ReopenSaved&&!confirmed_fixture_file(&path){"ui_file_invalid"}
                    else{match self.editor.preview_file(ctx,operation,&path){
                        Ok(()) if operation==FileOperation::SaveNew=>match Editor::WORKSPACE{Workspace::Design=>"ui_file_copied",Workspace::Light=>"ui_file_flushed",_=>"ui_file_saved"},
                        Ok(())=>{self.edited=false;"ui_file_opened"},
                        Err(FileFault::Dirty)=>"ui_file_dirty",
                        Err(FileFault::AlreadyExists)=>"ui_file_exists",
                        Err(FileFault::InvalidPath|FileFault::MissingFile)=>"ui_file_invalid",
                        Err(_)=>"ui_file_failed",
                    }}
                }else{"ui_file_invalid"}
            },
            "probe"=>self.editor.gesture(),
            "recovery_evidence"=>{
                let root=self.dir.parent().unwrap();
                assert!(matches!(Editor::WORKSPACE,Workspace::Photo|Workspace::Vector|Workspace::Effects|Workspace::Design|Workspace::Pdf|Workspace::Light)
                    &&root.join("qa-preview").is_file()&&root.join("qa-lifecycle-fixture").is_file(),
                    "private native recovery evidence only");
                let evidence=self.editor.recovery_evidence();
                assert!(!evidence.is_empty()&&evidence.len()<=4*1024*1024,"bounded actual native evidence");
                // Unique sequence-bound evidence; no overwriting earlier observations.
                use std::io::Write;
                let mut out=std::fs::OpenOptions::new().write(true).create_new(true)
                    .open(self.dir.join(format!("recovery-evidence-{seq}.bin"))).unwrap();
                out.write_all(&evidence).unwrap();out.sync_all().unwrap();
                // Publish the sequence only after the native observation is complete.
                publish(&self.dir,"recovery-evidence",&format!("{seq}\n"));
                "recovery_observed"
            },
            "recovery_edit"=>{
                let root=self.dir.parent().unwrap();
                assert!(Editor::WORKSPACE==Workspace::Photo&&root.join("qa-preview").is_file()
                    &&root.join("qa-lifecycle-fixture").is_file()&&self.edited&&NativeEditor::dirty(&self.editor),
                    "private edited recovery fixture only");
                // Reuse the actual Photo engine fill operation and its
                // independent rendered before/after pixel comparison.
                // No simulated document or shortcut result.
                self.editor.link_edit();self.editor.assert_edited();
                assert!(NativeEditor::dirty(&self.editor));"recovery_edited"
            },
            "link_edit"|"link_publish_1"|"link_publish_2"|"link_apply_1"|"link_apply_2"|"link_reopen"=>{
                assert!(self.dir.parent().unwrap().join("link-fixture").is_file()&&self.edited,"private edited link fixture only");
                match op{
                    "link_edit"=>{self.editor.link_edit();"link_edited"},
                    "link_publish_1"|"link_publish_2"=>{self.editor.link_publish(&self.dir,if op.ends_with('1'){1}else{2});"link_published"},
                    "link_apply_1"|"link_apply_2"=>{if self.editor.link_apply(&self.dir,if op.ends_with('1'){1}else{2}){"link_applied"}else{"link_refused"}},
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
        if !self.finished{
            let tabs=self.editor.native_tabs().map(|s|s.record()).unwrap_or_else(||"unsupported\n".into());
            if self.last_tabs.as_ref()!=Some(&tabs){
                publish(&self.dir,"native-tabs",&tabs);self.last_tabs=Some(tabs);
            }
            // Only change our own periodic request. Original engine logic,
            // rendering, repaint requests and command processing stay intact.
            let interval=match std::fs::read_to_string(self.dir.join("host-activity")).ok().as_deref(){
                Some("background 1\n")=>250,
                Some("background 0\n")=>160,
                _=>40,
            };
            if self.dir.parent().unwrap().join("resource-fixture").is_file()&&
                self.last_resource_sample.is_none_or(|t|t.elapsed()>=Duration::from_secs(1)){
                self.last_resource_sample=Some(Instant::now());
                publish(&self.dir,"resource-frame",&format!("{} {interval}\n",self.frames));
            }
            ctx.request_repaint_after(Duration::from_millis(interval));
        }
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
        Ok(Box::new(Peer{editor,dir,flow:Flow::default(),seq:0,frames:0,pointer:0,keys:0,edited:false,finished:false,last_tabs:None,last_resource_sample:None}))
    }))
}
