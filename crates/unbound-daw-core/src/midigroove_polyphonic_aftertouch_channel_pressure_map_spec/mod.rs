use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIDI_STATUS_POLY_AFTERTOUCH: u8 = 0xA0;
const MIDI_STATUS_CHANNEL_PRESSURE: u8 = 0xD0;
const MIDI_MAX_CHANNEL: u8 = 15;
const MIDI_MAX_DATA: u8 = 127;
const MAX_DEADZONE_THRESHOLD: u8 = 126;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AftertouchError {
    InvalidChannel(u8),
    InvalidNote(u8),
    InvalidPressure(u8),
    InvalidStatusByte(u8),
    InvalidDeadzone(u8),
    InvalidExponent,
    InvalidMinInterval,
    InvalidTimestamp,
    NonMonotonicTimestamp,
    InvalidNormalizedValue,
}

impl fmt::Display for AftertouchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => write!(f, "MIDI 通道超出有效范围 0..=15：{ch}"),
            Self::InvalidNote(note) => write!(f, "MIDI 音高超出有效范围 0..=127：{note}"),
            Self::InvalidPressure(pressure) => {
                write!(f, "压力值超出有效范围 0..=127：{pressure}")
            }
            Self::InvalidStatusByte(status) => {
                write!(f, "不支持的 MIDI 状态字节：0x{status:02X}")
            }
            Self::InvalidDeadzone(threshold) => {
                write!(f, "死区门槛超出有效范围 0..=126：{threshold}")
            }
            Self::InvalidExponent => write!(f, "幂次灵敏度指数必须为有限正数"),
            Self::InvalidMinInterval => write!(f, "最小时间间隔必须为非负有限数值"),
            Self::InvalidTimestamp => write!(f, "事件时间戳必须为非负有限数值"),
            Self::NonMonotonicTimestamp => write!(f, "事件时间戳必须单调不减"),
            Self::InvalidNormalizedValue => write!(f, "归一化压力值必须为有限数值"),
        }
    }
}

