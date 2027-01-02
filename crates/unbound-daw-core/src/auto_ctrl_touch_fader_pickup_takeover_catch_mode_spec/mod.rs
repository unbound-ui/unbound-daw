use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const DEFAULT_PICKUP_TOLERANCE: f64 = 0.015;
const DEFAULT_HYSTERESIS_BAND: f64 = 0.008;
const DEFAULT_SCALE_SNAP_THRESHOLD: f64 = 0.004;
const DEFAULT_RELATIVE_SENSITIVITY: f64 = 1.0;
const DEFAULT_MAX_JUMP_DELTA: f64 = 0.12;
const DEFAULT_DEBOUNCE_MIN_DELTA: f64 = 0.001;
const DEFAULT_DEBOUNCE_INTERVAL_MS: u64 = 4;
const DEFAULT_PICKUP_TIMEOUT_MS: u64 = 3000;
const DEFAULT_SOFT_RAMP_STEP_LIMIT: f64 = 0.04;
const DEFAULT_MAX_AUDIT_EVENTS: usize = 512;
const DEFAULT_MAX_CONTROLS_PER_BANK: usize = 128;
const DEFAULT_MAX_BANKS: usize = 32;
const SNAPSHOT_SCHEMA_VERSION: u32 = 1;
const MAX_TOLERANCE: f64 = 0.25;
const MAX_HYSTERESIS: f64 = 0.10;
const MAX_RELATIVE_SENSITIVITY: f64 = 4.0;
const MIN_RELATIVE_SENSITIVITY: f64 = 0.05;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ControlId(u64);

