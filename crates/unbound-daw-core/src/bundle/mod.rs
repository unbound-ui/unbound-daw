use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::autosave::fnv1a_64;
use crate::freeze::{FreezeAssetMeta, TrackFreezeState};
use crate::id::AudioAssetId;
use crate::model::Project;
use crate::patch::{NodeRegistry, NonEmptyString};
use crate::persistence::{
    LoadOutcome, PersistError, ProjectEnvelope, load_file, save_envelope_atomic, write_bytes_atomic,
};

mod sha256;

pub use sha256::sha256_hex;

pub const BUNDLE_FORMAT_VERSION_V1: u32 = 1;
pub const BUNDLE_MANIFEST_FILE: &str = "manifest.json";
pub const BUNDLE_PROJECT_FILE: &str = "project.json";
pub const BUNDLE_ASSETS_DIR: &str = "assets";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundledAssetEntry {
    pub asset_id: AudioAssetId,
    pub original_name: NonEmptyString,
    pub bundle_rel_path: String,
    pub sha256_hex: String,
    pub byte_len: u64,
    pub content_fnv1a_64: u64,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectBundleManifest {
    pub bundle_version: u32,
    pub project_file: String,
    #[serde(default)]
    pub assets: BTreeMap<AudioAssetId, BundledAssetEntry>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl ProjectBundleManifest {
    pub fn v1(assets: BTreeMap<AudioAssetId, BundledAssetEntry>) -> Self {
        Self {
            bundle_version: BUNDLE_FORMAT_VERSION_V1,
            project_file: BUNDLE_PROJECT_FILE.to_owned(),
            assets,
            extra_fields: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingBundledAsset {
    pub asset_id: AudioAssetId,
    pub bundle_rel_path: String,
    pub expected_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedProjectBundle {
    pub outcome: LoadOutcome,
    pub manifest: Option<ProjectBundleManifest>,
    pub assets: BTreeMap<AudioAssetId, Vec<u8>>,
    pub missing_assets: Vec<MissingBundledAsset>,
}

#[derive(Debug, Error)]
pub enum BundleError {
    #[error("unsupported bundle_version {found:?}; expected {supported}")]
    UnsupportedBundleVersion { found: Option<u32>, supported: u32 },
    #[error("invalid bundle relative path '{path}': {reason}")]
    InvalidRelativePath { path: String, reason: String },
    #[error("missing input audio bytes for asset {}", .0.get())]
    MissingInputAsset(AudioAssetId),
    #[error("missing bundled asset {} at '{bundle_rel_path}'", asset_id.get())]
    MissingAsset {
        asset_id: AudioAssetId,
        bundle_rel_path: String,
    },
    #[error(
        "checksum mismatch for bundled asset {} at '{bundle_rel_path}': expected {expected_sha256}, got {actual_sha256}",
        asset_id.get()
    )]
    AssetChecksumMismatch {
        asset_id: AudioAssetId,
        bundle_rel_path: String,
        expected_sha256: String,
        actual_sha256: String,
    },
    #[error("bundle I/O failed at '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Persist(#[from] PersistError),
}

pub fn save_project_bundle(
    path: &Path,
    project: &Project,
    assets: &BTreeMap<AudioAssetId, Vec<u8>>,
) -> Result<ProjectBundleManifest, BundleError> {
    verify_frozen_assets_on_save(project, assets)?;
    for &asset_id in project.audio_assets.keys() {
        if !assets.contains_key(&asset_id) {
            return Err(BundleError::MissingInputAsset(asset_id));
        }
    }

    let assets_dir = path.join(BUNDLE_ASSETS_DIR);
    fs::create_dir_all(&assets_dir).map_err(|source| BundleError::Io {
        path: assets_dir.clone(),
        source,
    })?;

    let mut bundled_project = project.clone();
    let mut manifest_assets = BTreeMap::new();
    let mut written_hashes = BTreeSet::new();

    for (&asset_id, asset_ref) in &project.audio_assets {
        let raw_bytes = assets
            .get(&asset_id)
            .ok_or(BundleError::MissingInputAsset(asset_id))?;
        let hash = sha256_hex(raw_bytes);
        let rel_path = format!("{BUNDLE_ASSETS_DIR}/{hash}.wav");
        let target_path = path.join(&rel_path);

        if written_hashes.insert(hash.clone()) {
            let needs_write = match fs::metadata(&target_path) {
                Ok(meta) if meta.is_file() && meta.len() == raw_bytes.len() as u64 => {
                    match fs::read(&target_path) {
                        Ok(existing) => sha256_hex(&existing) != hash,
                        Err(_) => true,
                    }
                }
                _ => true,
            };
            if needs_write {
                write_bytes_atomic(&target_path, raw_bytes).map_err(|source| BundleError::Io {
                    path: target_path.clone(),
                    source,
                })?;
            }
        }

        let content_fnv1a_64 = fnv1a_64(raw_bytes);
        if let Some(proj_asset) = bundled_project.audio_assets.get_mut(&asset_id) {
            proj_asset.relative_path = rel_path.clone();
            proj_asset.content_fnv1a_64 = content_fnv1a_64;
        }

        manifest_assets.insert(
            asset_id,
            BundledAssetEntry {
                asset_id,
                original_name: asset_ref.name.clone(),
                bundle_rel_path: rel_path,
                sha256_hex: hash,
                byte_len: raw_bytes.len() as u64,
                content_fnv1a_64,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let project_path = path.join(BUNDLE_PROJECT_FILE);
    let envelope = ProjectEnvelope::v1(bundled_project);
    save_envelope_atomic(&project_path, &envelope)?;

    let manifest = ProjectBundleManifest::v1(manifest_assets);
    let mut manifest_json = serde_json::to_string_pretty(&manifest)?;
    manifest_json.push('\n');
    let manifest_path = path.join(BUNDLE_MANIFEST_FILE);
    write_bytes_atomic(&manifest_path, manifest_json.as_bytes()).map_err(|source| {
        BundleError::Io {
            path: manifest_path,
            source,
        }
    })?;

    Ok(manifest)
}

pub fn load_project_bundle(
    path: &Path,
    registry: &dyn NodeRegistry,
) -> Result<LoadedProjectBundle, BundleError> {
    load_project_bundle_inner(path, registry, false)
}

pub fn load_project_bundle_lenient(
    path: &Path,
    registry: &dyn NodeRegistry,
) -> Result<LoadedProjectBundle, BundleError> {
    load_project_bundle_inner(path, registry, true)
}

fn load_project_bundle_inner(
    path: &Path,
    registry: &dyn NodeRegistry,
    lenient: bool,
) -> Result<LoadedProjectBundle, BundleError> {
    let meta = fs::metadata(path).map_err(|source| BundleError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if meta.is_file() {
        let outcome = load_file(path, registry)?;
        return Ok(LoadedProjectBundle {
            outcome,
            manifest: None,
            assets: BTreeMap::new(),
            missing_assets: Vec::new(),
        });
    }

    let manifest_path = path.join(BUNDLE_MANIFEST_FILE);
    let manifest_raw = fs::read_to_string(&manifest_path).map_err(|source| BundleError::Io {
        path: manifest_path.clone(),
        source,
    })?;
    let raw_value: serde_json::Value = serde_json::from_str(&manifest_raw)?;
    let root_obj = raw_value.as_object().ok_or_else(|| {
        serde_json::Error::io(std::io::Error::new(
            ErrorKind::InvalidData,
            "bundle manifest root must be a JSON object",
        ))
    })?;

    let version_val =
        root_obj
            .get("bundle_version")
            .ok_or(BundleError::UnsupportedBundleVersion {
                found: None,
                supported: BUNDLE_FORMAT_VERSION_V1,
            })?;
    let parsed_version = version_val.as_u64().and_then(|v| u32::try_from(v).ok());
    if parsed_version != Some(BUNDLE_FORMAT_VERSION_V1) {
        return Err(BundleError::UnsupportedBundleVersion {
            found: parsed_version,
            supported: BUNDLE_FORMAT_VERSION_V1,
        });
    }

    let manifest: ProjectBundleManifest = serde_json::from_value(raw_value)?;
    if manifest.project_file != BUNDLE_PROJECT_FILE {
        return Err(BundleError::InvalidRelativePath {
            path: manifest.project_file,
            reason: format!("project_file must equal '{BUNDLE_PROJECT_FILE}'"),
        });
    }

    for entry in manifest.assets.values() {
        validate_bundle_asset_rel_path(&entry.bundle_rel_path)?;
    }

    let project_path = path.join(&manifest.project_file);
    let mut outcome = load_file(&project_path, registry)?;
    let freeze_asset_ids: BTreeSet<AudioAssetId> = outcome
        .project
        .tracks
        .values()
        .filter_map(|t| t.freeze_state.meta().map(|m| m.asset_id))
        .collect();

    let mut loaded_assets = BTreeMap::new();
    let mut missing_assets = Vec::new();

    for (&asset_id, entry) in &manifest.assets {
        let asset_path = path.join(&entry.bundle_rel_path);
        match fs::read(&asset_path) {
            Ok(bytes) => {
                let actual_sha256 = sha256_hex(&bytes);
                if bytes.len() as u64 != entry.byte_len
                    || actual_sha256 != entry.sha256_hex
                    || fnv1a_64(&bytes) != entry.content_fnv1a_64
                {
                    if lenient && freeze_asset_ids.contains(&asset_id) {
                        push_missing_unique(
                            &mut missing_assets,
                            asset_id,
                            entry.bundle_rel_path.clone(),
                            entry.sha256_hex.clone(),
                        );
                        continue;
                    }
                    return Err(BundleError::AssetChecksumMismatch {
                        asset_id,
                        bundle_rel_path: entry.bundle_rel_path.clone(),
                        expected_sha256: entry.sha256_hex.clone(),
                        actual_sha256,
                    });
                }
                loaded_assets.insert(asset_id, bytes);
            }
            Err(source) if source.kind() == ErrorKind::NotFound => {
                if lenient {
                    push_missing_unique(
                        &mut missing_assets,
                        asset_id,
                        entry.bundle_rel_path.clone(),
                        entry.sha256_hex.clone(),
                    );
                } else {
                    return Err(BundleError::MissingAsset {
                        asset_id,
                        bundle_rel_path: entry.bundle_rel_path.clone(),
                    });
                }
            }
            Err(source) => {
                return Err(BundleError::Io {
                    path: asset_path,
                    source,
                });
            }
        }
    }

    for (&asset_id, asset_ref) in &outcome.project.audio_assets {
        if !manifest.assets.contains_key(&asset_id) {
            if lenient {
                push_missing_unique(
                    &mut missing_assets,
                    asset_id,
                    asset_ref.relative_path.clone(),
                    String::new(),
                );
            } else {
                return Err(BundleError::MissingAsset {
                    asset_id,
                    bundle_rel_path: asset_ref.relative_path.clone(),
                });
            }
        }
    }

    verify_frozen_assets_on_load(
        &mut outcome.project,
        &manifest,
        &loaded_assets,
        &mut missing_assets,
        lenient,
    )?;

    Ok(LoadedProjectBundle {
        outcome,
        manifest: Some(manifest),
        assets: loaded_assets,
        missing_assets,
    })
}

fn push_missing_unique(
    missing_assets: &mut Vec<MissingBundledAsset>,
    asset_id: AudioAssetId,
    bundle_rel_path: String,
    expected_sha256: String,
) {
    if !missing_assets.iter().any(|m| m.asset_id == asset_id) {
        missing_assets.push(MissingBundledAsset {
            asset_id,
            bundle_rel_path,
            expected_sha256,
        });
    }
}

fn verify_frozen_assets_on_save(
    project: &Project,
    assets: &BTreeMap<AudioAssetId, Vec<u8>>,
) -> Result<(), BundleError> {
    for track in project.tracks.values() {
        let Some(meta) = track.freeze_state.meta() else {
            continue;
        };
        if !project.audio_assets.contains_key(&meta.asset_id) {
            return Err(BundleError::MissingInputAsset(meta.asset_id));
        }
        let raw = assets
            .get(&meta.asset_id)
            .ok_or(BundleError::MissingInputAsset(meta.asset_id))?;
        let actual_sha256 = sha256_hex(raw);
        if !FreezeAssetMeta::is_valid_sha256_hex(&meta.sha256_hex)
            || actual_sha256 != meta.sha256_hex
        {
            return Err(BundleError::AssetChecksumMismatch {
                asset_id: meta.asset_id,
                bundle_rel_path: format!("{BUNDLE_ASSETS_DIR}/{}.wav", meta.sha256_hex),
                expected_sha256: meta.sha256_hex.clone(),
                actual_sha256,
            });
        }
    }
    Ok(())
}

fn verify_frozen_assets_on_load(
    project: &mut Project,
    manifest: &ProjectBundleManifest,
    loaded_assets: &BTreeMap<AudioAssetId, Vec<u8>>,
    missing_assets: &mut Vec<MissingBundledAsset>,
    lenient: bool,
) -> Result<(), BundleError> {
    for track in project.tracks.values_mut() {
        let Some(meta) = track.freeze_state.meta().cloned() else {
            continue;
        };
        let rel = project
            .audio_assets
            .get(&meta.asset_id)
            .map(|a| a.relative_path.clone())
            .unwrap_or_else(|| format!("{BUNDLE_ASSETS_DIR}/{}.wav", meta.sha256_hex));
        let (Some(entry), Some(bytes)) = (
            manifest.assets.get(&meta.asset_id),
            loaded_assets.get(&meta.asset_id),
        ) else {
            if lenient {
                push_missing_unique(missing_assets, meta.asset_id, rel, meta.sha256_hex);
                track.freeze_state = TrackFreezeState::Unfrozen;
                continue;
            }
            return Err(BundleError::MissingAsset {
                asset_id: meta.asset_id,
                bundle_rel_path: rel,
            });
        };
        let actual_sha256 = sha256_hex(bytes);
        if !FreezeAssetMeta::is_valid_sha256_hex(&meta.sha256_hex)
            || meta.sha256_hex != entry.sha256_hex
            || actual_sha256 != meta.sha256_hex
        {
            if lenient {
                push_missing_unique(
                    missing_assets,
                    meta.asset_id,
                    entry.bundle_rel_path.clone(),
                    meta.sha256_hex,
                );
                track.freeze_state = TrackFreezeState::Unfrozen;
                continue;
            }
            return Err(BundleError::AssetChecksumMismatch {
                asset_id: meta.asset_id,
                bundle_rel_path: entry.bundle_rel_path.clone(),
                expected_sha256: meta.sha256_hex,
                actual_sha256,
            });
        }
    }
    Ok(())
}

fn validate_bundle_asset_rel_path(rel_path: &str) -> Result<(), BundleError> {
    if rel_path.contains('\\') || rel_path.contains(':') || rel_path.starts_with('/') {
        return Err(BundleError::InvalidRelativePath {
            path: rel_path.to_owned(),
            reason: "path must be a clean POSIX relative path under assets/".to_owned(),
        });
    }
    let prefix = format!("{BUNDLE_ASSETS_DIR}/");
    if !rel_path.starts_with(&prefix) || rel_path.len() <= prefix.len() {
        return Err(BundleError::InvalidRelativePath {
            path: rel_path.to_owned(),
            reason: format!("path must start with '{prefix}'"),
        });
    }
    for component in Path::new(rel_path).components() {
        if !matches!(component, Component::Normal(_)) {
            return Err(BundleError::InvalidRelativePath {
                path: rel_path.to_owned(),
                reason: "path traversal or non-normal component is forbidden".to_owned(),
            });
        }
    }
    Ok(())
}
