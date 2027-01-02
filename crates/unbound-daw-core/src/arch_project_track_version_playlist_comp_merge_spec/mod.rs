use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_GAIN_MDB: i32 = -60_000;
const MAX_GAIN_MDB: i32 = 12_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const PERMILLE_SCALE: u32 = 1_000;
const MS_PER_SECOND: u64 = 1_000;
const SECONDS_PER_MINUTE: u128 = 60;
const BPM_MILLIS_SCALE: u128 = 1_000;
const MAX_FADE_MS_LIMIT: u64 = 30_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompMergeError {
    EmptyIdentifier(String),
    DuplicateVersionId(String),
    DuplicateRegionId(String),
    DuplicateSliceId(String),
    VersionNotFound(String),
    RegionNotFound(String),
    InvalidTimeRange {
        start: u64,
        end: u64,
    },
    InvalidSampleRate(u32),
    InvalidBpmMillis(u32),
    InvalidPpq(u32),
    InvalidFadeDuration {
        fade_ms: u64,
        min_ms: u64,
        max_ms: u64,
    },
    LockedTargetVersion(String),
    EmptySelection,
    SelectionVersionMismatch {
        slice_id: String,
        region_id: String,
        version_id: String,
    },
    SelectionOutOfRegion {
        slice_id: String,
        start: u64,
        end: u64,
        region_start: u64,
        region_end: u64,
    },
    CrossfadeTooLong {
        boundary_tick: u64,
        requested_samples: u64,
        max_samples: u64,
    },
    GainOutOfRange(i32),
    ArchiveRequiredForOverwrite(String),
    TrackMismatch {
        expected: String,
        actual: String,
    },
    NumericOverflow(String),
    UnresolvedConflict {
        left_slice_id: String,
        right_slice_id: String,
        overlap_start: u64,
        overlap_end: u64,
    },
    MutedSourceRejected {
        slice_id: String,
        region_id: String,
    },
}

impl fmt::Display for CompMergeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(field) => write!(f, "标识符字段不能为空：{field}"),
            Self::DuplicateVersionId(id) => write!(f, "存在重复的轨道版本编号：{id}"),
            Self::DuplicateRegionId(id) => write!(f, "存在重复的播放列表片段编号：{id}"),
            Self::DuplicateSliceId(id) => write!(f, "存在重复的精选切片编号：{id}"),
            Self::VersionNotFound(id) => write!(f, "未找到指定的轨道版本：{id}"),
            Self::RegionNotFound(id) => write!(f, "未找到指定的播放列表片段：{id}"),
            Self::InvalidTimeRange { start, end } => {
                write!(f, "非法时间区间：起点 {start} 必须严格小于终点 {end}")
            }
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率 {rate} Hz 超出支持范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidBpmMillis(bpm) => write!(f, "曲速毫拍值 {bpm} 必须大于零"),
            Self::InvalidPpq(ppq) => write!(f, "每拍分辨率 {ppq} 必须大于零"),
            Self::InvalidFadeDuration {
                fade_ms,
                min_ms,
                max_ms,
            } => write!(
                f,
                "淡变时长 {fade_ms} ms 超出允许范围（{min_ms}..={max_ms} ms）"
            ),
            Self::LockedTargetVersion(id) => write!(f, "目标轨道版本处于锁定状态，禁止覆盖：{id}"),
            Self::EmptySelection => write!(f, "精选合并请求未包含任何有效切片"),
            Self::SelectionVersionMismatch {
                slice_id,
                region_id,
                version_id,
            } => write!(
                f,
                "切片 {slice_id} 引用的片段 {region_id} 不属于版本 {version_id}"
            ),
            Self::SelectionOutOfRegion {
                slice_id,
                start,
                end,
                region_start,
                region_end,
            } => write!(
                f,
                "切片 {slice_id} 区间 [{start}, {end}) 超出片段边界 [{region_start}, {region_end})"
            ),
            Self::CrossfadeTooLong {
                boundary_tick,
                requested_samples,
                max_samples,
            } => write!(
                f,
                "边界 {boundary_tick} 处淡变长度 {requested_samples} 采样超出可用上限 {max_samples} 采样"
            ),
            Self::GainOutOfRange(gain_mdb) => write!(
                f,
                "增益值 {gain_mdb} mdB 超出安全范围（{MIN_GAIN_MDB}..={MAX_GAIN_MDB} mdB）"
            ),
            Self::ArchiveRequiredForOverwrite(id) => {
                write!(f, "覆盖目标版本 {id} 前必须启用自动归档备份")
            }
            Self::TrackMismatch { expected, actual } => {
                write!(f, "轨道编号不一致：期望 {expected}，实际 {actual}")
            }
            Self::NumericOverflow(op) => write!(f, "数值计算发生溢出：{op}"),
            Self::UnresolvedConflict {
                left_slice_id,
                right_slice_id,
                overlap_start,
                overlap_end,
            } => write!(
                f,
                "切片 {left_slice_id} 与 {right_slice_id} 在 [{overlap_start}, {overlap_end}) 存在未解决冲突"
            ),
            Self::MutedSourceRejected {
                slice_id,
                region_id,
            } => write!(
                f,
                "切片 {slice_id} 引用的源片段 {region_id} 已静音且当前策略不允许合并静音片段"
            ),
        }
    }
}

