//! [Repository] for loading configs.
//! Also contains bundled configs.

#[cfg(test)]
use std::cell::RefCell;
use std::{
    borrow::Cow,
    collections::HashMap,
    fs,
    hash::Hash,
    path::{Path, PathBuf},
};

#[cfg(not(test))]
use directories::ProjectDirs;
use error::{Error, Result};
use include_dir::{include_dir, Dir};
use naviz_parser::config::{
    architecture::ArchitectureConfig, generic, lexer, parser, visual::VisualConfig,
};
#[cfg(test)]
use tempfile::TempDir;

pub mod error;

static BUNDLED_ARCHITECTURES: Dir = include_dir!("$CARGO_MANIFEST_DIR/configs/architectures");
static BUNDLED_STYLES: Dir = include_dir!("$CARGO_MANIFEST_DIR/configs/styles");

/// A configuration stored in the repository.
pub trait RepositoryConfig: Sized {
    /// Directory for the user's configurations of this type.
    const SUBDIR: &'static str;
    /// Filename extension without the dot.
    const EXTENSION: &'static str;

    /// Read the name for the configuration list without validating the whole file.
    fn name_from_bytes(bytes: &[u8]) -> Result<String>;
    /// Decode the configuration from its file contents.
    fn from_bytes(bytes: &[u8]) -> Result<Self>;
}

impl RepositoryConfig for ArchitectureConfig {
    const SUBDIR: &'static str = "architectures";
    const EXTENSION: &'static str = "json";

    fn name_from_bytes(bytes: &[u8]) -> Result<String> {
        Self::name_from_json(bytes).map_err(Error::ConfigReadError)
    }

    fn from_bytes(bytes: &[u8]) -> Result<Self> {
        Self::from_json(bytes).map_err(Error::ConfigReadError)
    }
}

fn parse_style(bytes: &[u8]) -> Result<generic::Config> {
    let source = std::str::from_utf8(bytes).map_err(Error::UTF8Error)?;
    let tokens = lexer::lex(source).map_err(Error::lex_error)?;
    let config = parser::parse(&tokens).map_err(Error::parse_error)?;
    Ok(config.into())
}

impl RepositoryConfig for VisualConfig {
    const SUBDIR: &'static str = "styles";
    const EXTENSION: &'static str = "nastyle";

    fn name_from_bytes(bytes: &[u8]) -> Result<String> {
        generic::get_item(&mut parse_style(bytes)?, "name").map_err(Error::ConfigReadError)
    }

    fn from_bytes(bytes: &[u8]) -> Result<Self> {
        parse_style(bytes)?
            .try_into()
            .map_err(Error::ConfigReadError)
    }
}

fn config_id(path: &Path) -> Result<String> {
    path.file_stem()
        .and_then(|s| s.to_str())
        .map(str::to_owned)
        .ok_or(Error::IdError)
}

/// A repository of config files.
pub struct Repository(HashMap<String, RepositoryEntry>);

/// The project directories for this application
#[cfg(not(test))]
fn project_dirs() -> Result<ProjectDirs> {
    ProjectDirs::from("tv", "floeze", "naviz").ok_or(Error::IoError(std::io::Error::new(
        std::io::ErrorKind::NotFound,
        "Failed to get user directory",
    )))
}

/// Creates a new temporary directory.
/// Can be used for testing.
#[cfg(test)]
fn create_temp_dir() -> TempDir {
    TempDir::new().expect("Failed to create temporary directory")
}

#[cfg(test)]
thread_local! {
    /// Temporary directory for testing.
    /// Use [reset_temp_dir] to reset the contents of the directory.
    static TEMP_DIR: RefCell<TempDir> = RefCell::new(create_temp_dir());
}

/// Creates a new [TEMP_DIR].
/// Will delete the old [TEMP_DIR] and all contents.
#[cfg(test)]
fn reset_temp_dir() {
    TEMP_DIR.replace(create_temp_dir());
}

impl Repository {
    /// Creates a new empty repository
    pub fn empty() -> Self {
        Self(Default::default())
    }

    /// Loads the passed bundled config into the passed [Repository]
    fn load_bundled<C: RepositoryConfig>(mut self, bundled: &Dir<'static>) -> Result<Self> {
        self.0 = insert_results(
            self.0,
            bundled.files().map(|f| {
                RepositoryEntry::new_with_id::<C>(f.path(), RepositorySource::Bundled(f.contents()))
            }),
        )?;
        Ok(self)
    }

