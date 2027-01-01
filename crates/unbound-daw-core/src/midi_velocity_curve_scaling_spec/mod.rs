use std::error::Error;
use std::fmt;

const MIDI_VELOCITY_MIN: u8 = 0;
const MIDI_VELOCITY_MAX: u8 = 127;
const MIN_CURVE_AMOUNT: f64 = 0.1;
const MAX_CURVE_AMOUNT: f64 = 16.0;
const MIN_SCALE_FACTOR: f64 = 0.0;
const MAX_SCALE_FACTOR: f64 = 4.0;
const MIN_OFFSET_VALUE: f64 = -127.0;
const MAX_OFFSET_VALUE: f64 = 127.0;
const DEFAULT_EPSILON: f64 = 1e-9;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VelocityCurveKind {
    Linear,
    Logarithmic { strength: f64 },
    Exponential { exponent: f64 },
    SCurve { steepness: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelocityCurveConfig {
    pub kind: VelocityCurveKind,
    pub input_min: u8,
    pub input_max: u8,
    pub output_min: u8,
    pub output_max: u8,
    pub scale: f64,
    pub offset: f64,
    pub deadzone_low: u8,
    pub deadzone_high: u8,
    pub fixed_override: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityMappingSample {
    pub input: u8,
    pub output: u8,
    pub in_deadzone: bool,
    pub overridden: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InverseErrorReport {
    pub sample_count: usize,
    pub max_abs_error: u8,
    pub mean_abs_error: f64,
    pub worst_input: u8,
    pub worst_round_trip: u8,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityCurveSpecError {
    InvalidCurveParameter,
    InvalidInputRange,
    InvalidOutputRange,
    InvalidScaleFactor,
    InvalidOffsetValue,
    InvalidDeadzone,
    InvalidFixedOverride,
    VelocityOutOfMidiRange,
    EmptyBatch,
    InverseUnavailableForFixedOverride,
    InverseUnavailableForZeroScale,
}

impl VelocityCurveSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidCurveParameter => "力度曲线参数无效，必须是有限数值且位于允许范围内",
            Self::InvalidInputRange => {
                "输入力度范围无效，必须满足 0 <= input_min < input_max <= 127"
            }
            Self::InvalidOutputRange => {
                "输出力度范围无效，必须满足 0 <= output_min <= output_max <= 127"
            }
            Self::InvalidScaleFactor => "动态缩放系数无效，必须是有限数值且位于 0.0 到 4.0 之间",
            Self::InvalidOffsetValue => "力度偏移量无效，必须是有限数值且位于 -127.0 到 127.0 之间",
            Self::InvalidDeadzone => {
                "死区阈值无效，必须位于 0 到 127 之间且满足 deadzone_low <= deadzone_high"
            }
            Self::InvalidFixedOverride => "固定力度覆盖值超出 MIDI 有效范围 0 到 127",
            Self::VelocityOutOfMidiRange => "输入力度值超出 MIDI 有效范围 0 到 127",
            Self::EmptyBatch => "批量力度映射输入不能为空",
            Self::InverseUnavailableForFixedOverride => "启用固定力度覆盖模式时无法执行逆映射校验",
            Self::InverseUnavailableForZeroScale => "缩放系数为零时无法执行逆映射校验",
        }
    }
}

impl fmt::Display for VelocityCurveSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for VelocityCurveSpecError {}

impl Default for VelocityCurveConfig {
    fn default() -> Self {
        Self {
            kind: VelocityCurveKind::Linear,
            input_min: 1,
            input_max: MIDI_VELOCITY_MAX,
            output_min: 1,
            output_max: MIDI_VELOCITY_MAX,
            scale: 1.0,
            offset: 0.0,
            deadzone_low: MIDI_VELOCITY_MIN,
            deadzone_high: MIDI_VELOCITY_MAX,
            fixed_override: None,
        }
    }
}

pub fn validate_config(config: &VelocityCurveConfig) -> Result<(), VelocityCurveSpecError> {
    match config.kind {
        VelocityCurveKind::Linear => {}
        VelocityCurveKind::Logarithmic { strength } => {
            if !strength.is_finite() || !(MIN_CURVE_AMOUNT..=MAX_CURVE_AMOUNT).contains(&strength) {
                return Err(VelocityCurveSpecError::InvalidCurveParameter);
            }
        }
        VelocityCurveKind::Exponential { exponent } => {
            if !exponent.is_finite() || !(MIN_CURVE_AMOUNT..=MAX_CURVE_AMOUNT).contains(&exponent) {
                return Err(VelocityCurveSpecError::InvalidCurveParameter);
            }
        }
        VelocityCurveKind::SCurve { steepness } => {
            if !steepness.is_finite() || !(MIN_CURVE_AMOUNT..=MAX_CURVE_AMOUNT).contains(&steepness)
            {
                return Err(VelocityCurveSpecError::InvalidCurveParameter);
            }
        }
    }
    if config.input_min >= config.input_max || config.input_max > MIDI_VELOCITY_MAX {
        return Err(VelocityCurveSpecError::InvalidInputRange);
    }
    if config.output_min > config.output_max || config.output_max > MIDI_VELOCITY_MAX {
        return Err(VelocityCurveSpecError::InvalidOutputRange);
    }
    if !config.scale.is_finite() || !(MIN_SCALE_FACTOR..=MAX_SCALE_FACTOR).contains(&config.scale) {
        return Err(VelocityCurveSpecError::InvalidScaleFactor);
    }
    if !config.offset.is_finite() || !(MIN_OFFSET_VALUE..=MAX_OFFSET_VALUE).contains(&config.offset)
    {
        return Err(VelocityCurveSpecError::InvalidOffsetValue);
    }
    if config.deadzone_low > config.deadzone_high || config.deadzone_high > MIDI_VELOCITY_MAX {
        return Err(VelocityCurveSpecError::InvalidDeadzone);
    }
    if let Some(fixed) = config.fixed_override
        && fixed > MIDI_VELOCITY_MAX
    {
        return Err(VelocityCurveSpecError::InvalidFixedOverride);
    }
    Ok(())
}

fn eval_curve(kind: VelocityCurveKind, norm: f64) -> f64 {
    let x = norm.clamp(0.0, 1.0);
    match kind {
        VelocityCurveKind::Linear => x,
        VelocityCurveKind::Logarithmic { strength } => {
            let denom = (1.0 + strength).ln();
            if denom.abs() <= DEFAULT_EPSILON {
                x
            } else {
                (1.0 + strength * x).ln() / denom
            }
        }
        VelocityCurveKind::Exponential { exponent } => x.powf(exponent),
        VelocityCurveKind::SCurve { steepness } => {
            let lo = 1.0 / (1.0 + (0.5 * steepness).exp());
            let hi = 1.0 / (1.0 + (-0.5 * steepness).exp());
            let raw = 1.0 / (1.0 + (-steepness * (x - 0.5)).exp());
            let span = hi - lo;
            if span.abs() <= DEFAULT_EPSILON {
                x
            } else {
                ((raw - lo) / span).clamp(0.0, 1.0)
            }
        }
    }
}

fn eval_curve_inverse(kind: VelocityCurveKind, curved: f64) -> f64 {
    let y = curved.clamp(0.0, 1.0);
    match kind {
        VelocityCurveKind::Linear => y,
        VelocityCurveKind::Logarithmic { strength } => {
            if strength.abs() <= DEFAULT_EPSILON {
                y
            } else {
                (((1.0 + strength).powf(y)) - 1.0) / strength
            }
        }
        VelocityCurveKind::Exponential { exponent } => y.powf(1.0 / exponent),
        VelocityCurveKind::SCurve { steepness } => {
            let lo = 1.0 / (1.0 + (0.5 * steepness).exp());
            let hi = 1.0 / (1.0 + (-0.5 * steepness).exp());
            let raw = (lo + y * (hi - lo)).clamp(DEFAULT_EPSILON, 1.0 - DEFAULT_EPSILON);
            let logit = (raw / (1.0 - raw)).ln();
            (0.5 + logit / steepness).clamp(0.0, 1.0)
        }
    }
}

fn round_clamp_u8(value: f64, lo: u8, hi: u8) -> u8 {
    let clamped = value.clamp(f64::from(lo), f64::from(hi));
    clamped.round() as u8
}

pub fn map_velocity_detail(
    config: &VelocityCurveConfig,
    velocity: u8,
) -> Result<VelocityMappingSample, VelocityCurveSpecError> {
    validate_config(config)?;
    if velocity > MIDI_VELOCITY_MAX {
        return Err(VelocityCurveSpecError::VelocityOutOfMidiRange);
    }
    if let Some(fixed) = config.fixed_override {
        return Ok(VelocityMappingSample {
            input: velocity,
            output: fixed.clamp(config.output_min, config.output_max),
            in_deadzone: false,
            overridden: true,
        });
    }
    if velocity < config.deadzone_low {
        return Ok(VelocityMappingSample {
            input: velocity,
            output: config.output_min,
            in_deadzone: true,
            overridden: false,
        });
    }
    if velocity > config.deadzone_high {
        return Ok(VelocityMappingSample {
            input: velocity,
            output: config.output_max,
            in_deadzone: true,
            overridden: false,
        });
    }
    let clamped_in = velocity.clamp(config.input_min, config.input_max);
    let in_span = f64::from(config.input_max - config.input_min);
    let norm = f64::from(clamped_in - config.input_min) / in_span;
    let curved = eval_curve(config.kind, norm);
    let out_span = f64::from(config.output_max - config.output_min);
    let base_out = f64::from(config.output_min) + curved * out_span;
    let scaled_out = base_out * config.scale + config.offset;
    let output = round_clamp_u8(scaled_out, config.output_min, config.output_max);
    Ok(VelocityMappingSample {
        input: velocity,
        output,
        in_deadzone: false,
        overridden: false,
    })
}

pub fn map_velocity(
    config: &VelocityCurveConfig,
    velocity: u8,
) -> Result<u8, VelocityCurveSpecError> {
    map_velocity_detail(config, velocity).map(|sample| sample.output)
}

pub fn map_velocity_inverse(
    config: &VelocityCurveConfig,
    output_velocity: u8,
) -> Result<u8, VelocityCurveSpecError> {
    validate_config(config)?;
    if output_velocity > MIDI_VELOCITY_MAX {
        return Err(VelocityCurveSpecError::VelocityOutOfMidiRange);
    }
    if config.fixed_override.is_some() {
        return Err(VelocityCurveSpecError::InverseUnavailableForFixedOverride);
    }
    if config.scale.abs() <= DEFAULT_EPSILON {
        return Err(VelocityCurveSpecError::InverseUnavailableForZeroScale);
    }
    let out_span = f64::from(config.output_max - config.output_min);
    if out_span <= DEFAULT_EPSILON {
        return Ok(config.input_min);
    }
    let clamped_out = f64::from(output_velocity.clamp(config.output_min, config.output_max));
    let unscaled = (clamped_out - config.offset) / config.scale;
    let curved = ((unscaled - f64::from(config.output_min)) / out_span).clamp(0.0, 1.0);
    let norm = eval_curve_inverse(config.kind, curved);
    let in_span = f64::from(config.input_max - config.input_min);
    let restored = f64::from(config.input_min) + norm * in_span;
    Ok(round_clamp_u8(restored, config.input_min, config.input_max))
}

pub fn map_batch(
    config: &VelocityCurveConfig,
    inputs: &[u8],
) -> Result<Vec<VelocityMappingSample>, VelocityCurveSpecError> {
    validate_config(config)?;
    if inputs.is_empty() {
        return Err(VelocityCurveSpecError::EmptyBatch);
    }
    let mut results = Vec::with_capacity(inputs.len());
    for &velocity in inputs {
        results.push(map_velocity_detail(config, velocity)?);
    }
    Ok(results)
}

pub fn verify_inverse_error(
    config: &VelocityCurveConfig,
    inputs: &[u8],
    max_allowed_error: u8,
) -> Result<InverseErrorReport, VelocityCurveSpecError> {
    validate_config(config)?;
    if inputs.is_empty() {
        return Err(VelocityCurveSpecError::EmptyBatch);
    }
    if config.fixed_override.is_some() {
        return Err(VelocityCurveSpecError::InverseUnavailableForFixedOverride);
    }
    if config.scale.abs() <= DEFAULT_EPSILON {
        return Err(VelocityCurveSpecError::InverseUnavailableForZeroScale);
    }
    let mut max_abs_error: u8 = 0;
    let mut total_error: u64 = 0;
    let mut worst_input: u8 = inputs[0];
    let mut worst_round_trip: u8 = inputs[0];
    for &velocity in inputs {
        if velocity > MIDI_VELOCITY_MAX {
            return Err(VelocityCurveSpecError::VelocityOutOfMidiRange);
        }
        let mapped = map_velocity(config, velocity)?;
        let round_trip = map_velocity_inverse(config, mapped)?;
        let diff = velocity.abs_diff(round_trip);
        total_error += u64::from(diff);
        if diff > max_abs_error {
            max_abs_error = diff;
            worst_input = velocity;
            worst_round_trip = round_trip;
        }
    }
    let mean_abs_error = (total_error as f64) / (inputs.len() as f64);
    Ok(InverseErrorReport {
        sample_count: inputs.len(),
        max_abs_error,
        mean_abs_error,
        worst_input,
        worst_round_trip,
        within_tolerance: max_abs_error <= max_allowed_error,
    })
}

pub fn digest_fnv1a64(samples: &[VelocityMappingSample]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for sample in samples {
        let bytes = [
            sample.input,
            sample.output,
            u8::from(sample.in_deadzone),
            u8::from(sample.overridden),
        ];
        for byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
    }
    hash
}
