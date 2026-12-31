use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SPEED_OF_SOUND_M_PER_S: f64 = 343.0;
const MAX_ATMOS_TOTAL_CHANNELS: usize = 128;
const MAX_SPEAKER_CHANNELS: usize = 16;
const MIN_AZIMUTH_DEG: f64 = -180.0;
const MAX_AZIMUTH_DEG: f64 = 180.0;
const MIN_ELEVATION_DEG: f64 = -90.0;
const MAX_ELEVATION_DEG: f64 = 90.0;
const MIN_DISTANCE_M: f64 = 0.25;
const MAX_DISTANCE_M: f64 = 30.0;
const MIN_SPL_DB: f64 = 40.0;
const MAX_SPL_DB: f64 = 120.0;
const DEFAULT_TOLERANCE_AZIMUTH_DEG: f64 = 5.0;
const DEFAULT_TOLERANCE_ELEVATION_DEG: f64 = 5.0;
const DEFAULT_MAX_DELAY_MS: f64 = 100.0;
const DEFAULT_MIN_TRIM_DB: f64 = -12.0;
const DEFAULT_MAX_TRIM_DB: f64 = 12.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

pub fn max_atmos_total_channels() -> usize {
    MAX_ATMOS_TOTAL_CHANNELS
}

pub fn max_speaker_channels() -> usize {
    MAX_SPEAKER_CHANNELS
}

