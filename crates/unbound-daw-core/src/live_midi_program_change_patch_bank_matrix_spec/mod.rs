use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIDI_DATA_MAX: u8 = 127;
const MIDI_CHANNEL_MAX: u8 = 15;
const BANK_14BIT_MAX: u16 = 16_383;
const PACKED_21BIT_MAX: u32 = 0x001f_ffff;
const CC_BANK_SELECT_MSB: u8 = 0;
const CC_BANK_SELECT_LSB: u8 = 32;
const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

pub fn midi_data_max() -> u8 {
    MIDI_DATA_MAX
}

pub fn midi_channel_max() -> u8 {
    MIDI_CHANNEL_MAX
}

pub fn cc_bank_select_msb() -> u8 {
    CC_BANK_SELECT_MSB
}

pub fn cc_bank_select_lsb() -> u8 {
    CC_BANK_SELECT_LSB
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchBankError {
    MidiValueOutOfRange {
        field: String,
        value: u32,
        max: u32,
    },
    DisplayIndexOutOfRange {
        field: String,
        value: u8,
        min: u8,
        max: u8,
    },
    InvalidChannel {
        value: u8,
    },
    EmptyIdentifier {
        field: String,
    },
    DuplicateDevice {
        device_id: String,
    },
    UnknownDevice {
        device_id: String,
    },
    DuplicatePatchAddress {
        device_id: String,
        address: PatchAddress,
    },
    PatchNotFound {
        device_id: String,
        address: PatchAddress,
    },
    FallbackUnavailable {
        device_id: String,
    },
    DuplicateBinding {
        snapshot_id: String,
        device_id: String,
    },
    DuplicateSnapshot {
        snapshot_id: String,
    },
    NonMonotonicSetlistTime {
        previous_ms: u64,
        current_ms: u64,
    },
    ChannelConflict {
        midi_port: String,
        channel_one_based: u8,
        first_device_id: String,
        second_device_id: String,
    },
}

impl fmt::Display for PatchBankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MidiValueOutOfRange { field, value, max } => {
                write!(
                    f,
                    "字段「{}」数值 {} 超出合法范围（最大 {}）",
                    field, value, max
                )
            }
            Self::DisplayIndexOutOfRange {
                field,
                value,
                min,
                max,
            } => write!(
                f,
                "显示索引字段「{}」数值 {} 超出范围（{}..={}）",
                field, value, min, max
            ),
            Self::InvalidChannel { value } => {
                write!(f, "无效的 MIDI 通道编号：{}", value)
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "标识字段「{}」不能为空", field)
            }
            Self::DuplicateDevice { device_id } => {
                write!(f, "设备「{}」已存在于音色库目录中", device_id)
            }
            Self::UnknownDevice { device_id } => {
                write!(f, "未找到设备「{}」对应的音色库定义", device_id)
            }
            Self::DuplicatePatchAddress { device_id, address } => write!(
                f,
                "设备「{}」已注册相同音色地址（MSB={} LSB={} PC={}）",
                device_id, address.bank_msb, address.bank_lsb, address.program
            ),
            Self::PatchNotFound { device_id, address } => write!(
                f,
                "设备「{}」缺少音色槽位（MSB={} LSB={} PC={}）",
                device_id, address.bank_msb, address.bank_lsb, address.program
            ),
            Self::FallbackUnavailable { device_id } => {
                write!(f, "设备「{}」未配置可用的默认回退音色槽位", device_id)
            }
            Self::DuplicateBinding {
                snapshot_id,
                device_id,
            } => write!(
                f,
                "快照「{}」中存在重复的设备绑定「{}」",
                snapshot_id, device_id
            ),
            Self::DuplicateSnapshot { snapshot_id } => {
                write!(f, "曲目单中存在重复的快照标识「{}」", snapshot_id)
            }
            Self::NonMonotonicSetlistTime {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "曲目单计划开始时间非单调递增：上一首 {} 毫秒，当前 {} 毫秒",
                previous_ms, current_ms
            ),
            Self::ChannelConflict {
                midi_port,
                channel_one_based,
                first_device_id,
                second_device_id,
            } => write!(
                f,
                "MIDI 端口「{}」第 {} 通道存在冲突：设备「{}」与设备「{}」同时占用",
                midi_port, channel_one_based, first_device_id, second_device_id
            ),
        }
    }
}

impl std::error::Error for PatchBankError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DisplayIndexingMode {
    ZeroBased,
    OneBased,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PatchAddress {
    pub bank_msb: u8,
    pub bank_lsb: u8,
    pub program: u8,
}

impl PatchAddress {
    pub fn new(bank_msb: u8, bank_lsb: u8, program: u8) -> Result<Self, PatchBankError> {
        if bank_msb > MIDI_DATA_MAX {
            return Err(PatchBankError::MidiValueOutOfRange {
                field: String::from("Bank Select MSB"),
                value: u32::from(bank_msb),
                max: u32::from(MIDI_DATA_MAX),
            });
        }
        if bank_lsb > MIDI_DATA_MAX {
            return Err(PatchBankError::MidiValueOutOfRange {
                field: String::from("Bank Select LSB"),
                value: u32::from(bank_lsb),
                max: u32::from(MIDI_DATA_MAX),
            });
        }
        if program > MIDI_DATA_MAX {
            return Err(PatchBankError::MidiValueOutOfRange {
                field: String::from("Program Change"),
                value: u32::from(program),
                max: u32::from(MIDI_DATA_MAX),
            });
        }
        Ok(Self {
            bank_msb,
            bank_lsb,
            program,
        })
    }

