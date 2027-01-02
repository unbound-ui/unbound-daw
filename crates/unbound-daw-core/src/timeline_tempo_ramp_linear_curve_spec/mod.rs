use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_BPM: f64 = 1.0;
const MAX_BPM: f64 = 999.0;
const RAMP_SLOPE_EPSILON: f64 = 1e-12;
const POSITION_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq)]
pub enum TempoRampError {
    InvalidBpm { bpm: f64 },
    InvalidBeatPosition { beat: f64 },
    InvalidTimePosition { seconds: f64 },
    InvalidPpq { ppq: u32 },
    EmptyTempoMap,
    NonMonotonicAnchor { previous_beat: f64, next_beat: f64 },
    DuplicateAnchorTick { tick: u64 },
    InvalidTimeSignature { numerator: u16, denominator: u16 },
    EmptyMeterMap,
    MissingInitialMeter,
    InvalidBarBeatTick { bar: u64, beat: u16, tick: u32 },
    NumericalOverflow { context: &'static str },
}

impl fmt::Display for TempoRampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBpm { bpm } => write!(
                f,
                "速度值非法：{bpm}，必须在 {MIN_BPM} 至 {MAX_BPM} BPM 之间的有限实数"
            ),
            Self::InvalidBeatPosition { beat } => {
                write!(f, "拍位置非法：{beat}，必须为非负有限实数")
            }
            Self::InvalidTimePosition { seconds } => {
                write!(f, "时间位置非法：{seconds}，必须为非负有限实数")
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符刻度数非法：{ppq}，必须大于 0")
            }
            Self::EmptyTempoMap => write!(f, "速度曲线映射表不能为空"),
            Self::NonMonotonicAnchor {
                previous_beat,
                next_beat,
            } => write!(
                f,
                "速度锚点拍位置必须严格递增：前一点 {previous_beat}，后一点 {next_beat}"
            ),
            Self::DuplicateAnchorTick { tick } => {
                write!(f, "存在重复的速度锚点刻度位置：{tick}")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(
                f,
                "拍号非法：{numerator}/{denominator}，分子须大于 0 且分母须为 1 至 64 的 2 的幂"
            ),
            Self::EmptyMeterMap => write!(f, "拍号映射表不能为空"),
            Self::MissingInitialMeter => write!(f, "拍号映射表必须包含第 1 小节的初始拍号"),
            Self::InvalidBarBeatTick { bar, beat, tick } => {
                write!(
                    f,
                    "小节拍刻度位置非法：第 {bar} 小节 第 {beat} 拍 刻度 {tick}"
                )
            }
            Self::NumericalOverflow { context } => {
                write!(f, "数值计算溢出或非有限结果：{context}")
            }
        }
    }
}

