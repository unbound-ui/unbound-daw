use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CURVATURE: f64 = 0.25;
const MAX_CURVATURE: f64 = 8.0;
const MIN_COMPENSATION_DB: f64 = -24.0;
const MAX_COMPENSATION_DB: f64 = 24.0;
const MAX_LUT_POINTS: usize = 65_536;
const MIN_AUDIT_SAMPLES: usize = 8;
const MAX_CROSSFADE_SAMPLES: u64 = 384_000 * 600;
const POWER_EPSILON: f64 = 1e-9;
const EQUAL_POWER_TOLERANCE_DB: f64 = 0.05;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq)]
pub enum CrossfadeSpecError {
    InvalidSampleRate(u32),
    NonFiniteValue(&'static str),
    InvalidProgress(f64),
    InvalidCurvature(f64),
    InvalidLeftRatio(f64),
    InvalidCompensationDb {
        label: &'static str,
        value_db: f64,
    },
    InvalidClipRange {
        clip_id: u64,
        start: u64,
        end: u64,
    },
    InvalidClipGain {
        clip_id: u64,
        gain: f64,
    },
    InvalidRequestedOverlap(u64),
    RequestedOverlapTooLarge {
        requested: u64,
        limit: u64,
    },
    InsufficientTailHandle {
        clip_id: u64,
        required: u64,
        available: u64,
    },
    InsufficientHeadHandle {
        clip_id: u64,
        required: u64,
        available: u64,
    },
    BoundaryExceedsClipBody {
        clip_id: u64,
        boundary: u64,
    },
    TimelineUnderflow,
    ZeroLengthResolvedOverlap,
    InvalidLutPointCount(usize),
    InvalidAuditSampleCount(usize),
    DuplicateCrossfadeId(u64),
    CrossfadeNotFound(u64),
    BufferLengthMismatch {
        fade_out_len: usize,
        fade_in_len: usize,
        out_len: usize,
    },
    CrossfadeLengthMismatch {
        expected: usize,
        actual: usize,
    },
    OverlappingCrossfades {
        first_id: u64,
        second_id: u64,
    },
    EmptyPlan,
}

impl CrossfadeSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate(rate) => format!(
                "采样率 {rate} Hz 非法，必须在 {MIN_SAMPLE_RATE_HZ} 到 {MAX_SAMPLE_RATE_HZ} Hz 之间"
            ),
            Self::NonFiniteValue(field) => format!("字段“{field}”包含非有限数值（NaN 或无穷大）"),
            Self::InvalidProgress(val) => format!("归一化进度 {val} 越界，必须在 0.0 到 1.0 之间"),
            Self::InvalidCurvature(val) => {
                format!("曲线曲率 {val} 越界，必须在 {MIN_CURVATURE} 到 {MAX_CURVATURE} 之间")
            }
            Self::InvalidLeftRatio(val) => {
                format!("左侧占比 {val} 越界，必须在 0.0 到 1.0 之间")
            }
            Self::InvalidCompensationDb { label, value_db } => format!(
                "{label}补偿增益 {value_db} dB 越界，必须在 {MIN_COMPENSATION_DB} 到 {MAX_COMPENSATION_DB} dB 之间"
            ),
            Self::InvalidClipRange {
                clip_id,
                start,
                end,
            } => {
                format!("片段 {clip_id} 时间区间非法：起始采样 {start} 大于或等于结束采样 {end}")
            }
            Self::InvalidClipGain { clip_id, gain } => {
                format!("片段 {clip_id} 线性增益 {gain} 非法，必须为有限非负数")
            }
            Self::InvalidRequestedOverlap(len) => {
                format!("请求的重叠长度 {len} 采样非法，必须大于 0")
            }
            Self::RequestedOverlapTooLarge { requested, limit } => {
                format!("请求的重叠长度 {requested} 采样超出最大允许上限 {limit}")
            }
            Self::InsufficientTailHandle {
                clip_id,
                required,
                available,
            } => format!(
                "左侧片段 {clip_id} 可用尾卷手柄不足：需要 {required} 采样，实际仅有 {available} 采样"
            ),
            Self::InsufficientHeadHandle {
                clip_id,
                required,
                available,
            } => format!(
                "右侧片段 {clip_id} 可用预卷手柄不足：需要 {required} 采样，实际仅有 {available} 采样"
            ),
            Self::BoundaryExceedsClipBody { clip_id, boundary } => {
                format!("交叉淡化边界 {boundary} 超出片段 {clip_id} 本体范围")
            }
            Self::TimelineUnderflow => String::from("交叉淡化左边界发生时间线零点下溢"),
            Self::ZeroLengthResolvedOverlap => String::from("钳位求解后的有效重叠长度为 0 采样"),
            Self::InvalidLutPointCount(count) => {
                format!("查找表采样点数 {count} 非法，必须在 2 到 {MAX_LUT_POINTS} 之间")
            }
            Self::InvalidAuditSampleCount(count) => {
                format!(
                    "能量审计采样点数 {count} 非法，必须在 {MIN_AUDIT_SAMPLES} 到 {MAX_LUT_POINTS} 之间"
                )
            }
            Self::DuplicateCrossfadeId(id) => format!("交叉淡化编号 {id} 已存在，不允许重复插入"),
            Self::CrossfadeNotFound(id) => format!("未找到编号为 {id} 的交叉淡化记录"),
            Self::BufferLengthMismatch {
                fade_out_len,
                fade_in_len,
                out_len,
            } => format!(
                "音频缓冲区长度不一致：淡出 {fade_out_len}、淡入 {fade_in_len}、输出 {out_len}"
            ),
            Self::CrossfadeLengthMismatch { expected, actual } => {
                format!("音频缓冲区长度 {actual} 与交叉淡化边界长度 {expected} 不一致")
            }
            Self::OverlappingCrossfades {
                first_id,
                second_id,
            } => {
                format!("交叉淡化 {first_id} 与 {second_id} 的时间线区间发生重叠冲突")
            }
            Self::EmptyPlan => String::from("时间线交叉淡化规划器当前为空"),
        }
    }
}

