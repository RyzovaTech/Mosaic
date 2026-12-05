//! Toolkit-independent host/surface lifecycle metadata. No GPU handle or IPC implementation.
use crate::Workspace;

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct SurfaceId { pub workspace:Workspace, generation:u64 }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum SurfaceError { AlreadyAttached, Missing, Stale, Background, InvalidExtent, InvalidSequence, Exhausted }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Extent { pub width:u32, pub height:u32 }
impl Extent{
    fn valid(self)->bool{self.width>0&&self.height>0&&self.width<=8192&&self.height<=8192&&u64::from(self.width)*u64::from(self.height)<=16_777_216}
}
#[derive(Debug)]
struct Entry { id:SurfaceId, extent:Extent, last_frame:u64 }
#[derive(Default)]
pub struct SurfaceRegistry { entries:Vec<Entry>, next:u64, focused:Option<SurfaceId> }
impl SurfaceRegistry {
    pub fn attach(&mut self,workspace:Workspace,extent:Extent)->Result<SurfaceId,SurfaceError>{
        if !extent.valid(){return Err(SurfaceError::InvalidExtent);}
        if self.entries.iter().any(|e|e.id.workspace==workspace){return Err(SurfaceError::AlreadyAttached);}
        self.next=self.next.checked_add(1).ok_or(SurfaceError::Exhausted)?;
        let id=SurfaceId{workspace,generation:self.next};
        self.entries.push(Entry{id,extent,last_frame:0});Ok(id)
    }
    fn entry(&self,id:SurfaceId)->Result<&Entry,SurfaceError>{
        let e=self.entries.iter().find(|e|e.id.workspace==id.workspace).ok_or(SurfaceError::Missing)?;
        if e.id!=id{return Err(SurfaceError::Stale);}Ok(e)
    }
    fn entry_mut(&mut self,id:SurfaceId)->Result<&mut Entry,SurfaceError>{
        self.entry(id)?;Ok(self.entries.iter_mut().find(|e|e.id==id).expect("validated entry"))
    }
    pub fn focus(&mut self,id:Option<SurfaceId>)->Result<(),SurfaceError>{
        if let Some(id)=id{self.entry(id)?;}self.focused=id;Ok(())
    }
    pub fn accepts_input(&self,id:SurfaceId)->Result<(),SurfaceError>{
        self.entry(id)?;
        if self.focused!=Some(id){return Err(SurfaceError::Background);}Ok(())
    }
    pub fn resize(&mut self,id:SurfaceId,extent:Extent)->Result<(),SurfaceError>{
        if !extent.valid(){return Err(SurfaceError::InvalidExtent);}
        self.entry_mut(id)?.extent=extent;Ok(())
    }
    /// Accept metadata only; this does not receive, render, or authorize a GPU buffer.
    pub fn frame(&mut self,id:SurfaceId,seq:u64,extent:Extent)->Result<(),SurfaceError>{
        let e=self.entry_mut(id)?;
        if extent!=e.extent{return Err(SurfaceError::InvalidExtent);}
        if seq<=e.last_frame{return Err(SurfaceError::InvalidSequence);}
        e.last_frame=seq;Ok(())
    }
    /// Call only after acknowledged native session close and teardown.
    pub fn detach(&mut self,id:SurfaceId)->Result<(),SurfaceError>{self.remove(id)}
    /// Native owner is known to have exited, but no clean document close is implied.
    pub fn abandon(&mut self,id:SurfaceId)->Result<(),SurfaceError>{self.remove(id)}
    fn remove(&mut self,id:SurfaceId)->Result<(),SurfaceError>{
        self.entry(id)?;
        self.entries.retain(|e|e.id!=id);
        if self.focused==Some(id){self.focused=None;}Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    const E:Extent=Extent{width:1280,height:720};
    #[test]fn focus_and_generation_are_isolated(){
        let mut r=SurfaceRegistry::default();let a=r.attach(Workspace::Photo,E).unwrap();let b=r.attach(Workspace::Film,E).unwrap();
        assert_eq!(r.attach(Workspace::Photo,E),Err(SurfaceError::AlreadyAttached));
        r.focus(Some(a)).unwrap();assert!(r.accepts_input(a).is_ok());assert_eq!(r.accepts_input(b),Err(SurfaceError::Background));
        r.focus(Some(b)).unwrap();assert_eq!(r.accepts_input(a),Err(SurfaceError::Background));
        r.detach(a).unwrap();let c=r.attach(Workspace::Photo,E).unwrap();assert_ne!(a,c);
        assert_eq!(r.focus(Some(a)),Err(SurfaceError::Stale));assert!(r.accepts_input(b).is_ok());
    }
    #[test]fn frame_order_and_resize(){
        let mut r=SurfaceRegistry::default();let a=r.attach(Workspace::Vector,E).unwrap();
        assert!(r.frame(a,1,E).is_ok());assert_eq!(r.frame(a,1,E),Err(SurfaceError::InvalidSequence));
        assert_eq!(r.resize(a,Extent{width:8192,height:8192}),Err(SurfaceError::InvalidExtent));
        let small=Extent{width:800,height:600};r.resize(a,small).unwrap();
        assert_eq!(r.frame(a,2,E),Err(SurfaceError::InvalidExtent));assert!(r.frame(a,2,small).is_ok());
    }
}
