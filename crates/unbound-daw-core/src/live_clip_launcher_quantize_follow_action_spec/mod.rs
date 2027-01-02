use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const TICKS_PER_BEAT: u64 = 960;
const SPLITMIX_INCREMENT: u64 = 0x9E37_79B9_7F4A_7C15;
const SPLITMIX_MUL_A: u64 = 0xBF58_476D_1CE4_E5B9;
const SPLITMIX_MUL_B: u64 = 0x94D0_49BB_1331_11EB;

pub fn ticks_per_beat() -> u64 {
    TICKS_PER_BEAT
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub beats_per_bar: u8,
    pub beat_unit: u8,
}

impl TimeSignature {
    pub fn new(beats_per_bar: u8, beat_unit: u8) -> Result<Self, ClipLauncherSpecError> {
        if beats_per_bar == 0 || beats_per_bar > 16 {
            return Err(ClipLauncherSpecError::InvalidTimeSignature {
                beats_per_bar,
                beat_unit,
            });
        }
        let valid_unit = matches!(beat_unit, 1 | 2 | 4 | 8 | 16);
        if !valid_unit {
            return Err(ClipLauncherSpecError::InvalidTimeSignature {
                beats_per_bar,
                beat_unit,
            });
        }
        Ok(Self {
            beats_per_bar,
            beat_unit,
        })
    }

    pub fn four_four() -> Self {
        Self {
            beats_per_bar: 4,
            beat_unit: 4,
        }
    }

    pub fn beat_ticks(self) -> u64 {
        (TICKS_PER_BEAT * 4) / u64::from(self.beat_unit)
    }

    pub fn bar_ticks(self) -> u64 {
        self.beat_ticks()
            .saturating_mul(u64::from(self.beats_per_bar))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaunchQuantization {
    Global,
    None,
    SixteenthBeat,
    EighthBeat,
    QuarterBeat,
    HalfBeat,
    OneBeat,
    TwoBeats,
    OneBar,
    TwoBars,
    FourBars,
    EightBars,
}

impl LaunchQuantization {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Global => "跟随全局量化",
            Self::None => "立即起播（无量化）",
            Self::SixteenthBeat => "1/16 拍",
            Self::EighthBeat => "1/8 拍",
            Self::QuarterBeat => "1/4 拍",
            Self::HalfBeat => "1/2 拍",
            Self::OneBeat => "1 拍",
            Self::TwoBeats => "2 拍",
            Self::OneBar => "1 小节",
            Self::TwoBars => "2 小节",
            Self::FourBars => "4 小节",
            Self::EightBars => "8 小节",
        }
    }

    pub fn interval_ticks(self, sig: TimeSignature) -> Result<u64, ClipLauncherSpecError> {
        let beat = sig.beat_ticks();
        let bar = sig.bar_ticks();
        match self {
            Self::Global => Err(ClipLauncherSpecError::UnresolvedGlobalQuantization),
            Self::None => Ok(0),
            Self::SixteenthBeat => Ok((beat / 16).max(1)),
            Self::EighthBeat => Ok((beat / 8).max(1)),
            Self::QuarterBeat => Ok((beat / 4).max(1)),
            Self::HalfBeat => Ok((beat / 2).max(1)),
            Self::OneBeat => Ok(beat),
            Self::TwoBeats => beat
                .checked_mul(2)
                .ok_or(ClipLauncherSpecError::TickOverflow),
            Self::OneBar => Ok(bar),
            Self::TwoBars => bar
                .checked_mul(2)
                .ok_or(ClipLauncherSpecError::TickOverflow),
            Self::FourBars => bar
                .checked_mul(4)
                .ok_or(ClipLauncherSpecError::TickOverflow),
            Self::EightBars => bar
                .checked_mul(8)
                .ok_or(ClipLauncherSpecError::TickOverflow),
        }
    }
}

pub fn resolve_launch_quantization(
    global: LaunchQuantization,
    scene_override: LaunchQuantization,
    clip_override: LaunchQuantization,
) -> Result<LaunchQuantization, ClipLauncherSpecError> {
    if matches!(global, LaunchQuantization::Global) {
        return Err(ClipLauncherSpecError::InvalidGlobalQuantization);
    }
    if !matches!(clip_override, LaunchQuantization::Global) {
        return Ok(clip_override);
    }
    if !matches!(scene_override, LaunchQuantization::Global) {
        return Ok(scene_override);
    }
    Ok(global)
}

