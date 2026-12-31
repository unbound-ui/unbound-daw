use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const MAX_TRACK_COUNT: usize = 64;
pub const MAX_SCENE_COUNT: usize = 128;
pub const MAX_PPQ: u32 = 3840;
pub const MAX_BEATS_PER_BAR: u32 = 32;
pub const MIN_BPM: u32 = 20;
pub const MAX_BPM: u32 = 300;
pub const MAX_MIDI_CHANNEL: u8 = 15;
pub const MAX_MIDI_NOTE: u8 = 127;
pub const MAX_PENDING_TRANSITIONS: usize = 256;
pub const MAX_AUDIT_EVENTS: usize = 512;
pub const MAX_FOLLOW_CHAIN_DEPTH: u32 = 64;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneTriggerError {
    InvalidMatrixDimensions {
        track_count: usize,
        scene_count: usize,
    },
    InvalidClockConfig {
        ppq: u32,
        beats_per_bar: u32,
    },
    InvalidBpm {
        bpm: u32,
    },
    TrackOutOfBounds {
        track_index: usize,
        track_count: usize,
    },
    SceneOutOfBounds {
        scene_index: usize,
        scene_count: usize,
    },
    EmptyIdentifier {
        field: &'static str,
    },
    DuplicateClipId {
        clip_id: String,
    },
    InvalidClipLength {
        clip_id: String,
        length_bars: u32,
    },
    InvalidMidiChannel {
        midi_channel: u8,
    },
    InvalidMidiNote {
        note: u8,
    },
    InvalidFollowActionTarget {
        target_scene: usize,
        scene_count: usize,
    },
    InvalidFollowChainLimit {
        max_chain_steps: u32,
    },
    EmptySlot {
        track_index: usize,
        scene_index: usize,
    },
    PendingQueueFull {
        limit: usize,
    },
    PanicLatched,
    PanicNotLatched,
    EmptyPanicReason,
    EmptyOperatorAck,
    TickMovedBackward {
        current_tick: u64,
        target_tick: u64,
    },
    TickOverflow,
    FollowChainExceeded {
        track_index: usize,
        depth: u32,
    },
}

impl fmt::Display for SceneTriggerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMatrixDimensions {
                track_count,
                scene_count,
            } => write!(
                f,
                "触发矩阵尺寸无效：音轨数 {}，场景数 {}（允许范围：音轨 1..={}，场景 1..={}）",
                track_count, scene_count, MAX_TRACK_COUNT, MAX_SCENE_COUNT
            ),
            Self::InvalidClockConfig { ppq, beats_per_bar } => write!(
                f,
                "时钟配置无效：每拍脉冲数 {}，每小节拍数 {}（允许范围：脉冲 1..={}，拍数 1..={}）",
                ppq, beats_per_bar, MAX_PPQ, MAX_BEATS_PER_BAR
            ),
            Self::InvalidBpm { bpm } => write!(
                f,
                "速度设置无效：{} BPM（允许范围：{}..={}）",
                bpm, MIN_BPM, MAX_BPM
            ),
            Self::TrackOutOfBounds {
                track_index,
                track_count,
            } => write!(
                f,
                "音轨索引越界：索引 {} 超出当前音轨总数 {}",
                track_index, track_count
            ),
            Self::SceneOutOfBounds {
                scene_index,
                scene_count,
            } => write!(
                f,
                "场景索引越界：索引 {} 超出当前场景总数 {}",
                scene_index, scene_count
            ),
            Self::EmptyIdentifier { field } => write!(f, "字段“{}”不能为空", field),
            Self::DuplicateClipId { clip_id } => {
                write!(f, "片段标识重复：“{}”已存在于触发矩阵中", clip_id)
            }
            Self::InvalidClipLength {
                clip_id,
                length_bars,
            } => write!(
                f,
                "片段“{}”小节长度无效：{}（必须大于等于 1）",
                clip_id, length_bars
            ),
            Self::InvalidMidiChannel { midi_channel } => write!(
                f,
                "MIDI 通道编号无效：{}（允许范围：0..={}）",
                midi_channel, MAX_MIDI_CHANNEL
            ),
            Self::InvalidMidiNote { note } => write!(
                f,
                "MIDI 触发音符无效：{}（允许范围：0..={}）",
                note, MAX_MIDI_NOTE
            ),
            Self::InvalidFollowActionTarget {
                target_scene,
                scene_count,
            } => write!(
                f,
                "后续动作目标场景无效：目标索引 {} 超出场景总数 {}",
                target_scene, scene_count
            ),
            Self::InvalidFollowChainLimit { max_chain_steps } => write!(
                f,
                "后续动作链上限无效：{}（允许范围：0..={}）",
                max_chain_steps, MAX_FOLLOW_CHAIN_DEPTH
            ),
            Self::EmptySlot {
                track_index,
                scene_index,
            } => write!(
                f,
                "目标槽位为空：音轨 {}，场景 {} 未绑定可触发片段",
                track_index, scene_index
            ),
            Self::PendingQueueFull { limit } => {
                write!(f, "待执行触发队列已满：最多允许 {} 条待处理指令", limit)
            }
            Self::PanicLatched => write!(f, "紧急停机保护已锁定，须经操作员确认解除后方可重新触发"),
            Self::PanicNotLatched => write!(f, "当前未处于紧急停机锁定状态，无需解除"),
            Self::EmptyPanicReason => write!(f, "紧急停机原因不能为空"),
            Self::EmptyOperatorAck => write!(f, "解除紧急停机必须提供非空操作员确认标识"),
            Self::TickMovedBackward {
                current_tick,
                target_tick,
            } => write!(
                f,
                "时钟禁止回退：当前脉冲 {}，目标脉冲 {}",
                current_tick, target_tick
            ),
            Self::TickOverflow => write!(f, "时钟脉冲计算发生整数溢出"),
            Self::FollowChainExceeded { track_index, depth } => write!(
                f,
                "音轨 {} 后续动作连续触发深度达到上限 {}，已触发防循环熔断",
                track_index, depth
            ),
        }
    }
}

