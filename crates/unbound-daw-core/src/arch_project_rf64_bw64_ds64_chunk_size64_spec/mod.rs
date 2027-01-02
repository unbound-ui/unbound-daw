use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const RIFF_MAX_SIZE_U32: u64 = u32::MAX as u64;
const FOUR_GIB_THRESHOLD: u64 = 1_u64 << 32;
const RF64_PLACEHOLDER_U32: u32 = u32::MAX;
const DS64_FIXED_BODY_LEN: u64 = 28;
const DS64_TABLE_ENTRY_LEN: u64 = 12;
const JUNK_MIN_PAYLOAD_LEN: u64 = DS64_FIXED_BODY_LEN;
const MAX_TABLE_ENTRIES_LIMIT: usize = 4096;
const MAX_CONTAINER_BYTES_LIMIT: u64 = i64::MAX as u64;
const RIFF_HEADER_PREFIX_BYTES: u64 = 8;

const FOURCC_RIFF: [u8; 4] = *b"RIFF";
const FOURCC_RF64: [u8; 4] = *b"RF64";
const FOURCC_BW64: [u8; 4] = *b"BW64";
const FOURCC_WAVE: [u8; 4] = *b"WAVE";
const FOURCC_JUNK: [u8; 4] = *b"JUNK";
const FOURCC_DS64: [u8; 4] = *b"ds64";
const FOURCC_DATA: [u8; 4] = *b"data";

pub fn four_gib_threshold() -> u64 {
    FOUR_GIB_THRESHOLD
}

pub fn riff_max_u32_size() -> u64 {
    RIFF_MAX_SIZE_U32
}

pub fn ds64_fixed_body_len() -> u64 {
    DS64_FIXED_BODY_LEN
}

pub fn ds64_table_entry_len() -> u64 {
    DS64_TABLE_ENTRY_LEN
}

