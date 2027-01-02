use core::f64::consts::PI;
use std::collections::BTreeMap;
use std::fmt;

const MIN_SR_HZ: u32 = 8_000;
const MAX_SR_HZ: u32 = 384_000;
const OVERLAP_MARGIN: u64 = 64;
const FNV1A_OFFSET: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const HALF_LIFE_DB: f64 = -6.020_599_913_279_624;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LooperState {
    Idle,
    Record,
    Play,
    Overdub,
    Mute,
    Clear,
}

impl LooperState {
    pub fn as_zh_label(self) -> &'static str {
        match self {
            Self::Idle => "空闲待机",
            Self::Record => "首轨录制",
            Self::Play => "循环播放",
            Self::Overdub => "叠录写入",
            Self::Mute => "静音保持",
            Self::Clear => "清空复位",
        }
    }

    pub fn code_id(self) -> u8 {
        self as u8
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Idle, Self::Record | Self::Clear)
                | (Self::Record, Self::Play | Self::Overdub | Self::Clear)
                | (Self::Play, Self::Overdub | Self::Mute | Self::Clear)
                | (Self::Overdub, Self::Play | Self::Mute | Self::Clear)
                | (Self::Mute, Self::Play | Self::Clear)
                | (Self::Clear, Self::Idle | Self::Record)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuantizeGrid {
    Immediate,
    Beat,
    Bar,
    LoopCycle,
}

