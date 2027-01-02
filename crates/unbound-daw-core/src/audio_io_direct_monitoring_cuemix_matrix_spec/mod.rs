use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_INPUT_CHANNELS: usize = 128;
const MAX_CUE_BUSES: usize = 32;
const MAX_SNAPSHOTS: usize = 64;
const MAX_AUDIT_ENTRIES: usize = 256;
const MAX_NAME_LEN: usize = 64;
const MIN_SAMPLE_RATE_HZ: u32 = 22_050;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_BUFFER_SAMPLES: u32 = 16_384;
const MAX_HARDWARE_DSP_SAMPLES: u32 = 1_024;
const MAX_CONVERTER_SAMPLES: u32 = 2_048;
const MIN_GAIN_DB: f64 = -120.0;
const MAX_GAIN_DB: f64 = 12.0;
const MIN_PAN: f64 = -1.0;
const MAX_PAN: f64 = 1.0;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 400.0;
const MAX_BEATS_PER_BAR: u8 = 32;
const MAX_COUNT_IN_BARS: u8 = 16;
const MAX_PRE_ROLL_BARS: u8 = 16;
const MAX_FADE_MS: f64 = 500.0;
const MAX_THRESHOLD_MS: f64 = 100.0;
const MAX_HYSTERESIS_MS: f64 = 20.0;
const DEFAULT_DIM_DB: f64 = -18.0;
const SILENCE_LINEAR_EPS: f64 = 1e-6;
const MIN_ECHO_RISK_DIFF_MS: f64 = 0.5;
const CRITICAL_ECHO_RISK_DIFF_MS: f64 = 4.0;
const SOFT_LIMIT_KNEE_DB: f64 = 3.0;
const DEFAULT_LIMITER_CEILING_DBFS: f64 = -0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InputChannelId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CueBusId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DeviceId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MatrixRouteId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelFormat {
    Mono,
    StereoLinked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectMonitorMode {
    Off,
    HardwareDirect,
    SoftwareOnly,
    AutoByLatency,
    Blend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanLaw {
    Linear,
    EqualPowerMinus3Db,
    ConstantPowerMinus45Db,
    Minus6Db,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendTapPoint {
    HardwareDirectPreDsp,
    PreFader,
    PostFader,
    PostInsert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EchoMitigationPolicy {
    StrictHardwareMuteSoft,
    SoftBypassWithFade,
    WarnOnly,
    AdaptiveByRoundtrip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorMuteSource {
    None,
    RecordArmDirectInterlock,
    ManualMute,
    CueSoloExclusion,
    TalkbackDim,
    EchoProtectionLockout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectiveMonitorPath {
    Muted,
    HardwareDirect,
    SoftwareOnly,
    Blended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickRoutingMode {
    Off,
    AllBuses,
    SelectedBuses,
    RecordOnly,
    CountInAndRecord,
    PreRollOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickSubdivision {
    Quarter,
    Eighth,
    Triplet,
    Sixteenth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickAccentPattern {
    DownbeatOnly,
    StrongWeak,
    AllEqual,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TalkbackMode {
    Off,
    Latch,
    Momentary,
    AutoOnStop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadroomMode {
    Standard,
    SafeMinus3Db,
    StrictMinus6Db,
    SoftLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HealthSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditEventKind {
    DirectMonitorChanged,
    RecordArmChanged,
    EchoInterlockTriggered,
    CueCellUpdated,
    CueBusUpdated,
    ClickRouteUpdated,
    TalkbackChanged,
    SnapshotCaptured,
    SnapshotRecalled,
    SafetyClampApplied,
    HardwareBypassChanged,
    LatencyProfileUpdated,
    RouteReset,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CueMatrixError {
    InvalidChannelId(u32),
    ChannelNotFound(InputChannelId),
    ChannelAlreadyExists(InputChannelId),
    ChannelCapacityExceeded(usize),
    InvalidCueBusId(u32),
    CueBusNotFound(CueBusId),
    CueBusAlreadyExists(CueBusId),
    CueBusCapacityExceeded(usize),
    InvalidSnapshotId(u32),
    SnapshotNotFound(SnapshotId),
    SnapshotCapacityExceeded(usize),
    SnapshotNameDuplicate(String),
    InvalidSampleRate(u32),
    InvalidBufferSize(u32),
    InvalidHardwareLatency(u32),
    InvalidGainDb(f64),
    InvalidPan(f64),
    InvalidBlendRatio(f64),
    InvalidFadeMs(f64),
    InvalidThresholdMs(f64),
    InvalidHysteresisMs(f64),
    InvalidTempoBpm(f64),
    InvalidBeatsPerBar(u8),
    InvalidBarCount(u8),
    InvalidStereoPair(InputChannelId, InputChannelId),
    InvalidName(String),
    InvalidRouteValue(String),
    EchoInterlockViolation(InputChannelId),
    HardwareDspUnavailable(DeviceId),
    InternalInvariantViolation(String),
}

impl fmt::Display for CueMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelId(id) => write!(f, "无效的输入通道编号：{id}"),
            Self::ChannelNotFound(id) => write!(f, "未找到输入通道：{}", id.0),
            Self::ChannelAlreadyExists(id) => write!(f, "输入通道已存在：{}", id.0),
            Self::ChannelCapacityExceeded(limit) => {
                write!(f, "输入通道数量已达上限：{limit}")
            }
            Self::InvalidCueBusId(id) => write!(f, "无效的乐手耳机总线编号：{id}"),
            Self::CueBusNotFound(id) => write!(f, "未找到乐手耳机总线：{}", id.0),
            Self::CueBusAlreadyExists(id) => write!(f, "乐手耳机总线已存在：{}", id.0),
            Self::CueBusCapacityExceeded(limit) => {
                write!(f, "乐手耳机总线数量已达上限：{limit}")
            }
            Self::InvalidSnapshotId(id) => write!(f, "无效的混音快照编号：{id}"),
            Self::SnapshotNotFound(id) => write!(f, "未找到混音快照：{}", id.0),
            Self::SnapshotCapacityExceeded(limit) => {
                write!(f, "混音快照数量已达上限：{limit}")
            }
            Self::SnapshotNameDuplicate(name) => write!(f, "混音快照名称重复：{name}"),
            Self::InvalidSampleRate(sr) => write!(f, "无效的采样率：{sr} Hz"),
            Self::InvalidBufferSize(sz) => write!(f, "无效的驱动缓冲区大小：{sz} 采样"),
            Self::InvalidHardwareLatency(lat) => write!(f, "无效的硬件延迟采样数：{lat}"),
            Self::InvalidGainDb(db) => write!(f, "无效的增益分贝值：{db:.2} dB"),
            Self::InvalidPan(pan) => write!(f, "无效的声像位置：{pan:.3}"),
            Self::InvalidBlendRatio(ratio) => write!(f, "无效的直通混合比例：{ratio:.3}"),
            Self::InvalidFadeMs(ms) => write!(f, "无效的淡入淡出时长：{ms:.2} ms"),
            Self::InvalidThresholdMs(ms) => write!(f, "无效的自动直通延迟阈值：{ms:.2} ms"),
            Self::InvalidHysteresisMs(ms) => write!(f, "无效的延迟迟滞阈值：{ms:.2} ms"),
            Self::InvalidTempoBpm(bpm) => write!(f, "无效的节拍器速度：{bpm:.2} BPM"),
            Self::InvalidBeatsPerBar(beats) => write!(f, "无效的每小节拍数：{beats}"),
            Self::InvalidBarCount(bars) => write!(f, "无效的小节数配置：{bars}"),
            Self::InvalidStereoPair(left, right) => {
                write!(f, "无效的立体声配对通道：{} 与 {}", left.0, right.0)
            }
            Self::InvalidName(name) => write!(f, "无效的名称：{name}"),
            Self::InvalidRouteValue(detail) => write!(f, "无效的路由参数：{detail}"),
            Self::EchoInterlockViolation(id) => {
                write!(f, "输入通道 {} 触发录音防双耳回声静音互斥保护", id.0)
            }
            Self::HardwareDspUnavailable(dev) => {
                write!(f, "声卡设备 {} 当前不支持硬件 DSP 零延迟直通监听", dev.0)
            }
            Self::InternalInvariantViolation(detail) => {
                write!(f, "内部矩阵不变量校验失败：{detail}")
            }
        }
    }
}

impl std::error::Error for CueMatrixError {}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyProfile {
    pub device_id: DeviceId,
    pub sample_rate_hz: u32,
    pub driver_buffer_samples: u32,
    pub converter_ad_samples: u32,
    pub converter_da_samples: u32,
    pub hardware_dsp_samples: u32,
    pub safety_margin_samples: u32,
}

impl Default for LatencyProfile {
    fn default() -> Self {
        Self {
            device_id: DeviceId(1),
            sample_rate_hz: 48_000,
            driver_buffer_samples: 128,
            converter_ad_samples: 24,
            converter_da_samples: 24,
            hardware_dsp_samples: 6,
            safety_margin_samples: 16,
        }
    }
}

impl LatencyProfile {
    pub fn validate(&self) -> Result<(), CueMatrixError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(CueMatrixError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.driver_buffer_samples == 0 || self.driver_buffer_samples > MAX_BUFFER_SAMPLES {
            return Err(CueMatrixError::InvalidBufferSize(
                self.driver_buffer_samples,
            ));
        }
        if self.converter_ad_samples > MAX_CONVERTER_SAMPLES
            || self.converter_da_samples > MAX_CONVERTER_SAMPLES
        {
            return Err(CueMatrixError::InvalidHardwareLatency(
                self.converter_ad_samples.max(self.converter_da_samples),
            ));
        }
        if self.hardware_dsp_samples > MAX_HARDWARE_DSP_SAMPLES {
            return Err(CueMatrixError::InvalidHardwareLatency(
                self.hardware_dsp_samples,
            ));
        }
        if self.safety_margin_samples > MAX_BUFFER_SAMPLES {
            return Err(CueMatrixError::InvalidBufferSize(
                self.safety_margin_samples,
            ));
        }
        Ok(())
    }

    pub fn hardware_direct_samples(&self) -> u32 {
        self.converter_ad_samples
            .saturating_add(self.hardware_dsp_samples)
            .saturating_add(self.converter_da_samples)
    }

    pub fn software_roundtrip_samples(&self) -> u32 {
        self.converter_ad_samples
            .saturating_add(self.driver_buffer_samples.saturating_mul(2))
            .saturating_add(self.safety_margin_samples)
            .saturating_add(self.converter_da_samples)
    }

    pub fn hardware_direct_us(&self) -> f64 {
        samples_to_us(self.hardware_direct_samples(), self.sample_rate_hz)
    }

    pub fn hardware_direct_ms(&self) -> f64 {
        samples_to_ms(self.hardware_direct_samples(), self.sample_rate_hz)
    }

    pub fn software_roundtrip_ms(&self) -> f64 {
        samples_to_ms(self.software_roundtrip_samples(), self.sample_rate_hz)
    }

    pub fn echo_delay_diff_ms(&self) -> f64 {
        (self.software_roundtrip_ms() - self.hardware_direct_ms()).max(0.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectMonitorConfig {
    pub mode: DirectMonitorMode,
    pub blend_ratio: f64,
    pub auto_threshold_ms: f64,
    pub hysteresis_ms: f64,
    pub soft_fade_ms: f64,
    pub hardware_dsp_available: bool,
    pub allow_software_fallback: bool,
    pub prefer_pre_dsp_tap: bool,
}

impl Default for DirectMonitorConfig {
    fn default() -> Self {
        Self {
            mode: DirectMonitorMode::AutoByLatency,
            blend_ratio: 0.5,
            auto_threshold_ms: 4.5,
            hysteresis_ms: 0.75,
            soft_fade_ms: 8.0,
            hardware_dsp_available: true,
            allow_software_fallback: true,
            prefer_pre_dsp_tap: true,
        }
    }
}

impl DirectMonitorConfig {
    pub fn validate(&self) -> Result<(), CueMatrixError> {
        if !self.blend_ratio.is_finite() || !(0.0..=1.0).contains(&self.blend_ratio) {
            return Err(CueMatrixError::InvalidBlendRatio(self.blend_ratio));
        }
        if !self.auto_threshold_ms.is_finite()
            || self.auto_threshold_ms < 0.0
            || self.auto_threshold_ms > MAX_THRESHOLD_MS
        {
            return Err(CueMatrixError::InvalidThresholdMs(self.auto_threshold_ms));
        }
        if !self.hysteresis_ms.is_finite()
            || self.hysteresis_ms < 0.0
            || self.hysteresis_ms > MAX_HYSTERESIS_MS
        {
            return Err(CueMatrixError::InvalidHysteresisMs(self.hysteresis_ms));
        }
        if !self.soft_fade_ms.is_finite()
            || self.soft_fade_ms < 0.0
            || self.soft_fade_ms > MAX_FADE_MS
        {
            return Err(CueMatrixError::InvalidFadeMs(self.soft_fade_ms));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InputChannelState {
    pub id: InputChannelId,
    pub label: String,
    pub format: ChannelFormat,
    pub paired_channel: Option<InputChannelId>,
    pub record_armed: bool,
    pub manual_mute: bool,
    pub solo: bool,
    pub input_trim_db: f64,
    pub peak_dbfs: f64,
    pub direct_config: DirectMonitorConfig,
    pub auto_engaged_direct: bool,
    pub software_monitor_enabled: bool,
    pub software_monitor_muted_by_interlock: bool,
    pub effective_path: EffectiveMonitorPath,
    pub mute_source: MonitorMuteSource,
    pub revision: u64,
}

impl InputChannelState {
    pub fn new(id: InputChannelId, label: String, format: ChannelFormat) -> Self {
        Self {
            id,
            label,
            format,
            paired_channel: None,
            record_armed: false,
            manual_mute: false,
            solo: false,
            input_trim_db: 0.0,
            peak_dbfs: MIN_GAIN_DB,
            direct_config: DirectMonitorConfig::default(),
            auto_engaged_direct: false,
            software_monitor_enabled: true,
            software_monitor_muted_by_interlock: false,
            effective_path: EffectiveMonitorPath::SoftwareOnly,
            mute_source: MonitorMuteSource::None,
            revision: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueBusConfig {
    pub id: CueBusId,
    pub musician_label: String,
    pub hardware_output_pair_start: u16,
    pub master_gain_db: f64,
    pub master_pan: f64,
    pub muted: bool,
    pub soloed: bool,
    pub mono_fold: bool,
    pub polarity_invert: bool,
    pub pan_law: PanLaw,
    pub headroom_mode: HeadroomMode,
    pub limiter_ceiling_dbfs: f64,
    pub dim_enabled: bool,
    pub dim_attenuation_db: f64,
    pub talkback_receive_enabled: bool,
}

impl CueBusConfig {
    pub fn new(id: CueBusId, musician_label: String, hardware_output_pair_start: u16) -> Self {
        Self {
            id,
            musician_label,
            hardware_output_pair_start,
            master_gain_db: 0.0,
            master_pan: 0.0,
            muted: false,
            soloed: false,
            mono_fold: false,
            polarity_invert: false,
            pan_law: PanLaw::EqualPowerMinus3Db,
            headroom_mode: HeadroomMode::SafeMinus3Db,
            limiter_ceiling_dbfs: DEFAULT_LIMITER_CEILING_DBFS,
            dim_enabled: false,
            dim_attenuation_db: DEFAULT_DIM_DB,
            talkback_receive_enabled: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueSendCell {
    pub input_id: InputChannelId,
    pub cue_bus_id: CueBusId,
    pub enabled: bool,
    pub gain_db: f64,
    pub pan: f64,
    pub tap_point: SendTapPoint,
    pub muted: bool,
    pub soloed: bool,
    pub phase_invert: bool,
    pub direct_hardware_mirror: bool,
    pub effective_left_gain: f64,
    pub effective_right_gain: f64,
    pub effective_mute_source: MonitorMuteSource,
}

impl CueSendCell {
    pub fn new(input_id: InputChannelId, cue_bus_id: CueBusId) -> Self {
        Self {
            input_id,
            cue_bus_id,
            enabled: false,
            gain_db: MIN_GAIN_DB,
            pan: 0.0,
            tap_point: SendTapPoint::PreFader,
            muted: false,
            soloed: false,
            phase_invert: false,
            direct_hardware_mirror: true,
            effective_left_gain: 0.0,
            effective_right_gain: 0.0,
            effective_mute_source: MonitorMuteSource::None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MetronomeConfig {
    pub enabled: bool,
    pub tempo_bpm: f64,
    pub beats_per_bar: u8,
    pub beat_unit: u8,
    pub subdivision: ClickSubdivision,
    pub accent_pattern: ClickAccentPattern,
    pub accent_gain_db: f64,
    pub normal_gain_db: f64,
    pub subdivision_gain_db: f64,
    pub count_in_bars: u8,
    pub pre_roll_bars: u8,
    pub custom_accent_mask: BTreeSet<u8>,
}

impl Default for MetronomeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            tempo_bpm: 120.0,
            beats_per_bar: 4,
            beat_unit: 4,
            subdivision: ClickSubdivision::Quarter,
            accent_pattern: ClickAccentPattern::DownbeatOnly,
            accent_gain_db: -6.0,
            normal_gain_db: -12.0,
            subdivision_gain_db: -18.0,
            count_in_bars: 1,
            pre_roll_bars: 1,
            custom_accent_mask: BTreeSet::new(),
        }
    }
}

impl MetronomeConfig {
    pub fn validate(&self) -> Result<(), CueMatrixError> {
        if !self.tempo_bpm.is_finite()
            || self.tempo_bpm < MIN_TEMPO_BPM
            || self.tempo_bpm > MAX_TEMPO_BPM
        {
            return Err(CueMatrixError::InvalidTempoBpm(self.tempo_bpm));
        }
        if self.beats_per_bar == 0 || self.beats_per_bar > MAX_BEATS_PER_BAR {
            return Err(CueMatrixError::InvalidBeatsPerBar(self.beats_per_bar));
        }
        if !matches!(self.beat_unit, 1 | 2 | 4 | 8 | 16) {
            return Err(CueMatrixError::InvalidRouteValue(format!(
                "节拍分母不受支持：{}",
                self.beat_unit
            )));
        }
        if self.count_in_bars > MAX_COUNT_IN_BARS {
            return Err(CueMatrixError::InvalidBarCount(self.count_in_bars));
        }
        if self.pre_roll_bars > MAX_PRE_ROLL_BARS {
            return Err(CueMatrixError::InvalidBarCount(self.pre_roll_bars));
        }
        validate_gain_db(self.accent_gain_db)?;
        validate_gain_db(self.normal_gain_db)?;
        validate_gain_db(self.subdivision_gain_db)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusClickRoute {
    pub cue_bus_id: CueBusId,
    pub mode: ClickRoutingMode,
    pub gain_db: f64,
    pub pan: f64,
    pub accent_boost_db: f64,
    pub duck_during_talkback: bool,
    pub muted: bool,
}

impl BusClickRoute {
    pub fn new(cue_bus_id: CueBusId) -> Self {
        Self {
            cue_bus_id,
            mode: ClickRoutingMode::Off,
            gain_db: -6.0,
            pan: 0.0,
            accent_boost_db: 0.0,
            duck_during_talkback: true,
            muted: false,
        }
    }

    pub fn validate(&self) -> Result<(), CueMatrixError> {
        validate_gain_db(self.gain_db)?;
        validate_pan(self.pan)?;
        validate_gain_db(self.accent_boost_db)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TalkbackConfig {
    pub mode: TalkbackMode,
    pub active: bool,
    pub source_channel_id: Option<InputChannelId>,
    pub gain_db: f64,
    pub dim_amount_db: f64,
    pub mute_on_record: bool,
    pub auto_engage_on_stop: bool,
    pub target_buses: BTreeSet<CueBusId>,
}

impl Default for TalkbackConfig {
    fn default() -> Self {
        Self {
            mode: TalkbackMode::Off,
            active: false,
            source_channel_id: None,
            gain_db: 0.0,
            dim_amount_db: DEFAULT_DIM_DB,
            mute_on_record: true,
            auto_engage_on_stop: false,
            target_buses: BTreeSet::new(),
        }
    }
}

impl TalkbackConfig {
    pub fn validate(&self) -> Result<(), CueMatrixError> {
        validate_gain_db(self.gain_db)?;
        if !self.dim_amount_db.is_finite()
            || self.dim_amount_db > 0.0
            || self.dim_amount_db < MIN_GAIN_DB
        {
            return Err(CueMatrixError::InvalidGainDb(self.dim_amount_db));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TransportState {
    pub playing: bool,
    pub recording: bool,
    pub in_count_in: bool,
    pub in_pre_roll: bool,
    pub current_bar: u32,
    pub current_beat: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EchoRiskFinding {
    pub channel_id: InputChannelId,
    pub cue_bus_id: CueBusId,
    pub severity: HealthSeverity,
    pub roundtrip_ms: f64,
    pub hardware_direct_ms: f64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueMixGainFrame {
    pub cue_bus_id: CueBusId,
    pub left_linear: f64,
    pub right_linear: f64,
    pub peak_dbfs: f64,
    pub clipped: bool,
    pub limiter_reduction_db: f64,
    pub active_send_count: usize,
    pub click_active: bool,
    pub click_left_gain: f64,
    pub click_right_gain: f64,
    pub talkback_dim_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixSnapshot {
    pub id: SnapshotId,
    pub name: String,
    pub captured_revision: u64,
    pub channels: BTreeMap<InputChannelId, InputChannelState>,
    pub buses: BTreeMap<CueBusId, CueBusConfig>,
    pub sends: BTreeMap<(InputChannelId, CueBusId), CueSendCell>,
    pub click_routes: BTreeMap<CueBusId, BusClickRoute>,
    pub metronome: MetronomeConfig,
    pub talkback: TalkbackConfig,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixAuditEntry {
    pub sequence: u64,
    pub kind: AuditEventKind,
    pub channel_id: Option<InputChannelId>,
    pub cue_bus_id: Option<CueBusId>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixHealthReport {
    pub severity: HealthSeverity,
    pub total_channels: usize,
    pub total_buses: usize,
    pub armed_channels: usize,
    pub interlocked_channels: usize,
    pub echo_risk_count: usize,
    pub clipping_bus_count: usize,
    pub findings: Vec<EchoRiskFinding>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardwareDspPatch {
    pub route_id: MatrixRouteId,
    pub input_id: InputChannelId,
    pub cue_bus_id: CueBusId,
    pub hardware_output_pair_start: u16,
    pub left_gain: f64,
    pub right_gain: f64,
    pub phase_invert: bool,
    pub direct_bypass_soft: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardwareDspPlan {
    pub device_id: DeviceId,
    pub patches: Vec<HardwareDspPatch>,
    pub active_crosspoints: usize,
    pub estimated_dsp_load_pct: f64,
    pub worst_case_latency_us: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelRouteSummary {
    pub id: InputChannelId,
    pub label: String,
    pub record_armed: bool,
    pub effective_path: EffectiveMonitorPath,
    pub software_muted_by_interlock: bool,
    pub active_bus_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueBusSummary {
    pub id: CueBusId,
    pub musician_label: String,
    pub muted: bool,
    pub soloed: bool,
    pub active_send_count: usize,
    pub click_active: bool,
    pub peak_dbfs: f64,
    pub clipped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueMatrixDiagnostics {
    pub revision: u64,
    pub echo_policy: EchoMitigationPolicy,
    pub latency_direct_ms: f64,
    pub latency_roundtrip_ms: f64,
    pub channel_summaries: Vec<ChannelRouteSummary>,
    pub bus_summaries: Vec<CueBusSummary>,
    pub health: MatrixHealthReport,
    pub snapshot_count: usize,
    pub audit_count: usize,
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_GAIN_DB {
        return 0.0;
    }
    let clamped = db.min(MAX_GAIN_DB);
    10.0_f64.powf(clamped / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= SILENCE_LINEAR_EPS {
        return MIN_GAIN_DB;
    }
    (20.0 * linear.log10()).clamp(MIN_GAIN_DB, MAX_GAIN_DB + 24.0)
}

pub fn clamp_gain_db(db: f64) -> f64 {
    if !db.is_finite() {
        return MIN_GAIN_DB;
    }
    db.clamp(MIN_GAIN_DB, MAX_GAIN_DB)
}

pub fn clamp_pan(pan: f64) -> f64 {
    if !pan.is_finite() {
        return 0.0;
    }
    pan.clamp(MIN_PAN, MAX_PAN)
}

pub fn compute_pan_gains(pan: f64, law: PanLaw) -> (f64, f64) {
    let p = clamp_pan(pan);
    let norm = (p + 1.0) * 0.5;
    match law {
        PanLaw::Linear => (1.0 - norm, norm),
        PanLaw::EqualPowerMinus3Db => {
            let angle = norm * core::f64::consts::FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        PanLaw::ConstantPowerMinus45Db => {
            let angle = norm * core::f64::consts::FRAC_PI_2;
            let left = (1.0 - norm).sqrt() * angle.cos().sqrt();
            let right = norm.sqrt() * angle.sin().sqrt();
            (left, right)
        }
        PanLaw::Minus6Db => {
            let left = (1.0 - norm) * (1.0 - norm).sqrt().max(0.5_f64.powf(0.0));
            let right = norm;
            let center_atten = 0.5 + 0.5 * p.abs();
            (left * center_atten, right * center_atten)
        }
    }
}

pub fn samples_to_ms(samples: u32, sample_rate_hz: u32) -> f64 {
    if sample_rate_hz == 0 {
        return 0.0;
    }
    (samples as f64 / sample_rate_hz as f64) * 1000.0
}

pub fn samples_to_us(samples: u32, sample_rate_hz: u32) -> f64 {
    if sample_rate_hz == 0 {
        return 0.0;
    }
    (samples as f64 / sample_rate_hz as f64) * 1_000_000.0
}

pub fn ms_to_samples(ms: f64, sample_rate_hz: u32) -> u32 {
    if !ms.is_finite() || ms <= 0.0 || sample_rate_hz == 0 {
        return 0;
    }
    let val = (ms * sample_rate_hz as f64 / 1000.0).round();
    val.clamp(0.0, u32::MAX as f64) as u32
}

pub fn headroom_offset_db(mode: HeadroomMode) -> f64 {
    match mode {
        HeadroomMode::Standard => 0.0,
        HeadroomMode::SafeMinus3Db => -3.0,
        HeadroomMode::StrictMinus6Db => -6.0,
        HeadroomMode::SoftLimit => 0.0,
    }
}

pub fn soft_limit_peak(linear: f64, ceiling_dbfs: f64) -> (f64, f64) {
    if !linear.is_finite() || linear <= SILENCE_LINEAR_EPS {
        return (0.0, 0.0);
    }
    let ceiling_lin = db_to_linear(ceiling_dbfs);
    let input_db = linear_to_db(linear);
    let knee_start_db = ceiling_dbfs - SOFT_LIMIT_KNEE_DB;
    if input_db <= knee_start_db {
        return (linear, 0.0);
    }
    let over_db = input_db - knee_start_db;
    let compressed_over = SOFT_LIMIT_KNEE_DB * (over_db / SOFT_LIMIT_KNEE_DB).tanh();
    let target_db = (knee_start_db + compressed_over).min(ceiling_dbfs);
    let target_lin = db_to_linear(target_db).min(ceiling_lin);
    let reduction = (input_db - target_db).max(0.0);
    (target_lin, reduction)
}

fn validate_non_empty_name(raw: &str) -> Result<String, CueMatrixError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CueMatrixError::InvalidName("名称不能为空".to_string()));
    }
    if trimmed.chars().count() > MAX_NAME_LEN {
        return Err(CueMatrixError::InvalidName(format!(
            "名称长度超过上限 {MAX_NAME_LEN}"
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_gain_db(db: f64) -> Result<(), CueMatrixError> {
    if !db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&db) {
        return Err(CueMatrixError::InvalidGainDb(db));
    }
    Ok(())
}

fn validate_pan(pan: f64) -> Result<(), CueMatrixError> {
    if !pan.is_finite() || !(MIN_PAN..=MAX_PAN).contains(&pan) {
        return Err(CueMatrixError::InvalidPan(pan));
    }
    Ok(())
}

fn make_route_id(input_id: InputChannelId, cue_bus_id: CueBusId) -> MatrixRouteId {
    MatrixRouteId(((input_id.0 as u64) << 32) | (cue_bus_id.0 as u64))
}

#[derive(Debug, Clone)]
pub struct DirectMonitoringCueMixMatrix {
    latency_profile: LatencyProfile,
    echo_policy: EchoMitigationPolicy,
    transport: TransportState,
    channels: BTreeMap<InputChannelId, InputChannelState>,
    buses: BTreeMap<CueBusId, CueBusConfig>,
    sends: BTreeMap<(InputChannelId, CueBusId), CueSendCell>,
    metronome: MetronomeConfig,
    click_routes: BTreeMap<CueBusId, BusClickRoute>,
    talkback: TalkbackConfig,
    snapshots: BTreeMap<SnapshotId, MatrixSnapshot>,
    audit_log: Vec<MatrixAuditEntry>,
    next_audit_seq: u64,
    next_snapshot_id: u32,
    revision: u64,
}

impl Default for DirectMonitoringCueMixMatrix {
    fn default() -> Self {
        Self::new()
    }
}

impl DirectMonitoringCueMixMatrix {
    pub fn new() -> Self {
        Self {
            latency_profile: LatencyProfile::default(),
            echo_policy: EchoMitigationPolicy::StrictHardwareMuteSoft,
            transport: TransportState::default(),
            channels: BTreeMap::new(),
            buses: BTreeMap::new(),
            sends: BTreeMap::new(),
            metronome: MetronomeConfig::default(),
            click_routes: BTreeMap::new(),
            talkback: TalkbackConfig::default(),
            snapshots: BTreeMap::new(),
            audit_log: Vec::new(),
            next_audit_seq: 1,
            next_snapshot_id: 1,
            revision: 0,
        }
    }

    pub fn with_latency_profile(profile: LatencyProfile) -> Result<Self, CueMatrixError> {
        profile.validate()?;
        let mut matrix = Self::new();
        matrix.latency_profile = profile;
        matrix.recompute_interlocks();
        Ok(matrix)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn latency_profile(&self) -> &LatencyProfile {
        &self.latency_profile
    }

    pub fn set_latency_profile(&mut self, profile: LatencyProfile) -> Result<(), CueMatrixError> {
        profile.validate()?;
        let direct_ms = profile.hardware_direct_ms();
        let rt_ms = profile.software_roundtrip_ms();
        self.latency_profile = profile;
        self.bump_revision();
        self.push_audit(
            AuditEventKind::LatencyProfileUpdated,
            None,
            None,
            format!("更新延迟配置：直通 {direct_ms:.2} ms，往返 {rt_ms:.2} ms"),
        );
        self.recompute_interlocks();
        Ok(())
    }

    pub fn echo_policy(&self) -> EchoMitigationPolicy {
        self.echo_policy
    }

    pub fn set_echo_policy(&mut self, policy: EchoMitigationPolicy) {
        if self.echo_policy != policy {
            self.echo_policy = policy;
            self.bump_revision();
            self.push_audit(
                AuditEventKind::EchoInterlockTriggered,
                None,
                None,
                "切换防双耳回声静音互斥策略".to_string(),
            );
            self.recompute_interlocks();
        }
    }

    pub fn transport_state(&self) -> TransportState {
        self.transport
    }

    pub fn set_transport_state(&mut self, transport: TransportState) {
        let was_recording = self.transport.recording;
        let was_playing = self.transport.playing;
        self.transport = transport;
        if self.talkback.auto_engage_on_stop {
            if was_playing && !transport.playing && !transport.recording {
                self.talkback.active = true;
            } else if transport.recording && self.talkback.mute_on_record {
                self.talkback.active = false;
            }
        } else if !was_recording && transport.recording && self.talkback.mute_on_record {
            self.talkback.active = false;
        }
        self.bump_revision();
        self.recompute_interlocks();
    }

    pub fn add_channel(
        &mut self,
        id: InputChannelId,
        label: &str,
        format: ChannelFormat,
    ) -> Result<(), CueMatrixError> {
        if id.0 == 0 {
            return Err(CueMatrixError::InvalidChannelId(id.0));
        }
        if self.channels.contains_key(&id) {
            return Err(CueMatrixError::ChannelAlreadyExists(id));
        }
        if self.channels.len() >= MAX_INPUT_CHANNELS {
            return Err(CueMatrixError::ChannelCapacityExceeded(MAX_INPUT_CHANNELS));
        }
        let clean_label = validate_non_empty_name(label)?;
        self.channels
            .insert(id, InputChannelState::new(id, clean_label, format));
        let bus_ids: Vec<CueBusId> = self.buses.keys().copied().collect();
        for bus_id in bus_ids {
            self.sends
                .insert((id, bus_id), CueSendCell::new(id, bus_id));
        }
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn remove_channel(
        &mut self,
        id: InputChannelId,
    ) -> Result<InputChannelState, CueMatrixError> {
        let removed = self
            .channels
            .remove(&id)
            .ok_or(CueMatrixError::ChannelNotFound(id))?;
        if let Some(peer_id) = removed.paired_channel {
            if let Some(peer) = self.channels.get_mut(&peer_id) {
                peer.paired_channel = None;
                peer.format = ChannelFormat::Mono;
            }
        }
        self.sends.retain(|(ch_id, _), _| *ch_id != id);
        if self.talkback.source_channel_id == Some(id) {
            self.talkback.source_channel_id = None;
            self.talkback.active = false;
        }
        self.bump_revision();
        self.recompute_interlocks();
        Ok(removed)
    }

    pub fn channel(&self, id: InputChannelId) -> Option<&InputChannelState> {
        self.channels.get(&id)
    }

    pub fn channels(&self) -> impl Iterator<Item = &InputChannelState> {
        self.channels.values()
    }

    pub fn link_stereo_pair(
        &mut self,
        left: InputChannelId,
        right: InputChannelId,
    ) -> Result<(), CueMatrixError> {
        if left == right {
            return Err(CueMatrixError::InvalidStereoPair(left, right));
        }
        if !self.channels.contains_key(&left) {
            return Err(CueMatrixError::ChannelNotFound(left));
        }
        if !self.channels.contains_key(&right) {
            return Err(CueMatrixError::ChannelNotFound(right));
        }
        let left_busy = self
            .channels
            .get(&left)
            .and_then(|c| c.paired_channel)
            .is_some();
        let right_busy = self
            .channels
            .get(&right)
            .and_then(|c| c.paired_channel)
            .is_some();
        if left_busy || right_busy {
            return Err(CueMatrixError::InvalidStereoPair(left, right));
        }
        if let Some(ch_l) = self.channels.get_mut(&left) {
            ch_l.format = ChannelFormat::StereoLinked;
            ch_l.paired_channel = Some(right);
            ch_l.revision = ch_l.revision.saturating_add(1);
        }
        if let Some(ch_r) = self.channels.get_mut(&right) {
            ch_r.format = ChannelFormat::StereoLinked;
            ch_r.paired_channel = Some(left);
            ch_r.revision = ch_r.revision.saturating_add(1);
        }
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn unlink_stereo_pair(&mut self, id: InputChannelId) -> Result<(), CueMatrixError> {
        let peer_id = self
            .channels
            .get(&id)
            .ok_or(CueMatrixError::ChannelNotFound(id))?
            .paired_channel;
        if let Some(ch) = self.channels.get_mut(&id) {
            ch.format = ChannelFormat::Mono;
            ch.paired_channel = None;
            ch.revision = ch.revision.saturating_add(1);
        }
        if let Some(pid) = peer_id {
            if let Some(peer) = self.channels.get_mut(&pid) {
                peer.format = ChannelFormat::Mono;
                peer.paired_channel = None;
                peer.revision = peer.revision.saturating_add(1);
            }
        }
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_channel_input_trim(
        &mut self,
        id: InputChannelId,
        trim_db: f64,
    ) -> Result<(), CueMatrixError> {
        validate_gain_db(trim_db)?;
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(CueMatrixError::ChannelNotFound(id))?;
        ch.input_trim_db = trim_db;
        ch.revision = ch.revision.saturating_add(1);
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_channel_peak_dbfs(
        &mut self,
        id: InputChannelId,
        peak_dbfs: f64,
    ) -> Result<(), CueMatrixError> {
        if !peak_dbfs.is_finite() || peak_dbfs < MIN_GAIN_DB || peak_dbfs > 24.0 {
            return Err(CueMatrixError::InvalidGainDb(peak_dbfs));
        }
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(CueMatrixError::ChannelNotFound(id))?;
        ch.peak_dbfs = peak_dbfs;
        Ok(())
    }

    pub fn set_channel_direct_monitor_mode(
        &mut self,
        id: InputChannelId,
        mode: DirectMonitorMode,
    ) -> Result<(), CueMatrixError> {
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(CueMatrixError::ChannelNotFound(id))?;
        if matches!(
            mode,
            DirectMonitorMode::HardwareDirect | DirectMonitorMode::Blend
        ) && !ch.direct_config.hardware_dsp_available
            && !ch.direct_config.allow_software_fallback
        {
            return Err(CueMatrixError::HardwareDspUnavailable(
                self.latency_profile.device_id,
            ));
        }
        ch.direct_config.mode = mode;
        ch.revision = ch.revision.saturating_add(1);
        self.bump_revision();
        self.push_audit(
            AuditEventKind::DirectMonitorChanged,
            Some(id),
            None,
            format!("通道 {} 切换直接监听模式", id.0),
        );
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_channel_direct_monitor_config(
        &mut self,
        id: InputChannelId,
        config: DirectMonitorConfig,
    ) -> Result<(), CueMatrixError> {
        config.validate()?;
        if matches!(
            config.mode,
            DirectMonitorMode::HardwareDirect | DirectMonitorMode::Blend
        ) && !config.hardware_dsp_available
            && !config.allow_software_fallback
        {
            return Err(CueMatrixError::HardwareDspUnavailable(
                self.latency_profile.device_id,
            ));
        }
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(CueMatrixError::ChannelNotFound(id))?;
        ch.direct_config = config;
        ch.revision = ch.revision.saturating_add(1);
        self.bump_revision();
        self.push_audit(
            AuditEventKind::DirectMonitorChanged,
            Some(id),
            None,
            format!("通道 {} 更新硬件直通监听配置", id.0),
        );
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_channel_record_arm(
        &mut self,
        id: InputChannelId,
        armed: bool,
    ) -> Result<(), CueMatrixError> {
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(CueMatrixError::ChannelNotFound(id))?;
        let peer_id = ch.paired_channel;
        ch.record_armed = armed;
        ch.revision = ch.revision.saturating_add(1);
        if let Some(pid) = peer_id {
            if let Some(peer) = self.channels.get_mut(&pid) {
                peer.record_armed = armed;
                peer.revision = peer.revision.saturating_add(1);
            }
        }
        self.bump_revision();
        self.push_audit(
            AuditEventKind::RecordArmChanged,
            Some(id),
            None,
            if armed {
                format!("通道 {} 进入录音预备状态", id.0)
            } else {
                format!("通道 {} 解除录音预备状态", id.0)
            },
        );
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_channel_manual_mute(
        &mut self,
        id: InputChannelId,
        muted: bool,
    ) -> Result<(), CueMatrixError> {
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(CueMatrixError::ChannelNotFound(id))?;
        ch.manual_mute = muted;
        ch.revision = ch.revision.saturating_add(1);
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_channel_solo(
        &mut self,
        id: InputChannelId,
        solo: bool,
    ) -> Result<(), CueMatrixError> {
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(CueMatrixError::ChannelNotFound(id))?;
        ch.solo = solo;
        ch.revision = ch.revision.saturating_add(1);
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn add_cue_bus(
        &mut self,
        id: CueBusId,
        musician_label: &str,
        hardware_output_pair_start: u16,
    ) -> Result<(), CueMatrixError> {
        if id.0 == 0 {
            return Err(CueMatrixError::InvalidCueBusId(id.0));
        }
        if self.buses.contains_key(&id) {
            return Err(CueMatrixError::CueBusAlreadyExists(id));
        }
        if self.buses.len() >= MAX_CUE_BUSES {
            return Err(CueMatrixError::CueBusCapacityExceeded(MAX_CUE_BUSES));
        }
        if hardware_output_pair_start == 0 {
            return Err(CueMatrixError::InvalidRouteValue(
                "硬件输出通道对起始编号必须大于 0".to_string(),
            ));
        }
        let clean_label = validate_non_empty_name(musician_label)?;
        self.buses.insert(
            id,
            CueBusConfig::new(id, clean_label, hardware_output_pair_start),
        );
        self.click_routes.insert(id, BusClickRoute::new(id));
        let ch_ids: Vec<InputChannelId> = self.channels.keys().copied().collect();
        for ch_id in ch_ids {
            self.sends.insert((ch_id, id), CueSendCell::new(ch_id, id));
        }
        self.bump_revision();
        self.push_audit(
            AuditEventKind::CueBusUpdated,
            None,
            Some(id),
            format!("创建乐手耳机总线 {}", id.0),
        );
        self.recompute_interlocks();
        Ok(())
    }

    pub fn remove_cue_bus(&mut self, id: CueBusId) -> Result<CueBusConfig, CueMatrixError> {
        let removed = self
            .buses
            .remove(&id)
            .ok_or(CueMatrixError::CueBusNotFound(id))?;
        self.sends.retain(|(_, bus_id), _| *bus_id != id);
        self.click_routes.remove(&id);
        self.talkback.target_buses.remove(&id);
        self.bump_revision();
        self.recompute_interlocks();
        Ok(removed)
    }

    pub fn cue_bus(&self, id: CueBusId) -> Option<&CueBusConfig> {
        self.buses.get(&id)
    }

    pub fn cue_buses(&self) -> impl Iterator<Item = &CueBusConfig> {
        self.buses.values()
    }

    pub fn set_cue_bus_master_gain(
        &mut self,
        id: CueBusId,
        gain_db: f64,
    ) -> Result<(), CueMatrixError> {
        validate_gain_db(gain_db)?;
        let bus = self
            .buses
            .get_mut(&id)
            .ok_or(CueMatrixError::CueBusNotFound(id))?;
        bus.master_gain_db = gain_db;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_cue_bus_master_pan(&mut self, id: CueBusId, pan: f64) -> Result<(), CueMatrixError> {
        validate_pan(pan)?;
        let bus = self
            .buses
            .get_mut(&id)
            .ok_or(CueMatrixError::CueBusNotFound(id))?;
        bus.master_pan = pan;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_cue_bus_mute(&mut self, id: CueBusId, muted: bool) -> Result<(), CueMatrixError> {
        let bus = self
            .buses
            .get_mut(&id)
            .ok_or(CueMatrixError::CueBusNotFound(id))?;
        bus.muted = muted;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_cue_bus_solo(&mut self, id: CueBusId, soloed: bool) -> Result<(), CueMatrixError> {
        let bus = self
            .buses
            .get_mut(&id)
            .ok_or(CueMatrixError::CueBusNotFound(id))?;
        bus.soloed = soloed;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_cue_bus_headroom(
        &mut self,
        id: CueBusId,
        mode: HeadroomMode,
        limiter_ceiling_dbfs: f64,
    ) -> Result<(), CueMatrixError> {
        if !limiter_ceiling_dbfs.is_finite()
            || limiter_ceiling_dbfs < -24.0
            || limiter_ceiling_dbfs > 0.0
        {
            return Err(CueMatrixError::InvalidGainDb(limiter_ceiling_dbfs));
        }
        let bus = self
            .buses
            .get_mut(&id)
            .ok_or(CueMatrixError::CueBusNotFound(id))?;
        bus.headroom_mode = mode;
        bus.limiter_ceiling_dbfs = limiter_ceiling_dbfs;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_cue_bus_pan_law(
        &mut self,
        id: CueBusId,
        pan_law: PanLaw,
    ) -> Result<(), CueMatrixError> {
        let bus = self
            .buses
            .get_mut(&id)
            .ok_or(CueMatrixError::CueBusNotFound(id))?;
        bus.pan_law = pan_law;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_cue_bus_mono_fold(
        &mut self,
        id: CueBusId,
        mono_fold: bool,
    ) -> Result<(), CueMatrixError> {
        let bus = self
            .buses
            .get_mut(&id)
            .ok_or(CueMatrixError::CueBusNotFound(id))?;
        bus.mono_fold = mono_fold;
        self.bump_revision();
        Ok(())
    }

    pub fn set_cue_bus_polarity_invert(
        &mut self,
        id: CueBusId,
        invert: bool,
    ) -> Result<(), CueMatrixError> {
        let bus = self
            .buses
            .get_mut(&id)
            .ok_or(CueMatrixError::CueBusNotFound(id))?;
        bus.polarity_invert = invert;
        self.bump_revision();
        Ok(())
    }

    pub fn set_cue_bus_dim(
        &mut self,
        id: CueBusId,
        enabled: bool,
        attenuation_db: f64,
    ) -> Result<(), CueMatrixError> {
        if !attenuation_db.is_finite() || attenuation_db > 0.0 || attenuation_db < MIN_GAIN_DB {
            return Err(CueMatrixError::InvalidGainDb(attenuation_db));
        }
        let bus = self
            .buses
            .get_mut(&id)
            .ok_or(CueMatrixError::CueBusNotFound(id))?;
        bus.dim_enabled = enabled;
        bus.dim_attenuation_db = attenuation_db;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_cue_bus_talkback_receive(
        &mut self,
        id: CueBusId,
        enabled: bool,
    ) -> Result<(), CueMatrixError> {
        let bus = self
            .buses
            .get_mut(&id)
            .ok_or(CueMatrixError::CueBusNotFound(id))?;
        bus.talkback_receive_enabled = enabled;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn cell(&self, input_id: InputChannelId, cue_bus_id: CueBusId) -> Option<&CueSendCell> {
        self.sends.get(&(input_id, cue_bus_id))
    }

    pub fn ensure_cell(
        &mut self,
        input_id: InputChannelId,
        cue_bus_id: CueBusId,
    ) -> Result<&mut CueSendCell, CueMatrixError> {
        if !self.channels.contains_key(&input_id) {
            return Err(CueMatrixError::ChannelNotFound(input_id));
        }
        if !self.buses.contains_key(&cue_bus_id) {
            return Err(CueMatrixError::CueBusNotFound(cue_bus_id));
        }
        Ok(self
            .sends
            .entry((input_id, cue_bus_id))
            .or_insert_with(|| CueSendCell::new(input_id, cue_bus_id)))
    }

    pub fn set_cell_enabled(
        &mut self,
        input_id: InputChannelId,
        cue_bus_id: CueBusId,
        enabled: bool,
    ) -> Result<(), CueMatrixError> {
        let cell = self.ensure_cell(input_id, cue_bus_id)?;
        cell.enabled = enabled;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_cell_gain_db(
        &mut self,
        input_id: InputChannelId,
        cue_bus_id: CueBusId,
        gain_db: f64,
    ) -> Result<(), CueMatrixError> {
        validate_gain_db(gain_db)?;
        let cell = self.ensure_cell(input_id, cue_bus_id)?;
        cell.gain_db = gain_db;
        if gain_db > MIN_GAIN_DB {
            cell.enabled = true;
        }
        self.bump_revision();
        self.push_audit(
            AuditEventKind::CueCellUpdated,
            Some(input_id),
            Some(cue_bus_id),
            format!("发送单元增益设为 {gain_db:.2} dB"),
        );
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_cell_pan(
        &mut self,
        input_id: InputChannelId,
        cue_bus_id: CueBusId,
        pan: f64,
    ) -> Result<(), CueMatrixError> {
        validate_pan(pan)?;
        let cell = self.ensure_cell(input_id, cue_bus_id)?;
        cell.pan = pan;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_cell_tap_point(
        &mut self,
        input_id: InputChannelId,
        cue_bus_id: CueBusId,
        tap_point: SendTapPoint,
    ) -> Result<(), CueMatrixError> {
        let cell = self.ensure_cell(input_id, cue_bus_id)?;
        cell.tap_point = tap_point;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_cell_mute(
        &mut self,
        input_id: InputChannelId,
        cue_bus_id: CueBusId,
        muted: bool,
    ) -> Result<(), CueMatrixError> {
        let cell = self.ensure_cell(input_id, cue_bus_id)?;
        cell.muted = muted;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_cell_solo(
        &mut self,
        input_id: InputChannelId,
        cue_bus_id: CueBusId,
        soloed: bool,
    ) -> Result<(), CueMatrixError> {
        let cell = self.ensure_cell(input_id, cue_bus_id)?;
        cell.soloed = soloed;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_cell_phase_invert(
        &mut self,
        input_id: InputChannelId,
        cue_bus_id: CueBusId,
        phase_invert: bool,
    ) -> Result<(), CueMatrixError> {
        let cell = self.ensure_cell(input_id, cue_bus_id)?;
        cell.phase_invert = phase_invert;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn set_cell_direct_mirror(
        &mut self,
        input_id: InputChannelId,
        cue_bus_id: CueBusId,
        mirror: bool,
    ) -> Result<(), CueMatrixError> {
        let cell = self.ensure_cell(input_id, cue_bus_id)?;
        cell.direct_hardware_mirror = mirror;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn copy_bus_mix(
        &mut self,
        source_bus: CueBusId,
        target_bus: CueBusId,
    ) -> Result<usize, CueMatrixError> {
        if !self.buses.contains_key(&source_bus) {
            return Err(CueMatrixError::CueBusNotFound(source_bus));
        }
        if !self.buses.contains_key(&target_bus) {
            return Err(CueMatrixError::CueBusNotFound(target_bus));
        }
        if source_bus == target_bus {
            return Ok(0);
        }
        let ch_ids: Vec<InputChannelId> = self.channels.keys().copied().collect();
        let mut copied = 0usize;
        for ch_id in ch_ids {
            if let Some(src) = self.sends.get(&(ch_id, source_bus)).cloned() {
                let mut dst = src;
                dst.cue_bus_id = target_bus;
                self.sends.insert((ch_id, target_bus), dst);
                copied = copied.saturating_add(1);
            }
        }
        if let Some(src_click) = self.click_routes.get(&source_bus).cloned() {
            let mut dst_click = src_click;
            dst_click.cue_bus_id = target_bus;
            self.click_routes.insert(target_bus, dst_click);
        }
        self.bump_revision();
        self.recompute_interlocks();
        Ok(copied)
    }

    pub fn reset_bus_sends(&mut self, cue_bus_id: CueBusId) -> Result<usize, CueMatrixError> {
        if !self.buses.contains_key(&cue_bus_id) {
            return Err(CueMatrixError::CueBusNotFound(cue_bus_id));
        }
        let ch_ids: Vec<InputChannelId> = self.channels.keys().copied().collect();
        let mut count = 0usize;
        for ch_id in ch_ids {
            self.sends
                .insert((ch_id, cue_bus_id), CueSendCell::new(ch_id, cue_bus_id));
            count = count.saturating_add(1);
        }
        self.bump_revision();
        self.push_audit(
            AuditEventKind::RouteReset,
            None,
            Some(cue_bus_id),
            format!("重置乐手耳机总线 {} 的全部发送单元", cue_bus_id.0),
        );
        self.recompute_interlocks();
        Ok(count)
    }

    pub fn normalize_bus_sends(
        &mut self,
        cue_bus_id: CueBusId,
        target_peak_dbfs: f64,
    ) -> Result<f64, CueMatrixError> {
        if !self.buses.contains_key(&cue_bus_id) {
            return Err(CueMatrixError::CueBusNotFound(cue_bus_id));
        }
        if !target_peak_dbfs.is_finite() || target_peak_dbfs < -60.0 || target_peak_dbfs > 0.0 {
            return Err(CueMatrixError::InvalidGainDb(target_peak_dbfs));
        }
        let frame = self.evaluate_bus_frame(cue_bus_id)?;
        if frame.active_send_count == 0 {
            return Ok(0.0);
        }
        let delta_db = target_peak_dbfs - frame.peak_dbfs;
        if delta_db.abs() < 0.05 {
            return Ok(0.0);
        }
        let ch_ids: Vec<InputChannelId> = self.channels.keys().copied().collect();
        for ch_id in ch_ids {
            if let Some(cell) = self.sends.get_mut(&(ch_id, cue_bus_id)) {
                if cell.enabled && cell.gain_db > MIN_GAIN_DB {
                    cell.gain_db = clamp_gain_db(cell.gain_db + delta_db);
                }
            }
        }
        self.bump_revision();
        self.push_audit(
            AuditEventKind::SafetyClampApplied,
            None,
            Some(cue_bus_id),
            format!("总线 {} 归一化发送增益调整 {delta_db:.2} dB", cue_bus_id.0),
        );
        self.recompute_interlocks();
        Ok(delta_db)
    }

    pub fn build_more_me_mix(
        &mut self,
        cue_bus_id: CueBusId,
        focus_channel: InputChannelId,
        focus_gain_db: f64,
        backing_gain_db: f64,
    ) -> Result<(), CueMatrixError> {
        if !self.buses.contains_key(&cue_bus_id) {
            return Err(CueMatrixError::CueBusNotFound(cue_bus_id));
        }
        if !self.channels.contains_key(&focus_channel) {
            return Err(CueMatrixError::ChannelNotFound(focus_channel));
        }
        validate_gain_db(focus_gain_db)?;
        validate_gain_db(backing_gain_db)?;
        let ch_ids: Vec<InputChannelId> = self.channels.keys().copied().collect();
        for ch_id in ch_ids {
            let cell = self
                .sends
                .entry((ch_id, cue_bus_id))
                .or_insert_with(|| CueSendCell::new(ch_id, cue_bus_id));
            cell.enabled = true;
            cell.muted = false;
            cell.pan = 0.0;
            if ch_id == focus_channel {
                cell.gain_db = focus_gain_db;
                cell.tap_point = SendTapPoint::HardwareDirectPreDsp;
                cell.direct_hardware_mirror = true;
            } else {
                cell.gain_db = backing_gain_db;
                cell.tap_point = SendTapPoint::PreFader;
            }
        }
        self.bump_revision();
        self.recompute_interlocks();
        Ok(())
    }

    pub fn metronome_config(&self) -> &MetronomeConfig {
        &self.metronome
    }

    pub fn set_metronome_config(&mut self, config: MetronomeConfig) -> Result<(), CueMatrixError> {
        config.validate()?;
        self.metronome = config;
        self.bump_revision();
        self.push_audit(
            AuditEventKind::ClickRouteUpdated,
            None,
            None,
            format!("更新节拍器配置：{:.1} BPM", self.metronome.tempo_bpm),
        );
        self.recompute_interlocks();
        Ok(())
    }

    pub fn bus_click_route(&self, cue_bus_id: CueBusId) -> Option<&BusClickRoute> {
        self.click_routes.get(&cue_bus_id)
    }

    pub fn set_bus_click_route(&mut self, route: BusClickRoute) -> Result<(), CueMatrixError> {
        if !self.buses.contains_key(&route.cue_bus_id) {
            return Err(CueMatrixError::CueBusNotFound(route.cue_bus_id));
        }
        route.validate()?;
        let bus_id = route.cue_bus_id;
        self.click_routes.insert(bus_id, route);
        self.bump_revision();
        self.push_audit(
            AuditEventKind::ClickRouteUpdated,
            None,
            Some(bus_id),
            format!("更新乐手耳机总线 {} 的节拍器路由", bus_id.0),
        );
        self.recompute_interlocks();
        Ok(())
    }

    pub fn is_click_active_on_bus(&self, cue_bus_id: CueBusId) -> bool {
        if !self.metronome.enabled {
            return false;
        }
        let Some(route) = self.click_routes.get(&cue_bus_id) else {
            return false;
        };
        if route.muted {
            return false;
        }
        match route.mode {
            ClickRoutingMode::Off => false,
            ClickRoutingMode::AllBuses | ClickRoutingMode::SelectedBuses => true,
            ClickRoutingMode::RecordOnly => self.transport.recording,
            ClickRoutingMode::CountInAndRecord => {
                self.transport.recording || self.transport.in_count_in
            }
            ClickRoutingMode::PreRollOnly => self.transport.in_pre_roll,
        }
    }

    pub fn click_accent_gain_db_for_beat(&self, beat_index_one_based: u8) -> f64 {
        let beats = self.metronome.beats_per_bar.max(1);
        let beat = ((beat_index_one_based.saturating_sub(1)) % beats) + 1;
        match self.metronome.accent_pattern {
            ClickAccentPattern::DownbeatOnly => {
                if beat == 1 {
                    self.metronome.accent_gain_db
                } else {
                    self.metronome.normal_gain_db
                }
            }
            ClickAccentPattern::StrongWeak => {
                if beat == 1 || (beats >= 4 && beat == (beats / 2) + 1) {
                    self.metronome.accent_gain_db
                } else {
                    self.metronome.normal_gain_db
                }
            }
            ClickAccentPattern::AllEqual => self.metronome.normal_gain_db,
            ClickAccentPattern::Custom => {
                if self.metronome.custom_accent_mask.contains(&beat) {
                    self.metronome.accent_gain_db
                } else {
                    self.metronome.normal_gain_db
                }
            }
        }
    }

    pub fn compute_click_gains_for_bus(&self, cue_bus_id: CueBusId) -> (f64, f64) {
        if !self.is_click_active_on_bus(cue_bus_id) {
            return (0.0, 0.0);
        }
        let (Some(route), Some(bus)) = (
            self.click_routes.get(&cue_bus_id),
            self.buses.get(&cue_bus_id),
        ) else {
            return (0.0, 0.0);
        };
        let beat_db = self.click_accent_gain_db_for_beat(self.transport.current_beat.max(1));
        let duck_db = if route.duck_during_talkback && self.is_talkback_active_for_bus(cue_bus_id) {
            self.talkback.dim_amount_db
        } else {
            0.0
        };
        let total_db = clamp_gain_db(beat_db + route.gain_db + route.accent_boost_db + duck_db);
        let lin = db_to_linear(total_db);
        let (pl, pr) = compute_pan_gains(route.pan, bus.pan_law);
        (lin * pl, lin * pr)
    }

    pub fn talkback_config(&self) -> &TalkbackConfig {
        &self.talkback
    }

    pub fn set_talkback_config(&mut self, config: TalkbackConfig) -> Result<(), CueMatrixError> {
        config.validate()?;
        if let Some(ch_id) = config.source_channel_id {
            if !self.channels.contains_key(&ch_id) {
                return Err(CueMatrixError::ChannelNotFound(ch_id));
            }
        }
        for bus_id in &config.target_buses {
            if !self.buses.contains_key(bus_id) {
                return Err(CueMatrixError::CueBusNotFound(*bus_id));
            }
        }
        self.talkback = config;
        if self.talkback.mute_on_record && self.transport.recording {
            self.talkback.active = false;
        }
        self.bump_revision();
        self.push_audit(
            AuditEventKind::TalkbackChanged,
            self.talkback.source_channel_id,
            None,
            "更新对讲与耳机衰减配置".to_string(),
        );
        self.recompute_interlocks();
        Ok(())
    }

    pub fn trigger_talkback(&mut self) -> Result<bool, CueMatrixError> {
        if self.talkback.mode == TalkbackMode::Off {
            return Ok(false);
        }
        if self.talkback.mute_on_record && self.transport.recording {
            self.talkback.active = false;
            return Ok(false);
        }
        self.talkback.active = true;
        self.bump_revision();
        self.recompute_interlocks();
        Ok(true)
    }

    pub fn release_talkback(&mut self) {
        self.talkback.active = false;
        self.bump_revision();
        self.recompute_interlocks();
    }

    pub fn is_talkback_active_for_bus(&self, cue_bus_id: CueBusId) -> bool {
        if !self.talkback.active || self.talkback.mode == TalkbackMode::Off {
            return false;
        }
        if self.talkback.mute_on_record && self.transport.recording {
            return false;
        }
        let Some(bus) = self.buses.get(&cue_bus_id) else {
            return false;
        };
        if !bus.talkback_receive_enabled {
            return false;
        }
        self.talkback.target_buses.is_empty() || self.talkback.target_buses.contains(&cue_bus_id)
    }

    pub fn effective_dim_db_for_bus(&self, cue_bus_id: CueBusId) -> f64 {
        let Some(bus) = self.buses.get(&cue_bus_id) else {
            return 0.0;
        };
        let mut dim_db = 0.0;
        if bus.dim_enabled {
            dim_db += bus.dim_attenuation_db;
        }
        if self.is_talkback_active_for_bus(cue_bus_id) {
            dim_db += self.talkback.dim_amount_db;
        }
        dim_db.max(MIN_GAIN_DB)
    }

    pub fn effective_software_monitor_enabled(&self, id: InputChannelId) -> Option<bool> {
        let ch = self.channels.get(&id)?;
        Some(ch.software_monitor_enabled && !ch.software_monitor_muted_by_interlock)
    }

    pub fn effective_hardware_direct_enabled(&self, id: InputChannelId) -> Option<bool> {
        let ch = self.channels.get(&id)?;
        Some(matches!(
            ch.effective_path,
            EffectiveMonitorPath::HardwareDirect | EffectiveMonitorPath::Blended
        ))
    }

    pub fn recompute_interlocks(&mut self) {
        let roundtrip_ms = self.latency_profile.software_roundtrip_ms();
        let any_channel_solo = self.channels.values().any(|c| c.solo);
        let any_bus_solo = self.buses.values().any(|b| b.soloed);
        let mut newly_interlocked = Vec::new();

        for ch in self.channels.values_mut() {
            let prev_interlock = ch.software_monitor_muted_by_interlock;
            let cfg = &ch.direct_config;
            let dsp_ok = cfg.hardware_dsp_available;

            let auto_engage = if !dsp_ok {
                false
            } else if ch.auto_engaged_direct {
                roundtrip_ms >= (cfg.auto_threshold_ms - cfg.hysteresis_ms).max(0.0)
            } else {
                roundtrip_ms >= cfg.auto_threshold_ms
            };
            ch.auto_engaged_direct = auto_engage;

            if ch.manual_mute {
                ch.effective_path = EffectiveMonitorPath::Muted;
                ch.software_monitor_muted_by_interlock = false;
                ch.mute_source = MonitorMuteSource::ManualMute;
                continue;
            }

            if any_channel_solo && !ch.solo {
                ch.effective_path = EffectiveMonitorPath::Muted;
                ch.software_monitor_muted_by_interlock = false;
                ch.mute_source = MonitorMuteSource::CueSoloExclusion;
                continue;
            }

            let desired_path = match cfg.mode {
                DirectMonitorMode::Off => EffectiveMonitorPath::Muted,
                DirectMonitorMode::HardwareDirect => {
                    if dsp_ok {
                        EffectiveMonitorPath::HardwareDirect
                    } else if cfg.allow_software_fallback {
                        EffectiveMonitorPath::SoftwareOnly
                    } else {
                        EffectiveMonitorPath::Muted
                    }
                }
                DirectMonitorMode::SoftwareOnly => EffectiveMonitorPath::SoftwareOnly,
                DirectMonitorMode::AutoByLatency => {
                    if auto_engage {
                        EffectiveMonitorPath::HardwareDirect
                    } else {
                        EffectiveMonitorPath::SoftwareOnly
                    }
                }
                DirectMonitorMode::Blend => {
                    if dsp_ok {
                        if cfg.blend_ratio <= SILENCE_LINEAR_EPS {
                            EffectiveMonitorPath::SoftwareOnly
                        } else if cfg.blend_ratio >= 1.0 - SILENCE_LINEAR_EPS {
                            EffectiveMonitorPath::HardwareDirect
                        } else {
                            EffectiveMonitorPath::Blended
                        }
                    } else if cfg.allow_software_fallback {
                        EffectiveMonitorPath::SoftwareOnly
                    } else {
                        EffectiveMonitorPath::Muted
                    }
                }
            };

            let mut soft_interlock = false;
            let mut mute_source = MonitorMuteSource::None;
            let mut final_path = desired_path;

            if ch.record_armed {
                match self.echo_policy {
                    EchoMitigationPolicy::StrictHardwareMuteSoft => {
                        if matches!(
                            desired_path,
                            EffectiveMonitorPath::HardwareDirect | EffectiveMonitorPath::Blended
                        ) {
                            soft_interlock = true;
                            final_path = EffectiveMonitorPath::HardwareDirect;
                            mute_source = MonitorMuteSource::RecordArmDirectInterlock;
                        }
                    }
                    EchoMitigationPolicy::SoftBypassWithFade => {
                        if matches!(desired_path, EffectiveMonitorPath::HardwareDirect) {
                            soft_interlock = true;
                            mute_source = MonitorMuteSource::RecordArmDirectInterlock;
                        }
                    }
                    EchoMitigationPolicy::WarnOnly => {}
                    EchoMitigationPolicy::AdaptiveByRoundtrip => {
                        if matches!(
                            desired_path,
                            EffectiveMonitorPath::HardwareDirect | EffectiveMonitorPath::Blended
                        ) && self.latency_profile.echo_delay_diff_ms() >= MIN_ECHO_RISK_DIFF_MS
                        {
                            soft_interlock = true;
                            final_path = EffectiveMonitorPath::HardwareDirect;
                            mute_source = MonitorMuteSource::EchoProtectionLockout;
                        }
                    }
                }
            }

            ch.effective_path = final_path;
            ch.software_monitor_muted_by_interlock = soft_interlock;
            ch.software_monitor_enabled = !matches!(
                final_path,
                EffectiveMonitorPath::Muted | EffectiveMonitorPath::HardwareDirect
            );
            ch.mute_source = mute_source;

            if soft_interlock && !prev_interlock {
                newly_interlocked.push(ch.id);
            }
        }

        for ch_id in newly_interlocked {
            self.push_audit(
                AuditEventKind::EchoInterlockTriggered,
                Some(ch_id),
                None,
                format!("通道 {} 启用防双耳回声软件监听静音互斥", ch_id.0),
            );
        }

        let bus_ids: Vec<CueBusId> = self.buses.keys().copied().collect();
        for bus_id in bus_ids {
            let Some(bus) = self.buses.get(&bus_id).cloned() else {
                continue;
            };
            let any_cell_solo = self
                .sends
                .values()
                .any(|c| c.cue_bus_id == bus_id && c.soloed);
            let bus_dim_db = self.effective_dim_db_for_bus(bus_id);
            let bus_muted = bus.muted || (any_bus_solo && !bus.soloed);
            let bus_master_lin = db_to_linear(
                bus.master_gain_db + headroom_offset_db(bus.headroom_mode) + bus_dim_db,
            );
            let (bm_l, bm_r) = compute_pan_gains(bus.master_pan, bus.pan_law);
            let polarity_sign = if bus.polarity_invert { -1.0 } else { 1.0 };

            let ch_ids: Vec<InputChannelId> = self.channels.keys().copied().collect();
            for ch_id in ch_ids {
                let Some(ch) = self.channels.get(&ch_id) else {
                    continue;
                };
                if let Some(cell) = self.sends.get_mut(&(ch_id, bus_id)) {
                    let cell_muted = !cell.enabled
                        || cell.muted
                        || bus_muted
                        || (any_cell_solo && !cell.soloed)
                        || ch.effective_path == EffectiveMonitorPath::Muted;
                    if cell_muted {
                        cell.effective_left_gain = 0.0;
                        cell.effective_right_gain = 0.0;
                        cell.effective_mute_source = if ch.mute_source != MonitorMuteSource::None {
                            ch.mute_source
                        } else if cell.muted || bus.muted {
                            MonitorMuteSource::ManualMute
                        } else if any_cell_solo && !cell.soloed {
                            MonitorMuteSource::CueSoloExclusion
                        } else if bus_dim_db < 0.0 {
                            MonitorMuteSource::TalkbackDim
                        } else {
                            MonitorMuteSource::None
                        };
                        continue;
                    }
                    let trim_db = match cell.tap_point {
                        SendTapPoint::HardwareDirectPreDsp => 0.0,
                        SendTapPoint::PreFader
                        | SendTapPoint::PostFader
                        | SendTapPoint::PostInsert => ch.input_trim_db,
                    };
                    let blend_scale = match ch.effective_path {
                        EffectiveMonitorPath::Blended => {
                            if cell.direct_hardware_mirror {
                                ch.direct_config.blend_ratio
                            } else {
                                1.0 - ch.direct_config.blend_ratio
                            }
                        }
                        _ => 1.0,
                    };
                    let phase_sign = if cell.phase_invert { -1.0 } else { 1.0 };
                    let send_lin = db_to_linear(cell.gain_db + trim_db) * blend_scale;
                    let (pl, pr) = compute_pan_gains(cell.pan, bus.pan_law);
                    let mut left =
                        send_lin * pl * bus_master_lin * bm_l * polarity_sign * phase_sign;
                    let mut right =
                        send_lin * pr * bus_master_lin * bm_r * polarity_sign * phase_sign;
                    if bus.mono_fold {
                        let mono = (left + right) * 0.5;
                        left = mono;
                        right = mono;
                    }
                    cell.effective_left_gain = left;
                    cell.effective_right_gain = right;
                    cell.effective_mute_source = if bus_dim_db < 0.0 {
                        MonitorMuteSource::TalkbackDim
                    } else if ch.software_monitor_muted_by_interlock {
                        ch.mute_source
                    } else {
                        MonitorMuteSource::None
                    };
                }
            }
        }
    }

    pub fn detect_echo_risks(&self) -> Vec<EchoRiskFinding> {
        let mut findings = Vec::new();
        let diff_ms = self.latency_profile.echo_delay_diff_ms();
        if diff_ms < MIN_ECHO_RISK_DIFF_MS {
            return findings;
        }
        let rt_ms = self.latency_profile.software_roundtrip_ms();
        let hw_ms = self.latency_profile.hardware_direct_ms();

        for ch in self.channels.values() {
            let dual_path_active = ch.effective_path == EffectiveMonitorPath::Blended
                || (ch.record_armed
                    && matches!(
                        ch.direct_config.mode,
                        DirectMonitorMode::HardwareDirect | DirectMonitorMode::Blend
                    )
                    && ch.software_monitor_enabled
                    && !ch.software_monitor_muted_by_interlock);
            if !dual_path_active {
                continue;
            }
            for bus_id in self.buses.keys().copied() {
                if let Some(cell) = self.sends.get(&(ch.id, bus_id)) {
                    if cell.enabled && !cell.muted && cell.gain_db > MIN_GAIN_DB {
                        let severity = if diff_ms >= CRITICAL_ECHO_RISK_DIFF_MS {
                            HealthSeverity::Critical
                        } else {
                            HealthSeverity::Warning
                        };
                        findings.push(EchoRiskFinding {
                            channel_id: ch.id,
                            cue_bus_id: bus_id,
                            severity,
                            roundtrip_ms: rt_ms,
                            hardware_direct_ms: hw_ms,
                            detail: format!(
                                "通道 {} 在耳机总线 {} 上同时存在硬件直通与软件监听，延迟差 {:.2} ms 易产生双耳回声与梳状滤波",
                                ch.id.0, bus_id.0, diff_ms
                            ),
                        });
                    }
                }
            }
        }
        findings
    }

    pub fn evaluate_bus_frame(
        &self,
        cue_bus_id: CueBusId,
    ) -> Result<CueMixGainFrame, CueMatrixError> {
        let bus = self
            .buses
            .get(&cue_bus_id)
            .ok_or(CueMatrixError::CueBusNotFound(cue_bus_id))?;
        let mut left_sq = 0.0_f64;
        let mut right_sq = 0.0_f64;
        let mut active_send_count = 0usize;

        for ((_, bus_id), cell) in &self.sends {
            if *bus_id != cue_bus_id {
                continue;
            }
            if cell.effective_left_gain.abs() > SILENCE_LINEAR_EPS
                || cell.effective_right_gain.abs() > SILENCE_LINEAR_EPS
            {
                active_send_count = active_send_count.saturating_add(1);
                left_sq += cell.effective_left_gain * cell.effective_left_gain;
                right_sq += cell.effective_right_gain * cell.effective_right_gain;
            }
        }

        let click_active = self.is_click_active_on_bus(cue_bus_id);
        let (click_l, click_r) = self.compute_click_gains_for_bus(cue_bus_id);
        if click_active {
            left_sq += click_l * click_l;
            right_sq += click_r * click_r;
        }

        let mut left_lin = left_sq.sqrt();
        let mut right_lin = right_sq.sqrt();
        let mut peak_lin = left_lin.max(right_lin);
        let mut limiter_reduction_db = 0.0;

        if bus.headroom_mode == HeadroomMode::SoftLimit && peak_lin > SILENCE_LINEAR_EPS {
            let (limited, reduction) = soft_limit_peak(peak_lin, bus.limiter_ceiling_dbfs);
            if reduction > 0.0 {
                let scale = limited / peak_lin;
                left_lin *= scale;
                right_lin *= scale;
                peak_lin = limited;
                limiter_reduction_db = reduction;
            }
        }

        let peak_dbfs = linear_to_db(peak_lin);
        let clipped = peak_dbfs > bus.limiter_ceiling_dbfs + 0.05;

        Ok(CueMixGainFrame {
            cue_bus_id,
            left_linear: left_lin,
            right_linear: right_lin,
            peak_dbfs,
            clipped,
            limiter_reduction_db,
            active_send_count,
            click_active,
            click_left_gain: click_l,
            click_right_gain: click_r,
            talkback_dim_db: self.effective_dim_db_for_bus(cue_bus_id),
        })
    }

    pub fn evaluate_all_buses(&self) -> Vec<CueMixGainFrame> {
        let mut frames = Vec::with_capacity(self.buses.len());
        for bus_id in self.buses.keys().copied() {
            if let Ok(frame) = self.evaluate_bus_frame(bus_id) {
                frames.push(frame);
            }
        }
        frames
    }

    pub fn build_hardware_dsp_plan(&self) -> HardwareDspPlan {
        let mut patches = Vec::new();
        for ((ch_id, bus_id), cell) in &self.sends {
            let (Some(ch), Some(bus)) = (self.channels.get(ch_id), self.buses.get(bus_id)) else {
                continue;
            };
            if !cell.direct_hardware_mirror || !ch.direct_config.hardware_dsp_available {
                continue;
            }
            if !matches!(
                ch.effective_path,
                EffectiveMonitorPath::HardwareDirect | EffectiveMonitorPath::Blended
            ) {
                continue;
            }
            if cell.effective_left_gain.abs() <= SILENCE_LINEAR_EPS
                && cell.effective_right_gain.abs() <= SILENCE_LINEAR_EPS
            {
                continue;
            }
            patches.push(HardwareDspPatch {
                route_id: make_route_id(*ch_id, *bus_id),
                input_id: *ch_id,
                cue_bus_id: *bus_id,
                hardware_output_pair_start: bus.hardware_output_pair_start,
                left_gain: cell.effective_left_gain,
                right_gain: cell.effective_right_gain,
                phase_invert: cell.phase_invert ^ bus.polarity_invert,
                direct_bypass_soft: ch.software_monitor_muted_by_interlock,
            });
        }
        let max_crosspoints = (MAX_INPUT_CHANNELS * MAX_CUE_BUSES).max(1) as f64;
        let active_crosspoints = patches.len();
        let estimated_dsp_load_pct =
            ((active_crosspoints as f64 / max_crosspoints) * 100.0).clamp(0.0, 100.0);
        HardwareDspPlan {
            device_id: self.latency_profile.device_id,
            patches,
            active_crosspoints,
            estimated_dsp_load_pct,
            worst_case_latency_us: self.latency_profile.hardware_direct_us(),
        }
    }

    pub fn generate_health_report(&self) -> MatrixHealthReport {
        let findings = self.detect_echo_risks();
        let frames = self.evaluate_all_buses();
        let clipping_bus_count = frames.iter().filter(|f| f.clipped).count();
        let armed_channels = self.channels.values().filter(|c| c.record_armed).count();
        let interlocked_channels = self
            .channels
            .values()
            .filter(|c| c.software_monitor_muted_by_interlock)
            .count();

        let mut severity = HealthSeverity::Info;
        for f in &findings {
            if f.severity > severity {
                severity = f.severity;
            }
        }
        if clipping_bus_count > 0 && severity < HealthSeverity::Warning {
            severity = HealthSeverity::Warning;
        }

        MatrixHealthReport {
            severity,
            total_channels: self.channels.len(),
            total_buses: self.buses.len(),
            armed_channels,
            interlocked_channels,
            echo_risk_count: findings.len(),
            clipping_bus_count,
            findings,
        }
    }

    pub fn channel_summary(&self, id: InputChannelId) -> Option<ChannelRouteSummary> {
        let ch = self.channels.get(&id)?;
        let active_bus_count = self
            .sends
            .values()
            .filter(|c| {
                c.input_id == id
                    && (c.effective_left_gain.abs() > SILENCE_LINEAR_EPS
                        || c.effective_right_gain.abs() > SILENCE_LINEAR_EPS)
            })
            .count();
        Some(ChannelRouteSummary {
            id: ch.id,
            label: ch.label.clone(),
            record_armed: ch.record_armed,
            effective_path: ch.effective_path,
            software_muted_by_interlock: ch.software_monitor_muted_by_interlock,
            active_bus_count,
        })
    }

    pub fn bus_summary(&self, id: CueBusId) -> Option<CueBusSummary> {
        let bus = self.buses.get(&id)?;
        let frame = self.evaluate_bus_frame(id).ok()?;
        Some(CueBusSummary {
            id: bus.id,
            musician_label: bus.musician_label.clone(),
            muted: bus.muted,
            soloed: bus.soloed,
            active_send_count: frame.active_send_count,
            click_active: frame.click_active,
            peak_dbfs: frame.peak_dbfs,
            clipped: frame.clipped,
        })
    }

    pub fn diagnostics(&self) -> CueMatrixDiagnostics {
        let channel_summaries = self
            .channels
            .keys()
            .filter_map(|id| self.channel_summary(*id))
            .collect();
        let bus_summaries = self
            .buses
            .keys()
            .filter_map(|id| self.bus_summary(*id))
            .collect();
        CueMatrixDiagnostics {
            revision: self.revision,
            echo_policy: self.echo_policy,
            latency_direct_ms: self.latency_profile.hardware_direct_ms(),
            latency_roundtrip_ms: self.latency_profile.software_roundtrip_ms(),
            channel_summaries,
            bus_summaries,
            health: self.generate_health_report(),
            snapshot_count: self.snapshots.len(),
            audit_count: self.audit_log.len(),
        }
    }

    pub fn capture_snapshot(&mut self, name: &str) -> Result<SnapshotId, CueMatrixError> {
        if self.snapshots.len() >= MAX_SNAPSHOTS {
            return Err(CueMatrixError::SnapshotCapacityExceeded(MAX_SNAPSHOTS));
        }
        let clean_name = validate_non_empty_name(name)?;
        if self.snapshots.values().any(|s| s.name == clean_name) {
            return Err(CueMatrixError::SnapshotNameDuplicate(clean_name));
        }
        let id = SnapshotId(self.next_snapshot_id);
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        let snap = MatrixSnapshot {
            id,
            name: clean_name.clone(),
            captured_revision: self.revision,
            channels: self.channels.clone(),
            buses: self.buses.clone(),
            sends: self.sends.clone(),
            click_routes: self.click_routes.clone(),
            metronome: self.metronome.clone(),
            talkback: self.talkback.clone(),
        };
        self.snapshots.insert(id, snap);
        self.push_audit(
            AuditEventKind::SnapshotCaptured,
            None,
            None,
            format!("保存混音快照：{clean_name}"),
        );
        Ok(id)
    }

    pub fn recall_snapshot(&mut self, id: SnapshotId) -> Result<(), CueMatrixError> {
        let snap = self
            .snapshots
            .get(&id)
            .cloned()
            .ok_or(CueMatrixError::SnapshotNotFound(id))?;
        self.channels = snap.channels;
        self.buses = snap.buses;
        self.sends = snap.sends;
        self.click_routes = snap.click_routes;
        self.metronome = snap.metronome;
        self.talkback = snap.talkback;
        self.bump_revision();
        self.recompute_interlocks();
        self.push_audit(
            AuditEventKind::SnapshotRecalled,
            None,
            None,
            format!("恢复混音快照：{}", snap.name),
        );
        Ok(())
    }

    pub fn rename_snapshot(
        &mut self,
        id: SnapshotId,
        new_name: &str,
    ) -> Result<(), CueMatrixError> {
        let clean = validate_non_empty_name(new_name)?;
        if self
            .snapshots
            .values()
            .any(|s| s.id != id && s.name == clean)
        {
            return Err(CueMatrixError::SnapshotNameDuplicate(clean));
        }
        let snap = self
            .snapshots
            .get_mut(&id)
            .ok_or(CueMatrixError::SnapshotNotFound(id))?;
        snap.name = clean;
        Ok(())
    }

    pub fn delete_snapshot(&mut self, id: SnapshotId) -> Result<MatrixSnapshot, CueMatrixError> {
        self.snapshots
            .remove(&id)
            .ok_or(CueMatrixError::SnapshotNotFound(id))
    }

    pub fn list_snapshots(&self) -> Vec<(SnapshotId, String, u64)> {
        self.snapshots
            .values()
            .map(|s| (s.id, s.name.clone(), s.captured_revision))
            .collect()
    }

    pub fn audit_log(&self) -> &[MatrixAuditEntry] {
        &self.audit_log
    }

    pub fn clear_audit_log(&mut self) {
        self.audit_log.clear();
    }

    pub fn reset_all_mutes_and_solos(&mut self) {
        for ch in self.channels.values_mut() {
            ch.manual_mute = false;
            ch.solo = false;
        }
        for bus in self.buses.values_mut() {
            bus.muted = false;
            bus.soloed = false;
        }
        for cell in self.sends.values_mut() {
            cell.muted = false;
            cell.soloed = false;
        }
        self.bump_revision();
        self.recompute_interlocks();
    }

    pub fn disarm_all_channels(&mut self) {
        for ch in self.channels.values_mut() {
            ch.record_armed = false;
        }
        self.bump_revision();
        self.recompute_interlocks();
    }

    pub fn mute_all_buses(&mut self, muted: bool) {
        for bus in self.buses.values_mut() {
            bus.muted = muted;
        }
        self.bump_revision();
        self.recompute_interlocks();
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    fn push_audit(
        &mut self,
        kind: AuditEventKind,
        channel_id: Option<InputChannelId>,
        cue_bus_id: Option<CueBusId>,
        detail: String,
    ) {
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            self.audit_log.remove(0);
        }
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(MatrixAuditEntry {
            sequence: seq,
            kind,
            channel_id,
            cue_bus_id,
            detail,
        });
    }
}

#[cfg(test)]
mod tests;
