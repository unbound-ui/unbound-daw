use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_THRESHOLD_DBFS: f64 = -120.0;
const MAX_THRESHOLD_DBFS: f64 = 0.0;
const MIN_LINEAR_AMPLITUDE: f64 = 1e-6;
const SPEC_VERSION: &str = "timeline_strip_silence_threshold_pad_split_v1";

pub fn spec_version() -> &'static str {
    SPEC_VERSION
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SliceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceAssetId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SilenceGateState {
    Silent,
    CandidateActive {
        start_frame: u64,
    },
    Active {
        start_frame: u64,
    },
    CandidateSilence {
        active_start_frame: u64,
        silence_start_frame: u64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripSilenceConfig {
    pub open_threshold_dbfs: f64,
    pub close_threshold_dbfs: f64,
    pub min_active_frames: u64,
    pub min_silence_frames: u64,
    pub pre_pad_frames: u64,
    pub post_pad_frames: u64,
    pub merge_overlapping_padded: bool,
    pub fade_in_frames: u32,
    pub fade_out_frames: u32,
    pub zero_cross_snap: bool,
    pub zero_cross_radius_frames: u64,
    pub analysis_window_frames: u64,
    pub sample_rate_hz: u32,
    pub max_output_slices: usize,
}

impl StripSilenceConfig {
    pub fn default_vocal(sample_rate_hz: u32) -> Self {
        let ms_to_frames = |ms: u64| -> u64 {
            let sr = u64::from(sample_rate_hz);
            sr.saturating_mul(ms) / 1000
        };
        Self {
            open_threshold_dbfs: -36.0,
            close_threshold_dbfs: -42.0,
            min_active_frames: ms_to_frames(80).max(1),
            min_silence_frames: ms_to_frames(150),
            pre_pad_frames: ms_to_frames(20),
            post_pad_frames: ms_to_frames(40),
            merge_overlapping_padded: true,
            fade_in_frames: ms_to_frames(5) as u32,
            fade_out_frames: ms_to_frames(10) as u32,
            zero_cross_snap: true,
            zero_cross_radius_frames: ms_to_frames(4),
            analysis_window_frames: ms_to_frames(10).max(1),
            sample_rate_hz,
            max_output_slices: 2048,
        }
    }

    pub fn hysteresis_db(&self) -> f64 {
        self.open_threshold_dbfs - self.close_threshold_dbfs
    }

    pub fn validate(&self) -> Result<(), StripSilenceError> {
        if self.sample_rate_hz == 0 {
            return Err(StripSilenceError::InvalidSampleRate);
        }
        if !self.open_threshold_dbfs.is_finite() || !self.close_threshold_dbfs.is_finite() {
            return Err(StripSilenceError::NonFiniteLevel);
        }
        if self.open_threshold_dbfs < MIN_THRESHOLD_DBFS
            || self.open_threshold_dbfs > MAX_THRESHOLD_DBFS
            || self.close_threshold_dbfs < MIN_THRESHOLD_DBFS
            || self.close_threshold_dbfs > MAX_THRESHOLD_DBFS
        {
            return Err(StripSilenceError::InvalidThresholdRange);
        }
        if self.close_threshold_dbfs > self.open_threshold_dbfs {
            return Err(StripSilenceError::InvalidHysteresisOrder);
        }
        if self.analysis_window_frames == 0 {
            return Err(StripSilenceError::InvalidAnalysisWindow);
        }
        if self.min_active_frames == 0 {
            return Err(StripSilenceError::InvalidMinActiveDuration);
        }
        if self.max_output_slices == 0 {
            return Err(StripSilenceError::InvalidMaxOutputSlices);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceClipSpan {
    pub clip_id: ClipId,
    pub asset_id: SourceAssetId,
    pub timeline_start_frame: u64,
    pub source_offset_frames: u64,
    pub length_frames: u64,
    pub sample_rate_hz: u32,
}

impl SourceClipSpan {
    pub fn validate(&self) -> Result<(), StripSilenceError> {
        if self.sample_rate_hz == 0 {
            return Err(StripSilenceError::InvalidSampleRate);
        }
        if self.length_frames == 0 {
            return Err(StripSilenceError::InvalidClipLength);
        }
        self.timeline_start_frame
            .checked_add(self.length_frames)
            .ok_or(StripSilenceError::ArithmeticOverflow)?;
        self.source_offset_frames
            .checked_add(self.length_frames)
            .ok_or(StripSilenceError::ArithmeticOverflow)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeFrame {
    pub frame_offset: u64,
    pub length_frames: u64,
    pub level_dbfs: f64,
    pub zero_cross_offset: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripSilenceSlice {
    pub slice_id: SliceId,
    pub origin_clip_id: ClipId,
    pub asset_id: SourceAssetId,
    pub raw_active_start_frame: u64,
    pub raw_active_end_frame: u64,
    pub padded_start_frame: u64,
    pub padded_end_frame: u64,
    pub timeline_start_frame: u64,
    pub timeline_end_frame: u64,
    pub source_offset_frames: u64,
    pub pre_pad_applied_frames: u64,
    pub post_pad_applied_frames: u64,
    pub fade_in_frames: u32,
    pub fade_out_frames: u32,
    pub peak_dbfs: f64,
    pub merged_count: usize,
}

impl StripSilenceSlice {
    pub fn length_frames(&self) -> u64 {
        self.padded_end_frame
            .saturating_sub(self.padded_start_frame)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedSilenceGap {
    pub start_frame: u64,
    pub end_frame: u64,
    pub duration_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StripSilenceStats {
    pub total_frames: u64,
    pub kept_frames: u64,
    pub removed_frames: u64,
    pub slice_count: usize,
    pub gap_count: usize,
    pub merged_region_count: usize,
    pub suppressed_short_active_count: usize,
    pub bridged_short_silence_count: usize,
    pub clamped_pre_pad_count: usize,
    pub clamped_post_pad_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripSilencePlan {
    pub origin_clip_id: ClipId,
    pub slices: Vec<StripSilenceSlice>,
    pub removed_gaps: Vec<RemovedSilenceGap>,
    pub stats: StripSilenceStats,
    pub slice_index: BTreeMap<SliceId, usize>,
    pub gap_boundaries: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StripSilenceError {
    InvalidSampleRate,
    InvalidThresholdRange,
    InvalidHysteresisOrder,
    NonFiniteLevel,
    InvalidAnalysisWindow,
    InvalidMinActiveDuration,
    InvalidMaxOutputSlices,
    InvalidClipLength,
    SampleRateMismatch,
    FrameRangeOutOfBounds,
    NonMonotonicFrameOffset,
    SliceLimitExceeded { limit: usize, actual: usize },
    ArithmeticOverflow,
    EmptySamples,
    InvariantViolation(String),
}

impl fmt::Display for StripSilenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率必须大于零"),
            Self::InvalidThresholdRange => write!(f, "门限电平超出允许范围（-120 至 0 dBFS）"),
            Self::InvalidHysteresisOrder => write!(f, "关闭门限电平不得高于开启门限电平"),
            Self::NonFiniteLevel => write!(f, "电平或参数包含非有限数值"),
            Self::InvalidAnalysisWindow => write!(f, "包络分析窗口帧数必须大于零"),
            Self::InvalidMinActiveDuration => write!(f, "最小保留有效帧数必须大于零"),
            Self::InvalidMaxOutputSlices => write!(f, "输出切片数量上限必须大于零"),
            Self::InvalidClipLength => write!(f, "源片段长度必须大于零"),
            Self::SampleRateMismatch => write!(f, "源片段采样率与静音切除配置不一致"),
            Self::FrameRangeOutOfBounds => write!(f, "包络帧区间超出源片段有效范围"),
            Self::NonMonotonicFrameOffset => write!(f, "包络帧起始偏移未严格单调递增且存在重叠"),
            Self::SliceLimitExceeded { limit, actual } => {
                write!(f, "输出切片数量 {actual} 超出上限 {limit}")
            }
            Self::ArithmeticOverflow => write!(f, "时间帧计算发生算术溢出"),
            Self::EmptySamples => write!(f, "输入音频采样为空，无法分析包络"),
            Self::InvariantViolation(detail) => write!(f, "静音切除切片不变量校验失败：{detail}"),
        }
    }
}

impl Error for StripSilenceError {}

#[derive(Debug, Clone)]
struct RawRegion {
    raw_start: u64,
    raw_end: u64,
    padded_start: u64,
    padded_end: u64,
    peak_dbfs: f64,
    merged_count: usize,
}

pub fn linear_to_dbfs(amplitude: f64) -> f64 {
    if !amplitude.is_finite() || amplitude <= MIN_LINEAR_AMPLITUDE {
        return MIN_THRESHOLD_DBFS;
    }
    let db = 20.0 * amplitude.log10();
    db.clamp(MIN_THRESHOLD_DBFS, MAX_THRESHOLD_DBFS)
}

pub fn analyze_samples_to_envelope(
    samples: &[f32],
    window_frames: u64,
    mode: DetectionMode,
) -> Result<Vec<EnvelopeFrame>, StripSilenceError> {
    if window_frames == 0 {
        return Err(StripSilenceError::InvalidAnalysisWindow);
    }
    if samples.is_empty() {
        return Err(StripSilenceError::EmptySamples);
    }
    let chunk_size =
        usize::try_from(window_frames).map_err(|_| StripSilenceError::ArithmeticOverflow)?;
    let mut frames = Vec::new();
    let mut offset: u64 = 0;

    for chunk in samples.chunks(chunk_size) {
        let mut peak: f64 = 0.0;
        let mut sum_sq: f64 = 0.0;
        let mut zero_cross: Option<i64> = None;

        for (idx, sample) in chunk.iter().enumerate() {
            let value = f64::from(*sample);
            if !value.is_finite() {
                return Err(StripSilenceError::NonFiniteLevel);
            }
            let mag = value.abs();
            if mag > peak {
                peak = mag;
            }
            sum_sq += value * value;
            if zero_cross.is_none() && idx > 0 {
                let prev = f64::from(chunk[idx - 1]);
                if (prev < 0.0 && value >= 0.0) || (prev > 0.0 && value <= 0.0) {
                    zero_cross = i64::try_from(idx).ok();
                }
            }
        }

        let level = match mode {
            DetectionMode::Peak => linear_to_dbfs(peak),
            DetectionMode::Rms => {
                let count = chunk.len() as f64;
                linear_to_dbfs((sum_sq / count).sqrt())
            }
        };
        let len = u64::try_from(chunk.len()).map_err(|_| StripSilenceError::ArithmeticOverflow)?;
        frames.push(EnvelopeFrame {
            frame_offset: offset,
            length_frames: len,
            level_dbfs: level,
            zero_cross_offset: zero_cross,
        });
        offset = offset
            .checked_add(len)
            .ok_or(StripSilenceError::ArithmeticOverflow)?;
    }

    Ok(frames)
}

fn validate_frames(
    clip: &SourceClipSpan,
    frames: &[EnvelopeFrame],
) -> Result<(), StripSilenceError> {
    let mut prev_end: u64 = 0;
    for (idx, frame) in frames.iter().enumerate() {
        if !frame.level_dbfs.is_finite() {
            return Err(StripSilenceError::NonFiniteLevel);
        }
        let end = frame
            .frame_offset
            .checked_add(frame.length_frames)
            .ok_or(StripSilenceError::ArithmeticOverflow)?;
        if end > clip.length_frames {
            return Err(StripSilenceError::FrameRangeOutOfBounds);
        }
        if idx > 0 && frame.frame_offset < prev_end {
            return Err(StripSilenceError::NonMonotonicFrameOffset);
        }
        prev_end = end;
    }
    Ok(())
}

fn snap_boundary(
    frame_pos: u64,
    hint: Option<i64>,
    radius: u64,
    clip_length: u64,
    enabled: bool,
) -> u64 {
    if !enabled {
        return frame_pos.min(clip_length);
    }
    let Some(delta) = hint else {
        return frame_pos.min(clip_length);
    };
    let radius_i64 = match i64::try_from(radius) {
        Ok(val) => val,
        Err(_) => return frame_pos.min(clip_length),
    };
    if delta.abs() > radius_i64 {
        return frame_pos.min(clip_length);
    }
    if delta >= 0 {
        frame_pos.saturating_add(delta as u64).min(clip_length)
    } else {
        frame_pos.saturating_sub(delta.unsigned_abs())
    }
}

fn clamp_fade_frames(slice_len: u64, requested_in: u32, requested_out: u32) -> (u32, u32) {
    let half = slice_len / 2;
    let half_u32 = match u32::try_from(half) {
        Ok(v) => v,
        Err(_) => u32::MAX,
    };
    (requested_in.min(half_u32), requested_out.min(half_u32))
}

pub fn plan_strip_silence(
    clip: &SourceClipSpan,
    frames: &[EnvelopeFrame],
    config: &StripSilenceConfig,
) -> Result<StripSilencePlan, StripSilenceError> {
    clip.validate()?;
    config.validate()?;
    if clip.sample_rate_hz != config.sample_rate_hz {
        return Err(StripSilenceError::SampleRateMismatch);
    }
    validate_frames(clip, frames)?;

    let mut stats = StripSilenceStats {
        total_frames: clip.length_frames,
        ..StripSilenceStats::default()
    };

    let mut active_segments: Vec<(u64, u64, f64)> = Vec::new();
    let mut state = SilenceGateState::Silent;
    let mut current_peak = MIN_THRESHOLD_DBFS;
    let mut active_start_hint: Option<i64> = None;
    let mut active_end_hint: Option<i64> = None;
    let mut raw_hints: Vec<(Option<i64>, Option<i64>)> = Vec::new();

    for frame in frames {
        let frame_start = frame.frame_offset;
        let frame_end = frame.frame_offset.saturating_add(frame.length_frames);
        let level = frame.level_dbfs;

        match state {
            SilenceGateState::Silent => {
                if level >= config.open_threshold_dbfs {
                    current_peak = level;
                    active_start_hint = frame.zero_cross_offset;
                    active_end_hint = frame.zero_cross_offset;
                    if frame.length_frames >= config.min_active_frames {
                        state = SilenceGateState::Active {
                            start_frame: frame_start,
                        };
                    } else {
                        state = SilenceGateState::CandidateActive {
                            start_frame: frame_start,
                        };
                    }
                }
            }
            SilenceGateState::CandidateActive { start_frame } => {
                if level >= config.close_threshold_dbfs {
                    if level > current_peak {
                        current_peak = level;
                    }
                    active_end_hint = frame.zero_cross_offset;
                    if frame_end.saturating_sub(start_frame) >= config.min_active_frames {
                        state = SilenceGateState::Active { start_frame };
                    }
                } else {
                    stats.suppressed_short_active_count += 1;
                    state = SilenceGateState::Silent;
                    current_peak = MIN_THRESHOLD_DBFS;
                    active_start_hint = None;
                    active_end_hint = None;
                }
            }
            SilenceGateState::Active { start_frame } => {
                if level >= config.close_threshold_dbfs {
                    if level > current_peak {
                        current_peak = level;
                    }
                    active_end_hint = frame.zero_cross_offset;
                } else if frame.length_frames >= config.min_silence_frames {
                    active_segments.push((start_frame, frame_start, current_peak));
                    raw_hints.push((active_start_hint, active_end_hint));
                    state = SilenceGateState::Silent;
                    current_peak = MIN_THRESHOLD_DBFS;
                    active_start_hint = None;
                    active_end_hint = None;
                } else {
                    state = SilenceGateState::CandidateSilence {
                        active_start_frame: start_frame,
                        silence_start_frame: frame_start,
                    };
                }
            }
            SilenceGateState::CandidateSilence {
                active_start_frame,
                silence_start_frame,
            } => {
                if level >= config.open_threshold_dbfs {
                    stats.bridged_short_silence_count += 1;
                    if level > current_peak {
                        current_peak = level;
                    }
                    active_end_hint = frame.zero_cross_offset;
                    state = SilenceGateState::Active {
                        start_frame: active_start_frame,
                    };
                } else if frame_end.saturating_sub(silence_start_frame) >= config.min_silence_frames
                {
                    active_segments.push((active_start_frame, silence_start_frame, current_peak));
                    raw_hints.push((active_start_hint, active_end_hint));
                    state = SilenceGateState::Silent;
                    current_peak = MIN_THRESHOLD_DBFS;
                    active_start_hint = None;
                    active_end_hint = None;
                }
            }
        }
    }

    match state {
        SilenceGateState::Active { start_frame } => {
            if let Some(last) = frames.last() {
                let end = last.frame_offset.saturating_add(last.length_frames);
                active_segments.push((start_frame, end, current_peak));
                raw_hints.push((active_start_hint, active_end_hint));
            }
        }
        SilenceGateState::CandidateSilence {
            active_start_frame,
            silence_start_frame,
        } => {
            active_segments.push((active_start_frame, silence_start_frame, current_peak));
            raw_hints.push((active_start_hint, active_end_hint));
        }
        SilenceGateState::CandidateActive { .. } => {
            stats.suppressed_short_active_count += 1;
        }
        SilenceGateState::Silent => {}
    }

    let mut regions: Vec<RawRegion> = Vec::with_capacity(active_segments.len());
    for ((raw_start, raw_end, peak_dbfs), (start_hint, end_hint)) in
        active_segments.into_iter().zip(raw_hints.into_iter())
    {
        if raw_end <= raw_start {
            continue;
        }
        let snapped_start = snap_boundary(
            raw_start,
            start_hint,
            config.zero_cross_radius_frames,
            clip.length_frames,
            config.zero_cross_snap,
        );
        let snapped_end = snap_boundary(
            raw_end,
            end_hint,
            config.zero_cross_radius_frames,
            clip.length_frames,
            config.zero_cross_snap,
        );
        let effective_start = snapped_start.min(raw_start);
        let effective_end = snapped_end.max(raw_end);

        let clamped_pre = effective_start < config.pre_pad_frames;
        let padded_start = effective_start.saturating_sub(config.pre_pad_frames);
        let padded_end_unclamped = effective_end.saturating_add(config.post_pad_frames);
        let clamped_post = padded_end_unclamped > clip.length_frames;
        let padded_end = padded_end_unclamped.min(clip.length_frames);

        if clamped_pre {
            stats.clamped_pre_pad_count += 1;
        }
        if clamped_post {
            stats.clamped_post_pad_count += 1;
        }

        regions.push(RawRegion {
            raw_start,
            raw_end,
            padded_start,
            padded_end,
            peak_dbfs,
            merged_count: 1,
        });
    }

    let mut resolved: Vec<RawRegion> = Vec::with_capacity(regions.len());
    for region in regions {
        if let Some(prev) = resolved.last_mut()
            && region.padded_start <= prev.padded_end
        {
            if config.merge_overlapping_padded {
                prev.raw_end = prev.raw_end.max(region.raw_end);
                prev.padded_end = prev.padded_end.max(region.padded_end);
                if region.peak_dbfs > prev.peak_dbfs {
                    prev.peak_dbfs = region.peak_dbfs;
                }
                prev.merged_count += region.merged_count;
                stats.merged_region_count += 1;
                continue;
            }
            let midpoint = prev.padded_end.saturating_add(region.padded_start) / 2;
            let split = midpoint
                .max(prev.raw_end.min(region.raw_start))
                .min(clip.length_frames);
            prev.padded_end = prev.padded_end.min(split);
            let mut adjusted = region;
            adjusted.padded_start = adjusted.padded_start.max(split);
            if adjusted.padded_end > adjusted.padded_start {
                resolved.push(adjusted);
            }
            continue;
        }
        resolved.push(region);
    }

    if resolved.len() > config.max_output_slices {
        return Err(StripSilenceError::SliceLimitExceeded {
            limit: config.max_output_slices,
            actual: resolved.len(),
        });
    }

    let mut slices = Vec::with_capacity(resolved.len());
    let mut slice_index = BTreeMap::new();
    let mut removed_gaps = Vec::new();
    let mut gap_boundaries = BTreeSet::new();
    let mut cursor: u64 = 0;

    for (idx, region) in resolved.into_iter().enumerate() {
        if region.padded_start > cursor {
            let gap_len = region.padded_start.saturating_sub(cursor);
            removed_gaps.push(RemovedSilenceGap {
                start_frame: cursor,
                end_frame: region.padded_start,
                duration_frames: gap_len,
            });
            gap_boundaries.insert(cursor);
            gap_boundaries.insert(region.padded_start);
            stats.removed_frames = stats.removed_frames.saturating_add(gap_len);
        }

        let slice_len = region.padded_end.saturating_sub(region.padded_start);
        let (fade_in_frames, fade_out_frames) =
            clamp_fade_frames(slice_len, config.fade_in_frames, config.fade_out_frames);
        let timeline_start = clip
            .timeline_start_frame
            .checked_add(region.padded_start)
            .ok_or(StripSilenceError::ArithmeticOverflow)?;
        let timeline_end = clip
            .timeline_start_frame
            .checked_add(region.padded_end)
            .ok_or(StripSilenceError::ArithmeticOverflow)?;
        let source_offset = clip
            .source_offset_frames
            .checked_add(region.padded_start)
            .ok_or(StripSilenceError::ArithmeticOverflow)?;
        let slice_id =
            SliceId(u64::try_from(idx + 1).map_err(|_| StripSilenceError::ArithmeticOverflow)?);

        let pre_pad_applied = region.raw_start.saturating_sub(region.padded_start);
        let post_pad_applied = region.padded_end.saturating_sub(region.raw_end);

        slice_index.insert(slice_id, idx);
        stats.kept_frames = stats.kept_frames.saturating_add(slice_len);

        slices.push(StripSilenceSlice {
            slice_id,
            origin_clip_id: clip.clip_id,
            asset_id: clip.asset_id,
            raw_active_start_frame: region.raw_start,
            raw_active_end_frame: region.raw_end,
            padded_start_frame: region.padded_start,
            padded_end_frame: region.padded_end,
            timeline_start_frame: timeline_start,
            timeline_end_frame: timeline_end,
            source_offset_frames: source_offset,
            pre_pad_applied_frames: pre_pad_applied,
            post_pad_applied_frames: post_pad_applied,
            fade_in_frames,
            fade_out_frames,
            peak_dbfs: region.peak_dbfs,
            merged_count: region.merged_count,
        });
        cursor = region.padded_end;
    }

    if cursor < clip.length_frames {
        let gap_len = clip.length_frames.saturating_sub(cursor);
        removed_gaps.push(RemovedSilenceGap {
            start_frame: cursor,
            end_frame: clip.length_frames,
            duration_frames: gap_len,
        });
        gap_boundaries.insert(cursor);
        gap_boundaries.insert(clip.length_frames);
        stats.removed_frames = stats.removed_frames.saturating_add(gap_len);
    }

    stats.slice_count = slices.len();
    stats.gap_count = removed_gaps.len();

    let plan = StripSilencePlan {
        origin_clip_id: clip.clip_id,
        slices,
        removed_gaps,
        stats,
        slice_index,
        gap_boundaries,
    };
    verify_plan_invariants(clip, &plan, config)?;
    Ok(plan)
}

pub fn plan_strip_silence_from_samples(
    clip: &SourceClipSpan,
    samples: &[f32],
    mode: DetectionMode,
    config: &StripSilenceConfig,
) -> Result<StripSilencePlan, StripSilenceError> {
    let frames = analyze_samples_to_envelope(samples, config.analysis_window_frames, mode)?;
    plan_strip_silence(clip, &frames, config)
}

pub fn verify_plan_invariants(
    clip: &SourceClipSpan,
    plan: &StripSilencePlan,
    config: &StripSilenceConfig,
) -> Result<(), StripSilenceError> {
    if plan.origin_clip_id != clip.clip_id {
        return Err(StripSilenceError::InvariantViolation(
            "计划归属片段编号与源片段不一致".to_string(),
        ));
    }
    if plan.slices.len() > config.max_output_slices {
        return Err(StripSilenceError::InvariantViolation(
            "切片数量超出配置上限".to_string(),
        ));
    }
    if plan.slice_index.len() != plan.slices.len() {
        return Err(StripSilenceError::InvariantViolation(
            "切片索引表大小与切片列表不一致".to_string(),
        ));
    }

    let mut prev_end: u64 = 0;
    let mut kept_sum: u64 = 0;

    for (idx, slice) in plan.slices.iter().enumerate() {
        if slice.padded_end_frame <= slice.padded_start_frame {
            return Err(StripSilenceError::InvariantViolation(
                "存在长度为零或反转的切片区间".to_string(),
            ));
        }
        if slice.padded_end_frame > clip.length_frames {
            return Err(StripSilenceError::InvariantViolation(
                "切片右边界超出源片段总长度".to_string(),
            ));
        }
        if idx > 0 && slice.padded_start_frame < prev_end {
            return Err(StripSilenceError::InvariantViolation(
                "输出切片之间存在非法重叠".to_string(),
            ));
        }
        let slice_len = slice.length_frames();
        if u64::from(slice.fade_in_frames) > slice_len / 2
            || u64::from(slice.fade_out_frames) > slice_len / 2
        {
            return Err(StripSilenceError::InvariantViolation(
                "淡入或淡出帧数超出切片长度的一半".to_string(),
            ));
        }
        if plan.slice_index.get(&slice.slice_id) != Some(&idx) {
            return Err(StripSilenceError::InvariantViolation(
                "切片索引映射与实际下标不一致".to_string(),
            ));
        }
        kept_sum = kept_sum.saturating_add(slice_len);
        prev_end = slice.padded_end_frame;
    }

    let mut removed_sum: u64 = 0;
    for gap in &plan.removed_gaps {
        if gap.end_frame <= gap.start_frame
            || gap.end_frame.saturating_sub(gap.start_frame) != gap.duration_frames
        {
            return Err(StripSilenceError::InvariantViolation(
                "移除静音区间边界或时长不一致".to_string(),
            ));
        }
        removed_sum = removed_sum.saturating_add(gap.duration_frames);
    }

    if kept_sum.saturating_add(removed_sum) != clip.length_frames {
        return Err(StripSilenceError::InvariantViolation(
            "保留帧数与移除静音帧数之和不等于源片段总长度".to_string(),
        ));
    }
    if plan.stats.kept_frames != kept_sum || plan.stats.removed_frames != removed_sum {
        return Err(StripSilenceError::InvariantViolation(
            "统计摘要帧数与明细汇总不一致".to_string(),
        ));
    }
    Ok(())
}

pub fn summarize_plan_zh(plan: &StripSilencePlan) -> String {
    format!(
        "片段 {} 静音切除完成：保留 {} 个切片（{} 帧），移除 {} 段静音（{} 帧），合并 {} 处重叠，抑制 {} 处短瞬态，桥接 {} 处短静音",
        plan.origin_clip_id.0,
        plan.stats.slice_count,
        plan.stats.kept_frames,
        plan.stats.gap_count,
        plan.stats.removed_frames,
        plan.stats.merged_region_count,
        plan.stats.suppressed_short_active_count,
        plan.stats.bridged_short_silence_count,
    )
}

#[cfg(test)]
mod tests;
