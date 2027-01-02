use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u64 = 960;
const MAX_CC_NUMBER: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_CC_VALUE_7BIT: u16 = 127;
const MAX_CC_VALUE_14BIT: u16 = 16_383;
const MAX_STREAMS_PER_ENGINE: usize = 512;
const MAX_EVENTS_PER_BATCH: usize = 4_096;
const MAX_HYSTERESIS_TOLERANCE_7BIT: u16 = 32;
const MAX_HYSTERESIS_TOLERANCE_14BIT: u16 = 2_048;
const MAX_SLOPE_CHANGE_THRESHOLD_MILLI: u32 = 100_000;
const MAX_IDLE_HEARTBEAT_TICKS: u64 = DEFAULT_PPQ * 64;
const SUSTAIN_PEDAL_CC: u8 = 64;
const PORTAMENTO_SWITCH_CC: u8 = 65;
const SOSTENUTO_PEDAL_CC: u8 = 66;
const SOFT_PEDAL_CC: u8 = 67;
const ALL_SOUND_OFF_CC: u8 = 120;
const RESET_ALL_CONTROLLERS_CC: u8 = 121;
const ALL_NOTES_OFF_CC: u8 = 123;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CcThinningError {
    InvalidChannel {
        channel: u8,
    },
    InvalidCcNumber {
        cc_number: u8,
    },
    ValueOutOfRange {
        value: u16,
        max_value: u16,
    },
    NonMonotonicTick {
        previous_tick: u64,
        current_tick: u64,
    },
    InvalidHysteresisTolerance {
        tolerance: u16,
        max_tolerance: u16,
    },
    InvalidSlopeThreshold {
        threshold_milli: u32,
    },
    InvalidHeartbeatTicks {
        heartbeat_ticks: u64,
    },
    InvalidBatchSize {
        count: usize,
        max_count: usize,
    },
    StreamCapacityExceeded {
        max_streams: usize,
    },
    ZeroPpq,
}

impl fmt::Display for CcThinningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道号超出范围：{channel}（允许 0..=15）")
            }
            Self::InvalidCcNumber { cc_number } => {
                write!(f, "MIDI CC 控制器编号超出范围：{cc_number}（允许 0..=127）")
            }
            Self::ValueOutOfRange { value, max_value } => {
                write!(
                    f,
                    "MIDI CC 控制器取值超出范围：{value}（最大允许 {max_value}）"
                )
            }
            Self::NonMonotonicTick {
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "MIDI CC 事件时间戳未保持单调非递减：前值为 {previous_tick}，当前为 {current_tick}"
                )
            }
            Self::InvalidHysteresisTolerance {
                tolerance,
                max_tolerance,
            } => {
                write!(
                    f,
                    "滞回容差超出允许范围：{tolerance}（最大允许 {max_tolerance}）"
                )
            }
            Self::InvalidSlopeThreshold { threshold_milli } => {
                write!(
                    f,
                    "斜率变化阈值超出允许范围：{threshold_milli}（最大允许 {MAX_SLOPE_CHANGE_THRESHOLD_MILLI}）"
                )
            }
            Self::InvalidHeartbeatTicks { heartbeat_ticks } => {
                write!(
                    f,
                    "心跳保活周期超出允许范围：{heartbeat_ticks}（最大允许 {MAX_IDLE_HEARTBEAT_TICKS} ticks）"
                )
            }
            Self::InvalidBatchSize { count, max_count } => {
                write!(f, "批处理事件数量超出上限：{count}（最大允许 {max_count}）")
            }
            Self::StreamCapacityExceeded { max_streams } => {
                write!(f, "活动控制器流数量超出上限：最大允许 {max_streams}")
            }
            Self::ZeroPpq => write!(f, "PPQ 时间基准不能为 0"),
        }
    }
}

impl Error for CcThinningError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CcResolution {
    SevenBit,
    FourteenBit,
}

impl CcResolution {
    pub fn max_value(self) -> u16 {
        match self {
            Self::SevenBit => MAX_CC_VALUE_7BIT,
            Self::FourteenBit => MAX_CC_VALUE_14BIT,
        }
    }

