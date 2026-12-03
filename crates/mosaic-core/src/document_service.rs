//! Typed file boundary for the UI-owned native session. No second editor session.
//! Host must obtain user authority and own filesystem/path reservation before use.
//! The no-clobber precheck alone is not an atomic filesystem authorization boundary.
use std::path::Path;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum FileOperation{SaveNew,ReopenSaved}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum FileFault{InvalidPath,AlreadyExists,MissingFile,Dirty,Native,NotClean,Unsupported}
pub trait LiveNativeDocument{
    fn dirty(&self)->bool;
    fn save_new(&mut self,path:&Path)->Result<(),FileFault>;
    fn reopen_saved(&mut self,path:&Path)->Result<(),FileFault>;
}
/// Invoke only on the authoritative UI session. A successful save must leave it
/// clean; a dirty session cannot be reopened (discarding changes is not implicit).
pub fn execute(session:&mut impl LiveNativeDocument,op:FileOperation,path:&Path)->Result<(),FileFault>{
    if !path.is_absolute()||path.file_name().is_none(){return Err(FileFault::InvalidPath);}
    match op{
        FileOperation::SaveNew=>{
            match path.symlink_metadata(){
                Ok(_)=>return Err(FileFault::AlreadyExists),
                Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
                Err(_)=>return Err(FileFault::InvalidPath),
            }
            session.save_new(path)?;
            if !path.is_file(){return Err(FileFault::MissingFile);}
        }
        FileOperation::ReopenSaved=>{
            if session.dirty(){return Err(FileFault::Dirty);}
            if !path.is_file(){return Err(FileFault::MissingFile);}
            session.reopen_saved(path)?;
        }
    }
    if session.dirty(){return Err(FileFault::NotClean);}
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    struct Native{dirty:bool,called:usize}
    impl LiveNativeDocument for Native{
        fn dirty(&self)->bool{self.dirty}
        fn save_new(&mut self,p:&Path)->Result<(),FileFault>{
            self.called+=1;
            use std::io::Write;
            let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(p).map_err(|_|FileFault::Native)?;
            f.write_all(b"test").map_err(|_|FileFault::Native)?;self.dirty=false;Ok(())
        }
        fn reopen_saved(&mut self,_:&Path)->Result<(),FileFault>{self.called+=1;Ok(())}
    }
    #[test]fn rejects_dirty_reopen_and_overwrite(){
        let dir=std::env::temp_dir().join(format!("mosaic-file-boundary-{}",std::process::id()));std::fs::create_dir(&dir).unwrap();
        let path=dir.join("native");let mut n=Native{dirty:true,called:0};
        assert_eq!(execute(&mut n,FileOperation::ReopenSaved,&path),Err(FileFault::Dirty));assert_eq!(n.called,0);
        execute(&mut n,FileOperation::SaveNew,&path).unwrap();assert!(!n.dirty);
        assert_eq!(execute(&mut n,FileOperation::SaveNew,&path),Err(FileFault::AlreadyExists));assert_eq!(n.called,1);
        execute(&mut n,FileOperation::ReopenSaved,&path).unwrap();assert_eq!(n.called,2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
