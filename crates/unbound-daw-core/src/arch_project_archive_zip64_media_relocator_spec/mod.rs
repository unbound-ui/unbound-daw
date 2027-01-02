use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const SIG_LOCAL_FILE_HEADER: u32 = 0x0403_4B50;
const SIG_DATA_DESCRIPTOR: u32 = 0x0807_4B50;
const SIG_CENTRAL_DIR_HEADER: u32 = 0x0201_4B50;
const SIG_ZIP64_EOCD: u32 = 0x0606_4B50;
const SIG_ZIP64_EOCD_LOCATOR: u32 = 0x0706_4B50;
const SIG_EOCD: u32 = 0x0605_4B50;

const EXTRA_ID_ZIP64: u16 = 0x0001;
const VERSION_MADE_BY_UNIX_ZIP64: u16 = (3 << 8) | 45;
const VERSION_NEEDED_ZIP32: u16 = 20;
const VERSION_NEEDED_ZIP64: u16 = 45;

const GPBF_DATA_DESCRIPTOR: u16 = 0x0008;
const GPBF_UTF8_ENCODING: u16 = 0x0800;

const ZIP32_U16_SENTINEL: u16 = 0xFFFF;
const ZIP32_U32_SENTINEL: u32 = 0xFFFF_FFFF;
const ZIP32_MAX_U32_VALUE: u64 = 0xFFFF_FFFF;
const ZIP32_MAX_ENTRIES_VALUE: u64 = 0xFFFF;

const LOCAL_FILE_HEADER_FIXED_LEN: u64 = 30;
const CENTRAL_DIR_HEADER_FIXED_LEN: u64 = 46;
const DATA_DESCRIPTOR_ZIP32_LEN: u64 = 16;
const DATA_DESCRIPTOR_ZIP64_LEN: u64 = 24;
const ZIP64_EOCD_FIXED_LEN: u64 = 56;
const ZIP64_EOCD_RECORD_BODY_LEN: u64 = 44;
const ZIP64_EOCD_LOCATOR_LEN: u64 = 20;
const CLASSIC_EOCD_FIXED_LEN: u64 = 22;

const MAX_ARCHIVE_PATH_BYTES: usize = 512;
const MIN_VOLUME_BUDGET_BYTES: u64 = 65_536;
const DEFAULT_MAX_ARCHIVE_ENTRIES: u64 = 500_000;
const DEFAULT_STORE_THRESHOLD_BYTES: u64 = 16 * 1024 * 1024;

const FNV1A_64_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01B3;
const CRC32_IEEE_POLY: u32 = 0xEDB8_8320;

const SCORE_EXACT_FNV64: u32 = 600;
const SCORE_EXACT_CRC32: u32 = 450;
const SCORE_EXACT_BYTE_SIZE: u32 = 160;
const SCORE_EXACT_AUDIO_SIGNATURE: u32 = 220;
const SCORE_RELATIVE_SUFFIX: u32 = 120;
const SCORE_EXACT_FILENAME: u32 = 90;
const SCORE_STEM_MATCH: u32 = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveRelocatorError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidArchivePath {
        path: String,
        reason: String,
    },
    PathTraversalRejected {
        path: String,
    },
    DuplicateArchiveEntry {
        archive_path: String,
    },
    InvalidDosTimestamp {
        detail: String,
    },
    StreamStateViolation {
        current: String,
        required: String,
    },
    EntrySizeMismatch {
        archive_path: String,
        declared: u64,
        actual: u64,
    },
    CrcMismatch {
        archive_path: String,
        required_crc: u32,
        actual_crc: u32,
    },
    Zip64LimitExceeded {
        detail: String,
    },
    VolumeBudgetTooSmall {
        budget: u64,
        minimum: u64,
    },
    InvalidZip64Structure {
        offset: u64,
        detail: String,
    },
    UnsupportedCompression {
        method: u16,
    },
    InvalidRelocationRule {
        rule_id: String,
        detail: String,
    },
    MediaLinkNotFound {
        link_id: String,
    },
    RepairPlanBlocked {
        link_id: String,
        detail: String,
    },
    IntegrityDigestMismatch {
        detail: String,
    },
}

impl fmt::Display for ArchiveRelocatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段“{}”不能为空标识", field)
            }
            Self::InvalidArchivePath { path, reason } => {
                write!(f, "归档路径“{}”非法：{}", path, reason)
            }
            Self::PathTraversalRejected { path } => {
                write!(f, "归档路径“{}”包含越界目录遍历，已拒绝封装", path)
            }
            Self::DuplicateArchiveEntry { archive_path } => {
                write!(f, "归档内已存在重复条目路径“{}”", archive_path)
            }
            Self::InvalidDosTimestamp { detail } => {
                write!(f, "归档时间戳不符合 DOS 格式规范：{}", detail)
            }
            Self::StreamStateViolation { current, required } => {
                write!(
                    f,
                    "ZIP64 流式封装状态冲突：当前为“{}”，要求处于“{}”",
                    current, required
                )
            }
            Self::EntrySizeMismatch {
                archive_path,
                declared,
                actual,
            } => {
                write!(
                    f,
                    "归档条目“{}”字节数不一致：声明 {} 字节，实测 {} 字节",
                    archive_path, declared, actual
                )
            }
            Self::CrcMismatch {
                archive_path,
                required_crc,
                actual_crc,
            } => {
                write!(
                    f,
                    "归档条目“{}”CRC32 校验失败：基准 0x{:08X}，实测 0x{:08X}",
                    archive_path, required_crc, actual_crc
                )
            }
            Self::Zip64LimitExceeded { detail } => {
                write!(f, "超出 ZIP64 归档容量或配置上限：{}", detail)
            }
            Self::VolumeBudgetTooSmall { budget, minimum } => {
                write!(
                    f,
                    "分卷体积上限 {} 字节过小，最低不得低于 {} 字节",
                    budget, minimum
                )
            }
            Self::InvalidZip64Structure { offset, detail } => {
                write!(
                    f,
                    "ZIP64 二进制结构在偏移 {} 处校验失败：{}",
                    offset, detail
                )
            }
            Self::UnsupportedCompression { method } => {
                write!(f, "不支持的 ZIP 压缩算法编号：{}", method)
            }
            Self::InvalidRelocationRule { rule_id, detail } => {
                write!(f, "路径重定位规则“{}”配置无效：{}", rule_id, detail)
            }
            Self::MediaLinkNotFound { link_id } => {
                write!(f, "未找到编号为“{}”的外部媒体引用记录", link_id)
            }
            Self::RepairPlanBlocked { link_id, detail } => {
                write!(f, "媒体断链“{}”修复受阻：{}", link_id, detail)
            }
            Self::IntegrityDigestMismatch { detail } => {
                write!(f, "归档清单完整性摘要校验失败：{}", detail)
            }
        }
    }
}

impl Error for ArchiveRelocatorError {}

pub type ArchiveRelocatorResult<T> = Result<T, ArchiveRelocatorError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crc32Hasher {
    state: u32,
}

impl Crc32Hasher {
    pub fn new() -> Self {
        Self { state: 0xFFFF_FFFF }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        let mut crc = self.state;
        for &byte in bytes {
            crc ^= u32::from(byte);
            let mut bit = 0u8;
            while bit < 8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (CRC32_IEEE_POLY & mask);
                bit += 1;
            }
        }
        self.state = crc;
    }

    pub fn finalize(self) -> u32 {
        !self.state
    }
}

impl Default for Crc32Hasher {
    fn default() -> Self {
        Self::new()
    }
}

pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut hasher = Crc32Hasher::new();
    hasher.update(bytes);
    hasher.finalize()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fnv1a64Hasher {
    state: u64,
}

impl Fnv1a64Hasher {
    pub fn new() -> Self {
        Self {
            state: FNV1A_64_OFFSET_BASIS,
        }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        let mut hash = self.state;
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV1A_64_PRIME);
        }
        self.state = hash;
    }

    pub fn update_u64(&mut self, value: u64) {
        self.update(&value.to_le_bytes());
    }

    pub fn update_u32(&mut self, value: u32) {
        self.update(&value.to_le_bytes());
    }

    pub fn update_str(&mut self, text: &str) {
        self.update_u64(text.len() as u64);
        self.update(text.as_bytes());
    }

    pub fn finalize(self) -> u64 {
        self.state
    }
}

impl Default for Fnv1a64Hasher {
    fn default() -> Self {
        Self::new()
    }
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hasher = Fnv1a64Hasher::new();
    hasher.update(bytes);
    hasher.finalize()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DosDateTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl DosDateTime {
    pub fn new(
        year: u16,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
    ) -> ArchiveRelocatorResult<Self> {
        if !(1980..=2107).contains(&year) {
            return Err(ArchiveRelocatorError::InvalidDosTimestamp {
                detail: format!("年份 {} 超出 1980..=2107 范围", year),
            });
        }
        if !(1..=12).contains(&month) {
            return Err(ArchiveRelocatorError::InvalidDosTimestamp {
                detail: format!("月份 {} 超出 1..=12 范围", month),
            });
        }
        let max_day = days_in_month(year, month);
        if day == 0 || day > max_day {
            return Err(ArchiveRelocatorError::InvalidDosTimestamp {
                detail: format!(
                    "日期 {} 超出 {} 年 {} 月有效天数 {}",
                    day, year, month, max_day
                ),
            });
        }
        if hour > 23 || minute > 59 || second > 59 {
            return Err(ArchiveRelocatorError::InvalidDosTimestamp {
                detail: format!(
                    "时分秒 {:02}:{:02}:{:02} 超出合法区间",
                    hour, minute, second
                ),
            });
        }
        Ok(Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
        })
    }

    pub fn pack(self) -> (u16, u16) {
        let time = (u16::from(self.hour) << 11)
            | (u16::from(self.minute) << 5)
            | u16::from(self.second / 2);
        let date = ((self.year - 1980) << 9) | (u16::from(self.month) << 5) | u16::from(self.day);
        (time, date)
    }

    pub fn unpack(dos_time: u16, dos_date: u16) -> ArchiveRelocatorResult<Self> {
        let hour = ((dos_time >> 11) & 0x1F) as u8;
        let minute = ((dos_time >> 5) & 0x3F) as u8;
        let second = ((dos_time & 0x1F) * 2) as u8;
        let year = 1980 + ((dos_date >> 9) & 0x7F);
        let month = ((dos_date >> 5) & 0x0F) as u8;
        let day = (dos_date & 0x1F) as u8;
        Self::new(year, month, day, hour, minute, second)
    }
}

impl Default for DosDateTime {
    fn default() -> Self {
        Self {
            year: 2026,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
        }
    }
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
            if leap { 29 } else { 28 }
        }
        _ => 0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompressionMethod {
    Store,
    Deflate,
}

impl CompressionMethod {
    pub fn zip_code(self) -> u16 {
        match self {
            Self::Store => 0,
            Self::Deflate => 8,
        }
    }

