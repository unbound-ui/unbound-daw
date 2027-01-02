use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::{FRAC_PI_2, PI};
use std::fmt;

const MIN_PREAMP_GAIN_DB: f64 = 0.0;
const MAX_PREAMP_GAIN_DB: f64 = 75.0;
const MIN_CROSSPOINT_GAIN_DB: f64 = -120.0;
const MAX_CROSSPOINT_GAIN_DB: f64 = 12.0;
const MUTE_FLOOR_DB: f64 = -120.0;
const MIN_OUTPUT_TRIM_DB: f64 = -60.0;
const MAX_OUTPUT_TRIM_DB: f64 = 12.0;
const MIN_ATTENUATION_DB: f64 = 0.0;
const MAX_ATTENUATION_DB: f64 = 40.0;
const DEFAULT_PAD_ATTENUATION_DB: f64 = 20.0;
const DEFAULT_DIM_ATTENUATION_DB: f64 = 20.0;
const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_PRE_MUTE_SETTLE_MS: u32 = 25;
const DEFAULT_PHANTOM_POST_SETTLE_MS: u32 = 1_200;
const DEFAULT_RELAY_POST_SETTLE_MS: u32 = 60;
const DEFAULT_UNMUTE_RAMP_MS: u32 = 20;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PhysicalInputId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MonitorBusId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DawTrackId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StereoLinkGroupId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MatrixCrosspointKey {
    pub input_id: PhysicalInputId,
    pub bus_id: MonitorBusId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatrixDiagnostic {
    pub code: String,
    pub severity: DiagnosticSeverity,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MonitorMatrixError {
    InvalidConfiguration(String),
    InputNotFound(PhysicalInputId),
    BusNotFound(MonitorBusId),
    TrackNotFound(DawTrackId),
    StereoGroupNotFound(StereoLinkGroupId),
    DuplicateIdentifier(String),
    OutOfRangeValue(String),
    UnsafePreampCombination(String),
    PreampInterlockActive(String),
    StereoLinkViolation(String),
    DoubleMonitoringConflict(String),
    HardwareDspBudgetExceeded(String),
}

impl fmt::Display for MonitorMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfiguration(msg) => write!(f, "配置无效：{}", msg),
            Self::InputNotFound(id) => write!(f, "未找到物理输入通道 {}", id.0),
            Self::BusNotFound(id) => write!(f, "未找到监听输出总线 {}", id.0),
            Self::TrackNotFound(id) => write!(f, "未找到 DAW 轨道 {}", id.0),
            Self::StereoGroupNotFound(id) => write!(f, "未找到立体声偶联组 {}", id.0),
            Self::DuplicateIdentifier(msg) => write!(f, "标识符重复：{}", msg),
            Self::OutOfRangeValue(msg) => write!(f, "参数超出允许范围：{}", msg),
            Self::UnsafePreampCombination(msg) => write!(f, "不安全的话放组合：{}", msg),
            Self::PreampInterlockActive(msg) => write!(f, "话放保护联锁占用中：{}", msg),
            Self::StereoLinkViolation(msg) => write!(f, "立体声偶联约束冲突：{}", msg),
            Self::DoubleMonitoringConflict(msg) => write!(f, "双影监听冲突：{}", msg),
            Self::HardwareDspBudgetExceeded(msg) => write!(f, "硬件 DSP 矩阵预算超限：{}", msg),
        }
    }
}

impl Error for MonitorMatrixError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum InputImpedanceMode {
    MicBalanced,
    LineBalanced,
    HiZInstrument,
}

impl InputImpedanceMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MicBalanced => "平衡话筒输入",
            Self::LineBalanced => "平衡线路输入",
            Self::HiZInstrument => "高阻乐器输入",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PhysicalInputChannel {
    pub id: PhysicalInputId,
    pub label: String,
    pub preamp_gain_db: f64,
    pub impedance_mode: InputImpedanceMode,
    pub phantom_48v_enabled: bool,
    pub pad_enabled: bool,
    pub pad_attenuation_db: f64,
    pub polarity_inverted: bool,
    pub hardware_muted: bool,
    pub nominal_input_dbfs: f64,
    pub stereo_group_id: Option<StereoLinkGroupId>,
    pub supports_phantom_48v: bool,
    pub supports_hi_z: bool,
    pub supports_pad: bool,
}

