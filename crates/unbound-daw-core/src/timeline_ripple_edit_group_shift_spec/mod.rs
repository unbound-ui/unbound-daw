use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;
const FNV_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV_PRIME: u64 = 1_099_511_628_211;
const MAX_TIME_SIG_VALUE: u8 = 32;

#[derive(Clone, Debug, PartialEq)]
pub enum RippleGroupShiftError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    EmptyTimeline,
    InvalidMaxShiftFrames {
        frames: u64,
    },
    InvalidGroupId,
    DuplicateGroupId {
        group_id: u32,
    },
    EmptyGroupName {
        group_id: u32,
    },
    EmptyGroupMembers {
        group_id: u32,
    },
    DuplicateClipId {
        clip_id: u64,
    },
    ZeroLengthClip {
        clip_id: u64,
    },
    ClipOutOfBounds {
        clip_id: u64,
        end_frame: u64,
        timeline_end: u64,
    },
    InvalidFadeBudget {
        clip_id: u64,
        fade_in: u64,
        fade_out: u64,
        len_frames: u64,
    },
    DuplicateAutomationId {
        point_id: u64,
    },
    InvalidAutomationValue {
        point_id: u64,
    },
    DuplicateMarkerId {
        marker_id: u64,
    },
    DuplicateTempoId {
        event_id: u64,
    },
    InvalidBpm {
        event_id: u64,
        bpm: f64,
    },
    DuplicateTimeSigId {
        event_id: u64,
    },
    InvalidTimeSignature {
        event_id: u64,
        numerator: u8,
        denominator: u8,
    },
    AnchorOutOfBounds {
        anchor_frame: u64,
        timeline_end: u64,
    },
    CutRangeOutOfBounds {
        cut_start: u64,
        cut_len: u64,
        timeline_end: u64,
    },
    ZeroShiftDelta,
    ShiftExceedsLimit {
        requested: u64,
        limit: u64,
    },
    ShiftUnderflow {
        item_label: &'static str,
        item_id: u64,
        frame: u64,
        delta: u64,
    },
    ShiftOverflow {
        item_label: &'static str,
        item_id: u64,
        frame: u64,
        delta: u64,
    },
    TimelineBoundaryExceeded {
        item_label: &'static str,
        item_id: u64,
        new_end: u64,
        timeline_end: u64,
    },
    LockedGroupConflict {
        group_id: u32,
        lock_mode: GroupLockMode,
    },
    ClipCollision {
        track_id: u32,
        earlier_clip_id: u64,
        later_clip_id: u64,
        overlap_frames: u64,
    },
    RelativeOffsetBroken {
        group_id: u32,
        clip_a: u64,
        clip_b: u64,
    },
    MissingSourceTrack {
        track_id: u32,
    },
    EmptyPlanDelta,
    StateMismatch {
        reason: &'static str,
    },
}

impl RippleGroupShiftError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                format!("采样率无效：{} Hz，允许范围为 8000 至 384000 Hz", rate_hz)
            }
            Self::EmptyTimeline => "时间线总长度必须大于 0 帧".to_string(),
            Self::InvalidMaxShiftFrames { frames } => {
                format!("最大偏移帧数上限无效：{} 帧，必须大于 0", frames)
            }
            Self::InvalidGroupId => "编组编号无效，必须大于 0".to_string(),
            Self::DuplicateGroupId { group_id } => {
                format!("存在重复的编组编号：{}", group_id)
            }
            Self::EmptyGroupName { group_id } => {
                format!("编组 {} 的名称不能为空", group_id)
            }
            Self::EmptyGroupMembers { group_id } => {
                format!("编组 {} 未包含任何成员轨道", group_id)
            }
            Self::DuplicateClipId { clip_id } => {
                format!("存在重复的片段编号：{}", clip_id)
            }
            Self::ZeroLengthClip { clip_id } => {
                format!("片段 {} 的长度必须大于 0 帧", clip_id)
            }
            Self::ClipOutOfBounds {
                clip_id,
                end_frame,
                timeline_end,
            } => format!(
                "片段 {} 结束位置 {} 超出时间线终点 {}",
                clip_id, end_frame, timeline_end
            ),
            Self::InvalidFadeBudget {
                clip_id,
                fade_in,
                fade_out,
                len_frames,
            } => format!(
                "片段 {} 的淡入淡出总长 {} + {} 超出片段长度 {}",
                clip_id, fade_in, fade_out, len_frames
            ),
            Self::DuplicateAutomationId { point_id } => {
                format!("存在重复的自动化点编号：{}", point_id)
            }
            Self::InvalidAutomationValue { point_id } => {
                format!("自动化点 {} 的数值必须为有限实数", point_id)
            }
            Self::DuplicateMarkerId { marker_id } => {
                format!("存在重复的时间线标记编号：{}", marker_id)
            }
            Self::DuplicateTempoId { event_id } => {
                format!("存在重复的速度事件编号：{}", event_id)
            }
            Self::InvalidBpm { event_id, bpm } => {
                format!(
                    "速度事件 {} 的速度值 {:.3} 无效，允许范围为 20.0 至 999.0 BPM",
                    event_id, bpm
                )
            }
            Self::DuplicateTimeSigId { event_id } => {
                format!("存在重复的拍号事件编号：{}", event_id)
            }
            Self::InvalidTimeSignature {
                event_id,
                numerator,
                denominator,
            } => format!(
                "拍号事件 {} 的拍号 {}/{} 无效，分子须在 1..=32 且分母须为 1..=32 的 2 的幂",
                event_id, numerator, denominator
            ),
            Self::AnchorOutOfBounds {
                anchor_frame,
                timeline_end,
            } => format!(
                "波纹锚点帧位置 {} 超出时间线终点 {}",
                anchor_frame, timeline_end
            ),
            Self::CutRangeOutOfBounds {
                cut_start,
                cut_len,
                timeline_end,
            } => format!(
                "删除区间 [{}, +{}) 超出时间线终点 {}",
                cut_start, cut_len, timeline_end
            ),
            Self::ZeroShiftDelta => "波纹偏移帧数不能为 0".to_string(),
            Self::ShiftExceedsLimit { requested, limit } => {
                format!("请求偏移 {} 帧超出上限 {} 帧", requested, limit)
            }
            Self::ShiftUnderflow {
                item_label,
                item_id,
                frame,
                delta,
            } => format!(
                "{} {} 位于 {} 帧，向前偏移 {} 帧将发生负值下溢",
                item_label, item_id, frame, delta
            ),
            Self::ShiftOverflow {
                item_label,
                item_id,
                frame,
                delta,
            } => format!(
                "{} {} 位于 {} 帧，偏移 {} 帧将发生整数溢出",
                item_label, item_id, frame, delta
            ),
            Self::TimelineBoundaryExceeded {
                item_label,
                item_id,
                new_end,
                timeline_end,
            } => format!(
                "{} {} 偏移后结束于 {} 帧，超出时间线终点 {} 帧",
                item_label, item_id, new_end, timeline_end
            ),
            Self::LockedGroupConflict {
                group_id,
                lock_mode,
            } => format!(
                "编组 {} 当前处于「{}」状态，禁止执行波纹偏移",
                group_id,
                lock_mode.label_zh()
            ),
            Self::ClipCollision {
                track_id,
                earlier_clip_id,
                later_clip_id,
                overlap_frames,
            } => format!(
                "轨道 {} 上片段 {} 与片段 {} 在偏移后发生 {} 帧重叠冲突",
                track_id, earlier_clip_id, later_clip_id, overlap_frames
            ),
            Self::RelativeOffsetBroken {
                group_id,
                clip_a,
                clip_b,
            } => format!(
                "编组 {} 内片段 {} 与片段 {} 的相对偏移未被保持",
                group_id, clip_a, clip_b
            ),
            Self::MissingSourceTrack { track_id } => {
                format!("请求指定的源轨道 {} 不存在于当前快照中", track_id)
            }
            Self::EmptyPlanDelta => "波纹偏移计划的位移为 0，无法生成逆向请求".to_string(),
            Self::StateMismatch { reason } => format!("状态与偏移计划不一致：{}", reason),
        }
    }
}

