use std::collections::BTreeMap;
use std::fmt;

pub const SPATIAL_RENDER_BRIDGE_SCHEMA_VERSION: u32 = 1;
pub const MAX_ATMOS_TOTAL_CHANNELS: usize = 128;
pub const MAX_SPEAKER_CHANNELS: usize = 16;
pub const MIN_AZIMUTH_DEG: f64 = -180.0;
pub const MAX_AZIMUTH_DEG: f64 = 180.0;
pub const MIN_ELEVATION_DEG: f64 = -90.0;
pub const MAX_ELEVATION_DEG: f64 = 90.0;
pub const MIN_DISTANCE_M: f64 = 0.25;
pub const MAX_DISTANCE_M: f64 = 30.0;
pub const MIN_SPREAD: f64 = 0.0;
pub const MAX_SPREAD: f64 = 1.0;
pub const MIN_GAIN_LINEAR: f64 = 0.0;
pub const MAX_GAIN_LINEAR: f64 = 4.0;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
pub const MIN_BLOCK_SIZE: usize = 16;
pub const MAX_BLOCK_SIZE: usize = 4096;
pub const MIN_HEAD_YAW_DEG: f64 = -180.0;
pub const MAX_HEAD_YAW_DEG: f64 = 180.0;
pub const MIN_HEAD_PITCH_DEG: f64 = -90.0;
pub const MAX_HEAD_PITCH_DEG: f64 = 90.0;
pub const MIN_HEAD_ROLL_DEG: f64 = -90.0;
pub const MAX_HEAD_ROLL_DEG: f64 = 90.0;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;
pub const SPATIAL_RT_BUDGET_RATIO_PERCENT: u64 = 35;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpatialRenderBridgeError {
    NonFiniteValue {
        field: &'static str,
    },
    OutOfRange {
        field: &'static str,
    },
    ChannelBudgetExceeded {
        requested: usize,
        max_allowed: usize,
    },
    InvalidBlockSize {
        block_size: usize,
    },
    UnsupportedSpeakerChannel {
        channel_code: &'static str,
        layout_label: &'static str,
    },
    DuplicateSpeakerChannel {
        channel_code: &'static str,
    },
    EmptySpeakerMapping,
    ZeroTotalSpeakerGain,
    CrossfeedInterlockViolation,
    FingerprintMismatch {
        expected: u64,
        actual: u64,
    },
}

impl SpatialRenderBridgeError {
    pub const fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteValue { .. } => "空间音频参数包含非法数值（NaN 或无穷大）",
            Self::OutOfRange { .. } => "空间音频参数超出允许范围",
            Self::ChannelBudgetExceeded { .. } => "床声道与动态对象总数超出 128 通道上限",
            Self::InvalidBlockSize { .. } => "双耳渲染缓冲帧数必须为 16 到 4096 之间的 2 的幂",
            Self::UnsupportedSpeakerChannel { .. } => "扬声器映射包含当前声道布局不支持的声道",
            Self::DuplicateSpeakerChannel { .. } => "扬声器映射存在重复声道定义",
            Self::EmptySpeakerMapping => "扬声器映射表不能为空",
            Self::ZeroTotalSpeakerGain => "扬声器映射总增益为零，无法执行归一化",
            Self::CrossfeedInterlockViolation => {
                "开启 HRTF 双耳监听时必须自动旁路耳机交叉馈电，禁止双重空间染色"
            }
            Self::FingerprintMismatch { .. } => "空间渲染桥接配置 FNV-1a 指纹校验失败",
        }
    }
}

