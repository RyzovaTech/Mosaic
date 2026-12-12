use super::*;
use pdfcraft_ui_egui::PdfCraftApp;
use pdfcraft_engine::Edit;
pub struct Editor(PdfCraftApp);
impl NativeEditor for Editor{
    const WORKSPACE:Workspace=Workspace::Pdf;
    const NAME:&'static str="pdfcraft";
    fn new(c:&Context,_:&Path)->Self{
        // Install the pinned upstream UI contract before the first native pass.
        // The original app supplies FrameInput.commands in prepare_raw_input.
        use craft::host::target::{Backend,ShellInfo};
        use craft::ui::{InstallSpec,shell::embed};
        use craft::window::system::SystemWindows;
        use std::sync::Arc;
        let wake=c.clone();
        let system=craft::ui::runtime::env::SystemReader::start(move||wake.request_repaint());
        let spec=InstallSpec::new(ShellInfo::default().backend(Backend::from_env()),Arc::new(SystemWindows))
            .system(system).app_id("mosaic-pdf-proof");
        embed::install(c,spec,&pdfcraft_ui_egui::fonts::ui_fonts(pdfcraft_ui_egui::i18n::Lang::EN))
            .expect("original PDF UI runtime");
        let mut a=PdfCraftApp::new(c);a.update_check_at_start=false;a.session.set_javascript(false);
        let bytes=a.session.create_blank(128.0,96.0,1).unwrap();
        a.open_bytes(c,"Mosaic fixture.pdf",None,bytes.as_ref().clone()).unwrap();
        Self(a)
    }
    fn raw(&mut self,c:&Context,r:&mut RawInput){self.0.raw_input_hook(c,r);}
    fn logic(&mut self,c:&Context,f:&mut Frame){self.0.logic(c,f);}
    fn draw(&mut self,u:&mut Ui,f:&mut Frame){self.0.ui(u,f);}
    fn native_tabs(&self)->Option<NativeTabs>{
        let mut ids:Vec<u64>=self.0.views.iter().map(|v|v.id.0).collect();ids.sort_unstable();ids.dedup();
        Some(NativeTabs{active:self.0.active_ids().map(|(_,id)|id.0),ids})
    }
    fn dirty(&self)->bool{self.0.views.iter().any(|v|self.0.session.get(v.id).is_none_or(|d|d.dirty))}
    fn close_saved_document(&mut self,dir:&Path)->bool{
        if self.0.views.len()!=1{return false;}
        let Some((i,id))=self.0.active_ids()else{return false;};
        let Some(doc)=self.0.session.get(id)else{return false;};
        let Some(active)=doc.path.as_deref().map(PathBuf::from)else{return false;};
        let Some(name)=active.file_name().and_then(|n|n.to_str())else{return false;};
        let Ok(saved)=file_admission::preview_native_path(Workspace::Pdf,dir,name)else{return false;};
        if doc.dirty||active!=saved||!confirmed_fixture_file(&saved){return false;}
        self.0.close_tab(i);self.0.views.is_empty()
    }
    fn verify_fixture(&mut self,c:&Context,dir:&Path){
        let (i,id)=self.0.active_ids().unwrap();
        self.0.session.apply(id,Edit::RotatePages{pages:vec![0],degrees:90}).unwrap();
        assert!(self.0.session.get(id).unwrap().dirty);
        let bytes=self.0.session.save_bytes(id).unwrap();self.0.session.check_save(id,&bytes).unwrap();
        let path=dir.join("pdf.pdf");assert!(!path.exists());use std::io::Write;
        let mut out=std::fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap();
        out.write_all(bytes.as_slice()).unwrap();out.sync_all().unwrap();drop(out);
        self.0.session.mark_saved(id,bytes,Some(path.to_str().unwrap().into())).unwrap();
        self.0.close_tab(i);
        self.0.open_bytes(c,"pdf.pdf",Some(path.to_str().unwrap().into()),std::fs::read(&path).unwrap()).unwrap();
        let (i,id)=self.0.active_ids().unwrap();assert_eq!(self.0.session.get(id).unwrap().info.pages[0].rotation,90);
        self.0.close_tab(i);
    }
    fn recovery_evidence(&mut self)->Vec<u8>{
        let (_,id)=self.0.active_ids().unwrap();
        let doc=self.0.session.get(id).unwrap();
        assert!(!doc.info.pages.is_empty());
        doc.info.pages.iter().map(|page|format!("{}\n",page.rotation)).collect::<Vec<_>>().concat().into_bytes()
    }
    fn gesture(&mut self)->&'static str{
        match self.0.active_ids().and_then(|(_,id)|self.0.session.get(id)){
            Some(doc) if doc.info.pages.first().is_some_and(|p|p.rotation==90)=>"redo",_=>"other",
        }
    }
    fn draft_copy(&mut self,_:&Context,path:&Path)->Result<(),FileFault>{
        if self.0.views.len()!=1||!NativeEditor::dirty(self){return Err(FileFault::Unsupported);}
        let (_,id)=self.0.active_ids().ok_or(FileFault::Native)?;
        let prior=self.0.session.get(id).ok_or(FileFault::Native)?.path.clone();
        let evidence=self.recovery_evidence();
        let bytes=self.0.session.save_bytes(id).map_err(|_|FileFault::Native)?;
        self.0.session.check_save(id,&bytes).map_err(|_|FileFault::Native)?;
        publish_fixture_bytes(Workspace::Pdf,path,bytes.as_slice()).map_err(|e|if e.kind()==std::io::ErrorKind::AlreadyExists{FileFault::AlreadyExists}else{FileFault::Native})?;
        // Deliberately never call mark_saved for a draft.
        let current=self.0.session.get(id).ok_or(FileFault::Native)?;
        if self.0.active_ids().map(|(_,v)|v)!=Some(id)||current.path!=prior||!current.dirty||self.recovery_evidence()!=evidence{
            return Err(FileFault::NotClean);
        }
        Ok(())
    }
    fn preview_file(&mut self,c:&Context,op:FileOperation,path:&Path)->Result<(),FileFault>{
        if self.0.views.len()!=1{return Err(FileFault::Unsupported);}
        let (i,id)=self.0.active_ids().ok_or(FileFault::Native)?;
        let name=path.to_str().ok_or(FileFault::InvalidPath)?.to_owned();
        match op{
            FileOperation::SaveNew=>{
                match path.symlink_metadata(){Ok(_)=>return Err(FileFault::AlreadyExists),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(_)=>return Err(FileFault::InvalidPath)}
                let bytes=self.0.session.save_bytes(id).map_err(|_|FileFault::Native)?;
                self.0.session.check_save(id,&bytes).map_err(|_|FileFault::Native)?;
                publish_fixture_bytes(Workspace::Pdf,path,bytes.as_slice()).map_err(|e|if e.kind()==std::io::ErrorKind::AlreadyExists{FileFault::AlreadyExists}else{FileFault::Native})?;
                self.0.session.mark_saved(id,bytes,Some(name.clone())).map_err(|_|FileFault::Native)?;
                if self.0.session.get(id).is_none_or(|d|d.dirty||d.path.as_deref()!=Some(name.as_str())){return Err(FileFault::NotClean);}
                Ok(())
            },
            FileOperation::ReopenSaved=>{
                if self.0.session.get(id).is_none_or(|d|d.dirty){return Err(FileFault::Dirty);}
                use std::io::Read;
                let mut bytes=Vec::new();
                std::fs::File::open(path).map_err(|_|FileFault::Native)?.take(128*1024*1024+1).read_to_end(&mut bytes).map_err(|_|FileFault::Native)?;
                if bytes.len()>128*1024*1024{return Err(FileFault::Native);}
                self.0.open_bytes(c,path.file_name().and_then(|n|n.to_str()).ok_or(FileFault::InvalidPath)?,Some(name.clone()),bytes).map_err(|_|FileFault::Native)?;
                let (_,new)=self.0.active_ids().ok_or(FileFault::Native)?;
                if self.0.views.len()!=2||id==new||self.0.session.get(new).is_none_or(|d|d.dirty||d.path.as_deref()!=Some(name.as_str())){return Err(FileFault::NotClean);}
                self.0.close_tab(i);
                if self.0.views.len()!=1{return Err(FileFault::Native);}
                Ok(())
            },
        }
    }
    fn m1_edit(&mut self){
        let (_,id)=self.0.active_ids().unwrap();self.0.session.apply(id,Edit::RotatePages{pages:vec![0],degrees:90}).unwrap();
        assert!(self.0.session.get(id).unwrap().dirty);
    }
    fn m1_save(&mut self,_:&Context,path:&Path){
        let (_,id)=self.0.active_ids().unwrap();let bytes=self.0.session.save_bytes(id).unwrap();self.0.session.check_save(id,&bytes).unwrap();
        let occupied=path.with_file_name("occupied.pdf");std::fs::write(&occupied,b"existing bytes").unwrap();
        let previous=self.0.session.get(id).unwrap().path.clone();
        assert!(publish_fixture_bytes(Workspace::Pdf,&occupied,bytes.as_slice()).is_err());
        assert_eq!(std::fs::read(&occupied).unwrap(),b"existing bytes");
        assert!(self.0.session.get(id).unwrap().dirty);assert_eq!(self.0.session.get(id).unwrap().path,previous);
        publish_fixture_bytes(Workspace::Pdf,path,bytes.as_slice()).unwrap();
        self.0.session.mark_saved(id,bytes,Some(path.to_str().unwrap().into())).unwrap();
        assert!(!self.0.session.get(id).unwrap().dirty);
        assert_eq!(self.0.session.get(id).unwrap().path.as_deref(),path.to_str());
        println!("MOSAIC_M2_PDF_SAVE_ACK_PASS");
    }
    fn m1_open(&mut self,c:&Context,path:&Path){
        let (i,old)=self.0.active_ids().unwrap();let previous=self.0.session.get(old).unwrap().path.clone();
        let invalid=path.with_file_name("invalid.pdf");std::fs::write(&invalid,b"%PDF-1.7\ninvalid native PDF payload").unwrap();
        assert!(self.0.open_bytes(c,"invalid.pdf",Some(invalid.to_str().unwrap().into()),std::fs::read(&invalid).unwrap()).is_err());
        assert_eq!(self.0.views.len(),1);assert_eq!(self.0.active_ids().unwrap().1,old);
        assert_eq!(self.0.session.get(old).unwrap().path,previous);
        assert_eq!(self.0.session.get(old).unwrap().info.pages[0].rotation,90);
        assert!(!self.0.session.get(old).unwrap().dirty);
        let bytes=std::fs::read(path).unwrap();
        self.0.open_bytes(c,"selected.pdf",Some(path.to_str().unwrap().into()),bytes).unwrap();
        assert_eq!(self.0.views.len(),2);let (_,id)=self.0.active_ids().unwrap();assert_ne!(id,old);
        assert_eq!(self.0.session.get(id).unwrap().info.pages[0].rotation,90);
        self.0.close_tab(i);assert_eq!(self.0.views.len(),1);
        println!("MOSAIC_M2_NATIVE_OPEN_PRESERVED_PASS pdfcraft");
    }
    fn m1_close(&mut self){let (i,_)=self.0.active_ids().unwrap();self.0.close_tab(i);assert!(self.0.views.is_empty());}
    fn shutdown(&mut self){self.0.on_exit(None);}
}