impl std::error::Error for TempoRampError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RampShape {
    Step,
    LinearBeat,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoPoint {
    pub beat: f64,
    pub bpm: f64,
    pub shape_to_next: RampShape,
}

impl TempoPoint {
    pub fn new(beat: f64, bpm: f64, shape_to_next: RampShape) -> Result<Self, TempoRampError> {
        validate_beat(beat)?;
        validate_bpm(bpm)?;
        Ok(Self {
            beat,
            bpm,
            shape_to_next,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoSegment {
    pub start_beat: f64,
    pub end_beat: f64,
    pub start_bpm: f64,
    pub end_bpm: f64,
    pub shape: RampShape,
    pub start_seconds: f64,
    pub end_seconds: f64,
}

impl TempoSegment {
    pub fn beat_length(&self) -> f64 {
        self.end_beat - self.start_beat
    }

    pub fn duration_seconds(&self) -> f64 {
        self.end_seconds - self.start_seconds
    }

    pub fn slope_bpm_per_beat(&self) -> f64 {
        let span = self.beat_length();
        if span <= POSITION_EPSILON || self.shape == RampShape::Step {
            0.0
        } else {
            (self.end_bpm - self.start_bpm) / span
        }
    }

    pub fn bpm_at_beat(&self, beat: f64) -> Result<f64, TempoRampError> {
        validate_beat(beat)?;
        if beat <= self.start_beat + POSITION_EPSILON {
            return Ok(self.start_bpm);
        }
        if self.shape == RampShape::Step {
            return Ok(self.start_bpm);
        }
        let span = self.beat_length();
        if span <= POSITION_EPSILON {
            return Ok(self.start_bpm);
        }
        let ratio = ((beat - self.start_beat) / span).clamp(0.0, 1.0);
        let bpm = self.start_bpm + (self.end_bpm - self.start_bpm) * ratio;
        ensure_finite(bpm, "段内速度插值")?;
        Ok(bpm)
    }

    pub fn integrate_duration_from_start(&self, beat: f64) -> Result<f64, TempoRampError> {
        validate_beat(beat)?;
        let delta_beat = (beat - self.start_beat).max(0.0);
        if delta_beat <= 0.0 {
            return Ok(0.0);
        }
        if self.shape == RampShape::Step {
            let seconds = (60.0 * delta_beat) / self.start_bpm;
            return ensure_finite(seconds, "阶跃段积分");
        }
        let slope = self.slope_bpm_per_beat();
        if slope.abs() <= RAMP_SLOPE_EPSILON {
            let seconds = (60.0 * delta_beat) / self.start_bpm;
            return ensure_finite(seconds, "恒速线性段积分");
        }
        let current_bpm = self.start_bpm + slope * delta_beat;
        if !current_bpm.is_finite() || current_bpm <= 0.0 {
            return Err(TempoRampError::InvalidBpm { bpm: current_bpm });
        }
        let seconds = (60.0 / slope) * (current_bpm / self.start_bpm).ln();
        ensure_finite(seconds, "线性渐变段积分")
    }

    pub fn invert_beat_from_elapsed(&self, elapsed_seconds: f64) -> Result<f64, TempoRampError> {
        validate_seconds(elapsed_seconds)?;
        if elapsed_seconds <= 0.0 {
            return Ok(self.start_beat);
        }
        if self.shape == RampShape::Step {
            let beat = self.start_beat + (self.start_bpm * elapsed_seconds) / 60.0;
            return ensure_finite(beat, "阶跃段反演");
        }
        let slope = self.slope_bpm_per_beat();
        if slope.abs() <= RAMP_SLOPE_EPSILON {
            let beat = self.start_beat + (self.start_bpm * elapsed_seconds) / 60.0;
            return ensure_finite(beat, "恒速线性段反演");
        }
        let exponent = (slope * elapsed_seconds) / 60.0;
        let factor = exponent.exp() - 1.0;
        let beat = self.start_beat + (self.start_bpm / slope) * factor;
        ensure_finite(beat, "线性渐变段反演")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, TempoRampError> {
        if numerator == 0 || denominator == 0 || denominator > 64 || !denominator.is_power_of_two()
        {
            return Err(TempoRampError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn quarter_notes_per_beat_unit(&self) -> f64 {
        4.0 / f64::from(self.denominator)
    }

    pub fn quarter_notes_per_bar(&self) -> f64 {
        f64::from(self.numerator) * self.quarter_notes_per_beat_unit()
    }

    pub fn ticks_per_beat_unit(&self, ppq: u32) -> Result<u64, TempoRampError> {
        validate_ppq(ppq)?;
        let denom = u64::from(self.denominator);
        let scaled = u64::from(ppq) * 4;
        if scaled % denom != 0 {
            return Err(TempoRampError::NumericalOverflow {
                context: "拍号刻度不能整除",
            });
        }
        Ok(scaled / denom)
    }

    pub fn ticks_per_bar(&self, ppq: u32) -> Result<u64, TempoRampError> {
        let per_unit = self.ticks_per_beat_unit(ppq)?;
        u64::from(self.numerator)
            .checked_mul(per_unit)
            .ok_or(TempoRampError::NumericalOverflow {
                context: "小节刻度数溢出",
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarBeatTick {
    pub bar: u64,
    pub beat: u16,
    pub tick: u32,
}

impl BarBeatTick {
    pub fn new(bar: u64, beat: u16, tick: u32) -> Result<Self, TempoRampError> {
        if bar == 0 || beat == 0 {
            return Err(TempoRampError::InvalidBarBeatTick { bar, beat, tick });
        }
        Ok(Self { bar, beat, tick })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RampMapSummary {
    pub segment_count: usize,
    pub meter_change_count: usize,
    pub unique_anchor_ticks: BTreeSet<u64>,
    pub shape_counts: BTreeMap<String, usize>,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub tail_bpm: f64,
    pub covered_seconds: f64,
}

#[derive(Debug, Clone)]
pub struct TempoRampTimeline {
    ppq: u32,
    segments: Vec<TempoSegment>,
    tail_beat: f64,
    tail_bpm: f64,
    tail_seconds: f64,
    anchor_ticks: BTreeSet<u64>,
    meter_map: BTreeMap<u64, TimeSignature>,
}

impl TempoRampTimeline {
    pub fn new(
        ppq: u32,
        points: &[TempoPoint],
        meters: &BTreeMap<u64, TimeSignature>,
    ) -> Result<Self, TempoRampError> {
        validate_ppq(ppq)?;
        if points.is_empty() {
            return Err(TempoRampError::EmptyTempoMap);
        }
        if meters.is_empty() {
            return Err(TempoRampError::EmptyMeterMap);
        }
        if !meters.contains_key(&1) {
            return Err(TempoRampError::MissingInitialMeter);
        }
        for (&bar, &sig) in meters {
            if bar == 0 {
                return Err(TempoRampError::InvalidBarBeatTick {
                    bar: 0,
                    beat: 1,
                    tick: 0,
                });
            }
            TimeSignature::new(sig.numerator, sig.denominator)?;
        }

        let mut validated = Vec::with_capacity(points.len());
        let mut anchor_ticks = BTreeSet::new();
        let mut previous_beat: Option<f64> = None;

        for point in points {
            validate_beat(point.beat)?;
            validate_bpm(point.bpm)?;
            if let Some(prev) = previous_beat
                && point.beat <= prev + POSITION_EPSILON
            {
                return Err(TempoRampError::NonMonotonicAnchor {
                    previous_beat: prev,
                    next_beat: point.beat,
                });
            }
            let tick_f64 = (point.beat * f64::from(ppq)).round();
            if !tick_f64.is_finite() || tick_f64 < 0.0 || tick_f64 > u64::MAX as f64 {
                return Err(TempoRampError::NumericalOverflow {
                    context: "锚点拍位置转刻度溢出",
                });
            }
            let tick = tick_f64 as u64;
            if !anchor_ticks.insert(tick) {
                return Err(TempoRampError::DuplicateAnchorTick { tick });
            }
            previous_beat = Some(point.beat);
            validated.push(*point);
        }

        let mut segments = Vec::new();
        let first = validated[0];
        let mut current_seconds = if first.beat > POSITION_EPSILON {
            let lead_seconds = (60.0 * first.beat) / first.bpm;
            ensure_finite(lead_seconds, "前导恒速段积分")?;
            segments.push(TempoSegment {
                start_beat: 0.0,
                end_beat: first.beat,
                start_bpm: first.bpm,
                end_bpm: first.bpm,
                shape: RampShape::Step,
                start_seconds: 0.0,
                end_seconds: lead_seconds,
            });
            lead_seconds
        } else {
            0.0
        };

        for window in validated.windows(2) {
            let left = window[0];
            let right = window[1];
            let draft = TempoSegment {
                start_beat: left.beat,
                end_beat: right.beat,
                start_bpm: left.bpm,
                end_bpm: match left.shape_to_next {
                    RampShape::Step => left.bpm,
                    RampShape::LinearBeat => right.bpm,
                },
                shape: left.shape_to_next,
                start_seconds: current_seconds,
                end_seconds: current_seconds,
            };
            let delta_seconds = draft.integrate_duration_from_start(right.beat)?;
            let end_seconds = ensure_finite(current_seconds + delta_seconds, "累计时间积分")?;
            segments.push(TempoSegment {
                end_seconds,
                ..draft
            });
            current_seconds = end_seconds;
        }

        let last = validated[validated.len() - 1];
        Ok(Self {
            ppq,
            segments,
            tail_beat: last.beat,
            tail_bpm: last.bpm,
            tail_seconds: current_seconds,
            anchor_ticks,
            meter_map: meters.clone(),
        })
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn segments(&self) -> &[TempoSegment] {
        &self.segments
    }

    pub fn meter_map(&self) -> &BTreeMap<u64, TimeSignature> {
        &self.meter_map
    }

    pub fn bpm_at_beat(&self, beat: f64) -> Result<f64, TempoRampError> {
        validate_beat(beat)?;
        if beat >= self.tail_beat - POSITION_EPSILON {
            return Ok(self.tail_bpm);
        }
        for segment in &self.segments {
            if beat < segment.end_beat - POSITION_EPSILON {
                return segment.bpm_at_beat(beat);
            }
        }
        Ok(self.tail_bpm)
    }

    pub fn beat_to_seconds(&self, beat: f64) -> Result<f64, TempoRampError> {
        validate_beat(beat)?;
        if beat >= self.tail_beat {
            let tail_delta = beat - self.tail_beat;
            let result = self.tail_seconds + (60.0 * tail_delta) / self.tail_bpm;
            return ensure_finite(result, "尾部恒速段拍转秒");
        }
        for segment in &self.segments {
            if beat <= segment.end_beat {
                let offset = segment.integrate_duration_from_start(beat)?;
                return ensure_finite(segment.start_seconds + offset, "拍转秒累计");
            }
        }
        Ok(self.tail_seconds)
    }

    pub fn seconds_to_beat(&self, seconds: f64) -> Result<f64, TempoRampError> {
        validate_seconds(seconds)?;
        if seconds >= self.tail_seconds {
            let tail_elapsed = seconds - self.tail_seconds;
            let result = self.tail_beat + (self.tail_bpm * tail_elapsed) / 60.0;
            return ensure_finite(result, "尾部恒速段秒转拍");
        }
        for segment in &self.segments {
            if seconds <= segment.end_seconds {
                let elapsed = (seconds - segment.start_seconds).max(0.0);
                return segment.invert_beat_from_elapsed(elapsed);
            }
        }
        Ok(self.tail_beat)
    }

    pub fn bpm_at_seconds(&self, seconds: f64) -> Result<f64, TempoRampError> {
        let beat = self.seconds_to_beat(seconds)?;
        self.bpm_at_beat(beat)
    }

    pub fn bbt_to_beat(&self, bbt: BarBeatTick) -> Result<f64, TempoRampError> {
        if bbt.bar == 0 || bbt.beat == 0 {
            return Err(TempoRampError::InvalidBarBeatTick {
                bar: bbt.bar,
                beat: bbt.beat,
                tick: bbt.tick,
            });
        }
        let mut current_bar: u64 = 1;
        let mut current_beats: f64 = 0.0;
        let mut active_sig = *self
            .meter_map
            .get(&1)
            .ok_or(TempoRampError::MissingInitialMeter)?;

        for (&change_bar, &next_sig) in &self.meter_map {
            if change_bar <= 1 {
                active_sig = next_sig;
                continue;
            }
            if change_bar > bbt.bar {
                break;
            }
            let bar_span = change_bar - current_bar;
            current_beats += (bar_span as f64) * active_sig.quarter_notes_per_bar();
            current_bar = change_bar;
            active_sig = next_sig;
        }

        let remaining_bars = bbt.bar - current_bar;
        current_beats += (remaining_bars as f64) * active_sig.quarter_notes_per_bar();

        if bbt.beat > active_sig.numerator {
            return Err(TempoRampError::InvalidBarBeatTick {
                bar: bbt.bar,
                beat: bbt.beat,
                tick: bbt.tick,
            });
        }
        let ticks_per_unit = active_sig.ticks_per_beat_unit(self.ppq)?;
        if u64::from(bbt.tick) >= ticks_per_unit {
            return Err(TempoRampError::InvalidBarBeatTick {
                bar: bbt.bar,
                beat: bbt.beat,
                tick: bbt.tick,
            });
        }
        current_beats += f64::from(bbt.beat - 1) * active_sig.quarter_notes_per_beat_unit();
        current_beats += f64::from(bbt.tick) / f64::from(self.ppq);
        ensure_finite(current_beats, "小节拍刻度转四分音符拍")
    }

    pub fn beat_to_bbt(&self, beat: f64) -> Result<BarBeatTick, TempoRampError> {
        validate_beat(beat)?;
        let total_ticks_f64 = (beat * f64::from(self.ppq)).round();
        if !total_ticks_f64.is_finite()
            || total_ticks_f64 < 0.0
            || total_ticks_f64 > u64::MAX as f64
        {
            return Err(TempoRampError::NumericalOverflow {
                context: "四分音符拍转总刻度溢出",
            });
        }
        let mut remaining_ticks = total_ticks_f64 as u64;
        let entries: Vec<(u64, TimeSignature)> =
            self.meter_map.iter().map(|(&b, &s)| (b, s)).collect();

        for idx in 0..entries.len() {
            let (start_bar, sig) = entries[idx];
            let bar_ticks = sig.ticks_per_bar(self.ppq)?;
            let unit_ticks = sig.ticks_per_beat_unit(self.ppq)?;
            if idx + 1 < entries.len() {
                let next_bar = entries[idx + 1].0;
                let span_bars = next_bar - start_bar;
                let span_ticks =
                    span_bars
                        .checked_mul(bar_ticks)
                        .ok_or(TempoRampError::NumericalOverflow {
                            context: "拍号区间刻度数溢出",
                        })?;
                if remaining_ticks < span_ticks {
                    let bar_offset = remaining_ticks / bar_ticks;
                    let inside_bar = remaining_ticks % bar_ticks;
                    let beat_offset = (inside_bar / unit_ticks) as u16;
                    let tick = (inside_bar % unit_ticks) as u32;
                    return BarBeatTick::new(start_bar + bar_offset, beat_offset + 1, tick);
                }
                remaining_ticks -= span_ticks;
            } else {
                let bar_offset = remaining_ticks / bar_ticks;
                let inside_bar = remaining_ticks % bar_ticks;
                let beat_offset = (inside_bar / unit_ticks) as u16;
                let tick = (inside_bar % unit_ticks) as u32;
                return BarBeatTick::new(start_bar + bar_offset, beat_offset + 1, tick);
            }
        }

        Err(TempoRampError::EmptyMeterMap)
    }

    pub fn bbt_to_seconds(&self, bbt: BarBeatTick) -> Result<f64, TempoRampError> {
        let beat = self.bbt_to_beat(bbt)?;
        self.beat_to_seconds(beat)
    }

    pub fn seconds_to_bbt(&self, seconds: f64) -> Result<BarBeatTick, TempoRampError> {
        let beat = self.seconds_to_beat(seconds)?;
        self.beat_to_bbt(beat)
    }

    pub fn summary(&self) -> RampMapSummary {
        let mut shape_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut min_bpm = self.tail_bpm;
        let mut max_bpm = self.tail_bpm;
        for segment in &self.segments {
            let key = match segment.shape {
                RampShape::Step => "step".to_string(),
                RampShape::LinearBeat => "linear_beat".to_string(),
            };
            *shape_counts.entry(key).or_insert(0) += 1;
            min_bpm = min_bpm.min(segment.start_bpm).min(segment.end_bpm);
            max_bpm = max_bpm.max(segment.start_bpm).max(segment.end_bpm);
        }
        RampMapSummary {
            segment_count: self.segments.len(),
            meter_change_count: self.meter_map.len(),
            unique_anchor_ticks: self.anchor_ticks.clone(),
            shape_counts,
            min_bpm,
            max_bpm,
            tail_bpm: self.tail_bpm,
            covered_seconds: self.tail_seconds,
        }
    }
}

fn validate_bpm(bpm: f64) -> Result<(), TempoRampError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(TempoRampError::InvalidBpm { bpm });
    }
    Ok(())
}

fn validate_beat(beat: f64) -> Result<(), TempoRampError> {
    if !beat.is_finite() || beat < 0.0 {
        return Err(TempoRampError::InvalidBeatPosition { beat });
    }
    Ok(())
}

fn validate_seconds(seconds: f64) -> Result<(), TempoRampError> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(TempoRampError::InvalidTimePosition { seconds });
    }
    Ok(())
}

fn validate_ppq(ppq: u32) -> Result<(), TempoRampError> {
    if ppq == 0 {
        return Err(TempoRampError::InvalidPpq { ppq });
    }
    Ok(())
}

fn ensure_finite(value: f64, context: &'static str) -> Result<f64, TempoRampError> {
    if !value.is_finite() {
        return Err(TempoRampError::NumericalOverflow { context });
    }
    Ok(value)
}

#[cfg(test)]
mod tests;
