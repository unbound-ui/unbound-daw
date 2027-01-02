use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimelineClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SourceAssetId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AudioClipPlaybackOrientation {
    #[default]
    Forward,
    Reversed,
}

impl AudioClipPlaybackOrientation {
    pub fn flipped(self) -> Self {
        match self {
            Self::Forward => Self::Reversed,
            Self::Reversed => Self::Forward,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Forward => "正放",
            Self::Reversed => "倒放",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum FadeCurveKind {
    #[default]
    Linear,
    EqualPower,
    Logarithmic,
    Exponential,
    SCurve,
    CustomCubic {
        cp1_x: f64,
        cp1_y: f64,
        cp2_x: f64,
        cp2_y: f64,
    },
}

impl FadeCurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::EqualPower => "等功率",
            Self::Logarithmic => "对数",
            Self::Exponential => "指数",
            Self::SCurve => "S形曲线",
            Self::CustomCubic { .. } => "自定义三次贝塞尔",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeSegmentSpec {
    pub duration_frames: u64,
    pub curve: FadeCurveKind,
    pub shape_curvature: f64,
    pub gain_floor_db: f64,
}

impl Default for FadeSegmentSpec {
    fn default() -> Self {
        Self {
            duration_frames: 0,
            curve: FadeCurveKind::EqualPower,
            shape_curvature: 0.0,
            gain_floor_db: -96.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceRangeFrames {
    pub start_frame: u64,
    pub end_frame: u64,
    pub asset_total_frames: u64,
}

impl SourceRangeFrames {
    pub fn span_len(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn pre_handle_frames(&self) -> u64 {
        self.start_frame
    }

    pub fn post_handle_frames(&self) -> u64 {
        self.asset_total_frames.saturating_sub(self.end_frame)
    }

    pub fn validate(&self) -> Result<(), ReverseFadeMirrorError> {
        if self.start_frame >= self.end_frame || self.end_frame > self.asset_total_frames {
            return Err(ReverseFadeMirrorError::InvalidSourceRange {
                start_frame: self.start_frame,
                end_frame: self.end_frame,
                asset_total_frames: self.asset_total_frames,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioClipReverseSpec {
    pub clip_id: TimelineClipId,
    pub asset_id: SourceAssetId,
    pub timeline_start_frame: u64,
    pub timeline_duration_frames: u64,
    pub playback_rate: f64,
    pub orientation: AudioClipPlaybackOrientation,
    pub source_range: SourceRangeFrames,
    pub fade_in: FadeSegmentSpec,
    pub fade_out: FadeSegmentSpec,
    pub preserve_fade_envelope_shape: bool,
    pub zero_cross_guard: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ReverseFadeMirrorError {
    EmptyClipDuration,
    InvalidSourceRange {
        start_frame: u64,
        end_frame: u64,
        asset_total_frames: u64,
    },
    InvalidPlaybackRate,
    FadeOverlapOverflow {
        fade_in_frames: u64,
        fade_out_frames: u64,
        clip_duration: u64,
    },
    InvalidFadeDuration {
        direction_label: &'static str,
        requested: u64,
        clip_duration: u64,
    },
    NonFiniteFadeParameter,
    InvalidCurvatureRange,
    InvalidGainFloorDb,
    InvalidCustomCubicControlPoint,
    FrameOutOfClipRange {
        frame_offset: u64,
        clip_duration: u64,
    },
    InvalidSampleCount,
    InvalidTolerance,
    ClipNotFound(u64),
    DuplicateClipId(u64),
    NothingToUndo,
    NothingToRedo,
    ZeroHistoryDepth,
}

impl fmt::Display for ReverseFadeMirrorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClipDuration => write!(f, "时间线音频片段时长必须大于零"),
            Self::InvalidSourceRange {
                start_frame,
                end_frame,
                asset_total_frames,
            } => write!(
                f,
                "源区间无效：起始帧 {start_frame}、结束帧 {end_frame}、素材总帧数 {asset_total_frames}"
            ),
            Self::InvalidPlaybackRate => write!(f, "播放速率必须为有限正数"),
            Self::FadeOverlapOverflow {
                fade_in_frames,
                fade_out_frames,
                clip_duration,
            } => write!(
                f,
                "淡入淡出总时长越界：淡入 {fade_in_frames} 帧与淡出 {fade_out_frames} 帧之和超过片段时长 {clip_duration} 帧"
            ),
            Self::InvalidFadeDuration {
                direction_label,
                requested,
                clip_duration,
            } => write!(
                f,
                "{direction_label}时长无效：请求 {requested} 帧超过片段时长 {clip_duration} 帧"
            ),
            Self::NonFiniteFadeParameter => write!(f, "淡化参数包含非有限数值"),
            Self::InvalidCurvatureRange => write!(f, "淡化曲率必须位于 [-1.0, 1.0] 范围内"),
            Self::InvalidGainFloorDb => write!(f, "淡化底噪增益必须为不大于零的有限分贝值"),
            Self::InvalidCustomCubicControlPoint => {
                write!(f, "自定义三次贝塞尔控制点必须全部位于 [0.0, 1.0] 范围内")
            }
            Self::FrameOutOfClipRange {
                frame_offset,
                clip_duration,
            } => write!(
                f,
                "片段内帧偏移越界：偏移 {frame_offset} 不小于片段时长 {clip_duration}"
            ),
            Self::InvalidSampleCount => write!(f, "对称性采样点数必须至少为 2"),
            Self::InvalidTolerance => write!(f, "对称性误差容限必须为有限非负数"),
            Self::ClipNotFound(id) => write!(f, "未找到音频片段：{id}"),
            Self::DuplicateClipId(id) => write!(f, "音频片段编号已存在：{id}"),
            Self::NothingToUndo => write!(f, "撤销栈已空，无可撤销操作"),
            Self::NothingToRedo => write!(f, "重做栈已空，无可重做操作"),
            Self::ZeroHistoryDepth => write!(f, "撤销历史深度上限必须大于零"),
        }
    }
}

impl Error for ReverseFadeMirrorError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ReverseMappingReport {
    pub clip_id: TimelineClipId,
    pub previous_orientation: AudioClipPlaybackOrientation,
    pub next_orientation: AudioClipPlaybackOrientation,
    pub mirrored_buffer_range: SourceRangeFrames,
    pub pre_handle_before: u64,
    pub post_handle_before: u64,
    pub pre_handle_after: u64,
    pub post_handle_after: u64,
    pub mirrored_fade_in: FadeSegmentSpec,
    pub mirrored_fade_out: FadeSegmentSpec,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FadeMirrorAudit {
    pub sample_count: usize,
    pub max_mirror_error: f64,
    pub is_symmetric_within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReverseClipDelta {
    pub clip_id: TimelineClipId,
    pub before: AudioClipReverseSpec,
    pub after: AudioClipReverseSpec,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReverseBatchTransaction {
    pub tx_id: u64,
    pub label_zh: String,
    pub deltas: Vec<ReverseClipDelta>,
}

pub fn validate_fade_segment(
    seg: &FadeSegmentSpec,
    direction: FadeDirection,
    clip_duration: u64,
) -> Result<(), ReverseFadeMirrorError> {
    if !seg.shape_curvature.is_finite() || !seg.gain_floor_db.is_finite() {
        return Err(ReverseFadeMirrorError::NonFiniteFadeParameter);
    }
    if seg.duration_frames > clip_duration {
        return Err(ReverseFadeMirrorError::InvalidFadeDuration {
            direction_label: direction.label_zh(),
            requested: seg.duration_frames,
            clip_duration,
        });
    }
    if !(-1.0..=1.0).contains(&seg.shape_curvature) {
        return Err(ReverseFadeMirrorError::InvalidCurvatureRange);
    }
    if seg.gain_floor_db > 0.0 {
        return Err(ReverseFadeMirrorError::InvalidGainFloorDb);
    }
    if let FadeCurveKind::CustomCubic {
        cp1_x,
        cp1_y,
        cp2_x,
        cp2_y,
    } = seg.curve
    {
        if !cp1_x.is_finite() || !cp1_y.is_finite() || !cp2_x.is_finite() || !cp2_y.is_finite() {
            return Err(ReverseFadeMirrorError::NonFiniteFadeParameter);
        }
        let coords = [cp1_x, cp1_y, cp2_x, cp2_y];
        for coord in coords {
            if !(0.0..=1.0).contains(&coord) {
                return Err(ReverseFadeMirrorError::InvalidCustomCubicControlPoint);
            }
        }
    }
    Ok(())
}

pub fn validate_clip_spec(spec: &AudioClipReverseSpec) -> Result<(), ReverseFadeMirrorError> {
    if spec.timeline_duration_frames == 0 {
        return Err(ReverseFadeMirrorError::EmptyClipDuration);
    }
    spec.source_range.validate()?;
    if !spec.playback_rate.is_finite() || spec.playback_rate <= 0.0 {
        return Err(ReverseFadeMirrorError::InvalidPlaybackRate);
    }
    validate_fade_segment(
        &spec.fade_in,
        FadeDirection::FadeIn,
        spec.timeline_duration_frames,
    )?;
    validate_fade_segment(
        &spec.fade_out,
        FadeDirection::FadeOut,
        spec.timeline_duration_frames,
    )?;
    match spec
        .fade_in
        .duration_frames
        .checked_add(spec.fade_out.duration_frames)
    {
        Some(total) if total <= spec.timeline_duration_frames => Ok(()),
        _ => Err(ReverseFadeMirrorError::FadeOverlapOverflow {
            fade_in_frames: spec.fade_in.duration_frames,
            fade_out_frames: spec.fade_out.duration_frames,
            clip_duration: spec.timeline_duration_frames,
        }),
    }
}

pub fn mirror_fade_curve(curve: FadeCurveKind, preserve_shape: bool) -> FadeCurveKind {
    if !preserve_shape {
        return curve;
    }
    match curve {
        FadeCurveKind::Linear => FadeCurveKind::Linear,
        FadeCurveKind::EqualPower => FadeCurveKind::EqualPower,
        FadeCurveKind::Logarithmic => FadeCurveKind::Exponential,
        FadeCurveKind::Exponential => FadeCurveKind::Logarithmic,
        FadeCurveKind::SCurve => FadeCurveKind::SCurve,
        FadeCurveKind::CustomCubic {
            cp1_x,
            cp1_y,
            cp2_x,
            cp2_y,
        } => FadeCurveKind::CustomCubic {
            cp1_x: normalize_zero(1.0 - cp2_x),
            cp1_y: normalize_zero(1.0 - cp2_y),
            cp2_x: normalize_zero(1.0 - cp1_x),
            cp2_y: normalize_zero(1.0 - cp1_y),
        },
    }
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn mirror_fade_segment(seg: &FadeSegmentSpec, preserve_shape: bool) -> FadeSegmentSpec {
    let mirrored_curvature = if preserve_shape {
        normalize_zero(-seg.shape_curvature)
    } else {
        normalize_zero(seg.shape_curvature)
    };
    FadeSegmentSpec {
        duration_frames: seg.duration_frames,
        curve: mirror_fade_curve(seg.curve, preserve_shape),
        shape_curvature: mirrored_curvature,
        gain_floor_db: seg.gain_floor_db,
    }
}

pub fn compute_mirrored_buffer_range(
    range: SourceRangeFrames,
) -> Result<SourceRangeFrames, ReverseFadeMirrorError> {
    range.validate()?;
    Ok(SourceRangeFrames {
        start_frame: range.asset_total_frames - range.end_frame,
        end_frame: range.asset_total_frames - range.start_frame,
        asset_total_frames: range.asset_total_frames,
    })
}

pub fn map_handle_margins(range: SourceRangeFrames) -> Result<(u64, u64), ReverseFadeMirrorError> {
    range.validate()?;
    Ok((range.post_handle_frames(), range.pre_handle_frames()))
}

pub fn map_source_frame(
    spec: &AudioClipReverseSpec,
    clip_offset_frames: u64,
) -> Result<u64, ReverseFadeMirrorError> {
    validate_clip_spec(spec)?;
    if clip_offset_frames >= spec.timeline_duration_frames {
        return Err(ReverseFadeMirrorError::FrameOutOfClipRange {
            frame_offset: clip_offset_frames,
            clip_duration: spec.timeline_duration_frames,
        });
    }
    let span = spec.source_range.span_len();
    let max_offset = span.saturating_sub(1);
    let scaled_offset = ((clip_offset_frames as f64) * spec.playback_rate).floor();
    let clamped_offset = if !scaled_offset.is_finite() || scaled_offset <= 0.0 {
        0
    } else if scaled_offset >= (max_offset as f64) {
        max_offset
    } else {
        scaled_offset as u64
    };
    let mapped = match spec.orientation {
        AudioClipPlaybackOrientation::Forward => spec.source_range.start_frame + clamped_offset,
        AudioClipPlaybackOrientation::Reversed => {
            (spec.source_range.end_frame - 1) - clamped_offset
        }
    };
    Ok(mapped)
}

fn eval_cubic_bezier_1d(p1: f64, p2: f64, t: f64) -> f64 {
    let one_minus = 1.0 - t;
    3.0 * one_minus * one_minus * t * p1 + 3.0 * one_minus * t * t * p2 + t * t * t
}

fn evaluate_base_fade_in(curve: FadeCurveKind, shape_curvature: f64, progress: f64) -> f64 {
    let u = progress.clamp(0.0, 1.0);
    let raw = match curve {
        FadeCurveKind::Linear => u,
        FadeCurveKind::EqualPower => (u * core::f64::consts::FRAC_PI_2).sin(),
        FadeCurveKind::Logarithmic => {
            let inv = 1.0 - u;
            1.0 - inv * inv
        }
        FadeCurveKind::Exponential => u * u,
        FadeCurveKind::SCurve => u * u * (3.0 - 2.0 * u),
        FadeCurveKind::CustomCubic { cp1_y, cp2_y, .. } => eval_cubic_bezier_1d(cp1_y, cp2_y, u),
    };
    let clamped = raw.clamp(0.0, 1.0);
    if shape_curvature == 0.0 || clamped == 0.0 || clamped == 1.0 {
        clamped
    } else {
        let exponent = (2.0_f64).powf(shape_curvature);
        clamped.powf(exponent).clamp(0.0, 1.0)
    }
}

pub fn evaluate_fade_gain(
    seg: &FadeSegmentSpec,
    direction: FadeDirection,
    normalized_progress: f64,
) -> f64 {
    let t = normalized_progress.clamp(0.0, 1.0);
    match direction {
        FadeDirection::FadeIn => evaluate_base_fade_in(seg.curve, seg.shape_curvature, t),
        FadeDirection::FadeOut => match seg.curve {
            FadeCurveKind::EqualPower => {
                let raw = (t * core::f64::consts::FRAC_PI_2).cos().clamp(0.0, 1.0);
                if seg.shape_curvature == 0.0 || raw == 0.0 || raw == 1.0 {
                    raw
                } else {
                    let exponent = (2.0_f64).powf(-seg.shape_curvature);
                    raw.powf(exponent).clamp(0.0, 1.0)
                }
            }
            _ => {
                let mirrored_in = evaluate_base_fade_in(seg.curve, -seg.shape_curvature, t);
                (1.0 - mirrored_in).clamp(0.0, 1.0)
            }
        },
    }
}

pub fn evaluate_clip_fade_envelope_at(
    spec: &AudioClipReverseSpec,
    clip_offset_frames: u64,
) -> Result<f64, ReverseFadeMirrorError> {
    validate_clip_spec(spec)?;
    if clip_offset_frames >= spec.timeline_duration_frames {
        return Err(ReverseFadeMirrorError::FrameOutOfClipRange {
            frame_offset: clip_offset_frames,
            clip_duration: spec.timeline_duration_frames,
        });
    }
    let dur = spec.timeline_duration_frames;
    let in_len = spec.fade_in.duration_frames;
    let out_len = spec.fade_out.duration_frames;
    if in_len > 0 && clip_offset_frames < in_len {
        let progress = (clip_offset_frames as f64) / (in_len as f64);
        return Ok(evaluate_fade_gain(
            &spec.fade_in,
            FadeDirection::FadeIn,
            progress,
        ));
    }
    let out_start = dur - out_len;
    if out_len > 0 && clip_offset_frames >= out_start {
        let progress = ((clip_offset_frames - out_start) as f64) / (out_len as f64);
        return Ok(evaluate_fade_gain(
            &spec.fade_out,
            FadeDirection::FadeOut,
            progress,
        ));
    }
    Ok(1.0)
}

pub fn audit_fade_mirror_symmetry(
    original_in: &FadeSegmentSpec,
    mirrored_out: &FadeSegmentSpec,
    sample_count: usize,
    tolerance: f64,
) -> Result<FadeMirrorAudit, ReverseFadeMirrorError> {
    if sample_count < 2 {
        return Err(ReverseFadeMirrorError::InvalidSampleCount);
    }
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(ReverseFadeMirrorError::InvalidTolerance);
    }
    let denom = (sample_count - 1) as f64;
    let mut max_err = 0.0_f64;
    for idx in 0..sample_count {
        let t = (idx as f64) / denom;
        let g_in = evaluate_fade_gain(original_in, FadeDirection::FadeIn, t);
        let g_out = evaluate_fade_gain(mirrored_out, FadeDirection::FadeOut, 1.0 - t);
        let diff = (g_in - g_out).abs();
        if diff > max_err {
            max_err = diff;
        }
    }
    Ok(FadeMirrorAudit {
        sample_count,
        max_mirror_error: max_err,
        is_symmetric_within_tolerance: max_err <= tolerance,
    })
}

pub fn reverse_clip_spec(
    spec: &AudioClipReverseSpec,
) -> Result<(AudioClipReverseSpec, ReverseMappingReport), ReverseFadeMirrorError> {
    validate_clip_spec(spec)?;
    let mirrored_buffer_range = compute_mirrored_buffer_range(spec.source_range)?;
    let (pre_after, post_after) = map_handle_margins(spec.source_range)?;
    let mirrored_fade_in = mirror_fade_segment(&spec.fade_out, spec.preserve_fade_envelope_shape);
    let mirrored_fade_out = mirror_fade_segment(&spec.fade_in, spec.preserve_fade_envelope_shape);
    let next_orientation = spec.orientation.flipped();
    let updated = AudioClipReverseSpec {
        clip_id: spec.clip_id,
        asset_id: spec.asset_id,
        timeline_start_frame: spec.timeline_start_frame,
        timeline_duration_frames: spec.timeline_duration_frames,
        playback_rate: spec.playback_rate,
        orientation: next_orientation,
        source_range: spec.source_range,
        fade_in: mirrored_fade_in,
        fade_out: mirrored_fade_out,
        preserve_fade_envelope_shape: spec.preserve_fade_envelope_shape,
        zero_cross_guard: spec.zero_cross_guard,
    };
    let report = ReverseMappingReport {
        clip_id: spec.clip_id,
        previous_orientation: spec.orientation,
        next_orientation,
        mirrored_buffer_range,
        pre_handle_before: spec.source_range.pre_handle_frames(),
        post_handle_before: spec.source_range.post_handle_frames(),
        pre_handle_after: pre_after,
        post_handle_after: post_after,
        mirrored_fade_in,
        mirrored_fade_out,
    };
    Ok((updated, report))
}

#[derive(Debug, Clone)]
pub struct ReverseClipRegistry {
    clips: BTreeMap<TimelineClipId, AudioClipReverseSpec>,
    selected_clips: BTreeSet<TimelineClipId>,
    undo_stack: Vec<ReverseBatchTransaction>,
    redo_stack: Vec<ReverseBatchTransaction>,
    max_history_depth: usize,
    next_tx_id: u64,
}

impl ReverseClipRegistry {
    pub fn new(max_history_depth: usize) -> Result<Self, ReverseFadeMirrorError> {
        if max_history_depth == 0 {
            return Err(ReverseFadeMirrorError::ZeroHistoryDepth);
        }
        Ok(Self {
            clips: BTreeMap::new(),
            selected_clips: BTreeSet::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history_depth,
            next_tx_id: 1,
        })
    }

    pub fn insert_clip(
        &mut self,
        spec: AudioClipReverseSpec,
    ) -> Result<(), ReverseFadeMirrorError> {
        validate_clip_spec(&spec)?;
        if self.clips.contains_key(&spec.clip_id) {
            return Err(ReverseFadeMirrorError::DuplicateClipId(spec.clip_id.0));
        }
        self.clips.insert(spec.clip_id, spec);
        Ok(())
    }

    pub fn get_clip(&self, clip_id: TimelineClipId) -> Option<&AudioClipReverseSpec> {
        self.clips.get(&clip_id)
    }

    pub fn select_clip(&mut self, clip_id: TimelineClipId) -> Result<(), ReverseFadeMirrorError> {
        if !self.clips.contains_key(&clip_id) {
            return Err(ReverseFadeMirrorError::ClipNotFound(clip_id.0));
        }
        self.selected_clips.insert(clip_id);
        Ok(())
    }

    pub fn selected_count(&self) -> usize {
        self.selected_clips.len()
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn toggle_reverse_clip(
        &mut self,
        clip_id: TimelineClipId,
    ) -> Result<ReverseMappingReport, ReverseFadeMirrorError> {
        let mut reports = self.toggle_reverse_batch(&[clip_id])?;
        reports
            .pop()
            .ok_or(ReverseFadeMirrorError::ClipNotFound(clip_id.0))
    }

    pub fn toggle_reverse_batch(
        &mut self,
        clip_ids: &[TimelineClipId],
    ) -> Result<Vec<ReverseMappingReport>, ReverseFadeMirrorError> {
        let unique_ids: BTreeSet<TimelineClipId> = clip_ids.iter().copied().collect();
        let mut staged: Vec<(ReverseClipDelta, ReverseMappingReport)> =
            Vec::with_capacity(unique_ids.len());
        for clip_id in &unique_ids {
            let before = self
                .clips
                .get(clip_id)
                .cloned()
                .ok_or(ReverseFadeMirrorError::ClipNotFound(clip_id.0))?;
            let (after, report) = reverse_clip_spec(&before)?;
            staged.push((
                ReverseClipDelta {
                    clip_id: *clip_id,
                    before,
                    after,
                },
                report,
            ));
        }
        let mut deltas = Vec::with_capacity(staged.len());
        let mut reports = Vec::with_capacity(staged.len());
        for (delta, report) in staged {
            self.clips.insert(delta.clip_id, delta.after.clone());
            deltas.push(delta);
            reports.push(report);
        }
        if !deltas.is_empty() {
            let tx = ReverseBatchTransaction {
                tx_id: self.next_tx_id,
                label_zh: "切换音频片段倒放与淡化镜像".to_string(),
                deltas,
            };
            self.next_tx_id = self.next_tx_id.saturating_add(1);
            if self.undo_stack.len() >= self.max_history_depth {
                self.undo_stack.remove(0);
            }
            self.undo_stack.push(tx);
            self.redo_stack.clear();
        }
        Ok(reports)
    }

    pub fn undo(&mut self) -> Result<ReverseBatchTransaction, ReverseFadeMirrorError> {
        let tx = self
            .undo_stack
            .pop()
            .ok_or(ReverseFadeMirrorError::NothingToUndo)?;
        for delta in tx.deltas.iter().rev() {
            self.clips.insert(delta.clip_id, delta.before.clone());
        }
        self.redo_stack.push(tx.clone());
        Ok(tx)
    }

    pub fn redo(&mut self) -> Result<ReverseBatchTransaction, ReverseFadeMirrorError> {
        let tx = self
            .redo_stack
            .pop()
            .ok_or(ReverseFadeMirrorError::NothingToRedo)?;
        for delta in &tx.deltas {
            self.clips.insert(delta.clip_id, delta.after.clone());
        }
        self.undo_stack.push(tx.clone());
        Ok(tx)
    }

    pub fn audit_reversed_fade_symmetry(
        &self,
        clip_id: TimelineClipId,
        sample_count: usize,
        tolerance: f64,
    ) -> Result<FadeMirrorAudit, ReverseFadeMirrorError> {
        let spec = self
            .clips
            .get(&clip_id)
            .ok_or(ReverseFadeMirrorError::ClipNotFound(clip_id.0))?;
        let mirrored_out = mirror_fade_segment(&spec.fade_in, true);
        audit_fade_mirror_symmetry(&spec.fade_in, &mirrored_out, sample_count, tolerance)
    }
}

#[cfg(test)]
mod tests;
