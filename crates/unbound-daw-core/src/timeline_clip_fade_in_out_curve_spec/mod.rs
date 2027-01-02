use core::f64::consts::FRAC_PI_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum FadeCurveShape {
    Linear,
    #[default]
    EqualPower,
    SCurve,
    Exponential,
    Logarithmic,
}

impl FadeCurveShape {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性曲线",
            Self::EqualPower => "等功率曲线",
            Self::SCurve => "S型平滑曲线",
            Self::Exponential => "指数曲线",
            Self::Logarithmic => "对数曲线",
        }
    }

    pub fn is_equal_power(self) -> bool {
        matches!(self, Self::EqualPower)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZeroCrossingAnchor {
    pub sample_offset: u64,
    pub search_radius_samples: u64,
    pub residual_amplitude: f64,
    pub polarity_positive_going: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeSegmentSpec {
    pub direction: FadeDirection,
    pub shape: FadeCurveShape,
    pub duration_samples: u64,
    pub curvature: f64,
    pub anchor: Option<ZeroCrossingAnchor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipFadeSpec {
    pub clip_id: u64,
    pub track_id: u64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub sample_rate_hz: u32,
    pub fade_in: Option<FadeSegmentSpec>,
    pub fade_out: Option<FadeSegmentSpec>,
}

impl ClipFadeSpec {
    pub fn length_samples(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadePolicyConfig {
    pub min_duration_samples: u64,
    pub max_duration_samples: u64,
    pub max_zero_crossing_residual: f64,
    pub max_zero_crossing_radius_samples: u64,
    pub allow_touching_boundary: bool,
    pub require_zero_crossing_anchor: bool,
}

impl Default for FadePolicyConfig {
    fn default() -> Self {
        Self {
            min_duration_samples: 16,
            max_duration_samples: 960_000,
            max_zero_crossing_residual: 0.001,
            max_zero_crossing_radius_samples: 512,
            allow_touching_boundary: true,
            require_zero_crossing_anchor: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FadeSpecError {
    InvalidPolicyRange,
    InvalidSampleRate(u32),
    InvalidClipRange {
        clip_id: u64,
        start_sample: u64,
        end_sample: u64,
    },
    DuplicateClipId(u64),
    ClipNotFound(u64),
    DirectionMismatch {
        clip_id: u64,
        expected: FadeDirection,
        actual: FadeDirection,
    },
    DurationOutOfRange {
        clip_id: u64,
        direction: FadeDirection,
        duration_samples: u64,
        min_samples: u64,
        max_samples: u64,
    },
    NonFiniteCurvature {
        clip_id: u64,
        direction: FadeDirection,
    },
    CurvatureOutOfRange {
        clip_id: u64,
        direction: FadeDirection,
        curvature: f64,
    },
    FadeInExceedsClip {
        clip_id: u64,
        duration_samples: u64,
        clip_length_samples: u64,
    },
    FadeOutExceedsClip {
        clip_id: u64,
        duration_samples: u64,
        clip_length_samples: u64,
    },
    FadeDurationsOverlap {
        clip_id: u64,
        fade_in_samples: u64,
        fade_out_samples: u64,
        clip_length_samples: u64,
    },
    MissingZeroCrossingAnchor {
        clip_id: u64,
        direction: FadeDirection,
    },
    ZeroCrossingOutOfBounds {
        clip_id: u64,
        direction: FadeDirection,
        anchor_offset: u64,
        clip_length_samples: u64,
    },
    ZeroCrossingRadiusExceeded {
        clip_id: u64,
        direction: FadeDirection,
        radius_samples: u64,
        max_radius_samples: u64,
    },
    NonFiniteZeroCrossingResidual {
        clip_id: u64,
        direction: FadeDirection,
    },
    ZeroCrossingResidualExceeded {
        clip_id: u64,
        direction: FadeDirection,
        residual: f64,
        max_residual: f64,
    },
}

impl fmt::Display for FadeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicyRange => write!(f, "淡化校验策略参数无效或范围越界"),
            Self::InvalidSampleRate(rate) => write!(f, "采样率必须大于零，当前值：{}", rate),
            Self::InvalidClipRange {
                clip_id,
                start_sample,
                end_sample,
            } => write!(
                f,
                "片段 {} 的采样区间无效：起始 {} 必须小于结束 {}",
                clip_id, start_sample, end_sample
            ),
            Self::DuplicateClipId(clip_id) => write!(f, "检测到重复的片段编号：{}", clip_id),
            Self::ClipNotFound(clip_id) => write!(f, "未找到指定的片段编号：{}", clip_id),
            Self::DirectionMismatch {
                clip_id,
                expected,
                actual,
            } => write!(
                f,
                "片段 {} 的淡化方向不匹配：预期{}，实际{}",
                clip_id,
                expected.label_zh(),
                actual.label_zh()
            ),
            Self::DurationOutOfRange {
                clip_id,
                direction,
                duration_samples,
                min_samples,
                max_samples,
            } => write!(
                f,
                "片段 {} 的{}时长 {} 采样超出允许范围 [{}, {}]",
                clip_id,
                direction.label_zh(),
                duration_samples,
                min_samples,
                max_samples
            ),
            Self::NonFiniteCurvature { clip_id, direction } => write!(
                f,
                "片段 {} 的{}曲率参数包含非有限数值",
                clip_id,
                direction.label_zh()
            ),
            Self::CurvatureOutOfRange {
                clip_id,
                direction,
                curvature,
            } => write!(
                f,
                "片段 {} 的{}曲率参数 {:.3} 超出允许范围 [-1.0, 1.0]",
                clip_id,
                direction.label_zh(),
                curvature
            ),
            Self::FadeInExceedsClip {
                clip_id,
                duration_samples,
                clip_length_samples,
            } => write!(
                f,
                "片段 {} 的淡入时长 {} 采样超过片段总长度 {}",
                clip_id, duration_samples, clip_length_samples
            ),
            Self::FadeOutExceedsClip {
                clip_id,
                duration_samples,
                clip_length_samples,
            } => write!(
                f,
                "片段 {} 的淡出时长 {} 采样超过片段总长度 {}",
                clip_id, duration_samples, clip_length_samples
            ),
            Self::FadeDurationsOverlap {
                clip_id,
                fade_in_samples,
                fade_out_samples,
                clip_length_samples,
            } => write!(
                f,
                "片段 {} 的淡入 {} 与淡出 {} 发生时长重叠，超出片段长度 {}",
                clip_id, fade_in_samples, fade_out_samples, clip_length_samples
            ),
            Self::MissingZeroCrossingAnchor { clip_id, direction } => write!(
                f,
                "片段 {} 的{}缺少必需的零交叉锚点",
                clip_id,
                direction.label_zh()
            ),
            Self::ZeroCrossingOutOfBounds {
                clip_id,
                direction,
                anchor_offset,
                clip_length_samples,
            } => write!(
                f,
                "片段 {} 的{}零交叉锚点偏移 {} 超出片段长度 {}",
                clip_id,
                direction.label_zh(),
                anchor_offset,
                clip_length_samples
            ),
            Self::ZeroCrossingRadiusExceeded {
                clip_id,
                direction,
                radius_samples,
                max_radius_samples,
            } => write!(
                f,
                "片段 {} 的{}零交叉搜索半径 {} 超过上限 {}",
                clip_id,
                direction.label_zh(),
                radius_samples,
                max_radius_samples
            ),
            Self::NonFiniteZeroCrossingResidual { clip_id, direction } => write!(
                f,
                "片段 {} 的{}零交叉残余幅度包含非有限数值",
                clip_id,
                direction.label_zh()
            ),
            Self::ZeroCrossingResidualExceeded {
                clip_id,
                direction,
                residual,
                max_residual,
            } => write!(
                f,
                "片段 {} 的{}零交叉残余幅度 {:.6} 超过阈值 {:.6}",
                clip_id,
                direction.label_zh(),
                residual,
                max_residual
            ),
        }
    }
}

impl std::error::Error for FadeSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FadeValidationReport {
    pub total_clips: usize,
    pub tracks_checked: BTreeSet<u64>,
    pub curve_shape_counts: BTreeMap<FadeCurveShape, usize>,
    pub anchored_fade_count: usize,
    pub total_fade_in_samples: u64,
    pub total_fade_out_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipFadeSpecRegistry {
    policy: FadePolicyConfig,
    clips: BTreeMap<u64, ClipFadeSpec>,
}

impl ClipFadeSpecRegistry {
    pub fn new(policy: FadePolicyConfig) -> Result<Self, FadeSpecError> {
        validate_policy(&policy)?;
        Ok(Self {
            policy,
            clips: BTreeMap::new(),
        })
    }

    pub fn policy(&self) -> &FadePolicyConfig {
        &self.policy
    }

    pub fn register(&mut self, clip: ClipFadeSpec) -> Result<(), FadeSpecError> {
        if self.clips.contains_key(&clip.clip_id) {
            return Err(FadeSpecError::DuplicateClipId(clip.clip_id));
        }
        validate_clip_fade_spec(&clip, &self.policy)?;
        self.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn get(&self, clip_id: u64) -> Option<&ClipFadeSpec> {
        self.clips.get(&clip_id)
    }

    pub fn remove(&mut self, clip_id: u64) -> Option<ClipFadeSpec> {
        self.clips.remove(&clip_id)
    }

    pub fn len(&self) -> usize {
        self.clips.len()
    }

    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }

    pub fn validate_all(&self) -> Result<FadeValidationReport, FadeSpecError> {
        let collected: Vec<ClipFadeSpec> = self.clips.values().cloned().collect();
        validate_clip_fade_batch(&collected, &self.policy)
    }

    pub fn evaluate_clip_gain(
        &self,
        clip_id: u64,
        local_sample_offset: u64,
    ) -> Result<f64, FadeSpecError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(FadeSpecError::ClipNotFound(clip_id))?;
        evaluate_clip_envelope_gain(clip, local_sample_offset)
    }
}

pub fn validate_policy(policy: &FadePolicyConfig) -> Result<(), FadeSpecError> {
    if policy.min_duration_samples == 0 || policy.min_duration_samples > policy.max_duration_samples
    {
        return Err(FadeSpecError::InvalidPolicyRange);
    }
    if !policy.max_zero_crossing_residual.is_finite()
        || policy.max_zero_crossing_residual < 0.0
        || policy.max_zero_crossing_residual > 1.0
    {
        return Err(FadeSpecError::InvalidPolicyRange);
    }
    Ok(())
}

fn validate_segment(
    clip_id: u64,
    clip_length_samples: u64,
    expected_direction: FadeDirection,
    segment: &FadeSegmentSpec,
    policy: &FadePolicyConfig,
) -> Result<(), FadeSpecError> {
    if segment.direction != expected_direction {
        return Err(FadeSpecError::DirectionMismatch {
            clip_id,
            expected: expected_direction,
            actual: segment.direction,
        });
    }
    if segment.duration_samples < policy.min_duration_samples
        || segment.duration_samples > policy.max_duration_samples
    {
        return Err(FadeSpecError::DurationOutOfRange {
            clip_id,
            direction: expected_direction,
            duration_samples: segment.duration_samples,
            min_samples: policy.min_duration_samples,
            max_samples: policy.max_duration_samples,
        });
    }
    if !segment.curvature.is_finite() {
        return Err(FadeSpecError::NonFiniteCurvature {
            clip_id,
            direction: expected_direction,
        });
    }
    if segment.curvature < -1.0 || segment.curvature > 1.0 {
        return Err(FadeSpecError::CurvatureOutOfRange {
            clip_id,
            direction: expected_direction,
            curvature: segment.curvature,
        });
    }
    if segment.duration_samples > clip_length_samples {
        return match expected_direction {
            FadeDirection::FadeIn => Err(FadeSpecError::FadeInExceedsClip {
                clip_id,
                duration_samples: segment.duration_samples,
                clip_length_samples,
            }),
            FadeDirection::FadeOut => Err(FadeSpecError::FadeOutExceedsClip {
                clip_id,
                duration_samples: segment.duration_samples,
                clip_length_samples,
            }),
        };
    }
    match segment.anchor {
        None => {
            if policy.require_zero_crossing_anchor {
                return Err(FadeSpecError::MissingZeroCrossingAnchor {
                    clip_id,
                    direction: expected_direction,
                });
            }
        }
        Some(anchor) => {
            if anchor.sample_offset > clip_length_samples {
                return Err(FadeSpecError::ZeroCrossingOutOfBounds {
                    clip_id,
                    direction: expected_direction,
                    anchor_offset: anchor.sample_offset,
                    clip_length_samples,
                });
            }
            if anchor.search_radius_samples > policy.max_zero_crossing_radius_samples {
                return Err(FadeSpecError::ZeroCrossingRadiusExceeded {
                    clip_id,
                    direction: expected_direction,
                    radius_samples: anchor.search_radius_samples,
                    max_radius_samples: policy.max_zero_crossing_radius_samples,
                });
            }
            if !anchor.residual_amplitude.is_finite() {
                return Err(FadeSpecError::NonFiniteZeroCrossingResidual {
                    clip_id,
                    direction: expected_direction,
                });
            }
            let abs_residual = anchor.residual_amplitude.abs();
            if abs_residual > policy.max_zero_crossing_residual {
                return Err(FadeSpecError::ZeroCrossingResidualExceeded {
                    clip_id,
                    direction: expected_direction,
                    residual: abs_residual,
                    max_residual: policy.max_zero_crossing_residual,
                });
            }
        }
    }
    Ok(())
}

pub fn validate_clip_fade_spec(
    clip: &ClipFadeSpec,
    policy: &FadePolicyConfig,
) -> Result<(), FadeSpecError> {
    validate_policy(policy)?;
    if clip.sample_rate_hz == 0 {
        return Err(FadeSpecError::InvalidSampleRate(clip.sample_rate_hz));
    }
    if clip.start_sample >= clip.end_sample {
        return Err(FadeSpecError::InvalidClipRange {
            clip_id: clip.clip_id,
            start_sample: clip.start_sample,
            end_sample: clip.end_sample,
        });
    }
    let clip_length = clip.length_samples();
    if let Some(fade_in) = &clip.fade_in {
        validate_segment(
            clip.clip_id,
            clip_length,
            FadeDirection::FadeIn,
            fade_in,
            policy,
        )?;
    }
    if let Some(fade_out) = &clip.fade_out {
        validate_segment(
            clip.clip_id,
            clip_length,
            FadeDirection::FadeOut,
            fade_out,
            policy,
        )?;
    }
    if let (Some(fade_in), Some(fade_out)) = (&clip.fade_in, &clip.fade_out) {
        let combined = fade_in
            .duration_samples
            .saturating_add(fade_out.duration_samples);
        let overlaps = if policy.allow_touching_boundary {
            combined > clip_length
        } else {
            combined >= clip_length
        };
        if overlaps {
            return Err(FadeSpecError::FadeDurationsOverlap {
                clip_id: clip.clip_id,
                fade_in_samples: fade_in.duration_samples,
                fade_out_samples: fade_out.duration_samples,
                clip_length_samples: clip_length,
            });
        }
    }
    Ok(())
}

pub fn validate_clip_fade_batch(
    clips: &[ClipFadeSpec],
    policy: &FadePolicyConfig,
) -> Result<FadeValidationReport, FadeSpecError> {
    validate_policy(policy)?;
    let mut seen_ids = BTreeSet::new();
    let mut tracks_checked = BTreeSet::new();
    let mut curve_shape_counts = BTreeMap::new();
    let mut anchored_fade_count = 0usize;
    let mut total_fade_in_samples = 0u64;
    let mut total_fade_out_samples = 0u64;

    for clip in clips {
        if !seen_ids.insert(clip.clip_id) {
            return Err(FadeSpecError::DuplicateClipId(clip.clip_id));
        }
        validate_clip_fade_spec(clip, policy)?;
        tracks_checked.insert(clip.track_id);
        if let Some(fade_in) = &clip.fade_in {
            *curve_shape_counts.entry(fade_in.shape).or_insert(0) += 1;
            total_fade_in_samples = total_fade_in_samples.saturating_add(fade_in.duration_samples);
            if fade_in.anchor.is_some() {
                anchored_fade_count += 1;
            }
        }
        if let Some(fade_out) = &clip.fade_out {
            *curve_shape_counts.entry(fade_out.shape).or_insert(0) += 1;
            total_fade_out_samples =
                total_fade_out_samples.saturating_add(fade_out.duration_samples);
            if fade_out.anchor.is_some() {
                anchored_fade_count += 1;
            }
        }
    }

    Ok(FadeValidationReport {
        total_clips: clips.len(),
        tracks_checked,
        curve_shape_counts,
        anchored_fade_count,
        total_fade_in_samples,
        total_fade_out_samples,
    })
}

pub fn evaluate_curve_gain(
    shape: FadeCurveShape,
    direction: FadeDirection,
    progress: f64,
    curvature: f64,
) -> f64 {
    let t = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let c = if curvature.is_finite() {
        curvature.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let u = match direction {
        FadeDirection::FadeIn => t,
        FadeDirection::FadeOut => 1.0 - t,
    };
    let shaped = match shape {
        FadeCurveShape::Linear => {
            if c.abs() <= f64::EPSILON {
                u
            } else {
                let exponent = 2.0_f64.powf(c * 2.0);
                u.powf(exponent)
            }
        }
        FadeCurveShape::EqualPower => (u * FRAC_PI_2).sin(),
        FadeCurveShape::SCurve => u * u * (3.0 - 2.0 * u),
        FadeCurveShape::Exponential => {
            let k = 2.0 + c.abs() * 2.0;
            u.powf(k)
        }
        FadeCurveShape::Logarithmic => {
            let k = 2.0 + c.abs() * 2.0;
            1.0 - (1.0 - u).powf(k)
        }
    };
    shaped.clamp(0.0, 1.0)
}

pub fn evaluate_clip_envelope_gain(
    clip: &ClipFadeSpec,
    local_sample_offset: u64,
) -> Result<f64, FadeSpecError> {
    if clip.start_sample >= clip.end_sample {
        return Err(FadeSpecError::InvalidClipRange {
            clip_id: clip.clip_id,
            start_sample: clip.start_sample,
            end_sample: clip.end_sample,
        });
    }
    let clip_length = clip.length_samples();
    if local_sample_offset >= clip_length {
        return Ok(0.0);
    }
    let mut gain = 1.0_f64;
    if let Some(fade_in) = &clip.fade_in
        && fade_in.duration_samples > 0
        && local_sample_offset < fade_in.duration_samples
    {
        let progress = local_sample_offset as f64 / fade_in.duration_samples as f64;
        gain *= evaluate_curve_gain(
            fade_in.shape,
            FadeDirection::FadeIn,
            progress,
            fade_in.curvature,
        );
    }
    if let Some(fade_out) = &clip.fade_out
        && fade_out.duration_samples > 0
    {
        let fade_out_start = clip_length.saturating_sub(fade_out.duration_samples);
        if local_sample_offset >= fade_out_start {
            let progress =
                (local_sample_offset - fade_out_start) as f64 / fade_out.duration_samples as f64;
            gain *= evaluate_curve_gain(
                fade_out.shape,
                FadeDirection::FadeOut,
                progress,
                fade_out.curvature,
            );
        }
    }
    Ok(gain.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests;
