use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const PACK_MAGIC: [u8; 8] = *b"UDAWPK01";
pub const PACK_FORMAT_VERSION: u16 = 1;
pub const PACK_SIGN_DOMAIN: &[u8] = b"UDAW-PACK-V1\0";
pub const PACK_HEADER_FIXED_LEN: usize = 8 + 2 + 2 + 2 + 64 + 4 + 4;

pub const MAX_PACK_ARCHIVE_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_UNCOMPRESSED_TOTAL_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_SINGLE_ENTRY_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_ENTRY_COUNT: usize = 512;
pub const MAX_EXPANSION_RATIO: usize = 16;
pub const MAX_PATH_DEPTH: usize = 4;
pub const MAX_PATH_LEN: usize = 128;
pub const MAX_KEY_ID_LEN: usize = 64;
pub const MAX_MANIFEST_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PackVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl PackVersion {
    #[must_use]
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn parse(raw: &str) -> Result<Self, ContentPackError> {
        let mut parts = raw.split('.');
        let major_str = parts
            .next()
            .ok_or_else(|| ContentPackError::InvalidVersion(raw.to_string()))?;
        let minor_str = parts
            .next()
            .ok_or_else(|| ContentPackError::InvalidVersion(raw.to_string()))?;
        let patch_str = parts
            .next()
            .ok_or_else(|| ContentPackError::InvalidVersion(raw.to_string()))?;
        if parts.next().is_some() {
            return Err(ContentPackError::InvalidVersion(raw.to_string()));
        }
        let major = major_str
            .parse::<u16>()
            .map_err(|_| ContentPackError::InvalidVersion(raw.to_string()))?;
        let minor = minor_str
            .parse::<u16>()
            .map_err(|_| ContentPackError::InvalidVersion(raw.to_string()))?;
        let patch = patch_str
            .parse::<u16>()
            .map_err(|_| ContentPackError::InvalidVersion(raw.to_string()))?;
        Ok(Self {
            major,
            minor,
            patch,
        })
    }

    #[must_use]
    pub const fn is_compatible_with(self, min_required: Self) -> bool {
        if self.major != min_required.major {
            return false;
        }
        if self.minor > min_required.minor {
            return true;
        }
        self.minor == min_required.minor && self.patch >= min_required.patch
    }
}