impl fmt::Display for SpatialRenderBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => {
                write!(f, "{}：{}", self.message_zh(), field)
            }
            Self::OutOfRange { field } => {
                write!(f, "{}：{}", self.message_zh(), field)
            }
            Self::ChannelBudgetExceeded {
                requested,
                max_allowed,
            } => {
                write!(
                    f,
                    "{}（请求 {}，上限 {}）",
                    self.message_zh(),
                    requested,
                    max_allowed
                )
            }
            Self::InvalidBlockSize { block_size } => {
                write!(f, "{}（当前 {}）", self.message_zh(), block_size)
            }
            Self::UnsupportedSpeakerChannel {
                channel_code,
                layout_label,
            } => {
                write!(
                    f,
                    "{}（{} 不属于 {}）",
                    self.message_zh(),
                    channel_code,
                    layout_label
                )
            }
            Self::DuplicateSpeakerChannel { channel_code } => {
                write!(f, "{}（{}）", self.message_zh(), channel_code)
            }
            Self::EmptySpeakerMapping
            | Self::ZeroTotalSpeakerGain
            | Self::CrossfeedInterlockViolation => {
                write!(f, "{}", self.message_zh())
            }
            Self::FingerprintMismatch { expected, actual } => {
                write!(
                    f,
                    "{}（期望 {:#018x}，实际 {:#018x}）",
                    self.message_zh(),
                    expected,
                    actual
                )
            }
        }
    }
}

