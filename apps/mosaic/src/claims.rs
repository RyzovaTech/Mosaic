//! In-process path reservations, not filesystem security or OS locks.
use std::{collections::HashSet,path::{Path,PathBuf},sync::{Arc,Mutex}};
#[derive(Clone,Default)]
pub struct PathClaims(Arc<Mutex<HashSet<PathBuf>>>);
pub struct Lease{key:PathBuf,claims:PathClaims}
impl Drop for Lease{fn drop(&mut self){if let Ok(mut set)=self.claims.0.lock(){set.remove(&self.key);}}}
impl PathClaims{
    pub fn claim(&self,path:&Path,new_file:bool)->Result<Lease,&'static str>{
        if !path.is_absolute(){return Err("Enter an absolute path.");}
        let key=if new_file{
            if path.symlink_metadata().is_ok(){return Err("Choose a new filename that does not exist.");}
            let name=path.file_name().ok_or("Invalid filename.")?;
            path.parent().ok_or("Invalid parent directory.")?.canonicalize().map_err(|_|"Cannot resolve parent directory.")?.join(name)
        }else{path.canonicalize().map_err(|_|"Cannot resolve existing native path.")?};
        let mut set=self.0.lock().map_err(|_|"Path registry unavailable.")?;
        if !set.insert(key.clone()){return Err("This native path is already reserved by another tab.");}
        Ok(Lease{key,claims:self.clone()})
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn leases_exclude_aliases_and_release(){
        let root=std::env::temp_dir().join(format!("mosaic-claims-{}",std::process::id()));
        std::fs::create_dir(&root).unwrap();let claims=PathClaims::default();let path=root.join("a.pcraft");
        let a=claims.claim(&path,true).unwrap();assert!(claims.claim(&root.join("./a.pcraft"),true).is_err());
        std::fs::write(&path,b"fixture").unwrap();assert!(claims.claim(&path,false).is_err());drop(a);
        let b=claims.claim(&path,false).unwrap();assert!(claims.claim(&path,false).is_err());drop(b);assert!(claims.claim(&path,false).is_ok());std::fs::remove_dir_all(root).unwrap();
    }
}
