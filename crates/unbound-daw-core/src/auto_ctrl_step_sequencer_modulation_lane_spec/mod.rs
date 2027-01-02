use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

type Res<T> = Result<T, StepSequencerError>;
use PlayDirection as D;
use StepInterpolationMode as I;
use StepSequencerError as E;

const MIN_STEP_COUNT: usize = 1;
const MAX_STEP_COUNT: usize = 64;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MIN_FREE_RATE_HZ: f64 = 0.01;
const MAX_FREE_RATE_HZ: f64 = 200.0;
const MIN_SWING_RATIO: f64 = 0.0;
const MAX_SWING_RATIO: f64 = 0.75;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_BPM: f64 = 120.0;
const MIN_DEPTH: f64 = -1.0;
const MAX_DEPTH: f64 = 1.0;
const MAX_GLIDE_MS: f64 = 10_000.0;
const MAX_MATRIX_TARGETS: usize = 64;
const MAX_HISTORY_LEN: usize = 256;
const DEFAULT_RANDOM_SEED: u64 = 0x5EED_A840_C0DE_1704;
const EPSILON: f64 = 1e-12;
const PI: f64 = core::f64::consts::PI;

pub fn spec_id() -> &'static str {
    "AUTO-CTRL-W84"
}

pub fn spec_version() -> &'static str {
    "1.0.0"
}

#[derive(Debug, Clone, PartialEq)]
pub enum StepSequencerError {
    InvalidStepCount(usize),
    StepIndexOutOfBounds(usize, usize),
    InvalidStepValue(usize, f64, PolarityMode),
    InvalidProbability(usize, f64),
    InvalidGlide(usize, f64),
    InvalidBpm(f64),
    InvalidFreeRateHz(f64),
    InvalidSwingRatio(f64),
    InvalidSampleRate(f64),
    InvalidPhase(f64),
    InvalidDeltaSeconds(f64),
    InvalidDepth(f64),
    InvalidTargetBounds(f64, f64),
    InvalidTargetBase(f64, f64, f64),
    EmptyId(&'static str),
    DuplicateId(&'static str, String),
    NotFound(&'static str, String),
    MatrixCapacityExceeded(usize),
    AllStepsSkipped,
    InvalidSubdivision(u32, u32),
    InvalidLoopWindow(usize, usize, usize),
    InvalidSlewRate(f64),
    InvalidRandomSeed,
    InvalidFrameCount(usize),
    NonFiniteOutput(&'static str),
}

impl fmt::Display for StepSequencerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStepCount(c) => write!(
                f,
                "步数超出范围：{c}（允许 {MIN_STEP_COUNT}..={MAX_STEP_COUNT}）"
            ),
            Self::StepIndexOutOfBounds(i, c) => write!(f, "步索引越界：索引 {i}，总步数 {c}"),
            Self::InvalidStepValue(i, v, p) => {
                let (lo, hi) = p.bounds();
                write!(f, "第 {i} 步数值非法：{v}，允许范围 [{lo}, {hi}]")
            }
            Self::InvalidProbability(i, p) => {
                write!(f, "第 {i} 步概率非法：{p}（允许 [0.0, 1.0]）")
            }
            Self::InvalidGlide(i, g) => write!(f, "第 {i} 步滑音参数非法：{g}"),
            Self::InvalidBpm(b) => write!(f, "速度 BPM 非法：{b}（允许 [{MIN_BPM}, {MAX_BPM}]）"),
            Self::InvalidFreeRateHz(hz) => write!(f, "自由速率非法：{hz} Hz"),
            Self::InvalidSwingRatio(s) => write!(
                f,
                "摇摆比例非法：{s}（允许 [{MIN_SWING_RATIO}, {MAX_SWING_RATIO}]）"
            ),
            Self::InvalidSampleRate(sr) => write!(f, "采样率非法：{sr} Hz"),
            Self::InvalidPhase(p) => write!(f, "相位数值非法：{p}"),
            Self::InvalidDeltaSeconds(dt) => write!(f, "时间步长非法：{dt} 秒"),
            Self::InvalidDepth(d) => {
                write!(f, "调制深度非法：{d}（允许 [{MIN_DEPTH}, {MAX_DEPTH}]）")
            }
            Self::InvalidTargetBounds(lo, hi) => write!(f, "目标边界非法：[{lo}, {hi}]"),
            Self::InvalidTargetBase(b, lo, hi) => write!(f, "目标基准值 {b} 不在 [{lo}, {hi}] 内"),
            Self::EmptyId(kind) => write!(f, "{kind}标识不能为空"),
            Self::DuplicateId(kind, id) => write!(f, "{kind}标识重复：{id}"),
            Self::NotFound(kind, id) => write!(f, "未找到{kind}：{id}"),
            Self::MatrixCapacityExceeded(m) => write!(f, "调制矩阵目标数量超出上限：{m}"),
            Self::AllStepsSkipped => write!(f, "当前循环窗口内所有步进均被跳过"),
            Self::InvalidSubdivision(n, d) => write!(f, "拍号细分非法：{n}/{d}"),
            Self::InvalidLoopWindow(s, e, c) => {
                write!(f, "循环窗口非法：起点 {s}，终点 {e}，总步数 {c}")
            }
            Self::InvalidSlewRate(r) => write!(f, "压摆速率非法：{r}"),
            Self::InvalidRandomSeed => write!(f, "随机种子不能为零"),
            Self::InvalidFrameCount(n) => write!(f, "渲染帧数非法：{n}"),
            Self::NonFiniteOutput(lbl) => write!(f, "计算结果非有限数：{lbl}"),
        }
    }
}

impl std::error::Error for StepSequencerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PolarityMode {
    Unipolar,
    Bipolar,
}

impl PolarityMode {
    pub fn bounds(self) -> (f64, f64) {
        match self {
            Self::Unipolar => (0.0, 1.0),
            Self::Bipolar => (-1.0, 1.0),
        }
    }

    pub fn baseline(self) -> f64 {
        0.0
    }

    pub fn clamp_value(self, value: f64) -> f64 {
        let (lo, hi) = self.bounds();
        value.clamp(lo, hi)
    }

    pub fn is_valid_value(self, value: f64) -> bool {
        let (lo, hi) = self.bounds();
        value.is_finite() && value >= lo - EPSILON && value <= hi + EPSILON
    }

