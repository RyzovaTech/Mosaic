//! Toolkit-neutral, host-owned workspace navigation. Native documents stay in the editor.
use crate::Workspace;

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Page { Home, Editor(Workspace) }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum NavError { Unavailable, NotOpen, DocumentsPresent, Busy, Unknown }
/// Must be derived from the authoritative editor immediately before a close.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum CloseState { EmptyAndIdle, DocumentsPresent, Busy, Unknown }
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct NativeDocument {
    pub id:u64,
    pub title:String,
    pub dirty:bool,
}
/// Snapshot only, never a second document/session or an authorization token.
/// IDs are native and session-local; a future durable registry must namespace them.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Snapshot {
    documents:Vec<NativeDocument>,
    active:Option<u64>,
}
impl Snapshot {
    pub fn new(documents:Vec<NativeDocument>,active:Option<u64>)->Option<Self>{
        let mut ids=std::collections::HashSet::new();
        if documents.iter().any(|d|!ids.insert(d.id))||active.is_some_and(|id|!ids.contains(&id)){return None;}
        if documents.is_empty()!=active.is_none(){return None;}
        Some(Self{documents,active})
    }
    pub fn documents(&self)->&[NativeDocument]{&self.documents}
    pub fn active(&self)->Option<u64>{self.active}
    pub fn dirty(&self)->bool{self.documents.iter().any(|d|d.dirty)}
}
pub struct Chrome {
    available:Vec<Workspace>,
    open:Vec<Workspace>,
    active:Page,
}
impl Chrome {
    pub fn new(available:&[Workspace])->Self{
        Self{available:Workspace::ALL.into_iter().filter(|w|available.contains(w)).collect(),open:Vec::new(),active:Page::Home}
    }
    pub fn active(&self)->Page{self.active}
    pub fn open_tabs(&self)->&[Workspace]{&self.open}
    pub fn available(&self,w:Workspace)->bool{self.available.contains(&w)}
    pub fn open(&mut self,w:Workspace)->Result<(),NavError>{
        if !self.available(w){return Err(NavError::Unavailable);}
        if !self.open.contains(&w){self.open.push(w);}
        self.active=Page::Editor(w);Ok(())
    }
    pub fn focus(&mut self,page:Page)->Result<(),NavError>{
        if let Page::Editor(w)=page{if !self.open.contains(&w){return Err(NavError::NotOpen);}}
        self.active=page;Ok(())
    }
    /// Never implicitly closes a document. Closing a workspace with any documents
    /// requires the user to finish closing them in the native editor first.
    pub fn close(&mut self,w:Workspace,state:CloseState)->Result<(),NavError>{
        let index=self.open.iter().position(|x|*x==w).ok_or(NavError::NotOpen)?;
        match state{
            CloseState::DocumentsPresent=>return Err(NavError::DocumentsPresent),
            CloseState::Busy=>return Err(NavError::Busy),
            CloseState::Unknown=>return Err(NavError::Unknown),
            CloseState::EmptyAndIdle=>{}
        }
        self.open.remove(index);
        if self.active==Page::Editor(w){
            self.active=self.open.get(index).or_else(||self.open.last()).copied().map(Page::Editor).unwrap_or(Page::Home);
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn availability_and_no_duplicate_tabs(){
        let mut c=Chrome::new(&[Workspace::Photo,Workspace::Photo,Workspace::Vector]);
        assert_eq!(c.active(),Page::Home);
        assert_eq!(c.open(Workspace::Film),Err(NavError::Unavailable));
        assert_eq!(c.focus(Page::Editor(Workspace::Photo)),Err(NavError::NotOpen));
        c.open(Workspace::Photo).unwrap();c.open(Workspace::Vector).unwrap();c.open(Workspace::Photo).unwrap();
        assert_eq!(c.open_tabs(),&[Workspace::Photo,Workspace::Vector]);assert_eq!(c.active(),Page::Editor(Workspace::Photo));
        c.focus(Page::Home).unwrap();assert_eq!(c.open_tabs().len(),2);
    }
    #[test]fn close_is_conservative_and_focus_is_stable(){
        let mut c=Chrome::new(&Workspace::ALL);
        for w in [Workspace::Photo,Workspace::Vector,Workspace::Film]{c.open(w).unwrap();}
        c.focus(Page::Editor(Workspace::Vector)).unwrap();
        for state in [CloseState::DocumentsPresent,CloseState::Busy,CloseState::Unknown]{assert!(c.close(Workspace::Vector,state).is_err());}
        assert_eq!(c.open_tabs().len(),3);
        c.close(Workspace::Photo,CloseState::EmptyAndIdle).unwrap();assert_eq!(c.active(),Page::Editor(Workspace::Vector));
        c.close(Workspace::Vector,CloseState::EmptyAndIdle).unwrap();assert_eq!(c.active(),Page::Editor(Workspace::Film));
        c.close(Workspace::Film,CloseState::EmptyAndIdle).unwrap();assert_eq!(c.active(),Page::Home);
    }
    #[test]fn snapshot_rejects_duplicate_and_unknown_ids(){
        let a=NativeDocument{id:8,title:"Native".into(),dirty:true};
        assert!(Snapshot::new(vec![a.clone(),a.clone()],Some(8)).is_none());
        assert!(Snapshot::new(vec![a.clone()],Some(9)).is_none());
        assert!(Snapshot::new(vec![a.clone()],None).is_none());
        let s=Snapshot::new(vec![a],Some(8)).unwrap();assert_eq!(s.active(),Some(8));assert!(s.dirty());assert_eq!(s.documents().len(),1);
        assert!(Snapshot::new(vec![],None).is_some());
    }
}
