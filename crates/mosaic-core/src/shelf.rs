//! Local-only shelf and command index. IDs are scoped to a project. Search
//! returns typed metadata, never an executable path or arbitrary command.
use crate::{Workspace,universal_project::{UniversalProject,NodeId,NodeKind,AssetKind}};
use std::collections::{BTreeSet,VecDeque};
const MAX_RECENT:usize=24;
const MAX_PINNED:usize=64;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Filter{All,Documents,Assets,Pinned,Recent}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Command{Home,Links,Shelf,LinkArtwork}
impl Command{
    pub const ALL:[Self;4]=[Self::Home,Self::Links,Self::Shelf,Self::LinkArtwork];
    pub fn label(self)->&'static str{match self{
        Self::Home=>"Go to Home",Self::Links=>"Open Live Link Navigator",
        Self::Shelf=>"Open project Shelf",Self::LinkArtwork=>"Link Photo artwork to Film",
    }}
    pub fn available(self,ctx:Context)->bool{match self{
        Self::Home=>ctx.idle,Self::Links=>ctx.idle&&ctx.links,
        Self::Shelf=>ctx.idle&&ctx.project,Self::LinkArtwork=>ctx.idle&&ctx.can_link,
    }}
}
#[derive(Clone,Copy,Debug,Default)]
pub struct Context{pub idle:bool,pub links:bool,pub project:bool,pub can_link:bool}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Item{pub id:NodeId,pub title:String,pub kind:NodeKind,pub pinned:bool}
impl Item{
    pub fn category(&self)->&'static str{match self.kind{
        NodeKind::Document(w)=>w.name(),
        NodeKind::Asset(AssetKind::Raster)=>"Raster image",
        NodeKind::Asset(AssetKind::Vector)=>"Vector asset",
        NodeKind::Asset(AssetKind::Audio)=>"Audio asset",
        NodeKind::Asset(AssetKind::Video)=>"Video asset",
        NodeKind::Asset(AssetKind::Pdf)=>"PDF asset",
        NodeKind::Asset(AssetKind::Other)=>"Shared asset",
    }}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Fault{Missing,WrongProject,Limit}
#[derive(Default)]
pub struct Shelf{project:Option<u128>,pins:BTreeSet<NodeId>,recent:VecDeque<NodeId>}
impl Shelf{
    pub fn bind(&mut self,p:&UniversalProject){
        if self.project!=Some(p.id()){self.pins.clear();self.recent.clear();self.project=Some(p.id());}
        self.pins.retain(|id|p.node(*id).is_some());
        self.recent.retain(|id|p.node(*id).is_some());
    }
    pub fn clear(&mut self){*self=Self::default();}
    fn check(&self,p:&UniversalProject,id:NodeId)->Result<(),Fault>{
        if self.project!=Some(p.id()){return Err(Fault::WrongProject);}
        if p.node(id).is_none(){return Err(Fault::Missing);}
        Ok(())
    }
    pub fn pin(&mut self,p:&UniversalProject,id:NodeId)->Result<bool,Fault>{
        self.check(p,id)?;
        if self.pins.remove(&id){return Ok(false);}
        if self.pins.len()>=MAX_PINNED{return Err(Fault::Limit);}
        self.pins.insert(id);Ok(true)
    }
    /// Record actual inspection/selection, not an assertion that a native
    /// document was reopened. Native open recency requires a separate ack.
    pub fn visit(&mut self,p:&UniversalProject,id:NodeId)->Result<(),Fault>{
        self.check(p,id)?;self.recent.retain(|v|*v!=id);
        self.recent.push_front(id);self.recent.truncate(MAX_RECENT);Ok(())
    }
    pub fn items(&self,p:&UniversalProject,query:&str,filter:Filter)->Vec<Item>{
        if self.project!=Some(p.id()){return Vec::new();}
        let query:String=query.trim().chars().take(120).collect::<String>().to_lowercase();
        let mut rows:Vec<_>=p.nodes().filter_map(|n|{
            let item=Item{id:n.id(),title:n.title().into(),kind:n.kind(),pinned:self.pins.contains(&n.id())};
            let category=match filter{
                Filter::All=>true,Filter::Documents=>matches!(item.kind,NodeKind::Document(_)),
                Filter::Assets=>matches!(item.kind,NodeKind::Asset(_)),Filter::Pinned=>item.pinned,
                Filter::Recent=>self.recent.contains(&item.id),
            };
            (category&&(item.title.to_lowercase().contains(&query)||item.category().to_lowercase().contains(&query))).then_some(item)
        }).collect();
        if filter==Filter::Recent{rows.sort_by_key(|i|self.recent.iter().position(|id|*id==i.id).unwrap_or(usize::MAX));}
        else{rows.sort_by_key(|i|(!i.pinned,i.title.to_lowercase(),i.id));}
        rows
    }
}
pub fn commands(query:&str,ctx:Context)->Vec<Command>{
    let q:String=query.trim().chars().take(120).collect::<String>().to_lowercase();
    Command::ALL.into_iter().filter(|c|c.available(ctx)&&c.label().to_lowercase().contains(&q)).collect()
}
/// A standalone asset insertion must not be inferred from a link capability.
/// Only the existing explicit Photo->Film publish-and-link command is admitted.
pub fn native_insertion_supported(_kind:AssetKind,_target:Workspace)->bool{false}
#[cfg(test)]
mod tests{
    use super::*;
    fn project(id:u128)->(UniversalProject,NodeId,NodeId){
        let mut p=UniversalProject::new(id,"Campaign").unwrap();
        let d=p.register(NodeKind::Document(Workspace::Photo),"Artwork","documents/art.pcraft").unwrap();
        let a=p.register(NodeKind::Asset(AssetKind::Raster),"Shared image","assets/shared.png").unwrap();
        (p,d,a)
    }
    #[test]fn scoped_search_pin_recent_and_removal(){
        let(mut p,d,a)=project(1);let mut s=Shelf::default();s.bind(&p);
        assert_eq!(s.items(&p,"RASTER",Filter::Assets)[0].id,a);
        assert!(s.items(&p,"../../",Filter::All).is_empty());
        s.pin(&p,a).unwrap();assert_eq!(s.items(&p,"",Filter::Pinned)[0].id,a);
        s.visit(&p,d).unwrap();s.visit(&p,a).unwrap();s.visit(&p,d).unwrap();
        assert_eq!(s.items(&p,"",Filter::Recent).iter().map(|i|i.id).collect::<Vec<_>>(),vec![d,a]);
        p.remove(a).unwrap();s.bind(&p);assert!(s.items(&p,"",Filter::Pinned).is_empty());
        let(q,_,_)=project(2);assert_eq!(s.pin(&q,d),Err(Fault::WrongProject));s.bind(&q);
        assert!(s.items(&q,"",Filter::Recent).is_empty());
    }
    #[test]fn commands_fail_closed_and_search_never_executes(){
        let c=Context{idle:true,links:true,project:false,can_link:false};
        assert_eq!(commands("link",c),vec![Command::Links]);
        assert!(commands("link",Context::default()).is_empty());
        assert_eq!(commands("artwork",Context{can_link:true,..c}),vec![Command::LinkArtwork]);
        for w in Workspace::ALL{assert!(!native_insertion_supported(AssetKind::Raster,w));}
    }
}
