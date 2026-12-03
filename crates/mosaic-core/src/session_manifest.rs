//! Versioned saved-document snapshot, not a filesystem grant or an unsaved-data journal.
//! Relative filenames refer to files in an explicitly selected package. Never open
//! untrusted manifest paths without a separate host admission check.
use crate::Workspace;
use std::{collections::HashSet,fs::{File,OpenOptions},io::{self,Read,Write},path::Path};
pub const MAX_MANIFEST_BYTES:usize=256*1024;
pub const MAX_DOCUMENTS:usize=256;
const MAGIC:&str="MOSAIC_SESSION\t1";
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct SavedDocument{pub id:u64,pub workspace:Workspace,pub filename:String}
#[derive(Debug,Clone,PartialEq,Eq,Default)]
pub struct SessionManifest{docs:Vec<SavedDocument>,active:Option<u64>}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ManifestError{Invalid,TooLarge,Duplicate,MissingActive,Exhausted}
fn filename_ok(s:&str)->bool{
    !s.is_empty()&&s.len()<=255&&s!="."&&s!=".."&&
    !s.ends_with('.')&&!s.ends_with(' ')&&!s.chars().any(|c|c.is_control()||matches!(c,'/'|'\\'|':'|'*'|'?'|'"'|'<'|'>'|'|'))
}
fn code(w:Workspace)->u8{Workspace::ALL.iter().position(|x|*x==w).unwrap() as u8}
impl SessionManifest{
    pub fn documents(&self)->&[SavedDocument]{&self.docs}
    pub fn active(&self)->Option<u64>{self.active}
    pub fn active_workspace(&self)->Option<Workspace>{self.docs.iter().find(|d|Some(d.id)==self.active).map(|d|d.workspace)}
    /// Only call after the authoritative native session confirms a successful save.
    /// This snapshot never contains unsaved document content.
    pub fn record_saved(&mut self,workspace:Workspace,filename:&str)->Result<u64,ManifestError>{
        if !filename_ok(filename){return Err(ManifestError::Invalid);}
        if let Some(d)=self.docs.iter().find(|d|d.filename.eq_ignore_ascii_case(filename)){
            if d.workspace==workspace&&d.filename==filename{return Ok(d.id);}
            return Err(ManifestError::Duplicate);
        }
        if self.docs.len()>=MAX_DOCUMENTS{return Err(ManifestError::TooLarge);}
        let id=self.docs.iter().map(|d|d.id).max().unwrap_or(0).checked_add(1).ok_or(ManifestError::Exhausted)?;
        self.docs.push(SavedDocument{id,workspace,filename:filename.into()});Ok(id)
    }
    pub fn select(&mut self,active:Option<u64>)->Result<(),ManifestError>{
        if active.is_some_and(|id|!self.docs.iter().any(|d|d.id==id)){return Err(ManifestError::MissingActive);}
        self.active=active;Ok(())
    }
    pub fn encode(&self)->Result<Vec<u8>,ManifestError>{
        let mut s=format!("{MAGIC}\nactive\t{}\n",self.active.unwrap_or(0));
        for d in &self.docs{s.push_str(&format!("doc\t{}\t{}\t{}\n",d.id,code(d.workspace),d.filename));}
        s.push_str(&format!("end\t{}\n",self.docs.len()));
        if s.len()>MAX_MANIFEST_BYTES{return Err(ManifestError::TooLarge);}
        Ok(s.into_bytes())
    }
    pub fn decode(bytes:&[u8])->Result<Self,ManifestError>{
        if bytes.len()>MAX_MANIFEST_BYTES{return Err(ManifestError::TooLarge);}
        let s=std::str::from_utf8(bytes).map_err(|_|ManifestError::Invalid)?;
        if !s.ends_with('\n'){return Err(ManifestError::Invalid);}
        let mut rows=s.lines();
        if rows.next()!=Some(MAGIC){return Err(ManifestError::Invalid);}
        let active=rows.next().and_then(|s|s.strip_prefix("active\t")).and_then(|s|s.parse::<u64>().ok()).ok_or(ManifestError::Invalid)?;
        let mut manifest=Self::default();let mut ids=HashSet::new();let mut names=HashSet::new();
        loop{
            let line=rows.next().ok_or(ManifestError::Invalid)?;
            if let Some(n)=line.strip_prefix("end\t"){
                if n.parse::<usize>().ok()!=Some(manifest.docs.len())||rows.next().is_some(){return Err(ManifestError::Invalid);}
                break;
            }
            if manifest.docs.len()>=MAX_DOCUMENTS{return Err(ManifestError::TooLarge);}
            let mut fields=line.split('\t');
            if fields.next()!=Some("doc"){return Err(ManifestError::Invalid);}
            let id=fields.next().and_then(|v|v.parse::<u64>().ok()).filter(|v|*v!=0).ok_or(ManifestError::Invalid)?;
            let w=fields.next().and_then(|v|v.parse::<usize>().ok()).and_then(|i|Workspace::ALL.get(i)).copied().ok_or(ManifestError::Invalid)?;
            let name=fields.next().filter(|s|filename_ok(s)).ok_or(ManifestError::Invalid)?;
            if fields.next().is_some(){return Err(ManifestError::Invalid);}
            if !ids.insert(id)||!names.insert(name.to_ascii_lowercase()){return Err(ManifestError::Duplicate);}
            manifest.docs.push(SavedDocument{id,workspace:w,filename:name.into()});
        }
        manifest.select((active!=0).then_some(active))?;
        Ok(manifest)
    }
    /// Atomic no-replace publication on filesystems that support same-directory
    /// hard links. Fail closed if unsupported or if a snapshot already exists.
    /// This is a one-shot snapshot, not a concurrent/updatable journal.
    pub fn write_new(&self,path:&Path)->io::Result<()>{
        let bytes=self.encode().map_err(|e|io::Error::new(io::ErrorKind::InvalidData,format!("{e:?}")))?;
        let name=path.file_name().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"missing filename"))?;
        let mut temp=name.to_os_string();temp.push(format!(".{}.tmp",std::process::id()));
        let tmp=path.with_file_name(temp);
        let mut file=OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        let result=(||{file.write_all(&bytes)?;file.sync_all()?;drop(file);std::fs::hard_link(&tmp,path)?;Ok::<(),io::Error>(())})();
        let _=std::fs::remove_file(&tmp);
        result?;
        #[cfg(unix)]
        File::open(path.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new(".")))?.sync_all()?;
        Ok(())
    }
    pub fn read(path:&Path)->io::Result<Self>{
        let mut bytes=Vec::new();File::open(path)?.take((MAX_MANIFEST_BYTES+1) as u64).read_to_end(&mut bytes)?;
        Self::decode(&bytes).map_err(|e|io::Error::new(io::ErrorKind::InvalidData,format!("{e:?}")))
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn roundtrip_preserves_ids_selection_and_unicode(){
        let mut s=SessionManifest::default();let a=s.record_saved(Workspace::Photo,"art.pcraft").unwrap();
        let b=s.record_saved(Workspace::Film,"映像.fcproj").unwrap();s.select(Some(b)).unwrap();
        assert_eq!(s.record_saved(Workspace::Photo,"art.pcraft"),Ok(a));
        let restored=SessionManifest::decode(&s.encode().unwrap()).unwrap();
        assert_eq!(restored,s);assert_eq!(restored.active_workspace(),Some(Workspace::Film));
        let mut next=restored;assert!(next.record_saved(Workspace::Pdf,"page.pdf").unwrap()>b);
    }
    #[test]fn rejects_traversal_duplicates_and_corruption(){
        let mut s=SessionManifest::default();
        for p in ["../x","/tmp/a","x\\y","C:a","a\nb",".","a."]{assert!(s.record_saved(Workspace::Photo,p).is_err());}
        s.record_saved(Workspace::Photo,"a.pcraft").unwrap();assert!(s.record_saved(Workspace::Film,"A.pcraft").is_err());
        assert!(s.select(Some(99)).is_err());
        for bad in ["MOSAIC_SESSION\t2\nactive\t0\nend\t0\n","MOSAIC_SESSION\t1\nactive\t1\nend\t0\n","MOSAIC_SESSION\t1\nactive\t0\n","MOSAIC_SESSION\t1\nactive\t0\ndoc\t1\t0\ta\ndoc\t1\t1\tb\nend\t2\n"]{assert!(SessionManifest::decode(bad.as_bytes()).is_err());}
        assert!(SessionManifest::decode(&vec![0;MAX_MANIFEST_BYTES+1]).is_err());
    }
    #[test]fn durable_new_snapshot_never_overwrites(){
        let dir=std::env::temp_dir().join(format!("mosaic-session-test-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let p=dir.join("session");let mut s=SessionManifest::default();
        let id=s.record_saved(Workspace::Photo,"art.pcraft").unwrap();s.select(Some(id)).unwrap();
        s.write_new(&p).unwrap();assert_eq!(SessionManifest::read(&p).unwrap(),s);
        assert!(SessionManifest::default().write_new(&p).is_err());assert_eq!(SessionManifest::read(&p).unwrap(),s);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
