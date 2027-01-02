use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_DBFS_FLOOR: f64 = -120.0;
const MAX_DBFS_CEILING: f64 = 0.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_DURATION_FRAMES: u64 = 100_000_000;
const DEFAULT_OPEN_DBFS: f64 = -36.0;
const DEFAULT_CLOSE_DBFS: f64 = -42.0;

#[derive(Debug, Clone, PartialEq)]
pub enum StripSilenceError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidThresholdRange {
        field: &'static str,
        value_dbfs: f64,
    },
    InvalidThresholdOrder {
        open_threshold_dbfs: f64,
        close_threshold_dbfs: f64,
    },
    InvalidDuration {
        field: &'static str,
        frames: u64,
    },
    InvalidRmsWindow {
        rms_window_frames: usize,
    },
    InvalidFadeConfiguration {
        fade_in_frames: u64,
        fade_out_frames: u64,
        max_allowed_frames: u64,
    },
    InvalidMilliseconds {
        ms: f64,
    },
    InvalidClipRange {
        clip_id: u64,
        start_frame: u64,
        end_frame: u64,
    },
    DuplicateClipId {
        clip_id: u64,
    },
    InvalidSampleValue {
        clip_id: u64,
        frame_index: usize,
        value: f64,
    },
    EnvelopeLengthMismatch {
        clip_id: u64,
        expected_frames: usize,
        actual_frames: usize,
    },
    EmptyBatch,
}

impl fmt::Display for StripSilenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidThresholdRange { field, value_dbfs } => {
                write!(
                    f,
                    "门限字段 {field} 的值 {value_dbfs:.2} dBFS 超出有效范围 [{MIN_DBFS_FLOOR:.1}, {MAX_DBFS_CEILING:.1}] 或不是有限数值"
                )
            }
            Self::InvalidThresholdOrder {
                open_threshold_dbfs,
                close_threshold_dbfs,
            } => {
                write!(
                    f,
                    "滞回门限顺序无效：闭合门限 ({close_threshold_dbfs:.2} dBFS) 必须小于或等于开启门限 ({open_threshold_dbfs:.2} dBFS)"
                )
            }
            Self::InvalidDuration { field, frames } => {
                write!(
                    f,
                    "时长参数 {field} 无效：{frames} 帧超出允许上限 {MAX_DURATION_FRAMES} 帧"
                )
            }
            Self::InvalidRmsWindow { rms_window_frames } => {
                write!(f, "RMS 检测窗口大小无效：{rms_window_frames}，必须大于 0")
            }
            Self::InvalidFadeConfiguration {
                fade_in_frames,
                fade_out_frames,
                max_allowed_frames,
            } => {
                write!(
                    f,
                    "淡入淡出时长配置无效：淡入 {fade_in_frames} 帧、淡出 {fade_out_frames} 帧超过允许上限 {max_allowed_frames} 帧"
                )
            }
            Self::InvalidMilliseconds { ms } => {
                write!(f, "毫秒值无效：{ms}，必须为非负有限数值")
            }
            Self::InvalidClipRange {
                clip_id,
                start_frame,
                end_frame,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 的时间范围无效：起点 {start_frame} 必须小于终点 {end_frame}"
                )
            }
            Self::DuplicateClipId { clip_id } => {
                write!(f, "批量处理中存在重复片段标识：{clip_id}")
            }
            Self::InvalidSampleValue {
                clip_id,
                frame_index,
                value,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 在第 {frame_index} 帧存在非有限采样值：{value}"
                )
            }
            Self::EnvelopeLengthMismatch {
                clip_id,
                expected_frames,
                actual_frames,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 的包络长度不匹配：期望 {expected_frames} 帧，实际 {actual_frames} 帧"
                )
            }
            Self::EmptyBatch => write!(f, "批量静音剥离输入列表为空"),
        }
    }
}

