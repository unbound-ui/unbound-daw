use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MAX_EXPLODE_LANES: usize = 128;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FolderId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SendSlotIndex(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InsertSlotIndex(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChannelLayout {
    Mono,
    #[default]
    Stereo,
    Surround51,
    Custom(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputRoute {
    #[default]
    MainOut,
    Bus(BusId),
    HardwarePair(u16),
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SendTapPoint {
    PreFader,
    #[default]
    PostFader,
    PostPan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InsertBypassState {
    #[default]
    Active,
    Bypassed,
    Offline,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendRoute {
    pub slot: SendSlotIndex,
    pub destination: BusId,
    pub gain_db: f64,
    pub pan: f64,
    pub tap_point: SendTapPoint,
    pub muted: bool,
    pub follow_main_pan: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InsertSlotSpec {
    pub slot: InsertSlotIndex,
    pub plugin_identifier: String,
    pub state_hash: u64,
    pub bypass: InsertBypassState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParentRoutingSnapshot {
    pub output: OutputRoute,
    pub channel_layout: ChannelLayout,
    pub sends: BTreeMap<SendSlotIndex, SendRoute>,
    pub inserts: BTreeMap<InsertSlotIndex, InsertSlotSpec>,
    pub gain_db: f64,
    pub pan: f64,
    pub polarity_inverted: bool,
    pub record_armed: bool,
    pub input_monitor: bool,
    pub folder_id: Option<FolderId>,
    pub color_token_index: u16,
}

impl Default for ParentRoutingSnapshot {
    fn default() -> Self {
        Self {
            output: OutputRoute::MainOut,
            channel_layout: ChannelLayout::Stereo,
            sends: BTreeMap::new(),
            inserts: BTreeMap::new(),
            gain_db: 0.0,
            pan: 0.0,
            polarity_inverted: false,
            record_armed: false,
            input_monitor: false,
            folder_id: None,
            color_token_index: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputCopyMode {
    #[default]
    InheritParentOutput,
    RouteToParentSubmix(BusId),
    RouteToDedicatedBus(BusId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingCopyPolicy {
    pub output_mode: OutputCopyMode,
    pub copy_sends: bool,
    pub copy_inserts: bool,
    pub copy_gain_pan: bool,
    pub copy_polarity: bool,
    pub disarm_recording: bool,
    pub disable_input_monitor: bool,
    pub inherit_folder: bool,
}

impl Default for RoutingCopyPolicy {
    fn default() -> Self {
        Self {
            output_mode: OutputCopyMode::InheritParentOutput,
            copy_sends: true,
            copy_inserts: true,
            copy_gain_pan: true,
            copy_polarity: true,
            disarm_recording: true,
            disable_input_monitor: true,
            inherit_folder: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceTrackAction {
    #[default]
    MuteSource,
    KeepSourceActive,
    ArchiveSource,
    MuteOnlyExplodedLanes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChildMutePolicy {
    #[default]
    InheritLaneMute,
    MuteNonActiveTakes,
    UnmuteAllExploded,
    MuteAllExploded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuteInheritanceReason {
    InheritedFromLane,
    ParentTrackWasMuted,
    MutedBecauseNotActiveTake,
    ForcedUnmutedByPolicy,
    ForcedMutedByPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackNamingPolicy {
    pub prefix: String,
    pub include_lane_index: bool,
    pub include_lane_label: bool,
    pub separator: String,
}

impl Default for TrackNamingPolicy {
    fn default() -> Self {
        Self {
            prefix: String::from("录音轨"),
            include_lane_index: true,
            include_lane_label: true,
            separator: String::from(" - "),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ExplodeSelection {
    #[default]
    AllLanes,
    OnlyActiveTakes,
    OnlyMutedLanes,
    OnlyUnmutedLanes,
    Explicit(BTreeSet<TakeLaneId>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeClipSpec {
    pub clip_id: TakeClipId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_offset_frames: u64,
    pub gain_db: f64,
    pub muted: bool,
    pub active_in_comp: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeLaneSpec {
    pub lane_id: TakeLaneId,
    pub order_index: u32,
    pub label: String,
    pub muted: bool,
    pub soloed: bool,
    pub has_active_comp_region: bool,
    pub clips: BTreeMap<TakeClipId, TakeClipSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceTrackSpec {
    pub track_id: TrackId,
    pub name: String,
    pub locked: bool,
    pub frozen: bool,
    pub muted: bool,
    pub routing: ParentRoutingSnapshot,
    pub lanes: BTreeMap<TakeLaneId, TakeLaneSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExplodeRequest {
    pub source_track: SourceTrackSpec,
    pub selection: ExplodeSelection,
    pub child_mute_policy: ChildMutePolicy,
    pub source_action: SourceTrackAction,
    pub routing_policy: RoutingCopyPolicy,
    pub naming_policy: TrackNamingPolicy,
    pub next_track_id_start: u64,
    pub next_clip_id_start: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChildTrackPlan {
    pub track_id: TrackId,
    pub source_lane_id: TakeLaneId,
    pub source_lane_order: u32,
    pub name: String,
    pub muted: bool,
    pub mute_reason: MuteInheritanceReason,
    pub routing: ParentRoutingSnapshot,
    pub clips: BTreeMap<TakeClipId, TakeClipSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceTrackPostState {
    pub track_id: TrackId,
    pub muted: bool,
    pub archived: bool,
    pub muted_lane_ids: BTreeSet<TakeLaneId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplodeUndoSnapshot {
    pub source_track_id: TrackId,
    pub source_was_muted: bool,
    pub source_lane_mutes: BTreeMap<TakeLaneId, bool>,
    pub created_track_ids: Vec<TrackId>,
    pub created_clip_ids: Vec<TakeClipId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplodeSummary {
    pub selected_lane_count: usize,
    pub skipped_lane_count: usize,
    pub created_track_count: usize,
    pub copied_clip_count: usize,
    pub muted_child_track_count: usize,
    pub unmuted_child_track_count: usize,
    pub copied_send_count: usize,
    pub copied_insert_count: usize,
    pub source_muted_after: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExplodeExecutionPlan {
    pub source_track_id: TrackId,
    pub source_post_state: SourceTrackPostState,
    pub child_tracks: Vec<ChildTrackPlan>,
    pub summary: ExplodeSummary,
    pub undo_snapshot: ExplodeUndoSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExplodeSpecError {
    SourceTrackLocked(TrackId),
    SourceTrackFrozen(TrackId),
    EmptyTakeLanes,
    EmptySelection,
    LaneNotFound(TakeLaneId),
    InvalidClipRange(TakeClipId),
    NonFiniteGainOrPan,
    TrackIdOverflow,
    ClipIdOverflow,
    InvalidChannelCount,
    TooManyLanes { actual: usize, limit: usize },
    EmptyTrackPrefix,
    DuplicateLaneOrder(u32),
}

impl fmt::Display for ExplodeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SourceTrackLocked(id) => {
                write!(f, "源音轨（编号 {}）已锁定，无法展开录音 Take 轨道", id.0)
            }
            Self::SourceTrackFrozen(id) => {
                write!(f, "源音轨（编号 {}）已冻结，请先解冻后再展开", id.0)
            }
            Self::EmptyTakeLanes => write!(f, "源音轨不包含可展开的录音 Take 轨道"),
            Self::EmptySelection => write!(f, "未选中任何符合条件的录音 Take 轨道"),
            Self::LaneNotFound(id) => write!(f, "找不到指定的录音 Take 轨道（编号 {}）", id.0),
            Self::InvalidClipRange(id) => {
                write!(
                    f,
                    "片段（编号 {}）时间范围无效，结束位置必须大于起始位置",
                    id.0
                )
            }
            Self::NonFiniteGainOrPan => write!(f, "增益或声像参数包含非有限数值"),
            Self::TrackIdOverflow => write!(f, "目标音轨编号分配发生溢出"),
            Self::ClipIdOverflow => write!(f, "目标片段编号分配发生溢出"),
            Self::InvalidChannelCount => write!(f, "自定义声道数量必须大于零"),
            Self::TooManyLanes { actual, limit } => {
                write!(f, "选中的 Take 轨道数量为 {}，超过上限 {}", actual, limit)
            }
            Self::EmptyTrackPrefix => write!(f, "展开音轨命名规则前缀不能为空"),
            Self::DuplicateLaneOrder(order) => {
                write!(f, "存在重复的 Take 轨道排序序号：{}", order)
            }
        }
    }
}

impl std::error::Error for ExplodeSpecError {}

pub fn default_max_lanes() -> usize {
    DEFAULT_MAX_EXPLODE_LANES
}

pub fn validate_routing_snapshot(routing: &ParentRoutingSnapshot) -> Result<(), ExplodeSpecError> {
    if !routing.gain_db.is_finite() || !routing.pan.is_finite() {
        return Err(ExplodeSpecError::NonFiniteGainOrPan);
    }
    if let ChannelLayout::Custom(count) = routing.channel_layout
        && count == 0
    {
        return Err(ExplodeSpecError::InvalidChannelCount);
    }
    for send in routing.sends.values() {
        if !send.gain_db.is_finite() || !send.pan.is_finite() {
            return Err(ExplodeSpecError::NonFiniteGainOrPan);
        }
    }
    Ok(())
}

pub fn resolve_child_mute_state(
    parent_muted: bool,
    lane: &TakeLaneSpec,
    policy: ChildMutePolicy,
) -> (bool, MuteInheritanceReason) {
    match policy {
        ChildMutePolicy::InheritLaneMute => {
            if parent_muted {
                (true, MuteInheritanceReason::ParentTrackWasMuted)
            } else {
                (lane.muted, MuteInheritanceReason::InheritedFromLane)
            }
        }
        ChildMutePolicy::MuteNonActiveTakes => {
            if parent_muted {
                (true, MuteInheritanceReason::ParentTrackWasMuted)
            } else if lane.has_active_comp_region {
                (lane.muted, MuteInheritanceReason::InheritedFromLane)
            } else {
                (true, MuteInheritanceReason::MutedBecauseNotActiveTake)
            }
        }
        ChildMutePolicy::UnmuteAllExploded => (false, MuteInheritanceReason::ForcedUnmutedByPolicy),
        ChildMutePolicy::MuteAllExploded => (true, MuteInheritanceReason::ForcedMutedByPolicy),
    }
}

pub fn format_child_track_name(naming: &TrackNamingPolicy, lane: &TakeLaneSpec) -> String {
    let mut parts = Vec::new();
    parts.push(naming.prefix.trim().to_string());
    if naming.include_lane_index {
        parts.push(format!("T{}", lane.order_index.saturating_add(1)));
    }
    if naming.include_lane_label && !lane.label.trim().is_empty() {
        parts.push(lane.label.trim().to_string());
    }
    parts.join(&naming.separator)
}

pub fn copy_routing_for_child(
    parent: &ParentRoutingSnapshot,
    policy: &RoutingCopyPolicy,
) -> ParentRoutingSnapshot {
    let output = match policy.output_mode {
        OutputCopyMode::InheritParentOutput => parent.output,
        OutputCopyMode::RouteToParentSubmix(bus_id) => OutputRoute::Bus(bus_id),
        OutputCopyMode::RouteToDedicatedBus(bus_id) => OutputRoute::Bus(bus_id),
    };
    let sends = if policy.copy_sends {
        parent.sends.clone()
    } else {
        BTreeMap::new()
    };
    let inserts = if policy.copy_inserts {
        parent.inserts.clone()
    } else {
        BTreeMap::new()
    };
    let (gain_db, pan) = if policy.copy_gain_pan {
        (parent.gain_db, parent.pan)
    } else {
        (0.0, 0.0)
    };
    let polarity_inverted = if policy.copy_polarity {
        parent.polarity_inverted
    } else {
        false
    };
    let record_armed = if policy.disarm_recording {
        false
    } else {
        parent.record_armed
    };
    let input_monitor = if policy.disable_input_monitor {
        false
    } else {
        parent.input_monitor
    };
    let folder_id = if policy.inherit_folder {
        parent.folder_id
    } else {
        None
    };
    ParentRoutingSnapshot {
        output,
        channel_layout: parent.channel_layout,
        sends,
        inserts,
        gain_db,
        pan,
        polarity_inverted,
        record_armed,
        input_monitor,
        folder_id,
        color_token_index: parent.color_token_index,
    }
}

pub fn plan_take_lane_explode(
    request: &ExplodeRequest,
) -> Result<ExplodeExecutionPlan, ExplodeSpecError> {
    plan_take_lane_explode_with_limit(request, DEFAULT_MAX_EXPLODE_LANES)
}

pub fn plan_take_lane_explode_with_limit(
    request: &ExplodeRequest,
    max_lanes: usize,
) -> Result<ExplodeExecutionPlan, ExplodeSpecError> {
    let source = &request.source_track;
    if source.locked {
        return Err(ExplodeSpecError::SourceTrackLocked(source.track_id));
    }
    if source.frozen {
        return Err(ExplodeSpecError::SourceTrackFrozen(source.track_id));
    }
    if source.lanes.is_empty() {
        return Err(ExplodeSpecError::EmptyTakeLanes);
    }
    if request.naming_policy.prefix.trim().is_empty() {
        return Err(ExplodeSpecError::EmptyTrackPrefix);
    }
    validate_routing_snapshot(&source.routing)?;

    let mut seen_orders = BTreeSet::new();
    for lane in source.lanes.values() {
        if !seen_orders.insert(lane.order_index) {
            return Err(ExplodeSpecError::DuplicateLaneOrder(lane.order_index));
        }
        for clip in lane.clips.values() {
            if clip.end_tick <= clip.start_tick {
                return Err(ExplodeSpecError::InvalidClipRange(clip.clip_id));
            }
            if !clip.gain_db.is_finite() {
                return Err(ExplodeSpecError::NonFiniteGainOrPan);
            }
        }
    }

    let mut selected_lanes: Vec<&TakeLaneSpec> = match &request.selection {
        ExplodeSelection::AllLanes => source.lanes.values().collect(),
        ExplodeSelection::OnlyActiveTakes => source
            .lanes
            .values()
            .filter(|lane| lane.has_active_comp_region)
            .collect(),
        ExplodeSelection::OnlyMutedLanes => {
            source.lanes.values().filter(|lane| lane.muted).collect()
        }
        ExplodeSelection::OnlyUnmutedLanes => {
            source.lanes.values().filter(|lane| !lane.muted).collect()
        }
        ExplodeSelection::Explicit(ids) => {
            let mut list = Vec::with_capacity(ids.len());
            for id in ids {
                let lane = source
                    .lanes
                    .get(id)
                    .ok_or(ExplodeSpecError::LaneNotFound(*id))?;
                list.push(lane);
            }
            list
        }
    };

    if selected_lanes.is_empty() {
        return Err(ExplodeSpecError::EmptySelection);
    }
    if selected_lanes.len() > max_lanes {
        return Err(ExplodeSpecError::TooManyLanes {
            actual: selected_lanes.len(),
            limit: max_lanes,
        });
    }

    selected_lanes.sort_by_key(|lane| (lane.order_index, lane.lane_id));

    let mut next_track_id = request.next_track_id_start;
    let mut next_clip_id = request.next_clip_id_start;

    let mut child_tracks = Vec::with_capacity(selected_lanes.len());
    let mut created_track_ids = Vec::with_capacity(selected_lanes.len());
    let mut created_clip_ids = Vec::new();
    let mut exploded_lane_ids = BTreeSet::new();

    let mut copied_clip_count = 0usize;
    let mut muted_child_track_count = 0usize;
    let mut unmuted_child_track_count = 0usize;
    let mut copied_send_count = 0usize;
    let mut copied_insert_count = 0usize;

    for lane in &selected_lanes {
        let track_id = TrackId(next_track_id);
        next_track_id = next_track_id
            .checked_add(1)
            .ok_or(ExplodeSpecError::TrackIdOverflow)?;

        let (child_muted, mute_reason) =
            resolve_child_mute_state(source.muted, lane, request.child_mute_policy);
        if child_muted {
            muted_child_track_count += 1;
        } else {
            unmuted_child_track_count += 1;
        }

        let routing = copy_routing_for_child(&source.routing, &request.routing_policy);
        copied_send_count += routing.sends.len();
        copied_insert_count += routing.inserts.len();

        let mut clips = BTreeMap::new();
        for src_clip in lane.clips.values() {
            let new_clip_id = TakeClipId(next_clip_id);
            next_clip_id = next_clip_id
                .checked_add(1)
                .ok_or(ExplodeSpecError::ClipIdOverflow)?;
            let mut cloned = src_clip.clone();
            cloned.clip_id = new_clip_id;
            clips.insert(new_clip_id, cloned);
            created_clip_ids.push(new_clip_id);
            copied_clip_count += 1;
        }

        let name = format_child_track_name(&request.naming_policy, lane);
        created_track_ids.push(track_id);
        exploded_lane_ids.insert(lane.lane_id);

        child_tracks.push(ChildTrackPlan {
            track_id,
            source_lane_id: lane.lane_id,
            source_lane_order: lane.order_index,
            name,
            muted: child_muted,
            mute_reason,
            routing,
            clips,
        });
    }

    let mut source_lane_mutes = BTreeMap::new();
    for lane in source.lanes.values() {
        source_lane_mutes.insert(lane.lane_id, lane.muted);
    }

    let (source_muted_after, source_archived, muted_lane_ids) = match request.source_action {
        SourceTrackAction::MuteSource => (true, false, BTreeSet::new()),
        SourceTrackAction::KeepSourceActive => (source.muted, false, BTreeSet::new()),
        SourceTrackAction::ArchiveSource => (true, true, BTreeSet::new()),
        SourceTrackAction::MuteOnlyExplodedLanes => (source.muted, false, exploded_lane_ids),
    };

    let source_post_state = SourceTrackPostState {
        track_id: source.track_id,
        muted: source_muted_after,
        archived: source_archived,
        muted_lane_ids,
    };

    let selected_lane_count = selected_lanes.len();
    let skipped_lane_count = source.lanes.len().saturating_sub(selected_lane_count);

    let summary = ExplodeSummary {
        selected_lane_count,
        skipped_lane_count,
        created_track_count: child_tracks.len(),
        copied_clip_count,
        muted_child_track_count,
        unmuted_child_track_count,
        copied_send_count,
        copied_insert_count,
        source_muted_after,
    };

    let undo_snapshot = ExplodeUndoSnapshot {
        source_track_id: source.track_id,
        source_was_muted: source.muted,
        source_lane_mutes,
        created_track_ids,
        created_clip_ids,
    };

    Ok(ExplodeExecutionPlan {
        source_track_id: source.track_id,
        source_post_state,
        child_tracks,
        summary,
        undo_snapshot,
    })
}

pub fn verify_undo_restoration(source: &SourceTrackSpec, undo: &ExplodeUndoSnapshot) -> bool {
    if source.track_id != undo.source_track_id {
        return false;
    }
    if source.muted != undo.source_was_muted {
        return false;
    }
    if source.lanes.len() != undo.source_lane_mutes.len() {
        return false;
    }
    for (lane_id, expected_muted) in &undo.source_lane_mutes {
        match source.lanes.get(lane_id) {
            Some(lane) if lane.muted == *expected_muted => {}
            _ => return false,
        }
    }
    true
}

fn fnv_write_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

pub fn compute_plan_digest(plan: &ExplodeExecutionPlan) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv_write_u64(&mut hash, plan.source_track_id.0);
    fnv_write_u64(&mut hash, u64::from(plan.source_post_state.muted));
    fnv_write_u64(&mut hash, u64::from(plan.source_post_state.archived));
    fnv_write_u64(&mut hash, plan.child_tracks.len() as u64);
    for child in &plan.child_tracks {
        fnv_write_u64(&mut hash, child.track_id.0);
        fnv_write_u64(&mut hash, child.source_lane_id.0);
        fnv_write_u64(&mut hash, u64::from(child.muted));
        fnv_write_u64(&mut hash, child.routing.sends.len() as u64);
        fnv_write_u64(&mut hash, child.routing.inserts.len() as u64);
        for byte in child.name.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for clip in child.clips.values() {
            fnv_write_u64(&mut hash, clip.clip_id.0);
            fnv_write_u64(&mut hash, clip.start_tick);
            fnv_write_u64(&mut hash, clip.end_tick);
            fnv_write_u64(&mut hash, clip.source_offset_frames);
            fnv_write_u64(&mut hash, u64::from(clip.muted));
        }
    }
    hash
}

#[cfg(test)]
mod tests;