    /// Loads the bundled architectures into the passed [Repository]
    pub fn bundled_architectures(self) -> Result<Self> {
        self.load_bundled::<ArchitectureConfig>(&BUNDLED_ARCHITECTURES)
    }

    /// Loads the bundled styles into the passed [Repository]
    pub fn bundled_styles(self) -> Result<Self> {
        self.load_bundled::<VisualConfig>(&BUNDLED_STYLES)
    }

    /// Gets the path of the passed `subdir` of the user-directory
    #[cfg(not(test))]
    fn user_dir(subdir: &str) -> Result<PathBuf> {
        let directory = project_dirs()?.data_dir().join(subdir);

        if !directory.exists() {
            fs::create_dir_all(&directory).map_err(Error::IoError)?;
        }

        Ok(directory)
    }

    /// Gets the path of the passed `subdir` of the user-directory.
    /// Uses [TEMP_DIR] for testing.
    #[cfg(test)]
    fn user_dir(subdir: &str) -> Result<PathBuf> {
        let directory = TEMP_DIR.with_borrow(|t| t.path().join(subdir));

        if !directory.exists() {
            fs::create_dir_all(&directory).map_err(Error::IoError)?;
        }

        Ok(directory)
    }

    /// Load the user configurations of type `C`.
    fn load_user_dir<C: RepositoryConfig>(mut self) -> Result<Self> {
        self.0 = insert_results(
            self.0,
            Self::user_dir(C::SUBDIR)?
                .read_dir()
                .map_err(Error::IoError)?
                .filter_map(|entry| entry.ok().map(|e| e.path()))
                .filter(|p| p.is_file() && p.extension().is_some_and(|ext| ext == C::EXTENSION))
                .map(|p| {
                    RepositoryEntry::new_with_id::<C>(&p, RepositorySource::UserDir(p.clone()))
                }),
        )?;
        Ok(self)
    }

    /// Loads the architectures from the user-directory into the passed [Repository]
    pub fn user_dir_architectures(self) -> Result<Self> {
        self.load_user_dir::<ArchitectureConfig>()
    }

    /// Loads the styles from the user-directory into the passed [Repository]
    pub fn user_dir_styles(self) -> Result<Self> {
        self.load_user_dir::<VisualConfig>()
    }

    /// Imports a file into the user directory for `C`.
    /// Will validate that the config can be parsed into a valid `C`.
    fn import_to_user_dir<C>(&mut self, file: &Path) -> Result<()>
    where
        C: RepositoryConfig,
    {
        if !file.is_file() {
            return Err(Error::IoError(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "File to import is not a file.",
            )));
        }

        let id = config_id(file)?;
        if file.extension().is_none_or(|ext| ext != C::EXTENSION) {
            return Err(Error::IdError);
        }
        let bytes = fs::read(file).map_err(Error::IoError)?;
        C::from_bytes(&bytes)?;

        // Import: Copy to target path
        let target_path = Self::user_dir(C::SUBDIR)?.join(file.file_name().unwrap());
        fs::copy(file, &target_path).map_err(Error::IoError)?;

        self.0.insert(
            id,
            // New repository entry with correct target path
            RepositoryEntry::new::<C>(RepositorySource::UserDir(target_path))?,
        );

