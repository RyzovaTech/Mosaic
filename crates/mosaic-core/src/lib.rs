//! UI-independent workspace state. No creative engine is loaded by this crate.

pub mod adapter;
pub mod bridge;
pub mod runtime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Workspace {
    Photo, Vector, Film, Effects, Light, Design, Pdf,
}

impl Workspace {
    pub const ALL: [Self; 7] = [Self::Photo, Self::Vector, Self::Film, Self::Effects, Self::Light, Self::Design, Self::Pdf];

    pub fn name(self) -> &'static str {
        match self {
            Self::Photo => "Photo", Self::Vector => "Vector", Self::Film => "Film",
            Self::Effects => "Effects", Self::Light => "Light", Self::Design => "Design", Self::Pdf => "PDF",
        }
    }

    pub fn tools(self) -> &'static [&'static str] {
        match self {
            Self::Photo => &["Move", "Brush", "Selection", "Crop", "Type"],
            Self::Vector => &["Select", "Pen", "Shape", "Node", "Type"],
            Self::Film => &["Select", "Trim", "Razor", "Slip", "Track"],
            Self::Effects => &["Select", "Transform", "Mask", "Keyframe", "Camera"],
            Self::Light => &["Library", "Exposure", "White balance", "Crop", "Color"],
            Self::Design => &["Select", "Frame", "Type", "Shape", "Pages"],
            Self::Pdf => &["Read", "Select", "Comment", "Pages", "Forms"],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DocumentId(u64);

impl DocumentId {
    pub fn value(self) -> u64 { self.0 }
}

#[derive(Debug, Clone)]
pub struct Document {
    pub id: DocumentId,
    pub owner: Workspace,
    pub title: String,
}

#[derive(Debug, Clone)]
struct Group {
    workspace: Workspace,
    documents: Vec<Document>,
    active: Option<DocumentId>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum StateError { MissingDocument, InvalidTitle, IdExhausted }

/// Owns tab metadata only. Native document contents belong to future engine adapters.
#[derive(Debug)]
pub struct Project {
    active: Workspace,
    groups: Vec<Group>,
    next_id: u64,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            active: Workspace::Photo,
            groups: Workspace::ALL.iter().map(|&workspace| Group { workspace, documents: Vec::new(), active: None }).collect(),
            next_id: 1,
        }
    }
}

impl Project {
    pub fn active_workspace(&self) -> Workspace { self.active }
    pub fn switch(&mut self, workspace: Workspace) { self.active = workspace; }
    fn group(&self, workspace: Workspace) -> &Group {
        self.groups.iter().find(|g| g.workspace == workspace).expect("all seven groups exist")
    }
    fn group_mut(&mut self, workspace: Workspace) -> &mut Group {
        self.groups.iter_mut().find(|g| g.workspace == workspace).expect("all seven groups exist")
    }
    pub fn documents(&self, workspace: Workspace) -> &[Document] { &self.group(workspace).documents }
    pub fn all_documents(&self) -> impl Iterator<Item = &Document> { self.groups.iter().flat_map(|g| g.documents.iter()) }
    pub fn active_document(&self, workspace: Workspace) -> Option<DocumentId> { self.group(workspace).active }
    pub fn document(&self, id: DocumentId) -> Option<&Document> { self.all_documents().find(|d| d.id == id) }

    pub fn create(&mut self, workspace: Workspace) -> Result<DocumentId, StateError> {
        let id = DocumentId(self.next_id);
        self.next_id = self.next_id.checked_add(1).ok_or(StateError::IdExhausted)?;
        let group = self.group_mut(workspace);
        group.documents.push(Document { id, owner: workspace, title: format!("Untitled {} {}", workspace.name(), id.value()) });
        group.active = Some(id);
        self.active = workspace;
        Ok(id)
    }

    /// Opens the owning workspace and selects the document without copying it.
    pub fn focus(&mut self, id: DocumentId) -> Result<(), StateError> {
        let owner = self.document(id).ok_or(StateError::MissingDocument)?.owner;
        self.group_mut(owner).active = Some(id);
        self.active = owner;
        Ok(())
    }

    pub fn rename(&mut self, id: DocumentId, title: &str) -> Result<(), StateError> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 120 || title.chars().any(char::is_control) {
            return Err(StateError::InvalidTitle);
        }
        let owner = self.document(id).ok_or(StateError::MissingDocument)?.owner;
        let doc = self.group_mut(owner).documents.iter_mut().find(|d| d.id == id).ok_or(StateError::MissingDocument)?;
        doc.title = title.to_owned();
        Ok(())
    }

    pub fn close(&mut self, id: DocumentId) -> Result<(), StateError> {
        let owner = self.document(id).ok_or(StateError::MissingDocument)?.owner;
        let group = self.group_mut(owner);
        let index = group.documents.iter().position(|d| d.id == id).ok_or(StateError::MissingDocument)?;
        group.documents.remove(index);
        if group.active == Some(id) {
            group.active = group.documents.get(index).or_else(|| index.checked_sub(1).and_then(|i| group.documents.get(i))).map(|d| d.id);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_with_seven_empty_workspaces() {
        let p = Project::default();
        assert_eq!(p.active_workspace(), Workspace::Photo);
        for w in Workspace::ALL { assert!(p.documents(w).is_empty()); assert_eq!(p.active_document(w), None); }
    }
    #[test]
    fn retains_independent_tab_selection() {
        let mut p = Project::default();
        let a = p.create(Workspace::Photo).unwrap();
        let b = p.create(Workspace::Photo).unwrap();
        let f = p.create(Workspace::Film).unwrap();
        p.switch(Workspace::Photo);
        assert_eq!(p.active_document(Workspace::Photo), Some(b));
        p.focus(a).unwrap();
        p.switch(Workspace::Film);
        assert_eq!(p.active_document(Workspace::Film), Some(f));
        assert_eq!(p.active_document(Workspace::Photo), Some(a));
    }
    #[test]
    fn closing_active_tab_selects_neighbor() {
        let mut p = Project::default();
        let a = p.create(Workspace::Vector).unwrap();
        let b = p.create(Workspace::Vector).unwrap();
        let c = p.create(Workspace::Vector).unwrap();
        p.focus(b).unwrap(); p.close(b).unwrap();
        assert_eq!(p.active_document(Workspace::Vector), Some(c));
        p.close(c).unwrap(); assert_eq!(p.active_document(Workspace::Vector), Some(a));
        p.close(a).unwrap(); assert_eq!(p.active_document(Workspace::Vector), None);
    }
    #[test]
    fn closing_background_tab_does_not_change_focus() {
        let mut p = Project::default();
        let a = p.create(Workspace::Photo).unwrap();
        let b = p.create(Workspace::Photo).unwrap();
        let f = p.create(Workspace::Film).unwrap();
        p.close(a).unwrap();
        assert_eq!(p.active_workspace(), Workspace::Film);
        assert_eq!(p.active_document(Workspace::Photo), Some(b));
        assert_eq!(p.active_document(Workspace::Film), Some(f));
    }
    #[test]
    fn shared_registry_focuses_owner_and_never_reuses_ids() {
        let mut p = Project::default();
        let a = p.create(Workspace::Effects).unwrap();
        let b = p.create(Workspace::Pdf).unwrap();
        assert_eq!(p.all_documents().count(), 2);
        p.focus(a).unwrap(); assert_eq!(p.active_workspace(), Workspace::Effects);
        p.close(a).unwrap(); assert_eq!(p.focus(a), Err(StateError::MissingDocument));
        let c = p.create(Workspace::Effects).unwrap(); assert_ne!(a, c); assert_ne!(b, c);
    }
    #[test]
    fn rename_validates_without_mutating_on_error() {
        let mut p = Project::default();
        let id = p.create(Workspace::Design).unwrap();
        p.rename(id, "  Poster  ").unwrap();
        for bad in ["", "  ", "a\nb"] { assert_eq!(p.rename(id, bad), Err(StateError::InvalidTitle)); }
        assert_eq!(p.rename(id, &"x".repeat(121)), Err(StateError::InvalidTitle));
        assert_eq!(p.document(id).unwrap().title, "Poster");
    }
}