impl Error for CompMergeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeCurve {
    Linear,
    EqualPower,
    SCurve,
    Exponential,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BoundaryMode {
    Crossfade,
    HardCut,
    FadeOutThenIn,
    OverlapBlend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MergeTargetMode {
    NewVersion,
    OverwriteTargetWithBackup,
    AppendToActiveLane,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictResolution {
    HighestPriority,
    LatestModified,
    ManualSelectionOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RegionLockState {
    Unlocked,
    Locked,
    Archived,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimebaseConfig {
    pub sample_rate_hz: u32,
    pub bpm_millis: u32,
    pub ppq: u32,
    pub default_fade_ms: u64,
    pub min_fade_ms: u64,
    pub max_fade_ms: u64,
}

impl TimebaseConfig {
    pub fn validate(&self) -> Result<(), CompMergeError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(CompMergeError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.bpm_millis == 0 {
            return Err(CompMergeError::InvalidBpmMillis(self.bpm_millis));
        }
        if self.ppq == 0 {
            return Err(CompMergeError::InvalidPpq(self.ppq));
        }
        if self.max_fade_ms > MAX_FADE_MS_LIMIT || self.min_fade_ms > self.max_fade_ms {
            return Err(CompMergeError::InvalidFadeDuration {
                fade_ms: self.max_fade_ms,
                min_ms: self.min_fade_ms,
                max_ms: MAX_FADE_MS_LIMIT,
            });
        }
        if self.default_fade_ms < self.min_fade_ms || self.default_fade_ms > self.max_fade_ms {
            return Err(CompMergeError::InvalidFadeDuration {
                fade_ms: self.default_fade_ms,
                min_ms: self.min_fade_ms,
                max_ms: self.max_fade_ms,
            });
        }
        Ok(())
    }

    pub fn ms_to_samples(&self, ms: u64) -> Result<u64, CompMergeError> {
        let numerator = u128::from(ms)
            .checked_mul(u128::from(self.sample_rate_hz))
            .ok_or_else(|| CompMergeError::NumericOverflow("毫秒转采样乘法溢出".to_string()))?;
        let samples = (numerator + u128::from(MS_PER_SECOND / 2)) / u128::from(MS_PER_SECOND);
        u64::try_from(samples)
            .map_err(|_| CompMergeError::NumericOverflow("毫秒转采样超出 u64".to_string()))
    }

    pub fn ticks_to_samples(&self, ticks: u64) -> Result<u64, CompMergeError> {
        let numerator = u128::from(ticks)
            .checked_mul(SECONDS_PER_MINUTE)
            .and_then(|v| v.checked_mul(BPM_MILLIS_SCALE))
            .and_then(|v| v.checked_mul(u128::from(self.sample_rate_hz)))
            .ok_or_else(|| CompMergeError::NumericOverflow("拍点转采样分子溢出".to_string()))?;
        let denominator = u128::from(self.bpm_millis)
            .checked_mul(u128::from(self.ppq))
            .ok_or_else(|| CompMergeError::NumericOverflow("拍点转采样分母溢出".to_string()))?;
        if denominator == 0 {
            return Err(CompMergeError::InvalidPpq(self.ppq));
        }
        let samples = (numerator + denominator / 2) / denominator;
        u64::try_from(samples)
            .map_err(|_| CompMergeError::NumericOverflow("拍点转采样超出 u64".to_string()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistRegion {
    pub region_id: String,
    pub version_id: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_offset_samples: u64,
    pub gain_mdb: i32,
    pub muted: bool,
    pub priority: u32,
    pub modified_seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackVersionPlaylist {
    pub version_id: String,
    pub track_id: String,
    pub label: String,
    pub lock_state: RegionLockState,
    pub regions: BTreeMap<String, PlaylistRegion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompSelectionSlice {
    pub slice_id: String,
    pub version_id: String,
    pub region_id: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub fade_in_override_ms: Option<u64>,
    pub fade_out_override_ms: Option<u64>,
    pub curve: FadeCurve,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompMergePolicy {
    pub target_mode: MergeTargetMode,
    pub boundary_mode: BoundaryMode,
    pub default_curve: FadeCurve,
    pub conflict_resolution: ConflictResolution,
    pub auto_heal_micro_gaps_ticks: u64,
    pub snap_zero_crossing: bool,
    pub require_backup_on_overwrite: bool,
    pub preserve_source_mute_state: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompMergeRequest {
    pub track_id: String,
    pub target_version_id: String,
    pub target_label: String,
    pub timebase: TimebaseConfig,
    pub policy: CompMergePolicy,
    pub versions: BTreeMap<String, TrackVersionPlaylist>,
    pub selections: Vec<CompSelectionSlice>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundaryFadePlan {
    pub boundary_id: String,
    pub left_slice_id: String,
    pub right_slice_id: String,
    pub boundary_tick: u64,
    pub boundary_sample: u64,
    pub mode: BoundaryMode,
    pub curve: FadeCurve,
    pub fade_out_samples: u64,
    pub fade_in_samples: u64,
    pub overlap_samples: u64,
    pub zero_crossing_aligned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedSegment {
    pub segment_id: String,
    pub source_version_id: String,
    pub source_region_id: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub source_offset_samples: u64,
    pub gain_mdb: i32,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
    pub curve: FadeCurve,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeAuditEntry {
    pub code: String,
    pub detail: String,
    pub tick_position: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergePlanReport {
    pub track_id: String,
    pub target_version_id: String,
    pub backup_version_id: Option<String>,
    pub segments: Vec<MergedSegment>,
    pub boundary_fades: Vec<BoundaryFadePlan>,
    pub source_versions_used: BTreeSet<String>,
    pub total_duration_ticks: u64,
    pub total_duration_samples: u64,
    pub micro_gaps_healed: usize,
    pub conflicts_resolved: usize,
    pub audit_entries: Vec<MergeAuditEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompMergePlan {
    pub report: MergePlanReport,
    pub materialized_playlist: TrackVersionPlaylist,
}

fn require_non_empty(value: &str, field: &str) -> Result<(), CompMergeError> {
    if value.trim().is_empty() {
        return Err(CompMergeError::EmptyIdentifier(field.to_string()));
    }
    Ok(())
}

pub fn validate_playlist(
    playlist: &TrackVersionPlaylist,
    expected_track_id: &str,
) -> Result<(), CompMergeError> {
    require_non_empty(&playlist.version_id, "version_id")?;
    require_non_empty(&playlist.track_id, "track_id")?;
    require_non_empty(&playlist.label, "label")?;
    if playlist.track_id != expected_track_id {
        return Err(CompMergeError::TrackMismatch {
            expected: expected_track_id.to_string(),
            actual: playlist.track_id.clone(),
        });
    }
    let mut seen_regions = BTreeSet::new();
    for (key, region) in &playlist.regions {
        require_non_empty(key, "region_key")?;
        require_non_empty(&region.region_id, "region_id")?;
        if key != &region.region_id {
            return Err(CompMergeError::RegionNotFound(key.clone()));
        }
        if !seen_regions.insert(region.region_id.clone()) {
            return Err(CompMergeError::DuplicateRegionId(region.region_id.clone()));
        }
        if region.version_id != playlist.version_id {
            return Err(CompMergeError::SelectionVersionMismatch {
                slice_id: region.region_id.clone(),
                region_id: region.region_id.clone(),
                version_id: playlist.version_id.clone(),
            });
        }
        if region.start_tick >= region.end_tick {
            return Err(CompMergeError::InvalidTimeRange {
                start: region.start_tick,
                end: region.end_tick,
            });
        }
        if !(MIN_GAIN_MDB..=MAX_GAIN_MDB).contains(&region.gain_mdb) {
            return Err(CompMergeError::GainOutOfRange(region.gain_mdb));
        }
    }
    Ok(())
}

pub fn evaluate_fade_gain_permille(
    curve: FadeCurve,
    position_permille: u32,
    is_fade_in: bool,
) -> u32 {
    let clamped = position_permille.min(PERMILLE_SCALE);
    let t = f64::from(clamped) / f64::from(PERMILLE_SCALE);
    let shaped = match curve {
        FadeCurve::Linear => t,
        FadeCurve::EqualPower => (t * std::f64::consts::FRAC_PI_2).sin(),
        FadeCurve::SCurve => t * t * (3.0 - 2.0 * t),
        FadeCurve::Exponential => t * t * t,
    };
    let ratio = if is_fade_in { shaped } else { 1.0 - shaped };
    let scaled = (ratio * f64::from(PERMILLE_SCALE)).round();
    if scaled <= 0.0 {
        0
    } else if scaled >= f64::from(PERMILLE_SCALE) {
        PERMILLE_SCALE
    } else {
        scaled as u32
    }
}

fn slice_rank(
    slice: &CompSelectionSlice,
    versions: &BTreeMap<String, TrackVersionPlaylist>,
    resolution: ConflictResolution,
) -> Result<(u64, String), CompMergeError> {
    let version = versions
        .get(&slice.version_id)
        .ok_or_else(|| CompMergeError::VersionNotFound(slice.version_id.clone()))?;
    let region = version
        .regions
        .get(&slice.region_id)
        .ok_or_else(|| CompMergeError::RegionNotFound(slice.region_id.clone()))?;
    let score = match resolution {
        ConflictResolution::HighestPriority => u64::from(region.priority),
        ConflictResolution::LatestModified => region.modified_seq,
        ConflictResolution::ManualSelectionOnly => 0,
    };
    Ok((score, slice.slice_id.clone()))
}

pub fn resolve_comp_conflicts(
    slices: &[CompSelectionSlice],
    versions: &BTreeMap<String, TrackVersionPlaylist>,
    resolution: ConflictResolution,
) -> Result<(Vec<CompSelectionSlice>, usize), CompMergeError> {
    let mut ordered: Vec<CompSelectionSlice> = slices.to_vec();
    ordered.sort_by(|a, b| {
        a.start_tick
            .cmp(&b.start_tick)
            .then_with(|| a.end_tick.cmp(&b.end_tick))
            .then_with(|| a.slice_id.cmp(&b.slice_id))
    });

    let mut resolved: Vec<CompSelectionSlice> = Vec::new();
    let mut conflict_count = 0usize;

    for candidate in ordered {
        if let Some(prev) = resolved.pop() {
            if candidate.start_tick < prev.end_tick {
                if resolution == ConflictResolution::ManualSelectionOnly {
                    return Err(CompMergeError::UnresolvedConflict {
                        left_slice_id: prev.slice_id,
                        right_slice_id: candidate.slice_id,
                        overlap_start: candidate.start_tick,
                        overlap_end: prev.end_tick.min(candidate.end_tick),
                    });
                }
                conflict_count += 1;
                let prev_rank = slice_rank(&prev, versions, resolution)?;
                let cand_rank = slice_rank(&candidate, versions, resolution)?;
                if cand_rank.0 > prev_rank.0 {
                    if prev.start_tick < candidate.start_tick {
                        let mut trimmed_prev = prev;
                        trimmed_prev.end_tick = candidate.start_tick;
                        resolved.push(trimmed_prev);
                    }
                    let orig_end = candidate.end_tick;
                    resolved.push(candidate);
                    if let Some(last) = resolved.last()
                        && last.end_tick < orig_end
                    {
                        conflict_count += 0;
                    }
                } else {
                    resolved.push(prev);
                    let prev_end = resolved
                        .last()
                        .map(|item| item.end_tick)
                        .unwrap_or(candidate.start_tick);
                    if candidate.end_tick > prev_end {
                        let mut trimmed_cand = candidate;
                        trimmed_cand.start_tick = prev_end;
                        resolved.push(trimmed_cand);
                    }
                }
            } else {
                resolved.push(prev);
                resolved.push(candidate);
            }
        } else {
            resolved.push(candidate);
        }
    }

    Ok((resolved, conflict_count))
}

pub fn heal_micro_gaps(slices: &mut [CompSelectionSlice], max_gap_ticks: u64) -> usize {
    if max_gap_ticks == 0 || slices.len() < 2 {
        return 0;
    }
    let mut healed = 0usize;
    for idx in 0..(slices.len() - 1) {
        let left_end = slices[idx].end_tick;
        let right_start = slices[idx + 1].start_tick;
        if right_start > left_end && (right_start - left_end) <= max_gap_ticks {
            let midpoint = left_end + (right_start - left_end) / 2;
            slices[idx].end_tick = midpoint;
            slices[idx + 1].start_tick = midpoint;
            healed += 1;
        }
    }
    healed
}

fn validate_fade_override(
    override_ms: Option<u64>,
    timebase: &TimebaseConfig,
) -> Result<u64, CompMergeError> {
    let ms = override_ms.unwrap_or(timebase.default_fade_ms);
    if ms < timebase.min_fade_ms || ms > timebase.max_fade_ms {
        return Err(CompMergeError::InvalidFadeDuration {
            fade_ms: ms,
            min_ms: timebase.min_fade_ms,
            max_ms: timebase.max_fade_ms,
        });
    }
    timebase.ms_to_samples(ms)
}

pub fn plan_comp_merge(request: &CompMergeRequest) -> Result<CompMergePlan, CompMergeError> {
    require_non_empty(&request.track_id, "track_id")?;
    require_non_empty(&request.target_version_id, "target_version_id")?;
    require_non_empty(&request.target_label, "target_label")?;
    request.timebase.validate()?;

    if request.selections.is_empty() {
        return Err(CompMergeError::EmptySelection);
    }

    let mut seen_versions = BTreeSet::new();
    for (key, playlist) in &request.versions {
        require_non_empty(key, "version_key")?;
        if key != &playlist.version_id {
            return Err(CompMergeError::VersionNotFound(key.clone()));
        }
        if !seen_versions.insert(playlist.version_id.clone()) {
            return Err(CompMergeError::DuplicateVersionId(
                playlist.version_id.clone(),
            ));
        }
        validate_playlist(playlist, &request.track_id)?;
    }

    let mut backup_version_id = None;
    match request.policy.target_mode {
        MergeTargetMode::OverwriteTargetWithBackup => {
            if !request.policy.require_backup_on_overwrite {
                return Err(CompMergeError::ArchiveRequiredForOverwrite(
                    request.target_version_id.clone(),
                ));
            }
            if let Some(target) = request.versions.get(&request.target_version_id)
                && target.lock_state == RegionLockState::Locked
            {
                return Err(CompMergeError::LockedTargetVersion(
                    request.target_version_id.clone(),
                ));
            }
            backup_version_id = Some(format!("{}_backup", request.target_version_id));
        }
        MergeTargetMode::NewVersion => {
            if request.versions.contains_key(&request.target_version_id) {
                return Err(CompMergeError::DuplicateVersionId(
                    request.target_version_id.clone(),
                ));
            }
        }
        MergeTargetMode::AppendToActiveLane => {
            if let Some(target) = request.versions.get(&request.target_version_id)
                && target.lock_state == RegionLockState::Locked
            {
                return Err(CompMergeError::LockedTargetVersion(
                    request.target_version_id.clone(),
                ));
            }
        }
    }

    let mut seen_slices = BTreeSet::new();
    for slice in &request.selections {
        require_non_empty(&slice.slice_id, "slice_id")?;
        require_non_empty(&slice.version_id, "slice.version_id")?;
        require_non_empty(&slice.region_id, "slice.region_id")?;
        if !seen_slices.insert(slice.slice_id.clone()) {
            return Err(CompMergeError::DuplicateSliceId(slice.slice_id.clone()));
        }
        if slice.start_tick >= slice.end_tick {
            return Err(CompMergeError::InvalidTimeRange {
                start: slice.start_tick,
                end: slice.end_tick,
            });
        }
        let version = request
            .versions
            .get(&slice.version_id)
            .ok_or_else(|| CompMergeError::VersionNotFound(slice.version_id.clone()))?;
        let region = version
            .regions
            .get(&slice.region_id)
            .ok_or_else(|| CompMergeError::RegionNotFound(slice.region_id.clone()))?;
        if region.version_id != slice.version_id {
            return Err(CompMergeError::SelectionVersionMismatch {
                slice_id: slice.slice_id.clone(),
                region_id: slice.region_id.clone(),
                version_id: slice.version_id.clone(),
            });
        }
        if slice.start_tick < region.start_tick || slice.end_tick > region.end_tick {
            return Err(CompMergeError::SelectionOutOfRegion {
                slice_id: slice.slice_id.clone(),
                start: slice.start_tick,
                end: slice.end_tick,
                region_start: region.start_tick,
                region_end: region.end_tick,
            });
        }
        if region.muted && !request.policy.preserve_source_mute_state {
            return Err(CompMergeError::MutedSourceRejected {
                slice_id: slice.slice_id.clone(),
                region_id: region.region_id.clone(),
            });
        }
        let _ = validate_fade_override(slice.fade_in_override_ms, &request.timebase)?;
        let _ = validate_fade_override(slice.fade_out_override_ms, &request.timebase)?;
    }

    let (mut resolved_slices, conflicts_resolved) = resolve_comp_conflicts(
        &request.selections,
        &request.versions,
        request.policy.conflict_resolution,
    )?;

    let micro_gaps_healed = heal_micro_gaps(
        &mut resolved_slices,
        request.policy.auto_heal_micro_gaps_ticks,
    );

    let mut segments = Vec::with_capacity(resolved_slices.len());
    let mut source_versions_used = BTreeSet::new();
    let mut materialized_regions = BTreeMap::new();
    let mut audit_entries = Vec::new();

    if let Some(backup_id) = &backup_version_id {
        audit_entries.push(MergeAuditEntry {
            code: "BACKUP_PLANNED".to_string(),
            detail: format!("已规划覆盖前备份版本 {backup_id}"),
            tick_position: None,
        });
    }
    if conflicts_resolved > 0 {
        audit_entries.push(MergeAuditEntry {
            code: "CONFLICTS_RESOLVED".to_string(),
            detail: format!("已按策略自动解决 {conflicts_resolved} 处重叠冲突"),
            tick_position: None,
        });
    }
    if micro_gaps_healed > 0 {
        audit_entries.push(MergeAuditEntry {
            code: "MICRO_GAPS_HEALED".to_string(),
            detail: format!("已自动缝合 {micro_gaps_healed} 处微间隙"),
            tick_position: None,
        });
    }

    for (index, slice) in resolved_slices.iter().enumerate() {
        let version = request
            .versions
            .get(&slice.version_id)
            .ok_or_else(|| CompMergeError::VersionNotFound(slice.version_id.clone()))?;
        let region = version
            .regions
            .get(&slice.region_id)
            .ok_or_else(|| CompMergeError::RegionNotFound(slice.region_id.clone()))?;
        let start_sample = request.timebase.ticks_to_samples(slice.start_tick)?;
        let end_sample = request.timebase.ticks_to_samples(slice.end_tick)?;
        let duration_samples = end_sample.saturating_sub(start_sample);
        let region_start_sample = request.timebase.ticks_to_samples(region.start_tick)?;
        let delta_samples = start_sample.saturating_sub(region_start_sample);
        let source_offset_samples = region
            .source_offset_samples
            .checked_add(delta_samples)
            .ok_or_else(|| CompMergeError::NumericOverflow("源采样偏移计算溢出".to_string()))?;

        let raw_in = validate_fade_override(slice.fade_in_override_ms, &request.timebase)?;
        let raw_out = validate_fade_override(slice.fade_out_override_ms, &request.timebase)?;
        let half_len = duration_samples / 2;
        let fade_in_samples = raw_in.min(half_len);
        let fade_out_samples = raw_out.min(half_len);

        source_versions_used.insert(slice.version_id.clone());

        let segment_id = format!("{}_seg_{:03}", request.target_version_id, index + 1);
        segments.push(MergedSegment {
            segment_id: segment_id.clone(),
            source_version_id: slice.version_id.clone(),
            source_region_id: slice.region_id.clone(),
            start_tick: slice.start_tick,
            end_tick: slice.end_tick,
            start_sample,
            end_sample,
            source_offset_samples,
            gain_mdb: region.gain_mdb,
            fade_in_samples,
            fade_out_samples,
            curve: slice.curve,
        });

        materialized_regions.insert(
            segment_id.clone(),
            PlaylistRegion {
                region_id: segment_id,
                version_id: request.target_version_id.clone(),
                start_tick: slice.start_tick,
                end_tick: slice.end_tick,
                source_offset_samples,
                gain_mdb: region.gain_mdb,
                muted: region.muted && request.policy.preserve_source_mute_state,
                priority: region.priority,
                modified_seq: region.modified_seq,
            },
        );
    }

    let mut boundary_fades = Vec::new();
    for idx in 0..segments.len().saturating_sub(1) {
        let left = &segments[idx];
        let right = &segments[idx + 1];
        if left.end_tick != right.start_tick {
            continue;
        }
        let left_len = left.end_sample.saturating_sub(left.start_sample);
        let right_len = right.end_sample.saturating_sub(right.start_sample);
        let max_allowed = left_len.min(right_len) / 2;

        let (fade_out_samples, fade_in_samples, overlap_samples) =
            match request.policy.boundary_mode {
                BoundaryMode::HardCut => (0, 0, 0),
                BoundaryMode::FadeOutThenIn => {
                    let fo = left.fade_out_samples.min(max_allowed);
                    let fi = right.fade_in_samples.min(max_allowed);
                    (fo, fi, 0)
                }
                BoundaryMode::Crossfade | BoundaryMode::OverlapBlend => {
                    let requested = left.fade_out_samples.max(right.fade_in_samples);
                    if requested > max_allowed && max_allowed == 0 {
                        return Err(CompMergeError::CrossfadeTooLong {
                            boundary_tick: left.end_tick,
                            requested_samples: requested,
                            max_samples: max_allowed,
                        });
                    }
                    let actual = requested.min(max_allowed);
                    (actual, actual, actual)
                }
            };

        boundary_fades.push(BoundaryFadePlan {
            boundary_id: format!("{}_bnd_{:03}", request.target_version_id, idx + 1),
            left_slice_id: left.segment_id.clone(),
            right_slice_id: right.segment_id.clone(),
            boundary_tick: left.end_tick,
            boundary_sample: left.end_sample,
            mode: request.policy.boundary_mode,
            curve: request.policy.default_curve,
            fade_out_samples,
            fade_in_samples,
            overlap_samples,
            zero_crossing_aligned: request.policy.snap_zero_crossing,
        });
    }

    let first_start_tick = segments.first().map(|s| s.start_tick).unwrap_or(0);
    let last_end_tick = segments.last().map(|s| s.end_tick).unwrap_or(0);
    let first_start_sample = segments.first().map(|s| s.start_sample).unwrap_or(0);
    let last_end_sample = segments.last().map(|s| s.end_sample).unwrap_or(0);

    let report = MergePlanReport {
        track_id: request.track_id.clone(),
        target_version_id: request.target_version_id.clone(),
        backup_version_id,
        segments,
        boundary_fades,
        source_versions_used,
        total_duration_ticks: last_end_tick.saturating_sub(first_start_tick),
        total_duration_samples: last_end_sample.saturating_sub(first_start_sample),
        micro_gaps_healed,
        conflicts_resolved,
        audit_entries,
    };

    let materialized_playlist = TrackVersionPlaylist {
        version_id: request.target_version_id.clone(),
        track_id: request.track_id.clone(),
        label: request.target_label.clone(),
        lock_state: RegionLockState::Unlocked,
        regions: materialized_regions,
    };

    let plan = CompMergePlan {
        report,
        materialized_playlist,
    };
    verify_merge_plan_invariants(&plan)?;
    Ok(plan)
}

pub fn verify_merge_plan_invariants(plan: &CompMergePlan) -> Result<(), CompMergeError> {
    if plan.report.segments.is_empty() {
        return Err(CompMergeError::EmptySelection);
    }
    validate_playlist(&plan.materialized_playlist, &plan.report.track_id)?;
    for idx in 0..plan.report.segments.len() {
        let seg = &plan.report.segments[idx];
        if seg.start_tick >= seg.end_tick {
            return Err(CompMergeError::InvalidTimeRange {
                start: seg.start_tick,
                end: seg.end_tick,
            });
        }
        if idx > 0 {
            let prev = &plan.report.segments[idx - 1];
            if seg.start_tick < prev.end_tick {
                return Err(CompMergeError::UnresolvedConflict {
                    left_slice_id: prev.segment_id.clone(),
                    right_slice_id: seg.segment_id.clone(),
                    overlap_start: seg.start_tick,
                    overlap_end: prev.end_tick,
                });
            }
        }
    }
    for bnd in &plan.report.boundary_fades {
        if bnd.mode == BoundaryMode::HardCut
            && (bnd.fade_in_samples != 0 || bnd.fade_out_samples != 0 || bnd.overlap_samples != 0)
        {
            return Err(CompMergeError::CrossfadeTooLong {
                boundary_tick: bnd.boundary_tick,
                requested_samples: bnd.fade_in_samples.max(bnd.fade_out_samples),
                max_samples: 0,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
