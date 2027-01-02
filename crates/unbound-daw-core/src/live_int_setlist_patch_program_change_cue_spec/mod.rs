use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIDI_CHANNEL_MIN: u8 = 1;
const MIDI_CHANNEL_MAX: u8 = 16;
const MIDI_DATA_MAX: u8 = 127;
const CC_BANK_SELECT_MSB: u8 = 0;
const CC_BANK_SELECT_LSB: u8 = 32;
const PERMILLE_MAX: u16 = 1000;
const DEFAULT_MAX_TAIL_REMAIN_MS: u32 = 30000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchCueError {
    InvalidChannel { value: u8 },
    InvalidDataByte { field: String, value: u8 },
    EmptyIdentifier { field: String },
    DuplicateCue { cue_id: String },
    CueNotFound { cue_id: String },
    InvalidSlotIndex { index: usize, count: usize },
    InvalidProgress { value: u16 },
    InvalidConfiguration { reason: String },
    PreloadNotReady { slot_index: usize },
    JumpBlocked { reason: String },
    VoicePoolExhausted { limit: usize },
}

impl fmt::Display for PatchCueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { value } => {
                write!(f, "MIDI 通道无效：{value}，允许范围为 1 至 16")
            }
            Self::InvalidDataByte { field, value } => {
                write!(
                    f,
                    "MIDI 参数 {field} 超出范围：{value}，允许范围为 0 至 127"
                )
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "必填标识字段 {field} 不能为空")
            }
            Self::DuplicateCue { cue_id } => {
                write!(f, "音色切换条目已存在：{cue_id}")
            }
            Self::CueNotFound { cue_id } => {
                write!(f, "未找到音色切换条目：{cue_id}")
            }
            Self::InvalidSlotIndex { index, count } => {
                write!(f, "预加载槽位索引越界：{index}，当前槽位总数为 {count}")
            }
            Self::InvalidProgress { value } => {
                write!(f, "预加载进度无效：{value}，允许范围为 0 至 1000 千分比")
            }
            Self::InvalidConfiguration { reason } => {
                write!(f, "配置参数无效：{reason}")
            }
            Self::PreloadNotReady { slot_index } => {
                write!(f, "预加载槽位 {slot_index} 尚未就绪")
            }
            Self::JumpBlocked { reason } => {
                write!(f, "紧急跳曲被保护策略拦截：{reason}")
            }
            Self::VoicePoolExhausted { limit } => {
                write!(f, "延音尾音池已达上限：{limit}")
            }
        }
    }
}

