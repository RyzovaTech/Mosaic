//! Saved-output publication and copy-only checkpoint history.
//! No renderer, native editor mutation, arbitrary path discovery or overwrite.
//! All paths come from a trusted host-selected stable directory or package.
use crate::{Workspace,project_package::{Package,Availability},universal_project::{UniversalProject,NodeId,NodeKind,AssetKind},file_admission::{SelectedFile,PickPurpose},save_publication::{publish_new,Publication}};
use std::{fs::{self,File},io::{self,Read},path::{Path,PathBuf}};
const MAX_HISTORY:usize=16;
const MAX_PNG:u64=128*1024*1024;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Readiness{Ready,MissingOrUnsafe,StaleDependency,BusyOrUnknown,Unsupported}
pub fn readiness(graph:&UniversalProject,complete:bool,busy_or_unknown:bool)->Readiness{
    if busy_or_unknown{return Readiness::BusyOrUnknown;}
    if !complete{return Readiness::MissingOrUnsafe;}
    if !graph.stale_documents().is_empty(){return Readiness::StaleDependency;}
    Readiness::Ready
}
pub fn package_readiness(p:&Package)->Readiness{
    readiness(p.project(),p.project().nodes().all(|n|p.availability(n.id())==Availability::Present),false)
}
pub fn native_frame_readiness(graph:&UniversalProject,target:NodeId,present:bool,busy_or_unknown:bool)->Readiness{
    if !matches!(graph.node(target).map(|n|n.kind()),Some(NodeKind::Document(Workspace::Film))){return Readiness::Unsupported;}
    readiness(graph,present,busy_or_unknown)
}
fn invalid(message:&str)->io::Error{io::Error::other(message)}
fn require_ready(value:Readiness)->io::Result<()>{
    if value!=Readiness::Ready{return Err(invalid(&format!("output blocked: {value:?}")));}
    Ok(())
}
/// PNG signature is a minimal format guard, not an independent image decoder.
/// Native adapter provenance and decoded-pixel acceptance are separate gates.
pub fn publish_saved_png(source:&Path,dest:&Path,workspace:Workspace)->io::Result<()>{
    let m=fs::symlink_metadata(source)?;
    if !m.file_type().is_file()||m.len()<8||m.len()>MAX_PNG{return Err(invalid("invalid saved PNG payload"));}
    let mut signature=[0u8;8];File::open(source)?.read_exact(&mut signature)?;
    if signature!=*b"\x89PNG\r\n\x1a\n"||dest.extension().and_then(|x|x.to_str())!=Some("png"){return Err(invalid("PNG required"));}
    let selection=SelectedFile::from_picker(workspace,PickPurpose::SaveNew,dest.to_path_buf())?;
    match publish_new(workspace,selection,source,MAX_PNG).map_err(|e|invalid(&format!("{e:?}")))?{
        Publication::Published(_)=>Ok(()),
        Publication::PublishedDurabilityUnknown(_)=>Err(invalid("published but durability unknown; do not retry blindly")),
    }
}
pub fn publish_package_png(p:&Package,id:NodeId,dest:&Path)->io::Result<()>{
    require_ready(package_readiness(p))?;
    if !matches!(p.project().node(id).map(|n|n.kind()),Some(NodeKind::Asset(AssetKind::Raster))){return Err(invalid("only existing raster PNG output supported"));}
    publish_saved_png(&p.saved_payload(id)?,dest,Workspace::Photo)
}
#[derive(Clone,Debug)]
pub struct Revision{pub number:u64,pub project:u128,pub epoch:u64,path:PathBuf}
#[derive(Default)]
pub struct History{next:u64,entries:Vec<Revision>}
impl History{
    pub fn entries(&self)->&[Revision]{&self.entries}
    /// Captures saved payloads and graph metadata, not unsaved native sessions.
    /// Failure never overwrites a checkpoint or appends a successful receipt.
    pub fn capture(&mut self,p:&Package,root:&Path)->io::Result<u64>{
        require_ready(package_readiness(p))?;
        if self.entries.len()>=MAX_HISTORY{return Err(invalid("checkpoint session limit"));}
        let number=self.next.checked_add(1).ok_or_else(||invalid("revision exhausted"))?;
        let path=root.join(format!("checkpoint-{number}"));
        let copy=p.copy_portable(&path)?;
        if copy.project()!=p.project(){return Err(invalid("checkpoint graph mismatch"));}
        self.next=number;self.entries.push(Revision{number,project:p.project().id(),epoch:p.project().epoch(),path});Ok(number)
    }
    /// A restoration is a separately created package. No running session is
    /// rebound and no current package is overwritten. History remains unchanged.
    pub fn restore_copy(&self,project:u128,number:u64,dest:&Path)->io::Result<Package>{
        let rev=self.entries.iter().find(|v|v.project==project&&v.number==number).ok_or_else(||invalid("unknown checkpoint"))?;
        let snapshot=Package::open(&rev.path)?;
        if snapshot.project().id()!=rev.project||snapshot.project().epoch()!=rev.epoch{return Err(invalid("checkpoint identity changed"));}
        require_ready(package_readiness(&snapshot))?;
        snapshot.copy_portable(dest)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{project_package::Entry,universal_project::Representation};
    use std::sync::atomic::{AtomicU64,Ordering};
    static NEXT:AtomicU64=AtomicU64::new(0);
    struct Temp(PathBuf);
    impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fn root()->Temp{let p=std::env::temp_dir().join(format!("mosaic-m8-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));fs::create_dir(&p).unwrap();Temp(p)}
    #[test]fn stale_graph_and_unknown_block_output(){
        let mut p=UniversalProject::new(1,"Project").unwrap();
        let s=p.register(NodeKind::Document(Workspace::Photo),"Photo","photo.pcraft").unwrap();
        let t=p.register(NodeKind::Document(Workspace::Film),"Film","film.fcproj").unwrap();
        p.link_live(s,t,Representation::Png).unwrap();
        assert_eq!(native_frame_readiness(&p,t,true,false),Readiness::StaleDependency);
        let plan=p.ready_updates().remove(0);p.acknowledge_refresh(&plan).unwrap();
        assert_eq!(native_frame_readiness(&p,t,true,false),Readiness::Ready);
        assert_eq!(native_frame_readiness(&p,t,false,false),Readiness::MissingOrUnsafe);
        assert_eq!(native_frame_readiness(&p,t,true,true),Readiness::BusyOrUnknown);
        p.record_commit(s,1).unwrap();assert_eq!(native_frame_readiness(&p,t,true,false),Readiness::StaleDependency);
    }
    #[test]fn checkpoint_restore_preserves_source_and_blocks_missing(){
        let r=root();let input=r.0.join("source.png");
        fs::write(&input,b"\x89PNG\r\n\x1a\nfixture").unwrap();
        let p=Package::create(&r.0.join("project"),1,"Project",&[Entry{kind:NodeKind::Asset(AssetKind::Raster),title:"Image".into(),relative:"assets/image.png".into(),source:input}],None).unwrap();
        let mut h=History::default();let id=p.assets(None)[0];
        assert_eq!(h.capture(&p,&r.0).unwrap(),1);
        let dest=r.0.join("restore");let restored=h.restore_copy(1,1,&dest).unwrap();
        assert_eq!(p.project(),restored.project());
        assert_eq!(fs::read(p.saved_payload(id).unwrap()).unwrap(),fs::read(restored.saved_payload(id).unwrap()).unwrap());
        assert!(h.restore_copy(1,1,&dest).is_err());assert!(h.restore_copy(2,1,&r.0.join("other")).is_err());
        let output=r.0.join("out.png");publish_package_png(&p,id,&output).unwrap();
        assert!(publish_package_png(&p,id,&output).is_err());
        fs::remove_file(p.saved_payload(id).unwrap()).unwrap();
        assert!(h.capture(&p,&r.0).is_err());assert_eq!(h.entries().len(),1);
        assert!(!r.0.join("checkpoint-2").exists());
        assert!(h.restore_copy(1,1,&r.0.join("recovered")).is_ok());
    }
}
