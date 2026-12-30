use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::bus::Transaction;
use crate::id::ProjectRevision;
use crate::model::Project;

use super::checkpoint::{
    CheckpointCompactionReport, reclaim_obsolete_files, write_checkpoint_snapshot,
};
use super::error::WalError;
use super::lease::{WalLeaseGuard, WalLeaseRecord};
use super::record::{
    CheckpointMarkerPayload, CleanShutdownPayload, WalRecordKind, encode_frame_into_buffers,
};
use super::replay::scan_wal_segments;
use super::segment::{segment_path, total_segment_bytes};

pub const DEFAULT_SEGMENT_MAX_BYTES: u64 = 4 * 1024 * 1024;
pub const DEFAULT_GROUP_COMMIT_MAX_DELAY_MS: u64 = 10;
pub const DEFAULT_CHECKPOINT_EVERY_TXS: u32 = 256;
pub const DEFAULT_MAX_WAL_TOTAL_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WalDirPolicy {
    PersistentOnly,
    AllowTempDirForTests,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalWriterConfig {
    pub wal_dir: PathBuf,
    pub segment_max_bytes: u64,
    pub group_commit_max_delay_ms: u64,
    pub checkpoint_every_txs: u32,
    pub max_wal_total_bytes: u64,
    pub dir_policy: WalDirPolicy,
}

impl WalWriterConfig {
    pub fn persistent(
        wal_dir: PathBuf,
        segment_max_bytes: u64,
        group_commit_max_delay_ms: u64,
        checkpoint_every_txs: u32,
        max_wal_total_bytes: u64,
    ) -> Self {
        Self {
            wal_dir,
            segment_max_bytes,
            group_commit_max_delay_ms,
            checkpoint_every_txs,
            max_wal_total_bytes,
            dir_policy: WalDirPolicy::PersistentOnly,
        }
    }

    pub fn validate(&self) -> Result<(), WalError> {
        if self.wal_dir.as_os_str().is_empty() {
            return Err(WalError::InvalidConfig {
                reason: "wal_dir must not be empty".to_owned(),
            });
        }
        if self.dir_policy == WalDirPolicy::PersistentOnly && is_inside_temp_dir(&self.wal_dir) {
            return Err(WalError::TempDirNotAllowed {
                path: self.wal_dir.clone(),
            });
        }
        if self.segment_max_bytes == 0 {
            return Err(WalError::InvalidConfig {
                reason: "segment_max_bytes must be greater than zero".to_owned(),
            });
        }
        if self.checkpoint_every_txs == 0 {
            return Err(WalError::InvalidConfig {
                reason: "checkpoint_every_txs must be greater than zero".to_owned(),
            });
        }
        if self.max_wal_total_bytes == 0 {
            return Err(WalError::InvalidConfig {
                reason: "max_wal_total_bytes must be greater than zero".to_owned(),
            });
        }
        if self.segment_max_bytes > self.max_wal_total_bytes {
            return Err(WalError::InvalidConfig {
                reason: "segment_max_bytes must not exceed max_wal_total_bytes".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalAppendReceipt {
    pub lsn: u64,
    pub revision: ProjectRevision,
    pub segment_seq: u64,
    pub frame_bytes: u64,
    pub frame_crc32c: u32,
    pub synced: bool,
    pub checkpoint_recommended: bool,
}

#[derive(Serialize)]
struct TxCommitPayloadRef<'a> {
    revision: ProjectRevision,
    transaction: &'a Transaction,
}

pub struct TxWalEngine {
    config: WalWriterConfig,
    lease: Option<WalLeaseGuard>,
    active_file: File,
    active_segment_seq: u64,
    active_segment_bytes: u64,
    total_wal_bytes: u64,
    last_lsn: u64,
    last_crc32c: u32,
    last_revision: ProjectRevision,
    base_checkpoint_seq: u64,
    txs_since_checkpoint: u32,
    last_sync_at: Instant,
    unsynced_frames: u32,
    payload_buf: Vec<u8>,
    frame_buf: Vec<u8>,
    closed: bool,
}

impl TxWalEngine {
    pub fn open(config: WalWriterConfig) -> Result<Self, WalError> {
        config.validate()?;
        fs::create_dir_all(&config.wal_dir).map_err(|source| WalError::Io {
            path: config.wal_dir.clone(),
            source,
        })?;
        let lease = WalLeaseGuard::acquire(&config.wal_dir, None)?;
        Self::finish_open(config, lease)
    }

    pub fn open_recovering_stale_lease(
        config: WalWriterConfig,
    ) -> Result<(Self, Option<WalLeaseRecord>), WalError> {
        config.validate()?;
        fs::create_dir_all(&config.wal_dir).map_err(|source| WalError::Io {
            path: config.wal_dir.clone(),
            source,
        })?;
        let (lease, prior) = WalLeaseGuard::take_over_stale(&config.wal_dir, None)?;
        let engine = Self::finish_open(config, lease)?;
        Ok((engine, prior))
    }

    fn finish_open(config: WalWriterConfig, lease: WalLeaseGuard) -> Result<Self, WalError> {
        let scan = scan_wal_segments(&config.wal_dir, true)?;
        let active_segment_seq = scan.active_segment_seq.max(1);
        let active_path = segment_path(&config.wal_dir, active_segment_seq);
        let active_file = open_segment_for_append(&active_path)?;
        let total_wal_bytes = total_segment_bytes(&config.wal_dir)?;

        Ok(Self {
            config,
            lease: Some(lease),
            active_file,
            active_segment_seq,
            active_segment_bytes: scan.active_segment_bytes,
            total_wal_bytes,
            last_lsn: scan.last_valid_lsn,
            last_crc32c: scan.last_valid_crc32c,
            last_revision: ProjectRevision::INITIAL,
            base_checkpoint_seq: scan.latest_checkpoint_seq,
            txs_since_checkpoint: 0,
            last_sync_at: Instant::now(),
            unsynced_frames: 0,
            payload_buf: Vec::with_capacity(4096),
            frame_buf: Vec::with_capacity(4096),
            closed: false,
        })
    }

    pub fn config(&self) -> &WalWriterConfig {
        &self.config
    }

    pub fn last_lsn(&self) -> u64 {
        self.last_lsn
    }

    pub fn last_crc32c(&self) -> u32 {
        self.last_crc32c
    }

    pub fn active_segment_seq(&self) -> u64 {
        self.active_segment_seq
    }

    pub fn total_wal_bytes(&self) -> u64 {
        self.total_wal_bytes
    }

    pub fn base_checkpoint_seq(&self) -> u64 {
        self.base_checkpoint_seq
    }

    pub fn txs_since_checkpoint(&self) -> u32 {
        self.txs_since_checkpoint
    }

    pub fn checkpoint_recommended(&self) -> bool {
        self.txs_since_checkpoint >= self.config.checkpoint_every_txs
            || self.total_wal_bytes >= self.config.max_wal_total_bytes
    }

    pub fn append_transaction(
        &mut self,
        tx: &Transaction,
        revision: ProjectRevision,
    ) -> Result<WalAppendReceipt, WalError> {
        if self.closed {
            return Err(WalError::EngineClosed);
        }

        let next_lsn = self.last_lsn.saturating_add(1);
        self.payload_buf.clear();
        let payload_ref = TxCommitPayloadRef {
            revision,
            transaction: tx,
        };
        serde_json::to_writer(&mut self.payload_buf, &payload_ref)?;

        let frame_crc32c = encode_frame_into_buffers(
            next_lsn,
            self.base_checkpoint_seq,
            self.last_crc32c,
            WalRecordKind::TxCommit,
            &self.payload_buf,
            &mut self.frame_buf,
        )?;

        let frame_bytes = self.frame_buf.len() as u64;
        if self.active_segment_bytes > 0
            && self.active_segment_bytes.saturating_add(frame_bytes) > self.config.segment_max_bytes
        {
            self.rotate_segment()?;
        }

        let active_path = segment_path(&self.config.wal_dir, self.active_segment_seq);
        self.active_file
            .write_all(&self.frame_buf)
            .map_err(|source| WalError::Io {
                path: active_path.clone(),
                source,
            })?;

        self.active_segment_bytes = self.active_segment_bytes.saturating_add(frame_bytes);
        self.total_wal_bytes = self.total_wal_bytes.saturating_add(frame_bytes);
        self.last_lsn = next_lsn;
        self.last_crc32c = frame_crc32c;
        self.last_revision = revision;
        self.txs_since_checkpoint = self.txs_since_checkpoint.saturating_add(1);
        self.unsynced_frames = self.unsynced_frames.saturating_add(1);

        let should_sync = self.config.group_commit_max_delay_ms == 0
            || self.last_sync_at.elapsed()
                >= Duration::from_millis(self.config.group_commit_max_delay_ms);
        let synced = if should_sync {
            self.active_file
                .sync_data()
                .map_err(|source| WalError::Io {
                    path: active_path,
                    source,
                })?;
            self.last_sync_at = Instant::now();
            self.unsynced_frames = 0;
            true
        } else {
            false
        };

        Ok(WalAppendReceipt {
            lsn: next_lsn,
            revision,
            segment_seq: self.active_segment_seq,
            frame_bytes,
            frame_crc32c,
            synced,
            checkpoint_recommended: self.checkpoint_recommended(),
        })
    }

    pub fn flush_and_sync(&mut self) -> Result<(), WalError> {
        if self.closed {
            return Err(WalError::EngineClosed);
        }
        let active_path = segment_path(&self.config.wal_dir, self.active_segment_seq);
        self.active_file.sync_all().map_err(|source| WalError::Io {
            path: active_path,
            source,
        })?;
        self.last_sync_at = Instant::now();
        self.unsynced_frames = 0;
        Ok(())
    }

    pub fn maybe_auto_checkpoint(
        &mut self,
        project: &Project,
    ) -> Result<Option<CheckpointCompactionReport>, WalError> {
        if !self.checkpoint_recommended() {
            return Ok(None);
        }
        self.compact_checkpoint(project).map(Some)
    }

    pub fn compact_checkpoint(
        &mut self,
        project: &Project,
    ) -> Result<CheckpointCompactionReport, WalError> {
        if self.closed {
            return Err(WalError::EngineClosed);
        }

        let next_checkpoint_seq = self.base_checkpoint_seq.saturating_add(1);
        let last_included_lsn = self.last_lsn;
        let (snapshot_file, snapshot_crc32c, _) =
            write_checkpoint_snapshot(&self.config.wal_dir, next_checkpoint_seq, project)?;

        self.rotate_segment()?;

        let marker_lsn = self.last_lsn.saturating_add(1);
        let marker = CheckpointMarkerPayload {
            checkpoint_seq: next_checkpoint_seq,
            base_revision: project.revision,
            last_included_lsn,
            snapshot_file,
            snapshot_crc32c,
        };
        self.payload_buf.clear();
        serde_json::to_writer(&mut self.payload_buf, &marker)?;

        let frame_crc32c = encode_frame_into_buffers(
            marker_lsn,
            next_checkpoint_seq,
            self.last_crc32c,
            WalRecordKind::CheckpointMarker,
            &self.payload_buf,
            &mut self.frame_buf,
        )?;
        let frame_bytes = self.frame_buf.len() as u64;
        let active_path = segment_path(&self.config.wal_dir, self.active_segment_seq);
        self.active_file
            .write_all(&self.frame_buf)
            .map_err(|source| WalError::Io {
                path: active_path.clone(),
                source,
            })?;
        self.active_file.sync_all().map_err(|source| WalError::Io {
            path: active_path,
            source,
        })?;

        self.active_segment_bytes = self.active_segment_bytes.saturating_add(frame_bytes);
        self.last_lsn = marker_lsn;
        self.last_crc32c = frame_crc32c;
        self.last_revision = project.revision;
        self.base_checkpoint_seq = next_checkpoint_seq;
        self.txs_since_checkpoint = 0;
        self.last_sync_at = Instant::now();
        self.unsynced_frames = 0;

        let (reclaimed_segments, reclaimed_bytes, reclaimed_checkpoints, remaining_wal_bytes) =
            reclaim_obsolete_files(
                &self.config.wal_dir,
                self.active_segment_seq,
                self.base_checkpoint_seq,
            )?;

        self.total_wal_bytes = remaining_wal_bytes;
        if remaining_wal_bytes > self.config.max_wal_total_bytes {
            return Err(WalError::BudgetExceeded {
                current_bytes: remaining_wal_bytes,
                max_bytes: self.config.max_wal_total_bytes,
            });
        }

        Ok(CheckpointCompactionReport {
            checkpoint_seq: next_checkpoint_seq,
            last_included_lsn,
            reclaimed_segments,
            reclaimed_bytes,
            reclaimed_checkpoints,
            remaining_wal_bytes,
        })
    }

    pub fn clean_shutdown(mut self) -> Result<WalAppendReceipt, WalError> {
        if self.closed {
            return Err(WalError::EngineClosed);
        }

        let shutdown_lsn = self.last_lsn.saturating_add(1);
        let payload = CleanShutdownPayload {
            final_revision: self.last_revision,
            final_lsn: self.last_lsn,
            checkpoint_seq: self.base_checkpoint_seq,
        };
        self.payload_buf.clear();
        serde_json::to_writer(&mut self.payload_buf, &payload)?;

        let frame_crc32c = encode_frame_into_buffers(
            shutdown_lsn,
            self.base_checkpoint_seq,
            self.last_crc32c,
            WalRecordKind::CleanShutdownMarker,
            &self.payload_buf,
            &mut self.frame_buf,
        )?;
        let frame_bytes = self.frame_buf.len() as u64;
        let active_path = segment_path(&self.config.wal_dir, self.active_segment_seq);
        self.active_file
            .write_all(&self.frame_buf)
            .map_err(|source| WalError::Io {
                path: active_path.clone(),
                source,
            })?;
        self.active_file.sync_all().map_err(|source| WalError::Io {
            path: active_path,
            source,
        })?;

        self.active_segment_bytes = self.active_segment_bytes.saturating_add(frame_bytes);
        self.total_wal_bytes = self.total_wal_bytes.saturating_add(frame_bytes);
        self.last_lsn = shutdown_lsn;
        self.last_crc32c = frame_crc32c;
        self.unsynced_frames = 0;
        self.closed = true;

        if let Some(lease) = self.lease.take() {
            lease.release()?;
        }

        Ok(WalAppendReceipt {
            lsn: shutdown_lsn,
            revision: self.last_revision,
            segment_seq: self.active_segment_seq,
            frame_bytes,
            frame_crc32c,
            synced: true,
            checkpoint_recommended: false,
        })
    }

    pub fn simulate_crash(mut self) {
        if let Some(ref mut lease) = self.lease {
            lease.abandon_for_crash_simulation();
        }
        self.closed = true;
    }

    fn rotate_segment(&mut self) -> Result<(), WalError> {
        let current_path = segment_path(&self.config.wal_dir, self.active_segment_seq);
        self.active_file.sync_all().map_err(|source| WalError::Io {
            path: current_path,
            source,
        })?;
        self.last_sync_at = Instant::now();
        self.unsynced_frames = 0;

        let next_seq = self.active_segment_seq.saturating_add(1);
        let next_path = segment_path(&self.config.wal_dir, next_seq);
        let next_file = open_segment_for_append(&next_path)?;
        self.active_file = next_file;
        self.active_segment_seq = next_seq;
        self.active_segment_bytes = 0;
        Ok(())
    }
}

fn open_segment_for_append(path: &Path) -> Result<File, WalError> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|source| WalError::Io {
            path: path.to_path_buf(),
            source,
        })
}

pub fn is_inside_temp_dir(path: &Path) -> bool {
    let raw_temp = std::env::temp_dir();
    if path.starts_with(&raw_temp) {
        return true;
    }
    let resolved_temp = fs::canonicalize(&raw_temp).unwrap_or(raw_temp);
    let resolved_path = normalize_path_via_existing_ancestor(path);
    resolved_path.starts_with(&resolved_temp)
}

fn normalize_path_via_existing_ancestor(path: &Path) -> PathBuf {
    let mut suffix_parts = Vec::new();
    let mut cursor = path;
    loop {
        if cursor.exists() {
            let mut base = fs::canonicalize(cursor).unwrap_or_else(|_| cursor.to_path_buf());
            for part in suffix_parts.into_iter().rev() {
                base.push(part);
            }
            return base;
        }
        match (cursor.parent(), cursor.file_name()) {
            (Some(parent), Some(name)) => {
                suffix_parts.push(name.to_os_string());
                cursor = parent;
            }
            _ => return path.to_path_buf(),
        }
    }
}
