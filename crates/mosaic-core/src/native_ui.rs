//! Native host UI boundary. Document identities are session-local; never turn a
//! picker result or a tab snapshot into unrestricted filesystem/IPC authority.
use crate::{Workspace,file_admission::{PickPurpose,SelectedFile}};
use std::{io,path::PathBuf};

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct NativeTabs{pub active:Option<u64>,pub ids:Vec<u64>}
/// Strict bounded local fixture snapshot, with no paths or document content.
pub fn parse_native_tabs(record:&str)->Result<Option<NativeTabs>,&'static str>{
    if record.len()>4096{return Err("oversized tab record");}
    if record=="unsupported\n"{return Ok(None);}
    let mut fields=record.split_whitespace();
    let active=match fields.next().ok_or("missing active tab")?{
        "-"=>None,v=>Some(v.parse::<u64>().map_err(|_|"invalid active tab")?)
    };
    let mut ids=Vec::new();
    for value in fields{
        let id=value.parse::<u64>().map_err(|_|"invalid tab id")?;
        if ids.len()>=128||ids.contains(&id){return Err("duplicate or excess tabs");}
        ids.push(id);
    }
    if active.is_none()!=ids.is_empty()||active.is_some_and(|id|!ids.contains(&id)){return Err("invalid active identity");}
    Ok(Some(NativeTabs{active,ids}))
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum FocusOwner{Chrome,Native(Workspace)}
/// Native editors own ordinary keyboard, menu, clipboard and IME events. The
/// shell must not synthesize or broadcast them. Modal chooser/Home/fault/startup
/// all own chrome focus. This is a routing decision, not an IME/clipboard bridge.
pub fn focus_owner(active:Option<Workspace>,chooser:bool,blocked:bool,ready:bool)->FocusOwner{
    if chooser||blocked||!ready{return FocusOwner::Chrome;}
    active.map_or(FocusOwner::Chrome,FocusOwner::Native)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct PickerContext{pub workspace:Workspace,pub generation:u64,pub native_id:Option<u64>,pub purpose:PickPurpose}
/// One outstanding explicit user selection. Bind completion to the same native
/// owner/document; cancellation, workspace change or owner replacement grants
/// no path. The host calls this only from a trusted platform dialog callback.
#[derive(Default)]
pub struct Picker{next:u64,pending:Option<(u64,PickerContext)>}
impl Picker{
    pub fn begin(&mut self,context:PickerContext)->io::Result<u64>{
        if self.pending.is_some(){return Err(io::Error::other("picker busy"));}
        self.next=self.next.checked_add(1).ok_or_else(||io::Error::other("picker sequence exhausted"))?;
        self.pending=Some((self.next,context));Ok(self.next)
    }
    pub fn cancel(&mut self){self.pending=None;}
    pub fn complete(&mut self,seq:u64,current:PickerContext,selected:Option<PathBuf>)->io::Result<Option<SelectedFile>>{
        let Some((expected,context))=self.pending else{return Err(io::Error::other("no pending picker"));};
        if seq!=expected{return Err(io::Error::other("stale picker callback"));}
        self.pending=None;
        if current!=context{return Err(io::Error::other("native selection owner changed"));}
        selected.map(|p|SelectedFile::from_picker(context.workspace,context.purpose,p)).transpose()
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn strict_tab_projection(){
        assert_eq!(parse_native_tabs("2 1 2\n").unwrap().unwrap().ids,vec![1,2]);
        assert_eq!(parse_native_tabs("- \n").unwrap().unwrap().active,None);
        assert_eq!(parse_native_tabs("unsupported\n"),Ok(None));
        for bad in ["2 1\n","1 1 1\n","- 1\n","1\n","1 /tmp/x\n",""]{assert!(parse_native_tabs(bad).is_err());}
    }
    #[test]fn focus_is_exclusive_for_all_seven(){
        for w in Workspace::ALL{
            assert_eq!(focus_owner(Some(w),false,false,true),FocusOwner::Native(w));
            for (chooser,blocked,ready) in [(true,false,true),(false,true,true),(false,false,false)]{
                assert_eq!(focus_owner(Some(w),chooser,blocked,ready),FocusOwner::Chrome);
            }
        }
        assert_eq!(focus_owner(None,false,false,true),FocusOwner::Chrome);
    }
    #[test]fn picker_rejects_stale_owner_and_cancelled_callbacks(){
        let mut p=Picker::default();
        let c=PickerContext{workspace:Workspace::Photo,generation:1,native_id:Some(4),purpose:PickPurpose::SaveNew};
        let id=p.begin(c).unwrap();assert!(p.begin(c).is_err());
        assert!(p.complete(id+1,c,None).is_err());
        let other=PickerContext{generation:2,..c};
        assert!(p.complete(id,other,None).is_err());
        let id=p.begin(c).unwrap();assert!(p.complete(id,c,None).unwrap().is_none());
        let id=p.begin(c).unwrap();p.cancel();assert!(p.complete(id,c,None).is_err());
        let id=p.begin(c).unwrap();assert!(p.complete(id,c,Some(PathBuf::from("relative"))).is_err());
    }
}
