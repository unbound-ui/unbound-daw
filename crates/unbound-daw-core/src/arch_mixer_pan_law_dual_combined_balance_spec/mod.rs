use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, SQRT_2};
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const EPSILON: f64 = 1e-9;
const MIN_LINEAR_FLOOR: f64 = 1e-12;
const MIN_CENTER_DB: f64 = -12.0;
const MAX_CENTER_DB: f64 = 0.0;
const DEFAULT_HEADROOM_DB: f64 = 6.0;
const MAX_ALLOWED_HEADROOM_DB: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanLaw {
    ZeroDb,
    MinusThreeDb,
    MinusFourPointFiveDb,
    MinusSixDb,
    EqualPowerSinCos,
    LinearMinusSixDb,
    CustomAttenuation { center_db: f64 },
}

impl PanLaw {
    pub fn center_attenuation_db(self) -> f64 {
        match self {
            Self::ZeroDb => 0.0,
            Self::MinusThreeDb | Self::EqualPowerSinCos => 20.0 * (SQRT_2 * 0.5).log10(),
            Self::MinusFourPointFiveDb => 20.0 * (FRAC_PI_4.cos().powf(1.5)).log10(),
            Self::MinusSixDb | Self::LinearMinusSixDb => 20.0 * 0.5_f64.log10(),
            Self::CustomAttenuation { center_db } => center_db,
        }
    }

    pub fn center_exponent(self) -> f64 {
        match self {
            Self::ZeroDb => 0.0,
            Self::MinusThreeDb | Self::EqualPowerSinCos => 1.0,
            Self::MinusFourPointFiveDb => 1.5,
            Self::MinusSixDb | Self::LinearMinusSixDb => 2.0,
            Self::CustomAttenuation { center_db } => {
                let target_linear = db_to_linear(center_db).max(MIN_LINEAR_FLOOR);
                let base = FRAC_PI_4.cos().max(MIN_LINEAR_FLOOR);
                target_linear.ln() / base.ln()
            }
        }
    }

    pub fn validate(self) -> Result<(), PanSpecError> {
        if let Self::CustomAttenuation { center_db } = self {
            if !center_db.is_finite() || !(MIN_CENTER_DB..=MAX_CENTER_DB).contains(&center_db) {
                return Err(PanSpecError::InvalidCenterDb { value: center_db });
            }
        }
        Ok(())
    }

