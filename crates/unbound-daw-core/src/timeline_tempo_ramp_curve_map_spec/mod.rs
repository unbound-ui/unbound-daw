use std::error::Error;
use std::fmt;

const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 96_000;
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 768_000;
const MIN_BPM: f64 = 10.0;
const MAX_BPM: f64 = 1_200.0;
const MAX_NODES: usize = 8_192;
const SECONDS_PER_MINUTE: f64 = 60.0;
const FLAT_EPSILON: f64 = 1e-12;
const TIME_EPSILON: f64 = 1e-12;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TempoCurveMapError {
    InvalidPpq(u32),
    InvalidSampleRate(u32),
    InvalidBpm(f64),
    EmptyNodes,
    TooManyNodes(usize),
    FirstNodeNotZero(u64),
    NonIncreasingTick { previous: u64, current: u64 },
    InvalidTimeValue(f64),
    TickOutOfRange(u64),
    SampleOutOfRange(u64),
    InvalidRange { start: u64, end: u64 },
    InvalidSampleCount(usize),
    NonMonotonicTime { segment_index: usize },
    NumericOverflow,
    NumericInstability,
}

impl TempoCurveMapError {
    pub fn message_zh(&self) -> String {
        match *self {
            Self::InvalidPpq(value) => {
                format!("每四分音符分辨率超出允许范围（{MIN_PPQ} 至 {MAX_PPQ}）：{value}")
            }
            Self::InvalidSampleRate(value) => {
                format!("采样率超出允许范围（{MIN_SAMPLE_RATE} 至 {MAX_SAMPLE_RATE} Hz）：{value}")
            }
            Self::InvalidBpm(value) => {
                format!("速度数值必须为有限数且位于 {MIN_BPM} 至 {MAX_BPM} BPM 之间：{value}")
            }
            Self::EmptyNodes => "速度曲线节点列表不能为空".to_string(),
            Self::TooManyNodes(count) => {
                format!("速度曲线节点数量超出上限（{MAX_NODES}）：{count}")
            }
            Self::FirstNodeNotZero(tick) => {
                format!("首个速度节点必须位于第 0 Tick，实际为：{tick}")
            }
            Self::NonIncreasingTick { previous, current } => {
                format!("速度节点 Tick 必须严格递增：前一点 {previous}，当前点 {current}")
            }
            Self::InvalidTimeValue(value) => {
                format!("时间或位置参数必须为有限非负数：{value}")
            }
            Self::TickOutOfRange(tick) => {
                format!("目标 Tick 超出可表示范围：{tick}")
            }
            Self::SampleOutOfRange(sample) => {
                format!("目标采样点超出可表示范围：{sample}")
            }
            Self::InvalidRange { start, end } => {
                format!("区间起止位置非法：起点 {start} 大于终点 {end}")
            }
            Self::InvalidSampleCount(count) => {
                format!("采样或校验点数必须大于零：{count}")
            }
            Self::NonMonotonicTime { segment_index } => {
                format!("第 {segment_index} 段累计时间未保持严格单调递增")
            }
            Self::NumericOverflow => "时间线速度积分或逆映射发生数值溢出".to_string(),
            Self::NumericInstability => {
                "数值稳定性校验未通过：结果出现非有限或越界偏差".to_string()
            }
        }
    }
}

impl fmt::Display for TempoCurveMapError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message_zh())
    }
}

impl Error for TempoCurveMapError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RampShape {
    Step,
    Linear,
    Exponential,
}

