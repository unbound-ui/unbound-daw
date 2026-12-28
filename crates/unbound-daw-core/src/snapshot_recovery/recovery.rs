use std::fs;
use std::path::Path;

use crate::patch::NodeRegistry;
use crate::persistence::{LoadOutcome, write_bytes_atomic};

use super::codec::{DeltaOp, apply_json_delta};
use super::journal::{SnapshotManifest, read_manifest_file};
use super::verify::{
    ChainScanReport, FrameVerificationIssue, diagnose_checkpoint_chain, verify_frame_bytes,
    verify_project_envelope_json,
};
use super::{MANIFEST_FILE_NAME, SnapshotFrameKind, SnapshotRecoveryError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryReport {
    pub outcome: LoadOutcome,
    pub restored_seq: u64,
    pub base_seq: u64,
    pub replayed_deltas: usize,
    pub skipped_corrupt_frames: Vec<FrameVerificationIssue>,
    pub used_fallback: bool,
}

pub fn scan_healthy_checkpoints(dir: &Path) -> Result<ChainScanReport, SnapshotRecoveryError> {
    let manifest = read_manifest_file(&dir.join(MANIFEST_FILE_NAME))?;
    Ok(diagnose_checkpoint_chain(dir, &manifest))
}

pub fn recover_latest_healthy(
    dir: &Path,
    registry: &dyn NodeRegistry,
) -> Result<RecoveryReport, SnapshotRecoveryError> {
    let manifest = read_manifest_file(&dir.join(MANIFEST_FILE_NAME))?;
    let report = diagnose_checkpoint_chain(dir, &manifest);
    let target_seq = report
        .latest_healthy_seq
        .ok_or(SnapshotRecoveryError::NoHealthyCheckpoint)?;
    let used_fallback = !report.corrupt_issues.is_empty();
    reconstruct_at_seq(
        dir,
        &manifest,
        target_seq,
        report.corrupt_issues,
        used_fallback,
        registry,
    )
}

pub fn recover_to_checkpoint(
    dir: &Path,
    target_seq: u64,
    registry: &dyn NodeRegistry,
) -> Result<RecoveryReport, SnapshotRecoveryError> {
    let manifest = read_manifest_file(&dir.join(MANIFEST_FILE_NAME))?;
    let report = diagnose_checkpoint_chain(dir, &manifest);
    if !report
        .healthy_checkpoints
        .iter()
        .any(|c| c.seq == target_seq)
    {
        return Err(SnapshotRecoveryError::CheckpointNotFound { target_seq });
    }
    let used_fallback = report
        .first_corrupt_seq
        .is_some_and(|first| target_seq < first);
    reconstruct_at_seq(
        dir,
        &manifest,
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

    let base_path = dir.join(&first.file_name);
    let base_bytes = fs::read(&base_path).map_err(|source| SnapshotRecoveryError::Io {
        path: base_path,
        source,
    })?;
    let base_frame = verify_frame_bytes(&base_bytes, Some(first.seq), None, None)?;
    let mut state: serde_json::Value = serde_json::from_slice(&base_frame.uncompressed_payload)?;
    let mut last_sha = base_frame.frame_sha256;
    let mut replayed_deltas = 0usize;

    for entry in chain.into_iter().skip(1) {
        let delta_path = dir.join(&entry.file_name);
        let delta_bytes = fs::read(&delta_path).map_err(|source| SnapshotRecoveryError::Io {
            path: delta_path,
            source,
        })?;
        let frame = verify_frame_bytes(
            &delta_bytes,
            Some(entry.seq),
            Some(last_sha.as_str()),
            Some(entry.seq.saturating_sub(1)),
        )?;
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
