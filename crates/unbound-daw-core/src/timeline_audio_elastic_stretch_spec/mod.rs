#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_RATIO: f64 = 0.25;
const DEFAULT_MAX_RATIO: f64 = 4.0;
const DEFAULT_WARNING_MIN_RATIO: f64 = 0.5;
const DEFAULT_WARNING_MAX_RATIO: f64 = 2.0;
const RHYTHMIC_MIN_RATIO: f64 = 0.4;
const RHYTHMIC_MAX_RATIO: f64 = 2.5;
const RHYTHMIC_WARNING_MIN_RATIO: f64 = 0.7;
const RHYTHMIC_WARNING_MAX_RATIO: f64 = 1.5;
const MAX_PITCH_SHIFT_SEMITONES: f64 = 24.0;
const MAX_FORMANT_SHIFT_SEMITONES: f64 = 12.0;
const RATIO_EPSILON: f64 = 1e-6;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum StretchAlgorithm {
    #[default]
    Polyphonic,
    Monophonic,
    Rhythmic,
    Varispeed,
    FormantPreserving,
}

impl StretchAlgorithm {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Polyphonic => "复音平滑",
            Self::Monophonic => "单音旋律",
            Self::Rhythmic => "节奏瞬态",
            Self::Varispeed => "变速联动",
            Self::FormantPreserving => "共振峰保持",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PitchPreserveMode {
    #[default]
    PreservePitch,
    FollowStretchRatio,
    FormantLocked,
}

impl PitchPreserveMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreservePitch => "保持音高",
            Self::FollowStretchRatio => "随拉伸变速变调",
            Self::FormantLocked => "锁定共振峰",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TransientProtectMode {
    #[default]
    HardLock,
    SoftWindow,
    Bypass,
}

impl TransientProtectMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HardLock => "瞬态硬锁定",
            Self::SoftWindow => "瞬态柔化窗",
            Self::Bypass => "关闭保护",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AnchorOrigin {
    #[default]
    AutoDetected,
    UserPinned,
    DownbeatLocked,
}

impl AnchorOrigin {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AutoDetected => "自动检测",
            Self::UserPinned => "手动固定",
            Self::DownbeatLocked => "小节重拍锁定",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StretchRatioBounds {
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub warning_min_ratio: f64,
    pub warning_max_ratio: f64,
}

impl StretchRatioBounds {
    pub fn standard() -> Self {
        Self {
            min_ratio: DEFAULT_MIN_RATIO,
            max_ratio: DEFAULT_MAX_RATIO,
            warning_min_ratio: DEFAULT_WARNING_MIN_RATIO,
            warning_max_ratio: DEFAULT_WARNING_MAX_RATIO,
        }
    }

