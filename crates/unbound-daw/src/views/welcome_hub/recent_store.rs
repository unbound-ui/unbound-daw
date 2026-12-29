use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::views::welcome_hub::types::WelcomeHubError;

pub const RECENT_STORE_SCHEMA_VERSION: u32 = 1;
pub const MAX_RECENT_PROJECTS: usize = 12;

static RECENT_TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentProjectEntry {
    pub path: PathBuf,
    pub name: String,
    pub last_opened_unix_secs: u64,
    pub bpm_milli: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub track_count: usize,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub missing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct RecentProjectStoreEnvelope {
    schema_version: u32,
    #[serde(default = "default_show_on_startup")]
    show_on_startup: bool,
    #[serde(default)]
    entries: Vec<RecentProjectEntry>,
}

const fn default_show_on_startup() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentStoreLoadResult {
    pub store: RecentProjectStore,
    pub recovered_from_corruption: bool,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentProjectStore {
    pub show_on_startup: bool,
    entries: Vec<RecentProjectEntry>,
}

impl Default for RecentProjectStore {
    fn default() -> Self {
        Self::new()
    }
}

impl RecentProjectStore {
    pub fn new() -> Self {
        Self {
            show_on_startup: true,
            entries: Vec::new(),
        }
    }

    pub fn entries(&self) -> &[RecentProjectEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn missing_count(&self) -> usize {
        self.entries.iter().filter(|entry| entry.missing).count()
    }

    #[expect(clippy::too_many_arguments)]
    pub fn record_open(
        &mut self,
        path: PathBuf,
        name: impl Into<String>,
        last_opened_unix_secs: u64,
        bpm_milli: u32,
        time_sig_numerator: u8,
        time_sig_denominator: u8,
        track_count: usize,
    ) -> Result<(), WelcomeHubError> {
        let normalized = normalize_recent_path(&path)?;
        let raw_name = name.into();
        let display_name = if raw_name.trim().is_empty() {
            normalized
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "未命名工程".to_string())
        } else {
            raw_name.trim().to_string()
        };

        let existing_pinned = self
            .entries
            .iter()
            .find(|entry| paths_match(&entry.path, &normalized))
            .is_some_and(|entry| entry.pinned);

        self.entries
            .retain(|entry| !paths_match(&entry.path, &normalized));

        self.entries.push(RecentProjectEntry {
            path: normalized,
            name: display_name,
            last_opened_unix_secs,
            bpm_milli: bpm_milli.clamp(20_000, 400_000),
            time_sig_numerator: time_sig_numerator.max(1),
            time_sig_denominator: normalize_beat_denominator(time_sig_denominator),
            track_count,
            pinned: existing_pinned,
            missing: false,
        });

        self.sort_and_trim();
        Ok(())
    }

    pub fn toggle_pin(&mut self, path: &Path) -> bool {
        let mut changed = false;
        for entry in &mut self.entries {
            if paths_match(&entry.path, path) {
                entry.pinned = !entry.pinned;
                changed = true;
                break;
            }
        }
        if changed {
            self.sort_and_trim();
        }
        changed
    }

    pub fn remove(&mut self, path: &Path) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| !paths_match(&entry.path, path));
        self.entries.len() != before
    }

    pub fn prune_missing(&mut self) -> usize {
        let before = self.entries.len();
        self.entries.retain(|entry| !entry.missing);
        before.saturating_sub(self.entries.len())
    }

    pub fn refresh_availability(&mut self) {
        for entry in &mut self.entries {
            entry.missing = !entry.path.exists();
        }
    }

    pub fn mark_missing(&mut self, path: &Path, missing: bool) -> bool {
        for entry in &mut self.entries {
            if paths_match(&entry.path, path) {
                entry.missing = missing;
                return true;
            }
        }
        false
    }

    pub fn encode_json(&self) -> Result<String, WelcomeHubError> {
        let envelope = RecentProjectStoreEnvelope {
            schema_version: RECENT_STORE_SCHEMA_VERSION,
            show_on_startup: self.show_on_startup,
            entries: self.entries.clone(),
        };
        let mut json = serde_json::to_string_pretty(&envelope)
            .map_err(|err| WelcomeHubError::StoreParse(err.to_string()))?;
        json.push('\n');
        Ok(json)
    }

    pub fn decode_json_strict(input: &str) -> Result<Self, WelcomeHubError> {
        let raw_value: serde_json::Value = serde_json::from_str(input)
            .map_err(|err| WelcomeHubError::StoreParse(err.to_string()))?;
        let root_obj = raw_value.as_object().ok_or_else(|| {
            WelcomeHubError::StoreParse("最近工程配置文件根节点必须为对象".to_string())
        })?;
        let found_version = root_obj
            .get("schema_version")
            .and_then(serde_json::Value::as_u64)
            .and_then(|v| u32::try_from(v).ok());
        if found_version != Some(RECENT_STORE_SCHEMA_VERSION) {
            return Err(WelcomeHubError::UnsupportedStoreSchemaVersion {
                found: found_version,
                expected: RECENT_STORE_SCHEMA_VERSION,
            });
        }

        let envelope: RecentProjectStoreEnvelope = serde_json::from_value(raw_value)
            .map_err(|err| WelcomeHubError::StoreParse(err.to_string()))?;
        let mut store = Self {
            show_on_startup: envelope.show_on_startup,
            entries: Vec::new(),
        };
        for entry in envelope.entries {
            if entry.path.as_os_str().is_empty() {
                continue;
            }
            if store
                .entries
                .iter()
                .any(|existing| paths_match(&existing.path, &entry.path))
            {
                continue;
            }
            store.entries.push(entry);
        }
        store.sort_and_trim();
        Ok(store)
    }

    pub fn save_to_path(&self, target: &Path) -> Result<(), WelcomeHubError> {
        let payload = self.encode_json()?;
        write_atomic_bytes(target, payload.as_bytes())
    }

    pub fn load_or_recover(path: &Path) -> RecentStoreLoadResult {
        if !path.exists() {
            return RecentStoreLoadResult {
                store: Self::new(),
                recovered_from_corruption: false,
                warning: None,
            };
        }

        let content = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(err) => {
                return RecentStoreLoadResult {
                    store: Self::new(),
                    recovered_from_corruption: true,
                    warning: Some(format!("读取最近工程列表失败，已重置为空列表：{err}")),
                };
            }
        };

        match Self::decode_json_strict(&content) {
            Ok(mut store) => {
                store.refresh_availability();
                RecentStoreLoadResult {
                    store,
                    recovered_from_corruption: false,
                    warning: None,
                }
            }
            Err(err) => RecentStoreLoadResult {
                store: Self::new(),
                recovered_from_corruption: true,
                warning: Some(format!("最近工程列表已损坏，已安全恢复为空列表：{err}")),
            },
        }
    }

    fn sort_and_trim(&mut self) {
        self.entries.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.last_opened_unix_secs.cmp(&a.last_opened_unix_secs))
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.path.cmp(&b.path))
        });
        if self.entries.len() > MAX_RECENT_PROJECTS {
            self.entries.truncate(MAX_RECENT_PROJECTS);
        }
    }
}

