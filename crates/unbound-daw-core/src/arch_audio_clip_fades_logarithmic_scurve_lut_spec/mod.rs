use core::f64::consts::FRAC_PI_2;
use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_LUT_LEN: usize = 16;
const MAX_LUT_LEN: usize = 65_536;
const MIN_CURVATURE: f64 = 0.05;
const MAX_CURVATURE: f64 = 32.0;
const MIN_SCURVE_STEEPNESS: f64 = 1.0;
const MAX_SCURVE_STEEPNESS: f64 = 16.0;
const MIN_INFLECTION: f64 = 0.1;
const MAX_INFLECTION: f64 = 0.9;
const MIN_POWER_EXPONENT: f64 = 0.25;
const MAX_POWER_EXPONENT: f64 = 4.0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const DB_FLOOR_LINEAR: f64 = 1.0e-12;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FadeDirection {
    FadeIn,
    FadeOut,
}

impl FadeDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FadeIn => "淡入",
            Self::FadeOut => "淡出",
        }
    }

    pub fn code_name(self) -> &'static str {
        match self {
            Self::FadeIn => "fade_in",
            Self::FadeOut => "fade_out",
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::FadeIn => Self::FadeOut,
            Self::FadeOut => Self::FadeIn,
        }
    }

    pub fn start_target(self) -> f64 {
        match self {
            Self::FadeIn => 0.0,
            Self::FadeOut => 1.0,
        }
    }

    pub fn end_target(self) -> f64 {
        match self {
            Self::FadeIn => 1.0,
            Self::FadeOut => 0.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FadeCurveKind {
    Linear,
    Logarithmic,
    Exponential,
    Cosine,
    EqualPowerSine,
    SCurve,
}

impl FadeCurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性曲线",
            Self::Logarithmic => "对数曲线",
            Self::Exponential => "指数曲线",
            Self::Cosine => "余弦曲线",
            Self::EqualPowerSine => "等功率正弦曲线",
            Self::SCurve => "可调曲率S曲线",
        }
    }

    pub fn code_name(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Logarithmic => "logarithmic",
            Self::Exponential => "exponential",
            Self::Cosine => "cosine",
            Self::EqualPowerSine => "equal_power_sine",
            Self::SCurve => "s_curve",
        }
    }

    pub fn all_kinds() -> [Self; 6] {
        [
            Self::Linear,
            Self::Logarithmic,
            Self::Exponential,
            Self::Cosine,
            Self::EqualPowerSine,
            Self::SCurve,
        ]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SCurveFormula {
    PiecewisePower,
    NormalizedLogistic,
}

impl SCurveFormula {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PiecewisePower => "分段幂次S曲线",
            Self::NormalizedLogistic => "归一化逻辑斯蒂S曲线",
        }
    }

    pub fn code_name(self) -> &'static str {
        match self {
            Self::PiecewisePower => "piecewise_power",
            Self::NormalizedLogistic => "normalized_logistic",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum InterpolationMode {
    Nearest,
    Linear,
    CubicHermite,
}

impl InterpolationMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Nearest => "最近邻插值",
            Self::Linear => "线性插值",
            Self::CubicHermite => "保形三次埃尔米特插值",
        }
    }

    pub fn code_name(self) -> &'static str {
        match self {
            Self::Nearest => "nearest",
            Self::Linear => "linear",
            Self::CubicHermite => "cubic_hermite",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CrossfadeComplementLaw {
    EqualGain,
    EqualPower,
}

impl CrossfadeComplementLaw {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualGain => "等增益互补律",
            Self::EqualPower => "等功率互补律",
        }
    }

    pub fn code_name(self) -> &'static str {
        match self {
            Self::EqualGain => "equal_gain",
            Self::EqualPower => "equal_power",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AuditViolationKind {
    NonFiniteSample,
    OutOfUnitRange,
    StartEndpointMismatch,
    EndEndpointMismatch,
    NegativeZeroEndpoint,
    MonotonicityReversal,
    FlatPlateauDetected,
    ExcessiveStepJump,
    EqualPowerDeviationExceeded,
    EqualGainDeviationExceeded,
    CrossfadeSymmetryExceeded,
    InterpolationErrorExceeded,
}

impl AuditViolationKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NonFiniteSample => "非有限数值采样点",
            Self::OutOfUnitRange => "采样点超出单位增益区间",
            Self::StartEndpointMismatch => "起始边界值未精确对齐",
            Self::EndEndpointMismatch => "结束边界值未精确对齐",
            Self::NegativeZeroEndpoint => "零边界存在负零符号位",
            Self::MonotonicityReversal => "检测到单调性逆转",
            Self::FlatPlateauDetected => "检测到非预期平顶平台段",
            Self::ExcessiveStepJump => "相邻表项步进跃变超限",
            Self::EqualPowerDeviationExceeded => "等功率互补偏差超限",
            Self::EqualGainDeviationExceeded => "等增益互补偏差超限",
            Self::CrossfadeSymmetryExceeded => "交叉淡化对称性偏差超限",
            Self::InterpolationErrorExceeded => "插值逼近误差超限",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct AuditViolation {
    pub kind: AuditViolationKind,
    pub index: Option<usize>,
    pub phase: Option<f64>,
    pub measured: f64,
    pub limit: f64,
    pub detail: String,
}

#[derive(Clone, PartialEq, Debug)]
pub enum FadeLutError {
    TableLenOutOfRange {
        actual: usize,
        min: usize,
        max: usize,
    },
    MidpointAlignmentRequired {
        actual: usize,
    },
    InvalidCurvature {
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidSCurveInflection {
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidPowerExponent {
        value: f64,
        min: f64,
        max: f64,
    },
    PhaseOutOfRange {
        phase: f64,
    },
    InvalidTolerance {
        field_name: &'static str,
        value: f64,
    },
    InvalidEvalGridSize {
        actual: usize,
        min: usize,
    },
    CrossfadeDirectionMismatch {
        fade_out_dir: FadeDirection,
        fade_in_dir: FadeDirection,
    },
    BufferLengthMismatch {
        out_len: usize,
        in_len: usize,
        dst_len: usize,
    },
    EmptyBuffer,
    NonFiniteAudioSample {
        index: usize,
    },
    EmptyCandidateLengths,
    NoCandidateSatisfiesBudget {
        best_len: usize,
        best_error: f64,
        budget: f64,
    },
    DuplicatePresetName {
        name: String,
    },
    EmptyPresetName,
    PresetNotFound {
        name: String,
    },
    ManifestFormatInvalid {
        reason: String,
    },
    ManifestChecksumMismatch {
        computed: u64,
        recorded: u64,
    },
}

impl fmt::Display for FadeLutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TableLenOutOfRange { actual, min, max } => {
                write!(f, "查表长度 {actual} 超出允许范围 [{min}, {max}]")
            }
            Self::MidpointAlignmentRequired { actual } => {
                write!(f, "已启用中点精确对齐要求，查表长度 {actual} 必须为奇数")
            }
            Self::InvalidCurvature { value, min, max } => write!(
                f,
                "曲线曲率参数 {value} 无效，必须为有限数值且位于 [{min}, {max}]"
            ),
            Self::InvalidSCurveInflection { value, min, max } => write!(
                f,
                "S曲线拐点参数 {value} 无效，必须为有限数值且位于 [{min}, {max}]"
            ),
            Self::InvalidPowerExponent { value, min, max } => write!(
                f,
                "功率映射指数 {value} 无效，必须为有限数值且位于 [{min}, {max}]"
            ),
            Self::PhaseOutOfRange { phase } => write!(
                f,
                "归一化相位 {phase} 无效，必须为有限数值且位于 [0.0, 1.0]"
            ),
            Self::InvalidTolerance { field_name, value } => write!(
                f,
                "校验容差参数 {field_name} 数值 {value} 无效，必须为非负有限数值"
            ),
            Self::InvalidEvalGridSize { actual, min } => {
                write!(f, "审计评估网格点数 {actual} 过小，最少需要 {min} 个点")
            }
            Self::CrossfadeDirectionMismatch {
                fade_out_dir,
                fade_in_dir,
            } => write!(
                f,
                "交叉淡化配对方向错误：淡出表方向为{}，淡入表方向为{}",
                fade_out_dir.label_zh(),
                fade_in_dir.label_zh()
            ),
            Self::BufferLengthMismatch {
                out_len,
                in_len,
                dst_len,
            } => write!(
                f,
                "交叉淡化音频缓冲区长度不一致：淡出源={out_len}，淡入源={in_len}，目标={dst_len}"
            ),
            Self::EmptyBuffer => write!(f, "音频缓冲区为空，无法应用淡入淡出包络"),
            Self::NonFiniteAudioSample { index } => {
                write!(f, "音频缓冲区第 {index} 个采样点为非有限数值，拒绝处理")
            }
            Self::EmptyCandidateLengths => write!(f, "候选查表长度列表为空，无法执行表长推荐"),
            Self::NoCandidateSatisfiesBudget {
                best_len,
                best_error,
                budget,
            } => write!(
                f,
                "全部候选表长均未满足插值误差预算 {budget:.6e}，当前最优表长 {best_len} 的最大误差为 {best_error:.6e}"
            ),
            Self::DuplicatePresetName { name } => {
                write!(f, "预设名称「{name}」已存在，禁止重复注册")
            }
            Self::EmptyPresetName => write!(f, "预设名称不能为空或仅包含空白字符"),
            Self::PresetNotFound { name } => write!(f, "未找到名为「{name}」的淡化查表预设"),
            Self::ManifestFormatInvalid { reason } => write!(f, "规范清单格式非法：{reason}"),
            Self::ManifestChecksumMismatch { computed, recorded } => write!(
                f,
                "规范清单校验和不匹配：计算值=0x{computed:016x}，记录值=0x{recorded:016x}"
            ),
        }
    }
}

