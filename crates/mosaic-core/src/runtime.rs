//! Experimental local child-process runtime. Trusted executable and parent only.
//! No network listener, sandbox, automatic restart, or durable recovery.
use crate::{adapter::{EngineAdapter, EngineKind}, bridge::{self, Bridge, FilePurpose, Operation, Payload, Reply, Request, VERSION, wire}};
use std::{io::{self, Read, Write}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{atomic::{AtomicU64, Ordering}, mpsc}, thread, time::{Duration, Instant}};

const MAX_PACKET: usize = wire::MAX_FRAME + 16;
const MAX_PATH: usize = 16 * 1024;
static NEXT_WORKER: AtomicU64 = AtomicU64::new(1);
#[derive(Debug)]
pub enum RuntimeError { Io(io::Error), Protocol, Timeout, Exited, Rejected, Exhausted }
type Result<T> = std::result::Result<T, RuntimeError>;
impl From<io::Error> for RuntimeError { fn from(e:io::Error)->Self{Self::Io(e)} }

fn read_packet(r:&mut impl Read)->Result<Option<Vec<u8>>> {
    let mut header=[0u8;4];
    loop {
        match r.read(&mut header[..1]) {
            Ok(0)=>return Ok(None), Ok(1)=>break, Ok(_)=>return Err(RuntimeError::Protocol),
            Err(e) if e.kind()==io::ErrorKind::Interrupted=>continue, Err(e)=>return Err(e.into()),
        }
    }
    r.read_exact(&mut header[1..])?;
    let n=u32::from_le_bytes(header) as usize;
    if n==0 || n>MAX_PACKET {return Err(RuntimeError::Protocol);}
    let mut data=vec![0;n]; r.read_exact(&mut data)?; Ok(Some(data))
}
fn write_packet(w:&mut impl Write,data:&[u8])->Result<()> {
    if data.is_empty()||data.len()>MAX_PACKET{return Err(RuntimeError::Protocol);}
    w.write_all(&(data.len() as u32).to_le_bytes())?;
    w.write_all(data)?;w.flush()?;Ok(())
}
fn engine_tag(e:EngineKind)->u8 {match e{EngineKind::Photo=>0,EngineKind::Vector=>1,EngineKind::Film=>2,EngineKind::Effects=>3,EngineKind::Light=>4,EngineKind::Design=>5,EngineKind::Pdf=>6}}
fn hello(session:u64,engine:EngineKind)->Vec<u8>{
    let mut v=b"MRT1".to_vec();v.extend(VERSION.to_le_bytes());v.extend(session.to_le_bytes());v.push(engine_tag(engine));v
}
/// Worker entry: one broker/engine, inherited pipes. Host establishes incarnation.
/// Control tags: 0 Bridge frame, 1 file grant, 2 clean shutdown, 3 handshake.
pub fn serve(adapter:Box<dyn EngineAdapter>,session:u64,mut input:impl Read,mut output:impl Write)->Result<()> {
    let engine=adapter.kind();
    let mut b=Bridge::with_session(session).map_err(|_|RuntimeError::Protocol)?;
    b.attach(adapter).map_err(|_|RuntimeError::Protocol)?;
    if read_packet(&mut input)?.as_deref()!=Some(hello(session,engine).as_slice()){return Err(RuntimeError::Protocol);}
    write_packet(&mut output,&hello(session,engine))?;
    while let Some(msg)=read_packet(&mut input)? {
        match msg[0] {
            0=>{
                let req=wire::decode_request(&msg[1..]).map_err(|_|RuntimeError::Protocol)?;
                let reply=b.dispatch(req);
                let mut out=vec![0];out.extend(wire::encode_reply(&reply).map_err(|_|RuntimeError::Protocol)?);
                write_packet(&mut output,&out)?;
            }
            1=>{
                if msg.len()<3 || msg.len()-2>MAX_PATH{return Err(RuntimeError::Protocol);}
                let purpose=match msg[1]{0=>FilePurpose::Open,1=>FilePurpose::SaveNew,_=>return Err(RuntimeError::Protocol)};
                let path=std::str::from_utf8(&msg[2..]).map_err(|_|RuntimeError::Protocol)?;
                let mut out=vec![1];
                match b.grant(engine,purpose,PathBuf::from(path)){
                    Ok(id)=>{out.push(0);out.extend(id.to_le_bytes());}
                    Err(_)=>out.push(1),
                }
                write_packet(&mut output,&out)?;
            }
            2 if msg.len()==1=>{
                if b.detach(engine).is_ok(){write_packet(&mut output,&[2,0])?;return Ok(());}
                write_packet(&mut output,&[2,1])?;
            }
            _=>return Err(RuntimeError::Protocol),
        }
    }
    // Parent vanished. No automatic save; recovery is a separate feature.
    Ok(())
}