    pub fn from_14bit_bank(bank_14bit: u16, program: u8) -> Result<Self, PatchBankError> {
        if bank_14bit > BANK_14BIT_MAX {
            return Err(PatchBankError::MidiValueOutOfRange {
                field: String::from("14-bit Bank"),
                value: u32::from(bank_14bit),
                max: u32::from(BANK_14BIT_MAX),
            });
        }
        let msb = ((bank_14bit >> 7) & 0x7f) as u8;
        let lsb = (bank_14bit & 0x7f) as u8;
        Self::new(msb, lsb, program)
    }

    pub fn bank_14bit(self) -> u16 {
        (u16::from(self.bank_msb) << 7) | u16::from(self.bank_lsb)
    }

    pub fn packed_21bit(self) -> u32 {
        (u32::from(self.bank_14bit()) << 7) | u32::from(self.program)
    }

    pub fn from_packed_21bit(packed: u32) -> Result<Self, PatchBankError> {
        if packed > PACKED_21BIT_MAX {
            return Err(PatchBankError::MidiValueOutOfRange {
                field: String::from("21-bit 音色索引"),
                value: packed,
                max: PACKED_21BIT_MAX,
            });
        }
        let bank_14bit = ((packed >> 7) & 0x3fff) as u16;
        let program = (packed & 0x7f) as u8;
        Self::from_14bit_bank(bank_14bit, program)
    }

    pub fn from_display(
        msb: u8,
        lsb: u8,
        program: u8,
        mode: DisplayIndexingMode,
    ) -> Result<Self, PatchBankError> {
        match mode {
            DisplayIndexingMode::ZeroBased => Self::new(msb, lsb, program),
            DisplayIndexingMode::OneBased => {
                let norm_msb = normalize_one_based("Bank Select MSB", msb)?;
                let norm_lsb = normalize_one_based("Bank Select LSB", lsb)?;
                let norm_program = normalize_one_based("Program Change", program)?;
                Self::new(norm_msb, norm_lsb, norm_program)
            }
        }
    }

    pub fn to_display(self, mode: DisplayIndexingMode) -> (u8, u8, u8) {
        match mode {
            DisplayIndexingMode::ZeroBased => (self.bank_msb, self.bank_lsb, self.program),
            DisplayIndexingMode::OneBased => {
                (self.bank_msb + 1, self.bank_lsb + 1, self.program + 1)
            }
        }
    }

