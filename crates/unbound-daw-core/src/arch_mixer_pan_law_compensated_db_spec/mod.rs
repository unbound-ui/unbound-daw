use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_LINEAR_FLOOR: f64 = 1e-12;
const DEFAULT_CENTER_ERR_DB: f64 = 0.05;
const DEFAULT_POWER_RIPPLE_DB: f64 = 0.05;
const DEFAULT_MAX_BOOST_DB: f64 = 6.05;
const SYMMETRY_EPS: f64 = 1e-9;

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum PanLawKind {
    Unity0Db,
    EqualPowerMinus3Db,
    CompromiseMinus45Db,
    LinearMinus6Db,
}

impl PanLawKind {
    pub fn nominal_center_attenuation_db(self) -> f64 {
        match self {
            Self::Unity0Db => 0.0,
            Self::EqualPowerMinus3Db => -3.0,
            Self::CompromiseMinus45Db => -4.5,
            Self::LinearMinus6Db => -6.0,
        }
    }

    pub fn code_label(self) -> &'static str {
        match self {
            Self::Unity0Db => "0dB_UNITY",
            Self::EqualPowerMinus3Db => "-3dB_EQUAL_POWER",
            Self::CompromiseMinus45Db => "-4.5dB_COMPROMISE",
            Self::LinearMinus6Db => "-6dB_LINEAR",
        }
    }

    pub fn center_gain_linear(self) -> f64 {
        db_to_linear(self.nominal_center_attenuation_db())
    }

    pub fn compensation_gain_db(self, compensated: bool) -> f64 {
        if compensated {
            -self.nominal_center_attenuation_db()
        } else {
            0.0
        }
    }

    pub fn compensation_gain_linear(self, compensated: bool) -> f64 {
        db_to_linear(self.compensation_gain_db(compensated))
    }

    pub fn raw_gains(self, pan: f64) -> Result<(f64, f64), PanLawError> {
        validate_pan_position(pan)?;
        let u = (pan + 1.0) * 0.5;
        let angle = u * core::f64::consts::FRAC_PI_2;
        let pair = match self {
            Self::Unity0Db => {
                let left = if pan <= 0.0 { 1.0 } else { 1.0 - pan };
                let right = if pan >= 0.0 { 1.0 } else { 1.0 + pan };
                (left, right)
            }
            Self::EqualPowerMinus3Db => (angle.cos(), angle.sin()),
            Self::CompromiseMinus45Db => {
                let left = angle.cos().max(0.0).powf(1.5);
                let right = angle.sin().max(0.0).powf(1.5);
                (left, right)
            }
            Self::LinearMinus6Db => (1.0 - u, u),
        };
        if !pair.0.is_finite() || !pair.1.is_finite() {
            return Err(PanLawError::NonFiniteMetric(
                "原始声像增益计算出现非有限数值".to_string(),
            ));
        }
        Ok(pair)
    }

    pub fn compute_gains(self, pan: f64, compensated: bool) -> Result<PanStereoGain, PanLawError> {
        let (raw_left, raw_right) = self.raw_gains(pan)?;
        let comp = self.compensation_gain_linear(compensated);
        let left_linear = raw_left * comp;
        let right_linear = raw_right * comp;
        if !left_linear.is_finite() || !right_linear.is_finite() {
            return Err(PanLawError::NonFiniteMetric(
                "补偿后声像增益计算出现非有限数值".to_string(),
            ));
        }
        let left_db = linear_to_db(left_linear);
        let right_db = linear_to_db(right_linear);
        let sum_linear = left_linear + right_linear;
        let sum_power = left_linear * left_linear + right_linear * right_linear;
        let balance_db = compute_balance_db(left_linear, right_linear);
        Ok(PanStereoGain {
            pan,
            left_linear,
            right_linear,
            left_db,
            right_db,
            sum_linear,
            sum_power,
            balance_db,
        })
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PanStereoGain {
    pub pan: f64,
    pub left_linear: f64,
    pub right_linear: f64,
    pub left_db: f64,
    pub right_db: f64,
    pub sum_linear: f64,
    pub sum_power: f64,
    pub balance_db: f64,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum StereoBalanceMode {
    MonoSum,
    EqualPower,
    PeakPreserving,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanLawSpec {
    pub law: PanLawKind,
    pub center_compensated: bool,
    pub balance_mode: StereoBalanceMode,
    pub max_center_error_db: f64,
    pub max_power_ripple_db: f64,
    pub max_compensated_boost_db: f64,
    pub sample_points: Vec<f64>,
}

impl PanLawSpec {
    pub fn new(
        law: PanLawKind,
        center_compensated: bool,
        balance_mode: StereoBalanceMode,
        max_center_error_db: f64,
        max_power_ripple_db: f64,
        max_compensated_boost_db: f64,
        sample_points: Vec<f64>,
    ) -> Result<Self, PanLawError> {
        if !max_center_error_db.is_finite() || max_center_error_db < 0.0 {
            return Err(PanLawError::InvalidTolerance(
                "中心误差容限必须为非负有限数值".to_string(),
            ));
        }
        if !max_power_ripple_db.is_finite() || max_power_ripple_db < 0.0 {
            return Err(PanLawError::InvalidTolerance(
                "功率纹包容限必须为非负有限数值".to_string(),
            ));
        }
        if !max_compensated_boost_db.is_finite() || max_compensated_boost_db < 0.0 {
            return Err(PanLawError::InvalidTolerance(
                "补偿增益上限必须为非负有限数值".to_string(),
            ));
        }
        if sample_points.is_empty() {
            return Err(PanLawError::EmptySampleGrid(
                "声像校验采样点列表不能为空".to_string(),
            ));
        }
        for &pan in &sample_points {
            validate_pan_position(pan)?;
        }
        Ok(Self {
            law,
            center_compensated,
            balance_mode,
            max_center_error_db,
            max_power_ripple_db,
            max_compensated_boost_db,
            sample_points,
        })
    }

    pub fn default_for(law: PanLawKind, center_compensated: bool) -> Self {
        let balance_mode = match law {
            PanLawKind::Unity0Db => StereoBalanceMode::PeakPreserving,
            PanLawKind::EqualPowerMinus3Db => StereoBalanceMode::EqualPower,
            PanLawKind::CompromiseMinus45Db => StereoBalanceMode::PeakPreserving,
            PanLawKind::LinearMinus6Db => StereoBalanceMode::MonoSum,
        };
        Self {
            law,
            center_compensated,
            balance_mode,
            max_center_error_db: DEFAULT_CENTER_ERR_DB,
            max_power_ripple_db: DEFAULT_POWER_RIPPLE_DB,
            max_compensated_boost_db: DEFAULT_MAX_BOOST_DB,
            sample_points: vec![-1.0, -0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 1.0],
        }
    }

    pub fn validate_all(&self) -> Result<PanLawAuditReport, PanLawError> {
        let mut samples = BTreeMap::new();
        let mut checked_points = BTreeSet::new();
        let mut violations = Vec::new();

        let center = self.law.compute_gains(0.0, self.center_compensated)?;
        let expected_center_db = if self.center_compensated {
            0.0
        } else {
            self.law.nominal_center_attenuation_db()
        };

        let left_center_err = (center.left_db - expected_center_db).abs();
        let right_center_err = (center.right_db - expected_center_db).abs();
        if left_center_err > self.max_center_error_db || right_center_err > self.max_center_error_db
        {
            violations.push(PanLawViolation {
                code: "CENTER_GAIN_MISMATCH".to_string(),
                pan: 0.0,
                message: format!(
                    "中心增益偏差超出容限: 左={:.4}dB 右={:.4}dB 预期={:.4}dB",
                    center.left_db, center.right_db, expected_center_db
                ),
            });
        }

        let mut min_power_db = f64::INFINITY;
        let mut max_power_db = f64::NEG_INFINITY;
        let mut min_mono_db = f64::INFINITY;
        let mut max_mono_db = f64::NEG_INFINITY;
        let mut max_boost_db = f64::NEG_INFINITY;
        let mut max_abs_balance_db = 0.0_f64;

        for &pan in &self.sample_points {
            let gain = self.law.compute_gains(pan, self.center_compensated)?;
            let bps = pan_to_bps(pan)?;
            samples.insert(bps, gain);
            checked_points.insert(bps);

            let power_db = power_to_db(gain.sum_power);
            let mono_db = linear_to_db(gain.sum_linear);
            min_power_db = min_power_db.min(power_db);
            max_power_db = max_power_db.max(power_db);
            min_mono_db = min_mono_db.min(mono_db);
            max_mono_db = max_mono_db.max(mono_db);

            let point_peak_db = gain.left_db.max(gain.right_db);
            max_boost_db = max_boost_db.max(point_peak_db);

            if gain.balance_db.is_finite() {
                max_abs_balance_db = max_abs_balance_db.max(gain.balance_db.abs());
            }

            if point_peak_db > self.max_compensated_boost_db {
                violations.push(PanLawViolation {
                    code: "BOOST_LIMIT_EXCEEDED".to_string(),
                    pan,
                    message: format!(
                        "声像位置 {:.2} 峰值补偿增益 {:.4}dB 超过上限 {:.4}dB",
                        pan, point_peak_db, self.max_compensated_boost_db
                    ),
                });
            }

            if let Err(err) =
                check_stereo_balance_symmetry(self.law, pan, self.center_compensated, SYMMETRY_EPS)
            {
                violations.push(PanLawViolation {
                    code: "SYMMETRY_BROKEN".to_string(),
                    pan,
                    message: err.to_string(),
                });
            }
        }

        let power_ripple_db = if min_power_db.is_finite() && max_power_db.is_finite() {
            max_power_db - min_power_db
        } else {
            return Err(PanLawError::NonFiniteMetric(
                "功率纹波统计出现非有限数值".to_string(),
            ));
        };

        let mono_sum_ripple_db = if min_mono_db.is_finite() && max_mono_db.is_finite() {
            max_mono_db - min_mono_db
        } else {
            return Err(PanLawError::NonFiniteMetric(
                "单声道叠加纹波统计出现非有限数值".to_string(),
            ));
        };

        match self.balance_mode {
            StereoBalanceMode::EqualPower => {
                if power_ripple_db > self.max_power_ripple_db {
                    violations.push(PanLawViolation {
                        code: "EQUAL_POWER_RIPPLE".to_string(),
                        pan: 0.0,
                        message: format!(
                            "等功率纹波 {:.4}dB 超过容限 {:.4}dB",
                            power_ripple_db, self.max_power_ripple_db
                        ),
                    });
                }
            }
            StereoBalanceMode::MonoSum => {
                if mono_sum_ripple_db > self.max_power_ripple_db {
                    violations.push(PanLawViolation {
                        code: "MONO_SUM_RIPPLE".to_string(),
                        pan: 0.0,
                        message: format!(
                            "单声道叠加纹波 {:.4}dB 超过容限 {:.4}dB",
                            mono_sum_ripple_db, self.max_power_ripple_db
                        ),
                    });
                }
            }
            StereoBalanceMode::PeakPreserving => {
                let comp_cap = if self.center_compensated {
                    self.max_compensated_boost_db
                } else {
                    SYMMETRY_EPS
                };
                if max_boost_db > comp_cap {
                    violations.push(PanLawViolation {
                        code: "PEAK_ENVELOPE_EXCEEDED".to_string(),
                        pan: 0.0,
                        message: format!(
                            "峰值包络 {:.4}dB 超过允许上限 {:.4}dB",
                            max_boost_db, comp_cap
                        ),
                    });
                }
            }
        }

        Ok(PanLawAuditReport {
            law: self.law,
            center_compensated: self.center_compensated,
            center_left_db: center.left_db,
            center_right_db: center.right_db,
            max_abs_balance_db,
            power_ripple_db,
            mono_sum_ripple_db,
            max_boost_db,
            samples,
            checked_points,
            violations,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanLawViolation {
    pub code: String,
    pub pan: f64,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanLawAuditReport {
    pub law: PanLawKind,
    pub center_compensated: bool,
    pub center_left_db: f64,
    pub center_right_db: f64,
    pub max_abs_balance_db: f64,
    pub power_ripple_db: f64,
    pub mono_sum_ripple_db: f64,
    pub max_boost_db: f64,
    pub samples: BTreeMap<i32, PanStereoGain>,
    pub checked_points: BTreeSet<i32>,
    pub violations: Vec<PanLawViolation>,
}

impl PanLawAuditReport {
    pub fn is_valid(&self) -> bool {
        self.violations.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PanLawError {
    InvalidPanPosition(String),
    InvalidTolerance(String),
    EmptySampleGrid(String),
    NonFiniteMetric(String),
    CompensationExceeded(String),
}

impl fmt::Display for PanLawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPanPosition(msg) => write!(f, "无效声像位置: {}", msg),
            Self::InvalidTolerance(msg) => write!(f, "无效容限参数: {}", msg),
            Self::EmptySampleGrid(msg) => write!(f, "空采样网格: {}", msg),
            Self::NonFiniteMetric(msg) => write!(f, "非有限度量值: {}", msg),
            Self::CompensationExceeded(msg) => write!(f, "补偿越界: {}", msg),
        }
    }
}

impl Error for PanLawError {}

pub fn validate_pan_position(pan: f64) -> Result<(), PanLawError> {
    if !pan.is_finite() || !(-1.0..=1.0).contains(&pan) {
        return Err(PanLawError::InvalidPanPosition(format!(
            "声像值 {} 超出 [-1.0, 1.0] 范围或非有限数值",
            pan
        )));
    }
    Ok(())
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 0.0 {
        f64::NEG_INFINITY
    } else {
        20.0 * linear.log10()
    }
}

pub fn power_to_db(power: f64) -> f64 {
    if !power.is_finite() || power <= 0.0 {
        f64::NEG_INFINITY
    } else {
        10.0 * power.log10()
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn pan_to_bps(pan: f64) -> Result<i32, PanLawError> {
    validate_pan_position(pan)?;
    Ok((pan * 10000.0).round() as i32)
}

pub fn compute_balance_db(left_linear: f64, right_linear: f64) -> f64 {
    if left_linear <= MIN_LINEAR_FLOOR && right_linear <= MIN_LINEAR_FLOOR {
        0.0
    } else if left_linear <= MIN_LINEAR_FLOOR {
        f64::INFINITY
    } else if right_linear <= MIN_LINEAR_FLOOR {
        f64::NEG_INFINITY
    } else {
        20.0 * (right_linear / left_linear).log10()
    }
}

pub fn check_stereo_balance_symmetry(
    law: PanLawKind,
    pan: f64,
    compensated: bool,
    tolerance: f64,
) -> Result<(), PanLawError> {
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(PanLawError::InvalidTolerance(
            "对称性容限必须为非负有限数值".to_string(),
        ));
    }
    let pos = law.compute_gains(pan, compensated)?;
    let neg = law.compute_gains(-pan, compensated)?;
    let lr_diff = (pos.left_linear - neg.right_linear).abs();
    let rl_diff = (pos.right_linear - neg.left_linear).abs();
    if lr_diff > tolerance || rl_diff > tolerance {
        return Err(PanLawError::CompensationExceeded(format!(
            "声像 {:.2} 与 {:.2} 左右对称误差超限: lr={:.8} rl={:.8}",
            pan, -pan, lr_diff, rl_diff
        )));
    }
    Ok(())
}

pub fn evaluate_pan_law_matrix(
    laws: &[PanLawKind],
    compensated_flags: &[bool],
) -> Result<BTreeMap<String, PanLawAuditReport>, PanLawError> {
    let mut matrix = BTreeMap::new();
    for &law in laws {
        for &compensated in compensated_flags {
            let spec = PanLawSpec::default_for(law, compensated);
            let report = spec.validate_all()?;
            let key = format!(
                "{}:{}",
                law.code_label(),
                if compensated { "COMP" } else { "RAW" }
            );
            matrix.insert(key, report);
        }
    }
    Ok(matrix)
}

#[cfg(test)]
mod tests;
