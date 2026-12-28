use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::{ModelError, Project};
use crate::patch::NodeRegistry;

pub const SCHEMA_VERSION_V1: u32 = 1;

static TEMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectEnvelope {
    pub schema_version: u32,
    pub project: Project,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl ProjectEnvelope {
    pub fn v1(project: Project) -> Self {
        Self {
            schema_version: SCHEMA_VERSION_V1,
            project,
            extra_fields: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LoadWarning {
    UnknownField { path: String, key: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadOutcome {
    pub project: Project,
    pub envelope_extra_fields: BTreeMap<String, serde_json::Value>,
    pub warnings: Vec<LoadWarning>,
}

impl LoadOutcome {
    pub fn into_envelope(self) -> ProjectEnvelope {
        ProjectEnvelope {
            schema_version: SCHEMA_VERSION_V1,
            project: self.project,
            extra_fields: self.envelope_extra_fields,
        }
    }
}

#[derive(Debug, Error)]
pub enum PersistError {
    #[error("unsupported schema_version {found:?}; expected {supported}")]
    UnsupportedSchemaVersion { found: Option<u32>, supported: u32 },
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("failed to read project file '{}': {source}", path.display())]
    ReadFile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("atomic write to '{}' failed: {source}", target.display())]
    AtomicWrite {
        target: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

pub fn encode_json(project: &Project) -> Result<String, PersistError> {
    let envelope = ProjectEnvelope::v1(project.clone());
    encode_envelope_json(&envelope)
}

pub fn encode_envelope_json(envelope: &ProjectEnvelope) -> Result<String, PersistError> {
    if envelope.schema_version != SCHEMA_VERSION_V1 {
        return Err(PersistError::UnsupportedSchemaVersion {
            found: Some(envelope.schema_version),
            supported: SCHEMA_VERSION_V1,
        });
    }
    let mut json = serde_json::to_string_pretty(envelope)?;
    json.push('\n');
    Ok(json)
}

pub fn decode_json(input: &str, registry: &dyn NodeRegistry) -> Result<LoadOutcome, PersistError> {
    let raw_value: serde_json::Value = serde_json::from_str(input)?;
    let root_obj = raw_value.as_object().ok_or_else(|| {
        serde_json::Error::io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "project envelope root must be a JSON object",
        ))
    })?;

    let version_val =
        root_obj
            .get("schema_version")
            .ok_or(PersistError::UnsupportedSchemaVersion {
                found: None,
                supported: SCHEMA_VERSION_V1,
            })?;

    let parsed_version = version_val.as_u64().and_then(|v| u32::try_from(v).ok());
    if parsed_version != Some(SCHEMA_VERSION_V1) {
        return Err(PersistError::UnsupportedSchemaVersion {
            found: parsed_version,
            supported: SCHEMA_VERSION_V1,
        });
    }

    let envelope: ProjectEnvelope = serde_json::from_value(raw_value)?;
    envelope.project.validate(registry)?;

    let mut warnings = Vec::new();
    collect_unknown_fields("$", &envelope.extra_fields, &mut warnings);
    collect_unknown_fields("$.project", &envelope.project.extra_fields, &mut warnings);
    collect_unknown_fields(
        "$.project.id_allocator",
        &envelope.project.id_allocator.extra_fields,
        &mut warnings,
    );

    for (asset_id, asset) in &envelope.project.audio_assets {
        let asset_path = format!("$.project.audio_assets.{}", asset_id.get());
        collect_unknown_fields(&asset_path, &asset.extra_fields, &mut warnings);
    }

    for (bus_id, meta) in &envelope.project.group_bus_meta {
        let meta_path = format!("$.project.group_bus_meta.{}", bus_id.get());
        collect_unknown_fields(&meta_path, &meta.extra_fields, &mut warnings);
    }

    for (track_id, track) in &envelope.project.tracks {
        let track_path = format!("$.project.tracks.{}", track_id.get());
        collect_unknown_fields(&track_path, &track.extra_fields, &mut warnings);

        let patch_path = format!("{track_path}.patch");
        collect_unknown_fields(&patch_path, &track.patch.extra_fields, &mut warnings);

        for (node_id, node) in &track.patch.nodes {
            let node_path = format!("{patch_path}.nodes.{}", node_id.get());
            collect_unknown_fields(&node_path, &node.extra_fields, &mut warnings);
        }
        for (edge_id, edge) in &track.patch.edges {
            let edge_path = format!("{patch_path}.edges.{}", edge_id.get());
            collect_unknown_fields(&edge_path, &edge.extra_fields, &mut warnings);
        }
        for (clip_id, clip) in &track.clips {
            let clip_path = format!("{track_path}.clips.{}", clip_id.get());
            collect_unknown_fields(&clip_path, &clip.extra_fields, &mut warnings);

            for (note_id, note) in &clip.notes {
                let note_path = format!("{clip_path}.notes.{}", note_id.get());
                collect_unknown_fields(&note_path, &note.extra_fields, &mut warnings);
            }
        }
        for (audio_clip_id, audio_clip) in &track.audio_clips {
            let audio_clip_path = format!("{track_path}.audio_clips.{}", audio_clip_id.get());
            collect_unknown_fields(&audio_clip_path, &audio_clip.extra_fields, &mut warnings);
        }
    }

    warnings.sort();

    Ok(LoadOutcome {
        project: envelope.project,
        envelope_extra_fields: envelope.extra_fields,
        warnings,
    })
}

pub fn save_atomic(path: &Path, project: &Project) -> Result<(), PersistError> {
    let envelope = ProjectEnvelope::v1(project.clone());
    save_envelope_atomic(path, &envelope)
}

pub fn save_envelope_atomic(path: &Path, envelope: &ProjectEnvelope) -> Result<(), PersistError> {
    let payload = encode_envelope_json(envelope)?;
    write_bytes_atomic(path, payload.as_bytes()).map_err(|source| PersistError::AtomicWrite {
        target: path.to_path_buf(),
        source,
    })
}

pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("project.json");
    let pid = std::process::id();
    let seq = TEMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{file_name}.tmp.{pid}.{seq}"));

    let write_result = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(bytes)?;
        file.flush()?;
        file.sync_all()?;
        drop(file);
        replace_file_atomic(&tmp_path, path, parent, file_name, pid, seq)?;
        sync_file_write_handle(path)?;
        sync_parent_dir(parent)?;
        Ok(())
    })();

    if let Err(source) = write_result {
        let _ = fs::remove_file(&tmp_path);
        return Err(source);
    }

    Ok(())
}

pub fn sync_file_write_handle(path: &Path) -> std::io::Result<()> {
    let file = OpenOptions::new().write(true).open(path)?;
    file.sync_all()
}

pub fn load_file(path: &Path, registry: &dyn NodeRegistry) -> Result<LoadOutcome, PersistError> {
    let content = fs::read_to_string(path).map_err(|source| PersistError::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    decode_json(&content, registry)
}

fn collect_unknown_fields(
    path: &str,
    fields: &BTreeMap<String, serde_json::Value>,
    warnings: &mut Vec<LoadWarning>,
) {
    for key in fields.keys() {
        warnings.push(LoadWarning::UnknownField {
            path: path.to_owned(),
            key: key.clone(),
        });
    }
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
