use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SYX_START_BYTE: u8 = 0xF0;
const SYX_END_BYTE: u8 = 0xF7;
const DATA_BYTE_MAX: u8 = 0x7F;
const MIDI_CHANNEL_MIN: u8 = 1;
const MIDI_CHANNEL_MAX: u8 = 16;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const DEFAULT_MAX_MESSAGES_PER_BLOB: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyxSpecError {
    EmptyInput,
    EmptyField(&'static str),
    InvalidFraming(String),
    DataByteOutOfRange {
        offset: usize,
        value: u8,
    },
    InvalidManufacturerId(String),
    ManufacturerMismatch {
        snapshot_id: String,
        expected: String,
        actual: String,
    },
    DeviceIdMismatch {
        snapshot_id: String,
        expected: u8,
        actual: u8,
    },
    FamilyMismatch {
        snapshot_id: String,
        expected: u16,
        actual: u16,
    },
    ModelMismatch {
        snapshot_id: String,
        expected: u16,
        actual: u16,
    },
    DuplicateSnapshotId(String),
    DuplicateBindingKey {
        track_id: String,
        slot_index: u8,
    },
    SnapshotNotFound(String),
    SnapshotInUse(String),
    ReadOnlySnapshot(String),
    BindingNotFound {
        track_id: String,
        slot_index: u8,
    },
    ChecksumMismatch {
        snapshot_id: String,
        expected: u64,
        actual: u64,
    },
    InvalidBankAddress {
        bank_msb: u8,
        bank_lsb: u8,
        program: u8,
    },
    InvalidMidiChannel(u8),
    BudgetExceeded(String),
    ConnectedDeviceMissing(String),
}

impl fmt::Display for SyxSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "输入的系统专有数据为空"),
            Self::EmptyField(field) => write!(f, "必填字段为空：{field}"),
            Self::InvalidFraming(msg) => write!(f, "系统专有消息帧格式无效：{msg}"),
            Self::DataByteOutOfRange { offset, value } => {
                write!(
                    f,
                    "系统专有数据字节越界：偏移 {offset} 处值为 0x{value:02X}（必须小于等于 0x7F）"
                )
            }
            Self::InvalidManufacturerId(msg) => write!(f, "厂商标识无效：{msg}"),
            Self::ManufacturerMismatch {
                snapshot_id,
                expected,
                actual,
            } => write!(
                f,
                "快照 {snapshot_id} 厂商标识不匹配：期望 {expected}，实际 {actual}"
            ),
            Self::DeviceIdMismatch {
                snapshot_id,
                expected,
                actual,
            } => write!(
                f,
                "快照 {snapshot_id} 设备编号不匹配：期望 {expected}，实际 {actual}"
            ),
            Self::FamilyMismatch {
                snapshot_id,
                expected,
                actual,
            } => write!(
                f,
                "快照 {snapshot_id} 产品系列编号不匹配：期望 {expected}，实际 {actual}"
            ),
            Self::ModelMismatch {
                snapshot_id,
                expected,
                actual,
            } => write!(
                f,
                "快照 {snapshot_id} 型号编号不匹配：期望 {expected}，实际 {actual}"
            ),
            Self::DuplicateSnapshotId(id) => write!(f, "快照编号重复：{id}"),
            Self::DuplicateBindingKey {
                track_id,
                slot_index,
            } => write!(f, "工程绑定键重复：轨道 {track_id} 槽位 {slot_index}"),
            Self::SnapshotNotFound(id) => write!(f, "未找到快照：{id}"),
            Self::SnapshotInUse(id) => write!(f, "快照 {id} 仍被工程绑定引用，无法移除"),
            Self::ReadOnlySnapshot(id) => write!(f, "快照 {id} 已锁定为只读，无法移除"),
            Self::BindingNotFound {
                track_id,
                slot_index,
            } => write!(f, "未找到工程绑定：轨道 {track_id} 槽位 {slot_index}"),
            Self::ChecksumMismatch {
                snapshot_id,
                expected,
                actual,
            } => write!(
                f,
                "快照 {snapshot_id} 校验和不匹配：期望 0x{expected:016X}，实际 0x{actual:016X}"
            ),
            Self::InvalidBankAddress {
                bank_msb,
                bank_lsb,
                program,
            } => write!(
                f,
                "音色库地址越界：MSB={bank_msb} LSB={bank_lsb} 音色号={program}（均须小于等于 127）"
            ),
            Self::InvalidMidiChannel(ch) => {
                write!(f, "MIDI 通道编号无效：{ch}（有效范围为 1 到 16）")
            }
            Self::BudgetExceeded(msg) => write!(f, "超出容量或尺寸限制：{msg}"),
            Self::ConnectedDeviceMissing(track_id) => {
                write!(f, "轨道 {track_id} 未检测到对应的外置合成器连接")
            }
        }
    }
}

