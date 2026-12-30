use std::collections::BTreeSet;
use std::fmt;
use std::path::PathBuf;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;

pub const SOUND_LIBRARY_EXTRA_KEY: &str = "sound_library_v1";
pub const SOUND_LIBRARY_SCHEMA_VERSION: u32 = 1;
pub const MAX_SAMPLE_RATING: u8 = 5;
pub const MAX_PITCH_CLASS: u8 = 11;
pub const MIN_VALID_BPM: f32 = 20.0;
pub const MAX_VALID_BPM: f32 = 400.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SampleId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContentHash(pub [u8; 32]);

impl ContentHash {
    pub const fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn to_hex(&self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(64);
        for &byte in &self.0 {
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
        out
    }

    pub fn from_hex(hex: &str) -> Result<Self, SoundLibraryError> {
        let bytes = hex.as_bytes();
        if bytes.len() != 64 {
            return Err(SoundLibraryError::InvalidContentHash {
                value: hex.to_owned(),
            });
        }
        let mut out = [0_u8; 32];
        for (idx, chunk) in bytes.as_chunks::<2>().0.iter().enumerate() {
            let hi = decode_hex_nibble(chunk[0]).ok_or_else(|| {
                SoundLibraryError::InvalidContentHash {
                    value: hex.to_owned(),
                }
            })?;
            let lo = decode_hex_nibble(chunk[1]).ok_or_else(|| {
                SoundLibraryError::InvalidContentHash {
                    value: hex.to_owned(),
                }
            })?;
            out[idx] = (hi << 4) | lo;
        }
        Ok(Self(out))
    }
}

fn decode_hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

impl Serialize for ContentHash {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for ContentHash {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ContentHashVisitor;

        impl<'de> Visitor<'de> for ContentHashVisitor {
            type Value = ContentHash;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a 64-character hex string or 32-byte array")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                ContentHash::from_hex(value).map_err(|_| E::custom("invalid content hash hex"))
            }

            fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut bytes = [0_u8; 32];
                for (index, slot) in bytes.iter_mut().enumerate() {
                    *slot = seq
                        .next_element()?
                        .ok_or_else(|| de::Error::invalid_length(index, &self))?;
                }
                if seq.next_element::<u8>()?.is_some() {
                    return Err(de::Error::invalid_length(33, &self));
                }
                Ok(ContentHash(bytes))
            }
        }

