use std::fmt;

const RIFF_ID: [u8; 4] = *b"RIFF";
const RF64_ID: [u8; 4] = *b"RF64";
const BW64_ID: [u8; 4] = *b"BW64";
const WAVE_ID: [u8; 4] = *b"WAVE";
const DS64_ID: [u8; 4] = *b"ds64";
const JUNK_ID: [u8; 4] = *b"JUNK";
const DATA_ID: [u8; 4] = *b"data";
const SENTINEL_U32: u32 = u32::MAX;
const CHUNK_HEADER_LEN: usize = 8;
const WAVE_HEADER_LEN: usize = 12;
const DS64_FIXED_PAYLOAD_LEN: usize = 28;
const CHUNK_SIZE64_LEN: usize = 12;
const MAX_U32_U64: u64 = u32::MAX as u64;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecError {
    BufferTooShort { needed: usize, actual: usize },
    InvalidChunkId { got: [u8; 4] },
    InvalidWaveForm { got: [u8; 4] },
    InvalidPayloadSize { size: usize },
    InvalidTableAlignment { remainder: usize },
    TableLengthMismatch { declared: u32, actual: usize },
    TrailingBytes { extra: usize },
    PayloadExceedsU32 { size: u64 },
    JunkTooSmall { available: usize, required: usize },
    ArithmeticOverflow,
    InvalidChannelCount { channels: u16 },
    InvalidSampleRate { sample_rate: u32 },
    InvalidBitDepth { bits_per_sample: u16 },
    UnalignedDataLength { byte_len: u64, block_align: u64 },
    CannotDowngradeToRiff,
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::BufferTooShort { needed, actual } => {
                write!(f, "缓冲区长度不足：需要 {needed} 字节，实际 {actual} 字节")
            }
            Self::InvalidChunkId { got } => {
                write!(f, "非法块标识：{:02X?}", got)
            }
            Self::InvalidWaveForm { got } => {
                write!(f, "非法 WAVE 表单标识：{:02X?}", got)
            }
            Self::InvalidPayloadSize { size } => {
                write!(
                    f,
                    "ds64 负载长度非法：{size} 字节，至少需要 {DS64_FIXED_PAYLOAD_LEN} 字节"
                )
            }
            Self::InvalidTableAlignment { remainder } => {
                write!(f, "ds64 扩展尺寸表未按 12 字节对齐，余数为 {remainder}")
            }
            Self::TableLengthMismatch { declared, actual } => {
                write!(
                    f,
                    "ds64 表项计数不匹配：头部声明 {declared} 项，负载实际可容纳 {actual} 项"
                )
            }
            Self::TrailingBytes { extra } => {
                write!(f, "ds64 块存在未消费的尾随字节：{extra} 字节")
            }
            Self::PayloadExceedsU32 { size } => {
                write!(f, "ds64 块负载长度超出 32 位上限：{size} 字节")
            }
            Self::JunkTooSmall {
                available,
                required,
            } => {
                write!(
                    f,
                    "JUNK 占位块空间不足：可用 {available} 字节，需要 {required} 字节"
                )
            }
            Self::ArithmeticOverflow => write!(f, "数值计算发生溢出"),
            Self::InvalidChannelCount { channels } => {
                write!(f, "声道数非法：{channels}，必须大于 0")
            }
            Self::InvalidSampleRate { sample_rate } => {
                write!(f, "采样率非法：{sample_rate}，必须大于 0")
            }
            Self::InvalidBitDepth { bits_per_sample } => {
                write!(f, "位深非法：{bits_per_sample}，必须为正整数且是 8 的倍数")
            }
            Self::UnalignedDataLength {
                byte_len,
                block_align,
            } => {
                write!(
                    f,
                    "音频数据字节长度 {byte_len} 未按帧对齐字节数 {block_align} 对齐"
                )
            }
            Self::CannotDowngradeToRiff => {
                write!(
                    f,
                    "尺寸超出 4 GiB 或包含自定义 64 位表项，无法降级为标准 RIFF"
                )
            }
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WavContainerKind {
    Riff,
    Rf64,
    Bw64,
}

impl WavContainerKind {
    pub fn chunk_id(self) -> [u8; 4] {
        match self {
            Self::Riff => RIFF_ID,
            Self::Rf64 => RF64_ID,
            Self::Bw64 => BW64_ID,
        }
    }

    pub fn from_chunk_id(id: [u8; 4]) -> Result<Self, SpecError> {
        match id {
            RIFF_ID => Ok(Self::Riff),
            RF64_ID => Ok(Self::Rf64),
            BW64_ID => Ok(Self::Bw64),
            other => Err(SpecError::InvalidChunkId { got: other }),
        }
    }

    pub fn uses_ds64(self) -> bool {
        matches!(self, Self::Rf64 | Self::Bw64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaveHeader {
    pub kind: WavContainerKind,
    pub size_field: u32,
}

impl WaveHeader {
    pub fn encode(self) -> [u8; WAVE_HEADER_LEN] {
        let mut out = [0u8; WAVE_HEADER_LEN];
        out[0..4].copy_from_slice(&self.kind.chunk_id());
        out[4..8].copy_from_slice(&self.size_field.to_le_bytes());
        out[8..12].copy_from_slice(&WAVE_ID);
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, SpecError> {
        if bytes.len() < WAVE_HEADER_LEN {
            return Err(SpecError::BufferTooShort {
                needed: WAVE_HEADER_LEN,
                actual: bytes.len(),
            });
        }
        let kind_id = [bytes[0], bytes[1], bytes[2], bytes[3]];
        let kind = WavContainerKind::from_chunk_id(kind_id)?;
        let size_field = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let form_id = [bytes[8], bytes[9], bytes[10], bytes[11]];
        if form_id != WAVE_ID {
            return Err(SpecError::InvalidWaveForm { got: form_id });
        }
        Ok(Self { kind, size_field })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkSize64 {
    pub chunk_id: [u8; 4],
    pub chunk_size: u64,
}

impl ChunkSize64 {
    pub fn new(chunk_id: [u8; 4], chunk_size: u64) -> Result<Self, SpecError> {
        if chunk_id == [0, 0, 0, 0] {
            return Err(SpecError::InvalidChunkId { got: chunk_id });
        }
        Ok(Self {
            chunk_id,
            chunk_size,
        })
    }

    pub fn encode_bytes(self) -> [u8; CHUNK_SIZE64_LEN] {
        let mut out = [0u8; CHUNK_SIZE64_LEN];
        out[0..4].copy_from_slice(&self.chunk_id);
        out[4..12].copy_from_slice(&self.chunk_size.to_le_bytes());
        out
    }

    pub fn decode_bytes(bytes: &[u8]) -> Result<Self, SpecError> {
        if bytes.len() < CHUNK_SIZE64_LEN {
            return Err(SpecError::BufferTooShort {
                needed: CHUNK_SIZE64_LEN,
                actual: bytes.len(),
            });
        }
        let chunk_id = [bytes[0], bytes[1], bytes[2], bytes[3]];
        let chunk_size = u64::from_le_bytes([
            bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9], bytes[10], bytes[11],
        ]);
        Self::new(chunk_id, chunk_size)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ds64Chunk {
    pub riff_size: u64,
    pub data_size: u64,
    pub sample_count: u64,
    pub table_entries: Vec<ChunkSize64>,
}

impl Ds64Chunk {
    pub fn new(riff_size: u64, data_size: u64, sample_count: u64) -> Self {
        Self {
            riff_size,
            data_size,
            sample_count,
            table_entries: Vec::new(),
        }
    }

    pub fn with_table(
        riff_size: u64,
        data_size: u64,
        sample_count: u64,
        table_entries: Vec<ChunkSize64>,
    ) -> Result<Self, SpecError> {
        let chunk = Self {
            riff_size,
            data_size,
            sample_count,
            table_entries,
        };
        let _ = chunk.payload_size_u32()?;
        Ok(chunk)
    }

    pub fn payload_size_u64(&self) -> Result<u64, SpecError> {
        let count = self.table_entries.len() as u64;
        let table_bytes = count
            .checked_mul(CHUNK_SIZE64_LEN as u64)
            .ok_or(SpecError::ArithmeticOverflow)?;
        (DS64_FIXED_PAYLOAD_LEN as u64)
            .checked_add(table_bytes)
            .ok_or(SpecError::ArithmeticOverflow)
    }

    pub fn payload_size_u32(&self) -> Result<u32, SpecError> {
        let size = self.payload_size_u64()?;
        u32::try_from(size).map_err(|_| SpecError::PayloadExceedsU32 { size })
    }

    pub fn total_chunk_size_u64(&self) -> Result<u64, SpecError> {
        let payload = self.payload_size_u64()?;
        (CHUNK_HEADER_LEN as u64)
            .checked_add(payload)
            .ok_or(SpecError::ArithmeticOverflow)
    }

    pub fn find_entry(&self, chunk_id: [u8; 4]) -> Option<ChunkSize64> {
        self.table_entries
            .iter()
            .copied()
            .find(|entry| entry.chunk_id == chunk_id)
    }

    pub fn upsert_entry(&mut self, entry: ChunkSize64) -> Result<(), SpecError> {
        if entry.chunk_id == [0, 0, 0, 0] {
            return Err(SpecError::InvalidChunkId {
                got: entry.chunk_id,
            });
        }
        if let Some(slot) = self
            .table_entries
            .iter_mut()
            .find(|item| item.chunk_id == entry.chunk_id)
        {
            slot.chunk_size = entry.chunk_size;
            return Ok(());
        }
        self.table_entries.push(entry);
        if let Err(err) = self.payload_size_u32() {
            let _ = self.table_entries.pop();
            return Err(err);
        }
        Ok(())
    }

    pub fn remove_entry(&mut self, chunk_id: [u8; 4]) -> Option<ChunkSize64> {
        let pos = self
            .table_entries
            .iter()
            .position(|entry| entry.chunk_id == chunk_id)?;
        Some(self.table_entries.remove(pos))
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>, SpecError> {
        let payload_len_u32 = self.payload_size_u32()?;
        let table_len =
            u32::try_from(self.table_entries.len()).map_err(|_| SpecError::PayloadExceedsU32 {
                size: self.table_entries.len() as u64,
            })?;
        let payload_len =
            usize::try_from(payload_len_u32).map_err(|_| SpecError::ArithmeticOverflow)?;
        let mut out = Vec::with_capacity(payload_len);
        out.extend_from_slice(&self.riff_size.to_le_bytes());
        out.extend_from_slice(&self.data_size.to_le_bytes());
        out.extend_from_slice(&self.sample_count.to_le_bytes());
        out.extend_from_slice(&table_len.to_le_bytes());
        for entry in &self.table_entries {
            out.extend_from_slice(&entry.encode_bytes());
        }
        Ok(out)
    }

    pub fn decode_payload(payload: &[u8]) -> Result<Self, SpecError> {
        if payload.len() < DS64_FIXED_PAYLOAD_LEN {
            return Err(SpecError::InvalidPayloadSize {
                size: payload.len(),
            });
        }
        let riff_size = u64::from_le_bytes([
            payload[0], payload[1], payload[2], payload[3], payload[4], payload[5], payload[6],
            payload[7],
        ]);
        let data_size = u64::from_le_bytes([
            payload[8],
            payload[9],
            payload[10],
            payload[11],
            payload[12],
            payload[13],
            payload[14],
            payload[15],
        ]);
        let sample_count = u64::from_le_bytes([
            payload[16],
            payload[17],
            payload[18],
            payload[19],
            payload[20],
            payload[21],
            payload[22],
            payload[23],
        ]);
        let declared_len = u32::from_le_bytes([payload[24], payload[25], payload[26], payload[27]]);
        let table_bytes = &payload[DS64_FIXED_PAYLOAD_LEN..];
        let remainder = table_bytes.len() % CHUNK_SIZE64_LEN;
        if remainder != 0 {
            return Err(SpecError::InvalidTableAlignment { remainder });
        }
        let available_entries = table_bytes.len() / CHUNK_SIZE64_LEN;
        let declared_usize =
            usize::try_from(declared_len).map_err(|_| SpecError::ArithmeticOverflow)?;
        if available_entries != declared_usize {
            return Err(SpecError::TableLengthMismatch {
                declared: declared_len,
                actual: available_entries,
            });
        }
        let mut table_entries = Vec::with_capacity(available_entries);
        let mut offset = 0usize;
        while offset < table_bytes.len() {
            let entry = ChunkSize64::decode_bytes(&table_bytes[offset..offset + CHUNK_SIZE64_LEN])?;
            table_entries.push(entry);
            offset += CHUNK_SIZE64_LEN;
        }
        Ok(Self {
            riff_size,
            data_size,
            sample_count,
            table_entries,
        })
    }

    pub fn encode_chunk(&self) -> Result<Vec<u8>, SpecError> {
        let payload_size = self.payload_size_u32()?;
        let payload = self.encode_payload()?;
        let total = CHUNK_HEADER_LEN
            .checked_add(payload.len())
            .ok_or(SpecError::ArithmeticOverflow)?;
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&DS64_ID);
        out.extend_from_slice(&payload_size.to_le_bytes());
        out.extend_from_slice(&payload);
        Ok(out)
    }

    pub fn decode_chunk(bytes: &[u8]) -> Result<Self, SpecError> {
        if bytes.len() < CHUNK_HEADER_LEN {
            return Err(SpecError::BufferTooShort {
                needed: CHUNK_HEADER_LEN,
                actual: bytes.len(),
            });
        }
        let id = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if id != DS64_ID {
            return Err(SpecError::InvalidChunkId { got: id });
        }
        let declared_payload_u32 = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let declared_payload =
            usize::try_from(declared_payload_u32).map_err(|_| SpecError::ArithmeticOverflow)?;
        if declared_payload < DS64_FIXED_PAYLOAD_LEN {
            return Err(SpecError::InvalidPayloadSize {
                size: declared_payload,
            });
        }
        let needed = CHUNK_HEADER_LEN
            .checked_add(declared_payload)
            .ok_or(SpecError::ArithmeticOverflow)?;
        if bytes.len() < needed {
            return Err(SpecError::BufferTooShort {
                needed,
                actual: bytes.len(),
            });
        }
        if bytes.len() > needed {
            return Err(SpecError::TrailingBytes {
                extra: bytes.len() - needed,
            });
        }
        Self::decode_payload(&bytes[CHUNK_HEADER_LEN..needed])
    }

    pub fn checksum_fnv1a64(&self) -> Result<u64, SpecError> {
        let encoded = self.encode_chunk()?;
        Ok(fnv1a_64(&encoded))
    }

    pub fn requires_64bit_container(&self) -> bool {
        should_use_ds64(self.riff_size, self.data_size, &self.table_entries)
    }

    pub fn can_downgrade_to_riff(&self) -> bool {
        !self.requires_64bit_container()
    }

    pub fn evaluate_upgrade(
        &self,
        preferred_64bit: WavContainerKind,
    ) -> Result<UpgradeDecision, SpecError> {
        let target_kind = if self.requires_64bit_container() {
            match preferred_64bit {
                WavContainerKind::Riff | WavContainerKind::Rf64 => WavContainerKind::Rf64,
                WavContainerKind::Bw64 => WavContainerKind::Bw64,
            }
        } else {
            WavContainerKind::Riff
        };
        if target_kind.uses_ds64() {
            let header_riff = if self.riff_size > MAX_U32_U64 {
                SENTINEL_U32
            } else {
                u32::try_from(self.riff_size).map_err(|_| SpecError::ArithmeticOverflow)?
            };
            let header_data = if self.data_size > MAX_U32_U64 {
                SENTINEL_U32
            } else {
                u32::try_from(self.data_size).map_err(|_| SpecError::ArithmeticOverflow)?
            };
            Ok(UpgradeDecision {
                target_kind,
                header_riff_size_u32: header_riff,
                header_data_size_u32: header_data,
                requires_ds64: true,
                required_junk_payload_len: self.payload_size_u32()?,
            })
        } else {
            let header_riff =
                u32::try_from(self.riff_size).map_err(|_| SpecError::ArithmeticOverflow)?;
            let header_data =
                u32::try_from(self.data_size).map_err(|_| SpecError::ArithmeticOverflow)?;
            Ok(UpgradeDecision {
                target_kind,
                header_riff_size_u32: header_riff,
                header_data_size_u32: header_data,
                requires_ds64: false,
                required_junk_payload_len: DS64_FIXED_PAYLOAD_LEN as u32,
            })
        }
    }

    pub fn downgrade_to_riff(&self) -> Result<RiffSizes, SpecError> {
        if !self.can_downgrade_to_riff() {
            return Err(SpecError::CannotDowngradeToRiff);
        }
        let riff_size = u32::try_from(self.riff_size).map_err(|_| SpecError::ArithmeticOverflow)?;
        let data_size = u32::try_from(self.data_size).map_err(|_| SpecError::ArithmeticOverflow)?;
        Ok(RiffSizes {
            riff_size,
            data_size,
            sample_count: self.sample_count,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpgradeDecision {
    pub target_kind: WavContainerKind,
    pub header_riff_size_u32: u32,
    pub header_data_size_u32: u32,
    pub requires_ds64: bool,
    pub required_junk_payload_len: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiffSizes {
    pub riff_size: u32,
    pub data_size: u32,
    pub sample_count: u64,
}

pub fn should_use_ds64(riff_size: u64, data_size: u64, table_entries: &[ChunkSize64]) -> bool {
    riff_size > MAX_U32_U64 || data_size > MAX_U32_U64 || !table_entries.is_empty()
}

pub fn data_chunk_id() -> [u8; 4] {
    DATA_ID
}

pub fn sentinel_size_u32() -> u32 {
    SENTINEL_U32
}

pub fn ds64_fixed_payload_len() -> usize {
    DS64_FIXED_PAYLOAD_LEN
}

pub fn encode_junk_placeholder(payload_len: usize) -> Result<Vec<u8>, SpecError> {
    let aligned_payload = align_even_usize(payload_len)?;
    let size_u32 = u32::try_from(aligned_payload).map_err(|_| SpecError::PayloadExceedsU32 {
        size: aligned_payload as u64,
    })?;
    let total = CHUNK_HEADER_LEN
        .checked_add(aligned_payload)
        .ok_or(SpecError::ArithmeticOverflow)?;
    let mut out = vec![0u8; total];
    out[0..4].copy_from_slice(&JUNK_ID);
    out[4..8].copy_from_slice(&size_u32.to_le_bytes());
    Ok(out)
}

pub fn can_replace_junk_in_place(junk_chunk: &[u8], ds64: &Ds64Chunk) -> Result<bool, SpecError> {
    if junk_chunk.len() < CHUNK_HEADER_LEN {
        return Err(SpecError::BufferTooShort {
            needed: CHUNK_HEADER_LEN,
            actual: junk_chunk.len(),
        });
    }
    let id = [junk_chunk[0], junk_chunk[1], junk_chunk[2], junk_chunk[3]];
    if id != JUNK_ID {
        return Err(SpecError::InvalidChunkId { got: id });
    }
    let payload_len_u32 =
        u32::from_le_bytes([junk_chunk[4], junk_chunk[5], junk_chunk[6], junk_chunk[7]]);
    let payload_len =
        usize::try_from(payload_len_u32).map_err(|_| SpecError::ArithmeticOverflow)?;
    let required =
        usize::try_from(ds64.payload_size_u32()?).map_err(|_| SpecError::ArithmeticOverflow)?;
    let total_needed = CHUNK_HEADER_LEN
        .checked_add(payload_len)
        .ok_or(SpecError::ArithmeticOverflow)?;
    if junk_chunk.len() < total_needed {
        return Err(SpecError::BufferTooShort {
            needed: total_needed,
            actual: junk_chunk.len(),
        });
    }
    Ok(payload_len >= required)
}

pub fn replace_junk_with_ds64(junk_chunk: &mut [u8], ds64: &Ds64Chunk) -> Result<(), SpecError> {
    let payload_len_u32 = if junk_chunk.len() >= CHUNK_HEADER_LEN {
        u32::from_le_bytes([junk_chunk[4], junk_chunk[5], junk_chunk[6], junk_chunk[7]])
    } else {
        return Err(SpecError::BufferTooShort {
            needed: CHUNK_HEADER_LEN,
            actual: junk_chunk.len(),
        });
    };
    let available = usize::try_from(payload_len_u32).map_err(|_| SpecError::ArithmeticOverflow)?;
    let required =
        usize::try_from(ds64.payload_size_u32()?).map_err(|_| SpecError::ArithmeticOverflow)?;
    if !can_replace_junk_in_place(junk_chunk, ds64)? {
        return Err(SpecError::JunkTooSmall {
            available,
            required,
        });
    }
    let encoded = ds64.encode_chunk()?;
    let total_end = CHUNK_HEADER_LEN
        .checked_add(available)
        .ok_or(SpecError::ArithmeticOverflow)?;
    junk_chunk[0..encoded.len()].copy_from_slice(&encoded);
    if encoded.len() < total_end {
        junk_chunk[encoded.len()..total_end].fill(0);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcmFormat {
    pub channels: u16,
    pub bits_per_sample: u16,
    pub sample_rate: u32,
}

impl PcmFormat {
    pub fn new(channels: u16, bits_per_sample: u16, sample_rate: u32) -> Result<Self, SpecError> {
        if channels == 0 {
            return Err(SpecError::InvalidChannelCount { channels });
        }
        if sample_rate == 0 {
            return Err(SpecError::InvalidSampleRate { sample_rate });
        }
        if bits_per_sample == 0 || bits_per_sample % 8 != 0 {
            return Err(SpecError::InvalidBitDepth { bits_per_sample });
        }
        Ok(Self {
            channels,
            bits_per_sample,
            sample_rate,
        })
    }

    pub fn bytes_per_sample(self) -> u64 {
        (self.bits_per_sample / 8) as u64
    }

    pub fn block_align(self) -> Result<u64, SpecError> {
        (self.channels as u64)
            .checked_mul(self.bytes_per_sample())
            .ok_or(SpecError::ArithmeticOverflow)
    }

    pub fn byte_rate(self) -> Result<u64, SpecError> {
        let align = self.block_align()?;
        align
            .checked_mul(self.sample_rate as u64)
            .ok_or(SpecError::ArithmeticOverflow)
    }

    pub fn frames_to_bytes(self, frame_count: u64) -> Result<u64, SpecError> {
        let align = self.block_align()?;
        frame_count
            .checked_mul(align)
            .ok_or(SpecError::ArithmeticOverflow)
    }

    pub fn bytes_to_frames_exact(self, byte_len: u64) -> Result<u64, SpecError> {
        let align = self.block_align()?;
        if byte_len % align != 0 {
            return Err(SpecError::UnalignedDataLength {
                byte_len,
                block_align: align,
            });
        }
        Ok(byte_len / align)
    }

    pub fn bytes_to_frames_floor(self, byte_len: u64) -> Result<u64, SpecError> {
        let align = self.block_align()?;
        Ok(byte_len / align)
    }

    pub fn frames_to_duration_ms(self, frame_count: u64) -> Result<u64, SpecError> {
        let numerator = (frame_count as u128)
            .checked_mul(1000u128)
            .ok_or(SpecError::ArithmeticOverflow)?;
        let ms = numerator / (self.sample_rate as u128);
        u64::try_from(ms).map_err(|_| SpecError::ArithmeticOverflow)
    }

    pub fn duration_ms_to_frames(self, duration_ms: u64) -> Result<u64, SpecError> {
        let numerator = (duration_ms as u128)
            .checked_mul(self.sample_rate as u128)
            .ok_or(SpecError::ArithmeticOverflow)?;
        let frames = numerator / 1000u128;
        u64::try_from(frames).map_err(|_| SpecError::ArithmeticOverflow)
    }
}

pub fn align_even_u64(size: u64) -> Result<u64, SpecError> {
    if size % 2 == 0 {
        Ok(size)
    } else {
        size.checked_add(1).ok_or(SpecError::ArithmeticOverflow)
    }
}

pub fn align_even_usize(size: usize) -> Result<usize, SpecError> {
    if size % 2 == 0 {
        Ok(size)
    } else {
        size.checked_add(1).ok_or(SpecError::ArithmeticOverflow)
    }
}

pub fn is_even_aligned_u64(size: u64) -> bool {
    size % 2 == 0
}

pub fn padding_byte_for_u64(size: u64) -> u8 {
    if size % 2 == 0 { 0 } else { 1 }
}

pub fn compute_riff_size_u64(data_size: u64, metadata_size: u64) -> Result<u64, SpecError> {
    let aligned_data = align_even_u64(data_size)?;
    let aligned_meta = align_even_u64(metadata_size)?;
    let data_chunk = (CHUNK_HEADER_LEN as u64)
        .checked_add(aligned_data)
        .ok_or(SpecError::ArithmeticOverflow)?;
    let with_meta = data_chunk
        .checked_add(aligned_meta)
        .ok_or(SpecError::ArithmeticOverflow)?;
    4u64.checked_add(with_meta)
        .ok_or(SpecError::ArithmeticOverflow)
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