impl fmt::Display for CrossfadeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for CrossfadeSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurveKind {
    Linear,
    EqualPowerSineCosine,
    EqualPowerSqrt,
    EqualPowerSmoothStep,
    EqualGainCosine,
    FastAttackSlowRelease,
    SlowAttackFastRelease,
    CustomPowerLaw,
}

impl CrossfadeCurveKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Linear => "线性等增益",
            Self::EqualPowerSineCosine => "正余弦等功率",
            Self::EqualPowerSqrt => "平方根等功率",
            Self::EqualPowerSmoothStep => "平滑阶跃等功率",
            Self::EqualGainCosine => "半余弦等增益",
            Self::FastAttackSlowRelease => "快入慢出",
            Self::SlowAttackFastRelease => "慢入快出",
            Self::CustomPowerLaw => "自定义幂律等功率",
        }
    }

    pub fn is_equal_power(&self) -> bool {
        matches!(
            self,
            Self::EqualPowerSineCosine
                | Self::EqualPowerSqrt
                | Self::EqualPowerSmoothStep
                | Self::CustomPowerLaw
        )
    }

    pub fn is_equal_gain(&self) -> bool {
        matches!(self, Self::Linear | Self::EqualGainCosine)
    }

    fn code(self) -> u8 {
        match self {
            Self::Linear => 1,
            Self::EqualPowerSineCosine => 2,
            Self::EqualPowerSqrt => 3,
            Self::EqualPowerSmoothStep => 4,
            Self::EqualGainCosine => 5,
            Self::FastAttackSlowRelease => 6,
            Self::SlowAttackFastRelease => 7,
            Self::CustomPowerLaw => 8,
        }
    }
}

impl fmt::Display for CrossfadeCurveKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OverlapAlignment {
    Centered,
    PreRoll,
    PostRoll,
    CustomRatio,
}

impl OverlapAlignment {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Centered => "接缝居中对齐",
            Self::PreRoll => "切点前导对齐",
            Self::PostRoll => "切点尾音对齐",
            Self::CustomRatio => "自定义比例对齐",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Centered => 1,
            Self::PreRoll => 2,
            Self::PostRoll => 3,
            Self::CustomRatio => 4,
        }
    }
}

