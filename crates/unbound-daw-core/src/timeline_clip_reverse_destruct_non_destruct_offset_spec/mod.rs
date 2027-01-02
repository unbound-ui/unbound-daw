use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MAX_CURVATURE_BPS: i32 = 10_000;
const MIN_CURVATURE_BPS: i32 = -10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipReverseMode {
    Forward,
    NonDestructiveReverse,
    DestructiveReverseBounce,
}

impl ClipReverseMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Forward => "正向播放",
            Self::NonDestructiveReverse => "非破坏性倒放",
            Self::DestructiveReverseBounce => "破坏性倒放渲染副本",
        }
    }

    pub fn is_reversed(&self) -> bool {
        matches!(
            self,
            Self::NonDestructiveReverse | Self::DestructiveReverseBounce
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeShape {
    Linear,
    EqualPower,
    Exponential,
    Logarithmic,
    SCurve,
}

impl FadeShape {
    pub fn mirrored(&self) -> Self {
        match self {
            Self::Linear => Self::Linear,
            Self::EqualPower => Self::EqualPower,
            Self::Exponential => Self::Exponential,
            Self::Logarithmic => Self::Logarithmic,
            Self::SCurve => Self::SCurve,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::EqualPower => "等功率",
            Self::Exponential => "指数",
            Self::Logarithmic => "对数",
            Self::SCurve => "S 曲线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeDirection {
    FadeIn,
    FadeOut,
}

impl FadeDirection {
    pub fn flipped(&self) -> Self {
        match self {
            Self::FadeIn => Self::FadeOut,
            Self::FadeOut => Self::FadeIn,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::FadeIn => "淡入",
            Self::FadeOut => "淡出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MirrorBoundaryPolicy {
    StrictReject,
    ClampToSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReverseClipError {
    InvalidSourceDuration {
        asset_id: String,
    },
    InvalidChannels {
        asset_id: String,
    },
    InvalidSampleRate {
        asset_id: String,
        sample_rate_hz: u32,
    },
    InvalidClipLength {
        clip_id: String,
    },
    SourceRangeOutOfBounds {
        clip_id: String,
        source_end: u64,
        source_total: u64,
    },
    OffsetOutOfRange {
        clip_id: String,
        offset: u64,
        max_allowed: u64,
    },
    AnchorOutOfRange {
        clip_id: String,
        anchor: u64,
        clip_length: u64,
    },
    FadeExceedsClipLength {
        clip_id: String,
        fade_in: u64,
        fade_out: u64,
        clip_length: u64,
    },
    InvalidFadeDirection {
        expected: FadeDirection,
        actual: FadeDirection,
    },
    InvalidFadeCurvature {
        curvature_bps: i32,
    },
    FrameOutOfFadeBounds {
        frame: u64,
        fade_length: u64,
    },
    FrameOutOfClipBounds {
        frame: u64,
        clip_length: u64,
    },
    SourceFrameNotCovered {
        source_frame: u64,
        source_start: u64,
        source_end: u64,
    },
    ClipNotFound {
        clip_id: String,
    },
    AssetNotFound {
        asset_id: String,
    },
    DuplicateClipId {
        clip_id: String,
    },
    DuplicateAssetId {
        asset_id: String,
    },
    AlreadyInTargetMode {
        clip_id: String,
        mode: ClipReverseMode,
    },
    TrimExceedsLength {
        clip_id: String,
        trim_frames: u64,
        clip_length: u64,
    },
    InvalidInterleavedBuffer {
        sample_count: usize,
        channels: usize,
    },
    ArithmeticOverflow {
        operation: &'static str,
    },
    ChecksumMismatch {
        asset_id: String,
        expected: u64,
        actual: u64,
    },
    EmptyBounceOutput {
        clip_id: String,
    },
    CannotUndo,
    CannotRedo,
}

impl fmt::Display for ReverseClipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSourceDuration { asset_id } => {
                write!(f, "源媒体「{asset_id}」总帧数必须大于零")
            }
            Self::InvalidChannels { asset_id } => {
                write!(f, "源媒体「{asset_id}」声道数必须大于零")
            }
            Self::InvalidSampleRate {
                asset_id,
                sample_rate_hz,
            } => {
                write!(
                    f,
                    "源媒体「{asset_id}」采样率 {sample_rate_hz} Hz 非法，必须大于零"
                )
            }
            Self::InvalidClipLength { clip_id } => {
                write!(f, "片段「{clip_id}」长度必须大于零")
            }
            Self::SourceRangeOutOfBounds {
                clip_id,
                source_end,
                source_total,
            } => {
                write!(
                    f,
                    "片段「{clip_id}」源结束位置 {source_end} 超出源媒体总帧数 {source_total}"
                )
            }
            Self::OffsetOutOfRange {
                clip_id,
                offset,
                max_allowed,
            } => {
                write!(
                    f,
                    "片段「{clip_id}」偏移量 {offset} 超出允许上限 {max_allowed}"
                )
            }
            Self::AnchorOutOfRange {
                clip_id,
                anchor,
                clip_length,
            } => {
                write!(
                    f,
                    "片段「{clip_id}」锚点偏移 {anchor} 超出片段长度 {clip_length}"
                )
            }
            Self::FadeExceedsClipLength {
                clip_id,
                fade_in,
                fade_out,
                clip_length,
            } => {
                write!(
                    f,
                    "片段「{clip_id}」淡入({fade_in})与淡出({fade_out})总长度超出片段长度({clip_length})"
                )
            }
            Self::InvalidFadeDirection { expected, actual } => {
                write!(
                    f,
                    "淡入淡出方向不匹配：期望{}，实际为{}",
                    expected.label_zh(),
                    actual.label_zh()
                )
            }
            Self::InvalidFadeCurvature { curvature_bps } => {
                write!(
                    f,
                    "淡入淡出曲率 {curvature_bps} bps 超出合法范围 [{MIN_CURVATURE_BPS}, {MAX_CURVATURE_BPS}]"
                )
            }
            Self::FrameOutOfFadeBounds { frame, fade_length } => {
                write!(f, "帧索引 {frame} 超出淡变长度 {fade_length}")
            }
            Self::FrameOutOfClipBounds { frame, clip_length } => {
                write!(f, "帧索引 {frame} 超出片段长度 {clip_length}")
            }
            Self::SourceFrameNotCovered {
                source_frame,
                source_start,
                source_end,
            } => {
                write!(
                    f,
                    "源帧索引 {source_frame} 不在片段覆盖区间 [{source_start}, {source_end}) 内"
                )
            }
            Self::ClipNotFound { clip_id } => {
                write!(f, "未找到指定片段「{clip_id}」")
            }
            Self::AssetNotFound { asset_id } => {
                write!(f, "未找到指定源媒体「{asset_id}」")
            }
            Self::DuplicateClipId { clip_id } => {
                write!(f, "片段标识「{clip_id}」已存在")
            }
            Self::DuplicateAssetId { asset_id } => {
                write!(f, "源媒体标识「{asset_id}」已存在")
            }
            Self::AlreadyInTargetMode { clip_id, mode } => {
                write!(f, "片段「{clip_id}」已处于{}状态", mode.label_zh())
            }
            Self::TrimExceedsLength {
                clip_id,
                trim_frames,
                clip_length,
            } => {
                write!(
                    f,
                    "片段「{clip_id}」修剪帧数 {trim_frames} 必须小于片段当前长度 {clip_length}"
                )
            }
            Self::InvalidInterleavedBuffer {
                sample_count,
                channels,
            } => {
                write!(
                    f,
                    "交错音频采样数 {sample_count} 与声道数 {channels} 不整除或声道数为零"
                )
            }
            Self::ArithmeticOverflow { operation } => {
                write!(f, "执行「{operation}」时发生整数溢出")
            }
            Self::ChecksumMismatch {
                asset_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "源媒体「{asset_id}」校验和不匹配：期望 {expected:#x}，实际 {actual:#x}"
                )
            }
            Self::EmptyBounceOutput { clip_id } => {
                write!(f, "片段「{clip_id}」破坏性倒放渲染输出为空")
            }
            Self::CannotUndo => write!(f, "当前没有可撤销的倒放操作"),
            Self::CannotRedo => write!(f, "当前没有可重做的倒放操作"),
        }
    }
}

impl Error for ReverseClipError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FadeEnvelope {
    pub length_frames: u64,
    pub shape: FadeShape,
    pub curvature_bps: i32,
    pub direction: FadeDirection,
}

impl FadeEnvelope {
    pub fn new(
        length_frames: u64,
        shape: FadeShape,
        curvature_bps: i32,
        direction: FadeDirection,
    ) -> Result<Self, ReverseClipError> {
        if !(MIN_CURVATURE_BPS..=MAX_CURVATURE_BPS).contains(&curvature_bps) {
            return Err(ReverseClipError::InvalidFadeCurvature { curvature_bps });
        }
        Ok(Self {
            length_frames,
            shape,
            curvature_bps,
            direction,
        })
    }

    pub fn mirrored(&self) -> Self {
        Self {
            length_frames: self.length_frames,
            shape: self.shape.mirrored(),
            curvature_bps: self.curvature_bps.saturating_neg(),
            direction: self.direction.flipped(),
        }
    }

    pub fn gain_at(&self, frame_in_fade: u64) -> Result<f64, ReverseClipError> {
        if self.length_frames == 0 {
            return Ok(1.0);
        }
        if frame_in_fade >= self.length_frames {
            return Err(ReverseClipError::FrameOutOfFadeBounds {
                frame: frame_in_fade,
                fade_length: self.length_frames,
            });
        }
        let t_raw = if self.length_frames == 1 {
            0.5
        } else {
            (frame_in_fade as f64) / ((self.length_frames - 1) as f64)
        };
        let t = match self.direction {
            FadeDirection::FadeIn => t_raw,
            FadeDirection::FadeOut => 1.0 - t_raw,
        };
        let base_gain = evaluate_fade_shape(t, self.shape);
        let applied = apply_curvature(base_gain, self.curvature_bps, self.direction);
        Ok(applied.clamp(0.0, 1.0))
    }
}

fn evaluate_fade_shape(t: f64, shape: FadeShape) -> f64 {
    let clamped = t.clamp(0.0, 1.0);
    match shape {
        FadeShape::Linear => clamped,
        FadeShape::EqualPower => (clamped * core::f64::consts::FRAC_PI_2).sin(),
        FadeShape::Exponential => clamped * clamped,
        FadeShape::Logarithmic => {
            let inv = 1.0 - clamped;
            1.0 - inv * inv
        }
        FadeShape::SCurve => clamped * clamped * (3.0 - 2.0 * clamped),
    }
}

fn apply_curvature(base_gain: f64, curvature_bps: i32, direction: FadeDirection) -> f64 {
    if curvature_bps == 0 {
        return base_gain;
    }
    let normalized = (curvature_bps as f64) / (MAX_CURVATURE_BPS as f64);
    let effective = match direction {
        FadeDirection::FadeIn => normalized,
        FadeDirection::FadeOut => -normalized,
    };
    let exponent = 2.0_f64.powf(effective);
    base_gain.clamp(0.0, 1.0).powf(exponent)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipFades {
    pub fade_in: FadeEnvelope,
    pub fade_out: FadeEnvelope,
}

impl ClipFades {
    pub fn new(fade_in: FadeEnvelope, fade_out: FadeEnvelope) -> Result<Self, ReverseClipError> {
        if fade_in.direction != FadeDirection::FadeIn {
            return Err(ReverseClipError::InvalidFadeDirection {
                expected: FadeDirection::FadeIn,
                actual: fade_in.direction,
            });
        }
        if fade_out.direction != FadeDirection::FadeOut {
            return Err(ReverseClipError::InvalidFadeDirection {
                expected: FadeDirection::FadeOut,
                actual: fade_out.direction,
            });
        }
        Ok(Self { fade_in, fade_out })
    }

    pub fn validate(&self, clip_id: &str, clip_length_frames: u64) -> Result<(), ReverseClipError> {
        let total = self
            .fade_in
            .length_frames
            .checked_add(self.fade_out.length_frames)
            .ok_or(ReverseClipError::ArithmeticOverflow {
                operation: "淡入淡出长度相加",
            })?;
        if total > clip_length_frames {
            return Err(ReverseClipError::FadeExceedsClipLength {
                clip_id: clip_id.to_owned(),
                fade_in: self.fade_in.length_frames,
                fade_out: self.fade_out.length_frames,
                clip_length: clip_length_frames,
            });
        }
        Ok(())
    }

    pub fn symmetric_flip(&self) -> Self {
        Self {
            fade_in: self.fade_out.mirrored(),
            fade_out: self.fade_in.mirrored(),
        }
    }

    pub fn gain_at_clip_frame(
        &self,
        clip_frame: u64,
        clip_length_frames: u64,
    ) -> Result<f64, ReverseClipError> {
        if clip_frame >= clip_length_frames {
            return Err(ReverseClipError::FrameOutOfClipBounds {
                frame: clip_frame,
                clip_length: clip_length_frames,
            });
        }
        let mut gain = 1.0_f64;
        if self.fade_in.length_frames > 0 && clip_frame < self.fade_in.length_frames {
            gain *= self.fade_in.gain_at(clip_frame)?;
        }
        if self.fade_out.length_frames > 0 {
            let fade_out_start = clip_length_frames.saturating_sub(self.fade_out.length_frames);
            if clip_frame >= fade_out_start {
                let local = clip_frame - fade_out_start;
                gain *= self.fade_out.gain_at(local)?;
            }
        }
        Ok(gain.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceAssetRef {
    pub asset_id: String,
    pub total_frames: u64,
    pub channels: u16,
    pub sample_rate_hz: u32,
    pub content_checksum: u64,
}

impl SourceAssetRef {
    pub fn validate(&self) -> Result<(), ReverseClipError> {
        if self.total_frames == 0 {
            return Err(ReverseClipError::InvalidSourceDuration {
                asset_id: self.asset_id.clone(),
            });
        }
        if self.channels == 0 {
            return Err(ReverseClipError::InvalidChannels {
                asset_id: self.asset_id.clone(),
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(ReverseClipError::InvalidSampleRate {
                asset_id: self.asset_id.clone(),
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipWindowSpec {
    pub clip_id: String,
    pub asset_id: String,
    pub timeline_start_frame: u64,
    pub source_offset_frames: u64,
    pub length_frames: u64,
    pub anchor_offset_frames: u64,
    pub reverse_mode: ClipReverseMode,
    pub fades: ClipFades,
}

impl ClipWindowSpec {
    pub fn validate(&self, source_total_frames: u64) -> Result<(), ReverseClipError> {
        if self.length_frames == 0 {
            return Err(ReverseClipError::InvalidClipLength {
                clip_id: self.clip_id.clone(),
            });
        }
        let source_end = self
            .source_offset_frames
            .checked_add(self.length_frames)
            .ok_or(ReverseClipError::ArithmeticOverflow {
                operation: "源偏移与片段长度相加",
            })?;
        if source_end > source_total_frames {
            return Err(ReverseClipError::SourceRangeOutOfBounds {
                clip_id: self.clip_id.clone(),
                source_end,
                source_total: source_total_frames,
            });
        }
        if self.anchor_offset_frames > self.length_frames {
            return Err(ReverseClipError::AnchorOutOfRange {
                clip_id: self.clip_id.clone(),
                anchor: self.anchor_offset_frames,
                clip_length: self.length_frames,
            });
        }
        self.fades.validate(&self.clip_id, self.length_frames)?;
        Ok(())
    }

    pub fn timeline_end_frame(&self) -> Result<u64, ReverseClipError> {
        self.timeline_start_frame
            .checked_add(self.length_frames)
            .ok_or(ReverseClipError::ArithmeticOverflow {
                operation: "时间轴起点与片段长度相加",
            })
    }

    pub fn map_clip_frame_to_source(
        &self,
        clip_frame: u64,
        source_total_frames: u64,
    ) -> Result<u64, ReverseClipError> {
        if clip_frame >= self.length_frames {
            return Err(ReverseClipError::FrameOutOfClipBounds {
                frame: clip_frame,
                clip_length: self.length_frames,
            });
        }
        match self.reverse_mode {
            ClipReverseMode::Forward => Ok(self.source_offset_frames + clip_frame),
            ClipReverseMode::NonDestructiveReverse => {
                let end_from_tail = self.source_offset_frames.checked_add(clip_frame).ok_or(
                    ReverseClipError::ArithmeticOverflow {
                        operation: "倒放源帧偏移相加",
                    },
                )?;
                if end_from_tail >= source_total_frames {
                    return Err(ReverseClipError::SourceRangeOutOfBounds {
                        clip_id: self.clip_id.clone(),
                        source_end: end_from_tail.saturating_add(1),
                        source_total: source_total_frames,
                    });
                }
                Ok(source_total_frames - 1 - end_from_tail)
            }
            ClipReverseMode::DestructiveReverseBounce => Ok(clip_frame),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirroredOffsetMap {
    pub source_total_frames: u64,
    pub clip_length_frames: u64,
    pub forward_source_start: u64,
    pub forward_source_end: u64,
    pub mirrored_source_offset: u64,
    pub original_anchor_offset: u64,
    pub mirrored_anchor_offset: u64,
}

impl MirroredOffsetMap {
    pub fn compute(
        clip_id: &str,
        source_total_frames: u64,
        source_offset_frames: u64,
        clip_length_frames: u64,
        anchor_offset_frames: u64,
        policy: MirrorBoundaryPolicy,
    ) -> Result<Self, ReverseClipError> {
        if clip_length_frames == 0 {
            return Err(ReverseClipError::InvalidClipLength {
                clip_id: clip_id.to_owned(),
            });
        }
        if clip_length_frames > source_total_frames {
            return Err(ReverseClipError::SourceRangeOutOfBounds {
                clip_id: clip_id.to_owned(),
                source_end: clip_length_frames,
                source_total: source_total_frames,
            });
        }
        let max_offset = source_total_frames - clip_length_frames;
        let effective_offset = match policy {
            MirrorBoundaryPolicy::StrictReject => {
                if source_offset_frames > max_offset {
                    return Err(ReverseClipError::OffsetOutOfRange {
                        clip_id: clip_id.to_owned(),
                        offset: source_offset_frames,
                        max_allowed: max_offset,
                    });
                }
                source_offset_frames
            }
            MirrorBoundaryPolicy::ClampToSource => source_offset_frames.min(max_offset),
        };
        let forward_source_end = effective_offset.checked_add(clip_length_frames).ok_or(
            ReverseClipError::ArithmeticOverflow {
                operation: "源偏移与长度求和",
            },
        )?;
        let mirrored_source_offset = source_total_frames - forward_source_end;
        let effective_anchor = match policy {
            MirrorBoundaryPolicy::StrictReject => {
                if anchor_offset_frames > clip_length_frames {
                    return Err(ReverseClipError::AnchorOutOfRange {
                        clip_id: clip_id.to_owned(),
                        anchor: anchor_offset_frames,
                        clip_length: clip_length_frames,
                    });
                }
                anchor_offset_frames
            }
            MirrorBoundaryPolicy::ClampToSource => anchor_offset_frames.min(clip_length_frames),
        };
        let mirrored_anchor_offset = clip_length_frames - effective_anchor;
        Ok(Self {
            source_total_frames,
            clip_length_frames,
            forward_source_start: effective_offset,
            forward_source_end,
            mirrored_source_offset,
            original_anchor_offset: effective_anchor,
            mirrored_anchor_offset,
        })
    }

    pub fn map_clip_frame_to_source(
        &self,
        clip_frame: u64,
        mode: ClipReverseMode,
    ) -> Result<u64, ReverseClipError> {
        if clip_frame >= self.clip_length_frames {
            return Err(ReverseClipError::FrameOutOfClipBounds {
                frame: clip_frame,
                clip_length: self.clip_length_frames,
            });
        }
        match mode {
            ClipReverseMode::Forward => Ok(self.forward_source_start + clip_frame),
            ClipReverseMode::NonDestructiveReverse => {
                Ok(self.forward_source_start + (self.clip_length_frames - 1 - clip_frame))
            }
            ClipReverseMode::DestructiveReverseBounce => Ok(clip_frame),
        }
    }

    pub fn map_source_frame_to_clip(
        &self,
        source_frame: u64,
        mode: ClipReverseMode,
    ) -> Result<u64, ReverseClipError> {
        if source_frame < self.forward_source_start || source_frame >= self.forward_source_end {
            return Err(ReverseClipError::SourceFrameNotCovered {
                source_frame,
                source_start: self.forward_source_start,
                source_end: self.forward_source_end,
            });
        }
        let local = source_frame - self.forward_source_start;
        match mode {
            ClipReverseMode::Forward => Ok(local),
            ClipReverseMode::NonDestructiveReverse => Ok(self.clip_length_frames - 1 - local),
            ClipReverseMode::DestructiveReverseBounce => Ok(self.clip_length_frames - 1 - local),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestructiveBouncePlan {
    pub clip_id: String,
    pub original_asset_id: String,
    pub original_checksum: u64,
    pub bounced_asset_id: String,
    pub bounced_total_frames: u64,
    pub source_slice_start: u64,
    pub source_slice_end: u64,
    pub channels: u16,
    pub sample_rate_hz: u32,
    pub estimated_f32_bytes: u64,
}

pub fn reverse_interleaved_frames(
    samples: &[f32],
    channels: usize,
) -> Result<Vec<f32>, ReverseClipError> {
    if channels == 0 || !samples.len().is_multiple_of(channels) {
        return Err(ReverseClipError::InvalidInterleavedBuffer {
            sample_count: samples.len(),
            channels,
        });
    }
    let frame_count = samples.len() / channels;
    let mut output = Vec::with_capacity(samples.len());
    for rev_idx in (0..frame_count).rev() {
        let start = rev_idx * channels;
        let end = start + channels;
        output.extend_from_slice(&samples[start..end]);
    }
    Ok(output)
}

pub fn compute_samples_fnv1a(samples: &[f32]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for sample in samples {
        for byte in sample.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    hash
}

fn fnv1a_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReverseAuditRecord {
    pub sequence: u64,
    pub clip_id: String,
    pub action_zh: String,
    pub previous_mode: ClipReverseMode,
    pub next_mode: ClipReverseMode,
    pub previous_source_offset: u64,
    pub next_source_offset: u64,
    pub fade_in_length: u64,
    pub fade_out_length: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ClipSnapshot {
    clip_id: String,
    previous_spec: ClipWindowSpec,
    next_spec: ClipWindowSpec,
    action_zh: String,
}

#[derive(Debug, Clone, Default)]
pub struct ReverseClipRegistry {
    assets: BTreeMap<String, SourceAssetRef>,
    clips: BTreeMap<String, ClipWindowSpec>,
    reversed_clip_ids: BTreeSet<String>,
    undo_stack: Vec<ClipSnapshot>,
    redo_stack: Vec<ClipSnapshot>,
    audit_log: Vec<ReverseAuditRecord>,
    next_sequence: u64,
}

impl ReverseClipRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_asset(&mut self, asset: SourceAssetRef) -> Result<(), ReverseClipError> {
        asset.validate()?;
        if self.assets.contains_key(&asset.asset_id) {
            return Err(ReverseClipError::DuplicateAssetId {
                asset_id: asset.asset_id,
            });
        }
        self.assets.insert(asset.asset_id.clone(), asset);
        Ok(())
    }

    pub fn register_clip(&mut self, spec: ClipWindowSpec) -> Result<(), ReverseClipError> {
        let asset =
            self.assets
                .get(&spec.asset_id)
                .ok_or_else(|| ReverseClipError::AssetNotFound {
                    asset_id: spec.asset_id.clone(),
                })?;
        spec.validate(asset.total_frames)?;
        if self.clips.contains_key(&spec.clip_id) {
            return Err(ReverseClipError::DuplicateClipId {
                clip_id: spec.clip_id,
            });
        }
        if spec.reverse_mode.is_reversed() {
            self.reversed_clip_ids.insert(spec.clip_id.clone());
        }
        self.clips.insert(spec.clip_id.clone(), spec);
        Ok(())
    }

    pub fn get_clip(&self, clip_id: &str) -> Result<&ClipWindowSpec, ReverseClipError> {
        self.clips
            .get(clip_id)
            .ok_or_else(|| ReverseClipError::ClipNotFound {
                clip_id: clip_id.to_owned(),
            })
    }

    pub fn get_asset(&self, asset_id: &str) -> Result<&SourceAssetRef, ReverseClipError> {
        self.assets
            .get(asset_id)
            .ok_or_else(|| ReverseClipError::AssetNotFound {
                asset_id: asset_id.to_owned(),
            })
    }

    pub fn reversed_clip_ids(&self) -> &BTreeSet<String> {
        &self.reversed_clip_ids
    }

    pub fn audit_log(&self) -> &[ReverseAuditRecord] {
        &self.audit_log
    }

    pub fn toggle_non_destructive_reverse(
        &mut self,
        clip_id: &str,
        policy: MirrorBoundaryPolicy,
    ) -> Result<MirroredOffsetMap, ReverseClipError> {
        let current = self.get_clip(clip_id)?.clone();
        let asset = self.get_asset(&current.asset_id)?.clone();
        let map = MirroredOffsetMap::compute(
            &current.clip_id,
            asset.total_frames,
            current.source_offset_frames,
            current.length_frames,
            current.anchor_offset_frames,
            policy,
        )?;
        let next_mode = match current.reverse_mode {
            ClipReverseMode::Forward => ClipReverseMode::NonDestructiveReverse,
            ClipReverseMode::NonDestructiveReverse => ClipReverseMode::Forward,
            ClipReverseMode::DestructiveReverseBounce => {
                return Err(ReverseClipError::AlreadyInTargetMode {
                    clip_id: current.clip_id,
                    mode: ClipReverseMode::DestructiveReverseBounce,
                });
            }
        };
        let mut next = current.clone();
        next.reverse_mode = next_mode;
        next.source_offset_frames = map.mirrored_source_offset;
        next.anchor_offset_frames = map.mirrored_anchor_offset;
        next.fades = current.fades.symmetric_flip();
        let action_zh = match next_mode {
            ClipReverseMode::NonDestructiveReverse => "切换为非破坏性倒放并镜像偏移与淡变",
            ClipReverseMode::Forward => "还原为正向播放并恢复源偏移与淡变",
            ClipReverseMode::DestructiveReverseBounce => "破坏性倒放渲染副本",
        };
        self.apply_transition(current, next, action_zh);
        Ok(map)
    }

    pub fn trim_clip_start(
        &mut self,
        clip_id: &str,
        trim_frames: u64,
    ) -> Result<ClipWindowSpec, ReverseClipError> {
        let current = self.get_clip(clip_id)?.clone();
        if trim_frames >= current.length_frames {
            return Err(ReverseClipError::TrimExceedsLength {
                clip_id: current.clip_id,
                trim_frames,
                clip_length: current.length_frames,
            });
        }
        let mut next = current.clone();
        next.timeline_start_frame = current
            .timeline_start_frame
            .checked_add(trim_frames)
            .ok_or(ReverseClipError::ArithmeticOverflow {
                operation: "时间轴起点推进",
            })?;
        next.length_frames = current.length_frames - trim_frames;
        next.source_offset_frames = current
            .source_offset_frames
            .checked_add(trim_frames)
            .ok_or(ReverseClipError::ArithmeticOverflow {
                operation: "修剪起点源偏移推进",
            })?;
        let max_fade_in = next.fades.fade_in.length_frames.min(next.length_frames);
        let max_fade_out = next
            .fades
            .fade_out
            .length_frames
            .min(next.length_frames.saturating_sub(max_fade_in));
        next.fades.fade_in.length_frames = max_fade_in;
        next.fades.fade_out.length_frames = max_fade_out;
        next.anchor_offset_frames = current
            .anchor_offset_frames
            .saturating_sub(trim_frames)
            .min(next.length_frames);
        let asset = self.get_asset(&current.asset_id)?;
        next.validate(asset.total_frames)?;
        self.apply_transition(current, next.clone(), "修剪片段起点并保持倒放偏移一致");
        Ok(next)
    }

    pub fn trim_clip_end(
        &mut self,
        clip_id: &str,
        trim_frames: u64,
    ) -> Result<ClipWindowSpec, ReverseClipError> {
        let current = self.get_clip(clip_id)?.clone();
        if trim_frames >= current.length_frames {
            return Err(ReverseClipError::TrimExceedsLength {
                clip_id: current.clip_id,
                trim_frames,
                clip_length: current.length_frames,
            });
        }
        let mut next = current.clone();
        next.length_frames = current.length_frames - trim_frames;
        let max_fade_out = next.fades.fade_out.length_frames.min(next.length_frames);
        let max_fade_in = next
            .fades
            .fade_in
            .length_frames
            .min(next.length_frames.saturating_sub(max_fade_out));
        next.fades.fade_in.length_frames = max_fade_in;
        next.fades.fade_out.length_frames = max_fade_out;
        next.anchor_offset_frames = current.anchor_offset_frames.min(next.length_frames);
        let asset = self.get_asset(&current.asset_id)?;
        next.validate(asset.total_frames)?;
        self.apply_transition(current, next.clone(), "修剪片段终点并保持倒放偏移一致");
        Ok(next)
    }

    pub fn plan_destructive_bounce(
        &self,
        clip_id: &str,
    ) -> Result<DestructiveBouncePlan, ReverseClipError> {
        let clip = self.get_clip(clip_id)?;
        let asset = self.get_asset(&clip.asset_id)?;
        let (slice_start, slice_end) = match clip.reverse_mode {
            ClipReverseMode::NonDestructiveReverse => {
                let tail_end = clip
                    .source_offset_frames
                    .checked_add(clip.length_frames)
                    .ok_or(ReverseClipError::ArithmeticOverflow {
                        operation: "倒放渲染切片计算",
                    })?;
                let start = asset.total_frames.saturating_sub(tail_end);
                (start, start + clip.length_frames)
            }
            ClipReverseMode::Forward | ClipReverseMode::DestructiveReverseBounce => {
                let end = clip
                    .source_offset_frames
                    .checked_add(clip.length_frames)
                    .ok_or(ReverseClipError::ArithmeticOverflow {
                        operation: "渲染切片终点计算",
                    })?;
                (clip.source_offset_frames, end)
            }
        };
        let estimated_f32_bytes = clip
            .length_frames
            .checked_mul(u64::from(asset.channels))
            .and_then(|v| v.checked_mul(4))
            .ok_or(ReverseClipError::ArithmeticOverflow {
                operation: "倒放渲染字节估算",
            })?;
        let tag_input = format!(
            "{}:{}:{}:{}:{}",
            clip.clip_id, asset.asset_id, slice_start, slice_end, asset.content_checksum
        );
        let hash = fnv1a_bytes(tag_input.as_bytes());
        Ok(DestructiveBouncePlan {
            clip_id: clip.clip_id.clone(),
            original_asset_id: asset.asset_id.clone(),
            original_checksum: asset.content_checksum,
            bounced_asset_id: format!("{}_rev_{hash:016x}", asset.asset_id),
            bounced_total_frames: clip.length_frames,
            source_slice_start: slice_start,
            source_slice_end: slice_end,
            channels: asset.channels,
            sample_rate_hz: asset.sample_rate_hz,
            estimated_f32_bytes,
        })
    }

    pub fn batch_toggle_reverse(
        &mut self,
        clip_ids: &[&str],
        policy: MirrorBoundaryPolicy,
    ) -> Result<BTreeMap<String, MirroredOffsetMap>, ReverseClipError> {
        let mut results = BTreeMap::new();
        for clip_id in clip_ids {
            let map = self.toggle_non_destructive_reverse(clip_id, policy)?;
            results.insert((*clip_id).to_owned(), map);
        }
        Ok(results)
    }

    pub fn undo(&mut self) -> Result<ReverseAuditRecord, ReverseClipError> {
        let snapshot = self.undo_stack.pop().ok_or(ReverseClipError::CannotUndo)?;
        let restored = snapshot.previous_spec.clone();
        let current = snapshot.next_spec.clone();
        self.clips
            .insert(restored.clip_id.clone(), restored.clone());
        self.sync_reversed_set(&restored);
        let record = self.push_audit(
            &restored.clip_id,
            &format!("撤销：{}", snapshot.action_zh),
            current.reverse_mode,
            restored.reverse_mode,
            current.source_offset_frames,
            restored.source_offset_frames,
            restored.fades.fade_in.length_frames,
            restored.fades.fade_out.length_frames,
        );
        self.redo_stack.push(snapshot);
        Ok(record)
    }

    pub fn redo(&mut self) -> Result<ReverseAuditRecord, ReverseClipError> {
        let snapshot = self.redo_stack.pop().ok_or(ReverseClipError::CannotRedo)?;
        let previous = snapshot.previous_spec.clone();
        let reapplied = snapshot.next_spec.clone();
        self.clips
            .insert(reapplied.clip_id.clone(), reapplied.clone());
        self.sync_reversed_set(&reapplied);
        let record = self.push_audit(
            &reapplied.clip_id,
            &format!("重做：{}", snapshot.action_zh),
            previous.reverse_mode,
            reapplied.reverse_mode,
            previous.source_offset_frames,
            reapplied.source_offset_frames,
            reapplied.fades.fade_in.length_frames,
            reapplied.fades.fade_out.length_frames,
        );
        self.undo_stack.push(snapshot);
        Ok(record)
    }

    pub fn summary_counts_by_mode(&self) -> BTreeMap<&'static str, usize> {
        let mut counts = BTreeMap::new();
        counts.insert(ClipReverseMode::Forward.label_zh(), 0);
        counts.insert(ClipReverseMode::NonDestructiveReverse.label_zh(), 0);
        counts.insert(ClipReverseMode::DestructiveReverseBounce.label_zh(), 0);
        for spec in self.clips.values() {
            let entry = counts.entry(spec.reverse_mode.label_zh()).or_insert(0);
            *entry += 1;
        }
        counts
    }

    fn apply_transition(
        &mut self,
        previous_spec: ClipWindowSpec,
        next_spec: ClipWindowSpec,
        action_zh: &str,
    ) {
        self.clips
            .insert(next_spec.clip_id.clone(), next_spec.clone());
        self.sync_reversed_set(&next_spec);
        self.redo_stack.clear();
        self.push_audit(
            &next_spec.clip_id,
            action_zh,
            previous_spec.reverse_mode,
            next_spec.reverse_mode,
            previous_spec.source_offset_frames,
            next_spec.source_offset_frames,
            next_spec.fades.fade_in.length_frames,
            next_spec.fades.fade_out.length_frames,
        );
        self.undo_stack.push(ClipSnapshot {
            clip_id: next_spec.clip_id.clone(),
            previous_spec,
            next_spec,
            action_zh: action_zh.to_owned(),
        });
    }

    fn sync_reversed_set(&mut self, spec: &ClipWindowSpec) {
        if spec.reverse_mode.is_reversed() {
            self.reversed_clip_ids.insert(spec.clip_id.clone());
        } else {
            self.reversed_clip_ids.remove(&spec.clip_id);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_audit(
        &mut self,
        clip_id: &str,
        action_zh: &str,
        previous_mode: ClipReverseMode,
        next_mode: ClipReverseMode,
        previous_source_offset: u64,
        next_source_offset: u64,
        fade_in_length: u64,
        fade_out_length: u64,
    ) -> ReverseAuditRecord {
        self.next_sequence += 1;
        let record = ReverseAuditRecord {
            sequence: self.next_sequence,
            clip_id: clip_id.to_owned(),
            action_zh: action_zh.to_owned(),
            previous_mode,
            next_mode,
            previous_source_offset,
            next_source_offset,
            fade_in_length,
            fade_out_length,
        };
        self.audit_log.push(record.clone());
        record
    }
}

#[cfg(test)]
mod tests;
