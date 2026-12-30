use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

use crate::release_package_updater::error::UpdaterError;

pub const RELEASE_PACKAGE_SCHEMA_KEY: &str = "release_package_updater_v1";
pub const RELEASE_PACKAGE_SCHEMA_VERSION: u32 = 1;
pub const MAX_ROLLBACK_SLOTS: usize = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum ReleaseChannel {
    Stable,
    Preview,
    LongTermSupport,
}

impl ReleaseChannel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Preview => "preview",
            Self::LongTermSupport => "lts",
        }
    }

    pub fn label_zh_cn(self) -> &'static str {
        match self {
            Self::Stable => "稳定版",
            Self::Preview => "预览版",
            Self::LongTermSupport => "长期支持版",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum PlatformTarget {
    WindowsX86_64,
    MacOsArm64,
    MacOsX86_64,
    LinuxX86_64,
}

impl PlatformTarget {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WindowsX86_64 => "windows-x86_64",
            Self::MacOsArm64 => "macos-arm64",
            Self::MacOsX86_64 => "macos-x86_64",
            Self::LinuxX86_64 => "linux-x86_64",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct FileDigestEntry {
    pub relative_path: String,
    pub size_bytes: u64,
    pub sha256_hex: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReleaseBundleManifest {
    pub version: String,
    pub channel: ReleaseChannel,
    pub target: PlatformTarget,
    pub published_epoch_secs: u64,
    pub min_compatible_version: String,
    pub files: BTreeMap<String, FileDigestEntry>,
    pub key_id: String,
    pub signature_hex: String,
    pub changelog_zh_cn: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TrustedKeyRing {
    pub active_keys: BTreeMap<String, [u8; 32]>,
    pub revoked_key_ids: BTreeSet<String>,
}

impl TrustedKeyRing {
    pub fn new() -> Self {
        Self {
            active_keys: BTreeMap::new(),
            revoked_key_ids: BTreeSet::new(),
        }
    }

    pub fn insert_active_key(&mut self, key_id: impl Into<String>, public_key: [u8; 32]) {
        let id = key_id.into();
        self.revoked_key_ids.remove(&id);
        self.active_keys.insert(id, public_key);
    }

    pub fn revoke_key(&mut self, key_id: impl Into<String>) {
        let id = key_id.into();
        self.active_keys.remove(&id);
        self.revoked_key_ids.insert(id);
    }
}

impl Default for TrustedKeyRing {
    fn default() -> Self {
        Self::new()
    }
}

pub fn is_valid_sha256_hex(hex: &str) -> bool {
    hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn validate_relative_path(rel_path: &str) -> Result<(), UpdaterError> {
    if rel_path.is_empty() {
        return Err(UpdaterError::InvalidRelativePath {
            path: rel_path.to_owned(),
            reason: "路径不能为空".to_owned(),
        });
    }
    if rel_path.contains('\0') {
        return Err(UpdaterError::InvalidRelativePath {
            path: rel_path.to_owned(),
            reason: "路径不能包含空字符".to_owned(),
        });
    }
    if rel_path.contains('\\') || rel_path.contains(':') || rel_path.starts_with('/') {
        return Err(UpdaterError::InvalidRelativePath {
            path: rel_path.to_owned(),
            reason: "必须为不含盘符与反斜杠的 POSIX 相对路径".to_owned(),
        });
    }
    if rel_path
        .split('/')
        .any(|seg| seg.is_empty() || seg == "." || seg == "..")
    {
        return Err(UpdaterError::InvalidRelativePath {
            path: rel_path.to_owned(),
            reason: "禁止路径穿越或空路径段".to_owned(),
        });
    }
    for component in Path::new(rel_path).components() {
        if !matches!(component, Component::Normal(_)) {
            return Err(UpdaterError::InvalidRelativePath {
                path: rel_path.to_owned(),
                reason: "仅允许普通相对路径段".to_owned(),
            });
        }
    }
    Ok(())
}

pub fn validate_manifest_structure(manifest: &ReleaseBundleManifest) -> Result<(), UpdaterError> {
    if manifest.version.trim().is_empty() {
        return Err(UpdaterError::InvalidManifest {
            field: "version".to_owned(),
            reason: "版本号不能为空".to_owned(),
        });
    }
    if manifest.min_compatible_version.trim().is_empty() {
        return Err(UpdaterError::InvalidManifest {
            field: "min_compatible_version".to_owned(),
            reason: "最低兼容版本号不能为空".to_owned(),
        });
    }
    if manifest.key_id.trim().is_empty() {
        return Err(UpdaterError::InvalidManifest {
            field: "key_id".to_owned(),
            reason: "签名密钥标识不能为空".to_owned(),
        });
    }
    if manifest.files.is_empty() {
        return Err(UpdaterError::InvalidManifest {
            field: "files".to_owned(),
            reason: "发布包文件清单不能为空".to_owned(),
        });
    }
    for (key, entry) in &manifest.files {
        validate_relative_path(key)?;
        validate_relative_path(&entry.relative_path)?;
        if key != &entry.relative_path {
            return Err(UpdaterError::InvalidManifest {
                field: "files".to_owned(),
                reason: format!("键名 '{}' 与条目路径 '{}' 不一致", key, entry.relative_path),
            });
        }
        if !is_valid_sha256_hex(&entry.sha256_hex) {
            return Err(UpdaterError::InvalidDigestHex {
                path: entry.relative_path.clone(),
            });
        }
    }
    Ok(())
}

#[derive(Serialize)]
struct CanonicalManifestPayload<'a> {
    schema_version: u32,
    version: &'a str,
    channel: &'a str,
    target: &'a str,
    published_epoch_secs: u64,
    min_compatible_version: &'a str,
    files: &'a BTreeMap<String, FileDigestEntry>,
    key_id: &'a str,
    changelog_zh_cn: &'a [String],
}

pub fn canonical_manifest_signing_bytes(
    manifest: &ReleaseBundleManifest,
) -> Result<Vec<u8>, UpdaterError> {
    let payload = CanonicalManifestPayload {
        schema_version: RELEASE_PACKAGE_SCHEMA_VERSION,
        version: &manifest.version,
        channel: manifest.channel.as_str(),
        target: manifest.target.as_str(),
        published_epoch_secs: manifest.published_epoch_secs,
        min_compatible_version: &manifest.min_compatible_version,
        files: &manifest.files,
        key_id: &manifest.key_id,
        changelog_zh_cn: &manifest.changelog_zh_cn,
    };
    serde_json::to_vec(&payload).map_err(|err| UpdaterError::Serialization(err.to_string()))
}
