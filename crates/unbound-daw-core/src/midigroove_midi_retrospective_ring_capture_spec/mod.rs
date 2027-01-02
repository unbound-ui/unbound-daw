use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const MAX_CHANNEL: u8 = 15;
const MAX_DATA_BYTE: u8 = 127;
const MAX_PITCH_BEND: u16 = 16_383;
const MICROS_PER_MINUTE: u128 = 60_000_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetrospectiveError {
    InvalidCapacity,
    InvalidPpq,
    InvalidTimeSignature,
    InvalidBpm,
    InvalidChannel(u8),
    InvalidDataByte(u8),
    InvalidPitchBend(u16),
    NonMonotonicTick { previous: u64, current: u64 },
    WindowOutOfRange { start: u64, end: u64 },
    EmptyCapture,
    InvalidWindowBars,
    InvalidQuantizeGrid,
    InvalidPrerollTicks,
    CaptureBufferFull { capacity: usize },
    TrackFilterEmpty,
    ChannelFilterEmpty,
}

impl fmt::Display for RetrospectiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCapacity => write!(f, "环形缓冲区容量必须大于零"),
            Self::InvalidPpq => write!(f, "每四分音符脉冲数必须大于零"),
            Self::InvalidTimeSignature => write!(f, "拍号分子须大于零且分母须为二的幂"),
            Self::InvalidBpm => write!(f, "速度毫拍值必须大于零"),
            Self::InvalidChannel(ch) => write!(f, "通道编号 {ch} 超出有效范围零至十五"),
            Self::InvalidDataByte(val) => write!(f, "数据字节 {val} 超出有效范围零至一百二十七"),
            Self::InvalidPitchBend(val) => write!(f, "弯音数值 {val} 超出有效范围"),
            Self::NonMonotonicTick { previous, current } => {
                write!(f, "事件时刻 {current} 早于上一个已捕获时刻 {previous}")
            }
            Self::WindowOutOfRange { start, end } => {
                write!(f, "提取区间起点 {start} 大于终点 {end}")
            }
            Self::EmptyCapture => write!(f, "环形缓冲区中没有可提取的已捕获事件"),
            Self::InvalidWindowBars => write!(f, "回溯小节数必须大于零"),
            Self::InvalidQuantizeGrid => write!(f, "量化网格步长必须大于零"),
            Self::InvalidPrerollTicks => write!(f, "预卷缓冲长度超出有效范围"),
            Self::CaptureBufferFull { capacity } => {
                write!(f, "严格模式下环形缓冲区已满，容量上限为 {capacity}")
            }
            Self::TrackFilterEmpty => write!(f, "轨道筛选集合不能为空"),
            Self::ChannelFilterEmpty => write!(f, "通道筛选集合不能为空"),
        }
    }
}

