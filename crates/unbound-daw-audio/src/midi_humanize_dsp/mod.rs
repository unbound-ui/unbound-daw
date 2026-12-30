use core::error::Error;
use core::fmt;

pub const DEFAULT_XORSHIFT_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
pub const MIDI_CHANNEL_MAX: u8 = 15;
pub const MIDI_PITCH_MAX: u8 = 127;
pub const MIDI_VELOCITY_MIN: u8 = 1;
pub const MIDI_VELOCITY_MAX: u8 = 127;
pub const SWING_RATIO_MIN: f32 = 0.5;
pub const SWING_RATIO_MAX: f32 = 0.75;
pub const MAX_VELOCITY_BIAS: i16 = 127;
pub const MAX_TIMING_JITTER: u32 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HumanizeError {
    InvalidSeed,
    InvalidTimeRange { min: i64, max: i64 },
    InvalidVelocityRange { min: u8, max: u8 },
    InvalidTimingJitter { value: u32 },
    InvalidVelocityJitter { value: u8 },
    InvalidVelocityBias { value: i16 },
    InvalidIntensity { bits: u32 },
    InvalidSwingRatio { bits: u32 },
    InvalidChannel { channel: u8 },
    InvalidPitch { pitch: u8 },
    InvalidOutputCapacity { required: usize, available: usize },
}

impl fmt::Display for HumanizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSeed => write!(f, "xorshift seed must be non-zero"),
            Self::InvalidTimeRange { min, max } => {
                write!(f, "invalid time range: min={min}, max={max}")
            }
            Self::InvalidVelocityRange { min, max } => {
                write!(f, "invalid velocity range: min={min}, max={max}")
            }
            Self::InvalidTimingJitter { value } => {
                write!(f, "invalid timing jitter: {value}")
            }
            Self::InvalidVelocityJitter { value } => {
                write!(f, "invalid velocity jitter: {value}")
            }
            Self::InvalidVelocityBias { value } => {
                write!(f, "invalid velocity bias: {value}")
            }
            Self::InvalidIntensity { bits } => {
                write!(f, "invalid intensity float bits: {bits:#010x}")
            }
            Self::InvalidSwingRatio { bits } => {
                write!(f, "invalid swing ratio float bits: {bits:#010x}")
            }
            Self::InvalidChannel { channel } => write!(f, "invalid MIDI channel: {channel}"),
            Self::InvalidPitch { pitch } => write!(f, "invalid MIDI pitch: {pitch}"),
            Self::InvalidOutputCapacity {
                required,
                available,
            } => write!(
                f,
                "output slice capacity too small: required={required}, available={available}"
            ),
        }
    }
}

impl Error for HumanizeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Xorshift64 {
    state: u64,
}

impl Xorshift64 {
    pub const fn new(seed: u64) -> Self {
        let initial = if seed == 0 {
            DEFAULT_XORSHIFT_SEED
        } else {
            seed
        };
        Self { state: initial }
    }

    pub const fn from_nonzero_seed(seed: u64) -> Result<Self, HumanizeError> {
        if seed == 0 {
            Err(HumanizeError::InvalidSeed)
        } else {
            Ok(Self { state: seed })
        }
    }

    pub const fn state(self) -> u64 {
        self.state
    }

    pub const fn reset(&mut self, seed: u64) {
        self.state = if seed == 0 {
            DEFAULT_XORSHIFT_SEED
        } else {
            seed
        };
    }

    pub const fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    pub const fn next_i64_in_range(&mut self, half_span: u32) -> i64 {
        if half_span == 0 {
            return 0;
        }
        let span = (half_span as u64).saturating_mul(2).saturating_add(1);
        let value = self.next_u64() % span;
        (value as i64) - (half_span as i64)
    }

    pub const fn next_i32_in_range(&mut self, half_span: u8) -> i32 {
        if half_span == 0 {
            return 0;
        }
        let span = (half_span as u64).saturating_mul(2).saturating_add(1);
        let value = self.next_u64() % span;
        (value as i32) - (half_span as i32)
    }