impl fmt::Display for OverlapAlignment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipBoundary {
    pub clip_id: u64,
    pub timeline_start_sample: u64,
    pub timeline_end_sample: u64,
    pub head_handle_samples: u64,
    pub tail_handle_samples: u64,
    pub gain_linear: f64,
}

impl ClipBoundary {
    pub fn validate(&self) -> Result<(), CrossfadeSpecError> {
        if self.timeline_start_sample >= self.timeline_end_sample {
            return Err(CrossfadeSpecError::InvalidClipRange {
                clip_id: self.clip_id,
                start: self.timeline_start_sample,
                end: self.timeline_end_sample,
            });
        }
        if !self.gain_linear.is_finite() || self.gain_linear < 0.0 {
            return Err(CrossfadeSpecError::InvalidClipGain {
                clip_id: self.clip_id,
                gain: self.gain_linear,
            });
        }
        Ok(())
    }

    pub fn duration_samples(&self) -> u64 {
        self.timeline_end_sample
            .saturating_sub(self.timeline_start_sample)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeCurveConfig {
    pub curve_kind: CrossfadeCurveKind,
    pub alignment: OverlapAlignment,
    pub custom_left_ratio: f64,
    pub curvature: f64,
    pub fade_out_compensation_db: f64,
    pub fade_in_compensation_db: f64,
    pub clamp_handles: bool,
    pub zero_crossing_snap_samples: u64,
    pub sample_rate_hz: u32,
}

impl Default for CrossfadeCurveConfig {
    fn default() -> Self {
        Self {
            curve_kind: CrossfadeCurveKind::EqualPowerSineCosine,
            alignment: OverlapAlignment::Centered,
            custom_left_ratio: 0.5,
            curvature: 1.0,
            fade_out_compensation_db: 0.0,
            fade_in_compensation_db: 0.0,
            clamp_handles: false,
            zero_crossing_snap_samples: 0,
            sample_rate_hz: 48_000,
        }
    }
}

impl CrossfadeCurveConfig {
    pub fn validate(&self) -> Result<(), CrossfadeSpecError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(CrossfadeSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.curvature.is_finite() {
            return Err(CrossfadeSpecError::NonFiniteValue("曲线曲率"));
        }
        if self.curvature < MIN_CURVATURE || self.curvature > MAX_CURVATURE {
            return Err(CrossfadeSpecError::InvalidCurvature(self.curvature));
        }
        if !self.custom_left_ratio.is_finite() {
            return Err(CrossfadeSpecError::NonFiniteValue("左侧占比"));
        }
        if self.custom_left_ratio < 0.0 || self.custom_left_ratio > 1.0 {
            return Err(CrossfadeSpecError::InvalidLeftRatio(self.custom_left_ratio));
        }
        if !self.fade_out_compensation_db.is_finite() {
            return Err(CrossfadeSpecError::NonFiniteValue("淡出补偿增益"));
        }
        if self.fade_out_compensation_db < MIN_COMPENSATION_DB
            || self.fade_out_compensation_db > MAX_COMPENSATION_DB
        {
            return Err(CrossfadeSpecError::InvalidCompensationDb {
                label: "淡出端",
                value_db: self.fade_out_compensation_db,
            });
        }
        if !self.fade_in_compensation_db.is_finite() {
            return Err(CrossfadeSpecError::NonFiniteValue("淡入补偿增益"));
        }
        if self.fade_in_compensation_db < MIN_COMPENSATION_DB
            || self.fade_in_compensation_db > MAX_COMPENSATION_DB
        {
            return Err(CrossfadeSpecError::InvalidCompensationDb {
                label: "淡入端",
                value_db: self.fade_in_compensation_db,
            });
        }
        Ok(())
    }

    fn left_ratio(&self) -> f64 {
        match self.alignment {
            OverlapAlignment::Centered => 0.5,
            OverlapAlignment::PreRoll => 1.0,
            OverlapAlignment::PostRoll => 0.0,
            OverlapAlignment::CustomRatio => self.custom_left_ratio,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainPair {
    pub progress: f64,
    pub fade_out: f64,
    pub fade_in: f64,
    pub linear_sum: f64,
    pub power_sum: f64,
    pub power_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveAuditReport {
    pub curve_kind: CrossfadeCurveKind,
    pub sample_count: usize,
    pub min_power_sum: f64,
    pub max_power_sum: f64,
    pub mean_power_sum: f64,
    pub max_power_deviation_db: f64,
    pub min_linear_sum: f64,
    pub max_linear_sum: f64,
    pub satisfies_equal_power: bool,
    pub satisfies_equal_gain: bool,
    pub fade_out_monotonic: bool,
    pub fade_in_monotonic: bool,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlapBoundarySpec {
    pub left_clip_id: u64,
    pub right_clip_id: u64,
    pub seam_sample: u64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub length_samples: u64,
    pub left_extension_samples: u64,
    pub right_extension_samples: u64,
    pub natural_overlap_samples: u64,
    pub was_clamped: bool,
    pub duration_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeEntry {
    pub crossfade_id: u64,
    pub boundary: OverlapBoundarySpec,
    pub config: CrossfadeCurveConfig,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderStats {
    pub frames_rendered: usize,
    pub peak_abs: f64,
    pub rms: f64,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlapConflict {
    pub first_crossfade_id: u64,
    pub second_crossfade_id: u64,
    pub overlap_samples: u64,
}

pub fn normalize_signed_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn db_to_linear(db: f64) -> Result<f64, CrossfadeSpecError> {
    if !db.is_finite() {
        return Err(CrossfadeSpecError::NonFiniteValue("分贝值"));
    }
    Ok(normalize_signed_zero(10.0_f64.powf(db / 20.0)))
}

pub fn linear_to_db(linear: f64) -> Result<f64, CrossfadeSpecError> {
    if !linear.is_finite() {
        return Err(CrossfadeSpecError::NonFiniteValue("线性增益"));
    }
    if linear <= POWER_EPSILON {
        return Ok(-180.0);
    }
    Ok(normalize_signed_zero(20.0 * linear.log10()))
}

pub fn samples_to_ms(samples: u64, sample_rate_hz: u32) -> Result<f64, CrossfadeSpecError> {
    if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(CrossfadeSpecError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(normalize_signed_zero(
        (samples as f64) * 1000.0 / (sample_rate_hz as f64),
    ))
}

pub fn ms_to_samples(ms: f64, sample_rate_hz: u32) -> Result<u64, CrossfadeSpecError> {
    if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(CrossfadeSpecError::InvalidSampleRate(sample_rate_hz));
    }
    if !ms.is_finite() || ms < 0.0 {
        return Err(CrossfadeSpecError::NonFiniteValue("毫秒时长"));
    }
    let raw = (ms * (sample_rate_hz as f64) / 1000.0).round();
    if !raw.is_finite() || raw < 0.0 {
        return Err(CrossfadeSpecError::NonFiniteValue("换算采样数"));
    }
    Ok(raw as u64)
}

fn raw_curve_gains(curve_kind: CrossfadeCurveKind, t: f64, curvature: f64) -> (f64, f64) {
    match curve_kind {
        CrossfadeCurveKind::Linear => (1.0 - t, t),
        CrossfadeCurveKind::EqualPowerSineCosine => {
            let theta = FRAC_PI_2 * t;
            (theta.cos(), theta.sin())
        }
        CrossfadeCurveKind::EqualPowerSqrt => ((1.0 - t).max(0.0).sqrt(), t.max(0.0).sqrt()),
        CrossfadeCurveKind::EqualPowerSmoothStep => {
            let s = t * t * (3.0 - 2.0 * t);
            let theta = FRAC_PI_2 * s;
            (theta.cos(), theta.sin())
        }
        CrossfadeCurveKind::EqualGainCosine => {
            let w = 0.5 * (1.0 - (std::f64::consts::PI * t).cos());
            (1.0 - w, w)
        }
        CrossfadeCurveKind::FastAttackSlowRelease => {
            let g_in = t.powf(1.0 / curvature);
            let g_out = (1.0 - t).powf(curvature);
            (g_out, g_in)
        }
        CrossfadeCurveKind::SlowAttackFastRelease => {
            let g_in = t.powf(curvature);
            let g_out = (1.0 - t).powf(1.0 / curvature);
            (g_out, g_in)
        }
        CrossfadeCurveKind::CustomPowerLaw => {
            let u = t.powf(curvature);
            let v = (1.0 - t).powf(curvature);
            let denom = (u + v).max(POWER_EPSILON);
            let p_in = u / denom;
            let p_out = v / denom;
            (p_out.max(0.0).sqrt(), p_in.max(0.0).sqrt())
        }
    }
}

pub fn evaluate_gain_pair(
    config: &CrossfadeCurveConfig,
    t: f64,
) -> Result<GainPair, CrossfadeSpecError> {
    config.validate()?;
    if !t.is_finite() {
        return Err(CrossfadeSpecError::NonFiniteValue("归一化进度"));
    }
    if !(0.0..=1.0).contains(&t) {
        return Err(CrossfadeSpecError::InvalidProgress(t));
    }
    let (base_out, base_in) = raw_curve_gains(config.curve_kind, t, config.curvature);
    let comp_out = db_to_linear(config.fade_out_compensation_db)?;
    let comp_in = db_to_linear(config.fade_in_compensation_db)?;
    let fade_out = normalize_signed_zero((base_out * comp_out).max(0.0));
    let fade_in = normalize_signed_zero((base_in * comp_in).max(0.0));
    let linear_sum = normalize_signed_zero(fade_out + fade_in);
    let power_sum = normalize_signed_zero(fade_out * fade_out + fade_in * fade_in);
    let power_db = if power_sum <= POWER_EPSILON {
        -180.0
    } else {
        normalize_signed_zero(10.0 * power_sum.log10())
    };
    Ok(GainPair {
        progress: normalize_signed_zero(t),
        fade_out,
        fade_in,
        linear_sum,
        power_sum,
        power_db,
    })
}

pub fn sample_curve_lut(
    config: &CrossfadeCurveConfig,
    point_count: usize,
) -> Result<Vec<GainPair>, CrossfadeSpecError> {
    config.validate()?;
    if !(2..=MAX_LUT_POINTS).contains(&point_count) {
        return Err(CrossfadeSpecError::InvalidLutPointCount(point_count));
    }
    let mut table = Vec::with_capacity(point_count);
    let denom = (point_count - 1) as f64;
    for idx in 0..point_count {
        let t = (idx as f64) / denom;
        table.push(evaluate_gain_pair(config, t)?);
    }
    Ok(table)
}

pub fn audit_curve_energy(
    config: &CrossfadeCurveConfig,
    sample_count: usize,
) -> Result<CurveAuditReport, CrossfadeSpecError> {
    config.validate()?;
    if !(MIN_AUDIT_SAMPLES..=MAX_LUT_POINTS).contains(&sample_count) {
        return Err(CrossfadeSpecError::InvalidAuditSampleCount(sample_count));
    }
    let lut = sample_curve_lut(config, sample_count)?;
    let mut min_power = f64::INFINITY;
    let mut max_power = f64::NEG_INFINITY;
    let mut sum_power = 0.0;
    let mut max_dev_db = 0.0_f64;
    let mut min_lin = f64::INFINITY;
    let mut max_lin = f64::NEG_INFINITY;
    let mut fade_out_monotonic = true;
    let mut fade_in_monotonic = true;
    let mut prev_out = f64::INFINITY;
    let mut prev_in = f64::NEG_INFINITY;
    let mut hash = FNV_OFFSET_BASIS;
    hash = hash_u8(hash, config.curve_kind.code());
    hash = hash_f64(hash, config.curvature);

    for pair in &lut {
        if pair.power_sum < min_power {
            min_power = pair.power_sum;
        }
        if pair.power_sum > max_power {
            max_power = pair.power_sum;
        }
        sum_power += pair.power_sum;
        let dev_db = pair.power_db.abs();
        if dev_db > max_dev_db {
            max_dev_db = dev_db;
        }
        if pair.linear_sum < min_lin {
            min_lin = pair.linear_sum;
        }
        if pair.linear_sum > max_lin {
            max_lin = pair.linear_sum;
        }
        if pair.fade_out > prev_out + 1e-12 {
            fade_out_monotonic = false;
        }
        if pair.fade_in + 1e-12 < prev_in {
            fade_in_monotonic = false;
        }
        prev_out = pair.fade_out;
        prev_in = pair.fade_in;
        hash = hash_f64(hash, pair.fade_out);
        hash = hash_f64(hash, pair.fade_in);
    }

    let mean_power = sum_power / (sample_count as f64);
    let satisfies_equal_power = max_dev_db <= EQUAL_POWER_TOLERANCE_DB;
    let satisfies_equal_gain = (max_lin - 1.0).abs() <= 1e-6 && (min_lin - 1.0).abs() <= 1e-6;
    Ok(CurveAuditReport {
        curve_kind: config.curve_kind,
        sample_count,
        min_power_sum: normalize_signed_zero(min_power),
        max_power_sum: normalize_signed_zero(max_power),
        mean_power_sum: normalize_signed_zero(mean_power),
        max_power_deviation_db: normalize_signed_zero(max_dev_db),
        min_linear_sum: normalize_signed_zero(min_lin),
        max_linear_sum: normalize_signed_zero(max_lin),
        satisfies_equal_power,
        satisfies_equal_gain,
        fade_out_monotonic,
        fade_in_monotonic,
        digest_fnv1a64: hash,
    })
}

pub fn resolve_overlap_boundary(
    left: &ClipBoundary,
    right: &ClipBoundary,
    requested_overlap_samples: u64,
    config: &CrossfadeCurveConfig,
) -> Result<OverlapBoundarySpec, CrossfadeSpecError> {
    config.validate()?;
    left.validate()?;
    right.validate()?;
    if requested_overlap_samples == 0 {
        return Err(CrossfadeSpecError::InvalidRequestedOverlap(0));
    }
    if requested_overlap_samples > MAX_CROSSFADE_SAMPLES {
        return Err(CrossfadeSpecError::RequestedOverlapTooLarge {
            requested: requested_overlap_samples,
            limit: MAX_CROSSFADE_SAMPLES,
        });
    }

    let natural_overlap = left
        .timeline_end_sample
        .saturating_sub(right.timeline_start_sample);
    let seam = if natural_overlap > 0 {
        right
            .timeline_start_sample
            .saturating_add(natural_overlap / 2)
    } else {
        left.timeline_end_sample
    };

    let (desired_start, desired_end) = if requested_overlap_samples <= natural_overlap {
        let ratio = config.left_ratio();
        let left_part = ((requested_overlap_samples as f64) * ratio).round() as u64;
        let clamped_left = left_part.min(requested_overlap_samples);
        let s = seam
            .checked_sub(clamped_left)
            .ok_or(CrossfadeSpecError::TimelineUnderflow)?;
        let e = s.saturating_add(requested_overlap_samples);
        (s, e)
    } else {
        let ratio = config.left_ratio();
        let left_part = ((requested_overlap_samples as f64) * ratio).round() as u64;
        let clamped_left = left_part.min(requested_overlap_samples);
        let right_part = requested_overlap_samples.saturating_sub(clamped_left);
        let s = seam
            .checked_sub(clamped_left)
            .ok_or(CrossfadeSpecError::TimelineUnderflow)?;
        let e = seam.saturating_add(right_part);
        (s, e)
    };

    let req_left_ext = right.timeline_start_sample.saturating_sub(desired_start);
    let req_right_ext = desired_end.saturating_sub(left.timeline_end_sample);

    let mut final_start = desired_start;
    let mut final_end = desired_end;
    let mut was_clamped = false;

    if req_left_ext > right.head_handle_samples {
        if !config.clamp_handles {
            return Err(CrossfadeSpecError::InsufficientHeadHandle {
                clip_id: right.clip_id,
                required: req_left_ext,
                available: right.head_handle_samples,
            });
        }
        final_start = right
            .timeline_start_sample
            .saturating_sub(right.head_handle_samples);
        was_clamped = true;
    }

    if req_right_ext > left.tail_handle_samples {
        if !config.clamp_handles {
            return Err(CrossfadeSpecError::InsufficientTailHandle {
                clip_id: left.clip_id,
                required: req_right_ext,
                available: left.tail_handle_samples,
            });
        }
        final_end = left
            .timeline_end_sample
            .saturating_add(left.tail_handle_samples);
        was_clamped = true;
    }

    if final_start < left.timeline_start_sample {
        if !config.clamp_handles {
            return Err(CrossfadeSpecError::BoundaryExceedsClipBody {
                clip_id: left.clip_id,
                boundary: final_start,
            });
        }
        final_start = left.timeline_start_sample;
        was_clamped = true;
    }

    if final_end > right.timeline_end_sample {
        if !config.clamp_handles {
            return Err(CrossfadeSpecError::BoundaryExceedsClipBody {
                clip_id: right.clip_id,
                boundary: final_end,
            });
        }
        final_end = right.timeline_end_sample;
        was_clamped = true;
    }

    if final_end <= final_start {
        return Err(CrossfadeSpecError::ZeroLengthResolvedOverlap);
    }

    let length_samples = final_end.saturating_sub(final_start);
    let actual_left_ext = right.timeline_start_sample.saturating_sub(final_start);
    let actual_right_ext = final_end.saturating_sub(left.timeline_end_sample);
    let duration_ms = samples_to_ms(length_samples, config.sample_rate_hz)?;

    Ok(OverlapBoundarySpec {
        left_clip_id: left.clip_id,
        right_clip_id: right.clip_id,
        seam_sample: seam,
        start_sample: final_start,
        end_sample: final_end,
        length_samples,
        left_extension_samples: actual_left_ext,
        right_extension_samples: actual_right_ext,
        natural_overlap_samples: natural_overlap,
        was_clamped,
        duration_ms,
    })
}

pub fn render_crossfade_buffers(
    entry: &CrossfadeEntry,
    fade_out_samples: &[f64],
    fade_in_samples: &[f64],
    output: &mut [f64],
) -> Result<RenderStats, CrossfadeSpecError> {
    entry.config.validate()?;
    if fade_out_samples.len() != fade_in_samples.len() || fade_out_samples.len() != output.len() {
        return Err(CrossfadeSpecError::BufferLengthMismatch {
            fade_out_len: fade_out_samples.len(),
            fade_in_len: fade_in_samples.len(),
            out_len: output.len(),
        });
    }
    let expected = entry.boundary.length_samples as usize;
    if output.len() != expected {
        return Err(CrossfadeSpecError::CrossfadeLengthMismatch {
            expected,
            actual: output.len(),
        });
    }

    let len = output.len();
    let mut peak_abs = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut hash = FNV_OFFSET_BASIS;
    hash = hash_u64(hash, entry.crossfade_id);

    for (idx, dst) in output.iter_mut().enumerate() {
        let s_out = fade_out_samples[idx];
        let s_in = fade_in_samples[idx];
        if !s_out.is_finite() {
            return Err(CrossfadeSpecError::NonFiniteValue("淡出采样"));
        }
        if !s_in.is_finite() {
            return Err(CrossfadeSpecError::NonFiniteValue("淡入采样"));
        }
        let t = if len <= 1 {
            0.5
        } else {
            (idx as f64) / ((len - 1) as f64)
        };
        let pair = evaluate_gain_pair(&entry.config, t)?;
        let mixed = normalize_signed_zero(s_out * pair.fade_out + s_in * pair.fade_in);
        *dst = mixed;
        let abs_v = mixed.abs();
        if abs_v > peak_abs {
            peak_abs = abs_v;
        }
        sum_sq += mixed * mixed;
        hash = hash_f64(hash, mixed);
    }

    let rms = if len == 0 {
        0.0
    } else {
        normalize_signed_zero((sum_sq / (len as f64)).sqrt())
    };
    Ok(RenderStats {
        frames_rendered: len,
        peak_abs: normalize_signed_zero(peak_abs),
        rms,
        digest_fnv1a64: hash,
    })
}

#[derive(Debug, Clone, Default)]
pub struct TimelineCrossfadePlanner {
    entries: BTreeMap<u64, CrossfadeEntry>,
    active_ids: BTreeSet<u64>,
}

impl TimelineCrossfadePlanner {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
            active_ids: BTreeSet::new(),
        }
    }

    pub fn insert_entry(&mut self, entry: CrossfadeEntry) -> Result<(), CrossfadeSpecError> {
        entry.config.validate()?;
        if entry.boundary.length_samples == 0
            || entry.boundary.end_sample <= entry.boundary.start_sample
        {
            return Err(CrossfadeSpecError::ZeroLengthResolvedOverlap);
        }
        if self.active_ids.contains(&entry.crossfade_id) {
            return Err(CrossfadeSpecError::DuplicateCrossfadeId(entry.crossfade_id));
        }
        self.active_ids.insert(entry.crossfade_id);
        self.entries.insert(entry.crossfade_id, entry);
        Ok(())
    }

    pub fn remove_entry(
        &mut self,
        crossfade_id: u64,
    ) -> Result<CrossfadeEntry, CrossfadeSpecError> {
        if !self.active_ids.remove(&crossfade_id) {
            return Err(CrossfadeSpecError::CrossfadeNotFound(crossfade_id));
        }
        self.entries
            .remove(&crossfade_id)
            .ok_or(CrossfadeSpecError::CrossfadeNotFound(crossfade_id))
    }

    pub fn get_entry(&self, crossfade_id: u64) -> Option<&CrossfadeEntry> {
        self.entries.get(&crossfade_id)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries_ordered(&self) -> Vec<CrossfadeEntry> {
        let mut list: Vec<CrossfadeEntry> = self.entries.values().copied().collect();
        list.sort_by_key(|e| {
            (
                e.boundary.start_sample,
                e.boundary.end_sample,
                e.crossfade_id,
            )
        });
        list
    }

    pub fn detect_conflicts(&self) -> Vec<OverlapConflict> {
        let ordered = self.entries_ordered();
        let mut conflicts = Vec::new();
        for pair in ordered.windows(2) {
            let first = pair[0];
            let second = pair[1];
            if first.boundary.end_sample > second.boundary.start_sample {
                let overlap = first
                    .boundary
                    .end_sample
                    .saturating_sub(second.boundary.start_sample);
                conflicts.push(OverlapConflict {
                    first_crossfade_id: first.crossfade_id,
                    second_crossfade_id: second.crossfade_id,
                    overlap_samples: overlap,
                });
            }
        }
        conflicts
    }

    pub fn validate_non_overlapping(&self) -> Result<(), CrossfadeSpecError> {
        if self.entries.is_empty() {
            return Err(CrossfadeSpecError::EmptyPlan);
        }
        if let Some(conflict) = self.detect_conflicts().first() {
            return Err(CrossfadeSpecError::OverlappingCrossfades {
                first_id: conflict.first_crossfade_id,
                second_id: conflict.second_crossfade_id,
            });
        }
        Ok(())
    }

    pub fn total_crossfade_samples(&self) -> u64 {
        self.entries.values().fold(0_u64, |acc, e| {
            acc.saturating_add(e.boundary.length_samples)
        })
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for entry in self.entries_ordered() {
            hash = hash_u64(hash, entry.crossfade_id);
            hash = hash_u64(hash, entry.boundary.start_sample);
            hash = hash_u64(hash, entry.boundary.end_sample);
            hash = hash_u8(hash, entry.config.curve_kind.code());
            hash = hash_u8(hash, entry.config.alignment.code());
            hash = hash_f64(hash, entry.config.curvature);
        }
        hash
    }
}

fn hash_u8(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV_PRIME)
}

fn hash_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash = hash_u8(hash, b);
    }
    hash
}

fn hash_f64(hash: u64, value: f64) -> u64 {
    hash_u64(hash, normalize_signed_zero(value).to_bits())
}

#[cfg(test)]
mod tests;
