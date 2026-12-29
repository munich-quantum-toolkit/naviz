use pyo3::{create_exception, exceptions::PyException, prelude::*};

create_exception!(
    mqt.naviz.pynaviz,
    ParseError,
    PyException,
    "Raised when a program, architecture, or style cannot be parsed."
);
create_exception!(
    mqt.naviz.pynaviz,
    VideoExportError,
    PyException,
    "Raised when the video export fails."
);

/// The MQT NAViz Python bindings.
#[pymodule]
pub mod pynaviz {
    use std::path::Path;

    use naviz_animator::animator::Animator;
    use naviz_parser::config::{architecture::ArchitectureConfig, visual::VisualConfig};
    use naviz_video::{VideoExport, VideoProgress};
    use pyo3::{exceptions::PyIOError, prelude::*};

    use super::{ParseError, VideoExportError};

    /// Provides access to architecture or style files by identifier.
    #[pyclass]
    pub struct Repository(naviz_repository::Repository);

    #[pymethods]
    impl Repository {
        /// Returns the repository of bundled and user-defined styles.
        #[staticmethod]
        pub fn styles() -> PyResult<Self> {
            Ok(Self(
                naviz_repository::Repository::empty()
                    .bundled_styles()
                    .map_err(|_| ParseError::new_err("Failed to read bundled styles"))?
                    .user_dir_styles()
                    .map_err(|_| {
                        ParseError::new_err("Failed to read styles from user-directory")
                    })?,
            ))
        }

        /// Returns the repository of bundled and user-defined architectures.
        #[staticmethod]
        pub fn architectures() -> PyResult<Self> {
            Ok(Self(
                naviz_repository::Repository::empty()
                    .bundled_architectures()
                    .map_err(|_| ParseError::new_err("Failed to read bundled architectures"))?
                    .user_dir_architectures()
                    .map_err(|_| {
                        ParseError::new_err("Failed to read architectures from the user directory")
                    })?,
            ))
        }

        /// Returns the configuration file contents as a string, or ``None`` if ``identifier`` is unknown.
        pub fn get(&self, identifier: &str) -> PyResult<Option<String>> {
            if let Some(content) = self.0.get_raw(identifier) {
                let content = content
                    .map_err(|_| PyIOError::new_err("Failed to get entry from repository"))?;
                return String::from_utf8(content.into_owned())
                    .map(Some)
                    .map_err(|_| PyIOError::new_err("Invalid UTF-8"));
            }
            Ok(None)
        }
    }

    /// Exports the program in ``input_data`` to ``output`` at the given resolution and frame rate.
    ///
    /// ``architecture`` is a JSON string and ``style`` is the text of a style file. You can retrieve both from ``Repository`` by identifier.
    #[pyfunction]
    pub fn export_video(
        input_data: &str,
        output: &str,
        resolution: (u32, u32),
        fps: u32,
        architecture: &str,
        style: &str,
    ) -> PyResult<()> {
        let input_data = naviz_parser::input::lexer::lex(input_data)
            .map_err(|_| ParseError::new_err("Failed to lex input"))?;
        let input_data = naviz_parser::input::parser::parse(&input_data)
            .map_err(|_| ParseError::new_err("Failed to parse input"))?;
        let input_data = naviz_parser::input::concrete::Instructions::new(input_data)
            .map_err(|_| ParseError::new_err("Failed to convert input to instructions"))?;

        let architecture = ArchitectureConfig::from_json(architecture.as_bytes())
            .map_err(|e| ParseError::new_err(format!("Invalid architecture: {e}")))?;

        // Visual config
        let style = naviz_parser::config::lexer::lex(style)
            .map_err(|_| ParseError::new_err("Failed to lex style"))?;
        let style = naviz_parser::config::parser::parse(&style)
            .map_err(|_| ParseError::new_err("Failed to parse style"))?;
        let style: naviz_parser::config::generic::Config = style.into();
        let style: VisualConfig = style
            .try_into()
            .map_err(|_| ParseError::new_err("Failed to convert style to config"))?;

        // Create animator
        let animator = Animator::new(architecture, style, input_data);

        // Setup video export and start exporting
        let mut video = futures::executor::block_on(VideoExport::new(animator, resolution, fps));
        let (tx, rx) = std::sync::mpsc::channel();
        video.export_video(Path::new(output), tx);

        // Wait until export is done
        for m in rx {
            if let VideoProgress::Done(status) = m {
                if status.success() {
                    // Successful export
                    return Ok(());
                }
                // Unsuccessful export
                if let Some(code) = status.code() {
                    return Err(VideoExportError::new_err(format!(
                        "ffmpeg returned error code {code}",
                    )));
                } else {
                    return Err(VideoExportError::new_err("ffmpeg exited abnormally"));
                }
            }
        }

        // No `VideoProgress::Done` was received,
        // but the `tx`-channel was dropped.
        // Video export must have crashed.
        Err(VideoExportError::new_err(
            "video export crashed during export",
        ))
    }
}
