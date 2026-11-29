//! Explicit native CI test: the same controller and decoder modules as the desktop.
#[path="../src/controller.rs"] mod controller;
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
