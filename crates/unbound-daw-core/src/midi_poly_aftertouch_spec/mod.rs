use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const MAX_MIDI_CHANNEL: u8 = 15;
pub const MAX_MIDI_NOTE: u8 = 127;
pub const MAX_MIDI_PRESSURE: u8 = 127;
pub const CURVE_LUT_POINTS: usize = 128;
pub const DEFAULT_DEADZONE: f64 = 0.02;
pub const DEFAULT_INPUT_CEILING: f64 = 0.98;
pub const DEFAULT_OUTPUT_CEILING: f64 = 1.0;
pub const DEFAULT_ATTACK_MS: f64 = 5.0;
pub const DEFAULT_RELEASE_MS: f64 = 40.0;
pub const MIN_CURVE_EXPONENT: f64 = 0.1;
pub const MAX_CURVE_EXPONENT: f64 = 10.0;
pub const ENVELOPE_EPSILON: f64 = 1e-6;

#[derive(Debug, Clone, PartialEq)]
pub enum PolyAftertouchError {
    InvalidChannel { channel: u8 },
    InvalidNote { note: u8 },
    InvalidPressureByte { value: u8 },
    InvalidNormalizedPressure { value: f64 },
    InvalidDeadzone { value: f64 },
    InvalidInputCeiling { value: f64, deadzone: f64 },
    InvalidOutputCeiling { value: f64 },
    InvalidCurveExponent { exponent: f64 },
    InvalidSmoothingTimeMs { label: &'static str, value_ms: f64 },
    InvalidDeltaTime { dt_ms: f64 },
}

impl fmt::Display for PolyAftertouchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "无效的 MIDI 通道：{channel}，允许范围为 0..=15")
            }
            Self::InvalidNote { note } => {
                write!(f, "无效的 MIDI 音符编号：{note}，允许范围为 0..=127")
            }
            Self::InvalidPressureByte { value } => {
                write!(f, "无效的触后压力字节值：{value}，允许范围为 0..=127")
            }
            Self::InvalidNormalizedPressure { value } => {
                write!(
                    f,
                    "无效的归一化压力值：{value}，必须为 0.0..=1.0 内的有限数值"
                )
            }
            Self::InvalidDeadzone { value } => {
                write!(
                    f,
                    "无效的死区阈值：{value}，必须为大于等于 0.0 且小于 1.0 的有限数值"
                )
            }
            Self::InvalidInputCeiling { value, deadzone } => {
                write!(
                    f,
                    "无效的输入上限钳位值：{value}，必须为有限数值且严格大于死区阈值 {deadzone} 且不超过 1.0"
                )
            }
            Self::InvalidOutputCeiling { value } => {
                write!(
                    f,
                    "无效的输出上限钳位值：{value}，必须为大于 0.0 且不超过 1.0 的有限数值"
                )
            }
            Self::InvalidCurveExponent { exponent } => {
                write!(
                    f,
                    "无效的曲线指数：{exponent}，必须为 0.1..=10.0 内的有限数值"
                )
            }
            Self::InvalidSmoothingTimeMs { label, value_ms } => {
                write!(
                    f,
                    "无效的{label}时间：{value_ms} 毫秒，必须为大于等于 0.0 的有限数值"
                )
            }
            Self::InvalidDeltaTime { dt_ms } => {
                write!(
                    f,
                    "无效的时间步长：{dt_ms} 毫秒，必须为大于等于 0.0 的有限数值"
                )
            }
        }
    }
}

impl Error for PolyAftertouchError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PressureCurveKind {
    Linear,
    Convex { exponent: f64 },
    Concave { exponent: f64 },
    SCurve { steepness: f64 },
}

