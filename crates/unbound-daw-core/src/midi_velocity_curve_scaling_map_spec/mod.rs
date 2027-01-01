use std::error::Error;
use std::fmt;

const MIDI_VELOCITY_COUNT: usize = 128;
const MIDI_VELOCITY_MAX: u8 = 127;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VelocityCurveKind {
    Linear,
    Exponential { exponent: f64 },
    Logarithmic { strength: f64 },
    SCurve { steepness: f64 },
    Fixed { value: u8 },
    CustomLut([u8; MIDI_VELOCITY_COUNT]),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VelocityCurveError {
    InvalidExponent(f64),
    InvalidLogStrength(f64),
    InvalidSCurveSteepness(f64),
    InvalidFixedVelocity(u8),
    InvalidInputRange { min_in: u8, max_in: u8 },
    InvalidOutputRange { min_out: u8, max_out: u8 },
    InvalidCompressionRatio(f64),
    InvalidBias(f64),
    InvalidDeadzone(u8),
    CustomLutValueOutOfRange { index: usize, value: u8 },
    CustomLutNotMonotonic { index: usize, prev: u8, curr: u8 },
    VelocityOutOfRange(u8),
    InvalidInverseTarget(u8),
}

impl fmt::Display for VelocityCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidExponent(value) => {
                write!(f, "指数参数无效：{value}，必须为大于 0 的有限浮点数")
            }
            Self::InvalidLogStrength(value) => {
                write!(f, "对数强度参数无效：{value}，必须为大于 0 的有限浮点数")
            }
            Self::InvalidSCurveSteepness(value) => {
                write!(
                    f,
                    "S 型曲线陡度参数无效：{value}，必须为大于 0 的有限浮点数"
                )
            }
            Self::InvalidFixedVelocity(value) => {
                write!(f, "固定力度值无效：{value}，必须在 0..=127 范围内")
            }
            Self::InvalidInputRange { min_in, max_in } => {
                write!(
                    f,
                    "输入力度范围无效：min_in={min_in}，max_in={max_in}，需满足 0 <= min_in < max_in <= 127"
                )
            }
            Self::InvalidOutputRange { min_out, max_out } => {
                write!(
                    f,
                    "输出力度范围无效：min_out={min_out}，max_out={max_out}，需满足 0 <= min_out <= max_out <= 127"
                )
            }
            Self::InvalidCompressionRatio(value) => {
                write!(f, "力度压缩比无效：{value}，必须为大于 0 的有限浮点数")
            }
            Self::InvalidBias(value) => {
                write!(
                    f,
                    "力度偏置无效：{value}，必须为 -1.0..=1.0 范围内的有限浮点数"
                )
            }
            Self::InvalidDeadzone(value) => {
                write!(f, "死区阈值无效：{value}，必须在 0..=127 范围内")
            }
            Self::CustomLutValueOutOfRange { index, value } => {
                write!(
                    f,
                    "自定义查找表第 {index} 项力度值 {value} 超出 0..=127 范围"
                )
            }
            Self::CustomLutNotMonotonic { index, prev, curr } => {
                write!(
                    f,
                    "自定义查找表在第 {index} 项处不满足单调非递减：前值 {prev} > 当前值 {curr}"
                )
            }
            Self::VelocityOutOfRange(value) => {
                write!(f, "MIDI 力度值 {value} 超出 0..=127 范围")
            }
            Self::InvalidInverseTarget(value) => {
                write!(f, "反向映射目标力度值 {value} 超出 0..=127 范围")
            }
        }
    }
}

impl Error for VelocityCurveError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelocityScalingConfig {
    pub curve: VelocityCurveKind,
    pub min_in: u8,
    pub max_in: u8,
    pub min_out: u8,
    pub max_out: u8,
    pub compression_ratio: f64,
    pub bias: f64,
    pub deadzone: Option<u8>,
    pub enforce_custom_monotonic: bool,
}

