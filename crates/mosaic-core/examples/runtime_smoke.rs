//! End-to-end private CI smoke using two real worker executables.
use mosaic_core::{adapter::{ClosePolicy,EngineKind},bridge::{Fault,FilePurpose,Operation,Payload},runtime::{RuntimeError,Worker}};
use std::{path::PathBuf,time::Duration};
fn doc(p:Payload)->mosaic_core::bridge::Document{match p{Payload::Document(d)=>d,_=>panic!("expected document")}}
fn main(){
    let args:Vec<_>=std::env::args_os().skip(1).map(PathBuf::from).collect();
    assert_eq!(args.len(),3,"photo worker, film worker, private scratch directory");
    let mut p=Worker::spawn(&args[0],EngineKind::Photo,Duration::from_secs(30)).unwrap();
    let mut f=Worker::spawn(&args[1],EngineKind::Film,Duration::from_secs(30)).unwrap();
    assert_ne!(p.pid(),f.pid());assert_ne!(p.session(),f.session());
    assert!(p.is_running().unwrap()&&f.is_running().unwrap());
    let a=doc(p.request(Operation::Create{title:"Runtime photo".into()}).unwrap().result.unwrap());
    let b=doc(f.request(Operation::Create{title:"Runtime film".into()}).unwrap().result.unwrap());
    assert!(matches!(f.request(Operation::Dirty{document:a}).unwrap().result,Err(Fault::StaleDocument)));
    p.request(Operation::Command{document:a,id:"layer.new.layer".into(),params:r#"{"name":"Runtime layer"}"#.into()}).unwrap().result.unwrap();
    p.request(Operation::Command{document:a,id:"edit.fill".into(),params:r##"{"color":"#336699"}"##.into()}).unwrap().result.unwrap();
    f.request(Operation::Command{document:b,id:"markers.add".into(),params:r#"{"frame":0,"name":"Runtime marker"}"#.into()}).unwrap().result.unwrap();
    assert!(matches!(p.request(Operation::Close{document:a,policy:ClosePolicy::RefuseDirty}).unwrap().result,Err(Fault::DirtyDocument)));
    assert!(matches!(f.shutdown(),Err(RuntimeError::Rejected)));
    let photo_path=args[2].join("runtime.pcraft");
    let film_path=args[2].join("runtime.fcproj");
    let g=p.grant(FilePurpose::SaveNew,&photo_path).unwrap();
    p.request(Operation::SaveNew{document:a,grant:g}).unwrap().result.unwrap();
    let g=f.grant(FilePurpose::SaveNew,&film_path).unwrap();
    f.request(Operation::SaveNew{document:b,grant:g}).unwrap().result.unwrap();
    assert!(photo_path.metadata().unwrap().len()>0&&film_path.metadata().unwrap().len()>0);
    let preview=match p.request(Operation::Preview{document:a}).unwrap().result.unwrap(){Payload::Preview(p)=>p,_=>panic!("preview")};
    let frame=match f.request(Operation::Preview{document:b}).unwrap().result.unwrap(){Payload::Preview(p)=>p,_=>panic!("preview")};
    // Force-kill a real worker; the other native process must remain usable.
    p.terminate();assert!(!p.is_running().unwrap());
    assert!(matches!(p.request(Operation::Dirty{document:a}),Err(RuntimeError::Exited)));
    assert!(f.is_running().unwrap());
    let other=match f.request(Operation::Preview{document:b}).unwrap().result.unwrap(){Payload::Preview(p)=>p,_=>panic!("preview")};
    assert_eq!(frame.bytes,other.bytes);
    let mut restarted=Worker::spawn(&args[0],EngineKind::Photo,Duration::from_secs(30)).unwrap();
    assert_ne!(restarted.session(),a.session);
    let g=restarted.grant(FilePurpose::Open,&photo_path).unwrap();
    let c=doc(restarted.request(Operation::Open{grant:g}).unwrap().result.unwrap());
    assert!(matches!(restarted.request(Operation::Dirty{document:a}).unwrap().result,Err(Fault::StaleDocument)));
    let again=match restarted.request(Operation::Preview{document:c}).unwrap().result.unwrap(){Payload::Preview(p)=>p,_=>panic!("preview")};
    assert_eq!((preview.width,preview.height,preview.encoding),(again.width,again.height,again.encoding));
    // Native PNG metadata/encoding need not be byte-identical after reopen.
    assert!(!again.bytes.is_empty());
    restarted.request(Operation::Close{document:c,policy:ClosePolicy::RefuseDirty}).unwrap().result.unwrap();
    restarted.shutdown().unwrap();
    f.request(Operation::Close{document:b,policy:ClosePolicy::RefuseDirty}).unwrap().result.unwrap();
    let g=f.grant(FilePurpose::Open,&film_path).unwrap();
    let d=doc(f.request(Operation::Open{grant:g}).unwrap().result.unwrap());
    let info=match f.request(Operation::Command{document:d,id:"sequence.inspect".into(),params:"{}".into()}).unwrap().result.unwrap(){Payload::Command(s)=>s,_=>panic!("command")};
    assert!(info.contains("Runtime marker"));
    f.request(Operation::Close{document:d,policy:ClosePolicy::RefuseDirty}).unwrap().result.unwrap();
    f.shutdown().unwrap();
    println!("MOSAIC_RUNTIME_PASS two real worker PIDs, native saves, forced termination, explicit reopen and independent shutdown");
}
