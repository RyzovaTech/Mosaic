//! Mosaic Bridge v1: synchronous, transport-neutral local broker.
//! Not an IPC server, sandbox, durable identity scheme or crash supervisor.
use crate::adapter::{self, AdapterError, Capability, ClosePolicy, DocumentToken, EngineAdapter, EngineKind, Preview};
use std::{path::PathBuf, sync::atomic::{AtomicU64, Ordering}};

pub const VERSION: u16 = 1;
pub const MAX_GRANTS: usize = 64;
pub const MAX_REPLY_TEXT: usize = 64 * 1024;
static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Document { pub session: u64, pub id: u64, pub engine: EngineKind }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilePurpose { Open, SaveNew }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    Discover,
    Create { title: String },
    Open { grant: u64 },
    SaveNew { document: Document, grant: u64 },
    Dirty { document: Document },
    Command { document: Document, id: String, params: String },
    Preview { document: Document },
    Close { document: Document, policy: ClosePolicy },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request { pub version: u16, pub session: u64, pub id: u64, pub engine: EngineKind, pub operation: Operation }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Version, WrongSession, Replay, EngineUnavailable, Busy, MissingDocument,
    StaleDocument, DirtyDocument, Unsupported, InvalidInput, PreviewLimit,
    NativeFailure, Exhausted, InvalidGrant, ReplyTooLarge,
}
impl From<AdapterError> for Fault {
    fn from(e: AdapterError) -> Self {
        match e {
            AdapterError::Busy=>Self::Busy, AdapterError::MissingDocument=>Self::MissingDocument,
            AdapterError::StaleDocument=>Self::StaleDocument, AdapterError::DirtyDocument=>Self::DirtyDocument,
            AdapterError::Unsupported=>Self::Unsupported, AdapterError::InvalidInput=>Self::InvalidInput,
            AdapterError::PreviewLimit=>Self::PreviewLimit, AdapterError::IdExhausted=>Self::Exhausted,
            AdapterError::Native(_)=>Self::NativeFailure,
        }
    }
}
pub type Result<T> = std::result::Result<T, Fault>;
#[derive(Debug)]
pub enum Payload {
    Discovery { adapter_version: u16, capabilities: Vec<Capability>, commands: Vec<String> },
    Document(Document), Dirty(bool), Command(String), Preview(Preview), Done,
}
#[derive(Debug)]
pub struct Reply { pub version: u16, pub session: u64, pub id: u64, pub result: Result<Payload> }
struct Endpoint { adapter: Box<dyn EngineAdapter>, active: Option<(Document, DocumentToken)> }
struct Grant { id: u64, engine: EngineKind, purpose: FilePurpose, path: PathBuf }
pub struct Bridge { session: u64, last_request: u64, next_id: u64, endpoints: Vec<Endpoint>, grants: Vec<Grant> }

