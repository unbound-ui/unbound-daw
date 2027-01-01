use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

const FOURCC_RIFF: [u8; 4] = *b"RIFF";
const FOURCC_RF64: [u8; 4] = *b"RF64";
const FOURCC_JUNK: [u8; 4] = *b"JUNK";
const FOURCC_DS64: [u8; 4] = *b"ds64";
const FOURCC_WAVE: [u8; 4] = *b"WAVE";
const FOURCC_DATA: [u8; 4] = *b"data";
const FOURCC_FMT: [u8; 4] = *b"fmt ";

const SENTINEL_U32: u32 = u32::MAX;
const CONTAINER_HEADER_LEN: usize = 12;
const CHUNK_HEADER_LEN: usize = 8;
const DS64_BASE_PAYLOAD_LEN: u32 = 28;
const DS64_TABLE_ENTRY_LEN: u32 = 12;
const MIN_DS64_TOTAL_BYTES: usize = CHUNK_HEADER_LEN + DS64_BASE_PAYLOAD_LEN as usize;
const MAX_DEFAULT_TABLE_ENTRIES: u32 = 4096;
const MAX_DEFAULT_TOTAL_FILE_BYTES: u64 = 1u64 << 50;
const FNV1A_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FourCc([u8; 4]);

impl FourCc {
    pub fn from_bytes(bytes: [u8; 4]) -> Result<Self, Rf64Ds64Error> {
        if !bytes.iter().all(|b| (0x20..=0x7e).contains(b)) {
            return Err(Rf64Ds64Error::InvalidFourCc {
                label: "块标识",
                bytes,
            });
        }
        Ok(Self(bytes))
    }

    pub fn from_slice(slice: &[u8], label: &'static str) -> Result<Self, Rf64Ds64Error> {
        if slice.len() < 4 {
            return Err(Rf64Ds64Error::BufferTooShort {
                required: 4,
                actual: slice.len(),
            });
        }
        let bytes = [slice[0], slice[1], slice[2], slice[3]];
        if !bytes.iter().all(|b| (0x20..=0x7e).contains(b)) {
            return Err(Rf64Ds64Error::InvalidFourCc { label, bytes });
        }
        Ok(Self(bytes))
    }

    pub fn as_bytes(self) -> [u8; 4] {
        self.0
    }

    pub fn is_printable_ascii(self) -> bool {
        self.0.iter().all(|b| (0x20..=0x7e).contains(b))
    }
}

