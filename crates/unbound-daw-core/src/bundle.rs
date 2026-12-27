use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::autosave::fnv1a_64;
use crate::id::AudioAssetId;
use crate::model::Project;
use crate::patch::{NodeRegistry, NonEmptyString};
use crate::persistence::{
    LoadOutcome, PersistError, ProjectEnvelope, load_file, save_envelope_atomic, write_bytes_atomic,
};

pub const BUNDLE_FORMAT_VERSION_V1: u32 = 1;
pub const BUNDLE_MANIFEST_FILE: &str = "manifest.json";
pub const BUNDLE_PROJECT_FILE: &str = "project.json";
pub const BUNDLE_ASSETS_DIR: &str = "assets";

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

const SHA256_INIT: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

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

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut state = SHA256_INIT;
    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let (blocks, rem) = bytes.as_chunks::<64>();
    for chunk in blocks {
        compress_sha256_block(&mut state, chunk);
    }

    let mut pad = [0_u8; 128];
    pad[..rem.len()].copy_from_slice(rem);
    pad[rem.len()] = 0x80;
    let total_pad_len = if rem.len() < 56 { 64 } else { 128 };
    pad[total_pad_len - 8..total_pad_len].copy_from_slice(&bit_len.to_be_bytes());

    let (pad_blocks, _) = pad[..total_pad_len].as_chunks::<64>();
    for chunk in pad_blocks {
        compress_sha256_block(&mut state, chunk);
    }

    let mut out = String::with_capacity(64);
    for word in state {
        for byte in word.to_be_bytes() {
            const HEX: &[u8; 16] = b"0123456789abcdef";
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }
    out
}

pub fn save_project_bundle(
    path: &Path,
    project: &Project,
    assets: &BTreeMap<AudioAssetId, Vec<u8>>,
) -> Result<ProjectBundleManifest, BundleError> {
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
    let outcome = load_file(&project_path, registry)?;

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
                    missing_assets.push(MissingBundledAsset {
                        asset_id,
                        bundle_rel_path: entry.bundle_rel_path.clone(),
                        expected_sha256: entry.sha256_hex.clone(),
                    });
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
                missing_assets.push(MissingBundledAsset {
                    asset_id,
                    bundle_rel_path: asset_ref.relative_path.clone(),
                    expected_sha256: String::new(),
                });
            } else {
                return Err(BundleError::MissingAsset {
                    asset_id,
                    bundle_rel_path: asset_ref.relative_path.clone(),
                });
            }
        }
    }

    Ok(LoadedProjectBundle {
        outcome,
        manifest: Some(manifest),
        assets: loaded_assets,
        missing_assets,
    })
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

fn compress_sha256_block(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0_u32; 64];
    for (idx, word) in w.iter_mut().take(16).enumerate() {
        let base = idx * 4;
        *word = u32::from_be_bytes([
            block[base],
            block[base + 1],
            block[base + 2],
            block[base + 3],
        ]);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(SHA256_K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = s0.wrapping_add(maj);

        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
    }

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}
