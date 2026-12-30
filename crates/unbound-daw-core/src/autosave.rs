use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::ProjectRevision;
use crate::model::Project;
use crate::patch::NodeRegistry;
use crate::persistence::{
    LoadOutcome, PersistError, ProjectEnvelope, decode_json, encode_envelope_json, load_file,
    write_bytes_atomic,
};

pub const AUTOSAVE_MANIFEST_VERSION_V1: u32 = 1;
pub const DEFAULT_AUTOSAVE_MAX_SLOTS: usize = 8;
pub const MAX_AUTOSAVE_SLOTS: usize = 64;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;
const MANIFEST_FILE_NAME: &str = "manifest.json";
const BACKUPS_DIR_NAME: &str = "backups";
const RECOVERED_PROJECT_KEY_FALLBACK: &str = "recovered-session";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutosavePolicy {
    pub max_slots: usize,
    pub min_interval_secs: u64,
    pub min_revisions_delta: u64,
    pub enabled: bool,
}

impl Default for AutosavePolicy {
    fn default() -> Self {
        Self {
            max_slots: DEFAULT_AUTOSAVE_MAX_SLOTS,
            min_interval_secs: 60,
            min_revisions_delta: 1,
            enabled: true,
        }
    }
}

impl AutosavePolicy {
    pub fn validate(&self) -> Result<(), AutosaveError> {
        if self.max_slots == 0 || self.max_slots > MAX_AUTOSAVE_SLOTS {
            return Err(AutosaveError::InvalidPolicy(format!(
                "max_slots {} must be within 1..={MAX_AUTOSAVE_SLOTS}",
                self.max_slots
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutosaveSlotEntry {
    pub slot_id: u64,
    pub sequence: u64,
    pub project_revision: ProjectRevision,
    pub saved_at_unix_ms: u64,
    pub byte_len: u64,
    pub fnv1a_64_checksum: u64,
    pub relative_file_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutosaveManifest {
    pub manifest_version: u32,
    pub project_key: String,
    pub project_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_project_path: Option<PathBuf>,
    pub clean_shutdown: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_clean_revision: Option<ProjectRevision>,
    pub next_sequence: u64,
    pub slots: Vec<AutosaveSlotEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryCandidate {
    pub slot_id: u64,
    pub sequence: u64,
    pub project_key: String,
    pub project_name: String,
    pub project_revision: ProjectRevision,
    pub saved_at_unix_ms: u64,
    pub slot_path: PathBuf,
    pub skipped_corrupt_slots: usize,
    pub slot: AutosaveSlotEntry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryAction {
    Recover,
    Discard,
    KeepBackup,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryOutcome {
    Recovered {
        outcome: Box<LoadOutcome>,
        slot: AutosaveSlotEntry,
    },
    Discarded {
        removed_slots: usize,
    },
    BackedUp {
        backup_path: PathBuf,
        removed_slots: usize,
    },
}

#[derive(Debug, Error)]
pub enum AutosaveError {
    #[error("invalid autosave policy: {0}")]
    InvalidPolicy(String),
    #[error("invalid project key: {0}")]
    InvalidProjectKey(String),
    #[error("unsupported autosave manifest version {found:?}; expected {supported}")]
    UnsupportedManifestVersion { found: Option<u32>, supported: u32 },
    #[error("no healthy autosave recovery candidate found")]
    NoRecoveryCandidate,
    #[error(transparent)]
    Persist(#[from] PersistError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("autosave I/O error at '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("autosave operation is not yet implemented")]
    NotImplemented,
}

pub const fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    let mut index = 0;
    while index < bytes.len() {
        hash ^= bytes[index] as u64;
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
        index += 1;
    }
    hash
}

pub fn write_autosave_slot(
    slot_dir: &Path,
    project_key: &str,
    source_project_path: Option<&Path>,
    project: &Project,
    policy: &AutosavePolicy,
    now_unix_ms: u64,
) -> Result<AutosaveSlotEntry, AutosaveError> {
    policy.validate()?;
    validate_project_key(project_key)?;
    fs::create_dir_all(slot_dir).map_err(|source| AutosaveError::Io {
        path: slot_dir.to_path_buf(),
        source,
    })?;

    let mut manifest = match read_manifest_if_exists(slot_dir) {
        Ok(Some(existing)) => existing,
        Ok(None) | Err(_) => AutosaveManifest {
            manifest_version: AUTOSAVE_MANIFEST_VERSION_V1,
            project_key: project_key.to_owned(),
            project_name: project.name.as_str().to_owned(),
            source_project_path: source_project_path.map(Path::to_path_buf),
            clean_shutdown: false,
            last_clean_revision: None,
            next_sequence: 1,
            slots: Vec::new(),
        },
    };

    let sequence = manifest.next_sequence.max(1);
    let relative_file_name = format!(
        "slot-{sequence:06}-rev{}.udaw.autosave.json",
        project.revision.get()
    );
    let slot_path = slot_dir.join(&relative_file_name);

    let envelope = ProjectEnvelope::v1(project.clone());
    let payload = encode_envelope_json(&envelope)?;
    let payload_bytes = payload.as_bytes();
    write_bytes_atomic(&slot_path, payload_bytes).map_err(|source| {
        AutosaveError::Persist(PersistError::AtomicWrite {
            target: slot_path.clone(),
            source,
        })
    })?;

    let entry = AutosaveSlotEntry {
        slot_id: sequence,
        sequence,
        project_revision: project.revision,
        saved_at_unix_ms: now_unix_ms,
        byte_len: payload_bytes.len() as u64,
        fnv1a_64_checksum: fnv1a_64(payload_bytes),
        relative_file_name,
    };

    manifest.project_key = project_key.to_owned();
    manifest.project_name = project.name.as_str().to_owned();
    manifest.source_project_path = source_project_path.map(Path::to_path_buf);
    manifest.clean_shutdown = false;
    manifest.next_sequence = sequence.saturating_add(1);
    manifest.slots.push(entry.clone());

    let pruned = if manifest.slots.len() > policy.max_slots {
        let excess = manifest.slots.len() - policy.max_slots;
        manifest.slots.drain(0..excess).collect::<Vec<_>>()
    } else {
        Vec::new()
    };

    write_manifest_atomic(slot_dir, &manifest)?;

    for old_slot in pruned {
        if is_safe_relative_file_name(&old_slot.relative_file_name) {
            let _ = fs::remove_file(slot_dir.join(&old_slot.relative_file_name));
        }
    }

    Ok(entry)
}

pub fn mark_clean_shutdown(
    slot_dir: &Path,
    clean_revision: ProjectRevision,
) -> Result<(), AutosaveError> {
    let Some(mut manifest) = read_manifest_if_exists(slot_dir)? else {
        return Ok(());
    };
    manifest.clean_shutdown = true;
    manifest.last_clean_revision = Some(clean_revision);
    write_manifest_atomic(slot_dir, &manifest)
}

pub fn rebuild_autosave_manifest_from_disk(
    slot_dir: &Path,
    registry: &dyn NodeRegistry,
) -> Result<Option<(AutosaveManifest, usize)>, AutosaveError> {
    let read_dir = match fs::read_dir(slot_dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(AutosaveError::Io {
                path: slot_dir.to_path_buf(),
                source,
            });
        }
    };

    let mut disk_slots: Vec<(u64, String)> = Vec::new();
    for entry in read_dir {
        let entry = entry.map_err(|source| AutosaveError::Io {
            path: slot_dir.to_path_buf(),
            source,
        })?;
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if let Some(sequence) = parse_autosave_slot_sequence(name_str) {
            disk_slots.push((sequence, name_str.to_owned()));
        }
    }

    if disk_slots.is_empty() {
        return Ok(None);
    }

    disk_slots.sort_by_key(|(seq, _)| *seq);

    let mut valid_slots = Vec::new();
    let mut skipped_corrupt = 0_usize;
    let mut max_seq = 0_u64;
    let mut latest_project_name = String::new();

    for (sequence, relative_file_name) in disk_slots {
        max_seq = max_seq.max(sequence);
        let slot_path = slot_dir.join(&relative_file_name);
        let Ok(bytes) = fs::read(&slot_path) else {
            skipped_corrupt += 1;
            continue;
        };
        let Ok(text) = std::str::from_utf8(&bytes) else {
            skipped_corrupt += 1;
            continue;
        };
        let Ok(outcome) = decode_json(text, registry) else {
            skipped_corrupt += 1;
            continue;
        };
        latest_project_name = outcome.project.name.as_str().to_owned();
        valid_slots.push(AutosaveSlotEntry {
            slot_id: sequence,
            sequence,
            project_revision: outcome.project.revision,
            saved_at_unix_ms: 0,
            byte_len: bytes.len() as u64,
            fnv1a_64_checksum: fnv1a_64(&bytes),
            relative_file_name,
        });
    }

    if valid_slots.is_empty() {
        return Ok(None);
    }

    let manifest = AutosaveManifest {
        manifest_version: AUTOSAVE_MANIFEST_VERSION_V1,
        project_key: RECOVERED_PROJECT_KEY_FALLBACK.to_owned(),
        project_name: latest_project_name,
        source_project_path: None,
        clean_shutdown: false,
        last_clean_revision: None,
        next_sequence: max_seq.saturating_add(1),
        slots: valid_slots,
    };

    Ok(Some((manifest, skipped_corrupt)))
}

pub fn detect_recovery_candidate(
    slot_dir: &Path,
    registry: &dyn NodeRegistry,
) -> Result<Option<RecoveryCandidate>, AutosaveError> {
    let (manifest, rebuilt_skipped) = match read_manifest_if_exists(slot_dir) {
        Ok(Some(manifest)) => (manifest, 0_usize),
        Ok(None) => match rebuild_autosave_manifest_from_disk(slot_dir, registry)? {
            Some(rebuilt) => rebuilt,
            None => return Ok(None),
        },
        Err(AutosaveError::Json(_) | AutosaveError::UnsupportedManifestVersion { .. }) => {
            match rebuild_autosave_manifest_from_disk(slot_dir, registry)? {
                Some(rebuilt) => rebuilt,
                None => return Ok(None),
            }
        }
        Err(err) => return Err(err),
    };

    if manifest.slots.is_empty() {
        return Ok(None);
    }

    let has_newer_slot = manifest.slots.iter().any(|slot| {
        manifest
            .last_clean_revision
            .is_none_or(|clean_rev| slot.project_revision > clean_rev)
    });
    if manifest.clean_shutdown && !has_newer_slot {
        return Ok(None);
    }

    let mut ordered_slots = manifest.slots.clone();
    ordered_slots.sort_by_key(|a| std::cmp::Reverse(a.sequence));

    let mut skipped_corrupt_slots = rebuilt_skipped;
    for slot in ordered_slots {
        if !is_safe_relative_file_name(&slot.relative_file_name) {
            skipped_corrupt_slots += 1;
            continue;
        }
        let slot_path = slot_dir.join(&slot.relative_file_name);
        if validate_slot_file(&slot_path, &slot, registry) {
            return Ok(Some(RecoveryCandidate {
                slot_id: slot.slot_id,
                sequence: slot.sequence,
                project_key: manifest.project_key,
                project_name: manifest.project_name,
                project_revision: slot.project_revision,
                saved_at_unix_ms: slot.saved_at_unix_ms,
                slot_path,
                skipped_corrupt_slots,
                slot,
            }));
        }
        skipped_corrupt_slots += 1;
    }

    Ok(None)
}

pub fn apply_recovery_action(
    slot_dir: &Path,
    action: RecoveryAction,
    registry: &dyn NodeRegistry,
) -> Result<RecoveryOutcome, AutosaveError> {
    match action {
        RecoveryAction::Recover => {
            let candidate = detect_recovery_candidate(slot_dir, registry)?
                .ok_or(AutosaveError::NoRecoveryCandidate)?;
            let outcome = load_file(&candidate.slot_path, registry)?;
            Ok(RecoveryOutcome::Recovered {
                outcome: Box::new(outcome),
                slot: candidate.slot,
            })
        }
        RecoveryAction::Discard => {
            let Some(mut manifest) = read_or_rebuild_manifest(slot_dir, registry)? else {
                return Ok(RecoveryOutcome::Discarded { removed_slots: 0 });
            };
            let removed_slots = clear_active_slots(slot_dir, &mut manifest);
            manifest.clean_shutdown = true;
            write_manifest_atomic(slot_dir, &manifest)?;
            Ok(RecoveryOutcome::Discarded { removed_slots })
        }
        RecoveryAction::KeepBackup => {
            let candidate = detect_recovery_candidate(slot_dir, registry)?
                .ok_or(AutosaveError::NoRecoveryCandidate)?;
            let slot_bytes =
                fs::read(&candidate.slot_path).map_err(|source| AutosaveError::Io {
                    path: candidate.slot_path.clone(),
                    source,
                })?;
            let backups_dir = slot_dir.join(BACKUPS_DIR_NAME);
            fs::create_dir_all(&backups_dir).map_err(|source| AutosaveError::Io {
                path: backups_dir.clone(),
                source,
            })?;
            let backup_file_name = format!(
                "backup-{:06}-rev{}.udaw.json",
                candidate.sequence,
                candidate.project_revision.get()
            );
            let backup_path = backups_dir.join(backup_file_name);
            write_bytes_atomic(&backup_path, &slot_bytes).map_err(|source| AutosaveError::Io {
                path: backup_path.clone(),
                source,
            })?;

            let mut manifest = read_or_rebuild_manifest(slot_dir, registry)?
                .ok_or(AutosaveError::NoRecoveryCandidate)?;
            let removed_slots = clear_active_slots(slot_dir, &mut manifest);
            manifest.clean_shutdown = true;
            manifest.last_clean_revision = Some(candidate.project_revision);
            write_manifest_atomic(slot_dir, &manifest)?;

            Ok(RecoveryOutcome::BackedUp {
                backup_path,
                removed_slots,
            })
        }
    }
}

fn read_or_rebuild_manifest(
    slot_dir: &Path,
    registry: &dyn NodeRegistry,
) -> Result<Option<AutosaveManifest>, AutosaveError> {
    match read_manifest_if_exists(slot_dir) {
        Ok(Some(manifest)) => Ok(Some(manifest)),
        Ok(None)
        | Err(AutosaveError::Json(_) | AutosaveError::UnsupportedManifestVersion { .. }) => {
            Ok(rebuild_autosave_manifest_from_disk(slot_dir, registry)?.map(|(m, _)| m))
        }
        Err(err) => Err(err),
    }
}

fn parse_autosave_slot_sequence(file_name: &str) -> Option<u64> {
    let rest = file_name.strip_prefix("slot-")?;
    let stem = rest.strip_suffix(".udaw.autosave.json")?;
    let (seq_part, rev_part) = stem.split_once("-rev")?;
    let _rev = rev_part.parse::<u64>().ok()?;
    seq_part.parse::<u64>().ok()
}

fn validate_project_key(project_key: &str) -> Result<(), AutosaveError> {
    let trimmed = project_key.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return Err(AutosaveError::InvalidProjectKey(format!(
            "project key '{project_key}' must be a non-empty single path segment"
        )));
    }
    Ok(())
}

fn is_safe_relative_file_name(name: &str) -> bool {
    let mut components = Path::new(name).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}

fn manifest_path(slot_dir: &Path) -> PathBuf {
    slot_dir.join(MANIFEST_FILE_NAME)
}

fn read_manifest_if_exists(slot_dir: &Path) -> Result<Option<AutosaveManifest>, AutosaveError> {
    let path = manifest_path(slot_dir);
    let content = match fs::read_to_string(&path) {
        Ok(content) => content,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(AutosaveError::Io { path, source }),
    };

    let raw_value: serde_json::Value = serde_json::from_str(&content)?;
    let root_obj = raw_value.as_object().ok_or_else(|| {
        serde_json::Error::io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "autosave manifest root must be a JSON object",
        ))
    })?;
    let version_val =
        root_obj
            .get("manifest_version")
            .ok_or(AutosaveError::UnsupportedManifestVersion {
                found: None,
                supported: AUTOSAVE_MANIFEST_VERSION_V1,
            })?;
    let parsed_version = version_val.as_u64().and_then(|v| u32::try_from(v).ok());
    if parsed_version != Some(AUTOSAVE_MANIFEST_VERSION_V1) {
        return Err(AutosaveError::UnsupportedManifestVersion {
            found: parsed_version,
            supported: AUTOSAVE_MANIFEST_VERSION_V1,
        });
    }

    let manifest: AutosaveManifest = serde_json::from_value(raw_value)?;
    Ok(Some(manifest))
}

fn write_manifest_atomic(
    slot_dir: &Path,
    manifest: &AutosaveManifest,
) -> Result<(), AutosaveError> {
    let mut json = serde_json::to_string_pretty(manifest)?;
    json.push('\n');
    let path = manifest_path(slot_dir);
    write_bytes_atomic(&path, json.as_bytes()).map_err(|source| AutosaveError::Io { path, source })
}

fn validate_slot_file(
    slot_path: &Path,
    slot: &AutosaveSlotEntry,
    registry: &dyn NodeRegistry,
) -> bool {
    let Ok(bytes) = fs::read(slot_path) else {
        return false;
    };
    if bytes.len() as u64 != slot.byte_len {
        return false;
    }
    if fnv1a_64(&bytes) != slot.fnv1a_64_checksum {
        return false;
    }
    let Ok(content) = std::str::from_utf8(&bytes) else {
        return false;
    };
    decode_json(content, registry).is_ok()
}

fn clear_active_slots(slot_dir: &Path, manifest: &mut AutosaveManifest) -> usize {
    let mut removed = 0_usize;
    for slot in manifest.slots.drain(..) {
        if is_safe_relative_file_name(&slot.relative_file_name) {
            let path = slot_dir.join(&slot.relative_file_name);
            if fs::remove_file(path).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}
