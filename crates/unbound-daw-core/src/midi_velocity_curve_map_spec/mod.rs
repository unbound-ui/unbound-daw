#[cfg(test)]
mod tests;

use std::error::Error;
use std::fmt;

const MIDI_VELOCITY_MIN: u8 = 0;
const MIDI_VELOCITY_NOTE_ON_MIN: u8 = 1;
const MIDI_VELOCITY_MAX: u8 = 127;
const CURVE_TABLE_LEN: usize = 128;
const SOFT_POWER_MIN: f64 = 0.25;
const SOFT_POWER_MAX: f64 = 1.0;
const HARD_POWER_MIN: f64 = 1.0;
const HARD_POWER_MAX: f64 = 4.0;
const LOG_STRENGTH_MIN: f64 = 0.05;
const LOG_STRENGTH_MAX: f64 = 64.0;
const EXP_STRENGTH_MIN: f64 = 0.05;
const EXP_STRENGTH_MAX: f64 = 8.0;
const DEFAULT_SOFT_POWER: f64 = 0.55;
const DEFAULT_HARD_POWER: f64 = 1.8;
const DEFAULT_LOG_STRENGTH: f64 = 9.0;
const DEFAULT_EXP_STRENGTH: f64 = 3.0;

#[derive(Clone, Debug, PartialEq)]
pub enum MidiVelocityCurveError {
    VelocityOutOfRange {
        value: u8,
    },
    FixedVelocityOutOfRange {
        value: u8,
    },
    InputRangeInvalid {
        min_velocity: u8,
        max_velocity: u8,
    },
    OutputBoundOutOfRange {
        field: &'static str,
        value: u8,
    },
    OutputRangeInvalid {
        min_velocity: u8,
        max_velocity: u8,
    },
    NonFiniteParameter {
        field: &'static str,
    },
    ParameterOutOfRange {
        field: &'static str,
        actual: f64,
        min: f64,
        max: f64,
    },
    OutputBufferTooShort {
        required: usize,
        actual: usize,
    },
}

impl fmt::Display for MidiVelocityCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VelocityOutOfRange { value } => {
                write!(f, "MIDI 力度值超出合法范围 0..=127：{value}")
            }
            Self::FixedVelocityOutOfRange { value } => {
                write!(f, "固定输出力度超出合法范围 1..=127：{value}")
            }
            Self::InputRangeInvalid {
                min_velocity,
                max_velocity,
            } => {
                write!(
                    f,
                    "输入力度区间无效：起始值 {min_velocity} 必须大于等于 1 且小于结束值 {max_velocity}"
                )
            }
            Self::OutputBoundOutOfRange { field, value } => {
                write!(f, "输出边界字段 {field} 超出合法范围 1..=127：{value}")
            }
            Self::OutputRangeInvalid {
                min_velocity,
                max_velocity,
            } => {
                write!(
                    f,
                    "输出力度区间无效：最小值 {min_velocity} 不能大于最大值 {max_velocity}"
                )
            }
            Self::NonFiniteParameter { field } => {
                write!(f, "曲线参数 {field} 必须为有限浮点数")
            }
            Self::ParameterOutOfRange {
                field,
                actual,
                min,
                max,
            } => {
                write!(
                    f,
                    "曲线参数 {field} 超出合法范围 [{min}, {max}]：当前值为 {actual}"
                )
            }
            Self::OutputBufferTooShort { required, actual } => {
                write!(
                    f,
                    "输出缓冲区长度不足：至少需要 {required} 字节，实际仅 {actual} 字节"
                )
            }
        }
    }
}

impl Error for MidiVelocityCurveError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VelocityCurveKind {
    Linear,
    Soft { power: f64 },
    Hard { power: f64 },
    Log { strength: f64 },
    Exp { strength: f64 },
    Fixed { velocity: u8 },
}

impl VelocityCurveKind {
    pub fn soft_default() -> Self {
        Self::Soft {
            power: DEFAULT_SOFT_POWER,
        }
    }

    pub fn hard_default() -> Self {
        Self::Hard {
            power: DEFAULT_HARD_POWER,
        }
    }

    pub fn log_default() -> Self {
        Self::Log {
            strength: DEFAULT_LOG_STRENGTH,
        }
    }

    pub fn exp_default() -> Self {
        Self::Exp {
            strength: DEFAULT_EXP_STRENGTH,
        }
    }