        Ok(())
    }

    /// Import an architecture into the user-directory.
    /// Will validate that the config can be parsed into a valid [ArchitectureConfig].
    pub fn import_architecture_to_user_dir(&mut self, file: &Path) -> Result<()> {
        self.import_to_user_dir::<ArchitectureConfig>(file)
    }

    /// Import a style into the user-directory.
    /// Will validate that the config can be parsed into a valid [VisualConfig].
    pub fn import_style_to_user_dir(&mut self, file: &Path) -> Result<()> {
        self.import_to_user_dir::<VisualConfig>(file)
    }

    /// Delete an imported config from the user dir.
    pub fn remove_from_user_dir(&mut self, id: &str) -> Result<()> {
        let (id, entry) = self.0.remove_entry(id).ok_or(Error::IdError)?;

        let RepositorySource::UserDir(path) = entry.source else {
            // Not imported from user-dir
            // => add back entry and return error
            self.0.insert(id, entry);
            return Err(Error::NotRemovableError);
        };

        fs::remove_file(path).map_err(Error::IoError)?;

        Ok(())
    }

    /// The list of entries of this repository: `(id, name, removable)`-pairs
    pub fn list(&self) -> impl Iterator<Item = (&str, &str, bool)> {
        self.0
            .iter()
            .map(|(id, entry)| (id.as_str(), entry.name(), entry.source.is_removable()))
    }

    /// Checks whether the repository has an entry with `id`
    pub fn has(&self, id: &str) -> bool {
        self.0.contains_key(id)
    }

    /// Tries to get the raw contents of the entry with the passed `id`.
    ///
    /// Returns:
    /// - `None`: No entry with the passed `id` exists
    /// - `Some(Err)`: An entry exists, but failed to load the data
    /// - `Some(Ok)`: The data of the found entry
    pub fn get_raw<'a>(&'a self, id: &str) -> Option<Result<Cow<'a, [u8]>>> {
        self.0.get(id).map(|e| e.contents())
    }

    /// Tries to get the contents of the entry with the passed `id` as an architecture or style.
    ///
    /// Returns:
    /// - `None`: No entry with the passed `id` exists
    /// - `Some(Err)`: An entry exists, but failed to load the data or failed to convert to `C`
    /// - `Some(Ok)`: The config of the found entry
    pub fn get<C>(&self, id: &str) -> Option<Result<C>>
    where
        C: RepositoryConfig,
    {
        self.0.get(id).map(|e| C::from_bytes(&e.contents()?))
    }

    /// Try to get any config from this repository
    pub fn try_get_any<C>(&self) -> Option<(&str, C)>
    where
        C: RepositoryConfig,
    {
        self.0.iter().find_map(|(id, entry)| {
            Some((id.as_str(), C::from_bytes(&entry.contents().ok()?).ok()?))
        })
    }
}

/// An entry in the repository.
/// Contains a cached `name`, an `id`, and the `source`.
/// Is hashed and checked for equality only by `id`.
struct RepositoryEntry {
    /// The name as read from the config-file
    name: String,
    /// The source of the entry
    source: RepositorySource,
}

impl RepositoryEntry {
    /// Creates a new [RepositoryEntry] from the passed `source`.
    /// Will also return the `id` for usage as a [HashMap]-entry.
    /// Will extract the name from the `source`.
    fn new_with_id<C: RepositoryConfig>(
        path: &Path,
        source: RepositorySource,
    ) -> Result<(String, Self)> {
        Ok((config_id(path)?, Self::new::<C>(source)?))
    }

    /// Creates a new [RepositoryEntry] from the passed `source`.
    /// Will extract the name from the `source`.
    fn new<C: RepositoryConfig>(source: RepositorySource) -> Result<Self> {
        let name = C::name_from_bytes(&source.contents()?)?;
        Ok(Self { name, source })
    }

    /// The name of this [RepositoryEntry]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The contents of this [RepositoryEntry]
    pub fn contents<'a>(&'a self) -> Result<Cow<'a, [u8]>> {
        self.source.contents()
    }
}

/// A data-source for the repository.
enum RepositorySource {
    /// Bundled in the executable
    Bundled(&'static [u8]),
    /// Stored in the user-directory
    UserDir(PathBuf),
}

impl RepositorySource {
    /// Read the contents of this [RepositorySource]
    pub fn contents<'a>(&'a self) -> Result<Cow<'a, [u8]>> {
        Ok(match self {
            Self::Bundled(c) => Cow::Borrowed(c),
            Self::UserDir(p) => fs::read(p).map(Cow::Owned).map_err(Error::IoError)?,
        })
    }

    /// Check whether a [RepositoryEntry] from this [RepositorySource] can be removed.
    pub fn is_removable(&self) -> bool {
        match self {
            Self::Bundled(_) => false,
            Self::UserDir(_) => true,
        }
    }
}

