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

