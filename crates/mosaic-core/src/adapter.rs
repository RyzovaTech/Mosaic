//! Mosaic-owned, transport-independent native-engine adapter boundary (experimental).
//! Tokens are adapter-instance-local, not durable project IDs or IPC credentials.
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

pub const CONTRACT_VERSION: u16 = 1;
pub const MAX_PREVIEW_PIXELS: u64 = 1_048_576;
pub const MAX_PREVIEW_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_COMMAND_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineKind { Photo, Vector, Film, Effects, Light, Design, Pdf }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capability { Create, OpenNative, SaveNewNative, Close, DirtyState, Command, Preview }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClosePolicy { RefuseDirty, Discard }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocumentToken { engine: EngineKind, instance: u64, generation: u64 }
#[derive(Debug, PartialEq, Eq)]
pub enum AdapterError {
    Busy, MissingDocument, StaleDocument, DirtyDocument, IdExhausted,
    Unsupported, InvalidInput, PreviewLimit, Native(String),
}
pub type Result<T> = std::result::Result<T, AdapterError>;
pub fn native_error(e: impl std::fmt::Display) -> AdapterError { AdapterError::Native(e.to_string()) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewEncoding { Png, Rgba8 }
#[derive(Debug)]
pub struct Preview { pub width: u32, pub height: u32, pub encoding: PreviewEncoding, pub bytes: Vec<u8> }
impl Preview {
    pub fn validate(&self) -> Result<()> {
        let pixels = checked_pixels(self.width, self.height)?;
        if self.bytes.len() > MAX_PREVIEW_BYTES { return Err(AdapterError::PreviewLimit); }
        match self.encoding {
            PreviewEncoding::Png if !self.bytes.starts_with(b"\x89PNG\r\n\x1a\n") => Err(AdapterError::InvalidInput),
            PreviewEncoding::Rgba8 if self.bytes.len() as u64 != pixels * 4 => Err(AdapterError::InvalidInput),
            _ => Ok(()),
        }
    }
}
pub fn checked_pixels(w: u32, h: u32) -> Result<u64> {
    let pixels = u64::from(w) * u64::from(h);
    if pixels == 0 || pixels > MAX_PREVIEW_PIXELS { Err(AdapterError::PreviewLimit) } else { Ok(pixels) }
}
pub fn check_title(title: &str) -> Result<()> {
    if title.trim().is_empty() || title.chars().count() > 120 || title.chars().any(char::is_control) {
        Err(AdapterError::InvalidInput)
    } else { Ok(()) }
}
pub fn check_command(id: &str, params: &str, allowed: &[&str]) -> Result<()> {
    if !allowed.contains(&id) { return Err(AdapterError::Unsupported); }
    if params.len() > MAX_COMMAND_BYTES { return Err(AdapterError::InvalidInput); }
    Ok(())
}
pub fn native_path<'a>(path: &'a Path, ext: &str) -> Result<&'a str> {
    if !path.is_absolute() || path.extension().and_then(|v| v.to_str()) != Some(ext) {
        return Err(AdapterError::InvalidInput);
    }
    path.to_str().ok_or(AdapterError::InvalidInput)
}

