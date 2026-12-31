use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;
const MAX_QUEUE_LIMIT: usize = 256;
const MAX_AUDIT_LIMIT: usize = 512;
const DEFAULT_MAX_PENDING: usize = 64;
const SECONDS_PER_MINUTE: f64 = 60.0;

#[derive(Debug, Clone, PartialEq)]
pub enum SceneLaunchError {
    InvalidTempo {
        bpm: f64,
    },
    InvalidTimeSignature {
        beats_per_bar: u8,
        beat_unit: u8,
    },
    InvalidSampleRate {
        sample_rate: u32,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidQueueCapacity {
        max_pending: usize,
    },
    InvalidSceneId {
        scene_id: u32,
    },
    EmptySceneName {
        scene_id: u32,
    },
    EmptyScene {
        scene_id: u32,
    },
    DuplicateTrackSlot {
        scene_id: u32,
        track_id: u16,
    },
    DuplicateSceneRegistration {
        scene_id: u32,
    },
    UnknownScene {
        scene_id: u32,
    },
    DuplicateRequestId {
        request_id: u64,
    },
    InvalidLaunchTick {
        requested_tick: u64,
        current_tick: u64,
    },
    TrackLocked {
        track_id: u16,
    },
    QueueCapacityExceeded {
        limit: usize,
    },
    InvalidCrossfadeFrames {
        track_id: u16,
        frames: u32,
    },
    InvalidRequestId,
}

impl fmt::Display for SceneLaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTempo { bpm } => {
                write!(
                    f,
                    "速度参数非法：{bpm} BPM，必须为有限数值且位于 {MIN_BPM}..={MAX_BPM} 之间"
                )
            }
            Self::InvalidTimeSignature {
                beats_per_bar,
                beat_unit,
            } => {
                write!(
                    f,
                    "拍号参数非法：{beats_per_bar}/{beat_unit}，分子须大于 0 且分母须为 2 的幂（1..=32）"
                )
            }
            Self::InvalidSampleRate { sample_rate } => {
                write!(
                    f,
                    "采样率参数非法：{sample_rate} Hz，必须位于 8000..=384000 之间"
                )
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符刻度数非法：{ppq}，必须位于 24..=9600 之间")
            }
            Self::InvalidQueueCapacity { max_pending } => {
                write!(
                    f,
                    "待触发队列容量非法：{max_pending}，必须位于 1..={MAX_QUEUE_LIMIT} 之间"
                )
            }
            Self::InvalidSceneId { scene_id } => {
                write!(f, "场景编号非法：{scene_id}，必须大于 0")
            }
            Self::EmptySceneName { scene_id } => {
                write!(f, "场景 {scene_id} 的名称不能为空")
            }
            Self::EmptyScene { scene_id } => {
                write!(f, "场景 {scene_id} 不包含任何可执行的轨道槽位")
            }
            Self::DuplicateTrackSlot { scene_id, track_id } => {
                write!(f, "场景 {scene_id} 中轨道 {track_id} 存在重复槽位定义")
            }
            Self::DuplicateSceneRegistration { scene_id } => {
                write!(f, "场景编号 {scene_id} 已注册，禁止重复注册")
            }
            Self::UnknownScene { scene_id } => {
                write!(f, "未找到场景编号 {scene_id}")
            }
            Self::DuplicateRequestId { request_id } => {
                write!(f, "触发请求编号 {request_id} 已存在于待触发队列中")
            }
            Self::InvalidLaunchTick {
                requested_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "触发时基非法：请求刻度 {requested_tick} 早于当前刻度 {current_tick}"
                )
            }
            Self::TrackLocked { track_id } => {
                write!(f, "轨道 {track_id} 处于锁定状态，拒绝执行场景触发")
            }
            Self::QueueCapacityExceeded { limit } => {
                write!(f, "待触发队列已达到上限 {limit}，拒绝追加新请求")
            }
            Self::InvalidCrossfadeFrames { track_id, frames } => {
                write!(f, "轨道 {track_id} 的交叉淡化采样帧数非法：{frames}")
            }
            Self::InvalidRequestId => write!(f, "触发请求编号非法，必须大于 0"),
        }
    }
}