    pub fn convert_value(self, value: f64, target: Self) -> f64 {
        let c = self.clamp_value(value);
        match (self, target) {
            (Self::Unipolar, Self::Bipolar) => (c * 2.0 - 1.0).clamp(-1.0, 1.0),
            (Self::Bipolar, Self::Unipolar) => ((c + 1.0) * 0.5).clamp(0.0, 1.0),
            _ => c,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unipolar => "单极性",
            Self::Bipolar => "双极性",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepInterpolationMode {
    StepHold,
    Linear,
    SmoothStep,
    Exponential,
    Cosine,
    CubicHermite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlayDirection {
    Forward,
    Reverse,
    PingPong,
    Random,
    RandomNoRepeat,
    BrownianWalk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeatDivision {
    Whole,
    Half,
    Quarter,
    QuarterTriplet,
    Eighth,
    EighthDotted,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    Custom { numerator: u32, denominator: u32 },
}

impl BeatDivision {
    pub fn beats_per_step(self) -> Res<f64> {
        let b = match self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::QuarterTriplet => 2.0 / 3.0,
            Self::Eighth => 0.5,
            Self::EighthDotted => 0.75,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::Sixteenth => 0.25,
            Self::SixteenthTriplet => 1.0 / 6.0,
            Self::ThirtySecond => 0.125,
            Self::Custom {
                numerator,
                denominator,
            } => {
                if numerator == 0 || denominator == 0 {
                    return Err(E::InvalidSubdivision(numerator, denominator));
                }
                4.0 * (numerator as f64) / (denominator as f64)
            }
        };
        Ok(b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RateSyncMode {
    TempoSync(BeatDivision),
    FreeHz(f64),
}

impl RateSyncMode {
    pub fn validate(self) -> Res<()> {
        match self {
            Self::TempoSync(d) => d.beats_per_step().map(|_| ()),
            Self::FreeHz(hz)
                if hz.is_finite() && (MIN_FREE_RATE_HZ..=MAX_FREE_RATE_HZ).contains(&hz) =>
            {
                Ok(())
            }
            Self::FreeHz(hz) => Err(E::InvalidFreeRateHz(hz)),
        }
    }

    pub fn steps_per_second(self, bpm: f64) -> Res<f64> {
        validate_bpm(bpm)?;
        self.validate()?;
        let rate = match self {
            Self::TempoSync(d) => (bpm / 60.0) / d.beats_per_step()?,
            Self::FreeHz(hz) => hz,
        };
        if !rate.is_finite() || rate <= 0.0 {
            return Err(E::NonFiniteOutput("步进速率"));
        }
        Ok(rate)
    }

    pub fn cycle_frequency_hz(self, bpm: f64, active_steps: usize) -> Res<f64> {
        validate_step_count(active_steps)?;
        Ok(self.steps_per_second(bpm)? / (active_steps as f64))
    }

    pub fn is_tempo_synced(self) -> bool {
        matches!(self, Self::TempoSync(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwingTarget {
    OddPairs,
    EighthPairs,
    CustomPairWidth(u32),
}

impl SwingTarget {
    pub fn pair_span(self) -> Res<usize> {
        match self {
            Self::OddPairs => Ok(1),
            Self::EighthPairs => Ok(2),
            Self::CustomPairWidth(w) if w > 0 => Ok(w as usize),
            Self::CustomPairWidth(_) => Err(E::InvalidSwingRatio(0.0)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GlideMode {
    Off,
    Always,
    PerStep,
    AccentOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepTriggerState {
    Active,
    Skipped,
    Muted,
    ProbabilityMissed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClampStrategy {
    HardClamp,
    SoftSaturate,
    FoldBack,
}

impl ClampStrategy {
    pub fn apply(self, value: f64, min: f64, max: f64) -> (f64, bool) {
        if value >= min && value <= max {
            return (value, false);
        }
        match self {
            Self::HardClamp => (value.clamp(min, max), true),
            Self::SoftSaturate => {
                let mid = 0.5 * (min + max);
                let half = 0.5 * (max - min);
                if half <= EPSILON {
                    return (mid, true);
                }
                (
                    (mid + ((value - mid) / half).tanh() * half).clamp(min, max),
                    true,
                )
            }
            Self::FoldBack => {
                let span = max - min;
                if span <= EPSILON {
                    return (min, true);
                }
                let period = 2.0 * span;
                let mut offset = (value - min) % period;
                if offset < 0.0 {
                    offset += period;
                }
                let folded = if offset <= span {
                    min + offset
                } else {
                    max - (offset - span)
                };
                (folded.clamp(min, max), true)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutputMergeMode {
    Additive,
    Multiplicative,
    Maximum,
    Minimum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportState {
    Stopped,
    Playing,
    Paused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeterministicPrng {
    state: u64,
}

impl DeterministicPrng {
    pub fn new(seed: u64) -> Res<Self> {
        if seed == 0 {
            return Err(E::InvalidRandomSeed);
        }
        Ok(Self { state: seed })
    }

    pub fn state(&self) -> u64 {
        self.state
    }

    pub fn reset(&mut self, seed: u64) -> Res<()> {
        if seed == 0 {
            return Err(E::InvalidRandomSeed);
        }
        self.state = seed;
        Ok(())
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn next_f64_unit(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }

    pub fn next_usize_bounded(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            0
        } else {
            (self.next_u64() as usize) % bound
        }
    }

    pub fn roll_probability(&mut self, probability: f64) -> bool {
        if probability <= 0.0 {
            false
        } else if probability >= 1.0 {
            true
        } else {
            self.next_f64_unit() < probability
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SequencerStep {
    pub value: f64,
    pub probability: f64,
    pub skip: bool,
    pub mute: bool,
    pub glide_enabled: bool,
    pub glide_ratio: f64,
    pub glide_ms: f64,
    pub curve: f64,
    pub accent: bool,
    pub interpolation: StepInterpolationMode,
    pub gate_ratio: f64,
}

impl SequencerStep {
    pub fn new(value: f64, interpolation: StepInterpolationMode) -> Self {
        Self {
            value,
            probability: 1.0,
            skip: false,
            mute: false,
            glide_enabled: false,
            glide_ratio: 0.0,
            glide_ms: 0.0,
            curve: 0.0,
            accent: false,
            interpolation,
            gate_ratio: 1.0,
        }
    }

    pub fn with_probability(mut self, p: f64) -> Self {
        self.probability = p;
        self
    }
    pub fn with_skip(mut self, skip: bool) -> Self {
        self.skip = skip;
        self
    }
    pub fn with_mute(mut self, mute: bool) -> Self {
        self.mute = mute;
        self
    }
    pub fn with_glide(mut self, enabled: bool, ratio: f64, glide_ms: f64) -> Self {
        self.glide_enabled = enabled;
        self.glide_ratio = ratio;
        self.glide_ms = glide_ms;
        self
    }
    pub fn with_curve(mut self, curve: f64) -> Self {
        self.curve = curve;
        self
    }
    pub fn with_accent(mut self, accent: bool) -> Self {
        self.accent = accent;
        self
    }
    pub fn with_gate_ratio(mut self, gate: f64) -> Self {
        self.gate_ratio = gate;
        self
    }

    pub fn validate(&self, index: usize, polarity: PolarityMode) -> Res<()> {
        if !polarity.is_valid_value(self.value) {
            return Err(E::InvalidStepValue(index, self.value, polarity));
        }
        check_range(
            self.probability,
            0.0,
            1.0,
            E::InvalidProbability(index, self.probability),
        )?;
        check_range(
            self.glide_ratio,
            0.0,
            1.0,
            E::InvalidGlide(index, self.glide_ratio),
        )?;
        check_range(
            self.glide_ms,
            0.0,
            MAX_GLIDE_MS,
            E::InvalidGlide(index, self.glide_ms),
        )?;
        check_range(self.curve, -1.0, 1.0, E::InvalidGlide(index, self.curve))?;
        check_range(
            self.gate_ratio,
            0.0,
            1.0,
            E::InvalidGlide(index, self.gate_ratio),
        )
    }

    pub fn should_glide(&self, global_mode: GlideMode) -> bool {
        match global_mode {
            GlideMode::Off => false,
            GlideMode::Always => true,
            GlideMode::PerStep => self.glide_enabled,
            GlideMode::AccentOnly => self.accent && self.glide_enabled,
        }
    }

    pub fn effective_glide_fraction(&self, step_duration_sec: f64, global_mode: GlideMode) -> f64 {
        if !self.should_glide(global_mode) {
            return 0.0;
        }
        let ms_ratio = if self.glide_ms > 0.0 && step_duration_sec > EPSILON {
            (self.glide_ms * 0.001) / step_duration_sec
        } else {
            0.0
        };
        self.glide_ratio.max(ms_ratio).clamp(0.0, 1.0)
    }

    pub fn convert_polarity(&mut self, from: PolarityMode, to: PolarityMode) {
        self.value = from.convert_value(self.value, to);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepLaneConfig {
    pub lane_id: String,
    pub step_count: usize,
    pub loop_start: usize,
    pub loop_end: usize,
    pub polarity: PolarityMode,
    pub direction: PlayDirection,
    pub rate_mode: RateSyncMode,
    pub bpm: f64,
    pub sample_rate_hz: f64,
    pub swing_ratio: f64,
    pub swing_target: SwingTarget,
    pub phase_offset: f64,
    pub global_glide_mode: GlideMode,
    pub default_interpolation: StepInterpolationMode,
    pub slew_rise_per_sec: f64,
    pub slew_fall_per_sec: f64,
    pub random_seed: u64,
    pub quantize_levels: Option<u32>,
    pub output_smooth_alpha: f64,
}

impl StepLaneConfig {
    pub fn default_16_step_unipolar(lane_id: impl Into<String>) -> Self {
        Self {
            lane_id: lane_id.into(),
            step_count: 16,
            loop_start: 0,
            loop_end: 15,
            polarity: PolarityMode::Unipolar,
            direction: D::Forward,
            rate_mode: RateSyncMode::TempoSync(BeatDivision::Sixteenth),
            bpm: DEFAULT_BPM,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            swing_ratio: 0.0,
            swing_target: SwingTarget::OddPairs,
            phase_offset: 0.0,
            global_glide_mode: GlideMode::PerStep,
            default_interpolation: I::Linear,
            slew_rise_per_sec: 100.0,
            slew_fall_per_sec: 100.0,
            random_seed: DEFAULT_RANDOM_SEED,
            quantize_levels: None,
            output_smooth_alpha: 1.0,
        }
    }

    pub fn default_16_step_bipolar(lane_id: impl Into<String>) -> Self {
        Self {
            polarity: PolarityMode::Bipolar,
            default_interpolation: I::SmoothStep,
            ..Self::default_16_step_unipolar(lane_id)
        }
    }

    pub fn validate(&self) -> Res<()> {
        if self.lane_id.trim().is_empty() {
            return Err(E::EmptyId("通道"));
        }
        validate_step_count(self.step_count)?;
        validate_loop_window(self.loop_start, self.loop_end, self.step_count)?;
        validate_bpm(self.bpm)?;
        validate_sample_rate(self.sample_rate_hz)?;
        validate_swing_ratio(self.swing_ratio)?;
        let _ = self.swing_target.pair_span()?;
        self.rate_mode.validate()?;
        if !self.phase_offset.is_finite() {
            return Err(E::InvalidPhase(self.phase_offset));
        }
        check_range(
            self.slew_rise_per_sec,
            EPSILON,
            f64::MAX,
            E::InvalidSlewRate(self.slew_rise_per_sec),
        )?;
        check_range(
            self.slew_fall_per_sec,
            EPSILON,
            f64::MAX,
            E::InvalidSlewRate(self.slew_fall_per_sec),
        )?;
        if self.random_seed == 0 {
            return Err(E::InvalidRandomSeed);
        }
        check_range(
            self.output_smooth_alpha,
            0.0,
            1.0,
            E::InvalidPhase(self.output_smooth_alpha),
        )
    }

    pub fn active_window_len(&self) -> usize {
        self.loop_end.saturating_sub(self.loop_start) + 1
    }
}

fn check_range(val: f64, lo: f64, hi: f64, err: StepSequencerError) -> Res<()> {
    if val.is_finite() && (lo..=hi).contains(&val) {
        Ok(())
    } else {
        Err(err)
    }
}

pub fn validate_step_count(count: usize) -> Res<()> {
    if (MIN_STEP_COUNT..=MAX_STEP_COUNT).contains(&count) {
        Ok(())
    } else {
        Err(E::InvalidStepCount(count))
    }
}

pub fn validate_loop_window(start: usize, end: usize, step_count: usize) -> Res<()> {
    if start < step_count && end < step_count && start <= end {
        Ok(())
    } else {
        Err(E::InvalidLoopWindow(start, end, step_count))
    }
}

pub fn validate_bpm(bpm: f64) -> Res<()> {
    check_range(bpm, MIN_BPM, MAX_BPM, E::InvalidBpm(bpm))
}

pub fn validate_swing_ratio(swing: f64) -> Res<()> {
    check_range(
        swing,
        MIN_SWING_RATIO,
        MAX_SWING_RATIO,
        E::InvalidSwingRatio(swing),
    )
}

pub fn validate_sample_rate(sr: f64) -> Res<()> {
    check_range(
        sr,
        MIN_SAMPLE_RATE_HZ,
        MAX_SAMPLE_RATE_HZ,
        E::InvalidSampleRate(sr),
    )
}

pub fn wrap_unit(value: f64) -> f64 {
    let rem = value.rem_euclid(1.0);
    if rem >= 1.0 || rem.abs() < EPSILON {
        0.0
    } else {
        rem
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwingPhaseMapper {
    swing_ratio: f64,
    pair_span: usize,
}

impl SwingPhaseMapper {
    pub fn new(swing_ratio: f64, target: SwingTarget) -> Res<Self> {
        validate_swing_ratio(swing_ratio)?;
        Ok(Self {
            swing_ratio,
            pair_span: target.pair_span()?,
        })
    }

    pub fn swing_ratio(&self) -> f64 {
        self.swing_ratio
    }
    pub fn pivot(&self) -> f64 {
        (1.0 + self.swing_ratio).clamp(1.0, 1.75)
    }

    pub fn warp_step_phase(&self, linear_step_phase: f64) -> Res<f64> {
        if !linear_step_phase.is_finite() {
            return Err(E::InvalidPhase(linear_step_phase));
        }
        let span = self.pair_span as f64;
        let scaled = linear_step_phase / span;
        let pair_base = (scaled / 2.0).floor() * 2.0;
        let pair_pos = scaled - pair_base;
        let pivot = self.pivot();
        let warped = if pair_pos < 1.0 {
            pair_pos * pivot
        } else {
            pivot + (pair_pos - 1.0) * (2.0 - pivot)
        };
        Ok((pair_base + warped) * span)
    }

    pub fn unwarp_step_phase(&self, swung_step_phase: f64) -> Res<f64> {
        if !swung_step_phase.is_finite() {
            return Err(E::InvalidPhase(swung_step_phase));
        }
        let span = self.pair_span as f64;
        let scaled = swung_step_phase / span;
        let pair_base = (scaled / 2.0).floor() * 2.0;
        let local = scaled - pair_base;
        let pivot = self.pivot();
        let linear = if local < pivot {
            local / pivot
        } else {
            1.0 + (local - pivot) / (2.0 - pivot).max(EPSILON)
        };
        Ok((pair_base + linear) * span)
    }

    pub fn step_duration_pair_seconds(&self, base_step_sec: f64) -> (f64, f64) {
        let pivot = self.pivot();
        (base_step_sec * pivot, base_step_sec * (2.0 - pivot))
    }
}

pub fn interpolate_step_values(
    mode: StepInterpolationMode,
    start: f64,
    end: f64,
    t: f64,
    curve: f64,
    prev: f64,
    next: f64,
) -> f64 {
    let ct = t.clamp(0.0, 1.0);
    let shaped = apply_curve_shaping(ct, curve);
    match mode {
        I::StepHold => {
            if ct >= 1.0 - EPSILON {
                end
            } else {
                start
            }
        }
        I::Linear => start + (end - start) * shaped,
        I::SmoothStep => start + (end - start) * (shaped * shaped * (3.0 - 2.0 * shaped)),
        I::Exponential => {
            let f = if curve.abs() < EPSILON {
                shaped
            } else {
                let k = curve * 4.0;
                let denom = k.exp() - 1.0;
                if denom.abs() < EPSILON {
                    shaped
                } else {
                    ((k * ct).exp() - 1.0) / denom
                }
            };
            start + (end - start) * f.clamp(0.0, 1.0)
        }
        I::Cosine => start + (end - start) * ((1.0 - (shaped * PI).cos()) * 0.5),
        I::CubicHermite => {
            let t2 = shaped * shaped;
            let t3 = t2 * shaped;
            let m0 = 0.5 * (end - prev);
            let m1 = 0.5 * (next - start);
            (2.0 * t3 - 3.0 * t2 + 1.0) * start
                + (t3 - 2.0 * t2 + shaped) * m0
                + (-2.0 * t3 + 3.0 * t2) * end
                + (t3 - t2) * m1
        }
    }
}

pub fn apply_curve_shaping(t: f64, curve: f64) -> f64 {
    let ct = t.clamp(0.0, 1.0);
    let cc = curve.clamp(-1.0, 1.0);
    if cc.abs() < EPSILON {
        return ct;
    }
    let power = if cc > 0.0 {
        1.0 + cc * 3.0
    } else {
        1.0 / (1.0 + (-cc) * 3.0)
    };
    ct.powf(power).clamp(0.0, 1.0)
}

pub fn apply_slew_limiter(
    current: f64,
    target: f64,
    dt_sec: f64,
    rise_rate: f64,
    fall_rate: f64,
) -> f64 {
    if dt_sec <= 0.0 {
        return current;
    }
    let delta = target - current;
    if delta > 0.0 {
        current + delta.min(rise_rate * dt_sec)
    } else if delta < 0.0 {
        current + delta.max(-fall_rate * dt_sec)
    } else {
        current
    }
}

pub fn apply_quantize(value: f64, polarity: PolarityMode, levels: Option<u32>) -> f64 {
    let (lo, hi) = polarity.bounds();
    let clamped = value.clamp(lo, hi);
    let Some(count) = levels else { return clamped };
    if count < 2 {
        return clamped;
    }
    let span = hi - lo;
    let steps = (count - 1) as f64;
    (lo + ((((clamped - lo) / span) * steps).round() / steps) * span).clamp(lo, hi)
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepAdvanceEvent {
    pub from_index: usize,
    pub to_index: usize,
    pub trigger_state: StepTriggerState,
    pub skipped_indices: Vec<usize>,
    pub wrapped_cycle: bool,
    pub emitted_value: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepCursor {
    pub current_index: usize,
    pub previous_index: usize,
    pub ping_pong_forward: bool,
    pub total_advances: u64,
    pub wrapped_cycles: u64,
    pub last_random_index: Option<usize>,
}

impl StepCursor {
    pub fn new(loop_start: usize, loop_end: usize, direction: PlayDirection) -> Self {
        let initial = match direction {
            D::Reverse => loop_end,
            _ => loop_start,
        };
        Self {
            current_index: initial,
            previous_index: initial,
            ping_pong_forward: true,
            total_advances: 0,
            wrapped_cycles: 0,
            last_random_index: None,
        }
    }

    pub fn step_once(
        &mut self,
        steps: &[SequencerStep],
        ls: usize,
        le: usize,
        dir: PlayDirection,
        rng: &mut DeterministicPrng,
    ) -> Res<StepAdvanceEvent> {
        validate_loop_window(ls, le, steps.len())?;
        let win = le - ls + 1;
        let active: Vec<usize> = (ls..=le).filter(|&i| !steps[i].skip).collect();
        if active.is_empty() {
            return Err(E::AllStepsSkipped);
        }
        let from = self.current_index.clamp(ls, le);
        let (mut skipped, mut wrapped, mut cand) = (Vec::new(), false, from);
        match dir {
            D::Forward | D::Reverse => {
                let fwd = dir == D::Forward;
                for _ in 0..win {
                    cand = if fwd {
                        if cand >= le {
                            wrapped = true;
                            ls
                        } else {
                            cand + 1
                        }
                    } else if cand <= ls {
                        wrapped = true;
                        le
                    } else {
                        cand - 1
                    };
                    if !steps[cand].skip {
                        break;
                    }
                    skipped.push(cand);
                }
            }
            D::PingPong if ls == le => {
                cand = ls;
                wrapped = true;
            }
            D::PingPong => {
                for _ in 0..(win * 2) {
                    if self.ping_pong_forward {
                        if cand >= le {
                            self.ping_pong_forward = false;
                            cand = cand.saturating_sub(1).max(ls);
                        } else {
                            cand += 1;
                        }
                    } else if cand <= ls {
                        self.ping_pong_forward = true;
                        wrapped = true;
                        cand = (cand + 1).min(le);
                    } else {
                        cand = cand.saturating_sub(1).max(ls);
                    }
                    if !steps[cand].skip {
                        break;
                    }
                    skipped.push(cand);
                }
            }
            D::Random => {
                cand = active[rng.next_usize_bounded(active.len())];
                wrapped = cand <= from;
                self.last_random_index = Some(cand);
            }
            D::RandomNoRepeat => {
                let pool: Vec<usize> = active
                    .iter()
                    .copied()
                    .filter(|&i| Some(i) != self.last_random_index)
                    .collect();
                cand = if pool.is_empty() {
                    active[0]
                } else {
                    pool[rng.next_usize_bounded(pool.len())]
                };
                wrapped = cand <= from;
                self.last_random_index = Some(cand);
            }
            D::BrownianWalk => {
                let pos = match active.iter().position(|&i| i == from) {
                    Some(p) => p,
                    None => 0,
                };
                let np = match rng.next_usize_bounded(3) {
                    0 => pos.saturating_sub(1),
                    1 => pos,
                    _ => (pos + 1).min(active.len() - 1),
                };
                cand = active[np];
                wrapped = cand == ls && from != ls;
            }
        }
        self.previous_index = from;
        self.current_index = cand;
        self.total_advances = self.total_advances.saturating_add(1);
        if wrapped {
            self.wrapped_cycles = self.wrapped_cycles.saturating_add(1);
        }
        let tgt = &steps[cand];
        let trigger_state = if tgt.mute {
            StepTriggerState::Muted
        } else if rng.roll_probability(tgt.probability) {
            StepTriggerState::Active
        } else {
            StepTriggerState::ProbabilityMissed
        };
        let emitted_value = match trigger_state {
            StepTriggerState::Active => tgt.value,
            StepTriggerState::Muted => 0.0,
            _ => steps[from].value,
        };
        Ok(StepAdvanceEvent {
            from_index: from,
            to_index: cand,
            trigger_state,
            skipped_indices: skipped,
            wrapped_cycle: wrapped,
            emitted_value,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationTargetSpec {
    pub target_id: String,
    pub base_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub clamp_strategy: ClampStrategy,
    pub merge_mode: OutputMergeMode,
    pub enabled: bool,
}

impl ModulationTargetSpec {
    pub fn new(
        target_id: impl Into<String>,
        base_value: f64,
        min_value: f64,
        max_value: f64,
    ) -> Res<Self> {
        let spec = Self {
            target_id: target_id.into(),
            base_value,
            min_value,
            max_value,
            clamp_strategy: ClampStrategy::HardClamp,
            merge_mode: OutputMergeMode::Additive,
            enabled: true,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn with_clamp_strategy(mut self, s: ClampStrategy) -> Self {
        self.clamp_strategy = s;
        self
    }
    pub fn with_merge_mode(mut self, m: OutputMergeMode) -> Self {
        self.merge_mode = m;
        self
    }
    pub fn span(&self) -> f64 {
        self.max_value - self.min_value
    }

    pub fn validate(&self) -> Res<()> {
        if self.target_id.trim().is_empty() {
            return Err(E::EmptyId("目标"));
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(E::InvalidTargetBounds(self.min_value, self.max_value));
        }
        if !self.base_value.is_finite()
            || self.base_value < self.min_value - EPSILON
            || self.base_value > self.max_value + EPSILON
        {
            return Err(E::InvalidTargetBase(
                self.base_value,
                self.min_value,
                self.max_value,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationMatrixRoute {
    pub lane_id: String,
    pub target_id: String,
    pub depth: f64,
    pub invert: bool,
    pub enabled: bool,
}

impl ModulationMatrixRoute {
    pub fn new(lane_id: impl Into<String>, target_id: impl Into<String>, depth: f64) -> Res<Self> {
        let route = Self {
            lane_id: lane_id.into(),
            target_id: target_id.into(),
            depth,
            invert: false,
            enabled: true,
        };
        route.validate()?;
        Ok(route)
    }

    pub fn with_invert(mut self, invert: bool) -> Self {
        self.invert = invert;
        self
    }

    pub fn validate(&self) -> Res<()> {
        if self.lane_id.trim().is_empty() {
            return Err(E::EmptyId("通道"));
        }
        if self.target_id.trim().is_empty() {
            return Err(E::EmptyId("目标"));
        }
        if !self.depth.is_finite() || !(MIN_DEPTH..=MAX_DEPTH).contains(&self.depth) {
            return Err(E::InvalidDepth(self.depth));
        }
        Ok(())
    }

    pub fn compute_contribution(&self, lane_value: f64, target_span: f64) -> f64 {
        if !self.enabled {
            return 0.0;
        }
        lane_value * self.depth * (if self.invert { -1.0 } else { 1.0 }) * target_span
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetEvaluation {
    pub target_id: String,
    pub base_value: f64,
    pub raw_delta: f64,
    pub clamped_value: f64,
    pub was_clamped: bool,
    pub contributing_routes: usize,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModulationDepthMatrix {
    targets: BTreeMap<String, ModulationTargetSpec>,
    routes: BTreeMap<(String, String), ModulationMatrixRoute>,
}

impl ModulationDepthMatrix {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_target(&mut self, spec: ModulationTargetSpec) -> Res<()> {
        spec.validate()?;
        if self.targets.contains_key(&spec.target_id) {
            return Err(E::DuplicateId("目标", spec.target_id));
        }
        if self.targets.len() >= MAX_MATRIX_TARGETS {
            return Err(E::MatrixCapacityExceeded(MAX_MATRIX_TARGETS));
        }
        self.targets.insert(spec.target_id.clone(), spec);
        Ok(())
    }

    pub fn remove_target(&mut self, target_id: &str) -> Res<ModulationTargetSpec> {
        let Some(removed) = self.targets.remove(target_id) else {
            return Err(E::NotFound("目标", target_id.to_string()));
        };
        let keys: Vec<(String, String)> = self
            .routes
            .keys()
            .filter(|(_, tid)| tid == target_id)
            .cloned()
            .collect();
        for key in keys {
            self.routes.remove(&key);
        }
        Ok(removed)
    }

    pub fn target_count(&self) -> usize {
        self.targets.len()
    }
    pub fn route_count(&self) -> usize {
        self.routes.len()
    }

    pub fn set_route(&mut self, route: ModulationMatrixRoute) -> Res<()> {
        route.validate()?;
        if !self.targets.contains_key(&route.target_id) {
            return Err(E::NotFound("目标", route.target_id));
        }
        self.routes
            .insert((route.lane_id.clone(), route.target_id.clone()), route);
        Ok(())
    }

    pub fn evaluate_targets(
        &self,
        outs: &BTreeMap<String, f64>,
    ) -> Res<BTreeMap<String, TargetEvaluation>> {
        let mut results = BTreeMap::new();
        for (tid, spec) in &self.targets {
            if !spec.enabled {
                results.insert(
                    tid.clone(),
                    TargetEvaluation {
                        target_id: tid.clone(),
                        base_value: spec.base_value,
                        raw_delta: 0.0,
                        clamped_value: spec.base_value,
                        was_clamped: false,
                        contributing_routes: 0,
                    },
                );
                continue;
            }
            let span = spec.span();
            let mut cs = Vec::new();
            for ((lid, rtid), r) in &self.routes {
                if rtid == tid
                    && r.enabled
                    && let Some(&v) = outs.get(lid)
                {
                    if !v.is_finite() {
                        return Err(E::NonFiniteOutput("通道输出"));
                    }
                    cs.push(r.compute_contribution(v, span));
                }
            }
            let (raw_delta, unclamped) = match spec.merge_mode {
                OutputMergeMode::Additive => {
                    let s: f64 = cs.iter().sum();
                    (s, spec.base_value + s)
                }
                OutputMergeMode::Multiplicative => {
                    let v = spec.base_value * cs.iter().fold(1.0, |a, d| a * (1.0 + d / span));
                    (v - spec.base_value, v)
                }
                OutputMergeMode::Maximum => {
                    let m = cs.iter().copied().fold(0.0_f64, f64::max);
                    (m, spec.base_value + m)
                }
                OutputMergeMode::Minimum => {
                    let m = cs.iter().copied().fold(0.0_f64, f64::min);
                    (m, spec.base_value + m)
                }
            };
            if !unclamped.is_finite() {
                return Err(E::NonFiniteOutput("矩阵输出"));
            }
            let (clamped_value, was_clamped) =
                spec.clamp_strategy
                    .apply(unclamped, spec.min_value, spec.max_value);
            results.insert(
                tid.clone(),
                TargetEvaluation {
                    target_id: tid.clone(),
                    base_value: spec.base_value,
                    raw_delta,
                    clamped_value,
                    was_clamped,
                    contributing_routes: cs.len(),
                },
            );
        }
        Ok(results)
    }

    pub fn routed_lane_ids(&self) -> BTreeSet<String> {
        self.routes.keys().map(|(l, _)| l.clone()).collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepSequencerLane {
    config: StepLaneConfig,
    steps: Vec<SequencerStep>,
    cursor: StepCursor,
    prng: DeterministicPrng,
    phase_in_step: f64,
    linear_total_phase: f64,
    current_smoothed_value: f64,
    last_emitted_value: f64,
    history: Vec<f64>,
}

impl StepSequencerLane {
    pub fn new(config: StepLaneConfig) -> Res<Self> {
        config.validate()?;
        let steps =
            vec![
                SequencerStep::new(config.polarity.baseline(), config.default_interpolation);
                config.step_count
            ];
        let cursor = StepCursor::new(config.loop_start, config.loop_end, config.direction);
        let prng = DeterministicPrng::new(config.random_seed)?;
        let baseline = config.polarity.baseline();
        Ok(Self {
            config,
            steps,
            cursor,
            prng,
            phase_in_step: 0.0,
            linear_total_phase: 0.0,
            current_smoothed_value: baseline,
            last_emitted_value: baseline,
            history: Vec::new(),
        })
    }

    pub fn config(&self) -> &StepLaneConfig {
        &self.config
    }
    pub fn steps(&self) -> &[SequencerStep] {
        &self.steps
    }
    pub fn current_value(&self) -> f64 {
        self.current_smoothed_value
    }
    pub fn history(&self) -> &[f64] {
        &self.history
    }

    pub fn get_step(&self, index: usize) -> Res<&SequencerStep> {
        self.steps
            .get(index)
            .ok_or(E::StepIndexOutOfBounds(index, self.steps.len()))
    }

    pub fn set_step(&mut self, index: usize, step: SequencerStep) -> Res<()> {
        if index >= self.steps.len() {
            return Err(E::StepIndexOutOfBounds(index, self.steps.len()));
        }
        step.validate(index, self.config.polarity)?;
        self.steps[index] = step;
        Ok(())
    }

    pub fn set_step_count(&mut self, new_count: usize) -> Res<()> {
        validate_step_count(new_count)?;
        self.steps.resize(
            new_count,
            SequencerStep::new(
                self.config.polarity.baseline(),
                self.config.default_interpolation,
            ),
        );
        self.config.step_count = new_count;
        if self.config.loop_start >= new_count {
            self.config.loop_start = 0;
        }
        if self.config.loop_end >= new_count {
            self.config.loop_end = new_count - 1;
        }
        if self.cursor.current_index >= new_count {
            self.cursor.current_index = self.config.loop_start;
        }
        Ok(())
    }

    pub fn set_bpm(&mut self, bpm: f64) -> Res<()> {
        validate_bpm(bpm)?;
        self.config.bpm = bpm;
        Ok(())
    }

    pub fn set_rate_mode(&mut self, mode: RateSyncMode) -> Res<()> {
        mode.validate()?;
        self.config.rate_mode = mode;
        Ok(())
    }

    pub fn set_swing(&mut self, swing_ratio: f64, target: SwingTarget) -> Res<()> {
        validate_swing_ratio(swing_ratio)?;
        let _ = target.pair_span()?;
        self.config.swing_ratio = swing_ratio;
        self.config.swing_target = target;
        Ok(())
    }

    pub fn set_polarity(&mut self, new_polarity: PolarityMode) {
        let old = self.config.polarity;
        if old == new_polarity {
            return;
        }
        for s in &mut self.steps {
            s.convert_polarity(old, new_polarity);
        }
        self.current_smoothed_value = old.convert_value(self.current_smoothed_value, new_polarity);
        self.last_emitted_value = old.convert_value(self.last_emitted_value, new_polarity);
        self.config.polarity = new_polarity;
    }

    pub fn retrigger(&mut self) {
        self.cursor = StepCursor::new(
            self.config.loop_start,
            self.config.loop_end,
            self.config.direction,
        );
        self.phase_in_step = 0.0;
        self.linear_total_phase = 0.0;
        if let Some(step) = self.steps.get(self.cursor.current_index) {
            let v = if step.mute { 0.0 } else { step.value };
            self.last_emitted_value = v;
            self.current_smoothed_value = v;
        }
    }

    fn record_history(&mut self, v: f64) {
        if self.history.len() >= MAX_HISTORY_LEN {
            self.history.remove(0);
        }
        self.history.push(v);
    }

    fn interp_at(&self, idx: usize, start: f64, end: f64, t: f64) -> f64 {
        let (s, e) = (self.config.loop_start, self.config.loop_end);
        let prev = if idx <= s { e } else { idx - 1 };
        let next = if idx >= e { s } else { idx + 1 };
        let next2 = if next >= e { s } else { next + 1 };
        let st = &self.steps[idx];
        interpolate_step_values(
            st.interpolation,
            start,
            end,
            t,
            st.curve,
            self.steps[prev].value,
            self.steps[next2].value,
        )
    }

    pub fn tick_seconds(&mut self, dt_sec: f64) -> Res<f64> {
        if !dt_sec.is_finite() || dt_sec < 0.0 {
            return Err(E::InvalidDeltaSeconds(dt_sec));
        }
        let sps = self.config.rate_mode.steps_per_second(self.config.bpm)?;
        self.linear_total_phase += dt_sec * sps;
        let mapper = SwingPhaseMapper::new(self.config.swing_ratio, self.config.swing_target)?;
        let frac = wrap_unit(mapper.warp_step_phase(self.linear_total_phase)?);
        let prev_phase = self.phase_in_step;
        let mut advances = (prev_phase + dt_sec * sps).floor() as usize;
        if advances == 0 && frac < prev_phase {
            advances = 1;
        }
        self.phase_in_step = frac;
        for _ in 0..advances {
            let evt = self.cursor.step_once(
                &self.steps,
                self.config.loop_start,
                self.config.loop_end,
                self.config.direction,
                &mut self.prng,
            )?;
            self.last_emitted_value = evt.emitted_value;
        }
        let idx = self.cursor.current_index;
        let next_i = if idx >= self.config.loop_end {
            self.config.loop_start
        } else {
            idx + 1
        };
        let st = &self.steps[idx];
        let start = if st.mute {
            0.0
        } else {
            self.last_emitted_value
        };
        let end = if self.steps[next_i].mute {
            0.0
        } else {
            self.steps[next_i].value
        };
        let gf = st.effective_glide_fraction(1.0 / sps, self.config.global_glide_mode);
        let raw = if frac > st.gate_ratio && !st.should_glide(self.config.global_glide_mode) {
            self.config.polarity.baseline()
        } else {
            self.interp_at(
                idx,
                start,
                end,
                if gf > EPSILON {
                    (frac / gf).clamp(0.0, 1.0)
                } else {
                    frac
                },
            )
        };
        let q = apply_quantize(raw, self.config.polarity, self.config.quantize_levels);
        let slewed = apply_slew_limiter(
            self.current_smoothed_value,
            q,
            dt_sec,
            self.config.slew_rise_per_sec,
            self.config.slew_fall_per_sec,
        );
        let sm = self.config.polarity.clamp_value(
            self.current_smoothed_value
                + (slewed - self.current_smoothed_value) * self.config.output_smooth_alpha,
        );
        self.current_smoothed_value = sm;
        self.record_history(sm);
        Ok(sm)
    }

    pub fn sync_to_host_beat(&mut self, beat_pos: f64) -> Res<f64> {
        if !beat_pos.is_finite() {
            return Err(E::InvalidPhase(beat_pos));
        }
        let bps = match self.config.rate_mode {
            RateSyncMode::TempoSync(div) => div.beats_per_step()?,
            RateSyncMode::FreeHz(hz) => (self.config.bpm / 60.0) / hz,
        };
        let active_len = self.config.active_window_len();
        let shifted = beat_pos / bps + self.config.phase_offset * (active_len as f64);
        let mapper = SwingPhaseMapper::new(self.config.swing_ratio, self.config.swing_target)?;
        let cycle_pos = mapper
            .warp_step_phase(shifted)?
            .rem_euclid(active_len as f64);
        let frac = wrap_unit(cycle_pos);
        let idx = (self.config.loop_start + cycle_pos.floor() as usize).min(self.config.loop_end);
        self.cursor.previous_index = self.cursor.current_index;
        self.cursor.current_index = idx;
        self.phase_in_step = frac;
        self.linear_total_phase = shifted;
        let next_i = if idx >= self.config.loop_end {
            self.config.loop_start
        } else {
            idx + 1
        };
        let st = &self.steps[idx];
        let start = if st.mute || st.skip { 0.0 } else { st.value };
        let end = if self.steps[next_i].mute || self.steps[next_i].skip {
            0.0
        } else {
            self.steps[next_i].value
        };
        let val = apply_quantize(
            self.interp_at(idx, start, end, frac),
            self.config.polarity,
            self.config.quantize_levels,
        );
        self.last_emitted_value = start;
        self.current_smoothed_value = val;
        self.record_history(val);
        Ok(val)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepSequencerEngine {
    lanes: BTreeMap<String, StepSequencerLane>,
    matrix: ModulationDepthMatrix,
    transport: TransportState,
    bpm: f64,
    sample_rate_hz: f64,
    host_beat_pos: f64,
}

impl StepSequencerEngine {
    pub fn new() -> Self {
        Self {
            lanes: BTreeMap::new(),
            matrix: ModulationDepthMatrix::new(),
            transport: TransportState::Stopped,
            bpm: DEFAULT_BPM,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            host_beat_pos: 0.0,
        }
    }

    pub fn transport_state(&self) -> TransportState {
        self.transport
    }
    pub fn bpm(&self) -> f64 {
        self.bpm
    }
    pub fn host_beat_pos(&self) -> f64 {
        self.host_beat_pos
    }
    pub fn matrix(&self) -> &ModulationDepthMatrix {
        &self.matrix
    }
    pub fn matrix_mut(&mut self) -> &mut ModulationDepthMatrix {
        &mut self.matrix
    }

    pub fn add_lane(&mut self, mut lane: StepSequencerLane) -> Res<()> {
        let id = lane.config().lane_id.clone();
        if self.lanes.contains_key(&id) {
            return Err(E::DuplicateId("通道", id));
        }
        lane.set_bpm(self.bpm)?;
        self.lanes.insert(id, lane);
        Ok(())
    }

    pub fn remove_lane(&mut self, id: &str) -> Res<StepSequencerLane> {
        match self.lanes.remove(id) {
            Some(l) => Ok(l),
            None => Err(E::NotFound("通道", id.to_string())),
        }
    }

    pub fn set_bpm(&mut self, bpm: f64) -> Res<()> {
        validate_bpm(bpm)?;
        self.bpm = bpm;
        for lane in self.lanes.values_mut() {
            lane.set_bpm(bpm)?;
        }
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sr: f64) -> Res<()> {
        validate_sample_rate(sr)?;
        self.sample_rate_hz = sr;
        Ok(())
    }

    pub fn start(&mut self) {
        self.transport = TransportState::Playing;
    }
    pub fn pause(&mut self) {
        self.transport = TransportState::Paused;
    }

    pub fn stop(&mut self) {
        self.transport = TransportState::Stopped;
        self.host_beat_pos = 0.0;
        for lane in self.lanes.values_mut() {
            lane.retrigger();
        }
    }

    pub fn advance_seconds(&mut self, dt_sec: f64) -> Res<BTreeMap<String, f64>> {
        if !dt_sec.is_finite() || dt_sec < 0.0 {
            return Err(E::InvalidDeltaSeconds(dt_sec));
        }
        let mut out = BTreeMap::new();
        if self.transport != TransportState::Playing {
            for (id, lane) in &self.lanes {
                out.insert(id.clone(), lane.current_value());
            }
            return Ok(out);
        }
        self.host_beat_pos += dt_sec * (self.bpm / 60.0);
        for (id, lane) in &mut self.lanes {
            out.insert(id.clone(), lane.tick_seconds(dt_sec)?);
        }
        Ok(out)
    }

    pub fn sync_host_beat(&mut self, beat_pos: f64) -> Res<BTreeMap<String, f64>> {
        if !beat_pos.is_finite() {
            return Err(E::InvalidPhase(beat_pos));
        }
        self.host_beat_pos = beat_pos;
        let mut out = BTreeMap::new();
        for (id, lane) in &mut self.lanes {
            out.insert(id.clone(), lane.sync_to_host_beat(beat_pos)?);
        }
        Ok(out)
    }

    pub fn evaluate_matrix(&self) -> Res<BTreeMap<String, TargetEvaluation>> {
        let out: BTreeMap<String, f64> = self
            .lanes
            .iter()
            .map(|(id, l)| (id.clone(), l.current_value()))
            .collect();
        self.matrix.evaluate_targets(&out)
    }

    pub fn render_block_targets(&mut self, frame_count: usize) -> Res<BTreeMap<String, Vec<f64>>> {
        if frame_count == 0 {
            return Err(E::InvalidFrameCount(frame_count));
        }
        let dt = 1.0 / self.sample_rate_hz;
        let mut series: BTreeMap<String, Vec<f64>> = self
            .matrix
            .targets
            .keys()
            .map(|id| (id.clone(), Vec::with_capacity(frame_count)))
            .collect();
        for _ in 0..frame_count {
            let outs = self.advance_seconds(dt)?;
            for (tid, ev) in self.matrix.evaluate_targets(&outs)? {
                if let Some(b) = series.get_mut(&tid) {
                    b.push(ev.clamped_value);
                }
            }
        }
        Ok(series)
    }
}

#[cfg(test)]
mod tests;
