use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_HOURS: u8 = 99;
const MAX_MINUTES: u8 = 59;
const MAX_SECONDS: u8 = 59;
const MAX_MILLIS: u16 = 999;
const MIN_GAIN_DB: f64 = -120.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_AZIMUTH_DEG: f64 = -180.0;
const MAX_AZIMUTH_DEG: f64 = 180.0;
const MIN_ELEVATION_DEG: f64 = -90.0;
const MAX_ELEVATION_DEG: f64 = 90.0;
const MIN_DISTANCE: f64 = 0.0;
const MAX_DISTANCE: f64 = 1.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmBedObjectError {
    InvalidIdFormat {
        kind: &'static str,
        value: String,
    },
    EmptyName {
        field: &'static str,
    },
    InvalidTimecodeComponent {
        field: &'static str,
        value: u16,
    },
    InvalidTimecodeFormat {
        value: String,
    },
    InvalidTimecodeRange {
        start: String,
        end: String,
    },
    InvalidGainDb {
        value: String,
    },
    InvalidObjectPosition {
        axis: &'static str,
        value: String,
    },
    InvalidTrackIndex,
    InvalidBedSpeakerForLayout {
        layout: &'static str,
        speaker: &'static str,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    DuplicateIdentifier {
        kind: &'static str,
        id: String,
    },
    ValidationFailed {
        conflict_count: usize,
        first_message: String,
    },
}

impl AdmBedObjectError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidIdFormat { kind, value } => {
                format!("{kind}标识格式非法：\"{value}\"")
            }
            Self::EmptyName { field } => format!("字段 {field} 名称不能为空"),
            Self::InvalidTimecodeComponent { field, value } => {
                format!("时间码分量 {field} 超出合法范围：{value}")
            }
            Self::InvalidTimecodeFormat { value } => {
                format!("时间码字符串格式非法：\"{value}\"")
            }
            Self::InvalidTimecodeRange { start, end } => {
                format!("时间码范围非法：起始 {start} 必须早于结束 {end}")
            }
            Self::InvalidGainDb { value } => {
                format!("增益值超出合法范围 [{MIN_GAIN_DB}, {MAX_GAIN_DB}] dB：{value}")
            }
            Self::InvalidObjectPosition { axis, value } => {
                format!("对象空间坐标 {axis} 非法：{value}")
            }
            Self::InvalidTrackIndex => "轨道索引必须从 1 开始".to_owned(),
            Self::InvalidBedSpeakerForLayout { layout, speaker } => {
                format!("扬声器 {speaker} 不属于床声道布局 {layout}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!("采样率非法：{sample_rate_hz} Hz")
            }
            Self::DuplicateIdentifier { kind, id } => {
                format!("检测到重复的{kind}标识：{id}")
            }
            Self::ValidationFailed {
                conflict_count,
                first_message,
            } => format!("元数据校验失败，共 {conflict_count} 处冲突；首项：{first_message}"),
        }
    }
}

impl fmt::Display for AdmBedObjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for AdmBedObjectError {}

fn parse_prefixed_hex(
    raw: &str,
    prefix: &str,
    hex_len: usize,
    kind: &'static str,
) -> Result<u32, AdmBedObjectError> {
    let trimmed = raw.trim();
    let Some(rest) = trimmed.strip_prefix(prefix) else {
        return Err(AdmBedObjectError::InvalidIdFormat {
            kind,
            value: raw.to_owned(),
        });
    };
    if rest.len() != hex_len {
        return Err(AdmBedObjectError::InvalidIdFormat {
            kind,
            value: raw.to_owned(),
        });
    }
    if !rest
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
    {
        return Err(AdmBedObjectError::InvalidIdFormat {
            kind,
            value: raw.to_owned(),
        });
    }
    u32::from_str_radix(rest, 16).map_err(|_| AdmBedObjectError::InvalidIdFormat {
        kind,
        value: raw.to_owned(),
    })
}

