//! Universal Project v1 metadata and Live Linking dependency scheduler.
//! Local-first, independent of editor and transport. All IDs are project-scoped.
//! A path is package metadata, never permission to access a filesystem object.
//! Native adapters must admit files and acknowledge actual committed content.
use crate::Workspace;
use std::{collections::{BTreeMap,BTreeSet,VecDeque},fs::{File,OpenOptions},io::{self,Read,Write},path::Path};

pub const MAX_NODES:usize=1024;
pub const MAX_LINKS:usize=4096;
pub const MAX_BYTES:usize=2*1024*1024;
const MAGIC:&str="MOSAIC_PROJECT\t1";

#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord,Hash)]
pub struct NodeId(u64);
impl NodeId{pub fn value(self)->u64{self.0}}
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord,Hash)]
pub struct LinkId(u64);
impl LinkId{pub fn value(self)->u64{self.0}}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum AssetKind{Raster,Vector,Audio,Video,Pdf,Other}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum NodeKind{Document(Workspace),Asset(AssetKind)}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Representation{Png,Svg,Wav,Mp4,Pdf}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum LinkMode{Live,Snapshot}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Node{
    id:NodeId,kind:NodeKind,title:String,path:String,revision:u64,
}
impl Node{
    pub fn id(&self)->NodeId{self.id}
    pub fn kind(&self)->NodeKind{self.kind}
    pub fn title(&self)->&str{&self.title}
    pub fn path(&self)->&str{&self.path}
    pub fn revision(&self)->u64{self.revision}
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Link{
    id:LinkId,source:NodeId,target:NodeId,mode:LinkMode,format:Representation,applied:u64,
}
impl Link{
    pub fn id(&self)->LinkId{self.id}
    pub fn source(&self)->NodeId{self.source}
    pub fn target(&self)->NodeId{self.target}
    pub fn mode(&self)->LinkMode{self.mode}
    pub fn representation(&self)->Representation{self.format}
    /// Last acknowledged source revision; zero means a new live link awaits import.
    pub fn applied_revision(&self)->u64{self.applied}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Fault{Invalid,TooLarge,Duplicate,Missing,WrongTarget,Cycle,InUse,Stale,Blocked,Exhausted}
pub type Result<T>=std::result::Result<T,Fault>;

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct InputRevision{pub link:LinkId,pub source:NodeId,pub revision:u64,pub representation:Representation}
/// Host-local plan for one destination. It is not an authentication token.
/// The whole batch must be applied and committed by the authoritative native session.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct RefreshPlan{
    project:u128,epoch:u64,target:NodeId,target_revision:u64,inputs:Vec<InputRevision>,
}
impl RefreshPlan{
    pub fn project_id(&self)->u128{self.project}
    pub fn target(&self)->NodeId{self.target}
    pub fn target_revision(&self)->u64{self.target_revision}
    pub fn inputs(&self)->&[InputRevision]{&self.inputs}
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct UniversalProject{
    id:u128,title:String,epoch:u64,next_id:u64,active:Option<NodeId>,
    nodes:BTreeMap<NodeId,Node>,links:BTreeMap<LinkId,Link>,
}
fn title_ok(s:&str)->bool{!s.trim().is_empty()&&s.chars().count()<=120&&!s.chars().any(char::is_control)}
// Conservative cross-platform package paths. Actual native filesystem admission,
// symlink/hardlink protection and file ownership are separate host responsibilities.
fn path_ok(s:&str)->bool{
    if s.is_empty()||s.len()>240{return false;}
    s.split('/').all(|p|{
        if p.is_empty()||p.len()>100||p=="."||p==".."||p.ends_with('.')||p.ends_with(' '){return false;}
        if !p.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.'|b' ')){return false;}
        let stem=p.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
        !matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL")&&
            !(stem.len()==4&&(stem.starts_with("COM")||stem.starts_with("LPT"))&&matches!(stem.as_bytes()[3],b'0'..=b'9'))
    })
}
fn paths_conflict(a:&str,b:&str)->bool{
    let a=a.to_ascii_lowercase();let b=b.to_ascii_lowercase();
    a==b||a.strip_prefix(&b).is_some_and(|x|x.starts_with('/'))||b.strip_prefix(&a).is_some_and(|x|x.starts_with('/'))
}
fn kind_name(k:NodeKind)->&'static str{match k{
    NodeKind::Document(w)=>match w{Workspace::Photo=>"photo",Workspace::Vector=>"vector",Workspace::Film=>"film",Workspace::Effects=>"effects",Workspace::Light=>"light",Workspace::Design=>"design",Workspace::Pdf=>"pdf"},
    NodeKind::Asset(a)=>match a{AssetKind::Raster=>"asset-raster",AssetKind::Vector=>"asset-vector",AssetKind::Audio=>"asset-audio",AssetKind::Video=>"asset-video",AssetKind::Pdf=>"asset-pdf",AssetKind::Other=>"asset-other"},
}}
fn parse_kind(s:&str)->Result<NodeKind>{
    for w in Workspace::ALL{let k=NodeKind::Document(w);if kind_name(k)==s{return Ok(k);}}
    for a in [AssetKind::Raster,AssetKind::Vector,AssetKind::Audio,AssetKind::Video,AssetKind::Pdf,AssetKind::Other]{let k=NodeKind::Asset(a);if kind_name(k)==s{return Ok(k);}}
    Err(Fault::Invalid)
}
fn format_name(f:Representation)->&'static str{match f{Representation::Png=>"png",Representation::Svg=>"svg",Representation::Wav=>"wav",Representation::Mp4=>"mp4",Representation::Pdf=>"pdf"}}
fn parse_format(s:&str)->Result<Representation>{[Representation::Png,Representation::Svg,Representation::Wav,Representation::Mp4,Representation::Pdf].into_iter().find(|f|format_name(*f)==s).ok_or(Fault::Invalid)}
fn representation_ok(k:NodeKind,f:Representation)->bool{
    match k{
        NodeKind::Document(_)=>true, // A native adapter must negotiate actual export/import capability.
        NodeKind::Asset(a)=>matches!((a,f),(AssetKind::Raster,Representation::Png)|(AssetKind::Vector,Representation::Svg)|(AssetKind::Audio,Representation::Wav)|(AssetKind::Video,Representation::Mp4)|(AssetKind::Pdf,Representation::Pdf)),
    }
}
impl UniversalProject{
    /// The host supplies a unique nonzero project identity (e.g. OS-generated UUID).
    /// The core does not generate identities or communicate externally.
    pub fn new(id:u128,title:&str)->Result<Self>{
        if id==0||!title_ok(title){return Err(Fault::Invalid);}
        Ok(Self{id,title:title.into(),epoch:1,next_id:1,active:None,nodes:BTreeMap::new(),links:BTreeMap::new()})
    }
    pub fn id(&self)->u128{self.id}
    pub fn title(&self)->&str{&self.title}
    pub fn epoch(&self)->u64{self.epoch}
    pub fn active(&self)->Option<NodeId>{self.active}
    pub fn nodes(&self)->impl Iterator<Item=&Node>{self.nodes.values()}
    pub fn links(&self)->impl Iterator<Item=&Link>{self.links.values()}
    pub fn node(&self,id:NodeId)->Option<&Node>{self.nodes.get(&id)}
    pub fn link(&self,id:LinkId)->Option<&Link>{self.links.get(&id)}
    fn next_epoch(&self)->Result<u64>{self.epoch.checked_add(1).ok_or(Fault::Exhausted)}
    fn allocate(&self)->Result<(u64,u64,u64)>{Ok((self.next_id,self.next_id.checked_add(1).ok_or(Fault::Exhausted)?,self.next_epoch()?))}
    fn check_path(&self,path:&str,exclude:Option<NodeId>)->Result<()>{
        if !path_ok(path){return Err(Fault::Invalid);}
        if self.nodes.values().any(|n|Some(n.id)!=exclude&&paths_conflict(&n.path,path)){return Err(Fault::Duplicate);}
        Ok(())
    }
    /// Register an already-admitted, saved document or asset. Revision 1 is the
    /// host's initial committed content; no bytes are read or copied here.
    pub fn register(&mut self,kind:NodeKind,title:&str,path:&str)->Result<NodeId>{
        if self.nodes.len()>=MAX_NODES{return Err(Fault::TooLarge);}
        if !title_ok(title){return Err(Fault::Invalid);}
        self.check_path(path,None)?;
        let (id,next,epoch)=self.allocate()?;let id=NodeId(id);
        self.nodes.insert(id,Node{id,kind,title:title.into(),path:path.into(),revision:1});
        self.next_id=next;self.epoch=epoch;Ok(id)
    }
    /// Metadata-only move/rename after the host has safely moved the file.
    pub fn relocate(&mut self,id:NodeId,title:&str,path:&str)->Result<()>{
        if !self.nodes.contains_key(&id){return Err(Fault::Missing);}
        if !title_ok(title){return Err(Fault::Invalid);}
        self.check_path(path,Some(id))?;let epoch=self.next_epoch()?;
        let n=self.nodes.get_mut(&id).ok_or(Fault::Missing)?;
        n.title=title.into();n.path=path.into();self.epoch=epoch;Ok(())
    }
    pub fn select(&mut self,id:Option<NodeId>)->Result<()>{
        if let Some(id)=id{
            match self.nodes.get(&id).ok_or(Fault::Missing)?.kind{NodeKind::Document(_)=>{},_=>return Err(Fault::WrongTarget)}
        }
        if self.active!=id{self.epoch=self.next_epoch()?;self.active=id;}Ok(())
    }
    pub fn search(&self,query:&str)->Vec<NodeId>{
        let q=query.trim().to_lowercase();
        self.nodes.values().filter(|n|n.title.to_lowercase().contains(&q)||n.path.to_lowercase().contains(&q)).map(|n|n.id).collect()
    }
    /// Removal never deletes native content and never silently breaks a link.
    pub fn remove(&mut self,id:NodeId)->Result<()>{
        if !self.nodes.contains_key(&id){return Err(Fault::Missing);}
        if self.links.values().any(|l|l.source==id||l.target==id){return Err(Fault::InUse);}
        let epoch=self.next_epoch()?;self.nodes.remove(&id);
        if self.active==Some(id){self.active=None;}self.epoch=epoch;Ok(())
    }
    /// Acknowledge a real committed native edit or admitted asset revision.
    /// Expected revision prevents old editor notifications from advancing state.
    pub fn record_commit(&mut self,id:NodeId,expected:u64)->Result<u64>{
        let n=self.nodes.get(&id).ok_or(Fault::Missing)?;
        if n.revision!=expected{return Err(Fault::Stale);}
        let revision=expected.checked_add(1).ok_or(Fault::Exhausted)?;
        let epoch=self.next_epoch()?;
        self.nodes.get_mut(&id).unwrap().revision=revision;self.epoch=epoch;Ok(revision)
    }
    fn reachable(&self,from:NodeId,to:NodeId)->bool{
        let mut seen=BTreeSet::new();let mut todo=vec![from];
        while let Some(id)=todo.pop(){
            if id==to{return true;}if !seen.insert(id){continue;}
            todo.extend(self.links.values().filter(|l|l.source==id).map(|l|l.target));
        }false
    }
    /// Creates a pending live import. The adapter must validate representation support.
    pub fn link_live(&mut self,source:NodeId,target:NodeId,format:Representation)->Result<LinkId>{
        self.add_link(source,target,format,LinkMode::Live,0)
    }
    /// Record a snapshot only AFTER the host has durably imported and retained the
    /// exact source revision. The core does not retain the exported snapshot bytes.
    pub fn record_snapshot(&mut self,source:NodeId,target:NodeId,format:Representation,revision:u64)->Result<LinkId>{
        if self.nodes.get(&source).ok_or(Fault::Missing)?.revision!=revision{return Err(Fault::Stale);}
        self.add_link(source,target,format,LinkMode::Snapshot,revision)
    }
    fn add_link(&mut self,source:NodeId,target:NodeId,format:Representation,mode:LinkMode,applied:u64)->Result<LinkId>{
        if self.links.len()>=MAX_LINKS{return Err(Fault::TooLarge);}
        let s=self.nodes.get(&source).ok_or(Fault::Missing)?;
        let t=self.nodes.get(&target).ok_or(Fault::Missing)?;
        if !matches!(t.kind,NodeKind::Document(_)){return Err(Fault::WrongTarget);}
        if !representation_ok(s.kind,format){return Err(Fault::Invalid);}
        if self.links.values().any(|l|l.source==source&&l.target==target&&l.format==format){return Err(Fault::Duplicate);}
        if self.reachable(target,source){return Err(Fault::Cycle);}
        let (id,next,epoch)=self.allocate()?;let id=LinkId(id);
        self.links.insert(id,Link{id,source,target,mode,format,applied});
        self.next_id=next;self.epoch=epoch;Ok(id)
    }
    /// Freeze the last acknowledged destination content, not an unapplied source
    /// revision. Caller must retain its representation and native target bytes.
    pub fn freeze_link(&mut self,id:LinkId)->Result<()>{
        let l=self.links.get(&id).ok_or(Fault::Missing)?;
        if l.mode==LinkMode::Snapshot{return Ok(());}
        if l.applied==0{return Err(Fault::Blocked);}
        let epoch=self.next_epoch()?;
        self.links.get_mut(&id).unwrap().mode=LinkMode::Snapshot;self.epoch=epoch;Ok(())
    }
    pub fn unlink(&mut self,id:LinkId)->Result<()>{
        if !self.links.contains_key(&id){return Err(Fault::Missing);}
        let epoch=self.next_epoch()?;self.links.remove(&id);self.epoch=epoch;Ok(())
    }
    /// All transitively stale document IDs, including blocked downstream targets.
    /// Snapshot edges never propagate source changes.
    pub fn stale_documents(&self)->BTreeSet<NodeId>{
        let mut stale=BTreeSet::new();let mut queue=VecDeque::new();
        for l in self.links.values().filter(|l|l.mode==LinkMode::Live){
            if l.applied!=self.nodes[&l.source].revision&&stale.insert(l.target){queue.push_back(l.target);}
        }
        while let Some(s)=queue.pop_front(){
            for l in self.links.values().filter(|l|l.mode==LinkMode::Live&&l.source==s){
                if stale.insert(l.target){queue.push_back(l.target);}
            }
        }stale
    }
    pub fn export_ready(&self,id:NodeId)->Result<bool>{
        let n=self.nodes.get(&id).ok_or(Fault::Missing)?;
        if !matches!(n.kind,NodeKind::Document(_)){return Err(Fault::WrongTarget);}
        Ok(!self.stale_documents().contains(&id))
    }
    /// Ready frontier, deterministic target order. Recompute after each acknowledgment.
    /// A downstream document waits until its upstream live dependencies are committed.
    pub fn ready_updates(&self)->Vec<RefreshPlan>{
        let stale=self.stale_documents();
        stale.iter().filter_map(|&target|{
            let incoming:Vec<_>=self.links.values().filter(|l|l.mode==LinkMode::Live&&l.target==target).collect();
            if incoming.iter().any(|l|stale.contains(&l.source)){return None;}
            let inputs:Vec<_>=incoming.into_iter().filter(|l|l.applied!=self.nodes[&l.source].revision)
                .map(|l|InputRevision{link:l.id,source:l.source,revision:self.nodes[&l.source].revision,representation:l.format}).collect();
            if inputs.is_empty(){return None;}
            Some(RefreshPlan{project:self.id,epoch:self.epoch,target,target_revision:self.nodes[&target].revision,inputs})
        }).collect()
    }
    /// Check again before applying to native content. This does not reserve the graph;
    /// the future coordinator must serialize admission, native mutation and commit.
    pub fn validate_refresh(&self,plan:&RefreshPlan)->Result<()>{
        if plan.project!=self.id||plan.epoch!=self.epoch{return Err(Fault::Stale);}
        if self.ready_updates().iter().any(|p|p==plan){Ok(())}else{Err(Fault::Blocked)}
    }
    /// Call only after the real target has committed the entire exact input batch.
    /// Acknowledgment advances its revision so transitive links can refresh.
    /// Failed imports must not call this method. A late acknowledgment is rejected.
    pub fn acknowledge_refresh(&mut self,plan:&RefreshPlan)->Result<u64>{
        self.validate_refresh(plan)?;
        let revision=plan.target_revision.checked_add(1).ok_or(Fault::Exhausted)?;
        let epoch=self.next_epoch()?;
        for input in &plan.inputs{self.links.get_mut(&input.link).unwrap().applied=input.revision;}
        self.nodes.get_mut(&plan.target).unwrap().revision=revision;
        self.epoch=epoch;Ok(revision)
    }
    /// Stable, bounded v1 manifest. It records graph metadata, not native content.
    pub fn encode(&self)->Result<Vec<u8>>{
        let mut s=format!("{MAGIC}\nproject\t{:032x}\t{}\t{}\t{}\nactive\t{}\n",self.id,self.epoch,self.next_id,self.title,self.active.map_or(0,|n|n.0));
        for n in self.nodes.values(){
            s.push_str(&format!("node\t{}\t{}\t{}\t{}\t{}\n",n.id.0,kind_name(n.kind),n.revision,n.path,n.title));
        }
        for l in self.links.values(){
            s.push_str(&format!("link\t{}\t{}\t{}\t{}\t{}\t{}\n",l.id.0,l.source.0,l.target.0,if l.mode==LinkMode::Live{"live"}else{"snapshot"},format_name(l.format),l.applied));
        }
        s.push_str(&format!("end\t{}\t{}\n",self.nodes.len(),self.links.len()));
        if s.len()>MAX_BYTES{return Err(Fault::TooLarge);}Ok(s.into_bytes())
    }
    pub fn decode(bytes:&[u8])->Result<Self>{
        if bytes.len()>MAX_BYTES{return Err(Fault::TooLarge);}
        let s=std::str::from_utf8(bytes).map_err(|_|Fault::Invalid)?;
        if !s.ends_with('\n')||s.contains('\r'){return Err(Fault::Invalid);}
        let mut rows=s.lines();if rows.next()!=Some(MAGIC){return Err(Fault::Invalid);}
        let header:Vec<_>=rows.next().ok_or(Fault::Invalid)?.split('\t').collect();
        if header.len()!=5||header[0]!="project"||header[1].len()!=32{return Err(Fault::Invalid);}
        let id=u128::from_str_radix(header[1],16).map_err(|_|Fault::Invalid)?;
        let mut p=Self::new(id,header[4])?;
        fn number(s:&str)->Result<u64>{s.parse().map_err(|_|Fault::Invalid)}
        p.epoch=number(header[2])?;p.next_id=number(header[3])?;
        if p.epoch==0||p.next_id==0{return Err(Fault::Invalid);}
        let active=number(rows.next().and_then(|l|l.strip_prefix("active\t")).ok_or(Fault::Invalid)?)?;
        let mut ids=BTreeSet::new();let mut saw_link=false;
        loop{
            let row=rows.next().ok_or(Fault::Invalid)?;
            let f:Vec<_>=row.split('\t').collect();
            match f.first().copied(){
                Some("node") if f.len()==6&&!saw_link=>{
                    if p.nodes.len()>=MAX_NODES{return Err(Fault::TooLarge);}
                    let id=number(f[1])?;let kind=parse_kind(f[2])?;let revision=number(f[3])?;
                    if id==0||id>=p.next_id||revision==0||!title_ok(f[5]){return Err(Fault::Invalid);}
                    if !ids.insert(id){return Err(Fault::Duplicate);}
                    p.check_path(f[4],None)?;
                    let id=NodeId(id);p.nodes.insert(id,Node{id,kind,title:f[5].into(),path:f[4].into(),revision});
                }
                Some("link") if f.len()==7=>{
                    saw_link=true;if p.links.len()>=MAX_LINKS{return Err(Fault::TooLarge);}
                    let id=number(f[1])?;let source=NodeId(number(f[2])?);let target=NodeId(number(f[3])?);
                    let mode=match f[4]{"live"=>LinkMode::Live,"snapshot"=>LinkMode::Snapshot,_=>return Err(Fault::Invalid)};
                    let format=parse_format(f[5])?;let applied=number(f[6])?;
                    if id==0||id>=p.next_id||!ids.insert(id){return Err(Fault::Invalid);}
                    let sn=p.nodes.get(&source).ok_or(Fault::Missing)?;
                    let tn=p.nodes.get(&target).ok_or(Fault::Missing)?;
                    if !matches!(tn.kind,NodeKind::Document(_)){return Err(Fault::WrongTarget);}
                    if !representation_ok(sn.kind,format)||applied>sn.revision||(mode==LinkMode::Snapshot&&applied==0){return Err(Fault::Invalid);}
                    if p.links.values().any(|l|l.source==source&&l.target==target&&l.format==format){return Err(Fault::Duplicate);}
                    if p.reachable(target,source){return Err(Fault::Cycle);}
                    let id=LinkId(id);p.links.insert(id,Link{id,source,target,mode,format,applied});
                }
                Some("end") if f.len()==3=>{
                    if number(f[1])?!=p.nodes.len() as u64||number(f[2])?!=p.links.len() as u64||rows.next().is_some(){return Err(Fault::Invalid);}
                    break;
                }
                _=>return Err(Fault::Invalid),
            }
        }
        if active!=0{
            let id=NodeId(active);
            if !matches!(p.nodes.get(&id).ok_or(Fault::Missing)?.kind,NodeKind::Document(_)){return Err(Fault::WrongTarget);}
            p.active=Some(id);
        }
        Ok(p)
    }
    /// Write a new immutable checkpoint. Does not overwrite an existing file.
    /// Same-directory hard-link publication fails closed on unsupported filesystems.
    /// Caller chooses a trusted destination; no permission is inferred from metadata.
    pub fn write_checkpoint(&self,path:&Path)->io::Result<()>{
        let bytes=self.encode().map_err(|e|io::Error::new(io::ErrorKind::InvalidData,format!("{e:?}")))?;
        let mut name=path.file_name().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"missing filename"))?.to_os_string();
        name.push(format!(".{}.tmp",std::process::id()));let tmp=path.with_file_name(name);
        let mut file=OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        let result=(||{file.write_all(&bytes)?;file.sync_all()?;drop(file);std::fs::hard_link(&tmp,path)?;Ok::<(),io::Error>(())})();
        let _=std::fs::remove_file(&tmp);result?;
        #[cfg(unix)]
        File::open(path.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new(".")))?.sync_all()?;
        Ok(())
    }
    pub fn read_checkpoint(path:&Path)->io::Result<Self>{
        let mut bytes=Vec::new();File::open(path)?.take((MAX_BYTES+1) as u64).read_to_end(&mut bytes)?;
        Self::decode(&bytes).map_err(|e|io::Error::new(io::ErrorKind::InvalidData,format!("{e:?}")))
    }
}
