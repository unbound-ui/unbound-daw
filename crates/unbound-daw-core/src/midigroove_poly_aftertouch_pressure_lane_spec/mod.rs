use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

fn max_midi_channel() -> u8 {
    15
}

fn max_midi_data_byte() -> u8 {
    127
}

fn status_poly_aftertouch_base() -> u8 {
    0xA0
}

fn status_channel_pressure_base() -> u8 {
    0xD0
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolyAftertouchError {
    InvalidChannel {
        channel: u8,
    },
    InvalidNote {
        note: u8,
    },
    InvalidPressure {
        pressure: u8,
    },
    InvalidStatusByte {
        status: u8,
        expected_base: u8,
    },
    InvalidMessageLength {
        expected: usize,
        actual: usize,
    },
    InvalidThinningDelta {
        delta: u8,
    },
    NonMonotonicTick {
        lane: PressureLaneKey,
        previous_tick: u64,
        current_tick: u64,
    },
    DuplicateRouteOverride {
        key: PressureLaneKey,
    },
    InvalidLaneCountLimit {
        limit: usize,
    },
    LaneLimitExceeded {
        limit: usize,
        actual: usize,
    },
}

impl fmt::Display for PolyAftertouchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道编号超出有效范围 0..=15：实际值 {}", channel)
            }
            Self::InvalidNote { note } => {
                write!(f, "MIDI 音高编号超出有效范围 0..=127：实际值 {}", note)
            }
            Self::InvalidPressure { pressure } => {
                write!(f, "触后压力值超出有效范围 0..=127：实际值 {}", pressure)
            }
            Self::InvalidStatusByte {
                status,
                expected_base,
            } => {
                write!(
                    f,
                    "MIDI 状态字节不匹配：实际值 0x{:02X}，期望高四位 0x{:02X}",
                    status, expected_base
                )
            }
            Self::InvalidMessageLength { expected, actual } => {
                write!(
                    f,
                    "MIDI 消息字节长度错误：期望 {} 字节，实际 {} 字节",
                    expected, actual
                )
            }
            Self::InvalidThinningDelta { delta } => {
                write!(f, "冗余抽稀压力阈值超出有效范围 0..=127：实际值 {}", delta)
            }
            Self::NonMonotonicTick {
                lane,
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "车道 (通道 {}, 音高 {}) 时间戳未按非递减顺序排列：上一时刻 {}，当前时刻 {}",
                    lane.channel, lane.note, previous_tick, current_tick
                )
            }
            Self::DuplicateRouteOverride { key } => {
                write!(
                    f,
                    "复音触后车道路由覆盖规则重复：通道 {}，音高 {}",
                    key.channel, key.note
                )
            }
            Self::InvalidLaneCountLimit { limit } => {
                write!(f, "车道数量上限必须大于 0：实际值 {}", limit)
            }
            Self::LaneLimitExceeded { limit, actual } => {
                write!(
                    f,
                    "激活的复音触后车道数量超出上限：上限 {}，实际 {}",
                    limit, actual
                )
            }
        }
    }
}

impl std::error::Error for PolyAftertouchError {}

fn validate_channel(channel: u8) -> Result<(), PolyAftertouchError> {
    if channel > max_midi_channel() {
        return Err(PolyAftertouchError::InvalidChannel { channel });
    }
    Ok(())
}

fn validate_note(note: u8) -> Result<(), PolyAftertouchError> {
    if note > max_midi_data_byte() {
        return Err(PolyAftertouchError::InvalidNote { note });
    }
    Ok(())
}

