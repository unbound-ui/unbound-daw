use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_BPM_DEFAULT: f64 = 1.0;
const MAX_BPM_DEFAULT: f64 = 999.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const DEFAULT_PPQ: u32 = 960;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 15_360;
const SECONDS_PER_MINUTE: f64 = 60.0;
const NEAR_CONSTANT_REL_EPS: f64 = 1.0e-9;
const CONTINUITY_BPM_EPS: f64 = 1.0e-6;
const MONOTONIC_BEAT_EPS: f64 = 1.0e-12;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

const GL16_HALF_TABLE: [(f64, f64); 8] = [
    (0.095_012_509_837_637_44, 0.189_450_610_455_068_5),
    (0.281_603_550_779_258_9, 0.182_603_415_044_923_58),
    (0.458_016_777_657_227_37, 0.169_156_519_395_002_54),
    (0.617_876_244_402_643_8, 0.149_595_988_816_576_74),
    (0.755_404_408_355_003, 0.124_628_971_255_533_88),
    (0.865_631_202_387_831_8, 0.095_158_511_682_492_78),
    (0.944_575_023_073_232_6, 0.062_253_523_938_647_89),
    (0.989_400_934_991_649_9, 0.027_152_459_411_754_096),
];

#[derive(Debug, Clone, PartialEq)]
pub enum TempoMapError {
    EmptyTempoNodes,
    FirstNodeNotAtZero(f64),
    NonMonotonicNodeBeat(usize, f64, f64),
    InvalidBpm(f64, f64, f64, f64),
    InvalidSCurveTension(f64, f64),
    InvalidSampleRate(u32),
    InvalidPpq(u32),
    InvalidTimeSignature(&'static str),
    InvalidBarBeatTick(u32, u16, u32),
    InvalidPosition(&'static str, f64),
    InvalidSolverConfig(&'static str),
    NewtonDidNotConverge(usize, f64, f64, u32),
    RoundTripBoundExceeded(u32, f64, f64),
    InvalidRangePolicy(f64, f64),
    InvalidAnchor(&'static str),
}

impl fmt::Display for TempoMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTempoNodes => write!(f, "速度轨为空，需至少一个拍号 0 节点"),
            Self::FirstNodeNotAtZero(b) => write!(f, "首节点必须位于拍号 0.0，当前 {b:.6}"),
            Self::NonMonotonicNodeBeat(i, p, c) => {
                write!(f, "第 {i} 节点拍号非递增：{p:.6}->{c:.6}")
            }
            Self::InvalidBpm(b, v, l, h) => {
                write!(f, "拍号 {b:.4} 速度 {v:.4} 超出 [{l:.1},{h:.1}]")
            }
            Self::InvalidSCurveTension(b, t) => {
                write!(f, "拍号 {b:.4} 的 S 型张力 {t:.4} 超出 [0,1]")
            }
            Self::InvalidSampleRate(hz) => write!(f, "采样率 {hz} Hz 超出有效范围"),
            Self::InvalidPpq(ppq) => write!(f, "PPQ={ppq} 超出有效范围"),
            Self::InvalidTimeSignature(msg) => write!(f, "拍号配置非法：{msg}"),
            Self::InvalidBarBeatTick(b, bt, tk) => write!(f, "小节拍刻度 ({b}:{bt}:{tk}) 越界"),
            Self::InvalidPosition(kind, v) => write!(f, "{kind}位置 {v} 非法，须为非负有限数"),
            Self::InvalidSolverConfig(r) => write!(f, "牛顿求解器配置非法：{r}"),
            Self::NewtonDidNotConverge(s, t, r, n) => {
                write!(f, "第 {s} 段 {n} 次未收敛：{t:.6}s 残差 {r:.2e}")
            }
            Self::RoundTripBoundExceeded(hz, wb, ws) => {
                write!(f, "{hz}Hz 往返超限：拍差 {wb:.2e} 采样差 {ws:.2e}")
            }
            Self::InvalidRangePolicy(l, h) => write!(f, "速度范围策略 [{l:.2},{h:.2}] 非法"),
            Self::InvalidAnchor(msg) => write!(f, "时间轴锚点非法：{msg}"),
        }
    }
}

impl std::error::Error for TempoMapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleRatePreset {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
    Custom(u32),
}

impl SampleRatePreset {
    pub fn hz(self) -> Result<u32, TempoMapError> {
        let rate = match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
            Self::Custom(v) => v,
        };
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate) {
            return Err(TempoMapError::InvalidSampleRate(rate));
        }
        Ok(rate)
    }

    pub fn standard_presets() -> [Self; 6] {
        [
            Self::Hz44100,
            Self::Hz48000,
            Self::Hz88200,
            Self::Hz96000,
            Self::Hz176400,
            Self::Hz192000,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SamplePosition {
    pub sample_index: u64,
    pub sub_sample_offset: f64,
    pub exact_samples: f64,
}

impl SamplePosition {
    pub fn from_fractional(exact_samples: f64) -> Result<Self, TempoMapError> {
        if !exact_samples.is_finite() || exact_samples < -1.0e-9 {
            return Err(TempoMapError::InvalidPosition("采样", exact_samples));
        }
        let clamped = exact_samples.max(0.0);
        let idx = clamped.round() as u64;
        Ok(Self {
            sample_index: idx,
            sub_sample_offset: clamped - idx as f64,
            exact_samples: clamped,
        })
    }

    pub fn from_integer(sample_index: u64) -> Self {
        Self {
            sample_index,
            sub_sample_offset: 0.0,
            exact_samples: sample_index as f64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BarBeatTick {
    pub bar: u32,
    pub beat_in_bar: u16,
    pub tick: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeSignatureEvent {
    pub bar: u32,
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignatureEvent {
    pub fn new(bar: u32, numerator: u16, denominator: u16) -> Result<Self, TempoMapError> {
        let ok_num = (1..=64).contains(&numerator);
        let ok_den = (1..=64).contains(&denominator) && denominator.is_power_of_two();
        if bar == 0 || !ok_num || !ok_den {
            return Err(TempoMapError::InvalidTimeSignature(
                "小节号、分子或分母非法",
            ));
        }
        Ok(Self {
            bar,
            numerator,
            denominator,
        })
    }

    pub fn quarter_beats_per_bar(self) -> f64 {
        f64::from(self.numerator) * self.quarter_beats_per_beat_unit()
    }

    pub fn quarter_beats_per_beat_unit(self) -> f64 {
        4.0 / f64::from(self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct CompiledTimeSignatureSpan {
    event: TimeSignatureEvent,
    start_beat: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeSignatureMap {
    ppq: u32,
    spans: Vec<CompiledTimeSignatureSpan>,
}

impl TimeSignatureMap {
    pub fn common_time(ppq: u32) -> Result<Self, TempoMapError> {
        Self::new(vec![TimeSignatureEvent::new(1, 4, 4)?], ppq)
    }

    pub fn new(events: Vec<TimeSignatureEvent>, ppq: u32) -> Result<Self, TempoMapError> {
        if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
            return Err(TempoMapError::InvalidPpq(ppq));
        }
        if events.is_empty() {
            return Err(TempoMapError::InvalidTimeSignature("拍号轨为空"));
        }
        if events[0].bar != 1 {
            return Err(TempoMapError::InvalidTimeSignature(
                "首拍号必须位于第 1 小节",
            ));
        }
        let mut spans = Vec::with_capacity(events.len());
        let mut cursor = 0.0_f64;
        for (idx, &ev) in events.iter().enumerate() {
            TimeSignatureEvent::new(ev.bar, ev.numerator, ev.denominator)?;
            if idx > 0 && ev.bar <= events[idx - 1].bar {
                return Err(TempoMapError::InvalidTimeSignature("拍号小节号未严格递增"));
            }
            spans.push(CompiledTimeSignatureSpan {
                event: ev,
                start_beat: cursor,
            });
            if let Some(nxt) = events.get(idx + 1) {
                cursor += f64::from(nxt.bar - ev.bar) * ev.quarter_beats_per_bar();
            }
        }
        Ok(Self { ppq, spans })
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn bar_beat_tick_to_beats(&self, bbt: BarBeatTick) -> Result<f64, TempoMapError> {
        if bbt.bar == 0 || bbt.beat_in_bar == 0 {
            return Err(TempoMapError::InvalidBarBeatTick(
                bbt.bar,
                bbt.beat_in_bar,
                bbt.tick,
            ));
        }
        let span = &self.spans[self
            .spans
            .partition_point(|s| s.event.bar <= bbt.bar)
            .saturating_sub(1)];
        let tpu = (f64::from(self.ppq) * span.event.quarter_beats_per_beat_unit()).round() as u32;
        if bbt.beat_in_bar > span.event.numerator || tpu == 0 || bbt.tick >= tpu {
            return Err(TempoMapError::InvalidBarBeatTick(
                bbt.bar,
                bbt.beat_in_bar,
                bbt.tick,
            ));
        }
        let bars = f64::from(bbt.bar - span.event.bar) * span.event.quarter_beats_per_bar();
        let beats = f64::from(bbt.beat_in_bar - 1) * span.event.quarter_beats_per_beat_unit();
        Ok(span.start_beat + bars + beats + f64::from(bbt.tick) / f64::from(self.ppq))
    }

    pub fn beats_to_bar_beat_tick(&self, quarter_beats: f64) -> Result<BarBeatTick, TempoMapError> {
        validate_non_negative(quarter_beats, "拍号")?;
        let pos = self
            .spans
            .partition_point(|s| s.start_beat <= quarter_beats + MONOTONIC_BEAT_EPS)
            .saturating_sub(1);
        let span = &self.spans[pos];
        let tpu = (f64::from(self.ppq) * span.event.quarter_beats_per_beat_unit()).round() as u64;
        let tpb = tpu * u64::from(span.event.numerator);
        let ticks =
            ((quarter_beats - span.start_beat).max(0.0) * f64::from(self.ppq)).round() as u64;
        let (bar_off, rem) = if tpb == 0 {
            (0, 0)
        } else {
            (ticks / tpb, ticks % tpb)
        };
        let (beat_off, tick) = if tpu == 0 {
            (0, 0)
        } else {
            (rem / tpu, (rem % tpu) as u32)
        };
        Ok(BarBeatTick {
            bar: span.event.bar.saturating_add(bar_off as u32),
            beat_in_bar: (beat_off as u16).saturating_add(1),
            tick,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TempoRampCurve {
    StepConstant,
    Linear,
    Logarithmic,
    SCurve { tension: f64 },
}

impl TempoRampCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StepConstant => "分段常数阶跃",
            Self::Linear => "线性斜坡渐变",
            Self::Logarithmic => "对数（指数比例）斜坡渐变",
            Self::SCurve { .. } => "S型平滑斜坡渐变",
        }
    }

    pub fn kind_code(self) -> u8 {
        match self {
            Self::StepConstant => 0,
            Self::Linear => 1,
            Self::Logarithmic => 2,
            Self::SCurve { .. } => 3,
        }
    }

    pub fn is_smooth_ramp(self) -> bool {
        !matches!(self, Self::StepConstant)
    }

    pub fn validate(self, beat: f64) -> Result<(), TempoMapError> {
        if let Self::SCurve { tension } = self
            && (!tension.is_finite() || !(0.0..=1.0).contains(&tension))
        {
            return Err(TempoMapError::InvalidSCurveTension(beat, tension));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoNode {
    pub beat: f64,
    pub bpm: f64,
    pub curve_to_next: TempoRampCurve,
}

impl TempoNode {
    pub fn new(beat: f64, bpm: f64, curve_to_next: TempoRampCurve) -> Self {
        Self {
            beat,
            bpm,
            curve_to_next,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoRangePolicy {
    pub min_bpm: f64,
    pub max_bpm: f64,
}

impl Default for TempoRangePolicy {
    fn default() -> Self {
        Self {
            min_bpm: MIN_BPM_DEFAULT,
            max_bpm: MAX_BPM_DEFAULT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NewtonSolverConfig {
    pub max_iterations: u32,
    pub time_tolerance_seconds: f64,
    pub beat_tolerance: f64,
    pub min_derivative_floor: f64,
    pub quadrature_subdivisions: u32,
}

impl Default for NewtonSolverConfig {
    fn default() -> Self {
        Self {
            max_iterations: 48,
            time_tolerance_seconds: 1.0e-13,
            beat_tolerance: 1.0e-13,
            min_derivative_floor: 1.0e-12,
            quadrature_subdivisions: 4,
        }
    }
}

impl NewtonSolverConfig {
    pub fn validate(self) -> Result<(), TempoMapError> {
        let ok_t = self.time_tolerance_seconds.is_finite()
            && self.time_tolerance_seconds > 0.0
            && self.time_tolerance_seconds <= 1.0e-6;
        let ok_b = self.beat_tolerance.is_finite()
            && self.beat_tolerance > 0.0
            && self.beat_tolerance <= 1.0e-6;
        if !(4..=256).contains(&self.max_iterations) {
            return Err(TempoMapError::InvalidSolverConfig(
                "最大迭代次数须在 [4, 256] 内",
            ));
        }
        if !ok_t {
            return Err(TempoMapError::InvalidSolverConfig(
                "时间容差须在 (0, 1e-6] 秒内",
            ));
        }
        if !ok_b {
            return Err(TempoMapError::InvalidSolverConfig(
                "拍号容差须在 (0, 1e-6] 拍内",
            ));
        }
        if !self.min_derivative_floor.is_finite() || self.min_derivative_floor <= 0.0 {
            return Err(TempoMapError::InvalidSolverConfig("导数下限须为正有限数"));
        }
        if !(1..=64).contains(&self.quadrature_subdivisions) {
            return Err(TempoMapError::InvalidSolverConfig(
                "高斯-勒让德子区间须在 [1, 64] 内",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NewtonConvergenceStats {
    pub used_newton: bool,
    pub iterations: u32,
    pub bisection_fallbacks: u32,
    pub final_time_residual_seconds: f64,
    pub converged: bool,
}

impl NewtonConvergenceStats {
    fn analytic(residual: f64) -> Self {
        Self {
            used_newton: false,
            iterations: 0,
            bisection_fallbacks: 0,
            final_time_residual_seconds: residual,
            converged: true,
        }
    }

    fn newton_ok(iterations: u32, bisection_fallbacks: u32, residual: f64) -> Self {
        Self {
            used_newton: true,
            iterations,
            bisection_fallbacks,
            final_time_residual_seconds: residual,
            converged: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledTempoSegment {
    pub index: usize,
    pub start_beat: f64,
    pub end_beat: Option<f64>,
    pub start_bpm: f64,
    pub end_bpm: f64,
    pub curve: TempoRampCurve,
    pub start_seconds: f64,
    pub duration_seconds: Option<f64>,
}

impl CompiledTempoSegment {
    pub fn delta_beats(&self) -> Option<f64> {
        self.end_beat.map(|eb| eb - self.start_beat)
    }

    pub fn instantaneous_bpm_at_u(&self, u: f64) -> f64 {
        let uc = u.clamp(0.0, 1.0);
        let diff = self.end_bpm - self.start_bpm;
        match self.curve {
            TempoRampCurve::StepConstant => self.start_bpm,
            TempoRampCurve::Linear => self.start_bpm + diff * uc,
            TempoRampCurve::Logarithmic => {
                let ratio = self.end_bpm / self.start_bpm;
                if (ratio - 1.0).abs() <= NEAR_CONSTANT_REL_EPS {
                    self.start_bpm + diff * uc
                } else {
                    self.start_bpm * ratio.powf(uc)
                }
            }
            TempoRampCurve::SCurve { tension } => {
                self.start_bpm + diff * s_curve_weight(uc, tension)
            }
        }
    }

    pub fn integrate_local_seconds(
        &self,
        local_beat: f64,
        solver: NewtonSolverConfig,
    ) -> Result<f64, TempoMapError> {
        validate_non_negative(local_beat, "拍号")?;
        if local_beat == 0.0 {
            return Ok(0.0);
        }
        let Some(db) = self.delta_beats() else {
            return Ok(local_beat * SECONDS_PER_MINUTE / self.start_bpm);
        };
        let u = (local_beat / db).clamp(0.0, 1.0);
        let (t0, t1) = (self.start_bpm, self.end_bpm);
        Ok(match self.curve {
            TempoRampCurve::StepConstant => local_beat * SECONDS_PER_MINUTE / t0,
            TempoRampCurve::Linear => integrate_linear_seconds(db, t0, t1, u),
            TempoRampCurve::Logarithmic => integrate_logarithmic_seconds(db, t0, t1, u),
            TempoRampCurve::SCurve { tension } => {
                integrate_s_curve_seconds(db, t0, t1, tension, u, solver.quadrature_subdivisions)
            }
        })
    }

    pub fn invert_local_seconds(
        &self,
        local_seconds: f64,
        solver: NewtonSolverConfig,
    ) -> Result<(f64, NewtonConvergenceStats), TempoMapError> {
        validate_non_negative(local_seconds, "时间")?;
        if local_seconds == 0.0 {
            return Ok((0.0, NewtonConvergenceStats::analytic(0.0)));
        }
        let Some(db) = self.delta_beats() else {
            let lb = local_seconds * self.start_bpm / SECONDS_PER_MINUTE;
            return Ok((lb, NewtonConvergenceStats::analytic(0.0)));
        };
        let seg_dur = self.duration_seconds.map_or(0.0, |v| v);
        if (local_seconds - seg_dur).abs() <= solver.time_tolerance_seconds {
            return Ok((
                db,
                NewtonConvergenceStats::analytic((local_seconds - seg_dur).abs()),
            ));
        }
        let target = local_seconds.clamp(0.0, seg_dur);
        let (t0, t1) = (self.start_bpm, self.end_bpm);
        let lb = match self.curve {
            TempoRampCurve::StepConstant => (target * t0 / SECONDS_PER_MINUTE).clamp(0.0, db),
            TempoRampCurve::Linear => {
                invert_linear_closed_form(db, t0, t1, target).clamp(0.0, 1.0) * db
            }
            TempoRampCurve::Logarithmic => {
                invert_logarithmic_closed_form(db, t0, t1, target).clamp(0.0, 1.0) * db
            }
            TempoRampCurve::SCurve { tension } => {
                return self.solve_bracketed_newton(db, seg_dur, target, tension, solver);
            }
        };
        let res = (self.integrate_local_seconds(lb, solver)? - target).abs();
        Ok((lb, NewtonConvergenceStats::analytic(res)))
    }

    fn solve_bracketed_newton(
        &self,
        db: f64,
        seg_dur: f64,
        target: f64,
        tension: f64,
        solver: NewtonSolverConfig,
    ) -> Result<(f64, NewtonConvergenceStats), TempoMapError> {
        let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
        let mut u = if seg_dur > 0.0 {
            (target / seg_dur).clamp(0.0, 1.0)
        } else {
            0.5
        };
        let mut fallbacks = 0u32;
        let mut last_res = f64::INFINITY;
        let subs = solver.quadrature_subdivisions;
        for iter in 1..=solver.max_iterations {
            let f_val =
                integrate_s_curve_seconds(db, self.start_bpm, self.end_bpm, tension, u, subs)
                    - target;
            last_res = f_val.abs();
            if f_val < 0.0 {
                lo = u;
            } else {
                hi = u;
            }
            if last_res <= solver.time_tolerance_seconds || (hi - lo) * db <= solver.beat_tolerance
            {
                return Ok((
                    u * db,
                    NewtonConvergenceStats::newton_ok(iter, fallbacks, last_res),
                ));
            }
            let deriv = (db * SECONDS_PER_MINUTE) / self.instantaneous_bpm_at_u(u);
            let cand = if deriv.is_finite() && deriv >= solver.min_derivative_floor {
                u - f_val / deriv
            } else {
                f64::NAN
            };
            let next_u = if cand > lo && cand < hi {
                cand
            } else {
                fallbacks += 1;
                0.5 * (lo + hi)
            };
            let step_beats = (next_u - u).abs() * db;
            u = next_u;
            if step_beats <= solver.beat_tolerance * 0.25 {
                let eval =
                    integrate_s_curve_seconds(db, self.start_bpm, self.end_bpm, tension, u, subs);
                let check = (eval - target).abs();
                if check <= solver.time_tolerance_seconds * 4.0 {
                    return Ok((
                        u * db,
                        NewtonConvergenceStats::newton_ok(iter, fallbacks, check),
                    ));
                }
            }
        }
        Err(TempoMapError::NewtonDidNotConverge(
            self.index,
            target,
            last_res,
            solver.max_iterations,
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JunctionContinuityKind {
    C1Smooth,
    C0Continuous,
    StepDiscontinuity,
}

impl JunctionContinuityKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::C1Smooth => "C1 一阶导数连续",
            Self::C0Continuous => "C0 速度值连续（斜率折点）",
            Self::StepDiscontinuity => "阶跃不连续（瞬时变速）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JunctionContinuityRecord {
    pub junction_beat: f64,
    pub junction_seconds: f64,
    pub left_end_bpm: f64,
    pub right_start_bpm: f64,
    pub bpm_jump: f64,
    pub kind: JunctionContinuityKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMapValidationReport {
    pub strictly_monotonic_beats: bool,
    pub strictly_monotonic_seconds: bool,
    pub time_boundary_continuous: bool,
    pub max_boundary_time_gap_seconds: f64,
    pub c1_junction_count: usize,
    pub c0_junction_count: usize,
    pub step_discontinuity_count: usize,
    pub junctions: Vec<JunctionContinuityRecord>,
    pub diagnostics_zh: Vec<String>,
}

impl TempoMapValidationReport {
    pub fn is_valid(&self) -> bool {
        self.strictly_monotonic_beats
            && self.strictly_monotonic_seconds
            && self.time_boundary_continuous
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InversionResult {
    pub beat: f64,
    pub segment_index: usize,
    pub instantaneous_bpm: f64,
    pub stats: NewtonConvergenceStats,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AnchorKind {
    Playhead,
    LoopStart,
    LoopEnd,
    ClipStart,
    Marker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleRateAnchorMode {
    MusicalBeatLocked,
    WallClockSecondsLocked,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineAnchor {
    pub id: String,
    pub kind: AnchorKind,
    pub beat: f64,
    pub seconds: f64,
    pub sample_position: SamplePosition,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnchorRecalcDelta {
    pub id: String,
    pub kind: AnchorKind,
    pub beat_drift: f64,
    pub seconds_drift: f64,
    pub old_sample_index: u64,
    pub new_sample_index: u64,
    pub new_sub_sample_offset: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SampleRateRecalcReport {
    pub old_sample_rate_hz: u32,
    pub new_sample_rate_hz: u32,
    pub mode: SampleRateAnchorMode,
    pub max_beat_drift: f64,
    pub max_seconds_drift: f64,
    pub zero_drift_verified: bool,
    pub anchor_deltas: BTreeMap<String, AnchorRecalcDelta>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundTripGuaranteeConfig {
    pub sample_points_per_segment: usize,
    pub tail_probe_beats: f64,
    pub max_beat_error_exact_sample: f64,
    pub max_sample_error_exact_beat: f64,
    pub max_integer_sample_round_trip_samples: f64,
}

impl Default for RoundTripGuaranteeConfig {
    fn default() -> Self {
        Self {
            sample_points_per_segment: 16,
            tail_probe_beats: 8.0,
            max_beat_error_exact_sample: 1.0e-10,
            max_sample_error_exact_beat: 1.0e-7,
            max_integer_sample_round_trip_samples: 0.500_001,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoundTripVerificationReport {
    pub sample_rate_hz: u32,
    pub probes_tested: usize,
    pub max_beat_to_exact_sample_to_beat_error: f64,
    pub max_sample_to_beat_to_sample_error: f64,
    pub max_integer_sample_to_beat_to_sample_error: f64,
    pub max_newton_iterations_observed: u32,
    pub total_bisection_fallbacks: u32,
    pub worst_beat_probe: f64,
    pub guaranteed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoRampSampleMap {
    sample_rate_hz: u32,
    range_policy: TempoRangePolicy,
    solver_config: NewtonSolverConfig,
    time_signatures: TimeSignatureMap,
    nodes: Vec<TempoNode>,
    segments: Vec<CompiledTempoSegment>,
}

impl TempoRampSampleMap {
    pub fn build(
        nodes: Vec<TempoNode>,
        sample_rate: SampleRatePreset,
        time_signatures: TimeSignatureMap,
        range_policy: TempoRangePolicy,
        solver_config: NewtonSolverConfig,
    ) -> Result<Self, TempoMapError> {
        let sample_rate_hz = sample_rate.hz()?;
        let p = range_policy;
        let ok = p.min_bpm.is_finite()
            && p.max_bpm.is_finite()
            && p.min_bpm > 0.0
            && p.max_bpm >= p.min_bpm;
        if !ok {
            return Err(TempoMapError::InvalidRangePolicy(p.min_bpm, p.max_bpm));
        }
        solver_config.validate()?;
        if nodes.is_empty() {
            return Err(TempoMapError::EmptyTempoNodes);
        }
        for (idx, n) in nodes.iter().enumerate() {
            validate_non_negative(n.beat, "拍号")?;
            if !n.bpm.is_finite() || n.bpm < p.min_bpm || n.bpm > p.max_bpm {
                return Err(TempoMapError::InvalidBpm(
                    n.beat, n.bpm, p.min_bpm, p.max_bpm,
                ));
            }
            n.curve_to_next.validate(n.beat)?;
            if idx == 0 && n.beat.abs() > MONOTONIC_BEAT_EPS {
                return Err(TempoMapError::FirstNodeNotAtZero(n.beat));
            }
            if idx > 0 && n.beat <= nodes[idx - 1].beat + MONOTONIC_BEAT_EPS {
                return Err(TempoMapError::NonMonotonicNodeBeat(
                    idx,
                    nodes[idx - 1].beat,
                    n.beat,
                ));
            }
        }
        let mut segments = Vec::with_capacity(nodes.len());
        let mut cursor_sec = 0.0_f64;
        for (idx, &curr) in nodes.iter().enumerate() {
            let next = nodes.get(idx + 1).copied();
            let (end_beat, end_bpm, curve) = match next {
                Some(n) => {
                    let eb = if matches!(curr.curve_to_next, TempoRampCurve::StepConstant) {
                        curr.bpm
                    } else {
                        n.bpm
                    };
                    (Some(n.beat), eb, curr.curve_to_next)
                }
                None => (None, curr.bpm, TempoRampCurve::StepConstant),
            };
            let mut seg = CompiledTempoSegment {
                index: idx,
                start_beat: curr.beat,
                end_beat,
                start_bpm: curr.bpm,
                end_bpm,
                curve,
                start_seconds: cursor_sec,
                duration_seconds: None,
            };
            if let Some(eb) = end_beat {
                let dur = seg.integrate_local_seconds(eb - curr.beat, solver_config)?;
                cursor_sec += dur;
                seg.duration_seconds = Some(dur);
            }
            segments.push(seg);
        }
        Ok(Self {
            sample_rate_hz,
            range_policy,
            solver_config,
            time_signatures,
            nodes,
            segments,
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn time_signatures(&self) -> &TimeSignatureMap {
        &self.time_signatures
    }

    pub fn segments(&self) -> &[CompiledTempoSegment] {
        &self.segments
    }

    pub fn total_mapped_beats(&self) -> f64 {
        self.nodes.last().map_or(0.0, |n| n.beat)
    }

    pub fn total_mapped_seconds(&self) -> f64 {
        self.segments.last().map_or(0.0, |s| s.start_seconds)
    }

    pub fn instantaneous_bpm_at_beat(&self, beat: f64) -> Result<f64, TempoMapError> {
        validate_non_negative(beat, "拍号")?;
        let seg = self.find_segment_for_beat(beat);
        let Some(db) = seg.delta_beats() else {
            return Ok(seg.start_bpm);
        };
        Ok(seg.instantaneous_bpm_at_u(((beat - seg.start_beat) / db).clamp(0.0, 1.0)))
    }

    pub fn beat_to_seconds(&self, beat: f64) -> Result<f64, TempoMapError> {
        validate_non_negative(beat, "拍号")?;
        let seg = self.find_segment_for_beat(beat);
        Ok(seg.start_seconds
            + seg.integrate_local_seconds(beat - seg.start_beat, self.solver_config)?)
    }

    pub fn beat_to_sample_position(&self, beat: f64) -> Result<SamplePosition, TempoMapError> {
        SamplePosition::from_fractional(
            self.beat_to_seconds(beat)? * f64::from(self.sample_rate_hz),
        )
    }

    pub fn seconds_to_beat(&self, seconds: f64) -> Result<InversionResult, TempoMapError> {
        validate_non_negative(seconds, "时间")?;
        let seg = self.find_segment_for_seconds(seconds);
        let (lb, stats) =
            seg.invert_local_seconds((seconds - seg.start_seconds).max(0.0), self.solver_config)?;
        let bpm = match seg.delta_beats() {
            Some(db) if db > 0.0 => seg.instantaneous_bpm_at_u((lb / db).clamp(0.0, 1.0)),
            _ => seg.start_bpm,
        };
        Ok(InversionResult {
            beat: seg.start_beat + lb,
            segment_index: seg.index,
            instantaneous_bpm: bpm,
            stats,
        })
    }

    pub fn sample_index_to_beat(
        &self,
        sample_index: u64,
    ) -> Result<InversionResult, TempoMapError> {
        self.fractional_sample_to_beat(sample_index as f64)
    }

    pub fn fractional_sample_to_beat(
        &self,
        exact_samples: f64,
    ) -> Result<InversionResult, TempoMapError> {
        if !exact_samples.is_finite() || exact_samples < 0.0 {
            return Err(TempoMapError::InvalidPosition("采样", exact_samples));
        }
        self.seconds_to_beat(exact_samples / f64::from(self.sample_rate_hz))
    }

    pub fn bar_beat_tick_to_sample_position(
        &self,
        bbt: BarBeatTick,
    ) -> Result<SamplePosition, TempoMapError> {
        self.beat_to_sample_position(self.time_signatures.bar_beat_tick_to_beats(bbt)?)
    }

    pub fn sample_position_to_bar_beat_tick(
        &self,
        position: SamplePosition,
    ) -> Result<(BarBeatTick, InversionResult), TempoMapError> {
        let inv = self.fractional_sample_to_beat(position.exact_samples)?;
        Ok((self.time_signatures.beats_to_bar_beat_tick(inv.beat)?, inv))
    }

    pub fn validate_monotonicity_and_continuity(&self) -> TempoMapValidationReport {
        let (mut mono_b, mut mono_s, mut cont_ok) = (true, true, true);
        let mut max_gap = 0.0_f64;
        let (mut c1, mut c0, mut step_cnt) = (0usize, 0usize, 0usize);
        let mut junctions = Vec::new();
        let mut diagnostics_zh = Vec::new();

        for (idx, seg) in self.segments.iter().enumerate() {
            if let (Some(eb), Some(dur)) = (seg.end_beat, seg.duration_seconds) {
                if eb <= seg.start_beat + MONOTONIC_BEAT_EPS {
                    mono_b = false;
                    diagnostics_zh.push(format!("错误：第 {idx} 段拍号非严格递增"));
                }
                if dur <= 0.0 || !dur.is_finite() {
                    mono_s = false;
                    diagnostics_zh.push(format!("错误：第 {idx} 段积分时长非正"));
                }
                let mut prev_t = -1.0_f64;
                for s in 0..=8 {
                    let lb = (s as f64 / 8.0) * (eb - seg.start_beat);
                    if let Ok(t) = seg.integrate_local_seconds(lb, self.solver_config) {
                        if s > 0 && t <= prev_t {
                            mono_s = false;
                            diagnostics_zh.push(format!("错误：第 {idx} 段内部时间非严格递增"));
                        }
                        prev_t = t;
                    }
                }
            }
            if let Some(next) = self.segments.get(idx + 1) {
                let left_end = seg.start_seconds + seg.duration_seconds.map_or(0.0, |d| d);
                let gap = (left_end - next.start_seconds).abs();
                max_gap = max_gap.max(gap);
                if gap > 1.0e-12 {
                    cont_ok = false;
                    diagnostics_zh.push(format!("错误：第 {idx} 段边界时间跳变 {gap:.3e} 秒"));
                }
                let jump = (seg.end_bpm - next.start_bpm).abs();
                let s_diff =
                    (segment_boundary_slope(seg, 1.0) - segment_boundary_slope(next, 0.0)).abs();
                let kind = if jump > CONTINUITY_BPM_EPS {
                    step_cnt += 1;
                    diagnostics_zh.push(format!(
                        "提示：拍号 {:.4} 阶跃变速 {:.2} -> {:.2} BPM",
                        next.start_beat, seg.end_bpm, next.start_bpm
                    ));
                    JunctionContinuityKind::StepDiscontinuity
                } else if s_diff <= CONTINUITY_BPM_EPS {
                    c1 += 1;
                    JunctionContinuityKind::C1Smooth
                } else {
                    c0 += 1;
                    JunctionContinuityKind::C0Continuous
                };
                junctions.push(JunctionContinuityRecord {
                    junction_beat: next.start_beat,
                    junction_seconds: next.start_seconds,
                    left_end_bpm: seg.end_bpm,
                    right_start_bpm: next.start_bpm,
                    bpm_jump: jump,
                    kind,
                });
            }
        }
        TempoMapValidationReport {
            strictly_monotonic_beats: mono_b,
            strictly_monotonic_seconds: mono_s,
            time_boundary_continuous: cont_ok,
            max_boundary_time_gap_seconds: max_gap,
            c1_junction_count: c1,
            c0_junction_count: c0,
            step_discontinuity_count: step_cnt,
            junctions,
            diagnostics_zh,
        }
    }

    pub fn switch_sample_rate(
        &self,
        new_rate: SampleRatePreset,
        mode: SampleRateAnchorMode,
        anchors: &[TimelineAnchor],
    ) -> Result<(Self, Vec<TimelineAnchor>, SampleRateRecalcReport), TempoMapError> {
        let new_hz = new_rate.hz()?;
        let mut seen = BTreeSet::new();
        for a in anchors {
            if a.id.trim().is_empty() {
                return Err(TempoMapError::InvalidAnchor("标识不能为空白"));
            }
            if !seen.insert(a.id.clone()) {
                return Err(TempoMapError::InvalidAnchor("标识重复"));
            }
        }
        let mut recalc = self.clone();
        recalc.sample_rate_hz = new_hz;
        let mut updated = Vec::with_capacity(anchors.len());
        let mut deltas = BTreeMap::new();
        let (mut max_bd, mut max_sd) = (0.0_f64, 0.0_f64);

        for a in anchors {
            let (nb, ns, np) = match mode {
                SampleRateAnchorMode::MusicalBeatLocked => {
                    let s = recalc.beat_to_seconds(a.beat)?;
                    (
                        a.beat,
                        s,
                        SamplePosition::from_fractional(s * f64::from(new_hz))?,
                    )
                }
                SampleRateAnchorMode::WallClockSecondsLocked => {
                    let inv = recalc.seconds_to_beat(a.seconds)?;
                    (
                        inv.beat,
                        a.seconds,
                        SamplePosition::from_fractional(a.seconds * f64::from(new_hz))?,
                    )
                }
            };
            let (bd, sd) = ((nb - a.beat).abs(), (ns - a.seconds).abs());
            max_bd = max_bd.max(bd);
            max_sd = max_sd.max(sd);
            updated.push(TimelineAnchor {
                id: a.id.clone(),
                kind: a.kind,
                beat: nb,
                seconds: ns,
                sample_position: np,
            });
            deltas.insert(
                a.id.clone(),
                AnchorRecalcDelta {
                    id: a.id.clone(),
                    kind: a.kind,
                    beat_drift: bd,
                    seconds_drift: sd,
                    old_sample_index: a.sample_position.sample_index,
                    new_sample_index: np.sample_index,
                    new_sub_sample_offset: np.sub_sample_offset,
                },
            );
        }
        let report = SampleRateRecalcReport {
            old_sample_rate_hz: self.sample_rate_hz,
            new_sample_rate_hz: new_hz,
            mode,
            max_beat_drift: max_bd,
            max_seconds_drift: max_sd,
            zero_drift_verified: max_bd <= 1.0e-12 && max_sd <= 1.0e-12,
            anchor_deltas: deltas,
        };
        Ok((recalc, updated, report))
    }

    pub fn verify_playhead_round_trip(
        &self,
        config: RoundTripGuaranteeConfig,
    ) -> Result<RoundTripVerificationReport, TempoMapError> {
        let mut probes = Vec::new();
        let n = config.sample_points_per_segment.max(2);
        for seg in &self.segments {
            let span = seg
                .end_beat
                .map_or(config.tail_probe_beats.max(1.0), |eb| eb - seg.start_beat);
            for i in 0..=n {
                probes.push(seg.start_beat + span * (i as f64 / n as f64));
            }
        }
        let (mut max_bsb, mut max_sbs, mut max_isbs, mut worst_b) =
            (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        let (mut max_iters, mut fallbacks) = (0u32, 0u32);
        for &beat in &probes {
            let pos = self.beat_to_sample_position(beat)?;
            let inv = self.fractional_sample_to_beat(pos.exact_samples)?;
            let b_err = (inv.beat - beat).abs();
            if b_err > max_bsb {
                max_bsb = b_err;
                worst_b = beat;
            }
            max_iters = max_iters.max(inv.stats.iterations);
            fallbacks += inv.stats.bisection_fallbacks;
            let pos_back = self.beat_to_sample_position(inv.beat)?;
            max_sbs = max_sbs.max((pos_back.exact_samples - pos.exact_samples).abs());
            let int_inv = self.sample_index_to_beat(pos.sample_index)?;
            let int_back = self.beat_to_sample_position(int_inv.beat)?;
            max_isbs = max_isbs.max((int_back.exact_samples - pos.sample_index as f64).abs());
        }
        let guaranteed = max_bsb <= config.max_beat_error_exact_sample
            && max_sbs <= config.max_sample_error_exact_beat
            && max_isbs <= config.max_integer_sample_round_trip_samples;
        if !guaranteed {
            return Err(TempoMapError::RoundTripBoundExceeded(
                self.sample_rate_hz,
                max_bsb,
                max_sbs.max(max_isbs),
            ));
        }
        Ok(RoundTripVerificationReport {
            sample_rate_hz: self.sample_rate_hz,
            probes_tested: probes.len(),
            max_beat_to_exact_sample_to_beat_error: max_bsb,
            max_sample_to_beat_to_sample_error: max_sbs,
            max_integer_sample_to_beat_to_sample_error: max_isbs,
            max_newton_iterations_observed: max_iters,
            total_bisection_fallbacks: fallbacks,
            worst_beat_probe: worst_b,
            guaranteed,
        })
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        let mut mix = |bytes: &[u8]| {
            for &b in bytes {
                h = (h ^ u64::from(b)).wrapping_mul(FNV1A_PRIME);
            }
        };
        mix(&self.sample_rate_hz.to_le_bytes());
        mix(&self.time_signatures.ppq().to_le_bytes());
        mix(&(self.nodes.len() as u32).to_le_bytes());
        for n in &self.nodes {
            mix(&(if n.beat == 0.0 { 0.0_f64 } else { n.beat })
                .to_bits()
                .to_le_bytes());
            mix(&n.bpm.to_bits().to_le_bytes());
            mix(&[n.curve_to_next.kind_code()]);
            if let TempoRampCurve::SCurve { tension } = n.curve_to_next {
                mix(&tension.to_bits().to_le_bytes());
            }
        }
        h
    }

    fn find_segment_for_beat(&self, beat: f64) -> &CompiledTempoSegment {
        &self.segments[self
            .segments
            .partition_point(|s| s.start_beat <= beat)
            .saturating_sub(1)]
    }

    fn find_segment_for_seconds(&self, seconds: f64) -> &CompiledTempoSegment {
        &self.segments[self
            .segments
            .partition_point(|s| s.start_seconds <= seconds)
            .saturating_sub(1)]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayheadLocatorSnapshot {
    pub beat: f64,
    pub seconds: f64,
    pub sample_position: SamplePosition,
    pub bar_beat_tick: BarBeatTick,
    pub instantaneous_bpm: f64,
    pub segment_index: usize,
    pub sample_rate_hz: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayheadTempoController {
    map: TempoRampSampleMap,
    playhead_beat: f64,
    anchors: BTreeMap<String, TimelineAnchor>,
}

impl PlayheadTempoController {
    pub fn new(map: TempoRampSampleMap) -> Result<Self, TempoMapError> {
        let mut ctrl = Self {
            map,
            playhead_beat: 0.0,
            anchors: BTreeMap::new(),
        };
        ctrl.sync_playhead_anchor()?;
        Ok(ctrl)
    }

    pub fn map(&self) -> &TempoRampSampleMap {
        &self.map
    }

    pub fn register_anchor_at_beat(
        &mut self,
        id: impl Into<String>,
        kind: AnchorKind,
        beat: f64,
    ) -> Result<TimelineAnchor, TempoMapError> {
        let key = id.into();
        if key.trim().is_empty() {
            return Err(TempoMapError::InvalidAnchor("标识不能为空白"));
        }
        if self.anchors.contains_key(&key) {
            return Err(TempoMapError::InvalidAnchor("标识重复"));
        }
        let anchor = TimelineAnchor {
            id: key.clone(),
            kind,
            beat,
            seconds: self.map.beat_to_seconds(beat)?,
            sample_position: self.map.beat_to_sample_position(beat)?,
        };
        self.anchors.insert(key, anchor.clone());
        Ok(anchor)
    }

    pub fn seek_to_beat(&mut self, beat: f64) -> Result<PlayheadLocatorSnapshot, TempoMapError> {
        validate_non_negative(beat, "拍号")?;
        self.playhead_beat = beat;
        self.sync_playhead_anchor()
    }

    pub fn seek_to_sample_index(
        &mut self,
        sample_index: u64,
    ) -> Result<PlayheadLocatorSnapshot, TempoMapError> {
        let inv = self.map.sample_index_to_beat(sample_index)?;
        self.seek_to_beat(inv.beat)
    }

    pub fn seek_to_bar_beat_tick(
        &mut self,
        bbt: BarBeatTick,
    ) -> Result<PlayheadLocatorSnapshot, TempoMapError> {
        let beat = self.map.time_signatures().bar_beat_tick_to_beats(bbt)?;
        self.seek_to_beat(beat)
    }

    pub fn switch_sample_rate(
        &mut self,
        new_rate: SampleRatePreset,
        mode: SampleRateAnchorMode,
    ) -> Result<SampleRateRecalcReport, TempoMapError> {
        let existing: Vec<TimelineAnchor> = self.anchors.values().cloned().collect();
        let (new_map, updated, report) = self.map.switch_sample_rate(new_rate, mode, &existing)?;
        self.map = new_map;
        self.anchors.clear();
        for a in updated {
            if a.id == "playhead" {
                self.playhead_beat = a.beat;
            }
            self.anchors.insert(a.id.clone(), a);
        }
        Ok(report)
    }

    pub fn sample_span_between_beats(
        &self,
        start_beat: f64,
        end_beat: f64,
    ) -> Result<f64, TempoMapError> {
        let s0 = self.map.beat_to_sample_position(start_beat)?;
        let s1 = self.map.beat_to_sample_position(end_beat)?;
        Ok(s1.exact_samples - s0.exact_samples)
    }

    pub fn current_snapshot(&self) -> Result<PlayheadLocatorSnapshot, TempoMapError> {
        let b = self.playhead_beat;
        Ok(PlayheadLocatorSnapshot {
            beat: b,
            seconds: self.map.beat_to_seconds(b)?,
            sample_position: self.map.beat_to_sample_position(b)?,
            bar_beat_tick: self.map.time_signatures().beats_to_bar_beat_tick(b)?,
            instantaneous_bpm: self.map.instantaneous_bpm_at_beat(b)?,
            segment_index: self.map.find_segment_for_beat(b).index,
            sample_rate_hz: self.map.sample_rate_hz(),
        })
    }

    fn sync_playhead_anchor(&mut self) -> Result<PlayheadLocatorSnapshot, TempoMapError> {
        let snap = self.current_snapshot()?;
        self.anchors.insert(
            "playhead".to_string(),
            TimelineAnchor {
                id: "playhead".to_string(),
                kind: AnchorKind::Playhead,
                beat: snap.beat,
                seconds: snap.seconds,
                sample_position: snap.sample_position,
            },
        );
        Ok(snap)
    }
}

pub fn default_ppq() -> u32 {
    DEFAULT_PPQ
}

pub fn s_curve_weight(u: f64, tension: f64) -> f64 {
    let (uc, t) = (u.clamp(0.0, 1.0), tension.clamp(0.0, 1.0));
    let cubic = uc * uc * (3.0 - 2.0 * uc);
    let quintic = uc * uc * uc * (uc * (6.0 * uc - 15.0) + 10.0);
    cubic + t * (quintic - cubic)
}

pub fn s_curve_slope(u: f64, tension: f64) -> f64 {
    let (uc, t) = (u.clamp(0.0, 1.0), tension.clamp(0.0, 1.0));
    let d_cubic = 6.0 * uc * (1.0 - uc);
    let d_quintic = 30.0 * uc * uc * (1.0 - uc) * (1.0 - uc);
    d_cubic + t * (d_quintic - d_cubic)
}

fn segment_boundary_slope(seg: &CompiledTempoSegment, u: f64) -> f64 {
    let Some(db) = seg.delta_beats() else {
        return 0.0;
    };
    if db <= MONOTONIC_BEAT_EPS {
        return 0.0;
    }
    match seg.curve {
        TempoRampCurve::StepConstant => 0.0,
        TempoRampCurve::Linear => (seg.end_bpm - seg.start_bpm) / db,
        TempoRampCurve::Logarithmic => {
            let ratio = seg.end_bpm / seg.start_bpm;
            if (ratio - 1.0).abs() <= NEAR_CONSTANT_REL_EPS {
                (seg.end_bpm - seg.start_bpm) / db
            } else {
                seg.instantaneous_bpm_at_u(u) * ratio.ln() / db
            }
        }
        TempoRampCurve::SCurve { tension } => {
            (seg.end_bpm - seg.start_bpm) * s_curve_slope(u, tension) / db
        }
    }
}

fn integrate_linear_seconds(db: f64, t0: f64, t1: f64, u: f64) -> f64 {
    let rel = (t1 - t0) / t0;
    if rel.abs() <= NEAR_CONSTANT_REL_EPS {
        let x = rel * u;
        (SECONDS_PER_MINUTE * db * u / t0) * (1.0 - 0.5 * x + (x * x) / 3.0)
    } else {
        (SECONDS_PER_MINUTE * db / (t1 - t0)) * (1.0 + rel * u).ln()
    }
}

fn invert_linear_closed_form(db: f64, t0: f64, t1: f64, local_sec: f64) -> f64 {
    let rel = (t1 - t0) / t0;
    if rel.abs() <= NEAR_CONSTANT_REL_EPS {
        let u0 = (local_sec * t0) / (SECONDS_PER_MINUTE * db);
        let x = rel * u0;
        u0 * (1.0 + 0.5 * x + (x * x) / 6.0)
    } else {
        (((t1 - t0) / db) * local_sec / SECONDS_PER_MINUTE).exp_m1() / rel
    }
}

fn integrate_logarithmic_seconds(db: f64, t0: f64, t1: f64, u: f64) -> f64 {
    let ln_r = (t1 / t0).ln();
    if ln_r.abs() <= NEAR_CONSTANT_REL_EPS {
        let x = ln_r * u;
        (SECONDS_PER_MINUTE * db * u / t0) * (1.0 - 0.5 * x + (x * x) / 6.0)
    } else {
        (SECONDS_PER_MINUTE * db / (t0 * ln_r)) * (-(-ln_r * u).exp_m1())
    }
}

fn invert_logarithmic_closed_form(db: f64, t0: f64, t1: f64, local_sec: f64) -> f64 {
    let ln_r = (t1 / t0).ln();
    if ln_r.abs() <= NEAR_CONSTANT_REL_EPS {
        let u0 = (local_sec * t0) / (SECONDS_PER_MINUTE * db);
        let x = ln_r * u0;
        u0 * (1.0 + 0.5 * x + (x * x) / 3.0)
    } else {
        let arg = (-(local_sec * t0 * ln_r) / (SECONDS_PER_MINUTE * db)).max(-0.999_999_999_999);
        -(arg.ln_1p()) / ln_r
    }
}

fn integrate_s_curve_seconds(
    db: f64,
    t0: f64,
    t1: f64,
    tension: f64,
    u_upper: f64,
    subdivisions: u32,
) -> f64 {
    if u_upper <= 0.0 {
        return 0.0;
    }
    let m = subdivisions.max(1);
    let h = u_upper / f64::from(m);
    let mut sum = 0.0_f64;
    for sub in 0..m {
        let mid = (f64::from(sub) + 0.5) * h;
        let half = 0.5 * h;
        let mut sub_sum = 0.0_f64;
        for &(x, w) in &GL16_HALF_TABLE {
            let b_pos = t0 + (t1 - t0) * s_curve_weight(mid + half * x, tension);
            let b_neg = t0 + (t1 - t0) * s_curve_weight(mid - half * x, tension);
            sub_sum += w * ((1.0 / b_pos) + (1.0 / b_neg));
        }
        sum += half * sub_sum;
    }
    SECONDS_PER_MINUTE * db * sum
}

fn validate_non_negative(value: f64, kind: &'static str) -> Result<(), TempoMapError> {
    if !value.is_finite() || value < 0.0 {
        return Err(TempoMapError::InvalidPosition(kind, value));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
