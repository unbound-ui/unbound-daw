use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

fn default_audit_cap() -> usize {
    256
}

fn max_midi_channel() -> u8 {
    16
}

fn max_midi_data_byte() -> u8 {
    127
}

fn max_progress_permille() -> u16 {
    1000
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiProgramAddress {
    pub channel: u8,
    pub bank_msb: u8,
    pub bank_lsb: u8,
    pub program: u8,
}

impl MidiProgramAddress {
    pub fn new(
        channel: u8,
        bank_msb: u8,
        bank_lsb: u8,
        program: u8,
    ) -> Result<Self, PatchPreloadError> {
        let addr = Self {
            channel,
            bank_msb,
            bank_lsb,
            program,
        };
        addr.validate()?;
        Ok(addr)
    }

    pub fn validate(&self) -> Result<(), PatchPreloadError> {
        if self.channel < 1 || self.channel > max_midi_channel() {
            return Err(PatchPreloadError::InvalidMidiAddress(format!(
                "MIDI 通道超出范围（1..=16）：{}",
                self.channel
            )));
        }
        if self.bank_msb > max_midi_data_byte() {
            return Err(PatchPreloadError::InvalidMidiAddress(format!(
                "Bank MSB 超出范围（0..=127）：{}",
                self.bank_msb
            )));
        }
        if self.bank_lsb > max_midi_data_byte() {
            return Err(PatchPreloadError::InvalidMidiAddress(format!(
                "Bank LSB 超出范围（0..=127）：{}",
                self.bank_lsb
            )));
        }
        if self.program > max_midi_data_byte() {
            return Err(PatchPreloadError::InvalidMidiAddress(format!(
                "Program 编号超出范围（0..=127）：{}",
                self.program
            )));
        }
        Ok(())
    }

    pub fn bank_index(&self) -> u16 {
        ((self.bank_msb as u16) << 7) | (self.bank_lsb as u16)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchSlotState {
    Empty,
    Queued,
    Preloading { progress_permille: u16 },
    Ready,
    Active,
    Draining { remaining_tail_ms: u32 },
    Evicted,
    Failed { code: u16, reason: String },
}

impl PatchSlotState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Empty => "空置",
            Self::Queued => "排队预加载",
            Self::Preloading { .. } => "预加载中",
            Self::Ready => "已就绪",
            Self::Active => "当前激活",
            Self::Draining { .. } => "尾音衰减中",
            Self::Evicted => "已驱逐",
            Self::Failed { .. } => "预加载失败",
        }
    }

    pub fn is_warm(&self) -> bool {
        matches!(
            self,
            Self::Queued
                | Self::Preloading { .. }
                | Self::Ready
                | Self::Active
                | Self::Draining { .. }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchSwitchTiming {
    Immediate,
    NextBeat,
    NextBar,
    EndOfSection,
}

impl PatchSwitchTiming {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Immediate => "immediate",
            Self::NextBeat => "next_beat",
            Self::NextBar => "next_bar",
            Self::EndOfSection => "end_of_section",
        }
    }

    pub fn from_token(token: &str) -> Result<Self, PatchPreloadError> {
        match token {
            "immediate" => Ok(Self::Immediate),
            "next_beat" => Ok(Self::NextBeat),
            "next_bar" => Ok(Self::NextBar),
            "end_of_section" => Ok(Self::EndOfSection),
            _ => Err(PatchPreloadError::SerializationFormatError(format!(
                "无法识别的切换时机标记：{}",
                token
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZeroDropoutMode {
    HoldSustainedVoices,
    CrossfadeTailMs { fade_ms: u32 },
    DualInstanceSwap,
}

impl ZeroDropoutMode {
    pub fn as_token(self) -> String {
        match self {
            Self::HoldSustainedVoices => String::from("hold"),
            Self::CrossfadeTailMs { fade_ms } => format!("crossfade:{}", fade_ms),
            Self::DualInstanceSwap => String::from("dual"),
        }
    }

    pub fn from_token(token: &str) -> Result<Self, PatchPreloadError> {
        if token == "hold" {
            return Ok(Self::HoldSustainedVoices);
        }
        if token == "dual" {
            return Ok(Self::DualInstanceSwap);
        }
        if let Some(rest) = token.strip_prefix("crossfade:") {
            let fade_ms = rest.parse::<u32>().map_err(|_| {
                PatchPreloadError::SerializationFormatError(format!("交叉淡化时长无效：{}", token))
            })?;
            return Ok(Self::CrossfadeTailMs { fade_ms });
        }
        Err(PatchPreloadError::SerializationFormatError(format!(
            "无法识别的零断音切换模式：{}",
            token
        )))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreloadPolicy {
    pub max_warm_slots: usize,
    pub max_memory_budget_mb: u32,
    pub lookahead_songs: usize,
    pub default_crossfade_ms: u32,
    pub default_drain_tail_ms: u32,
    pub preload_timeout_ms: u32,
    pub deduplicate_bank_select: bool,
    pub require_ready_before_switch: bool,
}

impl PreloadPolicy {
    pub fn commercial_default() -> Self {
        Self {
            max_warm_slots: 16,
            max_memory_budget_mb: 2048,
            lookahead_songs: 3,
            default_crossfade_ms: 12,
            default_drain_tail_ms: 2500,
            preload_timeout_ms: 8000,
            deduplicate_bank_select: true,
            require_ready_before_switch: true,
        }
    }

    pub fn validate(&self) -> Result<(), PatchPreloadError> {
        if self.max_warm_slots == 0 {
            return Err(PatchPreloadError::InvalidPolicy(String::from(
                "最大预热槽位数必须大于 0",
            )));
        }
        if self.max_memory_budget_mb == 0 {
            return Err(PatchPreloadError::InvalidPolicy(String::from(
                "音色内存预算必须大于 0 MB",
            )));
        }
        if self.preload_timeout_ms == 0 {
            return Err(PatchPreloadError::InvalidPolicy(String::from(
                "预加载超时时间必须大于 0 毫秒",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchBankEntry {
    pub slot_id: String,
    pub song_id: String,
    pub patch_name: String,
    pub address: MidiProgramAddress,
    pub memory_footprint_mb: u32,
    pub estimated_load_ms: u32,
    pub estimated_tail_ms: u32,
    pub zero_dropout_mode: ZeroDropoutMode,
    pub switch_timing: PatchSwitchTiming,
    pub state: PatchSlotState,
    pub last_used_tick: u64,
    pub load_count: u64,
    pub switch_count: u64,
    pub active_voice_count: u32,
    pub pinned: bool,
}

impl PatchBankEntry {
    pub fn new(
        slot_id: String,
        song_id: String,
        patch_name: String,
        address: MidiProgramAddress,
        memory_footprint_mb: u32,
        estimated_load_ms: u32,
        estimated_tail_ms: u32,
        zero_dropout_mode: ZeroDropoutMode,
        switch_timing: PatchSwitchTiming,
    ) -> Result<Self, PatchPreloadError> {
        if slot_id.trim().is_empty() {
            return Err(PatchPreloadError::EmptyIdentifier(String::from(
                "音色槽位编号不能为空",
            )));
        }
        if song_id.trim().is_empty() {
            return Err(PatchPreloadError::EmptyIdentifier(String::from(
                "关联曲目编号不能为空",
            )));
        }
        if patch_name.trim().is_empty() {
            return Err(PatchPreloadError::EmptyIdentifier(String::from(
                "音色名称不能为空",
            )));
        }
        address.validate()?;
        Ok(Self {
            slot_id,
            song_id,
            patch_name,
            address,
            memory_footprint_mb,
            estimated_load_ms,
            estimated_tail_ms,
            zero_dropout_mode,
            switch_timing,
            state: PatchSlotState::Empty,
            last_used_tick: 0,
            load_count: 0,
            switch_count: 0,
            active_voice_count: 0,
            pinned: false,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiPatchMessage {
    BankSelectMsb { channel: u8, value: u8 },
    BankSelectLsb { channel: u8, value: u8 },
    ProgramChange { channel: u8, program: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchSwitchPlan {
    pub from_slot_id: Option<String>,
    pub to_slot_id: String,
    pub messages: Vec<MidiPatchMessage>,
    pub zero_dropout_mode: ZeroDropoutMode,
    pub switch_timing: PatchSwitchTiming,
    pub effective_tick: u64,
    pub crossfade_ms: u32,
    pub drain_tail_ms: u32,
    pub dropped_voices: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchPreloadEventKind {
    Registered,
    Unregistered,
    PreloadQueued,
    PreloadProgress,
    PreloadReady,
    PreloadFailed,
    Switched,
    DrainCompleted,
    Evicted,
    VoiceCountUpdated,
    MemoryReclaimed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchPreloadAuditEvent {
    pub seq: u64,
    pub tick: u64,
    pub slot_id: String,
    pub kind: PatchPreloadEventKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchPreloadTelemetry {
    pub total_slots: usize,
    pub warm_slots: usize,
    pub ready_slots: usize,
    pub active_slots: usize,
    pub draining_slots: usize,
    pub failed_slots: usize,
    pub used_memory_mb: u32,
    pub memory_budget_mb: u32,
    pub peak_memory_mb: u32,
    pub total_switches: u64,
    pub seamless_switches: u64,
    pub fallback_switches: u64,
    pub eviction_count: u64,
    pub deduplicated_cc_messages: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchPreloadError {
    InvalidPolicy(String),
    InvalidMidiAddress(String),
    EmptyIdentifier(String),
    DuplicateSlot(String),
    SlotNotFound(String),
    SlotNotReady(String),
    MemoryBudgetExceeded {
        requested_mb: u32,
        available_mb: u32,
        budget_mb: u32,
    },
    InvalidStateTransition {
        slot_id: String,
        from: String,
        to: String,
    },
    SlotBusy(String),
    ActiveSlotCannotEvict(String),
    SerializationFormatError(String),
}

impl fmt::Display for PatchPreloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "预加载策略无效：{}", msg),
            Self::InvalidMidiAddress(msg) => write!(f, "MIDI 音色地址无效：{}", msg),
            Self::EmptyIdentifier(msg) => write!(f, "标识符为空：{}", msg),
            Self::DuplicateSlot(id) => write!(f, "音色槽位已存在：{}", id),
            Self::SlotNotFound(id) => write!(f, "未找到音色槽位：{}", id),
            Self::SlotNotReady(id) => write!(f, "音色槽位尚未就绪，禁止硬切：{}", id),
            Self::MemoryBudgetExceeded {
                requested_mb,
                available_mb,
                budget_mb,
            } => write!(
                f,
                "音色内存预算不足：申请 {} MB，当前可用 {} MB，总预算 {} MB",
                requested_mb, available_mb, budget_mb
            ),
            Self::InvalidStateTransition { slot_id, from, to } => {
                write!(f, "槽位 {} 状态流转非法：{} -> {}", slot_id, from, to)
            }
            Self::SlotBusy(id) => write!(f, "音色槽位仍处于使用或尾音衰减中：{}", id),
            Self::ActiveSlotCannotEvict(id) => write!(f, "当前激活音色槽位不可驱逐：{}", id),
            Self::SerializationFormatError(msg) => write!(f, "快照格式解析失败：{}", msg),
        }
    }
}

impl std::error::Error for PatchPreloadError {}

#[derive(Debug, Clone)]
pub struct ProgramChangePreloadManager {
    policy: PreloadPolicy,
    slots: BTreeMap<String, PatchBankEntry>,
    active_slot_id: Option<String>,
    draining_slots: BTreeSet<String>,
    channel_last_address: BTreeMap<u8, MidiProgramAddress>,
    events: Vec<PatchPreloadAuditEvent>,
    next_seq: u64,
    peak_memory_mb: u32,
    total_switches: u64,
    seamless_switches: u64,
    fallback_switches: u64,
    eviction_count: u64,
    deduplicated_cc_messages: u64,
}

impl ProgramChangePreloadManager {
    pub fn new(policy: PreloadPolicy) -> Result<Self, PatchPreloadError> {
        policy.validate()?;
        Ok(Self {
            policy,
            slots: BTreeMap::new(),
            active_slot_id: None,
            draining_slots: BTreeSet::new(),
            channel_last_address: BTreeMap::new(),
            events: Vec::new(),
            next_seq: 1,
            peak_memory_mb: 0,
            total_switches: 0,
            seamless_switches: 0,
            fallback_switches: 0,
            eviction_count: 0,
            deduplicated_cc_messages: 0,
        })
    }

    pub fn policy(&self) -> &PreloadPolicy {
        &self.policy
    }

    pub fn slot(&self, slot_id: &str) -> Option<&PatchBankEntry> {
        self.slots.get(slot_id)
    }

    pub fn slots(&self) -> &BTreeMap<String, PatchBankEntry> {
        &self.slots
    }

    pub fn active_slot_id(&self) -> Option<&str> {
        self.active_slot_id.as_deref()
    }

    pub fn events(&self) -> &[PatchPreloadAuditEvent] {
        &self.events
    }

    pub fn used_memory_mb(&self) -> u32 {
        self.slots
            .values()
            .filter(|entry| entry.state.is_warm())
            .fold(0u32, |acc, entry| {
                acc.saturating_add(entry.memory_footprint_mb)
            })
    }

    pub fn warm_slot_count(&self) -> usize {
        self.slots
            .values()
            .filter(|entry| entry.state.is_warm())
            .count()
    }

    fn record_event(
        &mut self,
        tick: u64,
        slot_id: &str,
        kind: PatchPreloadEventKind,
        detail: String,
    ) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        if self.events.len() >= default_audit_cap() {
            self.events.remove(0);
        }
        self.events.push(PatchPreloadAuditEvent {
            seq,
            tick,
            slot_id: slot_id.to_string(),
            kind,
            detail,
        });
    }

    fn update_peak_memory(&mut self) {
        let used = self.used_memory_mb();
        if used > self.peak_memory_mb {
            self.peak_memory_mb = used;
        }
    }

    pub fn register_patch(&mut self, entry: PatchBankEntry) -> Result<(), PatchPreloadError> {
        entry.address.validate()?;
        if entry.slot_id.trim().is_empty() {
            return Err(PatchPreloadError::EmptyIdentifier(String::from(
                "音色槽位编号不能为空",
            )));
        }
        if self.slots.contains_key(&entry.slot_id) {
            return Err(PatchPreloadError::DuplicateSlot(entry.slot_id));
        }
        let slot_id = entry.slot_id.clone();
        let detail = format!(
            "登记音色 {}（{} MB）",
            entry.patch_name, entry.memory_footprint_mb
        );
        self.slots.insert(slot_id.clone(), entry);
        self.record_event(0, &slot_id, PatchPreloadEventKind::Registered, detail);
        Ok(())
    }

    pub fn unregister_patch(&mut self, slot_id: &str) -> Result<(), PatchPreloadError> {
        let entry = self
            .slots
            .get(slot_id)
            .ok_or_else(|| PatchPreloadError::SlotNotFound(slot_id.to_string()))?;
        if matches!(
            entry.state,
            PatchSlotState::Active | PatchSlotState::Draining { .. }
        ) {
            return Err(PatchPreloadError::SlotBusy(slot_id.to_string()));
        }
        self.slots.remove(slot_id);
        self.draining_slots.remove(slot_id);
        self.record_event(
            0,
            slot_id,
            PatchPreloadEventKind::Unregistered,
            String::from("移除音色槽位"),
        );
        Ok(())
    }

    pub fn set_pinned(&mut self, slot_id: &str, pinned: bool) -> Result<(), PatchPreloadError> {
        let entry = self
            .slots
            .get_mut(slot_id)
            .ok_or_else(|| PatchPreloadError::SlotNotFound(slot_id.to_string()))?;
        entry.pinned = pinned;
        Ok(())
    }

    pub fn evict_lru_for_memory(&mut self, needed_mb: u32, tick: u64) -> Vec<String> {
        let mut evicted = Vec::new();
        while self.used_memory_mb().saturating_add(needed_mb) > self.policy.max_memory_budget_mb
            || self.warm_slot_count() >= self.policy.max_warm_slots
        {
            let candidate = self
                .slots
                .values()
                .filter(|entry| {
                    !entry.pinned
                        && matches!(
                            entry.state,
                            PatchSlotState::Ready
                                | PatchSlotState::Queued
                                | PatchSlotState::Failed { .. }
                        )
                })
                .min_by_key(|entry| (entry.last_used_tick, entry.slot_id.as_str()))
                .map(|entry| entry.slot_id.clone());
            let Some(victim_id) = candidate else {
                break;
            };
            if let Some(victim) = self.slots.get_mut(&victim_id) {
                victim.state = PatchSlotState::Evicted;
                victim.active_voice_count = 0;
                self.eviction_count = self.eviction_count.saturating_add(1);
                let reclaimed_mb = victim.memory_footprint_mb;
                evicted.push(victim_id.clone());
                self.record_event(
                    tick,
                    &victim_id,
                    PatchPreloadEventKind::Evicted,
                    format!("按 LRU 驱逐并回收 {} MB", reclaimed_mb),
                );
            }
        }
        evicted
    }

    pub fn queue_preload(&mut self, slot_id: &str, tick: u64) -> Result<(), PatchPreloadError> {
        let (needed_mb, is_already_warm) = {
            let entry = self
                .slots
                .get(slot_id)
                .ok_or_else(|| PatchPreloadError::SlotNotFound(slot_id.to_string()))?;
            (entry.memory_footprint_mb, entry.state.is_warm())
        };
        if is_already_warm {
            return Ok(());
        }
        let evicted = self.evict_lru_for_memory(needed_mb, tick);
        if !evicted.is_empty() {
            self.record_event(
                tick,
                slot_id,
                PatchPreloadEventKind::MemoryReclaimed,
                format!("为预加载回收了 {} 个槽位", evicted.len()),
            );
        }
        let used = self.used_memory_mb();
        if used.saturating_add(needed_mb) > self.policy.max_memory_budget_mb {
            let available_mb = self.policy.max_memory_budget_mb.saturating_sub(used);
            return Err(PatchPreloadError::MemoryBudgetExceeded {
                requested_mb: needed_mb,
                available_mb,
                budget_mb: self.policy.max_memory_budget_mb,
            });
        }
        let entry = self
            .slots
            .get_mut(slot_id)
            .ok_or_else(|| PatchPreloadError::SlotNotFound(slot_id.to_string()))?;
        entry.state = PatchSlotState::Queued;
        entry.last_used_tick = tick;
        self.update_peak_memory();
        self.record_event(
            tick,
            slot_id,
            PatchPreloadEventKind::PreloadQueued,
            format!("加入预加载队列（{} MB）", needed_mb),
        );
        Ok(())
    }

    pub fn advance_preload(
        &mut self,
        slot_id: &str,
        progress_permille: u16,
        tick: u64,
    ) -> Result<PatchSlotState, PatchPreloadError> {
        let clamped = progress_permille.min(max_progress_permille());
        let next_state = {
            let entry = self
                .slots
                .get_mut(slot_id)
                .ok_or_else(|| PatchPreloadError::SlotNotFound(slot_id.to_string()))?;
            match &entry.state {
                PatchSlotState::Queued | PatchSlotState::Preloading { .. } => {
                    if clamped >= max_progress_permille() {
                        entry.state = PatchSlotState::Ready;
                        entry.load_count = entry.load_count.saturating_add(1);
                    } else {
                        entry.state = PatchSlotState::Preloading {
                            progress_permille: clamped,
                        };
                    }
                    entry.last_used_tick = tick;
                    entry.state.clone()
                }
                PatchSlotState::Ready | PatchSlotState::Active => return Ok(entry.state.clone()),
                other => {
                    return Err(PatchPreloadError::InvalidStateTransition {
                        slot_id: slot_id.to_string(),
                        from: String::from(other.label()),
                        to: String::from("预加载中/已就绪"),
                    });
                }
            }
        };
        if matches!(next_state, PatchSlotState::Ready) {
            self.record_event(
                tick,
                slot_id,
                PatchPreloadEventKind::PreloadReady,
                String::from("音色预加载完成并进入就绪态"),
            );
        } else {
            self.record_event(
                tick,
                slot_id,
                PatchPreloadEventKind::PreloadProgress,
                format!("预加载进度 {}‰", clamped),
            );
        }
        Ok(next_state)
    }

    pub fn mark_preload_failed(
        &mut self,
        slot_id: &str,
        code: u16,
        reason: String,
        tick: u64,
    ) -> Result<(), PatchPreloadError> {
        let entry = self
            .slots
            .get_mut(slot_id)
            .ok_or_else(|| PatchPreloadError::SlotNotFound(slot_id.to_string()))?;
        if matches!(entry.state, PatchSlotState::Active) {
            return Err(PatchPreloadError::InvalidStateTransition {
                slot_id: slot_id.to_string(),
                from: String::from(entry.state.label()),
                to: String::from("预加载失败"),
            });
        }
        entry.state = PatchSlotState::Failed {
            code,
            reason: reason.clone(),
        };
        self.record_event(
            tick,
            slot_id,
            PatchPreloadEventKind::PreloadFailed,
            format!("错误码 {}：{}", code, reason),
        );
        Ok(())
    }

    pub fn update_active_voices(
        &mut self,
        slot_id: &str,
        voice_count: u32,
    ) -> Result<(), PatchPreloadError> {
        let entry = self
            .slots
            .get_mut(slot_id)
            .ok_or_else(|| PatchPreloadError::SlotNotFound(slot_id.to_string()))?;
        entry.active_voice_count = voice_count;
        let last_used_tick = entry.last_used_tick;
        self.record_event(
            last_used_tick,
            slot_id,
            PatchPreloadEventKind::VoiceCountUpdated,
            format!("当前发声复音数：{}", voice_count),
        );
        Ok(())
    }

    pub fn plan_and_commit_switch(
        &mut self,
        to_slot_id: &str,
        tick: u64,
        beat_boundary_tick: u64,
        bar_boundary_tick: u64,
        section_end_tick: u64,
    ) -> Result<PatchSwitchPlan, PatchPreloadError> {
        let (target_address, target_timing, target_mode, target_state_ready, target_tail_ms) = {
            let entry = self
                .slots
                .get(to_slot_id)
                .ok_or_else(|| PatchPreloadError::SlotNotFound(to_slot_id.to_string()))?;
            let ready = matches!(entry.state, PatchSlotState::Ready | PatchSlotState::Active);
            (
                entry.address,
                entry.switch_timing,
                entry.zero_dropout_mode,
                ready,
                entry.estimated_tail_ms,
            )
        };
        if self.policy.require_ready_before_switch && !target_state_ready {
            return Err(PatchPreloadError::SlotNotReady(to_slot_id.to_string()));
        }
        let effective_tick = match target_timing {
            PatchSwitchTiming::Immediate => tick,
            PatchSwitchTiming::NextBeat => beat_boundary_tick.max(tick),
            PatchSwitchTiming::NextBar => bar_boundary_tick.max(tick),
            PatchSwitchTiming::EndOfSection => section_end_tick.max(tick),
        };
        let mut messages = Vec::new();
        let previous_addr = self
            .channel_last_address
            .get(&target_address.channel)
            .copied();
        let emit_bank = match previous_addr {
            Some(prev) if self.policy.deduplicate_bank_select => {
                prev.bank_msb != target_address.bank_msb || prev.bank_lsb != target_address.bank_lsb
            }
            _ => true,
        };
        if emit_bank {
            messages.push(MidiPatchMessage::BankSelectMsb {
                channel: target_address.channel,
                value: target_address.bank_msb,
            });
            messages.push(MidiPatchMessage::BankSelectLsb {
                channel: target_address.channel,
                value: target_address.bank_lsb,
            });
        } else {
            self.deduplicated_cc_messages = self.deduplicated_cc_messages.saturating_add(2);
        }
        messages.push(MidiPatchMessage::ProgramChange {
            channel: target_address.channel,
            program: target_address.program,
        });
        self.channel_last_address
            .insert(target_address.channel, target_address);

        let from_slot_id = self.active_slot_id.clone();
        let mut drain_tail_ms = 0u32;
        if let Some(ref prev_id) = from_slot_id {
            if prev_id != to_slot_id {
                if let Some(prev_entry) = self.slots.get_mut(prev_id) {
                    let tail = if prev_entry.estimated_tail_ms > 0 {
                        prev_entry.estimated_tail_ms
                    } else {
                        self.policy.default_drain_tail_ms
                    };
                    if prev_entry.active_voice_count > 0 || tail > 0 {
                        prev_entry.state = PatchSlotState::Draining {
                            remaining_tail_ms: tail,
                        };
                        self.draining_slots.insert(prev_id.clone());
                        drain_tail_ms = tail;
                    } else {
                        prev_entry.state = PatchSlotState::Ready;
                    }
                }
            }
        }
        let crossfade_ms = match target_mode {
            ZeroDropoutMode::CrossfadeTailMs { fade_ms } => fade_ms,
            ZeroDropoutMode::HoldSustainedVoices => self.policy.default_crossfade_ms,
            ZeroDropoutMode::DualInstanceSwap => 0,
        };
        if let Some(target_entry) = self.slots.get_mut(to_slot_id) {
            target_entry.state = PatchSlotState::Active;
            target_entry.last_used_tick = effective_tick;
            target_entry.switch_count = target_entry.switch_count.saturating_add(1);
        }
        self.draining_slots.remove(to_slot_id);
        self.active_slot_id = Some(to_slot_id.to_string());
        self.total_switches = self.total_switches.saturating_add(1);
        if target_state_ready {
            self.seamless_switches = self.seamless_switches.saturating_add(1);
        } else {
            self.fallback_switches = self.fallback_switches.saturating_add(1);
        }
        self.record_event(
            effective_tick,
            to_slot_id,
            PatchPreloadEventKind::Switched,
            format!(
                "零断音切换生效（淡化 {} ms，尾音保留 {} ms）",
                crossfade_ms,
                drain_tail_ms.max(target_tail_ms)
            ),
        );
        Ok(PatchSwitchPlan {
            from_slot_id,
            to_slot_id: to_slot_id.to_string(),
            messages,
            zero_dropout_mode: target_mode,
            switch_timing: target_timing,
            effective_tick,
            crossfade_ms,
            drain_tail_ms,
            dropped_voices: 0,
        })
    }

    pub fn tick_drain(&mut self, elapsed_ms: u32, tick: u64) -> Vec<String> {
        let mut completed = Vec::new();
        let active_drains: Vec<String> = self.draining_slots.iter().cloned().collect();
        for slot_id in active_drains {
            if let Some(entry) = self.slots.get_mut(&slot_id) {
                if let PatchSlotState::Draining { remaining_tail_ms } = entry.state {
                    let next_remaining = remaining_tail_ms.saturating_sub(elapsed_ms);
                    if next_remaining == 0 {
                        entry.state = PatchSlotState::Ready;
                        entry.active_voice_count = 0;
                        entry.last_used_tick = tick;
                        completed.push(slot_id.clone());
                    } else {
                        entry.state = PatchSlotState::Draining {
                            remaining_tail_ms: next_remaining,
                        };
                    }
                } else {
                    completed.push(slot_id.clone());
                }
            }
        }
        for slot_id in &completed {
            self.draining_slots.remove(slot_id);
            self.record_event(
                tick,
                slot_id,
                PatchPreloadEventKind::DrainCompleted,
                String::from("尾音衰减完毕，槽位回到就绪态"),
            );
        }
        completed
    }

    pub fn preload_lookahead_song_order(
        &mut self,
        song_order: &[String],
        current_index: usize,
        tick: u64,
    ) -> Result<Vec<String>, PatchPreloadError> {
        let mut queued = Vec::new();
        let end = current_index
            .saturating_add(self.policy.lookahead_songs)
            .min(song_order.len());
        let window: BTreeSet<&str> = song_order
            .iter()
            .skip(current_index)
            .take(end.saturating_sub(current_index))
            .map(String::as_str)
            .collect();
        let matching_ids: Vec<String> = self
            .slots
            .values()
            .filter(|entry| window.contains(entry.song_id.as_str()) && !entry.state.is_warm())
            .map(|entry| entry.slot_id.clone())
            .collect();
        for slot_id in matching_ids {
            self.queue_preload(&slot_id, tick)?;
            queued.push(slot_id);
        }
        Ok(queued)
    }

    pub fn telemetry(&self) -> PatchPreloadTelemetry {
        let mut warm_slots = 0usize;
        let mut ready_slots = 0usize;
        let mut active_slots = 0usize;
        let mut draining_slots = 0usize;
        let mut failed_slots = 0usize;
        let mut used_memory_mb = 0u32;
        for entry in self.slots.values() {
            if entry.state.is_warm() {
                warm_slots = warm_slots.saturating_add(1);
                used_memory_mb = used_memory_mb.saturating_add(entry.memory_footprint_mb);
            }
            match entry.state {
                PatchSlotState::Ready => ready_slots = ready_slots.saturating_add(1),
                PatchSlotState::Active => active_slots = active_slots.saturating_add(1),
                PatchSlotState::Draining { .. } => {
                    draining_slots = draining_slots.saturating_add(1)
                }
                PatchSlotState::Failed { .. } => failed_slots = failed_slots.saturating_add(1),
                _ => {}
            }
        }
        PatchPreloadTelemetry {
            total_slots: self.slots.len(),
            warm_slots,
            ready_slots,
            active_slots,
            draining_slots,
            failed_slots,
            used_memory_mb,
            memory_budget_mb: self.policy.max_memory_budget_mb,
            peak_memory_mb: self.peak_memory_mb,
            total_switches: self.total_switches,
            seamless_switches: self.seamless_switches,
            fallback_switches: self.fallback_switches,
            eviction_count: self.eviction_count,
            deduplicated_cc_messages: self.deduplicated_cc_messages,
        }
    }

    pub fn encode_snapshot_lines(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "POLICY|{}|{}|{}|{}|{}|{}|{}|{}",
            self.policy.max_warm_slots,
            self.policy.max_memory_budget_mb,
            self.policy.lookahead_songs,
            self.policy.default_crossfade_ms,
            self.policy.default_drain_tail_ms,
            self.policy.preload_timeout_ms,
            self.policy.deduplicate_bank_select,
            self.policy.require_ready_before_switch
        ));
        for entry in self.slots.values() {
            lines.push(format!(
                "SLOT|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                entry.slot_id,
                entry.song_id,
                entry.patch_name,
                entry.address.channel,
                entry.address.bank_msb,
                entry.address.bank_lsb,
                entry.address.program,
                entry.memory_footprint_mb,
                entry.estimated_load_ms,
                entry.estimated_tail_ms,
                entry.zero_dropout_mode.as_token(),
                entry.switch_timing.as_token(),
                entry.pinned
            ));
        }
        lines.join("\n")
    }

    pub fn decode_snapshot_lines(raw: &str) -> Result<Self, PatchPreloadError> {
        let mut manager: Option<Self> = None;
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let parts: Vec<&str> = trimmed.split('|').collect();
            match parts.first().copied() {
                Some("POLICY") => {
                    if parts.len() != 9 {
                        return Err(PatchPreloadError::SerializationFormatError(String::from(
                            "POLICY 行字段数量错误",
                        )));
                    }
                    let policy = PreloadPolicy {
                        max_warm_slots: parts[1].parse::<usize>().map_err(|_| {
                            PatchPreloadError::SerializationFormatError(String::from(
                                "max_warm_slots 解析失败",
                            ))
                        })?,
                        max_memory_budget_mb: parts[2].parse::<u32>().map_err(|_| {
                            PatchPreloadError::SerializationFormatError(String::from(
                                "max_memory_budget_mb 解析失败",
                            ))
                        })?,
                        lookahead_songs: parts[3].parse::<usize>().map_err(|_| {
                            PatchPreloadError::SerializationFormatError(String::from(
                                "lookahead_songs 解析失败",
                            ))
                        })?,
                        default_crossfade_ms: parts[4].parse::<u32>().map_err(|_| {
                            PatchPreloadError::SerializationFormatError(String::from(
                                "default_crossfade_ms 解析失败",
                            ))
                        })?,
                        default_drain_tail_ms: parts[5].parse::<u32>().map_err(|_| {
                            PatchPreloadError::SerializationFormatError(String::from(
                                "default_drain_tail_ms 解析失败",
                            ))
                        })?,
                        preload_timeout_ms: parts[6].parse::<u32>().map_err(|_| {
                            PatchPreloadError::SerializationFormatError(String::from(
                                "preload_timeout_ms 解析失败",
                            ))
                        })?,
                        deduplicate_bank_select: parts[7].parse::<bool>().map_err(|_| {
                            PatchPreloadError::SerializationFormatError(String::from(
                                "deduplicate_bank_select 解析失败",
                            ))
                        })?,
                        require_ready_before_switch: parts[8].parse::<bool>().map_err(|_| {
                            PatchPreloadError::SerializationFormatError(String::from(
                                "require_ready_before_switch 解析失败",
                            ))
                        })?,
                    };
                    manager = Some(Self::new(policy)?);
                }
                Some("SLOT") => {
                    let mgr = manager.as_mut().ok_or_else(|| {
                        PatchPreloadError::SerializationFormatError(String::from(
                            "缺少 POLICY 头记录",
                        ))
                    })?;
                    if parts.len() != 14 {
                        return Err(PatchPreloadError::SerializationFormatError(String::from(
                            "SLOT 行字段数量错误",
                        )));
                    }
                    let addr = MidiProgramAddress::new(
                        parts[4].parse::<u8>().map_err(|_| {
                            PatchPreloadError::SerializationFormatError(String::from(
                                "channel 解析失败",
                            ))
                        })?,
                        parts[5].parse::<u8>().map_err(|_| {
                            PatchPreloadError::SerializationFormatError(String::from(
                                "bank_msb 解析失败",
                            ))
                        })?,
                        parts[6].parse::<u8>().map_err(|_| {
                            PatchPreloadError::SerializationFormatError(String::from(
                                "bank_lsb 解析失败",
                            ))
                        })?,
                        parts[7].parse::<u8>().map_err(|_| {
                            PatchPreloadError::SerializationFormatError(String::from(
                                "program 解析失败",
                            ))
                        })?,
                    )?;
                    let mut entry = PatchBankEntry::new(
                        parts[1].to_string(),
                        parts[2].to_string(),
                        parts[3].to_string(),
                        addr,
                        parts[8].parse::<u32>().map_err(|_| {
                            PatchPreloadError::SerializationFormatError(String::from(
                                "memory_footprint_mb 解析失败",
                            ))
                        })?,
                        parts[9].parse::<u32>().map_err(|_| {
                            PatchPreloadError::SerializationFormatError(String::from(
                                "estimated_load_ms 解析失败",
                            ))
                        })?,
                        parts[10].parse::<u32>().map_err(|_| {
                            PatchPreloadError::SerializationFormatError(String::from(
                                "estimated_tail_ms 解析失败",
                            ))
                        })?,
                        ZeroDropoutMode::from_token(parts[11])?,
                        PatchSwitchTiming::from_token(parts[12])?,
                    )?;
                    entry.pinned = parts[13].parse::<bool>().map_err(|_| {
                        PatchPreloadError::SerializationFormatError(String::from("pinned 解析失败"))
                    })?;
                    mgr.register_patch(entry)?;
                }
                _ => {
                    return Err(PatchPreloadError::SerializationFormatError(format!(
                        "未知快照记录类型：{}",
                        trimmed
                    )));
                }
            }
        }
        manager.ok_or_else(|| {
            PatchPreloadError::SerializationFormatError(String::from("快照内容为空"))
        })
    }
}

#[cfg(test)]
mod tests;
