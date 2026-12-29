use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::bundle::{
    BUNDLE_ASSETS_DIR, BUNDLE_MANIFEST_FILE, BUNDLE_PROJECT_FILE, BundledAssetEntry,
    ProjectBundleManifest, load_project_bundle, load_project_bundle_lenient, sha256_hex,
};
use crate::freeze::{FreezeAssetMeta, TrackFreezeState};
use crate::id::{AudioAssetId, TrackId};
use crate::model::Project;
use crate::patch::{NodeRegistry, NonEmptyString};
use crate::persistence::{
    LoadOutcome, ProjectEnvelope, load_file, save_envelope_atomic, write_bytes_atomic,
};
use crate::project_archive::error::ProjectArchiveError;
use crate::project_archive::metadata::{
    ProjectArchiveMetadata, load_project_archive_metadata, store_project_archive_metadata,
};

pub const ARCHIVE_FORMAT_VERSION_V2: u32 = 2;
pub const ARCHIVE_MANIFEST_FILE: &str = "archive_manifest.json";
pub const ARCHIVE_CONTENT_DIR: &str = BUNDLE_ASSETS_DIR;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveOptions {
    pub metadata: Option<ProjectArchiveMetadata>,
    pub write_legacy_v1_manifest: bool,
    pub archived_at_unix_secs: Option<u64>,
}

