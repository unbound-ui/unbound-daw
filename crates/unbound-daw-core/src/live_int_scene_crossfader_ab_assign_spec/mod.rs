use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::f64::consts::{FRAC_PI_2, PI};
use std::fmt;

#[cfg(test)]
mod tests;

const SPEC_VERSION: u32 = 1;
const MAX_TRACKS: usize = 256;
const MAX_SCENES: usize = 128;
const MAX_AUDIT_EVENTS: usize = 512;
const MAX_SCENE_NAME_BYTES: usize = 96;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const MIN_RAMP_MS: f64 = 0.5;
const MAX_RAMP_MS: f64 = 250.0;
const DEFAULT_RAMP_MS: f64 = 12.0;
const MIN_DEAD_ZONE_HALF: f64 = 0.0;
const MAX_DEAD_ZONE_HALF: f64 = 0.40;
const DEFAULT_DEAD_ZONE_HALF: f64 = 0.02;
const MIN_CURVE_SHAPING: f64 = 0.1;
const MAX_CURVE_SHAPING: f64 = 10.0;
const DEFAULT_SHARP_CUT_SHAPING: f64 = 4.0;
const DEFAULT_SLOW_CUT_SHAPING: f64 = 0.5;
const DEFAULT_UNIT_SHAPING: f64 = 1.0;
const MIN_DIP_DEPTH_DB: f64 = 0.0;
const MAX_DIP_DEPTH_DB: f64 = 24.0;
const DEFAULT_DIP_DEPTH_DB: f64 = 3.0;
const CENTER_POSITION: f64 = 0.5;
const EPSILON: f64 = 1e-9;

pub fn spec_version() -> u32 {
    SPEC_VERSION
}

pub fn max_tracks() -> usize {
    MAX_TRACKS
}

pub fn max_scenes() -> usize {
    MAX_SCENES
}

pub fn max_audit_events() -> usize {
    MAX_AUDIT_EVENTS
}

pub fn default_sample_rate_hz() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
}

pub fn default_ramp_ms() -> f64 {
    DEFAULT_RAMP_MS
}