    pub fn max_hysteresis_tolerance(self) -> u16 {
        match self {
            Self::SevenBit => MAX_HYSTERESIS_TOLERANCE_7BIT,
            Self::FourteenBit => MAX_HYSTERESIS_TOLERANCE_14BIT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CcStreamKey {
    pub channel: u8,
    pub cc_number: u8,
}

impl CcStreamKey {
    pub fn new(channel: u8, cc_number: u8) -> Result<Self, CcThinningError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(CcThinningError::InvalidChannel { channel });
        }
        if cc_number > MAX_CC_NUMBER {
            return Err(CcThinningError::InvalidCcNumber { cc_number });
        }
        Ok(Self { channel, cc_number })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcEvent {
    pub key: CcStreamKey,
    pub tick: u64,
    pub value: u16,
    pub resolution: CcResolution,
}

impl CcEvent {
    pub fn new(
        channel: u8,
        cc_number: u8,
        tick: u64,
        value: u16,
        resolution: CcResolution,
    ) -> Result<Self, CcThinningError> {
        let key = CcStreamKey::new(channel, cc_number)?;
        let max_value = resolution.max_value();
        if value > max_value {
            return Err(CcThinningError::ValueOutOfRange { value, max_value });
        }
        Ok(Self {
            key,
            tick,
            value,
            resolution,
        })
    }

    pub fn validate(&self) -> Result<(), CcThinningError> {
        if self.key.channel > MAX_MIDI_CHANNEL {
            return Err(CcThinningError::InvalidChannel {
                channel: self.key.channel,
            });
        }
        if self.key.cc_number > MAX_CC_NUMBER {
            return Err(CcThinningError::InvalidCcNumber {
                cc_number: self.key.cc_number,
            });
        }
        let max_value = self.resolution.max_value();
        if self.value > max_value {
            return Err(CcThinningError::ValueOutOfRange {
                value: self.value,
                max_value,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinningDecision {
    RetainInitial,
    RetainBypassed,
    RetainBoundary,
    RetainHysteresisBreak,
    RetainSlopeInflection,
    RetainHeartbeat,
    RetainFlush,
    DropWithinHysteresis,
    DropRedundantDuplicate,
    DropCollinearSlope,
}

impl ThinningDecision {
    pub fn is_retained(self) -> bool {
        matches!(
            self,
            Self::RetainInitial
                | Self::RetainBypassed
                | Self::RetainBoundary
                | Self::RetainHysteresisBreak
                | Self::RetainSlopeInflection
                | Self::RetainHeartbeat
                | Self::RetainFlush
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinningPolicy {
    pub resolution: CcResolution,
    pub ppq: u64,
    pub hysteresis_tolerance: u16,
    pub slope_change_threshold_milli: u32,
    pub min_interval_ticks: u64,
    pub heartbeat_ticks: u64,
    pub preserve_boundaries: bool,
    pub preserve_direction_reversal: bool,
    pub bypass_cc_numbers: BTreeSet<u8>,
}

impl ThinningPolicy {
    pub fn default_bypass_cc_numbers() -> BTreeSet<u8> {
        let mut set = BTreeSet::new();
        set.insert(SUSTAIN_PEDAL_CC);
        set.insert(PORTAMENTO_SWITCH_CC);
        set.insert(SOSTENUTO_PEDAL_CC);
        set.insert(SOFT_PEDAL_CC);
        set.insert(ALL_SOUND_OFF_CC);
        set.insert(RESET_ALL_CONTROLLERS_CC);
        set.insert(ALL_NOTES_OFF_CC);
        set
    }

    pub fn standard_7bit() -> Self {
        Self {
            resolution: CcResolution::SevenBit,
            ppq: DEFAULT_PPQ,
            hysteresis_tolerance: 2,
            slope_change_threshold_milli: 120,
            min_interval_ticks: 10,
            heartbeat_ticks: DEFAULT_PPQ,
            preserve_boundaries: true,
            preserve_direction_reversal: true,
            bypass_cc_numbers: Self::default_bypass_cc_numbers(),
        }
    }

    pub fn studio_14bit() -> Self {
        Self {
            resolution: CcResolution::FourteenBit,
            ppq: DEFAULT_PPQ,
            hysteresis_tolerance: 32,
            slope_change_threshold_milli: 1_500,
            min_interval_ticks: 8,
            heartbeat_ticks: DEFAULT_PPQ,
            preserve_boundaries: true,
            preserve_direction_reversal: true,
            bypass_cc_numbers: Self::default_bypass_cc_numbers(),
        }
    }

    pub fn validate(&self) -> Result<(), CcThinningError> {
        if self.ppq == 0 {
            return Err(CcThinningError::ZeroPpq);
        }
        let max_tolerance = self.resolution.max_hysteresis_tolerance();
        if self.hysteresis_tolerance > max_tolerance {
            return Err(CcThinningError::InvalidHysteresisTolerance {
                tolerance: self.hysteresis_tolerance,
                max_tolerance,
            });
        }
        if self.slope_change_threshold_milli > MAX_SLOPE_CHANGE_THRESHOLD_MILLI {
            return Err(CcThinningError::InvalidSlopeThreshold {
                threshold_milli: self.slope_change_threshold_milli,
            });
        }
        if self.heartbeat_ticks > MAX_IDLE_HEARTBEAT_TICKS {
            return Err(CcThinningError::InvalidHeartbeatTicks {
                heartbeat_ticks: self.heartbeat_ticks,
            });
        }
        for cc_number in &self.bypass_cc_numbers {
            if *cc_number > MAX_CC_NUMBER {
                return Err(CcThinningError::InvalidCcNumber {
                    cc_number: *cc_number,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CcThinningStats {
    pub input_count: u64,
    pub retained_count: u64,
    pub dropped_count: u64,
    pub bypassed_retains: u64,
    pub boundary_retains: u64,
    pub hysteresis_retains: u64,
    pub inflection_retains: u64,
    pub heartbeat_retains: u64,
    pub flush_retains: u64,
    pub hysteresis_drops: u64,
    pub duplicate_drops: u64,
    pub collinear_drops: u64,
}

impl CcThinningStats {
    pub fn retention_ratio_permille(&self) -> u32 {
        if self.input_count == 0 {
            return 0;
        }
        let scaled = u128::from(self.retained_count) * 1_000_u128;
        let denom = u128::from(self.input_count);
        let ratio = (scaled + denom / 2) / denom;
        match u32::try_from(ratio) {
            Ok(value) => value,
            Err(_) => 1_000,
        }
    }

    pub fn reduction_ratio_permille(&self) -> u32 {
        1_000_u32.saturating_sub(self.retention_ratio_permille())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThinningVerdict {
    pub event: CcEvent,
    pub decision: ThinningDecision,
    pub slope_milli: i64,
}

impl ThinningVerdict {
    pub fn retained(&self) -> bool {
        self.decision.is_retained()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CcStreamState {
    last_emitted_tick: u64,
    last_emitted_value: u16,
    last_seen_tick: u64,
    last_seen_value: u16,
    previous_slope_milli: Option<i64>,
    pending_event: Option<CcEvent>,
    emitted_count: u64,
}

impl CcStreamState {
    fn from_initial(event: CcEvent) -> Self {
        Self {
            last_emitted_tick: event.tick,
            last_emitted_value: event.value,
            last_seen_tick: event.tick,
            last_seen_value: event.value,
            previous_slope_milli: None,
            pending_event: None,
            emitted_count: 1,
        }
    }

    fn record_emit(&mut self, event: CcEvent, slope_milli: i64) {
        self.last_emitted_tick = event.tick;
        self.last_emitted_value = event.value;
        self.last_seen_tick = event.tick;
        self.last_seen_value = event.value;
        self.previous_slope_milli = Some(slope_milli);
        self.pending_event = None;
        self.emitted_count = self.emitted_count.saturating_add(1);
    }

    fn record_drop(&mut self, event: CcEvent, slope_milli: i64) {
        self.last_seen_tick = event.tick;
        self.last_seen_value = event.value;
        self.previous_slope_milli = Some(slope_milli);
        self.pending_event = Some(event);
    }
}

pub fn compute_slope_milli(
    previous_tick: u64,
    previous_value: u16,
    current_tick: u64,
    current_value: u16,
) -> i64 {
    let dt = current_tick.saturating_sub(previous_tick);
    if dt == 0 {
        return 0;
    }
    let dv = i128::from(current_value) - i128::from(previous_value);
    let scaled = dv * 1_000_i128;
    let denom = i128::from(dt);
    let quotient = if scaled >= 0 {
        (scaled + denom / 2) / denom
    } else {
        (scaled - denom / 2) / denom
    };
    match i64::try_from(quotient) {
        Ok(value) => value,
        Err(_) => {
            if quotient > 0 {
                i64::MAX
            } else {
                i64::MIN
            }
        }
    }
}

pub fn is_direction_reversal(previous_slope_milli: i64, current_slope_milli: i64) -> bool {
    (previous_slope_milli > 0 && current_slope_milli < 0)
        || (previous_slope_milli < 0 && current_slope_milli > 0)
}

pub fn is_boundary_value(value: u16, resolution: CcResolution) -> bool {
    value == 0 || value == resolution.max_value()
}

pub fn abs_diff_u16(a: u16, b: u16) -> u16 {
    a.abs_diff(b)
}

pub fn abs_diff_i64(a: i64, b: i64) -> u64 {
    a.abs_diff(b)
}

fn classify_event(
    policy: &ThinningPolicy,
    state: &CcStreamState,
    event: CcEvent,
    delta_from_emitted: u16,
    elapsed_since_emitted: u64,
    slope_from_emitted: i64,
    slope_step: i64,
) -> ThinningDecision {
    if policy.preserve_boundaries
        && is_boundary_value(event.value, event.resolution)
        && event.value != state.last_emitted_value
    {
        return ThinningDecision::RetainBoundary;
    }

    if delta_from_emitted == 0 {
        if policy.heartbeat_ticks > 0 && elapsed_since_emitted >= policy.heartbeat_ticks {
            return ThinningDecision::RetainHeartbeat;
        }
        return ThinningDecision::DropRedundantDuplicate;
    }

    if policy.preserve_direction_reversal
        && let Some(prev_slope) = state.previous_slope_milli
        && is_direction_reversal(prev_slope, slope_step)
    {
        return ThinningDecision::RetainSlopeInflection;
    }

    if let Some(prev_slope) = state.previous_slope_milli {
        let slope_delta = abs_diff_i64(prev_slope, slope_from_emitted);
        if slope_delta >= u64::from(policy.slope_change_threshold_milli)
            && elapsed_since_emitted >= policy.min_interval_ticks
        {
            return ThinningDecision::RetainSlopeInflection;
        }
    }

    if policy.heartbeat_ticks > 0 && elapsed_since_emitted >= policy.heartbeat_ticks {
        return ThinningDecision::RetainHeartbeat;
    }

    if delta_from_emitted <= policy.hysteresis_tolerance {
        return ThinningDecision::DropWithinHysteresis;
    }

    if elapsed_since_emitted < policy.min_interval_ticks {
        return ThinningDecision::DropCollinearSlope;
    }

    ThinningDecision::RetainHysteresisBreak
}

#[derive(Debug, Clone)]
pub struct CcThinningEngine {
    policy: ThinningPolicy,
    streams: BTreeMap<CcStreamKey, CcStreamState>,
    stats: CcThinningStats,
}

impl CcThinningEngine {
    pub fn new(policy: ThinningPolicy) -> Result<Self, CcThinningError> {
        policy.validate()?;
        Ok(Self {
            policy,
            streams: BTreeMap::new(),
            stats: CcThinningStats::default(),
        })
    }

    pub fn policy(&self) -> &ThinningPolicy {
        &self.policy
    }

    pub fn stats(&self) -> &CcThinningStats {
        &self.stats
    }

    pub fn active_stream_count(&self) -> usize {
        self.streams.len()
    }

    pub fn reset(&mut self) {
        self.streams.clear();
        self.stats = CcThinningStats::default();
    }

    pub fn process_event(&mut self, event: CcEvent) -> Result<ThinningVerdict, CcThinningError> {
        event.validate()?;
        let max_value = self.policy.resolution.max_value();
        if event.value > max_value {
            return Err(CcThinningError::ValueOutOfRange {
                value: event.value,
                max_value,
            });
        }

        if let Some(existing) = self.streams.get(&event.key)
            && event.tick < existing.last_seen_tick
        {
            return Err(CcThinningError::NonMonotonicTick {
                previous_tick: existing.last_seen_tick,
                current_tick: event.tick,
            });
        }

        if !self.streams.contains_key(&event.key) && self.streams.len() >= MAX_STREAMS_PER_ENGINE {
            return Err(CcThinningError::StreamCapacityExceeded {
                max_streams: MAX_STREAMS_PER_ENGINE,
            });
        }

        self.stats.input_count = self.stats.input_count.saturating_add(1);

        if self.policy.bypass_cc_numbers.contains(&event.key.cc_number) {
            let state = self
                .streams
                .entry(event.key)
                .or_insert_with(|| CcStreamState::from_initial(event));
            let slope_milli = compute_slope_milli(
                state.last_seen_tick,
                state.last_seen_value,
                event.tick,
                event.value,
            );
            state.record_emit(event, slope_milli);
            self.stats.retained_count = self.stats.retained_count.saturating_add(1);
            self.stats.bypassed_retains = self.stats.bypassed_retains.saturating_add(1);
            return Ok(ThinningVerdict {
                event,
                decision: ThinningDecision::RetainBypassed,
                slope_milli,
            });
        }

        let Some(state) = self.streams.get_mut(&event.key) else {
            self.streams
                .insert(event.key, CcStreamState::from_initial(event));
            self.stats.retained_count = self.stats.retained_count.saturating_add(1);
            return Ok(ThinningVerdict {
                event,
                decision: ThinningDecision::RetainInitial,
                slope_milli: 0,
            });
        };

        let delta_from_emitted = abs_diff_u16(event.value, state.last_emitted_value);
        let elapsed_since_emitted = event.tick.saturating_sub(state.last_emitted_tick);
        let slope_from_emitted = compute_slope_milli(
            state.last_emitted_tick,
            state.last_emitted_value,
            event.tick,
            event.value,
        );
        let slope_step = compute_slope_milli(
            state.last_seen_tick,
            state.last_seen_value,
            event.tick,
            event.value,
        );

        let decision = classify_event(
            &self.policy,
            state,
            event,
            delta_from_emitted,
            elapsed_since_emitted,
            slope_from_emitted,
            slope_step,
        );

        if decision.is_retained() {
            state.record_emit(event, slope_from_emitted);
            self.stats.retained_count = self.stats.retained_count.saturating_add(1);
            match decision {
                ThinningDecision::RetainBoundary => {
                    self.stats.boundary_retains = self.stats.boundary_retains.saturating_add(1);
                }
                ThinningDecision::RetainHysteresisBreak => {
                    self.stats.hysteresis_retains = self.stats.hysteresis_retains.saturating_add(1);
                }
                ThinningDecision::RetainSlopeInflection => {
                    self.stats.inflection_retains = self.stats.inflection_retains.saturating_add(1);
                }
                ThinningDecision::RetainHeartbeat => {
                    self.stats.heartbeat_retains = self.stats.heartbeat_retains.saturating_add(1);
                }
                _ => {}
            }
        } else {
            state.record_drop(event, slope_step);
            self.stats.dropped_count = self.stats.dropped_count.saturating_add(1);
            match decision {
                ThinningDecision::DropRedundantDuplicate => {
                    self.stats.duplicate_drops = self.stats.duplicate_drops.saturating_add(1);
                }
                ThinningDecision::DropWithinHysteresis => {
                    self.stats.hysteresis_drops = self.stats.hysteresis_drops.saturating_add(1);
                }
                ThinningDecision::DropCollinearSlope => {
                    self.stats.collinear_drops = self.stats.collinear_drops.saturating_add(1);
                }
                _ => {}
            }
        }

        Ok(ThinningVerdict {
            event,
            decision,
            slope_milli: slope_from_emitted,
        })
    }

    pub fn process_batch(&mut self, events: &[CcEvent]) -> Result<Vec<CcEvent>, CcThinningError> {
        if events.len() > MAX_EVENTS_PER_BATCH {
            return Err(CcThinningError::InvalidBatchSize {
                count: events.len(),
                max_count: MAX_EVENTS_PER_BATCH,
            });
        }
        let mut retained = Vec::new();
        for event in events {
            let verdict = self.process_event(*event)?;
            if verdict.retained() {
                retained.push(verdict.event);
            }
        }
        Ok(retained)
    }

    pub fn flush_stream(&mut self, key: CcStreamKey) -> Option<ThinningVerdict> {
        let state = self.streams.get_mut(&key)?;
        let pending = state.pending_event.take()?;
        if pending.value == state.last_emitted_value {
            return None;
        }
        let slope_milli = compute_slope_milli(
            state.last_emitted_tick,
            state.last_emitted_value,
            pending.tick,
            pending.value,
        );
        state.record_emit(pending, slope_milli);
        self.stats.retained_count = self.stats.retained_count.saturating_add(1);
        self.stats.flush_retains = self.stats.flush_retains.saturating_add(1);
        Some(ThinningVerdict {
            event: pending,
            decision: ThinningDecision::RetainFlush,
            slope_milli,
        })
    }

    pub fn flush_all(&mut self) -> Vec<CcEvent> {
        let keys: Vec<CcStreamKey> = self.streams.keys().copied().collect();
        let mut flushed = Vec::new();
        for key in keys {
            if let Some(verdict) = self.flush_stream(key) {
                flushed.push(verdict.event);
            }
        }
        flushed
    }
}

#[cfg(test)]
mod tests;
