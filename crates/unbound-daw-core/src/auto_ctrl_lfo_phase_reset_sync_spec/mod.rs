use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LfoSyncMode {
    FreeRun,
    TempoSync,
    OneShot,
}

impl LfoSyncMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FreeRun => "自由运行",
            Self::TempoSync => "节拍同步",
            Self::OneShot => "单次触发",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LfoSyncDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    DottedQuarter,
    DottedEighth,
    TripletQuarter,
    TripletEighth,
    TripletSixteenth,
}

impl LfoSyncDivision {
    pub fn beats(self) -> f64 {
        match self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::ThirtySecond => 0.125,
            Self::DottedQuarter => 1.5,
            Self::DottedEighth => 0.75,
            Self::TripletQuarter => 2.0 / 3.0,
            Self::TripletEighth => 1.0 / 3.0,
            Self::TripletSixteenth => 1.0 / 6.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Whole => "全音符",
            Self::Half => "二分音符",
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::ThirtySecond => "三十二分音符",
            Self::DottedQuarter => "附点四分音符",
            Self::DottedEighth => "附点八分音符",
            Self::TripletQuarter => "四分三连音",
            Self::TripletEighth => "八分三连音",
            Self::TripletSixteenth => "十六分三连音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhaseResetTrigger {
    None,
    TransportStart,
    BarBoundary,
    NoteOn,
    ExternalCue,
    LoopWrap,
}

impl PhaseResetTrigger {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "不复位",
            Self::TransportStart => "走带启动",
            Self::BarBoundary => "小节边界",
            Self::NoteOn => "音符触发",
            Self::ExternalCue => "外部提示",
            Self::LoopWrap => "循环回绕",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OneShotEndPolicy {
    HoldLast,
    ReturnToStart,
    MuteOutput,
    SnapToZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LfoWaveformKind {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncEventKind {
    TransportPlay,
    TransportStop,
    BarTick,
    NoteOn,
    ExternalCue,
    LoopWrap,
}

impl SyncEventKind {
    pub fn to_trigger(self) -> Option<PhaseResetTrigger> {
        match self {
            Self::TransportPlay => Some(PhaseResetTrigger::TransportStart),
            Self::TransportStop => None,
            Self::BarTick => Some(PhaseResetTrigger::BarBoundary),
            Self::NoteOn => Some(PhaseResetTrigger::NoteOn),
            Self::ExternalCue => Some(PhaseResetTrigger::ExternalCue),
            Self::LoopWrap => Some(PhaseResetTrigger::LoopWrap),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoSyncEvent {
    pub at_beat: f64,
    pub kind: SyncEventKind,
    pub velocity_norm: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoSyncSpec {
    pub id: String,
    pub mode: LfoSyncMode,
    pub division: LfoSyncDivision,
    pub free_rate_hz: f64,
    pub bpm: f64,
    pub waveform: LfoWaveformKind,
    pub start_phase_norm: f64,
    pub retrigger_delay_beats: f64,
    pub reset_triggers: BTreeSet<PhaseResetTrigger>,
    pub one_shot_end_policy: OneShotEndPolicy,
    pub one_shot_cycles: u32,
    pub allow_retrigger_while_active: bool,
    pub min_retrigger_gap_beats: f64,
}

impl LfoSyncSpec {
    pub fn tempo_sync_default(id: impl Into<String>, division: LfoSyncDivision, bpm: f64) -> Self {
        let mut reset_triggers = BTreeSet::new();
        reset_triggers.insert(PhaseResetTrigger::TransportStart);
        reset_triggers.insert(PhaseResetTrigger::LoopWrap);
        Self {
            id: id.into(),
            mode: LfoSyncMode::TempoSync,
            division,
            free_rate_hz: 2.0,
            bpm,
            waveform: LfoWaveformKind::Sine,
            start_phase_norm: 0.0,
            retrigger_delay_beats: 0.0,
            reset_triggers,
            one_shot_end_policy: OneShotEndPolicy::HoldLast,
            one_shot_cycles: 1,
            allow_retrigger_while_active: true,
            min_retrigger_gap_beats: 0.0,
        }
    }

    pub fn one_shot_default(id: impl Into<String>, division: LfoSyncDivision, bpm: f64) -> Self {
        let mut reset_triggers = BTreeSet::new();
        reset_triggers.insert(PhaseResetTrigger::NoteOn);
        Self {
            id: id.into(),
            mode: LfoSyncMode::OneShot,
            division,
            free_rate_hz: 2.0,
            bpm,
            waveform: LfoWaveformKind::Triangle,
            start_phase_norm: 0.0,
            retrigger_delay_beats: 0.0,
            reset_triggers,
            one_shot_end_policy: OneShotEndPolicy::HoldLast,
            one_shot_cycles: 1,
            allow_retrigger_while_active: false,
            min_retrigger_gap_beats: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LfoSyncError {
    EmptyId,
    InvalidBpm { bpm: f64 },
    InvalidFreeRateHz { rate_hz: f64 },
    InvalidStartPhase { phase: f64 },
    InvalidRetriggerDelay { delay_beats: f64 },
    InvalidMinRetriggerGap { gap_beats: f64 },
    InvalidOneShotCycles { cycles: u32 },
    ConflictingNoneTrigger,
    EmptyOneShotTriggers,
    InvalidEventBeat { at_beat: f64 },
    InvalidVelocity { velocity: f64 },
    UnsortedEvents { prev_beat: f64, curr_beat: f64 },
    InvalidQueryBeat { beat: f64 },
    UnsortedQueryBeats { prev_beat: f64, curr_beat: f64 },
    BackwardBeatAdvance { from_beat: f64, to_beat: f64 },
    DuplicateSpecId { id: String },
    SpecNotFound { id: String },
}

impl LfoSyncError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyId => "规范标识不能为空".to_string(),
            Self::InvalidBpm { bpm } => {
                format!("无效的曲速 BPM（{}），必须在有限区间 [20.0, 400.0] 内", bpm)
            }
            Self::InvalidFreeRateHz { rate_hz } => {
                format!(
                    "无效的自由运行频率（{} Hz），必须在有限区间 [0.01, 50.0] 内",
                    rate_hz
                )
            }
            Self::InvalidStartPhase { phase } => {
                format!("无效的起始相位（{}），必须在有限区间 [0.0, 1.0) 内", phase)
            }
            Self::InvalidRetriggerDelay { delay_beats } => {
                format!("无效的重触发延迟拍数（{}），必须为有限非负数", delay_beats)
            }
            Self::InvalidMinRetriggerGap { gap_beats } => {
                format!(
                    "无效的最小重触发间隔拍数（{}），必须为有限非负数",
                    gap_beats
                )
            }
            Self::InvalidOneShotCycles { cycles } => {
                format!("无效的单次触发周期数（{}），必须在 [1, 64] 内", cycles)
            }
            Self::ConflictingNoneTrigger => {
                "复位触发集合中不可同时包含“不复位”与其他触发源".to_string()
            }
            Self::EmptyOneShotTriggers => "单次触发模式必须至少配置一个有效复位触发源".to_string(),
            Self::InvalidEventBeat { at_beat } => {
                format!("事件时间点无效（{} 拍），必须为有限非负数", at_beat)
            }
            Self::InvalidVelocity { velocity } => {
                format!(
                    "事件力度归一化值无效（{}），必须在有限区间 [0.0, 1.0] 内",
                    velocity
                )
            }
            Self::UnsortedEvents {
                prev_beat,
                curr_beat,
            } => {
                format!(
                    "事件序列必须按拍数单调不减，检测到 {} 拍后出现 {} 拍",
                    prev_beat, curr_beat
                )
            }
            Self::InvalidQueryBeat { beat } => {
                format!("采样查询时间点无效（{} 拍），必须为有限非负数", beat)
            }
            Self::UnsortedQueryBeats {
                prev_beat,
                curr_beat,
            } => {
                format!(
                    "采样查询序列必须按拍数单调不减，检测到 {} 拍后出现 {} 拍",
                    prev_beat, curr_beat
                )
            }
            Self::BackwardBeatAdvance { from_beat, to_beat } => {
                format!(
                    "状态推进不允许倒退：当前 {} 拍，目标 {} 拍",
                    from_beat, to_beat
                )
            }
            Self::DuplicateSpecId { id } => {
                format!("规范标识已存在，禁止重复注册：{}", id)
            }
            Self::SpecNotFound { id } => {
                format!("未找到指定的规范标识：{}", id)
            }
        }
    }
}

impl fmt::Display for LfoSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for LfoSyncError {}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoPhaseState {
    pub current_phase_norm: f64,
    pub last_beat: f64,
    pub active: bool,
    pub completed_one_shot: bool,
    pub completed_cycles: u32,
    pub one_shot_progress_cycles: f64,
    pub reset_count: u64,
    pub last_retrigger_beat: Option<f64>,
    pub delay_remaining_beats: f64,
}

impl LfoPhaseState {
    pub fn from_spec(spec: &LfoSyncSpec) -> Result<Self, LfoSyncError> {
        validate_sync_spec(spec)?;
        let active = !matches!(spec.mode, LfoSyncMode::OneShot);
        Ok(Self {
            current_phase_norm: spec.start_phase_norm,
            last_beat: 0.0,
            active,
            completed_one_shot: false,
            completed_cycles: 0,
            one_shot_progress_cycles: 0.0,
            reset_count: 0,
            last_retrigger_beat: None,
            delay_remaining_beats: 0.0,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoSamplePoint {
    pub beat: f64,
    pub phase_norm: f64,
    pub value: f64,
    pub reset_occurred: bool,
    pub one_shot_finished: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoSyncAuditReport {
    pub total_events: usize,
    pub accepted_resets: usize,
    pub ignored_resets: usize,
    pub one_shot_completions: usize,
    pub trigger_counts: BTreeMap<PhaseResetTrigger, usize>,
    pub max_phase_jump_norm: f64,
    pub samples: Vec<LfoSamplePoint>,
}

#[derive(Debug, Clone, Default)]
pub struct LfoSyncRegistry {
    entries: BTreeMap<String, LfoSyncSpec>,
}

impl LfoSyncRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, spec: LfoSyncSpec) -> Result<(), LfoSyncError> {
        validate_sync_spec(&spec)?;
        if self.entries.contains_key(&spec.id) {
            return Err(LfoSyncError::DuplicateSpecId { id: spec.id });
        }
        self.entries.insert(spec.id.clone(), spec);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<&LfoSyncSpec, LfoSyncError> {
        self.entries
            .get(id)
            .ok_or_else(|| LfoSyncError::SpecNotFound { id: id.to_string() })
    }

    pub fn remove(&mut self, id: &str) -> Result<LfoSyncSpec, LfoSyncError> {
        self.entries
            .remove(id)
            .ok_or_else(|| LfoSyncError::SpecNotFound { id: id.to_string() })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn ids(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }

    pub fn summary_by_mode(&self) -> BTreeMap<LfoSyncMode, usize> {
        let mut summary = BTreeMap::new();
        for spec in self.entries.values() {
            let count = summary.entry(spec.mode).or_insert(0usize);
            *count += 1;
        }
        summary
    }
}

pub fn validate_sync_spec(spec: &LfoSyncSpec) -> Result<(), LfoSyncError> {
    if spec.id.trim().is_empty() {
        return Err(LfoSyncError::EmptyId);
    }
    if !spec.bpm.is_finite() || spec.bpm < 20.0 || spec.bpm > 400.0 {
        return Err(LfoSyncError::InvalidBpm { bpm: spec.bpm });
    }
    if !spec.free_rate_hz.is_finite() || spec.free_rate_hz < 0.01 || spec.free_rate_hz > 50.0 {
        return Err(LfoSyncError::InvalidFreeRateHz {
            rate_hz: spec.free_rate_hz,
        });
    }
    if !spec.start_phase_norm.is_finite()
        || spec.start_phase_norm < 0.0
        || spec.start_phase_norm >= 1.0
    {
        return Err(LfoSyncError::InvalidStartPhase {
            phase: spec.start_phase_norm,
        });
    }
    if !spec.retrigger_delay_beats.is_finite() || spec.retrigger_delay_beats < 0.0 {
        return Err(LfoSyncError::InvalidRetriggerDelay {
            delay_beats: spec.retrigger_delay_beats,
        });
    }
    if !spec.min_retrigger_gap_beats.is_finite() || spec.min_retrigger_gap_beats < 0.0 {
        return Err(LfoSyncError::InvalidMinRetriggerGap {
            gap_beats: spec.min_retrigger_gap_beats,
        });
    }
    if spec.reset_triggers.contains(&PhaseResetTrigger::None) && spec.reset_triggers.len() > 1 {
        return Err(LfoSyncError::ConflictingNoneTrigger);
    }
    if matches!(spec.mode, LfoSyncMode::OneShot) {
        if spec.one_shot_cycles == 0 || spec.one_shot_cycles > 64 {
            return Err(LfoSyncError::InvalidOneShotCycles {
                cycles: spec.one_shot_cycles,
            });
        }
        let has_valid = spec
            .reset_triggers
            .iter()
            .any(|t| !matches!(t, PhaseResetTrigger::None));
        if !has_valid {
            return Err(LfoSyncError::EmptyOneShotTriggers);
        }
    }
    Ok(())
}

pub fn effective_cycle_beats(spec: &LfoSyncSpec) -> Result<f64, LfoSyncError> {
    validate_sync_spec(spec)?;
    match spec.mode {
        LfoSyncMode::TempoSync | LfoSyncMode::OneShot => Ok(spec.division.beats()),
        LfoSyncMode::FreeRun => {
            let beats_per_sec = spec.bpm / 60.0;
            Ok(beats_per_sec / spec.free_rate_hz)
        }
    }
}

pub fn evaluate_waveform(waveform: LfoWaveformKind, phase_norm: f64) -> f64 {
    let wrapped = wrap_unit_phase(phase_norm);
    match waveform {
        LfoWaveformKind::Sine => (wrapped * core::f64::consts::TAU).sin(),
        LfoWaveformKind::Triangle => {
            if wrapped < 0.25 {
                wrapped * 4.0
            } else if wrapped < 0.75 {
                2.0 - wrapped * 4.0
            } else {
                wrapped * 4.0 - 4.0
            }
        }
        LfoWaveformKind::SawUp => wrapped * 2.0 - 1.0,
        LfoWaveformKind::SawDown => 1.0 - wrapped * 2.0,
        LfoWaveformKind::Square => {
            if wrapped < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
    }
}

fn wrap_unit_phase(phase: f64) -> f64 {
    let rem = phase.rem_euclid(1.0);
    if !(0.0..1.0).contains(&rem) { 0.0 } else { rem }
}

fn sample_value_for_state(spec: &LfoSyncSpec, state: &LfoPhaseState) -> f64 {
    if matches!(spec.mode, LfoSyncMode::OneShot) && state.completed_one_shot {
        match spec.one_shot_end_policy {
            OneShotEndPolicy::HoldLast => {
                evaluate_waveform(spec.waveform, state.current_phase_norm)
            }
            OneShotEndPolicy::ReturnToStart => {
                evaluate_waveform(spec.waveform, spec.start_phase_norm)
            }
            OneShotEndPolicy::MuteOutput | OneShotEndPolicy::SnapToZero => 0.0,
        }
    } else if matches!(spec.mode, LfoSyncMode::OneShot) && !state.active {
        evaluate_waveform(spec.waveform, spec.start_phase_norm)
    } else {
        evaluate_waveform(spec.waveform, state.current_phase_norm)
    }
}

fn validate_event(event: &LfoSyncEvent) -> Result<(), LfoSyncError> {
    if !event.at_beat.is_finite() || event.at_beat < 0.0 {
        return Err(LfoSyncError::InvalidEventBeat {
            at_beat: event.at_beat,
        });
    }
    if let Some(velocity) = event.velocity_norm
        && (!velocity.is_finite() || !(0.0..=1.0).contains(&velocity))
    {
        return Err(LfoSyncError::InvalidVelocity { velocity });
    }
    Ok(())
}

pub fn reset_phase_on_event(
    spec: &LfoSyncSpec,
    state: &mut LfoPhaseState,
    event: &LfoSyncEvent,
) -> Result<bool, LfoSyncError> {
    validate_sync_spec(spec)?;
    validate_event(event)?;
    if matches!(event.kind, SyncEventKind::TransportStop) {
        state.active = false;
        return Ok(false);
    }
    let Some(trigger) = event.kind.to_trigger() else {
        return Ok(false);
    };
    if !spec.reset_triggers.contains(&trigger) {
        return Ok(false);
    }
    if matches!(spec.mode, LfoSyncMode::OneShot)
        && state.active
        && !state.completed_one_shot
        && !spec.allow_retrigger_while_active
    {
        return Ok(false);
    }
    if let Some(last_beat) = state.last_retrigger_beat
        && event.at_beat - last_beat < spec.min_retrigger_gap_beats
    {
        return Ok(false);
    }
    state.current_phase_norm = spec.start_phase_norm;
    state.last_beat = event.at_beat;
    state.active = true;
    state.completed_one_shot = false;
    state.completed_cycles = 0;
    state.one_shot_progress_cycles = 0.0;
    state.reset_count += 1;
    state.last_retrigger_beat = Some(event.at_beat);
    state.delay_remaining_beats = spec.retrigger_delay_beats;
    Ok(true)
}

pub fn advance_state_to_beat(
    spec: &LfoSyncSpec,
    state: &mut LfoPhaseState,
    target_beat: f64,
) -> Result<LfoSamplePoint, LfoSyncError> {
    validate_sync_spec(spec)?;
    if !target_beat.is_finite() || target_beat < 0.0 {
        return Err(LfoSyncError::InvalidQueryBeat { beat: target_beat });
    }
    if target_beat < state.last_beat {
        return Err(LfoSyncError::BackwardBeatAdvance {
            from_beat: state.last_beat,
            to_beat: target_beat,
        });
    }
    let cycle_beats = effective_cycle_beats(spec)?;
    let mut delta_beats = target_beat - state.last_beat;
    state.last_beat = target_beat;

    let mut finished_now = false;
    if state.active && !state.completed_one_shot && delta_beats > 0.0 {
        if state.delay_remaining_beats > 0.0 {
            if delta_beats <= state.delay_remaining_beats {
                state.delay_remaining_beats -= delta_beats;
                delta_beats = 0.0;
            } else {
                delta_beats -= state.delay_remaining_beats;
                state.delay_remaining_beats = 0.0;
            }
        }
        if delta_beats > 0.0 {
            let phase_delta = delta_beats / cycle_beats;
            match spec.mode {
                LfoSyncMode::FreeRun | LfoSyncMode::TempoSync => {
                    state.current_phase_norm =
                        wrap_unit_phase(state.current_phase_norm + phase_delta);
                }
                LfoSyncMode::OneShot => {
                    let target_total = f64::from(spec.one_shot_cycles);
                    let progressed = state.one_shot_progress_cycles + phase_delta;
                    if progressed >= target_total {
                        state.one_shot_progress_cycles = target_total;
                        state.completed_cycles = spec.one_shot_cycles;
                        state.completed_one_shot = true;
                        state.active = false;
                        state.current_phase_norm = match spec.one_shot_end_policy {
                            OneShotEndPolicy::HoldLast => {
                                wrap_unit_phase(spec.start_phase_norm + target_total - 1e-9)
                            }
                            OneShotEndPolicy::ReturnToStart => spec.start_phase_norm,
                            OneShotEndPolicy::MuteOutput | OneShotEndPolicy::SnapToZero => 0.0,
                        };
                        finished_now = true;
                    } else {
                        state.one_shot_progress_cycles = progressed;
                        state.completed_cycles = progressed.floor() as u32;
                        state.current_phase_norm =
                            wrap_unit_phase(spec.start_phase_norm + progressed);
                    }
                }
            }
        }
    }

    Ok(LfoSamplePoint {
        beat: target_beat,
        phase_norm: state.current_phase_norm,
        value: sample_value_for_state(spec, state),
        reset_occurred: false,
        one_shot_finished: finished_now,
    })
}

pub fn simulate_sync_timeline(
    spec: &LfoSyncSpec,
    events: &[LfoSyncEvent],
    query_beats: &[f64],
) -> Result<LfoSyncAuditReport, LfoSyncError> {
    validate_sync_spec(spec)?;
    let mut prev_event_beat: Option<f64> = None;
    for event in events {
        validate_event(event)?;
        if let Some(prev) = prev_event_beat
            && event.at_beat < prev
        {
            return Err(LfoSyncError::UnsortedEvents {
                prev_beat: prev,
                curr_beat: event.at_beat,
            });
        }
        prev_event_beat = Some(event.at_beat);
    }

    let mut prev_query_beat: Option<f64> = None;
    for &beat in query_beats {
        if !beat.is_finite() || beat < 0.0 {
            return Err(LfoSyncError::InvalidQueryBeat { beat });
        }
        if let Some(prev) = prev_query_beat
            && beat < prev
        {
            return Err(LfoSyncError::UnsortedQueryBeats {
                prev_beat: prev,
                curr_beat: beat,
            });
        }
        prev_query_beat = Some(beat);
    }

    let mut state = LfoPhaseState::from_spec(spec)?;
    let mut event_idx = 0usize;
    let mut accepted_resets = 0usize;
    let mut ignored_resets = 0usize;
    let mut one_shot_completions = 0usize;
    let mut trigger_counts: BTreeMap<PhaseResetTrigger, usize> = BTreeMap::new();
    let mut max_phase_jump_norm = 0.0f64;
    let mut samples = Vec::with_capacity(query_beats.len());

    for &beat in query_beats {
        let mut reset_this_step = false;
        let mut finished_this_step = false;

        while event_idx < events.len() && events[event_idx].at_beat <= beat {
            let ev = &events[event_idx];
            let step = advance_state_to_beat(spec, &mut state, ev.at_beat)?;
            if step.one_shot_finished {
                one_shot_completions += 1;
                finished_this_step = true;
            }
            let before_phase = state.current_phase_norm;
            let did_reset = reset_phase_on_event(spec, &mut state, ev)?;
            if did_reset {
                accepted_resets += 1;
                reset_this_step = true;
                if let Some(trigger) = ev.kind.to_trigger() {
                    let count = trigger_counts.entry(trigger).or_insert(0usize);
                    *count += 1;
                }
                let jump = (state.current_phase_norm - before_phase).abs();
                if jump > max_phase_jump_norm {
                    max_phase_jump_norm = jump;
                }
            } else if ev.kind.to_trigger().is_some() {
                ignored_resets += 1;
            }
            event_idx += 1;
        }

        let mut sample = advance_state_to_beat(spec, &mut state, beat)?;
        if sample.one_shot_finished {
            one_shot_completions += 1;
            finished_this_step = true;
        }
        sample.reset_occurred = reset_this_step;
        sample.one_shot_finished = finished_this_step;
        samples.push(sample);
    }

    while event_idx < events.len() {
        let ev = &events[event_idx];
        let step = advance_state_to_beat(spec, &mut state, ev.at_beat)?;
        if step.one_shot_finished {
            one_shot_completions += 1;
        }
        let did_reset = reset_phase_on_event(spec, &mut state, ev)?;
        if did_reset {
            accepted_resets += 1;
            if let Some(trigger) = ev.kind.to_trigger() {
                let count = trigger_counts.entry(trigger).or_insert(0usize);
                *count += 1;
            }
        } else if ev.kind.to_trigger().is_some() {
            ignored_resets += 1;
        }
        event_idx += 1;
    }

    Ok(LfoSyncAuditReport {
        total_events: events.len(),
        accepted_resets,
        ignored_resets,
        one_shot_completions,
        trigger_counts,
        max_phase_jump_norm,
        samples,
    })
}

#[cfg(test)]
mod tests;
