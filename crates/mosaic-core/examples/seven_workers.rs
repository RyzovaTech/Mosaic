//! Private Linux CI: all seven actual native child processes, capability-aware.
use mosaic_core::{adapter::{ClosePolicy,EngineKind,Capability},bridge::{Document,Fault,FilePurpose,Operation,Payload},runtime::{Worker,RuntimeError}};
use std::{path::{Path,PathBuf},time::Duration};
fn doc(p:Payload)->Document{match p{Payload::Document(d)=>d,_=>panic!("document")}}
fn call(w:&mut Worker,op:Operation)->Payload{
    let pid=w.pid();let detail=format!("{op:?}");
    w.request(op).unwrap_or_else(|e|panic!("worker {pid}, {detail}: transport {e:?}")).result.unwrap_or_else(|e|panic!("worker {pid}, {detail}: bridge {e:?}"))
}
fn cmd(w:&mut Worker,d:Document,id:&str,params:&str)->String{
    match call(w,Operation::Command{document:d,id:id.into(),params:params.into()}){Payload::Command(s)=>s,_=>panic!("command")}
}
fn preview(w:&mut Worker,d:Document)->(u32,u32,Vec<u8>){
    match call(w,Operation::Preview{document:d}){Payload::Preview(p)=>{p.validate().unwrap();(p.width,p.height,p.bytes)},_=>panic!("preview")}
}
fn save(w:&mut Worker,d:Document,p:&Path){let grant=w.grant(FilePurpose::SaveNew,p).unwrap();call(w,Operation::SaveNew{document:d,grant});}
fn open(w:&mut Worker,p:&Path)->Document{let grant=w.grant(FilePurpose::Open,p).unwrap();doc(call(w,Operation::Open{grant}))}
fn close(w:&mut Worker,d:Document){call(w,Operation::Close{document:d,policy:ClosePolicy::RefuseDirty});}
fn main(){
    let root=PathBuf::from(std::env::args_os().nth(1).expect("private scratch"));
    let spec=[("photocraft",EngineKind::Photo,"pcraft"),("vectorcraft",EngineKind::Vector,"vectorcraft"),("filmcraft",EngineKind::Film,"fcproj"),("effectcraft",EngineKind::Effects,"ecproj"),("lightcraft",EngineKind::Light,""),("designcraft",EngineKind::Design,"designcraft"),("pdfcraft",EngineKind::Pdf,"pdf")];
    let mut workers:Vec<_>=spec.iter().map(|(name,kind,_)|Worker::spawn(&root.join(format!("{name}-worker")),*kind,Duration::from_secs(60)).unwrap()).collect();
    let pids:std::collections::HashSet<_>=workers.iter().map(Worker::pid).collect();assert_eq!(pids.len(),7);
    let sessions:std::collections::HashSet<_>=workers.iter().map(Worker::session).collect();assert_eq!(sessions.len(),7);
    assert!(workers.iter_mut().all(|w|w.is_running().unwrap()));
    let mut documents=Vec::new();
    for (i,(name,kind,_)) in spec.iter().enumerate(){
        let w=&mut workers[i];
        let caps=match call(w,Operation::Discover){Payload::Discovery{capabilities,..}=>capabilities,_=>panic!("discovery")};
        if *kind==EngineKind::Light{
            assert!(!caps.contains(&Capability::Create)&&!caps.contains(&Capability::SaveNewNative)&&!caps.contains(&Capability::Preview));
            assert!(matches!(w.request(Operation::Create{title:"no".into()}).unwrap().result,Err(Fault::Unsupported)));
            documents.push(open(w,&root.join("light-fixture")));
        }else{
            assert!(caps.contains(&Capability::Preview)&&caps.contains(&Capability::SaveNewNative));
            documents.push(doc(call(w,Operation::Create{title:format!("Mosaic {name}")})));
        }
    }
    for i in 0..7{assert!(matches!(workers[i].request(Operation::Dirty{document:documents[(i+1)%7]}).unwrap().result,Err(Fault::StaleDocument)));}
    let a=documents[0];cmd(&mut workers[0],a,"layer.new.layer",r#"{"name":"Seven engines"}"#);cmd(&mut workers[0],a,"edit.fill",r##"{"color":"#336699"}"##);
    cmd(&mut workers[1],documents[1],"shape.rectangle",r#"{"x":10,"y":10,"width":50,"height":40}"#);
    cmd(&mut workers[2],documents[2],"markers.add",r#"{"frame":0,"name":"Seven engines"}"#);
    cmd(&mut workers[3],documents[3],"layer.newSolid",r#"{"name":"Seven engines"}"#);
    cmd(&mut workers[4],documents[4],"photo.rate",r#"{"rating":4}"#);
    assert_eq!(cmd(&mut workers[4],documents[4],"catalog.inspectRating","{}"),"{\"rating\":4}");
    cmd(&mut workers[5],documents[5],"frame.create",r#"{"rect":[0,0,100,100],"content":"text","text":"Seven engines","caret":false}"#);
    // PDF adapter has a deliberately closed command grammar; reject malformed,
    // duplicate or extra fields rather than treating them as valid rotation.
    for bad in [r#"{"degrees":9 0}"#,r#"{"de grees":90}"#,r#"{"degrees":90,"degrees":90}"#,r#"{"degrees":90,"extra":0}"#,r#"{"degrees":90.0}"#,r#"{"degrees":180}"#,r#"{"degrees":90} trailing"#]{
        assert!(matches!(workers[6].request(Operation::Command{document:documents[6],id:"page.rotate".into(),params:bad.into()}).unwrap().result,Err(Fault::InvalidInput)));
    }
    assert!(cmd(&mut workers[6],documents[6],"page.inspect"," { \n } ").contains("\"rotation\":0"));
    cmd(&mut workers[6],documents[6],"page.rotate",r#" { "degrees" : 90 } "#);
    assert!(cmd(&mut workers[6],documents[6],"page.inspect","{}").contains("\"rotation\":90"));
    let mut previews=Vec::new();
    for i in 0..7{
        let d=documents[i];
        if i==4{
            assert!(matches!(workers[i].request(Operation::Preview{document:d}).unwrap().result,Err(Fault::Unsupported)));
            assert!(matches!(call(&mut workers[i],Operation::Dirty{document:d}),Payload::Dirty(false)));
            previews.push(None);continue;
        }
        assert!(matches!(call(&mut workers[i],Operation::Dirty{document:d}),Payload::Dirty(true)));
        assert!(matches!(workers[i].request(Operation::Close{document:d,policy:ClosePolicy::RefuseDirty}).unwrap().result,Err(Fault::DirtyDocument)));
        let p=preview(&mut workers[i],d);
        let path=root.join(format!("seven.{}",spec[i].2));
        save(&mut workers[i],d,&path);
        assert!(path.metadata().unwrap().len()>0);
        assert!(matches!(call(&mut workers[i],Operation::Dirty{document:d}),Payload::Dirty(false)));
        previews.push(Some(p));
    }
    // Termination of one actual worker must not disrupt any of the six peers.
    workers[0].terminate();
    assert!(matches!(workers[0].request(Operation::Dirty{document:a}),Err(RuntimeError::Exited)));
    for i in 1..7{
        assert!(workers[i].is_running().unwrap());
        assert!(matches!(call(&mut workers[i],Operation::Dirty{document:documents[i]}),Payload::Dirty(false)));
    }
    workers[0]=Worker::spawn(&root.join("photocraft-worker"),EngineKind::Photo,Duration::from_secs(60)).unwrap();
    for i in 0..7{
        let w=&mut workers[i];let old=documents[i];
        if i!=0{close(w,old);}
        let path=if i==4{root.join("light-fixture")}else{root.join(format!("seven.{}",spec[i].2))};
        let d=open(w,&path);
        assert_ne!(d,old);assert!(matches!(w.request(Operation::Dirty{document:old}).unwrap().result,Err(Fault::StaleDocument)));
        if i==4{assert_eq!(cmd(w,d,"catalog.inspectRating","{}"),"{\"rating\":4}");}
        else{
            let p=preview(w,d);let before=previews[i].as_ref().unwrap();
            assert_eq!((p.0,p.1),(before.0,before.1));assert!(!p.2.is_empty());
            // RGBA renderers are expected deterministic for synthetic inputs.
            if i==2||i==3||i==6{assert_eq!(&p.2,&before.2);}
        }
        if i==2{assert!(cmd(w,d,"sequence.inspect","{}").contains("Seven engines"));}
        if i==6{assert!(cmd(w,d,"page.inspect","{}").contains("\"rotation\":90"));}
        close(w,d);w.shutdown().unwrap();
        println!("NATIVE_WORKER_PASS {}",spec[i].0);
    }
    println!("MOSAIC_SEVEN_WORKERS_PASS 7 real concurrent worker PIDs, six previews and native file round trips, catalog journal round trip, forced termination isolation");
}
