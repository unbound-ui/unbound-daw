use core::f64::consts::FRAC_PI_2;
use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_WINDOW_MS: f64 = 10.0;
const DEFAULT_OPEN_THRESHOLD_DB: f64 = -40.0;
const DEFAULT_CLOSE_THRESHOLD_DB: f64 = -48.0;
const MIN_THRESHOLD_DB: f64 = -120.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const DEFAULT_MIN_ACTIVE_MS: f64 = 80.0;
const DEFAULT_MIN_SILENCE_MS: f64 = 120.0;
const DEFAULT_PRE_PAD_MS: f64 = 25.0;
const DEFAULT_POST_PAD_MS: f64 = 60.0;
const DEFAULT_FADE_IN_MS: f64 = 5.0;
const DEFAULT_FADE_OUT_MS: f64 = 15.0;
const DEFAULT_MAX_UNDO_DEPTH: usize = 128;
const MAX_CLIPS_PER_SESSION: usize = 4_096;
const MAX_REGIONS_PER_CLIP: usize = 4_096;
const LINEAR_FLOOR: f64 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BatchTxId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetectionMode {
    Peak,
    #[default]
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FadeCurveKind {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GatePhase {
    Closed,
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MergePolicy {
    #[default]
    MergeAdjacentOrOverlap,
    SplitAtMidpoint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StripSilenceError {
    InvalidSampleRate(u32),
    NonFiniteParameter(&'static str),
    ThresholdOutOfRange(&'static str),
    InvalidHysteresisOrder,
    InvalidDuration(&'static str),
    NegativePad(&'static str),
    NegativeFade(&'static str),
    InvalidClipBounds {
        clip_id: ClipId,
        start_frame: u64,
        length_frames: u64,
    },
    InvalidWindowSize,
    NonFiniteSample {
        sample_index: usize,
    },
    EnvelopeLengthMismatch {
        expected: u64,
        actual: u64,
    },
    DuplicateClipId(ClipId),
    ClipNotFound(ClipId),
    ClipLimitExceeded,
    RegionLimitExceeded,
    NothingToUndo,
    NothingToRedo,
    EmptyBatch,
    FrameOverflow,
    InvalidUndoDepth,
}

impl fmt::Display for StripSilenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率超出允许范围（{MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} 赫兹）：{rate}"
                )
            }
            Self::NonFiniteParameter(name) => {
                write!(f, "参数包含非有限数值：{name}")
            }
            Self::ThresholdOutOfRange(name) => {
                write!(
                    f,
                    "阈值超出允许范围（{MIN_THRESHOLD_DB} 至 {MAX_THRESHOLD_DB} 分贝）：{name}"
                )
            }
            Self::InvalidHysteresisOrder => {
                write!(f, "开启阈值必须大于或等于关闭阈值，以形成有效迟滞窗口")
            }
            Self::InvalidDuration(name) => {
                write!(f, "时长参数非法，必须为非负有限数值：{name}")
            }
            Self::NegativePad(name) => {
                write!(f, "留白时长不能为负数：{name}")
            }
            Self::NegativeFade(name) => {
                write!(f, "淡入淡出时长不能为负数：{name}")
            }
            Self::InvalidClipBounds {
                clip_id,
                start_frame,
                length_frames,
            } => {
                write!(
                    f,
                    "片段边界无效（编号={}，起点={start_frame}，长度={length_frames}）",
                    clip_id.0
                )
            }
            Self::InvalidWindowSize => {
                write!(f, "分析窗口长度必须大于零")
            }
            Self::NonFiniteSample { sample_index } => {
                write!(f, "音频采样包含非有限数值，位置：{sample_index}")
            }
            Self::EnvelopeLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "包络长度与片段长度不匹配（预期={expected}，实际={actual}）"
                )
            }
            Self::DuplicateClipId(clip_id) => {
                write!(f, "片段编号重复：{}", clip_id.0)
            }
            Self::ClipNotFound(clip_id) => {
                write!(f, "找不到指定片段：{}", clip_id.0)
            }
            Self::ClipLimitExceeded => {
                write!(f, "会话片段数量超出上限：{MAX_CLIPS_PER_SESSION}")
            }
            Self::RegionLimitExceeded => {
                write!(f, "单片段拆分区域数量超出上限：{MAX_REGIONS_PER_CLIP}")
            }
            Self::NothingToUndo => {
                write!(f, "撤销栈已空，没有可撤销的静音剥离批次")
            }
            Self::NothingToRedo => {
                write!(f, "重做栈已空，没有可重做的静音剥离批次")
            }
            Self::EmptyBatch => {
                write!(f, "批量静音剥离请求为空，未指定任何片段")
            }
            Self::FrameOverflow => {
                write!(f, "采样帧位置计算发生算术溢出")
            }
            Self::InvalidUndoDepth => {
                write!(f, "撤销栈深度必须大于零")
            }
        }
    }
}

impl std::error::Error for StripSilenceError {}

#[derive(Debug, Clone, PartialEq)]
pub struct StripSilenceConfig {
    pub sample_rate_hz: u32,
    pub detection_mode: DetectionMode,
    pub window_ms: f64,
    pub open_threshold_db: f64,
    pub close_threshold_db: f64,
    pub min_active_ms: f64,
    pub min_silence_ms: f64,
    pub pre_pad_ms: f64,
    pub post_pad_ms: f64,
    pub fade_in_ms: f64,
    pub fade_out_ms: f64,
    pub fade_curve: FadeCurveKind,
    pub merge_policy: MergePolicy,
    pub preserve_original_on_empty: bool,
    pub max_undo_depth: usize,
}

impl Default for StripSilenceConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            detection_mode: DetectionMode::Rms,
            window_ms: DEFAULT_WINDOW_MS,
            open_threshold_db: DEFAULT_OPEN_THRESHOLD_DB,
            close_threshold_db: DEFAULT_CLOSE_THRESHOLD_DB,
            min_active_ms: DEFAULT_MIN_ACTIVE_MS,
            min_silence_ms: DEFAULT_MIN_SILENCE_MS,
            pre_pad_ms: DEFAULT_PRE_PAD_MS,
            post_pad_ms: DEFAULT_POST_PAD_MS,
            fade_in_ms: DEFAULT_FADE_IN_MS,
            fade_out_ms: DEFAULT_FADE_OUT_MS,
            fade_curve: FadeCurveKind::EqualPower,
            merge_policy: MergePolicy::MergeAdjacentOrOverlap,
            preserve_original_on_empty: false,
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
        }
    }
}