impl std::error::Error for StripSilenceError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeCurveShape {
    Linear,
    EqualPower,
    Exponential,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverlapMergePolicy {
    MergeAdjacent,
    ClampAtMidpoint,
    KeepSeparate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GateState {
    Closed,
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DetectionMode {
    Peak,
    RmsWindow,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripSilenceConfig {
    pub sample_rate_hz: u32,
    pub open_threshold_dbfs: f64,
    pub close_threshold_dbfs: f64,
    pub min_silence_frames: u64,
    pub min_active_frames: u64,
    pub pre_pad_frames: u64,
    pub post_pad_frames: u64,
    pub merge_gap_frames: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub fade_curve: FadeCurveShape,
    pub overlap_policy: OverlapMergePolicy,
    pub detection_mode: DetectionMode,
    pub rms_window_frames: usize,
}

impl StripSilenceConfig {
    pub fn default_for_sample_rate(sample_rate_hz: u32) -> Result<Self, StripSilenceError> {
        validate_sample_rate(sample_rate_hz)?;
        let min_silence_frames = ms_to_frames(120.0, sample_rate_hz)?;
        let min_active_frames = ms_to_frames(40.0, sample_rate_hz)?;
        let pre_pad_frames = ms_to_frames(15.0, sample_rate_hz)?;
        let post_pad_frames = ms_to_frames(60.0, sample_rate_hz)?;
        let fade_in_frames = ms_to_frames(5.0, sample_rate_hz)?;
        let fade_out_frames = ms_to_frames(15.0, sample_rate_hz)?;
        let rms_frames = ms_to_frames(10.0, sample_rate_hz)?;
        let rms_window_frames = usize::try_from(rms_frames.max(1)).map_err(|_| {
            StripSilenceError::InvalidRmsWindow {
                rms_window_frames: usize::MAX,
            }
        })?;
        let config = Self {
            sample_rate_hz,
            open_threshold_dbfs: DEFAULT_OPEN_DBFS,
            close_threshold_dbfs: DEFAULT_CLOSE_DBFS,
            min_silence_frames,
            min_active_frames,
            pre_pad_frames,
            post_pad_frames,
            merge_gap_frames: 0,
            fade_in_frames,
            fade_out_frames,
            fade_curve: FadeCurveShape::EqualPower,
            overlap_policy: OverlapMergePolicy::MergeAdjacent,
            detection_mode: DetectionMode::Peak,
            rms_window_frames,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), StripSilenceError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_threshold("open_threshold_dbfs", self.open_threshold_dbfs)?;
        validate_threshold("close_threshold_dbfs", self.close_threshold_dbfs)?;
        if self.close_threshold_dbfs > self.open_threshold_dbfs {
            return Err(StripSilenceError::InvalidThresholdOrder {
                open_threshold_dbfs: self.open_threshold_dbfs,
                close_threshold_dbfs: self.close_threshold_dbfs,
            });
        }
        validate_duration("min_silence_frames", self.min_silence_frames)?;
        validate_duration("min_active_frames", self.min_active_frames)?;
        validate_duration("pre_pad_frames", self.pre_pad_frames)?;
        validate_duration("post_pad_frames", self.post_pad_frames)?;
        validate_duration("merge_gap_frames", self.merge_gap_frames)?;
        if self.fade_in_frames > MAX_DURATION_FRAMES || self.fade_out_frames > MAX_DURATION_FRAMES {
            return Err(StripSilenceError::InvalidFadeConfiguration {
                fade_in_frames: self.fade_in_frames,
                fade_out_frames: self.fade_out_frames,
                max_allowed_frames: MAX_DURATION_FRAMES,
            });
        }
        if self.detection_mode == DetectionMode::RmsWindow && self.rms_window_frames == 0 {
            return Err(StripSilenceError::InvalidRmsWindow {
                rms_window_frames: self.rms_window_frames,
            });
        }
        Ok(())
    }

    pub fn open_threshold_linear(&self) -> f64 {
        dbfs_to_linear(self.open_threshold_dbfs)
    }

    pub fn close_threshold_linear(&self) -> f64 {
        dbfs_to_linear(self.close_threshold_dbfs)
    }

    pub fn hysteresis_db(&self) -> f64 {
        self.open_threshold_dbfs - self.close_threshold_dbfs
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceClip {
    pub clip_id: u64,
    pub timeline_start_frame: u64,
    pub timeline_end_frame: u64,
    pub source_offset_frame: u64,
    pub label: String,
}

impl SourceClip {
    pub fn validate(&self) -> Result<(), StripSilenceError> {
        if self.timeline_start_frame >= self.timeline_end_frame {
            return Err(StripSilenceError::InvalidClipRange {
                clip_id: self.clip_id,
                start_frame: self.timeline_start_frame,
                end_frame: self.timeline_end_frame,
            });
        }
        Ok(())
    }

    pub fn frame_len(&self) -> Result<u64, StripSilenceError> {
        self.validate()?;
        Ok(self.timeline_end_frame - self.timeline_start_frame)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RawRegion {
    pub start_frame: u64,
    pub end_frame: u64,
    pub peak_linear: f64,
    pub peak_dbfs: f64,
}

impl RawRegion {
    pub fn frame_len(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SplitClip {
    pub parent_clip_id: u64,
    pub part_index: usize,
    pub timeline_start_frame: u64,
    pub timeline_end_frame: u64,
    pub source_offset_frame: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub fade_curve: FadeCurveShape,
    pub peak_dbfs: f64,
    pub merged_from_count: usize,
    pub crossfade_with_previous_frames: u64,
}

impl SplitClip {
    pub fn frame_len(&self) -> u64 {
        self.timeline_end_frame
            .saturating_sub(self.timeline_start_frame)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SilenceGap {
    pub start_frame: u64,
    pub end_frame: u64,
}

impl SilenceGap {
    pub fn duration_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipStripResult {
    pub source_clip_id: u64,
    pub raw_active_count: usize,
    pub removed_short_active_count: usize,
    pub bridged_short_silence_count: usize,
    pub merged_overlap_count: usize,
    pub kept_clips: Vec<SplitClip>,
    pub removed_silences: Vec<SilenceGap>,
    pub total_kept_frames: u64,
    pub total_removed_frames: u64,
    pub retention_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchStripReport {
    pub results: BTreeMap<u64, ClipStripResult>,
    pub processed_clip_ids: BTreeSet<u64>,
    pub all_kept_clips: Vec<SplitClip>,
    pub total_input_clips: usize,
    pub total_output_clips: usize,
    pub total_input_frames: u64,
    pub total_kept_frames: u64,
    pub total_removed_frames: u64,
    pub overall_retention_ratio: f64,
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), StripSilenceError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(StripSilenceError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_threshold(field: &'static str, value_dbfs: f64) -> Result<(), StripSilenceError> {
    if !value_dbfs.is_finite() || !(MIN_DBFS_FLOOR..=MAX_DBFS_CEILING).contains(&value_dbfs) {
        return Err(StripSilenceError::InvalidThresholdRange { field, value_dbfs });
    }
    Ok(())
}

fn validate_duration(field: &'static str, frames: u64) -> Result<(), StripSilenceError> {
    if frames > MAX_DURATION_FRAMES {
        return Err(StripSilenceError::InvalidDuration { field, frames });
    }
    Ok(())
}

pub fn linear_to_dbfs(amplitude: f64) -> f64 {
    if !amplitude.is_finite() || amplitude <= 0.0 {
        return MIN_DBFS_FLOOR;
    }
    let db = 20.0 * amplitude.log10();
    db.clamp(MIN_DBFS_FLOOR, MAX_DBFS_CEILING)
}

pub fn dbfs_to_linear(dbfs: f64) -> f64 {
    if !dbfs.is_finite() || dbfs <= MIN_DBFS_FLOOR {
        return 0.0;
    }
    let clamped = dbfs.min(MAX_DBFS_CEILING);
    10.0_f64.powf(clamped / 20.0)
}

pub fn ms_to_frames(ms: f64, sample_rate_hz: u32) -> Result<u64, StripSilenceError> {
    validate_sample_rate(sample_rate_hz)?;
    if !ms.is_finite() || ms < 0.0 {
        return Err(StripSilenceError::InvalidMilliseconds { ms });
    }
    let frames = (ms * f64::from(sample_rate_hz) / 1000.0).round();
    if !frames.is_finite() || frames < 0.0 || frames > MAX_DURATION_FRAMES as f64 {
        return Err(StripSilenceError::InvalidMilliseconds { ms });
    }
    Ok(frames as u64)
}

pub fn frames_to_ms(frames: u64, sample_rate_hz: u32) -> Result<f64, StripSilenceError> {
    validate_sample_rate(sample_rate_hz)?;
    Ok((frames as f64) * 1000.0 / f64::from(sample_rate_hz))
}

pub fn build_envelope(
    samples: &[f64],
    mode: DetectionMode,
    rms_window_frames: usize,
    clip_id: u64,
) -> Result<Vec<f64>, StripSilenceError> {
    for (idx, value) in samples.iter().enumerate() {
        if !value.is_finite() {
            return Err(StripSilenceError::InvalidSampleValue {
                clip_id,
                frame_index: idx,
                value: *value,
            });
        }
    }
    if mode == DetectionMode::Peak {
        return Ok(samples.iter().map(|s| s.abs()).collect());
    }
    if rms_window_frames == 0 {
        return Err(StripSilenceError::InvalidRmsWindow { rms_window_frames });
    }
    let mut envelope = Vec::with_capacity(samples.len());
    let mut running_sum_sq = 0.0_f64;
    let half = rms_window_frames / 2;
    let mut cur_start = 0usize;
    let mut cur_end = 0usize;
    for i in 0..samples.len() {
        let win_start = i.saturating_sub(half);
        let win_end = (i + rms_window_frames - half).min(samples.len());
        while cur_end < win_end {
            let s = samples[cur_end];
            running_sum_sq += s * s;
            cur_end += 1;
        }
        while cur_start < win_start {
            let s = samples[cur_start];
            running_sum_sq = (running_sum_sq - s * s).max(0.0);
            cur_start += 1;
        }
        let count = (cur_end - cur_start).max(1) as f64;
        envelope.push((running_sum_sq / count).sqrt());
    }
    Ok(envelope)
}

pub fn detect_hysteresis_regions(
    envelope: &[f64],
    config: &StripSilenceConfig,
    clip_id: u64,
) -> Result<Vec<RawRegion>, StripSilenceError> {
    config.validate()?;
    let open_lin = config.open_threshold_linear();
    let close_lin = config.close_threshold_linear();
    let mut state = GateState::Closed;
    let mut region_start: u64 = 0;
    let mut peak_linear = 0.0_f64;
    let mut regions = Vec::new();
    for (idx, level) in envelope.iter().enumerate() {
        if !level.is_finite() || *level < 0.0 {
            return Err(StripSilenceError::InvalidSampleValue {
                clip_id,
                frame_index: idx,
                value: *level,
            });
        }
        let frame = idx as u64;
        match state {
            GateState::Closed => {
                if *level >= open_lin {
                    state = GateState::Open;
                    region_start = frame;
                    peak_linear = *level;
                }
            }
            GateState::Open => {
                if *level > peak_linear {
                    peak_linear = *level;
                }
                if *level < close_lin {
                    if frame > region_start {
                        regions.push(RawRegion {
                            start_frame: region_start,
                            end_frame: frame,
                            peak_linear,
                            peak_dbfs: linear_to_dbfs(peak_linear),
                        });
                    }
                    state = GateState::Closed;
                    peak_linear = 0.0;
                }
            }
        }
    }
    if state == GateState::Open {
        let end_frame = envelope.len() as u64;
        if end_frame > region_start {
            regions.push(RawRegion {
                start_frame: region_start,
                end_frame,
                peak_linear,
                peak_dbfs: linear_to_dbfs(peak_linear),
            });
        }
    }
    Ok(regions)
}

pub fn bridge_short_silences(
    regions: &[RawRegion],
    min_silence_frames: u64,
) -> (Vec<RawRegion>, usize) {
    let mut out: Vec<RawRegion> = Vec::with_capacity(regions.len());
    let mut bridged = 0usize;
    for region in regions {
        if let Some(last) = out.last_mut() {
            let gap = region.start_frame.saturating_sub(last.end_frame);
            if gap < min_silence_frames {
                last.end_frame = last.end_frame.max(region.end_frame);
                last.peak_linear = last.peak_linear.max(region.peak_linear);
                last.peak_dbfs = linear_to_dbfs(last.peak_linear);
                bridged += 1;
                continue;
            }
        }
        out.push(region.clone());
    }
    (out, bridged)
}

pub fn filter_short_actives(
    regions: &[RawRegion],
    min_active_frames: u64,
) -> (Vec<RawRegion>, usize) {
    let mut kept = Vec::with_capacity(regions.len());
    let mut removed = 0usize;
    for region in regions {
        if region.frame_len() < min_active_frames {
            removed += 1;
        } else {
            kept.push(region.clone());
        }
    }
    (kept, removed)
}

pub fn apply_padding(
    regions: &[RawRegion],
    clip_len: u64,
    pre_pad_frames: u64,
    post_pad_frames: u64,
) -> Vec<RawRegion> {
    regions
        .iter()
        .map(|r| {
            let start_frame = r.start_frame.saturating_sub(pre_pad_frames);
            let end_frame = r.end_frame.saturating_add(post_pad_frames).min(clip_len);
            RawRegion {
                start_frame,
                end_frame,
                peak_linear: r.peak_linear,
                peak_dbfs: r.peak_dbfs,
            }
        })
        .collect()
}

pub fn resolve_overlaps(
    regions: &[RawRegion],
    policy: OverlapMergePolicy,
    merge_gap_frames: u64,
) -> (Vec<(RawRegion, usize, u64)>, usize) {
    let mut out: Vec<(RawRegion, usize, u64)> = Vec::with_capacity(regions.len());
    let mut merged_count = 0usize;
    for region in regions {
        let mut current = region.clone();
        if let Some((last, count, _prev_xfade)) = out.last_mut() {
            let overlaps = current.start_frame <= last.end_frame;
            let within_gap = current.start_frame.saturating_sub(last.end_frame) <= merge_gap_frames;
            match policy {
                OverlapMergePolicy::MergeAdjacent => {
                    if overlaps || within_gap {
                        last.end_frame = last.end_frame.max(current.end_frame);
                        last.peak_linear = last.peak_linear.max(current.peak_linear);
                        last.peak_dbfs = linear_to_dbfs(last.peak_linear);
                        *count += 1;
                        merged_count += 1;
                        continue;
                    }
                    out.push((current, 1, 0));
                }
                OverlapMergePolicy::ClampAtMidpoint => {
                    if overlaps {
                        let midpoint = last.end_frame / 2
                            + current.start_frame / 2
                            + ((last.end_frame & 1) & (current.start_frame & 1));
                        let clamped_mid = midpoint
                            .max(last.start_frame.saturating_add(1))
                            .min(current.end_frame.saturating_sub(1));
                        last.end_frame = clamped_mid;
                        current.start_frame = clamped_mid;
                        out.push((current, 1, 0));
                    } else {
                        out.push((current, 1, 0));
                    }
                }
                OverlapMergePolicy::KeepSeparate => {
                    let xfade = if overlaps {
                        last.end_frame.saturating_sub(current.start_frame)
                    } else {
                        0
                    };
                    out.push((current, 1, xfade));
                }
            }
        } else {
            out.push((current, 1, 0));
        }
    }
    (out, merged_count)
}

pub fn compute_clamped_fades(
    region_len: u64,
    requested_fade_in: u64,
    requested_fade_out: u64,
) -> (u64, u64) {
    if region_len == 0 {
        return (0, 0);
    }
    let total = requested_fade_in.saturating_add(requested_fade_out);
    if total <= region_len {
        return (requested_fade_in, requested_fade_out);
    }
    let scaled_in =
        ((u128::from(requested_fade_in) * u128::from(region_len)) / u128::from(total)) as u64;
    let scaled_out = region_len.saturating_sub(scaled_in);
    (scaled_in, scaled_out)
}

pub fn fade_gain_at(
    position_frames: u64,
    fade_len_frames: u64,
    shape: FadeCurveShape,
    is_fade_in: bool,
) -> f64 {
    if fade_len_frames == 0 {
        return 1.0;
    }
    let clamped = position_frames.min(fade_len_frames) as f64;
    let raw_t = clamped / fade_len_frames as f64;
    let t = if is_fade_in { raw_t } else { 1.0 - raw_t };
    match shape {
        FadeCurveShape::Linear => t,
        FadeCurveShape::EqualPower => (t * std::f64::consts::FRAC_PI_2).sin(),
        FadeCurveShape::Exponential => t * t,
        FadeCurveShape::SCurve => t * t * (3.0 - 2.0 * t),
    }
}

fn collect_removed_silences(
    clip_start: u64,
    clip_len: u64,
    kept_clips: &[SplitClip],
) -> Vec<SilenceGap> {
    let mut gaps = Vec::new();
    let clip_end = clip_start.saturating_add(clip_len);
    let mut cursor = clip_start;
    for clip in kept_clips {
        if clip.timeline_start_frame > cursor {
            gaps.push(SilenceGap {
                start_frame: cursor,
                end_frame: clip.timeline_start_frame,
            });
        }
        cursor = cursor.max(clip.timeline_end_frame);
    }
    if cursor < clip_end {
        gaps.push(SilenceGap {
            start_frame: cursor,
            end_frame: clip_end,
        });
    }
    gaps
}

pub fn strip_silence_clip(
    clip: &SourceClip,
    samples: &[f64],
    config: &StripSilenceConfig,
) -> Result<ClipStripResult, StripSilenceError> {
    config.validate()?;
    let clip_len = clip.frame_len()?;
    let expected_len =
        usize::try_from(clip_len).map_err(|_| StripSilenceError::EnvelopeLengthMismatch {
            clip_id: clip.clip_id,
            expected_frames: usize::MAX,
            actual_frames: samples.len(),
        })?;
    if samples.len() != expected_len {
        return Err(StripSilenceError::EnvelopeLengthMismatch {
            clip_id: clip.clip_id,
            expected_frames: expected_len,
            actual_frames: samples.len(),
        });
    }

    let envelope = build_envelope(
        samples,
        config.detection_mode,
        config.rms_window_frames,
        clip.clip_id,
    )?;
    let raw_regions = detect_hysteresis_regions(&envelope, config, clip.clip_id)?;
    let raw_active_count = raw_regions.len();

    let (bridged_regions, bridged_short_silence_count) =
        bridge_short_silences(&raw_regions, config.min_silence_frames);
    let (filtered_regions, removed_short_active_count) =
        filter_short_actives(&bridged_regions, config.min_active_frames);
    let padded_regions = apply_padding(
        &filtered_regions,
        clip_len,
        config.pre_pad_frames,
        config.post_pad_frames,
    );
    let (resolved_regions, merged_overlap_count) = resolve_overlaps(
        &padded_regions,
        config.overlap_policy,
        config.merge_gap_frames,
    );

    let mut kept_clips = Vec::with_capacity(resolved_regions.len());
    for (idx, (region, merged_from_count, xfade_prev)) in resolved_regions.into_iter().enumerate() {
        let len = region.frame_len();
        if len == 0 {
            continue;
        }
        let (fade_in_frames, fade_out_frames) =
            compute_clamped_fades(len, config.fade_in_frames, config.fade_out_frames);
        let timeline_start_frame = clip.timeline_start_frame.saturating_add(region.start_frame);
        let timeline_end_frame = clip.timeline_start_frame.saturating_add(region.end_frame);
        let source_offset_frame = clip.source_offset_frame.saturating_add(region.start_frame);
        kept_clips.push(SplitClip {
            parent_clip_id: clip.clip_id,
            part_index: idx,
            timeline_start_frame,
            timeline_end_frame,
            source_offset_frame,
            fade_in_frames,
            fade_out_frames,
            fade_curve: config.fade_curve,
            peak_dbfs: region.peak_dbfs,
            merged_from_count,
            crossfade_with_previous_frames: xfade_prev,
        });
    }

    let removed_silences =
        collect_removed_silences(clip.timeline_start_frame, clip_len, &kept_clips);
    let total_removed_frames: u64 = removed_silences
        .iter()
        .map(SilenceGap::duration_frames)
        .sum();
    let total_kept_frames = clip_len.saturating_sub(total_removed_frames);
    let retention_ratio = if clip_len == 0 {
        0.0
    } else {
        (total_kept_frames as f64) / (clip_len as f64)
    };

    Ok(ClipStripResult {
        source_clip_id: clip.clip_id,
        raw_active_count,
        removed_short_active_count,
        bridged_short_silence_count,
        merged_overlap_count,
        kept_clips,
        removed_silences,
        total_kept_frames,
        total_removed_frames,
        retention_ratio,
    })
}

pub fn strip_silence_batch(
    items: &[(SourceClip, Vec<f64>)],
    config: &StripSilenceConfig,
) -> Result<BatchStripReport, StripSilenceError> {
    config.validate()?;
    if items.is_empty() {
        return Err(StripSilenceError::EmptyBatch);
    }
    let mut results = BTreeMap::new();
    let mut processed_clip_ids = BTreeSet::new();
    let mut all_kept_clips = Vec::new();
    let mut total_input_frames = 0u64;
    let mut total_kept_frames = 0u64;
    let mut total_removed_frames = 0u64;

    for (clip, samples) in items {
        if !processed_clip_ids.insert(clip.clip_id) {
            return Err(StripSilenceError::DuplicateClipId {
                clip_id: clip.clip_id,
            });
        }
        let clip_len = clip.frame_len()?;
        let res = strip_silence_clip(clip, samples, config)?;
        total_input_frames = total_input_frames.saturating_add(clip_len);
        total_kept_frames = total_kept_frames.saturating_add(res.total_kept_frames);
        total_removed_frames = total_removed_frames.saturating_add(res.total_removed_frames);
        all_kept_clips.extend(res.kept_clips.iter().cloned());
        results.insert(clip.clip_id, res);
    }

    all_kept_clips.sort_by_key(|c| (c.timeline_start_frame, c.parent_clip_id, c.part_index));
    let total_output_clips = all_kept_clips.len();
    let overall_retention_ratio = if total_input_frames == 0 {
        0.0
    } else {
        (total_kept_frames as f64) / (total_input_frames as f64)
    };

    Ok(BatchStripReport {
        results,
        processed_clip_ids,
        all_kept_clips,
        total_input_clips: items.len(),
        total_output_clips,
        total_input_frames,
        total_kept_frames,
        total_removed_frames,
        overall_retention_ratio,
    })
}

#[cfg(test)]
mod tests;
