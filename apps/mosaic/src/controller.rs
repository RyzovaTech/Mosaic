//! UI-independent asynchronous controller used by the desktop and native CI.
use crate::claims::{PathClaims,Lease};
use mosaic_core::{Workspace,adapter::{Capability,ClosePolicy,EngineKind,Preview},bridge::{Document,Fault,FilePurpose,Operation,Payload},runtime::{RuntimeError,Worker}};
use std::{path::{Path,PathBuf},sync::mpsc::{self,Receiver,SyncSender,TryRecvError},thread,time::Duration};

pub fn engine(w:Workspace)->EngineKind{match w{Workspace::Photo=>EngineKind::Photo,Workspace::Vector=>EngineKind::Vector,Workspace::Film=>EngineKind::Film,Workspace::Effects=>EngineKind::Effects,Workspace::Light=>EngineKind::Light,Workspace::Design=>EngineKind::Design,Workspace::Pdf=>EngineKind::Pdf}}
pub fn worker_path(root:&Path,w:Workspace)->PathBuf{
    let name=match w{Workspace::Photo=>"photocraft",Workspace::Vector=>"vectorcraft",Workspace::Film=>"filmcraft",Workspace::Effects=>"effectcraft",Workspace::Light=>"lightcraft",Workspace::Design=>"designcraft",Workspace::Pdf=>"pdfcraft"};
    root.join(format!("{name}-worker{}",std::env::consts::EXE_SUFFIX))
}
pub fn extension(w:Workspace)->&'static str{match w{Workspace::Photo=>"pcraft",Workspace::Vector=>"vectorcraft",Workspace::Film=>"fcproj",Workspace::Effects=>"ecproj",Workspace::Light=>"catalog directory",Workspace::Design=>"designcraft",Workspace::Pdf=>"pdf"}}

