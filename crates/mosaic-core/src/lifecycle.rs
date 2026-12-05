//! Host-owned attempt identities. Independent of native editor and platform APIs.
//! An exited process is not evidence of a saved document.
use crate::Workspace;

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Attempt{pub workspace:Workspace,pub generation:u64}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Phase{Starting,Ready,Closed,Lost}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{AlreadyLive,Exhausted,Stale,WrongPhase}
#[derive(Clone,Copy,Debug)]
struct Entry{attempt:Attempt,phase:Phase}
#[derive(Default)]
pub struct Attempts{entries:Vec<Entry>}
impl Attempts{
    pub fn start(&mut self,w:Workspace)->Result<Attempt,Error>{
        let generation=match self.entries.iter().find(|e|e.attempt.workspace==w){
            Some(e) if matches!(e.phase,Phase::Starting|Phase::Ready)=>return Err(Error::AlreadyLive),
            Some(e)=>e.attempt.generation.checked_add(1).ok_or(Error::Exhausted)?,
            None=>1,
        };
        let attempt=Attempt{workspace:w,generation};
        self.entries.retain(|e|e.attempt.workspace!=w);
        self.entries.push(Entry{attempt,phase:Phase::Starting});Ok(attempt)
    }
    fn entry(&mut self,a:Attempt)->Result<&mut Entry,Error>{
        self.entries.iter_mut().find(|e|e.attempt==a).ok_or(Error::Stale)
    }
    pub fn ready(&mut self,a:Attempt)->Result<(),Error>{
        let e=self.entry(a)?;
        if e.phase!=Phase::Starting{return Err(Error::WrongPhase);}
        e.phase=Phase::Ready;Ok(())
    }
    /// Caller must have both clean native acknowledgment and successful child exit.
    pub fn closed(&mut self,a:Attempt)->Result<(),Error>{
        let e=self.entry(a)?;
        if e.phase!=Phase::Ready{return Err(Error::WrongPhase);}
        e.phase=Phase::Closed;Ok(())
    }
    /// Caller observed startup failure or child exit without a clean acknowledgment.
    pub fn lost(&mut self,a:Attempt)->Result<(),Error>{
        let e=self.entry(a)?;
        if !matches!(e.phase,Phase::Starting|Phase::Ready){return Err(Error::WrongPhase);}
        e.phase=Phase::Lost;Ok(())
    }
    pub fn phase(&self,w:Workspace)->Option<Phase>{self.entries.iter().find(|e|e.attempt.workspace==w).map(|e|e.phase)}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn every_workspace_has_independent_lifecycle(){
        let mut book=Attempts::default();
        let a:Vec<_>=Workspace::ALL.into_iter().map(|w|book.start(w).unwrap()).collect();
        for &id in &a{book.ready(id).unwrap();}
        assert_eq!(book.start(Workspace::Photo),Err(Error::AlreadyLive));
        book.lost(a[0]).unwrap();
        assert_eq!(book.phase(a[0].workspace),Some(Phase::Lost));
        for id in &a[1..]{assert_eq!(book.phase(id.workspace),Some(Phase::Ready));}
        let retry=book.start(a[0].workspace).unwrap();assert_eq!(retry.generation,2);
        assert_eq!(book.closed(a[0]),Err(Error::Stale));book.ready(retry).unwrap();book.closed(retry).unwrap();
    }
    #[test]fn failure_does_not_mean_clean_close(){
        let mut b=Attempts::default();let a=b.start(Workspace::Film).unwrap();
        assert_eq!(b.closed(a),Err(Error::WrongPhase));b.lost(a).unwrap();
        assert_eq!(b.closed(a),Err(Error::WrongPhase));assert_eq!(b.ready(a),Err(Error::WrongPhase));
        let b2=b.start(Workspace::Film).unwrap();assert_ne!(a,b2);b.ready(b2).unwrap();b.closed(b2).unwrap();
    }
}
