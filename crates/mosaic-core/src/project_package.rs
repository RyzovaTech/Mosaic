//! Local, immutable Universal Project package snapshots.
//! Caller must explicitly admit stable trusted source/destination directories.
//! Manifest paths are metadata, not authority. No automatic external media
//! lookup, symlink traversal, overwrite, or network access. This is not a
//! sandbox against a concurrent hostile filesystem. Native format validation,
//! linked media rebasing, and arbitrary LightCraft library migration are separate.
use crate::{Workspace,universal_project::{UniversalProject,NodeId,NodeKind,AssetKind}};
use std::{fs::{self,File,OpenOptions},io::{self,Read,Write},path::{Path,PathBuf}};

pub const MANIFEST:&str="project.mosaic";
const MAX_FILE:u64=128*1024*1024;
const MAX_TOTAL:u64=512*1024*1024;
const CATALOG_FILES:[&str;2]=["catalog.snap","catalog.log"];
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Availability{Present,Missing,Unsafe}
#[derive(Debug)]
pub struct Entry{
    pub kind:NodeKind,pub title:String,pub relative:String,pub source:PathBuf,
}
#[derive(Debug)]
pub struct Package{root:PathBuf,project:UniversalProject}
fn invalid(message:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,message)}
fn graph_error(e:crate::universal_project::Fault)->io::Error{invalid(&format!("{e:?}"))}
fn regular(path:&Path)->io::Result<fs::Metadata>{
    let m=fs::symlink_metadata(path)?;
    if !m.file_type().is_file(){return Err(invalid("regular file required"));}
    #[cfg(unix)]{
        use std::os::unix::fs::MetadataExt;
        if m.nlink()!=1{return Err(invalid("hardlinked payload refused"));}
    }
    if m.len()>MAX_FILE{return Err(invalid("payload exceeds size limit"));}
    Ok(m)
}
fn dir(path:&Path)->io::Result<()>{
    if !fs::symlink_metadata(path)?.file_type().is_dir(){return Err(invalid("real directory required"));}
    Ok(())
}
fn private_dir(path:&Path)->io::Result<()>{
    let mut b=fs::DirBuilder::new();
    #[cfg(unix)]{use std::os::unix::fs::DirBuilderExt;b.mode(0o700);}
    b.create(path)
}
fn sync_dir(path:&Path)->io::Result<()>{
    #[cfg(unix)]{File::open(path)?.sync_all()?;}
    #[cfg(not(unix))]{let _=path;}
    Ok(())
}
/// Validate the existing graph's portable name grammar AND the package layout.
fn layout(kind:NodeKind,rel:&str)->bool{
    let parts:Vec<_>=rel.split('/').collect();
    if parts.len()!=3&&parts.len()!=2{return false;}
    match kind{
        NodeKind::Asset(_)=>parts.len()==2&&parts[0]=="assets",
        NodeKind::Document(w)=>{
            let (folder,ext)=match w{
                Workspace::Photo=>("photo","pcraft"),Workspace::Vector=>("vector","vectorcraft"),
                Workspace::Film=>("film","fcproj"),Workspace::Effects=>("effects","ecproj"),
                Workspace::Light=>("light",""),Workspace::Design=>("design","designcraft"),
                Workspace::Pdf=>("pdf","pdf"),
            };
            parts.len()==3&&parts[0]=="documents"&&parts[1]==folder&&
                if w==Workspace::Light{parts[2]=="catalog"}else{Path::new(parts[2]).extension().and_then(|e|e.to_str())==Some(ext)}
        }
    }
}
fn make_parents(root:&Path,relative:&str)->io::Result<PathBuf>{
    let target=root.join(relative);
    let parent=target.parent().ok_or_else(||invalid("missing payload parent"))?;
    let mut current=root.to_path_buf();
    for segment in parent.strip_prefix(root).map_err(|_|invalid("outside package"))?.components(){
        current.push(segment);
        match private_dir(&current){
            Ok(())=>{},Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>dir(&current)?,Err(e)=>return Err(e),
        }
    }
    Ok(target)
}
fn checked_path(root:&Path,relative:&str)->io::Result<PathBuf>{
    let p=root.join(relative);let parent=p.parent().ok_or_else(||invalid("missing parent"))?;
    dir(root)?;
    let mut current=root.to_path_buf();
    for c in parent.strip_prefix(root).map_err(|_|invalid("outside package"))?.components(){
        current.push(c);dir(&current)?;
    }
    Ok(p)
}
fn copy_file(source:&Path,target:&Path,total:&mut u64)->io::Result<()>{
    let before=regular(source)?;
    let input=File::open(source)?;
    let opened=input.metadata()?;
    if !opened.is_file()||opened.len()!=before.len(){return Err(invalid("source changed"));}
    #[cfg(unix)]{
        use std::os::unix::fs::MetadataExt;
        if before.ino()!=opened.ino()||before.dev()!=opened.dev()||opened.nlink()!=1{return Err(invalid("source identity changed"));}
    }
    let next=total.checked_add(opened.len()).filter(|v|*v<=MAX_TOTAL).ok_or_else(||invalid("package exceeds size limit"))?;
    let mut options=OpenOptions::new();options.write(true).create_new(true);
    #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;options.mode(0o600);}
    let mut out=options.open(target)?;
    let copied=io::copy(&mut (&input).take(opened.len()+1),&mut out)?;
    let after=input.metadata()?;
    if copied!=opened.len()||after.len()!=opened.len()||after.modified()?!=opened.modified()?{return Err(invalid("source changed during copy"));}
    out.flush()?;out.sync_all()?;drop(out);
    *total=next;sync_dir(target.parent().ok_or_else(||invalid("missing parent"))?)?;
    Ok(())
}
fn catalog_members(source:&Path)->io::Result<Vec<&'static str>>{
    dir(source)?;
    // Only a closed procedural fixture catalog is currently admitted. Never
    // copy locks, preferences, recovery, cached previews or arbitrary folders.
    let mut members=Vec::new();
    for name in CATALOG_FILES{
        match regular(&source.join(name)){
            Ok(_)=>members.push(name),
            Err(e) if e.kind()==io::ErrorKind::NotFound=>{},
            Err(e)=>return Err(e),
        }
    }
    if !members.contains(&"catalog.snap"){return Err(invalid("catalog snapshot missing"));}
    Ok(members)
}
fn payload_size(kind:NodeKind,path:&Path)->io::Result<u64>{
    if kind==NodeKind::Document(Workspace::Light){
        let mut size=0;
        for name in catalog_members(path)?{size+=regular(&path.join(name))?.len();}
        Ok(size)
    }else{Ok(regular(path)?.len())}
}
fn copy_payload(kind:NodeKind,source:&Path,target:&Path,total:&mut u64)->io::Result<()>{
    if kind==NodeKind::Document(Workspace::Light){
        let members=catalog_members(source)?;private_dir(target)?;
        for name in members{copy_file(&source.join(name),&target.join(name),total)?;}
        sync_dir(target)?;sync_dir(target.parent().unwrap())
    }else{copy_file(source,target,total)}
}
impl Package{
    /// Create an immutable, never-overwritten package. Only committed native
    /// files explicitly provided by the host can be registered. An interrupted
    /// construction leaves an incomplete directory without a valid manifest;
    /// never automatically delete a directory supplied by the caller.
    pub fn create(root:&Path,id:u128,title:&str,entries:&[Entry],active:Option<usize>)->io::Result<Self>{
        let mut p=UniversalProject::new(id,title).map_err(graph_error)?;
        let mut ids=Vec::new();
        for e in entries{
            if !layout(e.kind,&e.relative){return Err(invalid("invalid package layout"));}
            ids.push(p.register(e.kind,&e.title,&e.relative).map_err(graph_error)?);
        }
        if let Some(index)=active{p.select(Some(*ids.get(index).ok_or_else(||invalid("invalid active index"))?)).map_err(graph_error)?;}
        let sources=entries.iter().map(|e|e.source.clone()).collect::<Vec<_>>();
        Self::write(root,p,&sources)
    }
    fn write(root:&Path,project:UniversalProject,sources:&[PathBuf])->io::Result<Self>{
        if !root.is_absolute()||root.file_name().is_none(){return Err(invalid("absolute new package path required"));}
        let parent=root.parent().ok_or_else(||invalid("missing parent"))?;
        dir(parent)?;
        let mut size=0u64;
        if project.nodes().count()!=sources.len(){return Err(invalid("source count mismatch"));}
        for (n,source) in project.nodes().zip(sources){
            if !layout(n.kind(),n.path())||!source.is_absolute(){return Err(invalid("invalid source/layout"));}
            size=size.checked_add(payload_size(n.kind(),source)?).filter(|v|*v<=MAX_TOTAL).ok_or_else(||invalid("package exceeds size limit"))?;
        }
        // Validate manifest before creating any destination.
        project.encode().map_err(graph_error)?;
        private_dir(root)?;
        let mut total=0;
        for (n,source) in project.nodes().zip(sources){
            let target=make_parents(root,n.path())?;
            copy_payload(n.kind(),source,&target,&mut total)?;
        }
        // Flush created directory hierarchy before publishing the manifest.
        for n in project.nodes(){
            let mut p=root.join(n.path());
            while let Some(parent)=p.parent(){
                sync_dir(parent)?;
                if parent==root{break;}p=parent.to_path_buf();
            }
        }
        project.write_checkpoint(&root.join(MANIFEST))?;
        sync_dir(root)?;sync_dir(parent)?;
        Self::open(root)
    }
    /// Explicit trusted directory selection; does not open an editor or grant
    /// native path access. Missing payloads are reported, not silently recreated.
    pub fn open(root:&Path)->io::Result<Self>{
        if !root.is_absolute(){return Err(invalid("absolute package path required"));}
        dir(root)?;
        let manifest=root.join(MANIFEST);regular(&manifest)?;
        let project=UniversalProject::read_checkpoint(&manifest)?;
        if project.nodes().any(|n|!layout(n.kind(),n.path())){return Err(invalid("invalid package layout"));}
        Ok(Self{root:root.to_path_buf(),project})
    }
    pub fn project(&self)->&UniversalProject{&self.project}
    pub fn root(&self)->&Path{&self.root}
    pub fn availability(&self,id:NodeId)->Availability{
        let Some(n)=self.project.node(id)else{return Availability::Unsafe;};
        match checked_path(&self.root,n.path()).and_then(|p|payload_size(n.kind(),&p)){
            Ok(_)=>Availability::Present,
            Err(e) if e.kind()==io::ErrorKind::NotFound=>Availability::Missing,
            Err(_)=>Availability::Unsafe,
        }
    }
    /// Resolve one saved payload only within this already admitted package.
    /// This does not authorize a native open or validate its creative format.
    pub fn saved_payload(&self,id:NodeId)->io::Result<PathBuf>{
        let n=self.project.node(id).ok_or_else(||invalid("unknown project node"))?;
        let path=checked_path(&self.root,n.path())?;
        payload_size(n.kind(),&path)?;
        Ok(path)
    }
    /// A missing/unsafe node blocks cloning. Preserve project identity, revisions,
    /// links and active selection; a clone is a snapshot, not a new project fork.
    pub fn copy_portable(&self,destination:&Path)->io::Result<Self>{
        let mut sources=Vec::new();
        for n in self.project.nodes(){
            if self.availability(n.id())!=Availability::Present{return Err(invalid("missing or unsafe project payload"));}
            sources.push(checked_path(&self.root,n.path())?);
        }
        Self::write(destination,self.project.clone(),&sources)
    }
    pub fn documents(&self,w:Workspace)->Vec<NodeId>{self.project.nodes().filter(|n|n.kind()==NodeKind::Document(w)).map(|n|n.id()).collect()}
    pub fn assets(&self,kind:Option<AssetKind>)->Vec<NodeId>{self.project.nodes().filter(|n|matches!(n.kind(),NodeKind::Asset(k) if kind.is_none_or(|v|v==k))).map(|n|n.id()).collect()}
}
/// Explicit standalone vs project mode; no project is required to use an engine.
#[derive(Debug,Default)]
pub enum ProjectMode{#[default]Standalone,Project(Package)}
#[cfg(test)]
mod tests{
    use super::*;
    use std::sync::atomic::{AtomicU64,Ordering};
    static NEXT:AtomicU64=AtomicU64::new(0);
    struct Temp(PathBuf);impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fn root()->Temp{let p=std::env::temp_dir().join(format!("mosaic-m3-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));private_dir(&p).unwrap();Temp(p)}
    #[test]fn portable_package_preserves_ids_and_reports_missing(){
        let root=root();let src=root.0.join("source");fs::write(&src,b"native bytes").unwrap();
        let entry=Entry{kind:NodeKind::Document(Workspace::Photo),title:"Artwork".into(),relative:"documents/photo/art.pcraft".into(),source:src.clone()};
        let p=Package::create(&root.0.join("one"),12,"Studio",&[entry],Some(0)).unwrap();
        let id=p.documents(Workspace::Photo)[0];assert_eq!(p.project().active(),Some(id));
        let q=p.copy_portable(&root.0.join("two")).unwrap();
        assert_eq!(p.project(),q.project());assert_eq!(fs::read(q.root().join("documents/photo/art.pcraft")).unwrap(),b"native bytes");
        assert!(p.copy_portable(q.root()).is_err());assert_eq!(fs::read(src).unwrap(),b"native bytes");
        fs::remove_file(q.root().join("documents/photo/art.pcraft")).unwrap();
        assert_eq!(q.availability(id),Availability::Missing);
        assert!(q.copy_portable(&root.0.join("three")).is_err());
        assert!(!root.0.join("three").exists());
    }
    #[test]fn unsafe_and_incomplete_packages_fail_closed(){
        let root=root();let src=root.0.join("source");fs::write(&src,b"asset").unwrap();
        let bad=Entry{kind:NodeKind::Asset(AssetKind::Other),title:"Bad".into(),relative:"assets/../source".into(),source:src.clone()};
        assert!(Package::create(&root.0.join("bad"),1,"Bad",&[bad],None).is_err());
        let empty=root.0.join("empty");private_dir(&empty).unwrap();assert!(Package::open(&empty).is_err());
        let entry=Entry{kind:NodeKind::Asset(AssetKind::Other),title:"Asset".into(),relative:"assets/asset.bin".into(),source:src.clone()};
        let p=Package::create(&root.0.join("good"),2,"Good",&[entry],None).unwrap();
        let id=p.assets(None)[0];let dest=p.root().join("assets/asset.bin");
        fs::remove_file(&dest).unwrap();
        #[cfg(unix)]{
            std::os::unix::fs::symlink(&src,&dest).unwrap();assert_eq!(p.availability(id),Availability::Unsafe);
            fs::remove_file(&dest).unwrap();
            fs::hard_link(&src,&dest).unwrap();assert_eq!(p.availability(id),Availability::Unsafe);
        }
        assert!(matches!(ProjectMode::default(),ProjectMode::Standalone));
    }
}