impl std::error::Error for FadeLutError {}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CurveParameterSpec {
    pub curve_kind: FadeCurveKind,
    pub curvature: f64,
    pub s_curve_inflection: f64,
    pub s_curve_formula: SCurveFormula,
    pub power_law_exponent: f64,
}

impl CurveParameterSpec {
    pub fn linear() -> Self {
        Self {
            curve_kind: FadeCurveKind::Linear,
            curvature: 1.0,
            s_curve_inflection: 0.5,
            s_curve_formula: SCurveFormula::PiecewisePower,
            power_law_exponent: 1.0,
        }
    }

    pub fn logarithmic(curvature: f64) -> Self {
        Self {
            curve_kind: FadeCurveKind::Logarithmic,
            curvature,
            s_curve_inflection: 0.5,
            s_curve_formula: SCurveFormula::PiecewisePower,
            power_law_exponent: 1.0,
        }
    }

    pub fn exponential(curvature: f64) -> Self {
        Self {
            curve_kind: FadeCurveKind::Exponential,
            curvature,
            s_curve_inflection: 0.5,
            s_curve_formula: SCurveFormula::PiecewisePower,
            power_law_exponent: 1.0,
        }
    }

    pub fn cosine() -> Self {
        Self {
            curve_kind: FadeCurveKind::Cosine,
            curvature: 1.0,
            s_curve_inflection: 0.5,
            s_curve_formula: SCurveFormula::PiecewisePower,
            power_law_exponent: 1.0,
        }
    }

    pub fn equal_power_sine() -> Self {
        Self {
            curve_kind: FadeCurveKind::EqualPowerSine,
            curvature: 1.0,
            s_curve_inflection: 0.5,
            s_curve_formula: SCurveFormula::PiecewisePower,
            power_law_exponent: 1.0,
        }
    }

    pub fn s_curve(steepness: f64, inflection: f64, formula: SCurveFormula) -> Self {
        Self {
            curve_kind: FadeCurveKind::SCurve,
            curvature: steepness,
            s_curve_inflection: inflection,
            s_curve_formula: formula,
            power_law_exponent: 1.0,
        }
    }

    pub fn with_power_exponent(mut self, exponent: f64) -> Self {
        self.power_law_exponent = exponent;
        self
    }