/// One native document per adapter instance for this proof. No UI types, engine
/// types, arbitrary native command forwarding, transport, or implicit overwrite.
/// Call only with trusted host paths; this is not a filesystem authorization boundary.
pub trait EngineAdapter {
    fn kind(&self) -> EngineKind;
    fn capabilities(&self) -> &'static [Capability];
    fn commands(&self) -> &'static [&'static str];
    fn create(&mut self, title: &str) -> Result<DocumentToken>;
    fn open(&mut self, path: &Path) -> Result<DocumentToken>;
    fn save_new(&mut self, doc: DocumentToken, path: &Path) -> Result<()>;
    fn dirty(&self, doc: DocumentToken) -> Result<bool>;
    fn execute(&mut self, doc: DocumentToken, command: &str, params_json: &str) -> Result<String>;
    fn preview(&self, doc: DocumentToken) -> Result<Preview>;
    fn close(&mut self, doc: DocumentToken, policy: ClosePolicy) -> Result<()>;
}
static NEXT_INSTANCE: AtomicU64 = AtomicU64::new(1);
pub struct Slot { engine: EngineKind, instance: u64, generation: u64, active: Option<DocumentToken> }
impl Slot {
    pub fn new(engine: EngineKind) -> Result<Self> {
        let instance = NEXT_INSTANCE.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1)).map_err(|_| AdapterError::IdExhausted)?;
        Ok(Self { engine, instance, generation: 0, active: None })
    }
    pub fn can_admit(&self) -> Result<()> {
        if self.active.is_some() { return Err(AdapterError::Busy); }
        self.generation.checked_add(1).ok_or(AdapterError::IdExhausted).map(|_| ())
    }
    pub fn admit(&mut self) -> Result<DocumentToken> {
        self.can_admit()?;
        self.generation += 1;
        let token = DocumentToken { engine: self.engine, instance: self.instance, generation: self.generation };
        self.active = Some(token);
        Ok(token)
    }
    pub fn require(&self, token: DocumentToken) -> Result<()> {
        match self.active {
            None => Err(AdapterError::MissingDocument),
            Some(active) if active == token => Ok(()),
            Some(_) => Err(AdapterError::StaleDocument),
        }
    }
    pub fn check_close(&self, token: DocumentToken, dirty: bool, policy: ClosePolicy) -> Result<()> {
        self.require(token)?;
        if dirty && policy == ClosePolicy::RefuseDirty { Err(AdapterError::DirtyDocument) } else { Ok(()) }
    }
    pub fn closed(&mut self, token: DocumentToken) -> Result<()> {
        self.require(token)?;
        self.active = None;
        Ok(())
    }
}
pub const PROOF_CAPABILITIES: &[Capability] = &[Capability::Create, Capability::OpenNative, Capability::SaveNewNative, Capability::Close, Capability::DirtyState, Capability::Command, Capability::Preview];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_and_foreign_handles_cannot_target_current_document() {
        let mut a = Slot::new(EngineKind::Photo).unwrap();
        let mut b = Slot::new(EngineKind::Photo).unwrap();
        let first = a.admit().unwrap();
        let foreign = b.admit().unwrap();
        assert_eq!(a.admit(), Err(AdapterError::Busy));
        assert_eq!(a.require(foreign), Err(AdapterError::StaleDocument));
        assert_eq!(a.check_close(first, true, ClosePolicy::RefuseDirty), Err(AdapterError::DirtyDocument));
        a.require(first).unwrap();
        a.closed(first).unwrap();
        let next = a.admit().unwrap();
        assert_ne!(first, next);
        assert_eq!(a.require(first), Err(AdapterError::StaleDocument));
    }
    #[test]
    fn rejects_invalid_or_oversize_previews_and_commands() {
        assert_eq!(checked_pixels(u32::MAX, u32::MAX), Err(AdapterError::PreviewLimit));
        assert_eq!(checked_pixels(0, 1), Err(AdapterError::PreviewLimit));
        assert_eq!(Preview { width: 2, height: 2, encoding: PreviewEncoding::Rgba8, bytes: vec![0; 15] }.validate(), Err(AdapterError::InvalidInput));
        assert!(Preview { width: 2, height: 2, encoding: PreviewEncoding::Rgba8, bytes: vec![0; 16] }.validate().is_ok());
        assert_eq!(check_command("file.delete", "{}", &["edit.fill"]), Err(AdapterError::Unsupported));
        assert_eq!(check_command("edit.fill", &"x".repeat(MAX_COMMAND_BYTES + 1), &["edit.fill"]), Err(AdapterError::InvalidInput));
        assert_eq!(check_title("bad\nname"), Err(AdapterError::InvalidInput));
    }
}