impl Error for SceneTriggerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TriggerQuantization {
    Immediate,
    Beat,
    HalfBar,
    Bar,
    TwoBars,
    FourBars,
    EightBars,
}

impl TriggerQuantization {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Immediate => "立即",
            Self::Beat => "1 拍",
            Self::HalfBar => "半小节",
            Self::Bar => "1 小节",
            Self::TwoBars => "2 小节",
            Self::FourBars => "4 小节",
            Self::EightBars => "8 小节",
        }
    }

    pub fn grid_ticks(self, ppq: u32, beats_per_bar: u32) -> Result<u64, SceneTriggerError> {
        let ppq_u64 = u64::from(ppq);
        let bar_ticks = ppq_u64
            .checked_mul(u64::from(beats_per_bar))
            .ok_or(SceneTriggerError::TickOverflow)?;
        let ticks = match self {
            Self::Immediate => 1,
            Self::Beat => ppq_u64,
            Self::HalfBar => (bar_ticks / 2).max(1),
            Self::Bar => bar_ticks,
            Self::TwoBars => bar_ticks
                .checked_mul(2)
                .ok_or(SceneTriggerError::TickOverflow)?,
            Self::FourBars => bar_ticks
                .checked_mul(4)
                .ok_or(SceneTriggerError::TickOverflow)?,
            Self::EightBars => bar_ticks
                .checked_mul(8)
                .ok_or(SceneTriggerError::TickOverflow)?,
        };
        Ok(ticks.max(1))
    }

    pub fn next_boundary_tick(
        self,
        current_tick: u64,
        ppq: u32,
        beats_per_bar: u32,
    ) -> Result<u64, SceneTriggerError> {
        if self == Self::Immediate {
            return Ok(current_tick);
        }
        let grid = self.grid_ticks(ppq, beats_per_bar)?;
        let remainder = current_tick % grid;
        if remainder == 0 {
            return Ok(current_tick);
        }
        current_tick
            .checked_add(grid - remainder)
            .ok_or(SceneTriggerError::TickOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowActionKind {
    None,
    Stop,
    PlayAgain,
    Previous,
    Next,
    First,
    Last,
    JumpTo { scene_index: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowActionSpec {
    pub action: FollowActionKind,
    pub delay_bars: u32,
    pub max_chain_steps: u32,
}

impl Default for FollowActionSpec {
    fn default() -> Self {
        Self {
            action: FollowActionKind::None,
            delay_bars: 1,
            max_chain_steps: 16,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSlotSpec {
    pub clip_id: String,
    pub label: String,
    pub track_index: usize,
    pub scene_index: usize,
    pub length_bars: u32,
    pub looping: bool,
    pub quantization: Option<TriggerQuantization>,
    pub follow_action: FollowActionSpec,
    pub midi_channel: u8,
    pub trigger_note: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneRowSpec {
    pub scene_id: String,
    pub scene_name: String,
    pub bpm_override: Option<u32>,
    pub default_quantization: TriggerQuantization,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotLaunchState {
    Empty,
    Stopped,
    Queued {
        launch_tick: u64,
    },
    Playing {
        started_tick: u64,
        playhead_ticks: u64,
    },
    Stopping {
        stop_tick: u64,
    },
    PanicHalted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionCommand {
    LaunchClip {
        track_index: usize,
        scene_index: usize,
    },
    StopTrack {
        track_index: usize,
    },
    FollowTrigger {
        track_index: usize,
        source_scene: usize,
        action: FollowActionKind,
        chain_depth: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledTransition {
    pub sequence_id: u64,
    pub scheduled_tick: u64,
    pub command: TransitionCommand,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditEventKind {
    ClipQueued {
        track_index: usize,
        scene_index: usize,
        scheduled_tick: u64,
    },
    SceneQueued {
        scene_index: usize,
        scheduled_tick: u64,
        affected_tracks: usize,
    },
    ClipStarted {
        track_index: usize,
        scene_index: usize,
        clip_id: String,
    },
    ClipStopped {
        track_index: usize,
        scene_index: usize,
    },
    TrackStopQueued {
        track_index: usize,
        scheduled_tick: u64,
    },
    FollowActionTriggered {
        track_index: usize,
        from_scene: usize,
        action: FollowActionKind,
        chain_depth: u32,
    },
    FollowActionCircuitBroken {
        track_index: usize,
        depth: u32,
    },
    PanicActivated {
        reason: String,
        halted_clips: usize,
        cancelled_transitions: usize,
        all_notes_off_channels: Vec<u8>,
    },
    PanicCleared {
        operator_ack: String,
        restored_slots: usize,
    },
    BpmChanged {
        bpm: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub sequence_id: u64,
    pub tick: u64,
    pub kind: AuditEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanicReport {
    pub tick: u64,
    pub reason: String,
    pub halted_clips: usize,
    pub cancelled_transitions: usize,
    pub all_notes_off_channels: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriggerAuditSummary {
    pub current_tick: u64,
    pub bpm: u32,
    pub panic_latched: bool,
    pub track_count: usize,
    pub scene_count: usize,
    pub playing_count: usize,
    pub queued_count: usize,
    pub stopping_count: usize,
    pub halted_count: usize,
    pub stopped_count: usize,
    pub empty_count: usize,
    pub active_midi_channels: Vec<u8>,
    pub pending_transition_count: usize,
    pub audit_event_count: usize,
    pub fingerprint_fnv1a64: u64,
}

impl TriggerAuditSummary {
    pub fn format_zh(&self) -> String {
        let panic_text = if self.panic_latched {
            "已锁定"
        } else {
            "正常"
        };
        format!(
            "脉冲 {} | 速度 {} BPM | 保护 {} | 播放 {} / 排队 {} / 停止中 {} / 急停 {} / 已停 {} / 空 {} | 待执行 {} | 审计 {} | 指纹 {:016x}",
            self.current_tick,
            self.bpm,
            panic_text,
            self.playing_count,
            self.queued_count,
            self.stopping_count,
            self.halted_count,
            self.stopped_count,
            self.empty_count,
            self.pending_transition_count,
            self.audit_event_count,
            self.fingerprint_fnv1a64
        )
    }
}

#[derive(Debug, Clone)]
pub struct LiveSceneTriggerMatrix {
    track_count: usize,
    scene_count: usize,
    ppq: u32,
    beats_per_bar: u32,
    bpm: u32,
    current_tick: u64,
    global_quantization: TriggerQuantization,
    follow_actions_enabled: bool,
    panic_latched: bool,
    next_sequence_id: u64,
    scenes: Vec<SceneRowSpec>,
    clips: BTreeMap<(usize, usize), ClipSlotSpec>,
    states: BTreeMap<(usize, usize), SlotLaunchState>,
    follow_chain_depth: BTreeMap<usize, u32>,
    pending_transitions: Vec<ScheduledTransition>,
    audit_events: Vec<AuditEvent>,
}

impl LiveSceneTriggerMatrix {
    pub fn new(
        track_count: usize,
        scene_count: usize,
        ppq: u32,
        beats_per_bar: u32,
        bpm: u32,
        global_quantization: TriggerQuantization,
    ) -> Result<Self, SceneTriggerError> {
        if track_count == 0
            || track_count > MAX_TRACK_COUNT
            || scene_count == 0
            || scene_count > MAX_SCENE_COUNT
        {
            return Err(SceneTriggerError::InvalidMatrixDimensions {
                track_count,
                scene_count,
            });
        }
        if ppq == 0 || ppq > MAX_PPQ || beats_per_bar == 0 || beats_per_bar > MAX_BEATS_PER_BAR {
            return Err(SceneTriggerError::InvalidClockConfig { ppq, beats_per_bar });
        }
        if !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return Err(SceneTriggerError::InvalidBpm { bpm });
        }

        let mut scenes = Vec::with_capacity(scene_count);
        for index in 0..scene_count {
            scenes.push(SceneRowSpec {
                scene_id: format!("scene_{}", index + 1),
                scene_name: format!("场景 {}", index + 1),
                bpm_override: None,
                default_quantization: global_quantization,
            });
        }

        let mut states = BTreeMap::new();
        for track in 0..track_count {
            for scene in 0..scene_count {
                states.insert((track, scene), SlotLaunchState::Empty);
            }
        }

        Ok(Self {
            track_count,
            scene_count,
            ppq,
            beats_per_bar,
            bpm,
            current_tick: 0,
            global_quantization,
            follow_actions_enabled: true,
            panic_latched: false,
            next_sequence_id: 1,
            scenes,
            clips: BTreeMap::new(),
            states,
            follow_chain_depth: BTreeMap::new(),
            pending_transitions: Vec::new(),
            audit_events: Vec::new(),
        })
    }

    pub fn track_count(&self) -> usize {
        self.track_count
    }

    pub fn scene_count(&self) -> usize {
        self.scene_count
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn bpm(&self) -> u32 {
        self.bpm
    }

    pub fn is_panic_latched(&self) -> bool {
        self.panic_latched
    }

    pub fn set_follow_actions_enabled(&mut self, enabled: bool) {
        self.follow_actions_enabled = enabled;
    }

    pub fn set_global_quantization(&mut self, quantization: TriggerQuantization) {
        self.global_quantization = quantization;
    }

    pub fn slot_state(
        &self,
        track_index: usize,
        scene_index: usize,
    ) -> Result<SlotLaunchState, SceneTriggerError> {
        self.ensure_coords(track_index, scene_index)?;
        Ok(self
            .states
            .get(&(track_index, scene_index))
            .copied()
            .unwrap_or(SlotLaunchState::Empty))
    }

    pub fn pending_transitions(&self) -> &[ScheduledTransition] {
        &self.pending_transitions
    }

    pub fn audit_events(&self) -> &[AuditEvent] {
        &self.audit_events
    }

    pub fn set_scene(
        &mut self,
        scene_index: usize,
        spec: SceneRowSpec,
    ) -> Result<(), SceneTriggerError> {
        if scene_index >= self.scene_count {
            return Err(SceneTriggerError::SceneOutOfBounds {
                scene_index,
                scene_count: self.scene_count,
            });
        }
        if spec.scene_id.trim().is_empty() {
            return Err(SceneTriggerError::EmptyIdentifier { field: "scene_id" });
        }
        if spec.scene_name.trim().is_empty() {
            return Err(SceneTriggerError::EmptyIdentifier {
                field: "scene_name",
            });
        }
        if let Some(bpm) = spec.bpm_override {
            if !(MIN_BPM..=MAX_BPM).contains(&bpm) {
                return Err(SceneTriggerError::InvalidBpm { bpm });
            }
        }
        self.scenes[scene_index] = spec;
        Ok(())
    }

    pub fn set_clip(&mut self, spec: ClipSlotSpec) -> Result<(), SceneTriggerError> {
        self.ensure_coords(spec.track_index, spec.scene_index)?;
        if spec.clip_id.trim().is_empty() {
            return Err(SceneTriggerError::EmptyIdentifier { field: "clip_id" });
        }
        if spec.label.trim().is_empty() {
            return Err(SceneTriggerError::EmptyIdentifier { field: "label" });
        }
        if spec.length_bars == 0 {
            return Err(SceneTriggerError::InvalidClipLength {
                clip_id: spec.clip_id,
                length_bars: spec.length_bars,
            });
        }
        if spec.midi_channel > MAX_MIDI_CHANNEL {
            return Err(SceneTriggerError::InvalidMidiChannel {
                midi_channel: spec.midi_channel,
            });
        }
        if let Some(note) = spec.trigger_note {
            if note > MAX_MIDI_NOTE {
                return Err(SceneTriggerError::InvalidMidiNote { note });
            }
        }
        if spec.follow_action.max_chain_steps > MAX_FOLLOW_CHAIN_DEPTH {
            return Err(SceneTriggerError::InvalidFollowChainLimit {
                max_chain_steps: spec.follow_action.max_chain_steps,
            });
        }
        if let FollowActionKind::JumpTo { scene_index } = spec.follow_action.action {
            if scene_index >= self.scene_count {
                return Err(SceneTriggerError::InvalidFollowActionTarget {
                    target_scene: scene_index,
                    scene_count: self.scene_count,
                });
            }
        }

        let target_key = (spec.track_index, spec.scene_index);
        for (key, existing) in &self.clips {
            if *key != target_key && existing.clip_id == spec.clip_id {
                return Err(SceneTriggerError::DuplicateClipId {
                    clip_id: spec.clip_id,
                });
            }
        }

        self.clips.insert(target_key, spec);
        let initial_state = if self.panic_latched {
            SlotLaunchState::PanicHalted
        } else {
            SlotLaunchState::Stopped
        };
        self.states.insert(target_key, initial_state);
        Ok(())
    }

    pub fn trigger_clip(
        &mut self,
        track_index: usize,
        scene_index: usize,
        quantization_override: Option<TriggerQuantization>,
    ) -> Result<u64, SceneTriggerError> {
        if self.panic_latched {
            return Err(SceneTriggerError::PanicLatched);
        }
        self.ensure_coords(track_index, scene_index)?;
        let clip =
            self.clips
                .get(&(track_index, scene_index))
                .ok_or(SceneTriggerError::EmptySlot {
                    track_index,
                    scene_index,
                })?;
        let quantization = quantization_override
            .or(clip.quantization)
            .unwrap_or(self.scenes[scene_index].default_quantization);
        let scheduled_tick =
            quantization.next_boundary_tick(self.current_tick, self.ppq, self.beats_per_bar)?;
        self.cancel_pending_for_track(track_index);
        self.enqueue_transition(
            scheduled_tick,
            TransitionCommand::LaunchClip {
                track_index,
                scene_index,
            },
        )?;
        self.states.insert(
            (track_index, scene_index),
            SlotLaunchState::Queued {
                launch_tick: scheduled_tick,
            },
        );
        self.follow_chain_depth.insert(track_index, 0);
        self.push_audit(AuditEventKind::ClipQueued {
            track_index,
            scene_index,
            scheduled_tick,
        });
        Ok(scheduled_tick)
    }

    pub fn trigger_scene(
        &mut self,
        scene_index: usize,
        quantization_override: Option<TriggerQuantization>,
    ) -> Result<u64, SceneTriggerError> {
        if self.panic_latched {
            return Err(SceneTriggerError::PanicLatched);
        }
        if scene_index >= self.scene_count {
            return Err(SceneTriggerError::SceneOutOfBounds {
                scene_index,
                scene_count: self.scene_count,
            });
        }
        let quantization =
            quantization_override.unwrap_or(self.scenes[scene_index].default_quantization);
        let scheduled_tick =
            quantization.next_boundary_tick(self.current_tick, self.ppq, self.beats_per_bar)?;
        let mut affected_tracks = 0usize;
        for track_index in 0..self.track_count {
            self.cancel_pending_for_track(track_index);
            if self.clips.contains_key(&(track_index, scene_index)) {
                self.enqueue_transition(
                    scheduled_tick,
                    TransitionCommand::LaunchClip {
                        track_index,
                        scene_index,
                    },
                )?;
                self.states.insert(
                    (track_index, scene_index),
                    SlotLaunchState::Queued {
                        launch_tick: scheduled_tick,
                    },
                );
                self.follow_chain_depth.insert(track_index, 0);
                affected_tracks += 1;
            } else if self.find_playing_scene(track_index).is_some() {
                self.enqueue_transition(
                    scheduled_tick,
                    TransitionCommand::StopTrack { track_index },
                )?;
                if let Some(playing_scene) = self.find_playing_scene(track_index) {
                    self.states.insert(
                        (track_index, playing_scene),
                        SlotLaunchState::Stopping {
                            stop_tick: scheduled_tick,
                        },
                    );
                }
                affected_tracks += 1;
            }
        }
        self.push_audit(AuditEventKind::SceneQueued {
            scene_index,
            scheduled_tick,
            affected_tracks,
        });
        Ok(scheduled_tick)
    }

    pub fn stop_track(
        &mut self,
        track_index: usize,
        quantization_override: Option<TriggerQuantization>,
    ) -> Result<u64, SceneTriggerError> {
        if track_index >= self.track_count {
            return Err(SceneTriggerError::TrackOutOfBounds {
                track_index,
                track_count: self.track_count,
            });
        }
        let quantization = quantization_override.unwrap_or(self.global_quantization);
        let scheduled_tick =
            quantization.next_boundary_tick(self.current_tick, self.ppq, self.beats_per_bar)?;
        self.cancel_pending_for_track(track_index);
        self.enqueue_transition(scheduled_tick, TransitionCommand::StopTrack { track_index })?;
        if let Some(playing_scene) = self.find_playing_scene(track_index) {
            self.states.insert(
                (track_index, playing_scene),
                SlotLaunchState::Stopping {
                    stop_tick: scheduled_tick,
                },
            );
        }
        self.push_audit(AuditEventKind::TrackStopQueued {
            track_index,
            scheduled_tick,
        });
        Ok(scheduled_tick)
    }

    pub fn stop_all_quantized(
        &mut self,
        quantization_override: Option<TriggerQuantization>,
    ) -> Result<u64, SceneTriggerError> {
        let quantization = quantization_override.unwrap_or(self.global_quantization);
        let scheduled_tick =
            quantization.next_boundary_tick(self.current_tick, self.ppq, self.beats_per_bar)?;
        for track_index in 0..self.track_count {
            let _ = self.stop_track(track_index, Some(quantization))?;
        }
        Ok(scheduled_tick)
    }

    pub fn cancel_queued_for_track(
        &mut self,
        track_index: usize,
    ) -> Result<usize, SceneTriggerError> {
        if track_index >= self.track_count {
            return Err(SceneTriggerError::TrackOutOfBounds {
                track_index,
                track_count: self.track_count,
            });
        }
        Ok(self.cancel_pending_for_track(track_index))
    }

    pub fn trigger_panic(&mut self, reason: &str) -> Result<PanicReport, SceneTriggerError> {
        let trimmed = reason.trim();
        if trimmed.is_empty() {
            return Err(SceneTriggerError::EmptyPanicReason);
        }
        let cancelled_transitions = self.pending_transitions.len();
        self.pending_transitions.clear();
        self.panic_latched = true;

        let mut halted_clips = 0usize;
        let mut channel_set = BTreeSet::new();
        for (&(track, scene), state) in self.states.iter_mut() {
            let was_active = matches!(
                state,
                SlotLaunchState::Queued { .. }
                    | SlotLaunchState::Playing { .. }
                    | SlotLaunchState::Stopping { .. }
            );
            if was_active {
                halted_clips += 1;
            }
            if self.clips.contains_key(&(track, scene)) {
                if let Some(clip) = self.clips.get(&(track, scene)) {
                    if was_active {
                        channel_set.insert(clip.midi_channel);
                    }
                }
                *state = SlotLaunchState::PanicHalted;
            } else {
                *state = SlotLaunchState::Empty;
            }
        }
        self.follow_chain_depth.clear();
        let all_notes_off_channels: Vec<u8> = channel_set.into_iter().collect();
        self.push_audit(AuditEventKind::PanicActivated {
            reason: trimmed.to_string(),
            halted_clips,
            cancelled_transitions,
            all_notes_off_channels: all_notes_off_channels.clone(),
        });
        Ok(PanicReport {
            tick: self.current_tick,
            reason: trimmed.to_string(),
            halted_clips,
            cancelled_transitions,
            all_notes_off_channels,
        })
    }

    pub fn clear_panic(&mut self, operator_ack: &str) -> Result<usize, SceneTriggerError> {
        if !self.panic_latched {
            return Err(SceneTriggerError::PanicNotLatched);
        }
        let trimmed = operator_ack.trim();
        if trimmed.is_empty() {
            return Err(SceneTriggerError::EmptyOperatorAck);
        }
        let mut restored_slots = 0usize;
        for (&key, state) in self.states.iter_mut() {
            if *state == SlotLaunchState::PanicHalted {
                *state = if self.clips.contains_key(&key) {
                    restored_slots += 1;
                    SlotLaunchState::Stopped
                } else {
                    SlotLaunchState::Empty
                };
            }
        }
        self.panic_latched = false;
        self.push_audit(AuditEventKind::PanicCleared {
            operator_ack: trimmed.to_string(),
            restored_slots,
        });
        Ok(restored_slots)
    }

    pub fn advance_to_tick(&mut self, target_tick: u64) -> Result<usize, SceneTriggerError> {
        if target_tick < self.current_tick {
            return Err(SceneTriggerError::TickMovedBackward {
                current_tick: self.current_tick,
                target_tick,
            });
        }
        if self.panic_latched {
            return Err(SceneTriggerError::PanicLatched);
        }

        let mut executed = 0usize;
        loop {
            let next_due = self
                .pending_transitions
                .iter()
                .enumerate()
                .filter(|(_, t)| t.scheduled_tick <= target_tick)
                .min_by_key(|(_, t)| (t.scheduled_tick, t.sequence_id))
                .map(|(idx, t)| (idx, *t));

            let Some((idx, transition)) = next_due else {
                break;
            };
            self.pending_transitions.remove(idx);
            self.current_tick = transition.scheduled_tick;
            self.execute_transition(transition.command)?;
            executed += 1;
        }

        self.current_tick = target_tick;
        let bar_ticks = u64::from(self.ppq)
            .checked_mul(u64::from(self.beats_per_bar))
            .ok_or(SceneTriggerError::TickOverflow)?;

        let active_keys: Vec<(usize, usize, u64)> = self
            .states
            .iter()
            .filter_map(|(&(track, scene), state)| match *state {
                SlotLaunchState::Playing { started_tick, .. } => Some((track, scene, started_tick)),
                _ => None,
            })
            .collect();

        for (track, scene, started_tick) in active_keys {
            let elapsed = target_tick.saturating_sub(started_tick);
            if let Some(clip) = self.clips.get(&(track, scene)) {
                let clip_ticks = bar_ticks
                    .checked_mul(u64::from(clip.length_bars))
                    .ok_or(SceneTriggerError::TickOverflow)?
                    .max(1);
                let playhead = if clip.looping {
                    elapsed % clip_ticks
                } else {
                    elapsed.min(clip_ticks)
                };
                self.states.insert(
                    (track, scene),
                    SlotLaunchState::Playing {
                        started_tick,
                        playhead_ticks: playhead,
                    },
                );
            }
        }

        Ok(executed)
    }

    pub fn audit_summary(&self) -> TriggerAuditSummary {
        let mut playing_count = 0usize;
        let mut queued_count = 0usize;
        let mut stopping_count = 0usize;
        let mut halted_count = 0usize;
        let mut stopped_count = 0usize;
        let mut empty_count = 0usize;
        let mut active_channels = BTreeSet::new();

        for (&key, state) in &self.states {
            match *state {
                SlotLaunchState::Empty => empty_count += 1,
                SlotLaunchState::Stopped => stopped_count += 1,
                SlotLaunchState::Queued { .. } => queued_count += 1,
                SlotLaunchState::Playing { .. } => {
                    playing_count += 1;
                    if let Some(clip) = self.clips.get(&key) {
                        active_channels.insert(clip.midi_channel);
                    }
                }
                SlotLaunchState::Stopping { .. } => {
                    stopping_count += 1;
                    if let Some(clip) = self.clips.get(&key) {
                        active_channels.insert(clip.midi_channel);
                    }
                }
                SlotLaunchState::PanicHalted => halted_count += 1,
            }
        }

        TriggerAuditSummary {
            current_tick: self.current_tick,
            bpm: self.bpm,
            panic_latched: self.panic_latched,
            track_count: self.track_count,
            scene_count: self.scene_count,
            playing_count,
            queued_count,
            stopping_count,
            halted_count,
            stopped_count,
            empty_count,
            active_midi_channels: active_channels.into_iter().collect(),
            pending_transition_count: self.pending_transitions.len(),
            audit_event_count: self.audit_events.len(),
            fingerprint_fnv1a64: self.compute_fingerprint(),
        }
    }

    fn execute_transition(&mut self, command: TransitionCommand) -> Result<(), SceneTriggerError> {
        match command {
            TransitionCommand::LaunchClip {
                track_index,
                scene_index,
            } => {
                self.activate_clip(track_index, scene_index, 0)?;
            }
            TransitionCommand::StopTrack { track_index } => {
                self.stop_track_immediate(track_index);
            }
            TransitionCommand::FollowTrigger {
                track_index,
                source_scene,
                action,
                chain_depth,
            } => {
                if !self.follow_actions_enabled {
                    return Ok(());
                }
                let next_depth = chain_depth.saturating_add(1);
                let max_depth = self
                    .clips
                    .get(&(track_index, source_scene))
                    .map(|c| c.follow_action.max_chain_steps)
                    .unwrap_or(MAX_FOLLOW_CHAIN_DEPTH);
                if next_depth > max_depth || next_depth > MAX_FOLLOW_CHAIN_DEPTH {
                    self.stop_track_immediate(track_index);
                    self.push_audit(AuditEventKind::FollowActionCircuitBroken {
                        track_index,
                        depth: next_depth,
                    });
                    return Err(SceneTriggerError::FollowChainExceeded {
                        track_index,
                        depth: next_depth,
                    });
                }

                self.push_audit(AuditEventKind::FollowActionTriggered {
                    track_index,
                    from_scene: source_scene,
                    action,
                    chain_depth: next_depth,
                });

                let target_scene = self.resolve_follow_target(track_index, source_scene, action);
                match target_scene {
                    Some(scene_index) => {
                        if self.clips.contains_key(&(track_index, scene_index)) {
                            self.activate_clip(track_index, scene_index, next_depth)?;
                        } else {
                            self.stop_track_immediate(track_index);
                        }
                    }
                    None => self.stop_track_immediate(track_index),
                }
            }
        }
        Ok(())
    }

    fn activate_clip(
        &mut self,
        track_index: usize,
        scene_index: usize,
        chain_depth: u32,
    ) -> Result<(), SceneTriggerError> {
        self.stop_track_immediate(track_index);
        let Some(clip) = self.clips.get(&(track_index, scene_index)).cloned() else {
            return Err(SceneTriggerError::EmptySlot {
                track_index,
                scene_index,
            });
        };
        if let Some(scene_bpm) = self.scenes[scene_index].bpm_override {
            if scene_bpm != self.bpm {
                self.bpm = scene_bpm;
                self.push_audit(AuditEventKind::BpmChanged { bpm: scene_bpm });
            }
        }
        self.states.insert(
            (track_index, scene_index),
            SlotLaunchState::Playing {
                started_tick: self.current_tick,
                playhead_ticks: 0,
            },
        );
        self.follow_chain_depth.insert(track_index, chain_depth);
        self.push_audit(AuditEventKind::ClipStarted {
            track_index,
            scene_index,
            clip_id: clip.clip_id.clone(),
        });

        if self.follow_actions_enabled
            && clip.follow_action.action != FollowActionKind::None
            && clip.follow_action.delay_bars > 0
        {
            let bar_ticks = u64::from(self.ppq)
                .checked_mul(u64::from(self.beats_per_bar))
                .ok_or(SceneTriggerError::TickOverflow)?;
            let delay_ticks = bar_ticks
                .checked_mul(u64::from(clip.follow_action.delay_bars))
                .ok_or(SceneTriggerError::TickOverflow)?;
            let due_tick = self
                .current_tick
                .checked_add(delay_ticks)
                .ok_or(SceneTriggerError::TickOverflow)?;
            self.enqueue_transition(
                due_tick,
                TransitionCommand::FollowTrigger {
                    track_index,
                    source_scene: scene_index,
                    action: clip.follow_action.action,
                    chain_depth,
                },
            )?;
        }
        Ok(())
    }

    fn resolve_follow_target(
        &self,
        track_index: usize,
        source_scene: usize,
        action: FollowActionKind,
    ) -> Option<usize> {
        match action {
            FollowActionKind::None | FollowActionKind::Stop => None,
            FollowActionKind::PlayAgain => Some(source_scene),
            FollowActionKind::Previous => {
                if source_scene > 0 {
                    Some(source_scene - 1)
                } else {
                    Some(self.scene_count - 1)
                }
            }
            FollowActionKind::Next => {
                if source_scene + 1 < self.scene_count {
                    Some(source_scene + 1)
                } else {
                    Some(0)
                }
            }
            FollowActionKind::First => {
                (0..self.scene_count).find(|&scene| self.clips.contains_key(&(track_index, scene)))
            }
            FollowActionKind::Last => (0..self.scene_count)
                .rev()
                .find(|&scene| self.clips.contains_key(&(track_index, scene))),
            FollowActionKind::JumpTo { scene_index } => {
                if scene_index < self.scene_count {
                    Some(scene_index)
                } else {
                    None
                }
            }
        }
    }

    fn stop_track_immediate(&mut self, track_index: usize) {
        for scene_index in 0..self.scene_count {
            let key = (track_index, scene_index);
            if let Some(state) = self.states.get(&key).copied() {
                let active = matches!(
                    state,
                    SlotLaunchState::Playing { .. }
                        | SlotLaunchState::Queued { .. }
                        | SlotLaunchState::Stopping { .. }
                );
                if active {
                    self.states.insert(key, SlotLaunchState::Stopped);
                    self.push_audit(AuditEventKind::ClipStopped {
                        track_index,
                        scene_index,
                    });
                }
            }
        }
    }

    fn find_playing_scene(&self, track_index: usize) -> Option<usize> {
        (0..self.scene_count).find(|&scene_index| {
            matches!(
                self.states.get(&(track_index, scene_index)),
                Some(SlotLaunchState::Playing { .. })
            )
        })
    }

    fn cancel_pending_for_track(&mut self, track_index: usize) -> usize {
        let before = self.pending_transitions.len();
        self.pending_transitions.retain(|t| match t.command {
            TransitionCommand::LaunchClip {
                track_index: ti, ..
            }
            | TransitionCommand::StopTrack { track_index: ti }
            | TransitionCommand::FollowTrigger {
                track_index: ti, ..
            } => ti != track_index,
        });
        for scene_index in 0..self.scene_count {
            let key = (track_index, scene_index);
            if matches!(
                self.states.get(&key),
                Some(SlotLaunchState::Queued { .. } | SlotLaunchState::Stopping { .. })
            ) {
                let fallback = if self.clips.contains_key(&key) {
                    SlotLaunchState::Stopped
                } else {
                    SlotLaunchState::Empty
                };
                self.states.insert(key, fallback);
            }
        }
        before.saturating_sub(self.pending_transitions.len())
    }

    fn enqueue_transition(
        &mut self,
        scheduled_tick: u64,
        command: TransitionCommand,
    ) -> Result<(), SceneTriggerError> {
        if self.pending_transitions.len() >= MAX_PENDING_TRANSITIONS {
            return Err(SceneTriggerError::PendingQueueFull {
                limit: MAX_PENDING_TRANSITIONS,
            });
        }
        let sequence_id = self.next_sequence_id;
        self.next_sequence_id = self.next_sequence_id.saturating_add(1);
        self.pending_transitions.push(ScheduledTransition {
            sequence_id,
            scheduled_tick,
            command,
        });
        self.pending_transitions
            .sort_by_key(|t| (t.scheduled_tick, t.sequence_id));
        Ok(())
    }

    fn push_audit(&mut self, kind: AuditEventKind) {
        if self.audit_events.len() >= MAX_AUDIT_EVENTS {
            self.audit_events.remove(0);
        }
        let sequence_id = self.next_sequence_id;
        self.next_sequence_id = self.next_sequence_id.saturating_add(1);
        self.audit_events.push(AuditEvent {
            sequence_id,
            tick: self.current_tick,
            kind,
        });
    }

    fn ensure_coords(
        &self,
        track_index: usize,
        scene_index: usize,
    ) -> Result<(), SceneTriggerError> {
        if track_index >= self.track_count {
            return Err(SceneTriggerError::TrackOutOfBounds {
                track_index,
                track_count: self.track_count,
            });
        }
        if scene_index >= self.scene_count {
            return Err(SceneTriggerError::SceneOutOfBounds {
                scene_index,
                scene_count: self.scene_count,
            });
        }
        Ok(())
    }

    fn compute_fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv_update_u64(&mut hash, self.current_tick);
        fnv_update_u64(&mut hash, u64::from(self.bpm));
        fnv_update_u64(&mut hash, u64::from(self.ppq));
        fnv_update_u64(&mut hash, u64::from(self.beats_per_bar));
        fnv_update_u64(&mut hash, u64::from(self.panic_latched));
        fnv_update_u64(&mut hash, self.track_count as u64);
        fnv_update_u64(&mut hash, self.scene_count as u64);
        for (&(track, scene), state) in &self.states {
            fnv_update_u64(&mut hash, track as u64);
            fnv_update_u64(&mut hash, scene as u64);
            match *state {
                SlotLaunchState::Empty => fnv_update_u64(&mut hash, 0),
                SlotLaunchState::Stopped => fnv_update_u64(&mut hash, 1),
                SlotLaunchState::Queued { launch_tick } => {
                    fnv_update_u64(&mut hash, 2);
                    fnv_update_u64(&mut hash, launch_tick);
                }
                SlotLaunchState::Playing {
                    started_tick,
                    playhead_ticks,
                } => {
                    fnv_update_u64(&mut hash, 3);
                    fnv_update_u64(&mut hash, started_tick);
                    fnv_update_u64(&mut hash, playhead_ticks);
                }
                SlotLaunchState::Stopping { stop_tick } => {
                    fnv_update_u64(&mut hash, 4);
                    fnv_update_u64(&mut hash, stop_tick);
                }
                SlotLaunchState::PanicHalted => fnv_update_u64(&mut hash, 5),
            }
        }
        hash
    }
}

fn fnv_update_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}
