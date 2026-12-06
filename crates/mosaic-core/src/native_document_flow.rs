//! Ordered native document admission, save and close contract. The host owns
//! the lifecycle; adapters own actual document data and native persistence.
//! No native mutation is acknowledged on refusal. This is not an IPC authority.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Stage{Open,Edited,Saved,Reopened,Closed}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Action{Edit,SaveNew,OpenSelected,Close}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Fault{Order,Dirty,NotClean}
#[derive(Debug)]
pub struct Flow{stage:Stage}
impl Default for Flow{fn default()->Self{Self{stage:Stage::Open}}}
impl Flow{
    pub fn stage(&self)->Stage{self.stage}
    pub fn check(&self,action:Action,dirty:bool)->Result<(),Fault>{
        if matches!(action,Action::OpenSelected|Action::Close)&&dirty{return Err(Fault::Dirty);}
        if matches!((self.stage,action),(Stage::Open,Action::Edit)|(Stage::Edited,Action::SaveNew)|(Stage::Saved,Action::OpenSelected)|(Stage::Reopened,Action::Close)){Ok(())}else{Err(Fault::Order)}
    }
    /// Call after the original native operation successfully acknowledged.
    /// On failed operations leave the stage unchanged; recovery stays with adapter.
    pub fn complete(&mut self,action:Action,dirty:bool)->Result<(),Fault>{
        if action!=Action::Edit&&dirty{return Err(Fault::NotClean);}
        self.check(action,false)?;
        self.stage=match action{Action::Edit=>Stage::Edited,Action::SaveNew=>Stage::Saved,Action::OpenSelected=>Stage::Reopened,Action::Close=>Stage::Closed};
        Ok(())
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn dirty_and_out_of_order_operations_refuse_without_advancing(){
        let mut f=Flow::default();assert_eq!(f.check(Action::Close,true),Err(Fault::Dirty));
        assert_eq!(f.check(Action::OpenSelected,false),Err(Fault::Order));
        f.complete(Action::Edit,true).unwrap();assert_eq!(f.check(Action::OpenSelected,true),Err(Fault::Dirty));
        assert_eq!(f.complete(Action::SaveNew,true),Err(Fault::NotClean));assert_eq!(f.stage(),Stage::Edited);
        f.complete(Action::SaveNew,false).unwrap();f.complete(Action::OpenSelected,false).unwrap();
        assert_eq!(f.check(Action::Close,true),Err(Fault::Dirty));f.complete(Action::Close,false).unwrap();
        assert_eq!(f.check(Action::Edit,false),Err(Fault::Order));
    }
}
