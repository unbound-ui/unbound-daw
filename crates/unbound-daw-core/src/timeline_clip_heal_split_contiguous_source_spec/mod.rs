use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MAX_HEAL_SLICES: usize = 256;
const UNITY_STRETCH_PPM: u32 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceAssetId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SliceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FadeCurveKind {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
    Exponential,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FadeSpec {
    pub frames: u32,
    pub curve: FadeCurveKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FadeRestoreMode {
    #[default]
    PreserveOuter,
    ClearInternalOnly,
    RestoreOriginalSnapshot,
    ZeroAllFades,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSliceSpec {
    pub slice_id: SliceId,
    pub track_id: TrackId,
    pub source_asset_id: SourceAssetId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_start_frame: u64,
    pub source_end_frame: u64,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub gain_mb: i32,
    pub pitch_shift_cents: i32,
    pub stretch_ratio_ppm: u32,
    pub muted: bool,
    pub reversed: bool,
    pub locked: bool,
    pub fade_in: FadeSpec,
    pub fade_out: FadeSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginalFadeSnapshot {
    pub source_asset_id: SourceAssetId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub fade_in: FadeSpec,
    pub fade_out: FadeSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealSplitPolicy {
    pub max_slices: usize,
    pub max_gap_tolerance_ticks: u64,
    pub max_source_drift_frames: u64,
    pub require_matching_gain: bool,
    pub require_matching_pitch: bool,
    pub require_matching_stretch: bool,
    pub clamp_fade_to_half_duration: bool,
    pub fade_restore_mode: FadeRestoreMode,
    pub original_snapshot: Option<OriginalFadeSnapshot>,
}

impl Default for HealSplitPolicy {
    fn default() -> Self {
        Self {
            max_slices: DEFAULT_MAX_HEAL_SLICES,
            max_gap_tolerance_ticks: 0,
            max_source_drift_frames: 0,
            require_matching_gain: true,
            require_matching_pitch: true,
            require_matching_stretch: true,
            clamp_fade_to_half_duration: true,
            fade_restore_mode: FadeRestoreMode::PreserveOuter,
            original_snapshot: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedSeamRecord {
    pub left_slice_id: SliceId,
    pub right_slice_id: SliceId,
    pub seam_tick: u64,
    pub gap_ticks: u64,
    pub source_drift_frames: u64,
    pub cleared_left_fade_out: FadeSpec,
    pub cleared_right_fade_in: FadeSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealedSliceSpec {
    pub healed_id: SliceId,
    pub track_id: TrackId,
    pub source_asset_id: SourceAssetId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_start_frame: u64,
    pub source_end_frame: u64,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub gain_mb: i32,
    pub pitch_shift_cents: i32,
    pub stretch_ratio_ppm: u32,
    pub muted: bool,
    pub reversed: bool,
    pub fade_in: FadeSpec,
    pub fade_out: FadeSpec,
    pub merged_slice_ids: BTreeSet<SliceId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealSplitOutcome {
    pub healed: HealedSliceSpec,
    pub removed_seams: Vec<RemovedSeamRecord>,
    pub original_slices: Vec<ClipSliceSpec>,
    pub total_absorbed_gap_ticks: u64,
    pub total_absorbed_source_drift_frames: u64,
    pub fade_in_clamped: bool,
    pub fade_out_clamped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackBatchHealReport {
    pub outcomes: BTreeMap<TrackId, HealSplitOutcome>,
    pub total_merged_slices: usize,
    pub total_removed_seams: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HealSplitError {
    InsufficientSlices {
        actual: usize,
    },
    TooManySlices {
        actual: usize,
        limit: usize,
    },
    InvalidPolicyLimit,
    TrackProtected(TrackId),
    SliceLocked(SliceId),
    DuplicateSliceId(SliceId),
    InvalidTickRange(SliceId),
    InvalidSourceFrameRange(SliceId),
    InvalidAudioFormat(SliceId),
    InvalidStretchRatio(SliceId),
    TrackMismatch {
        expected: TrackId,
        actual: TrackId,
        slice_id: SliceId,
    },
    SourceAssetMismatch {
        expected: SourceAssetId,
        actual: SourceAssetId,
        slice_id: SliceId,
    },
    AudioFormatMismatch {
        slice_id: SliceId,
    },
    GainMismatch {
        expected_mb: i32,
        actual_mb: i32,
        slice_id: SliceId,
    },
    MuteStateMismatch(SliceId),
    ReverseStateMismatch(SliceId),
    PitchMismatch {
        expected_cents: i32,
        actual_cents: i32,
        slice_id: SliceId,
    },
    StretchMismatch {
        expected_ppm: u32,
        actual_ppm: u32,
        slice_id: SliceId,
    },
    TimelineOverlap {
        left: SliceId,
        right: SliceId,
        overlap_ticks: u64,
    },
    TimelineGapExceeded {
        left: SliceId,
        right: SliceId,
        gap_ticks: u64,
        tolerance_ticks: u64,
    },
    SourceFrameDiscontinuous {
        left: SliceId,
        right: SliceId,
        drift_frames: u64,
        tolerance_frames: u64,
    },
    TickOverflow,
    SourceFrameOverflow,
    MissingOriginalSnapshot,
    OriginalSnapshotMismatch,
    FadeExceedsDuration {
        fade_in_frames: u32,
        fade_out_frames: u32,
        total_frames: u64,
    },
}

impl std::fmt::Display for HealSplitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InsufficientSlices { actual } => {
                write!(f, "切片数量不足，至少需要 2 个切片，当前为 {actual}")
            }
            Self::TooManySlices { actual, limit } => {
                write!(f, "切片数量超出单次缝合上限：{actual} > {limit}")
            }
            Self::InvalidPolicyLimit => write!(f, "缝合策略的最大切片上限必须大于等于 2"),
            Self::TrackProtected(track_id) => {
                write!(f, "目标轨道 {} 已锁定或冻结，无法执行缝合", track_id.0)
            }
            Self::SliceLocked(slice_id) => {
                write!(f, "切片 {} 已锁定，无法执行缝合", slice_id.0)
            }
            Self::DuplicateSliceId(slice_id) => {
                write!(f, "存在重复的切片编号：{}", slice_id.0)
            }
            Self::InvalidTickRange(slice_id) => {
                write!(f, "切片 {} 的时间轴起止区间无效", slice_id.0)
            }
            Self::InvalidSourceFrameRange(slice_id) => {
                write!(f, "切片 {} 的源音频帧起止区间无效", slice_id.0)
            }
            Self::InvalidAudioFormat(slice_id) => {
                write!(f, "切片 {} 的采样率或声道数无效", slice_id.0)
            }
            Self::InvalidStretchRatio(slice_id) => {
                write!(f, "切片 {} 的时间伸缩比例必须大于零", slice_id.0)
            }
            Self::TrackMismatch {
                expected,
                actual,
                slice_id,
            } => write!(
                f,
                "切片 {} 所属轨道不一致：期望 {}，实际 {}",
                slice_id.0, expected.0, actual.0
            ),
            Self::SourceAssetMismatch {
                expected,
                actual,
                slice_id,
            } => write!(
                f,
                "切片 {} 的源音频资产不一致：期望 {}，实际 {}",
                slice_id.0, expected.0, actual.0
            ),
            Self::AudioFormatMismatch { slice_id } => {
                write!(f, "切片 {} 的采样率或声道数与首切片不一致", slice_id.0)
            }
            Self::GainMismatch {
                expected_mb,
                actual_mb,
                slice_id,
            } => write!(
                f,
                "切片 {} 的增益不一致：期望 {expected_mb} mB，实际 {actual_mb} mB",
                slice_id.0
            ),
            Self::MuteStateMismatch(slice_id) => {
                write!(f, "切片 {} 的静音状态与首切片不一致", slice_id.0)
            }
            Self::ReverseStateMismatch(slice_id) => {
                write!(f, "切片 {} 的倒放状态与首切片不一致", slice_id.0)
            }
            Self::PitchMismatch {
                expected_cents,
                actual_cents,
                slice_id,
            } => write!(
                f,
                "切片 {} 的音高偏移不一致：期望 {expected_cents} 音分，实际 {actual_cents} 音分",
                slice_id.0
            ),
            Self::StretchMismatch {
                expected_ppm,
                actual_ppm,
                slice_id,
            } => write!(
                f,
                "切片 {} 的时间伸缩比例不一致：期望 {expected_ppm} ppm，实际 {actual_ppm} ppm",
                slice_id.0
            ),
            Self::TimelineOverlap {
                left,
                right,
                overlap_ticks,
            } => write!(
                f,
                "切片 {} 与 {} 在时间轴上重叠 {overlap_ticks} tick，无法直接缝合",
                left.0, right.0
            ),
            Self::TimelineGapExceeded {
                left,
                right,
                gap_ticks,
                tolerance_ticks,
            } => write!(
                f,
                "切片 {} 与 {} 在时间轴上的间隙为 {gap_ticks} tick，超出容差 {tolerance_ticks} tick",
                left.0, right.0
            ),
            Self::SourceFrameDiscontinuous {
                left,
                right,
                drift_frames,
                tolerance_frames,
            } => write!(
                f,
                "切片 {} 与 {} 的源音频帧不连续，偏差 {drift_frames} 帧，超出容差 {tolerance_frames} 帧",
                left.0, right.0
            ),
            Self::TickOverflow => write!(f, "时间轴位置计算发生正向溢出"),
            Self::SourceFrameOverflow => write!(f, "源音频帧位置计算发生正向溢出"),
            Self::MissingOriginalSnapshot => write!(f, "启用快照恢复模式时必须提供原始淡化快照"),
            Self::OriginalSnapshotMismatch => {
                write!(f, "原始淡化快照与缝合后的源资产或时间区间不匹配")
            }
            Self::FadeExceedsDuration {
                fade_in_frames,
                fade_out_frames,
                total_frames,
            } => write!(
                f,
                "恢复后的淡入 {fade_in_frames} 帧与淡出 {fade_out_frames} 帧之和超出总长度 {total_frames} 帧"
            ),
        }
    }
}

impl core::error::Error for HealSplitError {}

pub fn unity_stretch_ratio_ppm() -> u32 {
    UNITY_STRETCH_PPM
}

fn abs_diff_u64(a: u64, b: u64) -> u64 {
    a.abs_diff(b)
}

fn validate_single_slice(slice: &ClipSliceSpec) -> Result<(), HealSplitError> {
    if slice.locked {
        return Err(HealSplitError::SliceLocked(slice.slice_id));
    }
    if slice.end_tick <= slice.start_tick {
        return Err(HealSplitError::InvalidTickRange(slice.slice_id));
    }
    if slice.source_end_frame <= slice.source_start_frame {
        return Err(HealSplitError::InvalidSourceFrameRange(slice.slice_id));
    }
    if slice.sample_rate_hz == 0 || slice.channel_count == 0 {
        return Err(HealSplitError::InvalidAudioFormat(slice.slice_id));
    }
    if slice.stretch_ratio_ppm == 0 {
        return Err(HealSplitError::InvalidStretchRatio(slice.slice_id));
    }
    Ok(())
}

fn validate_compatibility(
    first: &ClipSliceSpec,
    candidate: &ClipSliceSpec,
    policy: &HealSplitPolicy,
) -> Result<(), HealSplitError> {
    if candidate.track_id != first.track_id {
        return Err(HealSplitError::TrackMismatch {
            expected: first.track_id,
            actual: candidate.track_id,
            slice_id: candidate.slice_id,
        });
    }
    if candidate.source_asset_id != first.source_asset_id {
        return Err(HealSplitError::SourceAssetMismatch {
            expected: first.source_asset_id,
            actual: candidate.source_asset_id,
            slice_id: candidate.slice_id,
        });
    }
    if candidate.sample_rate_hz != first.sample_rate_hz
        || candidate.channel_count != first.channel_count
    {
        return Err(HealSplitError::AudioFormatMismatch {
            slice_id: candidate.slice_id,
        });
    }
    if policy.require_matching_gain && candidate.gain_mb != first.gain_mb {
        return Err(HealSplitError::GainMismatch {
            expected_mb: first.gain_mb,
            actual_mb: candidate.gain_mb,
            slice_id: candidate.slice_id,
        });
    }
    if candidate.muted != first.muted {
        return Err(HealSplitError::MuteStateMismatch(candidate.slice_id));
    }
    if candidate.reversed != first.reversed {
        return Err(HealSplitError::ReverseStateMismatch(candidate.slice_id));
    }
    if policy.require_matching_pitch && candidate.pitch_shift_cents != first.pitch_shift_cents {
        return Err(HealSplitError::PitchMismatch {
            expected_cents: first.pitch_shift_cents,
            actual_cents: candidate.pitch_shift_cents,
            slice_id: candidate.slice_id,
        });
    }
    if policy.require_matching_stretch && candidate.stretch_ratio_ppm != first.stretch_ratio_ppm {
        return Err(HealSplitError::StretchMismatch {
            expected_ppm: first.stretch_ratio_ppm,
            actual_ppm: candidate.stretch_ratio_ppm,
            slice_id: candidate.slice_id,
        });
    }
    Ok(())
}

fn resolve_restored_fades(
    first: &ClipSliceSpec,
    last: &ClipSliceSpec,
    total_frames: u64,
    policy: &HealSplitPolicy,
) -> Result<(FadeSpec, FadeSpec, bool, bool), HealSplitError> {
    let (mut fade_in, mut fade_out) = match policy.fade_restore_mode {
        FadeRestoreMode::PreserveOuter | FadeRestoreMode::ClearInternalOnly => {
            (first.fade_in, last.fade_out)
        }
        FadeRestoreMode::ZeroAllFades => (FadeSpec::default(), FadeSpec::default()),
        FadeRestoreMode::RestoreOriginalSnapshot => {
            let snapshot = policy
                .original_snapshot
                .as_ref()
                .ok_or(HealSplitError::MissingOriginalSnapshot)?;
            if snapshot.source_asset_id != first.source_asset_id
                || snapshot.start_tick != first.start_tick
                || snapshot.end_tick != last.end_tick
            {
                return Err(HealSplitError::OriginalSnapshotMismatch);
            }
            (snapshot.fade_in, snapshot.fade_out)
        }
    };

    let mut fade_in_clamped = false;
    let mut fade_out_clamped = false;

    if policy.clamp_fade_to_half_duration {
        let half_limit = match u32::try_from(total_frames / 2) {
            Ok(value) => value,
            Err(_) => u32::MAX,
        };
        if fade_in.frames > half_limit {
            fade_in.frames = half_limit;
            fade_in_clamped = true;
        }
        if fade_out.frames > half_limit {
            fade_out.frames = half_limit;
            fade_out_clamped = true;
        }
    } else {
        let combined = u64::from(fade_in.frames)
            .checked_add(u64::from(fade_out.frames))
            .ok_or(HealSplitError::SourceFrameOverflow)?;
        if combined > total_frames {
            return Err(HealSplitError::FadeExceedsDuration {
                fade_in_frames: fade_in.frames,
                fade_out_frames: fade_out.frames,
                total_frames,
            });
        }
    }

    Ok((fade_in, fade_out, fade_in_clamped, fade_out_clamped))
}

pub fn plan_heal_split(
    slices: &[ClipSliceSpec],
    protected_tracks: &BTreeSet<TrackId>,
    policy: &HealSplitPolicy,
) -> Result<HealSplitOutcome, HealSplitError> {
    if policy.max_slices < 2 {
        return Err(HealSplitError::InvalidPolicyLimit);
    }
    if slices.len() < 2 {
        return Err(HealSplitError::InsufficientSlices {
            actual: slices.len(),
        });
    }
    if slices.len() > policy.max_slices {
        return Err(HealSplitError::TooManySlices {
            actual: slices.len(),
            limit: policy.max_slices,
        });
    }

    let mut seen_ids = BTreeSet::new();
    let mut sorted = Vec::with_capacity(slices.len());
    for slice in slices {
        if protected_tracks.contains(&slice.track_id) {
            return Err(HealSplitError::TrackProtected(slice.track_id));
        }
        validate_single_slice(slice)?;
        if !seen_ids.insert(slice.slice_id) {
            return Err(HealSplitError::DuplicateSliceId(slice.slice_id));
        }
        sorted.push(slice.clone());
    }

    sorted.sort_by_key(|item| (item.start_tick, item.slice_id));

    let first = &sorted[0];
    let last = &sorted[sorted.len() - 1];

    let mut removed_seams = Vec::with_capacity(sorted.len().saturating_sub(1));
    let mut total_absorbed_gap_ticks = 0u64;
    let mut total_absorbed_source_drift_frames = 0u64;

    for pair in sorted.windows(2) {
        let left = &pair[0];
        let right = &pair[1];
        validate_compatibility(first, right, policy)?;

        if left.end_tick > right.start_tick {
            return Err(HealSplitError::TimelineOverlap {
                left: left.slice_id,
                right: right.slice_id,
                overlap_ticks: left.end_tick - right.start_tick,
            });
        }

        let gap_ticks = right.start_tick - left.end_tick;
        if gap_ticks > policy.max_gap_tolerance_ticks {
            return Err(HealSplitError::TimelineGapExceeded {
                left: left.slice_id,
                right: right.slice_id,
                gap_ticks,
                tolerance_ticks: policy.max_gap_tolerance_ticks,
            });
        }

        let drift_frames = abs_diff_u64(left.source_end_frame, right.source_start_frame);
        if drift_frames > policy.max_source_drift_frames {
            return Err(HealSplitError::SourceFrameDiscontinuous {
                left: left.slice_id,
                right: right.slice_id,
                drift_frames,
                tolerance_frames: policy.max_source_drift_frames,
            });
        }

        total_absorbed_gap_ticks = total_absorbed_gap_ticks
            .checked_add(gap_ticks)
            .ok_or(HealSplitError::TickOverflow)?;
        total_absorbed_source_drift_frames = total_absorbed_source_drift_frames
            .checked_add(drift_frames)
            .ok_or(HealSplitError::SourceFrameOverflow)?;

        removed_seams.push(RemovedSeamRecord {
            left_slice_id: left.slice_id,
            right_slice_id: right.slice_id,
            seam_tick: left.end_tick,
            gap_ticks,
            source_drift_frames: drift_frames,
            cleared_left_fade_out: left.fade_out,
            cleared_right_fade_in: right.fade_in,
        });
    }

    let source_start_frame = first.source_start_frame;
    let source_end_frame = last.source_end_frame;
    if source_end_frame <= source_start_frame {
        return Err(HealSplitError::InvalidSourceFrameRange(last.slice_id));
    }
    let total_frames = source_end_frame - source_start_frame;

    let (fade_in, fade_out, fade_in_clamped, fade_out_clamped) =
        resolve_restored_fades(first, last, total_frames, policy)?;

    let healed = HealedSliceSpec {
        healed_id: first.slice_id,
        track_id: first.track_id,
        source_asset_id: first.source_asset_id,
        start_tick: first.start_tick,
        end_tick: last.end_tick,
        source_start_frame,
        source_end_frame,
        sample_rate_hz: first.sample_rate_hz,
        channel_count: first.channel_count,
        gain_mb: first.gain_mb,
        pitch_shift_cents: first.pitch_shift_cents,
        stretch_ratio_ppm: first.stretch_ratio_ppm,
        muted: first.muted,
        reversed: first.reversed,
        fade_in,
        fade_out,
        merged_slice_ids: seen_ids,
    };

    Ok(HealSplitOutcome {
        healed,
        removed_seams,
        original_slices: sorted,
        total_absorbed_gap_ticks,
        total_absorbed_source_drift_frames,
        fade_in_clamped,
        fade_out_clamped,
    })
}

pub fn restore_slices_from_outcome(outcome: &HealSplitOutcome) -> Vec<ClipSliceSpec> {
    outcome.original_slices.clone()
}

pub fn plan_heal_split_by_track(
    slices: &[ClipSliceSpec],
    protected_tracks: &BTreeSet<TrackId>,
    policy: &HealSplitPolicy,
) -> Result<TrackBatchHealReport, HealSplitError> {
    let mut grouped: BTreeMap<TrackId, Vec<ClipSliceSpec>> = BTreeMap::new();
    for slice in slices {
        grouped
            .entry(slice.track_id)
            .or_default()
            .push(slice.clone());
    }

    let mut outcomes = BTreeMap::new();
    let mut total_merged_slices = 0usize;
    let mut total_removed_seams = 0usize;

    for (track_id, group) in grouped {
        let outcome = plan_heal_split(&group, protected_tracks, policy)?;
        total_merged_slices += outcome.healed.merged_slice_ids.len();
        total_removed_seams += outcome.removed_seams.len();
        outcomes.insert(track_id, outcome);
    }

    Ok(TrackBatchHealReport {
        outcomes,
        total_merged_slices,
        total_removed_seams,
    })
}

#[cfg(test)]
mod tests;
