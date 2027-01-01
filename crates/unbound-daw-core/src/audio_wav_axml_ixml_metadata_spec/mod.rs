use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const RIFF_HEADER_LEN: usize = 8;
const IXML_CHUNK_ID: [u8; 4] = *b"iXML";
const AXML_CHUNK_ID: [u8; 4] = *b"axml";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetadataSpecError {
    EmptyField {
        field: String,
    },
    InvalidFieldFormat {
        field: String,
        detail: String,
    },
    InvalidTimecodeRate {
        numerator: u32,
        denominator: u32,
    },
    DropFrameRateMismatch {
        numerator: u32,
        denominator: u32,
    },
    InvalidSampleRate {
        field: String,
        value: u32,
    },
    InvalidBitDepth {
        value: u16,
    },
    InvalidTrackIndex {
        channel_index: u16,
        interleave_index: u16,
        detail: String,
    },
    DuplicateChannelIndex {
        channel_index: u16,
    },
    DuplicateInterleaveIndex {
        interleave_index: u16,
    },
    TrackCountMismatch {
        declared: usize,
        actual: usize,
    },
    XmlEntityError {
        detail: String,
    },
    XmlParseError {
        detail: String,
    },
    RiffChunkError {
        detail: String,
    },
    AlignmentConflict {
        detail: String,
    },
}

impl Display for MetadataSpecError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => write!(f, "必填元数据字段为空：{}", field),
            Self::InvalidFieldFormat { field, detail } => {
                write!(f, "元数据字段格式非法（{}）：{}", field, detail)
            }
            Self::InvalidTimecodeRate {
                numerator,
                denominator,
            } => write!(f, "时间码帧率分式非法：{}/{}", numerator, denominator),
            Self::DropFrameRateMismatch {
                numerator,
                denominator,
            } => write!(
                f,
                "丢帧时间码标记仅适用于 30000/1001 或 60000/1001 帧率，当前为 {}/{}",
                numerator, denominator
            ),
            Self::InvalidSampleRate { field, value } => {
                write!(f, "采样率超出广电允许范围（{}）：{} Hz", field, value)
            }
            Self::InvalidBitDepth { value } => {
                write!(f, "不支持的音频量化位深：{} 位", value)
            }
            Self::InvalidTrackIndex {
                channel_index,
                interleave_index,
                detail,
            } => write!(
                f,
                "轨道索引非法（通道={}，交织={}）：{}",
                channel_index, interleave_index, detail
            ),
            Self::DuplicateChannelIndex { channel_index } => {
                write!(f, "轨道列表中存在重复通道索引：{}", channel_index)
            }
            Self::DuplicateInterleaveIndex { interleave_index } => {
                write!(f, "轨道列表中存在重复交织索引：{}", interleave_index)
            }
            Self::TrackCountMismatch { declared, actual } => write!(
                f,
                "声明的轨道数量（{}）与实际解析轨道数量（{}）不一致",
                declared, actual
            ),
            Self::XmlEntityError { detail } => {
                write!(f, "XML 实体转义安全校验失败：{}", detail)
            }
            Self::XmlParseError { detail } => write!(f, "XML 文档解析失败：{}", detail),
            Self::RiffChunkError { detail } => write!(f, "RIFF 块编解码失败：{}", detail),
            Self::AlignmentConflict { detail } => {
                write!(f, "多轨合并场记对齐校验失败：{}", detail)
            }
        }
    }
}

impl Error for MetadataSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimecodeFlag {
    NonDropFrame,
    DropFrame,
}

