use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 3840;
const DEFAULT_MAX_AUDIT_ENTRIES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SceneId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub beats_per_bar: u8,
    pub beat_unit: u8,
}

impl TimeSignature {
    pub fn new(beats_per_bar: u8, beat_unit: u8) -> Result<Self, SceneTempoGateError> {
        if !(1..=32).contains(&beats_per_bar) {
            return Err(SceneTempoGateError::InvalidTimeSignature {
                beats_per_bar,
                beat_unit,
                reason: String::from("每小节拍数必须在 1 到 32 之间"),
            });
        }
        let valid_unit = matches!(beat_unit, 1 | 2 | 4 | 8 | 16 | 32);
        if !valid_unit {
            return Err(SceneTempoGateError::InvalidTimeSignature {
                beats_per_bar,
                beat_unit,
                reason: String::from("拍号分母必须为 1、2、4、8、16 或 32"),
            });
        }
        Ok(Self {
            beats_per_bar,
            beat_unit,
        })
    }

    pub fn ticks_per_bar(self, ppq: u32) -> u64 {
        let quarter_ticks = u64::from(ppq);
        let beat_ticks = quarter_ticks.saturating_mul(4) / u64::from(self.beat_unit);
        beat_ticks
            .saturating_mul(u64::from(self.beats_per_bar))
            .max(1)
    }

