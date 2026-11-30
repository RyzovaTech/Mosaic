//! Explicit native CI test: the same controller and decoder modules as the desktop.
#[path="../src/controller.rs"] mod controller;
#[path="../src/claims.rs"] mod claims;
#[path="../src/tabs.rs"] mod tabs;
#[path="../src/photo.rs"] mod photo;
#[path="../src/vector.rs"] mod vector;
#[path="../src/preview.rs"] mod preview;
use controller::{Action,Controller,Event};
use mosaic_core::{Workspace,adapter::ClosePolicy};
use std::{path::PathBuf,time::{Duration,Instant},thread};
fn wait(c:&mut Controller)->Event{
    let start=Instant::now();
    loop{
        if let Some(e)=c.poll(){if e.completed{return e;}}
        assert!(start.elapsed()<Duration::from_secs(180),"controller did not respond");
        thread::sleep(Duration::from_millis(5));
    }
}
fn run(c:&mut Controller,a:Action)->Event{c.submit(a).unwrap();wait(c)}
#[test]
#[ignore="requires real native worker executables; dedicated CI runs explicitly"]
fn native_desktop_controller_roundtrip(){
    let root=PathBuf::from(std::env::var_os("MOSAIC_WORKER_DIR").expect("worker directory"));
    let mut p=Controller::new(&root,Workspace::Photo,Duration::from_secs(30),||{}).unwrap();
    let mut f=Controller::new(&root,Workspace::Film,Duration::from_secs(30),||{}).unwrap();
    assert!(!p.state.connected&&!f.state.connected);
    p.submit(Action::Connect).unwrap();f.submit(Action::Connect).unwrap();
    assert!(p.submit(Action::Connect).is_err());
    assert!(wait(&mut p).state.connected&&wait(&mut f).state.connected);
    p.submit(Action::Create("UI photo".into())).unwrap();f.submit(Action::Create("UI film".into())).unwrap();
    assert!(wait(&mut p).state.title.is_some()&&wait(&mut f).state.title.is_some());
    run(&mut p,Action::Command{id:"layer.new.layer".into(),params:r#"{"name":"UI layer"}"#.into()});
    let event=run(&mut p,Action::Command{id:"edit.fill".into(),params:r##"{"color":"#336699"}"##.into()});
    assert_eq!(event.state.dirty,Some(true));
    let (size,before)=preview::rgba(event.preview.unwrap()).unwrap();
    let event=run(&mut f,Action::Command{id:"markers.add".into(),params:r#"{"frame":0,"name":"UI marker"}"#.into()});
    assert_eq!(event.state.dirty,Some(true));assert!(preview::rgba(event.preview.unwrap()).is_ok());
    let refusal=run(&mut p,Action::Close(ClosePolicy::RefuseDirty));
    assert!(refusal.state.title.is_some()&&refusal.message.contains("Unsaved changes"));
    let path=root.join("desktop-controller.pcraft");
    assert_eq!(run(&mut p,Action::SaveNew(path.clone())).state.dirty,Some(false));
    assert!(run(&mut p,Action::Close(ClosePolicy::RefuseDirty)).state.title.is_none());
    let reopened=run(&mut p,Action::Open(path));
    assert_eq!(reopened.state.dirty,Some(false));assert_eq!(preview::rgba(reopened.preview.unwrap()).unwrap(),(size,before));
    assert!(run(&mut p,Action::Close(ClosePolicy::RefuseDirty)).state.title.is_none());
    assert!(!run(&mut p,Action::Disconnect).state.connected);
    let path=root.join("desktop-controller.fcproj");
    assert_eq!(run(&mut f,Action::SaveNew(path)).state.dirty,Some(false));
    assert!(run(&mut f,Action::Close(ClosePolicy::RefuseDirty)).state.title.is_none());
    assert!(!run(&mut f,Action::Disconnect).state.connected);
    println!("MOSAIC_DESKTOP_CONTROLLER_PASS native asynchronous Photo/Film operations, PNG/RGBA decoding and dirty close guard");
}

#[test]
#[ignore="requires real native worker executables; dedicated CI runs explicitly"]
fn native_multi_document_tabs(){
    use claims::PathClaims;use tabs::Tabs;
    let root=PathBuf::from(std::env::var_os("MOSAIC_WORKER_DIR").expect("worker directory"));
    let claims=PathClaims::default();let mut tabs=Tabs::default();
    let mut ids=Vec::new();
    for w in [Workspace::Photo,Workspace::Photo,Workspace::Film]{
        ids.push(tabs.add(w,Controller::with_claims(&root,w,Duration::from_secs(30),claims.clone(),||{}).unwrap()).unwrap());
    }
    let (a,b,f)=(ids[0],ids[1],ids[2]);
    for t in tabs.items_mut(){t.data.submit(Action::Connect).unwrap();}
    let mut pids=std::collections::HashSet::new();let mut sessions=std::collections::HashSet::new();
    for t in tabs.items_mut(){let e=wait(&mut t.data);assert!(e.state.connected);pids.insert(e.state.pid.unwrap());sessions.insert(e.state.incarnation.unwrap());}
    assert_eq!(pids.len(),3);assert_eq!(sessions.len(),3);
    for (id,title) in [(a,"Photo A"),(b,"Photo B"),(f,"Film")]{tabs.get_mut(id).unwrap().submit(Action::Create(title.into())).unwrap();}
    for t in tabs.items_mut(){assert!(wait(&mut t.data).state.title.is_some());}
    for id in [a,b]{run(tabs.get_mut(id).unwrap(),Action::Command{id:"layer.new.layer".into(),params:r#"{"name":"Independent layer"}"#.into()});}
    for (id,color) in [(a,"#336699"),(b,"#cc4422")]{tabs.get_mut(id).unwrap().submit(Action::Command{id:"edit.fill".into(),params:format!("{{\"color\":\"{color}\"}}")}).unwrap();}
    assert_eq!(tabs.focus(a),Some(Workspace::Photo));assert_eq!(tabs.active(Workspace::Film),Some(f));
    let ea=wait(tabs.get_mut(a).unwrap());let eb=wait(tabs.get_mut(b).unwrap());
    assert_eq!(ea.state.dirty,Some(true));assert_eq!(eb.state.dirty,Some(true));
    let pixels_a=preview::rgba(ea.preview.unwrap()).unwrap();let pixels_b=preview::rgba(eb.preview.unwrap()).unwrap();assert_ne!(pixels_a,pixels_b);
    assert_eq!(tabs.focus(b),Some(Workspace::Photo));assert_eq!(preview::rgba(run(tabs.get_mut(a).unwrap(),Action::Refresh).preview.unwrap()).unwrap(),pixels_a);
    let refuse=run(tabs.get_mut(b).unwrap(),Action::Close(ClosePolicy::RefuseDirty));assert!(refuse.state.title.is_some()&&refuse.message.contains("Unsaved changes"));
    let pa=root.join("tabs-a.pcraft");let pb=root.join("tabs-b.pcraft");
    tabs.get_mut(a).unwrap().submit(Action::SaveNew(pa.clone())).unwrap();tabs.get_mut(b).unwrap().submit(Action::SaveNew(pb.clone())).unwrap();
    assert_eq!(wait(tabs.get_mut(a).unwrap()).state.dirty,Some(false));assert_eq!(wait(tabs.get_mut(b).unwrap()).state.dirty,Some(false));
    assert!(run(tabs.get_mut(b).unwrap(),Action::Close(ClosePolicy::RefuseDirty)).state.title.is_none());
    let refused=run(tabs.get_mut(b).unwrap(),Action::Open(pa.clone()));assert!(refused.state.title.is_none()&&refused.message.contains("reserved"));
    let again=run(tabs.get_mut(b).unwrap(),Action::Open(pb));assert_eq!(preview::rgba(again.preview.unwrap()).unwrap(),pixels_b);
    assert!(run(tabs.get_mut(a).unwrap(),Action::Close(ClosePolicy::RefuseDirty)).state.title.is_none());
    assert!(!run(tabs.get_mut(a).unwrap(),Action::Disconnect).state.connected);tabs.remove(a).unwrap();
    assert_eq!(tabs.active(Workspace::Photo),Some(b));assert_eq!(preview::rgba(run(tabs.get_mut(b).unwrap(),Action::Refresh).preview.unwrap()).unwrap(),pixels_b);
    assert!(run(tabs.get_mut(b).unwrap(),Action::Close(ClosePolicy::RefuseDirty)).state.title.is_none());
    let reopened=run(tabs.get_mut(b).unwrap(),Action::Open(pa));assert_eq!(preview::rgba(reopened.preview.unwrap()).unwrap(),pixels_a);
    assert!(run(tabs.get_mut(b).unwrap(),Action::Close(ClosePolicy::RefuseDirty)).state.title.is_none());assert!(!run(tabs.get_mut(b).unwrap(),Action::Disconnect).state.connected);tabs.remove(b).unwrap();
    let film=tabs.get_mut(f).unwrap();assert_eq!(run(film,Action::Command{id:"markers.add".into(),params:r#"{"frame":0,"name":"Independent film"}"#.into()}).state.dirty,Some(true));
    assert_eq!(run(film,Action::SaveNew(root.join("tabs-film.fcproj"))).state.dirty,Some(false));assert!(run(film,Action::Close(ClosePolicy::RefuseDirty)).state.title.is_none());assert!(!run(film,Action::Disconnect).state.connected);tabs.remove(f).unwrap();
    assert!(tabs.items().is_empty());
    println!("MOSAIC_NATIVE_TABS_PASS three distinct worker PIDs, same-engine isolation, independent previews and save/reopen, path reservations, dirty guard and shutdown");
}

#[test]
#[ignore="requires native Photo worker; dedicated CI runs explicitly"]
fn native_photo_canvas_roundtrip(){
    let root=PathBuf::from(std::env::var_os("MOSAIC_WORKER_DIR").expect("worker directory"));
    let mut p=Controller::new(&root,Workspace::Photo,Duration::from_secs(30),||{}).unwrap();
    assert!(run(&mut p,Action::Connect).state.connected);
    assert!(run(&mut p,Action::Create("Interactive canvas".into())).state.title.is_some());
    let edit=|id:&str,params:String|Action::Command{id:id.into(),params};
    let e=run(&mut p,edit("image.imageSize",r#"{"width":128,"height":96,"resample":"bicubic"}"#.into()));
    assert_eq!(preview::rgba(e.preview.unwrap()).unwrap().0,[128,96]);
    let e=run(&mut p,edit("layer.new.layer",r#"{"name":"Canvas layer"}"#.into()));
    let info=photo::parse_info(e.state.photo_info.as_deref().unwrap()).unwrap();
    let layer=info.rows.iter().find(|l|l.name=="Canvas layer").unwrap().id;
    let e=run(&mut p,edit("layer.select",format!("{{\"layer\":{layer}}}")));
    assert!(photo::parse_info(e.state.photo_info.as_deref().unwrap()).unwrap().rows.iter().any(|r|r.id==layer&&r.active));
    let before=preview::rgba(e.preview.unwrap()).unwrap();
    let rect=eframe::egui::Rect::from_min_size(eframe::egui::pos2(20.0,30.0),eframe::egui::vec2(256.0,192.0));
    let points=[eframe::egui::pos2(44.0,54.0),eframe::egui::pos2(148.0,126.0),eframe::egui::pos2(240.0,190.0)].map(|p|photo::image_point(rect,p,[128,96]).unwrap());
    let stroke=photo::stroke_params(&points,12.0,[255,0,0],1.0,1.0,false).unwrap();
    let e=run(&mut p,edit("paint.stroke",stroke));assert_eq!(e.state.dirty,Some(true));
    let painted=preview::rgba(e.preview.unwrap()).unwrap();assert_ne!(before,painted);
    let erased=run(&mut p,edit("paint.stroke",photo::stroke_params(&points,12.0,[0;3],1.0,1.0,true).unwrap()));
    assert_ne!(preview::rgba(erased.preview.unwrap()).unwrap(),painted);
    let undo=run(&mut p,edit("history.undo","{}".into()));assert_eq!(preview::rgba(undo.preview.unwrap()).unwrap(),painted);
    let undo=run(&mut p,edit("history.undo","{}".into()));assert_eq!(preview::rgba(undo.preview.unwrap()).unwrap(),before);
    let redo=run(&mut p,edit("history.redo","{}".into()));assert_eq!(preview::rgba(redo.preview.unwrap()).unwrap(),painted);
    let path=root.join("photo-canvas.pcraft");
    assert_eq!(run(&mut p,Action::SaveNew(path.clone())).state.dirty,Some(false));
    assert!(run(&mut p,Action::Close(ClosePolicy::RefuseDirty)).state.title.is_none());
    let reopened=run(&mut p,Action::Open(path));assert_eq!(preview::rgba(reopened.preview.unwrap()).unwrap(),painted);
    assert!(run(&mut p,Action::Close(ClosePolicy::RefuseDirty)).state.title.is_none());
    assert!(!run(&mut p,Action::Disconnect).state.connected);
    println!("MOSAIC_PHOTO_CANVAS_PASS mapped pointer coordinates, native brush/eraser, layer selection, resize, undo/redo and persisted pixels");
}

#[test]
#[ignore="requires native Vector worker; dedicated CI runs explicitly"]
fn native_vector_canvas_roundtrip(){
    let root=PathBuf::from(std::env::var_os("MOSAIC_WORKER_DIR").expect("worker directory"));
    let mut p=Controller::new(&root,Workspace::Vector,Duration::from_secs(30),||{}).unwrap();
    assert!(run(&mut p,Action::Connect).state.connected);
    let e=run(&mut p,Action::Create("Interactive vector".into()));
    let info=vector::parse(e.state.vector_info.as_deref().unwrap()).unwrap();
    let before=preview::rgba(e.preview.unwrap()).unwrap();
    let edit=|id:&str,params:String|Action::Command{id:id.into(),params};
    let rect=eframe::egui::Rect::from_min_size(eframe::egui::pos2(10.0,20.0),eframe::egui::vec2(256.0,192.0));
    let a=vector::board_point(rect,eframe::egui::pos2(30.0,40.0),info.board).unwrap();
    let b=vector::board_point(rect,eframe::egui::pos2(110.0,100.0),info.board).unwrap();
    let e=run(&mut p,edit("shape.rectangle",vector::shape_params(a,b).unwrap()));
    let first=vector::parse(e.state.vector_info.as_deref().unwrap()).unwrap().rows[0].id;
    assert_eq!(e.state.dirty,Some(true));
    let e=run(&mut p,edit("select.set",format!("{{\"ids\":[{first}]}}")));
    assert!(vector::parse(e.state.vector_info.as_deref().unwrap()).unwrap().rows.iter().any(|r|r.id==first&&r.selected));
    let e=run(&mut p,edit("paint.setFill",r##"{"color":"#ff0000"}"##.into()));
    let colored=preview::rgba(e.preview.unwrap()).unwrap();assert_ne!(before,colored);
    let e=run(&mut p,edit("object.move",r#"{"dx":12,"dy":8}"#.into()));
    let moved=preview::rgba(e.preview.unwrap()).unwrap();assert_ne!(colored,moved);
    let e=run(&mut p,edit("edit.undo","{}".into()));assert_eq!(preview::rgba(e.preview.unwrap()).unwrap(),colored);
    let e=run(&mut p,edit("edit.redo","{}".into()));assert_eq!(preview::rgba(e.preview.unwrap()).unwrap(),moved);
    let e=run(&mut p,edit("object.rotate",r#"{"angle":15}"#.into()));let rotated=preview::rgba(e.preview.unwrap()).unwrap();assert_ne!(moved,rotated);
    let e=run(&mut p,edit("object.scale",r#"{"sx":80,"sy":80}"#.into()));let scaled=preview::rgba(e.preview.unwrap()).unwrap();assert_ne!(rotated,scaled);
    let e=run(&mut p,edit("paint.setStroke",r##"{"color":"#0000ff"}"##.into()));assert!(e.message.starts_with("Operation completed."));
    let e=run(&mut p,edit("shape.ellipse",vector::shape_params([info.board[0]+65.0,info.board[1]+20.0],[info.board[0]+95.0,info.board[1]+50.0]).unwrap()));
    assert_eq!(vector::parse(e.state.vector_info.as_deref().unwrap()).unwrap().total,2);
    let final_pixels=preview::rgba(e.preview.unwrap()).unwrap();
    let bad=run(&mut p,edit("object.scale",r#"{"sx":9999,"sy":9999}"#.into()));assert!(bad.message.contains("InvalidInput"));assert_eq!(preview::rgba(bad.preview.unwrap()).unwrap(),final_pixels);
    let path=root.join("vector-canvas.vectorcraft");
    assert_eq!(run(&mut p,Action::SaveNew(path.clone())).state.dirty,Some(false));
    assert!(run(&mut p,Action::Close(ClosePolicy::RefuseDirty)).state.title.is_none());
    let e=run(&mut p,Action::Open(path));assert_eq!(preview::rgba(e.preview.unwrap()).unwrap(),final_pixels);
    assert_eq!(vector::parse(e.state.vector_info.as_deref().unwrap()).unwrap().total,2);
    assert!(run(&mut p,Action::Close(ClosePolicy::RefuseDirty)).state.title.is_none());assert!(!run(&mut p,Action::Disconnect).state.connected);
    println!("MOSAIC_VECTOR_CANVAS_PASS first-artboard mapping, native paths, paint, transforms, history and persisted pixels");
}
