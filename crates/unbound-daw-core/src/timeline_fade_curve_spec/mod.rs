use std::f64::consts::{FRAC_PI_2, PI};
use std::fmt;

pub const DEFAULT_FADE_DURATION_MS: f64 = 10.0;
pub const MIN_FADE_DURATION_MS: f64 = 2.0;
pub const MAX_FADE_DURATION_MS: f64 = 50.0;
pub const MIN_CENTER_BIAS: f64 = -0.5;
pub const MAX_CENTER_BIAS: f64 = 0.5;
pub const MIN_CURVE_TENSION: f64 = -1.0;
pub const MAX_CURVE_TENSION: f64 = 1.0;
pub const EQUAL_POWER_TOLERANCE: f64 = 1e-5;
pub const AMPLITUDE_SUM_TOLERANCE: f64 = 1e-5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum FadeCurveKind {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

impl FadeCurveKind {
    pub const ALL: [Self; 4] = [
        Self::EqualPower,
        Self::Linear,
        Self::SCurve,
        Self::Logarithmic,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率",
            Self::Linear => "线性",
            Self::SCurve => "S形曲线",
            Self::Logarithmic => "对数曲线",
        }
    }

    pub const fn is_equal_power(self) -> bool {
        matches!(self, Self::EqualPower)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FadeCurveError {
    NonFiniteDuration,
    DurationOutOfRange { duration_ms: f64 },
    NonFiniteParameter,
    CenterBiasOutOfRange { center_bias: f64 },
    TensionOutOfRange { tension: f64 },
    PositionOutOfRange { position: f64 },
    InvalidClipDuration,
    InvalidSampleCount,
    CurveNotEqualPower { curve: FadeCurveKind },
    EqualPowerViolation { max_deviation: f64 },
}

impl fmt::Display for FadeCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteDuration => write!(f, "交叉淡化时长必须是有限数值"),
            Self::DurationOutOfRange { duration_ms } => write!(
                f,
                "交叉淡化时长 {duration_ms:.3} 毫秒超出允许范围（{MIN_FADE_DURATION_MS:.0} 至 {MAX_FADE_DURATION_MS:.0} 毫秒）"
            ),
            Self::NonFiniteParameter => write!(f, "交叉淡化曲线参数包含非有限数值"),
            Self::CenterBiasOutOfRange { center_bias } => write!(
                f,
                "中心偏移 {center_bias:.3} 超出允许范围（{MIN_CENTER_BIAS:.1} 至 {MAX_CENTER_BIAS:.1}）"
            ),
            Self::TensionOutOfRange { tension } => write!(
                f,
                "曲线张力 {tension:.3} 超出允许范围（{MIN_CURVE_TENSION:.1} 至 {MAX_CURVE_TENSION:.1}）"
            ),
            Self::PositionOutOfRange { position } => {
                write!(f, "归一化位置 {position:.4} 超出允许范围（0.0 至 1.0）")
            }
            Self::InvalidClipDuration => write!(f, "相邻片段时长必须为大于零的有限数值"),
            Self::InvalidSampleCount => write!(f, "采样点数必须至少为 2"),
            Self::CurveNotEqualPower { curve } => {
                write!(f, "当前曲线（{}）不属于等功率增益契约", curve.label_zh())
            }
            Self::EqualPowerViolation { max_deviation } => write!(
                f,
                "等功率增益偏差 {max_deviation:.8} 超过容差阈值 {EQUAL_POWER_TOLERANCE:.8}"
            ),
        }
    }
}

impl std::error::Error for FadeCurveError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeCurveSpec {
    pub curve: FadeCurveKind,
    pub duration_ms: f64,
    pub center_bias: f64,
    pub tension: f64,
    pub zero_cross_snap: bool,
}

impl Default for FadeCurveSpec {
    fn default() -> Self {
        Self {
            curve: FadeCurveKind::EqualPower,
            duration_ms: DEFAULT_FADE_DURATION_MS,
            center_bias: 0.0,
            tension: 0.0,
            zero_cross_snap: true,
        }
    }
}

