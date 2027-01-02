use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIDI_DATA_MAX: u8 = 127;
const MIDI_CHANNEL_MAX: u8 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PatchAddress {
    bank_msb: u8,
    bank_lsb: u8,
    program: u8,
}

impl PatchAddress {
    pub fn new(bank_msb: u8, bank_lsb: u8, program: u8) -> Result<Self, PatchPreloadError> {
        if bank_msb > MIDI_DATA_MAX {
            return Err(PatchPreloadError::InvalidBankMsb { value: bank_msb });
        }
        if bank_lsb > MIDI_DATA_MAX {
            return Err(PatchPreloadError::InvalidBankLsb { value: bank_lsb });
        }
        if program > MIDI_DATA_MAX {
            return Err(PatchPreloadError::InvalidProgram { value: program });
        }
        Ok(Self {
            bank_msb,
            bank_lsb,
            program,
        })
    }

    pub fn bank_msb(self) -> u8 {
        self.bank_msb
    }

    pub fn bank_lsb(self) -> u8 {
        self.bank_lsb
    }

    pub fn program(self) -> u8 {
        self.program
    }

    pub fn combined_bank(self) -> u16 {
        (u16::from(self.bank_msb) << 7) | u16::from(self.bank_lsb)
    }

    pub fn linear_index(self) -> u32 {
        (u32::from(self.combined_bank()) << 7) | u32::from(self.program)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BankSelectLatch {
    pending_msb: u8,
    pending_lsb: u8,
}

impl Default for BankSelectLatch {
    fn default() -> Self {
        Self {
            pending_msb: 0,
            pending_lsb: 0,
        }
    }
}

impl BankSelectLatch {
    pub fn set_msb(&mut self, value: u8) -> Result<(), PatchPreloadError> {
        if value > MIDI_DATA_MAX {
            return Err(PatchPreloadError::InvalidBankMsb { value });
        }
        self.pending_msb = value;
        Ok(())
    }

    pub fn set_lsb(&mut self, value: u8) -> Result<(), PatchPreloadError> {
        if value > MIDI_DATA_MAX {
            return Err(PatchPreloadError::InvalidBankLsb { value });
        }
        self.pending_lsb = value;
        Ok(())
    }

    pub fn pending_msb(self) -> u8 {
        self.pending_msb
    }

    pub fn pending_lsb(self) -> u8 {
        self.pending_lsb
    }

    pub fn commit_program(&self, program: u8) -> Result<PatchAddress, PatchPreloadError> {
        PatchAddress::new(self.pending_msb, self.pending_lsb, program)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreloadPriority {
    Immediate,
    NextCue,
    Lookahead,
    Background,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResidentState {
    Unloaded,
    Queued,
    Loading,
    Resident,
    Pinned,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchDescriptor {
    address: PatchAddress,
    name: String,
    memory_bytes: u64,
    max_voices: u16,
    idle_timeout_ms: u64,
    hard_max_tail_ms: u64,
    default_priority: PreloadPriority,
}

impl PatchDescriptor {
    pub fn new(
        address: PatchAddress,
        name: String,
        memory_bytes: u64,
        max_voices: u16,
        idle_timeout_ms: u64,
        hard_max_tail_ms: u64,
        default_priority: PreloadPriority,
    ) -> Result<Self, PatchPreloadError> {
        if name.trim().is_empty() {
            return Err(PatchPreloadError::EmptyPatchName);
        }
        if memory_bytes == 0 {
            return Err(PatchPreloadError::InvalidMemorySize {
                address,
                bytes: memory_bytes,
            });
        }
        if max_voices == 0 {
            return Err(PatchPreloadError::InvalidMaxVoices {
                address,
                voices: max_voices,
            });
        }
        if idle_timeout_ms == 0 || hard_max_tail_ms < idle_timeout_ms {
            return Err(PatchPreloadError::InvalidTailTimeout {
                idle_timeout_ms,
                hard_max_tail_ms,
            });
        }
        Ok(Self {
            address,
            name,
            memory_bytes,
            max_voices,
            idle_timeout_ms,
            hard_max_tail_ms,
            default_priority,
        })
    }

    pub fn address(&self) -> PatchAddress {
        self.address
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn memory_bytes(&self) -> u64 {
        self.memory_bytes
    }

    pub fn max_voices(&self) -> u16 {
        self.max_voices
    }

    pub fn idle_timeout_ms(&self) -> u64 {
        self.idle_timeout_ms
    }

    pub fn hard_max_tail_ms(&self) -> u64 {
        self.hard_max_tail_ms
    }

    pub fn default_priority(&self) -> PreloadPriority {
        self.default_priority
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreloadBudgetConfig {
    max_memory_bytes: u64,
    max_resident_patches: usize,
    max_concurrent_loads: usize,
    max_retained_tails: usize,
}

impl PreloadBudgetConfig {
    pub fn new(
        max_memory_bytes: u64,
        max_resident_patches: usize,
        max_concurrent_loads: usize,
        max_retained_tails: usize,
    ) -> Result<Self, PatchPreloadError> {
        if max_memory_bytes == 0
            || max_resident_patches == 0
            || max_concurrent_loads == 0
            || max_retained_tails == 0
        {
            return Err(PatchPreloadError::InvalidBudgetConfig);
        }
        Ok(Self {
            max_memory_bytes,
            max_resident_patches,
            max_concurrent_loads,
            max_retained_tails,
        })
    }

    pub fn max_memory_bytes(self) -> u64 {
        self.max_memory_bytes
    }

    pub fn max_resident_patches(self) -> usize {
        self.max_resident_patches
    }

    pub fn max_concurrent_loads(self) -> usize {
        self.max_concurrent_loads
    }

    pub fn max_retained_tails(self) -> usize {
        self.max_retained_tails
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct QueueKey {
    priority: PreloadPriority,
    seq: u64,
    address: PatchAddress,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SlotRecord {
    state: ResidentState,
    memory_bytes: u64,
    pin_count: usize,
    last_touch_seq: u64,
    priority: PreloadPriority,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailState {
    Sustaining,
    Releasing,
    Reclaimed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailRetainEntry {
    tail_id: u64,
    channel: u8,
    address: PatchAddress,
    retained_notes: BTreeSet<u8>,
    pedal_held: bool,
    started_at_ms: u64,
    last_activity_ms: u64,
    idle_timeout_ms: u64,
    hard_max_tail_ms: u64,
    state: TailState,
}

impl TailRetainEntry {
    pub fn tail_id(&self) -> u64 {
        self.tail_id
    }

    pub fn channel(&self) -> u8 {
        self.channel
    }

    pub fn address(&self) -> PatchAddress {
        self.address
    }

    pub fn retained_notes(&self) -> &BTreeSet<u8> {
        &self.retained_notes
    }

    pub fn pedal_held(&self) -> bool {
        self.pedal_held
    }

    pub fn started_at_ms(&self) -> u64 {
        self.started_at_ms
    }

    pub fn last_activity_ms(&self) -> u64 {
        self.last_activity_ms
    }

    pub fn idle_timeout_ms(&self) -> u64 {
        self.idle_timeout_ms
    }

    pub fn hard_max_tail_ms(&self) -> u64 {
        self.hard_max_tail_ms
    }

    pub fn state(&self) -> TailState {
        self.state
    }

    pub fn is_idle(&self) -> bool {
        self.retained_notes.is_empty() && !self.pedal_held
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelLiveState {
    latch: BankSelectLatch,
    active_patch: Option<PatchAddress>,
    active_notes: BTreeSet<u8>,
    sustained_notes: BTreeSet<u8>,
    sustain_pedal_down: bool,
}

impl Default for ChannelLiveState {
    fn default() -> Self {
        Self {
            latch: BankSelectLatch::default(),
            active_patch: None,
            active_notes: BTreeSet::new(),
            sustained_notes: BTreeSet::new(),
            sustain_pedal_down: false,
        }
    }
}

impl ChannelLiveState {
    pub fn latch(&self) -> BankSelectLatch {
        self.latch
    }

    pub fn active_patch(&self) -> Option<PatchAddress> {
        self.active_patch
    }

    pub fn active_notes(&self) -> &BTreeSet<u8> {
        &self.active_notes
    }

    pub fn sustained_notes(&self) -> &BTreeSet<u8> {
        &self.sustained_notes
    }

    pub fn sustain_pedal_down(&self) -> bool {
        self.sustain_pedal_down
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchPreloadError {
    InvalidBankMsb {
        value: u8,
    },
    InvalidBankLsb {
        value: u8,
    },
    InvalidProgram {
        value: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidNote {
        note: u8,
    },
    EmptyPatchName,
    InvalidMemorySize {
        address: PatchAddress,
        bytes: u64,
    },
    InvalidMaxVoices {
        address: PatchAddress,
        voices: u16,
    },
    InvalidTailTimeout {
        idle_timeout_ms: u64,
        hard_max_tail_ms: u64,
    },
    InvalidBudgetConfig,
    DuplicatePatchAddress {
        address: PatchAddress,
    },
    PatchNotFound {
        address: PatchAddress,
    },
    PatchExceedsBudget {
        address: PatchAddress,
        required_bytes: u64,
        budget_bytes: u64,
    },
    InsufficientEvictableMemory {
        address: PatchAddress,
        required_bytes: u64,
        available_bytes: u64,
    },
    PatchNotLoading {
        address: PatchAddress,
    },
    PatchNotResident {
        address: PatchAddress,
    },
    NoActivePatch {
        channel: u8,
    },
    TailNotFound {
        tail_id: u64,
    },
    TailLimitReached {
        max_tails: usize,
    },
    ClockRegression {
        current_ms: u64,
        provided_ms: u64,
    },
}

impl fmt::Display for PatchPreloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBankMsb { value } => {
                write!(f, "无效的 Bank MSB 数值：{value}（允许范围 0..=127）")
            }
            Self::InvalidBankLsb { value } => {
                write!(f, "无效的 Bank LSB 数值：{value}（允许范围 0..=127）")
            }
            Self::InvalidProgram { value } => {
                write!(f, "无效的 Program Change 数值：{value}（允许范围 0..=127）")
            }
            Self::InvalidChannel { channel } => {
                write!(f, "无效的 MIDI 通道号：{channel}（允许范围 0..=15）")
            }
            Self::InvalidNote { note } => {
                write!(f, "无效的 MIDI 音符编号：{note}（允许范围 0..=127）")
            }
            Self::EmptyPatchName => write!(f, "音色名称不能为空"),
            Self::InvalidMemorySize { address, bytes } => {
                write!(
                    f,
                    "音色（MSB={}, LSB={}, PC={}）的内存占用必须大于 0 字节，当前为 {bytes}",
                    address.bank_msb, address.bank_lsb, address.program
                )
            }
            Self::InvalidMaxVoices { address, voices } => {
                write!(
                    f,
                    "音色（MSB={}, LSB={}, PC={}）的最大复音数必须大于 0，当前为 {voices}",
                    address.bank_msb, address.bank_lsb, address.program
                )
            }
            Self::InvalidTailTimeout {
                idle_timeout_ms,
                hard_max_tail_ms,
            } => {
                write!(
                    f,
                    "尾音超时配置无效：空闲超时 {idle_timeout_ms} 毫秒，强制上限 {hard_max_tail_ms} 毫秒"
                )
            }
            Self::InvalidBudgetConfig => write!(f, "预加载预算配置中的所有上限值均必须大于 0"),
            Self::DuplicatePatchAddress { address } => {
                write!(
                    f,
                    "音色地址重复注册：MSB={}, LSB={}, PC={}",
                    address.bank_msb, address.bank_lsb, address.program
                )
            }
            Self::PatchNotFound { address } => {
                write!(
                    f,
                    "未找到音色地址：MSB={}, LSB={}, PC={}",
                    address.bank_msb, address.bank_lsb, address.program
                )
            }
            Self::PatchExceedsBudget {
                address,
                required_bytes,
                budget_bytes,
            } => {
                write!(
                    f,
                    "音色（MSB={}, LSB={}, PC={}）需要 {required_bytes} 字节，超出总内存预算 {budget_bytes} 字节",
                    address.bank_msb, address.bank_lsb, address.program
                )
            }
            Self::InsufficientEvictableMemory {
                address,
                required_bytes,
                available_bytes,
            } => {
                write!(
                    f,
                    "可回收内存不足，无法预加载音色（MSB={}, LSB={}, PC={}）：需要 {required_bytes} 字节，可用 {available_bytes} 字节",
                    address.bank_msb, address.bank_lsb, address.program
                )
            }
            Self::PatchNotLoading { address } => {
                write!(
                    f,
                    "音色（MSB={}, LSB={}, PC={}）当前不处于加载中状态",
                    address.bank_msb, address.bank_lsb, address.program
                )
            }
            Self::PatchNotResident { address } => {
                write!(
                    f,
                    "音色（MSB={}, LSB={}, PC={}）尚未完成常驻预加载",
                    address.bank_msb, address.bank_lsb, address.program
                )
            }
            Self::NoActivePatch { channel } => {
                write!(f, "MIDI 通道 {channel} 当前没有激活的音色")
            }
            Self::TailNotFound { tail_id } => {
                write!(f, "未找到延留尾音记录：{tail_id}")
            }
            Self::TailLimitReached { max_tails } => {
                write!(f, "延留尾音数量已达上限 {max_tails}，且无空闲尾音可回收")
            }
            Self::ClockRegression {
                current_ms,
                provided_ms,
            } => {
                write!(
                    f,
                    "时钟不允许回退：当前 {current_ms} 毫秒，传入 {provided_ms} 毫秒"
                )
            }
        }
    }
}

impl std::error::Error for PatchPreloadError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchOutcome {
    pub channel: u8,
    pub previous_patch: Option<PatchAddress>,
    pub new_patch: PatchAddress,
    pub retained_tail_id: Option<u64>,
    pub reclaimed_tail_ids: Vec<u64>,
}

#[derive(Debug, Clone)]
pub struct LivePatchBankSpec {
    budget: PreloadBudgetConfig,
    catalog: BTreeMap<PatchAddress, PatchDescriptor>,
    slots: BTreeMap<PatchAddress, SlotRecord>,
    queue: BTreeSet<QueueKey>,
    channels: BTreeMap<u8, ChannelLiveState>,
    tails: BTreeMap<u64, TailRetainEntry>,
    used_memory_bytes: u64,
    next_seq: u64,
    next_tail_id: u64,
    current_ms: u64,
}

impl LivePatchBankSpec {
    pub fn new(budget: PreloadBudgetConfig) -> Self {
        Self {
            budget,
            catalog: BTreeMap::new(),
            slots: BTreeMap::new(),
            queue: BTreeSet::new(),
            channels: BTreeMap::new(),
            tails: BTreeMap::new(),
            used_memory_bytes: 0,
            next_seq: 1,
            next_tail_id: 1,
            current_ms: 0,
        }
    }

    pub fn budget(&self) -> PreloadBudgetConfig {
        self.budget
    }

    pub fn used_memory_bytes(&self) -> u64 {
        self.used_memory_bytes
    }

    pub fn current_ms(&self) -> u64 {
        self.current_ms
    }

    pub fn queued_len(&self) -> usize {
        self.queue.len()
    }

    pub fn active_tail_count(&self) -> usize {
        self.tails.len()
    }

    pub fn resident_count(&self) -> usize {
        self.slots
            .values()
            .filter(|slot| matches!(slot.state, ResidentState::Resident | ResidentState::Pinned))
            .count()
    }

    pub fn loading_count(&self) -> usize {
        self.slots
            .values()
            .filter(|slot| slot.state == ResidentState::Loading)
            .count()
    }

    pub fn register_patch(&mut self, descriptor: PatchDescriptor) -> Result<(), PatchPreloadError> {
        let address = descriptor.address();
        if self.catalog.contains_key(&address) {
            return Err(PatchPreloadError::DuplicatePatchAddress { address });
        }
        if descriptor.memory_bytes() > self.budget.max_memory_bytes() {
            return Err(PatchPreloadError::PatchExceedsBudget {
                address,
                required_bytes: descriptor.memory_bytes(),
                budget_bytes: self.budget.max_memory_bytes(),
            });
        }
        self.catalog.insert(address, descriptor);
        Ok(())
    }

    pub fn lookup_patch(&self, address: PatchAddress) -> Option<&PatchDescriptor> {
        self.catalog.get(&address)
    }

    pub fn resident_state(&self, address: PatchAddress) -> ResidentState {
        self.slots
            .get(&address)
            .map_or(ResidentState::Unloaded, |slot| slot.state)
    }

    pub fn enqueue_preload(
        &mut self,
        address: PatchAddress,
        priority: PreloadPriority,
    ) -> Result<bool, PatchPreloadError> {
        let descriptor = self
            .catalog
            .get(&address)
            .ok_or(PatchPreloadError::PatchNotFound { address })?;
        let memory_bytes = descriptor.memory_bytes();

        if let Some(slot) = self.slots.get_mut(&address) {
            match slot.state {
                ResidentState::Resident | ResidentState::Pinned | ResidentState::Loading => {
                    return Ok(false);
                }
                ResidentState::Queued => {
                    if priority < slot.priority {
                        self.queue.retain(|key| key.address != address);
                        let seq = self.next_seq;
                        self.next_seq = self.next_seq.saturating_add(1);
                        slot.priority = priority;
                        slot.last_touch_seq = seq;
                        self.queue.insert(QueueKey {
                            priority,
                            seq,
                            address,
                        });
                    }
                    return Ok(false);
                }
                ResidentState::Unloaded | ResidentState::Failed => {}
            }
        }

        let seq = self.alloc_seq();
        self.slots.insert(
            address,
            SlotRecord {
                state: ResidentState::Queued,
                memory_bytes,
                pin_count: 0,
                last_touch_seq: seq,
                priority,
            },
        );
        self.queue.insert(QueueKey {
            priority,
            seq,
            address,
        });
        Ok(true)
    }

    pub fn cancel_preload(&mut self, address: PatchAddress) -> bool {
        let before = self.queue.len();
        self.queue.retain(|key| key.address != address);
        if before == self.queue.len() {
            return false;
        }
        if let Some(slot) = self.slots.get_mut(&address) {
            if slot.state == ResidentState::Queued {
                slot.state = ResidentState::Unloaded;
            }
        }
        true
    }

    pub fn begin_next_load(&mut self) -> Result<Option<PatchAddress>, PatchPreloadError> {
        if self.loading_count() >= self.budget.max_concurrent_loads() {
            return Ok(None);
        }
        let next_key = match self.queue.first().copied() {
            Some(key) => key,
            None => return Ok(None),
        };

        let required = match self.catalog.get(&next_key.address) {
            Some(descriptor) => descriptor.memory_bytes(),
            None => {
                self.queue.remove(&next_key);
                return Err(PatchPreloadError::PatchNotFound {
                    address: next_key.address,
                });
            }
        };

        self.ensure_budget_for(next_key.address, required)?;
        self.queue.remove(&next_key);
        let seq = self.alloc_seq();
        if let Some(slot) = self.slots.get_mut(&next_key.address) {
            slot.state = ResidentState::Loading;
            slot.last_touch_seq = seq;
            self.used_memory_bytes += required;
        }
        Ok(Some(next_key.address))
    }

    pub fn complete_load(&mut self, address: PatchAddress) -> Result<(), PatchPreloadError> {
        let seq = self.alloc_seq();
        let slot = self
            .slots
            .get_mut(&address)
            .ok_or(PatchPreloadError::PatchNotLoading { address })?;
        if slot.state != ResidentState::Loading {
            return Err(PatchPreloadError::PatchNotLoading { address });
        }
        slot.state = if slot.pin_count > 0 {
            ResidentState::Pinned
        } else {
            ResidentState::Resident
        };
        slot.last_touch_seq = seq;
        Ok(())
    }

    pub fn fail_load(&mut self, address: PatchAddress) -> Result<(), PatchPreloadError> {
        let slot = self
            .slots
            .get_mut(&address)
            .ok_or(PatchPreloadError::PatchNotLoading { address })?;
        if slot.state != ResidentState::Loading {
            return Err(PatchPreloadError::PatchNotLoading { address });
        }
        self.used_memory_bytes = self.used_memory_bytes.saturating_sub(slot.memory_bytes);
        slot.state = ResidentState::Failed;
        Ok(())
    }

    pub fn preload_immediately(&mut self, address: PatchAddress) -> Result<(), PatchPreloadError> {
        let state = self.resident_state(address);
        if matches!(state, ResidentState::Resident | ResidentState::Pinned) {
            let seq = self.alloc_seq();
            if let Some(slot) = self.slots.get_mut(&address) {
                slot.last_touch_seq = seq;
            }
            return Ok(());
        }
        let descriptor = self
            .catalog
            .get(&address)
            .ok_or(PatchPreloadError::PatchNotFound { address })?;
        let required = descriptor.memory_bytes();
        self.queue.retain(|key| key.address != address);
        if state != ResidentState::Loading {
            self.ensure_budget_for(address, required)?;
            self.used_memory_bytes += required;
        }
        let seq = self.alloc_seq();
        let slot = self.slots.entry(address).or_insert(SlotRecord {
            state: ResidentState::Resident,
            memory_bytes: required,
            pin_count: 0,
            last_touch_seq: seq,
            priority: PreloadPriority::Immediate,
        });
        slot.state = if slot.pin_count > 0 {
            ResidentState::Pinned
        } else {
            ResidentState::Resident
        };
        slot.last_touch_seq = seq;
        slot.priority = PreloadPriority::Immediate;
        Ok(())
    }

    pub fn set_bank_msb(&mut self, channel: u8, value: u8) -> Result<(), PatchPreloadError> {
        validate_channel(channel)?;
        self.channels
            .entry(channel)
            .or_default()
            .latch
            .set_msb(value)
    }

    pub fn set_bank_lsb(&mut self, channel: u8, value: u8) -> Result<(), PatchPreloadError> {
        validate_channel(channel)?;
        self.channels
            .entry(channel)
            .or_default()
            .latch
            .set_lsb(value)
    }

    pub fn channel_state(&self, channel: u8) -> Option<&ChannelLiveState> {
        self.channels.get(&channel)
    }

    pub fn tail_entry(&self, tail_id: u64) -> Option<&TailRetainEntry> {
        self.tails.get(&tail_id)
    }

    pub fn all_tails(&self) -> impl Iterator<Item = &TailRetainEntry> {
        self.tails.values()
    }

    pub fn note_on(&mut self, channel: u8, note: u8) -> Result<(), PatchPreloadError> {
        validate_channel(channel)?;
        validate_note(note)?;
        let ch = self.channels.entry(channel).or_default();
        if ch.active_patch.is_none() {
            return Err(PatchPreloadError::NoActivePatch { channel });
        }
        ch.sustained_notes.remove(&note);
        ch.active_notes.insert(note);
        Ok(())
    }

    pub fn note_off(&mut self, channel: u8, note: u8) -> Result<(), PatchPreloadError> {
        validate_channel(channel)?;
        validate_note(note)?;
        let ch = self.channels.entry(channel).or_default();
        if ch.active_notes.remove(&note) && ch.sustain_pedal_down {
            ch.sustained_notes.insert(note);
        }
        Ok(())
    }

    pub fn set_sustain_pedal(&mut self, channel: u8, down: bool) -> Result<(), PatchPreloadError> {
        validate_channel(channel)?;
        let ch = self.channels.entry(channel).or_default();
        ch.sustain_pedal_down = down;
        if !down {
            ch.sustained_notes.clear();
        }
        Ok(())
    }

    pub fn program_change(
        &mut self,
        channel: u8,
        program: u8,
    ) -> Result<SwitchOutcome, PatchPreloadError> {
        validate_channel(channel)?;
        let address = self
            .channels
            .entry(channel)
            .or_default()
            .latch
            .commit_program(program)?;
        self.switch_channel_patch(channel, address)
    }

    pub fn switch_channel_patch(
        &mut self,
        channel: u8,
        new_patch: PatchAddress,
    ) -> Result<SwitchOutcome, PatchPreloadError> {
        validate_channel(channel)?;
        if !self.catalog.contains_key(&new_patch) {
            return Err(PatchPreloadError::PatchNotFound { address: new_patch });
        }
        let state = self.resident_state(new_patch);
        if !matches!(state, ResidentState::Resident | ResidentState::Pinned) {
            return Err(PatchPreloadError::PatchNotResident { address: new_patch });
        }

        let mut reclaimed_tail_ids = Vec::new();
        let (previous_patch, retained_notes, pedal_held) = {
            let ch = self.channels.entry(channel).or_default();
            let mut notes = ch.active_notes.clone();
            notes.extend(ch.sustained_notes.iter().copied());
            let pedal = ch.sustain_pedal_down && !ch.sustained_notes.is_empty();
            (ch.active_patch, notes, pedal)
        };

        let mut retained_tail_id = None;
        if let Some(prev) = previous_patch {
            if prev != new_patch {
                if !retained_notes.is_empty() || pedal_held {
                    if self.tails.len() >= self.budget.max_retained_tails() {
                        if let Some(evicted_id) = self.reclaim_oldest_idle_tail() {
                            reclaimed_tail_ids.push(evicted_id);
                        } else {
                            return Err(PatchPreloadError::TailLimitReached {
                                max_tails: self.budget.max_retained_tails(),
                            });
                        }
                    }

                    let (idle_timeout_ms, hard_max_tail_ms) = match self.catalog.get(&prev) {
                        Some(descriptor) => {
                            (descriptor.idle_timeout_ms(), descriptor.hard_max_tail_ms())
                        }
                        None => return Err(PatchPreloadError::PatchNotFound { address: prev }),
                    };
                    let tail_id = self.alloc_tail_id();
                    self.increment_pin(prev);
                    self.tails.insert(
                        tail_id,
                        TailRetainEntry {
                            tail_id,
                            channel,
                            address: prev,
                            retained_notes,
                            pedal_held,
                            started_at_ms: self.current_ms,
                            last_activity_ms: self.current_ms,
                            idle_timeout_ms,
                            hard_max_tail_ms,
                            state: TailState::Sustaining,
                        },
                    );
                    retained_tail_id = Some(tail_id);
                }

                self.decrement_pin(prev);
                self.increment_pin(new_patch);
                let ch = self.channels.entry(channel).or_default();
                ch.active_patch = Some(new_patch);
                ch.active_notes.clear();
                ch.sustained_notes.clear();
                ch.sustain_pedal_down = false;
            }
        } else {
            self.increment_pin(new_patch);
            let ch = self.channels.entry(channel).or_default();
            ch.active_patch = Some(new_patch);
        }

        let seq = self.alloc_seq();
        if let Some(slot) = self.slots.get_mut(&new_patch) {
            slot.last_touch_seq = seq;
        }

        Ok(SwitchOutcome {
            channel,
            previous_patch,
            new_patch,
            retained_tail_id,
            reclaimed_tail_ids,
        })
    }

    pub fn tail_note_off(&mut self, tail_id: u64, note: u8) -> Result<(), PatchPreloadError> {
        validate_note(note)?;
        let now_ms = self.current_ms;
        let tail = self
            .tails
            .get_mut(&tail_id)
            .ok_or(PatchPreloadError::TailNotFound { tail_id })?;
        if tail.retained_notes.remove(&note) {
            tail.last_activity_ms = now_ms;
        }
        if tail.is_idle() {
            tail.state = TailState::Releasing;
        }
        Ok(())
    }

    pub fn release_tail_pedal(&mut self, tail_id: u64) -> Result<(), PatchPreloadError> {
        let now_ms = self.current_ms;
        let tail = self
            .tails
            .get_mut(&tail_id)
            .ok_or(PatchPreloadError::TailNotFound { tail_id })?;
        tail.pedal_held = false;
        tail.retained_notes.clear();
        tail.last_activity_ms = now_ms;
        tail.state = TailState::Releasing;
        Ok(())
    }

    pub fn advance_clock(&mut self, now_ms: u64) -> Result<Vec<u64>, PatchPreloadError> {
        if now_ms < self.current_ms {
            return Err(PatchPreloadError::ClockRegression {
                current_ms: self.current_ms,
                provided_ms: now_ms,
            });
        }
        self.current_ms = now_ms;

        let mut to_reclaim = Vec::new();
        for (&tail_id, tail) in &self.tails {
            let idle_expired = tail.is_idle()
                && now_ms.saturating_sub(tail.last_activity_ms) >= tail.idle_timeout_ms;
            let hard_expired = now_ms.saturating_sub(tail.started_at_ms) >= tail.hard_max_tail_ms;
            if idle_expired || hard_expired {
                to_reclaim.push(tail_id);
            }
        }

        for &tail_id in &to_reclaim {
            if let Some(mut entry) = self.tails.remove(&tail_id) {
                entry.state = TailState::Reclaimed;
                self.decrement_pin(entry.address);
            }
        }

        Ok(to_reclaim)
    }

    fn ensure_budget_for(
        &mut self,
        incoming: PatchAddress,
        required_bytes: u64,
    ) -> Result<(), PatchPreloadError> {
        while self.used_memory_bytes + required_bytes > self.budget.max_memory_bytes()
            || self.occupied_slots_count() >= self.budget.max_resident_patches()
        {
            if let Some(victim) = self.pick_eviction_candidate(incoming) {
                if let Some(slot) = self.slots.get_mut(&victim) {
                    self.used_memory_bytes =
                        self.used_memory_bytes.saturating_sub(slot.memory_bytes);
                    slot.state = ResidentState::Unloaded;
                }
            } else {
                let available = self
                    .budget
                    .max_memory_bytes()
                    .saturating_sub(self.used_memory_bytes);
                return Err(PatchPreloadError::InsufficientEvictableMemory {
                    address: incoming,
                    required_bytes,
                    available_bytes: available,
                });
            }
        }
        Ok(())
    }

    fn occupied_slots_count(&self) -> usize {
        self.slots
            .values()
            .filter(|slot| {
                matches!(
                    slot.state,
                    ResidentState::Loading | ResidentState::Resident | ResidentState::Pinned
                )
            })
            .count()
    }

    fn pick_eviction_candidate(&self, incoming: PatchAddress) -> Option<PatchAddress> {
        self.slots
            .iter()
            .filter(|&(addr, slot)| {
                *addr != incoming && slot.state == ResidentState::Resident && slot.pin_count == 0
            })
            .min_by_key(|&(&addr, slot)| (slot.last_touch_seq, addr))
            .map(|(&addr, _)| addr)
    }

    fn reclaim_oldest_idle_tail(&mut self) -> Option<u64> {
        let victim_id = self
            .tails
            .iter()
            .filter(|&(_, tail)| tail.is_idle())
            .min_by_key(|&(&id, tail)| (tail.last_activity_ms, id))
            .map(|(&id, _)| id)?;
        if let Some(entry) = self.tails.remove(&victim_id) {
            self.decrement_pin(entry.address);
        }
        Some(victim_id)
    }

    fn increment_pin(&mut self, address: PatchAddress) {
        if let Some(slot) = self.slots.get_mut(&address) {
            slot.pin_count = slot.pin_count.saturating_add(1);
            if slot.state == ResidentState::Resident {
                slot.state = ResidentState::Pinned;
            }
        }
    }

    fn decrement_pin(&mut self, address: PatchAddress) {
        if let Some(slot) = self.slots.get_mut(&address) {
            slot.pin_count = slot.pin_count.saturating_sub(1);
            if slot.pin_count == 0 && slot.state == ResidentState::Pinned {
                slot.state = ResidentState::Resident;
            }
        }
    }

    fn alloc_seq(&mut self) -> u64 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        seq
    }

    fn alloc_tail_id(&mut self) -> u64 {
        let id = self.next_tail_id;
        self.next_tail_id = self.next_tail_id.saturating_add(1);
        id
    }
}

fn validate_channel(channel: u8) -> Result<(), PatchPreloadError> {
    if channel > MIDI_CHANNEL_MAX {
        return Err(PatchPreloadError::InvalidChannel { channel });
    }
    Ok(())
}

fn validate_note(note: u8) -> Result<(), PatchPreloadError> {
    if note > MIDI_DATA_MAX {
        return Err(PatchPreloadError::InvalidNote { note });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
