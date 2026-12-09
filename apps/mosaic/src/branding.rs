//! Original Mosaic identity, independent of the seven upstream editor UIs.
use eframe::egui::{self,Color32,Rect,Response,Sense,Ui,Vec2};
use mosaic_core::Workspace;
pub const TAGLINE:&str="Seven engines. One creative space.";
pub const ATTRIBUTION:&str="With gratitude to ArtCraft";
pub const LICENSE:&str=include_str!("../assets/legal/LICENSE");
pub const NOTICE:&str=include_str!("../assets/legal/NOTICE");
pub const BG:[u8;3]=[20,22,26];
pub const MUTED:[u8;3]=[65,68,73];
const TILES:[(Workspace,u32,u32,[u8;3]);7]=[
    (Workspace::Photo,10,10,[66,133,244]),(Workspace::Vector,38,10,[245,173,66]),
    (Workspace::Film,66,10,[146,105,220]),(Workspace::Effects,10,38,[230,103,174]),
    (Workspace::Light,66,38,[68,182,188]),(Workspace::Design,10,66,[233,100,100]),
    (Workspace::Pdf,66,66,[73,174,117]),
];
pub fn craft_name(w:Workspace)->&'static str{match w{
    Workspace::Photo=>"PhotoCraft",Workspace::Vector=>"VectorCraft",Workspace::Film=>"FilmCraft",
    Workspace::Effects=>"EffectCraft",Workspace::Light=>"LightCraft",Workspace::Design=>"DesignCraft",Workspace::Pdf=>"PdfCraft"}}
fn c(rgb:[u8;3])->Color32{Color32::from_rgb(rgb[0],rgb[1],rgb[2])}
pub fn accent(w:Workspace)->Color32{c(TILES.iter().find(|v|v.0==w).unwrap().3)}
#[derive(Clone,Copy)]
pub enum Mark{Full,Active(Workspace),Reveal(u8)}
fn rgb(mode:Mark,w:Workspace,i:usize,color:[u8;3])->[u8;3]{
    match mode{Mark::Full=>color,Mark::Active(active) if active==w=>color,
        Mark::Reveal(n) if i<usize::from(n)=>color,_=>MUTED}
}
pub fn logo(ui:&mut Ui,size:f32,mode:Mark)->Response{
    let (rect,response)=ui.allocate_exact_size(Vec2::splat(size),Sense::hover());
    let scale=size/100.;
    ui.painter().rect_filled(rect,12.*scale,c(BG));
    for (i,&(w,x,y,color)) in TILES.iter().enumerate(){
        let tile=Rect::from_min_size(rect.min+egui::vec2(x as f32*scale,y as f32*scale),Vec2::splat(24.*scale));
        ui.painter().rect_filled(tile,5.*scale,c(rgb(mode,w,i,color)));
    }
    response
}
pub fn underline(ui:&Ui,response:&Response,w:Workspace,active:bool){
    if active{
        let r=response.rect;
        ui.painter().rect_filled(Rect::from_min_max(egui::pos2(r.left()+2.,r.bottom()-2.),egui::pos2(r.right()-2.,r.bottom())),1.,accent(w));
    }
}
/// Deterministic native RGBA icon. Always full color, independent of active tab.
pub fn icon()->egui::IconData{
    const N:u32=100;
    fn rounded(x:f32,y:f32,left:f32,top:f32,size:f32,r:f32)->bool{
        if x<left||y<top||x>=left+size||y>=top+size{return false;}
        let cx=x.clamp(left+r,left+size-r);let cy=y.clamp(top+r,top+size-r);
        (x-cx).powi(2)+(y-cy).powi(2)<=r*r
    }
    let mut rgba=Vec::with_capacity((N*N*4) as usize);
    for y in 0..N{for x in 0..N{
        let (px,py)=(x as f32+0.5,y as f32+0.5);
        let mut pixel=[BG[0],BG[1],BG[2],if rounded(px,py,0.,0.,100.,12.){255}else{0}];
        for &(_,tx,ty,col) in &TILES{
            if rounded(px,py,tx as f32,ty as f32,24.,5.){pixel=[col[0],col[1],col[2],255];}
        }
        rgba.extend_from_slice(&pixel);
    }}
    egui::IconData{rgba,width:N,height:N}
}
pub fn revealed(elapsed_ms:u128,reduce_motion:bool)->u8{
    if reduce_motion{7}else{((elapsed_ms/75)+1).min(7) as u8}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn seven_tile_native_icon(){
        let icon=icon();assert_eq!((icon.width,icon.height,icon.rgba.len()),(100,100,40000));
        for (i,&(w,x,y,col)) in TILES.iter().enumerate(){
            assert_eq!(w,Workspace::ALL[i]);
            let at=((y+12)*100+x+12) as usize*4;
            assert_eq!(&icon.rgba[at..at+4],&[col[0],col[1],col[2],255]);
            assert_eq!(rgb(Mark::Active(w),w,i,col),col);
            assert_eq!(rgb(Mark::Reveal(0),w,i,col),MUTED);
        }
        assert_eq!(&icon.rgba[(50*100+50)*4..(50*100+50)*4+4],&[20,22,26,255]);
        assert_eq!(icon.rgba[3],0);
    }
    #[test]fn reduced_motion_never_delays(){
        assert_eq!(revealed(0,true),7);assert_eq!(revealed(0,false),1);assert_eq!(revealed(450,false),7);
        assert!(LICENSE.contains("Version 2.0, January 2004"));assert!(NOTICE.contains("No affiliation,"));
    }
}
