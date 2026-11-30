//! Vector artboard coordinate mapping, bounded object projection and native command controls.
use eframe::egui;
use crate::controller::Action;
#[derive(Debug,Clone,PartialEq)]
pub struct Row{pub id:u64,pub selected:bool,pub visible:bool,pub locked:bool,pub name:String}
#[derive(Debug,Clone,PartialEq)]
pub struct Info{pub board:[f64;4],pub undo:bool,pub redo:bool,pub total:usize,pub rows:Vec<Row>}
fn flag(s:&str)->Option<bool>{match s{"0"=>Some(false),"1"=>Some(true),_=>None}}
pub fn parse(s:&str)->Option<Info>{
    if s.len()>65536{return None;}
    let mut lines=s.lines();let mut h=lines.next()?.split('\t');if h.next()? !="MVL1"{return None;}
    let mut board=[0.0_f64;4];for n in &mut board{*n=h.next()?.parse().ok()?;if !n.is_finite()||n.abs()>1_000_000.0{return None;}}
    if board[2]<=0.0||board[3]<=0.0{return None;}
    let undo=flag(h.next()?)?;let redo=flag(h.next()?)?;let total:usize=h.next()?.parse().ok()?;if h.next().is_some(){return None;}
    let mut rows=Vec::new();let mut ids=std::collections::HashSet::new();
    for line in lines{
        if rows.len()>=128{return None;}
        let mut r=line.splitn(5,'\t');let id=r.next()?.parse().ok()?;let selected=flag(r.next()?)?;let visible=flag(r.next()?)?;let locked=flag(r.next()?)?;let name=r.next()?.to_owned();
        if !ids.insert(id)||name.chars().count()>100||name.chars().any(char::is_control){return None;}
        rows.push(Row{id,selected,visible,locked,name});
    }
    if rows.len()!=total.min(128){return None;}Some(Info{board,undo,redo,total,rows})
}
pub fn board_point(rect:egui::Rect,p:egui::Pos2,board:[f64;4])->Option<[f64;2]>{
    if !rect.contains(p)||rect.width()<=0.0||rect.height()<=0.0||!p.x.is_finite()||!p.y.is_finite()||board.iter().any(|v|!v.is_finite())||board[2]<=0.0||board[3]<=0.0{return None;}
    Some([board[0]+f64::from((p.x-rect.min.x)/rect.width())*board[2],board[1]+f64::from((p.y-rect.min.y)/rect.height())*board[3]])
}
pub fn shape_params(a:[f64;2],b:[f64;2])->Option<String>{
    if a.iter().chain(b.iter()).any(|n|!n.is_finite()||n.abs()>1_000_000.0){return None;}
    let (x,y,w,h)=(a[0].min(b[0]),a[1].min(b[1]),(a[0]-b[0]).abs(),(a[1]-b[1]).abs());
    if !(0.01..=4096.0).contains(&w)||!(0.01..=4096.0).contains(&h){return None;}
    Some(format!("{{\"x\":{x},\"y\":{y},\"width\":{w},\"height\":{h}}}"))
}
fn cmd(id:&str,params:String)->Action{Action::Command{id:id.into(),params}}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Tool{View,Rectangle,Ellipse}
pub struct VectorUi{tool:Tool,color:[u8;3],zoom:f32,dx:f64,dy:f64,angle:f64,scale:f64,drag:Option<(egui::Rect,egui::Pos2)>}
impl Default for VectorUi{fn default()->Self{Self{tool:Tool::View,color:[51,102,153],zoom:1.0,dx:10.0,dy:0.0,angle:15.0,scale:110.0,drag:None}}}
impl VectorUi{
    pub fn cancel(&mut self){self.drag=None;}
    pub fn tools(&mut self,ui:&mut egui::Ui,enabled:bool,commands:&[String],info:Option<&Info>)->Option<Action>{
        let has=|id:&str|commands.iter().any(|s|s==id);
        let selected=info.is_some_and(|i|i.rows.iter().any(|r|r.selected&&r.visible&&!r.locked));
        let mut action=None;
        ui.horizontal_wrapped(|ui|{
            ui.selectable_value(&mut self.tool,Tool::View,"View");
            ui.add_enabled_ui(enabled&&has("shape.rectangle"),|ui|{ui.selectable_value(&mut self.tool,Tool::Rectangle,"Rectangle");});
            ui.add_enabled_ui(enabled&&has("shape.ellipse"),|ui|{ui.selectable_value(&mut self.tool,Tool::Ellipse,"Ellipse");});
        });
        ui.color_edit_button_srgb(&mut self.color);
        let [r,g,b]=self.color;let color=format!("{{\"color\":\"#{r:02x}{g:02x}{b:02x}\"}}");
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(enabled&&has("paint.setFill"),egui::Button::new("Set fill")).clicked(){action=Some(cmd("paint.setFill",color.clone()));}
            if ui.add_enabled(enabled&&has("paint.setStroke"),egui::Button::new("Set stroke")).clicked(){action=Some(cmd("paint.setStroke",color.clone()));}
            if ui.add_enabled(enabled&&has("select.none"),egui::Button::new("Deselect")).clicked(){action=Some(cmd("select.none","{}".into()));}
        });
        ui.horizontal(|ui|{
            if ui.add_enabled(enabled&&has("edit.undo")&&info.is_some_and(|i|i.undo),egui::Button::new("Undo")).clicked(){action=Some(cmd("edit.undo","{}".into()));}
            if ui.add_enabled(enabled&&has("edit.redo")&&info.is_some_and(|i|i.redo),egui::Button::new("Redo")).clicked(){action=Some(cmd("edit.redo","{}".into()));}
        });
        ui.separator();ui.label("Selected path transform");
        ui.add(egui::DragValue::new(&mut self.dx).range(-4096.0..=4096.0).prefix("X "));
        ui.add(egui::DragValue::new(&mut self.dy).range(-4096.0..=4096.0).prefix("Y "));
        if ui.add_enabled(enabled&&selected&&has("object.move"),egui::Button::new("Move")).clicked(){action=Some(cmd("object.move",format!("{{\"dx\":{},\"dy\":{}}}",self.dx,self.dy)));}
        ui.add(egui::DragValue::new(&mut self.angle).range(-360.0..=360.0).suffix("°"));
        if ui.add_enabled(enabled&&selected&&has("object.rotate"),egui::Button::new("Rotate")).clicked(){action=Some(cmd("object.rotate",format!("{{\"angle\":{}}}",self.angle)));}
        ui.add(egui::DragValue::new(&mut self.scale).range(10.0..=200.0).suffix("%"));
        if ui.add_enabled(enabled&&selected&&has("object.scale"),egui::Button::new("Scale")).clicked(){action=Some(cmd("object.scale",format!("{{\"sx\":{},\"sy\":{}}}",self.scale,self.scale)));}
        ui.separator();ui.label("Paths");
        if let Some(i)=info{
            egui::ScrollArea::vertical().id_salt("vector-paths").max_height(170.0).show(ui,|ui|{
                for r in &i.rows{
                    ui.push_id(r.id,|ui|{
                        if ui.add_enabled(enabled&&has("select.set")&&r.visible&&!r.locked,egui::Button::new(&r.name).selected(r.selected)).clicked(){action=Some(cmd("select.set",format!("{{\"ids\":[{}]}}",r.id)));}
                    });
                }
            });
            if i.total>i.rows.len(){ui.label(format!("Showing {} of {} paths",i.rows.len(),i.total));}
        }else{ui.label("Path state unavailable");}
        action
    }
    pub fn canvas(&mut self,ui:&mut egui::Ui,t:&egui::TextureHandle,enabled:bool,commands:&[String],info:Option<&Info>)->Option<Action>{
        let id=match self.tool{Tool::View=>"",Tool::Rectangle=>"shape.rectangle",Tool::Ellipse=>"shape.ellipse"};
        let draw=enabled&&info.is_some()&&commands.iter().any(|s|s==id);
        if !draw{self.cancel();}
        ui.label("First artboard · drag a rectangle or ellipse; native shape commits on release.");
        ui.add(egui::Slider::new(&mut self.zoom,0.25..=4.0).text("Fit zoom"));
        let native=t.size_vec2();let available=ui.available_size().max(egui::vec2(1.0,1.0));let fit=(available.x/native.x).min(available.y/native.y).min(8.0);
        let mut action=None;
        egui::ScrollArea::both().id_salt("vector-canvas").show(ui,|ui|{
            let r=ui.add(egui::Image::new((t.id(),native*fit*self.zoom)).sense(if draw{egui::Sense::drag()}else{egui::Sense::hover()}));
            if self.drag.is_some_and(|(rect,_)|rect!=r.rect){self.cancel();}
            if draw&&r.drag_started_by(egui::PointerButton::Primary){
                self.drag=ui.input(|i|i.pointer.press_origin()).filter(|p|r.rect.contains(*p)).map(|p|(r.rect,p));
            }
            if let Some((rect,start))=self.drag{
                if let Some(end)=r.interact_pointer_pos(){
                    let end=egui::pos2(end.x.clamp(rect.min.x,rect.max.x),end.y.clamp(rect.min.y,rect.max.y));
                    if r.drag_stopped_by(egui::PointerButton::Primary){
                        if let Some(i)=info{if let (Some(a),Some(b))=(board_point(rect,start,i.board),board_point(rect,end,i.board)){if let Some(p)=shape_params(a,b){action=Some(cmd(id,p));}}}
                    }else{
                        let guide=egui::Rect::from_two_pos(start,end);
                        ui.painter().with_clip_rect(rect).rect_stroke(guide,0.0,egui::Stroke::new(1.5,egui::Color32::LIGHT_GREEN),egui::StrokeKind::Inside);
                    }
                }
            }
            if r.drag_stopped_by(egui::PointerButton::Primary)||!ui.input(|i|i.pointer.primary_down()){self.cancel();}
        });
        action
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn mapping_and_reverse_drag(){
        let r=egui::Rect::from_min_size(egui::pos2(10.0,20.0),egui::vec2(200.0,100.0));
        assert_eq!(board_point(r,egui::pos2(110.0,70.0),[-40.0,30.0,400.0,200.0]),Some([160.0,130.0]));
        assert!(board_point(r,egui::pos2(9.0,70.0),[0.0,0.0,100.0,50.0]).is_none());
        assert_eq!(shape_params([50.0,40.0],[10.0,20.0]).unwrap(),"{\"x\":10,\"y\":20,\"width\":40,\"height\":20}");
        assert!(shape_params([1.0,2.0],[1.0,2.0]).is_none());
    }
    #[test]fn bounded_projection(){
        let i=parse("MVL1\t-10\t20\t128\t96\t1\t0\t1\n5\t1\t1\t0\tRectangle\n").unwrap();
        assert_eq!(i.board,[-10.0,20.0,128.0,96.0]);assert!(i.rows[0].selected&&i.undo);
        assert!(parse("MVL1\t0\t0\t128\t96\t1\t0\t2\n5\t1\t1\t0\tA\n").is_none());
    }
}
