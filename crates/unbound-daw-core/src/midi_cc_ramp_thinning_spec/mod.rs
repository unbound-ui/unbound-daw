use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_CC: u8 = 127;
const MAX_MIDI_VALUE_7BIT: u8 = 127;
const MAX_MIDI_VALUE_14BIT: u16 = 16_383;
const MAX_MSB_CC: u8 = 31;
const LSB_CC_OFFSET: u8 = 32;
const MAX_RAMP_POINTS: usize = 16_384;
const DEFAULT_MIDI_BYTES_PER_CC: u8 = 3;
const MIN_TENSION: f64 = -1.0;
const MAX_TENSION: f64 = 1.0;

#[derive(Debug, Clone, PartialEq)]
pub enum MidiCcSpecError {
    InvalidChannel {
        channel: u8,
    },
    InvalidCcNumber {
        cc: u8,
    },
    InvalidValue7Bit {
        value: u8,
    },
    InvalidValue14Bit {
        value: u16,
    },
    InvalidRampRange,
    InvalidStepInterval,
    InvalidCurveTension,
    TooManyRampPoints {
        requested: usize,
        max: usize,
    },
    EmptyPointSequence,
    NonMonotonicTicks,
    InvalidTolerance,
    InvalidMsbCc {
        cc: u8,
    },
    OrphanLsb {
        msb_cc: u8,
        lsb_cc: u8,
        tick: u64,
    },
    IncompleteMsbPair {
        msb_cc: u8,
        lsb_cc: u8,
        tick: u64,
    },
    SplitPairAcrossTick {
        msb_cc: u8,
        lsb_cc: u8,
        msb_tick: u64,
        lsb_tick: u64,
    },
    InvalidBandwidthBudget,
    InvalidTicksPerSecond,
}

impl MidiCcSpecError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidChannel { .. } => "MIDI 通道超出范围（有效值为 0 至 15）",
            Self::InvalidCcNumber { .. } => "MIDI CC 编号超出范围（有效值为 0 至 127）",
            Self::InvalidValue7Bit { .. } => "7 位 CC 数值超出范围（有效值为 0 至 127）",
            Self::InvalidValue14Bit { .. } => "14 位 CC 数值超出范围（有效值为 0 至 16383）",
            Self::InvalidRampRange => "斜坡起止 tick 顺序无效（结束 tick 不得小于起始 tick）",
            Self::InvalidStepInterval => "斜坡采样间隔 tick 必须大于 0",
            Self::InvalidCurveTension => "曲线张力参数必须是有限数值且在 -1.0 至 1.0 范围内",
            Self::TooManyRampPoints { .. } => "斜坡采样点数量超过单次允许上限",
            Self::EmptyPointSequence => "CC 事件序列不能为空",
            Self::NonMonotonicTicks => "CC 事件序列的 tick 必须单调不减",
            Self::InvalidTolerance => "抽稀容差必须大于 0",
            Self::InvalidMsbCc { .. } => "14 位 CC 的 MSB 编号无效（有效值为 0 至 31）",
            Self::OrphanLsb { .. } => "检测到缺少对应 MSB 配对的孤立 14 位 CC LSB 事件",
            Self::IncompleteMsbPair { .. } => "检测到缺少对应 LSB 配对的不完整 14 位 CC MSB 事件",
            Self::SplitPairAcrossTick { .. } => {
                "14 位 CC 的 MSB 与 LSB 未在允许的 tick 窗口内成对提交"
            }
            Self::InvalidBandwidthBudget => {
                "带宽限流预算参数无效（速率、突发容量与字节数必须大于 0）"
            }
            Self::InvalidTicksPerSecond => "时间基准 tick/秒 必须是大于 0 的有限数值",
        }
    }
}

impl fmt::Display for MidiCcSpecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

