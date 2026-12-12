//! Host-side, local file admission. Picker results are explicit one-shot user
//! selections, not paths supplied by an editor IPC message or project manifest.
//! Import copies a file into a host-owned directory without overwriting either
//! original or existing destination. It does not grant arbitrary filesystem access.
use std::{fs::{self,File,OpenOptions},io::{self,Read,Write},path::{Path,PathBuf}};
use crate::Workspace;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum PickPurpose{OpenNative,ImportAsset,SaveNew}
#[derive(Debug)]
pub struct SelectedFile{workspace:Workspace,purpose:PickPurpose,path:PathBuf}
impl SelectedFile{
    /// Call only in a trusted OS picker result handler. Cancellation produces None.
    /// This token does not establish an OS-level sandbox.
    pub fn from_picker(workspace:Workspace,purpose:PickPurpose,path:PathBuf)->io::Result<Self>{
        if !path.is_absolute()||path.file_name().is_none(){return Err(invalid("absolute selected file required"));}
        Ok(Self{workspace,purpose,path})
    }
    pub fn workspace(&self)->Workspace{self.workspace}
    pub fn purpose(&self)->PickPurpose{self.purpose}
    /// Consume the result; actual native save/open still requires a safe session.
    pub fn into_path(self)->PathBuf{self.path}
}
/// Private preview filename boundary, not an OS picker or unrestricted path grant.
pub fn preview_photo_path(dir:&Path,name:&str)->io::Result<PathBuf>{
    preview_native_path(Workspace::Photo,dir,name)
}
pub fn preview_native_path(workspace:Workspace,dir:&Path,name:&str)->io::Result<PathBuf>{
    if workspace==Workspace::Light{
        return if dir.is_absolute()&&name=="catalog"{Ok(dir.join(name))}else{Err(invalid("only current private catalog admitted"))};
    }
    let suffix=match workspace{Workspace::Photo=>".pcraft",Workspace::Film=>".fcproj",Workspace::Vector=>".vectorcraft",Workspace::Effects=>".ecproj",Workspace::Design=>".designcraft",Workspace::Pdf=>".pdf",Workspace::Light=>unreachable!()};
    let stem=name.strip_suffix(suffix).ok_or_else(||invalid("workspace native extension required"))?;
    if !dir.is_absolute()||stem.is_empty()||name.len()>80||!stem.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'))||!portable_name(name){
        return Err(invalid("single portable native filename required"));
    }
    Ok(dir.join(name))
}
/// A deliberately narrow import grant for the internal installed preview.
/// Only a Photo file selected from the host-owned synthetic inbox may be
/// copied. Nothing is decoded here; the user must separately choose Reopen.
/// The directory trust boundary is not an OS sandbox.
pub fn import_preview_photo(inbox:&Path,peer:&Path,name:&str,max_bytes:u64)->io::Result<PathBuf>{
    import_preview_photo_as(inbox,peer,name,name,max_bytes)
}
/// Same trusted sibling-directory boundary with an explicit new leaf name.
/// Used by recovery to avoid overwriting a fresh native document.
pub fn import_preview_photo_as(inbox:&Path,peer:&Path,name:&str,destination:&str,max_bytes:u64)->io::Result<PathBuf>{
    copy_preview_native(Workspace::Photo,inbox,peer,name,destination,max_bytes)
}
/// Copy a single native document between trusted private sibling directories.
/// Film admission covers only the saved project file, not external media.
pub fn copy_preview_native(workspace:Workspace,inbox:&Path,peer:&Path,name:&str,destination:&str,max_bytes:u64)->io::Result<PathBuf>{
    if workspace==Workspace::Light{
        return Err(invalid("unsupported saved checkpoint workspace"));
    }
    for dir in [inbox,peer]{
        if !dir.is_absolute()||!fs::symlink_metadata(dir)?.is_dir()||dir.canonicalize()?!=dir{
            return Err(invalid("real canonical private directory required"));
        }
    }
    if inbox==peer||inbox.parent()!=peer.parent(){return Err(invalid("separate sibling private directories required"));}
    let source=preview_native_path(workspace,inbox,name)?;
    preview_native_path(workspace,peer,destination)?;
    let metadata=fs::symlink_metadata(&source)?;
    if !metadata.is_file()||metadata.len()==0||metadata.len()>max_bytes{return Err(invalid("bounded regular nonempty source required"));}
    #[cfg(unix)]{
        use std::os::unix::fs::MetadataExt;
        if metadata.nlink()!=1{return Err(invalid("linked source refused"));}
    }
    let selection=SelectedFile::from_picker(workspace,PickPurpose::OpenNative,source)?;
    import_selected(selection,peer,destination,max_bytes)
}
/// Copy only a compacted catalog snapshot, never a lock, journal tail,
/// media or arbitrary directory tree. Both folders belong to private QA.
/// The caller must establish native compaction before copying a live catalog.
pub fn copy_preview_catalog_snapshot(source:&Path,dest:&Path,max_bytes:u64)->io::Result<PathBuf>{
    for dir in [source,dest]{
        if !dir.is_absolute()||!fs::symlink_metadata(dir)?.is_dir()||dir.canonicalize()?!=dir{
            return Err(invalid("canonical catalog directory required"));
        }
    }
    if source==dest{return Err(invalid("independent catalog required"));}
    let path=source.join("catalog.snap");
    let meta=fs::symlink_metadata(&path)?;
    if !meta.is_file()||meta.len()==0||meta.len()>max_bytes{return Err(invalid("bounded snapshot required"));}
    #[cfg(unix)]{
        use std::os::unix::fs::MetadataExt;
        if meta.nlink()!=1{return Err(invalid("linked snapshot refused"));}
    }
    let selected=SelectedFile::from_picker(Workspace::Light,PickPurpose::OpenNative,path)?;
    import_selected(selected,dest,"catalog.snap",max_bytes)
}
/// Copy a flushed native catalog snapshot and nonempty journal into a new
/// private folder. The live caller must hold its native lock, flush writes,
/// and refuse a running compaction. Subsequent copies use immutable staging.
/// Never copy lock files, media, or arbitrary directory contents.
pub fn copy_preview_catalog_journal(source:&Path,dest:&Path,max_bytes:u64)->io::Result<PathBuf>{
    let snap=source.join("catalog.snap");let log=source.join("catalog.log");
    let sm=fs::symlink_metadata(&snap)?;let lm=fs::symlink_metadata(&log)?;
    if !sm.is_file()||!lm.is_file()||sm.len()==0||lm.len()==0||sm.len().checked_add(lm.len()).is_none_or(|n|n>max_bytes){
        return Err(invalid("bounded nonempty snapshot and journal required"));
    }
    #[cfg(unix)]{
        use std::os::unix::fs::MetadataExt;
        if sm.nlink()!=1||lm.nlink()!=1{return Err(invalid("linked catalog file refused"));}
    }
    let copy=copy_preview_catalog_snapshot(source,dest,max_bytes)?;
    let selection=SelectedFile::from_picker(Workspace::Light,PickPurpose::OpenNative,log)?;
    import_selected(selection,dest,"catalog.log",max_bytes-sm.len())?;
    File::open(dest)?.sync_all()?;
    Ok(copy)
}
/// A native dialog result is not a filesystem grant. Require the exact
/// absolute path of a single file inside the existing synthetic inbox.
pub fn preview_photo_dialog_name(inbox:&Path,selected:&Path)->io::Result<String>{
    let name=selected.file_name().and_then(|v|v.to_str()).ok_or_else(||invalid("invalid selected filename"))?;
    if preview_photo_path(inbox,name)?!=selected||!selected.is_absolute()||selected.parent()!=Some(inbox){
        return Err(invalid("dialog selection outside private inbox"));
    }
    Ok(name.to_owned())
}
fn invalid(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidInput,s)}
fn portable_name(name:&str)->bool{
    if name.is_empty()||name.len()>100||name=="."||name==".."||name.ends_with('.')||name.ends_with(' '){return false;}
    if !name.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.'|b' ')){return false;}
    let stem=name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    !matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL")&&
        !(stem.len()==4&&(stem.starts_with("COM")||stem.starts_with("LPT"))&&stem.as_bytes()[3].is_ascii_digit())
}
/// Only a newly created, exclusively host-owned directory is supported.
/// Rejects symlink leaves, directories, unsupported destinations, changed lengths
/// and existing portable-name aliases. File system races outside that trust
/// boundary require descriptor-relative OS hardening; same-size concurrent
/// source edits are not fully detectable. No native format validation is implied.
pub fn import_selected(selection:SelectedFile,package:&Path,name:&str,max_bytes:u64)->io::Result<PathBuf>{
    if !matches!(selection.purpose,PickPurpose::OpenNative|PickPurpose::ImportAsset)||!portable_name(name)||max_bytes==0||max_bytes==u64::MAX{
        return Err(invalid("invalid import selection"));
    }
    if !package.is_absolute()||!fs::symlink_metadata(package)?.file_type().is_dir(){return Err(invalid("trusted package directory required"));}
    let package=package.canonicalize()?;
    if fs::read_dir(&package)?.any(|e|e.map_or(true,|e|e.file_name().to_string_lossy().eq_ignore_ascii_case(name))){
        return Err(io::Error::new(io::ErrorKind::AlreadyExists,"package entry exists"));
    }
    if !fs::symlink_metadata(&selection.path)?.file_type().is_file(){return Err(invalid("selected regular file required"));}
    let mut source=File::open(&selection.path)?;
    let before=source.metadata()?;
    if !before.is_file()||before.len()>max_bytes{return Err(invalid("selected file exceeds import bounds"));}
    let output=package.join(name);
    let temp=package.join(format!(".mosaic-import-{}-{name}.tmp",std::process::id()));
    let mut out=OpenOptions::new().write(true).create_new(true).open(&temp)?;
    let result=(||{
        let copied=io::copy(&mut (&mut source).take(max_bytes+1),&mut out)?;
        let after=source.metadata()?;
        if copied!=before.len()||copied>max_bytes||after.len()!=before.len()||after.modified()?!=before.modified()?{return Err(invalid("source changed while importing"));}
        out.flush()?;out.sync_all()?;drop(out);
        fs::hard_link(&temp,&output)?;
        Ok::<(),io::Error>(())
    })();
    let _=fs::remove_file(&temp);result?;
    #[cfg(unix)]File::open(&package)?.sync_all()?;
    Ok(output)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn private_photo_names_cannot_escape_peer_directory(){
        let dir=std::env::temp_dir().join("mosaic-private-picker");
        assert_eq!(preview_photo_path(&dir,"live-save.pcraft").unwrap(),dir.join("live-save.pcraft"));
        for name in ["../escape.pcraft","/tmp/x.pcraft","nested/x.pcraft","x\\y.pcraft","CON.pcraft",".pcraft","x.pdf","x.pcraft.tmp","a b.pcraft","a\n.pcraft"]{
            assert!(preview_photo_path(&dir,name).is_err(),"{name:?}");
        }
        assert!(preview_photo_path(Path::new("relative"),"x.pcraft").is_err());
    }
    #[test]fn preview_picker_keeps_engine_file_types_separate(){
        let dir=std::env::temp_dir().join("mosaic-film-picker");
        assert_eq!(preview_native_path(Workspace::Film,&dir,"live-save.fcproj").unwrap(),dir.join("live-save.fcproj"));
        for name in ["live-save.pcraft","../escape.fcproj","/tmp/x.fcproj","CON.fcproj","x.fcproj.tmp",".fcproj"]{
            assert!(preview_native_path(Workspace::Film,&dir,name).is_err(),"{name:?}");
        }
        assert!(preview_native_path(Workspace::Photo,&dir,"live-save.fcproj").is_err());
        assert!(preview_native_path(Workspace::Light,&dir,"catalog.fcproj").is_err());
    }
    #[test]fn vector_preview_names_are_workspace_specific(){
        let dir=std::env::temp_dir().join("mosaic-vector-picker");
        assert_eq!(preview_native_path(Workspace::Vector,&dir,"live-save.vectorcraft").unwrap(),dir.join("live-save.vectorcraft"));
        for name in ["../x.vectorcraft","/tmp/x.vectorcraft","x.pcraft","x.fcproj","x.vectorcraft.tmp","CON.vectorcraft"]{
            assert!(preview_native_path(Workspace::Vector,&dir,name).is_err(),"{name:?}");
        }
        assert!(preview_native_path(Workspace::Film,&dir,"x.vectorcraft").is_err());
    }
    #[test]fn effects_preview_names_are_workspace_specific(){
        let dir=std::env::temp_dir().join("mosaic-effects-picker");
        assert_eq!(preview_native_path(Workspace::Effects,&dir,"live-save.ecproj").unwrap(),dir.join("live-save.ecproj"));
        for name in ["../x.ecproj","/tmp/x.ecproj","x.pcraft","x.fcproj","x.vectorcraft","x.ecproj.tmp","CON.ecproj"]{
            assert!(preview_native_path(Workspace::Effects,&dir,name).is_err(),"{name:?}");
        }
        assert!(preview_native_path(Workspace::Film,&dir,"x.ecproj").is_err());
    }
    #[test]fn remaining_preview_types_and_catalog_are_confined(){
        let dir=std::env::temp_dir().join("mosaic-remaining-picker");
        for (w,name) in [(Workspace::Design,"copy.designcraft"),(Workspace::Pdf,"file.pdf"),(Workspace::Light,"catalog")]{
            assert_eq!(preview_native_path(w,&dir,name).unwrap(),dir.join(name));
            assert!(preview_native_path(w,&dir,&format!("../{name}")).is_err());
            assert!(preview_native_path(w,&dir,"wrong.fcproj").is_err());
        }
        assert!(preview_native_path(Workspace::Light,&dir,"other-catalog").is_err());
        assert!(preview_native_path(Workspace::Design,&dir,"file.pdf").is_err());
    }
    #[test]fn os_dialog_selection_cannot_expand_private_grant(){
        let inbox=std::env::temp_dir().join("mosaic-dialog-inbox");
        assert_eq!(preview_photo_dialog_name(&inbox,&inbox.join("photo.pcraft")).unwrap(),"photo.pcraft");
        for p in [inbox.join("nested/photo.pcraft"),inbox.join("../photo.pcraft"),inbox.join("x.pdf"),PathBuf::from("photo.pcraft"),inbox.with_file_name("photo.pcraft")]{
            assert!(preview_photo_dialog_name(&inbox,&p).is_err(),"{p:?}");
        }
    }
    #[test]fn private_photo_import_grant_is_copy_only_and_confined(){
        let root=std::env::temp_dir().join(format!("mosaic-preview-import-{}",std::process::id()));
        fs::create_dir(&root).unwrap();let root=root.canonicalize().unwrap();
        let inbox=root.join("inbox");let peer=root.join("peer");
        fs::create_dir(&inbox).unwrap();fs::create_dir(&peer).unwrap();
        let source=inbox.join("art.pcraft");fs::write(&source,b"native bytes").unwrap();
        let dest=import_preview_photo(&inbox,&peer,"art.pcraft",100).unwrap();
        assert_eq!(fs::read(&dest).unwrap(),b"native bytes");assert_eq!(fs::read(&source).unwrap(),b"native bytes");
        assert!(import_preview_photo(&inbox,&peer,"art.pcraft",100).is_err());
        assert!(import_preview_photo(&inbox,&peer,"../art.pcraft",100).is_err());
        assert!(import_preview_photo(&inbox,&inbox,"art.pcraft",100).is_err());
        fs::write(inbox.join("empty.pcraft"),b"").unwrap();
        assert!(import_preview_photo(&inbox,&peer,"empty.pcraft",100).is_err());
        fs::write(inbox.join("large.pcraft"),b"too large").unwrap();
        assert!(import_preview_photo(&inbox,&peer,"large.pcraft",2).is_err());
        #[cfg(unix)]{
            std::os::unix::fs::symlink(&source,inbox.join("alias.pcraft")).unwrap();
            assert!(import_preview_photo(&inbox,&peer,"alias.pcraft",100).is_err());
            fs::hard_link(&source,inbox.join("linked.pcraft")).unwrap();
            assert!(import_preview_photo(&inbox,&peer,"linked.pcraft",100).is_err());
            std::os::unix::fs::symlink(&peer,root.join("alias-peer")).unwrap();
            assert!(import_preview_photo(&inbox,&root.join("alias-peer"),"art.pcraft",100).is_err());
        }
        assert_eq!(fs::read_dir(&peer).unwrap().count(),1);
        #[cfg(unix)]fs::remove_file(inbox.join("linked.pcraft")).unwrap();
        let recovered=import_preview_photo_as(&inbox,&peer,"art.pcraft","recovered.pcraft",100).unwrap();
        assert_eq!(fs::read(&recovered).unwrap(),b"native bytes");
        assert!(import_preview_photo_as(&inbox,&peer,"art.pcraft","recovered.pcraft",100).is_err());
        assert!(import_preview_photo_as(&inbox,&peer,"art.pcraft","../escape.pcraft",100).is_err());
        assert!(import_preview_photo_as(&inbox,&peer,"art.pcraft","bad.pdf",100).is_err());
        assert_eq!(fs::read(&source).unwrap(),b"native bytes");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]fn catalog_snapshot_copy_excludes_lock_and_log(){
        let root=std::env::temp_dir().join(format!("mosaic-catalog-checkpoint-{}",std::process::id()));
        fs::create_dir(&root).unwrap();let root=root.canonicalize().unwrap();
        let old=root.join("old");let new=root.join("new");
        fs::create_dir(&old).unwrap();fs::create_dir(&new).unwrap();
        fs::write(old.join("catalog.snap"),b"snapshot").unwrap();
        fs::write(old.join("catalog.lock"),b"lock").unwrap();
        fs::write(old.join("catalog.log"),b"journal").unwrap();
        let copy=copy_preview_catalog_snapshot(&old,&new,100).unwrap();
        assert_eq!(fs::read(copy).unwrap(),b"snapshot");
        assert_eq!(fs::read_dir(&new).unwrap().count(),1);
        assert!(copy_preview_catalog_snapshot(&old,&new,100).is_err());
        assert!(copy_preview_catalog_snapshot(&old,&old,100).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]fn film_checkpoint_copy_is_typed_and_non_destructive(){
        let root=std::env::temp_dir().join(format!("mosaic-film-checkpoint-{}",std::process::id()));
        fs::create_dir(&root).unwrap();let root=root.canonicalize().unwrap();
        let old=root.join("old");let fresh=root.join("fresh");
        fs::create_dir(&old).unwrap();fs::create_dir(&fresh).unwrap();
        fs::write(old.join("saved.fcproj"),b"synthetic project bytes").unwrap();
        let copy=copy_preview_native(Workspace::Film,&old,&fresh,"saved.fcproj","recovered.fcproj",100).unwrap();
        assert_eq!(fs::read(&copy).unwrap(),b"synthetic project bytes");
        assert_eq!(fs::read(old.join("saved.fcproj")).unwrap(),b"synthetic project bytes");
        for name in ["recovered.fcproj","wrong.pcraft","../escape.fcproj"]{
            assert!(copy_preview_native(Workspace::Film,&old,&fresh,"saved.fcproj",name,100).is_err());
        }
        assert!(copy_preview_native(Workspace::Photo,&old,&fresh,"saved.fcproj","other.pcraft",100).is_err());
        assert!(copy_preview_native(Workspace::Light,&old,&fresh,"catalog","catalog",100).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]fn selected_file_is_copied_without_overwrite_or_source_mutation(){
        let root=std::env::temp_dir().join(format!("mosaic-file-import-{}",std::process::id()));
        fs::create_dir(&root).unwrap();let source=root.join("native.pcraft");fs::write(&source,b"native bytes").unwrap();
        let dest=root.join("package");fs::create_dir(&dest).unwrap();
        let pick=||SelectedFile::from_picker(Workspace::Photo,PickPurpose::OpenNative,source.clone()).unwrap();
        let path=import_selected(pick(),&dest,"art.pcraft",100).unwrap();
        assert_eq!(fs::read(&path).unwrap(),b"native bytes");assert_eq!(fs::read(&source).unwrap(),b"native bytes");
        assert!(import_selected(pick(),&dest,"ART.pcraft",100).is_err());
        assert!(import_selected(pick(),&dest,"../escape",100).is_err());
        assert!(import_selected(pick(),&dest,"oversize.pcraft",2).is_err());
        assert!(!dest.join("oversize.pcraft").exists());
        #[cfg(unix)]{
            let symlink=root.join("alias.pcraft");std::os::unix::fs::symlink(&source,&symlink).unwrap();
            let selected=SelectedFile::from_picker(Workspace::Photo,PickPurpose::OpenNative,symlink).unwrap();
            assert!(import_selected(selected,&dest,"alias.pcraft",100).is_err());
        }
        fs::remove_dir_all(root).unwrap();
    }
}
