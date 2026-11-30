//! Stable local tab IDs and independent workspace selection.
use mosaic_core::Workspace;
pub const MAX_TABS:usize=14;
pub const MAX_PER_WORKSPACE:usize=4;
#[derive(Debug,Clone,Copy,PartialEq,Eq,Hash)]
pub struct TabId(u64);
impl TabId{pub fn value(self)->u64{self.0}}
pub struct Tab<T>{pub id:TabId,pub workspace:Workspace,pub data:T}
pub struct Tabs<T>{items:Vec<Tab<T>>,selected:[Option<TabId>;7],next:u64}
impl<T> Default for Tabs<T>{fn default()->Self{Self{items:Vec::new(),selected:[None;7],next:1}}}
fn index(w:Workspace)->usize{Workspace::ALL.iter().position(|&v|v==w).expect("known workspace")}
impl<T> Tabs<T>{
    pub fn items(&self)->&[Tab<T>]{&self.items}
    pub fn items_mut(&mut self)->&mut [Tab<T>]{&mut self.items}
    pub fn active(&self,w:Workspace)->Option<TabId>{self.selected[index(w)]}
    pub fn can_add(&self,w:Workspace)->bool{self.items.len()<MAX_TABS&&self.items.iter().filter(|t|t.workspace==w).count()<MAX_PER_WORKSPACE&&self.next<u64::MAX}
    pub fn add(&mut self,w:Workspace,data:T)->Result<TabId,&'static str>{
        if !self.can_add(w){return Err("Experimental tab limit reached.");}
        let id=TabId(self.next);self.next+=1;self.items.push(Tab{id,workspace:w,data});self.selected[index(w)]=Some(id);Ok(id)
    }
    pub fn get_mut(&mut self,id:TabId)->Option<&mut T>{self.items.iter_mut().find(|t|t.id==id).map(|t|&mut t.data)}
    pub fn focus(&mut self,id:TabId)->Option<Workspace>{let w=self.items.iter().find(|t|t.id==id)?.workspace;self.selected[index(w)]=Some(id);Some(w)}
    // Caller verifies document close and worker shutdown before removing.
    pub fn remove(&mut self,id:TabId)->Option<T>{
        let i=self.items.iter().position(|t|t.id==id)?;let tab=self.items.remove(i);let w=tab.workspace;
        if self.active(w)==Some(id){self.selected[index(w)]=self.items[i..].iter().find(|t|t.workspace==w).or_else(||self.items[..i].iter().rev().find(|t|t.workspace==w)).map(|t|t.id);}
        Some(tab.data)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn independent_focus_and_monotonic_ids(){
        let mut t=Tabs::default();let a=t.add(Workspace::Photo,1).unwrap();let b=t.add(Workspace::Photo,2).unwrap();let f=t.add(Workspace::Film,3).unwrap();let c=t.add(Workspace::Photo,4).unwrap();
        assert_eq!(t.focus(b),Some(Workspace::Photo));assert_eq!(t.active(Workspace::Film),Some(f));
        assert_eq!(t.remove(b),Some(2));assert_eq!(t.active(Workspace::Photo),Some(c));
        assert_eq!(t.remove(c),Some(4));assert_eq!(t.active(Workspace::Photo),Some(a));assert_eq!(t.focus(b),None);assert_ne!(t.add(Workspace::Photo,5).unwrap(),b);
    }
    #[test]
    fn bounded_tabs_and_background_close(){
        let mut t=Tabs::default();let a=t.add(Workspace::Photo,0).unwrap();
        for _ in 1..MAX_PER_WORKSPACE{t.add(Workspace::Photo,0).unwrap();}
        assert!(!t.can_add(Workspace::Photo));let active=t.active(Workspace::Photo);t.remove(a);assert_eq!(t.active(Workspace::Photo),active);
        for w in Workspace::ALL{while t.can_add(w){t.add(w,0).unwrap();}}
        assert_eq!(t.items().len(),MAX_TABS);assert!(Workspace::ALL.iter().all(|&w|!t.can_add(w)));
    }
}
