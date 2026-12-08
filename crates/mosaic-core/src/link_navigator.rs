//! UI-independent navigation and command availability. No synthetic connection
//! is created by selection, hover, or keyboard movement.
use crate::{Workspace,live_linking::{compatibility,Capability},universal_project::Representation};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Route{pub source:Workspace,pub target:Workspace}
impl Route{
    pub fn candidate(self)->bool{compatibility(self.source,self.target,Representation::Png)==Capability::NativeCandidate}
    pub fn suggested(source:Workspace)->Option<Self>{
        Workspace::ALL.into_iter().map(|target|Self{source,target}).find(|r|r.candidate())
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Status{SameWorkspace,Unavailable,Available,Pending,Current,Paused,Missing,Conflict,Unknown,Snapshot,Independent,Updating}
impl Status{
    pub fn label(self)->&'static str{match self{
        Self::SameWorkspace=>"Same workspace",Self::Unavailable=>"Not supported yet",Self::Available=>"Available",
        Self::Pending=>"Update pending",Self::Current=>"Up to date",Self::Paused=>"Paused",
        Self::Missing=>"Missing source",Self::Conflict=>"Target needs attention",Self::Unknown=>"Check connection",
        Self::Snapshot=>"Snapshot",Self::Independent=>"Independent",Self::Updating=>"Updating",
    }}
    pub fn symbol(self)->&'static str{match self{
        Self::SameWorkspace=>"—",Self::Unavailable=>"·",Self::Available=>"+",Self::Pending=>"…",
        Self::Current=>"OK",Self::Paused=>"II",Self::Missing|Self::Conflict|Self::Unknown=>"!",
        Self::Snapshot=>"S",Self::Independent=>"I",Self::Updating=>"…",
    }}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ConnectionView{
    pub exists:bool,pub snapshot:bool,pub applied:u64,pub source_revision:u64,
    pub enabled:bool,pub paused:bool,pub missing:bool,pub conflict:bool,pub unknown:bool,pub busy:bool,
}
impl ConnectionView{
    pub fn status(self)->Status{
        if self.unknown{return Status::Unknown;}
        if !self.exists{return Status::Independent;}
        if self.busy{return Status::Updating;}
        if self.snapshot{return Status::Snapshot;}
        if self.conflict{return Status::Conflict;}
        if !self.enabled||self.paused{return Status::Paused;}
        if self.missing{return Status::Missing;}
        if self.applied!=self.source_revision{Status::Pending}else{Status::Current}
    }
    pub fn can_pause(self)->bool{self.exists&&!self.snapshot&&!self.busy&&!self.unknown&&!self.conflict}
    pub fn can_freeze(self)->bool{self.can_pause()&&self.applied>0}
    pub fn can_independent(self)->bool{self.exists&&!self.busy&&!self.unknown&&!self.conflict&&self.applied>0}
}
pub fn route_status(route:Route,connection:Option<ConnectionView>)->Status{
    if route.source==route.target{return Status::SameWorkspace;}
    if !route.candidate(){return Status::Unavailable;}
    connection.map_or(Status::Available,ConnectionView::status)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Direction{Left,Right,Up,Down}
#[derive(Clone,Copy,Debug)]
pub struct Navigator{pub selected:Route,pub context_open:bool}
impl Navigator{
    pub fn new(source:Workspace)->Self{
        Self{selected:Route::suggested(source).unwrap_or(Route{source,target:source}),context_open:false}
    }
    pub fn select(&mut self,route:Route){self.selected=route;self.context_open=false;}
    pub fn step(&mut self,d:Direction){
        let index=|w|Workspace::ALL.iter().position(|v|*v==w).unwrap();
        let (mut s,mut t)=(index(self.selected.source),index(self.selected.target));
        match d{Direction::Left=>t=t.saturating_sub(1),Direction::Right=>t=(t+1).min(6),Direction::Up=>s=s.saturating_sub(1),Direction::Down=>s=(s+1).min(6)}
        self.select(Route{source:Workspace::ALL[s],target:Workspace::ALL[t]});
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn suggestions_and_navigation_do_not_invent_routes(){
        let mut n=Navigator::new(Workspace::Photo);assert_eq!(n.selected.target,Workspace::Film);
        n.context_open=true;n.step(Direction::Right);assert_eq!(n.selected.target,Workspace::Effects);
        assert!(!n.context_open);assert_eq!(route_status(n.selected,None),Status::Unavailable);
        n.step(Direction::Left);assert_eq!(route_status(n.selected,None),Status::Available);
        for w in Workspace::ALL{assert_eq!(Route::suggested(w).is_some(),w==Workspace::Photo);}
    }
    #[test]fn status_and_commands_follow_native_acknowledgment(){
        let mut v=ConnectionView{exists:true,snapshot:false,applied:0,source_revision:1,enabled:true,paused:false,missing:false,conflict:false,unknown:false,busy:false};
        assert_eq!(v.status(),Status::Pending);assert!(!v.can_freeze());assert!(!v.can_independent());
        v.applied=1;assert_eq!(v.status(),Status::Current);assert!(v.can_freeze());
        v.enabled=false;assert_eq!(v.status(),Status::Paused);
        v.snapshot=true;assert_eq!(v.status(),Status::Snapshot);assert!(!v.can_pause());
        v.exists=false;assert_eq!(v.status(),Status::Independent);
        v.unknown=true;assert_eq!(v.status(),Status::Unknown);assert!(!v.can_independent());
    }
}
