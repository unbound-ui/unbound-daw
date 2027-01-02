use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const PPQ_AUTHORITATIVE: u64 = 960;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_CC_NUMBER: u8 = 127;
const MAX_CC_VALUE_7BIT: u16 = 127;
const MAX_CC_VALUE_14BIT: u16 = 16_383;
const MAX_EXP_CURVATURE: f64 = 8.0;
const MAX_RAMP_POINTS: usize = 4_096;
const ZERO_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CcLaneResolution {
    Bits7,
    Bits14,
}

impl CcLaneResolution {
    pub fn max_value(self) -> u16 {
        match self {
            Self::Bits7 => MAX_CC_VALUE_7BIT,
            Self::Bits14 => MAX_CC_VALUE_14BIT,
        }
    }

    pub fn clamp_value(self, value: u16) -> u16 {
        value.min(self.max_value())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RampCurveMode {
    Linear,
    Exponential { curvature: f64 },
    Logarithmic { curvature: f64 },
    SCurve,
    StepHold,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CcLaneError {
    InvalidChannel {
        channel: u8,
    },
    InvalidCcNumber {
        cc_number: u8,
    },
    InvalidTickRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidStepTicks {
        step_ticks: u64,
    },
    InvalidValueRange {
        value: u16,
        max_value: u16,
    },
    InvalidCurvature {
        curvature: f64,
    },
    InvalidTolerance {
        tolerance: f64,
    },
    TooManyPoints {
        count: usize,
        limit: usize,
    },
    NonMonotonicTicks {
        previous_tick: u64,
        current_tick: u64,
    },
    EmptyEventSequence,
    InvalidLaneKey {
        channel: u8,
        cc_number: u8,
    },
}

impl fmt::Display for CcLaneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道编号超出范围（0..=15）：{channel}")
            }
            Self::InvalidCcNumber { cc_number } => {
                write!(f, "MIDI CC 控制器编号超出范围（0..=127）：{cc_number}")
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "斜坡起止 Tick 区间非法：起始 {start_tick} 大于结束 {end_tick}"
                )
            }
            Self::InvalidStepTicks { step_ticks } => {
                write!(f, "斜坡采样步长必须大于 0 Tick，实际值：{step_ticks}")
            }
            Self::InvalidValueRange { value, max_value } => {
                write!(f, "CC 数值 {value} 超出分辨率上限 {max_value}")
            }
            Self::InvalidCurvature { curvature } => {
                write!(
                    f,
                    "曲线曲率参数非法（需为有限数值且绝对值不超过 {MAX_EXP_CURVATURE}）：{curvature}"
                )
            }
            Self::InvalidTolerance { tolerance } => {
                write!(f, "抽稀容差必须为非负有限数值，实际值：{tolerance}")
            }
            Self::TooManyPoints { count, limit } => {
                write!(f, "斜坡生成点数 {count} 超过安全上限 {limit}")
            }
            Self::NonMonotonicTicks {
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "CC 事件 Tick 序列未按单调不降排列：前值 {previous_tick} 大于后值 {current_tick}"
                )
            }
            Self::EmptyEventSequence => write!(f, "CC 事件序列不能为空"),
            Self::InvalidLaneKey { channel, cc_number } => {
                write!(f, "通道键非法：通道 {channel}，控制器 CC{cc_number}")
            }
        }
    }
}