impl Error for SyxSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ManufacturerId {
    Single(u8),
    Extended([u8; 3]),
}

impl ManufacturerId {
    pub fn single(id: u8) -> Result<Self, SyxSpecError> {
        if id == 0 || id > DATA_BYTE_MAX {
            return Err(SyxSpecError::InvalidManufacturerId(format!(
                "单字节厂商标识 0x{id:02X} 必须在 0x01 到 0x7F 之间"
            )));
        }
        Ok(Self::Single(id))
    }

    pub fn extended(mid: u8, low: u8) -> Result<Self, SyxSpecError> {
        if mid > DATA_BYTE_MAX || low > DATA_BYTE_MAX {
            return Err(SyxSpecError::InvalidManufacturerId(format!(
                "扩展厂商标识字节 0x{mid:02X} 0x{low:02X} 必须小于等于 0x7F"
            )));
        }
        if mid == 0 && low == 0 {
            return Err(SyxSpecError::InvalidManufacturerId(
                "扩展厂商标识不能全为零".to_string(),
            ));
        }
        Ok(Self::Extended([0x00, mid, low]))
    }

    pub fn parse_from_payload(payload: &[u8]) -> Result<(Self, usize), SyxSpecError> {
        let Some(&first) = payload.first() else {
            return Err(SyxSpecError::InvalidManufacturerId(
                "消息载荷缺少厂商标识字节".to_string(),
            ));
        };
        if first == 0x00 {
            if payload.len() < 3 {
                return Err(SyxSpecError::InvalidManufacturerId(
                    "扩展厂商标识长度不足 3 字节".to_string(),
                ));
            }
            let mfr = Self::extended(payload[1], payload[2])?;
            Ok((mfr, 3))
        } else {
            let mfr = Self::single(first)?;
            Ok((mfr, 1))
        }
    }

    pub fn as_bytes(self) -> Vec<u8> {
        match self {
            Self::Single(b) => vec![b],
            Self::Extended(bytes) => bytes.to_vec(),
        }
    }

    pub fn hex_label(self) -> String {
        match self {
            Self::Single(b) => format!("{b:02X}"),
            Self::Extended([a, b, c]) => format!("{a:02X} {b:02X} {c:02X}"),
        }
    }

    pub fn is_universal(self) -> bool {
        matches!(self, Self::Single(0x7E) | Self::Single(0x7F))
    }

    pub fn is_non_commercial(self) -> bool {
        matches!(self, Self::Single(0x7D))
    }

