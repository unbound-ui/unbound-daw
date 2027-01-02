use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

fn fnv1a_offset_basis() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn fnv1a_prime() -> u64 {
    0x0100_0000_01b3
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    let prime = fnv1a_prime();
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(prime);
    }
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_u32(hash: &mut u64, value: u32) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_bytes(hash, &normalized.to_bits().to_le_bytes());
}

fn fnv1a_update_str(hash: &mut u64, text: &str) {
    fnv1a_update_u64(hash, text.len() as u64);
    fnv1a_update_bytes(hash, text.as_bytes());
}

#[derive(Clone, Debug, PartialEq)]
pub enum TempoRampError {
    InvalidPolicy {
        detail: String,
    },
    InvalidBeatValue {
        value: f64,
    },
    InvalidTimeValue {
        value: f64,
    },
    InvalidBpmValue {
        value: f64,
        min_bpm: f64,
        max_bpm: f64,
    },
    InvalidSegmentRange {
        start_beat: f64,
        end_beat: f64,
    },
    InvalidShapeParameter {
        shape: String,
        detail: String,
    },
    RampRatioExceeded {
        segment_index: usize,
        ratio: f64,
        max_ratio: f64,
    },
    EmptyTempoMap,
    DiscontinuousSegments {
        index: usize,
        prev_end: f64,
        next_start: f64,
    },
    OverlappingSegments {
        index: usize,
        prev_end: f64,
        next_start: f64,
    },
    TempoStepDiscontinuity {
        index: usize,
        prev_end_bpm: f64,
        next_start_bpm: f64,
    },
    OutOfRangeBeat {
        beat: f64,
        min_beat: f64,
        max_beat: f64,
    },
    OutOfRangeTime {
        seconds: f64,
        min_seconds: f64,
        max_seconds: f64,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidSampleCount {
        count: usize,
    },
    ConvergenceFailed {
        target_seconds: f64,
        residual_seconds: f64,
        iterations: usize,
    },
    NumericOverflow {
        context: String,
    },
    FingerprintMismatch {
        reference: u64,
        actual: u64,
    },
    DuplicateSegmentId {
        segment_id: u64,
    },
}

impl TempoRampError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPolicy { detail } => format!("变速策略参数无效：{detail}"),
            Self::InvalidBeatValue { value } => {
                format!("拍位置数值无效（非有限值或非法）：{value}")
            }
            Self::InvalidTimeValue { value } => format!("时间秒数无效（非有限值或为负）：{value}"),
            Self::InvalidBpmValue {
                value,
                min_bpm,
                max_bpm,
            } => {
                format!("速度 BPM 数值 {value} 超出允许范围 [{min_bpm}, {max_bpm}]")
            }
            Self::InvalidSegmentRange {
                start_beat,
                end_beat,
            } => {
                format!("变速段拍区间无效：起始拍 {start_beat} 必须严格小于结束拍 {end_beat}")
            }
            Self::InvalidShapeParameter { shape, detail } => {
                format!("曲线形状 {shape} 的参数无效：{detail}")
            }
            Self::RampRatioExceeded {
                segment_index,
                ratio,
                max_ratio,
            } => {
                format!("第 {segment_index} 段变速倍率 {ratio:.4} 超过策略上限 {max_ratio:.4}")
            }
            Self::EmptyTempoMap => "速度图不能为空，至少需要包含一个变速段".to_string(),
            Self::DiscontinuousSegments {
                index,
                prev_end,
                next_start,
            } => {
                format!("第 {index} 段拍位置不连续：上段结束于 {prev_end}，本段起始于 {next_start}")
            }
            Self::OverlappingSegments {
                index,
                prev_end,
                next_start,
            } => {
                format!(
                    "第 {index} 段与前段存在拍区间重叠：上段结束于 {prev_end}，本段起始于 {next_start}"
                )
            }
            Self::TempoStepDiscontinuity {
                index,
                prev_end_bpm,
                next_start_bpm,
            } => {
                format!(
                    "第 {index} 段存在速度跳变：前段结束 BPM 为 {prev_end_bpm}，本段起始 BPM 为 {next_start_bpm}"
                )
            }
            Self::OutOfRangeBeat {
                beat,
                min_beat,
                max_beat,
            } => {
                format!("查询拍位置 {beat} 超出速度图范围 [{min_beat}, {max_beat}]")
            }
            Self::OutOfRangeTime {
                seconds,
                min_seconds,
                max_seconds,
            } => {
                format!("查询时间 {seconds} 秒超出速度图范围 [{min_seconds}, {max_seconds}] 秒")
            }
            Self::InvalidPpq { ppq } => format!("无效的每四分音符刻度数 PPQ：{ppq}"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!("无效的采样率（Hz）：{sample_rate_hz}")
            }
            Self::InvalidSampleCount { count } => format!("采样点数量无效：{count}"),
            Self::ConvergenceFailed {
                target_seconds,
                residual_seconds,
                iterations,
            } => {
                format!(
                    "反演目标时间 {target_seconds} 秒在 {iterations} 次迭代后未收敛，残差 {residual_seconds} 秒"
                )
            }
            Self::NumericOverflow { context } => format!("数值计算溢出：{context}"),
            Self::FingerprintMismatch { reference, actual } => {
                format!("速度图确定性指纹校验失败：期望 {reference:#018x}，实际 {actual:#018x}")
            }
            Self::DuplicateSegmentId { segment_id } => {
                format!("检测到重复的变速段标识：{segment_id}")
            }
        }
    }
}

impl fmt::Display for TempoRampError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message_zh())
    }
}

impl std::error::Error for TempoRampError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleRoundingMode {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContinuityMode {
    AllowTempoSteps,
    RequireContinuousBpm,
    RequireContinuousAndZeroBeatGap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum IntegrationMethod {
    ClosedFormStep,
    ClosedFormLinearBpm,
    ClosedFormLinearPeriod,
    ClosedFormExponential,
    TaylorNearConstant,
    CompositeGauss8,
}

impl IntegrationMethod {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClosedFormStep => "阶跃解析解",
            Self::ClosedFormLinearBpm => "线性BPM解析解",
            Self::ClosedFormLinearPeriod => "线性拍周期解析解",
            Self::ClosedFormExponential => "指数BPM解析解",
            Self::TaylorNearConstant => "近恒速泰勒展开",
            Self::CompositeGauss8 => "复合八点高斯积分",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TempoRampShape {
    Step,
    LinearBpm,
    LinearPeriod,
    ExponentialBpm,
    LogarithmicBpm { curvature: f64 },
    PowerEase { exponent: f64 },
    SmoothStep,
    SCurve,
    CubicBezier { x1: f64, y1: f64, x2: f64, y2: f64 },
}

impl TempoRampShape {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Step => "step",
            Self::LinearBpm => "linear_bpm",
            Self::LinearPeriod => "linear_period",
            Self::ExponentialBpm => "exponential_bpm",
            Self::LogarithmicBpm { .. } => "logarithmic_bpm",
            Self::PowerEase { .. } => "power_ease",
            Self::SmoothStep => "smooth_step",
            Self::SCurve => "s_curve",
            Self::CubicBezier { .. } => "cubic_bezier",
        }
    }