impl StripSilenceConfig {
    pub fn validate(&self) -> Result<(), StripSilenceError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(StripSilenceError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.window_ms.is_finite() {
            return Err(StripSilenceError::NonFiniteParameter("分析窗口"));
        }
        if self.window_ms <= 0.0 {
            return Err(StripSilenceError::InvalidWindowSize);
        }
        if !self.open_threshold_db.is_finite() {
            return Err(StripSilenceError::NonFiniteParameter("开启阈值"));
        }
        if !self.close_threshold_db.is_finite() {
            return Err(StripSilenceError::NonFiniteParameter("关闭阈值"));
        }
        if !(MIN_THRESHOLD_DB..=MAX_THRESHOLD_DB).contains(&self.open_threshold_db) {
            return Err(StripSilenceError::ThresholdOutOfRange("开启阈值"));
        }
        if !(MIN_THRESHOLD_DB..=MAX_THRESHOLD_DB).contains(&self.close_threshold_db) {
            return Err(StripSilenceError::ThresholdOutOfRange("关闭阈值"));
        }
        if self.open_threshold_db < self.close_threshold_db {
            return Err(StripSilenceError::InvalidHysteresisOrder);
        }
        if !self.min_active_ms.is_finite() || self.min_active_ms < 0.0 {
            return Err(StripSilenceError::InvalidDuration("最短有效片段时长"));
        }
        if !self.min_silence_ms.is_finite() || self.min_silence_ms < 0.0 {
            return Err(StripSilenceError::InvalidDuration("最短静音时长"));
        }
        if !self.pre_pad_ms.is_finite() {
            return Err(StripSilenceError::NonFiniteParameter("前置留白"));
        }
        if self.pre_pad_ms < 0.0 {
            return Err(StripSilenceError::NegativePad("前置留白"));
        }
        if !self.post_pad_ms.is_finite() {
            return Err(StripSilenceError::NonFiniteParameter("后置留白"));
        }
        if self.post_pad_ms < 0.0 {
            return Err(StripSilenceError::NegativePad("后置留白"));
        }
        if !self.fade_in_ms.is_finite() {
            return Err(StripSilenceError::NonFiniteParameter("淡入时长"));
        }
        if self.fade_in_ms < 0.0 {
            return Err(StripSilenceError::NegativeFade("淡入时长"));
        }
        if !self.fade_out_ms.is_finite() {
            return Err(StripSilenceError::NonFiniteParameter("淡出时长"));
        }
        if self.fade_out_ms < 0.0 {
            return Err(StripSilenceError::NegativeFade("淡出时长"));
        }
        if self.max_undo_depth == 0 {
            return Err(StripSilenceError::InvalidUndoDepth);
        }
        Ok(())
    }

    pub fn ms_to_frames(&self, ms: f64) -> u64 {
        let frames = (ms * f64::from(self.sample_rate_hz)) / 1_000.0;
        if !frames.is_finite() || frames <= 0.0 {
            0
        } else {
            frames.round() as u64
        }
    }

    pub fn window_frames(&self) -> Result<usize, StripSilenceError> {
        let raw = self.ms_to_frames(self.window_ms);
        if raw == 0 {
            return Err(StripSilenceError::InvalidWindowSize);
        }
        usize::try_from(raw).map_err(|_| StripSilenceError::FrameOverflow)
    }