    pub fn next_unit_f32(&mut self) -> f32 {
        let shifted = (self.next_u64() >> 40) as u32;
        (shifted as f32) * (1.0_f32 / 16_777_216.0_f32)
    }

    pub fn next_bipolar_f32(&mut self) -> f32 {
        self.next_unit_f32().mul_add(2.0_f32, -1.0_f32)
    }

    pub const fn derive_event_seed(
        base_seed: u64,
        event_index: u64,
        channel: u8,
        pitch: u8,
    ) -> u64 {
        let base = if base_seed == 0 {
            DEFAULT_XORSHIFT_SEED
        } else {
            base_seed
        };
        let meta = ((channel as u64) << 8) | (pitch as u64);
        let mut z = base
            .wrapping_add(event_index.wrapping_mul(0x9E37_79B9_7F4A_7C15))
            .wrapping_add(meta.wrapping_mul(0xBF58_476D_1CE4_E5B9));
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let mixed = z ^ (z >> 31);
        if mixed == 0 {
            DEFAULT_XORSHIFT_SEED
        } else {
            mixed
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeRange {
    min: i64,
    max: i64,
}

impl TimeRange {
    pub const fn new(min: i64, max: i64) -> Result<Self, HumanizeError> {
        if min > max {
            Err(HumanizeError::InvalidTimeRange { min, max })
        } else {
            Ok(Self { min, max })
        }
    }

    pub const fn min(self) -> i64 {
        self.min
    }

    pub const fn max(self) -> i64 {
        self.max
    }

    pub const fn clamp(self, value: i64) -> i64 {
        if value < self.min {
            self.min
        } else if value > self.max {
            self.max
        } else {
            value
        }
    }

    pub const fn clamp_i128(self, value: i128) -> i64 {
        let min_wide = self.min as i128;
        let max_wide = self.max as i128;
        if value < min_wide {
            self.min
        } else if value > max_wide {
            self.max
        } else {
            value as i64
        }
    }

    pub const fn contains(self, value: i64) -> bool {
        value >= self.min && value <= self.max
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityRange {
    min: u8,
    max: u8,
}

impl VelocityRange {
    pub const fn new(min: u8, max: u8) -> Result<Self, HumanizeError> {
        if min < MIDI_VELOCITY_MIN || max > MIDI_VELOCITY_MAX || min > max {
            Err(HumanizeError::InvalidVelocityRange { min, max })
        } else {
            Ok(Self { min, max })
        }
    }

    pub const fn min(self) -> u8 {
        self.min
    }

    pub const fn max(self) -> u8 {
        self.max
    }

    pub const fn clamp(self, velocity: u8) -> u8 {
        if velocity == 0 {
            0
        } else if velocity < self.min {
            self.min
        } else if velocity > self.max {
            self.max
        } else {
            velocity
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiEvent {
    pub timestamp: i64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub duration: u64,
}

impl MidiEvent {
    pub const fn note_on(
        timestamp: i64,
        channel: u8,
        pitch: u8,
        velocity: u8,
        duration: u64,
    ) -> Self {
        Self {
            timestamp,
            channel,
            pitch,
            velocity,
            duration,
        }
    }

    pub const fn note_off(timestamp: i64, channel: u8, pitch: u8) -> Self {
        Self {
            timestamp,
            channel,
            pitch,
            velocity: 0,
            duration: 0,
        }
    }

    pub const fn is_note_on(self) -> bool {
        self.velocity > 0
    }

    pub const fn validate(self) -> Result<Self, HumanizeError> {
        if self.channel > MIDI_CHANNEL_MAX {
            Err(HumanizeError::InvalidChannel {
                channel: self.channel,
            })
        } else if self.pitch > MIDI_PITCH_MAX {
            Err(HumanizeError::InvalidPitch { pitch: self.pitch })
        } else {
            Ok(self)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HumanizeMode {
    DeterministicPerEvent,
    SequentialStream,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HumanizeConfig {
    pub seed: u64,
    pub timing_jitter_max: u32,
    pub micro_shift: i64,
    pub velocity_jitter_max: u8,
    pub velocity_bias: i16,
    pub intensity: f32,
    pub swing_ratio: f32,
    pub grid_quantum: u64,
    pub time_range: TimeRange,
    pub velocity_range: VelocityRange,
    pub mode: HumanizeMode,
}

impl HumanizeConfig {
    pub fn validate(&self) -> Result<(), HumanizeError> {
        if self.seed == 0 {
            return Err(HumanizeError::InvalidSeed);
        }
        if self.time_range.min > self.time_range.max {
            return Err(HumanizeError::InvalidTimeRange {
                min: self.time_range.min,
                max: self.time_range.max,
            });
        }
        if self.velocity_range.min < MIDI_VELOCITY_MIN
            || self.velocity_range.max > MIDI_VELOCITY_MAX
            || self.velocity_range.min > self.velocity_range.max
        {
            return Err(HumanizeError::InvalidVelocityRange {
                min: self.velocity_range.min,
                max: self.velocity_range.max,
            });
        }
        if self.timing_jitter_max > MAX_TIMING_JITTER {
            return Err(HumanizeError::InvalidTimingJitter {
                value: self.timing_jitter_max,
            });
        }
        if self.velocity_jitter_max > MIDI_VELOCITY_MAX {
            return Err(HumanizeError::InvalidVelocityJitter {
                value: self.velocity_jitter_max,
            });
        }
        if self.velocity_bias < -MAX_VELOCITY_BIAS || self.velocity_bias > MAX_VELOCITY_BIAS {
            return Err(HumanizeError::InvalidVelocityBias {
                value: self.velocity_bias,
            });
        }
        if !self.intensity.is_finite() || self.intensity < 0.0_f32 || self.intensity > 1.0_f32 {
            return Err(HumanizeError::InvalidIntensity {
                bits: self.intensity.to_bits(),
            });
        }
        if !self.swing_ratio.is_finite()
            || self.swing_ratio < SWING_RATIO_MIN
            || self.swing_ratio > SWING_RATIO_MAX
        {
            return Err(HumanizeError::InvalidSwingRatio {
                bits: self.swing_ratio.to_bits(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanizeSampleStats {
    pub processed_events: usize,
    pub clamped_time_events: usize,
    pub clamped_velocity_events: usize,
    pub note_off_preserved: usize,
    pub max_abs_time_delta: u64,
    pub max_abs_velocity_delta: u8,
}

impl HumanizeSampleStats {
    pub const fn empty() -> Self {
        Self {
            processed_events: 0,
            clamped_time_events: 0,
            clamped_velocity_events: 0,
            note_off_preserved: 0,
            max_abs_time_delta: 0,
            max_abs_velocity_delta: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidiHumanizeDsp {
    config: HumanizeConfig,
    rng: Xorshift64,
    events_processed: u64,
}

impl MidiHumanizeDsp {
    pub fn new(config: HumanizeConfig) -> Result<Self, HumanizeError> {
        config.validate()?;
        let rng = Xorshift64::from_nonzero_seed(config.seed)?;
        Ok(Self {
            config,
            rng,
            events_processed: 0,
        })
    }

    pub const fn config(&self) -> &HumanizeConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: HumanizeConfig) -> Result<(), HumanizeError> {
        config.validate()?;
        self.config = config;
        self.rng = Xorshift64::from_nonzero_seed(config.seed)?;
        self.events_processed = 0;
        Ok(())
    }

    pub const fn reset(&mut self) {
        self.rng.reset(self.config.seed);
        self.events_processed = 0;
    }

    pub const fn events_processed(&self) -> u64 {
        self.events_processed
    }

    pub const fn rng_state(&self) -> u64 {
        self.rng.state()
    }

    pub fn compute_swing_offset(&self, timestamp: i64) -> i64 {
        compute_swing_offset_for_config(&self.config, timestamp)
    }

    pub fn process_event(&mut self, event: MidiEvent) -> MidiEvent {
        let index = self.events_processed;
        self.events_processed = self.events_processed.wrapping_add(1);
        match self.config.mode {
            HumanizeMode::DeterministicPerEvent => {
                let mut event_rng = Xorshift64::new(Xorshift64::derive_event_seed(
                    self.config.seed,
                    index,
                    event.channel,
                    event.pitch,
                ));
                apply_event_with_rng(&self.config, event, &mut event_rng).0
            }
            HumanizeMode::SequentialStream => {
                apply_event_with_rng(&self.config, event, &mut self.rng).0
            }
        }
    }

    pub fn process_in_place(&mut self, events: &mut [MidiEvent]) -> HumanizeSampleStats {
        let mut stats = HumanizeSampleStats::empty();
        for slot in events.iter_mut() {
            let input = *slot;
            let index = self.events_processed;
            self.events_processed = self.events_processed.wrapping_add(1);
            let (output, time_clamped, vel_clamped) = match self.config.mode {
                HumanizeMode::DeterministicPerEvent => {
                    let mut event_rng = Xorshift64::new(Xorshift64::derive_event_seed(
                        self.config.seed,
                        index,
                        input.channel,
                        input.pitch,
                    ));
                    apply_event_with_rng(&self.config, input, &mut event_rng)
                }
                HumanizeMode::SequentialStream => {
                    apply_event_with_rng(&self.config, input, &mut self.rng)
                }
            };
            *slot = output;
            accumulate_stats(&mut stats, input, output, time_clamped, vel_clamped);
        }
        stats
    }

    pub fn process_into(
        &mut self,
        input: &[MidiEvent],
        output: &mut [MidiEvent],
    ) -> Result<HumanizeSampleStats, HumanizeError> {
        if output.len() < input.len() {
            return Err(HumanizeError::InvalidOutputCapacity {
                required: input.len(),
                available: output.len(),
            });
        }
        let mut stats = HumanizeSampleStats::empty();
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            let ev = *src;
            let index = self.events_processed;
            self.events_processed = self.events_processed.wrapping_add(1);
            let (processed, time_clamped, vel_clamped) = match self.config.mode {
                HumanizeMode::DeterministicPerEvent => {
                    let mut event_rng = Xorshift64::new(Xorshift64::derive_event_seed(
                        self.config.seed,
                        index,
                        ev.channel,
                        ev.pitch,
                    ));
                    apply_event_with_rng(&self.config, ev, &mut event_rng)
                }
                HumanizeMode::SequentialStream => {
                    apply_event_with_rng(&self.config, ev, &mut self.rng)
                }
            };
            *dst = processed;
            accumulate_stats(&mut stats, ev, processed, time_clamped, vel_clamped);
        }
        Ok(stats)
    }

    pub fn preview_event(config: &HumanizeConfig, event: MidiEvent, event_index: u64) -> MidiEvent {
        let mut event_rng = Xorshift64::new(Xorshift64::derive_event_seed(
            config.seed,
            event_index,
            event.channel,
            event.pitch,
        ));
        apply_event_with_rng(config, event, &mut event_rng).0
    }
}

pub const fn shift_event_clamped(event: MidiEvent, delta: i64, range: TimeRange) -> MidiEvent {
    let shifted = (event.timestamp as i128) + (delta as i128);
    MidiEvent {
        timestamp: range.clamp_i128(shifted),
        channel: event.channel,
        pitch: event.pitch,
        velocity: event.velocity,
        duration: event.duration,
    }
}

pub fn apply_micro_shift_in_place(events: &mut [MidiEvent], delta: i64, range: TimeRange) -> usize {
    let mut clamped_count = 0usize;
    for slot in events.iter_mut() {
        let wide = (slot.timestamp as i128) + (delta as i128);
        let clamped = range.clamp_i128(wide);
        if (clamped as i128) != wide {
            clamped_count = clamped_count.saturating_add(1);
        }
        slot.timestamp = clamped;
    }
    clamped_count
}

fn compute_swing_offset_for_config(config: &HumanizeConfig, timestamp: i64) -> i64 {
    if config.grid_quantum == 0 {
        return 0;
    }
    let excess = config.swing_ratio - SWING_RATIO_MIN;
    if excess <= 0.0_f32 {
        return 0;
    }
    let pair = (config.grid_quantum as i128).saturating_mul(2);
    if pair <= 0 {
        return 0;
    }
    let rem = (timestamp as i128).rem_euclid(pair);
    let q = config.grid_quantum as i128;
    let half_q = q / 2;
    let dist_from_offbeat = (rem - q).abs();
    if dist_from_offbeat <= half_q {
        let raw = (pair as f64) * (excess as f64) * (config.intensity as f64);
        round_f64_to_i64(raw)
    } else {
        0
    }
}

fn apply_event_with_rng(
    config: &HumanizeConfig,
    event: MidiEvent,
    rng: &mut Xorshift64,
) -> (MidiEvent, bool, bool) {
    let timing_raw = rng.next_i64_in_range(config.timing_jitter_max);
    let timing_scaled = round_f64_to_i64((timing_raw as f64) * (config.intensity as f64));
    let swing_offset = compute_swing_offset_for_config(config, event.timestamp);
    let total_delta = (config.micro_shift as i128)
        .saturating_add(timing_scaled as i128)
        .saturating_add(swing_offset as i128);
    let shifted_wide = (event.timestamp as i128).saturating_add(total_delta);
    let clamped_time = config.time_range.clamp_i128(shifted_wide);
    let time_was_clamped = (clamped_time as i128) != shifted_wide;

    let (next_velocity, vel_was_clamped) = if event.is_note_on() {
        let jitter_raw = rng.next_i32_in_range(config.velocity_jitter_max);
        let jitter_scaled = round_f64_to_i64((jitter_raw as f64) * (config.intensity as f64));
        let bias_scaled =
            round_f64_to_i64((config.velocity_bias as f64) * (config.intensity as f64));
        let candidate = (event.velocity as i64)
            .saturating_add(jitter_scaled)
            .saturating_add(bias_scaled);
        let clamped_i64 = if candidate < (config.velocity_range.min as i64) {
            config.velocity_range.min as i64
        } else if candidate > (config.velocity_range.max as i64) {
            config.velocity_range.max as i64
        } else {
            candidate
        };
        (clamped_i64 as u8, clamped_i64 != candidate)
    } else {
        let _ = rng.next_u64();
        (0u8, false)
    };

    let output = MidiEvent {
        timestamp: clamped_time,
        channel: event.channel,
        pitch: event.pitch,
        velocity: next_velocity,
        duration: event.duration,
    };
    (output, time_was_clamped, vel_was_clamped)
}

fn accumulate_stats(
    stats: &mut HumanizeSampleStats,
    input: MidiEvent,
    output: MidiEvent,
    time_clamped: bool,
    vel_clamped: bool,
) {
    stats.processed_events = stats.processed_events.saturating_add(1);
    if time_clamped {
        stats.clamped_time_events = stats.clamped_time_events.saturating_add(1);
    }
    if vel_clamped {
        stats.clamped_velocity_events = stats.clamped_velocity_events.saturating_add(1);
    }
    if !input.is_note_on() && !output.is_note_on() {
        stats.note_off_preserved = stats.note_off_preserved.saturating_add(1);
    }
    let time_delta = ((output.timestamp as i128) - (input.timestamp as i128)).unsigned_abs() as u64;
    if time_delta > stats.max_abs_time_delta {
        stats.max_abs_time_delta = time_delta;
    }
    let vel_delta = output.velocity.abs_diff(input.velocity);
    if vel_delta > stats.max_abs_velocity_delta {
        stats.max_abs_velocity_delta = vel_delta;
    }
}

fn round_f64_to_i64(value: f64) -> i64 {
    if !value.is_finite() {
        return 0;
    }
    let adjusted = if value >= 0.0_f64 {
        value + 0.5_f64
    } else {
        value - 0.5_f64
    };
    if adjusted >= (i64::MAX as f64) {
        i64::MAX
    } else if adjusted <= (i64::MIN as f64) {
        i64::MIN
    } else {
        adjusted as i64
    }
}

#[cfg(test)]
mod tests;
