mod adapter_contract;
use adapter_contract::*;
use vectorcraft_engine::Session;
use serde_json::{Value,json};
use std::{cell::RefCell,path::Path};

fn validate_edit(id:&str,p:&Value)->Result<()>{
    let number=|k:&str,min:f64,max:f64|p[k].as_f64().filter(|v|v.is_finite()&&*v>=min&&*v<=max).ok_or(AdapterError::InvalidInput);
    let valid=match id{
        "shape.rectangle"|"shape.ellipse"=>{
            let x=number("x",-1_000_000.0,1_000_000.0)?;let y=number("y",-1_000_000.0,1_000_000.0)?;
            let w=number("width",0.01,4096.0)?;let h=number("height",0.01,4096.0)?;
            p.as_object().is_some_and(|o|o.len()==4)&&x+w<=1_000_000.0&&y+h<=1_000_000.0
        }
        "select.set"=>p.as_object().is_some_and(|o|o.len()==1)&&p["ids"].as_array().is_some_and(|a|a.len()==1&&a[0].as_u64().is_some()),
        "select.none"|"edit.undo"|"edit.redo"=>p==&json!({}),
        "paint.setFill"|"paint.setStroke"=>p.as_object().is_some_and(|o|o.len()==1)&&p["color"].as_str().is_some_and(|s|s.len()==7&&s.starts_with('#')&&s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)),
        "object.move"=>{number("dx",-4096.0,4096.0)?;number("dy",-4096.0,4096.0)?;p.as_object().is_some_and(|o|o.len()==2)},
        "object.rotate"=>{number("angle",-360.0,360.0)?;p.as_object().is_some_and(|o|o.len()==1)},
        "object.scale"=>{number("sx",10.0,200.0)?;number("sy",10.0,200.0)?;p.as_object().is_some_and(|o|o.len()==2)},
        _=>false,
    };
    if valid{Ok(())}else{Err(AdapterError::InvalidInput)}
}

