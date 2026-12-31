use std::error::Error;
use std::fmt;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 96_000;
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 768_000;
const MAX_TEMPO_POINTS: usize = 4_096;
const SECONDS_PER_MINUTE: f64 = 60.0;
const DEFAULT_QUADRATURE_STEPS: usize = 64;
const INVERSE_SEARCH_ITERS: usize = 64;
const FLAT_BPM_EPSILON: f64 = 1e-12;
const TIME_EPSILON: f64 = 1e-12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TempoRampError {
    InvalidPpq(u32),
    InvalidSampleRate(u32),
    InvalidBpm(f64),
    EmptyTempoMap,
    TooManyTempoPoints(usize),
    FirstPointNotZero(u64),
    NonStrictlyIncreasingTick { previous: u64, current: u64 },
    InvalidBezierControlPoint,
    NonMonotonicBezierTime,
    InvalidTimeValue(f64),
    TickOutOfRange(u64),
    SampleOutOfRange(u64),
    NumericOverflow,
    InvalidQuadratureSteps(usize),
}

impl fmt::Display for TempoRampError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidPpq(value) => write!(
                formatter,
                "每四分音符分辨率（PPQ）超出允许范围（{MIN_PPQ} 至 {MAX_PPQ}）：{value}"
            ),
            Self::InvalidSampleRate(value) => write!(
                formatter,
                "采样率超出允许范围（{MIN_SAMPLE_RATE} 至 {MAX_SAMPLE_RATE} Hz）：{value}"
            ),
            Self::InvalidBpm(value) => write!(
                formatter,
                "速度（BPM）必须为有限数值且位于 {MIN_BPM} 至 {MAX_BPM} 之间：{value}"
            ),
            Self::EmptyTempoMap => write!(formatter, "速度映射不能为空"),
            Self::TooManyTempoPoints(count) => write!(
                formatter,
                "速度控制点数量超出上限（{MAX_TEMPO_POINTS}）：{count}"
            ),
            Self::FirstPointNotZero(tick) => {
                write!(formatter, "首个速度控制点必须位于第 0 Tick，实际为：{tick}")
            }
            Self::NonStrictlyIncreasingTick { previous, current } => write!(
                formatter,
                "速度控制点 Tick 必须严格递增：前一点 {previous}，当前点 {current}"
            ),
            Self::InvalidBezierControlPoint => write!(
                formatter,
                "贝塞尔控制点参数必须为有限数值，时间比例须位于 0.0 至 1.0 之间且速度须在有效范围内"
            ),
            Self::NonMonotonicBezierTime => {
                write!(formatter, "贝塞尔曲线时间轴控制比例须满足 t1 <= t2")
            }
            Self::InvalidTimeValue(value) => {
                write!(formatter, "时间数值必须为有限非负数：{value}")
            }
            Self::TickOutOfRange(tick) => {
                write!(formatter, "目标 Tick 超出可表示范围：{tick}")
            }
            Self::SampleOutOfRange(sample) => {
                write!(formatter, "目标采样帧超出可表示范围：{sample}")
            }
            Self::NumericOverflow => write!(formatter, "时间线映射计算发生数值溢出"),
            Self::InvalidQuadratureSteps(steps) => {
                write!(formatter, "数值积分与采样步数必须为正偶数：{steps}")
            }
        }
    }
}

impl Error for TempoRampError {}

fn validate_bpm(bpm: f64) -> Result<(), TempoRampError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(TempoRampError::InvalidBpm(bpm));
    }
    Ok(())
}

fn validate_ppq(ppq: u32) -> Result<(), TempoRampError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(TempoRampError::InvalidPpq(ppq));
    }
    Ok(())
}

