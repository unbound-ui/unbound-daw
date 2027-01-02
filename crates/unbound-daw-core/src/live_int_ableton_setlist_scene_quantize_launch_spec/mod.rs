use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum SceneLaunchError {
    InvalidTempoBpm {
        bpm: f64,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidPpqn {
        ppqn: u32,
    },
    InvalidRepeatInterval {
        ticks: u64,
    },
    DuplicateTrackId {
        track_id: u32,
    },
    TrackNotFound {
        track_id: u32,
    },
    SceneNotFound {
        scene_index: usize,
    },
    ClipLengthZero {
        track_id: u32,
        scene_index: usize,
    },
    InvalidFollowActionChance {
        scene_index: usize,
        chance_a: u16,
        chance_b: u16,
    },
    InvalidFollowActionTarget {
        scene_index: usize,
        target_scene: usize,
    },
    InvalidFollowActionDuration {
        scene_index: usize,
    },
    EmptySetlist,
    InvalidTickProgress {
        current_tick: u64,
        next_tick: u64,
    },
}

impl fmt::Display for SceneLaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTempoBpm { bpm } => {
                write!(f, "曲目速度无效：{bpm}，必须在 20.0 至 999.0 BPM 之间")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号无效：{numerator}/{denominator}，分子须在 1 至 32 之间且分母须为 1 至 32 的 2 的幂"
                )
            }
            Self::InvalidPpqn { ppqn } => {
                write!(f, "每四分音符脉冲数无效：{ppqn}，必须大于 0 且为 4 的倍数")
            }
            Self::InvalidRepeatInterval { ticks } => {
                write!(f, "重复发射间隔无效：{ticks}，必须大于 0")
            }
            Self::DuplicateTrackId { track_id } => {
                write!(f, "音轨编号重复：{track_id}")
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到指定音轨：{track_id}")
            }
            Self::SceneNotFound { scene_index } => {
                write!(f, "未找到指定场景：{scene_index}")
            }
            Self::ClipLengthZero {
                track_id,
                scene_index,
            } => {
                write!(f, "片段长度不能为 0：音轨 {track_id}，场景 {scene_index}")
            }
            Self::InvalidFollowActionChance {
                scene_index,
                chance_a,
                chance_b,
            } => {
                write!(
                    f,
                    "后续动作概率配置无效：场景 {scene_index}，概率 A={chance_a}，概率 B={chance_b}，总和须等于 100"
                )
            }
            Self::InvalidFollowActionTarget {
                scene_index,
                target_scene,
            } => {
                write!(
                    f,
                    "后续动作目标场景不存在：源场景 {scene_index}，目标场景 {target_scene}"
                )
            }
            Self::InvalidFollowActionDuration { scene_index } => {
                write!(f, "后续动作等待时长必须大于 0：场景 {scene_index}")
            }
            Self::EmptySetlist => write!(f, "演出场景集合为空，无法执行跳转"),
            Self::InvalidTickProgress {
                current_tick,
                next_tick,
            } => {
                write!(
                    f,
                    "时钟推进无效：目标刻度 {next_tick} 小于当前刻度 {current_tick}"
                )
            }
        }
    }
}

impl Error for SceneLaunchError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaunchQuantization {
    None,
    Sixteenth,
    Eighth,
    Beat,
    Bar1,
    Bars2,
    Bars4,
    Bars8,
}

impl LaunchQuantization {
    pub fn resolve(global: Self, slot_override: Option<Self>) -> Self {
        slot_override.unwrap_or(global)
    }

    pub fn grid_ticks(self, ppqn: u32, time_signature: TimeSignature) -> u64 {
        let base = u64::from(ppqn);
        let beat_ticks = time_signature.ticks_per_beat(ppqn);
        let bar_ticks = time_signature.ticks_per_bar(ppqn);
        match self {
            Self::None => 0,
            Self::Sixteenth => (base / 4).max(1),
            Self::Eighth => (base / 2).max(1),
            Self::Beat => beat_ticks,
            Self::Bar1 => bar_ticks,
            Self::Bars2 => bar_ticks.saturating_mul(2),
            Self::Bars4 => bar_ticks.saturating_mul(4),
            Self::Bars8 => bar_ticks.saturating_mul(8),
        }
    }

