use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_BPM: f64 = 1.0;
const MAX_BPM: f64 = 999.0;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 768_000.0;
const MIN_QUADRATURE_STEPS: usize = 16;
const MAX_QUADRATURE_STEPS: usize = 4_096;
const MIN_EXPONENT_MILLI: i32 = 250;
const MAX_EXPONENT_MILLI: i32 = 4_000;
const BPM_EPSILON: f64 = 1e-9;
const RATIO_EPSILON: f64 = 1e-9;
const TIME_EPSILON: f64 = 1e-11;
const BEAT_EPSILON: f64 = 1e-10;
const MAX_NEWTON_ITERS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TempoRampCurve {
    Linear,
    Exponential,
    SCurve,
    Power { exponent_milli: i32 },
    Stepped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TempoRampDirection {
    Steady,
    Accelerando,
    Ritardando,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoRampSegment {
    pub segment_id: u64,
    pub start_beat: f64,
    pub end_beat: f64,
    pub start_bpm: f64,
    pub end_bpm: f64,
    pub curve: TempoRampCurve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoRampSegmentBounds {
    pub segment_id: u64,
    pub start_beat: f64,
    pub end_beat: f64,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub start_sample: f64,
    pub end_sample: f64,
    pub direction: TempoRampDirection,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoRampSamplePoint {
    pub sample_index: i64,
    pub seconds: f64,
    pub beat: f64,
    pub bpm: f64,
    pub segment_id: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoRampLookupEntry {
    pub beat: f64,
    pub sample: f64,
    pub bpm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoRampLookupTable {
    entries: Vec<TempoRampLookupEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TempoRampError {
    InvalidSampleRate,
    InvalidPpq,
    InvalidBpm,
    InvalidBeatRange,
    NonFiniteParameter,
    InvalidCurveExponent,
    InvalidQuadratureSteps,
    InvalidStride,
    EmptyMap,
    DuplicateSegmentId(u64),
    NonContiguousSegments,
    OverlappingSegments,
    BeatOutOfRange,
    SampleOutOfRange,
    SecondsOutOfRange,
    InverseConvergenceFailed,
    TickOverflow,
}

impl fmt::Display for TempoRampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率超出允许范围（8000 至 768000 赫兹）"),
            Self::InvalidPpq => write!(f, "每四分音符刻数必须大于零"),
            Self::InvalidBpm => write!(f, "速度值超出允许范围（1 至 999 每分钟拍数）"),
            Self::InvalidBeatRange => write!(f, "速度斜坡拍数区间无效"),
            Self::NonFiniteParameter => write!(f, "速度斜坡参数包含非有限数值"),
            Self::InvalidCurveExponent => write!(f, "幂曲线指数超出允许范围（0.25 至 4.0）"),
            Self::InvalidQuadratureSteps => {
                write!(f, "数值积分步数无效（需为 16 至 4096 的偶数）")
            }
            Self::InvalidStride => write!(f, "采样步长必须大于零且区间有效"),
            Self::EmptyMap => write!(f, "速度斜坡映射表不能为空"),
            Self::DuplicateSegmentId(id) => write!(f, "速度斜坡分段编号重复：{id}"),
            Self::NonContiguousSegments => write!(f, "速度斜坡分段必须首尾连续"),
            Self::OverlappingSegments => write!(f, "速度斜坡分段之间存在重叠"),
            Self::BeatOutOfRange => write!(f, "查询拍位超出速度斜坡映射范围"),
            Self::SampleOutOfRange => write!(f, "查询采样点超出速度斜坡映射范围"),
            Self::SecondsOutOfRange => write!(f, "查询秒数超出速度斜坡映射范围"),
            Self::InverseConvergenceFailed => write!(f, "速度斜坡逆映射数值求解未收敛"),
            Self::TickOverflow => write!(f, "拍位换算刻数发生溢出"),
        }
    }
}

impl std::error::Error for TempoRampError {}

fn classify_direction(start_bpm: f64, end_bpm: f64, curve: TempoRampCurve) -> TempoRampDirection {
    if matches!(curve, TempoRampCurve::Stepped) {
        return TempoRampDirection::Steady;
    }
    let delta = end_bpm - start_bpm;
    if delta.abs() <= BPM_EPSILON {
        TempoRampDirection::Steady
    } else if delta > 0.0 {
        TempoRampDirection::Accelerando
    } else {
        TempoRampDirection::Ritardando
    }
}

fn validate_segment(seg: &TempoRampSegment) -> Result<(), TempoRampError> {
    if !seg.start_beat.is_finite()
        || !seg.end_beat.is_finite()
        || !seg.start_bpm.is_finite()
        || !seg.end_bpm.is_finite()
    {
        return Err(TempoRampError::NonFiniteParameter);
    }
    if seg.end_beat <= seg.start_beat || seg.start_beat < 0.0 {
        return Err(TempoRampError::InvalidBeatRange);
    }
    if !(MIN_BPM..=MAX_BPM).contains(&seg.start_bpm) || !(MIN_BPM..=MAX_BPM).contains(&seg.end_bpm)
    {
        return Err(TempoRampError::InvalidBpm);
    }
    if let TempoRampCurve::Power { exponent_milli } = seg.curve
        && !(MIN_EXPONENT_MILLI..=MAX_EXPONENT_MILLI).contains(&exponent_milli)
    {
        return Err(TempoRampError::InvalidCurveExponent);
    }
    Ok(())
}

fn evaluate_bpm(seg: &TempoRampSegment, u: f64) -> f64 {
    let clamped = u.clamp(0.0, 1.0);
    match seg.curve {
        TempoRampCurve::Stepped => seg.start_bpm,
        TempoRampCurve::Linear => seg.start_bpm + (seg.end_bpm - seg.start_bpm) * clamped,
        TempoRampCurve::Exponential => {
            let ratio = seg.end_bpm / seg.start_bpm;
            seg.start_bpm * ratio.powf(clamped)
        }
        TempoRampCurve::SCurve => {
            let s = clamped * clamped * (3.0 - 2.0 * clamped);
            seg.start_bpm + (seg.end_bpm - seg.start_bpm) * s
        }
        TempoRampCurve::Power { exponent_milli } => {
            let p = f64::from(exponent_milli) / 1000.0;
            seg.start_bpm + (seg.end_bpm - seg.start_bpm) * clamped.powf(p)
        }
    }
}

fn simpson_integrate_seconds(seg: &TempoRampSegment, u: f64, steps: usize) -> f64 {
    let clamped = u.clamp(0.0, 1.0);
    if clamped <= 0.0 {
        return 0.0;
    }
    let beat_span = seg.end_beat - seg.start_beat;
    let n = if steps.is_multiple_of(2) {
        steps
    } else {
        steps + 1
    };
    let h = clamped / (n as f64);
    let mut sum = 60.0 / evaluate_bpm(seg, 0.0) + 60.0 / evaluate_bpm(seg, clamped);
    for idx in 1..n {
        let pos = h * (idx as f64);
        let weight = if idx % 2 == 0 { 2.0 } else { 4.0 };
        sum += weight * (60.0 / evaluate_bpm(seg, pos));
    }
    beat_span * (h / 3.0) * sum
}

fn integrate_segment_seconds(seg: &TempoRampSegment, u: f64, steps: usize) -> f64 {
    let clamped = u.clamp(0.0, 1.0);
    if clamped <= 0.0 {
        return 0.0;
    }
    let beat_span = seg.end_beat - seg.start_beat;
    match seg.curve {
        TempoRampCurve::Stepped => 60.0 * beat_span * clamped / seg.start_bpm,
        TempoRampCurve::Linear => {
            let delta = seg.end_bpm - seg.start_bpm;
            if delta.abs() <= BPM_EPSILON {
                60.0 * beat_span * clamped / seg.start_bpm
            } else {
                let target_bpm = seg.start_bpm + delta * clamped;
                (60.0 * beat_span / delta) * (target_bpm / seg.start_bpm).ln()
            }
        }
        TempoRampCurve::Exponential => {
            let k = (seg.end_bpm / seg.start_bpm).ln();
            if k.abs() <= RATIO_EPSILON {
                60.0 * beat_span * clamped / seg.start_bpm
            } else {
                (60.0 * beat_span / (k * seg.start_bpm)) * (1.0 - (-k * clamped).exp())
            }
        }
        TempoRampCurve::SCurve | TempoRampCurve::Power { .. } => {
            simpson_integrate_seconds(seg, clamped, steps)
        }
    }
}

fn invert_segment_seconds(
    seg: &TempoRampSegment,
    elapsed_sec: f64,
    total_sec: f64,
    steps: usize,
) -> Result<f64, TempoRampError> {
    if elapsed_sec <= 0.0 {
        return Ok(0.0);
    }
    if elapsed_sec >= total_sec {
        return Ok(1.0);
    }
    let beat_span = seg.end_beat - seg.start_beat;
    match seg.curve {
        TempoRampCurve::Stepped => {
            Ok((seg.start_bpm * elapsed_sec / (60.0 * beat_span)).clamp(0.0, 1.0))
        }
        TempoRampCurve::Linear => {
            let delta = seg.end_bpm - seg.start_bpm;
            if delta.abs() <= BPM_EPSILON {
                Ok((seg.start_bpm * elapsed_sec / (60.0 * beat_span)).clamp(0.0, 1.0))
            } else {
                let exp_arg = (delta * elapsed_sec) / (60.0 * beat_span);
                let u = seg.start_bpm * exp_arg.exp_m1() / delta;
                if u.is_finite() {
                    Ok(u.clamp(0.0, 1.0))
                } else {
                    Err(TempoRampError::InverseConvergenceFailed)
                }
            }
        }
        TempoRampCurve::Exponential => {
            let k = (seg.end_bpm / seg.start_bpm).ln();
            if k.abs() <= RATIO_EPSILON {
                Ok((seg.start_bpm * elapsed_sec / (60.0 * beat_span)).clamp(0.0, 1.0))
            } else {
                let inner = 1.0 - (k * seg.start_bpm * elapsed_sec) / (60.0 * beat_span);
                if inner <= 0.0 || !inner.is_finite() {
                    return Err(TempoRampError::InverseConvergenceFailed);
                }
                Ok((-inner.ln() / k).clamp(0.0, 1.0))
            }
        }
        TempoRampCurve::SCurve | TempoRampCurve::Power { .. } => {
            let mut low = 0.0;
            let mut high = 1.0;
            let mut u = (elapsed_sec / total_sec).clamp(0.0, 1.0);
            for _ in 0..MAX_NEWTON_ITERS {
                let f_val = integrate_segment_seconds(seg, u, steps) - elapsed_sec;
                if f_val.abs() <= TIME_EPSILON || (high - low) <= BEAT_EPSILON {
                    return Ok(u.clamp(0.0, 1.0));
                }
                if f_val < 0.0 {
                    low = u;
                } else {
                    high = u;
                }
                let bpm = evaluate_bpm(seg, u);
                let deriv = 60.0 * beat_span / bpm;
                let newton = if deriv > 0.0 { u - f_val / deriv } else { u };
                if newton > low && newton < high && newton.is_finite() {
                    u = newton;
                } else {
                    u = 0.5 * (low + high);
                }
            }
            let residual = (integrate_segment_seconds(seg, u, steps) - elapsed_sec).abs();
            if residual <= 1e-7 {
                Ok(u.clamp(0.0, 1.0))
            } else {
                Err(TempoRampError::InverseConvergenceFailed)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoRampMap {
    sample_rate: f64,
    ppq: u32,
    quadrature_steps: usize,
    ordered_ids: Vec<u64>,
    segments: BTreeMap<u64, TempoRampSegment>,
    bounds: BTreeMap<u64, TempoRampSegmentBounds>,
    start_beat: f64,
    total_beats: f64,
    total_seconds: f64,
}

impl TempoRampMap {
    pub fn new(
        sample_rate: f64,
        ppq: u32,
        quadrature_steps: usize,
        mut raw_segments: Vec<TempoRampSegment>,
    ) -> Result<Self, TempoRampError> {
        if !sample_rate.is_finite() || !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
            return Err(TempoRampError::InvalidSampleRate);
        }
        if ppq == 0 {
            return Err(TempoRampError::InvalidPpq);
        }
        if !(MIN_QUADRATURE_STEPS..=MAX_QUADRATURE_STEPS).contains(&quadrature_steps)
            || !quadrature_steps.is_multiple_of(2)
        {
            return Err(TempoRampError::InvalidQuadratureSteps);
        }
        if raw_segments.is_empty() {
            return Err(TempoRampError::EmptyMap);
        }

        let mut seen_ids = BTreeSet::new();
        for seg in &raw_segments {
            validate_segment(seg)?;
            if !seen_ids.insert(seg.segment_id) {
                return Err(TempoRampError::DuplicateSegmentId(seg.segment_id));
            }
        }

        raw_segments.sort_by(|a, b| a.start_beat.total_cmp(&b.start_beat));

        let mut segments = BTreeMap::new();
        let mut bounds = BTreeMap::new();
        let mut ordered_ids = Vec::with_capacity(raw_segments.len());

        let first_start = raw_segments[0].start_beat;
        let mut cursor_beat = first_start;
        let mut cursor_sec = 0.0;

        for seg in raw_segments {
            let gap = seg.start_beat - cursor_beat;
            if gap < -BEAT_EPSILON {
                return Err(TempoRampError::OverlappingSegments);
            }
            if gap > BEAT_EPSILON {
                return Err(TempoRampError::NonContiguousSegments);
            }
            let seg_sec = integrate_segment_seconds(&seg, 1.0, quadrature_steps);
            let next_sec = cursor_sec + seg_sec;
            let bound = TempoRampSegmentBounds {
                segment_id: seg.segment_id,
                start_beat: seg.start_beat,
                end_beat: seg.end_beat,
                start_seconds: cursor_sec,
                end_seconds: next_sec,
                start_sample: cursor_sec * sample_rate,
                end_sample: next_sec * sample_rate,
                direction: classify_direction(seg.start_bpm, seg.end_bpm, seg.curve),
            };
            ordered_ids.push(seg.segment_id);
            bounds.insert(seg.segment_id, bound);
            segments.insert(seg.segment_id, seg);
            cursor_beat = seg.end_beat;
            cursor_sec = next_sec;
        }

        Ok(Self {
            sample_rate,
            ppq,
            quadrature_steps,
            ordered_ids,
            segments,
            bounds,
            start_beat: first_start,
            total_beats: cursor_beat - first_start,
            total_seconds: cursor_sec,
        })
    }

    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn start_beat(&self) -> f64 {
        self.start_beat
    }

    pub fn total_beats(&self) -> f64 {
        self.total_beats
    }

    pub fn total_seconds(&self) -> f64 {
        self.total_seconds
    }

    pub fn total_samples_f64(&self) -> f64 {
        self.total_seconds * self.sample_rate
    }

    pub fn segment_count(&self) -> usize {
        self.ordered_ids.len()
    }

    pub fn segment_bounds(&self, segment_id: u64) -> Option<&TempoRampSegmentBounds> {
        self.bounds.get(&segment_id)
    }

    pub fn segments_map(&self) -> &BTreeMap<u64, TempoRampSegment> {
        &self.segments
    }

    pub fn bounds_map(&self) -> &BTreeMap<u64, TempoRampSegmentBounds> {
        &self.bounds
    }

    fn find_segment_by_beat(
        &self,
        beat: f64,
    ) -> Result<(u64, &TempoRampSegment, &TempoRampSegmentBounds), TempoRampError> {
        if !beat.is_finite() {
            return Err(TempoRampError::NonFiniteParameter);
        }
        let end_beat = self.start_beat + self.total_beats;
        if beat < self.start_beat - BEAT_EPSILON || beat > end_beat + BEAT_EPSILON {
            return Err(TempoRampError::BeatOutOfRange);
        }
        let clamped_beat = beat.clamp(self.start_beat, end_beat);
        let mut low = 0usize;
        let mut high = self.ordered_ids.len();
        while low < high {
            let mid = low + (high - low) / 2;
            let id = self.ordered_ids[mid];
            let b = self.bounds.get(&id).ok_or(TempoRampError::BeatOutOfRange)?;
            if clamped_beat < b.start_beat {
                high = mid;
            } else if clamped_beat > b.end_beat && mid + 1 < self.ordered_ids.len() {
                low = mid + 1;
            } else {
                let s = self
                    .segments
                    .get(&id)
                    .ok_or(TempoRampError::BeatOutOfRange)?;
                return Ok((id, s, b));
            }
        }
        let last_id = self.ordered_ids[self.ordered_ids.len() - 1];
        let s = self
            .segments
            .get(&last_id)
            .ok_or(TempoRampError::BeatOutOfRange)?;
        let b = self
            .bounds
            .get(&last_id)
            .ok_or(TempoRampError::BeatOutOfRange)?;
        Ok((last_id, s, b))
    }

    fn find_segment_by_seconds(
        &self,
        seconds: f64,
    ) -> Result<(u64, &TempoRampSegment, &TempoRampSegmentBounds), TempoRampError> {
        if !seconds.is_finite() {
            return Err(TempoRampError::NonFiniteParameter);
        }
        if seconds < -TIME_EPSILON || seconds > self.total_seconds + TIME_EPSILON {
            return Err(TempoRampError::SecondsOutOfRange);
        }
        let clamped_sec = seconds.clamp(0.0, self.total_seconds);
        let mut low = 0usize;
        let mut high = self.ordered_ids.len();
        while low < high {
            let mid = low + (high - low) / 2;
            let id = self.ordered_ids[mid];
            let b = self
                .bounds
                .get(&id)
                .ok_or(TempoRampError::SecondsOutOfRange)?;
            if clamped_sec < b.start_seconds {
                high = mid;
            } else if clamped_sec > b.end_seconds && mid + 1 < self.ordered_ids.len() {
                low = mid + 1;
            } else {
                let s = self
                    .segments
                    .get(&id)
                    .ok_or(TempoRampError::SecondsOutOfRange)?;
                return Ok((id, s, b));
            }
        }
        let last_id = self.ordered_ids[self.ordered_ids.len() - 1];
        let s = self
            .segments
            .get(&last_id)
            .ok_or(TempoRampError::SecondsOutOfRange)?;
        let b = self
            .bounds
            .get(&last_id)
            .ok_or(TempoRampError::SecondsOutOfRange)?;
        Ok((last_id, s, b))
    }

    pub fn bpm_at_beat(&self, beat: f64) -> Result<f64, TempoRampError> {
        let (_, seg, _) = self.find_segment_by_beat(beat)?;
        let span = seg.end_beat - seg.start_beat;
        let u = ((beat - seg.start_beat) / span).clamp(0.0, 1.0);
        Ok(evaluate_bpm(seg, u))
    }

    pub fn beat_to_seconds(&self, beat: f64) -> Result<f64, TempoRampError> {
        let (_, seg, bound) = self.find_segment_by_beat(beat)?;
        let span = seg.end_beat - seg.start_beat;
        let u = ((beat - seg.start_beat) / span).clamp(0.0, 1.0);
        Ok(bound.start_seconds + integrate_segment_seconds(seg, u, self.quadrature_steps))
    }

    pub fn seconds_to_beat(&self, seconds: f64) -> Result<f64, TempoRampError> {
        let (_, seg, bound) = self.find_segment_by_seconds(seconds)?;
        let elapsed = (seconds - bound.start_seconds).max(0.0);
        let seg_total = bound.end_seconds - bound.start_seconds;
        let u = invert_segment_seconds(seg, elapsed, seg_total, self.quadrature_steps)?;
        Ok(seg.start_beat + (seg.end_beat - seg.start_beat) * u)
    }

    pub fn beat_to_sample(&self, beat: f64) -> Result<f64, TempoRampError> {
        let sec = self.beat_to_seconds(beat)?;
        Ok(sec * self.sample_rate)
    }

    pub fn beat_to_sample_rounded(&self, beat: f64) -> Result<i64, TempoRampError> {
        let sample = self.beat_to_sample(beat)?.round();
        if !sample.is_finite() || sample < (i64::MIN as f64) || sample > (i64::MAX as f64) {
            return Err(TempoRampError::SampleOutOfRange);
        }
        Ok(sample as i64)
    }

    pub fn sample_to_beat(&self, sample: f64) -> Result<f64, TempoRampError> {
        if !sample.is_finite() {
            return Err(TempoRampError::NonFiniteParameter);
        }
        let max_sample = self.total_samples_f64();
        if sample < -1e-6 || sample > max_sample + 1e-6 {
            return Err(TempoRampError::SampleOutOfRange);
        }
        let sec = (sample.clamp(0.0, max_sample)) / self.sample_rate;
        self.seconds_to_beat(sec)
    }

    pub fn sample_to_tick(&self, sample: f64) -> Result<u64, TempoRampError> {
        let beat = self.sample_to_beat(sample)?;
        let rel_beat = (beat - self.start_beat).max(0.0);
        let raw_ticks = (rel_beat * f64::from(self.ppq)).round();
        if !raw_ticks.is_finite() || raw_ticks < 0.0 || raw_ticks > (u64::MAX as f64) {
            return Err(TempoRampError::TickOverflow);
        }
        Ok(raw_ticks as u64)
    }

    pub fn tick_to_sample(&self, tick: u64) -> Result<f64, TempoRampError> {
        let beat = self.start_beat + (tick as f64) / f64::from(self.ppq);
        self.beat_to_sample(beat)
    }

    pub fn sample_range_points(
        &self,
        start_sample: i64,
        end_sample: i64,
        stride_samples: i64,
    ) -> Result<Vec<TempoRampSamplePoint>, TempoRampError> {
        if stride_samples <= 0 || end_sample < start_sample || start_sample < 0 {
            return Err(TempoRampError::InvalidStride);
        }
        let max_sample = self.total_samples_f64();
        if (end_sample as f64) > max_sample + 1e-6 {
            return Err(TempoRampError::SampleOutOfRange);
        }
        let mut points = Vec::new();
        let mut cursor = start_sample;
        while cursor <= end_sample {
            let sample_f = (cursor as f64).min(max_sample);
            let seconds = sample_f / self.sample_rate;
            let (segment_id, seg, bound) = self.find_segment_by_seconds(seconds)?;
            let elapsed = (seconds - bound.start_seconds).max(0.0);
            let seg_total = bound.end_seconds - bound.start_seconds;
            let u = invert_segment_seconds(seg, elapsed, seg_total, self.quadrature_steps)?;
            let beat = seg.start_beat + (seg.end_beat - seg.start_beat) * u;
            let bpm = evaluate_bpm(seg, u);
            points.push(TempoRampSamplePoint {
                sample_index: cursor,
                seconds,
                beat,
                bpm,
                segment_id,
            });
            match cursor.checked_add(stride_samples) {
                Some(next) => cursor = next,
                None => break,
            }
        }
        Ok(points)
    }

    pub fn build_lookup_table(
        &self,
        beats_per_entry: f64,
    ) -> Result<TempoRampLookupTable, TempoRampError> {
        if !beats_per_entry.is_finite() || beats_per_entry <= 0.0 {
            return Err(TempoRampError::InvalidBeatRange);
        }
        let count = (self.total_beats / beats_per_entry).ceil() as usize;
        let mut entries = Vec::with_capacity(count + 1);
        let end_beat = self.start_beat + self.total_beats;
        for idx in 0..=count {
            let beat = (self.start_beat + (idx as f64) * beats_per_entry).min(end_beat);
            let sample = self.beat_to_sample(beat)?;
            let bpm = self.bpm_at_beat(beat)?;
            entries.push(TempoRampLookupEntry { beat, sample, bpm });
            if (beat - end_beat).abs() <= BEAT_EPSILON {
                break;
            }
        }
        Ok(TempoRampLookupTable { entries })
    }

    pub fn verify_roundtrip_error(&self, sample_count: usize) -> Result<f64, TempoRampError> {
        if sample_count == 0 {
            return Err(TempoRampError::InvalidStride);
        }
        let end_beat = self.start_beat + self.total_beats;
        let mut max_err = 0.0_f64;
        for idx in 0..=sample_count {
            let ratio = (idx as f64) / (sample_count as f64);
            let beat = self.start_beat + self.total_beats * ratio;
            let clamped = beat.min(end_beat);
            let sample = self.beat_to_sample(clamped)?;
            let recovered = self.sample_to_beat(sample)?;
            let err = (recovered - clamped).abs();
            if err > max_err {
                max_err = err;
            }
        }
        Ok(max_err)
    }
}

impl TempoRampLookupTable {
    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn beat_to_sample(&self, beat: f64) -> Result<f64, TempoRampError> {
        if !beat.is_finite() {
            return Err(TempoRampError::NonFiniteParameter);
        }
        if self.entries.is_empty() {
            return Err(TempoRampError::EmptyMap);
        }
        let first = &self.entries[0];
        let last = &self.entries[self.entries.len() - 1];
        if beat < first.beat - BEAT_EPSILON || beat > last.beat + BEAT_EPSILON {
            return Err(TempoRampError::BeatOutOfRange);
        }
        let target = beat.clamp(first.beat, last.beat);
        let idx = self.entries.partition_point(|e| e.beat < target);
        if idx == 0 {
            return Ok(first.sample);
        }
        if idx >= self.entries.len() {
            return Ok(last.sample);
        }
        let left = &self.entries[idx - 1];
        let right = &self.entries[idx];
        let span = right.beat - left.beat;
        if span <= BEAT_EPSILON {
            return Ok(left.sample);
        }
        let t = (target - left.beat) / span;
        Ok(left.sample + (right.sample - left.sample) * t)
    }

    pub fn sample_to_beat(&self, sample: f64) -> Result<f64, TempoRampError> {
        if !sample.is_finite() {
            return Err(TempoRampError::NonFiniteParameter);
        }
        if self.entries.is_empty() {
            return Err(TempoRampError::EmptyMap);
        }
        let first = &self.entries[0];
        let last = &self.entries[self.entries.len() - 1];
        if sample < first.sample - 1e-6 || sample > last.sample + 1e-6 {
            return Err(TempoRampError::SampleOutOfRange);
        }
        let target = sample.clamp(first.sample, last.sample);
        let idx = self.entries.partition_point(|e| e.sample < target);
        if idx == 0 {
            return Ok(first.beat);
        }
        if idx >= self.entries.len() {
            return Ok(last.beat);
        }
        let left = &self.entries[idx - 1];
        let right = &self.entries[idx];
        let span = right.sample - left.sample;
        if span <= TIME_EPSILON {
            return Ok(left.beat);
        }
        let t = (target - left.sample) / span;
        Ok(left.beat + (right.beat - left.beat) * t)
    }
}

#[cfg(test)]
mod tests;
