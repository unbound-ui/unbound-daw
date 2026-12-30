use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::bus::apply_transaction_to_snapshot;
use crate::id::ProjectRevision;
use crate::model::Project;
use crate::patch::NodeRegistry;

use super::checkpoint::load_checkpoint_snapshot;
use super::error::WalError;
use super::lease::inspect_lease;
use super::record::{
    CheckpointMarkerPayload, WAL_FRAME_HEADER_BYTES, WalRecordFrame, WalRecordPayload,
    peek_lsn_if_valid_magic,
};
use super::segment::{discover_segments, remove_segment, truncate_segment};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalReplayReport {
    pub base_revision: ProjectRevision,
    pub replayed_lsn_range: Option<(u64, u64)>,
    pub replayed_tx_count: usize,
    pub truncated_tail_bytes: u64,
    pub corrupt_tail_lsn: Option<u64>,
    pub clean_shutdown_detected: bool,
    pub lease_conflict: bool,
}

#[derive(Debug, Clone)]
pub struct WalReplayOutcome {
    pub project: Project,
    pub report: WalReplayReport,
    pub last_valid_lsn: u64,
    pub last_valid_crc32c: u32,
    pub latest_checkpoint_seq: u64,
}

#[derive(Debug, Clone)]
pub(crate) struct WalScanSummary {
    pub frames: Vec<WalRecordFrame>,
    pub last_valid_lsn: u64,
    pub last_valid_crc32c: u32,
    pub latest_checkpoint_seq: u64,
    pub truncated_tail_bytes: u64,
    pub corrupt_tail_lsn: Option<u64>,
    pub clean_shutdown_detected: bool,
    pub active_segment_seq: u64,
    pub active_segment_bytes: u64,
}

pub fn replay_wal(
    wal_dir: &Path,
    base_project: &Project,
    registry: &dyn NodeRegistry,
) -> Result<WalReplayOutcome, WalError> {
    replay_wal_with_options(wal_dir, base_project, registry, true)
}

pub fn inspect_wal_readonly(
    wal_dir: &Path,
    base_project: &Project,
    registry: &dyn NodeRegistry,
) -> Result<WalReplayOutcome, WalError> {
    replay_wal_with_options(wal_dir, base_project, registry, false)
}

fn replay_wal_with_options(
    wal_dir: &Path,
    base_project: &Project,
    registry: &dyn NodeRegistry,
    heal_corrupt_tail: bool,
) -> Result<WalReplayOutcome, WalError> {
    let lease_conflict = inspect_lease(wal_dir)?.is_some();
    let scan = scan_wal_segments(wal_dir, heal_corrupt_tail)?;

    let mut latest_checkpoint: Option<CheckpointMarkerPayload> = None;
    let mut parsed_records = Vec::with_capacity(scan.frames.len());
    for frame in &scan.frames {
        let payload = frame.decode_payload()?;
        if let WalRecordPayload::CheckpointMarker(ref marker) = payload {
            latest_checkpoint = Some(marker.clone());
        }
        parsed_records.push((frame.lsn, payload));
    }

    let (mut current_project, start_after_lsn) = if let Some(ref marker) = latest_checkpoint {
        let snapshot_path = wal_dir.join(&marker.snapshot_file);
        if snapshot_path.is_file() {
            let loaded = load_checkpoint_snapshot(
                wal_dir,
                &marker.snapshot_file,
                marker.snapshot_crc32c,
                registry,
            )?;
            (loaded, marker.last_included_lsn)
        } else {
            (base_project.clone(), 0)
        }
    } else {
        (base_project.clone(), 0)
    };

    let base_revision = current_project.revision;
    let mut first_replayed_lsn: Option<u64> = None;
    let mut last_replayed_lsn: Option<u64> = None;
    let mut replayed_tx_count = 0_usize;

    for (lsn, payload) in parsed_records {
        if lsn <= start_after_lsn {
            continue;
        }
        if let WalRecordPayload::TxCommit(tx_commit) = payload {
            if tx_commit.revision <= current_project.revision {
                continue;
            }
            let (mut next_project, _) =
                apply_transaction_to_snapshot(&current_project, &tx_commit.transaction, registry)
                    .map_err(|source| WalError::ReplayApplyFailed { lsn, source })?;
            next_project.revision = tx_commit.revision;
            current_project = next_project;
            if first_replayed_lsn.is_none() {
                first_replayed_lsn = Some(lsn);
            }
            last_replayed_lsn = Some(lsn);
            replayed_tx_count = replayed_tx_count.saturating_add(1);
        }
    }

    let replayed_lsn_range = match (first_replayed_lsn, last_replayed_lsn) {
        (Some(start), Some(end)) => Some((start, end)),
        _ => None,
    };

    let report = WalReplayReport {
        base_revision,
        replayed_lsn_range,
        replayed_tx_count,
        truncated_tail_bytes: scan.truncated_tail_bytes,
        corrupt_tail_lsn: scan.corrupt_tail_lsn,
        clean_shutdown_detected: scan.clean_shutdown_detected,
        lease_conflict,
    };

    Ok(WalReplayOutcome {
        project: current_project,
        report,
        last_valid_lsn: scan.last_valid_lsn,
        last_valid_crc32c: scan.last_valid_crc32c,
        latest_checkpoint_seq: scan.latest_checkpoint_seq,
    })
}