impl Bridge {
    pub fn new() -> Result<Self> {
        let session=NEXT_SESSION.fetch_update(Ordering::Relaxed,Ordering::Relaxed,|n|n.checked_add(1)).map_err(|_|Fault::Exhausted)?;
        Self::with_session(session)
    }
    /// Explicit host-assigned incarnation for a single private worker process.
    pub(crate) fn with_session(session:u64)->Result<Self>{
        if session==0{return Err(Fault::WrongSession);}
        Ok(Self{session,last_request:0,next_id:1,endpoints:Vec::new(),grants:Vec::new()})
    }
    pub fn session(&self)->u64 { self.session }
    fn allocate(&mut self)->Result<u64> {
        let id=self.next_id;
        self.next_id=id.checked_add(1).ok_or(Fault::Exhausted)?;
        Ok(id)
    }
    fn index(&self,engine:EngineKind)->Result<usize>{
        self.endpoints.iter().position(|e|e.adapter.kind()==engine).ok_or(Fault::EngineUnavailable)
    }
    /// Trusted host only. One active document per engine in v1.
    pub fn attach(&mut self,adapter:Box<dyn EngineAdapter>)->Result<()> {
        if self.index(adapter.kind()).is_ok(){return Err(Fault::Busy);}
        self.endpoints.push(Endpoint{adapter,active:None}); Ok(())
    }
    pub fn detach(&mut self,engine:EngineKind)->Result<()> {
        let i=self.index(engine)?;
        if self.endpoints[i].active.is_some(){return Err(Fault::Busy);}
        self.endpoints.remove(i);
        self.grants.retain(|g|g.engine!=engine);
        Ok(())
    }
    /// Host-approved absolute path; single attempt, engine- and purpose-bound.
    /// Numeric IDs are routing handles, not secrets or OS authorization.
    pub fn grant(&mut self,engine:EngineKind,purpose:FilePurpose,path:PathBuf)->Result<u64>{
        self.index(engine)?;
        if !path.is_absolute() || self.grants.len()>=MAX_GRANTS {return Err(Fault::InvalidGrant);}
        let id=self.allocate()?;
        self.grants.push(Grant{id,engine,purpose,path}); Ok(id)
    }
    pub fn revoke(&mut self,id:u64)->bool {
        let old=self.grants.len(); self.grants.retain(|g|g.id!=id); old!=self.grants.len()
    }
    fn take_grant(&mut self,id:u64,engine:EngineKind,purpose:FilePurpose)->Result<PathBuf>{
        let i=self.grants.iter().position(|g|g.id==id&&g.engine==engine&&g.purpose==purpose).ok_or(Fault::InvalidGrant)?;
        Ok(self.grants.remove(i).path)
    }
    fn token(&self,i:usize,doc:Document)->Result<DocumentToken>{
        if doc.session!=self.session||doc.engine!=self.endpoints[i].adapter.kind(){return Err(Fault::StaleDocument);}
        match self.endpoints[i].active {
            Some((d,t)) if d==doc=>Ok(t),
            _=>Err(Fault::StaleDocument),
        }
    }
    fn capability(&self,i:usize,c:Capability)->Result<()>{
        if self.endpoints[i].adapter.capabilities().contains(&c){Ok(())}else{Err(Fault::Unsupported)}
    }
    pub fn dispatch(&mut self,r:Request)->Reply {
        let id=r.id;
        let result=if r.version!=VERSION {Err(Fault::Version)}
        else if r.session!=self.session {Err(Fault::WrongSession)}
        else if id<=self.last_request {Err(Fault::Replay)}
        else {self.last_request=id; self.route(r.engine,r.operation)};
        Reply{version:VERSION,session:self.session,id,result}
    }
    fn route(&mut self,engine:EngineKind,op:Operation)->Result<Payload>{
        let i=self.index(engine)?;
        match op {
            Operation::Discover=>{
                let a=&self.endpoints[i].adapter;
                if a.commands().len()>256 || a.commands().iter().any(|c|c.len()>128){return Err(Fault::ReplyTooLarge);}
                Ok(Payload::Discovery{adapter_version:adapter::CONTRACT_VERSION,capabilities:a.capabilities().to_vec(),commands:a.commands().iter().map(|s|s.to_string()).collect()})
            }
            Operation::Create{title}=>{
                self.capability(i,Capability::Create)?;
                if self.endpoints[i].active.is_some(){return Err(Fault::Busy);}
                adapter::check_title(&title)?;
                let doc=Document{session:self.session,id:self.allocate()?,engine};
                let t=self.endpoints[i].adapter.create(&title)?;
                self.endpoints[i].active=Some((doc,t)); Ok(Payload::Document(doc))
            }
            Operation::Open{grant}=>{
                self.capability(i,Capability::OpenNative)?;
                if self.endpoints[i].active.is_some(){return Err(Fault::Busy);}
                let doc=Document{session:self.session,id:self.allocate()?,engine};
                let path=self.take_grant(grant,engine,FilePurpose::Open)?;
                let t=self.endpoints[i].adapter.open(&path)?;
                self.endpoints[i].active=Some((doc,t)); Ok(Payload::Document(doc))
            }
            Operation::SaveNew{document,grant}=>{
                self.capability(i,Capability::SaveNewNative)?;
                let t=self.token(i,document)?;
                let path=self.take_grant(grant,engine,FilePurpose::SaveNew)?;
                self.endpoints[i].adapter.save_new(t,&path)?; Ok(Payload::Done)
            }
            Operation::Dirty{document}=>{
                self.capability(i,Capability::DirtyState)?;
                let t=self.token(i,document)?;
                Ok(Payload::Dirty(self.endpoints[i].adapter.dirty(t)?))
            }
            Operation::Command{document,id,params}=>{
                self.capability(i,Capability::Command)?;
                let t=self.token(i,document)?;
                adapter::check_command(&id,&params,self.endpoints[i].adapter.commands())?;
                let result=self.endpoints[i].adapter.execute(t,&id,&params)?;
                // Command may have succeeded before a reply exceeds its limit. Never auto-retry.
                if result.len()>MAX_REPLY_TEXT{return Err(Fault::ReplyTooLarge);}
                Ok(Payload::Command(result))
            }
            Operation::Preview{document}=>{
                self.capability(i,Capability::Preview)?;
                let t=self.token(i,document)?;
                let p=self.endpoints[i].adapter.preview(t)?;
                p.validate()?; Ok(Payload::Preview(p))
            }
            Operation::Close{document,policy}=>{
                self.capability(i,Capability::Close)?;
                let t=self.token(i,document)?;
                if policy==ClosePolicy::RefuseDirty {
                    self.capability(i,Capability::DirtyState)?;
                    if self.endpoints[i].adapter.dirty(t)? {return Err(Fault::DirtyDocument);}
                }
                self.endpoints[i].adapter.close(t,policy)?;
                self.endpoints[i].active=None; Ok(Payload::Done)
            }
        }
    }
}

