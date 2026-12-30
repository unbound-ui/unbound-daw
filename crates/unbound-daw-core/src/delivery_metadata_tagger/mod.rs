use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_TITLE_BYTES: usize = 128;
pub const MAX_ARTIST_BYTES: usize = 128;
pub const MAX_ALBUM_BYTES: usize = 128;
pub const MAX_COPYRIGHT_BYTES: usize = 256;
pub const MAX_PUBLISHER_BYTES: usize = 128;
pub const MAX_GENRE_BYTES: usize = 64;
pub const MAX_COMMENT_BYTES: usize = 512;
pub const MAX_KEY_BYTES: usize = 16;
pub const MAX_CUSTOM_TAGS: usize = 32;
pub const MAX_CUSTOM_TAG_KEY_BYTES: usize = 64;
pub const MAX_CUSTOM_TAG_VALUE_BYTES: usize = 256;
pub const MAX_JSON_BYTES: usize = 65_536;
pub const MIN_BPM_CENTI: u32 = 2_000;
pub const MAX_BPM_CENTI: u32 = 40_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetadataError {
    EmptyField {
        field: &'static str,
    },
    FieldTooLong {
        field: &'static str,
        max_bytes: usize,
        actual_bytes: usize,
    },
    ControlCharacter {
        field: &'static str,
    },
    InvalidIsrc {
        value: String,
        reason: &'static str,
    },
    InvalidUpc {
        value: String,
        reason: &'static str,
    },
    InvalidCopyright {
        value: String,
        reason: &'static str,
    },
    InvalidBpm {
        bpm_centi: u32,
    },
    InvalidBpmFloat,
    InvalidMusicalKey {
        value: String,
    },
    TooManyCustomTags {
        max: usize,
        actual: usize,
    },
    DuplicateCustomTag {
        key: String,
    },
    InvalidCustomTagKey {
        key: String,
        reason: &'static str,
    },
    InvalidFormat {
        value: String,
    },
    JsonPayloadTooLarge {
        max_bytes: usize,
        actual_bytes: usize,
    },
    JsonSyntaxError {
        position: usize,
        reason: &'static str,
    },
    JsonUnknownField {
        field: String,
    },
    JsonDuplicateField {
        field: String,
    },
    JsonMissingField {
        field: &'static str,
    },
    JsonInvalidValue {
        field: &'static str,
        reason: &'static str,
    },
    UnsupportedSchemaVersion {
        required_version: u32,
        actual_version: u32,
    },
}

impl fmt::Display for MetadataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => {
                write!(f, "字段“{field}”不能为空")
            }
            Self::FieldTooLong {
                field,
                max_bytes,
                actual_bytes,
            } => {
                write!(
                    f,
                    "字段“{field}”的 UTF-8 字节长度超出上限（上限 {max_bytes} 字节，实际 {actual_bytes} 字节）"
                )
            }
            Self::ControlCharacter { field } => {
                write!(f, "字段“{field}”包含非法控制字符")
            }
            Self::InvalidIsrc { value, reason } => {
                write!(f, "ISRC 编码“{value}”无效：{reason}")
            }
            Self::InvalidUpc { value, reason } => {
                write!(f, "UPC/EAN 编码“{value}”无效：{reason}")
            }
            Self::InvalidCopyright { value, reason } => {
                write!(f, "版权声明“{value}”无效：{reason}")
            }
            Self::InvalidBpm { bpm_centi } => {
                let whole = bpm_centi / 100;
                let frac = bpm_centi % 100;
                write!(
                    f,
                    "BPM 数值 {whole}.{frac:02} 超出允许范围（20.00 至 400.00）"
                )
            }
            Self::InvalidBpmFloat => {
                write!(f, "BPM 数值必须为有限实数且在 20.00 至 400.00 之间")
            }
            Self::InvalidMusicalKey { value } => {
                write!(f, "调性标识“{value}”无法识别")
            }
            Self::TooManyCustomTags { max, actual } => {
                write!(
                    f,
                    "自定义标签数量超出上限（上限 {max} 个，实际 {actual} 个）"
                )
            }
            Self::DuplicateCustomTag { key } => {
                write!(f, "存在重复的自定义标签键“{key}”")
            }
            Self::InvalidCustomTagKey { key, reason } => {
                write!(f, "自定义标签键“{key}”无效：{reason}")
            }
            Self::InvalidFormat { value } => {
                write!(f, "不支持的交付音频格式“{value}”")
            }
            Self::JsonPayloadTooLarge {
                max_bytes,
                actual_bytes,
            } => {
                write!(
                    f,
                    "JSON 数据体积超出上限（上限 {max_bytes} 字节，实际 {actual_bytes} 字节）"
                )
            }
            Self::JsonSyntaxError { position, reason } => {
                write!(f, "JSON 语法错误（字节偏移 {position}）：{reason}")
            }
            Self::JsonUnknownField { field } => {
                write!(f, "JSON 包含未知字段“{field}”")
            }
            Self::JsonDuplicateField { field } => {
                write!(f, "JSON 包含重复字段“{field}”")
            }
            Self::JsonMissingField { field } => {
                write!(f, "JSON 缺少必填字段“{field}”")
            }
            Self::JsonInvalidValue { field, reason } => {
                write!(f, "JSON 字段“{field}”取值无效：{reason}")
            }
            Self::UnsupportedSchemaVersion {
                required_version,
                actual_version,
            } => {
                write!(
                    f,
                    "不支持的数据结构版本 {actual_version}（当前仅支持版本 {required_version}）"
                )
            }
        }
    }
}