pub(crate) fn scan_wal_segments(
    wal_dir: &Path,
    heal_corrupt_tail: bool,
) -> Result<WalScanSummary, WalError> {
    let segments = discover_segments(wal_dir)?;
    let mut frames = Vec::new();
    let mut last_valid_lsn = 0_u64;
    let mut last_valid_crc32c = 0_u32;
    let mut latest_checkpoint_seq = 0_u64;
    let mut truncated_tail_bytes = 0_u64;
    let mut corrupt_tail_lsn: Option<u64> = None;
    let mut clean_shutdown_detected = false;
    let mut has_chain_anchor = false;
    let mut active_segment_seq = 1_u64;
    let mut active_segment_bytes = 0_u64;

    for (seg_idx, segment) in segments.iter().enumerate() {
        let bytes = fs::read(&segment.path).map_err(|source| WalError::Io {
            path: segment.path.clone(),
            source,
        })?;
        active_segment_seq = segment.segment_seq;

        let mut offset = 0_usize;
        let mut hit_corruption = false;

        while offset < bytes.len() {
            match WalRecordFrame::decode_at(&bytes, offset) {
                Ok((frame, next_offset)) => {
                    let chain_ok = if has_chain_anchor {
                        frame.lsn == last_valid_lsn.saturating_add(1)
                            && frame.prev_frame_crc32c == last_valid_crc32c
                    } else {
                        frame.lsn > 0
                    };
                    if !chain_ok {
                        hit_corruption = true;
                        let tail_drop = bytes.len().saturating_sub(offset) as u64;
                        truncated_tail_bytes = truncated_tail_bytes.saturating_add(tail_drop);
                        corrupt_tail_lsn = Some(frame.lsn);
                        break;
                    }
                    if frame.decode_payload().is_err() {
                        hit_corruption = true;
                        let tail_drop = bytes.len().saturating_sub(offset) as u64;
                        truncated_tail_bytes = truncated_tail_bytes.saturating_add(tail_drop);
                        corrupt_tail_lsn = Some(frame.lsn);
                        break;
                    }

                    has_chain_anchor = true;
                    last_valid_lsn = frame.lsn;
                    last_valid_crc32c = frame.frame_crc32c;
                    if frame.base_checkpoint_seq > latest_checkpoint_seq {
                        latest_checkpoint_seq = frame.base_checkpoint_seq;
                    }
                    clean_shutdown_detected = matches!(
                        frame.record_kind,
                        super::record::WalRecordKind::CleanShutdownMarker
                    );
                    frames.push(frame);
                    offset = next_offset;
                }
                Err(err) => {
                    hit_corruption = true;
                    let tail_drop = bytes.len().saturating_sub(offset) as u64;
                    truncated_tail_bytes = truncated_tail_bytes.saturating_add(tail_drop);
                    let guessed_lsn = extract_error_lsn(&err)
                        .or_else(|| peek_lsn_if_valid_magic(&bytes, offset))
                        .unwrap_or_else(|| last_valid_lsn.saturating_add(1));
                    corrupt_tail_lsn = Some(guessed_lsn);
                    break;
                }
            }
        }

        if hit_corruption {
            if heal_corrupt_tail {
                truncate_segment(&segment.path, offset as u64)?;
            }
            active_segment_bytes = offset as u64;
            for trailing in segments.iter().skip(seg_idx.saturating_add(1)) {
                truncated_tail_bytes = truncated_tail_bytes.saturating_add(trailing.size_bytes);
                if heal_corrupt_tail {
                    remove_segment(&trailing.path)?;
                }
            }
            break;
        }

        active_segment_bytes = bytes.len() as u64;
    }

    let _ = WAL_FRAME_HEADER_BYTES;

    Ok(WalScanSummary {
        frames,
        last_valid_lsn,
        last_valid_crc32c,
        latest_checkpoint_seq,
        truncated_tail_bytes,
        corrupt_tail_lsn,
        clean_shutdown_detected,
        active_segment_seq,
        active_segment_bytes,
    })
}

fn extract_error_lsn(err: &WalError) -> Option<u64> {
    match err {
        WalError::FramePayloadTruncated { lsn, .. }
        | WalError::FrameChecksumMismatch { lsn, .. }
        | WalError::ChainLinkMismatch { lsn, .. } => Some(*lsn),
        _ => None,
    }
}