impl Default for ArchiveOptions {
    fn default() -> Self {
        Self {
            metadata: None,
            write_legacy_v1_manifest: true,
            archived_at_unix_secs: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentBlockEntry {
    pub sha256_hex: String,
    pub bundle_rel_path: String,
    pub byte_len: u64,
    pub content_fnv1a_64: u64,
    pub ref_count: usize,
    #[serde(default)]
    pub referencing_assets: Vec<AudioAssetId>,
    #[serde(default)]
    pub referencing_tracks: Vec<TrackId>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveAssetRecord {
    pub asset_id: AudioAssetId,
    pub original_name: NonEmptyString,
    pub original_relative_path: String,
    pub bundle_rel_path: String,
    pub content_sha256: String,
    pub byte_len: u64,
    pub content_fnv1a_64: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub frame_count: u64,
    pub duration_ms: u64,
    #[serde(default)]
    pub referencing_track_ids: Vec<TrackId>,
    #[serde(default)]
    pub referencing_track_names: Vec<String>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveManifestV2 {
    pub archive_version: u32,
    pub project_file: String,
    #[serde(default)]
    pub metadata: ProjectArchiveMetadata,
    #[serde(default)]
    pub content_blocks: BTreeMap<String, ContentBlockEntry>,
    #[serde(default)]
    pub assets: BTreeMap<AudioAssetId, ArchiveAssetRecord>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveSummary {
    pub archive_format_version: u32,
    pub total_asset_refs: usize,
    pub unique_content_blocks: usize,
    pub deduplicated_refs: usize,
    pub total_logical_bytes: u64,
    pub total_stored_bytes: u64,
    pub saved_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MissingAssetReason {
    NotFound,
    ChecksumMismatch { actual_sha256: String },
    ManifestEntryMissing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingAssetDescriptor {
    pub asset_id: AudioAssetId,
    pub original_name: String,
    pub original_relative_path: String,
    pub expected_bundle_rel_path: String,
    pub expected_sha256: String,
    pub expected_byte_len: u64,
    pub expected_sample_rate_hz: u32,
    pub expected_channels: u16,
    pub expected_frame_count: u64,
    pub expected_duration_ms: u64,
    pub referencing_track_ids: Vec<TrackId>,
    pub referencing_track_names: Vec<String>,
    pub reason: MissingAssetReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArchiveSourceFormat {
    ArchiveV2,
    LegacyBundleV1,
    SingleProjectJson,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveLoadResult {
    pub source_format: ArchiveSourceFormat,
    pub outcome: LoadOutcome,
    pub metadata: ProjectArchiveMetadata,
    pub manifest_v2: Option<ArchiveManifestV2>,
    pub legacy_manifest_v1: Option<ProjectBundleManifest>,
    pub summary: ArchiveSummary,
    pub assets: BTreeMap<AudioAssetId, Vec<u8>>,
    pub missing_assets: Vec<MissingAssetDescriptor>,
}

pub fn compute_duration_ms(frame_count: u64, sample_rate_hz: u32) -> u64 {
    if sample_rate_hz == 0 {
        return 0;
    }
    frame_count
        .saturating_mul(1_000)
        .checked_div(u64::from(sample_rate_hz))
        .unwrap_or(0)
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(crate) fn collect_asset_track_refs(
    project: &Project,
) -> BTreeMap<AudioAssetId, (Vec<TrackId>, Vec<String>)> {
    let mut map: BTreeMap<AudioAssetId, BTreeSet<TrackId>> = BTreeMap::new();
    for (&track_id, track) in &project.tracks {
        for clip in track.audio_clips.values() {
            map.entry(clip.asset_id).or_default().insert(track_id);
        }
        if let Some(meta) = track.freeze_state.meta() {
            map.entry(meta.asset_id).or_default().insert(track_id);
        }
    }
    let mut out = BTreeMap::new();
    for (asset_id, track_ids) in map {
        let ids: Vec<TrackId> = track_ids.into_iter().collect();
        let names: Vec<String> = ids
            .iter()
            .filter_map(|tid| project.tracks.get(tid).map(|t| t.name.as_str().to_owned()))
            .collect();
        out.insert(asset_id, (ids, names));
    }
    out
}

fn verify_frozen_assets_before_archive(
    project: &Project,
    assets: &BTreeMap<AudioAssetId, Vec<u8>>,
) -> Result<(), ProjectArchiveError> {
    for track in project.tracks.values() {
        let Some(meta) = track.freeze_state.meta() else {
            continue;
        };
        if !project.audio_assets.contains_key(&meta.asset_id) {
            return Err(ProjectArchiveError::MissingInputAsset(meta.asset_id));
        }
        let raw = assets
            .get(&meta.asset_id)
            .ok_or(ProjectArchiveError::MissingInputAsset(meta.asset_id))?;
        let actual_sha256 = sha256_hex(raw);
        if !FreezeAssetMeta::is_valid_sha256_hex(&meta.sha256_hex)
            || actual_sha256 != meta.sha256_hex
        {
            return Err(ProjectArchiveError::AssetChecksumMismatch {
                asset_id: meta.asset_id,
                expected_path: format!("{ARCHIVE_CONTENT_DIR}/{}.wav", meta.sha256_hex),
                expected_sha256: meta.sha256_hex.clone(),
                actual_sha256,
            });
        }
    }
    Ok(())
}

pub fn collect_all_and_save_archive(
    path: &Path,
    project: &Project,
    assets: &BTreeMap<AudioAssetId, Vec<u8>>,
    options: &ArchiveOptions,
) -> Result<(ArchiveManifestV2, ArchiveSummary), ProjectArchiveError> {
    verify_frozen_assets_before_archive(project, assets)?;
    for &asset_id in project.audio_assets.keys() {
        if !assets.contains_key(&asset_id) {
            return Err(ProjectArchiveError::MissingInputAsset(asset_id));
        }
    }

    let assets_dir = path.join(ARCHIVE_CONTENT_DIR);
    fs::create_dir_all(&assets_dir).map_err(|source| ProjectArchiveError::Io {
        path: assets_dir.clone(),
        source,
    })?;

    let mut archived_project = project.clone();
    let mut metadata = match &options.metadata {
        Some(explicit) => explicit.normalized(),
        None => load_project_archive_metadata(project)?,
    };
    if metadata.title.is_empty() {
        metadata.title = archived_project.name.as_str().to_owned();
    }
    metadata.archived_at_unix_secs = Some(
        options
            .archived_at_unix_secs
            .unwrap_or_else(current_unix_secs),
    );
    store_project_archive_metadata(&mut archived_project, &metadata)?;

    let track_refs = collect_asset_track_refs(&archived_project);
    let mut content_blocks: BTreeMap<String, ContentBlockEntry> = BTreeMap::new();
    let mut asset_records: BTreeMap<AudioAssetId, ArchiveAssetRecord> = BTreeMap::new();
    let mut v1_entries: BTreeMap<AudioAssetId, BundledAssetEntry> = BTreeMap::new();
    let mut written_hashes: BTreeSet<String> = BTreeSet::new();
    let mut total_logical_bytes: u64 = 0;

    for (&asset_id, asset_ref) in &project.audio_assets {
        let raw_bytes = assets
            .get(&asset_id)
            .ok_or(ProjectArchiveError::MissingInputAsset(asset_id))?;
        let hash = sha256_hex(raw_bytes);
        let rel_path = format!("{ARCHIVE_CONTENT_DIR}/{hash}.wav");
        let target_path = path.join(&rel_path);
        let byte_len = raw_bytes.len() as u64;
        let content_fnv = fnv1a_64(raw_bytes);
        total_logical_bytes = total_logical_bytes.saturating_add(byte_len);

        if written_hashes.insert(hash.clone()) {
            let needs_write = match fs::metadata(&target_path) {
                Ok(meta) if meta.is_file() && meta.len() == byte_len => {
                    match fs::read(&target_path) {
                        Ok(existing) => sha256_hex(&existing) != hash,
                        Err(_) => true,
                    }
                }
                _ => true,
            };
            if needs_write {
                write_bytes_atomic(&target_path, raw_bytes).map_err(|source| {
                    ProjectArchiveError::Io {
                        path: target_path.clone(),
                        source,
                    }
                })?;
            }
        }

        let (ref_track_ids, ref_track_names) = track_refs
            .get(&asset_id)
            .cloned()
            .unwrap_or_else(|| (Vec::new(), Vec::new()));

        let block = content_blocks
            .entry(hash.clone())
            .or_insert_with(|| ContentBlockEntry {
                sha256_hex: hash.clone(),
                bundle_rel_path: rel_path.clone(),
                byte_len,
                content_fnv1a_64: content_fnv,
                ref_count: 0,
                referencing_assets: Vec::new(),
                referencing_tracks: Vec::new(),
                extra_fields: BTreeMap::new(),
            });
        block.ref_count = block.ref_count.saturating_add(1);
        block.referencing_assets.push(asset_id);
        for &tid in &ref_track_ids {
            if !block.referencing_tracks.contains(&tid) {
                block.referencing_tracks.push(tid);
            }
        }

        if let Some(proj_asset) = archived_project.audio_assets.get_mut(&asset_id) {
            proj_asset.relative_path = rel_path.clone();
            proj_asset.content_fnv1a_64 = content_fnv;
        }

        let duration_ms = compute_duration_ms(asset_ref.frame_count, asset_ref.sample_rate_hz);
        asset_records.insert(
            asset_id,
            ArchiveAssetRecord {
                asset_id,
                original_name: asset_ref.name.clone(),
                original_relative_path: asset_ref.relative_path.clone(),
                bundle_rel_path: rel_path.clone(),
                content_sha256: hash.clone(),
                byte_len,
                content_fnv1a_64: content_fnv,
                sample_rate_hz: asset_ref.sample_rate_hz,
                channels: asset_ref.channels,
                frame_count: asset_ref.frame_count,
                duration_ms,
                referencing_track_ids: ref_track_ids,
                referencing_track_names: ref_track_names,
                extra_fields: BTreeMap::new(),
            },
        );

        v1_entries.insert(
            asset_id,
            BundledAssetEntry {
                asset_id,
                original_name: asset_ref.name.clone(),
                bundle_rel_path: rel_path,
                sha256_hex: hash,
                byte_len,
                content_fnv1a_64: content_fnv,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    for block in content_blocks.values_mut() {
        block.referencing_tracks.sort();
    }

    let project_path = path.join(BUNDLE_PROJECT_FILE);
    let envelope = ProjectEnvelope::v1(archived_project);
    save_envelope_atomic(&project_path, &envelope)?;

    let total_stored_bytes: u64 = content_blocks
        .values()
        .fold(0_u64, |acc, b| acc.saturating_add(b.byte_len));
    let total_asset_refs = asset_records.len();
    let unique_content_blocks = content_blocks.len();
    let summary = ArchiveSummary {
        archive_format_version: ARCHIVE_FORMAT_VERSION_V2,
        total_asset_refs,
        unique_content_blocks,
        deduplicated_refs: total_asset_refs.saturating_sub(unique_content_blocks),
        total_logical_bytes,
        total_stored_bytes,
        saved_bytes: total_logical_bytes.saturating_sub(total_stored_bytes),
    };

    let manifest_v2 = ArchiveManifestV2 {
        archive_version: ARCHIVE_FORMAT_VERSION_V2,
        project_file: BUNDLE_PROJECT_FILE.to_owned(),
        metadata,
        content_blocks,
        assets: asset_records,
        extra_fields: BTreeMap::new(),
    };
    let mut manifest_v2_json = serde_json::to_string_pretty(&manifest_v2)?;
    manifest_v2_json.push('\n');
    let manifest_v2_path = path.join(ARCHIVE_MANIFEST_FILE);
    write_bytes_atomic(&manifest_v2_path, manifest_v2_json.as_bytes()).map_err(|source| {
        ProjectArchiveError::Io {
            path: manifest_v2_path,
            source,
        }
    })?;

    if options.write_legacy_v1_manifest {
        let v1_manifest = ProjectBundleManifest::v1(v1_entries);
        let mut v1_json = serde_json::to_string_pretty(&v1_manifest)?;
        v1_json.push('\n');
        let v1_path = path.join(BUNDLE_MANIFEST_FILE);
        write_bytes_atomic(&v1_path, v1_json.as_bytes()).map_err(|source| {
            ProjectArchiveError::Io {
                path: v1_path,
                source,
            }
        })?;
    }

    Ok((manifest_v2, summary))
}

pub fn load_archive_or_legacy(
    path: &Path,
    registry: &dyn NodeRegistry,
    lenient: bool,
) -> Result<ArchiveLoadResult, ProjectArchiveError> {
    let meta = fs::metadata(path).map_err(|source| ProjectArchiveError::Io {
        path: path.to_path_buf(),
        source,
    })?;

    if meta.is_file() {
        return load_single_file_project(path, registry, lenient);
    }

    let v2_manifest_path = path.join(ARCHIVE_MANIFEST_FILE);
    if v2_manifest_path.is_file() {
        return load_archive_v2_dir(path, &v2_manifest_path, registry, lenient);
    }

    load_legacy_bundle_v1_dir(path, registry, lenient)
}

fn load_single_file_project(
    path: &Path,
    registry: &dyn NodeRegistry,
    lenient: bool,
) -> Result<ArchiveLoadResult, ProjectArchiveError> {
    let outcome = load_file(path, registry)?;
    let metadata = load_project_archive_metadata(&outcome.project)?;
    let track_refs = collect_asset_track_refs(&outcome.project);
    let parent_dir = path.parent().unwrap_or_else(|| Path::new("."));

    let mut assets = BTreeMap::new();
    let mut missing_assets = Vec::new();
    let mut unique_hashes = BTreeSet::new();
    let mut total_logical_bytes = 0_u64;
    let mut total_stored_bytes = 0_u64;

    for (&asset_id, asset_ref) in &outcome.project.audio_assets {
        let candidate_path = {
            let raw_path = Path::new(&asset_ref.relative_path);
            if raw_path.is_absolute() {
                raw_path.to_path_buf()
            } else {
                parent_dir.join(raw_path)
            }
        };
        match fs::read(&candidate_path) {
            Ok(bytes) => {
                let len = bytes.len() as u64;
                total_logical_bytes = total_logical_bytes.saturating_add(len);
                let hash = sha256_hex(&bytes);
                if unique_hashes.insert(hash) {
                    total_stored_bytes = total_stored_bytes.saturating_add(len);
                }
                assets.insert(asset_id, bytes);
            }
            Err(err) if err.kind() == ErrorKind::NotFound => {
                if !lenient {
                    return Err(ProjectArchiveError::MissingAsset {
                        asset_id,
                        expected_path: asset_ref.relative_path.clone(),
                    });
                }
                let (ref_ids, ref_names) = track_refs
                    .get(&asset_id)
                    .cloned()
                    .unwrap_or_else(|| (Vec::new(), Vec::new()));
                missing_assets.push(MissingAssetDescriptor {
                    asset_id,
                    original_name: asset_ref.name.as_str().to_owned(),
                    original_relative_path: asset_ref.relative_path.clone(),
                    expected_bundle_rel_path: asset_ref.relative_path.clone(),
                    expected_sha256: String::new(),
                    expected_byte_len: 0,
                    expected_sample_rate_hz: asset_ref.sample_rate_hz,
                    expected_channels: asset_ref.channels,
                    expected_frame_count: asset_ref.frame_count,
                    expected_duration_ms: compute_duration_ms(
                        asset_ref.frame_count,
                        asset_ref.sample_rate_hz,
                    ),
                    referencing_track_ids: ref_ids,
                    referencing_track_names: ref_names,
                    reason: MissingAssetReason::NotFound,
                });
            }
            Err(source) => {
                return Err(ProjectArchiveError::Io {
                    path: candidate_path,
                    source,
                });
            }
        }
    }

    let total_refs = outcome.project.audio_assets.len();
    let unique_blocks = unique_hashes.len();
    let summary = ArchiveSummary {
        archive_format_version: 0,
        total_asset_refs: total_refs,
        unique_content_blocks: unique_blocks,
        deduplicated_refs: assets.len().saturating_sub(unique_blocks),
        total_logical_bytes,
        total_stored_bytes,
        saved_bytes: total_logical_bytes.saturating_sub(total_stored_bytes),
    };

    Ok(ArchiveLoadResult {
        source_format: ArchiveSourceFormat::SingleProjectJson,
        outcome,
        metadata,
        manifest_v2: None,
        legacy_manifest_v1: None,
        summary,
        assets,
        missing_assets,
    })
}

fn load_archive_v2_dir(
    path: &Path,
    manifest_path: &Path,
    registry: &dyn NodeRegistry,
    lenient: bool,
) -> Result<ArchiveLoadResult, ProjectArchiveError> {
    let raw_text = fs::read_to_string(manifest_path).map_err(|source| ProjectArchiveError::Io {
        path: manifest_path.to_path_buf(),
        source,
    })?;
    let raw_val: serde_json::Value = serde_json::from_str(&raw_text)?;
    let root_obj = raw_val.as_object().ok_or_else(|| {
        serde_json::Error::io(std::io::Error::new(
            ErrorKind::InvalidData,
            "archive manifest root must be a JSON object",
        ))
    })?;
    let found_version = root_obj
        .get("archive_version")
        .and_then(|v| v.as_u64())
        .and_then(|v| u32::try_from(v).ok());
    if found_version != Some(ARCHIVE_FORMAT_VERSION_V2) {
        return Err(ProjectArchiveError::UnsupportedArchiveVersion {
            found: found_version,
            supported: ARCHIVE_FORMAT_VERSION_V2,
        });
    }

    let manifest: ArchiveManifestV2 = serde_json::from_value(raw_val)?;
    if manifest.project_file != BUNDLE_PROJECT_FILE {
        return Err(ProjectArchiveError::InvalidRelativePath {
            path: manifest.project_file,
            reason: format!("project_file must equal '{BUNDLE_PROJECT_FILE}'"),
        });
    }
    for block in manifest.content_blocks.values() {
        validate_archive_rel_path(&block.bundle_rel_path)?;
    }
    for record in manifest.assets.values() {
        validate_archive_rel_path(&record.bundle_rel_path)?;
    }

    let project_path = path.join(&manifest.project_file);
    let mut outcome = load_file(&project_path, registry)?;
    let mut metadata = load_project_archive_metadata(&outcome.project)?;
    if metadata.is_empty() && !manifest.metadata.is_empty() {
        metadata = manifest.metadata.clone();
    }

    let track_refs = collect_asset_track_refs(&outcome.project);
    let mut loaded_assets = BTreeMap::new();
    let mut missing_assets = Vec::new();
    let mut total_logical_bytes = 0_u64;

    for (&asset_id, record) in &manifest.assets {
        total_logical_bytes = total_logical_bytes.saturating_add(record.byte_len);
        let asset_path = path.join(&record.bundle_rel_path);
        match fs::read(&asset_path) {
            Ok(bytes) => {
                let actual_sha256 = sha256_hex(&bytes);
                if bytes.len() as u64 != record.byte_len
                    || actual_sha256 != record.content_sha256
                    || fnv1a_64(&bytes) != record.content_fnv1a_64
                {
                    if lenient {
                        missing_assets.push(descriptor_from_record(
                            record,
                            &track_refs,
                            MissingAssetReason::ChecksumMismatch { actual_sha256 },
                        ));
                        continue;
                    }
                    return Err(ProjectArchiveError::AssetChecksumMismatch {
                        asset_id,
                        expected_path: record.bundle_rel_path.clone(),
                        expected_sha256: record.content_sha256.clone(),
                        actual_sha256,
                    });
                }
                loaded_assets.insert(asset_id, bytes);
            }
            Err(err) if err.kind() == ErrorKind::NotFound => {
                if lenient {
                    missing_assets.push(descriptor_from_record(
                        record,
                        &track_refs,
                        MissingAssetReason::NotFound,
                    ));
                } else {
                    return Err(ProjectArchiveError::MissingAsset {
                        asset_id,
                        expected_path: record.bundle_rel_path.clone(),
                    });
                }
            }
            Err(source) => {
                return Err(ProjectArchiveError::Io {
                    path: asset_path,
                    source,
                });
            }
        }
    }

    for (&asset_id, asset_ref) in &outcome.project.audio_assets {
        if !manifest.assets.contains_key(&asset_id) {
            if lenient {
                let (ref_ids, ref_names) = track_refs
                    .get(&asset_id)
                    .cloned()
                    .unwrap_or_else(|| (Vec::new(), Vec::new()));
                missing_assets.push(MissingAssetDescriptor {
                    asset_id,
                    original_name: asset_ref.name.as_str().to_owned(),
                    original_relative_path: asset_ref.relative_path.clone(),
                    expected_bundle_rel_path: asset_ref.relative_path.clone(),
                    expected_sha256: String::new(),
                    expected_byte_len: 0,
                    expected_sample_rate_hz: asset_ref.sample_rate_hz,
                    expected_channels: asset_ref.channels,
                    expected_frame_count: asset_ref.frame_count,
                    expected_duration_ms: compute_duration_ms(
                        asset_ref.frame_count,
                        asset_ref.sample_rate_hz,
                    ),
                    referencing_track_ids: ref_ids,
                    referencing_track_names: ref_names,
                    reason: MissingAssetReason::ManifestEntryMissing,
                });
            } else {
                return Err(ProjectArchiveError::MissingAsset {
                    asset_id,
                    expected_path: asset_ref.relative_path.clone(),
                });
            }
        }
    }

    for track in outcome.project.tracks.values_mut() {
        let Some(meta) = track.freeze_state.meta() else {
            continue;
        };
        if !loaded_assets.contains_key(&meta.asset_id) {
            if lenient {
                track.freeze_state = TrackFreezeState::Unfrozen;
            } else {
                return Err(ProjectArchiveError::MissingAsset {
                    asset_id: meta.asset_id,
                    expected_path: format!("{ARCHIVE_CONTENT_DIR}/{}.wav", meta.sha256_hex),
                });
            }
        }
    }

    let total_stored_bytes: u64 = manifest
        .content_blocks
        .values()
        .fold(0_u64, |acc, b| acc.saturating_add(b.byte_len));
    let total_asset_refs = manifest.assets.len();
    let unique_content_blocks = manifest.content_blocks.len();
    let summary = ArchiveSummary {
        archive_format_version: ARCHIVE_FORMAT_VERSION_V2,
        total_asset_refs,
        unique_content_blocks,
        deduplicated_refs: total_asset_refs.saturating_sub(unique_content_blocks),
        total_logical_bytes,
        total_stored_bytes,
        saved_bytes: total_logical_bytes.saturating_sub(total_stored_bytes),
    };

    Ok(ArchiveLoadResult {
        source_format: ArchiveSourceFormat::ArchiveV2,
        outcome,
        metadata,
        manifest_v2: Some(manifest),
        legacy_manifest_v1: None,
        summary,
        assets: loaded_assets,
        missing_assets,
    })
}

fn load_legacy_bundle_v1_dir(
    path: &Path,
    registry: &dyn NodeRegistry,
    lenient: bool,
) -> Result<ArchiveLoadResult, ProjectArchiveError> {
    let loaded = if lenient {
        load_project_bundle_lenient(path, registry)?
    } else {
        load_project_bundle(path, registry)?
    };
    let metadata = load_project_archive_metadata(&loaded.outcome.project)?;
    let track_refs = collect_asset_track_refs(&loaded.outcome.project);

    let mut missing_assets = Vec::new();
    for miss in &loaded.missing_assets {
        let asset_ref = loaded.outcome.project.audio_assets.get(&miss.asset_id);
        let entry = loaded
            .manifest
            .as_ref()
            .and_then(|m| m.assets.get(&miss.asset_id));
        let (ref_ids, ref_names) = track_refs
            .get(&miss.asset_id)
            .cloned()
            .unwrap_or_else(|| (Vec::new(), Vec::new()));
        let sample_rate_hz = asset_ref.map_or(48_000, |r| r.sample_rate_hz);
        let channels = asset_ref.map_or(2, |r| r.channels);
        let frame_count = asset_ref.map_or(0, |r| r.frame_count);
        let original_name = entry
            .map(|e| e.original_name.as_str().to_owned())
            .or_else(|| asset_ref.map(|r| r.name.as_str().to_owned()))
            .unwrap_or_else(|| format!("asset_{}.wav", miss.asset_id.get()));
        let original_relative_path = asset_ref
            .map(|r| r.relative_path.clone())
            .unwrap_or_else(|| miss.bundle_rel_path.clone());
        let reason = if entry.is_none() {
            MissingAssetReason::ManifestEntryMissing
        } else {
            MissingAssetReason::NotFound
        };
        missing_assets.push(MissingAssetDescriptor {
            asset_id: miss.asset_id,
            original_name,
            original_relative_path,
            expected_bundle_rel_path: miss.bundle_rel_path.clone(),
            expected_sha256: miss.expected_sha256.clone(),
            expected_byte_len: entry.map_or(0, |e| e.byte_len),
            expected_sample_rate_hz: sample_rate_hz,
            expected_channels: channels,
            expected_frame_count: frame_count,
            expected_duration_ms: compute_duration_ms(frame_count, sample_rate_hz),
            referencing_track_ids: ref_ids,
            referencing_track_names: ref_names,
            reason,
        });
    }

    let mut unique_hashes = BTreeMap::new();
    let mut total_logical_bytes = 0_u64;
    if let Some(manifest) = &loaded.manifest {
        for entry in manifest.assets.values() {
            total_logical_bytes = total_logical_bytes.saturating_add(entry.byte_len);
            unique_hashes
                .entry(entry.sha256_hex.clone())
                .or_insert(entry.byte_len);
        }
    }
    let total_stored_bytes: u64 = unique_hashes
        .values()
        .fold(0_u64, |acc, &len| acc.saturating_add(len));
    let total_asset_refs = loaded.manifest.as_ref().map_or(0, |m| m.assets.len());
    let unique_content_blocks = unique_hashes.len();
    let summary = ArchiveSummary {
        archive_format_version: 1,
        total_asset_refs,
        unique_content_blocks,
        deduplicated_refs: total_asset_refs.saturating_sub(unique_content_blocks),
        total_logical_bytes,
        total_stored_bytes,
        saved_bytes: total_logical_bytes.saturating_sub(total_stored_bytes),
    };

    Ok(ArchiveLoadResult {
        source_format: ArchiveSourceFormat::LegacyBundleV1,
        outcome: loaded.outcome,
        metadata,
        manifest_v2: None,
        legacy_manifest_v1: loaded.manifest,
        summary,
        assets: loaded.assets,
        missing_assets,
    })
}

fn descriptor_from_record(
    record: &ArchiveAssetRecord,
    track_refs: &BTreeMap<AudioAssetId, (Vec<TrackId>, Vec<String>)>,
    reason: MissingAssetReason,
) -> MissingAssetDescriptor {
    let (ref_ids, ref_names) = if !record.referencing_track_ids.is_empty() {
        (
            record.referencing_track_ids.clone(),
            record.referencing_track_names.clone(),
        )
    } else {
        track_refs
            .get(&record.asset_id)
            .cloned()
            .unwrap_or_else(|| (Vec::new(), Vec::new()))
    };
    MissingAssetDescriptor {
        asset_id: record.asset_id,
        original_name: record.original_name.as_str().to_owned(),
        original_relative_path: record.original_relative_path.clone(),
        expected_bundle_rel_path: record.bundle_rel_path.clone(),
        expected_sha256: record.content_sha256.clone(),
        expected_byte_len: record.byte_len,
        expected_sample_rate_hz: record.sample_rate_hz,
        expected_channels: record.channels,
        expected_frame_count: record.frame_count,
        expected_duration_ms: record.duration_ms,
        referencing_track_ids: ref_ids,
        referencing_track_names: ref_names,
        reason,
    }
}

fn validate_archive_rel_path(rel_path: &str) -> Result<(), ProjectArchiveError> {
    if rel_path.contains('\\') || rel_path.contains(':') || rel_path.starts_with('/') {
        return Err(ProjectArchiveError::InvalidRelativePath {
            path: rel_path.to_owned(),
            reason: "path must be a clean POSIX relative path under assets/".to_owned(),
        });
    }
    let prefix = format!("{ARCHIVE_CONTENT_DIR}/");
    if !rel_path.starts_with(&prefix) || rel_path.len() <= prefix.len() {
        return Err(ProjectArchiveError::InvalidRelativePath {
            path: rel_path.to_owned(),
            reason: format!("path must start with '{prefix}'"),
        });
    }
    for component in Path::new(rel_path).components() {
        if !matches!(component, Component::Normal(_)) {
            return Err(ProjectArchiveError::InvalidRelativePath {
                path: rel_path.to_owned(),
                reason: "path traversal or non-normal component is forbidden".to_owned(),
            });
        }
    }
    Ok(())
}