fn normalize_recent_path(path: &Path) -> Result<PathBuf, WelcomeHubError> {
    let text = path.to_string_lossy();
    if text.trim().is_empty() {
        return Err(WelcomeHubError::EmptyRecentPath);
    }
    Ok(path.to_path_buf())
}

fn paths_match(lhs: &Path, rhs: &Path) -> bool {
    if lhs == rhs {
        return true;
    }
    let l = lhs.to_string_lossy().replace('\\', "/");
    let r = rhs.to_string_lossy().replace('\\', "/");
    l == r
}

fn normalize_beat_denominator(denominator: u8) -> u8 {
    match denominator {
        2 | 4 | 8 | 16 => denominator,
        _ => 4,
    }
}

fn write_atomic_bytes(target: &Path, bytes: &[u8]) -> Result<(), WelcomeHubError> {
    let parent = target
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|err| WelcomeHubError::StoreIo(err.to_string()))?;

    let file_name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "recent_projects.json".to_string());
    let pid = std::process::id();
    let seq = RECENT_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{file_name}.tmp.{pid}.{seq}"));

    let write_result: std::io::Result<()> = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);

        replace_file_atomic(&tmp_path, target, parent, &file_name, pid, seq)?;
        sync_file_write_handle(target)?;
        sync_parent_dir(parent)?;
        Ok(())
    })();

    if let Err(err) = write_result {
        let _ = fs::remove_file(&tmp_path);
        return Err(WelcomeHubError::StoreIo(err.to_string()));
    }

    Ok(())
}

fn sync_file_write_handle(path: &Path) -> std::io::Result<()> {
    let file = OpenOptions::new().write(true).open(path)?;
    file.sync_all()
}

#[cfg(unix)]
fn replace_file_atomic(
    tmp_path: &Path,
    target: &Path,
    _parent: &Path,
    _file_name: &str,
    _pid: u32,
    _seq: u64,
) -> std::io::Result<()> {
    fs::rename(tmp_path, target)
}

#[cfg(not(unix))]
fn replace_file_atomic(
    tmp_path: &Path,
    target: &Path,
    parent: &Path,
    file_name: &str,
    pid: u32,
    seq: u64,
) -> std::io::Result<()> {
    match fs::rename(tmp_path, target) {
        Ok(()) => Ok(()),
        Err(first_err) => {
            if !target.exists() || target.is_dir() {
                return Err(first_err);
            }
            let backup_path = parent.join(format!(".{file_name}.bak.{pid}.{seq}"));
            fs::rename(target, &backup_path)?;
            match fs::rename(tmp_path, target) {
                Ok(()) => {
                    let _ = fs::remove_file(&backup_path);
                    Ok(())
                }
                Err(second_err) => {
                    let _ = fs::rename(&backup_path, target);
                    Err(second_err)
                }
            }
        }
    }
}

#[cfg(unix)]
fn sync_parent_dir(parent: &Path) -> std::io::Result<()> {
    let dir = fs::File::open(parent)?;
    dir.sync_all()
}

#[cfg(not(unix))]
fn sync_parent_dir(_parent: &Path) -> std::io::Result<()> {
    Ok(())
}
