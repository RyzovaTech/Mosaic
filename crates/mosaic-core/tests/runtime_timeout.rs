//! Linux test helper: trusted executable that never answers handshake.
#[cfg(unix)]
#[test]
fn stalled_worker_is_terminated_on_handshake_timeout(){
    use mosaic_core::{adapter::EngineKind,runtime::{RuntimeError,Worker}};
    use std::{fs,os::unix::fs::PermissionsExt,time::{Duration,Instant}};
    let dir=std::env::temp_dir().join(format!("mosaic-timeout-{}",std::process::id()));
    fs::create_dir(&dir).unwrap();
    let executable=dir.join("stall");
    fs::write(&executable,"#!/bin/sh\nexec sleep 60\n").unwrap();
    fs::set_permissions(&executable,fs::Permissions::from_mode(0o700)).unwrap();
    let start=Instant::now();
    let r=Worker::spawn(&executable,EngineKind::Photo,Duration::from_millis(150));
    assert!(matches!(r,Err(RuntimeError::Timeout)));
    assert!(start.elapsed()<Duration::from_secs(10));
    fs::remove_dir_all(dir).unwrap();
}