impl PhysicalInputChannel {
    pub fn new(id: PhysicalInputId, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            preamp_gain_db: 0.0,
            impedance_mode: InputImpedanceMode::MicBalanced,
            phantom_48v_enabled: false,
            pad_enabled: false,
            pad_attenuation_db: DEFAULT_PAD_ATTENUATION_DB,
            polarity_inverted: false,
            hardware_muted: false,
            nominal_input_dbfs: -18.0,
            stereo_group_id: None,
            supports_phantom_48v: true,
            supports_hi_z: true,
            supports_pad: true,
        }
    }

    pub fn effective_preamp_gain_db(&self) -> f64 {
        let pad_cut = if self.pad_enabled {
            self.pad_attenuation_db
        } else {
            0.0
        };
        self.preamp_gain_db - pad_cut
    }

    pub fn validate(&self) -> Result<(), MonitorMatrixError> {
        if self.label.trim().is_empty() {
            return Err(MonitorMatrixError::InvalidConfiguration(format!(
                "物理输入通道 {} 名称不能为空",
                self.id.0
            )));
        }
        if !self.preamp_gain_db.is_finite()
            || self.preamp_gain_db < MIN_PREAMP_GAIN_DB
            || self.preamp_gain_db > MAX_PREAMP_GAIN_DB
        {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "物理输入通道 {} 话放增益 {:.2} dB 超出 [{:.1}, {:.1}] dB 范围",
                self.id.0, self.preamp_gain_db, MIN_PREAMP_GAIN_DB, MAX_PREAMP_GAIN_DB
            )));
        }
        if !self.pad_attenuation_db.is_finite()
            || self.pad_attenuation_db < MIN_ATTENUATION_DB
            || self.pad_attenuation_db > MAX_ATTENUATION_DB
        {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "物理输入通道 {} 衰减垫 {:.2} dB 超出 [{:.1}, {:.1}] dB 范围",
                self.id.0, self.pad_attenuation_db, MIN_ATTENUATION_DB, MAX_ATTENUATION_DB
            )));
        }
        if !self.nominal_input_dbfs.is_finite()
            || self.nominal_input_dbfs < MUTE_FLOOR_DB
            || self.nominal_input_dbfs > 0.0
        {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "物理输入通道 {} 标称输入电平 {:.2} dBFS 超出 [{:.1}, 0.0] dBFS 范围",
                self.id.0, self.nominal_input_dbfs, MUTE_FLOOR_DB
            )));
        }
        if self.phantom_48v_enabled && !self.supports_phantom_48v {
            return Err(MonitorMatrixError::UnsafePreampCombination(format!(
                "物理输入通道 {} 硬件不支持 48V 幻象电源",
                self.id.0
            )));
        }
        if self.impedance_mode == InputImpedanceMode::HiZInstrument && !self.supports_hi_z {
            return Err(MonitorMatrixError::UnsafePreampCombination(format!(
                "物理输入通道 {} 硬件不支持高阻乐器输入模式",
                self.id.0
            )));
        }
        if self.pad_enabled && !self.supports_pad {
            return Err(MonitorMatrixError::UnsafePreampCombination(format!(
                "物理输入通道 {} 硬件不支持衰减垫切换",
                self.id.0
            )));
        }
        if self.phantom_48v_enabled && self.impedance_mode == InputImpedanceMode::HiZInstrument {
            return Err(MonitorMatrixError::UnsafePreampCombination(format!(
                "物理输入通道 {} 禁止同时启用 48V 幻象电源与高阻乐器输入，存在直流击穿与设备损坏风险",
                self.id.0
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorBusKind {
    ControlRoomMain,
    ControlRoomAlt,
    HeadphoneCue,
    StudioFoldback,
    HardwareLoopback,
}

impl MonitorBusKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ControlRoomMain => "控制室主监听",
            Self::ControlRoomAlt => "控制室副监听",
            Self::HeadphoneCue => "耳机提示监听",
            Self::StudioFoldback => "录音棚返听",
            Self::HardwareLoopback => "硬件内录回环",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MonitorOutputBus {
    pub id: MonitorBusId,
    pub label: String,
    pub kind: MonitorBusKind,
    pub output_trim_db: f64,
    pub dim_enabled: bool,
    pub dim_attenuation_db: f64,
    pub mono_sum: bool,
    pub muted: bool,
    pub talkback_dim_interlock: bool,
    pub max_headroom_dbfs: f64,
}

impl MonitorOutputBus {
    pub fn new(id: MonitorBusId, label: impl Into<String>, kind: MonitorBusKind) -> Self {
        Self {
            id,
            label: label.into(),
            kind,
            output_trim_db: 0.0,
            dim_enabled: false,
            dim_attenuation_db: DEFAULT_DIM_ATTENUATION_DB,
            mono_sum: false,
            muted: false,
            talkback_dim_interlock: kind == MonitorBusKind::ControlRoomMain
                || kind == MonitorBusKind::ControlRoomAlt,
            max_headroom_dbfs: -0.3,
        }
    }

    pub fn effective_trim_db(&self, talkback_active: bool) -> f64 {
        let mut trim = self.output_trim_db;
        if self.dim_enabled || (talkback_active && self.talkback_dim_interlock) {
            trim -= self.dim_attenuation_db;
        }
        trim
    }

    pub fn validate(&self) -> Result<(), MonitorMatrixError> {
        if self.label.trim().is_empty() {
            return Err(MonitorMatrixError::InvalidConfiguration(format!(
                "监听输出总线 {} 名称不能为空",
                self.id.0
            )));
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "监听输出总线 {} 输出微调 {:.2} dB 超出 [{:.1}, {:.1}] dB 范围",
                self.id.0, self.output_trim_db, MIN_OUTPUT_TRIM_DB, MAX_OUTPUT_TRIM_DB
            )));
        }
        if !self.dim_attenuation_db.is_finite()
            || self.dim_attenuation_db < MIN_ATTENUATION_DB
            || self.dim_attenuation_db > MAX_ATTENUATION_DB
        {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "监听输出总线 {} 压低衰减 {:.2} dB 超出 [{:.1}, {:.1}] dB 范围",
                self.id.0, self.dim_attenuation_db, MIN_ATTENUATION_DB, MAX_ATTENUATION_DB
            )));
        }
        if !self.max_headroom_dbfs.is_finite()
            || self.max_headroom_dbfs < -24.0
            || self.max_headroom_dbfs > 0.0
        {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "监听输出总线 {} 余量上限 {:.2} dBFS 超出 [-24.0, 0.0] dBFS 范围",
                self.id.0, self.max_headroom_dbfs
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanLaw {
    ConstantPowerNeg3Db,
    ConstantPowerNeg4p5Db,
    LinearZeroDb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrosspointTapPoint {
    PrePreampFader,
    PostPreampGain,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatrixCrosspoint {
    pub key: MatrixCrosspointKey,
    pub enabled: bool,
    pub gain_db: f64,
    pub pan: f64,
    pub pan_law: PanLaw,
    pub tap_point: CrosspointTapPoint,
    pub phase_invert: bool,
    pub muted: bool,
    pub solo: bool,
}

impl MatrixCrosspoint {
    pub fn new(input_id: PhysicalInputId, bus_id: MonitorBusId) -> Self {
        Self {
            key: MatrixCrosspointKey { input_id, bus_id },
            enabled: true,
            gain_db: 0.0,
            pan: 0.0,
            pan_law: PanLaw::ConstantPowerNeg3Db,
            tap_point: CrosspointTapPoint::PostPreampGain,
            phase_invert: false,
            muted: false,
            solo: false,
        }
    }

    pub fn validate(&self) -> Result<(), MonitorMatrixError> {
        if !self.gain_db.is_finite()
            || self.gain_db < MIN_CROSSPOINT_GAIN_DB
            || self.gain_db > MAX_CROSSPOINT_GAIN_DB
        {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "矩阵交叉点 ({} -> {}) 增益 {:.2} dB 超出 [{:.1}, {:.1}] dB 范围",
                self.key.input_id.0,
                self.key.bus_id.0,
                self.gain_db,
                MIN_CROSSPOINT_GAIN_DB,
                MAX_CROSSPOINT_GAIN_DB
            )));
        }
        if !self.pan.is_finite() || self.pan < -1.0 || self.pan > 1.0 {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "矩阵交叉点 ({} -> {}) 声像 {:.3} 超出 [-1.0, 1.0] 范围",
                self.key.input_id.0, self.key.bus_id.0, self.pan
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrosspointLinearGains {
    pub left_linear: f64,
    pub right_linear: f64,
    pub effective_db: f64,
    pub active_audible: bool,
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MUTE_FLOOR_DB {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 1e-6 {
        MUTE_FLOOR_DB
    } else {
        (20.0 * linear.log10()).max(MUTE_FLOOR_DB)
    }
}

pub fn compute_pan_coefficients(
    pan: f64,
    pan_law: PanLaw,
) -> Result<(f64, f64), MonitorMatrixError> {
    if !pan.is_finite() || pan < -1.0 || pan > 1.0 {
        return Err(MonitorMatrixError::OutOfRangeValue(format!(
            "声像值 {:.3} 超出 [-1.0, 1.0] 范围",
            pan
        )));
    }
    let normalized = (pan + 1.0) * 0.5;
    let angle = normalized * FRAC_PI_2;
    let (left, right) = match pan_law {
        PanLaw::ConstantPowerNeg3Db => (angle.cos(), angle.sin()),
        PanLaw::ConstantPowerNeg4p5Db => {
            let lin_l = 1.0 - normalized;
            let lin_r = normalized;
            ((angle.cos() * lin_l).sqrt(), (angle.sin() * lin_r).sqrt())
        }
        PanLaw::LinearZeroDb => {
            let left_g = (1.0 - pan).min(1.0);
            let right_g = (1.0 + pan).min(1.0);
            (left_g, right_g)
        }
    };
    Ok((left, right))
}

#[derive(Clone, Debug, PartialEq)]
pub struct BusMixEvaluation {
    pub bus_id: MonitorBusId,
    pub active_crosspoint_count: usize,
    pub solo_active: bool,
    pub combined_left_rms_linear: f64,
    pub combined_right_rms_linear: f64,
    pub combined_left_dbfs: f64,
    pub combined_right_dbfs: f64,
    pub clipping_risk: bool,
    pub crosspoint_gains: BTreeMap<PhysicalInputId, CrosspointLinearGains>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoftwareMonitorMode {
    Off,
    AutoOnArm,
    AlwaysOn,
    TapeInputStyle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportMonitorState {
    Stopped,
    Playing,
    Recording,
    PunchIn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DoubleMonitoringPolicy {
    AutoMuteSoftwareOnHardwareDirect,
    AutoMuteHardwareOnSoftwareFx,
    ForceHardwareDirectOnArm,
    StrictRejectOverlap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CombFilterSeverity {
    None,
    SubtlePhasing,
    SevereCombFiltering,
    AudibleSlapbackEcho,
}

impl CombFilterSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无双影风险",
            Self::SubtlePhasing => "轻微相位偏移",
            Self::SevereCombFiltering => "严重梳状滤波",
            Self::AudibleSlapbackEcho => "可闻双影回声",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DawTrackMonitorBinding {
    pub track_id: DawTrackId,
    pub track_name: String,
    pub bound_inputs: BTreeSet<PhysicalInputId>,
    pub target_buses: BTreeSet<MonitorBusId>,
    pub record_armed: bool,
    pub software_mode: SoftwareMonitorMode,
    pub software_monitoring_requested: bool,
    pub software_roundtrip_latency_samples: u32,
    pub requires_software_fx_monitor: bool,
}

impl DawTrackMonitorBinding {
    pub fn new(track_id: DawTrackId, track_name: impl Into<String>) -> Self {
        Self {
            track_id,
            track_name: track_name.into(),
            bound_inputs: BTreeSet::new(),
            target_buses: BTreeSet::new(),
            record_armed: false,
            software_mode: SoftwareMonitorMode::AutoOnArm,
            software_monitoring_requested: true,
            software_roundtrip_latency_samples: 256,
            requires_software_fx_monitor: false,
        }
    }

    pub fn wants_software_monitor(&self, transport: TransportMonitorState) -> bool {
        if !self.software_monitoring_requested {
            return false;
        }
        match self.software_mode {
            SoftwareMonitorMode::Off => false,
            SoftwareMonitorMode::AutoOnArm => self.record_armed,
            SoftwareMonitorMode::AlwaysOn => true,
            SoftwareMonitorMode::TapeInputStyle => {
                self.record_armed
                    && (transport == TransportMonitorState::Stopped
                        || transport == TransportMonitorState::Recording
                        || transport == TransportMonitorState::PunchIn)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CombFilterAnalysis {
    pub differential_delay_ms: f64,
    pub first_notch_hz: Option<f64>,
    pub notch_spacing_hz: Option<f64>,
    pub severity: CombFilterSeverity,
}

pub fn analyze_comb_filter(
    sample_rate_hz: u32,
    hardware_latency_samples: u32,
    software_roundtrip_samples: u32,
) -> Result<CombFilterAnalysis, MonitorMatrixError> {
    if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(MonitorMatrixError::OutOfRangeValue(format!(
            "采样率 {} Hz 超出 [{}, {}] Hz 范围",
            sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
        )));
    }
    let diff_samples = software_roundtrip_samples.saturating_sub(hardware_latency_samples);
    let diff_ms = (diff_samples as f64) * 1000.0 / (sample_rate_hz as f64);
    if diff_samples == 0 || diff_ms < 0.05 {
        return Ok(CombFilterAnalysis {
            differential_delay_ms: diff_ms,
            first_notch_hz: None,
            notch_spacing_hz: None,
            severity: CombFilterSeverity::None,
        });
    }
    let first_notch_hz = 1000.0 / (2.0 * diff_ms);
    let notch_spacing_hz = 1000.0 / diff_ms;
    let severity = if diff_ms < 0.5 {
        CombFilterSeverity::SubtlePhasing
    } else if diff_ms <= 20.0 {
        CombFilterSeverity::SevereCombFiltering
    } else {
        CombFilterSeverity::AudibleSlapbackEcho
    };
    Ok(CombFilterAnalysis {
        differential_delay_ms: diff_ms,
        first_notch_hz: Some(first_notch_hz),
        notch_spacing_hz: Some(notch_spacing_hz),
        severity,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackMonitoringDecision {
    pub track_id: DawTrackId,
    pub hardware_direct_active: bool,
    pub software_monitoring_effective: bool,
    pub software_auto_muted: bool,
    pub hardware_auto_muted: bool,
    pub overlapping_buses: BTreeSet<MonitorBusId>,
    pub comb_filter: CombFilterAnalysis,
    pub reason_zh: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreampSwitchTarget {
    Phantom48v(bool),
    Impedance(InputImpedanceMode),
    Pad(bool),
}

impl PreampSwitchTarget {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Phantom48v(true) => "开启 48V 幻象电源",
            Self::Phantom48v(false) => "关闭 48V 幻象电源",
            Self::Impedance(InputImpedanceMode::MicBalanced) => "切换至平衡话筒输入",
            Self::Impedance(InputImpedanceMode::LineBalanced) => "切换至平衡线路输入",
            Self::Impedance(InputImpedanceMode::HiZInstrument) => "切换至高阻乐器输入",
            Self::Pad(true) => "启用输入衰减垫",
            Self::Pad(false) => "关闭输入衰减垫",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterlockPhase {
    Idle,
    PreSwitchMuting,
    SettlingBeforeSwitch,
    ApplyingHardwareSwitch,
    SettlingAfterSwitch,
    UnmutingRamp,
    Completed,
    Aborted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreampInterlockTimingConfig {
    pub pre_mute_settle_ms: u32,
    pub phantom_post_switch_settle_ms: u32,
    pub relay_post_switch_settle_ms: u32,
    pub unmute_ramp_ms: u32,
}

impl Default for PreampInterlockTimingConfig {
    fn default() -> Self {
        Self {
            pre_mute_settle_ms: DEFAULT_PRE_MUTE_SETTLE_MS,
            phantom_post_switch_settle_ms: DEFAULT_PHANTOM_POST_SETTLE_MS,
            relay_post_switch_settle_ms: DEFAULT_RELAY_POST_SETTLE_MS,
            unmute_ramp_ms: DEFAULT_UNMUTE_RAMP_MS,
        }
    }
}

impl PreampInterlockTimingConfig {
    pub fn validate(&self) -> Result<(), MonitorMatrixError> {
        if self.pre_mute_settle_ms < 5 || self.pre_mute_settle_ms > 500 {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "切换前静音稳定时间 {} ms 超出 [5, 500] ms 范围",
                self.pre_mute_settle_ms
            )));
        }
        if self.phantom_post_switch_settle_ms < 200 || self.phantom_post_switch_settle_ms > 5_000 {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "48V 幻象电源充放电稳定时间 {} ms 超出 [200, 5000] ms 范围",
                self.phantom_post_switch_settle_ms
            )));
        }
        if self.relay_post_switch_settle_ms < 10 || self.relay_post_switch_settle_ms > 1_000 {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "高阻或衰减垫继电器稳定时间 {} ms 超出 [10, 1000] ms 范围",
                self.relay_post_switch_settle_ms
            )));
        }
        if self.unmute_ramp_ms < 5 || self.unmute_ramp_ms > 500 {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "恢复解静音淡入时间 {} ms 超出 [5, 500] ms 范围",
                self.unmute_ramp_ms
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreampInterlockSession {
    pub session_id: u64,
    pub affected_inputs: BTreeSet<PhysicalInputId>,
    pub affected_crosspoints: BTreeSet<MatrixCrosspointKey>,
    pub target: PreampSwitchTarget,
    pub phase: InterlockPhase,
    pub elapsed_ms_in_phase: u32,
    pub required_pre_mute_ms: u32,
    pub required_post_switch_ms: u32,
    pub required_unmute_ramp_ms: u32,
    pub prior_input_mutes: BTreeMap<PhysicalInputId, bool>,
    pub prior_crosspoint_mutes: BTreeMap<MatrixCrosspointKey, bool>,
    pub hardware_applied: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StereoLinkPanSyncMode {
    MirrorOpposite,
    IdenticalPan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StereoLinkSyncPolicy {
    pub sync_preamp_gain: bool,
    pub sync_phantom_48v: bool,
    pub sync_impedance_mode: bool,
    pub sync_pad: bool,
    pub sync_polarity: bool,
    pub sync_crosspoint_gain: bool,
    pub pan_sync_mode: StereoLinkPanSyncMode,
    pub max_gain_delta_db: f64,
    pub max_pan_asymmetry: f64,
}

impl Default for StereoLinkSyncPolicy {
    fn default() -> Self {
        Self {
            sync_preamp_gain: true,
            sync_phantom_48v: true,
            sync_impedance_mode: true,
            sync_pad: true,
            sync_polarity: true,
            sync_crosspoint_gain: true,
            pan_sync_mode: StereoLinkPanSyncMode::MirrorOpposite,
            max_gain_delta_db: 0.1,
            max_pan_asymmetry: 0.02,
        }
    }
}

impl StereoLinkSyncPolicy {
    pub fn validate(&self) -> Result<(), MonitorMatrixError> {
        if !self.max_gain_delta_db.is_finite()
            || self.max_gain_delta_db < 0.0
            || self.max_gain_delta_db > 6.0
        {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "立体声偶联允许增益偏差 {:.3} dB 超出 [0.0, 6.0] dB 范围",
                self.max_gain_delta_db
            )));
        }
        if !self.max_pan_asymmetry.is_finite()
            || self.max_pan_asymmetry < 0.0
            || self.max_pan_asymmetry > 0.5
        {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "立体声偶联允许声像非对称偏差 {:.3} 超出 [0.0, 0.5] 范围",
                self.max_pan_asymmetry
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StereoLinkGroup {
    pub id: StereoLinkGroupId,
    pub label: String,
    pub left_input_id: PhysicalInputId,
    pub right_input_id: PhysicalInputId,
    pub policy: StereoLinkSyncPolicy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StereoLinkMismatchKind {
    PreampGainDrift,
    Phantom48vMismatch,
    ImpedanceModeMismatch,
    PadMismatch,
    PolarityMismatch,
    CrosspointEnableMismatch,
    CrosspointMuteMismatch,
    CrosspointGainDrift,
    CrosspointPanAsymmetry,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StereoLinkMismatch {
    pub group_id: StereoLinkGroupId,
    pub kind: StereoLinkMismatchKind,
    pub bus_id: Option<MonitorBusId>,
    pub detail_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StereoLinkVerificationReport {
    pub group_id: StereoLinkGroupId,
    pub synchronized: bool,
    pub mismatches: Vec<StereoLinkMismatch>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HardwareMonitorMatrixConfig {
    pub sample_rate_hz: u32,
    pub hardware_direct_latency_samples: u32,
    pub max_dsp_crosspoints: usize,
    pub double_monitoring_policy: DoubleMonitoringPolicy,
    pub interlock_timing: PreampInterlockTimingConfig,
}

impl Default for HardwareMonitorMatrixConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            hardware_direct_latency_samples: 16,
            max_dsp_crosspoints: 128,
            double_monitoring_policy: DoubleMonitoringPolicy::AutoMuteSoftwareOnHardwareDirect,
            interlock_timing: PreampInterlockTimingConfig::default(),
        }
    }
}

impl HardwareMonitorMatrixConfig {
    pub fn validate(&self) -> Result<(), MonitorMatrixError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "采样率 {} Hz 超出 [{}, {}] Hz 范围",
                self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            )));
        }
        if self.max_dsp_crosspoints == 0 || self.max_dsp_crosspoints > 4_096 {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "硬件 DSP 矩阵最大交叉点数 {} 超出 [1, 4096] 范围",
                self.max_dsp_crosspoints
            )));
        }
        self.interlock_timing.validate()?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct HardwareMonitorMatrixAuditReport {
    pub sample_rate_hz: u32,
    pub hardware_direct_latency_ms: f64,
    pub active_crosspoints: usize,
    pub max_dsp_crosspoints: usize,
    pub bus_evaluations: BTreeMap<MonitorBusId, BusMixEvaluation>,
    pub track_decisions: BTreeMap<DawTrackId, TrackMonitoringDecision>,
    pub stereo_verifications: BTreeMap<StereoLinkGroupId, StereoLinkVerificationReport>,
    pub active_interlock_count: usize,
    pub diagnostics: Vec<MatrixDiagnostic>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Clone, Debug)]
pub struct HardwareMonitorMatrixEngine {
    config: HardwareMonitorMatrixConfig,
    inputs: BTreeMap<PhysicalInputId, PhysicalInputChannel>,
    buses: BTreeMap<MonitorBusId, MonitorOutputBus>,
    crosspoints: BTreeMap<MatrixCrosspointKey, MatrixCrosspoint>,
    tracks: BTreeMap<DawTrackId, DawTrackMonitorBinding>,
    stereo_groups: BTreeMap<StereoLinkGroupId, StereoLinkGroup>,
    active_interlocks: BTreeMap<u64, PreampInterlockSession>,
    next_interlock_session_id: u64,
    transport_state: TransportMonitorState,
    talkback_active: bool,
}

impl HardwareMonitorMatrixEngine {
    pub fn new(config: HardwareMonitorMatrixConfig) -> Result<Self, MonitorMatrixError> {
        config.validate()?;
        Ok(Self {
            config,
            inputs: BTreeMap::new(),
            buses: BTreeMap::new(),
            crosspoints: BTreeMap::new(),
            tracks: BTreeMap::new(),
            stereo_groups: BTreeMap::new(),
            active_interlocks: BTreeMap::new(),
            next_interlock_session_id: 1,
            transport_state: TransportMonitorState::Stopped,
            talkback_active: false,
        })
    }

    pub fn config(&self) -> &HardwareMonitorMatrixConfig {
        &self.config
    }

    pub fn set_transport_state(&mut self, state: TransportMonitorState) {
        self.transport_state = state;
    }

    pub fn transport_state(&self) -> TransportMonitorState {
        self.transport_state
    }

    pub fn set_talkback_active(&mut self, active: bool) {
        self.talkback_active = active;
    }

    pub fn talkback_active(&self) -> bool {
        self.talkback_active
    }

    pub fn register_input(
        &mut self,
        input: PhysicalInputChannel,
    ) -> Result<(), MonitorMatrixError> {
        input.validate()?;
        if self.inputs.contains_key(&input.id) {
            return Err(MonitorMatrixError::DuplicateIdentifier(format!(
                "物理输入通道 {} 已注册",
                input.id.0
            )));
        }
        self.inputs.insert(input.id, input);
        Ok(())
    }

    pub fn get_input(&self, id: PhysicalInputId) -> Option<&PhysicalInputChannel> {
        self.inputs.get(&id)
    }

    pub fn register_bus(&mut self, bus: MonitorOutputBus) -> Result<(), MonitorMatrixError> {
        bus.validate()?;
        if self.buses.contains_key(&bus.id) {
            return Err(MonitorMatrixError::DuplicateIdentifier(format!(
                "监听输出总线 {} 已注册",
                bus.id.0
            )));
        }
        self.buses.insert(bus.id, bus);
        Ok(())
    }

    pub fn get_bus(&self, id: MonitorBusId) -> Option<&MonitorOutputBus> {
        self.buses.get(&id)
    }

    pub fn set_crosspoint(
        &mut self,
        crosspoint: MatrixCrosspoint,
    ) -> Result<(), MonitorMatrixError> {
        crosspoint.validate()?;
        if !self.inputs.contains_key(&crosspoint.key.input_id) {
            return Err(MonitorMatrixError::InputNotFound(crosspoint.key.input_id));
        }
        if !self.buses.contains_key(&crosspoint.key.bus_id) {
            return Err(MonitorMatrixError::BusNotFound(crosspoint.key.bus_id));
        }
        self.ensure_input_not_interlocked(crosspoint.key.input_id)?;
        let already_active = match self.crosspoints.get(&crosspoint.key) {
            Some(existing) => existing.enabled,
            None => false,
        };
        let current_active_count = self.active_crosspoint_count();
        if crosspoint.enabled
            && !already_active
            && current_active_count >= self.config.max_dsp_crosspoints
        {
            return Err(MonitorMatrixError::HardwareDspBudgetExceeded(format!(
                "当前已启用 {} 个硬件 DSP 交叉点，已达上限 {}",
                current_active_count, self.config.max_dsp_crosspoints
            )));
        }
        self.crosspoints.insert(crosspoint.key, crosspoint);
        Ok(())
    }

    pub fn get_crosspoint(&self, key: MatrixCrosspointKey) -> Option<&MatrixCrosspoint> {
        self.crosspoints.get(&key)
    }

    pub fn active_crosspoint_count(&self) -> usize {
        self.crosspoints.values().filter(|cp| cp.enabled).count()
    }

    pub fn set_input_preamp_gain_db(
        &mut self,
        input_id: PhysicalInputId,
        gain_db: f64,
    ) -> Result<(), MonitorMatrixError> {
        self.ensure_input_not_interlocked(input_id)?;
        if !gain_db.is_finite() || gain_db < MIN_PREAMP_GAIN_DB || gain_db > MAX_PREAMP_GAIN_DB {
            return Err(MonitorMatrixError::OutOfRangeValue(format!(
                "物理输入通道 {} 话放增益 {:.2} dB 超出 [{:.1}, {:.1}] dB 范围",
                input_id.0, gain_db, MIN_PREAMP_GAIN_DB, MAX_PREAMP_GAIN_DB
            )));
        }
        let target_ids = self.linked_input_set_if_preamp_synced(input_id)?;
        for id in target_ids {
            if let Some(ch) = self.inputs.get_mut(&id) {
                ch.preamp_gain_db = gain_db;
            }
        }
        Ok(())
    }

    pub fn register_stereo_link_group(
        &mut self,
        group: StereoLinkGroup,
    ) -> Result<(), MonitorMatrixError> {
        if group.label.trim().is_empty() {
            return Err(MonitorMatrixError::InvalidConfiguration(format!(
                "立体声偶联组 {} 名称不能为空",
                group.id.0
            )));
        }
        group.policy.validate()?;
        if group.left_input_id == group.right_input_id {
            return Err(MonitorMatrixError::StereoLinkViolation(format!(
                "立体声偶联组 {} 的左声道与右声道不能指向同一物理输入 {}",
                group.id.0, group.left_input_id.0
            )));
        }
        if self.stereo_groups.contains_key(&group.id) {
            return Err(MonitorMatrixError::DuplicateIdentifier(format!(
                "立体声偶联组 {} 已注册",
                group.id.0
            )));
        }
        let left_group = match self.inputs.get(&group.left_input_id) {
            Some(ch) => ch.stereo_group_id,
            None => return Err(MonitorMatrixError::InputNotFound(group.left_input_id)),
        };
        let right_group = match self.inputs.get(&group.right_input_id) {
            Some(ch) => ch.stereo_group_id,
            None => return Err(MonitorMatrixError::InputNotFound(group.right_input_id)),
        };
        if left_group.is_some() || right_group.is_some() {
            return Err(MonitorMatrixError::StereoLinkViolation(format!(
                "物理输入 {} 或 {} 已归属其他立体声偶联组，禁止重复绑定",
                group.left_input_id.0, group.right_input_id.0
            )));
        }
        if let Some(left) = self.inputs.get_mut(&group.left_input_id) {
            left.stereo_group_id = Some(group.id);
        }
        if let Some(right) = self.inputs.get_mut(&group.right_input_id) {
            right.stereo_group_id = Some(group.id);
        }
        self.stereo_groups.insert(group.id, group);
        Ok(())
    }

    pub fn register_track_binding(
        &mut self,
        binding: DawTrackMonitorBinding,
    ) -> Result<(), MonitorMatrixError> {
        if binding.track_name.trim().is_empty() {
            return Err(MonitorMatrixError::InvalidConfiguration(format!(
                "DAW 轨道 {} 名称不能为空",
                binding.track_id.0
            )));
        }
        for input_id in &binding.bound_inputs {
            if !self.inputs.contains_key(input_id) {
                return Err(MonitorMatrixError::InputNotFound(*input_id));
            }
        }
        for bus_id in &binding.target_buses {
            if !self.buses.contains_key(bus_id) {
                return Err(MonitorMatrixError::BusNotFound(*bus_id));
            }
        }
        self.tracks.insert(binding.track_id, binding);
        Ok(())
    }

    pub fn set_track_record_arm(
        &mut self,
        track_id: DawTrackId,
        armed: bool,
    ) -> Result<TrackMonitoringDecision, MonitorMatrixError> {
        if let Some(track) = self.tracks.get_mut(&track_id) {
            track.record_armed = armed;
        } else {
            return Err(MonitorMatrixError::TrackNotFound(track_id));
        }
        self.evaluate_track_double_monitoring(track_id)
    }

    pub fn begin_preamp_safety_switch(
        &mut self,
        input_id: PhysicalInputId,
        target: PreampSwitchTarget,
    ) -> Result<u64, MonitorMatrixError> {
        if !self.inputs.contains_key(&input_id) {
            return Err(MonitorMatrixError::InputNotFound(input_id));
        }
        let affected_inputs = self.resolve_interlock_input_set(input_id, target)?;
        for ch_id in &affected_inputs {
            self.ensure_input_not_interlocked(*ch_id)?;
            let channel = match self.inputs.get(ch_id) {
                Some(ch) => ch,
                None => return Err(MonitorMatrixError::InputNotFound(*ch_id)),
            };
            validate_preamp_target_for_channel(channel, target)?;
        }

        let mut prior_input_mutes = BTreeMap::new();
        let mut affected_crosspoints = BTreeSet::new();
        let mut prior_crosspoint_mutes = BTreeMap::new();

        for ch_id in &affected_inputs {
            if let Some(ch) = self.inputs.get_mut(ch_id) {
                prior_input_mutes.insert(*ch_id, ch.hardware_muted);
                ch.hardware_muted = true;
            }
        }
        for (key, cp) in &mut self.crosspoints {
            if affected_inputs.contains(&key.input_id) {
                affected_crosspoints.insert(*key);
                prior_crosspoint_mutes.insert(*key, cp.muted);
                cp.muted = true;
            }
        }

        let required_post_switch_ms = match target {
            PreampSwitchTarget::Phantom48v(_) => {
                self.config.interlock_timing.phantom_post_switch_settle_ms
            }
            PreampSwitchTarget::Impedance(_) | PreampSwitchTarget::Pad(_) => {
                self.config.interlock_timing.relay_post_switch_settle_ms
            }
        };

        let session_id = self.next_interlock_session_id;
        self.next_interlock_session_id = self.next_interlock_session_id.saturating_add(1);

        let session = PreampInterlockSession {
            session_id,
            affected_inputs,
            affected_crosspoints,
            target,
            phase: InterlockPhase::SettlingBeforeSwitch,
            elapsed_ms_in_phase: 0,
            required_pre_mute_ms: self.config.interlock_timing.pre_mute_settle_ms,
            required_post_switch_ms,
            required_unmute_ramp_ms: self.config.interlock_timing.unmute_ramp_ms,
            prior_input_mutes,
            prior_crosspoint_mutes,
            hardware_applied: false,
        };
        self.active_interlocks.insert(session_id, session);
        Ok(session_id)
    }

    pub fn advance_preamp_interlock_ms(
        &mut self,
        session_id: u64,
        delta_ms: u32,
    ) -> Result<InterlockPhase, MonitorMatrixError> {
        let mut session = match self.active_interlocks.remove(&session_id) {
            Some(s) => s,
            None => {
                return Err(MonitorMatrixError::InvalidConfiguration(format!(
                    "未找到编号为 {} 的话放保护联锁会话",
                    session_id
                )));
            }
        };

        let mut remaining = delta_ms;
        loop {
            match session.phase {
                InterlockPhase::Idle | InterlockPhase::PreSwitchMuting => {
                    session.phase = InterlockPhase::SettlingBeforeSwitch;
                    session.elapsed_ms_in_phase = 0;
                }
                InterlockPhase::SettlingBeforeSwitch => {
                    let needed = session
                        .required_pre_mute_ms
                        .saturating_sub(session.elapsed_ms_in_phase);
                    if remaining < needed {
                        session.elapsed_ms_in_phase =
                            session.elapsed_ms_in_phase.saturating_add(remaining);
                        break;
                    }
                    remaining = remaining.saturating_sub(needed);
                    session.phase = InterlockPhase::ApplyingHardwareSwitch;
                    session.elapsed_ms_in_phase = 0;
                }
                InterlockPhase::ApplyingHardwareSwitch => {
                    for ch_id in &session.affected_inputs {
                        if let Some(ch) = self.inputs.get_mut(ch_id) {
                            apply_preamp_target_to_channel(ch, session.target);
                        }
                    }
                    session.hardware_applied = true;
                    session.phase = InterlockPhase::SettlingAfterSwitch;
                    session.elapsed_ms_in_phase = 0;
                }
                InterlockPhase::SettlingAfterSwitch => {
                    let needed = session
                        .required_post_switch_ms
                        .saturating_sub(session.elapsed_ms_in_phase);
                    if remaining < needed {
                        session.elapsed_ms_in_phase =
                            session.elapsed_ms_in_phase.saturating_add(remaining);
                        break;
                    }
                    remaining = remaining.saturating_sub(needed);
                    session.phase = InterlockPhase::UnmutingRamp;
                    session.elapsed_ms_in_phase = 0;
                }
                InterlockPhase::UnmutingRamp => {
                    let needed = session
                        .required_unmute_ramp_ms
                        .saturating_sub(session.elapsed_ms_in_phase);
                    if remaining < needed {
                        session.elapsed_ms_in_phase =
                            session.elapsed_ms_in_phase.saturating_add(remaining);
                        break;
                    }
                    for (ch_id, prior_muted) in &session.prior_input_mutes {
                        if let Some(ch) = self.inputs.get_mut(ch_id) {
                            ch.hardware_muted = *prior_muted;
                        }
                    }
                    for (cp_key, prior_muted) in &session.prior_crosspoint_mutes {
                        if let Some(cp) = self.crosspoints.get_mut(cp_key) {
                            cp.muted = *prior_muted;
                        }
                    }
                    session.phase = InterlockPhase::Completed;
                    session.elapsed_ms_in_phase = 0;
                    break;
                }
                InterlockPhase::Completed | InterlockPhase::Aborted => {
                    break;
                }
            }
        }

        let phase = session.phase;
        if phase != InterlockPhase::Completed && phase != InterlockPhase::Aborted {
            self.active_interlocks.insert(session_id, session);
        }
        Ok(phase)
    }

    pub fn abort_preamp_interlock(
        &mut self,
        session_id: u64,
    ) -> Result<InterlockPhase, MonitorMatrixError> {
        let session = match self.active_interlocks.remove(&session_id) {
            Some(s) => s,
            None => {
                return Err(MonitorMatrixError::InvalidConfiguration(format!(
                    "未找到编号为 {} 的话放保护联锁会话",
                    session_id
                )));
            }
        };
        if session.hardware_applied {
            self.active_interlocks.insert(session_id, session);
            return Err(MonitorMatrixError::PreampInterlockActive(
                "硬件继电器或 48V 电源已完成切换，充放电稳定期内禁止强行中止解静音".to_string(),
            ));
        }
        for (ch_id, prior_muted) in &session.prior_input_mutes {
            if let Some(ch) = self.inputs.get_mut(ch_id) {
                ch.hardware_muted = *prior_muted;
            }
        }
        for (cp_key, prior_muted) in &session.prior_crosspoint_mutes {
            if let Some(cp) = self.crosspoints.get_mut(cp_key) {
                cp.muted = *prior_muted;
            }
        }
        Ok(InterlockPhase::Aborted)
    }

    pub fn get_interlock_session(&self, session_id: u64) -> Option<&PreampInterlockSession> {
        self.active_interlocks.get(&session_id)
    }

    pub fn evaluate_bus_mix(
        &self,
        bus_id: MonitorBusId,
    ) -> Result<BusMixEvaluation, MonitorMatrixError> {
        let bus = match self.buses.get(&bus_id) {
            Some(b) => b,
            None => return Err(MonitorMatrixError::BusNotFound(bus_id)),
        };

        let mut bus_crosspoints = Vec::new();
        for cp in self.crosspoints.values() {
            if cp.key.bus_id == bus_id && cp.enabled {
                bus_crosspoints.push(cp);
            }
        }

        let solo_active = bus_crosspoints.iter().any(|cp| cp.solo && !cp.muted);
        let bus_trim_db = bus.effective_trim_db(self.talkback_active);
        let bus_trim_linear = if bus.muted {
            0.0
        } else {
            db_to_linear(bus_trim_db)
        };

        let mut left_energy = 0.0_f64;
        let mut right_energy = 0.0_f64;
        let mut crosspoint_gains = BTreeMap::new();

        for cp in &bus_crosspoints {
            let input = match self.inputs.get(&cp.key.input_id) {
                Some(ch) => ch,
                None => return Err(MonitorMatrixError::InputNotFound(cp.key.input_id)),
            };
            let audible = !bus.muted
                && !input.hardware_muted
                && !cp.muted
                && (!solo_active || cp.solo)
                && cp.gain_db > MUTE_FLOOR_DB;

            if !audible {
                crosspoint_gains.insert(
                    cp.key.input_id,
                    CrosspointLinearGains {
                        left_linear: 0.0,
                        right_linear: 0.0,
                        effective_db: MUTE_FLOOR_DB,
                        active_audible: false,
                    },
                );
                continue;
            }

            let (pan_l, pan_r) = compute_pan_coefficients(cp.pan, cp.pan_law)?;
            let tap_gain_db = match cp.tap_point {
                CrosspointTapPoint::PrePreampFader => 0.0,
                CrosspointTapPoint::PostPreampGain => {
                    if input.pad_enabled {
                        -input.pad_attenuation_db
                    } else {
                        0.0
                    }
                }
            };
            let total_db = cp.gain_db + tap_gain_db + bus_trim_db;
            let linear_gain = db_to_linear(cp.gain_db + tap_gain_db) * bus_trim_linear;
            let polarity_sign = if input.polarity_inverted ^ cp.phase_invert {
                -1.0
            } else {
                1.0
            };

            let (raw_l, raw_r) = (
                linear_gain * pan_l * polarity_sign,
                linear_gain * pan_r * polarity_sign,
            );
            let (out_l, out_r) = if bus.mono_sum {
                let mono = 0.5 * (raw_l + raw_r);
                (mono, mono)
            } else {
                (raw_l, raw_r)
            };

            let input_rms = db_to_linear(input.nominal_input_dbfs);
            left_energy += (input_rms * out_l.abs()).powi(2);
            right_energy += (input_rms * out_r.abs()).powi(2);

            crosspoint_gains.insert(
                cp.key.input_id,
                CrosspointLinearGains {
                    left_linear: out_l,
                    right_linear: out_r,
                    effective_db: total_db.max(MUTE_FLOOR_DB),
                    active_audible: true,
                },
            );
        }

        let combined_left_rms_linear = left_energy.sqrt();
        let combined_right_rms_linear = right_energy.sqrt();
        let combined_left_dbfs = linear_to_db(combined_left_rms_linear);
        let combined_right_dbfs = linear_to_db(combined_right_rms_linear);
        let clipping_risk = combined_left_dbfs > bus.max_headroom_dbfs
            || combined_right_dbfs > bus.max_headroom_dbfs;

        Ok(BusMixEvaluation {
            bus_id,
            active_crosspoint_count: bus_crosspoints.len(),
            solo_active,
            combined_left_rms_linear,
            combined_right_rms_linear,
            combined_left_dbfs,
            combined_right_dbfs,
            clipping_risk,
            crosspoint_gains,
        })
    }

    pub fn evaluate_track_double_monitoring(
        &self,
        track_id: DawTrackId,
    ) -> Result<TrackMonitoringDecision, MonitorMatrixError> {
        let track = match self.tracks.get(&track_id) {
            Some(t) => t,
            None => return Err(MonitorMatrixError::TrackNotFound(track_id)),
        };

        let mut overlapping_buses = BTreeSet::new();
        for bus_id in &track.target_buses {
            let bus_muted = match self.buses.get(bus_id) {
                Some(b) => b.muted,
                None => true,
            };
            if bus_muted {
                continue;
            }
            for input_id in &track.bound_inputs {
                let input_muted = match self.inputs.get(input_id) {
                    Some(ch) => ch.hardware_muted,
                    None => true,
                };
                if input_muted {
                    continue;
                }
                let key = MatrixCrosspointKey {
                    input_id: *input_id,
                    bus_id: *bus_id,
                };
                if let Some(cp) = self.crosspoints.get(&key)
                    && cp.enabled
                    && !cp.muted
                    && cp.gain_db > MUTE_FLOOR_DB
                {
                    overlapping_buses.insert(*bus_id);
                }
            }
        }

        let hardware_direct_active = !overlapping_buses.is_empty();
        let software_wants = track.wants_software_monitor(self.transport_state);
        let comb_filter = analyze_comb_filter(
            self.config.sample_rate_hz,
            self.config.hardware_direct_latency_samples,
            track.software_roundtrip_latency_samples,
        )?;

        if !hardware_direct_active || !software_wants {
            let reason_zh = if !software_wants && hardware_direct_active {
                format!(
                    "轨道「{}」仅启用硬件零延迟直通监听，软件监听处于关闭态，无双影风险",
                    track.track_name
                )
            } else if software_wants {
                format!(
                    "轨道「{}」仅启用软件监听，硬件直通路径未激活，无双影风险",
                    track.track_name
                )
            } else {
                format!("轨道「{}」硬件直通与软件监听均未激活", track.track_name)
            };
            return Ok(TrackMonitoringDecision {
                track_id,
                hardware_direct_active,
                software_monitoring_effective: software_wants,
                software_auto_muted: false,
                hardware_auto_muted: false,
                overlapping_buses,
                comb_filter,
                reason_zh,
            });
        }

        match self.config.double_monitoring_policy {
            DoubleMonitoringPolicy::AutoMuteSoftwareOnHardwareDirect => {
                let reason_zh = format!(
                    "轨道「{}」处于录音监听且硬件直通已激活，自动静音软件监听以避免 {:.2} ms 延迟差引发{}",
                    track.track_name,
                    comb_filter.differential_delay_ms,
                    comb_filter.severity.label_zh()
                );
                Ok(TrackMonitoringDecision {
                    track_id,
                    hardware_direct_active: true,
                    software_monitoring_effective: false,
                    software_auto_muted: true,
                    hardware_auto_muted: false,
                    overlapping_buses,
                    comb_filter,
                    reason_zh,
                })
            }
            DoubleMonitoringPolicy::AutoMuteHardwareOnSoftwareFx => {
                if track.requires_software_fx_monitor {
                    let reason_zh = format!(
                        "轨道「{}」需监听软件实时效果器，已指示自动静音硬件直通交叉点以防止双影",
                        track.track_name
                    );
                    Ok(TrackMonitoringDecision {
                        track_id,
                        hardware_direct_active: false,
                        software_monitoring_effective: true,
                        software_auto_muted: false,
                        hardware_auto_muted: true,
                        overlapping_buses,
                        comb_filter,
                        reason_zh,
                    })
                } else {
                    let reason_zh = format!(
                        "轨道「{}」未声明软件效果器刚需，优先保留硬件零延迟直通并自动静音软件监听",
                        track.track_name
                    );
                    Ok(TrackMonitoringDecision {
                        track_id,
                        hardware_direct_active: true,
                        software_monitoring_effective: false,
                        software_auto_muted: true,
                        hardware_auto_muted: false,
                        overlapping_buses,
                        comb_filter,
                        reason_zh,
                    })
                }
            }
            DoubleMonitoringPolicy::ForceHardwareDirectOnArm => {
                let reason_zh = format!(
                    "轨道「{}」按录音武装强制硬件直通策略已切断软件监听输出，消除双影梳状滤波",
                    track.track_name
                );
                Ok(TrackMonitoringDecision {
                    track_id,
                    hardware_direct_active: true,
                    software_monitoring_effective: false,
                    software_auto_muted: true,
                    hardware_auto_muted: false,
                    overlapping_buses,
                    comb_filter,
                    reason_zh,
                })
            }
            DoubleMonitoringPolicy::StrictRejectOverlap => {
                Err(MonitorMatrixError::DoubleMonitoringConflict(format!(
                    "轨道「{}」在严格防重叠模式下同时激活硬件直通与软件监听，延迟差 {:.2} ms（{}）",
                    track.track_name,
                    comb_filter.differential_delay_ms,
                    comb_filter.severity.label_zh()
                )))
            }
        }
    }

    pub fn verify_stereo_link_group(
        &self,
        group_id: StereoLinkGroupId,
    ) -> Result<StereoLinkVerificationReport, MonitorMatrixError> {
        let group = match self.stereo_groups.get(&group_id) {
            Some(g) => g,
            None => return Err(MonitorMatrixError::StereoGroupNotFound(group_id)),
        };
        let left = match self.inputs.get(&group.left_input_id) {
            Some(ch) => ch,
            None => return Err(MonitorMatrixError::InputNotFound(group.left_input_id)),
        };
        let right = match self.inputs.get(&group.right_input_id) {
            Some(ch) => ch,
            None => return Err(MonitorMatrixError::InputNotFound(group.right_input_id)),
        };

        let mut mismatches = Vec::new();
        let policy = &group.policy;

        if policy.sync_preamp_gain
            && (left.preamp_gain_db - right.preamp_gain_db).abs() > policy.max_gain_delta_db
        {
            mismatches.push(StereoLinkMismatch {
                group_id,
                kind: StereoLinkMismatchKind::PreampGainDrift,
                bus_id: None,
                detail_zh: format!(
                    "立体声偶联组「{}」左右话放增益偏差过大：左 {:.2} dB，右 {:.2} dB（上限 {:.2} dB）",
                    group.label, left.preamp_gain_db, right.preamp_gain_db, policy.max_gain_delta_db
                ),
            });
        }
        if policy.sync_phantom_48v && left.phantom_48v_enabled != right.phantom_48v_enabled {
            mismatches.push(StereoLinkMismatch {
                group_id,
                kind: StereoLinkMismatchKind::Phantom48vMismatch,
                bus_id: None,
                detail_zh: format!("立体声偶联组「{}」左右 48V 幻象电源状态不一致", group.label),
            });
        }
        if policy.sync_impedance_mode && left.impedance_mode != right.impedance_mode {
            mismatches.push(StereoLinkMismatch {
                group_id,
                kind: StereoLinkMismatchKind::ImpedanceModeMismatch,
                bus_id: None,
                detail_zh: format!(
                    "立体声偶联组「{}」左右输入阻抗模式不一致：左「{}」，右「{}」",
                    group.label,
                    left.impedance_mode.label_zh(),
                    right.impedance_mode.label_zh()
                ),
            });
        }
        if policy.sync_pad && left.pad_enabled != right.pad_enabled {
            mismatches.push(StereoLinkMismatch {
                group_id,
                kind: StereoLinkMismatchKind::PadMismatch,
                bus_id: None,
                detail_zh: format!("立体声偶联组「{}」左右衰减垫开关状态不一致", group.label),
            });
        }
        if policy.sync_polarity && left.polarity_inverted != right.polarity_inverted {
            mismatches.push(StereoLinkMismatch {
                group_id,
                kind: StereoLinkMismatchKind::PolarityMismatch,
                bus_id: None,
                detail_zh: format!(
                    "立体声偶联组「{}」左右极性反转状态不一致，可能导致相位抵消",
                    group.label
                ),
            });
        }

        let mut referenced_buses = BTreeSet::new();
        for key in self.crosspoints.keys() {
            if key.input_id == group.left_input_id || key.input_id == group.right_input_id {
                referenced_buses.insert(key.bus_id);
            }
        }

        for bus_id in referenced_buses {
            let left_cp = self.crosspoints.get(&MatrixCrosspointKey {
                input_id: group.left_input_id,
                bus_id,
            });
            let right_cp = self.crosspoints.get(&MatrixCrosspointKey {
                input_id: group.right_input_id,
                bus_id,
            });
            let (l_cp, r_cp) = match (left_cp, right_cp) {
                (Some(l), Some(r)) => (l, r),
                _ => {
                    mismatches.push(StereoLinkMismatch {
                        group_id,
                        kind: StereoLinkMismatchKind::CrosspointEnableMismatch,
                        bus_id: Some(bus_id),
                        detail_zh: format!(
                            "立体声偶联组「{}」在监听总线 {} 上缺少对称交叉点配置",
                            group.label, bus_id.0
                        ),
                    });
                    continue;
                }
            };
            if l_cp.enabled != r_cp.enabled {
                mismatches.push(StereoLinkMismatch {
                    group_id,
                    kind: StereoLinkMismatchKind::CrosspointEnableMismatch,
                    bus_id: Some(bus_id),
                    detail_zh: format!(
                        "立体声偶联组「{}」在监听总线 {} 上左右交叉点启用状态不一致",
                        group.label, bus_id.0
                    ),
                });
            }
            if l_cp.muted != r_cp.muted {
                mismatches.push(StereoLinkMismatch {
                    group_id,
                    kind: StereoLinkMismatchKind::CrosspointMuteMismatch,
                    bus_id: Some(bus_id),
                    detail_zh: format!(
                        "立体声偶联组「{}」在监听总线 {} 上左右交叉点静音状态不一致",
                        group.label, bus_id.0
                    ),
                });
            }
            if policy.sync_crosspoint_gain
                && (l_cp.gain_db - r_cp.gain_db).abs() > policy.max_gain_delta_db
            {
                mismatches.push(StereoLinkMismatch {
                    group_id,
                    kind: StereoLinkMismatchKind::CrosspointGainDrift,
                    bus_id: Some(bus_id),
                    detail_zh: format!(
                        "立体声偶联组「{}」在监听总线 {} 上左右交叉点增益失衡：左 {:.2} dB，右 {:.2} dB",
                        group.label, bus_id.0, l_cp.gain_db, r_cp.gain_db
                    ),
                });
            }
            let pan_error = match policy.pan_sync_mode {
                StereoLinkPanSyncMode::MirrorOpposite => (l_cp.pan + r_cp.pan).abs(),
                StereoLinkPanSyncMode::IdenticalPan => (l_cp.pan - r_cp.pan).abs(),
            };
            if pan_error > policy.max_pan_asymmetry {
                mismatches.push(StereoLinkMismatch {
                    group_id,
                    kind: StereoLinkMismatchKind::CrosspointPanAsymmetry,
                    bus_id: Some(bus_id),
                    detail_zh: format!(
                        "立体声偶联组「{}」在监听总线 {} 上声像对称偏差 {:.3} 超出上限 {:.3}",
                        group.label, bus_id.0, pan_error, policy.max_pan_asymmetry
                    ),
                });
            }
        }

        Ok(StereoLinkVerificationReport {
            group_id,
            synchronized: mismatches.is_empty(),
            mismatches,
        })
    }

    pub fn reconcile_stereo_link_from_left(
        &mut self,
        group_id: StereoLinkGroupId,
    ) -> Result<usize, MonitorMatrixError> {
        let group = match self.stereo_groups.get(&group_id) {
            Some(g) => g.clone(),
            None => return Err(MonitorMatrixError::StereoGroupNotFound(group_id)),
        };
        self.ensure_input_not_interlocked(group.left_input_id)?;
        self.ensure_input_not_interlocked(group.right_input_id)?;

        let left = match self.inputs.get(&group.left_input_id) {
            Some(ch) => ch.clone(),
            None => return Err(MonitorMatrixError::InputNotFound(group.left_input_id)),
        };
        let right = match self.inputs.get(&group.right_input_id) {
            Some(ch) => ch.clone(),
            None => return Err(MonitorMatrixError::InputNotFound(group.right_input_id)),
        };

        if (group.policy.sync_phantom_48v && left.phantom_48v_enabled != right.phantom_48v_enabled)
            || (group.policy.sync_impedance_mode && left.impedance_mode != right.impedance_mode)
            || (group.policy.sync_pad && left.pad_enabled != right.pad_enabled)
        {
            return Err(MonitorMatrixError::UnsafePreampCombination(format!(
                "立体声偶联组「{}」存在 48V、高阻或衰减垫硬件差异，请通过静音保护联锁流程执行同步切换",
                group.label
            )));
        }

        let mut adjusted_count = 0usize;
        if let Some(right_mut) = self.inputs.get_mut(&group.right_input_id) {
            if group.policy.sync_preamp_gain
                && (right_mut.preamp_gain_db - left.preamp_gain_db).abs()
                    > group.policy.max_gain_delta_db
            {
                right_mut.preamp_gain_db = left.preamp_gain_db;
                adjusted_count += 1;
            }
            if group.policy.sync_polarity && right_mut.polarity_inverted != left.polarity_inverted {
                right_mut.polarity_inverted = left.polarity_inverted;
                adjusted_count += 1;
            }
        }

        let mut left_crosspoints = Vec::new();
        for (key, cp) in &self.crosspoints {
            if key.input_id == group.left_input_id {
                left_crosspoints.push(cp.clone());
            }
        }

        for l_cp in left_crosspoints {
            let r_key = MatrixCrosspointKey {
                input_id: group.right_input_id,
                bus_id: l_cp.key.bus_id,
            };
            let target_pan = match group.policy.pan_sync_mode {
                StereoLinkPanSyncMode::MirrorOpposite => -l_cp.pan,
                StereoLinkPanSyncMode::IdenticalPan => l_cp.pan,
            };
            let desired = MatrixCrosspoint {
                key: r_key,
                enabled: l_cp.enabled,
                gain_db: if group.policy.sync_crosspoint_gain {
                    l_cp.gain_db
                } else {
                    match self.crosspoints.get(&r_key) {
                        Some(existing) => existing.gain_db,
                        None => l_cp.gain_db,
                    }
                },
                pan: target_pan,
                pan_law: l_cp.pan_law,
                tap_point: l_cp.tap_point,
                phase_invert: l_cp.phase_invert,
                muted: l_cp.muted,
                solo: l_cp.solo,
            };
            let needs_update = match self.crosspoints.get(&r_key) {
                Some(existing) => *existing != desired,
                None => true,
            };
            if needs_update {
                self.set_crosspoint(desired)?;
                adjusted_count += 1;
            }
        }

        Ok(adjusted_count)
    }

    pub fn build_audit_report(
        &self,
    ) -> Result<HardwareMonitorMatrixAuditReport, MonitorMatrixError> {
        let mut bus_evaluations = BTreeMap::new();
        let mut diagnostics = Vec::new();

        for (bus_id, bus) in &self.buses {
            let eval = self.evaluate_bus_mix(*bus_id)?;
            if eval.clipping_risk {
                diagnostics.push(MatrixDiagnostic {
                    code: format!("BUS_CLIP_{}", bus_id.0),
                    severity: DiagnosticSeverity::Warning,
                    message_zh: format!(
                        "监听总线「{}」（{}）预估合路电平超出余量上限 {:.1} dBFS，建议降低交叉点增益或开启压低衰减",
                        bus.label,
                        bus.kind.label_zh(),
                        bus.max_headroom_dbfs
                    ),
                });
            }
            bus_evaluations.insert(*bus_id, eval);
        }

        let mut track_decisions = BTreeMap::new();
        for track_id in self.tracks.keys() {
            let decision = self.evaluate_track_double_monitoring(*track_id)?;
            if decision.software_auto_muted || decision.hardware_auto_muted {
                diagnostics.push(MatrixDiagnostic {
                    code: format!("DOUBLE_MON_GUARD_{}", track_id.0),
                    severity: DiagnosticSeverity::Info,
                    message_zh: decision.reason_zh.clone(),
                });
            }
            track_decisions.insert(*track_id, decision);
        }

        let mut stereo_verifications = BTreeMap::new();
        for group_id in self.stereo_groups.keys() {
            let report = self.verify_stereo_link_group(*group_id)?;
            if !report.synchronized {
                for mismatch in &report.mismatches {
                    diagnostics.push(MatrixDiagnostic {
                        code: format!("STEREO_DRIFT_{}", group_id.0),
                        severity: DiagnosticSeverity::Warning,
                        message_zh: mismatch.detail_zh.clone(),
                    });
                }
            }
            stereo_verifications.insert(*group_id, report);
        }

        for session in self.active_interlocks.values() {
            diagnostics.push(MatrixDiagnostic {
                code: format!("PREAMP_INTERLOCK_{}", session.session_id),
                severity: DiagnosticSeverity::Critical,
                message_zh: format!(
                    "话放保护联锁会话 {} 正在执行「{}」，相关监听路径处于强制静音保护状态",
                    session.session_id,
                    session.target.label_zh()
                ),
            });
        }

        let hardware_direct_latency_ms = (self.config.hardware_direct_latency_samples as f64)
            * 1000.0
            / (self.config.sample_rate_hz as f64);
        let fingerprint_fnv1a64 = self.compute_matrix_fingerprint();

        Ok(HardwareMonitorMatrixAuditReport {
            sample_rate_hz: self.config.sample_rate_hz,
            hardware_direct_latency_ms,
            active_crosspoints: self.active_crosspoint_count(),
            max_dsp_crosspoints: self.config.max_dsp_crosspoints,
            bus_evaluations,
            track_decisions,
            stereo_verifications,
            active_interlock_count: self.active_interlocks.len(),
            diagnostics,
            fingerprint_fnv1a64,
        })
    }

    pub fn compute_matrix_fingerprint(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        fnv1a_u32(&mut h, self.config.sample_rate_hz);
        fnv1a_u32(&mut h, self.config.hardware_direct_latency_samples);
        fnv1a_u64(&mut h, self.config.max_dsp_crosspoints as u64);
        fnv1a_u8(&mut h, self.transport_state as u8);
        fnv1a_u8(&mut h, u8::from(self.talkback_active));
        for (id, ch) in &self.inputs {
            fnv1a_u16(&mut h, id.0);
            fnv1a_f64(&mut h, ch.preamp_gain_db);
            fnv1a_u8(&mut h, ch.impedance_mode as u8);
            fnv1a_u8(&mut h, u8::from(ch.phantom_48v_enabled));
            fnv1a_u8(&mut h, u8::from(ch.pad_enabled));
            fnv1a_u8(&mut h, u8::from(ch.polarity_inverted));
            fnv1a_u8(&mut h, u8::from(ch.hardware_muted));
        }
        for (id, bus) in &self.buses {
            fnv1a_u16(&mut h, id.0);
            fnv1a_u8(&mut h, bus.kind as u8);
            fnv1a_f64(&mut h, bus.output_trim_db);
            fnv1a_u8(&mut h, u8::from(bus.dim_enabled));
            fnv1a_u8(&mut h, u8::from(bus.mono_sum));
            fnv1a_u8(&mut h, u8::from(bus.muted));
        }
        for (key, cp) in &self.crosspoints {
            fnv1a_u16(&mut h, key.input_id.0);
            fnv1a_u16(&mut h, key.bus_id.0);
            fnv1a_u8(&mut h, u8::from(cp.enabled));
            fnv1a_f64(&mut h, cp.gain_db);
            fnv1a_f64(&mut h, cp.pan);
            fnv1a_u8(&mut h, cp.pan_law as u8);
            fnv1a_u8(&mut h, u8::from(cp.muted));
            fnv1a_u8(&mut h, u8::from(cp.solo));
        }
        for (id, tr) in &self.tracks {
            fnv1a_u32(&mut h, id.0);
            fnv1a_u8(&mut h, u8::from(tr.record_armed));
            fnv1a_u8(&mut h, tr.software_mode as u8);
            fnv1a_u32(&mut h, tr.software_roundtrip_latency_samples);
        }
        h
    }

    fn ensure_input_not_interlocked(
        &self,
        input_id: PhysicalInputId,
    ) -> Result<(), MonitorMatrixError> {
        for session in self.active_interlocks.values() {
            if session.affected_inputs.contains(&input_id) {
                return Err(MonitorMatrixError::PreampInterlockActive(format!(
                    "物理输入通道 {} 正处于保护联锁会话 {} 中，禁止修改路由或解除静音",
                    input_id.0, session.session_id
                )));
            }
        }
        Ok(())
    }

    fn linked_input_set_if_preamp_synced(
        &self,
        input_id: PhysicalInputId,
    ) -> Result<BTreeSet<PhysicalInputId>, MonitorMatrixError> {
        let ch = match self.inputs.get(&input_id) {
            Some(c) => c,
            None => return Err(MonitorMatrixError::InputNotFound(input_id)),
        };
        let mut set = BTreeSet::new();
        set.insert(input_id);
        if let Some(group_id) = ch.stereo_group_id
            && let Some(group) = self.stereo_groups.get(&group_id)
            && group.policy.sync_preamp_gain
        {
            set.insert(group.left_input_id);
            set.insert(group.right_input_id);
        }
        Ok(set)
    }

    fn resolve_interlock_input_set(
        &self,
        input_id: PhysicalInputId,
        target: PreampSwitchTarget,
    ) -> Result<BTreeSet<PhysicalInputId>, MonitorMatrixError> {
        let ch = match self.inputs.get(&input_id) {
            Some(c) => c,
            None => return Err(MonitorMatrixError::InputNotFound(input_id)),
        };
        let mut set = BTreeSet::new();
        set.insert(input_id);
        if let Some(group_id) = ch.stereo_group_id
            && let Some(group) = self.stereo_groups.get(&group_id)
        {
            let should_sync = match target {
                PreampSwitchTarget::Phantom48v(_) => group.policy.sync_phantom_48v,
                PreampSwitchTarget::Impedance(_) => group.policy.sync_impedance_mode,
                PreampSwitchTarget::Pad(_) => group.policy.sync_pad,
            };
            if should_sync {
                set.insert(group.left_input_id);
                set.insert(group.right_input_id);
            }
        }
        Ok(set)
    }
}

fn validate_preamp_target_for_channel(
    channel: &PhysicalInputChannel,
    target: PreampSwitchTarget,
) -> Result<(), MonitorMatrixError> {
    let mut candidate = channel.clone();
    apply_preamp_target_to_channel(&mut candidate, target);
    candidate.validate()
}

fn apply_preamp_target_to_channel(channel: &mut PhysicalInputChannel, target: PreampSwitchTarget) {
    match target {
        PreampSwitchTarget::Phantom48v(enabled) => channel.phantom_48v_enabled = enabled,
        PreampSwitchTarget::Impedance(mode) => channel.impedance_mode = mode,
        PreampSwitchTarget::Pad(enabled) => channel.pad_enabled = enabled,
    }
}

pub fn phase_shift_degrees_at_frequency(differential_delay_ms: f64, frequency_hz: f64) -> f64 {
    if !differential_delay_ms.is_finite()
        || !frequency_hz.is_finite()
        || differential_delay_ms <= 0.0
        || frequency_hz <= 0.0
    {
        return 0.0;
    }
    let radians = 2.0 * PI * frequency_hz * (differential_delay_ms / 1000.0);
    radians.to_degrees() % 360.0
}

fn fnv1a_byte(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(FNV1A_PRIME);
}

fn fnv1a_u8(hash: &mut u64, v: u8) {
    fnv1a_byte(hash, v);
}

fn fnv1a_u16(hash: &mut u64, v: u16) {
    for b in v.to_le_bytes() {
        fnv1a_byte(hash, b);
    }
}

fn fnv1a_u32(hash: &mut u64, v: u32) {
    for b in v.to_le_bytes() {
        fnv1a_byte(hash, b);
    }
}

fn fnv1a_u64(hash: &mut u64, v: u64) {
    for b in v.to_le_bytes() {
        fnv1a_byte(hash, b);
    }
}

fn fnv1a_f64(hash: &mut u64, v: f64) {
    let bits = if v == 0.0 {
        0.0_f64.to_bits()
    } else {
        v.to_bits()
    };
    fnv1a_u64(hash, bits);
}

#[cfg(test)]
mod tests;
