use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanLawKind {
    ConstantPowerNeg3Db,
    ConstantPowerNeg4_5Db,
    ConstantPowerNeg6Db,
    CustomPowerLaw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompensationMode {
    Uncompensated,
    CompensateToUnityCenter,
    FixedMakeupDb,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanLawSpec {
    pub law_id: String,
    pub kind: PanLawKind,
    pub center_attenuation_db: f64,
    pub compensation: CompensationMode,
    pub makeup_gain_db: f64,
    pub power_tolerance: f64,
    pub center_db_tolerance: f64,
    pub custom_exponent: f64,
}

impl PanLawSpec {
    pub fn constant_power_neg3_db(law_id: &str) -> Self {
        Self {
            law_id: law_id.to_owned(),
            kind: PanLawKind::ConstantPowerNeg3Db,
            center_attenuation_db: -3.010299956639812,
            compensation: CompensationMode::Uncompensated,
            makeup_gain_db: 0.0,
            power_tolerance: 1e-6,
            center_db_tolerance: 0.05,
            custom_exponent: 1.0,
        }
    }

    pub fn constant_power_neg4_5_db(law_id: &str) -> Self {
        Self {
            law_id: law_id.to_owned(),
            kind: PanLawKind::ConstantPowerNeg4_5Db,
            center_attenuation_db: -4.515449934959718,
            compensation: CompensationMode::Uncompensated,
            makeup_gain_db: 0.0,
            power_tolerance: 1e-6,
            center_db_tolerance: 0.05,
            custom_exponent: 1.5,
        }
    }

    pub fn constant_power_neg6_db(law_id: &str) -> Self {
        Self {
            law_id: law_id.to_owned(),
            kind: PanLawKind::ConstantPowerNeg6Db,
            center_attenuation_db: -6.020599913279624,
            compensation: CompensationMode::Uncompensated,
            makeup_gain_db: 0.0,
            power_tolerance: 1e-6,
            center_db_tolerance: 0.05,
            custom_exponent: 2.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanPoint {
    pub pan: f64,
    pub left_gain: f64,
    pub right_gain: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanPointMetrics {
    pub pan: f64,
    pub left_gain: f64,
    pub right_gain: f64,
    pub total_power: f64,
    pub total_amplitude: f64,
    pub power_error: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SweepReport {
    pub law_id: String,
    pub sample_count: usize,
    pub max_power_error: f64,
    pub min_total_power: f64,
    pub max_total_power: f64,
    pub center_left_db: f64,
    pub center_right_db: f64,
    pub applied_makeup_db: f64,
    pub points: Vec<PanPointMetrics>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegistryAuditReport {
    pub law_reports: BTreeMap<String, SweepReport>,
    pub verified_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PanLawError {
    EmptyLawId,
    DuplicateLawId {
        law_id: String,
    },
    UnknownLawId {
        law_id: String,
    },
    NonFiniteParameter {
        field: &'static str,
        value: f64,
    },
    PanOutOfRange {
        pan: f64,
    },
    NegativeGain {
        channel: &'static str,
        value: f64,
    },
    InvalidTolerance {
        field: &'static str,
        value: f64,
    },
    InvalidExponent {
        value: f64,
    },
    CenterAttenuationOutOfRange {
        value_db: f64,
    },
    MakeupGainOutOfRange {
        value_db: f64,
    },
    CenterAttenuationMismatch {
        expected_db: f64,
        actual_db: f64,
        tolerance_db: f64,
    },
    ConstantPowerViolation {
        pan: f64,
        expected_power: f64,
        actual_power: f64,
        tolerance: f64,
    },
    EndpointGainMismatch {
        pan: f64,
        left_gain: f64,
        right_gain: f64,
    },
    SymmetryViolation {
        pan: f64,
        left_at_neg: f64,
        right_at_pos: f64,
        tolerance: f64,
    },
    CompensationMismatch {
        expected_db: f64,
        actual_db: f64,
        tolerance_db: f64,
    },
    InvalidSampleCount {
        count: usize,
    },
}

impl fmt::Display for PanLawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLawId => write!(f, "声像律标识不能为空"),
            Self::DuplicateLawId { law_id } => write!(f, "声像律标识重复：{}", law_id),
            Self::UnknownLawId { law_id } => write!(f, "未找到指定声像律：{}", law_id),
            Self::NonFiniteParameter { field, value } => {
                write!(f, "参数 {} 必须为有限浮点数，当前值为 {}", field, value)
            }
            Self::PanOutOfRange { pan } => {
                write!(f, "声像位置超出允许范围 [-1.0, 1.0]，当前值为 {}", pan)
            }
            Self::NegativeGain { channel, value } => {
                write!(f, "声道 {} 增益不能为负数，当前值为 {}", channel, value)
            }
            Self::InvalidTolerance { field, value } => {
                write!(
                    f,
                    "容差参数 {} 无效，必须大于 0 且有限，当前值为 {}",
                    field, value
                )
            }
            Self::InvalidExponent { value } => {
                write!(
                    f,
                    "自定义幂指数超出允许范围 [0.25, 4.0]，当前值为 {}",
                    value
                )
            }
            Self::CenterAttenuationOutOfRange { value_db } => {
                write!(
                    f,
                    "中心衰减超出允许范围 [-18.0, 0.0] dB，当前值为 {}",
                    value_db
                )
            }
            Self::MakeupGainOutOfRange { value_db } => {
                write!(
                    f,
                    "补偿增益超出允许范围 [-12.0, 18.0] dB，当前值为 {}",
                    value_db
                )
            }
            Self::CenterAttenuationMismatch {
                expected_db,
                actual_db,
                tolerance_db,
            } => write!(
                f,
                "中心衰减与理论值不符：期望 {:.4} dB，实际 {:.4} dB，容差 {:.4} dB",
                expected_db, actual_db, tolerance_db
            ),
            Self::ConstantPowerViolation {
                pan,
                expected_power,
                actual_power,
                tolerance,
            } => write!(
                f,
                "声像位置 {:.4} 违反等功率约束：期望功率 {:.6}，实际功率 {:.6}，容差 {:.6}",
                pan, expected_power, actual_power, tolerance
            ),
            Self::EndpointGainMismatch {
                pan,
                left_gain,
                right_gain,
            } => write!(
                f,
                "端点声像 {:.4} 声道增益异常：左声道 {:.6}，右声道 {:.6}",
                pan, left_gain, right_gain
            ),
            Self::SymmetryViolation {
                pan,
                left_at_neg,
                right_at_pos,
                tolerance,
            } => write!(
                f,
                "声像位置 {:.4} 破坏左右对称性：负向左声道 {:.6}，正向右声道 {:.6}，容差 {:.6}",
                pan, left_at_neg, right_at_pos, tolerance
            ),
            Self::CompensationMismatch {
                expected_db,
                actual_db,
                tolerance_db,
            } => write!(
                f,
                "中心补偿增益不一致：期望 {:.4} dB，实际 {:.4} dB，容差 {:.4} dB",
                expected_db, actual_db, tolerance_db
            ),
            Self::InvalidSampleCount { count } => {
                write!(
                    f,
                    "扫描采样点数量无效，至少需要 3 个奇数点，当前为 {}",
                    count
                )
            }
        }
    }
}

impl Error for PanLawError {}

fn ensure_finite(field: &'static str, value: f64) -> Result<(), PanLawError> {
    if !value.is_finite() {
        return Err(PanLawError::NonFiniteParameter { field, value });
    }
    Ok(())
}

pub fn db_to_linear(db: f64) -> Result<f64, PanLawError> {
    ensure_finite("增益分贝", db)?;
    let linear = 10.0_f64.powf(db / 20.0);
    ensure_finite("线性增益", linear)?;
    Ok(linear)
}

pub fn linear_to_db(gain: f64) -> Result<f64, PanLawError> {
    ensure_finite("线性增益", gain)?;
    if gain < 0.0 {
        return Err(PanLawError::NegativeGain {
            channel: "输入",
            value: gain,
        });
    }
    if gain == 0.0 {
        return Ok(f64::NEG_INFINITY);
    }
    Ok(20.0 * gain.log10())
}

pub fn theoretical_exponent(kind: PanLawKind, custom_exponent: f64) -> Result<f64, PanLawError> {
    match kind {
        PanLawKind::ConstantPowerNeg3Db => Ok(1.0),
        PanLawKind::ConstantPowerNeg4_5Db => Ok(1.5),
        PanLawKind::ConstantPowerNeg6Db => Ok(2.0),
        PanLawKind::CustomPowerLaw => {
            ensure_finite("自定义幂指数", custom_exponent)?;
            if !(0.25..=4.0).contains(&custom_exponent) {
                return Err(PanLawError::InvalidExponent {
                    value: custom_exponent,
                });
            }
            Ok(custom_exponent)
        }
    }
}

pub fn theoretical_center_db(kind: PanLawKind, custom_exponent: f64) -> Result<f64, PanLawError> {
    let exponent = theoretical_exponent(kind, custom_exponent)?;
    let center_gain = core::f64::consts::FRAC_1_SQRT_2.powf(exponent);
    linear_to_db(center_gain)
}

pub fn validate_spec(spec: &PanLawSpec) -> Result<f64, PanLawError> {
    if spec.law_id.trim().is_empty() {
        return Err(PanLawError::EmptyLawId);
    }
    ensure_finite("中心衰减", spec.center_attenuation_db)?;
    ensure_finite("补偿增益", spec.makeup_gain_db)?;
    ensure_finite("功率容差", spec.power_tolerance)?;
    ensure_finite("中心分贝容差", spec.center_db_tolerance)?;

    if spec.power_tolerance <= 0.0 || spec.power_tolerance > 1.0 {
        return Err(PanLawError::InvalidTolerance {
            field: "功率容差",
            value: spec.power_tolerance,
        });
    }
    if spec.center_db_tolerance <= 0.0 || spec.center_db_tolerance > 6.0 {
        return Err(PanLawError::InvalidTolerance {
            field: "中心分贝容差",
            value: spec.center_db_tolerance,
        });
    }
    if !(-18.0..=0.0).contains(&spec.center_attenuation_db) {
        return Err(PanLawError::CenterAttenuationOutOfRange {
            value_db: spec.center_attenuation_db,
        });
    }
    if !(-12.0..=18.0).contains(&spec.makeup_gain_db) {
        return Err(PanLawError::MakeupGainOutOfRange {
            value_db: spec.makeup_gain_db,
        });
    }

    let expected_center_db = theoretical_center_db(spec.kind, spec.custom_exponent)?;
    if (spec.center_attenuation_db - expected_center_db).abs() > spec.center_db_tolerance {
        return Err(PanLawError::CenterAttenuationMismatch {
            expected_db: expected_center_db,
            actual_db: spec.center_attenuation_db,
            tolerance_db: spec.center_db_tolerance,
        });
    }

    let expected_makeup_db = match spec.compensation {
        CompensationMode::Uncompensated => 0.0,
        CompensationMode::CompensateToUnityCenter => -expected_center_db,
        CompensationMode::FixedMakeupDb => spec.makeup_gain_db,
    };

    if spec.compensation != CompensationMode::FixedMakeupDb
        && (spec.makeup_gain_db - expected_makeup_db).abs() > spec.center_db_tolerance
    {
        return Err(PanLawError::CompensationMismatch {
            expected_db: expected_makeup_db,
            actual_db: spec.makeup_gain_db,
            tolerance_db: spec.center_db_tolerance,
        });
    }

    Ok(expected_makeup_db)
}

pub fn evaluate_gains(spec: &PanLawSpec, pan: f64) -> Result<PanPoint, PanLawError> {
    let makeup_db = validate_spec(spec)?;
    ensure_finite("声像位置", pan)?;
    if !(-1.0..=1.0).contains(&pan) {
        return Err(PanLawError::PanOutOfRange { pan });
    }
    let exponent = theoretical_exponent(spec.kind, spec.custom_exponent)?;
    let makeup_linear = db_to_linear(makeup_db)?;
    let theta = (pan + 1.0) * 0.5 * FRAC_PI_2;
    let raw_left = theta.cos().max(0.0).powf(exponent);
    let raw_right = theta.sin().max(0.0).powf(exponent);
    Ok(PanPoint {
        pan,
        left_gain: raw_left * makeup_linear,
        right_gain: raw_right * makeup_linear,
    })
}

pub fn validate_pan_point(
    spec: &PanLawSpec,
    point: &PanPoint,
) -> Result<PanPointMetrics, PanLawError> {
    let makeup_db = validate_spec(spec)?;
    ensure_finite("声像位置", point.pan)?;
    ensure_finite("左声道增益", point.left_gain)?;
    ensure_finite("右声道增益", point.right_gain)?;

    if !(-1.0..=1.0).contains(&point.pan) {
        return Err(PanLawError::PanOutOfRange { pan: point.pan });
    }
    if point.left_gain < 0.0 {
        return Err(PanLawError::NegativeGain {
            channel: "左声道",
            value: point.left_gain,
        });
    }
    if point.right_gain < 0.0 {
        return Err(PanLawError::NegativeGain {
            channel: "右声道",
            value: point.right_gain,
        });
    }

    let makeup_linear = db_to_linear(makeup_db)?;
    if point.pan == -1.0
        && ((point.left_gain - makeup_linear).abs() > spec.power_tolerance
            || point.right_gain.abs() > spec.power_tolerance)
    {
        return Err(PanLawError::EndpointGainMismatch {
            pan: point.pan,
            left_gain: point.left_gain,
            right_gain: point.right_gain,
        });
    }
    if point.pan == 1.0
        && (point.left_gain.abs() > spec.power_tolerance
            || (point.right_gain - makeup_linear).abs() > spec.power_tolerance)
    {
        return Err(PanLawError::EndpointGainMismatch {
            pan: point.pan,
            left_gain: point.left_gain,
            right_gain: point.right_gain,
        });
    }

    let total_power = point.left_gain * point.left_gain + point.right_gain * point.right_gain;
    let total_amplitude = point.left_gain + point.right_gain;
    let expected_power = makeup_linear * makeup_linear;
    let power_error = (total_power - expected_power).abs();

    if spec.kind == PanLawKind::ConstantPowerNeg3Db && power_error > spec.power_tolerance {
        return Err(PanLawError::ConstantPowerViolation {
            pan: point.pan,
            expected_power,
            actual_power: total_power,
            tolerance: spec.power_tolerance,
        });
    }

    Ok(PanPointMetrics {
        pan: point.pan,
        left_gain: point.left_gain,
        right_gain: point.right_gain,
        total_power,
        total_amplitude,
        power_error,
    })
}

pub fn verify_stereo_symmetry(spec: &PanLawSpec, pan: f64) -> Result<(), PanLawError> {
    let neg = evaluate_gains(spec, -pan.abs())?;
    let pos = evaluate_gains(spec, pan.abs())?;
    let left_diff = (neg.left_gain - pos.right_gain).abs();
    let right_diff = (neg.right_gain - pos.left_gain).abs();
    if left_diff > spec.power_tolerance || right_diff > spec.power_tolerance {
        return Err(PanLawError::SymmetryViolation {
            pan: pan.abs(),
            left_at_neg: neg.left_gain,
            right_at_pos: pos.right_gain,
            tolerance: spec.power_tolerance,
        });
    }
    Ok(())
}

pub fn apply_stereo_pan(
    spec: &PanLawSpec,
    pan: f64,
    mono_sample: f64,
) -> Result<(f64, f64), PanLawError> {
    ensure_finite("单声道采样", mono_sample)?;
    let point = evaluate_gains(spec, pan)?;
    Ok((
        mono_sample * point.left_gain,
        mono_sample * point.right_gain,
    ))
}

pub fn validate_sweep(spec: &PanLawSpec, sample_count: usize) -> Result<SweepReport, PanLawError> {
    let makeup_db = validate_spec(spec)?;
    if sample_count < 3 || sample_count.is_multiple_of(2) {
        return Err(PanLawError::InvalidSampleCount {
            count: sample_count,
        });
    }

    let mut points = Vec::with_capacity(sample_count);
    let mut max_power_error = 0.0_f64;
    let mut min_total_power = f64::INFINITY;
    let mut max_total_power = 0.0_f64;

    let step = 2.0 / (sample_count as f64 - 1.0);
    for idx in 0..sample_count {
        let pan = if idx == 0 {
            -1.0
        } else if idx == sample_count - 1 {
            1.0
        } else if idx == sample_count / 2 {
            0.0
        } else {
            (-1.0 + step * idx as f64).clamp(-1.0, 1.0)
        };
        let point = evaluate_gains(spec, pan)?;
        let metrics = validate_pan_point(spec, &point)?;
        if metrics.power_error > max_power_error {
            max_power_error = metrics.power_error;
        }
        if metrics.total_power < min_total_power {
            min_total_power = metrics.total_power;
        }
        if metrics.total_power > max_total_power {
            max_total_power = metrics.total_power;
        }
        points.push(metrics);
    }

    let center = evaluate_gains(spec, 0.0)?;
    let center_left_db = linear_to_db(center.left_gain)?;
    let center_right_db = linear_to_db(center.right_gain)?;

    verify_stereo_symmetry(spec, 0.5)?;
    verify_stereo_symmetry(spec, 1.0)?;

    Ok(SweepReport {
        law_id: spec.law_id.clone(),
        sample_count,
        max_power_error,
        min_total_power,
        max_total_power,
        center_left_db,
        center_right_db,
        applied_makeup_db: makeup_db,
        points,
    })
}

#[derive(Debug, Clone, Default)]
pub struct PanLawRegistry {
    specs: BTreeMap<String, PanLawSpec>,
}

impl PanLawRegistry {
    pub fn new() -> Self {
        Self {
            specs: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, spec: PanLawSpec) -> Result<(), PanLawError> {
        let _ = validate_spec(&spec)?;
        if self.specs.contains_key(&spec.law_id) {
            return Err(PanLawError::DuplicateLawId {
                law_id: spec.law_id,
            });
        }
        self.specs.insert(spec.law_id.clone(), spec);
        Ok(())
    }

    pub fn get(&self, law_id: &str) -> Option<&PanLawSpec> {
        self.specs.get(law_id)
    }

    pub fn remove(&mut self, law_id: &str) -> Result<PanLawSpec, PanLawError> {
        self.specs
            .remove(law_id)
            .ok_or_else(|| PanLawError::UnknownLawId {
                law_id: law_id.to_owned(),
            })
    }

    pub fn registered_ids(&self) -> BTreeSet<String> {
        self.specs.keys().cloned().collect()
    }

    pub fn evaluate(&self, law_id: &str, pan: f64) -> Result<PanPoint, PanLawError> {
        let spec = self
            .specs
            .get(law_id)
            .ok_or_else(|| PanLawError::UnknownLawId {
                law_id: law_id.to_owned(),
            })?;
        evaluate_gains(spec, pan)
    }

    pub fn audit_all(&self, sample_count: usize) -> Result<RegistryAuditReport, PanLawError> {
        let mut law_reports = BTreeMap::new();
        let mut verified_ids = BTreeSet::new();
        for (law_id, spec) in &self.specs {
            let report = validate_sweep(spec, sample_count)?;
            verified_ids.insert(law_id.clone());
            law_reports.insert(law_id.clone(), report);
        }
        Ok(RegistryAuditReport {
            law_reports,
            verified_ids,
        })
    }
}

#[cfg(test)]
mod tests;
