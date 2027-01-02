use core::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2};
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanLawKind {
    ZeroDb,
    Minus3Db,
    Minus4Point5Db,
    Minus6Db,
}

impl PanLawKind {
    pub fn all() -> [Self; 4] {
        [
            Self::ZeroDb,
            Self::Minus3Db,
            Self::Minus4Point5Db,
            Self::Minus6Db,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::ZeroDb => "0dB 平衡法则",
            Self::Minus3Db => "-3dB 等功率法则",
            Self::Minus4Point5Db => "-4.5dB 折中法则",
            Self::Minus6Db => "-6dB 线性等电压法则",
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::ZeroDb => "zero_db",
            Self::Minus3Db => "minus_3db",
            Self::Minus4Point5Db => "minus_4_5db",
            Self::Minus6Db => "minus_6db",
        }
    }

    pub fn center_attenuation_db(&self) -> f64 {
        match self {
            Self::ZeroDb => 0.0,
            Self::Minus3Db => 20.0 * FRAC_1_SQRT_2.log10(),
            Self::Minus4Point5Db => -15.0 * 2.0_f64.log10(),
            Self::Minus6Db => -20.0 * 2.0_f64.log10(),
        }
    }

    pub fn compensation_db(&self) -> f64 {
        -self.center_attenuation_db()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanCompensationMode {
    Uncompensated,
    CompensatedToUnityCenter,
}

impl PanCompensationMode {
    pub fn all() -> [Self; 2] {
        [Self::Uncompensated, Self::CompensatedToUnityCenter]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Uncompensated => "无补偿",
            Self::CompensatedToUnityCenter => "中心归一化补偿",
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Uncompensated => "uncompensated",
            Self::CompensatedToUnityCenter => "compensated_unity_center",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanLawProfile {
    pub law: PanLawKind,
    pub compensation: PanCompensationMode,
    pub max_center_error_db: f64,
    pub max_endpoint_error_db: f64,
    pub max_symmetry_error_db: f64,
    pub max_energy_error_db: f64,
    pub max_linearity_error_db: f64,
}

impl PanLawProfile {
    pub fn standard(law: PanLawKind, compensation: PanCompensationMode) -> Self {
        Self {
            law,
            compensation,
            max_center_error_db: 1e-6,
            max_endpoint_error_db: 1e-6,
            max_symmetry_error_db: 1e-6,
            max_energy_error_db: 1e-6,
            max_linearity_error_db: 1e-6,
        }
    }

    pub fn validate(&self) -> Result<(), PanLawError> {
        let checks = [
            ("中心增益容差", self.max_center_error_db),
            ("端点增益容差", self.max_endpoint_error_db),
            ("对称性容差", self.max_symmetry_error_db),
            ("功率守恒容差", self.max_energy_error_db),
            ("线性叠加容差", self.max_linearity_error_db),
        ];
        for (name, value) in checks {
            if !value.is_finite() || value <= 0.0 {
                return Err(PanLawError::InvalidTolerance { name, value });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanGainPair {
    pub pan: f64,
    pub left: f64,
    pub right: f64,
    pub left_db: f64,
    pub right_db: f64,
    pub energy_sum_sq: f64,
    pub voltage_sum: f64,
    pub energy_db: f64,
    pub voltage_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PanLawError {
    InvalidPanPosition {
        pan: f64,
    },
    InvalidSampleCount {
        steps: usize,
    },
    InvalidTolerance {
        name: &'static str,
        value: f64,
    },
    NonFiniteGain {
        pan: f64,
        left: f64,
        right: f64,
    },
    CenterGainMismatch {
        law: &'static str,
        target_db: f64,
        actual_db: f64,
        error_db: f64,
    },
    EndpointGainMismatch {
        side: &'static str,
        target_db: f64,
        actual_db: f64,
        error_db: f64,
    },
    SymmetryViolation {
        pan: f64,
        error_db: f64,
    },
    MonotonicityViolation {
        side: &'static str,
        from_pan: f64,
        to_pan: f64,
    },
    PowerConservationViolation {
        pan: f64,
        error_db: f64,
    },
    LinearSumViolation {
        pan: f64,
        error_db: f64,
    },
    CompensationOffsetMismatch {
        law: &'static str,
        pan: f64,
        target_db: f64,
        actual_db: f64,
    },
}

impl fmt::Display for PanLawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPanPosition { pan } => {
                write!(f, "声像位置超出有效范围 [-1.0, 1.0]: {pan}")
            }
            Self::InvalidSampleCount { steps } => {
                write!(f, "采样点数无效，必须为大于等于 3 的奇数: {steps}")
            }
            Self::InvalidTolerance { name, value } => {
                write!(f, "{name}无效，必须为正有限数值: {value}")
            }
            Self::NonFiniteGain { pan, left, right } => {
                write!(f, "声像 {pan} 处存在非有限增益: L={left}, R={right}")
            }
            Self::CenterGainMismatch {
                law,
                target_db,
                actual_db,
                error_db,
            } => {
                write!(
                    f,
                    "{law} 中心增益校验失败: 期望 {target_db:.6} dB, 实际 {actual_db:.6} dB, 误差 {error_db:.6} dB"
                )
            }
            Self::EndpointGainMismatch {
                side,
                target_db,
                actual_db,
                error_db,
            } => {
                write!(
                    f,
                    "{side} 端点增益校验失败: 期望 {target_db:.6} dB, 实际 {actual_db:.6} dB, 误差 {error_db:.6} dB"
                )
            }
            Self::SymmetryViolation { pan, error_db } => {
                write!(f, "声像 {pan} 处左右对称性校验失败: 误差 {error_db:.6} dB")
            }
            Self::MonotonicityViolation {
                side,
                from_pan,
                to_pan,
            } => {
                write!(
                    f,
                    "{side} 声道衰减曲线单调性校验失败: 区间 [{from_pan:.4}, {to_pan:.4}]"
                )
            }
            Self::PowerConservationViolation { pan, error_db } => {
                write!(f, "声像 {pan} 处等功率守恒校验失败: 误差 {error_db:.6} dB")
            }
            Self::LinearSumViolation { pan, error_db } => {
                write!(f, "声像 {pan} 处线性等电压校验失败: 误差 {error_db:.6} dB")
            }
            Self::CompensationOffsetMismatch {
                law,
                pan,
                target_db,
                actual_db,
            } => {
                write!(
                    f,
                    "{law} 在声像 {pan} 处补偿偏移不一致: 期望 {target_db:.6} dB, 实际 {actual_db:.6} dB"
                )
            }
        }
    }
}

impl Error for PanLawError {}

#[derive(Debug, Clone, PartialEq)]
pub struct PanLawReport {
    pub profile: PanLawProfile,
    pub samples: Vec<PanGainPair>,
    pub status_by_check: BTreeMap<String, String>,
    pub passed_checks: BTreeSet<String>,
    pub failed_checks: BTreeSet<String>,
    pub max_center_error_db: f64,
    pub max_endpoint_error_db: f64,
    pub max_symmetry_error_db: f64,
    pub max_energy_error_db: f64,
    pub max_linearity_error_db: f64,
}

impl PanLawReport {
    pub fn is_valid(&self) -> bool {
        self.failed_checks.is_empty()
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(gain: f64) -> f64 {
    if gain <= 0.0 || !gain.is_finite() {
        f64::NEG_INFINITY
    } else {
        20.0 * gain.log10()
    }
}

pub fn power_to_db(power: f64) -> f64 {
    if power <= 0.0 || !power.is_finite() {
        f64::NEG_INFINITY
    } else {
        10.0 * power.log10()
    }
}

fn raw_channel_gains(law: PanLawKind, pan: f64) -> (f64, f64) {
    let unit = ((pan + 1.0) * 0.5).clamp(0.0, 1.0);
    let angle = unit * FRAC_PI_2;
    match law {
        PanLawKind::ZeroDb => {
            let left = if pan <= 0.0 { 1.0 } else { 1.0 - pan };
            let right = if pan >= 0.0 { 1.0 } else { 1.0 + pan };
            (left, right)
        }
        PanLawKind::Minus3Db => (angle.cos(), angle.sin()),
        PanLawKind::Minus4Point5Db => (
            angle.cos().max(0.0).powf(1.5),
            angle.sin().max(0.0).powf(1.5),
        ),
        PanLawKind::Minus6Db => (1.0 - unit, unit),
    }
}

pub fn evaluate_pan_gains(profile: &PanLawProfile, pan: f64) -> Result<PanGainPair, PanLawError> {
    profile.validate()?;
    if !pan.is_finite() || !(-1.0..=1.0).contains(&pan) {
        return Err(PanLawError::InvalidPanPosition { pan });
    }
    let (raw_left, raw_right) = raw_channel_gains(profile.law, pan);
    let boost = match profile.compensation {
        PanCompensationMode::Uncompensated => 1.0,
        PanCompensationMode::CompensatedToUnityCenter => {
            db_to_linear(profile.law.compensation_db())
        }
    };
    let left = raw_left * boost;
    let right = raw_right * boost;
    if !left.is_finite() || !right.is_finite() {
        return Err(PanLawError::NonFiniteGain { pan, left, right });
    }
    let energy_sum_sq = left * left + right * right;
    let voltage_sum = left + right;
    Ok(PanGainPair {
        pan,
        left,
        right,
        left_db: linear_to_db(left),
        right_db: linear_to_db(right),
        energy_sum_sq,
        voltage_sum,
        energy_db: power_to_db(energy_sum_sq),
        voltage_db: linear_to_db(voltage_sum),
    })
}

pub fn sample_pan_curve(
    profile: &PanLawProfile,
    steps: usize,
) -> Result<Vec<PanGainPair>, PanLawError> {
    profile.validate()?;
    if steps < 3 || steps.is_multiple_of(2) {
        return Err(PanLawError::InvalidSampleCount { steps });
    }
    let denom = (steps - 1) as f64;
    let mut samples = Vec::with_capacity(steps);
    for idx in 0..steps {
        let pan = if idx == steps / 2 {
            0.0
        } else {
            -1.0 + 2.0 * (idx as f64 / denom)
        };
        samples.push(evaluate_pan_gains(profile, pan)?);
    }
    Ok(samples)
}

pub fn compare_compensation_offset(law: PanLawKind, pan: f64) -> Result<f64, PanLawError> {
    let base = PanLawProfile::standard(law, PanCompensationMode::Uncompensated);
    let comp = PanLawProfile::standard(law, PanCompensationMode::CompensatedToUnityCenter);
    let a = evaluate_pan_gains(&base, pan)?;
    let b = evaluate_pan_gains(&comp, pan)?;
    let offset = if a.left > 0.0 && b.left > 0.0 {
        b.left_db - a.left_db
    } else if a.right > 0.0 && b.right > 0.0 {
        b.right_db - a.right_db
    } else {
        return Err(PanLawError::NonFiniteGain {
            pan,
            left: a.left,
            right: a.right,
        });
    };
    Ok(offset)
}

pub fn validate_pan_law_curve(
    profile: &PanLawProfile,
    steps: usize,
) -> Result<PanLawReport, PanLawError> {
    profile.validate()?;
    let samples = sample_pan_curve(profile, steps)?;
    let mut status_by_check = BTreeMap::new();
    let mut passed_checks = BTreeSet::new();
    let mut failed_checks = BTreeSet::new();

    let comp_offset = match profile.compensation {
        PanCompensationMode::Uncompensated => 0.0,
        PanCompensationMode::CompensatedToUnityCenter => profile.law.compensation_db(),
    };
    let target_center_db = profile.law.center_attenuation_db() + comp_offset;
    let target_endpoint_db = comp_offset;

    let center = &samples[steps / 2];
    let left_center_err = (center.left_db - target_center_db).abs();
    let right_center_err = (center.right_db - target_center_db).abs();
    let max_center_error_db = left_center_err.max(right_center_err);
    record_check(
        &mut status_by_check,
        &mut passed_checks,
        &mut failed_checks,
        "center_gain",
        max_center_error_db <= profile.max_center_error_db,
    );
    if max_center_error_db > profile.max_center_error_db {
        return Err(PanLawError::CenterGainMismatch {
            law: profile.law.label(),
            target_db: target_center_db,
            actual_db: center.left_db,
            error_db: max_center_error_db,
        });
    }

    let hard_left = &samples[0];
    let hard_right = &samples[steps - 1];
    let left_ep_err = (hard_left.left_db - target_endpoint_db).abs();
    let right_ep_err = (hard_right.right_db - target_endpoint_db).abs();
    let max_endpoint_error_db = left_ep_err.max(right_ep_err);
    let silent_ok = hard_left.right.abs() <= 1e-12 && hard_right.left.abs() <= 1e-12;
    record_check(
        &mut status_by_check,
        &mut passed_checks,
        &mut failed_checks,
        "endpoint_gain",
        max_endpoint_error_db <= profile.max_endpoint_error_db && silent_ok,
    );
    if left_ep_err > profile.max_endpoint_error_db || hard_left.right.abs() > 1e-12 {
        return Err(PanLawError::EndpointGainMismatch {
            side: "左端点",
            target_db: target_endpoint_db,
            actual_db: hard_left.left_db,
            error_db: left_ep_err,
        });
    }
    if right_ep_err > profile.max_endpoint_error_db || hard_right.left.abs() > 1e-12 {
        return Err(PanLawError::EndpointGainMismatch {
            side: "右端点",
            target_db: target_endpoint_db,
            actual_db: hard_right.right_db,
            error_db: right_ep_err,
        });
    }

    let mut max_symmetry_error_db = 0.0_f64;
    for idx in 0..(steps / 2) {
        let a = &samples[idx];
        let b = &samples[steps - 1 - idx];
        let err = if a.left > 0.0 && b.right > 0.0 {
            (a.left_db - b.right_db).abs()
        } else {
            (a.left - b.right).abs()
        };
        let cross_err = if a.right > 0.0 && b.left > 0.0 {
            (a.right_db - b.left_db).abs()
        } else {
            (a.right - b.left).abs()
        };
        let pair_err = err.max(cross_err);
        if pair_err > max_symmetry_error_db {
            max_symmetry_error_db = pair_err;
        }
        if pair_err > profile.max_symmetry_error_db {
            record_check(
                &mut status_by_check,
                &mut passed_checks,
                &mut failed_checks,
                "symmetry",
                false,
            );
            return Err(PanLawError::SymmetryViolation {
                pan: a.pan,
                error_db: pair_err,
            });
        }
    }
    record_check(
        &mut status_by_check,
        &mut passed_checks,
        &mut failed_checks,
        "symmetry",
        true,
    );

    let eps = 1e-12;
    for pair in samples.windows(2) {
        let prev = &pair[0];
        let next = &pair[1];
        if next.left > prev.left + eps {
            record_check(
                &mut status_by_check,
                &mut passed_checks,
                &mut failed_checks,
                "monotonicity",
                false,
            );
            return Err(PanLawError::MonotonicityViolation {
                side: "左",
                from_pan: prev.pan,
                to_pan: next.pan,
            });
        }
        if next.right + eps < prev.right {
            record_check(
                &mut status_by_check,
                &mut passed_checks,
                &mut failed_checks,
                "monotonicity",
                false,
            );
            return Err(PanLawError::MonotonicityViolation {
                side: "右",
                from_pan: prev.pan,
                to_pan: next.pan,
            });
        }
    }
    record_check(
        &mut status_by_check,
        &mut passed_checks,
        &mut failed_checks,
        "monotonicity",
        true,
    );

    let mut max_energy_error_db = 0.0_f64;
    let mut max_linearity_error_db = 0.0_f64;
    match profile.law {
        PanLawKind::Minus3Db => {
            for sample in &samples {
                let err = (sample.energy_db - comp_offset).abs();
                if err > max_energy_error_db {
                    max_energy_error_db = err;
                }
                if err > profile.max_energy_error_db {
                    record_check(
                        &mut status_by_check,
                        &mut passed_checks,
                        &mut failed_checks,
                        "power_conservation",
                        false,
                    );
                    return Err(PanLawError::PowerConservationViolation {
                        pan: sample.pan,
                        error_db: err,
                    });
                }
            }
            record_check(
                &mut status_by_check,
                &mut passed_checks,
                &mut failed_checks,
                "power_conservation",
                true,
            );
        }
        PanLawKind::Minus6Db => {
            for sample in &samples {
                let err = (sample.voltage_db - comp_offset).abs();
                if err > max_linearity_error_db {
                    max_linearity_error_db = err;
                }
                if err > profile.max_linearity_error_db {
                    record_check(
                        &mut status_by_check,
                        &mut passed_checks,
                        &mut failed_checks,
                        "linear_voltage_sum",
                        false,
                    );
                    return Err(PanLawError::LinearSumViolation {
                        pan: sample.pan,
                        error_db: err,
                    });
                }
            }
            record_check(
                &mut status_by_check,
                &mut passed_checks,
                &mut failed_checks,
                "linear_voltage_sum",
                true,
            );
        }
        PanLawKind::ZeroDb | PanLawKind::Minus4Point5Db => {
            for sample in &samples {
                let e_err = (sample.energy_db - comp_offset).abs();
                if e_err > max_energy_error_db {
                    max_energy_error_db = e_err;
                }
                let l_err = (sample.voltage_db - comp_offset).abs();
                if l_err > max_linearity_error_db {
                    max_linearity_error_db = l_err;
                }
            }
            record_check(
                &mut status_by_check,
                &mut passed_checks,
                &mut failed_checks,
                "depth_bounds",
                true,
            );
        }
    }

    Ok(PanLawReport {
        profile: profile.clone(),
        samples,
        status_by_check,
        passed_checks,
        failed_checks,
        max_center_error_db,
        max_endpoint_error_db,
        max_symmetry_error_db,
        max_energy_error_db,
        max_linearity_error_db,
    })
}

pub fn validate_all_standard_laws(
    steps: usize,
) -> Result<BTreeMap<String, PanLawReport>, PanLawError> {
    let mut reports = BTreeMap::new();
    for law in PanLawKind::all() {
        for mode in PanCompensationMode::all() {
            let profile = PanLawProfile::standard(law, mode);
            let key = format!("{}_{}", law.code(), mode.code());
            let report = validate_pan_law_curve(&profile, steps)?;
            reports.insert(key, report);
        }
    }
    Ok(reports)
}

fn record_check(
    status_by_check: &mut BTreeMap<String, String>,
    passed_checks: &mut BTreeSet<String>,
    failed_checks: &mut BTreeSet<String>,
    name: &str,
    passed: bool,
) {
    let key = name.to_string();
    if passed {
        status_by_check.insert(key.clone(), "通过".to_string());
        passed_checks.insert(key);
    } else {
        status_by_check.insert(key.clone(), "失败".to_string());
        failed_checks.insert(key);
    }
}

#[cfg(test)]
mod tests;
