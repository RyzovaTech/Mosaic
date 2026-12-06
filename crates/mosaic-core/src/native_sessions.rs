//! Host metadata for multiple authoritative native documents across seven engines.
//! A native ID is session-local. Generation and request sequence prevent delayed
//! callbacks from a previous owner from completing work on a replacement owner.
//! No document content is stored here; this is not an IPC authorization boundary.
use crate::{Workspace,chrome::{Snapshot,CloseState}};
use std::collections::HashMap;

#[derive(Debug,Clone,Copy,PartialEq,Eq,Hash)]
pub struct Owner{workspace:Workspace,generation:u64}
impl Owner{pub fn workspace(self)->Workspace{self.workspace}}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Command{Open,Save,SaveAs,CloseDocument,Clipboard,Ime}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Ticket{owner:Owner,sequence:u64,command:Command,native_id:Option<u64>}
impl Ticket{
    pub fn owner(self)->Owner{self.owner}
    pub fn command(self)->Command{self.command}
    pub fn native_id(self)->Option<u64>{self.native_id}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Fault{AlreadyAttached,Stale,Busy,UnknownDocument,UnknownState,Exhausted,InvalidTarget}
struct Session{owner:Owner,snapshot:Option<Snapshot>,pending:Option<Ticket>}
#[derive(Default)]
pub struct Sessions{next_generation:u64,next_request:u64,sessions:HashMap<Workspace,Session>}
impl Sessions{
    pub fn attach(&mut self,workspace:Workspace)->Result<Owner,Fault>{
        if self.sessions.contains_key(&workspace){return Err(Fault::AlreadyAttached);}
        self.next_generation=self.next_generation.checked_add(1).ok_or(Fault::Exhausted)?;
        let owner=Owner{workspace,generation:self.next_generation};
        self.sessions.insert(workspace,Session{owner,snapshot:None,pending:None});Ok(owner)
    }
    fn get(&self,owner:Owner)->Result<&Session,Fault>{
        self.sessions.get(&owner.workspace).filter(|s|s.owner==owner).ok_or(Fault::Stale)
    }
    fn get_mut(&mut self,owner:Owner)->Result<&mut Session,Fault>{
        self.sessions.get_mut(&owner.workspace).filter(|s|s.owner==owner).ok_or(Fault::Stale)
    }
    /// Accept a native snapshot only when no request is in flight. Adapter must
    /// supply an ordered, authoritative snapshot, not a cached UI estimate.
    pub fn observe(&mut self,owner:Owner,snapshot:Snapshot)->Result<(),Fault>{
        let s=self.get_mut(owner)?;
        if s.pending.is_some(){return Err(Fault::Busy);}
        s.snapshot=Some(snapshot);Ok(())
    }
    pub fn begin(&mut self,owner:Owner,command:Command,native_id:Option<u64>)->Result<Ticket,Fault>{
        let s=self.get(owner)?;
        if s.pending.is_some(){return Err(Fault::Busy);}
        let snapshot=s.snapshot.as_ref().ok_or(Fault::UnknownState)?;
        match command{
            Command::Open if native_id.is_some()=>return Err(Fault::InvalidTarget),
            Command::Save|Command::SaveAs|Command::CloseDocument if native_id.is_none()=>return Err(Fault::InvalidTarget),
            _=>{}
        }
        if let Some(id)=native_id{
            if !snapshot.documents().iter().any(|d|d.id==id){return Err(Fault::UnknownDocument);}
        }
        self.next_request=self.next_request.checked_add(1).ok_or(Fault::Exhausted)?;
        let ticket=Ticket{owner,sequence:self.next_request,command,native_id};
        self.get_mut(owner)?.pending=Some(ticket);Ok(ticket)
    }
    /// Acknowledgement must describe the actual original session after execution,
    /// even on a refused command. Never infer success from the request itself.
    pub fn acknowledge(&mut self,ticket:Ticket,snapshot:Snapshot)->Result<(),Fault>{
        let s=self.get_mut(ticket.owner)?;
        if s.pending!=Some(ticket){return Err(Fault::Stale);}
        s.pending=None;s.snapshot=Some(snapshot);Ok(())
    }
    /// Unknown completion invalidates metadata; require a new native observation.
    pub fn uncertain(&mut self,ticket:Ticket)->Result<(),Fault>{
        let s=self.get_mut(ticket.owner)?;
        if s.pending!=Some(ticket){return Err(Fault::Stale);}
        s.pending=None;s.snapshot=None;Ok(())
    }
    pub fn snapshot(&self,owner:Owner)->Result<&Snapshot,Fault>{
        let s=self.get(owner)?;
        if s.pending.is_some(){return Err(Fault::Busy);}
        s.snapshot.as_ref().ok_or(Fault::UnknownState)
    }
    /// Advisory only: final close requires a fresh authoritative native response.
    pub fn close_state(&self,owner:Owner)->CloseState{
        match self.snapshot(owner){
            Ok(s) if s.documents().is_empty()=>CloseState::EmptyAndIdle,
            Ok(_)=>CloseState::DocumentsPresent,
            Err(Fault::Busy)=>CloseState::Busy,
            Err(_)=>CloseState::Unknown,
        }
    }
    /// Retire after acknowledged clean close or observed process loss. Caller
    /// distinguishes those outcomes and retains recovery evidence on loss.
    pub fn retire(&mut self,owner:Owner)->Result<(),Fault>{
        self.get(owner)?;self.sessions.remove(&owner.workspace);Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::chrome::NativeDocument;
    fn docs(dirty:bool)->Snapshot{
        Snapshot::new(vec![NativeDocument{id:1,title:"One".into(),dirty},NativeDocument{id:2,title:"Two".into(),dirty:false}],Some(1)).unwrap()
    }
    #[test]fn all_seven_owners_are_independent_and_stale_ack_is_rejected(){
        let mut s=Sessions::default();
        let owners:Vec<_>=Workspace::ALL.into_iter().map(|w|s.attach(w).unwrap()).collect();
        for &o in &owners{s.observe(o,docs(true)).unwrap();}
        assert_eq!(s.attach(Workspace::Photo),Err(Fault::AlreadyAttached));
        let a=owners[0];let b=owners[1];
        let t=s.begin(a,Command::Save,Some(1)).unwrap();
        assert_eq!(s.close_state(a),CloseState::Busy);
        assert_eq!(s.begin(a,Command::Open,None),Err(Fault::Busy));
        assert_eq!(s.snapshot(b).unwrap().documents().len(),2);
        s.retire(a).unwrap();let new=s.attach(a.workspace()).unwrap();
        s.observe(new,docs(true)).unwrap();assert_eq!(s.acknowledge(t,docs(false)),Err(Fault::Stale));
        assert!(s.snapshot(new).unwrap().dirty());
        let t=s.begin(new,Command::SaveAs,Some(1)).unwrap();
        s.acknowledge(t,docs(false)).unwrap();
        assert!(!s.snapshot(new).unwrap().dirty());
        assert_eq!(s.acknowledge(t,docs(true)),Err(Fault::Stale));
    }
    #[test]fn unknown_completion_and_wrong_targets_fail_closed(){
        let mut s=Sessions::default();let o=s.attach(Workspace::Pdf).unwrap();
        assert_eq!(s.begin(o,Command::Open,None),Err(Fault::UnknownState));
        s.observe(o,docs(true)).unwrap();
        assert_eq!(s.begin(o,Command::Save,None),Err(Fault::InvalidTarget));
        assert_eq!(s.begin(o,Command::Save,Some(9)),Err(Fault::UnknownDocument));
        let t=s.begin(o,Command::CloseDocument,Some(1)).unwrap();
        s.uncertain(t).unwrap();assert_eq!(s.close_state(o),CloseState::Unknown);
        assert_eq!(s.begin(o,Command::Open,None),Err(Fault::UnknownState));
        s.observe(o,docs(true)).unwrap();
        assert_eq!(s.close_state(o),CloseState::DocumentsPresent);
    }
}