fn validate_sample_rate(sample_rate: u32) -> Result<(), TempoRampError> {
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
        return Err(TempoRampError::InvalidSampleRate(sample_rate));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BezierHandles {
    t1: f64,
    bpm1: f64,
    t2: f64,
    bpm2: f64,
}

impl BezierHandles {
    pub fn new(t1: f64, bpm1: f64, t2: f64, bpm2: f64) -> Result<Self, TempoRampError> {
        let handles = Self { t1, bpm1, t2, bpm2 };
        handles.validate()?;
        Ok(handles)
    }

    pub fn validate(&self) -> Result<(), TempoRampError> {
        if !self.t1.is_finite()
            || !self.t2.is_finite()
            || !self.bpm1.is_finite()
            || !self.bpm2.is_finite()
            || !(0.0..=1.0).contains(&self.t1)
            || !(0.0..=1.0).contains(&self.t2)
            || !(MIN_BPM..=MAX_BPM).contains(&self.bpm1)
            || !(MIN_BPM..=MAX_BPM).contains(&self.bpm2)
        {
            return Err(TempoRampError::InvalidBezierControlPoint);
        }
        if self.t1 > self.t2 {
            return Err(TempoRampError::NonMonotonicBezierTime);
        }
        Ok(())
    }

    pub fn t1(&self) -> f64 {
        self.t1
    }

    pub fn bpm1(&self) -> f64 {
        self.bpm1
    }

    pub fn t2(&self) -> f64 {
        self.t2
    }

    pub fn bpm2(&self) -> f64 {
        self.bpm2
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TempoCurveKind {
    Step,
    Linear,
    Bezier(BezierHandles),
}

impl TempoCurveKind {
    pub fn validate(&self) -> Result<(), TempoRampError> {
        match self {
            Self::Step | Self::Linear => Ok(()),
            Self::Bezier(handles) => handles.validate(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoPoint {
    tick: u64,
    bpm: f64,
    curve_to_next: TempoCurveKind,
}

impl TempoPoint {
    pub fn new(tick: u64, bpm: f64, curve_to_next: TempoCurveKind) -> Result<Self, TempoRampError> {
        validate_bpm(bpm)?;
        curve_to_next.validate()?;
        Ok(Self {
            tick,
            bpm,
            curve_to_next,
        })
    }

    pub fn step(tick: u64, bpm: f64) -> Result<Self, TempoRampError> {
        Self::new(tick, bpm, TempoCurveKind::Step)
    }

    pub fn linear(tick: u64, bpm: f64) -> Result<Self, TempoRampError> {
        Self::new(tick, bpm, TempoCurveKind::Linear)
    }

    pub fn bezier(tick: u64, bpm: f64, handles: BezierHandles) -> Result<Self, TempoRampError> {
        Self::new(tick, bpm, TempoCurveKind::Bezier(handles))
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn bpm(&self) -> f64 {
        self.bpm
    }

    pub fn curve_to_next(&self) -> TempoCurveKind {
        self.curve_to_next
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoSegment {
    start_tick: u64,
    end_tick: Option<u64>,
    start_seconds: f64,
    end_seconds: Option<f64>,
    start_bpm: f64,
    end_bpm: f64,
    curve: TempoCurveKind,
}

impl TempoSegment {
    pub fn start_tick(&self) -> u64 {
        self.start_tick
    }

    pub fn end_tick(&self) -> Option<u64> {
        self.end_tick
    }

    pub fn start_seconds(&self) -> f64 {
        self.start_seconds
    }

    pub fn end_seconds(&self) -> Option<f64> {
        self.end_seconds
    }

    pub fn start_bpm(&self) -> f64 {
        self.start_bpm
    }

    pub fn end_bpm(&self) -> f64 {
        self.end_bpm
    }

    pub fn curve(&self) -> TempoCurveKind {
        self.curve
    }

    fn effective_curve(&self) -> TempoCurveKind {
        if self.end_tick.is_none() {
            TempoCurveKind::Step
        } else {
            self.curve
        }
    }
}

fn cubic_bezier_time(u: f64, t1: f64, t2: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * u * t1 + 3.0 * inv * u * u * t2 + u * u * u
}

fn cubic_bezier_bpm(u: f64, b0: f64, b1: f64, b2: f64, b3: f64) -> f64 {
    let inv = 1.0 - u;
    inv * inv * inv * b0 + 3.0 * inv * inv * u * b1 + 3.0 * inv * u * u * b2 + u * u * u * b3
}

fn solve_bezier_u(progress: f64, handles: BezierHandles) -> f64 {
    if progress <= 0.0 {
        return 0.0;
    }
    if progress >= 1.0 {
        return 1.0;
    }
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    for _ in 0..INVERSE_SEARCH_ITERS {
        let mid = 0.5 * (lo + hi);
        if cubic_bezier_time(mid, handles.t1, handles.t2) < progress {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

fn bezier_bpm_at_progress(start_bpm: f64, end_bpm: f64, handles: BezierHandles, s: f64) -> f64 {
    let u = solve_bezier_u(s.clamp(0.0, 1.0), handles);
    cubic_bezier_bpm(u, start_bpm, handles.bpm1, handles.bpm2, end_bpm).clamp(MIN_BPM, MAX_BPM)
}

fn segment_bpm_at_progress(segment: &TempoSegment, progress: f64) -> f64 {
    let s = progress.clamp(0.0, 1.0);
    match segment.effective_curve() {
        TempoCurveKind::Step => segment.start_bpm,
        TempoCurveKind::Linear => segment.start_bpm + (segment.end_bpm - segment.start_bpm) * s,
        TempoCurveKind::Bezier(handles) => {
            bezier_bpm_at_progress(segment.start_bpm, segment.end_bpm, handles, s)
        }
    }
}

fn integrate_bezier_seconds(
    ppq: f64,
    span_ticks: f64,
    start_bpm: f64,
    end_bpm: f64,
    handles: BezierHandles,
    progress_end: f64,
    steps: usize,
) -> Result<f64, TempoRampError> {
    if steps == 0 || !steps.is_multiple_of(2) {
        return Err(TempoRampError::InvalidQuadratureSteps(steps));
    }
    let s_end = progress_end.clamp(0.0, 1.0);
    if s_end <= 0.0 || span_ticks <= 0.0 {
        return Ok(0.0);
    }
    let h = s_end / (steps as f64);
    let mut sum = SECONDS_PER_MINUTE / bezier_bpm_at_progress(start_bpm, end_bpm, handles, 0.0)
        + SECONDS_PER_MINUTE / bezier_bpm_at_progress(start_bpm, end_bpm, handles, s_end);
    for idx in 1..steps {
        let x = h * (idx as f64);
        let weight = if idx.is_multiple_of(2) { 2.0 } else { 4.0 };
        sum +=
            weight * (SECONDS_PER_MINUTE / bezier_bpm_at_progress(start_bpm, end_bpm, handles, x));
    }
    let result = (span_ticks / ppq) * (h / 3.0) * sum;
    if !result.is_finite() || result < 0.0 {
        return Err(TempoRampError::NumericOverflow);
    }
    Ok(result)
}

fn integrate_segment_seconds(
    ppq: f64,
    segment: &TempoSegment,
    local_ticks: f64,
) -> Result<f64, TempoRampError> {
    if local_ticks <= 0.0 {
        return Ok(0.0);
    }
    let beats_factor = SECONDS_PER_MINUTE / ppq;
    let result = match (segment.effective_curve(), segment.end_tick) {
        (TempoCurveKind::Step, _) | (_, None) => local_ticks * beats_factor / segment.start_bpm,
        (TempoCurveKind::Linear, Some(end_tick)) => {
            let span_ticks = (end_tick - segment.start_tick) as f64;
            let progress = (local_ticks / span_ticks).clamp(0.0, 1.0);
            let delta_bpm = segment.end_bpm - segment.start_bpm;
            if delta_bpm.abs() <= FLAT_BPM_EPSILON {
                local_ticks * beats_factor / segment.start_bpm
            } else {
                let target_bpm = segment.start_bpm + delta_bpm * progress;
                let ratio = target_bpm / segment.start_bpm;
                if !ratio.is_finite() || ratio <= 0.0 {
                    return Err(TempoRampError::NumericOverflow);
                }
                (beats_factor * span_ticks / delta_bpm) * ratio.ln()
            }
        }
        (TempoCurveKind::Bezier(handles), Some(end_tick)) => {
            let span_ticks = (end_tick - segment.start_tick) as f64;
            let progress = (local_ticks / span_ticks).clamp(0.0, 1.0);
            integrate_bezier_seconds(
                ppq,
                span_ticks,
                segment.start_bpm,
                segment.end_bpm,
                handles,
                progress,
                DEFAULT_QUADRATURE_STEPS,
            )?
        }
    };
    if !result.is_finite() || result < 0.0 {
        return Err(TempoRampError::NumericOverflow);
    }
    Ok(result)
}

fn invert_segment_seconds(
    ppq: f64,
    segment: &TempoSegment,
    elapsed_seconds: f64,
) -> Result<f64, TempoRampError> {
    if elapsed_seconds <= 0.0 {
        return Ok(0.0);
    }
    let beats_factor = SECONDS_PER_MINUTE / ppq;
    let local_ticks = match (segment.effective_curve(), segment.end_tick) {
        (TempoCurveKind::Step, _) | (_, None) => elapsed_seconds * segment.start_bpm / beats_factor,
        (TempoCurveKind::Linear, Some(end_tick)) => {
            let span_ticks = (end_tick - segment.start_tick) as f64;
            let delta_bpm = segment.end_bpm - segment.start_bpm;
            if delta_bpm.abs() <= FLAT_BPM_EPSILON {
                elapsed_seconds * segment.start_bpm / beats_factor
            } else {
                let exponent = elapsed_seconds * delta_bpm / (beats_factor * span_ticks);
                let progress = segment.start_bpm * exponent.exp_m1() / delta_bpm;
                if !progress.is_finite() {
                    return Err(TempoRampError::NumericOverflow);
                }
                progress.clamp(0.0, 1.0) * span_ticks
            }
        }
        (TempoCurveKind::Bezier(handles), Some(end_tick)) => {
            let span_ticks = (end_tick - segment.start_tick) as f64;
            let mut lo = 0.0_f64;
            let mut hi = 1.0_f64;
            for _ in 0..INVERSE_SEARCH_ITERS {
                let mid = 0.5 * (lo + hi);
                let mid_seconds = integrate_bezier_seconds(
                    ppq,
                    span_ticks,
                    segment.start_bpm,
                    segment.end_bpm,
                    handles,
                    mid,
                    DEFAULT_QUADRATURE_STEPS,
                )?;
                if mid_seconds < elapsed_seconds {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi) * span_ticks
        }
    };
    if !local_ticks.is_finite() || local_ticks < 0.0 {
        return Err(TempoRampError::NumericOverflow);
    }
    Ok(local_ticks)
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoRampMap {
    ppq: u32,
    sample_rate: u32,
    segments: Vec<TempoSegment>,
}

impl TempoRampMap {
    pub fn new(ppq: u32, sample_rate: u32, points: &[TempoPoint]) -> Result<Self, TempoRampError> {
        validate_ppq(ppq)?;
        validate_sample_rate(sample_rate)?;
        if points.is_empty() {
            return Err(TempoRampError::EmptyTempoMap);
        }
        if points.len() > MAX_TEMPO_POINTS {
            return Err(TempoRampError::TooManyTempoPoints(points.len()));
        }
        if points[0].tick != 0 {
            return Err(TempoRampError::FirstPointNotZero(points[0].tick));
        }

        let ppq_f64 = ppq as f64;
        let mut segments = Vec::with_capacity(points.len());
        let mut accumulated_seconds = 0.0_f64;

        for idx in 0..points.len() {
            let point = points[idx];
            validate_bpm(point.bpm)?;
            point.curve_to_next.validate()?;

            if idx > 0 {
                let previous = points[idx - 1].tick;
                if point.tick <= previous {
                    return Err(TempoRampError::NonStrictlyIncreasingTick {
                        previous,
                        current: point.tick,
                    });
                }
            }

            let next = points.get(idx + 1).copied();
            let (end_tick, end_bpm) = match next {
                Some(next_point) => (Some(next_point.tick), next_point.bpm),
                None => (None, point.bpm),
            };

            let mut segment = TempoSegment {
                start_tick: point.tick,
                end_tick,
                start_seconds: accumulated_seconds,
                end_seconds: None,
                start_bpm: point.bpm,
                end_bpm,
                curve: point.curve_to_next,
            };

            if let Some(end_t) = end_tick {
                let span_ticks = (end_t - point.tick) as f64;
                let seg_seconds = integrate_segment_seconds(ppq_f64, &segment, span_ticks)?;
                accumulated_seconds += seg_seconds;
                if !accumulated_seconds.is_finite() {
                    return Err(TempoRampError::NumericOverflow);
                }
                segment.end_seconds = Some(accumulated_seconds);
            }

            segments.push(segment);
        }

        Ok(Self {
            ppq,
            sample_rate,
            segments,
        })
    }

    pub fn constant(ppq: u32, sample_rate: u32, bpm: f64) -> Result<Self, TempoRampError> {
        let origin = TempoPoint::step(0, bpm)?;
        Self::new(ppq, sample_rate, &[origin])
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    pub fn segments(&self) -> &[TempoSegment] {
        &self.segments
    }

    fn find_segment_by_tick(&self, tick: f64) -> &TempoSegment {
        let idx = self
            .segments
            .partition_point(|seg| (seg.start_tick as f64) <= tick)
            .saturating_sub(1);
        &self.segments[idx]
    }

    fn find_segment_by_seconds(&self, seconds: f64) -> &TempoSegment {
        let idx = self
            .segments
            .partition_point(|seg| seg.start_seconds <= seconds + TIME_EPSILON)
            .saturating_sub(1);
        let candidate = &self.segments[idx];
        if let Some(end_sec) = candidate.end_seconds
            && seconds >= end_sec
            && idx + 1 < self.segments.len()
        {
            return &self.segments[idx + 1];
        }
        candidate
    }

    pub fn bpm_at_tick(&self, tick: u64) -> Result<f64, TempoRampError> {
        self.bpm_at_tick_f64(tick as f64)
    }

    pub fn bpm_at_tick_f64(&self, tick: f64) -> Result<f64, TempoRampError> {
        if !tick.is_finite() || tick < 0.0 {
            return Err(TempoRampError::InvalidTimeValue(tick));
        }
        let segment = self.find_segment_by_tick(tick);
        let bpm = match segment.end_tick {
            None => segment.start_bpm,
            Some(end_tick) => {
                let span = (end_tick - segment.start_tick) as f64;
                let progress = (tick - segment.start_tick as f64) / span;
                segment_bpm_at_progress(segment, progress)
            }
        };
        Ok(bpm)
    }

    pub fn tick_to_seconds(&self, tick: u64) -> Result<f64, TempoRampError> {
        self.tick_f64_to_seconds(tick as f64)
    }

    pub fn tick_f64_to_seconds(&self, tick: f64) -> Result<f64, TempoRampError> {
        if !tick.is_finite() || tick < 0.0 {
            return Err(TempoRampError::InvalidTimeValue(tick));
        }
        let segment = self.find_segment_by_tick(tick);
        let local_ticks = (tick - segment.start_tick as f64).max(0.0);
        let delta = integrate_segment_seconds(self.ppq as f64, segment, local_ticks)?;
        let total = segment.start_seconds + delta;
        if !total.is_finite() {
            return Err(TempoRampError::NumericOverflow);
        }
        Ok(total)
    }

    pub fn seconds_to_tick_f64(&self, seconds: f64) -> Result<f64, TempoRampError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(TempoRampError::InvalidTimeValue(seconds));
        }
        let segment = self.find_segment_by_seconds(seconds);
        let elapsed = (seconds - segment.start_seconds).max(0.0);
        let local_ticks = invert_segment_seconds(self.ppq as f64, segment, elapsed)?;
        let total_ticks = segment.start_tick as f64 + local_ticks;
        if !total_ticks.is_finite() || total_ticks < 0.0 {
            return Err(TempoRampError::NumericOverflow);
        }
        Ok(total_ticks)
    }

    pub fn seconds_to_tick(&self, seconds: f64) -> Result<u64, TempoRampError> {
        let ticks = self.seconds_to_tick_f64(seconds)?;
        let rounded = ticks.round();
        if !rounded.is_finite() || rounded < 0.0 || rounded > u64::MAX as f64 {
            return Err(TempoRampError::NumericOverflow);
        }
        Ok(rounded as u64)
    }

    pub fn tick_to_sample_f64(&self, tick: f64) -> Result<f64, TempoRampError> {
        let seconds = self.tick_f64_to_seconds(tick)?;
        let samples = seconds * (self.sample_rate as f64);
        if !samples.is_finite() || samples < 0.0 {
            return Err(TempoRampError::NumericOverflow);
        }
        Ok(samples)
    }

    pub fn tick_to_sample(&self, tick: u64) -> Result<u64, TempoRampError> {
        let samples = self.tick_to_sample_f64(tick as f64)?;
        let rounded = samples.round();
        if !rounded.is_finite() || rounded < 0.0 || rounded > u64::MAX as f64 {
            return Err(TempoRampError::TickOutOfRange(tick));
        }
        Ok(rounded as u64)
    }

    pub fn sample_to_tick_f64(&self, sample: u64) -> Result<f64, TempoRampError> {
        let seconds = (sample as f64) / (self.sample_rate as f64);
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(TempoRampError::SampleOutOfRange(sample));
        }
        self.seconds_to_tick_f64(seconds)
    }

    pub fn sample_to_tick(&self, sample: u64) -> Result<u64, TempoRampError> {
        let ticks = self.sample_to_tick_f64(sample)?;
        let rounded = ticks.round();
        if !rounded.is_finite() || rounded < 0.0 || rounded > u64::MAX as f64 {
            return Err(TempoRampError::SampleOutOfRange(sample));
        }
        Ok(rounded as u64)
    }

    pub fn duration_between_ticks_seconds(
        &self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<f64, TempoRampError> {
        let start = self.tick_to_seconds(start_tick)?;
        let end = self.tick_to_seconds(end_tick)?;
        Ok((end - start).max(0.0))
    }

    pub fn duration_between_ticks_samples(
        &self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<u64, TempoRampError> {
        let start = self.tick_to_sample(start_tick)?;
        let end = self.tick_to_sample(end_tick)?;
        Ok(end.saturating_sub(start))
    }

    pub fn sample_curve_bpm(
        &self,
        start_tick: u64,
        end_tick: u64,
        steps: usize,
    ) -> Result<Vec<(f64, f64)>, TempoRampError> {
        if steps == 0 || !steps.is_multiple_of(2) {
            return Err(TempoRampError::InvalidQuadratureSteps(steps));
        }
        if end_tick < start_tick {
            return Err(TempoRampError::NonStrictlyIncreasingTick {
                previous: start_tick,
                current: end_tick,
            });
        }
        let span = (end_tick - start_tick) as f64;
        let mut points = Vec::with_capacity(steps + 1);
        for idx in 0..=steps {
            let ratio = (idx as f64) / (steps as f64);
            let tick = start_tick as f64 + span * ratio;
            let bpm = self.bpm_at_tick_f64(tick)?;
            points.push((tick, bpm));
        }
        Ok(points)
    }
}
