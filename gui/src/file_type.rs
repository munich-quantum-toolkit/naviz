use std::path::Path;

use crate::error::{Error, Result};

/// The available FileTypes that can be opened
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileType {
    Instructions,
    Machine,
    Style,
}

impl FileType {
    /// Ignore unrelated files in a drop, but explain how to open legacy programs.
    pub(crate) fn from_path(path: &Path) -> Result<Option<Self>> {
        let Some(extension) = path.extension().and_then(|ext| ext.to_str()) else {
            return Ok(None);
        };
        if extension.eq_ignore_ascii_case("na") {
            return Err(Error::LegacyInstructions);
        }
        if path.file_name().is_some_and(|name| {
            name.to_string_lossy()
                .ends_with(naviz_repository::MACHINE_SUFFIX)
        }) {
            return Ok(Some(Self::Machine));
        }
        Ok([Self::Instructions, Self::Style]
            .into_iter()
            .find(|ty| ty.extensions().contains(&extension)))
    }
}

/// Something which can be used to filter files by extension
pub trait FileFilter {
    /// The name of this filter
    fn name(&self) -> &str;
    /// Allowed extensions
    fn extensions(&self) -> &[&str];
}

impl FileFilter for FileType {
    fn name(&self) -> &'static str {
        match self {
            FileType::Instructions => "NAViz instructions",
            FileType::Machine => "Neutral-atom architecture (*.na-architecture.json)",
            FileType::Style => "NAViz style",
        }
    }
    fn extensions(&self) -> &'static [&'static str] {
        match self {
            FileType::Instructions => &["naviz"],
            FileType::Machine => &["json"],
            FileType::Style => &["nastyle"],
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn dropped_file_formats() {
        for name in ["legacy.na", "legacy.NA"] {
            let error = FileType::from_path(Path::new(name)).unwrap_err();
            assert!(matches!(error, Error::LegacyInstructions));
            assert!(error.body().contains("0.3.2"));
        }
        for (name, expected) in [
            ("rotation.naviz", Some(FileType::Instructions)),
            ("rotation.na-architecture.json", Some(FileType::Machine)),
            ("unrelated.json", None),
            ("tum.nastyle", Some(FileType::Style)),
            ("notes.txt", None),
        ] {
            assert_eq!(FileType::from_path(Path::new(name)).unwrap(), expected);
        }
    }
}
