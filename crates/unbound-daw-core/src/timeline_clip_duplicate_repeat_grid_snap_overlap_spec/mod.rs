use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_REPEAT_COUNT: usize = 512;
const MAX_CLIPS_PER_TRACK: usize = 4096;
const MAX_FADE_TICKS: u64 = 19200;
const MIN_PPQ: u64 = 24;
const MAX_PPQ: u64 = 9600;
const MAX_DENOMINATOR: u32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceAssetId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u32,
    pub denominator: u32,
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

impl TimeSignature {
    pub fn new(numerator: u32, denominator: u32) -> Result<Self, RepeatGridError> {
        if numerator == 0
            || denominator == 0
            || denominator > MAX_DENOMINATOR
            || !denominator.is_power_of_two()
        {
            return Err(RepeatGridError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn ticks_per_beat(&self, ppq: u64) -> Result<u64, RepeatGridError> {
        validate_ppq(ppq)?;
        let denom = u64::from(self.denominator);
        let scaled = ppq.checked_mul(4).ok_or(RepeatGridError::TickOverflow)?;
        if scaled % denom != 0 {
            return Err(RepeatGridError::InvalidGridDivision);
        }
        Ok(scaled / denom)
    }

    pub fn ticks_per_bar(&self, ppq: u64) -> Result<u64, RepeatGridError> {
        let per_beat = self.ticks_per_beat(ppq)?;
        per_beat
            .checked_mul(u64::from(self.numerator))
            .ok_or(RepeatGridError::TickOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridResolution {
    Off,
    Bar,
    HalfBar,
    Beat,
    Eighth,
    Sixteenth,
    TripletEighth,
    CustomTicks(u64),
}

impl GridResolution {
    pub fn division_ticks(&self, ppq: u64, sig: TimeSignature) -> Result<u64, RepeatGridError> {
        validate_ppq(ppq)?;
        let validated_sig = TimeSignature::new(sig.numerator, sig.denominator)?;
        match *self {
            Self::Off => Ok(0),
            Self::Bar => validated_sig.ticks_per_bar(ppq),
            Self::HalfBar => {
                let bar = validated_sig.ticks_per_bar(ppq)?;
                let half = bar / 2;
                if half == 0 {
                    return Err(RepeatGridError::InvalidGridDivision);
                }
                Ok(half)
            }
            Self::Beat => validated_sig.ticks_per_beat(ppq),
            Self::Eighth => {
                let eighth = ppq / 2;
                if eighth == 0 {
                    return Err(RepeatGridError::InvalidGridDivision);
                }
                Ok(eighth)
            }
            Self::Sixteenth => {
                let sixteenth = ppq / 4;
                if sixteenth == 0 {
                    return Err(RepeatGridError::InvalidGridDivision);
                }
                Ok(sixteenth)
            }
            Self::TripletEighth => {
                let triplet = ppq / 3;
                if triplet == 0 {
                    return Err(RepeatGridError::InvalidGridDivision);
                }
                Ok(triplet)
            }
            Self::CustomTicks(ticks) => {
                if ticks == 0 {
                    return Err(RepeatGridError::InvalidGridDivision);
                }
                Ok(ticks)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SnapMode {
    #[default]
    Absolute,
    RelativeOffset,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatStepMode {
    Contiguous,
    GridAligned,
    FixedStride { stride_ticks: u64 },
    BarStride { bars: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverlapPolicy {
    AllowOverlap,
    #[default]
    OverwriteExisting,
    TrimIncomingTail,
    TrimOutgoingTail,
    AutoCrossfade {
        crossfade_ticks: u64,
    },
    RejectOverlap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TailTruncatePolicy {
    #[default]
    PreserveFullTail,
    TruncateToNextStart,
    TruncateToBarBoundary,
    TruncateWithFadeOut {
        fade_ticks: u64,
    },
    FixedTailLimit {
        max_tail_ticks: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: ClipId,
    pub track_id: TrackId,
    pub asset_id: SourceAssetId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_offset_ticks: u64,
    pub nominal_content_ticks: u64,
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
    pub locked: bool,
    pub muted: bool,
    pub gain_milli_db: i32,
}

impl TimelineClip {
    pub fn duration_ticks(&self) -> Result<u64, RepeatGridError> {
        if self.end_tick <= self.start_tick {
            return Err(RepeatGridError::InvalidClipRange {
                clip_id: self.id,
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        Ok(self.end_tick - self.start_tick)
    }

    pub fn overlaps(&self, start_tick: u64, end_tick: u64) -> bool {
        self.start_tick < end_tick && start_tick < self.end_tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeSeam {
    pub left_clip_id: ClipId,
    pub right_clip_id: ClipId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackLaneState {
    pub track_id: TrackId,
    pub locked: bool,
    pub clips: BTreeMap<ClipId, TimelineClip>,
    pub seams: Vec<CrossfadeSeam>,
    pub next_clip_id: u64,
}

impl TrackLaneState {
    pub fn new(track_id: TrackId) -> Self {
        Self {
            track_id,
            locked: false,
            clips: BTreeMap::new(),
            seams: Vec::new(),
            next_clip_id: 1,
        }
    }

    pub fn insert_clip(&mut self, clip: TimelineClip) -> Result<(), RepeatGridError> {
        if clip.track_id != self.track_id {
            return Err(RepeatGridError::CrossTrackMismatch {
                expected: self.track_id,
                actual: clip.track_id,
            });
        }
        clip.duration_ticks()?;
        if self.clips.contains_key(&clip.id) {
            return Err(RepeatGridError::DuplicateClipId(clip.id));
        }
        if self.clips.len() >= MAX_CLIPS_PER_TRACK {
            return Err(RepeatGridError::TrackClipLimitExceeded {
                limit: MAX_CLIPS_PER_TRACK,
            });
        }
        if clip.id.0 >= self.next_clip_id {
            self.next_clip_id = clip
                .id
                .0
                .checked_add(1)
                .ok_or(RepeatGridError::TickOverflow)?;
        }
        self.clips.insert(clip.id, clip);
        Ok(())
    }

    fn allocate_clip_id(&mut self) -> Result<ClipId, RepeatGridError> {
        let id = ClipId(self.next_clip_id);
        self.next_clip_id = self
            .next_clip_id
            .checked_add(1)
            .ok_or(RepeatGridError::TickOverflow)?;
        Ok(id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatPlanRequest {
    pub track_id: TrackId,
    pub source_clip_ids: Vec<ClipId>,
    pub repeat_count: usize,
    pub step_mode: RepeatStepMode,
    pub snap_mode: SnapMode,
    pub grid: GridResolution,
    pub overlap_policy: OverlapPolicy,
    pub tail_policy: TailTruncatePolicy,
    pub ppq: u64,
    pub time_signature: TimeSignature,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatPreviewItem {
    pub instance_index: usize,
    pub source_clip_id: ClipId,
    pub new_clip_id: ClipId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub truncated_tail_ticks: u64,
    pub fade_out_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedClipRecord {
    pub clip_id: ClipId,
    pub start_tick: u64,
    pub end_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrimmedClipRecord {
    pub clip_id: ClipId,
    pub before_start_tick: u64,
    pub before_end_tick: u64,
    pub after_start_tick: u64,
    pub after_end_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatPlanReport {
    pub created_clips: Vec<RepeatPreviewItem>,
    pub removed_clips: Vec<RemovedClipRecord>,
    pub trimmed_clips: Vec<TrimmedClipRecord>,
    pub seams: Vec<CrossfadeSeam>,
    pub total_truncated_tail_ticks: u64,
    pub total_overlap_resolved: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatUndoSnapshot {
    previous_state: TrackLaneState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepeatGridError {
    EmptySelection,
    TrackLocked(TrackId),
    ClipLocked(ClipId),
    ClipNotFound(ClipId),
    DuplicateClipId(ClipId),
    CrossTrackMismatch {
        expected: TrackId,
        actual: TrackId,
    },
    InvalidRepeatCount {
        count: usize,
        limit: usize,
    },
    TrackClipLimitExceeded {
        limit: usize,
    },
    InvalidPpq {
        ppq: u64,
    },
    InvalidTimeSignature {
        numerator: u32,
        denominator: u32,
    },
    InvalidGridDivision,
    InvalidStride,
    InvalidFadeDuration {
        fade_ticks: u64,
        limit: u64,
    },
    InvalidClipRange {
        clip_id: ClipId,
        start_tick: u64,
        end_tick: u64,
    },
    TickOverflow,
    TickUnderflow,
    OverlapRejected {
        existing_clip_id: ClipId,
        start_tick: u64,
        end_tick: u64,
    },
}

impl fmt::Display for RepeatGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::EmptySelection => write!(f, "未选择任何待重复排列的时间轴片段"),
            Self::TrackLocked(track_id) => {
                write!(f, "目标轨道 {} 已锁定，无法执行批量重复排列", track_id.0)
            }
            Self::ClipLocked(clip_id) => {
                write!(f, "片段 {} 已锁定，无法被覆盖或截断", clip_id.0)
            }
            Self::ClipNotFound(clip_id) => write!(f, "找不到指定的片段编号 {}", clip_id.0),
            Self::DuplicateClipId(clip_id) => write!(f, "轨道中已存在重复片段编号 {}", clip_id.0),
            Self::CrossTrackMismatch { expected, actual } => write!(
                f,
                "片段所属轨道不匹配，期望轨道 {}，实际轨道 {}",
                expected.0, actual.0
            ),
            Self::InvalidRepeatCount { count, limit } => {
                write!(f, "重复次数 {} 无效，允许范围为 1 至 {}", count, limit)
            }
            Self::TrackClipLimitExceeded { limit } => {
                write!(f, "轨道片段数量超过上限 {}", limit)
            }
            Self::InvalidPpq { ppq } => {
                write!(
                    f,
                    "每拍分辨率 PPQ={} 无效，允许范围为 {} 至 {}",
                    ppq, MIN_PPQ, MAX_PPQ
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "拍号 {}/{} 无效", numerator, denominator),
            Self::InvalidGridDivision => write!(f, "网格对齐步长无效，必须大于零"),
            Self::InvalidStride => write!(f, "重复步进距离必须大于零"),
            Self::InvalidFadeDuration { fade_ticks, limit } => {
                write!(f, "淡出时长 {} 超过上限 {}", fade_ticks, limit)
            }
            Self::InvalidClipRange {
                clip_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "片段 {} 的时间区间无效（起始 {}，结束 {}）",
                clip_id.0, start_tick, end_tick
            ),
            Self::TickOverflow => write!(f, "时间轴 Tick 计算发生正向溢出"),
            Self::TickUnderflow => write!(f, "时间轴 Tick 计算发生负向溢出"),
            Self::OverlapRejected {
                existing_clip_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "与现有片段 {} 发生重叠（{} 至 {}），当前策略禁止重叠",
                existing_clip_id.0, start_tick, end_tick
            ),
        }
    }
}

impl std::error::Error for RepeatGridError {}

fn validate_ppq(ppq: u64) -> Result<(), RepeatGridError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(RepeatGridError::InvalidPpq { ppq });
    }
    Ok(())
}

pub fn align_tick(
    tick: u64,
    base_offset: u64,
    resolution: GridResolution,
    mode: SnapMode,
    ppq: u64,
    sig: TimeSignature,
) -> Result<u64, RepeatGridError> {
    let division = resolution.division_ticks(ppq, sig)?;
    if division == 0 {
        return Ok(tick);
    }
    match mode {
        SnapMode::Absolute => round_nearest_multiple(tick, division),
        SnapMode::Floor => Ok((tick / division) * division),
        SnapMode::Ceil => ceil_multiple(tick, division),
        SnapMode::RelativeOffset => {
            let offset_mod = base_offset % division;
            if tick < offset_mod {
                return Err(RepeatGridError::TickUnderflow);
            }
            let shifted = tick - offset_mod;
            let snapped = round_nearest_multiple(shifted, division)?;
            snapped
                .checked_add(offset_mod)
                .ok_or(RepeatGridError::TickOverflow)
        }
    }
}

fn round_nearest_multiple(value: u64, division: u64) -> Result<u64, RepeatGridError> {
    let rem = value % division;
    let floor = value - rem;
    if rem.saturating_mul(2) >= division {
        floor
            .checked_add(division)
            .ok_or(RepeatGridError::TickOverflow)
    } else {
        Ok(floor)
    }
}

fn ceil_multiple(value: u64, division: u64) -> Result<u64, RepeatGridError> {
    let rem = value % division;
    if rem == 0 {
        Ok(value)
    } else {
        (value - rem)
            .checked_add(division)
            .ok_or(RepeatGridError::TickOverflow)
    }
}

fn validate_request(
    state: &TrackLaneState,
    req: &RepeatPlanRequest,
) -> Result<Vec<TimelineClip>, RepeatGridError> {
    if state.track_id != req.track_id {
        return Err(RepeatGridError::CrossTrackMismatch {
            expected: state.track_id,
            actual: req.track_id,
        });
    }
    if state.locked {
        return Err(RepeatGridError::TrackLocked(state.track_id));
    }
    if req.source_clip_ids.is_empty() {
        return Err(RepeatGridError::EmptySelection);
    }
    if req.repeat_count == 0 || req.repeat_count > MAX_REPEAT_COUNT {
        return Err(RepeatGridError::InvalidRepeatCount {
            count: req.repeat_count,
            limit: MAX_REPEAT_COUNT,
        });
    }
    validate_ppq(req.ppq)?;
    let _ = TimeSignature::new(req.time_signature.numerator, req.time_signature.denominator)?;

    if let OverlapPolicy::AutoCrossfade { crossfade_ticks } = req.overlap_policy {
        if crossfade_ticks == 0 || crossfade_ticks > MAX_FADE_TICKS {
            return Err(RepeatGridError::InvalidFadeDuration {
                fade_ticks: crossfade_ticks,
                limit: MAX_FADE_TICKS,
            });
        }
    }
    if let TailTruncatePolicy::TruncateWithFadeOut { fade_ticks } = req.tail_policy {
        if fade_ticks > MAX_FADE_TICKS {
            return Err(RepeatGridError::InvalidFadeDuration {
                fade_ticks,
                limit: MAX_FADE_TICKS,
            });
        }
    }

    let mut seen = BTreeSet::new();
    let mut selected = Vec::with_capacity(req.source_clip_ids.len());
    for clip_id in &req.source_clip_ids {
        if !seen.insert(*clip_id) {
            return Err(RepeatGridError::DuplicateClipId(*clip_id));
        }
        let clip = state
            .clips
            .get(clip_id)
            .ok_or(RepeatGridError::ClipNotFound(*clip_id))?;
        if clip.track_id != state.track_id {
            return Err(RepeatGridError::CrossTrackMismatch {
                expected: state.track_id,
                actual: clip.track_id,
            });
        }
        clip.duration_ticks()?;
        selected.push(clip.clone());
    }
    selected.sort_by_key(|c| (c.start_tick, c.id));
    Ok(selected)
}

fn compute_step_ticks(
    selected: &[TimelineClip],
    req: &RepeatPlanRequest,
) -> Result<u64, RepeatGridError> {
    let min_start = selected
        .first()
        .ok_or(RepeatGridError::EmptySelection)?
        .start_tick;
    let max_end = selected
        .iter()
        .map(|c| c.end_tick)
        .max()
        .ok_or(RepeatGridError::EmptySelection)?;
    let span = max_end
        .checked_sub(min_start)
        .ok_or(RepeatGridError::TickUnderflow)?;
    if span == 0 {
        return Err(RepeatGridError::InvalidStride);
    }

    match req.step_mode {
        RepeatStepMode::Contiguous => Ok(span),
        RepeatStepMode::GridAligned => {
            let div = req.grid.division_ticks(req.ppq, req.time_signature)?;
            if div == 0 {
                Ok(span)
            } else {
                ceil_multiple(span, div)
            }
        }
        RepeatStepMode::FixedStride { stride_ticks } => {
            if stride_ticks == 0 {
                return Err(RepeatGridError::InvalidStride);
            }
            Ok(stride_ticks)
        }
        RepeatStepMode::BarStride { bars } => {
            if bars == 0 {
                return Err(RepeatGridError::InvalidStride);
            }
            let per_bar = req.time_signature.ticks_per_bar(req.ppq)?;
            per_bar
                .checked_mul(u64::from(bars))
                .ok_or(RepeatGridError::TickOverflow)
        }
    }
}

fn apply_tail_policy(
    start_tick: u64,
    mut end_tick: u64,
    nominal_content_ticks: u64,
    current_fade_out: u64,
    next_instance_start: Option<u64>,
    policy: TailTruncatePolicy,
    ppq: u64,
    sig: TimeSignature,
) -> Result<(u64, u64, u64), RepeatGridError> {
    let original_end = end_tick;
    let mut fade_out = current_fade_out;

    match policy {
        TailTruncatePolicy::PreserveFullTail => {}
        TailTruncatePolicy::TruncateToNextStart => {
            if let Some(next_start) = next_instance_start {
                if next_start > start_tick && end_tick > next_start {
                    end_tick = next_start;
                }
            }
        }
        TailTruncatePolicy::TruncateToBarBoundary => {
            let bar_ticks = sig.ticks_per_bar(ppq)?;
            let bar_index = start_tick / bar_ticks;
            let bar_end = bar_index
                .checked_add(1)
                .and_then(|idx| idx.checked_mul(bar_ticks))
                .ok_or(RepeatGridError::TickOverflow)?;
            if bar_end > start_tick && end_tick > bar_end {
                end_tick = bar_end;
            }
        }
        TailTruncatePolicy::TruncateWithFadeOut { fade_ticks } => {
            if let Some(next_start) = next_instance_start {
                if next_start > start_tick && end_tick > next_start {
                    end_tick = next_start;
                }
            }
            let new_len = end_tick.saturating_sub(start_tick);
            fade_out = fade_ticks.min(new_len / 2);
        }
        TailTruncatePolicy::FixedTailLimit { max_tail_ticks } => {
            let max_len = nominal_content_ticks
                .checked_add(max_tail_ticks)
                .ok_or(RepeatGridError::TickOverflow)?;
            let capped_end = start_tick
                .checked_add(max_len)
                .ok_or(RepeatGridError::TickOverflow)?;
            if capped_end > start_tick && end_tick > capped_end {
                end_tick = capped_end;
            }
        }
    }

    let new_len = end_tick.saturating_sub(start_tick);
    if fade_out > new_len {
        fade_out = new_len;
    }
    let truncated = original_end.saturating_sub(end_tick);
    Ok((end_tick, truncated, fade_out))
}

fn resolve_overlap_for_clip(
    state: &mut TrackLaneState,
    new_clip: &mut TimelineClip,
    policy: OverlapPolicy,
    report: &mut RepeatPlanReport,
) -> Result<bool, RepeatGridError> {
    let overlapping_ids: Vec<ClipId> = state
        .clips
        .values()
        .filter(|existing| existing.overlaps(new_clip.start_tick, new_clip.end_tick))
        .map(|existing| existing.id)
        .collect();

    if overlapping_ids.is_empty() {
        return Ok(true);
    }

    match policy {
        OverlapPolicy::AllowOverlap => Ok(true),
        OverlapPolicy::RejectOverlap => {
            let first_id = overlapping_ids[0];
            Err(RepeatGridError::OverlapRejected {
                existing_clip_id: first_id,
                start_tick: new_clip.start_tick,
                end_tick: new_clip.end_tick,
            })
        }
        OverlapPolicy::OverwriteExisting => {
            for existing_id in overlapping_ids {
                let existing = match state.clips.get(&existing_id) {
                    Some(c) => c.clone(),
                    None => continue,
                };
                if existing.locked {
                    return Err(RepeatGridError::ClipLocked(existing_id));
                }
                report.total_overlap_resolved += 1;
                if existing.start_tick >= new_clip.start_tick
                    && existing.end_tick <= new_clip.end_tick
                {
                    state.clips.remove(&existing_id);
                    report.removed_clips.push(RemovedClipRecord {
                        clip_id: existing_id,
                        start_tick: existing.start_tick,
                        end_tick: existing.end_tick,
                    });
                } else if existing.start_tick < new_clip.start_tick
                    && existing.end_tick > new_clip.end_tick
                {
                    let right_id = state.allocate_clip_id()?;
                    let cut_offset = new_clip.end_tick - existing.start_tick;
                    let right_clip = TimelineClip {
                        id: right_id,
                        track_id: existing.track_id,
                        asset_id: existing.asset_id,
                        start_tick: new_clip.end_tick,
                        end_tick: existing.end_tick,
                        source_offset_ticks: existing
                            .source_offset_ticks
                            .saturating_add(cut_offset),
                        nominal_content_ticks: existing.nominal_content_ticks,
                        fade_in_ticks: 0,
                        fade_out_ticks: existing.fade_out_ticks,
                        locked: existing.locked,
                        muted: existing.muted,
                        gain_milli_db: existing.gain_milli_db,
                    };
                    if let Some(left) = state.clips.get_mut(&existing_id) {
                        let before_end = left.end_tick;
                        left.end_tick = new_clip.start_tick;
                        let new_len = left.end_tick - left.start_tick;
                        left.fade_out_ticks = left.fade_out_ticks.min(new_len);
                        report.trimmed_clips.push(TrimmedClipRecord {
                            clip_id: existing_id,
                            before_start_tick: left.start_tick,
                            before_end_tick: before_end,
                            after_start_tick: left.start_tick,
                            after_end_tick: left.end_tick,
                        });
                    }
                    state.insert_clip(right_clip)?;
                } else if existing.start_tick < new_clip.start_tick {
                    if let Some(left) = state.clips.get_mut(&existing_id) {
                        let before_end = left.end_tick;
                        left.end_tick = new_clip.start_tick;
                        let new_len = left.end_tick - left.start_tick;
                        left.fade_out_ticks = left.fade_out_ticks.min(new_len);
                        report.trimmed_clips.push(TrimmedClipRecord {
                            clip_id: existing_id,
                            before_start_tick: left.start_tick,
                            before_end_tick: before_end,
                            after_start_tick: left.start_tick,
                            after_end_tick: left.end_tick,
                        });
                    }
                } else if let Some(right) = state.clips.get_mut(&existing_id) {
                    let before_start = right.start_tick;
                    let delta = new_clip.end_tick - before_start;
                    right.start_tick = new_clip.end_tick;
                    right.source_offset_ticks = right.source_offset_ticks.saturating_add(delta);
                    let new_len = right.end_tick - right.start_tick;
                    right.fade_in_ticks = right.fade_in_ticks.min(new_len);
                    report.trimmed_clips.push(TrimmedClipRecord {
                        clip_id: existing_id,
                        before_start_tick: before_start,
                        before_end_tick: right.end_tick,
                        after_start_tick: right.start_tick,
                        after_end_tick: right.end_tick,
                    });
                }
            }
            Ok(true)
        }
        OverlapPolicy::TrimIncomingTail => {
            let mut earliest_collision: Option<u64> = None;
            for existing_id in overlapping_ids {
                if let Some(existing) = state.clips.get(&existing_id) {
                    if existing.start_tick <= new_clip.start_tick {
                        return Ok(false);
                    }
                    earliest_collision = Some(match earliest_collision {
                        Some(prev) => prev.min(existing.start_tick),
                        None => existing.start_tick,
                    });
                }
            }
            if let Some(cut_at) = earliest_collision {
                new_clip.end_tick = cut_at;
                let new_len = new_clip.end_tick.saturating_sub(new_clip.start_tick);
                new_clip.fade_out_ticks = new_clip.fade_out_ticks.min(new_len);
                report.total_overlap_resolved += 1;
            }
            Ok(new_clip.end_tick > new_clip.start_tick)
        }
        OverlapPolicy::TrimOutgoingTail => {
            for existing_id in overlapping_ids {
                let existing = match state.clips.get(&existing_id) {
                    Some(c) => c.clone(),
                    None => continue,
                };
                if existing.locked {
                    return Err(RepeatGridError::ClipLocked(existing_id));
                }
                if existing.start_tick < new_clip.start_tick {
                    if let Some(left) = state.clips.get_mut(&existing_id) {
                        let before_end = left.end_tick;
                        left.end_tick = new_clip.start_tick;
                        let new_len = left.end_tick - left.start_tick;
                        left.fade_out_ticks = left.fade_out_ticks.min(new_len);
                        report.trimmed_clips.push(TrimmedClipRecord {
                            clip_id: existing_id,
                            before_start_tick: left.start_tick,
                            before_end_tick: before_end,
                            after_start_tick: left.start_tick,
                            after_end_tick: left.end_tick,
                        });
                        report.total_overlap_resolved += 1;
                    }
                }
            }
            Ok(true)
        }
        OverlapPolicy::AutoCrossfade { crossfade_ticks } => {
            for existing_id in overlapping_ids {
                let existing = match state.clips.get(&existing_id) {
                    Some(c) => c.clone(),
                    None => continue,
                };
                let left_len = existing.end_tick.saturating_sub(existing.start_tick);
                let right_len = new_clip.end_tick.saturating_sub(new_clip.start_tick);
                let overlap_start = existing.start_tick.max(new_clip.start_tick);
                let overlap_end = existing.end_tick.min(new_clip.end_tick);
                let overlap_len = overlap_end.saturating_sub(overlap_start);
                let clamped = crossfade_ticks
                    .min(overlap_len)
                    .min(left_len / 2)
                    .min(right_len / 2);
                if clamped > 0 {
                    let seam_end = overlap_start.saturating_add(clamped);
                    let seam = CrossfadeSeam {
                        left_clip_id: existing_id,
                        right_clip_id: new_clip.id,
                        start_tick: overlap_start,
                        end_tick: seam_end,
                        duration_ticks: clamped,
                    };
                    state.seams.push(seam);
                    report.seams.push(seam);
                    report.total_overlap_resolved += 1;
                }
            }
            Ok(true)
        }
    }
}

pub fn preview_batch_repeat(
    state: &TrackLaneState,
    req: &RepeatPlanRequest,
) -> Result<RepeatPlanReport, RepeatGridError> {
    let mut cloned = state.clone();
    let (_, report) = apply_batch_repeat_with_undo(&mut cloned, req)?;
    Ok(report)
}

pub fn apply_batch_repeat(
    state: &mut TrackLaneState,
    req: &RepeatPlanRequest,
) -> Result<RepeatPlanReport, RepeatGridError> {
    let (_, report) = apply_batch_repeat_with_undo(state, req)?;
    Ok(report)
}

pub fn apply_batch_repeat_with_undo(
    state: &mut TrackLaneState,
    req: &RepeatPlanRequest,
) -> Result<(RepeatUndoSnapshot, RepeatPlanReport), RepeatGridError> {
    let snapshot = RepeatUndoSnapshot {
        previous_state: state.clone(),
    };
    let selected = validate_request(state, req)?;
    let step_ticks = compute_step_ticks(&selected, req)?;
    let base_start = selected[0].start_tick;

    let mut report = RepeatPlanReport {
        created_clips: Vec::new(),
        removed_clips: Vec::new(),
        trimmed_clips: Vec::new(),
        seams: Vec::new(),
        total_truncated_tail_ticks: 0,
        total_overlap_resolved: 0,
    };

    for instance_idx in 1..=req.repeat_count {
        let delta = step_ticks
            .checked_mul(instance_idx as u64)
            .ok_or(RepeatGridError::TickOverflow)?;
        let raw_anchor = base_start
            .checked_add(delta)
            .ok_or(RepeatGridError::TickOverflow)?;
        let aligned_anchor = align_tick(
            raw_anchor,
            base_start,
            req.grid,
            req.snap_mode,
            req.ppq,
            req.time_signature,
        )?;
        let next_instance_start = if instance_idx < req.repeat_count {
            let next_delta = step_ticks
                .checked_mul((instance_idx + 1) as u64)
                .ok_or(RepeatGridError::TickOverflow)?;
            let next_raw = base_start
                .checked_add(next_delta)
                .ok_or(RepeatGridError::TickOverflow)?;
            Some(align_tick(
                next_raw,
                base_start,
                req.grid,
                req.snap_mode,
                req.ppq,
                req.time_signature,
            )?)
        } else {
            None
        };

        for src in &selected {
            let relative_offset = src
                .start_tick
                .checked_sub(base_start)
                .ok_or(RepeatGridError::TickUnderflow)?;
            let start_tick = aligned_anchor
                .checked_add(relative_offset)
                .ok_or(RepeatGridError::TickOverflow)?;
            let duration = src.duration_ticks()?;
            let raw_end = start_tick
                .checked_add(duration)
                .ok_or(RepeatGridError::TickOverflow)?;
            let instance_clip_next_start =
                next_instance_start.and_then(|anchor| anchor.checked_add(relative_offset));
            let (end_tick, truncated_tail_ticks, fade_out_ticks) = apply_tail_policy(
                start_tick,
                raw_end,
                src.nominal_content_ticks,
                src.fade_out_ticks,
                instance_clip_next_start,
                req.tail_policy,
                req.ppq,
                req.time_signature,
            )?;

            let new_clip_id = state.allocate_clip_id()?;
            let mut candidate = TimelineClip {
                id: new_clip_id,
                track_id: src.track_id,
                asset_id: src.asset_id,
                start_tick,
                end_tick,
                source_offset_ticks: src.source_offset_ticks,
                nominal_content_ticks: src.nominal_content_ticks,
                fade_in_ticks: src.fade_in_ticks.min(end_tick.saturating_sub(start_tick)),
                fade_out_ticks,
                locked: false,
                muted: src.muted,
                gain_milli_db: src.gain_milli_db,
            };

            let should_insert =
                resolve_overlap_for_clip(state, &mut candidate, req.overlap_policy, &mut report)?;
            if !should_insert {
                continue;
            }
            if state.clips.len() >= MAX_CLIPS_PER_TRACK {
                return Err(RepeatGridError::TrackClipLimitExceeded {
                    limit: MAX_CLIPS_PER_TRACK,
                });
            }
            let final_end = candidate.end_tick;
            let final_fade_out = candidate.fade_out_ticks;
            let final_start = candidate.start_tick;
            state.clips.insert(candidate.id, candidate);
            report.total_truncated_tail_ticks = report
                .total_truncated_tail_ticks
                .saturating_add(truncated_tail_ticks);
            report.created_clips.push(RepeatPreviewItem {
                instance_index: instance_idx,
                source_clip_id: src.id,
                new_clip_id,
                start_tick: final_start,
                end_tick: final_end,
                truncated_tail_ticks,
                fade_out_ticks: final_fade_out,
            });
        }
    }

    Ok((snapshot, report))
}

pub fn undo_repeat(state: &mut TrackLaneState, snapshot: RepeatUndoSnapshot) {
    *state = snapshot.previous_state;
}

#[cfg(test)]
mod tests;