fn validate_non_empty_name(field: &'static str, raw: &str) -> Result<String, AdmBedObjectError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AdmBedObjectError::EmptyName { field });
    }
    Ok(trimmed.to_owned())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProgrammeId(u16);

impl ProgrammeId {
    pub fn parse(raw: &str) -> Result<Self, AdmBedObjectError> {
        let value = parse_prefixed_hex(raw, "APR_", 4, "Programme")?;
        Ok(Self(value as u16))
    }

    pub fn value(self) -> u16 {
        self.0
    }
}

impl fmt::Display for ProgrammeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "APR_{:04X}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContentId(u16);

impl ContentId {
    pub fn parse(raw: &str) -> Result<Self, AdmBedObjectError> {
        let value = parse_prefixed_hex(raw, "ACO_", 4, "Content")?;
        Ok(Self(value as u16))
    }

    pub fn value(self) -> u16 {
        self.0
    }
}

impl fmt::Display for ContentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ACO_{:04X}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectId(u16);

impl ObjectId {
    pub fn parse(raw: &str) -> Result<Self, AdmBedObjectError> {
        let value = parse_prefixed_hex(raw, "AO_", 4, "Object")?;
        Ok(Self(value as u16))
    }

    pub fn value(self) -> u16 {
        self.0
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AO_{:04X}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackFormatId(u32);

impl PackFormatId {
    pub fn parse(raw: &str) -> Result<Self, AdmBedObjectError> {
        let value = parse_prefixed_hex(raw, "AP_", 8, "PackFormat")?;
        Ok(Self(value))
    }

    pub fn value(self) -> u32 {
        self.0
    }
}

impl fmt::Display for PackFormatId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AP_{:08X}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelFormatId(u32);

impl ChannelFormatId {
    pub fn parse(raw: &str) -> Result<Self, AdmBedObjectError> {
        let value = parse_prefixed_hex(raw, "AC_", 8, "ChannelFormat")?;
        Ok(Self(value))
    }

    pub fn value(self) -> u32 {
        self.0
    }
}

impl fmt::Display for ChannelFormatId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AC_{:08X}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackUid(u32);

impl TrackUid {
    pub fn parse(raw: &str) -> Result<Self, AdmBedObjectError> {
        let value = parse_prefixed_hex(raw, "ATU_", 8, "TrackUID")?;
        Ok(Self(value))
    }

    pub fn value(self) -> u32 {
        self.0
    }
}

impl fmt::Display for TrackUid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ATU_{:08X}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BedSpeaker {
    L,
    R,
    C,
    Lfe,
    Ls,
    Rs,
    Lrs,
    Rrs,
    Ltf,
    Rtf,
    Ltr,
    Rtr,
    Ltm,
    Rtm,
    Lw,
    Rw,
}

impl BedSpeaker {
    pub fn label(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::R => "R",
            Self::C => "C",
            Self::Lfe => "LFE",
            Self::Ls => "Ls",
            Self::Rs => "Rs",
            Self::Lrs => "Lrs",
            Self::Rrs => "Rrs",
            Self::Ltf => "Ltf",
            Self::Rtf => "Rtf",
            Self::Ltr => "Ltr",
            Self::Rtr => "Rtr",
            Self::Ltm => "Ltm",
            Self::Rtm => "Rtm",
            Self::Lw => "Lw",
            Self::Rw => "Rw",
        }
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::Ltf | Self::Rtf | Self::Ltr | Self::Rtr | Self::Ltm | Self::Rtm
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BedLayout {
    Stereo20,
    Surround51,
    Surround71,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

impl BedLayout {
    pub fn label(self) -> &'static str {
        match self {
            Self::Stereo20 => "2.0",
            Self::Surround51 => "5.1",
            Self::Surround71 => "7.1",
            Self::Atmos712 => "7.1.2",
            Self::Atmos714 => "7.1.4",
            Self::Atmos914 => "9.1.4",
            Self::Atmos916 => "9.1.6",
        }
    }

    pub fn speakers(self) -> &'static [BedSpeaker] {
        match self {
            Self::Stereo20 => &[BedSpeaker::L, BedSpeaker::R],
            Self::Surround51 => &[
                BedSpeaker::L,
                BedSpeaker::R,
                BedSpeaker::C,
                BedSpeaker::Lfe,
                BedSpeaker::Ls,
                BedSpeaker::Rs,
            ],
            Self::Surround71 => &[
                BedSpeaker::L,
                BedSpeaker::R,
                BedSpeaker::C,
                BedSpeaker::Lfe,
                BedSpeaker::Ls,
                BedSpeaker::Rs,
                BedSpeaker::Lrs,
                BedSpeaker::Rrs,
            ],
            Self::Atmos712 => &[
                BedSpeaker::L,
                BedSpeaker::R,
                BedSpeaker::C,
                BedSpeaker::Lfe,
                BedSpeaker::Ls,
                BedSpeaker::Rs,
                BedSpeaker::Lrs,
                BedSpeaker::Rrs,
                BedSpeaker::Ltm,
                BedSpeaker::Rtm,
            ],
            Self::Atmos714 => &[
                BedSpeaker::L,
                BedSpeaker::R,
                BedSpeaker::C,
                BedSpeaker::Lfe,
                BedSpeaker::Ls,
                BedSpeaker::Rs,
                BedSpeaker::Lrs,
                BedSpeaker::Rrs,
                BedSpeaker::Ltf,
                BedSpeaker::Rtf,
                BedSpeaker::Ltr,
                BedSpeaker::Rtr,
            ],
            Self::Atmos914 => &[
                BedSpeaker::L,
                BedSpeaker::R,
                BedSpeaker::C,
                BedSpeaker::Lfe,
                BedSpeaker::Ls,
                BedSpeaker::Rs,
                BedSpeaker::Lrs,
                BedSpeaker::Rrs,
                BedSpeaker::Lw,
                BedSpeaker::Rw,
                BedSpeaker::Ltf,
                BedSpeaker::Rtf,
                BedSpeaker::Ltr,
                BedSpeaker::Rtr,
            ],
            Self::Atmos916 => &[
                BedSpeaker::L,
                BedSpeaker::R,
                BedSpeaker::C,
                BedSpeaker::Lfe,
                BedSpeaker::Ls,
                BedSpeaker::Rs,
                BedSpeaker::Lrs,
                BedSpeaker::Rrs,
                BedSpeaker::Lw,
                BedSpeaker::Rw,
                BedSpeaker::Ltf,
                BedSpeaker::Rtf,
                BedSpeaker::Ltm,
                BedSpeaker::Rtm,
                BedSpeaker::Ltr,
                BedSpeaker::Rtr,
            ],
        }
    }

    pub fn channel_count(self) -> usize {
        self.speakers().len()
    }

    pub fn contains(self, speaker: BedSpeaker) -> bool {
        self.speakers().contains(&speaker)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectPosition {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance: f64,
}

impl ObjectPosition {
    pub fn new(
        azimuth_deg: f64,
        elevation_deg: f64,
        distance: f64,
    ) -> Result<Self, AdmBedObjectError> {
        if !azimuth_deg.is_finite() || !(MIN_AZIMUTH_DEG..=MAX_AZIMUTH_DEG).contains(&azimuth_deg) {
            return Err(AdmBedObjectError::InvalidObjectPosition {
                axis: "方位角",
                value: format!("{azimuth_deg}"),
            });
        }
        if !elevation_deg.is_finite()
            || !(MIN_ELEVATION_DEG..=MAX_ELEVATION_DEG).contains(&elevation_deg)
        {
            return Err(AdmBedObjectError::InvalidObjectPosition {
                axis: "俯仰角",
                value: format!("{elevation_deg}"),
            });
        }
        if !distance.is_finite() || !(MIN_DISTANCE..=MAX_DISTANCE).contains(&distance) {
            return Err(AdmBedObjectError::InvalidObjectPosition {
                axis: "距离",
                value: format!("{distance}"),
            });
        }
        Ok(Self {
            azimuth_deg,
            elevation_deg,
            distance,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChannelMappingKind {
    Bed {
        layout: BedLayout,
        speaker: BedSpeaker,
    },
    Object {
        object_index: u16,
        position: ObjectPosition,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelAssignment {
    pub track_index: u16,
    pub track_uid: TrackUid,
    pub pack_format_id: PackFormatId,
    pub channel_format_id: ChannelFormatId,
    pub kind: ChannelMappingKind,
    pub label: String,
}

impl ChannelAssignment {
    pub fn new_bed(
        track_index: u16,
        track_uid: TrackUid,
        pack_format_id: PackFormatId,
        channel_format_id: ChannelFormatId,
        layout: BedLayout,
        speaker: BedSpeaker,
        label: &str,
    ) -> Result<Self, AdmBedObjectError> {
        if track_index == 0 {
            return Err(AdmBedObjectError::InvalidTrackIndex);
        }
        if !layout.contains(speaker) {
            return Err(AdmBedObjectError::InvalidBedSpeakerForLayout {
                layout: layout.label(),
                speaker: speaker.label(),
            });
        }
        let clean_label = validate_non_empty_name("channel.label", label)?;
        Ok(Self {
            track_index,
            track_uid,
            pack_format_id,
            channel_format_id,
            kind: ChannelMappingKind::Bed { layout, speaker },
            label: clean_label,
        })
    }

    pub fn new_object(
        track_index: u16,
        track_uid: TrackUid,
        pack_format_id: PackFormatId,
        channel_format_id: ChannelFormatId,
        object_index: u16,
        position: ObjectPosition,
        label: &str,
    ) -> Result<Self, AdmBedObjectError> {
        if track_index == 0 {
            return Err(AdmBedObjectError::InvalidTrackIndex);
        }
        let clean_label = validate_non_empty_name("channel.label", label)?;
        Ok(Self {
            track_index,
            track_uid,
            pack_format_id,
            channel_format_id,
            kind: ChannelMappingKind::Object {
                object_index,
                position,
            },
            label: clean_label,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AdmTimecode {
    hours: u8,
    minutes: u8,
    seconds: u8,
    millis: u16,
}

impl AdmTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        millis: u16,
    ) -> Result<Self, AdmBedObjectError> {
        if hours > MAX_HOURS {
            return Err(AdmBedObjectError::InvalidTimecodeComponent {
                field: "时",
                value: u16::from(hours),
            });
        }
        if minutes > MAX_MINUTES {
            return Err(AdmBedObjectError::InvalidTimecodeComponent {
                field: "分",
                value: u16::from(minutes),
            });
        }
        if seconds > MAX_SECONDS {
            return Err(AdmBedObjectError::InvalidTimecodeComponent {
                field: "秒",
                value: u16::from(seconds),
            });
        }
        if millis > MAX_MILLIS {
            return Err(AdmBedObjectError::InvalidTimecodeComponent {
                field: "毫秒",
                value: millis,
            });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            millis,
        })
    }

    pub fn parse(raw: &str) -> Result<Self, AdmBedObjectError> {
        let trimmed = raw.trim();
        let (hms, ms_str) =
            trimmed
                .split_once('.')
                .ok_or_else(|| AdmBedObjectError::InvalidTimecodeFormat {
                    value: raw.to_owned(),
                })?;
        if ms_str.len() != 3 || !ms_str.bytes().all(|b| b.is_ascii_digit()) {
            return Err(AdmBedObjectError::InvalidTimecodeFormat {
                value: raw.to_owned(),
            });
        }
        let mut parts = hms.split(':');
        let (Some(h_str), Some(m_str), Some(s_str), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(AdmBedObjectError::InvalidTimecodeFormat {
                value: raw.to_owned(),
            });
        };
        if h_str.len() != 2
            || m_str.len() != 2
            || s_str.len() != 2
            || !h_str.bytes().all(|b| b.is_ascii_digit())
            || !m_str.bytes().all(|b| b.is_ascii_digit())
            || !s_str.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(AdmBedObjectError::InvalidTimecodeFormat {
                value: raw.to_owned(),
            });
        }
        let hours = h_str
            .parse::<u8>()
            .map_err(|_| AdmBedObjectError::InvalidTimecodeFormat {
                value: raw.to_owned(),
            })?;
        let minutes =
            m_str
                .parse::<u8>()
                .map_err(|_| AdmBedObjectError::InvalidTimecodeFormat {
                    value: raw.to_owned(),
                })?;
        let seconds =
            s_str
                .parse::<u8>()
                .map_err(|_| AdmBedObjectError::InvalidTimecodeFormat {
                    value: raw.to_owned(),
                })?;
        let millis =
            ms_str
                .parse::<u16>()
                .map_err(|_| AdmBedObjectError::InvalidTimecodeFormat {
                    value: raw.to_owned(),
                })?;
        Self::new(hours, minutes, seconds, millis)
    }

    pub fn to_total_millis(self) -> u64 {
        u64::from(self.hours) * 3_600_000
            + u64::from(self.minutes) * 60_000
            + u64::from(self.seconds) * 1_000
            + u64::from(self.millis)
    }

    pub fn hours(self) -> u8 {
        self.hours
    }

    pub fn minutes(self) -> u8 {
        self.minutes
    }

    pub fn seconds(self) -> u8 {
        self.seconds
    }

    pub fn millis(self) -> u16 {
        self.millis
    }
}

impl fmt::Display for AdmTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:02}:{:02}:{:02}.{:03}",
            self.hours, self.minutes, self.seconds, self.millis
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimecodeRange {
    pub start: AdmTimecode,
    pub end: AdmTimecode,
}

impl TimecodeRange {
    pub fn new(start: AdmTimecode, end: AdmTimecode) -> Result<Self, AdmBedObjectError> {
        if start.to_total_millis() >= end.to_total_millis() {
            return Err(AdmBedObjectError::InvalidTimecodeRange {
                start: start.to_string(),
                end: end.to_string(),
            });
        }
        Ok(Self { start, end })
    }

    pub fn duration_ms(self) -> u64 {
        self.end.to_total_millis() - self.start.to_total_millis()
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start.to_total_millis() < other.end.to_total_millis()
            && other.start.to_total_millis() < self.end.to_total_millis()
    }

    pub fn contains_range(self, inner: Self) -> bool {
        self.start.to_total_millis() <= inner.start.to_total_millis()
            && inner.end.to_total_millis() <= self.end.to_total_millis()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DialogueKind {
    NonDialogue,
    Dialogue,
    Mixed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdmObjectEntry {
    pub object_id: ObjectId,
    pub name: String,
    pub range: TimecodeRange,
    pub assignments: Vec<ChannelAssignment>,
    pub gain_db: f64,
    pub mute: bool,
    pub interact: bool,
}

impl AdmObjectEntry {
    pub fn new(
        object_id: ObjectId,
        name: &str,
        range: TimecodeRange,
        assignments: Vec<ChannelAssignment>,
        gain_db: f64,
        mute: bool,
        interact: bool,
    ) -> Result<Self, AdmBedObjectError> {
        let clean_name = validate_non_empty_name("object.name", name)?;
        if !gain_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
            return Err(AdmBedObjectError::InvalidGainDb {
                value: format!("{gain_db}"),
            });
        }
        Ok(Self {
            object_id,
            name: clean_name,
            range,
            assignments,
            gain_db,
            mute,
            interact,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmContentEntry {
    pub content_id: ContentId,
    pub name: String,
    pub dialogue_kind: DialogueKind,
    pub object_ids: Vec<ObjectId>,
}

impl AdmContentEntry {
    pub fn new(
        content_id: ContentId,
        name: &str,
        dialogue_kind: DialogueKind,
        object_ids: Vec<ObjectId>,
    ) -> Result<Self, AdmBedObjectError> {
        let clean_name = validate_non_empty_name("content.name", name)?;
        Ok(Self {
            content_id,
            name: clean_name,
            dialogue_kind,
            object_ids,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmProgrammeEntry {
    pub programme_id: ProgrammeId,
    pub name: String,
    pub range: TimecodeRange,
    pub content_ids: Vec<ContentId>,
}

impl AdmProgrammeEntry {
    pub fn new(
        programme_id: ProgrammeId,
        name: &str,
        range: TimecodeRange,
        content_ids: Vec<ContentId>,
    ) -> Result<Self, AdmBedObjectError> {
        let clean_name = validate_non_empty_name("programme.name", name)?;
        Ok(Self {
            programme_id,
            name: clean_name,
            range,
            content_ids,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictKind {
    DanglingContentRef,
    DanglingObjectRef,
    ObjectOutsideProgrammeRange,
    DuplicateTrackUid,
    DuplicateBedSpeaker,
    TrackIndexTimecodeOverlap,
    ObjectIndexTimecodeOverlap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictItem {
    pub kind: ConflictKind,
    pub subject: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictReport {
    pub items: Vec<ConflictItem>,
}

impl ConflictReport {
    pub fn is_clean(&self) -> bool {
        self.items.is_empty()
    }

    pub fn count_by_kind(&self, kind: ConflictKind) -> usize {
        self.items.iter().filter(|item| item.kind == kind).count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationSummary {
    pub programme_count: usize,
    pub content_count: usize,
    pub object_count: usize,
    pub bed_channel_count: usize,
    pub object_channel_count: usize,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdmBedObjectDocument {
    sample_rate_hz: u32,
    programmes: BTreeMap<ProgrammeId, AdmProgrammeEntry>,
    contents: BTreeMap<ContentId, AdmContentEntry>,
    objects: BTreeMap<ObjectId, AdmObjectEntry>,
}

impl AdmBedObjectDocument {
    pub fn new(sample_rate_hz: u32) -> Result<Self, AdmBedObjectError> {
        if !(8_000..=384_000).contains(&sample_rate_hz) {
            return Err(AdmBedObjectError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            sample_rate_hz,
            programmes: BTreeMap::new(),
            contents: BTreeMap::new(),
            objects: BTreeMap::new(),
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn add_programme(&mut self, entry: AdmProgrammeEntry) -> Result<(), AdmBedObjectError> {
        if self.programmes.contains_key(&entry.programme_id) {
            return Err(AdmBedObjectError::DuplicateIdentifier {
                kind: "Programme",
                id: entry.programme_id.to_string(),
            });
        }
        self.programmes.insert(entry.programme_id, entry);
        Ok(())
    }

    pub fn add_content(&mut self, entry: AdmContentEntry) -> Result<(), AdmBedObjectError> {
        if self.contents.contains_key(&entry.content_id) {
            return Err(AdmBedObjectError::DuplicateIdentifier {
                kind: "Content",
                id: entry.content_id.to_string(),
            });
        }
        self.contents.insert(entry.content_id, entry);
        Ok(())
    }

    pub fn add_object(&mut self, entry: AdmObjectEntry) -> Result<(), AdmBedObjectError> {
        if self.objects.contains_key(&entry.object_id) {
            return Err(AdmBedObjectError::DuplicateIdentifier {
                kind: "Object",
                id: entry.object_id.to_string(),
            });
        }
        self.objects.insert(entry.object_id, entry);
        Ok(())
    }

    pub fn detect_conflicts(&self) -> ConflictReport {
        let mut items = Vec::new();
        let mut seen_track_uids: BTreeMap<TrackUid, ObjectId> = BTreeMap::new();
        let mut bed_speaker_ranges: BTreeMap<
            (BedLayout, BedSpeaker),
            Vec<(ObjectId, TimecodeRange)>,
        > = BTreeMap::new();
        let mut track_index_ranges: BTreeMap<u16, Vec<(ObjectId, TimecodeRange)>> = BTreeMap::new();
        let mut object_index_ranges: BTreeMap<u16, Vec<(ObjectId, TimecodeRange)>> =
            BTreeMap::new();

        for prog in self.programmes.values() {
            for cid in &prog.content_ids {
                let Some(content) = self.contents.get(cid) else {
                    items.push(ConflictItem {
                        kind: ConflictKind::DanglingContentRef,
                        subject: format!("{}->{}", prog.programme_id, cid),
                        message_zh: format!("节目 {} 引用了不存在的内容 {cid}", prog.programme_id),
                    });
                    continue;
                };
                for oid in &content.object_ids {
                    let Some(obj) = self.objects.get(oid) else {
                        items.push(ConflictItem {
                            kind: ConflictKind::DanglingObjectRef,
                            subject: format!("{}->{}", cid, oid),
                            message_zh: format!("内容 {cid} 引用了不存在的对象 {oid}"),
                        });
                        continue;
                    };
                    if !prog.range.contains_range(obj.range) {
                        items.push(ConflictItem {
                            kind: ConflictKind::ObjectOutsideProgrammeRange,
                            subject: format!("{}->{}", prog.programme_id, oid),
                            message_zh: format!(
                                "对象 {oid} 时间范围 [{}..{}] 超出节目 {} 范围 [{}..{}]",
                                obj.range.start,
                                obj.range.end,
                                prog.programme_id,
                                prog.range.start,
                                prog.range.end
                            ),
                        });
                    }
                }
            }
        }

        for obj in self.objects.values() {
            for assign in &obj.assignments {
                if let Some(prev_oid) = seen_track_uids.get(&assign.track_uid) {
                    items.push(ConflictItem {
                        kind: ConflictKind::DuplicateTrackUid,
                        subject: assign.track_uid.to_string(),
                        message_zh: format!(
                            "轨道 UID {} 在对象 {} 与 {} 间重复",
                            assign.track_uid, prev_oid, obj.object_id
                        ),
                    });
                } else {
                    seen_track_uids.insert(assign.track_uid, obj.object_id);
                }

                track_index_ranges
                    .entry(assign.track_index)
                    .or_default()
                    .push((obj.object_id, obj.range));

                match assign.kind {
                    ChannelMappingKind::Bed { layout, speaker } => {
                        bed_speaker_ranges
                            .entry((layout, speaker))
                            .or_default()
                            .push((obj.object_id, obj.range));
                    }
                    ChannelMappingKind::Object { object_index, .. } => {
                        object_index_ranges
                            .entry(object_index)
                            .or_default()
                            .push((obj.object_id, obj.range));
                    }
                }
            }
        }

        for ((layout, speaker), spans) in bed_speaker_ranges {
            for i in 0..spans.len() {
                for j in (i + 1)..spans.len() {
                    let (oid_a, ra) = spans[i];
                    let (oid_b, rb) = spans[j];
                    if ra.overlaps(rb) {
                        items.push(ConflictItem {
                            kind: ConflictKind::DuplicateBedSpeaker,
                            subject: format!("{}:{}", layout.label(), speaker.label()),
                            message_zh: format!(
                                "床声道 {} {} 在对象 {} 与 {} 间时间重叠",
                                layout.label(),
                                speaker.label(),
                                oid_a,
                                oid_b
                            ),
                        });
                    }
                }
            }
        }

        for (track_idx, spans) in track_index_ranges {
            for i in 0..spans.len() {
                for j in (i + 1)..spans.len() {
                    let (oid_a, ra) = spans[i];
                    let (oid_b, rb) = spans[j];
                    if ra.overlaps(rb) {
                        items.push(ConflictItem {
                            kind: ConflictKind::TrackIndexTimecodeOverlap,
                            subject: format!("track:{track_idx}"),
                            message_zh: format!(
                                "BWF 轨道索引 {track_idx} 在对象 {oid_a} 与 {oid_b} 间时间重叠"
                            ),
                        });
                    }
                }
            }
        }

        for (obj_idx, spans) in object_index_ranges {
            for i in 0..spans.len() {
                for j in (i + 1)..spans.len() {
                    let (oid_a, ra) = spans[i];
                    let (oid_b, rb) = spans[j];
                    if ra.overlaps(rb) {
                        items.push(ConflictItem {
                            kind: ConflictKind::ObjectIndexTimecodeOverlap,
                            subject: format!("obj:{obj_idx}"),
                            message_zh: format!(
                                "对象槽位索引 {obj_idx} 在对象 {oid_a} 与 {oid_b} 间时间重叠"
                            ),
                        });
                    }
                }
            }
        }

        ConflictReport { items }
    }

    pub fn validate(&self) -> Result<ValidationSummary, AdmBedObjectError> {
        let report = self.detect_conflicts();
        if !report.is_clean() {
            let first_message = match report.items.first() {
                Some(item) => item.message_zh.clone(),
                None => String::new(),
            };
            return Err(AdmBedObjectError::ValidationFailed {
                conflict_count: report.items.len(),
                first_message,
            });
        }

        let mut bed_channel_count = 0usize;
        let mut object_channel_count = 0usize;
        for obj in self.objects.values() {
            for assign in &obj.assignments {
                match assign.kind {
                    ChannelMappingKind::Bed { .. } => bed_channel_count += 1,
                    ChannelMappingKind::Object { .. } => object_channel_count += 1,
                }
            }
        }

        Ok(ValidationSummary {
            programme_count: self.programmes.len(),
            content_count: self.contents.len(),
            object_count: self.objects.len(),
            bed_channel_count,
            object_channel_count,
            fingerprint_fnv1a64: self.fingerprint_fnv1a64(),
        })
    }

    pub fn unreferenced_objects(&self) -> BTreeSet<ObjectId> {
        let mut referenced = BTreeSet::new();
        for content in self.contents.values() {
            for oid in &content.object_ids {
                if self.objects.contains_key(oid) {
                    referenced.insert(*oid);
                }
            }
        }
        self.objects
            .keys()
            .copied()
            .filter(|oid| !referenced.contains(oid))
            .collect()
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash_bytes(&mut hash, &self.sample_rate_hz.to_le_bytes());
        for (pid, prog) in &self.programmes {
            hash_bytes(&mut hash, &pid.value().to_le_bytes());
            hash_bytes(&mut hash, prog.name.as_bytes());
            hash_bytes(&mut hash, &prog.range.start.to_total_millis().to_le_bytes());
            hash_bytes(&mut hash, &prog.range.end.to_total_millis().to_le_bytes());
            for cid in &prog.content_ids {
                hash_bytes(&mut hash, &cid.value().to_le_bytes());
            }
        }
        for (cid, content) in &self.contents {
            hash_bytes(&mut hash, &cid.value().to_le_bytes());
            hash_bytes(&mut hash, content.name.as_bytes());
            for oid in &content.object_ids {
                hash_bytes(&mut hash, &oid.value().to_le_bytes());
            }
        }
        for (oid, obj) in &self.objects {
            hash_bytes(&mut hash, &oid.value().to_le_bytes());
            hash_bytes(&mut hash, obj.name.as_bytes());
            hash_bytes(&mut hash, &obj.range.start.to_total_millis().to_le_bytes());
            hash_bytes(&mut hash, &obj.range.end.to_total_millis().to_le_bytes());
            hash_bytes(&mut hash, &obj.gain_db.to_bits().to_le_bytes());
            for assign in &obj.assignments {
                hash_bytes(&mut hash, &assign.track_index.to_le_bytes());
                hash_bytes(&mut hash, &assign.track_uid.value().to_le_bytes());
                hash_bytes(&mut hash, &assign.pack_format_id.value().to_le_bytes());
                hash_bytes(&mut hash, &assign.channel_format_id.value().to_le_bytes());
            }
        }
        hash
    }
}

fn hash_bytes(state: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *state ^= u64::from(*byte);
        *state = state.wrapping_mul(FNV_PRIME);
    }
}

#[cfg(test)]
mod tests;
