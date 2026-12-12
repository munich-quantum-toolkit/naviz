use std::path::Path;

use crate::{error::Error, file_type::FileType};

#[test]
fn dropped_file_formats() {
    for name in ["legacy.na", "legacy.NA"] {
        let error = FileType::from_path(Path::new(name)).unwrap_err();
        assert!(matches!(error, Error::LegacyInstructions));
        assert!(error.body().contains("0.3.2"));
    }
    for (name, expected) in [
        ("rotation.naviz", Some(FileType::Instructions)),
        ("rotation.namachine", Some(FileType::Machine)),
        ("tum.nastyle", Some(FileType::Style)),
        ("notes.txt", None),
    ] {
        assert_eq!(FileType::from_path(Path::new(name)).unwrap(), expected);
    }
}