pub fn default_dead_zone_half() -> f64 {
    DEFAULT_DEAD_ZONE_HALF
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(u32);

impl TrackId {
    pub fn new(value: u32) -> Result<Self, CrossfaderSpecError> {
        if value == 0 {
            return Err(CrossfaderSpecError::InvalidTrackId { value });
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for TrackId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "轨道#{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SceneId(u32);

impl SceneId {
    pub fn new(value: u32) -> Result<Self, CrossfaderSpecError> {
        if value == 0 {
            return Err(CrossfaderSpecError::InvalidSceneId { value });
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for SceneId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "场景#{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfaderBusAssign {
    GroupA,
    GroupB,
    Thru,
}

impl CrossfaderBusAssign {
    pub fn all() -> [Self; 3] {
        [Self::GroupA, Self::GroupB, Self::Thru]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::GroupA => "A 组",
            Self::GroupB => "B 组",
            Self::Thru => "直通",
        }
    }

    pub fn is_crossfaded(self) -> bool {
        !matches!(self, Self::Thru)
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::GroupA => Self::GroupB,
            Self::GroupB => Self::GroupA,
            Self::Thru => Self::Thru,
        }
    }

    pub fn unit_weights(self) -> BusWeights {
        match self {
            Self::GroupA => BusWeights {
                weight_a: 1.0,
                weight_b: 0.0,
                weight_thru: 0.0,
            },
            Self::GroupB => BusWeights {
                weight_a: 0.0,
                weight_b: 1.0,
                weight_thru: 0.0,
            },
            Self::Thru => BusWeights {
                weight_a: 0.0,
                weight_b: 0.0,
                weight_thru: 1.0,
            },
        }
    }
}

impl fmt::Display for CrossfaderBusAssign {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfaderCurveLaw {
    EqualPower,
    ConstantPower,
    Linear,
    SharpCut,
    SmoothTransition,
    SlowCut,
}

impl CrossfaderCurveLaw {
    pub fn all() -> [Self; 6] {
        [
            Self::EqualPower,
            Self::ConstantPower,
            Self::Linear,
            Self::SharpCut,
            Self::SmoothTransition,
            Self::SlowCut,
        ]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率",
            Self::ConstantPower => "恒定功率",
            Self::Linear => "线性",
            Self::SharpCut => "快切",
            Self::SmoothTransition => "过渡",
            Self::SlowCut => "慢切",
        }
    }

    pub fn default_shaping(self) -> f64 {
        match self {
            Self::SharpCut => DEFAULT_SHARP_CUT_SHAPING,
            Self::SlowCut => DEFAULT_SLOW_CUT_SHAPING,
            Self::EqualPower | Self::ConstantPower | Self::Linear | Self::SmoothTransition => {
                DEFAULT_UNIT_SHAPING
            }
        }
    }

    pub fn preserves_power_sum(self) -> bool {
        matches!(self, Self::EqualPower | Self::ConstantPower)
    }
}

impl fmt::Display for CrossfaderCurveLaw {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfaderPolarity {
    Normal,
    Reversed,
}

impl CrossfaderPolarity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正向",
            Self::Reversed => "反转",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Normal => Self::Reversed,
            Self::Reversed => Self::Normal,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RampShape {
    Linear,
    EqualPowerCosine,
    SmoothStep,
}

impl RampShape {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性斜坡",
            Self::EqualPowerCosine => "等功率余弦斜坡",
            Self::SmoothStep => "平滑阶跃斜坡",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SceneCrossfaderRestorePolicy {
    PreserveLive,
    RestoreAssignmentsOnly,
    RestoreAssignmentsAndCurve,
    RestoreFullSnapshot,
    FadeToSnapshotPosition,
}

impl SceneCrossfaderRestorePolicy {
    pub fn all() -> [Self; 5] {
        [
            Self::PreserveLive,
            Self::RestoreAssignmentsOnly,
            Self::RestoreAssignmentsAndCurve,
            Self::RestoreFullSnapshot,
            Self::FadeToSnapshotPosition,
        ]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreserveLive => "保持实时状态",
            Self::RestoreAssignmentsOnly => "仅恢复轨道指派",
            Self::RestoreAssignmentsAndCurve => "恢复指派与曲线参数",
            Self::RestoreFullSnapshot => "完整恢复快照",
            Self::FadeToSnapshotPosition => "平滑过渡至快照位置",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AssignTransitionPhase {
    Stable,
    Ramping,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BusWeights {
    pub weight_a: f64,
    pub weight_b: f64,
    pub weight_thru: f64,
}

impl BusWeights {
    pub fn sum(self) -> f64 {
        self.weight_a + self.weight_b + self.weight_thru
    }

    pub fn is_finite(self) -> bool {
        self.weight_a.is_finite() && self.weight_b.is_finite() && self.weight_thru.is_finite()
    }

    pub fn apply_gains(self, gains: &CrossfaderGains) -> f64 {
        self.weight_a * gains.gain_a
            + self.weight_b * gains.gain_b
            + self.weight_thru * gains.thru_gain
    }

    pub fn component_gains(self, gains: &CrossfaderGains) -> (f64, f64, f64) {
        (
            self.weight_a * gains.gain_a,
            self.weight_b * gains.gain_b,
            self.weight_thru * gains.thru_gain,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossfaderGains {
    pub gain_a: f64,
    pub gain_b: f64,
    pub thru_gain: f64,
    pub effective_position: f64,
    pub in_dead_zone: bool,
}

impl CrossfaderGains {
    pub fn power_sum(&self) -> f64 {
        self.gain_a * self.gain_a + self.gain_b * self.gain_b
    }

    pub fn amplitude_sum(&self) -> f64 {
        self.gain_a + self.gain_b
    }

    pub fn is_finite(&self) -> bool {
        self.gain_a.is_finite()
            && self.gain_b.is_finite()
            && self.thru_gain.is_finite()
            && self.effective_position.is_finite()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossfaderCurveConfig {
    pub law: CrossfaderCurveLaw,
    pub dead_zone_half: f64,
    pub polarity: CrossfaderPolarity,
    pub curve_shaping: f64,
    pub dip_depth_db: f64,
}

impl Default for CrossfaderCurveConfig {
    fn default() -> Self {
        Self {
            law: CrossfaderCurveLaw::EqualPower,
            dead_zone_half: DEFAULT_DEAD_ZONE_HALF,
            polarity: CrossfaderPolarity::Normal,
            curve_shaping: DEFAULT_UNIT_SHAPING,
            dip_depth_db: DEFAULT_DIP_DEPTH_DB,
        }
    }
}

impl CrossfaderCurveConfig {
    pub fn for_law(law: CrossfaderCurveLaw) -> Self {
        Self {
            law,
            dead_zone_half: DEFAULT_DEAD_ZONE_HALF,
            polarity: CrossfaderPolarity::Normal,
            curve_shaping: law.default_shaping(),
            dip_depth_db: DEFAULT_DIP_DEPTH_DB,
        }
    }

    pub fn validate(&self) -> Result<(), CrossfaderSpecError> {
        if !self.dead_zone_half.is_finite()
            || self.dead_zone_half < MIN_DEAD_ZONE_HALF
            || self.dead_zone_half > MAX_DEAD_ZONE_HALF
        {
            return Err(CrossfaderSpecError::InvalidDeadZone {
                value: self.dead_zone_half,
                min: MIN_DEAD_ZONE_HALF,
                max: MAX_DEAD_ZONE_HALF,
            });
        }
        if !self.curve_shaping.is_finite()
            || self.curve_shaping < MIN_CURVE_SHAPING
            || self.curve_shaping > MAX_CURVE_SHAPING
        {
            return Err(CrossfaderSpecError::InvalidCurveShaping {
                value: self.curve_shaping,
                min: MIN_CURVE_SHAPING,
                max: MAX_CURVE_SHAPING,
            });
        }
        if !self.dip_depth_db.is_finite()
            || self.dip_depth_db < MIN_DIP_DEPTH_DB
            || self.dip_depth_db > MAX_DIP_DEPTH_DB
        {
            return Err(CrossfaderSpecError::InvalidDipDepthDb {
                value: self.dip_depth_db,
                min: MIN_DIP_DEPTH_DB,
                max: MAX_DIP_DEPTH_DB,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HotSwitchRampConfig {
    pub ramp_ms: f64,
    pub sample_rate_hz: u32,
    pub shape: RampShape,
}

impl Default for HotSwitchRampConfig {
    fn default() -> Self {
        Self {
            ramp_ms: DEFAULT_RAMP_MS,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            shape: RampShape::EqualPowerCosine,
        }
    }
}

impl HotSwitchRampConfig {
    pub fn validate(&self) -> Result<(), CrossfaderSpecError> {
        if !self.ramp_ms.is_finite() || self.ramp_ms < MIN_RAMP_MS || self.ramp_ms > MAX_RAMP_MS {
            return Err(CrossfaderSpecError::InvalidRampMs {
                value: self.ramp_ms,
                min: MIN_RAMP_MS,
                max: MAX_RAMP_MS,
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(CrossfaderSpecError::InvalidSampleRate {
                value: self.sample_rate_hz,
                min: MIN_SAMPLE_RATE_HZ,
                max: MAX_SAMPLE_RATE_HZ,
            });
        }
        Ok(())
    }

    pub fn ramp_frames(&self) -> usize {
        let raw = (self.ramp_ms * f64::from(self.sample_rate_hz) / 1000.0).round();
        if raw.is_finite() && raw >= 1.0 {
            raw as usize
        } else {
            1
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackCrossfaderState {
    pub track_id: TrackId,
    pub previous_assign: CrossfaderBusAssign,
    pub current_assign: CrossfaderBusAssign,
    pub target_assign: CrossfaderBusAssign,
    pub phase: AssignTransitionPhase,
    pub ramp_elapsed_frames: usize,
    pub ramp_total_frames: usize,
    pub ramp_shape: RampShape,
    pub locked: bool,
    pub weights: BusWeights,
    pub switch_count: u64,
    pub last_step_delta: f64,
}

impl TrackCrossfaderState {
    fn new(track_id: TrackId, initial: CrossfaderBusAssign, shape: RampShape) -> Self {
        Self {
            track_id,
            previous_assign: initial,
            current_assign: initial,
            target_assign: initial,
            phase: AssignTransitionPhase::Stable,
            ramp_elapsed_frames: 0,
            ramp_total_frames: 0,
            ramp_shape: shape,
            locked: false,
            weights: initial.unit_weights(),
            switch_count: 0,
            last_step_delta: 0.0,
        }
    }

    pub fn progress(&self) -> f64 {
        if self.phase == AssignTransitionPhase::Stable || self.ramp_total_frames == 0 {
            return 1.0;
        }
        (self.ramp_elapsed_frames as f64 / self.ramp_total_frames as f64).clamp(0.0, 1.0)
    }

    pub fn is_ramping(&self) -> bool {
        self.phase == AssignTransitionPhase::Ramping
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneCrossfaderSnapshot {
    pub scene_id: SceneId,
    pub name: String,
    pub position: f64,
    pub curve: CrossfaderCurveConfig,
    pub assignments: BTreeMap<TrackId, CrossfaderBusAssign>,
    pub policy_override: Option<SceneCrossfaderRestorePolicy>,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneRecallSummary {
    pub scene_id: SceneId,
    pub applied_policy: SceneCrossfaderRestorePolicy,
    pub updated_track_count: usize,
    pub skipped_locked_count: usize,
    pub missing_track_count: usize,
    pub curve_restored: bool,
    pub position_updated: bool,
    pub fade_started: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossfaderAuditEventKind {
    TrackRegistered,
    TrackUnregistered,
    TrackAssignedRamped,
    TrackAssignedImmediate,
    TrackLockedChanged,
    TrackSwitchBlockedLocked,
    PositionChanged,
    PositionFadeStarted,
    PositionFadeCompleted,
    CurveUpdated,
    PolarityToggled,
    RampConfigUpdated,
    SceneCaptured,
    SceneUpdated,
    SceneDeleted,
    SceneRecalled,
    NonFiniteSanitized,
    SwitchCompleted,
}

impl CrossfaderAuditEventKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TrackRegistered => "已注册轨道",
            Self::TrackUnregistered => "已移除轨道",
            Self::TrackAssignedRamped => "轨道热切换启动斜坡",
            Self::TrackAssignedImmediate => "轨道立即指派",
            Self::TrackLockedChanged => "轨道锁定状态变更",
            Self::TrackSwitchBlockedLocked => "锁定轨道拦截切换",
            Self::PositionChanged => "推子位置变更",
            Self::PositionFadeStarted => "推子位置平滑过渡启动",
            Self::PositionFadeCompleted => "推子位置平滑过渡完成",
            Self::CurveUpdated => "增益曲线参数更新",
            Self::PolarityToggled => "极性反转切换",
            Self::RampConfigUpdated => "防爆音斜坡参数更新",
            Self::SceneCaptured => "已捕获场景快照",
            Self::SceneUpdated => "已更新场景快照",
            Self::SceneDeleted => "已删除场景快照",
            Self::SceneRecalled => "已恢复场景快照",
            Self::NonFiniteSanitized => "已清洗非有限数值",
            Self::SwitchCompleted => "轨道热切换完成",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CrossfaderAuditEvent {
    pub seq: u64,
    pub frame_cursor: u64,
    pub kind: CrossfaderAuditEventKind,
    pub track_id: Option<TrackId>,
    pub scene_id: Option<SceneId>,
    pub detail_zh: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossfaderTelemetry {
    pub total_tracks: usize,
    pub group_a_count: usize,
    pub group_b_count: usize,
    pub thru_count: usize,
    pub locked_count: usize,
    pub ramping_count: usize,
    pub scene_count: usize,
    pub active_scene: Option<SceneId>,
    pub raw_position: f64,
    pub effective_position: f64,
    pub in_dead_zone: bool,
    pub gain_a: f64,
    pub gain_b: f64,
    pub thru_gain: f64,
    pub power_sum: f64,
    pub amplitude_sum: f64,
    pub total_switches: u64,
    pub total_scene_recalls: u64,
    pub total_frames_advanced: u64,
    pub sanitized_non_finite_count: u64,
    pub max_step_delta: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CrossfaderSpecError {
    InvalidTrackId { value: u32 },
    InvalidSceneId { value: u32 },
    TrackAlreadyExists { track_id: TrackId },
    TrackNotFound { track_id: TrackId },
    TrackLimitReached { max: usize },
    TrackLocked { track_id: TrackId },
    SceneAlreadyExists { scene_id: SceneId },
    SceneNotFound { scene_id: SceneId },
    SceneLimitReached { max: usize },
    InvalidSceneName { reason: String },
    InvalidDeadZone { value: f64, min: f64, max: f64 },
    InvalidCurveShaping { value: f64, min: f64, max: f64 },
    InvalidDipDepthDb { value: f64, min: f64, max: f64 },
    InvalidRampMs { value: f64, min: f64, max: f64 },
    InvalidSampleRate { value: u32, min: u32, max: u32 },
    InvalidPosition { value: f64 },
    InvalidTablePoints { points: usize },
    InvariantViolation { detail: String },
}

impl fmt::Display for CrossfaderSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTrackId { value } => {
                write!(f, "无效的轨道编号 {value}：必须大于 0")
            }
            Self::InvalidSceneId { value } => {
                write!(f, "无效的场景编号 {value}：必须大于 0")
            }
            Self::TrackAlreadyExists { track_id } => {
                write!(f, "{track_id} 已存在，不能重复注册")
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到 {track_id}")
            }
            Self::TrackLimitReached { max } => {
                write!(f, "已达到最大轨道数上限 {max}")
            }
            Self::TrackLocked { track_id } => {
                write!(f, "{track_id} 已锁定，禁止修改交叉推子指派")
            }
            Self::SceneAlreadyExists { scene_id } => {
                write!(f, "{scene_id} 快照已存在，请使用更新接口")
            }
            Self::SceneNotFound { scene_id } => {
                write!(f, "未找到 {scene_id} 快照")
            }
            Self::SceneLimitReached { max } => {
                write!(f, "已达到最大场景快照数上限 {max}")
            }
            Self::InvalidSceneName { reason } => {
                write!(f, "无效的场景名称：{reason}")
            }
            Self::InvalidDeadZone { value, min, max } => {
                write!(f, "无效的中心死区半宽 {value}：允许范围为 [{min}, {max}]")
            }
            Self::InvalidCurveShaping { value, min, max } => {
                write!(f, "无效的曲线整形系数 {value}：允许范围为 [{min}, {max}]")
            }
            Self::InvalidDipDepthDb { value, min, max } => {
                write!(
                    f,
                    "无效的慢切中点衰减 {value} dB：允许范围为 [{min}, {max}]"
                )
            }
            Self::InvalidRampMs { value, min, max } => {
                write!(
                    f,
                    "无效的防爆音斜坡时长 {value} ms：允许范围为 [{min}, {max}]"
                )
            }
            Self::InvalidSampleRate { value, min, max } => {
                write!(f, "无效的采样率 {value} Hz：允许范围为 [{min}, {max}]")
            }
            Self::InvalidPosition { value } => {
                write!(f, "无效的交叉推子位置 {value}：必须为有限数值")
            }
            Self::InvalidTablePoints { points } => {
                write!(f, "无效的采样曲线点数 {points}：至少需要 2 个点")
            }
            Self::InvariantViolation { detail } => {
                write!(f, "交叉推子状态不变量校验失败：{detail}")
            }
        }
    }
}

impl std::error::Error for CrossfaderSpecError {}

pub fn sanitize_unit(value: f64) -> (f64, bool) {
    if !value.is_finite() {
        return (CENTER_POSITION, true);
    }
    if value < 0.0 {
        return (0.0, true);
    }
    if value > 1.0 {
        return (1.0, true);
    }
    (value, false)
}

pub fn apply_polarity(position: f64, polarity: CrossfaderPolarity) -> f64 {
    let (clamped, _) = sanitize_unit(position);
    match polarity {
        CrossfaderPolarity::Normal => clamped,
        CrossfaderPolarity::Reversed => 1.0 - clamped,
    }
}

pub fn apply_dead_zone(position: f64, dead_zone_half: f64) -> (f64, bool) {
    let (clamped, _) = sanitize_unit(position);
    let dz = dead_zone_half.clamp(MIN_DEAD_ZONE_HALF, MAX_DEAD_ZONE_HALF);
    if dz <= EPSILON {
        return (clamped, false);
    }
    let low = CENTER_POSITION - dz;
    let high = CENTER_POSITION + dz;
    if clamped >= low && clamped <= high {
        return (CENTER_POSITION, true);
    }
    if clamped < low {
        let mapped = (clamped / low) * CENTER_POSITION;
        (mapped.clamp(0.0, CENTER_POSITION), false)
    } else {
        let span = 1.0 - high;
        let mapped = CENTER_POSITION + ((clamped - high) / span) * CENTER_POSITION;
        (mapped.clamp(CENTER_POSITION, 1.0), false)
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn evaluate_curve_law(raw_position: f64, config: &CrossfaderCurveConfig) -> CrossfaderGains {
    let polarized = apply_polarity(raw_position, config.polarity);
    let (u, in_dead_zone) = apply_dead_zone(polarized, config.dead_zone_half);
    let shaping = config
        .curve_shaping
        .clamp(MIN_CURVE_SHAPING, MAX_CURVE_SHAPING);
    let (gain_a, gain_b) = match config.law {
        CrossfaderCurveLaw::EqualPower => {
            let theta = u * FRAC_PI_2;
            (theta.cos(), theta.sin())
        }
        CrossfaderCurveLaw::ConstantPower => ((1.0 - u).max(0.0).sqrt(), u.max(0.0).sqrt()),
        CrossfaderCurveLaw::Linear => (1.0 - u, u),
        CrossfaderCurveLaw::SharpCut => {
            let power = shaping.max(1.0);
            let ga = (1.0 - u.powf(power)).clamp(0.0, 1.0);
            let gb = (1.0 - (1.0 - u).powf(power)).clamp(0.0, 1.0);
            (ga, gb)
        }
        CrossfaderCurveLaw::SmoothTransition => {
            let ga = 0.5 * (1.0 + (PI * u).cos());
            let gb = 0.5 * (1.0 - (PI * u).cos());
            (ga.clamp(0.0, 1.0), gb.clamp(0.0, 1.0))
        }
        CrossfaderCurveLaw::SlowCut => {
            let power = (1.0 / shaping.max(MIN_CURVE_SHAPING)).max(1.0);
            let base_a = (1.0 - u).max(0.0).powf(power);
            let base_b = u.max(0.0).powf(power);
            let dip_linear = db_to_linear(
                -config
                    .dip_depth_db
                    .clamp(MIN_DIP_DEPTH_DB, MAX_DIP_DEPTH_DB),
            );
            let center_bell = (PI * u).sin();
            let atten = 1.0 - (1.0 - dip_linear) * center_bell;
            (
                (base_a * atten).clamp(0.0, 1.0),
                (base_b * atten).clamp(0.0, 1.0),
            )
        }
    };
    CrossfaderGains {
        gain_a: gain_a.clamp(0.0, 1.0),
        gain_b: gain_b.clamp(0.0, 1.0),
        thru_gain: 1.0,
        effective_position: u,
        in_dead_zone,
    }
}

pub fn evaluate_ramp_fraction(raw_t: f64, shape: RampShape) -> f64 {
    let (t, _) = sanitize_unit(raw_t);
    match shape {
        RampShape::Linear => t,
        RampShape::EqualPowerCosine => (t * FRAC_PI_2).sin().clamp(0.0, 1.0),
        RampShape::SmoothStep => (t * t * (3.0 - 2.0 * t)).clamp(0.0, 1.0),
    }
}

pub fn interpolate_bus_weights(
    from: CrossfaderBusAssign,
    to: CrossfaderBusAssign,
    fraction: f64,
    shape: RampShape,
) -> BusWeights {
    let (t, _) = sanitize_unit(fraction);
    let from_w = from.unit_weights();
    let to_w = to.unit_weights();
    let (out_gain, in_gain) = match shape {
        RampShape::Linear => (1.0 - t, t),
        RampShape::EqualPowerCosine => {
            let theta = t * FRAC_PI_2;
            (theta.cos(), theta.sin())
        }
        RampShape::SmoothStep => {
            let s = t * t * (3.0 - 2.0 * t);
            (1.0 - s, s)
        }
    };
    BusWeights {
        weight_a: from_w.weight_a * out_gain + to_w.weight_a * in_gain,
        weight_b: from_w.weight_b * out_gain + to_w.weight_b * in_gain,
        weight_thru: from_w.weight_thru * out_gain + to_w.weight_thru * in_gain,
    }
}

fn validate_scene_name(name: &str) -> Result<String, CrossfaderSpecError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(CrossfaderSpecError::InvalidSceneName {
            reason: "场景名称不能为空".to_string(),
        });
    }
    if trimmed.len() > MAX_SCENE_NAME_BYTES {
        return Err(CrossfaderSpecError::InvalidSceneName {
            reason: format!("长度超出上限 {MAX_SCENE_NAME_BYTES} 字节"),
        });
    }
    if trimmed.chars().any(|ch| ch.is_control()) {
        return Err(CrossfaderSpecError::InvalidSceneName {
            reason: "不能包含控制字符".to_string(),
        });
    }
    Ok(trimmed.to_string())
}

#[derive(Clone, Debug)]
pub struct CrossfaderSpecEngine {
    tracks: BTreeMap<TrackId, TrackCrossfaderState>,
    scenes: BTreeMap<SceneId, SceneCrossfaderSnapshot>,
    active_scene: Option<SceneId>,
    position: f64,
    position_ramp_start: f64,
    position_ramp_target: Option<f64>,
    position_ramp_elapsed: usize,
    position_ramp_total: usize,
    curve: CrossfaderCurveConfig,
    ramp_config: HotSwitchRampConfig,
    default_restore_policy: SceneCrossfaderRestorePolicy,
    audit_log: VecDeque<CrossfaderAuditEvent>,
    next_event_seq: u64,
    frame_cursor: u64,
    total_switches: u64,
    total_scene_recalls: u64,
    sanitized_non_finite_count: u64,
    max_step_delta: f64,
}

impl Default for CrossfaderSpecEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl CrossfaderSpecEngine {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
            scenes: BTreeMap::new(),
            active_scene: None,
            position: CENTER_POSITION,
            position_ramp_start: CENTER_POSITION,
            position_ramp_target: None,
            position_ramp_elapsed: 0,
            position_ramp_total: 0,
            curve: CrossfaderCurveConfig::default(),
            ramp_config: HotSwitchRampConfig::default(),
            default_restore_policy: SceneCrossfaderRestorePolicy::RestoreAssignmentsAndCurve,
            audit_log: VecDeque::new(),
            next_event_seq: 1,
            frame_cursor: 0,
            total_switches: 0,
            total_scene_recalls: 0,
            sanitized_non_finite_count: 0,
            max_step_delta: 0.0,
        }
    }

    pub fn with_config(
        curve: CrossfaderCurveConfig,
        ramp_config: HotSwitchRampConfig,
        default_restore_policy: SceneCrossfaderRestorePolicy,
    ) -> Result<Self, CrossfaderSpecError> {
        curve.validate()?;
        ramp_config.validate()?;
        let mut engine = Self::new();
        engine.curve = curve;
        engine.ramp_config = ramp_config;
        engine.default_restore_policy = default_restore_policy;
        Ok(engine)
    }

    pub fn curve_config(&self) -> CrossfaderCurveConfig {
        self.curve
    }

    pub fn ramp_config(&self) -> HotSwitchRampConfig {
        self.ramp_config
    }

    pub fn default_restore_policy(&self) -> SceneCrossfaderRestorePolicy {
        self.default_restore_policy
    }

    pub fn raw_position(&self) -> f64 {
        self.position
    }

    pub fn active_scene(&self) -> Option<SceneId> {
        self.active_scene
    }

    pub fn is_position_fading(&self) -> bool {
        self.position_ramp_target.is_some()
    }

    pub fn register_track(
        &mut self,
        track_id: TrackId,
        initial_assign: CrossfaderBusAssign,
    ) -> Result<(), CrossfaderSpecError> {
        if self.tracks.contains_key(&track_id) {
            return Err(CrossfaderSpecError::TrackAlreadyExists { track_id });
        }
        if self.tracks.len() >= MAX_TRACKS {
            return Err(CrossfaderSpecError::TrackLimitReached { max: MAX_TRACKS });
        }
        let state = TrackCrossfaderState::new(track_id, initial_assign, self.ramp_config.shape);
        self.tracks.insert(track_id, state);
        self.push_event(
            CrossfaderAuditEventKind::TrackRegistered,
            Some(track_id),
            None,
            format!("初始指派={}", initial_assign.label_zh()),
        );
        Ok(())
    }

    pub fn unregister_track(
        &mut self,
        track_id: TrackId,
    ) -> Result<CrossfaderBusAssign, CrossfaderSpecError> {
        let removed = self
            .tracks
            .remove(&track_id)
            .ok_or(CrossfaderSpecError::TrackNotFound { track_id })?;
        self.push_event(
            CrossfaderAuditEventKind::TrackUnregistered,
            Some(track_id),
            None,
            format!("移除前指派={}", removed.current_assign.label_zh()),
        );
        Ok(removed.current_assign)
    }

    pub fn track_state(&self, track_id: TrackId) -> Option<&TrackCrossfaderState> {
        self.tracks.get(&track_id)
    }

    pub fn track_ids(&self) -> Vec<TrackId> {
        self.tracks.keys().copied().collect()
    }

    pub fn scene_ids(&self) -> Vec<SceneId> {
        self.scenes.keys().copied().collect()
    }

    pub fn scene_snapshot(&self, scene_id: SceneId) -> Option<&SceneCrossfaderSnapshot> {
        self.scenes.get(&scene_id)
    }

    pub fn set_track_locked(
        &mut self,
        track_id: TrackId,
        locked: bool,
    ) -> Result<(), CrossfaderSpecError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(CrossfaderSpecError::TrackNotFound { track_id })?;
        track.locked = locked;
        self.push_event(
            CrossfaderAuditEventKind::TrackLockedChanged,
            Some(track_id),
            None,
            if locked {
                "已锁定".to_string()
            } else {
                "已解锁".to_string()
            },
        );
        Ok(())
    }

    pub fn assign_track(
        &mut self,
        track_id: TrackId,
        target: CrossfaderBusAssign,
    ) -> Result<AssignTransitionPhase, CrossfaderSpecError> {
        let ramp_frames = self.ramp_config.ramp_frames();
        let shape = self.ramp_config.shape;
        let gains = self.current_gains();
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(CrossfaderSpecError::TrackNotFound { track_id })?;
        if track.locked {
            self.push_event(
                CrossfaderAuditEventKind::TrackSwitchBlockedLocked,
                Some(track_id),
                None,
                format!("目标指派={}", target.label_zh()),
            );
            return Err(CrossfaderSpecError::TrackLocked { track_id });
        }
        if track.target_assign == target && track.phase == AssignTransitionPhase::Stable {
            return Ok(AssignTransitionPhase::Stable);
        }
        let prev_effective = track.weights.apply_gains(&gains);
        track.previous_assign = track.current_assign;
        track.target_assign = target;
        track.phase = AssignTransitionPhase::Ramping;
        track.ramp_elapsed_frames = 0;
        track.ramp_total_frames = ramp_frames;
        track.ramp_shape = shape;
        track.weights = interpolate_bus_weights(track.previous_assign, target, 0.0, shape);
        let next_effective = track.weights.apply_gains(&gains);
        let delta = (next_effective - prev_effective).abs();
        track.last_step_delta = delta;
        if delta > self.max_step_delta {
            self.max_step_delta = delta;
        }
        self.total_switches += 1;
        let from_label = track.previous_assign.label_zh();
        self.push_event(
            CrossfaderAuditEventKind::TrackAssignedRamped,
            Some(track_id),
            None,
            format!(
                "{from_label} -> {}（斜坡={ramp_frames}帧）",
                target.label_zh()
            ),
        );
        Ok(AssignTransitionPhase::Ramping)
    }

    pub fn assign_track_immediate(
        &mut self,
        track_id: TrackId,
        target: CrossfaderBusAssign,
    ) -> Result<(), CrossfaderSpecError> {
        let gains = self.current_gains();
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(CrossfaderSpecError::TrackNotFound { track_id })?;
        if track.locked {
            return Err(CrossfaderSpecError::TrackLocked { track_id });
        }
        let prev_effective = track.weights.apply_gains(&gains);
        track.previous_assign = target;
        track.current_assign = target;
        track.target_assign = target;
        track.phase = AssignTransitionPhase::Stable;
        track.ramp_elapsed_frames = 0;
        track.ramp_total_frames = 0;
        track.weights = target.unit_weights();
        let next_effective = track.weights.apply_gains(&gains);
        let delta = (next_effective - prev_effective).abs();
        track.last_step_delta = delta;
        if delta > self.max_step_delta {
            self.max_step_delta = delta;
        }
        track.switch_count += 1;
        self.total_switches += 1;
        self.push_event(
            CrossfaderAuditEventKind::TrackAssignedImmediate,
            Some(track_id),
            None,
            format!("立即切换至 {}", target.label_zh()),
        );
        Ok(())
    }

    pub fn batch_assign_tracks(
        &mut self,
        updates: &[(TrackId, CrossfaderBusAssign)],
    ) -> Result<usize, CrossfaderSpecError> {
        let mut seen = BTreeSet::new();
        for (track_id, _) in updates {
            let track = self
                .tracks
                .get(track_id)
                .ok_or(CrossfaderSpecError::TrackNotFound {
                    track_id: *track_id,
                })?;
            if track.locked {
                return Err(CrossfaderSpecError::TrackLocked {
                    track_id: *track_id,
                });
            }
            seen.insert(*track_id);
        }
        for (track_id, target) in updates {
            let _ = self.assign_track(*track_id, *target)?;
        }
        Ok(seen.len())
    }

    pub fn set_position(&mut self, value: f64) -> f64 {
        let (sanitized, modified) = sanitize_unit(value);
        if modified && !value.is_finite() {
            self.sanitized_non_finite_count += 1;
            self.push_event(
                CrossfaderAuditEventKind::NonFiniteSanitized,
                None,
                None,
                "推子位置非有限值已复位至中点".to_string(),
            );
        }
        let prev_gains = self.current_gains();
        self.position = sanitized;
        self.position_ramp_target = None;
        self.position_ramp_elapsed = 0;
        self.position_ramp_total = 0;
        let next_gains = self.current_gains();
        let delta_a = (next_gains.gain_a - prev_gains.gain_a).abs();
        let delta_b = (next_gains.gain_b - prev_gains.gain_b).abs();
        let step_delta = delta_a.max(delta_b);
        if step_delta > self.max_step_delta {
            self.max_step_delta = step_delta;
        }
        self.push_event(
            CrossfaderAuditEventKind::PositionChanged,
            None,
            None,
            format!("位置={sanitized:.4}"),
        );
        sanitized
    }

    pub fn set_position_strict(&mut self, value: f64) -> Result<f64, CrossfaderSpecError> {
        if !value.is_finite() {
            return Err(CrossfaderSpecError::InvalidPosition { value });
        }
        Ok(self.set_position(value))
    }

    pub fn nudge_position(&mut self, delta: f64) -> f64 {
        if !delta.is_finite() {
            self.sanitized_non_finite_count += 1;
            self.push_event(
                CrossfaderAuditEventKind::NonFiniteSanitized,
                None,
                None,
                "推子偏移量非有限值已忽略".to_string(),
            );
            return self.position;
        }
        self.set_position(self.position + delta)
    }

    pub fn center_position(&mut self) -> f64 {
        self.set_position(CENTER_POSITION)
    }

    pub fn move_position_smooth(
        &mut self,
        target: f64,
        duration_ms: f64,
    ) -> Result<(), CrossfaderSpecError> {
        if !target.is_finite() {
            return Err(CrossfaderSpecError::InvalidPosition { value: target });
        }
        if !duration_ms.is_finite() || duration_ms < MIN_RAMP_MS || duration_ms > MAX_RAMP_MS * 10.0
        {
            return Err(CrossfaderSpecError::InvalidRampMs {
                value: duration_ms,
                min: MIN_RAMP_MS,
                max: MAX_RAMP_MS * 10.0,
            });
        }
        let (clamped, _) = sanitize_unit(target);
        if (clamped - self.position).abs() <= EPSILON {
            self.position_ramp_target = None;
            self.position_ramp_elapsed = 0;
            self.position_ramp_total = 0;
            return Ok(());
        }
        let frames = (duration_ms * f64::from(self.ramp_config.sample_rate_hz) / 1000.0)
            .round()
            .max(1.0) as usize;
        self.position_ramp_start = self.position;
        self.position_ramp_target = Some(clamped);
        self.position_ramp_elapsed = 0;
        self.position_ramp_total = frames;
        self.push_event(
            CrossfaderAuditEventKind::PositionFadeStarted,
            None,
            None,
            format!("目标={clamped:.4}，帧数={frames}"),
        );
        Ok(())
    }

    pub fn set_curve_config(
        &mut self,
        config: CrossfaderCurveConfig,
    ) -> Result<(), CrossfaderSpecError> {
        config.validate()?;
        self.curve = config;
        self.push_event(
            CrossfaderAuditEventKind::CurveUpdated,
            None,
            None,
            format!(
                "曲线={}，死区={:.3}，极性={}",
                config.law.label_zh(),
                config.dead_zone_half,
                config.polarity.label_zh()
            ),
        );
        Ok(())
    }

    pub fn set_curve_law(&mut self, law: CrossfaderCurveLaw) {
        self.curve.law = law;
        self.curve.curve_shaping = law.default_shaping();
        self.push_event(
            CrossfaderAuditEventKind::CurveUpdated,
            None,
            None,
            format!("切换曲线律为 {}", law.label_zh()),
        );
    }

    pub fn set_dead_zone_half(&mut self, half: f64) -> Result<(), CrossfaderSpecError> {
        let mut next = self.curve;
        next.dead_zone_half = half;
        next.validate()?;
        self.curve = next;
        self.push_event(
            CrossfaderAuditEventKind::CurveUpdated,
            None,
            None,
            format!("中心死区半宽={half:.4}"),
        );
        Ok(())
    }

    pub fn set_polarity(&mut self, polarity: CrossfaderPolarity) {
        self.curve.polarity = polarity;
        self.push_event(
            CrossfaderAuditEventKind::PolarityToggled,
            None,
            None,
            format!("极性={}", polarity.label_zh()),
        );
    }

    pub fn toggle_polarity(&mut self) -> CrossfaderPolarity {
        let next = self.curve.polarity.toggled();
        self.set_polarity(next);
        next
    }

    pub fn set_ramp_config(
        &mut self,
        config: HotSwitchRampConfig,
    ) -> Result<(), CrossfaderSpecError> {
        config.validate()?;
        self.ramp_config = config;
        self.push_event(
            CrossfaderAuditEventKind::RampConfigUpdated,
            None,
            None,
            format!(
                "斜坡={:.2}ms，采样率={}Hz，形状={}",
                config.ramp_ms,
                config.sample_rate_hz,
                config.shape.label_zh()
            ),
        );
        Ok(())
    }

    pub fn set_default_restore_policy(&mut self, policy: SceneCrossfaderRestorePolicy) {
        self.default_restore_policy = policy;
    }

    pub fn advance_frames(&mut self, frames: usize) {
        if frames == 0 {
            return;
        }
        self.frame_cursor = self.frame_cursor.saturating_add(frames as u64);

        if let Some(target) = self.position_ramp_target {
            self.position_ramp_elapsed = self.position_ramp_elapsed.saturating_add(frames);
            if self.position_ramp_elapsed >= self.position_ramp_total {
                self.position = target;
                self.position_ramp_target = None;
                self.position_ramp_elapsed = 0;
                self.position_ramp_total = 0;
                self.push_event(
                    CrossfaderAuditEventKind::PositionFadeCompleted,
                    None,
                    None,
                    format!("已到达位置 {target:.4}"),
                );
            } else {
                let raw_t = self.position_ramp_elapsed as f64 / self.position_ramp_total as f64;
                let eased = evaluate_ramp_fraction(raw_t, self.ramp_config.shape);
                self.position =
                    self.position_ramp_start + (target - self.position_ramp_start) * eased;
            }
        }

        let gains = self.current_gains();
        let mut completed_tracks = Vec::new();
        for (track_id, track) in &mut self.tracks {
            if track.phase != AssignTransitionPhase::Ramping {
                continue;
            }
            let prev_effective = track.weights.apply_gains(&gains);
            track.ramp_elapsed_frames = track.ramp_elapsed_frames.saturating_add(frames);
            if track.ramp_elapsed_frames >= track.ramp_total_frames {
                track.current_assign = track.target_assign;
                track.previous_assign = track.target_assign;
                track.phase = AssignTransitionPhase::Stable;
                track.ramp_elapsed_frames = 0;
                track.ramp_total_frames = 0;
                track.weights = track.target_assign.unit_weights();
                track.switch_count += 1;
                completed_tracks.push((*track_id, track.current_assign));
            } else {
                let raw_t = track.ramp_elapsed_frames as f64 / track.ramp_total_frames as f64;
                track.weights = interpolate_bus_weights(
                    track.previous_assign,
                    track.target_assign,
                    raw_t,
                    track.ramp_shape,
                );
            }
            let next_effective = track.weights.apply_gains(&gains);
            let delta = (next_effective - prev_effective).abs();
            track.last_step_delta = delta;
            if delta > self.max_step_delta {
                self.max_step_delta = delta;
            }
        }

        for (track_id, assigned) in completed_tracks {
            self.push_event(
                CrossfaderAuditEventKind::SwitchCompleted,
                Some(track_id),
                None,
                format!("已稳定在 {}", assigned.label_zh()),
            );
        }
    }

    pub fn current_gains(&self) -> CrossfaderGains {
        evaluate_curve_law(self.position, &self.curve)
    }

    pub fn evaluate_gains_at(&self, position: f64) -> CrossfaderGains {
        evaluate_curve_law(position, &self.curve)
    }

    pub fn track_effective_gain(&self, track_id: TrackId) -> Result<f64, CrossfaderSpecError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(CrossfaderSpecError::TrackNotFound { track_id })?;
        let gains = self.current_gains();
        Ok(track.weights.apply_gains(&gains))
    }

    pub fn track_bus_gains(
        &self,
        track_id: TrackId,
    ) -> Result<(f64, f64, f64), CrossfaderSpecError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(CrossfaderSpecError::TrackNotFound { track_id })?;
        let gains = self.current_gains();
        Ok(track.weights.component_gains(&gains))
    }

    pub fn sample_curve_table(
        &self,
        points: usize,
    ) -> Result<Vec<CrossfaderGains>, CrossfaderSpecError> {
        if points < 2 {
            return Err(CrossfaderSpecError::InvalidTablePoints { points });
        }
        let mut table = Vec::with_capacity(points);
        let denom = (points - 1) as f64;
        for idx in 0..points {
            let pos = idx as f64 / denom;
            table.push(evaluate_curve_law(pos, &self.curve));
        }
        Ok(table)
    }

    pub fn capture_scene(
        &mut self,
        scene_id: SceneId,
        name: &str,
        policy_override: Option<SceneCrossfaderRestorePolicy>,
    ) -> Result<SceneCrossfaderSnapshot, CrossfaderSpecError> {
        if self.scenes.contains_key(&scene_id) {
            return Err(CrossfaderSpecError::SceneAlreadyExists { scene_id });
        }
        if self.scenes.len() >= MAX_SCENES {
            return Err(CrossfaderSpecError::SceneLimitReached { max: MAX_SCENES });
        }
        let valid_name = validate_scene_name(name)?;
        let assignments = self
            .tracks
            .iter()
            .map(|(id, state)| (*id, state.target_assign))
            .collect();
        let snapshot = SceneCrossfaderSnapshot {
            scene_id,
            name: valid_name,
            position: self.position,
            curve: self.curve,
            assignments,
            policy_override,
            revision: 1,
        };
        self.scenes.insert(scene_id, snapshot.clone());
        self.active_scene = Some(scene_id);
        self.push_event(
            CrossfaderAuditEventKind::SceneCaptured,
            None,
            Some(scene_id),
            format!("捕获轨道数={}", snapshot.assignments.len()),
        );
        Ok(snapshot)
    }

    pub fn update_scene_snapshot(
        &mut self,
        scene_id: SceneId,
    ) -> Result<SceneCrossfaderSnapshot, CrossfaderSpecError> {
        let assignments = self
            .tracks
            .iter()
            .map(|(id, state)| (*id, state.target_assign))
            .collect();
        let scene = self
            .scenes
            .get_mut(&scene_id)
            .ok_or(CrossfaderSpecError::SceneNotFound { scene_id })?;
        scene.position = self.position;
        scene.curve = self.curve;
        scene.assignments = assignments;
        scene.revision = scene.revision.saturating_add(1);
        let cloned = scene.clone();
        self.push_event(
            CrossfaderAuditEventKind::SceneUpdated,
            None,
            Some(scene_id),
            format!("修订号={}", cloned.revision),
        );
        Ok(cloned)
    }

    pub fn delete_scene(
        &mut self,
        scene_id: SceneId,
    ) -> Result<SceneCrossfaderSnapshot, CrossfaderSpecError> {
        let removed = self
            .scenes
            .remove(&scene_id)
            .ok_or(CrossfaderSpecError::SceneNotFound { scene_id })?;
        if self.active_scene == Some(scene_id) {
            self.active_scene = None;
        }
        self.push_event(
            CrossfaderAuditEventKind::SceneDeleted,
            None,
            Some(scene_id),
            format!("已删除快照 {}", removed.name),
        );
        Ok(removed)
    }

    pub fn recall_scene(
        &mut self,
        scene_id: SceneId,
        explicit_policy: Option<SceneCrossfaderRestorePolicy>,
    ) -> Result<SceneRecallSummary, CrossfaderSpecError> {
        let snapshot = self
            .scenes
            .get(&scene_id)
            .ok_or(CrossfaderSpecError::SceneNotFound { scene_id })?
            .clone();
        let policy = explicit_policy
            .or(snapshot.policy_override)
            .unwrap_or(self.default_restore_policy);

        let mut updated_track_count = 0usize;
        let mut skipped_locked_count = 0usize;
        let mut missing_track_count = 0usize;
        let mut curve_restored = false;
        let mut position_updated = false;
        let mut fade_started = false;

        match policy {
            SceneCrossfaderRestorePolicy::PreserveLive => {}
            SceneCrossfaderRestorePolicy::RestoreAssignmentsOnly => {
                let (u, s, m) = self.apply_scene_assignments(&snapshot.assignments);
                updated_track_count = u;
                skipped_locked_count = s;
                missing_track_count = m;
            }
            SceneCrossfaderRestorePolicy::RestoreAssignmentsAndCurve => {
                self.curve = snapshot.curve;
                curve_restored = true;
                let (u, s, m) = self.apply_scene_assignments(&snapshot.assignments);
                updated_track_count = u;
                skipped_locked_count = s;
                missing_track_count = m;
            }
            SceneCrossfaderRestorePolicy::RestoreFullSnapshot => {
                self.curve = snapshot.curve;
                curve_restored = true;
                self.set_position(snapshot.position);
                position_updated = true;
                let (u, s, m) = self.apply_scene_assignments(&snapshot.assignments);
                updated_track_count = u;
                skipped_locked_count = s;
                missing_track_count = m;
            }
            SceneCrossfaderRestorePolicy::FadeToSnapshotPosition => {
                self.curve = snapshot.curve;
                curve_restored = true;
                let (u, s, m) = self.apply_scene_assignments(&snapshot.assignments);
                updated_track_count = u;
                skipped_locked_count = s;
                missing_track_count = m;
                let fade_ms = self.ramp_config.ramp_ms.max(MIN_RAMP_MS);
                if self
                    .move_position_smooth(snapshot.position, fade_ms)
                    .is_ok()
                {
                    fade_started = self.is_position_fading();
                    position_updated = true;
                }
            }
        }

        self.active_scene = Some(scene_id);
        self.total_scene_recalls += 1;
        self.push_event(
            CrossfaderAuditEventKind::SceneRecalled,
            None,
            Some(scene_id),
            format!(
                "策略={}，更新={updated_track_count}，跳过锁定={skipped_locked_count}，缺失={missing_track_count}",
                policy.label_zh()
            ),
        );
        Ok(SceneRecallSummary {
            scene_id,
            applied_policy: policy,
            updated_track_count,
            skipped_locked_count,
            missing_track_count,
            curve_restored,
            position_updated,
            fade_started,
        })
    }

    fn apply_scene_assignments(
        &mut self,
        assignments: &BTreeMap<TrackId, CrossfaderBusAssign>,
    ) -> (usize, usize, usize) {
        let mut updated = 0usize;
        let mut skipped_locked = 0usize;
        let mut missing = 0usize;
        for (track_id, target) in assignments {
            match self.tracks.get(track_id) {
                None => {
                    missing += 1;
                }
                Some(state) if state.locked => {
                    skipped_locked += 1;
                }
                Some(state) => {
                    let already_there = state.target_assign == *target
                        && state.phase == AssignTransitionPhase::Stable;
                    if !already_there && self.assign_track(*track_id, *target).is_ok() {
                        updated += 1;
                    }
                }
            }
        }
        (updated, skipped_locked, missing)
    }

    pub fn validate_invariants(&self) -> Result<(), CrossfaderSpecError> {
        self.curve.validate()?;
        self.ramp_config.validate()?;
        if !self.position.is_finite() || self.position < 0.0 || self.position > 1.0 {
            return Err(CrossfaderSpecError::InvariantViolation {
                detail: format!("推子位置越界：{}", self.position),
            });
        }
        if self.tracks.len() > MAX_TRACKS {
            return Err(CrossfaderSpecError::InvariantViolation {
                detail: format!("轨道数量超出上限：{}", self.tracks.len()),
            });
        }
        if self.scenes.len() > MAX_SCENES {
            return Err(CrossfaderSpecError::InvariantViolation {
                detail: format!("场景数量超出上限：{}", self.scenes.len()),
            });
        }
        if let Some(active) = self.active_scene
            && !self.scenes.contains_key(&active)
        {
            return Err(CrossfaderSpecError::InvariantViolation {
                detail: format!("当前激活场景 {active} 不存在"),
            });
        }
        let gains = self.current_gains();
        if !gains.is_finite() {
            return Err(CrossfaderSpecError::InvariantViolation {
                detail: "当前交叉推子增益包含非有限数值".to_string(),
            });
        }
        for (track_id, state) in &self.tracks {
            if !state.weights.is_finite() {
                return Err(CrossfaderSpecError::InvariantViolation {
                    detail: format!("{track_id} 权重包含非有限数值"),
                });
            }
            if state.phase == AssignTransitionPhase::Stable
                && state.current_assign != state.target_assign
            {
                return Err(CrossfaderSpecError::InvariantViolation {
                    detail: format!("{track_id} 稳定态当前指派与目标指派不一致"),
                });
            }
            if state.phase == AssignTransitionPhase::Ramping && state.ramp_total_frames == 0 {
                return Err(CrossfaderSpecError::InvariantViolation {
                    detail: format!("{track_id} 斜坡态总帧数为 0"),
                });
            }
        }
        Ok(())
    }

    pub fn telemetry(&self) -> CrossfaderTelemetry {
        let mut group_a_count = 0usize;
        let mut group_b_count = 0usize;
        let mut thru_count = 0usize;
        let mut locked_count = 0usize;
        let mut ramping_count = 0usize;
        for state in self.tracks.values() {
            match state.target_assign {
                CrossfaderBusAssign::GroupA => group_a_count += 1,
                CrossfaderBusAssign::GroupB => group_b_count += 1,
                CrossfaderBusAssign::Thru => thru_count += 1,
            }
            if state.locked {
                locked_count += 1;
            }
            if state.is_ramping() {
                ramping_count += 1;
            }
        }
        let gains = self.current_gains();
        CrossfaderTelemetry {
            total_tracks: self.tracks.len(),
            group_a_count,
            group_b_count,
            thru_count,
            locked_count,
            ramping_count,
            scene_count: self.scenes.len(),
            active_scene: self.active_scene,
            raw_position: self.position,
            effective_position: gains.effective_position,
            in_dead_zone: gains.in_dead_zone,
            gain_a: gains.gain_a,
            gain_b: gains.gain_b,
            thru_gain: gains.thru_gain,
            power_sum: gains.power_sum(),
            amplitude_sum: gains.amplitude_sum(),
            total_switches: self.total_switches,
            total_scene_recalls: self.total_scene_recalls,
            total_frames_advanced: self.frame_cursor,
            sanitized_non_finite_count: self.sanitized_non_finite_count,
            max_step_delta: self.max_step_delta,
        }
    }

    pub fn audit_events(&self) -> &VecDeque<CrossfaderAuditEvent> {
        &self.audit_log
    }

    pub fn clear_audit_events(&mut self) {
        self.audit_log.clear();
    }

    pub fn export_state_text(&self) -> String {
        let mut out = String::new();
        let t = self.telemetry();
        out.push_str(&format!("版本={SPEC_VERSION}\n"));
        out.push_str(&format!("推子位置={:.6}\n", t.raw_position));
        out.push_str(&format!("曲线律={}\n", self.curve.law.label_zh()));
        out.push_str(&format!("死区半宽={:.6}\n", self.curve.dead_zone_half));
        out.push_str(&format!("极性={}\n", self.curve.polarity.label_zh()));
        out.push_str(&format!("斜坡时长毫秒={:.3}\n", self.ramp_config.ramp_ms));
        out.push_str(&format!("采样率={}\n", self.ramp_config.sample_rate_hz));
        out.push_str(&format!("轨道总数={}\n", t.total_tracks));
        for (id, state) in &self.tracks {
            out.push_str(&format!(
                "轨道:{}={}锁定={}相位={:?}\n",
                id.get(),
                state.target_assign.label_zh(),
                if state.locked { 1 } else { 0 },
                state.phase
            ));
        }
        out.push_str(&format!("场景总数={}\n", t.scene_count));
        for (id, scene) in &self.scenes {
            out.push_str(&format!(
                "场景:{}={}位置={:.6}修订={}\n",
                id.get(),
                scene.name,
                scene.position,
                scene.revision
            ));
        }
        out
    }

    fn push_event(
        &mut self,
        kind: CrossfaderAuditEventKind,
        track_id: Option<TrackId>,
        scene_id: Option<SceneId>,
        detail_zh: String,
    ) {
        let seq = self.next_event_seq;
        self.next_event_seq = self.next_event_seq.saturating_add(1);
        if self.audit_log.len() >= MAX_AUDIT_EVENTS {
            self.audit_log.pop_front();
        }
        self.audit_log.push_back(CrossfaderAuditEvent {
            seq,
            frame_cursor: self.frame_cursor,
            kind,
            track_id,
            scene_id,
            detail_zh,
        });
    }
}
