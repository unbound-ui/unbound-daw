use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIDI_CHANNEL_COUNT: usize = 16;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_PRESSURE_VALUE: u8 = 127;
const MAX_DEADZONE_THRESHOLD: u8 = 126;
const MAX_TIME_CONSTANT_MS: f64 = 10_000.0;
const MAX_ROUTES_PER_CHANNEL: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MonoAftertouchError {
    InvalidChannel {
        channel: u8,
    },
    InvalidPressure {
        value: u8,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTimeConstant,
    InvalidDeadzone {
        threshold: u8,
    },
    InvalidMaxOutput {
        threshold: u8,
        max_output: u8,
    },
    InvalidTargetName,
    InvalidDepth,
    DuplicateRoute {
        channel: u8,
        target: String,
    },
    EmptyRouteTable,
    RouteLimitExceeded {
        channel: u8,
        count: usize,
        limit: usize,
    },
}

impl fmt::Display for MonoAftertouchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道编号超出有效范围（0..=15）：{channel}")
            }
            Self::InvalidPressure { value } => {
                write!(f, "通道压力值超出有效范围（0..=127）：{value}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率必须大于 0 Hz：{sample_rate_hz}")
            }
            Self::InvalidTimeConstant => {
                write!(f, "平滑时间常数必须为 0.0..=10000.0 毫秒范围内的有限浮点数")
            }
            Self::InvalidDeadzone { threshold } => {
                write!(f, "死区起步阈值超出有效范围（0..=126）：{threshold}")
            }
            Self::InvalidMaxOutput {
                threshold,
                max_output,
            } => {
                write!(
                    f,
                    "死区归一化上限 {max_output} 必须大于阈值 {threshold} 且不超过 127"
                )
            }
            Self::InvalidTargetName => {
                write!(f, "调制目标名称不能为空且不能包含首尾空白")
            }
            Self::InvalidDepth => {
                write!(f, "调制深度必须为 -1.0..=1.0 范围内的有限浮点数")
            }
            Self::DuplicateRoute { channel, target } => {
                write!(f, "通道 {channel} 已存在指向目标「{target}」的调制路由")
            }
            Self::EmptyRouteTable => {
                write!(f, "调制路由表不能为空")
            }
            Self::RouteLimitExceeded {
                channel,
                count,
                limit,
            } => {
                write!(f, "通道 {channel} 的调制路由数量 {count} 超过上限 {limit}")
            }
        }
    }
}

impl std::error::Error for MonoAftertouchError {}

pub fn validate_channel(channel: u8) -> Result<u8, MonoAftertouchError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(MonoAftertouchError::InvalidChannel { channel });
    }
    Ok(channel)
}

