use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AftertouchError {
    InvalidChannel(u8),
    InvalidNote(u8),
    InvalidPressure(u8),
    EmptyActiveNotes,
    InvalidWindowTicks,
    InvalidMinIntervalTicks,
    InvalidDeltaThreshold(u8),
    InvalidNoteRange { low: u8, high: u8 },
    InvalidWeightPercent(u8),
    UnsortedEvents { prev_tick: u64, curr_tick: u64 },
    InvalidSpanBounds { start_tick: u64, end_tick: u64 },
    ExcessiveOutputLimit(usize),
}

impl fmt::Display for AftertouchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "MIDI 通道值非法：{}，有效范围为 0..=15", ch)
            }
            Self::InvalidNote(note) => {
                write!(f, "MIDI 音符号非法：{}，有效范围为 0..=127", note)
            }
            Self::InvalidPressure(val) => {
                write!(f, "触后压力值非法：{}，有效范围为 0..=127", val)
            }
            Self::EmptyActiveNotes => {
                write!(f, "展开复音触后时目标活跃音符集合为空")
            }
            Self::InvalidWindowTicks => {
                write!(f, "归并时间窗长度必须大于 0 tick")
            }
            Self::InvalidMinIntervalTicks => {
                write!(f, "抽稀最小间隔必须大于 0 tick")
            }
            Self::InvalidDeltaThreshold(delta) => {
                write!(f, "抽稀变化阈值非法：{}，有效范围为 0..=127", delta)
            }
            Self::InvalidNoteRange { low, high } => {
                write!(f, "音符范围非法：下限 {} 大于上限 {}", low, high)
            }
            Self::InvalidWeightPercent(pct) => {
                write!(f, "权重百分比非法：{}，有效范围为 0..=100", pct)
            }
            Self::UnsortedEvents {
                prev_tick,
                curr_tick,
            } => {
                write!(
                    f,
                    "输入事件时间轴未按非递减排序：前序 tick {} 大于当前 tick {}",
                    prev_tick, curr_tick
                )
            }
            Self::InvalidSpanBounds {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "活跃音符区间非法：起始 tick {} 大于结束 tick {}",
                    start_tick, end_tick
                )
            }
            Self::ExcessiveOutputLimit(count) => {
                write!(f, "输出事件数量超出限制：{}", count)
            }
        }
    }
}

impl Error for AftertouchError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PolyAftertouchEvent {
    pub tick: u64,
    pub channel: u8,
    pub note: u8,
    pub pressure: u8,
}

impl PolyAftertouchEvent {
    pub fn new(tick: u64, channel: u8, note: u8, pressure: u8) -> Result<Self, AftertouchError> {
        let ev = Self {
            tick,
            channel,
            note,
            pressure,
        };
        ev.validate()?;
        Ok(ev)
    }

