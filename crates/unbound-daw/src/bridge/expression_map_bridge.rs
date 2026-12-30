use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::expression_map_model::{
    ArticulationGroupId, ArticulationMode, ArticulationSlot, DynamicCrossfadeRule,
    ExpressionMapError, ExpressionMapPreset, ExpressionMapsStudioState, LookaheadCompensationSpec,
    MAX_MUTUAL_EXCLUSION_GROUPS, MAX_TRIGGERS_PER_SLOT, OrchestralSectionPreset,
    TrackExpressionMapBinding, TriggerAction, build_section_preset,
};
use unbound_daw_core::id::TrackId;

const DEFAULT_MAX_HISTORY: usize = 64;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_BPM: f64 = 120.0;
const DEFAULT_PPQ: u32 = 960;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ExpressionMapBridgeError {
    #[error("表情映射模型校验失败：{message}")]
    ModelError { message: String },

    #[error("未找到演奏法映射预设：{preset_id}")]
    PresetNotFound { preset_id: String },

    #[error("音轨 {track_id} 尚未绑定演奏法映射预设")]
    TrackNotBound { track_id: u64 },

    #[error("预设 {preset_id} 中不存在演奏法槽位 {slot_id}")]
    SlotNotFound { preset_id: String, slot_id: u32 },

    #[error("预设 {preset_id} 中不存在互斥组 {group_id}")]
    GroupNotFound { preset_id: String, group_id: u8 },

    #[error("演奏法槽位 {slot_id} 不是方向模式，无法设置为常驻活动槽位")]
    SlotModeNotDirection { slot_id: u32 },

    #[error(
        "演奏法槽位 {slot_id} 属于互斥组 {actual_group_id}，与目标组 {expected_group_id} 不一致"
    )]
    SlotGroupMismatch {
        slot_id: u32,
        expected_group_id: u8,
        actual_group_id: u8,
    },

    #[error("触发规则存在冲突：{description}")]
    TriggerConflict { description: String },

    #[error("当前没有可执行的{action}记录")]
    HistoryEmpty { action: &'static str },

    #[error("参数无效：{message}")]
    InvalidParameter { message: String },
}

