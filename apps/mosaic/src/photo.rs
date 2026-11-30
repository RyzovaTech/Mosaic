//! Bounded desktop photo interaction and compact layer projection.
use eframe::egui;
use crate::controller::Action;
pub const INSPECT:&str="mosaic.photo.inspect";
#[derive(Debug,PartialEq,Eq)]
pub struct LayerRow{pub id:u64,pub depth:usize,pub active:bool,pub visible:bool,pub name:String}
#[derive(Debug,PartialEq,Eq)]
pub struct PhotoInfo{pub undo:bool,pub redo:bool,pub total:usize,pub rows:Vec<LayerRow>}
fn flag(s:&str)->Option<bool>{match s{"0"=>Some(false),"1"=>Some(true),_=>None}}
pub fn parse_info(s:&str)->Option<PhotoInfo>{
    if s.len()>65536{return None;}
    let mut lines=s.lines();let mut h=lines.next()?.split('\t');
    if h.next()? !="MPL1"{return None;}
    let undo=flag(h.next()?)?;let redo=flag(h.next()?)?;let total:usize=h.next()?.parse().ok()?;
    if h.next().is_some(){return None;}
    let mut rows=Vec::new();let mut ids=std::collections::HashSet::new();
    for line in lines{
        if rows.len()>=128{return None;}
        let mut r=line.splitn(5,'\t');let id=r.next()?.parse().ok()?;let depth:usize=r.next()?.parse().ok()?;
        let active=flag(r.next()?)?;let visible=flag(r.next()?)?;let name=r.next()?.to_owned();
        if depth>32||name.chars().count()>100||name.chars().any(char::is_control)||!ids.insert(id){return None;}
        rows.push(LayerRow{id,depth,active,visible,name});
    }
    if rows.len()!=total.min(128){return None;}
    Some(PhotoInfo{undo,redo,total,rows})
}
pub fn image_point(rect:egui::Rect,at:egui::Pos2,size:[usize;2])->Option<[f32;2]>{
    if rect.width()<=0.0||rect.height()<=0.0||size.contains(&0)||!at.x.is_finite()||!at.y.is_finite()||!rect.contains(at){return None;}
    Some([((at.x-rect.min.x)/rect.width()*size[0] as f32).clamp(0.0,size[0] as f32-0.01),((at.y-rect.min.y)/rect.height()*size[1] as f32).clamp(0.0,size[1] as f32-0.01)])
}
pub fn stroke_params(points:&[[f32;2]],size:f32,color:[u8;3],hardness:f32,opacity:f32,erase:bool)->Option<String>{
    if points.is_empty()||points.len()>1024||!(1.0..=128.0).contains(&size)||!(0.0..=1.0).contains(&hardness)||!(0.01..=1.0).contains(&opacity){return None;}
    let mut length=0.0;
    for p in points{if p.iter().any(|v|!v.is_finite()||*v<0.0){return None;}}
    for pair in points.windows(2){length+=(pair[0][0]-pair[1][0]).hypot(pair[0][1]-pair[1][1]);}
    if length>65536.0{return None;}
    let coords=points.iter().map(|p|format!("[{:.4},{:.4}]",p[0],p[1])).collect::<Vec<_>>().join(",");
    let [r,g,b]=color;
    Some(format!("{{\"points\":[{coords}],\"size\":{size},\"color\":\"#{r:02x}{g:02x}{b:02x}\",\"hardness\":{hardness},\"opacity\":{opacity},\"erase\":{erase}}}"))
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Tool{View,Brush,Eraser}
pub struct PhotoUi{
    tool:Tool,color:[u8;3],size:f32,hardness:f32,opacity:f32,zoom:f32,width:u32,height:u32,
    points:Vec<[f32;2]>,rect:Option<egui::Rect>,blocked:bool,
}
impl Default for PhotoUi{
    fn default()->Self{Self{tool:Tool::View,color:[51,102,153],size:8.0,hardness:1.0,opacity:1.0,zoom:1.0,width:512,height:384,points:Vec::new(),rect:None,blocked:false}}
}
fn command(id:&str,params:String)->Action{Action::Command{id:id.into(),params}}
impl PhotoUi{
    pub fn cancel(&mut self){self.points.clear();self.rect=None;self.blocked=false;}
    pub fn tools(&mut self,ui:&mut egui::Ui,enabled:bool,commands:&[String],info:Option<&PhotoInfo>)->Option<Action>{
        let has=|s:&str|commands.iter().any(|v|v==s);
        let mut action=None;
        ui.label("Photo tools");
        ui.add_enabled_ui(enabled&&has("paint.stroke"),|ui|{
            ui.horizontal_wrapped(|ui|{ui.selectable_value(&mut self.tool,Tool::View,"View");ui.selectable_value(&mut self.tool,Tool::Brush,"Brush");ui.selectable_value(&mut self.tool,Tool::Eraser,"Eraser");});
            ui.color_edit_button_srgb(&mut self.color);
            ui.add(egui::Slider::new(&mut self.size,1.0..=128.0).text("Size px"));
            ui.add(egui::Slider::new(&mut self.hardness,0.0..=1.0).text("Hardness"));
            ui.add(egui::Slider::new(&mut self.opacity,0.01..=1.0).text("Opacity"));
        });
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(enabled&&has("history.undo")&&info.is_some_and(|i|i.undo),egui::Button::new("Undo")).clicked(){action=Some(command("history.undo","{}".into()));}
            if ui.add_enabled(enabled&&has("history.redo")&&info.is_some_and(|i|i.redo),egui::Button::new("Redo")).clicked(){action=Some(command("history.redo","{}".into()));}
        });
        if ui.add_enabled(enabled&&has("edit.fill"),egui::Button::new("Fill selected layer")).clicked(){
            let [r,g,b]=self.color;action=Some(command("edit.fill",format!("{{\"color\":\"#{r:02x}{g:02x}{b:02x}\"}}")));
        }
        ui.separator();ui.label("Image size (resample)");
        ui.add(egui::DragValue::new(&mut self.width).range(16..=1024).prefix("W "));
        ui.add(egui::DragValue::new(&mut self.height).range(16..=1024).prefix("H "));
        if ui.add_enabled(enabled&&has("image.imageSize"),egui::Button::new("Resize image")).clicked(){
            action=Some(command("image.imageSize",format!("{{\"width\":{},\"height\":{},\"resample\":\"bicubic\"}}",self.width,self.height)));
        }
        ui.separator();ui.label("Layers");
        if let Some(info)=info{
            egui::ScrollArea::vertical().id_salt("photo-layers").max_height(160.0).show(ui,|ui|{
                for row in &info.rows{
                    ui.horizontal(|ui|{
                        ui.add_space(row.depth.min(8) as f32*6.0);
                        ui.label(if row.visible{"●"}else{"○"});
                        if ui.add_enabled(enabled&&has("layer.select"),egui::Button::new(&row.name).selected(row.active)).clicked(){action=Some(command("layer.select",format!("{{\"layer\":{}}}",row.id)));}
                    });
                }
            });
            if info.total>info.rows.len(){ui.label(format!("Showing {} of {} layers",info.rows.len(),info.total));}
        }else{ui.label("Layer state unavailable");}
        action
    }
    fn point(&mut self,rect:egui::Rect,at:egui::Pos2,size:[usize;2]){
        if self.blocked{return;}
        let Some(p)=image_point(rect,at,size) else{return;};
        if self.points.last().is_some_and(|last|(last[0]-p[0]).hypot(last[1]-p[1])<0.25){return;}
        if self.points.len()==1024{self.blocked=true;return;}
        self.points.push(p);
    }
    pub fn canvas(&mut self,ui:&mut egui::Ui,texture:&egui::TextureHandle,enabled:bool)->Option<Action>{
        ui.horizontal(|ui|{ui.label(format!("{} × {} px",texture.size()[0],texture.size()[1]));ui.add(egui::Slider::new(&mut self.zoom,0.25..=4.0).text("Fit zoom"));});
        ui.label("Brush / eraser: drag or click, release to commit native stroke. Guide is not a live render.");
        let native=texture.size_vec2();let available=ui.available_size().max(egui::vec2(1.0,1.0));
        let fit=(available.x/native.x).min(available.y/native.y).min(16.0);
        let mut action=None;
        let draw=enabled&&self.tool!=Tool::View;
        if !draw{self.cancel();}
        egui::ScrollArea::both().id_salt("photo-canvas").show(ui,|ui|{
            let response=ui.add(egui::Image::new((texture.id(),native*fit*self.zoom)).sense(if draw{egui::Sense::click_and_drag()}else{egui::Sense::hover()}));
            let rect=response.rect;
            if self.rect.is_some_and(|r|r!=rect){self.cancel();}
            if draw&&response.drag_started_by(egui::PointerButton::Primary){
                self.cancel();self.rect=Some(rect);
                if let Some(p)=ui.input(|i|i.pointer.press_origin()){self.point(rect,p,texture.size());}
            }
            if draw&&response.dragged_by(egui::PointerButton::Primary)&&self.rect==Some(rect){if let Some(p)=response.interact_pointer_pos(){self.point(rect,p,texture.size());}}
            if draw&&response.clicked_by(egui::PointerButton::Primary){
                self.cancel();self.rect=Some(rect);if let Some(p)=response.interact_pointer_pos(){self.point(rect,p,texture.size());}
            }
            if draw&&(response.drag_stopped_by(egui::PointerButton::Primary)||response.clicked_by(egui::PointerButton::Primary)){
                if self.rect==Some(rect)&&!self.blocked{
                    if let Some(p)=response.interact_pointer_pos(){self.point(rect,p,texture.size());}
                    if let Some(params)=stroke_params(&self.points,self.size,self.color,self.hardness,self.opacity,self.tool==Tool::Eraser){action=Some(command("paint.stroke",params));}
                }
                self.cancel();
            }
            if !ui.input(|i|i.pointer.primary_down())&&!response.clicked_by(egui::PointerButton::Primary){self.cancel();}
            let painter=ui.painter().with_clip_rect(rect);
            let screen=|p:[f32;2]|egui::pos2(rect.min.x+p[0]/native.x*rect.width(),rect.min.y+p[1]/native.y*rect.height());
            for pair in self.points.windows(2){painter.line_segment([screen(pair[0]),screen(pair[1])],egui::Stroke::new(1.5,egui::Color32::LIGHT_GREEN));}
            if self.blocked{ui.label("Stroke too long; release and draw a shorter stroke.");}
        });
        action
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn coordinates_and_stroke_limits(){
        let r=egui::Rect::from_min_size(egui::pos2(10.0,20.0),egui::vec2(200.0,100.0));
        assert_eq!(image_point(r,egui::pos2(110.0,70.0),[100,50]),Some([50.0,25.0]));
        assert!(image_point(r,egui::pos2(9.0,70.0),[100,50]).is_none());
        let p=image_point(r,r.max,[100,50]).unwrap();assert!(p[0]<100.0&&p[1]<50.0);
        assert!(stroke_params(&[[1.0,2.0]],8.0,[255,0,0],1.0,1.0,false).unwrap().contains("#ff0000"));
        assert!(stroke_params(&[[f32::NAN,0.0]],8.0,[0;3],1.0,1.0,false).is_none());
        assert!(stroke_params(&vec![[0.0,0.0];1025],8.0,[0;3],1.0,1.0,false).is_none());
    }
    #[test]
    fn projection_strict_and_bounded(){
        let i=parse_info("MPL1\t1\t0\t1\n5\t0\t1\t1\tPaint layer\n").unwrap();assert!(i.undo&&i.rows[0].active);assert_eq!(i.rows[0].name,"Paint layer");
        assert!(parse_info("MPL1\t1\t0\t2\n5\t0\t1\t1\tA\n").is_none());
        assert!(parse_info("MPL1\t1\t0\t2\n5\t0\t1\t1\tA\n5\t0\t0\t1\tB\n").is_none());
    }
}