impl fmt::Display for FourCc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut buf = [0u8; 4];
        for (idx, &byte) in self.0.iter().enumerate() {
            buf[idx] = if (0x20..=0x7e).contains(&byte) {
                byte
            } else {
                b'?'
            };
        }
        match std::str::from_utf8(&buf) {
            Ok(text) => f.write_str(text),
            Err(_) => f.write_str("????"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainerKind {
    Riff,
    Rf64,
}

impl ContainerKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Riff => "标准 RIFF/WAVE",
            Self::Rf64 => "超大文件 RF64/WAVE",
        }
    }

    pub fn fourcc_bytes(self) -> [u8; 4] {
        match self {
            Self::Riff => FOURCC_RIFF,
            Self::Rf64 => FOURCC_RF64,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ds64TableEntry {
    pub chunk_id: FourCc,
    pub chunk_size: u64,
}

impl Ds64TableEntry {
    pub fn new(chunk_id: FourCc, chunk_size: u64) -> Result<Self, Rf64Ds64Error> {
        let raw = chunk_id.as_bytes();
        if raw == FOURCC_RIFF || raw == FOURCC_RF64 || raw == FOURCC_DS64 || raw == FOURCC_DATA {
            return Err(Rf64Ds64Error::ReservedTableEntryId { chunk_id: raw });
        }
        Ok(Self {
            chunk_id,
            chunk_size,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ds64Chunk {
    pub riff_size64: u64,
    pub data_size64: u64,
    pub sample_count64: u64,
    pub table: Vec<Ds64TableEntry>,
}

impl Ds64Chunk {
    pub fn new(
        riff_size64: u64,
        data_size64: u64,
        sample_count64: u64,
        table: Vec<Ds64TableEntry>,
    ) -> Self {
        Self {
            riff_size64,
            data_size64,
            sample_count64,
            table,
        }
    }

    pub fn payload_size_u32(&self) -> Result<u32, Rf64Ds64Error> {
        let entry_count =
            u32::try_from(self.table.len()).map_err(|_| Rf64Ds64Error::SizeOverflow {
                context: "ds64 扩展表项数量超出 32 位上限",
            })?;
        let table_bytes =
            entry_count
                .checked_mul(DS64_TABLE_ENTRY_LEN)
                .ok_or(Rf64Ds64Error::SizeOverflow {
                    context: "ds64 扩展表字节长度溢出",
                })?;
        DS64_BASE_PAYLOAD_LEN
            .checked_add(table_bytes)
            .ok_or(Rf64Ds64Error::SizeOverflow {
                context: "ds64 载荷总长度溢出",
            })
    }

    pub fn aligned_payload_size(&self) -> Result<u64, Rf64Ds64Error> {
        let payload = u64::from(self.payload_size_u32()?);
        aligned_chunk_payload_size(payload)
    }

    pub fn total_chunk_bytes(&self) -> Result<u64, Rf64Ds64Error> {
        let aligned = self.aligned_payload_size()?;
        aligned
            .checked_add(CHUNK_HEADER_LEN as u64)
            .ok_or(Rf64Ds64Error::SizeOverflow {
                context: "ds64 块总字节长度溢出",
            })
    }

    pub fn needs_padding(&self) -> Result<bool, Rf64Ds64Error> {
        let payload = u64::from(self.payload_size_u32()?);
        Ok(chunk_padding_len(payload) != 0)
    }

    pub fn table_size_sum(&self) -> Result<u64, Rf64Ds64Error> {
        let mut total = 0u64;
        for entry in &self.table {
            let aligned = aligned_chunk_payload_size(entry.chunk_size)?;
            let with_hdr = aligned.checked_add(CHUNK_HEADER_LEN as u64).ok_or(
                Rf64Ds64Error::SizeOverflow {
                    context: "ds64 扩展块总长度累加溢出",
                },
            )?;
            total = total
                .checked_add(with_hdr)
                .ok_or(Rf64Ds64Error::SizeOverflow {
                    context: "ds64 扩展块总大小溢出",
                })?;
        }
        Ok(total)
    }

    pub fn find_table_size(&self, chunk_id: FourCc) -> Option<u64> {
        self.table
            .iter()
            .find(|entry| entry.chunk_id == chunk_id)
            .map(|entry| entry.chunk_size)
    }

    pub fn canonicalize_table(&mut self) -> Result<(), Rf64Ds64Error> {
        let mut map = BTreeMap::new();
        for entry in self.table.drain(..) {
            let raw = entry.chunk_id.as_bytes();
            if raw == FOURCC_RIFF || raw == FOURCC_RF64 || raw == FOURCC_DS64 || raw == FOURCC_DATA
            {
                return Err(Rf64Ds64Error::ReservedTableEntryId { chunk_id: raw });
            }
            if map.insert(entry.chunk_id, entry.chunk_size).is_some() {
                return Err(Rf64Ds64Error::DuplicateTableEntryId { chunk_id: raw });
            }
        }
        self.table = map
            .into_iter()
            .map(|(chunk_id, chunk_size)| Ds64TableEntry {
                chunk_id,
                chunk_size,
            })
            .collect();
        Ok(())
    }

    pub fn validate(&self, policy: &Rf64Policy) -> Result<(), Rf64Ds64Error> {
        let payload_u32 = self.payload_size_u32()?;
        let entry_count =
            u32::try_from(self.table.len()).map_err(|_| Rf64Ds64Error::SizeOverflow {
                context: "ds64 扩展表项数量超出 32 位上限",
            })?;
        if entry_count > policy.max_table_entries {
            return Err(Rf64Ds64Error::TableEntryCountOverflow {
                count: entry_count,
                max_allowed: policy.max_table_entries,
            });
        }
        if !payload_u32.is_multiple_of(4) {
            return Err(Rf64Ds64Error::ChunkSizeNotAligned {
                chunk_id: FOURCC_DS64,
                size: payload_u32,
            });
        }

        let mut seen = BTreeSet::new();
        for entry in &self.table {
            let raw = entry.chunk_id.as_bytes();
            if !entry.chunk_id.is_printable_ascii() {
                return Err(Rf64Ds64Error::InvalidFourCc {
                    label: "ds64 扩展表块标识",
                    bytes: raw,
                });
            }
            if raw == FOURCC_RIFF || raw == FOURCC_RF64 || raw == FOURCC_DS64 || raw == FOURCC_DATA
            {
                return Err(Rf64Ds64Error::ReservedTableEntryId { chunk_id: raw });
            }
            if !seen.insert(entry.chunk_id) {
                return Err(Rf64Ds64Error::DuplicateTableEntryId { chunk_id: raw });
            }
        }

        let ds64_total = u64::from(payload_u32)
            .checked_add(CHUNK_HEADER_LEN as u64)
            .ok_or(Rf64Ds64Error::SizeOverflow {
                context: "ds64 块长度计算溢出",
            })?;
        let data_aligned = aligned_chunk_payload_size(self.data_size64)?;
        let data_total = data_aligned.checked_add(CHUNK_HEADER_LEN as u64).ok_or(
            Rf64Ds64Error::SizeOverflow {
                context: "data 块长度计算溢出",
            },
        )?;
        let table_total = self.table_size_sum()?;
        let min_riff = 4u64
            .checked_add(ds64_total)
            .and_then(|v| v.checked_add(data_total))
            .and_then(|v| v.checked_add(table_total))
            .ok_or(Rf64Ds64Error::SizeOverflow {
                context: "最小 riffSize64 计算溢出",
            })?;

        if self.riff_size64 < min_riff {
            if self.riff_size64 < self.data_size64 {
                return Err(Rf64Ds64Error::RiffSmallerThanData {
                    riff_size64: self.riff_size64,
                    data_size64: self.data_size64,
                    overhead: min_riff.saturating_sub(self.data_size64),
                });
            }
            return Err(Rf64Ds64Error::InvalidRiffSize {
                riff_size64: self.riff_size64,
                min_required: min_riff,
            });
        }

        let total_file_bytes = self
            .riff_size64
            .checked_add(CHUNK_HEADER_LEN as u64)
            .ok_or(Rf64Ds64Error::SizeOverflow {
                context: "文件总字节长度溢出",
            })?;
        if total_file_bytes > policy.max_total_file_bytes {
            return Err(Rf64Ds64Error::FileSizeExceedsLimit {
                total_bytes: total_file_bytes,
                limit_bytes: policy.max_total_file_bytes,
            });
        }

        if policy.require_sample_count_match {
            let block_align = match policy.block_align {
                Some(align) if align > 0 => align,
                Some(align) => return Err(Rf64Ds64Error::InvalidBlockAlign { block_align: align }),
                None => return Err(Rf64Ds64Error::InvalidBlockAlign { block_align: 0 }),
            };
            let align_u64 = u64::from(block_align);
            let computed =
                self.sample_count64
                    .checked_mul(align_u64)
                    .ok_or(Rf64Ds64Error::SizeOverflow {
                        context: "sampleCount64 与块对齐字节数相乘溢出",
                    })?;
            if computed != self.data_size64 {
                return Err(Rf64Ds64Error::SampleCountMismatch {
                    sample_count64: self.sample_count64,
                    block_align,
                    data_size64: self.data_size64,
                });
            }
        }

        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, Rf64Ds64Error> {
        let payload_len = self.payload_size_u32()?;
        let entry_count =
            u32::try_from(self.table.len()).map_err(|_| Rf64Ds64Error::SizeOverflow {
                context: "ds64 扩展表项数量超出 32 位上限",
            })?;
        let pad = chunk_padding_len(u64::from(payload_len));
        let total = (CHUNK_HEADER_LEN as u64)
            .checked_add(u64::from(payload_len))
            .and_then(|v| v.checked_add(pad))
            .ok_or(Rf64Ds64Error::SizeOverflow {
                context: "ds64 编码缓冲区长度溢出",
            })?;
        let capacity = usize::try_from(total).map_err(|_| Rf64Ds64Error::SizeOverflow {
            context: "ds64 编码缓冲区超出平台寻址范围",
        })?;

        let mut out = Vec::with_capacity(capacity);
        out.extend_from_slice(&FOURCC_DS64);
        out.extend_from_slice(&payload_len.to_le_bytes());
        out.extend_from_slice(&self.riff_size64.to_le_bytes());
        out.extend_from_slice(&self.data_size64.to_le_bytes());
        out.extend_from_slice(&self.sample_count64.to_le_bytes());
        out.extend_from_slice(&entry_count.to_le_bytes());
        for entry in &self.table {
            out.extend_from_slice(&entry.chunk_id.as_bytes());
            out.extend_from_slice(&entry.chunk_size.to_le_bytes());
        }
        if pad == 1 {
            out.push(0);
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8], policy: &Rf64Policy) -> Result<Self, Rf64Ds64Error> {
        if bytes.len() < MIN_DS64_TOTAL_BYTES {
            return Err(Rf64Ds64Error::BufferTooShort {
                required: MIN_DS64_TOTAL_BYTES,
                actual: bytes.len(),
            });
        }
        let chunk_id = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if chunk_id != FOURCC_DS64 {
            return Err(Rf64Ds64Error::UnexpectedChunkId {
                required: FOURCC_DS64,
                actual: chunk_id,
            });
        }
        let payload_len = read_u32_le(&bytes[4..8])?;
        if payload_len < DS64_BASE_PAYLOAD_LEN {
            return Err(Rf64Ds64Error::ChunkSizeTooSmall {
                chunk_id: FOURCC_DS64,
                min: DS64_BASE_PAYLOAD_LEN,
                actual: payload_len,
            });
        }
        let pad = chunk_padding_len(u64::from(payload_len));
        let total_required_u64 = (CHUNK_HEADER_LEN as u64)
            .checked_add(u64::from(payload_len))
            .and_then(|v| v.checked_add(pad))
            .ok_or(Rf64Ds64Error::SizeOverflow {
                context: "ds64 解码所需总长度溢出",
            })?;
        let total_required =
            usize::try_from(total_required_u64).map_err(|_| Rf64Ds64Error::SizeOverflow {
                context: "ds64 解码所需总长度超出平台寻址范围",
            })?;
        if bytes.len() < total_required {
            return Err(Rf64Ds64Error::BufferTooShort {
                required: total_required,
                actual: bytes.len(),
            });
        }

        let riff_size64 = read_u64_le(&bytes[8..16])?;
        let data_size64 = read_u64_le(&bytes[16..24])?;
        let sample_count64 = read_u64_le(&bytes[24..32])?;
        let entry_count = read_u32_le(&bytes[32..36])?;
        if entry_count > policy.max_table_entries {
            return Err(Rf64Ds64Error::TableEntryCountOverflow {
                count: entry_count,
                max_allowed: policy.max_table_entries,
            });
        }

        let required_payload = u64::from(entry_count)
            .checked_mul(u64::from(DS64_TABLE_ENTRY_LEN))
            .and_then(|v| v.checked_add(u64::from(DS64_BASE_PAYLOAD_LEN)))
            .ok_or(Rf64Ds64Error::SizeOverflow {
                context: "ds64 扩展表所需字节长度溢出",
            })?;
        if required_payload != u64::from(payload_len) {
            return Err(Rf64Ds64Error::TableLengthMismatch {
                required_bytes: required_payload,
                actual_bytes: u64::from(payload_len),
            });
        }

        let mut table = Vec::with_capacity(entry_count as usize);
        let mut cursor = MIN_DS64_TOTAL_BYTES;
        for _ in 0..entry_count {
            let id = FourCc::from_slice(&bytes[cursor..cursor + 4], "ds64 扩展表块标识")?;
            let size = read_u64_le(&bytes[cursor + 4..cursor + 12])?;
            table.push(Ds64TableEntry {
                chunk_id: id,
                chunk_size: size,
            });
            cursor += DS64_TABLE_ENTRY_LEN as usize;
        }

        if pad == 1 {
            validate_chunk_padding(
                FourCc(FOURCC_DS64),
                u64::from(payload_len),
                &bytes[cursor..cursor + 1],
                policy.require_zero_padding,
            )?;
        }

        let chunk = Self {
            riff_size64,
            data_size64,
            sample_count64,
            table,
        };
        chunk.validate(policy)?;
        Ok(chunk)
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET;
        hash = fnv1a_update(hash, &FOURCC_DS64);
        hash = fnv1a_update(hash, &self.riff_size64.to_le_bytes());
        hash = fnv1a_update(hash, &self.data_size64.to_le_bytes());
        hash = fnv1a_update(hash, &self.sample_count64.to_le_bytes());
        hash = fnv1a_update(hash, &(self.table.len() as u64).to_le_bytes());
        for entry in &self.table {
            hash = fnv1a_update(hash, &entry.chunk_id.as_bytes());
            hash = fnv1a_update(hash, &entry.chunk_size.to_le_bytes());
        }
        hash
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rf64Policy {
    pub max_table_entries: u32,
    pub max_total_file_bytes: u64,
    pub require_sample_count_match: bool,
    pub block_align: Option<u32>,
    pub allow_downgrade_to_riff: bool,
    pub require_zero_padding: bool,
    pub safety_margin_bytes: u64,
}

impl Default for Rf64Policy {
    fn default() -> Self {
        Self {
            max_table_entries: MAX_DEFAULT_TABLE_ENTRIES,
            max_total_file_bytes: MAX_DEFAULT_TOTAL_FILE_BYTES,
            require_sample_count_match: false,
            block_align: None,
            allow_downgrade_to_riff: true,
            require_zero_padding: true,
            safety_margin_bytes: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverflowReason {
    RiffExceedsU32,
    DataExceedsU32,
    ExtraChunkExceedsU32 { chunk_id: FourCc },
    SafetyMarginReached,
    ForceRf64Policy,
}

impl OverflowReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RiffExceedsU32 => "RIFF 总尺寸超过 32 位上限",
            Self::DataExceedsU32 => "data 块尺寸超过 32 位上限",
            Self::ExtraChunkExceedsU32 { .. } => "扩展块尺寸超过 32 位上限",
            Self::SafetyMarginReached => "触及 32 位安全余量阈值",
            Self::ForceRf64Policy => "策略强制使用 RF64 容器",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SizeResolution {
    StandardRiff {
        riff_size32: u32,
        data_size32: u32,
        sample_count32: Option<u32>,
    },
    PromotedRf64 {
        riff_size32: u32,
        data_size32: u32,
        ds64: Ds64Chunk,
        reasons: Vec<OverflowReason>,
    },
    DowngradedRiff {
        riff_size32: u32,
        data_size32: u32,
        original_ds64: Ds64Chunk,
    },
}

pub fn plan_container_encoding(
    data_size64: u64,
    sample_count64: u64,
    extra_chunks: &[Ds64TableEntry],
    non_data_overhead_bytes: u64,
    force_rf64: bool,
    policy: &Rf64Policy,
) -> Result<SizeResolution, Rf64Ds64Error> {
    let data_aligned = aligned_chunk_payload_size(data_size64)?;
    let data_total =
        data_aligned
            .checked_add(CHUNK_HEADER_LEN as u64)
            .ok_or(Rf64Ds64Error::SizeOverflow {
                context: "data 块总字节长度溢出",
            })?;

    let mut extra_total = 0u64;
    let mut table_entries = Vec::new();
    let mut reasons = Vec::new();

    if force_rf64 {
        reasons.push(OverflowReason::ForceRf64Policy);
    }
    if data_size64 > u64::from(SENTINEL_U32) {
        reasons.push(OverflowReason::DataExceedsU32);
    }

    for entry in extra_chunks {
        let raw = entry.chunk_id.as_bytes();
        if raw == FOURCC_RIFF || raw == FOURCC_RF64 || raw == FOURCC_DS64 || raw == FOURCC_DATA {
            return Err(Rf64Ds64Error::ReservedTableEntryId { chunk_id: raw });
        }
        let aligned = aligned_chunk_payload_size(entry.chunk_size)?;
        let with_hdr =
            aligned
                .checked_add(CHUNK_HEADER_LEN as u64)
                .ok_or(Rf64Ds64Error::SizeOverflow {
                    context: "扩展块总长度累加溢出",
                })?;
        extra_total = extra_total
            .checked_add(with_hdr)
            .ok_or(Rf64Ds64Error::SizeOverflow {
                context: "扩展块集合总长度溢出",
            })?;
        if entry.chunk_size > u64::from(SENTINEL_U32) {
            reasons.push(OverflowReason::ExtraChunkExceedsU32 {
                chunk_id: entry.chunk_id,
            });
            table_entries.push(*entry);
        }
    }

    let riff_without_ds64 = 4u64
        .checked_add(non_data_overhead_bytes)
        .and_then(|v| v.checked_add(data_total))
        .and_then(|v| v.checked_add(extra_total))
        .ok_or(Rf64Ds64Error::SizeOverflow {
            context: "RIFF 尺寸计算溢出",
        })?;

    let effective_u32_limit = u64::from(SENTINEL_U32).saturating_sub(policy.safety_margin_bytes);
    if riff_without_ds64 > u64::from(SENTINEL_U32) {
        reasons.push(OverflowReason::RiffExceedsU32);
    } else if policy.safety_margin_bytes > 0 && riff_without_ds64 >= effective_u32_limit {
        reasons.push(OverflowReason::SafetyMarginReached);
    }

    if reasons.is_empty() {
        let riff_size32 =
            u32::try_from(riff_without_ds64).map_err(|_| Rf64Ds64Error::SizeOverflow {
                context: "标准 RIFF 尺寸转换 32 位失败",
            })?;
        let data_size32 = u32::try_from(data_size64).map_err(|_| Rf64Ds64Error::SizeOverflow {
            context: "标准 data 块尺寸转换 32 位失败",
        })?;
        let total_file_bytes = riff_without_ds64
            .checked_add(CHUNK_HEADER_LEN as u64)
            .ok_or(Rf64Ds64Error::SizeOverflow {
                context: "标准 RIFF 总文件长度溢出",
            })?;
        if total_file_bytes > policy.max_total_file_bytes {
            return Err(Rf64Ds64Error::FileSizeExceedsLimit {
                total_bytes: total_file_bytes,
                limit_bytes: policy.max_total_file_bytes,
            });
        }
        return Ok(SizeResolution::StandardRiff {
            riff_size32,
            data_size32,
            sample_count32: u32::try_from(sample_count64).ok(),
        });
    }

    let mut ds64 = Ds64Chunk::new(0, data_size64, sample_count64, table_entries);
    ds64.canonicalize_table()?;
    let ds64_total = ds64.total_chunk_bytes()?;
    let riff_size64 =
        riff_without_ds64
            .checked_add(ds64_total)
            .ok_or(Rf64Ds64Error::SizeOverflow {
                context: "RF64 riffSize64 累加 ds64 块长度溢出",
            })?;
    ds64.riff_size64 = riff_size64;
    ds64.validate(policy)?;

    Ok(SizeResolution::PromotedRf64 {
        riff_size32: SENTINEL_U32,
        data_size32: SENTINEL_U32,
        ds64,
        reasons,
    })
}

pub fn can_ds64_downgrade_to_riff(ds64: &Ds64Chunk) -> bool {
    let ds64_bytes = match ds64.total_chunk_bytes() {
        Ok(val) => val,
        Err(_) => return false,
    };
    let reduced_riff = ds64.riff_size64.saturating_sub(ds64_bytes);
    if reduced_riff >= u64::from(SENTINEL_U32) || ds64.data_size64 >= u64::from(SENTINEL_U32) {
        return false;
    }
    ds64.table
        .iter()
        .all(|entry| entry.chunk_size < u64::from(SENTINEL_U32))
}

pub fn try_downgrade_ds64_to_riff(
    ds64: &Ds64Chunk,
    policy: &Rf64Policy,
) -> Result<SizeResolution, Rf64Ds64Error> {
    ds64.validate(policy)?;
    if !policy.allow_downgrade_to_riff {
        return Err(Rf64Ds64Error::DowngradeDisallowed {
            reason: "当前策略禁止将 RF64 回退为标准 RIFF",
        });
    }
    if ds64.data_size64 >= u64::from(SENTINEL_U32) {
        return Err(Rf64Ds64Error::DowngradeDisallowed {
            reason: "dataSize64 达到或超过 32 位上限，无法回退为 RIFF",
        });
    }
    if ds64
        .table
        .iter()
        .any(|entry| entry.chunk_size >= u64::from(SENTINEL_U32))
    {
        return Err(Rf64Ds64Error::DowngradeDisallowed {
            reason: "ds64 扩展表中存在达到 32 位上限的块，无法回退为 RIFF",
        });
    }
    let ds64_bytes = ds64.total_chunk_bytes()?;
    let reduced_riff =
        ds64.riff_size64
            .checked_sub(ds64_bytes)
            .ok_or(Rf64Ds64Error::InvalidRiffSize {
                riff_size64: ds64.riff_size64,
                min_required: ds64_bytes,
            })?;
    if reduced_riff >= u64::from(SENTINEL_U32) {
        return Err(Rf64Ds64Error::DowngradeDisallowed {
            reason: "移除 ds64 块后的 RIFF 尺寸仍超过 32 位上限",
        });
    }
    let riff_size32 = u32::try_from(reduced_riff).map_err(|_| Rf64Ds64Error::SizeOverflow {
        context: "回退 RIFF 尺寸转换 32 位失败",
    })?;
    let data_size32 = u32::try_from(ds64.data_size64).map_err(|_| Rf64Ds64Error::SizeOverflow {
        context: "回退 data 尺寸转换 32 位失败",
    })?;
    Ok(SizeResolution::DowngradedRiff {
        riff_size32,
        data_size32,
        original_ds64: ds64.clone(),
    })
}

pub fn chunk_padding_len(payload_size: u64) -> u64 {
    payload_size & 1
}

pub fn aligned_chunk_payload_size(payload_size: u64) -> Result<u64, Rf64Ds64Error> {
    let pad = chunk_padding_len(payload_size);
    payload_size
        .checked_add(pad)
        .ok_or(Rf64Ds64Error::SizeOverflow {
            context: "块偶数字节对齐长度溢出",
        })
}

pub fn aligned_chunk_total_bytes(payload_size: u64) -> Result<u64, Rf64Ds64Error> {
    let aligned = aligned_chunk_payload_size(payload_size)?;
    aligned
        .checked_add(CHUNK_HEADER_LEN as u64)
        .ok_or(Rf64Ds64Error::SizeOverflow {
            context: "块含头部总长度溢出",
        })
}

pub fn validate_chunk_padding(
    chunk_id: FourCc,
    payload_size: u64,
    padding_slice: &[u8],
    require_zero: bool,
) -> Result<(), Rf64Ds64Error> {
    let needed = chunk_padding_len(payload_size);
    if needed == 0 {
        return Ok(());
    }
    if padding_slice.is_empty() {
        return Err(Rf64Ds64Error::MissingPaddingByte {
            chunk_id: chunk_id.as_bytes(),
            size: payload_size,
        });
    }
    if require_zero && padding_slice[0] != 0 {
        return Err(Rf64Ds64Error::NonZeroPaddingByte {
            chunk_id: chunk_id.as_bytes(),
            byte: padding_slice[0],
        });
    }
    Ok(())
}

pub fn encode_junk_placeholder(payload_bytes: u32) -> Result<Vec<u8>, Rf64Ds64Error> {
    if payload_bytes < DS64_BASE_PAYLOAD_LEN {
        return Err(Rf64Ds64Error::JunkPlaceholderTooSmall {
            actual: payload_bytes,
            required: DS64_BASE_PAYLOAD_LEN,
        });
    }
    let pad = chunk_padding_len(u64::from(payload_bytes));
    let total = (CHUNK_HEADER_LEN as u64)
        .checked_add(u64::from(payload_bytes))
        .and_then(|v| v.checked_add(pad))
        .ok_or(Rf64Ds64Error::SizeOverflow {
            context: "JUNK 占位块总长度溢出",
        })?;
    let cap = usize::try_from(total).map_err(|_| Rf64Ds64Error::SizeOverflow {
        context: "JUNK 占位块长度超出平台寻址范围",
    })?;
    let mut out = vec![0u8; cap];
    out[0..4].copy_from_slice(&FOURCC_JUNK);
    out[4..8].copy_from_slice(&payload_bytes.to_le_bytes());
    Ok(out)
}

pub fn promote_junk_header_to_ds64(
    header_bytes: &mut [u8],
    ds64: &Ds64Chunk,
    policy: &Rf64Policy,
) -> Result<(), Rf64Ds64Error> {
    ds64.validate(policy)?;
    let encoded_ds64 = ds64.encode()?;
    let min_needed = CONTAINER_HEADER_LEN + encoded_ds64.len();
    if header_bytes.len() < min_needed {
        return Err(Rf64Ds64Error::BufferTooShort {
            required: min_needed,
            actual: header_bytes.len(),
        });
    }

    let container_id = [
        header_bytes[0],
        header_bytes[1],
        header_bytes[2],
        header_bytes[3],
    ];
    if container_id != FOURCC_RIFF && container_id != FOURCC_RF64 {
        return Err(Rf64Ds64Error::UnsupportedContainerId {
            bytes: container_id,
        });
    }
    let form_type = [
        header_bytes[8],
        header_bytes[9],
        header_bytes[10],
        header_bytes[11],
    ];
    if form_type != FOURCC_WAVE {
        return Err(Rf64Ds64Error::UnsupportedFormType { bytes: form_type });
    }
    let first_chunk_id = [
        header_bytes[12],
        header_bytes[13],
        header_bytes[14],
        header_bytes[15],
    ];
    if first_chunk_id != FOURCC_JUNK {
        return Err(Rf64Ds64Error::InvalidChunkLayoutOrder {
            detail: "原地升级要求首个子块必须是 JUNK 占位块",
        });
    }
    let junk_payload = read_u32_le(&header_bytes[16..20])?;
    let ds64_payload = ds64.payload_size_u32()?;
    if junk_payload < ds64_payload {
        return Err(Rf64Ds64Error::JunkPlaceholderTooSmall {
            actual: junk_payload,
            required: ds64_payload,
        });
    }

    header_bytes[0..4].copy_from_slice(&FOURCC_RF64);
    header_bytes[4..8].copy_from_slice(&SENTINEL_U32.to_le_bytes());
    header_bytes[8..12].copy_from_slice(&FOURCC_WAVE);
    let end = CONTAINER_HEADER_LEN + encoded_ds64.len();
    header_bytes[CONTAINER_HEADER_LEN..end].copy_from_slice(&encoded_ds64);
    if junk_payload > ds64_payload {
        let extra_end = CONTAINER_HEADER_LEN + CHUNK_HEADER_LEN + junk_payload as usize;
        if header_bytes.len() >= extra_end {
            header_bytes[end..extra_end].fill(0);
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rf64ContainerHeader {
    pub container_kind: ContainerKind,
    pub riff_size32: u32,
    pub form_type: FourCc,
    pub ds64: Option<Ds64Chunk>,
    pub fmt_chunk_seen: bool,
    pub data_size32: u32,
}

impl Rf64ContainerHeader {
    pub fn encode_prefix(&self, policy: &Rf64Policy) -> Result<Vec<u8>, Rf64Ds64Error> {
        if self.form_type.as_bytes() != FOURCC_WAVE {
            return Err(Rf64Ds64Error::UnsupportedFormType {
                bytes: self.form_type.as_bytes(),
            });
        }
        let mut out = Vec::new();
        out.extend_from_slice(&self.container_kind.fourcc_bytes());
        match self.container_kind {
            ContainerKind::Riff => {
                if self.riff_size32 == SENTINEL_U32 {
                    return Err(Rf64Ds64Error::UnexpectedSentinelInRiff { field: "riffSize" });
                }
                if self.data_size32 == SENTINEL_U32 {
                    return Err(Rf64Ds64Error::UnexpectedSentinelInRiff { field: "dataSize" });
                }
                out.extend_from_slice(&self.riff_size32.to_le_bytes());
                out.extend_from_slice(&self.form_type.as_bytes());
            }
            ContainerKind::Rf64 => {
                if self.riff_size32 != SENTINEL_U32 {
                    return Err(Rf64Ds64Error::SentinelRequiredInRf64 {
                        field: "riffSize",
                        actual: self.riff_size32,
                    });
                }
                if self.data_size32 != SENTINEL_U32 {
                    return Err(Rf64Ds64Error::SentinelRequiredInRf64 {
                        field: "dataSize",
                        actual: self.data_size32,
                    });
                }
                let ds64 = self
                    .ds64
                    .as_ref()
                    .ok_or(Rf64Ds64Error::InvalidChunkLayoutOrder {
                        detail: "RF64 容器头部必须紧跟 ds64 块",
                    })?;
                ds64.validate(policy)?;
                let ds64_bytes = ds64.encode()?;
                out.extend_from_slice(&SENTINEL_U32.to_le_bytes());
                out.extend_from_slice(&self.form_type.as_bytes());
                out.extend_from_slice(&ds64_bytes);
            }
        }
        Ok(out)
    }

    pub fn decode_prefix(bytes: &[u8], policy: &Rf64Policy) -> Result<Self, Rf64Ds64Error> {
        if bytes.len() < CONTAINER_HEADER_LEN {
            return Err(Rf64Ds64Error::BufferTooShort {
                required: CONTAINER_HEADER_LEN,
                actual: bytes.len(),
            });
        }
        let container_id = [bytes[0], bytes[1], bytes[2], bytes[3]];
        let container_kind = match container_id {
            FOURCC_RIFF => ContainerKind::Riff,
            FOURCC_RF64 => ContainerKind::Rf64,
            other => return Err(Rf64Ds64Error::UnsupportedContainerId { bytes: other }),
        };
        let riff_size32 = read_u32_le(&bytes[4..8])?;
        let form_type = FourCc::from_slice(&bytes[8..12], "容器表单类型")?;
        if form_type.as_bytes() != FOURCC_WAVE {
            return Err(Rf64Ds64Error::UnsupportedFormType {
                bytes: form_type.as_bytes(),
            });
        }

        match container_kind {
            ContainerKind::Riff => {
                if riff_size32 == SENTINEL_U32 {
                    return Err(Rf64Ds64Error::UnexpectedSentinelInRiff { field: "riffSize" });
                }
                let mut fmt_seen = false;
                let mut data_size32 = 0u32;
                let mut cursor = CONTAINER_HEADER_LEN;
                while cursor + CHUNK_HEADER_LEN <= bytes.len() {
                    let id = [
                        bytes[cursor],
                        bytes[cursor + 1],
                        bytes[cursor + 2],
                        bytes[cursor + 3],
                    ];
                    let size = read_u32_le(&bytes[cursor + 4..cursor + 8])?;
                    if id == FOURCC_DS64 {
                        return Err(Rf64Ds64Error::InvalidChunkLayoutOrder {
                            detail: "标准 RIFF 容器不应包含 ds64 块",
                        });
                    }
                    if id == FOURCC_FMT {
                        fmt_seen = true;
                    }
                    if id == FOURCC_DATA {
                        if size == SENTINEL_U32 {
                            return Err(Rf64Ds64Error::UnexpectedSentinelInRiff {
                                field: "dataSize",
                            });
                        }
                        data_size32 = size;
                        break;
                    }
                    let aligned = aligned_chunk_payload_size(u64::from(size))?;
                    let step = aligned.checked_add(CHUNK_HEADER_LEN as u64).ok_or(
                        Rf64Ds64Error::SizeOverflow {
                            context: "RIFF 子块偏移累加溢出",
                        },
                    )?;
                    let step_usize =
                        usize::try_from(step).map_err(|_| Rf64Ds64Error::SizeOverflow {
                            context: "RIFF 子块偏移超出平台寻址范围",
                        })?;
                    cursor = cursor
                        .checked_add(step_usize)
                        .ok_or(Rf64Ds64Error::SizeOverflow {
                            context: "RIFF 扫描游标溢出",
                        })?;
                }
                Ok(Self {
                    container_kind,
                    riff_size32,
                    form_type,
                    ds64: None,
                    fmt_chunk_seen: fmt_seen,
                    data_size32,
                })
            }
            ContainerKind::Rf64 => {
                if riff_size32 != SENTINEL_U32 {
                    return Err(Rf64Ds64Error::SentinelRequiredInRf64 {
                        field: "riffSize",
                        actual: riff_size32,
                    });
                }
                let ds64 = Ds64Chunk::decode(&bytes[CONTAINER_HEADER_LEN..], policy)?;
                let ds64_bytes = usize::try_from(ds64.total_chunk_bytes()?).map_err(|_| {
                    Rf64Ds64Error::SizeOverflow {
                        context: "ds64 块字节数超出平台寻址范围",
                    }
                })?;
                let mut cursor = CONTAINER_HEADER_LEN + ds64_bytes;
                let mut fmt_seen = false;
                let mut data_size32 = SENTINEL_U32;
                while cursor + CHUNK_HEADER_LEN <= bytes.len() {
                    let id = [
                        bytes[cursor],
                        bytes[cursor + 1],
                        bytes[cursor + 2],
                        bytes[cursor + 3],
                    ];
                    let size = read_u32_le(&bytes[cursor + 4..cursor + 8])?;
                    if id == FOURCC_DS64 {
                        return Err(Rf64Ds64Error::InvalidChunkLayoutOrder {
                            detail: "RF64 容器中不得出现重复的 ds64 块",
                        });
                    }
                    if id == FOURCC_FMT {
                        fmt_seen = true;
                    }
                    if id == FOURCC_DATA {
                        if size != SENTINEL_U32 {
                            return Err(Rf64Ds64Error::SentinelRequiredInRf64 {
                                field: "dataSize",
                                actual: size,
                            });
                        }
                        data_size32 = size;
                        break;
                    }
                    let effective_size = match ds64.find_table_size(FourCc(id)) {
                        Some(s) if size == SENTINEL_U32 => s,
                        _ => u64::from(size),
                    };
                    let aligned = aligned_chunk_payload_size(effective_size)?;
                    let step = aligned.checked_add(CHUNK_HEADER_LEN as u64).ok_or(
                        Rf64Ds64Error::SizeOverflow {
                            context: "RF64 子块偏移累加溢出",
                        },
                    )?;
                    let step_usize =
                        usize::try_from(step).map_err(|_| Rf64Ds64Error::SizeOverflow {
                            context: "RF64 子块偏移超出平台寻址范围",
                        })?;
                    cursor = cursor
                        .checked_add(step_usize)
                        .ok_or(Rf64Ds64Error::SizeOverflow {
                            context: "RF64 扫描游标溢出",
                        })?;
                }
                Ok(Self {
                    container_kind,
                    riff_size32,
                    form_type,
                    ds64: Some(ds64),
                    fmt_chunk_seen: fmt_seen,
                    data_size32,
                })
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ds64ValidationReport {
    pub container_kind: ContainerKind,
    pub riff_size64: u64,
    pub data_size64: u64,
    pub sample_count64: u64,
    pub table_entry_count: usize,
    pub total_file_bytes: u64,
    pub padding_bytes_required: u64,
    pub uses_u32_sentinel: bool,
    pub can_downgrade_to_riff: bool,
    pub digest_fnv1a64: u64,
}

pub fn inspect_ds64_header(
    ds64: &Ds64Chunk,
    declared_file_bytes: Option<u64>,
    policy: &Rf64Policy,
) -> Result<Ds64ValidationReport, Rf64Ds64Error> {
    ds64.validate(policy)?;
    let total_file_bytes = ds64
        .riff_size64
        .checked_add(CHUNK_HEADER_LEN as u64)
        .ok_or(Rf64Ds64Error::SizeOverflow {
            context: "文件总字节长度溢出",
        })?;
    if let Some(declared) = declared_file_bytes
        && declared != total_file_bytes
    {
        return Err(Rf64Ds64Error::DeclaredFileSizeMismatch {
            declared_total: declared,
            actual_total: total_file_bytes,
        });
    }
    let mut padding_bytes_required = chunk_padding_len(ds64.data_size64);
    padding_bytes_required += chunk_padding_len(u64::from(ds64.payload_size_u32()?));
    for entry in &ds64.table {
        padding_bytes_required += chunk_padding_len(entry.chunk_size);
    }
    let uses_u32_sentinel = ds64.riff_size64 >= u64::from(SENTINEL_U32)
        || ds64.data_size64 >= u64::from(SENTINEL_U32)
        || ds64
            .table
            .iter()
            .any(|entry| entry.chunk_size >= u64::from(SENTINEL_U32));
    Ok(Ds64ValidationReport {
        container_kind: ContainerKind::Rf64,
        riff_size64: ds64.riff_size64,
        data_size64: ds64.data_size64,
        sample_count64: ds64.sample_count64,
        table_entry_count: ds64.table.len(),
        total_file_bytes,
        padding_bytes_required,
        uses_u32_sentinel,
        can_downgrade_to_riff: can_ds64_downgrade_to_riff(ds64),
        digest_fnv1a64: ds64.fingerprint_fnv1a64(),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rf64Ds64Error {
    BufferTooShort {
        required: usize,
        actual: usize,
    },
    InvalidFourCc {
        label: &'static str,
        bytes: [u8; 4],
    },
    UnsupportedContainerId {
        bytes: [u8; 4],
    },
    UnsupportedFormType {
        bytes: [u8; 4],
    },
    UnexpectedChunkId {
        required: [u8; 4],
        actual: [u8; 4],
    },
    ChunkSizeTooSmall {
        chunk_id: [u8; 4],
        min: u32,
        actual: u32,
    },
    ChunkSizeNotAligned {
        chunk_id: [u8; 4],
        size: u32,
    },
    TableLengthMismatch {
        required_bytes: u64,
        actual_bytes: u64,
    },
    TableEntryCountOverflow {
        count: u32,
        max_allowed: u32,
    },
    DuplicateTableEntryId {
        chunk_id: [u8; 4],
    },
    ReservedTableEntryId {
        chunk_id: [u8; 4],
    },
    InvalidRiffSize {
        riff_size64: u64,
        min_required: u64,
    },
    RiffSmallerThanData {
        riff_size64: u64,
        data_size64: u64,
        overhead: u64,
    },
    SampleCountMismatch {
        sample_count64: u64,
        block_align: u32,
        data_size64: u64,
    },
    InvalidBlockAlign {
        block_align: u32,
    },
    NonZeroPaddingByte {
        chunk_id: [u8; 4],
        byte: u8,
    },
    MissingPaddingByte {
        chunk_id: [u8; 4],
        size: u64,
    },
    SizeOverflow {
        context: &'static str,
    },
    FileSizeExceedsLimit {
        total_bytes: u64,
        limit_bytes: u64,
    },
    SentinelRequiredInRf64 {
        field: &'static str,
        actual: u32,
    },
    UnexpectedSentinelInRiff {
        field: &'static str,
    },
    DowngradeDisallowed {
        reason: &'static str,
    },
    JunkPlaceholderTooSmall {
        actual: u32,
        required: u32,
    },
    InvalidChunkLayoutOrder {
        detail: &'static str,
    },
    DeclaredFileSizeMismatch {
        declared_total: u64,
        actual_total: u64,
    },
}

impl Rf64Ds64Error {
    pub fn message_zh(&self) -> String {
        match self {
            Self::BufferTooShort { required, actual } => {
                format!("缓冲区长度不足：至少需要 {required} 字节，实际仅 {actual} 字节")
            }
            Self::InvalidFourCc { label, bytes } => {
                format!("{label}不是合法的可打印 ASCII 四字节标识：{bytes:?}")
            }
            Self::UnsupportedContainerId { bytes } => {
                format!("不支持的容器标识：{bytes:?}，仅接受 RIFF 或 RF64")
            }
            Self::UnsupportedFormType { bytes } => {
                format!("不支持的表单类型：{bytes:?}，仅接受 WAVE")
            }
            Self::UnexpectedChunkId { required, actual } => {
                format!("块标识不匹配：应为 {required:?}，实际为 {actual:?}")
            }
            Self::ChunkSizeTooSmall {
                chunk_id,
                min,
                actual,
            } => {
                format!("块 {chunk_id:?} 载荷长度过小：最小需要 {min} 字节，实际为 {actual} 字节")
            }
            Self::ChunkSizeNotAligned { chunk_id, size } => {
                format!("块 {chunk_id:?} 载荷长度 {size} 未按 4 字节对齐")
            }
            Self::TableLengthMismatch {
                required_bytes,
                actual_bytes,
            } => {
                format!(
                    "ds64 扩展表长度不一致：按表项数应为 {required_bytes} 字节，实际声明 {actual_bytes} 字节"
                )
            }
            Self::TableEntryCountOverflow { count, max_allowed } => {
                format!("ds64 扩展表项数量 {count} 超过策略上限 {max_allowed}")
            }
            Self::DuplicateTableEntryId { chunk_id } => {
                format!("ds64 扩展表存在重复的块标识：{chunk_id:?}")
            }
            Self::ReservedTableEntryId { chunk_id } => {
                format!("ds64 扩展表禁止包含保留块标识：{chunk_id:?}")
            }
            Self::InvalidRiffSize {
                riff_size64,
                min_required,
            } => {
                format!("ds64 中的 riffSize64 ({riff_size64}) 小于最小合法值 ({min_required})")
            }
            Self::RiffSmallerThanData {
                riff_size64,
                data_size64,
                overhead,
            } => {
                format!(
                    "ds64 中的 riffSize64 ({riff_size64}) 小于 dataSize64 ({data_size64})，还需至少 {overhead} 字节头开销"
                )
            }
            Self::SampleCountMismatch {
                sample_count64,
                block_align,
                data_size64,
            } => {
                format!(
                    "采样帧数与数据长度不一致：sampleCount64={sample_count64} × blockAlign={block_align} 不等于 dataSize64={data_size64}"
                )
            }
            Self::InvalidBlockAlign { block_align } => {
                format!("无效的块对齐字节数：{block_align}，必须大于 0")
            }
            Self::NonZeroPaddingByte { chunk_id, byte } => {
                format!("块 {chunk_id:?} 末尾对齐填充字节必须为 0，实际为 0x{byte:02x}")
            }
            Self::MissingPaddingByte { chunk_id, size } => {
                format!("奇数长度块 {chunk_id:?}（{size} 字节）缺少末尾 1 字节对齐填充")
            }
            Self::SizeOverflow { context } => format!("尺寸计算发生整数溢出：{context}"),
            Self::FileSizeExceedsLimit {
                total_bytes,
                limit_bytes,
            } => {
                format!("文件总大小 {total_bytes} 字节超过策略上限 {limit_bytes} 字节")
            }
            Self::SentinelRequiredInRf64 { field, actual } => {
                format!("RF64 头部字段 {field} 必须写入 0xFFFFFFFF 哨兵值，实际为 0x{actual:08x}")
            }
            Self::UnexpectedSentinelInRiff { field } => {
                format!("标准 RIFF 头部字段 {field} 不允许使用 0xFFFFFFFF 哨兵值")
            }
            Self::DowngradeDisallowed { reason } => format!("拒绝回退为标准 RIFF：{reason}"),
            Self::JunkPlaceholderTooSmall { actual, required } => {
                format!(
                    "JUNK 占位块容量不足：当前 {actual} 字节，升级 ds64 至少需要 {required} 字节"
                )
            }
            Self::InvalidChunkLayoutOrder { detail } => format!("块布局顺序非法：{detail}"),
            Self::DeclaredFileSizeMismatch {
                declared_total,
                actual_total,
            } => {
                format!(
                    "声明的文件总大小 {declared_total} 字节与 ds64 推导值 {actual_total} 字节不一致"
                )
            }
        }
    }
}

impl fmt::Display for Rf64Ds64Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for Rf64Ds64Error {}

fn read_u32_le(slice: &[u8]) -> Result<u32, Rf64Ds64Error> {
    if slice.len() < 4 {
        return Err(Rf64Ds64Error::BufferTooShort {
            required: 4,
            actual: slice.len(),
        });
    }
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(slice: &[u8]) -> Result<u64, Rf64Ds64Error> {
    if slice.len() < 8 {
        return Err(Rf64Ds64Error::BufferTooShort {
            required: 8,
            actual: slice.len(),
        });
    }
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}