impl std::error::Error for AftertouchError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum AggregationStrategy {
    #[default]
    Max,
    Average,
    LastActiveNote,
    HighestPitch,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AftertouchCurveConfig {
    deadzone_threshold: u8,
    sensitivity_exponent: f64,
    min_interval_ms: f64,
    emit_zero_immediately: bool,
}

impl AftertouchCurveConfig {
    pub fn new(
        deadzone_threshold: u8,
        sensitivity_exponent: f64,
        min_interval_ms: f64,
        emit_zero_immediately: bool,
    ) -> Result<Self, AftertouchError> {
        let cfg = Self {
            deadzone_threshold,
            sensitivity_exponent,
            min_interval_ms,
            emit_zero_immediately,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn default_linear() -> Self {
        Self {
            deadzone_threshold: 0,
            sensitivity_exponent: 1.0,
            min_interval_ms: 0.0,
            emit_zero_immediately: true,
        }
    }

    pub fn validate(&self) -> Result<(), AftertouchError> {
        if self.deadzone_threshold > MAX_DEADZONE_THRESHOLD {
            return Err(AftertouchError::InvalidDeadzone(self.deadzone_threshold));
        }
        if !self.sensitivity_exponent.is_finite() || self.sensitivity_exponent <= 0.0 {
            return Err(AftertouchError::InvalidExponent);
        }
        if !self.min_interval_ms.is_finite() || self.min_interval_ms < 0.0 {
            return Err(AftertouchError::InvalidMinInterval);
        }
        Ok(())
    }

    pub fn deadzone_threshold(&self) -> u8 {
        self.deadzone_threshold
    }

    pub fn sensitivity_exponent(&self) -> f64 {
        self.sensitivity_exponent
    }

    pub fn min_interval_ms(&self) -> f64 {
        self.min_interval_ms
    }

    pub fn emit_zero_immediately(&self) -> bool {
        self.emit_zero_immediately
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolyAftertouchEvent {
    pub channel: u8,
    pub note: u8,
    pub pressure: u8,
    pub timestamp_ms: f64,
}

impl PolyAftertouchEvent {
    pub fn new(
        channel: u8,
        note: u8,
        pressure: u8,
        timestamp_ms: f64,
    ) -> Result<Self, AftertouchError> {
        validate_channel(channel)?;
        validate_note(note)?;
        validate_pressure(pressure)?;
        validate_timestamp(timestamp_ms)?;
        Ok(Self {
            channel,
            note,
            pressure,
            timestamp_ms,
        })
    }

    pub fn to_midi_bytes(&self) -> Result<[u8; 3], AftertouchError> {
        validate_channel(self.channel)?;
        validate_note(self.note)?;
        validate_pressure(self.pressure)?;
        Ok([
            MIDI_STATUS_POLY_AFTERTOUCH | self.channel,
            self.note,
            self.pressure,
        ])
    }

    pub fn from_midi_bytes(bytes: [u8; 3], timestamp_ms: f64) -> Result<Self, AftertouchError> {
        let status = bytes[0];
        if (status & 0xF0) != MIDI_STATUS_POLY_AFTERTOUCH {
            return Err(AftertouchError::InvalidStatusByte(status));
        }
        let channel = status & 0x0F;
        Self::new(channel, bytes[1], bytes[2], timestamp_ms)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelPressureEvent {
    pub channel: u8,
    pub pressure: u8,
    pub timestamp_ms: f64,
}

impl ChannelPressureEvent {
    pub fn new(channel: u8, pressure: u8, timestamp_ms: f64) -> Result<Self, AftertouchError> {
        validate_channel(channel)?;
        validate_pressure(pressure)?;
        validate_timestamp(timestamp_ms)?;
        Ok(Self {
            channel,
            pressure,
            timestamp_ms,
        })
    }

    pub fn to_midi_bytes(&self) -> Result<[u8; 2], AftertouchError> {
        validate_channel(self.channel)?;
        validate_pressure(self.pressure)?;
        Ok([MIDI_STATUS_CHANNEL_PRESSURE | self.channel, self.pressure])
    }

    pub fn from_midi_bytes(bytes: [u8; 2], timestamp_ms: f64) -> Result<Self, AftertouchError> {
        let status = bytes[0];
        if (status & 0xF0) != MIDI_STATUS_CHANNEL_PRESSURE {
            return Err(AftertouchError::InvalidStatusByte(status));
        }
        let channel = status & 0x0F;
        Self::new(channel, bytes[1], timestamp_ms)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SparseThrottleFilter {
    min_interval_ms: f64,
    emit_zero_immediately: bool,
    last_emitted: BTreeMap<(u8, Option<u8>), (f64, u8)>,
}

impl SparseThrottleFilter {
    pub fn new(min_interval_ms: f64, emit_zero_immediately: bool) -> Result<Self, AftertouchError> {
        if !min_interval_ms.is_finite() || min_interval_ms < 0.0 {
            return Err(AftertouchError::InvalidMinInterval);
        }
        Ok(Self {
            min_interval_ms,
            emit_zero_immediately,
            last_emitted: BTreeMap::new(),
        })
    }

    pub fn should_emit(
        &mut self,
        channel: u8,
        note: Option<u8>,
        pressure: u8,
        timestamp_ms: f64,
    ) -> Result<bool, AftertouchError> {
        validate_channel(channel)?;
        if let Some(n) = note {
            validate_note(n)?;
        }
        validate_pressure(pressure)?;
        validate_timestamp(timestamp_ms)?;

        let key = (channel, note);
        if let Some(&(last_ts, last_pressure)) = self.last_emitted.get(&key) {
            if timestamp_ms < last_ts {
                return Err(AftertouchError::NonMonotonicTimestamp);
            }
            if pressure == 0 && last_pressure == 0 {
                return Ok(false);
            }
            let elapsed = timestamp_ms - last_ts;
            let bypass_for_zero = self.emit_zero_immediately && pressure == 0;
            if elapsed < self.min_interval_ms && !bypass_for_zero {
                return Ok(false);
            }
        }
        self.last_emitted.insert(key, (timestamp_ms, pressure));
        Ok(true)
    }

    pub fn reset_channel(&mut self, channel: u8) -> Result<(), AftertouchError> {
        validate_channel(channel)?;
        self.last_emitted.retain(|&(ch, _), _| ch != channel);
        Ok(())
    }

    pub fn reset_all(&mut self) {
        self.last_emitted.clear();
    }
}

#[derive(Debug, Clone)]
pub struct AftertouchMapper {
    strategy: AggregationStrategy,
    curve: AftertouchCurveConfig,
    active_notes: BTreeMap<u8, BTreeMap<u8, u8>>,
    last_active_note: BTreeMap<u8, u8>,
    last_timestamp_ms: BTreeMap<u8, f64>,
    poly_to_channel_filter: SparseThrottleFilter,
    channel_to_poly_filter: SparseThrottleFilter,
}

impl AftertouchMapper {
    pub fn new(
        strategy: AggregationStrategy,
        curve: AftertouchCurveConfig,
    ) -> Result<Self, AftertouchError> {
        curve.validate()?;
        let poly_to_channel_filter =
            SparseThrottleFilter::new(curve.min_interval_ms(), curve.emit_zero_immediately())?;
        let channel_to_poly_filter =
            SparseThrottleFilter::new(curve.min_interval_ms(), curve.emit_zero_immediately())?;
        Ok(Self {
            strategy,
            curve,
            active_notes: BTreeMap::new(),
            last_active_note: BTreeMap::new(),
            last_timestamp_ms: BTreeMap::new(),
            poly_to_channel_filter,
            channel_to_poly_filter,
        })
    }

    pub fn strategy(&self) -> AggregationStrategy {
        self.strategy
    }

    pub fn set_strategy(&mut self, strategy: AggregationStrategy) {
        self.strategy = strategy;
    }

    pub fn curve(&self) -> AftertouchCurveConfig {
        self.curve
    }

    pub fn set_curve(&mut self, curve: AftertouchCurveConfig) -> Result<(), AftertouchError> {
        curve.validate()?;
        self.curve = curve;
        self.poly_to_channel_filter =
            SparseThrottleFilter::new(curve.min_interval_ms(), curve.emit_zero_immediately())?;
        self.channel_to_poly_filter =
            SparseThrottleFilter::new(curve.min_interval_ms(), curve.emit_zero_immediately())?;
        Ok(())
    }

    pub fn note_on(
        &mut self,
        channel: u8,
        note: u8,
        initial_pressure: u8,
        timestamp_ms: f64,
    ) -> Result<(), AftertouchError> {
        validate_channel(channel)?;
        validate_note(note)?;
        validate_pressure(initial_pressure)?;
        self.record_timestamp(channel, timestamp_ms)?;

        let mapped = apply_deadzone_and_curve(initial_pressure, self.curve)?;
        self.active_notes
            .entry(channel)
            .or_default()
            .insert(note, mapped);
        self.last_active_note.insert(channel, note);
        Ok(())
    }

    pub fn note_off(
        &mut self,
        channel: u8,
        note: u8,
        timestamp_ms: f64,
    ) -> Result<Option<ChannelPressureEvent>, AftertouchError> {
        validate_channel(channel)?;
        validate_note(note)?;
        self.record_timestamp(channel, timestamp_ms)?;

        if let Some(notes) = self.active_notes.get_mut(&channel) {
            notes.remove(&note);
            if self.last_active_note.get(&channel).copied() == Some(note) {
                if let Some((&fallback_note, _)) = notes.iter().next_back() {
                    self.last_active_note.insert(channel, fallback_note);
                } else {
                    self.last_active_note.remove(&channel);
                }
            }
            if notes.is_empty() {
                self.active_notes.remove(&channel);
            }
        }

        let aggregated = self.aggregate_channel(channel)?;
        let should_emit =
            self.poly_to_channel_filter
                .should_emit(channel, None, aggregated, timestamp_ms)?;
        if should_emit {
            Ok(Some(ChannelPressureEvent::new(
                channel,
                aggregated,
                timestamp_ms,
            )?))
        } else {
            Ok(None)
        }
    }

    pub fn active_note_set(&self, channel: u8) -> Result<BTreeSet<u8>, AftertouchError> {
        validate_channel(channel)?;
        let mut set = BTreeSet::new();
        if let Some(notes) = self.active_notes.get(&channel) {
            for &note in notes.keys() {
                set.insert(note);
            }
        }
        Ok(set)
    }

    pub fn process_poly_to_channel(
        &mut self,
        event: PolyAftertouchEvent,
    ) -> Result<Option<ChannelPressureEvent>, AftertouchError> {
        validate_channel(event.channel)?;
        validate_note(event.note)?;
        validate_pressure(event.pressure)?;
        self.record_timestamp(event.channel, event.timestamp_ms)?;

        let mapped = apply_deadzone_and_curve(event.pressure, self.curve)?;
        self.active_notes
            .entry(event.channel)
            .or_default()
            .insert(event.note, mapped);
        self.last_active_note.insert(event.channel, event.note);

        let aggregated = self.aggregate_channel(event.channel)?;
        let should_emit = self.poly_to_channel_filter.should_emit(
            event.channel,
            None,
            aggregated,
            event.timestamp_ms,
        )?;
        if should_emit {
            Ok(Some(ChannelPressureEvent::new(
                event.channel,
                aggregated,
                event.timestamp_ms,
            )?))
        } else {
            Ok(None)
        }
    }

    pub fn process_channel_to_poly(
        &mut self,
        event: ChannelPressureEvent,
    ) -> Result<Vec<PolyAftertouchEvent>, AftertouchError> {
        validate_channel(event.channel)?;
        validate_pressure(event.pressure)?;
        self.record_timestamp(event.channel, event.timestamp_ms)?;

        let mapped = apply_deadzone_and_curve(event.pressure, self.curve)?;
        let target_notes: Vec<u8> = match self.active_notes.get_mut(&event.channel) {
            Some(notes) => {
                let mut list = Vec::with_capacity(notes.len());
                for (&note, stored_pressure) in notes.iter_mut() {
                    *stored_pressure = mapped;
                    list.push(note);
                }
                list
            }
            None => return Ok(Vec::new()),
        };

        let mut out = Vec::new();
        for note in target_notes {
            let should_emit = self.channel_to_poly_filter.should_emit(
                event.channel,
                Some(note),
                mapped,
                event.timestamp_ms,
            )?;
            if should_emit {
                out.push(PolyAftertouchEvent::new(
                    event.channel,
                    note,
                    mapped,
                    event.timestamp_ms,
                )?);
            }
        }
        Ok(out)
    }

    pub fn aggregate_channel(&self, channel: u8) -> Result<u8, AftertouchError> {
        validate_channel(channel)?;
        let notes = match self.active_notes.get(&channel) {
            Some(map) if !map.is_empty() => map,
            _ => return Ok(0),
        };

        match self.strategy {
            AggregationStrategy::Max => Ok(match notes.values().copied().max() {
                Some(v) => v,
                None => 0,
            }),
            AggregationStrategy::Average => {
                let mut sum: u64 = 0;
                let mut count: u64 = 0;
                for &p in notes.values() {
                    sum += u64::from(p);
                    count += 1;
                }
                Ok(((sum + (count / 2)) / count) as u8)
            }
            AggregationStrategy::LastActiveNote => {
                if let Some(&last_note) = self.last_active_note.get(&channel)
                    && let Some(&pressure) = notes.get(&last_note)
                {
                    return Ok(pressure);
                }
                match notes.iter().next_back() {
                    Some((_, &pressure)) => Ok(pressure),
                    None => Ok(0),
                }
            }
            AggregationStrategy::HighestPitch => match notes.iter().next_back() {
                Some((_, &pressure)) => Ok(pressure),
                None => Ok(0),
            },
        }
    }

    pub fn reset_channel(&mut self, channel: u8) -> Result<(), AftertouchError> {
        validate_channel(channel)?;
        self.active_notes.remove(&channel);
        self.last_active_note.remove(&channel);
        self.last_timestamp_ms.remove(&channel);
        self.poly_to_channel_filter.reset_channel(channel)?;
        self.channel_to_poly_filter.reset_channel(channel)?;
        Ok(())
    }

    pub fn reset_all(&mut self) {
        self.active_notes.clear();
        self.last_active_note.clear();
        self.last_timestamp_ms.clear();
        self.poly_to_channel_filter.reset_all();
        self.channel_to_poly_filter.reset_all();
    }

    fn record_timestamp(&mut self, channel: u8, timestamp_ms: f64) -> Result<(), AftertouchError> {
        validate_timestamp(timestamp_ms)?;
        if let Some(&prev) = self.last_timestamp_ms.get(&channel)
            && timestamp_ms < prev
        {
            return Err(AftertouchError::NonMonotonicTimestamp);
        }
        self.last_timestamp_ms.insert(channel, timestamp_ms);
        Ok(())
    }
}

pub fn apply_deadzone_and_curve(
    pressure: u8,
    curve: AftertouchCurveConfig,
) -> Result<u8, AftertouchError> {
    validate_pressure(pressure)?;
    curve.validate()?;
    if pressure <= curve.deadzone_threshold() {
        return Ok(0);
    }
    let span = f64::from(MIDI_MAX_DATA - curve.deadzone_threshold());
    let x = f64::from(pressure - curve.deadzone_threshold()) / span;
    let y = x.powf(curve.sensitivity_exponent()).clamp(0.0, 1.0);
    denormalize_pressure(y)
}

pub fn normalize_pressure(pressure: u8) -> Result<f64, AftertouchError> {
    validate_pressure(pressure)?;
    Ok(f64::from(pressure) / f64::from(MIDI_MAX_DATA))
}

pub fn denormalize_pressure(value: f64) -> Result<u8, AftertouchError> {
    if !value.is_finite() {
        return Err(AftertouchError::InvalidNormalizedValue);
    }
    let clamped = value.clamp(0.0, 1.0);
    Ok((clamped * f64::from(MIDI_MAX_DATA)).round() as u8)
}

fn validate_channel(channel: u8) -> Result<(), AftertouchError> {
    if channel > MIDI_MAX_CHANNEL {
        return Err(AftertouchError::InvalidChannel(channel));
    }
    Ok(())
}

fn validate_note(note: u8) -> Result<(), AftertouchError> {
    if note > MIDI_MAX_DATA {
        return Err(AftertouchError::InvalidNote(note));
    }
    Ok(())
}

fn validate_pressure(pressure: u8) -> Result<(), AftertouchError> {
    if pressure > MIDI_MAX_DATA {
        return Err(AftertouchError::InvalidPressure(pressure));
    }
    Ok(())
}

fn validate_timestamp(timestamp_ms: f64) -> Result<(), AftertouchError> {
    if !timestamp_ms.is_finite() || timestamp_ms < 0.0 {
        return Err(AftertouchError::InvalidTimestamp);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