impl std::error::Error for RetrospectiveError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverflowPolicy {
    OverwriteOldest,
    RejectWhenFull,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, RetrospectiveError> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate()?;
        Ok(sig)
    }

    pub fn validate(&self) -> Result<(), RetrospectiveError> {
        if self.numerator == 0 || self.denominator == 0 || !self.denominator.is_power_of_two() {
            return Err(RetrospectiveError::InvalidTimeSignature);
        }
        Ok(())
    }

    pub fn ticks_per_beat(&self, ppq: u32) -> Result<u64, RetrospectiveError> {
        if ppq == 0 {
            return Err(RetrospectiveError::InvalidPpq);
        }
        self.validate()?;
        let numerator_ticks = u64::from(ppq)
            .checked_mul(4)
            .ok_or(RetrospectiveError::InvalidPpq)?;
        let beat_ticks = numerator_ticks / u64::from(self.denominator);
        if beat_ticks == 0 {
            return Err(RetrospectiveError::InvalidTimeSignature);
        }
        Ok(beat_ticks)
    }

    pub fn ticks_per_bar(&self, ppq: u32) -> Result<u64, RetrospectiveError> {
        let beat_ticks = self.ticks_per_beat(ppq)?;
        beat_ticks
            .checked_mul(u64::from(self.numerator))
            .ok_or(RetrospectiveError::InvalidTimeSignature)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetrospectiveConfig {
    pub capacity_events: usize,
    pub ppq: u32,
    pub time_signature: TimeSignature,
    pub bpm_milli: u32,
    pub overflow_policy: OverflowPolicy,
    pub auto_close_hanging_notes: bool,
    pub default_note_close_velocity: u8,
    pub dedup_same_tick_identical: bool,
}

impl Default for RetrospectiveConfig {
    fn default() -> Self {
        Self {
            capacity_events: 4096,
            ppq: 480,
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            bpm_milli: 120_000,
            overflow_policy: OverflowPolicy::OverwriteOldest,
            auto_close_hanging_notes: true,
            default_note_close_velocity: 0,
            dedup_same_tick_identical: false,
        }
    }
}

impl RetrospectiveConfig {
    pub fn validate(&self) -> Result<(), RetrospectiveError> {
        if self.capacity_events == 0 {
            return Err(RetrospectiveError::InvalidCapacity);
        }
        if self.ppq == 0 {
            return Err(RetrospectiveError::InvalidPpq);
        }
        self.time_signature.validate()?;
        let _ = self.time_signature.ticks_per_bar(self.ppq)?;
        if self.bpm_milli == 0 {
            return Err(RetrospectiveError::InvalidBpm);
        }
        if self.default_note_close_velocity > MAX_DATA_BYTE {
            return Err(RetrospectiveError::InvalidDataByte(
                self.default_note_close_velocity,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiPayload {
    NoteOn { note: u8, velocity: u8 },
    NoteOff { note: u8, velocity: u8 },
    ControlChange { controller: u8, value: u8 },
    ProgramChange { program: u8 },
    PitchBend { value: u16 },
    ChannelPressure { pressure: u8 },
    PolyAftertouch { note: u8, pressure: u8 },
    SustainPedal { pressed: bool },
}

impl MidiPayload {
    pub fn validate(&self) -> Result<(), RetrospectiveError> {
        match *self {
            Self::NoteOn { note, velocity } | Self::NoteOff { note, velocity } => {
                validate_data_byte(note)?;
                validate_data_byte(velocity)
            }
            Self::ControlChange { controller, value } => {
                validate_data_byte(controller)?;
                validate_data_byte(value)
            }
            Self::ProgramChange { program } => validate_data_byte(program),
            Self::PitchBend { value } => {
                if value > MAX_PITCH_BEND {
                    Err(RetrospectiveError::InvalidPitchBend(value))
                } else {
                    Ok(())
                }
            }
            Self::ChannelPressure { pressure } => validate_data_byte(pressure),
            Self::PolyAftertouch { note, pressure } => {
                validate_data_byte(note)?;
                validate_data_byte(pressure)
            }
            Self::SustainPedal { .. } => Ok(()),
        }
    }

    pub fn is_note_on_active(&self) -> bool {
        matches!(self, Self::NoteOn { velocity, .. } if *velocity > 0)
    }

    pub fn is_note_off_equivalent(&self) -> Option<u8> {
        match *self {
            Self::NoteOff { note, .. } => Some(note),
            Self::NoteOn { note, velocity: 0 } => Some(note),
            _ => None,
        }
    }
}

fn validate_data_byte(val: u8) -> Result<(), RetrospectiveError> {
    if val > MAX_DATA_BYTE {
        return Err(RetrospectiveError::InvalidDataByte(val));
    }
    Ok(())
}

fn validate_channel(channel: u8) -> Result<(), RetrospectiveError> {
    if channel > MAX_CHANNEL {
        return Err(RetrospectiveError::InvalidChannel(channel));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedEvent {
    pub sequence: u64,
    pub tick: u64,
    pub channel: u8,
    pub track_id: u32,
    pub payload: MidiPayload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarAlignmentMode {
    SnapFloorToBar,
    SnapNearestBar,
    SnapCeilToBar,
    RelativeToFirstEvent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlignedWindow {
    pub raw_start_tick: u64,
    pub raw_end_tick: u64,
    pub aligned_start_tick: u64,
    pub aligned_end_tick: u64,
    pub bar_count: u64,
    pub ticks_per_bar: u64,
}

pub fn align_window_to_bars(
    raw_start: u64,
    raw_end: u64,
    ppq: u32,
    time_signature: TimeSignature,
    mode: BarAlignmentMode,
) -> Result<AlignedWindow, RetrospectiveError> {
    if raw_start > raw_end {
        return Err(RetrospectiveError::WindowOutOfRange {
            start: raw_start,
            end: raw_end,
        });
    }
    let ticks_per_bar = time_signature.ticks_per_bar(ppq)?;
    let (aligned_start_tick, aligned_end_tick) = match mode {
        BarAlignmentMode::SnapFloorToBar => {
            let start = (raw_start / ticks_per_bar) * ticks_per_bar;
            let end_rem = raw_end % ticks_per_bar;
            let end = if end_rem == 0 && raw_end > start {
                raw_end
            } else {
                raw_end
                    .saturating_add(ticks_per_bar - end_rem)
                    .max(start.saturating_add(ticks_per_bar))
            };
            (start, end)
        }
        BarAlignmentMode::SnapNearestBar => {
            let start_rem = raw_start % ticks_per_bar;
            let start = if start_rem * 2 >= ticks_per_bar {
                raw_start.saturating_add(ticks_per_bar - start_rem)
            } else {
                raw_start - start_rem
            };
            let end_rem = raw_end % ticks_per_bar;
            let mut end = if end_rem * 2 >= ticks_per_bar {
                raw_end.saturating_add(ticks_per_bar - end_rem)
            } else {
                raw_end - end_rem
            };
            if end <= start {
                end = start.saturating_add(ticks_per_bar);
            }
            (start, end)
        }
        BarAlignmentMode::SnapCeilToBar => {
            let start_rem = raw_start % ticks_per_bar;
            let start = if start_rem == 0 {
                raw_start
            } else {
                raw_start.saturating_add(ticks_per_bar - start_rem)
            };
            let end_rem = raw_end % ticks_per_bar;
            let mut end = if end_rem == 0 {
                raw_end
            } else {
                raw_end.saturating_add(ticks_per_bar - end_rem)
            };
            if end <= start {
                end = start.saturating_add(ticks_per_bar);
            }
            (start, end)
        }
        BarAlignmentMode::RelativeToFirstEvent => {
            let span = raw_end.saturating_sub(raw_start);
            let bars = if span == 0 {
                1
            } else {
                span.div_ceil(ticks_per_bar)
            };
            (raw_start, raw_start.saturating_add(bars * ticks_per_bar))
        }
    };
    let span = aligned_end_tick.saturating_sub(aligned_start_tick);
    let bar_count = span.div_ceil(ticks_per_bar).max(1);
    Ok(AlignedWindow {
        raw_start_tick: raw_start,
        raw_end_tick: raw_end,
        aligned_start_tick,
        aligned_end_tick,
        bar_count,
        ticks_per_bar,
    })
}

pub fn quantize_tick(tick: u64, grid_ticks: u64) -> Result<u64, RetrospectiveError> {
    if grid_ticks == 0 {
        return Err(RetrospectiveError::InvalidQuantizeGrid);
    }
    let rem = tick % grid_ticks;
    if rem * 2 >= grid_ticks {
        Ok(tick.saturating_add(grid_ticks - rem))
    } else {
        Ok(tick - rem)
    }
}

pub fn ticks_to_micros(ticks: u64, ppq: u32, bpm_milli: u32) -> Result<u128, RetrospectiveError> {
    if ppq == 0 {
        return Err(RetrospectiveError::InvalidPpq);
    }
    if bpm_milli == 0 {
        return Err(RetrospectiveError::InvalidBpm);
    }
    let denom = u128::from(ppq) * u128::from(bpm_milli);
    let numer = u128::from(ticks) * MICROS_PER_MINUTE;
    Ok(numer / denom)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetrospectiveNote {
    pub track_id: u32,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub end_tick: u64,
    pub closed_synthetically: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractionRequest {
    pub window_bars: Option<u64>,
    pub explicit_range: Option<(u64, u64)>,
    pub alignment: BarAlignmentMode,
    pub quantize_grid_ticks: Option<u64>,
    pub channel_filter: Option<BTreeSet<u8>>,
    pub track_filter: Option<BTreeSet<u32>>,
    pub preroll_ticks: u64,
    pub rebase_to_zero: bool,
}

impl Default for ExtractionRequest {
    fn default() -> Self {
        Self {
            window_bars: None,
            explicit_range: None,
            alignment: BarAlignmentMode::SnapFloorToBar,
            quantize_grid_ticks: None,
            channel_filter: None,
            track_filter: None,
            preroll_ticks: 0,
            rebase_to_zero: true,
        }
    }
}

impl ExtractionRequest {
    pub fn validate(&self) -> Result<(), RetrospectiveError> {
        if let Some(bars) = self.window_bars
            && bars == 0
        {
            return Err(RetrospectiveError::InvalidWindowBars);
        }
        if let Some((start, end)) = self.explicit_range
            && start > end
        {
            return Err(RetrospectiveError::WindowOutOfRange { start, end });
        }
        if let Some(grid) = self.quantize_grid_ticks
            && grid == 0
        {
            return Err(RetrospectiveError::InvalidQuantizeGrid);
        }
        if let Some(ref channels) = self.channel_filter {
            if channels.is_empty() {
                return Err(RetrospectiveError::ChannelFilterEmpty);
            }
            for &ch in channels {
                validate_channel(ch)?;
            }
        }
        if let Some(ref tracks) = self.track_filter
            && tracks.is_empty()
        {
            return Err(RetrospectiveError::TrackFilterEmpty);
        }
        if self.preroll_ticks > u64::MAX / 2 {
            return Err(RetrospectiveError::InvalidPrerollTicks);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractionReport {
    pub window: AlignedWindow,
    pub events: Vec<CapturedEvent>,
    pub notes: Vec<RetrospectiveNote>,
    pub hanging_notes_closed: usize,
    pub sustain_events: usize,
    pub dropped_before_window: u64,
    pub total_duration_micros: u128,
    pub channel_event_counts: BTreeMap<u8, usize>,
}

#[derive(Debug, Clone)]
struct PendingNote {
    start_tick: u64,
    velocity: u8,
}

#[derive(Debug, Clone)]
pub struct RetrospectiveRingBuffer {
    config: RetrospectiveConfig,
    events: VecDeque<CapturedEvent>,
    next_sequence: u64,
    dropped_events: u64,
    last_tick: Option<u64>,
    seen_at_last_tick: BTreeSet<(u8, u32, MidiPayload)>,
    channel_counts: BTreeMap<u8, u64>,
}

impl RetrospectiveRingBuffer {
    pub fn new(config: RetrospectiveConfig) -> Result<Self, RetrospectiveError> {
        config.validate()?;
        Ok(Self {
            events: VecDeque::with_capacity(config.capacity_events.min(1024)),
            config,
            next_sequence: 1,
            dropped_events: 0,
            last_tick: None,
            seen_at_last_tick: BTreeSet::new(),
            channel_counts: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &RetrospectiveConfig {
        &self.config
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.config.capacity_events
    }

    pub fn dropped_events(&self) -> u64 {
        self.dropped_events
    }

    pub fn earliest_tick(&self) -> Option<u64> {
        self.events.front().map(|e| e.tick)
    }

    pub fn latest_tick(&self) -> Option<u64> {
        self.events.back().map(|e| e.tick)
    }

    pub fn channel_counts(&self) -> &BTreeMap<u8, u64> {
        &self.channel_counts
    }

    pub fn clear(&mut self) {
        self.events.clear();
        self.last_tick = None;
        self.seen_at_last_tick.clear();
        self.channel_counts.clear();
    }

    pub fn push_event(
        &mut self,
        tick: u64,
        channel: u8,
        track_id: u32,
        payload: MidiPayload,
    ) -> Result<Option<u64>, RetrospectiveError> {
        validate_channel(channel)?;
        payload.validate()?;
        if let Some(previous) = self.last_tick
            && tick < previous
        {
            return Err(RetrospectiveError::NonMonotonicTick {
                previous,
                current: tick,
            });
        }
        if self.last_tick == Some(tick) {
            if self.config.dedup_same_tick_identical
                && self
                    .seen_at_last_tick
                    .contains(&(channel, track_id, payload))
            {
                return Ok(None);
            }
        } else {
            self.seen_at_last_tick.clear();
        }
        if self.events.len() >= self.config.capacity_events {
            match self.config.overflow_policy {
                OverflowPolicy::OverwriteOldest => {
                    if let Some(evicted) = self.events.pop_front() {
                        self.dropped_events = self.dropped_events.saturating_add(1);
                        self.decrement_channel_count(evicted.channel);
                    }
                }
                OverflowPolicy::RejectWhenFull => {
                    return Err(RetrospectiveError::CaptureBufferFull {
                        capacity: self.config.capacity_events,
                    });
                }
            }
        }
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.events.push_back(CapturedEvent {
            sequence: seq,
            tick,
            channel,
            track_id,
            payload,
        });
        self.last_tick = Some(tick);
        if self.config.dedup_same_tick_identical {
            self.seen_at_last_tick.insert((channel, track_id, payload));
        }
        *self.channel_counts.entry(channel).or_insert(0) += 1;
        Ok(Some(seq))
    }

    pub fn prune_before(&mut self, min_tick: u64) -> usize {
        let mut removed = 0usize;
        while let Some(front) = self.events.front() {
            if front.tick < min_tick {
                if let Some(evicted) = self.events.pop_front() {
                    self.dropped_events = self.dropped_events.saturating_add(1);
                    self.decrement_channel_count(evicted.channel);
                    removed += 1;
                }
            } else {
                break;
            }
        }
        if self.events.is_empty() {
            self.last_tick = None;
            self.seen_at_last_tick.clear();
        }
        removed
    }

    fn decrement_channel_count(&mut self, channel: u8) {
        if let Some(count) = self.channel_counts.get_mut(&channel) {
            if *count <= 1 {
                self.channel_counts.remove(&channel);
            } else {
                *count -= 1;
            }
        }
    }

    pub fn extract(
        &self,
        request: &ExtractionRequest,
    ) -> Result<ExtractionReport, RetrospectiveError> {
        request.validate()?;
        let (first_tick, last_tick) = match (self.earliest_tick(), self.latest_tick()) {
            (Some(a), Some(b)) => (a, b),
            _ => return Err(RetrospectiveError::EmptyCapture),
        };
        let ticks_per_bar = self.config.time_signature.ticks_per_bar(self.config.ppq)?;
        let (raw_start, raw_end) = if let Some((s, e)) = request.explicit_range {
            (s.saturating_sub(request.preroll_ticks), e)
        } else if let Some(bars) = request.window_bars {
            let span = bars.saturating_mul(ticks_per_bar);
            let start = last_tick
                .saturating_sub(span)
                .saturating_sub(request.preroll_ticks);
            (start, last_tick)
        } else {
            (first_tick.saturating_sub(request.preroll_ticks), last_tick)
        };
        let window = align_window_to_bars(
            raw_start,
            raw_end,
            self.config.ppq,
            self.config.time_signature,
            request.alignment,
        )?;
        let mut extracted_events = Vec::new();
        let mut channel_event_counts: BTreeMap<u8, usize> = BTreeMap::new();
        let mut sustain_events = 0usize;
        let mut dropped_before_window = self.dropped_events;
        let mut pending: BTreeMap<(u32, u8, u8), VecDeque<PendingNote>> = BTreeMap::new();
        let mut notes = Vec::new();
        let close_tick = window.aligned_end_tick;
        for event in &self.events {
            if event.tick < window.aligned_start_tick {
                dropped_before_window = dropped_before_window.saturating_add(1);
                continue;
            }
            if event.tick > window.aligned_end_tick {
                continue;
            }
            if let Some(ref channels) = request.channel_filter
                && !channels.contains(&event.channel)
            {
                continue;
            }
            if let Some(ref tracks) = request.track_filter
                && !tracks.contains(&event.track_id)
            {
                continue;
            }
            let adjusted_tick = if let Some(grid) = request.quantize_grid_ticks {
                quantize_tick(event.tick, grid)?
            } else {
                event.tick
            };
            let output_tick = if request.rebase_to_zero {
                adjusted_tick.saturating_sub(window.aligned_start_tick)
            } else {
                adjusted_tick
            };
            let mut stored = event.clone();
            stored.tick = output_tick;
            if matches!(event.payload, MidiPayload::SustainPedal { .. }) {
                sustain_events += 1;
            }
            *channel_event_counts.entry(event.channel).or_insert(0) += 1;
            if let MidiPayload::NoteOn { note, velocity } = event.payload
                && velocity > 0
            {
                pending
                    .entry((event.track_id, event.channel, note))
                    .or_default()
                    .push_back(PendingNote {
                        start_tick: adjusted_tick,
                        velocity,
                    });
            } else if let Some(note) = event.payload.is_note_off_equivalent()
                && let Some(queue) = pending.get_mut(&(event.track_id, event.channel, note))
                && let Some(start) = queue.pop_front()
            {
                let end_tick = adjusted_tick.max(start.start_tick.saturating_add(1));
                let base = if request.rebase_to_zero {
                    window.aligned_start_tick
                } else {
                    0
                };
                notes.push(RetrospectiveNote {
                    track_id: event.track_id,
                    channel: event.channel,
                    note,
                    velocity: start.velocity,
                    start_tick: start.start_tick.saturating_sub(base),
                    end_tick: end_tick.saturating_sub(base),
                    closed_synthetically: false,
                });
            }
            extracted_events.push(stored);
        }
        let mut hanging_notes_closed = 0usize;
        if self.config.auto_close_hanging_notes {
            let close_adjusted = if let Some(grid) = request.quantize_grid_ticks {
                quantize_tick(close_tick, grid)?
            } else {
                close_tick
            };
            let base = if request.rebase_to_zero {
                window.aligned_start_tick
            } else {
                0
            };
            for ((track_id, channel, note), queue) in pending {
                for start in queue {
                    let end_tick = close_adjusted.max(start.start_tick.saturating_add(1));
                    notes.push(RetrospectiveNote {
                        track_id,
                        channel,
                        note,
                        velocity: start.velocity,
                        start_tick: start.start_tick.saturating_sub(base),
                        end_tick: end_tick.saturating_sub(base),
                        closed_synthetically: true,
                    });
                    hanging_notes_closed += 1;
                }
            }
        }
        notes.sort_by_key(|n| (n.start_tick, n.track_id, n.channel, n.note));
        let span_ticks = window
            .aligned_end_tick
            .saturating_sub(window.aligned_start_tick);
        let total_duration_micros =
            ticks_to_micros(span_ticks, self.config.ppq, self.config.bpm_milli)?;
        Ok(ExtractionReport {
            window,
            events: extracted_events,
            notes,
            hanging_notes_closed,
            sustain_events,
            dropped_before_window,
            total_duration_micros,
            channel_event_counts,
        })
    }
}

#[cfg(test)]
mod tests;