impl fmt::Display for PackVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackCategory {
    Synth,
    FxChain,
    DrumKit,
    ProjectTemplate,
    MixedBundle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackAssetKind {
    SynthPatch,
    FxChain,
    ProceduralDrumKit,
    ProjectTemplate,
    PackIconSvg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackPayloadEncoding {
    RawJson,
    RleBounded,
}

impl PackPayloadEncoding {
    #[must_use]
    pub const fn to_wire(self) -> u8 {
        match self {
            Self::RawJson => 0,
            Self::RleBounded => 1,
        }
    }

    pub const fn from_wire(code: u8) -> Result<Self, ContentPackError> {
        match code {
            0 => Ok(Self::RawJson),
            1 => Ok(Self::RleBounded),
            _ => Err(ContentPackError::UnsupportedEncoding(code)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackAssetEntry {
    pub asset_id: String,
    pub rel_path: String,
    pub kind: PackAssetKind,
    pub encoding: PackPayloadEncoding,
    pub uncompressed_len: u32,
    pub sha256_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackManifestV1 {
    pub pack_id: String,
    pub semver: PackVersion,
    pub display_name_zh: String,
    pub publisher_zh: String,
    pub description_zh: String,
    pub category: PackCategory,
    pub tags_zh: BTreeSet<String>,
    pub min_daw_version: PackVersion,
    pub license_notice_zh: String,
    pub entries: Vec<PackAssetEntry>,
    pub merkle_root_sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignatureTrustLevel {
    OfficialVerified,
    UserTrustedPublisher,
    UnsignedRejected,
    TamperedRejected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustedKeyEntry {
    pub key_id: String,
    pub publisher_zh: String,
    pub public_key: [u8; 32],
    pub is_official: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustedKeyring {
    keys: BTreeMap<String, TrustedKeyEntry>,
}

impl TrustedKeyring {
    #[must_use]
    pub fn new() -> Self {
        Self {
            keys: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, entry: TrustedKeyEntry) {
        self.keys.insert(entry.key_id.clone(), entry);
    }

    #[must_use]
    pub fn get(&self, key_id: &str) -> Option<&TrustedKeyEntry> {
        self.keys.get(key_id)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackUnpackLimits {
    pub max_archive_bytes: usize,
    pub max_uncompressed_total_bytes: usize,
    pub max_single_entry_bytes: usize,
    pub max_entry_count: usize,
    pub max_expansion_ratio: usize,
    pub max_path_depth: usize,
    pub max_path_len: usize,
}

impl Default for PackUnpackLimits {
    fn default() -> Self {
        Self {
            max_archive_bytes: MAX_PACK_ARCHIVE_BYTES,
            max_uncompressed_total_bytes: MAX_UNCOMPRESSED_TOTAL_BYTES,
            max_single_entry_bytes: MAX_SINGLE_ENTRY_BYTES,
            max_entry_count: MAX_ENTRY_COUNT,
            max_expansion_ratio: MAX_EXPANSION_RATIO,
            max_path_depth: MAX_PATH_DEPTH,
            max_path_len: MAX_PATH_LEN,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackAssetInput {
    pub asset_id: String,
    pub rel_path: String,
    pub kind: PackAssetKind,
    pub encoding: PackPayloadEncoding,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackMetadataDraft {
    pub pack_id: String,
    pub semver: PackVersion,
    pub display_name_zh: String,
    pub publisher_zh: String,
    pub description_zh: String,
    pub category: PackCategory,
    pub tags_zh: BTreeSet<String>,
    pub min_daw_version: PackVersion,
    pub license_notice_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedPackArchive {
    pub key_id: String,
    pub trust_level: SignatureTrustLevel,
    pub manifest: PackManifestV1,
    pub manifest_sha256_hex: String,
    pub assets: BTreeMap<String, Vec<u8>>,
    pub total_uncompressed_bytes: usize,
}

#[derive(Debug, Error)]
pub enum ContentPackError {
    #[error("invalid pack magic header")]
    InvalidMagic,
    #[error("unsupported pack format version {0}")]
    UnsupportedVersion(u16),
    #[error("invalid version string '{0}'")]
    InvalidVersion(String),
    #[error("truncated pack archive: {0}")]
    TruncatedArchive(&'static str),
    #[error("trailing bytes in pack archive: {0} bytes")]
    TrailingBytes(usize),
    #[error("archive size {actual} exceeds limit {limit}")]
    ArchiveTooLarge { actual: usize, limit: usize },
    #[error("entry count {actual} exceeds limit {limit}")]
    TooManyEntries { actual: usize, limit: usize },
    #[error("entry '{path}' uncompressed size {actual} exceeds limit {limit}")]
    SingleEntryTooLarge {
        path: String,
        actual: usize,
        limit: usize,
    },
    #[error("total uncompressed size {actual} exceeds limit {limit}")]
    TotalUncompressedTooLarge { actual: usize, limit: usize },
    #[error("entry '{path}' expansion ratio exceeds {max_ratio}x")]
    ExpansionRatioExceeded { path: String, max_ratio: usize },
    #[error("unsupported entry encoding {0}")]
    UnsupportedEncoding(u8),
    #[error("invalid compressed payload for '{path}': {reason}")]
    InvalidCompressedPayload { path: String, reason: &'static str },
    #[error("rejected path '{path}': {reason}")]
    UnsafePath { path: String, reason: &'static str },
    #[error("duplicate or case-colliding path '{0}'")]
    DuplicatePath(String),
    #[error("rejected svg asset '{path}': {reason}")]
    UnsafeSvgAsset { path: String, reason: &'static str },
    #[error("manifest validation failed: {0}")]
    InvalidManifest(&'static str),
    #[error("manifest json error: {0}")]
    ManifestJson(#[from] serde_json::Error),
    #[error("unsigned or untrusted key id '{0}'")]
    UntrustedKey(String),
    #[error("ed25519 signature verification failed")]
    InvalidSignature,
    #[error("merkle root mismatch: expected {expected}, got {actual}")]
    MerkleRootMismatch { expected: String, actual: String },
    #[error("entry '{path}' sha256 mismatch: expected {expected}, got {actual}")]
    EntryHashMismatch {
        path: String,
        expected: String,
        actual: String,
    },
    #[error("entry order or manifest mismatch for '{0}'")]
    ManifestEntryMismatch(String),
    #[error("symbolic link detected in unpack target '{0}'")]
    SymlinkForbidden(String),
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
}