impl ControlId {
    pub fn new(raw: u64) -> Result<Self, TakeoverError> {
        if raw == 0 {
            return Err(TakeoverError::InvalidControlId);
        }
        Ok(Self(raw))
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ControlId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CTL-{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(u64);

impl ChannelId {
    pub fn new(raw: u64) -> Result<Self, TakeoverError> {
        if raw == 0 {
            return Err(TakeoverError::InvalidChannelId);
        }
        Ok(Self(raw))
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ChannelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CH-{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterId(u64);

impl ParameterId {
    pub fn new(raw: u64) -> Result<Self, TakeoverError> {
        if raw == 0 {
            return Err(TakeoverError::InvalidParameterId);
        }
        Ok(Self(raw))
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ParameterId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PARAM-{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BankId(u64);

impl BankId {
    pub fn new(raw: u64) -> Result<Self, TakeoverError> {
        if raw == 0 {
            return Err(TakeoverError::InvalidBankId);
        }
        Ok(Self(raw))
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Display for BankId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BANK-{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PresetId(u64);

impl PresetId {
    pub fn new(raw: u64) -> Result<Self, TakeoverError> {
        if raw == 0 {
            return Err(TakeoverError::InvalidPresetId);
        }
        Ok(Self(raw))
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Display for PresetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PRESET-{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CatchMode {
    Immediate,
    Pickup,
    Scale,
    Relative,
    SmartTakeover,
    Locked,
}

impl CatchMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Immediate => "直接跳变",
            Self::Pickup => "拾取锁定",
            Self::Scale => "比例追赶",
            Self::Relative => "相对增量",
            Self::SmartTakeover => "智能混合接管",
            Self::Locked => "只读锁定",
        }
    }

    pub fn is_soft_takeover(self) -> bool {
        matches!(
            self,
            Self::Pickup | Self::Scale | Self::Relative | Self::SmartTakeover
        )
    }

    pub fn allows_parameter_write(self) -> bool {
        !matches!(self, Self::Locked)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PickupDirection {
    None,
    FromBelow,
    FromAbove,
    Bidirectional,
}

impl PickupDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无需追赶",
            Self::FromBelow => "从下方上推追赶",
            Self::FromAbove => "从上方下拉追赶",
            Self::Bidirectional => "双向靠近追赶",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LockState {
    Synced,
    WaitingPickup,
    Scaling,
    Caught,
    DivergedByAutomation,
    DivergedByPreset,
    DivergedByBankSwitch,
    Suspended,
    HardwareOffline,
}

impl LockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Synced => "已同步",
            Self::WaitingPickup => "等待拾取穿越",
            Self::Scaling => "比例追赶中",
            Self::Caught => "已完成接管",
            Self::DivergedByAutomation => "因自动化播放偏离",
            Self::DivergedByPreset => "因预设召回偏离",
            Self::DivergedByBankSwitch => "因控制库切换偏离",
            Self::Suspended => "已挂起等待超时恢复",
            Self::HardwareOffline => "硬件离线",
        }
    }

    pub fn is_locked_waiting(self) -> bool {
        matches!(
            self,
            Self::WaitingPickup
                | Self::DivergedByAutomation
                | Self::DivergedByPreset
                | Self::DivergedByBankSwitch
                | Self::Suspended
        )
    }

    pub fn is_active_tracking(self) -> bool {
        matches!(self, Self::Synced | Self::Caught)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DivergenceSource {
    None,
    AutomationPlayback,
    PresetRecall,
    BankSwitch,
    ParameterReset,
    RemoteSync,
    ManualEdit,
    UndoRedo,
}

impl DivergenceSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无偏离",
            Self::AutomationPlayback => "自动化播放",
            Self::PresetRecall => "预设召回",
            Self::BankSwitch => "控制库切换",
            Self::ParameterReset => "参数复位",
            Self::RemoteSync => "远程同步",
            Self::ManualEdit => "软件手动编辑",
            Self::UndoRedo => "撤销与重做",
        }
    }

    pub fn to_lock_state(self) -> LockState {
        match self {
            Self::AutomationPlayback => LockState::DivergedByAutomation,
            Self::PresetRecall => LockState::DivergedByPreset,
            Self::BankSwitch => LockState::DivergedByBankSwitch,
            Self::None => LockState::Synced,
            Self::ParameterReset | Self::RemoteSync | Self::ManualEdit | Self::UndoRedo => {
                LockState::WaitingPickup
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScaleCurve {
    Linear,
    QuadraticEase,
    Logarithmic,
    PiecewiseAnchor,
}

impl ScaleCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性比例",
            Self::QuadraticEase => "二次缓动",
            Self::Logarithmic => "对数平滑",
            Self::PiecewiseAnchor => "分段锚点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InputResolution {
    Midi7Bit,
    Midi14Bit,
    HighRes16Bit,
    OscFloat,
    CustomSteps(u32),
}

impl InputResolution {
    pub fn max_raw_value(self) -> Result<u32, TakeoverError> {
        match self {
            Self::Midi7Bit => Ok(127),
            Self::Midi14Bit => Ok(16_383),
            Self::HighRes16Bit => Ok(65_535),
            Self::OscFloat => Ok(1_000_000),
            Self::CustomSteps(steps) => {
                if steps == 0 {
                    return Err(TakeoverError::InvalidResolutionSteps(steps));
                }
                Ok(steps)
            }
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Midi7Bit => "MIDI 7位 (0..127)",
            Self::Midi14Bit => "MIDI 14位 (0..16383)",
            Self::HighRes16Bit => "高精度 16位 (0..65535)",
            Self::OscFloat => "OSC 定点精度 (0..1000000)",
            Self::CustomSteps(_) => "自定义步进分辨率",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LedHintPattern {
    Off,
    SolidMatch,
    BlinkUpFast,
    BlinkDownFast,
    BlinkUpSlow,
    BlinkDownSlow,
    PulseScaling,
    AlertLocked,
}

impl LedHintPattern {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "熄灭",
            Self::SolidMatch => "常亮对齐",
            Self::BlinkUpFast => "快闪提示上推",
            Self::BlinkDownFast => "快闪提示下拉",
            Self::BlinkUpSlow => "慢闪微调上推",
            Self::BlinkDownSlow => "慢闪微调下拉",
            Self::PulseScaling => "呼吸提示追赶中",
            Self::AlertLocked => "告警锁定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TakeoverEventKind {
    Registered,
    InputAccepted,
    InputRejectedJump,
    InputFilteredNoise,
    Diverged,
    PickupStarted,
    PickupCrossed,
    ScaleProgress,
    Caught,
    Released,
    ModeChanged,
    BankSwitched,
    PresetRecalled,
    AutoResynced,
    HardwareStateChanged,
    SnapshotRestored,
}

impl TakeoverEventKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Registered => "已注册推子绑定",
            Self::InputAccepted => "输入已应用",
            Self::InputRejectedJump => "跳变输入已拦截",
            Self::InputFilteredNoise => "噪声抖动已过滤",
            Self::Diverged => "参数与推子产生偏离",
            Self::PickupStarted => "进入拾取等待",
            Self::PickupCrossed => "已穿越目标值",
            Self::ScaleProgress => "比例追赶推进",
            Self::Caught => "已完成软接管",
            Self::Released => "已释放接管锁",
            Self::ModeChanged => "追赶模式已切换",
            Self::BankSwitched => "控制库已切换",
            Self::PresetRecalled => "已召回接管预设",
            Self::AutoResynced => "已强制对齐硬件位置",
            Self::HardwareStateChanged => "硬件在线状态已变更",
            Self::SnapshotRestored => "已从快照恢复状态",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TakeoverError {
    InvalidControlId,
    InvalidChannelId,
    InvalidParameterId,
    InvalidBankId,
    InvalidPresetId,
    EmptyLabel,
    NonFiniteValue { field: &'static str },
    NormalizedOutOfRange { field: &'static str },
    InvalidTolerance,
    InvalidHysteresis,
    HysteresisExceedsTolerance,
    InvalidScaleSnapThreshold,
    InvalidRelativeSensitivity,
    InvalidMaxJumpDelta,
    InvalidDebounceDelta,
    InvalidSoftRampStep,
    InvalidResolutionSteps(u32),
    RawValueOutOfRange { raw: u32, max: u32 },
    UnknownControl(ControlId),
    DuplicateControl(ControlId),
    UnknownBank(BankId),
    DuplicateBank(BankId),
    BankCapacityExceeded { bank_id: BankId, limit: usize },
    MaxBanksExceeded { limit: usize },
    UnknownPreset(PresetId),
    DuplicatePreset(PresetId),
    HardwareOffline(ControlId),
    ControlLocked(ControlId),
    SnapshotVersionMismatch { expected: u32, actual: u32 },
    SnapshotChecksumMismatch { expected: u64, actual: u64 },
    TimestampRegression { previous: u64, current: u64 },
}

impl fmt::Display for TakeoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidControlId => write!(f, "控制端标识符不能为零"),
            Self::InvalidChannelId => write!(f, "通道标识符不能为零"),
            Self::InvalidParameterId => write!(f, "参数标识符不能为零"),
            Self::InvalidBankId => write!(f, "控制库标识符不能为零"),
            Self::InvalidPresetId => write!(f, "预设标识符不能为零"),
            Self::EmptyLabel => write!(f, "名称标签不能为空"),
            Self::NonFiniteValue { field } => write!(f, "字段 {field} 包含非有限数值"),
            Self::NormalizedOutOfRange { field } => {
                write!(f, "字段 {field} 超出归一化范围 [0.0, 1.0]")
            }
            Self::InvalidTolerance => write!(f, "拾取容差必须位于 (0.0, 0.25] 区间"),
            Self::InvalidHysteresis => write!(f, "迟滞带宽度必须位于 [0.0, 0.10] 区间"),
            Self::HysteresisExceedsTolerance => write!(f, "迟滞带宽度不能大于拾取容差"),
            Self::InvalidScaleSnapThreshold => write!(f, "比例吸附阈值必须位于 [0.0, 0.05] 区间"),
            Self::InvalidRelativeSensitivity => {
                write!(f, "相对增量灵敏度必须位于 [0.05, 4.0] 区间")
            }
            Self::InvalidMaxJumpDelta => write!(f, "单次最大防跳变步长必须位于 (0.0, 1.0] 区间"),
            Self::InvalidDebounceDelta => write!(f, "去抖噪声门限必须位于 [0.0, 0.05] 区间"),
            Self::InvalidSoftRampStep => write!(f, "软斜坡单步上限必须位于 (0.0, 0.5] 区间"),
            Self::InvalidResolutionSteps(steps) => {
                write!(f, "自定义分辨率步数必须大于零，实际为 {steps}")
            }
            Self::RawValueOutOfRange { raw, max } => {
                write!(f, "原始硬件读数 {raw} 超出上限 {max}")
            }
            Self::UnknownControl(id) => write!(f, "未找到指定控制端绑定：{id}"),
            Self::DuplicateControl(id) => write!(f, "控制端标识符重复：{id}"),
            Self::UnknownBank(id) => write!(f, "未找到指定控制库：{id}"),
            Self::DuplicateBank(id) => write!(f, "控制库标识符重复：{id}"),
            Self::BankCapacityExceeded { bank_id, limit } => {
                write!(f, "控制库 {bank_id} 已达绑定上限 {limit}")
            }
            Self::MaxBanksExceeded { limit } => write!(f, "控制库总数已达上限 {limit}"),
            Self::UnknownPreset(id) => write!(f, "未找到指定接管预设：{id}"),
            Self::DuplicatePreset(id) => write!(f, "接管预设标识符重复：{id}"),
            Self::HardwareOffline(id) => write!(f, "硬件推子处于离线状态：{id}"),
            Self::ControlLocked(id) => write!(f, "控制端已处于只读锁定状态：{id}"),
            Self::SnapshotVersionMismatch { expected, actual } => {
                write!(f, "快照版本不匹配：期望 {expected}，实际 {actual}")
            }
            Self::SnapshotChecksumMismatch { expected, actual } => {
                write!(f, "快照校验和不一致：期望 {expected:#x}，实际 {actual:#x}")
            }
            Self::TimestampRegression { previous, current } => {
                write!(f, "时间戳出现回退：前值 {previous}，当前 {current}")
            }
        }
    }
}

impl Error for TakeoverError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeoverConfig {
    pub mode: CatchMode,
    pub pickup_tolerance: f64,
    pub hysteresis_band: f64,
    pub scale_curve: ScaleCurve,
    pub scale_snap_threshold: f64,
    pub relative_sensitivity: f64,
    pub max_jump_delta_per_event: f64,
    pub debounce_min_delta: f64,
    pub debounce_interval_ms: u64,
    pub pickup_timeout_ms: u64,
    pub soft_ramp_enabled: bool,
    pub soft_ramp_step_limit: f64,
    pub auto_reengage_on_automation: bool,
    pub bank_switch_preserves_mode: bool,
    pub enable_led_hints: bool,
    pub input_resolution: InputResolution,
    pub invert_polarity: bool,
}

impl Default for TakeoverConfig {
    fn default() -> Self {
        Self::default_pickup()
    }
}

impl TakeoverConfig {
    pub fn default_pickup() -> Self {
        Self {
            mode: CatchMode::Pickup,
            pickup_tolerance: DEFAULT_PICKUP_TOLERANCE,
            hysteresis_band: DEFAULT_HYSTERESIS_BAND,
            scale_curve: ScaleCurve::Linear,
            scale_snap_threshold: DEFAULT_SCALE_SNAP_THRESHOLD,
            relative_sensitivity: DEFAULT_RELATIVE_SENSITIVITY,
            max_jump_delta_per_event: DEFAULT_MAX_JUMP_DELTA,
            debounce_min_delta: DEFAULT_DEBOUNCE_MIN_DELTA,
            debounce_interval_ms: DEFAULT_DEBOUNCE_INTERVAL_MS,
            pickup_timeout_ms: DEFAULT_PICKUP_TIMEOUT_MS,
            soft_ramp_enabled: true,
            soft_ramp_step_limit: DEFAULT_SOFT_RAMP_STEP_LIMIT,
            auto_reengage_on_automation: true,
            bank_switch_preserves_mode: true,
            enable_led_hints: true,
            input_resolution: InputResolution::Midi7Bit,
            invert_polarity: false,
        }
    }

    pub fn default_scale() -> Self {
        Self {
            mode: CatchMode::Scale,
            scale_curve: ScaleCurve::QuadraticEase,
            pickup_tolerance: 0.012,
            hysteresis_band: 0.005,
            scale_snap_threshold: 0.003,
            soft_ramp_enabled: true,
            soft_ramp_step_limit: 0.035,
            ..Self::default_pickup()
        }
    }

    pub fn default_relative() -> Self {
        Self {
            mode: CatchMode::Relative,
            relative_sensitivity: 1.0,
            max_jump_delta_per_event: 0.08,
            debounce_min_delta: 0.0005,
            input_resolution: InputResolution::Midi14Bit,
            ..Self::default_pickup()
        }
    }

    pub fn default_smart() -> Self {
        Self {
            mode: CatchMode::SmartTakeover,
            scale_curve: ScaleCurve::PiecewiseAnchor,
            pickup_tolerance: 0.018,
            hysteresis_band: 0.006,
            scale_snap_threshold: 0.005,
            max_jump_delta_per_event: 0.06,
            soft_ramp_enabled: true,
            soft_ramp_step_limit: 0.025,
            ..Self::default_pickup()
        }
    }

    pub fn default_strict_live() -> Self {
        Self {
            mode: CatchMode::Pickup,
            pickup_tolerance: 0.01,
            hysteresis_band: 0.005,
            max_jump_delta_per_event: 0.05,
            debounce_min_delta: 0.002,
            debounce_interval_ms: 8,
            pickup_timeout_ms: 5000,
            soft_ramp_enabled: true,
            soft_ramp_step_limit: 0.02,
            ..Self::default_pickup()
        }
    }

    pub fn default_fine_mix() -> Self {
        Self {
            mode: CatchMode::Scale,
            scale_curve: ScaleCurve::Logarithmic,
            pickup_tolerance: 0.008,
            hysteresis_band: 0.003,
            scale_snap_threshold: 0.002,
            max_jump_delta_per_event: 0.04,
            debounce_min_delta: 0.0004,
            debounce_interval_ms: 2,
            input_resolution: InputResolution::HighRes16Bit,
            ..Self::default_pickup()
        }
    }

    pub fn validate(&self) -> Result<(), TakeoverError> {
        ensure_finite(self.pickup_tolerance, "pickup_tolerance")?;
        ensure_finite(self.hysteresis_band, "hysteresis_band")?;
        ensure_finite(self.scale_snap_threshold, "scale_snap_threshold")?;
        ensure_finite(self.relative_sensitivity, "relative_sensitivity")?;
        ensure_finite(self.max_jump_delta_per_event, "max_jump_delta_per_event")?;
        ensure_finite(self.debounce_min_delta, "debounce_min_delta")?;
        ensure_finite(self.soft_ramp_step_limit, "soft_ramp_step_limit")?;

        if self.pickup_tolerance <= 0.0 || self.pickup_tolerance > MAX_TOLERANCE {
            return Err(TakeoverError::InvalidTolerance);
        }
        if self.hysteresis_band < 0.0 || self.hysteresis_band > MAX_HYSTERESIS {
            return Err(TakeoverError::InvalidHysteresis);
        }
        if self.hysteresis_band > self.pickup_tolerance {
            return Err(TakeoverError::HysteresisExceedsTolerance);
        }
        if self.scale_snap_threshold < 0.0 || self.scale_snap_threshold > 0.05 {
            return Err(TakeoverError::InvalidScaleSnapThreshold);
        }
        if self.relative_sensitivity < MIN_RELATIVE_SENSITIVITY
            || self.relative_sensitivity > MAX_RELATIVE_SENSITIVITY
        {
            return Err(TakeoverError::InvalidRelativeSensitivity);
        }
        if self.max_jump_delta_per_event <= 0.0 || self.max_jump_delta_per_event > 1.0 {
            return Err(TakeoverError::InvalidMaxJumpDelta);
        }
        if self.debounce_min_delta < 0.0 || self.debounce_min_delta > 0.05 {
            return Err(TakeoverError::InvalidDebounceDelta);
        }
        if self.soft_ramp_step_limit <= 0.0 || self.soft_ramp_step_limit > 0.5 {
            return Err(TakeoverError::InvalidSoftRampStep);
        }
        let _ = self.input_resolution.max_raw_value()?;
        Ok(())
    }
}

pub fn ensure_finite(value: f64, field: &'static str) -> Result<f64, TakeoverError> {
    if !value.is_finite() {
        return Err(TakeoverError::NonFiniteValue { field });
    }
    Ok(value)
}

pub fn ensure_normalized(value: f64, field: &'static str) -> Result<f64, TakeoverError> {
    ensure_finite(value, field)?;
    if !(0.0..=1.0).contains(&value) {
        return Err(TakeoverError::NormalizedOutOfRange { field });
    }
    Ok(value)
}

pub fn normalize_raw_input(
    raw: u32,
    resolution: InputResolution,
    invert: bool,
) -> Result<f64, TakeoverError> {
    let max = resolution.max_raw_value()?;
    if raw > max {
        return Err(TakeoverError::RawValueOutOfRange { raw, max });
    }
    let ratio = f64::from(raw) / f64::from(max);
    let clamped = ratio.clamp(0.0, 1.0);
    if invert {
        Ok(1.0 - clamped)
    } else {
        Ok(clamped)
    }
}

pub fn quantize_to_resolution(normalized: f64, resolution: InputResolution) -> u32 {
    let max = resolution.max_raw_value().unwrap_or(127);
    let clamped = if normalized.is_finite() {
        normalized.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (clamped * f64::from(max)).round() as u32
}

pub fn clamp_jump_step(current: f64, desired: f64, max_step: f64) -> (f64, bool) {
    let delta = desired - current;
    if delta.abs() > max_step {
        let clamped = current + delta.signum() * max_step;
        (clamped.clamp(0.0, 1.0), true)
    } else {
        (desired.clamp(0.0, 1.0), false)
    }
}

pub fn apply_scale_curve(ratio: f64, curve: ScaleCurve) -> f64 {
    let t = ratio.clamp(0.0, 1.0);
    match curve {
        ScaleCurve::Linear => t,
        ScaleCurve::QuadraticEase => {
            if t < 0.5 {
                2.0 * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
            }
        }
        ScaleCurve::Logarithmic => {
            let k = 9.0;
            (1.0 + k * t).ln() / (1.0 + k).ln()
        }
        ScaleCurve::PiecewiseAnchor => {
            if t <= 0.25 {
                t * 0.6
            } else if t <= 0.75 {
                0.15 + (t - 0.25) * 1.4
            } else {
                0.85 + (t - 0.75) * 0.6
            }
        }
    }
}

pub fn compute_pickup_direction(hw: f64, target: f64, tol: f64) -> PickupDirection {
    let diff = target - hw;
    if diff.abs() <= tol {
        PickupDirection::None
    } else if diff > 0.0 {
        PickupDirection::FromBelow
    } else {
        PickupDirection::FromAbove
    }
}

pub fn compute_pickup_crossed(prev_hw: f64, new_hw: f64, target: f64, tol: f64) -> bool {
    if (new_hw - target).abs() <= tol {
        return true;
    }
    let crossed_up = prev_hw < target && new_hw >= target;
    let crossed_down = prev_hw > target && new_hw <= target;
    crossed_up || crossed_down
}

pub fn compute_scale_output(
    hw_anchor: f64,
    param_anchor: f64,
    hw_new: f64,
    curve: ScaleCurve,
) -> f64 {
    let clamped_hw = hw_new.clamp(0.0, 1.0);
    let clamped_anchor = hw_anchor.clamp(0.0, 1.0);
    let clamped_param = param_anchor.clamp(0.0, 1.0);

    if clamped_hw >= clamped_anchor {
        let span = 1.0 - clamped_anchor;
        if span <= f64::EPSILON {
            return clamped_param;
        }
        let ratio = (clamped_hw - clamped_anchor) / span;
        let curved = apply_scale_curve(ratio, curve);
        (clamped_param + (1.0 - clamped_param) * curved).clamp(0.0, 1.0)
    } else {
        let span = clamped_anchor;
        if span <= f64::EPSILON {
            return clamped_param;
        }
        let ratio = (clamped_anchor - clamped_hw) / span;
        let curved = apply_scale_curve(ratio, curve);
        (clamped_param - clamped_param * curved).clamp(0.0, 1.0)
    }
}

pub fn compute_relative_output(current_param: f64, hw_delta: f64, sensitivity: f64) -> f64 {
    (current_param + hw_delta * sensitivity).clamp(0.0, 1.0)
}

pub fn compute_led_hint(
    state: LockState,
    hw: f64,
    target: f64,
    tol: f64,
    enabled: bool,
) -> LedHintPattern {
    if !enabled {
        return LedHintPattern::Off;
    }
    match state {
        LockState::HardwareOffline => LedHintPattern::AlertLocked,
        LockState::Synced | LockState::Caught => LedHintPattern::SolidMatch,
        LockState::Scaling => LedHintPattern::PulseScaling,
        LockState::WaitingPickup
        | LockState::DivergedByAutomation
        | LockState::DivergedByPreset
        | LockState::DivergedByBankSwitch
        | LockState::Suspended => {
            let diff = target - hw;
            if diff.abs() <= tol {
                LedHintPattern::SolidMatch
            } else if diff > 0.15 {
                LedHintPattern::BlinkUpFast
            } else if diff > 0.0 {
                LedHintPattern::BlinkUpSlow
            } else if diff < -0.15 {
                LedHintPattern::BlinkDownFast
            } else {
                LedHintPattern::BlinkDownSlow
            }
        }
    }
}

pub fn fnv1a_update(hash: u64, bytes: &[u8]) -> u64 {
    let mut h = hash;
    for byte in bytes {
        h ^= u64::from(*byte);
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

pub fn fnv1a_hash(bytes: &[u8]) -> u64 {
    fnv1a_update(FNV_OFFSET_BASIS, bytes)
}

#[derive(Debug, Clone, PartialEq)]
pub struct InputDecision {
    pub control_id: ControlId,
    pub parameter_id: ParameterId,
    pub applied_parameter_value: Option<f64>,
    pub raw_hardware_value: f64,
    pub state_before: LockState,
    pub state_after: LockState,
    pub jump_clamped: bool,
    pub filtered_as_noise: bool,
    pub crossed_target: bool,
    pub distance_to_target: f64,
    pub led_hint: LedHintPattern,
    pub event_kind: TakeoverEventKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaderVisualFeedback {
    pub control_id: ControlId,
    pub channel_id: ChannelId,
    pub parameter_id: ParameterId,
    pub hardware_value: f64,
    pub parameter_value: f64,
    pub mismatch_abs: f64,
    pub state: LockState,
    pub direction: PickupDirection,
    pub led_hint: LedHintPattern,
    pub mode: CatchMode,
    pub online: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeoverEvent {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub bank_id: BankId,
    pub control_id: ControlId,
    pub parameter_id: ParameterId,
    pub kind: TakeoverEventKind,
    pub hw_value: f64,
    pub param_value: f64,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaderBinding {
    pub control_id: ControlId,
    pub channel_id: ChannelId,
    pub parameter_id: ParameterId,
    pub label: String,
    pub config: TakeoverConfig,
    pub hw_value: f64,
    pub prev_hw_value: f64,
    pub param_value: f64,
    pub hw_anchor: f64,
    pub param_anchor: f64,
    pub state: LockState,
    pub pickup_direction: PickupDirection,
    pub divergence_source: DivergenceSource,
    pub last_event_ms: u64,
    pub last_diverged_ms: u64,
    pub last_caught_ms: u64,
    pub rejected_jumps: u64,
    pub accepted_updates: u64,
    pub filtered_noise_events: u64,
    pub crossover_count: u64,
    pub max_blocked_delta: f64,
    pub ramp_target: Option<f64>,
    pub online: bool,
}

impl FaderBinding {
    pub fn new(
        control_id: ControlId,
        channel_id: ChannelId,
        parameter_id: ParameterId,
        label: String,
        initial_hw: f64,
        initial_param: f64,
        config: TakeoverConfig,
    ) -> Result<Self, TakeoverError> {
        if label.trim().is_empty() {
            return Err(TakeoverError::EmptyLabel);
        }
        config.validate()?;
        let hw = ensure_normalized(initial_hw, "initial_hw")?;
        let param = ensure_normalized(initial_param, "initial_param")?;
        let diff = (hw - param).abs();
        let (state, direction) =
            if !config.mode.is_soft_takeover() || diff <= config.pickup_tolerance {
                (LockState::Synced, PickupDirection::None)
            } else {
                (
                    LockState::WaitingPickup,
                    compute_pickup_direction(hw, param, config.pickup_tolerance),
                )
            };
        Ok(Self {
            control_id,
            channel_id,
            parameter_id,
            label,
            config,
            hw_value: hw,
            prev_hw_value: hw,
            param_value: param,
            hw_anchor: hw,
            param_anchor: param,
            state,
            pickup_direction: direction,
            divergence_source: DivergenceSource::None,
            last_event_ms: 0,
            last_diverged_ms: 0,
            last_caught_ms: 0,
            rejected_jumps: 0,
            accepted_updates: 0,
            filtered_noise_events: 0,
            crossover_count: 0,
            max_blocked_delta: 0.0,
            ramp_target: None,
            online: true,
        })
    }

    pub fn set_online(&mut self, online: bool, timestamp_ms: u64) {
        self.online = online;
        self.last_event_ms = timestamp_ms;
        if !online {
            self.state = LockState::HardwareOffline;
            self.ramp_target = None;
        } else if (self.hw_value - self.param_value).abs() <= self.config.pickup_tolerance {
            self.state = LockState::Synced;
            self.pickup_direction = PickupDirection::None;
        } else {
            self.hw_anchor = self.hw_value;
            self.param_anchor = self.param_value;
            self.state = LockState::WaitingPickup;
            self.pickup_direction = compute_pickup_direction(
                self.hw_value,
                self.param_value,
                self.config.pickup_tolerance,
            );
        }
    }

    pub fn set_mode(&mut self, mode: CatchMode, timestamp_ms: u64) -> Result<(), TakeoverError> {
        self.config.mode = mode;
        self.last_event_ms = timestamp_ms;
        self.ramp_target = None;
        let diff = (self.hw_value - self.param_value).abs();
        if mode == CatchMode::Immediate {
            self.state = LockState::Synced;
            self.pickup_direction = PickupDirection::None;
        } else if diff > self.config.pickup_tolerance {
            self.hw_anchor = self.hw_value;
            self.param_anchor = self.param_value;
            self.state = match mode {
                CatchMode::Scale => LockState::Scaling,
                CatchMode::Relative => LockState::Synced,
                CatchMode::SmartTakeover => LockState::Scaling,
                CatchMode::Pickup => LockState::WaitingPickup,
                CatchMode::Locked => LockState::Suspended,
                CatchMode::Immediate => LockState::Synced,
            };
            self.pickup_direction = compute_pickup_direction(
                self.hw_value,
                self.param_value,
                self.config.pickup_tolerance,
            );
        } else {
            self.state = LockState::Synced;
            self.pickup_direction = PickupDirection::None;
        }
        Ok(())
    }

    pub fn apply_external_parameter_change(
        &mut self,
        new_param: f64,
        source: DivergenceSource,
        timestamp_ms: u64,
    ) -> Result<(), TakeoverError> {
        let param = ensure_normalized(new_param, "new_param")?;
        if timestamp_ms < self.last_event_ms {
            return Err(TakeoverError::TimestampRegression {
                previous: self.last_event_ms,
                current: timestamp_ms,
            });
        }
        self.param_value = param;
        self.last_event_ms = timestamp_ms;
        self.ramp_target = None;
        if !self.online {
            return Ok(());
        }
        if !self.config.mode.is_soft_takeover() {
            return Ok(());
        }
        if source == DivergenceSource::AutomationPlayback
            && !self.config.auto_reengage_on_automation
        {
            return Ok(());
        }
        let diff = (self.hw_value - param).abs();
        if diff > self.config.pickup_tolerance {
            self.hw_anchor = self.hw_value;
            self.param_anchor = param;
            self.divergence_source = source;
            self.last_diverged_ms = timestamp_ms;
            self.state = match self.config.mode {
                CatchMode::Pickup => source.to_lock_state(),
                CatchMode::Scale | CatchMode::SmartTakeover => LockState::Scaling,
                CatchMode::Relative => LockState::Synced,
                CatchMode::Immediate | CatchMode::Locked => self.state,
            };
            self.pickup_direction =
                compute_pickup_direction(self.hw_value, param, self.config.pickup_tolerance);
        } else {
            self.state = LockState::Synced;
            self.divergence_source = DivergenceSource::None;
            self.pickup_direction = PickupDirection::None;
        }
        Ok(())
    }

    pub fn process_raw_input(
        &mut self,
        raw: u32,
        timestamp_ms: u64,
    ) -> Result<InputDecision, TakeoverError> {
        let norm = normalize_raw_input(
            raw,
            self.config.input_resolution,
            self.config.invert_polarity,
        )?;
        self.process_hardware_input(norm, timestamp_ms)
    }

    pub fn process_hardware_input(
        &mut self,
        hw_norm: f64,
        timestamp_ms: u64,
    ) -> Result<InputDecision, TakeoverError> {
        let hw = ensure_normalized(hw_norm, "hw_norm")?;
        if timestamp_ms < self.last_event_ms {
            return Err(TakeoverError::TimestampRegression {
                previous: self.last_event_ms,
                current: timestamp_ms,
            });
        }
        if !self.online {
            return Err(TakeoverError::HardwareOffline(self.control_id));
        }
        if self.config.mode == CatchMode::Locked {
            return Err(TakeoverError::ControlLocked(self.control_id));
        }

        let state_before = self.state;
        let hw_delta = hw - self.hw_value;
        let elapsed = timestamp_ms.saturating_sub(self.last_event_ms);

        if self.accepted_updates > 0
            && hw_delta.abs() < self.config.debounce_min_delta
            && elapsed < self.config.debounce_interval_ms
        {
            self.filtered_noise_events += 1;
            self.last_event_ms = timestamp_ms;
            let led_hint = compute_led_hint(
                self.state,
                self.hw_value,
                self.param_value,
                self.config.pickup_tolerance,
                self.config.enable_led_hints,
            );
            return Ok(InputDecision {
                control_id: self.control_id,
                parameter_id: self.parameter_id,
                applied_parameter_value: None,
                raw_hardware_value: hw,
                state_before,
                state_after: self.state,
                jump_clamped: false,
                filtered_as_noise: true,
                crossed_target: false,
                distance_to_target: (self.param_value - self.hw_value).abs(),
                led_hint,
                event_kind: TakeoverEventKind::InputFilteredNoise,
            });
        }

        self.prev_hw_value = self.hw_value;
        self.hw_value = hw;
        self.last_event_ms = timestamp_ms;

        let mut applied_value: Option<f64> = None;
        let mut jump_clamped = false;
        let mut crossed_target = false;
        let mut event_kind = TakeoverEventKind::InputAccepted;

        match self.config.mode {
            CatchMode::Immediate => {
                let (next, clamped) =
                    clamp_jump_step(self.param_value, hw, self.config.max_jump_delta_per_event);
                if clamped {
                    self.rejected_jumps += 1;
                    self.max_blocked_delta =
                        self.max_blocked_delta.max((hw - self.param_value).abs());
                    jump_clamped = true;
                    event_kind = TakeoverEventKind::InputRejectedJump;
                    if self.config.soft_ramp_enabled {
                        self.ramp_target = Some(hw);
                    }
                } else {
                    self.ramp_target = None;
                }
                self.param_value = next;
                applied_value = Some(next);
                self.state = LockState::Synced;
                self.pickup_direction = PickupDirection::None;
                self.accepted_updates += 1;
            }
            CatchMode::Pickup => {
                if self.state.is_locked_waiting() {
                    let crossed = compute_pickup_crossed(
                        self.prev_hw_value,
                        hw,
                        self.param_value,
                        self.config.pickup_tolerance,
                    );
                    if crossed {
                        self.crossover_count += 1;
                        self.state = LockState::Caught;
                        self.last_caught_ms = timestamp_ms;
                        self.divergence_source = DivergenceSource::None;
                        self.pickup_direction = PickupDirection::None;
                        let (next, clamped) = clamp_jump_step(
                            self.param_value,
                            hw,
                            self.config.max_jump_delta_per_event,
                        );
                        jump_clamped = clamped;
                        self.param_value = next;
                        applied_value = Some(next);
                        crossed_target = true;
                        event_kind = TakeoverEventKind::Caught;
                        self.accepted_updates += 1;
                    } else {
                        let blocked = (hw - self.param_value).abs();
                        self.max_blocked_delta = self.max_blocked_delta.max(blocked);
                        self.rejected_jumps += 1;
                        self.pickup_direction = compute_pickup_direction(
                            hw,
                            self.param_value,
                            self.config.pickup_tolerance,
                        );
                        event_kind = TakeoverEventKind::InputRejectedJump;
                    }
                } else {
                    let (next, clamped) =
                        clamp_jump_step(self.param_value, hw, self.config.max_jump_delta_per_event);
                    jump_clamped = clamped;
                    if clamped {
                        self.rejected_jumps += 1;
                        self.max_blocked_delta =
                            self.max_blocked_delta.max((hw - self.param_value).abs());
                        if self.config.soft_ramp_enabled {
                            self.ramp_target = Some(hw);
                        }
                    } else {
                        self.ramp_target = None;
                    }
                    self.param_value = next;
                    applied_value = Some(next);
                    self.state = LockState::Synced;
                    self.pickup_direction = PickupDirection::None;
                    self.accepted_updates += 1;
                }
            }
            CatchMode::Scale => {
                if self.state.is_active_tracking() {
                    let (next, clamped) =
                        clamp_jump_step(self.param_value, hw, self.config.max_jump_delta_per_event);
                    jump_clamped = clamped;
                    self.param_value = next;
                    applied_value = Some(next);
                    self.state = LockState::Synced;
                    self.accepted_updates += 1;
                } else {
                    let desired = compute_scale_output(
                        self.hw_anchor,
                        self.param_anchor,
                        hw,
                        self.config.scale_curve,
                    );
                    let (next, clamped) = clamp_jump_step(
                        self.param_value,
                        desired,
                        self.config.max_jump_delta_per_event,
                    );
                    jump_clamped = clamped;
                    self.param_value = next;
                    applied_value = Some(next);
                    self.accepted_updates += 1;
                    let dist = (self.param_value - hw).abs();
                    if dist <= self.config.scale_snap_threshold
                        || hw <= self.config.scale_snap_threshold
                        || hw >= 1.0 - self.config.scale_snap_threshold
                    {
                        self.state = LockState::Caught;
                        self.last_caught_ms = timestamp_ms;
                        self.divergence_source = DivergenceSource::None;
                        self.pickup_direction = PickupDirection::None;
                        crossed_target = true;
                        event_kind = TakeoverEventKind::Caught;
                    } else {
                        self.state = LockState::Scaling;
                        self.pickup_direction = compute_pickup_direction(
                            hw,
                            self.param_value,
                            self.config.pickup_tolerance,
                        );
                        event_kind = TakeoverEventKind::ScaleProgress;
                    }
                }
            }
            CatchMode::Relative => {
                let desired = compute_relative_output(
                    self.param_value,
                    hw_delta,
                    self.config.relative_sensitivity,
                );
                let (next, clamped) = clamp_jump_step(
                    self.param_value,
                    desired,
                    self.config.max_jump_delta_per_event,
                );
                jump_clamped = clamped;
                self.param_value = next;
                applied_value = Some(next);
                self.state = LockState::Synced;
                self.pickup_direction = PickupDirection::None;
                self.accepted_updates += 1;
            }
            CatchMode::SmartTakeover => {
                let dist_to_param = (hw - self.param_value).abs();
                if self.state.is_active_tracking() || dist_to_param <= self.config.pickup_tolerance
                {
                    let (next, clamped) =
                        clamp_jump_step(self.param_value, hw, self.config.max_jump_delta_per_event);
                    jump_clamped = clamped;
                    self.param_value = next;
                    applied_value = Some(next);
                    if !self.state.is_active_tracking() {
                        self.crossover_count += 1;
                        self.last_caught_ms = timestamp_ms;
                        crossed_target = true;
                        event_kind = TakeoverEventKind::Caught;
                    }
                    self.state = LockState::Caught;
                    self.divergence_source = DivergenceSource::None;
                    self.pickup_direction = PickupDirection::None;
                    self.accepted_updates += 1;
                } else {
                    let scaled = compute_scale_output(
                        self.hw_anchor,
                        self.param_anchor,
                        hw,
                        self.config.scale_curve,
                    );
                    let blended = self.param_value + (scaled - self.param_value) * 0.5;
                    let (next, clamped) = clamp_jump_step(
                        self.param_value,
                        blended,
                        self.config.max_jump_delta_per_event,
                    );
                    jump_clamped = clamped;
                    self.param_value = next;
                    applied_value = Some(next);
                    self.accepted_updates += 1;
                    if (self.param_value - hw).abs() <= self.config.scale_snap_threshold {
                        self.state = LockState::Caught;
                        self.last_caught_ms = timestamp_ms;
                        crossed_target = true;
                        event_kind = TakeoverEventKind::Caught;
                        self.pickup_direction = PickupDirection::None;
                    } else {
                        self.state = LockState::Scaling;
                        self.pickup_direction = compute_pickup_direction(
                            hw,
                            self.param_value,
                            self.config.pickup_tolerance,
                        );
                        event_kind = TakeoverEventKind::ScaleProgress;
                    }
                }
            }
            CatchMode::Locked => {
                return Err(TakeoverError::ControlLocked(self.control_id));
            }
        }

        let distance = (self.param_value - hw).abs();
        let led_hint = compute_led_hint(
            self.state,
            hw,
            self.param_value,
            self.config.pickup_tolerance,
            self.config.enable_led_hints,
        );

        Ok(InputDecision {
            control_id: self.control_id,
            parameter_id: self.parameter_id,
            applied_parameter_value: applied_value,
            raw_hardware_value: hw,
            state_before,
            state_after: self.state,
            jump_clamped,
            filtered_as_noise: false,
            crossed_target,
            distance_to_target: distance,
            led_hint,
            event_kind,
        })
    }

    pub fn tick_soft_ramp(&mut self, timestamp_ms: u64) -> Option<f64> {
        let target = self.ramp_target?;
        let (next, still_clamped) =
            clamp_jump_step(self.param_value, target, self.config.soft_ramp_step_limit);
        self.param_value = next;
        self.last_event_ms = timestamp_ms;
        if !still_clamped || (target - next).abs() <= self.config.hysteresis_band * 0.25 {
            self.ramp_target = None;
        }
        Some(next)
    }

    pub fn check_pickup_timeout(&mut self, now_ms: u64) -> bool {
        if self.config.pickup_timeout_ms == 0 {
            return false;
        }
        if self.state.is_locked_waiting()
            && self.state != LockState::Suspended
            && now_ms.saturating_sub(self.last_diverged_ms) >= self.config.pickup_timeout_ms
        {
            self.state = LockState::Suspended;
            self.last_event_ms = now_ms;
            return true;
        }
        false
    }

    pub fn force_resync_to_hardware(&mut self, timestamp_ms: u64) -> Result<f64, TakeoverError> {
        if !self.online {
            return Err(TakeoverError::HardwareOffline(self.control_id));
        }
        if self.config.mode == CatchMode::Locked {
            return Err(TakeoverError::ControlLocked(self.control_id));
        }
        self.param_value = self.hw_value;
        self.hw_anchor = self.hw_value;
        self.param_anchor = self.hw_value;
        self.state = LockState::Synced;
        self.pickup_direction = PickupDirection::None;
        self.divergence_source = DivergenceSource::None;
        self.ramp_target = None;
        self.last_event_ms = timestamp_ms;
        self.last_caught_ms = timestamp_ms;
        Ok(self.param_value)
    }

    pub fn visual_feedback(&self) -> FaderVisualFeedback {
        FaderVisualFeedback {
            control_id: self.control_id,
            channel_id: self.channel_id,
            parameter_id: self.parameter_id,
            hardware_value: self.hw_value,
            parameter_value: self.param_value,
            mismatch_abs: (self.param_value - self.hw_value).abs(),
            state: self.state,
            direction: self.pickup_direction,
            led_hint: compute_led_hint(
                self.state,
                self.hw_value,
                self.param_value,
                self.config.pickup_tolerance,
                self.config.enable_led_hints,
            ),
            mode: self.config.mode,
            online: self.online,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeoverBank {
    pub bank_id: BankId,
    pub name: String,
    pub capacity: usize,
    pub bindings: BTreeMap<ControlId, FaderBinding>,
}

impl TakeoverBank {
    pub fn new(bank_id: BankId, name: String, capacity: usize) -> Result<Self, TakeoverError> {
        if name.trim().is_empty() {
            return Err(TakeoverError::EmptyLabel);
        }
        Ok(Self {
            bank_id,
            name,
            capacity: capacity.clamp(1, DEFAULT_MAX_CONTROLS_PER_BANK),
            bindings: BTreeMap::new(),
        })
    }

    pub fn register_binding(&mut self, binding: FaderBinding) -> Result<(), TakeoverError> {
        if self.bindings.contains_key(&binding.control_id) {
            return Err(TakeoverError::DuplicateControl(binding.control_id));
        }
        if self.bindings.len() >= self.capacity {
            return Err(TakeoverError::BankCapacityExceeded {
                bank_id: self.bank_id,
                limit: self.capacity,
            });
        }
        self.bindings.insert(binding.control_id, binding);
        Ok(())
    }

    pub fn binding(&self, control_id: ControlId) -> Result<&FaderBinding, TakeoverError> {
        self.bindings
            .get(&control_id)
            .ok_or(TakeoverError::UnknownControl(control_id))
    }

    pub fn binding_mut(
        &mut self,
        control_id: ControlId,
    ) -> Result<&mut FaderBinding, TakeoverError> {
        self.bindings
            .get_mut(&control_id)
            .ok_or(TakeoverError::UnknownControl(control_id))
    }

    pub fn rearm_all_for_bank_switch(&mut self, timestamp_ms: u64) {
        for binding in self.bindings.values_mut() {
            let param = binding.param_value;
            let _ = binding.apply_external_parameter_change(
                param,
                DivergenceSource::BankSwitch,
                timestamp_ms,
            );
        }
    }

    pub fn locked_controls(&self) -> BTreeSet<ControlId> {
        self.bindings
            .iter()
            .filter(|(_, b)| b.state.is_locked_waiting())
            .map(|(id, _)| *id)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeoverPreset {
    pub preset_id: PresetId,
    pub name: String,
    pub description_zh: String,
    pub config: TakeoverConfig,
}

impl TakeoverPreset {
    pub fn new(
        preset_id: PresetId,
        name: String,
        description_zh: String,
        config: TakeoverConfig,
    ) -> Result<Self, TakeoverError> {
        if name.trim().is_empty() {
            return Err(TakeoverError::EmptyLabel);
        }
        config.validate()?;
        Ok(Self {
            preset_id,
            name,
            description_zh,
            config,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotControlEntry {
    pub bank_id: BankId,
    pub control_id: ControlId,
    pub channel_id: ChannelId,
    pub parameter_id: ParameterId,
    pub mode: CatchMode,
    pub hw_value: f64,
    pub param_value: f64,
    pub state: LockState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineSnapshot {
    pub schema_version: u32,
    pub active_bank_id: Option<BankId>,
    pub captured_at_ms: u64,
    pub entries: Vec<SnapshotControlEntry>,
    pub checksum: u64,
}

impl EngineSnapshot {
    pub fn compute_checksum(
        schema_version: u32,
        active_bank_id: Option<BankId>,
        captured_at_ms: u64,
        entries: &[SnapshotControlEntry],
    ) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv1a_update(h, &schema_version.to_le_bytes());
        h = fnv1a_update(h, &active_bank_id.map_or(0, BankId::value).to_le_bytes());
        h = fnv1a_update(h, &captured_at_ms.to_le_bytes());
        for entry in entries {
            h = fnv1a_update(h, &entry.bank_id.value().to_le_bytes());
            h = fnv1a_update(h, &entry.control_id.value().to_le_bytes());
            h = fnv1a_update(h, &entry.channel_id.value().to_le_bytes());
            h = fnv1a_update(h, &entry.parameter_id.value().to_le_bytes());
            h = fnv1a_update(h, &[entry.mode as u8, entry.state as u8]);
            h = fnv1a_update(h, &entry.hw_value.to_bits().to_le_bytes());
            h = fnv1a_update(h, &entry.param_value.to_bits().to_le_bytes());
        }
        h
    }

    pub fn verify(&self) -> Result<(), TakeoverError> {
        if self.schema_version != SNAPSHOT_SCHEMA_VERSION {
            return Err(TakeoverError::SnapshotVersionMismatch {
                expected: SNAPSHOT_SCHEMA_VERSION,
                actual: self.schema_version,
            });
        }
        let expected = Self::compute_checksum(
            self.schema_version,
            self.active_bank_id,
            self.captured_at_ms,
            &self.entries,
        );
        if self.checksum != expected {
            return Err(TakeoverError::SnapshotChecksumMismatch {
                expected,
                actual: self.checksum,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlDiagnostic {
    pub control_id: ControlId,
    pub channel_id: ChannelId,
    pub parameter_id: ParameterId,
    pub mode: CatchMode,
    pub state: LockState,
    pub mismatch_abs: f64,
    pub rejected_jumps: u64,
    pub accepted_updates: u64,
    pub filtered_noise_events: u64,
    pub crossover_count: u64,
    pub max_blocked_delta: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HealthReport {
    pub total_banks: usize,
    pub total_bindings: usize,
    pub synced_count: usize,
    pub waiting_pickup_count: usize,
    pub scaling_count: usize,
    pub offline_count: usize,
    pub suspended_count: usize,
    pub total_rejected_jumps: u64,
    pub total_accepted_updates: u64,
    pub total_filtered_noise: u64,
    pub max_blocked_delta: f64,
    pub controls: Vec<ControlDiagnostic>,
}

#[derive(Debug, Clone)]
pub struct TakeoverEngine {
    banks: BTreeMap<BankId, TakeoverBank>,
    active_bank_id: Option<BankId>,
    presets: BTreeMap<PresetId, TakeoverPreset>,
    events: VecDeque<TakeoverEvent>,
    max_events: usize,
    next_sequence: u64,
}

impl Default for TakeoverEngine {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_AUDIT_EVENTS)
    }
}

impl TakeoverEngine {
    pub fn new(max_events: usize) -> Self {
        let mut engine = Self {
            banks: BTreeMap::new(),
            active_bank_id: None,
            presets: BTreeMap::new(),
            events: VecDeque::new(),
            max_events: max_events.max(16),
            next_sequence: 1,
        };
        engine.install_factory_presets();
        engine
    }

    fn install_factory_presets(&mut self) {
        let items = [
            (
                1,
                "现场演出严格拾取",
                "禁止参数突变，严格穿越目标值后接管",
                TakeoverConfig::default_strict_live(),
            ),
            (
                2,
                "标准混音拾取",
                "默认 Pickup 软接管与 LED 方向提示",
                TakeoverConfig::default_pickup(),
            ),
            (
                3,
                "比例追赶平滑",
                "二次缓动 Scale 追赶，快速无跳变收敛",
                TakeoverConfig::default_scale(),
            ),
            (
                4,
                "相对增量编码器",
                "适用相对旋转编码器与高分辨率增量控制",
                TakeoverConfig::default_relative(),
            ),
            (
                5,
                "智能混合接管",
                "远距离比例逼近，近距离自动吸附锁定",
                TakeoverConfig::default_smart(),
            ),
            (
                6,
                "精细母带混音",
                "16 位分辨率对数比例追赶与极小噪声门限",
                TakeoverConfig::default_fine_mix(),
            ),
        ];
        for (raw_id, name, desc, cfg) in items {
            if let Ok(preset_id) = PresetId::new(raw_id)
                && let Ok(preset) =
                    TakeoverPreset::new(preset_id, String::from(name), String::from(desc), cfg)
            {
                self.presets.insert(preset_id, preset);
            }
        }
    }

    fn push_event(
        &mut self,
        timestamp_ms: u64,
        bank_id: BankId,
        control_id: ControlId,
        parameter_id: ParameterId,
        kind: TakeoverEventKind,
        hw_value: f64,
        param_value: f64,
        detail_zh: String,
    ) {
        let sequence = self.next_sequence;
        self.next_sequence += 1;
        if self.events.len() >= self.max_events {
            self.events.pop_front();
        }
        self.events.push_back(TakeoverEvent {
            sequence,
            timestamp_ms,
            bank_id,
            control_id,
            parameter_id,
            kind,
            hw_value,
            param_value,
            detail_zh,
        });
    }

    pub fn add_bank(&mut self, bank: TakeoverBank) -> Result<(), TakeoverError> {
        if self.banks.contains_key(&bank.bank_id) {
            return Err(TakeoverError::DuplicateBank(bank.bank_id));
        }
        if self.banks.len() >= DEFAULT_MAX_BANKS {
            return Err(TakeoverError::MaxBanksExceeded {
                limit: DEFAULT_MAX_BANKS,
            });
        }
        let bank_id = bank.bank_id;
        self.banks.insert(bank_id, bank);
        if self.active_bank_id.is_none() {
            self.active_bank_id = Some(bank_id);
        }
        Ok(())
    }

    pub fn active_bank_id(&self) -> Option<BankId> {
        self.active_bank_id
    }

    pub fn bank(&self, bank_id: BankId) -> Result<&TakeoverBank, TakeoverError> {
        self.banks
            .get(&bank_id)
            .ok_or(TakeoverError::UnknownBank(bank_id))
    }

    pub fn register_binding(
        &mut self,
        bank_id: BankId,
        binding: FaderBinding,
        timestamp_ms: u64,
    ) -> Result<(), TakeoverError> {
        let control_id = binding.control_id;
        let parameter_id = binding.parameter_id;
        let hw_value = binding.hw_value;
        let param_value = binding.param_value;
        let bank = self
            .banks
            .get_mut(&bank_id)
            .ok_or(TakeoverError::UnknownBank(bank_id))?;
        bank.register_binding(binding)?;
        self.push_event(
            timestamp_ms,
            bank_id,
            control_id,
            parameter_id,
            TakeoverEventKind::Registered,
            hw_value,
            param_value,
            format!("已注册控制端 {control_id} 至参数 {parameter_id}"),
        );
        Ok(())
    }

    pub fn switch_bank(
        &mut self,
        target_bank_id: BankId,
        timestamp_ms: u64,
    ) -> Result<usize, TakeoverError> {
        if !self.banks.contains_key(&target_bank_id) {
            return Err(TakeoverError::UnknownBank(target_bank_id));
        }
        self.active_bank_id = Some(target_bank_id);
        let mut touched = Vec::new();
        if let Some(bank) = self.banks.get_mut(&target_bank_id) {
            bank.rearm_all_for_bank_switch(timestamp_ms);
            for b in bank.bindings.values() {
                touched.push((b.control_id, b.parameter_id, b.hw_value, b.param_value));
            }
        }
        let count = touched.len();
        for (control_id, parameter_id, hw, param) in touched {
            self.push_event(
                timestamp_ms,
                target_bank_id,
                control_id,
                parameter_id,
                TakeoverEventKind::BankSwitched,
                hw,
                param,
                format!("切换控制库至 {target_bank_id} 并重新武装软接管"),
            );
        }
        Ok(count)
    }

    pub fn process_input(
        &mut self,
        bank_id: BankId,
        control_id: ControlId,
        hw_norm: f64,
        timestamp_ms: u64,
    ) -> Result<InputDecision, TakeoverError> {
        let bank = self
            .banks
            .get_mut(&bank_id)
            .ok_or(TakeoverError::UnknownBank(bank_id))?;
        let binding = bank.binding_mut(control_id)?;
        let decision = binding.process_hardware_input(hw_norm, timestamp_ms)?;
        let param_after = binding.param_value;
        let detail = String::from(decision.event_kind.label_zh());
        self.push_event(
            timestamp_ms,
            bank_id,
            control_id,
            decision.parameter_id,
            decision.event_kind,
            hw_norm,
            param_after,
            detail,
        );
        Ok(decision)
    }

    pub fn process_input_batch(
        &mut self,
        bank_id: BankId,
        inputs: &[(ControlId, f64, u64)],
    ) -> Result<Vec<InputDecision>, TakeoverError> {
        let mut results = Vec::with_capacity(inputs.len());
        for (control_id, hw_norm, ts) in inputs {
            let decision = self.process_input(bank_id, *control_id, *hw_norm, *ts)?;
            results.push(decision);
        }
        Ok(results)
    }

    pub fn sync_automation_frame(
        &mut self,
        bank_id: BankId,
        updates: &[(ControlId, f64)],
        timestamp_ms: u64,
    ) -> Result<usize, TakeoverError> {
        let bank = self
            .banks
            .get_mut(&bank_id)
            .ok_or(TakeoverError::UnknownBank(bank_id))?;
        let mut diverged = Vec::new();
        for (control_id, new_param) in updates {
            let binding = bank.binding_mut(*control_id)?;
            binding.apply_external_parameter_change(
                *new_param,
                DivergenceSource::AutomationPlayback,
                timestamp_ms,
            )?;
            if binding.state.is_locked_waiting() || binding.state == LockState::Scaling {
                diverged.push((
                    binding.control_id,
                    binding.parameter_id,
                    binding.hw_value,
                    binding.param_value,
                ));
            }
        }
        let count = diverged.len();
        for (control_id, parameter_id, hw, param) in diverged {
            self.push_event(
                timestamp_ms,
                bank_id,
                control_id,
                parameter_id,
                TakeoverEventKind::Diverged,
                hw,
                param,
                String::from("自动化帧导致推子与参数偏离"),
            );
        }
        Ok(count)
    }

    pub fn register_preset(&mut self, preset: TakeoverPreset) -> Result<(), TakeoverError> {
        if self.presets.contains_key(&preset.preset_id) {
            return Err(TakeoverError::DuplicatePreset(preset.preset_id));
        }
        self.presets.insert(preset.preset_id, preset);
        Ok(())
    }

    pub fn apply_preset_to_bank(
        &mut self,
        bank_id: BankId,
        preset_id: PresetId,
        timestamp_ms: u64,
    ) -> Result<usize, TakeoverError> {
        let preset_cfg = self
            .presets
            .get(&preset_id)
            .ok_or(TakeoverError::UnknownPreset(preset_id))?
            .config
            .clone();
        let preset_name = self
            .presets
            .get(&preset_id)
            .ok_or(TakeoverError::UnknownPreset(preset_id))?
            .name
            .clone();
        let bank = self
            .banks
            .get_mut(&bank_id)
            .ok_or(TakeoverError::UnknownBank(bank_id))?;
        let mut records = Vec::new();
        for binding in bank.bindings.values_mut() {
            binding.config = preset_cfg.clone();
            binding.set_mode(preset_cfg.mode, timestamp_ms)?;
            records.push((
                binding.control_id,
                binding.parameter_id,
                binding.hw_value,
                binding.param_value,
            ));
        }
        let count = records.len();
        for (control_id, parameter_id, hw, param) in records {
            self.push_event(
                timestamp_ms,
                bank_id,
                control_id,
                parameter_id,
                TakeoverEventKind::PresetRecalled,
                hw,
                param,
                format!("已应用预设：{preset_name}"),
            );
        }
        Ok(count)
    }

    pub fn set_control_mode(
        &mut self,
        bank_id: BankId,
        control_id: ControlId,
        mode: CatchMode,
        timestamp_ms: u64,
    ) -> Result<(), TakeoverError> {
        let bank = self
            .banks
            .get_mut(&bank_id)
            .ok_or(TakeoverError::UnknownBank(bank_id))?;
        let binding = bank.binding_mut(control_id)?;
        binding.set_mode(mode, timestamp_ms)?;
        let parameter_id = binding.parameter_id;
        let hw = binding.hw_value;
        let param = binding.param_value;
        self.push_event(
            timestamp_ms,
            bank_id,
            control_id,
            parameter_id,
            TakeoverEventKind::ModeChanged,
            hw,
            param,
            format!("控制端追赶模式切换为：{}", mode.label_zh()),
        );
        Ok(())
    }

    pub fn tick_all_timeouts(&mut self, now_ms: u64) -> usize {
        let mut suspended_count = 0usize;
        for bank in self.banks.values_mut() {
            for binding in bank.bindings.values_mut() {
                if binding.check_pickup_timeout(now_ms) {
                    suspended_count += 1;
                }
            }
        }
        suspended_count
    }

    pub fn capture_snapshot(&self, captured_at_ms: u64) -> EngineSnapshot {
        let mut entries = Vec::new();
        for (bank_id, bank) in &self.banks {
            for binding in bank.bindings.values() {
                entries.push(SnapshotControlEntry {
                    bank_id: *bank_id,
                    control_id: binding.control_id,
                    channel_id: binding.channel_id,
                    parameter_id: binding.parameter_id,
                    mode: binding.config.mode,
                    hw_value: binding.hw_value,
                    param_value: binding.param_value,
                    state: binding.state,
                });
            }
        }
        let checksum = EngineSnapshot::compute_checksum(
            SNAPSHOT_SCHEMA_VERSION,
            self.active_bank_id,
            captured_at_ms,
            &entries,
        );
        EngineSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            active_bank_id: self.active_bank_id,
            captured_at_ms,
            entries,
            checksum,
        }
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &EngineSnapshot,
        timestamp_ms: u64,
    ) -> Result<usize, TakeoverError> {
        snapshot.verify()?;
        let mut restored = 0usize;
        let mut events_to_push = Vec::new();
        for entry in &snapshot.entries {
            if let Some(bank) = self.banks.get_mut(&entry.bank_id)
                && let Some(binding) = bank.bindings.get_mut(&entry.control_id)
            {
                let hw = ensure_normalized(entry.hw_value, "snapshot.hw_value")?;
                let param = ensure_normalized(entry.param_value, "snapshot.param_value")?;
                binding.config.mode = entry.mode;
                binding.hw_value = hw;
                binding.prev_hw_value = hw;
                binding.param_value = param;
                binding.hw_anchor = hw;
                binding.param_anchor = param;
                binding.state = entry.state;
                binding.pickup_direction =
                    compute_pickup_direction(hw, param, binding.config.pickup_tolerance);
                binding.last_event_ms = timestamp_ms;
                events_to_push.push((
                    entry.bank_id,
                    entry.control_id,
                    entry.parameter_id,
                    hw,
                    param,
                ));
                restored += 1;
            }
        }
        if let Some(active) = snapshot.active_bank_id
            && self.banks.contains_key(&active)
        {
            self.active_bank_id = Some(active);
        }
        for (bank_id, control_id, parameter_id, hw, param) in events_to_push {
            self.push_event(
                timestamp_ms,
                bank_id,
                control_id,
                parameter_id,
                TakeoverEventKind::SnapshotRestored,
                hw,
                param,
                String::from("已从校验通过的快照恢复推子状态"),
            );
        }
        Ok(restored)
    }

    pub fn events(&self) -> &VecDeque<TakeoverEvent> {
        &self.events
    }

    pub fn presets(&self) -> &BTreeMap<PresetId, TakeoverPreset> {
        &self.presets
    }

    pub fn health_report(&self) -> HealthReport {
        let mut total_bindings = 0usize;
        let mut synced_count = 0usize;
        let mut waiting_pickup_count = 0usize;
        let mut scaling_count = 0usize;
        let mut offline_count = 0usize;
        let mut suspended_count = 0usize;
        let mut total_rejected_jumps = 0u64;
        let mut total_accepted_updates = 0u64;
        let mut total_filtered_noise = 0u64;
        let mut max_blocked_delta = 0.0f64;
        let mut controls = Vec::new();

        for bank in self.banks.values() {
            for b in bank.bindings.values() {
                total_bindings += 1;
                match b.state {
                    LockState::Synced | LockState::Caught => synced_count += 1,
                    LockState::WaitingPickup
                    | LockState::DivergedByAutomation
                    | LockState::DivergedByPreset
                    | LockState::DivergedByBankSwitch => waiting_pickup_count += 1,
                    LockState::Scaling => scaling_count += 1,
                    LockState::HardwareOffline => offline_count += 1,
                    LockState::Suspended => suspended_count += 1,
                }
                total_rejected_jumps += b.rejected_jumps;
                total_accepted_updates += b.accepted_updates;
                total_filtered_noise += b.filtered_noise_events;
                max_blocked_delta = max_blocked_delta.max(b.max_blocked_delta);
                controls.push(ControlDiagnostic {
                    control_id: b.control_id,
                    channel_id: b.channel_id,
                    parameter_id: b.parameter_id,
                    mode: b.config.mode,
                    state: b.state,
                    mismatch_abs: (b.param_value - b.hw_value).abs(),
                    rejected_jumps: b.rejected_jumps,
                    accepted_updates: b.accepted_updates,
                    filtered_noise_events: b.filtered_noise_events,
                    crossover_count: b.crossover_count,
                    max_blocked_delta: b.max_blocked_delta,
                });
            }
        }

        HealthReport {
            total_banks: self.banks.len(),
            total_bindings,
            synced_count,
            waiting_pickup_count,
            scaling_count,
            offline_count,
            suspended_count,
            total_rejected_jumps,
            total_accepted_updates,
            total_filtered_noise,
            max_blocked_delta,
            controls,
        }
    }

    pub fn export_summary_lines(&self) -> Vec<String> {
        let report = self.health_report();
        vec![
            format!("控制库总数：{}", report.total_banks),
            format!("推子绑定总数：{}", report.total_bindings),
            format!("已同步数量：{}", report.synced_count),
            format!("等待拾取数量：{}", report.waiting_pickup_count),
            format!("比例追赶数量：{}", report.scaling_count),
            format!("硬件离线数量：{}", report.offline_count),
            format!("已拦截跳变次数：{}", report.total_rejected_jumps),
            format!("已过滤噪声次数：{}", report.total_filtered_noise),
            format!("最大拦截偏差：{:.4}", report.max_blocked_delta),
        ]
    }
}

#[cfg(test)]
mod tests;
