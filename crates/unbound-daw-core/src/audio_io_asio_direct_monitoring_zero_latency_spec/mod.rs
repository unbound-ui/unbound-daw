use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn fnv1a_offset_basis() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn fnv1a_prime() -> u64 {
    0x0100_0000_01b3
}

fn fnv1a_update_bytes(state: &mut u64, bytes: &[u8]) {
    let prime = fnv1a_prime();
    for byte in bytes {
        *state ^= u64::from(*byte);
        *state = state.wrapping_mul(prime);
    }
}

fn fnv1a_update_u64(state: &mut u64, value: u64) {
    fnv1a_update_bytes(state, &value.to_le_bytes());
}

fn fnv1a_update_i32(state: &mut u64, value: i32) {
    fnv1a_update_bytes(state, &value.to_le_bytes());
}

fn fnv1a_update_u32(state: &mut u64, value: u32) {
    fnv1a_update_bytes(state, &value.to_le_bytes());
}

fn fnv1a_update_u16(state: &mut u64, value: u16) {
    fnv1a_update_bytes(state, &value.to_le_bytes());
}

fn fnv1a_update_u8(state: &mut u64, value: u8) {
    fnv1a_update_bytes(state, &[value]);
}

fn fnv1a_update_bool(state: &mut u64, value: bool) {
    fnv1a_update_u8(state, u8::from(value));
}

fn fnv1a_update_str(state: &mut u64, text: &str) {
    fnv1a_update_u64(state, text.len() as u64);
    fnv1a_update_bytes(state, text.as_bytes());
}

fn protocol_version() -> u32 {
    200
}

fn min_gain_floor_millidb() -> i32 {
    -144_000
}

fn max_gain_ceil_millidb() -> i32 {
    24_000
}

fn neg_inf_millidb() -> i32 {
    i32::MIN
}

fn asio_gain_unity_raw() -> i32 {
    0x7fff_ffff
}

fn asio_pan_center_raw() -> i32 {
    0x4000_0000
}

fn asio_pan_max_raw() -> i32 {
    0x7fff_ffff
}

fn db_to_linear_f64(millidb: i32) -> f64 {
    if millidb <= min_gain_floor_millidb() {
        return 0.0;
    }
    let db = f64::from(millidb) / 1000.0;
    10.0_f64.powf(db / 20.0)
}

fn linear_to_millidb(linear: f64) -> i32 {
    if !linear.is_finite() || linear <= 0.0 {
        return neg_inf_millidb();
    }
    let db = 20.0 * linear.log10();
    let scaled = (db * 1000.0).round();
    if scaled <= f64::from(min_gain_floor_millidb()) {
        return neg_inf_millidb();
    }
    if scaled >= f64::from(max_gain_ceil_millidb()) {
        return max_gain_ceil_millidb();
    }
    scaled as i32
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsioMonitorError {
    EmptyName {
        field: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferSize {
        buffer_frames: u32,
    },
    InvalidChannelCount {
        label: String,
        count: u16,
    },
    InvalidGainRange {
        min_millidb: i32,
        max_millidb: i32,
    },
    GainOutOfRange {
        value_millidb: i32,
        min_millidb: i32,
        max_millidb: i32,
    },
    PanOutOfRange {
        pan_permille: i16,
    },
    ChannelOutOfBounds {
        label: String,
        channel: u16,
        limit: u16,
    },
    StereoPairOverflow {
        base_channel: u16,
        limit: u16,
    },
    StereoPairUnaligned {
        base_channel: u16,
    },
    CapabilityUnsupported {
        feature: String,
    },
    RouteCapacityExceeded {
        max_routes: u16,
    },
    DuplicateRoute {
        input: u16,
        output: u16,
    },
    RouteNotFound {
        input: u16,
        output: u16,
    },
    DuplicateTrack {
        track_id: u64,
    },
    TrackNotFound {
        track_id: u64,
    },
    TrackInputConflict {
        input: u16,
        existing_track: u64,
        incoming_track: u64,
    },
    DoubleMonitorBlocked {
        track_id: u64,
        input: u16,
        output: u16,
    },
    SnapshotVersionMismatch {
        expected: u32,
        actual: u32,
    },
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for AsioMonitorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName { field } => write!(f, "字段“{field}”不能为空。"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率 {sample_rate_hz} Hz 无效，必须大于 0。")
            }
            Self::InvalidBufferSize { buffer_frames } => {
                write!(f, "缓冲大小 {buffer_frames} 帧无效，必须大于 0。")
            }
            Self::InvalidChannelCount { label, count } => {
                write!(f, "“{label}”通道数 {count} 无效，必须大于 0。")
            }
            Self::InvalidGainRange {
                min_millidb,
                max_millidb,
            } => write!(
                f,
                "硬件增益范围非法：最小 {min_millidb} millidB，最大 {max_millidb} millidB。"
            ),
            Self::GainOutOfRange {
                value_millidb,
                min_millidb,
                max_millidb,
            } => write!(
                f,
                "增益值 {value_millidb} millidB 超出允许范围 [{min_millidb}, {max_millidb}]。"
            ),
            Self::PanOutOfRange { pan_permille } => {
                write!(f, "声像值 {pan_permille} 超出允许范围 [-1000, 1000]。")
            }
            Self::ChannelOutOfBounds {
                label,
                channel,
                limit,
            } => write!(
                f,
                "“{label}”通道索引 {channel} 越界，当前设备上限为 {limit}。"
            ),
            Self::StereoPairOverflow {
                base_channel,
                limit,
            } => write!(
                f,
                "立体声配对通道起点 {base_channel} 越界，需占用相邻两通道，设备上限为 {limit}。"
            ),
            Self::StereoPairUnaligned { base_channel } => {
                write!(f, "立体声配对起始通道 {base_channel} 必须为偶数索引。")
            }
            Self::CapabilityUnsupported { feature } => {
                write!(f, "当前 ASIO 2.0 驱动不支持硬件直接监听能力：{feature}。")
            }
            Self::RouteCapacityExceeded { max_routes } => {
                write!(f, "直接监听路由矩阵已达上限 {max_routes} 条。")
            }
            Self::DuplicateRoute { input, output } => {
                write!(f, "路由输入 {input} -> 输出 {output} 已存在。")
            }
            Self::RouteNotFound { input, output } => {
                write!(f, "未找到路由输入 {input} -> 输出 {output}。")
            }
            Self::DuplicateTrack { track_id } => {
                write!(f, "轨道编号 {track_id} 已登记。")
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到轨道编号 {track_id}。")
            }
            Self::TrackInputConflict {
                input,
                existing_track,
                incoming_track,
            } => write!(
                f,
                "物理输入通道 {input} 已被轨道 {existing_track} 独占，轨道 {incoming_track} 无法重复启用独占硬件监听。"
            ),
            Self::DoubleMonitorBlocked {
                track_id,
                input,
                output,
            } => write!(
                f,
                "轨道 {track_id} 在路径 输入 {input} -> 输出 {output} 上同时启用了硬件与软件监听，已被防双声策略拦截。"
            ),
            Self::SnapshotVersionMismatch { expected, actual } => {
                write!(f, "快照协议版本不匹配：期望 {expected}，实际 {actual}。")
            }
            Self::SnapshotChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "快照校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}。"
                )
            }
        }
    }
}

