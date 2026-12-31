use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const SUBNORMAL_FLUSH_THRESHOLD: f64 = 1e-24;
pub const DEFAULT_RETURN_DURATION_MS: f64 = 150.0;
pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
pub const DEFAULT_MAX_PASS_SAMPLES: usize = 16_384;
pub const DEFAULT_MAX_HISTORY_DEPTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum AutoRecordMode {
    Off,
    #[default]
    Read,
    Write,
    Touch,
    Latch,
    Trim,
}

impl AutoRecordMode {
    pub const ALL: [AutoRecordMode; 6] = [
        AutoRecordMode::Off,
        AutoRecordMode::Read,
        AutoRecordMode::Write,
        AutoRecordMode::Touch,
        AutoRecordMode::Latch,
        AutoRecordMode::Trim,
    ];

    pub fn code(self) -> &'static str {
        match self {
            AutoRecordMode::Off => "off",
            AutoRecordMode::Read => "read",
            AutoRecordMode::Write => "write",
            AutoRecordMode::Touch => "touch",
            AutoRecordMode::Latch => "latch",
            AutoRecordMode::Trim => "trim",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            AutoRecordMode::Off => "关闭",
            AutoRecordMode::Read => "读取",
            AutoRecordMode::Write => "覆写",
            AutoRecordMode::Touch => "轻触",
            AutoRecordMode::Latch => "锁定",
            AutoRecordMode::Trim => "微调",
        }
    }

    pub fn allows_playback_read(self) -> bool {
        !matches!(self, AutoRecordMode::Off)
    }

    pub fn allows_write_capture(self) -> bool {
        matches!(
            self,
            AutoRecordMode::Write
                | AutoRecordMode::Touch
                | AutoRecordMode::Latch
                | AutoRecordMode::Trim
        )
    }

    pub fn is_relative_trim(self) -> bool {
        matches!(self, AutoRecordMode::Trim)
    }

    pub fn idle_phase(self) -> AutoWritePhase {
        match self {
            AutoRecordMode::Off => AutoWritePhase::Bypassed,
            AutoRecordMode::Read => AutoWritePhase::Reading,
            AutoRecordMode::Write | AutoRecordMode::Touch | AutoRecordMode::Latch => {
                AutoWritePhase::ArmedIdle
            }
            AutoRecordMode::Trim => AutoWritePhase::TrimIdle,
        }
    }
}

impl fmt::Display for AutoRecordMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum AutoWritePhase {
    Bypassed,
    #[default]
    Reading,
    ArmedIdle,
    Writing,
    ReturningToLane,
    LatchedWriting,
    TrimIdle,
    TrimWriting,
}

impl AutoWritePhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            AutoWritePhase::Bypassed => "已旁路",
            AutoWritePhase::Reading => "读取中",
            AutoWritePhase::ArmedIdle => "待命就绪",
            AutoWritePhase::Writing => "写入中",
            AutoWritePhase::ReturningToLane => "回退包络中",
            AutoWritePhase::LatchedWriting => "锁存写入中",
            AutoWritePhase::TrimIdle => "微调待命",
            AutoWritePhase::TrimWriting => "微调写入中",
        }
    }

    pub fn is_capturing(self) -> bool {
        matches!(
            self,
            AutoWritePhase::Writing
                | AutoWritePhase::ReturningToLane
                | AutoWritePhase::LatchedWriting
                | AutoWritePhase::TrimWriting
        )
    }
}

impl fmt::Display for AutoWritePhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutoEventKind {
    PlaybackStarted,
    PlaybackStopped,
    LoopWrapped,
    FaderTouched,
    FaderMoved,
    FaderReleased,
    ReturnCompleted,
    ModeChanged,
    CancelPass,
}

impl AutoEventKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            AutoEventKind::PlaybackStarted => "开始播放",
            AutoEventKind::PlaybackStopped => "停止播放",
            AutoEventKind::LoopWrapped => "循环回绕",
            AutoEventKind::FaderTouched => "触摸推子",
            AutoEventKind::FaderMoved => "移动推子",
            AutoEventKind::FaderReleased => "释放推子",
            AutoEventKind::ReturnCompleted => "回退完成",
            AutoEventKind::ModeChanged => "切换模式",
            AutoEventKind::CancelPass => "取消录制",
        }
    }
}

impl fmt::Display for AutoEventKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AutoModeEvent {
    PlaybackStarted,
    PlaybackStopped,
    LoopWrapped,
    FaderTouched { value: f64 },
    FaderMoved { value: f64 },
    FaderReleased,
    ReturnCompleted,
    ModeChanged { target: AutoRecordMode },
    CancelPass,
}