    pub fn validate(&self) -> Result<(), FadeLutError> {
        let (min_k, max_k) = match self.curve_kind {
            FadeCurveKind::SCurve => (MIN_SCURVE_STEEPNESS, MAX_SCURVE_STEEPNESS),
            FadeCurveKind::Logarithmic | FadeCurveKind::Exponential => {
                (MIN_CURVATURE, MAX_CURVATURE)
            }
            FadeCurveKind::Linear | FadeCurveKind::Cosine | FadeCurveKind::EqualPowerSine => {
                (MIN_CURVATURE, MAX_CURVATURE)
            }
        };
        if !self.curvature.is_finite() || self.curvature < min_k || self.curvature > max_k {
            return Err(FadeLutError::InvalidCurvature {
                value: self.curvature,
                min: min_k,
                max: max_k,
            });
        }
        if !self.s_curve_inflection.is_finite()
            || self.s_curve_inflection < MIN_INFLECTION
            || self.s_curve_inflection > MAX_INFLECTION
        {
            return Err(FadeLutError::InvalidSCurveInflection {
                value: self.s_curve_inflection,
                min: MIN_INFLECTION,
                max: MAX_INFLECTION,
            });
        }
        if !self.power_law_exponent.is_finite()
            || self.power_law_exponent < MIN_POWER_EXPONENT
            || self.power_law_exponent > MAX_POWER_EXPONENT
        {
            return Err(FadeLutError::InvalidPowerExponent {
                value: self.power_law_exponent,
                min: MIN_POWER_EXPONENT,
                max: MAX_POWER_EXPONENT,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FadeLutConfig {
    pub table_len: usize,
    pub require_midpoint_alignment: bool,
    pub direction: FadeDirection,
    pub curve: CurveParameterSpec,
    pub enforce_exact_endpoints: bool,
    pub clamp_unit_range: bool,
    pub quantize_f32_roundtrip: bool,
}

impl FadeLutConfig {
    pub fn standard(table_len: usize, direction: FadeDirection, curve: CurveParameterSpec) -> Self {
        Self {
            table_len,
            require_midpoint_alignment: true,
            direction,
            curve,
            enforce_exact_endpoints: true,
            clamp_unit_range: true,
            quantize_f32_roundtrip: false,
        }
    }

    pub fn validate(&self) -> Result<(), FadeLutError> {
        if self.table_len < MIN_LUT_LEN || self.table_len > MAX_LUT_LEN {
            return Err(FadeLutError::TableLenOutOfRange {
                actual: self.table_len,
                min: MIN_LUT_LEN,
                max: MAX_LUT_LEN,
            });
        }
        if self.require_midpoint_alignment && self.table_len % 2 == 0 {
            return Err(FadeLutError::MidpointAlignmentRequired {
                actual: self.table_len,
            });
        }
        self.curve.validate()
    }
}

pub fn evaluate_base_fade_in(curve: &CurveParameterSpec, phase: f64) -> Result<f64, FadeLutError> {
    curve.validate()?;
    if !phase.is_finite() || !(0.0..=1.0).contains(&phase) {
        return Err(FadeLutError::PhaseOutOfRange { phase });
    }
    if phase == 0.0 {
        return Ok(0.0);
    }
    if phase == 1.0 {
        return Ok(1.0);
    }

    let raw = match curve.curve_kind {
        FadeCurveKind::Linear => phase,
        FadeCurveKind::Logarithmic => {
            let k = curve.curvature;
            (k * phase).ln_1p() / k.ln_1p()
        }
        FadeCurveKind::Exponential => {
            let k = curve.curvature;
            (k * phase).exp_m1() / k.exp_m1()
        }
        FadeCurveKind::Cosine => 0.5 * (1.0 - (PI * phase).cos()),
        FadeCurveKind::EqualPowerSine => (FRAC_PI_2 * phase).sin(),
        FadeCurveKind::SCurve => match curve.s_curve_formula {
            SCurveFormula::PiecewisePower => {
                let m = curve.s_curve_inflection;
                let s = curve.curvature;
                if phase <= m {
                    m * (phase / m).powf(s)
                } else {
                    let one_minus_m = 1.0 - m;
                    1.0 - one_minus_m * ((1.0 - phase) / one_minus_m).powf(s)
                }
            }
            SCurveFormula::NormalizedLogistic => {
                let m = curve.s_curve_inflection;
                let k = curve.curvature * 2.0;
                let g_zero = logistic_raw(0.0, m, k);
                let g_one = logistic_raw(1.0, m, k);
                let g_t = logistic_raw(phase, m, k);
                (g_t - g_zero) / (g_one - g_zero)
            }
        },
    };

    let shaped = if (curve.power_law_exponent - 1.0).abs() <= f64::EPSILON {
        raw
    } else {
        raw.clamp(0.0, 1.0).powf(curve.power_law_exponent)
    };
    Ok(normalize_zero(shaped.clamp(0.0, 1.0)))
}

pub fn evaluate_exact_curve(
    curve: &CurveParameterSpec,
    direction: FadeDirection,
    phase: f64,
) -> Result<f64, FadeLutError> {
    curve.validate()?;
    if !phase.is_finite() || !(0.0..=1.0).contains(&phase) {
        return Err(FadeLutError::PhaseOutOfRange { phase });
    }
    if phase == 0.0 {
        return Ok(direction.start_target());
    }
    if phase == 1.0 {
        return Ok(direction.end_target());
    }
    match direction {
        FadeDirection::FadeIn => evaluate_base_fade_in(curve, phase),
        FadeDirection::FadeOut => match curve.curve_kind {
            FadeCurveKind::EqualPowerSine => {
                let raw = (FRAC_PI_2 * phase).cos();
                let shaped = if (curve.power_law_exponent - 1.0).abs() <= f64::EPSILON {
                    raw
                } else {
                    raw.clamp(0.0, 1.0).powf(curve.power_law_exponent)
                };
                Ok(normalize_zero(shaped.clamp(0.0, 1.0)))
            }
            FadeCurveKind::Linear
            | FadeCurveKind::Logarithmic
            | FadeCurveKind::Exponential
            | FadeCurveKind::Cosine
            | FadeCurveKind::SCurve => evaluate_base_fade_in(curve, 1.0 - phase),
        },
    }
}

pub fn evaluate_equal_power_pair_exact(
    curve: &CurveParameterSpec,
    phase: f64,
) -> Result<(f64, f64), FadeLutError> {
    curve.validate()?;
    if !phase.is_finite() || !(0.0..=1.0).contains(&phase) {
        return Err(FadeLutError::PhaseOutOfRange { phase });
    }
    if phase == 0.0 {
        return Ok((1.0, 0.0));
    }
    if phase == 1.0 {
        return Ok((0.0, 1.0));
    }
    let progress = evaluate_base_fade_in(curve, phase)?;
    let fade_in_gain = normalize_zero(progress.sqrt().clamp(0.0, 1.0));
    let fade_out_gain = normalize_zero((1.0 - progress).max(0.0).sqrt().clamp(0.0, 1.0));
    Ok((fade_out_gain, fade_in_gain))
}

fn logistic_raw(phase: f64, inflection: f64, steepness: f64) -> f64 {
    1.0 / (1.0 + (-steepness * (phase - inflection)).exp())
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn linear_to_db(value: f64) -> f64 {
    let clamped = if value.is_finite() && value > DB_FLOOR_LINEAR {
        value
    } else {
        DB_FLOOR_LINEAR
    };
    20.0 * clamped.log10()
}

fn power_to_db(value: f64) -> f64 {
    let clamped = if value.is_finite() && value > DB_FLOOR_LINEAR {
        value
    } else {
        DB_FLOOR_LINEAR
    };
    10.0 * clamped.log10()
}

fn fnv1a_hash_f64_slice(samples: &[f64]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &sample in samples {
        let canonical = normalize_zero(sample);
        for byte in canonical.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
    }
    hash
}

fn fnv1a_hash_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[derive(Clone, PartialEq, Debug)]
pub struct FadeLutTable {
    config: FadeLutConfig,
    samples: Vec<f64>,
    samples_f32: Vec<f32>,
    checksum_fnv1a64: u64,
}

impl FadeLutTable {
    pub fn build(config: FadeLutConfig) -> Result<Self, FadeLutError> {
        config.validate()?;
        let denom = (config.table_len - 1) as f64;
        let mut samples = Vec::with_capacity(config.table_len);
        let mut samples_f32 = Vec::with_capacity(config.table_len);

        for idx in 0..config.table_len {
            let phase = (idx as f64) / denom;
            let mut val = evaluate_exact_curve(&config.curve, config.direction, phase)?;
            if config.clamp_unit_range {
                val = val.clamp(0.0, 1.0);
            }
            if config.quantize_f32_roundtrip {
                val = f64::from(val as f32);
            }
            val = normalize_zero(val);
            samples.push(val);
            samples_f32.push(val as f32);
        }

        if config.enforce_exact_endpoints {
            let last_idx = config.table_len - 1;
            let start_val = config.direction.start_target();
            let end_val = config.direction.end_target();
            samples[0] = start_val;
            samples[last_idx] = end_val;
            samples_f32[0] = start_val as f32;
            samples_f32[last_idx] = end_val as f32;
        }

        let checksum_fnv1a64 = fnv1a_hash_f64_slice(&samples);
        Ok(Self {
            config,
            samples,
            samples_f32,
            checksum_fnv1a64,
        })
    }

    pub fn from_raw_samples(
        config: FadeLutConfig,
        samples: Vec<f64>,
    ) -> Result<Self, FadeLutError> {
        config.validate()?;
        if samples.len() != config.table_len {
            return Err(FadeLutError::TableLenOutOfRange {
                actual: samples.len(),
                min: config.table_len,
                max: config.table_len,
            });
        }
        let mut samples_f32 = Vec::with_capacity(samples.len());
        for &val in &samples {
            samples_f32.push(val as f32);
        }
        let checksum_fnv1a64 = fnv1a_hash_f64_slice(&samples);
        Ok(Self {
            config,
            samples,
            samples_f32,
            checksum_fnv1a64,
        })
    }

    pub fn config(&self) -> FadeLutConfig {
        self.config
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn samples(&self) -> &[f64] {
        &self.samples
    }

    pub fn samples_f32(&self) -> &[f32] {
        &self.samples_f32
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        self.checksum_fnv1a64
    }

    pub fn midpoint_value(&self) -> f64 {
        let mid = (self.samples.len() - 1) / 2;
        if self.samples.len() % 2 == 1 {
            self.samples[mid]
        } else {
            0.5 * (self.samples[mid] + self.samples[mid + 1])
        }
    }

    pub fn sample_at(&self, phase: f64, mode: InterpolationMode) -> Result<f64, FadeLutError> {
        if !phase.is_finite() || !(0.0..=1.0).contains(&phase) {
            return Err(FadeLutError::PhaseOutOfRange { phase });
        }
        Ok(self.sample_unchecked_unit(phase, mode))
    }

    pub fn sample_clamped(&self, phase: f64, mode: InterpolationMode) -> Result<f64, FadeLutError> {
        if !phase.is_finite() {
            return Err(FadeLutError::PhaseOutOfRange { phase });
        }
        Ok(self.sample_unchecked_unit(phase.clamp(0.0, 1.0), mode))
    }

    fn sample_unchecked_unit(&self, phase: f64, mode: InterpolationMode) -> f64 {
        let last_idx = self.samples.len() - 1;
        if phase <= 0.0 {
            return normalize_zero(self.samples[0]);
        }
        if phase >= 1.0 {
            return normalize_zero(self.samples[last_idx]);
        }

        let scaled = phase * (last_idx as f64);
        let idx = (scaled.floor() as usize).min(last_idx - 1);
        let frac = scaled - (idx as f64);

        let raw = match mode {
            InterpolationMode::Nearest => {
                let nearest_idx = (scaled.round() as usize).min(last_idx);
                self.samples[nearest_idx]
            }
            InterpolationMode::Linear => {
                let y0 = self.samples[idx];
                let y1 = self.samples[idx + 1];
                y0 + (y1 - y0) * frac
            }
            InterpolationMode::CubicHermite => self.eval_monotone_cubic_hermite(idx, frac),
        };

        if self.config.clamp_unit_range {
            normalize_zero(raw.clamp(0.0, 1.0))
        } else {
            normalize_zero(raw)
        }
    }

    fn eval_monotone_cubic_hermite(&self, idx: usize, frac: f64) -> f64 {
        let last_idx = self.samples.len() - 1;
        let y0 = self.samples[idx];
        let y1 = self.samples[idx + 1];
        let m0 = self.fritsch_carlson_tangent(idx);
        let m1 = self.fritsch_carlson_tangent((idx + 1).min(last_idx));
        let t = frac;
        let t2 = t * t;
        let t3 = t2 * t;
        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
        let h10 = t3 - 2.0 * t2 + t;
        let h01 = -2.0 * t3 + 3.0 * t2;
        let h11 = t3 - t2;
        h00 * y0 + h10 * m0 + h01 * y1 + h11 * m1
    }

    fn fritsch_carlson_tangent(&self, i: usize) -> f64 {
        let last_idx = self.samples.len() - 1;
        if i == 0 {
            return self.samples[1] - self.samples[0];
        }
        if i >= last_idx {
            return self.samples[last_idx] - self.samples[last_idx - 1];
        }
        let d_left = self.samples[i] - self.samples[i - 1];
        let d_right = self.samples[i + 1] - self.samples[i];
        if d_left * d_right <= 0.0 {
            return 0.0;
        }
        let harmonic = (2.0 * d_left * d_right) / (d_left + d_right);
        let limit = 3.0 * d_left.abs().min(d_right.abs());
        harmonic.clamp(-limit, limit)
    }

    pub fn apply_to_buffer(
        &self,
        buffer: &mut [f64],
        mode: InterpolationMode,
    ) -> Result<BufferApplySummary, FadeLutError> {
        if buffer.is_empty() {
            return Err(FadeLutError::EmptyBuffer);
        }
        for (idx, &sample) in buffer.iter().enumerate() {
            if !sample.is_finite() {
                return Err(FadeLutError::NonFiniteAudioSample { index: idx });
            }
        }
        let len = buffer.len();
        let mut peak_before = 0.0_f64;
        let mut peak_after = 0.0_f64;
        let mut start_gain = 0.0_f64;
        let mut end_gain = 0.0_f64;

        for (idx, slot) in buffer.iter_mut().enumerate() {
            let phase = if len == 1 {
                1.0
            } else {
                (idx as f64) / ((len - 1) as f64)
            };
            let gain = self.sample_unchecked_unit(phase, mode);
            if idx == 0 {
                start_gain = gain;
            }
            if idx + 1 == len {
                end_gain = gain;
            }
            let before_abs = slot.abs();
            if before_abs > peak_before {
                peak_before = before_abs;
            }
            *slot = normalize_zero(*slot * gain);
            let after_abs = slot.abs();
            if after_abs > peak_after {
                peak_after = after_abs;
            }
        }

        Ok(BufferApplySummary {
            processed_frames: len,
            start_gain,
            end_gain,
            peak_before,
            peak_after,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BufferApplySummary {
    pub processed_frames: usize,
    pub start_gain: f64,
    pub end_gain: f64,
    pub peak_before: f64,
    pub peak_after: f64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct CrossfadeLutPair {
    pub fade_out: FadeLutTable,
    pub fade_in: FadeLutTable,
    pub law: CrossfadeComplementLaw,
}

impl CrossfadeLutPair {
    pub fn build(
        curve: CurveParameterSpec,
        table_len: usize,
        law: CrossfadeComplementLaw,
    ) -> Result<Self, FadeLutError> {
        curve.validate()?;
        let base_cfg_out = FadeLutConfig::standard(table_len, FadeDirection::FadeOut, curve);
        let base_cfg_in = FadeLutConfig::standard(table_len, FadeDirection::FadeIn, curve);
        base_cfg_out.validate()?;

        match law {
            CrossfadeComplementLaw::EqualGain => {
                let denom = (table_len - 1) as f64;
                let mut out_samples = Vec::with_capacity(table_len);
                let mut in_samples = Vec::with_capacity(table_len);
                for idx in 0..table_len {
                    let phase = (idx as f64) / denom;
                    let g_in = if idx == 0 {
                        0.0
                    } else if idx + 1 == table_len {
                        1.0
                    } else {
                        evaluate_base_fade_in(&curve, phase)?
                    };
                    let g_out = if idx == 0 {
                        1.0
                    } else if idx + 1 == table_len {
                        0.0
                    } else {
                        normalize_zero((1.0 - g_in).clamp(0.0, 1.0))
                    };
                    out_samples.push(g_out);
                    in_samples.push(g_in);
                }
                let fade_out = FadeLutTable::from_raw_samples(base_cfg_out, out_samples)?;
                let fade_in = FadeLutTable::from_raw_samples(base_cfg_in, in_samples)?;
                Ok(Self {
                    fade_out,
                    fade_in,
                    law,
                })
            }
            CrossfadeComplementLaw::EqualPower => {
                let denom = (table_len - 1) as f64;
                let mut out_samples = Vec::with_capacity(table_len);
                let mut in_samples = Vec::with_capacity(table_len);
                for idx in 0..table_len {
                    let phase = (idx as f64) / denom;
                    let (g_out, g_in) = if idx == 0 {
                        (1.0, 0.0)
                    } else if idx + 1 == table_len {
                        (0.0, 1.0)
                    } else {
                        evaluate_equal_power_pair_exact(&curve, phase)?
                    };
                    out_samples.push(g_out);
                    in_samples.push(g_in);
                }
                let fade_out = FadeLutTable::from_raw_samples(base_cfg_out, out_samples)?;
                let fade_in = FadeLutTable::from_raw_samples(base_cfg_in, in_samples)?;
                Ok(Self {
                    fade_out,
                    fade_in,
                    law,
                })
            }
        }
    }

    pub fn mix_buffers(
        &self,
        out_src: &[f64],
        in_src: &[f64],
        dst: &mut [f64],
        mode: InterpolationMode,
    ) -> Result<BufferApplySummary, FadeLutError> {
        if out_src.is_empty() && in_src.is_empty() && dst.is_empty() {
            return Err(FadeLutError::EmptyBuffer);
        }
        if out_src.len() != in_src.len() || out_src.len() != dst.len() {
            return Err(FadeLutError::BufferLengthMismatch {
                out_len: out_src.len(),
                in_len: in_src.len(),
                dst_len: dst.len(),
            });
        }
        for idx in 0..out_src.len() {
            if !out_src[idx].is_finite() || !in_src[idx].is_finite() {
                return Err(FadeLutError::NonFiniteAudioSample { index: idx });
            }
        }

        let len = dst.len();
        let mut peak_before = 0.0_f64;
        let mut peak_after = 0.0_f64;
        let mut start_gain = 0.0_f64;
        let mut end_gain = 0.0_f64;

        for idx in 0..len {
            let phase = if len == 1 {
                1.0
            } else {
                (idx as f64) / ((len - 1) as f64)
            };
            let g_out = self.fade_out.sample_unchecked_unit(phase, mode);
            let g_in = self.fade_in.sample_unchecked_unit(phase, mode);
            if idx == 0 {
                start_gain = g_out + g_in;
            }
            if idx + 1 == len {
                end_gain = g_out + g_in;
            }
            let src_peak = out_src[idx].abs().max(in_src[idx].abs());
            if src_peak > peak_before {
                peak_before = src_peak;
            }
            let mixed = normalize_zero(out_src[idx] * g_out + in_src[idx] * g_in);
            dst[idx] = mixed;
            if mixed.abs() > peak_after {
                peak_after = mixed.abs();
            }
        }

        Ok(BufferApplySummary {
            processed_frames: len,
            start_gain,
            end_gain,
            peak_before,
            peak_after,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MonotonicityAuditPolicy {
    pub require_exact_zero_one_endpoints: bool,
    pub require_strict_monotonic: bool,
    pub reversal_tolerance: f64,
    pub flat_epsilon: f64,
    pub max_allowed_step_jump: f64,
    pub reject_negative_zero_endpoint: bool,
}

impl MonotonicityAuditPolicy {
    pub fn strict_default() -> Self {
        Self {
            require_exact_zero_one_endpoints: true,
            require_strict_monotonic: true,
            reversal_tolerance: 0.0,
            flat_epsilon: 0.0,
            max_allowed_step_jump: 0.25,
            reject_negative_zero_endpoint: true,
        }
    }

    pub fn relaxed_quantized_f32() -> Self {
        Self {
            require_exact_zero_one_endpoints: true,
            require_strict_monotonic: false,
            reversal_tolerance: 1.0e-7,
            flat_epsilon: 1.0e-7,
            max_allowed_step_jump: 0.25,
            reject_negative_zero_endpoint: true,
        }
    }

    pub fn validate(&self) -> Result<(), FadeLutError> {
        if !self.reversal_tolerance.is_finite() || self.reversal_tolerance < 0.0 {
            return Err(FadeLutError::InvalidTolerance {
                field_name: "reversal_tolerance",
                value: self.reversal_tolerance,
            });
        }
        if !self.flat_epsilon.is_finite() || self.flat_epsilon < 0.0 {
            return Err(FadeLutError::InvalidTolerance {
                field_name: "flat_epsilon",
                value: self.flat_epsilon,
            });
        }
        if !self.max_allowed_step_jump.is_finite() || self.max_allowed_step_jump <= 0.0 {
            return Err(FadeLutError::InvalidTolerance {
                field_name: "max_allowed_step_jump",
                value: self.max_allowed_step_jump,
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct MonotonicityAuditReport {
    pub passed: bool,
    pub direction: FadeDirection,
    pub table_len: usize,
    pub endpoint_zero_exact: bool,
    pub endpoint_one_exact: bool,
    pub strictly_monotonic: bool,
    pub weakly_monotonic: bool,
    pub max_abs_first_diff: f64,
    pub min_abs_first_diff: f64,
    pub max_abs_second_diff: f64,
    pub reversal_count: usize,
    pub flat_segment_count: usize,
    pub violations: Vec<AuditViolation>,
}

pub fn audit_lut_monotonicity(
    lut: &FadeLutTable,
    policy: &MonotonicityAuditPolicy,
) -> Result<MonotonicityAuditReport, FadeLutError> {
    policy.validate()?;
    let samples = lut.samples();
    let len = samples.len();
    let direction = lut.config().direction;
    let mut violations = Vec::new();

    for (idx, &val) in samples.iter().enumerate() {
        if !val.is_finite() {
            violations.push(AuditViolation {
                kind: AuditViolationKind::NonFiniteSample,
                index: Some(idx),
                phase: Some((idx as f64) / ((len - 1) as f64)),
                measured: val,
                limit: 1.0,
                detail: format!("索引 {idx} 处存在非有限数值"),
            });
        } else if !(0.0..=1.0).contains(&val) {
            violations.push(AuditViolation {
                kind: AuditViolationKind::OutOfUnitRange,
                index: Some(idx),
                phase: Some((idx as f64) / ((len - 1) as f64)),
                measured: val,
                limit: 1.0,
                detail: format!("索引 {idx} 处数值 {val} 超出 [0.0, 1.0] 范围"),
            });
        }
    }

    let first = samples[0];
    let last = samples[len - 1];
    let start_target = direction.start_target();
    let end_target = direction.end_target();

    let start_exact = first == start_target
        && (!policy.reject_negative_zero_endpoint
            || !(start_target == 0.0 && first.is_sign_negative()));
    let end_exact = last == end_target
        && (!policy.reject_negative_zero_endpoint
            || !(end_target == 0.0 && last.is_sign_negative()));

    if policy.reject_negative_zero_endpoint {
        if start_target == 0.0 && first == 0.0 && first.is_sign_negative() {
            violations.push(AuditViolation {
                kind: AuditViolationKind::NegativeZeroEndpoint,
                index: Some(0),
                phase: Some(0.0),
                measured: first,
                limit: 0.0,
                detail: String::from("起始零边界带有负零符号位"),
            });
        }
        if end_target == 0.0 && last == 0.0 && last.is_sign_negative() {
            violations.push(AuditViolation {
                kind: AuditViolationKind::NegativeZeroEndpoint,
                index: Some(len - 1),
                phase: Some(1.0),
                measured: last,
                limit: 0.0,
                detail: String::from("结束零边界带有负零符号位"),
            });
        }
    }

    if policy.require_exact_zero_one_endpoints {
        if first != start_target {
            violations.push(AuditViolation {
                kind: AuditViolationKind::StartEndpointMismatch,
                index: Some(0),
                phase: Some(0.0),
                measured: first,
                limit: start_target,
                detail: format!("起始边界值 {first} 未精确等于目标值 {start_target}"),
            });
        }
        if last != end_target {
            violations.push(AuditViolation {
                kind: AuditViolationKind::EndEndpointMismatch,
                index: Some(len - 1),
                phase: Some(1.0),
                measured: last,
                limit: end_target,
                detail: format!("结束边界值 {last} 未精确等于目标值 {end_target}"),
            });
        }
    }

    let (endpoint_zero_exact, endpoint_one_exact) = match direction {
        FadeDirection::FadeIn => (start_exact, end_exact),
        FadeDirection::FadeOut => (end_exact, start_exact),
    };

    let mut max_abs_first_diff = 0.0_f64;
    let mut min_abs_first_diff = f64::INFINITY;
    let mut max_abs_second_diff = 0.0_f64;
    let mut reversal_count = 0_usize;
    let mut flat_segment_count = 0_usize;
    let mut prev_diff: Option<f64> = None;

    for idx in 0..(len - 1) {
        let a = samples[idx];
        let b = samples[idx + 1];
        if !a.is_finite() || !b.is_finite() {
            prev_diff = None;
            continue;
        }
        let diff = b - a;
        let oriented_step = match direction {
            FadeDirection::FadeIn => diff,
            FadeDirection::FadeOut => -diff,
        };
        let abs_diff = diff.abs();
        if abs_diff > max_abs_first_diff {
            max_abs_first_diff = abs_diff;
        }
        if abs_diff < min_abs_first_diff {
            min_abs_first_diff = abs_diff;
        }
        if let Some(pd) = prev_diff {
            let second_abs = (diff - pd).abs();
            if second_abs > max_abs_second_diff {
                max_abs_second_diff = second_abs;
            }
        }
        prev_diff = Some(diff);

        if oriented_step < -policy.reversal_tolerance {
            reversal_count += 1;
            violations.push(AuditViolation {
                kind: AuditViolationKind::MonotonicityReversal,
                index: Some(idx),
                phase: Some((idx as f64) / ((len - 1) as f64)),
                measured: oriented_step,
                limit: -policy.reversal_tolerance,
                detail: format!(
                    "区间 [{idx}, {}] 发生单调性逆转，定向步进={oriented_step:.6e}",
                    idx + 1
                ),
            });
        } else if oriented_step <= policy.flat_epsilon {
            flat_segment_count += 1;
            if policy.require_strict_monotonic {
                violations.push(AuditViolation {
                    kind: AuditViolationKind::FlatPlateauDetected,
                    index: Some(idx),
                    phase: Some((idx as f64) / ((len - 1) as f64)),
                    measured: oriented_step,
                    limit: policy.flat_epsilon,
                    detail: format!(
                        "区间 [{idx}, {}] 存在平顶平台段，定向步进={oriented_step:.6e}",
                        idx + 1
                    ),
                });
            }
        }

        if abs_diff > policy.max_allowed_step_jump {
            violations.push(AuditViolation {
                kind: AuditViolationKind::ExcessiveStepJump,
                index: Some(idx),
                phase: Some((idx as f64) / ((len - 1) as f64)),
                measured: abs_diff,
                limit: policy.max_allowed_step_jump,
                detail: format!(
                    "区间 [{idx}, {}] 单步跃变 {abs_diff:.6} 超出上限 {:.6}",
                    idx + 1,
                    policy.max_allowed_step_jump
                ),
            });
        }
    }

    if !min_abs_first_diff.is_finite() {
        min_abs_first_diff = 0.0;
    }

    let weakly_monotonic = reversal_count == 0;
    let strictly_monotonic = reversal_count == 0 && flat_segment_count == 0;
    let passed = violations.is_empty();

    Ok(MonotonicityAuditReport {
        passed,
        direction,
        table_len: len,
        endpoint_zero_exact,
        endpoint_one_exact,
        strictly_monotonic,
        weakly_monotonic,
        max_abs_first_diff,
        min_abs_first_diff,
        max_abs_second_diff,
        reversal_count,
        flat_segment_count,
        violations,
    })
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CrossfadeComplementAuditConfig {
    pub law: CrossfadeComplementLaw,
    pub interpolation: InterpolationMode,
    pub eval_points: usize,
    pub max_power_deviation_db: f64,
    pub max_gain_sum_error: f64,
    pub check_symmetry: bool,
    pub max_symmetry_error: f64,
}

impl CrossfadeComplementAuditConfig {
    pub fn equal_power_default() -> Self {
        Self {
            law: CrossfadeComplementLaw::EqualPower,
            interpolation: InterpolationMode::Linear,
            eval_points: 2049,
            max_power_deviation_db: 0.05,
            max_gain_sum_error: 0.5,
            check_symmetry: true,
            max_symmetry_error: 1.0e-3,
        }
    }

    pub fn equal_gain_default() -> Self {
        Self {
            law: CrossfadeComplementLaw::EqualGain,
            interpolation: InterpolationMode::Linear,
            eval_points: 2049,
            max_power_deviation_db: 6.5,
            max_gain_sum_error: 1.0e-4,
            check_symmetry: true,
            max_symmetry_error: 1.0e-3,
        }
    }

    pub fn validate(&self) -> Result<(), FadeLutError> {
        if self.eval_points < 3 {
            return Err(FadeLutError::InvalidEvalGridSize {
                actual: self.eval_points,
                min: 3,
            });
        }
        if !self.max_power_deviation_db.is_finite() || self.max_power_deviation_db < 0.0 {
            return Err(FadeLutError::InvalidTolerance {
                field_name: "max_power_deviation_db",
                value: self.max_power_deviation_db,
            });
        }
        if !self.max_gain_sum_error.is_finite() || self.max_gain_sum_error < 0.0 {
            return Err(FadeLutError::InvalidTolerance {
                field_name: "max_gain_sum_error",
                value: self.max_gain_sum_error,
            });
        }
        if !self.max_symmetry_error.is_finite() || self.max_symmetry_error < 0.0 {
            return Err(FadeLutError::InvalidTolerance {
                field_name: "max_symmetry_error",
                value: self.max_symmetry_error,
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct CrossfadeComplementReport {
    pub passed: bool,
    pub law: CrossfadeComplementLaw,
    pub eval_points: usize,
    pub min_power_sum: f64,
    pub max_power_sum: f64,
    pub max_power_error_linear: f64,
    pub rms_power_error_linear: f64,
    pub max_power_deviation_db: f64,
    pub worst_power_phase: f64,
    pub min_gain_sum: f64,
    pub max_gain_sum: f64,
    pub max_gain_sum_error: f64,
    pub worst_gain_phase: f64,
    pub midpoint_fade_out_gain: f64,
    pub midpoint_fade_in_gain: f64,
    pub midpoint_power_db: f64,
    pub midpoint_gain_db: f64,
    pub max_symmetry_error: f64,
    pub violations: Vec<AuditViolation>,
}

pub fn audit_crossfade_complement(
    fade_out: &FadeLutTable,
    fade_in: &FadeLutTable,
    audit_cfg: &CrossfadeComplementAuditConfig,
) -> Result<CrossfadeComplementReport, FadeLutError> {
    audit_cfg.validate()?;
    if fade_out.config().direction != FadeDirection::FadeOut
        || fade_in.config().direction != FadeDirection::FadeIn
    {
        return Err(FadeLutError::CrossfadeDirectionMismatch {
            fade_out_dir: fade_out.config().direction,
            fade_in_dir: fade_in.config().direction,
        });
    }

    let n = audit_cfg.eval_points;
    let denom = (n - 1) as f64;
    let mut min_power_sum = f64::INFINITY;
    let mut max_power_sum = f64::NEG_INFINITY;
    let mut max_power_error_linear = 0.0_f64;
    let mut sum_sq_power_err = 0.0_f64;
    let mut max_power_deviation_db = 0.0_f64;
    let mut worst_power_phase = 0.0_f64;

    let mut min_gain_sum = f64::INFINITY;
    let mut max_gain_sum = f64::NEG_INFINITY;
    let mut max_gain_sum_error = 0.0_f64;
    let mut worst_gain_phase = 0.0_f64;

    let mut max_symmetry_error = 0.0_f64;
    let mut worst_symmetry_phase = 0.0_f64;

    for idx in 0..n {
        let phase = (idx as f64) / denom;
        let g_out = fade_out.sample_at(phase, audit_cfg.interpolation)?;
        let g_in = fade_in.sample_at(phase, audit_cfg.interpolation)?;
        let g_out_mirror = fade_out.sample_at(1.0 - phase, audit_cfg.interpolation)?;

        let power_sum = g_out * g_out + g_in * g_in;
        let power_err = (power_sum - 1.0).abs();
        let power_dev_db = power_to_db(power_sum).abs();

        if power_sum < min_power_sum {
            min_power_sum = power_sum;
        }
        if power_sum > max_power_sum {
            max_power_sum = power_sum;
        }
        if power_err > max_power_error_linear {
            max_power_error_linear = power_err;
        }
        sum_sq_power_err += power_err * power_err;
        if power_dev_db > max_power_deviation_db {
            max_power_deviation_db = power_dev_db;
            worst_power_phase = phase;
        }

        let gain_sum = g_out + g_in;
        let gain_err = (gain_sum - 1.0).abs();
        if gain_sum < min_gain_sum {
            min_gain_sum = gain_sum;
        }
        if gain_sum > max_gain_sum {
            max_gain_sum = gain_sum;
        }
        if gain_err > max_gain_sum_error {
            max_gain_sum_error = gain_err;
            worst_gain_phase = phase;
        }

        let sym_err = (g_in - g_out_mirror).abs();
        if sym_err > max_symmetry_error {
            max_symmetry_error = sym_err;
            worst_symmetry_phase = phase;
        }
    }

    let rms_power_error_linear = (sum_sq_power_err / (n as f64)).sqrt();
    let midpoint_fade_out_gain = fade_out.sample_at(0.5, audit_cfg.interpolation)?;
    let midpoint_fade_in_gain = fade_in.sample_at(0.5, audit_cfg.interpolation)?;
    let midpoint_power_db = power_to_db(
        midpoint_fade_out_gain * midpoint_fade_out_gain
            + midpoint_fade_in_gain * midpoint_fade_in_gain,
    );
    let midpoint_gain_db = linear_to_db(midpoint_fade_out_gain + midpoint_fade_in_gain);

    let mut violations = Vec::new();
    match audit_cfg.law {
        CrossfadeComplementLaw::EqualPower => {
            if max_power_deviation_db > audit_cfg.max_power_deviation_db {
                violations.push(AuditViolation {
                    kind: AuditViolationKind::EqualPowerDeviationExceeded,
                    index: None,
                    phase: Some(worst_power_phase),
                    measured: max_power_deviation_db,
                    limit: audit_cfg.max_power_deviation_db,
                    detail: format!(
                        "相位 {worst_power_phase:.4} 处等功率偏差 {max_power_deviation_db:.4} dB 超出阈值 {:.4} dB",
                        audit_cfg.max_power_deviation_db
                    ),
                });
            }
        }
        CrossfadeComplementLaw::EqualGain => {
            if max_gain_sum_error > audit_cfg.max_gain_sum_error {
                violations.push(AuditViolation {
                    kind: AuditViolationKind::EqualGainDeviationExceeded,
                    index: None,
                    phase: Some(worst_gain_phase),
                    measured: max_gain_sum_error,
                    limit: audit_cfg.max_gain_sum_error,
                    detail: format!(
                        "相位 {worst_gain_phase:.4} 处等增益和误差 {max_gain_sum_error:.6e} 超出阈值 {:.6e}",
                        audit_cfg.max_gain_sum_error
                    ),
                });
            }
        }
    }

    if audit_cfg.check_symmetry && max_symmetry_error > audit_cfg.max_symmetry_error {
        violations.push(AuditViolation {
            kind: AuditViolationKind::CrossfadeSymmetryExceeded,
            index: None,
            phase: Some(worst_symmetry_phase),
            measured: max_symmetry_error,
            limit: audit_cfg.max_symmetry_error,
            detail: format!(
                "相位 {worst_symmetry_phase:.4} 处淡入淡出镜像对称误差 {max_symmetry_error:.6e} 超出阈值 {:.6e}",
                audit_cfg.max_symmetry_error
            ),
        });
    }

    let passed = violations.is_empty();
    Ok(CrossfadeComplementReport {
        passed,
        law: audit_cfg.law,
        eval_points: n,
        min_power_sum,
        max_power_sum,
        max_power_error_linear,
        rms_power_error_linear,
        max_power_deviation_db,
        worst_power_phase,
        min_gain_sum,
        max_gain_sum,
        max_gain_sum_error,
        worst_gain_phase,
        midpoint_fade_out_gain,
        midpoint_fade_in_gain,
        midpoint_power_db,
        midpoint_gain_db,
        max_symmetry_error,
        violations,
    })
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct InterpolationAuditConfig {
    pub mode: InterpolationMode,
    pub eval_points: usize,
    pub max_allowed_abs_error: f64,
    pub include_interval_midpoints: bool,
}

impl InterpolationAuditConfig {
    pub fn standard(mode: InterpolationMode, max_allowed_abs_error: f64) -> Self {
        Self {
            mode,
            eval_points: 4097,
            max_allowed_abs_error,
            include_interval_midpoints: true,
        }
    }

    pub fn validate(&self) -> Result<(), FadeLutError> {
        if self.eval_points < 3 {
            return Err(FadeLutError::InvalidEvalGridSize {
                actual: self.eval_points,
                min: 3,
            });
        }
        if !self.max_allowed_abs_error.is_finite() || self.max_allowed_abs_error < 0.0 {
            return Err(FadeLutError::InvalidTolerance {
                field_name: "max_allowed_abs_error",
                value: self.max_allowed_abs_error,
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct InterpolationErrorReport {
    pub passed: bool,
    pub mode: InterpolationMode,
    pub table_len: usize,
    pub evaluated_points: usize,
    pub max_abs_error: f64,
    pub rms_error: f64,
    pub sqnr_db: f64,
    pub worst_phase: f64,
    pub worst_exact_value: f64,
    pub worst_lut_value: f64,
    pub violations: Vec<AuditViolation>,
}

pub fn audit_interpolation_error(
    lut: &FadeLutTable,
    audit_cfg: &InterpolationAuditConfig,
) -> Result<InterpolationErrorReport, FadeLutError> {
    audit_cfg.validate()?;
    let lut_cfg = lut.config();
    let mut phases = Vec::with_capacity(
        audit_cfg.eval_points
            + if audit_cfg.include_interval_midpoints {
                lut.len()
            } else {
                0
            },
    );

    let denom = (audit_cfg.eval_points - 1) as f64;
    for idx in 0..audit_cfg.eval_points {
        phases.push((idx as f64) / denom);
    }
    if audit_cfg.include_interval_midpoints {
        let lut_denom = (lut.len() - 1) as f64;
        for idx in 0..(lut.len() - 1) {
            phases.push(((idx as f64) + 0.5) / lut_denom);
        }
    }

    let mut max_abs_error = 0.0_f64;
    let mut sum_sq_err = 0.0_f64;
    let mut sum_sq_sig = 0.0_f64;
    let mut worst_phase = 0.0_f64;
    let mut worst_exact_value = 0.0_f64;
    let mut worst_lut_value = 0.0_f64;

    for &phase in &phases {
        let exact = evaluate_exact_curve(&lut_cfg.curve, lut_cfg.direction, phase)?;
        let approx = lut.sample_at(phase, audit_cfg.mode)?;
        let err = (approx - exact).abs();
        sum_sq_err += err * err;
        sum_sq_sig += exact * exact;
        if err > max_abs_error {
            max_abs_error = err;
            worst_phase = phase;
            worst_exact_value = exact;
            worst_lut_value = approx;
        }
    }

    let count = phases.len();
    let rms_error = (sum_sq_err / (count as f64)).sqrt();
    let sqnr_db = if sum_sq_err <= 0.0 {
        240.0
    } else {
        power_to_db(sum_sq_sig / sum_sq_err).min(240.0)
    };

    let mut violations = Vec::new();
    if max_abs_error > audit_cfg.max_allowed_abs_error {
        violations.push(AuditViolation {
            kind: AuditViolationKind::InterpolationErrorExceeded,
            index: None,
            phase: Some(worst_phase),
            measured: max_abs_error,
            limit: audit_cfg.max_allowed_abs_error,
            detail: format!(
                "{}在相位 {worst_phase:.4} 处误差 {max_abs_error:.6e} 超出预算 {:.6e}",
                audit_cfg.mode.label_zh(),
                audit_cfg.max_allowed_abs_error
            ),
        });
    }

    Ok(InterpolationErrorReport {
        passed: violations.is_empty(),
        mode: audit_cfg.mode,
        table_len: lut.len(),
        evaluated_points: count,
        max_abs_error,
        rms_error,
        sqnr_db,
        worst_phase,
        worst_exact_value,
        worst_lut_value,
        violations,
    })
}

#[derive(Clone, PartialEq, Debug)]
pub struct TableLenRecommendation {
    pub recommended_len: usize,
    pub recommended_max_error: f64,
    pub recommended_sqnr_db: f64,
    pub benchmark_by_len: BTreeMap<usize, InterpolationErrorReport>,
}

pub fn recommend_min_table_len(
    curve: CurveParameterSpec,
    direction: FadeDirection,
    mode: InterpolationMode,
    max_allowed_abs_error: f64,
    candidate_lengths: &[usize],
) -> Result<TableLenRecommendation, FadeLutError> {
    curve.validate()?;
    if candidate_lengths.is_empty() {
        return Err(FadeLutError::EmptyCandidateLengths);
    }
    if !max_allowed_abs_error.is_finite() || max_allowed_abs_error < 0.0 {
        return Err(FadeLutError::InvalidTolerance {
            field_name: "max_allowed_abs_error",
            value: max_allowed_abs_error,
        });
    }

    let mut sorted_unique = BTreeSet::new();
    for &len in candidate_lengths {
        sorted_unique.insert(len);
    }

    let mut benchmark_by_len = BTreeMap::new();
    let mut chosen: Option<(usize, f64, f64)> = None;
    let mut best_overall: Option<(usize, f64)> = None;

    for len in sorted_unique {
        let mut cfg = FadeLutConfig::standard(len, direction, curve);
        cfg.require_midpoint_alignment = false;
        let lut = FadeLutTable::build(cfg)?;
        let audit_cfg = InterpolationAuditConfig::standard(mode, max_allowed_abs_error);
        let report = audit_interpolation_error(&lut, &audit_cfg)?;
        match best_overall {
            None => best_overall = Some((len, report.max_abs_error)),
            Some((_, prev_err)) => {
                if report.max_abs_error < prev_err {
                    best_overall = Some((len, report.max_abs_error));
                }
            }
        }
        if chosen.is_none() && report.passed {
            chosen = Some((len, report.max_abs_error, report.sqnr_db));
        }
        benchmark_by_len.insert(len, report);
    }

    match chosen {
        Some((recommended_len, recommended_max_error, recommended_sqnr_db)) => {
            Ok(TableLenRecommendation {
                recommended_len,
                recommended_max_error,
                recommended_sqnr_db,
                benchmark_by_len,
            })
        }
        None => {
            let (best_len, best_error) = match best_overall {
                Some(pair) => pair,
                None => (0, f64::INFINITY),
            };
            Err(FadeLutError::NoCandidateSatisfiesBudget {
                best_len,
                best_error,
                budget: max_allowed_abs_error,
            })
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct ComprehensiveLutAuditResult {
    pub preset_name: String,
    pub curve_kind: FadeCurveKind,
    pub direction: FadeDirection,
    pub table_len: usize,
    pub checksum_fnv1a64: u64,
    pub monotonicity: MonotonicityAuditReport,
    pub linear_interp: InterpolationErrorReport,
    pub cubic_interp: InterpolationErrorReport,
    pub overall_passed: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct FadeLutSpecRegistry {
    entries: BTreeMap<String, FadeLutTable>,
    covered_kinds: BTreeSet<FadeCurveKind>,
}

impl FadeLutSpecRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
            covered_kinds: BTreeSet::new(),
        }
    }

    pub fn with_daw_standard_presets(table_len: usize) -> Result<Self, FadeLutError> {
        let mut registry = Self::new();
        let specs = [
            (
                "linear_fade_in",
                FadeDirection::FadeIn,
                CurveParameterSpec::linear(),
            ),
            (
                "linear_fade_out",
                FadeDirection::FadeOut,
                CurveParameterSpec::linear(),
            ),
            (
                "log_fast_fade_in",
                FadeDirection::FadeIn,
                CurveParameterSpec::logarithmic(9.0),
            ),
            (
                "exp_slow_fade_in",
                FadeDirection::FadeIn,
                CurveParameterSpec::exponential(4.0),
            ),
            (
                "cosine_smooth_fade_in",
                FadeDirection::FadeIn,
                CurveParameterSpec::cosine(),
            ),
            (
                "equal_power_sine_in",
                FadeDirection::FadeIn,
                CurveParameterSpec::equal_power_sine(),
            ),
            (
                "equal_power_sine_out",
                FadeDirection::FadeOut,
                CurveParameterSpec::equal_power_sine(),
            ),
            (
                "scurve_power_fade_in",
                FadeDirection::FadeIn,
                CurveParameterSpec::s_curve(2.5, 0.5, SCurveFormula::PiecewisePower),
            ),
            (
                "scurve_logistic_fade_out",
                FadeDirection::FadeOut,
                CurveParameterSpec::s_curve(4.0, 0.5, SCurveFormula::NormalizedLogistic),
            ),
        ];

        for (name, direction, curve) in specs {
            let cfg = FadeLutConfig::standard(table_len, direction, curve);
            let lut = FadeLutTable::build(cfg)?;
            registry.register(name, lut)?;
        }
        Ok(registry)
    }

    pub fn register(&mut self, name: &str, lut: FadeLutTable) -> Result<(), FadeLutError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(FadeLutError::EmptyPresetName);
        }
        if self.entries.contains_key(trimmed) {
            return Err(FadeLutError::DuplicatePresetName {
                name: trimmed.to_owned(),
            });
        }
        self.covered_kinds.insert(lut.config().curve.curve_kind);
        self.entries.insert(trimmed.to_owned(), lut);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&FadeLutTable, FadeLutError> {
        match self.entries.get(name) {
            Some(lut) => Ok(lut),
            None => Err(FadeLutError::PresetNotFound {
                name: name.to_owned(),
            }),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn covered_curve_kinds(&self) -> &BTreeSet<FadeCurveKind> {
        &self.covered_kinds
    }

    pub fn preset_names(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }

    pub fn audit_all(
        &self,
        mono_policy: &MonotonicityAuditPolicy,
        linear_budget: f64,
        cubic_budget: f64,
    ) -> Result<BTreeMap<String, ComprehensiveLutAuditResult>, FadeLutError> {
        let mut results = BTreeMap::new();
        let linear_cfg =
            InterpolationAuditConfig::standard(InterpolationMode::Linear, linear_budget);
        let cubic_cfg =
            InterpolationAuditConfig::standard(InterpolationMode::CubicHermite, cubic_budget);

        for (name, lut) in &self.entries {
            let monotonicity = audit_lut_monotonicity(lut, mono_policy)?;
            let linear_interp = audit_interpolation_error(lut, &linear_cfg)?;
            let cubic_interp = audit_interpolation_error(lut, &cubic_cfg)?;
            let overall_passed = monotonicity.passed && linear_interp.passed && cubic_interp.passed;
            let cfg = lut.config();
            results.insert(
                name.clone(),
                ComprehensiveLutAuditResult {
                    preset_name: name.clone(),
                    curve_kind: cfg.curve.curve_kind,
                    direction: cfg.direction,
                    table_len: lut.len(),
                    checksum_fnv1a64: lut.checksum_fnv1a64(),
                    monotonicity,
                    linear_interp,
                    cubic_interp,
                    overall_passed,
                },
            );
        }
        Ok(results)
    }

    pub fn export_manifest(&self) -> String {
        let mut body = String::from("ARCH_FADE_LUT_SPEC_V1\n");
        for (name, lut) in &self.entries {
            let cfg = lut.config();
            body.push_str(&format!(
                "ENTRY|{}|{}|{}|{}|{:.6}|{:.6}|{}|0x{:016x}\n",
                name,
                cfg.curve.curve_kind.code_name(),
                cfg.direction.code_name(),
                lut.len(),
                cfg.curve.curvature,
                cfg.curve.s_curve_inflection,
                cfg.curve.s_curve_formula.code_name(),
                lut.checksum_fnv1a64()
            ));
        }
        let digest = fnv1a_hash_bytes(body.as_bytes());
        body.push_str(&format!("CHECKSUM|0x{digest:016x}\n"));
        body
    }

    pub fn verify_manifest(manifest: &str) -> Result<usize, FadeLutError> {
        let mut lines: Vec<&str> = manifest.lines().collect();
        if lines.len() < 2 {
            return Err(FadeLutError::ManifestFormatInvalid {
                reason: String::from("清单行数不足，缺少头部或校验尾行"),
            });
        }
        if lines[0] != "ARCH_FADE_LUT_SPEC_V1" {
            return Err(FadeLutError::ManifestFormatInvalid {
                reason: format!("清单版本头不匹配：{}", lines[0]),
            });
        }
        let checksum_line = match lines.pop() {
            Some(line) => line,
            None => {
                return Err(FadeLutError::ManifestFormatInvalid {
                    reason: String::from("缺少末尾校验行"),
                });
            }
        };
        let hex_str = match checksum_line.strip_prefix("CHECKSUM|0x") {
            Some(rest) => rest,
            None => {
                return Err(FadeLutError::ManifestFormatInvalid {
                    reason: String::from("校验行前缀非法，必须为 CHECKSUM|0x"),
                });
            }
        };
        let recorded = match u64::from_str_radix(hex_str, 16) {
            Ok(val) => val,
            Err(_) => {
                return Err(FadeLutError::ManifestFormatInvalid {
                    reason: String::from("校验和十六进制字段无法解析"),
                });
            }
        };

        let mut payload = String::new();
        let mut entry_count = 0_usize;
        for (idx, line) in lines.iter().enumerate() {
            if idx > 0 {
                if !line.starts_with("ENTRY|") {
                    return Err(FadeLutError::ManifestFormatInvalid {
                        reason: format!("第 {} 行条目格式非法", idx + 1),
                    });
                }
                entry_count += 1;
            }
            payload.push_str(line);
            payload.push('\n');
        }
        let computed = fnv1a_hash_bytes(payload.as_bytes());
        if computed != recorded {
            return Err(FadeLutError::ManifestChecksumMismatch { computed, recorded });
        }
        Ok(entry_count)
    }
}

impl Default for FadeLutSpecRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