impl Error for MidiCcSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CcCurveShape {
    Linear,
    SCurve { tension: f64 },
    Step { hold_start: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcEvent7Bit {
    pub tick: u64,
    pub channel: u8,
    pub cc: u8,
    pub value: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcEvent14Bit {
    pub tick: u64,
    pub channel: u8,
    pub msb_cc: u8,
    pub value: u16,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CcRampConfig {
    pub channel: u8,
    pub cc: u8,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_value: u8,
    pub end_value: u8,
    pub step_ticks: u64,
    pub shape: CcCurveShape,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CcRampConfig14Bit {
    pub channel: u8,
    pub msb_cc: u8,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_value: u16,
    pub end_value: u16,
    pub step_ticks: u64,
    pub shape: CcCurveShape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThinningConfig {
    pub value_tolerance: u16,
    pub min_tick_gap: u64,
    pub preserve_extrema: bool,
    pub preserve_inflection: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinningReport<T> {
    pub events: Vec<T>,
    pub original_count: usize,
    pub kept_count: usize,
    pub dropped_count: usize,
    pub extrema_kept: usize,
    pub inflection_kept: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CcAtomicityMode {
    StrictSameTick,
    AllowAdjacentTick,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandwidthBudgetConfig {
    pub max_bytes_per_second: u32,
    pub burst_bytes: u32,
    pub ticks_per_second: f64,
    pub bytes_per_message: u8,
}

impl Default for BandwidthBudgetConfig {
    fn default() -> Self {
        Self {
            max_bytes_per_second: 3_125,
            burst_bytes: 96,
            ticks_per_second: 960.0,
            bytes_per_message: DEFAULT_MIDI_BYTES_PER_CC,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandwidthBudgetReport {
    pub allowed: Vec<CcEvent7Bit>,
    pub deferred: Vec<CcEvent7Bit>,
    pub dropped: Vec<CcEvent7Bit>,
    pub bytes_sent: usize,
    pub peak_bucket_usage: f64,
}

pub fn split_14bit_value(value: u16) -> Result<(u8, u8), MidiCcSpecError> {
    if value > MAX_MIDI_VALUE_14BIT {
        return Err(MidiCcSpecError::InvalidValue14Bit { value });
    }
    let msb = ((value >> 7) & 0x7F) as u8;
    let lsb = (value & 0x7F) as u8;
    Ok((msb, lsb))
}

pub fn combine_14bit_value(msb: u8, lsb: u8) -> Result<u16, MidiCcSpecError> {
    if msb > MAX_MIDI_VALUE_7BIT {
        return Err(MidiCcSpecError::InvalidValue7Bit { value: msb });
    }
    if lsb > MAX_MIDI_VALUE_7BIT {
        return Err(MidiCcSpecError::InvalidValue7Bit { value: lsb });
    }
    Ok((u16::from(msb) << 7) | u16::from(lsb))
}

fn validate_channel(channel: u8) -> Result<(), MidiCcSpecError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(MidiCcSpecError::InvalidChannel { channel });
    }
    Ok(())
}

fn validate_cc(cc: u8) -> Result<(), MidiCcSpecError> {
    if cc > MAX_MIDI_CC {
        return Err(MidiCcSpecError::InvalidCcNumber { cc });
    }
    Ok(())
}

fn validate_value_7bit(value: u8) -> Result<(), MidiCcSpecError> {
    if value > MAX_MIDI_VALUE_7BIT {
        return Err(MidiCcSpecError::InvalidValue7Bit { value });
    }
    Ok(())
}

fn validate_curve_shape(shape: CcCurveShape) -> Result<(), MidiCcSpecError> {
    if let CcCurveShape::SCurve { tension } = shape {
        if !tension.is_finite() || !(MIN_TENSION..=MAX_TENSION).contains(&tension) {
            return Err(MidiCcSpecError::InvalidCurveTension);
        }
    }
    Ok(())
}

fn evaluate_curve(shape: CcCurveShape, t: f64) -> f64 {
    let clamped = t.clamp(0.0, 1.0);
    match shape {
        CcCurveShape::Linear => clamped,
        CcCurveShape::SCurve { tension } => {
            let smooth = clamped * clamped * (3.0 - 2.0 * clamped);
            if tension >= 0.0 {
                let steeper = smooth * smooth * (3.0 - 2.0 * smooth);
                smooth + (steeper - smooth) * tension
            } else {
                let blend = -tension;
                smooth + (clamped - smooth) * blend
            }
        }
        CcCurveShape::Step { hold_start } => {
            if hold_start {
                if clamped >= 1.0 { 1.0 } else { 0.0 }
            } else if clamped <= 0.0 {
                0.0
            } else {
                1.0
            }
        }
    }
}

fn collect_ramp_ticks(
    start_tick: u64,
    end_tick: u64,
    step_ticks: u64,
) -> Result<Vec<u64>, MidiCcSpecError> {
    if end_tick < start_tick {
        return Err(MidiCcSpecError::InvalidRampRange);
    }
    if step_ticks == 0 {
        return Err(MidiCcSpecError::InvalidStepInterval);
    }
    let span = end_tick - start_tick;
    let segments = span / step_ticks;
    let exact = span % step_ticks == 0;
    let extra = if exact { 1usize } else { 2usize };
    let estimated = usize::try_from(segments)
        .ok()
        .and_then(|count| count.checked_add(extra));
    let Some(requested) = estimated else {
        return Err(MidiCcSpecError::TooManyRampPoints {
            requested: usize::MAX,
            max: MAX_RAMP_POINTS,
        });
    };
    if requested > MAX_RAMP_POINTS {
        return Err(MidiCcSpecError::TooManyRampPoints {
            requested,
            max: MAX_RAMP_POINTS,
        });
    }

    let mut ticks = Vec::with_capacity(requested);
    let mut current = start_tick;
    while current < end_tick {
        ticks.push(current);
        current = current.saturating_add(step_ticks);
        if current >= end_tick {
            break;
        }
    }
    ticks.push(end_tick);
    Ok(ticks)
}

pub fn sample_cc_ramp(config: &CcRampConfig) -> Result<Vec<CcEvent7Bit>, MidiCcSpecError> {
    validate_channel(config.channel)?;
    validate_cc(config.cc)?;
    validate_value_7bit(config.start_value)?;
    validate_value_7bit(config.end_value)?;
    validate_curve_shape(config.shape)?;

    let ticks = collect_ramp_ticks(config.start_tick, config.end_tick, config.step_ticks)?;
    if config.start_tick == config.end_tick {
        return Ok(vec![CcEvent7Bit {
            tick: config.end_tick,
            channel: config.channel,
            cc: config.cc,
            value: config.end_value,
        }]);
    }

    let span = (config.end_tick - config.start_tick) as f64;
    let start_v = f64::from(config.start_value);
    let end_v = f64::from(config.end_value);
    let mut events = Vec::with_capacity(ticks.len());
    for tick in ticks {
        let value = if tick == config.start_tick {
            config.start_value
        } else if tick == config.end_tick {
            config.end_value
        } else {
            let t = (tick - config.start_tick) as f64 / span;
            let eased = evaluate_curve(config.shape, t);
            let raw = start_v + (end_v - start_v) * eased;
            raw.round().clamp(0.0, f64::from(MAX_MIDI_VALUE_7BIT)) as u8
        };
        events.push(CcEvent7Bit {
            tick,
            channel: config.channel,
            cc: config.cc,
            value,
        });
    }
    Ok(events)
}

pub fn sample_cc_ramp_14bit(
    config: &CcRampConfig14Bit,
) -> Result<Vec<CcEvent14Bit>, MidiCcSpecError> {
    validate_channel(config.channel)?;
    if config.msb_cc > MAX_MSB_CC {
        return Err(MidiCcSpecError::InvalidMsbCc { cc: config.msb_cc });
    }
    if config.start_value > MAX_MIDI_VALUE_14BIT {
        return Err(MidiCcSpecError::InvalidValue14Bit {
            value: config.start_value,
        });
    }
    if config.end_value > MAX_MIDI_VALUE_14BIT {
        return Err(MidiCcSpecError::InvalidValue14Bit {
            value: config.end_value,
        });
    }
    validate_curve_shape(config.shape)?;

    let ticks = collect_ramp_ticks(config.start_tick, config.end_tick, config.step_ticks)?;
    if config.start_tick == config.end_tick {
        return Ok(vec![CcEvent14Bit {
            tick: config.end_tick,
            channel: config.channel,
            msb_cc: config.msb_cc,
            value: config.end_value,
        }]);
    }

    let span = (config.end_tick - config.start_tick) as f64;
    let start_v = f64::from(config.start_value);
    let end_v = f64::from(config.end_value);
    let mut events = Vec::with_capacity(ticks.len());
    for tick in ticks {
        let value = if tick == config.start_tick {
            config.start_value
        } else if tick == config.end_tick {
            config.end_value
        } else {
            let t = (tick - config.start_tick) as f64 / span;
            let eased = evaluate_curve(config.shape, t);
            let raw = start_v + (end_v - start_v) * eased;
            raw.round().clamp(0.0, f64::from(MAX_MIDI_VALUE_14BIT)) as u16
        };
        events.push(CcEvent14Bit {
            tick,
            channel: config.channel,
            msb_cc: config.msb_cc,
            value,
        });
    }
    Ok(events)
}

fn is_local_extremum(prev: f64, curr: f64, next: f64) -> bool {
    (curr > prev && curr > next) || (curr < prev && curr < next)
}

fn is_inflection_point(
    prev_tick: u64,
    prev_val: f64,
    curr_tick: u64,
    curr_val: f64,
    next_tick: u64,
    next_val: f64,
    tolerance: f64,
) -> bool {
    let dt1 = curr_tick.saturating_sub(prev_tick);
    let dt2 = next_tick.saturating_sub(curr_tick);
    if dt1 == 0 || dt2 == 0 {
        return false;
    }
    let s1 = (curr_val - prev_val) / dt1 as f64;
    let s2 = (next_val - curr_val) / dt2 as f64;
    let expected = prev_val + (next_val - prev_val) * (dt1 as f64 / (dt1 + dt2) as f64);
    let deviation = (curr_val - expected).abs();
    let slope_delta = (s2 - s1).abs();
    let sign_flip = (s1 > 0.0 && s2 < 0.0) || (s1 < 0.0 && s2 > 0.0);
    sign_flip || (deviation > tolerance && slope_delta > 0.0)
}

pub fn thin_cc_events_7bit(
    events: &[CcEvent7Bit],
    config: &ThinningConfig,
) -> Result<ThinningReport<CcEvent7Bit>, MidiCcSpecError> {
    if events.is_empty() {
        return Err(MidiCcSpecError::EmptyPointSequence);
    }
    if config.value_tolerance == 0 {
        return Err(MidiCcSpecError::InvalidTolerance);
    }

    let mut prev_tick = events[0].tick;
    for event in events {
        validate_channel(event.channel)?;
        validate_cc(event.cc)?;
        validate_value_7bit(event.value)?;
        if event.tick < prev_tick {
            return Err(MidiCcSpecError::NonMonotonicTicks);
        }
        prev_tick = event.tick;
    }

    if events.len() <= 2 {
        let kept = events.len();
        return Ok(ThinningReport {
            events: events.to_vec(),
            original_count: kept,
            kept_count: kept,
            dropped_count: 0,
            extrema_kept: 0,
            inflection_kept: 0,
        });
    }

    let tolerance = f64::from(config.value_tolerance);
    let mut kept = Vec::with_capacity(events.len());
    kept.push(events[0]);
    let mut last_kept = events[0];
    let mut extrema_kept = 0usize;
    let mut inflection_kept = 0usize;

    for idx in 1..(events.len() - 1) {
        let prev = events[idx - 1];
        let curr = events[idx];
        let next = events[idx + 1];

        let extremum = config.preserve_extrema
            && is_local_extremum(
                f64::from(prev.value),
                f64::from(curr.value),
                f64::from(next.value),
            );
        let inflection = config.preserve_inflection
            && !extremum
            && is_inflection_point(
                prev.tick,
                f64::from(prev.value),
                curr.tick,
                f64::from(curr.value),
                next.tick,
                f64::from(next.value),
                tolerance,
            );

        let gap_ok = curr.tick.saturating_sub(last_kept.tick) >= config.min_tick_gap;
        let span = next.tick.saturating_sub(last_kept.tick);
        let interpolated = if span == 0 {
            f64::from(last_kept.value)
        } else {
            let ratio = curr.tick.saturating_sub(last_kept.tick) as f64 / span as f64;
            f64::from(last_kept.value)
                + (f64::from(next.value) - f64::from(last_kept.value)) * ratio
        };
        let window_exceeded = (f64::from(curr.value) - interpolated).abs() > tolerance;

        if extremum || inflection || (gap_ok && window_exceeded) {
            kept.push(curr);
            last_kept = curr;
            if extremum {
                extrema_kept += 1;
            } else if inflection {
                inflection_kept += 1;
            }
        }
    }

    if let Some(&last) = events.last() {
        kept.push(last);
    }

    let original_count = events.len();
    let kept_count = kept.len();
    Ok(ThinningReport {
        events: kept,
        original_count,
        kept_count,
        dropped_count: original_count.saturating_sub(kept_count),
        extrema_kept,
        inflection_kept,
    })
}

pub fn expand_14bit_to_7bit_pairs(
    events: &[CcEvent14Bit],
) -> Result<Vec<CcEvent7Bit>, MidiCcSpecError> {
    if events.is_empty() {
        return Err(MidiCcSpecError::EmptyPointSequence);
    }
    let mut prev_tick = events[0].tick;
    let mut out = Vec::with_capacity(events.len() * 2);
    for event in events {
        validate_channel(event.channel)?;
        if event.msb_cc > MAX_MSB_CC {
            return Err(MidiCcSpecError::InvalidMsbCc { cc: event.msb_cc });
        }
        if event.tick < prev_tick {
            return Err(MidiCcSpecError::NonMonotonicTicks);
        }
        let (msb, lsb) = split_14bit_value(event.value)?;
        out.push(CcEvent7Bit {
            tick: event.tick,
            channel: event.channel,
            cc: event.msb_cc,
            value: msb,
        });
        out.push(CcEvent7Bit {
            tick: event.tick,
            channel: event.channel,
            cc: event.msb_cc + LSB_CC_OFFSET,
            value: lsb,
        });
        prev_tick = event.tick;
    }
    Ok(out)
}

pub fn validate_14bit_pair_atomicity(
    raw_events: &[CcEvent7Bit],
    mode: CcAtomicityMode,
) -> Result<Vec<CcEvent14Bit>, MidiCcSpecError> {
    if raw_events.is_empty() {
        return Err(MidiCcSpecError::EmptyPointSequence);
    }

    let max_delta = match mode {
        CcAtomicityMode::StrictSameTick => 0u64,
        CcAtomicityMode::AllowAdjacentTick => 1u64,
    };

    let mut prev_tick = raw_events[0].tick;
    let mut pending_msb: BTreeMap<(u8, u8), (u64, u8)> = BTreeMap::new();
    let mut paired = Vec::new();

    for event in raw_events {
        validate_channel(event.channel)?;
        validate_cc(event.cc)?;
        validate_value_7bit(event.value)?;
        if event.tick < prev_tick {
            return Err(MidiCcSpecError::NonMonotonicTicks);
        }
        prev_tick = event.tick;

        if event.cc <= MAX_MSB_CC {
            let key = (event.channel, event.cc);
            if let Some((old_tick, _)) = pending_msb.insert(key, (event.tick, event.value)) {
                return Err(MidiCcSpecError::IncompleteMsbPair {
                    msb_cc: event.cc,
                    lsb_cc: event.cc + LSB_CC_OFFSET,
                    tick: old_tick,
                });
            }
        } else if event.cc <= MAX_MSB_CC + LSB_CC_OFFSET {
            let msb_cc = event.cc - LSB_CC_OFFSET;
            let key = (event.channel, msb_cc);
            let Some((msb_tick, msb_val)) = pending_msb.remove(&key) else {
                return Err(MidiCcSpecError::OrphanLsb {
                    msb_cc,
                    lsb_cc: event.cc,
                    tick: event.tick,
                });
            };
            let delta = event.tick.saturating_sub(msb_tick);
            if delta > max_delta {
                return Err(MidiCcSpecError::SplitPairAcrossTick {
                    msb_cc,
                    lsb_cc: event.cc,
                    msb_tick,
                    lsb_tick: event.tick,
                });
            }
            let value = combine_14bit_value(msb_val, event.value)?;
            paired.push(CcEvent14Bit {
                tick: event.tick,
                channel: event.channel,
                msb_cc,
                value,
            });
        }
    }

    if let Some(((_, msb_cc), (tick, _))) = pending_msb.into_iter().next() {
        return Err(MidiCcSpecError::IncompleteMsbPair {
            msb_cc,
            lsb_cc: msb_cc + LSB_CC_OFFSET,
            tick,
        });
    }

    Ok(paired)
}

pub fn apply_bandwidth_budget(
    events: &[CcEvent7Bit],
    config: &BandwidthBudgetConfig,
) -> Result<BandwidthBudgetReport, MidiCcSpecError> {
    if events.is_empty() {
        return Err(MidiCcSpecError::EmptyPointSequence);
    }
    if config.max_bytes_per_second == 0
        || config.burst_bytes == 0
        || config.bytes_per_message == 0
        || config.burst_bytes < u32::from(config.bytes_per_message)
    {
        return Err(MidiCcSpecError::InvalidBandwidthBudget);
    }
    if !config.ticks_per_second.is_finite() || config.ticks_per_second <= 0.0 {
        return Err(MidiCcSpecError::InvalidTicksPerSecond);
    }

    let mut prev_tick = events[0].tick;
    for event in events {
        validate_channel(event.channel)?;
        validate_cc(event.cc)?;
        validate_value_7bit(event.value)?;
        if event.tick < prev_tick {
            return Err(MidiCcSpecError::NonMonotonicTicks);
        }
        prev_tick = event.tick;
    }

    let burst = f64::from(config.burst_bytes);
    let rate = f64::from(config.max_bytes_per_second);
    let cost = f64::from(config.bytes_per_message);
    let last_tick = events[events.len() - 1].tick;

    let mut tokens = burst;
    let mut current_tick = events[0].tick;
    let mut allowed = Vec::new();
    let mut deferred = Vec::new();
    let mut dropped = Vec::new();
    let mut bytes_sent = 0usize;
    let mut peak_bucket_usage = 0.0f64;

    for event in events {
        if event.tick > current_tick {
            let elapsed_sec = (event.tick - current_tick) as f64 / config.ticks_per_second;
            tokens = (tokens + elapsed_sec * rate).min(burst);
            current_tick = event.tick;
        }

        if tokens + 1e-9 >= cost {
            tokens = (tokens - cost).max(0.0);
            allowed.push(*event);
            bytes_sent += usize::from(config.bytes_per_message);
            let usage = (burst - tokens) / burst;
            if usage > peak_bucket_usage {
                peak_bucket_usage = usage;
            }
        } else {
            let deficit = cost - tokens;
            let wait_ticks = (deficit / rate * config.ticks_per_second).ceil() as u64;
            let target_tick = event.tick.saturating_add(wait_ticks.max(1));
            if target_tick <= last_tick {
                let mut shifted = *event;
                shifted.tick = target_tick;
                deferred.push(shifted);
            } else {
                dropped.push(*event);
            }
        }
    }

    Ok(BandwidthBudgetReport {
        allowed,
        deferred,
        dropped,
        bytes_sent,
        peak_bucket_usage: peak_bucket_usage.clamp(0.0, 1.0),
    })
}

#[cfg(test)]
mod tests;