    pub fn format_display(self, mode: DisplayIndexingMode) -> String {
        let (msb, lsb, pc) = self.to_display(mode);
        format!("{:03}:{:03}:{:03}", msb, lsb, pc)
    }
}

fn normalize_one_based(field: &str, value: u8) -> Result<u8, PatchBankError> {
    if value == 0 || value > 128 {
        return Err(PatchBankError::DisplayIndexOutOfRange {
            field: String::from(field),
            value,
            min: 1,
            max: 128,
        });
    }
    Ok(value - 1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiChannel {
    index: u8,
}

impl MidiChannel {
    pub fn new(index: u8) -> Result<Self, PatchBankError> {
        if index > MIDI_CHANNEL_MAX {
            return Err(PatchBankError::InvalidChannel { value: index });
        }
        Ok(Self { index })
    }

    pub fn from_one_based(channel: u8) -> Result<Self, PatchBankError> {
        if channel == 0 || channel > 16 {
            return Err(PatchBankError::InvalidChannel { value: channel });
        }
        Ok(Self { index: channel - 1 })
    }

    pub fn index(self) -> u8 {
        self.index
    }

    pub fn one_based(self) -> u8 {
        self.index + 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum PatchCategory {
    Piano,
    Organ,
    SynthLead,
    SynthPad,
    Bass,
    Strings,
    Brass,
    Guitar,
    Drums,
    Fx,
    Custom(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchEntry {
    pub address: PatchAddress,
    pub name: String,
    pub category: PatchCategory,
    pub tags: BTreeSet<String>,
    pub spillover_ms: u32,
    pub is_fallback_safe: bool,
}

impl PatchEntry {
    pub fn new(
        address: PatchAddress,
        name: impl Into<String>,
        category: PatchCategory,
        tags: BTreeSet<String>,
        spillover_ms: u32,
        is_fallback_safe: bool,
    ) -> Result<Self, PatchBankError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(PatchBankError::EmptyIdentifier {
                field: String::from("音色名称"),
            });
        }
        Ok(Self {
            address,
            name,
            category,
            tags,
            spillover_ms,
            is_fallback_safe,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevicePatchBank {
    pub device_id: String,
    pub device_name: String,
    pub midi_port: String,
    pub default_channel: MidiChannel,
    pub min_throttle_ms: u32,
    pub default_spillover_ms: u32,
    pub fallback_address: Option<PatchAddress>,
    pub patches: BTreeMap<PatchAddress, PatchEntry>,
}

impl DevicePatchBank {
    pub fn new(
        device_id: impl Into<String>,
        device_name: impl Into<String>,
        midi_port: impl Into<String>,
        default_channel: MidiChannel,
        min_throttle_ms: u32,
        default_spillover_ms: u32,
    ) -> Result<Self, PatchBankError> {
        let device_id = device_id.into();
        if device_id.trim().is_empty() {
            return Err(PatchBankError::EmptyIdentifier {
                field: String::from("设备标识"),
            });
        }
        let device_name = device_name.into();
        if device_name.trim().is_empty() {
            return Err(PatchBankError::EmptyIdentifier {
                field: String::from("设备名称"),
            });
        }
        let midi_port = midi_port.into();
        if midi_port.trim().is_empty() {
            return Err(PatchBankError::EmptyIdentifier {
                field: String::from("MIDI 端口名称"),
            });
        }
        Ok(Self {
            device_id,
            device_name,
            midi_port,
            default_channel,
            min_throttle_ms,
            default_spillover_ms,
            fallback_address: None,
            patches: BTreeMap::new(),
        })
    }

    pub fn register_patch(&mut self, entry: PatchEntry) -> Result<(), PatchBankError> {
        if self.patches.contains_key(&entry.address) {
            return Err(PatchBankError::DuplicatePatchAddress {
                device_id: self.device_id.clone(),
                address: entry.address,
            });
        }
        self.patches.insert(entry.address, entry);
        Ok(())
    }

    pub fn set_fallback_address(&mut self, address: PatchAddress) -> Result<(), PatchBankError> {
        if !self.patches.contains_key(&address) {
            return Err(PatchBankError::PatchNotFound {
                device_id: self.device_id.clone(),
                address,
            });
        }
        self.fallback_address = Some(address);
        Ok(())
    }

    pub fn get_patch(&self, address: PatchAddress) -> Option<&PatchEntry> {
        self.patches.get(&address)
    }

    pub fn search_by_category(&self, category: &PatchCategory) -> Vec<&PatchEntry> {
        self.patches
            .values()
            .filter(|entry| &entry.category == category)
            .collect()
    }

    pub fn search_by_tag(&self, tag: &str) -> Vec<&PatchEntry> {
        self.patches
            .values()
            .filter(|entry| entry.tags.contains(tag))
            .collect()
    }

    pub fn search_by_tags_all(&self, required_tags: &BTreeSet<String>) -> Vec<&PatchEntry> {
        self.patches
            .values()
            .filter(|entry| required_tags.is_subset(&entry.tags))
            .collect()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PatchBankCatalog {
    pub devices: BTreeMap<String, DevicePatchBank>,
}

impl PatchBankCatalog {
    pub fn new() -> Self {
        Self {
            devices: BTreeMap::new(),
        }
    }

    pub fn register_device(&mut self, bank: DevicePatchBank) -> Result<(), PatchBankError> {
        if self.devices.contains_key(&bank.device_id) {
            return Err(PatchBankError::DuplicateDevice {
                device_id: bank.device_id,
            });
        }
        self.devices.insert(bank.device_id.clone(), bank);
        Ok(())
    }

    pub fn get_device(&self, device_id: &str) -> Option<&DevicePatchBank> {
        self.devices.get(device_id)
    }

    pub fn get_device_mut(&mut self, device_id: &str) -> Option<&mut DevicePatchBank> {
        self.devices.get_mut(device_id)
    }

    pub fn query_across_devices_by_tag(&self, tag: &str) -> BTreeMap<String, Vec<PatchAddress>> {
        let mut results = BTreeMap::new();
        for (device_id, bank) in &self.devices {
            let matched: Vec<PatchAddress> = bank
                .search_by_tag(tag)
                .into_iter()
                .map(|entry| entry.address)
                .collect();
            if !matched.is_empty() {
                results.insert(device_id.clone(), matched);
            }
        }
        results
    }

    pub fn query_across_devices_by_category(
        &self,
        category: &PatchCategory,
    ) -> BTreeMap<String, Vec<PatchAddress>> {
        let mut results = BTreeMap::new();
        for (device_id, bank) in &self.devices {
            let matched: Vec<PatchAddress> = bank
                .search_by_category(category)
                .into_iter()
                .map(|entry| entry.address)
                .collect();
            if !matched.is_empty() {
                results.insert(device_id.clone(), matched);
            }
        }
        results
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackPolicy {
    StrictReject,
    UseDeviceFallback,
    UseExplicitFallback(PatchAddress),
    SkipMissingSlot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevicePatchBinding {
    pub device_id: String,
    pub channel: MidiChannel,
    pub target_address: PatchAddress,
    pub spillover_override_ms: Option<u32>,
    pub fallback_policy: FallbackPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiDeviceRigSnapshot {
    pub snapshot_id: String,
    pub song_id: String,
    pub song_title: String,
    pub bindings: BTreeMap<String, DevicePatchBinding>,
}

impl MultiDeviceRigSnapshot {
    pub fn new(
        snapshot_id: impl Into<String>,
        song_id: impl Into<String>,
        song_title: impl Into<String>,
    ) -> Result<Self, PatchBankError> {
        let snapshot_id = snapshot_id.into();
        if snapshot_id.trim().is_empty() {
            return Err(PatchBankError::EmptyIdentifier {
                field: String::from("快照标识"),
            });
        }
        let song_id = song_id.into();
        if song_id.trim().is_empty() {
            return Err(PatchBankError::EmptyIdentifier {
                field: String::from("曲目标识"),
            });
        }
        let song_title = song_title.into();
        if song_title.trim().is_empty() {
            return Err(PatchBankError::EmptyIdentifier {
                field: String::from("曲目名称"),
            });
        }
        Ok(Self {
            snapshot_id,
            song_id,
            song_title,
            bindings: BTreeMap::new(),
        })
    }

    pub fn add_binding(&mut self, binding: DevicePatchBinding) -> Result<(), PatchBankError> {
        if binding.device_id.trim().is_empty() {
            return Err(PatchBankError::EmptyIdentifier {
                field: String::from("绑定设备标识"),
            });
        }
        if self.bindings.contains_key(&binding.device_id) {
            return Err(PatchBankError::DuplicateBinding {
                snapshot_id: self.snapshot_id.clone(),
                device_id: binding.device_id,
            });
        }
        self.bindings.insert(binding.device_id.clone(), binding);
        Ok(())
    }

    pub fn validate_channel_conflicts(
        &self,
        catalog: &PatchBankCatalog,
    ) -> Result<(), PatchBankError> {
        let mut occupied: BTreeMap<(String, MidiChannel), String> = BTreeMap::new();
        for (device_id, binding) in &self.bindings {
            let bank = match catalog.get_device(device_id) {
                Some(b) => b,
                None => {
                    return Err(PatchBankError::UnknownDevice {
                        device_id: device_id.clone(),
                    });
                }
            };
            let key = (bank.midi_port.clone(), binding.channel);
            if let Some(first_device_id) = occupied.get(&key) {
                return Err(PatchBankError::ChannelConflict {
                    midi_port: bank.midi_port.clone(),
                    channel_one_based: binding.channel.one_based(),
                    first_device_id: first_device_id.clone(),
                    second_device_id: device_id.clone(),
                });
            }
            occupied.insert(key, device_id.clone());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiMessageKind {
    ControlChange { controller: u8, value: u8 },
    ProgramChange { program: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledMidiEvent {
    pub sequence_no: u64,
    pub timestamp_ms: u64,
    pub device_id: String,
    pub midi_port: String,
    pub channel: MidiChannel,
    pub kind: MidiMessageKind,
    pub is_preload: bool,
}

impl ScheduledMidiEvent {
    pub fn to_raw_bytes(&self) -> Vec<u8> {
        let ch = self.channel.index() & 0x0f;
        match self.kind {
            MidiMessageKind::ControlChange { controller, value } => {
                vec![0xb0 | ch, controller & 0x7f, value & 0x7f]
            }
            MidiMessageKind::ProgramChange { program } => {
                vec![0xc0 | ch, program & 0x7f]
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpilloverHoldWindow {
    pub device_id: String,
    pub previous_address: PatchAddress,
    pub next_address: PatchAddress,
    pub hold_start_ms: u64,
    pub hold_end_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditEventKind {
    SnapshotSwitched,
    PreloadScheduled,
    Deduplicated,
    Throttled,
    FallbackApplied,
    MissingSlotSkipped,
    SpilloverHoldOpened,
    ChannelConflictDetected,
}

impl AuditEventKind {
    fn tag_code(self) -> u8 {
        match self {
            Self::SnapshotSwitched => 1,
            Self::PreloadScheduled => 2,
            Self::Deduplicated => 3,
            Self::Throttled => 4,
            Self::FallbackApplied => 5,
            Self::MissingSlotSkipped => 6,
            Self::SpilloverHoldOpened => 7,
            Self::ChannelConflictDetected => 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditLogEntry {
    pub entry_id: u64,
    pub timestamp_ms: u64,
    pub kind: AuditEventKind,
    pub device_id: String,
    pub song_id: String,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveSwitchConfig {
    pub preload_lead_ms: u64,
    pub inter_message_gap_ms: u64,
    pub enable_deduplication: bool,
    pub enable_spillover_protection: bool,
    pub strict_channel_conflict_check: bool,
}

impl Default for LiveSwitchConfig {
    fn default() -> Self {
        Self {
            preload_lead_ms: 4_000,
            inter_message_gap_ms: 2,
            enable_deduplication: true,
            enable_spillover_protection: true,
            strict_channel_conflict_check: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRuntimeState {
    pub active_address: Option<PatchAddress>,
    pub preloaded_address: Option<PatchAddress>,
    pub last_sent_ms: Option<u64>,
    pub active_spillover_until_ms: Option<u64>,
}

impl Default for DeviceRuntimeState {
    fn default() -> Self {
        Self {
            active_address: None,
            preloaded_address: None,
            last_sent_ms: None,
            active_spillover_until_ms: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetlistEntry {
    pub order_index: usize,
    pub snapshot: MultiDeviceRigSnapshot,
    pub planned_start_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchReport {
    pub song_id: String,
    pub snapshot_id: String,
    pub scheduled_events: Vec<ScheduledMidiEvent>,
    pub spillover_windows: Vec<SpilloverHoldWindow>,
    pub deduplicated_devices: BTreeSet<String>,
    pub fallback_devices: BTreeMap<String, PatchAddress>,
    pub skipped_devices: BTreeSet<String>,
    pub audit_digest_fnv1a64: u64,
}

enum ResolvedSlot {
    Exact(PatchAddress),
    Fallback(PatchAddress),
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LivePatchMatrixEngine {
    catalog: PatchBankCatalog,
    config: LiveSwitchConfig,
    setlist: Vec<SetlistEntry>,
    device_states: BTreeMap<String, DeviceRuntimeState>,
    audit_log: Vec<AuditLogEntry>,
    next_sequence_no: u64,
    next_audit_id: u64,
}

impl LivePatchMatrixEngine {
    pub fn new(catalog: PatchBankCatalog, config: LiveSwitchConfig) -> Self {
        Self {
            catalog,
            config,
            setlist: Vec::new(),
            device_states: BTreeMap::new(),
            audit_log: Vec::new(),
            next_sequence_no: 1,
            next_audit_id: 1,
        }
    }

    pub fn catalog(&self) -> &PatchBankCatalog {
        &self.catalog
    }

    pub fn config(&self) -> LiveSwitchConfig {
        self.config
    }

    pub fn setlist(&self) -> &[SetlistEntry] {
        &self.setlist
    }

    pub fn device_state(&self, device_id: &str) -> Option<&DeviceRuntimeState> {
        self.device_states.get(device_id)
    }

    pub fn audit_log(&self) -> &[AuditLogEntry] {
        &self.audit_log
    }

    pub fn audit_digest_fnv1a64(&self) -> u64 {
        compute_audit_log_digest(&self.audit_log)
    }

    pub fn add_setlist_entry(&mut self, entry: SetlistEntry) -> Result<(), PatchBankError> {
        if let Some(last) = self.setlist.last() {
            if entry.planned_start_ms < last.planned_start_ms {
                return Err(PatchBankError::NonMonotonicSetlistTime {
                    previous_ms: last.planned_start_ms,
                    current_ms: entry.planned_start_ms,
                });
            }
        }
        if self
            .setlist
            .iter()
            .any(|item| item.snapshot.snapshot_id == entry.snapshot.snapshot_id)
        {
            return Err(PatchBankError::DuplicateSnapshot {
                snapshot_id: entry.snapshot.snapshot_id,
            });
        }
        if self.config.strict_channel_conflict_check {
            entry.snapshot.validate_channel_conflicts(&self.catalog)?;
        }
        self.setlist.push(entry);
        Ok(())
    }

    pub fn switch_to_snapshot(
        &mut self,
        snapshot: &MultiDeviceRigSnapshot,
        requested_at_ms: u64,
    ) -> Result<DispatchReport, PatchBankError> {
        if self.config.strict_channel_conflict_check {
            if let Err(err) = snapshot.validate_channel_conflicts(&self.catalog) {
                self.record_audit(
                    requested_at_ms,
                    AuditEventKind::ChannelConflictDetected,
                    String::from("*"),
                    snapshot.song_id.clone(),
                    err.to_string(),
                );
                return Err(err);
            }
        }

        let mut scheduled_events = Vec::new();
        let mut spillover_windows = Vec::new();
        let mut deduplicated_devices = BTreeSet::new();
        let mut fallback_devices = BTreeMap::new();
        let mut skipped_devices = BTreeSet::new();

        for (device_id, binding) in &snapshot.bindings {
            let bank = match self.catalog.get_device(device_id) {
                Some(b) => b.clone(),
                None => {
                    return Err(PatchBankError::UnknownDevice {
                        device_id: device_id.clone(),
                    });
                }
            };

            let resolved_addr = match resolve_binding_slot(&bank, binding)? {
                ResolvedSlot::Exact(addr) => addr,
                ResolvedSlot::Fallback(addr) => {
                    fallback_devices.insert(device_id.clone(), addr);
                    self.record_audit(
                        requested_at_ms,
                        AuditEventKind::FallbackApplied,
                        device_id.clone(),
                        snapshot.song_id.clone(),
                        format!(
                            "目标音色 {} 缺失，已回退至 {}",
                            binding
                                .target_address
                                .format_display(DisplayIndexingMode::ZeroBased),
                            addr.format_display(DisplayIndexingMode::ZeroBased)
                        ),
                    );
                    addr
                }
                ResolvedSlot::Skipped => {
                    skipped_devices.insert(device_id.clone());
                    self.record_audit(
                        requested_at_ms,
                        AuditEventKind::MissingSlotSkipped,
                        device_id.clone(),
                        snapshot.song_id.clone(),
                        format!(
                            "目标音色 {} 缺失，按策略跳过发送",
                            binding
                                .target_address
                                .format_display(DisplayIndexingMode::ZeroBased)
                        ),
                    );
                    continue;
                }
            };

            let prev_state = match self.device_states.get(device_id) {
                Some(st) => st.clone(),
                None => DeviceRuntimeState::default(),
            };

            if self.config.enable_deduplication && prev_state.active_address == Some(resolved_addr)
            {
                deduplicated_devices.insert(device_id.clone());
                self.record_audit(
                    requested_at_ms,
                    AuditEventKind::Deduplicated,
                    device_id.clone(),
                    snapshot.song_id.clone(),
                    format!(
                        "设备已处于音色 {}，抑制重复指令",
                        resolved_addr.format_display(DisplayIndexingMode::ZeroBased)
                    ),
                );
                continue;
            }

            let mut send_at = requested_at_ms;
            if let Some(last_ms) = prev_state.last_sent_ms {
                let earliest = last_ms.saturating_add(u64::from(bank.min_throttle_ms));
                if send_at < earliest {
                    send_at = earliest;
                    self.record_audit(
                        send_at,
                        AuditEventKind::Throttled,
                        device_id.clone(),
                        snapshot.song_id.clone(),
                        format!(
                            "触发硬件限流，延迟发送至 {} 毫秒（最小间隔 {} 毫秒）",
                            send_at, bank.min_throttle_ms
                        ),
                    );
                }
            }

            let mut next_spillover_until = prev_state.active_spillover_until_ms;
            if self.config.enable_spillover_protection {
                if let Some(prev_addr) = prev_state.active_address {
                    if prev_addr != resolved_addr {
                        let hold_ms = match binding.spillover_override_ms {
                            Some(override_ms) => override_ms,
                            None => match bank.get_patch(prev_addr) {
                                Some(prev_entry) => prev_entry.spillover_ms,
                                None => bank.default_spillover_ms,
                            },
                        };
                        if hold_ms > 0 {
                            let hold_end = send_at.saturating_add(u64::from(hold_ms));
                            spillover_windows.push(SpilloverHoldWindow {
                                device_id: device_id.clone(),
                                previous_address: prev_addr,
                                next_address: resolved_addr,
                                hold_start_ms: send_at,
                                hold_end_ms: hold_end,
                            });
                            next_spillover_until = Some(hold_end);
                            self.record_audit(
                                send_at,
                                AuditEventKind::SpilloverHoldOpened,
                                device_id.clone(),
                                snapshot.song_id.clone(),
                                format!("开启尾音保护窗口：{}..={} 毫秒", send_at, hold_end),
                            );
                        }
                    }
                }
            }

            let pc_ts = self.emit_ordered_patch_sequence(
                &mut scheduled_events,
                device_id,
                &bank.midi_port,
                binding.channel,
                resolved_addr,
                send_at,
                false,
            );

            self.device_states.insert(
                device_id.clone(),
                DeviceRuntimeState {
                    active_address: Some(resolved_addr),
                    preloaded_address: None,
                    last_sent_ms: Some(pc_ts),
                    active_spillover_until_ms: next_spillover_until,
                },
            );

            self.record_audit(
                pc_ts,
                AuditEventKind::SnapshotSwitched,
                device_id.clone(),
                snapshot.song_id.clone(),
                format!(
                    "切换至音色 {}（通道 {}）",
                    resolved_addr.format_display(DisplayIndexingMode::ZeroBased),
                    binding.channel.one_based()
                ),
            );
        }

        let digest = self.audit_digest_fnv1a64();
        Ok(DispatchReport {
            song_id: snapshot.song_id.clone(),
            snapshot_id: snapshot.snapshot_id.clone(),
            scheduled_events,
            spillover_windows,
            deduplicated_devices,
            fallback_devices,
            skipped_devices,
            audit_digest_fnv1a64: digest,
        })
    }

    pub fn schedule_next_song_preload(
        &mut self,
        current_setlist_index: usize,
        current_time_ms: u64,
    ) -> Result<Option<DispatchReport>, PatchBankError> {
        let next_index = current_setlist_index.saturating_add(1);
        let next_entry = match self.setlist.get(next_index) {
            Some(entry) => entry.clone(),
            None => return Ok(None),
        };

        let window_start = next_entry
            .planned_start_ms
            .saturating_sub(self.config.preload_lead_ms);
        if current_time_ms < window_start {
            return Ok(None);
        }

        let snapshot = &next_entry.snapshot;
        if self.config.strict_channel_conflict_check {
            if let Err(err) = snapshot.validate_channel_conflicts(&self.catalog) {
                self.record_audit(
                    current_time_ms,
                    AuditEventKind::ChannelConflictDetected,
                    String::from("*"),
                    snapshot.song_id.clone(),
                    err.to_string(),
                );
                return Err(err);
            }
        }

        let mut scheduled_events = Vec::new();
        let mut deduplicated_devices = BTreeSet::new();
        let mut fallback_devices = BTreeMap::new();
        let mut skipped_devices = BTreeSet::new();

        for (device_id, binding) in &snapshot.bindings {
            let bank = match self.catalog.get_device(device_id) {
                Some(b) => b.clone(),
                None => {
                    return Err(PatchBankError::UnknownDevice {
                        device_id: device_id.clone(),
                    });
                }
            };

            let resolved_addr = match resolve_binding_slot(&bank, binding)? {
                ResolvedSlot::Exact(addr) => addr,
                ResolvedSlot::Fallback(addr) => {
                    fallback_devices.insert(device_id.clone(), addr);
                    self.record_audit(
                        current_time_ms,
                        AuditEventKind::FallbackApplied,
                        device_id.clone(),
                        snapshot.song_id.clone(),
                        format!(
                            "预加载目标音色 {} 缺失，已回退至 {}",
                            binding
                                .target_address
                                .format_display(DisplayIndexingMode::ZeroBased),
                            addr.format_display(DisplayIndexingMode::ZeroBased)
                        ),
                    );
                    addr
                }
                ResolvedSlot::Skipped => {
                    skipped_devices.insert(device_id.clone());
                    self.record_audit(
                        current_time_ms,
                        AuditEventKind::MissingSlotSkipped,
                        device_id.clone(),
                        snapshot.song_id.clone(),
                        format!(
                            "预加载目标音色 {} 缺失，按策略跳过",
                            binding
                                .target_address
                                .format_display(DisplayIndexingMode::ZeroBased)
                        ),
                    );
                    continue;
                }
            };

            let prev_state = match self.device_states.get(device_id) {
                Some(st) => st.clone(),
                None => DeviceRuntimeState::default(),
            };

            if self.config.enable_deduplication
                && (prev_state.active_address == Some(resolved_addr)
                    || prev_state.preloaded_address == Some(resolved_addr))
            {
                deduplicated_devices.insert(device_id.clone());
                self.record_audit(
                    current_time_ms,
                    AuditEventKind::Deduplicated,
                    device_id.clone(),
                    snapshot.song_id.clone(),
                    format!(
                        "音色 {} 已激活或已预加载，跳过重复预发送",
                        resolved_addr.format_display(DisplayIndexingMode::ZeroBased)
                    ),
                );
                continue;
            }

            let mut send_at = current_time_ms;
            if let Some(last_ms) = prev_state.last_sent_ms {
                let earliest = last_ms.saturating_add(u64::from(bank.min_throttle_ms));
                if send_at < earliest {
                    send_at = earliest;
                    self.record_audit(
                        send_at,
                        AuditEventKind::Throttled,
                        device_id.clone(),
                        snapshot.song_id.clone(),
                        format!("预加载触发限流，延迟至 {} 毫秒", send_at),
                    );
                }
            }

            if self.config.enable_spillover_protection {
                if let Some(hold_end) = prev_state.active_spillover_until_ms {
                    if send_at < hold_end {
                        send_at = hold_end;
                    }
                }
            }

            let pc_ts = self.emit_ordered_patch_sequence(
                &mut scheduled_events,
                device_id,
                &bank.midi_port,
                binding.channel,
                resolved_addr,
                send_at,
                true,
            );

            self.device_states.insert(
                device_id.clone(),
                DeviceRuntimeState {
                    active_address: prev_state.active_address,
                    preloaded_address: Some(resolved_addr),
                    last_sent_ms: Some(pc_ts),
                    active_spillover_until_ms: prev_state.active_spillover_until_ms,
                },
            );

            self.record_audit(
                pc_ts,
                AuditEventKind::PreloadScheduled,
                device_id.clone(),
                snapshot.song_id.clone(),
                format!(
                    "已安排下一曲目音色 {} 预加载",
                    resolved_addr.format_display(DisplayIndexingMode::ZeroBased)
                ),
            );
        }

        let digest = self.audit_digest_fnv1a64();
        Ok(Some(DispatchReport {
            song_id: snapshot.song_id.clone(),
            snapshot_id: snapshot.snapshot_id.clone(),
            scheduled_events,
            spillover_windows: Vec::new(),
            deduplicated_devices,
            fallback_devices,
            skipped_devices,
            audit_digest_fnv1a64: digest,
        }))
    }

    fn emit_ordered_patch_sequence(
        &mut self,
        output: &mut Vec<ScheduledMidiEvent>,
        device_id: &str,
        midi_port: &str,
        channel: MidiChannel,
        address: PatchAddress,
        base_ms: u64,
        is_preload: bool,
    ) -> u64 {
        let gap = self.config.inter_message_gap_ms;
        let ts_msb = base_ms;
        let ts_lsb = base_ms.saturating_add(gap);
        let ts_pc = ts_lsb.saturating_add(gap);

        let seq_msb = self.alloc_sequence_no();
        output.push(ScheduledMidiEvent {
            sequence_no: seq_msb,
            timestamp_ms: ts_msb,
            device_id: String::from(device_id),
            midi_port: String::from(midi_port),
            channel,
            kind: MidiMessageKind::ControlChange {
                controller: CC_BANK_SELECT_MSB,
                value: address.bank_msb,
            },
            is_preload,
        });

        let seq_lsb = self.alloc_sequence_no();
        output.push(ScheduledMidiEvent {
            sequence_no: seq_lsb,
            timestamp_ms: ts_lsb,
            device_id: String::from(device_id),
            midi_port: String::from(midi_port),
            channel,
            kind: MidiMessageKind::ControlChange {
                controller: CC_BANK_SELECT_LSB,
                value: address.bank_lsb,
            },
            is_preload,
        });

        let seq_pc = self.alloc_sequence_no();
        output.push(ScheduledMidiEvent {
            sequence_no: seq_pc,
            timestamp_ms: ts_pc,
            device_id: String::from(device_id),
            midi_port: String::from(midi_port),
            channel,
            kind: MidiMessageKind::ProgramChange {
                program: address.program,
            },
            is_preload,
        });

        ts_pc
    }

    fn alloc_sequence_no(&mut self) -> u64 {
        let seq = self.next_sequence_no;
        self.next_sequence_no = self.next_sequence_no.saturating_add(1);
        seq
    }

    fn record_audit(
        &mut self,
        timestamp_ms: u64,
        kind: AuditEventKind,
        device_id: String,
        song_id: String,
        detail: String,
    ) {
        let entry_id = self.next_audit_id;
        self.next_audit_id = self.next_audit_id.saturating_add(1);
        self.audit_log.push(AuditLogEntry {
            entry_id,
            timestamp_ms,
            kind,
            device_id,
            song_id,
            detail,
        });
    }
}

fn resolve_binding_slot(
    bank: &DevicePatchBank,
    binding: &DevicePatchBinding,
) -> Result<ResolvedSlot, PatchBankError> {
    if bank.get_patch(binding.target_address).is_some() {
        return Ok(ResolvedSlot::Exact(binding.target_address));
    }
    match binding.fallback_policy {
        FallbackPolicy::StrictReject => Err(PatchBankError::PatchNotFound {
            device_id: bank.device_id.clone(),
            address: binding.target_address,
        }),
        FallbackPolicy::UseDeviceFallback => match bank.fallback_address {
            Some(addr) => {
                if bank.get_patch(addr).is_some() {
                    Ok(ResolvedSlot::Fallback(addr))
                } else {
                    Err(PatchBankError::PatchNotFound {
                        device_id: bank.device_id.clone(),
                        address: addr,
                    })
                }
            }
            None => Err(PatchBankError::FallbackUnavailable {
                device_id: bank.device_id.clone(),
            }),
        },
        FallbackPolicy::UseExplicitFallback(addr) => {
            if bank.get_patch(addr).is_some() {
                Ok(ResolvedSlot::Fallback(addr))
            } else {
                Err(PatchBankError::PatchNotFound {
                    device_id: bank.device_id.clone(),
                    address: addr,
                })
            }
        }
        FallbackPolicy::SkipMissingSlot => Ok(ResolvedSlot::Skipped),
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn compute_audit_log_digest(entries: &[AuditLogEntry]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for entry in entries {
        hash = fnv1a_update(hash, &entry.entry_id.to_le_bytes());
        hash = fnv1a_update(hash, &entry.timestamp_ms.to_le_bytes());
        hash = fnv1a_update(hash, &[entry.kind.tag_code()]);
        hash = fnv1a_update(hash, entry.device_id.as_bytes());
        hash = fnv1a_update(hash, &[0xff]);
        hash = fnv1a_update(hash, entry.song_id.as_bytes());
        hash = fnv1a_update(hash, &[0xff]);
        hash = fnv1a_update(hash, entry.detail.as_bytes());
        hash = fnv1a_update(hash, &[0x00]);
    }
    hash
}

pub fn compute_events_digest(events: &[ScheduledMidiEvent]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for event in events {
        hash = fnv1a_update(hash, &event.sequence_no.to_le_bytes());
        hash = fnv1a_update(hash, &event.timestamp_ms.to_le_bytes());
        hash = fnv1a_update(hash, event.device_id.as_bytes());
        hash = fnv1a_update(hash, &[0xff]);
        hash = fnv1a_update(hash, event.midi_port.as_bytes());
        hash = fnv1a_update(hash, &[0xff]);
        hash = fnv1a_update(hash, &[event.channel.index()]);
        hash = fnv1a_update(hash, &[u8::from(event.is_preload)]);
        let raw = event.to_raw_bytes();
        hash = fnv1a_update(hash, &raw);
        hash = fnv1a_update(hash, &[0x00]);
    }
    hash
}

#[cfg(test)]
mod tests;
