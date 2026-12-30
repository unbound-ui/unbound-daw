use std::path::Path;

use crate::patch::NodeRegistry;
use crate::persistence::{LoadOutcome, write_bytes_atomic};
use crate::recovery_guard::{
    DEFAULT_MAX_COMPRESSED_FRAME_BYTES, DEFAULT_MAX_JSON_DEPTH, check_json_bytes_depth,
    read_sandboxed_frame_file, validate_no_nul_bytes,
};

use super::codec::{DeltaOp, apply_json_delta};
use super::journal::{SnapshotManifest, write_manifest_file};
use super::verify::{
    ChainScanReport, FrameVerificationIssue, diagnose_checkpoint_chain, load_or_rebuild_manifest,
    verify_frame_bytes, verify_project_envelope_json,
};
use super::{SnapshotFrameKind, SnapshotRecoveryError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryReport {
    pub outcome: LoadOutcome,
    pub restored_seq: u64,
    pub base_seq: u64,
    pub replayed_deltas: usize,
    pub skipped_corrupt_frames: Vec<FrameVerificationIssue>,
    pub used_fallback: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfHealedRecoveryReport {
    pub recovery: RecoveryReport,
    pub manifest_rebuilt: bool,
    pub manifest_persisted: bool,
    pub manifest_error: Option<String>,
}

pub fn scan_healthy_checkpoints(dir: &Path) -> Result<ChainScanReport, SnapshotRecoveryError> {
    let rebuild = load_or_rebuild_manifest(dir)?;
    let mut report = diagnose_checkpoint_chain(dir, &rebuild.manifest);
    merge_corrupt_issues(&mut report, rebuild.skipped_corrupt_files);
    Ok(report)
}

pub fn recover_latest_healthy(
    dir: &Path,
    registry: &dyn NodeRegistry,
) -> Result<RecoveryReport, SnapshotRecoveryError> {
    let healed = recover_latest_healthy_with_self_heal(dir, false, registry)?;
    Ok(healed.recovery)
}

pub fn recover_latest_healthy_with_self_heal(
    dir: &Path,
    persist_rebuilt_manifest: bool,
    registry: &dyn NodeRegistry,
) -> Result<SelfHealedRecoveryReport, SnapshotRecoveryError> {
    let rebuild = load_or_rebuild_manifest(dir)?;
    let mut report = diagnose_checkpoint_chain(dir, &rebuild.manifest);
    merge_corrupt_issues(&mut report, rebuild.skipped_corrupt_files);
    let target_seq = report
        .latest_healthy_seq
        .ok_or(SnapshotRecoveryError::NoHealthyCheckpoint)?;
    let used_fallback = rebuild.rebuilt_from_disk || !report.corrupt_issues.is_empty();
    let recovery = reconstruct_at_seq(
        dir,
        &rebuild.manifest,
        target_seq,
        report.corrupt_issues,
        used_fallback,
        registry,
    )?;

    let mut manifest_persisted = false;
    if rebuild.rebuilt_from_disk && persist_rebuilt_manifest {
        write_manifest_file(dir, &rebuild.manifest)?;
        manifest_persisted = true;
    }

    Ok(SelfHealedRecoveryReport {
        recovery,
        manifest_rebuilt: rebuild.rebuilt_from_disk,
        manifest_persisted,
        manifest_error: rebuild.original_manifest_error,
    })
}

pub fn recover_to_checkpoint(
    dir: &Path,
    target_seq: u64,
    registry: &dyn NodeRegistry,
) -> Result<RecoveryReport, SnapshotRecoveryError> {
    let rebuild = load_or_rebuild_manifest(dir)?;
    let mut report = diagnose_checkpoint_chain(dir, &rebuild.manifest);
    merge_corrupt_issues(&mut report, rebuild.skipped_corrupt_files);
    if !report
        .healthy_checkpoints
        .iter()
        .any(|c| c.seq == target_seq)
    {
        return Err(SnapshotRecoveryError::CheckpointNotFound { target_seq });
    }
    let used_fallback = rebuild.rebuilt_from_disk
        || report
            .first_corrupt_seq
            .is_some_and(|first| target_seq < first);
    reconstruct_at_seq(
        dir,
        &rebuild.manifest,
        target_seq,
        report.corrupt_issues,
        used_fallback,
        registry,
    )
}

pub fn recover_and_commit_target(
    dir: &Path,
    target_seq: Option<u64>,
    target_project_path: &Path,
    registry: &dyn NodeRegistry,
) -> Result<RecoveryReport, SnapshotRecoveryError> {
    validate_no_nul_bytes(target_project_path)?;
    let recovery = match target_seq {
        Some(seq) => recover_to_checkpoint(dir, seq, registry)?,
        None => recover_latest_healthy(dir, registry)?,
    };
    let envelope = recovery.outcome.clone().into_envelope();
    let json = crate::persistence::encode_envelope_json(&envelope)?;
    write_bytes_atomic(target_project_path, json.as_bytes()).map_err(|source| {
        SnapshotRecoveryError::Io {
            path: target_project_path.to_path_buf(),
            source,
        }
    })?;
    Ok(recovery)
}

fn merge_corrupt_issues(report: &mut ChainScanReport, extra: Vec<FrameVerificationIssue>) {
    if extra.is_empty() {
        return;
    }
    for issue in extra {
        if report
            .first_corrupt_seq
            .is_none_or(|first| issue.seq < first)
        {
            report.first_corrupt_seq = Some(issue.seq);
        }
        if !report
            .corrupt_issues
            .iter()
            .any(|existing| existing.seq == issue.seq && existing.file_name == issue.file_name)
        {
            report.corrupt_issues.push(issue);
        }
    }
    report.corrupt_issues.sort_by_key(|issue| issue.seq);
}

fn reconstruct_at_seq(
    dir: &Path,
    manifest: &SnapshotManifest,
    target_seq: u64,
    skipped_corrupt_frames: Vec<FrameVerificationIssue>,
    used_fallback: bool,
    registry: &dyn NodeRegistry,
) -> Result<RecoveryReport, SnapshotRecoveryError> {
    let target_entry = manifest
        .entries
        .iter()
        .find(|e| e.seq == target_seq)
        .ok_or(SnapshotRecoveryError::CheckpointNotFound { target_seq })?;
    let base_seq = target_entry.base_seq;

    let mut chain: Vec<_> = manifest
        .entries
        .iter()
        .filter(|e| e.base_seq == base_seq && e.seq <= target_seq)
        .collect();
    chain.sort_by_key(|e| e.seq);

    let first = chain
        .first()
        .ok_or(SnapshotRecoveryError::NoHealthyCheckpoint)?;
    if first.kind != SnapshotFrameKind::Base {
        return Err(SnapshotRecoveryError::NoHealthyCheckpoint);
    }

    let base_bytes =
        read_sandboxed_frame_file(dir, &first.file_name, DEFAULT_MAX_COMPRESSED_FRAME_BYTES)?;
    let base_frame = verify_frame_bytes(&base_bytes, Some(first.seq), None, None)?;
    check_json_bytes_depth(&base_frame.uncompressed_payload, DEFAULT_MAX_JSON_DEPTH)?;
    let mut state: serde_json::Value = serde_json::from_slice(&base_frame.uncompressed_payload)?;
    let mut last_sha = base_frame.frame_sha256;
    let mut replayed_deltas = 0usize;

    for entry in chain.into_iter().skip(1) {
        let delta_bytes =
            read_sandboxed_frame_file(dir, &entry.file_name, DEFAULT_MAX_COMPRESSED_FRAME_BYTES)?;
        let frame = verify_frame_bytes(
            &delta_bytes,
            Some(entry.seq),
            Some(last_sha.as_str()),
            Some(entry.seq.saturating_sub(1)),
        )?;
        check_json_bytes_depth(&frame.uncompressed_payload, DEFAULT_MAX_JSON_DEPTH)?;
        let ops: Vec<DeltaOp> = serde_json::from_slice(&frame.uncompressed_payload)?;
        apply_json_delta(entry.seq, &mut state, &ops)?;
        last_sha = frame.frame_sha256;
        replayed_deltas += 1;
    }

    let raw_json = serde_json::to_vec(&state)?;
    let outcome = verify_project_envelope_json(&raw_json, registry)?;

    Ok(RecoveryReport {
        outcome,
        restored_seq: target_seq,
        base_seq,
        replayed_deltas,
        skipped_corrupt_frames,
        used_fallback,
    })
}