pub fn speed_of_sound_m_per_s() -> f64 {
    SPEED_OF_SOUND_M_PER_S
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerLayoutKind {
    Stereo20,
    Surround51,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerChannelRole {
    L,
    R,
    C,
    Lfe,
    Lw,
    Rw,
    Ls,
    Rs,
    Lss,
    Rss,
    Lrs,
    Rrs,
    Ltf,
    Rtf,
    Ltm,
    Rtm,
    Ltr,
    Rtr,
}

impl SpeakerChannelRole {
    pub fn code(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::R => "R",
            Self::C => "C",
            Self::Lfe => "LFE",
            Self::Lw => "Lw",
            Self::Rw => "Rw",
            Self::Ls => "Ls",
            Self::Rs => "Rs",
            Self::Lss => "Lss",
            Self::Rss => "Rss",
            Self::Lrs => "Lrs",
            Self::Rrs => "Rrs",
            Self::Ltf => "Ltf",
            Self::Rtf => "Rtf",
            Self::Ltm => "Ltm",
            Self::Rtm => "Rtm",
            Self::Ltr => "Ltr",
            Self::Rtr => "Rtr",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::L => "前置左",
            Self::R => "前置右",
            Self::C => "中置",
            Self::Lfe => "低频效果",
            Self::Lw => "前宽左",
            Self::Rw => "前宽右",
            Self::Ls => "环绕左",
            Self::Rs => "环绕右",
            Self::Lss => "侧环绕左",
            Self::Rss => "侧环绕右",
            Self::Lrs => "后环绕左",
            Self::Rrs => "后环绕右",
            Self::Ltf => "顶前左",
            Self::Rtf => "顶前右",
            Self::Ltm => "顶中左",
            Self::Rtm => "顶中右",
            Self::Ltr => "顶后左",
            Self::Rtr => "顶后右",
        }
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::Ltf | Self::Rtf | Self::Ltm | Self::Rtm | Self::Ltr | Self::Rtr
        )
    }

    pub fn mirror_pair(self) -> Option<Self> {
        match self {
            Self::L => Some(Self::R),
            Self::R => Some(Self::L),
            Self::Lw => Some(Self::Rw),
            Self::Rw => Some(Self::Lw),
            Self::Ls => Some(Self::Rs),
            Self::Rs => Some(Self::Ls),
            Self::Lss => Some(Self::Rss),
            Self::Rss => Some(Self::Lss),
            Self::Lrs => Some(Self::Rrs),
            Self::Rrs => Some(Self::Lrs),
            Self::Ltf => Some(Self::Rtf),
            Self::Rtf => Some(Self::Ltf),
            Self::Ltm => Some(Self::Rtm),
            Self::Rtm => Some(Self::Ltm),
            Self::Ltr => Some(Self::Rtr),
            Self::Rtr => Some(Self::Ltr),
            Self::C | Self::Lfe => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NominalSpeakerSpec {
    pub role: SpeakerChannelRole,
    pub index: usize,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub is_lfe: bool,
}

const STEREO_20_SPEAKERS: [NominalSpeakerSpec; 2] = [
    NominalSpeakerSpec {
        role: SpeakerChannelRole::L,
        index: 0,
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::R,
        index: 1,
        azimuth_deg: -30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
];

const SURROUND_51_SPEAKERS: [NominalSpeakerSpec; 6] = [
    NominalSpeakerSpec {
        role: SpeakerChannelRole::L,
        index: 0,
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::R,
        index: 1,
        azimuth_deg: -30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::C,
        index: 2,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Lfe,
        index: 3,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: true,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Ls,
        index: 4,
        azimuth_deg: 110.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rs,
        index: 5,
        azimuth_deg: -110.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
];

const ATMOS_712_SPEAKERS: [NominalSpeakerSpec; 10] = [
    NominalSpeakerSpec {
        role: SpeakerChannelRole::L,
        index: 0,
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::R,
        index: 1,
        azimuth_deg: -30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::C,
        index: 2,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Lfe,
        index: 3,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: true,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Lss,
        index: 4,
        azimuth_deg: 90.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rss,
        index: 5,
        azimuth_deg: -90.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Lrs,
        index: 6,
        azimuth_deg: 135.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rrs,
        index: 7,
        azimuth_deg: -135.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Ltm,
        index: 8,
        azimuth_deg: 90.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rtm,
        index: 9,
        azimuth_deg: -90.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
];

const ATMOS_714_SPEAKERS: [NominalSpeakerSpec; 12] = [
    NominalSpeakerSpec {
        role: SpeakerChannelRole::L,
        index: 0,
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::R,
        index: 1,
        azimuth_deg: -30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::C,
        index: 2,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Lfe,
        index: 3,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: true,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Lss,
        index: 4,
        azimuth_deg: 90.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rss,
        index: 5,
        azimuth_deg: -90.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Lrs,
        index: 6,
        azimuth_deg: 135.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rrs,
        index: 7,
        azimuth_deg: -135.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Ltf,
        index: 8,
        azimuth_deg: 45.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rtf,
        index: 9,
        azimuth_deg: -45.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Ltr,
        index: 10,
        azimuth_deg: 135.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rtr,
        index: 11,
        azimuth_deg: -135.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
];

const ATMOS_914_SPEAKERS: [NominalSpeakerSpec; 14] = [
    NominalSpeakerSpec {
        role: SpeakerChannelRole::L,
        index: 0,
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::R,
        index: 1,
        azimuth_deg: -30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::C,
        index: 2,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Lfe,
        index: 3,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: true,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Lw,
        index: 4,
        azimuth_deg: 60.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rw,
        index: 5,
        azimuth_deg: -60.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Lss,
        index: 6,
        azimuth_deg: 90.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rss,
        index: 7,
        azimuth_deg: -90.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Lrs,
        index: 8,
        azimuth_deg: 135.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rrs,
        index: 9,
        azimuth_deg: -135.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Ltf,
        index: 10,
        azimuth_deg: 45.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rtf,
        index: 11,
        azimuth_deg: -45.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Ltr,
        index: 12,
        azimuth_deg: 135.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rtr,
        index: 13,
        azimuth_deg: -135.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
];

const ATMOS_916_SPEAKERS: [NominalSpeakerSpec; 16] = [
    NominalSpeakerSpec {
        role: SpeakerChannelRole::L,
        index: 0,
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::R,
        index: 1,
        azimuth_deg: -30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::C,
        index: 2,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Lfe,
        index: 3,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: true,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Lw,
        index: 4,
        azimuth_deg: 60.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rw,
        index: 5,
        azimuth_deg: -60.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Lss,
        index: 6,
        azimuth_deg: 90.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rss,
        index: 7,
        azimuth_deg: -90.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Lrs,
        index: 8,
        azimuth_deg: 135.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rrs,
        index: 9,
        azimuth_deg: -135.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Ltf,
        index: 10,
        azimuth_deg: 45.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rtf,
        index: 11,
        azimuth_deg: -45.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Ltm,
        index: 12,
        azimuth_deg: 90.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rtm,
        index: 13,
        azimuth_deg: -90.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Ltr,
        index: 14,
        azimuth_deg: 135.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    NominalSpeakerSpec {
        role: SpeakerChannelRole::Rtr,
        index: 15,
        azimuth_deg: -135.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
];

impl SpeakerLayoutKind {
    pub fn channel_count(self) -> usize {
        self.nominal_speakers().len()
    }

    pub fn max_dynamic_objects(self) -> usize {
        MAX_ATMOS_TOTAL_CHANNELS.saturating_sub(self.channel_count())
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "2.0 立体声",
            Self::Surround51 => "5.1 环绕声",
            Self::Atmos712 => "7.1.2 全景声",
            Self::Atmos714 => "7.1.4 全景声",
            Self::Atmos914 => "9.1.4 全景声",
            Self::Atmos916 => "9.1.6 全景声",
        }
    }

    pub fn nominal_speakers(self) -> &'static [NominalSpeakerSpec] {
        match self {
            Self::Stereo20 => &STEREO_20_SPEAKERS,
            Self::Surround51 => &SURROUND_51_SPEAKERS,
            Self::Atmos712 => &ATMOS_712_SPEAKERS,
            Self::Atmos714 => &ATMOS_714_SPEAKERS,
            Self::Atmos914 => &ATMOS_914_SPEAKERS,
            Self::Atmos916 => &ATMOS_916_SPEAKERS,
        }
    }

    pub fn nominal_by_role(self, role: SpeakerChannelRole) -> Option<&'static NominalSpeakerSpec> {
        self.nominal_speakers().iter().find(|s| s.role == role)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeasuredSpeaker {
    pub role: SpeakerChannelRole,
    pub measured_azimuth_deg: f64,
    pub measured_elevation_deg: f64,
    pub distance_m: f64,
    pub measured_spl_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerCalibrationTolerance {
    pub max_azimuth_error_deg: f64,
    pub max_elevation_error_deg: f64,
    pub max_delay_ms: f64,
    pub min_trim_db: f64,
    pub max_trim_db: f64,
}

impl Default for SpeakerCalibrationTolerance {
    fn default() -> Self {
        Self {
            max_azimuth_error_deg: DEFAULT_TOLERANCE_AZIMUTH_DEG,
            max_elevation_error_deg: DEFAULT_TOLERANCE_ELEVATION_DEG,
            max_delay_ms: DEFAULT_MAX_DELAY_MS,
            min_trim_db: DEFAULT_MIN_TRIM_DB,
            max_trim_db: DEFAULT_MAX_TRIM_DB,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerCalibrationEntry {
    pub role: SpeakerChannelRole,
    pub index: usize,
    pub nominal_azimuth_deg: f64,
    pub nominal_elevation_deg: f64,
    pub azimuth_error_deg: f64,
    pub elevation_error_deg: f64,
    pub delay_ms: f64,
    pub trim_db: f64,
    pub distance_m: f64,
    pub within_angle_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutCalibrationReport {
    pub layout: SpeakerLayoutKind,
    pub reference_distance_m: f64,
    pub reference_spl_db: f64,
    pub max_abs_azimuth_error_deg: f64,
    pub max_abs_elevation_error_deg: f64,
    pub symmetry_max_diff_deg: f64,
    pub all_within_tolerance: bool,
    pub entries: Vec<SpeakerCalibrationEntry>,
}

impl LayoutCalibrationReport {
    pub fn fingerprint_fnv1a_64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_update_u64(hash, self.layout.channel_count() as u64);
        hash = fnv1a_update_f64(hash, self.reference_distance_m);
        hash = fnv1a_update_f64(hash, self.reference_spl_db);
        hash = fnv1a_update_f64(hash, self.max_abs_azimuth_error_deg);
        hash = fnv1a_update_f64(hash, self.max_abs_elevation_error_deg);
        hash = fnv1a_update_f64(hash, self.symmetry_max_diff_deg);
        hash = fnv1a_update_u64(hash, u64::from(self.all_within_tolerance));
        for entry in &self.entries {
            hash = fnv1a_update_bytes(hash, entry.role.code().as_bytes());
            hash = fnv1a_update_u64(hash, entry.index as u64);
            hash = fnv1a_update_f64(hash, entry.azimuth_error_deg);
            hash = fnv1a_update_f64(hash, entry.elevation_error_deg);
            hash = fnv1a_update_f64(hash, entry.delay_ms);
            hash = fnv1a_update_f64(hash, entry.trim_db);
            hash = fnv1a_update_f64(hash, entry.distance_m);
            hash = fnv1a_update_u64(hash, u64::from(entry.within_angle_tolerance));
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutSpecError {
    NonFiniteValue {
        field: &'static str,
    },
    AzimuthOutOfRange {
        field: &'static str,
    },
    ElevationOutOfRange {
        field: &'static str,
    },
    DistanceOutOfRange {
        field: &'static str,
    },
    SplOutOfRange {
        field: &'static str,
    },
    InvalidTolerance,
    ChannelCountMismatch {
        expected: usize,
        actual: usize,
    },
    DuplicateSpeakerRole {
        role: SpeakerChannelRole,
    },
    MissingSpeakerRole {
        role: SpeakerChannelRole,
    },
    UnexpectedSpeakerRole {
        role: SpeakerChannelRole,
    },
    ChannelBudgetExceeded {
        requested: usize,
        max_allowed: usize,
    },
    DelayOutOfRange {
        role: SpeakerChannelRole,
    },
    TrimOutOfRange {
        role: SpeakerChannelRole,
    },
}

impl LayoutSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteValue { .. } => "输入参数包含非法数值（非有限浮点数）",
            Self::AzimuthOutOfRange { .. } => "方位角超出允许范围（-180° 至 180°）",
            Self::ElevationOutOfRange { .. } => "仰角超出允许范围（-90° 至 90°）",
            Self::DistanceOutOfRange { .. } => "扬声器距离超出允许范围（0.25 米至 30.0 米）",
            Self::SplOutOfRange { .. } => "声压级超出允许范围（40 dB 至 120 dB）",
            Self::InvalidTolerance => "校准容差参数非法或上下限倒置",
            Self::ChannelCountMismatch { .. } => "实测扬声器数量与目标阵列拓扑不匹配",
            Self::DuplicateSpeakerRole { .. } => "实测列表中存在重复的扬声器声道",
            Self::MissingSpeakerRole { .. } => "实测列表缺少目标阵列必需的扬声器声道",
            Self::UnexpectedSpeakerRole { .. } => "实测列表包含目标阵列不支持的扬声器声道",
            Self::ChannelBudgetExceeded { .. } => "床声道与动态对象总数超出 128 通道上限",
            Self::DelayOutOfRange { .. } => "声道对齐延迟超出允许上限",
            Self::TrimOutOfRange { .. } => "声道电平微调超出允许范围",
        }
    }
}

impl fmt::Display for LayoutSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for LayoutSpecError {}

pub fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn normalize_azimuth_deg(azimuth_deg: f64) -> Result<f64, LayoutSpecError> {
    if !azimuth_deg.is_finite() {
        return Err(LayoutSpecError::NonFiniteValue {
            field: "azimuth_deg",
        });
    }
    let mut wrapped = azimuth_deg % 360.0;
    if wrapped > 180.0 {
        wrapped -= 360.0;
    } else if wrapped <= -180.0 {
        wrapped += 360.0;
    }
    Ok(normalize_zero(wrapped))
}

pub fn shortest_azimuth_delta_deg(from_deg: f64, to_deg: f64) -> Result<f64, LayoutSpecError> {
    let from_norm = normalize_azimuth_deg(from_deg)?;
    let to_norm = normalize_azimuth_deg(to_deg)?;
    let delta = normalize_azimuth_deg(to_norm - from_norm)?;
    Ok(normalize_zero(delta))
}

pub fn validate_channel_budget(
    layout: SpeakerLayoutKind,
    dynamic_object_count: usize,
) -> Result<usize, LayoutSpecError> {
    let total = layout
        .channel_count()
        .checked_add(dynamic_object_count)
        .ok_or(LayoutSpecError::ChannelBudgetExceeded {
            requested: usize::MAX,
            max_allowed: MAX_ATMOS_TOTAL_CHANNELS,
        })?;
    if total > MAX_ATMOS_TOTAL_CHANNELS {
        return Err(LayoutSpecError::ChannelBudgetExceeded {
            requested: total,
            max_allowed: MAX_ATMOS_TOTAL_CHANNELS,
        });
    }
    Ok(total)
}

pub fn compute_alignment_delay_ms(
    distance_m: f64,
    reference_distance_m: f64,
    sound_speed_m_per_s: f64,
) -> Result<f64, LayoutSpecError> {
    if !distance_m.is_finite() {
        return Err(LayoutSpecError::NonFiniteValue {
            field: "distance_m",
        });
    }
    if !reference_distance_m.is_finite() {
        return Err(LayoutSpecError::NonFiniteValue {
            field: "reference_distance_m",
        });
    }
    if !sound_speed_m_per_s.is_finite() || sound_speed_m_per_s <= 0.0 {
        return Err(LayoutSpecError::NonFiniteValue {
            field: "sound_speed_m_per_s",
        });
    }
    validate_distance("distance_m", distance_m)?;
    validate_distance("reference_distance_m", reference_distance_m)?;
    let diff = (reference_distance_m - distance_m).max(0.0);
    Ok(normalize_zero(diff / sound_speed_m_per_s * 1000.0))
}

pub fn spherical_to_unit_cartesian(
    azimuth_deg: f64,
    elevation_deg: f64,
) -> Result<[f64; 3], LayoutSpecError> {
    validate_azimuth("azimuth_deg", azimuth_deg)?;
    validate_elevation("elevation_deg", elevation_deg)?;
    let az_rad = azimuth_deg.to_radians();
    let el_rad = elevation_deg.to_radians();
    let cos_el = el_rad.cos();
    let x = normalize_zero(-az_rad.sin() * cos_el);
    let y = normalize_zero(az_rad.cos() * cos_el);
    let z = normalize_zero(el_rad.sin());
    Ok([x, y, z])
}

pub fn layout_nominal_azimuth_span_deg(layout: SpeakerLayoutKind) -> f64 {
    let mut max_abs = 0.0_f64;
    for spec in layout.nominal_speakers() {
        if !spec.is_lfe {
            let abs_az = spec.azimuth_deg.abs();
            if abs_az > max_abs {
                max_abs = abs_az;
            }
        }
    }
    normalize_zero(max_abs * 2.0)
}

pub fn symmetry_error_deg(entries: &[SpeakerCalibrationEntry]) -> f64 {
    let mut by_role: BTreeMap<SpeakerChannelRole, &SpeakerCalibrationEntry> = BTreeMap::new();
    for entry in entries {
        by_role.insert(entry.role, entry);
    }
    let mut max_diff = 0.0_f64;
    for entry in entries {
        if let Some(pair_role) = entry.role.mirror_pair()
            && entry.role < pair_role
            && let Some(pair_entry) = by_role.get(&pair_role)
        {
            let diff = (entry.azimuth_error_deg.abs() - pair_entry.azimuth_error_deg.abs()).abs();
            if diff > max_diff {
                max_diff = diff;
            }
        }
    }
    normalize_zero(max_diff)
}

pub fn calibrate_speaker_layout(
    layout: SpeakerLayoutKind,
    measured: &[MeasuredSpeaker],
    target_spl_db: f64,
    tolerance: SpeakerCalibrationTolerance,
) -> Result<LayoutCalibrationReport, LayoutSpecError> {
    validate_spl("target_spl_db", target_spl_db)?;
    validate_tolerance(&tolerance)?;

    let nominal = layout.nominal_speakers();
    let mut expected_roles: BTreeSet<SpeakerChannelRole> = BTreeSet::new();
    for spec in nominal {
        expected_roles.insert(spec.role);
    }

    let mut measured_map: BTreeMap<SpeakerChannelRole, MeasuredSpeaker> = BTreeMap::new();
    for item in measured {
        if !expected_roles.contains(&item.role) {
            return Err(LayoutSpecError::UnexpectedSpeakerRole { role: item.role });
        }
        if measured_map.contains_key(&item.role) {
            return Err(LayoutSpecError::DuplicateSpeakerRole { role: item.role });
        }
        validate_azimuth("measured_azimuth_deg", item.measured_azimuth_deg)?;
        validate_elevation("measured_elevation_deg", item.measured_elevation_deg)?;
        validate_distance("distance_m", item.distance_m)?;
        validate_spl("measured_spl_db", item.measured_spl_db)?;
        measured_map.insert(item.role, *item);
    }

    for spec in nominal {
        if !measured_map.contains_key(&spec.role) {
            return Err(LayoutSpecError::MissingSpeakerRole { role: spec.role });
        }
    }

    if measured.len() != nominal.len() {
        return Err(LayoutSpecError::ChannelCountMismatch {
            expected: nominal.len(),
            actual: measured.len(),
        });
    }

    let mut reference_distance_m = 0.0_f64;
    for item in measured {
        if item.distance_m > reference_distance_m {
            reference_distance_m = item.distance_m;
        }
    }

    let mut entries = Vec::with_capacity(nominal.len());
    let mut max_abs_azimuth_error_deg = 0.0_f64;
    let mut max_abs_elevation_error_deg = 0.0_f64;
    let mut all_within_tolerance = true;

    for spec in nominal {
        let Some(item) = measured_map.get(&spec.role) else {
            return Err(LayoutSpecError::MissingSpeakerRole { role: spec.role });
        };

        let azimuth_error_deg = if spec.is_lfe {
            0.0
        } else {
            shortest_azimuth_delta_deg(spec.azimuth_deg, item.measured_azimuth_deg)?
        };
        let elevation_error_deg = if spec.is_lfe {
            0.0
        } else {
            normalize_zero(item.measured_elevation_deg - spec.elevation_deg)
        };

        let delay_ms = compute_alignment_delay_ms(
            item.distance_m,
            reference_distance_m,
            SPEED_OF_SOUND_M_PER_S,
        )?;
        if delay_ms > tolerance.max_delay_ms {
            return Err(LayoutSpecError::DelayOutOfRange { role: spec.role });
        }

        let trim_db = normalize_zero(target_spl_db - item.measured_spl_db);
        if trim_db < tolerance.min_trim_db || trim_db > tolerance.max_trim_db {
            return Err(LayoutSpecError::TrimOutOfRange { role: spec.role });
        }

        let within_angle_tolerance = azimuth_error_deg.abs() <= tolerance.max_azimuth_error_deg
            && elevation_error_deg.abs() <= tolerance.max_elevation_error_deg;

        if azimuth_error_deg.abs() > max_abs_azimuth_error_deg {
            max_abs_azimuth_error_deg = azimuth_error_deg.abs();
        }
        if elevation_error_deg.abs() > max_abs_elevation_error_deg {
            max_abs_elevation_error_deg = elevation_error_deg.abs();
        }
        if !within_angle_tolerance {
            all_within_tolerance = false;
        }

        entries.push(SpeakerCalibrationEntry {
            role: spec.role,
            index: spec.index,
            nominal_azimuth_deg: spec.azimuth_deg,
            nominal_elevation_deg: spec.elevation_deg,
            azimuth_error_deg,
            elevation_error_deg,
            delay_ms,
            trim_db,
            distance_m: normalize_zero(item.distance_m),
            within_angle_tolerance,
        });
    }

    let symmetry_max_diff_deg = symmetry_error_deg(&entries);

    Ok(LayoutCalibrationReport {
        layout,
        reference_distance_m: normalize_zero(reference_distance_m),
        reference_spl_db: normalize_zero(target_spl_db),
        max_abs_azimuth_error_deg: normalize_zero(max_abs_azimuth_error_deg),
        max_abs_elevation_error_deg: normalize_zero(max_abs_elevation_error_deg),
        symmetry_max_diff_deg,
        all_within_tolerance,
        entries,
    })
}

fn validate_azimuth(field: &'static str, value: f64) -> Result<(), LayoutSpecError> {
    if !value.is_finite() {
        return Err(LayoutSpecError::NonFiniteValue { field });
    }
    if !(MIN_AZIMUTH_DEG..=MAX_AZIMUTH_DEG).contains(&value) {
        return Err(LayoutSpecError::AzimuthOutOfRange { field });
    }
    Ok(())
}

fn validate_elevation(field: &'static str, value: f64) -> Result<(), LayoutSpecError> {
    if !value.is_finite() {
        return Err(LayoutSpecError::NonFiniteValue { field });
    }
    if !(MIN_ELEVATION_DEG..=MAX_ELEVATION_DEG).contains(&value) {
        return Err(LayoutSpecError::ElevationOutOfRange { field });
    }
    Ok(())
}

fn validate_distance(field: &'static str, value: f64) -> Result<(), LayoutSpecError> {
    if !value.is_finite() {
        return Err(LayoutSpecError::NonFiniteValue { field });
    }
    if !(MIN_DISTANCE_M..=MAX_DISTANCE_M).contains(&value) {
        return Err(LayoutSpecError::DistanceOutOfRange { field });
    }
    Ok(())
}

fn validate_spl(field: &'static str, value: f64) -> Result<(), LayoutSpecError> {
    if !value.is_finite() {
        return Err(LayoutSpecError::NonFiniteValue { field });
    }
    if !(MIN_SPL_DB..=MAX_SPL_DB).contains(&value) {
        return Err(LayoutSpecError::SplOutOfRange { field });
    }
    Ok(())
}

fn validate_tolerance(tolerance: &SpeakerCalibrationTolerance) -> Result<(), LayoutSpecError> {
    if !tolerance.max_azimuth_error_deg.is_finite()
        || !tolerance.max_elevation_error_deg.is_finite()
        || !tolerance.max_delay_ms.is_finite()
        || !tolerance.min_trim_db.is_finite()
        || !tolerance.max_trim_db.is_finite()
    {
        return Err(LayoutSpecError::InvalidTolerance);
    }
    if tolerance.max_azimuth_error_deg < 0.0
        || tolerance.max_elevation_error_deg < 0.0
        || tolerance.max_delay_ms < 0.0
        || tolerance.min_trim_db > tolerance.max_trim_db
    {
        return Err(LayoutSpecError::InvalidTolerance);
    }
    Ok(())
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let canonical = normalize_zero(value);
    fnv1a_update_bytes(hash, &canonical.to_bits().to_le_bytes())
}

#[cfg(test)]
mod tests;