impl AutoModeEvent {
    pub fn kind(self) -> AutoEventKind {
        match self {
            AutoModeEvent::PlaybackStarted => AutoEventKind::PlaybackStarted,
            AutoModeEvent::PlaybackStopped => AutoEventKind::PlaybackStopped,
            AutoModeEvent::LoopWrapped => AutoEventKind::LoopWrapped,
            AutoModeEvent::FaderTouched { .. } => AutoEventKind::FaderTouched,
            AutoModeEvent::FaderMoved { .. } => AutoEventKind::FaderMoved,
            AutoModeEvent::FaderReleased => AutoEventKind::FaderReleased,
            AutoModeEvent::ReturnCompleted => AutoEventKind::ReturnCompleted,
            AutoModeEvent::ModeChanged { .. } => AutoEventKind::ModeChanged,
            AutoModeEvent::CancelPass => AutoEventKind::CancelPass,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionAction {
    NoOp,
    FollowLane,
    BeginWritePass,
    AppendSample,
    BeginReturnSlope,
    HoldLastValue,
    CommitPass,
    CommitPassAndFallback,
    DiscardPass,
    ApplyTrimOffset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransitionRule {
    pub mode: AutoRecordMode,
    pub from: AutoWritePhase,
    pub event: AutoEventKind,
    pub to: AutoWritePhase,
    pub action: TransitionAction,
    pub description: &'static str,
}

pub fn transition_table() -> Vec<TransitionRule> {
    vec![
        TransitionRule {
            mode: AutoRecordMode::Off,
            from: AutoWritePhase::Bypassed,
            event: AutoEventKind::PlaybackStarted,
            to: AutoWritePhase::Bypassed,
            action: TransitionAction::NoOp,
            description: "关闭模式下播放保持旁路",
        },
        TransitionRule {
            mode: AutoRecordMode::Off,
            from: AutoWritePhase::Bypassed,
            event: AutoEventKind::FaderMoved,
            to: AutoWritePhase::Bypassed,
            action: TransitionAction::NoOp,
            description: "关闭模式下推子移动不触发录制",
        },
        TransitionRule {
            mode: AutoRecordMode::Read,
            from: AutoWritePhase::Reading,
            event: AutoEventKind::PlaybackStarted,
            to: AutoWritePhase::Reading,
            action: TransitionAction::FollowLane,
            description: "读取模式下播放严格跟随包络",
        },
        TransitionRule {
            mode: AutoRecordMode::Read,
            from: AutoWritePhase::Reading,
            event: AutoEventKind::FaderTouched,
            to: AutoWritePhase::Reading,
            action: TransitionAction::FollowLane,
            description: "读取模式下触摸推子不写入包络",
        },
        TransitionRule {
            mode: AutoRecordMode::Read,
            from: AutoWritePhase::Reading,
            event: AutoEventKind::FaderReleased,
            to: AutoWritePhase::Reading,
            action: TransitionAction::FollowLane,
            description: "读取模式下释放推子立即恢复跟随包络",
        },
        TransitionRule {
            mode: AutoRecordMode::Write,
            from: AutoWritePhase::ArmedIdle,
            event: AutoEventKind::PlaybackStarted,
            to: AutoWritePhase::Writing,
            action: TransitionAction::BeginWritePass,
            description: "覆写模式下播放启动即开始连续覆写",
        },
        TransitionRule {
            mode: AutoRecordMode::Write,
            from: AutoWritePhase::Writing,
            event: AutoEventKind::FaderTouched,
            to: AutoWritePhase::Writing,
            action: TransitionAction::AppendSample,
            description: "覆写模式下触摸推子继续记录新值",
        },
        TransitionRule {
            mode: AutoRecordMode::Write,
            from: AutoWritePhase::Writing,
            event: AutoEventKind::FaderMoved,
            to: AutoWritePhase::Writing,
            action: TransitionAction::AppendSample,
            description: "覆写模式下移动推子连续采样",
        },
        TransitionRule {
            mode: AutoRecordMode::Write,
            from: AutoWritePhase::Writing,
            event: AutoEventKind::FaderReleased,
            to: AutoWritePhase::Writing,
            action: TransitionAction::HoldLastValue,
            description: "覆写模式下释放推子保持最后值继续覆写",
        },
        TransitionRule {
            mode: AutoRecordMode::Write,
            from: AutoWritePhase::Writing,
            event: AutoEventKind::PlaybackStopped,
            to: AutoWritePhase::ArmedIdle,
            action: TransitionAction::CommitPassAndFallback,
            description: "覆写模式停止播放时提交并按策略回退模式",
        },
        TransitionRule {
            mode: AutoRecordMode::Write,
            from: AutoWritePhase::Writing,
            event: AutoEventKind::LoopWrapped,
            to: AutoWritePhase::ArmedIdle,
            action: TransitionAction::CommitPassAndFallback,
            description: "覆写模式循环回绕时提交并按策略回退模式",
        },
        TransitionRule {
            mode: AutoRecordMode::Write,
            from: AutoWritePhase::Writing,
            event: AutoEventKind::CancelPass,
            to: AutoWritePhase::ArmedIdle,
            action: TransitionAction::DiscardPass,
            description: "覆写模式取消当前录制并丢弃临时缓冲",
        },
        TransitionRule {
            mode: AutoRecordMode::Touch,
            from: AutoWritePhase::ArmedIdle,
            event: AutoEventKind::PlaybackStarted,
            to: AutoWritePhase::Reading,
            action: TransitionAction::FollowLane,
            description: "轻触模式未触摸播放时跟随已有包络",
        },
        TransitionRule {
            mode: AutoRecordMode::Touch,
            from: AutoWritePhase::Reading,
            event: AutoEventKind::FaderTouched,
            to: AutoWritePhase::Writing,
            action: TransitionAction::BeginWritePass,
            description: "轻触模式触摸推子立即切入写入",
        },
        TransitionRule {
            mode: AutoRecordMode::Touch,
            from: AutoWritePhase::Writing,
            event: AutoEventKind::FaderMoved,
            to: AutoWritePhase::Writing,
            action: TransitionAction::AppendSample,
            description: "轻触模式拖拽推子持续记录轨迹",
        },
        TransitionRule {
            mode: AutoRecordMode::Touch,
            from: AutoWritePhase::Writing,
            event: AutoEventKind::FaderReleased,
            to: AutoWritePhase::ReturningToLane,
            action: TransitionAction::BeginReturnSlope,
            description: "轻触模式释放推子按斜率回退至原包络",
        },
        TransitionRule {
            mode: AutoRecordMode::Touch,
            from: AutoWritePhase::ReturningToLane,
            event: AutoEventKind::FaderTouched,
            to: AutoWritePhase::Writing,
            action: TransitionAction::AppendSample,
            description: "回退途中再次触摸推子立即恢复写入",
        },
        TransitionRule {
            mode: AutoRecordMode::Touch,
            from: AutoWritePhase::ReturningToLane,
            event: AutoEventKind::ReturnCompleted,
            to: AutoWritePhase::Reading,
            action: TransitionAction::CommitPass,
            description: "轻触模式回退完成后提交并恢复读取",
        },
        TransitionRule {
            mode: AutoRecordMode::Touch,
            from: AutoWritePhase::Writing,
            event: AutoEventKind::PlaybackStopped,
            to: AutoWritePhase::ArmedIdle,
            action: TransitionAction::CommitPass,
            description: "轻触模式停止播放时自动提交当前段落",
        },
        TransitionRule {
            mode: AutoRecordMode::Touch,
            from: AutoWritePhase::ReturningToLane,
            event: AutoEventKind::PlaybackStopped,
            to: AutoWritePhase::ArmedIdle,
            action: TransitionAction::CommitPass,
            description: "轻触模式回退期间停止播放时自动提交",
        },
        TransitionRule {
            mode: AutoRecordMode::Touch,
            from: AutoWritePhase::Writing,
            event: AutoEventKind::LoopWrapped,
            to: AutoWritePhase::Reading,
            action: TransitionAction::CommitPass,
            description: "轻触模式循环回绕时提交并回归读取",
        },
        TransitionRule {
            mode: AutoRecordMode::Latch,
            from: AutoWritePhase::ArmedIdle,
            event: AutoEventKind::PlaybackStarted,
            to: AutoWritePhase::Reading,
            action: TransitionAction::FollowLane,
            description: "锁定模式未触摸播放时跟随已有包络",
        },
        TransitionRule {
            mode: AutoRecordMode::Latch,
            from: AutoWritePhase::Reading,
            event: AutoEventKind::FaderTouched,
            to: AutoWritePhase::LatchedWriting,
            action: TransitionAction::BeginWritePass,
            description: "锁定模式触摸推子后进入锁存写入",
        },
        TransitionRule {
            mode: AutoRecordMode::Latch,
            from: AutoWritePhase::LatchedWriting,
            event: AutoEventKind::FaderMoved,
            to: AutoWritePhase::LatchedWriting,
            action: TransitionAction::AppendSample,
            description: "锁定模式移动推子持续记录新值",
        },
        TransitionRule {
            mode: AutoRecordMode::Latch,
            from: AutoWritePhase::LatchedWriting,
            event: AutoEventKind::FaderReleased,
            to: AutoWritePhase::LatchedWriting,
            action: TransitionAction::HoldLastValue,
            description: "锁定模式释放推子后保持最后值继续覆写",
        },
        TransitionRule {
            mode: AutoRecordMode::Latch,
            from: AutoWritePhase::LatchedWriting,
            event: AutoEventKind::PlaybackStopped,
            to: AutoWritePhase::ArmedIdle,
            action: TransitionAction::CommitPass,
            description: "锁定模式停止播放时提交并解除锁存",
        },
        TransitionRule {
            mode: AutoRecordMode::Latch,
            from: AutoWritePhase::LatchedWriting,
            event: AutoEventKind::LoopWrapped,
            to: AutoWritePhase::Reading,
            action: TransitionAction::CommitPass,
            description: "锁定模式循环回绕时提交并解除锁存",
        },
        TransitionRule {
            mode: AutoRecordMode::Trim,
            from: AutoWritePhase::TrimIdle,
            event: AutoEventKind::PlaybackStarted,
            to: AutoWritePhase::TrimIdle,
            action: TransitionAction::FollowLane,
            description: "微调模式播放未触摸时按现有包络叠加零偏移",
        },
        TransitionRule {
            mode: AutoRecordMode::Trim,
            from: AutoWritePhase::TrimIdle,
            event: AutoEventKind::FaderTouched,
            to: AutoWritePhase::TrimWriting,
            action: TransitionAction::BeginWritePass,
            description: "微调模式触摸推子开始记录相对偏移",
        },
        TransitionRule {
            mode: AutoRecordMode::Trim,
            from: AutoWritePhase::TrimWriting,
            event: AutoEventKind::FaderMoved,
            to: AutoWritePhase::TrimWriting,
            action: TransitionAction::ApplyTrimOffset,
            description: "微调模式移动推子累加相对偏移量",
        },
        TransitionRule {
            mode: AutoRecordMode::Trim,
            from: AutoWritePhase::TrimWriting,
            event: AutoEventKind::FaderReleased,
            to: AutoWritePhase::ReturningToLane,
            action: TransitionAction::BeginReturnSlope,
            description: "微调模式释放推子按斜率回退偏移至零",
        },
        TransitionRule {
            mode: AutoRecordMode::Trim,
            from: AutoWritePhase::ReturningToLane,
            event: AutoEventKind::ReturnCompleted,
            to: AutoWritePhase::TrimIdle,
            action: TransitionAction::CommitPass,
            description: "微调模式偏移回退完成后提交并回到微调待命",
        },
        TransitionRule {
            mode: AutoRecordMode::Trim,
            from: AutoWritePhase::TrimWriting,
            event: AutoEventKind::PlaybackStopped,
            to: AutoWritePhase::TrimIdle,
            action: TransitionAction::CommitPass,
            description: "微调模式停止播放时自动提交偏移记录",
        },
        TransitionRule {
            mode: AutoRecordMode::Trim,
            from: AutoWritePhase::ReturningToLane,
            event: AutoEventKind::PlaybackStopped,
            to: AutoWritePhase::TrimIdle,
            action: TransitionAction::CommitPass,
            description: "微调模式回退期间停止播放时提交偏移记录",
        },
    ]
}

pub fn lookup_transition(
    mode: AutoRecordMode,
    from: AutoWritePhase,
    event: AutoEventKind,
) -> Option<TransitionRule> {
    transition_table()
        .into_iter()
        .find(|rule| rule.mode == mode && rule.from == from && rule.event == event)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReturnSlopeCurve {
    Linear,
    #[default]
    Exponential,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReturnSlopeSpec {
    pub duration_ms: f64,
    pub sample_rate_hz: f64,
    pub curve: ReturnSlopeCurve,
}

impl Default for ReturnSlopeSpec {
    fn default() -> Self {
        Self {
            duration_ms: DEFAULT_RETURN_DURATION_MS,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            curve: ReturnSlopeCurve::Exponential,
        }
    }
}

impl ReturnSlopeSpec {
    pub fn new(
        duration_ms: f64,
        sample_rate_hz: f64,
        curve: ReturnSlopeCurve,
    ) -> Result<Self, AutoRecordError> {
        if !duration_ms.is_finite() || duration_ms < 0.0 || duration_ms > 10_000.0 {
            return Err(AutoRecordError::InvalidReturnDuration { duration_ms });
        }
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 || sample_rate_hz > 384_000.0 {
            return Err(AutoRecordError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            duration_ms,
            sample_rate_hz,
            curve,
        })
    }

    pub fn total_frames(&self) -> u64 {
        let frames = (self.duration_ms * self.sample_rate_hz / 1000.0).round();
        if !frames.is_finite() || frames <= 0.0 {
            0
        } else {
            frames as u64
        }
    }

    pub fn evaluate_blend(&self, elapsed_frames: u64) -> f64 {
        let total = self.total_frames();
        if total == 0 || elapsed_frames >= total {
            return 1.0;
        }
        let t = (elapsed_frames as f64 / total as f64).clamp(0.0, 1.0);
        let shaped = match self.curve {
            ReturnSlopeCurve::Linear => t,
            ReturnSlopeCurve::Exponential => 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t),
            ReturnSlopeCurve::SCurve => t * t * (3.0 - 2.0 * t),
        };
        flush_subnormal(shaped.clamp(0.0, 1.0))
    }

    pub fn evaluate_value(&self, from_value: f64, target_value: f64, elapsed_frames: u64) -> f64 {
        let start = if from_value.is_finite() {
            from_value
        } else {
            0.0
        };
        let target = if target_value.is_finite() {
            target_value
        } else {
            start
        };
        let blend = self.evaluate_blend(elapsed_frames);
        flush_subnormal(start + (target - start) * blend)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReturnSlopeState {
    pub start_value: f64,
    pub target_value: f64,
    pub elapsed_frames: u64,
    pub spec: ReturnSlopeSpec,
}

impl ReturnSlopeState {
    pub fn new(start_value: f64, target_value: f64, spec: ReturnSlopeSpec) -> Self {
        Self {
            start_value: flush_subnormal(if start_value.is_finite() {
                start_value
            } else {
                0.0
            }),
            target_value: flush_subnormal(if target_value.is_finite() {
                target_value
            } else {
                0.0
            }),
            elapsed_frames: 0,
            spec,
        }
    }

    pub fn is_complete(&self) -> bool {
        self.elapsed_frames >= self.spec.total_frames()
    }

    pub fn step(&mut self, frames: u64, current_lane_value: f64) -> (f64, bool) {
        if current_lane_value.is_finite() {
            self.target_value = flush_subnormal(current_lane_value);
        }
        self.elapsed_frames = self.elapsed_frames.saturating_add(frames);
        let value =
            self.spec
                .evaluate_value(self.start_value, self.target_value, self.elapsed_frames);
        let complete = self.is_complete();
        (value, complete)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPointSample {
    pub tick: u64,
    pub value: f64,
    pub is_touch_edge: bool,
}

impl AutomationPointSample {
    pub fn new(tick: u64, value: f64, is_touch_edge: bool) -> Self {
        Self {
            tick,
            value: flush_subnormal(if value.is_finite() { value } else { 0.0 }),
            is_touch_edge,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UndoSnapshot {
    pub pass_id: u64,
    pub mode: AutoRecordMode,
    pub before_points: Vec<AutomationPointSample>,
    pub after_points: Vec<AutomationPointSample>,
    pub recorded_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommitReceipt {
    pub pass_id: u64,
    pub mode: AutoRecordMode,
    pub committed_points: usize,
    pub fallback_mode: Option<AutoRecordMode>,
    pub snapshot: UndoSnapshot,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WritePassBuffer {
    pub pass_id: u64,
    pub mode: AutoRecordMode,
    pub start_tick: u64,
    pub samples: Vec<AutomationPointSample>,
    pub before_snapshot: Vec<AutomationPointSample>,
    pub max_samples: usize,
}

impl WritePassBuffer {
    pub fn new(
        pass_id: u64,
        mode: AutoRecordMode,
        start_tick: u64,
        before_snapshot: Vec<AutomationPointSample>,
        max_samples: usize,
    ) -> Self {
        Self {
            pass_id,
            mode,
            start_tick,
            samples: Vec::new(),
            before_snapshot,
            max_samples,
        }
    }

    pub fn push_sample(&mut self, sample: AutomationPointSample) -> Result<(), AutoRecordError> {
        if self.samples.len() >= self.max_samples {
            return Err(AutoRecordError::PassOverflow {
                limit: self.max_samples,
            });
        }
        if let Some(last) = self.samples.last_mut()
            && last.tick == sample.tick
        {
            last.value = sample.value;
            last.is_touch_edge = last.is_touch_edge || sample.is_touch_edge;
            return Ok(());
        }
        self.samples.push(sample);
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn merge_into_lane(&self, min_value: f64, max_value: f64) -> Vec<AutomationPointSample> {
        let mut by_tick: BTreeMap<u64, AutomationPointSample> = BTreeMap::new();
        for point in &self.before_snapshot {
            let clamped = clamp_sanitized(point.value, min_value, min_value, max_value);
            by_tick.insert(
                point.tick,
                AutomationPointSample::new(point.tick, clamped, point.is_touch_edge),
            );
        }
        if let (Some(first), Some(last)) = (self.samples.first(), self.samples.last()) {
            let lo = first.tick;
            let hi = last.tick;
            by_tick.retain(|tick, _| *tick < lo || *tick > hi);
        }
        for sample in &self.samples {
            let clamped = clamp_sanitized(sample.value, min_value, min_value, max_value);
            by_tick.insert(
                sample.tick,
                AutomationPointSample::new(sample.tick, clamped, sample.is_touch_edge),
            );
        }
        by_tick.into_values().collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommitHistory {
    undo_stack: Vec<UndoSnapshot>,
    redo_stack: Vec<UndoSnapshot>,
    max_depth: usize,
}

impl CommitHistory {
    pub fn new(max_depth: usize) -> Result<Self, AutoRecordError> {
        if max_depth == 0 {
            return Err(AutoRecordError::InvalidHistoryDepth);
        }
        Ok(Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth,
        })
    }

    pub fn push_commit(&mut self, snapshot: UndoSnapshot) {
        if self.undo_stack.len() >= self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snapshot);
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> Option<UndoSnapshot> {
        let snapshot = self.undo_stack.pop()?;
        self.redo_stack.push(snapshot.clone());
        Some(snapshot)
    }

    pub fn redo(&mut self) -> Option<UndoSnapshot> {
        let snapshot = self.redo_stack.pop()?;
        self.undo_stack.push(snapshot.clone());
        Some(snapshot)
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoCommitPolicy {
    pub write_stop_fallback: Option<AutoRecordMode>,
    pub commit_on_loop_wrap: bool,
    pub max_pass_samples: usize,
    pub max_history_depth: usize,
    pub min_value: f64,
    pub max_value: f64,
}

impl Default for AutoCommitPolicy {
    fn default() -> Self {
        Self {
            write_stop_fallback: Some(AutoRecordMode::Touch),
            commit_on_loop_wrap: true,
            max_pass_samples: DEFAULT_MAX_PASS_SAMPLES,
            max_history_depth: DEFAULT_MAX_HISTORY_DEPTH,
            min_value: 0.0,
            max_value: 1.0,
        }
    }
}

impl AutoCommitPolicy {
    pub fn validate(&self) -> Result<(), AutoRecordError> {
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(AutoRecordError::InvalidValueRange {
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        if self.max_pass_samples == 0 {
            return Err(AutoRecordError::InvalidPassCapacity);
        }
        if self.max_history_depth == 0 {
            return Err(AutoRecordError::InvalidHistoryDepth);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionOutcome {
    pub mode: AutoRecordMode,
    pub phase: AutoWritePhase,
    pub action: TransitionAction,
    pub output_value: f64,
    pub committed: Option<CommitReceipt>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutoRecordMachine {
    mode: AutoRecordMode,
    phase: AutoWritePhase,
    is_playing: bool,
    is_touched: bool,
    active_value: f64,
    trim_offset: f64,
    lane_points: Vec<AutomationPointSample>,
    active_pass: Option<WritePassBuffer>,
    return_state: Option<ReturnSlopeState>,
    return_spec: ReturnSlopeSpec,
    policy: AutoCommitPolicy,
    history: CommitHistory,
    next_pass_id: u64,
}

impl AutoRecordMachine {
    pub fn new(
        initial_mode: AutoRecordMode,
        initial_value: f64,
        lane_points: Vec<AutomationPointSample>,
        return_spec: ReturnSlopeSpec,
        policy: AutoCommitPolicy,
    ) -> Result<Self, AutoRecordError> {
        policy.validate()?;
        let history = CommitHistory::new(policy.max_history_depth)?;
        let sanitized = clamp_sanitized(
            initial_value,
            policy.min_value,
            policy.min_value,
            policy.max_value,
        );
        Ok(Self {
            mode: initial_mode,
            phase: initial_mode.idle_phase(),
            is_playing: false,
            is_touched: false,
            active_value: sanitized,
            trim_offset: 0.0,
            lane_points,
            active_pass: None,
            return_state: None,
            return_spec,
            policy,
            history,
            next_pass_id: 1,
        })
    }

    pub fn mode(&self) -> AutoRecordMode {
        self.mode
    }

    pub fn phase(&self) -> AutoWritePhase {
        self.phase
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing
    }

    pub fn is_touched(&self) -> bool {
        self.is_touched
    }

    pub fn trim_offset(&self) -> f64 {
        self.trim_offset
    }

    pub fn lane_points(&self) -> &[AutomationPointSample] {
        &self.lane_points
    }

    pub fn history(&self) -> &CommitHistory {
        &self.history
    }

    pub fn undo_last_commit(&mut self) -> Option<UndoSnapshot> {
        let snapshot = self.history.undo()?;
        self.lane_points = snapshot.before_points.clone();
        Some(snapshot)
    }

    pub fn redo_last_commit(&mut self) -> Option<UndoSnapshot> {
        let snapshot = self.history.redo()?;
        self.lane_points = snapshot.after_points.clone();
        Some(snapshot)
    }

    pub fn advance_return_slope(
        &mut self,
        tick: u64,
        frames: u64,
        lane_value: f64,
    ) -> Result<TransitionOutcome, AutoRecordError> {
        let safe_lane = clamp_sanitized(
            lane_value,
            self.active_value,
            self.policy.min_value,
            self.policy.max_value,
        );
        let Some(mut slope) = self.return_state else {
            return Ok(TransitionOutcome {
                mode: self.mode,
                phase: self.phase,
                action: TransitionAction::NoOp,
                output_value: if self.mode.is_relative_trim() {
                    clamp_sanitized(
                        safe_lane + self.trim_offset,
                        safe_lane,
                        self.policy.min_value,
                        self.policy.max_value,
                    )
                } else {
                    safe_lane
                },
                committed: None,
            });
        };
        let target = if self.mode.is_relative_trim() {
            0.0
        } else {
            safe_lane
        };
        let (blended, complete) = slope.step(frames, target);
        if self.mode.is_relative_trim() {
            self.trim_offset = flush_subnormal(blended);
            let combined = clamp_sanitized(
                safe_lane + self.trim_offset,
                safe_lane,
                self.policy.min_value,
                self.policy.max_value,
            );
            self.active_value = combined;
            self.record_sample(tick, combined, complete)?;
        } else {
            let clamped = clamp_sanitized(
                blended,
                safe_lane,
                self.policy.min_value,
                self.policy.max_value,
            );
            self.active_value = clamped;
            self.record_sample(tick, clamped, complete)?;
        }
        if complete {
            self.return_state = None;
            return self.apply_event(tick, safe_lane, AutoModeEvent::ReturnCompleted);
        }
        self.return_state = Some(slope);
        Ok(TransitionOutcome {
            mode: self.mode,
            phase: self.phase,
            action: TransitionAction::AppendSample,
            output_value: self.active_value,
            committed: None,
        })
    }

    pub fn apply_event(
        &mut self,
        tick: u64,
        lane_value: f64,
        event: AutoModeEvent,
    ) -> Result<TransitionOutcome, AutoRecordError> {
        let safe_lane = clamp_sanitized(
            lane_value,
            self.active_value,
            self.policy.min_value,
            self.policy.max_value,
        );

        if let AutoModeEvent::ModeChanged { target } = event {
            let committed = self.commit_active_pass(None);
            self.mode = target;
            self.return_state = None;
            self.trim_offset = 0.0;
            self.is_touched = false;
            self.phase = if self.is_playing && target == AutoRecordMode::Touch {
                AutoWritePhase::Reading
            } else if self.is_playing && target == AutoRecordMode::Latch {
                AutoWritePhase::Reading
            } else {
                target.idle_phase()
            };
            return Ok(TransitionOutcome {
                mode: self.mode,
                phase: self.phase,
                action: if committed.is_some() {
                    TransitionAction::CommitPass
                } else {
                    TransitionAction::NoOp
                },
                output_value: safe_lane,
                committed,
            });
        }

        if matches!(event, AutoModeEvent::PlaybackStopped) && !self.is_playing {
            return Ok(TransitionOutcome {
                mode: self.mode,
                phase: self.phase,
                action: TransitionAction::NoOp,
                output_value: safe_lane,
                committed: None,
            });
        }

        if matches!(event, AutoModeEvent::LoopWrapped) && !self.policy.commit_on_loop_wrap {
            return Ok(TransitionOutcome {
                mode: self.mode,
                phase: self.phase,
                action: TransitionAction::NoOp,
                output_value: self.active_value,
                committed: None,
            });
        }

        let Some(rule) = lookup_transition(self.mode, self.phase, event.kind()) else {
            return Err(AutoRecordError::UnsupportedTransition {
                mode: self.mode,
                phase: self.phase,
                event: event.kind(),
            });
        };

        let mut committed = None;

        match rule.action {
            TransitionAction::NoOp => {
                if matches!(event, AutoModeEvent::PlaybackStarted) {
                    self.is_playing = true;
                }
            }
            TransitionAction::FollowLane => {
                if matches!(event, AutoModeEvent::PlaybackStarted) {
                    self.is_playing = true;
                }
                if matches!(event, AutoModeEvent::FaderTouched { .. }) {
                    self.is_touched = true;
                }
                if matches!(event, AutoModeEvent::FaderReleased) {
                    self.is_touched = false;
                }
                self.active_value = safe_lane;
                self.phase = rule.to;
            }
            TransitionAction::BeginWritePass => {
                if matches!(event, AutoModeEvent::PlaybackStarted) {
                    self.is_playing = true;
                }
                self.begin_pass(tick);
                match event {
                    AutoModeEvent::FaderTouched { value } => {
                        if !value.is_finite() {
                            return Err(AutoRecordError::NonFiniteControlValue);
                        }
                        self.is_touched = true;
                        let next_val = if self.mode.is_relative_trim() {
                            self.trim_offset = flush_subnormal(value);
                            clamp_sanitized(
                                safe_lane + self.trim_offset,
                                safe_lane,
                                self.policy.min_value,
                                self.policy.max_value,
                            )
                        } else {
                            clamp_sanitized(
                                value,
                                safe_lane,
                                self.policy.min_value,
                                self.policy.max_value,
                            )
                        };
                        self.active_value = next_val;
                        self.record_sample(tick, next_val, true)?;
                    }
                    _ => {
                        self.active_value = safe_lane;
                        self.record_sample(tick, safe_lane, false)?;
                    }
                }
                self.phase = rule.to;
            }
            TransitionAction::AppendSample => {
                self.return_state = None;
                let value = match event {
                    AutoModeEvent::FaderTouched { value } | AutoModeEvent::FaderMoved { value } => {
                        if !value.is_finite() {
                            return Err(AutoRecordError::NonFiniteControlValue);
                        }
                        self.is_touched = true;
                        value
                    }
                    _ => self.active_value,
                };
                let clamped = clamp_sanitized(
                    value,
                    self.active_value,
                    self.policy.min_value,
                    self.policy.max_value,
                );
                self.active_value = clamped;
                self.record_sample(
                    tick,
                    clamped,
                    matches!(event, AutoModeEvent::FaderTouched { .. }),
                )?;
                self.phase = rule.to;
            }
            TransitionAction::ApplyTrimOffset => {
                let offset = match event {
                    AutoModeEvent::FaderMoved { value } | AutoModeEvent::FaderTouched { value } => {
                        if !value.is_finite() {
                            return Err(AutoRecordError::NonFiniteControlValue);
                        }
                        value
                    }
                    _ => self.trim_offset,
                };
                self.trim_offset = flush_subnormal(offset);
                let combined = clamp_sanitized(
                    safe_lane + self.trim_offset,
                    safe_lane,
                    self.policy.min_value,
                    self.policy.max_value,
                );
                self.active_value = combined;
                self.record_sample(tick, combined, false)?;
                self.phase = rule.to;
            }
            TransitionAction::HoldLastValue => {
                if matches!(event, AutoModeEvent::FaderReleased) {
                    self.is_touched = false;
                }
                self.record_sample(tick, self.active_value, true)?;
                self.phase = rule.to;
            }
            TransitionAction::BeginReturnSlope => {
                self.is_touched = false;
                let (start_val, target_val) = if self.mode.is_relative_trim() {
                    (self.trim_offset, 0.0)
                } else {
                    (self.active_value, safe_lane)
                };
                self.return_state = Some(ReturnSlopeState::new(
                    start_val,
                    target_val,
                    self.return_spec,
                ));
                self.phase = rule.to;
            }
            TransitionAction::CommitPass => {
                self.return_state = None;
                self.trim_offset = 0.0;
                self.is_touched = false;
                if matches!(event, AutoModeEvent::PlaybackStopped) {
                    self.is_playing = false;
                }
                committed = self.commit_active_pass(None);
                self.active_value = safe_lane;
                self.phase = rule.to;
            }
            TransitionAction::CommitPassAndFallback => {
                self.return_state = None;
                self.trim_offset = 0.0;
                self.is_touched = false;
                if matches!(event, AutoModeEvent::PlaybackStopped) {
                    self.is_playing = false;
                }
                let fallback = self.policy.write_stop_fallback;
                committed = self.commit_active_pass(fallback);
                if let Some(next_mode) = fallback {
                    self.mode = next_mode;
                    self.phase = next_mode.idle_phase();
                } else {
                    self.phase = rule.to;
                }
                self.active_value = safe_lane;
            }
            TransitionAction::DiscardPass => {
                self.active_pass = None;
                self.return_state = None;
                self.trim_offset = 0.0;
                self.is_touched = false;
                self.active_value = safe_lane;
                self.phase = rule.to;
            }
        }

        Ok(TransitionOutcome {
            mode: self.mode,
            phase: self.phase,
            action: rule.action,
            output_value: self.active_value,
            committed,
        })
    }

    fn begin_pass(&mut self, start_tick: u64) {
        let pass_id = self.next_pass_id;
        self.next_pass_id = self.next_pass_id.saturating_add(1);
        self.active_pass = Some(WritePassBuffer::new(
            pass_id,
            self.mode,
            start_tick,
            self.lane_points.clone(),
            self.policy.max_pass_samples,
        ));
    }

    fn record_sample(
        &mut self,
        tick: u64,
        value: f64,
        is_touch_edge: bool,
    ) -> Result<(), AutoRecordError> {
        let Some(pass) = self.active_pass.as_mut() else {
            return Ok(());
        };
        pass.push_sample(AutomationPointSample::new(tick, value, is_touch_edge))
    }

    fn commit_active_pass(
        &mut self,
        fallback_mode: Option<AutoRecordMode>,
    ) -> Option<CommitReceipt> {
        let pass = self.active_pass.take()?;
        if pass.is_empty() {
            return None;
        }
        let after_points = pass.merge_into_lane(self.policy.min_value, self.policy.max_value);
        let committed_points = pass.len();
        let snapshot = UndoSnapshot {
            pass_id: pass.pass_id,
            mode: pass.mode,
            before_points: pass.before_snapshot,
            after_points: after_points.clone(),
            recorded_count: committed_points,
        };
        self.lane_points = after_points;
        self.history.push_commit(snapshot.clone());
        Some(CommitReceipt {
            pass_id: pass.pass_id,
            mode: pass.mode,
            committed_points,
            fallback_mode,
            snapshot,
        })
    }
}

pub fn flush_subnormal(value: f64) -> f64 {
    if value.abs() < SUBNORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub fn clamp_sanitized(value: f64, fallback: f64, min_val: f64, max_val: f64) -> f64 {
    let base = if value.is_finite() {
        value
    } else if fallback.is_finite() {
        fallback
    } else {
        min_val
    };
    flush_subnormal(base.clamp(min_val, max_val))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AutoRecordError {
    InvalidValueRange {
        min_value: f64,
        max_value: f64,
    },
    InvalidReturnDuration {
        duration_ms: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidHistoryDepth,
    InvalidPassCapacity,
    PassOverflow {
        limit: usize,
    },
    NonFiniteControlValue,
    UnsupportedTransition {
        mode: AutoRecordMode,
        phase: AutoWritePhase,
        event: AutoEventKind,
    },
}

impl fmt::Display for AutoRecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AutoRecordError::InvalidValueRange {
                min_value,
                max_value,
            } => write!(
                f,
                "参数值域无效：最小值 {min_value} 必须小于最大值 {max_value} 且均为有限数值"
            ),
            AutoRecordError::InvalidReturnDuration { duration_ms } => write!(
                f,
                "回退时长无效：{duration_ms} 毫秒，允许范围为 0 至 10000 毫秒"
            ),
            AutoRecordError::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率无效：{sample_rate_hz} Hz，必须为大于 0 且不超过 384000 的有限数值"
            ),
            AutoRecordError::InvalidHistoryDepth => f.write_str("撤销历史深度无效：必须至少为 1"),
            AutoRecordError::InvalidPassCapacity => {
                f.write_str("单次录制缓冲容量无效：必须至少为 1")
            }
            AutoRecordError::PassOverflow { limit } => {
                write!(f, "单次录制采样点超出上限：{limit}")
            }
            AutoRecordError::NonFiniteControlValue => {
                f.write_str("控制值非法：拒绝写入 NaN 或无穷大数值")
            }
            AutoRecordError::UnsupportedTransition { mode, phase, event } => write!(
                f,
                "不支持的状态转移：模式[{mode}]、阶段[{phase}]、事件[{event}]"
            ),
        }
    }
}

impl Error for AutoRecordError {}

#[cfg(test)]
mod tests;
