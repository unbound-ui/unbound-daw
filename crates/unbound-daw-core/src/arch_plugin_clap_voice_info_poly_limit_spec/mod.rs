use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FLAG_SUPPORTS_OVERLAPPING_NOTES: u64 = 1;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_KEY: u8 = 127;
const DEFAULT_MAX_AUDIT_ENTRIES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceInfoFlags {
    pub supports_overlapping_notes: bool,
    pub raw_bits: u64,
}

impl VoiceInfoFlags {
    pub fn empty() -> Self {
        Self {
            supports_overlapping_notes: false,
            raw_bits: 0,
        }
    }

    pub fn overlapping_enabled() -> Self {
        Self {
            supports_overlapping_notes: true,
            raw_bits: FLAG_SUPPORTS_OVERLAPPING_NOTES,
        }
    }

    pub fn from_raw_bits(raw_bits: u64) -> Self {
        Self {
            supports_overlapping_notes: (raw_bits & FLAG_SUPPORTS_OVERLAPPING_NOTES) != 0,
            raw_bits,
        }
    }

    pub fn to_raw_bits(self) -> u64 {
        let mut bits = self.raw_bits;
        if self.supports_overlapping_notes {
            bits |= FLAG_SUPPORTS_OVERLAPPING_NOTES;
        } else {
            bits &= !FLAG_SUPPORTS_OVERLAPPING_NOTES;
        }
        bits
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClapVoiceInfo {
    pub voice_count: u32,
    pub voice_capacity: u32,
    pub flags: VoiceInfoFlags,
}

impl ClapVoiceInfo {
    pub fn new(
        voice_count: u32,
        voice_capacity: u32,
        flags: VoiceInfoFlags,
    ) -> Result<Self, VoiceSpecError> {
        let info = Self {
            voice_count,
            voice_capacity,
            flags,
        };
        info.validate()?;
        Ok(info)
    }

    pub fn validate(&self) -> Result<(), VoiceSpecError> {
        if self.voice_count == 0 {
            return Err(VoiceSpecError::InvalidVoiceCount {
                voice_count: self.voice_count,
            });
        }
        if self.voice_capacity == 0 || self.voice_count > self.voice_capacity {
            return Err(VoiceSpecError::VoiceCountExceedsCapacity {
                voice_count: self.voice_count,
                voice_capacity: self.voice_capacity,
            });
        }
        Ok(())
    }

    pub fn supports_overlapping_notes(&self) -> bool {
        self.flags.supports_overlapping_notes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceStealPolicy {
    OldestFirst,
    LowestVelocity,
    LowestPriority,
    PreferReleasing,
    RejectNew,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverlappingNotePolicy {
    AllowIndependent,
    StealSameKeyOldest,
    RetriggerSameKey,
    RejectDuplicateKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceLifecycle {
    Active,
    Releasing,
    Stolen,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreemptReason {
    OverlappingSameKeyLimit,
    GlobalPolyphonyCap,
    SameKeyRetrigger,
    CapacityShrink,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RejectReason {
    GlobalCapRejectPolicy,
    OverlappingSameKeyRejected,
    DuplicateNoteId,
    ZeroEffectivePolyphony,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct VoiceKey {
    pub port_index: u16,
    pub channel: u8,
    pub key: u8,
}

impl VoiceKey {
    pub fn new(port_index: u16, channel: u8, key: u8) -> Result<Self, VoiceSpecError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(VoiceSpecError::InvalidChannel { channel });
        }
        if key > MAX_MIDI_KEY {
            return Err(VoiceSpecError::InvalidMidiKey { key });
        }
        Ok(Self {
            port_index,
            channel,
            key,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceRequest {
    pub note_id: u32,
    pub voice_key: VoiceKey,
    pub velocity: f64,
    pub start_sample: u64,
    pub priority: u8,
}

impl VoiceRequest {
    pub fn validate(&self) -> Result<(), VoiceSpecError> {
        if self.voice_key.channel > MAX_MIDI_CHANNEL {
            return Err(VoiceSpecError::InvalidChannel {
                channel: self.voice_key.channel,
            });
        }
        if self.voice_key.key > MAX_MIDI_KEY {
            return Err(VoiceSpecError::InvalidMidiKey {
                key: self.voice_key.key,
            });
        }
        if !self.velocity.is_finite() || self.velocity < 0.0 || self.velocity > 1.0 {
            return Err(VoiceSpecError::InvalidVelocity {
                velocity: self.velocity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveVoice {
    pub slot_id: u32,
    pub note_id: u32,
    pub voice_key: VoiceKey,
    pub velocity: f64,
    pub start_sample: u64,
    pub priority: u8,
    pub lifecycle: VoiceLifecycle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolyLimitConfig {
    pub max_host_polyphony: u32,
    pub steal_policy: VoiceStealPolicy,
    pub overlap_policy: OverlappingNotePolicy,
    pub max_per_key_overlap: u32,
    pub reserve_release_headroom: u32,
    pub max_audit_entries: usize,
}

impl Default for PolyLimitConfig {
    fn default() -> Self {
        Self {
            max_host_polyphony: 64,
            steal_policy: VoiceStealPolicy::PreferReleasing,
            overlap_policy: OverlappingNotePolicy::AllowIndependent,
            max_per_key_overlap: 4,
            reserve_release_headroom: 0,
            max_audit_entries: DEFAULT_MAX_AUDIT_ENTRIES,
        }
    }
}

impl PolyLimitConfig {
    pub fn validate_against(&self, voice_info: &ClapVoiceInfo) -> Result<(), VoiceSpecError> {
        voice_info.validate()?;
        if self.max_host_polyphony == 0 {
            return Err(VoiceSpecError::ZeroMaxHostPolyphony);
        }
        if self.max_per_key_overlap == 0 {
            return Err(VoiceSpecError::ZeroPerKeyOverlap);
        }
        let raw_cap = self.max_host_polyphony.min(voice_info.voice_count);
        if self.reserve_release_headroom >= raw_cap {
            return Err(VoiceSpecError::InvalidReserveHeadroom {
                headroom: self.reserve_release_headroom,
                effective_cap: raw_cap,
            });
        }
        if matches!(self.overlap_policy, OverlappingNotePolicy::AllowIndependent)
            && self.max_per_key_overlap > 1
            && !voice_info.supports_overlapping_notes()
        {
            return Err(VoiceSpecError::OverlapUnsupportedByPlugin);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocationOutcome {
    Allocated {
        slot_id: u32,
        effective_limit: u32,
    },
    AllocatedBySteal {
        slot_id: u32,
        stolen_note_id: u32,
        stolen_slot_id: u32,
        reason: PreemptReason,
    },
    Rejected {
        reason: RejectReason,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreemptAuditEntry {
    pub sample_pos: u64,
    pub incoming_note_id: u32,
    pub stolen_note_id: u32,
    pub stolen_slot_id: u32,
    pub reason: PreemptReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicePoolSummary {
    pub plugin_voice_count: u32,
    pub plugin_voice_capacity: u32,
    pub effective_limit: u32,
    pub active_voices: usize,
    pub releasing_voices: usize,
    pub stolen_total: u64,
    pub rejected_total: u64,
    pub audit_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VoiceSpecError {
    InvalidVoiceCount {
        voice_count: u32,
    },
    VoiceCountExceedsCapacity {
        voice_count: u32,
        voice_capacity: u32,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidMidiKey {
        key: u8,
    },
    InvalidVelocity {
        velocity: f64,
    },
    ZeroMaxHostPolyphony,
    ZeroPerKeyOverlap,
    InvalidReserveHeadroom {
        headroom: u32,
        effective_cap: u32,
    },
    OverlapUnsupportedByPlugin,
    UnknownNoteId {
        note_id: u32,
    },
    EmptyPluginId,
    DuplicatePluginId {
        plugin_id: String,
    },
    PluginNotFound {
        plugin_id: String,
    },
}

impl fmt::Display for VoiceSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVoiceCount { voice_count } => {
                write!(f, "插件复音数量无效：{voice_count}，必须大于 0")
            }
            Self::VoiceCountExceedsCapacity {
                voice_count,
                voice_capacity,
            } => write!(
                f,
                "插件复音数量 {voice_count} 超过最大容量 {voice_capacity}"
            ),
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道编号越界：{channel}，有效范围为 0..=15")
            }
            Self::InvalidMidiKey { key } => {
                write!(f, "MIDI 音高编号越界：{key}，有效范围为 0..=127")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度值无效：{velocity}，必须为 0.0..=1.0 的有限数值")
            }
            Self::ZeroMaxHostPolyphony => {
                write!(f, "宿主最大复音上限必须大于 0")
            }
            Self::ZeroPerKeyOverlap => {
                write!(f, "单键最大重叠声部数必须大于 0")
            }
            Self::InvalidReserveHeadroom {
                headroom,
                effective_cap,
            } => write!(
                f,
                "释放预留余量 {headroom} 必须小于有效复音上限 {effective_cap}"
            ),
            Self::OverlapUnsupportedByPlugin => {
                write!(f, "插件未声明支持重叠同键音符，无法启用独立重叠策略")
            }
            Self::UnknownNoteId { note_id } => {
                write!(f, "未找到对应的活动音符标识：{note_id}")
            }
            Self::EmptyPluginId => {
                write!(f, "插件标识不能为空")
            }
            Self::DuplicatePluginId { plugin_id } => {
                write!(f, "插件标识已存在：{plugin_id}")
            }
            Self::PluginNotFound { plugin_id } => {
                write!(f, "未找到已注册的插件：{plugin_id}")
            }
        }
    }
}

impl std::error::Error for VoiceSpecError {}

#[derive(Debug, Clone)]
pub struct VoicePool {
    voice_info: ClapVoiceInfo,
    config: PolyLimitConfig,
    voices: BTreeMap<u32, ActiveVoice>,
    key_index: BTreeMap<VoiceKey, BTreeSet<u32>>,
    free_slots: BTreeSet<u32>,
    next_slot_id: u32,
    stolen_total: u64,
    rejected_total: u64,
    audit_log: Vec<PreemptAuditEntry>,
}

impl VoicePool {
    pub fn new(voice_info: ClapVoiceInfo, config: PolyLimitConfig) -> Result<Self, VoiceSpecError> {
        config.validate_against(&voice_info)?;
        Ok(Self {
            voice_info,
            config,
            voices: BTreeMap::new(),
            key_index: BTreeMap::new(),
            free_slots: BTreeSet::new(),
            next_slot_id: 0,
            stolen_total: 0,
            rejected_total: 0,
            audit_log: Vec::new(),
        })
    }

    pub fn voice_info(&self) -> ClapVoiceInfo {
        self.voice_info
    }

    pub fn config(&self) -> PolyLimitConfig {
        self.config
    }

    pub fn effective_limit(&self) -> u32 {
        let base = self
            .config
            .max_host_polyphony
            .min(self.voice_info.voice_count)
            .min(self.voice_info.voice_capacity);
        base.saturating_sub(self.config.reserve_release_headroom)
    }

    pub fn active_count(&self) -> usize {
        self.voices.len()
    }

    pub fn releasing_count(&self) -> usize {
        self.voices
            .values()
            .filter(|v| v.lifecycle == VoiceLifecycle::Releasing)
            .count()
    }

    pub fn per_key_count(&self, key: VoiceKey) -> usize {
        self.key_index.get(&key).map_or(0, BTreeSet::len)
    }

    pub fn audit_log(&self) -> &[PreemptAuditEntry] {
        &self.audit_log
    }

    pub fn get_voice(&self, note_id: u32) -> Option<&ActiveVoice> {
        self.voices.get(&note_id)
    }

    pub fn update_voice_info(
        &mut self,
        next: ClapVoiceInfo,
    ) -> Result<Vec<PreemptAuditEntry>, VoiceSpecError> {
        next.validate()?;
        if matches!(
            self.config.overlap_policy,
            OverlappingNotePolicy::AllowIndependent
        ) && self.config.max_per_key_overlap > 1
            && !next.supports_overlapping_notes()
        {
            return Err(VoiceSpecError::OverlapUnsupportedByPlugin);
        }
        let raw_cap = self.config.max_host_polyphony.min(next.voice_count);
        if self.config.reserve_release_headroom >= raw_cap {
            return Err(VoiceSpecError::InvalidReserveHeadroom {
                headroom: self.config.reserve_release_headroom,
                effective_cap: raw_cap,
            });
        }
        self.voice_info = next;
        let target_limit = self.effective_limit() as usize;
        let mut evicted = Vec::new();
        while self.voices.len() > target_limit {
            if let Some(victim_id) = self.pick_global_victim(self.config.steal_policy) {
                if let Some(removed) = self.remove_voice_record(victim_id) {
                    let entry = PreemptAuditEntry {
                        sample_pos: removed.start_sample,
                        incoming_note_id: 0,
                        stolen_note_id: removed.note_id,
                        stolen_slot_id: removed.slot_id,
                        reason: PreemptReason::CapacityShrink,
                    };
                    self.record_audit(entry);
                    evicted.push(entry);
                }
            } else {
                break;
            }
        }
        Ok(evicted)
    }

    pub fn trigger_note(&mut self, req: VoiceRequest) -> Result<AllocationOutcome, VoiceSpecError> {
        req.validate()?;
        let limit = self.effective_limit();
        if limit == 0 {
            self.rejected_total += 1;
            return Ok(AllocationOutcome::Rejected {
                reason: RejectReason::ZeroEffectivePolyphony,
            });
        }
        if self.voices.contains_key(&req.note_id) {
            self.rejected_total += 1;
            return Ok(AllocationOutcome::Rejected {
                reason: RejectReason::DuplicateNoteId,
            });
        }

        let same_key_count = self.per_key_count(req.voice_key);
        if same_key_count > 0 {
            match self.config.overlap_policy {
                OverlappingNotePolicy::RejectDuplicateKey => {
                    self.rejected_total += 1;
                    return Ok(AllocationOutcome::Rejected {
                        reason: RejectReason::OverlappingSameKeyRejected,
                    });
                }
                OverlappingNotePolicy::RetriggerSameKey => {
                    if let Some(victim_id) = self.pick_same_key_oldest(req.voice_key) {
                        return Ok(self.steal_and_allocate(
                            victim_id,
                            req,
                            PreemptReason::SameKeyRetrigger,
                        ));
                    }
                }
                OverlappingNotePolicy::StealSameKeyOldest => {
                    if same_key_count >= self.config.max_per_key_overlap as usize
                        && let Some(victim_id) = self.pick_same_key_oldest(req.voice_key)
                    {
                        return Ok(self.steal_and_allocate(
                            victim_id,
                            req,
                            PreemptReason::OverlappingSameKeyLimit,
                        ));
                    }
                }
                OverlappingNotePolicy::AllowIndependent => {
                    if !self.voice_info.supports_overlapping_notes() {
                        self.rejected_total += 1;
                        return Ok(AllocationOutcome::Rejected {
                            reason: RejectReason::OverlappingSameKeyRejected,
                        });
                    }
                    if same_key_count >= self.config.max_per_key_overlap as usize {
                        if let Some(victim_id) = self.pick_same_key_oldest(req.voice_key) {
                            return Ok(self.steal_and_allocate(
                                victim_id,
                                req,
                                PreemptReason::OverlappingSameKeyLimit,
                            ));
                        }
                    }
                }
            }
        }

        if self.voices.len() >= limit as usize {
            if self.config.steal_policy == VoiceStealPolicy::RejectNew {
                self.rejected_total += 1;
                return Ok(AllocationOutcome::Rejected {
                    reason: RejectReason::GlobalCapRejectPolicy,
                });
            }
            if let Some(victim_id) = self.pick_global_victim(self.config.steal_policy) {
                return Ok(self.steal_and_allocate(
                    victim_id,
                    req,
                    PreemptReason::GlobalPolyphonyCap,
                ));
            }
            self.rejected_total += 1;
            return Ok(AllocationOutcome::Rejected {
                reason: RejectReason::GlobalCapRejectPolicy,
            });
        }

        let slot_id = self.allocate_slot();
        let voice = ActiveVoice {
            slot_id,
            note_id: req.note_id,
            voice_key: req.voice_key,
            velocity: req.velocity,
            start_sample: req.start_sample,
            priority: req.priority,
            lifecycle: VoiceLifecycle::Active,
        };
        self.insert_voice_record(voice);
        Ok(AllocationOutcome::Allocated {
            slot_id,
            effective_limit: limit,
        })
    }

    pub fn begin_release(&mut self, note_id: u32) -> Result<(), VoiceSpecError> {
        let voice = self
            .voices
            .get_mut(&note_id)
            .ok_or(VoiceSpecError::UnknownNoteId { note_id })?;
        voice.lifecycle = VoiceLifecycle::Releasing;
        Ok(())
    }

    pub fn finish_note(&mut self, note_id: u32) -> Result<(), VoiceSpecError> {
        let removed = self
            .remove_voice_record(note_id)
            .ok_or(VoiceSpecError::UnknownNoteId { note_id })?;
        self.free_slots.insert(removed.slot_id);
        Ok(())
    }

    pub fn snapshot_summary(&self) -> VoicePoolSummary {
        VoicePoolSummary {
            plugin_voice_count: self.voice_info.voice_count,
            plugin_voice_capacity: self.voice_info.voice_capacity,
            effective_limit: self.effective_limit(),
            active_voices: self.voices.len(),
            releasing_voices: self.releasing_count(),
            stolen_total: self.stolen_total,
            rejected_total: self.rejected_total,
            audit_count: self.audit_log.len(),
        }
    }

    fn allocate_slot(&mut self) -> u32 {
        if let Some(slot) = self.free_slots.pop_first() {
            slot
        } else {
            let slot = self.next_slot_id;
            self.next_slot_id = self.next_slot_id.saturating_add(1);
            slot
        }
    }

    fn insert_voice_record(&mut self, voice: ActiveVoice) {
        self.key_index
            .entry(voice.voice_key)
            .or_default()
            .insert(voice.note_id);
        self.voices.insert(voice.note_id, voice);
    }

    fn remove_voice_record(&mut self, note_id: u32) -> Option<ActiveVoice> {
        let removed = self.voices.remove(&note_id)?;
        if let Some(set) = self.key_index.get_mut(&removed.voice_key) {
            set.remove(&note_id);
            if set.is_empty() {
                self.key_index.remove(&removed.voice_key);
            }
        }
        Some(removed)
    }

    fn steal_and_allocate(
        &mut self,
        victim_id: u32,
        req: VoiceRequest,
        reason: PreemptReason,
    ) -> AllocationOutcome {
        let stolen_slot_id = match self.remove_voice_record(victim_id) {
            Some(v) => v.slot_id,
            None => {
                return AllocationOutcome::Rejected {
                    reason: RejectReason::GlobalCapRejectPolicy,
                };
            }
        };
        let entry = PreemptAuditEntry {
            sample_pos: req.start_sample,
            incoming_note_id: req.note_id,
            stolen_note_id: victim_id,
            stolen_slot_id,
            reason,
        };
        self.record_audit(entry);
        let voice = ActiveVoice {
            slot_id: stolen_slot_id,
            note_id: req.note_id,
            voice_key: req.voice_key,
            velocity: req.velocity,
            start_sample: req.start_sample,
            priority: req.priority,
            lifecycle: VoiceLifecycle::Active,
        };
        self.insert_voice_record(voice);
        AllocationOutcome::AllocatedBySteal {
            slot_id: stolen_slot_id,
            stolen_note_id: victim_id,
            stolen_slot_id,
            reason,
        }
    }

    fn record_audit(&mut self, entry: PreemptAuditEntry) {
        self.stolen_total += 1;
        if self.config.max_audit_entries == 0 {
            return;
        }
        if self.audit_log.len() >= self.config.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(entry);
    }

    fn pick_same_key_oldest(&self, key: VoiceKey) -> Option<u32> {
        let ids = self.key_index.get(&key)?;
        ids.iter()
            .filter_map(|id| self.voices.get(id))
            .min_by_key(|v| (v.start_sample, v.note_id))
            .map(|v| v.note_id)
    }

    fn pick_global_victim(&self, policy: VoiceStealPolicy) -> Option<u32> {
        match policy {
            VoiceStealPolicy::OldestFirst => self
                .voices
                .values()
                .min_by_key(|v| (v.start_sample, v.note_id))
                .map(|v| v.note_id),
            VoiceStealPolicy::LowestVelocity => self
                .voices
                .values()
                .min_by(|a, b| {
                    a.velocity
                        .total_cmp(&b.velocity)
                        .then_with(|| a.start_sample.cmp(&b.start_sample))
                        .then_with(|| a.note_id.cmp(&b.note_id))
                })
                .map(|v| v.note_id),
            VoiceStealPolicy::LowestPriority => self
                .voices
                .values()
                .min_by_key(|v| (v.priority, v.start_sample, v.note_id))
                .map(|v| v.note_id),
            VoiceStealPolicy::PreferReleasing => self
                .voices
                .values()
                .min_by_key(|v| {
                    let tier = if v.lifecycle == VoiceLifecycle::Releasing {
                        0u8
                    } else {
                        1u8
                    };
                    (tier, v.start_sample, v.note_id)
                })
                .map(|v| v.note_id),
            VoiceStealPolicy::RejectNew => None,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct ClapVoiceInfoRegistry {
    plugins: BTreeMap<String, VoicePool>,
}

impl ClapVoiceInfoRegistry {
    pub fn new() -> Self {
        Self {
            plugins: BTreeMap::new(),
        }
    }

    pub fn register_plugin(
        &mut self,
        plugin_id: String,
        voice_info: ClapVoiceInfo,
        config: PolyLimitConfig,
    ) -> Result<(), VoiceSpecError> {
        if plugin_id.trim().is_empty() {
            return Err(VoiceSpecError::EmptyPluginId);
        }
        if self.plugins.contains_key(&plugin_id) {
            return Err(VoiceSpecError::DuplicatePluginId { plugin_id });
        }
        let pool = VoicePool::new(voice_info, config)?;
        self.plugins.insert(plugin_id, pool);
        Ok(())
    }

    pub fn get_plugin(&self, plugin_id: &str) -> Result<&VoicePool, VoiceSpecError> {
        self.plugins
            .get(plugin_id)
            .ok_or_else(|| VoiceSpecError::PluginNotFound {
                plugin_id: plugin_id.to_owned(),
            })
    }

    pub fn get_plugin_mut(&mut self, plugin_id: &str) -> Result<&mut VoicePool, VoiceSpecError> {
        self.plugins
            .get_mut(plugin_id)
            .ok_or_else(|| VoiceSpecError::PluginNotFound {
                plugin_id: plugin_id.to_owned(),
            })
    }

    pub fn remove_plugin(&mut self, plugin_id: &str) -> Result<VoicePool, VoiceSpecError> {
        self.plugins
            .remove(plugin_id)
            .ok_or_else(|| VoiceSpecError::PluginNotFound {
                plugin_id: plugin_id.to_owned(),
            })
    }

    pub fn plugin_count(&self) -> usize {
        self.plugins.len()
    }

    pub fn total_active_voices(&self) -> usize {
        self.plugins.values().map(VoicePool::active_count).sum()
    }

    pub fn format_summary_zh(&self) -> String {
        let mut lines = Vec::new();
        for (plugin_id, pool) in &self.plugins {
            let s = pool.snapshot_summary();
            lines.push(format!(
                "插件={plugin_id} 有效上限={} 活动声部={} 释放中={} 抢占累计={} 拒绝累计={}",
                s.effective_limit,
                s.active_voices,
                s.releasing_voices,
                s.stolen_total,
                s.rejected_total
            ));
        }
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests;