impl Error for MetadataError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeliveryFormat {
    WavBwf,
    Flac,
    Mp3Id3v2,
    AacMp4,
    OggVorbis,
}

impl DeliveryFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WavBwf => "wav_bwf",
            Self::Flac => "flac",
            Self::Mp3Id3v2 => "mp3_id3v2",
            Self::AacMp4 => "aac_mp4",
            Self::OggVorbis => "ogg_vorbis",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, MetadataError> {
        let normalized = raw.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "wav_bwf" | "wav" | "bwf" => Ok(Self::WavBwf),
            "flac" => Ok(Self::Flac),
            "mp3_id3v2" | "mp3" | "id3v2" => Ok(Self::Mp3Id3v2),
            "aac_mp4" | "aac" | "m4a" | "mp4" => Ok(Self::AacMp4),
            "ogg_vorbis" | "ogg" | "vorbis" => Ok(Self::OggVorbis),
            _ => Err(MetadataError::InvalidFormat {
                value: raw.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PitchClass {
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

impl PitchClass {
    pub fn as_sharp_str(self) -> &'static str {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicalMode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalKey {
    pub pitch: PitchClass,
    pub mode: MusicalMode,
}

impl MusicalKey {
    pub fn parse(raw: &str) -> Result<Self, MetadataError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MetadataError::InvalidMusicalKey {
                value: raw.to_string(),
            });
        }
        if trimmed.len() > MAX_KEY_BYTES {
            return Err(MetadataError::FieldTooLong {
                field: "musical_key",
                max_bytes: MAX_KEY_BYTES,
                actual_bytes: trimmed.len(),
            });
        }
        if trimmed.chars().any(char::is_control) {
            return Err(MetadataError::ControlCharacter {
                field: "musical_key",
            });
        }

        let mut chars = trimmed.chars();
        let letter = match chars.next() {
            Some(ch) => ch.to_ascii_uppercase(),
            None => {
                return Err(MetadataError::InvalidMusicalKey {
                    value: raw.to_string(),
                });
            }
        };
        let rest_after_letter = chars.as_str();
        let (accidental, rest_after_acc) = if let Some(after) = rest_after_letter.strip_prefix('#')
        {
            (1i8, after)
        } else if let Some(after) = rest_after_letter.strip_prefix('♯') {
            (1i8, after)
        } else if let Some(after) = rest_after_letter.strip_prefix('b') {
            (-1i8, after)
        } else if let Some(after) = rest_after_letter.strip_prefix('♭') {
            (-1i8, after)
        } else {
            (0i8, rest_after_letter)
        };

        let base_semitone = match letter {
            'C' => 0i8,
            'D' => 2i8,
            'E' => 4i8,
            'F' => 5i8,
            'G' => 7i8,
            'A' => 9i8,
            'B' => 11i8,
            _ => {
                return Err(MetadataError::InvalidMusicalKey {
                    value: raw.to_string(),
                });
            }
        };
        let semitone = (base_semitone + accidental).rem_euclid(12);
        let pitch = match semitone {
            0 => PitchClass::C,
            1 => PitchClass::CSharp,
            2 => PitchClass::D,
            3 => PitchClass::DSharp,
            4 => PitchClass::E,
            5 => PitchClass::F,
            6 => PitchClass::FSharp,
            7 => PitchClass::G,
            8 => PitchClass::GSharp,
            9 => PitchClass::A,
            10 => PitchClass::ASharp,
            _ => PitchClass::B,
        };

        let mode_part = rest_after_acc.trim();
        let mode = match mode_part {
            "" | "M" => MusicalMode::Major,
            "m" => MusicalMode::Minor,
            other => {
                let lower = other.to_ascii_lowercase();
                match lower.as_str() {
                    "major" | "maj" | "ionian" => MusicalMode::Major,
                    "minor" | "min" | "aeolian" => MusicalMode::Minor,
                    _ => {
                        return Err(MetadataError::InvalidMusicalKey {
                            value: raw.to_string(),
                        });
                    }
                }
            }
        };

        Ok(Self { pitch, mode })
    }

    pub fn to_canonical_string(self) -> String {
        let mode_str = match self.mode {
            MusicalMode::Major => "major",
            MusicalMode::Minor => "minor",
        };
        format!("{} {mode_str}", self.pitch.as_sharp_str())
    }

    pub fn camelot_code(self) -> &'static str {
        match (self.pitch, self.mode) {
            (PitchClass::C, MusicalMode::Major) => "8B",
            (PitchClass::CSharp, MusicalMode::Major) => "3B",
            (PitchClass::D, MusicalMode::Major) => "10B",
            (PitchClass::DSharp, MusicalMode::Major) => "5B",
            (PitchClass::E, MusicalMode::Major) => "12B",
            (PitchClass::F, MusicalMode::Major) => "7B",
            (PitchClass::FSharp, MusicalMode::Major) => "2B",
            (PitchClass::G, MusicalMode::Major) => "9B",
            (PitchClass::GSharp, MusicalMode::Major) => "4B",
            (PitchClass::A, MusicalMode::Major) => "11B",
            (PitchClass::ASharp, MusicalMode::Major) => "6B",
            (PitchClass::B, MusicalMode::Major) => "1B",
            (PitchClass::C, MusicalMode::Minor) => "5A",
            (PitchClass::CSharp, MusicalMode::Minor) => "12A",
            (PitchClass::D, MusicalMode::Minor) => "7A",
            (PitchClass::DSharp, MusicalMode::Minor) => "2A",
            (PitchClass::E, MusicalMode::Minor) => "9A",
            (PitchClass::F, MusicalMode::Minor) => "4A",
            (PitchClass::FSharp, MusicalMode::Minor) => "11A",
            (PitchClass::G, MusicalMode::Minor) => "6A",
            (PitchClass::GSharp, MusicalMode::Minor) => "1A",
            (PitchClass::A, MusicalMode::Minor) => "8A",
            (PitchClass::ASharp, MusicalMode::Minor) => "3A",
            (PitchClass::B, MusicalMode::Minor) => "10A",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsrcCode(String);

impl IsrcCode {
    pub fn parse(raw: &str) -> Result<Self, MetadataError> {
        let cleaned: String = raw
            .trim()
            .chars()
            .filter(|ch| *ch != '-')
            .map(|ch| ch.to_ascii_uppercase())
            .collect();
        if cleaned.len() != 12 {
            return Err(MetadataError::InvalidIsrc {
                value: raw.to_string(),
                reason: "去除连字符后长度必须恰好为 12 位",
            });
        }
        let bytes = cleaned.as_bytes();
        if !bytes[0].is_ascii_uppercase() || !bytes[1].is_ascii_uppercase() {
            return Err(MetadataError::InvalidIsrc {
                value: raw.to_string(),
                reason: "前 2 位国家/地区码必须为英文字母",
            });
        }
        if !bytes[2..5].iter().all(u8::is_ascii_alphanumeric) {
            return Err(MetadataError::InvalidIsrc {
                value: raw.to_string(),
                reason: "第 3 至 5 位注册者码必须为英文字母或数字",
            });
        }
        if !bytes[5..12].iter().all(u8::is_ascii_digit) {
            return Err(MetadataError::InvalidIsrc {
                value: raw.to_string(),
                reason: "后 7 位年份与流水号必须全为数字",
            });
        }
        Ok(Self(cleaned))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn to_formatted(&self) -> String {
        format!(
            "{}-{}-{}-{}",
            &self.0[0..2],
            &self.0[2..5],
            &self.0[5..7],
            &self.0[7..12]
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpcCode(String);

impl UpcCode {
    pub fn parse(raw: &str) -> Result<Self, MetadataError> {
        let cleaned: String = raw
            .trim()
            .chars()
            .filter(|ch| *ch != '-' && *ch != ' ')
            .collect();
        if cleaned.len() != 12 && cleaned.len() != 13 {
            return Err(MetadataError::InvalidUpc {
                value: raw.to_string(),
                reason: "长度必须为 12 位（UPC-A）或 13 位（EAN-13）",
            });
        }
        if !cleaned.bytes().all(|b| b.is_ascii_digit()) {
            return Err(MetadataError::InvalidUpc {
                value: raw.to_string(),
                reason: "只能包含 ASCII 数字",
            });
        }
        if !verify_gs1_check_digit(&cleaned) {
            return Err(MetadataError::InvalidUpc {
                value: raw.to_string(),
                reason: "GS1 校验位验证失败",
            });
        }
        Ok(Self(cleaned))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_ean13(&self) -> bool {
        self.0.len() == 13
    }
}

fn verify_gs1_check_digit(digits: &str) -> bool {
    let bytes = digits.as_bytes();
    let len = bytes.len();
    if len < 2 {
        return false;
    }
    let check_digit = u32::from(bytes[len - 1] - b'0');
    let mut sum = 0u32;
    for (idx, byte) in bytes[..len - 1].iter().rev().enumerate() {
        let digit = u32::from(*byte - b'0');
        let weight = if idx % 2 == 0 { 3 } else { 1 };
        sum += digit * weight;
    }
    let computed = (10 - (sum % 10)) % 10;
    computed == check_digit
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BpmValue(u32);

impl BpmValue {
    pub fn from_centi(bpm_centi: u32) -> Result<Self, MetadataError> {
        if !(MIN_BPM_CENTI..=MAX_BPM_CENTI).contains(&bpm_centi) {
            return Err(MetadataError::InvalidBpm { bpm_centi });
        }
        Ok(Self(bpm_centi))
    }

    pub fn from_f64(bpm: f64) -> Result<Self, MetadataError> {
        if !bpm.is_finite() {
            return Err(MetadataError::InvalidBpmFloat);
        }
        let scaled = (bpm * 100.0).round();
        if !scaled.is_finite()
            || scaled < f64::from(MIN_BPM_CENTI)
            || scaled > f64::from(MAX_BPM_CENTI)
        {
            return Err(MetadataError::InvalidBpmFloat);
        }
        Ok(Self(scaled as u32))
    }

    pub fn centi(self) -> u32 {
        self.0
    }

    pub fn to_f64(self) -> f64 {
        f64::from(self.0) / 100.0
    }

    pub fn to_canonical_string(self) -> String {
        format!("{}.{:02}", self.0 / 100, self.0 % 100)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryMetadata {
    pub schema_version: u32,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub isrc: Option<IsrcCode>,
    pub upc: Option<UpcCode>,
    pub copyright: Option<String>,
    pub phonographic_copyright: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    pub bpm: Option<BpmValue>,
    pub musical_key: Option<MusicalKey>,
    pub comment: Option<String>,
    pub custom_tags: BTreeMap<String, String>,
}

impl DeliveryMetadata {
    pub fn new(title: impl Into<String>, artist: impl Into<String>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            title: title.into(),
            artist: artist.into(),
            album: None,
            isrc: None,
            upc: None,
            copyright: None,
            phonographic_copyright: None,
            publisher: None,
            genre: None,
            bpm: None,
            musical_key: None,
            comment: None,
            custom_tags: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), MetadataError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(MetadataError::UnsupportedSchemaVersion {
                required_version: SCHEMA_VERSION,
                actual_version: self.schema_version,
            });
        }
        validate_required_text("title", &self.title, MAX_TITLE_BYTES)?;
        validate_required_text("artist", &self.artist, MAX_ARTIST_BYTES)?;
        if let Some(ref album) = self.album {
            validate_optional_text("album", album, MAX_ALBUM_BYTES)?;
        }
        if let Some(ref isrc) = self.isrc {
            let _ = IsrcCode::parse(isrc.as_str())?;
        }
        if let Some(ref upc) = self.upc {
            let _ = UpcCode::parse(upc.as_str())?;
        }
        if let Some(ref copyright) = self.copyright {
            validate_copyright("copyright", copyright)?;
        }
        if let Some(ref p_copyright) = self.phonographic_copyright {
            validate_copyright("phonographic_copyright", p_copyright)?;
        }
        if let Some(ref publisher) = self.publisher {
            validate_optional_text("publisher", publisher, MAX_PUBLISHER_BYTES)?;
        }
        if let Some(ref genre) = self.genre {
            validate_optional_text("genre", genre, MAX_GENRE_BYTES)?;
        }
        if let Some(bpm) = self.bpm {
            let _ = BpmValue::from_centi(bpm.centi())?;
        }
        if let Some(ref comment) = self.comment {
            validate_optional_text("comment", comment, MAX_COMMENT_BYTES)?;
        }
        if self.custom_tags.len() > MAX_CUSTOM_TAGS {
            return Err(MetadataError::TooManyCustomTags {
                max: MAX_CUSTOM_TAGS,
                actual: self.custom_tags.len(),
            });
        }
        for (key, value) in &self.custom_tags {
            validate_custom_tag_key(key)?;
            validate_optional_text("custom_tags", value, MAX_CUSTOM_TAG_VALUE_BYTES)?;
        }
        Ok(())
    }

    pub fn insert_custom_tag(
        &mut self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<(), MetadataError> {
        let key_str = key.into();
        let value_str = value.into();
        validate_custom_tag_key(&key_str)?;
        validate_optional_text("custom_tags", &value_str, MAX_CUSTOM_TAG_VALUE_BYTES)?;
        if self.custom_tags.contains_key(&key_str) {
            return Err(MetadataError::DuplicateCustomTag { key: key_str });
        }
        if self.custom_tags.len() >= MAX_CUSTOM_TAGS {
            return Err(MetadataError::TooManyCustomTags {
                max: MAX_CUSTOM_TAGS,
                actual: self.custom_tags.len() + 1,
            });
        }
        self.custom_tags.insert(key_str, value_str);
        Ok(())
    }
}

fn validate_required_text(
    field: &'static str,
    value: &str,
    max_bytes: usize,
) -> Result<(), MetadataError> {
    if value.trim().is_empty() {
        return Err(MetadataError::EmptyField { field });
    }
    if value.len() > max_bytes {
        return Err(MetadataError::FieldTooLong {
            field,
            max_bytes,
            actual_bytes: value.len(),
        });
    }
    if value.chars().any(char::is_control) {
        return Err(MetadataError::ControlCharacter { field });
    }
    Ok(())
}

fn validate_optional_text(
    field: &'static str,
    value: &str,
    max_bytes: usize,
) -> Result<(), MetadataError> {
    if value.len() > max_bytes {
        return Err(MetadataError::FieldTooLong {
            field,
            max_bytes,
            actual_bytes: value.len(),
        });
    }
    if value.chars().any(char::is_control) {
        return Err(MetadataError::ControlCharacter { field });
    }
    Ok(())
}

pub fn validate_copyright(field: &'static str, raw: &str) -> Result<(), MetadataError> {
    if raw.len() > MAX_COPYRIGHT_BYTES {
        return Err(MetadataError::FieldTooLong {
            field,
            max_bytes: MAX_COPYRIGHT_BYTES,
            actual_bytes: raw.len(),
        });
    }
    if raw.chars().any(char::is_control) {
        return Err(MetadataError::ControlCharacter { field });
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(MetadataError::InvalidCopyright {
            value: raw.to_string(),
            reason: "版权声明不能为空白字符",
        });
    }
    let stripped = strip_copyright_prefix(trimmed);
    let after_year = if let Some(year_part) = stripped.get(0..4) {
        if year_part.bytes().all(|b| b.is_ascii_digit()) {
            let next_char = stripped.chars().nth(4);
            if next_char.is_none() || next_char == Some(' ') || next_char == Some('-') {
                let year: u16 = match year_part.parse() {
                    Ok(v) => v,
                    Err(_) => {
                        return Err(MetadataError::InvalidCopyright {
                            value: raw.to_string(),
                            reason: "年份解析失败",
                        });
                    }
                };
                if !(1900..=2100).contains(&year) {
                    return Err(MetadataError::InvalidCopyright {
                        value: raw.to_string(),
                        reason: "年份必须在 1900 至 2100 之间",
                    });
                }
                stripped[4..].trim_start()
            } else {
                stripped
            }
        } else {
            stripped
        }
    } else {
        stripped
    };

    if after_year.trim().is_empty() {
        return Err(MetadataError::InvalidCopyright {
            value: raw.to_string(),
            reason: "版权声明必须包含权利人名称",
        });
    }
    Ok(())
}

fn strip_copyright_prefix(s: &str) -> &str {
    let prefixes = ["©", "℗", "(C)", "(c)", "(P)", "(p)"];
    let mut current = s.trim_start();
    for prefix in prefixes {
        if let Some(rest) = current.strip_prefix(prefix) {
            current = rest.trim_start();
            break;
        }
    }
    current
}

fn validate_custom_tag_key(key: &str) -> Result<(), MetadataError> {
    if key.is_empty() {
        return Err(MetadataError::InvalidCustomTagKey {
            key: key.to_string(),
            reason: "键名不能为空",
        });
    }
    if key.len() > MAX_CUSTOM_TAG_KEY_BYTES {
        return Err(MetadataError::InvalidCustomTagKey {
            key: key.to_string(),
            reason: "键名 UTF-8 字节长度超出上限",
        });
    }
    if !key
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
    {
        return Err(MetadataError::InvalidCustomTagKey {
            key: key.to_string(),
            reason: "键名仅允许 ASCII 字母、数字、下划线、连字符与英文句点",
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InjectedTagEntry {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataInjectionPlan {
    pub format: DeliveryFormat,
    pub entries: Vec<InjectedTagEntry>,
}

pub fn build_injection_plan(
    metadata: &DeliveryMetadata,
    format: DeliveryFormat,
) -> Result<MetadataInjectionPlan, MetadataError> {
    metadata.validate()?;
    let mut entries = Vec::new();
    let push_entry = |list: &mut Vec<InjectedTagEntry>, k: &str, v: &str| {
        list.push(InjectedTagEntry {
            key: k.to_string(),
            value: v.to_string(),
        });
    };

    match format {
        DeliveryFormat::WavBwf => {
            push_entry(&mut entries, "INAM", &metadata.title);
            push_entry(&mut entries, "IART", &metadata.artist);
            if let Some(ref album) = metadata.album {
                push_entry(&mut entries, "IPRD", album);
            }
            if let Some(ref isrc) = metadata.isrc {
                push_entry(&mut entries, "ISRC", isrc.as_str());
            }
            if let Some(ref upc) = metadata.upc {
                push_entry(&mut entries, "X-UPC", upc.as_str());
            }
            if let Some(ref copyright) = metadata.copyright {
                push_entry(&mut entries, "ICOP", copyright);
            }
            if let Some(ref p_copyright) = metadata.phonographic_copyright {
                push_entry(&mut entries, "X-PCOP", p_copyright);
            }
            if let Some(ref publisher) = metadata.publisher {
                push_entry(&mut entries, "X-PUBLISHER", publisher);
            }
            if let Some(ref genre) = metadata.genre {
                push_entry(&mut entries, "IGNR", genre);
            }
            if let Some(bpm) = metadata.bpm {
                push_entry(&mut entries, "X-BPM", &bpm.to_canonical_string());
            }
            if let Some(key) = metadata.musical_key {
                push_entry(&mut entries, "X-KEY", &key.to_canonical_string());
            }
            if let Some(ref comment) = metadata.comment {
                push_entry(&mut entries, "ICMT", comment);
            }
            for (k, v) in &metadata.custom_tags {
                push_entry(&mut entries, &format!("X-CUSTOM-{k}"), v);
            }
        }
        DeliveryFormat::Flac | DeliveryFormat::OggVorbis => {
            push_entry(&mut entries, "TITLE", &metadata.title);
            push_entry(&mut entries, "ARTIST", &metadata.artist);
            if let Some(ref album) = metadata.album {
                push_entry(&mut entries, "ALBUM", album);
            }
            if let Some(ref isrc) = metadata.isrc {
                push_entry(&mut entries, "ISRC", isrc.as_str());
            }
            if let Some(ref upc) = metadata.upc {
                push_entry(&mut entries, "UPC", upc.as_str());
            }
            if let Some(ref copyright) = metadata.copyright {
                push_entry(&mut entries, "COPYRIGHT", copyright);
            }
            if let Some(ref p_copyright) = metadata.phonographic_copyright {
                push_entry(&mut entries, "PHONOGRAPHIC_COPYRIGHT", p_copyright);
            }
            if let Some(ref publisher) = metadata.publisher {
                push_entry(&mut entries, "ORGANIZATION", publisher);
            }
            if let Some(ref genre) = metadata.genre {
                push_entry(&mut entries, "GENRE", genre);
            }
            if let Some(bpm) = metadata.bpm {
                push_entry(&mut entries, "BPM", &bpm.to_canonical_string());
            }
            if let Some(key) = metadata.musical_key {
                push_entry(&mut entries, "INITIALKEY", &key.to_canonical_string());
            }
            if let Some(ref comment) = metadata.comment {
                push_entry(&mut entries, "COMMENT", comment);
            }
            for (k, v) in &metadata.custom_tags {
                push_entry(&mut entries, &k.to_ascii_uppercase(), v);
            }
        }
        DeliveryFormat::Mp3Id3v2 => {
            push_entry(&mut entries, "TIT2", &metadata.title);
            push_entry(&mut entries, "TPE1", &metadata.artist);
            if let Some(ref album) = metadata.album {
                push_entry(&mut entries, "TALB", album);
            }
            if let Some(ref isrc) = metadata.isrc {
                push_entry(&mut entries, "TSRC", isrc.as_str());
            }
            if let Some(ref upc) = metadata.upc {
                push_entry(&mut entries, "TXXX:UPC", upc.as_str());
            }
            if let Some(ref copyright) = metadata.copyright {
                push_entry(&mut entries, "TCOP", copyright);
            }
            if let Some(ref p_copyright) = metadata.phonographic_copyright {
                push_entry(&mut entries, "TPRO", p_copyright);
            }
            if let Some(ref publisher) = metadata.publisher {
                push_entry(&mut entries, "TPUB", publisher);
            }
            if let Some(ref genre) = metadata.genre {
                push_entry(&mut entries, "TCON", genre);
            }
            if let Some(bpm) = metadata.bpm {
                push_entry(&mut entries, "TBPM", &bpm.to_canonical_string());
            }
            if let Some(key) = metadata.musical_key {
                push_entry(&mut entries, "TKEY", &key.to_canonical_string());
            }
            if let Some(ref comment) = metadata.comment {
                push_entry(&mut entries, "COMM", comment);
            }
            for (k, v) in &metadata.custom_tags {
                push_entry(&mut entries, &format!("TXXX:{k}"), v);
            }
        }
        DeliveryFormat::AacMp4 => {
            push_entry(&mut entries, "\u{00a9}nam", &metadata.title);
            push_entry(&mut entries, "\u{00a9}ART", &metadata.artist);
            if let Some(ref album) = metadata.album {
                push_entry(&mut entries, "\u{00a9}alb", album);
            }
            if let Some(ref isrc) = metadata.isrc {
                push_entry(&mut entries, "isrc", isrc.as_str());
            }
            if let Some(ref upc) = metadata.upc {
                push_entry(&mut entries, "----:com.apple.iTunes:UPC", upc.as_str());
            }
            if let Some(ref copyright) = metadata.copyright {
                push_entry(&mut entries, "cprt", copyright);
            }
            if let Some(ref p_copyright) = metadata.phonographic_copyright {
                push_entry(
                    &mut entries,
                    "----:com.apple.iTunes:PHONOGRAPHIC_COPYRIGHT",
                    p_copyright,
                );
            }
            if let Some(ref publisher) = metadata.publisher {
                push_entry(&mut entries, "----:com.apple.iTunes:LABEL", publisher);
            }
            if let Some(ref genre) = metadata.genre {
                push_entry(&mut entries, "\u{00a9}gen", genre);
            }
            if let Some(bpm) = metadata.bpm {
                push_entry(&mut entries, "tmpo", &bpm.to_canonical_string());
            }
            if let Some(key) = metadata.musical_key {
                push_entry(
                    &mut entries,
                    "----:com.apple.iTunes:INITIALKEY",
                    &key.to_canonical_string(),
                );
            }
            if let Some(ref comment) = metadata.comment {
                push_entry(&mut entries, "\u{00a9}cmt", comment);
            }
            for (k, v) in &metadata.custom_tags {
                push_entry(&mut entries, &format!("----:com.unbound.daw:{k}"), v);
            }
        }
    }

    Ok(MetadataInjectionPlan { format, entries })
}

pub fn encode_json(metadata: &DeliveryMetadata) -> Result<String, MetadataError> {
    metadata.validate()?;
    let mut out = String::new();
    out.push('{');
    out.push_str("\"schema_version\":");
    out.push_str(&metadata.schema_version.to_string());
    push_json_string_field(&mut out, "title", &metadata.title);
    push_json_string_field(&mut out, "artist", &metadata.artist);
    push_json_opt_string_field(&mut out, "album", metadata.album.as_deref());
    push_json_opt_string_field(
        &mut out,
        "isrc",
        metadata.isrc.as_ref().map(IsrcCode::as_str),
    );
    push_json_opt_string_field(&mut out, "upc", metadata.upc.as_ref().map(UpcCode::as_str));
    push_json_opt_string_field(&mut out, "copyright", metadata.copyright.as_deref());
    push_json_opt_string_field(
        &mut out,
        "phonographic_copyright",
        metadata.phonographic_copyright.as_deref(),
    );
    push_json_opt_string_field(&mut out, "publisher", metadata.publisher.as_deref());
    push_json_opt_string_field(&mut out, "genre", metadata.genre.as_deref());
    out.push_str(",\"bpm_centi\":");
    match metadata.bpm {
        Some(bpm) => out.push_str(&bpm.centi().to_string()),
        None => out.push_str("null"),
    }
    let key_owned = metadata.musical_key.map(MusicalKey::to_canonical_string);
    push_json_opt_string_field(&mut out, "musical_key", key_owned.as_deref());
    push_json_opt_string_field(&mut out, "comment", metadata.comment.as_deref());
    out.push_str(",\"custom_tags\":{");
    for (idx, (k, v)) in metadata.custom_tags.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_escaped_json_string(&mut out, k);
        out.push(':');
        push_escaped_json_string(&mut out, v);
    }
    out.push_str("}}");
    if out.len() > MAX_JSON_BYTES {
        return Err(MetadataError::JsonPayloadTooLarge {
            max_bytes: MAX_JSON_BYTES,
            actual_bytes: out.len(),
        });
    }
    Ok(out)
}

fn push_json_string_field(out: &mut String, key: &str, value: &str) {
    out.push(',');
    push_escaped_json_string(out, key);
    out.push(':');
    push_escaped_json_string(out, value);
}

fn push_json_opt_string_field(out: &mut String, key: &str, value: Option<&str>) {
    out.push(',');
    push_escaped_json_string(out, key);
    out.push(':');
    match value {
        Some(v) => push_escaped_json_string(out, v),
        None => out.push_str("null"),
    }
}

fn push_escaped_json_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000c}' => out.push_str("\\f"),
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

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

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

    fn consume_byte(&mut self, target: u8, reason: &'static str) -> Result<(), MetadataError> {
        self.skip_ws();
        if self.peek() == Some(target) {
            self.pos += 1;
            Ok(())
        } else {
            Err(MetadataError::JsonSyntaxError {
                position: self.pos,
                reason,
            })
        }
    }

    fn parse_literal(&mut self, literal: &str, reason: &'static str) -> Result<(), MetadataError> {
        self.skip_ws();
        if self.input[self.pos..].starts_with(literal) {
            self.pos += literal.len();
            Ok(())
        } else {
            Err(MetadataError::JsonSyntaxError {
                position: self.pos,
                reason,
            })
        }
    }

    fn parse_u64(&mut self) -> Result<u64, MetadataError> {
        self.skip_ws();
        let start = self.pos;
        if self.peek() == Some(b'0') {
            self.pos += 1;
            if matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(MetadataError::JsonSyntaxError {
                    position: start,
                    reason: "整数不允许前导零",
                });
            }
            return Ok(0);
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.pos == start {
            return Err(MetadataError::JsonSyntaxError {
                position: start,
                reason: "此处应为无符号整数",
            });
        }
        self.input[start..self.pos]
            .parse::<u64>()
            .map_err(|_| MetadataError::JsonSyntaxError {
                position: start,
                reason: "整数溢出或格式错误",
            })
    }

    fn parse_hex4(&mut self) -> Result<u16, MetadataError> {
        if self.pos + 4 > self.bytes.len() {
            return Err(MetadataError::JsonSyntaxError {
                position: self.pos,
                reason: "Unicode 转义序列不完整",
            });
        }
        let hex = &self.input[self.pos..self.pos + 4];
        let val = u16::from_str_radix(hex, 16).map_err(|_| MetadataError::JsonSyntaxError {
            position: self.pos,
            reason: "Unicode 转义序列包含非十六进制字符",
        })?;
        self.pos += 4;
        Ok(val)
    }

    fn parse_string(&mut self) -> Result<String, MetadataError> {
        self.skip_ws();
        if self.peek() != Some(b'"') {
            return Err(MetadataError::JsonSyntaxError {
                position: self.pos,
                reason: "此处应为字符串起始引号",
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
            if b < 0x20 {
                return Err(MetadataError::JsonSyntaxError {
                    position: self.pos,
                    reason: "字符串内不允许未转义控制字符",
                });
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = match self.peek() {
                    Some(c) => c,
                    None => {
                        return Err(MetadataError::JsonSyntaxError {
                            position: self.pos,
                            reason: "转义字符未结束",
                        });
                    }
                };
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000c}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let first = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&first) {
                            if !self.input[self.pos..].starts_with("\\u") {
                                return Err(MetadataError::JsonSyntaxError {
                                    position: self.pos,
                                    reason: "缺少低位代理 Unicode 转义序列",
                                });
                            }
                            self.pos += 2;
                            let second = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&second) {
                                return Err(MetadataError::JsonSyntaxError {
                                    position: self.pos,
                                    reason: "低位代理 Unicode 编码范围无效",
                                });
                            }
                            let combined = 0x10000
                                + ((u32::from(first - 0xD800)) << 10)
                                + u32::from(second - 0xDC00);
                            match char::from_u32(combined) {
                                Some(ch) => out.push(ch),
                                None => {
                                    return Err(MetadataError::JsonSyntaxError {
                                        position: self.pos,
                                        reason: "Unicode 代理对无法解码为合法字符",
                                    });
                                }
                            }
                        } else if (0xDC00..=0xDFFF).contains(&first) {
                            return Err(MetadataError::JsonSyntaxError {
                                position: self.pos,
                                reason: "出现孤立的低位代理 Unicode 编码",
                            });
                        } else {
                            match char::from_u32(u32::from(first)) {
                                Some(ch) => out.push(ch),
                                None => {
                                    return Err(MetadataError::JsonSyntaxError {
                                        position: self.pos,
                                        reason: "Unicode 码点无效",
                                    });
                                }
                            }
                        }
                    }
                    _ => {
                        return Err(MetadataError::JsonSyntaxError {
                            position: self.pos,
                            reason: "不支持的 JSON 转义序列",
                        });
                    }
                }
            } else {
                let slice = &self.input[self.pos..];
                let ch = match slice.chars().next() {
                    Some(c) => c,
                    None => {
                        return Err(MetadataError::JsonSyntaxError {
                            position: self.pos,
                            reason: "字符串未正常结束",
                        });
                    }
                };
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err(MetadataError::JsonSyntaxError {
            position: self.pos,
            reason: "字符串缺少结束引号",
        })
    }

    fn parse_opt_string(&mut self) -> Result<Option<String>, MetadataError> {
        self.skip_ws();
        if self.peek() == Some(b'n') {
            self.parse_literal("null", "此处应为 null")?;
            Ok(None)
        } else {
            self.parse_string().map(Some)
        }
    }

    fn parse_opt_u32(&mut self, field: &'static str) -> Result<Option<u32>, MetadataError> {
        self.skip_ws();
        if self.peek() == Some(b'n') {
            self.parse_literal("null", "此处应为 null")?;
            Ok(None)
        } else {
            let v = self.parse_u64()?;
            let narrow = u32::try_from(v).map_err(|_| MetadataError::JsonInvalidValue {
                field,
                reason: "数值超出 32 位无符号整数范围",
            })?;
            Ok(Some(narrow))
        }
    }

    fn parse_string_map(&mut self) -> Result<BTreeMap<String, String>, MetadataError> {
        self.consume_byte(b'{', "custom_tags 必须为对象")?;
        self.skip_ws();
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(map);
        }
        loop {
            let key = self.parse_string()?;
            if map.contains_key(&key) {
                return Err(MetadataError::DuplicateCustomTag { key });
            }
            self.consume_byte(b':', "对象键值之间缺少冒号")?;
            let val = self.parse_string()?;
            map.insert(key, val);
            if map.len() > MAX_CUSTOM_TAGS {
                return Err(MetadataError::TooManyCustomTags {
                    max: MAX_CUSTOM_TAGS,
                    actual: map.len(),
                });
            }
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    return Err(MetadataError::JsonSyntaxError {
                        position: self.pos,
                        reason: "custom_tags 对象中缺少逗号或右花括号",
                    });
                }
            }
        }
        Ok(map)
    }
}

pub fn decode_json(input: &str) -> Result<DeliveryMetadata, MetadataError> {
    if input.len() > MAX_JSON_BYTES {
        return Err(MetadataError::JsonPayloadTooLarge {
            max_bytes: MAX_JSON_BYTES,
            actual_bytes: input.len(),
        });
    }
    let mut parser = JsonParser::new(input);
    parser.consume_byte(b'{', "根节点必须为 JSON 对象")?;
    parser.skip_ws();
    if parser.peek() == Some(b'}') {
        return Err(MetadataError::JsonMissingField {
            field: "schema_version",
        });
    }

    let mut seen_fields: BTreeMap<String, ()> = BTreeMap::new();
    let mut schema_version: Option<u32> = None;
    let mut title: Option<String> = None;
    let mut artist: Option<String> = None;
    let mut album: Option<String> = None;
    let mut isrc: Option<IsrcCode> = None;
    let mut upc: Option<UpcCode> = None;
    let mut copyright: Option<String> = None;
    let mut phonographic_copyright: Option<String> = None;
    let mut publisher: Option<String> = None;
    let mut genre: Option<String> = None;
    let mut bpm: Option<BpmValue> = None;
    let mut musical_key: Option<MusicalKey> = None;
    let mut comment: Option<String> = None;
    let mut custom_tags: BTreeMap<String, String> = BTreeMap::new();

    loop {
        let field = parser.parse_string()?;
        if seen_fields.insert(field.clone(), ()).is_some() {
            return Err(MetadataError::JsonDuplicateField { field });
        }
        parser.consume_byte(b':', "字段名与取值之间缺少冒号")?;
        match field.as_str() {
            "schema_version" => {
                let raw = parser.parse_u64()?;
                let ver = u32::try_from(raw).map_err(|_| MetadataError::JsonInvalidValue {
                    field: "schema_version",
                    reason: "版本号超出范围",
                })?;
                schema_version = Some(ver);
            }
            "title" => {
                title = Some(parser.parse_string()?);
            }
            "artist" => {
                artist = Some(parser.parse_string()?);
            }
            "album" => {
                album = parser.parse_opt_string()?;
            }
            "isrc" => {
                if let Some(raw) = parser.parse_opt_string()? {
                    isrc = Some(IsrcCode::parse(&raw)?);
                }
            }
            "upc" => {
                if let Some(raw) = parser.parse_opt_string()? {
                    upc = Some(UpcCode::parse(&raw)?);
                }
            }
            "copyright" => {
                copyright = parser.parse_opt_string()?;
            }
            "phonographic_copyright" => {
                phonographic_copyright = parser.parse_opt_string()?;
            }
            "publisher" => {
                publisher = parser.parse_opt_string()?;
            }
            "genre" => {
                genre = parser.parse_opt_string()?;
            }
            "bpm_centi" => {
                if let Some(raw) = parser.parse_opt_u32("bpm_centi")? {
                    bpm = Some(BpmValue::from_centi(raw)?);
                }
            }
            "musical_key" => {
                if let Some(raw) = parser.parse_opt_string()? {
                    musical_key = Some(MusicalKey::parse(&raw)?);
                }
            }
            "comment" => {
                comment = parser.parse_opt_string()?;
            }
            "custom_tags" => {
                custom_tags = parser.parse_string_map()?;
            }
            _ => {
                return Err(MetadataError::JsonUnknownField { field });
            }
        }
        parser.skip_ws();
        match parser.peek() {
            Some(b',') => parser.pos += 1,
            Some(b'}') => {
                parser.pos += 1;
                break;
            }
            _ => {
                return Err(MetadataError::JsonSyntaxError {
                    position: parser.pos,
                    reason: "对象中缺少逗号或右花括号",
                });
            }
        }
    }

    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(MetadataError::JsonSyntaxError {
            position: parser.pos,
            reason: "JSON 结束符后存在多余内容",
        });
    }

    let resolved_version = schema_version.ok_or(MetadataError::JsonMissingField {
        field: "schema_version",
    })?;
    let resolved_title = title.ok_or(MetadataError::JsonMissingField { field: "title" })?;
    let resolved_artist = artist.ok_or(MetadataError::JsonMissingField { field: "artist" })?;

    let metadata = DeliveryMetadata {
        schema_version: resolved_version,
        title: resolved_title,
        artist: resolved_artist,
        album,
        isrc,
        upc,
        copyright,
        phonographic_copyright,
        publisher,
        genre,
        bpm,
        musical_key,
        comment,
        custom_tags,
    };
    metadata.validate()?;
    Ok(metadata)
}

#[cfg(test)]
mod tests;
