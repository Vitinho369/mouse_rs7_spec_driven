use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use rs7_domain::{DeviceProfile, DomainError};

use crate::json_codec::CanonicalJsonCodec;
use crate::traits::{ProfileCodec, ProfileRepository};

/// Atomic local JSON repository for persisting the active user profile across sessions.
#[derive(Debug, Clone)]
pub struct LocalProfileRepository {
    file_path: PathBuf,
    codec: CanonicalJsonCodec,
}

impl LocalProfileRepository {
    /// Creates a repository storing the active profile at `file_path`.
    #[must_use]
    pub fn new(file_path: impl Into<PathBuf>) -> Self {
        Self {
            file_path: file_path.into(),
            codec: CanonicalJsonCodec,
        }
    }

    /// Resolves a cross-platform default path inside the user's configuration directory.
    #[must_use]
    pub fn default_os_path() -> PathBuf {
        let base = if cfg!(target_os = "windows") {
            std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."))
        } else if cfg!(target_os = "macos") {
            std::env::var_os("HOME")
                .map(|h| PathBuf::from(h).join("Library/Application Support"))
                .unwrap_or_else(|| PathBuf::from("."))
        } else {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
                .unwrap_or_else(|| PathBuf::from("."))
        };
        base.join("mouse-rs7-controller")
            .join("active_profile.json")
    }

    /// Returns the path managed by this repository.
    #[must_use]
    pub fn file_path(&self) -> &Path {
        &self.file_path
    }
}

impl ProfileRepository for LocalProfileRepository {
    type Profile = DeviceProfile;

    fn load_active(&self) -> Result<Option<Self::Profile>, DomainError> {
        if !self.file_path.exists() {
            return Ok(None);
        }
        let content =
            fs::read_to_string(&self.file_path).map_err(|err| DomainError::SerializationError {
                format: "JSON".to_string(),
                detail: format!("failed to read {}: {err}", self.file_path.display()),
            })?;
        self.codec.deserialize(&content).map(Some)
    }

    fn save_active(&self, profile: &Self::Profile) -> Result<(), DomainError> {
        let serialized = self.codec.serialize(profile)?;
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent).map_err(|err| DomainError::SerializationError {
                format: "JSON".to_string(),
                detail: format!("failed to create directory {}: {err}", parent.display()),
            })?;
        }

        let tmp_path = self.file_path.with_extension("json.tmp");
        {
            let mut file =
                fs::File::create(&tmp_path).map_err(|err| DomainError::SerializationError {
                    format: "JSON".to_string(),
                    detail: format!("failed to create temp file {}: {err}", tmp_path.display()),
                })?;
            file.write_all(serialized.as_bytes())
                .and_then(|()| file.sync_all())
                .map_err(|err| DomainError::SerializationError {
                    format: "JSON".to_string(),
                    detail: format!("failed to write temp file {}: {err}", tmp_path.display()),
                })?;
        }

        fs::rename(&tmp_path, &self.file_path).map_err(|err| {
            let _ = fs::remove_file(&tmp_path);
            DomainError::SerializationError {
                format: "JSON".to_string(),
                detail: format!("failed to commit {}: {err}", self.file_path.display()),
            }
        })
    }
}
