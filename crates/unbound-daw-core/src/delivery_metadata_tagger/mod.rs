use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

pub const DELIVERY_METADATA_EXTRA_FIELD_KEY: &str = "delivery_metadata_tagger_v1";
pub const DELIVERY_METADATA_SCHEMA_VERSION: u32 = 1;
pub const MAX_TEXT_FIELD_BYTES: usize = 256;
pub const MAX_LONG_TEXT_BYTES: usize = 512;
pub const MAX_ORIGINATOR_REF_BYTES: usize = 32;
pub const MAX_CUSTOM_FIELDS: usize = 64;
pub const MAX_CUSTOM_KEY_BYTES: usize = 64;
pub const MAX_CUSTOM_VALUE_BYTES: usize = 256;
pub const MAX_MANIFEST_ENTRIES: usize = 4096;
pub const MAX_TEMPLATE_BYTES: usize = 512;
pub const MAX_RENDERED_FILENAME_BYTES: usize = 240;
pub const MAX_RELATIVE_PATH_BYTES: usize = 512;
pub const MAX_TRACK_NUMBER: u16 = 999;
pub const MAX_DISC_NUMBER: u16 = 99;
pub const MIN_BPM: f64 = 20.0;
pub const MAX_BPM: f64 = 400.0;
pub const MIN_COPYRIGHT_YEAR: u16 = 1900;
pub const MAX_COPYRIGHT_YEAR: u16 = 2199;
pub const MAX_JSON_DEPTH: usize = 16;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x00000100000001b3;

const SHA256_INIT: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeliveryMetadataError {
    UnsupportedSchemaVersion {
        required: u32,
        actual: u32,
    },
    EmptyField {
        field: String,
    },
    FieldTooLong {
        field: String,
        max_bytes: usize,
        actual_bytes: usize,
    },
    ControlCharInField {
        field: String,
    },
    InvalidIsrcFormat {
        value: String,
        reason: String,
    },
    InvalidUpcFormat {
        value: String,
        reason: String,
    },
    InvalidBpm {
        reason: String,
    },
    InvalidMusicalKey {
        value: String,
    },
    InvalidCopyrightYear {
        year: u16,
    },
    InvalidTrackSequence {
        track_number: u16,
        total_tracks: u16,
        reason: String,
    },
    InvalidDiscSequence {
        disc_number: u16,
        total_discs: u16,
        reason: String,
    },
    TooManyCustomFields {
        max: usize,
        actual: usize,
    },
    InvalidCustomFieldKey {
        key: String,
        reason: String,
    },
    InvalidTemplate {
        reason: String,
    },
    PathTraversalDetected {
        value: String,
    },
    TooManyManifestEntries {
        max: usize,
        actual: usize,
    },
    DuplicateManifestPath {
        path: String,
    },
    InvalidDigestHex {
        field: String,
        required_len: usize,
        actual_len: usize,
    },
    JsonSyntax {
        position: usize,
        message: String,
    },
    JsonMissingField {
        field: String,
    },
    JsonTypeMismatch {
        field: String,
        required: String,
    },
    JsonDepthExceeded {
        max_depth: usize,
    },
}

impl fmt::Display for DeliveryMetadataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion { required, actual } => {
                write!(f, "不支持的模式版本：{actual}，当前仅支持版本 {required}")
            }
            Self::EmptyField { field } => {
                write!(f, "字段「{field}」不能为空")
            }
            Self::FieldTooLong {
                field,
                max_bytes,
                actual_bytes,
            } => {
                write!(
                    f,
                    "字段「{field}」长度超出上限：当前 {actual_bytes} 字节，最多允许 {max_bytes} 字节"
                )
            }
            Self::ControlCharInField { field } => {
                write!(f, "字段「{field}」包含非法控制字符")
            }
            Self::InvalidIsrcFormat { value, reason } => {
                write!(f, "ISRC 编码「{value}」格式无效：{reason}")
            }
            Self::InvalidUpcFormat { value, reason } => {
                write!(f, "UPC/EAN 条码「{value}」格式无效：{reason}")
            }
            Self::InvalidBpm { reason } => {
                write!(f, "BPM 数值无效：{reason}")
            }
            Self::InvalidMusicalKey { value } => {
                write!(
                    f,
                    "调性标识「{value}」无效，请使用如 C major 或 A minor 的标准格式"
                )
            }
            Self::InvalidCopyrightYear { year } => {
                write!(
                    f,
                    "版权年份 {year} 超出有效范围（{MIN_COPYRIGHT_YEAR} 至 {MAX_COPYRIGHT_YEAR}）"
                )
            }
            Self::InvalidTrackSequence {
                track_number,
                total_tracks,
                reason,
            } => {
                write!(
                    f,
                    "曲序信息无效（第 {track_number} 首，共 {total_tracks} 首）：{reason}"
                )
            }
            Self::InvalidDiscSequence {
                disc_number,
                total_discs,
                reason,
            } => {
                write!(
                    f,
                    "碟号信息无效（第 {disc_number} 张，共 {total_discs} 张）：{reason}"
                )
            }
            Self::TooManyCustomFields { max, actual } => {
                write!(
                    f,
                    "自定义字段数量超出上限：当前 {actual} 项，最多允许 {max} 项"
                )
            }
            Self::InvalidCustomFieldKey { key, reason } => {
                write!(f, "自定义字段键「{key}」无效：{reason}")
            }
            Self::InvalidTemplate { reason } => {
                write!(f, "文件命名模板无效：{reason}")
            }
            Self::PathTraversalDetected { value } => {
                write!(f, "检测到非法路径或路径穿越字符：「{value}」")
            }
            Self::TooManyManifestEntries { max, actual } => {
                write!(
                    f,
                    "归档清单条目数量超出上限：当前 {actual} 条，最多允许 {max} 条"
                )
            }
            Self::DuplicateManifestPath { path } => {
                write!(f, "归档清单存在重复路径：「{path}」")
            }
            Self::InvalidDigestHex {
                field,
                required_len,
                actual_len,
            } => {
                write!(
                    f,
                    "摘要字段「{field}」十六进制格式无效：当前长度 {actual_len}，期望长度 {required_len}"
                )
            }
            Self::JsonSyntax { position, message } => {
                write!(f, "JSON 语法错误（字节位置 {position}）：{message}")
            }
            Self::JsonMissingField { field } => {
                write!(f, "JSON 缺少必填字段：「{field}」")
            }
            Self::JsonTypeMismatch { field, required } => {
                write!(f, "JSON 字段「{field}」类型不匹配，期望：{required}")
            }
            Self::JsonDepthExceeded { max_depth } => {
                write!(f, "JSON 嵌套深度超过上限（最多 {max_depth} 层）")
            }
        }
    }
}

