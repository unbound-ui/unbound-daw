use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum PressureCurveSpecError {
    InvalidChannel { channel: u8 },
    InvalidNote { note: u8 },
    InvalidPressure { pressure: u8 },
    InvalidDeadzoneRange { low: u8, high: u8 },
    InvalidCurveGamma { gamma: f64 },
    InvalidLogCurvature { curvature: f64 },
    InvalidSCurveSteepness { steepness: f64 },
    InvalidQuantizeSteps { steps: u8 },
    InvalidHysteresisDelta { delta: u8 },
    InvalidDebounceMs { debounce_ms: u64 },
    InvalidThrottleIntervalMs { interval_ms: u64 },
    InvalidTimestampRegression { previous_ms: u64, current_ms: u64 },
    InactiveNote { note: u8 },
}

impl fmt::Display for PressureCurveSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道编号 {} 超出合法范围 0..=15", channel)
            }
            Self::InvalidNote { note } => {
                write!(f, "MIDI 音符编号 {} 超出合法范围 0..=127", note)
            }
            Self::InvalidPressure { pressure } => {
                write!(f, "压力值 {} 超出合法范围 0..=127", pressure)
            }
            Self::InvalidDeadzoneRange { low, high } => {
                write!(
                    f,
                    "死区阈值范围无效：下限 {} 不能大于上限 {}（合法范围 0..=127）",
                    low, high
                )
            }
            Self::InvalidCurveGamma { gamma } => {
                write!(
                    f,
                    "响应曲线伽马参数 {} 无效，必须为有限正数且在 0.1..=8.0 范围内",
                    gamma
                )
            }
            Self::InvalidLogCurvature { curvature } => {
                write!(
                    f,
                    "对数曲线曲率参数 {} 无效，必须为有限正数且在 0.1..=16.0 范围内",
                    curvature
                )
            }
            Self::InvalidSCurveSteepness { steepness } => {
                write!(
                    f,
                    "S 型曲线陡峭度 {} 无效，必须为有限数且在 0.0..=1.0 范围内",
                    steepness
                )
            }
            Self::InvalidQuantizeSteps { steps } => {
                write!(f, "阶梯量化档位 {} 无效，必须为 2..=128", steps)
            }
            Self::InvalidHysteresisDelta { delta } => {
                write!(f, "滞回幅度 {} 无效，必须小于等于 63", delta)
            }
            Self::InvalidDebounceMs { debounce_ms } => {
                write!(f, "防抖时间 {} 毫秒无效，不能超过 10000 毫秒", debounce_ms)
            }
            Self::InvalidThrottleIntervalMs { interval_ms } => {
                write!(f, "节流间隔 {} 毫秒无效，不能超过 10000 毫秒", interval_ms)
            }
            Self::InvalidTimestampRegression {
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "事件时间戳发生回退：上次 {} 毫秒，当前 {} 毫秒",
                    previous_ms, current_ms
                )
            }
            Self::InactiveNote { note } => {
                write!(f, "尝试释放未激活的音符编号 {}", note)
            }
        }
    }
}

impl Error for PressureCurveSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PressureCurveKind {
    Linear,
    Power { gamma: f64 },
    LogarithmicSoft { curvature: f64 },
    SCurve { steepness: f64 },
    Stepped { steps: u8 },
}

impl Default for PressureCurveKind {
    fn default() -> Self {
        Self::Linear
    }
}

