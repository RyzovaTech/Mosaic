mod adapter_contract;
use adapter_contract::*;
use pdfcraft_engine::{Session,DocId,Edit};
use serde_json::{Value,json};
use std::{io::Write,path::Path,sync::Arc};
struct PdfAdapter{slot:Slot,native:Session,id:Option<DocId>}
impl PdfAdapter{
    fn session()->Session{let mut s=Session::new();s.set_javascript(false);s}
    fn new()->Result<Self>{Ok(Self{slot:Slot::new(EngineKind::Pdf)?,native:Self::session(),id:None})}
    fn native_id(&self,d:DocumentToken)->Result<DocId>{self.slot.require(d)?;self.id.ok_or(AdapterError::MissingDocument)}
}
impl EngineAdapter for PdfAdapter{
    fn kind(&self)->EngineKind{EngineKind::Pdf}
    fn capabilities(&self)->&'static [Capability]{PROOF_CAPABILITIES}
    fn commands(&self)->&'static [&'static str]{&["page.rotate","page.inspect"]}
    fn create(&mut self,title:&str)->Result<DocumentToken>{
        self.slot.can_admit()?;check_title(title)?;
        let mut s=Self::session();
        let bytes=s.create_blank(128.0,96.0,1).map_err(native_error)?;
        let id=s.open_new(format!("{title}.pdf"),bytes).map_err(native_error)?;
        self.native=s;self.id=Some(id);self.slot.admit()
    }
    fn open(&mut self,path:&Path)->Result<DocumentToken>{
        self.slot.can_admit()?;let p=native_path(path,"pdf")?;
        let bytes=Arc::new(std::fs::read(path).map_err(native_error)?);
        let mut s=Self::session();
        let id=s.open(p,Some(p.to_owned()),bytes,None).map_err(native_error)?;
        self.native=s;self.id=Some(id);self.slot.admit()
    }
    fn save_new(&mut self,d:DocumentToken,path:&Path)->Result<()>{
        let id=self.native_id(d)?;let p=native_path(path,"pdf")?;
        if path.symlink_metadata().is_ok(){return Err(AdapterError::InvalidInput);}
        let bytes=self.native.save_bytes(id).map_err(native_error)?;
        self.native.check_save(id,&bytes).map_err(native_error)?;
        let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(native_error)?;
        if let Err(e)=f.write_all(&bytes).and_then(|_|f.sync_all()){
            drop(f);let _=std::fs::remove_file(path);return Err(native_error(e));
        }
        drop(f);
        self.native.mark_saved(id,bytes,Some(p.to_owned())).map_err(native_error)
    }
    fn dirty(&self,d:DocumentToken)->Result<bool>{Ok(self.native.get(self.native_id(d)?).ok_or(AdapterError::MissingDocument)?.dirty)}
    fn execute(&mut self,d:DocumentToken,cmd:&str,params:&str)->Result<String>{
        let id=self.native_id(d)?;check_command(cmd,params,self.commands())?;
        let p:Value=serde_json::from_str(params).map_err(native_error)?;
        if !p.is_object(){return Err(AdapterError::InvalidInput);}
        match cmd{
            "page.rotate"=>{
                if p!=json!({"degrees":90}){return Err(AdapterError::InvalidInput);}
                self.native.apply(id,Edit::RotatePages{pages:vec![0],degrees:90}).map_err(native_error)?;
                Ok("{}".into())
            }
            "page.inspect"=>{
                if p!=json!({}){return Err(AdapterError::InvalidInput);}
                let state=self.native.get(id).ok_or(AdapterError::MissingDocument)?;
                let page=state.info.pages.first().ok_or(AdapterError::Unsupported)?;
                Ok(json!({"pages":state.info.pages.len(),"rotation":page.rotation}).to_string())
            }
            _=>Err(AdapterError::Unsupported),
        }
    }
    fn preview(&self,d:DocumentToken)->Result<Preview>{
        let id=self.native_id(d)?;
        let state=self.native.get(id).ok_or(AdapterError::MissingDocument)?;
        let page=state.info.pages.first().ok_or(AdapterError::Unsupported)?;
        let side=page.width.max(page.height);
        if !side.is_finite()||side<=0.0{return Err(AdapterError::PreviewLimit);}
        let cfg=self.native.render_config(id).ok_or(AdapterError::Unsupported)?;
        let mut renderer=pdfcraft_render::PageRenderer::new(state.bytes.clone(),cfg);
        let r=renderer.render(pdfcraft_render::RenderRequest{page:0,kind:pdfcraft_render::RequestKind::Pixels,tile:None,scale:(256.0/side).min(1.0),tag:0,preview:true});
        if let Some(e)=r.error{return Err(AdapterError::Native(e));}
        let mut bytes=r.rgba.to_vec();
        // Native PDF renderer produces premultiplied RGBA. Convert to straight RGBA.
        for px in bytes.chunks_exact_mut(4){let a=u32::from(px[3]);if a!=0{for c in &mut px[..3]{*c=((u32::from(*c)*255+a/2)/a).min(255) as u8;}}}
        let p=Preview{width:r.width,height:r.height,encoding:PreviewEncoding::Rgba8,bytes};p.validate()?;Ok(p)
    }
    fn close(&mut self,d:DocumentToken,policy:ClosePolicy)->Result<()>{
        let id=self.native_id(d)?;self.slot.check_close(d,self.dirty(d)?,policy)?;
        self.native.close(id);self.id=None;self.slot.closed(d)
    }
}