impl Error for DeliveryMetadataError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyRoot {
    C,
    CSharp,
    D,
    DSharp,
    E,
    F,
    FSharp,
    G,
    GSharp,
    A,
    ASharp,
    B,
}

impl KeyRoot {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::CSharp => "C#",
            Self::D => "D",
            Self::DSharp => "D#",
            Self::E => "E",
            Self::F => "F",
            Self::FSharp => "F#",
            Self::G => "G",
            Self::GSharp => "G#",
            Self::A => "A",
            Self::ASharp => "A#",
            Self::B => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyMode {
    Major,
    Minor,
}

impl KeyMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Major => "major",
            Self::Minor => "minor",
        }
    }

    pub fn short_suffix(self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MusicalKey {
    pub root: KeyRoot,
    pub mode: KeyMode,
}

impl MusicalKey {
    pub fn new(root: KeyRoot, mode: KeyMode) -> Self {
        Self { root, mode }
    }

    pub fn parse(raw: &str) -> Result<Self, DeliveryMetadataError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(DeliveryMetadataError::InvalidMusicalKey {
                value: raw.to_string(),
            });
        }

        let bytes = trimmed.as_bytes();
        let first = bytes[0].to_ascii_uppercase();
        let mut cursor = 1;
        let accidental = if cursor < bytes.len() {
            match bytes[cursor] {
                b'#' => {
                    cursor += 1;
                    Some('#')
                }
                b'b' | b'B' => {
                    cursor += 1;
                    Some('b')
                }
                _ => None,
            }
        } else {
            None
        };

        let root = match (first, accidental) {
            (b'C', None) => KeyRoot::C,
            (b'C', Some('#')) | (b'D', Some('b')) => KeyRoot::CSharp,
            (b'D', None) => KeyRoot::D,
            (b'D', Some('#')) | (b'E', Some('b')) => KeyRoot::DSharp,
            (b'E', None) => KeyRoot::E,
            (b'F', None) => KeyRoot::F,
            (b'F', Some('#')) | (b'G', Some('b')) => KeyRoot::FSharp,
            (b'G', None) => KeyRoot::G,
            (b'G', Some('#')) | (b'A', Some('b')) => KeyRoot::GSharp,
            (b'A', None) => KeyRoot::A,
            (b'A', Some('#')) | (b'B', Some('b')) => KeyRoot::ASharp,
            (b'B', None) => KeyRoot::B,
            _ => {
                return Err(DeliveryMetadataError::InvalidMusicalKey {
                    value: raw.to_string(),
                });
            }
        };

        let rest = trimmed[cursor..].trim();
        let lower = rest.to_ascii_lowercase();
        let mode = match lower.as_str() {
            "" | "maj" | "major" => KeyMode::Major,
            "m" | "min" | "minor" => KeyMode::Minor,
            _ => {
                return Err(DeliveryMetadataError::InvalidMusicalKey {
                    value: raw.to_string(),
                });
            }
        };

        Ok(Self { root, mode })
    }

    pub fn to_canonical_string(self) -> String {
        format!("{} {}", self.root.as_str(), self.mode.as_str())
    }

    pub fn to_short_code(self) -> String {
        format!("{}{}", self.root.as_str(), self.mode.short_suffix())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackSequence {
    pub track_number: u16,
    pub total_tracks: u16,
    pub disc_number: u16,
    pub total_discs: u16,
}

impl TrackSequence {
    pub fn single_track(track_number: u16) -> Self {
        Self {
            track_number,
            total_tracks: 0,
            disc_number: 1,
            total_discs: 0,
        }
    }

    pub fn validate(&self) -> Result<(), DeliveryMetadataError> {
        if self.track_number == 0 || self.track_number > MAX_TRACK_NUMBER {
            return Err(DeliveryMetadataError::InvalidTrackSequence {
                track_number: self.track_number,
                total_tracks: self.total_tracks,
                reason: format!("曲目编号必须在 1 至 {MAX_TRACK_NUMBER} 之间"),
            });
        }
        if self.total_tracks != 0 {
            if self.total_tracks > MAX_TRACK_NUMBER {
                return Err(DeliveryMetadataError::InvalidTrackSequence {
                    track_number: self.track_number,
                    total_tracks: self.total_tracks,
                    reason: format!("总曲目数不能超过 {MAX_TRACK_NUMBER}"),
                });
            }
            if self.track_number > self.total_tracks {
                return Err(DeliveryMetadataError::InvalidTrackSequence {
                    track_number: self.track_number,
                    total_tracks: self.total_tracks,
                    reason: "曲目编号不能大于总曲目数".to_string(),
                });
            }
        }
        if self.disc_number == 0 || self.disc_number > MAX_DISC_NUMBER {
            return Err(DeliveryMetadataError::InvalidDiscSequence {
                disc_number: self.disc_number,
                total_discs: self.total_discs,
                reason: format!("碟片编号必须在 1 至 {MAX_DISC_NUMBER} 之间"),
            });
        }
        if self.total_discs != 0 {
            if self.total_discs > MAX_DISC_NUMBER {
                return Err(DeliveryMetadataError::InvalidDiscSequence {
                    disc_number: self.disc_number,
                    total_discs: self.total_discs,
                    reason: format!("总碟片数不能超过 {MAX_DISC_NUMBER}"),
                });
            }
            if self.disc_number > self.total_discs {
                return Err(DeliveryMetadataError::InvalidDiscSequence {
                    disc_number: self.disc_number,
                    total_discs: self.total_discs,
                    reason: "碟片编号不能大于总碟片数".to_string(),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeliveryMetadata {
    pub schema_version: u32,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub sequence: TrackSequence,
    pub isrc: Option<String>,
    pub upc: Option<String>,
    pub bpm: Option<f64>,
    pub musical_key: Option<MusicalKey>,
    pub engineer: String,
    pub copyright_holder: String,
    pub copyright_year: Option<u16>,
    pub originator_ref: String,
    pub custom_fields: BTreeMap<String, String>,
}

impl DeliveryMetadata {
    pub fn validate(&self) -> Result<(), DeliveryMetadataError> {
        if self.schema_version != DELIVERY_METADATA_SCHEMA_VERSION {
            return Err(DeliveryMetadataError::UnsupportedSchemaVersion {
                required: DELIVERY_METADATA_SCHEMA_VERSION,
                actual: self.schema_version,
            });
        }

        validate_required_text("title", &self.title, MAX_TEXT_FIELD_BYTES)?;
        validate_required_text("artist", &self.artist, MAX_TEXT_FIELD_BYTES)?;
        validate_optional_text("album", &self.album, MAX_TEXT_FIELD_BYTES)?;
        validate_optional_text("engineer", &self.engineer, MAX_TEXT_FIELD_BYTES)?;
        validate_optional_text(
            "copyright_holder",
            &self.copyright_holder,
            MAX_LONG_TEXT_BYTES,
        )?;
        validate_optional_text(
            "originator_ref",
            &self.originator_ref,
            MAX_ORIGINATOR_REF_BYTES,
        )?;

        self.sequence.validate()?;

        if let Some(isrc) = &self.isrc {
            normalize_and_validate_isrc(isrc)?;
        }

        if let Some(upc) = &self.upc {
            normalize_and_validate_upc(upc)?;
        }

        if let Some(bpm) = self.bpm {
            validate_bpm(bpm)?;
        }

        if let Some(year) = self.copyright_year
            && !(MIN_COPYRIGHT_YEAR..=MAX_COPYRIGHT_YEAR).contains(&year)
        {
            return Err(DeliveryMetadataError::InvalidCopyrightYear { year });
        }

        if self.custom_fields.len() > MAX_CUSTOM_FIELDS {
            return Err(DeliveryMetadataError::TooManyCustomFields {
                max: MAX_CUSTOM_FIELDS,
                actual: self.custom_fields.len(),
            });
        }

        for (key, value) in &self.custom_fields {
            validate_custom_field_key(key)?;
            validate_optional_text(key, value, MAX_CUSTOM_VALUE_BYTES)?;
        }

        Ok(())
    }

    pub fn normalized(&self) -> Result<Self, DeliveryMetadataError> {
        self.validate()?;
        let isrc = match &self.isrc {
            Some(raw) => Some(normalize_and_validate_isrc(raw)?),
            None => None,
        };
        let upc = match &self.upc {
            Some(raw) => Some(normalize_and_validate_upc(raw)?),
            None => None,
        };
        let bpm = self.bpm.map(normalize_zero);
        Ok(Self {
            schema_version: self.schema_version,
            title: self.title.trim().to_string(),
            artist: self.artist.trim().to_string(),
            album: self.album.trim().to_string(),
            sequence: self.sequence,
            isrc,
            upc,
            bpm,
            musical_key: self.musical_key,
            engineer: self.engineer.trim().to_string(),
            copyright_holder: self.copyright_holder.trim().to_string(),
            copyright_year: self.copyright_year,
            originator_ref: self.originator_ref.trim().to_string(),
            custom_fields: self.custom_fields.clone(),
        })
    }

    pub fn to_canonical_json(&self) -> Result<String, DeliveryMetadataError> {
        let norm = self.normalized()?;
        let mut root = BTreeMap::new();
        root.insert("album".to_string(), JsonValue::Str(norm.album));
        root.insert("artist".to_string(), JsonValue::Str(norm.artist));
        root.insert(
            "bpm".to_string(),
            match norm.bpm {
                Some(v) => JsonValue::Num(normalize_zero(v)),
                None => JsonValue::Null,
            },
        );
        root.insert(
            "copyright_holder".to_string(),
            JsonValue::Str(norm.copyright_holder),
        );
        root.insert(
            "copyright_year".to_string(),
            match norm.copyright_year {
                Some(y) => JsonValue::Int(u64::from(y)),
                None => JsonValue::Null,
            },
        );
        let mut custom_obj = BTreeMap::new();
        for (k, v) in norm.custom_fields {
            custom_obj.insert(k, JsonValue::Str(v));
        }
        root.insert("custom_fields".to_string(), JsonValue::Object(custom_obj));
        root.insert(
            "disc_number".to_string(),
            JsonValue::Int(u64::from(norm.sequence.disc_number)),
        );
        root.insert("engineer".to_string(), JsonValue::Str(norm.engineer));
        root.insert(
            "extra_field_key".to_string(),
            JsonValue::Str(DELIVERY_METADATA_EXTRA_FIELD_KEY.to_string()),
        );
        root.insert(
            "isrc".to_string(),
            match norm.isrc {
                Some(v) => JsonValue::Str(v),
                None => JsonValue::Null,
            },
        );
        root.insert(
            "musical_key".to_string(),
            match norm.musical_key {
                Some(k) => JsonValue::Str(k.to_canonical_string()),
                None => JsonValue::Null,
            },
        );
        root.insert(
            "originator_ref".to_string(),
            JsonValue::Str(norm.originator_ref),
        );
        root.insert(
            "schema_version".to_string(),
            JsonValue::Int(u64::from(norm.schema_version)),
        );
        root.insert("title".to_string(), JsonValue::Str(norm.title));
        root.insert(
            "total_discs".to_string(),
            JsonValue::Int(u64::from(norm.sequence.total_discs)),
        );
        root.insert(
            "total_tracks".to_string(),
            JsonValue::Int(u64::from(norm.sequence.total_tracks)),
        );
        root.insert(
            "track_number".to_string(),
            JsonValue::Int(u64::from(norm.sequence.track_number)),
        );
        root.insert(
            "upc".to_string(),
            match norm.upc {
                Some(v) => JsonValue::Str(v),
                None => JsonValue::Null,
            },
        );
        Ok(encode_json_value(&JsonValue::Object(root)))
    }

    pub fn from_json_str(input: &str) -> Result<Self, DeliveryMetadataError> {
        let value = parse_json(input)?;
        let obj = require_object(&value, "$")?;
        let schema_version = require_u64(obj, "schema_version")? as u32;
        if schema_version != DELIVERY_METADATA_SCHEMA_VERSION {
            return Err(DeliveryMetadataError::UnsupportedSchemaVersion {
                required: DELIVERY_METADATA_SCHEMA_VERSION,
                actual: schema_version,
            });
        }
        let title = require_string(obj, "title")?;
        let artist = require_string(obj, "artist")?;
        let album = require_string(obj, "album")?;
        let track_number = require_u64(obj, "track_number")? as u16;
        let total_tracks = require_u64(obj, "total_tracks")? as u16;
        let disc_number = require_u64(obj, "disc_number")? as u16;
        let total_discs = require_u64(obj, "total_discs")? as u16;
        let isrc = require_optional_string(obj, "isrc")?;
        let upc = require_optional_string(obj, "upc")?;
        let bpm = require_optional_f64(obj, "bpm")?;
        let musical_key = match require_optional_string(obj, "musical_key")? {
            Some(s) => Some(MusicalKey::parse(&s)?),
            None => None,
        };
        let engineer = require_string(obj, "engineer")?;
        let copyright_holder = require_string(obj, "copyright_holder")?;
        let copyright_year = require_optional_u64(obj, "copyright_year")?.map(|y| y as u16);
        let originator_ref = require_string(obj, "originator_ref")?;
        let custom_val =
            obj.get("custom_fields")
                .ok_or_else(|| DeliveryMetadataError::JsonMissingField {
                    field: "custom_fields".to_string(),
                })?;
        let custom_map = require_object(custom_val, "custom_fields")?;
        let mut custom_fields = BTreeMap::new();
        for (k, v) in custom_map {
            match v {
                JsonValue::Str(s) => {
                    custom_fields.insert(k.clone(), s.clone());
                }
                _ => {
                    return Err(DeliveryMetadataError::JsonTypeMismatch {
                        field: format!("custom_fields.{k}"),
                        required: "字符串".to_string(),
                    });
                }
            }
        }
        let metadata = Self {
            schema_version,
            title,
            artist,
            album,
            sequence: TrackSequence {
                track_number,
                total_tracks,
                disc_number,
                total_discs,
            },
            isrc,
            upc,
            bpm,
            musical_key,
            engineer,
            copyright_holder,
            copyright_year,
            originator_ref,
            custom_fields,
        };
        metadata.normalized()
    }

    pub fn fingerprint_fnv1a64(&self) -> Result<u64, DeliveryMetadataError> {
        let canonical = self.to_canonical_json()?;
        Ok(fnv1a_64(canonical.as_bytes()))
    }

    pub fn fingerprint_fnv1a64_hex(&self) -> Result<String, DeliveryMetadataError> {
        Ok(format!("{:016x}", self.fingerprint_fnv1a64()?))
    }

    pub fn fingerprint_sha256_hex(&self) -> Result<String, DeliveryMetadataError> {
        let canonical = self.to_canonical_json()?;
        Ok(sha256_hex(canonical.as_bytes()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilenameTemplate {
    pub pattern: String,
}

impl FilenameTemplate {
    pub fn new(pattern: &str) -> Result<Self, DeliveryMetadataError> {
        let trimmed = pattern.trim();
        if trimmed.is_empty() {
            return Err(DeliveryMetadataError::InvalidTemplate {
                reason: "命名模板不能为空".to_string(),
            });
        }
        if trimmed.len() > MAX_TEMPLATE_BYTES {
            return Err(DeliveryMetadataError::InvalidTemplate {
                reason: format!("命名模板长度超过 {MAX_TEMPLATE_BYTES} 字节"),
            });
        }
        if contains_control_char(trimmed) {
            return Err(DeliveryMetadataError::InvalidTemplate {
                reason: "命名模板包含非法控制字符".to_string(),
            });
        }
        if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains("..") {
            return Err(DeliveryMetadataError::PathTraversalDetected {
                value: trimmed.to_string(),
            });
        }
        Ok(Self {
            pattern: trimmed.to_string(),
        })
    }
}

pub fn render_filename(
    template: &FilenameTemplate,
    metadata: &DeliveryMetadata,
    extension: &str,
) -> Result<String, DeliveryMetadataError> {
    let norm = metadata.normalized()?;
    let ext = extension.trim().trim_start_matches('.');
    if ext.is_empty() {
        return Err(DeliveryMetadataError::EmptyField {
            field: "extension".to_string(),
        });
    }
    if ext.contains('/') || ext.contains('\\') || ext.contains("..") || contains_control_char(ext) {
        return Err(DeliveryMetadataError::PathTraversalDetected {
            value: extension.to_string(),
        });
    }

    let mut rendered = String::new();
    let chars: Vec<char> = template.pattern.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{' {
            let mut end = i + 1;
            while end < chars.len() && chars[end] != '}' {
                end += 1;
            }
            if end >= chars.len() {
                return Err(DeliveryMetadataError::InvalidTemplate {
                    reason: "命名模板存在未闭合的占位符".to_string(),
                });
            }
            let token: String = chars[i + 1..end].iter().collect();
            let replacement = match token.as_str() {
                "track" => norm.sequence.track_number.to_string(),
                "track2" => format!("{:02}", norm.sequence.track_number),
                "track3" => format!("{:03}", norm.sequence.track_number),
                "disc" => norm.sequence.disc_number.to_string(),
                "title" => norm.title.clone(),
                "artist" => norm.artist.clone(),
                "album" => norm.album.clone(),
                "isrc" => match norm.isrc.as_deref() {
                    Some(v) => v.to_string(),
                    None => String::new(),
                },
                "upc" => match norm.upc.as_deref() {
                    Some(v) => v.to_string(),
                    None => String::new(),
                },
                "bpm" => match norm.bpm {
                    Some(v) => format!("{:.0}", normalize_zero(v)),
                    None => String::new(),
                },
                "key" => match norm.musical_key {
                    Some(k) => k.to_short_code(),
                    None => String::new(),
                },
                "year" => match norm.copyright_year {
                    Some(y) => y.to_string(),
                    None => String::new(),
                },
                "ext" => ext.to_string(),
                _ => {
                    return Err(DeliveryMetadataError::InvalidTemplate {
                        reason: format!("未知占位符：{{{token}}}"),
                    });
                }
            };
            if replacement.contains("..")
                || replacement.contains('/')
                || replacement.contains('\\')
                || replacement.contains('\0')
            {
                return Err(DeliveryMetadataError::PathTraversalDetected { value: replacement });
            }
            rendered.push_str(&replacement);
            i = end + 1;
        } else if chars[i] == '}' {
            return Err(DeliveryMetadataError::InvalidTemplate {
                reason: "命名模板存在多余的右花括号".to_string(),
            });
        } else {
            rendered.push(chars[i]);
            i += 1;
        }
    }

    validate_single_filename(&rendered)?;
    Ok(rendered)
}

pub fn validate_single_filename(name: &str) -> Result<(), DeliveryMetadataError> {
    if name.is_empty() {
        return Err(DeliveryMetadataError::EmptyField {
            field: "filename".to_string(),
        });
    }
    if name.len() > MAX_RENDERED_FILENAME_BYTES {
        return Err(DeliveryMetadataError::FieldTooLong {
            field: "filename".to_string(),
            max_bytes: MAX_RENDERED_FILENAME_BYTES,
            actual_bytes: name.len(),
        });
    }
    if contains_control_char(name)
        || name == "."
        || name == ".."
        || name.contains("..")
        || name.contains('/')
        || name.contains('\\')
        || name.ends_with('.')
        || name.ends_with(' ')
        || name.starts_with(' ')
    {
        return Err(DeliveryMetadataError::PathTraversalDetected {
            value: name.to_string(),
        });
    }
    for ch in name.chars() {
        if matches!(ch, ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            return Err(DeliveryMetadataError::PathTraversalDetected {
                value: name.to_string(),
            });
        }
    }
    let stem = match name.split('.').next() {
        Some(s) => s,
        None => name,
    };
    if is_windows_reserved_name(stem) {
        return Err(DeliveryMetadataError::PathTraversalDetected {
            value: name.to_string(),
        });
    }
    Ok(())
}

pub fn validate_safe_relative_path(path: &str) -> Result<String, DeliveryMetadataError> {
    if path.is_empty() {
        return Err(DeliveryMetadataError::EmptyField {
            field: "relative_path".to_string(),
        });
    }
    if path.len() > MAX_RELATIVE_PATH_BYTES {
        return Err(DeliveryMetadataError::FieldTooLong {
            field: "relative_path".to_string(),
            max_bytes: MAX_RELATIVE_PATH_BYTES,
            actual_bytes: path.len(),
        });
    }
    if contains_control_char(path)
        || path.starts_with('/')
        || path.ends_with('/')
        || path.contains('\\')
        || path.contains(':')
    {
        return Err(DeliveryMetadataError::PathTraversalDetected {
            value: path.to_string(),
        });
    }
    let mut normalized_parts = Vec::new();
    for segment in path.split('/') {
        validate_single_filename(segment)?;
        normalized_parts.push(segment);
    }
    Ok(normalized_parts.join("/"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveEntry {
    pub relative_path: String,
    pub byte_size: u64,
    pub fnv1a64_hex: String,
    pub sha256_hex: String,
    pub format_label: String,
}

impl ArchiveEntry {
    pub fn from_payload(
        relative_path: &str,
        payload: &[u8],
        format_label: &str,
    ) -> Result<Self, DeliveryMetadataError> {
        let safe_path = validate_safe_relative_path(relative_path)?;
        validate_required_text("format_label", format_label, MAX_TEXT_FIELD_BYTES)?;
        Ok(Self {
            relative_path: safe_path,
            byte_size: payload.len() as u64,
            fnv1a64_hex: fnv1a_64_hex(payload),
            sha256_hex: sha256_hex(payload),
            format_label: format_label.trim().to_string(),
        })
    }

    pub fn validate(&self) -> Result<(), DeliveryMetadataError> {
        validate_safe_relative_path(&self.relative_path)?;
        validate_required_text("format_label", &self.format_label, MAX_TEXT_FIELD_BYTES)?;
        validate_hex_digest("fnv1a64_hex", &self.fnv1a64_hex, 16)?;
        validate_hex_digest("sha256_hex", &self.sha256_hex, 64)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveManifest {
    pub schema_version: u32,
    pub extra_field_key: String,
    pub entries: Vec<ArchiveEntry>,
    pub total_bytes: u64,
    pub manifest_fnv1a64: u64,
    pub manifest_fnv1a64_hex: String,
    pub manifest_sha256_hex: String,
}

pub fn build_archive_manifest(
    mut entries: Vec<ArchiveEntry>,
) -> Result<ArchiveManifest, DeliveryMetadataError> {
    if entries.len() > MAX_MANIFEST_ENTRIES {
        return Err(DeliveryMetadataError::TooManyManifestEntries {
            max: MAX_MANIFEST_ENTRIES,
            actual: entries.len(),
        });
    }
    let mut seen = BTreeSet::new();
    for entry in &entries {
        entry.validate()?;
        if !seen.insert(entry.relative_path.clone()) {
            return Err(DeliveryMetadataError::DuplicateManifestPath {
                path: entry.relative_path.clone(),
            });
        }
    }
    entries.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));

    let mut total_bytes: u64 = 0;
    let mut digest_input = String::new();
    for entry in &entries {
        total_bytes = total_bytes.saturating_add(entry.byte_size);
        digest_input.push_str(&entry.relative_path);
        digest_input.push('|');
        digest_input.push_str(&entry.byte_size.to_string());
        digest_input.push('|');
        digest_input.push_str(&entry.fnv1a64_hex.to_ascii_lowercase());
        digest_input.push('|');
        digest_input.push_str(&entry.sha256_hex.to_ascii_lowercase());
        digest_input.push('|');
        digest_input.push_str(&entry.format_label);
        digest_input.push('\n');
    }

    let manifest_fnv1a64 = fnv1a_64(digest_input.as_bytes());
    let manifest_fnv1a64_hex = format!("{manifest_fnv1a64:016x}");
    let manifest_sha256_hex = sha256_hex(digest_input.as_bytes());

    Ok(ArchiveManifest {
        schema_version: DELIVERY_METADATA_SCHEMA_VERSION,
        extra_field_key: DELIVERY_METADATA_EXTRA_FIELD_KEY.to_string(),
        entries,
        total_bytes,
        manifest_fnv1a64,
        manifest_fnv1a64_hex,
        manifest_sha256_hex,
    })
}

impl ArchiveManifest {
    pub fn to_canonical_json(&self) -> Result<String, DeliveryMetadataError> {
        let rebuilt = build_archive_manifest(self.entries.clone())?;
        let mut arr = Vec::with_capacity(rebuilt.entries.len());
        for entry in rebuilt.entries {
            let mut item = BTreeMap::new();
            item.insert("byte_size".to_string(), JsonValue::Int(entry.byte_size));
            item.insert(
                "fnv1a64_hex".to_string(),
                JsonValue::Str(entry.fnv1a64_hex.to_ascii_lowercase()),
            );
            item.insert(
                "format_label".to_string(),
                JsonValue::Str(entry.format_label),
            );
            item.insert(
                "relative_path".to_string(),
                JsonValue::Str(entry.relative_path),
            );
            item.insert(
                "sha256_hex".to_string(),
                JsonValue::Str(entry.sha256_hex.to_ascii_lowercase()),
            );
            arr.push(JsonValue::Object(item));
        }

        let mut root = BTreeMap::new();
        root.insert("entries".to_string(), JsonValue::Array(arr));
        root.insert(
            "extra_field_key".to_string(),
            JsonValue::Str(rebuilt.extra_field_key),
        );
        root.insert(
            "manifest_fnv1a64_hex".to_string(),
            JsonValue::Str(rebuilt.manifest_fnv1a64_hex),
        );
        root.insert(
            "manifest_sha256_hex".to_string(),
            JsonValue::Str(rebuilt.manifest_sha256_hex),
        );
        root.insert(
            "schema_version".to_string(),
            JsonValue::Int(u64::from(rebuilt.schema_version)),
        );
        root.insert(
            "total_bytes".to_string(),
            JsonValue::Int(rebuilt.total_bytes),
        );
        Ok(encode_json_value(&JsonValue::Object(root)))
    }

    pub fn from_json_str(input: &str) -> Result<Self, DeliveryMetadataError> {
        let value = parse_json(input)?;
        let obj = require_object(&value, "$")?;
        let schema_version = require_u64(obj, "schema_version")? as u32;
        if schema_version != DELIVERY_METADATA_SCHEMA_VERSION {
            return Err(DeliveryMetadataError::UnsupportedSchemaVersion {
                required: DELIVERY_METADATA_SCHEMA_VERSION,
                actual: schema_version,
            });
        }
        let entries_val =
            obj.get("entries")
                .ok_or_else(|| DeliveryMetadataError::JsonMissingField {
                    field: "entries".to_string(),
                })?;
        let arr = match entries_val {
            JsonValue::Array(items) => items,
            _ => {
                return Err(DeliveryMetadataError::JsonTypeMismatch {
                    field: "entries".to_string(),
                    required: "数组".to_string(),
                });
            }
        };
        let mut entries = Vec::with_capacity(arr.len());
        for (idx, item) in arr.iter().enumerate() {
            let item_obj = require_object(item, &format!("entries[{idx}]"))?;
            entries.push(ArchiveEntry {
                relative_path: require_string(item_obj, "relative_path")?,
                byte_size: require_u64(item_obj, "byte_size")?,
                fnv1a64_hex: require_string(item_obj, "fnv1a64_hex")?,
                sha256_hex: require_string(item_obj, "sha256_hex")?,
                format_label: require_string(item_obj, "format_label")?,
            });
        }
        build_archive_manifest(entries)
    }
}

pub fn normalize_and_validate_isrc(raw: &str) -> Result<String, DeliveryMetadataError> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let bytes = cleaned.as_bytes();
    if bytes.len() != 12 {
        return Err(DeliveryMetadataError::InvalidIsrcFormat {
            value: raw.to_string(),
            reason: "去除连字符后必须恰好为 12 位字符".to_string(),
        });
    }
    if !bytes[0].is_ascii_uppercase() || !bytes[1].is_ascii_uppercase() {
        return Err(DeliveryMetadataError::InvalidIsrcFormat {
            value: raw.to_string(),
            reason: "前 2 位国家代码必须为大写英文字母".to_string(),
        });
    }
    for &b in &bytes[2..5] {
        if !b.is_ascii_uppercase() && !b.is_ascii_digit() {
            return Err(DeliveryMetadataError::InvalidIsrcFormat {
                value: raw.to_string(),
                reason: "第 3 至 5 位注册者代码必须为英文字母或数字".to_string(),
            });
        }
    }
    for &b in &bytes[5..12] {
        if !b.is_ascii_digit() {
            return Err(DeliveryMetadataError::InvalidIsrcFormat {
                value: raw.to_string(),
                reason: "后 7 位年份与指定代码必须全部为数字".to_string(),
            });
        }
    }
    Ok(cleaned)
}

pub fn normalize_and_validate_upc(raw: &str) -> Result<String, DeliveryMetadataError> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| *c != '-' && *c != ' ')
        .collect();
    if cleaned.len() != 12 && cleaned.len() != 13 {
        return Err(DeliveryMetadataError::InvalidUpcFormat {
            value: raw.to_string(),
            reason: "长度必须为 12 位（UPC-A）或 13 位（EAN-13）数字".to_string(),
        });
    }
    let mut digits = Vec::with_capacity(cleaned.len());
    for b in cleaned.bytes() {
        if !b.is_ascii_digit() {
            return Err(DeliveryMetadataError::InvalidUpcFormat {
                value: raw.to_string(),
                reason: "条码中不能包含非数字字符".to_string(),
            });
        }
        digits.push(u32::from(b - b'0'));
    }
    let check_idx = digits.len() - 1;
    let mut sum = 0u32;
    for (idx, &d) in digits[..check_idx].iter().enumerate() {
        let weight = if digits.len() == 12 {
            if idx % 2 == 0 { 3 } else { 1 }
        } else if idx % 2 == 0 {
            1
        } else {
            3
        };
        sum += d * weight;
    }
    let required = (10 - (sum % 10)) % 10;
    if digits[check_idx] != required {
        return Err(DeliveryMetadataError::InvalidUpcFormat {
            value: raw.to_string(),
            reason: format!("校验位错误：期望 {required}，实际 {}", digits[check_idx]),
        });
    }
    Ok(cleaned)
}

pub fn validate_bpm(bpm: f64) -> Result<(), DeliveryMetadataError> {
    if !bpm.is_finite() {
        return Err(DeliveryMetadataError::InvalidBpm {
            reason: "不能为 NaN 或无穷大".to_string(),
        });
    }
    if !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(DeliveryMetadataError::InvalidBpm {
            reason: format!("必须处于 {MIN_BPM:.0} 至 {MAX_BPM:.0} 范围内"),
        });
    }
    Ok(())
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn fnv1a_64_hex(bytes: &[u8]) -> String {
    format!("{:016x}", fnv1a_64(bytes))
}

pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut h = SHA256_INIT;
    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(bytes.len() + 72);
    padded.extend_from_slice(bytes);
    padded.push(0x80);
    while (padded.len() + 8) % 64 != 0 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut chunk_idx = 0;
    while chunk_idx < padded.len() {
        let chunk = &padded[chunk_idx..chunk_idx + 64];
        let mut w = [0u32; 64];
        for i in 0..16 {
            let base = i * 4;
            w[i] = u32::from_be_bytes([
                chunk[base],
                chunk[base + 1],
                chunk[base + 2],
                chunk[base + 3],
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

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);

        chunk_idx += 64;
    }

    let mut out = [0u8; 32];
    for (i, &word) in h.iter().enumerate() {
        let b = word.to_be_bytes();
        out[i * 4..i * 4 + 4].copy_from_slice(&b);
    }
    out
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = sha256(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn contains_control_char(value: &str) -> bool {
    value.chars().any(|c| c.is_control())
}

fn validate_required_text(
    field: &str,
    value: &str,
    max_bytes: usize,
) -> Result<(), DeliveryMetadataError> {
    if value.trim().is_empty() {
        return Err(DeliveryMetadataError::EmptyField {
            field: field.to_string(),
        });
    }
    validate_optional_text(field, value, max_bytes)
}

fn validate_optional_text(
    field: &str,
    value: &str,
    max_bytes: usize,
) -> Result<(), DeliveryMetadataError> {
    if value.len() > max_bytes {
        return Err(DeliveryMetadataError::FieldTooLong {
            field: field.to_string(),
            max_bytes,
            actual_bytes: value.len(),
        });
    }
    if contains_control_char(value) {
        return Err(DeliveryMetadataError::ControlCharInField {
            field: field.to_string(),
        });
    }
    Ok(())
}

fn validate_custom_field_key(key: &str) -> Result<(), DeliveryMetadataError> {
    if key.is_empty() {
        return Err(DeliveryMetadataError::InvalidCustomFieldKey {
            key: key.to_string(),
            reason: "键名不能为空".to_string(),
        });
    }
    if key.len() > MAX_CUSTOM_KEY_BYTES {
        return Err(DeliveryMetadataError::InvalidCustomFieldKey {
            key: key.to_string(),
            reason: format!("键名长度不能超过 {MAX_CUSTOM_KEY_BYTES} 字节"),
        });
    }
    if !key
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
    {
        return Err(DeliveryMetadataError::InvalidCustomFieldKey {
            key: key.to_string(),
            reason: "键名仅允许 ASCII 字母、数字、下划线、短横线或点号".to_string(),
        });
    }
    Ok(())
}

fn validate_hex_digest(
    field: &str,
    value: &str,
    required_len: usize,
) -> Result<(), DeliveryMetadataError> {
    if value.len() != required_len || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(DeliveryMetadataError::InvalidDigestHex {
            field: field.to_string(),
            required_len,
            actual_len: value.len(),
        });
    }
    Ok(())
}

fn is_windows_reserved_name(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

#[derive(Debug, Clone, PartialEq)]
enum JsonValue {
    Null,
    Bool(bool),
    Int(u64),
    Num(f64),
    Str(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

fn encode_json_value(value: &JsonValue) -> String {
    let mut out = String::new();
    write_json_value(value, &mut out);
    out
}

fn write_json_value(value: &JsonValue, out: &mut String) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Int(n) => out.push_str(&n.to_string()),
        JsonValue::Num(v) => {
            let clean = normalize_zero(*v);
            out.push_str(&format!("{clean}"));
        }
        JsonValue::Str(s) => write_json_string(s, out),
        JsonValue::Array(items) => {
            out.push('[');
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_json_value(item, out);
            }
            out.push(']');
        }
        JsonValue::Object(map) => {
            out.push('{');
            for (idx, (k, v)) in map.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_json_string(k, out);
                out.push(':');
                write_json_value(v, out);
            }
            out.push('}');
        }
    }
}

fn write_json_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

struct JsonParser<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

fn parse_json(input: &str) -> Result<JsonValue, DeliveryMetadataError> {
    let mut parser = JsonParser {
        input,
        bytes: input.as_bytes(),
        pos: 0,
    };
    parser.skip_ws();
    let value = parser.parse_value(0)?;
    parser.skip_ws();
    if parser.pos < parser.bytes.len() {
        return Err(DeliveryMetadataError::JsonSyntax {
            position: parser.pos,
            message: "JSON 文档末尾存在多余字符".to_string(),
        });
    }
    Ok(value)
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, DeliveryMetadataError> {
        if depth > MAX_JSON_DEPTH {
            return Err(DeliveryMetadataError::JsonDepthExceeded {
                max_depth: MAX_JSON_DEPTH,
            });
        }
        self.skip_ws();
        match self.peek() {
            Some(b'n') => self.parse_literal("null", JsonValue::Null),
            Some(b't') => self.parse_literal("true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_literal("false", JsonValue::Bool(false)),
            Some(b'"') => Ok(JsonValue::Str(self.parse_string()?)),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            Some(_) => Err(DeliveryMetadataError::JsonSyntax {
                position: self.pos,
                message: "非法的 JSON 值起始字符".to_string(),
            }),
            None => Err(DeliveryMetadataError::JsonSyntax {
                position: self.pos,
                message: "JSON 输入意外结束".to_string(),
            }),
        }
    }

    fn parse_literal(
        &mut self,
        literal: &str,
        value: JsonValue,
    ) -> Result<JsonValue, DeliveryMetadataError> {
        if self.bytes[self.pos..].starts_with(literal.as_bytes()) {
            self.pos += literal.len();
            Ok(value)
        } else {
            Err(DeliveryMetadataError::JsonSyntax {
                position: self.pos,
                message: format!("期望字面量 {literal}"),
            })
        }
    }

    fn parse_string(&mut self) -> Result<String, DeliveryMetadataError> {
        let start = self.pos;
        if self.peek() != Some(b'"') {
            return Err(DeliveryMetadataError::JsonSyntax {
                position: self.pos,
                message: "期望双引号开头字符串".to_string(),
            });
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = self
                    .peek()
                    .ok_or_else(|| DeliveryMetadataError::JsonSyntax {
                        position: self.pos,
                        message: "转义序列未完整结束".to_string(),
                    })?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{08}'),
                    b'f' => out.push('\u{0c}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if !self.bytes[self.pos..].starts_with(b"\\u") {
                                return Err(DeliveryMetadataError::JsonSyntax {
                                    position: self.pos,
                                    message: "高代理项缺少配对的低代理项".to_string(),
                                });
                            }
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(DeliveryMetadataError::JsonSyntax {
                                    position: self.pos,
                                    message: "低代理项编码范围无效".to_string(),
                                });
                            }
                            let combined = 0x10000
                                + ((u32::from(code) - 0xD800) << 10)
                                + (u32::from(low) - 0xDC00);
                            let ch = char::from_u32(combined).ok_or_else(|| {
                                DeliveryMetadataError::JsonSyntax {
                                    position: self.pos,
                                    message: "代理项组合不是有效的 Unicode 字符".to_string(),
                                }
                            })?;
                            out.push(ch);
                        } else if (0xDC00..=0xDFFF).contains(&code) {
                            return Err(DeliveryMetadataError::JsonSyntax {
                                position: self.pos,
                                message: "检测到孤立的低代理项".to_string(),
                            });
                        } else {
                            let ch = char::from_u32(u32::from(code)).ok_or_else(|| {
                                DeliveryMetadataError::JsonSyntax {
                                    position: self.pos,
                                    message: "Unicode 转义编码无效".to_string(),
                                }
                            })?;
                            out.push(ch);
                        }
                    }
                    _ => {
                        return Err(DeliveryMetadataError::JsonSyntax {
                            position: self.pos,
                            message: "不支持的 JSON 转义字符".to_string(),
                        });
                    }
                }
            } else if b < 0x20 {
                return Err(DeliveryMetadataError::JsonSyntax {
                    position: self.pos,
                    message: "JSON 字符串包含未转义的控制字符".to_string(),
                });
            } else {
                let slice = &self.input[self.pos..];
                let ch = slice
                    .chars()
                    .next()
                    .ok_or_else(|| DeliveryMetadataError::JsonSyntax {
                        position: self.pos,
                        message: "UTF-8 字符串解码失败".to_string(),
                    })?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err(DeliveryMetadataError::JsonSyntax {
            position: start,
            message: "字符串缺少闭合双引号".to_string(),
        })
    }

    fn parse_hex4(&mut self) -> Result<u16, DeliveryMetadataError> {
        if self.pos + 4 > self.bytes.len() {
            return Err(DeliveryMetadataError::JsonSyntax {
                position: self.pos,
                message: "Unicode 转义长度不足 4 位十六进制".to_string(),
            });
        }
        let slice = &self.input[self.pos..self.pos + 4];
        self.pos += 4;
        u16::from_str_radix(slice, 16).map_err(|_| DeliveryMetadataError::JsonSyntax {
            position: self.pos - 4,
            message: "Unicode 转义包含非十六进制字符".to_string(),
        })
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, DeliveryMetadataError> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            let item = self.parse_value(depth)?;
            items.push(item);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => {
                    return Err(DeliveryMetadataError::JsonSyntax {
                        position: self.pos,
                        message: "数组元素后期望逗号或右方括号".to_string(),
                    });
                }
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, DeliveryMetadataError> {
        self.pos += 1;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(DeliveryMetadataError::JsonSyntax {
                    position: self.pos,
                    message: "对象键名后期望冒号".to_string(),
                });
            }
            self.pos += 1;
            let value = self.parse_value(depth)?;
            map.insert(key, value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(map));
                }
                _ => {
                    return Err(DeliveryMetadataError::JsonSyntax {
                        position: self.pos,
                        message: "对象键值对后期望逗号或右花括号".to_string(),
                    });
                }
            }
        }
    }

    fn parse_number(&mut self) -> Result<JsonValue, DeliveryMetadataError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digit_start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == digit_start {
            return Err(DeliveryMetadataError::JsonSyntax {
                position: start,
                message: "数字字面量缺少整数部分".to_string(),
            });
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            let frac_start = self.pos;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if self.pos == frac_start {
                return Err(DeliveryMetadataError::JsonSyntax {
                    position: start,
                    message: "小数点后缺少数字".to_string(),
                });
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if self.pos == exp_start {
                return Err(DeliveryMetadataError::JsonSyntax {
                    position: start,
                    message: "指数部分缺少数字".to_string(),
                });
            }
        }
        let slice = &self.input[start..self.pos];
        if !is_float && !slice.starts_with('-') {
            if let Ok(n) = slice.parse::<u64>() {
                return Ok(JsonValue::Int(n));
            }
        }
        let f = slice
            .parse::<f64>()
            .map_err(|_| DeliveryMetadataError::JsonSyntax {
                position: start,
                message: "数字解析失败".to_string(),
            })?;
        if !f.is_finite() {
            return Err(DeliveryMetadataError::JsonSyntax {
                position: start,
                message: "JSON 数字不能为非有限值".to_string(),
            });
        }
        Ok(JsonValue::Num(normalize_zero(f)))
    }
}

fn require_object<'a>(
    value: &'a JsonValue,
    field: &str,
) -> Result<&'a BTreeMap<String, JsonValue>, DeliveryMetadataError> {
    match value {
        JsonValue::Object(map) => Ok(map),
        _ => Err(DeliveryMetadataError::JsonTypeMismatch {
            field: field.to_string(),
            required: "对象".to_string(),
        }),
    }
}

fn require_string(
    obj: &BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<String, DeliveryMetadataError> {
    match obj.get(field) {
        Some(JsonValue::Str(s)) => Ok(s.clone()),
        Some(_) => Err(DeliveryMetadataError::JsonTypeMismatch {
            field: field.to_string(),
            required: "字符串".to_string(),
        }),
        None => Err(DeliveryMetadataError::JsonMissingField {
            field: field.to_string(),
        }),
    }
}

fn require_optional_string(
    obj: &BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<Option<String>, DeliveryMetadataError> {
    match obj.get(field) {
        Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Str(s)) => Ok(Some(s.clone())),
        Some(_) => Err(DeliveryMetadataError::JsonTypeMismatch {
            field: field.to_string(),
            required: "字符串或 null".to_string(),
        }),
        None => Err(DeliveryMetadataError::JsonMissingField {
            field: field.to_string(),
        }),
    }
}

fn require_u64(
    obj: &BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<u64, DeliveryMetadataError> {
    match obj.get(field) {
        Some(JsonValue::Int(n)) => Ok(*n),
        Some(_) => Err(DeliveryMetadataError::JsonTypeMismatch {
            field: field.to_string(),
            required: "非负整数".to_string(),
        }),
        None => Err(DeliveryMetadataError::JsonMissingField {
            field: field.to_string(),
        }),
    }
}

fn require_optional_u64(
    obj: &BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<Option<u64>, DeliveryMetadataError> {
    match obj.get(field) {
        Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Int(n)) => Ok(Some(*n)),
        Some(_) => Err(DeliveryMetadataError::JsonTypeMismatch {
            field: field.to_string(),
            required: "非负整数或 null".to_string(),
        }),
        None => Err(DeliveryMetadataError::JsonMissingField {
            field: field.to_string(),
        }),
    }
}

fn require_optional_f64(
    obj: &BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<Option<f64>, DeliveryMetadataError> {
    match obj.get(field) {
        Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Num(v)) => Ok(Some(normalize_zero(*v))),
        Some(JsonValue::Int(n)) => Ok(Some(*n as f64)),
        Some(_) => Err(DeliveryMetadataError::JsonTypeMismatch {
            field: field.to_string(),
            required: "有限浮点数或 null".to_string(),
        }),
        None => Err(DeliveryMetadataError::JsonMissingField {
            field: field.to_string(),
        }),
    }
}

#[cfg(test)]
mod tests;
