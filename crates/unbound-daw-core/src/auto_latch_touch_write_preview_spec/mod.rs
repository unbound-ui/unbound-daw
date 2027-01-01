use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_AUTO_MATCH_TIME_MS: u32 = 60_000;
const EPSILON_VALUE: f64 = 1e-12;

#[derive(Debug, Clone, PartialEq)]
pub enum AutomationSpecError {
    EmptyParameterId,
    InvalidValueRange { min: f64, max: f64 },
    NonFiniteValue,
    OutOfRangeValue { value: f64, min: f64, max: f64 },
    InvalidTickOrder { current: u64, next: u64 },
    InvalidSelectionRange { start_tick: u64, end_tick: u64 },
    InvalidAutoMatchTime { ms: u32 },
    InvalidThinningTolerance,
    InvalidTempoBpm,
    InvalidPpq,
    ParameterNotRegistered(String),
    DuplicateParameter(String),
    PreviewNotActive,
    PreviewBufferEmpty,
    TransportNotRunning,
    TrimModeRequired,
    TrimBufferEmpty,
    RollbackMismatch,
}

impl fmt::Display for AutomationSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyParameterId => write!(f, "参数标识不能为空"),
            Self::InvalidValueRange { min, max } => {
                write!(
                    f,
                    "参数值范围无效：下限 {min} 必须小于上限 {max} 且均为有限数值"
                )
            }
            Self::NonFiniteValue => write!(f, "自动化参数值必须为有限数值"),
            Self::OutOfRangeValue { value, min, max } => {
                write!(f, "参数值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidTickOrder { current, next } => {
                write!(f, "时间刻度不能倒退：当前 {current}，收到 {next}")
            }
            Self::InvalidSelectionRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "选区起止刻度无效：结束刻度 {end_tick} 必须大于起始刻度 {start_tick}"
            ),
            Self::InvalidAutoMatchTime { ms } => {
                write!(f, "自动回归时间 {ms} 毫秒超出上限，不得超过六万毫秒")
            }
            Self::InvalidThinningTolerance => write!(f, "断点精简容差必须为非负有限数值"),
            Self::InvalidTempoBpm => write!(f, "速度配置必须为大于零的有限数值"),
            Self::InvalidPpq => write!(f, "每拍脉冲数必须大于零"),
            Self::ParameterNotRegistered(id) => write!(f, "未找到已注册的自动化参数轨道：{id}"),
            Self::DuplicateParameter(id) => write!(f, "自动化参数轨道重复注册：{id}"),
            Self::PreviewNotActive => write!(f, "当前未处于试听沙盒激活状态，无法执行批量落盘"),
            Self::PreviewBufferEmpty => write!(f, "试听沙盒中尚无已捕获的参数快照"),
            Self::TransportNotRunning => write!(f, "传输未处于播放运行状态，无法推进自动化写入"),
            Self::TrimModeRequired => write!(f, "当前轨道未处于相对微调模式"),
            Self::TrimBufferEmpty => write!(f, "相对微调缓冲为空，无需执行合并落盘"),
            Self::RollbackMismatch => write!(f, "回滚事务对应的参数标识与目标轨道不匹配"),
        }
    }
}

impl std::error::Error for AutomationSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationMode {
    Off,
    Read,
    Touch,
    Latch,
    Write,
    TrimTouch,
    TrimLatch,
}

impl AutomationMode {
    pub fn is_write_capable(self) -> bool {
        matches!(
            self,
            Self::Touch | Self::Latch | Self::Write | Self::TrimTouch | Self::TrimLatch
        )
    }

    pub fn is_trim(self) -> bool {
        matches!(self, Self::TrimTouch | Self::TrimLatch)
    }