/// Insert an [Iterator] of [Result]s into the `target` [HashMap].
///
/// Returns [Ok] with the updated [HashMap] if all [Result]s were [Ok]
/// or the first [Err].
fn insert_results<K: Eq + Hash, V>(
    mut target: HashMap<K, V>,
    source: impl IntoIterator<Item = Result<(K, V)>>,
) -> Result<HashMap<K, V>> {
    for result in source.into_iter() {
        let (key, value) = result?;
        target.insert(key, value);
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_json_architecture() {
        reset_temp_dir();
        let dir = create_temp_dir();
        let file = dir.path().join("example.v2.json");
        let mut repo = Repository::empty();

        fs::write(&file, br#"{"name":"unrelated"}"#).unwrap();
        assert!(repo.import_architecture_to_user_dir(&file).is_err());
        assert!(!repo.has("example.v2"));

        fs::write(
            &file,
            include_bytes!("../configs/architectures/example.json"),
        )
        .unwrap();
        repo.import_architecture_to_user_dir(&file).unwrap();
        let reloaded = Repository::empty().user_dir_architectures().unwrap();
        assert!(reloaded
            .get::<ArchitectureConfig>("example.v2")
            .unwrap()
            .is_ok());
    }

    /// Check if all bundled architectures can be loaded and parsed successfully.
    #[test]
    fn bundled_architectures() {
        let architectures = Repository::empty()
            .bundled_architectures()
            .expect("Failed to load bundled architectures");

        assert!(architectures.has("example"));
        for (id, name, _) in architectures.list() {
            architectures
                .get::<ArchitectureConfig>(id)
                .expect("Architecture exists in `list`, but `get` returned `None`")
                .unwrap_or_else(|e| panic!("Architecture \"{name}\" ({id}) is invalid:\n{e:#?}"));
        }
    }

    /// Check if all bundled styles can be loaded and parsed successfully.
    #[test]
    fn bundled_styles() {
        let styles = Repository::empty()
            .bundled_styles()
            .expect("Failed to load bundled styles");

        for (id, name, _) in styles.list() {
            styles
                .get::<VisualConfig>(id)
                .expect("Style exists in `list`, but `get` returned `None`")
                .unwrap_or_else(|e| panic!("Style \"{name}\" ({id}) is invalid:\n{e:#?}"));
        }
    }

    /// Test importing configs from the `subdir` of the bundled configs to the `subdir` of the [TEMP_DIR].
    /// Will use `import_fn` to import the configs to the repo.
    /// Takes care of resetting the [TEMP_DIR].
    fn test_import_configs<C: RepositoryConfig>(
        import_fn: impl Fn(&mut Repository, &Path) -> Result<()>,
    ) {
        reset_temp_dir();

        let subdir = C::SUBDIR;
        let target_dir = Repository::user_dir(subdir).expect("Failed to get config subdirectory");

        // sanity-check: should be initially empty
        assert!(
            fs::read_dir(&target_dir)
                .expect("Failed to get contents of config subdirectory")
                .next()
                .is_none(),
            "New temporary config directory is not empty"
        );

        // Use bundled configs as source configs
        let source_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("configs/{subdir}"));

        let configs: Vec<_> = fs::read_dir(&source_dir)
            .expect("Failed to read bundled configs to import")
            .map(|f| f.expect("Cannot get file"))
            .collect();

        // Create new empty repository
        let mut repo = Repository::empty();

        for config in &configs {
            import_fn(&mut repo, &config.path()).expect("Failed to import config");

            // Check if imported config exists in repo
            assert!(
                repo.has(&config_id(&config.path()).unwrap()),
                "Imported config does not exist in repository"
            );

            // Check if imported config now exists on disk
            assert!(
                fs::exists(target_dir.join(config.file_name())).unwrap_or(false),
                "Imported config does not exist on disk"
            );
        }

        // Check if correct number of configs was imported
        assert_eq!(
            configs.len(),
            repo.list().count(),
            "Wrong number of files imported in repo"
        );

        // Check if correct number of configs now exists on disk
        assert_eq!(
            configs.len(),
            fs::read_dir(&target_dir)
                .expect("Failed to get contents of config subdirectory")
                .count(),
            "Wrong number of files imported on disk"
        );

        // Check if loading from disk also has the same and correct configs
        let repo_new = Repository::empty()
            .load_user_dir::<C>()
            .expect("Failed to load configs from disk");
        let mut list_old: Vec<_> = repo.list().collect();
        let mut list_new: Vec<_> = repo_new.list().collect();
        list_old.sort();
        list_new.sort();
        assert_eq!(
            list_old, list_new,
            "Reading imported configs from disk did not give the same configs"
        );
    }

    /// Checks whether the [Repository] can successfully import the bundled architectures.
    #[test]
    fn import_architectures() {
        test_import_configs::<ArchitectureConfig>(Repository::import_architecture_to_user_dir);
    }

    /// Checks whether the [Repository] can successfully import the bundled styles.
    #[test]
    fn import_styles() {
        test_import_configs::<VisualConfig>(Repository::import_style_to_user_dir);
    }

    #[test]
    fn incomplete_style_does_not_hide_bundled_styles() {
        reset_temp_dir();
        let file = Repository::user_dir(VisualConfig::SUBDIR)
            .unwrap()
            .join("draft.nastyle");
        fs::write(file, r#"name: "Work in progress""#).unwrap();
        let styles = Repository::empty()
            .bundled_styles()
            .unwrap()
            .user_dir_styles()
            .unwrap();
        assert!(styles.get::<VisualConfig>("tum").unwrap().is_ok());
        assert!(styles.get::<VisualConfig>("draft").unwrap().is_err());
    }

    /// Should not be able to remove bundled configs.
    #[test]
    fn cannot_remove_bundled_configs() {
        let mut repo = Repository::empty()
            .bundled_architectures()
            .expect("Failed to load bundled architectures")
            .bundled_styles()
            .expect("Failed to load bundled styles");

        let list: Vec<_> = repo
            .list()
            .map(|(id, _name, removable)| (id.to_owned(), removable))
            .collect();

        // sanity-check: repository should not be empty
        assert!(!list.is_empty(), "Did not load any bundled configs");

        for (id, removable) in list {
            // sanity-check: repository should contain the config
            assert!(
                repo.has(&id),
                "Repository does not have the config it claims to have"
            );

            assert!(!removable, "Bundled config is marked as removable");

            assert!(
                repo.remove_from_user_dir(&id).is_err(),
                "Trying to remove a bundled config did not return an error"
            );

            // Config should still exist
            assert!(
                repo.has(&id),
                "Repository deleted a config even though it returned an error"
            );
        }
    }

    /// Test removing imported configs by importing configs from the `subdir` of the bundled configs.
    /// Will use `import_fn` to import the configs to the repo.
    /// Takes care of resetting the [TEMP_DIR].
    /// If `RELOAD` is set, will recreate the repository and load the imported configs from disk.
    fn test_remove_configs<C: RepositoryConfig, const RELOAD: bool>(
        import_fn: impl Fn(&mut Repository, &Path) -> Result<()>,
    ) {
        reset_temp_dir();

        let subdir = C::SUBDIR;
        let target_dir = Repository::user_dir(subdir).expect("Failed to get config subdirectory");

        // Use bundled configs as source configs
        let source_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("configs/{subdir}"));

        let configs: Vec<_> = fs::read_dir(&source_dir)
            .expect("Failed to read bundled configs to import")
            .map(|f| f.expect("Cannot get file"))
            .collect();

        let mut repo = Repository::empty();

        for config in &configs {
            import_fn(&mut repo, &config.path()).expect("Failed to import config");
        }

        if RELOAD {
            repo = Repository::empty()
                .load_user_dir::<C>()
                .expect("Failed load configs from disk");
        }

        assert!(
            repo.list().all(|(_id, _name, removable)| removable),
            "Imported configs not marked as removable"
        );

        for config in configs {
            let path = config.path();
            let id = config_id(&path).unwrap();

            // sanity-check: repository should contain the config
            assert!(
                repo.has(&id),
                "Repository does not have the config it claims to have"
            );

            let target_path = target_dir.join(config.file_name());

            // sanity-check: config should exist on disk
            assert!(
                fs::exists(&target_path).unwrap_or(false),
                "Imported config does not exist on disk"
            );

            // remove
            repo.remove_from_user_dir(&id)
                .expect("Failed to remove imported config from user dir");

            assert!(!repo.has(&id), "Repository still contains deleted config");

            assert!(
                !fs::exists(&target_path).unwrap_or(true),
                "Removed config still exists on disk"
            );
        }
    }

    /// Checks whether the [Repository] can successfully remove imported architectures.
    #[test]
    fn remove_architectures() {
        test_remove_configs::<ArchitectureConfig, false>(
            Repository::import_architecture_to_user_dir,
        );
    }

    #[test]
    fn remove_styles() {
        test_remove_configs::<VisualConfig, false>(Repository::import_style_to_user_dir);
    }

    /// Checks whether the [Repository] can successfully remove imported architectures.
    /// Will first import the architectures and then reload the repository.
    #[test]
    fn remove_architectures_after_reload() {
        test_remove_configs::<ArchitectureConfig, true>(
            Repository::import_architecture_to_user_dir,
        );
    }

    #[test]
    fn remove_styles_after_reload() {
        test_remove_configs::<VisualConfig, true>(Repository::import_style_to_user_dir);
    }
}