    pub fn ticks_per_beat(self, ppq: u32) -> u64 {
        let quarter_ticks = u64::from(ppq);
        (quarter_ticks.saturating_mul(4) / u64::from(self.beat_unit)).max(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchQuantizeGrid {
    Immediate,
    Beat,
    HalfBar,
    Bar1,
    Bar2,
    Bar4,
    Bar8,
}

impl LaunchQuantizeGrid {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Immediate => "立即触发",
            Self::Beat => "单拍边界",
            Self::HalfBar => "半小节边界",
            Self::Bar1 => "1 小节边界",
            Self::Bar2 => "2 小节边界",
            Self::Bar4 => "4 小节边界",
            Self::Bar8 => "8 小节边界",
        }
    }

    pub fn step_ticks(self, ppq: u32, signature: TimeSignature) -> u64 {
        let bar_ticks = signature.ticks_per_bar(ppq);
        match self {
            Self::Immediate => 0,
            Self::Beat => signature.ticks_per_beat(ppq),
            Self::HalfBar => (bar_ticks / 2).max(1),
            Self::Bar1 => bar_ticks,
            Self::Bar2 => bar_ticks.saturating_mul(2),
            Self::Bar4 => bar_ticks.saturating_mul(4),
            Self::Bar8 => bar_ticks.saturating_mul(8),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoRampCurve {
    StepImmediate,
    Linear,
    EqualPowerEaseInOut,
    SCurveSmooth,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoTransitionSpec {
    pub target_bpm: f64,
    pub ramp_beats: f64,
    pub curve: TempoRampCurve,
    pub max_delta_bpm_per_bar: f64,
}

impl TempoTransitionSpec {
    pub fn validate(&self) -> Result<(), SceneTempoGateError> {
        if !self.target_bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&self.target_bpm) {
            return Err(SceneTempoGateError::InvalidTempo(self.target_bpm));
        }
        if !self.ramp_beats.is_finite() || !(0.0..=128.0).contains(&self.ramp_beats) {
            return Err(SceneTempoGateError::InvalidRampBeats(self.ramp_beats));
        }
        if !self.max_delta_bpm_per_bar.is_finite() || self.max_delta_bpm_per_bar <= 0.0 {
            return Err(SceneTempoGateError::InvalidDeltaCap(
                self.max_delta_bpm_per_bar,
            ));
        }
        Ok(())
    }

    pub fn ramp_duration_ticks(&self, ppq: u32, signature: TimeSignature) -> u64 {
        if matches!(self.curve, TempoRampCurve::StepImmediate) || self.ramp_beats <= 0.0 {
            return 0;
        }
        let ticks_per_beat = signature.ticks_per_beat(ppq) as f64;
        (ticks_per_beat * self.ramp_beats).round().max(0.0) as u64
    }

    pub fn evaluate_bpm(&self, start_bpm: f64, ratio: f64) -> f64 {
        let clamped_ratio = if ratio.is_finite() {
            ratio.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let shaped = match self.curve {
            TempoRampCurve::StepImmediate => 1.0,
            TempoRampCurve::Linear => clamped_ratio,
            TempoRampCurve::EqualPowerEaseInOut => {
                let half_pi = std::f64::consts::FRAC_PI_2;
                let s = (clamped_ratio * half_pi).sin();
                s * s
            }
            TempoRampCurve::SCurveSmooth => {
                clamped_ratio * clamped_ratio * (3.0 - 2.0 * clamped_ratio)
            }
        };
        let interpolated = start_bpm + (self.target_bpm - start_bpm) * shaped;
        if interpolated.is_finite() {
            interpolated.clamp(MIN_BPM, MAX_BPM)
        } else {
            self.target_bpm.clamp(MIN_BPM, MAX_BPM)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneLaunchMode {
    SwitchImmediately,
    QueueAtBoundary,
    FollowActionAdvance,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneTempoGateSpec {
    pub scene_id: SceneId,
    pub name: String,
    pub signature: TimeSignature,
    pub quantize_grid: LaunchQuantizeGrid,
    pub tempo_transition: TempoTransitionSpec,
    pub launch_mode: SceneLaunchMode,
    pub follow_scene_id: Option<SceneId>,
    pub max_wait_bars: u16,
    pub allow_exact_boundary_fire: bool,
    pub require_bar_gate_ack: bool,
    pub locked_for_live_safety: bool,
}

impl SceneTempoGateSpec {
    pub fn validate(&self) -> Result<(), SceneTempoGateError> {
        if self.name.trim().is_empty() {
            return Err(SceneTempoGateError::EmptySceneName(self.scene_id));
        }
        TimeSignature::new(self.signature.beats_per_bar, self.signature.beat_unit)?;
        self.tempo_transition.validate()?;
        if self.max_wait_bars == 0 {
            return Err(SceneTempoGateError::InvalidWaitBars(self.scene_id));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneTempoGatePlan {
    pub ppq: u32,
    pub initial_bpm: f64,
    pub scenes: BTreeMap<SceneId, SceneTempoGateSpec>,
    pub pinned_scene_ids: BTreeSet<SceneId>,
}

impl SceneTempoGatePlan {
    pub fn new(ppq: u32, initial_bpm: f64) -> Result<Self, SceneTempoGateError> {
        if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
            return Err(SceneTempoGateError::InvalidPpq(ppq));
        }
        if !initial_bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&initial_bpm) {
            return Err(SceneTempoGateError::InvalidTempo(initial_bpm));
        }
        Ok(Self {
            ppq,
            initial_bpm,
            scenes: BTreeMap::new(),
            pinned_scene_ids: BTreeSet::new(),
        })
    }

    pub fn insert_scene(&mut self, spec: SceneTempoGateSpec) -> Result<(), SceneTempoGateError> {
        spec.validate()?;
        self.scenes.insert(spec.scene_id, spec);
        Ok(())
    }

    pub fn pin_scene(&mut self, scene_id: SceneId) -> Result<(), SceneTempoGateError> {
        if !self.scenes.contains_key(&scene_id) {
            return Err(SceneTempoGateError::SceneNotFound(scene_id));
        }
        self.pinned_scene_ids.insert(scene_id);
        Ok(())
    }

    pub fn validate_integrity(&self) -> Result<usize, SceneTempoGateError> {
        if !(MIN_PPQ..=MAX_PPQ).contains(&self.ppq) {
            return Err(SceneTempoGateError::InvalidPpq(self.ppq));
        }
        if !self.initial_bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&self.initial_bpm) {
            return Err(SceneTempoGateError::InvalidTempo(self.initial_bpm));
        }
        for (id, spec) in &self.scenes {
            if *id != spec.scene_id {
                return Err(SceneTempoGateError::SceneIdMismatch {
                    key: *id,
                    value: spec.scene_id,
                });
            }
            spec.validate()?;
            if let Some(follow_id) = spec.follow_scene_id
                && !self.scenes.contains_key(&follow_id)
            {
                return Err(SceneTempoGateError::BrokenFollowScene {
                    source: *id,
                    target: follow_id,
                });
            }
        }
        for pinned_id in &self.pinned_scene_ids {
            if !self.scenes.contains_key(pinned_id) {
                return Err(SceneTempoGateError::SceneNotFound(*pinned_id));
            }
        }
        Ok(self.scenes.len())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarGatePhase {
    Idle,
    ArmedWaitingBoundary,
    AwaitingAck,
    RampingTempo,
    ActiveOnScene,
    BlockedBySafetyLock,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarGateRejectReason {
    MissingScene,
    SafetyLocked,
    TempoJumpExceedsCap,
    TimeoutExceeded,
    InvalidAckRequest,
}

impl BarGateRejectReason {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::MissingScene => "未找到目标现场场景",
            Self::SafetyLocked => "目标场景已启用演出安全锁，已拒绝切换",
            Self::TempoJumpExceedsCap => "目标速度跃变超过单小节允许上限",
            Self::TimeoutExceeded => "等待小节边界超时，触发门控已取消",
            Self::InvalidAckRequest => "小节门控确认请求编号不匹配",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaunchRequest {
    pub request_id: u64,
    pub target_scene_id: SceneId,
    pub issued_at_tick: u64,
    pub override_grid: Option<LaunchQuantizeGrid>,
    pub force_bypass_safety_lock: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarGateDecision {
    pub request_id: u64,
    pub scene_id: SceneId,
    pub phase: BarGatePhase,
    pub scheduled_fire_tick: u64,
    pub wait_ticks: u64,
    pub start_bpm: f64,
    pub target_bpm: f64,
    pub ramp_duration_ticks: u64,
    pub reject_reason: Option<BarGateRejectReason>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarGateAuditEntry {
    pub request_id: u64,
    pub scene_id: SceneId,
    pub tick: u64,
    pub phase: BarGatePhase,
    pub bpm_snapshot: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarGateSummaryReport {
    pub total_scenes: usize,
    pub pinned_scenes: usize,
    pub safety_locked_scenes: usize,
    pub current_scene_id: Option<SceneId>,
    pub current_bpm: f64,
    pub current_tick: u64,
    pub phase: BarGatePhase,
    pub audit_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
struct PendingSceneLaunch {
    request_id: u64,
    scene_id: SceneId,
    issued_at_tick: u64,
    fire_tick: u64,
    deadline_tick: u64,
    start_bpm: f64,
    target_bpm: f64,
    ramp_start_tick: u64,
    ramp_duration_ticks: u64,
    require_ack: bool,
    acked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SceneTempoGateError {
    InvalidPpq(u32),
    InvalidTempo(f64),
    InvalidRampBeats(f64),
    InvalidDeltaCap(f64),
    InvalidTimeSignature {
        beats_per_bar: u8,
        beat_unit: u8,
        reason: String,
    },
    EmptySceneName(SceneId),
    InvalidWaitBars(SceneId),
    SceneNotFound(SceneId),
    SceneIdMismatch {
        key: SceneId,
        value: SceneId,
    },
    BrokenFollowScene {
        source: SceneId,
        target: SceneId,
    },
    BackwardTick {
        current: u64,
        requested: u64,
    },
}

impl fmt::Display for SceneTempoGateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(ppq) => {
                write!(
                    f,
                    "无效的每四分音符分辨率 {ppq}，允许范围为 {MIN_PPQ} 到 {MAX_PPQ}"
                )
            }
            Self::InvalidTempo(bpm) => {
                write!(
                    f,
                    "无效的速度值 {bpm} BPM，允许范围为 {MIN_BPM} 到 {MAX_BPM}"
                )
            }
            Self::InvalidRampBeats(beats) => {
                write!(f, "无效的速度过渡拍数 {beats}，允许范围为 0 到 128 拍")
            }
            Self::InvalidDeltaCap(cap) => {
                write!(f, "无效的单小节速度变化上限 {cap}，必须为有限正数")
            }
            Self::InvalidTimeSignature {
                beats_per_bar,
                beat_unit,
                reason,
            } => write!(f, "无效拍号 {beats_per_bar}/{beat_unit}：{reason}"),
            Self::EmptySceneName(id) => write!(f, "场景 {} 的名称不能为空", id.0),
            Self::InvalidWaitBars(id) => write!(f, "场景 {} 的最大等待小节数必须大于 0", id.0),
            Self::SceneNotFound(id) => write!(f, "未找到编号为 {} 的场景", id.0),
            Self::SceneIdMismatch { key, value } => {
                write!(f, "场景映射键 {} 与内部编号 {} 不一致", key.0, value.0)
            }
            Self::BrokenFollowScene { source, target } => {
                write!(f, "场景 {} 的后续联动目标 {} 不存在", source.0, target.0)
            }
            Self::BackwardTick { current, requested } => {
                write!(f, "时间刻度不可回退：当前 {current}，请求 {requested}")
            }
        }
    }
}

impl Error for SceneTempoGateError {}

pub fn next_quantized_tick(
    current_tick: u64,
    ppq: u32,
    signature: TimeSignature,
    grid: LaunchQuantizeGrid,
    allow_exact_boundary: bool,
) -> u64 {
    let step = grid.step_ticks(ppq, signature);
    if step == 0 {
        return current_tick;
    }
    let remainder = current_tick % step;
    if remainder == 0 {
        if allow_exact_boundary {
            current_tick
        } else {
            current_tick.saturating_add(step)
        }
    } else {
        current_tick.saturating_add(step - remainder)
    }
}

pub struct LiveSceneTempoBarGate {
    plan: SceneTempoGatePlan,
    current_scene_id: Option<SceneId>,
    current_bpm: f64,
    current_tick: u64,
    phase: BarGatePhase,
    pending: Option<PendingSceneLaunch>,
    audit_log: Vec<BarGateAuditEntry>,
    max_audit_entries: usize,
}

impl LiveSceneTempoBarGate {
    pub fn new(plan: SceneTempoGatePlan) -> Result<Self, SceneTempoGateError> {
        plan.validate_integrity()?;
        let initial_bpm = plan.initial_bpm;
        Ok(Self {
            plan,
            current_scene_id: None,
            current_bpm: initial_bpm,
            current_tick: 0,
            phase: BarGatePhase::Idle,
            pending: None,
            audit_log: Vec::new(),
            max_audit_entries: DEFAULT_MAX_AUDIT_ENTRIES,
        })
    }

    pub fn plan(&self) -> &SceneTempoGatePlan {
        &self.plan
    }

    pub fn current_scene_id(&self) -> Option<SceneId> {
        self.current_scene_id
    }

    pub fn current_bpm(&self) -> f64 {
        self.current_bpm
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn phase(&self) -> BarGatePhase {
        self.phase
    }

    pub fn audit_log(&self) -> &[BarGateAuditEntry] {
        &self.audit_log
    }

    pub fn has_pending_launch(&self) -> bool {
        self.pending.is_some()
    }

    pub fn validate_plan_integrity(&self) -> Result<usize, SceneTempoGateError> {
        self.plan.validate_integrity()
    }

    pub fn request_scene_launch(
        &mut self,
        request: LaunchRequest,
    ) -> Result<BarGateDecision, SceneTempoGateError> {
        if request.issued_at_tick < self.current_tick {
            return Err(SceneTempoGateError::BackwardTick {
                current: self.current_tick,
                requested: request.issued_at_tick,
            });
        }
        self.current_tick = request.issued_at_tick;

        let Some(spec) = self.plan.scenes.get(&request.target_scene_id).cloned() else {
            return Ok(BarGateDecision {
                request_id: request.request_id,
                scene_id: request.target_scene_id,
                phase: BarGatePhase::Cancelled,
                scheduled_fire_tick: request.issued_at_tick,
                wait_ticks: 0,
                start_bpm: self.current_bpm,
                target_bpm: self.current_bpm,
                ramp_duration_ticks: 0,
                reject_reason: Some(BarGateRejectReason::MissingScene),
                summary_zh: String::from(BarGateRejectReason::MissingScene.message_zh()),
            });
        };

        if spec.locked_for_live_safety && !request.force_bypass_safety_lock {
            self.phase = BarGatePhase::BlockedBySafetyLock;
            self.push_audit(
                request.request_id,
                spec.scene_id,
                request.issued_at_tick,
                BarGatePhase::BlockedBySafetyLock,
            );
            return Ok(BarGateDecision {
                request_id: request.request_id,
                scene_id: spec.scene_id,
                phase: BarGatePhase::BlockedBySafetyLock,
                scheduled_fire_tick: request.issued_at_tick,
                wait_ticks: 0,
                start_bpm: self.current_bpm,
                target_bpm: spec.tempo_transition.target_bpm,
                ramp_duration_ticks: 0,
                reject_reason: Some(BarGateRejectReason::SafetyLocked),
                summary_zh: format!(
                    "场景 {} 已锁定，拒绝在刻度 {} 触发",
                    spec.name, request.issued_at_tick
                ),
            });
        }

        let effective_grid = request.override_grid.unwrap_or(match spec.launch_mode {
            SceneLaunchMode::SwitchImmediately => LaunchQuantizeGrid::Immediate,
            SceneLaunchMode::QueueAtBoundary | SceneLaunchMode::FollowActionAdvance => {
                spec.quantize_grid
            }
        });

        let bar_ticks = spec.signature.ticks_per_bar(self.plan.ppq);
        let bpm_delta = (spec.tempo_transition.target_bpm - self.current_bpm).abs();
        let ramp_ticks = spec
            .tempo_transition
            .ramp_duration_ticks(self.plan.ppq, spec.signature);
        let estimated_bars = if ramp_ticks == 0 {
            1.0
        } else {
            (ramp_ticks as f64 / bar_ticks as f64).max(1.0)
        };
        let bpm_per_bar = bpm_delta / estimated_bars;
        if bpm_per_bar > spec.tempo_transition.max_delta_bpm_per_bar + 1e-9 {
            self.phase = BarGatePhase::Cancelled;
            self.push_audit(
                request.request_id,
                spec.scene_id,
                request.issued_at_tick,
                BarGatePhase::Cancelled,
            );
            return Ok(BarGateDecision {
                request_id: request.request_id,
                scene_id: spec.scene_id,
                phase: BarGatePhase::Cancelled,
                scheduled_fire_tick: request.issued_at_tick,
                wait_ticks: 0,
                start_bpm: self.current_bpm,
                target_bpm: spec.tempo_transition.target_bpm,
                ramp_duration_ticks: ramp_ticks,
                reject_reason: Some(BarGateRejectReason::TempoJumpExceedsCap),
                summary_zh: format!(
                    "场景 {} 速度变化 {:.2} BPM/小节，超过上限 {:.2} BPM/小节",
                    spec.name, bpm_per_bar, spec.tempo_transition.max_delta_bpm_per_bar
                ),
            });
        }

        let fire_tick = next_quantized_tick(
            request.issued_at_tick,
            self.plan.ppq,
            spec.signature,
            effective_grid,
            spec.allow_exact_boundary_fire,
        );
        let wait_ticks = fire_tick.saturating_sub(request.issued_at_tick);
        let max_wait_ticks = bar_ticks.saturating_mul(u64::from(spec.max_wait_bars));
        if wait_ticks > max_wait_ticks {
            self.phase = BarGatePhase::Cancelled;
            self.push_audit(
                request.request_id,
                spec.scene_id,
                request.issued_at_tick,
                BarGatePhase::Cancelled,
            );
            return Ok(BarGateDecision {
                request_id: request.request_id,
                scene_id: spec.scene_id,
                phase: BarGatePhase::Cancelled,
                scheduled_fire_tick: fire_tick,
                wait_ticks,
                start_bpm: self.current_bpm,
                target_bpm: spec.tempo_transition.target_bpm,
                ramp_duration_ticks: ramp_ticks,
                reject_reason: Some(BarGateRejectReason::TimeoutExceeded),
                summary_zh: format!(
                    "场景 {} 量化等待 {} 刻度超出上限 {} 刻度",
                    spec.name, wait_ticks, max_wait_ticks
                ),
            });
        }

        let deadline_tick = request.issued_at_tick.saturating_add(max_wait_ticks);
        let start_bpm = self.current_bpm;
        let target_bpm = spec.tempo_transition.target_bpm;

        let pending = PendingSceneLaunch {
            request_id: request.request_id,
            scene_id: spec.scene_id,
            issued_at_tick: request.issued_at_tick,
            fire_tick,
            deadline_tick,
            start_bpm,
            target_bpm,
            ramp_start_tick: fire_tick,
            ramp_duration_ticks: ramp_ticks,
            require_ack: spec.require_bar_gate_ack,
            acked: false,
        };

        self.pending = Some(pending);

        if fire_tick == request.issued_at_tick
            && !spec.require_bar_gate_ack
            && let Some(decision) = self.activate_pending_if_ready(request.issued_at_tick)
        {
            return Ok(decision);
        }

        let initial_phase = if fire_tick == request.issued_at_tick && spec.require_bar_gate_ack {
            BarGatePhase::AwaitingAck
        } else {
            BarGatePhase::ArmedWaitingBoundary
        };
        self.phase = initial_phase;
        self.push_audit(
            request.request_id,
            spec.scene_id,
            request.issued_at_tick,
            initial_phase,
        );

        Ok(BarGateDecision {
            request_id: request.request_id,
            scene_id: spec.scene_id,
            phase: initial_phase,
            scheduled_fire_tick: fire_tick,
            wait_ticks,
            start_bpm,
            target_bpm,
            ramp_duration_ticks: ramp_ticks,
            reject_reason: None,
            summary_zh: format!(
                "场景 {} 已按 {} 排队，计划刻度 {} 触发（等待 {} 刻度）",
                spec.name,
                effective_grid.label_zh(),
                fire_tick,
                wait_ticks
            ),
        })
    }

    pub fn acknowledge_bar_gate(
        &mut self,
        request_id: u64,
    ) -> Result<BarGateDecision, SceneTempoGateError> {
        let snapshot = match self.pending.as_mut() {
            None => {
                return Ok(BarGateDecision {
                    request_id,
                    scene_id: self.current_scene_id.unwrap_or(SceneId(0)),
                    phase: BarGatePhase::Cancelled,
                    scheduled_fire_tick: self.current_tick,
                    wait_ticks: 0,
                    start_bpm: self.current_bpm,
                    target_bpm: self.current_bpm,
                    ramp_duration_ticks: 0,
                    reject_reason: Some(BarGateRejectReason::InvalidAckRequest),
                    summary_zh: String::from(BarGateRejectReason::InvalidAckRequest.message_zh()),
                });
            }
            Some(pending) if pending.request_id != request_id => {
                let scene_id = pending.scene_id;
                let fire_tick = pending.fire_tick;
                let start_bpm = pending.start_bpm;
                let target_bpm = pending.target_bpm;
                let ramp_ticks = pending.ramp_duration_ticks;
                return Ok(BarGateDecision {
                    request_id,
                    scene_id,
                    phase: self.phase,
                    scheduled_fire_tick: fire_tick,
                    wait_ticks: fire_tick.saturating_sub(self.current_tick),
                    start_bpm,
                    target_bpm,
                    ramp_duration_ticks: ramp_ticks,
                    reject_reason: Some(BarGateRejectReason::InvalidAckRequest),
                    summary_zh: String::from(BarGateRejectReason::InvalidAckRequest.message_zh()),
                });
            }
            Some(pending) => {
                pending.acked = true;
                (
                    pending.scene_id,
                    pending.fire_tick,
                    pending.start_bpm,
                    pending.target_bpm,
                    pending.ramp_duration_ticks,
                )
            }
        };

        let (scene_id, fire_tick, start_bpm, target_bpm, ramp_ticks) = snapshot;
        let now = self.current_tick;
        if now >= fire_tick
            && let Some(decision) = self.activate_pending_if_ready(now)
        {
            return Ok(decision);
        }

        Ok(BarGateDecision {
            request_id,
            scene_id,
            phase: BarGatePhase::ArmedWaitingBoundary,
            scheduled_fire_tick: fire_tick,
            wait_ticks: fire_tick.saturating_sub(now),
            start_bpm,
            target_bpm,
            ramp_duration_ticks: ramp_ticks,
            reject_reason: None,
            summary_zh: format!("已确认小节门控请求 {request_id}，等待刻度 {fire_tick} 触发"),
        })
    }

    pub fn cancel_pending_launch(&mut self) -> Option<SceneId> {
        let pending = self.pending.take()?;
        self.phase = BarGatePhase::Cancelled;
        self.push_audit(
            pending.request_id,
            pending.scene_id,
            self.current_tick,
            BarGatePhase::Cancelled,
        );
        Some(pending.scene_id)
    }

    pub fn advance_to_tick(
        &mut self,
        tick: u64,
    ) -> Result<Option<BarGateDecision>, SceneTempoGateError> {
        if tick < self.current_tick {
            return Err(SceneTempoGateError::BackwardTick {
                current: self.current_tick,
                requested: tick,
            });
        }
        self.current_tick = tick;

        if let Some(decision) = self.activate_pending_if_ready(tick) {
            return Ok(Some(decision));
        }

        if let Some(ref pending) = self.pending
            && tick > pending.deadline_tick
            && pending.require_ack
            && !pending.acked
        {
            let expired = self.pending.take();
            if let Some(p) = expired {
                self.phase = BarGatePhase::Cancelled;
                self.push_audit(p.request_id, p.scene_id, tick, BarGatePhase::Cancelled);
                return Ok(Some(BarGateDecision {
                    request_id: p.request_id,
                    scene_id: p.scene_id,
                    phase: BarGatePhase::Cancelled,
                    scheduled_fire_tick: p.fire_tick,
                    wait_ticks: tick.saturating_sub(p.issued_at_tick),
                    start_bpm: p.start_bpm,
                    target_bpm: p.target_bpm,
                    ramp_duration_ticks: p.ramp_duration_ticks,
                    reject_reason: Some(BarGateRejectReason::TimeoutExceeded),
                    summary_zh: String::from(BarGateRejectReason::TimeoutExceeded.message_zh()),
                }));
            }
        }

        if self.phase == BarGatePhase::RampingTempo
            && let Some(completed) = self.pending.clone()
            && let Some(spec) = self.plan.scenes.get(&completed.scene_id).cloned()
        {
            let elapsed = tick.saturating_sub(completed.ramp_start_tick);
            if elapsed >= completed.ramp_duration_ticks || completed.ramp_duration_ticks == 0 {
                self.current_bpm = completed.target_bpm;
                self.pending = None;
                self.phase = BarGatePhase::ActiveOnScene;
                self.push_audit(
                    completed.request_id,
                    completed.scene_id,
                    tick,
                    BarGatePhase::ActiveOnScene,
                );
                return Ok(Some(BarGateDecision {
                    request_id: completed.request_id,
                    scene_id: completed.scene_id,
                    phase: BarGatePhase::ActiveOnScene,
                    scheduled_fire_tick: completed.fire_tick,
                    wait_ticks: completed.fire_tick.saturating_sub(completed.issued_at_tick),
                    start_bpm: completed.start_bpm,
                    target_bpm: completed.target_bpm,
                    ramp_duration_ticks: completed.ramp_duration_ticks,
                    reject_reason: None,
                    summary_zh: format!(
                        "场景 {} 已完成速度平滑过渡，稳定于 {:.2} BPM",
                        spec.name, self.current_bpm
                    ),
                }));
            } else {
                let ratio = elapsed as f64 / completed.ramp_duration_ticks as f64;
                self.current_bpm = spec
                    .tempo_transition
                    .evaluate_bpm(completed.start_bpm, ratio);
            }
        }

        Ok(None)
    }

    pub fn build_summary_report(&self) -> BarGateSummaryReport {
        let safety_locked_scenes = self
            .plan
            .scenes
            .values()
            .filter(|s| s.locked_for_live_safety)
            .count();
        BarGateSummaryReport {
            total_scenes: self.plan.scenes.len(),
            pinned_scenes: self.plan.pinned_scene_ids.len(),
            safety_locked_scenes,
            current_scene_id: self.current_scene_id,
            current_bpm: self.current_bpm,
            current_tick: self.current_tick,
            phase: self.phase,
            audit_count: self.audit_log.len(),
        }
    }

    fn activate_pending_if_ready(&mut self, tick: u64) -> Option<BarGateDecision> {
        let pending = self.pending.as_ref()?;
        if self.phase == BarGatePhase::RampingTempo || tick < pending.fire_tick {
            return None;
        }
        if pending.require_ack && !pending.acked {
            if self.phase != BarGatePhase::AwaitingAck {
                let req_id = pending.request_id;
                let scene_id = pending.scene_id;
                self.phase = BarGatePhase::AwaitingAck;
                self.push_audit(req_id, scene_id, tick, BarGatePhase::AwaitingAck);
            }
            return None;
        }

        let spec = self.plan.scenes.get(&pending.scene_id)?.clone();
        let active = pending.clone();
        self.current_scene_id = Some(active.scene_id);
        let wait_ticks = active.fire_tick.saturating_sub(active.issued_at_tick);

        if active.ramp_duration_ticks == 0 {
            self.current_bpm = active.target_bpm;
            self.pending = None;
            self.phase = BarGatePhase::ActiveOnScene;
            self.push_audit(
                active.request_id,
                active.scene_id,
                tick,
                BarGatePhase::ActiveOnScene,
            );
            Some(BarGateDecision {
                request_id: active.request_id,
                scene_id: active.scene_id,
                phase: BarGatePhase::ActiveOnScene,
                scheduled_fire_tick: active.fire_tick,
                wait_ticks,
                start_bpm: active.start_bpm,
                target_bpm: active.target_bpm,
                ramp_duration_ticks: 0,
                reject_reason: None,
                summary_zh: format!(
                    "场景 {} 已在刻度 {} 触发，速度切换为 {:.2} BPM",
                    spec.name, tick, self.current_bpm
                ),
            })
        } else {
            let elapsed = tick.saturating_sub(active.ramp_start_tick);
            let ratio = (elapsed as f64 / active.ramp_duration_ticks as f64).clamp(0.0, 1.0);
            self.current_bpm = spec.tempo_transition.evaluate_bpm(active.start_bpm, ratio);
            self.phase = BarGatePhase::RampingTempo;
            self.push_audit(
                active.request_id,
                active.scene_id,
                tick,
                BarGatePhase::RampingTempo,
            );
            Some(BarGateDecision {
                request_id: active.request_id,
                scene_id: active.scene_id,
                phase: BarGatePhase::RampingTempo,
                scheduled_fire_tick: active.fire_tick,
                wait_ticks,
                start_bpm: active.start_bpm,
                target_bpm: active.target_bpm,
                ramp_duration_ticks: active.ramp_duration_ticks,
                reject_reason: None,
                summary_zh: format!(
                    "场景 {} 已在刻度 {} 触发，开始平滑过渡至 {:.2} BPM",
                    spec.name, tick, active.target_bpm
                ),
            })
        }
    }

    fn push_audit(&mut self, request_id: u64, scene_id: SceneId, tick: u64, phase: BarGatePhase) {
        if self.audit_log.len() >= self.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(BarGateAuditEntry {
            request_id,
            scene_id,
            tick,
            phase,
            bpm_snapshot: self.current_bpm,
        });
    }
}

#[cfg(test)]
mod tests;