    pub fn for_algorithm(algorithm: StretchAlgorithm) -> Self {
        match algorithm {
            StretchAlgorithm::Rhythmic => Self {
                min_ratio: RHYTHMIC_MIN_RATIO,
                max_ratio: RHYTHMIC_MAX_RATIO,
                warning_min_ratio: RHYTHMIC_WARNING_MIN_RATIO,
                warning_max_ratio: RHYTHMIC_WARNING_MAX_RATIO,
            },
            StretchAlgorithm::Polyphonic
            | StretchAlgorithm::Monophonic
            | StretchAlgorithm::Varispeed
            | StretchAlgorithm::FormantPreserving => Self::standard(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransientAnchor {
    pub anchor_id: u64,
    pub source_frame: u64,
    pub target_frame: u64,
    pub strength: f64,
    pub protect_window_frames: u64,
    pub origin: AnchorOrigin,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ElasticStretchPolicy {
    pub algorithm: StretchAlgorithm,
    pub pitch_mode: PitchPreserveMode,
    pub transient_mode: TransientProtectMode,
    pub sample_rate_hz: u32,
    pub source_total_frames: u64,
    pub target_total_frames: u64,
    pub ratio_bounds: StretchRatioBounds,
    pub pitch_shift_semitones: f64,
    pub formant_shift_semitones: f64,
}

impl ElasticStretchPolicy {
    pub fn default_for_algorithm(
        algorithm: StretchAlgorithm,
        sample_rate_hz: u32,
        source_total_frames: u64,
        target_total_frames: u64,
    ) -> Result<Self, ElasticStretchError> {
        let pitch_mode = match algorithm {
            StretchAlgorithm::Varispeed => PitchPreserveMode::FollowStretchRatio,
            StretchAlgorithm::FormantPreserving => PitchPreserveMode::FormantLocked,
            StretchAlgorithm::Polyphonic
            | StretchAlgorithm::Monophonic
            | StretchAlgorithm::Rhythmic => PitchPreserveMode::PreservePitch,
        };
        let policy = Self {
            algorithm,
            pitch_mode,
            transient_mode: TransientProtectMode::HardLock,
            sample_rate_hz,
            source_total_frames,
            target_total_frames,
            ratio_bounds: StretchRatioBounds::for_algorithm(algorithm),
            pitch_shift_semitones: 0.0,
            formant_shift_semitones: 0.0,
        };
        validate_policy(&policy)?;
        Ok(policy)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ElasticSegmentPlan {
    pub segment_index: usize,
    pub source_start_frame: u64,
    pub source_end_frame: u64,
    pub target_start_frame: u64,
    pub target_end_frame: u64,
    pub stretch_ratio: f64,
    pub is_transient_protected: bool,
    pub effective_pitch_semitones: f64,
    pub quality_warning: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ElasticStretchPlan {
    pub algorithm: StretchAlgorithm,
    pub pitch_mode: PitchPreserveMode,
    pub transient_mode: TransientProtectMode,
    pub total_source_frames: u64,
    pub total_target_frames: u64,
    pub global_effective_ratio: f64,
    pub effective_pitch_semitones: f64,
    pub protected_anchor_count: usize,
    pub warning_segment_count: usize,
    pub segments: Vec<ElasticSegmentPlan>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ElasticStretchError {
    InvalidSampleRate {
        value: u32,
    },
    EmptySourceRange,
    EmptyTargetRange,
    NonFiniteParameter {
        field: &'static str,
    },
    InvalidRatioBounds,
    StretchRatioOutOfRange {
        ratio: f64,
        min: f64,
        max: f64,
    },
    AnchorOutOfBounds {
        anchor_id: u64,
        frame: u64,
        total_frames: u64,
    },
    DuplicateAnchorId {
        anchor_id: u64,
    },
    NonMonotonicAnchorOrder {
        previous_id: u64,
        current_id: u64,
    },
    OverlappingProtectWindow {
        previous_id: u64,
        current_id: u64,
    },
    InvalidAnchorStrength {
        anchor_id: u64,
        strength: f64,
    },
    InvalidPitchShift {
        semitones: f64,
    },
    InvalidFormantShift {
        semitones: f64,
    },
    InvalidBpm {
        value: f64,
    },
    AnchorTargetOverflow {
        anchor_id: u64,
    },
    IncompatibleVarispeedPitchMode,
    ProtectWindowExceedsSpan {
        anchor_id: u64,
    },
    FrameMappingOutOfBounds {
        frame: u64,
        total_frames: u64,
    },
}

impl fmt::Display for ElasticStretchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率必须处于 1 至 {MAX_SAMPLE_RATE_HZ} 赫兹之间，当前为 {value}"
                )
            }
            Self::EmptySourceRange => write!(f, "源音频帧长度必须大于零"),
            Self::EmptyTargetRange => write!(f, "目标音频帧长度必须大于零"),
            Self::NonFiniteParameter { field } => {
                write!(f, "弹性拉伸参数 {field} 包含非有限数值")
            }
            Self::InvalidRatioBounds => write!(f, "弹性拉伸比例上下限配置无效"),
            Self::StretchRatioOutOfRange { ratio, min, max } => {
                write!(f, "拉伸比例 {ratio:.4} 超出允许范围 [{min:.4}, {max:.4}]")
            }
            Self::AnchorOutOfBounds {
                anchor_id,
                frame,
                total_frames,
            } => write!(
                f,
                "瞬态锚点 {anchor_id} 的帧位置 {frame} 超出有效范围 [0, {total_frames}]"
            ),
            Self::DuplicateAnchorId { anchor_id } => {
                write!(f, "存在重复的瞬态锚点编号 {anchor_id}")
            }
            Self::NonMonotonicAnchorOrder {
                previous_id,
                current_id,
            } => write!(
                f,
                "瞬态锚点 {previous_id} 与 {current_id} 的源帧或目标帧顺序未严格递增"
            ),
            Self::OverlappingProtectWindow {
                previous_id,
                current_id,
            } => write!(
                f,
                "瞬态锚点 {previous_id} 与 {current_id} 的保护窗口发生重叠"
            ),
            Self::InvalidAnchorStrength {
                anchor_id,
                strength,
            } => write!(
                f,
                "瞬态锚点 {anchor_id} 的置信度 {strength:.3} 必须位于 [0.0, 1.0] 之间"
            ),
            Self::InvalidPitchShift { semitones } => {
                write!(
                    f,
                    "音高偏移 {semitones:.2} 半音超出允许范围 [-{MAX_PITCH_SHIFT_SEMITONES}, {MAX_PITCH_SHIFT_SEMITONES}]"
                )
            }
            Self::InvalidFormantShift { semitones } => {
                write!(
                    f,
                    "共振峰偏移 {semitones:.2} 半音超出允许范围 [-{MAX_FORMANT_SHIFT_SEMITONES}, {MAX_FORMANT_SHIFT_SEMITONES}]"
                )
            }
            Self::InvalidBpm { value } => write!(f, "速度值 {value:.3} 必须为有限正数"),
            Self::AnchorTargetOverflow { anchor_id } => {
                write!(f, "瞬态锚点 {anchor_id} 的目标帧计算发生数值溢出")
            }
            Self::IncompatibleVarispeedPitchMode => {
                write!(f, "变速模式仅支持随拉伸变速变调")
            }
            Self::ProtectWindowExceedsSpan { anchor_id } => {
                write!(f, "瞬态锚点 {anchor_id} 的保护窗口超出后续可用区间")
            }
            Self::FrameMappingOutOfBounds {
                frame,
                total_frames,
            } => write!(f, "待映射帧位置 {frame} 超出有效范围 [0, {total_frames}]"),
        }
    }
}

impl Error for ElasticStretchError {}

fn check_finite(value: f64, field: &'static str) -> Result<(), ElasticStretchError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(ElasticStretchError::NonFiniteParameter { field })
    }
}

pub fn validate_policy(policy: &ElasticStretchPolicy) -> Result<(), ElasticStretchError> {
    if policy.sample_rate_hz == 0 || policy.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(ElasticStretchError::InvalidSampleRate {
            value: policy.sample_rate_hz,
        });
    }
    if policy.source_total_frames == 0 {
        return Err(ElasticStretchError::EmptySourceRange);
    }
    if policy.target_total_frames == 0 {
        return Err(ElasticStretchError::EmptyTargetRange);
    }
    let bounds = policy.ratio_bounds;
    check_finite(bounds.min_ratio, "min_ratio")?;
    check_finite(bounds.max_ratio, "max_ratio")?;
    check_finite(bounds.warning_min_ratio, "warning_min_ratio")?;
    check_finite(bounds.warning_max_ratio, "warning_max_ratio")?;
    if bounds.min_ratio <= 0.0
        || bounds.min_ratio > bounds.max_ratio
        || bounds.warning_min_ratio < bounds.min_ratio
        || bounds.warning_max_ratio > bounds.max_ratio
        || bounds.warning_min_ratio > bounds.warning_max_ratio
    {
        return Err(ElasticStretchError::InvalidRatioBounds);
    }
    check_finite(policy.pitch_shift_semitones, "pitch_shift_semitones")?;
    if policy.pitch_shift_semitones.abs() > MAX_PITCH_SHIFT_SEMITONES {
        return Err(ElasticStretchError::InvalidPitchShift {
            semitones: policy.pitch_shift_semitones,
        });
    }
    check_finite(policy.formant_shift_semitones, "formant_shift_semitones")?;
    if policy.formant_shift_semitones.abs() > MAX_FORMANT_SHIFT_SEMITONES {
        return Err(ElasticStretchError::InvalidFormantShift {
            semitones: policy.formant_shift_semitones,
        });
    }
    if policy.algorithm == StretchAlgorithm::Varispeed
        && policy.pitch_mode != PitchPreserveMode::FollowStretchRatio
    {
        return Err(ElasticStretchError::IncompatibleVarispeedPitchMode);
    }
    Ok(())
}

pub fn validate_anchors(
    policy: &ElasticStretchPolicy,
    anchors: &[TransientAnchor],
) -> Result<Vec<TransientAnchor>, ElasticStretchError> {
    let mut seen_ids = BTreeSet::new();
    let mut sorted = Vec::with_capacity(anchors.len());
    for anchor in anchors {
        if !seen_ids.insert(anchor.anchor_id) {
            return Err(ElasticStretchError::DuplicateAnchorId {
                anchor_id: anchor.anchor_id,
            });
        }
        check_finite(anchor.strength, "anchor.strength")?;
        if !(0.0..=1.0).contains(&anchor.strength) {
            return Err(ElasticStretchError::InvalidAnchorStrength {
                anchor_id: anchor.anchor_id,
                strength: anchor.strength,
            });
        }
        if anchor.source_frame >= policy.source_total_frames {
            return Err(ElasticStretchError::AnchorOutOfBounds {
                anchor_id: anchor.anchor_id,
                frame: anchor.source_frame,
                total_frames: policy.source_total_frames,
            });
        }
        if anchor.target_frame >= policy.target_total_frames {
            return Err(ElasticStretchError::AnchorOutOfBounds {
                anchor_id: anchor.anchor_id,
                frame: anchor.target_frame,
                total_frames: policy.target_total_frames,
            });
        }
        sorted.push(*anchor);
    }
    sorted.sort_by_key(|item| (item.source_frame, item.anchor_id));

    for pair in sorted.windows(2) {
        let prev = pair[0];
        let curr = pair[1];
        if curr.source_frame <= prev.source_frame || curr.target_frame <= prev.target_frame {
            return Err(ElasticStretchError::NonMonotonicAnchorOrder {
                previous_id: prev.anchor_id,
                current_id: curr.anchor_id,
            });
        }
        if policy.transient_mode != TransientProtectMode::Bypass {
            let prev_end = prev
                .source_frame
                .checked_add(prev.protect_window_frames)
                .ok_or(ElasticStretchError::AnchorTargetOverflow {
                    anchor_id: prev.anchor_id,
                })?;
            if prev_end > curr.source_frame {
                return Err(ElasticStretchError::OverlappingProtectWindow {
                    previous_id: prev.anchor_id,
                    current_id: curr.anchor_id,
                });
            }
        }
    }
    Ok(sorted)
}

pub fn compute_ratio_from_bpm(
    source_bpm: f64,
    target_bpm: f64,
) -> Result<f64, ElasticStretchError> {
    if !source_bpm.is_finite() || source_bpm <= 0.0 {
        return Err(ElasticStretchError::InvalidBpm { value: source_bpm });
    }
    if !target_bpm.is_finite() || target_bpm <= 0.0 {
        return Err(ElasticStretchError::InvalidBpm { value: target_bpm });
    }
    Ok(source_bpm / target_bpm)
}

pub fn pitch_ratio_from_semitones(semitones: f64) -> Result<f64, ElasticStretchError> {
    check_finite(semitones, "semitones")?;
    if semitones.abs() > MAX_PITCH_SHIFT_SEMITONES {
        return Err(ElasticStretchError::InvalidPitchShift { semitones });
    }
    Ok(2.0_f64.powf(semitones / 12.0))
}

pub fn compute_effective_pitch_semitones(
    algorithm: StretchAlgorithm,
    pitch_mode: PitchPreserveMode,
    stretch_ratio: f64,
    requested_pitch_semitones: f64,
) -> f64 {
    if algorithm == StretchAlgorithm::Varispeed
        || pitch_mode == PitchPreserveMode::FollowStretchRatio
    {
        requested_pitch_semitones - 12.0 * stretch_ratio.log2()
    } else {
        requested_pitch_semitones
    }
}

fn check_ratio_bounds(ratio: f64, bounds: StretchRatioBounds) -> Result<bool, ElasticStretchError> {
    if ratio + RATIO_EPSILON < bounds.min_ratio || ratio - RATIO_EPSILON > bounds.max_ratio {
        return Err(ElasticStretchError::StretchRatioOutOfRange {
            ratio,
            min: bounds.min_ratio,
            max: bounds.max_ratio,
        });
    }
    let warning = ratio + RATIO_EPSILON < bounds.warning_min_ratio
        || ratio - RATIO_EPSILON > bounds.warning_max_ratio;
    Ok(warning)
}

fn push_segment(
    policy: &ElasticStretchPolicy,
    segments: &mut Vec<ElasticSegmentPlan>,
    source_start: u64,
    source_end: u64,
    target_start: u64,
    target_end: u64,
    is_transient_protected: bool,
) -> Result<(), ElasticStretchError> {
    let source_len = source_end - source_start;
    let target_len = target_end - target_start;
    if source_len == 0 {
        return Ok(());
    }
    let ratio = target_len as f64 / source_len as f64;
    let quality_warning = check_ratio_bounds(ratio, policy.ratio_bounds)?;
    let effective_pitch_semitones = compute_effective_pitch_semitones(
        policy.algorithm,
        policy.pitch_mode,
        ratio,
        policy.pitch_shift_semitones,
    );
    let segment_index = segments.len();
    segments.push(ElasticSegmentPlan {
        segment_index,
        source_start_frame: source_start,
        source_end_frame: source_end,
        target_start_frame: target_start,
        target_end_frame: target_end,
        stretch_ratio: ratio,
        is_transient_protected,
        effective_pitch_semitones,
        quality_warning,
    });
    Ok(())
}

pub fn build_elastic_stretch_plan(
    policy: &ElasticStretchPolicy,
    anchors: &[TransientAnchor],
) -> Result<ElasticStretchPlan, ElasticStretchError> {
    validate_policy(policy)?;
    let validated_anchors = validate_anchors(policy, anchors)?;
    let mut segments = Vec::new();
    let mut cursor_src = 0_u64;
    let mut cursor_dst = 0_u64;
    let mut protected_anchor_count = 0_usize;

    for idx in 0..validated_anchors.len() {
        let anchor = validated_anchors[idx];
        let next_src = if idx + 1 < validated_anchors.len() {
            validated_anchors[idx + 1].source_frame
        } else {
            policy.source_total_frames
        };
        let next_dst = if idx + 1 < validated_anchors.len() {
            validated_anchors[idx + 1].target_frame
        } else {
            policy.target_total_frames
        };

        if anchor.source_frame > cursor_src {
            push_segment(
                policy,
                &mut segments,
                cursor_src,
                anchor.source_frame,
                cursor_dst,
                anchor.target_frame,
                false,
            )?;
            cursor_src = anchor.source_frame;
            cursor_dst = anchor.target_frame;
        }

        let span_src = next_src - anchor.source_frame;
        let span_dst = next_dst - anchor.target_frame;
        if policy.transient_mode != TransientProtectMode::Bypass && anchor.protect_window_frames > 0
        {
            if anchor.protect_window_frames >= span_src || anchor.protect_window_frames >= span_dst
            {
                return Err(ElasticStretchError::ProtectWindowExceedsSpan {
                    anchor_id: anchor.anchor_id,
                });
            }
            let protect_src = anchor.protect_window_frames;
            let protect_dst = match policy.transient_mode {
                TransientProtectMode::HardLock => protect_src,
                TransientProtectMode::SoftWindow => {
                    let linear_dst = protect_src as f64 * (span_dst as f64 / span_src as f64);
                    let blended =
                        protect_src as f64 * anchor.strength + linear_dst * (1.0 - anchor.strength);
                    let rounded = blended.round() as u64;
                    rounded.clamp(1, span_dst.saturating_sub(1))
                }
                TransientProtectMode::Bypass => protect_src,
            };
            let protect_src_end = anchor.source_frame + protect_src;
            let protect_dst_end = anchor.target_frame.checked_add(protect_dst).ok_or(
                ElasticStretchError::AnchorTargetOverflow {
                    anchor_id: anchor.anchor_id,
                },
            )?;
            push_segment(
                policy,
                &mut segments,
                anchor.source_frame,
                protect_src_end,
                anchor.target_frame,
                protect_dst_end,
                true,
            )?;
            protected_anchor_count += 1;
            cursor_src = protect_src_end;
            cursor_dst = protect_dst_end;
        }
    }

    if cursor_src < policy.source_total_frames {
        push_segment(
            policy,
            &mut segments,
            cursor_src,
            policy.source_total_frames,
            cursor_dst,
            policy.target_total_frames,
            false,
        )?;
    }

    let global_effective_ratio =
        policy.target_total_frames as f64 / policy.source_total_frames as f64;
    let effective_pitch_semitones = compute_effective_pitch_semitones(
        policy.algorithm,
        policy.pitch_mode,
        global_effective_ratio,
        policy.pitch_shift_semitones,
    );
    let warning_segment_count = segments.iter().filter(|seg| seg.quality_warning).count();

    Ok(ElasticStretchPlan {
        algorithm: policy.algorithm,
        pitch_mode: policy.pitch_mode,
        transient_mode: policy.transient_mode,
        total_source_frames: policy.source_total_frames,
        total_target_frames: policy.target_total_frames,
        global_effective_ratio,
        effective_pitch_semitones,
        protected_anchor_count,
        warning_segment_count,
        segments,
    })
}

pub fn map_source_frame_to_target(
    plan: &ElasticStretchPlan,
    source_frame: u64,
) -> Result<u64, ElasticStretchError> {
    if source_frame > plan.total_source_frames {
        return Err(ElasticStretchError::FrameMappingOutOfBounds {
            frame: source_frame,
            total_frames: plan.total_source_frames,
        });
    }
    if source_frame == plan.total_source_frames {
        return Ok(plan.total_target_frames);
    }
    for segment in &plan.segments {
        if source_frame >= segment.source_start_frame && source_frame < segment.source_end_frame {
            let offset = (source_frame - segment.source_start_frame) as f64;
            let mapped = segment.target_start_frame as f64 + offset * segment.stretch_ratio;
            return Ok(mapped.round() as u64);
        }
    }
    Ok(plan.total_target_frames)
}

pub fn map_target_frame_to_source(
    plan: &ElasticStretchPlan,
    target_frame: u64,
) -> Result<u64, ElasticStretchError> {
    if target_frame > plan.total_target_frames {
        return Err(ElasticStretchError::FrameMappingOutOfBounds {
            frame: target_frame,
            total_frames: plan.total_target_frames,
        });
    }
    if target_frame == plan.total_target_frames {
        return Ok(plan.total_source_frames);
    }
    for segment in &plan.segments {
        if target_frame >= segment.target_start_frame && target_frame < segment.target_end_frame {
            let offset = (target_frame - segment.target_start_frame) as f64;
            let mapped = segment.source_start_frame as f64 + offset / segment.stretch_ratio;
            return Ok(mapped.round() as u64);
        }
    }
    Ok(plan.total_source_frames)
}

pub fn estimate_max_transient_drift_frames(
    plan: &ElasticStretchPlan,
    anchors: &[TransientAnchor],
) -> u64 {
    let mut max_drift = 0_u64;
    for anchor in anchors {
        if let Ok(mapped) = map_source_frame_to_target(plan, anchor.source_frame) {
            let drift = mapped.abs_diff(anchor.target_frame);
            if drift > max_drift {
                max_drift = drift;
            }
        }
    }
    max_drift
}