pub fn validate_pressure(value: u8) -> Result<u8, MonoAftertouchError> {
    if value > MAX_PRESSURE_VALUE {
        return Err(MonoAftertouchError::InvalidPressure { value });
    }
    Ok(value)
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<u32, MonoAftertouchError> {
    if sample_rate_hz == 0 {
        return Err(MonoAftertouchError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(sample_rate_hz)
}

pub fn validate_time_constant_ms(time_constant_ms: f64) -> Result<f64, MonoAftertouchError> {
    if !time_constant_ms.is_finite()
        || time_constant_ms < 0.0
        || time_constant_ms > MAX_TIME_CONSTANT_MS
    {
        return Err(MonoAftertouchError::InvalidTimeConstant);
    }
    Ok(time_constant_ms)
}

pub fn validate_deadzone(threshold: u8) -> Result<u8, MonoAftertouchError> {
    if threshold > MAX_DEADZONE_THRESHOLD {
        return Err(MonoAftertouchError::InvalidDeadzone { threshold });
    }
    Ok(threshold)
}

pub fn validate_depth(depth: f64) -> Result<f64, MonoAftertouchError> {
    if !depth.is_finite() || !(-1.0..=1.0).contains(&depth) {
        return Err(MonoAftertouchError::InvalidDepth);
    }
    Ok(depth)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmoothingConfig {
    pub sample_rate_hz: u32,
    pub time_constant_ms: f64,
}

impl SmoothingConfig {
    pub fn new(sample_rate_hz: u32, time_constant_ms: f64) -> Result<Self, MonoAftertouchError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_time_constant_ms(time_constant_ms)?;
        Ok(Self {
            sample_rate_hz,
            time_constant_ms,
        })
    }

    pub fn coefficient(&self) -> f64 {
        if self.time_constant_ms == 0.0 {
            return 1.0;
        }
        let tau_seconds = self.time_constant_ms / 1000.0;
        let samples = (self.sample_rate_hz as f64) * tau_seconds;
        let coeff = 1.0 - (-1.0 / samples).exp();
        coeff.clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeadzoneConfig {
    pub threshold: u8,
    pub max_output: u8,
}

impl DeadzoneConfig {
    pub fn new(threshold: u8, max_output: u8) -> Result<Self, MonoAftertouchError> {
        validate_deadzone(threshold)?;
        if max_output <= threshold || max_output > MAX_PRESSURE_VALUE {
            return Err(MonoAftertouchError::InvalidMaxOutput {
                threshold,
                max_output,
            });
        }
        Ok(Self {
            threshold,
            max_output,
        })
    }

    pub fn apply(&self, pressure: u8) -> Result<f64, MonoAftertouchError> {
        validate_pressure(pressure)?;
        if pressure <= self.threshold {
            return Ok(0.0);
        }
        let capped = pressure.min(self.max_output);
        let span = (self.max_output - self.threshold) as f64;
        let offset = (capped - self.threshold) as f64;
        Ok((offset / span).clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModTarget {
    FilterCutoff,
    VibratoDepth,
    VolumeTremolo,
    WavetablePosition,
    Custom(String),
}

impl ModTarget {
    pub fn canonical_name(&self) -> &str {
        match self {
            Self::FilterCutoff => "filter_cutoff",
            Self::VibratoDepth => "vibrato_depth",
            Self::VolumeTremolo => "volume_tremolo",
            Self::WavetablePosition => "wavetable_position",
            Self::Custom(name) => name.as_str(),
        }
    }

    pub fn validate(&self) -> Result<(), MonoAftertouchError> {
        if let Self::Custom(name) = self {
            if name.is_empty() || name.trim() != name.as_str() {
                return Err(MonoAftertouchError::InvalidTargetName);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModRoute {
    pub channel: u8,
    pub target: ModTarget,
    pub depth: f64,
    pub bipolar: bool,
}

impl ModRoute {
    pub fn new(
        channel: u8,
        target: ModTarget,
        depth: f64,
        bipolar: bool,
    ) -> Result<Self, MonoAftertouchError> {
        validate_channel(channel)?;
        target.validate()?;
        validate_depth(depth)?;
        Ok(Self {
            channel,
            target,
            depth,
            bipolar,
        })
    }

    pub fn evaluate(&self, smoothed_norm: f64) -> f64 {
        let clamped = smoothed_norm.clamp(0.0, 1.0);
        let source = if self.bipolar {
            clamped * 2.0 - 1.0
        } else {
            clamped
        };
        (source * self.depth).clamp(-1.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelPressureEvent {
    pub channel: u8,
    pub pressure: u8,
}

impl ChannelPressureEvent {
    pub fn new(channel: u8, pressure: u8) -> Result<Self, MonoAftertouchError> {
        validate_channel(channel)?;
        validate_pressure(pressure)?;
        Ok(Self { channel, pressure })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonoAftertouchProcessor {
    smoothing: SmoothingConfig,
    deadzone: DeadzoneConfig,
    routes: BTreeMap<u8, Vec<ModRoute>>,
    channel_states: [f64; MIDI_CHANNEL_COUNT],
}

impl MonoAftertouchProcessor {
    pub fn new(
        smoothing: SmoothingConfig,
        deadzone: DeadzoneConfig,
        route_list: Vec<ModRoute>,
    ) -> Result<Self, MonoAftertouchError> {
        validate_sample_rate(smoothing.sample_rate_hz)?;
        validate_time_constant_ms(smoothing.time_constant_ms)?;
        validate_deadzone(deadzone.threshold)?;
        if deadzone.max_output <= deadzone.threshold || deadzone.max_output > MAX_PRESSURE_VALUE {
            return Err(MonoAftertouchError::InvalidMaxOutput {
                threshold: deadzone.threshold,
                max_output: deadzone.max_output,
            });
        }
        if route_list.is_empty() {
            return Err(MonoAftertouchError::EmptyRouteTable);
        }

        let mut routes: BTreeMap<u8, Vec<ModRoute>> = BTreeMap::new();
        let mut seen: BTreeSet<(u8, String)> = BTreeSet::new();

        for route in route_list {
            validate_channel(route.channel)?;
            route.target.validate()?;
            validate_depth(route.depth)?;
            let target_key = route.target.canonical_name().to_owned();
            if !seen.insert((route.channel, target_key.clone())) {
                return Err(MonoAftertouchError::DuplicateRoute {
                    channel: route.channel,
                    target: target_key,
                });
            }
            let entry = routes.entry(route.channel).or_default();
            if entry.len() >= MAX_ROUTES_PER_CHANNEL {
                return Err(MonoAftertouchError::RouteLimitExceeded {
                    channel: route.channel,
                    count: entry.len() + 1,
                    limit: MAX_ROUTES_PER_CHANNEL,
                });
            }
            entry.push(route);
        }

        Ok(Self {
            smoothing,
            deadzone,
            routes,
            channel_states: [0.0; MIDI_CHANNEL_COUNT],
        })
    }

    pub fn process_event(
        &mut self,
        event: ChannelPressureEvent,
    ) -> Result<BTreeMap<String, f64>, MonoAftertouchError> {
        let ch = validate_channel(event.channel)?;
        let normalized = self.deadzone.apply(event.pressure)?;
        let alpha = self.smoothing.coefficient();
        let idx = usize::from(ch);
        let prev = self.channel_states[idx];
        let next = (prev + alpha * (normalized - prev)).clamp(0.0, 1.0);
        self.channel_states[idx] = next;

        let mut outputs = BTreeMap::new();
        if let Some(channel_routes) = self.routes.get(&ch) {
            for route in channel_routes {
                outputs.insert(
                    route.target.canonical_name().to_owned(),
                    route.evaluate(next),
                );
            }
        }
        Ok(outputs)
    }

    pub fn process_batch(
        &mut self,
        events: &[ChannelPressureEvent],
    ) -> Result<Vec<BTreeMap<String, f64>>, MonoAftertouchError> {
        let mut results = Vec::with_capacity(events.len());
        for event in events {
            results.push(self.process_event(*event)?);
        }
        Ok(results)
    }

    pub fn channel_state(&self, channel: u8) -> Result<f64, MonoAftertouchError> {
        let ch = validate_channel(channel)?;
        Ok(self.channel_states[usize::from(ch)])
    }

    pub fn reset_channel(&mut self, channel: u8) -> Result<(), MonoAftertouchError> {
        let ch = validate_channel(channel)?;
        self.channel_states[usize::from(ch)] = 0.0;
        Ok(())
    }

    pub fn reset_all(&mut self) {
        self.channel_states = [0.0; MIDI_CHANNEL_COUNT];
    }

    pub fn routed_channels(&self) -> BTreeSet<u8> {
        self.routes.keys().copied().collect()
    }

    pub fn route_count(&self, channel: u8) -> Result<usize, MonoAftertouchError> {
        let ch = validate_channel(channel)?;
        Ok(self.routes.get(&ch).map_or(0, Vec::len))
    }
}

#[cfg(test)]
mod tests;