    pub fn validate(self) -> Result<(), TempoRampError> {
        match self {
            Self::Step
            | Self::LinearBpm
            | Self::LinearPeriod
            | Self::ExponentialBpm
            | Self::SmoothStep
            | Self::SCurve => Ok(()),
            Self::LogarithmicBpm { curvature } => {
                if !curvature.is_finite() || curvature <= 0.0 || curvature > 1000.0 {
                    return Err(TempoRampError::InvalidShapeParameter {
                        shape: self.tag().to_string(),
                        detail: format!("曲率参数必须位于 (0, 1000]，当前为 {curvature}"),
                    });
                }
                Ok(())
            }
            Self::PowerEase { exponent } => {
                if !exponent.is_finite() || !(0.25..=8.0).contains(&exponent) {
                    return Err(TempoRampError::InvalidShapeParameter {
                        shape: self.tag().to_string(),
                        detail: format!("幂指数必须位于 [0.25, 8.0]，当前为 {exponent}"),
                    });
                }
                Ok(())
            }
            Self::CubicBezier { x1, y1, x2, y2 } => {
                for (name, val) in [("x1", x1), ("y1", y1), ("x2", x2), ("y2", y2)] {
                    if !val.is_finite() || !(0.0..=1.0).contains(&val) {
                        return Err(TempoRampError::InvalidShapeParameter {
                            shape: self.tag().to_string(),
                            detail: format!("控制点 {name} 必须位于 [0, 1]，当前为 {val}"),
                        });
                    }
                }
                Ok(())
            }
        }
    }

