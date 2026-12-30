use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::Project;
use crate::persistence::{ProjectEnvelope, SCHEMA_VERSION_V1, write_bytes_atomic};
use crate::recovery_guard::{
    DEFAULT_MAX_COMPRESSED_FRAME_BYTES, DEFAULT_MAX_JSON_DEPTH, DEFAULT_MAX_MANIFEST_BYTES,
    check_json_bytes_depth, read_regular_file_bounded, read_sandboxed_frame_file,
    remove_sandboxed_frame_file, validate_frame_file_name,
};

use super::codec::{
    apply_json_delta, compute_json_delta, encode_canonical_envelope_bytes, encode_frame_bytes,
};
use super::verify::{rebuild_manifest_from_disk, verify_frame_bytes};
use super::{
    MANIFEST_FILE_NAME, SNAPSHOT_FORMAT_VERSION_V1, SnapshotFrameKind, SnapshotRecoveryError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetentionPolicy {
    pub max_bases: usize,
    pub max_deltas_per_base: usize,
}

impl Default for RetentionPolicy {
    fn default() -> Self {
        Self {
            max_bases: 4,
            max_deltas_per_base: 16,
        }
    }
}

impl RetentionPolicy {
    pub fn validate(&self) -> Result<(), SnapshotRecoveryError> {
        if self.max_bases == 0 {
            return Err(SnapshotRecoveryError::InvalidPolicy {
                reason: "max_bases must be >= 1".to_owned(),
            });
        }
        if self.max_deltas_per_base == 0 {
            return Err(SnapshotRecoveryError::InvalidPolicy {
                reason: "max_deltas_per_base must be >= 1".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestEntry {
    pub seq: u64,
    pub base_seq: u64,
    pub kind: SnapshotFrameKind,
    pub file_name: String,
    pub frame_sha256: String,
    pub parent_sha256: Option<String>,
    pub uncompressed_len: u64,
    pub compressed_len: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotManifest {
    pub format_version: u32,
    pub schema_version: u32,
    pub next_seq: u64,
    pub active_base_seq: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_key: Option<String>,
    #[serde(default)]
    pub clean_shutdown: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_saved_unix_ms: Option<u64>,
    pub entries: Vec<ManifestEntry>,
}

impl SnapshotManifest {
    pub fn empty() -> Self {
        Self {
            format_version: SNAPSHOT_FORMAT_VERSION_V1,
            schema_version: SCHEMA_VERSION_V1,
            next_seq: 1,
            active_base_seq: None,
            project_key: None,
            clean_shutdown: false,
            last_saved_unix_ms: None,
            entries: Vec::new(),
        }
    }
}

pub struct SnapshotJournal {
    dir: PathBuf,
    policy: RetentionPolicy,
    manifest: SnapshotManifest,
    last_canonical_value: Option<serde_json::Value>,
    last_frame_sha256: Option<String>,
}

impl SnapshotJournal {
    pub fn open(
        dir: impl Into<PathBuf>,
        policy: RetentionPolicy,
    ) -> Result<Self, SnapshotRecoveryError> {
        policy.validate()?;
        let dir = dir.into();
        fs::create_dir_all(&dir).map_err(|source| SnapshotRecoveryError::Io {
            path: dir.clone(),
            source,
        })?;
        let manifest_path = dir.join(MANIFEST_FILE_NAME);
        let manifest = if manifest_path.exists() {
            match read_manifest_file(&manifest_path) {
                Ok(existing) => existing,
                Err(_) => rebuild_manifest_from_disk(&dir)?.manifest,
            }
        } else {
            let rebuilt = rebuild_manifest_from_disk(&dir)?;
            if rebuilt.recovered_entries > 0 {
                rebuilt.manifest
            } else {
                SnapshotManifest::empty()
            }
        };

        Ok(Self {
            dir,
            policy,
            manifest,
            last_canonical_value: None,
            last_frame_sha256: None,
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn policy(&self) -> RetentionPolicy {
        self.policy
    }

    pub fn manifest(&self) -> &SnapshotManifest {
        &self.manifest
    }

    pub fn set_project_key(&mut self, project_key: impl Into<String>) {
        self.manifest.project_key = Some(project_key.into());
    }

    pub fn commit_project(
        &mut self,
        project: &Project,
    ) -> Result<ManifestEntry, SnapshotRecoveryError> {
        let envelope = ProjectEnvelope::v1(project.clone());
        self.commit_envelope_at(&envelope, None)
    }

    pub fn commit_project_at(
        &mut self,
        project: &Project,
        now_unix_ms: u64,
    ) -> Result<ManifestEntry, SnapshotRecoveryError> {
        let envelope = ProjectEnvelope::v1(project.clone());
        self.commit_envelope_at(&envelope, Some(now_unix_ms))
    }

    pub fn commit_envelope(
        &mut self,
        envelope: &ProjectEnvelope,
    ) -> Result<ManifestEntry, SnapshotRecoveryError> {
        self.commit_envelope_at(envelope, None)
    }

    pub fn commit_envelope_at(
        &mut self,
        envelope: &ProjectEnvelope,
        now_unix_ms: Option<u64>,
    ) -> Result<ManifestEntry, SnapshotRecoveryError> {
        let target_bytes = encode_canonical_envelope_bytes(envelope)?;
        let target_value: serde_json::Value = serde_json::from_slice(&target_bytes)?;

        if self.last_canonical_value.is_none()
            && let Some((val, sha)) = self.try_hydrate_active_tip()
        {
            self.last_canonical_value = Some(val);
            self.last_frame_sha256 = Some(sha);
        }

        let deltas_in_active_base = match self.manifest.active_base_seq {
            Some(base_seq) => self
                .manifest
                .entries
                .iter()
                .filter(|e| e.base_seq == base_seq && e.kind == SnapshotFrameKind::Delta)
                .count(),
            None => usize::MAX,
        };

        let should_emit_base = self.manifest.active_base_seq.is_none()
            || deltas_in_active_base >= self.policy.max_deltas_per_base
            || self.last_canonical_value.is_none()
            || self.last_frame_sha256.is_none();

        let seq = self.manifest.next_seq;
        let (base_seq, kind, parent_sha256, uncompressed_payload) = if should_emit_base {
            (seq, SnapshotFrameKind::Base, None, target_bytes)
        } else {
            let base_seq = self.manifest.active_base_seq.unwrap_or(seq);
            let prev_val = self
                .last_canonical_value
                .as_ref()
                .ok_or(SnapshotRecoveryError::NoHealthyCheckpoint)?;
            let ops = compute_json_delta(prev_val, &target_value);
            let delta_bytes = serde_json::to_vec(&ops)?;
            (
                base_seq,
                SnapshotFrameKind::Delta,
                self.last_frame_sha256.clone(),
                delta_bytes,
            )
        };

        let file_name = format_frame_file_name(seq, kind);
        let (frame_bytes, header, frame_sha256) = encode_frame_bytes(
            seq,
            base_seq,
            kind,
            parent_sha256.clone(),
            &uncompressed_payload,
        )?;
        let frame_path = self.dir.join(&file_name);
        write_bytes_atomic(&frame_path, &frame_bytes).map_err(|source| {
            SnapshotRecoveryError::Io {
                path: frame_path,
                source,
            }
        })?;

        let entry = ManifestEntry {
            seq,
            base_seq,
            kind,
            file_name,
            frame_sha256: frame_sha256.clone(),
            parent_sha256,
            uncompressed_len: header.uncompressed_len,
            compressed_len: header.compressed_len,
        };

        self.manifest.entries.push(entry.clone());
        self.manifest.next_seq = seq.saturating_add(1);
        self.manifest.clean_shutdown = false;
        if let Some(ts) = now_unix_ms {
            self.manifest.last_saved_unix_ms = Some(ts);
        }
        if kind == SnapshotFrameKind::Base {
            self.manifest.active_base_seq = Some(seq);
        }

        let pruned_files = self.prune_entries_in_memory();
        self.persist_manifest_atomic()?;

        for old_name in pruned_files {
            let _ = remove_sandboxed_frame_file(&self.dir, &old_name);
        }

        self.last_canonical_value = Some(target_value);
        self.last_frame_sha256 = Some(frame_sha256);

        Ok(entry)
    }

    pub fn mark_clean_shutdown(&mut self, now_unix_ms: u64) -> Result<(), SnapshotRecoveryError> {
        self.manifest.clean_shutdown = true;
        self.manifest.last_saved_unix_ms = Some(now_unix_ms);
        self.persist_manifest_atomic()
    }

    fn persist_manifest_atomic(&self) -> Result<(), SnapshotRecoveryError> {
        write_manifest_file(&self.dir, &self.manifest)
    }

    fn prune_entries_in_memory(&mut self) -> Vec<String> {
        let mut base_seqs: Vec<u64> = self
            .manifest
            .entries
            .iter()
            .filter(|e| e.kind == SnapshotFrameKind::Base)
            .map(|e| e.seq)
            .collect();
        base_seqs.sort_unstable();
        if base_seqs.len() <= self.policy.max_bases {
            return Vec::new();
        }
        let drop_count = base_seqs.len() - self.policy.max_bases;
        let dropped_bases: std::collections::BTreeSet<u64> =
            base_seqs.into_iter().take(drop_count).collect();
        let mut removed_files = Vec::new();
        self.manifest.entries.retain(|e| {
            if dropped_bases.contains(&e.base_seq) {
                removed_files.push(e.file_name.clone());
                false
            } else {
                true
            }
        });
        removed_files
    }

    fn try_hydrate_active_tip(&self) -> Option<(serde_json::Value, String)> {
        let active_base_seq = self.manifest.active_base_seq?;
        let mut chain: Vec<&ManifestEntry> = self
            .manifest
            .entries
            .iter()
            .filter(|e| e.base_seq == active_base_seq)
            .collect();
        chain.sort_by_key(|e| e.seq);
        let first = chain.first()?;
        if first.kind != SnapshotFrameKind::Base {
            return None;
        }
        let base_bytes = read_sandboxed_frame_file(
            &self.dir,
            &first.file_name,
            DEFAULT_MAX_COMPRESSED_FRAME_BYTES,
        )
        .ok()?;
        let base_frame = verify_frame_bytes(&base_bytes, Some(first.seq), None, None).ok()?;
        check_json_bytes_depth(&base_frame.uncompressed_payload, DEFAULT_MAX_JSON_DEPTH).ok()?;
        let mut value: serde_json::Value =
            serde_json::from_slice(&base_frame.uncompressed_payload).ok()?;
        let mut last_sha = base_frame.frame_sha256;

        for entry in chain.into_iter().skip(1) {
            let bytes = read_sandboxed_frame_file(
                &self.dir,
                &entry.file_name,
                DEFAULT_MAX_COMPRESSED_FRAME_BYTES,
            )
            .ok()?;
            let frame =
                verify_frame_bytes(&bytes, Some(entry.seq), Some(last_sha.as_str()), None).ok()?;
            check_json_bytes_depth(&frame.uncompressed_payload, DEFAULT_MAX_JSON_DEPTH).ok()?;
            let ops: Vec<super::codec::DeltaOp> =
                serde_json::from_slice(&frame.uncompressed_payload).ok()?;
            apply_json_delta(entry.seq, &mut value, &ops).ok()?;
            last_sha = frame.frame_sha256;
        }

        Some((value, last_sha))
    }
}

pub fn format_frame_file_name(seq: u64, kind: SnapshotFrameKind) -> String {
    let prefix = match kind {
        SnapshotFrameKind::Base => "base",
        SnapshotFrameKind::Delta => "delta",
    };
    format!("{prefix}_{seq:08}.udsnap")
}

pub fn write_manifest_file(
    dir: &Path,
    manifest: &SnapshotManifest,
) -> Result<(), SnapshotRecoveryError> {
    let mut bytes = serde_json::to_vec_pretty(manifest)?;
    bytes.push(b'\n');
    let manifest_path = dir.join(MANIFEST_FILE_NAME);
    write_bytes_atomic(&manifest_path, &bytes).map_err(|source| SnapshotRecoveryError::Io {
        path: manifest_path,
        source,
    })
}

pub fn read_manifest_file(path: &Path) -> Result<SnapshotManifest, SnapshotRecoveryError> {
    let bytes = read_regular_file_bounded(path, DEFAULT_MAX_MANIFEST_BYTES)?;
    check_json_bytes_depth(&bytes, DEFAULT_MAX_JSON_DEPTH)?;
    let manifest: SnapshotManifest = serde_json::from_slice(&bytes)?;
    if manifest.format_version != SNAPSHOT_FORMAT_VERSION_V1 {
        return Err(SnapshotRecoveryError::UnsupportedVersion {
            found: Some(manifest.format_version),
            supported: SNAPSHOT_FORMAT_VERSION_V1,
        });
    }
    if manifest.schema_version != SCHEMA_VERSION_V1 {
        return Err(SnapshotRecoveryError::UnsupportedVersion {
            found: Some(manifest.schema_version),
            supported: SCHEMA_VERSION_V1,
        });
    }
    for entry in &manifest.entries {
        validate_frame_file_name(&entry.file_name)?;
    }
    Ok(manifest)
}