struct VectorAdapter { slot:Slot, native:RefCell<Session> }
impl VectorAdapter { fn new()->Result<Self>{Ok(Self{slot:Slot::new(EngineKind::Vector)?,native:RefCell::new(Session::new())})} }
impl EngineAdapter for VectorAdapter {
    fn kind(&self)->EngineKind{EngineKind::Vector}
    fn capabilities(&self)->&'static [Capability]{PROOF_CAPABILITIES}
    fn commands(&self)->&'static [&'static str]{&["shape.rectangle","shape.ellipse","select.set","select.none","paint.setFill","paint.setStroke","object.move","object.rotate","object.scale","edit.undo","edit.redo","mosaic.vector.inspect"]}
    fn create(&mut self,title:&str)->Result<DocumentToken>{
        self.slot.can_admit()?;check_title(title)?;
        let mut s=Session::new();
        s.execute("file.new",&json!({"name":title,"width":128,"height":96})).map_err(native_error)?;
        self.native=RefCell::new(s);self.slot.admit()
    }
    fn open(&mut self,path:&Path)->Result<DocumentToken>{
        self.slot.can_admit()?;let p=native_path(path,"vectorcraft")?;
        let mut s=Session::new();s.execute("document.open",&json!({"path":p})).map_err(native_error)?;
        self.native=RefCell::new(s);self.slot.admit()
    }
    fn save_new(&mut self,d:DocumentToken,path:&Path)->Result<()>{
        self.slot.require(d)?;let p=native_path(path,"vectorcraft")?;
        if path.symlink_metadata().is_ok(){return Err(AdapterError::InvalidInput);}
        self.native.get_mut().execute("document.save",&json!({"path":p})).map_err(native_error)?;
        if !path.is_file(){return Err(AdapterError::Native("no native file".into()));}Ok(())
    }
    fn dirty(&self,d:DocumentToken)->Result<bool>{
        self.slot.require(d)?;Ok(self.native.borrow().doc().map_err(native_error)?.is_dirty())
    }
    fn execute(&mut self,d:DocumentToken,id:&str,params:&str)->Result<String>{
        self.slot.require(d)?;check_command(id,params,self.commands())?;
        let p:Value=serde_json::from_str(params).map_err(native_error)?;
        if !p.is_object(){return Err(AdapterError::InvalidInput);}
        let s=self.native.get_mut();
        if id=="mosaic.vector.inspect"{
            if p!=json!({}){return Err(AdapterError::InvalidInput);}
            let v=s.execute("document.inspect",&json!({"kind":"Path","depth":0,"limit":128})).map_err(native_error)?;
            let b=v["artboards"].as_array().and_then(|a|a.first()).ok_or(AdapterError::InvalidInput)?;
            let number=|k:&str|b[k].as_f64().filter(|n|n.is_finite()&&n.abs()<=1_000_000.0).ok_or(AdapterError::InvalidInput);
            let (x,y,w,h)=(number("x")?,number("y")?,number("width")?,number("height")?);
            if w<=0.0||h<=0.0{return Err(AdapterError::InvalidInput);}
            let selected=v["selection"].as_array().ok_or(AdapterError::InvalidInput)?;
            let rows=v["nodes"].as_array().ok_or(AdapterError::InvalidInput)?;
            let total=v["total"].as_u64().ok_or(AdapterError::InvalidInput)?;
            let undo=v["history"].as_array().is_some_and(|a|!a.is_empty());
            let redo=v["redo"].as_array().is_some_and(|a|!a.is_empty());
            let mut out=format!("MVL1\t{x}\t{y}\t{w}\t{h}\t{}\t{}\t{total}\n",u8::from(undo),u8::from(redo));
            for row in rows.iter().take(128){
                let id=row["id"].as_u64().ok_or(AdapterError::InvalidInput)?;
                let visible=row["visible"].as_bool().ok_or(AdapterError::InvalidInput)?;
                let locked=row["locked"].as_bool().ok_or(AdapterError::InvalidInput)?;
                let name:String=row["name"].as_str().unwrap_or("Path").chars().take(100).map(|c|if c.is_control(){' '}else{c}).collect();
                out.push_str(&format!("{id}\t{}\t{}\t{}\t{name}\n",u8::from(selected.contains(&json!(id))),u8::from(visible),u8::from(locked)));
            }
            return Ok(out);
        }
        validate_edit(id,&p)?;
        s.execute(id,&p).map(|v|v.to_string()).map_err(native_error)
    }
    fn preview(&self,d:DocumentToken)->Result<Preview>{
        self.slot.require(d)?;
        let mut s=self.native.borrow_mut();
        // Serialize exactly the first artboard, not arbitrary art bounds. Bound before rendering.
        let (w,h)={let state=s.doc().map_err(native_error)?;let b=state.doc.artboards.first().ok_or(AdapterError::InvalidInput)?;(b.rect.width(),b.rect.height())};
        if !w.is_finite()||!h.is_finite()||w<=0.0||h<=0.0||w>4096.0||h>4096.0{return Err(AdapterError::PreviewLimit);}
        let scale=(1024.0_f64/w.max(h)).min(1.0);
        let r=s.execute("document.serialize",&json!({"format":"png","scale":scale,"artboard":0,"useArtboards":true})).map_err(native_error)?;
        let text=r["dataBase64"].as_str().ok_or(AdapterError::InvalidInput)?;
        if text.len()>MAX_PREVIEW_BYTES*4/3+4{return Err(AdapterError::PreviewLimit);}
        let bytes=vectorcraft_format::base64_decode(text).ok_or(AdapterError::InvalidInput)?;
        if bytes.len()<24||&bytes[12..16]!=b"IHDR"{return Err(AdapterError::InvalidInput);}
        let width=u32::from_be_bytes(bytes[16..20].try_into().map_err(|_|AdapterError::InvalidInput)?);
        let height=u32::from_be_bytes(bytes[20..24].try_into().map_err(|_|AdapterError::InvalidInput)?);
        let p=Preview{width,height,encoding:PreviewEncoding::Png,bytes};p.validate()?;Ok(p)
    }
    fn close(&mut self,d:DocumentToken,policy:ClosePolicy)->Result<()>{
        self.slot.check_close(d,self.dirty(d)?,policy)?;
        self.native.get_mut().execute("file.close",&json!({})).map_err(native_error)?;
        self.slot.closed(d)
    }
}