    pub fn validate(&self) -> Result<(), AftertouchError> {
        if self.channel > 15 {
            return Err(AftertouchError::InvalidChannel(self.channel));
        }
        if self.note > 127 {
            return Err(AftertouchError::InvalidNote(self.note));
        }
        if self.pressure > 127 {
            return Err(AftertouchError::InvalidPressure(self.pressure));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChannelAftertouchEvent {
    pub tick: u64,
    pub channel: u8,
    pub pressure: u8,
}

impl ChannelAftertouchEvent {
    pub fn new(tick: u64, channel: u8, pressure: u8) -> Result<Self, AftertouchError> {
        let ev = Self {
            tick,
            channel,
            pressure,
        };
        ev.validate()?;
        Ok(ev)
    }

    pub fn validate(&self) -> Result<(), AftertouchError> {
        if self.channel > 15 {
            return Err(AftertouchError::InvalidChannel(self.channel));
        }
        if self.pressure > 127 {
            return Err(AftertouchError::InvalidPressure(self.pressure));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveNoteSpan {
    pub channel: u8,
    pub note: u8,
    pub start_tick: u64,
    pub end_tick: u64,
}

impl ActiveNoteSpan {
    pub fn new(
        channel: u8,
        note: u8,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<Self, AftertouchError> {
        if channel > 15 {
            return Err(AftertouchError::InvalidChannel(channel));
        }
        if note > 127 {
            return Err(AftertouchError::InvalidNote(note));
        }
        if start_tick > end_tick {
            return Err(AftertouchError::InvalidSpanBounds {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            channel,
            note,
            start_tick,
            end_tick,
        })
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick <= self.end_tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergePolicy {
    MaxValue,
    MeanRounded,
    LastEvent,
    WeightedMaxBias { max_weight_percent: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpandPolicy {
    BroadcastEqual,
    ProportionalToNoteWeight,
    HighestNoteOnly,
    NoteRangeFiltered { low: u8, high: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThinningConfig {
    pub min_interval_ticks: u64,
    pub delta_threshold: u8,
    pub preserve_zero: bool,
    pub preserve_peak: bool,
    pub max_events_per_stream: usize,
}

impl ThinningConfig {
    pub fn default_balanced() -> Self {
        Self {
            min_interval_ticks: 10,
            delta_threshold: 2,
            preserve_zero: true,
            preserve_peak: true,
            max_events_per_stream: 4096,
        }
    }

    pub fn validate(&self) -> Result<(), AftertouchError> {
        if self.min_interval_ticks == 0 {
            return Err(AftertouchError::InvalidMinIntervalTicks);
        }
        if self.delta_threshold > 127 {
            return Err(AftertouchError::InvalidDeltaThreshold(self.delta_threshold));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConversionStats {
    pub input_count: usize,
    pub output_count: usize,
    pub merged_groups: usize,
    pub thinned_count: usize,
    pub peak_pressure: u8,
    pub zero_reset_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionReport<T> {
    pub events: Vec<T>,
    pub stats: ConversionStats,
}

fn validate_poly_slice(events: &[PolyAftertouchEvent]) -> Result<(), AftertouchError> {
    let mut prev: Option<u64> = None;
    for ev in events {
        ev.validate()?;
        if let Some(p) = prev
            && ev.tick < p
        {
            return Err(AftertouchError::UnsortedEvents {
                prev_tick: p,
                curr_tick: ev.tick,
            });
        }
        prev = Some(ev.tick);
    }
    Ok(())
}

fn validate_channel_slice(events: &[ChannelAftertouchEvent]) -> Result<(), AftertouchError> {
    let mut prev: Option<u64> = None;
    for ev in events {
        ev.validate()?;
        if let Some(p) = prev
            && ev.tick < p
        {
            return Err(AftertouchError::UnsortedEvents {
                prev_tick: p,
                curr_tick: ev.tick,
            });
        }
        prev = Some(ev.tick);
    }
    Ok(())
}

fn aggregate_pressures(values: &[u8], policy: MergePolicy) -> Result<u8, AftertouchError> {
    if values.is_empty() {
        return Ok(0);
    }
    let mut max_val = 0u8;
    let mut sum = 0u64;
    for &v in values {
        if v > max_val {
            max_val = v;
        }
        sum += u64::from(v);
    }
    let count = values.len() as u64;
    let mean = ((sum + count / 2) / count) as u8;
    let merged = match policy {
        MergePolicy::MaxValue => max_val,
        MergePolicy::MeanRounded => mean,
        MergePolicy::LastEvent => values[values.len() - 1],
        MergePolicy::WeightedMaxBias { max_weight_percent } => {
            if max_weight_percent > 100 {
                return Err(AftertouchError::InvalidWeightPercent(max_weight_percent));
            }
            let w = u64::from(max_weight_percent);
            let num = u64::from(max_val) * w + u64::from(mean) * (100 - w) + 50;
            (num / 100) as u8
        }
    };
    Ok(merged.min(127))
}

fn is_local_extremum(prev: u8, curr: u8, next: u8, delta_threshold: u8) -> bool {
    if curr == 127 && prev != 127 {
        return true;
    }
    let is_peak = curr > prev && curr > next;
    let is_trough = curr < prev && curr < next;
    (is_peak || is_trough) && curr.abs_diff(prev) >= delta_threshold
}

fn should_keep_point(
    prev_kept_tick: u64,
    prev_kept_pressure: u8,
    curr_tick: u64,
    curr_pressure: u8,
    next_pressure: Option<u8>,
    config: &ThinningConfig,
) -> bool {
    if config.preserve_zero && curr_pressure == 0 && prev_kept_pressure != 0 {
        return true;
    }
    if config.preserve_peak
        && let Some(next_p) = next_pressure
        && is_local_extremum(
            prev_kept_pressure,
            curr_pressure,
            next_p,
            config.delta_threshold,
        )
    {
        return true;
    }
    let dt = curr_tick.saturating_sub(prev_kept_tick);
    let dp = curr_pressure.abs_diff(prev_kept_pressure);
    if dp < config.delta_threshold && dt < config.min_interval_ticks {
        return false;
    }
    if dp < config.delta_threshold && config.delta_threshold > 0 {
        return false;
    }
    dt >= config.min_interval_ticks || dp >= config.delta_threshold.max(1)
}

pub fn thin_channel_events(
    events: &[ChannelAftertouchEvent],
    config: &ThinningConfig,
) -> Result<ConversionReport<ChannelAftertouchEvent>, AftertouchError> {
    config.validate()?;
    validate_channel_slice(events)?;

    let mut per_channel: BTreeMap<u8, Vec<ChannelAftertouchEvent>> = BTreeMap::new();
    for &ev in events {
        per_channel.entry(ev.channel).or_default().push(ev);
    }

    let mut out = Vec::new();
    let mut peak = 0u8;
    let mut zeros = 0usize;
    for stream in per_channel.into_values() {
        let len = stream.len();
        let mut last_kept: Option<ChannelAftertouchEvent> = None;
        for (idx, ev) in stream.iter().copied().enumerate() {
            let is_first = idx == 0;
            let is_last = idx + 1 == len;
            let keep = if is_first || is_last {
                true
            } else if let Some(prev) = last_kept {
                let next_p = stream.get(idx + 1).map(|n| n.pressure);
                should_keep_point(
                    prev.tick,
                    prev.pressure,
                    ev.tick,
                    ev.pressure,
                    next_p,
                    config,
                )
            } else {
                true
            };
            if keep {
                if ev.pressure > peak {
                    peak = ev.pressure;
                }
                if ev.pressure == 0 {
                    zeros += 1;
                }
                out.push(ev);
                last_kept = Some(ev);
            }
        }
    }

    out.sort_by_key(|ev| (ev.tick, ev.channel));
    if out.len() > config.max_events_per_stream {
        return Err(AftertouchError::ExcessiveOutputLimit(out.len()));
    }

    let thinned_count = events.len().saturating_sub(out.len());
    Ok(ConversionReport {
        stats: ConversionStats {
            input_count: events.len(),
            output_count: out.len(),
            merged_groups: 0,
            thinned_count,
            peak_pressure: peak,
            zero_reset_count: zeros,
        },
        events: out,
    })
}

pub fn thin_poly_events(
    events: &[PolyAftertouchEvent],
    config: &ThinningConfig,
) -> Result<ConversionReport<PolyAftertouchEvent>, AftertouchError> {
    config.validate()?;
    validate_poly_slice(events)?;

    let mut per_key: BTreeMap<(u8, u8), Vec<PolyAftertouchEvent>> = BTreeMap::new();
    for &ev in events {
        per_key.entry((ev.channel, ev.note)).or_default().push(ev);
    }

    let mut out = Vec::new();
    let mut peak = 0u8;
    let mut zeros = 0usize;
    for stream in per_key.into_values() {
        let len = stream.len();
        let mut last_kept: Option<PolyAftertouchEvent> = None;
        for (idx, ev) in stream.iter().copied().enumerate() {
            let is_first = idx == 0;
            let is_last = idx + 1 == len;
            let keep = if is_first || is_last {
                true
            } else if let Some(prev) = last_kept {
                let next_p = stream.get(idx + 1).map(|n| n.pressure);
                should_keep_point(
                    prev.tick,
                    prev.pressure,
                    ev.tick,
                    ev.pressure,
                    next_p,
                    config,
                )
            } else {
                true
            };
            if keep {
                if ev.pressure > peak {
                    peak = ev.pressure;
                }
                if ev.pressure == 0 {
                    zeros += 1;
                }
                out.push(ev);
                last_kept = Some(ev);
            }
        }
    }

    out.sort_by_key(|ev| (ev.tick, ev.channel, ev.note));
    if out.len() > config.max_events_per_stream {
        return Err(AftertouchError::ExcessiveOutputLimit(out.len()));
    }

    let thinned_count = events.len().saturating_sub(out.len());
    Ok(ConversionReport {
        stats: ConversionStats {
            input_count: events.len(),
            output_count: out.len(),
            merged_groups: 0,
            thinned_count,
            peak_pressure: peak,
            zero_reset_count: zeros,
        },
        events: out,
    })
}

pub fn merge_poly_to_channel(
    events: &[PolyAftertouchEvent],
    policy: MergePolicy,
    window_ticks: u64,
    thinning: &ThinningConfig,
) -> Result<ConversionReport<ChannelAftertouchEvent>, AftertouchError> {
    if window_ticks == 0 {
        return Err(AftertouchError::InvalidWindowTicks);
    }
    thinning.validate()?;
    validate_poly_slice(events)?;

    let mut buckets: BTreeMap<(u8, u64), (u64, Vec<u8>)> = BTreeMap::new();
    for &ev in events {
        let bucket_idx = ev.tick / window_ticks;
        let entry = buckets
            .entry((ev.channel, bucket_idx))
            .or_insert_with(|| (ev.tick, Vec::new()));
        if ev.tick < entry.0 {
            entry.0 = ev.tick;
        }
        entry.1.push(ev.pressure);
    }

    let merged_groups = buckets.len();
    let mut merged = Vec::with_capacity(merged_groups);
    for ((channel, _), (first_tick, values)) in buckets {
        let pressure = aggregate_pressures(&values, policy)?;
        merged.push(ChannelAftertouchEvent {
            tick: first_tick,
            channel,
            pressure,
        });
    }
    merged.sort_by_key(|ev| (ev.tick, ev.channel));

    let thinned = thin_channel_events(&merged, thinning)?;
    Ok(ConversionReport {
        stats: ConversionStats {
            input_count: events.len(),
            output_count: thinned.events.len(),
            merged_groups,
            thinned_count: thinned.stats.thinned_count,
            peak_pressure: thinned.stats.peak_pressure,
            zero_reset_count: thinned.stats.zero_reset_count,
        },
        events: thinned.events,
    })
}

pub fn merge_poly_stateful_max_to_channel(
    events: &[PolyAftertouchEvent],
    thinning: &ThinningConfig,
) -> Result<ConversionReport<ChannelAftertouchEvent>, AftertouchError> {
    thinning.validate()?;
    validate_poly_slice(events)?;

    let mut active_pressure: BTreeMap<(u8, u8), u8> = BTreeMap::new();
    let mut last_channel_max: BTreeMap<u8, u8> = BTreeMap::new();
    let mut raw_channel = Vec::new();
    let mut merged_groups = 0usize;

    let mut idx = 0usize;
    while idx < events.len() {
        let tick = events[idx].tick;
        let mut touched_channels = BTreeSet::new();
        while idx < events.len() && events[idx].tick == tick {
            let ev = events[idx];
            if ev.pressure == 0 {
                active_pressure.remove(&(ev.channel, ev.note));
            } else {
                active_pressure.insert((ev.channel, ev.note), ev.pressure);
            }
            touched_channels.insert(ev.channel);
            idx += 1;
        }
        for channel in touched_channels {
            merged_groups += 1;
            let mut max_p = 0u8;
            for ((ch, _), &p) in &active_pressure {
                if *ch == channel && p > max_p {
                    max_p = p;
                }
            }
            let prev = last_channel_max.get(&channel).copied();
            if prev != Some(max_p) {
                last_channel_max.insert(channel, max_p);
                raw_channel.push(ChannelAftertouchEvent {
                    tick,
                    channel,
                    pressure: max_p,
                });
            }
        }
    }

    let thinned = thin_channel_events(&raw_channel, thinning)?;
    Ok(ConversionReport {
        stats: ConversionStats {
            input_count: events.len(),
            output_count: thinned.events.len(),
            merged_groups,
            thinned_count: thinned.stats.thinned_count,
            peak_pressure: thinned.stats.peak_pressure,
            zero_reset_count: thinned.stats.zero_reset_count,
        },
        events: thinned.events,
    })
}

pub fn expand_channel_to_poly(
    events: &[ChannelAftertouchEvent],
    active_spans: &[ActiveNoteSpan],
    policy: ExpandPolicy,
    note_weights: &BTreeMap<(u8, u8), u8>,
    thinning: &ThinningConfig,
) -> Result<ConversionReport<PolyAftertouchEvent>, AftertouchError> {
    thinning.validate()?;
    validate_channel_slice(events)?;
    if let ExpandPolicy::NoteRangeFiltered { low, high } = policy {
        if low > 127 {
            return Err(AftertouchError::InvalidNote(low));
        }
        if high > 127 {
            return Err(AftertouchError::InvalidNote(high));
        }
        if low > high {
            return Err(AftertouchError::InvalidNoteRange { low, high });
        }
    }
    for span in active_spans {
        if span.channel > 15 {
            return Err(AftertouchError::InvalidChannel(span.channel));
        }
        if span.note > 127 {
            return Err(AftertouchError::InvalidNote(span.note));
        }
        if span.start_tick > span.end_tick {
            return Err(AftertouchError::InvalidSpanBounds {
                start_tick: span.start_tick,
                end_tick: span.end_tick,
            });
        }
    }

    let mut raw_poly = Vec::new();
    let mut merged_groups = 0usize;

    for &ev in events {
        let mut active_notes = BTreeSet::new();
        for span in active_spans {
            if span.channel == ev.channel && span.contains_tick(ev.tick) {
                active_notes.insert(span.note);
            }
        }
        if active_notes.is_empty() {
            return Err(AftertouchError::EmptyActiveNotes);
        }

        merged_groups += 1;
        match policy {
            ExpandPolicy::BroadcastEqual => {
                for note in active_notes {
                    raw_poly.push(PolyAftertouchEvent {
                        tick: ev.tick,
                        channel: ev.channel,
                        note,
                        pressure: ev.pressure,
                    });
                }
            }
            ExpandPolicy::ProportionalToNoteWeight => {
                for note in active_notes {
                    let weight = note_weights
                        .get(&(ev.channel, note))
                        .copied()
                        .unwrap_or(100);
                    if weight > 100 {
                        return Err(AftertouchError::InvalidWeightPercent(weight));
                    }
                    let scaled = ((u64::from(ev.pressure) * u64::from(weight) + 50) / 100) as u8;
                    raw_poly.push(PolyAftertouchEvent {
                        tick: ev.tick,
                        channel: ev.channel,
                        note,
                        pressure: scaled.min(127),
                    });
                }
            }
            ExpandPolicy::HighestNoteOnly => {
                if let Some(&highest) = active_notes.iter().next_back() {
                    raw_poly.push(PolyAftertouchEvent {
                        tick: ev.tick,
                        channel: ev.channel,
                        note: highest,
                        pressure: ev.pressure,
                    });
                }
            }
            ExpandPolicy::NoteRangeFiltered { low, high } => {
                for note in active_notes {
                    if note >= low && note <= high {
                        raw_poly.push(PolyAftertouchEvent {
                            tick: ev.tick,
                            channel: ev.channel,
                            note,
                            pressure: ev.pressure,
                        });
                    }
                }
            }
        }
    }

    raw_poly.sort_by_key(|ev| (ev.tick, ev.channel, ev.note));
    let thinned = thin_poly_events(&raw_poly, thinning)?;
    Ok(ConversionReport {
        stats: ConversionStats {
            input_count: events.len(),
            output_count: thinned.events.len(),
            merged_groups,
            thinned_count: thinned.stats.thinned_count,
            peak_pressure: thinned.stats.peak_pressure,
            zero_reset_count: thinned.stats.zero_reset_count,
        },
        events: thinned.events,
    })
}

pub fn roundtrip_max_error(
    original_poly: &[PolyAftertouchEvent],
    window_ticks: u64,
    thinning: &ThinningConfig,
) -> Result<u8, AftertouchError> {
    let report =
        merge_poly_to_channel(original_poly, MergePolicy::MaxValue, window_ticks, thinning)?;
    let mut expected_max: BTreeMap<(u8, u64), u8> = BTreeMap::new();
    for &ev in original_poly {
        let b = ev.tick / window_ticks;
        let slot = expected_max.entry((ev.channel, b)).or_insert(0);
        if ev.pressure > *slot {
            *slot = ev.pressure;
        }
    }

    let mut actual_map: BTreeMap<(u8, u64), u8> = BTreeMap::new();
    for &ev in &report.events {
        let b = ev.tick / window_ticks;
        actual_map.insert((ev.channel, b), ev.pressure);
    }

    let mut max_err = 0u8;
    for (key, &exp) in &expected_max {
        let act = actual_map.get(key).copied().unwrap_or(0);
        let diff = exp.abs_diff(act);
        if diff > max_err {
            max_err = diff;
        }
    }
    Ok(max_err)
}

pub fn build_note_pressure_envelope(
    events: &[PolyAftertouchEvent],
) -> Result<BTreeMap<(u8, u8), (u8, u8, u64, u64)>, AftertouchError> {
    validate_poly_slice(events)?;
    let mut env: BTreeMap<(u8, u8), (u8, u8, u64, u64)> = BTreeMap::new();
    for &ev in events {
        env.entry((ev.channel, ev.note))
            .and_modify(|slot| {
                if ev.pressure < slot.0 {
                    slot.0 = ev.pressure;
                }
                if ev.pressure > slot.1 {
                    slot.1 = ev.pressure;
                }
                if ev.tick < slot.2 {
                    slot.2 = ev.tick;
                }
                if ev.tick > slot.3 {
                    slot.3 = ev.tick;
                }
            })
            .or_insert((ev.pressure, ev.pressure, ev.tick, ev.tick));
    }
    Ok(env)
}

#[cfg(test)]
mod tests;