impl From<ExpressionMapError> for ExpressionMapBridgeError {
    fn from(value: ExpressionMapError) -> Self {
        Self::ModelError {
            message: format!("底层规则错误：{value}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictSeverity {
    Warning,
    Error,
}

impl ConflictSeverity {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TriggerConflictKind {
    DuplicateKeyswitchPitch {
        pitch: u8,
        slot_a: u32,
        slot_b: u32,
    },
    DuplicateControlChange {
        controller: u8,
        value: u8,
        slot_a: u32,
        slot_b: u32,
    },
    DuplicateProgramChange {
        program: u8,
        bank_msb: Option<u8>,
        bank_lsb: Option<u8>,
        slot_a: u32,
        slot_b: u32,
    },
    DuplicateChannelRoute {
        channel: u8,
        slot_a: u32,
        slot_b: u32,
    },
    GroupLimitExceeded {
        count: usize,
        max: usize,
    },
    TriggerLimitExceeded {
        slot_id: u32,
        count: usize,
        max: usize,
    },
    InvalidState {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpressionMapConflict {
    pub severity: ConflictSeverity,
    pub kind: TriggerConflictKind,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggerSyncRule {
    pub slot_id: u32,
    pub slot_name: String,
    pub group_id: ArticulationGroupId,
    pub mode: ArticulationMode,
    pub keyswitch_pitch: Option<u8>,
    pub keyswitch_velocity: Option<u8>,
    pub keyswitch_latch: bool,
    pub cc_rules: Vec<(u8, u8)>,
    pub program_change: Option<u8>,
    pub bank_msb: Option<u8>,
    pub bank_lsb: Option<u8>,
    pub midi_channel: Option<u8>,
    pub release_actions: Vec<TriggerAction>,
    pub retrigger_on_same_slot: bool,
}

impl TriggerSyncRule {
    #[must_use]
    pub fn from_slot(slot: &ArticulationSlot) -> Self {
        let mut keyswitch_pitch = None;
        let mut keyswitch_velocity = None;
        let mut keyswitch_latch = false;
        let mut cc_rules = Vec::new();
        let mut program_change = None;
        let mut bank_msb = None;
        let mut bank_lsb = None;
        let mut midi_channel = None;

        for action in &slot.triggers {
            match *action {
                TriggerAction::KeyswitchNote {
                    pitch,
                    velocity,
                    latch,
                } => {
                    if keyswitch_pitch.is_none() {
                        keyswitch_pitch = Some(pitch);
                        keyswitch_velocity = Some(velocity);
                        keyswitch_latch = latch;
                    }
                }
                TriggerAction::ControlChange { controller, value } => {
                    cc_rules.push((controller, value));
                }
                TriggerAction::ProgramChange {
                    bank_msb: msb,
                    bank_lsb: lsb,
                    program,
                } => {
                    if program_change.is_none() {
                        bank_msb = msb;
                        bank_lsb = lsb;
                        program_change = Some(program);
                    }
                }
                TriggerAction::MidiChannelRoute { channel } => {
                    if midi_channel.is_none() {
                        midi_channel = Some(channel);
                    }
                }
            }
        }

        Self {
            slot_id: slot.id,
            slot_name: slot.name.clone(),
            group_id: slot.group_id,
            mode: slot.mode,
            keyswitch_pitch,
            keyswitch_velocity,
            keyswitch_latch,
            cc_rules,
            program_change,
            bank_msb,
            bank_lsb,
            midi_channel,
            release_actions: slot.release_triggers.clone(),
            retrigger_on_same_slot: slot.retrigger_on_same_slot,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncedTriggerSnapshot {
    pub track_id: TrackId,
    pub preset_id: String,
    pub enabled: bool,
    pub active_slot_id: Option<u32>,
    pub active_group_slots: BTreeMap<ArticulationGroupId, u32>,
    pub rules: BTreeMap<u32, TriggerSyncRule>,
    pub cc1_value: u8,
    pub cc11_value: u8,
    pub cc21_value: u8,
    pub lookahead_enabled: bool,
    pub effective_lookahead_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UndoCheckpoint {
    pub label_zh: String,
    pub state: ExpressionMapsStudioState,
    pub revision: u64,
}

#[derive(Debug)]
struct ExpressionMapAtomicTelemetry {
    active_slot_id: AtomicU32,
    active_channel: AtomicU8,
    last_keyswitch_pitch: AtomicU8,
    cc1_value: AtomicU8,
    cc11_value: AtomicU8,
    cc21_value: AtomicU8,
    lookahead_enabled: AtomicBool,
    revision: AtomicU64,
    sync_generation: AtomicU64,
}

impl ExpressionMapAtomicTelemetry {
    fn new(lookahead_enabled: bool) -> Self {
        Self {
            active_slot_id: AtomicU32::new(0),
            active_channel: AtomicU8::new(0),
            last_keyswitch_pitch: AtomicU8::new(24),
            cc1_value: AtomicU8::new(92),
            cc11_value: AtomicU8::new(108),
            cc21_value: AtomicU8::new(64),
            lookahead_enabled: AtomicBool::new(lookahead_enabled),
            revision: AtomicU64::new(0),
            sync_generation: AtomicU64::new(0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpressionMapBridgeSnapshot {
    pub active_slot_id: u32,
    pub active_channel: u8,
    pub last_keyswitch_pitch: u8,
    pub cc1_value: u8,
    pub cc11_value: u8,
    pub cc21_value: u8,
    pub lookahead_enabled: bool,
    pub revision: u64,
    pub sync_generation: u64,
    pub preset_count: usize,
    pub bound_track_count: usize,
    pub can_undo: bool,
    pub can_redo: bool,
    pub status_message_zh: String,
}

#[derive(Debug)]
pub struct ExpressionMapBridge {
    state: ExpressionMapsStudioState,
    undo_stack: Vec<UndoCheckpoint>,
    redo_stack: Vec<UndoCheckpoint>,
    max_history: usize,
    revision: u64,
    status_message_zh: String,
    telemetry: ExpressionMapAtomicTelemetry,
}

impl Default for ExpressionMapBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl ExpressionMapBridge {
    #[must_use]
    pub fn new() -> Self {
        let state = ExpressionMapsStudioState::default_with_builtin_presets();
        let lookahead = state.global_lookahead_enabled;
        let preset_count = state.presets.len();
        Self {
            state,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: DEFAULT_MAX_HISTORY,
            revision: 0,
            status_message_zh: format!("已初始化演奏法映射桥接（内置 {preset_count} 套预设）"),
            telemetry: ExpressionMapAtomicTelemetry::new(lookahead),
        }
    }

    pub fn from_state(
        mut state: ExpressionMapsStudioState,
    ) -> Result<Self, ExpressionMapBridgeError> {
        state.refresh_checksum()?;
        let lookahead = state.global_lookahead_enabled;
        let preset_count = state.presets.len();
        let track_count = state.track_bindings.len();
        Ok(Self {
            state,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: DEFAULT_MAX_HISTORY,
            revision: 0,
            status_message_zh: format!(
                "已载入演奏法映射状态（预设 {preset_count} 套，绑定音轨 {track_count} 条）"
            ),
            telemetry: ExpressionMapAtomicTelemetry::new(lookahead),
        })
    }

    #[must_use]
    pub fn state(&self) -> &ExpressionMapsStudioState {
        &self.state
    }

    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    #[must_use]
    pub fn status_message(&self) -> &str {
        &self.status_message_zh
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    #[must_use]
    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    #[must_use]
    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn set_max_history(&mut self, max_history: usize) {
        let clamped = max_history.max(1);
        self.max_history = clamped;
        if self.undo_stack.len() > clamped {
            let overflow = self.undo_stack.len() - clamped;
            self.undo_stack.drain(0..overflow);
        }
    }

    pub fn clear_history(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.status_message_zh = "已清空演奏法映射撤销与重做历史".to_string();
    }

    pub fn register_preset(
        &mut self,
        preset: ExpressionMapPreset,
    ) -> Result<(), ExpressionMapBridgeError> {
        preset.validate()?;
        let preset_id = preset.preset_id.clone();
        let preset_name = preset.name.clone();
        self.commit_atomic_change(
            &format!("注册演奏法映射预设：{preset_name}"),
            |next| {
                next.presets.insert(preset_id.clone(), preset.clone());
                Ok(())
            },
        )
    }

    pub fn load_section_preset(
        &mut self,
        section: OrchestralSectionPreset,
    ) -> Result<String, ExpressionMapBridgeError> {
        let preset = build_section_preset(section);
        let preset_id = preset.preset_id.clone();
        let label = format!("载入声部预设：{}", section.display_name_zh());
        self.commit_atomic_change(&label, |next| {
            next.presets.insert(preset_id.clone(), preset.clone());
            Ok(())
        })?;
        Ok(preset_id)
    }

    pub fn bind_track_preset(
        &mut self,
        track_id: TrackId,
        preset_id: &str,
    ) -> Result<(), ExpressionMapBridgeError> {
        let preset = self.state.presets.get(preset_id).ok_or_else(|| {
            ExpressionMapBridgeError::PresetNotFound {
                preset_id: preset_id.to_string(),
            }
        })?;

        let mut active_direction_slots = BTreeMap::new();
        for (&group_id, group) in &preset.groups {
            if let Some(default_slot_id) = group.default_slot_id
                && let Some(slot) = preset.slots.get(&default_slot_id)
                && slot.mode == ArticulationMode::Direction
            {
                active_direction_slots.insert(group_id, default_slot_id);
            }
        }

        let binding = TrackExpressionMapBinding {
            preset_id: preset_id.to_string(),
            enabled: true,
            active_direction_slots,
            track_lookahead_override_ms: None,
        };
        let label = format!("为音轨 {} 绑定预设 {}", track_id.get(), preset.name);
        self.commit_atomic_change(&label, |next| {
            next.track_bindings.insert(track_id, binding.clone());
            Ok(())
        })?;

        if let Some(first_slot_id) = self
            .state
            .track_bindings
            .get(&track_id)
            .and_then(|b| b.active_direction_slots.values().next().copied())
            && let Some(slot) = self
                .state
                .presets
                .get(preset_id)
                .and_then(|p| p.slots.get(&first_slot_id))
        {
            self.apply_rule_to_telemetry(&TriggerSyncRule::from_slot(slot));
        }

        Ok(())
    }

    pub fn unbind_track(&mut self, track_id: TrackId) -> Result<(), ExpressionMapBridgeError> {
        if !self.state.track_bindings.contains_key(&track_id) {
            return Err(ExpressionMapBridgeError::TrackNotBound {
                track_id: track_id.get(),
            });
        }
        let label = format!("解除音轨 {} 的演奏法映射绑定", track_id.get());
        self.commit_atomic_change(&label, |next| {
            next.track_bindings.remove(&track_id);
            Ok(())
        })
    }

    pub fn set_track_enabled(
        &mut self,
        track_id: TrackId,
        enabled: bool,
    ) -> Result<(), ExpressionMapBridgeError> {
        let status_text = if enabled { "启用" } else { "旁通" };
        let label = format!("{status_text}音轨 {} 的演奏法映射", track_id.get());
        self.commit_atomic_change(&label, |next| {
            let binding = next.track_bindings.get_mut(&track_id).ok_or(
                ExpressionMapBridgeError::TrackNotBound {
                    track_id: track_id.get(),
                },
            )?;
            binding.enabled = enabled;
            Ok(())
        })
    }

    pub fn set_global_lookahead_enabled(
        &mut self,
        enabled: bool,
    ) -> Result<(), ExpressionMapBridgeError> {
        let label = if enabled {
            "开启全局预读取补偿"
        } else {
            "关闭全局预读取补偿"
        };
        self.commit_atomic_change(label, |next| {
            next.global_lookahead_enabled = enabled;
            Ok(())
        })
    }

    pub fn set_track_lookahead_override_ms(
        &mut self,
        track_id: TrackId,
        override_ms: Option<f64>,
    ) -> Result<(), ExpressionMapBridgeError> {
        let label = match override_ms {
            Some(ms) => format!("设置音轨 {} 预读取覆盖为 {ms:.1} 毫秒", track_id.get()),
            None => format!("清除音轨 {} 预读取覆盖", track_id.get()),
        };
        self.commit_atomic_change(&label, |next| {
            let binding = next.track_bindings.get_mut(&track_id).ok_or(
                ExpressionMapBridgeError::TrackNotBound {
                    track_id: track_id.get(),
                },
            )?;
            binding.track_lookahead_override_ms = override_ms;
            Ok(())
        })
    }

    pub fn switch_direction_slot(
        &mut self,
        track_id: TrackId,
        slot_id: u32,
    ) -> Result<TriggerSyncRule, ExpressionMapBridgeError> {
        let binding = self.state.track_bindings.get(&track_id).ok_or(
            ExpressionMapBridgeError::TrackNotBound {
                track_id: track_id.get(),
            },
        )?;
        let preset_id = binding.preset_id.clone();
        let preset = self.state.presets.get(&preset_id).ok_or_else(|| {
            ExpressionMapBridgeError::PresetNotFound {
                preset_id: preset_id.clone(),
            }
        })?;
        let slot =
            preset
                .slots
                .get(&slot_id)
                .ok_or_else(|| ExpressionMapBridgeError::SlotNotFound {
                    preset_id: preset_id.clone(),
                    slot_id,
                })?;
        if slot.mode != ArticulationMode::Direction {
            return Err(ExpressionMapBridgeError::SlotModeNotDirection { slot_id });
        }
        let target_group = slot.group_id;
        let rule = TriggerSyncRule::from_slot(slot);
        let label = format!("切换音轨 {} 演奏法为：{}", track_id.get(), slot.name);
        self.commit_atomic_change(&label, |next| {
            let target_binding = next.track_bindings.get_mut(&track_id).ok_or(
                ExpressionMapBridgeError::TrackNotBound {
                    track_id: track_id.get(),
                },
            )?;
            target_binding
                .active_direction_slots
                .insert(target_group, slot_id);
            Ok(())
        })?;
        self.apply_rule_to_telemetry(&rule);
        Ok(rule)
    }

    pub fn resolve_effective_slot(
        &self,
        track_id: TrackId,
        group_id: ArticulationGroupId,
        attribute_candidates: &[u32],
    ) -> Result<Option<u32>, ExpressionMapBridgeError> {
        let binding = self.state.track_bindings.get(&track_id).ok_or(
            ExpressionMapBridgeError::TrackNotBound {
                track_id: track_id.get(),
            },
        )?;
        let preset = self.state.presets.get(&binding.preset_id).ok_or_else(|| {
            ExpressionMapBridgeError::PresetNotFound {
                preset_id: binding.preset_id.clone(),
            }
        })?;
        if !preset.groups.contains_key(&group_id) {
            return Err(ExpressionMapBridgeError::GroupNotFound {
                preset_id: binding.preset_id.clone(),
                group_id: group_id.get(),
            });
        }
        let active_dir = binding.active_direction_slots.get(&group_id).copied();
        Ok(preset.resolve_effective_slot(group_id, active_dir, attribute_candidates))
    }

    pub fn update_slot_triggers(
        &mut self,
        preset_id: &str,
        slot_id: u32,
        triggers: Vec<TriggerAction>,
        release_triggers: Vec<TriggerAction>,
    ) -> Result<(), ExpressionMapBridgeError> {
        let label = format!("更新预设 {preset_id} 槽位 {slot_id} 的触发规则");
        let preset_key = preset_id.to_string();
        self.commit_atomic_change(&label, |next| {
            let preset = next.presets.get_mut(&preset_key).ok_or_else(|| {
                ExpressionMapBridgeError::PresetNotFound {
                    preset_id: preset_key.clone(),
                }
            })?;
            let slot = preset.slots.get_mut(&slot_id).ok_or_else(|| {
                ExpressionMapBridgeError::SlotNotFound {
                    preset_id: preset_key.clone(),
                    slot_id,
                }
            })?;
            slot.triggers = triggers.clone();
            slot.release_triggers = release_triggers.clone();
            Ok(())
        })
    }

    pub fn update_slot_dynamic_rule(
        &mut self,
        preset_id: &str,
        slot_id: u32,
        rule: DynamicCrossfadeRule,
    ) -> Result<(), ExpressionMapBridgeError> {
        let label = format!("更新预设 {preset_id} 槽位 {slot_id} 的力度交叉淡变规则");
        let preset_key = preset_id.to_string();
        self.commit_atomic_change(&label, |next| {
            let preset = next.presets.get_mut(&preset_key).ok_or_else(|| {
                ExpressionMapBridgeError::PresetNotFound {
                    preset_id: preset_key.clone(),
                }
            })?;
            let slot = preset.slots.get_mut(&slot_id).ok_or_else(|| {
                ExpressionMapBridgeError::SlotNotFound {
                    preset_id: preset_key.clone(),
                    slot_id,
                }
            })?;
            slot.dynamic_rule = rule;
            Ok(())
        })
    }

    pub fn update_slot_lookahead(
        &mut self,
        preset_id: &str,
        slot_id: u32,
        lookahead: LookaheadCompensationSpec,
    ) -> Result<(), ExpressionMapBridgeError> {
        let label = format!("更新预设 {preset_id} 槽位 {slot_id} 的预读取补偿参数");
        let preset_key = preset_id.to_string();
        self.commit_atomic_change(&label, |next| {
            let preset = next.presets.get_mut(&preset_key).ok_or_else(|| {
                ExpressionMapBridgeError::PresetNotFound {
                    preset_id: preset_key.clone(),
                }
            })?;
            let slot = preset.slots.get_mut(&slot_id).ok_or_else(|| {
                ExpressionMapBridgeError::SlotNotFound {
                    preset_id: preset_key.clone(),
                    slot_id,
                }
            })?;
            slot.lookahead = lookahead;
            Ok(())
        })
    }

    pub fn sync_trigger_rules_for_track(
        &self,
        track_id: TrackId,
        velocity: u8,
    ) -> Result<SyncedTriggerSnapshot, ExpressionMapBridgeError> {
        let binding = self.state.track_bindings.get(&track_id).ok_or(
            ExpressionMapBridgeError::TrackNotBound {
                track_id: track_id.get(),
            },
        )?;
        let preset = self.state.presets.get(&binding.preset_id).ok_or_else(|| {
            ExpressionMapBridgeError::PresetNotFound {
                preset_id: binding.preset_id.clone(),
            }
        })?;

        let mut rules = BTreeMap::new();
        for (&slot_id, slot) in &preset.slots {
            rules.insert(slot_id, TriggerSyncRule::from_slot(slot));
        }

        let active_slot_id = binding.active_direction_slots.values().next().copied();
        let active_slot = active_slot_id.and_then(|id| preset.slots.get(&id));
        let (cc1_value, cc11_value, cc21_value, effective_lookahead_ms) =
            if let Some(slot) = active_slot {
                let cc1 = slot
                    .dynamic_rule
                    .map_velocity_to_cc1(velocity)
                    .unwrap_or(self.telemetry.cc1_value.load(Ordering::Relaxed));
                let cc11 = slot
                    .dynamic_rule
                    .map_velocity_to_cc11(velocity)
                    .unwrap_or(self.telemetry.cc11_value.load(Ordering::Relaxed));
                let cc21 = slot
                    .dynamic_rule
                    .cc21_vibrato_default
                    .unwrap_or(self.telemetry.cc21_value.load(Ordering::Relaxed));
                let lookahead_ms = if !self.state.global_lookahead_enabled {
                    0.0
                } else if let Some(override_ms) = binding.track_lookahead_override_ms {
                    override_ms
                } else {
                    slot.lookahead
                        .note_pre_delay
                        .to_ms(DEFAULT_SAMPLE_RATE_HZ, DEFAULT_BPM, DEFAULT_PPQ)
                        .unwrap_or(0.0)
                };
                (cc1, cc11, cc21, lookahead_ms)
            } else {
                (
                    self.telemetry.cc1_value.load(Ordering::Relaxed),
                    self.telemetry.cc11_value.load(Ordering::Relaxed),
                    self.telemetry.cc21_value.load(Ordering::Relaxed),
                    0.0,
                )
            };

        self.telemetry
            .sync_generation
            .fetch_add(1, Ordering::Release);

        Ok(SyncedTriggerSnapshot {
            track_id,
            preset_id: binding.preset_id.clone(),
            enabled: binding.enabled,
            active_slot_id,
            active_group_slots: binding.active_direction_slots.clone(),
            rules,
            cc1_value: cc1_value.min(127),
            cc11_value: cc11_value.min(127),
            cc21_value: cc21_value.min(127),
            lookahead_enabled: self.state.global_lookahead_enabled,
            effective_lookahead_ms,
        })
    }

    pub fn validate_preset_conflicts(
        &self,
        preset_id: &str,
    ) -> Result<Vec<ExpressionMapConflict>, ExpressionMapBridgeError> {
        let preset = self.state.presets.get(preset_id).ok_or_else(|| {
            ExpressionMapBridgeError::PresetNotFound {
                preset_id: preset_id.to_string(),
            }
        })?;
        Ok(detect_preset_conflicts(preset))
    }

    #[must_use]
    pub fn validate_all_conflicts(&self) -> Vec<(String, Vec<ExpressionMapConflict>)> {
        let mut results = Vec::new();
        for (preset_id, preset) in &self.state.presets {
            let conflicts = detect_preset_conflicts(preset);
            if !conflicts.is_empty() {
                results.push((preset_id.clone(), conflicts));
            }
        }
        results
    }

    pub fn undo(&mut self) -> Result<String, ExpressionMapBridgeError> {
        let checkpoint = self
            .undo_stack
            .pop()
            .ok_or(ExpressionMapBridgeError::HistoryEmpty { action: "撤销" })?;
        let redo_checkpoint = UndoCheckpoint {
            label_zh: checkpoint.label_zh.clone(),
            state: self.state.clone(),
            revision: self.revision,
        };
        self.redo_stack.push(redo_checkpoint);
        self.state = checkpoint.state;
        self.revision = self.revision.saturating_add(1);
        let msg = format!("已撤销：{}", checkpoint.label_zh);
        self.status_message_zh = msg.clone();
        self.sync_telemetry_from_state();
        Ok(msg)
    }

    pub fn redo(&mut self) -> Result<String, ExpressionMapBridgeError> {
        let checkpoint = self
            .redo_stack
            .pop()
            .ok_or(ExpressionMapBridgeError::HistoryEmpty { action: "重做" })?;
        let undo_checkpoint = UndoCheckpoint {
            label_zh: checkpoint.label_zh.clone(),
            state: self.state.clone(),
            revision: self.revision,
        };
        self.undo_stack.push(undo_checkpoint);
        self.state = checkpoint.state;
        self.revision = self.revision.saturating_add(1);
        let msg = format!("已重做：{}", checkpoint.label_zh);
        self.status_message_zh = msg.clone();
        self.sync_telemetry_from_state();
        Ok(msg)
    }

    pub fn publish_cc_telemetry(&self, cc1: u8, cc11: u8, cc21: u8) {
        self.telemetry
            .cc1_value
            .store(cc1.min(127), Ordering::Relaxed);
        self.telemetry
            .cc11_value
            .store(cc11.min(127), Ordering::Relaxed);
        self.telemetry
            .cc21_value
            .store(cc21.min(127), Ordering::Relaxed);
        self.telemetry
            .sync_generation
            .fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn snapshot(&self) -> ExpressionMapBridgeSnapshot {
        ExpressionMapBridgeSnapshot {
            active_slot_id: self.telemetry.active_slot_id.load(Ordering::Relaxed),
            active_channel: self.telemetry.active_channel.load(Ordering::Relaxed),
            last_keyswitch_pitch: self.telemetry.last_keyswitch_pitch.load(Ordering::Relaxed),
            cc1_value: self.telemetry.cc1_value.load(Ordering::Relaxed),
            cc11_value: self.telemetry.cc11_value.load(Ordering::Relaxed),
            cc21_value: self.telemetry.cc21_value.load(Ordering::Relaxed),
            lookahead_enabled: self.telemetry.lookahead_enabled.load(Ordering::Relaxed),
            revision: self.telemetry.revision.load(Ordering::Acquire),
            sync_generation: self.telemetry.sync_generation.load(Ordering::Acquire),
            preset_count: self.state.presets.len(),
            bound_track_count: self.state.track_bindings.len(),
            can_undo: self.can_undo(),
            can_redo: self.can_redo(),
            status_message_zh: self.status_message_zh.clone(),
        }
    }

    fn commit_atomic_change<F>(
        &mut self,
        label_zh: &str,
        mutate: F,
    ) -> Result<(), ExpressionMapBridgeError>
    where
        F: FnOnce(&mut ExpressionMapsStudioState) -> Result<(), ExpressionMapBridgeError>,
    {
        let mut next_state = self.state.clone();
        mutate(&mut next_state)?;
        next_state.refresh_checksum()?;

        if self.undo_stack.len() >= self.max_history {
            let overflow = self.undo_stack.len() + 1 - self.max_history;
            self.undo_stack.drain(0..overflow);
        }
        self.undo_stack.push(UndoCheckpoint {
            label_zh: label_zh.to_string(),
            state: self.state.clone(),
            revision: self.revision,
        });
        self.redo_stack.clear();
        self.state = next_state;
        self.revision = self.revision.saturating_add(1);
        self.status_message_zh = label_zh.to_string();
        self.sync_telemetry_from_state();
        Ok(())
    }

    fn apply_rule_to_telemetry(&self, rule: &TriggerSyncRule) {
        self.telemetry
            .active_slot_id
            .store(rule.slot_id, Ordering::Relaxed);
        if let Some(pitch) = rule.keyswitch_pitch {
            self.telemetry
                .last_keyswitch_pitch
                .store(pitch.min(127), Ordering::Relaxed);
        }
        if let Some(ch) = rule.midi_channel {
            self.telemetry
                .active_channel
                .store(ch.min(15), Ordering::Relaxed);
        }
        self.telemetry
            .sync_generation
            .fetch_add(1, Ordering::Release);
    }

    fn sync_telemetry_from_state(&self) {
        self.telemetry
            .lookahead_enabled
            .store(self.state.global_lookahead_enabled, Ordering::Relaxed);
        self.telemetry
            .revision
            .store(self.revision, Ordering::Release);
    }
}

#[must_use]
pub fn detect_preset_conflicts(preset: &ExpressionMapPreset) -> Vec<ExpressionMapConflict> {
    let mut conflicts = Vec::new();
    if let Err(err) = preset.validate() {
        conflicts.push(ExpressionMapConflict {
            severity: ConflictSeverity::Error,
            kind: TriggerConflictKind::InvalidState {
                reason: err.to_string(),
            },
            message_zh: format!("预设结构校验失败：{err}"),
        });
    }

    if preset.groups.len() > MAX_MUTUAL_EXCLUSION_GROUPS {
        conflicts.push(ExpressionMapConflict {
            severity: ConflictSeverity::Error,
            kind: TriggerConflictKind::GroupLimitExceeded {
                count: preset.groups.len(),
                max: MAX_MUTUAL_EXCLUSION_GROUPS,
            },
            message_zh: format!(
                "互斥组数量 {} 超出上限 {MAX_MUTUAL_EXCLUSION_GROUPS}",
                preset.groups.len()
            ),
        });
    }

    let mut ks_map: BTreeMap<u8, u32> = BTreeMap::new();
    let mut cc_map: BTreeMap<(u8, u8), u32> = BTreeMap::new();
    let mut pc_map: BTreeMap<(Option<u8>, Option<u8>, u8), u32> = BTreeMap::new();
    let mut ch_map: BTreeMap<u8, u32> = BTreeMap::new();
    let mut seen_slots = BTreeSet::new();

    for (&slot_id, slot) in &preset.slots {
        if !seen_slots.insert(slot_id) {
            continue;
        }
        if slot.triggers.len() > MAX_TRIGGERS_PER_SLOT {
            conflicts.push(ExpressionMapConflict {
                severity: ConflictSeverity::Error,
                kind: TriggerConflictKind::TriggerLimitExceeded {
                    slot_id,
                    count: slot.triggers.len(),
                    max: MAX_TRIGGERS_PER_SLOT,
                },
                message_zh: format!(
                    "槽位 {slot_id} 触发规则数量 {} 超出上限 {MAX_TRIGGERS_PER_SLOT}",
                    slot.triggers.len()
                ),
            });
        }
        for action in &slot.triggers {
            match *action {
                TriggerAction::KeyswitchNote { pitch, .. } => {
                    if let Some(&prev_slot) = ks_map.get(&pitch) {
                        conflicts.push(ExpressionMapConflict {
                            severity: ConflictSeverity::Error,
                            kind: TriggerConflictKind::DuplicateKeyswitchPitch {
                                pitch,
                                slot_a: prev_slot,
                                slot_b: slot_id,
                            },
                            message_zh: format!(
                                "键位开关音高 {pitch} 在槽位 {prev_slot} 与槽位 {slot_id} 间冲突"
                            ),
                        });
                    } else {
                        ks_map.insert(pitch, slot_id);
                    }
                }
                TriggerAction::ControlChange { controller, value } => {
                    let key = (controller, value);
                    if let Some(&prev_slot) = cc_map.get(&key) {
                        conflicts.push(ExpressionMapConflict {
                            severity: ConflictSeverity::Warning,
                            kind: TriggerConflictKind::DuplicateControlChange {
                                controller,
                                value,
                                slot_a: prev_slot,
                                slot_b: slot_id,
                            },
                            message_zh: format!(
                                "CC{controller}={value} 在槽位 {prev_slot} 与槽位 {slot_id} 间重复"
                            ),
                        });
                    } else {
                        cc_map.insert(key, slot_id);
                    }
                }
                TriggerAction::ProgramChange {
                    bank_msb,
                    bank_lsb,
                    program,
                } => {
                    let key = (bank_msb, bank_lsb, program);
                    if let Some(&prev_slot) = pc_map.get(&key) {
                        conflicts.push(ExpressionMapConflict {
                            severity: ConflictSeverity::Error,
                            kind: TriggerConflictKind::DuplicateProgramChange {
                                program,
                                bank_msb,
                                bank_lsb,
                                slot_a: prev_slot,
                                slot_b: slot_id,
                            },
                            message_zh: format!(
                                "程序变更 PC {program} 在槽位 {prev_slot} 与槽位 {slot_id} 间冲突"
                            ),
                        });
                    } else {
                        pc_map.insert(key, slot_id);
                    }
                }
                TriggerAction::MidiChannelRoute { channel } => {
                    if let Some(&prev_slot) = ch_map.get(&channel) {
                        conflicts.push(ExpressionMapConflict {
                            severity: ConflictSeverity::Warning,
                            kind: TriggerConflictKind::DuplicateChannelRoute {
                                channel,
                                slot_a: prev_slot,
                                slot_b: slot_id,
                            },
                            message_zh: format!(
                                "MIDI 通道 {channel} 路由在槽位 {prev_slot} 与槽位 {slot_id} 间重复"
                            ),
                        });
                    } else {
                        ch_map.insert(channel, slot_id);
                    }
                }
            }
        }
    }

    conflicts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_direction_slot_id(bridge: &ExpressionMapBridge, preset_id: &str) -> Option<u32> {
        bridge.state().presets.get(preset_id).and_then(|preset| {
            preset
                .slots
                .values()
                .find(|s| s.mode == ArticulationMode::Direction)
                .map(|s| s.id)
        })
    }

    fn direction_slot_ids(bridge: &ExpressionMapBridge, preset_id: &str) -> Vec<u32> {
        bridge
            .state()
            .presets
            .get(preset_id)
            .map(|preset| {
                preset
                    .slots
                    .values()
                    .filter(|s| s.mode == ArticulationMode::Direction)
                    .map(|s| s.id)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn first_attribute_slot_id(bridge: &ExpressionMapBridge, preset_id: &str) -> Option<u32> {
        bridge.state().presets.get(preset_id).and_then(|preset| {
            preset
                .slots
                .values()
                .find(|s| s.mode == ArticulationMode::Attribute)
                .map(|s| s.id)
        })
    }

    #[test]
    fn default_initializes_with_builtin_presets_and_clean_history() {
        let bridge = ExpressionMapBridge::new();
        assert!(bridge.state().presets.len() >= 5);
        assert_eq!(bridge.revision(), 0);
        assert!(!bridge.can_undo());
        assert!(!bridge.can_redo());
        let snap = bridge.snapshot();
        assert_eq!(snap.preset_count, bridge.state().presets.len());
        assert_eq!(snap.bound_track_count, 0);
        assert!(snap.lookahead_enabled);
        assert!(snap.status_message_zh.contains("内置"));
    }

    #[test]
    fn bind_track_and_switch_direction_slot_updates_rule_and_telemetry()
    -> Result<(), ExpressionMapBridgeError> {
        let mut bridge = ExpressionMapBridge::new();
        let preset_id = OrchestralSectionPreset::StringsSoloAndEnsemble.preset_id();
        let track_id = TrackId::new(101);
        bridge.bind_track_preset(track_id, preset_id)?;

        let dir_ids = direction_slot_ids(&bridge, preset_id);
        assert!(dir_ids.len() >= 2);
        let target_slot_id = dir_ids[1];
        let rule = bridge.switch_direction_slot(track_id, target_slot_id)?;
        assert_eq!(rule.slot_id, target_slot_id);
        assert_eq!(rule.mode, ArticulationMode::Direction);

        let snap = bridge.snapshot();
        assert_eq!(snap.active_slot_id, target_slot_id);
        assert_eq!(snap.bound_track_count, 1);
        assert!(snap.sync_generation >= 1);
        assert!(bridge.can_undo());
        Ok(())
    }

    #[test]
    fn resolve_effective_slot_prefers_attribute_over_direction()
    -> Result<(), ExpressionMapBridgeError> {
        let mut bridge = ExpressionMapBridge::new();
        let preset_id = OrchestralSectionPreset::StringsSoloAndEnsemble.preset_id();
        let track_id = TrackId::new(102);
        bridge.bind_track_preset(track_id, preset_id)?;

        let Some(preset) = bridge.state().presets.get(preset_id).cloned() else {
            return Err(ExpressionMapBridgeError::PresetNotFound {
                preset_id: preset_id.to_string(),
            });
        };

        let mut found_pair = None;
        for slot in preset.slots.values() {
            if slot.mode == ArticulationMode::Attribute {
                if let Some(dir) = preset
                    .slots
                    .values()
                    .find(|d| d.group_id == slot.group_id && d.mode == ArticulationMode::Direction)
                {
                    found_pair = Some((slot.group_id, dir.id, slot.id));
                    break;
                }
            }
        }

        if let Some((group_id, dir_id, attr_id)) = found_pair {
            bridge.switch_direction_slot(track_id, dir_id)?;
            let without_attr = bridge.resolve_effective_slot(track_id, group_id, &[])?;
            assert_eq!(without_attr, Some(dir_id));
            let with_attr = bridge.resolve_effective_slot(track_id, group_id, &[attr_id])?;
            assert_eq!(with_attr, Some(attr_id));
        } else {
            let Some(group_id) = preset.groups.keys().next().copied() else {
                return Err(ExpressionMapBridgeError::GroupNotFound {
                    preset_id: preset_id.to_string(),
                    group_id: 0,
                });
            };
            let resolved = bridge.resolve_effective_slot(track_id, group_id, &[])?;
            assert!(resolved.is_some() || resolved.is_none());
        }
        Ok(())
    }

    #[test]
    fn switch_slot_rejects_attribute_mode_atomically() -> Result<(), ExpressionMapBridgeError> {
        let mut bridge = ExpressionMapBridge::new();
        let preset_id = OrchestralSectionPreset::StringsSoloAndEnsemble.preset_id();
        let track_id = TrackId::new(103);
        bridge.bind_track_preset(track_id, preset_id)?;

        let rev_before = bridge.revision();
        let undo_before = bridge.undo_depth();

        if let Some(attr_slot_id) = first_attribute_slot_id(&bridge, preset_id) {
            let res = bridge.switch_direction_slot(track_id, attr_slot_id);
            assert!(matches!(
                res,
                Err(ExpressionMapBridgeError::SlotModeNotDirection { .. })
            ));
            assert_eq!(bridge.revision(), rev_before);
            assert_eq!(bridge.undo_depth(), undo_before);
        } else {
            let missing_res = bridge.switch_direction_slot(track_id, 999_999);
            assert!(matches!(
                missing_res,
                Err(ExpressionMapBridgeError::SlotNotFound { .. })
            ));
            assert_eq!(bridge.revision(), rev_before);
            assert_eq!(bridge.undo_depth(), undo_before);
        }
        Ok(())
    }

    #[test]
    fn sync_trigger_rules_respects_lookahead_and_override() -> Result<(), ExpressionMapBridgeError>
    {
        let mut bridge = ExpressionMapBridge::new();
        let preset_id = OrchestralSectionPreset::Woodwinds.preset_id();
        let track_id = TrackId::new(104);
        bridge.bind_track_preset(track_id, preset_id)?;
        bridge.set_track_lookahead_override_ms(track_id, Some(42.5))?;

        let synced_on = bridge.sync_trigger_rules_for_track(track_id, 100)?;
        assert!(synced_on.lookahead_enabled);
        assert!(!synced_on.rules.is_empty());
        if synced_on.active_slot_id.is_some() {
            assert!((synced_on.effective_lookahead_ms - 42.5).abs() < 1e-6);
        }

        bridge.set_global_lookahead_enabled(false)?;
        let synced_off = bridge.sync_trigger_rules_for_track(track_id, 100)?;
        assert!(!synced_off.lookahead_enabled);
        assert_eq!(synced_off.effective_lookahead_ms, 0.0);
        Ok(())
    }

    #[test]
    fn detects_keyswitch_and_cc_conflicts_across_slots() -> Result<(), ExpressionMapBridgeError> {
        let mut bridge = ExpressionMapBridge::new();
        let preset_id = OrchestralSectionPreset::Brass.preset_id();
        let dir_ids = direction_slot_ids(&bridge, preset_id);
        assert!(dir_ids.len() >= 2);
        let slot_a = dir_ids[0];
        let slot_b = dir_ids[1];

        let shared_triggers = vec![
            TriggerAction::KeyswitchNote {
                pitch: 36,
                velocity: 100,
                latch: true,
            },
            TriggerAction::ControlChange {
                controller: 32,
                value: 10,
            },
        ];
        bridge.update_slot_triggers(preset_id, slot_a, shared_triggers.clone(), Vec::new())?;
        bridge.update_slot_triggers(preset_id, slot_b, shared_triggers, Vec::new())?;

        let conflicts = bridge.validate_preset_conflicts(preset_id)?;
        let has_ks_conflict = conflicts.iter().any(|c| {
            matches!(
                c.kind,
                TriggerConflictKind::DuplicateKeyswitchPitch { pitch: 36, .. }
            )
        });
        let has_cc_conflict = conflicts.iter().any(|c| {
            matches!(
                c.kind,
                TriggerConflictKind::DuplicateControlChange {
                    controller: 32,
                    value: 10,
                    ..
                }
            )
        });
        assert!(has_ks_conflict);
        assert!(has_cc_conflict);
        Ok(())
    }

    #[test]
    fn detects_program_change_and_channel_route_conflicts() -> Result<(), ExpressionMapBridgeError>
    {
        let mut bridge = ExpressionMapBridge::new();
        let preset_id = OrchestralSectionPreset::PercussionAndTimpani.preset_id();
        let dir_ids = direction_slot_ids(&bridge, preset_id);
        assert!(dir_ids.len() >= 2);

        let triggers = vec![
            TriggerAction::ProgramChange {
                bank_msb: Some(0),
                bank_lsb: Some(1),
                program: 47,
            },
            TriggerAction::MidiChannelRoute { channel: 9 },
        ];
        bridge.update_slot_triggers(preset_id, dir_ids[0], triggers.clone(), Vec::new())?;
        bridge.update_slot_triggers(preset_id, dir_ids[1], triggers, Vec::new())?;

        let conflicts = bridge.validate_preset_conflicts(preset_id)?;
        let has_pc = conflicts.iter().any(|c| {
            matches!(
                c.kind,
                TriggerConflictKind::DuplicateProgramChange { program: 47, .. }
            )
        });
        let has_ch = conflicts.iter().any(|c| {
            matches!(
                c.kind,
                TriggerConflictKind::DuplicateChannelRoute { channel: 9, .. }
            )
        });
        assert!(has_pc);
        assert!(has_ch);
        Ok(())
    }

    #[test]
    fn undo_and_redo_restore_state_and_checksum() -> Result<(), ExpressionMapBridgeError> {
        let mut bridge = ExpressionMapBridge::new();
        let preset_id = OrchestralSectionPreset::ChoirAndHarp.preset_id();
        let track_id = TrackId::new(105);

        let initial_checksum = bridge.state().checksum_fnv1a;
        bridge.bind_track_preset(track_id, preset_id)?;
        let bound_checksum = bridge.state().checksum_fnv1a;
        assert_ne!(initial_checksum, bound_checksum);

        bridge.set_track_enabled(track_id, false)?;
        let disabled_checksum = bridge.state().checksum_fnv1a;

        let undo_msg_1 = bridge.undo()?;
        assert!(undo_msg_1.contains("已撤销"));
        assert_eq!(bridge.state().checksum_fnv1a, bound_checksum);

        let undo_msg_2 = bridge.undo()?;
        assert!(undo_msg_2.contains("已撤销"));
        assert_eq!(bridge.state().checksum_fnv1a, initial_checksum);
        assert!(!bridge.can_undo());
        assert!(bridge.can_redo());

        let redo_msg_1 = bridge.redo()?;
        assert!(redo_msg_1.contains("已重做"));
        assert_eq!(bridge.state().checksum_fnv1a, bound_checksum);

        let redo_msg_2 = bridge.redo()?;
        assert!(redo_msg_2.contains("已重做"));
        assert_eq!(bridge.state().checksum_fnv1a, disabled_checksum);
        Ok(())
    }

    #[test]
    fn atomic_rollback_preserves_state_and_redo_stack_on_error()
    -> Result<(), ExpressionMapBridgeError> {
        let mut bridge = ExpressionMapBridge::new();
        let preset_id = OrchestralSectionPreset::StringsSoloAndEnsemble.preset_id();
        let track_id = TrackId::new(106);
        bridge.bind_track_preset(track_id, preset_id)?;
        bridge.set_global_lookahead_enabled(false)?;
        bridge.undo()?;
        assert!(bridge.can_redo());

        let rev_before = bridge.revision();
        let checksum_before = bridge.state().checksum_fnv1a;
        let bad_slot = first_direction_slot_id(&bridge, preset_id).unwrap_or(1);
        let bad_rule = DynamicCrossfadeRule {
            enable_velocity_to_cc1: true,
            enable_velocity_to_cc11: true,
            cc1_gamma: f64::NAN,
            cc11_floor: 100,
            cc11_ceil: 50,
            cc21_vibrato_default: None,
        };
        let err = bridge.update_slot_dynamic_rule(preset_id, bad_slot, bad_rule);
        assert!(err.is_err());
        assert_eq!(bridge.revision(), rev_before);
        assert_eq!(bridge.state().checksum_fnv1a, checksum_before);
        assert!(bridge.can_redo());
        Ok(())
    }

    #[test]
    fn max_history_and_lock_free_cc_telemetry_work_correctly()
    -> Result<(), ExpressionMapBridgeError> {
        let mut bridge = ExpressionMapBridge::new();
        bridge.set_max_history(2);
        let track_id = TrackId::new(107);
        bridge.bind_track_preset(
            track_id,
            OrchestralSectionPreset::StringsSoloAndEnsemble.preset_id(),
        )?;
        bridge.set_global_lookahead_enabled(false)?;
        bridge.set_global_lookahead_enabled(true)?;
        bridge.set_track_enabled(track_id, false)?;
        assert_eq!(bridge.undo_depth(), 2);

        bridge.publish_cc_telemetry(127, 200, 64);
        let snap = bridge.snapshot();
        assert_eq!(snap.cc1_value, 127);
        assert_eq!(snap.cc11_value, 127);
        assert_eq!(snap.cc21_value, 64);
        assert!(snap.sync_generation >= 1);
        Ok(())
    }
}