        deserializer.deserialize_any(ContentHashVisitor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SampleLoopKind {
    OneShot,
    Loop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MusicalMode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MusicalKey {
    pub pitch_class: u8,
    pub mode: MusicalMode,
}

impl MusicalKey {
    pub fn new(pitch_class: u8, mode: MusicalMode) -> Result<Self, SoundLibraryError> {
        if pitch_class > MAX_PITCH_CLASS {
            return Err(SoundLibraryError::InvalidPitchClass { pitch_class });
        }
        Ok(Self { pitch_class, mode })
    }

    pub const fn relative(&self) -> Self {
        match self.mode {
            MusicalMode::Major => Self {
                pitch_class: (self.pitch_class + 9) % 12,
                mode: MusicalMode::Minor,
            },
            MusicalMode::Minor => Self {
                pitch_class: (self.pitch_class + 3) % 12,
                mode: MusicalMode::Major,
            },
        }
    }

    pub fn to_map_key(&self) -> String {
        let mode_str = match self.mode {
            MusicalMode::Major => "major",
            MusicalMode::Minor => "minor",
        };
        format!("{}:{mode_str}", self.pitch_class)
    }

    pub fn from_map_key(raw: &str) -> Result<Self, SoundLibraryError> {
        let Some((pc_str, mode_str)) = raw.split_once(':') else {
            return Err(SoundLibraryError::InvalidMusicalKeyString {
                value: raw.to_owned(),
            });
        };
        let pitch_class =
            pc_str
                .parse::<u8>()
                .map_err(|_| SoundLibraryError::InvalidMusicalKeyString {
                    value: raw.to_owned(),
                })?;
        let mode = match mode_str {
            "major" => MusicalMode::Major,
            "minor" => MusicalMode::Minor,
            _ => {
                return Err(SoundLibraryError::InvalidMusicalKeyString {
                    value: raw.to_owned(),
                });
            }
        };
        Self::new(pitch_class, mode)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SampleSortOrder {
    #[default]
    Name,
    Bpm,
    Duration,
    Rating,
    Modified,
    SampleId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SampleRecord {
    pub id: SampleId,
    pub content_hash: ContentHash,
    pub relative_path: String,
    pub display_name: String,
    pub file_size_bytes: u64,
    pub modified_epoch_ms: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub duration_ms: u32,
    pub loop_kind: SampleLoopKind,
    pub bpm: Option<f32>,
    pub key: Option<MusicalKey>,
    pub integrated_lufs: Option<f32>,
    pub peak_dbfs: Option<f32>,
    pub rating: u8,
    pub favorite: bool,
    pub missing: bool,
    pub instruments: BTreeSet<String>,
    pub genres: BTreeSet<String>,
    pub moods: BTreeSet<String>,
    pub custom_tags: BTreeSet<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LibraryQuery {
    pub text_tokens: BTreeSet<String>,
    pub instruments: BTreeSet<String>,
    pub genres: BTreeSet<String>,
    pub moods: BTreeSet<String>,
    pub custom_tags: BTreeSet<String>,
    pub loop_kind: Option<SampleLoopKind>,
    pub bpm_min: Option<f32>,
    pub bpm_max: Option<f32>,
    pub key_filter: Option<MusicalKey>,
    pub include_relative_keys: bool,
    pub duration_min_ms: Option<u32>,
    pub duration_max_ms: Option<u32>,
    pub min_rating: u8,
    pub favorites_only: bool,
    pub hide_missing: bool,
    pub sort_by: SampleSortOrder,
    pub sort_desc: bool,
    pub limit: usize,
    pub offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryQueryResult {
    pub sample_ids: Vec<SampleId>,
    pub total_matches: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmartCollection {
    pub id: String,
    pub name: String,
    pub query: LibraryQuery,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScannedFileEntry {
    pub relative_path: String,
    pub display_name: String,
    pub content_hash: ContentHash,
    pub file_size_bytes: u64,
    pub modified_epoch_ms: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub duration_ms: u32,
    pub loop_kind: SampleLoopKind,
    pub bpm: Option<f32>,
    pub key: Option<MusicalKey>,
    pub integrated_lufs: Option<f32>,
    pub peak_dbfs: Option<f32>,
    pub instruments: BTreeSet<String>,
    pub genres: BTreeSet<String>,
    pub moods: BTreeSet<String>,
    pub custom_tags: BTreeSet<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanReport {
    pub added: Vec<SampleId>,
    pub updated: Vec<SampleId>,
    pub skipped_unchanged: usize,
    pub deduplicated_paths: Vec<String>,
    pub marked_missing: Vec<SampleId>,
    pub rejected_paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelinkCandidate {
    pub relative_path: String,
    pub content_hash: ContentHash,
    pub file_size_bytes: u64,
    pub modified_epoch_ms: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub duration_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RelinkMatchReason {
    ExactContentHash,
    SignatureMatch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelinkedItem {
    pub sample_id: SampleId,
    pub old_path: String,
    pub new_path: String,
    pub reason: RelinkMatchReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingSampleEntry {
    pub sample_id: SampleId,
    pub relative_path: String,
    pub content_hash: ContentHash,
    pub duration_ms: u32,
    pub sample_rate_hz: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelinkReport {
    pub relinked: Vec<RelinkedItem>,
    pub still_missing: Vec<MissingSampleEntry>,
    pub ambiguous_skipped: Vec<SampleId>,
}

#[derive(Debug, Error)]
pub enum SoundLibraryError {
    #[error("unsupported schema_version {found:?}; expected {supported}")]
    UnsupportedSchemaVersion { found: Option<u32>, supported: u32 },
    #[error("sample id must be non-zero")]
    InvalidSampleId,
    #[error("sample relative_path cannot be empty")]
    EmptyRelativePath,
    #[error("sample display_name cannot be empty")]
    EmptyDisplayName,
    #[error("invalid sample_rate_hz {sample_rate_hz}")]
    InvalidSampleRate { sample_rate_hz: u32 },
    #[error("invalid channel count {channels}")]
    InvalidChannels { channels: u16 },
    #[error("invalid bpm {bpm}")]
    InvalidBpm { bpm: f32 },
    #[error("invalid pitch_class {pitch_class}; expected 0..=11")]
    InvalidPitchClass { pitch_class: u8 },
    #[error("invalid musical key string '{value}'")]
    InvalidMusicalKeyString { value: String },
    #[error("invalid rating {rating}; expected 0..=5")]
    InvalidRating { rating: u8 },
    #[error("non-finite audio metric '{field}'")]
    NonFiniteMetric { field: &'static str },
    #[error("invalid content hash '{value}'")]
    InvalidContentHash { value: String },
    #[error("smart collection id cannot be empty")]
    EmptySmartCollectionId,
    #[error("smart collection name cannot be empty")]
    EmptySmartCollectionName,
    #[error("smart collection '{id}' not found")]
    SmartCollectionNotFound { id: String },
    #[error("record key mismatch for sample id {}", id.0)]
    RecordIdMismatch { id: SampleId },
    #[error("invalid serialized payload: {reason}")]
    InvalidPayload { reason: String },
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("failed to read sound library file '{}': {source}", path.display())]
    ReadFile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("atomic write to sound library file '{}' failed: {source}", target.display())]
    AtomicWrite {
        target: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

pub fn normalize_tag(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}

pub fn normalize_tag_set(tags: &BTreeSet<String>) -> BTreeSet<String> {
    tags.iter()
        .map(|tag| normalize_tag(tag))
        .filter(|tag| !tag.is_empty())
        .collect()
}

pub fn normalize_relative_path(raw: &str) -> String {
    let replaced = raw.trim().replace('\\', "/");
    let mut trimmed = replaced.as_str();
    while let Some(rest) = trimmed.strip_prefix("./") {
        trimmed = rest;
    }
    trimmed.to_owned()
}

pub fn bpm_to_bucket(bpm: f32) -> Option<u16> {
    if !bpm.is_finite() || !(MIN_VALID_BPM..=MAX_VALID_BPM).contains(&bpm) {
        return None;
    }
    let rounded = bpm.round();
    if rounded < 0.0 || rounded > f32::from(u16::MAX) {
        return None;
    }
    Some(rounded as u16)
}