pub fn compute_next_launch_tick(
    current_tick: u64,
    quantization: LaunchQuantization,
    sig: TimeSignature,
) -> Result<u64, ClipLauncherSpecError> {
    let interval = quantization.interval_ticks(sig)?;
    if interval == 0 {
        return Ok(current_tick);
    }
    let remainder = current_tick % interval;
    if remainder == 0 {
        Ok(current_tick)
    } else {
        let delta = interval - remainder;
        current_tick
            .checked_add(delta)
            .ok_or(ClipLauncherSpecError::TickOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchMode {
    Trigger,
    Gate,
    Toggle,
    Repeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipPlayState {
    Stopped,
    Queued {
        target_start_tick: u64,
        scheduled_playhead_tick: u64,
    },
    Playing {
        started_at_tick: u64,
        playhead_tick: u64,
        elapsed_ticks: u64,
    },
    Stopping {
        target_stop_tick: u64,
    },
}

impl ClipPlayState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::Queued { .. } => "已排队等待量化起播",
            Self::Playing { .. } => "正在播放",
            Self::Stopping { .. } => "正在等待量化停止",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowActionKind {
    None,
    Next,
    Previous,
    First,
    Last,
    Any,
    Other,
    Stop,
    PlayAgain,
}

impl FollowActionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无后续动作",
            Self::Next => "跳转下一个片段",
            Self::Previous => "跳转上一个片段",
            Self::First => "跳转组内首个片段",
            Self::Last => "跳转组内末尾片段",
            Self::Any => "组内任意片段",
            Self::Other => "组内其他片段",
            Self::Stop => "停止当前轨道",
            Self::PlayAgain => "重新播放当前片段",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowActionBranch {
    None,
    ActionA,
    ActionB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowActionSpec {
    pub trigger_after_ticks: u64,
    pub action_a: FollowActionKind,
    pub weight_a: u16,
    pub action_b: FollowActionKind,
    pub weight_b: u16,
    pub linked_to_clip_length: bool,
}

impl FollowActionSpec {
    pub fn validate(&self) -> Result<(), ClipLauncherSpecError> {
        if self.trigger_after_ticks == 0 {
            return Err(ClipLauncherSpecError::InvalidFollowActionDuration);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionDecision {
    pub branch: FollowActionBranch,
    pub chosen_action: FollowActionKind,
    pub target_scene_index: Option<u32>,
    pub should_stop: bool,
    pub deterministic_roll: u64,
    pub total_weight: u64,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSlotSpec {
    pub track_id: u32,
    pub scene_index: u32,
    pub clip_id: String,
    pub length_ticks: u64,
    pub loop_enabled: bool,
    pub loop_start_ticks: u64,
    pub loop_end_ticks: u64,
    pub quantization: LaunchQuantization,
    pub launch_mode: LaunchMode,
    pub legato_enabled: bool,
    pub follow_action: Option<FollowActionSpec>,
}

impl ClipSlotSpec {
    pub fn validate(&self) -> Result<(), ClipLauncherSpecError> {
        if self.clip_id.trim().is_empty() {
            return Err(ClipLauncherSpecError::EmptyClipIdentifier {
                track_id: self.track_id,
                scene_index: self.scene_index,
            });
        }
        if self.length_ticks == 0 {
            return Err(ClipLauncherSpecError::ZeroClipLength {
                clip_id: self.clip_id.clone(),
            });
        }
        if self.loop_enabled
            && (self.loop_start_ticks >= self.loop_end_ticks
                || self.loop_end_ticks > self.length_ticks)
        {
            return Err(ClipLauncherSpecError::InvalidLoopRange {
                clip_id: self.clip_id.clone(),
                loop_start_ticks: self.loop_start_ticks,
                loop_end_ticks: self.loop_end_ticks,
                length_ticks: self.length_ticks,
            });
        }
        if let Some(follow) = &self.follow_action {
            follow.validate()?;
        }
        Ok(())
    }

    pub fn advance_playhead(&self, current_playhead: u64, delta_ticks: u64) -> (u64, bool) {
        let raw_next = current_playhead.saturating_add(delta_ticks);
        if self.loop_enabled {
            let span = self.loop_end_ticks - self.loop_start_ticks;
            if span == 0 {
                return (self.loop_start_ticks, false);
            }
            if raw_next < self.loop_end_ticks {
                (raw_next, false)
            } else {
                let offset = (raw_next - self.loop_start_ticks) % span;
                (self.loop_start_ticks + offset, false)
            }
        } else if raw_next >= self.length_ticks {
            (self.length_ticks, true)
        } else {
            (raw_next, false)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegatoPhaseCalculation {
    pub outgoing_phase_ticks: u64,
    pub target_playhead_ticks: u64,
    pub wrapped_cycles: u64,
    pub fallback_used: bool,
}

pub fn compute_legato_phase(
    outgoing_spec: Option<&ClipSlotSpec>,
    outgoing_playhead_at_switch: Option<u64>,
    incoming_spec: &ClipSlotSpec,
) -> LegatoPhaseCalculation {
    if !incoming_spec.legato_enabled {
        return LegatoPhaseCalculation {
            outgoing_phase_ticks: 0,
            target_playhead_ticks: 0,
            wrapped_cycles: 0,
            fallback_used: false,
        };
    }
    let Some(source_phase) = outgoing_playhead_at_switch else {
        return LegatoPhaseCalculation {
            outgoing_phase_ticks: 0,
            target_playhead_ticks: 0,
            wrapped_cycles: 0,
            fallback_used: true,
        };
    };
    let normalized_source = match outgoing_spec {
        Some(spec) if spec.loop_enabled && spec.loop_end_ticks > spec.loop_start_ticks => {
            let span = spec.loop_end_ticks - spec.loop_start_ticks;
            if source_phase >= spec.loop_start_ticks {
                (source_phase - spec.loop_start_ticks) % span
            } else {
                source_phase % span
            }
        }
        Some(spec) if spec.length_ticks > 0 => source_phase % spec.length_ticks,
        _ => source_phase,
    };

    if incoming_spec.loop_enabled && incoming_spec.loop_end_ticks > incoming_spec.loop_start_ticks {
        let span = incoming_spec.loop_end_ticks - incoming_spec.loop_start_ticks;
        let wrapped_cycles = normalized_source / span;
        let offset = normalized_source % span;
        LegatoPhaseCalculation {
            outgoing_phase_ticks: normalized_source,
            target_playhead_ticks: incoming_spec.loop_start_ticks + offset,
            wrapped_cycles,
            fallback_used: false,
        }
    } else {
        let wrapped_cycles = normalized_source / incoming_spec.length_ticks;
        let offset = normalized_source % incoming_spec.length_ticks;
        LegatoPhaseCalculation {
            outgoing_phase_ticks: normalized_source,
            target_playhead_ticks: offset,
            wrapped_cycles,
            fallback_used: false,
        }
    }
}

fn splitmix64_mix(seed: u64, a: u64, b: u64, c: u64) -> u64 {
    let mut z = seed
        .wrapping_add(a.wrapping_mul(SPLITMIX_INCREMENT))
        .wrapping_add(b.wrapping_mul(SPLITMIX_MUL_A))
        .wrapping_add(c.wrapping_mul(SPLITMIX_MUL_B));
    z = (z ^ (z >> 30)).wrapping_mul(SPLITMIX_MUL_A);
    z = (z ^ (z >> 27)).wrapping_mul(SPLITMIX_MUL_B);
    z ^ (z >> 31)
}

pub fn contiguous_clip_group(occupied_scenes: &BTreeSet<u32>, current_scene: u32) -> Vec<u32> {
    if !occupied_scenes.contains(&current_scene) {
        return Vec::new();
    }
    let mut start = current_scene;
    while start > 0 && occupied_scenes.contains(&(start - 1)) {
        start -= 1;
    }
    let mut end = current_scene;
    while let Some(next_scene) = end.checked_add(1) {
        if occupied_scenes.contains(&next_scene) {
            end = next_scene;
        } else {
            break;
        }
    }
    (start..=end).collect()
}

pub fn evaluate_follow_action(
    spec: &FollowActionSpec,
    occupied_scenes: &BTreeSet<u32>,
    track_id: u32,
    current_scene: u32,
    cycle_index: u64,
    deterministic_seed: u64,
) -> Result<FollowActionDecision, ClipLauncherSpecError> {
    spec.validate()?;
    let total_weight = u64::from(spec.weight_a) + u64::from(spec.weight_b);
    if total_weight == 0 {
        return Ok(FollowActionDecision {
            branch: FollowActionBranch::None,
            chosen_action: FollowActionKind::None,
            target_scene_index: None,
            should_stop: false,
            deterministic_roll: 0,
            total_weight: 0,
            diagnostic_zh: format!(
                "轨道 {} 场景 {} 的 Follow Action 双路权重均为 0，保持当前状态不跳转。",
                track_id, current_scene
            ),
        });
    }

    let branch_hash = splitmix64_mix(
        deterministic_seed,
        u64::from(track_id),
        u64::from(current_scene),
        cycle_index,
    );
    let roll = branch_hash % total_weight;
    let (branch, chosen_action) = if roll < u64::from(spec.weight_a) {
        (FollowActionBranch::ActionA, spec.action_a)
    } else {
        (FollowActionBranch::ActionB, spec.action_b)
    };

    let group = contiguous_clip_group(occupied_scenes, current_scene);
    let current_pos = group.iter().position(|&s| s == current_scene);
    let pick_hash = splitmix64_mix(
        deterministic_seed ^ SPLITMIX_INCREMENT,
        u64::from(track_id),
        u64::from(current_scene),
        cycle_index.wrapping_add(1),
    );

    let (target_scene_index, should_stop) = match chosen_action {
        FollowActionKind::None => (None, false),
        FollowActionKind::Stop => (None, true),
        FollowActionKind::PlayAgain => (Some(current_scene), false),
        FollowActionKind::First => (group.first().copied(), false),
        FollowActionKind::Last => (group.last().copied(), false),
        FollowActionKind::Next => match current_pos {
            Some(pos) if !group.is_empty() => {
                let next_pos = (pos + 1) % group.len();
                (Some(group[next_pos]), false)
            }
            _ => (None, false),
        },
        FollowActionKind::Previous => match current_pos {
            Some(pos) if !group.is_empty() => {
                let prev_pos = if pos == 0 { group.len() - 1 } else { pos - 1 };
                (Some(group[prev_pos]), false)
            }
            _ => (None, false),
        },
        FollowActionKind::Any => {
            if group.is_empty() {
                (None, false)
            } else {
                let idx = (pick_hash as usize) % group.len();
                (Some(group[idx]), false)
            }
        }
        FollowActionKind::Other => {
            let others: Vec<u32> = group
                .iter()
                .copied()
                .filter(|&s| s != current_scene)
                .collect();
            if others.is_empty() {
                (None, false)
            } else {
                let idx = (pick_hash as usize) % others.len();
                (Some(others[idx]), false)
            }
        }
    };

    let diagnostic_zh = match (should_stop, target_scene_index) {
        (true, _) => format!(
            "轨道 {} 场景 {} 命中 Follow Action（{}，掷骰 {}/{}），执行停止轨道。",
            track_id,
            current_scene,
            chosen_action.label_zh(),
            roll,
            total_weight
        ),
        (false, Some(target)) => format!(
            "轨道 {} 场景 {} 命中 Follow Action（{}，掷骰 {}/{}），确定性跳转至场景 {}。",
            track_id,
            current_scene,
            chosen_action.label_zh(),
            roll,
            total_weight,
            target
        ),
        (false, None) => format!(
            "轨道 {} 场景 {} 命中 Follow Action（{}，掷骰 {}/{}），无可切换目标片段。",
            track_id,
            current_scene,
            chosen_action.label_zh(),
            roll,
            total_weight
        ),
    };

    Ok(FollowActionDecision {
        branch,
        chosen_action,
        target_scene_index,
        should_stop,
        deterministic_roll: roll,
        total_weight,
        diagnostic_zh,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneSpec {
    pub scene_index: u32,
    pub name: String,
    pub override_quantization: LaunchQuantization,
    pub tempo_bpm: Option<u32>,
    pub time_signature: Option<TimeSignature>,
    pub stop_empty_slots: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackSceneActionKind {
    LaunchClip,
    StopTrack,
    KeepEmptyUnchanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackLaunchSyncEntry {
    pub track_id: u32,
    pub action: TrackSceneActionKind,
    pub clip_id: Option<String>,
    pub effective_quantization: LaunchQuantization,
    pub target_tick: Option<u64>,
    pub legato_active: bool,
    pub note_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneSyncStatus {
    AllAligned,
    StaggeredByClipOverride,
    EmptyScene,
}

impl SceneSyncStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AllAligned => "全轨同步对齐",
            Self::StaggeredByClipOverride => "存在片段级量化错峰起播",
            Self::EmptyScene => "空场景（无触发片段）",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneLaunchSyncReport {
    pub scene_index: u32,
    pub scene_name: String,
    pub trigger_tick: u64,
    pub status: SceneSyncStatus,
    pub min_launch_tick: Option<u64>,
    pub max_launch_tick: Option<u64>,
    pub max_skew_ticks: u64,
    pub aligned_track_count: usize,
    pub staggered_track_count: usize,
    pub stopped_track_count: usize,
    pub entries: Vec<TrackLaunchSyncEntry>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchAuditEvent {
    ClipQueued {
        track_id: u32,
        scene_index: u32,
        clip_id: String,
        target_start_tick: u64,
        quantization: LaunchQuantization,
        message_zh: String,
    },
    ClipStarted {
        track_id: u32,
        scene_index: u32,
        clip_id: String,
        started_at_tick: u64,
        playhead_tick: u64,
        legato_applied: bool,
        message_zh: String,
    },
    ClipStoppingQueued {
        track_id: u32,
        scene_index: u32,
        target_stop_tick: u64,
        message_zh: String,
    },
    ClipStopped {
        track_id: u32,
        scene_index: u32,
        stopped_at_tick: u64,
        message_zh: String,
    },
    FollowActionTriggered {
        track_id: u32,
        from_scene_index: u32,
        decision: FollowActionDecision,
    },
    SceneTriggered {
        scene_index: u32,
        trigger_tick: u64,
        status: SceneSyncStatus,
        max_skew_ticks: u64,
        message_zh: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipLauncherSpecError {
    InvalidTimeSignature {
        beats_per_bar: u8,
        beat_unit: u8,
    },
    InvalidGlobalQuantization,
    UnresolvedGlobalQuantization,
    TickOverflow,
    EmptyClipIdentifier {
        track_id: u32,
        scene_index: u32,
    },
    ZeroClipLength {
        clip_id: String,
    },
    InvalidLoopRange {
        clip_id: String,
        loop_start_ticks: u64,
        loop_end_ticks: u64,
        length_ticks: u64,
    },
    InvalidFollowActionDuration,
    TrackNotFound {
        track_id: u32,
    },
    ClipSlotNotFound {
        track_id: u32,
        scene_index: u32,
    },
    SceneNotFound {
        scene_index: u32,
    },
    NonMonotonicTransport {
        current_tick: u64,
        requested_tick: u64,
    },
}

impl fmt::Display for ClipLauncherSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeSignature {
                beats_per_bar,
                beat_unit,
            } => write!(
                f,
                "非法拍号 {}/{}：每小节拍数须在 1..=16 之间，拍单位须为 1/2/4/8/16。",
                beats_per_bar, beat_unit
            ),
            Self::InvalidGlobalQuantization => {
                write!(f, "全局起播量化不能设置为“跟随全局量化”，请指定具体网格。")
            }
            Self::UnresolvedGlobalQuantization => {
                write!(f, "量化网格尚未解析为具体拍数或小节，无法计算量化间隔。")
            }
            Self::TickOverflow => write!(f, "量化节拍刻度计算发生整数溢出。"),
            Self::EmptyClipIdentifier {
                track_id,
                scene_index,
            } => write!(
                f,
                "轨道 {} 场景 {} 的片段标识不能为空。",
                track_id, scene_index
            ),
            Self::ZeroClipLength { clip_id } => {
                write!(f, "片段“{}”的长度必须大于 0 刻度。", clip_id)
            }
            Self::InvalidLoopRange {
                clip_id,
                loop_start_ticks,
                loop_end_ticks,
                length_ticks,
            } => write!(
                f,
                "片段“{}”循环区间 [{}, {}) 非法，须满足起点小于终点且终点不超过总长 {}。",
                clip_id, loop_start_ticks, loop_end_ticks, length_ticks
            ),
            Self::InvalidFollowActionDuration => {
                write!(f, "Follow Action 触发时长必须大于 0 刻度。")
            }
            Self::TrackNotFound { track_id } => write!(f, "未找到编号为 {} 的轨道。", track_id),
            Self::ClipSlotNotFound {
                track_id,
                scene_index,
            } => write!(
                f,
                "轨道 {} 的场景 {} 槽位中不存在已注册片段。",
                track_id, scene_index
            ),
            Self::SceneNotFound { scene_index } => {
                write!(f, "未找到编号为 {} 的场景行。", scene_index)
            }
            Self::NonMonotonicTransport {
                current_tick,
                requested_tick,
            } => write!(
                f,
                "走带刻度不可回退：当前刻度 {}，请求推进至 {}。",
                current_tick, requested_tick
            ),
        }
    }
}

impl std::error::Error for ClipLauncherSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackLauncherState {
    pub track_id: u32,
    pub track_name: String,
    pub slots: BTreeMap<u32, ClipSlotSpec>,
    pub slot_states: BTreeMap<u32, ClipPlayState>,
    pub active_scene: Option<u32>,
    pub queued_scene: Option<u32>,
    pub follow_action_cycle: u64,
    pub repeat_held_scene: Option<u32>,
}

impl TrackLauncherState {
    pub fn new(track_id: u32, track_name: impl Into<String>) -> Self {
        Self {
            track_id,
            track_name: track_name.into(),
            slots: BTreeMap::new(),
            slot_states: BTreeMap::new(),
            active_scene: None,
            queued_scene: None,
            follow_action_cycle: 0,
            repeat_held_scene: None,
        }
    }

    pub fn occupied_scenes(&self) -> BTreeSet<u32> {
        self.slots.keys().copied().collect()
    }

    pub fn state_of(&self, scene_index: u32) -> ClipPlayState {
        self.slot_states
            .get(&scene_index)
            .copied()
            .unwrap_or(ClipPlayState::Stopped)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipLauncherEngine {
    pub global_quantization: LaunchQuantization,
    pub time_signature: TimeSignature,
    pub current_tick: u64,
    pub deterministic_seed: u64,
    pub tracks: BTreeMap<u32, TrackLauncherState>,
    pub scenes: BTreeMap<u32, SceneSpec>,
    pub audit_log: Vec<LaunchAuditEvent>,
}

impl ClipLauncherEngine {
    pub fn new(
        global_quantization: LaunchQuantization,
        time_signature: TimeSignature,
        deterministic_seed: u64,
    ) -> Result<Self, ClipLauncherSpecError> {
        if matches!(global_quantization, LaunchQuantization::Global) {
            return Err(ClipLauncherSpecError::InvalidGlobalQuantization);
        }
        Ok(Self {
            global_quantization,
            time_signature,
            current_tick: 0,
            deterministic_seed,
            tracks: BTreeMap::new(),
            scenes: BTreeMap::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn set_global_quantization(
        &mut self,
        quantization: LaunchQuantization,
    ) -> Result<(), ClipLauncherSpecError> {
        if matches!(quantization, LaunchQuantization::Global) {
            return Err(ClipLauncherSpecError::InvalidGlobalQuantization);
        }
        self.global_quantization = quantization;
        Ok(())
    }

    pub fn register_track(&mut self, track_id: u32, track_name: impl Into<String>) {
        self.tracks
            .entry(track_id)
            .or_insert_with(|| TrackLauncherState::new(track_id, track_name));
    }

    pub fn upsert_clip(&mut self, spec: ClipSlotSpec) -> Result<(), ClipLauncherSpecError> {
        spec.validate()?;
        let track =
            self.tracks
                .get_mut(&spec.track_id)
                .ok_or(ClipLauncherSpecError::TrackNotFound {
                    track_id: spec.track_id,
                })?;
        let scene_index = spec.scene_index;
        track.slots.insert(scene_index, spec);
        track
            .slot_states
            .entry(scene_index)
            .or_insert(ClipPlayState::Stopped);
        Ok(())
    }

    pub fn upsert_scene(&mut self, scene: SceneSpec) {
        self.scenes.insert(scene.scene_index, scene);
    }

    pub fn trigger_clip(
        &mut self,
        track_id: u32,
        scene_index: u32,
        trigger_tick: u64,
    ) -> Result<Vec<LaunchAuditEvent>, ClipLauncherSpecError> {
        if trigger_tick < self.current_tick {
            return Err(ClipLauncherSpecError::NonMonotonicTransport {
                current_tick: self.current_tick,
                requested_tick: trigger_tick,
            });
        }
        if trigger_tick > self.current_tick {
            self.advance_transport(trigger_tick)?;
        }
        let scene_quant = self
            .scenes
            .get(&scene_index)
            .map(|s| s.override_quantization)
            .unwrap_or(LaunchQuantization::Global);
        let events = self.trigger_clip_internal(track_id, scene_index, scene_quant)?;
        self.audit_log.extend(events.clone());
        Ok(events)
    }

    fn trigger_clip_internal(
        &mut self,
        track_id: u32,
        scene_index: u32,
        scene_override: LaunchQuantization,
    ) -> Result<Vec<LaunchAuditEvent>, ClipLauncherSpecError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(ClipLauncherSpecError::TrackNotFound { track_id })?;
        let clip_spec = track
            .slots
            .get(&scene_index)
            .ok_or(ClipLauncherSpecError::ClipSlotNotFound {
                track_id,
                scene_index,
            })?
            .clone();
        let current_state = track.state_of(scene_index);
        let effective_quant = resolve_launch_quantization(
            self.global_quantization,
            scene_override,
            clip_spec.quantization,
        )?;
        let target_tick =
            compute_next_launch_tick(self.current_tick, effective_quant, self.time_signature)?;

        if matches!(clip_spec.launch_mode, LaunchMode::Toggle) {
            match current_state {
                ClipPlayState::Playing { .. } => {
                    return self.queue_stop_internal(track_id, target_tick);
                }
                ClipPlayState::Queued { .. } => {
                    if let Some(track_mut) = self.tracks.get_mut(&track_id) {
                        track_mut
                            .slot_states
                            .insert(scene_index, ClipPlayState::Stopped);
                        if track_mut.queued_scene == Some(scene_index) {
                            track_mut.queued_scene = None;
                        }
                    }
                    let event = LaunchAuditEvent::ClipStopped {
                        track_id,
                        scene_index,
                        stopped_at_tick: self.current_tick,
                        message_zh: format!(
                            "轨道 {} 场景 {} 在 Toggle 模式下取消排队并停止。",
                            track_id, scene_index
                        ),
                    };
                    return Ok(vec![event]);
                }
                ClipPlayState::Stopped | ClipPlayState::Stopping { .. } => {}
            }
        }

        let legato_playhead = self.predict_legato_playhead(track_id, &clip_spec, target_tick);
        let mut produced = Vec::new();

        if let Some(track_mut) = self.tracks.get_mut(&track_id) {
            if let Some(prev_queued) = track_mut.queued_scene
                && prev_queued != scene_index
            {
                track_mut
                    .slot_states
                    .insert(prev_queued, ClipPlayState::Stopped);
            }
            if matches!(clip_spec.launch_mode, LaunchMode::Repeat) {
                track_mut.repeat_held_scene = Some(scene_index);
            } else {
                track_mut.repeat_held_scene = None;
            }
            track_mut.queued_scene = Some(scene_index);
            track_mut.slot_states.insert(
                scene_index,
                ClipPlayState::Queued {
                    target_start_tick: target_tick,
                    scheduled_playhead_tick: legato_playhead.target_playhead_ticks,
                },
            );
        }

        produced.push(LaunchAuditEvent::ClipQueued {
            track_id,
            scene_index,
            clip_id: clip_spec.clip_id.clone(),
            target_start_tick: target_tick,
            quantization: effective_quant,
            message_zh: format!(
                "轨道 {} 片段“{}”已按{}排队，目标起播刻度 {}。",
                track_id,
                clip_spec.clip_id,
                effective_quant.label_zh(),
                target_tick
            ),
        });

        if target_tick == self.current_tick {
            let started = self.activate_queued_clip_on_track(track_id, self.current_tick);
            produced.extend(started);
        }

        Ok(produced)
    }

    pub fn release_clip_gate(
        &mut self,
        track_id: u32,
        scene_index: u32,
        release_tick: u64,
    ) -> Result<Vec<LaunchAuditEvent>, ClipLauncherSpecError> {
        if release_tick < self.current_tick {
            return Err(ClipLauncherSpecError::NonMonotonicTransport {
                current_tick: self.current_tick,
                requested_tick: release_tick,
            });
        }
        if release_tick > self.current_tick {
            self.advance_transport(release_tick)?;
        }
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(ClipLauncherSpecError::TrackNotFound { track_id })?;
        let clip_spec = track
            .slots
            .get(&scene_index)
            .ok_or(ClipLauncherSpecError::ClipSlotNotFound {
                track_id,
                scene_index,
            })?
            .clone();

        if let Some(track_mut) = self.tracks.get_mut(&track_id)
            && track_mut.repeat_held_scene == Some(scene_index)
        {
            track_mut.repeat_held_scene = None;
        }

        if !matches!(clip_spec.launch_mode, LaunchMode::Gate) {
            return Ok(Vec::new());
        }

        let effective_quant = resolve_launch_quantization(
            self.global_quantization,
            LaunchQuantization::Global,
            clip_spec.quantization,
        )?;
        let target_stop =
            compute_next_launch_tick(self.current_tick, effective_quant, self.time_signature)?;
        let events = self.queue_stop_internal(track_id, target_stop)?;
        self.audit_log.extend(events.clone());
        Ok(events)
    }

    pub fn stop_track(
        &mut self,
        track_id: u32,
        request_tick: u64,
    ) -> Result<Vec<LaunchAuditEvent>, ClipLauncherSpecError> {
        if request_tick < self.current_tick {
            return Err(ClipLauncherSpecError::NonMonotonicTransport {
                current_tick: self.current_tick,
                requested_tick: request_tick,
            });
        }
        if request_tick > self.current_tick {
            self.advance_transport(request_tick)?;
        }
        let target_stop = compute_next_launch_tick(
            self.current_tick,
            self.global_quantization,
            self.time_signature,
        )?;
        let events = self.queue_stop_internal(track_id, target_stop)?;
        self.audit_log.extend(events.clone());
        Ok(events)
    }

    fn queue_stop_internal(
        &mut self,
        track_id: u32,
        target_stop_tick: u64,
    ) -> Result<Vec<LaunchAuditEvent>, ClipLauncherSpecError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(ClipLauncherSpecError::TrackNotFound { track_id })?;
        let mut events = Vec::new();
        track.repeat_held_scene = None;
        if let Some(queued_idx) = track.queued_scene.take() {
            track.slot_states.insert(queued_idx, ClipPlayState::Stopped);
        }
        let Some(active_idx) = track.active_scene else {
            return Ok(events);
        };
        if target_stop_tick <= self.current_tick {
            track.active_scene = None;
            track.slot_states.insert(active_idx, ClipPlayState::Stopped);
            events.push(LaunchAuditEvent::ClipStopped {
                track_id,
                scene_index: active_idx,
                stopped_at_tick: self.current_tick,
                message_zh: format!("轨道 {} 场景 {} 已立即停止。", track_id, active_idx),
            });
        } else {
            track
                .slot_states
                .insert(active_idx, ClipPlayState::Stopping { target_stop_tick });
            events.push(LaunchAuditEvent::ClipStoppingQueued {
                track_id,
                scene_index: active_idx,
                target_stop_tick,
                message_zh: format!(
                    "轨道 {} 场景 {} 已排队停止，目标停止刻度 {}。",
                    track_id, active_idx, target_stop_tick
                ),
            });
        }
        Ok(events)
    }

    fn predict_legato_playhead(
        &self,
        track_id: u32,
        incoming_spec: &ClipSlotSpec,
        target_start_tick: u64,
    ) -> LegatoPhaseCalculation {
        let Some(track) = self.tracks.get(&track_id) else {
            return compute_legato_phase(None, None, incoming_spec);
        };
        let Some(active_scene) = track.active_scene else {
            return compute_legato_phase(None, None, incoming_spec);
        };
        let outgoing_spec = track.slots.get(&active_scene);
        let outgoing_playhead = match track.state_of(active_scene) {
            ClipPlayState::Playing { playhead_tick, .. } => {
                let delta = target_start_tick.saturating_sub(self.current_tick);
                match outgoing_spec {
                    Some(spec) => Some(spec.advance_playhead(playhead_tick, delta).0),
                    None => Some(playhead_tick.saturating_add(delta)),
                }
            }
            _ => None,
        };
        compute_legato_phase(outgoing_spec, outgoing_playhead, incoming_spec)
    }

    fn activate_queued_clip_on_track(
        &mut self,
        track_id: u32,
        at_tick: u64,
    ) -> Vec<LaunchAuditEvent> {
        let mut events = Vec::new();
        let Some(queued_scene) = self.tracks.get(&track_id).and_then(|t| t.queued_scene) else {
            return events;
        };
        let (target_start_tick, clip_spec) = match self.tracks.get(&track_id) {
            Some(track) => match (track.state_of(queued_scene), track.slots.get(&queued_scene)) {
                (
                    ClipPlayState::Queued {
                        target_start_tick, ..
                    },
                    Some(spec),
                ) => (target_start_tick, spec.clone()),
                _ => return events,
            },
            None => return events,
        };
        if target_start_tick > at_tick {
            return events;
        }

        let legato = self.predict_legato_playhead(track_id, &clip_spec, at_tick);
        let legato_applied = clip_spec.legato_enabled && !legato.fallback_used;
        let start_playhead = legato.target_playhead_ticks;

        if let Some(track) = self.tracks.get_mut(&track_id) {
            if let Some(prev_active) = track.active_scene
                && prev_active != queued_scene
            {
                track
                    .slot_states
                    .insert(prev_active, ClipPlayState::Stopped);
                events.push(LaunchAuditEvent::ClipStopped {
                    track_id,
                    scene_index: prev_active,
                    stopped_at_tick: at_tick,
                    message_zh: format!(
                        "轨道 {} 场景 {} 因新片段切入而停止。",
                        track_id, prev_active
                    ),
                });
            }
            track.queued_scene = None;
            track.active_scene = Some(queued_scene);
            track.slot_states.insert(
                queued_scene,
                ClipPlayState::Playing {
                    started_at_tick: at_tick,
                    playhead_tick: start_playhead,
                    elapsed_ticks: 0,
                },
            );
        }

        events.push(LaunchAuditEvent::ClipStarted {
            track_id,
            scene_index: queued_scene,
            clip_id: clip_spec.clip_id.clone(),
            started_at_tick: at_tick,
            playhead_tick: start_playhead,
            legato_applied,
            message_zh: if legato_applied {
                format!(
                    "轨道 {} 片段“{}”在刻度 {} 以 Legato 模式续播，初始相位刻度 {}。",
                    track_id, clip_spec.clip_id, at_tick, start_playhead
                )
            } else {
                format!(
                    "轨道 {} 片段“{}”在刻度 {} 起播，初始相位刻度 {}。",
                    track_id, clip_spec.clip_id, at_tick, start_playhead
                )
            },
        });
        events
    }

    pub fn audit_scene_sync(
        &self,
        scene_index: u32,
        trigger_tick: u64,
    ) -> Result<SceneLaunchSyncReport, ClipLauncherSpecError> {
        let scene = self
            .scenes
            .get(&scene_index)
            .ok_or(ClipLauncherSpecError::SceneNotFound { scene_index })?;
        let sig = scene.time_signature.unwrap_or(self.time_signature);

        let mut entries = Vec::new();
        let mut launch_ticks = Vec::new();
        let mut stopped_track_count = 0usize;

        for (&track_id, track) in &self.tracks {
            if let Some(clip) = track.slots.get(&scene_index) {
                let effective_quant = resolve_launch_quantization(
                    self.global_quantization,
                    scene.override_quantization,
                    clip.quantization,
                )?;
                let target_tick = compute_next_launch_tick(trigger_tick, effective_quant, sig)?;
                let legato_active = clip.legato_enabled && track.active_scene.is_some();
                launch_ticks.push(target_tick);
                entries.push(TrackLaunchSyncEntry {
                    track_id,
                    action: TrackSceneActionKind::LaunchClip,
                    clip_id: Some(clip.clip_id.clone()),
                    effective_quantization: effective_quant,
                    target_tick: Some(target_tick),
                    legato_active,
                    note_zh: format!(
                        "轨道 {} 片段“{}”按{}起播于刻度 {}。",
                        track_id,
                        clip.clip_id,
                        effective_quant.label_zh(),
                        target_tick
                    ),
                });
            } else if scene.stop_empty_slots && track.active_scene.is_some() {
                let effective_quant = resolve_launch_quantization(
                    self.global_quantization,
                    scene.override_quantization,
                    LaunchQuantization::Global,
                )?;
                let target_tick = compute_next_launch_tick(trigger_tick, effective_quant, sig)?;
                stopped_track_count += 1;
                entries.push(TrackLaunchSyncEntry {
                    track_id,
                    action: TrackSceneActionKind::StopTrack,
                    clip_id: None,
                    effective_quantization: effective_quant,
                    target_tick: Some(target_tick),
                    legato_active: false,
                    note_zh: format!(
                        "轨道 {} 该场景为空，按{}于刻度 {} 停止当前播放。",
                        track_id,
                        effective_quant.label_zh(),
                        target_tick
                    ),
                });
            } else {
                let effective_quant = resolve_launch_quantization(
                    self.global_quantization,
                    scene.override_quantization,
                    LaunchQuantization::Global,
                )?;
                entries.push(TrackLaunchSyncEntry {
                    track_id,
                    action: TrackSceneActionKind::KeepEmptyUnchanged,
                    clip_id: None,
                    effective_quantization: effective_quant,
                    target_tick: None,
                    legato_active: false,
                    note_zh: format!("轨道 {} 该场景为空且保持当前状态不变。", track_id),
                });
            }
        }

        let min_launch_tick = launch_ticks.iter().copied().min();
        let max_launch_tick = launch_ticks.iter().copied().max();
        let (status, max_skew_ticks, aligned_track_count, staggered_track_count) =
            match (min_launch_tick, max_launch_tick) {
                (Some(min_t), Some(max_t)) => {
                    let skew = max_t - min_t;
                    let aligned = launch_ticks.iter().filter(|&&t| t == min_t).count();
                    let staggered = launch_ticks.len().saturating_sub(aligned);
                    if skew == 0 {
                        (SceneSyncStatus::AllAligned, 0, aligned, 0)
                    } else {
                        (
                            SceneSyncStatus::StaggeredByClipOverride,
                            skew,
                            aligned,
                            staggered,
                        )
                    }
                }
                _ => (SceneSyncStatus::EmptyScene, 0, 0, 0),
            };

        let summary_zh = match status {
            SceneSyncStatus::AllAligned => format!(
                "场景 {}“{}”全轨同步对齐：{} 条触发轨道均在刻度 {} 同步起播，停止 {} 条空槽轨道。",
                scene_index,
                scene.name,
                aligned_track_count,
                min_launch_tick.unwrap_or(trigger_tick),
                stopped_track_count
            ),
            SceneSyncStatus::StaggeredByClipOverride => format!(
                "场景 {}“{}”存在片段级量化错峰：基准刻度 {}，最晚刻度 {}，最大偏移 {} 刻度（对齐 {} 轨，错峰 {} 轨）。",
                scene_index,
                scene.name,
                min_launch_tick.unwrap_or(trigger_tick),
                max_launch_tick.unwrap_or(trigger_tick),
                max_skew_ticks,
                aligned_track_count,
                staggered_track_count
            ),
            SceneSyncStatus::EmptyScene => format!(
                "场景 {}“{}”无待触发片段，停止 {} 条空槽轨道。",
                scene_index, scene.name, stopped_track_count
            ),
        };

        Ok(SceneLaunchSyncReport {
            scene_index,
            scene_name: scene.name.clone(),
            trigger_tick,
            status,
            min_launch_tick,
            max_launch_tick,
            max_skew_ticks,
            aligned_track_count,
            staggered_track_count,
            stopped_track_count,
            entries,
            summary_zh,
        })
    }

    pub fn trigger_scene(
        &mut self,
        scene_index: u32,
        trigger_tick: u64,
    ) -> Result<SceneLaunchSyncReport, ClipLauncherSpecError> {
        if trigger_tick < self.current_tick {
            return Err(ClipLauncherSpecError::NonMonotonicTransport {
                current_tick: self.current_tick,
                requested_tick: trigger_tick,
            });
        }
        if trigger_tick > self.current_tick {
            self.advance_transport(trigger_tick)?;
        }
        let scene = self
            .scenes
            .get(&scene_index)
            .ok_or(ClipLauncherSpecError::SceneNotFound { scene_index })?
            .clone();
        if let Some(sig) = scene.time_signature {
            self.time_signature = sig;
        }

        let report = self.audit_scene_sync(scene_index, trigger_tick)?;
        let mut events = Vec::new();
        events.push(LaunchAuditEvent::SceneTriggered {
            scene_index,
            trigger_tick,
            status: report.status,
            max_skew_ticks: report.max_skew_ticks,
            message_zh: report.summary_zh.clone(),
        });

        for entry in &report.entries {
            match entry.action {
                TrackSceneActionKind::LaunchClip => {
                    let clip_events = self.trigger_clip_internal(
                        entry.track_id,
                        scene_index,
                        scene.override_quantization,
                    )?;
                    events.extend(clip_events);
                }
                TrackSceneActionKind::StopTrack => {
                    let stop_tick = entry.target_tick.unwrap_or(trigger_tick);
                    let stop_events = self.queue_stop_internal(entry.track_id, stop_tick)?;
                    events.extend(stop_events);
                }
                TrackSceneActionKind::KeepEmptyUnchanged => {}
            }
        }

        self.audit_log.extend(events);
        Ok(report)
    }

    pub fn advance_transport(
        &mut self,
        new_tick: u64,
    ) -> Result<Vec<LaunchAuditEvent>, ClipLauncherSpecError> {
        if new_tick < self.current_tick {
            return Err(ClipLauncherSpecError::NonMonotonicTransport {
                current_tick: self.current_tick,
                requested_tick: new_tick,
            });
        }
        let delta = new_tick - self.current_tick;
        let mut events = Vec::new();
        let track_ids: Vec<u32> = self.tracks.keys().copied().collect();
        let mut follow_triggers: BTreeMap<u32, (u32, FollowActionSpec)> = BTreeMap::new();
        let mut repeat_retriggers: BTreeMap<u32, u32> = BTreeMap::new();

        for &track_id in &track_ids {
            if let Some(track) = self.tracks.get_mut(&track_id)
                && let Some(active_scene) = track.active_scene
            {
                let active_state = track.state_of(active_scene);
                match active_state {
                    ClipPlayState::Stopping { target_stop_tick } => {
                        if target_stop_tick <= new_tick {
                            track.active_scene = None;
                            track
                                .slot_states
                                .insert(active_scene, ClipPlayState::Stopped);
                            events.push(LaunchAuditEvent::ClipStopped {
                                track_id,
                                scene_index: active_scene,
                                stopped_at_tick: target_stop_tick,
                                message_zh: format!(
                                    "轨道 {} 场景 {} 在量化边界刻度 {} 完成停止。",
                                    track_id, active_scene, target_stop_tick
                                ),
                            });
                        }
                    }
                    ClipPlayState::Playing {
                        started_at_tick,
                        playhead_tick,
                        elapsed_ticks,
                    } => {
                        if let Some(spec) = track.slots.get(&active_scene).cloned() {
                            let (next_playhead, ended) =
                                spec.advance_playhead(playhead_tick, delta);
                            let next_elapsed = elapsed_ticks.saturating_add(delta);
                            if ended {
                                track.active_scene = None;
                                track
                                    .slot_states
                                    .insert(active_scene, ClipPlayState::Stopped);
                                events.push(LaunchAuditEvent::ClipStopped {
                                    track_id,
                                    scene_index: active_scene,
                                    stopped_at_tick: new_tick,
                                    message_zh: format!(
                                        "轨道 {} 非循环片段“{}”播毕停止。",
                                        track_id, spec.clip_id
                                    ),
                                });
                            } else {
                                track.slot_states.insert(
                                    active_scene,
                                    ClipPlayState::Playing {
                                        started_at_tick,
                                        playhead_tick: next_playhead,
                                        elapsed_ticks: next_elapsed,
                                    },
                                );
                                if let Some(follow) = spec.follow_action
                                    && next_elapsed >= follow.trigger_after_ticks
                                {
                                    follow_triggers.insert(track_id, (active_scene, follow));
                                }
                                if track.repeat_held_scene == Some(active_scene)
                                    && matches!(spec.launch_mode, LaunchMode::Repeat)
                                {
                                    let effective_quant = resolve_launch_quantization(
                                        self.global_quantization,
                                        LaunchQuantization::Global,
                                        spec.quantization,
                                    )?;
                                    let interval =
                                        effective_quant.interval_ticks(self.time_signature)?;
                                    if interval > 0 && next_elapsed >= interval {
                                        repeat_retriggers.insert(track_id, active_scene);
                                    }
                                }
                            }
                        }
                    }
                    ClipPlayState::Stopped | ClipPlayState::Queued { .. } => {}
                }
            }
        }

        self.current_tick = new_tick;

        for &track_id in &track_ids {
            let activated = self.activate_queued_clip_on_track(track_id, new_tick);
            events.extend(activated);

            if let Some((from_scene, follow_spec)) = follow_triggers.remove(&track_id) {
                let (occupied, cycle) = match self.tracks.get_mut(&track_id) {
                    Some(track) => {
                        let cycle = track.follow_action_cycle;
                        track.follow_action_cycle = cycle.saturating_add(1);
                        (track.occupied_scenes(), cycle)
                    }
                    None => (BTreeSet::new(), 0),
                };
                let decision = evaluate_follow_action(
                    &follow_spec,
                    &occupied,
                    track_id,
                    from_scene,
                    cycle,
                    self.deterministic_seed,
                )?;
                events.push(LaunchAuditEvent::FollowActionTriggered {
                    track_id,
                    from_scene_index: from_scene,
                    decision: decision.clone(),
                });
                if decision.should_stop {
                    let stop_events = self.queue_stop_internal(track_id, new_tick)?;
                    events.extend(stop_events);
                } else if let Some(target_scene) = decision.target_scene_index {
                    let launch_events = self.trigger_clip_internal(
                        track_id,
                        target_scene,
                        LaunchQuantization::None,
                    )?;
                    events.extend(launch_events);
                }
            } else if let Some(repeat_scene) = repeat_retriggers.remove(&track_id) {
                let launch_events =
                    self.trigger_clip_internal(track_id, repeat_scene, LaunchQuantization::None)?;
                events.extend(launch_events);
            }
        }

        self.audit_log.extend(events.clone());
        Ok(events)
    }
}

#[cfg(test)]
mod tests;
