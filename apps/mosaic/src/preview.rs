//! Decode only bounded native previews. PNG dimensions must match the wire metadata.
use mosaic_core::adapter::{Preview,PreviewEncoding,MAX_PREVIEW_PIXELS};
pub fn rgba(p:Preview)->Result<([usize;2],Vec<u8>),String>{
    p.validate().map_err(|e|format!("Invalid preview: {e:?}"))?;
    let size=[p.width as usize,p.height as usize];
    match p.encoding{
        PreviewEncoding::Rgba8=>Ok((size,p.bytes)),
        PreviewEncoding::Png=>{
            // Read the dimensions before decoding; reject mismatches and oversized images.
            let mut reader=image::ImageReader::with_format(std::io::Cursor::new(&p.bytes),image::ImageFormat::Png);
            let mut limits=image::Limits::default();
            limits.max_image_width=Some(p.width);limits.max_image_height=Some(p.height);
            limits.max_alloc=Some(MAX_PREVIEW_PIXELS*16);
            reader.limits(limits);
            let img=reader.decode().map_err(|e|format!("PNG decode failed: {e}"))?;
            if img.width()!=p.width||img.height()!=p.height{return Err("Preview dimensions do not match metadata.".into());}
            Ok((size,img.into_rgba8().into_raw()))
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn raw_preview_checks_byte_count(){
        let p=Preview{width:1,height:1,encoding:PreviewEncoding::Rgba8,bytes:vec![0,1,2,255]};
        assert_eq!(rgba(p).unwrap(),([1,1],vec![0,1,2,255]));
        assert!(rgba(Preview{width:1,height:1,encoding:PreviewEncoding::Rgba8,bytes:vec![0]}).is_err());
    }
    #[test]
    fn png_roundtrip_and_dimension_mismatch(){
        let mut bytes=Vec::new();let img=image::RgbaImage::from_raw(2,1,vec![255,0,0,255,0,255,0,255]).unwrap();
        image::DynamicImage::ImageRgba8(img.clone()).write_to(&mut std::io::Cursor::new(&mut bytes),image::ImageFormat::Png).unwrap();
        assert_eq!(rgba(Preview{width:2,height:1,encoding:PreviewEncoding::Png,bytes:bytes.clone()}).unwrap().1,img.into_raw());
        assert!(rgba(Preview{width:1,height:1,encoding:PreviewEncoding::Png,bytes}).is_err());
    }
}
