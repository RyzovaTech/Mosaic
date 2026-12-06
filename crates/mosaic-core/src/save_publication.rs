//! Local Save As publication for a single, already serialized native document.
//! The source is a host-owned staging file, not an arbitrary IPC path.
//! This is not save-over-existing, catalog migration, or a filesystem sandbox.
//! The adapter must not clear dirty state or rebind its document until publication
//! is acknowledged. A published-but-not-durable result must never be retried blindly.
use crate::{Workspace,file_admission::{SelectedFile,PickPurpose}};
use std::{fs::{self,File,OpenOptions},io::{self,Read,Write},path::{Path,PathBuf},sync::atomic::{AtomicU64,Ordering}};
static NEXT:AtomicU64=AtomicU64::new(1);

#[derive(Debug)]
pub enum SaveError{InvalidSelection,InvalidSource,TooLarge,SourceChanged,Io(io::Error)}
impl From<io::Error> for SaveError{fn from(e:io::Error)->Self{Self::Io(e)}}
#[derive(Debug,PartialEq,Eq)]
pub enum Publication{Published(PathBuf),PublishedDurabilityUnknown(PathBuf)}
struct Scratch(PathBuf);
impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_file(&self.0);}}
/// Requires an explicitly selected new filename and an exclusively host-owned
/// staging source. The selected parent must be a stable, trusted directory;
/// descriptor-relative hardening against hostile directory replacement is pending.
/// No existing destination is overwritten, including a symlink at the destination.
/// Filesystems without hard-link support refuse publication.
pub fn publish_new(workspace:Workspace,selection:SelectedFile,source:&Path,max_bytes:u64)->Result<Publication,SaveError>{
    if selection.workspace()!=workspace||selection.purpose()!=PickPurpose::SaveNew||workspace==Workspace::Light{
        return Err(SaveError::InvalidSelection);
    }
    if max_bytes==0||max_bytes==u64::MAX{return Err(SaveError::InvalidSelection);}
    let requested=selection.into_path();
    let parent=requested.parent().ok_or(SaveError::InvalidSelection)?.canonicalize()?;
    let name=requested.file_name().ok_or(SaveError::InvalidSelection)?;
    if !parent.is_dir(){return Err(SaveError::InvalidSelection);}
    let dest=parent.join(name);
    if !source.is_absolute()||!source.symlink_metadata()?.file_type().is_file(){return Err(SaveError::InvalidSource);}
    let mut input=File::open(source)?;
    let before=input.metadata()?;
    if !before.is_file(){return Err(SaveError::InvalidSource);}
    if before.len()>max_bytes{return Err(SaveError::TooLarge);}
    let mut temp=None;
    for _ in 0..32{
        let path=parent.join(format!(".mosaic-save-{}-{}.tmp",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
        // Never create a temporary file at the requested final path.
        if path==dest{continue;}
        let mut options=OpenOptions::new();options.write(true).create_new(true);
        #[cfg(unix)]{
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&path){
            Ok(file)=>{temp=Some((Scratch(path),file));break;}
            Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,
            Err(e)=>return Err(e.into()),
        }
    }
    let (scratch,mut output)=temp.ok_or_else(||io::Error::new(io::ErrorKind::AlreadyExists,"no staging name available"))?;
    let copied=io::copy(&mut (&mut input).take(max_bytes+1),&mut output)?;
    let after=input.metadata()?;
    if copied>max_bytes{return Err(SaveError::TooLarge);}
    if copied!=before.len()||after.len()!=before.len()||before.modified()?!=after.modified()?{return Err(SaveError::SourceChanged);}
    output.flush()?;output.sync_all()?;drop(output);
    // Atomic no-clobber commit. In particular, never use rename on an existing path.
    fs::hard_link(&scratch.0,&dest)?;
    drop(scratch);
    #[cfg(unix)]
    {
        if File::open(&parent).and_then(|d|d.sync_all()).is_err(){return Ok(Publication::PublishedDurabilityUnknown(dest));}
        Ok(Publication::Published(dest))
    }
    #[cfg(not(unix))]
    {Ok(Publication::PublishedDurabilityUnknown(dest))}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn publication_preserves_source_and_never_clobbers(){
        let root=std::env::temp_dir().join(format!("mosaic-m2-save-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
        fs::create_dir(&root).unwrap();
        let source=root.join("stage.pcraft");fs::write(&source,b"original native payload").unwrap();
        let dest=root.join("選択.pcraft");
        let pick=|w,p,path:&Path|SelectedFile::from_picker(w,p,path.into()).unwrap();
        let saved=publish_new(Workspace::Photo,pick(Workspace::Photo,PickPurpose::SaveNew,&dest),&source,100).unwrap();
        assert!(matches!(saved,Publication::Published(_)|Publication::PublishedDurabilityUnknown(_)));
        assert_eq!(fs::read(&dest).unwrap(),fs::read(&source).unwrap());
        #[cfg(unix)]{
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&dest).unwrap().permissions().mode() & 0o077,0);
        }
        fs::write(&dest,b"user edited").unwrap();
        assert!(publish_new(Workspace::Photo,pick(Workspace::Photo,PickPurpose::SaveNew,&dest),&source,100).is_err());
        assert_eq!(fs::read(&dest).unwrap(),b"user edited");
        let other=root.join("other.pcraft");
        assert!(matches!(publish_new(Workspace::Photo,pick(Workspace::Vector,PickPurpose::SaveNew,&other),&source,100),Err(SaveError::InvalidSelection)));
        assert!(matches!(publish_new(Workspace::Photo,pick(Workspace::Photo,PickPurpose::OpenNative,&other),&source,100),Err(SaveError::InvalidSelection)));
        assert!(matches!(publish_new(Workspace::Photo,pick(Workspace::Photo,PickPurpose::SaveNew,&other),&source,1),Err(SaveError::TooLarge)));
        assert!(!other.exists());
        #[cfg(unix)]{
            std::os::unix::fs::symlink(&dest,&other).unwrap();
            assert!(publish_new(Workspace::Photo,pick(Workspace::Photo,PickPurpose::SaveNew,&other),&source,100).is_err());
            assert_eq!(fs::read(&dest).unwrap(),b"user edited");
            fs::remove_file(&other).unwrap();
        }
        assert_eq!(fs::read_dir(&root).unwrap().count(),2);
        fs::remove_dir_all(root).unwrap();
    }
}