impl PressureCurveKind {
    pub fn validate(&self) -> Result<(), PressureCurveSpecError> {
        match *self {
            Self::Linear => Ok(()),
            Self::Power { gamma } => {
                if !gamma.is_finite() || !(0.1..=8.0).contains(&gamma) {
                    return Err(PressureCurveSpecError::InvalidCurveGamma { gamma });
                }
                Ok(())
            }
            Self::LogarithmicSoft { curvature } => {
                if !curvature.is_finite() || !(0.1..=16.0).contains(&curvature) {
                    return Err(PressureCurveSpecError::InvalidLogCurvature { curvature });
                }
                Ok(())
            }
            Self::SCurve { steepness } => {
                if !steepness.is_finite() || !(0.0..=1.0).contains(&steepness) {
                    return Err(PressureCurveSpecError::InvalidSCurveSteepness { steepness });
                }
                Ok(())
            }
            Self::Stepped { steps } => {
                if !(2..=128).contains(&steps) {
                    return Err(PressureCurveSpecError::InvalidQuantizeSteps { steps });
                }
                Ok(())
            }
        }
    }

    pub fn apply_normalized(&self, x: f64) -> f64 {
        let clamped = x.clamp(0.0, 1.0);
        match *self {
            Self::Linear => clamped,
            Self::Power { gamma } => clamped.powf(gamma).clamp(0.0, 1.0),
            Self::LogarithmicSoft { curvature } => {
                let denom = (1.0 + curvature).ln();
                if denom <= 0.0 {
                    clamped
                } else {
                    ((1.0 + curvature * clamped).ln() / denom).clamp(0.0, 1.0)
                }
            }
            Self::SCurve { steepness } => {
                let smooth = clamped * clamped * (3.0 - 2.0 * clamped);
                (clamped * (1.0 - steepness) + smooth * steepness).clamp(0.0, 1.0)
            }
            Self::Stepped { steps } => {
                let levels = f64::from(steps.saturating_sub(1));
                if levels <= 0.0 {
                    clamped
                } else {
                    ((clamped * levels).round() / levels).clamp(0.0, 1.0)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeadzoneConfig {
    pub low_threshold: u8,
    pub high_ceiling: u8,
    pub clamp_to_zero: bool,
    pub rescale_active_range: bool,
}

impl Default for DeadzoneConfig {
    fn default() -> Self {
        Self {
            low_threshold: 0,
            high_ceiling: 127,
            clamp_to_zero: true,
            rescale_active_range: true,
        }
    }
}

impl DeadzoneConfig {
    pub fn validate(&self) -> Result<(), PressureCurveSpecError> {
        if self.low_threshold > 127 || self.high_ceiling > 127 {
            return Err(PressureCurveSpecError::InvalidPressure {
                pressure: self.low_threshold.max(self.high_ceiling),
            });
        }
        if self.low_threshold > self.high_ceiling {
            return Err(PressureCurveSpecError::InvalidDeadzoneRange {
                low: self.low_threshold,
                high: self.high_ceiling,
            });
        }
        Ok(())
    }

    pub fn normalize(&self, raw_pressure: u8) -> f64 {
        if raw_pressure <= self.low_threshold {
            if self.clamp_to_zero {
                return 0.0;
            }
            return f64::from(raw_pressure) / 127.0;
        }
        if raw_pressure >= self.high_ceiling {
            return 1.0;
        }
        if self.rescale_active_range {
            let span = self.high_ceiling.saturating_sub(self.low_threshold);
            if span == 0 {
                return 1.0;
            }
            f64::from(raw_pressure.saturating_sub(self.low_threshold)) / f64::from(span)
        } else {
            f64::from(raw_pressure) / 127.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HysteresisConfig {
    pub delta_threshold: u8,
    pub debounce_ms: u64,
    pub bypass_on_zero_release: bool,
    pub bypass_on_full_scale: bool,
}

impl Default for HysteresisConfig {
    fn default() -> Self {
        Self {
            delta_threshold: 2,
            debounce_ms: 8,
            bypass_on_zero_release: true,
            bypass_on_full_scale: true,
        }
    }
}

impl HysteresisConfig {
    pub fn validate(&self) -> Result<(), PressureCurveSpecError> {
        if self.delta_threshold > 63 {
            return Err(PressureCurveSpecError::InvalidHysteresisDelta {
                delta: self.delta_threshold,
            });
        }
        if self.debounce_ms > 10_000 {
            return Err(PressureCurveSpecError::InvalidDebounceMs {
                debounce_ms: self.debounce_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelPressureFallbackMode {
    Max,
    Latest,
    HighestNote,
    Average,
}

impl Default for ChannelPressureFallbackMode {
    fn default() -> Self {
        Self::Max
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThrottleConfig {
    pub min_interval_ms: u64,
    pub emit_immediately_on_zero: bool,
    pub emit_immediately_on_peak: bool,
    pub max_events_per_second: u32,
}

impl Default for ThrottleConfig {
    fn default() -> Self {
        Self {
            min_interval_ms: 0,
            emit_immediately_on_zero: true,
            emit_immediately_on_peak: true,
            max_events_per_second: 0,
        }
    }
}

impl ThrottleConfig {
    pub fn validate(&self) -> Result<(), PressureCurveSpecError> {
        if self.min_interval_ms > 10_000 {
            return Err(PressureCurveSpecError::InvalidThrottleIntervalMs {
                interval_ms: self.min_interval_ms,
            });
        }
        Ok(())
    }

    pub fn effective_interval_ms(&self) -> u64 {
        if self.max_events_per_second == 0 {
            self.min_interval_ms
        } else {
            let rate_interval = 1000_u64.div_ceil(u64::from(self.max_events_per_second));
            self.min_interval_ms.max(rate_interval)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolyAftertouchSpec {
    pub channel: u8,
    pub deadzone: DeadzoneConfig,
    pub curve: PressureCurveKind,
    pub hysteresis: HysteresisConfig,
    pub fallback_mode: ChannelPressureFallbackMode,
    pub throttle: ThrottleConfig,
}

impl Default for PolyAftertouchSpec {
    fn default() -> Self {
        Self {
            channel: 0,
            deadzone: DeadzoneConfig::default(),
            curve: PressureCurveKind::default(),
            hysteresis: HysteresisConfig::default(),
            fallback_mode: ChannelPressureFallbackMode::default(),
            throttle: ThrottleConfig::default(),
        }
    }
}

impl PolyAftertouchSpec {
    pub fn validate(&self) -> Result<(), PressureCurveSpecError> {
        if self.channel > 15 {
            return Err(PressureCurveSpecError::InvalidChannel {
                channel: self.channel,
            });
        }
        self.deadzone.validate()?;
        self.curve.validate()?;
        self.hysteresis.validate()?;
        self.throttle.validate()?;
        Ok(())
    }

    pub fn shape_pressure(&self, raw_pressure: u8) -> Result<u8, PressureCurveSpecError> {
        if raw_pressure > 127 {
            return Err(PressureCurveSpecError::InvalidPressure {
                pressure: raw_pressure,
            });
        }
        self.validate()?;
        if raw_pressure <= self.deadzone.low_threshold && self.deadzone.clamp_to_zero {
            return Ok(0);
        }
        let normalized = self.deadzone.normalize(raw_pressure);
        let curved = self.curve.apply_normalized(normalized);
        let scaled = (curved * 127.0).round().clamp(0.0, 127.0);
        Ok(scaled as u8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolyAftertouchInput {
    pub timestamp_ms: u64,
    pub channel: u8,
    pub note: u8,
    pub raw_pressure: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolyAftertouchShapedEvent {
    pub timestamp_ms: u64,
    pub channel: u8,
    pub note: u8,
    pub raw_pressure: u8,
    pub shaped_pressure: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelPressureEvent {
    pub timestamp_ms: u64,
    pub channel: u8,
    pub pressure: u8,
    pub source_note: Option<u8>,
    pub fallback_mode: ChannelPressureFallbackMode,
    pub active_note_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuppressionReason {
    WrongChannel,
    DeadzoneZero,
    HysteresisDelta,
    DebounceWindow,
    UnchangedShapedValue,
    ThrottleWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessingOutcome {
    pub poly_event: Option<PolyAftertouchShapedEvent>,
    pub channel_pressure_event: Option<ChannelPressureEvent>,
    pub suppression_reason: Option<SuppressionReason>,
    pub active_note_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveNoteState {
    pub note: u8,
    pub raw_pressure: u8,
    pub shaped_pressure: u8,
    pub last_emitted_pressure: u8,
    pub last_emitted_ms: u64,
    pub sequence: u64,
    pub update_count: u64,
    pub suppressed_count: u64,
    pub peak_shaped_pressure: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PressureProcessingStats {
    pub total_received: u64,
    pub wrong_channel_ignored: u64,
    pub deadzone_suppressed: u64,
    pub hysteresis_suppressed: u64,
    pub debounce_suppressed: u64,
    pub unchanged_suppressed: u64,
    pub throttle_suppressed: u64,
    pub poly_events_emitted: u64,
    pub channel_pressure_events_emitted: u64,
    pub peak_raw_pressure: u8,
    pub peak_shaped_pressure: u8,
    pub peak_channel_pressure: u8,
    pub max_active_notes: usize,
    pub per_note_emitted: BTreeMap<u8, u64>,
    pub per_note_suppressed: BTreeMap<u8, u64>,
}

impl PressureProcessingStats {
    pub fn total_suppressed(&self) -> u64 {
        self.wrong_channel_ignored
            .saturating_add(self.deadzone_suppressed)
            .saturating_add(self.hysteresis_suppressed)
            .saturating_add(self.debounce_suppressed)
            .saturating_add(self.unchanged_suppressed)
            .saturating_add(self.throttle_suppressed)
    }

    pub fn suppression_ratio(&self) -> f64 {
        if self.total_received == 0 {
            0.0
        } else {
            self.total_suppressed() as f64 / self.total_received as f64
        }
    }

    pub fn channel_reduction_ratio(&self) -> f64 {
        if self.total_received == 0 {
            0.0
        } else {
            let emitted = self
                .channel_pressure_events_emitted
                .min(self.total_received);
            1.0 - (emitted as f64 / self.total_received as f64)
        }
    }
}

#[derive(Debug, Clone)]
pub struct PolyAftertouchProcessor {
    spec: PolyAftertouchSpec,
    active_notes: BTreeMap<u8, ActiveNoteState>,
    last_timestamp_ms: Option<u64>,
    last_channel_pressure: Option<u8>,
    last_channel_emit_ms: Option<u64>,
    sequence_counter: u64,
    stats: PressureProcessingStats,
}

impl PolyAftertouchProcessor {
    pub fn new(spec: PolyAftertouchSpec) -> Result<Self, PressureCurveSpecError> {
        spec.validate()?;
        Ok(Self {
            spec,
            active_notes: BTreeMap::new(),
            last_timestamp_ms: None,
            last_channel_pressure: None,
            last_channel_emit_ms: None,
            sequence_counter: 0,
            stats: PressureProcessingStats::default(),
        })
    }

    pub fn spec(&self) -> &PolyAftertouchSpec {
        &self.spec
    }

    pub fn stats(&self) -> &PressureProcessingStats {
        &self.stats
    }

    pub fn active_notes(&self) -> &BTreeMap<u8, ActiveNoteState> {
        &self.active_notes
    }

    pub fn active_note_set(&self) -> BTreeSet<u8> {
        self.active_notes.keys().copied().collect()
    }

    pub fn reset(&mut self) {
        self.active_notes.clear();
        self.last_timestamp_ms = None;
        self.last_channel_pressure = None;
        self.last_channel_emit_ms = None;
        self.sequence_counter = 0;
        self.stats = PressureProcessingStats::default();
    }

    pub fn shape_pressure_value(&self, raw_pressure: u8) -> Result<u8, PressureCurveSpecError> {
        self.spec.shape_pressure(raw_pressure)
    }

    pub fn evaluate_curve_table(&self) -> Result<[u8; 128], PressureCurveSpecError> {
        let mut table = [0_u8; 128];
        for (idx, slot) in table.iter_mut().enumerate() {
            *slot = self.spec.shape_pressure(idx as u8)?;
        }
        Ok(table)
    }

    pub fn aggregate_channel_pressure(&self) -> (u8, Option<u8>) {
        if self.active_notes.is_empty() {
            return (0, None);
        }
        match self.spec.fallback_mode {
            ChannelPressureFallbackMode::Max => {
                let mut best_pressure = 0_u8;
                let mut best_note = None;
                let mut best_seq = 0_u64;
                for state in self.active_notes.values() {
                    if best_note.is_none()
                        || state.shaped_pressure > best_pressure
                        || (state.shaped_pressure == best_pressure && state.sequence > best_seq)
                    {
                        best_pressure = state.shaped_pressure;
                        best_note = Some(state.note);
                        best_seq = state.sequence;
                    }
                }
                (best_pressure, best_note)
            }
            ChannelPressureFallbackMode::Latest => {
                let mut best_pressure = 0_u8;
                let mut best_note = None;
                let mut best_seq = 0_u64;
                for state in self.active_notes.values() {
                    if best_note.is_none() || state.sequence > best_seq {
                        best_pressure = state.shaped_pressure;
                        best_note = Some(state.note);
                        best_seq = state.sequence;
                    }
                }
                (best_pressure, best_note)
            }
            ChannelPressureFallbackMode::HighestNote => {
                if let Some((note, state)) = self.active_notes.iter().next_back() {
                    (state.shaped_pressure, Some(*note))
                } else {
                    (0, None)
                }
            }
            ChannelPressureFallbackMode::Average => {
                let count = self.active_notes.len() as u64;
                let sum: u64 = self
                    .active_notes
                    .values()
                    .map(|state| u64::from(state.shaped_pressure))
                    .sum();
                let avg = ((sum + count / 2) / count).min(127) as u8;
                let source_note = self
                    .active_notes
                    .values()
                    .max_by_key(|state| state.sequence)
                    .map(|state| state.note);
                (avg, source_note)
            }
        }
    }

    pub fn process_event(
        &mut self,
        input: PolyAftertouchInput,
    ) -> Result<ProcessingOutcome, PressureCurveSpecError> {
        if input.channel > 15 {
            return Err(PressureCurveSpecError::InvalidChannel {
                channel: input.channel,
            });
        }
        if input.note > 127 {
            return Err(PressureCurveSpecError::InvalidNote { note: input.note });
        }
        if input.raw_pressure > 127 {
            return Err(PressureCurveSpecError::InvalidPressure {
                pressure: input.raw_pressure,
            });
        }
        if let Some(previous_ms) = self.last_timestamp_ms
            && input.timestamp_ms < previous_ms
        {
            return Err(PressureCurveSpecError::InvalidTimestampRegression {
                previous_ms,
                current_ms: input.timestamp_ms,
            });
        }
        self.last_timestamp_ms = Some(input.timestamp_ms);
        self.stats.total_received = self.stats.total_received.saturating_add(1);
        if input.channel != self.spec.channel {
            self.stats.wrong_channel_ignored = self.stats.wrong_channel_ignored.saturating_add(1);
            return Ok(ProcessingOutcome {
                poly_event: None,
                channel_pressure_event: None,
                suppression_reason: Some(SuppressionReason::WrongChannel),
                active_note_count: self.active_notes.len(),
            });
        }

        if input.raw_pressure > self.stats.peak_raw_pressure {
            self.stats.peak_raw_pressure = input.raw_pressure;
        }
        let shaped = self.spec.shape_pressure(input.raw_pressure)?;
        if shaped > self.stats.peak_shaped_pressure {
            self.stats.peak_shaped_pressure = shaped;
        }

        let existing = self.active_notes.get(&input.note).copied();
        if shaped == 0 {
            if existing.is_none() {
                self.stats.deadzone_suppressed = self.stats.deadzone_suppressed.saturating_add(1);
                *self
                    .stats
                    .per_note_suppressed
                    .entry(input.note)
                    .or_insert(0) += 1;
                return Ok(ProcessingOutcome {
                    poly_event: None,
                    channel_pressure_event: None,
                    suppression_reason: Some(SuppressionReason::DeadzoneZero),
                    active_note_count: self.active_notes.len(),
                });
            }
            self.active_notes.remove(&input.note);
            let poly_event = Some(PolyAftertouchShapedEvent {
                timestamp_ms: input.timestamp_ms,
                channel: input.channel,
                note: input.note,
                raw_pressure: input.raw_pressure,
                shaped_pressure: 0,
            });
            self.stats.poly_events_emitted = self.stats.poly_events_emitted.saturating_add(1);
            *self.stats.per_note_emitted.entry(input.note).or_insert(0) += 1;
            let channel_pressure_event = self.maybe_emit_channel_pressure(input.timestamp_ms, true);
            return Ok(ProcessingOutcome {
                poly_event,
                channel_pressure_event,
                suppression_reason: None,
                active_note_count: self.active_notes.len(),
            });
        }

        if let Some(mut state) = existing {
            let delta = shaped.abs_diff(state.last_emitted_pressure);
            let elapsed = input.timestamp_ms.saturating_sub(state.last_emitted_ms);
            let bypass_full = self.spec.hysteresis.bypass_on_full_scale && shaped == 127;
            if shaped == state.last_emitted_pressure {
                state.suppressed_count = state.suppressed_count.saturating_add(1);
                self.active_notes.insert(input.note, state);
                self.stats.unchanged_suppressed = self.stats.unchanged_suppressed.saturating_add(1);
                *self
                    .stats
                    .per_note_suppressed
                    .entry(input.note)
                    .or_insert(0) += 1;
                return Ok(ProcessingOutcome {
                    poly_event: None,
                    channel_pressure_event: None,
                    suppression_reason: Some(SuppressionReason::UnchangedShapedValue),
                    active_note_count: self.active_notes.len(),
                });
            }
            if !bypass_full && delta < self.spec.hysteresis.delta_threshold {
                state.suppressed_count = state.suppressed_count.saturating_add(1);
                self.active_notes.insert(input.note, state);
                self.stats.hysteresis_suppressed =
                    self.stats.hysteresis_suppressed.saturating_add(1);
                *self
                    .stats
                    .per_note_suppressed
                    .entry(input.note)
                    .or_insert(0) += 1;
                return Ok(ProcessingOutcome {
                    poly_event: None,
                    channel_pressure_event: None,
                    suppression_reason: Some(SuppressionReason::HysteresisDelta),
                    active_note_count: self.active_notes.len(),
                });
            }
            if !bypass_full && elapsed < self.spec.hysteresis.debounce_ms {
                state.suppressed_count = state.suppressed_count.saturating_add(1);
                self.active_notes.insert(input.note, state);
                self.stats.debounce_suppressed = self.stats.debounce_suppressed.saturating_add(1);
                *self
                    .stats
                    .per_note_suppressed
                    .entry(input.note)
                    .or_insert(0) += 1;
                return Ok(ProcessingOutcome {
                    poly_event: None,
                    channel_pressure_event: None,
                    suppression_reason: Some(SuppressionReason::DebounceWindow),
                    active_note_count: self.active_notes.len(),
                });
            }

            self.sequence_counter = self.sequence_counter.saturating_add(1);
            state.raw_pressure = input.raw_pressure;
            state.shaped_pressure = shaped;
            state.last_emitted_pressure = shaped;
            state.last_emitted_ms = input.timestamp_ms;
            state.sequence = self.sequence_counter;
            state.update_count = state.update_count.saturating_add(1);
            if shaped > state.peak_shaped_pressure {
                state.peak_shaped_pressure = shaped;
            }
            self.active_notes.insert(input.note, state);
        } else {
            self.sequence_counter = self.sequence_counter.saturating_add(1);
            let state = ActiveNoteState {
                note: input.note,
                raw_pressure: input.raw_pressure,
                shaped_pressure: shaped,
                last_emitted_pressure: shaped,
                last_emitted_ms: input.timestamp_ms,
                sequence: self.sequence_counter,
                update_count: 1,
                suppressed_count: 0,
                peak_shaped_pressure: shaped,
            };
            self.active_notes.insert(input.note, state);
            if self.active_notes.len() > self.stats.max_active_notes {
                self.stats.max_active_notes = self.active_notes.len();
            }
        }

        let poly_event = Some(PolyAftertouchShapedEvent {
            timestamp_ms: input.timestamp_ms,
            channel: input.channel,
            note: input.note,
            raw_pressure: input.raw_pressure,
            shaped_pressure: shaped,
        });
        self.stats.poly_events_emitted = self.stats.poly_events_emitted.saturating_add(1);
        *self.stats.per_note_emitted.entry(input.note).or_insert(0) += 1;

        let channel_pressure_event = self.maybe_emit_channel_pressure(input.timestamp_ms, false);
        let suppression_reason = if channel_pressure_event.is_none() {
            if let Some(last_emit) = self.last_channel_emit_ms {
                let interval = self.spec.throttle.effective_interval_ms();
                if interval > 0 && input.timestamp_ms.saturating_sub(last_emit) < interval {
                    Some(SuppressionReason::ThrottleWindow)
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        Ok(ProcessingOutcome {
            poly_event,
            channel_pressure_event,
            suppression_reason,
            active_note_count: self.active_notes.len(),
        })
    }

    pub fn release_note(
        &mut self,
        timestamp_ms: u64,
        channel: u8,
        note: u8,
    ) -> Result<ProcessingOutcome, PressureCurveSpecError> {
        if channel > 15 {
            return Err(PressureCurveSpecError::InvalidChannel { channel });
        }
        if note > 127 {
            return Err(PressureCurveSpecError::InvalidNote { note });
        }
        if !self.active_notes.contains_key(&note) {
            return Err(PressureCurveSpecError::InactiveNote { note });
        }
        self.process_event(PolyAftertouchInput {
            timestamp_ms,
            channel,
            note,
            raw_pressure: 0,
        })
    }

    fn maybe_emit_channel_pressure(
        &mut self,
        timestamp_ms: u64,
        is_release: bool,
    ) -> Option<ChannelPressureEvent> {
        let (aggregated, source_note) = self.aggregate_channel_pressure();
        if self.last_channel_pressure == Some(aggregated) {
            return None;
        }
        let interval = self.spec.throttle.effective_interval_ms();
        let bypass_zero =
            self.spec.throttle.emit_immediately_on_zero && aggregated == 0 && is_release;
        let bypass_peak = self.spec.throttle.emit_immediately_on_peak && aggregated == 127;
        if !bypass_zero && !bypass_peak && interval > 0 {
            if let Some(last_emit_ms) = self.last_channel_emit_ms {
                if timestamp_ms.saturating_sub(last_emit_ms) < interval {
                    self.stats.throttle_suppressed =
                        self.stats.throttle_suppressed.saturating_add(1);
                    return None;
                }
            }
        }
        self.last_channel_pressure = Some(aggregated);
        self.last_channel_emit_ms = Some(timestamp_ms);
        self.stats.channel_pressure_events_emitted =
            self.stats.channel_pressure_events_emitted.saturating_add(1);
        if aggregated > self.stats.peak_channel_pressure {
            self.stats.peak_channel_pressure = aggregated;
        }
        Some(ChannelPressureEvent {
            timestamp_ms,
            channel: self.spec.channel,
            pressure: aggregated,
            source_note,
            fallback_mode: self.spec.fallback_mode,
            active_note_count: self.active_notes.len(),
        })
    }
}

#[cfg(test)]
mod tests;
