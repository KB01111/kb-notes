use crate::model::{Notebook, SCHEMA_VERSION};
use serde_json::Value;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum LoadOutcome {
    Loaded(Notebook),
    Missing,
    Recovered {
        notebook: Notebook,
        backup_path: PathBuf,
    },
}

#[derive(Debug)]
pub enum StorageError {
    Io(io::Error),
    Json(serde_json::Error),
    UnsupportedSchema(u32),
    InvalidNotebook(String),
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "storage I/O error: {error}"),
            Self::Json(error) => write!(formatter, "invalid JSON: {error}"),
            Self::UnsupportedSchema(version) => {
                write!(formatter, "unsupported notes schema version {version}")
            }
            Self::InvalidNotebook(message) => write!(formatter, "invalid notebook: {message}"),
        }
    }
}

impl std::error::Error for StorageError {}

#[derive(Clone, Debug)]
pub struct Storage {
    path: PathBuf,
}

impl Storage {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn default() -> Result<Self, StorageError> {
        #[cfg(windows)]
        {
            let appdata = std::env::var_os("APPDATA").ok_or_else(|| {
                StorageError::Io(io::Error::new(
                    io::ErrorKind::NotFound,
                    "APPDATA environment variable is not set",
                ))
            })?;
            Ok(Self::new(
                PathBuf::from(appdata).join("KB-Notes").join("notes.json"),
            ))
        }

        #[cfg(not(windows))]
        {
            Err(StorageError::Io(io::Error::new(
                io::ErrorKind::Unsupported,
                "KB-Notes storage path is only configured for Windows",
            )))
        }
    }

    pub fn load(&self) -> Result<LoadOutcome, StorageError> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(LoadOutcome::Missing);
            }
            Err(error) => return Err(StorageError::Io(error)),
        };

        match parse_notebook(&bytes) {
            Ok(notebook) => Ok(LoadOutcome::Loaded(notebook)),
            Err(StorageError::UnsupportedSchema(version)) => {
                Err(StorageError::UnsupportedSchema(version))
            }
            Err(_) => {
                let backup_path = self.corrupt_backup_path()?;
                fs::rename(&self.path, &backup_path).map_err(StorageError::Io)?;
                let notebook = Notebook::default();
                self.save(&notebook)?;
                Ok(LoadOutcome::Recovered {
                    notebook,
                    backup_path,
                })
            }
        }
    }

    pub fn save(&self, notebook: &Notebook) -> Result<(), StorageError> {
        notebook.validate().map_err(StorageError::InvalidNotebook)?;
        let payload = serde_json::to_vec_pretty(notebook).map_err(StorageError::Json)?;
        let parent = self.path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent).map_err(StorageError::Io)?;

        let mut temporary_name = self.path.as_os_str().to_os_string();
        temporary_name.push(".tmp");
        let temporary_path = PathBuf::from(temporary_name);

        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&temporary_path)
            .map_err(StorageError::Io)?;
        file.write_all(&payload).map_err(StorageError::Io)?;
        file.sync_all().map_err(StorageError::Io)?;
        drop(file);
        fs::rename(&temporary_path, &self.path).map_err(StorageError::Io)?;
        Ok(())
    }

    fn corrupt_backup_path(&self) -> Result<PathBuf, StorageError> {
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let stem = self
            .path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("notes");
        let extension = self
            .path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("json");

        for suffix in 0..1000 {
            let name = if suffix == 0 {
                format!("{stem}.corrupt-{millis}.{extension}")
            } else {
                format!("{stem}.corrupt-{millis}-{suffix}.{extension}")
            };
            let candidate = self.path.with_file_name(name);
            if !candidate.exists() {
                return Ok(candidate);
            }
        }
        Err(StorageError::Io(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not allocate a corrupt-file backup path",
        )))
    }
}

fn parse_notebook(bytes: &[u8]) -> Result<Notebook, StorageError> {
    let value: Value = serde_json::from_slice(bytes).map_err(StorageError::Json)?;
    let version = value
        .get("schema_version")
        .and_then(Value::as_u64)
        .unwrap_or(SCHEMA_VERSION as u64);
    let version = u32::try_from(version)
        .map_err(|_| StorageError::InvalidNotebook("schema version is too large".into()))?;
    if version != SCHEMA_VERSION {
        return Err(StorageError::UnsupportedSchema(version));
    }

    let notebook: Notebook = serde_json::from_slice(bytes).map_err(StorageError::Json)?;
    notebook.validate().map_err(StorageError::InvalidNotebook)?;
    Ok(notebook)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_loads_as_an_empty_notebook() {
        let directory = tempfile::tempdir().unwrap();
        let storage = Storage::new(directory.path().join("nested/notes.json"));
        assert!(matches!(storage.load(), Ok(LoadOutcome::Missing)));
    }

    #[test]
    fn save_creates_parent_directories_and_round_trips() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("nested/notes.json");
        let storage = Storage::new(path.clone());
        let mut notebook = Notebook::default();
        notebook.create_note("n1".into(), 100);

        storage.save(&notebook).unwrap();
        assert!(path.exists());
        let LoadOutcome::Loaded(loaded) = storage.load().unwrap() else {
            panic!("expected loaded notebook");
        };
        assert_eq!(loaded, notebook);

        notebook.theme = crate::model::Theme::Dark;
        storage.save(&notebook).unwrap();
        let LoadOutcome::Loaded(loaded) = storage.load().unwrap() else {
            panic!("expected loaded notebook");
        };
        assert_eq!(loaded.theme, crate::model::Theme::Dark);
    }

    #[test]
    fn corrupt_file_is_backed_up_and_replaced() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("notes.json");
        std::fs::write(&path, "{ definitely not json").unwrap();
        let storage = Storage::new(path.clone());

        let Ok(LoadOutcome::Recovered {
            notebook,
            backup_path,
        }) = storage.load()
        else {
            panic!("expected recovery outcome");
        };
        assert_eq!(notebook, Notebook::default());
        assert_eq!(
            std::fs::read_to_string(&backup_path).unwrap(),
            "{ definitely not json"
        );
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("schema_version")
        );
    }

    #[test]
    fn non_utf8_corrupt_file_is_backed_up_and_replaced() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("notes.json");
        let corrupt_bytes = [0xff, 0xfe, 0x00];
        std::fs::write(&path, corrupt_bytes).unwrap();
        let storage = Storage::new(path.clone());

        let Ok(LoadOutcome::Recovered {
            notebook,
            backup_path,
        }) = storage.load()
        else {
            panic!("expected recovery outcome");
        };
        assert_eq!(notebook, Notebook::default());
        assert_eq!(std::fs::read(&backup_path).unwrap(), corrupt_bytes);
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("schema_version")
        );
    }

    #[test]
    fn unsupported_schema_is_not_overwritten() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("notes.json");
        std::fs::write(&path, r#"{"schema_version":99,"theme":"light","notes":[]}"#).unwrap();
        let storage = Storage::new(path.clone());

        assert!(matches!(
            storage.load(),
            Err(StorageError::UnsupportedSchema(99))
        ));
        assert!(std::fs::read_to_string(path).unwrap().contains("99"));
    }
}