impl RampShape {
    fn tag(self) -> u8 {
        match self {
            Self::Step => 0,
            Self::Linear => 1,
            Self::Exponential => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoNode {
    tick: u64,
    bpm: f64,
    shape_to_next: RampShape,
}

impl TempoNode {
    pub fn new(tick: u64, bpm: f64, shape_to_next: RampShape) -> Result<Self, TempoCurveMapError> {
        validate_bpm(bpm)?;
        Ok(Self {
            tick,
            bpm,
            shape_to_next,
        })
    }

    pub fn step(tick: u64, bpm: f64) -> Result<Self, TempoCurveMapError> {
        Self::new(tick, bpm, RampShape::Step)
    }

    pub fn linear(tick: u64, bpm: f64) -> Result<Self, TempoCurveMapError> {
        Self::new(tick, bpm, RampShape::Linear)
    }

    pub fn exponential(tick: u64, bpm: f64) -> Result<Self, TempoCurveMapError> {
        Self::new(tick, bpm, RampShape::Exponential)
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn bpm(&self) -> f64 {
        self.bpm
    }

    pub fn shape_to_next(&self) -> RampShape {
        self.shape_to_next
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoMapSegment {
    start_tick: u64,
    end_tick: Option<u64>,
    start_seconds: f64,
    end_seconds: Option<f64>,
    start_bpm: f64,
    end_bpm: f64,
    shape: RampShape,
}

impl TempoMapSegment {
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

    pub fn shape(&self) -> RampShape {
        self.shape
    }

    fn effective_shape(&self) -> RampShape {
        if self.end_tick.is_none() {
            RampShape::Step
        } else {
            self.shape
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StabilityReport {
    probe_count: usize,
    max_tick_error: f64,
    max_seconds_error: f64,
    max_sample_error: f64,
    strictly_monotonic: bool,
}

impl StabilityReport {
    pub fn probe_count(&self) -> usize {
        self.probe_count
    }

    pub fn max_tick_error(&self) -> f64 {
        self.max_tick_error
    }

    pub fn max_seconds_error(&self) -> f64 {
        self.max_seconds_error
    }

    pub fn max_sample_error(&self) -> f64 {
        self.max_sample_error
    }

    pub fn strictly_monotonic(&self) -> bool {
        self.strictly_monotonic
    }
}

fn validate_ppq(ppq: u32) -> Result<(), TempoCurveMapError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(TempoCurveMapError::InvalidPpq(ppq));
    }
    Ok(())
}

fn validate_sample_rate(sample_rate: u32) -> Result<(), TempoCurveMapError> {
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
        return Err(TempoCurveMapError::InvalidSampleRate(sample_rate));
    }
    Ok(())
}

fn validate_bpm(bpm: f64) -> Result<(), TempoCurveMapError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(TempoCurveMapError::InvalidBpm(bpm));
    }
    Ok(())
}

fn validate_non_negative_finite(value: f64) -> Result<(), TempoCurveMapError> {
    if !value.is_finite() || value < 0.0 {
        return Err(TempoCurveMapError::InvalidTimeValue(value));
    }
    Ok(())
}

fn integrate_segment_seconds(
    ppq: f64,
    segment: &TempoMapSegment,
    local_ticks: f64,
) -> Result<f64, TempoCurveMapError> {
    if local_ticks <= 0.0 {
        return Ok(0.0);
    }
    let beats_factor = SECONDS_PER_MINUTE / ppq;
    let seconds = match (segment.effective_shape(), segment.end_tick) {
        (RampShape::Step, _) | (_, None) => local_ticks * beats_factor / segment.start_bpm,
        (RampShape::Linear, Some(end_tick)) => {
            let span_ticks = (end_tick - segment.start_tick) as f64;
            let progress = (local_ticks / span_ticks).clamp(0.0, 1.0);
            let delta_bpm = segment.end_bpm - segment.start_bpm;
            if delta_bpm.abs() <= FLAT_EPSILON {
                local_ticks * beats_factor / segment.start_bpm
            } else {
                let ratio_delta = (delta_bpm * progress) / segment.start_bpm;
                if !ratio_delta.is_finite() || ratio_delta <= -1.0 {
                    return Err(TempoCurveMapError::NumericOverflow);
                }
                (beats_factor * span_ticks / delta_bpm) * ratio_delta.ln_1p()
            }
        }
        (RampShape::Exponential, Some(end_tick)) => {
            let span_ticks = (end_tick - segment.start_tick) as f64;
            let progress = (local_ticks / span_ticks).clamp(0.0, 1.0);
            let k = (segment.end_bpm / segment.start_bpm).ln();
            if !k.is_finite() {
                return Err(TempoCurveMapError::NumericOverflow);
            }
            if k.abs() <= FLAT_EPSILON {
                local_ticks * beats_factor / segment.start_bpm
            } else {
                let neg_ks = -k * progress;
                let integral = -neg_ks.exp_m1() / k;
                (beats_factor * span_ticks / segment.start_bpm) * integral
            }
        }
    };
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(TempoCurveMapError::NumericOverflow);
    }
    Ok(seconds)
}

fn invert_segment_seconds(
    ppq: f64,
    segment: &TempoMapSegment,
    elapsed_seconds: f64,
) -> Result<f64, TempoCurveMapError> {
    if elapsed_seconds <= 0.0 {
        return Ok(0.0);
    }
    let beats_factor = SECONDS_PER_MINUTE / ppq;
    let local_ticks = match (segment.effective_shape(), segment.end_tick) {
        (RampShape::Step, _) | (_, None) => elapsed_seconds * segment.start_bpm / beats_factor,
        (RampShape::Linear, Some(end_tick)) => {
            let span_ticks = (end_tick - segment.start_tick) as f64;
            let delta_bpm = segment.end_bpm - segment.start_bpm;
            if delta_bpm.abs() <= FLAT_EPSILON {
                elapsed_seconds * segment.start_bpm / beats_factor
            } else {
                let exponent = elapsed_seconds * delta_bpm / (beats_factor * span_ticks);
                let exp_term = exponent.exp_m1();
                if !exp_term.is_finite() {
                    return Err(TempoCurveMapError::NumericOverflow);
                }
                let progress = (segment.start_bpm * exp_term / delta_bpm).clamp(0.0, 1.0);
                progress * span_ticks
            }
        }
        (RampShape::Exponential, Some(end_tick)) => {
            let span_ticks = (end_tick - segment.start_tick) as f64;
            let k = (segment.end_bpm / segment.start_bpm).ln();
            if !k.is_finite() {
                return Err(TempoCurveMapError::NumericOverflow);
            }
            if k.abs() <= FLAT_EPSILON {
                elapsed_seconds * segment.start_bpm / beats_factor
            } else {
                let scaled = elapsed_seconds * segment.start_bpm * k / (beats_factor * span_ticks);
                if !scaled.is_finite() {
                    return Err(TempoCurveMapError::NumericOverflow);
                }
                let one_minus = -scaled;
                let progress = if one_minus <= -1.0 {
                    1.0
                } else {
                    (-one_minus.ln_1p() / k).clamp(0.0, 1.0)
                };
                progress * span_ticks
            }
        }
    };
    if !local_ticks.is_finite() || local_ticks < 0.0 {
        return Err(TempoCurveMapError::NumericOverflow);
    }
    Ok(local_ticks)
}

fn fnv_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoCurveMap {
    ppq: u32,
    sample_rate: u32,
    segments: Vec<TempoMapSegment>,
}

impl TempoCurveMap {
    pub fn new(
        ppq: u32,
        sample_rate: u32,
        nodes: &[TempoNode],
    ) -> Result<Self, TempoCurveMapError> {
        validate_ppq(ppq)?;
        validate_sample_rate(sample_rate)?;
        if nodes.is_empty() {
            return Err(TempoCurveMapError::EmptyNodes);
        }
        if nodes.len() > MAX_NODES {
            return Err(TempoCurveMapError::TooManyNodes(nodes.len()));
        }
        if nodes[0].tick != 0 {
            return Err(TempoCurveMapError::FirstNodeNotZero(nodes[0].tick));
        }
        for idx in 0..nodes.len() {
            validate_bpm(nodes[idx].bpm)?;
            if idx > 0 {
                let previous = nodes[idx - 1].tick;
                let current = nodes[idx].tick;
                if current <= previous {
                    return Err(TempoCurveMapError::NonIncreasingTick { previous, current });
                }
            }
        }

        let ppq_f64 = ppq as f64;
        let mut segments = Vec::with_capacity(nodes.len());
        let mut accumulated_seconds = 0.0_f64;

        for idx in 0..nodes.len() {
            let node = nodes[idx];

            let (end_tick, end_bpm) = match nodes.get(idx + 1).copied() {
                Some(next) => (Some(next.tick), next.bpm),
                None => (None, node.bpm),
            };

            let mut segment = TempoMapSegment {
                start_tick: node.tick,
                end_tick,
                start_seconds: accumulated_seconds,
                end_seconds: None,
                start_bpm: node.bpm,
                end_bpm,
                shape: node.shape_to_next,
            };

            if let Some(target_end_tick) = end_tick {
                let span_ticks = (target_end_tick - node.tick) as f64;
                let seg_seconds = integrate_segment_seconds(ppq_f64, &segment, span_ticks)?;
                let next_seconds = accumulated_seconds + seg_seconds;
                if !next_seconds.is_finite() {
                    return Err(TempoCurveMapError::NumericOverflow);
                }
                if next_seconds <= accumulated_seconds {
                    return Err(TempoCurveMapError::NonMonotonicTime { segment_index: idx });
                }
                accumulated_seconds = next_seconds;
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

    pub fn constant(ppq: u32, sample_rate: u32, bpm: f64) -> Result<Self, TempoCurveMapError> {
        let origin = TempoNode::step(0, bpm)?;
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

    pub fn segments(&self) -> &[TempoMapSegment] {
        &self.segments
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        fnv_update(&mut hash, &self.ppq.to_le_bytes());
        fnv_update(&mut hash, &self.sample_rate.to_le_bytes());
        for segment in &self.segments {
            fnv_update(&mut hash, &segment.start_tick.to_le_bytes());
            fnv_update(
                &mut hash,
                &segment.end_tick.unwrap_or(u64::MAX).to_le_bytes(),
            );
            fnv_update(&mut hash, &segment.start_bpm.to_bits().to_le_bytes());
            fnv_update(&mut hash, &segment.end_bpm.to_bits().to_le_bytes());
            fnv_update(&mut hash, &[segment.shape.tag()]);
        }
        hash
    }

    fn find_segment_by_tick(&self, tick: f64) -> &TempoMapSegment {
        let idx = self
            .segments
            .partition_point(|seg| (seg.start_tick as f64) <= tick)
            .saturating_sub(1);
        &self.segments[idx]
    }

    fn find_segment_by_seconds(&self, seconds: f64) -> &TempoMapSegment {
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

    pub fn bpm_at_tick(&self, tick: u64) -> Result<f64, TempoCurveMapError> {
        self.bpm_at_tick_f64(tick as f64)
    }

    pub fn bpm_at_tick_f64(&self, tick: f64) -> Result<f64, TempoCurveMapError> {
        validate_non_negative_finite(tick)?;
        let segment = self.find_segment_by_tick(tick);
        let bpm = match (segment.effective_shape(), segment.end_tick) {
            (RampShape::Step, _) | (_, None) => segment.start_bpm,
            (RampShape::Linear, Some(end_tick)) => {
                let span = (end_tick - segment.start_tick) as f64;
                let progress = ((tick - segment.start_tick as f64) / span).clamp(0.0, 1.0);
                segment.start_bpm + (segment.end_bpm - segment.start_bpm) * progress
            }
            (RampShape::Exponential, Some(end_tick)) => {
                let span = (end_tick - segment.start_tick) as f64;
                let progress = ((tick - segment.start_tick as f64) / span).clamp(0.0, 1.0);
                let ratio = segment.end_bpm / segment.start_bpm;
                segment.start_bpm * ratio.powf(progress)
            }
        };
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(TempoCurveMapError::NumericInstability);
        }
        Ok(bpm)
    }

    pub fn tick_to_seconds(&self, tick: u64) -> Result<f64, TempoCurveMapError> {
        self.tick_f64_to_seconds(tick as f64)
    }

    pub fn tick_f64_to_seconds(&self, tick: f64) -> Result<f64, TempoCurveMapError> {
        validate_non_negative_finite(tick)?;
        let segment = self.find_segment_by_tick(tick);
        let local_ticks = (tick - segment.start_tick as f64).max(0.0);
        let delta = integrate_segment_seconds(self.ppq as f64, segment, local_ticks)?;
        let total = segment.start_seconds + delta;
        if !total.is_finite() {
            return Err(TempoCurveMapError::NumericOverflow);
        }
        Ok(total)
    }

    pub fn seconds_to_tick_f64(&self, seconds: f64) -> Result<f64, TempoCurveMapError> {
        validate_non_negative_finite(seconds)?;
        let segment = self.find_segment_by_seconds(seconds);
        let elapsed = (seconds - segment.start_seconds).max(0.0);
        let local_ticks = invert_segment_seconds(self.ppq as f64, segment, elapsed)?;
        let total_ticks = segment.start_tick as f64 + local_ticks;
        if !total_ticks.is_finite() || total_ticks < 0.0 {
            return Err(TempoCurveMapError::NumericOverflow);
        }
        Ok(total_ticks)
    }

    pub fn seconds_to_tick(&self, seconds: f64) -> Result<u64, TempoCurveMapError> {
        let ticks = self.seconds_to_tick_f64(seconds)?;
        let rounded = ticks.round();
        if !rounded.is_finite() || rounded < 0.0 || rounded > u64::MAX as f64 {
            return Err(TempoCurveMapError::NumericOverflow);
        }
        Ok(rounded as u64)
    }

    pub fn seconds_to_sample(&self, seconds: f64) -> Result<u64, TempoCurveMapError> {
        validate_non_negative_finite(seconds)?;
        let samples = (seconds * self.sample_rate as f64).round();
        if !samples.is_finite() || samples < 0.0 || samples > u64::MAX as f64 {
            return Err(TempoCurveMapError::NumericOverflow);
        }
        Ok(samples as u64)
    }

    pub fn sample_to_seconds(&self, sample: u64) -> Result<f64, TempoCurveMapError> {
        let seconds = (sample as f64) / (self.sample_rate as f64);
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(TempoCurveMapError::SampleOutOfRange(sample));
        }
        Ok(seconds)
    }

    pub fn tick_to_sample_f64(&self, tick: f64) -> Result<f64, TempoCurveMapError> {
        let seconds = self.tick_f64_to_seconds(tick)?;
        let samples = seconds * self.sample_rate as f64;
        if !samples.is_finite() || samples < 0.0 {
            return Err(TempoCurveMapError::NumericOverflow);
        }
        Ok(samples)
    }

    pub fn tick_to_sample(&self, tick: u64) -> Result<u64, TempoCurveMapError> {
        let samples = self.tick_to_sample_f64(tick as f64)?;
        let rounded = samples.round();
        if !rounded.is_finite() || rounded < 0.0 || rounded > u64::MAX as f64 {
            return Err(TempoCurveMapError::TickOutOfRange(tick));
        }
        Ok(rounded as u64)
    }

    pub fn sample_to_tick_f64(&self, sample: u64) -> Result<f64, TempoCurveMapError> {
        let seconds = self.sample_to_seconds(sample)?;
        self.seconds_to_tick_f64(seconds)
    }

    pub fn sample_to_tick(&self, sample: u64) -> Result<u64, TempoCurveMapError> {
        let ticks = self.sample_to_tick_f64(sample)?;
        let rounded = ticks.round();
        if !rounded.is_finite() || rounded < 0.0 || rounded > u64::MAX as f64 {
            return Err(TempoCurveMapError::SampleOutOfRange(sample));
        }
        Ok(rounded as u64)
    }

    pub fn duration_seconds(
        &self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<f64, TempoCurveMapError> {
        if start_tick > end_tick {
            return Err(TempoCurveMapError::InvalidRange {
                start: start_tick,
                end: end_tick,
            });
        }
        let start = self.tick_to_seconds(start_tick)?;
        let end = self.tick_to_seconds(end_tick)?;
        Ok((end - start).max(0.0))
    }

    pub fn duration_samples(
        &self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<u64, TempoCurveMapError> {
        if start_tick > end_tick {
            return Err(TempoCurveMapError::InvalidRange {
                start: start_tick,
                end: end_tick,
            });
        }
        let start = self.tick_to_sample(start_tick)?;
        let end = self.tick_to_sample(end_tick)?;
        Ok(end.saturating_sub(start))
    }

    pub fn validate_monotonicity(&self) -> Result<(), TempoCurveMapError> {
        for (idx, segment) in self.segments.iter().enumerate() {
            if !segment.start_seconds.is_finite() || segment.start_seconds < 0.0 {
                return Err(TempoCurveMapError::NonMonotonicTime { segment_index: idx });
            }
            if let Some(end_tick) = segment.end_tick {
                if end_tick <= segment.start_tick {
                    return Err(TempoCurveMapError::NonIncreasingTick {
                        previous: segment.start_tick,
                        current: end_tick,
                    });
                }
                match segment.end_seconds {
                    Some(end_sec) if end_sec.is_finite() && end_sec > segment.start_seconds => {}
                    _ => {
                        return Err(TempoCurveMapError::NonMonotonicTime { segment_index: idx });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn verify_stability(
        &self,
        start_tick: u64,
        end_tick: u64,
        probe_count: usize,
    ) -> Result<StabilityReport, TempoCurveMapError> {
        if start_tick > end_tick {
            return Err(TempoCurveMapError::InvalidRange {
                start: start_tick,
                end: end_tick,
            });
        }
        if probe_count == 0 {
            return Err(TempoCurveMapError::InvalidSampleCount(probe_count));
        }
        self.validate_monotonicity()?;

        let span = (end_tick - start_tick) as f64;
        let denom = if probe_count == 1 {
            1.0
        } else {
            (probe_count - 1) as f64
        };
        let mut max_tick_error = 0.0_f64;
        let mut max_seconds_error = 0.0_f64;
        let mut max_sample_error = 0.0_f64;
        let mut prev_seconds = -1.0_f64;
        let mut strictly_monotonic = true;

        for idx in 0..probe_count {
            let ratio = (idx as f64) / denom;
            let tick = start_tick as f64 + span * ratio;
            let sec = self.tick_f64_to_seconds(tick)?;
            if idx > 0 && span > 0.0 && sec <= prev_seconds {
                strictly_monotonic = false;
            }
            prev_seconds = sec;

            let back_tick = self.seconds_to_tick_f64(sec)?;
            let back_sec = self.tick_f64_to_seconds(back_tick)?;
            let sample = self.tick_to_sample_f64(tick)?;
            let back_tick_from_sample =
                self.seconds_to_tick_f64(sample / self.sample_rate as f64)?;
            let back_sample = self.tick_to_sample_f64(back_tick_from_sample)?;

            let tick_err = (back_tick - tick).abs();
            let sec_err = (back_sec - sec).abs();
            let sample_err = (back_sample - sample).abs();
            if !tick_err.is_finite() || !sec_err.is_finite() || !sample_err.is_finite() {
                return Err(TempoCurveMapError::NumericInstability);
            }
            if tick_err > max_tick_error {
                max_tick_error = tick_err;
            }
            if sec_err > max_seconds_error {
                max_seconds_error = sec_err;
            }
            if sample_err > max_sample_error {
                max_sample_error = sample_err;
            }
        }

        Ok(StabilityReport {
            probe_count,
            max_tick_error,
            max_seconds_error,
            max_sample_error,
            strictly_monotonic,
        })
    }
}

#[cfg(test)]
mod tests;