// Shared broker tests use deliberately small fake endpoints only to verify routing.
// Native Photo/Film proof tests separately exercise the same wire path.
#[path = "wire.rs"]
pub mod wire;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter::{Slot,PreviewEncoding,PROOF_CAPABILITIES};
    struct Fake { kind:EngineKind,slot:Slot,dirty:bool }
    impl Fake { fn new(kind:EngineKind)->Self{Self{kind,slot:Slot::new(kind).unwrap(),dirty:false}} }
    impl EngineAdapter for Fake{
        fn kind(&self)->EngineKind{self.kind}
        fn capabilities(&self)->&'static [Capability]{PROOF_CAPABILITIES}
        fn commands(&self)->&'static [&'static str]{&["edit"]}
        fn create(&mut self,_:&str)->adapter::Result<DocumentToken>{self.dirty=false;self.slot.admit()}
        fn open(&mut self,_:&std::path::Path)->adapter::Result<DocumentToken>{self.create("open")}
        fn save_new(&mut self,t:DocumentToken,_:&std::path::Path)->adapter::Result<()>{self.slot.require(t)?;self.dirty=false;Ok(())}
        fn dirty(&self,t:DocumentToken)->adapter::Result<bool>{self.slot.require(t)?;Ok(self.dirty)}
        fn execute(&mut self,t:DocumentToken,_:&str,_:&str)->adapter::Result<String>{self.slot.require(t)?;self.dirty=true;Ok("{}".into())}
        fn preview(&self,t:DocumentToken)->adapter::Result<Preview>{self.slot.require(t)?;Ok(Preview{width:1,height:1,encoding:PreviewEncoding::Rgba8,bytes:vec![0,0,0,255]})}
        fn close(&mut self,t:DocumentToken,p:ClosePolicy)->adapter::Result<()>{self.slot.check_close(t,self.dirty,p)?;self.slot.closed(t)}
    }
    fn send(b:&mut Bridge,id:u64,engine:EngineKind,operation:Operation)->Result<Payload>{
        let r=Request{version:VERSION,session:b.session(),id,engine,operation};
        let out=wire::decode_reply(&wire::exchange(b,&wire::encode_request(&r).unwrap()).unwrap()).unwrap();
        assert_eq!(out.id,id);assert_eq!(out.session,b.session());out.result
    }
    fn document(p:Payload)->Document{match p{Payload::Document(d)=>d,_=>panic!("expected document")}}
    #[test]
    fn routing_lifecycle_replay_and_grants(){
        let mut b=Bridge::new().unwrap();
        b.attach(Box::new(Fake::new(EngineKind::Photo))).unwrap();
        b.attach(Box::new(Fake::new(EngineKind::Film))).unwrap();
        let p=document(send(&mut b,1,EngineKind::Photo,Operation::Create{title:"Photo".into()}).unwrap());
        let f=document(send(&mut b,2,EngineKind::Film,Operation::Create{title:"Film".into()}).unwrap());
        assert_ne!(p,f);
        assert!(matches!(send(&mut b,2,EngineKind::Photo,Operation::Dirty{document:p}),Err(Fault::Replay)));
        assert!(matches!(send(&mut b,3,EngineKind::Film,Operation::Dirty{document:p}),Err(Fault::StaleDocument)));
        assert!(matches!(send(&mut b,4,EngineKind::Photo,Operation::Command{document:p,id:"file.close".into(),params:"{}".into()}),Err(Fault::Unsupported)));
        send(&mut b,5,EngineKind::Photo,Operation::Command{document:p,id:"edit".into(),params:"{}".into()}).unwrap();
        assert!(matches!(send(&mut b,6,EngineKind::Film,Operation::Dirty{document:f}),Ok(Payload::Dirty(false))));
        assert!(matches!(send(&mut b,7,EngineKind::Photo,Operation::Close{document:p,policy:ClosePolicy::RefuseDirty}),Err(Fault::DirtyDocument)));
        assert_eq!(b.detach(EngineKind::Photo),Err(Fault::Busy));
        let g=b.grant(EngineKind::Photo,FilePurpose::SaveNew,std::env::temp_dir().join("proof")).unwrap();
        assert!(matches!(send(&mut b,8,EngineKind::Film,Operation::SaveNew{document:f,grant:g}),Err(Fault::InvalidGrant)));
        send(&mut b,9,EngineKind::Photo,Operation::SaveNew{document:p,grant:g}).unwrap();
        assert!(matches!(send(&mut b,10,EngineKind::Photo,Operation::SaveNew{document:p,grant:g}),Err(Fault::InvalidGrant)));
        send(&mut b,11,EngineKind::Photo,Operation::Close{document:p,policy:ClosePolicy::RefuseDirty}).unwrap();
        let n=document(send(&mut b,12,EngineKind::Photo,Operation::Create{title:"New".into()}).unwrap());
        assert_ne!(n,p);assert!(matches!(send(&mut b,13,EngineKind::Photo,Operation::Preview{document:p}),Err(Fault::StaleDocument)));
        send(&mut b,14,EngineKind::Photo,Operation::Close{document:n,policy:ClosePolicy::Discard}).unwrap();
        b.detach(EngineKind::Photo).unwrap();
        assert!(matches!(send(&mut b,15,EngineKind::Photo,Operation::Discover),Err(Fault::EngineUnavailable)));
    }
    #[test]
    fn wrong_version_and_session_do_not_consume_request(){
        let mut b=Bridge::new().unwrap();let s=b.session();
        let mut r=Request{version:VERSION+1,session:s,id:1,engine:EngineKind::Pdf,operation:Operation::Discover};
        assert!(matches!(b.dispatch(r.clone()).result,Err(Fault::Version)));
        r.version=VERSION;r.session=s+1;
        assert!(matches!(b.dispatch(r.clone()).result,Err(Fault::WrongSession)));
        r.session=s;
        assert!(matches!(b.dispatch(r).result,Err(Fault::EngineUnavailable)));
    }
}
