use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::views::studio_theme::copy::{
    COPY_SOURCE_CLI, COPY_SOURCE_DEFAULT, COPY_SOURCE_ENV, COPY_SOURCE_PERSISTED,
    COPY_STATUS_FALLBACK_CORRUPTED, COPY_STATUS_FALLBACK_SCHEMA,
};
use crate::views::studio_theme::preset::StudioThemeId;

pub const THEME_PREFERENCE_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_THEME_PREFERENCE_FILE_NAME: &str = "studio-theme.json";
pub const ENV_STUDIO_THEME: &str = "UNBOUND_STUDIO_THEME";
pub const ENV_LEGACY_THEME: &str = "UNBOUND_THEME";

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedThemePreference {
    pub schema_version: u32,
    pub theme_id: StudioThemeId,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ThemePersistenceError {
    #[error("读写主题偏好文件失败（{path}）：{message}")]
    Io { path: PathBuf, message: String },
    #[error("序列化主题偏好失败：{0}")]
    Serialize(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeLoadOutcome {
    Loaded(StudioThemeId),
    NotFound {
        fallback: StudioThemeId,
    },
    CorruptedFallback {
        fallback: StudioThemeId,
        reason: String,
    },
    UnsupportedSchemaFallback {
        fallback: StudioThemeId,
        found_version: u32,
    },
}

impl ThemeLoadOutcome {
    pub const fn theme_id(&self) -> StudioThemeId {
        match self {
            Self::Loaded(id) => *id,
            Self::NotFound { fallback }
            | Self::CorruptedFallback { fallback, .. }
            | Self::UnsupportedSchemaFallback { fallback, .. } => *fallback,
        }
    }

    pub const fn is_loaded(&self) -> bool {
        matches!(self, Self::Loaded(_))
    }

    pub fn fallback_notice(&self) -> Option<&'static str> {
        match self {
            Self::Loaded(_) | Self::NotFound { .. } => None,
            Self::CorruptedFallback { .. } => Some(COPY_STATUS_FALLBACK_CORRUPTED),
            Self::UnsupportedSchemaFallback { .. } => Some(COPY_STATUS_FALLBACK_SCHEMA),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeResolutionSource {
    CliOverride,
    EnvOverride,
    PersistedPreference,
    DefaultStudio,
}

impl ThemeResolutionSource {
    pub const fn label(self) -> &'static str {
        match self {
            Self::CliOverride => COPY_SOURCE_CLI,
            Self::EnvOverride => COPY_SOURCE_ENV,
            Self::PersistedPreference => COPY_SOURCE_PERSISTED,
            Self::DefaultStudio => COPY_SOURCE_DEFAULT,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedThemeSelection {
    pub theme_id: StudioThemeId,
    pub source: ThemeResolutionSource,
    pub fallback_notice: Option<String>,
}

pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

fn sibling_temp_path(target: &Path) -> PathBuf {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    let stem = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(DEFAULT_THEME_PREFERENCE_FILE_NAME);
    let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    parent.join(format!(".{stem}.tmp.{}.{seq}", std::process::id()))
}

fn write_and_sync_file(path: &Path, bytes: &[u8]) -> Result<(), ThemePersistenceError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .map_err(|err| ThemePersistenceError::Io {
            path: path.to_path_buf(),
            message: err.to_string(),
        })?;
    file.write_all(bytes)
        .map_err(|err| ThemePersistenceError::Io {
            path: path.to_path_buf(),
            message: err.to_string(),
        })?;
    file.sync_all().map_err(|err| ThemePersistenceError::Io {
        path: path.to_path_buf(),
        message: err.to_string(),
    })?;
    Ok(())
}

fn replace_file_atomic(tmp_path: &Path, target_path: &Path) -> Result<(), ThemePersistenceError> {
    match fs::rename(tmp_path, target_path) {
        Ok(()) => Ok(()),
        Err(first_err) => {
            if cfg!(windows) && target_path.exists() {
                let _ = fs::remove_file(target_path);
                if fs::rename(tmp_path, target_path).is_ok() {
                    return Ok(());
                }
            }
            let _ = fs::remove_file(tmp_path);
            Err(ThemePersistenceError::Io {
                path: target_path.to_path_buf(),
                message: first_err.to_string(),
            })
        }
    }
}

pub fn save_theme_preference_atomic(
    path: &Path,
    theme_id: StudioThemeId,
    updated_at_unix_ms: u64,
) -> Result<(), ThemePersistenceError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|err| ThemePersistenceError::Io {
            path: parent.to_path_buf(),
            message: err.to_string(),
        })?;
    }

    let payload = PersistedThemePreference {
        schema_version: THEME_PREFERENCE_SCHEMA_VERSION,
        theme_id,
        updated_at_unix_ms,
    };
    let encoded = serde_json::to_vec_pretty(&payload)
        .map_err(|err| ThemePersistenceError::Serialize(err.to_string()))?;

    let tmp_path = sibling_temp_path(path);
    if let Err(err) = write_and_sync_file(&tmp_path, &encoded) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    replace_file_atomic(&tmp_path, path)
}

#[derive(Debug, Deserialize)]
struct RawPreferenceHeader {
    schema_version: Option<u32>,
}

pub fn load_theme_preference(path: &Path) -> ThemeLoadOutcome {
    let fallback = StudioThemeId::default();
    if !path.exists() {
        return ThemeLoadOutcome::NotFound { fallback };
    }

    let raw = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) => {
            return ThemeLoadOutcome::CorruptedFallback {
                fallback,
                reason: err.to_string(),
            };
        }
    };

    let header: RawPreferenceHeader = match serde_json::from_str(&raw) {
        Ok(parsed) => parsed,
        Err(err) => {
            return ThemeLoadOutcome::CorruptedFallback {
                fallback,
                reason: err.to_string(),
            };
        }
    };

    if let Some(version) = header.schema_version
        && version != THEME_PREFERENCE_SCHEMA_VERSION
    {
        return ThemeLoadOutcome::UnsupportedSchemaFallback {
            fallback,
            found_version: version,
        };
    }

    match serde_json::from_str::<PersistedThemePreference>(&raw) {
        Ok(pref) if pref.schema_version == THEME_PREFERENCE_SCHEMA_VERSION => {
            ThemeLoadOutcome::Loaded(pref.theme_id)
        }
        Ok(pref) => ThemeLoadOutcome::UnsupportedSchemaFallback {
            fallback,
            found_version: pref.schema_version,
        },
        Err(err) => ThemeLoadOutcome::CorruptedFallback {
            fallback,
            reason: err.to_string(),
        },
    }
}

pub fn resolve_startup_theme(
    cli_override: Option<&str>,
    env_studio_override: Option<&str>,
    env_legacy_override: Option<&str>,
    persisted_path: Option<&Path>,
) -> ResolvedThemeSelection {
    if let Some(raw) = cli_override
        && let Some(parsed) = StudioThemeId::parse(raw)
    {
        return ResolvedThemeSelection {
            theme_id: parsed,
            source: ThemeResolutionSource::CliOverride,
            fallback_notice: None,
        };
    }

    if let Some(raw) = env_studio_override.or(env_legacy_override)
        && let Some(parsed) = StudioThemeId::parse(raw)
    {
        return ResolvedThemeSelection {
            theme_id: parsed,
            source: ThemeResolutionSource::EnvOverride,
            fallback_notice: None,
        };
    }

    if let Some(path) = persisted_path {
        let outcome = load_theme_preference(path);
        return match outcome {
            ThemeLoadOutcome::Loaded(theme_id) => ResolvedThemeSelection {
                theme_id,
                source: ThemeResolutionSource::PersistedPreference,
                fallback_notice: None,
            },
            ThemeLoadOutcome::NotFound { fallback } => ResolvedThemeSelection {
                theme_id: fallback,
                source: ThemeResolutionSource::DefaultStudio,
                fallback_notice: None,
            },
            other => ResolvedThemeSelection {
                theme_id: other.theme_id(),
                source: ThemeResolutionSource::DefaultStudio,
                fallback_notice: other.fallback_notice().map(str::to_string),
            },
        };
    }

    ResolvedThemeSelection {
        theme_id: StudioThemeId::default(),
        source: ThemeResolutionSource::DefaultStudio,
        fallback_notice: None,
    }
}