impl TimecodeFlag {
    pub fn as_ixml_str(self) -> &'static str {
        match self {
            Self::NonDropFrame => "NDF",
            Self::DropFrame => "DF",
        }
    }

    pub fn from_ixml_str(raw: &str) -> Result<Self, MetadataSpecError> {
        match raw.trim() {
            "NDF" => Ok(Self::NonDropFrame),
            "DF" => Ok(Self::DropFrame),
            other => Err(MetadataSpecError::InvalidFieldFormat {
                field: String::from("TIMECODE_FLAG"),
                detail: format!("仅支持 DF 或 NDF，收到“{}”", other),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimecodeRate {
    pub numerator: u32,
    pub denominator: u32,
}

impl TimecodeRate {
    pub fn new(numerator: u32, denominator: u32) -> Result<Self, MetadataSpecError> {
        if numerator == 0 || denominator == 0 {
            return Err(MetadataSpecError::InvalidTimecodeRate {
                numerator,
                denominator,
            });
        }
        let rate = Self {
            numerator,
            denominator,
        };
        let fps = rate.as_f64();
        if !(1.0..=240.0).contains(&fps) {
            return Err(MetadataSpecError::InvalidTimecodeRate {
                numerator,
                denominator,
            });
        }
        Ok(rate)
    }

    pub fn fps_23_976() -> Self {
        Self {
            numerator: 24_000,
            denominator: 1_001,
        }
    }

    pub fn fps_24() -> Self {
        Self {
            numerator: 24,
            denominator: 1,
        }
    }

    pub fn fps_25() -> Self {
        Self {
            numerator: 25,
            denominator: 1,
        }
    }

    pub fn fps_29_97() -> Self {
        Self {
            numerator: 30_000,
            denominator: 1_001,
        }
    }

    pub fn fps_30() -> Self {
        Self {
            numerator: 30,
            denominator: 1,
        }
    }

    pub fn fps_50() -> Self {
        Self {
            numerator: 50,
            denominator: 1,
        }
    }

    pub fn fps_59_94() -> Self {
        Self {
            numerator: 60_000,
            denominator: 1_001,
        }
    }

    pub fn fps_60() -> Self {
        Self {
            numerator: 60,
            denominator: 1,
        }
    }

    pub fn normalized(self) -> Self {
        let divisor = gcd_u32(self.numerator, self.denominator);
        if divisor == 0 {
            return self;
        }
        Self {
            numerator: self.numerator / divisor,
            denominator: self.denominator / divisor,
        }
    }

    pub fn supports_drop_frame(self) -> bool {
        let norm = self.normalized();
        (norm.numerator == 30_000 && norm.denominator == 1_001)
            || (norm.numerator == 60_000 && norm.denominator == 1_001)
    }

    pub fn as_f64(self) -> f64 {
        f64::from(self.numerator) / f64::from(self.denominator)
    }

    pub fn to_ixml_fraction(self) -> String {
        format!("{}/{}", self.numerator, self.denominator)
    }

    pub fn from_ixml_fraction(raw: &str) -> Result<Self, MetadataSpecError> {
        let trimmed = raw.trim();
        let Some((num_str, den_str)) = trimmed.split_once('/') else {
            return Err(MetadataSpecError::InvalidFieldFormat {
                field: String::from("TIMECODE_RATE"),
                detail: format!("帧率分式缺少斜杠分隔符：“{}”", trimmed),
            });
        };
        if den_str.contains('/') {
            return Err(MetadataSpecError::InvalidFieldFormat {
                field: String::from("TIMECODE_RATE"),
                detail: format!("帧率分式包含多余斜杠：“{}”", trimmed),
            });
        }
        let numerator =
            num_str
                .trim()
                .parse::<u32>()
                .map_err(|_| MetadataSpecError::InvalidFieldFormat {
                    field: String::from("TIMECODE_RATE"),
                    detail: format!("帧率分子不是有效无符号整数：“{}”", num_str.trim()),
                })?;
        let denominator =
            den_str
                .trim()
                .parse::<u32>()
                .map_err(|_| MetadataSpecError::InvalidFieldFormat {
                    field: String::from("TIMECODE_RATE"),
                    detail: format!("帧率分母不是有效无符号整数：“{}”", den_str.trim()),
                })?;
        Self::new(numerator, denominator)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeedMetadata {
    pub note: Option<String>,
    pub master_speed: TimecodeRate,
    pub current_speed: TimecodeRate,
    pub timecode_rate: TimecodeRate,
    pub timecode_flag: TimecodeFlag,
    pub file_sample_rate: u32,
    pub audio_bit_depth: u16,
    pub digitizer_sample_rate: u32,
    pub timestamp_sample_rate: u32,
    pub timestamp_samples_since_midnight_lo: u32,
    pub timestamp_samples_since_midnight_hi: u32,
}

impl SpeedMetadata {
    pub fn standard_broadcast(
        timecode_rate: TimecodeRate,
        timecode_flag: TimecodeFlag,
        sample_rate_hz: u32,
        bit_depth: u16,
        samples_since_midnight: u64,
    ) -> Result<Self, MetadataSpecError> {
        let speed = Self {
            note: None,
            master_speed: timecode_rate,
            current_speed: timecode_rate,
            timecode_rate,
            timecode_flag,
            file_sample_rate: sample_rate_hz,
            audio_bit_depth: bit_depth,
            digitizer_sample_rate: sample_rate_hz,
            timestamp_sample_rate: sample_rate_hz,
            timestamp_samples_since_midnight_lo: (samples_since_midnight & 0xFFFF_FFFF) as u32,
            timestamp_samples_since_midnight_hi: (samples_since_midnight >> 32) as u32,
        };
        speed.validate()?;
        Ok(speed)
    }

    pub fn timestamp_samples_since_midnight(&self) -> u64 {
        (u64::from(self.timestamp_samples_since_midnight_hi) << 32)
            | u64::from(self.timestamp_samples_since_midnight_lo)
    }

    pub fn set_timestamp_samples_since_midnight(&mut self, samples: u64) {
        self.timestamp_samples_since_midnight_lo = (samples & 0xFFFF_FFFF) as u32;
        self.timestamp_samples_since_midnight_hi = (samples >> 32) as u32;
    }

    pub fn is_varispeed(&self) -> bool {
        self.master_speed.normalized() != self.current_speed.normalized()
            || self.file_sample_rate != self.digitizer_sample_rate
    }

    pub fn validate(&self) -> Result<(), MetadataSpecError> {
        TimecodeRate::new(self.master_speed.numerator, self.master_speed.denominator)?;
        TimecodeRate::new(self.current_speed.numerator, self.current_speed.denominator)?;
        TimecodeRate::new(self.timecode_rate.numerator, self.timecode_rate.denominator)?;
        if self.timecode_flag == TimecodeFlag::DropFrame
            && !self.timecode_rate.supports_drop_frame()
        {
            return Err(MetadataSpecError::DropFrameRateMismatch {
                numerator: self.timecode_rate.numerator,
                denominator: self.timecode_rate.denominator,
            });
        }
        validate_sample_rate("FILE_SAMPLE_RATE", self.file_sample_rate)?;
        validate_sample_rate("DIGITIZER_SAMPLE_RATE", self.digitizer_sample_rate)?;
        validate_sample_rate("TIMESTAMP_SAMPLE_RATE", self.timestamp_sample_rate)?;
        if !matches!(self.audio_bit_depth, 16 | 24 | 32) {
            return Err(MetadataSpecError::InvalidBitDepth {
                value: self.audio_bit_depth,
            });
        }
        if let Some(note) = &self.note {
            validate_xml_chars(note)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackFunction {
    MixMono,
    MixLeft,
    MixRight,
    Boom,
    Lavalier,
    Plant,
    Ambience,
    Dialogue,
    Effects,
    TimecodeAux,
    Custom(String),
}

impl TrackFunction {
    pub fn as_ixml_str(&self) -> &str {
        match self {
            Self::MixMono => "MIX_MONO",
            Self::MixLeft => "MIX_LEFT",
            Self::MixRight => "MIX_RIGHT",
            Self::Boom => "BOOM",
            Self::Lavalier => "LAVALIER",
            Self::Plant => "PLANT",
            Self::Ambience => "AMBIENCE",
            Self::Dialogue => "DIALOGUE",
            Self::Effects => "EFFECTS",
            Self::TimecodeAux => "TIMECODE_AUX",
            Self::Custom(label) => label.as_str(),
        }
    }

    pub fn from_ixml_str(raw: &str) -> Result<Self, MetadataSpecError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MetadataSpecError::EmptyField {
                field: String::from("FUNCTION"),
            });
        }
        validate_xml_chars(trimmed)?;
        match trimmed {
            "MIX_MONO" => Ok(Self::MixMono),
            "MIX_LEFT" => Ok(Self::MixLeft),
            "MIX_RIGHT" => Ok(Self::MixRight),
            "BOOM" => Ok(Self::Boom),
            "LAVALIER" => Ok(Self::Lavalier),
            "PLANT" => Ok(Self::Plant),
            "AMBIENCE" => Ok(Self::Ambience),
            "DIALOGUE" => Ok(Self::Dialogue),
            "EFFECTS" => Ok(Self::Effects),
            "TIMECODE_AUX" => Ok(Self::TimecodeAux),
            other => Ok(Self::Custom(String::from(other))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackEntry {
    pub channel_index: u16,
    pub interleave_index: u16,
    pub name: String,
    pub function: TrackFunction,
}

impl TrackEntry {
    pub fn validate(&self) -> Result<(), MetadataSpecError> {
        if self.channel_index == 0 {
            return Err(MetadataSpecError::InvalidTrackIndex {
                channel_index: self.channel_index,
                interleave_index: self.interleave_index,
                detail: String::from("通道索引必须从 1 开始"),
            });
        }
        if self.interleave_index == 0 {
            return Err(MetadataSpecError::InvalidTrackIndex {
                channel_index: self.channel_index,
                interleave_index: self.interleave_index,
                detail: String::from("交织索引必须从 1 开始"),
            });
        }
        if self.name.trim().is_empty() {
            return Err(MetadataSpecError::EmptyField {
                field: String::from("TRACK.NAME"),
            });
        }
        validate_xml_chars(&self.name)?;
        validate_xml_chars(self.function.as_ixml_str())?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackList {
    pub tracks: Vec<TrackEntry>,
}

impl TrackList {
    pub fn new(tracks: Vec<TrackEntry>) -> Result<Self, MetadataSpecError> {
        let list = Self { tracks };
        list.validate()?;
        Ok(list)
    }

    pub fn validate(&self) -> Result<(), MetadataSpecError> {
        if self.tracks.is_empty() {
            return Err(MetadataSpecError::EmptyField {
                field: String::from("TRACK_LIST"),
            });
        }
        let mut seen_channels = BTreeSet::new();
        let mut seen_interleaves = BTreeSet::new();
        for track in &self.tracks {
            track.validate()?;
            if !seen_channels.insert(track.channel_index) {
                return Err(MetadataSpecError::DuplicateChannelIndex {
                    channel_index: track.channel_index,
                });
            }
            if !seen_interleaves.insert(track.interleave_index) {
                return Err(MetadataSpecError::DuplicateInterleaveIndex {
                    interleave_index: track.interleave_index,
                });
            }
        }
        for expected_idx in 1..=self.tracks.len() {
            let expected_u16 =
                u16::try_from(expected_idx).map_err(|_| MetadataSpecError::InvalidTrackIndex {
                    channel_index: 0,
                    interleave_index: 0,
                    detail: String::from("轨道总数超出 16 位索引范围"),
                })?;
            if !seen_interleaves.contains(&expected_u16) {
                return Err(MetadataSpecError::InvalidTrackIndex {
                    channel_index: 0,
                    interleave_index: expected_u16,
                    detail: format!(
                        "交织索引必须连续覆盖 1..={}，缺少索引 {}",
                        self.tracks.len(),
                        expected_u16
                    ),
                });
            }
        }
        Ok(())
    }

    pub fn channel_name_map(&self) -> BTreeMap<u16, String> {
        let mut map = BTreeMap::new();
        for track in &self.tracks {
            map.insert(track.interleave_index, track.name.clone());
        }
        map
    }

    pub fn function_map(&self) -> BTreeMap<u16, TrackFunction> {
        let mut map = BTreeMap::new();
        for track in &self.tracks {
            map.insert(track.interleave_index, track.function.clone());
        }
        map
    }

    pub fn find_by_channel_index(&self, channel_index: u16) -> Option<&TrackEntry> {
        self.tracks
            .iter()
            .find(|track| track.channel_index == channel_index)
    }

    pub fn find_by_interleave_index(&self, interleave_index: u16) -> Option<&TrackEntry> {
        self.tracks
            .iter()
            .find(|track| track.interleave_index == interleave_index)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IxmlDocument {
    pub ixml_version: String,
    pub project: String,
    pub scene: String,
    pub take: String,
    pub tape: String,
    pub circled: bool,
    pub file_uid: Option<String>,
    pub ubits: Option<String>,
    pub note: Option<String>,
    pub speed: SpeedMetadata,
    pub track_list: TrackList,
    pub extra_tags: BTreeMap<String, String>,
}

impl IxmlDocument {
    pub fn validate(&self) -> Result<(), MetadataSpecError> {
        validate_non_empty_xml_field("IXML_VERSION", &self.ixml_version)?;
        validate_non_empty_xml_field("PROJECT", &self.project)?;
        validate_non_empty_xml_field("SCENE", &self.scene)?;
        validate_non_empty_xml_field("TAKE", &self.take)?;
        validate_non_empty_xml_field("TAPE", &self.tape)?;
        if let Some(uid) = &self.file_uid {
            validate_non_empty_xml_field("FILE_UID", uid)?;
        }
        if let Some(ubits) = &self.ubits {
            if ubits.len() != 8 || !ubits.chars().all(|ch| ch.is_ascii_hexdigit()) {
                return Err(MetadataSpecError::InvalidFieldFormat {
                    field: String::from("UBITS"),
                    detail: String::from("用户位必须为 8 位十六进制字符"),
                });
            }
        }
        if let Some(note) = &self.note {
            validate_xml_chars(note)?;
        }
        self.speed.validate()?;
        self.track_list.validate()?;
        for (tag, val) in &self.extra_tags {
            validate_xml_tag_name(tag)?;
            if is_reserved_ixml_root_tag(tag) {
                return Err(MetadataSpecError::InvalidFieldFormat {
                    field: tag.clone(),
                    detail: String::from("扩展标签不能与标准 iXML 核心节点重名"),
                });
            }
            validate_xml_chars(val)?;
        }
        Ok(())
    }

    pub fn to_xml(&self) -> Result<String, MetadataSpecError> {
        self.validate()?;
        let mut out = String::new();
        out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        out.push_str("<BWFXML>\n");
        push_xml_element(&mut out, 1, "IXML_VERSION", &self.ixml_version)?;
        push_xml_element(&mut out, 1, "PROJECT", &self.project)?;
        push_xml_element(&mut out, 1, "SCENE", &self.scene)?;
        push_xml_element(&mut out, 1, "TAKE", &self.take)?;
        push_xml_element(&mut out, 1, "TAPE", &self.tape)?;
        push_xml_element(
            &mut out,
            1,
            "CIRCLED",
            if self.circled { "TRUE" } else { "FALSE" },
        )?;
        if let Some(uid) = &self.file_uid {
            push_xml_element(&mut out, 1, "FILE_UID", uid)?;
        }
        if let Some(ubits) = &self.ubits {
            push_xml_element(&mut out, 1, "UBITS", ubits)?;
        }
        if let Some(note) = &self.note {
            push_xml_element(&mut out, 1, "NOTE", note)?;
        }

        out.push_str("  <SPEED>\n");
        if let Some(speed_note) = &self.speed.note {
            push_xml_element(&mut out, 2, "NOTE", speed_note)?;
        }
        push_xml_element(
            &mut out,
            2,
            "MASTER_SPEED",
            &self.speed.master_speed.to_ixml_fraction(),
        )?;
        push_xml_element(
            &mut out,
            2,
            "CURRENT_SPEED",
            &self.speed.current_speed.to_ixml_fraction(),
        )?;
        push_xml_element(
            &mut out,
            2,
            "TIMECODE_RATE",
            &self.speed.timecode_rate.to_ixml_fraction(),
        )?;
        push_xml_element(
            &mut out,
            2,
            "TIMECODE_FLAG",
            self.speed.timecode_flag.as_ixml_str(),
        )?;
        push_xml_element(
            &mut out,
            2,
            "FILE_SAMPLE_RATE",
            &self.speed.file_sample_rate.to_string(),
        )?;
        push_xml_element(
            &mut out,
            2,
            "AUDIO_BIT_DEPTH",
            &self.speed.audio_bit_depth.to_string(),
        )?;
        push_xml_element(
            &mut out,
            2,
            "DIGITIZER_SAMPLE_RATE",
            &self.speed.digitizer_sample_rate.to_string(),
        )?;
        push_xml_element(
            &mut out,
            2,
            "TIMESTAMP_SAMPLE_RATE",
            &self.speed.timestamp_sample_rate.to_string(),
        )?;
        push_xml_element(
            &mut out,
            2,
            "TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_LO",
            &self.speed.timestamp_samples_since_midnight_lo.to_string(),
        )?;
        push_xml_element(
            &mut out,
            2,
            "TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_HI",
            &self.speed.timestamp_samples_since_midnight_hi.to_string(),
        )?;
        out.push_str("  </SPEED>\n");

        out.push_str("  <TRACK_LIST>\n");
        push_xml_element(
            &mut out,
            2,
            "TRACK_COUNT",
            &self.track_list.tracks.len().to_string(),
        )?;
        for track in &self.track_list.tracks {
            out.push_str("    <TRACK>\n");
            push_xml_element(
                &mut out,
                3,
                "CHANNEL_INDEX",
                &track.channel_index.to_string(),
            )?;
            push_xml_element(
                &mut out,
                3,
                "INTERLEAVE_INDEX",
                &track.interleave_index.to_string(),
            )?;
            push_xml_element(&mut out, 3, "NAME", &track.name)?;
            push_xml_element(&mut out, 3, "FUNCTION", track.function.as_ixml_str())?;
            out.push_str("    </TRACK>\n");
        }
        out.push_str("  </TRACK_LIST>\n");

        for (tag, val) in &self.extra_tags {
            push_xml_element(&mut out, 1, tag, val)?;
        }

        out.push_str("</BWFXML>");
        Ok(out)
    }

    pub fn from_xml(xml: &str) -> Result<Self, MetadataSpecError> {
        validate_xml_security(xml)?;
        let root = parse_xml_document(xml)?;
        if root.name != "BWFXML" {
            return Err(MetadataSpecError::XmlParseError {
                detail: format!("iXML 根节点必须为 BWFXML，实际为“{}”", root.name),
            });
        }

        let ixml_version = required_child_text(&root, "IXML_VERSION")?;
        let project = required_child_text(&root, "PROJECT")?;
        let scene = required_child_text(&root, "SCENE")?;
        let take = required_child_text(&root, "TAKE")?;
        let tape = required_child_text(&root, "TAPE")?;
        let circled_raw = required_child_text(&root, "CIRCLED")?;
        let circled = match circled_raw.trim() {
            "TRUE" => true,
            "FALSE" => false,
            other => {
                return Err(MetadataSpecError::InvalidFieldFormat {
                    field: String::from("CIRCLED"),
                    detail: format!("仅支持 TRUE 或 FALSE，收到“{}”", other),
                });
            }
        };
        let file_uid = optional_child_text(&root, "FILE_UID");
        let ubits = optional_child_text(&root, "UBITS");
        let note = optional_child_text(&root, "NOTE");

        let speed_node = required_child_node(&root, "SPEED")?;
        let speed = SpeedMetadata {
            note: optional_child_text(speed_node, "NOTE"),
            master_speed: TimecodeRate::from_ixml_fraction(&required_child_text(
                speed_node,
                "MASTER_SPEED",
            )?)?,
            current_speed: TimecodeRate::from_ixml_fraction(&required_child_text(
                speed_node,
                "CURRENT_SPEED",
            )?)?,
            timecode_rate: TimecodeRate::from_ixml_fraction(&required_child_text(
                speed_node,
                "TIMECODE_RATE",
            )?)?,
            timecode_flag: TimecodeFlag::from_ixml_str(&required_child_text(
                speed_node,
                "TIMECODE_FLAG",
            )?)?,
            file_sample_rate: parse_u32_field(
                "FILE_SAMPLE_RATE",
                &required_child_text(speed_node, "FILE_SAMPLE_RATE")?,
            )?,
            audio_bit_depth: parse_u16_field(
                "AUDIO_BIT_DEPTH",
                &required_child_text(speed_node, "AUDIO_BIT_DEPTH")?,
            )?,
            digitizer_sample_rate: parse_u32_field(
                "DIGITIZER_SAMPLE_RATE",
                &required_child_text(speed_node, "DIGITIZER_SAMPLE_RATE")?,
            )?,
            timestamp_sample_rate: parse_u32_field(
                "TIMESTAMP_SAMPLE_RATE",
                &required_child_text(speed_node, "TIMESTAMP_SAMPLE_RATE")?,
            )?,
            timestamp_samples_since_midnight_lo: parse_u32_field(
                "TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_LO",
                &required_child_text(speed_node, "TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_LO")?,
            )?,
            timestamp_samples_since_midnight_hi: parse_u32_field(
                "TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_HI",
                &required_child_text(speed_node, "TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_HI")?,
            )?,
        };

        let track_list_node = required_child_node(&root, "TRACK_LIST")?;
        let declared_count = parse_usize_field(
            "TRACK_COUNT",
            &required_child_text(track_list_node, "TRACK_COUNT")?,
        )?;
        let mut tracks = Vec::new();
        for child in &track_list_node.children {
            if child.name == "TRACK" {
                let channel_index = parse_u16_field(
                    "CHANNEL_INDEX",
                    &required_child_text(child, "CHANNEL_INDEX")?,
                )?;
                let interleave_index = parse_u16_field(
                    "INTERLEAVE_INDEX",
                    &required_child_text(child, "INTERLEAVE_INDEX")?,
                )?;
                let name = required_child_text(child, "NAME")?;
                let function =
                    TrackFunction::from_ixml_str(&required_child_text(child, "FUNCTION")?)?;
                tracks.push(TrackEntry {
                    channel_index,
                    interleave_index,
                    name,
                    function,
                });
            }
        }
        if declared_count != tracks.len() {
            return Err(MetadataSpecError::TrackCountMismatch {
                declared: declared_count,
                actual: tracks.len(),
            });
        }

        let mut extra_tags = BTreeMap::new();
        for child in &root.children {
            if !is_reserved_ixml_root_tag(&child.name) {
                extra_tags.insert(child.name.clone(), child.text.clone());
            }
        }

        let doc = Self {
            ixml_version,
            project,
            scene,
            take,
            tape,
            circled,
            file_uid,
            ubits,
            note,
            speed,
            track_list: TrackList { tracks },
            extra_tags,
        };
        doc.validate()?;
        Ok(doc)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxmlDocument {
    pub schema_urn: String,
    pub document_id: String,
    pub title: String,
    pub creator: Option<String>,
    pub description: Option<String>,
    pub isrc: Option<String>,
    pub originator_reference: Option<String>,
    pub properties: BTreeMap<String, String>,
}

impl AxmlDocument {
    pub fn validate(&self) -> Result<(), MetadataSpecError> {
        validate_non_empty_xml_field("SCHEMA_URN", &self.schema_urn)?;
        validate_non_empty_xml_field("DOCUMENT_ID", &self.document_id)?;
        validate_non_empty_xml_field("TITLE", &self.title)?;
        if let Some(creator) = &self.creator {
            validate_xml_chars(creator)?;
        }
        if let Some(description) = &self.description {
            validate_xml_chars(description)?;
        }
        if let Some(isrc) = &self.isrc {
            validate_non_empty_xml_field("ISRC", isrc)?;
        }
        if let Some(originator) = &self.originator_reference {
            validate_non_empty_xml_field("ORIGINATOR_REFERENCE", originator)?;
        }
        for (key, val) in &self.properties {
            validate_xml_tag_name(key)?;
            if is_reserved_axml_root_tag(key) {
                return Err(MetadataSpecError::InvalidFieldFormat {
                    field: key.clone(),
                    detail: String::from("自定义属性名不能与标准 aXML 节点重名"),
                });
            }
            validate_xml_chars(val)?;
        }
        Ok(())
    }

    pub fn to_xml(&self) -> Result<String, MetadataSpecError> {
        self.validate()?;
        let mut out = String::new();
        out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        out.push_str("<EBUCORE_AXML>\n");
        push_xml_element(&mut out, 1, "SCHEMA_URN", &self.schema_urn)?;
        push_xml_element(&mut out, 1, "DOCUMENT_ID", &self.document_id)?;
        push_xml_element(&mut out, 1, "TITLE", &self.title)?;
        if let Some(creator) = &self.creator {
            push_xml_element(&mut out, 1, "CREATOR", creator)?;
        }
        if let Some(description) = &self.description {
            push_xml_element(&mut out, 1, "DESCRIPTION", description)?;
        }
        if let Some(isrc) = &self.isrc {
            push_xml_element(&mut out, 1, "ISRC", isrc)?;
        }
        if let Some(originator) = &self.originator_reference {
            push_xml_element(&mut out, 1, "ORIGINATOR_REFERENCE", originator)?;
        }
        for (key, val) in &self.properties {
            push_xml_element(&mut out, 1, key, val)?;
        }
        out.push_str("</EBUCORE_AXML>");
        Ok(out)
    }

    pub fn from_xml(xml: &str) -> Result<Self, MetadataSpecError> {
        validate_xml_security(xml)?;
        let root = parse_xml_document(xml)?;
        if root.name != "EBUCORE_AXML" {
            return Err(MetadataSpecError::XmlParseError {
                detail: format!("aXML 根节点必须为 EBUCORE_AXML，实际为“{}”", root.name),
            });
        }
        let schema_urn = required_child_text(&root, "SCHEMA_URN")?;
        let document_id = required_child_text(&root, "DOCUMENT_ID")?;
        let title = required_child_text(&root, "TITLE")?;
        let creator = optional_child_text(&root, "CREATOR");
        let description = optional_child_text(&root, "DESCRIPTION");
        let isrc = optional_child_text(&root, "ISRC");
        let originator_reference = optional_child_text(&root, "ORIGINATOR_REFERENCE");

        let mut properties = BTreeMap::new();
        for child in &root.children {
            if !is_reserved_axml_root_tag(&child.name) {
                properties.insert(child.name.clone(), child.text.clone());
            }
        }

        let doc = Self {
            schema_urn,
            document_id,
            title,
            creator,
            description,
            isrc,
            originator_reference,
            properties,
        };
        doc.validate()?;
        Ok(doc)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiffChunk {
    pub id: [u8; 4],
    pub payload: Vec<u8>,
}

impl RiffChunk {
    pub fn new(id: [u8; 4], payload: Vec<u8>) -> Result<Self, MetadataSpecError> {
        if !id.iter().all(|byte| (0x20..=0x7E).contains(byte)) {
            return Err(MetadataSpecError::RiffChunkError {
                detail: String::from("RIFF 块标识必须为 4 字节可见 ASCII 字符"),
            });
        }
        if payload.len() > u32::MAX as usize {
            return Err(MetadataSpecError::RiffChunkError {
                detail: String::from("RIFF 块负载长度超过 32 位上限"),
            });
        }
        Ok(Self { id, payload })
    }

    pub fn encoded_len(&self) -> usize {
        let padding = self.payload.len() & 1;
        RIFF_HEADER_LEN + self.payload.len() + padding
    }

    pub fn encode(&self) -> Result<Vec<u8>, MetadataSpecError> {
        let payload_len =
            u32::try_from(self.payload.len()).map_err(|_| MetadataSpecError::RiffChunkError {
                detail: String::from("RIFF 块负载长度超过 32 位上限"),
            })?;
        let mut out = Vec::with_capacity(self.encoded_len());
        out.extend_from_slice(&self.id);
        out.extend_from_slice(&payload_len.to_le_bytes());
        out.extend_from_slice(&self.payload);
        if self.payload.len() & 1 == 1 {
            out.push(0x00);
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<(Self, usize), MetadataSpecError> {
        if bytes.len() < RIFF_HEADER_LEN {
            return Err(MetadataSpecError::RiffChunkError {
                detail: format!("RIFF 块头不足 8 字节，实际仅有 {} 字节", bytes.len()),
            });
        }
        let id = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if !id.iter().all(|byte| (0x20..=0x7E).contains(byte)) {
            return Err(MetadataSpecError::RiffChunkError {
                detail: String::from("RIFF 块标识包含非法非 ASCII 字节"),
            });
        }
        let size_u32 = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let size = usize::try_from(size_u32).map_err(|_| MetadataSpecError::RiffChunkError {
            detail: String::from("RIFF 块声明长度超出平台寻址范围"),
        })?;
        let padding = size & 1;
        let total = RIFF_HEADER_LEN
            .checked_add(size)
            .and_then(|v| v.checked_add(padding))
            .ok_or_else(|| MetadataSpecError::RiffChunkError {
                detail: String::from("RIFF 块对齐长度计算溢出"),
            })?;
        if bytes.len() < total {
            return Err(MetadataSpecError::RiffChunkError {
                detail: format!(
                    "RIFF 块数据截断：需要 {} 字节（含偶对齐填充），实际仅有 {} 字节",
                    total,
                    bytes.len()
                ),
            });
        }
        if padding == 1 && bytes[RIFF_HEADER_LEN + size] != 0x00 {
            return Err(MetadataSpecError::RiffChunkError {
                detail: format!(
                    "RIFF 奇数长度块末尾偶对齐填充字节必须为 0x00，实际为 0x{:02X}",
                    bytes[RIFF_HEADER_LEN + size]
                ),
            });
        }
        let payload = bytes[RIFF_HEADER_LEN..(RIFF_HEADER_LEN + size)].to_vec();
        Ok((Self { id, payload }, total))
    }
}

pub fn encode_riff_chunk_sequence(chunks: &[RiffChunk]) -> Result<Vec<u8>, MetadataSpecError> {
    let mut out = Vec::new();
    for chunk in chunks {
        out.extend_from_slice(&chunk.encode()?);
    }
    Ok(out)
}

pub fn decode_riff_chunk_sequence(bytes: &[u8]) -> Result<Vec<RiffChunk>, MetadataSpecError> {
    let mut chunks = Vec::new();
    let mut offset = 0usize;
    while offset < bytes.len() {
        let (chunk, consumed) = RiffChunk::decode(&bytes[offset..])?;
        chunks.push(chunk);
        offset += consumed;
    }
    Ok(chunks)
}

pub fn encode_ixml_riff_chunk(doc: &IxmlDocument) -> Result<Vec<u8>, MetadataSpecError> {
    let xml = doc.to_xml()?;
    let chunk = RiffChunk::new(IXML_CHUNK_ID, xml.into_bytes())?;
    chunk.encode()
}

pub fn decode_ixml_riff_chunk(bytes: &[u8]) -> Result<IxmlDocument, MetadataSpecError> {
    let (chunk, consumed) = RiffChunk::decode(bytes)?;
    if consumed != bytes.len() {
        return Err(MetadataSpecError::RiffChunkError {
            detail: format!(
                "iXML 块后存在未预期的尾随字节：总长 {}，已消费 {}",
                bytes.len(),
                consumed
            ),
        });
    }
    if chunk.id != IXML_CHUNK_ID {
        return Err(MetadataSpecError::RiffChunkError {
            detail: String::from("RIFF 块标识不是 iXML"),
        });
    }
    let xml = String::from_utf8(chunk.payload).map_err(|_| MetadataSpecError::RiffChunkError {
        detail: String::from("iXML 块负载不是有效的 UTF-8 文本"),
    })?;
    IxmlDocument::from_xml(&xml)
}

pub fn encode_axml_riff_chunk(doc: &AxmlDocument) -> Result<Vec<u8>, MetadataSpecError> {
    let xml = doc.to_xml()?;
    let chunk = RiffChunk::new(AXML_CHUNK_ID, xml.into_bytes())?;
    chunk.encode()
}

pub fn decode_axml_riff_chunk(bytes: &[u8]) -> Result<AxmlDocument, MetadataSpecError> {
    let (chunk, consumed) = RiffChunk::decode(bytes)?;
    if consumed != bytes.len() {
        return Err(MetadataSpecError::RiffChunkError {
            detail: format!(
                "aXML 块后存在未预期的尾随字节：总长 {}，已消费 {}",
                bytes.len(),
                consumed
            ),
        });
    }
    if chunk.id != AXML_CHUNK_ID {
        return Err(MetadataSpecError::RiffChunkError {
            detail: String::from("RIFF 块标识不是 axml"),
        });
    }
    let xml = String::from_utf8(chunk.payload).map_err(|_| MetadataSpecError::RiffChunkError {
        detail: String::from("aXML 块负载不是有效的 UTF-8 文本"),
    })?;
    AxmlDocument::from_xml(&xml)
}

pub fn escape_xml_text(input: &str) -> Result<String, MetadataSpecError> {
    validate_xml_chars(input)?;
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    Ok(out)
}

pub fn unescape_xml_text(input: &str) -> Result<String, MetadataSpecError> {
    validate_xml_chars(input)?;
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp_pos) = rest.find('&') {
        out.push_str(&rest[..amp_pos]);
        let after_amp = &rest[(amp_pos + 1)..];
        let Some(semi_pos) = after_amp.find(';') else {
            return Err(MetadataSpecError::XmlEntityError {
                detail: String::from("检测到未闭合的 XML 实体引用（缺少分号）"),
            });
        };
        let entity = &after_amp[..semi_pos];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            numeric if numeric.starts_with('#') => {
                let decoded = decode_numeric_entity(numeric)?;
                out.push(decoded);
            }
            unknown => {
                return Err(MetadataSpecError::XmlEntityError {
                    detail: format!("拒绝未知或外部 XML 实体引用：&{};", unknown),
                });
            }
        }
        rest = &after_amp[(semi_pos + 1)..];
    }
    out.push_str(rest);
    Ok(out)
}

pub fn validate_xml_security(xml: &str) -> Result<(), MetadataSpecError> {
    if xml.contains('\0') {
        return Err(MetadataSpecError::XmlEntityError {
            detail: String::from("XML 文本包含非法空字节"),
        });
    }
    let upper = xml.to_ascii_uppercase();
    if upper.contains("<!DOCTYPE") {
        return Err(MetadataSpecError::XmlEntityError {
            detail: String::from("安全策略禁止 XML 包含 DOCTYPE 声明"),
        });
    }
    if upper.contains("<!ENTITY") {
        return Err(MetadataSpecError::XmlEntityError {
            detail: String::from("安全策略禁止 XML 包含外部或自定义 ENTITY 声明"),
        });
    }
    if upper.contains("<![CDATA[") {
        return Err(MetadataSpecError::XmlEntityError {
            detail: String::from("安全策略禁止使用未转义的 CDATA 区块"),
        });
    }
    validate_xml_chars(xml)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlignmentIssueKind {
    EmptySourceList,
    InvalidSourceDocument,
    ProjectMismatch,
    SceneMismatch,
    TakeMismatch,
    TapeMismatch,
    CircledMismatch,
    TimecodeRateMismatch,
    TimecodeFlagMismatch,
    SampleRateMismatch,
    BitDepthMismatch,
    TimestampStartMismatch,
    DuplicateChannelAcrossSources,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlignmentIssue {
    pub kind: AlignmentIssueKind,
    pub source_index: usize,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlateAlignmentReport {
    pub is_aligned: bool,
    pub source_count: usize,
    pub total_track_count: usize,
    pub issues: Vec<AlignmentIssue>,
    pub merged_channel_names: BTreeMap<u16, String>,
}

pub fn check_multitrack_slate_alignment(sources: &[IxmlDocument]) -> SlateAlignmentReport {
    let mut issues = Vec::new();
    let mut merged_channel_names = BTreeMap::new();

    if sources.is_empty() {
        issues.push(AlignmentIssue {
            kind: AlignmentIssueKind::EmptySourceList,
            source_index: 0,
            detail: String::from("待对齐的多轨场记源列表为空"),
        });
        return SlateAlignmentReport {
            is_aligned: false,
            source_count: 0,
            total_track_count: 0,
            issues,
            merged_channel_names,
        };
    }

    let mut total_track_count = 0usize;
    for (idx, doc) in sources.iter().enumerate() {
        if let Err(err) = doc.validate() {
            issues.push(AlignmentIssue {
                kind: AlignmentIssueKind::InvalidSourceDocument,
                source_index: idx,
                detail: format!("第 {} 个源文档校验失败：{}", idx + 1, err),
            });
        }
        total_track_count += doc.track_list.tracks.len();
    }

    let reference = &sources[0];
    let ref_rate = reference.speed.timecode_rate.normalized();
    let ref_ts = reference.speed.timestamp_samples_since_midnight();

    for (idx, doc) in sources.iter().enumerate().skip(1) {
        if doc.project != reference.project {
            issues.push(AlignmentIssue {
                kind: AlignmentIssueKind::ProjectMismatch,
                source_index: idx,
                detail: format!(
                    "工程名不一致：基准为“{}”，第 {} 个源为“{}”",
                    reference.project,
                    idx + 1,
                    doc.project
                ),
            });
        }
        if doc.scene != reference.scene {
            issues.push(AlignmentIssue {
                kind: AlignmentIssueKind::SceneMismatch,
                source_index: idx,
                detail: format!(
                    "场号不一致：基准为“{}”，第 {} 个源为“{}”",
                    reference.scene,
                    idx + 1,
                    doc.scene
                ),
            });
        }
        if doc.take != reference.take {
            issues.push(AlignmentIssue {
                kind: AlignmentIssueKind::TakeMismatch,
                source_index: idx,
                detail: format!(
                    "镜次不一致：基准为“{}”，第 {} 个源为“{}”",
                    reference.take,
                    idx + 1,
                    doc.take
                ),
            });
        }
        if doc.tape != reference.tape {
            issues.push(AlignmentIssue {
                kind: AlignmentIssueKind::TapeMismatch,
                source_index: idx,
                detail: format!(
                    "卷号不一致：基准为“{}”，第 {} 个源为“{}”",
                    reference.tape,
                    idx + 1,
                    doc.tape
                ),
            });
        }
        if doc.circled != reference.circled {
            issues.push(AlignmentIssue {
                kind: AlignmentIssueKind::CircledMismatch,
                source_index: idx,
                detail: format!(
                    "圈选标记不一致：基准为 {}，第 {} 个源为 {}",
                    reference.circled,
                    idx + 1,
                    doc.circled
                ),
            });
        }
        if doc.speed.timecode_rate.normalized() != ref_rate {
            issues.push(AlignmentIssue {
                kind: AlignmentIssueKind::TimecodeRateMismatch,
                source_index: idx,
                detail: format!(
                    "时间码帧率不一致：基准为 {}，第 {} 个源为 {}",
                    reference.speed.timecode_rate.to_ixml_fraction(),
                    idx + 1,
                    doc.speed.timecode_rate.to_ixml_fraction()
                ),
            });
        }
        if doc.speed.timecode_flag != reference.speed.timecode_flag {
            issues.push(AlignmentIssue {
                kind: AlignmentIssueKind::TimecodeFlagMismatch,
                source_index: idx,
                detail: format!(
                    "丢帧标记不一致：基准为 {}，第 {} 个源为 {}",
                    reference.speed.timecode_flag.as_ixml_str(),
                    idx + 1,
                    doc.speed.timecode_flag.as_ixml_str()
                ),
            });
        }
        if doc.speed.file_sample_rate != reference.speed.file_sample_rate {
            issues.push(AlignmentIssue {
                kind: AlignmentIssueKind::SampleRateMismatch,
                source_index: idx,
                detail: format!(
                    "文件采样率不一致：基准为 {} Hz，第 {} 个源为 {} Hz",
                    reference.speed.file_sample_rate,
                    idx + 1,
                    doc.speed.file_sample_rate
                ),
            });
        }
        if doc.speed.audio_bit_depth != reference.speed.audio_bit_depth {
            issues.push(AlignmentIssue {
                kind: AlignmentIssueKind::BitDepthMismatch,
                source_index: idx,
                detail: format!(
                    "量化位深不一致：基准为 {} 位，第 {} 个源为 {} 位",
                    reference.speed.audio_bit_depth,
                    idx + 1,
                    doc.speed.audio_bit_depth
                ),
            });
        }
        let doc_ts = doc.speed.timestamp_samples_since_midnight();
        if doc_ts != ref_ts {
            issues.push(AlignmentIssue {
                kind: AlignmentIssueKind::TimestampStartMismatch,
                source_index: idx,
                detail: format!(
                    "起始采样时间戳不一致：基准为 {}，第 {} 个源为 {}",
                    ref_ts,
                    idx + 1,
                    doc_ts
                ),
            });
        }
    }

    let mut seen_channels = BTreeSet::new();
    for (idx, doc) in sources.iter().enumerate() {
        for track in &doc.track_list.tracks {
            if !seen_channels.insert(track.channel_index) {
                issues.push(AlignmentIssue {
                    kind: AlignmentIssueKind::DuplicateChannelAcrossSources,
                    source_index: idx,
                    detail: format!(
                        "第 {} 个源的通道索引 {} 与其他源冲突",
                        idx + 1,
                        track.channel_index
                    ),
                });
            } else {
                merged_channel_names.insert(track.channel_index, track.name.clone());
            }
        }
    }

    SlateAlignmentReport {
        is_aligned: issues.is_empty(),
        source_count: sources.len(),
        total_track_count,
        issues,
        merged_channel_names,
    }
}

pub fn merge_monophonic_ixml_tracks(
    sources: &[IxmlDocument],
) -> Result<IxmlDocument, MetadataSpecError> {
    let report = check_multitrack_slate_alignment(sources);
    if !report.is_aligned {
        let mut summary = String::new();
        for (idx, issue) in report.issues.iter().enumerate() {
            if idx > 0 {
                summary.push_str("；");
            }
            summary.push_str(&issue.detail);
        }
        return Err(MetadataSpecError::AlignmentConflict { detail: summary });
    }

    let reference = &sources[0];
    let mut ordered_tracks: BTreeMap<u16, TrackEntry> = BTreeMap::new();
    for doc in sources {
        for track in &doc.track_list.tracks {
            ordered_tracks.insert(track.channel_index, track.clone());
        }
    }

    let mut merged_tracks = Vec::with_capacity(ordered_tracks.len());
    for (pos, (_, mut track)) in ordered_tracks.into_iter().enumerate() {
        let interleave_index =
            u16::try_from(pos + 1).map_err(|_| MetadataSpecError::InvalidTrackIndex {
                channel_index: track.channel_index,
                interleave_index: 0,
                detail: String::from("合并后的轨道总数超出 16 位索引范围"),
            })?;
        track.interleave_index = interleave_index;
        merged_tracks.push(track);
    }

    let mut merged = reference.clone();
    merged.track_list = TrackList::new(merged_tracks)?;
    merged.validate()?;
    Ok(merged)
}

#[derive(Debug, Clone)]
struct XmlElement {
    name: String,
    text: String,
    children: Vec<XmlElement>,
}

fn parse_xml_document(xml: &str) -> Result<XmlElement, MetadataSpecError> {
    let mut cursor = xml.trim();
    if let Some(stripped) = cursor.strip_prefix("<?xml") {
        let Some(end_decl) = stripped.find("?>") else {
            return Err(MetadataSpecError::XmlParseError {
                detail: String::from("XML 声明未正确闭合"),
            });
        };
        cursor = stripped[(end_decl + 2)..].trim();
    }
    let (root, rest) = parse_xml_element(cursor)?;
    if !rest.trim().is_empty() {
        return Err(MetadataSpecError::XmlParseError {
            detail: String::from("根节点之后存在多余内容"),
        });
    }
    Ok(root)
}

fn parse_xml_element(input: &str) -> Result<(XmlElement, &str), MetadataSpecError> {
    let trimmed = input.trim_start();
    if !trimmed.starts_with('<') {
        return Err(MetadataSpecError::XmlParseError {
            detail: String::from("期望 XML 起始标签“<”"),
        });
    }
    let Some(gt_pos) = trimmed.find('>') else {
        return Err(MetadataSpecError::XmlParseError {
            detail: String::from("起始标签缺少闭合符号“>”"),
        });
    };
    let open_inner = trimmed[1..gt_pos].trim();
    if open_inner.is_empty() || open_inner.starts_with('/') || open_inner.starts_with('!') {
        return Err(MetadataSpecError::XmlParseError {
            detail: format!("非法的 XML 起始标签：“<{}>”", open_inner),
        });
    }
    let self_closing = open_inner.ends_with('/');
    let name_part = if self_closing {
        open_inner[..(open_inner.len() - 1)].trim()
    } else {
        open_inner
    };
    let tag_name = match name_part.split_whitespace().next() {
        Some(name) => name,
        None => {
            return Err(MetadataSpecError::XmlParseError {
                detail: String::from("XML 标签名为空"),
            });
        }
    };
    validate_xml_tag_name(tag_name)?;
    let mut rest = &trimmed[(gt_pos + 1)..];
    if self_closing {
        return Ok((
            XmlElement {
                name: String::from(tag_name),
                text: String::new(),
                children: Vec::new(),
            },
            rest,
        ));
    }

    let mut children = Vec::new();
    let mut raw_text = String::new();
    loop {
        let Some(next_lt) = rest.find('<') else {
            return Err(MetadataSpecError::XmlParseError {
                detail: format!("标签 <{}> 缺少闭合标签", tag_name),
            });
        };
        raw_text.push_str(&rest[..next_lt]);
        rest = &rest[next_lt..];
        if let Some(after_close) = rest.strip_prefix("</") {
            let Some(close_gt) = after_close.find('>') else {
                return Err(MetadataSpecError::XmlParseError {
                    detail: format!("闭合标签 </{}> 未正确闭合", tag_name),
                });
            };
            let close_name = after_close[..close_gt].trim();
            if close_name != tag_name {
                return Err(MetadataSpecError::XmlParseError {
                    detail: format!(
                        "XML 标签不匹配：期望 </{}>，实际为 </{}>",
                        tag_name, close_name
                    ),
                });
            }
            let remaining = &after_close[(close_gt + 1)..];
            let text = if children.is_empty() {
                unescape_xml_text(&raw_text)?
            } else {
                if !raw_text.trim().is_empty() {
                    return Err(MetadataSpecError::XmlParseError {
                        detail: format!("容器节点 <{}> 不允许混排非空白文本", tag_name),
                    });
                }
                String::new()
            };
            return Ok((
                XmlElement {
                    name: String::from(tag_name),
                    text,
                    children,
                },
                remaining,
            ));
        }
        let (child, after_child) = parse_xml_element(rest)?;
        children.push(child);
        rest = after_child;
    }
}

fn required_child_node<'a>(
    parent: &'a XmlElement,
    name: &str,
) -> Result<&'a XmlElement, MetadataSpecError> {
    parent
        .children
        .iter()
        .find(|child| child.name == name)
        .ok_or_else(|| MetadataSpecError::XmlParseError {
            detail: format!("缺少必需节点 <{}>", name),
        })
}

fn required_child_text(parent: &XmlElement, name: &str) -> Result<String, MetadataSpecError> {
    let node = required_child_node(parent, name)?;
    Ok(node.text.clone())
}

fn optional_child_text(parent: &XmlElement, name: &str) -> Option<String> {
    parent
        .children
        .iter()
        .find(|child| child.name == name)
        .map(|node| node.text.clone())
}

fn push_xml_element(
    out: &mut String,
    indent_level: usize,
    tag: &str,
    value: &str,
) -> Result<(), MetadataSpecError> {
    validate_xml_tag_name(tag)?;
    let escaped = escape_xml_text(value)?;
    for _ in 0..indent_level {
        out.push_str("  ");
    }
    out.push('<');
    out.push_str(tag);
    out.push('>');
    out.push_str(&escaped);
    out.push_str("</");
    out.push_str(tag);
    out.push_str(">\n");
    Ok(())
}

fn decode_numeric_entity(entity: &str) -> Result<char, MetadataSpecError> {
    let code_point = if let Some(hex_str) = entity
        .strip_prefix("#x")
        .or_else(|| entity.strip_prefix("#X"))
    {
        u32::from_str_radix(hex_str, 16).map_err(|_| MetadataSpecError::XmlEntityError {
            detail: format!("非法十六进制数字实体：&{};", entity),
        })?
    } else if let Some(dec_str) = entity.strip_prefix('#') {
        dec_str
            .parse::<u32>()
            .map_err(|_| MetadataSpecError::XmlEntityError {
                detail: format!("非法十进制数字实体：&{};", entity),
            })?
    } else {
        return Err(MetadataSpecError::XmlEntityError {
            detail: format!("非法数字实体格式：&{};", entity),
        });
    };
    let ch = char::from_u32(code_point).ok_or_else(|| MetadataSpecError::XmlEntityError {
        detail: format!("数字实体超出有效 Unicode 标量范围：&{};", entity),
    })?;
    if !is_allowed_xml_char(ch) {
        return Err(MetadataSpecError::XmlEntityError {
            detail: format!("数字实体解码为非法控制字符：&{};", entity),
        });
    }
    Ok(ch)
}

fn is_allowed_xml_char(ch: char) -> bool {
    let code = ch as u32;
    matches!(
        code,
        0x09 | 0x0A | 0x0D | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x1_0000..=0x10_FFFF
    )
}

fn validate_xml_chars(input: &str) -> Result<(), MetadataSpecError> {
    for ch in input.chars() {
        if !is_allowed_xml_char(ch) {
            return Err(MetadataSpecError::XmlEntityError {
                detail: format!("包含 XML 1.0 禁止的控制字符 U+{:04X}", ch as u32),
            });
        }
    }
    Ok(())
}

fn validate_non_empty_xml_field(field: &str, value: &str) -> Result<(), MetadataSpecError> {
    if value.trim().is_empty() {
        return Err(MetadataSpecError::EmptyField {
            field: String::from(field),
        });
    }
    validate_xml_chars(value)
}

fn validate_xml_tag_name(tag: &str) -> Result<(), MetadataSpecError> {
    let mut chars = tag.chars();
    let Some(first) = chars.next() else {
        return Err(MetadataSpecError::InvalidFieldFormat {
            field: String::from("XML_TAG"),
            detail: String::from("XML 标签名不能为空"),
        });
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return Err(MetadataSpecError::InvalidFieldFormat {
            field: String::from(tag),
            detail: String::from("XML 标签名必须以 ASCII 字母或下划线开头"),
        });
    }
    if !chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.')) {
        return Err(MetadataSpecError::InvalidFieldFormat {
            field: String::from(tag),
            detail: String::from("XML 标签名包含非法字符"),
        });
    }
    if tag.len() >= 3 && tag[..3].eq_ignore_ascii_case("xml") {
        return Err(MetadataSpecError::InvalidFieldFormat {
            field: String::from(tag),
            detail: String::from("XML 标签名不能以保留前缀 xml 开头"),
        });
    }
    Ok(())
}

fn validate_sample_rate(field: &str, rate: u32) -> Result<(), MetadataSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate) {
        return Err(MetadataSpecError::InvalidSampleRate {
            field: String::from(field),
            value: rate,
        });
    }
    Ok(())
}

fn parse_u32_field(field: &str, raw: &str) -> Result<u32, MetadataSpecError> {
    raw.trim()
        .parse::<u32>()
        .map_err(|_| MetadataSpecError::InvalidFieldFormat {
            field: String::from(field),
            detail: format!("无法解析为 32 位无符号整数：“{}”", raw.trim()),
        })
}

fn parse_u16_field(field: &str, raw: &str) -> Result<u16, MetadataSpecError> {
    raw.trim()
        .parse::<u16>()
        .map_err(|_| MetadataSpecError::InvalidFieldFormat {
            field: String::from(field),
            detail: format!("无法解析为 16 位无符号整数：“{}”", raw.trim()),
        })
}

fn parse_usize_field(field: &str, raw: &str) -> Result<usize, MetadataSpecError> {
    raw.trim()
        .parse::<usize>()
        .map_err(|_| MetadataSpecError::InvalidFieldFormat {
            field: String::from(field),
            detail: format!("无法解析为非负整数：“{}”", raw.trim()),
        })
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn is_reserved_ixml_root_tag(tag: &str) -> bool {
    matches!(
        tag,
        "IXML_VERSION"
            | "PROJECT"
            | "SCENE"
            | "TAKE"
            | "TAPE"
            | "CIRCLED"
            | "FILE_UID"
            | "UBITS"
            | "NOTE"
            | "SPEED"
            | "TRACK_LIST"
    )
}

fn is_reserved_axml_root_tag(tag: &str) -> bool {
    matches!(
        tag,
        "SCHEMA_URN"
            | "DOCUMENT_ID"
            | "TITLE"
            | "CREATOR"
            | "DESCRIPTION"
            | "ISRC"
            | "ORIGINATOR_REFERENCE"
    )
}