impl fmt::Display for RippleGroupShiftError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for RippleGroupShiftError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RippleScope {
    Off,
    SingleTrack,
    GroupLinked,
    AllTracks,
}

impl RippleScope {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::SingleTrack => "单轨波纹",
            Self::GroupLinked => "编组联动",
            Self::AllTracks => "全轨联动",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShiftDirection {
    InsertDelay,
    DeleteCloseGap,
}

impl ShiftDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InsertDelay => "后移插入",
            Self::DeleteCloseGap => "前移闭合",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BoundaryPolicy {
    StrictReject,
    ClampToZero,
    TruncateTail,
}

impl BoundaryPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StrictReject => "严格拒绝",
            Self::ClampToZero => "钳位至零点",
            Self::TruncateTail => "截断超出部分",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GroupLockMode {
    Unlocked,
    EditLocked,
    PositionLocked,
    FullLocked,
}

impl GroupLockMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::EditLocked => "编辑锁定",
            Self::PositionLocked => "位置锁定",
            Self::FullLocked => "完全锁定",
        }
    }

    pub fn blocks_position_shift(self) -> bool {
        matches!(self, Self::PositionLocked | Self::FullLocked)
    }

    pub fn blocks_trim_edit(self) -> bool {
        matches!(self, Self::EditLocked | Self::FullLocked)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnchorSyncKind {
    ClipRegion,
    AutomationPoint,
    TimelineMarker,
    TempoEvent,
    TimeSignatureEvent,
}

impl AnchorSyncKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClipRegion => "片段区间",
            Self::AutomationPoint => "自动化点",
            Self::TimelineMarker => "时间线标记",
            Self::TempoEvent => "速度事件",
            Self::TimeSignatureEvent => "拍号事件",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CollisionPolicy {
    RejectOverlap,
    TrimEarlier,
    TrimLater,
    AllowLayering,
}

impl CollisionPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RejectOverlap => "拒绝重叠",
            Self::TrimEarlier => "裁剪前项",
            Self::TrimLater => "裁剪后项",
            Self::AllowLayering => "允许叠放",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShiftOutcomeStatus {
    Shifted,
    Trimmed,
    SkippedLocked,
    SkippedOutsideScope,
    RemovedInGap,
    ClampedAtZero,
}

impl ShiftOutcomeStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Shifted => "已偏移",
            Self::Trimmed => "已裁剪",
            Self::SkippedLocked => "锁定跳过",
            Self::SkippedOutsideScope => "范围外跳过",
            Self::RemovedInGap => "落入删除区间移除",
            Self::ClampedAtZero => "零点钳位",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RippleShiftConfig {
    pub sample_rate_hz: u32,
    pub timeline_end_frame: u64,
    pub scope: RippleScope,
    pub boundary_policy: BoundaryPolicy,
    pub collision_policy: CollisionPolicy,
    pub sync_automation: bool,
    pub sync_markers: bool,
    pub sync_tempo_map: bool,
    pub sync_time_signatures: bool,
    pub preserve_relative_group_offsets: bool,
    pub crossfade_protect_frames: u64,
    pub max_shift_frames: u64,
}

impl Default for RippleShiftConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            timeline_end_frame: 48_000 * 60 * 10,
            scope: RippleScope::GroupLinked,
            boundary_policy: BoundaryPolicy::StrictReject,
            collision_policy: CollisionPolicy::RejectOverlap,
            sync_automation: true,
            sync_markers: true,
            sync_tempo_map: false,
            sync_time_signatures: false,
            preserve_relative_group_offsets: true,
            crossfade_protect_frames: 64,
            max_shift_frames: 48_000 * 60 * 5,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditGroup {
    pub group_id: u32,
    pub name: String,
    pub lock_mode: GroupLockMode,
    pub follow_ripple: bool,
    pub member_track_ids: BTreeSet<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineClip {
    pub clip_id: u64,
    pub track_id: u32,
    pub start_frame: u64,
    pub len_frames: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub locked: bool,
    pub priority: u32,
}

impl TimelineClip {
    pub fn end_frame(&self) -> Option<u64> {
        self.start_frame.checked_add(self.len_frames)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AutomationAnchor {
    pub point_id: u64,
    pub track_id: u32,
    pub frame: u64,
    pub value: f64,
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineMarker {
    pub marker_id: u64,
    pub frame: u64,
    pub label: String,
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoAnchor {
    pub event_id: u64,
    pub frame: u64,
    pub bpm: f64,
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeSigAnchor {
    pub event_id: u64,
    pub frame: u64,
    pub numerator: u8,
    pub denominator: u8,
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RippleShiftRequest {
    pub anchor_frame: u64,
    pub delta_frames: u64,
    pub direction: ShiftDirection,
    pub source_track_id: u32,
    pub cut_start_frame: Option<u64>,
    pub cut_len_frames: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RippleShiftSnapshot {
    pub track_ids: BTreeSet<u32>,
    pub groups: BTreeMap<u32, EditGroup>,
    pub clips: Vec<TimelineClip>,
    pub automation_points: Vec<AutomationAnchor>,
    pub markers: Vec<TimelineMarker>,
    pub tempo_events: Vec<TempoAnchor>,
    pub time_signatures: Vec<TimeSigAnchor>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipShiftRecord {
    pub clip_id: u64,
    pub track_id: u32,
    pub old_start_frame: u64,
    pub new_start_frame: u64,
    pub old_len_frames: u64,
    pub new_len_frames: u64,
    pub applied_delta: i128,
    pub status: ShiftOutcomeStatus,
    pub adjusted_fade_in: u64,
    pub adjusted_fade_out: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnchorShiftRecord {
    pub kind: AnchorSyncKind,
    pub item_id: u64,
    pub owner_track_id: Option<u32>,
    pub old_frame: u64,
    pub new_frame: u64,
    pub applied_delta: i128,
    pub status: ShiftOutcomeStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelativeOffsetCheck {
    pub group_id: u32,
    pub clip_a: u64,
    pub clip_b: u64,
    pub before_offset: i128,
    pub after_offset: i128,
    pub preserved: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupShiftSummary {
    pub group_id: u32,
    pub affected_tracks: usize,
    pub shifted_clips: usize,
    pub skipped_locked_clips: usize,
    pub removed_clips: usize,
    pub min_applied_delta: i128,
    pub max_applied_delta: i128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RippleShiftPlan {
    pub request: RippleShiftRequest,
    pub resolved_tracks: BTreeSet<u32>,
    pub clip_records: Vec<ClipShiftRecord>,
    pub anchor_records: Vec<AnchorShiftRecord>,
    pub group_summaries: BTreeMap<u32, GroupShiftSummary>,
    pub offset_checks: Vec<RelativeOffsetCheck>,
    pub shifted_clip_count: usize,
    pub shifted_anchor_count: usize,
    pub removed_count: usize,
    pub skipped_locked_count: usize,
    pub trimmed_count: usize,
    pub clamped_count: usize,
    pub digest_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppliedTimelineState {
    pub clips: Vec<TimelineClip>,
    pub automation_points: Vec<AutomationAnchor>,
    pub markers: Vec<TimelineMarker>,
    pub tempo_events: Vec<TempoAnchor>,
    pub time_signatures: Vec<TimeSigAnchor>,
    pub digest_fnv1a64: u64,
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.state ^= u64::from(b);
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_i128(&mut self, v: i128) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_f64(&mut self, v: f64) {
        let normalized = if v == 0.0 { 0.0 } else { v };
        self.write_bytes(&normalized.to_bits().to_le_bytes());
    }

    fn finish(self) -> u64 {
        self.state
    }
}

pub fn validate_config(config: &RippleShiftConfig) -> Result<(), RippleGroupShiftError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&config.sample_rate_hz) {
        return Err(RippleGroupShiftError::InvalidSampleRate {
            rate_hz: config.sample_rate_hz,
        });
    }
    if config.timeline_end_frame == 0 {
        return Err(RippleGroupShiftError::EmptyTimeline);
    }
    if config.max_shift_frames == 0 {
        return Err(RippleGroupShiftError::InvalidMaxShiftFrames {
            frames: config.max_shift_frames,
        });
    }
    Ok(())
}

pub fn validate_snapshot(
    config: &RippleShiftConfig,
    snapshot: &RippleShiftSnapshot,
) -> Result<(), RippleGroupShiftError> {
    validate_config(config)?;

    for (&group_id, group) in &snapshot.groups {
        if group_id == 0 || group.group_id == 0 || group_id != group.group_id {
            return Err(RippleGroupShiftError::InvalidGroupId);
        }
        if group.name.trim().is_empty() {
            return Err(RippleGroupShiftError::EmptyGroupName { group_id });
        }
        if group.member_track_ids.is_empty() {
            return Err(RippleGroupShiftError::EmptyGroupMembers { group_id });
        }
    }

    let mut seen_clips = BTreeSet::new();
    for clip in &snapshot.clips {
        if !seen_clips.insert(clip.clip_id) {
            return Err(RippleGroupShiftError::DuplicateClipId {
                clip_id: clip.clip_id,
            });
        }
        if clip.len_frames == 0 {
            return Err(RippleGroupShiftError::ZeroLengthClip {
                clip_id: clip.clip_id,
            });
        }
        let end_frame = clip
            .end_frame()
            .ok_or(RippleGroupShiftError::ShiftOverflow {
                item_label: AnchorSyncKind::ClipRegion.label_zh(),
                item_id: clip.clip_id,
                frame: clip.start_frame,
                delta: clip.len_frames,
            })?;
        if end_frame > config.timeline_end_frame {
            return Err(RippleGroupShiftError::ClipOutOfBounds {
                clip_id: clip.clip_id,
                end_frame,
                timeline_end: config.timeline_end_frame,
            });
        }
        let fade_sum = clip.fade_in_frames.saturating_add(clip.fade_out_frames);
        if fade_sum > clip.len_frames {
            return Err(RippleGroupShiftError::InvalidFadeBudget {
                clip_id: clip.clip_id,
                fade_in: clip.fade_in_frames,
                fade_out: clip.fade_out_frames,
                len_frames: clip.len_frames,
            });
        }
    }

    let mut seen_auto = BTreeSet::new();
    for pt in &snapshot.automation_points {
        if !seen_auto.insert(pt.point_id) {
            return Err(RippleGroupShiftError::DuplicateAutomationId {
                point_id: pt.point_id,
            });
        }
        if !pt.value.is_finite() {
            return Err(RippleGroupShiftError::InvalidAutomationValue {
                point_id: pt.point_id,
            });
        }
    }

    let mut seen_markers = BTreeSet::new();
    for marker in &snapshot.markers {
        if !seen_markers.insert(marker.marker_id) {
            return Err(RippleGroupShiftError::DuplicateMarkerId {
                marker_id: marker.marker_id,
            });
        }
    }

    let mut seen_tempo = BTreeSet::new();
    for ev in &snapshot.tempo_events {
        if !seen_tempo.insert(ev.event_id) {
            return Err(RippleGroupShiftError::DuplicateTempoId {
                event_id: ev.event_id,
            });
        }
        if !ev.bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&ev.bpm) {
            return Err(RippleGroupShiftError::InvalidBpm {
                event_id: ev.event_id,
                bpm: ev.bpm,
            });
        }
    }

    let mut seen_ts = BTreeSet::new();
    for ev in &snapshot.time_signatures {
        if !seen_ts.insert(ev.event_id) {
            return Err(RippleGroupShiftError::DuplicateTimeSigId {
                event_id: ev.event_id,
            });
        }
        if ev.numerator == 0
            || ev.numerator > MAX_TIME_SIG_VALUE
            || ev.denominator == 0
            || ev.denominator > MAX_TIME_SIG_VALUE
            || !ev.denominator.is_power_of_two()
        {
            return Err(RippleGroupShiftError::InvalidTimeSignature {
                event_id: ev.event_id,
                numerator: ev.numerator,
                denominator: ev.denominator,
            });
        }
    }

    Ok(())
}

pub fn resolve_affected_tracks(
    config: &RippleShiftConfig,
    snapshot: &RippleShiftSnapshot,
    request: &RippleShiftRequest,
) -> Result<BTreeSet<u32>, RippleGroupShiftError> {
    if !snapshot.track_ids.is_empty() && !snapshot.track_ids.contains(&request.source_track_id) {
        return Err(RippleGroupShiftError::MissingSourceTrack {
            track_id: request.source_track_id,
        });
    }

    let mut tracks = BTreeSet::new();
    match config.scope {
        RippleScope::Off => {}
        RippleScope::SingleTrack => {
            tracks.insert(request.source_track_id);
        }
        RippleScope::GroupLinked => {
            tracks.insert(request.source_track_id);
            let mut queue = vec![request.source_track_id];
            let mut visited_groups = BTreeSet::new();
            while let Some(current_track) = queue.pop() {
                for (&group_id, group) in &snapshot.groups {
                    if !group.member_track_ids.contains(&current_track) {
                        continue;
                    }
                    if group.lock_mode.blocks_position_shift() {
                        return Err(RippleGroupShiftError::LockedGroupConflict {
                            group_id,
                            lock_mode: group.lock_mode,
                        });
                    }
                    if !group.follow_ripple || !visited_groups.insert(group_id) {
                        continue;
                    }
                    for &member_track in &group.member_track_ids {
                        if tracks.insert(member_track) {
                            queue.push(member_track);
                        }
                    }
                }
            }
        }
        RippleScope::AllTracks => {
            for &track_id in &snapshot.track_ids {
                tracks.insert(track_id);
            }
            for clip in &snapshot.clips {
                tracks.insert(clip.track_id);
            }
            for pt in &snapshot.automation_points {
                tracks.insert(pt.track_id);
            }
            tracks.insert(request.source_track_id);
            for (&group_id, group) in &snapshot.groups {
                if group.lock_mode.blocks_position_shift() {
                    return Err(RippleGroupShiftError::LockedGroupConflict {
                        group_id,
                        lock_mode: group.lock_mode,
                    });
                }
            }
        }
    }
    Ok(tracks)
}

fn validate_request(
    config: &RippleShiftConfig,
    request: &RippleShiftRequest,
) -> Result<(), RippleGroupShiftError> {
    if request.delta_frames == 0 {
        return Err(RippleGroupShiftError::ZeroShiftDelta);
    }
    if request.delta_frames > config.max_shift_frames {
        return Err(RippleGroupShiftError::ShiftExceedsLimit {
            requested: request.delta_frames,
            limit: config.max_shift_frames,
        });
    }
    if request.anchor_frame > config.timeline_end_frame {
        return Err(RippleGroupShiftError::AnchorOutOfBounds {
            anchor_frame: request.anchor_frame,
            timeline_end: config.timeline_end_frame,
        });
    }
    if let Some(cut_start) = request.cut_start_frame {
        let cut_end = cut_start.checked_add(request.cut_len_frames).ok_or(
            RippleGroupShiftError::CutRangeOutOfBounds {
                cut_start,
                cut_len: request.cut_len_frames,
                timeline_end: config.timeline_end_frame,
            },
        )?;
        if cut_end > config.timeline_end_frame {
            return Err(RippleGroupShiftError::CutRangeOutOfBounds {
                cut_start,
                cut_len: request.cut_len_frames,
                timeline_end: config.timeline_end_frame,
            });
        }
    }
    Ok(())
}

fn compute_shifted_frame(
    kind: AnchorSyncKind,
    item_id: u64,
    frame: u64,
    len_frames: u64,
    request: &RippleShiftRequest,
    config: &RippleShiftConfig,
) -> Result<(u64, u64, ShiftOutcomeStatus), RippleGroupShiftError> {
    match request.direction {
        ShiftDirection::InsertDelay => {
            let new_start = frame.checked_add(request.delta_frames).ok_or(
                RippleGroupShiftError::ShiftOverflow {
                    item_label: kind.label_zh(),
                    item_id,
                    frame,
                    delta: request.delta_frames,
                },
            )?;
            let new_end =
                new_start
                    .checked_add(len_frames)
                    .ok_or(RippleGroupShiftError::ShiftOverflow {
                        item_label: kind.label_zh(),
                        item_id,
                        frame: new_start,
                        delta: len_frames,
                    })?;
            if new_end > config.timeline_end_frame {
                match config.boundary_policy {
                    BoundaryPolicy::StrictReject => {
                        return Err(RippleGroupShiftError::TimelineBoundaryExceeded {
                            item_label: kind.label_zh(),
                            item_id,
                            new_end,
                            timeline_end: config.timeline_end_frame,
                        });
                    }
                    BoundaryPolicy::TruncateTail => {
                        if new_start >= config.timeline_end_frame {
                            return Ok((new_start, 0, ShiftOutcomeStatus::RemovedInGap));
                        }
                        let trimmed_len = config.timeline_end_frame.saturating_sub(new_start);
                        return Ok((new_start, trimmed_len, ShiftOutcomeStatus::Trimmed));
                    }
                    BoundaryPolicy::ClampToZero => {
                        let max_start = config.timeline_end_frame.saturating_sub(len_frames);
                        return Ok((max_start, len_frames, ShiftOutcomeStatus::ClampedAtZero));
                    }
                }
            }
            Ok((new_start, len_frames, ShiftOutcomeStatus::Shifted))
        }
        ShiftDirection::DeleteCloseGap => {
            if frame < request.delta_frames {
                match config.boundary_policy {
                    BoundaryPolicy::StrictReject => {
                        return Err(RippleGroupShiftError::ShiftUnderflow {
                            item_label: kind.label_zh(),
                            item_id,
                            frame,
                            delta: request.delta_frames,
                        });
                    }
                    BoundaryPolicy::ClampToZero => {
                        return Ok((0, len_frames, ShiftOutcomeStatus::ClampedAtZero));
                    }
                    BoundaryPolicy::TruncateTail => {
                        let deficit = request.delta_frames.saturating_sub(frame);
                        if deficit >= len_frames {
                            return Ok((0, 0, ShiftOutcomeStatus::RemovedInGap));
                        }
                        return Ok((
                            0,
                            len_frames.saturating_sub(deficit),
                            ShiftOutcomeStatus::Trimmed,
                        ));
                    }
                }
            }
            Ok((
                frame.saturating_sub(request.delta_frames),
                len_frames,
                ShiftOutcomeStatus::Shifted,
            ))
        }
    }
}

fn adjust_fades(old_fade_in: u64, old_fade_out: u64, new_len: u64) -> (u64, u64) {
    if new_len == 0 {
        return (0, 0);
    }
    let total = old_fade_in.saturating_add(old_fade_out);
    if total <= new_len {
        return (old_fade_in, old_fade_out);
    }
    let scale = new_len as f64 / total as f64;
    let new_in = ((old_fade_in as f64) * scale).floor() as u64;
    let capped_in = new_in.min(new_len);
    let capped_out = new_len.saturating_sub(capped_in);
    (capped_in, capped_out)
}

fn clip_falls_in_cut_gap(clip: &TimelineClip, request: &RippleShiftRequest) -> bool {
    if request.direction != ShiftDirection::DeleteCloseGap {
        return false;
    }
    if let Some(cut_start) = request.cut_start_frame {
        let cut_end = cut_start.saturating_add(request.cut_len_frames);
        if let Some(clip_end) = clip.end_frame() {
            return clip.start_frame >= cut_start
                && clip_end <= cut_end
                && request.cut_len_frames > 0;
        }
    }
    false
}

fn point_falls_in_cut_gap(frame: u64, request: &RippleShiftRequest) -> bool {
    if request.direction != ShiftDirection::DeleteCloseGap {
        return false;
    }
    if let Some(cut_start) = request.cut_start_frame {
        let cut_end = cut_start.saturating_add(request.cut_len_frames);
        return request.cut_len_frames > 0 && frame >= cut_start && frame < cut_end;
    }
    false
}

fn resolve_track_collisions(
    config: &RippleShiftConfig,
    records: &mut [ClipShiftRecord],
    priorities: &BTreeMap<u64, u32>,
    old_fades: &BTreeMap<u64, (u64, u64)>,
) -> Result<usize, RippleGroupShiftError> {
    if config.collision_policy == CollisionPolicy::AllowLayering {
        return Ok(0);
    }

    let mut per_track: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (idx, rec) in records.iter().enumerate() {
        if rec.status == ShiftOutcomeStatus::RemovedInGap || rec.new_len_frames == 0 {
            continue;
        }
        per_track.entry(rec.track_id).or_default().push(idx);
    }

    let mut trimmed_extra = 0usize;
    for (&track_id, indices) in &mut per_track {
        indices.sort_by_key(|&idx| {
            let rec = &records[idx];
            let prio = priorities.get(&rec.clip_id).copied().unwrap_or(0);
            (rec.new_start_frame, std::cmp::Reverse(prio), rec.clip_id)
        });

        for pos in 0..indices.len() {
            let earlier_idx = indices[pos];
            if records[earlier_idx].status == ShiftOutcomeStatus::RemovedInGap
                || records[earlier_idx].new_len_frames == 0
            {
                continue;
            }
            for &later_idx in indices.iter().skip(pos + 1) {
                if records[later_idx].status == ShiftOutcomeStatus::RemovedInGap
                    || records[later_idx].new_len_frames == 0
                {
                    continue;
                }
                let earlier_start = records[earlier_idx].new_start_frame;
                let earlier_end = earlier_start.saturating_add(records[earlier_idx].new_len_frames);
                let later_start = records[later_idx].new_start_frame;
                if earlier_end <= later_start {
                    continue;
                }
                let overlap = earlier_end.saturating_sub(later_start);
                match config.collision_policy {
                    CollisionPolicy::RejectOverlap => {
                        return Err(RippleGroupShiftError::ClipCollision {
                            track_id,
                            earlier_clip_id: records[earlier_idx].clip_id,
                            later_clip_id: records[later_idx].clip_id,
                            overlap_frames: overlap,
                        });
                    }
                    CollisionPolicy::TrimEarlier => {
                        let new_len = later_start.saturating_sub(earlier_start);
                        let (fin, fout) = old_fades
                            .get(&records[earlier_idx].clip_id)
                            .copied()
                            .unwrap_or((0, 0));
                        let (adj_in, adj_out) = adjust_fades(fin, fout, new_len);
                        records[earlier_idx].new_len_frames = new_len;
                        records[earlier_idx].adjusted_fade_in = adj_in;
                        records[earlier_idx].adjusted_fade_out = adj_out;
                        records[earlier_idx].status = if new_len == 0 {
                            ShiftOutcomeStatus::RemovedInGap
                        } else {
                            ShiftOutcomeStatus::Trimmed
                        };
                        trimmed_extra += 1;
                    }
                    CollisionPolicy::TrimLater => {
                        let later_end =
                            later_start.saturating_add(records[later_idx].new_len_frames);
                        if later_end <= earlier_end {
                            records[later_idx].new_len_frames = 0;
                            records[later_idx].adjusted_fade_in = 0;
                            records[later_idx].adjusted_fade_out = 0;
                            records[later_idx].status = ShiftOutcomeStatus::RemovedInGap;
                        } else {
                            let new_len = later_end.saturating_sub(earlier_end);
                            let (fin, fout) = old_fades
                                .get(&records[later_idx].clip_id)
                                .copied()
                                .unwrap_or((0, 0));
                            let (adj_in, adj_out) = adjust_fades(fin, fout, new_len);
                            records[later_idx].new_start_frame = earlier_end;
                            records[later_idx].new_len_frames = new_len;
                            records[later_idx].adjusted_fade_in = adj_in;
                            records[later_idx].adjusted_fade_out = adj_out;
                            records[later_idx].status = ShiftOutcomeStatus::Trimmed;
                        }
                        trimmed_extra += 1;
                    }
                    CollisionPolicy::AllowLayering => {}
                }
            }
        }
    }
    Ok(trimmed_extra)
}

fn check_relative_group_offsets(
    snapshot: &RippleShiftSnapshot,
    clip_records: &[ClipShiftRecord],
) -> Vec<RelativeOffsetCheck> {
    let rec_by_id: BTreeMap<u64, &ClipShiftRecord> =
        clip_records.iter().map(|r| (r.clip_id, r)).collect();
    let mut checks = Vec::new();
    for (&group_id, group) in &snapshot.groups {
        if !group.follow_ripple {
            continue;
        }
        let mut active_ids: Vec<u64> = snapshot
            .clips
            .iter()
            .filter(|c| group.member_track_ids.contains(&c.track_id))
            .filter_map(|c| {
                rec_by_id.get(&c.clip_id).and_then(|rec| {
                    if matches!(
                        rec.status,
                        ShiftOutcomeStatus::Shifted
                            | ShiftOutcomeStatus::Trimmed
                            | ShiftOutcomeStatus::ClampedAtZero
                    ) {
                        Some(rec.clip_id)
                    } else {
                        None
                    }
                })
            })
            .collect();
        active_ids.sort();
        if active_ids.len() < 2 {
            continue;
        }
        let first_id = active_ids[0];
        if let Some(first_rec) = rec_by_id.get(&first_id) {
            for &other_id in active_ids.iter().skip(1) {
                if let Some(other_rec) = rec_by_id.get(&other_id) {
                    let before_offset = i128::from(other_rec.old_start_frame)
                        - i128::from(first_rec.old_start_frame);
                    let after_offset = i128::from(other_rec.new_start_frame)
                        - i128::from(first_rec.new_start_frame);
                    checks.push(RelativeOffsetCheck {
                        group_id,
                        clip_a: first_id,
                        clip_b: other_id,
                        before_offset,
                        after_offset,
                        preserved: before_offset == after_offset,
                    });
                }
            }
        }
    }
    checks
}

pub fn compute_snapshot_digest(snapshot: &RippleShiftSnapshot) -> u64 {
    let mut hasher = Fnv1a64::new();
    for &track_id in &snapshot.track_ids {
        hasher.write_u32(track_id);
    }
    hasher.write_u64(snapshot.groups.len() as u64);
    for (&gid, group) in &snapshot.groups {
        hasher.write_u32(gid);
        hasher.write_u8(group.lock_mode as u8);
        hasher.write_u8(u8::from(group.follow_ripple));
        for &tid in &group.member_track_ids {
            hasher.write_u32(tid);
        }
    }
    let mut clips: Vec<&TimelineClip> = snapshot.clips.iter().collect();
    clips.sort_by_key(|c| c.clip_id);
    for clip in clips {
        hasher.write_u64(clip.clip_id);
        hasher.write_u32(clip.track_id);
        hasher.write_u64(clip.start_frame);
        hasher.write_u64(clip.len_frames);
        hasher.write_u64(clip.fade_in_frames);
        hasher.write_u64(clip.fade_out_frames);
        hasher.write_u8(u8::from(clip.locked));
    }
    let mut pts: Vec<&AutomationAnchor> = snapshot.automation_points.iter().collect();
    pts.sort_by_key(|p| p.point_id);
    for pt in pts {
        hasher.write_u64(pt.point_id);
        hasher.write_u32(pt.track_id);
        hasher.write_u64(pt.frame);
        hasher.write_f64(pt.value);
    }
    let mut markers: Vec<&TimelineMarker> = snapshot.markers.iter().collect();
    markers.sort_by_key(|m| m.marker_id);
    for m in markers {
        hasher.write_u64(m.marker_id);
        hasher.write_u64(m.frame);
        hasher.write_bytes(m.label.as_bytes());
    }
    let mut tempos: Vec<&TempoAnchor> = snapshot.tempo_events.iter().collect();
    tempos.sort_by_key(|t| t.event_id);
    for t in tempos {
        hasher.write_u64(t.event_id);
        hasher.write_u64(t.frame);
        hasher.write_f64(t.bpm);
    }
    let mut sigs: Vec<&TimeSigAnchor> = snapshot.time_signatures.iter().collect();
    sigs.sort_by_key(|s| s.event_id);
    for s in sigs {
        hasher.write_u64(s.event_id);
        hasher.write_u64(s.frame);
        hasher.write_u8(s.numerator);
        hasher.write_u8(s.denominator);
    }
    hasher.finish()
}

pub fn compute_plan_digest(plan: &RippleShiftPlan) -> u64 {
    let mut hasher = Fnv1a64::new();
    hasher.write_u64(plan.request.anchor_frame);
    hasher.write_u64(plan.request.delta_frames);
    hasher.write_u8(plan.request.direction as u8);
    hasher.write_u32(plan.request.source_track_id);
    for &tid in &plan.resolved_tracks {
        hasher.write_u32(tid);
    }
    for rec in &plan.clip_records {
        hasher.write_u64(rec.clip_id);
        hasher.write_u64(rec.new_start_frame);
        hasher.write_u64(rec.new_len_frames);
        hasher.write_i128(rec.applied_delta);
        hasher.write_u8(rec.status as u8);
    }
    for rec in &plan.anchor_records {
        hasher.write_u8(rec.kind as u8);
        hasher.write_u64(rec.item_id);
        hasher.write_u64(rec.new_frame);
        hasher.write_i128(rec.applied_delta);
        hasher.write_u8(rec.status as u8);
    }
    hasher.finish()
}

pub fn plan_ripple_group_shift(
    config: &RippleShiftConfig,
    snapshot: &RippleShiftSnapshot,
    request: &RippleShiftRequest,
) -> Result<RippleShiftPlan, RippleGroupShiftError> {
    validate_snapshot(config, snapshot)?;
    validate_request(config, request)?;
    let resolved_tracks = resolve_affected_tracks(config, snapshot, request)?;

    let mut clip_records = Vec::with_capacity(snapshot.clips.len());
    let mut priorities = BTreeMap::new();
    let mut old_fades = BTreeMap::new();

    for clip in &snapshot.clips {
        priorities.insert(clip.clip_id, clip.priority);
        old_fades.insert(clip.clip_id, (clip.fade_in_frames, clip.fade_out_frames));
        if !resolved_tracks.contains(&clip.track_id) {
            clip_records.push(ClipShiftRecord {
                clip_id: clip.clip_id,
                track_id: clip.track_id,
                old_start_frame: clip.start_frame,
                new_start_frame: clip.start_frame,
                old_len_frames: clip.len_frames,
                new_len_frames: clip.len_frames,
                applied_delta: 0,
                status: ShiftOutcomeStatus::SkippedOutsideScope,
                adjusted_fade_in: clip.fade_in_frames,
                adjusted_fade_out: clip.fade_out_frames,
            });
            continue;
        }
        if clip.locked {
            clip_records.push(ClipShiftRecord {
                clip_id: clip.clip_id,
                track_id: clip.track_id,
                old_start_frame: clip.start_frame,
                new_start_frame: clip.start_frame,
                old_len_frames: clip.len_frames,
                new_len_frames: clip.len_frames,
                applied_delta: 0,
                status: ShiftOutcomeStatus::SkippedLocked,
                adjusted_fade_in: clip.fade_in_frames,
                adjusted_fade_out: clip.fade_out_frames,
            });
            continue;
        }
        if clip_falls_in_cut_gap(clip, request) {
            clip_records.push(ClipShiftRecord {
                clip_id: clip.clip_id,
                track_id: clip.track_id,
                old_start_frame: clip.start_frame,
                new_start_frame: clip.start_frame,
                old_len_frames: clip.len_frames,
                new_len_frames: 0,
                applied_delta: 0,
                status: ShiftOutcomeStatus::RemovedInGap,
                adjusted_fade_in: 0,
                adjusted_fade_out: 0,
            });
            continue;
        }
        if clip.start_frame < request.anchor_frame {
            clip_records.push(ClipShiftRecord {
                clip_id: clip.clip_id,
                track_id: clip.track_id,
                old_start_frame: clip.start_frame,
                new_start_frame: clip.start_frame,
                old_len_frames: clip.len_frames,
                new_len_frames: clip.len_frames,
                applied_delta: 0,
                status: ShiftOutcomeStatus::SkippedOutsideScope,
                adjusted_fade_in: clip.fade_in_frames,
                adjusted_fade_out: clip.fade_out_frames,
            });
            continue;
        }

        let (new_start, new_len, status) = compute_shifted_frame(
            AnchorSyncKind::ClipRegion,
            clip.clip_id,
            clip.start_frame,
            clip.len_frames,
            request,
            config,
        )?;
        let (adj_in, adj_out) = if new_len == clip.len_frames {
            (clip.fade_in_frames, clip.fade_out_frames)
        } else {
            adjust_fades(clip.fade_in_frames, clip.fade_out_frames, new_len)
        };
        let applied_delta = i128::from(new_start) - i128::from(clip.start_frame);
        clip_records.push(ClipShiftRecord {
            clip_id: clip.clip_id,
            track_id: clip.track_id,
            old_start_frame: clip.start_frame,
            new_start_frame: new_start,
            old_len_frames: clip.len_frames,
            new_len_frames: new_len,
            applied_delta,
            status,
            adjusted_fade_in: adj_in,
            adjusted_fade_out: adj_out,
        });
    }

    clip_records.sort_by_key(|r| (r.track_id, r.old_start_frame, r.clip_id));
    let _collision_trims =
        resolve_track_collisions(config, &mut clip_records, &priorities, &old_fades)?;

    let mut anchor_records = Vec::new();
    if config.sync_automation {
        for pt in &snapshot.automation_points {
            let rec = plan_single_anchor(
                config,
                request,
                AnchorSyncKind::AutomationPoint,
                pt.point_id,
                Some(pt.track_id),
                pt.frame,
                pt.locked,
                resolved_tracks.contains(&pt.track_id),
            )?;
            anchor_records.push(rec);
        }
    }
    if config.sync_markers {
        for marker in &snapshot.markers {
            let rec = plan_single_anchor(
                config,
                request,
                AnchorSyncKind::TimelineMarker,
                marker.marker_id,
                None,
                marker.frame,
                marker.locked,
                config.scope != RippleScope::Off,
            )?;
            anchor_records.push(rec);
        }
    }
    if config.sync_tempo_map {
        for ev in &snapshot.tempo_events {
            let rec = plan_single_anchor(
                config,
                request,
                AnchorSyncKind::TempoEvent,
                ev.event_id,
                None,
                ev.frame,
                ev.locked,
                config.scope != RippleScope::Off,
            )?;
            anchor_records.push(rec);
        }
    }
    if config.sync_time_signatures {
        for ev in &snapshot.time_signatures {
            let rec = plan_single_anchor(
                config,
                request,
                AnchorSyncKind::TimeSignatureEvent,
                ev.event_id,
                None,
                ev.frame,
                ev.locked,
                config.scope != RippleScope::Off,
            )?;
            anchor_records.push(rec);
        }
    }
    anchor_records.sort_by_key(|r| (r.kind, r.old_frame, r.item_id));

    let offset_checks = check_relative_group_offsets(snapshot, &clip_records);
    if config.preserve_relative_group_offsets {
        for chk in &offset_checks {
            if !chk.preserved {
                return Err(RippleGroupShiftError::RelativeOffsetBroken {
                    group_id: chk.group_id,
                    clip_a: chk.clip_a,
                    clip_b: chk.clip_b,
                });
            }
        }
    }

    let mut group_summaries = BTreeMap::new();
    for (&group_id, group) in &snapshot.groups {
        let mut shifted_clips = 0usize;
        let mut skipped_locked_clips = 0usize;
        let mut removed_clips = 0usize;
        let mut min_delta = i128::MAX;
        let mut max_delta = i128::MIN;
        let mut affected_tracks_set = BTreeSet::new();
        for rec in &clip_records {
            if !group.member_track_ids.contains(&rec.track_id) {
                continue;
            }
            if resolved_tracks.contains(&rec.track_id) {
                affected_tracks_set.insert(rec.track_id);
            }
            match rec.status {
                ShiftOutcomeStatus::Shifted
                | ShiftOutcomeStatus::Trimmed
                | ShiftOutcomeStatus::ClampedAtZero => {
                    shifted_clips += 1;
                    min_delta = min_delta.min(rec.applied_delta);
                    max_delta = max_delta.max(rec.applied_delta);
                }
                ShiftOutcomeStatus::SkippedLocked => skipped_locked_clips += 1,
                ShiftOutcomeStatus::RemovedInGap => removed_clips += 1,
                ShiftOutcomeStatus::SkippedOutsideScope => {}
            }
        }
        if min_delta == i128::MAX {
            min_delta = 0;
            max_delta = 0;
        }
        group_summaries.insert(
            group_id,
            GroupShiftSummary {
                group_id,
                affected_tracks: affected_tracks_set.len(),
                shifted_clips,
                skipped_locked_clips,
                removed_clips,
                min_applied_delta: min_delta,
                max_applied_delta: max_delta,
            },
        );
    }

    let mut shifted_clip_count = 0usize;
    let mut removed_count = 0usize;
    let mut skipped_locked_count = 0usize;
    let mut trimmed_count = 0usize;
    let mut clamped_count = 0usize;
    for rec in &clip_records {
        match rec.status {
            ShiftOutcomeStatus::Shifted => shifted_clip_count += 1,
            ShiftOutcomeStatus::Trimmed => {
                shifted_clip_count += 1;
                trimmed_count += 1;
            }
            ShiftOutcomeStatus::ClampedAtZero => {
                shifted_clip_count += 1;
                clamped_count += 1;
            }
            ShiftOutcomeStatus::RemovedInGap => removed_count += 1,
            ShiftOutcomeStatus::SkippedLocked => skipped_locked_count += 1,
            ShiftOutcomeStatus::SkippedOutsideScope => {}
        }
    }

    let mut shifted_anchor_count = 0usize;
    for rec in &anchor_records {
        match rec.status {
            ShiftOutcomeStatus::Shifted => shifted_anchor_count += 1,
            ShiftOutcomeStatus::ClampedAtZero => {
                shifted_anchor_count += 1;
                clamped_count += 1;
            }
            ShiftOutcomeStatus::RemovedInGap => removed_count += 1,
            ShiftOutcomeStatus::SkippedLocked => skipped_locked_count += 1,
            ShiftOutcomeStatus::Trimmed => {
                shifted_anchor_count += 1;
                trimmed_count += 1;
            }
            ShiftOutcomeStatus::SkippedOutsideScope => {}
        }
    }

    let mut plan = RippleShiftPlan {
        request: request.clone(),
        resolved_tracks,
        clip_records,
        anchor_records,
        group_summaries,
        offset_checks,
        shifted_clip_count,
        shifted_anchor_count,
        removed_count,
        skipped_locked_count,
        trimmed_count,
        clamped_count,
        digest_fnv1a64: 0,
    };
    plan.digest_fnv1a64 = compute_plan_digest(&plan);
    Ok(plan)
}

#[allow(clippy::too_many_arguments)]
fn plan_single_anchor(
    config: &RippleShiftConfig,
    request: &RippleShiftRequest,
    kind: AnchorSyncKind,
    item_id: u64,
    owner_track_id: Option<u32>,
    frame: u64,
    locked: bool,
    in_scope: bool,
) -> Result<AnchorShiftRecord, RippleGroupShiftError> {
    if !in_scope || frame < request.anchor_frame {
        return Ok(AnchorShiftRecord {
            kind,
            item_id,
            owner_track_id,
            old_frame: frame,
            new_frame: frame,
            applied_delta: 0,
            status: ShiftOutcomeStatus::SkippedOutsideScope,
        });
    }
    if locked {
        return Ok(AnchorShiftRecord {
            kind,
            item_id,
            owner_track_id,
            old_frame: frame,
            new_frame: frame,
            applied_delta: 0,
            status: ShiftOutcomeStatus::SkippedLocked,
        });
    }
    if point_falls_in_cut_gap(frame, request) {
        return Ok(AnchorShiftRecord {
            kind,
            item_id,
            owner_track_id,
            old_frame: frame,
            new_frame: frame,
            applied_delta: 0,
            status: ShiftOutcomeStatus::RemovedInGap,
        });
    }
    let (new_frame, _len, status) =
        compute_shifted_frame(kind, item_id, frame, 0, request, config)?;
    let applied_delta = i128::from(new_frame) - i128::from(frame);
    Ok(AnchorShiftRecord {
        kind,
        item_id,
        owner_track_id,
        old_frame: frame,
        new_frame,
        applied_delta,
        status,
    })
}

pub fn apply_ripple_group_shift(
    snapshot: &RippleShiftSnapshot,
    plan: &RippleShiftPlan,
) -> Result<AppliedTimelineState, RippleGroupShiftError> {
    let clip_map: BTreeMap<u64, &ClipShiftRecord> =
        plan.clip_records.iter().map(|r| (r.clip_id, r)).collect();
    let mut clips = Vec::with_capacity(snapshot.clips.len());
    for clip in &snapshot.clips {
        let rec = clip_map
            .get(&clip.clip_id)
            .ok_or(RippleGroupShiftError::StateMismatch {
                reason: "偏移计划缺少快照中的片段记录",
            })?;
        if rec.status == ShiftOutcomeStatus::RemovedInGap || rec.new_len_frames == 0 {
            continue;
        }
        clips.push(TimelineClip {
            clip_id: clip.clip_id,
            track_id: clip.track_id,
            start_frame: rec.new_start_frame,
            len_frames: rec.new_len_frames,
            fade_in_frames: rec.adjusted_fade_in,
            fade_out_frames: rec.adjusted_fade_out,
            locked: clip.locked,
            priority: clip.priority,
        });
    }
    clips.sort_by_key(|c| (c.track_id, c.start_frame, c.clip_id));

    let anchor_map: BTreeMap<(AnchorSyncKind, u64), &AnchorShiftRecord> = plan
        .anchor_records
        .iter()
        .map(|r| ((r.kind, r.item_id), r))
        .collect();

    let mut automation_points = Vec::with_capacity(snapshot.automation_points.len());
    for pt in &snapshot.automation_points {
        if let Some(rec) = anchor_map.get(&(AnchorSyncKind::AutomationPoint, pt.point_id)) {
            if rec.status == ShiftOutcomeStatus::RemovedInGap {
                continue;
            }
            automation_points.push(AutomationAnchor {
                point_id: pt.point_id,
                track_id: pt.track_id,
                frame: rec.new_frame,
                value: pt.value,
                locked: pt.locked,
            });
        } else {
            automation_points.push(pt.clone());
        }
    }
    automation_points.sort_by_key(|p| (p.track_id, p.frame, p.point_id));

    let mut markers = Vec::with_capacity(snapshot.markers.len());
    for marker in &snapshot.markers {
        if let Some(rec) = anchor_map.get(&(AnchorSyncKind::TimelineMarker, marker.marker_id)) {
            if rec.status == ShiftOutcomeStatus::RemovedInGap {
                continue;
            }
            markers.push(TimelineMarker {
                marker_id: marker.marker_id,
                frame: rec.new_frame,
                label: marker.label.clone(),
                locked: marker.locked,
            });
        } else {
            markers.push(marker.clone());
        }
    }
    markers.sort_by_key(|m| (m.frame, m.marker_id));

    let mut tempo_events = Vec::with_capacity(snapshot.tempo_events.len());
    for ev in &snapshot.tempo_events {
        if let Some(rec) = anchor_map.get(&(AnchorSyncKind::TempoEvent, ev.event_id)) {
            if rec.status == ShiftOutcomeStatus::RemovedInGap {
                continue;
            }
            tempo_events.push(TempoAnchor {
                event_id: ev.event_id,
                frame: rec.new_frame,
                bpm: ev.bpm,
                locked: ev.locked,
            });
        } else {
            tempo_events.push(ev.clone());
        }
    }
    tempo_events.sort_by_key(|t| (t.frame, t.event_id));

    let mut time_signatures = Vec::with_capacity(snapshot.time_signatures.len());
    for ev in &snapshot.time_signatures {
        if let Some(rec) = anchor_map.get(&(AnchorSyncKind::TimeSignatureEvent, ev.event_id)) {
            if rec.status == ShiftOutcomeStatus::RemovedInGap {
                continue;
            }
            time_signatures.push(TimeSigAnchor {
                event_id: ev.event_id,
                frame: rec.new_frame,
                numerator: ev.numerator,
                denominator: ev.denominator,
                locked: ev.locked,
            });
        } else {
            time_signatures.push(ev.clone());
        }
    }
    time_signatures.sort_by_key(|s| (s.frame, s.event_id));

    let digest_snapshot = RippleShiftSnapshot {
        track_ids: snapshot.track_ids.clone(),
        groups: snapshot.groups.clone(),
        clips: clips.clone(),
        automation_points: automation_points.clone(),
        markers: markers.clone(),
        tempo_events: tempo_events.clone(),
        time_signatures: time_signatures.clone(),
    };
    let digest_fnv1a64 = compute_snapshot_digest(&digest_snapshot);

    Ok(AppliedTimelineState {
        clips,
        automation_points,
        markers,
        tempo_events,
        time_signatures,
        digest_fnv1a64,
    })
}

pub fn invert_ripple_shift_plan(
    plan: &RippleShiftPlan,
) -> Result<RippleShiftRequest, RippleGroupShiftError> {
    if plan.request.delta_frames == 0 {
        return Err(RippleGroupShiftError::EmptyPlanDelta);
    }
    let inv_dir = match plan.request.direction {
        ShiftDirection::InsertDelay => ShiftDirection::DeleteCloseGap,
        ShiftDirection::DeleteCloseGap => ShiftDirection::InsertDelay,
    };
    let inv_anchor = match plan.request.direction {
        ShiftDirection::InsertDelay => plan
            .request
            .anchor_frame
            .saturating_add(plan.request.delta_frames),
        ShiftDirection::DeleteCloseGap => plan
            .request
            .anchor_frame
            .saturating_sub(plan.request.delta_frames),
    };
    Ok(RippleShiftRequest {
        anchor_frame: inv_anchor,
        delta_frames: plan.request.delta_frames,
        direction: inv_dir,
        source_track_id: plan.request.source_track_id,
        cut_start_frame: None,
        cut_len_frames: 0,
    })
}

#[cfg(test)]
mod tests;
