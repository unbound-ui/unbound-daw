use std::collections::BTreeMap;
use std::fmt;

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_CONTROLLER: u8 = 127;
const MAX_MIDI_CC_VALUE: u8 = 127;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CcStreamKey {
    pub channel: u8,
    pub controller: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiCcEvent {
    pub tick: u64,
    pub channel: u8,
    pub controller: u8,
    pub value: u8,
}

impl MidiCcEvent {
    pub fn key(&self) -> CcStreamKey {
        CcStreamKey {
            channel: self.channel,
            controller: self.controller,
        }
    }

    pub fn validate(&self) -> Result<(), ThinningError> {
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(ThinningError::ChannelOutOfRange {
                channel: self.channel,
            });
        }
        if self.controller > MAX_MIDI_CONTROLLER {
            return Err(ThinningError::ControllerOutOfRange {
                controller: self.controller,
            });
        }
        if self.value > MAX_MIDI_CC_VALUE {
            return Err(ThinningError::ValueOutOfRange { value: self.value });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HysteresisMode {
    DeadbandOnly,
    DirectionalLatch,
    SymmetricEnvelope,
}

impl HysteresisMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DeadbandOnly => "仅死区阈值",
            Self::DirectionalLatch => "方向锁存迟滞",
            Self::SymmetricEnvelope => "对称包络迟滞",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThinningConfig {
    pub deadband: u8,
    pub hysteresis: u8,
    pub min_interval_ticks: u64,
    pub preserve_endpoints: bool,
    pub preserve_extremes: bool,
    pub preserve_reversals: bool,
    pub max_gap_ticks: Option<u64>,
    pub mode: HysteresisMode,
}

impl Default for ThinningConfig {
    fn default() -> Self {
        Self {
            deadband: 2,
            hysteresis: 1,
            min_interval_ticks: 12,
            preserve_endpoints: true,
            preserve_extremes: true,
            preserve_reversals: true,
            max_gap_ticks: Some(480),
            mode: HysteresisMode::DirectionalLatch,
        }
    }
}

impl ThinningConfig {
    pub fn validate(&self) -> Result<(), ThinningError> {
        if self.deadband > MAX_MIDI_CC_VALUE {
            return Err(ThinningError::DeadbandOutOfRange {
                deadband: self.deadband,
            });
        }
        if self.hysteresis > MAX_MIDI_CC_VALUE {
            return Err(ThinningError::HysteresisOutOfRange {
                hysteresis: self.hysteresis,
            });
        }
        if let Some(gap) = self.max_gap_ticks
            && gap == 0
        {
            return Err(ThinningError::InvalidMaxGap);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinningError {
    ChannelOutOfRange {
        channel: u8,
    },
    ControllerOutOfRange {
        controller: u8,
    },
    ValueOutOfRange {
        value: u8,
    },
    DeadbandOutOfRange {
        deadband: u8,
    },
    HysteresisOutOfRange {
        hysteresis: u8,
    },
    InvalidMaxGap,
    NonMonotonicTick {
        channel: u8,
        controller: u8,
        prev_tick: u64,
        curr_tick: u64,
    },
}

impl ThinningError {
    pub fn message_zh(&self) -> String {
        match *self {
            Self::ChannelOutOfRange { channel } => {
                format!("MIDI 通道超出有效范围 (0..=15)：当前值为 {channel}")
            }
            Self::ControllerOutOfRange { controller } => {
                format!("MIDI CC 控制器编号超出有效范围 (0..=127)：当前值为 {controller}")
            }
            Self::ValueOutOfRange { value } => {
                format!("MIDI CC 数值超出有效范围 (0..=127)：当前值为 {value}")
            }
            Self::DeadbandOutOfRange { deadband } => {
                format!("死区阈值超出有效范围 (0..=127)：当前值为 {deadband}")
            }
            Self::HysteresisOutOfRange { hysteresis } => {
                format!("迟滞宽度超出有效范围 (0..=127)：当前值为 {hysteresis}")
            }
            Self::InvalidMaxGap => "最大保持间隔必须大于 0".to_string(),
            Self::NonMonotonicTick {
                channel,
                controller,
                prev_tick,
                curr_tick,
            } => format!(
                "通道 {channel} 控制器 {controller} 的时间戳未单调递增：前值 {prev_tick}，当前值 {curr_tick}"
            ),
        }
    }
}

impl fmt::Display for ThinningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for ThinningError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StreamStats {
    pub input_count: usize,
    pub output_count: usize,
    pub dropped_deadband: usize,
    pub dropped_hysteresis: usize,
    pub dropped_interval: usize,
    pub dropped_duplicate: usize,
    pub retained_endpoints: usize,
    pub retained_extremes: usize,
    pub retained_reversals: usize,
    pub retained_gap_anchor: usize,
}

impl StreamStats {
    pub fn dropped_total(&self) -> usize {
        self.dropped_deadband
            .saturating_add(self.dropped_hysteresis)
            .saturating_add(self.dropped_interval)
            .saturating_add(self.dropped_duplicate)
    }

    pub fn compression_ratio(&self) -> f64 {
        if self.input_count == 0 {
            return 0.0;
        }
        self.dropped_total() as f64 / self.input_count as f64
    }

    pub fn retention_ratio(&self) -> f64 {
        if self.input_count == 0 {
            return 0.0;
        }
        self.output_count as f64 / self.input_count as f64
    }

    fn accumulate(&mut self, other: &Self) {
        self.input_count = self.input_count.saturating_add(other.input_count);
        self.output_count = self.output_count.saturating_add(other.output_count);
        self.dropped_deadband = self.dropped_deadband.saturating_add(other.dropped_deadband);
        self.dropped_hysteresis = self
            .dropped_hysteresis
            .saturating_add(other.dropped_hysteresis);
        self.dropped_interval = self.dropped_interval.saturating_add(other.dropped_interval);
        self.dropped_duplicate = self
            .dropped_duplicate
            .saturating_add(other.dropped_duplicate);
        self.retained_endpoints = self
            .retained_endpoints
            .saturating_add(other.retained_endpoints);
        self.retained_extremes = self
            .retained_extremes
            .saturating_add(other.retained_extremes);
        self.retained_reversals = self
            .retained_reversals
            .saturating_add(other.retained_reversals);
        self.retained_gap_anchor = self
            .retained_gap_anchor
            .saturating_add(other.retained_gap_anchor);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamThinningResult {
    pub key: CcStreamKey,
    pub events: Vec<MidiCcEvent>,
    pub stats: StreamStats,
    pub digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinningReport {
    pub events: Vec<MidiCcEvent>,
    pub streams: BTreeMap<CcStreamKey, StreamThinningResult>,
    pub stats: StreamStats,
    pub digest: u64,
}

pub fn compute_events_digest(events: &[MidiCcEvent]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for event in events {
        for byte in event.tick.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for byte in [event.channel, event.controller, event.value] {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    hash
}

fn thin_single_stream(
    key: CcStreamKey,
    input: &[MidiCcEvent],
    config: &ThinningConfig,
) -> StreamThinningResult {
    let mut stats = StreamStats {
        input_count: input.len(),
        ..StreamStats::default()
    };
    let mut output = Vec::new();

    if input.is_empty() {
        return StreamThinningResult {
            key,
            events: output,
            stats,
            digest: compute_events_digest(&[]),
        };
    }

    let last_index = input.len() - 1;
    let mut last_kept = input[0];
    let mut last_dir: i8 = 0;
    let mut envelope_center = input[0].value;
    let mut has_kept = false;

    for (index, &event) in input.iter().enumerate() {
        let is_first = index == 0;
        let is_last = index == last_index;
        let is_endpoint = is_first || is_last;

        if !has_kept {
            output.push(event);
            last_kept = event;
            envelope_center = event.value;
            has_kept = true;
            if config.preserve_endpoints {
                stats.retained_endpoints = stats.retained_endpoints.saturating_add(1);
            }
            continue;
        }

        if config.preserve_endpoints && is_endpoint {
            let delta = i16::from(event.value) - i16::from(last_kept.value);
            if delta != 0 {
                last_dir = delta.signum() as i8;
            }
            output.push(event);
            last_kept = event;
            envelope_center = event.value;
            stats.retained_endpoints = stats.retained_endpoints.saturating_add(1);
            continue;
        }

        if event.value == last_kept.value {
            stats.dropped_duplicate = stats.dropped_duplicate.saturating_add(1);
            continue;
        }

        let delta = i16::from(event.value) - i16::from(last_kept.value);
        let abs_delta = delta.unsigned_abs() as u8;
        let curr_dir = delta.signum() as i8;
        let is_extreme = event.value == 0 || event.value == MAX_MIDI_CC_VALUE;

        if config.preserve_extremes && is_extreme {
            output.push(event);
            last_kept = event;
            last_dir = curr_dir;
            envelope_center = event.value;
            stats.retained_extremes = stats.retained_extremes.saturating_add(1);
            continue;
        }

        let dt = event.tick.saturating_sub(last_kept.tick);
        if let Some(max_gap) = config.max_gap_ticks
            && dt >= max_gap
        {
            output.push(event);
            last_kept = event;
            last_dir = curr_dir;
            envelope_center = event.value;
            stats.retained_gap_anchor = stats.retained_gap_anchor.saturating_add(1);
            continue;
        }

        if abs_delta <= config.deadband {
            stats.dropped_deadband = stats.dropped_deadband.saturating_add(1);
            continue;
        }

        let is_reversal = last_dir != 0 && curr_dir != 0 && curr_dir != last_dir;
        let hysteresis_threshold = config.deadband.saturating_add(config.hysteresis);

        let blocked_by_hysteresis = match config.mode {
            HysteresisMode::DeadbandOnly => false,
            HysteresisMode::DirectionalLatch => {
                is_reversal && config.hysteresis > 0 && abs_delta <= hysteresis_threshold
            }
            HysteresisMode::SymmetricEnvelope => {
                let envelope_delta = event.value.abs_diff(envelope_center);
                config.hysteresis > 0 && envelope_delta <= hysteresis_threshold
            }
        };

        if blocked_by_hysteresis {
            stats.dropped_hysteresis = stats.dropped_hysteresis.saturating_add(1);
            continue;
        }

        if dt < config.min_interval_ticks && !(config.preserve_reversals && is_reversal) {
            stats.dropped_interval = stats.dropped_interval.saturating_add(1);
            continue;
        }

        output.push(event);
        last_kept = event;
        last_dir = curr_dir;
        envelope_center = event.value;
        if config.preserve_reversals && is_reversal {
            stats.retained_reversals = stats.retained_reversals.saturating_add(1);
        }
    }

    stats.output_count = output.len();
    let digest = compute_events_digest(&output);

    StreamThinningResult {
        key,
        events: output,
        stats,
        digest,
    }
}

pub fn thin_cc_events(
    events: &[MidiCcEvent],
    config: &ThinningConfig,
) -> Result<ThinningReport, ThinningError> {
    config.validate()?;

    let mut grouped: BTreeMap<CcStreamKey, Vec<MidiCcEvent>> = BTreeMap::new();
    for &event in events {
        event.validate()?;
        let key = event.key();
        let entry = grouped.entry(key).or_default();
        if let Some(prev) = entry.last()
            && event.tick < prev.tick
        {
            return Err(ThinningError::NonMonotonicTick {
                channel: event.channel,
                controller: event.controller,
                prev_tick: prev.tick,
                curr_tick: event.tick,
            });
        }
        entry.push(event);
    }

    let mut streams = BTreeMap::new();
    let mut merged = Vec::new();
    let mut total_stats = StreamStats::default();

    for (key, stream_events) in grouped {
        let result = thin_single_stream(key, &stream_events, config);
        total_stats.accumulate(&result.stats);
        merged.extend_from_slice(&result.events);
        streams.insert(key, result);
    }

    merged.sort_by_key(|event| (event.tick, event.channel, event.controller, event.value));
    let digest = compute_events_digest(&merged);

    Ok(ThinningReport {
        events: merged,
        streams,
        stats: total_stats,
        digest,
    })
}

pub fn thin_cc_stream(
    events: &[MidiCcEvent],
    config: &ThinningConfig,
) -> Result<Vec<MidiCcEvent>, ThinningError> {
    let report = thin_cc_events(events, config)?;
    Ok(report.events)
}

#[cfg(test)]
mod tests;
