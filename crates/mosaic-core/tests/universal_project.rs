use mosaic_core::{Workspace,universal_project::*};

fn project()->UniversalProject{UniversalProject::new(0xabc123,"Campaign — local").unwrap()}
fn doc(p:&mut UniversalProject,w:Workspace,title:&str,path:&str)->NodeId{p.register(NodeKind::Document(w),title,path).unwrap()}
fn apply_one(p:&mut UniversalProject,target:NodeId)->RefreshPlan{
    let plan=p.ready_updates().into_iter().find(|p|p.target()==target).expect("ready destination");
    // Metadata-only acknowledgment fixture; no actual editor export/import is claimed.
    p.acknowledge_refresh(&plan).unwrap();plan
}
#[test]
fn seven_workspace_project_roundtrip_relocation_and_identity(){
    let mut p=project();let mut ids=Vec::new();
    for (i,w) in Workspace::ALL.into_iter().enumerate(){
        ids.push(doc(&mut p,w,w.name(),&format!("documents/{i}.native")));
    }
    let a=p.register(NodeKind::Asset(AssetKind::Raster),"Shared logo","assets/logo.png").unwrap();
    p.select(Some(ids[2])).unwrap();p.relocate(ids[0],"Sinhala සිංහල","documents/new-photo.pcraft").unwrap();
    assert_eq!(p.search("logo"),vec![a]);assert_eq!(p.search("සිංහල"),vec![ids[0]]);
    let q=UniversalProject::decode(&p.encode().unwrap()).unwrap();
    assert_eq!(q,p);assert_eq!(q.active(),Some(ids[2]));assert_eq!(q.nodes().count(),8);
    let mut r=q.clone();r.remove(ids[6]).unwrap();
    let next=doc(&mut r,Workspace::Pdf,"New PDF","documents/new.pdf");
    assert!(next.value()>a.value());assert_ne!(next,ids[6]);
}
#[test]
fn real_dependency_order_and_revision_propagation_contract(){
    let mut p=project();let photo=doc(&mut p,Workspace::Photo,"Artwork","docs/art.pcraft");
    let film=doc(&mut p,Workspace::Film,"Trailer","docs/trailer.fcproj");
    let design=doc(&mut p,Workspace::Design,"Poster","docs/poster.native");
    let edge=p.link_live(photo,film,Representation::Png).unwrap();
    p.link_live(film,design,Representation::Mp4).unwrap();
    assert_eq!(p.ready_updates().iter().map(|x|x.target()).collect::<Vec<_>>(),vec![film]);
    assert!(!p.export_ready(design).unwrap());
    apply_one(&mut p,film);apply_one(&mut p,design);
    assert!(p.export_ready(design).unwrap());assert!(p.stale_documents().is_empty());
    let old=p.node(photo).unwrap().revision();p.record_commit(photo,old).unwrap();
    assert_eq!(p.stale_documents().into_iter().collect::<Vec<_>>(),vec![film,design]);
    let plan=apply_one(&mut p,film);
    assert_eq!(plan.inputs()[0].link,edge);assert_eq!(plan.inputs()[0].revision,old+1);
    assert_eq!(p.acknowledge_refresh(&plan),Err(Fault::Stale));
    apply_one(&mut p,design);assert!(p.export_ready(design).unwrap());
}
#[test]
fn fan_in_atomic_batch_and_stale_target_notifications(){
    let mut p=project();let a=doc(&mut p,Workspace::Photo,"A","a.pcraft");
    let b=doc(&mut p,Workspace::Vector,"B","b.svg");
    let t=doc(&mut p,Workspace::Film,"T","t.fcproj");
    let l1=p.link_live(a,t,Representation::Png).unwrap();let l2=p.link_live(b,t,Representation::Svg).unwrap();
    let old=p.ready_updates().pop().unwrap();assert_eq!(old.inputs().len(),2);
    p.record_commit(a,1).unwrap();
    assert_eq!(p.validate_refresh(&old),Err(Fault::Stale));
    assert_eq!(p.link(l1).unwrap().applied_revision(),0);
    let plan=p.ready_updates().pop().unwrap();p.record_commit(t,1).unwrap();
    assert_eq!(p.acknowledge_refresh(&plan),Err(Fault::Stale));
    let plan=apply_one(&mut p,t);assert_eq!(plan.inputs().len(),2);
    assert_eq!(p.link(l1).unwrap().applied_revision(),2);
    assert_eq!(p.link(l2).unwrap().applied_revision(),1);
    assert_eq!(p.record_commit(a,1),Err(Fault::Stale));
}
#[test]
fn snapshot_does_not_update_and_cycles_or_deletions_fail_closed(){
    let mut p=project();let a=doc(&mut p,Workspace::Photo,"A","a.pcraft");
    let b=doc(&mut p,Workspace::Film,"B","b.fcproj");
    let c=doc(&mut p,Workspace::Design,"C","c.native");
    let s=p.record_snapshot(a,b,Representation::Png,1).unwrap();
    p.link_live(b,c,Representation::Mp4).unwrap();apply_one(&mut p,c);
    p.record_commit(a,1).unwrap();
    assert!(p.ready_updates().is_empty());assert_eq!(p.link(s).unwrap().applied_revision(),1);
    assert_eq!(p.link_live(c,a,Representation::Png),Err(Fault::Cycle));
    assert_eq!(p.link_live(a,a,Representation::Png),Err(Fault::Cycle));
    assert_eq!(p.remove(a),Err(Fault::InUse));
    assert_eq!(p.record_snapshot(a,c,Representation::Png,1),Err(Fault::Stale));
    p.unlink(s).unwrap();p.remove(a).unwrap();
}
#[test]
fn asset_type_paths_and_namespace_guards(){
    let mut p=project();let a=p.register(NodeKind::Asset(AssetKind::Audio),"Sound","assets/sound.wav").unwrap();
    let f=doc(&mut p,Workspace::Film,"Film","docs/film.fcproj");
    assert_eq!(p.link_live(a,f,Representation::Png),Err(Fault::Invalid));
    assert_eq!(p.link_live(f,a,Representation::Wav),Err(Fault::WrongTarget));
    assert_eq!(p.select(Some(a)),Err(Fault::WrongTarget));
    for path in ["../a","/tmp/a","C:/a","a\\b","assets//a","assets/NUL.txt","assets/LPT1.txt","a.","a\tb"]{
        assert_eq!(p.register(NodeKind::Asset(AssetKind::Other),"Bad",path),Err(Fault::Invalid));
    }
    for path in ["ASSETS/SOUND.WAV","assets","assets/sound.wav/sub"]{
        assert_eq!(p.register(NodeKind::Asset(AssetKind::Other),"Collision",path),Err(Fault::Duplicate));
    }
    let link=p.link_live(a,f,Representation::Wav).unwrap();
    assert_eq!(p.link_live(a,f,Representation::Wav),Err(Fault::Duplicate));
    let old=p.ready_updates().pop().unwrap();p.unlink(link).unwrap();
    let new=p.link_live(a,f,Representation::Wav).unwrap();assert_ne!(new,link);
    assert_eq!(p.acknowledge_refresh(&old),Err(Fault::Stale));
}
#[test]
fn restart_preserves_pending_graph_and_rejects_corruption(){
    let mut p=project();let a=doc(&mut p,Workspace::Photo,"A","a.pcraft");let b=doc(&mut p,Workspace::Film,"B","b.fcproj");
    p.link_live(a,b,Representation::Png).unwrap();let before=p.ready_updates();
    let data=p.encode().unwrap();let q=UniversalProject::decode(&data).unwrap();
    assert_eq!(q,p);assert_eq!(q.ready_updates(),before);
    let text=String::from_utf8(data).unwrap();
    for bad in [text.replace("MOSAIC_PROJECT\t1","MOSAIC_PROJECT\t2"),text.replace("link\t3\t1\t2","link\t3\t9\t2"),text.replace("link\t3\t1\t2","link\t3\t1\t1"),text.replace("live\tpng\t0","live\tpng\t9"),text.replace("end\t2\t1","end\t2\t2"),text.replace("a.pcraft","../a"),format!("{text}extra\n")]{
        assert!(UniversalProject::decode(bad.as_bytes()).is_err(),"{bad}");
    }
    assert!(UniversalProject::decode(&vec![0;MAX_BYTES+1]).is_err());
    let other=UniversalProject::new(0xabc124,"Other").unwrap();
    assert_eq!(other.validate_refresh(&before[0]),Err(Fault::Stale));
}
#[test]
fn immutable_checkpoint_survives_new_process_style_reload(){
    let dir=std::env::temp_dir().join(format!("mosaic-universal-project-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut p=project();let a=doc(&mut p,Workspace::Photo,"A","a.pcraft");let b=doc(&mut p,Workspace::Film,"B","b.fcproj");
    p.link_live(a,b,Representation::Png).unwrap();let first=dir.join("project-1.mosaic");
    p.write_checkpoint(&first).unwrap();let mut reopened=UniversalProject::read_checkpoint(&first).unwrap();
    apply_one(&mut reopened,b);
    assert!(reopened.write_checkpoint(&first).is_err());
    assert_eq!(UniversalProject::read_checkpoint(&first).unwrap(),p);
    let next=dir.join("project-2.mosaic");reopened.write_checkpoint(&next).unwrap();
    assert_eq!(UniversalProject::read_checkpoint(&next).unwrap(),reopened);
    std::fs::remove_dir_all(dir).unwrap();
}