impl FadeCurveSpec {
    pub fn new(
        curve: FadeCurveKind,
        duration_ms: f64,
        center_bias: f64,
        tension: f64,
        zero_cross_snap: bool,
    ) -> Result<Self, FadeCurveError> {
        let spec = Self {
            curve,
            duration_ms,
            center_bias,
            tension,
            zero_cross_snap,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), FadeCurveError> {
        if !self.duration_ms.is_finite() {
            return Err(FadeCurveError::NonFiniteDuration);
        }
        if !(MIN_FADE_DURATION_MS..=MAX_FADE_DURATION_MS).contains(&self.duration_ms) {
            return Err(FadeCurveError::DurationOutOfRange {
                duration_ms: self.duration_ms,
            });
        }
        if !self.center_bias.is_finite() || !self.tension.is_finite() {
            return Err(FadeCurveError::NonFiniteParameter);
        }
        if !(MIN_CENTER_BIAS..=MAX_CENTER_BIAS).contains(&self.center_bias) {
            return Err(FadeCurveError::CenterBiasOutOfRange {
                center_bias: self.center_bias,
            });
        }
        if !(MIN_CURVE_TENSION..=MAX_CURVE_TENSION).contains(&self.tension) {
            return Err(FadeCurveError::TensionOutOfRange {
                tension: self.tension,
            });
        }
        Ok(())
    }

    pub fn clamped_duration_for_pair(
        &self,
        outgoing_ms: f64,
        incoming_ms: f64,
    ) -> Result<f64, FadeCurveError> {
        self.validate()?;
        if !outgoing_ms.is_finite()
            || !incoming_ms.is_finite()
            || outgoing_ms <= 0.0
            || incoming_ms <= 0.0
        {
            return Err(FadeCurveError::InvalidClipDuration);
        }
        let max_by_clips = outgoing_ms.min(incoming_ms) * 0.5;
        let upper = max_by_clips.min(MAX_FADE_DURATION_MS);
        if upper < MIN_FADE_DURATION_MS {
            return Ok(upper);
        }
        Ok(self.duration_ms.clamp(MIN_FADE_DURATION_MS, upper))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeGainPair {
    pub position: f64,
    pub warped_position: f64,
    pub outgoing_gain: f64,
    pub incoming_gain: f64,
    pub power_sum: f64,
    pub amplitude_sum: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PowerAuditReport {
    pub curve: FadeCurveKind,
    pub sample_count: usize,
    pub max_power_deviation: f64,
    pub max_amplitude_deviation: f64,
    pub endpoint_boundary_ok: bool,
    pub monotonic_ok: bool,
}

pub fn warp_fade_position(
    position: f64,
    tension: f64,
    center_bias: f64,
) -> Result<f64, FadeCurveError> {
    if !position.is_finite() || !tension.is_finite() || !center_bias.is_finite() {
        return Err(FadeCurveError::NonFiniteParameter);
    }
    if !(0.0..=1.0).contains(&position) {
        return Err(FadeCurveError::PositionOutOfRange { position });
    }
    if !(MIN_CENTER_BIAS..=MAX_CENTER_BIAS).contains(&center_bias) {
        return Err(FadeCurveError::CenterBiasOutOfRange { center_bias });
    }
    if !(MIN_CURVE_TENSION..=MAX_CURVE_TENSION).contains(&tension) {
        return Err(FadeCurveError::TensionOutOfRange { tension });
    }
    let bias_exp = 2.0_f64.powf(center_bias);
    let biased = position.powf(bias_exp).clamp(0.0, 1.0);
    let tension_exp = 2.0_f64.powf(-tension);
    Ok(biased.powf(tension_exp).clamp(0.0, 1.0))
}

fn gains_for_warped_position(curve: FadeCurveKind, u: f64) -> (f64, f64) {
    match curve {
        FadeCurveKind::EqualPower => {
            let angle = u * FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        FadeCurveKind::Linear => (1.0 - u, u),
        FadeCurveKind::SCurve => {
            let incoming = 0.5 - 0.5 * (u * PI).cos();
            (1.0 - incoming, incoming)
        }
        FadeCurveKind::Logarithmic => {
            let steepness = 9.0_f64;
            let norm = 1.0 / (1.0 + steepness).ln();
            let incoming = (1.0 + steepness * u).ln() * norm;
            let outgoing = (1.0 + steepness * (1.0 - u)).ln() * norm;
            (outgoing.clamp(0.0, 1.0), incoming.clamp(0.0, 1.0))
        }
    }
}

pub fn evaluate_fade_gains(
    spec: &FadeCurveSpec,
    position: f64,
) -> Result<CrossfadeGainPair, FadeCurveError> {
    spec.validate()?;
    let warped_position = warp_fade_position(position, spec.tension, spec.center_bias)?;
    let (outgoing_gain, incoming_gain) = gains_for_warped_position(spec.curve, warped_position);
    let power_sum = outgoing_gain * outgoing_gain + incoming_gain * incoming_gain;
    let amplitude_sum = outgoing_gain + incoming_gain;
    Ok(CrossfadeGainPair {
        position,
        warped_position,
        outgoing_gain,
        incoming_gain,
        power_sum,
        amplitude_sum,
    })
}

pub fn evaluate_curve_pair(
    curve: FadeCurveKind,
    position: f64,
) -> Result<CrossfadeGainPair, FadeCurveError> {
    let spec = FadeCurveSpec {
        curve,
        ..FadeCurveSpec::default()
    };
    evaluate_fade_gains(&spec, position)
}

pub fn evaluate_fade_table(
    spec: &FadeCurveSpec,
    sample_count: usize,
) -> Result<Vec<CrossfadeGainPair>, FadeCurveError> {
    spec.validate()?;
    if sample_count < 2 {
        return Err(FadeCurveError::InvalidSampleCount);
    }
    let denom = (sample_count - 1) as f64;
    let mut table = Vec::with_capacity(sample_count);
    for idx in 0..sample_count {
        let pos = (idx as f64) / denom;
        table.push(evaluate_fade_gains(spec, pos)?);
    }
    Ok(table)
}

pub fn audit_crossfade_power(
    spec: &FadeCurveSpec,
    sample_count: usize,
) -> Result<PowerAuditReport, FadeCurveError> {
    let table = evaluate_fade_table(spec, sample_count)?;
    let mut max_power_deviation = 0.0_f64;
    let mut max_amplitude_deviation = 0.0_f64;
    let mut monotonic_ok = true;
    let mut prev_out = f64::INFINITY;
    let mut prev_in = f64::NEG_INFINITY;

    for sample in &table {
        let p_dev = (sample.power_sum - 1.0).abs();
        let a_dev = (sample.amplitude_sum - 1.0).abs();
        if p_dev > max_power_deviation {
            max_power_deviation = p_dev;
        }
        if a_dev > max_amplitude_deviation {
            max_amplitude_deviation = a_dev;
        }
        if sample.outgoing_gain > prev_out + 1e-12 || sample.incoming_gain < prev_in - 1e-12 {
            monotonic_ok = false;
        }
        prev_out = sample.outgoing_gain;
        prev_in = sample.incoming_gain;
    }

    let first = table[0];
    let last = table[table.len() - 1];
    let endpoint_boundary_ok = (first.outgoing_gain - 1.0).abs() <= EQUAL_POWER_TOLERANCE
        && first.incoming_gain.abs() <= EQUAL_POWER_TOLERANCE
        && last.outgoing_gain.abs() <= EQUAL_POWER_TOLERANCE
        && (last.incoming_gain - 1.0).abs() <= EQUAL_POWER_TOLERANCE;

    Ok(PowerAuditReport {
        curve: spec.curve,
        sample_count,
        max_power_deviation,
        max_amplitude_deviation,
        endpoint_boundary_ok,
        monotonic_ok,
    })
}

pub fn verify_equal_power_contract(
    spec: &FadeCurveSpec,
    sample_count: usize,
) -> Result<PowerAuditReport, FadeCurveError> {
    if !spec.curve.is_equal_power() {
        return Err(FadeCurveError::CurveNotEqualPower { curve: spec.curve });
    }
    let report = audit_crossfade_power(spec, sample_count)?;
    if report.max_power_deviation > EQUAL_POWER_TOLERANCE {
        return Err(FadeCurveError::EqualPowerViolation {
            max_deviation: report.max_power_deviation,
        });
    }
    Ok(report)
}

#[cfg(test)]
mod tests;
