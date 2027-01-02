use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_PAN: f64 = -1.0;
const MAX_PAN: f64 = 1.0;
const MIN_COMP_DB: f64 = -12.0;
const MAX_COMP_DB: f64 = 12.0;
const MIN_MAX_BOOST_DB: f64 = 0.0;
const MAX_ALLOWED_BOOST_DB: f64 = 18.0;
const QUARTER_PI: f64 = core::f64::consts::FRAC_PI_4;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const SILENCE_DB: f64 = -120.0;
const MIN_LINEAR_FOR_DB: f64 = 1.0e-6;
const MIN_POWER_FOR_DB: f64 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanLawKind {
    ConstantPowerMinus3Db,
    HybridMinus4Point5Db,
    ConstantGainMinus6Db,
    LinearBalance,
}

impl PanLawKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::ConstantPowerMinus3Db => "-3dB 等功率声像法则",
            Self::HybridMinus4Point5Db => "-4.5dB 混合声像法则",
            Self::ConstantGainMinus6Db => "-6dB 等幅线性求和声像法则",
            Self::LinearBalance => "0dB 线性平衡法则",
        }
    }

    pub fn center_gain_linear(self) -> f64 {
        match self {
            Self::ConstantPowerMinus3Db => INV_SQRT_2,
            Self::HybridMinus4Point5Db => INV_SQRT_2.powf(1.5),
            Self::ConstantGainMinus6Db => 0.5,
            Self::LinearBalance => 1.0,
        }
    }

    pub fn center_attenuation_db(self) -> f64 {
        linear_to_db(self.center_gain_linear())
    }

    pub fn center_compensation_db(self) -> f64 {
        -self.center_attenuation_db()
    }

    pub fn is_constant_power(self) -> bool {
        matches!(self, Self::ConstantPowerMinus3Db)
    }

    pub fn is_mono_sum_unity(self) -> bool {
        matches!(self, Self::ConstantGainMinus6Db)
    }

    pub fn all() -> [PanLawKind; 4] {
        [
            Self::ConstantPowerMinus3Db,
            Self::HybridMinus4Point5Db,
            Self::ConstantGainMinus6Db,
            Self::LinearBalance,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CenterCompensationMode {
    None,
    NormalizeCenterToUnity,
    FixedBoostDb(f64),
    EdgePreserveAttenuation,
}

impl CenterCompensationMode {
    pub fn validate(self) -> Result<(), PanLawError> {
        match self {
            Self::None | Self::NormalizeCenterToUnity | Self::EdgePreserveAttenuation => Ok(()),
            Self::FixedBoostDb(db) => {
                if !db.is_finite() {
                    return Err(PanLawError::NonFiniteValue {
                        field: "中心固定补偿值",
                    });
                }
                if !(MIN_COMP_DB..=MAX_COMP_DB).contains(&db) {
                    return Err(PanLawError::CompensationOutOfRange {
                        value_db: db,
                        min_db: MIN_COMP_DB,
                        max_db: MAX_COMP_DB,
                    });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanMode {
    MonoToStereo { pan: f64 },
    StereoBalance { balance: f64 },
    DualPan { left_pan: f64, right_pan: f64 },
}

impl PanMode {
    pub fn validate(self) -> Result<(), PanLawError> {
        match self {
            Self::MonoToStereo { pan } => validate_pan(pan, "单声道声像位置"),
            Self::StereoBalance { balance } => validate_pan(balance, "立体声平衡位置"),
            Self::DualPan {
                left_pan,
                right_pan,
            } => {
                validate_pan(left_pan, "左声道独立声像")?;
                validate_pan(right_pan, "右声道独立声像")?;
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PanLawError {
    NonFiniteValue {
        field: &'static str,
    },
    PanOutOfRange {
        field: &'static str,
        value: f64,
    },
    CompensationOutOfRange {
        value_db: f64,
        min_db: f64,
        max_db: f64,
    },
    MaxBoostExceeded {
        requested_db: f64,
        limit_db: f64,
    },
    InvalidMaxBoostLimit {
        limit_db: f64,
    },
    InvalidTolerance {
        value: f64,
    },
    InvalidSampleCount {
        count: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidSmoothingTime {
        time_ms: f64,
    },
    EmptyChannelId,
    DuplicateChannelId {
        channel_id: String,
    },
    ChannelNotFound {
        channel_id: String,
    },
    StereoBalanceRequiresLawMismatch {
        message: &'static str,
    },
}

impl fmt::Display for PanLawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => {
                write!(f, "字段「{}」包含非有限数值（NaN 或无穷大）", field)
            }
            Self::PanOutOfRange { field, value } => {
                write!(
                    f,
                    "字段「{}」取值 {} 超出有效声像范围 [-1.0, 1.0]",
                    field, value
                )
            }
            Self::CompensationOutOfRange {
                value_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "中心补偿值 {} dB 超出允许范围 [{} dB, {} dB]",
                    value_db, min_db, max_db
                )
            }
            Self::MaxBoostExceeded {
                requested_db,
                limit_db,
            } => {
                write!(
                    f,
                    "中心补偿增益 {} dB 超过配置上限 {} dB",
                    requested_db, limit_db
                )
            }
            Self::InvalidMaxBoostLimit { limit_db } => {
                write!(
                    f,
                    "最大补偿上限 {} dB 非法，必须位于 [0.0, 18.0] dB",
                    limit_db
                )
            }
            Self::InvalidTolerance { value } => {
                write!(f, "容差阈值 {} 非法，必须为非负有限数值", value)
            }
            Self::InvalidSampleCount { count } => {
                write!(f, "扫描采样点数 {} 非法，至少需要 3 个采样点", count)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率 {} Hz 非法，必须为正有限数值", sample_rate_hz)
            }
            Self::InvalidSmoothingTime { time_ms } => {
                write!(f, "平滑时间 {} ms 非法，必须为非负有限数值", time_ms)
            }
            Self::EmptyChannelId => write!(f, "通道标识不能为空字符串"),
            Self::DuplicateChannelId { channel_id } => {
                write!(f, "通道标识「{}」已存在，禁止重复注册", channel_id)
            }
            Self::ChannelNotFound { channel_id } => {
                write!(f, "未找到通道标识「{}」", channel_id)
            }
            Self::StereoBalanceRequiresLawMismatch { message } => {
                write!(f, "立体声平衡参数错误：{}", message)
            }
        }
    }
}

impl core::error::Error for PanLawError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelGains {
    pub left: f64,
    pub right: f64,
}

impl ChannelGains {
    pub fn power_sum(self) -> f64 {
        self.left * self.left + self.right * self.right
    }

    pub fn amplitude_sum(self) -> f64 {
        self.left + self.right
    }

    pub fn power_db(self) -> f64 {
        power_to_db(self.power_sum())
    }

    pub fn amplitude_sum_db(self) -> f64 {
        linear_to_db(self.amplitude_sum())
    }

    pub fn max_gain(self) -> f64 {
        if self.left >= self.right {
            self.left
        } else {
            self.right
        }
    }

    pub fn apply_mono(self, sample: f64) -> (f64, f64) {
        (sample * self.left, sample * self.right)
    }

    pub fn apply_stereo(self, left_sample: f64, right_sample: f64) -> (f64, f64) {
        (left_sample * self.left, right_sample * self.right)
    }

    pub fn is_finite(self) -> bool {
        self.left.is_finite() && self.right.is_finite()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DualPanMatrix {
    pub l_to_l: f64,
    pub l_to_r: f64,
    pub r_to_l: f64,
    pub r_to_r: f64,
}

impl DualPanMatrix {
    pub fn apply_stereo(self, in_left: f64, in_right: f64) -> (f64, f64) {
        let out_left = in_left * self.l_to_l + in_right * self.r_to_l;
        let out_right = in_left * self.l_to_r + in_right * self.r_to_r;
        (out_left, out_right)
    }

    pub fn apply_mono_sum(self, in_left: f64, in_right: f64) -> f64 {
        let (out_left, out_right) = self.apply_stereo(in_left, in_right);
        out_left + out_right
    }

    pub fn uncorrelated_power(self, in_left_rms: f64, in_right_rms: f64) -> f64 {
        let lp = in_left_rms * in_left_rms;
        let rp = in_right_rms * in_right_rms;
        let out_l_p = lp * self.l_to_l * self.l_to_l + rp * self.r_to_l * self.r_to_l;
        let out_r_p = lp * self.l_to_r * self.l_to_r + rp * self.r_to_r * self.r_to_r;
        out_l_p + out_r_p
    }

    pub fn correlated_power(self, in_left: f64, in_right: f64) -> f64 {
        let (out_l, out_r) = self.apply_stereo(in_left, in_right);
        out_l * out_l + out_r * out_r
    }

    pub fn crosstalk_db(self) -> f64 {
        let leak_l = self.l_to_r.abs();
        let leak_r = self.r_to_l.abs();
        let max_leak = if leak_l >= leak_r { leak_l } else { leak_r };
        let main_l = self.l_to_l.abs();
        let main_r = self.r_to_r.abs();
        let min_main = if main_l <= main_r { main_l } else { main_r };
        if min_main <= MIN_LINEAR_FOR_DB {
            return SILENCE_DB;
        }
        linear_to_db(max_leak / min_main)
    }

    pub fn is_finite(self) -> bool {
        self.l_to_l.is_finite()
            && self.l_to_r.is_finite()
            && self.r_to_l.is_finite()
            && self.r_to_r.is_finite()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanLawSpec {
    pub law: PanLawKind,
    pub mode: PanMode,
    pub compensation: CenterCompensationMode,
    pub mono_sum_check_enabled: bool,
    pub max_boost_db: f64,
}

impl PanLawSpec {
    pub fn default_constant_power() -> Self {
        Self {
            law: PanLawKind::ConstantPowerMinus3Db,
            mode: PanMode::MonoToStereo { pan: 0.0 },
            compensation: CenterCompensationMode::None,
            mono_sum_check_enabled: true,
            max_boost_db: 6.5,
        }
    }

    pub fn validate(&self) -> Result<(), PanLawError> {
        self.mode.validate()?;
        self.compensation.validate()?;
        if !self.max_boost_db.is_finite()
            || !(MIN_MAX_BOOST_DB..=MAX_ALLOWED_BOOST_DB).contains(&self.max_boost_db)
        {
            return Err(PanLawError::InvalidMaxBoostLimit {
                limit_db: self.max_boost_db,
            });
        }
        let comp_db = resolve_compensation_db(self.law, self.compensation)?;
        if comp_db > self.max_boost_db + 1.0e-9 {
            return Err(PanLawError::MaxBoostExceeded {
                requested_db: comp_db,
                limit_db: self.max_boost_db,
            });
        }
        Ok(())
    }

    pub fn evaluate_mono(&self) -> Result<ChannelGains, PanLawError> {
        self.validate()?;
        match self.mode {
            PanMode::MonoToStereo { pan } => compute_mono_gains(self.law, pan, self.compensation),
            PanMode::StereoBalance { balance } => {
                compute_stereo_balance_gains(self.law, balance, self.compensation)
            }
            PanMode::DualPan {
                left_pan,
                right_pan,
            } => {
                let matrix =
                    compute_dual_pan_matrix(self.law, left_pan, right_pan, self.compensation)?;
                Ok(ChannelGains {
                    left: matrix.l_to_l + matrix.r_to_l,
                    right: matrix.l_to_r + matrix.r_to_r,
                })
            }
        }
    }

    pub fn evaluate_matrix(&self) -> Result<DualPanMatrix, PanLawError> {
        self.validate()?;
        match self.mode {
            PanMode::MonoToStereo { pan } => {
                let gains = compute_mono_gains(self.law, pan, self.compensation)?;
                Ok(DualPanMatrix {
                    l_to_l: gains.left,
                    l_to_r: gains.right,
                    r_to_l: gains.left,
                    r_to_r: gains.right,
                })
            }
            PanMode::StereoBalance { balance } => {
                let gains = compute_stereo_balance_gains(self.law, balance, self.compensation)?;
                Ok(DualPanMatrix {
                    l_to_l: gains.left,
                    l_to_r: 0.0,
                    r_to_l: 0.0,
                    r_to_r: gains.right,
                })
            }
            PanMode::DualPan {
                left_pan,
                right_pan,
            } => compute_dual_pan_matrix(self.law, left_pan, right_pan, self.compensation),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanSweepPoint {
    pub pan: f64,
    pub gains: ChannelGains,
    pub power_db: f64,
    pub mono_sum_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanLawSweepReport {
    pub law: PanLawKind,
    pub compensation: CenterCompensationMode,
    pub center_gains: ChannelGains,
    pub max_power_deviation_db: f64,
    pub max_mono_sum_deviation_db: f64,
    pub peak_gain_db: f64,
    pub points: Vec<PanSweepPoint>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanSmootherState {
    sample_rate_hz: f64,
    smoothing_time_ms: f64,
    coefficient: f64,
    current_left: f64,
    current_right: f64,
    target_left: f64,
    target_right: f64,
}

impl PanSmootherState {
    pub fn new(
        sample_rate_hz: f64,
        smoothing_time_ms: f64,
        initial: ChannelGains,
    ) -> Result<Self, PanLawError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(PanLawError::InvalidSampleRate { sample_rate_hz });
        }
        if !smoothing_time_ms.is_finite() || smoothing_time_ms < 0.0 {
            return Err(PanLawError::InvalidSmoothingTime {
                time_ms: smoothing_time_ms,
            });
        }
        if !initial.is_finite() {
            return Err(PanLawError::NonFiniteValue {
                field: "初始声像增益",
            });
        }
        let coefficient = if smoothing_time_ms == 0.0 {
            0.0
        } else {
            let tau_samples = sample_rate_hz * (smoothing_time_ms * 0.001);
            (-1.0 / tau_samples).exp()
        };
        Ok(Self {
            sample_rate_hz,
            smoothing_time_ms,
            coefficient,
            current_left: initial.left,
            current_right: initial.right,
            target_left: initial.left,
            target_right: initial.right,
        })
    }

    pub fn set_target(&mut self, target: ChannelGains) -> Result<(), PanLawError> {
        if !target.is_finite() {
            return Err(PanLawError::NonFiniteValue {
                field: "目标声像增益",
            });
        }
        self.target_left = target.left;
        self.target_right = target.right;
        Ok(())
    }

    pub fn next_sample(&mut self) -> ChannelGains {
        if self.coefficient == 0.0 {
            self.current_left = self.target_left;
            self.current_right = self.target_right;
        } else {
            let one_minus = 1.0 - self.coefficient;
            self.current_left = self.target_left * one_minus + self.current_left * self.coefficient;
            self.current_right =
                self.target_right * one_minus + self.current_right * self.coefficient;
        }
        ChannelGains {
            left: self.current_left,
            right: self.current_right,
        }
    }

    pub fn is_settled(&self, tolerance: f64) -> Result<bool, PanLawError> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return Err(PanLawError::InvalidTolerance { value: tolerance });
        }
        Ok((self.current_left - self.target_left).abs() <= tolerance
            && (self.current_right - self.target_right).abs() <= tolerance)
    }

    pub fn coefficient(&self) -> f64 {
        self.coefficient
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn smoothing_time_ms(&self) -> f64 {
        self.smoothing_time_ms
    }
}

#[derive(Debug, Clone, Default)]
pub struct PanLawRegistry {
    channels: BTreeMap<String, PanLawSpec>,
    mono_sum_guarded: BTreeSet<String>,
}

impl PanLawRegistry {
    pub fn new() -> Self {
        Self {
            channels: BTreeMap::new(),
            mono_sum_guarded: BTreeSet::new(),
        }
    }

    pub fn register(&mut self, channel_id: &str, spec: PanLawSpec) -> Result<(), PanLawError> {
        let trimmed = channel_id.trim();
        if trimmed.is_empty() {
            return Err(PanLawError::EmptyChannelId);
        }
        if self.channels.contains_key(trimmed) {
            return Err(PanLawError::DuplicateChannelId {
                channel_id: trimmed.to_string(),
            });
        }
        spec.validate()?;
        if spec.mono_sum_check_enabled {
            self.mono_sum_guarded.insert(trimmed.to_string());
        }
        self.channels.insert(trimmed.to_string(), spec);
        Ok(())
    }

    pub fn get(&self, channel_id: &str) -> Result<&PanLawSpec, PanLawError> {
        self.channels
            .get(channel_id)
            .ok_or_else(|| PanLawError::ChannelNotFound {
                channel_id: channel_id.to_string(),
            })
    }

    pub fn update_spec(&mut self, channel_id: &str, spec: PanLawSpec) -> Result<(), PanLawError> {
        if !self.channels.contains_key(channel_id) {
            return Err(PanLawError::ChannelNotFound {
                channel_id: channel_id.to_string(),
            });
        }
        spec.validate()?;
        if spec.mono_sum_check_enabled {
            self.mono_sum_guarded.insert(channel_id.to_string());
        } else {
            self.mono_sum_guarded.remove(channel_id);
        }
        self.channels.insert(channel_id.to_string(), spec);
        Ok(())
    }

    pub fn evaluate_all_matrices(&self) -> Result<BTreeMap<String, DualPanMatrix>, PanLawError> {
        let mut results = BTreeMap::new();
        for (id, spec) in &self.channels {
            let matrix = spec.evaluate_matrix()?;
            results.insert(id.clone(), matrix);
        }
        Ok(results)
    }

    pub fn guarded_channels(&self) -> &BTreeSet<String> {
        &self.mono_sum_guarded
    }

    pub fn len(&self) -> usize {
        self.channels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.channels.is_empty()
    }
}

pub fn validate_pan(pan: f64, field: &'static str) -> Result<(), PanLawError> {
    if !pan.is_finite() {
        return Err(PanLawError::NonFiniteValue { field });
    }
    if !(MIN_PAN..=MAX_PAN).contains(&pan) {
        return Err(PanLawError::PanOutOfRange { field, value: pan });
    }
    Ok(())
}

pub fn linear_to_db(gain: f64) -> f64 {
    if !gain.is_finite() || gain <= MIN_LINEAR_FOR_DB {
        return SILENCE_DB;
    }
    20.0 * gain.log10()
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn power_to_db(power: f64) -> f64 {
    if !power.is_finite() || power <= MIN_POWER_FOR_DB {
        return SILENCE_DB;
    }
    10.0 * power.log10()
}

pub fn resolve_compensation_db(
    law: PanLawKind,
    compensation: CenterCompensationMode,
) -> Result<f64, PanLawError> {
    compensation.validate()?;
    match compensation {
        CenterCompensationMode::None | CenterCompensationMode::EdgePreserveAttenuation => Ok(0.0),
        CenterCompensationMode::NormalizeCenterToUnity => Ok(law.center_compensation_db()),
        CenterCompensationMode::FixedBoostDb(db) => Ok(db),
    }
}

pub fn compute_compensation_linear(
    law: PanLawKind,
    compensation: CenterCompensationMode,
) -> Result<f64, PanLawError> {
    let db = resolve_compensation_db(law, compensation)?;
    Ok(db_to_linear(db))
}

pub fn compute_raw_mono_gains(law: PanLawKind, pan: f64) -> Result<ChannelGains, PanLawError> {
    validate_pan(pan, "单声道声像位置")?;
    let gains = match law {
        PanLawKind::ConstantPowerMinus3Db => {
            let theta = QUARTER_PI * (pan + 1.0);
            ChannelGains {
                left: theta.cos(),
                right: theta.sin(),
            }
        }
        PanLawKind::HybridMinus4Point5Db => {
            let theta = QUARTER_PI * (pan + 1.0);
            ChannelGains {
                left: theta.cos().max(0.0).powf(1.5),
                right: theta.sin().max(0.0).powf(1.5),
            }
        }
        PanLawKind::ConstantGainMinus6Db => ChannelGains {
            left: 0.5 * (1.0 - pan),
            right: 0.5 * (1.0 + pan),
        },
        PanLawKind::LinearBalance => {
            if pan <= 0.0 {
                ChannelGains {
                    left: 1.0,
                    right: 1.0 + pan,
                }
            } else {
                ChannelGains {
                    left: 1.0 - pan,
                    right: 1.0,
                }
            }
        }
    };
    if !gains.is_finite() {
        return Err(PanLawError::NonFiniteValue {
            field: "声像计算结果",
        });
    }
    Ok(gains)
}

pub fn compute_mono_gains(
    law: PanLawKind,
    pan: f64,
    compensation: CenterCompensationMode,
) -> Result<ChannelGains, PanLawError> {
    let raw = compute_raw_mono_gains(law, pan)?;
    let comp = compute_compensation_linear(law, compensation)?;
    Ok(ChannelGains {
        left: raw.left * comp,
        right: raw.right * comp,
    })
}

pub fn compute_stereo_balance_gains(
    law: PanLawKind,
    balance: f64,
    compensation: CenterCompensationMode,
) -> Result<ChannelGains, PanLawError> {
    validate_pan(balance, "立体声平衡位置")?;
    let comp = compute_compensation_linear(law, compensation)?;
    let raw = match law {
        PanLawKind::LinearBalance => {
            if balance <= 0.0 {
                ChannelGains {
                    left: 1.0,
                    right: 1.0 + balance,
                }
            } else {
                ChannelGains {
                    left: 1.0 - balance,
                    right: 1.0,
                }
            }
        }
        PanLawKind::ConstantPowerMinus3Db
        | PanLawKind::HybridMinus4Point5Db
        | PanLawKind::ConstantGainMinus6Db => {
            let center = law.center_gain_linear();
            if balance <= 0.0 {
                let norm = -balance;
                let right_raw = compute_raw_mono_gains(law, -norm)?.right;
                let left_raw = compute_raw_mono_gains(law, -norm)?.left;
                ChannelGains {
                    left: (left_raw / center).min(1.0 / center),
                    right: right_raw / center,
                }
            } else {
                let right_raw = compute_raw_mono_gains(law, balance)?.right;
                let left_raw = compute_raw_mono_gains(law, balance)?.left;
                ChannelGains {
                    left: left_raw / center,
                    right: (right_raw / center).min(1.0 / center),
                }
            }
        }
    };
    let scaled = if matches!(compensation, CenterCompensationMode::NormalizeCenterToUnity) {
        raw
    } else {
        ChannelGains {
            left: raw.left * comp,
            right: raw.right * comp,
        }
    };
    if !scaled.is_finite() {
        return Err(PanLawError::NonFiniteValue {
            field: "立体声平衡增益",
        });
    }
    Ok(scaled)
}

pub fn compute_dual_pan_matrix(
    law: PanLawKind,
    left_pan: f64,
    right_pan: f64,
    compensation: CenterCompensationMode,
) -> Result<DualPanMatrix, PanLawError> {
    validate_pan(left_pan, "左声道独立声像")?;
    validate_pan(right_pan, "右声道独立声像")?;
    let left_gains = compute_mono_gains(law, left_pan, compensation)?;
    let right_gains = compute_mono_gains(law, right_pan, compensation)?;
    let matrix = DualPanMatrix {
        l_to_l: left_gains.left,
        l_to_r: left_gains.right,
        r_to_l: right_gains.left,
        r_to_r: right_gains.right,
    };
    if !matrix.is_finite() {
        return Err(PanLawError::NonFiniteValue {
            field: "双声像矩阵",
        });
    }
    Ok(matrix)
}

pub fn sweep_pan_law(
    law: PanLawKind,
    compensation: CenterCompensationMode,
    sample_count: usize,
) -> Result<PanLawSweepReport, PanLawError> {
    if sample_count < 3 {
        return Err(PanLawError::InvalidSampleCount {
            count: sample_count,
        });
    }
    let center_gains = compute_mono_gains(law, 0.0, compensation)?;
    let baseline_power_db = center_gains.power_db();
    let baseline_mono_db = center_gains.amplitude_sum_db();
    let mut points = Vec::with_capacity(sample_count);
    let mut max_power_deviation_db = 0.0_f64;
    let mut max_mono_sum_deviation_db = 0.0_f64;
    let mut peak_gain_db = SILENCE_DB;

    let denom = (sample_count - 1) as f64;
    for index in 0..sample_count {
        let pan = -1.0 + 2.0 * (index as f64) / denom;
        let gains = compute_mono_gains(law, pan, compensation)?;
        let p_db = gains.power_db();
        let m_db = gains.amplitude_sum_db();
        let power_dev = (p_db - baseline_power_db).abs();
        let mono_dev = (m_db - baseline_mono_db).abs();
        if power_dev > max_power_deviation_db {
            max_power_deviation_db = power_dev;
        }
        if mono_dev > max_mono_sum_deviation_db {
            max_mono_sum_deviation_db = mono_dev;
        }
        let g_db = linear_to_db(gains.max_gain());
        if g_db > peak_gain_db {
            peak_gain_db = g_db;
        }
        points.push(PanSweepPoint {
            pan,
            gains,
            power_db: p_db,
            mono_sum_db: m_db,
        });
    }

    Ok(PanLawSweepReport {
        law,
        compensation,
        center_gains,
        max_power_deviation_db,
        max_mono_sum_deviation_db,
        peak_gain_db,
        points,
    })
}

pub fn recommend_pan_law_for_mono_compatibility(prefer_constant_power: bool) -> PanLawKind {
    if prefer_constant_power {
        PanLawKind::HybridMinus4Point5Db
    } else {
        PanLawKind::ConstantGainMinus6Db
    }
}

#[cfg(test)]
mod tests;