#[derive(Debug)]
pub enum Action{
    Connect,Create(String),Open(PathBuf),SaveNew(PathBuf),Command{ id:String,params:String },
    Refresh,Close(ClosePolicy),Disconnect,ForgetLost,
}
#[derive(Debug,Clone,Default)]
pub struct State{
    pub connected:bool,pub capabilities:Vec<Capability>,pub commands:Vec<String>,
    pub title:Option<String>,pub saved:Option<PathBuf>,pub dirty:Option<bool>,pub lost:bool,
    pub pid:Option<u32>,pub incarnation:Option<u64>,pub photo_info:Option<String>,pub vector_info:Option<String>,
}
impl State{pub fn supports(&self,c:Capability)->bool{self.connected&&self.capabilities.contains(&c)}}
pub struct Event{pub state:State,pub preview:Option<Preview>,pub message:String,pub completed:bool}
#[derive(Debug)]
enum Failure{Native(Fault),Transport(RuntimeError),Protocol,Local(&'static str)}
impl Failure{
    fn message(&self)->String{match self{
        Self::Native(Fault::DirtyDocument)=>"Unsaved changes. Save a new file or explicitly discard.".into(),
        Self::Native(f)=>format!("Engine refused operation: {f:?}"),
        Self::Transport(e)=>format!("Worker communication failed: {e:?}. No automatic retry."),
        Self::Protocol=>"Unexpected worker reply. Connection stopped.".into(),
        Self::Local(s)=>s.to_string(),
    }}
    fn fatal(&self)->bool{matches!(self,Self::Transport(_)|Self::Protocol)}
}
type R<T>=Result<T,Failure>;
struct Session{worker:Option<Worker>,doc:Option<Document>,state:State,path:PathBuf,kind:EngineKind,timeout:Duration,claims:PathClaims,lease:Option<Lease>}
impl Session{
    fn worker(&mut self)->R<&mut Worker>{self.worker.as_mut().ok_or(Failure::Local("Connect the engine first."))}
    fn request(&mut self,op:Operation)->R<Payload>{
        self.worker()?.request(op).map_err(Failure::Transport)?.result.map_err(Failure::Native)
    }
    fn document(&self)->R<Document>{self.doc.ok_or(Failure::Local("No live native document."))}
    fn require(&self,c:Capability)->R<()>{if self.state.supports(c){Ok(())}else{Err(Failure::Local("This operation is not supported by the connected adapter."))}}
    fn empty(&self)->R<()>{if self.state.title.is_none(){Ok(())}else{Err(Failure::Local("Close the existing document first."))}}
    fn lose(&mut self){
        self.worker.take();self.lease.take();self.doc=None;self.state.connected=false;self.state.pid=None;self.state.incarnation=None;self.state.photo_info=None;self.state.vector_info=None;
        self.state.capabilities.clear();self.state.commands.clear();self.state.dirty=None;
        self.state.lost=self.state.title.is_some();
    }
    fn accept_document(&mut self,p:Payload,title:String,saved:Option<PathBuf>)->R<()>{
        let Payload::Document(d)=p else{return Err(Failure::Protocol)};
        if d.engine!=self.kind||d.session!=self.worker()?.session(){return Err(Failure::Protocol);}
        self.doc=Some(d);self.state.title=Some(title);self.state.saved=saved;self.state.dirty=None;self.state.lost=false;Ok(())
    }
    fn done(p:Payload)->R<()>{if matches!(p,Payload::Done){Ok(())}else{Err(Failure::Protocol)}}
    fn action(&mut self,a:Action)->R<()>{
        match a{
            Action::Connect=>{
                self.empty()?;
                if self.worker.is_some(){return Err(Failure::Local("Already connected."));}
                if !self.path.is_absolute()||!self.path.is_file(){return Err(Failure::Local("Worker executable missing. Set MOSAIC_WORKER_DIR to a trusted absolute worker directory."));}
                let w=Worker::spawn(&self.path,self.kind,self.timeout).map_err(Failure::Transport)?;
                self.state.pid=Some(w.pid());self.state.incarnation=Some(w.session());self.worker=Some(w);
                let Payload::Discovery{capabilities,commands,..}=self.request(Operation::Discover)? else{return Err(Failure::Protocol)};
                self.state.connected=true;self.state.capabilities=capabilities;self.state.commands=commands;
            }
            Action::Create(title)=>{
                self.empty()?;self.require(Capability::Create)?;
                let p=self.request(Operation::Create{title:title.clone()})?;
                self.accept_document(p,title,None)?;
            }
            Action::Open(path)=>{
                self.empty()?;self.require(Capability::OpenNative)?;
                if !path.is_absolute(){return Err(Failure::Local("Enter an absolute native file or catalog path."));}
                let title=path.file_name().and_then(|s|s.to_str()).unwrap_or("Native document").to_owned();
                let lease=self.claims.claim(&path,false).map_err(Failure::Local)?;
                let grant=self.worker()?.grant(FilePurpose::Open,&path).map_err(Failure::Transport)?;
                let p=self.request(Operation::Open{grant})?;
                self.accept_document(p,title,Some(path))?;self.lease=Some(lease);
            }
            Action::SaveNew(path)=>{
                self.require(Capability::SaveNewNative)?;
                let d=self.document()?;
                if !path.is_absolute()||path.symlink_metadata().is_ok(){return Err(Failure::Local("Choose a new absolute filename that does not exist."));}
                let lease=self.claims.claim(&path,true).map_err(Failure::Local)?;
                let grant=self.worker()?.grant(FilePurpose::SaveNew,&path).map_err(Failure::Transport)?;
                Self::done(self.request(Operation::SaveNew{document:d,grant})?)?;
                self.state.saved=Some(path);self.lease=Some(lease);
            }
            Action::Command{id,params}=>{
                self.require(Capability::Command)?;
                let d=self.document()?;
                if !self.state.commands.contains(&id){return Err(Failure::Local("Command is not advertised by this engine."));}
                if !matches!(self.request(Operation::Command{document:d,id,params})?,Payload::Command(_)){return Err(Failure::Protocol);}
            }
            Action::Refresh=>{self.document()?;}
            Action::Close(policy)=>{
                self.require(Capability::Close)?;
                let d=self.document()?;
                Self::done(self.request(Operation::Close{document:d,policy})?)?;
                self.doc=None;self.lease.take();self.state.photo_info=None;self.state.vector_info=None;self.state.title=None;self.state.saved=None;self.state.dirty=None;
            }
            Action::Disconnect=>{
                self.empty()?;
                self.worker()?.shutdown().map_err(Failure::Transport)?;
                self.worker=None;self.state=State::default();
            }
            Action::ForgetLost=>{
                if !self.state.lost{return Err(Failure::Local("No lost document to acknowledge."));}
                self.state=State::default();
            }
        }
        Ok(())
    }
    fn refresh(&mut self)->(Option<Preview>,String){
        let Some(d)=self.doc else{return (None,String::new());};
        let mut warning=String::new();
        self.state.dirty=None;
        if self.state.supports(Capability::DirtyState){
            match self.request(Operation::Dirty{document:d}){
                Ok(Payload::Dirty(v))=>self.state.dirty=Some(v),
                Ok(_)=>{self.lose();return (None,"Invalid dirty-state reply. Worker stopped.".into());}
                Err(e)=>{warning=e.message();if e.fatal(){self.lose();return (None,warning);}}
            }
        }
        self.state.photo_info=None;self.state.vector_info=None;
        if self.kind==EngineKind::Photo&&self.state.commands.iter().any(|s|s=="mosaic.photo.inspect"){
            match self.request(Operation::Command{document:d,id:"mosaic.photo.inspect".into(),params:"{}".into()}){
                Ok(Payload::Command(s))=>self.state.photo_info=Some(s),
                Ok(_)=>{self.lose();return (None,"Unexpected layer state reply. Worker stopped.".into());}
                Err(e)=>{warning.push_str(&format!(" Layer state: {}",e.message()));if e.fatal(){self.lose();return (None,warning);}}
            }
        }
        if self.kind==EngineKind::Vector&&self.state.commands.iter().any(|s|s=="mosaic.vector.inspect"){
            match self.request(Operation::Command{document:d,id:"mosaic.vector.inspect".into(),params:"{}".into()}){
                Ok(Payload::Command(s))=>self.state.vector_info=Some(s),
                Ok(_)=>{self.lose();return (None,"Unexpected vector state reply. Worker stopped.".into());}
                Err(e)=>{warning.push_str(&format!(" Vector state: {}",e.message()));if e.fatal(){self.lose();return (None,warning);}}
            }
        }
        if !self.state.supports(Capability::Preview){return (None,warning);}
        match self.request(Operation::Preview{document:d}){
            Ok(Payload::Preview(p)) if p.validate().is_ok()=>(Some(p),warning),
            Ok(_)=>{self.lose();(None,"Invalid preview reply. Worker stopped.".into())}
            Err(e)=>{if e.fatal(){self.lose();}(None,format!("{warning} Preview: {}",e.message()))}
        }
    }
    fn handle(&mut self,a:Action)->Event{
        let result=self.action(a);
        let mut message=match result{Ok(())=>"Operation completed.".to_owned(),Err(e)=>{let m=e.message();if e.fatal(){self.lose();}m}};
        // Refresh after native refusal as well: an edit may have partly succeeded.
        let (preview,warning)=self.refresh();
        if !warning.is_empty(){message.push_str(" ");message.push_str(&warning);}
        Event{state:self.state.clone(),preview,message,completed:true}
    }
    fn poll_exit(&mut self)->Option<Event>{
        let w=self.worker.as_mut()?;
        if matches!(w.is_running(),Ok(true)){return None;}
        self.lose();Some(Event{state:self.state.clone(),preview:None,message:"Engine exited. Unsaved work may be lost. Reopen a saved file explicitly.".into(),completed:false})
    }
}

/// Exactly one outstanding action per tab, bounded request and event queues.
/// All process startup, disk access, IPC and preview fetch happen off the UI thread.
pub struct Controller{
    tx:SyncSender<Action>,rx:Receiver<Event>,pub state:State,pub busy:bool,dead:bool,
}
impl Controller{
    pub fn new(root:&Path,w:Workspace,timeout:Duration,wake:impl Fn()+Send+'static)->std::io::Result<Self>{
        Self::with_claims(root,w,timeout,PathClaims::default(),wake)
    }
    pub fn with_claims(root:&Path,w:Workspace,timeout:Duration,claims:PathClaims,wake:impl Fn()+Send+'static)->std::io::Result<Self>{
        let (tx,inbox)=mpsc::sync_channel(1);let (outbox,rx)=mpsc::sync_channel(2);
        let path=worker_path(root,w);let kind=engine(w);
        thread::Builder::new().name(format!("mosaic-ui-{}",w.name())).spawn(move||{
            let mut s=Session{worker:None,doc:None,state:State::default(),path,kind,timeout,claims,lease:None};
            loop{
                let event=match inbox.recv_timeout(Duration::from_millis(250)){
                    Ok(a)=>Some(s.handle(a)),
                    Err(mpsc::RecvTimeoutError::Timeout)=>s.poll_exit(),
                    Err(mpsc::RecvTimeoutError::Disconnected)=>break,
                };
                if let Some(e)=event{if outbox.send(e).is_err(){break;}wake();}
            }
        })?;
        Ok(Self{tx,rx,state:State::default(),busy:false,dead:false})
    }
    pub fn submit(&mut self,a:Action)->Result<(),String>{
        if self.busy{return Err("An operation is already running in this tab.".into());}
        if self.dead{
            if matches!(a,Action::ForgetLost)&&self.state.lost{self.state=State::default();return Ok(());}
            return Err("Controller stopped. Remove the empty tab and create a new one.".into());
        }
        self.tx.try_send(a).map_err(|e|format!("Cannot queue operation: {e}"))?;
        self.busy=true;Ok(())
    }
    pub fn poll(&mut self)->Option<Event>{
        match self.rx.try_recv(){
            Ok(e)=>{if e.completed{self.busy=false;}self.state=e.state.clone();Some(e)}
            Err(TryRecvError::Empty)=>None,
            Err(TryRecvError::Disconnected) if self.busy||self.state.connected=>{
                self.dead=true;self.busy=false;self.state.connected=false;self.state.pid=None;self.state.incarnation=None;self.state.photo_info=None;self.state.vector_info=None;self.state.lost=self.state.title.is_some();self.state.dirty=None;self.state.capabilities.clear();self.state.commands.clear();
                Some(Event{state:self.state.clone(),preview:None,message:"Workspace controller stopped; restart Mosaic to reconnect.".into(),completed:true})
            }
            Err(TryRecvError::Disconnected)=>{self.dead=true;None},
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn mapping_is_explicit_and_worker_names_are_unique(){
        let root=std::env::temp_dir();let paths:std::collections::HashSet<_>=Workspace::ALL.iter().map(|&w|worker_path(&root,w)).collect();assert_eq!(paths.len(),7);
    }
    #[test]
    fn unavailable_worker_does_not_create_a_fake_document(){
        let root=std::env::temp_dir().join(format!("mosaic-missing-{}",std::process::id()));
        let mut c=Controller::new(&root,Workspace::Photo,Duration::from_secs(1),||{}).unwrap();
        c.submit(Action::Connect).unwrap();assert!(c.submit(Action::Create("bad".into())).is_err());
        let start=std::time::Instant::now();
        loop{if let Some(e)=c.poll(){assert!(!e.state.connected);assert!(e.state.title.is_none());assert!(e.message.contains("missing"));break;}
            assert!(start.elapsed()<Duration::from_secs(5));thread::sleep(Duration::from_millis(5));}
        assert!(!c.busy);
    }
}