    pub fn reads_envelope(self) -> bool {
        !matches!(self, Self::Off)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Read => "读取",
            Self::Touch => "触碰写入",
            Self::Latch => "锁存写入",
            Self::Write => "全时覆写",
            Self::TrimTouch => "微调触碰",
            Self::TrimLatch => "微调锁存",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlideCurveKind {
    Linear,
    Smoothstep,
    EaseOutCubic,
}

impl GlideCurveKind {
    pub fn interpolate(self, progress: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::Smoothstep => t * t * (3.0 - 2.0 * t),
            Self::EaseOutCubic => {
                let inv = 1.0 - t;
                1.0 - inv * inv * inv
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteDowngradePolicy {
    ToTouch,
    ToLatch,
    ToRead,
    KeepWrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimUnit {
    NormalizedDelta,
    DecibelDelta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationWritePhase {
    Idle,
    Armed,
    Writing,
    Latched,
    GlidingBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewSandboxState {
    Inactive,
    Capturing,
    Suspended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PunchTarget {
    PunchToSelection { start_tick: u64, end_tick: u64 },
    PunchToEnd { from_tick: u64 },
    PunchToAll,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BreakpointThinningConfig {
    pub min_tick_gap: u64,
    pub value_epsilon: f64,
    pub collinear_epsilon: f64,
}

impl Default for BreakpointThinningConfig {
    fn default() -> Self {
        Self {
            min_tick_gap: 24,
            value_epsilon: 0.002,
            collinear_epsilon: 0.001,
        }
    }
}

impl BreakpointThinningConfig {
    pub fn validate(&self) -> Result<(), AutomationSpecError> {
        if !self.value_epsilon.is_finite()
            || self.value_epsilon < 0.0
            || !self.collinear_epsilon.is_finite()
            || self.collinear_epsilon < 0.0
        {
            return Err(AutomationSpecError::InvalidThinningTolerance);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationEngineConfig {
    pub ppq: u32,
    pub tempo_bpm: f64,
    pub auto_match_time_ms: u32,
    pub glide_curve: GlideCurveKind,
    pub write_downgrade_policy: WriteDowngradePolicy,
    pub thinning: BreakpointThinningConfig,
    pub exit_preview_after_punch: bool,
}

impl Default for AutomationEngineConfig {
    fn default() -> Self {
        Self {
            ppq: 960,
            tempo_bpm: 120.0,
            auto_match_time_ms: 350,
            glide_curve: GlideCurveKind::Smoothstep,
            write_downgrade_policy: WriteDowngradePolicy::ToTouch,
            thinning: BreakpointThinningConfig::default(),
            exit_preview_after_punch: true,
        }
    }
}

impl AutomationEngineConfig {
    pub fn validate(&self) -> Result<(), AutomationSpecError> {
        if self.ppq == 0 {
            return Err(AutomationSpecError::InvalidPpq);
        }
        if !self.tempo_bpm.is_finite() || self.tempo_bpm <= 0.0 {
            return Err(AutomationSpecError::InvalidTempoBpm);
        }
        if self.auto_match_time_ms > MAX_AUTO_MATCH_TIME_MS {
            return Err(AutomationSpecError::InvalidAutoMatchTime {
                ms: self.auto_match_time_ms,
            });
        }
        self.thinning.validate()
    }

    pub fn ms_to_ticks(&self, ms: u32) -> u64 {
        if ms == 0 {
            return 0;
        }
        let ticks_per_sec = (self.tempo_bpm / 60.0) * f64::from(self.ppq);
        let raw = (f64::from(ms) * ticks_per_sec / 1000.0).round();
        if raw < 1.0 { 1 } else { raw as u64 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationEnvelope {
    points: BTreeMap<u64, f64>,
    default_value: f64,
    min_value: f64,
    max_value: f64,
}

impl AutomationEnvelope {
    pub fn new(
        default_value: f64,
        min_value: f64,
        max_value: f64,
    ) -> Result<Self, AutomationSpecError> {
        if !min_value.is_finite() || !max_value.is_finite() || min_value >= max_value {
            return Err(AutomationSpecError::InvalidValueRange {
                min: min_value,
                max: max_value,
            });
        }
        if !default_value.is_finite() {
            return Err(AutomationSpecError::NonFiniteValue);
        }
        if default_value < min_value || default_value > max_value {
            return Err(AutomationSpecError::OutOfRangeValue {
                value: default_value,
                min: min_value,
                max: max_value,
            });
        }
        Ok(Self {
            points: BTreeMap::new(),
            default_value,
            min_value,
            max_value,
        })
    }

    pub fn default_value(&self) -> f64 {
        self.default_value
    }

    pub fn min_value(&self) -> f64 {
        self.min_value
    }

    pub fn max_value(&self) -> f64 {
        self.max_value
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn points_map(&self) -> &BTreeMap<u64, f64> {
        &self.points
    }

    pub fn points_vec(&self) -> Vec<AutomationPoint> {
        self.points
            .iter()
            .map(|(&tick, &value)| AutomationPoint { tick, value })
            .collect()
    }

    pub fn clamp_value(&self, value: f64) -> Result<f64, AutomationSpecError> {
        if !value.is_finite() {
            return Err(AutomationSpecError::NonFiniteValue);
        }
        Ok(value.clamp(self.min_value, self.max_value))
    }

    pub fn set_point(&mut self, tick: u64, value: f64) -> Result<f64, AutomationSpecError> {
        let clamped = self.clamp_value(value)?;
        self.points.insert(tick, clamped);
        Ok(clamped)
    }

    pub fn remove_range(&mut self, start_tick: u64, end_tick: u64) {
        if start_tick > end_tick {
            return;
        }
        let keys: Vec<u64> = self
            .points
            .range(start_tick..=end_tick)
            .map(|(&tick, _)| tick)
            .collect();
        for key in keys {
            self.points.remove(&key);
        }
    }

    pub fn remove_from(&mut self, from_tick: u64) {
        let keys: Vec<u64> = self
            .points
            .range(from_tick..)
            .map(|(&tick, _)| tick)
            .collect();
        for key in keys {
            self.points.remove(&key);
        }
    }

    pub fn evaluate(&self, tick: u64) -> f64 {
        if self.points.is_empty() {
            return self.default_value;
        }
        if let Some(&exact) = self.points.get(&tick) {
            return exact;
        }
        let prev = self.points.range(..tick).next_back();
        let next = self.points.range(tick..).next();
        match (prev, next) {
            (Some((&t0, &v0)), Some((&t1, &v1))) => {
                if t1 == t0 {
                    v1
                } else {
                    let ratio = (tick - t0) as f64 / (t1 - t0) as f64;
                    v0 + (v1 - v0) * ratio
                }
            }
            (Some((_, &v0)), None) => v0,
            (None, Some((_, &v1))) => v1,
            (None, None) => self.default_value,
        }
    }

    pub fn thin_breakpoints(
        &mut self,
        cfg: &BreakpointThinningConfig,
    ) -> Result<usize, AutomationSpecError> {
        cfg.validate()?;
        if self.points.len() <= 2 {
            return Ok(0);
        }
        let raw = self.points_vec();
        let original_len = raw.len();
        let mut kept: Vec<AutomationPoint> = Vec::with_capacity(original_len);
        kept.push(raw[0]);

        for idx in 1..(original_len - 1) {
            let curr = raw[idx];
            let prev = kept[kept.len() - 1];
            let next = raw[idx + 1];

            let close_in_time = curr.tick.saturating_sub(prev.tick) < cfg.min_tick_gap;
            let close_in_value = (curr.value - prev.value).abs() <= cfg.value_epsilon;
            if close_in_time && close_in_value {
                continue;
            }

            let span = next.tick.saturating_sub(prev.tick);
            if span > 0 {
                let ratio = curr.tick.saturating_sub(prev.tick) as f64 / span as f64;
                let interp = prev.value + (next.value - prev.value) * ratio;
                if (curr.value - interp).abs() <= cfg.collinear_epsilon {
                    continue;
                }
            }

            kept.push(curr);
        }

        kept.push(raw[original_len - 1]);
        let removed = original_len.saturating_sub(kept.len());
        self.points.clear();
        for pt in kept {
            self.points.insert(pt.tick, pt.value);
        }
        Ok(removed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlideReturnState {
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_value: f64,
    pub curve: GlideCurveKind,
}

impl GlideReturnState {
    pub fn sample(&self, tick: u64, target_value: f64) -> (f64, bool) {
        if tick >= self.end_tick || self.end_tick <= self.start_tick {
            return (target_value, true);
        }
        if tick <= self.start_tick {
            return (self.start_value, false);
        }
        let progress = (tick - self.start_tick) as f64 / (self.end_tick - self.start_tick) as f64;
        let eased = self.curve.interpolate(progress);
        let blended = self.start_value + (target_value - self.start_value) * eased;
        (blended, false)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimOffsetLayer {
    unit: TrimUnit,
    offsets: BTreeMap<u64, f64>,
    active_delta: f64,
}

impl TrimOffsetLayer {
    pub fn new(unit: TrimUnit) -> Self {
        Self {
            unit,
            offsets: BTreeMap::new(),
            active_delta: 0.0,
        }
    }

    pub fn unit(&self) -> TrimUnit {
        self.unit
    }

    pub fn active_delta(&self) -> f64 {
        self.active_delta
    }

    pub fn offsets_map(&self) -> &BTreeMap<u64, f64> {
        &self.offsets
    }

    pub fn is_empty(&self) -> bool {
        self.offsets.is_empty()
    }

    pub fn record_delta(&mut self, tick: u64, delta: f64) -> Result<(), AutomationSpecError> {
        if !delta.is_finite() {
            return Err(AutomationSpecError::NonFiniteValue);
        }
        self.active_delta = delta;
        self.offsets.insert(tick, delta);
        Ok(())
    }

    pub fn set_active_delta(&mut self, delta: f64) -> Result<(), AutomationSpecError> {
        if !delta.is_finite() {
            return Err(AutomationSpecError::NonFiniteValue);
        }
        self.active_delta = delta;
        Ok(())
    }

    pub fn evaluate_delta(&self, tick: u64) -> f64 {
        if self.offsets.is_empty() {
            return 0.0;
        }
        if let Some(&exact) = self.offsets.get(&tick) {
            return exact;
        }
        let prev = self.offsets.range(..tick).next_back();
        let next = self.offsets.range(tick..).next();
        match (prev, next) {
            (Some((&t0, &v0)), Some((&t1, &v1))) => {
                if t1 == t0 {
                    v1
                } else {
                    let ratio = (tick - t0) as f64 / (t1 - t0) as f64;
                    v0 + (v1 - v0) * ratio
                }
            }
            (Some((_, &v0)), None) => v0,
            (None, Some((_, &v1))) => v1,
            (None, None) => 0.0,
        }
    }

    pub fn apply_to_base(
        &self,
        base_value: f64,
        delta: f64,
        min_value: f64,
        max_value: f64,
    ) -> Result<f64, AutomationSpecError> {
        if !base_value.is_finite() || !delta.is_finite() {
            return Err(AutomationSpecError::NonFiniteValue);
        }
        let combined = match self.unit {
            TrimUnit::NormalizedDelta => base_value + delta,
            TrimUnit::DecibelDelta => {
                let linear_gain = 10.0_f64.powf(delta / 20.0);
                base_value * linear_gain
            }
        };
        if !combined.is_finite() {
            return Err(AutomationSpecError::NonFiniteValue);
        }
        Ok(combined.clamp(min_value, max_value))
    }

    pub fn clear(&mut self) {
        self.offsets.clear();
        self.active_delta = 0.0;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimCommitTransaction {
    pub parameter_id: String,
    pub unit: TrimUnit,
    pub affected_start_tick: u64,
    pub affected_end_tick: u64,
    pub merged_point_count: usize,
    pub thinned_point_count: usize,
    pub before_points: BTreeMap<u64, f64>,
    pub after_points: BTreeMap<u64, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewSnapshotEntry {
    pub parameter_id: String,
    pub captured_value: f64,
    pub captured_tick: u64,
    pub touched: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PunchCommitSummary {
    pub target: PunchTarget,
    pub affected_parameters: BTreeSet<String>,
    pub written_point_count: usize,
    pub thinned_point_count: usize,
    pub exited_preview: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLaneState {
    parameter_id: String,
    mode: AutomationMode,
    phase: AutomationWritePhase,
    envelope: AutomationEnvelope,
    trim_layer: TrimOffsetLayer,
    fader_touched: bool,
    current_manual_value: f64,
    latched_value: Option<f64>,
    glide: Option<GlideReturnState>,
    underlying_snapshot: Option<AutomationEnvelope>,
    last_written_tick: Option<u64>,
    downgrade_count: u64,
}

impl AutomationLaneState {
    pub fn parameter_id(&self) -> &str {
        &self.parameter_id
    }

    pub fn mode(&self) -> AutomationMode {
        self.mode
    }

    pub fn phase(&self) -> AutomationWritePhase {
        self.phase
    }

    pub fn envelope(&self) -> &AutomationEnvelope {
        &self.envelope
    }

    pub fn trim_layer(&self) -> &TrimOffsetLayer {
        &self.trim_layer
    }

    pub fn fader_touched(&self) -> bool {
        self.fader_touched
    }

    pub fn current_manual_value(&self) -> f64 {
        self.current_manual_value
    }

    pub fn latched_value(&self) -> Option<f64> {
        self.latched_value
    }

    pub fn glide(&self) -> Option<GlideReturnState> {
        self.glide
    }

    pub fn last_written_tick(&self) -> Option<u64> {
        self.last_written_tick
    }

    pub fn downgrade_count(&self) -> u64 {
        self.downgrade_count
    }

    fn effective_without_preview(&self, tick: u64) -> Result<f64, AutomationSpecError> {
        if !self.mode.reads_envelope() {
            return Ok(self.current_manual_value);
        }
        if self.mode.is_trim() {
            let base = self.envelope.evaluate(tick);
            let delta = match self.phase {
                AutomationWritePhase::Writing => self.trim_layer.active_delta(),
                AutomationWritePhase::Latched => self
                    .latched_value
                    .map_or(self.trim_layer.active_delta(), |v| v),
                AutomationWritePhase::GlidingBack => {
                    if let Some(glide) = self.glide {
                        glide.sample(tick, 0.0).0
                    } else {
                        self.trim_layer.evaluate_delta(tick)
                    }
                }
                AutomationWritePhase::Idle | AutomationWritePhase::Armed => {
                    self.trim_layer.evaluate_delta(tick)
                }
            };
            return self.trim_layer.apply_to_base(
                base,
                delta,
                self.envelope.min_value(),
                self.envelope.max_value(),
            );
        }
        match self.phase {
            AutomationWritePhase::Writing => Ok(self.current_manual_value),
            AutomationWritePhase::Latched => {
                Ok(self.latched_value.map_or(self.current_manual_value, |v| v))
            }
            AutomationWritePhase::GlidingBack => {
                if let Some(glide) = self.glide {
                    let target = self
                        .underlying_snapshot
                        .as_ref()
                        .map_or_else(|| self.envelope.evaluate(tick), |env| env.evaluate(tick));
                    Ok(glide.sample(tick, target).0)
                } else {
                    Ok(self.envelope.evaluate(tick))
                }
            }
            AutomationWritePhase::Idle | AutomationWritePhase::Armed => {
                Ok(self.envelope.evaluate(tick))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AutomationEvent {
    TransportStart {
        tick: u64,
    },
    TransportAdvance {
        tick: u64,
    },
    TransportStop {
        tick: u64,
    },
    TouchDown {
        parameter_id: String,
        tick: u64,
        value: f64,
    },
    FaderMove {
        parameter_id: String,
        tick: u64,
        value: f64,
    },
    TouchUp {
        parameter_id: String,
        tick: u64,
    },
    ReleaseLatch {
        parameter_id: String,
        tick: u64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneTransitionReport {
    pub parameter_id: String,
    pub previous_mode: AutomationMode,
    pub current_mode: AutomationMode,
    pub previous_phase: AutomationWritePhase,
    pub current_phase: AutomationWritePhase,
    pub effective_value: f64,
    pub wrote_to_envelope: bool,
    pub wrote_to_trim: bool,
    pub captured_in_preview: bool,
    pub downgraded_from_write: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationModeEngine {
    config: AutomationEngineConfig,
    transport_running: bool,
    playhead_tick: u64,
    preview_state: PreviewSandboxState,
    preview_buffer: BTreeMap<String, PreviewSnapshotEntry>,
    lanes: BTreeMap<String, AutomationLaneState>,
}

impl AutomationModeEngine {
    pub fn new(config: AutomationEngineConfig) -> Result<Self, AutomationSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            transport_running: false,
            playhead_tick: 0,
            preview_state: PreviewSandboxState::Inactive,
            preview_buffer: BTreeMap::new(),
            lanes: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> AutomationEngineConfig {
        self.config
    }

    pub fn transport_running(&self) -> bool {
        self.transport_running
    }

    pub fn playhead_tick(&self) -> u64 {
        self.playhead_tick
    }

    pub fn preview_state(&self) -> PreviewSandboxState {
        self.preview_state
    }

    pub fn preview_snapshot(&self, parameter_id: &str) -> Option<&PreviewSnapshotEntry> {
        self.preview_buffer.get(parameter_id)
    }

    pub fn register_lane(
        &mut self,
        parameter_id: impl Into<String>,
        mode: AutomationMode,
        trim_unit: TrimUnit,
        default_value: f64,
        min_value: f64,
        max_value: f64,
    ) -> Result<(), AutomationSpecError> {
        let id = parameter_id.into();
        if id.trim().is_empty() {
            return Err(AutomationSpecError::EmptyParameterId);
        }
        if self.lanes.contains_key(&id) {
            return Err(AutomationSpecError::DuplicateParameter(id));
        }
        let envelope = AutomationEnvelope::new(default_value, min_value, max_value)?;
        let phase = if self.transport_running && mode.is_write_capable() {
            AutomationWritePhase::Armed
        } else {
            AutomationWritePhase::Idle
        };
        let state = AutomationLaneState {
            parameter_id: id.clone(),
            mode,
            phase,
            envelope,
            trim_layer: TrimOffsetLayer::new(trim_unit),
            fader_touched: false,
            current_manual_value: default_value,
            latched_value: None,
            glide: None,
            underlying_snapshot: None,
            last_written_tick: None,
            downgrade_count: 0,
        };
        self.lanes.insert(id, state);
        Ok(())
    }

    pub fn set_lane_mode(
        &mut self,
        parameter_id: &str,
        mode: AutomationMode,
    ) -> Result<(), AutomationSpecError> {
        let running = self.transport_running;
        let lane = self.lane_mut(parameter_id)?;
        lane.mode = mode;
        lane.glide = None;
        lane.latched_value = None;
        lane.underlying_snapshot = None;
        lane.phase = if running && mode.is_write_capable() {
            AutomationWritePhase::Armed
        } else {
            AutomationWritePhase::Idle
        };
        Ok(())
    }

    pub fn set_base_point(
        &mut self,
        parameter_id: &str,
        tick: u64,
        value: f64,
    ) -> Result<f64, AutomationSpecError> {
        let lane = self.lane_mut(parameter_id)?;
        lane.envelope.set_point(tick, value)
    }

    pub fn lane(&self, parameter_id: &str) -> Result<&AutomationLaneState, AutomationSpecError> {
        self.lanes
            .get(parameter_id)
            .ok_or_else(|| AutomationSpecError::ParameterNotRegistered(parameter_id.to_string()))
    }

    fn lane_mut(
        &mut self,
        parameter_id: &str,
    ) -> Result<&mut AutomationLaneState, AutomationSpecError> {
        self.lanes
            .get_mut(parameter_id)
            .ok_or_else(|| AutomationSpecError::ParameterNotRegistered(parameter_id.to_string()))
    }

    pub fn effective_value(
        &self,
        parameter_id: &str,
        tick: u64,
    ) -> Result<f64, AutomationSpecError> {
        let lane = self.lane(parameter_id)?;
        if self.preview_state == PreviewSandboxState::Capturing
            && let Some(entry) = self.preview_buffer.get(parameter_id)
        {
            return Ok(entry.captured_value);
        }
        lane.effective_without_preview(tick)
    }

    pub fn enter_preview(
        &mut self,
        capture_current_values: bool,
    ) -> Result<usize, AutomationSpecError> {
        self.preview_state = PreviewSandboxState::Capturing;
        self.preview_buffer.clear();
        let tick = self.playhead_tick;
        if capture_current_values {
            for (id, lane) in &self.lanes {
                let value = lane.effective_without_preview(tick)?;
                self.preview_buffer.insert(
                    id.clone(),
                    PreviewSnapshotEntry {
                        parameter_id: id.clone(),
                        captured_value: value,
                        captured_tick: tick,
                        touched: false,
                    },
                );
            }
        }
        Ok(self.preview_buffer.len())
    }

    pub fn suspend_preview(&mut self) -> Result<(), AutomationSpecError> {
        if self.preview_state != PreviewSandboxState::Capturing {
            return Err(AutomationSpecError::PreviewNotActive);
        }
        self.preview_state = PreviewSandboxState::Suspended;
        Ok(())
    }

    pub fn resume_preview(&mut self) -> Result<(), AutomationSpecError> {
        if self.preview_state != PreviewSandboxState::Suspended {
            return Err(AutomationSpecError::PreviewNotActive);
        }
        self.preview_state = PreviewSandboxState::Capturing;
        Ok(())
    }

    pub fn discard_preview(&mut self) {
        self.preview_state = PreviewSandboxState::Inactive;
        self.preview_buffer.clear();
    }

    pub fn punch_preview(
        &mut self,
        target: PunchTarget,
        apply_thinning: bool,
    ) -> Result<PunchCommitSummary, AutomationSpecError> {
        if self.preview_state != PreviewSandboxState::Capturing {
            return Err(AutomationSpecError::PreviewNotActive);
        }
        if self.preview_buffer.is_empty() {
            return Err(AutomationSpecError::PreviewBufferEmpty);
        }
        if let PunchTarget::PunchToSelection {
            start_tick,
            end_tick,
        } = target
            && end_tick <= start_tick
        {
            return Err(AutomationSpecError::InvalidSelectionRange {
                start_tick,
                end_tick,
            });
        }

        let thinning = self.config.thinning;
        let entries: Vec<PreviewSnapshotEntry> = self.preview_buffer.values().cloned().collect();
        let mut affected_parameters = BTreeSet::new();
        let mut written_point_count = 0usize;
        let mut thinned_point_count = 0usize;

        for entry in entries {
            let lane = self.lane_mut(&entry.parameter_id)?;
            let val = lane.envelope.clamp_value(entry.captured_value)?;
            match target {
                PunchTarget::PunchToSelection {
                    start_tick,
                    end_tick,
                } => {
                    let before_val = lane.envelope.evaluate(start_tick);
                    let after_val = lane.envelope.evaluate(end_tick);
                    let had_after = lane
                        .envelope
                        .points_map()
                        .range((end_tick + 1)..)
                        .next()
                        .is_some();

                    lane.envelope.remove_range(start_tick, end_tick);
                    if start_tick > 0
                        && (before_val - val).abs() > EPSILON_VALUE
                        && !lane.envelope.points_map().contains_key(&(start_tick - 1))
                    {
                        lane.envelope.set_point(start_tick - 1, before_val)?;
                        written_point_count += 1;
                    }
                    lane.envelope.set_point(start_tick, val)?;
                    lane.envelope.set_point(end_tick, val)?;
                    written_point_count += 2;
                    if end_tick < u64::MAX
                        && (had_after || (after_val - val).abs() > EPSILON_VALUE)
                        && !lane.envelope.points_map().contains_key(&(end_tick + 1))
                    {
                        lane.envelope.set_point(end_tick + 1, after_val)?;
                        written_point_count += 1;
                    }
                }
                PunchTarget::PunchToEnd { from_tick } => {
                    let before_val = lane.envelope.evaluate(from_tick);
                    let max_existing = lane
                        .envelope
                        .points_map()
                        .keys()
                        .next_back()
                        .copied()
                        .map_or(from_tick, |v| v);
                    let end_tick = if max_existing > from_tick {
                        max_existing
                    } else {
                        from_tick.saturating_add(1)
                    };
                    lane.envelope.remove_from(from_tick);
                    if from_tick > 0
                        && (before_val - val).abs() > EPSILON_VALUE
                        && !lane.envelope.points_map().contains_key(&(from_tick - 1))
                    {
                        lane.envelope.set_point(from_tick - 1, before_val)?;
                        written_point_count += 1;
                    }
                    lane.envelope.set_point(from_tick, val)?;
                    lane.envelope.set_point(end_tick, val)?;
                    written_point_count += 2;
                }
                PunchTarget::PunchToAll => {
                    lane.envelope.points.clear();
                    lane.envelope.set_point(0, val)?;
                    written_point_count += 1;
                }
            }

            if apply_thinning {
                thinned_point_count += lane.envelope.thin_breakpoints(&thinning)?;
            }
            affected_parameters.insert(entry.parameter_id);
        }

        let exited_preview = self.config.exit_preview_after_punch;
        if exited_preview {
            self.preview_state = PreviewSandboxState::Inactive;
            self.preview_buffer.clear();
        }

        Ok(PunchCommitSummary {
            target,
            affected_parameters,
            written_point_count,
            thinned_point_count,
            exited_preview,
        })
    }

    pub fn commit_trim_transaction(
        &mut self,
        parameter_id: &str,
        apply_thinning: bool,
    ) -> Result<TrimCommitTransaction, AutomationSpecError> {
        let thinning = self.config.thinning;
        let lane = self.lane_mut(parameter_id)?;
        if !lane.mode.is_trim() && lane.trim_layer.is_empty() {
            return Err(AutomationSpecError::TrimModeRequired);
        }
        if lane.trim_layer.is_empty() {
            return Err(AutomationSpecError::TrimBufferEmpty);
        }

        let Some(&affected_start_tick) = lane.trim_layer.offsets_map().keys().next() else {
            return Err(AutomationSpecError::TrimBufferEmpty);
        };
        let Some(&affected_end_tick) = lane.trim_layer.offsets_map().keys().next_back() else {
            return Err(AutomationSpecError::TrimBufferEmpty);
        };

        let before_points = lane.envelope.points_map().clone();
        let before_env = lane.envelope.clone();
        let unit = lane.trim_layer.unit();

        let mut all_ticks: BTreeSet<u64> = BTreeSet::new();
        for &tick in before_points.keys() {
            all_ticks.insert(tick);
        }
        for &tick in lane.trim_layer.offsets_map().keys() {
            all_ticks.insert(tick);
        }

        let mut next_env = AutomationEnvelope::new(
            lane.envelope.default_value(),
            lane.envelope.min_value(),
            lane.envelope.max_value(),
        )?;

        for tick in all_ticks {
            let base = before_env.evaluate(tick);
            let delta = if tick >= affected_start_tick && tick <= affected_end_tick {
                lane.trim_layer.evaluate_delta(tick)
            } else {
                0.0
            };
            let merged = lane.trim_layer.apply_to_base(
                base,
                delta,
                lane.envelope.min_value(),
                lane.envelope.max_value(),
            )?;
            next_env.set_point(tick, merged)?;
        }

        let merged_point_count = next_env.len();
        let thinned_point_count = if apply_thinning {
            next_env.thin_breakpoints(&thinning)?
        } else {
            0
        };
        let after_points = next_env.points_map().clone();

        lane.envelope = next_env;
        lane.trim_layer.clear();
        lane.latched_value = None;
        lane.glide = None;

        Ok(TrimCommitTransaction {
            parameter_id: lane.parameter_id.clone(),
            unit,
            affected_start_tick,
            affected_end_tick,
            merged_point_count,
            thinned_point_count,
            before_points,
            after_points,
        })
    }

    pub fn rollback_trim_transaction(
        &mut self,
        tx: &TrimCommitTransaction,
    ) -> Result<(), AutomationSpecError> {
        let lane = self.lane_mut(&tx.parameter_id)?;
        if lane.parameter_id != tx.parameter_id {
            return Err(AutomationSpecError::RollbackMismatch);
        }
        lane.envelope.points = tx.before_points.clone();
        lane.trim_layer.clear();
        Ok(())
    }

    pub fn handle_event(
        &mut self,
        event: AutomationEvent,
    ) -> Result<Vec<LaneTransitionReport>, AutomationSpecError> {
        match event {
            AutomationEvent::TransportStart { tick } => self.handle_transport_start(tick),
            AutomationEvent::TransportAdvance { tick } => self.handle_transport_advance(tick),
            AutomationEvent::TransportStop { tick } => self.handle_transport_stop(tick),
            AutomationEvent::TouchDown {
                parameter_id,
                tick,
                value,
            } => self
                .handle_touch_down(&parameter_id, tick, value)
                .map(|r| vec![r]),
            AutomationEvent::FaderMove {
                parameter_id,
                tick,
                value,
            } => self
                .handle_fader_move(&parameter_id, tick, value)
                .map(|r| vec![r]),
            AutomationEvent::TouchUp { parameter_id, tick } => {
                self.handle_touch_up(&parameter_id, tick).map(|r| vec![r])
            }
            AutomationEvent::ReleaseLatch { parameter_id, tick } => self
                .handle_release_latch(&parameter_id, tick)
                .map(|r| vec![r]),
        }
    }

    fn handle_transport_start(
        &mut self,
        tick: u64,
    ) -> Result<Vec<LaneTransitionReport>, AutomationSpecError> {
        self.transport_running = true;
        self.playhead_tick = tick;
        let preview_capturing = self.preview_state == PreviewSandboxState::Capturing;
        let mut reports = Vec::with_capacity(self.lanes.len());

        for lane in self.lanes.values_mut() {
            let previous_mode = lane.mode;
            let previous_phase = lane.phase;
            let mut wrote_to_envelope = false;
            let mut wrote_to_trim = false;
            lane.glide = None;

            if preview_capturing {
                lane.phase = if lane.mode.is_write_capable() {
                    AutomationWritePhase::Armed
                } else {
                    AutomationWritePhase::Idle
                };
            } else {
                match lane.mode {
                    AutomationMode::Off | AutomationMode::Read => {
                        lane.phase = AutomationWritePhase::Idle;
                    }
                    AutomationMode::Write => {
                        lane.phase = AutomationWritePhase::Writing;
                        lane.underlying_snapshot = Some(lane.envelope.clone());
                        let clamped = lane.envelope.set_point(tick, lane.current_manual_value)?;
                        lane.current_manual_value = clamped;
                        lane.last_written_tick = Some(tick);
                        wrote_to_envelope = true;
                    }
                    AutomationMode::Touch | AutomationMode::Latch => {
                        if lane.fader_touched {
                            lane.phase = AutomationWritePhase::Writing;
                            lane.underlying_snapshot = Some(lane.envelope.clone());
                            let clamped =
                                lane.envelope.set_point(tick, lane.current_manual_value)?;
                            lane.current_manual_value = clamped;
                            lane.latched_value = Some(clamped);
                            lane.last_written_tick = Some(tick);
                            wrote_to_envelope = true;
                        } else {
                            lane.phase = AutomationWritePhase::Armed;
                        }
                    }
                    AutomationMode::TrimTouch | AutomationMode::TrimLatch => {
                        if lane.fader_touched {
                            lane.phase = AutomationWritePhase::Writing;
                            let delta = lane.trim_layer.active_delta();
                            lane.trim_layer.record_delta(tick, delta)?;
                            lane.latched_value = Some(delta);
                            lane.last_written_tick = Some(tick);
                            wrote_to_trim = true;
                        } else {
                            lane.phase = AutomationWritePhase::Armed;
                        }
                    }
                }
            }

            let effective_value = if preview_capturing
                && let Some(entry) = self.preview_buffer.get(&lane.parameter_id)
            {
                entry.captured_value
            } else {
                lane.effective_without_preview(tick)?
            };

            reports.push(LaneTransitionReport {
                parameter_id: lane.parameter_id.clone(),
                previous_mode,
                current_mode: lane.mode,
                previous_phase,
                current_phase: lane.phase,
                effective_value,
                wrote_to_envelope,
                wrote_to_trim,
                captured_in_preview: false,
                downgraded_from_write: false,
            });
        }
        Ok(reports)
    }

    fn handle_transport_advance(
        &mut self,
        tick: u64,
    ) -> Result<Vec<LaneTransitionReport>, AutomationSpecError> {
        if !self.transport_running {
            return Err(AutomationSpecError::TransportNotRunning);
        }
        if tick < self.playhead_tick {
            return Err(AutomationSpecError::InvalidTickOrder {
                current: self.playhead_tick,
                next: tick,
            });
        }
        self.playhead_tick = tick;
        let preview_capturing = self.preview_state == PreviewSandboxState::Capturing;
        let mut reports = Vec::with_capacity(self.lanes.len());

        for lane in self.lanes.values_mut() {
            let previous_mode = lane.mode;
            let previous_phase = lane.phase;
            let mut wrote_to_envelope = false;
            let mut wrote_to_trim = false;

            if !preview_capturing {
                match lane.phase {
                    AutomationWritePhase::GlidingBack => {
                        if let Some(glide) = lane.glide {
                            if lane.mode.is_trim() {
                                let (delta, finished) = glide.sample(tick, 0.0);
                                lane.trim_layer.record_delta(tick, delta)?;
                                lane.last_written_tick = Some(tick);
                                wrote_to_trim = true;
                                if finished {
                                    lane.glide = None;
                                    lane.phase = AutomationWritePhase::Armed;
                                }
                            } else {
                                let target = lane.underlying_snapshot.as_ref().map_or_else(
                                    || lane.envelope.evaluate(tick),
                                    |env| env.evaluate(tick),
                                );
                                let (blended, finished) = glide.sample(tick, target);
                                let clamped = lane.envelope.set_point(tick, blended)?;
                                lane.current_manual_value = clamped;
                                lane.last_written_tick = Some(tick);
                                wrote_to_envelope = true;
                                if finished {
                                    lane.glide = None;
                                    lane.underlying_snapshot = None;
                                    lane.phase = AutomationWritePhase::Armed;
                                }
                            }
                        }
                    }
                    AutomationWritePhase::Latched => {
                        if lane.mode.is_trim() {
                            let delta = lane
                                .latched_value
                                .map_or(lane.trim_layer.active_delta(), |v| v);
                            lane.trim_layer.record_delta(tick, delta)?;
                            lane.last_written_tick = Some(tick);
                            wrote_to_trim = true;
                        } else {
                            let val = lane.latched_value.map_or(lane.current_manual_value, |v| v);
                            let clamped = lane.envelope.set_point(tick, val)?;
                            lane.current_manual_value = clamped;
                            lane.last_written_tick = Some(tick);
                            wrote_to_envelope = true;
                        }
                    }
                    AutomationWritePhase::Writing => {
                        if lane.mode.is_trim() {
                            let delta = lane.trim_layer.active_delta();
                            lane.trim_layer.record_delta(tick, delta)?;
                            lane.last_written_tick = Some(tick);
                            wrote_to_trim = true;
                        } else {
                            let clamped =
                                lane.envelope.set_point(tick, lane.current_manual_value)?;
                            lane.current_manual_value = clamped;
                            lane.last_written_tick = Some(tick);
                            wrote_to_envelope = true;
                        }
                    }
                    AutomationWritePhase::Idle | AutomationWritePhase::Armed => {}
                }
            }

            let effective_value = if preview_capturing
                && let Some(entry) = self.preview_buffer.get(&lane.parameter_id)
            {
                entry.captured_value
            } else {
                lane.effective_without_preview(tick)?
            };

            reports.push(LaneTransitionReport {
                parameter_id: lane.parameter_id.clone(),
                previous_mode,
                current_mode: lane.mode,
                previous_phase,
                current_phase: lane.phase,
                effective_value,
                wrote_to_envelope,
                wrote_to_trim,
                captured_in_preview: false,
                downgraded_from_write: false,
            });
        }
        Ok(reports)
    }

    fn handle_transport_stop(
        &mut self,
        tick: u64,
    ) -> Result<Vec<LaneTransitionReport>, AutomationSpecError> {
        if self.transport_running && tick < self.playhead_tick {
            return Err(AutomationSpecError::InvalidTickOrder {
                current: self.playhead_tick,
                next: tick,
            });
        }
        self.transport_running = false;
        self.playhead_tick = tick;
        let preview_capturing = self.preview_state == PreviewSandboxState::Capturing;
        let policy = self.config.write_downgrade_policy;
        let mut reports = Vec::with_capacity(self.lanes.len());

        for lane in self.lanes.values_mut() {
            let previous_mode = lane.mode;
            let previous_phase = lane.phase;
            let mut wrote_to_envelope = false;
            let mut wrote_to_trim = false;
            let mut downgraded_from_write = false;

            if !preview_capturing {
                match lane.phase {
                    AutomationWritePhase::GlidingBack => {
                        if let Some(glide) = lane.glide {
                            if lane.mode.is_trim() {
                                let (delta, _) = glide.sample(tick, 0.0);
                                lane.trim_layer.record_delta(tick, delta)?;
                                lane.last_written_tick = Some(tick);
                                wrote_to_trim = true;
                            } else {
                                let target = lane.underlying_snapshot.as_ref().map_or_else(
                                    || lane.envelope.evaluate(tick),
                                    |env| env.evaluate(tick),
                                );
                                let (blended, _) = glide.sample(tick, target);
                                let clamped = lane.envelope.set_point(tick, blended)?;
                                lane.current_manual_value = clamped;
                                lane.last_written_tick = Some(tick);
                                wrote_to_envelope = true;
                            }
                        }
                    }
                    AutomationWritePhase::Latched => {
                        if lane.mode.is_trim() {
                            let delta = lane
                                .latched_value
                                .map_or(lane.trim_layer.active_delta(), |v| v);
                            lane.trim_layer.record_delta(tick, delta)?;
                            lane.last_written_tick = Some(tick);
                            wrote_to_trim = true;
                        } else {
                            let val = lane.latched_value.map_or(lane.current_manual_value, |v| v);
                            let clamped = lane.envelope.set_point(tick, val)?;
                            lane.current_manual_value = clamped;
                            lane.last_written_tick = Some(tick);
                            wrote_to_envelope = true;
                        }
                    }
                    AutomationWritePhase::Writing => {
                        if lane.mode.is_trim() {
                            let delta = lane.trim_layer.active_delta();
                            lane.trim_layer.record_delta(tick, delta)?;
                            lane.last_written_tick = Some(tick);
                            wrote_to_trim = true;
                        } else {
                            let clamped =
                                lane.envelope.set_point(tick, lane.current_manual_value)?;
                            lane.current_manual_value = clamped;
                            lane.last_written_tick = Some(tick);
                            wrote_to_envelope = true;
                        }
                    }
                    AutomationWritePhase::Idle | AutomationWritePhase::Armed => {}
                }
            }

            lane.fader_touched = false;
            lane.glide = None;
            lane.latched_value = None;
            lane.underlying_snapshot = None;
            lane.phase = AutomationWritePhase::Idle;

            if lane.mode == AutomationMode::Write {
                match policy {
                    WriteDowngradePolicy::ToTouch => {
                        lane.mode = AutomationMode::Touch;
                        lane.downgrade_count += 1;
                        downgraded_from_write = true;
                    }
                    WriteDowngradePolicy::ToLatch => {
                        lane.mode = AutomationMode::Latch;
                        lane.downgrade_count += 1;
                        downgraded_from_write = true;
                    }
                    WriteDowngradePolicy::ToRead => {
                        lane.mode = AutomationMode::Read;
                        lane.downgrade_count += 1;
                        downgraded_from_write = true;
                    }
                    WriteDowngradePolicy::KeepWrite => {}
                }
            }

            let effective_value = if preview_capturing
                && let Some(entry) = self.preview_buffer.get(&lane.parameter_id)
            {
                entry.captured_value
            } else {
                lane.effective_without_preview(tick)?
            };

            reports.push(LaneTransitionReport {
                parameter_id: lane.parameter_id.clone(),
                previous_mode,
                current_mode: lane.mode,
                previous_phase,
                current_phase: lane.phase,
                effective_value,
                wrote_to_envelope,
                wrote_to_trim,
                captured_in_preview: false,
                downgraded_from_write,
            });
        }
        Ok(reports)
    }

    fn handle_touch_down(
        &mut self,
        parameter_id: &str,
        tick: u64,
        value: f64,
    ) -> Result<LaneTransitionReport, AutomationSpecError> {
        if !value.is_finite() {
            return Err(AutomationSpecError::NonFiniteValue);
        }
        if self.transport_running && tick < self.playhead_tick {
            return Err(AutomationSpecError::InvalidTickOrder {
                current: self.playhead_tick,
                next: tick,
            });
        }
        self.playhead_tick = tick;
        let running = self.transport_running;
        let preview_capturing = self.preview_state == PreviewSandboxState::Capturing;

        let (previous_mode, current_mode, previous_phase, current_phase, clamped_preview) = {
            let lane = self.lane_mut(parameter_id)?;
            lane.fader_touched = true;
            lane.glide = None;
            if preview_capturing {
                let clamped = lane.envelope.clamp_value(value)?;
                lane.current_manual_value = clamped;
                (lane.mode, lane.mode, lane.phase, lane.phase, Some(clamped))
            } else {
                (lane.mode, lane.mode, lane.phase, lane.phase, None)
            }
        };

        if let Some(clamped) = clamped_preview {
            self.preview_buffer.insert(
                parameter_id.to_string(),
                PreviewSnapshotEntry {
                    parameter_id: parameter_id.to_string(),
                    captured_value: clamped,
                    captured_tick: tick,
                    touched: true,
                },
            );
            return Ok(LaneTransitionReport {
                parameter_id: parameter_id.to_string(),
                previous_mode,
                current_mode,
                previous_phase,
                current_phase,
                effective_value: clamped,
                wrote_to_envelope: false,
                wrote_to_trim: false,
                captured_in_preview: true,
                downgraded_from_write: false,
            });
        }

        let lane = self.lane_mut(parameter_id)?;
        let mut wrote_to_envelope = false;
        let mut wrote_to_trim = false;

        if running && lane.mode.is_write_capable() {
            if lane.mode.is_trim() {
                lane.trim_layer.record_delta(tick, value)?;
                lane.latched_value = Some(value);
                lane.phase = AutomationWritePhase::Writing;
                lane.last_written_tick = Some(tick);
                wrote_to_trim = true;
            } else {
                if lane.underlying_snapshot.is_none() {
                    lane.underlying_snapshot = Some(lane.envelope.clone());
                }
                let clamped = lane.envelope.set_point(tick, value)?;
                lane.current_manual_value = clamped;
                lane.latched_value = Some(clamped);
                lane.phase = AutomationWritePhase::Writing;
                lane.last_written_tick = Some(tick);
                wrote_to_envelope = true;
            }
        } else if lane.mode.is_trim() {
            lane.trim_layer.set_active_delta(value)?;
        } else {
            lane.current_manual_value = lane.envelope.clamp_value(value)?;
        }

        let effective_value = lane.effective_without_preview(tick)?;
        Ok(LaneTransitionReport {
            parameter_id: lane.parameter_id.clone(),
            previous_mode,
            current_mode: lane.mode,
            previous_phase,
            current_phase: lane.phase,
            effective_value,
            wrote_to_envelope,
            wrote_to_trim,
            captured_in_preview: false,
            downgraded_from_write: false,
        })
    }

    fn handle_fader_move(
        &mut self,
        parameter_id: &str,
        tick: u64,
        value: f64,
    ) -> Result<LaneTransitionReport, AutomationSpecError> {
        if !value.is_finite() {
            return Err(AutomationSpecError::NonFiniteValue);
        }
        if self.transport_running && tick < self.playhead_tick {
            return Err(AutomationSpecError::InvalidTickOrder {
                current: self.playhead_tick,
                next: tick,
            });
        }
        self.playhead_tick = tick;
        let running = self.transport_running;
        let preview_capturing = self.preview_state == PreviewSandboxState::Capturing;

        let (previous_mode, current_mode, previous_phase, current_phase, clamped_preview) = {
            let lane = self.lane_mut(parameter_id)?;
            if preview_capturing {
                let clamped = lane.envelope.clamp_value(value)?;
                lane.current_manual_value = clamped;
                (lane.mode, lane.mode, lane.phase, lane.phase, Some(clamped))
            } else {
                (lane.mode, lane.mode, lane.phase, lane.phase, None)
            }
        };

        if let Some(clamped) = clamped_preview {
            self.preview_buffer.insert(
                parameter_id.to_string(),
                PreviewSnapshotEntry {
                    parameter_id: parameter_id.to_string(),
                    captured_value: clamped,
                    captured_tick: tick,
                    touched: true,
                },
            );
            return Ok(LaneTransitionReport {
                parameter_id: parameter_id.to_string(),
                previous_mode,
                current_mode,
                previous_phase,
                current_phase,
                effective_value: clamped,
                wrote_to_envelope: false,
                wrote_to_trim: false,
                captured_in_preview: true,
                downgraded_from_write: false,
            });
        }

        let lane = self.lane_mut(parameter_id)?;
        let mut wrote_to_envelope = false;
        let mut wrote_to_trim = false;

        if running && lane.mode.is_write_capable() {
            lane.glide = None;
            if lane.mode.is_trim() {
                lane.trim_layer.record_delta(tick, value)?;
                lane.latched_value = Some(value);
                lane.phase = AutomationWritePhase::Writing;
                lane.last_written_tick = Some(tick);
                wrote_to_trim = true;
            } else {
                if lane.underlying_snapshot.is_none() {
                    lane.underlying_snapshot = Some(lane.envelope.clone());
                }
                let clamped = lane.envelope.set_point(tick, value)?;
                lane.current_manual_value = clamped;
                lane.latched_value = Some(clamped);
                lane.phase = AutomationWritePhase::Writing;
                lane.last_written_tick = Some(tick);
                wrote_to_envelope = true;
            }
        } else if lane.mode.is_trim() {
            lane.trim_layer.set_active_delta(value)?;
        } else {
            lane.current_manual_value = lane.envelope.clamp_value(value)?;
        }

        let effective_value = lane.effective_without_preview(tick)?;
        Ok(LaneTransitionReport {
            parameter_id: lane.parameter_id.clone(),
            previous_mode,
            current_mode: lane.mode,
            previous_phase,
            current_phase: lane.phase,
            effective_value,
            wrote_to_envelope,
            wrote_to_trim,
            captured_in_preview: false,
            downgraded_from_write: false,
        })
    }

    fn handle_touch_up(
        &mut self,
        parameter_id: &str,
        tick: u64,
    ) -> Result<LaneTransitionReport, AutomationSpecError> {
        if self.transport_running && tick < self.playhead_tick {
            return Err(AutomationSpecError::InvalidTickOrder {
                current: self.playhead_tick,
                next: tick,
            });
        }
        self.playhead_tick = tick;
        let running = self.transport_running;
        let preview_capturing = self.preview_state == PreviewSandboxState::Capturing;
        let preview_override = self
            .preview_buffer
            .get(parameter_id)
            .map(|entry| entry.captured_value);
        let glide_ticks = self.config.ms_to_ticks(self.config.auto_match_time_ms);
        let curve = self.config.glide_curve;

        let lane = self.lane_mut(parameter_id)?;
        let previous_mode = lane.mode;
        let previous_phase = lane.phase;
        let mut wrote_to_envelope = false;
        let mut wrote_to_trim = false;

        lane.fader_touched = false;

        if preview_capturing {
            let effective_value = match preview_override {
                Some(v) => v,
                None => lane.effective_without_preview(tick)?,
            };
            return Ok(LaneTransitionReport {
                parameter_id: lane.parameter_id.clone(),
                previous_mode,
                current_mode: lane.mode,
                previous_phase,
                current_phase: lane.phase,
                effective_value,
                wrote_to_envelope: false,
                wrote_to_trim: false,
                captured_in_preview: false,
                downgraded_from_write: false,
            });
        }

        if running {
            match lane.mode {
                AutomationMode::Touch => {
                    if lane.phase == AutomationWritePhase::Writing {
                        if glide_ticks == 0 {
                            let target = lane.underlying_snapshot.as_ref().map_or_else(
                                || lane.envelope.evaluate(tick),
                                |env| env.evaluate(tick),
                            );
                            let clamped = lane.envelope.set_point(tick, target)?;
                            lane.current_manual_value = clamped;
                            lane.last_written_tick = Some(tick);
                            lane.glide = None;
                            lane.underlying_snapshot = None;
                            lane.phase = AutomationWritePhase::Armed;
                            wrote_to_envelope = true;
                        } else {
                            lane.glide = Some(GlideReturnState {
                                start_tick: tick,
                                end_tick: tick.saturating_add(glide_ticks),
                                start_value: lane.current_manual_value,
                                curve,
                            });
                            lane.phase = AutomationWritePhase::GlidingBack;
                        }
                    }
                }
                AutomationMode::TrimTouch => {
                    if lane.phase == AutomationWritePhase::Writing {
                        if glide_ticks == 0 {
                            lane.trim_layer.record_delta(tick, 0.0)?;
                            lane.last_written_tick = Some(tick);
                            lane.glide = None;
                            lane.phase = AutomationWritePhase::Armed;
                            wrote_to_trim = true;
                        } else {
                            lane.glide = Some(GlideReturnState {
                                start_tick: tick,
                                end_tick: tick.saturating_add(glide_ticks),
                                start_value: lane.trim_layer.active_delta(),
                                curve,
                            });
                            lane.phase = AutomationWritePhase::GlidingBack;
                        }
                    }
                }
                AutomationMode::Latch => {
                    if lane.phase == AutomationWritePhase::Writing {
                        lane.latched_value = Some(lane.current_manual_value);
                        lane.phase = AutomationWritePhase::Latched;
                    }
                }
                AutomationMode::TrimLatch => {
                    if lane.phase == AutomationWritePhase::Writing {
                        lane.latched_value = Some(lane.trim_layer.active_delta());
                        lane.phase = AutomationWritePhase::Latched;
                    }
                }
                AutomationMode::Write | AutomationMode::Read | AutomationMode::Off => {}
            }
        }

        let effective_value = lane.effective_without_preview(tick)?;
        Ok(LaneTransitionReport {
            parameter_id: lane.parameter_id.clone(),
            previous_mode,
            current_mode: lane.mode,
            previous_phase,
            current_phase: lane.phase,
            effective_value,
            wrote_to_envelope,
            wrote_to_trim,
            captured_in_preview: false,
            downgraded_from_write: false,
        })
    }

    fn handle_release_latch(
        &mut self,
        parameter_id: &str,
        tick: u64,
    ) -> Result<LaneTransitionReport, AutomationSpecError> {
        if self.transport_running && tick < self.playhead_tick {
            return Err(AutomationSpecError::InvalidTickOrder {
                current: self.playhead_tick,
                next: tick,
            });
        }
        self.playhead_tick = tick;
        let running = self.transport_running;
        let lane = self.lane_mut(parameter_id)?;
        let previous_mode = lane.mode;
        let previous_phase = lane.phase;
        let mut wrote_to_envelope = false;
        let mut wrote_to_trim = false;

        if lane.phase == AutomationWritePhase::Latched {
            if lane.mode.is_trim() {
                lane.trim_layer.record_delta(tick, 0.0)?;
                wrote_to_trim = true;
            } else if let Some(ref underlying) = lane.underlying_snapshot {
                let target = underlying.evaluate(tick);
                let clamped = lane.envelope.set_point(tick, target)?;
                lane.current_manual_value = clamped;
                wrote_to_envelope = true;
            }
            lane.latched_value = None;
            lane.underlying_snapshot = None;
            lane.phase = if running {
                AutomationWritePhase::Armed
            } else {
                AutomationWritePhase::Idle
            };
        }

        let effective_value = lane.effective_without_preview(tick)?;
        Ok(LaneTransitionReport {
            parameter_id: lane.parameter_id.clone(),
            previous_mode,
            current_mode: lane.mode,
            previous_phase,
            current_phase: lane.phase,
            effective_value,
            wrote_to_envelope,
            wrote_to_trim,
            captured_in_preview: false,
            downgraded_from_write: false,
        })
    }
}

#[cfg(test)]
mod tests;