pub fn junk_min_payload_len() -> u64 {
    JUNK_MIN_PAYLOAD_LEN
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContainerVariant {
    Riff,
    Rf64,
    Bw64,
}

impl ContainerVariant {
    pub fn fourcc(self) -> [u8; 4] {
        match self {
            Self::Riff => FOURCC_RIFF,
            Self::Rf64 => FOURCC_RF64,
            Self::Bw64 => FOURCC_BW64,
        }
    }

    pub fn from_fourcc(bytes: [u8; 4]) -> Result<Self, Ds64ValidationError> {
        if bytes == FOURCC_RIFF {
            Ok(Self::Riff)
        } else if bytes == FOURCC_RF64 {
            Ok(Self::Rf64)
        } else if bytes == FOURCC_BW64 {
            Ok(Self::Bw64)
        } else {
            Err(Ds64ValidationError::InvalidContainerHeader { found: bytes })
        }
    }

    pub fn is_extended_64(self) -> bool {
        matches!(self, Self::Rf64 | Self::Bw64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradePolicy {
    PreferRf64,
    PreferBw64,
}

impl UpgradePolicy {
    pub fn target_variant(self) -> ContainerVariant {
        match self {
            Self::PreferRf64 => ContainerVariant::Rf64,
            Self::PreferBw64 => ContainerVariant::Bw64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeState {
    Initialized,
    RecordingRiffJunk,
    UpgradingInPlace,
    FinalizedRf64,
    FinalizedBw64,
    FallbackStandardRiff,
}

impl UpgradeState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Initialized => "已初始化",
            Self::RecordingRiffJunk => "正在写入RIFF与JUNK占位",
            Self::UpgradingInPlace => "正在原地升级为64位容器",
            Self::FinalizedRf64 => "已完成RF64封口",
            Self::FinalizedBw64 => "已完成BW64封口",
            Self::FallbackStandardRiff => "已回退标准RIFF并保留JUNK",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChunkId([u8; 4]);

impl ChunkId {
    pub fn from_bytes(bytes: [u8; 4]) -> Result<Self, Ds64ValidationError> {
        if bytes.iter().all(|b| (0x20..=0x7E).contains(b)) {
            Ok(Self(bytes))
        } else {
            Err(Ds64ValidationError::InvalidChunkId { bytes })
        }
    }

    pub fn as_bytes(self) -> [u8; 4] {
        self.0
    }

    pub fn is_reserved_root(self) -> bool {
        matches!(
            self.0,
            FOURCC_RIFF
                | FOURCC_RF64
                | FOURCC_BW64
                | FOURCC_WAVE
                | FOURCC_DS64
                | FOURCC_DATA
                | FOURCC_JUNK
        )
    }
}

impl fmt::Display for ChunkId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in self.0 {
            write!(f, "{}", b as char)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkSize64Entry {
    pub chunk_id: ChunkId,
    pub chunk_size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ds64Chunk {
    pub riff_size: u64,
    pub data_size: u64,
    pub sample_count: u64,
    pub table: Vec<ChunkSize64Entry>,
}

impl Ds64Chunk {
    pub fn encoded_payload_len(&self) -> Result<u64, Ds64ValidationError> {
        if self.table.len() > MAX_TABLE_ENTRIES_LIMIT {
            return Err(Ds64ValidationError::TableLengthOverflow {
                count: self.table.len(),
                limit: MAX_TABLE_ENTRIES_LIMIT,
            });
        }
        let table_bytes = (self.table.len() as u64)
            .checked_mul(DS64_TABLE_ENTRY_LEN)
            .ok_or(Ds64ValidationError::ContainerSizeOverflow {
                value: u64::MAX,
                limit: MAX_CONTAINER_BYTES_LIMIT,
            })?;
        DS64_FIXED_BODY_LEN.checked_add(table_bytes).ok_or(
            Ds64ValidationError::ContainerSizeOverflow {
                value: u64::MAX,
                limit: MAX_CONTAINER_BYTES_LIMIT,
            },
        )
    }

    pub fn total_chunk_len(&self) -> Result<u64, Ds64ValidationError> {
        let payload = self.encoded_payload_len()?;
        RIFF_HEADER_PREFIX_BYTES.checked_add(payload).ok_or(
            Ds64ValidationError::ContainerSizeOverflow {
                value: payload,
                limit: MAX_CONTAINER_BYTES_LIMIT,
            },
        )
    }

    pub fn encode_le(&self) -> Result<Vec<u8>, Ds64ValidationError> {
        let payload_len = self.encoded_payload_len()?;
        if payload_len > RIFF_MAX_SIZE_U32 {
            return Err(Ds64ValidationError::ContainerSizeOverflow {
                value: payload_len,
                limit: RIFF_MAX_SIZE_U32,
            });
        }
        let table_count = u32::try_from(self.table.len()).map_err(|_| {
            Ds64ValidationError::TableLengthOverflow {
                count: self.table.len(),
                limit: MAX_TABLE_ENTRIES_LIMIT,
            }
        })?;
        let total = (RIFF_HEADER_PREFIX_BYTES + payload_len) as usize;
        let mut buf = Vec::with_capacity(total);
        buf.extend_from_slice(&FOURCC_DS64);
        buf.extend_from_slice(&(payload_len as u32).to_le_bytes());
        buf.extend_from_slice(&self.riff_size.to_le_bytes());
        buf.extend_from_slice(&self.data_size.to_le_bytes());
        buf.extend_from_slice(&self.sample_count.to_le_bytes());
        buf.extend_from_slice(&table_count.to_le_bytes());
        for entry in &self.table {
            buf.extend_from_slice(&entry.chunk_id.as_bytes());
            buf.extend_from_slice(&entry.chunk_size.to_le_bytes());
        }
        Ok(buf)
    }

    pub fn decode_le(chunk_bytes: &[u8]) -> Result<Self, Ds64ValidationError> {
        let min_len = (RIFF_HEADER_PREFIX_BYTES + DS64_FIXED_BODY_LEN) as usize;
        if chunk_bytes.len() < min_len {
            return Err(Ds64ValidationError::MalformedDs64Bytes {
                actual_len: chunk_bytes.len(),
                expected_min: min_len,
            });
        }
        let tag = [
            chunk_bytes[0],
            chunk_bytes[1],
            chunk_bytes[2],
            chunk_bytes[3],
        ];
        if tag != FOURCC_DS64 {
            return Err(Ds64ValidationError::InvalidChunkId { bytes: tag });
        }
        let declared_payload = read_u32_le(chunk_bytes, 4)?;
        let actual_payload = chunk_bytes.len() - 8;
        if declared_payload as usize != actual_payload {
            return Err(Ds64ValidationError::Ds64PayloadSizeMismatch {
                declared: declared_payload,
                actual: actual_payload,
            });
        }
        let riff_size = read_u64_le(chunk_bytes, 8)?;
        let data_size = read_u64_le(chunk_bytes, 16)?;
        let sample_count = read_u64_le(chunk_bytes, 24)?;
        let table_count = read_u32_le(chunk_bytes, 32)?;
        if table_count as usize > MAX_TABLE_ENTRIES_LIMIT {
            return Err(Ds64ValidationError::TableLengthOverflow {
                count: table_count as usize,
                limit: MAX_TABLE_ENTRIES_LIMIT,
            });
        }
        let remaining = chunk_bytes.len() - 36;
        let expected_table_bytes = (table_count as usize)
            .checked_mul(DS64_TABLE_ENTRY_LEN as usize)
            .ok_or(Ds64ValidationError::Ds64TableCountMismatch {
                declared: table_count,
                remaining_bytes: remaining,
            })?;
        if remaining != expected_table_bytes {
            return Err(Ds64ValidationError::Ds64TableCountMismatch {
                declared: table_count,
                remaining_bytes: remaining,
            });
        }
        let mut table = Vec::with_capacity(table_count as usize);
        let mut offset = 36_usize;
        for _ in 0..table_count {
            let id_bytes = [
                chunk_bytes[offset],
                chunk_bytes[offset + 1],
                chunk_bytes[offset + 2],
                chunk_bytes[offset + 3],
            ];
            let chunk_id = ChunkId::from_bytes(id_bytes)?;
            let chunk_size = read_u64_le(chunk_bytes, offset + 4)?;
            table.push(ChunkSize64Entry {
                chunk_id,
                chunk_size,
            });
            offset += DS64_TABLE_ENTRY_LEN as usize;
        }
        Ok(Self {
            riff_size,
            data_size,
            sample_count,
            table,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavHeaderFrame {
    pub container_id: [u8; 4],
    pub riff_size_field: u32,
    pub form_type: [u8; 4],
    pub second_chunk_id: [u8; 4],
    pub second_chunk_size_field: u32,
    pub data_chunk_size_field: u32,
}

impl WavHeaderFrame {
    pub fn encode_prefix_le(&self) -> [u8; 20] {
        let mut out = [0_u8; 20];
        out[0..4].copy_from_slice(&self.container_id);
        out[4..8].copy_from_slice(&self.riff_size_field.to_le_bytes());
        out[8..12].copy_from_slice(&self.form_type);
        out[12..16].copy_from_slice(&self.second_chunk_id);
        out[16..20].copy_from_slice(&self.second_chunk_size_field.to_le_bytes());
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioWriteMetrics {
    pub total_file_bytes: u64,
    pub data_payload_bytes: u64,
    pub total_sample_frames: u64,
    pub extra_chunks: BTreeMap<ChunkId, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinalizationPlan {
    pub target_variant: ContainerVariant,
    pub state: UpgradeState,
    pub header_frame: WavHeaderFrame,
    pub ds64_chunk: Option<Ds64Chunk>,
    pub kept_junk_payload_len: Option<u64>,
    pub used_64bit_table_entries: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ds64ValidationError {
    InvalidChunkId {
        bytes: [u8; 4],
    },
    InvalidContainerHeader {
        found: [u8; 4],
    },
    InvalidFormType {
        found: [u8; 4],
    },
    JunkPlaceholderTooSmall {
        actual: u64,
        required: u64,
    },
    InvalidStateTransition {
        current: UpgradeState,
        action: &'static str,
    },
    RiffSizeUnderflow {
        file_bytes: u64,
    },
    RiffSizeMismatch {
        file_bytes: u64,
        riff_size: u64,
    },
    DataSizeExceedsRiff {
        data_size: u64,
        riff_size: u64,
    },
    ContainerSizeOverflow {
        value: u64,
        limit: u64,
    },
    TableLengthOverflow {
        count: usize,
        limit: usize,
    },
    DuplicateTableEntry {
        chunk_id: ChunkId,
    },
    ForbiddenTableEntry {
        chunk_id: ChunkId,
    },
    TableEntryBelowThreshold {
        chunk_id: ChunkId,
        size: u64,
    },
    TableCapacityInsufficient {
        needed: u64,
        available: u64,
    },
    MalformedDs64Bytes {
        actual_len: usize,
        expected_min: usize,
    },
    Ds64PayloadSizeMismatch {
        declared: u32,
        actual: usize,
    },
    Ds64TableCountMismatch {
        declared: u32,
        remaining_bytes: usize,
    },
    ZeroSampleCountWithAudioData {
        data_size: u64,
    },
    SampleCountWithEmptyData {
        sample_count: u64,
    },
    InvalidBlockAlign {
        block_align: u32,
    },
    DataSizeNotFrameAligned {
        data_size: u64,
        block_align: u32,
    },
    SampleCountFrameMismatch {
        sample_count: u64,
        expected_frames: u64,
    },
    ExtendedHeaderMissingPlaceholder {
        riff_size_field: u32,
        data_size_field: u32,
    },
    StandardHeaderUnexpectedPlaceholder {
        second_chunk_id: [u8; 4],
    },
    StandardHeaderUnexpectedOverflow {
        file_bytes: u64,
        data_bytes: u64,
    },
}

impl fmt::Display for Ds64ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChunkId { bytes } => {
                write!(f, "非法的四字节块标识符：{:?}", bytes)
            }
            Self::InvalidContainerHeader { found } => {
                write!(f, "不支持的音频容器头标识：{:?}", found)
            }
            Self::InvalidFormType { found } => {
                write!(f, "音频容器格式类型必须为WAVE，实际为：{:?}", found)
            }
            Self::JunkPlaceholderTooSmall { actual, required } => {
                write!(
                    f,
                    "JUNK占位长度不足，实际{}字节，至少需要{}字节才能原地替换为ds64",
                    actual, required
                )
            }
            Self::InvalidStateTransition { current, action } => {
                write!(f, "当前状态“{}”不允许执行操作“{}”", current.label(), action)
            }
            Self::RiffSizeUnderflow { file_bytes } => {
                write!(
                    f,
                    "文件总长度{}字节小于RIFF头前缀8字节，无法计算riffSize",
                    file_bytes
                )
            }
            Self::RiffSizeMismatch {
                file_bytes,
                riff_size,
            } => {
                write!(
                    f,
                    "ds64中的riffSize({})与文件总长度减8({})不一致",
                    riff_size,
                    file_bytes.saturating_sub(RIFF_HEADER_PREFIX_BYTES)
                )
            }
            Self::DataSizeExceedsRiff {
                data_size,
                riff_size,
            } => {
                write!(
                    f,
                    "ds64中的dataSize({})超出容器riffSize({})范围",
                    data_size, riff_size
                )
            }
            Self::ContainerSizeOverflow { value, limit } => {
                write!(
                    f,
                    "块或容器长度{}超出安全上限{}，已触发溢出保护",
                    value, limit
                )
            }
            Self::TableLengthOverflow { count, limit } => {
                write!(f, "ChunkSize64Table条目数{}超出上限{}", count, limit)
            }
            Self::DuplicateTableEntry { chunk_id } => {
                write!(f, "ChunkSize64Table存在重复块条目：{}", chunk_id)
            }
            Self::ForbiddenTableEntry { chunk_id } => {
                write!(f, "ChunkSize64Table禁止登记保留块：{}", chunk_id)
            }
            Self::TableEntryBelowThreshold { chunk_id, size } => {
                write!(
                    f,
                    "扩展块{}长度{}未超过32位上限，不应写入ChunkSize64Table",
                    chunk_id, size
                )
            }
            Self::TableCapacityInsufficient { needed, available } => {
                write!(
                    f,
                    "JUNK占位容量{}字节不足以容纳升级后的ds64载荷{}字节",
                    available, needed
                )
            }
            Self::MalformedDs64Bytes {
                actual_len,
                expected_min,
            } => {
                write!(
                    f,
                    "ds64字节序列长度不足，实际{}字节，至少需要{}字节",
                    actual_len, expected_min
                )
            }
            Self::Ds64PayloadSizeMismatch { declared, actual } => {
                write!(
                    f,
                    "ds64声明载荷长度{}与实际剩余长度{}不一致",
                    declared, actual
                )
            }
            Self::Ds64TableCountMismatch {
                declared,
                remaining_bytes,
            } => {
                write!(
                    f,
                    "ds64声明表条目数{}与剩余字节数{}不匹配",
                    declared, remaining_bytes
                )
            }
            Self::ZeroSampleCountWithAudioData { data_size } => {
                write!(f, "音频数据长度{}大于0，但ds64的sampleCount为0", data_size)
            }
            Self::SampleCountWithEmptyData { sample_count } => {
                write!(f, "音频数据为空，但ds64的sampleCount为{}", sample_count)
            }
            Self::InvalidBlockAlign { block_align } => {
                write!(
                    f,
                    "音频帧对齐字节数blockAlign必须大于0，实际为{}",
                    block_align
                )
            }
            Self::DataSizeNotFrameAligned {
                data_size,
                block_align,
            } => {
                write!(
                    f,
                    "音频数据长度{}无法被帧对齐字节数{}整除",
                    data_size, block_align
                )
            }
            Self::SampleCountFrameMismatch {
                sample_count,
                expected_frames,
            } => {
                write!(
                    f,
                    "ds64的sampleCount({})与根据数据长度计算的帧数({})不一致",
                    sample_count, expected_frames
                )
            }
            Self::ExtendedHeaderMissingPlaceholder {
                riff_size_field,
                data_size_field,
            } => {
                write!(
                    f,
                    "RF64/BW64头必须将超过4GiB字段置为0xFFFFFFFF占位，实际riff={:#x}、data={:#x}",
                    riff_size_field, data_size_field
                )
            }
            Self::StandardHeaderUnexpectedPlaceholder { second_chunk_id } => {
                write!(
                    f,
                    "标准RIFF回退头不应使用ds64作为第二个块，实际为：{:?}",
                    second_chunk_id
                )
            }
            Self::StandardHeaderUnexpectedOverflow {
                file_bytes,
                data_bytes,
            } => {
                write!(
                    f,
                    "文件长度{}或音频数据长度{}已超出32位上限，禁止使用标准RIFF头",
                    file_bytes, data_bytes
                )
            }
        }
    }
}

impl Error for Ds64ValidationError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rf64UpgradeStateMachine {
    state: UpgradeState,
    policy: UpgradePolicy,
    junk_payload_capacity: u64,
    block_align: u32,
    ds64_chunk: Option<Ds64Chunk>,
    final_variant: Option<ContainerVariant>,
}

impl Rf64UpgradeStateMachine {
    pub fn new(
        policy: UpgradePolicy,
        junk_payload_capacity: u64,
        block_align: u32,
    ) -> Result<Self, Ds64ValidationError> {
        if junk_payload_capacity < JUNK_MIN_PAYLOAD_LEN {
            return Err(Ds64ValidationError::JunkPlaceholderTooSmall {
                actual: junk_payload_capacity,
                required: JUNK_MIN_PAYLOAD_LEN,
            });
        }
        if junk_payload_capacity > RIFF_MAX_SIZE_U32 {
            return Err(Ds64ValidationError::ContainerSizeOverflow {
                value: junk_payload_capacity,
                limit: RIFF_MAX_SIZE_U32,
            });
        }
        if block_align == 0 {
            return Err(Ds64ValidationError::InvalidBlockAlign { block_align });
        }
        Ok(Self {
            state: UpgradeState::Initialized,
            policy,
            junk_payload_capacity,
            block_align,
            ds64_chunk: None,
            final_variant: None,
        })
    }

    pub fn begin_recording(&mut self) -> Result<WavHeaderFrame, Ds64ValidationError> {
        if self.state != UpgradeState::Initialized {
            return Err(Ds64ValidationError::InvalidStateTransition {
                current: self.state,
                action: "开始写入占位头",
            });
        }
        self.state = UpgradeState::RecordingRiffJunk;
        Ok(WavHeaderFrame {
            container_id: FOURCC_RIFF,
            riff_size_field: 0,
            form_type: FOURCC_WAVE,
            second_chunk_id: FOURCC_JUNK,
            second_chunk_size_field: self.junk_payload_capacity as u32,
            data_chunk_size_field: 0,
        })
    }

    pub fn should_upgrade_to_64bit(
        metrics: &AudioWriteMetrics,
    ) -> Result<bool, Ds64ValidationError> {
        let riff_size = compute_riff_size(metrics.total_file_bytes)?;
        if metrics.data_payload_bytes > MAX_CONTAINER_BYTES_LIMIT {
            return Err(Ds64ValidationError::ContainerSizeOverflow {
                value: metrics.data_payload_bytes,
                limit: MAX_CONTAINER_BYTES_LIMIT,
            });
        }
        if needs_64bit_chunk_size(riff_size)
            || needs_64bit_chunk_size(metrics.data_payload_bytes)
            || metrics.total_file_bytes >= FOUR_GIB_THRESHOLD
        {
            return Ok(true);
        }
        for (&chunk_id, &size) in &metrics.extra_chunks {
            if size > MAX_CONTAINER_BYTES_LIMIT {
                return Err(Ds64ValidationError::ContainerSizeOverflow {
                    value: size,
                    limit: MAX_CONTAINER_BYTES_LIMIT,
                });
            }
            if needs_64bit_chunk_size(size) {
                if chunk_id.is_reserved_root() {
                    return Err(Ds64ValidationError::ForbiddenTableEntry { chunk_id });
                }
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn finalize(
        &mut self,
        metrics: &AudioWriteMetrics,
    ) -> Result<FinalizationPlan, Ds64ValidationError> {
        if self.state != UpgradeState::RecordingRiffJunk {
            return Err(Ds64ValidationError::InvalidStateTransition {
                current: self.state,
                action: "封口并决定升级或回退",
            });
        }
        let riff_size = compute_riff_size(metrics.total_file_bytes)?;
        validate_frame_alignment(
            metrics.data_payload_bytes,
            metrics.total_sample_frames,
            self.block_align,
        )?;
        if metrics.data_payload_bytes > riff_size {
            return Err(Ds64ValidationError::DataSizeExceedsRiff {
                data_size: metrics.data_payload_bytes,
                riff_size,
            });
        }
        let must_upgrade = Self::should_upgrade_to_64bit(metrics)?;
        if !must_upgrade {
            let header = WavHeaderFrame {
                container_id: FOURCC_RIFF,
                riff_size_field: riff_size as u32,
                form_type: FOURCC_WAVE,
                second_chunk_id: FOURCC_JUNK,
                second_chunk_size_field: self.junk_payload_capacity as u32,
                data_chunk_size_field: metrics.data_payload_bytes as u32,
            };
            self.state = UpgradeState::FallbackStandardRiff;
            self.ds64_chunk = None;
            self.final_variant = Some(ContainerVariant::Riff);
            return Ok(FinalizationPlan {
                target_variant: ContainerVariant::Riff,
                state: self.state,
                header_frame: header,
                ds64_chunk: None,
                kept_junk_payload_len: Some(self.junk_payload_capacity),
                used_64bit_table_entries: 0,
            });
        }

        self.state = UpgradeState::UpgradingInPlace;
        let table = build_table_entries(&metrics.extra_chunks)?;
        let ds64 = Ds64Chunk {
            riff_size,
            data_size: metrics.data_payload_bytes,
            sample_count: metrics.total_sample_frames,
            table,
        };
        let payload_len = ds64.encoded_payload_len()?;
        if payload_len > self.junk_payload_capacity {
            self.state = UpgradeState::RecordingRiffJunk;
            return Err(Ds64ValidationError::TableCapacityInsufficient {
                needed: payload_len,
                available: self.junk_payload_capacity,
            });
        }
        if let Err(err) = validate_ds64_chunk(&ds64, metrics.total_file_bytes, self.block_align) {
            self.state = UpgradeState::RecordingRiffJunk;
            return Err(err);
        }

        let target_variant = self.policy.target_variant();
        let riff_field = if needs_64bit_chunk_size(riff_size) {
            RF64_PLACEHOLDER_U32
        } else {
            riff_size as u32
        };
        let data_field = if needs_64bit_chunk_size(metrics.data_payload_bytes) {
            RF64_PLACEHOLDER_U32
        } else {
            metrics.data_payload_bytes as u32
        };
        let header = WavHeaderFrame {
            container_id: target_variant.fourcc(),
            riff_size_field: riff_field,
            form_type: FOURCC_WAVE,
            second_chunk_id: FOURCC_DS64,
            second_chunk_size_field: payload_len as u32,
            data_chunk_size_field: data_field,
        };
        let final_state = match target_variant {
            ContainerVariant::Rf64 => UpgradeState::FinalizedRf64,
            ContainerVariant::Bw64 => UpgradeState::FinalizedBw64,
            ContainerVariant::Riff => UpgradeState::FallbackStandardRiff,
        };
        let entry_count = ds64.table.len();
        self.state = final_state;
        self.final_variant = Some(target_variant);
        self.ds64_chunk = Some(ds64.clone());
        Ok(FinalizationPlan {
            target_variant,
            state: final_state,
            header_frame: header,
            ds64_chunk: Some(ds64),
            kept_junk_payload_len: None,
            used_64bit_table_entries: entry_count,
        })
    }

    pub fn reset_for_rewrite(&mut self) -> Result<(), Ds64ValidationError> {
        match self.state {
            UpgradeState::Initialized => Ok(()),
            UpgradeState::RecordingRiffJunk
            | UpgradeState::FinalizedRf64
            | UpgradeState::FinalizedBw64
            | UpgradeState::FallbackStandardRiff => {
                self.state = UpgradeState::Initialized;
                self.ds64_chunk = None;
                self.final_variant = None;
                Ok(())
            }
            UpgradeState::UpgradingInPlace => Err(Ds64ValidationError::InvalidStateTransition {
                current: self.state,
                action: "重置重写状态机",
            }),
        }
    }

    pub fn state(&self) -> UpgradeState {
        self.state
    }

    pub fn current_ds64(&self) -> Option<&Ds64Chunk> {
        self.ds64_chunk.as_ref()
    }

    pub fn final_variant(&self) -> Option<ContainerVariant> {
        self.final_variant
    }

    pub fn junk_payload_capacity(&self) -> u64 {
        self.junk_payload_capacity
    }
}

pub fn needs_64bit_chunk_size(byte_len: u64) -> bool {
    byte_len > RIFF_MAX_SIZE_U32
}

pub fn compute_riff_size(total_file_bytes: u64) -> Result<u64, Ds64ValidationError> {
    if total_file_bytes > MAX_CONTAINER_BYTES_LIMIT {
        return Err(Ds64ValidationError::ContainerSizeOverflow {
            value: total_file_bytes,
            limit: MAX_CONTAINER_BYTES_LIMIT,
        });
    }
    total_file_bytes
        .checked_sub(RIFF_HEADER_PREFIX_BYTES)
        .ok_or(Ds64ValidationError::RiffSizeUnderflow {
            file_bytes: total_file_bytes,
        })
}

pub fn build_table_entries(
    extra_chunks: &BTreeMap<ChunkId, u64>,
) -> Result<Vec<ChunkSize64Entry>, Ds64ValidationError> {
    let mut entries = Vec::new();
    for (&chunk_id, &chunk_size) in extra_chunks {
        if chunk_size > MAX_CONTAINER_BYTES_LIMIT {
            return Err(Ds64ValidationError::ContainerSizeOverflow {
                value: chunk_size,
                limit: MAX_CONTAINER_BYTES_LIMIT,
            });
        }
        if !needs_64bit_chunk_size(chunk_size) {
            continue;
        }
        if chunk_id.is_reserved_root() {
            return Err(Ds64ValidationError::ForbiddenTableEntry { chunk_id });
        }
        entries.push(ChunkSize64Entry {
            chunk_id,
            chunk_size,
        });
    }
    if entries.len() > MAX_TABLE_ENTRIES_LIMIT {
        return Err(Ds64ValidationError::TableLengthOverflow {
            count: entries.len(),
            limit: MAX_TABLE_ENTRIES_LIMIT,
        });
    }
    Ok(entries)
}

pub fn validate_ds64_chunk(
    chunk: &Ds64Chunk,
    total_file_bytes: u64,
    block_align: u32,
) -> Result<(), Ds64ValidationError> {
    let expected_riff = compute_riff_size(total_file_bytes)?;
    if chunk.riff_size > MAX_CONTAINER_BYTES_LIMIT {
        return Err(Ds64ValidationError::ContainerSizeOverflow {
            value: chunk.riff_size,
            limit: MAX_CONTAINER_BYTES_LIMIT,
        });
    }
    if chunk.data_size > MAX_CONTAINER_BYTES_LIMIT {
        return Err(Ds64ValidationError::ContainerSizeOverflow {
            value: chunk.data_size,
            limit: MAX_CONTAINER_BYTES_LIMIT,
        });
    }
    if chunk.riff_size != expected_riff {
        return Err(Ds64ValidationError::RiffSizeMismatch {
            file_bytes: total_file_bytes,
            riff_size: chunk.riff_size,
        });
    }
    if chunk.data_size > chunk.riff_size {
        return Err(Ds64ValidationError::DataSizeExceedsRiff {
            data_size: chunk.data_size,
            riff_size: chunk.riff_size,
        });
    }
    validate_frame_alignment(chunk.data_size, chunk.sample_count, block_align)?;
    if chunk.table.len() > MAX_TABLE_ENTRIES_LIMIT {
        return Err(Ds64ValidationError::TableLengthOverflow {
            count: chunk.table.len(),
            limit: MAX_TABLE_ENTRIES_LIMIT,
        });
    }
    let mut seen = BTreeSet::new();
    for entry in &chunk.table {
        if entry.chunk_id.is_reserved_root() {
            return Err(Ds64ValidationError::ForbiddenTableEntry {
                chunk_id: entry.chunk_id,
            });
        }
        if !seen.insert(entry.chunk_id) {
            return Err(Ds64ValidationError::DuplicateTableEntry {
                chunk_id: entry.chunk_id,
            });
        }
        if entry.chunk_size > MAX_CONTAINER_BYTES_LIMIT {
            return Err(Ds64ValidationError::ContainerSizeOverflow {
                value: entry.chunk_size,
                limit: MAX_CONTAINER_BYTES_LIMIT,
            });
        }
        if !needs_64bit_chunk_size(entry.chunk_size) {
            return Err(Ds64ValidationError::TableEntryBelowThreshold {
                chunk_id: entry.chunk_id,
                size: entry.chunk_size,
            });
        }
        if entry.chunk_size > chunk.riff_size {
            return Err(Ds64ValidationError::DataSizeExceedsRiff {
                data_size: entry.chunk_size,
                riff_size: chunk.riff_size,
            });
        }
    }
    Ok(())
}

pub fn validate_header_with_ds64(
    header: &WavHeaderFrame,
    ds64: Option<&Ds64Chunk>,
    total_file_bytes: u64,
    block_align: u32,
) -> Result<ContainerVariant, Ds64ValidationError> {
    let variant = ContainerVariant::from_fourcc(header.container_id)?;
    if header.form_type != FOURCC_WAVE {
        return Err(Ds64ValidationError::InvalidFormType {
            found: header.form_type,
        });
    }
    let expected_riff = compute_riff_size(total_file_bytes)?;
    match variant {
        ContainerVariant::Riff => {
            if header.second_chunk_id == FOURCC_DS64 {
                return Err(Ds64ValidationError::StandardHeaderUnexpectedPlaceholder {
                    second_chunk_id: header.second_chunk_id,
                });
            }
            if needs_64bit_chunk_size(expected_riff)
                || total_file_bytes >= FOUR_GIB_THRESHOLD
                || header.riff_size_field == RF64_PLACEHOLDER_U32
                || header.data_chunk_size_field == RF64_PLACEHOLDER_U32
            {
                return Err(Ds64ValidationError::StandardHeaderUnexpectedOverflow {
                    file_bytes: total_file_bytes,
                    data_bytes: header.data_chunk_size_field as u64,
                });
            }
            if header.riff_size_field as u64 != expected_riff {
                return Err(Ds64ValidationError::RiffSizeMismatch {
                    file_bytes: total_file_bytes,
                    riff_size: header.riff_size_field as u64,
                });
            }
            Ok(ContainerVariant::Riff)
        }
        ContainerVariant::Rf64 | ContainerVariant::Bw64 => {
            if header.second_chunk_id != FOURCC_DS64 {
                return Err(Ds64ValidationError::InvalidChunkId {
                    bytes: header.second_chunk_id,
                });
            }
            let chunk = ds64.ok_or(Ds64ValidationError::MalformedDs64Bytes {
                actual_len: 0,
                expected_min: (RIFF_HEADER_PREFIX_BYTES + DS64_FIXED_BODY_LEN) as usize,
            })?;
            validate_ds64_chunk(chunk, total_file_bytes, block_align)?;
            let needs_riff_placeholder = needs_64bit_chunk_size(chunk.riff_size);
            let needs_data_placeholder = needs_64bit_chunk_size(chunk.data_size);
            if needs_riff_placeholder && header.riff_size_field != RF64_PLACEHOLDER_U32 {
                return Err(Ds64ValidationError::ExtendedHeaderMissingPlaceholder {
                    riff_size_field: header.riff_size_field,
                    data_size_field: header.data_chunk_size_field,
                });
            }
            if needs_data_placeholder && header.data_chunk_size_field != RF64_PLACEHOLDER_U32 {
                return Err(Ds64ValidationError::ExtendedHeaderMissingPlaceholder {
                    riff_size_field: header.riff_size_field,
                    data_size_field: header.data_chunk_size_field,
                });
            }
            let expected_payload = chunk.encoded_payload_len()?;
            if header.second_chunk_size_field as u64 != expected_payload {
                return Err(Ds64ValidationError::Ds64PayloadSizeMismatch {
                    declared: header.second_chunk_size_field,
                    actual: expected_payload as usize,
                });
            }
            Ok(variant)
        }
    }
}

pub fn verify_roundtrip_ds64(
    chunk: &Ds64Chunk,
    total_file_bytes: u64,
    block_align: u32,
) -> Result<Ds64Chunk, Ds64ValidationError> {
    validate_ds64_chunk(chunk, total_file_bytes, block_align)?;
    let raw = chunk.encode_le()?;
    let decoded = Ds64Chunk::decode_le(&raw)?;
    validate_ds64_chunk(&decoded, total_file_bytes, block_align)?;
    Ok(decoded)
}

fn validate_frame_alignment(
    data_size: u64,
    sample_count: u64,
    block_align: u32,
) -> Result<(), Ds64ValidationError> {
    if block_align == 0 {
        return Err(Ds64ValidationError::InvalidBlockAlign { block_align });
    }
    if data_size == 0 && sample_count > 0 {
        return Err(Ds64ValidationError::SampleCountWithEmptyData { sample_count });
    }
    if data_size > 0 && sample_count == 0 {
        return Err(Ds64ValidationError::ZeroSampleCountWithAudioData { data_size });
    }
    let align_u64 = block_align as u64;
    if data_size % align_u64 != 0 {
        return Err(Ds64ValidationError::DataSizeNotFrameAligned {
            data_size,
            block_align,
        });
    }
    let expected_frames = data_size / align_u64;
    if sample_count != expected_frames {
        return Err(Ds64ValidationError::SampleCountFrameMismatch {
            sample_count,
            expected_frames,
        });
    }
    Ok(())
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, Ds64ValidationError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(Ds64ValidationError::MalformedDs64Bytes {
            actual_len: bytes.len(),
            expected_min: offset + 4,
        })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, Ds64ValidationError> {
    let slice = bytes
        .get(offset..offset + 8)
        .ok_or(Ds64ValidationError::MalformedDs64Bytes {
            actual_len: bytes.len(),
            expected_min: offset + 8,
        })?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

#[cfg(test)]
mod tests;