struct Job { packet:Vec<u8>, reply:mpsc::SyncSender<Result<Vec<u8>>> }
pub struct Worker { child:Child, jobs:Option<mpsc::Sender<Job>>, engine:EngineKind, session:u64, next:u64, timeout:Duration, stopped:bool }
impl Worker {
    /// Absolute, host-selected executable. Never launch a path supplied by an untrusted request.
    pub fn spawn(executable:&Path,engine:EngineKind,timeout:Duration)->Result<Self>{
        if !executable.is_absolute() || timeout.is_zero(){return Err(RuntimeError::Protocol);}
        let session=NEXT_WORKER.fetch_update(Ordering::Relaxed,Ordering::Relaxed,|n|n.checked_add(1)).map_err(|_|RuntimeError::Exhausted)?;
        let mut child=Command::new(executable).arg(session.to_string())
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn()?;
        let (Some(mut input),Some(mut output))=(child.stdin.take(),child.stdout.take()) else {
            let _=child.kill();let _=child.wait();return Err(RuntimeError::Protocol);
        };
        let (tx,rx)=mpsc::channel::<Job>();
        let io_thread=thread::Builder::new().name("mosaic-worker-pipe".into()).spawn(move||{
            while let Ok(job)=rx.recv(){
                let result=write_packet(&mut input,&job.packet).and_then(|_|read_packet(&mut output)).and_then(|r|r.ok_or(RuntimeError::Exited));
                let failed=result.is_err();let _=job.reply.send(result);if failed{break;}
            }
        });
        if let Err(e)=io_thread {let _=child.kill();let _=child.wait();return Err(e.into());}
        let mut w=Self{child,jobs:Some(tx),engine,session,next:1,timeout,stopped:false};
        let expected=hello(session,engine);
        if w.exchange(expected.clone())?!=expected {w.terminate();return Err(RuntimeError::Protocol);}
        match w.request(Operation::Discover)?.result {
            Ok(Payload::Discovery{adapter_version,..}) if adapter_version==crate::adapter::CONTRACT_VERSION=>Ok(w),
            _=>{w.terminate();Err(RuntimeError::Protocol)}
        }
    }
    pub fn session(&self)->u64{self.session}
    pub fn pid(&self)->u32{self.child.id()}
    pub fn is_running(&mut self)->Result<bool>{
        if self.stopped{return Ok(false);}
        if self.child.try_wait()?.is_some(){self.stopped=true;self.jobs.take();return Ok(false);}
        Ok(true)
    }
    fn exchange(&mut self,packet:Vec<u8>)->Result<Vec<u8>>{
        if !self.is_running()?{return Err(RuntimeError::Exited);}
        let (tx,rx)=mpsc::sync_channel(1);
        if self.jobs.as_ref().ok_or(RuntimeError::Exited)?.send(Job{packet,reply:tx}).is_err(){self.terminate();return Err(RuntimeError::Exited);}
        match rx.recv_timeout(self.timeout){
            Ok(Ok(data))=>Ok(data),
            Ok(Err(e))=>{self.terminate();Err(e)}
            Err(mpsc::RecvTimeoutError::Timeout)=>{self.terminate();Err(RuntimeError::Timeout)}
            Err(_)=>{self.terminate();Err(RuntimeError::Exited)}
        }
    }
    pub fn request(&mut self,operation:Operation)->Result<Reply>{
        let id=self.next;self.next=id.checked_add(1).ok_or(RuntimeError::Exhausted)?;
        let req=Request{version:VERSION,session:self.session,id,engine:self.engine,operation};
        let mut msg=vec![0];msg.extend(wire::encode_request(&req).map_err(|_|RuntimeError::Protocol)?);
        let data=self.exchange(msg)?;
        let reply=if data.first()==Some(&0){wire::decode_reply(&data[1..]).ok()}else{None};
        match reply{
            Some(r) if r.version==VERSION&&r.session==self.session&&r.id==id=>Ok(r),
            _=>{self.terminate();Err(RuntimeError::Protocol)}
        }
    }
    /// Trusted host only. Path is transferred on the private control channel,
    /// never in a Bridge request; not a race-proof filesystem authorization.
    pub fn grant(&mut self,purpose:FilePurpose,path:&Path)->Result<u64>{
        let s=path.to_str().filter(|s|!s.is_empty()&&s.len()<=MAX_PATH).ok_or(RuntimeError::Protocol)?;
        if !path.is_absolute(){return Err(RuntimeError::Protocol);}
        let mut msg=vec![1,match purpose{FilePurpose::Open=>0,FilePurpose::SaveNew=>1}];msg.extend(s.as_bytes());
        let data=self.exchange(msg)?;
        match data.as_slice(){
            [1,1]=>Err(RuntimeError::Rejected),
            [1,0,rest @ ..] if rest.len()==8=>Ok(u64::from_le_bytes(rest.try_into().map_err(|_|RuntimeError::Protocol)?)),
            _=>{self.terminate();Err(RuntimeError::Protocol)}
        }
    }
    /// Clean shutdown refuses an open document, even if saved.
    pub fn shutdown(&mut self)->Result<()>{
        match self.exchange(vec![2])?.as_slice(){
            [2,1]=>return Err(RuntimeError::Rejected),
            [2,0]=>{},
            _=>{self.terminate();return Err(RuntimeError::Protocol)}
        }
        self.jobs.take();
        let start=Instant::now();
        loop{
            if let Some(status)=self.child.try_wait()?{
                self.stopped=true;return if status.success(){Ok(())}else{Err(RuntimeError::Exited)};
            }
            if start.elapsed()>=self.timeout{self.terminate();return Err(RuntimeError::Timeout);}
            thread::sleep(Duration::from_millis(10));
        }
    }
    /// Explicit forced termination: unsaved state may be lost. Never auto-retry.
    pub fn terminate(&mut self){
        self.jobs.take();
        if !self.stopped {let _=self.child.kill();let _=self.child.wait();self.stopped=true;}
    }
}
impl Drop for Worker{fn drop(&mut self){self.terminate();}}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn packet_bounds_and_truncation(){
        let mut b=Vec::new();write_packet(&mut b,b"hello").unwrap();
        assert_eq!(read_packet(&mut b.as_slice()).unwrap(),Some(b"hello".to_vec()));
        for n in 1..b.len(){assert!(read_packet(&mut &b[..n]).is_err());}
        assert!(read_packet(&mut (u32::MAX.to_le_bytes()).as_slice()).is_err());
        assert!(read_packet(&mut [0u8;4].as_slice()).is_err());
        assert!(read_packet(&mut [].as_slice()).unwrap().is_none());
    }
}
