//! Host-local Live Linking coordinator. A graph plan is not a native commit.
//! Only native acknowledgments can advance the target. Failed/unknown outcomes
//! must never trigger a blind replay. No filesystem or network authority here.
use crate::{Workspace,universal_project::{UniversalProject,NodeId,NodeKind,LinkId,LinkMode,Representation,RefreshPlan,Fault as GraphFault}};
use std::collections::BTreeSet;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Capability{SameWorkspace,NativeCandidate,NotQualified}
/// All seven engines represented; only the explicitly implemented directed
/// Photo PNG -> Film adapter is admitted in this private runtime candidate.
pub fn compatibility(source:Workspace,target:Workspace,format:Representation)->Capability{
    if source==target{return Capability::SameWorkspace;}
    if (source,target,format)==(Workspace::Photo,Workspace::Film,Representation::Png){Capability::NativeCandidate}else{Capability::NotQualified}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Fault{Graph(GraphFault),Unsupported,Busy,Paused,MissingSource,Conflict,Unknown,Stale,Exhausted}
impl From<GraphFault> for Fault{fn from(e:GraphFault)->Self{Self::Graph(e)}}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Ticket{serial:u64,plan:RefreshPlan}
impl Ticket{pub fn plan(&self)->&RefreshPlan{&self.plan}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Completion{Committed,RefusedBeforeMutation,Unknown}
pub struct Coordinator{
    graph:UniversalProject,enabled:bool,paused:BTreeSet<LinkId>,inflight:Option<Ticket>,
    unknown:bool,serial:u64,
}
impl Coordinator{
    pub fn new(graph:UniversalProject)->Self{Self{graph,enabled:true,paused:BTreeSet::new(),inflight:None,unknown:false,serial:0}}
    pub fn graph(&self)->&UniversalProject{&self.graph}
    pub fn enabled(&self)->bool{self.enabled}
    pub fn paused(&self,id:LinkId)->bool{self.paused.contains(&id)}
    pub fn unknown(&self)->bool{self.unknown}
    fn idle(&self)->Result<(),Fault>{
        if self.unknown{return Err(Fault::Unknown);}
        if self.inflight.is_some(){return Err(Fault::Busy);}
        Ok(())
    }
    pub fn set_enabled(&mut self,enabled:bool)->Result<(),Fault>{self.idle()?;self.enabled=enabled;Ok(())}
    pub fn set_paused(&mut self,id:LinkId,paused:bool)->Result<(),Fault>{
        self.idle()?;
        let l=self.graph.link(id).ok_or(GraphFault::Missing)?;
        if l.mode()!=LinkMode::Live{return Err(Fault::Unsupported);}
        if paused{self.paused.insert(id);}else{self.paused.remove(&id);}
        Ok(())
    }
    pub fn connect(&mut self,source:NodeId,target:NodeId,format:Representation)->Result<LinkId,Fault>{
        self.idle()?;
        let (Some(s),Some(t))=(self.graph.node(source),self.graph.node(target))else{return Err(GraphFault::Missing.into());};
        match (s.kind(),t.kind()){
            (NodeKind::Document(a),NodeKind::Document(b)) if compatibility(a,b,format)==Capability::NativeCandidate=>{},
            _=>return Err(Fault::Unsupported),
        }
        Ok(self.graph.link_live(source,target,format)?)
    }
    pub fn publish(&mut self,node:NodeId,expected:u64,title:&str,path:&str)->Result<u64,Fault>{
        self.idle()?;
        let mut candidate=self.graph.clone();
        candidate.relocate(node,title,path)?;
        let revision=candidate.record_commit(node,expected)?;
        self.graph=candidate;Ok(revision)
    }
    pub fn freeze(&mut self,id:LinkId)->Result<(),Fault>{self.idle()?;self.graph.freeze_link(id)?;self.paused.remove(&id);Ok(())}
    /// Unlink metadata only, never delete an imported asset or native document.
    /// Caller must retain its independent destination representation.
    pub fn independent(&mut self,id:LinkId)->Result<(),Fault>{self.idle()?;self.graph.unlink(id)?;self.paused.remove(&id);Ok(())}
    pub fn begin(&mut self,target:NodeId,source_present:bool,target_clean:bool)->Result<Option<Ticket>,Fault>{
        self.idle()?;
        if !self.enabled{return Err(Fault::Paused);}
        let Some(plan)=self.graph.ready_updates().into_iter().find(|p|p.target()==target)else{return Ok(None);};
        if plan.inputs().iter().any(|i|self.paused.contains(&i.link)){return Err(Fault::Paused);}
        if !source_present{return Err(Fault::MissingSource);}
        if !target_clean{return Err(Fault::Conflict);}
        // Re-check even restored graph metadata against the current adapter capability.
        let t=self.graph.node(target).ok_or(GraphFault::Missing)?;
        for i in plan.inputs(){
            let s=self.graph.node(i.source).ok_or(GraphFault::Missing)?;
            if !matches!((s.kind(),t.kind()),(NodeKind::Document(a),NodeKind::Document(b)) if compatibility(a,b,i.representation)==Capability::NativeCandidate){return Err(Fault::Unsupported);}
        }
        self.graph.validate_refresh(&plan)?;
        // Preflight revision/epoch exhaustion before sending native mutation.
        let mut candidate=self.graph.clone();candidate.acknowledge_refresh(&plan)?;
        self.serial=self.serial.checked_add(1).ok_or(Fault::Exhausted)?;
        let t=Ticket{serial:self.serial,plan};self.inflight=Some(t.clone());Ok(Some(t))
    }
    pub fn complete(&mut self,ticket:&Ticket,outcome:Completion)->Result<(),Fault>{
        if self.inflight.as_ref()!=Some(ticket){return Err(Fault::Stale);}
        match outcome{
            Completion::Committed=>{
                if let Err(e)=self.graph.acknowledge_refresh(&ticket.plan){self.unknown=true;self.inflight=None;return Err(e.into());}
            }
            Completion::RefusedBeforeMutation=>{},
            Completion::Unknown=>{self.unknown=true;},
        }
        self.inflight=None;Ok(())
    }
    pub fn relocate_committed(&mut self,node:NodeId,title:&str,path:&str)->Result<(),Fault>{self.idle()?;Ok(self.graph.relocate(node,title,path)?)}
}
#[cfg(test)]
mod tests{
    use super::*;
    fn pair()->(Coordinator,NodeId,NodeId,LinkId){
        let mut p=UniversalProject::new(42,"Proof").unwrap();
        let s=p.register(NodeKind::Document(Workspace::Photo),"Source","source.pcraft").unwrap();
        let t=p.register(NodeKind::Document(Workspace::Film),"Target","target.fcproj").unwrap();
        let mut c=Coordinator::new(p);let l=c.connect(s,t,Representation::Png).unwrap();(c,s,t,l)
    }
    #[test]fn matrix_fails_closed_for_unqualified_routes(){
        let mut n=0;
        for s in Workspace::ALL{for t in Workspace::ALL{for f in [Representation::Png,Representation::Svg,Representation::Wav,Representation::Mp4,Representation::Pdf]{
            if compatibility(s,t,f)==Capability::NativeCandidate{n+=1;assert_eq!((s,t,f),(Workspace::Photo,Workspace::Film,Representation::Png));}
        }}}
        assert_eq!(n,1);
    }
    #[test]fn pause_missing_conflict_ack_and_snapshot(){
        let(mut c,s,t,l)=pair();
        c.set_enabled(false).unwrap();assert_eq!(c.begin(t,true,true),Err(Fault::Paused));
        c.set_enabled(true).unwrap();c.set_paused(l,true).unwrap();assert_eq!(c.begin(t,true,true),Err(Fault::Paused));
        c.set_paused(l,false).unwrap();assert_eq!(c.begin(t,false,true),Err(Fault::MissingSource));
        assert_eq!(c.begin(t,true,false),Err(Fault::Conflict));assert_eq!(c.freeze(l),Err(Fault::Graph(GraphFault::Blocked)));
        let a=c.begin(t,true,true).unwrap().unwrap();
        assert_eq!(c.set_enabled(false),Err(Fault::Busy));assert_eq!(c.publish(s,1,"S","second.pcraft"),Err(Fault::Busy));
        c.complete(&a,Completion::RefusedBeforeMutation).unwrap();assert_eq!(c.graph().link(l).unwrap().applied_revision(),0);
        let b=c.begin(t,true,true).unwrap().unwrap();assert_eq!(c.complete(&a,Completion::Committed),Err(Fault::Stale));
        c.complete(&b,Completion::Committed).unwrap();assert_eq!(c.graph().link(l).unwrap().applied_revision(),1);
        c.publish(s,1,"S","second.pcraft").unwrap();c.freeze(l).unwrap();
        assert_eq!(c.graph().link(l).unwrap().applied_revision(),1);assert_eq!(c.graph().link(l).unwrap().mode(),LinkMode::Snapshot);
        assert!(c.begin(t,true,true).unwrap().is_none());c.independent(l).unwrap();assert!(c.graph().link(l).is_none());
    }
    #[test]fn uncertain_completion_blocks_mutation_and_replay(){
        let(mut c,_,t,l)=pair();let ticket=c.begin(t,true,true).unwrap().unwrap();
        c.complete(&ticket,Completion::Unknown).unwrap();assert!(c.unknown());
        assert_eq!(c.begin(t,true,true),Err(Fault::Unknown));assert_eq!(c.independent(l),Err(Fault::Unknown));
        assert_eq!(c.graph().link(l).unwrap().applied_revision(),0);
    }
}