impl std::error::Error for PatchCueError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn new(value: u8) -> Result<Self, PatchCueError> {
        if !(MIDI_CHANNEL_MIN..=MIDI_CHANNEL_MAX).contains(&value) {
            return Err(PatchCueError::InvalidChannel { value });
        }
        Ok(Self(value))
    }

    pub fn as_u8(self) -> u8 {
        self.0
    }

    pub fn wire_index(self) -> u8 {
        self.0 - 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiDataByte(u8);

impl MidiDataByte {
    pub fn new(field: &str, value: u8) -> Result<Self, PatchCueError> {
        if value > MIDI_DATA_MAX {
            return Err(PatchCueError::InvalidDataByte {
                field: field.to_owned(),
                value,
            });
        }
        Ok(Self(value))
    }

    pub fn as_u8(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatchAddress {
    pub channel: MidiChannel,
    pub bank_msb: MidiDataByte,
    pub bank_lsb: MidiDataByte,
    pub program: MidiDataByte,
}

impl PatchAddress {
    pub fn from_raw(
        channel: u8,
        bank_msb: u8,
        bank_lsb: u8,
        program: u8,
    ) -> Result<Self, PatchCueError> {
        Ok(Self {
            channel: MidiChannel::new(channel)?,
            bank_msb: MidiDataByte::new("bank_msb", bank_msb)?,
            bank_lsb: MidiDataByte::new("bank_lsb", bank_lsb)?,
            program: MidiDataByte::new("program", program)?,
        })
    }

    pub fn to_midi_messages(self) -> [MidiMessage; 3] {
        let ch = self.channel.as_u8();
        [
            MidiMessage {
                channel: ch,
                kind: MidiMessageKind::ControlChange {
                    controller: CC_BANK_SELECT_MSB,
                    value: self.bank_msb.as_u8(),
                },
            },
            MidiMessage {
                channel: ch,
                kind: MidiMessageKind::ControlChange {
                    controller: CC_BANK_SELECT_LSB,
                    value: self.bank_lsb.as_u8(),
                },
            },
            MidiMessage {
                channel: ch,
                kind: MidiMessageKind::ProgramChange {
                    program: self.program.as_u8(),
                },
            },
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiMessageKind {
    ControlChange { controller: u8, value: u8 },
    ProgramChange { program: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiMessage {
    pub channel: u8,
    pub kind: MidiMessageKind,
}

impl MidiMessage {
    pub fn to_bytes(&self) -> Result<Vec<u8>, PatchCueError> {
        let ch = MidiChannel::new(self.channel)?.wire_index();
        match self.kind {
            MidiMessageKind::ControlChange { controller, value } => {
                if controller > MIDI_DATA_MAX {
                    return Err(PatchCueError::InvalidDataByte {
                        field: "controller".to_owned(),
                        value: controller,
                    });
                }
                if value > MIDI_DATA_MAX {
                    return Err(PatchCueError::InvalidDataByte {
                        field: "value".to_owned(),
                        value,
                    });
                }
                Ok(vec![0xB0 | ch, controller, value])
            }
            MidiMessageKind::ProgramChange { program } => {
                if program > MIDI_DATA_MAX {
                    return Err(PatchCueError::InvalidDataByte {
                        field: "program".to_owned(),
                        value: program,
                    });
                }
                Ok(vec![0xC0 | ch, program])
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchCueTarget {
    pub song_id: String,
    pub section_id: Option<String>,
    pub target_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchCueEntry {
    pub cue_id: String,
    pub target: PatchCueTarget,
    pub address: PatchAddress,
    pub preload_lead_ms: u32,
    pub tail_remain_ms: u32,
    pub emergency_protected: bool,
    pub priority: u16,
}

impl PatchCueEntry {
    pub fn validate(&self) -> Result<(), PatchCueError> {
        if self.cue_id.trim().is_empty() {
            return Err(PatchCueError::EmptyIdentifier {
                field: "cue_id".to_owned(),
            });
        }
        if self.target.song_id.trim().is_empty() {
            return Err(PatchCueError::EmptyIdentifier {
                field: "song_id".to_owned(),
            });
        }
        if self.target.target_name.trim().is_empty() {
            return Err(PatchCueError::EmptyIdentifier {
                field: "target_name".to_owned(),
            });
        }
        if let Some(section_id) = &self.target.section_id
            && section_id.trim().is_empty()
        {
            return Err(PatchCueError::EmptyIdentifier {
                field: "section_id".to_owned(),
            });
        }
        if self.tail_remain_ms > DEFAULT_MAX_TAIL_REMAIN_MS {
            return Err(PatchCueError::InvalidConfiguration {
                reason: "无缝尾音保留时长不能超过 30000 毫秒".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreloadSlotState {
    Empty,
    Preloading {
        cue_id: String,
        progress_permille: u16,
    },
    Ready {
        cue_id: String,
    },
    Active {
        cue_id: String,
    },
    Cooldown {
        cue_id: String,
        remaining_ms: u32,
    },
    Failed {
        cue_id: String,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreloadSlot {
    pub slot_index: usize,
    pub state: PreloadSlotState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveTailVoice {
    pub voice_id: u64,
    pub source_cue_id: String,
    pub channel: u8,
    pub note: u8,
    pub sustain_held: bool,
    pub remaining_tail_ms: u32,
    pub started_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchRecord {
    pub sequence: u64,
    pub cue_id: String,
    pub timestamp_ms: u64,
    pub messages: Vec<MidiMessage>,
    pub was_emergency_jump: bool,
    pub retained_tail_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpProtectionPolicy {
    pub confirm_required_for_protected: bool,
    pub min_jump_cooldown_ms: u64,
    pub allow_override_with_force: bool,
    pub max_retained_tails: usize,
    pub max_dispatch_history: usize,
}

impl Default for JumpProtectionPolicy {
    fn default() -> Self {
        Self {
            confirm_required_for_protected: true,
            min_jump_cooldown_ms: 250,
            allow_override_with_force: true,
            max_retained_tails: 64,
            max_dispatch_history: 256,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpRequest {
    pub target_cue_id: String,
    pub force_override: bool,
    pub preserve_tails: bool,
    pub operator_confirmed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JumpGuardOutcome {
    Allowed,
    BlockedRequiresConfirmation { reason: String },
    BlockedByCooldown { remaining_ms: u64 },
    BlockedProtectedCue { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmergencyJumpAudit {
    pub sequence: u64,
    pub from_cue_id: Option<String>,
    pub to_cue_id: String,
    pub timestamp_ms: u64,
    pub forced: bool,
    pub preserved_tails: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetlistPatchSummary {
    pub registered_cue_count: usize,
    pub ready_slot_count: usize,
    pub active_cue_id: Option<String>,
    pub active_tail_count: usize,
    pub stolen_tail_count: u64,
    pub total_dispatches: u64,
    pub emergency_jump_count: u64,
    pub now_ms: u64,
}

#[derive(Debug, Clone)]
pub struct SetlistPatchCueEngine {
    policy: JumpProtectionPolicy,
    cues: BTreeMap<String, PatchCueEntry>,
    slots: Vec<PreloadSlot>,
    active_cue_id: Option<String>,
    last_dispatched_by_channel: BTreeMap<u8, PatchAddress>,
    active_tails: BTreeMap<u64, ActiveTailVoice>,
    sustain_pedals: BTreeSet<u8>,
    dispatch_history: Vec<DispatchRecord>,
    emergency_audits: Vec<EmergencyJumpAudit>,
    next_sequence: u64,
    next_voice_id: u64,
    next_audit_sequence: u64,
    last_jump_timestamp_ms: Option<u64>,
    stolen_tail_count: u64,
    now_ms: u64,
}

impl SetlistPatchCueEngine {
    pub fn new(policy: JumpProtectionPolicy, slot_count: usize) -> Result<Self, PatchCueError> {
        if slot_count == 0 {
            return Err(PatchCueError::InvalidConfiguration {
                reason: "预加载槽位数量必须大于 0".to_owned(),
            });
        }
        if policy.max_retained_tails == 0 {
            return Err(PatchCueError::InvalidConfiguration {
                reason: "延音尾音池容量必须大于 0".to_owned(),
            });
        }
        if policy.max_dispatch_history == 0 {
            return Err(PatchCueError::InvalidConfiguration {
                reason: "下发历史记录容量必须大于 0".to_owned(),
            });
        }
        let mut slots = Vec::with_capacity(slot_count);
        for slot_index in 0..slot_count {
            slots.push(PreloadSlot {
                slot_index,
                state: PreloadSlotState::Empty,
            });
        }
        Ok(Self {
            policy,
            cues: BTreeMap::new(),
            slots,
            active_cue_id: None,
            last_dispatched_by_channel: BTreeMap::new(),
            active_tails: BTreeMap::new(),
            sustain_pedals: BTreeSet::new(),
            dispatch_history: Vec::new(),
            emergency_audits: Vec::new(),
            next_sequence: 1,
            next_voice_id: 1,
            next_audit_sequence: 1,
            last_jump_timestamp_ms: None,
            stolen_tail_count: 0,
            now_ms: 0,
        })
    }

    pub fn register_cue(&mut self, entry: PatchCueEntry) -> Result<(), PatchCueError> {
        entry.validate()?;
        if self.cues.contains_key(&entry.cue_id) {
            return Err(PatchCueError::DuplicateCue {
                cue_id: entry.cue_id,
            });
        }
        self.cues.insert(entry.cue_id.clone(), entry);
        Ok(())
    }

    pub fn get_cue(&self, cue_id: &str) -> Option<&PatchCueEntry> {
        self.cues.get(cue_id)
    }

    pub fn registered_cue_ids(&self) -> Vec<String> {
        self.cues.keys().cloned().collect()
    }

    pub fn begin_preload(&mut self, slot_index: usize, cue_id: &str) -> Result<(), PatchCueError> {
        if !self.cues.contains_key(cue_id) {
            return Err(PatchCueError::CueNotFound {
                cue_id: cue_id.to_owned(),
            });
        }
        let slot_count = self.slots.len();
        let slot = self
            .slots
            .get_mut(slot_index)
            .ok_or(PatchCueError::InvalidSlotIndex {
                index: slot_index,
                count: slot_count,
            })?;
        slot.state = PreloadSlotState::Preloading {
            cue_id: cue_id.to_owned(),
            progress_permille: 0,
        };
        Ok(())
    }

    pub fn update_preload_progress(
        &mut self,
        slot_index: usize,
        progress_permille: u16,
    ) -> Result<(), PatchCueError> {
        if progress_permille > PERMILLE_MAX {
            return Err(PatchCueError::InvalidProgress {
                value: progress_permille,
            });
        }
        let slot_count = self.slots.len();
        let slot = self
            .slots
            .get_mut(slot_index)
            .ok_or(PatchCueError::InvalidSlotIndex {
                index: slot_index,
                count: slot_count,
            })?;
        let cue_id = match &slot.state {
            PreloadSlotState::Preloading { cue_id, .. } => cue_id.clone(),
            _ => {
                return Err(PatchCueError::InvalidConfiguration {
                    reason: "仅处于预加载中的槽位可更新进度".to_owned(),
                });
            }
        };
        if progress_permille == PERMILLE_MAX {
            slot.state = PreloadSlotState::Ready { cue_id };
        } else {
            slot.state = PreloadSlotState::Preloading {
                cue_id,
                progress_permille,
            };
        }
        Ok(())
    }

    pub fn fail_preload(&mut self, slot_index: usize, reason: &str) -> Result<(), PatchCueError> {
        if reason.trim().is_empty() {
            return Err(PatchCueError::EmptyIdentifier {
                field: "reason".to_owned(),
            });
        }
        let slot_count = self.slots.len();
        let slot = self
            .slots
            .get_mut(slot_index)
            .ok_or(PatchCueError::InvalidSlotIndex {
                index: slot_index,
                count: slot_count,
            })?;
        let cue_id = match &slot.state {
            PreloadSlotState::Preloading { cue_id, .. } | PreloadSlotState::Ready { cue_id } => {
                cue_id.clone()
            }
            _ => {
                return Err(PatchCueError::InvalidConfiguration {
                    reason: "当前槽位状态不支持标记失败".to_owned(),
                });
            }
        };
        slot.state = PreloadSlotState::Failed {
            cue_id,
            reason: reason.to_owned(),
        };
        Ok(())
    }

    pub fn activate_slot(
        &mut self,
        slot_index: usize,
        preserve_tails: bool,
    ) -> Result<DispatchRecord, PatchCueError> {
        let slot_count = self.slots.len();
        let cue_id = match self.slots.get(slot_index) {
            Some(slot) => match &slot.state {
                PreloadSlotState::Ready { cue_id } => cue_id.clone(),
                _ => return Err(PatchCueError::PreloadNotReady { slot_index }),
            },
            None => {
                return Err(PatchCueError::InvalidSlotIndex {
                    index: slot_index,
                    count: slot_count,
                });
            }
        };
        let record = self.perform_switch(&cue_id, preserve_tails, false)?;
        for slot in &mut self.slots {
            if slot.slot_index == slot_index {
                slot.state = PreloadSlotState::Active {
                    cue_id: cue_id.clone(),
                };
            } else if let PreloadSlotState::Active { cue_id: old_cue } = &slot.state {
                slot.state = PreloadSlotState::Cooldown {
                    cue_id: old_cue.clone(),
                    remaining_ms: self.policy.min_jump_cooldown_ms.min(u32::MAX as u64) as u32,
                };
            }
        }
        Ok(record)
    }

    pub fn switch_to_cue(
        &mut self,
        cue_id: &str,
        preserve_tails: bool,
    ) -> Result<DispatchRecord, PatchCueError> {
        self.perform_switch(cue_id, preserve_tails, false)
    }

    pub fn evaluate_jump_guard(
        &self,
        request: &JumpRequest,
    ) -> Result<JumpGuardOutcome, PatchCueError> {
        let target =
            self.cues
                .get(&request.target_cue_id)
                .ok_or_else(|| PatchCueError::CueNotFound {
                    cue_id: request.target_cue_id.clone(),
                })?;
        let active_protected = self
            .active_cue_id
            .as_deref()
            .and_then(|id| self.cues.get(id))
            .is_some_and(|entry| entry.emergency_protected);
        let bypass_allowed = request.force_override && self.policy.allow_override_with_force;

        if !bypass_allowed && let Some(last_ts) = self.last_jump_timestamp_ms {
            let elapsed = self.now_ms.saturating_sub(last_ts);
            if elapsed < self.policy.min_jump_cooldown_ms {
                return Ok(JumpGuardOutcome::BlockedByCooldown {
                    remaining_ms: self.policy.min_jump_cooldown_ms - elapsed,
                });
            }
        }

        if (active_protected || target.emergency_protected) && !bypass_allowed {
            if self.policy.confirm_required_for_protected && !request.operator_confirmed {
                return Ok(JumpGuardOutcome::BlockedRequiresConfirmation {
                    reason: "目标或当前曲目处于紧急跳曲保护状态，需要操作员确认".to_owned(),
                });
            }
            if !self.policy.confirm_required_for_protected {
                return Ok(JumpGuardOutcome::BlockedProtectedCue {
                    reason: "目标或当前曲目处于硬性保护锁定状态".to_owned(),
                });
            }
        }

        Ok(JumpGuardOutcome::Allowed)
    }

    pub fn request_emergency_jump(
        &mut self,
        request: JumpRequest,
    ) -> Result<DispatchRecord, PatchCueError> {
        match self.evaluate_jump_guard(&request)? {
            JumpGuardOutcome::Allowed => {}
            JumpGuardOutcome::BlockedRequiresConfirmation { reason }
            | JumpGuardOutcome::BlockedProtectedCue { reason } => {
                return Err(PatchCueError::JumpBlocked { reason });
            }
            JumpGuardOutcome::BlockedByCooldown { remaining_ms } => {
                return Err(PatchCueError::JumpBlocked {
                    reason: format!("跳曲冷却未结束，剩余 {remaining_ms} 毫秒"),
                });
            }
        }
        let from_cue_id = self.active_cue_id.clone();
        let record = self.perform_switch(&request.target_cue_id, request.preserve_tails, true)?;
        self.last_jump_timestamp_ms = Some(self.now_ms);
        let audit = EmergencyJumpAudit {
            sequence: self.next_audit_sequence,
            from_cue_id,
            to_cue_id: request.target_cue_id,
            timestamp_ms: self.now_ms,
            forced: request.force_override,
            preserved_tails: record.retained_tail_count,
        };
        self.next_audit_sequence = self.next_audit_sequence.saturating_add(1);
        self.emergency_audits.push(audit);
        Ok(record)
    }

    pub fn trigger_note_on(
        &mut self,
        channel: u8,
        note: u8,
        duration_ms: u32,
    ) -> Result<u64, PatchCueError> {
        let ch = MidiChannel::new(channel)?;
        let note_byte = MidiDataByte::new("note", note)?;
        let source_cue_id = self
            .active_cue_id
            .clone()
            .unwrap_or_else(|| "default".to_owned());
        if self.active_tails.len() >= self.policy.max_retained_tails {
            let oldest_id = self.active_tails.keys().next().copied().ok_or(
                PatchCueError::VoicePoolExhausted {
                    limit: self.policy.max_retained_tails,
                },
            )?;
            self.active_tails.remove(&oldest_id);
            self.stolen_tail_count = self.stolen_tail_count.saturating_add(1);
        }
        let voice_id = self.next_voice_id;
        self.next_voice_id = self.next_voice_id.saturating_add(1);
        let sustain_held = self.sustain_pedals.contains(&ch.as_u8());
        self.active_tails.insert(
            voice_id,
            ActiveTailVoice {
                voice_id,
                source_cue_id,
                channel: ch.as_u8(),
                note: note_byte.as_u8(),
                sustain_held,
                remaining_tail_ms: duration_ms,
                started_at_ms: self.now_ms,
            },
        );
        Ok(voice_id)
    }

    pub fn release_note(&mut self, channel: u8, note: u8) -> Result<usize, PatchCueError> {
        let ch = MidiChannel::new(channel)?;
        let note_byte = MidiDataByte::new("note", note)?;
        let mut to_remove = Vec::new();
        for (voice_id, voice) in &self.active_tails {
            if voice.channel == ch.as_u8() && voice.note == note_byte.as_u8() && !voice.sustain_held
            {
                to_remove.push(*voice_id);
            }
        }
        let removed = to_remove.len();
        for voice_id in to_remove {
            self.active_tails.remove(&voice_id);
        }
        Ok(removed)
    }

    pub fn set_sustain_pedal(&mut self, channel: u8, held: bool) -> Result<(), PatchCueError> {
        let ch = MidiChannel::new(channel)?;
        if held {
            self.sustain_pedals.insert(ch.as_u8());
        } else {
            self.sustain_pedals.remove(&ch.as_u8());
        }
        for voice in self.active_tails.values_mut() {
            if voice.channel == ch.as_u8() {
                voice.sustain_held = held;
            }
        }
        Ok(())
    }

    pub fn advance_time(&mut self, delta_ms: u64) {
        self.now_ms = self.now_ms.saturating_add(delta_ms);
        let delta_u32 = delta_ms.min(u32::MAX as u64) as u32;
        let mut expired_voices = Vec::new();
        for (voice_id, voice) in &mut self.active_tails {
            if !voice.sustain_held {
                voice.remaining_tail_ms = voice.remaining_tail_ms.saturating_sub(delta_u32);
                if voice.remaining_tail_ms == 0 {
                    expired_voices.push(*voice_id);
                }
            }
        }
        for voice_id in expired_voices {
            self.active_tails.remove(&voice_id);
        }
        for slot in &mut self.slots {
            if let PreloadSlotState::Cooldown { remaining_ms, .. } = &mut slot.state {
                *remaining_ms = remaining_ms.saturating_sub(delta_u32);
                if *remaining_ms == 0 {
                    slot.state = PreloadSlotState::Empty;
                }
            }
        }
    }

    pub fn active_cue_id(&self) -> Option<&str> {
        self.active_cue_id.as_deref()
    }

    pub fn slots(&self) -> &[PreloadSlot] {
        &self.slots
    }

    pub fn active_tails(&self) -> &BTreeMap<u64, ActiveTailVoice> {
        &self.active_tails
    }

    pub fn dispatch_history(&self) -> &[DispatchRecord] {
        &self.dispatch_history
    }

    pub fn emergency_audits(&self) -> &[EmergencyJumpAudit] {
        &self.emergency_audits
    }

    pub fn last_dispatched_address(&self, channel: u8) -> Option<PatchAddress> {
        self.last_dispatched_by_channel.get(&channel).copied()
    }

    pub fn stolen_tail_count(&self) -> u64 {
        self.stolen_tail_count
    }

    pub fn export_summary(&self) -> SetlistPatchSummary {
        let ready_slot_count = self
            .slots
            .iter()
            .filter(|slot| matches!(slot.state, PreloadSlotState::Ready { .. }))
            .count();
        SetlistPatchSummary {
            registered_cue_count: self.cues.len(),
            ready_slot_count,
            active_cue_id: self.active_cue_id.clone(),
            active_tail_count: self.active_tails.len(),
            stolen_tail_count: self.stolen_tail_count,
            total_dispatches: self.next_sequence.saturating_sub(1),
            emergency_jump_count: self.emergency_audits.len() as u64,
            now_ms: self.now_ms,
        }
    }

    fn perform_switch(
        &mut self,
        cue_id: &str,
        preserve_tails: bool,
        was_emergency_jump: bool,
    ) -> Result<DispatchRecord, PatchCueError> {
        let target = self
            .cues
            .get(cue_id)
            .ok_or_else(|| PatchCueError::CueNotFound {
                cue_id: cue_id.to_owned(),
            })?
            .clone();
        let prev_tail_remain = self
            .active_cue_id
            .as_deref()
            .and_then(|id| self.cues.get(id))
            .map(|entry| entry.tail_remain_ms)
            .unwrap_or(0);

        if preserve_tails {
            for voice in self.active_tails.values_mut() {
                if voice.remaining_tail_ms < prev_tail_remain {
                    voice.remaining_tail_ms = prev_tail_remain;
                }
            }
        } else {
            self.active_tails.clear();
        }

        let messages = target.address.to_midi_messages().to_vec();
        self.last_dispatched_by_channel
            .insert(target.address.channel.as_u8(), target.address);
        self.active_cue_id = Some(target.cue_id.clone());

        let record = DispatchRecord {
            sequence: self.next_sequence,
            cue_id: target.cue_id,
            timestamp_ms: self.now_ms,
            messages,
            was_emergency_jump,
            retained_tail_count: self.active_tails.len(),
        };
        self.next_sequence = self.next_sequence.saturating_add(1);
        if self.dispatch_history.len() >= self.policy.max_dispatch_history {
            self.dispatch_history.remove(0);
        }
        self.dispatch_history.push(record.clone());
        Ok(record)
    }
}

#[cfg(test)]
mod tests;