    pub fn min_active_frames(&self) -> u64 {
        self.ms_to_frames(self.min_active_ms)
    }

    pub fn min_silence_frames(&self) -> u64 {
        self.ms_to_frames(self.min_silence_ms)
    }

    pub fn pre_pad_frames(&self) -> u64 {
        self.ms_to_frames(self.pre_pad_ms)
    }

    pub fn post_pad_frames(&self) -> u64 {
        self.ms_to_frames(self.post_pad_ms)
    }

    pub fn fade_in_frames(&self) -> u64 {
        self.ms_to_frames(self.fade_in_ms)
    }

    pub fn fade_out_frames(&self) -> u64 {
        self.ms_to_frames(self.fade_out_ms)
    }

    pub fn open_threshold_linear(&self) -> f64 {
        db_to_linear(self.open_threshold_db)
    }

    pub fn close_threshold_linear(&self) -> f64 {
        db_to_linear(self.close_threshold_db)
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_THRESHOLD_DB {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    let clamped = if linear.is_finite() && linear > LINEAR_FLOOR {
        linear
    } else {
        LINEAR_FLOOR
    };
    20.0 * clamped.log10()
}

pub fn evaluate_fade_gain(curve: FadeCurveKind, position: f64, is_fade_in: bool) -> f64 {
    let t = if position.is_finite() {
        position.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let shaped = match curve {
        FadeCurveKind::Linear => t,
        FadeCurveKind::EqualPower => (t * FRAC_PI_2).sin(),
        FadeCurveKind::SCurve => 0.5 - 0.5 * (t * PI).cos(),
        FadeCurveKind::Logarithmic => (1.0 + 9.0 * t).log10(),
    };
    if is_fade_in {
        shaped.clamp(0.0, 1.0)
    } else {
        match curve {
            FadeCurveKind::EqualPower => (t * FRAC_PI_2).cos().clamp(0.0, 1.0),
            _ => (1.0 - shaped).clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceClip {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub timeline_start_frame: u64,
    pub source_start_frame: u64,
    pub length_frames: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub fade_curve: FadeCurveKind,
    pub source_asset_id: u64,
    pub label: String,
}

impl SourceClip {
    pub fn validate(&self) -> Result<(), StripSilenceError> {
        if self.length_frames == 0 {
            return Err(StripSilenceError::InvalidClipBounds {
                clip_id: self.clip_id,
                start_frame: self.timeline_start_frame,
                length_frames: self.length_frames,
            });
        }
        let _ = self.timeline_end_frame()?;
        let _ = self.source_end_frame()?;
        Ok(())
    }

    pub fn timeline_end_frame(&self) -> Result<u64, StripSilenceError> {
        self.timeline_start_frame
            .checked_add(self.length_frames)
            .ok_or(StripSilenceError::FrameOverflow)
    }

    pub fn source_end_frame(&self) -> Result<u64, StripSilenceError> {
        self.source_start_frame
            .checked_add(self.length_frames)
            .ok_or(StripSilenceError::FrameOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowLevel {
    pub start_frame: u64,
    pub end_frame: u64,
    pub level_linear: f64,
    pub peak_linear: f64,
    pub rms_linear: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GateSegment {
    pub start_frame: u64,
    pub end_frame: u64,
    pub peak_linear: f64,
    pub peak_db: f64,
    pub mean_rms_linear: f64,
}

impl GateSegment {
    pub fn len_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaddedRegion {
    pub start_frame: u64,
    pub end_frame: u64,
    pub core_start_frame: u64,
    pub core_end_frame: u64,
    pub pre_pad_applied: u64,
    pub post_pad_applied: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub fade_curve: FadeCurveKind,
    pub merged_source_count: usize,
    pub peak_db: f64,
}

impl PaddedRegion {
    pub fn len_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrippedClipRecord {
    pub region_id: RegionId,
    pub parent_clip_id: ClipId,
    pub track_id: TrackId,
    pub source_asset_id: u64,
    pub timeline_start_frame: u64,
    pub timeline_end_frame: u64,
    pub source_start_frame: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub fade_curve: FadeCurveKind,
    pub merged_source_count: usize,
    pub label: String,
}

impl StrippedClipRecord {
    pub fn len_frames(&self) -> u64 {
        self.timeline_end_frame
            .saturating_sub(self.timeline_start_frame)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripSilencePlan {
    pub parent_clip_id: ClipId,
    pub raw_segments: Vec<GateSegment>,
    pub bridged_segments: Vec<GateSegment>,
    pub filtered_segments: Vec<GateSegment>,
    pub padded_regions: Vec<PaddedRegion>,
    pub output_clips: Vec<StrippedClipRecord>,
    pub stripped_silence_frames: u64,
    pub kept_active_frames: u64,
    pub merged_pair_count: usize,
    pub discarded_short_active_count: usize,
    pub bridged_short_silence_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchPlanSummary {
    pub clip_count: usize,
    pub produced_region_count: usize,
    pub stripped_silence_frames: u64,
    pub kept_active_frames: u64,
    pub merged_pair_count: usize,
    pub per_clip_counts: BTreeMap<ClipId, usize>,
    pub affected_tracks: BTreeSet<TrackId>,
}

pub fn analyze_window_levels(
    samples: &[f32],
    window_frames: usize,
    mode: DetectionMode,
) -> Result<Vec<WindowLevel>, StripSilenceError> {
    if window_frames == 0 {
        return Err(StripSilenceError::InvalidWindowSize);
    }
    if samples.is_empty() {
        return Ok(Vec::new());
    }
    let mut windows = Vec::with_capacity(samples.len().div_ceil(window_frames));
    let mut offset = 0usize;
    while offset < samples.len() {
        let end = offset.saturating_add(window_frames).min(samples.len());
        let slice = &samples[offset..end];
        let mut peak = 0.0_f64;
        let mut sum_sq = 0.0_f64;
        for (idx, sample) in slice.iter().enumerate() {
            if !sample.is_finite() {
                return Err(StripSilenceError::NonFiniteSample {
                    sample_index: offset + idx,
                });
            }
            let abs = f64::from(*sample).abs();
            if abs > peak {
                peak = abs;
            }
            sum_sq += abs * abs;
        }
        let rms = (sum_sq / slice.len() as f64).sqrt();
        let level_linear = match mode {
            DetectionMode::Peak => peak,
            DetectionMode::Rms => rms,
        };
        windows.push(WindowLevel {
            start_frame: offset as u64,
            end_frame: end as u64,
            level_linear,
            peak_linear: peak,
            rms_linear: rms,
        });
        offset = end;
    }
    Ok(windows)
}

pub fn detect_hysteresis_segments(
    levels: &[WindowLevel],
    open_threshold_linear: f64,
    close_threshold_linear: f64,
) -> Vec<GateSegment> {
    let mut phase = GatePhase::Closed;
    let mut segments = Vec::new();
    let mut seg_start = 0u64;
    let mut seg_peak = 0.0_f64;
    let mut seg_rms_acc = 0.0_f64;
    let mut seg_frames = 0u64;
    let mut last_end = 0u64;

    for window in levels {
        let dur = window.end_frame.saturating_sub(window.start_frame);
        match phase {
            GatePhase::Closed => {
                if window.level_linear >= open_threshold_linear {
                    phase = GatePhase::Open;
                    seg_start = window.start_frame;
                    seg_peak = window.peak_linear;
                    seg_rms_acc = window.rms_linear * dur as f64;
                    seg_frames = dur;
                    last_end = window.end_frame;
                }
            }
            GatePhase::Open => {
                if window.level_linear <= close_threshold_linear {
                    let mean_rms = if seg_frames > 0 {
                        seg_rms_acc / seg_frames as f64
                    } else {
                        0.0
                    };
                    segments.push(GateSegment {
                        start_frame: seg_start,
                        end_frame: last_end,
                        peak_linear: seg_peak,
                        peak_db: linear_to_db(seg_peak),
                        mean_rms_linear: mean_rms,
                    });
                    phase = GatePhase::Closed;
                    seg_peak = 0.0;
                    seg_rms_acc = 0.0;
                    seg_frames = 0;
                } else {
                    if window.peak_linear > seg_peak {
                        seg_peak = window.peak_linear;
                    }
                    seg_rms_acc += window.rms_linear * dur as f64;
                    seg_frames = seg_frames.saturating_add(dur);
                    last_end = window.end_frame;
                }
            }
        }
    }

    if matches!(phase, GatePhase::Open) && last_end > seg_start {
        let mean_rms = if seg_frames > 0 {
            seg_rms_acc / seg_frames as f64
        } else {
            0.0
        };
        segments.push(GateSegment {
            start_frame: seg_start,
            end_frame: last_end,
            peak_linear: seg_peak,
            peak_db: linear_to_db(seg_peak),
            mean_rms_linear: mean_rms,
        });
    }

    segments
}

pub fn bridge_short_silences(
    segments: &[GateSegment],
    min_silence_frames: u64,
) -> (Vec<GateSegment>, usize) {
    if segments.is_empty() {
        return (Vec::new(), 0);
    }
    let mut result: Vec<GateSegment> = Vec::with_capacity(segments.len());
    let mut bridged_count = 0usize;

    for seg in segments {
        if let Some(prev) = result.last_mut() {
            let gap = seg.start_frame.saturating_sub(prev.end_frame);
            if gap < min_silence_frames {
                let prev_len = prev.len_frames() as f64;
                let seg_len = seg.len_frames() as f64;
                let total_len = prev_len + seg_len;
                let merged_rms = if total_len > 0.0 {
                    (prev.mean_rms_linear * prev_len + seg.mean_rms_linear * seg_len) / total_len
                } else {
                    0.0
                };
                prev.end_frame = seg.end_frame.max(prev.end_frame);
                prev.peak_linear = prev.peak_linear.max(seg.peak_linear);
                prev.peak_db = linear_to_db(prev.peak_linear);
                prev.mean_rms_linear = merged_rms;
                bridged_count += 1;
                continue;
            }
        }
        result.push(*seg);
    }

    (result, bridged_count)
}

pub fn filter_short_actives(
    segments: &[GateSegment],
    min_active_frames: u64,
) -> (Vec<GateSegment>, usize) {
    let mut kept = Vec::with_capacity(segments.len());
    let mut discarded = 0usize;
    for seg in segments {
        if seg.len_frames() >= min_active_frames {
            kept.push(*seg);
        } else {
            discarded += 1;
        }
    }
    (kept, discarded)
}

fn clamp_fades(desired_in: u64, desired_out: u64, region_len: u64) -> (u64, u64) {
    if region_len == 0 {
        return (0, 0);
    }
    let total = desired_in.saturating_add(desired_out);
    if total <= region_len {
        return (desired_in, desired_out);
    }
    let scaled_in =
        ((u128::from(desired_in) * u128::from(region_len)) / u128::from(total.max(1))) as u64;
    let scaled_out = region_len.saturating_sub(scaled_in);
    (scaled_in, scaled_out)
}

pub fn expand_and_resolve_pads(
    segments: &[GateSegment],
    clip_length_frames: u64,
    config: &StripSilenceConfig,
) -> (Vec<PaddedRegion>, usize) {
    if segments.is_empty() {
        return (Vec::new(), 0);
    }
    let pre_pad = config.pre_pad_frames();
    let post_pad = config.post_pad_frames();
    let desired_in = config.fade_in_frames();
    let desired_out = config.fade_out_frames();

    let mut raw_padded: Vec<PaddedRegion> = Vec::with_capacity(segments.len());
    for seg in segments {
        let start = seg.start_frame.saturating_sub(pre_pad);
        let end = seg
            .end_frame
            .saturating_add(post_pad)
            .min(clip_length_frames);
        let pre_applied = seg.start_frame.saturating_sub(start);
        let post_applied = end.saturating_sub(seg.end_frame);
        let (fade_in, fade_out) = clamp_fades(desired_in, desired_out, end.saturating_sub(start));
        raw_padded.push(PaddedRegion {
            start_frame: start,
            end_frame: end,
            core_start_frame: seg.start_frame,
            core_end_frame: seg.end_frame.min(clip_length_frames),
            pre_pad_applied: pre_applied,
            post_pad_applied: post_applied,
            fade_in_frames: fade_in,
            fade_out_frames: fade_out,
            fade_curve: config.fade_curve,
            merged_source_count: 1,
            peak_db: seg.peak_db,
        });
    }

    match config.merge_policy {
        MergePolicy::MergeAdjacentOrOverlap => {
            let mut merged: Vec<PaddedRegion> = Vec::with_capacity(raw_padded.len());
            let mut merged_pairs = 0usize;
            for region in raw_padded {
                if let Some(prev) = merged.last_mut() {
                    if region.start_frame <= prev.end_frame {
                        prev.end_frame = prev.end_frame.max(region.end_frame);
                        prev.core_end_frame = prev.core_end_frame.max(region.core_end_frame);
                        prev.post_pad_applied = prev.end_frame.saturating_sub(prev.core_end_frame);
                        prev.merged_source_count = prev
                            .merged_source_count
                            .saturating_add(region.merged_source_count);
                        prev.peak_db = prev.peak_db.max(region.peak_db);
                        let (fade_in, fade_out) =
                            clamp_fades(desired_in, desired_out, prev.len_frames());
                        prev.fade_in_frames = fade_in;
                        prev.fade_out_frames = fade_out;
                        merged_pairs += 1;
                        continue;
                    }
                }
                merged.push(region);
            }
            (merged, merged_pairs)
        }
        MergePolicy::SplitAtMidpoint => {
            let mut resolved = raw_padded;
            for idx in 0..resolved.len().saturating_sub(1) {
                let left_end = resolved[idx].end_frame;
                let right_start = resolved[idx + 1].start_frame;
                if left_end > right_start {
                    let core_mid = resolved[idx]
                        .core_end_frame
                        .saturating_add(resolved[idx + 1].core_start_frame)
                        / 2;
                    let pad_mid = right_start.saturating_add(left_end) / 2;
                    let split = pad_mid.clamp(
                        resolved[idx].core_end_frame,
                        resolved[idx + 1].core_start_frame.max(core_mid),
                    );
                    resolved[idx].end_frame = split;
                    resolved[idx].post_pad_applied = resolved[idx]
                        .end_frame
                        .saturating_sub(resolved[idx].core_end_frame);
                    let (li, lo) = clamp_fades(desired_in, desired_out, resolved[idx].len_frames());
                    resolved[idx].fade_in_frames = li;
                    resolved[idx].fade_out_frames = lo;

                    resolved[idx + 1].start_frame = split;
                    resolved[idx + 1].pre_pad_applied = resolved[idx + 1]
                        .core_start_frame
                        .saturating_sub(resolved[idx + 1].start_frame);
                    let (ri, ro) =
                        clamp_fades(desired_in, desired_out, resolved[idx + 1].len_frames());
                    resolved[idx + 1].fade_in_frames = ri;
                    resolved[idx + 1].fade_out_frames = ro;
                }
            }
            (resolved, 0)
        }
    }
}

pub fn plan_strip_silence_for_clip(
    clip: &SourceClip,
    samples: &[f32],
    config: &StripSilenceConfig,
    next_region_id: &mut u64,
) -> Result<StripSilencePlan, StripSilenceError> {
    config.validate()?;
    clip.validate()?;
    if samples.len() as u64 != clip.length_frames {
        return Err(StripSilenceError::EnvelopeLengthMismatch {
            expected: clip.length_frames,
            actual: samples.len() as u64,
        });
    }
    let window_frames = config.window_frames()?;
    let levels = analyze_window_levels(samples, window_frames, config.detection_mode)?;
    plan_strip_silence_from_levels(clip, &levels, config, next_region_id)
}

pub fn plan_strip_silence_from_levels(
    clip: &SourceClip,
    levels: &[WindowLevel],
    config: &StripSilenceConfig,
    next_region_id: &mut u64,
) -> Result<StripSilencePlan, StripSilenceError> {
    config.validate()?;
    clip.validate()?;
    if let Some(last) = levels.last() {
        if last.end_frame > clip.length_frames {
            return Err(StripSilenceError::EnvelopeLengthMismatch {
                expected: clip.length_frames,
                actual: last.end_frame,
            });
        }
    }

    let raw_segments = detect_hysteresis_segments(
        levels,
        config.open_threshold_linear(),
        config.close_threshold_linear(),
    );
    let (bridged_segments, bridged_short_silence_count) =
        bridge_short_silences(&raw_segments, config.min_silence_frames());
    let (filtered_segments, discarded_short_active_count) =
        filter_short_actives(&bridged_segments, config.min_active_frames());

    let (mut padded_regions, merged_pair_count) =
        expand_and_resolve_pads(&filtered_segments, clip.length_frames, config);

    if padded_regions.is_empty() && config.preserve_original_on_empty {
        padded_regions.push(PaddedRegion {
            start_frame: 0,
            end_frame: clip.length_frames,
            core_start_frame: 0,
            core_end_frame: clip.length_frames,
            pre_pad_applied: 0,
            post_pad_applied: 0,
            fade_in_frames: clip.fade_in_frames,
            fade_out_frames: clip.fade_out_frames,
            fade_curve: clip.fade_curve,
            merged_source_count: 1,
            peak_db: MIN_THRESHOLD_DB,
        });
    }

    if padded_regions.len() > MAX_REGIONS_PER_CLIP {
        return Err(StripSilenceError::RegionLimitExceeded);
    }

    let mut output_clips = Vec::with_capacity(padded_regions.len());
    let mut kept_active_frames = 0u64;
    for (idx, region) in padded_regions.iter().enumerate() {
        let region_id = RegionId(*next_region_id);
        *next_region_id = next_region_id
            .checked_add(1)
            .ok_or(StripSilenceError::FrameOverflow)?;
        let timeline_start = clip
            .timeline_start_frame
            .checked_add(region.start_frame)
            .ok_or(StripSilenceError::FrameOverflow)?;
        let timeline_end = clip
            .timeline_start_frame
            .checked_add(region.end_frame)
            .ok_or(StripSilenceError::FrameOverflow)?;
        let source_start = clip
            .source_start_frame
            .checked_add(region.start_frame)
            .ok_or(StripSilenceError::FrameOverflow)?;
        kept_active_frames = kept_active_frames.saturating_add(region.len_frames());
        output_clips.push(StrippedClipRecord {
            region_id,
            parent_clip_id: clip.clip_id,
            track_id: clip.track_id,
            source_asset_id: clip.source_asset_id,
            timeline_start_frame: timeline_start,
            timeline_end_frame: timeline_end,
            source_start_frame: source_start,
            fade_in_frames: region.fade_in_frames,
            fade_out_frames: region.fade_out_frames,
            fade_curve: region.fade_curve,
            merged_source_count: region.merged_source_count,
            label: format!("{}-{}", clip.label, idx + 1),
        });
    }

    let stripped_silence_frames = clip.length_frames.saturating_sub(kept_active_frames);

    Ok(StripSilencePlan {
        parent_clip_id: clip.clip_id,
        raw_segments,
        bridged_segments,
        filtered_segments,
        padded_regions,
        output_clips,
        stripped_silence_frames,
        kept_active_frames,
        merged_pair_count,
        discarded_short_active_count,
        bridged_short_silence_count,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipStripDelta {
    pub clip_id: ClipId,
    pub before_regions: Vec<StrippedClipRecord>,
    pub after_regions: Vec<StrippedClipRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StripSilenceBatchTx {
    pub tx_id: BatchTxId,
    pub label_zh: String,
    pub base_revision: u64,
    pub next_revision: u64,
    pub deltas: Vec<ClipStripDelta>,
    pub summary: BatchPlanSummary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSnapshotDigest {
    pub revision: u64,
    pub active_clip_count: usize,
    pub total_region_count: usize,
    pub region_map: BTreeMap<ClipId, Vec<StrippedClipRecord>>,
}

#[derive(Debug, Clone)]
pub struct StripSilenceSession {
    active_clips: BTreeMap<ClipId, SourceClip>,
    stripped_regions: BTreeMap<RegionId, StrippedClipRecord>,
    clip_to_regions: BTreeMap<ClipId, Vec<RegionId>>,
    undo_stack: Vec<StripSilenceBatchTx>,
    redo_stack: Vec<StripSilenceBatchTx>,
    next_tx_id: u64,
    next_region_id: u64,
    revision: u64,
    max_undo_depth: usize,
}

impl Default for StripSilenceSession {
    fn default() -> Self {
        Self {
            active_clips: BTreeMap::new(),
            stripped_regions: BTreeMap::new(),
            clip_to_regions: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            next_tx_id: 1,
            next_region_id: 1,
            revision: 0,
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
        }
    }
}

impl StripSilenceSession {
    pub fn new(max_undo_depth: usize) -> Result<Self, StripSilenceError> {
        if max_undo_depth == 0 {
            return Err(StripSilenceError::InvalidUndoDepth);
        }
        Ok(Self {
            max_undo_depth,
            ..Self::default()
        })
    }

    pub fn insert_clip(&mut self, clip: SourceClip) -> Result<(), StripSilenceError> {
        clip.validate()?;
        if self.active_clips.contains_key(&clip.clip_id) {
            return Err(StripSilenceError::DuplicateClipId(clip.clip_id));
        }
        if self.active_clips.len() >= MAX_CLIPS_PER_SESSION {
            return Err(StripSilenceError::ClipLimitExceeded);
        }
        self.active_clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn remove_clip(&mut self, clip_id: ClipId) -> Option<SourceClip> {
        if let Some(region_ids) = self.clip_to_regions.remove(&clip_id) {
            for rid in region_ids {
                self.stripped_regions.remove(&rid);
            }
        }
        self.active_clips.remove(&clip_id)
    }

    pub fn active_clip(&self, clip_id: ClipId) -> Option<&SourceClip> {
        self.active_clips.get(&clip_id)
    }

    pub fn regions_for_clip(&self, clip_id: ClipId) -> Vec<&StrippedClipRecord> {
        let Some(ids) = self.clip_to_regions.get(&clip_id) else {
            return Vec::new();
        };
        ids.iter()
            .filter_map(|id| self.stripped_regions.get(id))
            .collect()
    }

    pub fn all_regions(&self) -> Vec<&StrippedClipRecord> {
        self.stripped_regions.values().collect()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn snapshot_digest(&self) -> SessionSnapshotDigest {
        let mut region_map = BTreeMap::new();
        for (clip_id, ids) in &self.clip_to_regions {
            let records: Vec<StrippedClipRecord> = ids
                .iter()
                .filter_map(|rid| self.stripped_regions.get(rid).cloned())
                .collect();
            if !records.is_empty() {
                region_map.insert(*clip_id, records);
            }
        }
        SessionSnapshotDigest {
            revision: self.revision,
            active_clip_count: self.active_clips.len(),
            total_region_count: self.stripped_regions.len(),
            region_map,
        }
    }

    pub fn apply_batch_from_samples(
        &mut self,
        label_zh: &str,
        items: &[(ClipId, &[f32])],
        config: &StripSilenceConfig,
    ) -> Result<BatchPlanSummary, StripSilenceError> {
        config.validate()?;
        if items.is_empty() {
            return Err(StripSilenceError::EmptyBatch);
        }
        let mut plans = Vec::with_capacity(items.len());
        let mut staged_next_region_id = self.next_region_id;
        for (clip_id, samples) in items {
            let clip = self
                .active_clips
                .get(clip_id)
                .ok_or(StripSilenceError::ClipNotFound(*clip_id))?;
            let plan =
                plan_strip_silence_for_clip(clip, samples, config, &mut staged_next_region_id)?;
            plans.push(plan);
        }
        self.commit_plans(label_zh, plans, staged_next_region_id)
    }

    pub fn apply_batch_from_levels(
        &mut self,
        label_zh: &str,
        items: &[(ClipId, &[WindowLevel])],
        config: &StripSilenceConfig,
    ) -> Result<BatchPlanSummary, StripSilenceError> {
        config.validate()?;
        if items.is_empty() {
            return Err(StripSilenceError::EmptyBatch);
        }
        let mut plans = Vec::with_capacity(items.len());
        let mut staged_next_region_id = self.next_region_id;
        for (clip_id, levels) in items {
            let clip = self
                .active_clips
                .get(clip_id)
                .ok_or(StripSilenceError::ClipNotFound(*clip_id))?;
            let plan =
                plan_strip_silence_from_levels(clip, levels, config, &mut staged_next_region_id)?;
            plans.push(plan);
        }
        self.commit_plans(label_zh, plans, staged_next_region_id)
    }

    fn commit_plans(
        &mut self,
        label_zh: &str,
        plans: Vec<StripSilencePlan>,
        staged_next_region_id: u64,
    ) -> Result<BatchPlanSummary, StripSilenceError> {
        let base_revision = self.revision;
        let next_revision = base_revision
            .checked_add(1)
            .ok_or(StripSilenceError::FrameOverflow)?;
        let tx_id = BatchTxId(self.next_tx_id);
        self.next_tx_id = self
            .next_tx_id
            .checked_add(1)
            .ok_or(StripSilenceError::FrameOverflow)?;

        let mut deltas = Vec::with_capacity(plans.len());
        let mut per_clip_counts = BTreeMap::new();
        let mut affected_tracks = BTreeSet::new();
        let mut total_regions = 0usize;
        let mut total_stripped = 0u64;
        let mut total_kept = 0u64;
        let mut total_merged = 0usize;

        for plan in plans {
            let clip_id = plan.parent_clip_id;
            if let Some(clip) = self.active_clips.get(&clip_id) {
                affected_tracks.insert(clip.track_id);
            }
            let before_regions = self.take_regions_for_clip(clip_id);
            let after_regions = plan.output_clips;
            self.install_regions_for_clip(clip_id, &after_regions);
            per_clip_counts.insert(clip_id, after_regions.len());
            total_regions = total_regions.saturating_add(after_regions.len());
            total_stripped = total_stripped.saturating_add(plan.stripped_silence_frames);
            total_kept = total_kept.saturating_add(plan.kept_active_frames);
            total_merged = total_merged.saturating_add(plan.merged_pair_count);
            deltas.push(ClipStripDelta {
                clip_id,
                before_regions,
                after_regions,
            });
        }

        let summary = BatchPlanSummary {
            clip_count: deltas.len(),
            produced_region_count: total_regions,
            stripped_silence_frames: total_stripped,
            kept_active_frames: total_kept,
            merged_pair_count: total_merged,
            per_clip_counts,
            affected_tracks,
        };

        let tx = StripSilenceBatchTx {
            tx_id,
            label_zh: label_zh.to_owned(),
            base_revision,
            next_revision,
            deltas,
            summary: summary.clone(),
        };

        self.undo_stack.push(tx);
        if self.undo_stack.len() > self.max_undo_depth {
            let overflow = self.undo_stack.len() - self.max_undo_depth;
            self.undo_stack.drain(0..overflow);
        }
        self.redo_stack.clear();
        self.next_region_id = staged_next_region_id;
        self.revision = next_revision;

        Ok(summary)
    }

    pub fn undo_last(&mut self) -> Result<StripSilenceBatchTx, StripSilenceError> {
        let tx = self
            .undo_stack
            .pop()
            .ok_or(StripSilenceError::NothingToUndo)?;
        for delta in tx.deltas.iter().rev() {
            let _ = self.take_regions_for_clip(delta.clip_id);
            if !delta.before_regions.is_empty() {
                self.install_regions_for_clip(delta.clip_id, &delta.before_regions);
            }
        }
        self.revision = tx.base_revision;
        self.redo_stack.push(tx.clone());
        Ok(tx)
    }

    pub fn redo_last(&mut self) -> Result<StripSilenceBatchTx, StripSilenceError> {
        let tx = self
            .redo_stack
            .pop()
            .ok_or(StripSilenceError::NothingToRedo)?;
        for delta in &tx.deltas {
            let _ = self.take_regions_for_clip(delta.clip_id);
            if !delta.after_regions.is_empty() {
                self.install_regions_for_clip(delta.clip_id, &delta.after_regions);
            }
        }
        self.revision = tx.next_revision;
        self.undo_stack.push(tx.clone());
        Ok(tx)
    }

    fn take_regions_for_clip(&mut self, clip_id: ClipId) -> Vec<StrippedClipRecord> {
        let Some(ids) = self.clip_to_regions.remove(&clip_id) else {
            return Vec::new();
        };
        let mut removed = Vec::with_capacity(ids.len());
        for rid in ids {
            if let Some(rec) = self.stripped_regions.remove(&rid) {
                removed.push(rec);
            }
        }
        removed
    }

    fn install_regions_for_clip(&mut self, clip_id: ClipId, regions: &[StrippedClipRecord]) {
        if regions.is_empty() {
            self.clip_to_regions.remove(&clip_id);
            return;
        }
        let mut ids = Vec::with_capacity(regions.len());
        for rec in regions {
            ids.push(rec.region_id);
            self.stripped_regions.insert(rec.region_id, rec.clone());
        }
        self.clip_to_regions.insert(clip_id, ids);
    }
}