impl PressureCurveKind {
    pub fn validate(&self) -> Result<(), PolyAftertouchError> {
        match *self {
            Self::Linear => Ok(()),
            Self::Convex { exponent }
            | Self::Concave { exponent }
            | Self::SCurve {
                steepness: exponent,
            } => {
                if !exponent.is_finite()
                    || !(MIN_CURVE_EXPONENT..=MAX_CURVE_EXPONENT).contains(&exponent)
                {
                    return Err(PolyAftertouchError::InvalidCurveExponent { exponent });
                }
                Ok(())
            }
        }
    }

    pub fn shape(&self, normalized: f64) -> Result<f64, PolyAftertouchError> {
        self.validate()?;
        if !normalized.is_finite() || !(0.0..=1.0).contains(&normalized) {
            return Err(PolyAftertouchError::InvalidNormalizedPressure { value: normalized });
        }
        let shaped = match *self {
            Self::Linear => normalized,
            Self::Convex { exponent } => normalized.powf(exponent),
            Self::Concave { exponent } => 1.0 - (1.0 - normalized).powf(exponent),
            Self::SCurve { steepness } => {
                if normalized <= 0.0 {
                    0.0
                } else if normalized >= 1.0 {
                    1.0
                } else if normalized < 0.5 {
                    0.5 * (2.0 * normalized).powf(steepness)
                } else {
                    1.0 - 0.5 * (2.0 * (1.0 - normalized)).powf(steepness)
                }
            }
        };
        Ok(shaped.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PressureCurveConfig {
    pub curve: PressureCurveKind,
    pub deadzone: f64,
    pub input_ceiling: f64,
    pub output_ceiling: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
}

impl Default for PressureCurveConfig {
    fn default() -> Self {
        Self {
            curve: PressureCurveKind::Linear,
            deadzone: DEFAULT_DEADZONE,
            input_ceiling: DEFAULT_INPUT_CEILING,
            output_ceiling: DEFAULT_OUTPUT_CEILING,
            attack_ms: DEFAULT_ATTACK_MS,
            release_ms: DEFAULT_RELEASE_MS,
        }
    }
}

impl PressureCurveConfig {
    pub fn new(
        curve: PressureCurveKind,
        deadzone: f64,
        input_ceiling: f64,
        output_ceiling: f64,
        attack_ms: f64,
        release_ms: f64,
    ) -> Result<Self, PolyAftertouchError> {
        let cfg = Self {
            curve,
            deadzone,
            input_ceiling,
            output_ceiling,
            attack_ms,
            release_ms,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), PolyAftertouchError> {
        self.curve.validate()?;
        if !self.deadzone.is_finite() || self.deadzone < 0.0 || self.deadzone >= 1.0 {
            return Err(PolyAftertouchError::InvalidDeadzone {
                value: self.deadzone,
            });
        }
        if !self.input_ceiling.is_finite()
            || self.input_ceiling <= self.deadzone
            || self.input_ceiling > 1.0
        {
            return Err(PolyAftertouchError::InvalidInputCeiling {
                value: self.input_ceiling,
                deadzone: self.deadzone,
            });
        }
        if !self.output_ceiling.is_finite()
            || self.output_ceiling <= 0.0
            || self.output_ceiling > 1.0
        {
            return Err(PolyAftertouchError::InvalidOutputCeiling {
                value: self.output_ceiling,
            });
        }
        if !self.attack_ms.is_finite() || self.attack_ms < 0.0 {
            return Err(PolyAftertouchError::InvalidSmoothingTimeMs {
                label: "起音平滑",
                value_ms: self.attack_ms,
            });
        }
        if !self.release_ms.is_finite() || self.release_ms < 0.0 {
            return Err(PolyAftertouchError::InvalidSmoothingTimeMs {
                label: "释音平滑",
                value_ms: self.release_ms,
            });
        }
        Ok(())
    }

    pub fn map_normalized(&self, raw: f64) -> Result<f64, PolyAftertouchError> {
        self.validate()?;
        if !raw.is_finite() || !(0.0..=1.0).contains(&raw) {
            return Err(PolyAftertouchError::InvalidNormalizedPressure { value: raw });
        }
        if raw <= self.deadzone {
            return Ok(0.0);
        }
        let span = self.input_ceiling - self.deadzone;
        let scaled = ((raw - self.deadzone) / span).clamp(0.0, 1.0);
        let shaped = self.curve.shape(scaled)?;
        Ok((shaped * self.output_ceiling).clamp(0.0, self.output_ceiling))
    }

    pub fn map_midi_byte(&self, value: u8) -> Result<f64, PolyAftertouchError> {
        let normalized = midi_byte_to_normalized(value)?;
        self.map_normalized(normalized)
    }

    pub fn build_lut(&self) -> Result<[f64; CURVE_LUT_POINTS], PolyAftertouchError> {
        self.validate()?;
        let mut lut = [0.0_f64; CURVE_LUT_POINTS];
        for (idx, slot) in lut.iter_mut().enumerate() {
            let value = u8::try_from(idx).map_err(|_| PolyAftertouchError::InvalidNote {
                note: MAX_MIDI_NOTE,
            })?;
            *slot = self.map_midi_byte(value)?;
        }
        Ok(lut)
    }
}

pub fn midi_byte_to_normalized(value: u8) -> Result<f64, PolyAftertouchError> {
    if value > MAX_MIDI_PRESSURE {
        return Err(PolyAftertouchError::InvalidPressureByte { value });
    }
    Ok(f64::from(value) / f64::from(MAX_MIDI_PRESSURE))
}

pub fn normalized_to_midi_byte(value: f64) -> Result<u8, PolyAftertouchError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(PolyAftertouchError::InvalidNormalizedPressure { value });
    }
    let scaled = (value * f64::from(MAX_MIDI_PRESSURE)).round();
    Ok(scaled.clamp(0.0, f64::from(MAX_MIDI_PRESSURE)) as u8)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelPressureFallbackMode {
    Max,
    Average,
    LastUpdated,
    WeightedLatest,
}

impl ChannelPressureFallbackMode {
    fn tag(self) -> u8 {
        match self {
            Self::Max => 1,
            Self::Average => 2,
            Self::LastUpdated => 3,
            Self::WeightedLatest => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NotePressureEnvelope {
    pub note: u8,
    pub active: bool,
    pub raw_input: f64,
    pub target_mapped: f64,
    pub smoothed: f64,
    pub update_seq: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NotePressureSnapshot {
    pub note: u8,
    pub active: bool,
    pub raw_input: f64,
    pub target_mapped: f64,
    pub smoothed: f64,
    pub midi_value: u8,
    pub update_seq: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolyAftertouchSnapshot {
    pub channel: u8,
    pub tick_seq: u64,
    pub fallback_mode: ChannelPressureFallbackMode,
    pub channel_pressure: f64,
    pub channel_pressure_midi: u8,
    pub active_note_count: usize,
    pub notes: Vec<NotePressureSnapshot>,
}

impl PolyAftertouchSnapshot {
    pub fn fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        fn_mix_u8(&mut hash, self.channel);
        fn_mix_u64(&mut hash, self.tick_seq);
        fn_mix_u8(&mut hash, self.fallback_mode.tag());
        fn_mix_u64(&mut hash, self.channel_pressure.to_bits());
        fn_mix_u8(&mut hash, self.channel_pressure_midi);
        fn_mix_u64(&mut hash, self.active_note_count as u64);
        for item in &self.notes {
            fn_mix_u8(&mut hash, item.note);
            fn_mix_u8(&mut hash, u8::from(item.active));
            fn_mix_u64(&mut hash, item.raw_input.to_bits());
            fn_mix_u64(&mut hash, item.target_mapped.to_bits());
            fn_mix_u64(&mut hash, item.smoothed.to_bits());
            fn_mix_u8(&mut hash, item.midi_value);
            fn_mix_u64(&mut hash, item.update_seq);
        }
        hash
    }
}

fn fn_mix_u8(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(0x100000001b3);
}

fn fn_mix_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        fn_mix_u8(hash, byte);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolyAftertouchProcessor {
    channel: u8,
    config: PressureCurveConfig,
    envelopes: BTreeMap<u8, NotePressureEnvelope>,
    update_counter: u64,
    tick_seq: u64,
}

impl PolyAftertouchProcessor {
    pub fn new(channel: u8, config: PressureCurveConfig) -> Result<Self, PolyAftertouchError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(PolyAftertouchError::InvalidChannel { channel });
        }
        config.validate()?;
        Ok(Self {
            channel,
            config,
            envelopes: BTreeMap::new(),
            update_counter: 0,
            tick_seq: 0,
        })
    }

    pub fn channel(&self) -> u8 {
        self.channel
    }

    pub fn config(&self) -> PressureCurveConfig {
        self.config
    }

    pub fn set_config(&mut self, config: PressureCurveConfig) -> Result<(), PolyAftertouchError> {
        config.validate()?;
        self.config = config;
        for env in self.envelopes.values_mut() {
            env.target_mapped = self.config.map_normalized(env.raw_input)?;
        }
        Ok(())
    }

    pub fn set_note_pressure(
        &mut self,
        note: u8,
        raw_pressure: f64,
    ) -> Result<f64, PolyAftertouchError> {
        validate_note(note)?;
        let mapped = self.config.map_normalized(raw_pressure)?;
        self.update_counter = self.update_counter.saturating_add(1);
        let seq = self.update_counter;
        if let Some(env) = self.envelopes.get_mut(&note) {
            env.active = true;
            env.raw_input = raw_pressure;
            env.target_mapped = mapped;
            env.update_seq = seq;
        } else {
            self.envelopes.insert(
                note,
                NotePressureEnvelope {
                    note,
                    active: true,
                    raw_input: raw_pressure,
                    target_mapped: mapped,
                    smoothed: 0.0,
                    update_seq: seq,
                },
            );
        }
        Ok(mapped)
    }

    pub fn set_note_pressure_midi(
        &mut self,
        note: u8,
        value: u8,
    ) -> Result<u8, PolyAftertouchError> {
        let normalized = midi_byte_to_normalized(value)?;
        let mapped = self.set_note_pressure(note, normalized)?;
        normalized_to_midi_byte(mapped)
    }

    pub fn note_off(&mut self, note: u8) -> Result<(), PolyAftertouchError> {
        validate_note(note)?;
        if let Some(env) = self.envelopes.get_mut(&note) {
            env.active = false;
            env.raw_input = 0.0;
            env.target_mapped = 0.0;
        }
        Ok(())
    }

    pub fn advance(&mut self, dt_ms: f64) -> Result<(), PolyAftertouchError> {
        if !dt_ms.is_finite() || dt_ms < 0.0 {
            return Err(PolyAftertouchError::InvalidDeltaTime { dt_ms });
        }
        self.tick_seq = self.tick_seq.saturating_add(1);
        let mut to_remove = Vec::new();
        for (&note, env) in &mut self.envelopes {
            let tau = if env.target_mapped > env.smoothed {
                self.config.attack_ms
            } else {
                self.config.release_ms
            };
            if tau == 0.0 {
                env.smoothed = env.target_mapped;
            } else if dt_ms > 0.0 {
                let coeff = 1.0 - (-dt_ms / tau).exp();
                env.smoothed += (env.target_mapped - env.smoothed) * coeff;
            }
            env.smoothed = env.smoothed.clamp(0.0, self.config.output_ceiling);
            if !env.active && env.target_mapped == 0.0 && env.smoothed <= ENVELOPE_EPSILON {
                env.smoothed = 0.0;
                to_remove.push(note);
            }
        }
        for note in to_remove {
            self.envelopes.remove(&note);
        }
        Ok(())
    }

    pub fn note_pressure(&self, note: u8) -> Result<f64, PolyAftertouchError> {
        validate_note(note)?;
        Ok(self.envelopes.get(&note).map_or(0.0, |env| env.smoothed))
    }

    pub fn note_pressure_midi(&self, note: u8) -> Result<u8, PolyAftertouchError> {
        let value = self.note_pressure(note)?;
        normalized_to_midi_byte(value)
    }

    pub fn channel_pressure(&self, mode: ChannelPressureFallbackMode) -> f64 {
        if self.envelopes.is_empty() {
            return 0.0;
        }
        match mode {
            ChannelPressureFallbackMode::Max => self
                .envelopes
                .values()
                .map(|env| env.smoothed)
                .fold(0.0_f64, f64::max),
            ChannelPressureFallbackMode::Average => {
                let mut sum = 0.0_f64;
                let mut count = 0_usize;
                for env in self.envelopes.values() {
                    if env.active || env.smoothed > ENVELOPE_EPSILON {
                        sum += env.smoothed;
                        count += 1;
                    }
                }
                if count == 0 {
                    0.0
                } else {
                    (sum / (count as f64)).clamp(0.0, self.config.output_ceiling)
                }
            }
            ChannelPressureFallbackMode::LastUpdated => self
                .envelopes
                .values()
                .max_by_key(|env| (env.update_seq, env.note))
                .map_or(0.0, |env| env.smoothed),
            ChannelPressureFallbackMode::WeightedLatest => {
                let max_val = self
                    .envelopes
                    .values()
                    .map(|env| env.smoothed)
                    .fold(0.0_f64, f64::max);
                let latest_val = self
                    .envelopes
                    .values()
                    .max_by_key(|env| (env.update_seq, env.note))
                    .map_or(0.0, |env| env.smoothed);
                (latest_val * 0.7 + max_val * 0.3).clamp(0.0, self.config.output_ceiling)
            }
        }
    }

    pub fn channel_pressure_midi(&self, mode: ChannelPressureFallbackMode) -> u8 {
        let value = self.channel_pressure(mode);
        (value * f64::from(MAX_MIDI_PRESSURE))
            .round()
            .clamp(0.0, f64::from(MAX_MIDI_PRESSURE)) as u8
    }

    pub fn snapshot(&self, mode: ChannelPressureFallbackMode) -> PolyAftertouchSnapshot {
        let channel_pressure = self.channel_pressure(mode);
        let channel_pressure_midi = (channel_pressure * f64::from(MAX_MIDI_PRESSURE))
            .round()
            .clamp(0.0, f64::from(MAX_MIDI_PRESSURE)) as u8;
        let mut active_note_count = 0_usize;
        let mut notes = Vec::with_capacity(self.envelopes.len());
        for env in self.envelopes.values() {
            if env.active {
                active_note_count += 1;
            }
            let midi_value = (env.smoothed * f64::from(MAX_MIDI_PRESSURE))
                .round()
                .clamp(0.0, f64::from(MAX_MIDI_PRESSURE)) as u8;
            notes.push(NotePressureSnapshot {
                note: env.note,
                active: env.active,
                raw_input: env.raw_input,
                target_mapped: env.target_mapped,
                smoothed: env.smoothed,
                midi_value,
                update_seq: env.update_seq,
            });
        }
        PolyAftertouchSnapshot {
            channel: self.channel,
            tick_seq: self.tick_seq,
            fallback_mode: mode,
            channel_pressure,
            channel_pressure_midi,
            active_note_count,
            notes,
        }
    }

    pub fn reset(&mut self) {
        self.envelopes.clear();
        self.update_counter = 0;
        self.tick_seq = 0;
    }
}

fn validate_note(note: u8) -> Result<(), PolyAftertouchError> {
    if note > MAX_MIDI_NOTE {
        return Err(PolyAftertouchError::InvalidNote { note });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
