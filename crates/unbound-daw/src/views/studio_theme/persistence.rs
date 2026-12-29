use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::views::studio_theme::preset::StudioThemeId;

pub const STUDIO_THEME_PREF_VERSION: u32 = 1;
pub const STUDIO_THEME_ENV_KEY: &str = "UNBOUND_DAW_STUDIO_THEME";

static ATOMIC_TMP_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioThemeSource {
    ExplicitArg,
    EnvironmentOverride,
    PersistedPreference,
    DefaultFallback,
    CorruptedPreferenceFallback,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudioThemePreferenceRecord {
    pub version: u32,
    pub theme_id: String,
}

impl StudioThemePreferenceRecord {
    pub fn new(theme_id: StudioThemeId) -> Self {
        Self {
            version: STUDIO_THEME_PREF_VERSION,
            theme_id: theme_id.as_str().to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeLoadOutcome {
    Loaded(StudioThemeId),
    NotFound,
    CorruptedFallback(StudioThemeId),
}

#[derive(Debug, Error)]
pub enum StudioThemeError {
    #[error("主题偏好目录创建失败：{0}")]
    CreateDirFailed(#[source] std::io::Error),
    #[error("主题偏好序列化失败：{0}")]
    SerializeFailed(#[source] serde_json::Error),
    #[error("主题偏好临时文件写入失败：{0}")]
    WriteTempFailed(#[source] std::io::Error),
    #[error("主题偏好落盘同步失败：{0}")]
    SyncFailed(#[source] std::io::Error),
    #[error("主题偏好原子替换失败：{0}")]
    RenameFailed(#[source] std::io::Error),
}

pub fn load_theme_preference(path: &Path) -> ThemeLoadOutcome {
    let raw = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return ThemeLoadOutcome::NotFound;
        }
        Err(_) => return ThemeLoadOutcome::CorruptedFallback(StudioThemeId::default()),
    };

    let Ok(record) = serde_json::from_str::<StudioThemePreferenceRecord>(&raw) else {
        return ThemeLoadOutcome::CorruptedFallback(StudioThemeId::default());
    };
    if record.version != STUDIO_THEME_PREF_VERSION {
        return ThemeLoadOutcome::CorruptedFallback(StudioThemeId::default());
    }
    match StudioThemeId::parse_id(&record.theme_id) {
        Some(theme_id) => ThemeLoadOutcome::Loaded(theme_id),
        None => ThemeLoadOutcome::CorruptedFallback(StudioThemeId::default()),
    }
}

pub fn save_theme_preference_atomic(
    path: &Path,
    theme_id: StudioThemeId,
) -> Result<(), StudioThemeError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(StudioThemeError::CreateDirFailed)?;
    }

    let record = StudioThemePreferenceRecord::new(theme_id);
    let payload = serde_json::to_vec_pretty(&record).map_err(StudioThemeError::SerializeFailed)?;

    let seq = ATOMIC_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("studio_theme.json");
    let tmp_name = format!("{file_name}.tmp.{pid}.{seq}");
    let tmp_path: PathBuf = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(tmp_name),
        _ => PathBuf::from(tmp_name),
    };

    let write_result = (|| -> Result<(), StudioThemeError> {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp_path)
            .map_err(StudioThemeError::WriteTempFailed)?;
        file.write_all(&payload)
            .map_err(StudioThemeError::WriteTempFailed)?;
        file.write_all(b"\n")
            .map_err(StudioThemeError::WriteTempFailed)?;
        file.sync_all().map_err(StudioThemeError::SyncFailed)?;
        Ok(())
    })();

    if let Err(err) = write_result {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(StudioThemeError::RenameFailed(err));
    }

    Ok(())
}

pub fn resolve_theme_with_precedence(
    explicit_arg: Option<&str>,
    env_override: Option<&str>,
    persisted_path: Option<&Path>,
) -> (StudioThemeId, StudioThemeSource) {
    if let Some(raw_arg) = explicit_arg
        && let Some(theme) = StudioThemeId::parse_id(raw_arg)
    {
        return (theme, StudioThemeSource::ExplicitArg);
    }
    if let Some(raw_env) = env_override
        && let Some(theme) = StudioThemeId::parse_id(raw_env)
    {
        return (theme, StudioThemeSource::EnvironmentOverride);
    }
    if let Some(path) = persisted_path {
        match load_theme_preference(path) {
            ThemeLoadOutcome::Loaded(theme) => {
                return (theme, StudioThemeSource::PersistedPreference);
            }
            ThemeLoadOutcome::CorruptedFallback(theme) => {
                return (theme, StudioThemeSource::CorruptedPreferenceFallback);
            }
            ThemeLoadOutcome::NotFound => {}
        }
    }
    (
        StudioThemeId::default(),
        StudioThemeSource::DefaultFallback,
    )
}