    pub fn hash_into(self, hash: &mut u64) {
        fnv1a_update_str(hash, self.tag());
        match self {
            Self::Step
            | Self::LinearBpm
            | Self::LinearPeriod
            | Self::ExponentialBpm
            | Self::SmoothStep
            | Self::SCurve => {}
            Self::LogarithmicBpm { curvature } => fnv1a_update_f64(hash, curvature),
            Self::PowerEase { exponent } => fnv1a_update_f64(hash, exponent),
            Self::CubicBezier { x1, y1, x2, y2 } => {
                fnv1a_update_f64(hash, x1);
                fnv1a_update_f64(hash, y1);
                fnv1a_update_f64(hash, x2);
                fnv1a_update_f64(hash, y2);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoMapPolicy {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub max_ramp_ratio: f64,
    pub beat_epsilon: f64,
    pub bpm_step_epsilon: f64,
    pub near_constant_rel_eps: f64,
    pub quadrature_subdivisions: usize,
    pub invert_tolerance_seconds: f64,
    pub max_invert_iterations: usize,
    pub continuity_mode: ContinuityMode,
    pub default_ppq: u32,
    pub sample_rate_hz: u32,
    pub slope_warning_bpm_per_beat: f64,
}

impl TempoMapPolicy {
    pub fn validate(&self) -> Result<(), TempoRampError> {
        if !self.min_bpm.is_finite() || self.min_bpm <= 0.0 {
            return Err(TempoRampError::InvalidPolicy {
                detail: format!("最小 BPM 必须为有限正数，当前为 {}", self.min_bpm),
            });
        }
        if !self.max_bpm.is_finite() || self.max_bpm <= self.min_bpm || self.max_bpm > 10000.0 {
            return Err(TempoRampError::InvalidPolicy {
                detail: format!(
                    "最大 BPM 必须位于 ({}, 10000]，当前为 {}",
                    self.min_bpm, self.max_bpm
                ),
            });
        }
        if !self.max_ramp_ratio.is_finite()
            || self.max_ramp_ratio < 1.0
            || self.max_ramp_ratio > 200.0
        {
            return Err(TempoRampError::InvalidPolicy {
                detail: format!(
                    "单段最大变速倍率必须位于 [1, 200]，当前为 {}",
                    self.max_ramp_ratio
                ),
            });
        }
        if !self.beat_epsilon.is_finite() || self.beat_epsilon <= 0.0 || self.beat_epsilon > 1.0e-3
        {
            return Err(TempoRampError::InvalidPolicy {
                detail: format!(
                    "拍连续性容差必须位于 (0, 1e-3]，当前为 {}",
                    self.beat_epsilon
                ),
            });
        }
        if !self.bpm_step_epsilon.is_finite()
            || self.bpm_step_epsilon <= 0.0
            || self.bpm_step_epsilon > 1.0
        {
            return Err(TempoRampError::InvalidPolicy {
                detail: format!(
                    "速度连续性容差必须位于 (0, 1]，当前为 {}",
                    self.bpm_step_epsilon
                ),
            });
        }
        if !self.near_constant_rel_eps.is_finite()
            || self.near_constant_rel_eps <= 0.0
            || self.near_constant_rel_eps > 1.0e-2
        {
            return Err(TempoRampError::InvalidPolicy {
                detail: format!(
                    "近恒速泰勒阈值必须位于 (0, 1e-2]，当前为 {}",
                    self.near_constant_rel_eps
                ),
            });
        }
        if self.quadrature_subdivisions == 0 || self.quadrature_subdivisions > 256 {
            return Err(TempoRampError::InvalidPolicy {
                detail: format!(
                    "高斯积分分段数必须位于 [1, 256]，当前为 {}",
                    self.quadrature_subdivisions
                ),
            });
        }
        if !self.invert_tolerance_seconds.is_finite()
            || self.invert_tolerance_seconds <= 0.0
            || self.invert_tolerance_seconds > 1.0e-4
        {
            return Err(TempoRampError::InvalidPolicy {
                detail: format!(
                    "反演收敛容差必须位于 (0, 1e-4]，当前为 {}",
                    self.invert_tolerance_seconds
                ),
            });
        }
        if self.max_invert_iterations < 8 || self.max_invert_iterations > 256 {
            return Err(TempoRampError::InvalidPolicy {
                detail: format!(
                    "反演最大迭代次数必须位于 [8, 256]，当前为 {}",
                    self.max_invert_iterations
                ),
            });
        }
        if self.default_ppq == 0 || self.default_ppq > 1_000_000 {
            return Err(TempoRampError::InvalidPpq {
                ppq: self.default_ppq,
            });
        }
        if self.sample_rate_hz == 0 || self.sample_rate_hz > 1_536_000 {
            return Err(TempoRampError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.slope_warning_bpm_per_beat.is_finite() || self.slope_warning_bpm_per_beat <= 0.0 {
            return Err(TempoRampError::InvalidPolicy {
                detail: format!(
                    "斜率告警阈值必须为有限正数，当前为 {}",
                    self.slope_warning_bpm_per_beat
                ),
            });
        }
        Ok(())
    }

    pub fn hash_into(&self, hash: &mut u64) {
        fnv1a_update_f64(hash, self.min_bpm);
        fnv1a_update_f64(hash, self.max_bpm);
        fnv1a_update_f64(hash, self.max_ramp_ratio);
        fnv1a_update_f64(hash, self.beat_epsilon);
        fnv1a_update_f64(hash, self.bpm_step_epsilon);
        fnv1a_update_f64(hash, self.near_constant_rel_eps);
        fnv1a_update_u64(hash, self.quadrature_subdivisions as u64);
        fnv1a_update_f64(hash, self.invert_tolerance_seconds);
        fnv1a_update_u64(hash, self.max_invert_iterations as u64);
        let mode_code = match self.continuity_mode {
            ContinuityMode::AllowTempoSteps => 0u32,
            ContinuityMode::RequireContinuousBpm => 1u32,
            ContinuityMode::RequireContinuousAndZeroBeatGap => 2u32,
        };
        fnv1a_update_u32(hash, mode_code);
        fnv1a_update_u32(hash, self.default_ppq);
        fnv1a_update_u32(hash, self.sample_rate_hz);
        fnv1a_update_f64(hash, self.slope_warning_bpm_per_beat);
    }
}

pub fn studio_default_policy() -> TempoMapPolicy {
    TempoMapPolicy {
        min_bpm: 20.0,
        max_bpm: 400.0,
        max_ramp_ratio: 10.0,
        beat_epsilon: 1.0e-9,
        bpm_step_epsilon: 1.0e-6,
        near_constant_rel_eps: 1.0e-6,
        quadrature_subdivisions: 8,
        invert_tolerance_seconds: 1.0e-12,
        max_invert_iterations: 64,
        continuity_mode: ContinuityMode::AllowTempoSteps,
        default_ppq: 960,
        sample_rate_hz: 48_000,
        slope_warning_bpm_per_beat: 24.0,
    }
}

pub fn film_score_precision_policy() -> TempoMapPolicy {
    TempoMapPolicy {
        min_bpm: 10.0,
        max_bpm: 600.0,
        max_ramp_ratio: 20.0,
        beat_epsilon: 1.0e-10,
        bpm_step_epsilon: 1.0e-7,
        near_constant_rel_eps: 1.0e-7,
        quadrature_subdivisions: 16,
        invert_tolerance_seconds: 1.0e-13,
        max_invert_iterations: 96,
        continuity_mode: ContinuityMode::RequireContinuousAndZeroBeatGap,
        default_ppq: 960,
        sample_rate_hz: 48_000,
        slope_warning_bpm_per_beat: 16.0,
    }
}

pub fn live_electronic_policy() -> TempoMapPolicy {
    TempoMapPolicy {
        min_bpm: 40.0,
        max_bpm: 300.0,
        max_ramp_ratio: 4.0,
        beat_epsilon: 1.0e-8,
        bpm_step_epsilon: 1.0e-5,
        near_constant_rel_eps: 1.0e-6,
        quadrature_subdivisions: 8,
        invert_tolerance_seconds: 1.0e-11,
        max_invert_iterations: 64,
        continuity_mode: ContinuityMode::AllowTempoSteps,
        default_ppq: 960,
        sample_rate_hz: 44_100,
        slope_warning_bpm_per_beat: 32.0,
    }
}

pub fn archival_strict_policy() -> TempoMapPolicy {
    TempoMapPolicy {
        min_bpm: 30.0,
        max_bpm: 240.0,
        max_ramp_ratio: 3.0,
        beat_epsilon: 1.0e-10,
        bpm_step_epsilon: 1.0e-8,
        near_constant_rel_eps: 1.0e-7,
        quadrature_subdivisions: 24,
        invert_tolerance_seconds: 1.0e-13,
        max_invert_iterations: 128,
        continuity_mode: ContinuityMode::RequireContinuousAndZeroBeatGap,
        default_ppq: 960,
        sample_rate_hz: 96_000,
        slope_warning_bpm_per_beat: 12.0,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoSegment {
    pub segment_id: u64,
    pub start_beat: f64,
    pub end_beat: f64,
    pub start_bpm: f64,
    pub end_bpm: f64,
    pub shape: TempoRampShape,
    pub label: String,
}

impl TempoSegment {
    pub fn new(
        segment_id: u64,
        start_beat: f64,
        end_beat: f64,
        start_bpm: f64,
        end_bpm: f64,
        shape: TempoRampShape,
        label: String,
    ) -> Self {
        Self {
            segment_id,
            start_beat,
            end_beat,
            start_bpm,
            end_bpm,
            shape,
            label,
        }
    }

    pub fn beat_span(&self) -> f64 {
        self.end_beat - self.start_beat
    }

    pub fn effective_end_bpm(&self) -> f64 {
        match self.shape {
            TempoRampShape::Step => self.start_bpm,
            _ => self.end_bpm,
        }
    }

    pub fn validate(&self, index: usize, policy: &TempoMapPolicy) -> Result<(), TempoRampError> {
        if !self.start_beat.is_finite() || self.start_beat < 0.0 {
            return Err(TempoRampError::InvalidBeatValue {
                value: self.start_beat,
            });
        }
        if !self.end_beat.is_finite() || self.end_beat <= self.start_beat {
            return Err(TempoRampError::InvalidSegmentRange {
                start_beat: self.start_beat,
                end_beat: self.end_beat,
            });
        }
        if !self.start_bpm.is_finite()
            || self.start_bpm < policy.min_bpm
            || self.start_bpm > policy.max_bpm
        {
            return Err(TempoRampError::InvalidBpmValue {
                value: self.start_bpm,
                min_bpm: policy.min_bpm,
                max_bpm: policy.max_bpm,
            });
        }
        let eff_end = self.effective_end_bpm();
        if !eff_end.is_finite() || eff_end < policy.min_bpm || eff_end > policy.max_bpm {
            return Err(TempoRampError::InvalidBpmValue {
                value: eff_end,
                min_bpm: policy.min_bpm,
                max_bpm: policy.max_bpm,
            });
        }
        self.shape.validate()?;
        let ratio = if eff_end >= self.start_bpm {
            eff_end / self.start_bpm
        } else {
            self.start_bpm / eff_end
        };
        if ratio > policy.max_ramp_ratio {
            return Err(TempoRampError::RampRatioExceeded {
                segment_index: index,
                ratio,
                max_ratio: policy.max_ramp_ratio,
            });
        }
        Ok(())
    }

    pub fn hash_into(&self, hash: &mut u64) {
        fnv1a_update_u64(hash, self.segment_id);
        fnv1a_update_f64(hash, self.start_beat);
        fnv1a_update_f64(hash, self.end_beat);
        fnv1a_update_f64(hash, self.start_bpm);
        fnv1a_update_f64(hash, self.end_bpm);
        self.shape.hash_into(hash);
        fnv1a_update_str(hash, &self.label);
    }
}

fn cubic_bezier_coord(p1: f64, p2: f64, t: f64) -> f64 {
    let omt = 1.0 - t;
    3.0 * omt * omt * t * p1 + 3.0 * omt * t * t * p2 + t * t * t
}

fn cubic_bezier_deriv(p1: f64, p2: f64, t: f64) -> f64 {
    let omt = 1.0 - t;
    3.0 * omt * omt * p1 + 6.0 * omt * t * (p2 - p1) + 3.0 * t * t * (1.0 - p2)
}

fn solve_cubic_bezier_y(x1: f64, y1: f64, x2: f64, y2: f64, target_x: f64) -> f64 {
    if target_x <= 0.0 {
        return 0.0;
    }
    if target_x >= 1.0 {
        return 1.0;
    }
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let mut t = target_x;
    for _ in 0..48 {
        let x = cubic_bezier_coord(x1, x2, t);
        let err = x - target_x;
        if err.abs() <= 1.0e-13 {
            break;
        }
        if err < 0.0 {
            lo = t;
        } else {
            hi = t;
        }
        let dx = cubic_bezier_deriv(x1, x2, t);
        if dx.abs() > 1.0e-10 {
            let next = t - err / dx;
            if next > lo && next < hi {
                t = next;
            } else {
                t = 0.5 * (lo + hi);
            }
        } else {
            t = 0.5 * (lo + hi);
        }
    }
    cubic_bezier_coord(y1, y2, t)
}

pub fn eval_segment_bpm_at_normalized(segment: &TempoSegment, s: f64) -> f64 {
    let u = s.clamp(0.0, 1.0);
    let b0 = segment.start_bpm;
    let b1 = segment.effective_end_bpm();
    match segment.shape {
        TempoRampShape::Step => b0,
        TempoRampShape::LinearBpm => b0 + (b1 - b0) * u,
        TempoRampShape::LinearPeriod => {
            let p0 = 60.0 / b0;
            let p1 = 60.0 / b1;
            let p = p0 + (p1 - p0) * u;
            60.0 / p
        }
        TempoRampShape::ExponentialBpm => b0 * (b1 / b0).powf(u),
        TempoRampShape::LogarithmicBpm { curvature } => {
            let denom = curvature.ln_1p();
            let weight = if denom > 0.0 {
                (curvature * u).ln_1p() / denom
            } else {
                u
            };
            b0 + (b1 - b0) * weight
        }
        TempoRampShape::PowerEase { exponent } => b0 + (b1 - b0) * u.powf(exponent),
        TempoRampShape::SmoothStep => {
            let weight = u * u * (3.0 - 2.0 * u);
            b0 + (b1 - b0) * weight
        }
        TempoRampShape::SCurve => {
            let weight = u * u * u * (u * (u * 6.0 - 15.0) + 10.0);
            b0 + (b1 - b0) * weight
        }
        TempoRampShape::CubicBezier { x1, y1, x2, y2 } => {
            let weight = solve_cubic_bezier_y(x1, y1, x2, y2, u);
            b0 + (b1 - b0) * weight
        }
    }
}

fn gauss8_nodes() -> [f64; 8] {
    [
        -0.960_289_856_497_536_3,
        -0.796_666_477_413_626_7,
        -0.525_532_409_916_329,
        -0.183_434_642_495_649_8,
        0.183_434_642_495_649_8,
        0.525_532_409_916_329,
        0.796_666_477_413_626_7,
        0.960_289_856_497_536_3,
    ]
}

fn gauss8_weights() -> [f64; 8] {
    [
        0.101_228_536_290_376_26,
        0.222_381_034_453_374_48,
        0.313_706_645_877_887_3,
        0.362_683_783_378_362,
        0.362_683_783_378_362,
        0.313_706_645_877_887_3,
        0.222_381_034_453_374_48,
        0.101_228_536_290_376_26,
    ]
}

fn composite_gauss8_seconds(segment: &TempoSegment, s_end: f64, subdivisions: usize) -> f64 {
    if s_end <= 0.0 {
        return 0.0;
    }
    let nodes = gauss8_nodes();
    let weights = gauss8_weights();
    let span = segment.beat_span();
    let sub = subdivisions.max(1) as f64;
    let h = s_end / sub;
    let half_h = 0.5 * h;
    let mut integral = 0.0;
    for i in 0..subdivisions.max(1) {
        let a = (i as f64) * h;
        let mid = a + half_h;
        let mut local = 0.0;
        for j in 0..8 {
            let s = mid + half_h * nodes[j];
            let bpm = eval_segment_bpm_at_normalized(segment, s);
            local += weights[j] * (60.0 / bpm);
        }
        integral += half_h * local;
    }
    integral * span
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentIntegralValue {
    pub seconds: f64,
    pub method: IntegrationMethod,
    pub error_estimate_seconds: f64,
}

pub fn segment_integral_seconds(
    segment: &TempoSegment,
    s_end: f64,
    policy: &TempoMapPolicy,
) -> Result<SegmentIntegralValue, TempoRampError> {
    if !s_end.is_finite() {
        return Err(TempoRampError::InvalidBeatValue { value: s_end });
    }
    let u = s_end.clamp(0.0, 1.0);
    if u == 0.0 {
        return Ok(SegmentIntegralValue {
            seconds: 0.0,
            method: IntegrationMethod::ClosedFormStep,
            error_estimate_seconds: 0.0,
        });
    }
    let span = segment.beat_span();
    let b0 = segment.start_bpm;
    let b1 = segment.effective_end_bpm();
    let rel = (b1 - b0).abs() / b0;

    let result = match segment.shape {
        TempoRampShape::Step => SegmentIntegralValue {
            seconds: (60.0 / b0) * span * u,
            method: IntegrationMethod::ClosedFormStep,
            error_estimate_seconds: 0.0,
        },
        TempoRampShape::LinearBpm => {
            if rel <= policy.near_constant_rel_eps {
                let r = ((b1 - b0) * u) / b0;
                let factor = 1.0 - r / 2.0 + r * r / 3.0 - r * r * r / 4.0 + r * r * r * r / 5.0;
                SegmentIntegralValue {
                    seconds: (60.0 * span * u / b0) * factor,
                    method: IntegrationMethod::TaylorNearConstant,
                    error_estimate_seconds: (60.0 * span * u / b0) * r.abs().powi(5),
                }
            } else {
                let slope = b1 - b0;
                let b_u = b0 + slope * u;
                let sec = (60.0 * span / slope) * (b_u / b0).ln();
                SegmentIntegralValue {
                    seconds: sec,
                    method: IntegrationMethod::ClosedFormLinearBpm,
                    error_estimate_seconds: sec * 1.0e-15,
                }
            }
        }
        TempoRampShape::LinearPeriod => {
            let p0 = 60.0 / b0;
            let p1 = 60.0 / b1;
            let sec = span * (p0 * u + 0.5 * (p1 - p0) * u * u);
            SegmentIntegralValue {
                seconds: sec,
                method: IntegrationMethod::ClosedFormLinearPeriod,
                error_estimate_seconds: sec * 1.0e-15,
            }
        }
        TempoRampShape::ExponentialBpm => {
            let k = (b1 / b0).ln();
            if k.abs() <= policy.near_constant_rel_eps {
                let ku = k * u;
                let factor = 1.0 - ku / 2.0 + ku * ku / 6.0 - ku * ku * ku / 24.0;
                SegmentIntegralValue {
                    seconds: (60.0 * span * u / b0) * factor,
                    method: IntegrationMethod::TaylorNearConstant,
                    error_estimate_seconds: (60.0 * span * u / b0) * ku.abs().powi(4),
                }
            } else {
                let sec = (60.0 * span / b0) * (1.0 - (-k * u).exp()) / k;
                SegmentIntegralValue {
                    seconds: sec,
                    method: IntegrationMethod::ClosedFormExponential,
                    error_estimate_seconds: sec * 1.0e-15,
                }
            }
        }
        TempoRampShape::LogarithmicBpm { .. }
        | TempoRampShape::PowerEase { .. }
        | TempoRampShape::SmoothStep
        | TempoRampShape::SCurve
        | TempoRampShape::CubicBezier { .. } => {
            let fine = composite_gauss8_seconds(segment, u, policy.quadrature_subdivisions);
            let coarse_n = (policy.quadrature_subdivisions / 2).max(1);
            let coarse = composite_gauss8_seconds(segment, u, coarse_n);
            SegmentIntegralValue {
                seconds: fine,
                method: IntegrationMethod::CompositeGauss8,
                error_estimate_seconds: (fine - coarse).abs(),
            }
        }
    };

    if !result.seconds.is_finite() || result.seconds < 0.0 {
        return Err(TempoRampError::NumericOverflow {
            context: format!("变速段 {} 的拍时积分结果非有限或为负", segment.segment_id),
        });
    }
    Ok(result)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentInvertValue {
    pub normalized_s: f64,
    pub iterations: usize,
    pub residual_seconds: f64,
    pub method: IntegrationMethod,
}

pub fn segment_invert_seconds(
    segment: &TempoSegment,
    local_seconds: f64,
    total_segment_seconds: f64,
    policy: &TempoMapPolicy,
) -> Result<SegmentInvertValue, TempoRampError> {
    if !local_seconds.is_finite() || local_seconds < 0.0 {
        return Err(TempoRampError::InvalidTimeValue {
            value: local_seconds,
        });
    }
    if local_seconds == 0.0 {
        return Ok(SegmentInvertValue {
            normalized_s: 0.0,
            iterations: 0,
            residual_seconds: 0.0,
            method: IntegrationMethod::ClosedFormStep,
        });
    }
    if local_seconds >= total_segment_seconds {
        let excess = (local_seconds - total_segment_seconds).abs();
        if excess <= policy.invert_tolerance_seconds.max(1.0e-12) {
            return Ok(SegmentInvertValue {
                normalized_s: 1.0,
                iterations: 0,
                residual_seconds: excess,
                method: IntegrationMethod::ClosedFormStep,
            });
        }
        return Err(TempoRampError::OutOfRangeTime {
            seconds: local_seconds,
            min_seconds: 0.0,
            max_seconds: total_segment_seconds,
        });
    }

    let span = segment.beat_span();
    let b0 = segment.start_bpm;
    let b1 = segment.effective_end_bpm();
    let rel = (b1 - b0).abs() / b0;

    match segment.shape {
        TempoRampShape::Step => {
            let s = ((local_seconds * b0) / (60.0 * span)).clamp(0.0, 1.0);
            let check = segment_integral_seconds(segment, s, policy)?.seconds;
            return Ok(SegmentInvertValue {
                normalized_s: s,
                iterations: 0,
                residual_seconds: (check - local_seconds).abs(),
                method: IntegrationMethod::ClosedFormStep,
            });
        }
        TempoRampShape::LinearBpm if rel > policy.near_constant_rel_eps => {
            let slope = b1 - b0;
            let exponent = (slope * local_seconds) / (60.0 * span);
            let b_u = b0 * exponent.exp();
            let s = ((b_u - b0) / slope).clamp(0.0, 1.0);
            let check = segment_integral_seconds(segment, s, policy)?.seconds;
            let res = (check - local_seconds).abs();
            if res <= policy.invert_tolerance_seconds * 100.0 {
                return Ok(SegmentInvertValue {
                    normalized_s: s,
                    iterations: 1,
                    residual_seconds: res,
                    method: IntegrationMethod::ClosedFormLinearBpm,
                });
            }
        }
        TempoRampShape::LinearPeriod => {
            let p0 = 60.0 / b0;
            let p1 = 60.0 / b1;
            let dp = p1 - p0;
            let t_norm = local_seconds / span;
            let s = if dp.abs() <= policy.near_constant_rel_eps * p0 {
                (t_norm / p0).clamp(0.0, 1.0)
            } else {
                let disc = (p0 * p0 + 2.0 * dp * t_norm).max(0.0);
                ((2.0 * t_norm) / (p0 + disc.sqrt())).clamp(0.0, 1.0)
            };
            let check = segment_integral_seconds(segment, s, policy)?.seconds;
            return Ok(SegmentInvertValue {
                normalized_s: s,
                iterations: 1,
                residual_seconds: (check - local_seconds).abs(),
                method: IntegrationMethod::ClosedFormLinearPeriod,
            });
        }
        TempoRampShape::ExponentialBpm => {
            let k = (b1 / b0).ln();
            if k.abs() > policy.near_constant_rel_eps {
                let arg = 1.0 - (k * b0 * local_seconds) / (60.0 * span);
                if arg > 0.0 {
                    let s = (-arg.ln() / k).clamp(0.0, 1.0);
                    let check = segment_integral_seconds(segment, s, policy)?.seconds;
                    let res = (check - local_seconds).abs();
                    if res <= policy.invert_tolerance_seconds * 100.0 {
                        return Ok(SegmentInvertValue {
                            normalized_s: s,
                            iterations: 1,
                            residual_seconds: res,
                            method: IntegrationMethod::ClosedFormExponential,
                        });
                    }
                }
            }
        }
        _ => {}
    }

    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let mut s = (local_seconds / total_segment_seconds).clamp(0.0, 1.0);
    let mut last_residual = f64::MAX;

    for iter in 0..policy.max_invert_iterations {
        let integ = segment_integral_seconds(segment, s, policy)?;
        let err = integ.seconds - local_seconds;
        last_residual = err.abs();
        if last_residual <= policy.invert_tolerance_seconds {
            return Ok(SegmentInvertValue {
                normalized_s: s,
                iterations: iter + 1,
                residual_seconds: last_residual,
                method: integ.method,
            });
        }
        if err < 0.0 {
            lo = s;
        } else {
            hi = s;
        }
        let bpm = eval_segment_bpm_at_normalized(segment, s);
        let dt_ds = span * (60.0 / bpm);
        let next = if dt_ds > 0.0 && dt_ds.is_finite() {
            let candidate = s - err / dt_ds;
            if candidate > lo && candidate < hi {
                candidate
            } else {
                0.5 * (lo + hi)
            }
        } else {
            0.5 * (lo + hi)
        };
        if (next - s).abs() <= 1.0e-15 {
            let check = segment_integral_seconds(segment, next, policy)?;
            return Ok(SegmentInvertValue {
                normalized_s: next,
                iterations: iter + 1,
                residual_seconds: (check.seconds - local_seconds).abs(),
                method: check.method,
            });
        }
        s = next;
    }

    if last_residual <= policy.invert_tolerance_seconds * 1000.0 {
        return Ok(SegmentInvertValue {
            normalized_s: s,
            iterations: policy.max_invert_iterations,
            residual_seconds: last_residual,
            method: IntegrationMethod::CompositeGauss8,
        });
    }

    Err(TempoRampError::ConvergenceFailed {
        target_seconds: local_seconds,
        residual_seconds: last_residual,
        iterations: policy.max_invert_iterations,
    })
}

#[derive(Clone, Debug, PartialEq)]
struct BuiltSegmentEntry {
    segment: TempoSegment,
    start_seconds: f64,
    end_seconds: f64,
    duration_seconds: f64,
    integral_method: IntegrationMethod,
    error_estimate_seconds: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BeatToTimeResult {
    pub beat: f64,
    pub seconds: f64,
    pub instantaneous_bpm: f64,
    pub beat_period_seconds: f64,
    pub segment_index: usize,
    pub segment_id: u64,
    pub normalized_s: f64,
    pub method: IntegrationMethod,
    pub error_estimate_seconds: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimeToBeatResult {
    pub seconds: f64,
    pub beat: f64,
    pub tick: i64,
    pub instantaneous_bpm: f64,
    pub segment_index: usize,
    pub segment_id: u64,
    pub normalized_s: f64,
    pub iterations: usize,
    pub residual_seconds: f64,
    pub method: IntegrationMethod,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoSamplePoint {
    pub beat: f64,
    pub seconds: f64,
    pub bpm: f64,
    pub segment_id: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoMapAuditReport {
    pub segment_count: usize,
    pub min_beat: f64,
    pub max_beat: f64,
    pub total_duration_seconds: f64,
    pub min_bpm_observed: f64,
    pub max_bpm_observed: f64,
    pub average_bpm: f64,
    pub tempo_step_count: usize,
    pub beat_gap_count: usize,
    pub steep_slope_segment_ids: BTreeSet<u64>,
    pub max_roundtrip_error_beats: f64,
    pub max_roundtrip_error_seconds: f64,
    pub fingerprint: u64,
    pub warnings_zh: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoMapDiff {
    pub added_segment_ids: BTreeSet<u64>,
    pub removed_segment_ids: BTreeSet<u64>,
    pub modified_segment_ids: BTreeSet<u64>,
    pub duration_delta_seconds: f64,
    pub fingerprint_before: u64,
    pub fingerprint_after: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoMap {
    policy: TempoMapPolicy,
    entries: Vec<BuiltSegmentEntry>,
    beat_index: BTreeMap<u64, usize>,
    time_index: BTreeMap<u64, usize>,
    min_beat: f64,
    max_beat: f64,
    total_duration_seconds: f64,
    fingerprint: u64,
}

fn sortable_f64_key(value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    let bits = normalized.to_bits();
    if (bits & (1u64 << 63)) != 0 {
        !bits
    } else {
        bits ^ (1u64 << 63)
    }
}

pub fn beats_to_ticks(beats: f64, ppq: u32) -> Result<i64, TempoRampError> {
    if ppq == 0 {
        return Err(TempoRampError::InvalidPpq { ppq });
    }
    if !beats.is_finite() {
        return Err(TempoRampError::InvalidBeatValue { value: beats });
    }
    let raw = beats * f64::from(ppq);
    if !raw.is_finite() || raw < (i64::MIN as f64) || raw > (i64::MAX as f64) {
        return Err(TempoRampError::NumericOverflow {
            context: format!("拍位置 {beats} 在 PPQ={ppq} 下换算刻度溢出"),
        });
    }
    Ok(raw.round() as i64)
}

pub fn ticks_to_beats(ticks: i64, ppq: u32) -> Result<f64, TempoRampError> {
    if ppq == 0 {
        return Err(TempoRampError::InvalidPpq { ppq });
    }
    Ok((ticks as f64) / f64::from(ppq))
}

pub fn seconds_to_sample_frame(
    seconds: f64,
    sample_rate_hz: u32,
    rounding: SampleRoundingMode,
) -> Result<i64, TempoRampError> {
    if sample_rate_hz == 0 {
        return Err(TempoRampError::InvalidSampleRate { sample_rate_hz });
    }
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(TempoRampError::InvalidTimeValue { value: seconds });
    }
    let raw = seconds * f64::from(sample_rate_hz);
    let rounded = match rounding {
        SampleRoundingMode::Nearest => raw.round(),
        SampleRoundingMode::Floor => raw.floor(),
        SampleRoundingMode::Ceil => raw.ceil(),
    };
    if !rounded.is_finite() || rounded > (i64::MAX as f64) {
        return Err(TempoRampError::NumericOverflow {
            context: format!("时间 {seconds} 秒在采样率 {sample_rate_hz} Hz 下换算采样帧溢出"),
        });
    }
    Ok(rounded as i64)
}

pub fn sample_frame_to_seconds(frame: u64, sample_rate_hz: u32) -> Result<f64, TempoRampError> {
    if sample_rate_hz == 0 {
        return Err(TempoRampError::InvalidSampleRate { sample_rate_hz });
    }
    Ok((frame as f64) / f64::from(sample_rate_hz))
}

impl TempoMap {
    pub fn build(
        policy: TempoMapPolicy,
        mut segments: Vec<TempoSegment>,
    ) -> Result<Self, TempoRampError> {
        policy.validate()?;
        if segments.is_empty() {
            return Err(TempoRampError::EmptyTempoMap);
        }

        segments.sort_by(|a, b| a.start_beat.total_cmp(&b.start_beat));

        let mut seen_ids = BTreeSet::new();
        for (idx, seg) in segments.iter().enumerate() {
            seg.validate(idx, &policy)?;
            if !seen_ids.insert(seg.segment_id) {
                return Err(TempoRampError::DuplicateSegmentId {
                    segment_id: seg.segment_id,
                });
            }
        }

        let mut entries: Vec<BuiltSegmentEntry> = Vec::with_capacity(segments.len());
        let mut beat_index = BTreeMap::new();
        let mut time_index = BTreeMap::new();
        let mut cursor_seconds = 0.0_f64;

        for (idx, seg) in segments.into_iter().enumerate() {
            if idx > 0 {
                let prev = &entries[idx - 1].segment;
                let gap = seg.start_beat - prev.end_beat;
                if gap < -policy.beat_epsilon {
                    return Err(TempoRampError::OverlappingSegments {
                        index: idx,
                        prev_end: prev.end_beat,
                        next_start: seg.start_beat,
                    });
                }
                if gap > policy.beat_epsilon {
                    if policy.continuity_mode == ContinuityMode::RequireContinuousAndZeroBeatGap {
                        return Err(TempoRampError::DiscontinuousSegments {
                            index: idx,
                            prev_end: prev.end_beat,
                            next_start: seg.start_beat,
                        });
                    }
                    let fill_bpm = prev.effective_end_bpm();
                    cursor_seconds += (60.0 / fill_bpm) * gap;
                }
                let prev_end_bpm = prev.effective_end_bpm();
                let bpm_diff = (seg.start_bpm - prev_end_bpm).abs();
                if bpm_diff > policy.bpm_step_epsilon
                    && matches!(
                        policy.continuity_mode,
                        ContinuityMode::RequireContinuousBpm
                            | ContinuityMode::RequireContinuousAndZeroBeatGap
                    )
                {
                    return Err(TempoRampError::TempoStepDiscontinuity {
                        index: idx,
                        prev_end_bpm,
                        next_start_bpm: seg.start_bpm,
                    });
                }
            }

            let integ = segment_integral_seconds(&seg, 1.0, &policy)?;
            let start_seconds = cursor_seconds;
            let end_seconds = start_seconds + integ.seconds;
            beat_index.insert(sortable_f64_key(seg.start_beat), idx);
            time_index.insert(sortable_f64_key(start_seconds), idx);
            entries.push(BuiltSegmentEntry {
                segment: seg,
                start_seconds,
                end_seconds,
                duration_seconds: integ.seconds,
                integral_method: integ.method,
                error_estimate_seconds: integ.error_estimate_seconds,
            });
            cursor_seconds = end_seconds;
        }

        let min_beat = entries[0].segment.start_beat;
        let max_beat = entries[entries.len() - 1].segment.end_beat;
        let total_duration_seconds = cursor_seconds;

        let mut hash = fnv1a_offset_basis();
        policy.hash_into(&mut hash);
        fnv1a_update_u64(&mut hash, entries.len() as u64);
        for entry in &entries {
            entry.segment.hash_into(&mut hash);
            fnv1a_update_f64(&mut hash, entry.duration_seconds);
        }

        Ok(Self {
            policy,
            entries,
            beat_index,
            time_index,
            min_beat,
            max_beat,
            total_duration_seconds,
            fingerprint: hash,
        })
    }

    pub fn policy(&self) -> &TempoMapPolicy {
        &self.policy
    }

    pub fn segment_count(&self) -> usize {
        self.entries.len()
    }

    pub fn min_beat(&self) -> f64 {
        self.min_beat
    }

    pub fn max_beat(&self) -> f64 {
        self.max_beat
    }

    pub fn total_duration_seconds(&self) -> f64 {
        self.total_duration_seconds
    }

    pub fn fingerprint(&self) -> u64 {
        self.fingerprint
    }

    pub fn segments(&self) -> Vec<&TempoSegment> {
        self.entries.iter().map(|entry| &entry.segment).collect()
    }

    pub fn verify_fingerprint(&self, reference: u64) -> Result<(), TempoRampError> {
        if self.fingerprint != reference {
            return Err(TempoRampError::FingerprintMismatch {
                reference,
                actual: self.fingerprint,
            });
        }
        Ok(())
    }

    fn locate_segment_by_beat(&self, beat: f64) -> Result<usize, TempoRampError> {
        if !beat.is_finite() {
            return Err(TempoRampError::InvalidBeatValue { value: beat });
        }
        if beat < self.min_beat - self.policy.beat_epsilon
            || beat > self.max_beat + self.policy.beat_epsilon
        {
            return Err(TempoRampError::OutOfRangeBeat {
                beat,
                min_beat: self.min_beat,
                max_beat: self.max_beat,
            });
        }
        let clamped = beat.clamp(self.min_beat, self.max_beat);
        let key = sortable_f64_key(clamped);
        let idx = match self.beat_index.range(..=key).next_back() {
            Some((_, &value)) => value,
            None => 0,
        };
        Ok(idx)
    }

    fn locate_segment_by_time(&self, seconds: f64) -> Result<usize, TempoRampError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(TempoRampError::InvalidTimeValue { value: seconds });
        }
        if seconds > self.total_duration_seconds + self.policy.invert_tolerance_seconds.max(1.0e-11)
        {
            return Err(TempoRampError::OutOfRangeTime {
                seconds,
                min_seconds: 0.0,
                max_seconds: self.total_duration_seconds,
            });
        }
        let clamped = seconds.clamp(0.0, self.total_duration_seconds);
        let key = sortable_f64_key(clamped);
        let idx = match self.time_index.range(..=key).next_back() {
            Some((_, &value)) => value,
            None => 0,
        };
        Ok(idx)
    }

    pub fn beat_to_time(&self, beat: f64) -> Result<BeatToTimeResult, TempoRampError> {
        let idx = self.locate_segment_by_beat(beat)?;
        let entry = &self.entries[idx];
        let clamped = beat.clamp(self.min_beat, self.max_beat);
        if clamped > entry.segment.end_beat && idx + 1 < self.entries.len() {
            let fill_bpm = entry.segment.effective_end_bpm();
            let gap_beats = clamped - entry.segment.end_beat;
            let seconds = entry.end_seconds + (60.0 / fill_bpm) * gap_beats;
            return Ok(BeatToTimeResult {
                beat: clamped,
                seconds,
                instantaneous_bpm: fill_bpm,
                beat_period_seconds: 60.0 / fill_bpm,
                segment_index: idx,
                segment_id: entry.segment.segment_id,
                normalized_s: 1.0,
                method: IntegrationMethod::ClosedFormStep,
                error_estimate_seconds: 0.0,
            });
        }
        let span = entry.segment.beat_span();
        let s = ((clamped - entry.segment.start_beat) / span).clamp(0.0, 1.0);
        let integ = segment_integral_seconds(&entry.segment, s, &self.policy)?;
        let bpm = eval_segment_bpm_at_normalized(&entry.segment, s);
        Ok(BeatToTimeResult {
            beat: clamped,
            seconds: entry.start_seconds + integ.seconds,
            instantaneous_bpm: bpm,
            beat_period_seconds: 60.0 / bpm,
            segment_index: idx,
            segment_id: entry.segment.segment_id,
            normalized_s: s,
            method: integ.method,
            error_estimate_seconds: integ.error_estimate_seconds,
        })
    }

    pub fn time_to_beat(&self, seconds: f64) -> Result<TimeToBeatResult, TempoRampError> {
        let idx = self.locate_segment_by_time(seconds)?;
        let entry = &self.entries[idx];
        let clamped = seconds.clamp(0.0, self.total_duration_seconds);
        if clamped > entry.end_seconds && idx + 1 < self.entries.len() {
            let fill_bpm = entry.segment.effective_end_bpm();
            let gap_seconds = clamped - entry.end_seconds;
            let beat = entry.segment.end_beat + (fill_bpm / 60.0) * gap_seconds;
            let tick = beats_to_ticks(beat, self.policy.default_ppq)?;
            return Ok(TimeToBeatResult {
                seconds: clamped,
                beat,
                tick,
                instantaneous_bpm: fill_bpm,
                segment_index: idx,
                segment_id: entry.segment.segment_id,
                normalized_s: 1.0,
                iterations: 0,
                residual_seconds: 0.0,
                method: IntegrationMethod::ClosedFormStep,
            });
        }
        let local_seconds = (clamped - entry.start_seconds).max(0.0);
        let inv = segment_invert_seconds(
            &entry.segment,
            local_seconds,
            entry.duration_seconds,
            &self.policy,
        )?;
        let beat = entry.segment.start_beat + inv.normalized_s * entry.segment.beat_span();
        let bpm = eval_segment_bpm_at_normalized(&entry.segment, inv.normalized_s);
        let tick = beats_to_ticks(beat, self.policy.default_ppq)?;
        Ok(TimeToBeatResult {
            seconds: clamped,
            beat,
            tick,
            instantaneous_bpm: bpm,
            segment_index: idx,
            segment_id: entry.segment.segment_id,
            normalized_s: inv.normalized_s,
            iterations: inv.iterations,
            residual_seconds: inv.residual_seconds,
            method: inv.method,
        })
    }

    pub fn beat_to_sample_frame(
        &self,
        beat: f64,
        rounding: SampleRoundingMode,
    ) -> Result<i64, TempoRampError> {
        let res = self.beat_to_time(beat)?;
        seconds_to_sample_frame(res.seconds, self.policy.sample_rate_hz, rounding)
    }

    pub fn sample_frame_to_beat(&self, frame: u64) -> Result<TimeToBeatResult, TempoRampError> {
        let seconds = sample_frame_to_seconds(frame, self.policy.sample_rate_hz)?;
        self.time_to_beat(seconds)
    }

    pub fn instantaneous_bpm_at_beat(&self, beat: f64) -> Result<f64, TempoRampError> {
        Ok(self.beat_to_time(beat)?.instantaneous_bpm)
    }

    pub fn instantaneous_bpm_at_time(&self, seconds: f64) -> Result<f64, TempoRampError> {
        Ok(self.time_to_beat(seconds)?.instantaneous_bpm)
    }

    pub fn duration_between_beats(
        &self,
        start_beat: f64,
        end_beat: f64,
    ) -> Result<f64, TempoRampError> {
        let t0 = self.beat_to_time(start_beat)?.seconds;
        let t1 = self.beat_to_time(end_beat)?.seconds;
        Ok(t1 - t0)
    }

    pub fn beats_between_times(
        &self,
        start_seconds: f64,
        end_seconds: f64,
    ) -> Result<f64, TempoRampError> {
        let b0 = self.time_to_beat(start_seconds)?.beat;
        let b1 = self.time_to_beat(end_seconds)?.beat;
        Ok(b1 - b0)
    }

    pub fn average_bpm_between_beats(
        &self,
        start_beat: f64,
        end_beat: f64,
    ) -> Result<f64, TempoRampError> {
        let delta_beats = end_beat - start_beat;
        if !delta_beats.is_finite() || delta_beats <= 0.0 {
            return Err(TempoRampError::InvalidSegmentRange {
                start_beat,
                end_beat,
            });
        }
        let delta_seconds = self.duration_between_beats(start_beat, end_beat)?;
        if delta_seconds <= 0.0 {
            return Err(TempoRampError::NumericOverflow {
                context: "时间差为零或负数，无法计算平均 BPM".to_string(),
            });
        }
        Ok(60.0 * delta_beats / delta_seconds)
    }

    pub fn resample_by_beat(&self, count: usize) -> Result<Vec<TempoSamplePoint>, TempoRampError> {
        if count < 2 || count > 100_000 {
            return Err(TempoRampError::InvalidSampleCount { count });
        }
        let span = self.max_beat - self.min_beat;
        let denom = (count - 1) as f64;
        let mut points = Vec::with_capacity(count);
        for i in 0..count {
            let beat = self.min_beat + span * ((i as f64) / denom);
            let res = self.beat_to_time(beat)?;
            points.push(TempoSamplePoint {
                beat: res.beat,
                seconds: res.seconds,
                bpm: res.instantaneous_bpm,
                segment_id: res.segment_id,
            });
        }
        Ok(points)
    }

    pub fn resample_by_time(&self, count: usize) -> Result<Vec<TempoSamplePoint>, TempoRampError> {
        if count < 2 || count > 100_000 {
            return Err(TempoRampError::InvalidSampleCount { count });
        }
        let denom = (count - 1) as f64;
        let mut points = Vec::with_capacity(count);
        for i in 0..count {
            let seconds = self.total_duration_seconds * ((i as f64) / denom);
            let res = self.time_to_beat(seconds)?;
            points.push(TempoSamplePoint {
                beat: res.beat,
                seconds: res.seconds,
                bpm: res.instantaneous_bpm,
                segment_id: res.segment_id,
            });
        }
        Ok(points)
    }

    pub fn audit(&self, probes_per_segment: usize) -> Result<TempoMapAuditReport, TempoRampError> {
        let probes = probes_per_segment.max(2);
        let mut min_bpm = f64::INFINITY;
        let mut max_bpm = 0.0_f64;
        let mut tempo_step_count = 0usize;
        let mut beat_gap_count = 0usize;
        let mut steep_slope_segment_ids = BTreeSet::new();
        let mut max_err_beats = 0.0_f64;
        let mut max_err_seconds = 0.0_f64;
        let mut warnings_zh = Vec::new();

        for (idx, entry) in self.entries.iter().enumerate() {
            let seg = &entry.segment;
            let slope = (seg.effective_end_bpm() - seg.start_bpm).abs() / seg.beat_span();
            if slope > self.policy.slope_warning_bpm_per_beat {
                steep_slope_segment_ids.insert(seg.segment_id);
                warnings_zh.push(format!(
                    "变速段 {} 平均斜率 {:.2} BPM/拍超过告警阈值 {:.2}",
                    seg.segment_id, slope, self.policy.slope_warning_bpm_per_beat
                ));
            }
            if entry.error_estimate_seconds > 1.0e-7 {
                warnings_zh.push(format!(
                    "变速段 {} 使用 {} 的积分误差估计偏大：{:.3e} 秒",
                    seg.segment_id,
                    entry.integral_method.label_zh(),
                    entry.error_estimate_seconds
                ));
            }
            if idx > 0 {
                let prev = &self.entries[idx - 1].segment;
                if seg.start_beat - prev.end_beat > self.policy.beat_epsilon {
                    beat_gap_count += 1;
                    warnings_zh.push(format!(
                        "变速段 {} 与前段之间存在拍间隙：{} -> {}",
                        seg.segment_id, prev.end_beat, seg.start_beat
                    ));
                }
                if (seg.start_bpm - prev.effective_end_bpm()).abs() > self.policy.bpm_step_epsilon {
                    tempo_step_count += 1;
                }
            }
            for p in 0..=probes {
                let s = (p as f64) / (probes as f64);
                let beat = seg.start_beat + s * seg.beat_span();
                let fwd = self.beat_to_time(beat)?;
                let inv = self.time_to_beat(fwd.seconds)?;
                let back = self.beat_to_time(inv.beat)?;
                min_bpm = min_bpm.min(fwd.instantaneous_bpm);
                max_bpm = max_bpm.max(fwd.instantaneous_bpm);
                max_err_beats = max_err_beats.max((inv.beat - beat).abs());
                max_err_seconds = max_err_seconds.max((back.seconds - fwd.seconds).abs());
            }
        }

        let average_bpm = if self.total_duration_seconds > 0.0 {
            60.0 * (self.max_beat - self.min_beat) / self.total_duration_seconds
        } else {
            0.0
        };

        Ok(TempoMapAuditReport {
            segment_count: self.entries.len(),
            min_beat: self.min_beat,
            max_beat: self.max_beat,
            total_duration_seconds: self.total_duration_seconds,
            min_bpm_observed: min_bpm,
            max_bpm_observed: max_bpm,
            average_bpm,
            tempo_step_count,
            beat_gap_count,
            steep_slope_segment_ids,
            max_roundtrip_error_beats: max_err_beats,
            max_roundtrip_error_seconds: max_err_seconds,
            fingerprint: self.fingerprint,
            warnings_zh,
        })
    }
}

pub fn diff_tempo_maps(before: &TempoMap, after: &TempoMap) -> TempoMapDiff {
    let mut map_before = BTreeMap::new();
    let mut map_after = BTreeMap::new();
    for seg in before.segments() {
        map_before.insert(seg.segment_id, seg);
    }
    for seg in after.segments() {
        map_after.insert(seg.segment_id, seg);
    }

    let mut added_segment_ids = BTreeSet::new();
    let mut removed_segment_ids = BTreeSet::new();
    let mut modified_segment_ids = BTreeSet::new();

    for (&id, &seg_a) in &map_after {
        match map_before.get(&id) {
            None => {
                added_segment_ids.insert(id);
            }
            Some(&seg_b) => {
                if seg_a != seg_b {
                    modified_segment_ids.insert(id);
                }
            }
        }
    }
    for &id in map_before.keys() {
        if !map_after.contains_key(&id) {
            removed_segment_ids.insert(id);
        }
    }

    TempoMapDiff {
        added_segment_ids,
        removed_segment_ids,
        modified_segment_ids,
        duration_delta_seconds: after.total_duration_seconds() - before.total_duration_seconds(),
        fingerprint_before: before.fingerprint(),
        fingerprint_after: after.fingerprint(),
    }
}

#[cfg(test)]
mod tests;