    pub fn next_launch_tick(
        self,
        current_tick: u64,
        ppqn: u32,
        time_signature: TimeSignature,
    ) -> u64 {
        let grid = self.grid_ticks(ppqn, time_signature);
        if grid == 0 {
            return current_tick;
        }
        let remainder = current_tick % grid;
        if remainder == 0 {
            current_tick
        } else {
            current_tick.saturating_add(grid - remainder)
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无量化",
            Self::Sixteenth => "十六分音符",
            Self::Eighth => "八分音符",
            Self::Beat => "单拍",
            Self::Bar1 => "一小节",
            Self::Bars2 => "两小节",
            Self::Bars4 => "四小节",
            Self::Bars8 => "八小节",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, SceneLaunchError> {
        let valid_denominator = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_denominator {
            return Err(SceneLaunchError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn ticks_per_beat(self, ppqn: u32) -> u64 {
        let quarter = u64::from(ppqn);
        let denom = u64::from(self.denominator);
        quarter.saturating_mul(4).saturating_div(denom).max(1)
    }

    pub fn ticks_per_bar(self, ppqn: u32) -> u64 {
        self.ticks_per_beat(ppqn)
            .saturating_mul(u64::from(self.numerator))
            .max(1)
    }

    pub fn bar_and_beat(self, tick: u64, ppqn: u32) -> (u64, u64) {
        let bar_ticks = self.ticks_per_bar(ppqn);
        let beat_ticks = self.ticks_per_beat(ppqn);
        let bar = tick / bar_ticks + 1;
        let beat_in_bar = (tick % bar_ticks) / beat_ticks + 1;
        (bar, beat_in_bar)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchMode {
    Trigger,
    Gate,
    Toggle,
    Repeat,
}

impl LaunchMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Trigger => "触发",
            Self::Gate => "门控",
            Self::Toggle => "切换",
            Self::Repeat => "重复",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LegatoConfig {
    pub enabled: bool,
    pub preserve_loop_phase: bool,
}

impl Default for LegatoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            preserve_loop_phase: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmptySlotBehavior {
    KeepStopButton,
    RemoveStopButton,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowActionKind {
    NoAction,
    Stop,
    PlayAgain,
    Previous,
    Next,
    First,
    Last,
    Any,
    Other,
    JumpToScene(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowActionRule {
    pub enabled: bool,
    pub after_bars: u16,
    pub after_beats: u16,
    pub after_sixteenths: u16,
    pub action_a: FollowActionKind,
    pub chance_a: u16,
    pub action_b: FollowActionKind,
    pub chance_b: u16,
}

impl FollowActionRule {
    pub fn validate(&self, scene_index: usize) -> Result<(), SceneLaunchError> {
        if !self.enabled {
            return Ok(());
        }
        if self.after_bars == 0 && self.after_beats == 0 && self.after_sixteenths == 0 {
            return Err(SceneLaunchError::InvalidFollowActionDuration { scene_index });
        }
        if self.chance_a.saturating_add(self.chance_b) != 100 {
            return Err(SceneLaunchError::InvalidFollowActionChance {
                scene_index,
                chance_a: self.chance_a,
                chance_b: self.chance_b,
            });
        }
        Ok(())
    }

    pub fn trigger_offset_ticks(&self, ppqn: u32, time_signature: TimeSignature) -> u64 {
        let bar_ticks = time_signature.ticks_per_bar(ppqn);
        let beat_ticks = time_signature.ticks_per_beat(ppqn);
        let sixteenth_ticks = (u64::from(ppqn) / 4).max(1);
        bar_ticks
            .saturating_mul(u64::from(self.after_bars))
            .saturating_add(beat_ticks.saturating_mul(u64::from(self.after_beats)))
            .saturating_add(sixteenth_ticks.saturating_mul(u64::from(self.after_sixteenths)))
    }

    pub fn select_action(&self, roll_percent: u16) -> FollowActionKind {
        let bounded = roll_percent % 100;
        if bounded < self.chance_a {
            self.action_a
        } else {
            self.action_b
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipSlotSpec {
    pub clip_id: u64,
    pub length_ticks: u64,
    pub loop_enabled: bool,
    pub launch_mode: Option<LaunchMode>,
    pub quantization_override: Option<LaunchQuantization>,
    pub legato: Option<LegatoConfig>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlotContent {
    Clip(ClipSlotSpec),
    Empty(EmptySlotBehavior),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneSpec {
    pub index: usize,
    pub name: String,
    pub tempo_bpm: Option<f64>,
    pub time_signature: Option<TimeSignature>,
    pub quantization_override: Option<LaunchQuantization>,
    pub follow_action: Option<FollowActionRule>,
    pub slots: BTreeMap<u32, SlotContent>,
}

impl SceneSpec {
    pub fn new(index: usize, name: impl Into<String>) -> Self {
        Self {
            index,
            name: name.into(),
            tempo_bpm: None,
            time_signature: None,
            quantization_override: None,
            follow_action: None,
            slots: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrackPlaybackStatus {
    Stopped,
    Playing {
        clip_id: u64,
        scene_index: usize,
        start_tick: u64,
        playhead_ticks: u64,
        length_ticks: u64,
        loop_enabled: bool,
        active_mode: LaunchMode,
        legato_inherited: bool,
    },
    GatePaused {
        clip_id: u64,
        scene_index: usize,
        paused_phase_ticks: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueuedSlotActionKind {
    LaunchClip {
        clip_id: u64,
        scene_index: usize,
        length_ticks: u64,
        loop_enabled: bool,
        mode: LaunchMode,
        legato: LegatoConfig,
    },
    StopTrack,
    ReleaseGate,
    RepeatRetrigger {
        clip_id: u64,
        scene_index: usize,
        length_ticks: u64,
        loop_enabled: bool,
        legato: LegatoConfig,
    },
    NoChange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedEvent {
    pub track_id: u32,
    pub requested_tick: u64,
    pub trigger_tick: u64,
    pub quantization: LaunchQuantization,
    pub action: QueuedSlotActionKind,
    pub from_scene: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneTransitionEvent {
    pub trigger_tick: u64,
    pub scene_index: Option<usize>,
    pub new_tempo_bpm: Option<f64>,
    pub new_time_signature: Option<TimeSignature>,
    pub fired_tracks: BTreeSet<u32>,
    pub stopped_tracks: BTreeSet<u32>,
    pub ignored_empty_tracks: BTreeSet<u32>,
    pub legato_handoff_tracks: BTreeSet<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutionLogEntry {
    pub tick: u64,
    pub track_id: Option<u32>,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EngineAuditSummary {
    pub fingerprint: String,
    pub current_tick: u64,
    pub active_scene: Option<usize>,
    pub tempo_bpm: f64,
    pub time_signature: TimeSignature,
    pub playing_track_count: usize,
    pub queued_event_count: usize,
    pub total_launches: u64,
    pub total_stops: u64,
    pub total_legato_handoffs: u64,
    pub total_follow_jumps: u64,
    pub action_counts: BTreeMap<String, u64>,
}

#[derive(Clone, Debug)]
struct PendingSceneMeta {
    scene_index: usize,
    new_tempo_bpm: Option<f64>,
    new_time_signature: Option<TimeSignature>,
    ignored_empty_tracks: BTreeSet<u32>,
}

#[derive(Clone, Debug)]
struct PendingFollowAction {
    source_scene: usize,
    trigger_tick: u64,
}

pub struct SceneLaunchGridEngine {
    ppqn: u32,
    global_quantization: LaunchQuantization,
    global_launch_mode: LaunchMode,
    global_legato: LegatoConfig,
    repeat_interval_ticks: u64,
    tempo_bpm: f64,
    time_signature: TimeSignature,
    current_tick: u64,
    active_scene: Option<usize>,
    track_ids: BTreeSet<u32>,
    scenes: BTreeMap<usize, SceneSpec>,
    track_states: BTreeMap<u32, TrackPlaybackStatus>,
    queued_events: BTreeMap<u32, QueuedEvent>,
    pending_scene_metas: BTreeMap<u64, PendingSceneMeta>,
    pending_follow_action: Option<PendingFollowAction>,
    execution_log: Vec<ExecutionLogEntry>,
    action_counts: BTreeMap<String, u64>,
    total_launches: u64,
    total_stops: u64,
    total_legato_handoffs: u64,
    total_follow_jumps: u64,
}

impl SceneLaunchGridEngine {
    pub fn new(
        ppqn: u32,
        tempo_bpm: f64,
        time_signature: TimeSignature,
        global_quantization: LaunchQuantization,
    ) -> Result<Self, SceneLaunchError> {
        if ppqn == 0 || !ppqn.is_multiple_of(4) {
            return Err(SceneLaunchError::InvalidPpqn { ppqn });
        }
        validate_tempo(tempo_bpm)?;
        TimeSignature::new(time_signature.numerator, time_signature.denominator)?;
        let default_repeat = u64::from(ppqn) / 4;
        Ok(Self {
            ppqn,
            global_quantization,
            global_launch_mode: LaunchMode::Trigger,
            global_legato: LegatoConfig::default(),
            repeat_interval_ticks: default_repeat.max(1),
            tempo_bpm,
            time_signature,
            current_tick: 0,
            active_scene: None,
            track_ids: BTreeSet::new(),
            scenes: BTreeMap::new(),
            track_states: BTreeMap::new(),
            queued_events: BTreeMap::new(),
            pending_scene_metas: BTreeMap::new(),
            pending_follow_action: None,
            execution_log: Vec::new(),
            action_counts: BTreeMap::new(),
            total_launches: 0,
            total_stops: 0,
            total_legato_handoffs: 0,
            total_follow_jumps: 0,
        })
    }

    pub fn register_track(&mut self, track_id: u32) -> Result<(), SceneLaunchError> {
        if !self.track_ids.insert(track_id) {
            return Err(SceneLaunchError::DuplicateTrackId { track_id });
        }
        self.track_states
            .insert(track_id, TrackPlaybackStatus::Stopped);
        Ok(())
    }

    pub fn insert_scene(&mut self, scene: SceneSpec) -> Result<(), SceneLaunchError> {
        if let Some(bpm) = scene.tempo_bpm {
            validate_tempo(bpm)?;
        }
        if let Some(sig) = scene.time_signature {
            TimeSignature::new(sig.numerator, sig.denominator)?;
        }
        if let Some(rule) = &scene.follow_action {
            rule.validate(scene.index)?;
        }
        for (track_id, slot) in &scene.slots {
            if !self.track_ids.contains(track_id) {
                return Err(SceneLaunchError::TrackNotFound {
                    track_id: *track_id,
                });
            }
            if let SlotContent::Clip(clip) = slot
                && clip.length_ticks == 0
            {
                return Err(SceneLaunchError::ClipLengthZero {
                    track_id: *track_id,
                    scene_index: scene.index,
                });
            }
        }
        self.scenes.insert(scene.index, scene);
        Ok(())
    }

    pub fn set_global_quantization(&mut self, quantization: LaunchQuantization) {
        self.global_quantization = quantization;
    }

    pub fn set_global_launch_mode(&mut self, mode: LaunchMode) {
        self.global_launch_mode = mode;
    }

    pub fn set_global_legato(&mut self, legato: LegatoConfig) {
        self.global_legato = legato;
    }

    pub fn set_repeat_interval_ticks(&mut self, ticks: u64) -> Result<(), SceneLaunchError> {
        if ticks == 0 {
            return Err(SceneLaunchError::InvalidRepeatInterval { ticks });
        }
        self.repeat_interval_ticks = ticks;
        Ok(())
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn tempo_bpm(&self) -> f64 {
        self.tempo_bpm
    }

    pub fn time_signature(&self) -> TimeSignature {
        self.time_signature
    }

    pub fn active_scene(&self) -> Option<usize> {
        self.active_scene
    }

    pub fn track_status(&self, track_id: u32) -> Option<&TrackPlaybackStatus> {
        self.track_states.get(&track_id)
    }

    pub fn queued_event(&self, track_id: u32) -> Option<&QueuedEvent> {
        self.queued_events.get(&track_id)
    }

    pub fn execution_log(&self) -> &[ExecutionLogEntry] {
        &self.execution_log
    }

    pub fn launch_scene(
        &mut self,
        scene_index: usize,
    ) -> Result<Vec<QueuedEvent>, SceneLaunchError> {
        let scene = self
            .scenes
            .get(&scene_index)
            .ok_or(SceneLaunchError::SceneNotFound { scene_index })?
            .clone();
        let scene_quant =
            LaunchQuantization::resolve(self.global_quantization, scene.quantization_override);
        let scene_trigger_tick =
            scene_quant.next_launch_tick(self.current_tick, self.ppqn, self.time_signature);

        let mut scheduled = Vec::new();
        let mut ignored_empty_tracks = BTreeSet::new();

        for track_id in self.track_ids.clone() {
            let slot_content = scene
                .slots
                .get(&track_id)
                .cloned()
                .unwrap_or(SlotContent::Empty(EmptySlotBehavior::KeepStopButton));
            match slot_content {
                SlotContent::Clip(clip) => {
                    let quant =
                        LaunchQuantization::resolve(scene_quant, clip.quantization_override);
                    let trigger_tick =
                        quant.next_launch_tick(self.current_tick, self.ppqn, self.time_signature);
                    let mode = clip.launch_mode.unwrap_or(self.global_launch_mode);
                    let legato = clip.legato.unwrap_or(self.global_legato);
                    let action = self.plan_clip_action(track_id, scene_index, &clip, mode, legato);
                    let event = QueuedEvent {
                        track_id,
                        requested_tick: self.current_tick,
                        trigger_tick,
                        quantization: quant,
                        action,
                        from_scene: Some(scene_index),
                    };
                    self.queued_events.insert(track_id, event.clone());
                    scheduled.push(event);
                }
                SlotContent::Empty(EmptySlotBehavior::KeepStopButton) => {
                    let event = QueuedEvent {
                        track_id,
                        requested_tick: self.current_tick,
                        trigger_tick: scene_trigger_tick,
                        quantization: scene_quant,
                        action: QueuedSlotActionKind::StopTrack,
                        from_scene: Some(scene_index),
                    };
                    self.queued_events.insert(track_id, event.clone());
                    scheduled.push(event);
                }
                SlotContent::Empty(EmptySlotBehavior::RemoveStopButton) => {
                    ignored_empty_tracks.insert(track_id);
                    let event = QueuedEvent {
                        track_id,
                        requested_tick: self.current_tick,
                        trigger_tick: scene_trigger_tick,
                        quantization: scene_quant,
                        action: QueuedSlotActionKind::NoChange,
                        from_scene: Some(scene_index),
                    };
                    self.queued_events.insert(track_id, event.clone());
                    scheduled.push(event);
                }
            }
        }

        self.pending_scene_metas.insert(
            scene_trigger_tick,
            PendingSceneMeta {
                scene_index,
                new_tempo_bpm: scene.tempo_bpm,
                new_time_signature: scene.time_signature,
                ignored_empty_tracks,
            },
        );
        self.increment_action_count("场景排队");
        self.execution_log.push(ExecutionLogEntry {
            tick: self.current_tick,
            track_id: None,
            summary: format!("排队触发场景 {scene_index}，目标刻度 {scene_trigger_tick}"),
        });
        Ok(scheduled)
    }

    pub fn launch_slot(
        &mut self,
        track_id: u32,
        scene_index: usize,
    ) -> Result<Option<QueuedEvent>, SceneLaunchError> {
        if !self.track_ids.contains(&track_id) {
            return Err(SceneLaunchError::TrackNotFound { track_id });
        }
        let scene = self
            .scenes
            .get(&scene_index)
            .ok_or(SceneLaunchError::SceneNotFound { scene_index })?
            .clone();
        let scene_quant =
            LaunchQuantization::resolve(self.global_quantization, scene.quantization_override);
        let slot_content = scene
            .slots
            .get(&track_id)
            .cloned()
            .unwrap_or(SlotContent::Empty(EmptySlotBehavior::KeepStopButton));
        match slot_content {
            SlotContent::Clip(clip) => {
                let quant = LaunchQuantization::resolve(scene_quant, clip.quantization_override);
                let trigger_tick =
                    quant.next_launch_tick(self.current_tick, self.ppqn, self.time_signature);
                let mode = clip.launch_mode.unwrap_or(self.global_launch_mode);
                let legato = clip.legato.unwrap_or(self.global_legato);
                let action = self.plan_clip_action(track_id, scene_index, &clip, mode, legato);
                let event = QueuedEvent {
                    track_id,
                    requested_tick: self.current_tick,
                    trigger_tick,
                    quantization: quant,
                    action,
                    from_scene: Some(scene_index),
                };
                self.queued_events.insert(track_id, event.clone());
                self.increment_action_count("槽位排队");
                Ok(Some(event))
            }
            SlotContent::Empty(EmptySlotBehavior::KeepStopButton) => {
                let trigger_tick =
                    scene_quant.next_launch_tick(self.current_tick, self.ppqn, self.time_signature);
                let event = QueuedEvent {
                    track_id,
                    requested_tick: self.current_tick,
                    trigger_tick,
                    quantization: scene_quant,
                    action: QueuedSlotActionKind::StopTrack,
                    from_scene: Some(scene_index),
                };
                self.queued_events.insert(track_id, event.clone());
                self.increment_action_count("空槽位停止排队");
                Ok(Some(event))
            }
            SlotContent::Empty(EmptySlotBehavior::RemoveStopButton) => {
                self.increment_action_count("无停止按钮空槽位忽略");
                Ok(None)
            }
        }
    }

    pub fn release_slot(
        &mut self,
        track_id: u32,
        scene_index: usize,
    ) -> Result<Option<QueuedEvent>, SceneLaunchError> {
        if !self.track_ids.contains(&track_id) {
            return Err(SceneLaunchError::TrackNotFound { track_id });
        }
        let scene = self
            .scenes
            .get(&scene_index)
            .ok_or(SceneLaunchError::SceneNotFound { scene_index })?;
        let slot_mode = match scene.slots.get(&track_id) {
            Some(SlotContent::Clip(clip)) => clip.launch_mode.unwrap_or(self.global_launch_mode),
            _ => return Ok(None),
        };
        if slot_mode != LaunchMode::Gate {
            return Ok(None);
        }
        let event = QueuedEvent {
            track_id,
            requested_tick: self.current_tick,
            trigger_tick: self.current_tick,
            quantization: LaunchQuantization::None,
            action: QueuedSlotActionKind::ReleaseGate,
            from_scene: Some(scene_index),
        };
        self.queued_events.insert(track_id, event.clone());
        self.increment_action_count("门控释放排队");
        Ok(Some(event))
    }

    pub fn stop_track(&mut self, track_id: u32) -> Result<QueuedEvent, SceneLaunchError> {
        if !self.track_ids.contains(&track_id) {
            return Err(SceneLaunchError::TrackNotFound { track_id });
        }
        let trigger_tick = self.global_quantization.next_launch_tick(
            self.current_tick,
            self.ppqn,
            self.time_signature,
        );
        let event = QueuedEvent {
            track_id,
            requested_tick: self.current_tick,
            trigger_tick,
            quantization: self.global_quantization,
            action: QueuedSlotActionKind::StopTrack,
            from_scene: None,
        };
        self.queued_events.insert(track_id, event.clone());
        self.increment_action_count("停止音轨排队");
        Ok(event)
    }

    pub fn stop_all_tracks(&mut self) -> Vec<QueuedEvent> {
        let mut events = Vec::new();
        let trigger_tick = self.global_quantization.next_launch_tick(
            self.current_tick,
            self.ppqn,
            self.time_signature,
        );
        for track_id in self.track_ids.clone() {
            let event = QueuedEvent {
                track_id,
                requested_tick: self.current_tick,
                trigger_tick,
                quantization: self.global_quantization,
                action: QueuedSlotActionKind::StopTrack,
                from_scene: None,
            };
            self.queued_events.insert(track_id, event.clone());
            events.push(event);
        }
        self.pending_follow_action = None;
        self.increment_action_count("全局停止排队");
        events
    }

    pub fn advance_to_tick(
        &mut self,
        next_tick: u64,
        follow_roll_seed: u64,
    ) -> Result<Vec<SceneTransitionEvent>, SceneLaunchError> {
        if next_tick < self.current_tick {
            return Err(SceneLaunchError::InvalidTickProgress {
                current_tick: self.current_tick,
                next_tick,
            });
        }
        let mut transitions = Vec::new();
        let mut safety_steps = 0usize;
        while safety_steps < 128 {
            safety_steps += 1;
            let next_event_tick = self.earliest_pending_tick(next_tick);
            let Some(step_tick) = next_event_tick else {
                break;
            };
            let delta = step_tick.saturating_sub(self.current_tick);
            self.advance_playing_heads(delta);
            self.current_tick = step_tick;

            let mut fired_tracks = BTreeSet::new();
            let mut stopped_tracks = BTreeSet::new();
            let mut ignored_empty_tracks = BTreeSet::new();
            let mut legato_handoff_tracks = BTreeSet::new();

            let due_track_ids: Vec<u32> = self
                .queued_events
                .iter()
                .filter(|(_, ev)| ev.trigger_tick <= step_tick)
                .map(|(id, _)| *id)
                .collect();

            for track_id in due_track_ids {
                if let Some(ev) = self.queued_events.remove(&track_id) {
                    self.apply_queued_event(
                        ev,
                        &mut fired_tracks,
                        &mut stopped_tracks,
                        &mut ignored_empty_tracks,
                        &mut legato_handoff_tracks,
                    );
                }
            }

            let mut scene_index = None;
            let mut new_tempo_bpm = None;
            let mut new_time_signature = None;
            if let Some(meta) = self.pending_scene_metas.remove(&step_tick) {
                scene_index = Some(meta.scene_index);
                self.active_scene = Some(meta.scene_index);
                if let Some(bpm) = meta.new_tempo_bpm {
                    self.tempo_bpm = bpm;
                    new_tempo_bpm = Some(bpm);
                    self.increment_action_count("场景速度切换");
                }
                if let Some(sig) = meta.new_time_signature {
                    self.time_signature = sig;
                    new_time_signature = Some(sig);
                    self.increment_action_count("场景拍号切换");
                }
                for track_id in meta.ignored_empty_tracks {
                    ignored_empty_tracks.insert(track_id);
                }
                self.schedule_follow_action_for_scene(meta.scene_index, step_tick);
            }

            if scene_index.is_some() || !fired_tracks.is_empty() || !stopped_tracks.is_empty() {
                transitions.push(SceneTransitionEvent {
                    trigger_tick: step_tick,
                    scene_index,
                    new_tempo_bpm,
                    new_time_signature,
                    fired_tracks,
                    stopped_tracks,
                    ignored_empty_tracks,
                    legato_handoff_tracks,
                });
            }

            if let Some(follow) = &self.pending_follow_action
                && follow.trigger_tick <= step_tick
            {
                let source_scene = follow.source_scene;
                self.pending_follow_action = None;
                self.execute_follow_action(source_scene, follow_roll_seed)?;
            }
        }

        let remaining = next_tick.saturating_sub(self.current_tick);
        self.advance_playing_heads(remaining);
        self.current_tick = next_tick;
        Ok(transitions)
    }

    pub fn audit_summary(&self) -> EngineAuditSummary {
        let playing_track_count = self
            .track_states
            .values()
            .filter(|state| matches!(state, TrackPlaybackStatus::Playing { .. }))
            .count();
        let fingerprint = self.compute_fingerprint(playing_track_count);
        EngineAuditSummary {
            fingerprint,
            current_tick: self.current_tick,
            active_scene: self.active_scene,
            tempo_bpm: self.tempo_bpm,
            time_signature: self.time_signature,
            playing_track_count,
            queued_event_count: self.queued_events.len(),
            total_launches: self.total_launches,
            total_stops: self.total_stops,
            total_legato_handoffs: self.total_legato_handoffs,
            total_follow_jumps: self.total_follow_jumps,
            action_counts: self.action_counts.clone(),
        }
    }

    pub fn compute_legato_phase_offset(
        current_playhead: u64,
        target_length: u64,
        preserve_loop_phase: bool,
        target_loop_enabled: bool,
    ) -> u64 {
        if target_length == 0 {
            return 0;
        }
        if preserve_loop_phase && target_loop_enabled {
            current_playhead % target_length
        } else {
            current_playhead.min(target_length.saturating_sub(1))
        }
    }

    fn plan_clip_action(
        &self,
        track_id: u32,
        scene_index: usize,
        clip: &ClipSlotSpec,
        mode: LaunchMode,
        legato: LegatoConfig,
    ) -> QueuedSlotActionKind {
        let current = self.track_states.get(&track_id);
        match mode {
            LaunchMode::Toggle => {
                if let Some(TrackPlaybackStatus::Playing {
                    clip_id,
                    scene_index: active_scene,
                    ..
                }) = current
                    && *clip_id == clip.clip_id
                    && *active_scene == scene_index
                {
                    return QueuedSlotActionKind::StopTrack;
                }
                QueuedSlotActionKind::LaunchClip {
                    clip_id: clip.clip_id,
                    scene_index,
                    length_ticks: clip.length_ticks,
                    loop_enabled: clip.loop_enabled,
                    mode,
                    legato,
                }
            }
            LaunchMode::Repeat => QueuedSlotActionKind::RepeatRetrigger {
                clip_id: clip.clip_id,
                scene_index,
                length_ticks: clip.length_ticks,
                loop_enabled: clip.loop_enabled,
                legato,
            },
            LaunchMode::Trigger | LaunchMode::Gate => QueuedSlotActionKind::LaunchClip {
                clip_id: clip.clip_id,
                scene_index,
                length_ticks: clip.length_ticks,
                loop_enabled: clip.loop_enabled,
                mode,
                legato,
            },
        }
    }

    fn earliest_pending_tick(&self, upper_bound: u64) -> Option<u64> {
        let mut best: Option<u64> = None;
        for ev in self.queued_events.values() {
            if ev.trigger_tick <= upper_bound {
                best = Some(best.map_or(ev.trigger_tick, |b| b.min(ev.trigger_tick)));
            }
        }
        for tick in self.pending_scene_metas.keys() {
            if *tick <= upper_bound {
                best = Some(best.map_or(*tick, |b| b.min(*tick)));
            }
        }
        if let Some(follow) = &self.pending_follow_action
            && follow.trigger_tick <= upper_bound
        {
            best = Some(best.map_or(follow.trigger_tick, |b| b.min(follow.trigger_tick)));
        }
        best
    }

    fn advance_playing_heads(&mut self, delta_ticks: u64) {
        if delta_ticks == 0 {
            return;
        }
        for state in self.track_states.values_mut() {
            if let TrackPlaybackStatus::Playing {
                playhead_ticks,
                length_ticks,
                loop_enabled,
                ..
            } = state
            {
                let next = playhead_ticks.saturating_add(delta_ticks);
                if *loop_enabled && *length_ticks > 0 {
                    *playhead_ticks = next % *length_ticks;
                } else if next >= *length_ticks {
                    *state = TrackPlaybackStatus::Stopped;
                } else {
                    *playhead_ticks = next;
                }
            }
        }
    }

    fn apply_queued_event(
        &mut self,
        ev: QueuedEvent,
        fired_tracks: &mut BTreeSet<u32>,
        stopped_tracks: &mut BTreeSet<u32>,
        ignored_empty_tracks: &mut BTreeSet<u32>,
        legato_handoff_tracks: &mut BTreeSet<u32>,
    ) {
        let track_id = ev.track_id;
        match ev.action {
            QueuedSlotActionKind::LaunchClip {
                clip_id,
                scene_index,
                length_ticks,
                loop_enabled,
                mode,
                legato,
            } => {
                let (initial_phase, legato_inherited) =
                    self.resolve_start_phase(track_id, length_ticks, loop_enabled, legato);
                if legato_inherited {
                    legato_handoff_tracks.insert(track_id);
                    self.total_legato_handoffs += 1;
                    self.increment_action_count("连奏相位衔接");
                }
                self.track_states.insert(
                    track_id,
                    TrackPlaybackStatus::Playing {
                        clip_id,
                        scene_index,
                        start_tick: ev.trigger_tick,
                        playhead_ticks: initial_phase,
                        length_ticks,
                        loop_enabled,
                        active_mode: mode,
                        legato_inherited,
                    },
                );
                fired_tracks.insert(track_id);
                self.total_launches += 1;
                self.increment_action_count("片段触发");
            }
            QueuedSlotActionKind::RepeatRetrigger {
                clip_id,
                scene_index,
                length_ticks,
                loop_enabled,
                legato,
            } => {
                let (initial_phase, legato_inherited) =
                    self.resolve_start_phase(track_id, length_ticks, loop_enabled, legato);
                if legato_inherited {
                    legato_handoff_tracks.insert(track_id);
                    self.total_legato_handoffs += 1;
                }
                self.track_states.insert(
                    track_id,
                    TrackPlaybackStatus::Playing {
                        clip_id,
                        scene_index,
                        start_tick: ev.trigger_tick,
                        playhead_ticks: initial_phase,
                        length_ticks,
                        loop_enabled,
                        active_mode: LaunchMode::Repeat,
                        legato_inherited,
                    },
                );
                fired_tracks.insert(track_id);
                self.total_launches += 1;
                self.increment_action_count("重复触发");
                let next_retrigger = ev.trigger_tick.saturating_add(self.repeat_interval_ticks);
                self.queued_events.insert(
                    track_id,
                    QueuedEvent {
                        track_id,
                        requested_tick: ev.trigger_tick,
                        trigger_tick: next_retrigger,
                        quantization: LaunchQuantization::None,
                        action: QueuedSlotActionKind::RepeatRetrigger {
                            clip_id,
                            scene_index,
                            length_ticks,
                            loop_enabled,
                            legato,
                        },
                        from_scene: Some(scene_index),
                    },
                );
            }
            QueuedSlotActionKind::StopTrack => {
                self.track_states
                    .insert(track_id, TrackPlaybackStatus::Stopped);
                stopped_tracks.insert(track_id);
                self.total_stops += 1;
                self.increment_action_count("音轨停止");
            }
            QueuedSlotActionKind::ReleaseGate => {
                if let Some(TrackPlaybackStatus::Playing {
                    clip_id,
                    scene_index,
                    playhead_ticks,
                    ..
                }) = self.track_states.get(&track_id).cloned()
                {
                    self.track_states.insert(
                        track_id,
                        TrackPlaybackStatus::GatePaused {
                            clip_id,
                            scene_index,
                            paused_phase_ticks: playhead_ticks,
                        },
                    );
                    stopped_tracks.insert(track_id);
                    self.total_stops += 1;
                    self.increment_action_count("门控暂停");
                }
            }
            QueuedSlotActionKind::NoChange => {
                ignored_empty_tracks.insert(track_id);
                self.increment_action_count("保持播放状态");
            }
        }
    }

    fn resolve_start_phase(
        &self,
        track_id: u32,
        target_length: u64,
        target_loop_enabled: bool,
        legato: LegatoConfig,
    ) -> (u64, bool) {
        if !legato.enabled {
            return (0, false);
        }
        match self.track_states.get(&track_id) {
            Some(TrackPlaybackStatus::Playing { playhead_ticks, .. }) => {
                let offset = Self::compute_legato_phase_offset(
                    *playhead_ticks,
                    target_length,
                    legato.preserve_loop_phase,
                    target_loop_enabled,
                );
                (offset, true)
            }
            _ => (0, false),
        }
    }

    fn schedule_follow_action_for_scene(&mut self, scene_index: usize, start_tick: u64) {
        self.pending_follow_action = None;
        let Some(scene) = self.scenes.get(&scene_index) else {
            return;
        };
        let Some(rule) = &scene.follow_action else {
            return;
        };
        if !rule.enabled {
            return;
        }
        let offset = rule.trigger_offset_ticks(self.ppqn, self.time_signature);
        if offset == 0 {
            return;
        }
        self.pending_follow_action = Some(PendingFollowAction {
            source_scene: scene_index,
            trigger_tick: start_tick.saturating_add(offset),
        });
    }

    fn execute_follow_action(
        &mut self,
        source_scene: usize,
        roll_seed: u64,
    ) -> Result<(), SceneLaunchError> {
        let Some(rule) = self
            .scenes
            .get(&source_scene)
            .and_then(|scene| scene.follow_action.clone())
        else {
            return Ok(());
        };
        if self.scenes.is_empty() {
            return Err(SceneLaunchError::EmptySetlist);
        }
        let roll = compute_percent_roll(roll_seed, source_scene as u64, self.current_tick);
        let chosen = rule.select_action(roll);
        let keys: Vec<usize> = self.scenes.keys().copied().collect();
        let current_pos = keys.iter().position(|k| *k == source_scene).unwrap_or(0);

        let target_scene = match chosen {
            FollowActionKind::NoAction => None,
            FollowActionKind::Stop => {
                self.stop_all_tracks();
                self.total_follow_jumps += 1;
                self.increment_action_count("后续动作停止");
                None
            }
            FollowActionKind::PlayAgain => Some(source_scene),
            FollowActionKind::Previous => {
                let prev_pos = if current_pos == 0 {
                    keys.len() - 1
                } else {
                    current_pos - 1
                };
                keys.get(prev_pos).copied()
            }
            FollowActionKind::Next => {
                let next_pos = (current_pos + 1) % keys.len();
                keys.get(next_pos).copied()
            }
            FollowActionKind::First => keys.first().copied(),
            FollowActionKind::Last => keys.last().copied(),
            FollowActionKind::Any => {
                let idx = (roll_seed as usize) % keys.len();
                keys.get(idx).copied()
            }
            FollowActionKind::Other => {
                if keys.len() <= 1 {
                    None
                } else {
                    let candidates: Vec<usize> =
                        keys.into_iter().filter(|k| *k != source_scene).collect();
                    let idx = (roll_seed as usize) % candidates.len();
                    candidates.get(idx).copied()
                }
            }
            FollowActionKind::JumpToScene(target) => {
                if !self.scenes.contains_key(&target) {
                    return Err(SceneLaunchError::InvalidFollowActionTarget {
                        scene_index: source_scene,
                        target_scene: target,
                    });
                }
                Some(target)
            }
        };

        if let Some(target) = target_scene {
            self.total_follow_jumps += 1;
            self.increment_action_count("后续动作跳转");
            self.execution_log.push(ExecutionLogEntry {
                tick: self.current_tick,
                track_id: None,
                summary: format!("场景 {source_scene} 后续动作跳转至场景 {target}"),
            });
            self.launch_scene(target)?;
        }
        Ok(())
    }

    fn increment_action_count(&mut self, key: &str) {
        let entry = self.action_counts.entry(key.to_string()).or_insert(0);
        *entry = entry.saturating_add(1);
    }

    fn compute_fingerprint(&self, playing_track_count: usize) -> String {
        let mut hash: u64 = 0xcbf29ce484222325;
        let feed = |h: &mut u64, bytes: &[u8]| {
            for b in bytes {
                *h ^= u64::from(*b);
                *h = h.wrapping_mul(0x100000001b3);
            }
        };
        feed(&mut hash, &self.current_tick.to_le_bytes());
        feed(&mut hash, &self.tempo_bpm.to_bits().to_le_bytes());
        feed(&mut hash, &[self.time_signature.numerator]);
        feed(&mut hash, &[self.time_signature.denominator]);
        feed(&mut hash, &playing_track_count.to_le_bytes());
        feed(&mut hash, &self.total_launches.to_le_bytes());
        feed(&mut hash, &self.total_stops.to_le_bytes());
        feed(&mut hash, &self.total_legato_handoffs.to_le_bytes());
        feed(&mut hash, &self.total_follow_jumps.to_le_bytes());
        if let Some(active) = self.active_scene {
            feed(&mut hash, &active.to_le_bytes());
        }
        format!("scene-qlaunch-v1:{hash:016x}")
    }
}

fn validate_tempo(bpm: f64) -> Result<(), SceneLaunchError> {
    if !bpm.is_finite() || !(20.0..=999.0).contains(&bpm) {
        return Err(SceneLaunchError::InvalidTempoBpm { bpm });
    }
    Ok(())
}

fn compute_percent_roll(seed: u64, scene_index: u64, tick: u64) -> u16 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for chunk in [
        seed.to_le_bytes(),
        scene_index.to_le_bytes(),
        tick.to_le_bytes(),
    ] {
        for b in chunk {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    (hash % 100) as u16
}

#[cfg(test)]
mod tests;