    pub fn pan_pair_gains(self, pan: f64) -> (f64, f64) {
        let clamped = pan.clamp(-1.0, 1.0);
        let t = (clamped + 1.0) * 0.5;
        match self {
            Self::ZeroDb => {
                let left = (2.0 * (1.0 - t)).clamp(0.0, 1.0);
                let right = (2.0 * t).clamp(0.0, 1.0);
                (left, right)
            }
            Self::LinearMinusSixDb | Self::MinusSixDb => (1.0 - t, t),
            Self::EqualPowerSinCos | Self::MinusThreeDb => {
                let angle = t * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::MinusFourPointFiveDb => {
                let angle = t * FRAC_PI_2;
                (angle.cos().powf(1.5), angle.sin().powf(1.5))
            }
            Self::CustomAttenuation { .. } => {
                let exponent = self.center_exponent();
                let angle = t * FRAC_PI_2;
                (
                    angle.cos().max(0.0).powf(exponent),
                    angle.sin().max(0.0).powf(exponent),
                )
            }
        }
    }

    pub fn balance_gains(self, pan: f64) -> (f64, f64) {
        let clamped = pan.clamp(-1.0, 1.0);
        if clamped < 0.0 {
            let atten = 1.0 + clamped;
            match self {
                Self::ZeroDb => (1.0, atten.clamp(0.0, 1.0)),
                Self::LinearMinusSixDb | Self::MinusSixDb => (1.0, atten.clamp(0.0, 1.0)),
                Self::EqualPowerSinCos | Self::MinusThreeDb => {
                    let angle = (atten.clamp(0.0, 1.0)) * FRAC_PI_2;
                    (1.0, angle.sin())
                }
                Self::MinusFourPointFiveDb => {
                    let angle = (atten.clamp(0.0, 1.0)) * FRAC_PI_2;
                    (1.0, angle.sin().powf(1.5))
                }
                Self::CustomAttenuation { .. } => {
                    let exponent = self.center_exponent();
                    let angle = (atten.clamp(0.0, 1.0)) * FRAC_PI_2;
                    (1.0, angle.sin().max(0.0).powf(exponent))
                }
            }
        } else if clamped > 0.0 {
            let atten = 1.0 - clamped;
            match self {
                Self::ZeroDb => (atten.clamp(0.0, 1.0), 1.0),
                Self::LinearMinusSixDb | Self::MinusSixDb => (atten.clamp(0.0, 1.0), 1.0),
                Self::EqualPowerSinCos | Self::MinusThreeDb => {
                    let angle = (atten.clamp(0.0, 1.0)) * FRAC_PI_2;
                    (angle.sin(), 1.0)
                }
                Self::MinusFourPointFiveDb => {
                    let angle = (atten.clamp(0.0, 1.0)) * FRAC_PI_2;
                    (angle.sin().powf(1.5), 1.0)
                }
                Self::CustomAttenuation { .. } => {
                    let exponent = self.center_exponent();
                    let angle = (atten.clamp(0.0, 1.0)) * FRAC_PI_2;
                    (angle.sin().max(0.0).powf(exponent), 1.0)
                }
            }
        } else {
            (1.0, 1.0)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanMode {
    Balance { pan: f64 },
    DualPan { left_pan: f64, right_pan: f64 },
    StereoCombined { center: f64, width: f64 },
}

impl PanMode {
    pub fn kind_name(self) -> &'static str {
        match self {
            Self::Balance { .. } => "平衡声像",
            Self::DualPan { .. } => "双独立声像",
            Self::StereoCombined { .. } => "立体声合并声像",
        }
    }

    pub fn validate(self) -> Result<(), PanSpecError> {
        match self {
            Self::Balance { pan } => validate_unit_pan(pan, "平衡声像"),
            Self::DualPan {
                left_pan,
                right_pan,
            } => {
                validate_unit_pan(left_pan, "左声道独立声像")?;
                validate_unit_pan(right_pan, "右声道独立声像")
            }
            Self::StereoCombined { center, width } => {
                validate_unit_pan(center, "合并声像中心")?;
                if !width.is_finite() || !(-1.0..=1.0).contains(&width) {
                    return Err(PanSpecError::InvalidWidthRange { value: width });
                }
                Ok(())
            }
        }
    }

    pub fn effective_endpoints(self) -> (f64, f64) {
        match self {
            Self::Balance { pan } => (-1.0, pan),
            Self::DualPan {
                left_pan,
                right_pan,
            } => (left_pan, right_pan),
            Self::StereoCombined { center, width } => {
                let left = (center - width).clamp(-1.0, 1.0);
                let right = (center + width).clamp(-1.0, 1.0);
                (left, right)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompensationMode {
    None,
    CenterUnity,
    PowerMatched,
    EdgeHeadroom,
}

impl CompensationMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "无补偿",
            Self::CenterUnity => "中心归一化补偿",
            Self::PowerMatched => "功率匹配补偿",
            Self::EdgeHeadroom => "边界余量补偿",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoutingMatrix {
    pub ll: f64,
    pub lr: f64,
    pub rl: f64,
    pub rr: f64,
}

impl RoutingMatrix {
    pub fn new(ll: f64, lr: f64, rl: f64, rr: f64) -> Self {
        Self { ll, lr, rl, rr }
    }

    pub fn identity() -> Self {
        Self {
            ll: 1.0,
            lr: 0.0,
            rl: 0.0,
            rr: 1.0,
        }
    }

    pub fn apply_gain(self, gain: f64) -> Self {
        Self {
            ll: self.ll * gain,
            lr: self.lr * gain,
            rl: self.rl * gain,
            rr: self.rr * gain,
        }
    }

    pub fn process_stereo_sample(self, left: f64, right: f64) -> (f64, f64) {
        (
            self.ll * left + self.rl * right,
            self.lr * left + self.rr * right,
        )
    }

    pub fn output_energies(self, correlation: f64) -> (f64, f64) {
        let corr = correlation.clamp(-1.0, 1.0);
        let left_e = self.ll * self.ll + self.rl * self.rl + 2.0 * corr * self.ll * self.rl;
        let right_e = self.lr * self.lr + self.rr * self.rr + 2.0 * corr * self.lr * self.rr;
        (left_e.max(0.0), right_e.max(0.0))
    }

    pub fn output_mono_sum_gain(self, correlation: f64) -> f64 {
        let corr = correlation.clamp(-1.0, 1.0);
        let sum_l = self.ll + self.lr;
        let sum_r = self.rl + self.rr;
        let power = (sum_l * sum_l + sum_r * sum_r + 2.0 * corr * sum_l * sum_r).max(0.0);
        power.sqrt()
    }

    pub fn is_finite(self) -> bool {
        self.ll.is_finite() && self.lr.is_finite() && self.rl.is_finite() && self.rr.is_finite()
    }

    pub fn is_phase_inverted(self) -> bool {
        self.ll < -EPSILON || self.lr < -EPSILON || self.rl < -EPSILON || self.rr < -EPSILON
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PanSpecError {
    EmptyChannelId,
    InvalidPanRange {
        field: &'static str,
        value: f64,
    },
    InvalidWidthRange {
        value: f64,
    },
    InvalidCenterDb {
        value: f64,
    },
    InvalidCorrelation {
        value: f64,
    },
    InvalidHeadroomDb {
        value: f64,
    },
    CompensationExceedsHeadroom {
        channel_id: String,
        required_db: f64,
        limit_db: f64,
    },
    ChannelNotFound {
        channel_id: String,
    },
    DuplicateChannelId {
        channel_id: String,
    },
    NonFiniteMatrix {
        channel_id: String,
    },
}

impl fmt::Display for PanSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChannelId => write!(f, "通道标识不能为空"),
            Self::InvalidPanRange { field, value } => {
                write!(f, "{field}超出合法范围 [-1.0, 1.0]：当前值 {value}")
            }
            Self::InvalidWidthRange { value } => {
                write!(f, "立体声宽度超出合法范围 [-1.0, 1.0]：当前值 {value}")
            }
            Self::InvalidCenterDb { value } => {
                write!(
                    f,
                    "自定义中心衰减超出合法范围 [-12.0, 0.0] dB：当前值 {value}"
                )
            }
            Self::InvalidCorrelation { value } => {
                write!(f, "声道相关性超出合法范围 [-1.0, 1.0]：当前值 {value}")
            }
            Self::InvalidHeadroomDb { value } => {
                write!(
                    f,
                    "最大允许补偿余量超出合法范围 [0.0, 12.0] dB：当前值 {value}"
                )
            }
            Self::CompensationExceedsHeadroom {
                channel_id,
                required_db,
                limit_db,
            } => write!(
                f,
                "通道 {channel_id} 所需衰减补偿 {required_db:.3} dB 超过余量上限 {limit_db:.3} dB"
            ),
            Self::ChannelNotFound { channel_id } => {
                write!(f, "未找到指定通道配置：{channel_id}")
            }
            Self::DuplicateChannelId { channel_id } => {
                write!(f, "通道配置已存在，不允许重复注册：{channel_id}")
            }
            Self::NonFiniteMatrix { channel_id } => {
                write!(f, "通道 {channel_id} 生成的路由矩阵包含非有限数值")
            }
        }
    }
}

impl std::error::Error for PanSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerPanSpec {
    pub channel_id: String,
    pub mode: PanMode,
    pub law: PanLaw,
    pub compensation: CompensationMode,
    pub correlation: f64,
    pub mono_fold_check: bool,
    pub max_headroom_db: f64,
}

impl MixerPanSpec {
    pub fn new(
        channel_id: impl Into<String>,
        mode: PanMode,
        law: PanLaw,
        compensation: CompensationMode,
    ) -> Self {
        Self {
            channel_id: channel_id.into(),
            mode,
            law,
            compensation,
            correlation: 0.0,
            mono_fold_check: true,
            max_headroom_db: DEFAULT_HEADROOM_DB,
        }
    }

    pub fn with_correlation(mut self, correlation: f64) -> Self {
        self.correlation = correlation;
        self
    }

    pub fn with_mono_fold_check(mut self, enabled: bool) -> Self {
        self.mono_fold_check = enabled;
        self
    }

    pub fn with_max_headroom_db(mut self, max_headroom_db: f64) -> Self {
        self.max_headroom_db = max_headroom_db;
        self
    }

    pub fn validate(&self) -> Result<(), PanSpecError> {
        if self.channel_id.trim().is_empty() {
            return Err(PanSpecError::EmptyChannelId);
        }
        self.mode.validate()?;
        self.law.validate()?;
        if !self.correlation.is_finite() || !(-1.0..=1.0).contains(&self.correlation) {
            return Err(PanSpecError::InvalidCorrelation {
                value: self.correlation,
            });
        }
        if !self.max_headroom_db.is_finite()
            || !(0.0..=MAX_ALLOWED_HEADROOM_DB).contains(&self.max_headroom_db)
        {
            return Err(PanSpecError::InvalidHeadroomDb {
                value: self.max_headroom_db,
            });
        }
        Ok(())
    }

    pub fn raw_matrix(&self) -> RoutingMatrix {
        match self.mode {
            PanMode::Balance { pan } => {
                let (l, r) = self.law.balance_gains(pan);
                RoutingMatrix::new(l, 0.0, 0.0, r)
            }
            PanMode::DualPan {
                left_pan,
                right_pan,
            } => {
                let (ll, lr) = self.law.pan_pair_gains(left_pan);
                let (rl, rr) = self.law.pan_pair_gains(right_pan);
                RoutingMatrix::new(ll, lr, rl, rr)
            }
            PanMode::StereoCombined { center, width } => {
                let (left_pos, right_pos) = if width >= 0.0 {
                    (
                        (center - width).clamp(-1.0, 1.0),
                        (center + width).clamp(-1.0, 1.0),
                    )
                } else {
                    let abs_w = width.abs();
                    (
                        (center + abs_w).clamp(-1.0, 1.0),
                        (center - abs_w).clamp(-1.0, 1.0),
                    )
                };
                let (ll, lr) = self.law.pan_pair_gains(left_pos);
                let (rl, rr) = self.law.pan_pair_gains(right_pos);
                RoutingMatrix::new(ll, lr, rl, rr)
            }
        }
    }

    pub fn compensation_gain_db(&self) -> f64 {
        let raw_center_db = self.law.center_attenuation_db();
        match self.compensation {
            CompensationMode::None => 0.0,
            CompensationMode::CenterUnity => (-raw_center_db).max(0.0),
            CompensationMode::PowerMatched => {
                let corr_weight = (self.correlation.clamp(-1.0, 1.0) + 1.0) * 0.5;
                let base_boost = (-raw_center_db).max(0.0);
                match self.mode {
                    PanMode::Balance { .. } => 0.0,
                    PanMode::DualPan { .. } => base_boost * (0.5 + 0.5 * corr_weight),
                    PanMode::StereoCombined { width, .. } => {
                        let narrow_factor = 1.0 - width.abs().clamp(0.0, 1.0);
                        base_boost * (0.5 * narrow_factor + 0.5 * corr_weight)
                    }
                }
            }
            CompensationMode::EdgeHeadroom => {
                let boost = (-raw_center_db).max(0.0);
                let endpoint_span = match self.mode {
                    PanMode::Balance { pan } => pan.abs(),
                    PanMode::DualPan {
                        left_pan,
                        right_pan,
                    } => left_pan.abs().max(right_pan.abs()),
                    PanMode::StereoCombined { center, width } => {
                        let (l, r) =
                            PanMode::StereoCombined { center, width }.effective_endpoints();
                        l.abs().max(r.abs())
                    }
                };
                boost * (1.0 - endpoint_span.clamp(0.0, 1.0))
            }
        }
    }

    pub fn evaluate(&self) -> Result<PanEvaluationReport, PanSpecError> {
        self.validate()?;
        let comp_db = self.compensation_gain_db();
        if comp_db > self.max_headroom_db + EPSILON {
            return Err(PanSpecError::CompensationExceedsHeadroom {
                channel_id: self.channel_id.clone(),
                required_db: comp_db,
                limit_db: self.max_headroom_db,
            });
        }
        let comp_linear = db_to_linear(comp_db);
        let raw = self.raw_matrix();
        let matrix = raw.apply_gain(comp_linear);
        if !matrix.is_finite() {
            return Err(PanSpecError::NonFiniteMatrix {
                channel_id: self.channel_id.clone(),
            });
        }
        let (left_e, right_e) = matrix.output_energies(self.correlation);
        let total_e = (left_e + right_e) * 0.5;
        let total_energy_db = energy_to_db(total_e);
        let mono_gain = matrix.output_mono_sum_gain(self.correlation) * 0.5_f64.sqrt();
        let mono_sum_db = linear_to_db(mono_gain);
        let mono_fold_safe = !self.mono_fold_check || mono_sum_db <= 3.011;
        Ok(PanEvaluationReport {
            channel_id: self.channel_id.clone(),
            mode_name: self.mode.kind_name(),
            compensation_label: self.compensation.label(),
            matrix,
            raw_center_attenuation_db: self.law.center_attenuation_db(),
            compensation_gain_db: comp_db,
            compensation_linear: comp_linear,
            left_output_energy: left_e,
            right_output_energy: right_e,
            total_energy_db,
            mono_sum_db,
            mono_fold_safe,
            phase_inverted: matrix.is_phase_inverted(),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanEvaluationReport {
    pub channel_id: String,
    pub mode_name: &'static str,
    pub compensation_label: &'static str,
    pub matrix: RoutingMatrix,
    pub raw_center_attenuation_db: f64,
    pub compensation_gain_db: f64,
    pub compensation_linear: f64,
    pub left_output_energy: f64,
    pub right_output_energy: f64,
    pub total_energy_db: f64,
    pub mono_sum_db: f64,
    pub mono_fold_safe: bool,
    pub phase_inverted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegistrySummary {
    pub total_channels: usize,
    pub balance_channels: usize,
    pub dual_pan_channels: usize,
    pub combined_channels: usize,
    pub mono_fold_risk_channels: BTreeSet<String>,
    pub max_compensation_db: f64,
}

#[derive(Debug, Clone, Default)]
pub struct PanLawRegistry {
    channels: BTreeMap<String, MixerPanSpec>,
}

impl PanLawRegistry {
    pub fn new() -> Self {
        Self {
            channels: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, spec: MixerPanSpec) -> Result<(), PanSpecError> {
        spec.validate()?;
        if self.channels.contains_key(&spec.channel_id) {
            return Err(PanSpecError::DuplicateChannelId {
                channel_id: spec.channel_id,
            });
        }
        self.channels.insert(spec.channel_id.clone(), spec);
        Ok(())
    }

    pub fn upsert(&mut self, spec: MixerPanSpec) -> Result<(), PanSpecError> {
        spec.validate()?;
        self.channels.insert(spec.channel_id.clone(), spec);
        Ok(())
    }

    pub fn remove(&mut self, channel_id: &str) -> Result<MixerPanSpec, PanSpecError> {
        self.channels
            .remove(channel_id)
            .ok_or_else(|| PanSpecError::ChannelNotFound {
                channel_id: channel_id.to_string(),
            })
    }

    pub fn get(&self, channel_id: &str) -> Option<&MixerPanSpec> {
        self.channels.get(channel_id)
    }

    pub fn channel_ids(&self) -> Vec<String> {
        self.channels.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.channels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.channels.is_empty()
    }

    pub fn evaluate_channel(&self, channel_id: &str) -> Result<PanEvaluationReport, PanSpecError> {
        let spec = self
            .channels
            .get(channel_id)
            .ok_or_else(|| PanSpecError::ChannelNotFound {
                channel_id: channel_id.to_string(),
            })?;
        spec.evaluate()
    }

    pub fn evaluate_all(&self) -> Result<BTreeMap<String, PanEvaluationReport>, PanSpecError> {
        let mut results = BTreeMap::new();
        for (id, spec) in &self.channels {
            results.insert(id.clone(), spec.evaluate()?);
        }
        Ok(results)
    }

    pub fn summarize(&self) -> Result<RegistrySummary, PanSpecError> {
        let mut balance_channels = 0_usize;
        let mut dual_pan_channels = 0_usize;
        let mut combined_channels = 0_usize;
        let mut mono_fold_risk_channels = BTreeSet::new();
        let mut max_compensation_db = 0.0_f64;

        for (id, spec) in &self.channels {
            match spec.mode {
                PanMode::Balance { .. } => balance_channels += 1,
                PanMode::DualPan { .. } => dual_pan_channels += 1,
                PanMode::StereoCombined { .. } => combined_channels += 1,
            }
            let report = spec.evaluate()?;
            if !report.mono_fold_safe {
                mono_fold_risk_channels.insert(id.clone());
            }
            if report.compensation_gain_db > max_compensation_db {
                max_compensation_db = report.compensation_gain_db;
            }
        }

        Ok(RegistrySummary {
            total_channels: self.channels.len(),
            balance_channels,
            dual_pan_channels,
            combined_channels,
            mono_fold_risk_channels,
            max_compensation_db,
        })
    }
}

pub fn interpolate_pan_law_gains(from: PanLaw, to: PanLaw, pan: f64, blend: f64) -> (f64, f64) {
    let t = blend.clamp(0.0, 1.0);
    let (fl, fr) = from.pan_pair_gains(pan);
    let (tl, tr) = to.pan_pair_gains(pan);
    (fl + (tl - fl) * t, fr + (tr - fr) * t)
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    20.0 * linear.max(MIN_LINEAR_FLOOR).log10()
}

pub fn energy_to_db(energy: f64) -> f64 {
    10.0 * energy.max(MIN_LINEAR_FLOOR).log10()
}

fn validate_unit_pan(value: f64, field: &'static str) -> Result<(), PanSpecError> {
    if !value.is_finite() || !(-1.0..=1.0).contains(&value) {
        return Err(PanSpecError::InvalidPanRange { field, value });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
