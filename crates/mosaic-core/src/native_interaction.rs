//! Shared native interaction ownership. Toolkit events remain inside their
//! authoritative editor. No clipboard contents are stored by this controller.
use crate::{Workspace,surface::SurfaceId};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Intent{Open,Save,SaveAs,Close,Copy,Paste,Undo,Redo}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Modal{Open,SaveAs}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Fault{NoEditor,Busy,Stale,Exhausted}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct DialogTicket{owner:SurfaceId,serial:u64,modal:Modal}
impl DialogTicket{pub fn owner(self)->SurfaceId{self.owner}pub fn modal(self)->Modal{self.modal}}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Routed{pub owner:SurfaceId,pub intent:Intent}
#[derive(Default)]
pub struct Interaction{focused:Option<SurfaceId>,dialog:Option<DialogTicket>,ime:Option<SurfaceId>,serial:u64}
impl Interaction{
    pub fn focus(&self)->Option<SurfaceId>{self.focused}
    /// Returns the previous IME owner requiring native cancellation, never commit.
    /// A modal prevents selecting a different editor until result/cancellation.
    pub fn set_focus(&mut self,owner:Option<SurfaceId>)->Result<Option<SurfaceId>,Fault>{
        if self.dialog.is_some()&&owner!=self.focused{return Err(Fault::Busy);}
        if self.focused==owner{return Ok(None);}
        self.focused=owner;Ok(self.ime.take())
    }
    pub fn route(&self,intent:Intent)->Result<Routed,Fault>{
        if self.dialog.is_some(){return Err(Fault::Busy);}
        Ok(Routed{owner:self.focused.ok_or(Fault::NoEditor)?,intent})
    }
    pub fn begin_ime(&mut self,owner:SurfaceId)->Result<(),Fault>{
        if self.dialog.is_some(){return Err(Fault::Busy);}
        if self.focused!=Some(owner){return Err(Fault::Stale);}
        self.ime=Some(owner);Ok(())
    }
    pub fn finish_ime(&mut self,owner:SurfaceId)->Result<(),Fault>{
        if self.ime!=Some(owner)||self.focused!=Some(owner){return Err(Fault::Stale);}
        self.ime=None;Ok(())
    }
    /// A real native dialog must be owned by the focused editor, with no active
    /// composition. Toolkit must explicitly cancel IME before starting this.
    pub fn begin_dialog(&mut self,modal:Modal)->Result<DialogTicket,Fault>{
        if self.dialog.is_some()||self.ime.is_some(){return Err(Fault::Busy);}
        let owner=self.focused.ok_or(Fault::NoEditor)?;
        self.serial=self.serial.checked_add(1).ok_or(Fault::Exhausted)?;
        let t=DialogTicket{owner,serial:self.serial,modal};self.dialog=Some(t);Ok(t)
    }
    /// Same method for selection or cancel: only the current exact ticket is valid.
    pub fn finish_dialog(&mut self,ticket:DialogTicket)->Result<Workspace,Fault>{
        if self.dialog!=Some(ticket)||self.focused!=Some(ticket.owner){return Err(Fault::Stale);}
        self.dialog=None;Ok(ticket.owner.workspace)
    }
    /// Lost native generation invalidates delayed callbacks and composition.
    pub fn owner_lost(&mut self,owner:SurfaceId){
        if self.dialog.is_some_and(|t|t.owner==owner){self.dialog=None;}
        if self.ime==Some(owner){self.ime=None;}
        if self.focused==Some(owner){self.focused=None;}
    }
}
#[cfg(test)]
mod tests{
    use super::*;use crate::surface::{SurfaceRegistry,Extent};
    #[test]fn route_and_modal_cannot_cross_editor_generations(){
        let mut r=SurfaceRegistry::default();let size=Extent{width:640,height:480};
        let a=r.attach(Workspace::Photo,size).unwrap();let b=r.attach(Workspace::Film,size).unwrap();
        let mut c=Interaction::default();assert_eq!(c.route(Intent::Paste),Err(Fault::NoEditor));
        c.set_focus(Some(a)).unwrap();assert_eq!(c.route(Intent::Copy).unwrap().owner,a);
        c.begin_ime(a).unwrap();assert_eq!(c.begin_dialog(Modal::Open),Err(Fault::Busy));
        assert_eq!(c.set_focus(Some(b)),Ok(Some(a)));assert_eq!(c.finish_ime(a),Err(Fault::Stale));
        let old=c.begin_dialog(Modal::Open).unwrap();assert_eq!(c.set_focus(Some(a)),Err(Fault::Busy));
        assert_eq!(c.route(Intent::Paste),Err(Fault::Busy));c.owner_lost(b);r.abandon(b).unwrap();
        let b2=r.attach(Workspace::Film,size).unwrap();c.set_focus(Some(b2)).unwrap();
        let new=c.begin_dialog(Modal::SaveAs).unwrap();assert_eq!(c.finish_dialog(old),Err(Fault::Stale));
        assert_eq!(c.finish_dialog(new),Ok(Workspace::Film));assert_eq!(c.route(Intent::Save).unwrap().owner,b2);
    }
}