    pub fn known_vendor_label(self) -> &'static str {
        match self {
            Self::Single(0x01) => "Sequential",
            Self::Single(0x04) => "Moog",
            Self::Single(0x40) => "Kawai",
            Self::Single(0x41) => "Roland",
            Self::Single(0x42) => "Korg",
            Self::Single(0x43) => "Yamaha",
            Self::Single(0x44) => "Casio",
            Self::Single(0x47) => "Akai",
            Self::Single(0x7D) => "非商业研究与测试",
            Self::Single(0x7E) => "通用非实时系统专有",
            Self::Single(0x7F) => "通用实时系统专有",
            _ => "未知厂商",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSyxMessage {
    pub manufacturer: ManufacturerId,
    pub body: Vec<u8>,
    pub raw_len: usize,
    pub checksum: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PatchBankAddress {
    pub bank_msb: u8,
    pub bank_lsb: u8,
    pub program: u8,
}

impl PatchBankAddress {
    pub fn new(bank_msb: u8, bank_lsb: u8, program: u8) -> Result<Self, SyxSpecError> {
        let addr = Self {
            bank_msb,
            bank_lsb,
            program,
        };
        addr.validate()?;
        Ok(addr)
    }

    pub fn validate(&self) -> Result<(), SyxSpecError> {
        if self.bank_msb > DATA_BYTE_MAX
            || self.bank_lsb > DATA_BYTE_MAX
            || self.program > DATA_BYTE_MAX
        {
            return Err(SyxSpecError::InvalidBankAddress {
                bank_msb: self.bank_msb,
                bank_lsb: self.bank_lsb,
                program: self.program,
            });
        }
        Ok(())
    }

    pub fn bank_index_14bit(&self) -> u16 {
        ((self.bank_msb as u16) << 7) | (self.bank_lsb as u16)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyxSnapshotKind {
    SinglePatch,
    FullBank,
    GlobalConfig,
    PerformanceMulti,
}

impl SyxSnapshotKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SinglePatch => "单音色快照",
            Self::FullBank => "整库音色快照",
            Self::GlobalConfig => "全局设备配置",
            Self::PerformanceMulti => "多声部演奏配置",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareIdentity {
    pub manufacturer: ManufacturerId,
    pub device_id: u8,
    pub family_id: Option<u16>,
    pub model_id: Option<u16>,
    pub synth_name: String,
}

impl HardwareIdentity {
    pub fn validate(&self) -> Result<(), SyxSpecError> {
        if self.device_id > DATA_BYTE_MAX {
            return Err(SyxSpecError::DataByteOutOfRange {
                offset: 0,
                value: self.device_id,
            });
        }
        if self.synth_name.trim().is_empty() {
            return Err(SyxSpecError::EmptyField("合成器名称"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyxSnapshotRecord {
    pub snapshot_id: String,
    pub display_name: String,
    pub kind: SyxSnapshotKind,
    pub identity: HardwareIdentity,
    pub source_address: Option<PatchBankAddress>,
    pub raw_byte_len: usize,
    pub message_count: usize,
    pub fnv1a_checksum: u64,
    pub locked: bool,
    pub tags: BTreeSet<String>,
}

impl SyxSnapshotRecord {
    pub fn from_raw_stream(
        snapshot_id: String,
        display_name: String,
        kind: SyxSnapshotKind,
        identity: HardwareIdentity,
        source_address: Option<PatchBankAddress>,
        raw: &[u8],
        max_messages: usize,
        max_message_bytes: usize,
        locked: bool,
        tags: BTreeSet<String>,
    ) -> Result<Self, SyxSpecError> {
        if snapshot_id.trim().is_empty() {
            return Err(SyxSpecError::EmptyField("快照编号"));
        }
        if display_name.trim().is_empty() {
            return Err(SyxSpecError::EmptyField("快照显示名称"));
        }
        identity.validate()?;
        if let Some(addr) = source_address {
            addr.validate()?;
        }
        let messages = parse_syx_stream(raw, max_messages, max_message_bytes)?;
        for msg in &messages {
            if msg.manufacturer != identity.manufacturer {
                return Err(SyxSpecError::ManufacturerMismatch {
                    snapshot_id,
                    expected: identity.manufacturer.hex_label(),
                    actual: msg.manufacturer.hex_label(),
                });
            }
        }
        Ok(Self {
            snapshot_id,
            display_name,
            kind,
            identity,
            source_address,
            raw_byte_len: raw.len(),
            message_count: messages.len(),
            fnv1a_checksum: fnv1a_64(raw),
            locked,
            tags,
        })
    }

    pub fn verify_against_raw(
        &self,
        raw: &[u8],
        max_messages: usize,
        max_message_bytes: usize,
    ) -> Result<(), SyxSpecError> {
        let messages = parse_syx_stream(raw, max_messages, max_message_bytes)?;
        let actual_checksum = fnv1a_64(raw);
        if actual_checksum != self.fnv1a_checksum {
            return Err(SyxSpecError::ChecksumMismatch {
                snapshot_id: self.snapshot_id.clone(),
                expected: self.fnv1a_checksum,
                actual: actual_checksum,
            });
        }
        if messages.len() != self.message_count {
            return Err(SyxSpecError::InvalidFraming(format!(
                "快照 {} 消息数量不一致：清单记录 {} 条，实际解析 {} 条",
                self.snapshot_id,
                self.message_count,
                messages.len()
            )));
        }
        for msg in &messages {
            if msg.manufacturer != self.identity.manufacturer {
                return Err(SyxSpecError::ManufacturerMismatch {
                    snapshot_id: self.snapshot_id.clone(),
                    expected: self.identity.manufacturer.hex_label(),
                    actual: msg.manufacturer.hex_label(),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProjectBindingKey {
    pub track_id: String,
    pub slot_index: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSynthBinding {
    pub key: ProjectBindingKey,
    pub snapshot_id: String,
    pub midi_channel: u8,
    pub target_address: PatchBankAddress,
    pub restore_on_open: bool,
    pub priority: u16,
}

impl ProjectSynthBinding {
    pub fn validate(&self) -> Result<(), SyxSpecError> {
        if self.key.track_id.trim().is_empty() {
            return Err(SyxSpecError::EmptyField("轨道编号"));
        }
        if self.snapshot_id.trim().is_empty() {
            return Err(SyxSpecError::EmptyField("快照编号"));
        }
        if self.midi_channel < MIDI_CHANNEL_MIN || self.midi_channel > MIDI_CHANNEL_MAX {
            return Err(SyxSpecError::InvalidMidiChannel(self.midi_channel));
        }
        self.target_address.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestorePolicy {
    StrictMatch,
    AllowDeviceIdRemap,
    BestEffortSkipMismatched,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestorePlanStep {
    pub key: ProjectBindingKey,
    pub snapshot_id: String,
    pub midi_channel: u8,
    pub target_address: PatchBankAddress,
    pub source_device_id: u8,
    pub target_device_id: u8,
    pub remapped_device_id: bool,
    pub byte_len: usize,
    pub chunk_count: usize,
    pub priority: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreSkippedBinding {
    pub key: ProjectBindingKey,
    pub snapshot_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestorePlan {
    pub project_id: String,
    pub steps: Vec<RestorePlanStep>,
    pub skipped: Vec<RestoreSkippedBinding>,
    pub total_bytes: usize,
    pub total_chunks: usize,
    pub manifest_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestDiff {
    pub added_snapshots: BTreeSet<String>,
    pub removed_snapshots: BTreeSet<String>,
    pub modified_snapshots: BTreeSet<String>,
    pub added_bindings: BTreeSet<ProjectBindingKey>,
    pub removed_bindings: BTreeSet<ProjectBindingKey>,
    pub modified_bindings: BTreeSet<ProjectBindingKey>,
}

impl ManifestDiff {
    pub fn is_empty(&self) -> bool {
        self.added_snapshots.is_empty()
            && self.removed_snapshots.is_empty()
            && self.modified_snapshots.is_empty()
            && self.added_bindings.is_empty()
            && self.removed_bindings.is_empty()
            && self.modified_bindings.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyxLibrarianManifest {
    pub project_id: String,
    pub max_snapshots: usize,
    pub max_bindings: usize,
    pub max_message_bytes: usize,
    snapshots: BTreeMap<String, SyxSnapshotRecord>,
    bindings: BTreeMap<ProjectBindingKey, ProjectSynthBinding>,
}

impl SyxLibrarianManifest {
    pub fn new(
        project_id: String,
        max_snapshots: usize,
        max_bindings: usize,
        max_message_bytes: usize,
    ) -> Result<Self, SyxSpecError> {
        if project_id.trim().is_empty() {
            return Err(SyxSpecError::EmptyField("工程编号"));
        }
        if max_snapshots == 0 || max_bindings == 0 || max_message_bytes < 4 {
            return Err(SyxSpecError::BudgetExceeded(
                "容量上限必须大于零且单条消息字节上限至少为 4".to_string(),
            ));
        }
        Ok(Self {
            project_id,
            max_snapshots,
            max_bindings,
            max_message_bytes,
            snapshots: BTreeMap::new(),
            bindings: BTreeMap::new(),
        })
    }

    pub fn snapshot_count(&self) -> usize {
        self.snapshots.len()
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn get_snapshot(&self, snapshot_id: &str) -> Option<&SyxSnapshotRecord> {
        self.snapshots.get(snapshot_id)
    }

    pub fn get_binding(&self, key: &ProjectBindingKey) -> Option<&ProjectSynthBinding> {
        self.bindings.get(key)
    }

    pub fn register_snapshot(&mut self, record: SyxSnapshotRecord) -> Result<(), SyxSpecError> {
        if self.snapshots.len() >= self.max_snapshots {
            return Err(SyxSpecError::BudgetExceeded(format!(
                "快照数量已达上限 {}",
                self.max_snapshots
            )));
        }
        if record.snapshot_id.trim().is_empty() {
            return Err(SyxSpecError::EmptyField("快照编号"));
        }
        if record.display_name.trim().is_empty() {
            return Err(SyxSpecError::EmptyField("快照显示名称"));
        }
        record.identity.validate()?;
        if let Some(addr) = record.source_address {
            addr.validate()?;
        }
        if record.message_count == 0 || record.raw_byte_len == 0 {
            return Err(SyxSpecError::EmptyInput);
        }
        if self.snapshots.contains_key(&record.snapshot_id) {
            return Err(SyxSpecError::DuplicateSnapshotId(record.snapshot_id));
        }
        self.snapshots.insert(record.snapshot_id.clone(), record);
        Ok(())
    }

    pub fn remove_snapshot(
        &mut self,
        snapshot_id: &str,
    ) -> Result<SyxSnapshotRecord, SyxSpecError> {
        let Some(existing) = self.snapshots.get(snapshot_id) else {
            return Err(SyxSpecError::SnapshotNotFound(snapshot_id.to_string()));
        };
        if existing.locked {
            return Err(SyxSpecError::ReadOnlySnapshot(snapshot_id.to_string()));
        }
        let in_use = self.bindings.values().any(|b| b.snapshot_id == snapshot_id);
        if in_use {
            return Err(SyxSpecError::SnapshotInUse(snapshot_id.to_string()));
        }
        match self.snapshots.remove(snapshot_id) {
            Some(removed) => Ok(removed),
            None => Err(SyxSpecError::SnapshotNotFound(snapshot_id.to_string())),
        }
    }

    pub fn bind_to_project(&mut self, binding: ProjectSynthBinding) -> Result<(), SyxSpecError> {
        binding.validate()?;
        if self.bindings.len() >= self.max_bindings {
            return Err(SyxSpecError::BudgetExceeded(format!(
                "工程绑定数量已达上限 {}",
                self.max_bindings
            )));
        }
        if !self.snapshots.contains_key(&binding.snapshot_id) {
            return Err(SyxSpecError::SnapshotNotFound(binding.snapshot_id));
        }
        if self.bindings.contains_key(&binding.key) {
            return Err(SyxSpecError::DuplicateBindingKey {
                track_id: binding.key.track_id,
                slot_index: binding.key.slot_index,
            });
        }
        self.bindings.insert(binding.key.clone(), binding);
        Ok(())
    }

    pub fn unbind_from_project(
        &mut self,
        key: &ProjectBindingKey,
    ) -> Result<ProjectSynthBinding, SyxSpecError> {
        match self.bindings.remove(key) {
            Some(removed) => Ok(removed),
            None => Err(SyxSpecError::BindingNotFound {
                track_id: key.track_id.clone(),
                slot_index: key.slot_index,
            }),
        }
    }

    pub fn list_snapshots_by_manufacturer(&self, mfr: ManufacturerId) -> Vec<&SyxSnapshotRecord> {
        self.snapshots
            .values()
            .filter(|rec| rec.identity.manufacturer == mfr)
            .collect()
    }

    pub fn list_orphan_snapshots(&self) -> Vec<&SyxSnapshotRecord> {
        let referenced: BTreeSet<&str> = self
            .bindings
            .values()
            .map(|b| b.snapshot_id.as_str())
            .collect();
        self.snapshots
            .values()
            .filter(|rec| !referenced.contains(rec.snapshot_id.as_str()))
            .collect()
    }

    pub fn build_restore_plan(
        &self,
        connected_devices: &BTreeMap<String, HardwareIdentity>,
        raw_blobs: &BTreeMap<String, Vec<u8>>,
        policy: RestorePolicy,
        max_chunk_bytes: usize,
    ) -> Result<RestorePlan, SyxSpecError> {
        if max_chunk_bytes == 0 {
            return Err(SyxSpecError::BudgetExceeded(
                "恢复分块字节上限必须大于零".to_string(),
            ));
        }
        let mut ordered: Vec<&ProjectSynthBinding> = self
            .bindings
            .values()
            .filter(|b| b.restore_on_open)
            .collect();
        ordered.sort_by(|a, b| {
            a.priority
                .cmp(&b.priority)
                .then_with(|| a.key.track_id.cmp(&b.key.track_id))
                .then_with(|| a.key.slot_index.cmp(&b.key.slot_index))
        });

        let mut steps = Vec::new();
        let mut skipped = Vec::new();
        let mut total_bytes: usize = 0;
        let mut total_chunks: usize = 0;

        for binding in ordered {
            let outcome = self.evaluate_binding_restore(
                binding,
                connected_devices,
                raw_blobs,
                policy,
                max_chunk_bytes,
            );
            match outcome {
                Ok(step) => {
                    total_bytes = total_bytes.saturating_add(step.byte_len);
                    total_chunks = total_chunks.saturating_add(step.chunk_count);
                    steps.push(step);
                }
                Err(err) => {
                    if policy == RestorePolicy::BestEffortSkipMismatched {
                        skipped.push(RestoreSkippedBinding {
                            key: binding.key.clone(),
                            snapshot_id: binding.snapshot_id.clone(),
                            reason: err.to_string(),
                        });
                    } else {
                        return Err(err);
                    }
                }
            }
        }

        Ok(RestorePlan {
            project_id: self.project_id.clone(),
            steps,
            skipped,
            total_bytes,
            total_chunks,
            manifest_fingerprint: self.deterministic_fingerprint(),
        })
    }

    fn evaluate_binding_restore(
        &self,
        binding: &ProjectSynthBinding,
        connected_devices: &BTreeMap<String, HardwareIdentity>,
        raw_blobs: &BTreeMap<String, Vec<u8>>,
        policy: RestorePolicy,
        max_chunk_bytes: usize,
    ) -> Result<RestorePlanStep, SyxSpecError> {
        let Some(snapshot) = self.snapshots.get(&binding.snapshot_id) else {
            return Err(SyxSpecError::SnapshotNotFound(binding.snapshot_id.clone()));
        };
        let Some(device) = connected_devices.get(&binding.key.track_id) else {
            return Err(SyxSpecError::ConnectedDeviceMissing(
                binding.key.track_id.clone(),
            ));
        };
        device.validate()?;

        if device.manufacturer != snapshot.identity.manufacturer {
            return Err(SyxSpecError::ManufacturerMismatch {
                snapshot_id: snapshot.snapshot_id.clone(),
                expected: snapshot.identity.manufacturer.hex_label(),
                actual: device.manufacturer.hex_label(),
            });
        }
        if let Some(expected_family) = snapshot.identity.family_id
            && device.family_id != Some(expected_family)
        {
            return Err(SyxSpecError::FamilyMismatch {
                snapshot_id: snapshot.snapshot_id.clone(),
                expected: expected_family,
                actual: device.family_id.unwrap_or(0),
            });
        }
        if let Some(expected_model) = snapshot.identity.model_id
            && device.model_id != Some(expected_model)
        {
            return Err(SyxSpecError::ModelMismatch {
                snapshot_id: snapshot.snapshot_id.clone(),
                expected: expected_model,
                actual: device.model_id.unwrap_or(0),
            });
        }

        let remapped_device_id = device.device_id != snapshot.identity.device_id;
        if remapped_device_id && policy == RestorePolicy::StrictMatch {
            return Err(SyxSpecError::DeviceIdMismatch {
                snapshot_id: snapshot.snapshot_id.clone(),
                expected: snapshot.identity.device_id,
                actual: device.device_id,
            });
        }

        let Some(raw) = raw_blobs.get(&snapshot.snapshot_id) else {
            return Err(SyxSpecError::SnapshotNotFound(format!(
                "{}（缺少原始字节数据）",
                snapshot.snapshot_id
            )));
        };
        snapshot.verify_against_raw(raw, DEFAULT_MAX_MESSAGES_PER_BLOB, self.max_message_bytes)?;

        let byte_len = raw.len();
        let chunk_count = byte_len.div_ceil(max_chunk_bytes);

        Ok(RestorePlanStep {
            key: binding.key.clone(),
            snapshot_id: snapshot.snapshot_id.clone(),
            midi_channel: binding.midi_channel,
            target_address: binding.target_address,
            source_device_id: snapshot.identity.device_id,
            target_device_id: device.device_id,
            remapped_device_id,
            byte_len,
            chunk_count,
            priority: binding.priority,
        })
    }

    pub fn diff_manifests(&self, other: &Self) -> ManifestDiff {
        let mut added_snapshots = BTreeSet::new();
        let mut removed_snapshots = BTreeSet::new();
        let mut modified_snapshots = BTreeSet::new();

        for (id, rec) in &self.snapshots {
            if !other.snapshots.contains_key(id) {
                removed_snapshots.insert(id.clone());
            } else if other.snapshots.get(id) != Some(rec) {
                modified_snapshots.insert(id.clone());
            }
        }
        for id in other.snapshots.keys() {
            if !self.snapshots.contains_key(id) {
                added_snapshots.insert(id.clone());
            }
        }

        let mut added_bindings = BTreeSet::new();
        let mut removed_bindings = BTreeSet::new();
        let mut modified_bindings = BTreeSet::new();

        for (key, binding) in &self.bindings {
            if !other.bindings.contains_key(key) {
                removed_bindings.insert(key.clone());
            } else if other.bindings.get(key) != Some(binding) {
                modified_bindings.insert(key.clone());
            }
        }
        for key in other.bindings.keys() {
            if !self.bindings.contains_key(key) {
                added_bindings.insert(key.clone());
            }
        }

        ManifestDiff {
            added_snapshots,
            removed_snapshots,
            modified_snapshots,
            added_bindings,
            removed_bindings,
            modified_bindings,
        }
    }

    pub fn deterministic_fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_update(hash, self.project_id.as_bytes());
        for (id, rec) in &self.snapshots {
            hash = fnv1a_update(hash, &[0x01]);
            hash = fnv1a_update(hash, id.as_bytes());
            hash = fnv1a_update(hash, &rec.identity.manufacturer.as_bytes());
            hash = fnv1a_update(hash, &[rec.identity.device_id]);
            hash = fnv1a_update(hash, &rec.fnv1a_checksum.to_le_bytes());
            hash = fnv1a_update(hash, &rec.raw_byte_len.to_le_bytes());
        }
        for (key, binding) in &self.bindings {
            hash = fnv1a_update(hash, &[0x02]);
            hash = fnv1a_update(hash, key.track_id.as_bytes());
            hash = fnv1a_update(hash, &[key.slot_index, binding.midi_channel]);
            hash = fnv1a_update(hash, binding.snapshot_id.as_bytes());
            hash = fnv1a_update(
                hash,
                &[
                    binding.target_address.bank_msb,
                    binding.target_address.bank_lsb,
                    binding.target_address.program,
                ],
            );
            hash = fnv1a_update(hash, &binding.priority.to_le_bytes());
            hash = fnv1a_update(hash, &[u8::from(binding.restore_on_open)]);
        }
        hash
    }

    pub fn verify_invariants(&self) -> Result<(), SyxSpecError> {
        if self.snapshots.len() > self.max_snapshots {
            return Err(SyxSpecError::BudgetExceeded(
                "当前快照数量超过清单上限".to_string(),
            ));
        }
        if self.bindings.len() > self.max_bindings {
            return Err(SyxSpecError::BudgetExceeded(
                "当前工程绑定数量超过清单上限".to_string(),
            ));
        }
        for (id, rec) in &self.snapshots {
            if id != &rec.snapshot_id {
                return Err(SyxSpecError::InvalidFraming(format!(
                    "快照索引键 {id} 与记录编号 {} 不一致",
                    rec.snapshot_id
                )));
            }
            rec.identity.validate()?;
        }
        for (key, binding) in &self.bindings {
            if key != &binding.key {
                return Err(SyxSpecError::InvalidFraming(format!(
                    "绑定索引键 {}:{} 与记录键不一致",
                    key.track_id, key.slot_index
                )));
            }
            binding.validate()?;
            if !self.snapshots.contains_key(&binding.snapshot_id) {
                return Err(SyxSpecError::SnapshotNotFound(binding.snapshot_id.clone()));
            }
        }
        Ok(())
    }
}

pub fn build_syx_message(
    manufacturer: ManufacturerId,
    body: &[u8],
) -> Result<Vec<u8>, SyxSpecError> {
    let mfr_bytes = manufacturer.as_bytes();
    for (idx, &byte) in body.iter().enumerate() {
        if byte > DATA_BYTE_MAX {
            return Err(SyxSpecError::DataByteOutOfRange {
                offset: 1 + mfr_bytes.len() + idx,
                value: byte,
            });
        }
    }
    let mut out = Vec::with_capacity(2 + mfr_bytes.len() + body.len());
    out.push(SYX_START_BYTE);
    out.extend_from_slice(&mfr_bytes);
    out.extend_from_slice(body);
    out.push(SYX_END_BYTE);
    Ok(out)
}

pub fn parse_syx_stream(
    raw: &[u8],
    max_messages: usize,
    max_message_bytes: usize,
) -> Result<Vec<ParsedSyxMessage>, SyxSpecError> {
    if raw.is_empty() {
        return Err(SyxSpecError::EmptyInput);
    }
    if max_messages == 0 || max_message_bytes < 4 {
        return Err(SyxSpecError::BudgetExceeded("解析上限配置无效".to_string()));
    }

    let mut messages = Vec::new();
    let mut pos: usize = 0;

    while pos < raw.len() {
        if raw[pos] != SYX_START_BYTE {
            return Err(SyxSpecError::InvalidFraming(format!(
                "偏移 {pos} 处缺少起始字节 0xF0，实际为 0x{:02X}",
                raw[pos]
            )));
        }
        if messages.len() >= max_messages {
            return Err(SyxSpecError::BudgetExceeded(format!(
                "单次流解析消息数超过上限 {max_messages}"
            )));
        }

        let msg_start = pos;
        pos += 1;
        let mut end_idx: Option<usize> = None;

        while pos < raw.len() {
            let b = raw[pos];
            if b == SYX_END_BYTE {
                end_idx = Some(pos);
                pos += 1;
                break;
            }
            if b == SYX_START_BYTE {
                return Err(SyxSpecError::InvalidFraming(format!(
                    "偏移 {pos} 处出现未闭合的嵌套起始字节 0xF0"
                )));
            }
            if b > DATA_BYTE_MAX {
                return Err(SyxSpecError::DataByteOutOfRange {
                    offset: pos,
                    value: b,
                });
            }
            if pos - msg_start + 1 > max_message_bytes {
                return Err(SyxSpecError::BudgetExceeded(format!(
                    "单条系统专有消息超过字节上限 {max_message_bytes}"
                )));
            }
            pos += 1;
        }

        let Some(msg_end) = end_idx else {
            return Err(SyxSpecError::InvalidFraming(format!(
                "始于偏移 {msg_start} 的系统专有消息缺少结束字节 0xF7"
            )));
        };

        let raw_slice = &raw[msg_start..=msg_end];
        if raw_slice.len() > max_message_bytes {
            return Err(SyxSpecError::BudgetExceeded(format!(
                "单条系统专有消息长度 {} 超过字节上限 {max_message_bytes}",
                raw_slice.len()
            )));
        }

        let payload = &raw[msg_start + 1..msg_end];
        let (manufacturer, mfr_len) = ManufacturerId::parse_from_payload(payload)?;
        let body = payload[mfr_len..].to_vec();

        messages.push(ParsedSyxMessage {
            manufacturer,
            body,
            raw_len: raw_slice.len(),
            checksum: fnv1a_64(raw_slice),
        });
    }

    Ok(messages)
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    fnv1a_update(FNV1A_OFFSET_BASIS, bytes)
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