impl Error for CcLaneError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CcEvent {
    pub tick: u64,
    pub value: u16,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CcRampRequest {
    pub channel: u8,
    pub cc_number: u8,
    pub resolution: CcLaneResolution,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_value: u16,
    pub end_value: u16,
    pub step_ticks: u64,
    pub curve: RampCurveMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThinningPolicy {
    pub tolerance: f64,
    pub deduplicate_same_value: bool,
    pub deduplicate_same_tick: bool,
    pub preserve_step_edges: bool,
    pub min_interval_ticks: u64,
}

impl Default for ThinningPolicy {
    fn default() -> Self {
        Self {
            tolerance: 1.0,
            deduplicate_same_value: true,
            deduplicate_same_tick: true,
            preserve_step_edges: true,
            min_interval_ticks: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThinningStats {
    pub input_count: usize,
    pub output_count: usize,
    pub removed_count: usize,
    pub max_deviation: f64,
    pub compression_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningResult {
    pub events: Vec<CcEvent>,
    pub stats: ThinningStats,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CcLaneSnapshot {
    lanes: BTreeMap<(u8, u8), Vec<CcEvent>>,
    active_channels: BTreeSet<u8>,
}

impl CcLaneSnapshot {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_lane_events(
        &mut self,
        channel: u8,
        cc_number: u8,
        resolution: CcLaneResolution,
        events: Vec<CcEvent>,
    ) -> Result<(), CcLaneError> {
        validate_lane_key(channel, cc_number)?;
        if events.is_empty() {
            return Err(CcLaneError::EmptyEventSequence);
        }
        let max_value = resolution.max_value();
        let mut previous_tick = events[0].tick;
        for event in &events {
            if event.tick < previous_tick {
                return Err(CcLaneError::NonMonotonicTicks {
                    previous_tick,
                    current_tick: event.tick,
                });
            }
            if event.value > max_value {
                return Err(CcLaneError::InvalidValueRange {
                    value: event.value,
                    max_value,
                });
            }
            previous_tick = event.tick;
        }
        self.active_channels.insert(channel);
        self.lanes.insert((channel, cc_number), events);
        Ok(())
    }

    pub fn apply_ramp(
        &mut self,
        request: &CcRampRequest,
        thinning: Option<&ThinningPolicy>,
    ) -> Result<ThinningStats, CcLaneError> {
        let generated_events = build_cc_ramp(request)?;
        let result = match thinning {
            Some(policy) => thin_cc_events(&generated_events, policy)?,
            None => {
                let count = generated_events.len();
                ThinningResult {
                    events: generated_events,
                    stats: ThinningStats {
                        input_count: count,
                        output_count: count,
                        removed_count: 0,
                        max_deviation: 0.0,
                        compression_ratio: 1.0,
                    },
                }
            }
        };
        let stats = result.stats;
        self.insert_lane_events(
            request.channel,
            request.cc_number,
            request.resolution,
            result.events,
        )?;
        Ok(stats)
    }

    pub fn lane_events(&self, channel: u8, cc_number: u8) -> Option<&[CcEvent]> {
        self.lanes.get(&(channel, cc_number)).map(Vec::as_slice)
    }

    pub fn active_channels(&self) -> &BTreeSet<u8> {
        &self.active_channels
    }

    pub fn lane_count(&self) -> usize {
        self.lanes.len()
    }

    pub fn total_event_count(&self) -> usize {
        self.lanes.values().map(Vec::len).sum()
    }

    pub fn sample_lane_at(
        &self,
        channel: u8,
        cc_number: u8,
        tick: u64,
        curve: RampCurveMode,
        resolution: CcLaneResolution,
    ) -> Result<Option<u16>, CcLaneError> {
        if channel > MAX_MIDI_CHANNEL || cc_number > MAX_CC_NUMBER {
            return Err(CcLaneError::InvalidLaneKey { channel, cc_number });
        }
        match self.lanes.get(&(channel, cc_number)) {
            Some(events) => sample_cc_value_at(events, tick, curve, resolution),
            None => Ok(None),
        }
    }
}

pub fn authoritative_ppq() -> u64 {
    PPQ_AUTHORITATIVE
}

pub fn validate_lane_key(channel: u8, cc_number: u8) -> Result<(), CcLaneError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(CcLaneError::InvalidChannel { channel });
    }
    if cc_number > MAX_CC_NUMBER {
        return Err(CcLaneError::InvalidCcNumber { cc_number });
    }
    Ok(())
}

pub fn validate_curve_mode(curve: RampCurveMode) -> Result<(), CcLaneError> {
    match curve {
        RampCurveMode::Linear | RampCurveMode::SCurve | RampCurveMode::StepHold => Ok(()),
        RampCurveMode::Exponential { curvature } | RampCurveMode::Logarithmic { curvature } => {
            if !curvature.is_finite() || curvature.abs() > MAX_EXP_CURVATURE {
                return Err(CcLaneError::InvalidCurvature { curvature });
            }
            Ok(())
        }
    }
}

pub fn evaluate_curve_unit(progress: f64, curve: RampCurveMode) -> Result<f64, CcLaneError> {
    validate_curve_mode(curve)?;
    let t = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if t <= 0.0 {
        return Ok(0.0);
    }
    if t >= 1.0 {
        return Ok(1.0);
    }
    let mapped = match curve {
        RampCurveMode::Linear => t,
        RampCurveMode::Exponential { curvature } => {
            if curvature.abs() < ZERO_EPSILON {
                t
            } else {
                ((curvature * t).exp() - 1.0) / (curvature.exp() - 1.0)
            }
        }
        RampCurveMode::Logarithmic { curvature } => {
            let strength = curvature.abs();
            if strength < ZERO_EPSILON {
                t
            } else {
                let norm = (1.0 + strength * t).ln() / (1.0 + strength).ln();
                if curvature >= 0.0 { norm } else { 1.0 - norm }
            }
        }
        RampCurveMode::SCurve => t * t * (3.0 - 2.0 * t),
        RampCurveMode::StepHold => 0.0,
    };
    Ok(mapped.clamp(0.0, 1.0))
}

pub fn evaluate_ramp_value(
    start_value: u16,
    end_value: u16,
    progress: f64,
    curve: RampCurveMode,
    resolution: CcLaneResolution,
) -> Result<u16, CcLaneError> {
    let max_value = resolution.max_value();
    if start_value > max_value {
        return Err(CcLaneError::InvalidValueRange {
            value: start_value,
            max_value,
        });
    }
    if end_value > max_value {
        return Err(CcLaneError::InvalidValueRange {
            value: end_value,
            max_value,
        });
    }
    let factor = evaluate_curve_unit(progress, curve)?;
    let start_f = f64::from(start_value);
    let end_f = f64::from(end_value);
    let interpolated = (start_f + (end_f - start_f) * factor).round();
    let clamped = interpolated.clamp(0.0, f64::from(max_value));
    Ok(clamped as u16)
}

pub fn build_cc_ramp(request: &CcRampRequest) -> Result<Vec<CcEvent>, CcLaneError> {
    validate_lane_key(request.channel, request.cc_number)?;
    validate_curve_mode(request.curve)?;
    if request.start_tick > request.end_tick {
        return Err(CcLaneError::InvalidTickRange {
            start_tick: request.start_tick,
            end_tick: request.end_tick,
        });
    }
    if request.step_ticks == 0 {
        return Err(CcLaneError::InvalidStepTicks {
            step_ticks: request.step_ticks,
        });
    }
    let max_value = request.resolution.max_value();
    if request.start_value > max_value {
        return Err(CcLaneError::InvalidValueRange {
            value: request.start_value,
            max_value,
        });
    }
    if request.end_value > max_value {
        return Err(CcLaneError::InvalidValueRange {
            value: request.end_value,
            max_value,
        });
    }
    if request.start_tick == request.end_tick {
        return Ok(vec![CcEvent {
            tick: request.end_tick,
            value: request.end_value,
        }]);
    }
    let span_ticks = request.end_tick - request.start_tick;
    let steps = span_ticks / request.step_ticks;
    let has_remainder = (span_ticks % request.step_ticks) != 0;
    let estimated_count = steps
        .saturating_add(1)
        .saturating_add(u64::from(has_remainder));
    let estimated_usize =
        usize::try_from(estimated_count).map_err(|_| CcLaneError::TooManyPoints {
            count: MAX_RAMP_POINTS.saturating_add(1),
            limit: MAX_RAMP_POINTS,
        })?;
    if estimated_usize > MAX_RAMP_POINTS {
        return Err(CcLaneError::TooManyPoints {
            count: estimated_usize,
            limit: MAX_RAMP_POINTS,
        });
    }

    let mut events = Vec::with_capacity(estimated_usize);
    let span_f = span_ticks as f64;
    let mut step_index = 0_u64;
    loop {
        let offset = step_index.saturating_mul(request.step_ticks);
        let tick = request.start_tick.saturating_add(offset);
        if tick >= request.end_tick {
            break;
        }
        let progress = (offset as f64) / span_f;
        let value = evaluate_ramp_value(
            request.start_value,
            request.end_value,
            progress,
            request.curve,
            request.resolution,
        )?;
        events.push(CcEvent { tick, value });
        step_index = step_index.saturating_add(1);
    }
    events.push(CcEvent {
        tick: request.end_tick,
        value: request.end_value,
    });
    Ok(events)
}

fn vertical_deviation(anchor_a: CcEvent, anchor_b: CcEvent, candidate: CcEvent) -> f64 {
    if anchor_b.tick <= anchor_a.tick {
        return (f64::from(candidate.value) - f64::from(anchor_a.value)).abs();
    }
    let ratio =
        ((candidate.tick - anchor_a.tick) as f64) / ((anchor_b.tick - anchor_a.tick) as f64);
    let expected =
        f64::from(anchor_a.value) + (f64::from(anchor_b.value) - f64::from(anchor_a.value)) * ratio;
    (f64::from(candidate.value) - expected).abs()
}

fn deduplicate_same_tick_events(events: &[CcEvent]) -> Vec<CcEvent> {
    let mut collapsed: Vec<CcEvent> = Vec::with_capacity(events.len());
    for &event in events {
        if let Some(last) = collapsed.last_mut()
            && last.tick == event.tick
        {
            last.value = event.value;
            continue;
        }
        collapsed.push(event);
    }
    collapsed
}

fn deduplicate_same_value_events(events: &[CcEvent], preserve_step_edges: bool) -> Vec<CcEvent> {
    if events.len() <= 2 {
        return events.to_vec();
    }
    let mut kept = Vec::with_capacity(events.len());
    kept.push(events[0]);
    for idx in 1..(events.len() - 1) {
        let prev = events[idx - 1];
        let curr = events[idx];
        let next = events[idx + 1];
        if curr.value != prev.value {
            kept.push(curr);
        } else if preserve_step_edges && next.value != curr.value {
            kept.push(curr);
        }
    }
    if let Some(&last) = events.last() {
        kept.push(last);
    }
    kept
}

fn simplify_rdp_iterative(events: &[CcEvent], tolerance: f64) -> Vec<bool> {
    let len = events.len();
    let mut keep = vec![false; len];
    if len == 0 {
        return keep;
    }
    keep[0] = true;
    keep[len - 1] = true;
    if len <= 2 {
        return keep;
    }
    let mut stack = vec![(0_usize, len - 1)];
    while let Some((start_idx, end_idx)) = stack.pop() {
        if end_idx <= start_idx + 1 {
            continue;
        }
        let anchor_a = events[start_idx];
        let anchor_b = events[end_idx];
        let mut max_err = -1.0_f64;
        let mut split_idx = start_idx;
        for (idx, &candidate) in events.iter().enumerate().take(end_idx).skip(start_idx + 1) {
            let err = vertical_deviation(anchor_a, anchor_b, candidate);
            if err > max_err {
                max_err = err;
                split_idx = idx;
            }
        }
        if max_err > tolerance && split_idx > start_idx && split_idx < end_idx {
            keep[split_idx] = true;
            stack.push((start_idx, split_idx));
            stack.push((split_idx, end_idx));
        }
    }
    keep
}

fn compute_max_deviation(original: &[CcEvent], kept: &[CcEvent]) -> f64 {
    if original.is_empty() || kept.len() < 2 {
        return 0.0;
    }
    let mut seg_idx = 0_usize;
    let mut max_dev = 0.0_f64;
    for &event in original {
        while seg_idx + 2 < kept.len() && kept[seg_idx + 1].tick < event.tick {
            seg_idx += 1;
        }
        let dev = vertical_deviation(kept[seg_idx], kept[seg_idx + 1], event);
        if dev > max_dev {
            max_dev = dev;
        }
    }
    max_dev
}

pub fn thin_cc_events(
    events: &[CcEvent],
    policy: &ThinningPolicy,
) -> Result<ThinningResult, CcLaneError> {
    if events.is_empty() {
        return Err(CcLaneError::EmptyEventSequence);
    }
    if !policy.tolerance.is_finite() || policy.tolerance < 0.0 {
        return Err(CcLaneError::InvalidTolerance {
            tolerance: policy.tolerance,
        });
    }
    let mut previous_tick = events[0].tick;
    for event in events {
        if event.tick < previous_tick {
            return Err(CcLaneError::NonMonotonicTicks {
                previous_tick,
                current_tick: event.tick,
            });
        }
        previous_tick = event.tick;
    }

    let input_count = events.len();
    let stage_tick = if policy.deduplicate_same_tick {
        deduplicate_same_tick_events(events)
    } else {
        events.to_vec()
    };
    let stage_val = if policy.deduplicate_same_value {
        deduplicate_same_value_events(&stage_tick, policy.preserve_step_edges)
    } else {
        stage_tick
    };

    let keep_mask = simplify_rdp_iterative(&stage_val, policy.tolerance);
    let mut thinned: Vec<CcEvent> = Vec::with_capacity(stage_val.len());
    for (idx, &event) in stage_val.iter().enumerate() {
        if !keep_mask[idx] {
            continue;
        }
        let is_endpoint = idx == 0 || idx + 1 == stage_val.len();
        if !is_endpoint && policy.min_interval_ticks > 0 {
            if let Some(prev) = thinned.last()
                && event.tick.saturating_sub(prev.tick) < policy.min_interval_ticks
            {
                continue;
            }
        }
        thinned.push(event);
    }

    let output_count = thinned.len();
    let removed_count = input_count.saturating_sub(output_count);
    let max_deviation = compute_max_deviation(events, &thinned);
    let compression_ratio = (output_count as f64) / (input_count as f64);

    Ok(ThinningResult {
        events: thinned,
        stats: ThinningStats {
            input_count,
            output_count,
            removed_count,
            max_deviation,
            compression_ratio,
        },
    })
}

pub fn build_and_thin_cc_ramp(
    request: &CcRampRequest,
    policy: &ThinningPolicy,
) -> Result<ThinningResult, CcLaneError> {
    let raw = build_cc_ramp(request)?;
    thin_cc_events(&raw, policy)
}

pub fn sample_cc_value_at(
    events: &[CcEvent],
    tick: u64,
    curve: RampCurveMode,
    resolution: CcLaneResolution,
) -> Result<Option<u16>, CcLaneError> {
    validate_curve_mode(curve)?;
    if events.is_empty() {
        return Ok(None);
    }
    let max_value = resolution.max_value();
    let mut previous_tick = events[0].tick;
    for event in events {
        if event.tick < previous_tick {
            return Err(CcLaneError::NonMonotonicTicks {
                previous_tick,
                current_tick: event.tick,
            });
        }
        if event.value > max_value {
            return Err(CcLaneError::InvalidValueRange {
                value: event.value,
                max_value,
            });
        }
        previous_tick = event.tick;
    }
    if tick <= events[0].tick {
        return Ok(Some(events[0].value));
    }
    let last_idx = events.len() - 1;
    if tick >= events[last_idx].tick {
        return Ok(Some(events[last_idx].value));
    }
    let right_idx = events.partition_point(|event| event.tick < tick);
    if events[right_idx].tick == tick {
        return Ok(Some(events[right_idx].value));
    }
    let left = events[right_idx - 1];
    let right = events[right_idx];
    let span = right.tick - left.tick;
    if span == 0 {
        return Ok(Some(right.value));
    }
    let progress = ((tick - left.tick) as f64) / (span as f64);
    let value = evaluate_ramp_value(left.value, right.value, progress, curve, resolution)?;
    Ok(Some(value))
}

#[cfg(test)]
mod tests;
