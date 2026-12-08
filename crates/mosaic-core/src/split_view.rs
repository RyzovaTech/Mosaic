//! Geometry and navigation for two distinct native owners. The host retains
//! exclusive keyboard/command focus; splitting never duplicates a session.
use crate::Workspace;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Axis{Horizontal,Vertical}
impl Axis{pub fn label(self)->&'static str{match self{Self::Horizontal=>"horizontal",Self::Vertical=>"vertical"}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Rect{pub x:u16,pub y:u16,pub w:u16,pub h:u16}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Partition{pub first:Rect,pub divider:Rect,pub second:Rect}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Split{pub first:Workspace,pub second:Workspace,pub axis:Axis,share:u8}
impl Split{
    pub fn new(first:Workspace,second:Workspace)->Option<Self>{
        (first!=second).then_some(Self{first,second,axis:Axis::Horizontal,share:50})
    }
    pub fn contains(self,w:Workspace)->bool{w==self.first||w==self.second}
    pub fn share(self)->u8{self.share}
    pub fn set_share(&mut self,pct:u8){self.share=pct.clamp(25,75);}
    pub fn partition(self,w:u16,h:u16)->Option<Partition>{
        const GAP:u16=12;
        let (length,cross,min,cross_min)=match self.axis{
            Axis::Horizontal=>(w,h,240,180),Axis::Vertical=>(h,w,180,240),
        };
        if length<2*min+GAP||cross<cross_min{return None;}
        let usable=length-GAP;
        let first=((u32::from(usable)*u32::from(self.share)/100)as u16).clamp(min,usable-min);
        let second=usable-first;
        let rect=|start,len|match self.axis{
            Axis::Horizontal=>Rect{x:start,y:0,w:len,h:cross},
            Axis::Vertical=>Rect{x:0,y:start,w:cross,h:len},
        };
        Some(Partition{first:rect(0,first),divider:rect(first,GAP),second:rect(first+GAP,second)})
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn every_distinct_pair_is_supported_by_layout_only(){
        for a in Workspace::ALL{for b in Workspace::ALL{
            assert_eq!(Split::new(a,b).is_some(),a!=b);
        }}
    }
    #[test]fn bounded_nonoverlapping_rectangles_cover_content(){
        let mut s=Split::new(Workspace::Photo,Workspace::Film).unwrap();
        for axis in [Axis::Horizontal,Axis::Vertical]{
            s.axis=axis;
            for share in [0,25,50,75,100]{
                s.set_share(share);let p=s.partition(1280,740).unwrap();
                assert!((25..=75).contains(&s.share()));
                match axis{
                    Axis::Horizontal=>{assert_eq!(p.first.w+p.divider.w+p.second.w,1280);assert_eq!(p.second.x,p.first.w+p.divider.w);assert_eq!(p.second.h,740);}
                    Axis::Vertical=>{assert_eq!(p.first.h+p.divider.h+p.second.h,740);assert_eq!(p.second.y,p.first.h+p.divider.h);assert_eq!(p.second.w,1280);}
                }
            }
            assert!(s.partition(100,100).is_none());
        }
    }
}