    pub fn from_zip_code(code: u16) -> ArchiveRelocatorResult<Self> {
        match code {
            0 => Ok(Self::Store),
            8 => Ok(Self::Deflate),
            other => Err(ArchiveRelocatorError::UnsupportedCompression { method: other }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MediaAssetKind {
    ProjectDocument,
    AudioWave,
    AudioFlac,
    AudioCompressed,
    MidiSequence,
    ImpulseResponse,
    SamplerBank,
    VideoClip,
    PluginPreset,
    AutomationSnapshot,
    OtherBinary,
}

impl MediaAssetKind {
    pub fn archive_subdir(self) -> &'static str {
        match self {
            Self::ProjectDocument => "project",
            Self::AudioWave | Self::AudioFlac | Self::AudioCompressed => "audio",
            Self::MidiSequence => "midi",
            Self::ImpulseResponse => "ir",
            Self::SamplerBank => "samples",
            Self::VideoClip => "video",
            Self::PluginPreset => "presets",
            Self::AutomationSnapshot => "automation",
            Self::OtherBinary => "misc",
        }
    }

    pub fn is_already_compressed(self) -> bool {
        matches!(
            self,
            Self::AudioFlac | Self::AudioCompressed | Self::VideoClip
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompressionPolicy {
    pub store_raw_media_above_bytes: u64,
    pub compress_project_metadata: bool,
}

impl Default for CompressionPolicy {
    fn default() -> Self {
        Self {
            store_raw_media_above_bytes: DEFAULT_STORE_THRESHOLD_BYTES,
            compress_project_metadata: true,
        }
    }
}

impl CompressionPolicy {
    pub fn select_method(self, kind: MediaAssetKind, estimated_bytes: u64) -> CompressionMethod {
        if kind.is_already_compressed() {
            return CompressionMethod::Store;
        }
        match kind {
            MediaAssetKind::ProjectDocument
            | MediaAssetKind::MidiSequence
            | MediaAssetKind::PluginPreset
            | MediaAssetKind::AutomationSnapshot => {
                if self.compress_project_metadata {
                    CompressionMethod::Deflate
                } else {
                    CompressionMethod::Store
                }
            }
            MediaAssetKind::AudioWave
            | MediaAssetKind::ImpulseResponse
            | MediaAssetKind::SamplerBank
            | MediaAssetKind::OtherBinary => {
                if estimated_bytes >= self.store_raw_media_above_bytes {
                    CompressionMethod::Store
                } else {
                    CompressionMethod::Deflate
                }
            }
            MediaAssetKind::AudioFlac
            | MediaAssetKind::AudioCompressed
            | MediaAssetKind::VideoClip => CompressionMethod::Store,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Zip64TriggerReason {
    EntryUncompressedExceeds4GiB,
    EntryCompressedExceeds4GiB,
    LocalHeaderOffsetExceeds4GiB,
    CentralDirectorySizeExceeds4GiB,
    CentralDirectoryOffsetExceeds4GiB,
    EntryCountExceeds65535,
    PolicyForcedZip64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zip64StreamConfig {
    pub force_zip64: bool,
    pub use_data_descriptor: bool,
    pub max_volume_bytes: Option<u64>,
    pub max_entries: u64,
    pub compression_policy: CompressionPolicy,
    pub default_dos_time: DosDateTime,
}

impl Default for Zip64StreamConfig {
    fn default() -> Self {
        Self {
            force_zip64: false,
            use_data_descriptor: true,
            max_volume_bytes: None,
            max_entries: DEFAULT_MAX_ARCHIVE_ENTRIES,
            compression_policy: CompressionPolicy::default(),
            default_dos_time: DosDateTime::default(),
        }
    }
}

impl Zip64StreamConfig {
    pub fn validate(&self) -> ArchiveRelocatorResult<()> {
        if self.max_entries == 0 {
            return Err(ArchiveRelocatorError::Zip64LimitExceeded {
                detail: String::from("归档允许的最大条目数必须大于 0"),
            });
        }
        if let Some(budget) = self.max_volume_bytes {
            if budget < MIN_VOLUME_BUDGET_BYTES {
                return Err(ArchiveRelocatorError::VolumeBudgetTooSmall {
                    budget,
                    minimum: MIN_VOLUME_BUDGET_BYTES,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveStreamState {
    Idle,
    WritingEntry,
    FinalizingCentralDirectory,
    Sealed,
}

impl ArchiveStreamState {
    fn label(self) -> &'static str {
        match self {
            Self::Idle => "空闲待写",
            Self::WritingEntry => "条目流式写入中",
            Self::FinalizingCentralDirectory => "中央目录封装中",
            Self::Sealed => "已封口完成",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveEntrySpec {
    pub archive_path: String,
    pub asset_kind: MediaAssetKind,
    pub declared_uncompressed_size: Option<u64>,
    pub compression: Option<CompressionMethod>,
    pub dos_time: Option<DosDateTime>,
    pub force_zip64: bool,
}

impl ArchiveEntrySpec {
    pub fn new(archive_path: impl Into<String>, asset_kind: MediaAssetKind) -> Self {
        Self {
            archive_path: archive_path.into(),
            asset_kind,
            declared_uncompressed_size: None,
            compression: None,
            dos_time: None,
            force_zip64: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CentralDirectoryEntryMeta {
    pub entry_index: u64,
    pub archive_path: String,
    pub asset_kind: MediaAssetKind,
    pub compression: CompressionMethod,
    pub general_purpose_flags: u16,
    pub dos_time: DosDateTime,
    pub crc32: u32,
    pub compressed_size: u64,
    pub uncompressed_size: u64,
    pub local_header_offset: u64,
    pub local_header_bytes: u64,
    pub data_descriptor_bytes: u64,
    pub uses_zip64_entry: bool,
    pub volume_index: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VolumeSegmentSummary {
    pub volume_index: u32,
    pub start_offset: u64,
    pub byte_length: u64,
    pub entry_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zip64ArchiveSummary {
    pub entry_count: u64,
    pub total_uncompressed_bytes: u64,
    pub total_compressed_bytes: u64,
    pub central_directory_offset: u64,
    pub central_directory_size: u64,
    pub total_archive_bytes: u64,
    pub is_zip64: bool,
    pub zip64_triggers: BTreeSet<Zip64TriggerReason>,
    pub volumes: Vec<VolumeSegmentSummary>,
    pub entries: Vec<CentralDirectoryEntryMeta>,
    pub manifest_fnv64: u64,
    pub has_virtual_spans: bool,
}

#[derive(Debug, Clone)]
struct ActiveEntryState {
    entry_index: u64,
    archive_path: String,
    asset_kind: MediaAssetKind,
    compression: CompressionMethod,
    general_purpose_flags: u16,
    dos_time: DosDateTime,
    declared_uncompressed_size: Option<u64>,
    local_header_offset: u64,
    local_header_bytes: u64,
    uses_zip64_local: bool,
    use_data_descriptor: bool,
    crc_hasher: Crc32Hasher,
    virtual_crc_override: Option<u32>,
    uncompressed_written: u64,
    compressed_written: u64,
    volume_index: u32,
}

#[derive(Debug, Clone)]
pub struct Zip64StreamLedger {
    config: Zip64StreamConfig,
    state: ArchiveStreamState,
    encoded_bytes: Vec<u8>,
    logical_cursor: u64,
    has_virtual_spans: bool,
    seen_paths: BTreeSet<String>,
    entries: Vec<CentralDirectoryEntryMeta>,
    triggers: BTreeSet<Zip64TriggerReason>,
    active: Option<ActiveEntryState>,
    current_volume_index: u32,
    current_volume_start: u64,
    current_volume_entries: u64,
    completed_volumes: Vec<VolumeSegmentSummary>,
    summary: Option<Zip64ArchiveSummary>,
}

impl Zip64StreamLedger {
    pub fn new(config: Zip64StreamConfig) -> ArchiveRelocatorResult<Self> {
        config.validate()?;
        let mut triggers = BTreeSet::new();
        if config.force_zip64 {
            triggers.insert(Zip64TriggerReason::PolicyForcedZip64);
        }
        Ok(Self {
            config,
            state: ArchiveStreamState::Idle,
            encoded_bytes: Vec::new(),
            logical_cursor: 0,
            has_virtual_spans: false,
            seen_paths: BTreeSet::new(),
            entries: Vec::new(),
            triggers,
            active: None,
            current_volume_index: 0,
            current_volume_start: 0,
            current_volume_entries: 0,
            completed_volumes: Vec::new(),
            summary: None,
        })
    }

    pub fn state(&self) -> ArchiveStreamState {
        self.state
    }

    pub fn logical_cursor(&self) -> u64 {
        self.logical_cursor
    }

    pub fn encoded_bytes(&self) -> &[u8] {
        &self.encoded_bytes
    }

    pub fn summary(&self) -> Option<&Zip64ArchiveSummary> {
        self.summary.as_ref()
    }

    pub fn begin_entry(&mut self, spec: ArchiveEntrySpec) -> ArchiveRelocatorResult<u64> {
        if self.state != ArchiveStreamState::Idle {
            return Err(ArchiveRelocatorError::StreamStateViolation {
                current: String::from(self.state.label()),
                required: String::from(ArchiveStreamState::Idle.label()),
            });
        }
        if (self.entries.len() as u64) >= self.config.max_entries {
            return Err(ArchiveRelocatorError::Zip64LimitExceeded {
                detail: format!("条目数量已达到配置上限 {}", self.config.max_entries),
            });
        }
        let clean_path = sanitize_archive_relative_path(&spec.archive_path)?;
        if self.seen_paths.contains(&clean_path) {
            return Err(ArchiveRelocatorError::DuplicateArchiveEntry {
                archive_path: clean_path,
            });
        }

        let estimated = match spec.declared_uncompressed_size {
            Some(v) => v,
            None => 0,
        };
        let compression = match spec.compression {
            Some(method) => method,
            None => self
                .config
                .compression_policy
                .select_method(spec.asset_kind, estimated),
        };
        let dos_time = match spec.dos_time {
            Some(v) => v,
            None => self.config.default_dos_time,
        };
        let use_data_descriptor =
            self.config.use_data_descriptor || spec.declared_uncompressed_size.is_none();

        let entry_declared_zip64 = spec
            .declared_uncompressed_size
            .is_some_and(|size| size >= ZIP32_MAX_U32_VALUE);
        let offset_zip64 = self.logical_cursor >= ZIP32_MAX_U32_VALUE;
        let uses_zip64_local =
            self.config.force_zip64 || spec.force_zip64 || entry_declared_zip64 || offset_zip64;

        if entry_declared_zip64 {
            self.triggers
                .insert(Zip64TriggerReason::EntryUncompressedExceeds4GiB);
        }
        if offset_zip64 {
            self.triggers
                .insert(Zip64TriggerReason::LocalHeaderOffsetExceeds4GiB);
        }
        if spec.force_zip64 {
            self.triggers.insert(Zip64TriggerReason::PolicyForcedZip64);
        }

        let mut flags = GPBF_UTF8_ENCODING;
        if use_data_descriptor {
            flags |= GPBF_DATA_DESCRIPTOR;
        }

        let local_header = encode_local_file_header(
            &clean_path,
            compression,
            flags,
            dos_time,
            0,
            if use_data_descriptor { 0 } else { estimated },
            if use_data_descriptor { 0 } else { estimated },
            uses_zip64_local,
        );
        let local_header_len = local_header.len() as u64;

        if let Some(budget) = self.config.max_volume_bytes {
            let current_vol_used = self
                .logical_cursor
                .saturating_sub(self.current_volume_start);
            let projected_addition = local_header_len.saturating_add(estimated);
            if current_vol_used > 0 && current_vol_used.saturating_add(projected_addition) > budget
            {
                self.completed_volumes.push(VolumeSegmentSummary {
                    volume_index: self.current_volume_index,
                    start_offset: self.current_volume_start,
                    byte_length: current_vol_used,
                    entry_count: self.current_volume_entries,
                });
                self.current_volume_index = self.current_volume_index.saturating_add(1);
                self.current_volume_start = self.logical_cursor;
                self.current_volume_entries = 0;
            }
        }

        let local_header_offset = self.logical_cursor;
        if !self.has_virtual_spans {
            self.encoded_bytes.extend_from_slice(&local_header);
        }
        self.logical_cursor = self
            .logical_cursor
            .checked_add(local_header_len)
            .ok_or_else(|| ArchiveRelocatorError::Zip64LimitExceeded {
                detail: String::from("归档偏移量发生 u64 溢出"),
            })?;

        self.seen_paths.insert(clean_path.clone());
        let entry_index = self.entries.len() as u64;
        self.active = Some(ActiveEntryState {
            entry_index,
            archive_path: clean_path,
            asset_kind: spec.asset_kind,
            compression,
            general_purpose_flags: flags,
            dos_time,
            declared_uncompressed_size: spec.declared_uncompressed_size,
            local_header_offset,
            local_header_bytes: local_header_len,
            uses_zip64_local,
            use_data_descriptor,
            crc_hasher: Crc32Hasher::new(),
            virtual_crc_override: None,
            uncompressed_written: 0,
            compressed_written: 0,
            volume_index: self.current_volume_index,
        });
        self.state = ArchiveStreamState::WritingEntry;
        Ok(local_header_offset)
    }

    pub fn write_entry_chunk(
        &mut self,
        uncompressed_chunk: &[u8],
        compressed_chunk: &[u8],
    ) -> ArchiveRelocatorResult<()> {
        if self.state != ArchiveStreamState::WritingEntry {
            return Err(ArchiveRelocatorError::StreamStateViolation {
                current: String::from(self.state.label()),
                required: String::from(ArchiveStreamState::WritingEntry.label()),
            });
        }
        let active = match self.active.as_mut() {
            Some(entry) => entry,
            None => {
                return Err(ArchiveRelocatorError::StreamStateViolation {
                    current: String::from("缺少活动条目上下文"),
                    required: String::from(ArchiveStreamState::WritingEntry.label()),
                });
            }
        };
        if active.compression == CompressionMethod::Store
            && uncompressed_chunk.len() != compressed_chunk.len()
        {
            return Err(ArchiveRelocatorError::EntrySizeMismatch {
                archive_path: active.archive_path.clone(),
                declared: uncompressed_chunk.len() as u64,
                actual: compressed_chunk.len() as u64,
            });
        }
        active.crc_hasher.update(uncompressed_chunk);
        active.uncompressed_written = active
            .uncompressed_written
            .checked_add(uncompressed_chunk.len() as u64)
            .ok_or_else(|| ArchiveRelocatorError::Zip64LimitExceeded {
                detail: String::from("单条目未压缩体积发生 u64 溢出"),
            })?;
        active.compressed_written = active
            .compressed_written
            .checked_add(compressed_chunk.len() as u64)
            .ok_or_else(|| ArchiveRelocatorError::Zip64LimitExceeded {
                detail: String::from("单条目压缩体积发生 u64 溢出"),
            })?;
        if !self.has_virtual_spans {
            self.encoded_bytes.extend_from_slice(compressed_chunk);
        }
        self.logical_cursor = self
            .logical_cursor
            .checked_add(compressed_chunk.len() as u64)
            .ok_or_else(|| ArchiveRelocatorError::Zip64LimitExceeded {
                detail: String::from("归档写入偏移量发生 u64 溢出"),
            })?;
        Ok(())
    }

    pub fn record_virtual_entry_span(
        &mut self,
        uncompressed_bytes: u64,
        compressed_bytes: u64,
        precomputed_crc32: u32,
    ) -> ArchiveRelocatorResult<()> {
        if self.state != ArchiveStreamState::WritingEntry {
            return Err(ArchiveRelocatorError::StreamStateViolation {
                current: String::from(self.state.label()),
                required: String::from(ArchiveStreamState::WritingEntry.label()),
            });
        }
        let active = match self.active.as_mut() {
            Some(entry) => entry,
            None => {
                return Err(ArchiveRelocatorError::StreamStateViolation {
                    current: String::from("缺少活动条目上下文"),
                    required: String::from(ArchiveStreamState::WritingEntry.label()),
                });
            }
        };
        if active.compression == CompressionMethod::Store && uncompressed_bytes != compressed_bytes
        {
            return Err(ArchiveRelocatorError::EntrySizeMismatch {
                archive_path: active.archive_path.clone(),
                declared: uncompressed_bytes,
                actual: compressed_bytes,
            });
        }
        self.has_virtual_spans = true;
        active.uncompressed_written = active
            .uncompressed_written
            .checked_add(uncompressed_bytes)
            .ok_or_else(|| ArchiveRelocatorError::Zip64LimitExceeded {
                detail: String::from("虚拟条目未压缩体积发生 u64 溢出"),
            })?;
        active.compressed_written = active
            .compressed_written
            .checked_add(compressed_bytes)
            .ok_or_else(|| ArchiveRelocatorError::Zip64LimitExceeded {
                detail: String::from("虚拟条目压缩体积发生 u64 溢出"),
            })?;
        active.virtual_crc_override = Some(precomputed_crc32);
        self.logical_cursor = self
            .logical_cursor
            .checked_add(compressed_bytes)
            .ok_or_else(|| ArchiveRelocatorError::Zip64LimitExceeded {
                detail: String::from("虚拟归档偏移量发生 u64 溢出"),
            })?;
        Ok(())
    }

    pub fn finish_entry(&mut self) -> ArchiveRelocatorResult<CentralDirectoryEntryMeta> {
        if self.state != ArchiveStreamState::WritingEntry {
            return Err(ArchiveRelocatorError::StreamStateViolation {
                current: String::from(self.state.label()),
                required: String::from(ArchiveStreamState::WritingEntry.label()),
            });
        }
        let active = match self.active.take() {
            Some(entry) => entry,
            None => {
                return Err(ArchiveRelocatorError::StreamStateViolation {
                    current: String::from("缺少活动条目上下文"),
                    required: String::from(ArchiveStreamState::WritingEntry.label()),
                });
            }
        };
        if let Some(declared) = active.declared_uncompressed_size {
            if declared != active.uncompressed_written {
                return Err(ArchiveRelocatorError::EntrySizeMismatch {
                    archive_path: active.archive_path,
                    declared,
                    actual: active.uncompressed_written,
                });
            }
        }

        let crc32 = match active.virtual_crc_override {
            Some(val) => val,
            None => active.crc_hasher.finalize(),
        };

        let needs_zip64_uncompressed = active.uncompressed_written >= ZIP32_MAX_U32_VALUE;
        let needs_zip64_compressed = active.compressed_written >= ZIP32_MAX_U32_VALUE;
        let needs_zip64_offset = active.local_header_offset >= ZIP32_MAX_U32_VALUE;

        if needs_zip64_uncompressed {
            self.triggers
                .insert(Zip64TriggerReason::EntryUncompressedExceeds4GiB);
        }
        if needs_zip64_compressed {
            self.triggers
                .insert(Zip64TriggerReason::EntryCompressedExceeds4GiB);
        }
        if needs_zip64_offset {
            self.triggers
                .insert(Zip64TriggerReason::LocalHeaderOffsetExceeds4GiB);
        }

        let uses_zip64_entry = active.uses_zip64_local
            || needs_zip64_uncompressed
            || needs_zip64_compressed
            || needs_zip64_offset;

        let data_descriptor_bytes = if active.use_data_descriptor {
            let desc = encode_data_descriptor(
                crc32,
                active.compressed_written,
                active.uncompressed_written,
                uses_zip64_entry,
            );
            let desc_len = desc.len() as u64;
            if !self.has_virtual_spans {
                self.encoded_bytes.extend_from_slice(&desc);
            }
            self.logical_cursor = self.logical_cursor.checked_add(desc_len).ok_or_else(|| {
                ArchiveRelocatorError::Zip64LimitExceeded {
                    detail: String::from("写入数据描述符时偏移量溢出"),
                }
            })?;
            desc_len
        } else {
            if !self.has_virtual_spans {
                patch_local_header_sizes(
                    &mut self.encoded_bytes,
                    active.local_header_offset as usize,
                    crc32,
                    active.compressed_written,
                    active.uncompressed_written,
                    uses_zip64_entry,
                )?;
            }
            0
        };

        let meta = CentralDirectoryEntryMeta {
            entry_index: active.entry_index,
            archive_path: active.archive_path,
            asset_kind: active.asset_kind,
            compression: active.compression,
            general_purpose_flags: active.general_purpose_flags,
            dos_time: active.dos_time,
            crc32,
            compressed_size: active.compressed_written,
            uncompressed_size: active.uncompressed_written,
            local_header_offset: active.local_header_offset,
            local_header_bytes: active.local_header_bytes,
            data_descriptor_bytes,
            uses_zip64_entry,
            volume_index: active.volume_index,
        };

        self.entries.push(meta.clone());
        self.current_volume_entries = self.current_volume_entries.saturating_add(1);
        if (self.entries.len() as u64) >= ZIP32_MAX_ENTRIES_VALUE {
            self.triggers
                .insert(Zip64TriggerReason::EntryCountExceeds65535);
        }
        self.state = ArchiveStreamState::Idle;
        Ok(meta)
    }

    pub fn finalize_archive(
        &mut self,
        archive_comment: &str,
    ) -> ArchiveRelocatorResult<Zip64ArchiveSummary> {
        if self.state != ArchiveStreamState::Idle {
            return Err(ArchiveRelocatorError::StreamStateViolation {
                current: String::from(self.state.label()),
                required: String::from(ArchiveStreamState::Idle.label()),
            });
        }
        if archive_comment.len() > usize::from(ZIP32_U16_SENTINEL) {
            return Err(ArchiveRelocatorError::Zip64LimitExceeded {
                detail: format!(
                    "归档尾部说明长度 {} 字节超出 65535 字节上限",
                    archive_comment.len()
                ),
            });
        }

        self.state = ArchiveStreamState::FinalizingCentralDirectory;
        let cd_offset = self.logical_cursor;
        if cd_offset >= ZIP32_MAX_U32_VALUE {
            self.triggers
                .insert(Zip64TriggerReason::CentralDirectoryOffsetExceeds4GiB);
        }

        let mut cd_bytes_len = 0u64;
        for entry in &self.entries {
            let record = encode_central_directory_header(entry);
            cd_bytes_len = cd_bytes_len
                .checked_add(record.len() as u64)
                .ok_or_else(|| ArchiveRelocatorError::Zip64LimitExceeded {
                    detail: String::from("中央目录长度发生 u64 溢出"),
                })?;
            if !self.has_virtual_spans {
                self.encoded_bytes.extend_from_slice(&record);
            }
        }
        self.logical_cursor = self
            .logical_cursor
            .checked_add(cd_bytes_len)
            .ok_or_else(|| ArchiveRelocatorError::Zip64LimitExceeded {
                detail: String::from("写入中央目录后偏移量发生 u64 溢出"),
            })?;

        if cd_bytes_len >= ZIP32_MAX_U32_VALUE {
            self.triggers
                .insert(Zip64TriggerReason::CentralDirectorySizeExceeds4GiB);
        }
        let entry_count = self.entries.len() as u64;
        if entry_count >= ZIP32_MAX_ENTRIES_VALUE {
            self.triggers
                .insert(Zip64TriggerReason::EntryCountExceeds65535);
        }

        let is_zip64 = !self.triggers.is_empty();
        if is_zip64 {
            let zip64_eocd_offset = self.logical_cursor;
            let zip64_eocd = encode_zip64_eocd(entry_count, cd_bytes_len, cd_offset);
            let zip64_locator = encode_zip64_eocd_locator(zip64_eocd_offset);
            if !self.has_virtual_spans {
                self.encoded_bytes.extend_from_slice(&zip64_eocd);
                self.encoded_bytes.extend_from_slice(&zip64_locator);
            }
            self.logical_cursor = self
                .logical_cursor
                .checked_add(ZIP64_EOCD_FIXED_LEN + ZIP64_EOCD_LOCATOR_LEN)
                .ok_or_else(|| ArchiveRelocatorError::Zip64LimitExceeded {
                    detail: String::from("写入 ZIP64 结尾记录时偏移量溢出"),
                })?;
        }

        let classic_eocd = encode_classic_eocd(
            entry_count,
            cd_bytes_len,
            cd_offset,
            archive_comment.as_bytes(),
        );
        if !self.has_virtual_spans {
            self.encoded_bytes.extend_from_slice(&classic_eocd);
        }
        self.logical_cursor = self
            .logical_cursor
            .checked_add(classic_eocd.len() as u64)
            .ok_or_else(|| ArchiveRelocatorError::Zip64LimitExceeded {
                detail: String::from("写入 EOCD 结尾记录时偏移量溢出"),
            })?;

        let tail_vol_len = self
            .logical_cursor
            .saturating_sub(self.current_volume_start);
        let mut volumes = self.completed_volumes.clone();
        if tail_vol_len > 0 || volumes.is_empty() {
            volumes.push(VolumeSegmentSummary {
                volume_index: self.current_volume_index,
                start_offset: self.current_volume_start,
                byte_length: tail_vol_len,
                entry_count: self.current_volume_entries,
            });
        }

        let mut total_uncompressed_bytes = 0u64;
        let mut total_compressed_bytes = 0u64;
        let mut digest = Fnv1a64Hasher::new();
        digest.update_u64(entry_count);
        digest.update_u64(cd_offset);
        digest.update_u64(cd_bytes_len);
        digest.update_u64(u64::from(is_zip64));
        for entry in &self.entries {
            total_uncompressed_bytes =
                total_uncompressed_bytes.saturating_add(entry.uncompressed_size);
            total_compressed_bytes = total_compressed_bytes.saturating_add(entry.compressed_size);
            digest.update_str(&entry.archive_path);
            digest.update_u32(entry.crc32);
            digest.update_u64(entry.uncompressed_size);
            digest.update_u64(entry.compressed_size);
            digest.update_u64(entry.local_header_offset);
        }

        let summary = Zip64ArchiveSummary {
            entry_count,
            total_uncompressed_bytes,
            total_compressed_bytes,
            central_directory_offset: cd_offset,
            central_directory_size: cd_bytes_len,
            total_archive_bytes: self.logical_cursor,
            is_zip64,
            zip64_triggers: self.triggers.clone(),
            volumes,
            entries: self.entries.clone(),
            manifest_fnv64: digest.finalize(),
            has_virtual_spans: self.has_virtual_spans,
        };
        self.summary = Some(summary.clone());
        self.state = ArchiveStreamState::Sealed;
        Ok(summary)
    }
}

fn encode_local_file_header(
    archive_path: &str,
    compression: CompressionMethod,
    flags: u16,
    dos_time: DosDateTime,
    crc32: u32,
    compressed_size: u64,
    uncompressed_size: u64,
    uses_zip64: bool,
) -> Vec<u8> {
    let name_bytes = archive_path.as_bytes();
    let (time_u16, date_u16) = dos_time.pack();
    let extra = if uses_zip64 {
        let mut buf = Vec::with_capacity(20);
        buf.extend_from_slice(&EXTRA_ID_ZIP64.to_le_bytes());
        buf.extend_from_slice(&16u16.to_le_bytes());
        buf.extend_from_slice(&uncompressed_size.to_le_bytes());
        buf.extend_from_slice(&compressed_size.to_le_bytes());
        buf
    } else {
        Vec::new()
    };

    let version_needed = if uses_zip64 {
        VERSION_NEEDED_ZIP64
    } else {
        VERSION_NEEDED_ZIP32
    };
    let comp_field = if uses_zip64 {
        ZIP32_U32_SENTINEL
    } else {
        compressed_size as u32
    };
    let uncomp_field = if uses_zip64 {
        ZIP32_U32_SENTINEL
    } else {
        uncompressed_size as u32
    };

    let mut out =
        Vec::with_capacity((LOCAL_FILE_HEADER_FIXED_LEN as usize) + name_bytes.len() + extra.len());
    out.extend_from_slice(&SIG_LOCAL_FILE_HEADER.to_le_bytes());
    out.extend_from_slice(&version_needed.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&compression.zip_code().to_le_bytes());
    out.extend_from_slice(&time_u16.to_le_bytes());
    out.extend_from_slice(&date_u16.to_le_bytes());
    out.extend_from_slice(&crc32.to_le_bytes());
    out.extend_from_slice(&comp_field.to_le_bytes());
    out.extend_from_slice(&uncomp_field.to_le_bytes());
    out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
    out.extend_from_slice(&(extra.len() as u16).to_le_bytes());
    out.extend_from_slice(name_bytes);
    out.extend_from_slice(&extra);
    out
}

fn patch_local_header_sizes(
    buffer: &mut [u8],
    header_offset: usize,
    crc32: u32,
    compressed_size: u64,
    uncompressed_size: u64,
    uses_zip64: bool,
) -> ArchiveRelocatorResult<()> {
    let min_end = header_offset.saturating_add(LOCAL_FILE_HEADER_FIXED_LEN as usize);
    if buffer.len() < min_end {
        return Err(ArchiveRelocatorError::InvalidZip64Structure {
            offset: header_offset as u64,
            detail: String::from("回填本地文件头时缓冲区越界"),
        });
    }
    buffer[header_offset + 14..header_offset + 18].copy_from_slice(&crc32.to_le_bytes());
    if uses_zip64 {
        buffer[header_offset + 18..header_offset + 22]
            .copy_from_slice(&ZIP32_U32_SENTINEL.to_le_bytes());
        buffer[header_offset + 22..header_offset + 26]
            .copy_from_slice(&ZIP32_U32_SENTINEL.to_le_bytes());
        let name_len =
            u16::from_le_bytes([buffer[header_offset + 26], buffer[header_offset + 27]]) as usize;
        let extra_len =
            u16::from_le_bytes([buffer[header_offset + 28], buffer[header_offset + 29]]) as usize;
        let extra_start = header_offset + (LOCAL_FILE_HEADER_FIXED_LEN as usize) + name_len;
        if extra_len < 20 || buffer.len() < extra_start + 20 {
            return Err(ArchiveRelocatorError::InvalidZip64Structure {
                offset: extra_start as u64,
                detail: String::from("本地文件头缺少完整 ZIP64 扩展字段空间"),
            });
        }
        buffer[extra_start + 4..extra_start + 12].copy_from_slice(&uncompressed_size.to_le_bytes());
        buffer[extra_start + 12..extra_start + 20].copy_from_slice(&compressed_size.to_le_bytes());
    } else {
        buffer[header_offset + 18..header_offset + 22]
            .copy_from_slice(&(compressed_size as u32).to_le_bytes());
        buffer[header_offset + 22..header_offset + 26]
            .copy_from_slice(&(uncompressed_size as u32).to_le_bytes());
    }
    Ok(())
}

fn encode_data_descriptor(
    crc32: u32,
    compressed_size: u64,
    uncompressed_size: u64,
    uses_zip64: bool,
) -> Vec<u8> {
    if uses_zip64 {
        let mut out = Vec::with_capacity(DATA_DESCRIPTOR_ZIP64_LEN as usize);
        out.extend_from_slice(&SIG_DATA_DESCRIPTOR.to_le_bytes());
        out.extend_from_slice(&crc32.to_le_bytes());
        out.extend_from_slice(&compressed_size.to_le_bytes());
        out.extend_from_slice(&uncompressed_size.to_le_bytes());
        out
    } else {
        let mut out = Vec::with_capacity(DATA_DESCRIPTOR_ZIP32_LEN as usize);
        out.extend_from_slice(&SIG_DATA_DESCRIPTOR.to_le_bytes());
        out.extend_from_slice(&crc32.to_le_bytes());
        out.extend_from_slice(&(compressed_size as u32).to_le_bytes());
        out.extend_from_slice(&(uncompressed_size as u32).to_le_bytes());
        out
    }
}

fn encode_central_directory_header(entry: &CentralDirectoryEntryMeta) -> Vec<u8> {
    let name_bytes = entry.archive_path.as_bytes();
    let (time_u16, date_u16) = entry.dos_time.pack();

    let need_uncomp_z64 = entry.uses_zip64_entry || entry.uncompressed_size >= ZIP32_MAX_U32_VALUE;
    let need_comp_z64 = entry.uses_zip64_entry || entry.compressed_size >= ZIP32_MAX_U32_VALUE;
    let need_offset_z64 =
        entry.uses_zip64_entry || entry.local_header_offset >= ZIP32_MAX_U32_VALUE;

    let mut extra_body = Vec::new();
    if need_uncomp_z64 {
        extra_body.extend_from_slice(&entry.uncompressed_size.to_le_bytes());
    }
    if need_comp_z64 {
        extra_body.extend_from_slice(&entry.compressed_size.to_le_bytes());
    }
    if need_offset_z64 {
        extra_body.extend_from_slice(&entry.local_header_offset.to_le_bytes());
    }

    let extra = if extra_body.is_empty() {
        Vec::new()
    } else {
        let mut buf = Vec::with_capacity(4 + extra_body.len());
        buf.extend_from_slice(&EXTRA_ID_ZIP64.to_le_bytes());
        buf.extend_from_slice(&(extra_body.len() as u16).to_le_bytes());
        buf.extend_from_slice(&extra_body);
        buf
    };

    let version_needed = if extra.is_empty() {
        VERSION_NEEDED_ZIP32
    } else {
        VERSION_NEEDED_ZIP64
    };
    let comp_u32 = if need_comp_z64 {
        ZIP32_U32_SENTINEL
    } else {
        entry.compressed_size as u32
    };
    let uncomp_u32 = if need_uncomp_z64 {
        ZIP32_U32_SENTINEL
    } else {
        entry.uncompressed_size as u32
    };
    let offset_u32 = if need_offset_z64 {
        ZIP32_U32_SENTINEL
    } else {
        entry.local_header_offset as u32
    };

    let mut out = Vec::with_capacity(
        (CENTRAL_DIR_HEADER_FIXED_LEN as usize) + name_bytes.len() + extra.len(),
    );
    out.extend_from_slice(&SIG_CENTRAL_DIR_HEADER.to_le_bytes());
    out.extend_from_slice(&VERSION_MADE_BY_UNIX_ZIP64.to_le_bytes());
    out.extend_from_slice(&version_needed.to_le_bytes());
    out.extend_from_slice(&entry.general_purpose_flags.to_le_bytes());
    out.extend_from_slice(&entry.compression.zip_code().to_le_bytes());
    out.extend_from_slice(&time_u16.to_le_bytes());
    out.extend_from_slice(&date_u16.to_le_bytes());
    out.extend_from_slice(&entry.crc32.to_le_bytes());
    out.extend_from_slice(&comp_u32.to_le_bytes());
    out.extend_from_slice(&uncomp_u32.to_le_bytes());
    out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
    out.extend_from_slice(&(extra.len() as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&offset_u32.to_le_bytes());
    out.extend_from_slice(name_bytes);
    out.extend_from_slice(&extra);
    out
}

fn encode_zip64_eocd(entry_count: u64, cd_size: u64, cd_offset: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(ZIP64_EOCD_FIXED_LEN as usize);
    out.extend_from_slice(&SIG_ZIP64_EOCD.to_le_bytes());
    out.extend_from_slice(&ZIP64_EOCD_RECORD_BODY_LEN.to_le_bytes());
    out.extend_from_slice(&VERSION_MADE_BY_UNIX_ZIP64.to_le_bytes());
    out.extend_from_slice(&VERSION_NEEDED_ZIP64.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out
}

fn encode_zip64_eocd_locator(zip64_eocd_offset: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(ZIP64_EOCD_LOCATOR_LEN as usize);
    out.extend_from_slice(&SIG_ZIP64_EOCD_LOCATOR.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&zip64_eocd_offset.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out
}

fn encode_classic_eocd(entry_count: u64, cd_size: u64, cd_offset: u64, comment: &[u8]) -> Vec<u8> {
    let entries_u16 = if entry_count >= ZIP32_MAX_ENTRIES_VALUE {
        ZIP32_U16_SENTINEL
    } else {
        entry_count as u16
    };
    let cd_size_u32 = if cd_size >= ZIP32_MAX_U32_VALUE {
        ZIP32_U32_SENTINEL
    } else {
        cd_size as u32
    };
    let cd_offset_u32 = if cd_offset >= ZIP32_MAX_U32_VALUE {
        ZIP32_U32_SENTINEL
    } else {
        cd_offset as u32
    };
    let mut out = Vec::with_capacity((CLASSIC_EOCD_FIXED_LEN as usize) + comment.len());
    out.extend_from_slice(&SIG_EOCD.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&entries_u16.to_le_bytes());
    out.extend_from_slice(&entries_u16.to_le_bytes());
    out.extend_from_slice(&cd_size_u32.to_le_bytes());
    out.extend_from_slice(&cd_offset_u32.to_le_bytes());
    out.extend_from_slice(&(comment.len() as u16).to_le_bytes());
    out.extend_from_slice(comment);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedArchiveEntry {
    pub archive_path: String,
    pub compression: CompressionMethod,
    pub crc32: u32,
    pub compressed_size: u64,
    pub uncompressed_size: u64,
    pub local_header_offset: u64,
    pub uses_zip64: bool,
    pub crc_verified_on_payload: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zip64VerificationReport {
    pub is_zip64: bool,
    pub entry_count: u64,
    pub central_directory_offset: u64,
    pub central_directory_size: u64,
    pub comment: String,
    pub entries: Vec<VerifiedArchiveEntry>,
}

pub fn verify_zip64_archive_bytes(bytes: &[u8]) -> ArchiveRelocatorResult<Zip64VerificationReport> {
    if bytes.len() < (CLASSIC_EOCD_FIXED_LEN as usize) {
        return Err(ArchiveRelocatorError::InvalidZip64Structure {
            offset: 0,
            detail: String::from("归档字节流长度不足以包含 EOCD 结尾记录"),
        });
    }

    let max_backtrack = bytes
        .len()
        .min((CLASSIC_EOCD_FIXED_LEN as usize) + usize::from(ZIP32_U16_SENTINEL));
    let search_start = bytes.len() - max_backtrack;
    let mut eocd_pos = None;
    let mut idx = bytes.len() - (CLASSIC_EOCD_FIXED_LEN as usize);
    loop {
        if read_u32_le(bytes, idx)? == SIG_EOCD {
            let comment_len = usize::from(read_u16_le(bytes, idx + 20)?);
            if idx + (CLASSIC_EOCD_FIXED_LEN as usize) + comment_len == bytes.len() {
                eocd_pos = Some(idx);
                break;
            }
        }
        if idx == search_start {
            break;
        }
        idx -= 1;
    }

    let eocd_offset = match eocd_pos {
        Some(pos) => pos,
        None => {
            return Err(ArchiveRelocatorError::InvalidZip64Structure {
                offset: 0,
                detail: String::from("未在归档尾部定位到合法的 EOCD 签名"),
            });
        }
    };

    let classic_entries = u64::from(read_u16_le(bytes, eocd_offset + 10)?);
    let classic_cd_size = u64::from(read_u32_le(bytes, eocd_offset + 12)?);
    let classic_cd_offset = u64::from(read_u32_le(bytes, eocd_offset + 16)?);
    let comment_len = usize::from(read_u16_le(bytes, eocd_offset + 20)?);
    let comment_slice = &bytes[eocd_offset + 22..eocd_offset + 22 + comment_len];
    let comment = String::from_utf8(comment_slice.to_vec()).map_err(|_| {
        ArchiveRelocatorError::InvalidZip64Structure {
            offset: (eocd_offset + 22) as u64,
            detail: String::from("EOCD 尾部说明不是合法 UTF-8 文本"),
        }
    })?;

    let mut is_zip64 = false;
    let mut entry_count = classic_entries;
    let mut cd_size = classic_cd_size;
    let mut cd_offset = classic_cd_offset;

    if eocd_offset >= (ZIP64_EOCD_LOCATOR_LEN as usize) {
        let loc_pos = eocd_offset - (ZIP64_EOCD_LOCATOR_LEN as usize);
        if read_u32_le(bytes, loc_pos)? == SIG_ZIP64_EOCD_LOCATOR {
            is_zip64 = true;
            let z64_eocd_offset = read_u64_le(bytes, loc_pos + 8)? as usize;
            if z64_eocd_offset + (ZIP64_EOCD_FIXED_LEN as usize) > loc_pos {
                return Err(ArchiveRelocatorError::InvalidZip64Structure {
                    offset: z64_eocd_offset as u64,
                    detail: String::from("ZIP64 EOCD 偏移越界或与定位器重叠"),
                });
            }
            if read_u32_le(bytes, z64_eocd_offset)? != SIG_ZIP64_EOCD {
                return Err(ArchiveRelocatorError::InvalidZip64Structure {
                    offset: z64_eocd_offset as u64,
                    detail: String::from("ZIP64 EOCD 记录签名不匹配"),
                });
            }
            entry_count = read_u64_le(bytes, z64_eocd_offset + 32)?;
            cd_size = read_u64_le(bytes, z64_eocd_offset + 40)?;
            cd_offset = read_u64_le(bytes, z64_eocd_offset + 48)?;
        }
    }

    let cd_start = cd_offset as usize;
    let cd_end = cd_start.checked_add(cd_size as usize).ok_or_else(|| {
        ArchiveRelocatorError::InvalidZip64Structure {
            offset: cd_offset,
            detail: String::from("中央目录结束偏移计算溢出"),
        }
    })?;
    if cd_end > eocd_offset {
        return Err(ArchiveRelocatorError::InvalidZip64Structure {
            offset: cd_offset,
            detail: String::from("中央目录区间超出 EOCD 起始位置"),
        });
    }

    let mut cursor = cd_start;
    let mut verified_entries = Vec::with_capacity(entry_count as usize);
    let mut seen = 0u64;
    while seen < entry_count {
        if cursor + (CENTRAL_DIR_HEADER_FIXED_LEN as usize) > cd_end {
            return Err(ArchiveRelocatorError::InvalidZip64Structure {
                offset: cursor as u64,
                detail: String::from("中央目录条目头被截断"),
            });
        }
        if read_u32_le(bytes, cursor)? != SIG_CENTRAL_DIR_HEADER {
            return Err(ArchiveRelocatorError::InvalidZip64Structure {
                offset: cursor as u64,
                detail: String::from("中央目录条目签名不匹配"),
            });
        }
        let flags = read_u16_le(bytes, cursor + 8)?;
        let compression = CompressionMethod::from_zip_code(read_u16_le(bytes, cursor + 10)?)?;
        let crc32 = read_u32_le(bytes, cursor + 16)?;
        let comp_u32 = read_u32_le(bytes, cursor + 20)?;
        let uncomp_u32 = read_u32_le(bytes, cursor + 24)?;
        let name_len = usize::from(read_u16_le(bytes, cursor + 28)?);
        let extra_len = usize::from(read_u16_le(bytes, cursor + 30)?);
        let comment_extra_len = usize::from(read_u16_le(bytes, cursor + 32)?);
        let offset_u32 = read_u32_le(bytes, cursor + 42)?;

        let name_start = cursor + (CENTRAL_DIR_HEADER_FIXED_LEN as usize);
        let extra_start = name_start + name_len;
        let next_cursor = extra_start + extra_len + comment_extra_len;
        if next_cursor > cd_end {
            return Err(ArchiveRelocatorError::InvalidZip64Structure {
                offset: cursor as u64,
                detail: String::from("中央目录条目变长字段越界"),
            });
        }

        let archive_path =
            String::from_utf8(bytes[name_start..extra_start].to_vec()).map_err(|_| {
                ArchiveRelocatorError::InvalidZip64Structure {
                    offset: name_start as u64,
                    detail: String::from("中央目录文件名不是合法 UTF-8 编码"),
                }
            })?;
        sanitize_archive_relative_path(&archive_path)?;

        let (uncompressed_size, compressed_size, local_header_offset, uses_zip64_entry) =
            resolve_zip64_extra_fields(
                &bytes[extra_start..extra_start + extra_len],
                uncomp_u32,
                comp_u32,
                offset_u32,
                extra_start as u64,
            )?;

        let lfh_pos = local_header_offset as usize;
        if lfh_pos + (LOCAL_FILE_HEADER_FIXED_LEN as usize) > cd_start {
            return Err(ArchiveRelocatorError::InvalidZip64Structure {
                offset: local_header_offset,
                detail: String::from("本地文件头偏移越界"),
            });
        }
        if read_u32_le(bytes, lfh_pos)? != SIG_LOCAL_FILE_HEADER {
            return Err(ArchiveRelocatorError::InvalidZip64Structure {
                offset: local_header_offset,
                detail: String::from("本地文件头签名不匹配"),
            });
        }
        let lfh_name_len = usize::from(read_u16_le(bytes, lfh_pos + 26)?);
        let lfh_extra_len = usize::from(read_u16_le(bytes, lfh_pos + 28)?);
        let payload_start =
            lfh_pos + (LOCAL_FILE_HEADER_FIXED_LEN as usize) + lfh_name_len + lfh_extra_len;
        let payload_end = payload_start
            .checked_add(compressed_size as usize)
            .ok_or_else(|| ArchiveRelocatorError::InvalidZip64Structure {
                offset: payload_start as u64,
                detail: String::from("条目载荷结束偏移计算溢出"),
            })?;
        if payload_end > cd_start {
            return Err(ArchiveRelocatorError::InvalidZip64Structure {
                offset: payload_start as u64,
                detail: String::from("条目载荷区间越界"),
            });
        }

        let mut crc_verified_on_payload = false;
        if compression == CompressionMethod::Store {
            let actual_crc = crc32_ieee(&bytes[payload_start..payload_end]);
            if actual_crc != crc32 {
                return Err(ArchiveRelocatorError::CrcMismatch {
                    archive_path,
                    required_crc: crc32,
                    actual_crc,
                });
            }
            crc_verified_on_payload = true;
        }

        if (flags & GPBF_DATA_DESCRIPTOR) != 0 {
            let dd_sig = read_u32_le(bytes, payload_end)?;
            if dd_sig != SIG_DATA_DESCRIPTOR {
                return Err(ArchiveRelocatorError::InvalidZip64Structure {
                    offset: payload_end as u64,
                    detail: String::from("数据描述符签名不匹配"),
                });
            }
            let dd_crc = read_u32_le(bytes, payload_end + 4)?;
            if dd_crc != crc32 {
                return Err(ArchiveRelocatorError::CrcMismatch {
                    archive_path,
                    required_crc: crc32,
                    actual_crc: dd_crc,
                });
            }
            let (dd_comp, dd_uncomp) = if uses_zip64_entry {
                (
                    read_u64_le(bytes, payload_end + 8)?,
                    read_u64_le(bytes, payload_end + 16)?,
                )
            } else {
                (
                    u64::from(read_u32_le(bytes, payload_end + 8)?),
                    u64::from(read_u32_le(bytes, payload_end + 12)?),
                )
            };
            if dd_comp != compressed_size || dd_uncomp != uncompressed_size {
                return Err(ArchiveRelocatorError::EntrySizeMismatch {
                    archive_path,
                    declared: uncompressed_size,
                    actual: dd_uncomp,
                });
            }
        }

        verified_entries.push(VerifiedArchiveEntry {
            archive_path,
            compression,
            crc32,
            compressed_size,
            uncompressed_size,
            local_header_offset,
            uses_zip64: uses_zip64_entry,
            crc_verified_on_payload,
        });
        cursor = next_cursor;
        seen += 1;
    }

    if cursor != cd_end {
        return Err(ArchiveRelocatorError::InvalidZip64Structure {
            offset: cursor as u64,
            detail: String::from("中央目录存在未解析的尾部冗余字节"),
        });
    }

    Ok(Zip64VerificationReport {
        is_zip64,
        entry_count,
        central_directory_offset: cd_offset,
        central_directory_size: cd_size,
        comment,
        entries: verified_entries,
    })
}

fn resolve_zip64_extra_fields(
    extra: &[u8],
    uncomp_u32: u32,
    comp_u32: u32,
    offset_u32: u32,
    base_offset: u64,
) -> ArchiveRelocatorResult<(u64, u64, u64, bool)> {
    let mut uncompressed = u64::from(uncomp_u32);
    let mut compressed = u64::from(comp_u32);
    let mut local_offset = u64::from(offset_u32);
    let mut uses_zip64 = false;

    let mut pos = 0usize;
    while pos + 4 <= extra.len() {
        let header_id = read_u16_le(extra, pos)?;
        let data_size = usize::from(read_u16_le(extra, pos + 2)?);
        let data_start = pos + 4;
        let data_end = data_start + data_size;
        if data_end > extra.len() {
            return Err(ArchiveRelocatorError::InvalidZip64Structure {
                offset: base_offset + (pos as u64),
                detail: String::from("扩展字段子块长度越界"),
            });
        }
        if header_id == EXTRA_ID_ZIP64 {
            uses_zip64 = true;
            let mut sub = data_start;
            if uncomp_u32 == ZIP32_U32_SENTINEL {
                if sub + 8 > data_end {
                    return Err(ArchiveRelocatorError::InvalidZip64Structure {
                        offset: base_offset + (sub as u64),
                        detail: String::from("ZIP64 扩展字段缺少 64 位未压缩体积"),
                    });
                }
                uncompressed = read_u64_le(extra, sub)?;
                sub += 8;
            }
            if comp_u32 == ZIP32_U32_SENTINEL {
                if sub + 8 > data_end {
                    return Err(ArchiveRelocatorError::InvalidZip64Structure {
                        offset: base_offset + (sub as u64),
                        detail: String::from("ZIP64 扩展字段缺少 64 位压缩体积"),
                    });
                }
                compressed = read_u64_le(extra, sub)?;
                sub += 8;
            }
            if offset_u32 == ZIP32_U32_SENTINEL {
                if sub + 8 > data_end {
                    return Err(ArchiveRelocatorError::InvalidZip64Structure {
                        offset: base_offset + (sub as u64),
                        detail: String::from("ZIP64 扩展字段缺少 64 位本地头偏移"),
                    });
                }
                local_offset = read_u64_le(extra, sub)?;
            }
        }
        pos = data_end;
    }

    Ok((uncompressed, compressed, local_offset, uses_zip64))
}

fn read_u16_le(bytes: &[u8], offset: usize) -> ArchiveRelocatorResult<u16> {
    if offset + 2 > bytes.len() {
        return Err(ArchiveRelocatorError::InvalidZip64Structure {
            offset: offset as u64,
            detail: String::from("读取 u16 字段时超出字节边界"),
        });
    }
    Ok(u16::from_le_bytes([bytes[offset], bytes[offset + 1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> ArchiveRelocatorResult<u32> {
    if offset + 4 > bytes.len() {
        return Err(ArchiveRelocatorError::InvalidZip64Structure {
            offset: offset as u64,
            detail: String::from("读取 u32 字段时超出字节边界"),
        });
    }
    Ok(u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> ArchiveRelocatorResult<u64> {
    if offset + 8 > bytes.len() {
        return Err(ArchiveRelocatorError::InvalidZip64Structure {
            offset: offset as u64,
            detail: String::from("读取 u64 字段时超出字节边界"),
        });
    }
    Ok(u64::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ]))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PathPlatform {
    Posix,
    WindowsDrive,
    WindowsUnc,
    MacVolume,
    ArchiveRelative,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedPath {
    pub platform: PathPlatform,
    pub root_prefix: String,
    pub segments: Vec<String>,
    pub canonical_posix: String,
}

impl NormalizedPath {
    pub fn file_name(&self) -> Option<&str> {
        self.segments.last().map(String::as_str)
    }

    pub fn file_stem(&self) -> Option<&str> {
        let name = self.file_name()?;
        match name.rfind('.') {
            Some(pos) if pos > 0 => Some(&name[..pos]),
            _ => Some(name),
        }
    }

    pub fn extension_lower(&self) -> Option<String> {
        let name = self.file_name()?;
        let pos = name.rfind('.')?;
        if pos == 0 || pos + 1 >= name.len() {
            return None;
        }
        Some(name[pos + 1..].to_ascii_lowercase())
    }
}

pub fn normalize_media_path(raw: &str) -> ArchiveRelocatorResult<NormalizedPath> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ArchiveRelocatorError::InvalidArchivePath {
            path: String::from(raw),
            reason: String::from("路径为空白字符串"),
        });
    }
    if trimmed.bytes().any(|b| b == 0 || b < 0x20) {
        return Err(ArchiveRelocatorError::InvalidArchivePath {
            path: String::from(raw),
            reason: String::from("路径包含非法控制字符"),
        });
    }

    let bytes = trimmed.as_bytes();
    let (platform, root_prefix, rest) = if trimmed.starts_with("\\\\") {
        let after = &trimmed[2..];
        let parts: Vec<&str> = after.split(['\\', '/']).filter(|s| !s.is_empty()).collect();
        if parts.len() < 2 {
            return Err(ArchiveRelocatorError::InvalidArchivePath {
                path: String::from(raw),
                reason: String::from("UNC 网络路径缺少主机名或共享卷名"),
            });
        }
        let prefix = format!("\\\\{}\\{}", parts[0], parts[1]);
        let remainder = parts[2..].join("/");
        (PathPlatform::WindowsUnc, prefix, remainder)
    } else if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let drive = (bytes[0] as char).to_ascii_uppercase();
        let prefix = format!("{}:", drive);
        let remainder = trimmed[2..].replace('\\', "/");
        (PathPlatform::WindowsDrive, prefix, remainder)
    } else if trimmed.starts_with("/Volumes/") {
        let after = &trimmed["/Volumes/".len()..];
        let parts: Vec<&str> = after.split('/').filter(|s| !s.is_empty()).collect();
        if parts.is_empty() {
            return Err(ArchiveRelocatorError::InvalidArchivePath {
                path: String::from(raw),
                reason: String::from("macOS 卷路径缺少挂载卷名称"),
            });
        }
        let prefix = format!("/Volumes/{}", parts[0]);
        let remainder = parts[1..].join("/");
        (PathPlatform::MacVolume, prefix, remainder)
    } else if trimmed.starts_with('/') {
        (
            PathPlatform::Posix,
            String::from("/"),
            trimmed[1..].to_string(),
        )
    } else {
        (
            PathPlatform::ArchiveRelative,
            String::new(),
            trimmed.replace('\\', "/"),
        )
    };

    let mut segments: Vec<String> = Vec::new();
    for part in rest.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            if segments.pop().is_none() {
                return Err(ArchiveRelocatorError::PathTraversalRejected {
                    path: String::from(raw),
                });
            }
        } else {
            segments.push(String::from(part));
        }
    }

    let joined = segments.join("/");
    let canonical_posix = match platform {
        PathPlatform::ArchiveRelative => joined,
        PathPlatform::Posix => {
            if joined.is_empty() {
                String::from("/")
            } else {
                format!("/{}", joined)
            }
        }
        PathPlatform::WindowsDrive | PathPlatform::MacVolume | PathPlatform::WindowsUnc => {
            if joined.is_empty() {
                root_prefix.clone()
            } else {
                format!("{}/{}", root_prefix, joined)
            }
        }
    };

    Ok(NormalizedPath {
        platform,
        root_prefix,
        segments,
        canonical_posix,
    })
}

pub fn sanitize_archive_relative_path(raw: &str) -> ArchiveRelocatorResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ArchiveRelocatorError::InvalidArchivePath {
            path: String::from(raw),
            reason: String::from("归档内部路径不能为空"),
        });
    }
    if trimmed.len() > MAX_ARCHIVE_PATH_BYTES {
        return Err(ArchiveRelocatorError::InvalidArchivePath {
            path: String::from(raw),
            reason: format!("路径字节长度超出 {} 上限", MAX_ARCHIVE_PATH_BYTES),
        });
    }
    if trimmed.bytes().any(|b| b == 0 || b < 0x20) {
        return Err(ArchiveRelocatorError::InvalidArchivePath {
            path: String::from(raw),
            reason: String::from("归档内部路径包含控制字符"),
        });
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return Err(ArchiveRelocatorError::PathTraversalRejected {
            path: String::from(raw),
        });
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(ArchiveRelocatorError::PathTraversalRejected {
            path: String::from(raw),
        });
    }

    let replaced = trimmed.replace('\\', "/");
    let mut segments = Vec::new();
    for seg in replaced.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(ArchiveRelocatorError::PathTraversalRejected {
                path: String::from(raw),
            });
        }
        segments.push(seg);
    }
    if segments.is_empty() {
        return Err(ArchiveRelocatorError::InvalidArchivePath {
            path: String::from(raw),
            reason: String::from("规范化后缺少有效文件名段落"),
        });
    }
    Ok(segments.join("/"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelocationRule {
    pub rule_id: String,
    pub priority: u32,
    pub source_prefix: String,
    pub target_prefix: String,
    pub case_insensitive: bool,
    pub enabled: bool,
}

impl RelocationRule {
    pub fn validate(&self) -> ArchiveRelocatorResult<()> {
        if self.rule_id.trim().is_empty() {
            return Err(ArchiveRelocatorError::EmptyIdentifier { field: "rule_id" });
        }
        if self.source_prefix.trim().is_empty() || self.target_prefix.trim().is_empty() {
            return Err(ArchiveRelocatorError::InvalidRelocationRule {
                rule_id: self.rule_id.clone(),
                detail: String::from("源前缀与目标前缀均不能为空"),
            });
        }
        normalize_media_path(&self.source_prefix)?;
        normalize_media_path(&self.target_prefix)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelocationPolicy {
    pub archive_media_root: String,
    pub preserve_subfolder_depth: usize,
    pub deduplicate_by_content_hash: bool,
    pub rules: Vec<RelocationRule>,
}

impl Default for RelocationPolicy {
    fn default() -> Self {
        Self {
            archive_media_root: String::from("media"),
            preserve_subfolder_depth: 1,
            deduplicate_by_content_hash: true,
            rules: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelocatedPathOutcome {
    pub original_canonical: String,
    pub relocated_canonical: String,
    pub matched_rule_id: Option<String>,
    pub was_relocated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveMediaMapping {
    pub media_id: String,
    pub original_canonical: String,
    pub archive_relative_path: String,
    pub deduplicated_against: Option<String>,
    pub collision_suffix_applied: bool,
}

#[derive(Debug, Clone)]
pub struct MediaPathRelocator {
    policy: RelocationPolicy,
    sorted_rules: Vec<(RelocationRule, String, String)>,
    used_archive_paths: BTreeSet<String>,
    hash_to_archive_path: BTreeMap<u64, String>,
}

impl MediaPathRelocator {
    pub fn new(policy: RelocationPolicy) -> ArchiveRelocatorResult<Self> {
        let clean_root = sanitize_archive_relative_path(&policy.archive_media_root)?;
        let mut sorted_rules = Vec::new();
        for rule in &policy.rules {
            rule.validate()?;
            if !rule.enabled {
                continue;
            }
            let src_norm = normalize_media_path(&rule.source_prefix)?.canonical_posix;
            let dst_norm = normalize_media_path(&rule.target_prefix)?.canonical_posix;
            sorted_rules.push((rule.clone(), src_norm, dst_norm));
        }
        sorted_rules.sort_by(|a, b| {
            a.0.priority
                .cmp(&b.0.priority)
                .then_with(|| b.1.len().cmp(&a.1.len()))
                .then_with(|| a.0.rule_id.cmp(&b.0.rule_id))
        });

        let mut normalized_policy = policy;
        normalized_policy.archive_media_root = clean_root;
        Ok(Self {
            policy: normalized_policy,
            sorted_rules,
            used_archive_paths: BTreeSet::new(),
            hash_to_archive_path: BTreeMap::new(),
        })
    }

    pub fn relocate_external_path(
        &self,
        raw_path: &str,
    ) -> ArchiveRelocatorResult<RelocatedPathOutcome> {
        let normalized = normalize_media_path(raw_path)?;
        let orig = normalized.canonical_posix;
        for (rule, src_prefix, dst_prefix) in &self.sorted_rules {
            if let Some(remainder) = strip_path_prefix(&orig, src_prefix, rule.case_insensitive) {
                let combined = if remainder.is_empty() {
                    dst_prefix.clone()
                } else if dst_prefix == "/" {
                    format!("/{}", remainder)
                } else {
                    format!("{}/{}", dst_prefix, remainder)
                };
                let relocated = normalize_media_path(&combined)?.canonical_posix;
                return Ok(RelocatedPathOutcome {
                    original_canonical: orig,
                    relocated_canonical: relocated,
                    matched_rule_id: Some(rule.rule_id.clone()),
                    was_relocated: true,
                });
            }
        }

        Ok(RelocatedPathOutcome {
            original_canonical: orig.clone(),
            relocated_canonical: orig,
            matched_rule_id: None,
            was_relocated: false,
        })
    }

    pub fn map_to_archive_path(
        &mut self,
        media_id: &str,
        raw_path: &str,
        kind: MediaAssetKind,
        content_fnv64: Option<u64>,
    ) -> ArchiveRelocatorResult<ArchiveMediaMapping> {
        if media_id.trim().is_empty() {
            return Err(ArchiveRelocatorError::EmptyIdentifier { field: "media_id" });
        }
        let normalized = normalize_media_path(raw_path)?;
        if self.policy.deduplicate_by_content_hash {
            if let Some(hash) = content_fnv64 {
                if let Some(existing_path) = self.hash_to_archive_path.get(&hash) {
                    return Ok(ArchiveMediaMapping {
                        media_id: String::from(media_id),
                        original_canonical: normalized.canonical_posix,
                        archive_relative_path: existing_path.clone(),
                        deduplicated_against: Some(existing_path.clone()),
                        collision_suffix_applied: false,
                    });
                }
            }
        }

        let file_name = match normalized.file_name() {
            Some(name) => name,
            None => {
                return Err(ArchiveRelocatorError::InvalidArchivePath {
                    path: String::from(raw_path),
                    reason: String::from("媒体路径缺少文件名"),
                });
            }
        };

        let mut parts = vec![
            self.policy.archive_media_root.clone(),
            String::from(kind.archive_subdir()),
        ];
        if self.policy.preserve_subfolder_depth > 0 && normalized.segments.len() > 1 {
            let parent_count = normalized.segments.len() - 1;
            let take = parent_count.min(self.policy.preserve_subfolder_depth);
            let start = parent_count - take;
            for seg in &normalized.segments[start..parent_count] {
                parts.push(seg.clone());
            }
        }

        let base_dir = parts.join("/");
        let initial_candidate =
            sanitize_archive_relative_path(&format!("{}/{}", base_dir, file_name))?;
        let (final_path, collision_suffix_applied) =
            if !self.used_archive_paths.contains(&initial_candidate) {
                (initial_candidate, false)
            } else {
                let (stem, ext) = split_filename_stem_ext(file_name);
                let mut seq = 2u32;
                loop {
                    let disambiguated = match ext {
                        Some(extension) => format!("{}/{}_{}.{}", base_dir, stem, seq, extension),
                        None => format!("{}/{}_{}", base_dir, stem, seq),
                    };
                    let clean = sanitize_archive_relative_path(&disambiguated)?;
                    if !self.used_archive_paths.contains(&clean) {
                        break (clean, true);
                    }
                    seq = seq.saturating_add(1);
                }
            };

        self.used_archive_paths.insert(final_path.clone());
        if let Some(hash) = content_fnv64 {
            self.hash_to_archive_path
                .entry(hash)
                .or_insert_with(|| final_path.clone());
        }

        Ok(ArchiveMediaMapping {
            media_id: String::from(media_id),
            original_canonical: normalized.canonical_posix,
            archive_relative_path: final_path,
            deduplicated_against: None,
            collision_suffix_applied,
        })
    }
}

fn strip_path_prefix<'a>(path: &'a str, prefix: &str, case_insensitive: bool) -> Option<&'a str> {
    if prefix == "/" {
        return path.strip_prefix('/');
    }
    let matched = if case_insensitive {
        path.len() >= prefix.len() && path[..prefix.len()].eq_ignore_ascii_case(prefix)
    } else {
        path.starts_with(prefix)
    };
    if !matched {
        return None;
    }
    let tail = &path[prefix.len()..];
    if tail.is_empty() {
        Some("")
    } else {
        tail.strip_prefix('/')
    }
}

fn split_filename_stem_ext(file_name: &str) -> (&str, Option<&str>) {
    match file_name.rfind('.') {
        Some(pos) if pos > 0 && pos + 1 < file_name.len() => {
            (&file_name[..pos], Some(&file_name[pos + 1..]))
        }
        _ => (file_name, None),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AudioTechnicalSignature {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub frame_count: u64,
    pub bit_depth: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalMediaReference {
    pub link_id: String,
    pub track_name: String,
    pub clip_name: String,
    pub original_path: String,
    pub asset_kind: MediaAssetKind,
    pub byte_size: u64,
    pub crc32: Option<u32>,
    pub content_fnv64: Option<u64>,
    pub audio_signature: Option<AudioTechnicalSignature>,
    pub critical: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchCandidateFile {
    pub candidate_path: String,
    pub byte_size: u64,
    pub crc32: Option<u32>,
    pub content_fnv64: Option<u64>,
    pub audio_signature: Option<AudioTechnicalSignature>,
    pub search_root_rank: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkHealthStatus {
    Resolved,
    Relocated,
    BrokenMissing,
    BrokenHashMismatch,
    AmbiguousCandidates,
    OfflinePlaceholder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchSignal {
    ExactFnv64,
    ExactCrc32,
    ExactByteSize,
    ExactAudioSignature,
    RelativeSuffixMatch,
    ExactFileName,
    StemMatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoredCandidate {
    pub candidate_path: String,
    pub score: u32,
    pub signals: BTreeSet<MatchSignal>,
    pub search_root_rank: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepairAction {
    KeepResolved {
        active_path: String,
    },
    AutoRelink {
        new_path: String,
        score: u32,
        matched_signals: BTreeSet<MatchSignal>,
    },
    RequireManualReview {
        candidates: Vec<ScoredCandidate>,
    },
    ReplaceWithOfflinePlaceholder,
    SkipNonCritical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrokenLinkRepairConfig {
    pub auto_relink_min_score: u32,
    pub ambiguity_min_margin: u32,
    pub require_hash_for_critical: bool,
    pub allow_offline_placeholder: bool,
}

impl Default for BrokenLinkRepairConfig {
    fn default() -> Self {
        Self {
            auto_relink_min_score: 250,
            ambiguity_min_margin: 80,
            require_hash_for_critical: true,
            allow_offline_placeholder: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkRepairDecision {
    pub link_id: String,
    pub original_canonical: String,
    pub relocated_probe_path: String,
    pub matched_rule_id: Option<String>,
    pub status: LinkHealthStatus,
    pub action: RepairAction,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkRollbackRecord {
    pub link_id: String,
    pub previous_path: String,
    pub repaired_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenLinkRepairPlan {
    pub decisions: BTreeMap<String, LinkRepairDecision>,
    pub rollback_records: Vec<LinkRollbackRecord>,
    pub resolved_count: usize,
    pub auto_relinked_count: usize,
    pub manual_review_count: usize,
    pub offline_placeholder_count: usize,
    pub skipped_count: usize,
    pub plan_fnv64: u64,
}

impl BrokenLinkRepairPlan {
    pub fn recompute_counters_and_digest(&mut self) {
        self.resolved_count = 0;
        self.auto_relinked_count = 0;
        self.manual_review_count = 0;
        self.offline_placeholder_count = 0;
        self.skipped_count = 0;
        self.rollback_records.clear();

        let mut hasher = Fnv1a64Hasher::new();
        for (link_id, decision) in &self.decisions {
            hasher.update_str(link_id);
            hasher.update_str(&decision.original_canonical);
            match &decision.action {
                RepairAction::KeepResolved { active_path } => {
                    self.resolved_count += 1;
                    hasher.update_str("keep");
                    hasher.update_str(active_path);
                    if active_path != &decision.original_canonical {
                        self.rollback_records.push(LinkRollbackRecord {
                            link_id: link_id.clone(),
                            previous_path: decision.original_canonical.clone(),
                            repaired_path: active_path.clone(),
                        });
                    }
                }
                RepairAction::AutoRelink {
                    new_path, score, ..
                } => {
                    self.auto_relinked_count += 1;
                    hasher.update_str("auto_relink");
                    hasher.update_str(new_path);
                    hasher.update_u32(*score);
                    self.rollback_records.push(LinkRollbackRecord {
                        link_id: link_id.clone(),
                        previous_path: decision.original_canonical.clone(),
                        repaired_path: new_path.clone(),
                    });
                }
                RepairAction::RequireManualReview { candidates } => {
                    self.manual_review_count += 1;
                    hasher.update_str("manual");
                    hasher.update_u64(candidates.len() as u64);
                }
                RepairAction::ReplaceWithOfflinePlaceholder => {
                    self.offline_placeholder_count += 1;
                    hasher.update_str("offline");
                }
                RepairAction::SkipNonCritical => {
                    self.skipped_count += 1;
                    hasher.update_str("skip");
                }
            }
        }
        self.plan_fnv64 = hasher.finalize();
    }
}

#[derive(Debug, Clone)]
pub struct BrokenLinkRepairEngine {
    config: BrokenLinkRepairConfig,
    relocator: MediaPathRelocator,
}

impl BrokenLinkRepairEngine {
    pub fn new(config: BrokenLinkRepairConfig, relocator: MediaPathRelocator) -> Self {
        Self { config, relocator }
    }

    pub fn plan_repairs(
        &self,
        references: &[ExternalMediaReference],
        pool: &[SearchCandidateFile],
    ) -> ArchiveRelocatorResult<BrokenLinkRepairPlan> {
        let mut by_canonical: BTreeMap<String, &SearchCandidateFile> = BTreeMap::new();
        let mut normalized_pool: Vec<(NormalizedPath, &SearchCandidateFile)> =
            Vec::with_capacity(pool.len());
        for cand in pool {
            let norm = normalize_media_path(&cand.candidate_path)?;
            by_canonical.insert(norm.canonical_posix.clone(), cand);
            normalized_pool.push((norm, cand));
        }

        let mut decisions = BTreeMap::new();
        for media_ref in references {
            if media_ref.link_id.trim().is_empty() {
                return Err(ArchiveRelocatorError::EmptyIdentifier { field: "link_id" });
            }
            if decisions.contains_key(&media_ref.link_id) {
                return Err(ArchiveRelocatorError::DuplicateArchiveEntry {
                    archive_path: media_ref.link_id.clone(),
                });
            }

            let orig_norm = normalize_media_path(&media_ref.original_path)?;
            let outcome = self
                .relocator
                .relocate_external_path(&media_ref.original_path)?;

            if let Some(direct_hit) = by_canonical.get(&outcome.relocated_canonical) {
                let hash_conflict = has_hash_conflict(media_ref, direct_hit);
                if !hash_conflict {
                    let status = if outcome.was_relocated {
                        LinkHealthStatus::Relocated
                    } else {
                        LinkHealthStatus::Resolved
                    };
                    let diag = if outcome.was_relocated {
                        format!(
                            "已通过重定位规则命中目标文件：{}",
                            outcome.relocated_canonical
                        )
                    } else {
                        format!(
                            "原始媒体路径在线且校验一致：{}",
                            outcome.relocated_canonical
                        )
                    };
                    decisions.insert(
                        media_ref.link_id.clone(),
                        LinkRepairDecision {
                            link_id: media_ref.link_id.clone(),
                            original_canonical: outcome.original_canonical,
                            relocated_probe_path: outcome.relocated_canonical.clone(),
                            matched_rule_id: outcome.matched_rule_id,
                            status,
                            action: RepairAction::KeepResolved {
                                active_path: outcome.relocated_canonical,
                            },
                            diagnostic_zh: diag,
                        },
                    );
                    continue;
                }
            }

            let hash_mismatch_at_direct = by_canonical
                .get(&outcome.relocated_canonical)
                .is_some_and(|cand| has_hash_conflict(media_ref, cand));

            let mut scored: Vec<ScoredCandidate> = Vec::new();
            for (cand_norm, cand) in &normalized_pool {
                if has_hash_conflict(media_ref, cand) {
                    continue;
                }
                let (score, signals) = score_candidate(&orig_norm, media_ref, cand_norm, cand);
                if score > 0 {
                    scored.push(ScoredCandidate {
                        candidate_path: cand_norm.canonical_posix.clone(),
                        score,
                        signals,
                        search_root_rank: cand.search_root_rank,
                    });
                }
            }
            scored.sort_by(|a, b| {
                b.score
                    .cmp(&a.score)
                    .then_with(|| a.search_root_rank.cmp(&b.search_root_rank))
                    .then_with(|| a.candidate_path.cmp(&b.candidate_path))
            });

            let decision =
                self.decide_for_broken_ref(media_ref, outcome, hash_mismatch_at_direct, scored);
            decisions.insert(media_ref.link_id.clone(), decision);
        }

        let mut plan = BrokenLinkRepairPlan {
            decisions,
            rollback_records: Vec::new(),
            resolved_count: 0,
            auto_relinked_count: 0,
            manual_review_count: 0,
            offline_placeholder_count: 0,
            skipped_count: 0,
            plan_fnv64: 0,
        };
        plan.recompute_counters_and_digest();
        Ok(plan)
    }

    fn decide_for_broken_ref(
        &self,
        media_ref: &ExternalMediaReference,
        outcome: RelocatedPathOutcome,
        hash_mismatch_at_direct: bool,
        scored: Vec<ScoredCandidate>,
    ) -> LinkRepairDecision {
        let base_status = if hash_mismatch_at_direct {
            LinkHealthStatus::BrokenHashMismatch
        } else {
            LinkHealthStatus::BrokenMissing
        };

        if let Some(best) = scored.first() {
            let ambiguous = scored.get(1).is_some_and(|second| {
                best.score.saturating_sub(second.score) < self.config.ambiguity_min_margin
            });
            let has_strong_hash = best.signals.contains(&MatchSignal::ExactFnv64)
                || best.signals.contains(&MatchSignal::ExactCrc32);
            let hash_gate_ok =
                !media_ref.critical || !self.config.require_hash_for_critical || has_strong_hash;

            if !ambiguous && best.score >= self.config.auto_relink_min_score && hash_gate_ok {
                return LinkRepairDecision {
                    link_id: media_ref.link_id.clone(),
                    original_canonical: outcome.original_canonical,
                    relocated_probe_path: outcome.relocated_canonical,
                    matched_rule_id: outcome.matched_rule_id,
                    status: LinkHealthStatus::Relocated,
                    action: RepairAction::AutoRelink {
                        new_path: best.candidate_path.clone(),
                        score: best.score,
                        matched_signals: best.signals.clone(),
                    },
                    diagnostic_zh: format!(
                        "断链已自动修复至高置信候选文件（得分 {}）：{}",
                        best.score, best.candidate_path
                    ),
                };
            }

            let status = if ambiguous {
                LinkHealthStatus::AmbiguousCandidates
            } else {
                base_status
            };
            let reason = if ambiguous {
                String::from("存在多个高分候选文件且分差低于安全阈值，需人工确认")
            } else if !hash_gate_ok {
                String::from("关键轨媒体候选缺少内容哈希强校验，需人工复核后重连")
            } else {
                format!(
                    "最高候选得分 {} 低于自动重连阈值 {}，需人工确认",
                    best.score, self.config.auto_relink_min_score
                )
            };
            let top_candidates: Vec<ScoredCandidate> = scored.into_iter().take(5).collect();
            return LinkRepairDecision {
                link_id: media_ref.link_id.clone(),
                original_canonical: outcome.original_canonical,
                relocated_probe_path: outcome.relocated_canonical,
                matched_rule_id: outcome.matched_rule_id,
                status,
                action: RepairAction::RequireManualReview {
                    candidates: top_candidates,
                },
                diagnostic_zh: reason,
            };
        }

        if !media_ref.critical {
            return LinkRepairDecision {
                link_id: media_ref.link_id.clone(),
                original_canonical: outcome.original_canonical,
                relocated_probe_path: outcome.relocated_canonical,
                matched_rule_id: outcome.matched_rule_id,
                status: base_status,
                action: RepairAction::SkipNonCritical,
                diagnostic_zh: String::from("未检索到候选文件，该非关键媒体已标记跳过"),
            };
        }

        if self.config.allow_offline_placeholder {
            LinkRepairDecision {
                link_id: media_ref.link_id.clone(),
                original_canonical: outcome.original_canonical,
                relocated_probe_path: outcome.relocated_canonical,
                matched_rule_id: outcome.matched_rule_id,
                status: LinkHealthStatus::OfflinePlaceholder,
                action: RepairAction::ReplaceWithOfflinePlaceholder,
                diagnostic_zh: String::from("关键媒体缺失且无候选，已生成离线静音占位标记"),
            }
        } else {
            LinkRepairDecision {
                link_id: media_ref.link_id.clone(),
                original_canonical: outcome.original_canonical,
                relocated_probe_path: outcome.relocated_canonical,
                matched_rule_id: outcome.matched_rule_id,
                status: base_status,
                action: RepairAction::RequireManualReview {
                    candidates: Vec::new(),
                },
                diagnostic_zh: String::from("关键媒体缺失且策略禁止离线占位，需人工提供源文件"),
            }
        }
    }

    pub fn apply_manual_override(
        &self,
        plan: &mut BrokenLinkRepairPlan,
        link_id: &str,
        chosen_path: &str,
    ) -> ArchiveRelocatorResult<()> {
        let normalized = normalize_media_path(chosen_path)?;
        let decision = match plan.decisions.get_mut(link_id) {
            Some(item) => item,
            None => {
                return Err(ArchiveRelocatorError::MediaLinkNotFound {
                    link_id: String::from(link_id),
                });
            }
        };
        let mut signals = BTreeSet::new();
        signals.insert(MatchSignal::ExactFileName);
        decision.status = LinkHealthStatus::Relocated;
        decision.action = RepairAction::AutoRelink {
            new_path: normalized.canonical_posix.clone(),
            score: 1000,
            matched_signals: signals,
        };
        decision.diagnostic_zh =
            format!("已由用户人工确认并重连至：{}", normalized.canonical_posix);
        plan.recompute_counters_and_digest();
        Ok(())
    }
}

fn has_hash_conflict(media_ref: &ExternalMediaReference, cand: &SearchCandidateFile) -> bool {
    if let (Some(ref_fnv), Some(cand_fnv)) = (media_ref.content_fnv64, cand.content_fnv64) {
        if ref_fnv != cand_fnv {
            return true;
        }
    }
    if let (Some(ref_crc), Some(cand_crc)) = (media_ref.crc32, cand.crc32) {
        if ref_crc != cand_crc {
            return true;
        }
    }
    false
}

fn score_candidate(
    orig_norm: &NormalizedPath,
    media_ref: &ExternalMediaReference,
    cand_norm: &NormalizedPath,
    cand: &SearchCandidateFile,
) -> (u32, BTreeSet<MatchSignal>) {
    let mut score = 0u32;
    let mut signals = BTreeSet::new();

    if let (Some(a), Some(b)) = (media_ref.content_fnv64, cand.content_fnv64) {
        if a == b {
            score = score.saturating_add(SCORE_EXACT_FNV64);
            signals.insert(MatchSignal::ExactFnv64);
        }
    }
    if let (Some(a), Some(b)) = (media_ref.crc32, cand.crc32) {
        if a == b {
            score = score.saturating_add(SCORE_EXACT_CRC32);
            signals.insert(MatchSignal::ExactCrc32);
        }
    }
    if media_ref.byte_size > 0 && media_ref.byte_size == cand.byte_size {
        score = score.saturating_add(SCORE_EXACT_BYTE_SIZE);
        signals.insert(MatchSignal::ExactByteSize);
    }
    if let (Some(a), Some(b)) = (media_ref.audio_signature, cand.audio_signature) {
        if a == b {
            score = score.saturating_add(SCORE_EXACT_AUDIO_SIGNATURE);
            signals.insert(MatchSignal::ExactAudioSignature);
        }
    }

    if orig_norm.segments.len() >= 2 && cand_norm.segments.len() >= 2 {
        let orig_tail = &orig_norm.segments[orig_norm.segments.len() - 2..];
        let cand_tail = &cand_norm.segments[cand_norm.segments.len() - 2..];
        if orig_tail[0].eq_ignore_ascii_case(&cand_tail[0])
            && orig_tail[1].eq_ignore_ascii_case(&cand_tail[1])
        {
            score = score.saturating_add(SCORE_RELATIVE_SUFFIX);
            signals.insert(MatchSignal::RelativeSuffixMatch);
        }
    }

    if let (Some(a), Some(b)) = (orig_norm.file_name(), cand_norm.file_name()) {
        if a.eq_ignore_ascii_case(b) {
            score = score.saturating_add(SCORE_EXACT_FILENAME);
            signals.insert(MatchSignal::ExactFileName);
        } else if let (Some(sa), Some(sb)) = (orig_norm.file_stem(), cand_norm.file_stem()) {
            if sa.eq_ignore_ascii_case(sb) {
                score = score.saturating_add(SCORE_STEM_MATCH);
                signals.insert(MatchSignal::StemMatch);
            }
        }
    }

    (score, signals)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectArchiveManifest {
    pub project_name: String,
    pub archive_is_zip64: bool,
    pub archive_entry_count: u64,
    pub total_archive_bytes: u64,
    pub volume_count: usize,
    pub media_mappings: BTreeMap<String, ArchiveMediaMapping>,
    pub repair_plan_fnv64: u64,
    pub archive_manifest_fnv64: u64,
    pub combined_seal_fnv64: u64,
}

impl ProjectArchiveManifest {
    pub fn build(
        project_name: &str,
        summary: &Zip64ArchiveSummary,
        plan: &BrokenLinkRepairPlan,
        mappings: Vec<ArchiveMediaMapping>,
    ) -> ArchiveRelocatorResult<Self> {
        if project_name.trim().is_empty() {
            return Err(ArchiveRelocatorError::EmptyIdentifier {
                field: "project_name",
            });
        }
        if plan.manual_review_count > 0 {
            let first_blocked = match plan
                .decisions
                .values()
                .find(|d| matches!(d.action, RepairAction::RequireManualReview { .. }))
            {
                Some(d) => d.link_id.clone(),
                None => String::from("未知媒体"),
            };
            return Err(ArchiveRelocatorError::RepairPlanBlocked {
                link_id: first_blocked,
                detail: format!(
                    "仍有 {} 处断链处于待人工确认状态，无法签发最终归档清单",
                    plan.manual_review_count
                ),
            });
        }

        let mut media_mappings = BTreeMap::new();
        for item in mappings {
            media_mappings.insert(item.media_id.clone(), item);
        }

        let combined_seal_fnv64 = compute_manifest_seal(
            project_name,
            summary.manifest_fnv64,
            plan.plan_fnv64,
            &media_mappings,
        );

        Ok(Self {
            project_name: String::from(project_name),
            archive_is_zip64: summary.is_zip64,
            archive_entry_count: summary.entry_count,
            total_archive_bytes: summary.total_archive_bytes,
            volume_count: summary.volumes.len(),
            media_mappings,
            repair_plan_fnv64: plan.plan_fnv64,
            archive_manifest_fnv64: summary.manifest_fnv64,
            combined_seal_fnv64,
        })
    }

    pub fn verify_seal(&self) -> ArchiveRelocatorResult<()> {
        let computed = compute_manifest_seal(
            &self.project_name,
            self.archive_manifest_fnv64,
            self.repair_plan_fnv64,
            &self.media_mappings,
        );
        if computed != self.combined_seal_fnv64 {
            return Err(ArchiveRelocatorError::IntegrityDigestMismatch {
                detail: format!(
                    "清单签名不一致：记录值 0x{:016X}，重算值 0x{:016X}",
                    self.combined_seal_fnv64, computed
                ),
            });
        }
        Ok(())
    }
}

fn compute_manifest_seal(
    project_name: &str,
    archive_manifest_fnv64: u64,
    repair_plan_fnv64: u64,
    media_mappings: &BTreeMap<String, ArchiveMediaMapping>,
) -> u64 {
    let mut hasher = Fnv1a64Hasher::new();
    hasher.update_str(project_name);
    hasher.update_u64(archive_manifest_fnv64);
    hasher.update_u64(repair_plan_fnv64);
    for (id, mapping) in media_mappings {
        hasher.update_str(id);
        hasher.update_str(&mapping.original_canonical);
        hasher.update_str(&mapping.archive_relative_path);
    }
    hasher.finalize()
}

#[cfg(test)]
mod tests;
