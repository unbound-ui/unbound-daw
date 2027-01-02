use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_ALLOWED_RAMP_MS: f64 = 60_000.0;
const DEFAULT_RAMP_MS: f64 = 120.0;
const DEFAULT_MIN_RAMP_MS: f64 = 0.0;
const DEFAULT_MAX_RAMP_MS: f64 = 10_000.0;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_CATCH_TOLERANCE: f64 = 0.02;
const DEFAULT_HYSTERESIS_BAND: f64 = 0.005;
const DEFAULT_MAX_HISTORY_EVENTS: usize = 512;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AutomationWriteMode {
    Read,
    Touch,
    Latch,
    Write,
    TrimTouch,
    TrimLatch,
}

impl AutomationWriteMode {
    pub fn is_write_capable(self) -> bool {
        !matches!(self, Self::Read)
    }

    pub fn returns_on_release(self) -> bool {
        matches!(self, Self::Touch | Self::TrimTouch)
    }

    pub fn holds_until_stop(self) -> bool {
        matches!(self, Self::Latch | Self::Write | Self::TrimLatch)
    }

    pub fn is_trim_mode(self) -> bool {
        matches!(self, Self::TrimTouch | Self::TrimLatch)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Read => "只读",
            Self::Touch => "触摸回弹",
            Self::Latch => "锁存保持",
            Self::Write => "覆盖写入",
            Self::TrimTouch => "微调触摸回弹",
            Self::TrimLatch => "微调锁存保持",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RampCurve {
    Linear,
    EqualPower,
    SCurve,
    Exponential,
    Logarithmic,
    Instant,
}

impl RampCurve {
    pub fn evaluate(self, progress: f64) -> f64 {
        if !progress.is_finite() || progress <= 0.0 {
            return 0.0;
        }
        if progress >= 1.0 {
            return 1.0;
        }
        match self {
            Self::Linear => progress,
            Self::EqualPower => (progress * core::f64::consts::FRAC_PI_2).sin(),
            Self::SCurve => progress * progress * (3.0 - 2.0 * progress),
            Self::Exponential => progress * progress * progress,
            Self::Logarithmic => 1.0 - (1.0 - progress).powi(3),
            Self::Instant => 1.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::EqualPower => "等功率",
            Self::SCurve => "S形平滑",
            Self::Exponential => "指数渐快",
            Self::Logarithmic => "对数渐缓",
            Self::Instant => "瞬时阶跃",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CatchPolicy {
    Immediate,
    CrossValue,
    RelativePickup,
    HysteresisBand,
}

impl CatchPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Immediate => "立即捕获",
            Self::CrossValue => "穿越目标捕获",
            Self::RelativePickup => "相对拾取捕获",
            Self::HysteresisBand => "滞回带捕获",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReturnRampConfig {
    pub default_curve: RampCurve,
    pub default_ramp_ms: f64,
    pub min_ramp_ms: f64,
    pub max_ramp_ms: f64,
    pub sample_rate_hz: u32,
    pub catch_policy: CatchPolicy,
    pub catch_tolerance: f64,
    pub hysteresis_band: f64,
    pub max_history_events: usize,
    pub allow_retouch_interrupt: bool,
}

impl Default for ReturnRampConfig {
    fn default() -> Self {
        Self {
            default_curve: RampCurve::SCurve,
            default_ramp_ms: DEFAULT_RAMP_MS,
            min_ramp_ms: DEFAULT_MIN_RAMP_MS,
            max_ramp_ms: DEFAULT_MAX_RAMP_MS,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            catch_policy: CatchPolicy::CrossValue,
            catch_tolerance: DEFAULT_CATCH_TOLERANCE,
            hysteresis_band: DEFAULT_HYSTERESIS_BAND,
            max_history_events: DEFAULT_MAX_HISTORY_EVENTS,
            allow_retouch_interrupt: true,
        }
    }
}

impl ReturnRampConfig {
    pub fn validate(&self) -> Result<(), RampSpecError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(RampSpecError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.min_ramp_ms.is_finite()
            || !self.max_ramp_ms.is_finite()
            || self.min_ramp_ms < 0.0
            || self.max_ramp_ms > MAX_ALLOWED_RAMP_MS
            || self.min_ramp_ms > self.max_ramp_ms
        {
            return Err(RampSpecError::InvalidRampBounds {
                min_ms: self.min_ramp_ms,
                max_ms: self.max_ramp_ms,
            });
        }
        if !self.default_ramp_ms.is_finite()
            || self.default_ramp_ms < self.min_ramp_ms
            || self.default_ramp_ms > self.max_ramp_ms
        {
            return Err(RampSpecError::RampDurationOutOfRange {
                ramp_ms: self.default_ramp_ms,
                min_ms: self.min_ramp_ms,
                max_ms: self.max_ramp_ms,
            });
        }
        if !self.catch_tolerance.is_finite()
            || self.catch_tolerance < 0.0
            || self.catch_tolerance > 1.0
        {
            return Err(RampSpecError::InvalidTolerance {
                value: self.catch_tolerance,
            });
        }
        if !self.hysteresis_band.is_finite()
            || self.hysteresis_band < 0.0
            || self.hysteresis_band > 0.5
        {
            return Err(RampSpecError::InvalidHysteresis {
                value: self.hysteresis_band,
            });
        }
        if self.max_history_events == 0 {
            return Err(RampSpecError::InvalidHistoryLimit {
                value: self.max_history_events,
            });
        }
        Ok(())
    }

    pub fn ramp_frames(&self, ramp_ms: f64) -> Result<u64, RampSpecError> {
        if !ramp_ms.is_finite() || ramp_ms < self.min_ramp_ms || ramp_ms > self.max_ramp_ms {
            return Err(RampSpecError::RampDurationOutOfRange {
                ramp_ms,
                min_ms: self.min_ramp_ms,
                max_ms: self.max_ramp_ms,
            });
        }
        let frames = (ramp_ms * f64::from(self.sample_rate_hz) / 1000.0).round();
        if frames < 0.0 {
            return Ok(0);
        }
        Ok(frames as u64)
    }

    pub fn ms_from_frames(&self, frames: u64) -> f64 {
        (frames as f64) * 1000.0 / f64::from(self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RampSpecError {
    InvalidSampleRate {
        value: u32,
    },
    InvalidRampBounds {
        min_ms: f64,
        max_ms: f64,
    },
    RampDurationOutOfRange {
        ramp_ms: f64,
        min_ms: f64,
        max_ms: f64,
    },
    InvalidNormalizedValue {
        value: f64,
    },
    InvalidTolerance {
        value: f64,
    },
    InvalidHysteresis {
        value: f64,
    },
    InvalidHistoryLimit {
        value: usize,
    },
    InvalidLaneId,
    DuplicateLane {
        lane_id: String,
    },
    LaneNotFound {
        lane_id: String,
    },
    LaneLocked {
        lane_id: String,
    },
    ModeDisallowsWrite {
        lane_id: String,
        mode: AutomationWriteMode,
    },
    RetouchDisallowed {
        lane_id: String,
    },
    InvalidSampleIndex {
        lane_id: String,
        current: u64,
        requested: u64,
    },
    CatchNotSatisfied {
        lane_id: String,
        target: f64,
        input: f64,
        tolerance: f64,
    },
}

impl fmt::Display for RampSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率 {value} Hz 超出有效范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidRampBounds { min_ms, max_ms } => {
                write!(
                    f,
                    "回弹斜坡时长上下界无效：最小 {min_ms:.3} ms，最大 {max_ms:.3} ms"
                )
            }
            Self::RampDurationOutOfRange {
                ramp_ms,
                min_ms,
                max_ms,
            } => {
                write!(
                    f,
                    "回弹斜坡时长 {ramp_ms:.3} ms 超出允许范围（{min_ms:.3}..={max_ms:.3} ms）"
                )
            }
            Self::InvalidNormalizedValue { value } => {
                write!(f, "归一化参数值 {value} 无效，必须在 0.0..=1.0 范围内")
            }
            Self::InvalidTolerance { value } => {
                write!(f, "捕获容差 {value} 无效，必须在 0.0..=1.0 范围内")
            }
            Self::InvalidHysteresis { value } => {
                write!(f, "滞回带宽度 {value} 无效，必须在 0.0..=0.5 范围内")
            }
            Self::InvalidHistoryLimit { value } => {
                write!(f, "审计历史上限 {value} 无效，必须大于 0")
            }
            Self::InvalidLaneId => write!(f, "自动化轨道标识不能为空"),
            Self::DuplicateLane { lane_id } => write!(f, "自动化轨道 {lane_id} 已存在"),
            Self::LaneNotFound { lane_id } => write!(f, "未找到自动化轨道 {lane_id}"),
            Self::LaneLocked { lane_id } => {
                write!(f, "自动化轨道 {lane_id} 处于锁定状态，禁止写入或回弹")
            }
            Self::ModeDisallowsWrite { lane_id, mode } => {
                write!(
                    f,
                    "自动化轨道 {lane_id} 当前模式为「{}」，不允许写入操作",
                    mode.label_zh()
                )
            }
            Self::RetouchDisallowed { lane_id } => {
                write!(f, "自动化轨道 {lane_id} 在回弹斜坡期间禁止重新触摸打断")
            }
            Self::InvalidSampleIndex {
                lane_id,
                current,
                requested,
            } => {
                write!(
                    f,
                    "自动化轨道 {lane_id} 采样帧回退无效：当前帧 {current}，请求帧 {requested}"
                )
            }
            Self::CatchNotSatisfied {
                lane_id,
                target,
                input,
                tolerance,
            } => {
                write!(
                    f,
                    "自动化轨道 {lane_id} 未满足捕获条件：目标值 {target:.4}，输入值 {input:.4}，容差 {tolerance:.4}"
                )
            }
        }
    }
}

impl Error for RampSpecError {}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LaneRampOverride {
    pub curve: Option<RampCurve>,
    pub ramp_ms: Option<f64>,
    pub catch_policy: Option<CatchPolicy>,
    pub catch_tolerance: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LanePhase {
    Idle,
    CatchPending,
    Writing,
    LatchedHold,
    Returning,
    Locked,
}

impl LanePhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲跟随",
            Self::CatchPending => "等待捕获",
            Self::Writing => "写入中",
            Self::LatchedHold => "锁存保持",
            Self::Returning => "平滑回弹中",
            Self::Locked => "已锁定",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RampState {
    pub from_value: f64,
    pub target_value: f64,
    pub start_frame: u64,
    pub duration_frames: u64,
    pub curve: RampCurve,
}

impl RampState {
    pub fn evaluate_at(&self, frame: u64) -> (f64, bool) {
        if self.duration_frames == 0 || matches!(self.curve, RampCurve::Instant) {
            return (self.target_value, true);
        }
        let elapsed = frame.saturating_sub(self.start_frame);
        if elapsed >= self.duration_frames {
            return (self.target_value, true);
        }
        let progress = (elapsed as f64) / (self.duration_frames as f64);
        let shaped = self.curve.evaluate(progress);
        let value = self.from_value + (self.target_value - self.from_value) * shaped;
        (clamp_unit(value), false)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneState {
    pub lane_id: String,
    pub mode: AutomationWriteMode,
    pub phase: LanePhase,
    pub current_value: f64,
    pub underlying_value: f64,
    pub last_touch_value: Option<f64>,
    pub last_input_value: Option<f64>,
    pub relative_offset: f64,
    pub last_frame: u64,
    pub override_cfg: LaneRampOverride,
    pub active_ramp: Option<RampState>,
    pub retouch_count: u64,
    pub release_count: u64,
    pub completed_ramp_count: u64,
    pub catch_acquire_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RampEventKind {
    LaneAdded,
    ModeChanged,
    TouchBegan,
    CatchPending,
    CatchAcquired,
    ValueWritten,
    TouchReleased,
    LatchHoldStarted,
    RampStarted,
    RampCompleted,
    RetouchInterrupted,
    TransportStopped,
    LaneLocked,
    LaneUnlocked,
    OverrideUpdated,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RampAuditEvent {
    pub seq: u64,
    pub frame: u64,
    pub lane_id: String,
    pub kind: RampEventKind,
    pub value_before: f64,
    pub value_after: f64,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RampSummary {
    pub lane_count: usize,
    pub active_ramp_count: usize,
    pub latched_count: usize,
    pub catch_pending_count: usize,
    pub locked_count: usize,
    pub event_count: usize,
    pub total_retouches: u64,
    pub total_releases: u64,
    pub total_completed_ramps: u64,
    pub digest_hex: String,
}

#[derive(Debug, Clone)]
pub struct TouchLatchReturnRampEngine {
    config: ReturnRampConfig,
    lanes: BTreeMap<String, LaneState>,
    locked_lanes: BTreeSet<String>,
    history: Vec<RampAuditEvent>,
    next_seq: u64,
}

impl TouchLatchReturnRampEngine {
    pub fn new(config: ReturnRampConfig) -> Result<Self, RampSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            lanes: BTreeMap::new(),
            locked_lanes: BTreeSet::new(),
            history: Vec::new(),
            next_seq: 1,
        })
    }

    pub fn config(&self) -> &ReturnRampConfig {
        &self.config
    }

    pub fn register_lane(
        &mut self,
        lane_id: &str,
        mode: AutomationWriteMode,
        initial_value: f64,
    ) -> Result<(), RampSpecError> {
        validate_lane_id(lane_id)?;
        validate_unit(initial_value)?;
        if self.lanes.contains_key(lane_id) {
            return Err(RampSpecError::DuplicateLane {
                lane_id: lane_id.to_string(),
            });
        }
        let state = LaneState {
            lane_id: lane_id.to_string(),
            mode,
            phase: LanePhase::Idle,
            current_value: initial_value,
            underlying_value: initial_value,
            last_touch_value: None,
            last_input_value: None,
            relative_offset: 0.0,
            last_frame: 0,
            override_cfg: LaneRampOverride::default(),
            active_ramp: None,
            retouch_count: 0,
            release_count: 0,
            completed_ramp_count: 0,
            catch_acquire_count: 0,
        };
        self.lanes.insert(lane_id.to_string(), state);
        self.record_event(
            0,
            lane_id,
            RampEventKind::LaneAdded,
            initial_value,
            initial_value,
            format!("注册轨道，初始模式为「{}」", mode.label_zh()),
        );
        Ok(())
    }

    pub fn set_mode(
        &mut self,
        lane_id: &str,
        mode: AutomationWriteMode,
        frame: u64,
    ) -> Result<(), RampSpecError> {
        self.ensure_not_locked(lane_id)?;
        let (before, after, old_label) = {
            let lane = self
                .lanes
                .get_mut(lane_id)
                .ok_or_else(|| RampSpecError::LaneNotFound {
                    lane_id: lane_id.to_string(),
                })?;
            ensure_frame_monotonic(lane, frame)?;
            let old = lane.mode;
            let val = lane.current_value;
            lane.mode = mode;
            lane.last_frame = frame;
            if !mode.is_write_capable() {
                lane.active_ramp = None;
                lane.phase = LanePhase::Idle;
                lane.current_value = lane.underlying_value;
            }
            (val, lane.current_value, old.label_zh())
        };
        self.record_event(
            frame,
            lane_id,
            RampEventKind::ModeChanged,
            before,
            after,
            format!("模式由「{old_label}」切换为「{}」", mode.label_zh()),
        );
        Ok(())
    }

    pub fn set_lane_override(
        &mut self,
        lane_id: &str,
        override_cfg: LaneRampOverride,
        frame: u64,
    ) -> Result<(), RampSpecError> {
        if let Some(ramp_ms) = override_cfg.ramp_ms {
            let _ = self.config.ramp_frames(ramp_ms)?;
        }
        if let Some(tol) = override_cfg.catch_tolerance {
            if !tol.is_finite() || tol < 0.0 || tol > 1.0 {
                return Err(RampSpecError::InvalidTolerance { value: tol });
            }
        }
        let val = {
            let lane = self
                .lanes
                .get_mut(lane_id)
                .ok_or_else(|| RampSpecError::LaneNotFound {
                    lane_id: lane_id.to_string(),
                })?;
            ensure_frame_monotonic(lane, frame)?;
            lane.override_cfg = override_cfg;
            lane.last_frame = frame;
            lane.current_value
        };
        self.record_event(
            frame,
            lane_id,
            RampEventKind::OverrideUpdated,
            val,
            val,
            "已更新轨道专属回弹与捕获覆盖参数".to_string(),
        );
        Ok(())
    }

    pub fn set_locked(
        &mut self,
        lane_id: &str,
        locked: bool,
        frame: u64,
    ) -> Result<(), RampSpecError> {
        let (val, kind, detail) = {
            let lane = self
                .lanes
                .get_mut(lane_id)
                .ok_or_else(|| RampSpecError::LaneNotFound {
                    lane_id: lane_id.to_string(),
                })?;
            ensure_frame_monotonic(lane, frame)?;
            lane.last_frame = frame;
            if locked {
                lane.active_ramp = None;
                lane.phase = LanePhase::Locked;
                self.locked_lanes.insert(lane_id.to_string());
                (
                    lane.current_value,
                    RampEventKind::LaneLocked,
                    "轨道已锁定".to_string(),
                )
            } else {
                self.locked_lanes.remove(lane_id);
                lane.phase = LanePhase::Idle;
                (
                    lane.current_value,
                    RampEventKind::LaneUnlocked,
                    "轨道已解锁".to_string(),
                )
            }
        };
        self.record_event(frame, lane_id, kind, val, val, detail);
        Ok(())
    }

    pub fn set_underlying_value(&mut self, lane_id: &str, value: f64) -> Result<(), RampSpecError> {
        validate_unit(value)?;
        let lane = self
            .lanes
            .get_mut(lane_id)
            .ok_or_else(|| RampSpecError::LaneNotFound {
                lane_id: lane_id.to_string(),
            })?;
        lane.underlying_value = value;
        if matches!(lane.phase, LanePhase::Idle) {
            lane.current_value = value;
        }
        Ok(())
    }

    pub fn begin_touch(
        &mut self,
        lane_id: &str,
        input_value: f64,
        frame: u64,
    ) -> Result<LanePhase, RampSpecError> {
        validate_unit(input_value)?;
        self.ensure_not_locked(lane_id)?;
        let effective_policy = self.effective_catch_policy(lane_id)?;
        let effective_tol = self.effective_catch_tolerance(lane_id)?;
        let hysteresis = self.config.hysteresis_band;
        let allow_interrupt = self.config.allow_retouch_interrupt;

        let (phase_after, before, after, was_returning, acquired) = {
            let lane = self
                .lanes
                .get_mut(lane_id)
                .ok_or_else(|| RampSpecError::LaneNotFound {
                    lane_id: lane_id.to_string(),
                })?;
            ensure_frame_monotonic(lane, frame)?;
            if !lane.mode.is_write_capable() {
                return Err(RampSpecError::ModeDisallowsWrite {
                    lane_id: lane_id.to_string(),
                    mode: lane.mode,
                });
            }
            let returning = matches!(lane.phase, LanePhase::Returning);
            if returning && !allow_interrupt {
                return Err(RampSpecError::RetouchDisallowed {
                    lane_id: lane_id.to_string(),
                });
            }
            let before_val = lane.current_value;
            if returning {
                lane.active_ramp = None;
                lane.retouch_count = lane.retouch_count.saturating_add(1);
            }
            lane.last_frame = frame;
            let caught = match effective_policy {
                CatchPolicy::Immediate => true,
                CatchPolicy::RelativePickup => {
                    lane.relative_offset = lane.current_value - input_value;
                    true
                }
                CatchPolicy::CrossValue => {
                    (input_value - lane.current_value).abs() <= effective_tol + EPSILON
                }
                CatchPolicy::HysteresisBand => {
                    (input_value - lane.current_value).abs() <= effective_tol + hysteresis + EPSILON
                }
            };
            lane.last_input_value = Some(input_value);
            if caught {
                lane.phase = LanePhase::Writing;
                lane.catch_acquire_count = lane.catch_acquire_count.saturating_add(1);
                let out_val = if matches!(effective_policy, CatchPolicy::RelativePickup) {
                    clamp_unit(input_value + lane.relative_offset)
                } else {
                    input_value
                };
                lane.current_value = out_val;
                lane.last_touch_value = Some(out_val);
                (LanePhase::Writing, before_val, out_val, returning, true)
            } else {
                lane.phase = LanePhase::CatchPending;
                (
                    LanePhase::CatchPending,
                    before_val,
                    before_val,
                    returning,
                    false,
                )
            }
        };

        if was_returning {
            self.record_event(
                frame,
                lane_id,
                RampEventKind::RetouchInterrupted,
                before,
                after,
                "回弹斜坡途中重新触摸，已平滑打断并接管".to_string(),
            );
        }
        self.record_event(
            frame,
            lane_id,
            RampEventKind::TouchBegan,
            before,
            after,
            format!("开始触摸，捕获策略「{}」", effective_policy.label_zh()),
        );
        if acquired {
            self.record_event(
                frame,
                lane_id,
                RampEventKind::CatchAcquired,
                before,
                after,
                "已满足捕获条件，进入写入状态".to_string(),
            );
        } else {
            self.record_event(
                frame,
                lane_id,
                RampEventKind::CatchPending,
                before,
                after,
                "尚未穿越或接近当前值，保持等待捕获".to_string(),
            );
        }
        Ok(phase_after)
    }

    pub fn write_value(
        &mut self,
        lane_id: &str,
        input_value: f64,
        frame: u64,
    ) -> Result<f64, RampSpecError> {
        validate_unit(input_value)?;
        self.ensure_not_locked(lane_id)?;
        let effective_policy = self.effective_catch_policy(lane_id)?;
        let effective_tol = self.effective_catch_tolerance(lane_id)?;
        let hysteresis = self.config.hysteresis_band;

        let (before, after, acquired_now, pending_error) = {
            let lane = self
                .lanes
                .get_mut(lane_id)
                .ok_or_else(|| RampSpecError::LaneNotFound {
                    lane_id: lane_id.to_string(),
                })?;
            ensure_frame_monotonic(lane, frame)?;
            if !lane.mode.is_write_capable() {
                return Err(RampSpecError::ModeDisallowsWrite {
                    lane_id: lane_id.to_string(),
                    mode: lane.mode,
                });
            }
            let before_val = lane.current_value;
            let prev_input = lane.last_input_value;
            lane.last_input_value = Some(input_value);
            lane.last_frame = frame;

            match lane.phase {
                LanePhase::CatchPending => {
                    let crossed = match prev_input {
                        Some(prev) => {
                            let target = lane.current_value;
                            (prev <= target && input_value >= target)
                                || (prev >= target && input_value <= target)
                        }
                        None => false,
                    };
                    let band = match effective_policy {
                        CatchPolicy::HysteresisBand => effective_tol + hysteresis,
                        _ => effective_tol,
                    };
                    let near = (input_value - lane.current_value).abs() <= band + EPSILON;
                    if crossed || near || matches!(effective_policy, CatchPolicy::Immediate) {
                        lane.phase = LanePhase::Writing;
                        lane.catch_acquire_count = lane.catch_acquire_count.saturating_add(1);
                        lane.current_value = input_value;
                        lane.last_touch_value = Some(input_value);
                        (before_val, input_value, true, None)
                    } else {
                        (
                            before_val,
                            before_val,
                            false,
                            Some(RampSpecError::CatchNotSatisfied {
                                lane_id: lane_id.to_string(),
                                target: before_val,
                                input: input_value,
                                tolerance: band,
                            }),
                        )
                    }
                }
                LanePhase::Writing | LanePhase::LatchedHold => {
                    lane.phase = LanePhase::Writing;
                    let next_val = if matches!(effective_policy, CatchPolicy::RelativePickup) {
                        clamp_unit(input_value + lane.relative_offset)
                    } else {
                        input_value
                    };
                    lane.current_value = next_val;
                    lane.last_touch_value = Some(next_val);
                    (before_val, next_val, false, None)
                }
                LanePhase::Idle | LanePhase::Returning => {
                    lane.active_ramp = None;
                    lane.phase = LanePhase::Writing;
                    let next_val = if matches!(effective_policy, CatchPolicy::RelativePickup) {
                        lane.relative_offset = before_val - input_value;
                        clamp_unit(input_value + lane.relative_offset)
                    } else {
                        input_value
                    };
                    lane.current_value = next_val;
                    lane.last_touch_value = Some(next_val);
                    (before_val, next_val, false, None)
                }
                LanePhase::Locked => {
                    return Err(RampSpecError::LaneLocked {
                        lane_id: lane_id.to_string(),
                    });
                }
            }
        };

        if let Some(err) = pending_error {
            return Err(err);
        }
        if acquired_now {
            self.record_event(
                frame,
                lane_id,
                RampEventKind::CatchAcquired,
                before,
                after,
                "穿越或进入容差带，捕获成功".to_string(),
            );
        }
        self.record_event(
            frame,
            lane_id,
            RampEventKind::ValueWritten,
            before,
            after,
            "写入自动化参数值".to_string(),
        );
        Ok(after)
    }

    pub fn release_touch(
        &mut self,
        lane_id: &str,
        underlying_target: f64,
        frame: u64,
    ) -> Result<LanePhase, RampSpecError> {
        validate_unit(underlying_target)?;
        self.ensure_not_locked(lane_id)?;
        let effective_curve = self.effective_curve(lane_id)?;
        let effective_ramp_ms = self.effective_ramp_ms(lane_id)?;
        let duration_frames = self.config.ramp_frames(effective_ramp_ms)?;

        let (phase_after, before, after, mode, started_ramp, completed_instant) = {
            let lane = self
                .lanes
                .get_mut(lane_id)
                .ok_or_else(|| RampSpecError::LaneNotFound {
                    lane_id: lane_id.to_string(),
                })?;
            ensure_frame_monotonic(lane, frame)?;
            lane.last_frame = frame;
            lane.underlying_value = underlying_target;
            lane.release_count = lane.release_count.saturating_add(1);
            let before_val = lane.current_value;

            if matches!(lane.phase, LanePhase::CatchPending | LanePhase::Idle) {
                lane.phase = LanePhase::Idle;
                lane.active_ramp = None;
                lane.current_value = underlying_target;
                (
                    LanePhase::Idle,
                    before_val,
                    underlying_target,
                    lane.mode,
                    false,
                    false,
                )
            } else if lane.mode.returns_on_release() {
                if duration_frames == 0 || matches!(effective_curve, RampCurve::Instant) {
                    lane.active_ramp = None;
                    lane.phase = LanePhase::Idle;
                    lane.current_value = underlying_target;
                    lane.completed_ramp_count = lane.completed_ramp_count.saturating_add(1);
                    (
                        LanePhase::Idle,
                        before_val,
                        underlying_target,
                        lane.mode,
                        true,
                        true,
                    )
                } else {
                    lane.active_ramp = Some(RampState {
                        from_value: before_val,
                        target_value: underlying_target,
                        start_frame: frame,
                        duration_frames,
                        curve: effective_curve,
                    });
                    lane.phase = LanePhase::Returning;
                    (
                        LanePhase::Returning,
                        before_val,
                        before_val,
                        lane.mode,
                        true,
                        false,
                    )
                }
            } else if lane.mode.holds_until_stop() {
                lane.active_ramp = None;
                lane.phase = LanePhase::LatchedHold;
                (
                    LanePhase::LatchedHold,
                    before_val,
                    before_val,
                    lane.mode,
                    false,
                    false,
                )
            } else {
                lane.active_ramp = None;
                lane.phase = LanePhase::Idle;
                lane.current_value = underlying_target;
                (
                    LanePhase::Idle,
                    before_val,
                    underlying_target,
                    lane.mode,
                    false,
                    false,
                )
            }
        };

        self.record_event(
            frame,
            lane_id,
            RampEventKind::TouchReleased,
            before,
            after,
            format!("松手释放，当前模式「{}」", mode.label_zh()),
        );
        if started_ramp {
            self.record_event(
                frame,
                lane_id,
                RampEventKind::RampStarted,
                before,
                after,
                format!(
                    "启动平滑回弹斜坡：时长 {effective_ramp_ms:.2} ms（{duration_frames} 帧），曲线「{}」",
                    effective_curve.label_zh()
                ),
            );
            if completed_instant {
                self.record_event(
                    frame,
                    lane_id,
                    RampEventKind::RampCompleted,
                    before,
                    after,
                    "瞬时回弹完成并回到底层曲线".to_string(),
                );
            }
        } else if matches!(phase_after, LanePhase::LatchedHold) {
            self.record_event(
                frame,
                lane_id,
                RampEventKind::LatchHoldStarted,
                before,
                after,
                "进入锁存保持状态，等待传输停止或再次触摸".to_string(),
            );
        }
        Ok(phase_after)
    }

    pub fn advance_to(
        &mut self,
        frame: u64,
        underlying_values: &BTreeMap<String, f64>,
    ) -> Result<BTreeMap<String, f64>, RampSpecError> {
        for value in underlying_values.values() {
            validate_unit(*value)?;
        }
        let mut completed_events: Vec<(String, f64, f64)> = Vec::new();
        let mut outputs: BTreeMap<String, f64> = BTreeMap::new();

        for (lane_id, lane) in &mut self.lanes {
            if frame < lane.last_frame {
                return Err(RampSpecError::InvalidSampleIndex {
                    lane_id: lane_id.clone(),
                    current: lane.last_frame,
                    requested: frame,
                });
            }
            lane.last_frame = frame;
            if let Some(target) = underlying_values.get(lane_id) {
                lane.underlying_value = *target;
            }
            match lane.phase {
                LanePhase::Returning => {
                    if let Some(mut ramp) = lane.active_ramp.take() {
                        ramp.target_value = lane.underlying_value;
                        let before_val = lane.current_value;
                        let (next_val, done) = ramp.evaluate_at(frame);
                        lane.current_value = next_val;
                        if done {
                            lane.phase = LanePhase::Idle;
                            lane.completed_ramp_count = lane.completed_ramp_count.saturating_add(1);
                            completed_events.push((lane_id.clone(), before_val, next_val));
                        } else {
                            lane.active_ramp = Some(ramp);
                        }
                    } else {
                        lane.phase = LanePhase::Idle;
                        lane.current_value = lane.underlying_value;
                    }
                }
                LanePhase::Idle => {
                    lane.current_value = lane.underlying_value;
                }
                LanePhase::CatchPending
                | LanePhase::Writing
                | LanePhase::LatchedHold
                | LanePhase::Locked => {}
            }
            outputs.insert(lane_id.clone(), lane.current_value);
        }

        for (lane_id, before, after) in completed_events {
            self.record_event(
                frame,
                &lane_id,
                RampEventKind::RampCompleted,
                before,
                after,
                "平滑回弹斜坡已完成，恢复底层自动化曲线".to_string(),
            );
        }
        Ok(outputs)
    }

    pub fn stop_transport(
        &mut self,
        frame: u64,
        underlying_values: &BTreeMap<String, f64>,
    ) -> Result<(), RampSpecError> {
        for value in underlying_values.values() {
            validate_unit(*value)?;
        }
        let mut stop_events: Vec<(String, f64, f64)> = Vec::new();
        for (lane_id, lane) in &mut self.lanes {
            if frame < lane.last_frame {
                return Err(RampSpecError::InvalidSampleIndex {
                    lane_id: lane_id.clone(),
                    current: lane.last_frame,
                    requested: frame,
                });
            }
            if matches!(lane.phase, LanePhase::Locked) {
                continue;
            }
            lane.last_frame = frame;
            if let Some(target) = underlying_values.get(lane_id) {
                lane.underlying_value = *target;
            }
            let before_val = lane.current_value;
            let had_active = !matches!(lane.phase, LanePhase::Idle);
            lane.active_ramp = None;
            lane.last_input_value = None;
            lane.phase = LanePhase::Idle;
            lane.current_value = lane.underlying_value;
            if had_active {
                stop_events.push((lane_id.clone(), before_val, lane.current_value));
            }
        }
        for (lane_id, before, after) in stop_events {
            self.record_event(
                frame,
                &lane_id,
                RampEventKind::TransportStopped,
                before,
                after,
                "传输停止，已结束锁存或回弹状态并归位".to_string(),
            );
        }
        Ok(())
    }

    pub fn lane_state(&self, lane_id: &str) -> Option<&LaneState> {
        self.lanes.get(lane_id)
    }

    pub fn locked_lane_ids(&self) -> &BTreeSet<String> {
        &self.locked_lanes
    }

    pub fn history(&self) -> &[RampAuditEvent] {
        &self.history
    }

    pub fn summary(&self) -> RampSummary {
        let mut active_ramp_count = 0usize;
        let mut latched_count = 0usize;
        let mut catch_pending_count = 0usize;
        let mut total_retouches = 0u64;
        let mut total_releases = 0u64;
        let mut total_completed_ramps = 0u64;
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;

        for (lane_id, lane) in &self.lanes {
            match lane.phase {
                LanePhase::Returning => active_ramp_count += 1,
                LanePhase::LatchedHold => latched_count += 1,
                LanePhase::CatchPending => catch_pending_count += 1,
                LanePhase::Idle | LanePhase::Writing | LanePhase::Locked => {}
            }
            total_retouches = total_retouches.saturating_add(lane.retouch_count);
            total_releases = total_releases.saturating_add(lane.release_count);
            total_completed_ramps = total_completed_ramps.saturating_add(lane.completed_ramp_count);
            for b in lane_id.as_bytes() {
                hash = fnv1a_step(hash, *b);
            }
            for b in lane.current_value.to_bits().to_le_bytes() {
                hash = fnv1a_step(hash, b);
            }
            hash = fnv1a_step(hash, lane.mode as u8);
            hash = fnv1a_step(hash, lane.phase as u8);
        }

        RampSummary {
            lane_count: self.lanes.len(),
            active_ramp_count,
            latched_count,
            catch_pending_count,
            locked_count: self.locked_lanes.len(),
            event_count: self.history.len(),
            total_retouches,
            total_releases,
            total_completed_ramps,
            digest_hex: format!("{hash:016x}"),
        }
    }

    fn effective_curve(&self, lane_id: &str) -> Result<RampCurve, RampSpecError> {
        let lane = self
            .lanes
            .get(lane_id)
            .ok_or_else(|| RampSpecError::LaneNotFound {
                lane_id: lane_id.to_string(),
            })?;
        Ok(lane.override_cfg.curve.unwrap_or(self.config.default_curve))
    }

    fn effective_ramp_ms(&self, lane_id: &str) -> Result<f64, RampSpecError> {
        let lane = self
            .lanes
            .get(lane_id)
            .ok_or_else(|| RampSpecError::LaneNotFound {
                lane_id: lane_id.to_string(),
            })?;
        Ok(lane
            .override_cfg
            .ramp_ms
            .unwrap_or(self.config.default_ramp_ms))
    }

    fn effective_catch_policy(&self, lane_id: &str) -> Result<CatchPolicy, RampSpecError> {
        let lane = self
            .lanes
            .get(lane_id)
            .ok_or_else(|| RampSpecError::LaneNotFound {
                lane_id: lane_id.to_string(),
            })?;
        Ok(lane
            .override_cfg
            .catch_policy
            .unwrap_or(self.config.catch_policy))
    }

    fn effective_catch_tolerance(&self, lane_id: &str) -> Result<f64, RampSpecError> {
        let lane = self
            .lanes
            .get(lane_id)
            .ok_or_else(|| RampSpecError::LaneNotFound {
                lane_id: lane_id.to_string(),
            })?;
        Ok(lane
            .override_cfg
            .catch_tolerance
            .unwrap_or(self.config.catch_tolerance))
    }

    fn ensure_not_locked(&self, lane_id: &str) -> Result<(), RampSpecError> {
        if self.locked_lanes.contains(lane_id) {
            return Err(RampSpecError::LaneLocked {
                lane_id: lane_id.to_string(),
            });
        }
        Ok(())
    }

    fn record_event(
        &mut self,
        frame: u64,
        lane_id: &str,
        kind: RampEventKind,
        value_before: f64,
        value_after: f64,
        detail_zh: String,
    ) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.history.push(RampAuditEvent {
            seq,
            frame,
            lane_id: lane_id.to_string(),
            kind,
            value_before,
            value_after,
            detail_zh,
        });
        while self.history.len() > self.config.max_history_events {
            self.history.remove(0);
        }
    }
}

fn validate_lane_id(lane_id: &str) -> Result<(), RampSpecError> {
    if lane_id.trim().is_empty() {
        return Err(RampSpecError::InvalidLaneId);
    }
    Ok(())
}

fn validate_unit(value: f64) -> Result<(), RampSpecError> {
    if !value.is_finite() || value < 0.0 || value > 1.0 {
        return Err(RampSpecError::InvalidNormalizedValue { value });
    }
    Ok(())
}

fn ensure_frame_monotonic(lane: &LaneState, requested: u64) -> Result<(), RampSpecError> {
    if requested < lane.last_frame {
        return Err(RampSpecError::InvalidSampleIndex {
            lane_id: lane.lane_id.clone(),
            current: lane.last_frame,
            requested,
        });
    }
    Ok(())
}

fn clamp_unit(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 1.0)
}

fn fnv1a_step(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
}

#[cfg(test)]
mod tests;