impl Error for SceneLaunchError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LaunchQuantization {
    None,
    EighthNote,
    QuarterNote,
    HalfNote,
    Bar1,
    Bar2,
    Bar4,
    Bar8,
}

impl LaunchQuantization {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::None => "立即触发",
            Self::EighthNote => "八分音符",
            Self::QuarterNote => "四分音符",
            Self::HalfNote => "二分音符",
            Self::Bar1 => "1 小节",
            Self::Bar2 => "2 小节",
            Self::Bar4 => "4 小节",
            Self::Bar8 => "8 小节",
        }
    }

    pub fn grid_ticks(
        &self,
        ppq: u32,
        beats_per_bar: u8,
        beat_unit: u8,
    ) -> Result<u64, SceneLaunchError> {
        validate_ppq(ppq)?;
        validate_time_signature(beats_per_bar, beat_unit)?;
        let quarter = u64::from(ppq);
        let beat_ticks = (quarter.saturating_mul(4)) / u64::from(beat_unit);
        let bar_ticks = beat_ticks.saturating_mul(u64::from(beats_per_bar));
        let ticks = match self {
            Self::None => 0,
            Self::EighthNote => (quarter / 2).max(1),
            Self::QuarterNote => quarter,
            Self::HalfNote => quarter.saturating_mul(2),
            Self::Bar1 => bar_ticks.max(1),
            Self::Bar2 => bar_ticks.saturating_mul(2).max(1),
            Self::Bar4 => bar_ticks.saturating_mul(4).max(1),
            Self::Bar8 => bar_ticks.saturating_mul(8).max(1),
        };
        Ok(ticks)
    }

    pub fn next_boundary(
        &self,
        current_tick: u64,
        ppq: u32,
        beats_per_bar: u8,
        beat_unit: u8,
    ) -> Result<u64, SceneLaunchError> {
        let grid = self.grid_ticks(ppq, beats_per_bar, beat_unit)?;
        if grid == 0 {
            return Ok(current_tick);
        }
        let remainder = current_tick % grid;
        if remainder == 0 {
            Ok(current_tick)
        } else {
            Ok(current_tick.saturating_add(grid - remainder))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictPolicy {
    LatestWins,
    HighestPriority,
    FirstLocked,
    MergeComplement,
}

impl ConflictPolicy {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::LatestWins => "最新请求优先",
            Self::HighestPriority => "高优先级优先",
            Self::FirstLocked => "先到锁定",
            Self::MergeComplement => "互补合并",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaunchPriority {
    Low = 0,
    Normal = 1,
    High = 2,
    Critical = 3,
}

impl LaunchPriority {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Low => "低",
            Self::Normal => "普通",
            Self::High => "高",
            Self::Critical => "紧急",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchOrigin {
    Manual,
    MidiController,
    FollowAction,
    SetlistCue,
    FailoverRecovery,
}

impl LaunchOrigin {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Manual => "手动触发",
            Self::MidiController => "MIDI 控制器",
            Self::FollowAction => "后续动作",
            Self::SetlistCue => "曲目单提示",
            Self::FailoverRecovery => "热备倒换恢复",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotAction {
    TriggerClip { clip_id: u32 },
    StopClip,
    Continue,
    PassThrough,
}

impl SlotAction {
    pub fn is_mutating(&self) -> bool {
        matches!(self, Self::TriggerClip { .. } | Self::StopClip)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneSlotSpec {
    pub track_id: u16,
    pub action: SlotAction,
    pub locked: bool,
    pub fade_out_frames: u32,
}

impl SceneSlotSpec {
    pub fn new(track_id: u16, action: SlotAction) -> Self {
        Self {
            track_id,
            action,
            locked: false,
            fade_out_frames: 0,
        }
    }

    pub fn with_lock(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    pub fn with_fade_out_frames(mut self, fade_out_frames: u32) -> Self {
        self.fade_out_frames = fade_out_frames;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneSpec {
    pub scene_id: u32,
    pub name: String,
    pub quantization: LaunchQuantization,
    pub priority: LaunchPriority,
    pub slots: Vec<SceneSlotSpec>,
    pub tempo_override_bpm: Option<f64>,
}

impl SceneSpec {
    pub fn validate(&self, max_fade_frames: u32) -> Result<(), SceneLaunchError> {
        if self.scene_id == 0 {
            return Err(SceneLaunchError::InvalidSceneId {
                scene_id: self.scene_id,
            });
        }
        if self.name.trim().is_empty() {
            return Err(SceneLaunchError::EmptySceneName {
                scene_id: self.scene_id,
            });
        }
        if self.slots.is_empty() {
            return Err(SceneLaunchError::EmptyScene {
                scene_id: self.scene_id,
            });
        }
        if let Some(bpm) = self.tempo_override_bpm {
            validate_tempo(bpm)?;
        }
        let mut seen = BTreeSet::new();
        for slot in &self.slots {
            if !seen.insert(slot.track_id) {
                return Err(SceneLaunchError::DuplicateTrackSlot {
                    scene_id: self.scene_id,
                    track_id: slot.track_id,
                });
            }
            if slot.fade_out_frames > max_fade_frames {
                return Err(SceneLaunchError::InvalidCrossfadeFrames {
                    track_id: slot.track_id,
                    frames: slot.fade_out_frames,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportClock {
    pub sample_rate: u32,
    pub ppq: u32,
    pub beats_per_bar: u8,
    pub beat_unit: u8,
    pub bpm: f64,
}

impl TransportClock {
    pub fn new(
        sample_rate: u32,
        ppq: u32,
        beats_per_bar: u8,
        beat_unit: u8,
        bpm: f64,
    ) -> Result<Self, SceneLaunchError> {
        let clock = Self {
            sample_rate,
            ppq,
            beats_per_bar,
            beat_unit,
            bpm,
        };
        clock.validate()?;
        Ok(clock)
    }

    pub fn validate(&self) -> Result<(), SceneLaunchError> {
        if !(8_000..=384_000).contains(&self.sample_rate) {
            return Err(SceneLaunchError::InvalidSampleRate {
                sample_rate: self.sample_rate,
            });
        }
        validate_ppq(self.ppq)?;
        validate_time_signature(self.beats_per_bar, self.beat_unit)?;
        validate_tempo(self.bpm)?;
        Ok(())
    }

    pub fn bar_ticks(&self) -> Result<u64, SceneLaunchError> {
        LaunchQuantization::Bar1.grid_ticks(self.ppq, self.beats_per_bar, self.beat_unit)
    }

    pub fn tick_to_frames(&self, tick: u64) -> u64 {
        let frames_per_quarter = (f64::from(self.sample_rate) * SECONDS_PER_MINUTE) / self.bpm;
        let frames_per_tick = frames_per_quarter / f64::from(self.ppq);
        let raw = (tick as f64) * frames_per_tick;
        if raw <= 0.0 || !raw.is_finite() {
            0
        } else if raw >= (u64::MAX as f64) {
            u64::MAX
        } else {
            raw.round() as u64
        }
    }

    pub fn frames_to_tick(&self, frames: u64) -> u64 {
        let ticks_per_second = (self.bpm / SECONDS_PER_MINUTE) * f64::from(self.ppq);
        let seconds = (frames as f64) / f64::from(self.sample_rate);
        let raw = seconds * ticks_per_second;
        if raw <= 0.0 || !raw.is_finite() {
            0
        } else if raw >= (u64::MAX as f64) {
            u64::MAX
        } else {
            raw.floor() as u64
        }
    }

    pub fn bar_and_beat(&self, tick: u64) -> Result<(u64, u8, u32), SceneLaunchError> {
        let bar_ticks = self.bar_ticks()?;
        let beat_ticks = ((u64::from(self.ppq)).saturating_mul(4)) / u64::from(self.beat_unit);
        let bar = tick / bar_ticks;
        let in_bar = tick % bar_ticks;
        let beat = (in_bar / beat_ticks.max(1)) as u8;
        let remainder = (in_bar % beat_ticks.max(1)) as u32;
        Ok((bar + 1, beat + 1, remainder))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaunchRequest {
    pub request_id: u64,
    pub scene_id: u32,
    pub requested_at_tick: u64,
    pub quantization_override: Option<LaunchQuantization>,
    pub priority_override: Option<LaunchPriority>,
    pub origin: LaunchOrigin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArbitrationOutcome {
    Scheduled,
    ReplacedPrevious { replaced_request_id: u64 },
    RejectedByPolicy { winner_request_id: u64 },
    MergedWith { partner_request_id: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedTrackCommand {
    pub track_id: u16,
    pub action: SlotAction,
    pub execute_at_tick: u64,
    pub execute_at_frame: u64,
    pub fade_out_frames: u32,
    pub source_request_id: u64,
    pub source_scene_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingSceneLaunch {
    pub request_id: u64,
    pub scene_id: u32,
    pub scheduled_tick: u64,
    pub scheduled_frame: u64,
    pub priority: LaunchPriority,
    pub origin: LaunchOrigin,
    pub effective_quantization: LaunchQuantization,
    pub commands: Vec<PlannedTrackCommand>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArbitrationDecision {
    pub outcome: ArbitrationOutcome,
    pub active_launch: Option<PendingSceneLaunch>,
    pub dropped_request_id: Option<u64>,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    pub sequence: u64,
    pub tick: u64,
    pub request_id: u64,
    pub scene_id: u32,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct SessionSceneLaunchSpec {
    clock: TransportClock,
    policy: ConflictPolicy,
    max_pending: usize,
    max_fade_frames: u32,
    current_tick: u64,
    next_audit_seq: u64,
    scenes: BTreeMap<u32, SceneSpec>,
    locked_tracks: BTreeSet<u16>,
    pending: Vec<PendingSceneLaunch>,
    active_scene_id: Option<u32>,
    active_track_clips: BTreeMap<u16, u32>,
    audit_log: Vec<AuditRecord>,
}

impl SessionSceneLaunchSpec {
    pub fn new(
        clock: TransportClock,
        policy: ConflictPolicy,
        max_pending: usize,
    ) -> Result<Self, SceneLaunchError> {
        clock.validate()?;
        if max_pending == 0 || max_pending > MAX_QUEUE_LIMIT {
            return Err(SceneLaunchError::InvalidQueueCapacity { max_pending });
        }
        let max_fade_frames = clock.sample_rate.saturating_mul(10);
        Ok(Self {
            clock,
            policy,
            max_pending,
            max_fade_frames,
            current_tick: 0,
            next_audit_seq: 1,
            scenes: BTreeMap::new(),
            locked_tracks: BTreeSet::new(),
            pending: Vec::new(),
            active_scene_id: None,
            active_track_clips: BTreeMap::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn with_default_capacity(
        clock: TransportClock,
        policy: ConflictPolicy,
    ) -> Result<Self, SceneLaunchError> {
        Self::new(clock, policy, DEFAULT_MAX_PENDING)
    }

    pub fn clock(&self) -> TransportClock {
        self.clock
    }

    pub fn policy(&self) -> ConflictPolicy {
        self.policy
    }

    pub fn set_policy(&mut self, policy: ConflictPolicy) {
        self.policy = policy;
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn set_track_locked(&mut self, track_id: u16, locked: bool) {
        if locked {
            self.locked_tracks.insert(track_id);
        } else {
            self.locked_tracks.remove(&track_id);
        }
    }

    pub fn is_track_locked(&self, track_id: u16) -> bool {
        self.locked_tracks.contains(&track_id)
    }

    pub fn register_scene(&mut self, scene: SceneSpec) -> Result<(), SceneLaunchError> {
        scene.validate(self.max_fade_frames)?;
        if self.scenes.contains_key(&scene.scene_id) {
            return Err(SceneLaunchError::DuplicateSceneRegistration {
                scene_id: scene.scene_id,
            });
        }
        self.scenes.insert(scene.scene_id, scene);
        Ok(())
    }

    pub fn unregister_scene(&mut self, scene_id: u32) -> Result<SceneSpec, SceneLaunchError> {
        let removed = self
            .scenes
            .remove(&scene_id)
            .ok_or(SceneLaunchError::UnknownScene { scene_id })?;
        self.pending.retain(|item| item.scene_id != scene_id);
        if self.active_scene_id == Some(scene_id) {
            self.active_scene_id = None;
        }
        Ok(removed)
    }

    pub fn scene(&self, scene_id: u32) -> Option<&SceneSpec> {
        self.scenes.get(&scene_id)
    }

    pub fn scene_count(&self) -> usize {
        self.scenes.len()
    }

    pub fn pending_launches(&self) -> &[PendingSceneLaunch] {
        &self.pending
    }

    pub fn active_scene_id(&self) -> Option<u32> {
        self.active_scene_id
    }

    pub fn active_clip_for_track(&self, track_id: u16) -> Option<u32> {
        self.active_track_clips.get(&track_id).copied()
    }

    pub fn audit_log(&self) -> &[AuditRecord] {
        &self.audit_log
    }

    pub fn submit_launch(
        &mut self,
        request: LaunchRequest,
    ) -> Result<ArbitrationDecision, SceneLaunchError> {
        if request.request_id == 0 {
            return Err(SceneLaunchError::InvalidRequestId);
        }
        if request.requested_at_tick < self.current_tick {
            return Err(SceneLaunchError::InvalidLaunchTick {
                requested_tick: request.requested_at_tick,
                current_tick: self.current_tick,
            });
        }
        if self
            .pending
            .iter()
            .any(|item| item.request_id == request.request_id)
        {
            return Err(SceneLaunchError::DuplicateRequestId {
                request_id: request.request_id,
            });
        }

        let scene = self
            .scenes
            .get(&request.scene_id)
            .ok_or(SceneLaunchError::UnknownScene {
                scene_id: request.scene_id,
            })?;

        for slot in &scene.slots {
            if slot.action.is_mutating()
                && (slot.locked || self.locked_tracks.contains(&slot.track_id))
            {
                return Err(SceneLaunchError::TrackLocked {
                    track_id: slot.track_id,
                });
            }
        }

        let effective_quantization = match request.quantization_override {
            Some(value) => value,
            None => scene.quantization,
        };
        let priority = match request.priority_override {
            Some(value) => value,
            None => scene.priority,
        };
        let scheduled_tick = effective_quantization.next_boundary(
            request.requested_at_tick,
            self.clock.ppq,
            self.clock.beats_per_bar,
            self.clock.beat_unit,
        )?;
        let scheduled_frame = self.clock.tick_to_frames(scheduled_tick);
        let commands = scene
            .slots
            .iter()
            .map(|slot| PlannedTrackCommand {
                track_id: slot.track_id,
                action: slot.action,
                execute_at_tick: scheduled_tick,
                execute_at_frame: scheduled_frame,
                fade_out_frames: slot.fade_out_frames,
                source_request_id: request.request_id,
                source_scene_id: request.scene_id,
            })
            .collect::<Vec<_>>();

        let candidate = PendingSceneLaunch {
            request_id: request.request_id,
            scene_id: request.scene_id,
            scheduled_tick,
            scheduled_frame,
            priority,
            origin: request.origin,
            effective_quantization,
            commands,
        };

        let conflict_index = self
            .pending
            .iter()
            .position(|item| item.scheduled_tick == scheduled_tick);

        if let Some(idx) = conflict_index {
            let decision = self.arbitrate_conflict(idx, candidate);
            self.record_audit(
                scheduled_tick,
                request.request_id,
                request.scene_id,
                decision.reason_zh.clone(),
            );
            return Ok(decision);
        }

        if self.pending.len() >= self.max_pending {
            return Err(SceneLaunchError::QueueCapacityExceeded {
                limit: self.max_pending,
            });
        }

        let reason_zh = format!(
            "已排期场景 {}（{}），目标刻度 {scheduled_tick}，来源：{}",
            candidate.scene_id,
            effective_quantization.label_zh(),
            candidate.origin.label_zh()
        );
        self.pending.push(candidate.clone());
        self.sort_pending();
        self.record_audit(
            scheduled_tick,
            request.request_id,
            request.scene_id,
            reason_zh.clone(),
        );
        Ok(ArbitrationDecision {
            outcome: ArbitrationOutcome::Scheduled,
            active_launch: Some(candidate),
            dropped_request_id: None,
            reason_zh,
        })
    }

    pub fn cancel_request(&mut self, request_id: u64) -> Option<PendingSceneLaunch> {
        let pos = self
            .pending
            .iter()
            .position(|item| item.request_id == request_id)?;
        let removed = self.pending.remove(pos);
        let summary = format!(
            "已取消待触发请求 {}（场景 {}）",
            removed.request_id, removed.scene_id
        );
        self.record_audit(
            removed.scheduled_tick,
            removed.request_id,
            removed.scene_id,
            summary,
        );
        Some(removed)
    }

    pub fn advance_to_tick(
        &mut self,
        now_tick: u64,
    ) -> Result<Vec<PendingSceneLaunch>, SceneLaunchError> {
        if now_tick < self.current_tick {
            return Err(SceneLaunchError::InvalidLaunchTick {
                requested_tick: now_tick,
                current_tick: self.current_tick,
            });
        }
        self.current_tick = now_tick;
        let mut due = Vec::new();
        let mut remaining = Vec::new();
        for item in self.pending.drain(..) {
            if item.scheduled_tick <= now_tick {
                due.push(item);
            } else {
                remaining.push(item);
            }
        }
        self.pending = remaining;
        for launch in &due {
            self.apply_launch_state(launch);
            let summary = format!(
                "已执行场景 {}（刻度 {}，命令数 {}）",
                launch.scene_id,
                launch.scheduled_tick,
                launch.commands.len()
            );
            self.record_audit(
                launch.scheduled_tick,
                launch.request_id,
                launch.scene_id,
                summary,
            );
        }
        Ok(due)
    }

    pub fn diagnostic_summary_zh(&self) -> String {
        let active_text = match self.active_scene_id {
            Some(id) => format!("场景 {id}"),
            None => "无".to_string(),
        };
        format!(
            "当前刻度：{}，已注册场景：{}，待触发队列：{}，活动场景：{}，策略：{}",
            self.current_tick,
            self.scenes.len(),
            self.pending.len(),
            active_text,
            self.policy.label_zh()
        )
    }

    fn arbitrate_conflict(
        &mut self,
        existing_idx: usize,
        candidate: PendingSceneLaunch,
    ) -> ArbitrationDecision {
        let existing_id = self.pending[existing_idx].request_id;
        let existing_priority = self.pending[existing_idx].priority;
        let scheduled_tick = candidate.scheduled_tick;

        match self.policy {
            ConflictPolicy::LatestWins => {
                let dropped = self.pending[existing_idx].request_id;
                let winner_id = candidate.request_id;
                self.pending[existing_idx] = candidate.clone();
                self.sort_pending();
                ArbitrationDecision {
                    outcome: ArbitrationOutcome::ReplacedPrevious {
                        replaced_request_id: dropped,
                    },
                    active_launch: Some(candidate),
                    dropped_request_id: Some(dropped),
                    reason_zh: format!(
                        "同边界刻度 {scheduled_tick} 冲突：按最新请求优先策略，请求 {winner_id} 覆盖请求 {dropped}"
                    ),
                }
            }
            ConflictPolicy::HighestPriority => {
                if candidate.priority > existing_priority
                    || (candidate.priority == existing_priority
                        && candidate.request_id > existing_id)
                {
                    let dropped = self.pending[existing_idx].request_id;
                    self.pending[existing_idx] = candidate.clone();
                    self.sort_pending();
                    ArbitrationDecision {
                        outcome: ArbitrationOutcome::ReplacedPrevious {
                            replaced_request_id: dropped,
                        },
                        active_launch: Some(candidate),
                        dropped_request_id: Some(dropped),
                        reason_zh: format!(
                            "同边界刻度 {scheduled_tick} 冲突：按高优先级优先策略，新请求胜出并替换请求 {dropped}"
                        ),
                    }
                } else {
                    let active = self.pending[existing_idx].clone();
                    ArbitrationDecision {
                        outcome: ArbitrationOutcome::RejectedByPolicy {
                            winner_request_id: existing_id,
                        },
                        active_launch: Some(active),
                        dropped_request_id: Some(candidate.request_id),
                        reason_zh: format!(
                            "同边界刻度 {scheduled_tick} 冲突：按高优先级优先策略，保留请求 {existing_id} 并拒绝请求 {}",
                            candidate.request_id
                        ),
                    }
                }
            }
            ConflictPolicy::FirstLocked => {
                let active = self.pending[existing_idx].clone();
                ArbitrationDecision {
                    outcome: ArbitrationOutcome::RejectedByPolicy {
                        winner_request_id: existing_id,
                    },
                    active_launch: Some(active),
                    dropped_request_id: Some(candidate.request_id),
                    reason_zh: format!(
                        "同边界刻度 {scheduled_tick} 冲突：按先到锁定策略，保留请求 {existing_id} 并拒绝请求 {}",
                        candidate.request_id
                    ),
                }
            }
            ConflictPolicy::MergeComplement => {
                let mut merged_map: BTreeMap<u16, PlannedTrackCommand> = BTreeMap::new();
                for cmd in self.pending[existing_idx].commands.clone() {
                    merged_map.insert(cmd.track_id, cmd);
                }
                let candidate_wins_overlap = candidate.priority > existing_priority
                    || (candidate.priority == existing_priority
                        && candidate.request_id > existing_id);
                for cmd in candidate.commands {
                    if let Some(prev) = merged_map.get(&cmd.track_id) {
                        if candidate_wins_overlap || !prev.action.is_mutating() {
                            merged_map.insert(cmd.track_id, cmd);
                        }
                    } else {
                        merged_map.insert(cmd.track_id, cmd);
                    }
                }
                let partner_id = existing_id;
                let mut updated = if candidate_wins_overlap {
                    PendingSceneLaunch {
                        request_id: candidate.request_id,
                        scene_id: candidate.scene_id,
                        scheduled_tick: candidate.scheduled_tick,
                        scheduled_frame: candidate.scheduled_frame,
                        priority: candidate.priority,
                        origin: candidate.origin,
                        effective_quantization: candidate.effective_quantization,
                        commands: merged_map.into_values().collect(),
                    }
                } else {
                    let existing = &self.pending[existing_idx];
                    PendingSceneLaunch {
                        request_id: existing.request_id,
                        scene_id: existing.scene_id,
                        scheduled_tick: existing.scheduled_tick,
                        scheduled_frame: existing.scheduled_frame,
                        priority: existing.priority,
                        origin: existing.origin,
                        effective_quantization: existing.effective_quantization,
                        commands: merged_map.into_values().collect(),
                    }
                };
                updated.commands.sort_by_key(|cmd| cmd.track_id);
                self.pending[existing_idx] = updated.clone();
                self.sort_pending();
                ArbitrationDecision {
                    outcome: ArbitrationOutcome::MergedWith {
                        partner_request_id: partner_id,
                    },
                    active_launch: Some(updated),
                    dropped_request_id: None,
                    reason_zh: format!(
                        "同边界刻度 {scheduled_tick} 冲突：按互补合并策略与请求 {partner_id} 完成轨道命令合并"
                    ),
                }
            }
        }
    }

    fn apply_launch_state(&mut self, launch: &PendingSceneLaunch) {
        self.active_scene_id = Some(launch.scene_id);
        for cmd in &launch.commands {
            match cmd.action {
                SlotAction::TriggerClip { clip_id } => {
                    self.active_track_clips.insert(cmd.track_id, clip_id);
                }
                SlotAction::StopClip => {
                    self.active_track_clips.remove(&cmd.track_id);
                }
                SlotAction::Continue | SlotAction::PassThrough => {}
            }
        }
    }

    fn sort_pending(&mut self) {
        self.pending
            .sort_by_key(|item| (item.scheduled_tick, item.request_id));
    }

    fn record_audit(&mut self, tick: u64, request_id: u64, scene_id: u32, summary_zh: String) {
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(AuditRecord {
            sequence: seq,
            tick,
            request_id,
            scene_id,
            summary_zh,
        });
        if self.audit_log.len() > MAX_AUDIT_LIMIT {
            let drain_count = self.audit_log.len() - MAX_AUDIT_LIMIT;
            self.audit_log.drain(0..drain_count);
        }
    }
}

fn validate_tempo(bpm: f64) -> Result<(), SceneLaunchError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(SceneLaunchError::InvalidTempo { bpm });
    }
    Ok(())
}

fn validate_ppq(ppq: u32) -> Result<(), SceneLaunchError> {
    if !(24..=9_600).contains(&ppq) {
        return Err(SceneLaunchError::InvalidPpq { ppq });
    }
    Ok(())
}

fn validate_time_signature(beats_per_bar: u8, beat_unit: u8) -> Result<(), SceneLaunchError> {
    if beats_per_bar == 0 || beat_unit == 0 || beat_unit > 32 || !beat_unit.is_power_of_two() {
        return Err(SceneLaunchError::InvalidTimeSignature {
            beats_per_bar,
            beat_unit,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