impl Default for VelocityScalingConfig {
    fn default() -> Self {
        Self {
            curve: VelocityCurveKind::Linear,
            min_in: 0,
            max_in: MIDI_VELOCITY_MAX,
            min_out: 0,
            max_out: MIDI_VELOCITY_MAX,
            compression_ratio: 1.0,
            bias: 0.0,
            deadzone: None,
            enforce_custom_monotonic: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiVelocityEvent {
    pub tick: u64,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityScalingMap {
    config: VelocityScalingConfig,
    lut: [u8; MIDI_VELOCITY_COUNT],
    checksum: u64,
}

pub fn validate_custom_lut(
    lut: &[u8; MIDI_VELOCITY_COUNT],
    enforce_monotonic: bool,
) -> Result<(), VelocityCurveError> {
    let mut prev = lut[0];
    if prev > MIDI_VELOCITY_MAX {
        return Err(VelocityCurveError::CustomLutValueOutOfRange {
            index: 0,
            value: prev,
        });
    }
    for (index, &curr) in lut.iter().enumerate().skip(1) {
        if curr > MIDI_VELOCITY_MAX {
            return Err(VelocityCurveError::CustomLutValueOutOfRange { index, value: curr });
        }
        if enforce_monotonic && curr < prev {
            return Err(VelocityCurveError::CustomLutNotMonotonic { index, prev, curr });
        }
        prev = curr;
    }
    Ok(())
}

pub fn validate_config(config: &VelocityScalingConfig) -> Result<(), VelocityCurveError> {
    if config.min_in >= config.max_in || config.max_in > MIDI_VELOCITY_MAX {
        return Err(VelocityCurveError::InvalidInputRange {
            min_in: config.min_in,
            max_in: config.max_in,
        });
    }
    if config.min_out > config.max_out || config.max_out > MIDI_VELOCITY_MAX {
        return Err(VelocityCurveError::InvalidOutputRange {
            min_out: config.min_out,
            max_out: config.max_out,
        });
    }
    if !config.compression_ratio.is_finite() || config.compression_ratio <= 0.0 {
        return Err(VelocityCurveError::InvalidCompressionRatio(
            config.compression_ratio,
        ));
    }
    if !config.bias.is_finite() || !(-1.0..=1.0).contains(&config.bias) {
        return Err(VelocityCurveError::InvalidBias(config.bias));
    }
    if let Some(dz) = config.deadzone
        && dz > MIDI_VELOCITY_MAX
    {
        return Err(VelocityCurveError::InvalidDeadzone(dz));
    }
    match config.curve {
        VelocityCurveKind::Linear => Ok(()),
        VelocityCurveKind::Exponential { exponent } => {
            if !exponent.is_finite() || exponent <= 0.0 {
                return Err(VelocityCurveError::InvalidExponent(exponent));
            }
            Ok(())
        }
        VelocityCurveKind::Logarithmic { strength } => {
            if !strength.is_finite() || strength <= 0.0 {
                return Err(VelocityCurveError::InvalidLogStrength(strength));
            }
            Ok(())
        }
        VelocityCurveKind::SCurve { steepness } => {
            if !steepness.is_finite() || steepness <= 0.0 {
                return Err(VelocityCurveError::InvalidSCurveSteepness(steepness));
            }
            Ok(())
        }
        VelocityCurveKind::Fixed { value } => {
            if value > MIDI_VELOCITY_MAX {
                return Err(VelocityCurveError::InvalidFixedVelocity(value));
            }
            Ok(())
        }
        VelocityCurveKind::CustomLut(lut) => {
            validate_custom_lut(&lut, config.enforce_custom_monotonic)
        }
    }
}

pub fn compute_fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn sigmoid(t: f64, steepness: f64) -> f64 {
    1.0 / (1.0 + (-steepness * (t - 0.5)).exp())
}

fn apply_dynamics(normalized: f64, config: &VelocityScalingConfig) -> u8 {
    let compressed = (0.5 + (normalized - 0.5) / config.compression_ratio).clamp(0.0, 1.0);
    let biased = (compressed + config.bias).clamp(0.0, 1.0);
    let span = f64::from(config.max_out - config.min_out);
    let scaled = f64::from(config.min_out) + biased * span;
    scaled
        .round()
        .clamp(f64::from(config.min_out), f64::from(config.max_out)) as u8
}

fn evaluate_single(velocity: u8, config: &VelocityScalingConfig) -> u8 {
    if let Some(dz) = config.deadzone
        && velocity <= dz
    {
        return 0;
    }
    match config.curve {
        VelocityCurveKind::Fixed { value } => {
            if velocity == 0 {
                return 0;
            }
            value.clamp(config.min_out, config.max_out)
        }
        VelocityCurveKind::CustomLut(table) => {
            let raw = table[usize::from(velocity)];
            if (config.compression_ratio - 1.0).abs() < f64::EPSILON
                && config.bias.abs() < f64::EPSILON
            {
                raw.clamp(config.min_out, config.max_out)
            } else {
                let normalized = f64::from(raw) / f64::from(MIDI_VELOCITY_MAX);
                apply_dynamics(normalized, config)
            }
        }
        curve => {
            let clamped = velocity.clamp(config.min_in, config.max_in);
            let x = f64::from(clamped - config.min_in) / f64::from(config.max_in - config.min_in);
            let y = match curve {
                VelocityCurveKind::Linear => x,
                VelocityCurveKind::Exponential { exponent } => x.powf(exponent),
                VelocityCurveKind::Logarithmic { strength } => {
                    (1.0 + strength * x).ln() / (1.0 + strength).ln()
                }
                VelocityCurveKind::SCurve { steepness } => {
                    let s0 = sigmoid(0.0, steepness);
                    let s1 = sigmoid(1.0, steepness);
                    ((sigmoid(x, steepness) - s0) / (s1 - s0)).clamp(0.0, 1.0)
                }
                VelocityCurveKind::Fixed { .. } | VelocityCurveKind::CustomLut(_) => x,
            };
            apply_dynamics(y, config)
        }
    }
}

impl VelocityScalingMap {
    pub fn new(config: VelocityScalingConfig) -> Result<Self, VelocityCurveError> {
        validate_config(&config)?;
        let mut lut = [0u8; MIDI_VELOCITY_COUNT];
        for (index, slot) in lut.iter_mut().enumerate() {
            *slot = evaluate_single(index as u8, &config);
        }
        let checksum = compute_fnv1a64(&lut);
        Ok(Self {
            config,
            lut,
            checksum,
        })
    }

    pub fn config(&self) -> &VelocityScalingConfig {
        &self.config
    }

    pub fn lut(&self) -> &[u8; MIDI_VELOCITY_COUNT] {
        &self.lut
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        self.checksum
    }

    pub fn map_velocity(&self, velocity: u8) -> u8 {
        self.lut[usize::from(velocity.min(MIDI_VELOCITY_MAX))]
    }

    pub fn map_velocity_checked(&self, velocity: u8) -> Result<u8, VelocityCurveError> {
        if velocity > MIDI_VELOCITY_MAX {
            return Err(VelocityCurveError::VelocityOutOfRange(velocity));
        }
        Ok(self.lut[usize::from(velocity)])
    }

    pub fn map_batch(&self, velocities: &[u8]) -> Vec<u8> {
        velocities.iter().map(|&v| self.map_velocity(v)).collect()
    }

    pub fn map_events(&self, events: &[MidiVelocityEvent]) -> Vec<MidiVelocityEvent> {
        events
            .iter()
            .map(|event| MidiVelocityEvent {
                tick: event.tick,
                channel: event.channel,
                note: event.note,
                velocity: self.map_velocity(event.velocity),
            })
            .collect()
    }

    pub fn estimate_input_velocity(&self, target_out: u8) -> Result<u8, VelocityCurveError> {
        if target_out > MIDI_VELOCITY_MAX {
            return Err(VelocityCurveError::InvalidInverseTarget(target_out));
        }
        let mut best_in = 0u8;
        let mut best_diff = u8::MAX;
        for (index, &out_val) in self.lut.iter().enumerate() {
            let diff = out_val.abs_diff(target_out);
            if diff < best_diff {
                best_diff = diff;
                best_in = index as u8;
                if diff == 0 {
                    break;
                }
            }
        }
        Ok(best_in)
    }

    pub fn is_monotonic_non_decreasing(&self) -> bool {
        self.lut.windows(2).all(|pair| pair[0] <= pair[1])
    }
}

#[cfg(test)]
mod tests;
