use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MetadataTargetFormat {
    Id3v23,
    Id3v24,
    VorbisComment,
    BwfWav,
}

impl MetadataTargetFormat {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Id3v23 => "ID3v2.3（MP3/AIFF 兼容标签）",
            Self::Id3v24 => "ID3v2.4（MP3/AIFF UTF-8 标签）",
            Self::VorbisComment => "Vorbis Comment（FLAC/Ogg/Opus 标签）",
            Self::BwfWav => "BWF WAV（bext 广播头与 RIFF INFO 块）",
        }
    }

    pub fn format_code(self) -> &'static str {
        match self {
            Self::Id3v23 => "id3v2.3",
            Self::Id3v24 => "id3v2.4",
            Self::VorbisComment => "vorbis_comment",
            Self::BwfWav => "bwf_wav",
        }
    }

    pub fn default_encoding(self) -> TextEncodingMode {
        match self {
            Self::Id3v23 => TextEncodingMode::Utf16Bom,
            Self::Id3v24 | Self::VorbisComment => TextEncodingMode::Utf8,
            Self::BwfWav => TextEncodingMode::AsciiStrict,
        }
    }

    pub fn all() -> [Self; 4] {
        [
            Self::Id3v23,
            Self::Id3v24,
            Self::VorbisComment,
            Self::BwfWav,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TextEncodingMode {
    Iso88591,
    Utf16Bom,
    Utf8,
    AsciiStrict,
}

impl TextEncodingMode {
    pub fn id3_encoding_byte(self) -> Option<u8> {
        match self {
            Self::Iso88591 | Self::AsciiStrict => Some(0x00),
            Self::Utf16Bom => Some(0x01),
            Self::Utf8 => Some(0x03),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MultiValueJoinStrategy {
    SlashDelimited,
    NullDelimited,
    RepeatedEntries,
    SemicolonDelimited,
    FirstValueOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OverflowPolicy {
    StrictReject,
    TruncateUtf8Boundary,
    TruncateAsciiBytes,
    DropFieldWithWarning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MetadataContainerKind {
    Id3TextFrame,
    Id3UserTextFrame,
    Id3CommentFrame,
    Id3PictureFrame,
    VorbisTag,
    VorbisPictureBlock,
    BwfBextField,
    RiffInfoChunk,
    IxmlExtension,
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CanonicalField {
    Title,
    Subtitle,
    Album,
    AlbumArtist,
    Artists,
    Composers,
    Conductors,
    Lyricists,
    Producers,
    Engineers,
    Genres,
    TrackNumber,
    DiscNumber,
    ReleaseDate,
    Bpm,
    InitialKey,
    Isrc,
    UpcEan,
    Copyright,
    Publisher,
    Encoder,
    Comment,
    Language,
    Originator,
    OriginatorReference,
    TimeReferenceSamples,
    Umid,
    Loudness,
    CodingHistory,
    ReplayGain,
    Artwork,
    CustomFields,
}

impl CanonicalField {
    pub fn all() -> [Self; 32] {
        [
            Self::Title,
            Self::Subtitle,
            Self::Album,
            Self::AlbumArtist,
            Self::Artists,
            Self::Composers,
            Self::Conductors,
            Self::Lyricists,
            Self::Producers,
            Self::Engineers,
            Self::Genres,
            Self::TrackNumber,
            Self::DiscNumber,
            Self::ReleaseDate,
            Self::Bpm,
            Self::InitialKey,
            Self::Isrc,
            Self::UpcEan,
            Self::Copyright,
            Self::Publisher,
            Self::Encoder,
            Self::Comment,
            Self::Language,
            Self::Originator,
            Self::OriginatorReference,
            Self::TimeReferenceSamples,
            Self::Umid,
            Self::Loudness,
            Self::CodingHistory,
            Self::ReplayGain,
            Self::Artwork,
            Self::CustomFields,
        ]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Title => "曲目标题",
            Self::Subtitle => "副标题",
            Self::Album => "专辑名称",
            Self::AlbumArtist => "专辑艺人",
            Self::Artists => "表演艺人",
            Self::Composers => "作曲者",
            Self::Conductors => "指挥",
            Self::Lyricists => "作词者",
            Self::Producers => "制作人",
            Self::Engineers => "录音与混音师",
            Self::Genres => "音乐流派",
            Self::TrackNumber => "曲目编号",
            Self::DiscNumber => "碟片编号",
            Self::ReleaseDate => "发行与录制日期",
            Self::Bpm => "曲速 BPM",
            Self::InitialKey => "初始调性",
            Self::Isrc => "ISRC 国际标准录音代码",
            Self::UpcEan => "UPC/EAN 条码",
            Self::Copyright => "版权声明",
            Self::Publisher => "发行厂牌",
            Self::Encoder => "编码软件标识",
            Self::Comment => "备注说明",
            Self::Language => "语言代码",
            Self::Originator => "制作来源机构",
            Self::OriginatorReference => "来源唯一引用号",
            Self::TimeReferenceSamples => "广播时间参考采样偏移",
            Self::Umid => "SMPTE UMID 唯一媒体标识",
            Self::Loudness => "EBU R128 响度元数据",
            Self::CodingHistory => "广播编码历史记录",
            Self::ReplayGain => "ReplayGain 响度均衡",
            Self::Artwork => "内嵌封面图像",
            Self::CustomFields => "用户自定义扩展字段",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldMappingRule {
    pub field: CanonicalField,
    pub format: MetadataTargetFormat,
    pub container: MetadataContainerKind,
    pub primary_key: &'static str,
    pub secondary_keys: &'static [&'static str],
    pub max_bytes: Option<usize>,
    pub ascii_only: bool,
    pub multi_value: MultiValueJoinStrategy,
    pub lossy_conversion: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PictureRole {
    Other,
    FrontCover,
    BackCover,
    LeafletPage,
    MediaLabel,
    LeadArtist,
    Artist,
    Conductor,
    BandOrOrchestra,
    Composer,
    StudioLogo,
}

impl PictureRole {
    pub fn id3_picture_type_byte(self) -> u8 {
        match self {
            Self::Other => 0x00,
            Self::FrontCover => 0x03,
            Self::BackCover => 0x04,
            Self::LeafletPage => 0x05,
            Self::MediaLabel => 0x06,
            Self::LeadArtist => 0x07,
            Self::Artist => 0x08,
            Self::Conductor => 0x09,
            Self::BandOrOrchestra => 0x0A,
            Self::Composer => 0x0B,
            Self::StudioLogo => 0x14,
        }
    }

    pub fn from_id3_picture_type_byte(code: u8) -> Self {
        match code {
            0x03 => Self::FrontCover,
            0x04 => Self::BackCover,
            0x05 => Self::LeafletPage,
            0x06 => Self::MediaLabel,
            0x07 => Self::LeadArtist,
            0x08 => Self::Artist,
            0x09 => Self::Conductor,
            0x0A => Self::BandOrOrchestra,
            0x0B => Self::Composer,
            0x14 => Self::StudioLogo,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetadataDate {
    pub year: u16,
    pub month: Option<u8>,
    pub day: Option<u8>,
    pub hour: Option<u8>,
    pub minute: Option<u8>,
    pub second: Option<u8>,
}

impl MetadataDate {
    pub fn new_ymd(year: u16, month: u8, day: u8) -> Self {
        Self {
            year,
            month: Some(month),
            day: Some(day),
            hour: None,
            minute: None,
            second: None,
        }
    }

    pub fn new_ymdhms(year: u16, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> Self {
        Self {
            year,
            month: Some(month),
            day: Some(day),
            hour: Some(hour),
            minute: Some(minute),
            second: Some(second),
        }
    }

    pub fn validate(&self) -> Result<(), MetadataMappingError> {
        if self.year < 1900 || self.year > 2999 {
            return Err(MetadataMappingError::InvalidDate {
                reason: format!("年份 {} 超出允许范围（1900..=2999）", self.year),
            });
        }
        if let Some(m) = self.month {
            if !(1..=12).contains(&m) {
                return Err(MetadataMappingError::InvalidDate {
                    reason: format!("月份 {} 非法，必须在 1..=12 之间", m),
                });
            }
            if let Some(d) = self.day {
                let max_day = days_in_month(self.year, m);
                if d < 1 || d > max_day {
                    return Err(MetadataMappingError::InvalidDate {
                        reason: format!(
                            "日期 {:04}-{:02}-{:02} 非法，当月最大天数为 {}",
                            self.year, m, d, max_day
                        ),
                    });
                }
            }
        } else if self.day.is_some() {
            return Err(MetadataMappingError::InvalidDate {
                reason: "指定了日期天数但缺少月份字段".to_string(),
            });
        }

        if let Some(h) = self.hour {
            if h > 23 {
                return Err(MetadataMappingError::InvalidDate {
                    reason: format!("小时 {} 超出范围（0..=23）", h),
                });
            }
        }
        if let Some(min) = self.minute {
            if min > 59 {
                return Err(MetadataMappingError::InvalidDate {
                    reason: format!("分钟 {} 超出范围（0..=59）", min),
                });
            }
            if self.hour.is_none() {
                return Err(MetadataMappingError::InvalidDate {
                    reason: "指定了分钟但缺少小时字段".to_string(),
                });
            }
        }
        if let Some(s) = self.second {
            if s > 59 {
                return Err(MetadataMappingError::InvalidDate {
                    reason: format!("秒数 {} 超出范围（0..=59）", s),
                });
            }
            if self.hour.is_none() || self.minute.is_none() {
                return Err(MetadataMappingError::InvalidDate {
                    reason: "指定了秒数但缺少小时或分钟字段".to_string(),
                });
            }
        }
        Ok(())
    }

    pub fn format_iso8601(&self) -> String {
        let mut out = format!("{:04}", self.year);
        if let Some(m) = self.month {
            out.push_str(&format!("-{:02}", m));
            if let Some(d) = self.day {
                out.push_str(&format!("-{:02}", d));
                if let Some(h) = self.hour {
                    out.push_str(&format!("T{:02}", h));
                    if let Some(min) = self.minute {
                        out.push_str(&format!(":{:02}", min));
                        if let Some(s) = self.second {
                            out.push_str(&format!(":{:02}", s));
                        }
                    }
                }
            }
        }
        out
    }

    pub fn format_bwf_date(&self) -> String {
        let m = match self.month {
            Some(v) => v,
            None => 1,
        };
        let d = match self.day {
            Some(v) => v,
            None => 1,
        };
        format!("{:04}-{:02}-{:02}", self.year, m, d)
    }

    pub fn format_bwf_time(&self) -> String {
        let h = match self.hour {
            Some(v) => v,
            None => 0,
        };
        let min = match self.minute {
            Some(v) => v,
            None => 0,
        };
        let s = match self.second {
            Some(v) => v,
            None => 0,
        };
        format!("{:02}:{:02}:{:02}", h, min, s)
    }

    pub fn parse_iso8601(raw: &str) -> Result<Self, MetadataMappingError> {
        let s = raw.trim();
        if s.len() < 4 {
            return Err(MetadataMappingError::InvalidDate {
                reason: format!("ISO-8601 日期字符串过短：「{}」", s),
            });
        }
        let year: u16 = s[0..4]
            .parse()
            .map_err(|_| MetadataMappingError::InvalidDate {
                reason: format!("无法解析年份：「{}」", s),
            })?;
        let mut date = Self {
            year,
            month: None,
            day: None,
            hour: None,
            minute: None,
            second: None,
        };
        if s.len() >= 7 && s.as_bytes()[4] == b'-' {
            let m: u8 = s[5..7]
                .parse()
                .map_err(|_| MetadataMappingError::InvalidDate {
                    reason: format!("无法解析月份：「{}」", s),
                })?;
            date.month = Some(m);
        }
        if s.len() >= 10 && s.as_bytes()[7] == b'-' {
            let d: u8 = s[8..10]
                .parse()
                .map_err(|_| MetadataMappingError::InvalidDate {
                    reason: format!("无法解析日期：「{}」", s),
                })?;
            date.day = Some(d);
        }
        if s.len() >= 13 && (s.as_bytes()[10] == b'T' || s.as_bytes()[10] == b' ') {
            let h: u8 = s[11..13]
                .parse()
                .map_err(|_| MetadataMappingError::InvalidDate {
                    reason: format!("无法解析小时：「{}」", s),
                })?;
            date.hour = Some(h);
        }
        if s.len() >= 16 && s.as_bytes()[13] == b':' {
            let min: u8 = s[14..16]
                .parse()
                .map_err(|_| MetadataMappingError::InvalidDate {
                    reason: format!("无法解析分钟：「{}」", s),
                })?;
            date.minute = Some(min);
        }
        if s.len() >= 19 && s.as_bytes()[16] == b':' {
            let sec: u8 = s[17..19]
                .parse()
                .map_err(|_| MetadataMappingError::InvalidDate {
                    reason: format!("无法解析秒数：「{}」", s),
                })?;
            date.second = Some(sec);
        }
        date.validate()?;
        Ok(date)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoudnessMetadata {
    pub integrated_lufs_centi: i16,
    pub loudness_range_lu_centi: i16,
    pub max_true_peak_dbtp_centi: i16,
    pub max_momentary_lufs_centi: i16,
    pub max_short_term_lufs_centi: i16,
}

impl LoudnessMetadata {
    pub fn validate(&self) -> Result<(), MetadataMappingError> {
        let sentinel: i16 = 0x7FFF;
        if self.integrated_lufs_centi != sentinel
            && (self.integrated_lufs_centi < -9900 || self.integrated_lufs_centi > 0)
        {
            return Err(MetadataMappingError::InvalidLoudness {
                reason: format!(
                    "综合响度值 {}（0.01 LUFS）超出有效区间 [-9900, 0]",
                    self.integrated_lufs_centi
                ),
            });
        }
        if self.loudness_range_lu_centi != sentinel
            && (self.loudness_range_lu_centi < 0 || self.loudness_range_lu_centi > 9900)
        {
            return Err(MetadataMappingError::InvalidLoudness {
                reason: format!(
                    "响度范围 LRA 值 {}（0.01 LU）超出有效区间 [0, 9900]",
                    self.loudness_range_lu_centi
                ),
            });
        }
        if self.max_true_peak_dbtp_centi != sentinel
            && (self.max_true_peak_dbtp_centi < -9900 || self.max_true_peak_dbtp_centi > 2400)
        {
            return Err(MetadataMappingError::InvalidLoudness {
                reason: format!(
                    "最大真峰值 {}（0.01 dBTP）超出有效区间 [-9900, 2400]",
                    self.max_true_peak_dbtp_centi
                ),
            });
        }
        if self.max_momentary_lufs_centi != sentinel
            && (self.max_momentary_lufs_centi < -9900 || self.max_momentary_lufs_centi > 0)
        {
            return Err(MetadataMappingError::InvalidLoudness {
                reason: format!(
                    "最大瞬时响度 {}（0.01 LUFS）超出有效区间 [-9900, 0]",
                    self.max_momentary_lufs_centi
                ),
            });
        }
        if self.max_short_term_lufs_centi != sentinel
            && (self.max_short_term_lufs_centi < -9900 || self.max_short_term_lufs_centi > 0)
        {
            return Err(MetadataMappingError::InvalidLoudness {
                reason: format!(
                    "最大短时响度 {}（0.01 LUFS）超出有效区间 [-9900, 0]",
                    self.max_short_term_lufs_centi
                ),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodingHistoryEntry {
    pub algorithm: String,
    pub sample_rate_hz: u32,
    pub bit_rate_kbps: Option<u32>,
    pub word_length_bits: u16,
    pub channel_mode: String,
    pub free_text: String,
}

impl CodingHistoryEntry {
    pub fn format_ebu_line(&self) -> String {
        let mut parts = vec![
            format!("A={}", self.algorithm.trim()),
            format!("F={}", self.sample_rate_hz),
        ];
        if let Some(br) = self.bit_rate_kbps {
            parts.push(format!("B={}", br));
        }
        parts.push(format!("W={}", self.word_length_bits));
        parts.push(format!("M={}", self.channel_mode.trim()));
        if !self.free_text.trim().is_empty() {
            parts.push(format!("T={}", self.free_text.trim()));
        }
        parts.join(",")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CueMarkerMetadata {
    pub marker_id: u32,
    pub sample_offset: u64,
    pub label: String,
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BroadcastTechnicalMetadata {
    pub originator: String,
    pub originator_reference: String,
    pub time_reference_samples: u64,
    pub sample_rate_hz: u32,
    pub bwf_version: u16,
    pub umid_hex: Option<String>,
    pub loudness: Option<LoudnessMetadata>,
    pub coding_history: Vec<CodingHistoryEntry>,
    pub cue_markers: Vec<CueMarkerMetadata>,
}

impl Default for BroadcastTechnicalMetadata {
    fn default() -> Self {
        Self {
            originator: "Unbound-DAW".to_string(),
            originator_reference: "UBDAW000000000000000000000000001".to_string(),
            time_reference_samples: 0,
            sample_rate_hz: 48_000,
            bwf_version: 2,
            umid_hex: None,
            loudness: None,
            coding_history: Vec::new(),
            cue_markers: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayGainMetadata {
    pub track_gain_centi_db: i32,
    pub track_peak_micro: u32,
    pub album_gain_centi_db: Option<i32>,
    pub album_peak_micro: Option<u32>,
}

impl ReplayGainMetadata {
    pub fn format_gain_db(centi_db: i32) -> String {
        let sign = if centi_db < 0 { "-" } else { "+" };
        let abs = centi_db.unsigned_abs();
        format!("{}{}.{:02} dB", sign, abs / 100, abs % 100)
    }

    pub fn format_peak(peak_micro: u32) -> String {
        format!("{}.{:06}", peak_micro / 1_000_000, peak_micro % 1_000_000)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtworkDescriptor {
    pub mime_type: String,
    pub role: PictureRole,
    pub description: String,
    pub width_px: u32,
    pub height_px: u32,
    pub byte_size: usize,
    pub sha256_prefix_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CanonicalProjectMetadata {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub artists: Vec<String>,
    pub composers: Vec<String>,
    pub conductors: Vec<String>,
    pub lyricists: Vec<String>,
    pub producers: Vec<String>,
    pub engineers: Vec<String>,
    pub genres: Vec<String>,
    pub track_number: Option<u16>,
    pub track_total: Option<u16>,
    pub disc_number: Option<u16>,
    pub disc_total: Option<u16>,
    pub release_date: Option<MetadataDate>,
    pub bpm_hundredths: Option<u32>,
    pub initial_key: Option<String>,
    pub isrc: Option<String>,
    pub upc_ean: Option<String>,
    pub copyright: Option<String>,
    pub publisher: Option<String>,
    pub encoder: Option<String>,
    pub comment: Option<String>,
    pub language_iso639_2: Option<String>,
    pub broadcast: Option<BroadcastTechnicalMetadata>,
    pub replay_gain: Option<ReplayGainMetadata>,
    pub artworks: Vec<ArtworkDescriptor>,
    pub custom_fields: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportMappingConfig {
    pub target_format: MetadataTargetFormat,
    pub text_encoding: TextEncodingMode,
    pub overflow_policy: OverflowPolicy,
    pub include_artwork: bool,
    pub max_artwork_bytes: usize,
    pub emit_replay_gain: bool,
    pub emit_custom_fields: bool,
    pub bwf_emit_riff_info: bool,
    pub bwf_emit_ixml_sidecar: bool,
    pub default_comment_language: String,
    pub id3_padding_bytes: usize,
}

impl ExportMappingConfig {
    pub fn streaming_master_id3v24() -> Self {
        Self {
            target_format: MetadataTargetFormat::Id3v24,
            text_encoding: TextEncodingMode::Utf8,
            overflow_policy: OverflowPolicy::TruncateUtf8Boundary,
            include_artwork: true,
            max_artwork_bytes: 4 * 1024 * 1024,
            emit_replay_gain: true,
            emit_custom_fields: true,
            bwf_emit_riff_info: false,
            bwf_emit_ixml_sidecar: false,
            default_comment_language: "zho".to_string(),
            id3_padding_bytes: 1024,
        }
    }

    pub fn legacy_compat_id3v23() -> Self {
        Self {
            target_format: MetadataTargetFormat::Id3v23,
            text_encoding: TextEncodingMode::Utf16Bom,
            overflow_policy: OverflowPolicy::TruncateUtf8Boundary,
            include_artwork: true,
            max_artwork_bytes: 2 * 1024 * 1024,
            emit_replay_gain: true,
            emit_custom_fields: true,
            bwf_emit_riff_info: false,
            bwf_emit_ixml_sidecar: false,
            default_comment_language: "eng".to_string(),
            id3_padding_bytes: 512,
        }
    }

    pub fn archival_flac_vorbis() -> Self {
        Self {
            target_format: MetadataTargetFormat::VorbisComment,
            text_encoding: TextEncodingMode::Utf8,
            overflow_policy: OverflowPolicy::StrictReject,
            include_artwork: true,
            max_artwork_bytes: 16 * 1024 * 1024,
            emit_replay_gain: true,
            emit_custom_fields: true,
            bwf_emit_riff_info: false,
            bwf_emit_ixml_sidecar: false,
            default_comment_language: "zho".to_string(),
            id3_padding_bytes: 0,
        }
    }

    pub fn broadcast_ebu_r128_bwf() -> Self {
        Self {
            target_format: MetadataTargetFormat::BwfWav,
            text_encoding: TextEncodingMode::AsciiStrict,
            overflow_policy: OverflowPolicy::TruncateAsciiBytes,
            include_artwork: false,
            max_artwork_bytes: 0,
            emit_replay_gain: false,
            emit_custom_fields: true,
            bwf_emit_riff_info: true,
            bwf_emit_ixml_sidecar: true,
            default_comment_language: "eng".to_string(),
            id3_padding_bytes: 0,
        }
    }

    pub fn validate(&self) -> Result<(), MetadataMappingError> {
        if self.target_format == MetadataTargetFormat::Id3v23
            && self.text_encoding == TextEncodingMode::Utf8
        {
            return Err(MetadataMappingError::IncompatibleEncoding {
                format: self.target_format,
                encoding: self.text_encoding,
            });
        }
        if self.target_format == MetadataTargetFormat::VorbisComment
            && self.text_encoding != TextEncodingMode::Utf8
        {
            return Err(MetadataMappingError::IncompatibleEncoding {
                format: self.target_format,
                encoding: self.text_encoding,
            });
        }
        if !is_valid_iso639_2(&self.default_comment_language) {
            return Err(MetadataMappingError::InvalidLanguageCode {
                value: self.default_comment_language.clone(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MetadataMappingError {
    InvalidIsrc {
        value: String,
    },
    InvalidUpcEan {
        value: String,
        reason: String,
    },
    InvalidDate {
        reason: String,
    },
    InvalidLanguageCode {
        value: String,
    },
    InvalidInitialKey {
        value: String,
    },
    InvalidBpm {
        value_hundredths: u32,
    },
    InvalidNumbering {
        field: CanonicalField,
        number: u16,
        total: Option<u16>,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBwfVersion {
        version: u16,
    },
    InvalidUmid {
        value: String,
    },
    InvalidLoudness {
        reason: String,
    },
    InvalidArtwork {
        reason: String,
    },
    InvalidVorbisKey {
        key: String,
    },
    InvalidCustomFieldKey {
        key: String,
    },
    IncompatibleEncoding {
        format: MetadataTargetFormat,
        encoding: TextEncodingMode,
    },
    FieldByteOverflow {
        field: CanonicalField,
        format: MetadataTargetFormat,
        actual_bytes: usize,
        max_bytes: usize,
    },
    NonAsciiNotAllowed {
        field: CanonicalField,
        format: MetadataTargetFormat,
        value: String,
    },
    SynchsafeOutOfRange {
        value: u32,
    },
    InvalidSynchsafeBytes {
        bytes: [u8; 4],
    },
    DuplicateCueMarkerId {
        marker_id: u32,
    },
}

impl MetadataMappingError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidIsrc { value } => {
                format!(
                    "ISRC 编码「{}」格式非法，必须为 12 位国际标准录音代码（2 位国家码 + 3 位注册码 + 2 位年份 + 5 位序号）",
                    value
                )
            }
            Self::InvalidUpcEan { value, reason } => {
                format!("UPC/EAN 条码「{}」校验失败：{}", value, reason)
            }
            Self::InvalidDate { reason } => {
                format!("元数据日期时间非法：{}", reason)
            }
            Self::InvalidLanguageCode { value } => {
                format!(
                    "语言代码「{}」非法，必须为 3 位小写 ASCII 字母（ISO 639-2）",
                    value
                )
            }
            Self::InvalidInitialKey { value } => {
                format!("初始调性「{}」非法，超出标准音乐调性表示规范", value)
            }
            Self::InvalidBpm { value_hundredths } => {
                format!(
                    "曲速值 {}（百分之一 BPM）超出有效范围（100..=99900，即 1.00..=999.00 BPM）",
                    value_hundredths
                )
            }
            Self::InvalidNumbering {
                field,
                number,
                total,
            } => match total {
                Some(t) => format!(
                    "{}编号非法：当前序号 {} 与总数 {} 不一致（序号须从 1 起且不得大于总数）",
                    field.label_zh(),
                    number,
                    t
                ),
                None => format!("{}编号非法：序号 {} 必须大于 0", field.label_zh(), number),
            },
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!(
                    "采样率 {} Hz 超出支持区间（8000..=384000 Hz）",
                    sample_rate_hz
                )
            }
            Self::InvalidBwfVersion { version } => {
                format!("BWF 版本号 {} 非法，仅支持 0、1 或 2", version)
            }
            Self::InvalidUmid { value } => {
                format!(
                    "SMPTE UMID「{}」非法，必须为 64 位（基础 UMID）或 128 位（扩展 UMID）十六进制字符",
                    value
                )
            }
            Self::InvalidLoudness { reason } => {
                format!("EBU R128 响度元数据非法：{}", reason)
            }
            Self::InvalidArtwork { reason } => {
                format!("内嵌封面元数据非法：{}", reason)
            }
            Self::InvalidVorbisKey { key } => {
                format!(
                    "Vorbis Comment 字段名「{}」非法，仅允许可见 ASCII 字符（0x20..=0x7D 且不含等号）",
                    key
                )
            }
            Self::InvalidCustomFieldKey { key } => {
                format!(
                    "自定义扩展字段名「{}」非法，不能为空且不得包含控制字符或等号",
                    key
                )
            }
            Self::IncompatibleEncoding { format, encoding } => {
                format!(
                    "目标格式「{}」不支持文本编码模式 {:?}",
                    format.display_name_zh(),
                    encoding
                )
            }
            Self::FieldByteOverflow {
                field,
                format,
                actual_bytes,
                max_bytes,
            } => {
                format!(
                    "字段「{}」在目标格式「{}」中字节长度超限：实际 {} 字节，上限 {} 字节",
                    field.label_zh(),
                    format.display_name_zh(),
                    actual_bytes,
                    max_bytes
                )
            }
            Self::NonAsciiNotAllowed {
                field,
                format,
                value,
            } => {
                format!(
                    "字段「{}」在目标格式「{}」中仅允许纯 ASCII 字符，拒绝非法内容「{}」",
                    field.label_zh(),
                    format.display_name_zh(),
                    value
                )
            }
            Self::SynchsafeOutOfRange { value } => {
                format!(
                    "ID3v2 同步安全整数 {} 超出 28 位无符号上限（268435455）",
                    value
                )
            }
            Self::InvalidSynchsafeBytes { bytes } => {
                format!(
                    "ID3v2 同步安全字节序列 [{:#04X}, {:#04X}, {:#04X}, {:#04X}] 非法，每字节最高位必须为 0",
                    bytes[0], bytes[1], bytes[2], bytes[3]
                )
            }
            Self::DuplicateCueMarkerId { marker_id } => {
                format!(
                    "广播标记点编号 {} 重复，每个 Cue 标记必须具有唯一编号",
                    marker_id
                )
            }
        }
    }
}

impl fmt::Display for MetadataMappingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for MetadataMappingError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FieldDisposition {
    Exact,
    Normalized,
    Truncated,
    DowngradedToCustom,
    DroppedUnsupported,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MappingDiagnostic {
    pub field: CanonicalField,
    pub target_key: String,
    pub disposition: FieldDisposition,
    pub detail_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Id3FrameEntry {
    pub frame_id: String,
    pub description: Option<String>,
    pub language: Option<String>,
    pub values: Vec<String>,
    pub encoding: TextEncodingMode,
    pub payload_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Id3CompiledTag {
    pub version_major: u8,
    pub version_minor: u8,
    pub frames: Vec<Id3FrameEntry>,
    pub padding_bytes: usize,
    pub total_body_bytes: u32,
    pub synchsafe_size_header: [u8; 4],
    pub diagnostics: Vec<MappingDiagnostic>,
    pub checksum_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VorbisCommentEntry {
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VorbisPictureSummary {
    pub role: PictureRole,
    pub mime_type: String,
    pub description: String,
    pub width_px: u32,
    pub height_px: u32,
    pub byte_size: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VorbisCompiledBlock {
    pub vendor: String,
    pub entries: Vec<VorbisCommentEntry>,
    pub pictures: Vec<VorbisPictureSummary>,
    pub comment_block_bytes: usize,
    pub diagnostics: Vec<MappingDiagnostic>,
    pub checksum_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BwfBextChunkSpec {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: String,
    pub origination_time: String,
    pub time_reference_low: u32,
    pub time_reference_high: u32,
    pub version: u16,
    pub umid_bytes_padded: [u8; 64],
    pub loudness_value: i16,
    pub loudness_range: i16,
    pub max_true_peak_level: i16,
    pub max_momentary_loudness: i16,
    pub max_short_term_loudness: i16,
    pub coding_history_lines: Vec<String>,
    pub total_chunk_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BwfCompiledPackage {
    pub bext: BwfBextChunkSpec,
    pub riff_info: BTreeMap<String, String>,
    pub riff_info_chunk_bytes: usize,
    pub ixml_fields: BTreeMap<String, String>,
    pub cue_markers: Vec<CueMarkerMetadata>,
    pub diagnostics: Vec<MappingDiagnostic>,
    pub checksum_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompiledMetadataArtifact {
    Id3(Id3CompiledTag),
    Vorbis(VorbisCompiledBlock),
    Bwf(BwfCompiledPackage),
}

impl CompiledMetadataArtifact {
    pub fn target_format(&self) -> MetadataTargetFormat {
        match self {
            Self::Id3(tag) => {
                if tag.version_major == 3 {
                    MetadataTargetFormat::Id3v23
                } else {
                    MetadataTargetFormat::Id3v24
                }
            }
            Self::Vorbis(_) => MetadataTargetFormat::VorbisComment,
            Self::Bwf(_) => MetadataTargetFormat::BwfWav,
        }
    }

    pub fn diagnostics(&self) -> &[MappingDiagnostic] {
        match self {
            Self::Id3(tag) => &tag.diagnostics,
            Self::Vorbis(block) => &block.diagnostics,
            Self::Bwf(pkg) => &pkg.diagnostics,
        }
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        match self {
            Self::Id3(tag) => tag.checksum_fnv1a64,
            Self::Vorbis(block) => block.checksum_fnv1a64,
            Self::Bwf(pkg) => pkg.checksum_fnv1a64,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatFidelitySummary {
    pub format: MetadataTargetFormat,
    pub exact_count: usize,
    pub normalized_count: usize,
    pub truncated_count: usize,
    pub downgraded_count: usize,
    pub dropped_count: usize,
    pub fidelity_bps: u32,
    pub checksum_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiFormatExportBundle {
    pub artifacts: BTreeMap<MetadataTargetFormat, CompiledMetadataArtifact>,
    pub summaries: BTreeMap<MetadataTargetFormat, FormatFidelitySummary>,
    pub bundle_checksum_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetadataDiffReport {
    pub format: MetadataTargetFormat,
    pub added_keys: BTreeSet<String>,
    pub removed_keys: BTreeSet<String>,
    pub changed_keys: BTreeMap<String, (String, String)>,
}

pub fn encode_synchsafe_u28(value: u32) -> Result<[u8; 4], MetadataMappingError> {
    if value > 0x0FFF_FFFF {
        return Err(MetadataMappingError::SynchsafeOutOfRange { value });
    }
    Ok([
        ((value >> 21) & 0x7F) as u8,
        ((value >> 14) & 0x7F) as u8,
        ((value >> 7) & 0x7F) as u8,
        (value & 0x7F) as u8,
    ])
}

pub fn decode_synchsafe_u28(bytes: [u8; 4]) -> Result<u32, MetadataMappingError> {
    if (bytes[0] | bytes[1] | bytes[2] | bytes[3]) & 0x80 != 0 {
        return Err(MetadataMappingError::InvalidSynchsafeBytes { bytes });
    }
    Ok(((bytes[0] as u32) << 21)
        | ((bytes[1] as u32) << 14)
        | ((bytes[2] as u32) << 7)
        | (bytes[3] as u32))
}

pub fn normalize_and_validate_isrc(raw: &str) -> Result<String, MetadataMappingError> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| *c != '-' && *c != ' ')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let bytes = cleaned.as_bytes();
    if bytes.len() != 12 {
        return Err(MetadataMappingError::InvalidIsrc {
            value: raw.to_string(),
        });
    }
    let country_ok = bytes[0].is_ascii_uppercase() && bytes[1].is_ascii_uppercase();
    let registrant_ok = bytes[2..5].iter().all(|b| b.is_ascii_alphanumeric());
    let digits_ok = bytes[5..12].iter().all(|b| b.is_ascii_digit());
    if !country_ok || !registrant_ok || !digits_ok {
        return Err(MetadataMappingError::InvalidIsrc {
            value: raw.to_string(),
        });
    }
    Ok(cleaned)
}

pub fn validate_upc_ean(raw: &str) -> Result<String, MetadataMappingError> {
    let digits: String = raw
        .trim()
        .chars()
        .filter(|c| *c != '-' && *c != ' ')
        .collect();
    if digits.len() != 12 && digits.len() != 13 {
        return Err(MetadataMappingError::InvalidUpcEan {
            value: raw.to_string(),
            reason: format!(
                "长度必须为 12 位（UPC-A）或 13 位（EAN-13），实际为 {} 位",
                digits.len()
            ),
        });
    }
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(MetadataMappingError::InvalidUpcEan {
            value: raw.to_string(),
            reason: "条码包含非数字字符".to_string(),
        });
    }
    let nums: Vec<u32> = digits.bytes().map(|b| (b - b'0') as u32).collect();
    let check_digit = nums[nums.len() - 1];
    let payload = &nums[..nums.len() - 1];
    let mut sum = 0u32;
    for (idx, digit) in payload.iter().rev().enumerate() {
        let weight = if idx % 2 == 0 { 3 } else { 1 };
        sum += digit * weight;
    }
    let target_check = (10 - (sum % 10)) % 10;
    if check_digit != target_check {
        return Err(MetadataMappingError::InvalidUpcEan {
            value: raw.to_string(),
            reason: format!(
                "GS1 校验位错误：期望 {}，实际 {}",
                target_check, check_digit
            ),
        });
    }
    Ok(digits)
}

pub fn validate_initial_key(raw: &str) -> Result<String, MetadataMappingError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 3 {
        return Err(MetadataMappingError::InvalidInitialKey {
            value: raw.to_string(),
        });
    }
    let bytes = trimmed.as_bytes();
    let root_ok = matches!(bytes[0], b'A'..=b'G');
    if !root_ok {
        return Err(MetadataMappingError::InvalidInitialKey {
            value: raw.to_string(),
        });
    }
    let rest = &trimmed[1..];
    let rest_ok = matches!(rest, "" | "#" | "b" | "m" | "#m" | "bm");
    if !rest_ok {
        return Err(MetadataMappingError::InvalidInitialKey {
            value: raw.to_string(),
        });
    }
    Ok(trimmed.to_string())
}

pub fn parse_umid_hex_to_64_bytes(raw: &str) -> Result<[u8; 64], MetadataMappingError> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| *c != '-' && *c != ' ')
        .collect();
    if cleaned.len() != 64 && cleaned.len() != 128 {
        return Err(MetadataMappingError::InvalidUmid {
            value: raw.to_string(),
        });
    }
    let bytes = cleaned.as_bytes();
    let mut out = [0u8; 64];
    for i in 0..(bytes.len() / 2) {
        let hi = hex_nibble(bytes[i * 2]).ok_or_else(|| MetadataMappingError::InvalidUmid {
            value: raw.to_string(),
        })?;
        let lo = hex_nibble(bytes[i * 2 + 1]).ok_or_else(|| MetadataMappingError::InvalidUmid {
            value: raw.to_string(),
        })?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

pub fn validate_vorbis_key(key: &str) -> Result<String, MetadataMappingError> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err(MetadataMappingError::InvalidVorbisKey {
            key: key.to_string(),
        });
    }
    for b in trimmed.bytes() {
        if !(0x20..=0x7D).contains(&b) || b == b'=' {
            return Err(MetadataMappingError::InvalidVorbisKey {
                key: key.to_string(),
            });
        }
    }
    Ok(trimmed.to_ascii_uppercase())
}

pub fn validate_canonical_metadata(
    meta: &CanonicalProjectMetadata,
) -> Result<(), MetadataMappingError> {
    if let Some(num) = meta.track_number {
        if num == 0 || meta.track_total.is_some_and(|t| t == 0 || num > t) {
            return Err(MetadataMappingError::InvalidNumbering {
                field: CanonicalField::TrackNumber,
                number: num,
                total: meta.track_total,
            });
        }
    } else if let Some(total) = meta.track_total {
        if total == 0 {
            return Err(MetadataMappingError::InvalidNumbering {
                field: CanonicalField::TrackNumber,
                number: 0,
                total: Some(total),
            });
        }
    }

    if let Some(num) = meta.disc_number {
        if num == 0 || meta.disc_total.is_some_and(|t| t == 0 || num > t) {
            return Err(MetadataMappingError::InvalidNumbering {
                field: CanonicalField::DiscNumber,
                number: num,
                total: meta.disc_total,
            });
        }
    } else if let Some(total) = meta.disc_total {
        if total == 0 {
            return Err(MetadataMappingError::InvalidNumbering {
                field: CanonicalField::DiscNumber,
                number: 0,
                total: Some(total),
            });
        }
    }

    if let Some(date) = &meta.release_date {
        date.validate()?;
    }

    if let Some(bpm) = meta.bpm_hundredths {
        if !(100..=99_900).contains(&bpm) {
            return Err(MetadataMappingError::InvalidBpm {
                value_hundredths: bpm,
            });
        }
    }

    if let Some(key) = &meta.initial_key {
        validate_initial_key(key)?;
    }

    if let Some(isrc) = &meta.isrc {
        normalize_and_validate_isrc(isrc)?;
    }

    if let Some(upc) = &meta.upc_ean {
        validate_upc_ean(upc)?;
    }

    if let Some(lang) = &meta.language_iso639_2 {
        if !is_valid_iso639_2(lang) {
            return Err(MetadataMappingError::InvalidLanguageCode {
                value: lang.clone(),
            });
        }
    }

    if let Some(bwf) = &meta.broadcast {
        if !(8_000..=384_000).contains(&bwf.sample_rate_hz) {
            return Err(MetadataMappingError::InvalidSampleRate {
                sample_rate_hz: bwf.sample_rate_hz,
            });
        }
        if bwf.bwf_version > 2 {
            return Err(MetadataMappingError::InvalidBwfVersion {
                version: bwf.bwf_version,
            });
        }
        if let Some(umid) = &bwf.umid_hex {
            parse_umid_hex_to_64_bytes(umid)?;
        }
        if let Some(loudness) = &bwf.loudness {
            loudness.validate()?;
        }
        let mut seen_markers = BTreeSet::new();
        for marker in &bwf.cue_markers {
            if !seen_markers.insert(marker.marker_id) {
                return Err(MetadataMappingError::DuplicateCueMarkerId {
                    marker_id: marker.marker_id,
                });
            }
        }
    }

    for art in &meta.artworks {
        let mime_ok = matches!(
            art.mime_type.as_str(),
            "image/jpeg" | "image/png" | "image/webp"
        );
        if !mime_ok {
            return Err(MetadataMappingError::InvalidArtwork {
                reason: format!(
                    "不支持的封面 MIME 类型「{}」，仅支持 image/jpeg、image/png 或 image/webp",
                    art.mime_type
                ),
            });
        }
        if art.width_px == 0 || art.height_px == 0 || art.byte_size == 0 {
            return Err(MetadataMappingError::InvalidArtwork {
                reason: "封面宽度、高度与字节大小均必须大于 0".to_string(),
            });
        }
    }

    for key in meta.custom_fields.keys() {
        let trimmed = key.trim();
        if trimmed.is_empty() || trimmed.bytes().any(|b| b < 0x20 || b == 0x7F || b == b'=') {
            return Err(MetadataMappingError::InvalidCustomFieldKey { key: key.clone() });
        }
    }

    Ok(())
}

pub fn build_mapping_matrix() -> BTreeMap<(CanonicalField, MetadataTargetFormat), FieldMappingRule>
{
    let mut matrix = BTreeMap::new();
    for field in CanonicalField::all() {
        for format in MetadataTargetFormat::all() {
            let rule = lookup_field_mapping_rule(field, format);
            matrix.insert((field, format), rule);
        }
    }
    matrix
}

pub fn lookup_field_mapping_rule(
    field: CanonicalField,
    format: MetadataTargetFormat,
) -> FieldMappingRule {
    let (container, primary_key, secondary_keys, max_bytes, ascii_only, multi_value, lossy) =
        match (field, format) {
            (CanonicalField::Title, MetadataTargetFormat::Id3v23) => (
                MetadataContainerKind::Id3TextFrame,
                "TIT2",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Title, MetadataTargetFormat::Id3v24) => (
                MetadataContainerKind::Id3TextFrame,
                "TIT2",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Title, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "TITLE",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (CanonicalField::Title, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::RiffInfoChunk,
                "INAM",
                &["bext.Description"][..],
                Some(256),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (
                CanonicalField::Subtitle,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3TextFrame,
                "TIT3",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Subtitle, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "SUBTITLE",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (CanonicalField::Subtitle, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::IxmlExtension,
                "IXML:SUBTITLE",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (
                CanonicalField::Album,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3TextFrame,
                "TALB",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Album, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "ALBUM",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (CanonicalField::Album, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::RiffInfoChunk,
                "IPRD",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (
                CanonicalField::AlbumArtist,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3TextFrame,
                "TPE2",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::AlbumArtist, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "ALBUMARTIST",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (CanonicalField::AlbumArtist, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::IxmlExtension,
                "IXML:ALBUMARTIST",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::Artists, MetadataTargetFormat::Id3v23) => (
                MetadataContainerKind::Id3TextFrame,
                "TPE1",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::SlashDelimited,
                true,
            ),
            (CanonicalField::Artists, MetadataTargetFormat::Id3v24) => (
                MetadataContainerKind::Id3TextFrame,
                "TPE1",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::NullDelimited,
                false,
            ),
            (CanonicalField::Artists, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "ARTIST",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (CanonicalField::Artists, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::RiffInfoChunk,
                "IART",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::SemicolonDelimited,
                true,
            ),
            (CanonicalField::Composers, MetadataTargetFormat::Id3v23) => (
                MetadataContainerKind::Id3TextFrame,
                "TCOM",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::SlashDelimited,
                true,
            ),
            (CanonicalField::Composers, MetadataTargetFormat::Id3v24) => (
                MetadataContainerKind::Id3TextFrame,
                "TCOM",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::NullDelimited,
                false,
            ),
            (CanonicalField::Composers, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "COMPOSER",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (CanonicalField::Composers, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::IxmlExtension,
                "IXML:COMPOSER",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::SemicolonDelimited,
                true,
            ),
            (CanonicalField::Conductors, MetadataTargetFormat::Id3v23) => (
                MetadataContainerKind::Id3TextFrame,
                "TPE3",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::SlashDelimited,
                true,
            ),
            (CanonicalField::Conductors, MetadataTargetFormat::Id3v24) => (
                MetadataContainerKind::Id3TextFrame,
                "TPE3",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::NullDelimited,
                false,
            ),
            (CanonicalField::Conductors, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "CONDUCTOR",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (CanonicalField::Conductors, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::IxmlExtension,
                "IXML:CONDUCTOR",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::SemicolonDelimited,
                true,
            ),
            (CanonicalField::Lyricists, MetadataTargetFormat::Id3v23) => (
                MetadataContainerKind::Id3TextFrame,
                "TEXT",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::SlashDelimited,
                true,
            ),
            (CanonicalField::Lyricists, MetadataTargetFormat::Id3v24) => (
                MetadataContainerKind::Id3TextFrame,
                "TEXT",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::NullDelimited,
                false,
            ),
            (CanonicalField::Lyricists, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "LYRICIST",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (CanonicalField::Lyricists, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::IxmlExtension,
                "IXML:LYRICIST",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::SemicolonDelimited,
                true,
            ),
            (
                CanonicalField::Producers,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3UserTextFrame,
                "TXXX:PRODUCER",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::SemicolonDelimited,
                true,
            ),
            (CanonicalField::Producers, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "PRODUCER",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (CanonicalField::Producers, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::IxmlExtension,
                "IXML:PRODUCER",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::SemicolonDelimited,
                true,
            ),
            (
                CanonicalField::Engineers,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3UserTextFrame,
                "TXXX:ENGINEER",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::SemicolonDelimited,
                true,
            ),
            (CanonicalField::Engineers, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "ENGINEER",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (CanonicalField::Engineers, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::RiffInfoChunk,
                "IENG",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::SemicolonDelimited,
                true,
            ),
            (CanonicalField::Genres, MetadataTargetFormat::Id3v23) => (
                MetadataContainerKind::Id3TextFrame,
                "TCON",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::SlashDelimited,
                true,
            ),
            (CanonicalField::Genres, MetadataTargetFormat::Id3v24) => (
                MetadataContainerKind::Id3TextFrame,
                "TCON",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::NullDelimited,
                false,
            ),
            (CanonicalField::Genres, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "GENRE",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (CanonicalField::Genres, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::RiffInfoChunk,
                "IGNR",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::SemicolonDelimited,
                true,
            ),
            (
                CanonicalField::TrackNumber,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3TextFrame,
                "TRCK",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::TrackNumber, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "TRACKNUMBER",
                &["TRACKTOTAL"][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::TrackNumber, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::RiffInfoChunk,
                "ITRK",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (
                CanonicalField::DiscNumber,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3TextFrame,
                "TPOS",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::DiscNumber, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "DISCNUMBER",
                &["DISCTOTAL"][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::DiscNumber, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::IxmlExtension,
                "IXML:DISCNUMBER",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::ReleaseDate, MetadataTargetFormat::Id3v23) => (
                MetadataContainerKind::Id3TextFrame,
                "TYER",
                &["TDAT", "TIME"][..],
                Some(4),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::ReleaseDate, MetadataTargetFormat::Id3v24) => (
                MetadataContainerKind::Id3TextFrame,
                "TDRC",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::ReleaseDate, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "DATE",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::ReleaseDate, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::BwfBextField,
                "bext.OriginationDate",
                &["bext.OriginationTime", "INFO.ICRD"][..],
                Some(10),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Bpm, MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24) => (
                MetadataContainerKind::Id3TextFrame,
                "TBPM",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::Bpm, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "BPM",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Bpm, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::IxmlExtension,
                "IXML:BPM",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (
                CanonicalField::InitialKey,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3TextFrame,
                "TKEY",
                &[][..],
                Some(3),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::InitialKey, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "INITIALKEY",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::InitialKey, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::IxmlExtension,
                "IXML:INITIALKEY",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::Isrc, MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24) => {
                (
                    MetadataContainerKind::Id3TextFrame,
                    "TSRC",
                    &[][..],
                    Some(12),
                    true,
                    MultiValueJoinStrategy::FirstValueOnly,
                    false,
                )
            }
            (CanonicalField::Isrc, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "ISRC",
                &[][..],
                Some(12),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Isrc, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::RiffInfoChunk,
                "ISRC",
                &[][..],
                Some(12),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (
                CanonicalField::UpcEan,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3UserTextFrame,
                "TXXX:BARCODE",
                &[][..],
                Some(13),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::UpcEan, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "BARCODE",
                &[][..],
                Some(13),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::UpcEan, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::IxmlExtension,
                "IXML:BARCODE",
                &[][..],
                Some(13),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (
                CanonicalField::Copyright,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3TextFrame,
                "TCOP",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Copyright, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "COPYRIGHT",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Copyright, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::RiffInfoChunk,
                "ICOP",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (
                CanonicalField::Publisher,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3TextFrame,
                "TPUB",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Publisher, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "ORGANIZATION",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Publisher, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::IxmlExtension,
                "IXML:PUBLISHER",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (
                CanonicalField::Encoder,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3TextFrame,
                "TSSE",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Encoder, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "ENCODER",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Encoder, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::RiffInfoChunk,
                "ISFT",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (
                CanonicalField::Comment,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3CommentFrame,
                "COMM",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Comment, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "COMMENT",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (CanonicalField::Comment, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::RiffInfoChunk,
                "ICMT",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (
                CanonicalField::Language,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3TextFrame,
                "TLAN",
                &[][..],
                Some(3),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Language, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "LANGUAGE",
                &[][..],
                Some(3),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Language, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::IxmlExtension,
                "IXML:LANGUAGE",
                &[][..],
                Some(3),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (
                CanonicalField::Originator,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3UserTextFrame,
                "TXXX:BWF_ORIGINATOR",
                &[][..],
                Some(32),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::Originator, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "BWF_ORIGINATOR",
                &[][..],
                Some(32),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::Originator, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::BwfBextField,
                "bext.Originator",
                &[][..],
                Some(32),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (
                CanonicalField::OriginatorReference,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3UserTextFrame,
                "TXXX:BWF_ORIGINATOR_REF",
                &[][..],
                Some(32),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::OriginatorReference, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "BWF_ORIGINATOR_REF",
                &[][..],
                Some(32),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::OriginatorReference, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::BwfBextField,
                "bext.OriginatorReference",
                &[][..],
                Some(32),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (
                CanonicalField::TimeReferenceSamples,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3UserTextFrame,
                "TXXX:BWF_TIME_REFERENCE",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::TimeReferenceSamples, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "BWF_TIME_REFERENCE",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::TimeReferenceSamples, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::BwfBextField,
                "bext.TimeReference",
                &[][..],
                Some(8),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::Umid, MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24) => {
                (
                    MetadataContainerKind::Id3UserTextFrame,
                    "TXXX:SMPTE_UMID",
                    &[][..],
                    Some(128),
                    true,
                    MultiValueJoinStrategy::FirstValueOnly,
                    true,
                )
            }
            (CanonicalField::Umid, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "SMPTE_UMID",
                &[][..],
                Some(128),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::Umid, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::BwfBextField,
                "bext.UMID",
                &[][..],
                Some(64),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (
                CanonicalField::Loudness,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3UserTextFrame,
                "TXXX:EBU_R128_LOUDNESS",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::Loudness, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "EBU_R128_LOUDNESS",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::Loudness, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::BwfBextField,
                "bext.LoudnessValue",
                &[
                    "bext.LoudnessRange",
                    "bext.MaxTruePeakLevel",
                    "bext.MaxMomentaryLoudness",
                    "bext.MaxShortTermLoudness",
                ][..],
                Some(10),
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (
                CanonicalField::CodingHistory,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Unsupported,
                "",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (CanonicalField::CodingHistory, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "BWF_CODING_HISTORY",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::RepeatedEntries,
                true,
            ),
            (CanonicalField::CodingHistory, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::BwfBextField,
                "bext.CodingHistory",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (
                CanonicalField::ReplayGain,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3UserTextFrame,
                "TXXX:REPLAYGAIN_TRACK_GAIN",
                &[
                    "TXXX:REPLAYGAIN_TRACK_PEAK",
                    "TXXX:REPLAYGAIN_ALBUM_GAIN",
                    "TXXX:REPLAYGAIN_ALBUM_PEAK",
                ][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::ReplayGain, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "REPLAYGAIN_TRACK_GAIN",
                &[
                    "REPLAYGAIN_TRACK_PEAK",
                    "REPLAYGAIN_ALBUM_GAIN",
                    "REPLAYGAIN_ALBUM_PEAK",
                ][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                false,
            ),
            (CanonicalField::ReplayGain, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::Unsupported,
                "",
                &[][..],
                None,
                true,
                MultiValueJoinStrategy::FirstValueOnly,
                true,
            ),
            (
                CanonicalField::Artwork,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3PictureFrame,
                "APIC",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (CanonicalField::Artwork, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisPictureBlock,
                "METADATA_BLOCK_PICTURE",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (CanonicalField::Artwork, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::Unsupported,
                "",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                true,
            ),
            (
                CanonicalField::CustomFields,
                MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24,
            ) => (
                MetadataContainerKind::Id3UserTextFrame,
                "TXXX",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::SemicolonDelimited,
                false,
            ),
            (CanonicalField::CustomFields, MetadataTargetFormat::VorbisComment) => (
                MetadataContainerKind::VorbisTag,
                "CUSTOM",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::RepeatedEntries,
                false,
            ),
            (CanonicalField::CustomFields, MetadataTargetFormat::BwfWav) => (
                MetadataContainerKind::IxmlExtension,
                "IXML:USER",
                &[][..],
                None,
                false,
                MultiValueJoinStrategy::SemicolonDelimited,
                true,
            ),
        };

    FieldMappingRule {
        field,
        format,
        container,
        primary_key,
        secondary_keys,
        max_bytes,
        ascii_only,
        multi_value,
        lossy_conversion: lossy,
    }
}

pub fn compile_metadata_for_format(
    meta: &CanonicalProjectMetadata,
    config: &ExportMappingConfig,
) -> Result<CompiledMetadataArtifact, MetadataMappingError> {
    validate_canonical_metadata(meta)?;
    config.validate()?;
    match config.target_format {
        MetadataTargetFormat::Id3v23 | MetadataTargetFormat::Id3v24 => Ok(
            CompiledMetadataArtifact::Id3(compile_id3_tag(meta, config)?),
        ),
        MetadataTargetFormat::VorbisComment => Ok(CompiledMetadataArtifact::Vorbis(
            compile_vorbis_comment(meta, config)?,
        )),
        MetadataTargetFormat::BwfWav => Ok(CompiledMetadataArtifact::Bwf(compile_bwf_package(
            meta, config,
        )?)),
    }
}

pub fn compile_multi_format_bundle(
    meta: &CanonicalProjectMetadata,
    configs: &[ExportMappingConfig],
) -> Result<MultiFormatExportBundle, MetadataMappingError> {
    validate_canonical_metadata(meta)?;
    let mut artifacts = BTreeMap::new();
    let mut summaries = BTreeMap::new();
    let mut hasher = Fnv1a64::new();

    for cfg in configs {
        let artifact = compile_metadata_for_format(meta, cfg)?;
        let summary = compute_fidelity_summary(&artifact);
        hasher.write_str(cfg.target_format.format_code());
        hasher.write_u64(summary.checksum_fnv1a64);
        summaries.insert(cfg.target_format, summary);
        artifacts.insert(cfg.target_format, artifact);
    }

    Ok(MultiFormatExportBundle {
        artifacts,
        summaries,
        bundle_checksum_fnv1a64: hasher.finish(),
    })
}

pub fn compute_fidelity_summary(artifact: &CompiledMetadataArtifact) -> FormatFidelitySummary {
    let mut exact = 0usize;
    let mut normalized = 0usize;
    let mut truncated = 0usize;
    let mut downgraded = 0usize;
    let mut dropped = 0usize;

    for diag in artifact.diagnostics() {
        match diag.disposition {
            FieldDisposition::Exact => exact += 1,
            FieldDisposition::Normalized => normalized += 1,
            FieldDisposition::Truncated => truncated += 1,
            FieldDisposition::DowngradedToCustom => downgraded += 1,
            FieldDisposition::DroppedUnsupported => dropped += 1,
        }
    }

    let total = exact + normalized + truncated + downgraded + dropped;
    let fidelity_bps = if total == 0 {
        10_000
    } else {
        let weighted = exact * 10_000 + normalized * 9_500 + downgraded * 8_000 + truncated * 6_500;
        (weighted / total) as u32
    };

    FormatFidelitySummary {
        format: artifact.target_format(),
        exact_count: exact,
        normalized_count: normalized,
        truncated_count: truncated,
        downgraded_count: downgraded,
        dropped_count: dropped,
        fidelity_bps,
        checksum_fnv1a64: artifact.checksum_fnv1a64(),
    }
}

pub fn diff_compiled_artifacts(
    before: &CompiledMetadataArtifact,
    after: &CompiledMetadataArtifact,
) -> Result<MetadataDiffReport, MetadataMappingError> {
    let before_map = flatten_artifact_kv(before);
    let after_map = flatten_artifact_kv(after);
    let mut added_keys = BTreeSet::new();
    let mut removed_keys = BTreeSet::new();
    let mut changed_keys = BTreeMap::new();

    for (k, v_after) in &after_map {
        match before_map.get(k) {
            None => {
                added_keys.insert(k.clone());
            }
            Some(v_before) => {
                if v_before != v_after {
                    changed_keys.insert(k.clone(), (v_before.clone(), v_after.clone()));
                }
            }
        }
    }
    for k in before_map.keys() {
        if !after_map.contains_key(k) {
            removed_keys.insert(k.clone());
        }
    }

    Ok(MetadataDiffReport {
        format: after.target_format(),
        added_keys,
        removed_keys,
        changed_keys,
    })
}

pub fn reconstruct_canonical_from_vorbis(
    block: &VorbisCompiledBlock,
) -> Result<CanonicalProjectMetadata, MetadataMappingError> {
    let mut meta = CanonicalProjectMetadata::default();
    let mut track_gain: Option<i32> = None;
    let mut track_peak: Option<u32> = None;
    let mut album_gain: Option<i32> = None;
    let mut album_peak: Option<u32> = None;

    for entry in &block.entries {
        let key = entry.key.to_ascii_uppercase();
        let val = entry.value.clone();
        match key.as_str() {
            "TITLE" => meta.title = Some(val),
            "SUBTITLE" => meta.subtitle = Some(val),
            "ALBUM" => meta.album = Some(val),
            "ALBUMARTIST" => meta.album_artist = Some(val),
            "ARTIST" => meta.artists.push(val),
            "COMPOSER" => meta.composers.push(val),
            "CONDUCTOR" => meta.conductors.push(val),
            "LYRICIST" => meta.lyricists.push(val),
            "PRODUCER" => meta.producers.push(val),
            "ENGINEER" => meta.engineers.push(val),
            "GENRE" => meta.genres.push(val),
            "TRACKNUMBER" => {
                if let Ok(n) = val.parse::<u16>() {
                    meta.track_number = Some(n);
                }
            }
            "TRACKTOTAL" => {
                if let Ok(n) = val.parse::<u16>() {
                    meta.track_total = Some(n);
                }
            }
            "DISCNUMBER" => {
                if let Ok(n) = val.parse::<u16>() {
                    meta.disc_number = Some(n);
                }
            }
            "DISCTOTAL" => {
                if let Ok(n) = val.parse::<u16>() {
                    meta.disc_total = Some(n);
                }
            }
            "DATE" => {
                meta.release_date = Some(MetadataDate::parse_iso8601(&val)?);
            }
            "BPM" => {
                if let Some(h) = parse_bpm_to_hundredths(&val) {
                    meta.bpm_hundredths = Some(h);
                }
            }
            "INITIALKEY" => meta.initial_key = Some(val),
            "ISRC" => meta.isrc = Some(normalize_and_validate_isrc(&val)?),
            "BARCODE" => meta.upc_ean = Some(validate_upc_ean(&val)?),
            "COPYRIGHT" => meta.copyright = Some(val),
            "ORGANIZATION" => meta.publisher = Some(val),
            "ENCODER" => meta.encoder = Some(val),
            "COMMENT" => meta.comment = Some(val),
            "LANGUAGE" => meta.language_iso639_2 = Some(val),
            "REPLAYGAIN_TRACK_GAIN" => track_gain = parse_replaygain_db(&val),
            "REPLAYGAIN_TRACK_PEAK" => track_peak = parse_replaygain_peak(&val),
            "REPLAYGAIN_ALBUM_GAIN" => album_gain = parse_replaygain_db(&val),
            "REPLAYGAIN_ALBUM_PEAK" => album_peak = parse_replaygain_peak(&val),
            _ => {
                meta.custom_fields.entry(key).or_default().push(val);
            }
        }
    }

    if let (Some(tg), Some(tp)) = (track_gain, track_peak) {
        meta.replay_gain = Some(ReplayGainMetadata {
            track_gain_centi_db: tg,
            track_peak_micro: tp,
            album_gain_centi_db: album_gain,
            album_peak_micro: album_peak,
        });
    }

    for pic in &block.pictures {
        meta.artworks.push(ArtworkDescriptor {
            mime_type: pic.mime_type.clone(),
            role: pic.role,
            description: pic.description.clone(),
            width_px: pic.width_px,
            height_px: pic.height_px,
            byte_size: pic.byte_size,
            sha256_prefix_hex: String::new(),
        });
    }

    Ok(meta)
}

pub fn reconstruct_canonical_from_id3(
    tag: &Id3CompiledTag,
) -> Result<CanonicalProjectMetadata, MetadataMappingError> {
    let mut meta = CanonicalProjectMetadata::default();
    let mut year_part: Option<u16> = None;
    let mut month_part: Option<u8> = None;
    let mut day_part: Option<u8> = None;
    let mut hour_part: Option<u8> = None;
    let mut min_part: Option<u8> = None;

    for frame in &tag.frames {
        let first = match frame.values.first() {
            Some(v) => v.clone(),
            None => String::new(),
        };
        match frame.frame_id.as_str() {
            "TIT2" => meta.title = Some(first),
            "TIT3" => meta.subtitle = Some(first),
            "TALB" => meta.album = Some(first),
            "TPE2" => meta.album_artist = Some(first),
            "TPE1" => meta.artists = split_id3_multi_values(&frame.values, tag.version_major),
            "TCOM" => meta.composers = split_id3_multi_values(&frame.values, tag.version_major),
            "TPE3" => meta.conductors = split_id3_multi_values(&frame.values, tag.version_major),
            "TEXT" => meta.lyricists = split_id3_multi_values(&frame.values, tag.version_major),
            "TCON" => meta.genres = split_id3_multi_values(&frame.values, tag.version_major),
            "TRCK" => {
                let (n, t) = parse_slash_pair(&first);
                meta.track_number = n;
                meta.track_total = t;
            }
            "TPOS" => {
                let (n, t) = parse_slash_pair(&first);
                meta.disc_number = n;
                meta.disc_total = t;
            }
            "TDRC" => {
                meta.release_date = Some(MetadataDate::parse_iso8601(&first)?);
            }
            "TYER" => {
                if let Ok(y) = first.parse::<u16>() {
                    year_part = Some(y);
                }
            }
            "TDAT" => {
                if first.len() == 4 {
                    day_part = first[0..2].parse::<u8>().ok();
                    month_part = first[2..4].parse::<u8>().ok();
                }
            }
            "TIME" => {
                if first.len() == 4 {
                    hour_part = first[0..2].parse::<u8>().ok();
                    min_part = first[2..4].parse::<u8>().ok();
                }
            }
            "TBPM" => {
                if let Some(h) = parse_bpm_to_hundredths(&first) {
                    meta.bpm_hundredths = Some(h);
                }
            }
            "TKEY" => meta.initial_key = Some(first),
            "TSRC" => meta.isrc = Some(normalize_and_validate_isrc(&first)?),
            "TCOP" => meta.copyright = Some(first),
            "TPUB" => meta.publisher = Some(first),
            "TSSE" => meta.encoder = Some(first),
            "COMM" => meta.comment = Some(first),
            "TLAN" => meta.language_iso639_2 = Some(first),
            "TXXX" => {
                if let Some(desc) = &frame.description {
                    match desc.as_str() {
                        "PRODUCER" => {
                            meta.producers =
                                first.split(';').map(|s| s.trim().to_string()).collect();
                        }
                        "ENGINEER" => {
                            meta.engineers =
                                first.split(';').map(|s| s.trim().to_string()).collect();
                        }
                        "BARCODE" => meta.upc_ean = Some(validate_upc_ean(&first)?),
                        other => {
                            meta.custom_fields
                                .entry(other.to_string())
                                .or_default()
                                .push(first);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    if meta.release_date.is_none() {
        if let Some(y) = year_part {
            let date = MetadataDate {
                year: y,
                month: month_part,
                day: day_part,
                hour: hour_part,
                minute: min_part,
                second: None,
            };
            date.validate()?;
            meta.release_date = Some(date);
        }
    }

    Ok(meta)
}

pub fn reconstruct_canonical_from_bwf(
    pkg: &BwfCompiledPackage,
) -> Result<CanonicalProjectMetadata, MetadataMappingError> {
    let mut meta = CanonicalProjectMetadata::default();
    if let Some(v) = pkg.riff_info.get("INAM") {
        meta.title = Some(v.clone());
    } else if !pkg.bext.description.is_empty() {
        meta.title = Some(pkg.bext.description.clone());
    }
    if let Some(v) = pkg.riff_info.get("IART") {
        meta.artists = v
            .split(';')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }
    if let Some(v) = pkg.riff_info.get("IPRD") {
        meta.album = Some(v.clone());
    }
    if let Some(v) = pkg.riff_info.get("IGNR") {
        meta.genres = v
            .split(';')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }
    if let Some(v) = pkg.riff_info.get("ICOP") {
        meta.copyright = Some(v.clone());
    }
    if let Some(v) = pkg.riff_info.get("ISFT") {
        meta.encoder = Some(v.clone());
    }
    if let Some(v) = pkg.riff_info.get("ICMT") {
        meta.comment = Some(v.clone());
    }
    if let Some(v) = pkg.riff_info.get("ISRC") {
        meta.isrc = Some(normalize_and_validate_isrc(v)?);
    }
    if let Some(v) = pkg.riff_info.get("ITRK") {
        if let Ok(n) = v.parse::<u16>() {
            meta.track_number = Some(n);
        }
    }
    let combined_dt = format!(
        "{}T{}",
        pkg.bext.origination_date, pkg.bext.origination_time
    );
    if let Ok(dt) = MetadataDate::parse_iso8601(&combined_dt) {
        meta.release_date = Some(dt);
    }
    let time_ref =
        ((pkg.bext.time_reference_high as u64) << 32) | (pkg.bext.time_reference_low as u64);
    let loudness = if pkg.bext.version >= 2 {
        Some(LoudnessMetadata {
            integrated_lufs_centi: pkg.bext.loudness_value,
            loudness_range_lu_centi: pkg.bext.loudness_range,
            max_true_peak_dbtp_centi: pkg.bext.max_true_peak_level,
            max_momentary_lufs_centi: pkg.bext.max_momentary_loudness,
            max_short_term_lufs_centi: pkg.bext.max_short_term_loudness,
        })
    } else {
        None
    };
    meta.broadcast = Some(BroadcastTechnicalMetadata {
        originator: pkg.bext.originator.clone(),
        originator_reference: pkg.bext.originator_reference.clone(),
        time_reference_samples: time_ref,
        sample_rate_hz: 48_000,
        bwf_version: pkg.bext.version,
        umid_hex: None,
        loudness,
        coding_history: Vec::new(),
        cue_markers: pkg.cue_markers.clone(),
    });
    Ok(meta)
}

fn compile_id3_tag(
    meta: &CanonicalProjectMetadata,
    config: &ExportMappingConfig,
) -> Result<Id3CompiledTag, MetadataMappingError> {
    let is_v24 = config.target_format == MetadataTargetFormat::Id3v24;
    let version_major = if is_v24 { 4 } else { 3 };
    let mut frames = Vec::new();
    let mut diagnostics = Vec::new();

    if let Some(title) = &meta.title {
        push_id3_single_text(
            &mut frames,
            &mut diagnostics,
            CanonicalField::Title,
            "TIT2",
            title,
            config.text_encoding,
        );
    }
    if let Some(subtitle) = &meta.subtitle {
        push_id3_single_text(
            &mut frames,
            &mut diagnostics,
            CanonicalField::Subtitle,
            "TIT3",
            subtitle,
            config.text_encoding,
        );
    }
    if let Some(album) = &meta.album {
        push_id3_single_text(
            &mut frames,
            &mut diagnostics,
            CanonicalField::Album,
            "TALB",
            album,
            config.text_encoding,
        );
    }
    if let Some(aa) = &meta.album_artist {
        push_id3_single_text(
            &mut frames,
            &mut diagnostics,
            CanonicalField::AlbumArtist,
            "TPE2",
            aa,
            config.text_encoding,
        );
    }

    push_id3_multi_text(
        &mut frames,
        &mut diagnostics,
        CanonicalField::Artists,
        "TPE1",
        &meta.artists,
        is_v24,
        config.text_encoding,
    );
    push_id3_multi_text(
        &mut frames,
        &mut diagnostics,
        CanonicalField::Composers,
        "TCOM",
        &meta.composers,
        is_v24,
        config.text_encoding,
    );
    push_id3_multi_text(
        &mut frames,
        &mut diagnostics,
        CanonicalField::Conductors,
        "TPE3",
        &meta.conductors,
        is_v24,
        config.text_encoding,
    );
    push_id3_multi_text(
        &mut frames,
        &mut diagnostics,
        CanonicalField::Lyricists,
        "TEXT",
        &meta.lyricists,
        is_v24,
        config.text_encoding,
    );
    push_id3_multi_text(
        &mut frames,
        &mut diagnostics,
        CanonicalField::Genres,
        "TCON",
        &meta.genres,
        is_v24,
        config.text_encoding,
    );

    if !meta.producers.is_empty() {
        let joined = meta.producers.join("; ");
        push_id3_txxx(
            &mut frames,
            &mut diagnostics,
            CanonicalField::Producers,
            "PRODUCER",
            &joined,
            config.text_encoding,
            FieldDisposition::DowngradedToCustom,
            "ID3 无独立制作人标准文本帧，已映射至 TXXX:PRODUCER",
        );
    }
    if !meta.engineers.is_empty() {
        let joined = meta.engineers.join("; ");
        push_id3_txxx(
            &mut frames,
            &mut diagnostics,
            CanonicalField::Engineers,
            "ENGINEER",
            &joined,
            config.text_encoding,
            FieldDisposition::DowngradedToCustom,
            "ID3 无独立录音师标准文本帧，已映射至 TXXX:ENGINEER",
        );
    }

    if let Some(num) = meta.track_number {
        let formatted = match meta.track_total {
            Some(total) => format!("{}/{}", num, total),
            None => num.to_string(),
        };
        push_id3_single_text(
            &mut frames,
            &mut diagnostics,
            CanonicalField::TrackNumber,
            "TRCK",
            &formatted,
            TextEncodingMode::Iso88591,
        );
    }
    if let Some(num) = meta.disc_number {
        let formatted = match meta.disc_total {
            Some(total) => format!("{}/{}", num, total),
            None => num.to_string(),
        };
        push_id3_single_text(
            &mut frames,
            &mut diagnostics,
            CanonicalField::DiscNumber,
            "TPOS",
            &formatted,
            TextEncodingMode::Iso88591,
        );
    }

    if let Some(date) = &meta.release_date {
        if is_v24 {
            let iso = date.format_iso8601();
            push_id3_single_text(
                &mut frames,
                &mut diagnostics,
                CanonicalField::ReleaseDate,
                "TDRC",
                &iso,
                TextEncodingMode::Utf8,
            );
        } else {
            let year_str = format!("{:04}", date.year);
            frames.push(Id3FrameEntry {
                frame_id: "TYER".to_string(),
                description: None,
                language: None,
                values: vec![year_str.clone()],
                encoding: TextEncodingMode::Iso88591,
                payload_bytes: id3_text_payload_bytes(&[year_str], TextEncodingMode::Iso88591),
            });
            if let (Some(m), Some(d)) = (date.month, date.day) {
                let tdat = format!("{:02}{:02}", d, m);
                frames.push(Id3FrameEntry {
                    frame_id: "TDAT".to_string(),
                    description: None,
                    language: None,
                    values: vec![tdat.clone()],
                    encoding: TextEncodingMode::Iso88591,
                    payload_bytes: id3_text_payload_bytes(&[tdat], TextEncodingMode::Iso88591),
                });
            }
            if let (Some(h), Some(min)) = (date.hour, date.minute) {
                let time = format!("{:02}{:02}", h, min);
                frames.push(Id3FrameEntry {
                    frame_id: "TIME".to_string(),
                    description: None,
                    language: None,
                    values: vec![time.clone()],
                    encoding: TextEncodingMode::Iso88591,
                    payload_bytes: id3_text_payload_bytes(&[time], TextEncodingMode::Iso88591),
                });
            }
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::ReleaseDate,
                target_key: "TYER+TDAT+TIME".to_string(),
                disposition: FieldDisposition::Normalized,
                detail_zh: "ID3v2.3 按规范拆分日期至 TYER/TDAT/TIME（秒级精度不保留）".to_string(),
            });
        }
    }

    if let Some(bpm) = meta.bpm_hundredths {
        let rounded = (bpm + 50) / 100;
        let text = rounded.to_string();
        frames.push(Id3FrameEntry {
            frame_id: "TBPM".to_string(),
            description: None,
            language: None,
            values: vec![text.clone()],
            encoding: TextEncodingMode::Iso88591,
            payload_bytes: id3_text_payload_bytes(&[text], TextEncodingMode::Iso88591),
        });
        let disp = if bpm % 100 == 0 {
            FieldDisposition::Exact
        } else {
            FieldDisposition::Normalized
        };
        diagnostics.push(MappingDiagnostic {
            field: CanonicalField::Bpm,
            target_key: "TBPM".to_string(),
            disposition: disp,
            detail_zh: if disp == FieldDisposition::Exact {
                "整数曲速已无损写入 TBPM".to_string()
            } else {
                format!(
                    "ID3 TBPM 规范要求整数，已将 {}.{:02} BPM 四舍五入为 {}",
                    bpm / 100,
                    bpm % 100,
                    rounded
                )
            },
        });
    }

    if let Some(key) = &meta.initial_key {
        let validated = validate_initial_key(key)?;
        push_id3_single_text(
            &mut frames,
            &mut diagnostics,
            CanonicalField::InitialKey,
            "TKEY",
            &validated,
            TextEncodingMode::Iso88591,
        );
    }

    if let Some(isrc) = &meta.isrc {
        let norm = normalize_and_validate_isrc(isrc)?;
        push_id3_single_text(
            &mut frames,
            &mut diagnostics,
            CanonicalField::Isrc,
            "TSRC",
            &norm,
            TextEncodingMode::Iso88591,
        );
    }

    if let Some(upc) = &meta.upc_ean {
        let norm = validate_upc_ean(upc)?;
        push_id3_txxx(
            &mut frames,
            &mut diagnostics,
            CanonicalField::UpcEan,
            "BARCODE",
            &norm,
            TextEncodingMode::Iso88591,
            FieldDisposition::DowngradedToCustom,
            "条码字段已映射至 TXXX:BARCODE",
        );
    }

    if let Some(copy) = &meta.copyright {
        push_id3_single_text(
            &mut frames,
            &mut diagnostics,
            CanonicalField::Copyright,
            "TCOP",
            copy,
            config.text_encoding,
        );
    }
    if let Some(pub_name) = &meta.publisher {
        push_id3_single_text(
            &mut frames,
            &mut diagnostics,
            CanonicalField::Publisher,
            "TPUB",
            pub_name,
            config.text_encoding,
        );
    }
    if let Some(enc) = &meta.encoder {
        push_id3_single_text(
            &mut frames,
            &mut diagnostics,
            CanonicalField::Encoder,
            "TSSE",
            enc,
            config.text_encoding,
        );
    }
    if let Some(comment) = &meta.comment {
        let lang = match &meta.language_iso639_2 {
            Some(v) => v.clone(),
            None => config.default_comment_language.clone(),
        };
        let payload = 1
            + 3
            + encoded_text_bytes("", config.text_encoding, true)
            + encoded_text_bytes(comment, config.text_encoding, false);
        frames.push(Id3FrameEntry {
            frame_id: "COMM".to_string(),
            description: Some(String::new()),
            language: Some(lang),
            values: vec![comment.clone()],
            encoding: config.text_encoding,
            payload_bytes: payload,
        });
        diagnostics.push(MappingDiagnostic {
            field: CanonicalField::Comment,
            target_key: "COMM".to_string(),
            disposition: FieldDisposition::Exact,
            detail_zh: "备注字段已写入标准 COMM 帧".to_string(),
        });
    }
    if let Some(lang) = &meta.language_iso639_2 {
        push_id3_single_text(
            &mut frames,
            &mut diagnostics,
            CanonicalField::Language,
            "TLAN",
            lang,
            TextEncodingMode::Iso88591,
        );
    }

    if let Some(bwf) = &meta.broadcast {
        if !bwf.originator.is_empty() {
            push_id3_txxx(
                &mut frames,
                &mut diagnostics,
                CanonicalField::Originator,
                "BWF_ORIGINATOR",
                &bwf.originator,
                TextEncodingMode::Iso88591,
                FieldDisposition::DowngradedToCustom,
                "广播来源机构已降级写入 TXXX:BWF_ORIGINATOR",
            );
        }
        if !bwf.originator_reference.is_empty() {
            push_id3_txxx(
                &mut frames,
                &mut diagnostics,
                CanonicalField::OriginatorReference,
                "BWF_ORIGINATOR_REF",
                &bwf.originator_reference,
                TextEncodingMode::Iso88591,
                FieldDisposition::DowngradedToCustom,
                "广播来源引用号已降级写入 TXXX:BWF_ORIGINATOR_REF",
            );
        }
        if bwf.time_reference_samples > 0 {
            push_id3_txxx(
                &mut frames,
                &mut diagnostics,
                CanonicalField::TimeReferenceSamples,
                "BWF_TIME_REFERENCE",
                &bwf.time_reference_samples.to_string(),
                TextEncodingMode::Iso88591,
                FieldDisposition::DowngradedToCustom,
                "广播时间参考采样偏移已降级写入 TXXX:BWF_TIME_REFERENCE",
            );
        }
        if let Some(umid) = &bwf.umid_hex {
            push_id3_txxx(
                &mut frames,
                &mut diagnostics,
                CanonicalField::Umid,
                "SMPTE_UMID",
                umid,
                TextEncodingMode::Iso88591,
                FieldDisposition::DowngradedToCustom,
                "SMPTE UMID 已降级写入 TXXX:SMPTE_UMID",
            );
        }
        if let Some(loudness) = &bwf.loudness {
            let summary = format!(
                "I={:.2};LRA={:.2};TP={:.2}",
                loudness.integrated_lufs_centi as f64 / 100.0,
                loudness.loudness_range_lu_centi as f64 / 100.0,
                loudness.max_true_peak_dbtp_centi as f64 / 100.0
            );
            push_id3_txxx(
                &mut frames,
                &mut diagnostics,
                CanonicalField::Loudness,
                "EBU_R128_LOUDNESS",
                &summary,
                TextEncodingMode::Iso88591,
                FieldDisposition::DowngradedToCustom,
                "EBU R128 响度元数据已降级写入 TXXX:EBU_R128_LOUDNESS",
            );
        }
        if !bwf.coding_history.is_empty() {
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::CodingHistory,
                target_key: String::new(),
                disposition: FieldDisposition::DroppedUnsupported,
                detail_zh: "ID3 格式不支持广播 CodingHistory 结构，已跳过".to_string(),
            });
        }
    }

    if config.emit_replay_gain {
        if let Some(rg) = &meta.replay_gain {
            let tg = ReplayGainMetadata::format_gain_db(rg.track_gain_centi_db);
            let tp = ReplayGainMetadata::format_peak(rg.track_peak_micro);
            push_id3_txxx(
                &mut frames,
                &mut diagnostics,
                CanonicalField::ReplayGain,
                "REPLAYGAIN_TRACK_GAIN",
                &tg,
                TextEncodingMode::Iso88591,
                FieldDisposition::Exact,
                "ReplayGain 曲目增益已写入 TXXX:REPLAYGAIN_TRACK_GAIN",
            );
            frames.push(build_id3_txxx_entry(
                "REPLAYGAIN_TRACK_PEAK",
                &tp,
                TextEncodingMode::Iso88591,
            ));
            if let Some(ag) = rg.album_gain_centi_db {
                frames.push(build_id3_txxx_entry(
                    "REPLAYGAIN_ALBUM_GAIN",
                    &ReplayGainMetadata::format_gain_db(ag),
                    TextEncodingMode::Iso88591,
                ));
            }
            if let Some(ap) = rg.album_peak_micro {
                frames.push(build_id3_txxx_entry(
                    "REPLAYGAIN_ALBUM_PEAK",
                    &ReplayGainMetadata::format_peak(ap),
                    TextEncodingMode::Iso88591,
                ));
            }
        }
    }

    if config.include_artwork {
        for art in &meta.artworks {
            if art.byte_size > config.max_artwork_bytes {
                if config.overflow_policy == OverflowPolicy::StrictReject {
                    return Err(MetadataMappingError::FieldByteOverflow {
                        field: CanonicalField::Artwork,
                        format: config.target_format,
                        actual_bytes: art.byte_size,
                        max_bytes: config.max_artwork_bytes,
                    });
                }
                diagnostics.push(MappingDiagnostic {
                    field: CanonicalField::Artwork,
                    target_key: "APIC".to_string(),
                    disposition: FieldDisposition::DroppedUnsupported,
                    detail_zh: format!(
                        "封面大小 {} 字节超出上限 {} 字节，按策略已跳过",
                        art.byte_size, config.max_artwork_bytes
                    ),
                });
                continue;
            }
            let payload = 1
                + art.mime_type.len()
                + 1
                + 1
                + encoded_text_bytes(&art.description, config.text_encoding, true)
                + art.byte_size;
            frames.push(Id3FrameEntry {
                frame_id: "APIC".to_string(),
                description: Some(art.description.clone()),
                language: None,
                values: vec![format!(
                    "{}:role={}:{}x{}",
                    art.mime_type,
                    art.role.id3_picture_type_byte(),
                    art.width_px,
                    art.height_px
                )],
                encoding: config.text_encoding,
                payload_bytes: payload,
            });
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::Artwork,
                target_key: "APIC".to_string(),
                disposition: FieldDisposition::Exact,
                detail_zh: "封面已映射至 APIC 帧".to_string(),
            });
        }
    }

    if config.emit_custom_fields {
        for (key, vals) in &meta.custom_fields {
            if vals.is_empty() {
                continue;
            }
            let joined = vals.join("; ");
            push_id3_txxx(
                &mut frames,
                &mut diagnostics,
                CanonicalField::CustomFields,
                &key.to_ascii_uppercase(),
                &joined,
                config.text_encoding,
                FieldDisposition::Exact,
                "自定义扩展字段已写入 TXXX 用户文本帧",
            );
        }
    }

    let frames_total_bytes: usize = frames.iter().map(|f| 10 + f.payload_bytes).sum();
    let total_body_usize = frames_total_bytes.saturating_add(config.id3_padding_bytes);
    let total_body_bytes = u32::try_from(total_body_usize)
        .map_err(|_| MetadataMappingError::SynchsafeOutOfRange { value: u32::MAX })?;
    let synchsafe_size_header = encode_synchsafe_u28(total_body_bytes)?;

    let mut hasher = Fnv1a64::new();
    hasher.write_u8(version_major);
    for f in &frames {
        hasher.write_str(&f.frame_id);
        if let Some(d) = &f.description {
            hasher.write_str(d);
        }
        for v in &f.values {
            hasher.write_str(v);
        }
        hasher.write_u64(f.payload_bytes as u64);
    }

    Ok(Id3CompiledTag {
        version_major,
        version_minor: 0,
        frames,
        padding_bytes: config.id3_padding_bytes,
        total_body_bytes,
        synchsafe_size_header,
        diagnostics,
        checksum_fnv1a64: hasher.finish(),
    })
}

fn compile_vorbis_comment(
    meta: &CanonicalProjectMetadata,
    config: &ExportMappingConfig,
) -> Result<VorbisCompiledBlock, MetadataMappingError> {
    let vendor = match &meta.encoder {
        Some(v) => v.clone(),
        None => "Unbound-DAW Metadata Engine".to_string(),
    };
    let mut entries = Vec::new();
    let mut pictures = Vec::new();
    let mut diagnostics = Vec::new();

    push_vorbis_opt(
        &mut entries,
        &mut diagnostics,
        CanonicalField::Title,
        "TITLE",
        &meta.title,
    );
    push_vorbis_opt(
        &mut entries,
        &mut diagnostics,
        CanonicalField::Subtitle,
        "SUBTITLE",
        &meta.subtitle,
    );
    push_vorbis_opt(
        &mut entries,
        &mut diagnostics,
        CanonicalField::Album,
        "ALBUM",
        &meta.album,
    );
    push_vorbis_opt(
        &mut entries,
        &mut diagnostics,
        CanonicalField::AlbumArtist,
        "ALBUMARTIST",
        &meta.album_artist,
    );

    push_vorbis_vec(
        &mut entries,
        &mut diagnostics,
        CanonicalField::Artists,
        "ARTIST",
        &meta.artists,
    );
    push_vorbis_vec(
        &mut entries,
        &mut diagnostics,
        CanonicalField::Composers,
        "COMPOSER",
        &meta.composers,
    );
    push_vorbis_vec(
        &mut entries,
        &mut diagnostics,
        CanonicalField::Conductors,
        "CONDUCTOR",
        &meta.conductors,
    );
    push_vorbis_vec(
        &mut entries,
        &mut diagnostics,
        CanonicalField::Lyricists,
        "LYRICIST",
        &meta.lyricists,
    );
    push_vorbis_vec(
        &mut entries,
        &mut diagnostics,
        CanonicalField::Producers,
        "PRODUCER",
        &meta.producers,
    );
    push_vorbis_vec(
        &mut entries,
        &mut diagnostics,
        CanonicalField::Engineers,
        "ENGINEER",
        &meta.engineers,
    );
    push_vorbis_vec(
        &mut entries,
        &mut diagnostics,
        CanonicalField::Genres,
        "GENRE",
        &meta.genres,
    );

    if let Some(num) = meta.track_number {
        entries.push(VorbisCommentEntry {
            key: "TRACKNUMBER".to_string(),
            value: num.to_string(),
        });
        if let Some(total) = meta.track_total {
            entries.push(VorbisCommentEntry {
                key: "TRACKTOTAL".to_string(),
                value: total.to_string(),
            });
        }
        diagnostics.push(MappingDiagnostic {
            field: CanonicalField::TrackNumber,
            target_key: "TRACKNUMBER".to_string(),
            disposition: FieldDisposition::Exact,
            detail_zh: "曲目编号已无损写入 TRACKNUMBER/TRACKTOTAL".to_string(),
        });
    }
    if let Some(num) = meta.disc_number {
        entries.push(VorbisCommentEntry {
            key: "DISCNUMBER".to_string(),
            value: num.to_string(),
        });
        if let Some(total) = meta.disc_total {
            entries.push(VorbisCommentEntry {
                key: "DISCTOTAL".to_string(),
                value: total.to_string(),
            });
        }
        diagnostics.push(MappingDiagnostic {
            field: CanonicalField::DiscNumber,
            target_key: "DISCNUMBER".to_string(),
            disposition: FieldDisposition::Exact,
            detail_zh: "碟片编号已无损写入 DISCNUMBER/DISCTOTAL".to_string(),
        });
    }

    if let Some(date) = &meta.release_date {
        entries.push(VorbisCommentEntry {
            key: "DATE".to_string(),
            value: date.format_iso8601(),
        });
        diagnostics.push(MappingDiagnostic {
            field: CanonicalField::ReleaseDate,
            target_key: "DATE".to_string(),
            disposition: FieldDisposition::Exact,
            detail_zh: "ISO-8601 日期时间已无损写入 DATE".to_string(),
        });
    }

    if let Some(bpm) = meta.bpm_hundredths {
        let value = if bpm % 100 == 0 {
            (bpm / 100).to_string()
        } else {
            format!("{}.{:02}", bpm / 100, bpm % 100)
        };
        entries.push(VorbisCommentEntry {
            key: "BPM".to_string(),
            value,
        });
        diagnostics.push(MappingDiagnostic {
            field: CanonicalField::Bpm,
            target_key: "BPM".to_string(),
            disposition: FieldDisposition::Exact,
            detail_zh: "高精度曲速已无损写入 BPM".to_string(),
        });
    }

    if let Some(key) = &meta.initial_key {
        let validated = validate_initial_key(key)?;
        entries.push(VorbisCommentEntry {
            key: "INITIALKEY".to_string(),
            value: validated,
        });
        diagnostics.push(MappingDiagnostic {
            field: CanonicalField::InitialKey,
            target_key: "INITIALKEY".to_string(),
            disposition: FieldDisposition::Exact,
            detail_zh: "初始调性已无损写入 INITIALKEY".to_string(),
        });
    }

    if let Some(isrc) = &meta.isrc {
        let norm = normalize_and_validate_isrc(isrc)?;
        entries.push(VorbisCommentEntry {
            key: "ISRC".to_string(),
            value: norm,
        });
        diagnostics.push(MappingDiagnostic {
            field: CanonicalField::Isrc,
            target_key: "ISRC".to_string(),
            disposition: FieldDisposition::Exact,
            detail_zh: "ISRC 编码已无损写入 ISRC".to_string(),
        });
    }

    if let Some(upc) = &meta.upc_ean {
        let norm = validate_upc_ean(upc)?;
        entries.push(VorbisCommentEntry {
            key: "BARCODE".to_string(),
            value: norm,
        });
        diagnostics.push(MappingDiagnostic {
            field: CanonicalField::UpcEan,
            target_key: "BARCODE".to_string(),
            disposition: FieldDisposition::Exact,
            detail_zh: "条码已无损写入 BARCODE".to_string(),
        });
    }

    push_vorbis_opt(
        &mut entries,
        &mut diagnostics,
        CanonicalField::Copyright,
        "COPYRIGHT",
        &meta.copyright,
    );
    push_vorbis_opt(
        &mut entries,
        &mut diagnostics,
        CanonicalField::Publisher,
        "ORGANIZATION",
        &meta.publisher,
    );
    push_vorbis_opt(
        &mut entries,
        &mut diagnostics,
        CanonicalField::Encoder,
        "ENCODER",
        &meta.encoder,
    );
    push_vorbis_opt(
        &mut entries,
        &mut diagnostics,
        CanonicalField::Comment,
        "COMMENT",
        &meta.comment,
    );
    push_vorbis_opt(
        &mut entries,
        &mut diagnostics,
        CanonicalField::Language,
        "LANGUAGE",
        &meta.language_iso639_2,
    );

    if let Some(bwf) = &meta.broadcast {
        if !bwf.originator.is_empty() {
            entries.push(VorbisCommentEntry {
                key: "BWF_ORIGINATOR".to_string(),
                value: bwf.originator.clone(),
            });
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::Originator,
                target_key: "BWF_ORIGINATOR".to_string(),
                disposition: FieldDisposition::DowngradedToCustom,
                detail_zh: "广播来源机构已映射至扩展标签 BWF_ORIGINATOR".to_string(),
            });
        }
        if !bwf.originator_reference.is_empty() {
            entries.push(VorbisCommentEntry {
                key: "BWF_ORIGINATOR_REF".to_string(),
                value: bwf.originator_reference.clone(),
            });
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::OriginatorReference,
                target_key: "BWF_ORIGINATOR_REF".to_string(),
                disposition: FieldDisposition::DowngradedToCustom,
                detail_zh: "广播来源引用号已映射至扩展标签 BWF_ORIGINATOR_REF".to_string(),
            });
        }
        if bwf.time_reference_samples > 0 {
            entries.push(VorbisCommentEntry {
                key: "BWF_TIME_REFERENCE".to_string(),
                value: bwf.time_reference_samples.to_string(),
            });
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::TimeReferenceSamples,
                target_key: "BWF_TIME_REFERENCE".to_string(),
                disposition: FieldDisposition::DowngradedToCustom,
                detail_zh: "广播时间参考采样偏移已映射至扩展标签 BWF_TIME_REFERENCE".to_string(),
            });
        }
        if let Some(umid) = &bwf.umid_hex {
            entries.push(VorbisCommentEntry {
                key: "SMPTE_UMID".to_string(),
                value: umid.clone(),
            });
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::Umid,
                target_key: "SMPTE_UMID".to_string(),
                disposition: FieldDisposition::DowngradedToCustom,
                detail_zh: "SMPTE UMID 已映射至扩展标签 SMPTE_UMID".to_string(),
            });
        }
        if let Some(loudness) = &bwf.loudness {
            entries.push(VorbisCommentEntry {
                key: "EBU_R128_LOUDNESS".to_string(),
                value: format!(
                    "I={:.2};LRA={:.2};TP={:.2}",
                    loudness.integrated_lufs_centi as f64 / 100.0,
                    loudness.loudness_range_lu_centi as f64 / 100.0,
                    loudness.max_true_peak_dbtp_centi as f64 / 100.0
                ),
            });
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::Loudness,
                target_key: "EBU_R128_LOUDNESS".to_string(),
                disposition: FieldDisposition::DowngradedToCustom,
                detail_zh: "EBU R128 响度元数据已映射至扩展标签 EBU_R128_LOUDNESS".to_string(),
            });
        }
        if !bwf.coding_history.is_empty() {
            for ch in &bwf.coding_history {
                entries.push(VorbisCommentEntry {
                    key: "BWF_CODING_HISTORY".to_string(),
                    value: ch.format_ebu_line(),
                });
            }
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::CodingHistory,
                target_key: "BWF_CODING_HISTORY".to_string(),
                disposition: FieldDisposition::DowngradedToCustom,
                detail_zh: "广播编码历史已按多值重复键写入 BWF_CODING_HISTORY".to_string(),
            });
        }
    }

    if config.emit_replay_gain {
        if let Some(rg) = &meta.replay_gain {
            entries.push(VorbisCommentEntry {
                key: "REPLAYGAIN_TRACK_GAIN".to_string(),
                value: ReplayGainMetadata::format_gain_db(rg.track_gain_centi_db),
            });
            entries.push(VorbisCommentEntry {
                key: "REPLAYGAIN_TRACK_PEAK".to_string(),
                value: ReplayGainMetadata::format_peak(rg.track_peak_micro),
            });
            if let Some(ag) = rg.album_gain_centi_db {
                entries.push(VorbisCommentEntry {
                    key: "REPLAYGAIN_ALBUM_GAIN".to_string(),
                    value: ReplayGainMetadata::format_gain_db(ag),
                });
            }
            if let Some(ap) = rg.album_peak_micro {
                entries.push(VorbisCommentEntry {
                    key: "REPLAYGAIN_ALBUM_PEAK".to_string(),
                    value: ReplayGainMetadata::format_peak(ap),
                });
            }
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::ReplayGain,
                target_key: "REPLAYGAIN_TRACK_GAIN".to_string(),
                disposition: FieldDisposition::Exact,
                detail_zh: "ReplayGain 响度与峰值已无损写入 Vorbis 标签".to_string(),
            });
        }
    }

    if config.include_artwork {
        for art in &meta.artworks {
            if art.byte_size > config.max_artwork_bytes {
                if config.overflow_policy == OverflowPolicy::StrictReject {
                    return Err(MetadataMappingError::FieldByteOverflow {
                        field: CanonicalField::Artwork,
                        format: MetadataTargetFormat::VorbisComment,
                        actual_bytes: art.byte_size,
                        max_bytes: config.max_artwork_bytes,
                    });
                }
                diagnostics.push(MappingDiagnostic {
                    field: CanonicalField::Artwork,
                    target_key: "METADATA_BLOCK_PICTURE".to_string(),
                    disposition: FieldDisposition::DroppedUnsupported,
                    detail_zh: format!(
                        "封面大小 {} 字节超出上限 {} 字节，按策略已跳过",
                        art.byte_size, config.max_artwork_bytes
                    ),
                });
                continue;
            }
            pictures.push(VorbisPictureSummary {
                role: art.role,
                mime_type: art.mime_type.clone(),
                description: art.description.clone(),
                width_px: art.width_px,
                height_px: art.height_px,
                byte_size: art.byte_size,
            });
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::Artwork,
                target_key: "METADATA_BLOCK_PICTURE".to_string(),
                disposition: FieldDisposition::Exact,
                detail_zh: "封面已映射至 METADATA_BLOCK_PICTURE 块".to_string(),
            });
        }
    }

    if config.emit_custom_fields {
        for (raw_key, vals) in &meta.custom_fields {
            let valid_key = validate_vorbis_key(raw_key)?;
            for v in vals {
                entries.push(VorbisCommentEntry {
                    key: valid_key.clone(),
                    value: v.clone(),
                });
            }
            if !vals.is_empty() {
                diagnostics.push(MappingDiagnostic {
                    field: CanonicalField::CustomFields,
                    target_key: valid_key,
                    disposition: FieldDisposition::Exact,
                    detail_zh: "自定义扩展字段已按多值重复键写入 Vorbis 标签".to_string(),
                });
            }
        }
    }

    let mut block_bytes = 4 + vendor.len() + 4;
    let mut hasher = Fnv1a64::new();
    hasher.write_str(&vendor);
    for entry in &entries {
        block_bytes += 4 + entry.key.len() + 1 + entry.value.len();
        hasher.write_str(&entry.key);
        hasher.write_u8(b'=');
        hasher.write_str(&entry.value);
    }

    Ok(VorbisCompiledBlock {
        vendor,
        entries,
        pictures,
        comment_block_bytes: block_bytes,
        diagnostics,
        checksum_fnv1a64: hasher.finish(),
    })
}

fn compile_bwf_package(
    meta: &CanonicalProjectMetadata,
    config: &ExportMappingConfig,
) -> Result<BwfCompiledPackage, MetadataMappingError> {
    let bwf = match &meta.broadcast {
        Some(v) => v.clone(),
        None => BroadcastTechnicalMetadata::default(),
    };
    let mut diagnostics = Vec::new();
    let mut riff_info = BTreeMap::new();
    let mut ixml_fields = BTreeMap::new();

    let raw_desc = match (&meta.title, &meta.comment) {
        (Some(t), _) => t.clone(),
        (None, Some(c)) => c.clone(),
        (None, None) => String::new(),
    };
    let description = sanitize_bwf_ascii_field(
        &raw_desc,
        256,
        CanonicalField::Title,
        "bext.Description",
        config.overflow_policy,
        &mut diagnostics,
    )?;

    let originator = sanitize_bwf_ascii_field(
        &bwf.originator,
        32,
        CanonicalField::Originator,
        "bext.Originator",
        config.overflow_policy,
        &mut diagnostics,
    )?;

    let originator_reference = sanitize_bwf_ascii_field(
        &bwf.originator_reference,
        32,
        CanonicalField::OriginatorReference,
        "bext.OriginatorReference",
        config.overflow_policy,
        &mut diagnostics,
    )?;

    let (origination_date, origination_time) = match &meta.release_date {
        Some(dt) => {
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::ReleaseDate,
                target_key: "bext.OriginationDate+OriginationTime".to_string(),
                disposition: FieldDisposition::Exact,
                detail_zh: "日期时间已按 EBU Tech 3285 写入 bext 10B 日期与 8B 时间字段"
                    .to_string(),
            });
            (dt.format_bwf_date(), dt.format_bwf_time())
        }
        None => ("1970-01-01".to_string(), "00:00:00".to_string()),
    };

    let time_reference_low = (bwf.time_reference_samples & 0xFFFF_FFFF) as u32;
    let time_reference_high = (bwf.time_reference_samples >> 32) as u32;
    diagnostics.push(MappingDiagnostic {
        field: CanonicalField::TimeReferenceSamples,
        target_key: "bext.TimeReference".to_string(),
        disposition: FieldDisposition::Exact,
        detail_zh: "64 位广播时间参考采样偏移已无损拆分为低 32 位与高 32 位".to_string(),
    });

    let umid_bytes_padded = match &bwf.umid_hex {
        Some(hex) => {
            let packed = parse_umid_hex_to_64_bytes(hex)?;
            if bwf.bwf_version == 0 {
                diagnostics.push(MappingDiagnostic {
                    field: CanonicalField::Umid,
                    target_key: "bext.UMID".to_string(),
                    disposition: FieldDisposition::DroppedUnsupported,
                    detail_zh: "BWF v0 不支持 UMID 槽位，需升级至 v1/v2 才可保留".to_string(),
                });
                [0u8; 64]
            } else {
                diagnostics.push(MappingDiagnostic {
                    field: CanonicalField::Umid,
                    target_key: "bext.UMID".to_string(),
                    disposition: FieldDisposition::Exact,
                    detail_zh: "SMPTE UMID 已写入 bext 64 字节槽位".to_string(),
                });
                packed
            }
        }
        None => [0u8; 64],
    };

    let sentinel: i16 = 0x7FFF;
    let (
        loudness_value,
        loudness_range,
        max_true_peak_level,
        max_momentary_loudness,
        max_short_term_loudness,
    ) = match &bwf.loudness {
        Some(l) if bwf.bwf_version >= 2 => {
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::Loudness,
                target_key: "bext.LoudnessValue".to_string(),
                disposition: FieldDisposition::Exact,
                detail_zh: "EBU R128 五项响度指标已无损写入 BWF v2 bext 块".to_string(),
            });
            (
                l.integrated_lufs_centi,
                l.loudness_range_lu_centi,
                l.max_true_peak_dbtp_centi,
                l.max_momentary_lufs_centi,
                l.max_short_term_lufs_centi,
            )
        }
        Some(_) => {
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::Loudness,
                target_key: "bext.LoudnessValue".to_string(),
                disposition: FieldDisposition::DroppedUnsupported,
                detail_zh: format!(
                    "当前 BWF 版本为 v{}，低于 v2，EBU R128 响度字段无法写入 bext",
                    bwf.bwf_version
                ),
            });
            (sentinel, sentinel, sentinel, sentinel, sentinel)
        }
        None => (sentinel, sentinel, sentinel, sentinel, sentinel),
    };

    let mut coding_history_lines = Vec::new();
    for entry in &bwf.coding_history {
        let line = entry.format_ebu_line();
        if !line.is_ascii() && config.overflow_policy == OverflowPolicy::StrictReject {
            return Err(MetadataMappingError::NonAsciiNotAllowed {
                field: CanonicalField::CodingHistory,
                format: MetadataTargetFormat::BwfWav,
                value: line,
            });
        }
        let ascii_line: String = line
            .chars()
            .map(|c| if c.is_ascii() { c } else { '?' })
            .collect();
        coding_history_lines.push(ascii_line);
    }
    if !coding_history_lines.is_empty() {
        diagnostics.push(MappingDiagnostic {
            field: CanonicalField::CodingHistory,
            target_key: "bext.CodingHistory".to_string(),
            disposition: FieldDisposition::Exact,
            detail_zh: "广播编码历史已按 EBU Tech 3285 行格式写入 CodingHistory".to_string(),
        });
    }

    let coding_history_bytes: usize = coding_history_lines.iter().map(|l| l.len() + 2).sum();
    let bext_total_bytes = 602 + coding_history_bytes;

    if config.bwf_emit_riff_info {
        if let Some(title) = &meta.title {
            let v = sanitize_riff_info_value(
                title,
                CanonicalField::Title,
                "INFO.INAM",
                config.overflow_policy,
                &mut diagnostics,
            )?;
            riff_info.insert("INAM".to_string(), v);
        }
        if !meta.artists.is_empty() {
            let joined = meta.artists.join("; ");
            let v = sanitize_riff_info_value(
                &joined,
                CanonicalField::Artists,
                "INFO.IART",
                config.overflow_policy,
                &mut diagnostics,
            )?;
            riff_info.insert("IART".to_string(), v);
        }
        if let Some(album) = &meta.album {
            let v = sanitize_riff_info_value(
                album,
                CanonicalField::Album,
                "INFO.IPRD",
                config.overflow_policy,
                &mut diagnostics,
            )?;
            riff_info.insert("IPRD".to_string(), v);
        }
        if !meta.genres.is_empty() {
            let joined = meta.genres.join("; ");
            let v = sanitize_riff_info_value(
                &joined,
                CanonicalField::Genres,
                "INFO.IGNR",
                config.overflow_policy,
                &mut diagnostics,
            )?;
            riff_info.insert("IGNR".to_string(), v);
        }
        if let Some(dt) = &meta.release_date {
            riff_info.insert("ICRD".to_string(), dt.format_bwf_date());
        }
        if let Some(copy) = &meta.copyright {
            let v = sanitize_riff_info_value(
                copy,
                CanonicalField::Copyright,
                "INFO.ICOP",
                config.overflow_policy,
                &mut diagnostics,
            )?;
            riff_info.insert("ICOP".to_string(), v);
        }
        if let Some(enc) = &meta.encoder {
            let v = sanitize_riff_info_value(
                enc,
                CanonicalField::Encoder,
                "INFO.ISFT",
                config.overflow_policy,
                &mut diagnostics,
            )?;
            riff_info.insert("ISFT".to_string(), v);
        }
        if let Some(comment) = &meta.comment {
            let v = sanitize_riff_info_value(
                comment,
                CanonicalField::Comment,
                "INFO.ICMT",
                config.overflow_policy,
                &mut diagnostics,
            )?;
            riff_info.insert("ICMT".to_string(), v);
        }
        if let Some(isrc) = &meta.isrc {
            let norm = normalize_and_validate_isrc(isrc)?;
            riff_info.insert("ISRC".to_string(), norm);
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::Isrc,
                target_key: "INFO.ISRC".to_string(),
                disposition: FieldDisposition::Exact,
                detail_zh: "ISRC 编码已无损写入 RIFF INFO ISRC 子块".to_string(),
            });
        }
        if let Some(track) = meta.track_number {
            riff_info.insert("ITRK".to_string(), track.to_string());
            diagnostics.push(MappingDiagnostic {
                field: CanonicalField::TrackNumber,
                target_key: "INFO.ITRK".to_string(),
                disposition: FieldDisposition::Normalized,
                detail_zh: "曲目编号已写入 RIFF INFO ITRK（总数不单独存储）".to_string(),
            });
        }
        if !meta.engineers.is_empty() {
            let joined = meta.engineers.join("; ");
            let v = sanitize_riff_info_value(
                &joined,
                CanonicalField::Engineers,
                "INFO.IENG",
                config.overflow_policy,
                &mut diagnostics,
            )?;
            riff_info.insert("IENG".to_string(), v);
        }
    }

    if config.bwf_emit_ixml_sidecar {
        if let Some(sub) = &meta.subtitle {
            ixml_fields.insert("SUBTITLE".to_string(), sub.clone());
        }
        if let Some(aa) = &meta.album_artist {
            ixml_fields.insert("ALBUMARTIST".to_string(), aa.clone());
        }
        if !meta.composers.is_empty() {
            ixml_fields.insert("COMPOSER".to_string(), meta.composers.join("; "));
        }
        if let Some(bpm) = meta.bpm_hundredths {
            ixml_fields.insert("BPM".to_string(), format!("{}.{:02}", bpm / 100, bpm % 100));
        }
        if let Some(key) = &meta.initial_key {
            ixml_fields.insert("INITIALKEY".to_string(), key.clone());
        }
        if let Some(upc) = &meta.upc_ean {
            ixml_fields.insert("BARCODE".to_string(), validate_upc_ean(upc)?);
        }
        if config.emit_custom_fields {
            for (k, vals) in &meta.custom_fields {
                if !vals.is_empty() {
                    ixml_fields.insert(format!("USER_{}", k.to_ascii_uppercase()), vals.join("; "));
                }
            }
        }
    }

    if meta.replay_gain.is_some() {
        diagnostics.push(MappingDiagnostic {
            field: CanonicalField::ReplayGain,
            target_key: String::new(),
            disposition: FieldDisposition::DroppedUnsupported,
            detail_zh: "BWF 广播规范使用 EBU R128 bext 响度块，不写入 ReplayGain 标签".to_string(),
        });
    }
    if !meta.artworks.is_empty() {
        diagnostics.push(MappingDiagnostic {
            field: CanonicalField::Artwork,
            target_key: String::new(),
            disposition: FieldDisposition::DroppedUnsupported,
            detail_zh: "BWF WAV 广播容器不支持标准内嵌封面块，已跳过封面".to_string(),
        });
    }

    let mut riff_info_chunk_bytes = if riff_info.is_empty() {
        0usize
    } else {
        12usize
    };
    for v in riff_info.values() {
        let content_with_nul = v.len() + 1;
        let padded = if content_with_nul % 2 == 1 {
            content_with_nul + 1
        } else {
            content_with_nul
        };
        riff_info_chunk_bytes += 8 + padded;
    }

    let mut hasher = Fnv1a64::new();
    hasher.write_str(&description);
    hasher.write_str(&originator);
    hasher.write_str(&originator_reference);
    hasher.write_str(&origination_date);
    hasher.write_str(&origination_time);
    hasher.write_u64(bwf.time_reference_samples);
    hasher.write_u16(bwf.bwf_version);
    for (k, v) in &riff_info {
        hasher.write_str(k);
        hasher.write_str(v);
    }
    for (k, v) in &ixml_fields {
        hasher.write_str(k);
        hasher.write_str(v);
    }

    let bext = BwfBextChunkSpec {
        description,
        originator,
        originator_reference,
        origination_date,
        origination_time,
        time_reference_low,
        time_reference_high,
        version: bwf.bwf_version,
        umid_bytes_padded,
        loudness_value,
        loudness_range,
        max_true_peak_level,
        max_momentary_loudness,
        max_short_term_loudness,
        coding_history_lines,
        total_chunk_bytes: bext_total_bytes,
    };

    Ok(BwfCompiledPackage {
        bext,
        riff_info,
        riff_info_chunk_bytes,
        ixml_fields,
        cue_markers: bwf.cue_markers,
        diagnostics,
        checksum_fnv1a64: hasher.finish(),
    })
}

fn push_id3_single_text(
    frames: &mut Vec<Id3FrameEntry>,
    diagnostics: &mut Vec<MappingDiagnostic>,
    field: CanonicalField,
    frame_id: &str,
    value: &str,
    encoding: TextEncodingMode,
) {
    let vals = vec![value.to_string()];
    let payload_bytes = id3_text_payload_bytes(&vals, encoding);
    frames.push(Id3FrameEntry {
        frame_id: frame_id.to_string(),
        description: None,
        language: None,
        values: vals,
        encoding,
        payload_bytes,
    });
    diagnostics.push(MappingDiagnostic {
        field,
        target_key: frame_id.to_string(),
        disposition: FieldDisposition::Exact,
        detail_zh: format!("字段已无损映射至 ID3 {} 帧", frame_id),
    });
}

fn push_id3_multi_text(
    frames: &mut Vec<Id3FrameEntry>,
    diagnostics: &mut Vec<MappingDiagnostic>,
    field: CanonicalField,
    frame_id: &str,
    values: &[String],
    is_v24: bool,
    encoding: TextEncodingMode,
) {
    if values.is_empty() {
        return;
    }
    if is_v24 {
        let owned = values.to_vec();
        let payload_bytes = id3_text_payload_bytes(&owned, encoding);
        frames.push(Id3FrameEntry {
            frame_id: frame_id.to_string(),
            description: None,
            language: None,
            values: owned,
            encoding,
            payload_bytes,
        });
        diagnostics.push(MappingDiagnostic {
            field,
            target_key: frame_id.to_string(),
            disposition: FieldDisposition::Exact,
            detail_zh: format!("多值字段已按 ID3v2.4 空字节分隔无损写入 {}", frame_id),
        });
    } else {
        let joined = values.join("/");
        let owned = vec![joined];
        let payload_bytes = id3_text_payload_bytes(&owned, encoding);
        frames.push(Id3FrameEntry {
            frame_id: frame_id.to_string(),
            description: None,
            language: None,
            values: owned,
            encoding,
            payload_bytes,
        });
        let disp = if values.len() > 1 {
            FieldDisposition::Normalized
        } else {
            FieldDisposition::Exact
        };
        diagnostics.push(MappingDiagnostic {
            field,
            target_key: frame_id.to_string(),
            disposition: disp,
            detail_zh: if disp == FieldDisposition::Normalized {
                format!(
                    "ID3v2.3 使用斜杠拼接 {} 项多值并写入 {}",
                    values.len(),
                    frame_id
                )
            } else {
                format!("字段已无损写入 ID3v2.3 {} 帧", frame_id)
            },
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn push_id3_txxx(
    frames: &mut Vec<Id3FrameEntry>,
    diagnostics: &mut Vec<MappingDiagnostic>,
    field: CanonicalField,
    desc: &str,
    value: &str,
    encoding: TextEncodingMode,
    disposition: FieldDisposition,
    detail_zh: &str,
) {
    frames.push(build_id3_txxx_entry(desc, value, encoding));
    diagnostics.push(MappingDiagnostic {
        field,
        target_key: format!("TXXX:{}", desc),
        disposition,
        detail_zh: detail_zh.to_string(),
    });
}

fn build_id3_txxx_entry(desc: &str, value: &str, encoding: TextEncodingMode) -> Id3FrameEntry {
    let payload_bytes =
        1 + encoded_text_bytes(desc, encoding, true) + encoded_text_bytes(value, encoding, false);
    Id3FrameEntry {
        frame_id: "TXXX".to_string(),
        description: Some(desc.to_string()),
        language: None,
        values: vec![value.to_string()],
        encoding,
        payload_bytes,
    }
}

fn push_vorbis_opt(
    entries: &mut Vec<VorbisCommentEntry>,
    diagnostics: &mut Vec<MappingDiagnostic>,
    field: CanonicalField,
    key: &str,
    value: &Option<String>,
) {
    if let Some(v) = value {
        entries.push(VorbisCommentEntry {
            key: key.to_string(),
            value: v.clone(),
        });
        diagnostics.push(MappingDiagnostic {
            field,
            target_key: key.to_string(),
            disposition: FieldDisposition::Exact,
            detail_zh: format!("字段已无损写入 Vorbis 标签 {}", key),
        });
    }
}

fn push_vorbis_vec(
    entries: &mut Vec<VorbisCommentEntry>,
    diagnostics: &mut Vec<MappingDiagnostic>,
    field: CanonicalField,
    key: &str,
    values: &[String],
) {
    if values.is_empty() {
        return;
    }
    for v in values {
        entries.push(VorbisCommentEntry {
            key: key.to_string(),
            value: v.clone(),
        });
    }
    diagnostics.push(MappingDiagnostic {
        field,
        target_key: key.to_string(),
        disposition: FieldDisposition::Exact,
        detail_zh: format!(
            "多值字段已按 {} 条独立 Vorbis 键值对无损写入 {}",
            values.len(),
            key
        ),
    });
}

fn sanitize_bwf_ascii_field(
    raw: &str,
    max_bytes: usize,
    field: CanonicalField,
    target_key: &str,
    policy: OverflowPolicy,
    diagnostics: &mut Vec<MappingDiagnostic>,
) -> Result<String, MetadataMappingError> {
    let has_non_ascii = !raw.is_ascii();
    if has_non_ascii && policy == OverflowPolicy::StrictReject {
        return Err(MetadataMappingError::NonAsciiNotAllowed {
            field,
            format: MetadataTargetFormat::BwfWav,
            value: raw.to_string(),
        });
    }
    let ascii: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii() && !c.is_ascii_control() {
                c
            } else {
                '?'
            }
        })
        .collect();
    if ascii.len() > max_bytes {
        match policy {
            OverflowPolicy::StrictReject => {
                return Err(MetadataMappingError::FieldByteOverflow {
                    field,
                    format: MetadataTargetFormat::BwfWav,
                    actual_bytes: ascii.len(),
                    max_bytes,
                });
            }
            OverflowPolicy::DropFieldWithWarning => {
                diagnostics.push(MappingDiagnostic {
                    field,
                    target_key: target_key.to_string(),
                    disposition: FieldDisposition::DroppedUnsupported,
                    detail_zh: format!(
                        "字段 {} 超出 BWF {} 字节上限（实际 {} 字节），按策略已丢弃",
                        target_key,
                        max_bytes,
                        ascii.len()
                    ),
                });
                return Ok(String::new());
            }
            OverflowPolicy::TruncateAsciiBytes | OverflowPolicy::TruncateUtf8Boundary => {
                let truncated = ascii[..max_bytes].to_string();
                diagnostics.push(MappingDiagnostic {
                    field,
                    target_key: target_key.to_string(),
                    disposition: FieldDisposition::Truncated,
                    detail_zh: format!(
                        "字段 {} 已截断至 BWF 固定上限 {} 字节（原长 {} 字节）",
                        target_key,
                        max_bytes,
                        ascii.len()
                    ),
                });
                return Ok(truncated);
            }
        }
    }
    let disp = if has_non_ascii {
        FieldDisposition::Normalized
    } else {
        FieldDisposition::Exact
    };
    if !raw.is_empty() {
        diagnostics.push(MappingDiagnostic {
            field,
            target_key: target_key.to_string(),
            disposition: disp,
            detail_zh: if has_non_ascii {
                format!(
                    "字段 {} 包含非 ASCII 字符，已按 BWF 规范替换为 ASCII 占位符",
                    target_key
                )
            } else {
                format!("字段 {} 已无损写入 BWF bext 槽位", target_key)
            },
        });
    }
    Ok(ascii)
}

fn sanitize_riff_info_value(
    raw: &str,
    field: CanonicalField,
    target_key: &str,
    policy: OverflowPolicy,
    diagnostics: &mut Vec<MappingDiagnostic>,
) -> Result<String, MetadataMappingError> {
    let has_non_ascii = !raw.is_ascii();
    if has_non_ascii && policy == OverflowPolicy::StrictReject {
        return Err(MetadataMappingError::NonAsciiNotAllowed {
            field,
            format: MetadataTargetFormat::BwfWav,
            value: raw.to_string(),
        });
    }
    let sanitized: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii() && !c.is_ascii_control() {
                c
            } else {
                '?'
            }
        })
        .collect();
    diagnostics.push(MappingDiagnostic {
        field,
        target_key: target_key.to_string(),
        disposition: if has_non_ascii {
            FieldDisposition::Normalized
        } else {
            FieldDisposition::Exact
        },
        detail_zh: if has_non_ascii {
            format!(
                "RIFF {} 子块已将非 ASCII 字符规范化为 ASCII 占位符",
                target_key
            )
        } else {
            format!("字段已无损写入 RIFF {} 子块", target_key)
        },
    });
    Ok(sanitized)
}

fn id3_text_payload_bytes(values: &[String], encoding: TextEncodingMode) -> usize {
    let mut total = 1usize;
    for (idx, v) in values.iter().enumerate() {
        let with_nul = idx + 1 < values.len();
        total += encoded_text_bytes(v, encoding, with_nul);
    }
    total
}

fn encoded_text_bytes(s: &str, encoding: TextEncodingMode, with_nul: bool) -> usize {
    match encoding {
        TextEncodingMode::Iso88591 | TextEncodingMode::AsciiStrict => {
            s.chars().count() + usize::from(with_nul)
        }
        TextEncodingMode::Utf8 => s.len() + usize::from(with_nul),
        TextEncodingMode::Utf16Bom => {
            let units: usize = s.encode_utf16().count();
            2 + units * 2 + if with_nul { 2 } else { 0 }
        }
    }
}

fn flatten_artifact_kv(artifact: &CompiledMetadataArtifact) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    match artifact {
        CompiledMetadataArtifact::Id3(tag) => {
            for frame in &tag.frames {
                let k = match &frame.description {
                    Some(d) if !d.is_empty() => format!("{}:{}", frame.frame_id, d),
                    _ => frame.frame_id.clone(),
                };
                out.insert(k, frame.values.join("|"));
            }
        }
        CompiledMetadataArtifact::Vorbis(block) => {
            let mut grouped: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for entry in &block.entries {
                grouped
                    .entry(entry.key.clone())
                    .or_default()
                    .push(entry.value.clone());
            }
            for (k, vals) in grouped {
                out.insert(k, vals.join("|"));
            }
        }
        CompiledMetadataArtifact::Bwf(pkg) => {
            out.insert("bext.Description".to_string(), pkg.bext.description.clone());
            out.insert("bext.Originator".to_string(), pkg.bext.originator.clone());
            out.insert(
                "bext.OriginatorReference".to_string(),
                pkg.bext.originator_reference.clone(),
            );
            out.insert(
                "bext.OriginationDate".to_string(),
                pkg.bext.origination_date.clone(),
            );
            out.insert(
                "bext.OriginationTime".to_string(),
                pkg.bext.origination_time.clone(),
            );
            for (k, v) in &pkg.riff_info {
                out.insert(format!("INFO.{}", k), v.clone());
            }
            for (k, v) in &pkg.ixml_fields {
                out.insert(format!("IXML.{}", k), v.clone());
            }
        }
    }
    out
}

fn split_id3_multi_values(values: &[String], version_major: u8) -> Vec<String> {
    if version_major >= 4 {
        values.to_vec()
    } else {
        values
            .iter()
            .flat_map(|v| v.split('/').map(|s| s.trim().to_string()))
            .filter(|s| !s.is_empty())
            .collect()
    }
}

fn parse_slash_pair(raw: &str) -> (Option<u16>, Option<u16>) {
    let mut parts = raw.split('/');
    let first = parts.next().and_then(|s| s.trim().parse::<u16>().ok());
    let second = parts.next().and_then(|s| s.trim().parse::<u16>().ok());
    (first, second)
}

fn parse_bpm_to_hundredths(raw: &str) -> Option<u32> {
    let s = raw.trim();
    if let Some((int_part, frac_part)) = s.split_once('.') {
        let int_val = int_part.parse::<u32>().ok()?;
        let frac_bytes = frac_part.as_bytes();
        let frac_val = match frac_bytes.len() {
            0 => 0,
            1 => frac_part.parse::<u32>().ok()? * 10,
            _ => frac_part[0..2].parse::<u32>().ok()?,
        };
        Some(int_val.saturating_mul(100).saturating_add(frac_val))
    } else {
        Some(s.parse::<u32>().ok()?.saturating_mul(100))
    }
}

fn parse_replaygain_db(raw: &str) -> Option<i32> {
    let cleaned = raw.trim().trim_end_matches("dB").trim();
    let neg = cleaned.starts_with('-');
    let unsigned = cleaned.trim_start_matches(['+', '-']);
    let hundredths = parse_bpm_to_hundredths(unsigned)? as i32;
    Some(if neg { -hundredths } else { hundredths })
}

fn parse_replaygain_peak(raw: &str) -> Option<u32> {
    let s = raw.trim();
    if let Some((int_part, frac_part)) = s.split_once('.') {
        let int_val = int_part.parse::<u32>().ok()?;
        let mut padded = frac_part.to_string();
        while padded.len() < 6 {
            padded.push('0');
        }
        let frac_val = padded[0..6].parse::<u32>().ok()?;
        Some(int_val.saturating_mul(1_000_000).saturating_add(frac_val))
    } else {
        Some(s.parse::<u32>().ok()?.saturating_mul(1_000_000))
    }
}

fn is_valid_iso639_2(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|b| b.is_ascii_lowercase())
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
            if leap { 29 } else { 28 }
        }
        _ => 0,
    }
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: 0xCBF2_9CE4_8422_2325,
        }
    }

    fn write_u8(&mut self, byte: u8) {
        self.state ^= byte as u64;
        self.state = self.state.wrapping_mul(0x0100_0000_01B3);
    }

    fn write_u16(&mut self, val: u16) {
        for b in val.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_u64(&mut self, val: u64) {
        for b in val.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_str(&mut self, s: &str) {
        for b in s.as_bytes() {
            self.write_u8(*b);
        }
        self.write_u8(0xFF);
    }

    fn finish(&self) -> u64 {
        self.state
    }
}

#[cfg(test)]
mod tests;