    pub fn fixed(velocity: u8) -> Self {
        Self::Fixed { velocity }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::Soft { .. } => "柔和",
            Self::Hard { .. } => "偏硬",
            Self::Log { .. } => "对数",
            Self::Exp { .. } => "指数",
            Self::Fixed { .. } => "固定",
        }
    }

    pub fn validate(&self) -> Result<(), MidiVelocityCurveError> {
        match *self {
            Self::Linear => Ok(()),
            Self::Soft { power } => {
                validate_range("soft.power", power, SOFT_POWER_MIN, SOFT_POWER_MAX)
            }
            Self::Hard { power } => {
                validate_range("hard.power", power, HARD_POWER_MIN, HARD_POWER_MAX)
            }
            Self::Log { strength } => {
                validate_range("log.strength", strength, LOG_STRENGTH_MIN, LOG_STRENGTH_MAX)
            }
            Self::Exp { strength } => {
                validate_range("exp.strength", strength, EXP_STRENGTH_MIN, EXP_STRENGTH_MAX)
            }
            Self::Fixed { velocity } => {
                if !(MIDI_VELOCITY_NOTE_ON_MIN..=MIDI_VELOCITY_MAX).contains(&velocity) {
                    return Err(MidiVelocityCurveError::FixedVelocityOutOfRange {
                        value: velocity,
                    });
                }
                Ok(())
            }
        }
    }

    pub fn evaluate_normalized(&self, input_norm: f64) -> Result<f64, MidiVelocityCurveError> {
        self.validate()?;
        if !input_norm.is_finite() {
            return Err(MidiVelocityCurveError::NonFiniteParameter {
                field: "input_norm",
            });
        }
        let x = input_norm.clamp(0.0, 1.0);
        let mapped = match *self {
            Self::Linear => x,
            Self::Soft { power } => x.powf(power),
            Self::Hard { power } => x.powf(power),
            Self::Log { strength } => {
                let numerator = (1.0 + strength * x).ln();
                let denominator = (1.0 + strength).ln();
                numerator / denominator
            }
            Self::Exp { strength } => {
                let numerator = (strength * x).exp_m1();
                let denominator = strength.exp_m1();
                numerator / denominator
            }
            Self::Fixed { velocity } => {
                f64::from(velocity.saturating_sub(MIDI_VELOCITY_NOTE_ON_MIN))
                    / f64::from(MIDI_VELOCITY_MAX - MIDI_VELOCITY_NOTE_ON_MIN)
            }
        };
        Ok(mapped.clamp(0.0, 1.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VelocityCurveConfig {
    pub kind: VelocityCurveKind,
    pub input_min: u8,
    pub input_max: u8,
    pub output_min: u8,
    pub output_max: u8,
    pub preserve_zero_note_off: bool,
}

impl Default for VelocityCurveConfig {
    fn default() -> Self {
        Self::default_with_kind(VelocityCurveKind::Linear)
    }
}

impl VelocityCurveConfig {
    pub fn default_with_kind(kind: VelocityCurveKind) -> Self {
        Self {
            kind,
            input_min: MIDI_VELOCITY_NOTE_ON_MIN,
            input_max: MIDI_VELOCITY_MAX,
            output_min: MIDI_VELOCITY_NOTE_ON_MIN,
            output_max: MIDI_VELOCITY_MAX,
            preserve_zero_note_off: true,
        }
    }

    pub fn validate(&self) -> Result<(), MidiVelocityCurveError> {
        self.kind.validate()?;
        if self.input_min < MIDI_VELOCITY_NOTE_ON_MIN
            || self.input_max > MIDI_VELOCITY_MAX
            || self.input_min >= self.input_max
        {
            return Err(MidiVelocityCurveError::InputRangeInvalid {
                min_velocity: self.input_min,
                max_velocity: self.input_max,
            });
        }
        if !(MIDI_VELOCITY_NOTE_ON_MIN..=MIDI_VELOCITY_MAX).contains(&self.output_min) {
            return Err(MidiVelocityCurveError::OutputBoundOutOfRange {
                field: "output_min",
                value: self.output_min,
            });
        }
        if !(MIDI_VELOCITY_NOTE_ON_MIN..=MIDI_VELOCITY_MAX).contains(&self.output_max) {
            return Err(MidiVelocityCurveError::OutputBoundOutOfRange {
                field: "output_max",
                value: self.output_max,
            });
        }
        if self.output_min > self.output_max {
            return Err(MidiVelocityCurveError::OutputRangeInvalid {
                min_velocity: self.output_min,
                max_velocity: self.output_max,
            });
        }
        Ok(())
    }

    pub fn map_velocity(&self, raw_velocity: u8) -> Result<u8, MidiVelocityCurveError> {
        self.validate()?;
        validate_velocity_byte(raw_velocity)?;
        Ok(self.map_validated_unchecked(raw_velocity))
    }

    pub fn map_velocity_batch(
        &self,
        inputs: &[u8],
        outputs: &mut [u8],
    ) -> Result<usize, MidiVelocityCurveError> {
        self.validate()?;
        if outputs.len() < inputs.len() {
            return Err(MidiVelocityCurveError::OutputBufferTooShort {
                required: inputs.len(),
                actual: outputs.len(),
            });
        }
        for &value in inputs {
            validate_velocity_byte(value)?;
        }
        for (dst, &src) in outputs.iter_mut().zip(inputs.iter()) {
            *dst = self.map_validated_unchecked(src);
        }
        Ok(inputs.len())
    }

    pub fn compile_lut(&self) -> Result<CompiledVelocityCurveLut, MidiVelocityCurveError> {
        self.validate()?;
        let mut table = [MIDI_VELOCITY_MIN; CURVE_TABLE_LEN];
        for (idx, slot) in table.iter_mut().enumerate() {
            let raw = idx as u8;
            *slot = self.map_validated_unchecked(raw);
        }
        Ok(CompiledVelocityCurveLut { table })
    }

    fn map_validated_unchecked(&self, raw_velocity: u8) -> u8 {
        if raw_velocity == MIDI_VELOCITY_MIN && self.preserve_zero_note_off {
            return MIDI_VELOCITY_MIN;
        }
        if let VelocityCurveKind::Fixed { velocity } = self.kind {
            return velocity.clamp(self.output_min, self.output_max);
        }
        let clamped_in = raw_velocity.clamp(self.input_min, self.input_max);
        let in_span = f64::from(self.input_max - self.input_min);
        let norm_in = f64::from(clamped_in - self.input_min) / in_span;
        let curved = match self.kind.evaluate_normalized(norm_in) {
            Ok(v) => v,
            Err(_) => norm_in,
        };
        let out_span = f64::from(self.output_max - self.output_min);
        let scaled = f64::from(self.output_min) + curved * out_span;
        scaled
            .round()
            .clamp(f64::from(self.output_min), f64::from(self.output_max)) as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompiledVelocityCurveLut {
    table: [u8; CURVE_TABLE_LEN],
}

impl CompiledVelocityCurveLut {
    pub fn lookup(&self, raw_velocity: u8) -> Result<u8, MidiVelocityCurveError> {
        validate_velocity_byte(raw_velocity)?;
        Ok(self.table[usize::from(raw_velocity)])
    }

    pub fn lookup_clamped(&self, raw_velocity: u8) -> u8 {
        let idx = usize::from(raw_velocity.min(MIDI_VELOCITY_MAX));
        self.table[idx]
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.table
    }

    pub fn is_monotonic_non_decreasing(&self) -> bool {
        self.table.windows(2).all(|pair| pair[0] <= pair[1])
    }

    pub fn map_slice(
        &self,
        inputs: &[u8],
        outputs: &mut [u8],
    ) -> Result<usize, MidiVelocityCurveError> {
        if outputs.len() < inputs.len() {
            return Err(MidiVelocityCurveError::OutputBufferTooShort {
                required: inputs.len(),
                actual: outputs.len(),
            });
        }
        for &value in inputs {
            validate_velocity_byte(value)?;
        }
        for (dst, &src) in outputs.iter_mut().zip(inputs.iter()) {
            *dst = self.table[usize::from(src)];
        }
        Ok(inputs.len())
    }
}

fn validate_velocity_byte(value: u8) -> Result<(), MidiVelocityCurveError> {
    if value > MIDI_VELOCITY_MAX {
        return Err(MidiVelocityCurveError::VelocityOutOfRange { value });
    }
    Ok(())
}

fn validate_range(
    field: &'static str,
    actual: f64,
    min: f64,
    max: f64,
) -> Result<(), MidiVelocityCurveError> {
    if !actual.is_finite() {
        return Err(MidiVelocityCurveError::NonFiniteParameter { field });
    }
    if !(min..=max).contains(&actual) {
        return Err(MidiVelocityCurveError::ParameterOutOfRange {
            field,
            actual,
            min,
            max,
        });
    }
    Ok(())
}
