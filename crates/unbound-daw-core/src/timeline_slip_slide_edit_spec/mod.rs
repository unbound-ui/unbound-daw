use std::fmt;

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_MIN_CLIP_DURATION_SAMPLES: i64 = 64;
const DEFAULT_MAX_TIMELINE_SAMPLES: i64 = 48_000 * 60 * 60 * 24;
const DEFAULT_MAX_CLIPS_PER_TRACK: usize = 4_096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlideNeighborMode {
    NoNeighborAdjust,
    TrimOnly,
    TrimAndExtendAbutting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlipClampReason {
    LeftSourceBoundary,
    RightSourceBoundary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlideBoundCause {
    UnboundedByRule,
    TimelineStartZero,
    TimelineEndLimit,
    NeighborCollisionNoTrim,
    NeighborLocked,
    NeighborMinDuration,
    NeighborLeftMediaHandle,
    NeighborRightMediaHandle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeighborAdjustmentKind {
    TrimTail,
    ExtendTail,
    TrimHead,
    ExtendHead,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlipSlideWarning {
    FadeClamped {
        clip_id: u64,
        old_fade_in: i64,
        old_fade_out: i64,
        new_fade_in: i64,
        new_fade_out: i64,
    },
    OverlapCreated {
        target_clip_id: u64,
        neighbor_clip_id: u64,
        overlap_samples: i64,
    },
    CrossfadeAdjusted {
        left_clip_id: u64,
        right_clip_id: u64,
        crossfade_samples: i64,
    },
    SyncPointShifted {
        clip_id: u64,
        delta_samples: i64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlipSlideError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidMinClipDuration {
        min_clip_duration_samples: i64,
    },
    InvalidMaxTimelineSamples {
        max_timeline_samples: i64,
    },
    InvalidCrossfadeSamples {
        crossfade_samples: i64,
    },
    InvalidMaxClipsPerTrack {
        max_clips_per_track: usize,
    },
    TooManyClips {
        count: usize,
        limit: usize,
    },
    InvalidClipId {
        clip_id: u64,
    },
    InvalidSourceId {
        clip_id: u64,
        source_id: u64,
    },
    DuplicateClipId {
        clip_id: u64,
    },
    NegativeTimelineStart {
        clip_id: u64,
        timeline_start_samples: i64,
    },
    ClipTooShort {
        clip_id: u64,
        duration_samples: i64,
        min_clip_duration_samples: i64,
    },
    InvalidSourceTotal {
        clip_id: u64,
        source_total_samples: i64,
    },
    NegativeSourceOffset {
        clip_id: u64,
        source_offset_samples: i64,
    },
    ClipDurationExceedsSource {
        clip_id: u64,
        duration_samples: i64,
        source_total_samples: i64,
    },
    SourceRangeOverflow {
        clip_id: u64,
        source_offset_samples: i64,
        duration_samples: i64,
        source_total_samples: i64,
    },
    TimelineRangeOverflow {
        clip_id: u64,
    },
    ClipExceedsTimelineLimit {
        clip_id: u64,
        timeline_end_samples: i64,
        max_timeline_samples: i64,
    },
    InvalidFadeRange {
        clip_id: u64,
        fade_in_samples: i64,
        fade_out_samples: i64,
        duration_samples: i64,
    },
    InvalidSyncPoint {
        clip_id: u64,
        sync_point_offset_samples: i64,
        duration_samples: i64,
    },
    OverlappingTrackClips {
        left_clip_id: u64,
        right_clip_id: u64,
    },
    TargetClipNotFound {
        clip_id: u64,
    },
    ClipLocked {
        clip_id: u64,
    },
    SlipExceedsSourceBounds {
        clip_id: u64,
        requested_delta_samples: i64,
        min_delta_samples: i64,
        max_delta_samples: i64,
    },
    SlideBlocked {
        clip_id: u64,
        requested_delta_samples: i64,
        min_delta_samples: i64,
        max_delta_samples: i64,
        cause: SlideBoundCause,
    },
    ArithmeticOverflow {
        detail: &'static str,
    },
}

impl fmt::Display for SlipSlideError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率超出允许范围：{} 赫兹（要求 {}-{} 赫兹）",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidMinClipDuration {
                min_clip_duration_samples,
            } => write!(f, "最小片段时长必须大于零：{}", min_clip_duration_samples),
            Self::InvalidMaxTimelineSamples {
                max_timeline_samples,
            } => write!(f, "时间线最大采样点数必须大于零：{}", max_timeline_samples),
            Self::InvalidCrossfadeSamples { crossfade_samples } => {
                write!(f, "默认交叉淡化长度不能为负数：{}", crossfade_samples)
            }
            Self::InvalidMaxClipsPerTrack {
                max_clips_per_track,
            } => write!(f, "单轨最大片段数配置无效：{}", max_clips_per_track),
            Self::TooManyClips { count, limit } => {
                write!(f, "单轨片段数量超出上限：{} > {}", count, limit)
            }
            Self::InvalidClipId { clip_id } => {
                write!(f, "片段标识无效，必须大于零：{}", clip_id)
            }
            Self::InvalidSourceId { clip_id, source_id } => write!(
                f,
                "片段 {} 的源媒体标识无效，必须大于零：{}",
                clip_id, source_id
            ),
            Self::DuplicateClipId { clip_id } => {
                write!(f, "轨道中存在重复的片段标识：{}", clip_id)
            }
            Self::NegativeTimelineStart {
                clip_id,
                timeline_start_samples,
            } => write!(
                f,
                "片段 {} 的时间线起点不能为负数：{}",
                clip_id, timeline_start_samples
            ),
            Self::ClipTooShort {
                clip_id,
                duration_samples,
                min_clip_duration_samples,
            } => write!(
                f,
                "片段 {} 时长过短：{} 采样点（最小要求 {} 采样点）",
                clip_id, duration_samples, min_clip_duration_samples
            ),
            Self::InvalidSourceTotal {
                clip_id,
                source_total_samples,
            } => write!(
                f,
                "片段 {} 的源媒体总长度必须大于零：{}",
                clip_id, source_total_samples
            ),
            Self::NegativeSourceOffset {
                clip_id,
                source_offset_samples,
            } => write!(
                f,
                "片段 {} 的源媒体偏移不能为负数：{}",
                clip_id, source_offset_samples
            ),
            Self::ClipDurationExceedsSource {
                clip_id,
                duration_samples,
                source_total_samples,
            } => write!(
                f,
                "片段 {} 时长 {} 超出源媒体总长度 {}",
                clip_id, duration_samples, source_total_samples
            ),
            Self::SourceRangeOverflow {
                clip_id,
                source_offset_samples,
                duration_samples,
                source_total_samples,
            } => write!(
                f,
                "片段 {} 的源媒体读取范围越界：偏移 {} + 时长 {} > 总长 {}",
                clip_id, source_offset_samples, duration_samples, source_total_samples
            ),
            Self::TimelineRangeOverflow { clip_id } => {
                write!(f, "片段 {} 的时间线区间发生整数溢出", clip_id)
            }
            Self::ClipExceedsTimelineLimit {
                clip_id,
                timeline_end_samples,
                max_timeline_samples,
            } => write!(
                f,
                "片段 {} 的时间线终点 {} 超出上限 {}",
                clip_id, timeline_end_samples, max_timeline_samples
            ),
            Self::InvalidFadeRange {
                clip_id,
                fade_in_samples,
                fade_out_samples,
                duration_samples,
            } => write!(
                f,
                "片段 {} 的淡入淡出范围无效：淡入 {} + 淡出 {} > 时长 {}",
                clip_id, fade_in_samples, fade_out_samples, duration_samples
            ),
            Self::InvalidSyncPoint {
                clip_id,
                sync_point_offset_samples,
                duration_samples,
            } => write!(
                f,
                "片段 {} 的同步锚点越界：{}（有效范围 0..={}）",
                clip_id, sync_point_offset_samples, duration_samples
            ),
            Self::OverlappingTrackClips {
                left_clip_id,
                right_clip_id,
            } => write!(
                f,
                "轨道片段存在非预期的重叠：片段 {} 与片段 {}",
                left_clip_id, right_clip_id
            ),
            Self::TargetClipNotFound { clip_id } => {
                write!(f, "未在轨道中找到目标片段：{}", clip_id)
            }
            Self::ClipLocked { clip_id } => {
                write!(f, "片段 {} 已锁定，无法执行无损滑移编辑", clip_id)
            }
            Self::SlipExceedsSourceBounds {
                clip_id,
                requested_delta_samples,
                min_delta_samples,
                max_delta_samples,
            } => write!(
                f,
                "片段 {} 的滑移内容偏移 {} 超出源媒体边界（允许范围 {}..={}）",
                clip_id, requested_delta_samples, min_delta_samples, max_delta_samples
            ),
            Self::SlideBlocked {
                clip_id,
                requested_delta_samples,
                min_delta_samples,
                max_delta_samples,
                cause,
            } => write!(
                f,
                "片段 {} 的滑动位置偏移 {} 受限（允许范围 {}..={}，原因：{}）",
                clip_id,
                requested_delta_samples,
                min_delta_samples,
                max_delta_samples,
                slide_bound_cause_label(*cause)
            ),
            Self::ArithmeticOverflow { detail } => {
                write!(f, "计算过程发生整数溢出：{}", detail)
            }
        }
    }
}

impl std::error::Error for SlipSlideError {}

pub fn slide_bound_cause_label(cause: SlideBoundCause) -> &'static str {
    match cause {
        SlideBoundCause::UnboundedByRule => "规则允许范围内无硬性阻塞",
        SlideBoundCause::TimelineStartZero => "已触及时间线零点边界",
        SlideBoundCause::TimelineEndLimit => "已触及时间线最大终点边界",
        SlideBoundCause::NeighborCollisionNoTrim => "禁止裁剪相邻片段导致碰撞阻塞",
        SlideBoundCause::NeighborLocked => "相邻片段已锁定无法裁剪或延展",
        SlideBoundCause::NeighborMinDuration => "相邻片段已达最小时长下限",
        SlideBoundCause::NeighborLeftMediaHandle => "相邻片段左侧源媒体余量不足",
        SlideBoundCause::NeighborRightMediaHandle => "相邻片段右侧源媒体余量不足",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlipSlideConfig {
    pub sample_rate_hz: u32,
    pub min_clip_duration_samples: i64,
    pub max_timeline_samples: i64,
    pub default_crossfade_samples: i64,
    pub allow_loop_wrap_on_slip: bool,
    pub allow_overlap_on_slide: bool,
    pub clamp_to_bounds: bool,
    pub preserve_neighbor_fades: bool,
    pub max_clips_per_track: usize,
}

impl Default for SlipSlideConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            min_clip_duration_samples: DEFAULT_MIN_CLIP_DURATION_SAMPLES,
            max_timeline_samples: DEFAULT_MAX_TIMELINE_SAMPLES,
            default_crossfade_samples: 0,
            allow_loop_wrap_on_slip: true,
            allow_overlap_on_slide: false,
            clamp_to_bounds: true,
            preserve_neighbor_fades: true,
            max_clips_per_track: DEFAULT_MAX_CLIPS_PER_TRACK,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineClip {
    pub clip_id: u64,
    pub source_id: u64,
    pub timeline_start_samples: i64,
    pub duration_samples: i64,
    pub source_offset_samples: i64,
    pub source_total_samples: i64,
    pub fade_in_samples: i64,
    pub fade_out_samples: i64,
    pub locked: bool,
    pub loop_enabled: bool,
    pub sync_point_offset_samples: Option<i64>,
}

impl TimelineClip {
    pub fn timeline_end_samples(&self) -> Result<i64, SlipSlideError> {
        self.timeline_start_samples
            .checked_add(self.duration_samples)
            .ok_or(SlipSlideError::TimelineRangeOverflow {
                clip_id: self.clip_id,
            })
    }

    pub fn left_media_handle_samples(&self) -> i64 {
        self.source_offset_samples.max(0)
    }

    pub fn right_media_handle_samples(&self) -> Result<i64, SlipSlideError> {
        let end = self
            .source_offset_samples
            .checked_add(self.duration_samples)
            .ok_or(SlipSlideError::ArithmeticOverflow {
                detail: "计算右侧源媒体余量时发生溢出",
            })?;
        Ok((self.source_total_samples.saturating_sub(end)).max(0))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlipBounds {
    pub clip_id: u64,
    pub min_delta_samples: i64,
    pub max_delta_samples: i64,
    pub left_handle_samples: i64,
    pub right_handle_samples: i64,
    pub loop_wrap_active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlipEditResult {
    pub clip_id: u64,
    pub requested_delta_samples: i64,
    pub applied_delta_samples: i64,
    pub old_source_offset_samples: i64,
    pub new_source_offset_samples: i64,
    pub remaining_left_handle_samples: i64,
    pub remaining_right_handle_samples: i64,
    pub wrapped: bool,
    pub clamped: bool,
    pub clamp_reason: Option<SlipClampReason>,
    pub updated_clip: TimelineClip,
    pub warnings: Vec<SlipSlideWarning>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlideBounds {
    pub clip_id: u64,
    pub min_delta_samples: i64,
    pub max_delta_samples: i64,
    pub left_cause: SlideBoundCause,
    pub right_cause: SlideBoundCause,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeighborAdjustment {
    pub clip_id: u64,
    pub kind: NeighborAdjustmentKind,
    pub delta_samples: i64,
    pub old_clip: TimelineClip,
    pub new_clip: TimelineClip,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlideEditResult {
    pub clip_id: u64,
    pub neighbor_mode: SlideNeighborMode,
    pub requested_delta_samples: i64,
    pub applied_delta_samples: i64,
    pub old_timeline_start_samples: i64,
    pub new_timeline_start_samples: i64,
    pub clamped: bool,
    pub clamp_reason: Option<SlideBoundCause>,
    pub updated_target: TimelineClip,
    pub left_adjustment: Option<NeighborAdjustment>,
    pub right_adjustment: Option<NeighborAdjustment>,
    pub warnings: Vec<SlipSlideWarning>,
}

pub fn validate_config(config: &SlipSlideConfig) -> Result<(), SlipSlideError> {
    if config.sample_rate_hz < MIN_SAMPLE_RATE_HZ || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(SlipSlideError::InvalidSampleRate {
            sample_rate_hz: config.sample_rate_hz,
        });
    }
    if config.min_clip_duration_samples <= 0 {
        return Err(SlipSlideError::InvalidMinClipDuration {
            min_clip_duration_samples: config.min_clip_duration_samples,
        });
    }
    if config.max_timeline_samples <= 0 {
        return Err(SlipSlideError::InvalidMaxTimelineSamples {
            max_timeline_samples: config.max_timeline_samples,
        });
    }
    if config.default_crossfade_samples < 0 {
        return Err(SlipSlideError::InvalidCrossfadeSamples {
            crossfade_samples: config.default_crossfade_samples,
        });
    }
    if config.max_clips_per_track == 0 {
        return Err(SlipSlideError::InvalidMaxClipsPerTrack {
            max_clips_per_track: config.max_clips_per_track,
        });
    }
    Ok(())
}

pub fn validate_clip(clip: &TimelineClip, config: &SlipSlideConfig) -> Result<(), SlipSlideError> {
    if clip.clip_id == 0 {
        return Err(SlipSlideError::InvalidClipId {
            clip_id: clip.clip_id,
        });
    }
    if clip.source_id == 0 {
        return Err(SlipSlideError::InvalidSourceId {
            clip_id: clip.clip_id,
            source_id: clip.source_id,
        });
    }
    if clip.timeline_start_samples < 0 {
        return Err(SlipSlideError::NegativeTimelineStart {
            clip_id: clip.clip_id,
            timeline_start_samples: clip.timeline_start_samples,
        });
    }
    if clip.duration_samples < config.min_clip_duration_samples {
        return Err(SlipSlideError::ClipTooShort {
            clip_id: clip.clip_id,
            duration_samples: clip.duration_samples,
            min_clip_duration_samples: config.min_clip_duration_samples,
        });
    }
    if clip.source_total_samples <= 0 {
        return Err(SlipSlideError::InvalidSourceTotal {
            clip_id: clip.clip_id,
            source_total_samples: clip.source_total_samples,
        });
    }
    if clip.source_offset_samples < 0 {
        return Err(SlipSlideError::NegativeSourceOffset {
            clip_id: clip.clip_id,
            source_offset_samples: clip.source_offset_samples,
        });
    }
    if !clip.loop_enabled && clip.duration_samples > clip.source_total_samples {
        return Err(SlipSlideError::ClipDurationExceedsSource {
            clip_id: clip.clip_id,
            duration_samples: clip.duration_samples,
            source_total_samples: clip.source_total_samples,
        });
    }
    if !clip.loop_enabled {
        let source_end = clip
            .source_offset_samples
            .checked_add(clip.duration_samples)
            .ok_or(SlipSlideError::ArithmeticOverflow {
                detail: "校验源媒体读取终点时发生溢出",
            })?;
        if source_end > clip.source_total_samples {
            return Err(SlipSlideError::SourceRangeOverflow {
                clip_id: clip.clip_id,
                source_offset_samples: clip.source_offset_samples,
                duration_samples: clip.duration_samples,
                source_total_samples: clip.source_total_samples,
            });
        }
    } else if clip.source_offset_samples >= clip.source_total_samples {
        return Err(SlipSlideError::SourceRangeOverflow {
            clip_id: clip.clip_id,
            source_offset_samples: clip.source_offset_samples,
            duration_samples: clip.duration_samples,
            source_total_samples: clip.source_total_samples,
        });
    }
    let timeline_end = clip.timeline_end_samples()?;
    if timeline_end > config.max_timeline_samples {
        return Err(SlipSlideError::ClipExceedsTimelineLimit {
            clip_id: clip.clip_id,
            timeline_end_samples: timeline_end,
            max_timeline_samples: config.max_timeline_samples,
        });
    }
    if clip.fade_in_samples < 0 || clip.fade_out_samples < 0 {
        return Err(SlipSlideError::InvalidFadeRange {
            clip_id: clip.clip_id,
            fade_in_samples: clip.fade_in_samples,
            fade_out_samples: clip.fade_out_samples,
            duration_samples: clip.duration_samples,
        });
    }
    let fade_sum = clip
        .fade_in_samples
        .checked_add(clip.fade_out_samples)
        .ok_or(SlipSlideError::ArithmeticOverflow {
            detail: "校验淡入淡出总长度时发生溢出",
        })?;
    if fade_sum > clip.duration_samples {
        return Err(SlipSlideError::InvalidFadeRange {
            clip_id: clip.clip_id,
            fade_in_samples: clip.fade_in_samples,
            fade_out_samples: clip.fade_out_samples,
            duration_samples: clip.duration_samples,
        });
    }
    if let Some(sync) = clip.sync_point_offset_samples
        && (sync < 0 || sync > clip.duration_samples)
    {
        return Err(SlipSlideError::InvalidSyncPoint {
            clip_id: clip.clip_id,
            sync_point_offset_samples: sync,
            duration_samples: clip.duration_samples,
        });
    }
    Ok(())
}

pub fn validate_and_sort_track(
    clips: &[TimelineClip],
    config: &SlipSlideConfig,
) -> Result<Vec<TimelineClip>, SlipSlideError> {
    validate_config(config)?;
    if clips.len() > config.max_clips_per_track {
        return Err(SlipSlideError::TooManyClips {
            count: clips.len(),
            limit: config.max_clips_per_track,
        });
    }
    let mut sorted = clips.to_vec();
    for clip in &sorted {
        validate_clip(clip, config)?;
    }
    sorted.sort_by_key(|c| (c.timeline_start_samples, c.clip_id));
    for i in 0..sorted.len() {
        for j in (i + 1)..sorted.len() {
            if sorted[i].clip_id == sorted[j].clip_id {
                return Err(SlipSlideError::DuplicateClipId {
                    clip_id: sorted[i].clip_id,
                });
            }
        }
    }
    for pair in sorted.windows(2) {
        let left_end = pair[0].timeline_end_samples()?;
        if left_end > pair[1].timeline_start_samples {
            return Err(SlipSlideError::OverlappingTrackClips {
                left_clip_id: pair[0].clip_id,
                right_clip_id: pair[1].clip_id,
            });
        }
    }
    Ok(sorted)
}

pub fn compute_slip_bounds(
    clip: &TimelineClip,
    config: &SlipSlideConfig,
) -> Result<SlipBounds, SlipSlideError> {
    validate_config(config)?;
    validate_clip(clip, config)?;
    if clip.loop_enabled && config.allow_loop_wrap_on_slip {
        return Ok(SlipBounds {
            clip_id: clip.clip_id,
            min_delta_samples: i64::MIN,
            max_delta_samples: i64::MAX,
            left_handle_samples: clip.source_total_samples,
            right_handle_samples: clip.source_total_samples,
            loop_wrap_active: true,
        });
    }
    let left_handle = clip.left_media_handle_samples();
    let right_handle = clip.right_media_handle_samples()?;
    let min_delta = left_handle
        .checked_neg()
        .ok_or(SlipSlideError::ArithmeticOverflow {
            detail: "计算滑移下界时发生溢出",
        })?;
    Ok(SlipBounds {
        clip_id: clip.clip_id,
        min_delta_samples: min_delta,
        max_delta_samples: right_handle,
        left_handle_samples: left_handle,
        right_handle_samples: right_handle,
        loop_wrap_active: false,
    })
}

pub fn evaluate_slip_edit(
    clip: &TimelineClip,
    requested_delta_samples: i64,
    config: &SlipSlideConfig,
) -> Result<SlipEditResult, SlipSlideError> {
    validate_config(config)?;
    validate_clip(clip, config)?;
    if clip.locked {
        return Err(SlipSlideError::ClipLocked {
            clip_id: clip.clip_id,
        });
    }
    let bounds = compute_slip_bounds(clip, config)?;
    let mut warnings = Vec::new();
    let (applied_delta, new_offset, wrapped, clamped, clamp_reason) = if bounds.loop_wrap_active {
        let sum = (clip.source_offset_samples as i128) + (requested_delta_samples as i128);
        let wrapped_val = sum.rem_euclid(clip.source_total_samples as i128) as i64;
        let did_wrap = sum < 0 || sum >= (clip.source_total_samples as i128);
        (requested_delta_samples, wrapped_val, did_wrap, false, None)
    } else if requested_delta_samples < bounds.min_delta_samples {
        if !config.clamp_to_bounds {
            return Err(SlipSlideError::SlipExceedsSourceBounds {
                clip_id: clip.clip_id,
                requested_delta_samples,
                min_delta_samples: bounds.min_delta_samples,
                max_delta_samples: bounds.max_delta_samples,
            });
        }
        let d = bounds.min_delta_samples;
        let off = clip.source_offset_samples.checked_add(d).ok_or(
            SlipSlideError::ArithmeticOverflow {
                detail: "夹紧左边界滑移偏移时发生溢出",
            },
        )?;
        (
            d,
            off,
            false,
            true,
            Some(SlipClampReason::LeftSourceBoundary),
        )
    } else if requested_delta_samples > bounds.max_delta_samples {
        if !config.clamp_to_bounds {
            return Err(SlipSlideError::SlipExceedsSourceBounds {
                clip_id: clip.clip_id,
                requested_delta_samples,
                min_delta_samples: bounds.min_delta_samples,
                max_delta_samples: bounds.max_delta_samples,
            });
        }
        let d = bounds.max_delta_samples;
        let off = clip.source_offset_samples.checked_add(d).ok_or(
            SlipSlideError::ArithmeticOverflow {
                detail: "夹紧右边界滑移偏移时发生溢出",
            },
        )?;
        (
            d,
            off,
            false,
            true,
            Some(SlipClampReason::RightSourceBoundary),
        )
    } else {
        let off = clip
            .source_offset_samples
            .checked_add(requested_delta_samples)
            .ok_or(SlipSlideError::ArithmeticOverflow {
                detail: "应用滑移偏移时发生溢出",
            })?;
        (requested_delta_samples, off, false, false, None)
    };

    let mut updated_clip = clip.clone();
    updated_clip.source_offset_samples = new_offset;

    if clip.sync_point_offset_samples.is_some() && applied_delta != 0 {
        warnings.push(SlipSlideWarning::SyncPointShifted {
            clip_id: clip.clip_id,
            delta_samples: applied_delta,
        });
    }

    let (remaining_left, remaining_right) = if bounds.loop_wrap_active {
        (
            updated_clip.source_total_samples,
            updated_clip.source_total_samples,
        )
    } else {
        (
            updated_clip.left_media_handle_samples(),
            updated_clip.right_media_handle_samples()?,
        )
    };

    Ok(SlipEditResult {
        clip_id: clip.clip_id,
        requested_delta_samples,
        applied_delta_samples: applied_delta,
        old_source_offset_samples: clip.source_offset_samples,
        new_source_offset_samples: new_offset,
        remaining_left_handle_samples: remaining_left,
        remaining_right_handle_samples: remaining_right,
        wrapped,
        clamped,
        clamp_reason,
        updated_clip,
        warnings,
    })
}

pub fn apply_slip_edit_to_track(
    clips: &[TimelineClip],
    target_clip_id: u64,
    requested_delta_samples: i64,
    config: &SlipSlideConfig,
) -> Result<(Vec<TimelineClip>, SlipEditResult), SlipSlideError> {
    let mut sorted = validate_and_sort_track(clips, config)?;
    let idx = sorted
        .iter()
        .position(|c| c.clip_id == target_clip_id)
        .ok_or(SlipSlideError::TargetClipNotFound {
            clip_id: target_clip_id,
        })?;
    let result = evaluate_slip_edit(&sorted[idx], requested_delta_samples, config)?;
    sorted[idx] = result.updated_clip.clone();
    Ok((sorted, result))
}

fn clamp_fades_for_duration(
    clip: &mut TimelineClip,
    preserve_neighbor_fades: bool,
    warnings: &mut Vec<SlipSlideWarning>,
) {
    let old_in = clip.fade_in_samples;
    let old_out = clip.fade_out_samples;
    if !preserve_neighbor_fades {
        if old_in + old_out > clip.duration_samples {
            clip.fade_in_samples = 0;
            clip.fade_out_samples = 0;
            warnings.push(SlipSlideWarning::FadeClamped {
                clip_id: clip.clip_id,
                old_fade_in: old_in,
                old_fade_out: old_out,
                new_fade_in: 0,
                new_fade_out: 0,
            });
        }
        return;
    }
    let mut new_in = old_in.min(clip.duration_samples);
    let mut new_out = old_out.min(clip.duration_samples);
    let total = new_in.saturating_add(new_out);
    if total > clip.duration_samples && total > 0 {
        let reduced_out =
            ((new_out as i128) * (clip.duration_samples as i128) / (total as i128)) as i64;
        new_out = reduced_out.max(0);
        new_in = (clip.duration_samples - new_out).max(0);
    }
    if new_in != old_in || new_out != old_out {
        clip.fade_in_samples = new_in;
        clip.fade_out_samples = new_out;
        warnings.push(SlipSlideWarning::FadeClamped {
            clip_id: clip.clip_id,
            old_fade_in: old_in,
            old_fade_out: old_out,
            new_fade_in: new_in,
            new_fade_out: new_out,
        });
    }
}

pub fn compute_slide_bounds(
    clips: &[TimelineClip],
    target_clip_id: u64,
    neighbor_mode: SlideNeighborMode,
    config: &SlipSlideConfig,
) -> Result<SlideBounds, SlipSlideError> {
    let sorted = validate_and_sort_track(clips, config)?;
    let idx = sorted
        .iter()
        .position(|c| c.clip_id == target_clip_id)
        .ok_or(SlipSlideError::TargetClipNotFound {
            clip_id: target_clip_id,
        })?;
    let target = &sorted[idx];
    let target_end = target.timeline_end_samples()?;
    let left_neighbor = if idx > 0 {
        Some(&sorted[idx - 1])
    } else {
        None
    };
    let right_neighbor = if idx + 1 < sorted.len() {
        Some(&sorted[idx + 1])
    } else {
        None
    };

    let mut left_max_move = target.timeline_start_samples;
    let mut left_cause = SlideBoundCause::TimelineStartZero;

    if let Some(left) = left_neighbor {
        let left_end = left.timeline_end_samples()?;
        let left_gap = target.timeline_start_samples.saturating_sub(left_end);
        match neighbor_mode {
            SlideNeighborMode::NoNeighborAdjust => {
                if !config.allow_overlap_on_slide && left_gap < left_max_move {
                    left_max_move = left_gap;
                    left_cause = SlideBoundCause::NeighborCollisionNoTrim;
                }
            }
            SlideNeighborMode::TrimOnly | SlideNeighborMode::TrimAndExtendAbutting => {
                let trim_cap = if left.locked {
                    if config.allow_overlap_on_slide {
                        left_max_move
                    } else {
                        left_gap
                    }
                } else {
                    let shrinkable =
                        (left.duration_samples - config.min_clip_duration_samples).max(0);
                    left_gap.saturating_add(shrinkable)
                };
                if trim_cap < left_max_move {
                    left_max_move = trim_cap;
                    left_cause = if left.locked {
                        SlideBoundCause::NeighborLocked
                    } else {
                        SlideBoundCause::NeighborMinDuration
                    };
                }
            }
        }
    }

    if neighbor_mode == SlideNeighborMode::TrimAndExtendAbutting
        && let Some(right) = right_neighbor
        && right.timeline_start_samples == target_end
    {
        let extend_cap = if right.locked {
            0
        } else if right.loop_enabled {
            left_max_move
        } else {
            right.left_media_handle_samples()
        };
        if extend_cap < left_max_move {
            left_max_move = extend_cap;
            left_cause = if right.locked {
                SlideBoundCause::NeighborLocked
            } else {
                SlideBoundCause::NeighborLeftMediaHandle
            };
        }
    }

    let mut right_max_move = config.max_timeline_samples.saturating_sub(target_end);
    let mut right_cause = SlideBoundCause::TimelineEndLimit;

    if let Some(right) = right_neighbor {
        let right_gap = right.timeline_start_samples.saturating_sub(target_end);
        match neighbor_mode {
            SlideNeighborMode::NoNeighborAdjust => {
                if !config.allow_overlap_on_slide && right_gap < right_max_move {
                    right_max_move = right_gap;
                    right_cause = SlideBoundCause::NeighborCollisionNoTrim;
                }
            }
            SlideNeighborMode::TrimOnly | SlideNeighborMode::TrimAndExtendAbutting => {
                let trim_cap = if right.locked {
                    if config.allow_overlap_on_slide {
                        right_max_move
                    } else {
                        right_gap
                    }
                } else {
                    let shrinkable =
                        (right.duration_samples - config.min_clip_duration_samples).max(0);
                    right_gap.saturating_add(shrinkable)
                };
                if trim_cap < right_max_move {
                    right_max_move = trim_cap;
                    right_cause = if right.locked {
                        SlideBoundCause::NeighborLocked
                    } else {
                        SlideBoundCause::NeighborMinDuration
                    };
                }
            }
        }
    }

    if neighbor_mode == SlideNeighborMode::TrimAndExtendAbutting
        && let Some(left) = left_neighbor
        && left.timeline_end_samples()? == target.timeline_start_samples
    {
        let extend_cap = if left.locked {
            0
        } else if left.loop_enabled {
            right_max_move
        } else {
            left.right_media_handle_samples()?
        };
        if extend_cap < right_max_move {
            right_max_move = extend_cap;
            right_cause = if left.locked {
                SlideBoundCause::NeighborLocked
            } else {
                SlideBoundCause::NeighborRightMediaHandle
            };
        }
    }

    let min_delta = left_max_move
        .checked_neg()
        .ok_or(SlipSlideError::ArithmeticOverflow {
            detail: "计算滑动左移下界时发生溢出",
        })?;

    Ok(SlideBounds {
        clip_id: target.clip_id,
        min_delta_samples: min_delta,
        max_delta_samples: right_max_move,
        left_cause,
        right_cause,
    })
}

pub fn evaluate_slide_edit(
    clips: &[TimelineClip],
    target_clip_id: u64,
    requested_delta_samples: i64,
    neighbor_mode: SlideNeighborMode,
    config: &SlipSlideConfig,
) -> Result<SlideEditResult, SlipSlideError> {
    let sorted = validate_and_sort_track(clips, config)?;
    let idx = sorted
        .iter()
        .position(|c| c.clip_id == target_clip_id)
        .ok_or(SlipSlideError::TargetClipNotFound {
            clip_id: target_clip_id,
        })?;
    let target = &sorted[idx];
    if target.locked {
        return Err(SlipSlideError::ClipLocked {
            clip_id: target.clip_id,
        });
    }
    let bounds = compute_slide_bounds(&sorted, target_clip_id, neighbor_mode, config)?;
    let (applied_delta, clamped, clamp_reason) =
        if requested_delta_samples < bounds.min_delta_samples {
            if !config.clamp_to_bounds {
                return Err(SlipSlideError::SlideBlocked {
                    clip_id: target.clip_id,
                    requested_delta_samples,
                    min_delta_samples: bounds.min_delta_samples,
                    max_delta_samples: bounds.max_delta_samples,
                    cause: bounds.left_cause,
                });
            }
            (bounds.min_delta_samples, true, Some(bounds.left_cause))
        } else if requested_delta_samples > bounds.max_delta_samples {
            if !config.clamp_to_bounds {
                return Err(SlipSlideError::SlideBlocked {
                    clip_id: target.clip_id,
                    requested_delta_samples,
                    min_delta_samples: bounds.min_delta_samples,
                    max_delta_samples: bounds.max_delta_samples,
                    cause: bounds.right_cause,
                });
            }
            (bounds.max_delta_samples, true, Some(bounds.right_cause))
        } else {
            (requested_delta_samples, false, None)
        };

    let mut warnings = Vec::new();
    let old_start = target.timeline_start_samples;
    let old_end = target.timeline_end_samples()?;
    let new_start =
        old_start
            .checked_add(applied_delta)
            .ok_or(SlipSlideError::ArithmeticOverflow {
                detail: "应用滑动位置偏移时发生溢出",
            })?;
    let new_end = new_start.checked_add(target.duration_samples).ok_or(
        SlipSlideError::ArithmeticOverflow {
            detail: "计算滑动后目标片段终点时发生溢出",
        },
    )?;

    let mut updated_target = target.clone();
    updated_target.timeline_start_samples = new_start;

    let mut left_adjustment = None;
    let mut right_adjustment = None;

    if idx > 0 {
        let left = &sorted[idx - 1];
        let left_end = left.timeline_end_samples()?;
        if applied_delta < 0 {
            if new_start < left_end {
                let overlap = left_end - new_start;
                if neighbor_mode == SlideNeighborMode::NoNeighborAdjust {
                    warnings.push(SlipSlideWarning::OverlapCreated {
                        target_clip_id: target.clip_id,
                        neighbor_clip_id: left.clip_id,
                        overlap_samples: overlap,
                    });
                } else {
                    let mut new_left = left.clone();
                    new_left.duration_samples = new_left
                        .duration_samples
                        .checked_sub(overlap)
                        .ok_or(SlipSlideError::ArithmeticOverflow {
                            detail: "裁剪左侧相邻片段时发生溢出",
                        })?;
                    clamp_fades_for_duration(
                        &mut new_left,
                        config.preserve_neighbor_fades,
                        &mut warnings,
                    );
                    if config.default_crossfade_samples > 0 {
                        let cf = config
                            .default_crossfade_samples
                            .min(new_left.duration_samples)
                            .min(updated_target.duration_samples);
                        warnings.push(SlipSlideWarning::CrossfadeAdjusted {
                            left_clip_id: new_left.clip_id,
                            right_clip_id: updated_target.clip_id,
                            crossfade_samples: cf,
                        });
                    }
                    left_adjustment = Some(NeighborAdjustment {
                        clip_id: left.clip_id,
                        kind: NeighborAdjustmentKind::TrimTail,
                        delta_samples: -overlap,
                        old_clip: left.clone(),
                        new_clip: new_left,
                    });
                }
            }
        } else if applied_delta > 0
            && neighbor_mode == SlideNeighborMode::TrimAndExtendAbutting
            && left_end == old_start
        {
            let mut new_left = left.clone();
            new_left.duration_samples = new_left
                .duration_samples
                .checked_add(applied_delta)
                .ok_or(SlipSlideError::ArithmeticOverflow {
                    detail: "延展左侧相邻片段时发生溢出",
                })?;
            if config.default_crossfade_samples > 0 {
                let cf = config
                    .default_crossfade_samples
                    .min(new_left.duration_samples)
                    .min(updated_target.duration_samples);
                warnings.push(SlipSlideWarning::CrossfadeAdjusted {
                    left_clip_id: new_left.clip_id,
                    right_clip_id: updated_target.clip_id,
                    crossfade_samples: cf,
                });
            }
            left_adjustment = Some(NeighborAdjustment {
                clip_id: left.clip_id,
                kind: NeighborAdjustmentKind::ExtendTail,
                delta_samples: applied_delta,
                old_clip: left.clone(),
                new_clip: new_left,
            });
        }
    }

    if idx + 1 < sorted.len() {
        let right = &sorted[idx + 1];
        if applied_delta > 0 {
            if new_end > right.timeline_start_samples {
                let overlap = new_end - right.timeline_start_samples;
                if neighbor_mode == SlideNeighborMode::NoNeighborAdjust {
                    warnings.push(SlipSlideWarning::OverlapCreated {
                        target_clip_id: target.clip_id,
                        neighbor_clip_id: right.clip_id,
                        overlap_samples: overlap,
                    });
                } else {
                    let mut new_right = right.clone();
                    new_right.timeline_start_samples = new_right
                        .timeline_start_samples
                        .checked_add(overlap)
                        .ok_or(SlipSlideError::ArithmeticOverflow {
                            detail: "裁剪右侧相邻片段起点时发生溢出",
                        })?;
                    new_right.duration_samples = new_right
                        .duration_samples
                        .checked_sub(overlap)
                        .ok_or(SlipSlideError::ArithmeticOverflow {
                            detail: "裁剪右侧相邻片段时长时发生溢出",
                        })?;
                    new_right.source_offset_samples = if new_right.loop_enabled {
                        ((new_right.source_offset_samples as i128) + (overlap as i128))
                            .rem_euclid(new_right.source_total_samples as i128)
                            as i64
                    } else {
                        new_right.source_offset_samples.checked_add(overlap).ok_or(
                            SlipSlideError::ArithmeticOverflow {
                                detail: "裁剪右侧相邻片段源偏移时发生溢出",
                            },
                        )?
                    };
                    clamp_fades_for_duration(
                        &mut new_right,
                        config.preserve_neighbor_fades,
                        &mut warnings,
                    );
                    if let Some(sync) = new_right.sync_point_offset_samples {
                        new_right.sync_point_offset_samples = Some(
                            sync.saturating_sub(overlap)
                                .clamp(0, new_right.duration_samples),
                        );
                    }
                    if config.default_crossfade_samples > 0 {
                        let cf = config
                            .default_crossfade_samples
                            .min(updated_target.duration_samples)
                            .min(new_right.duration_samples);
                        warnings.push(SlipSlideWarning::CrossfadeAdjusted {
                            left_clip_id: updated_target.clip_id,
                            right_clip_id: new_right.clip_id,
                            crossfade_samples: cf,
                        });
                    }
                    right_adjustment = Some(NeighborAdjustment {
                        clip_id: right.clip_id,
                        kind: NeighborAdjustmentKind::TrimHead,
                        delta_samples: overlap,
                        old_clip: right.clone(),
                        new_clip: new_right,
                    });
                }
            }
        } else if applied_delta < 0
            && neighbor_mode == SlideNeighborMode::TrimAndExtendAbutting
            && right.timeline_start_samples == old_end
        {
            let extend = -applied_delta;
            let mut new_right = right.clone();
            new_right.timeline_start_samples = new_right
                .timeline_start_samples
                .checked_sub(extend)
                .ok_or(SlipSlideError::ArithmeticOverflow {
                    detail: "延展右侧相邻片段起点时发生溢出",
                })?;
            new_right.duration_samples = new_right.duration_samples.checked_add(extend).ok_or(
                SlipSlideError::ArithmeticOverflow {
                    detail: "延展右侧相邻片段时长时发生溢出",
                },
            )?;
            new_right.source_offset_samples = if new_right.loop_enabled {
                ((new_right.source_offset_samples as i128) - (extend as i128))
                    .rem_euclid(new_right.source_total_samples as i128) as i64
            } else {
                new_right.source_offset_samples.checked_sub(extend).ok_or(
                    SlipSlideError::ArithmeticOverflow {
                        detail: "延展右侧相邻片段源偏移时发生溢出",
                    },
                )?
            };
            if let Some(sync) = new_right.sync_point_offset_samples {
                new_right.sync_point_offset_samples = Some(
                    sync.saturating_add(extend)
                        .clamp(0, new_right.duration_samples),
                );
            }
            if config.default_crossfade_samples > 0 {
                let cf = config
                    .default_crossfade_samples
                    .min(updated_target.duration_samples)
                    .min(new_right.duration_samples);
                warnings.push(SlipSlideWarning::CrossfadeAdjusted {
                    left_clip_id: updated_target.clip_id,
                    right_clip_id: new_right.clip_id,
                    crossfade_samples: cf,
                });
            }
            right_adjustment = Some(NeighborAdjustment {
                clip_id: right.clip_id,
                kind: NeighborAdjustmentKind::ExtendHead,
                delta_samples: -extend,
                old_clip: right.clone(),
                new_clip: new_right,
            });
        }
    }

    Ok(SlideEditResult {
        clip_id: target.clip_id,
        neighbor_mode,
        requested_delta_samples,
        applied_delta_samples: applied_delta,
        old_timeline_start_samples: old_start,
        new_timeline_start_samples: new_start,
        clamped,
        clamp_reason,
        updated_target,
        left_adjustment,
        right_adjustment,
        warnings,
    })
}

pub fn apply_slide_edit_to_track(
    clips: &[TimelineClip],
    target_clip_id: u64,
    requested_delta_samples: i64,
    neighbor_mode: SlideNeighborMode,
    config: &SlipSlideConfig,
) -> Result<(Vec<TimelineClip>, SlideEditResult), SlipSlideError> {
    let mut sorted = validate_and_sort_track(clips, config)?;
    let idx = sorted
        .iter()
        .position(|c| c.clip_id == target_clip_id)
        .ok_or(SlipSlideError::TargetClipNotFound {
            clip_id: target_clip_id,
        })?;
    let result = evaluate_slide_edit(
        &sorted,
        target_clip_id,
        requested_delta_samples,
        neighbor_mode,
        config,
    )?;
    sorted[idx] = result.updated_target.clone();
    if let Some(ref left_adj) = result.left_adjustment
        && idx > 0
    {
        sorted[idx - 1] = left_adj.new_clip.clone();
    }
    if let Some(ref right_adj) = result.right_adjustment
        && idx + 1 < sorted.len()
    {
        sorted[idx + 1] = right_adj.new_clip.clone();
    }
    Ok((sorted, result))
}
