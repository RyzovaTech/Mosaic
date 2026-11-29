//! Bounded request/reply frames for the local Bridge proof.
//! Not a network listener. Transport must authenticate peers and impose timeouts.
use crate::adapter::{Capability,ClosePolicy,EngineKind,Preview,PreviewEncoding,MAX_PREVIEW_BYTES,MAX_COMMAND_BYTES};
use super::{Document,Fault,Operation,Payload,Reply,Request,MAX_REPLY_TEXT};
pub const MAX_FRAME:usize=MAX_PREVIEW_BYTES+4096;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum WireError { Size, Invalid, Truncated }
type R<T>=Result<T,WireError>;
const ENGINES:[EngineKind;7]=[EngineKind::Photo,EngineKind::Vector,EngineKind::Film,EngineKind::Effects,EngineKind::Light,EngineKind::Design,EngineKind::Pdf];
const CAPS:[Capability;7]=[Capability::Create,Capability::OpenNative,Capability::SaveNewNative,Capability::Close,Capability::DirtyState,Capability::Command,Capability::Preview];
const FAULTS:[Fault;15]=[Fault::Version,Fault::WrongSession,Fault::Replay,Fault::EngineUnavailable,Fault::Busy,Fault::MissingDocument,Fault::StaleDocument,Fault::DirtyDocument,Fault::Unsupported,Fault::InvalidInput,Fault::PreviewLimit,Fault::NativeFailure,Fault::Exhausted,Fault::InvalidGrant,Fault::ReplyTooLarge];
fn tag<T:PartialEq>(v:T,values:&[T])->R<u8>{values.iter().position(|x|*x==v).map(|i|i as u8).ok_or(WireError::Invalid)}
fn pick<T:Copy>(v:u8,values:&[T])->R<T>{values.get(v as usize).copied().ok_or(WireError::Invalid)}
struct Writer(Vec<u8>);
impl Writer {
    fn new(kind:u8)->Self{Self(vec![b'M',b'B',b'R',b'1',kind])}
    fn byte(&mut self,v:u8){self.0.push(v);}
    fn u16(&mut self,v:u16){self.0.extend(v.to_le_bytes());}
    fn u32(&mut self,v:u32){self.0.extend(v.to_le_bytes());}
    fn u64(&mut self,v:u64){self.0.extend(v.to_le_bytes());}
    fn bytes(&mut self,v:&[u8],max:usize)->R<()>{
        if v.len()>max{return Err(WireError::Size);}
        self.u32(v.len() as u32);self.0.extend_from_slice(v);Ok(())
    }
    fn text(&mut self,v:&str,max:usize)->R<()>{self.bytes(v.as_bytes(),max)}
    fn engine(&mut self,e:EngineKind)->R<()>{self.byte(tag(e,&ENGINES)?);Ok(())}
    fn doc(&mut self,d:Document)->R<()>{self.u64(d.session);self.u64(d.id);self.engine(d.engine)}
    fn frame(self)->R<Vec<u8>>{
        if self.0.len()>MAX_FRAME{return Err(WireError::Size);}
        let mut out=(self.0.len() as u32).to_le_bytes().to_vec();out.extend(self.0);Ok(out)
    }
}
struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a>{
    fn frame(data:&'a [u8],kind:u8)->R<Self>{
        let mut r=Self(data);let n=r.u32()? as usize;
        if n>MAX_FRAME{return Err(WireError::Size);}
        if r.0.len()!=n{return Err(WireError::Invalid);}
        if r.take(4)?!=b"MBR1" || r.byte()?!=kind{return Err(WireError::Invalid);}
        Ok(r)
    }
    fn take(&mut self,n:usize)->R<&'a [u8]>{
        if n>self.0.len(){return Err(WireError::Truncated);}
        let (a,b)=self.0.split_at(n);self.0=b;Ok(a)
    }
    fn byte(&mut self)->R<u8>{Ok(self.take(1)?[0])}
    fn u16(&mut self)->R<u16>{Ok(u16::from_le_bytes(self.take(2)?.try_into().map_err(|_|WireError::Invalid)?))}
    fn u32(&mut self)->R<u32>{Ok(u32::from_le_bytes(self.take(4)?.try_into().map_err(|_|WireError::Invalid)?))}
    fn u64(&mut self)->R<u64>{Ok(u64::from_le_bytes(self.take(8)?.try_into().map_err(|_|WireError::Invalid)?))}
    fn bytes(&mut self,max:usize)->R<&'a [u8]>{let n=self.u32()? as usize;if n>max{return Err(WireError::Size);}self.take(n)}
    fn text(&mut self,max:usize)->R<String>{String::from_utf8(self.bytes(max)?.to_vec()).map_err(|_|WireError::Invalid)}
    fn engine(&mut self)->R<EngineKind>{pick(self.byte()?,&ENGINES)}
    fn doc(&mut self)->R<Document>{Ok(Document{session:self.u64()?,id:self.u64()?,engine:self.engine()?})}
    fn done(self)->R<()>{if self.0.is_empty(){Ok(())}else{Err(WireError::Invalid)}}
}
pub fn encode_request(r:&Request)->R<Vec<u8>>{
    let mut w=Writer::new(0);w.u16(r.version);w.u64(r.session);w.u64(r.id);w.engine(r.engine)?;
    match &r.operation{
        Operation::Discover=>w.byte(0),
        Operation::Create{title}=>{w.byte(1);w.text(title,480)?;}
        Operation::Open{grant}=>{w.byte(2);w.u64(*grant);}
        Operation::SaveNew{document,grant}=>{w.byte(3);w.doc(*document)?;w.u64(*grant);}
        Operation::Dirty{document}=>{w.byte(4);w.doc(*document)?;}
        Operation::Command{document,id,params}=>{w.byte(5);w.doc(*document)?;w.text(id,128)?;w.text(params,MAX_COMMAND_BYTES)?;}
        Operation::Preview{document}=>{w.byte(6);w.doc(*document)?;}
        Operation::Close{document,policy}=>{w.byte(7);w.doc(*document)?;w.byte(u8::from(*policy==ClosePolicy::Discard));}
    }
    w.frame()
}
pub fn decode_request(data:&[u8])->R<Request>{
    let mut r=Reader::frame(data,0)?;
    let version=r.u16()?;let session=r.u64()?;let id=r.u64()?;let engine=r.engine()?;
    let operation=match r.byte()?{
        0=>Operation::Discover,1=>Operation::Create{title:r.text(480)?},2=>Operation::Open{grant:r.u64()?},
        3=>Operation::SaveNew{document:r.doc()?,grant:r.u64()?},4=>Operation::Dirty{document:r.doc()?},
        5=>Operation::Command{document:r.doc()?,id:r.text(128)?,params:r.text(MAX_COMMAND_BYTES)?},
        6=>Operation::Preview{document:r.doc()?},
        7=>{let document=r.doc()?;let policy=match r.byte()?{0=>ClosePolicy::RefuseDirty,1=>ClosePolicy::Discard,_=>return Err(WireError::Invalid)};Operation::Close{document,policy}},
        _=>return Err(WireError::Invalid),
    };r.done()?;Ok(Request{version,session,id,engine,operation})
}
pub fn encode_reply(r:&Reply)->R<Vec<u8>>{
    let mut w=Writer::new(1);w.u16(r.version);w.u64(r.session);w.u64(r.id);
    match &r.result{
        Err(f)=>{w.byte(0);w.byte(tag(*f,&FAULTS)?);}
        Ok(Payload::Done)=>w.byte(1),
        Ok(Payload::Document(d))=>{w.byte(2);w.doc(*d)?;}
        Ok(Payload::Dirty(d))=>{w.byte(3);w.byte(u8::from(*d));}
        Ok(Payload::Command(s))=>{w.byte(4);w.text(s,MAX_REPLY_TEXT)?;}
        Ok(Payload::Preview(p))=>{p.validate().map_err(|_|WireError::Invalid)?;w.byte(5);w.u32(p.width);w.u32(p.height);w.byte(match p.encoding{PreviewEncoding::Png=>0,PreviewEncoding::Rgba8=>1});w.bytes(&p.bytes,MAX_PREVIEW_BYTES)?;}
        Ok(Payload::Discovery{adapter_version,capabilities,commands})=>{
            if capabilities.len()>7||commands.len()>256{return Err(WireError::Size);}
            w.byte(6);w.u16(*adapter_version);w.byte(capabilities.len() as u8);
            for &c in capabilities{w.byte(tag(c,&CAPS)?);}
            w.u16(commands.len() as u16);for c in commands{w.text(c,128)?;}
        }
    }w.frame()
}
pub fn decode_reply(data:&[u8])->R<Reply>{
    let mut r=Reader::frame(data,1)?;let version=r.u16()?;let session=r.u64()?;let id=r.u64()?;
    let result=match r.byte()?{
        0=>Err(pick(r.byte()?,&FAULTS)?),1=>Ok(Payload::Done),2=>Ok(Payload::Document(r.doc()?)),
        3=>Ok(Payload::Dirty(match r.byte()?{0=>false,1=>true,_=>return Err(WireError::Invalid)})),
        4=>Ok(Payload::Command(r.text(MAX_REPLY_TEXT)?)),
        5=>{let width=r.u32()?;let height=r.u32()?;let encoding=match r.byte()?{0=>PreviewEncoding::Png,1=>PreviewEncoding::Rgba8,_=>return Err(WireError::Invalid)};
            let p=Preview{width,height,encoding,bytes:r.bytes(MAX_PREVIEW_BYTES)?.to_vec()};p.validate().map_err(|_|WireError::Invalid)?;Ok(Payload::Preview(p))}
        6=>{let adapter_version=r.u16()?;let n=r.byte()?;if n>7{return Err(WireError::Size);}let mut capabilities=Vec::new();for _ in 0..n{capabilities.push(pick(r.byte()?,&CAPS)?);}
            let n=r.u16()?;if n>256{return Err(WireError::Size);}let mut commands=Vec::new();for _ in 0..n{commands.push(r.text(128)?);}
            Ok(Payload::Discovery{adapter_version,capabilities,commands})}
        _=>return Err(WireError::Invalid),
    };r.done()?;Ok(Reply{version,session,id,result})
}
/// In-memory transport proof, using the exact same bounded wire frames both ways.
pub fn exchange(bridge:&mut super::Bridge,request:&[u8])->R<Vec<u8>>{
    let request=decode_request(request)?;
    encode_reply(&bridge.dispatch(request))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn all_request_variants_roundtrip_and_truncations_fail(){
        let doc=Document{session:9,id:12,engine:EngineKind::Photo};
        for operation in [Operation::Discover,Operation::Create{title:"ආයුබෝවන්".into()},Operation::Open{grant:3},
            Operation::SaveNew{document:doc,grant:4},Operation::Dirty{document:doc},
            Operation::Command{document:doc,id:"edit.fill".into(),params:"{}".into()},Operation::Preview{document:doc},Operation::Close{document:doc,policy:ClosePolicy::Discard}]{
            let r=Request{version:1,session:9,id:1,engine:EngineKind::Photo,operation};let bytes=encode_request(&r).unwrap();assert_eq!(decode_request(&bytes).unwrap(),r);
            for i in 0..bytes.len(){assert!(decode_request(&bytes[..i]).is_err());}
            let mut trailing=bytes;trailing.push(0);assert!(decode_request(&trailing).is_err());
        }
    }
    #[test]
    fn malformed_frame_never_dispatches(){
        let mut b=super::super::Bridge::new().unwrap();
        assert!(exchange(&mut b,&[255;4]).is_err());
        let r=Request{version:1,session:b.session(),id:1,engine:EngineKind::Pdf,operation:Operation::Discover};
        let reply=decode_reply(&exchange(&mut b,&encode_request(&r).unwrap()).unwrap()).unwrap();
        assert!(matches!(reply.result,Err(Fault::EngineUnavailable)));
        let reply=decode_reply(&exchange(&mut b,&encode_request(&r).unwrap()).unwrap()).unwrap();
        assert!(matches!(reply.result,Err(Fault::Replay)));
    }
}