impl Error for AsioMonitorError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelIndex(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RouteKey {
    pub input: ChannelIndex,
    pub output: ChannelIndex,
}

impl RouteKey {
    pub fn new(input: ChannelIndex, output: ChannelIndex) -> Self {
        Self { input, output }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GainDb {
    millidb: i32,
}

impl GainDb {
    pub fn new(millidb: i32) -> Result<Self, AsioMonitorError> {
        if millidb == neg_inf_millidb() {
            return Ok(Self { millidb });
        }
        let min_v = min_gain_floor_millidb();
        let max_v = max_gain_ceil_millidb();
        if millidb < min_v || millidb > max_v {
            return Err(AsioMonitorError::GainOutOfRange {
                value_millidb: millidb,
                min_millidb: min_v,
                max_millidb: max_v,
            });
        }
        Ok(Self { millidb })
    }

    pub fn unity() -> Self {
        Self { millidb: 0 }
    }

    pub fn muted() -> Self {
        Self {
            millidb: neg_inf_millidb(),
        }
    }

    pub fn millidb(self) -> i32 {
        self.millidb
    }

    pub fn is_muted(self) -> bool {
        self.millidb <= min_gain_floor_millidb()
    }

    pub fn saturating_add(self, offset: Self) -> Self {
        if self.is_muted() || offset.is_muted() {
            return Self::muted();
        }
        let sum = self.millidb.saturating_add(offset.millidb);
        Self {
            millidb: sum.clamp(min_gain_floor_millidb(), max_gain_ceil_millidb()),
        }
    }

    pub fn clamp_to(self, min_gain: Self, max_gain: Self) -> (Self, bool, bool) {
        if self.is_muted() {
            return (Self::muted(), false, false);
        }
        if self.millidb < min_gain.millidb {
            return (min_gain, true, false);
        }
        if self.millidb > max_gain.millidb {
            return (max_gain, false, true);
        }
        (self, false, false)
    }

    pub fn to_asio_raw(self) -> i32 {
        if self.is_muted() {
            return 0;
        }
        let linear = db_to_linear_f64(self.millidb);
        let unity = f64::from(asio_gain_unity_raw());
        let scaled = (linear * unity).round();
        if scaled <= 0.0 {
            return 0;
        }
        if scaled >= unity {
            return asio_gain_unity_raw();
        }
        scaled as i32
    }

    pub fn from_asio_raw(raw: i32) -> Self {
        if raw <= 0 {
            return Self::muted();
        }
        let linear = f64::from(raw) / f64::from(asio_gain_unity_raw());
        Self {
            millidb: linear_to_millidb(linear),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PanPermille(i16);

impl PanPermille {
    pub fn new(value: i16) -> Result<Self, AsioMonitorError> {
        if !(-1000..=1000).contains(&value) {
            return Err(AsioMonitorError::PanOutOfRange {
                pan_permille: value,
            });
        }
        Ok(Self(value))
    }

    pub fn center() -> Self {
        Self(0)
    }

    pub fn left() -> Self {
        Self(-1000)
    }

    pub fn right() -> Self {
        Self(1000)
    }

    pub fn value(self) -> i16 {
        self.0
    }

    pub fn to_asio_raw(self) -> i32 {
        let normalized = (f64::from(self.0) + 1000.0) / 2000.0;
        let max_raw = f64::from(asio_pan_max_raw());
        let scaled = (normalized * max_raw).round();
        scaled.clamp(0.0, max_raw) as i32
    }

    pub fn from_asio_raw(raw: i32) -> Self {
        let clamped = raw.clamp(0, asio_pan_max_raw());
        let normalized = f64::from(clamped) / f64::from(asio_pan_max_raw());
        let permille = ((normalized * 2000.0) - 1000.0).round();
        Self(permille.clamp(-1000.0, 1000.0) as i16)
    }

    pub fn stereo_gains_bps(self, law: PanLaw) -> (u16, u16) {
        let t = ((f64::from(self.0) + 1000.0) / 2000.0).clamp(0.0, 1.0);
        let (left, right) = match law {
            PanLaw::Linear => (1.0 - t, t),
            PanLaw::EqualPowerMinus3Db => {
                let angle = t * core::f64::consts::FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            PanLaw::Minus4Point5Db => {
                let angle = t * core::f64::consts::FRAC_PI_2;
                (angle.cos().powf(1.5), angle.sin().powf(1.5))
            }
            PanLaw::Minus6Db => {
                let l = 1.0 - t;
                let r = t;
                (l * l, r * r)
            }
        };
        let to_bps = |v: f64| -> u16 { (v * 10_000.0).round().clamp(0.0, 10_000.0) as u16 };
        (to_bps(left), to_bps(right))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelLayout {
    Mono,
    StereoPair,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwareMonitoringMode {
    Unsupported,
    HardwareOnly,
    DriverMixer,
    FullAsio2,
}

impl HardwareMonitoringMode {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Unsupported => 0,
            Self::HardwareOnly => 1,
            Self::DriverMixer => 2,
            Self::FullAsio2 => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanLaw {
    Linear,
    EqualPowerMinus3Db,
    Minus4Point5Db,
    Minus6Db,
}

impl PanLaw {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::EqualPowerMinus3Db => 1,
            Self::Minus4Point5Db => 2,
            Self::Minus6Db => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectMonitorState {
    Off,
    On,
    OnWithAutoMute,
    HardwareErrorFallback,
}

impl DirectMonitorState {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::On => 1,
            Self::OnWithAutoMute => 2,
            Self::HardwareErrorFallback => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoftwareMonitorMode {
    Off,
    AlwaysOn,
    AutoTapeStyle,
    RecordArmOnly,
}

impl SoftwareMonitorMode {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::AlwaysOn => 1,
            Self::AutoTapeStyle => 2,
            Self::RecordArmOnly => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GainLinkMode {
    Unlinked,
    FollowTrackFader,
    FollowInputTrim,
    FollowBothSummed,
    RelativeOffset,
}

impl GainLinkMode {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Unlinked => 0,
            Self::FollowTrackFader => 1,
            Self::FollowInputTrim => 2,
            Self::FollowBothSummed => 3,
            Self::RelativeOffset => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArbitrationPolicy {
    PreferHardwareZeroLatency,
    PreferSoftwareForEffects,
    StrictExclusive,
    AllowUserOverride,
}

impl ArbitrationPolicy {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::PreferHardwareZeroLatency => 0,
            Self::PreferSoftwareForEffects => 1,
            Self::StrictExclusive => 2,
            Self::AllowUserOverride => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoubleMonitorAction {
    MuteSoftware,
    MuteHardware,
    AllowLayered,
    BlockAndError,
    Inactive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArbitrationReason {
    HardwareUnsupportedFallback,
    HardwareErrorFallback,
    SoftwareNotRequested,
    HardwareZeroLatencyPreferred,
    SoftwarePreferredForInsertEffects,
    AutoTapeStylePlaybackMuted,
    StrictExclusiveHardwareKept,
    UserOverrideAllowedDual,
    NoMonitorActive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteOrigin {
    Manual,
    TrackAutoBind,
    CueMixSend,
    TalkbackOverride,
}

impl RouteOrigin {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Manual => 0,
            Self::TrackAutoBind => 1,
            Self::CueMixSend => 2,
            Self::TalkbackOverride => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioHardwareCaps {
    pub driver_name: String,
    pub input_count: u16,
    pub output_count: u16,
    pub mode: HardwareMonitoringMode,
    pub can_input_monitor: bool,
    pub can_input_gain: bool,
    pub can_output_gain: bool,
    pub can_output_pan: bool,
    pub max_routes: u16,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub input_latency_frames: u32,
    pub output_latency_frames: u32,
    pub min_gain_millidb: i32,
    pub max_gain_millidb: i32,
    pub supports_stereo_link: bool,
}

impl AsioHardwareCaps {
    pub fn validate(&self) -> Result<(), AsioMonitorError> {
        if self.driver_name.trim().is_empty() {
            return Err(AsioMonitorError::EmptyName {
                field: String::from("driver_name"),
            });
        }
        if self.input_count == 0 {
            return Err(AsioMonitorError::InvalidChannelCount {
                label: String::from("输入通道"),
                count: 0,
            });
        }
        if self.output_count == 0 {
            return Err(AsioMonitorError::InvalidChannelCount {
                label: String::from("输出通道"),
                count: 0,
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(AsioMonitorError::InvalidSampleRate { sample_rate_hz: 0 });
        }
        if self.buffer_frames == 0 {
            return Err(AsioMonitorError::InvalidBufferSize { buffer_frames: 0 });
        }
        if self.min_gain_millidb >= self.max_gain_millidb
            || self.min_gain_millidb < min_gain_floor_millidb()
            || self.max_gain_millidb > max_gain_ceil_millidb()
        {
            return Err(AsioMonitorError::InvalidGainRange {
                min_millidb: self.min_gain_millidb,
                max_millidb: self.max_gain_millidb,
            });
        }
        Ok(())
    }

    pub fn supports_direct_monitoring(&self) -> bool {
        self.mode != HardwareMonitoringMode::Unsupported && self.can_input_monitor
    }

    pub fn round_trip_latency_frames(&self) -> u32 {
        self.input_latency_frames
            .saturating_add(self.output_latency_frames)
            .saturating_add(self.buffer_frames.saturating_mul(2))
    }

    pub fn round_trip_latency_us(&self) -> u32 {
        let frames = u64::from(self.round_trip_latency_frames());
        let sr = u64::from(self.sample_rate_hz.max(1));
        ((frames.saturating_mul(1_000_000)) / sr) as u32
    }

    pub fn check_channel_bounds(
        &self,
        input: ChannelIndex,
        output: ChannelIndex,
        layout: ChannelLayout,
    ) -> Result<(), AsioMonitorError> {
        if input.0 >= self.input_count {
            return Err(AsioMonitorError::ChannelOutOfBounds {
                label: String::from("输入"),
                channel: input.0,
                limit: self.input_count,
            });
        }
        if output.0 >= self.output_count {
            return Err(AsioMonitorError::ChannelOutOfBounds {
                label: String::from("输出"),
                channel: output.0,
                limit: self.output_count,
            });
        }
        if layout == ChannelLayout::StereoPair {
            if !input.0.is_multiple_of(2) {
                return Err(AsioMonitorError::StereoPairUnaligned {
                    base_channel: input.0,
                });
            }
            if !output.0.is_multiple_of(2) {
                return Err(AsioMonitorError::StereoPairUnaligned {
                    base_channel: output.0,
                });
            }
            if input.0.saturating_add(1) >= self.input_count {
                return Err(AsioMonitorError::StereoPairOverflow {
                    base_channel: input.0,
                    limit: self.input_count,
                });
            }
            if output.0.saturating_add(1) >= self.output_count {
                return Err(AsioMonitorError::StereoPairOverflow {
                    base_channel: output.0,
                    limit: self.output_count,
                });
            }
        }
        Ok(())
    }

    pub fn gain_bounds(&self) -> (GainDb, GainDb) {
        (
            GainDb {
                millidb: self.min_gain_millidb,
            },
            GainDb {
                millidb: self.max_gain_millidb,
            },
        )
    }

    pub fn standard_full_asio2(driver_name: &str, inputs: u16, outputs: u16) -> Self {
        Self {
            driver_name: String::from(driver_name),
            input_count: inputs,
            output_count: outputs,
            mode: HardwareMonitoringMode::FullAsio2,
            can_input_monitor: true,
            can_input_gain: true,
            can_output_gain: true,
            can_output_pan: true,
            max_routes: 128,
            sample_rate_hz: 48_000,
            buffer_frames: 128,
            input_latency_frames: 32,
            output_latency_frames: 32,
            min_gain_millidb: -96_000,
            max_gain_millidb: 0,
            supports_stereo_link: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsioMonitorCommand {
    pub input: i32,
    pub output: i32,
    pub gain: i32,
    pub state: i32,
    pub pan: i32,
}

impl AsioMonitorCommand {
    pub fn from_route(route: &DirectMonitorRoute, active: bool) -> Self {
        let effective_gain = if active && route.enabled && !route.mute {
            route.gain.saturating_add(route.hw_output_gain_offset)
        } else {
            GainDb::muted()
        };
        Self {
            input: i32::from(route.key.input.0),
            output: i32::from(route.key.output.0),
            gain: effective_gain.to_asio_raw(),
            state: i32::from(active && route.enabled && !route.mute),
            pan: route.pan.to_asio_raw(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectMonitorRoute {
    pub key: RouteKey,
    pub enabled: bool,
    pub gain: GainDb,
    pub pan: PanPermille,
    pub phase_invert: bool,
    pub mute: bool,
    pub solo: bool,
    pub origin: RouteOrigin,
    pub linked_track: Option<TrackId>,
    pub hw_output_gain_offset: GainDb,
    pub priority: u8,
}

impl DirectMonitorRoute {
    pub fn new(key: RouteKey, origin: RouteOrigin) -> Self {
        Self {
            key,
            enabled: true,
            gain: GainDb::unity(),
            pan: PanPermille::center(),
            phase_invert: false,
            mute: false,
            solo: false,
            origin,
            linked_track: None,
            hw_output_gain_offset: GainDb::unity(),
            priority: 100,
        }
    }

    pub fn effective_gain(&self, any_solo: bool, output_muted: bool) -> GainDb {
        if !self.enabled || self.mute || output_muted {
            return GainDb::muted();
        }
        if any_solo && !self.solo {
            return GainDb::muted();
        }
        self.gain.saturating_add(self.hw_output_gain_offset)
    }

    pub fn stereo_levels_bps(&self, law: PanLaw, any_solo: bool, output_muted: bool) -> (u16, u16) {
        let gain = self.effective_gain(any_solo, output_muted);
        if gain.is_muted() {
            return (0, 0);
        }
        let lin = db_to_linear_f64(gain.millidb()).min(4.0);
        let (pl, pr) = self.pan.stereo_gains_bps(law);
        let scale = |p: u16| -> u16 { (f64::from(p) * lin).round().clamp(0.0, 40_000.0) as u16 };
        (scale(pl), scale(pr))
    }

    fn update_checksum(&self, state: &mut u64) {
        fnv1a_update_u16(state, self.key.input.0);
        fnv1a_update_u16(state, self.key.output.0);
        fnv1a_update_bool(state, self.enabled);
        fnv1a_update_i32(state, self.gain.millidb());
        fnv1a_update_i32(state, i32::from(self.pan.value()));
        fnv1a_update_bool(state, self.phase_invert);
        fnv1a_update_bool(state, self.mute);
        fnv1a_update_bool(state, self.solo);
        fnv1a_update_u8(state, self.origin.as_u8());
        match self.linked_track {
            Some(id) => {
                fnv1a_update_bool(state, true);
                fnv1a_update_u64(state, id.0);
            }
            None => fnv1a_update_bool(state, false),
        }
        fnv1a_update_i32(state, self.hw_output_gain_offset.millidb());
        fnv1a_update_u8(state, self.priority);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DirectMonitorMatrix {
    routes: BTreeMap<RouteKey, DirectMonitorRoute>,
    muted_outputs: BTreeSet<ChannelIndex>,
}

impl DirectMonitorMatrix {
    pub fn new() -> Self {
        Self {
            routes: BTreeMap::new(),
            muted_outputs: BTreeSet::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.routes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.routes.is_empty()
    }

    pub fn routes(&self) -> &BTreeMap<RouteKey, DirectMonitorRoute> {
        &self.routes
    }

    pub fn get(&self, key: RouteKey) -> Option<&DirectMonitorRoute> {
        self.routes.get(&key)
    }

    pub fn any_solo(&self) -> bool {
        self.routes.values().any(|r| r.enabled && r.solo)
    }

    pub fn set_output_mute(&mut self, output: ChannelIndex, muted: bool) {
        if muted {
            self.muted_outputs.insert(output);
        } else {
            self.muted_outputs.remove(&output);
        }
    }

    pub fn is_output_muted(&self, output: ChannelIndex) -> bool {
        self.muted_outputs.contains(&output)
    }

    pub fn insert_route(
        &mut self,
        caps: &AsioHardwareCaps,
        route: DirectMonitorRoute,
    ) -> Result<(), AsioMonitorError> {
        if !caps.supports_direct_monitoring() {
            return Err(AsioMonitorError::CapabilityUnsupported {
                feature: String::from("kAsioCanInputMonitor"),
            });
        }
        caps.check_channel_bounds(route.key.input, route.key.output, ChannelLayout::Mono)?;
        if !caps.can_output_pan && route.pan.value() != 0 {
            return Err(AsioMonitorError::CapabilityUnsupported {
                feature: String::from("kAsioCanOutputPan"),
            });
        }
        if !caps.can_output_gain && route.gain.millidb() != 0 && !route.gain.is_muted() {
            return Err(AsioMonitorError::CapabilityUnsupported {
                feature: String::from("kAsioCanOutputGain"),
            });
        }
        if self.routes.contains_key(&route.key) {
            return Err(AsioMonitorError::DuplicateRoute {
                input: route.key.input.0,
                output: route.key.output.0,
            });
        }
        if self.routes.len() >= usize::from(caps.max_routes) {
            return Err(AsioMonitorError::RouteCapacityExceeded {
                max_routes: caps.max_routes,
            });
        }
        self.routes.insert(route.key, route);
        Ok(())
    }

    pub fn insert_stereo_pair(
        &mut self,
        caps: &AsioHardwareCaps,
        input_left: ChannelIndex,
        output_left: ChannelIndex,
        gain: GainDb,
        origin: RouteOrigin,
        linked_track: Option<TrackId>,
    ) -> Result<(RouteKey, RouteKey), AsioMonitorError> {
        if !caps.supports_stereo_link {
            return Err(AsioMonitorError::CapabilityUnsupported {
                feature: String::from("立体声硬件链路配对"),
            });
        }
        caps.check_channel_bounds(input_left, output_left, ChannelLayout::StereoPair)?;
        let key_l = RouteKey::new(input_left, output_left);
        let key_r = RouteKey::new(
            ChannelIndex(input_left.0 + 1),
            ChannelIndex(output_left.0 + 1),
        );
        if self.routes.contains_key(&key_l) {
            return Err(AsioMonitorError::DuplicateRoute {
                input: key_l.input.0,
                output: key_l.output.0,
            });
        }
        if self.routes.contains_key(&key_r) {
            return Err(AsioMonitorError::DuplicateRoute {
                input: key_r.input.0,
                output: key_r.output.0,
            });
        }
        if self.routes.len().saturating_add(2) > usize::from(caps.max_routes) {
            return Err(AsioMonitorError::RouteCapacityExceeded {
                max_routes: caps.max_routes,
            });
        }
        let mut route_l = DirectMonitorRoute::new(key_l, origin);
        route_l.gain = gain;
        route_l.pan = PanPermille::left();
        route_l.linked_track = linked_track;
        let mut route_r = DirectMonitorRoute::new(key_r, origin);
        route_r.gain = gain;
        route_r.pan = PanPermille::right();
        route_r.linked_track = linked_track;
        self.routes.insert(key_l, route_l);
        self.routes.insert(key_r, route_r);
        Ok((key_l, key_r))
    }

    pub fn upsert_route_internal(&mut self, route: DirectMonitorRoute) {
        self.routes.insert(route.key, route);
    }

    pub fn remove_route(&mut self, key: RouteKey) -> Result<DirectMonitorRoute, AsioMonitorError> {
        self.routes
            .remove(&key)
            .ok_or(AsioMonitorError::RouteNotFound {
                input: key.input.0,
                output: key.output.0,
            })
    }

    pub fn plan_command_diff(&self, previous: &Self) -> Vec<AsioMonitorCommand> {
        let any_solo_now = self.any_solo();
        let any_solo_prev = previous.any_solo();
        let mut commands = Vec::new();
        for (key, route) in &self.routes {
            let now_active = route.enabled
                && !route.mute
                && !self.is_output_muted(key.output)
                && (!any_solo_now || route.solo);
            let now_cmd = AsioMonitorCommand::from_route(route, now_active);
            let changed = match previous.routes.get(key) {
                None => true,
                Some(old) => {
                    let old_active = old.enabled
                        && !old.mute
                        && !previous.is_output_muted(key.output)
                        && (!any_solo_prev || old.solo);
                    let old_cmd = AsioMonitorCommand::from_route(old, old_active);
                    old_cmd != now_cmd
                }
            };
            if changed {
                commands.push(now_cmd);
            }
        }
        for key in previous.routes.keys() {
            if !self.routes.contains_key(key) {
                commands.push(AsioMonitorCommand {
                    input: i32::from(key.input.0),
                    output: i32::from(key.output.0),
                    gain: 0,
                    state: 0,
                    pan: asio_pan_center_raw(),
                });
            }
        }
        commands
    }

    pub fn checksum(&self) -> u64 {
        let mut state = fnv1a_offset_basis();
        fnv1a_update_u64(&mut state, self.routes.len() as u64);
        for route in self.routes.values() {
            route.update_checksum(&mut state);
        }
        fnv1a_update_u64(&mut state, self.muted_outputs.len() as u64);
        for out in &self.muted_outputs {
            fnv1a_update_u16(&mut state, out.0);
        }
        state
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackMonitorBinding {
    pub track_id: TrackId,
    pub name: String,
    pub input_channel: ChannelIndex,
    pub layout: ChannelLayout,
    pub output_channel: ChannelIndex,
    pub fader_gain: GainDb,
    pub input_trim: GainDb,
    pub pan: PanPermille,
    pub mute: bool,
    pub solo: bool,
    pub record_armed: bool,
    pub input_monitoring_requested: bool,
    pub has_low_latency_insert_chain: bool,
    pub direct_monitor_state: DirectMonitorState,
    pub software_monitor_mode: SoftwareMonitorMode,
    pub transport_rolling: bool,
    pub is_punch_in: bool,
    pub gain_link_mode: GainLinkMode,
    pub relative_offset: GainDb,
    pub user_override_double_monitor: bool,
}

impl TrackMonitorBinding {
    pub fn compute_linked_gain(&self, caps: &AsioHardwareCaps) -> GainLinkageResult {
        let (min_hw, max_hw) = caps.gain_bounds();
        let raw = match self.gain_link_mode {
            GainLinkMode::Unlinked => GainDb::unity(),
            GainLinkMode::FollowTrackFader => self.fader_gain,
            GainLinkMode::FollowInputTrim => self.input_trim,
            GainLinkMode::FollowBothSummed => self.fader_gain.saturating_add(self.input_trim),
            GainLinkMode::RelativeOffset => self.fader_gain.saturating_add(self.relative_offset),
        };
        let (clamped, clamped_low, clamped_high) = raw.clamp_to(min_hw, max_hw);
        let delta_millidb = if raw.is_muted() || clamped.is_muted() {
            0
        } else {
            clamped.millidb().saturating_sub(raw.millidb())
        };
        GainLinkageResult {
            track_id: self.track_id,
            requested_gain: raw,
            applied_gain: clamped,
            clamped_low,
            clamped_high,
            delta_millidb,
        }
    }

    fn wants_software_monitor(&self) -> bool {
        match self.software_monitor_mode {
            SoftwareMonitorMode::Off => false,
            SoftwareMonitorMode::AlwaysOn => true,
            SoftwareMonitorMode::RecordArmOnly => {
                self.record_armed || self.input_monitoring_requested
            }
            SoftwareMonitorMode::AutoTapeStyle => {
                if !self.record_armed && !self.input_monitoring_requested {
                    return false;
                }
                if !self.transport_rolling {
                    return true;
                }
                self.is_punch_in
            }
        }
    }

    fn update_checksum(&self, state: &mut u64) {
        fnv1a_update_u64(state, self.track_id.0);
        fnv1a_update_str(state, &self.name);
        fnv1a_update_u16(state, self.input_channel.0);
        fnv1a_update_u8(state, u8::from(self.layout == ChannelLayout::StereoPair));
        fnv1a_update_u16(state, self.output_channel.0);
        fnv1a_update_i32(state, self.fader_gain.millidb());
        fnv1a_update_i32(state, self.input_trim.millidb());
        fnv1a_update_i32(state, i32::from(self.pan.value()));
        fnv1a_update_bool(state, self.mute);
        fnv1a_update_bool(state, self.solo);
        fnv1a_update_bool(state, self.record_armed);
        fnv1a_update_bool(state, self.input_monitoring_requested);
        fnv1a_update_bool(state, self.has_low_latency_insert_chain);
        fnv1a_update_u8(state, self.direct_monitor_state.as_u8());
        fnv1a_update_u8(state, self.software_monitor_mode.as_u8());
        fnv1a_update_bool(state, self.transport_rolling);
        fnv1a_update_bool(state, self.is_punch_in);
        fnv1a_update_u8(state, self.gain_link_mode.as_u8());
        fnv1a_update_i32(state, self.relative_offset.millidb());
        fnv1a_update_bool(state, self.user_override_double_monitor);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GainLinkageResult {
    pub track_id: TrackId,
    pub requested_gain: GainDb,
    pub applied_gain: GainDb,
    pub clamped_low: bool,
    pub clamped_high: bool,
    pub delta_millidb: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArbitrationDecision {
    pub track_id: TrackId,
    pub hw_monitor_active: bool,
    pub sw_monitor_active: bool,
    pub action: DoubleMonitorAction,
    pub reason: ArbitrationReason,
    pub estimated_comb_delay_us: u32,
    pub explanation_zh: String,
}

pub fn arbitrate_track_monitor(
    track: &TrackMonitorBinding,
    caps: &AsioHardwareCaps,
    policy: ArbitrationPolicy,
) -> Result<ArbitrationDecision, AsioMonitorError> {
    let hw_requested = track.direct_monitor_state != DirectMonitorState::Off;
    let sw_requested = track.wants_software_monitor();
    let hw_available = caps.supports_direct_monitoring()
        && track.direct_monitor_state != DirectMonitorState::HardwareErrorFallback;

    if !hw_requested && !sw_requested {
        return Ok(ArbitrationDecision {
            track_id: track.track_id,
            hw_monitor_active: false,
            sw_monitor_active: false,
            action: DoubleMonitorAction::Inactive,
            reason: ArbitrationReason::NoMonitorActive,
            estimated_comb_delay_us: 0,
            explanation_zh: String::from("硬件与软件监听均未启用。"),
        });
    }

    if track.direct_monitor_state == DirectMonitorState::HardwareErrorFallback {
        return Ok(ArbitrationDecision {
            track_id: track.track_id,
            hw_monitor_active: false,
            sw_monitor_active: sw_requested || hw_requested,
            action: DoubleMonitorAction::MuteHardware,
            reason: ArbitrationReason::HardwareErrorFallback,
            estimated_comb_delay_us: 0,
            explanation_zh: String::from("硬件直接监听发生异常，已自动回退至软件监听。"),
        });
    }

    if hw_requested && !hw_available {
        return Ok(ArbitrationDecision {
            track_id: track.track_id,
            hw_monitor_active: false,
            sw_monitor_active: true,
            action: DoubleMonitorAction::MuteHardware,
            reason: ArbitrationReason::HardwareUnsupportedFallback,
            estimated_comb_delay_us: 0,
            explanation_zh: String::from(
                "当前驱动不支持 ASIO 2.0 硬件直接监听，已回退至软件监听。",
            ),
        });
    }

    if hw_requested && !sw_requested {
        let reason = if track.software_monitor_mode == SoftwareMonitorMode::AutoTapeStyle
            && track.transport_rolling
            && !track.is_punch_in
        {
            ArbitrationReason::AutoTapeStylePlaybackMuted
        } else {
            ArbitrationReason::SoftwareNotRequested
        };
        return Ok(ArbitrationDecision {
            track_id: track.track_id,
            hw_monitor_active: true,
            sw_monitor_active: false,
            action: DoubleMonitorAction::MuteSoftware,
            reason,
            estimated_comb_delay_us: 0,
            explanation_zh: String::from("仅启用硬件零延迟直接监听，无双声风险。"),
        });
    }

    if !hw_requested && sw_requested {
        return Ok(ArbitrationDecision {
            track_id: track.track_id,
            hw_monitor_active: false,
            sw_monitor_active: true,
            action: DoubleMonitorAction::MuteHardware,
            reason: ArbitrationReason::SoftwareNotRequested,
            estimated_comb_delay_us: 0,
            explanation_zh: String::from("仅启用 DAW 软件监听，无双声风险。"),
        });
    }

    if policy == ArbitrationPolicy::AllowUserOverride && track.user_override_double_monitor {
        return Ok(ArbitrationDecision {
            track_id: track.track_id,
            hw_monitor_active: true,
            sw_monitor_active: true,
            action: DoubleMonitorAction::AllowLayered,
            reason: ArbitrationReason::UserOverrideAllowedDual,
            estimated_comb_delay_us: caps.round_trip_latency_us(),
            explanation_zh: String::from("用户显式覆盖防双声保护，允许硬件与软件监听叠加。"),
        });
    }

    match policy {
        ArbitrationPolicy::PreferHardwareZeroLatency => Ok(ArbitrationDecision {
            track_id: track.track_id,
            hw_monitor_active: true,
            sw_monitor_active: false,
            action: DoubleMonitorAction::MuteSoftware,
            reason: ArbitrationReason::HardwareZeroLatencyPreferred,
            estimated_comb_delay_us: 0,
            explanation_zh: String::from(
                "优先硬件零延迟监听，已自动静音软件监听路径以防止梳状滤波双声。",
            ),
        }),
        ArbitrationPolicy::PreferSoftwareForEffects => {
            if track.has_low_latency_insert_chain {
                Ok(ArbitrationDecision {
                    track_id: track.track_id,
                    hw_monitor_active: false,
                    sw_monitor_active: true,
                    action: DoubleMonitorAction::MuteHardware,
                    reason: ArbitrationReason::SoftwarePreferredForInsertEffects,
                    estimated_comb_delay_us: 0,
                    explanation_zh: String::from(
                        "检测到轨道挂载效果器链，已切换至软件监听并静音硬件直通。",
                    ),
                })
            } else {
                Ok(ArbitrationDecision {
                    track_id: track.track_id,
                    hw_monitor_active: true,
                    sw_monitor_active: false,
                    action: DoubleMonitorAction::MuteSoftware,
                    reason: ArbitrationReason::HardwareZeroLatencyPreferred,
                    estimated_comb_delay_us: 0,
                    explanation_zh: String::from(
                        "轨道无插入效果器，优先保留硬件零延迟监听并静音软件路径。",
                    ),
                })
            }
        }
        ArbitrationPolicy::StrictExclusive => Err(AsioMonitorError::DoubleMonitorBlocked {
            track_id: track.track_id.0,
            input: track.input_channel.0,
            output: track.output_channel.0,
        }),
        ArbitrationPolicy::AllowUserOverride => Ok(ArbitrationDecision {
            track_id: track.track_id,
            hw_monitor_active: true,
            sw_monitor_active: false,
            action: DoubleMonitorAction::MuteSoftware,
            reason: ArbitrationReason::StrictExclusiveHardwareKept,
            estimated_comb_delay_us: 0,
            explanation_zh: String::from("未开启显式叠加覆盖，已静音软件监听以保持零延迟单路径。"),
        }),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconcileOutcome {
    pub decisions: Vec<ArbitrationDecision>,
    pub gain_links: Vec<GainLinkageResult>,
    pub commands: Vec<AsioMonitorCommand>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixAuditReport {
    pub total_routes: usize,
    pub active_routes: usize,
    pub tracked_bindings: usize,
    pub clamped_routes: usize,
    pub double_monitor_active_count: usize,
    pub shared_input_conflict_count: usize,
    pub worst_comb_delay_us: u32,
    pub health_score_bps: u16,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineSnapshot {
    pub version: u32,
    pub checksum: u64,
    pub caps: AsioHardwareCaps,
    pub policy: ArbitrationPolicy,
    pub pan_law: PanLaw,
    pub talkback_active: bool,
    pub matrix: DirectMonitorMatrix,
    pub tracks: BTreeMap<TrackId, TrackMonitorBinding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioDirectMonitorEngine {
    pub caps: AsioHardwareCaps,
    pub policy: ArbitrationPolicy,
    pub pan_law: PanLaw,
    pub talkback_active: bool,
    pub matrix: DirectMonitorMatrix,
    tracks: BTreeMap<TrackId, TrackMonitorBinding>,
}

impl AsioDirectMonitorEngine {
    pub fn new(
        caps: AsioHardwareCaps,
        policy: ArbitrationPolicy,
        pan_law: PanLaw,
    ) -> Result<Self, AsioMonitorError> {
        caps.validate()?;
        Ok(Self {
            caps,
            policy,
            pan_law,
            talkback_active: false,
            matrix: DirectMonitorMatrix::new(),
            tracks: BTreeMap::new(),
        })
    }

    pub fn tracks(&self) -> &BTreeMap<TrackId, TrackMonitorBinding> {
        &self.tracks
    }

    pub fn register_track(&mut self, binding: TrackMonitorBinding) -> Result<(), AsioMonitorError> {
        if binding.name.trim().is_empty() {
            return Err(AsioMonitorError::EmptyName {
                field: String::from("track.name"),
            });
        }
        self.caps.check_channel_bounds(
            binding.input_channel,
            binding.output_channel,
            binding.layout,
        )?;
        if self.tracks.contains_key(&binding.track_id) {
            return Err(AsioMonitorError::DuplicateTrack {
                track_id: binding.track_id.0,
            });
        }
        self.tracks.insert(binding.track_id, binding);
        Ok(())
    }

    pub fn update_track_fader(
        &mut self,
        track_id: TrackId,
        fader_gain: GainDb,
    ) -> Result<(), AsioMonitorError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(AsioMonitorError::TrackNotFound {
                track_id: track_id.0,
            })?;
        track.fader_gain = fader_gain;
        Ok(())
    }

    pub fn set_track_record_armed(
        &mut self,
        track_id: TrackId,
        armed: bool,
    ) -> Result<(), AsioMonitorError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(AsioMonitorError::TrackNotFound {
                track_id: track_id.0,
            })?;
        track.record_armed = armed;
        Ok(())
    }

    pub fn find_shared_input_conflicts(&self) -> Vec<(ChannelIndex, TrackId, TrackId)> {
        let mut owner: BTreeMap<ChannelIndex, TrackId> = BTreeMap::new();
        let mut conflicts = Vec::new();
        for track in self.tracks.values() {
            if track.direct_monitor_state == DirectMonitorState::Off {
                continue;
            }
            let channels = match track.layout {
                ChannelLayout::Mono => vec![track.input_channel],
                ChannelLayout::StereoPair => vec![
                    track.input_channel,
                    ChannelIndex(track.input_channel.0.saturating_add(1)),
                ],
            };
            for ch in channels {
                if let Some(existing) = owner.get(&ch) {
                    conflicts.push((ch, *existing, track.track_id));
                } else {
                    owner.insert(ch, track.track_id);
                }
            }
        }
        conflicts
    }

    pub fn reconcile(&mut self) -> Result<ReconcileOutcome, AsioMonitorError> {
        if self.policy == ArbitrationPolicy::StrictExclusive {
            if let Some((ch, existing, incoming)) =
                self.find_shared_input_conflicts().into_iter().next()
            {
                return Err(AsioMonitorError::TrackInputConflict {
                    input: ch.0,
                    existing_track: existing.0,
                    incoming_track: incoming.0,
                });
            }
        }

        let previous_matrix = self.matrix.clone();
        let mut decisions = Vec::with_capacity(self.tracks.len());
        let mut gain_links = Vec::with_capacity(self.tracks.len());

        for track in self.tracks.values() {
            let decision = arbitrate_track_monitor(track, &self.caps, self.policy)?;
            let link = track.compute_linked_gain(&self.caps);

            let pairs: Vec<(ChannelIndex, ChannelIndex, PanPermille)> = match track.layout {
                ChannelLayout::Mono => {
                    vec![(track.input_channel, track.output_channel, track.pan)]
                }
                ChannelLayout::StereoPair => vec![
                    (
                        track.input_channel,
                        track.output_channel,
                        PanPermille::left(),
                    ),
                    (
                        ChannelIndex(track.input_channel.0 + 1),
                        ChannelIndex(track.output_channel.0 + 1),
                        PanPermille::right(),
                    ),
                ],
            };

            for (inp, out, pan) in pairs {
                let key = RouteKey::new(inp, out);
                let mut route = DirectMonitorRoute::new(key, RouteOrigin::TrackAutoBind);
                route.enabled = decision.hw_monitor_active;
                route.gain = if decision.hw_monitor_active {
                    link.applied_gain
                } else {
                    GainDb::muted()
                };
                route.pan = if self.caps.can_output_pan {
                    pan
                } else {
                    PanPermille::center()
                };
                route.mute = track.mute || !decision.hw_monitor_active;
                route.solo = track.solo;
                route.linked_track = Some(track.track_id);
                if self.talkback_active && route.origin != RouteOrigin::TalkbackOverride {
                    route.hw_output_gain_offset = GainDb { millidb: -12_000 };
                }
                self.matrix.upsert_route_internal(route);
            }

            decisions.push(decision);
            gain_links.push(link);
        }

        let commands = self.matrix.plan_command_diff(&previous_matrix);
        Ok(ReconcileOutcome {
            decisions,
            gain_links,
            commands,
        })
    }

    pub fn audit(&self) -> MatrixAuditReport {
        let any_solo = self.matrix.any_solo();
        let active_routes = self
            .matrix
            .routes()
            .values()
            .filter(|r| {
                !r.effective_gain(any_solo, self.matrix.is_output_muted(r.key.output))
                    .is_muted()
            })
            .count();
        let mut clamped_routes = 0usize;
        let mut double_monitor_active_count = 0usize;
        let mut worst_comb_delay_us = 0u32;

        for track in self.tracks.values() {
            let link = track.compute_linked_gain(&self.caps);
            if link.clamped_low || link.clamped_high {
                clamped_routes = clamped_routes.saturating_add(1);
            }
            if let Ok(decision) = arbitrate_track_monitor(track, &self.caps, self.policy)
                && decision.hw_monitor_active
                && decision.sw_monitor_active
            {
                double_monitor_active_count = double_monitor_active_count.saturating_add(1);
                if decision.estimated_comb_delay_us > worst_comb_delay_us {
                    worst_comb_delay_us = decision.estimated_comb_delay_us;
                }
            }
        }

        let shared_input_conflict_count = self.find_shared_input_conflicts().len();
        let mut penalty = 0u32;
        penalty =
            penalty.saturating_add((double_monitor_active_count as u32).saturating_mul(2_500));
        penalty =
            penalty.saturating_add((shared_input_conflict_count as u32).saturating_mul(2_000));
        penalty = penalty.saturating_add((clamped_routes as u32).saturating_mul(500));
        let health_score_bps = 10_000u32.saturating_sub(penalty) as u16;

        let summary_zh = format!(
            "路由总数 {} 条（激活 {} 条），轨道绑定 {} 条，增益钳制 {} 条，双声风险 {} 处，输入冲突 {} 处，健康评分 {} bps。",
            self.matrix.len(),
            active_routes,
            self.tracks.len(),
            clamped_routes,
            double_monitor_active_count,
            shared_input_conflict_count,
            health_score_bps
        );

        MatrixAuditReport {
            total_routes: self.matrix.len(),
            active_routes,
            tracked_bindings: self.tracks.len(),
            clamped_routes,
            double_monitor_active_count,
            shared_input_conflict_count,
            worst_comb_delay_us,
            health_score_bps,
            summary_zh,
        }
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut state = fnv1a_offset_basis();
        fnv1a_update_u32(&mut state, protocol_version());
        fnv1a_update_str(&mut state, &self.caps.driver_name);
        fnv1a_update_u16(&mut state, self.caps.input_count);
        fnv1a_update_u16(&mut state, self.caps.output_count);
        fnv1a_update_u8(&mut state, self.caps.mode.as_u8());
        fnv1a_update_bool(&mut state, self.caps.can_input_monitor);
        fnv1a_update_bool(&mut state, self.caps.can_input_gain);
        fnv1a_update_bool(&mut state, self.caps.can_output_gain);
        fnv1a_update_bool(&mut state, self.caps.can_output_pan);
        fnv1a_update_u16(&mut state, self.caps.max_routes);
        fnv1a_update_u32(&mut state, self.caps.sample_rate_hz);
        fnv1a_update_u32(&mut state, self.caps.buffer_frames);
        fnv1a_update_u32(&mut state, self.caps.input_latency_frames);
        fnv1a_update_u32(&mut state, self.caps.output_latency_frames);
        fnv1a_update_i32(&mut state, self.caps.min_gain_millidb);
        fnv1a_update_i32(&mut state, self.caps.max_gain_millidb);
        fnv1a_update_bool(&mut state, self.caps.supports_stereo_link);
        fnv1a_update_u8(&mut state, self.policy.as_u8());
        fnv1a_update_u8(&mut state, self.pan_law.as_u8());
        fnv1a_update_bool(&mut state, self.talkback_active);
        fnv1a_update_u64(&mut state, self.matrix.checksum());
        fnv1a_update_u64(&mut state, self.tracks.len() as u64);
        for track in self.tracks.values() {
            track.update_checksum(&mut state);
        }
        state
    }

    pub fn export_snapshot(&self) -> EngineSnapshot {
        EngineSnapshot {
            version: protocol_version(),
            checksum: self.compute_checksum(),
            caps: self.caps.clone(),
            policy: self.policy,
            pan_law: self.pan_law,
            talkback_active: self.talkback_active,
            matrix: self.matrix.clone(),
            tracks: self.tracks.clone(),
        }
    }

    pub fn restore_snapshot(snapshot: EngineSnapshot) -> Result<Self, AsioMonitorError> {
        let expected_version = protocol_version();
        if snapshot.version != expected_version {
            return Err(AsioMonitorError::SnapshotVersionMismatch {
                expected: expected_version,
                actual: snapshot.version,
            });
        }
        snapshot.caps.validate()?;
        let engine = Self {
            caps: snapshot.caps,
            policy: snapshot.policy,
            pan_law: snapshot.pan_law,
            talkback_active: snapshot.talkback_active,
            matrix: snapshot.matrix,
            tracks: snapshot.tracks,
        };
        let actual = engine.compute_checksum();
        if actual != snapshot.checksum {
            return Err(AsioMonitorError::SnapshotChecksumMismatch {
                expected: snapshot.checksum,
                actual,
            });
        }
        Ok(engine)
    }
}

#[cfg(test)]
mod tests;
