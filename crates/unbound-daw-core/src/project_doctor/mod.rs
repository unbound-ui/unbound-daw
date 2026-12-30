mod l1_container;
mod l2_integrity;
mod l3_sanitize;
mod quarantine;
mod types;

use std::fs;
use std::path::Path;

use crate::bundle::sha256_hex;
use crate::model::Project;
use crate::patch::NodeRegistry;
use crate::persistence::{ProjectEnvelope, decode_json, encode_envelope_json, write_bytes_atomic};

pub use quarantine::quarantine_corrupt_file;
pub use types::{
    BYPASS_PLACEHOLDER_METADATA_KEY, BYPASS_PLACEHOLDER_NODE_KIND, DiagnosticFinding,
    DiagnosticLevel, DiagnosticSeverity, FaultCode, FileRepairOutput, ProjectDoctorError,
    ProjectRepairReport, QUARANTINE_DIR_NAME, QuarantineRecord, RepairAction, RepairOptions,
    RepairOutput, SalvageCounts, SalvageStats, bypass_placeholder_node_spec,
    register_bypass_placeholder,
};

pub fn diagnose_project_bytes(
    bytes: &[u8],
    registry: &dyn NodeRegistry,
    options: &RepairOptions,
) -> Result<ProjectRepairReport, ProjectDoctorError> {
    let output = repair_project_bytes(bytes, registry, options)?;
    Ok(output.report)
}

pub fn repair_project_bytes(
    bytes: &[u8],
    registry: &dyn NodeRegistry,
    options: &RepairOptions,
) -> Result<RepairOutput, ProjectDoctorError> {
    let original_sha256 = sha256_hex(bytes);

    if let Ok(text) = std::str::from_utf8(bytes)
        && !text.starts_with('\u{FEFF}')
        && let Ok(outcome) = decode_json(text, registry)
    {
        let stats = compute_project_stats(&outcome.project, &outcome.project);
        let envelope = outcome.into_envelope();
        let encoded = encode_envelope_json(&envelope)?;
        let repaired_sha256 = sha256_hex(encoded.as_bytes());
        return Ok(RepairOutput {
            project: envelope.project,
            repaired_json: encoded,
            report: ProjectRepairReport {
                original_sha256,
                repaired_sha256: Some(repaired_sha256),
                was_corrupted: false,
                repaired: false,
                findings: Vec::new(),
                stats,
                quarantine: None,
            },
        });
    }

    let mut l1 = l1_container::repair_l1_bytes(bytes)?;
    let raw_inventory = l3_sanitize::sanitize_project_json(&mut l1.value, &mut l1.findings);

    let mut envelope: ProjectEnvelope =
        serde_json::from_value(l1.value).map_err(|err| ProjectDoctorError::UnrecoverableJson {
            reason: format!("failed to deserialize sanitized envelope: {err}"),
        })?;

    l2_integrity::repair_project_integrity(
        &mut envelope.project,
        registry,
        options,
        &mut l1.findings,
    )?;

    envelope
        .project
        .validate(registry)
        .map_err(|err| ProjectDoctorError::ValidationFailed {
            reason: err.to_string(),
        })?;

    let repaired_json = encode_envelope_json(&envelope)?;
    let verified = decode_json(&repaired_json, registry).map_err(|err| {
        ProjectDoctorError::ValidationFailed {
            reason: format!("repaired JSON failed decode_json round-trip: {err}"),
        }
    })?;

    let repaired_sha256 = sha256_hex(repaired_json.as_bytes());
    let salvaged_counts = SalvageCounts {
        tracks: verified.project.tracks.len(),
        clips: count_clips(&verified.project),
        notes: count_notes(&verified.project),
        audio_clips: count_audio_clips(&verified.project),
    };
    let total_counts = SalvageCounts {
        tracks: raw_inventory.tracks_total.max(salvaged_counts.tracks),
        clips: raw_inventory.clips_total.max(salvaged_counts.clips),
        notes: raw_inventory.notes_total.max(salvaged_counts.notes),
        audio_clips: raw_inventory
            .audio_clips_total
            .max(salvaged_counts.audio_clips),
    };
    let stats = SalvageStats::from_counts(total_counts, salvaged_counts);

    let was_corrupted = !l1.findings.is_empty();
    Ok(RepairOutput {
        project: verified.project,
        repaired_json,
        report: ProjectRepairReport {
            original_sha256,
            repaired_sha256: Some(repaired_sha256),
            was_corrupted,
            repaired: was_corrupted,
            findings: l1.findings,
            stats,
            quarantine: None,
        },
    })
}

pub fn repair_project_file(
    project_path: &Path,
    registry: &dyn NodeRegistry,
    options: &RepairOptions,
) -> Result<FileRepairOutput, ProjectDoctorError> {
    let now_unix_ms = options
        .now_unix_ms
        .unwrap_or_else(quarantine::current_unix_ms);
    let quarantine = quarantine_corrupt_file(project_path, now_unix_ms)?;

    let raw_bytes = fs::read(project_path).map_err(|source| ProjectDoctorError::Io {
        path: project_path.to_path_buf(),
        source,
    })?;

    let mut repaired = repair_project_bytes(&raw_bytes, registry, options)?;
    repaired.report.quarantine = Some(quarantine.clone());

    if options.write_repaired_file {
        write_bytes_atomic(project_path, repaired.repaired_json.as_bytes()).map_err(|source| {
            ProjectDoctorError::Io {
                path: project_path.to_path_buf(),
                source,
            }
        })?;
    }

    Ok(FileRepairOutput {
        project: repaired.project,
        repaired_json: repaired.repaired_json,
        quarantine,
        report: repaired.report,
    })
}

fn compute_project_stats(original: &Project, repaired: &Project) -> SalvageStats {
    SalvageStats::from_counts(
        SalvageCounts {
            tracks: original.tracks.len(),
            clips: count_clips(original),
            notes: count_notes(original),
            audio_clips: count_audio_clips(original),
        },
        SalvageCounts {
            tracks: repaired.tracks.len(),
            clips: count_clips(repaired),
            notes: count_notes(repaired),
            audio_clips: count_audio_clips(repaired),
        },
    )
}

fn count_clips(project: &Project) -> usize {
    project.tracks.values().map(|t| t.clips.len()).sum()
}

fn count_notes(project: &Project) -> usize {
    project
        .tracks
        .values()
        .flat_map(|t| t.clips.values())
        .map(|c| c.notes.len())
        .sum()
}

fn count_audio_clips(project: &Project) -> usize {
    project.tracks.values().map(|t| t.audio_clips.len()).sum()
}