fn validate_pressure(pressure: u8) -> Result<(), PolyAftertouchError> {
    if pressure > max_midi_data_byte() {
        return Err(PolyAftertouchError::InvalidPressure { pressure });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PressureLaneKey {
    pub channel: u8,
    pub note: u8,
}

impl PressureLaneKey {
    pub fn new(channel: u8, note: u8) -> Result<Self, PolyAftertouchError> {
        validate_channel(channel)?;
        validate_note(note)?;
        Ok(Self { channel, note })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PolyAftertouchEvent {
    pub tick: u64,
    pub channel: u8,
    pub note: u8,
    pub pressure: u8,
}

impl PolyAftertouchEvent {
    pub fn new(
        tick: u64,
        channel: u8,
        note: u8,
        pressure: u8,
    ) -> Result<Self, PolyAftertouchError> {
        validate_channel(channel)?;
        validate_note(note)?;
        validate_pressure(pressure)?;
        Ok(Self {
            tick,
            channel,
            note,
            pressure,
        })
    }

    pub fn validate(&self) -> Result<(), PolyAftertouchError> {
        validate_channel(self.channel)?;
        validate_note(self.note)?;
        validate_pressure(self.pressure)?;
        Ok(())
    }

    pub fn lane_key(&self) -> PressureLaneKey {
        PressureLaneKey {
            channel: self.channel,
            note: self.note,
        }
    }

    pub fn status_byte(&self) -> u8 {
        status_poly_aftertouch_base() | (self.channel & 0x0F)
    }

    pub fn to_bytes(&self) -> [u8; 3] {
        [self.status_byte(), self.note & 0x7F, self.pressure & 0x7F]
    }

    pub fn from_bytes(tick: u64, bytes: &[u8]) -> Result<Self, PolyAftertouchError> {
        if bytes.len() != 3 {
            return Err(PolyAftertouchError::InvalidMessageLength {
                expected: 3,
                actual: bytes.len(),
            });
        }
        let status = bytes[0];
        if (status & 0xF0) != status_poly_aftertouch_base() {
            return Err(PolyAftertouchError::InvalidStatusByte {
                status,
                expected_base: status_poly_aftertouch_base(),
            });
        }
        let channel = status & 0x0F;
        Self::new(tick, channel, bytes[1], bytes[2])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChannelPressureEvent {
    pub tick: u64,
    pub channel: u8,
    pub pressure: u8,
}

impl ChannelPressureEvent {
    pub fn new(tick: u64, channel: u8, pressure: u8) -> Result<Self, PolyAftertouchError> {
        validate_channel(channel)?;
        validate_pressure(pressure)?;
        Ok(Self {
            tick,
            channel,
            pressure,
        })
    }

    pub fn status_byte(&self) -> u8 {
        status_channel_pressure_base() | (self.channel & 0x0F)
    }

    pub fn to_bytes(&self) -> [u8; 2] {
        [self.status_byte(), self.pressure & 0x7F]
    }

    pub fn from_bytes(tick: u64, bytes: &[u8]) -> Result<Self, PolyAftertouchError> {
        if bytes.len() != 2 {
            return Err(PolyAftertouchError::InvalidMessageLength {
                expected: 2,
                actual: bytes.len(),
            });
        }
        let status = bytes[0];
        if (status & 0xF0) != status_channel_pressure_base() {
            return Err(PolyAftertouchError::InvalidStatusByte {
                status,
                expected_base: status_channel_pressure_base(),
            });
        }
        let channel = status & 0x0F;
        Self::new(tick, channel, bytes[1])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteDestination {
    KeepPolyLane,
    RedirectPolyLane(PressureLaneKey),
    DownmixChannelPressure { channel: u8 },
    Drop,
}

impl RouteDestination {
    pub fn validate(&self) -> Result<(), PolyAftertouchError> {
        match self {
            Self::KeepPolyLane | Self::Drop => Ok(()),
            Self::RedirectPolyLane(target) => {
                validate_channel(target.channel)?;
                validate_note(target.note)?;
                Ok(())
            }
            Self::DownmixChannelPressure { channel } => validate_channel(*channel),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneRouterConfig {
    pub fallback: RouteDestination,
    pub channel_defaults: BTreeMap<u8, RouteDestination>,
    pub key_overrides: BTreeMap<PressureLaneKey, RouteDestination>,
    pub max_active_lanes: Option<usize>,
}

impl Default for LaneRouterConfig {
    fn default() -> Self {
        Self {
            fallback: RouteDestination::KeepPolyLane,
            channel_defaults: BTreeMap::new(),
            key_overrides: BTreeMap::new(),
            max_active_lanes: None,
        }
    }
}

impl LaneRouterConfig {
    pub fn new(fallback: RouteDestination) -> Result<Self, PolyAftertouchError> {
        fallback.validate()?;
        Ok(Self {
            fallback,
            channel_defaults: BTreeMap::new(),
            key_overrides: BTreeMap::new(),
            max_active_lanes: None,
        })
    }

    pub fn with_channel_default(
        mut self,
        channel: u8,
        destination: RouteDestination,
    ) -> Result<Self, PolyAftertouchError> {
        validate_channel(channel)?;
        destination.validate()?;
        self.channel_defaults.insert(channel, destination);
        Ok(self)
    }

    pub fn with_key_override(
        mut self,
        key: PressureLaneKey,
        destination: RouteDestination,
    ) -> Result<Self, PolyAftertouchError> {
        validate_channel(key.channel)?;
        validate_note(key.note)?;
        destination.validate()?;
        if self.key_overrides.contains_key(&key) {
            return Err(PolyAftertouchError::DuplicateRouteOverride { key });
        }
        self.key_overrides.insert(key, destination);
        Ok(self)
    }

    pub fn with_max_active_lanes(mut self, limit: usize) -> Result<Self, PolyAftertouchError> {
        if limit == 0 {
            return Err(PolyAftertouchError::InvalidLaneCountLimit { limit });
        }
        self.max_active_lanes = Some(limit);
        Ok(self)
    }

    pub fn resolve(&self, key: PressureLaneKey) -> RouteDestination {
        if let Some(dest) = self.key_overrides.get(&key) {
            return *dest;
        }
        if let Some(dest) = self.channel_defaults.get(&key.channel) {
            return *dest;
        }
        self.fallback
    }

    pub fn validate(&self) -> Result<(), PolyAftertouchError> {
        self.fallback.validate()?;
        for (channel, dest) in &self.channel_defaults {
            validate_channel(*channel)?;
            dest.validate()?;
        }
        for (key, dest) in &self.key_overrides {
            validate_channel(key.channel)?;
            validate_note(key.note)?;
            dest.validate()?;
        }
        if let Some(limit) = self.max_active_lanes
            && limit == 0
        {
            return Err(PolyAftertouchError::InvalidLaneCountLimit { limit });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaneSample {
    pub tick: u64,
    pub pressure: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingOutput {
    pub poly_lanes: BTreeMap<PressureLaneKey, Vec<LaneSample>>,
    pub downmix_inputs: BTreeMap<u8, Vec<PolyAftertouchEvent>>,
    pub dropped_count: usize,
    pub routed_count: usize,
}

pub fn route_poly_aftertouch(
    events: &[PolyAftertouchEvent],
    config: &LaneRouterConfig,
) -> Result<RoutingOutput, PolyAftertouchError> {
    config.validate()?;
    let mut poly_lanes: BTreeMap<PressureLaneKey, Vec<LaneSample>> = BTreeMap::new();
    let mut downmix_inputs: BTreeMap<u8, Vec<PolyAftertouchEvent>> = BTreeMap::new();
    let mut active_lanes: BTreeSet<PressureLaneKey> = BTreeSet::new();
    let mut dropped_count: usize = 0;
    let mut routed_count: usize = 0;

    for event in events {
        event.validate()?;
        let source_key = event.lane_key();
        match config.resolve(source_key) {
            RouteDestination::KeepPolyLane => {
                active_lanes.insert(source_key);
                if let Some(limit) = config.max_active_lanes
                    && active_lanes.len() > limit
                {
                    return Err(PolyAftertouchError::LaneLimitExceeded {
                        limit,
                        actual: active_lanes.len(),
                    });
                }
                poly_lanes.entry(source_key).or_default().push(LaneSample {
                    tick: event.tick,
                    pressure: event.pressure,
                });
                routed_count += 1;
            }
            RouteDestination::RedirectPolyLane(target) => {
                active_lanes.insert(target);
                if let Some(limit) = config.max_active_lanes
                    && active_lanes.len() > limit
                {
                    return Err(PolyAftertouchError::LaneLimitExceeded {
                        limit,
                        actual: active_lanes.len(),
                    });
                }
                poly_lanes.entry(target).or_default().push(LaneSample {
                    tick: event.tick,
                    pressure: event.pressure,
                });
                routed_count += 1;
            }
            RouteDestination::DownmixChannelPressure { channel } => {
                downmix_inputs
                    .entry(channel)
                    .or_default()
                    .push(PolyAftertouchEvent {
                        tick: event.tick,
                        channel,
                        note: event.note,
                        pressure: event.pressure,
                    });
                routed_count += 1;
            }
            RouteDestination::Drop => {
                dropped_count += 1;
            }
        }
    }

    Ok(RoutingOutput {
        poly_lanes,
        downmix_inputs,
        dropped_count,
        routed_count,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownmixMergeStrategy {
    Max,
    Min,
    Mean,
    LastNote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownmixConfig {
    pub strategy: DownmixMergeStrategy,
    pub release_to_zero_when_idle: bool,
    pub deduplicate_output: bool,
}

impl Default for DownmixConfig {
    fn default() -> Self {
        Self {
            strategy: DownmixMergeStrategy::Max,
            release_to_zero_when_idle: true,
            deduplicate_output: true,
        }
    }
}

fn aggregate_active_pressure(
    active_notes: &BTreeMap<u8, u8>,
    last_note_pressure: u8,
    strategy: DownmixMergeStrategy,
    release_to_zero_when_idle: bool,
) -> Option<u8> {
    if active_notes.is_empty() {
        return if release_to_zero_when_idle {
            Some(0)
        } else {
            None
        };
    }

    match strategy {
        DownmixMergeStrategy::Max => active_notes.values().copied().max(),
        DownmixMergeStrategy::Min => active_notes.values().copied().min(),
        DownmixMergeStrategy::Mean => {
            let mut total: u64 = 0;
            for value in active_notes.values() {
                total += u64::from(*value);
            }
            let count = active_notes.len() as u64;
            Some((total / count) as u8)
        }
        DownmixMergeStrategy::LastNote => Some(last_note_pressure),
    }
}

pub fn downmix_to_channel_pressure(
    events: &[PolyAftertouchEvent],
    config: DownmixConfig,
) -> Result<Vec<ChannelPressureEvent>, PolyAftertouchError> {
    if events.is_empty() {
        return Ok(Vec::new());
    }

    let mut ordered: Vec<(u64, usize, PolyAftertouchEvent)> = Vec::with_capacity(events.len());
    for (idx, event) in events.iter().enumerate() {
        event.validate()?;
        ordered.push((event.tick, idx, *event));
    }
    ordered.sort_by_key(|item| (item.0, item.1));

    let mut active_by_channel: BTreeMap<u8, BTreeMap<u8, u8>> = BTreeMap::new();
    let mut last_pressure_by_channel: BTreeMap<u8, u8> = BTreeMap::new();
    let mut last_emitted_by_channel: BTreeMap<u8, u8> = BTreeMap::new();
    let mut output: Vec<ChannelPressureEvent> = Vec::new();

    let mut cursor: usize = 0;
    while cursor < ordered.len() {
        let current_tick = ordered[cursor].0;
        let mut touched_channels: BTreeSet<u8> = BTreeSet::new();

        while cursor < ordered.len() && ordered[cursor].0 == current_tick {
            let ev = ordered[cursor].2;
            let notes = active_by_channel.entry(ev.channel).or_default();
            if ev.pressure == 0 {
                notes.remove(&ev.note);
            } else {
                notes.insert(ev.note, ev.pressure);
            }
            last_pressure_by_channel.insert(ev.channel, ev.pressure);
            touched_channels.insert(ev.channel);
            cursor += 1;
        }

        for channel in touched_channels {
            let notes = active_by_channel.entry(channel).or_default();
            let last_note_pressure = last_pressure_by_channel.get(&channel).copied().unwrap_or(0);
            let merged = aggregate_active_pressure(
                notes,
                last_note_pressure,
                config.strategy,
                config.release_to_zero_when_idle,
            );
            if let Some(pressure) = merged {
                let is_dup = config.deduplicate_output
                    && last_emitted_by_channel.get(&channel).copied() == Some(pressure);
                if !is_dup {
                    output.push(ChannelPressureEvent::new(current_tick, channel, pressure)?);
                    last_emitted_by_channel.insert(channel, pressure);
                }
            }
        }
    }

    Ok(output)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThinningConfig {
    pub min_tick_interval: u64,
    pub min_pressure_delta: u8,
    pub deduplicate_same_value: bool,
    pub preserve_zero_edges: bool,
    pub preserve_peak_127: bool,
}

impl Default for ThinningConfig {
    fn default() -> Self {
        Self {
            min_tick_interval: 0,
            min_pressure_delta: 0,
            deduplicate_same_value: true,
            preserve_zero_edges: true,
            preserve_peak_127: true,
        }
    }
}

impl ThinningConfig {
    pub fn validate(&self) -> Result<(), PolyAftertouchError> {
        if self.min_pressure_delta > max_midi_data_byte() {
            return Err(PolyAftertouchError::InvalidThinningDelta {
                delta: self.min_pressure_delta,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ThinningStats {
    pub input_count: usize,
    pub output_count: usize,
    pub dropped_duplicate: usize,
    pub dropped_deadband: usize,
    pub dropped_interval: usize,
    pub preserved_edges: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinningResult<T> {
    pub events: Vec<T>,
    pub stats: ThinningStats,
}

fn abs_diff_u8(lhs: u8, rhs: u8) -> u8 {
    lhs.abs_diff(rhs)
}

fn should_keep_sample(
    previous: Option<LaneSample>,
    current: LaneSample,
    config: ThinningConfig,
    stats: &mut ThinningStats,
) -> bool {
    let Some(prev) = previous else {
        stats.output_count += 1;
        return true;
    };

    if config.deduplicate_same_value && current.pressure == prev.pressure {
        stats.dropped_duplicate += 1;
        return false;
    }

    let is_zero_edge = config.preserve_zero_edges
        && ((prev.pressure == 0 && current.pressure > 0)
            || (prev.pressure > 0 && current.pressure == 0));
    let is_peak_edge = config.preserve_peak_127
        && current.pressure == max_midi_data_byte()
        && prev.pressure < max_midi_data_byte();

    if is_zero_edge || is_peak_edge {
        stats.preserved_edges += 1;
        stats.output_count += 1;
        return true;
    }

    let elapsed = current.tick.saturating_sub(prev.tick);
    if config.min_tick_interval > 0 && elapsed < config.min_tick_interval {
        stats.dropped_interval += 1;
        return false;
    }

    if config.min_pressure_delta > 0
        && abs_diff_u8(current.pressure, prev.pressure) < config.min_pressure_delta
    {
        stats.dropped_deadband += 1;
        return false;
    }

    stats.output_count += 1;
    true
}

pub fn thin_lane_samples(
    lane: PressureLaneKey,
    samples: &[LaneSample],
    config: ThinningConfig,
) -> Result<ThinningResult<LaneSample>, PolyAftertouchError> {
    validate_channel(lane.channel)?;
    validate_note(lane.note)?;
    config.validate()?;

    let mut stats = ThinningStats {
        input_count: samples.len(),
        ..ThinningStats::default()
    };
    let mut output: Vec<LaneSample> = Vec::new();
    let mut last_kept: Option<LaneSample> = None;
    let mut prev_tick: Option<u64> = None;

    for sample in samples {
        validate_pressure(sample.pressure)?;
        if let Some(pt) = prev_tick
            && sample.tick < pt
        {
            return Err(PolyAftertouchError::NonMonotonicTick {
                lane,
                previous_tick: pt,
                current_tick: sample.tick,
            });
        }
        prev_tick = Some(sample.tick);

        if should_keep_sample(last_kept, *sample, config, &mut stats) {
            output.push(*sample);
            last_kept = Some(*sample);
        }
    }

    Ok(ThinningResult {
        events: output,
        stats,
    })
}

pub fn thin_channel_pressure(
    events: &[ChannelPressureEvent],
    config: ThinningConfig,
) -> Result<ThinningResult<ChannelPressureEvent>, PolyAftertouchError> {
    config.validate()?;
    let mut stats = ThinningStats {
        input_count: events.len(),
        ..ThinningStats::default()
    };
    let mut last_by_channel: BTreeMap<u8, LaneSample> = BTreeMap::new();
    let mut prev_tick_by_channel: BTreeMap<u8, u64> = BTreeMap::new();
    let mut output: Vec<ChannelPressureEvent> = Vec::new();

    for event in events {
        validate_channel(event.channel)?;
        validate_pressure(event.pressure)?;
        if let Some(pt) = prev_tick_by_channel.get(&event.channel).copied()
            && event.tick < pt
        {
            return Err(PolyAftertouchError::NonMonotonicTick {
                lane: PressureLaneKey {
                    channel: event.channel,
                    note: 0,
                },
                previous_tick: pt,
                current_tick: event.tick,
            });
        }
        prev_tick_by_channel.insert(event.channel, event.tick);

        let sample = LaneSample {
            tick: event.tick,
            pressure: event.pressure,
        };
        let previous = last_by_channel.get(&event.channel).copied();
        if should_keep_sample(previous, sample, config, &mut stats) {
            output.push(*event);
            last_by_channel.insert(event.channel, sample);
        }
    }

    Ok(ThinningResult {
        events: output,
        stats,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineConfig {
    pub sort_by_tick: bool,
    pub router: LaneRouterConfig,
    pub poly_thinning: ThinningConfig,
    pub downmix: DownmixConfig,
    pub channel_thinning: ThinningConfig,
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            sort_by_tick: true,
            router: LaneRouterConfig::default(),
            poly_thinning: ThinningConfig::default(),
            downmix: DownmixConfig::default(),
            channel_thinning: ThinningConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineReport {
    pub poly_lanes: BTreeMap<PressureLaneKey, Vec<LaneSample>>,
    pub poly_thinning_stats: BTreeMap<PressureLaneKey, ThinningStats>,
    pub channel_pressure: Vec<ChannelPressureEvent>,
    pub channel_thinning_stats: ThinningStats,
    pub dropped_by_router: usize,
    pub routed_count: usize,
}

pub fn run_pressure_lane_pipeline(
    events: &[PolyAftertouchEvent],
    config: &PipelineConfig,
) -> Result<PipelineReport, PolyAftertouchError> {
    config.router.validate()?;
    config.poly_thinning.validate()?;
    config.channel_thinning.validate()?;

    let mut working: Vec<PolyAftertouchEvent> = events.to_vec();
    for event in &working {
        event.validate()?;
    }
    if config.sort_by_tick {
        working.sort_by_key(|ev| (ev.tick, ev.channel, ev.note));
    }

    let routed = route_poly_aftertouch(&working, &config.router)?;

    let mut poly_lanes: BTreeMap<PressureLaneKey, Vec<LaneSample>> = BTreeMap::new();
    let mut poly_thinning_stats: BTreeMap<PressureLaneKey, ThinningStats> = BTreeMap::new();
    for (lane, samples) in routed.poly_lanes {
        let thinned = thin_lane_samples(lane, &samples, config.poly_thinning)?;
        poly_lanes.insert(lane, thinned.events);
        poly_thinning_stats.insert(lane, thinned.stats);
    }

    let mut downmix_stream: Vec<PolyAftertouchEvent> = Vec::new();
    for batch in routed.downmix_inputs.values() {
        downmix_stream.extend(batch.iter().copied());
    }
    let merged_channel = downmix_to_channel_pressure(&downmix_stream, config.downmix)?;
    let thinned_channel = thin_channel_pressure(&merged_channel, config.channel_thinning)?;

    Ok(PipelineReport {
        poly_lanes,
        poly_thinning_stats,
        channel_pressure: thinned_channel.events,
        channel_thinning_stats: thinned_channel.stats,
        dropped_by_router: routed.dropped_count,
        routed_count: routed.routed_count,
    })
}

#[cfg(test)]
mod tests;