impl std::error::Error for SpatialRenderBridgeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnifiedChannelLayout {
    Stereo20,
    Surround51,
    Atmos714,
    Atmos916,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerChannelId {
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

impl SpeakerChannelId {
    pub const fn code(self) -> &'static str {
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

    pub const fn tag(self) -> u8 {
        match self {
            Self::L => 0,
            Self::R => 1,
            Self::C => 2,
            Self::Lfe => 3,
            Self::Lw => 4,
            Self::Rw => 5,
            Self::Ls => 6,
            Self::Rs => 7,
            Self::Lss => 8,
            Self::Rss => 9,
            Self::Lrs => 10,
            Self::Rrs => 11,
            Self::Ltf => 12,
            Self::Rtf => 13,
            Self::Ltm => 14,
            Self::Rtm => 15,
            Self::Ltr => 16,
            Self::Rtr => 17,
        }
    }

    pub const fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerLayoutSlot {
    pub channel: SpeakerChannelId,
    pub index: usize,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub is_lfe: bool,
}

const STEREO_20_SLOTS: [SpeakerLayoutSlot; 2] = [
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::L,
        index: 0,
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::R,
        index: 1,
        azimuth_deg: -30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
];

const SURROUND_51_SLOTS: [SpeakerLayoutSlot; 6] = [
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::L,
        index: 0,
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::R,
        index: 1,
        azimuth_deg: -30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::C,
        index: 2,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Lfe,
        index: 3,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: true,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Ls,
        index: 4,
        azimuth_deg: 110.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Rs,
        index: 5,
        azimuth_deg: -110.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
];

const ATMOS_714_SLOTS: [SpeakerLayoutSlot; 12] = [
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::L,
        index: 0,
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::R,
        index: 1,
        azimuth_deg: -30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::C,
        index: 2,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Lfe,
        index: 3,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: true,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Lss,
        index: 4,
        azimuth_deg: 90.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Rss,
        index: 5,
        azimuth_deg: -90.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Lrs,
        index: 6,
        azimuth_deg: 135.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Rrs,
        index: 7,
        azimuth_deg: -135.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Ltf,
        index: 8,
        azimuth_deg: 45.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Rtf,
        index: 9,
        azimuth_deg: -45.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Ltr,
        index: 10,
        azimuth_deg: 135.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Rtr,
        index: 11,
        azimuth_deg: -135.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
];

const ATMOS_916_SLOTS: [SpeakerLayoutSlot; 16] = [
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::L,
        index: 0,
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::R,
        index: 1,
        azimuth_deg: -30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::C,
        index: 2,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Lfe,
        index: 3,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: true,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Lw,
        index: 4,
        azimuth_deg: 60.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Rw,
        index: 5,
        azimuth_deg: -60.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Lss,
        index: 6,
        azimuth_deg: 90.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Rss,
        index: 7,
        azimuth_deg: -90.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Lrs,
        index: 8,
        azimuth_deg: 135.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Rrs,
        index: 9,
        azimuth_deg: -135.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Ltf,
        index: 10,
        azimuth_deg: 45.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Rtf,
        index: 11,
        azimuth_deg: -45.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Ltm,
        index: 12,
        azimuth_deg: 90.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Rtm,
        index: 13,
        azimuth_deg: -90.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Ltr,
        index: 14,
        azimuth_deg: 135.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    SpeakerLayoutSlot {
        channel: SpeakerChannelId::Rtr,
        index: 15,
        azimuth_deg: -135.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
];

impl UnifiedChannelLayout {
    pub const fn tag(self) -> u8 {
        match self {
            Self::Stereo20 => 0,
            Self::Surround51 => 1,
            Self::Atmos714 => 2,
            Self::Atmos916 => 3,
        }
    }

    pub const fn channel_count(self) -> usize {
        match self {
            Self::Stereo20 => 2,
            Self::Surround51 => 6,
            Self::Atmos714 => 12,
            Self::Atmos916 => 16,
        }
    }

    pub const fn max_dynamic_objects(self) -> usize {
        MAX_ATMOS_TOTAL_CHANNELS - self.channel_count()
    }

    pub const fn has_height_layer(self) -> bool {
        matches!(self, Self::Atmos714 | Self::Atmos916)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Stereo20 => "2.0",
            Self::Surround51 => "5.1",
            Self::Atmos714 => "7.1.4",
            Self::Atmos916 => "9.1.6",
        }
    }

    pub const fn slots(self) -> &'static [SpeakerLayoutSlot] {
        match self {
            Self::Stereo20 => &STEREO_20_SLOTS,
            Self::Surround51 => &SURROUND_51_SLOTS,
            Self::Atmos714 => &ATMOS_714_SLOTS,
            Self::Atmos916 => &ATMOS_916_SLOTS,
        }
    }

    pub fn contains_channel(self, channel: SpeakerChannelId) -> bool {
        self.slots().iter().any(|slot| slot.channel == channel)
    }

    pub const fn lfe_channel_index(self) -> Option<usize> {
        match self {
            Self::Stereo20 => None,
            Self::Surround51 | Self::Atmos714 | Self::Atmos916 => Some(3),
        }
    }
}

pub fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn validate_finite_range(
    value: f64,
    min: f64,
    max: f64,
    field: &'static str,
) -> Result<f64, SpatialRenderBridgeError> {
    if !value.is_finite() {
        return Err(SpatialRenderBridgeError::NonFiniteValue { field });
    }
    if value < min || value > max {
        return Err(SpatialRenderBridgeError::OutOfRange { field });
    }
    Ok(normalize_zero(value))
}

pub fn normalize_azimuth_deg(azimuth_deg: f64) -> Result<f64, SpatialRenderBridgeError> {
    if !azimuth_deg.is_finite() {
        return Err(SpatialRenderBridgeError::NonFiniteValue {
            field: "azimuth_deg",
        });
    }
    let mut wrapped = (azimuth_deg + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped == -180.0 && azimuth_deg > 0.0 {
        wrapped = 180.0;
    }
    Ok(normalize_zero(wrapped))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectCoordinate {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CartesianPoint {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl ObjectCoordinate {
    pub fn new(
        azimuth_deg: f64,
        elevation_deg: f64,
        distance_m: f64,
    ) -> Result<Self, SpatialRenderBridgeError> {
        let coord = Self {
            azimuth_deg,
            elevation_deg,
            distance_m,
        };
        coord.validated()
    }

    pub fn validated(self) -> Result<Self, SpatialRenderBridgeError> {
        let azimuth_deg = validate_finite_range(
            self.azimuth_deg,
            MIN_AZIMUTH_DEG,
            MAX_AZIMUTH_DEG,
            "azimuth_deg",
        )?;
        let elevation_deg = validate_finite_range(
            self.elevation_deg,
            MIN_ELEVATION_DEG,
            MAX_ELEVATION_DEG,
            "elevation_deg",
        )?;
        let distance_m = validate_finite_range(
            self.distance_m,
            MIN_DISTANCE_M,
            MAX_DISTANCE_M,
            "distance_m",
        )?;
        Ok(Self {
            azimuth_deg,
            elevation_deg,
            distance_m,
        })
    }

    pub fn to_unit_cartesian(self) -> Result<CartesianPoint, SpatialRenderBridgeError> {
        let valid = self.validated()?;
        let az = valid.azimuth_deg.to_radians();
        let el = valid.elevation_deg.to_radians();
        let cos_el = el.cos();
        Ok(CartesianPoint {
            x: normalize_zero(-az.sin() * cos_el),
            y: normalize_zero(az.cos() * cos_el),
            z: normalize_zero(el.sin()),
        })
    }

    pub fn from_cartesian(
        x: f64,
        y: f64,
        z: f64,
        distance_m: f64,
    ) -> Result<Self, SpatialRenderBridgeError> {
        if !x.is_finite() {
            return Err(SpatialRenderBridgeError::NonFiniteValue { field: "x" });
        }
        if !y.is_finite() {
            return Err(SpatialRenderBridgeError::NonFiniteValue { field: "y" });
        }
        if !z.is_finite() {
            return Err(SpatialRenderBridgeError::NonFiniteValue { field: "z" });
        }
        let valid_distance =
            validate_finite_range(distance_m, MIN_DISTANCE_M, MAX_DISTANCE_M, "distance_m")?;
        let horiz = x.hypot(y);
        let azimuth_deg = if horiz == 0.0 {
            0.0
        } else {
            normalize_zero((-x).atan2(y).to_degrees())
        };
        let elevation_deg = if horiz == 0.0 && z == 0.0 {
            0.0
        } else {
            normalize_zero(z.atan2(horiz).to_degrees())
        };
        Self::new(azimuth_deg, elevation_deg, valid_distance)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BinauralDistanceMode {
    Off,
    Near,
    Mid,
    Far,
}

impl BinauralDistanceMode {
    pub const fn tag(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Near => 1,
            Self::Mid => 2,
            Self::Far => 3,
        }
    }

    pub const fn early_reflection_mix(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Near => 0.12,
            Self::Mid => 0.28,
            Self::Far => 0.48,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BinauralMonitorMode {
    SpeakerMatrix,
    StereoDownmix,
    BinauralHrtf,
}

impl BinauralMonitorMode {
    pub const fn tag(self) -> u8 {
        match self {
            Self::SpeakerMatrix => 0,
            Self::StereoDownmix => 1,
            Self::BinauralHrtf => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadOrientation {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
}

impl Default for HeadOrientation {
    fn default() -> Self {
        Self {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
        }
    }
}

impl HeadOrientation {
    pub fn validated(self) -> Result<Self, SpatialRenderBridgeError> {
        Ok(Self {
            yaw_deg: validate_finite_range(
                self.yaw_deg,
                MIN_HEAD_YAW_DEG,
                MAX_HEAD_YAW_DEG,
                "head_yaw_deg",
            )?,
            pitch_deg: validate_finite_range(
                self.pitch_deg,
                MIN_HEAD_PITCH_DEG,
                MAX_HEAD_PITCH_DEG,
                "head_pitch_deg",
            )?,
            roll_deg: validate_finite_range(
                self.roll_deg,
                MIN_HEAD_ROLL_DEG,
                MAX_HEAD_ROLL_DEG,
                "head_roll_deg",
            )?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralRenderParams {
    pub monitor_mode: BinauralMonitorMode,
    pub distance_mode: BinauralDistanceMode,
    pub sample_rate_hz: f64,
    pub block_size: usize,
    pub head_orientation: HeadOrientation,
    pub crossfeed_bypassed: bool,
}

impl Default for BinauralRenderParams {
    fn default() -> Self {
        Self {
            monitor_mode: BinauralMonitorMode::BinauralHrtf,
            distance_mode: BinauralDistanceMode::Mid,
            sample_rate_hz: 48000.0,
            block_size: 128,
            head_orientation: HeadOrientation::default(),
            crossfeed_bypassed: true,
        }
    }
}

impl BinauralRenderParams {
    pub fn validated(self) -> Result<Self, SpatialRenderBridgeError> {
        let sample_rate_hz = validate_finite_range(
            self.sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            "sample_rate_hz",
        )?;
        if self.block_size < MIN_BLOCK_SIZE
            || self.block_size > MAX_BLOCK_SIZE
            || !self.block_size.is_power_of_two()
        {
            return Err(SpatialRenderBridgeError::InvalidBlockSize {
                block_size: self.block_size,
            });
        }
        let head_orientation = self.head_orientation.validated()?;
        if self.monitor_mode == BinauralMonitorMode::BinauralHrtf && !self.crossfeed_bypassed {
            return Err(SpatialRenderBridgeError::CrossfeedInterlockViolation);
        }
        Ok(Self {
            monitor_mode: self.monitor_mode,
            distance_mode: self.distance_mode,
            sample_rate_hz,
            block_size: self.block_size,
            head_orientation,
            crossfeed_bypassed: self.crossfeed_bypassed,
        })
    }

    pub fn spatial_budget_micros(&self) -> Result<u32, SpatialRenderBridgeError> {
        let valid = self.validated()?;
        let callback_us = (valid.block_size as f64) * 1_000_000.0 / valid.sample_rate_hz;
        let budget_us = callback_us * (SPATIAL_RT_BUDGET_RATIO_PERCENT as f64) / 100.0;
        Ok(budget_us.floor() as u32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerMapEntry {
    pub channel: SpeakerChannelId,
    pub gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedSpeakerMap {
    pub layout: UnifiedChannelLayout,
    pub entries: Vec<SpeakerMapEntry>,
}

pub fn normalize_speaker_mapping(
    layout: UnifiedChannelLayout,
    raw_entries: &[SpeakerMapEntry],
) -> Result<NormalizedSpeakerMap, SpatialRenderBridgeError> {
    if raw_entries.is_empty() {
        return Err(SpatialRenderBridgeError::EmptySpeakerMapping);
    }
    let mut by_channel: BTreeMap<SpeakerChannelId, f64> = BTreeMap::new();
    let mut total_gain = 0.0;
    for entry in raw_entries {
        if !layout.contains_channel(entry.channel) {
            return Err(SpatialRenderBridgeError::UnsupportedSpeakerChannel {
                channel_code: entry.channel.code(),
                layout_label: layout.label(),
            });
        }
        let gain = validate_finite_range(
            entry.gain_linear,
            MIN_GAIN_LINEAR,
            MAX_GAIN_LINEAR,
            "speaker_gain_linear",
        )?;
        if by_channel.contains_key(&entry.channel) {
            return Err(SpatialRenderBridgeError::DuplicateSpeakerChannel {
                channel_code: entry.channel.code(),
            });
        }
        total_gain += gain;
        by_channel.insert(entry.channel, gain);
    }
    if total_gain <= 0.0 {
        return Err(SpatialRenderBridgeError::ZeroTotalSpeakerGain);
    }
    let entries = by_channel
        .into_iter()
        .map(|(channel, gain)| SpeakerMapEntry {
            channel,
            gain_linear: normalize_zero(gain / total_gain),
        })
        .collect();
    Ok(NormalizedSpeakerMap { layout, entries })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialObjectBridgeEntry {
    pub object_id: u32,
    pub coordinate: ObjectCoordinate,
    pub spread: f64,
    pub gain_linear: f64,
    pub binaural_mode: BinauralDistanceMode,
    pub muted: bool,
}

impl SpatialObjectBridgeEntry {
    pub fn validated(self) -> Result<Self, SpatialRenderBridgeError> {
        Ok(Self {
            object_id: self.object_id,
            coordinate: self.coordinate.validated()?,
            spread: validate_finite_range(self.spread, MIN_SPREAD, MAX_SPREAD, "spread")?,
            gain_linear: validate_finite_range(
                self.gain_linear,
                MIN_GAIN_LINEAR,
                MAX_GAIN_LINEAR,
                "gain_linear",
            )?,
            binaural_mode: self.binaural_mode,
            muted: self.muted,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnifiedSpatialBridgeSpec {
    pub schema_version: u32,
    pub layout: UnifiedChannelLayout,
    pub binaural: BinauralRenderParams,
    pub speaker_map: NormalizedSpeakerMap,
    pub objects: BTreeMap<u32, SpatialObjectBridgeEntry>,
}

impl UnifiedSpatialBridgeSpec {
    pub fn new(
        layout: UnifiedChannelLayout,
        binaural: BinauralRenderParams,
        raw_speaker_map: &[SpeakerMapEntry],
        raw_objects: &[SpatialObjectBridgeEntry],
    ) -> Result<Self, SpatialRenderBridgeError> {
        let max_objects = layout.max_dynamic_objects();
        if raw_objects.len() > max_objects {
            return Err(SpatialRenderBridgeError::ChannelBudgetExceeded {
                requested: layout.channel_count() + raw_objects.len(),
                max_allowed: MAX_ATMOS_TOTAL_CHANNELS,
            });
        }
        let valid_binaural = binaural.validated()?;
        let speaker_map = normalize_speaker_mapping(layout, raw_speaker_map)?;
        let mut objects: BTreeMap<u32, SpatialObjectBridgeEntry> = BTreeMap::new();
        for entry in raw_objects {
            let valid_entry = entry.validated()?;
            objects.insert(valid_entry.object_id, valid_entry);
        }
        Ok(Self {
            schema_version: SPATIAL_RENDER_BRIDGE_SCHEMA_VERSION,
            layout,
            binaural: valid_binaural,
            speaker_map,
            objects,
        })
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_64_OFFSET_BASIS;
        hash = fnv1a_64_feed_u32(hash, self.schema_version);
        hash = fnv1a_64_feed_u8(hash, self.layout.tag());
        hash = fnv1a_64_feed_u8(hash, self.binaural.monitor_mode.tag());
        hash = fnv1a_64_feed_u8(hash, self.binaural.distance_mode.tag());
        hash = fnv1a_64_feed_f64(hash, self.binaural.sample_rate_hz);
        hash = fnv1a_64_feed_u64(hash, self.binaural.block_size as u64);
        hash = fnv1a_64_feed_f64(hash, self.binaural.head_orientation.yaw_deg);
        hash = fnv1a_64_feed_f64(hash, self.binaural.head_orientation.pitch_deg);
        hash = fnv1a_64_feed_f64(hash, self.binaural.head_orientation.roll_deg);
        hash = fnv1a_64_feed_u8(hash, u8::from(self.binaural.crossfeed_bypassed));
        hash = fnv1a_64_feed_u64(hash, self.speaker_map.entries.len() as u64);
        for entry in &self.speaker_map.entries {
            hash = fnv1a_64_feed_u8(hash, entry.channel.tag());
            hash = fnv1a_64_feed_f64(hash, entry.gain_linear);
        }
        hash = fnv1a_64_feed_u64(hash, self.objects.len() as u64);
        for obj in self.objects.values() {
            hash = fnv1a_64_feed_u32(hash, obj.object_id);
            hash = fnv1a_64_feed_f64(hash, obj.coordinate.azimuth_deg);
            hash = fnv1a_64_feed_f64(hash, obj.coordinate.elevation_deg);
            hash = fnv1a_64_feed_f64(hash, obj.coordinate.distance_m);
            hash = fnv1a_64_feed_f64(hash, obj.spread);
            hash = fnv1a_64_feed_f64(hash, obj.gain_linear);
            hash = fnv1a_64_feed_u8(hash, obj.binaural_mode.tag());
            hash = fnv1a_64_feed_u8(hash, u8::from(obj.muted));
        }
        hash
    }

    pub fn verify_fingerprint(&self, expected: u64) -> Result<(), SpatialRenderBridgeError> {
        let actual = self.fingerprint_fnv1a64();
        if actual != expected {
            return Err(SpatialRenderBridgeError::FingerprintMismatch { expected, actual });
        }
        Ok(())
    }
}

pub fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    fnv1a_64_feed_bytes(FNV1A_64_OFFSET_BASIS, bytes)
}

fn fnv1a_64_feed_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn fnv1a_64_feed_u8(hash: u64, value: u8) -> u64 {
    fnv1a_64_feed_bytes(hash, &[value])
}

fn fnv1a_64_feed_u32(hash: u64, value: u32) -> u64 {
    fnv1a_64_feed_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_64_feed_u64(hash: u64, value: u64) -> u64 {
    fnv1a_64_feed_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_64_feed_f64(hash: u64, value: f64) -> u64 {
    let normalized = normalize_zero(value);
    fnv1a_64_feed_bytes(hash, &normalized.to_le_bytes())
}

#[cfg(test)]
mod tests;
