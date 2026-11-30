use super::*;
use pdfcraft_ui_egui::PdfCraftApp;
use pdfcraft_engine::Edit;
pub struct Editor(PdfCraftApp);
impl NativeEditor for Editor{
    const WORKSPACE:Workspace=Workspace::Pdf;
    const NAME:&'static str="pdfcraft";
    fn new(c:&Context,_:&Path)->Self{
        let mut a=PdfCraftApp::new(c);a.update_check_at_start=false;a.session.set_javascript(false);
        let bytes=a.session.create_blank(128.0,96.0,1).unwrap();
        a.open_bytes(c,"Mosaic fixture.pdf",None,bytes.as_ref().clone()).unwrap();
        Self(a)
    }
    fn raw(&mut self,c:&Context,r:&mut RawInput){self.0.raw_input_hook(c,r);}
    fn logic(&mut self,c:&Context,f:&mut Frame){self.0.logic(c,f);}
    fn draw(&mut self,u:&mut Ui,f:&mut Frame){self.0.ui(u,f);}
    fn dirty(&self)->bool{self.0.views.iter().any(|v|self.0.session.get(v.id).is_some_and(|d|d.dirty))}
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
    fn shutdown(&mut self){self.0.on_exit(None);}
}