impl QuantizeGrid {
    pub fn as_zh_label(self) -> &'static str {
        match self {
            Self::Immediate => "立即触发",
            Self::Beat => "节拍量化",
            Self::Bar => "小节量化",
            Self::LoopCycle => "循环周期量化",
        }
    }

    pub fn code_id(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurve {
    EqualPower,
    Linear,
    SCurve,
}

impl CrossfadeCurve {
    pub fn as_zh_label(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率交叉淡化",
            Self::Linear => "线性交叉淡化",
            Self::SCurve => "S形余弦交叉淡化",
        }
    }

    pub fn gain_pair(self, progress: f64) -> (f64, f64) {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::EqualPower => ((t * PI * 0.5).cos(), (t * PI * 0.5).sin()),
            Self::Linear => (1.0 - t, t),
            Self::SCurve => {
                let f = 0.5 - 0.5 * (PI * t).cos();
                (1.0 - f, f)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FirstTrackFinishMode {
    TransitionToPlay,
    TransitionToOverdub,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeedbackDecayMode {
    Off,
    OverdubOnly,
    PlayAndOverdub,
}

impl FeedbackDecayMode {
    pub fn applies_in_state(self, state: LooperState) -> bool {
        matches!(
            (self, state),
            (Self::OverdubOnly, LooperState::Overdub)
                | (
                    Self::PlayAndOverdub,
                    LooperState::Play | LooperState::Overdub
                )
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FootswitchGesture {
    SingleTap,
    DoubleTap,
    LongPress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FootswitchRawEvent {
    Press { timestamp_ms: u64 },
    Release { timestamp_ms: u64 },
    Tick { timestamp_ms: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FootswitchCommand {
    StartFirstRecord,
    FinishFirstRecordToPlay,
    FinishFirstRecordToOverdub,
    ToggleOverdub,
    ToggleMute,
    UndoLastLayer,
    RedoLastLayer,
    TriggerClear,
    CancelPendingTransition,
    NoOp,
}

impl FootswitchCommand {
    pub fn as_zh_label(self) -> &'static str {
        match self {
            Self::StartFirstRecord => "启动首轨定长录制",
            Self::FinishFirstRecordToPlay => "结束首轨并转入循环播放",
            Self::FinishFirstRecordToOverdub => "结束首轨并立即进入叠录",
            Self::ToggleOverdub => "切换叠录与播放状态",
            Self::ToggleMute => "切换静音与播放状态",
            Self::UndoLastLayer => "撤销最新叠录层",
            Self::RedoLastLayer => "重做已撤销叠录层",
            Self::TriggerClear => "触发清空复位",
            Self::CancelPendingTransition => "取消待执行量化迁移",
            Self::NoOp => "无动作忽略",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LooperSpecError {
    InvalidSampleRate(u32),
    InvalidTimeSignature(u8, u8),
    InvalidTempoBounds(f64, f64, f64),
    LoopLengthOutOfRange(u64, u64, u64),
    ReverseTempoInferenceFailed(String),
    IllegalStateTransition(LooperState, LooperState),
    BaseTrackMissing,
    BaseTrackAlreadyLocked,
    OverdubLayerCapacityReached(usize),
    NothingToUndo,
    NothingToRedo,
    LayerNotFound(u64),
    InvalidCrossfadeConfig(String),
    SeamDiscontinuityExceeded(f64, f64),
    InvalidFeedbackConfig(String),
    InvalidFootswitchTiming(String),
    NonMonotonicTimestamp(u64, u64),
    InvariantViolation(String),
}

impl fmt::Display for LooperSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => write!(f, "采样率越界：{} Hz", sr),
            Self::InvalidTimeSignature(n, d) => write!(f, "拍号非法：{}/{}", n, d),
            Self::InvalidTempoBounds(lo, hi, c) => {
                write!(f, "速度范围非法：{lo:.1}/{hi:.1}/{c:.1}")
            }
            Self::LoopLengthOutOfRange(a, lo, hi) => {
                write!(f, "首轨定长越界：{a} 不在 {lo}..={hi}")
            }
            Self::ReverseTempoInferenceFailed(r) => write!(f, "宿主速度推算失败：{r}"),
            Self::IllegalStateTransition(a, b) => {
                write!(f, "非法状态迁移：{}->{}", a.as_zh_label(), b.as_zh_label())
            }
            Self::BaseTrackMissing => write!(f, "尚未完成首轨定长录制"),
            Self::BaseTrackAlreadyLocked => write!(f, "首轨定长已锁定，需先清空复位"),
            Self::OverdubLayerCapacityReached(m) => write!(f, "叠录层数已达上限：{}", m),
            Self::NothingToUndo => write!(f, "无可撤销叠录层，首轨受保护"),
            Self::NothingToRedo => write!(f, "重做栈为空，无可恢复叠录层"),
            Self::LayerNotFound(id) => write!(f, "未找到叠录层：{}", id),
            Self::InvalidCrossfadeConfig(r) => write!(f, "交叉淡化配置非法：{}", r),
            Self::SeamDiscontinuityExceeded(d, m) => write!(f, "接缝跳变超限：{:.5} > {:.5}", d, m),
            Self::InvalidFeedbackConfig(r) => write!(f, "反馈衰减参数非法：{}", r),
            Self::InvalidFootswitchTiming(r) => write!(f, "踏板时序参数非法：{}", r),
            Self::NonMonotonicTimestamp(p, r) => write!(f, "踏板时间戳倒退：{} -> {} ms", p, r),
            Self::InvariantViolation(d) => write!(f, "不变量校验失败：{}", d),
        }
    }
}

impl std::error::Error for LooperSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn validate(self) -> Result<(), LooperSpecError> {
        if (1..=16).contains(&self.numerator) && matches!(self.denominator, 2 | 4 | 8 | 16) {
            return Ok(());
        }
        Err(LooperSpecError::InvalidTimeSignature(
            self.numerator,
            self.denominator,
        ))
    }

    pub fn beats_per_bar(self) -> f64 {
        f64::from(self.numerator) * (4.0 / f64::from(self.denominator))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HostTempoBounds {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub preferred_center_bpm: f64,
}

impl HostTempoBounds {
    pub fn default_live_stage() -> Self {
        Self {
            min_bpm: 60.0,
            max_bpm: 180.0,
            preferred_center_bpm: 120.0,
        }
    }

    pub fn validate(self) -> Result<(), LooperSpecError> {
        let (lo, hi, c) = (self.min_bpm, self.max_bpm, self.preferred_center_bpm);
        if lo.is_finite()
            && hi.is_finite()
            && c.is_finite()
            && lo >= 20.0
            && hi <= 320.0
            && lo < hi
            && (lo..=hi).contains(&c)
        {
            return Ok(());
        }
        Err(LooperSpecError::InvalidTempoBounds(lo, hi, c))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeContractConfig {
    pub fade_samples: u64,
    pub curve: CrossfadeCurve,
    pub max_seam_step_delta: f64,
}

impl CrossfadeContractConfig {
    pub fn default_click_free() -> Self {
        Self {
            fade_samples: 256,
            curve: CrossfadeCurve::EqualPower,
            max_seam_step_delta: 0.05,
        }
    }

    pub fn validate_against_loop_length(self, loop_len: u64) -> Result<(), LooperSpecError> {
        let min_req = self
            .fade_samples
            .saturating_mul(2)
            .saturating_add(OVERLAP_MARGIN);
        let d = self.max_seam_step_delta;
        if self.fade_samples < 8 || !d.is_finite() || d <= 0.0 || d > 1.0 || loop_len < min_req {
            return Err(LooperSpecError::InvalidCrossfadeConfig(format!(
                "窗口={} 跳变上限={:.3} 循环长度={}",
                self.fade_samples, d, loop_len
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeedbackDecayConfig {
    pub mode: FeedbackDecayMode,
    pub decay_db_per_cycle: f64,
    pub silence_floor_db: f64,
    pub max_feedback_gain: f64,
    pub dc_block_alpha: f64,
}

impl FeedbackDecayConfig {
    pub fn default_tape_decay() -> Self {
        Self {
            mode: FeedbackDecayMode::OverdubOnly,
            decay_db_per_cycle: -1.5,
            silence_floor_db: -60.0,
            max_feedback_gain: 0.995,
            dc_block_alpha: 0.995,
        }
    }

    pub fn validate(self) -> Result<(), LooperSpecError> {
        let ok = self.decay_db_per_cycle.is_finite()
            && (-36.0..=0.0).contains(&self.decay_db_per_cycle)
            && self.silence_floor_db.is_finite()
            && (-120.0..-6.0).contains(&self.silence_floor_db)
            && self.max_feedback_gain.is_finite()
            && self.max_feedback_gain > 0.0
            && self.max_feedback_gain <= 1.0
            && self.dc_block_alpha.is_finite()
            && (0.90..0.99995).contains(&self.dc_block_alpha);
        if !ok {
            return Err(LooperSpecError::InvalidFeedbackConfig(
                "衰减、底噪、增益上限或直流阻断系数越界".into(),
            ));
        }
        Ok(())
    }

    pub fn per_cycle_linear_gain(self) -> f64 {
        if self.mode == FeedbackDecayMode::Off {
            1.0
        } else {
            db_to_linear(self.decay_db_per_cycle).min(self.max_feedback_gain)
        }
    }

    pub fn project_decay(self, cycles: u32) -> Result<FeedbackDecayProjection, LooperSpecError> {
        self.validate()?;
        let step_gain = self.per_cycle_linear_gain();
        let gain_after = step_gain.powi(cycles as i32);
        let gain_db_after = linear_to_db(gain_after);
        let db_step = linear_to_db(step_gain);
        let (half_life, to_floor) = if db_step < -1e-9 {
            (
                Some(HALF_LIFE_DB / db_step),
                Some(((self.silence_floor_db / db_step) - 1e-9).ceil().max(1.0) as u32),
            )
        } else {
            (None, None)
        };
        Ok(FeedbackDecayProjection {
            mode: self.mode,
            per_cycle_gain: step_gain,
            cycles_evaluated: cycles,
            gain_after_cycles: gain_after,
            gain_db_after_cycles: gain_db_after,
            half_life_cycles: half_life,
            cycles_to_floor: to_floor,
            reached_floor: gain_db_after <= self.silence_floor_db + 1e-9,
            runaway_protected: step_gain <= 1.0 && step_gain <= self.max_feedback_gain,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackDecayProjection {
    pub mode: FeedbackDecayMode,
    pub per_cycle_gain: f64,
    pub cycles_evaluated: u32,
    pub gain_after_cycles: f64,
    pub gain_db_after_cycles: f64,
    pub half_life_cycles: Option<f64>,
    pub cycles_to_floor: Option<u32>,
    pub reached_floor: bool,
    pub runaway_protected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FootswitchTimingConfig {
    pub debounce_ms: u32,
    pub double_tap_window_ms: u32,
    pub long_press_threshold_ms: u32,
    pub default_quantize: QuantizeGrid,
    pub first_track_finish_mode: FirstTrackFinishMode,
}

impl FootswitchTimingConfig {
    pub fn default_stage_pedal() -> Self {
        Self {
            debounce_ms: 25,
            double_tap_window_ms: 280,
            long_press_threshold_ms: 650,
            default_quantize: QuantizeGrid::Bar,
            first_track_finish_mode: FirstTrackFinishMode::TransitionToPlay,
        }
    }

    pub fn validate(self) -> Result<(), LooperSpecError> {
        let ok = (5..=100).contains(&self.debounce_ms)
            && self.double_tap_window_ms >= self.debounce_ms.saturating_mul(3)
            && self.double_tap_window_ms <= 800
            && self.long_press_threshold_ms > self.double_tap_window_ms
            && self.long_press_threshold_ms <= 3_000;
        if !ok {
            return Err(LooperSpecError::InvalidFootswitchTiming(
                "防抖、双击窗口或长按阈值越界".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LooperSpecConfig {
    pub sample_rate_hz: u32,
    pub time_signature: TimeSignature,
    pub host_hint_bpm: Option<f64>,
    pub tempo_bounds: HostTempoBounds,
    pub min_loop_samples: u64,
    pub max_loop_samples: u64,
    pub max_overdub_layers: usize,
    pub crossfade: CrossfadeContractConfig,
    pub feedback: FeedbackDecayConfig,
    pub footswitch: FootswitchTimingConfig,
}

impl LooperSpecConfig {
    pub fn default_spec() -> Self {
        Self {
            sample_rate_hz: 48_000,
            time_signature: TimeSignature::four_four(),
            host_hint_bpm: None,
            tempo_bounds: HostTempoBounds::default_live_stage(),
            min_loop_samples: 4_800,
            max_loop_samples: 28_800_000,
            max_overdub_layers: 32,
            crossfade: CrossfadeContractConfig::default_click_free(),
            feedback: FeedbackDecayConfig::default_tape_decay(),
            footswitch: FootswitchTimingConfig::default_stage_pedal(),
        }
    }

    pub fn validate(&self) -> Result<(), LooperSpecError> {
        if !(MIN_SR_HZ..=MAX_SR_HZ).contains(&self.sample_rate_hz) {
            return Err(LooperSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        self.time_signature.validate()?;
        self.tempo_bounds.validate()?;
        if let Some(h) = self.host_hint_bpm {
            if !h.is_finite() || !(20.0..=320.0).contains(&h) {
                return Err(LooperSpecError::InvalidTempoBounds(
                    self.tempo_bounds.min_bpm,
                    self.tempo_bounds.max_bpm,
                    h,
                ));
            }
        }
        let (lo, hi) = (self.min_loop_samples, self.max_loop_samples);
        if lo == 0 || lo >= hi {
            return Err(LooperSpecError::LoopLengthOutOfRange(lo, 1, hi));
        }
        if !(1..=256).contains(&self.max_overdub_layers) {
            return Err(LooperSpecError::InvariantViolation(
                "叠录层上限须在 1..=256 内".into(),
            ));
        }
        self.crossfade.validate_against_loop_length(lo)?;
        self.feedback.validate()?;
        self.footswitch.validate()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReverseTempoResult {
    pub inferred_bpm: f64,
    pub candidate_bars: f64,
    pub candidate_beats: f64,
    pub beat_samples: f64,
    pub bar_samples: f64,
    pub rounding_residual_ms: f64,
    pub confidence_score: f64,
    pub octave_shift_steps: i8,
    pub candidates_evaluated: usize,
}

pub fn infer_host_bpm_from_first_track(
    loop_len: u64,
    sr_hz: u32,
    ts: TimeSignature,
    bounds: HostTempoBounds,
    hint_bpm: Option<f64>,
) -> Result<ReverseTempoResult, LooperSpecError> {
    if !(MIN_SR_HZ..=MAX_SR_HZ).contains(&sr_hz) {
        return Err(LooperSpecError::InvalidSampleRate(sr_hz));
    }
    ts.validate()?;
    bounds.validate()?;
    let dur_sec = loop_len as f64 / f64::from(sr_hz);
    if loop_len == 0 || dur_sec < 0.05 {
        return Err(LooperSpecError::ReverseTempoInferenceFailed(
            "首轨采样长度过短或为零".into(),
        ));
    }
    let bpb = ts.beats_per_bar();
    let ref_bpm = hint_bpm
        .filter(|h| h.is_finite() && (bounds.min_bpm..=bounds.max_bpm).contains(h))
        .map_or(bounds.preferred_center_bpm, |h| h);
    let mut best: Option<(f64, ReverseTempoResult)> = None;
    let mut evals = 0usize;
    for bars in [0.25_f64, 0.5, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0] {
        let base_beats = bars * bpb;
        let (mut bpm, mut oct) = ((base_beats * 60.0) / dur_sec, 0_i8);
        while bpm < bounds.min_bpm && oct < 6 {
            bpm *= 2.0;
            oct += 1;
        }
        while bpm > bounds.max_bpm && oct > -6 {
            bpm *= 0.5;
            oct -= 1;
        }
        if !(bounds.min_bpm..=bounds.max_bpm).contains(&bpm) {
            continue;
        }
        evals += 1;
        let scale = 2.0_f64.powi(i32::from(oct));
        let (ebars, ebeats) = (bars * scale, base_beats * scale);
        let cbpm = ((bpm * 10.0).round() / 10.0).clamp(bounds.min_bpm, bounds.max_bpm);
        let beat_s = (60.0 / cbpm) * f64::from(sr_hz);
        let res_ms = (((beat_s * ebeats) - loop_len as f64).abs() / f64::from(sr_hz)) * 1000.0;
        let pow2 = ebars >= 1.0
            && (ebars - ebars.round()).abs() < 1e-6
            && (ebars.round() as u64).is_power_of_two();
        let cost = (cbpm - ref_bpm).abs() / ref_bpm
            + if pow2 { 0.0 } else { 0.12 }
            + f64::from(oct.unsigned_abs()) * 0.04
            + (res_ms / 15.0).min(0.4);
        let cand = ReverseTempoResult {
            inferred_bpm: cbpm,
            candidate_bars: ebars,
            candidate_beats: ebeats,
            beat_samples: beat_s,
            bar_samples: beat_s * bpb,
            rounding_residual_ms: res_ms,
            confidence_score: (1.0 / (1.0 + cost * 2.5)).clamp(0.05, 1.0),
            octave_shift_steps: oct,
            candidates_evaluated: evals,
        };
        if best.as_ref().map_or(true, |(bc, _)| cost < *bc) {
            best = Some((cost, cand));
        }
    }
    match best {
        Some((_, mut res)) => {
            res.candidates_evaluated = evals;
            Ok(res)
        }
        None => Err(LooperSpecError::ReverseTempoInferenceFailed(
            "所有候选折算均超出速度区间".into(),
        )),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SeamCrossfadeEvaluation {
    pub curve: CrossfadeCurve,
    pub fade_samples: u64,
    pub raw_seam_delta: f64,
    pub post_fade_max_step: f64,
    pub midpoint_energy_sum: f64,
    pub click_free_verified: bool,
}

pub fn evaluate_seam_crossfade(
    config: CrossfadeContractConfig,
    loop_len: u64,
    tail: f64,
    head: f64,
) -> Result<SeamCrossfadeEvaluation, LooperSpecError> {
    config.validate_against_loop_length(loop_len)?;
    if !tail.is_finite() || !head.is_finite() {
        return Err(LooperSpecError::InvalidCrossfadeConfig(
            "接缝边界采样值须为有限值".into(),
        ));
    }
    let (mut prev, mut max_step) = (tail, 0.0_f64);
    for idx in 1..=config.fade_samples {
        let (go, gi) = config
            .curve
            .gain_pair(idx as f64 / config.fade_samples as f64);
        let blended = tail * go + head * gi;
        max_step = max_step.max((blended - prev).abs());
        prev = blended;
    }
    if max_step > config.max_seam_step_delta {
        return Err(LooperSpecError::SeamDiscontinuityExceeded(
            max_step,
            config.max_seam_step_delta,
        ));
    }
    let (mo, mi) = config.curve.gain_pair(0.5);
    Ok(SeamCrossfadeEvaluation {
        curve: config.curve,
        fade_samples: config.fade_samples,
        raw_seam_delta: (head - tail).abs(),
        post_fade_max_step: max_step,
        midpoint_energy_sum: mo * mo + mi * mi,
        click_free_verified: true,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverdubLayer {
    pub layer_id: u64,
    pub created_at_sample: u64,
    pub recorded_cycles: u32,
    pub muted: bool,
    pub peak_amplitude: f64,
    pub feedback_gain_applied: f64,
    pub is_base_track: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverdubCommitOutcome {
    pub committed_layer_id: u64,
    pub active_layer_count: usize,
    pub truncated_redo_layers: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayerStackSummary {
    pub active_count: usize,
    pub redo_count: usize,
    pub total_retained: usize,
    pub composite_linear_peak: f64,
    pub visibility_by_id: BTreeMap<u64, bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverdubLayerStack {
    max_layers: usize,
    next_layer_id: u64,
    layers: Vec<OverdubLayer>,
    active_count: usize,
    pub undo_operations: u64,
    pub redo_operations: u64,
}

impl OverdubLayerStack {
    pub fn new(max_layers: usize) -> Result<Self, LooperSpecError> {
        if !(1..=256).contains(&max_layers) {
            return Err(LooperSpecError::InvariantViolation(
                "叠录层栈容量上限须在 1..=256 内".into(),
            ));
        }
        Ok(Self {
            max_layers,
            next_layer_id: 1,
            layers: Vec::new(),
            active_count: 0,
            undo_operations: 0,
            redo_operations: 0,
        })
    }

    pub fn has_base_track(&self) -> bool {
        self.active_count >= 1 && self.layers.first().map_or(false, |l| l.is_base_track)
    }
    pub fn active_count(&self) -> usize {
        self.active_count
    }
    pub fn redo_count(&self) -> usize {
        self.layers.len().saturating_sub(self.active_count)
    }
    pub fn can_undo(&self) -> bool {
        self.active_count > 1
    }
    pub fn can_redo(&self) -> bool {
        self.active_count < self.layers.len()
    }
    pub fn active_layers(&self) -> &[OverdubLayer] {
        &self.layers[..self.active_count]
    }

    fn make_layer(
        &mut self,
        at: u64,
        cycles: u32,
        peak: f64,
        fb: f64,
        is_base: bool,
        label: impl Into<String>,
    ) -> OverdubLayer {
        let id = self.next_layer_id;
        self.next_layer_id = self.next_layer_id.saturating_add(1);
        let clamp_f = |v: f64, hi: f64, d: f64| if v.is_finite() { v.clamp(0.0, hi) } else { d };
        OverdubLayer {
            layer_id: id,
            created_at_sample: at,
            recorded_cycles: cycles.max(1),
            muted: false,
            peak_amplitude: clamp_f(peak, 4.0, 0.0),
            feedback_gain_applied: clamp_f(fb, 1.0, 1.0),
            is_base_track: is_base,
            label: label.into(),
        }
    }

    pub fn push_base_track(
        &mut self,
        at: u64,
        peak: f64,
        label: impl Into<String>,
    ) -> Result<u64, LooperSpecError> {
        if self.has_base_track() {
            return Err(LooperSpecError::BaseTrackAlreadyLocked);
        }
        let layer = self.make_layer(at, 1, peak, 1.0, true, label);
        let id = layer.layer_id;
        self.layers = vec![layer];
        self.active_count = 1;
        Ok(id)
    }

    pub fn commit_overdub_layer(
        &mut self,
        at: u64,
        cycles: u32,
        peak: f64,
        fb: f64,
        label: impl Into<String>,
    ) -> Result<OverdubCommitOutcome, LooperSpecError> {
        if !self.has_base_track() {
            return Err(LooperSpecError::BaseTrackMissing);
        }
        if self.active_count >= self.max_layers {
            return Err(LooperSpecError::OverdubLayerCapacityReached(
                self.max_layers,
            ));
        }
        let truncated = self.layers.len().saturating_sub(self.active_count);
        self.layers.truncate(self.active_count);
        let layer = self.make_layer(at, cycles, peak, fb, false, label);
        let id = layer.layer_id;
        self.layers.push(layer);
        self.active_count = self.layers.len();
        Ok(OverdubCommitOutcome {
            committed_layer_id: id,
            active_layer_count: self.active_count,
            truncated_redo_layers: truncated,
        })
    }

    pub fn undo(&mut self) -> Result<u64, LooperSpecError> {
        if !self.has_base_track() {
            return Err(LooperSpecError::BaseTrackMissing);
        }
        if self.active_count <= 1 {
            return Err(LooperSpecError::NothingToUndo);
        }
        self.active_count -= 1;
        self.undo_operations = self.undo_operations.saturating_add(1);
        Ok(self.layers[self.active_count].layer_id)
    }

    pub fn redo(&mut self) -> Result<u64, LooperSpecError> {
        if !self.has_base_track() {
            return Err(LooperSpecError::BaseTrackMissing);
        }
        if self.active_count >= self.layers.len() {
            return Err(LooperSpecError::NothingToRedo);
        }
        let id = self.layers[self.active_count].layer_id;
        self.active_count += 1;
        self.redo_operations = self.redo_operations.saturating_add(1);
        Ok(id)
    }

    pub fn set_layer_muted(&mut self, id: u64, muted: bool) -> Result<(), LooperSpecError> {
        self.layers[..self.active_count]
            .iter_mut()
            .find(|l| l.layer_id == id)
            .map(|l| l.muted = muted)
            .ok_or(LooperSpecError::LayerNotFound(id))
    }

    pub fn apply_cycle_feedback_decay(&mut self, step_gain: f64) {
        let c = step_gain.clamp(0.0, 1.0);
        for l in self.layers[..self.active_count]
            .iter_mut()
            .filter(|l| !l.muted)
        {
            l.feedback_gain_applied = (l.feedback_gain_applied * c).clamp(0.0, 1.0);
            l.peak_amplitude = (l.peak_amplitude * c).clamp(0.0, 4.0);
        }
    }

    pub fn clear_all(&mut self) {
        self.layers.clear();
        self.active_count = 0;
    }

    pub fn summary(&self) -> LayerStackSummary {
        let mut visibility_by_id = BTreeMap::new();
        let mut sum_sq = 0.0_f64;
        for (idx, l) in self.layers.iter().enumerate() {
            let audible = idx < self.active_count && !l.muted;
            visibility_by_id.insert(l.layer_id, audible);
            if audible {
                let amp = l.peak_amplitude * l.feedback_gain_applied;
                sum_sq += amp * amp;
            }
        }
        LayerStackSummary {
            active_count: self.active_count,
            redo_count: self.redo_count(),
            total_retained: self.layers.len(),
            composite_linear_peak: sum_sq.sqrt(),
            visibility_by_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FootswitchDecoder {
    config: FootswitchTimingConfig,
    last_event_ms: Option<u64>,
    last_edge_ms: Option<u64>,
    pub is_pressed: bool,
    press_start_ms: Option<u64>,
    long_press_emitted: bool,
    pending_tap_ms: Option<u64>,
}

impl FootswitchDecoder {
    pub fn new(config: FootswitchTimingConfig) -> Result<Self, LooperSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            last_event_ms: None,
            last_edge_ms: None,
            is_pressed: false,
            press_start_ms: None,
            long_press_emitted: false,
            pending_tap_ms: None,
        })
    }

    pub fn has_pending_tap(&self) -> bool {
        self.pending_tap_ms.is_some()
    }

    pub fn feed(
        &mut self,
        event: FootswitchRawEvent,
    ) -> Result<Option<FootswitchGesture>, LooperSpecError> {
        use FootswitchGesture as G;
        use FootswitchRawEvent as E;
        let now = match event {
            E::Press { timestamp_ms } | E::Release { timestamp_ms } | E::Tick { timestamp_ms } => {
                timestamp_ms
            }
        };
        if let Some(prev) = self.last_event_ms {
            if now < prev {
                return Err(LooperSpecError::NonMonotonicTimestamp(prev, now));
            }
        }
        self.last_event_ms = Some(now);
        let db = u64::from(self.config.debounce_ms);
        let dw = u64::from(self.config.double_tap_window_ms);
        let lp = u64::from(self.config.long_press_threshold_ms);
        let debounced = self
            .last_edge_ms
            .map_or(false, |e| now.saturating_sub(e) < db);
        match event {
            E::Press { .. } if !self.is_pressed && !debounced => {
                (
                    self.is_pressed,
                    self.press_start_ms,
                    self.long_press_emitted,
                    self.last_edge_ms,
                ) = (true, Some(now), false, Some(now));
                Ok(None)
            }
            E::Release { .. } if self.is_pressed && !debounced => {
                (self.is_pressed, self.last_edge_ms) = (false, Some(now));
                let held = self
                    .press_start_ms
                    .take()
                    .map_or(0, |s| now.saturating_sub(s));
                if self.long_press_emitted {
                    (self.long_press_emitted, self.pending_tap_ms) = (false, None);
                    return Ok(None);
                }
                if held >= lp {
                    self.pending_tap_ms = None;
                    return Ok(Some(G::LongPress));
                }
                if self
                    .pending_tap_ms
                    .map_or(false, |r| now.saturating_sub(r) <= dw)
                {
                    self.pending_tap_ms = None;
                    return Ok(Some(G::DoubleTap));
                }
                self.pending_tap_ms = Some(now);
                Ok(None)
            }
            E::Tick { .. } => {
                if self.is_pressed
                    && !self.long_press_emitted
                    && self
                        .press_start_ms
                        .map_or(false, |s| now.saturating_sub(s) >= lp)
                {
                    (self.long_press_emitted, self.pending_tap_ms) = (true, None);
                    return Ok(Some(G::LongPress));
                }
                if !self.is_pressed
                    && self
                        .pending_tap_ms
                        .map_or(false, |r| now.saturating_sub(r) >= dw)
                {
                    self.pending_tap_ms = None;
                    return Ok(Some(G::SingleTap));
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }
}

pub fn resolve_footswitch_command(
    state: LooperState,
    gesture: FootswitchGesture,
    has_undo: bool,
    has_redo: bool,
    finish_mode: FirstTrackFinishMode,
) -> FootswitchCommand {
    use FirstTrackFinishMode as M;
    use FootswitchCommand as C;
    use FootswitchGesture as G;
    use LooperState as S;
    match (state, gesture) {
        (S::Idle | S::Clear, G::SingleTap) => C::StartFirstRecord,
        (S::Idle | S::Clear, G::DoubleTap) => C::NoOp,
        (S::Idle | S::Clear, G::LongPress) => C::TriggerClear,
        (S::Record, G::SingleTap) => match finish_mode {
            M::TransitionToPlay => C::FinishFirstRecordToPlay,
            M::TransitionToOverdub => C::FinishFirstRecordToOverdub,
        },
        (S::Record, G::DoubleTap | G::LongPress) => C::TriggerClear,
        (S::Play | S::Overdub, G::SingleTap) => C::ToggleOverdub,
        (S::Play | S::Overdub, G::DoubleTap) => C::ToggleMute,
        (S::Play, G::LongPress) if has_undo => C::UndoLastLayer,
        (S::Play, G::LongPress) if has_redo => C::RedoLastLayer,
        (S::Play, G::LongPress) => C::NoOp,
        (S::Overdub, G::LongPress) if has_undo => C::UndoLastLayer,
        (S::Overdub, G::LongPress) => C::TriggerClear,
        (S::Mute, G::SingleTap) => C::ToggleMute,
        (S::Mute, G::DoubleTap | G::LongPress) => C::TriggerClear,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingTransition {
    pub target_state: LooperState,
    pub grid: QuantizeGrid,
    pub scheduled_sample: u64,
    pub command: FootswitchCommand,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionRecord {
    pub seq: u64,
    pub from_state: LooperState,
    pub to_state: LooperState,
    pub at_sample: u64,
    pub grid: QuantizeGrid,
    pub reason: String,
}

pub fn compute_quantized_trigger_sample(
    grid: QuantizeGrid,
    current: u64,
    origin: u64,
    loop_len: Option<u64>,
    beat_s: Option<u64>,
    bar_s: Option<u64>,
) -> u64 {
    let step_opt = match grid {
        QuantizeGrid::Immediate => None,
        QuantizeGrid::Beat => beat_s,
        QuantizeGrid::Bar => bar_s,
        QuantizeGrid::LoopCycle => loop_len,
    };
    match step_opt {
        Some(step) if step > 0 && current > origin => {
            let rem = current.saturating_sub(origin) % step;
            if rem == 0 {
                current
            } else {
                current.saturating_add(step.saturating_sub(rem))
            }
        }
        Some(step) if step > 0 => origin.max(current),
        _ => current,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdvanceOutcome {
    pub executed_transitions: Vec<TransitionRecord>,
    pub completed_loop_cycles: u32,
    pub feedback_decay_applied_cycles: u32,
    pub current_state: LooperState,
    pub transport_sample: u64,
    pub playhead_phase_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiveLooperEngine {
    pub config: LooperSpecConfig,
    pub state: LooperState,
    pub transport_sample: u64,
    record_start_sample: Option<u64>,
    loop_origin_sample: u64,
    pub loop_length_samples: Option<u64>,
    pub playhead_phase_samples: u64,
    pub total_completed_cycles: u64,
    active_overdub_cycles: u32,
    pub inferred_tempo: Option<ReverseTempoResult>,
    pub last_seam_eval: Option<SeamCrossfadeEvaluation>,
    pub layer_stack: OverdubLayerStack,
    decoder: FootswitchDecoder,
    pub pending_transition: Option<PendingTransition>,
    transition_seq: u64,
    pub transition_history: Vec<TransitionRecord>,
}

impl LiveLooperEngine {
    pub fn new(config: LooperSpecConfig) -> Result<Self, LooperSpecError> {
        config.validate()?;
        let layer_stack = OverdubLayerStack::new(config.max_overdub_layers)?;
        let decoder = FootswitchDecoder::new(config.footswitch)?;
        Ok(Self {
            config,
            state: LooperState::Idle,
            transport_sample: 0,
            record_start_sample: None,
            loop_origin_sample: 0,
            loop_length_samples: None,
            playhead_phase_samples: 0,
            total_completed_cycles: 0,
            active_overdub_cycles: 0,
            inferred_tempo: None,
            last_seam_eval: None,
            layer_stack,
            decoder,
            pending_transition: None,
            transition_seq: 0,
            transition_history: Vec::new(),
        })
    }

    pub fn feed_footswitch_event(
        &mut self,
        event: FootswitchRawEvent,
        grid: Option<QuantizeGrid>,
    ) -> Result<Option<FootswitchCommand>, LooperSpecError> {
        let Some(g) = self.decoder.feed(event)? else {
            return Ok(None);
        };
        let cmd = resolve_footswitch_command(
            self.state,
            g,
            self.layer_stack.can_undo(),
            self.layer_stack.can_redo(),
            self.config.footswitch.first_track_finish_mode,
        );
        self.dispatch_command(cmd, grid)?;
        Ok(Some(cmd))
    }

    pub fn dispatch_command(
        &mut self,
        cmd: FootswitchCommand,
        override_grid: Option<QuantizeGrid>,
    ) -> Result<(), LooperSpecError> {
        use FootswitchCommand as C;
        use LooperState as S;
        let grid = override_grid.map_or(self.config.footswitch.default_quantize, |g| g);
        match cmd {
            C::NoOp => Ok(()),
            C::CancelPendingTransition => {
                self.pending_transition = None;
                Ok(())
            }
            C::UndoLastLayer => self.layer_stack.undo().map(|_| ()),
            C::RedoLastLayer => self.layer_stack.redo().map(|_| ()),
            C::StartFirstRecord => {
                if self.layer_stack.has_base_track() {
                    return Err(LooperSpecError::BaseTrackAlreadyLocked);
                }
                let eff = if matches!(self.state, S::Idle | S::Clear) {
                    QuantizeGrid::Immediate
                } else {
                    grid
                };
                self.schedule_or_apply(S::Record, eff, cmd)
            }
            C::FinishFirstRecordToPlay => self.finish_first_track_record(S::Play, 0.0, 0.0, 0.75),
            C::FinishFirstRecordToOverdub => {
                self.finish_first_track_record(S::Overdub, 0.0, 0.0, 0.75)
            }
            C::ToggleOverdub => match self.state {
                S::Play => self.schedule_or_apply(S::Overdub, grid, cmd),
                S::Overdub => self.schedule_or_apply(S::Play, grid, cmd),
                s => Err(LooperSpecError::IllegalStateTransition(s, S::Overdub)),
            },
            C::ToggleMute => match self.state {
                S::Play | S::Overdub => self.schedule_or_apply(S::Mute, grid, cmd),
                S::Mute => self.schedule_or_apply(S::Play, grid, cmd),
                s => Err(LooperSpecError::IllegalStateTransition(s, S::Mute)),
            },
            C::TriggerClear => {
                self.schedule_or_apply(S::Clear, QuantizeGrid::Immediate, cmd)?;
                self.layer_stack.clear_all();
                (
                    self.record_start_sample,
                    self.loop_length_samples,
                    self.playhead_phase_samples,
                    self.total_completed_cycles,
                    self.active_overdub_cycles,
                    self.inferred_tempo,
                    self.last_seam_eval,
                    self.pending_transition,
                ) = (None, None, 0, 0, 0, None, None, None);
                self.execute_transition(S::Idle, QuantizeGrid::Immediate, "清空复位完成".into())
                    .map(|_| ())
            }
        }
    }

    pub fn finish_first_track_record(
        &mut self,
        target: LooperState,
        tail: f64,
        head: f64,
        peak: f64,
    ) -> Result<(), LooperSpecError> {
        if self.state != LooperState::Record
            || !matches!(target, LooperState::Play | LooperState::Overdub)
        {
            return Err(LooperSpecError::IllegalStateTransition(self.state, target));
        }
        let start = self
            .record_start_sample
            .ok_or_else(|| LooperSpecError::InvariantViolation("录制态缺失起始采样点".into()))?;
        let len = self.transport_sample.saturating_sub(start);
        let (lo, hi) = (self.config.min_loop_samples, self.config.max_loop_samples);
        if !(lo..=hi).contains(&len) {
            return Err(LooperSpecError::LoopLengthOutOfRange(len, lo, hi));
        }
        let seam = evaluate_seam_crossfade(self.config.crossfade, len, tail, head)?;
        let tempo = infer_host_bpm_from_first_track(
            len,
            self.config.sample_rate_hz,
            self.config.time_signature,
            self.config.tempo_bounds,
            self.config.host_hint_bpm,
        )?;
        self.layer_stack
            .push_base_track(start, peak, "首轨基底乐句")?;
        self.loop_origin_sample = self.transport_sample;
        self.loop_length_samples = Some(len);
        self.playhead_phase_samples = 0;
        self.inferred_tempo = Some(tempo);
        self.last_seam_eval = Some(seam);
        self.record_start_sample = None;
        self.active_overdub_cycles = 0;
        self.execute_transition(
            target,
            QuantizeGrid::Immediate,
            "首轨定长完成并锁定速度与淡化契约".into(),
        )
        .map(|_| ())
    }

    pub fn advance_samples(
        &mut self,
        delta_samples: u64,
    ) -> Result<AdvanceOutcome, LooperSpecError> {
        let (mut rem, mut executed, mut cycles, mut decayed) =
            (delta_samples, Vec::new(), 0u32, 0u32);
        loop {
            if let Some(p) = self
                .pending_transition
                .take_if(|p| self.transport_sample >= p.scheduled_sample)
            {
                let label = p.command.as_zh_label().into();
                executed.push(self.execute_transition(p.target_state, p.grid, label)?);
            }
            if rem == 0 {
                break;
            }
            let active_len = matches!(
                self.state,
                LooperState::Play | LooperState::Overdub | LooperState::Mute
            )
            .then_some(self.loop_length_samples)
            .flatten();
            let mut step = rem;
            if let Some(p) = &self.pending_transition {
                if p.scheduled_sample > self.transport_sample {
                    step = step.min(p.scheduled_sample - self.transport_sample);
                }
            }
            if let Some(len) = active_len {
                let until_wrap = len.saturating_sub(self.playhead_phase_samples);
                if until_wrap > 0 {
                    step = step.min(until_wrap);
                }
            }
            self.transport_sample = self.transport_sample.saturating_add(step);
            rem -= step;
            if let Some(len) = active_len {
                let next = self.playhead_phase_samples.saturating_add(step);
                if next >= len {
                    self.playhead_phase_samples = next % len;
                    self.total_completed_cycles = self.total_completed_cycles.saturating_add(1);
                    cycles = cycles.saturating_add(1);
                    if self.state == LooperState::Overdub {
                        self.active_overdub_cycles = self.active_overdub_cycles.saturating_add(1);
                    }
                    if self.config.feedback.mode.applies_in_state(self.state) {
                        let g = self.config.feedback.per_cycle_linear_gain();
                        self.layer_stack.apply_cycle_feedback_decay(g);
                        decayed = decayed.saturating_add(1);
                    }
                } else {
                    self.playhead_phase_samples = next;
                }
            }
        }
        Ok(AdvanceOutcome {
            executed_transitions: executed,
            completed_loop_cycles: cycles,
            feedback_decay_applied_cycles: decayed,
            current_state: self.state,
            transport_sample: self.transport_sample,
            playhead_phase_samples: self.playhead_phase_samples,
        })
    }

    pub fn validate_invariants(&self) -> Result<(), LooperSpecError> {
        self.config.validate()?;
        let active = matches!(
            self.state,
            LooperState::Play | LooperState::Overdub | LooperState::Mute
        );
        let bad = (active
            && (!self.layer_stack.has_base_track() || self.loop_length_samples.is_none()))
            || (self.state == LooperState::Record && self.record_start_sample.is_none())
            || self
                .loop_length_samples
                .map_or(false, |l| self.playhead_phase_samples >= l)
            || self
                .pending_transition
                .as_ref()
                .map_or(false, |p| !self.state.can_transition_to(p.target_state));
        if bad {
            return Err(LooperSpecError::InvariantViolation(
                "状态机核心不变量被破坏".into(),
            ));
        }
        Ok(())
    }

    pub fn compute_state_digest(&self) -> u64 {
        let mut h = fnv1a_bytes(FNV1A_OFFSET, &[self.state.code_id()]);
        for v in [
            self.transport_sample,
            self.loop_length_samples.map_or(0, |v| v),
            self.playhead_phase_samples,
            self.total_completed_cycles,
            self.layer_stack.active_count() as u64,
            self.layer_stack.redo_count() as u64,
            self.transition_seq,
        ] {
            h = fnv1a_bytes(h, &v.to_le_bytes());
        }
        if let Some(p) = &self.pending_transition {
            h = fnv1a_bytes(h, &[p.target_state.code_id(), p.grid.code_id()]);
            h = fnv1a_bytes(h, &p.scheduled_sample.to_le_bytes());
        }
        h
    }

    pub fn diagnostics_snapshot(&self) -> BTreeMap<String, String> {
        let bpm = self
            .inferred_tempo
            .as_ref()
            .map_or_else(|| "未推算".into(), |t| format!("{:.1}", t.inferred_bpm));
        let cnt = self.layer_stack.active_count().to_string();
        let dig = format!("0x{:016x}", self.compute_state_digest());
        BTreeMap::from([
            ("当前状态".into(), self.state.as_zh_label().into()),
            ("推算宿主速度BPM".into(), bpm),
            ("活跃叠录层数".into(), cnt),
            ("状态摘要FNV1A".into(), dig),
        ])
    }

    fn schedule_or_apply(
        &mut self,
        target: LooperState,
        grid: QuantizeGrid,
        cmd: FootswitchCommand,
    ) -> Result<(), LooperSpecError> {
        if !self.state.can_transition_to(target) {
            return Err(LooperSpecError::IllegalStateTransition(self.state, target));
        }
        let (beat_s, bar_s) = self.inferred_tempo.as_ref().map_or((None, None), |t| {
            (
                Some(t.beat_samples.round() as u64),
                Some(t.bar_samples.round() as u64),
            )
        });
        let sched = compute_quantized_trigger_sample(
            grid,
            self.transport_sample,
            self.loop_origin_sample,
            self.loop_length_samples,
            beat_s,
            bar_s,
        );
        if sched <= self.transport_sample {
            self.pending_transition = None;
            self.execute_transition(target, grid, cmd.as_zh_label().into())?;
        } else {
            self.pending_transition = Some(PendingTransition {
                target_state: target,
                grid,
                scheduled_sample: sched,
                command: cmd,
            });
        }
        Ok(())
    }

    fn execute_transition(
        &mut self,
        target: LooperState,
        grid: QuantizeGrid,
        reason: String,
    ) -> Result<TransitionRecord, LooperSpecError> {
        let from = self.state;
        if !from.can_transition_to(target) {
            return Err(LooperSpecError::IllegalStateTransition(from, target));
        }
        if from == LooperState::Overdub && matches!(target, LooperState::Play | LooperState::Mute) {
            let label = format!("叠录层#{}", self.layer_stack.active_count());
            self.layer_stack.commit_overdub_layer(
                self.transport_sample,
                self.active_overdub_cycles.max(1),
                0.65,
                self.config.feedback.per_cycle_linear_gain(),
                label,
            )?;
            self.active_overdub_cycles = 0;
        }
        match target {
            LooperState::Record => self.record_start_sample = Some(self.transport_sample),
            LooperState::Overdub => self.active_overdub_cycles = 0,
            _ => {}
        }
        self.state = target;
        self.transition_seq = self.transition_seq.saturating_add(1);
        let rec = TransitionRecord {
            seq: self.transition_seq,
            from_state: from,
            to_state: target,
            at_sample: self.transport_sample,
            grid,
            reason,
        };
        self.transition_history.push(rec.clone());
        Ok(rec)
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if linear <= 1e-12 {
        -240.0
    } else {
        20.0 * linear.log10()
    }
}

fn fnv1a_bytes(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h = (h ^ u64::from(b)).wrapping_mul(FNV1A_PRIME);
    }
    h
}

#[cfg(test)]
mod tests;
