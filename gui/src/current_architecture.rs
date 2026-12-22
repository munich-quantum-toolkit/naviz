/// The currently selected architecture
#[derive(Default)]
pub enum CurrentArchitecture {
    /// No architecture selected
    #[default]
    None,
    /// Manually opened architecture
    Manual,
    /// Architecture with the specified `id` is opened
    Id(String),
}

impl CurrentArchitecture {
    /// Keep a manually opened architecture or one listed by the program.
    pub fn compatible_with(&self, compatible_architectures: &[String]) -> bool {
        match self {
            Self::None => false,
            Self::Manual => true,
            Self::Id(id) => compatible_architectures.contains(id),
        }
    }

    /// Return the repository ID, if any.
    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Id(id) => Some(id),
            _ => None,
        }
    }
}
