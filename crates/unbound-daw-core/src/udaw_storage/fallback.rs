use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::atomic_io::{
    StdStorageIoOps, StorageIoOps, UdawStoragePolicy, save_pre_migration_backup_with_ops,
};
use super::container::{decode_container, is_udaw_container};
use super::error::{CandidateFailureRecord, CandidateSource, UdawStorageError};
use super::migration::{
    AppliedMigrationStep, DocumentAccessMode, ForwardVersionMode, MigrationRegistry,
};
use crate::model::Project;
use crate::patch::NodeRegistry;
use crate::persistence::{LoadWarning, ProjectEnvelope};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageFormatKind {
    UdawContainerV1,
    LegacyJsonV1,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FallbackLoadReport {
    pub used_source: CandidateSource,
    pub used_fallback: bool,
    pub format_kind: StorageFormatKind,
    pub original_schema_version: u32,
    pub final_schema_version: u32,
    pub applied_migrations: Vec<AppliedMigrationStep>,
    pub pre_migration_backup_path: Option<PathBuf>,
    pub failed_candidates: Vec<CandidateFailureRecord>,
    pub warnings: Vec<LoadWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackLoadOutcome {
    pub envelope: ProjectEnvelope,
    pub project: Project,
    pub access_mode: DocumentAccessMode,
    pub report: FallbackLoadReport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedProjectPayload {
    pub envelope: ProjectEnvelope,
    pub access_mode: DocumentAccessMode,
    pub format_kind: StorageFormatKind,
    pub original_schema_version: u32,
    pub applied_migrations: Vec<AppliedMigrationStep>,
    pub warnings: Vec<LoadWarning>,
}

pub fn decode_bytes_with_migration(
    bytes: &[u8],
    policy: UdawStoragePolicy,
    migration_registry: &MigrationRegistry,
    node_registry: &dyn NodeRegistry,
) -> Result<DecodedProjectPayload, UdawStorageError> {
    let total_len = bytes.len() as u64;
    if total_len > policy.max_read_bytes {
        return Err(UdawStorageError::PayloadTooLarge {
            actual: total_len,
            limit: policy.max_read_bytes,
        });
    }

    let (format_kind, payload_bytes) = if is_udaw_container(bytes) {
        let frame = decode_container(bytes, policy.max_read_bytes)?;
        (StorageFormatKind::UdawContainerV1, frame.payload)
    } else {
        (StorageFormatKind::LegacyJsonV1, bytes.to_vec())
    };

    let raw_value: serde_json::Value = serde_json::from_slice(&payload_bytes)?;
    let forward_mode = if policy.allow_forward_readonly {
        ForwardVersionMode::ReadOnlyDegraded
    } else {
        ForwardVersionMode::Reject
    };

    let migration_outcome = migration_registry.migrate_json_value(raw_value, forward_mode)?;
    let envelope: ProjectEnvelope = serde_json::from_value(migration_outcome.value)?;
    envelope.project.validate(node_registry)?;

    let warnings = collect_envelope_unknown_fields(&envelope);

    Ok(DecodedProjectPayload {
        envelope,
        access_mode: migration_outcome.access_mode,
        format_kind,
        original_schema_version: migration_outcome.original_schema_version,
        applied_migrations: migration_outcome.applied_steps,
        warnings,
    })
}

pub fn load_container_with_fallback(
    target: &Path,
    policy: UdawStoragePolicy,
    migration_registry: &MigrationRegistry,
    node_registry: &dyn NodeRegistry,
) -> Result<FallbackLoadOutcome, UdawStorageError> {
    let mut ops = StdStorageIoOps;
    let use_two_phase = cfg!(not(unix));
    load_container_with_fallback_ops(
        target,
        policy,
        migration_registry,
        node_registry,
        use_two_phase,
        &mut ops,
    )
}

pub fn load_container_with_fallback_ops<O: StorageIoOps>(
    target: &Path,
    policy: UdawStoragePolicy,
    migration_registry: &MigrationRegistry,
    node_registry: &dyn NodeRegistry,
    use_two_phase_replace: bool,
    ops: &mut O,
) -> Result<FallbackLoadOutcome, UdawStorageError> {
    let candidates = discover_candidate_sources(target, ops);
    let mut failed_candidates = Vec::new();

    for source in candidates {
        let candidate_path = source.path().to_path_buf();
        let file_len = match ops.file_len(&candidate_path) {
            Ok(len) => len,
            Err(err) => {
                failed_candidates.push(CandidateFailureRecord {
                    source,
                    reason: err.to_string(),
                });
                continue;
            }
        };
        if file_len > policy.max_read_bytes {
            failed_candidates.push(CandidateFailureRecord {
                source,
                reason: UdawStorageError::PayloadTooLarge {
                    actual: file_len,
                    limit: policy.max_read_bytes,
                }
                .to_string(),
            });
            continue;
        }

        let raw_bytes = match ops.read_file(&candidate_path) {
            Ok(bytes) => bytes,
            Err(err) => {
                failed_candidates.push(CandidateFailureRecord {
                    source,
                    reason: err.to_string(),
                });
                continue;
            }
        };

        match decode_bytes_with_migration(&raw_bytes, policy, migration_registry, node_registry) {
            Ok(decoded) => {
                let pre_migration_backup_path = if !decoded.applied_migrations.is_empty() {
                    Some(save_pre_migration_backup_with_ops(
                        target,
                        decoded.original_schema_version,
                        &raw_bytes,
                        policy,
                        use_two_phase_replace,
                        ops,
                    )?)
                } else {
                    None
                };

                let used_fallback = !matches!(source, CandidateSource::Primary { .. });
                let final_schema_version = decoded.envelope.schema_version;
                let project = decoded.envelope.project.clone();
                let report = FallbackLoadReport {
                    used_source: source,
                    used_fallback,
                    format_kind: decoded.format_kind,
                    original_schema_version: decoded.original_schema_version,
                    final_schema_version,
                    applied_migrations: decoded.applied_migrations,
                    pre_migration_backup_path,
                    failed_candidates,
                    warnings: decoded.warnings,
                };
                return Ok(FallbackLoadOutcome {
                    envelope: decoded.envelope,
                    project,
                    access_mode: decoded.access_mode,
                    report,
                });
            }
            Err(err) => {
                failed_candidates.push(CandidateFailureRecord {
                    source,
                    reason: err.to_string(),
                });
            }
        }
    }

    Err(UdawStorageError::AllCandidatesCorrupted {
        target: target.to_path_buf(),
        attempts: failed_candidates,
    })
}

pub fn discover_candidate_sources<O: StorageIoOps>(target: &Path, ops: &O) -> Vec<CandidateSource> {
    let mut candidates = Vec::new();
    candidates.push(CandidateSource::Primary {
        path: target.to_path_buf(),
    });

    let parent = match target.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let Some(file_name) = target.file_name().and_then(|name| name.to_str()) else {
        return candidates;
    };

    let Ok(entries) = ops.list_dir(parent) else {
        return candidates;
    };

    let bak_prefix = format!(".{file_name}.bak.");
    let mut orphan_backups = Vec::new();
    let mut rolling_backups = BTreeMap::<usize, PathBuf>::new();

    for entry_path in entries {
        if ops.is_dir(&entry_path) {
            continue;
        }
        let Some(name_str) = entry_path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(suffix) = name_str.strip_prefix(&bak_prefix) else {
            continue;
        };
        if let Ok(slot) = suffix.parse::<usize>()
            && slot >= 1
        {
            rolling_backups.insert(slot, entry_path);
        } else if suffix.contains('.') {
            orphan_backups.push(entry_path);
        }
    }

    orphan_backups.sort();
    orphan_backups.reverse();
    for path in orphan_backups {
        candidates.push(CandidateSource::OrphanBackup { path });
    }
    for (slot, path) in rolling_backups {
        candidates.push(CandidateSource::RollingBackup { slot, path });
    }

    candidates
}

fn collect_envelope_unknown_fields(envelope: &ProjectEnvelope) -> Vec<LoadWarning> {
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
    warnings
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
