use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_MAX_NESTING_DEPTH: usize = 12;
const DEFAULT_MAX_BOX_COUNT: usize = 4096;
const DEFAULT_MAX_SAMPLE_COUNT: u32 = 1_000_000;
const DEFAULT_MAX_SAMPLE_SIZE_BYTES: u32 = 16 * 1024 * 1024;
const ALAC_CONFIG_LEN: usize = 24;
const ALAC_FULLBOX_CONFIG_LEN: usize = 28;
const ALAC_MIN_SAMPLE_RATE: u32 = 8_000;
const ALAC_MAX_SAMPLE_RATE: u32 = 384_000;
const ALAC_MAX_FRAME_LENGTH: u32 = 65_536;
const MIN_BOX_HEADER_LEN: usize = 8;
const EXTENDED_BOX_HEADER_LEN: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FourCc(pub [u8; 4]);

impl FourCc {
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 4 {
            return None;
        }
        Some(Self([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub fn as_bytes(&self) -> &[u8; 4] {
        &self.0
    }

    pub fn as_ascii_lossy(&self) -> String {
        let mut out = String::with_capacity(4);
        for b in self.0 {
            if b.is_ascii_graphic() || b == b' ' {
                out.push(b as char);
            } else {
                out.push('?');
            }
        }
        out
    }

    pub fn is_alac_compatible_brand(&self) -> bool {
        matches!(
            &self.0,
            b"M4A " | b"M4B " | b"mp41" | b"mp42" | b"isom" | b"iso2" | b"qt  "
        )
    }
}

impl fmt::Debug for FourCc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("FourCc")
            .field(&self.as_ascii_lossy())
            .finish()
    }
}

impl fmt::Display for FourCc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.as_ascii_lossy())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlacSpecError {
    BufferTooShort {
        context: &'static str,
        offset: usize,
        needed: usize,
        available: usize,
    },
    InvalidBoxSize {
        box_type: String,
        offset: usize,
        size: u64,
    },
    BoxOutOfBounds {
        box_type: String,
        offset: usize,
        size: u64,
        limit: usize,
    },
    ExtendedSizeTruncated {
        box_type: String,
        offset: usize,
    },
    ExtendedSizeOverflow {
        box_type: String,
        offset: usize,
    },
    UnsupportedBoxSizeZero {
        box_type: String,
        offset: usize,
    },
    MaxNestingExceeded {
        depth: usize,
        limit: usize,
    },
    MaxBoxCountExceeded {
        count: usize,
        limit: usize,
    },
    MissingRequiredBox {
        box_type: String,
    },
    DuplicateSingletonBox {
        box_type: String,
    },
    InvalidFullBoxVersion {
        box_type: String,
        version: u8,
    },
    InvalidFtypBrand {
        major_brand: String,
    },
    InvalidAlacMagicCookie {
        reason: String,
    },
    InvalidAlacBitDepth {
        bit_depth: u8,
    },
    InvalidAlacChannels {
        channels: u8,
    },
    InvalidAlacSampleRate {
        sample_rate: u32,
    },
    InvalidAlacFrameLength {
        frame_length: u32,
    },
    InvalidStszHeader {
        reason: String,
    },
    StszCountMismatch {
        declared: u32,
        parsed: u32,
    },
    StszSampleZeroSize {
        sample_index: u32,
    },
    StszSampleExceedsLimit {
        sample_index: u32,
        size: u32,
        limit: u32,
    },
    InvalidStcoHeader {
        reason: String,
    },
    StcoCountMismatch {
        declared: u32,
        parsed: u32,
    },
    StcoNonMonotonicOffset {
        chunk_index: u32,
        previous: u64,
        current: u64,
    },
    InvalidStscHeader {
        reason: String,
    },
    InvalidStscFirstChunk {
        entry_index: u32,
        first_chunk: u32,
    },
    StscSampleMappingOverflow,
    SampleBoundaryOutOfBounds {
        sample_index: u32,
        offset: u64,
        size: u32,
        media_limit: u64,
    },
    SampleOutsideMdat {
        sample_index: u32,
        offset: u64,
        size: u32,
    },
    SampleChunkOverlap {
        previous_index: u32,
        previous_end: u64,
        next_index: u32,
        next_start: u64,
    },
    NoAlacTrackFound,
    ValidationLimitExceeded {
        reason: String,
    },
}

impl fmt::Display for AlacSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort {
                context,
                offset,
                needed,
                available,
            } => write!(
                f,
                "缓冲区长度不足（{context}）：偏移 {offset} 需要 {needed} 字节，实际剩余 {available} 字节"
            ),
            Self::InvalidBoxSize {
                box_type,
                offset,
                size,
            } => write!(
                f,
                "盒尺寸非法（{box_type}）：偏移 {offset} 处声明尺寸 {size} 小于最小头部长度"
            ),
            Self::BoxOutOfBounds {
                box_type,
                offset,
                size,
                limit,
            } => write!(
                f,
                "盒范围越界（{box_type}）：偏移 {offset} 处尺寸 {size} 超出容器边界 {limit}"
            ),
            Self::ExtendedSizeTruncated { box_type, offset } => {
                write!(f, "64 位扩展盒长度被截断（{box_type}）：偏移 {offset}")
            }
            Self::ExtendedSizeOverflow { box_type, offset } => {
                write!(f, "64 位扩展盒长度溢出（{box_type}）：偏移 {offset}")
            }
            Self::UnsupportedBoxSizeZero { box_type, offset } => {
                write!(f, "不支持零长度直到文件尾的盒（{box_type}）：偏移 {offset}")
            }
            Self::MaxNestingExceeded { depth, limit } => {
                write!(f, "盒嵌套层级 {depth} 超出上限 {limit}")
            }
            Self::MaxBoxCountExceeded { count, limit } => {
                write!(f, "解析盒数量 {count} 超出上限 {limit}")
            }
            Self::MissingRequiredBox { box_type } => {
                write!(f, "缺少必需的容器盒：{box_type}")
            }
            Self::DuplicateSingletonBox { box_type } => {
                write!(f, "检测到重复的唯一容器盒：{box_type}")
            }
            Self::InvalidFullBoxVersion { box_type, version } => {
                write!(f, "容器盒 {box_type} 的 FullBox 版本号 {version} 不受支持")
            }
            Self::InvalidFtypBrand { major_brand } => {
                write!(f, "ftyp 主品牌 {major_brand} 不兼容 ALAC MP4/M4A 规范")
            }
            Self::InvalidAlacMagicCookie { reason } => {
                write!(f, "ALAC 魔数配置块非法：{reason}")
            }
            Self::InvalidAlacBitDepth { bit_depth } => {
                write!(f, "ALAC 位深 {bit_depth} 非法，仅支持 16/20/24/32")
            }
            Self::InvalidAlacChannels { channels } => {
                write!(f, "ALAC 声道数 {channels} 非法，合法范围为 1 至 8")
            }
            Self::InvalidAlacSampleRate { sample_rate } => {
                write!(
                    f,
                    "ALAC 采样率 {sample_rate} 非法，合法范围为 8000 至 384000"
                )
            }
            Self::InvalidAlacFrameLength { frame_length } => {
                write!(f, "ALAC 帧长度 {frame_length} 非法，合法范围为 1 至 65536")
            }
            Self::InvalidStszHeader { reason } => {
                write!(f, "stsz 样本大小表头部非法：{reason}")
            }
            Self::StszCountMismatch { declared, parsed } => {
                write!(f, "stsz 样本数量不匹配：声明 {declared}，实际解析 {parsed}")
            }
            Self::StszSampleZeroSize { sample_index } => {
                write!(
                    f,
                    "stsz 第 {sample_index} 个样本大小为零，违反非空帧边界规范"
                )
            }
            Self::StszSampleExceedsLimit {
                sample_index,
                size,
                limit,
            } => write!(
                f,
                "stsz 第 {sample_index} 个样本大小 {size} 字节超出上限 {limit} 字节"
            ),
            Self::InvalidStcoHeader { reason } => {
                write!(f, "stco/co64 块偏移表头部非法：{reason}")
            }
            Self::StcoCountMismatch { declared, parsed } => {
                write!(
                    f,
                    "stco/co64 块数量不匹配：声明 {declared}，实际解析 {parsed}"
                )
            }
            Self::StcoNonMonotonicOffset {
                chunk_index,
                previous,
                current,
            } => write!(
                f,
                "stco/co64 块偏移非单调递增：块 {chunk_index} 偏移 {current} 小于前值 {previous}"
            ),
            Self::InvalidStscHeader { reason } => {
                write!(f, "stsc 样本块映射表头部非法：{reason}")
            }
            Self::InvalidStscFirstChunk {
                entry_index,
                first_chunk,
            } => write!(
                f,
                "stsc 第 {entry_index} 条首块编号 {first_chunk} 非法或未严格递增"
            ),
            Self::StscSampleMappingOverflow => {
                write!(f, "stsc 与 stco 展开样本映射时发生数量溢出")
            }
            Self::SampleBoundaryOutOfBounds {
                sample_index,
                offset,
                size,
                media_limit,
            } => write!(
                f,
                "第 {sample_index} 个样本越过文件边界：偏移 {offset}，长度 {size}，文件总长 {media_limit}"
            ),
            Self::SampleOutsideMdat {
                sample_index,
                offset,
                size,
            } => write!(
                f,
                "第 {sample_index} 个样本未落在任何 mdat 媒体数据盒内：偏移 {offset}，长度 {size}"
            ),
            Self::SampleChunkOverlap {
                previous_index,
                previous_end,
                next_index,
                next_start,
            } => write!(
                f,
                "样本区间重叠：样本 {previous_index} 结束于 {previous_end}，样本 {next_index} 起始于 {next_start}"
            ),
            Self::NoAlacTrackFound => {
                write!(f, "moov 容器内未找到有效的 ALAC 音轨")
            }
            Self::ValidationLimitExceeded { reason } => {
                write!(f, "超出校验策略上限：{reason}")
            }
        }
    }
}

impl std::error::Error for AlacSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationPolicy {
    pub max_nesting_depth: usize,
    pub max_box_count: usize,
    pub max_sample_count: u32,
    pub max_sample_size_bytes: u32,
    pub require_ftyp: bool,
    pub require_mdat_containment: bool,
    pub require_monotonic_offsets: bool,
    pub reject_zero_byte_samples: bool,
    pub reject_overlapping_samples: bool,
}

impl Default for ValidationPolicy {
    fn default() -> Self {
        Self {
            max_nesting_depth: DEFAULT_MAX_NESTING_DEPTH,
            max_box_count: DEFAULT_MAX_BOX_COUNT,
            max_sample_count: DEFAULT_MAX_SAMPLE_COUNT,
            max_sample_size_bytes: DEFAULT_MAX_SAMPLE_SIZE_BYTES,
            require_ftyp: true,
            require_mdat_containment: true,
            require_monotonic_offsets: true,
            reject_zero_byte_samples: true,
            reject_overlapping_samples: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoxHeader {
    pub box_type: FourCc,
    pub start_offset: usize,
    pub header_size: usize,
    pub total_size: u64,
    pub payload_offset: usize,
    pub payload_size: u64,
    pub end_offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FtypInfo {
    pub major_brand: FourCc,
    pub minor_version: u32,
    pub compatible_brands: Vec<FourCc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlacMagicCookie {
    pub frame_length: u32,
    pub compatible_version: u8,
    pub bit_depth: u8,
    pub pb: u8,
    pub mb: u8,
    pub kb: u8,
    pub channels: u8,
    pub max_run: u16,
    pub max_frame_bytes: u32,
    pub avg_bit_rate: u32,
    pub sample_rate: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StszTable {
    pub default_sample_size: u32,
    pub sample_count: u32,
    pub sizes: Vec<u32>,
}

impl StszTable {
    pub fn sample_size_at(&self, index: u32) -> Option<u32> {
        if index >= self.sample_count {
            return None;
        }
        if self.default_sample_size != 0 {
            Some(self.default_sample_size)
        } else {
            self.sizes.get(index as usize).copied()
        }
    }

    pub fn total_bytes(&self) -> Result<u64, AlacSpecError> {
        if self.default_sample_size != 0 {
            return (self.default_sample_size as u64)
                .checked_mul(self.sample_count as u64)
                .ok_or_else(|| AlacSpecError::ValidationLimitExceeded {
                    reason: "样本总字节数溢出".to_string(),
                });
        }
        let mut total = 0u64;
        for size in &self.sizes {
            total = total.checked_add(*size as u64).ok_or_else(|| {
                AlacSpecError::ValidationLimitExceeded {
                    reason: "样本总字节数溢出".to_string(),
                }
            })?;
        }
        Ok(total)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StcoTable {
    pub is_co64: bool,
    pub entry_count: u32,
    pub offsets: Vec<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StscEntry {
    pub first_chunk: u32,
    pub samples_per_chunk: u32,
    pub sample_description_index: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StscTable {
    pub entries: Vec<StscEntry>,
}

impl StscTable {
    pub fn samples_in_chunk(&self, chunk_one_based: u32) -> Option<u32> {
        if chunk_one_based == 0 || self.entries.is_empty() {
            return None;
        }
        let mut active = None;
        for entry in &self.entries {
            if entry.first_chunk <= chunk_one_based {
                active = Some(entry.samples_per_chunk);
            } else {
                break;
            }
        }
        active
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleSpan {
    pub sample_index: u32,
    pub chunk_index: u32,
    pub offset: u64,
    pub size: u32,
    pub end_offset: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlacTrackSummary {
    pub magic_cookie: AlacMagicCookie,
    pub stsz: StszTable,
    pub stco: StcoTable,
    pub stsc: StscTable,
    pub sample_count: u32,
    pub total_sample_bytes: u64,
    pub min_sample_size: u32,
    pub max_sample_size: u32,
    pub estimated_duration_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlacContainerReport {
    pub ftyp: Option<FtypInfo>,
    pub mdat_ranges: Vec<(u64, u64)>,
    pub box_counts: BTreeMap<String, usize>,
    pub seen_required_boxes: BTreeSet<String>,
    pub tracks: Vec<AlacTrackSummary>,
    pub validated_spans: Vec<SampleSpan>,
    pub total_boxes_parsed: usize,
}

fn read_u16_be(data: &[u8], offset: usize, context: &'static str) -> Result<u16, AlacSpecError> {
    let available = data.len().saturating_sub(offset);
    if available < 2 {
        return Err(AlacSpecError::BufferTooShort {
            context,
            offset,
            needed: 2,
            available,
        });
    }
    Ok(u16::from_be_bytes([data[offset], data[offset + 1]]))
}

fn read_u32_be(data: &[u8], offset: usize, context: &'static str) -> Result<u32, AlacSpecError> {
    let available = data.len().saturating_sub(offset);
    if available < 4 {
        return Err(AlacSpecError::BufferTooShort {
            context,
            offset,
            needed: 4,
            available,
        });
    }
    Ok(u32::from_be_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ]))
}

fn read_u64_be(data: &[u8], offset: usize, context: &'static str) -> Result<u64, AlacSpecError> {
    let available = data.len().saturating_sub(offset);
    if available < 8 {
        return Err(AlacSpecError::BufferTooShort {
            context,
            offset,
            needed: 8,
            available,
        });
    }
    Ok(u64::from_be_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
        data[offset + 4],
        data[offset + 5],
        data[offset + 6],
        data[offset + 7],
    ]))
}

pub fn parse_box_header(
    data: &[u8],
    offset: usize,
    container_end: usize,
) -> Result<BoxHeader, AlacSpecError> {
    let available = container_end.saturating_sub(offset);
    if available < MIN_BOX_HEADER_LEN {
        return Err(AlacSpecError::BufferTooShort {
            context: "容器盒头部",
            offset,
            needed: MIN_BOX_HEADER_LEN,
            available,
        });
    }
    let size32 = read_u32_be(data, offset, "容器盒长度")?;
    let box_type =
        FourCc::from_bytes(&data[offset + 4..offset + 8]).ok_or(AlacSpecError::BufferTooShort {
            context: "容器盒类型",
            offset: offset + 4,
            needed: 4,
            available: data.len().saturating_sub(offset + 4),
        })?;
    let type_label = box_type.as_ascii_lossy();

    let (header_size, total_size) = if size32 == 1 {
        if available < EXTENDED_BOX_HEADER_LEN {
            return Err(AlacSpecError::ExtendedSizeTruncated {
                box_type: type_label,
                offset,
            });
        }
        let ext = read_u64_be(data, offset + 8, "扩展容器盒长度")?;
        if ext < EXTENDED_BOX_HEADER_LEN as u64 {
            return Err(AlacSpecError::InvalidBoxSize {
                box_type: type_label,
                offset,
                size: ext,
            });
        }
        (EXTENDED_BOX_HEADER_LEN, ext)
    } else if size32 == 0 {
        return Err(AlacSpecError::UnsupportedBoxSizeZero {
            box_type: type_label,
            offset,
        });
    } else if (size32 as usize) < MIN_BOX_HEADER_LEN {
        return Err(AlacSpecError::InvalidBoxSize {
            box_type: type_label,
            offset,
            size: size32 as u64,
        });
    } else {
        (MIN_BOX_HEADER_LEN, size32 as u64)
    };

    let end_u64 = (offset as u64).checked_add(total_size).ok_or_else(|| {
        AlacSpecError::ExtendedSizeOverflow {
            box_type: type_label.clone(),
            offset,
        }
    })?;
    let end_offset = usize::try_from(end_u64).map_err(|_| AlacSpecError::ExtendedSizeOverflow {
        box_type: type_label.clone(),
        offset,
    })?;
    if end_offset > container_end {
        return Err(AlacSpecError::BoxOutOfBounds {
            box_type: type_label,
            offset,
            size: total_size,
            limit: container_end,
        });
    }
    let payload_offset = offset + header_size;
    let payload_size = total_size - header_size as u64;
    Ok(BoxHeader {
        box_type,
        start_offset: offset,
        header_size,
        total_size,
        payload_offset,
        payload_size,
        end_offset,
    })
}

pub fn parse_ftyp(payload: &[u8]) -> Result<FtypInfo, AlacSpecError> {
    if payload.len() < 8 {
        return Err(AlacSpecError::BufferTooShort {
            context: "ftyp 品牌头部",
            offset: 0,
            needed: 8,
            available: payload.len(),
        });
    }
    let major_brand = FourCc::from_bytes(&payload[0..4]).ok_or(AlacSpecError::BufferTooShort {
        context: "ftyp 主品牌",
        offset: 0,
        needed: 4,
        available: payload.len(),
    })?;
    let minor_version = read_u32_be(payload, 4, "ftyp 次版本")?;
    let mut compatible_brands = Vec::new();
    let mut pos = 8usize;
    while pos + 4 <= payload.len() {
        if let Some(brand) = FourCc::from_bytes(&payload[pos..pos + 4]) {
            compatible_brands.push(brand);
        }
        pos += 4;
    }
    let major_ok = major_brand.is_alac_compatible_brand();
    let compat_ok = compatible_brands
        .iter()
        .any(FourCc::is_alac_compatible_brand);
    if !major_ok && !compat_ok {
        return Err(AlacSpecError::InvalidFtypBrand {
            major_brand: major_brand.as_ascii_lossy(),
        });
    }
    Ok(FtypInfo {
        major_brand,
        minor_version,
        compatible_brands,
    })
}

pub fn parse_alac_magic_cookie(payload: &[u8]) -> Result<AlacMagicCookie, AlacSpecError> {
    let config = if payload.len() == ALAC_CONFIG_LEN {
        payload
    } else if payload.len() >= ALAC_FULLBOX_CONFIG_LEN {
        let version = payload[0];
        if version != 0 {
            return Err(AlacSpecError::InvalidFullBoxVersion {
                box_type: "alac".to_string(),
                version,
            });
        }
        &payload[4..4 + ALAC_CONFIG_LEN]
    } else {
        return Err(AlacSpecError::InvalidAlacMagicCookie {
            reason: format!(
                "配置块长度不足，期望至少 {ALAC_CONFIG_LEN} 字节，实际 {} 字节",
                payload.len()
            ),
        });
    };

    let frame_length = read_u32_be(config, 0, "ALAC 帧长度")?;
    if frame_length == 0 || frame_length > ALAC_MAX_FRAME_LENGTH {
        return Err(AlacSpecError::InvalidAlacFrameLength { frame_length });
    }
    let compatible_version = config[4];
    if compatible_version != 0 {
        return Err(AlacSpecError::InvalidAlacMagicCookie {
            reason: format!("不兼容的 ALAC 兼容版本号 {compatible_version}"),
        });
    }
    let bit_depth = config[5];
    if !matches!(bit_depth, 16 | 20 | 24 | 32) {
        return Err(AlacSpecError::InvalidAlacBitDepth { bit_depth });
    }
    let pb = config[6];
    let mb = config[7];
    let kb = config[8];
    let channels = config[9];
    if channels == 0 || channels > 8 {
        return Err(AlacSpecError::InvalidAlacChannels { channels });
    }
    let max_run = read_u16_be(config, 10, "ALAC maxRun")?;
    let max_frame_bytes = read_u32_be(config, 12, "ALAC maxFrameBytes")?;
    let avg_bit_rate = read_u32_be(config, 16, "ALAC avgBitRate")?;
    let sample_rate = read_u32_be(config, 20, "ALAC sampleRate")?;
    if !(ALAC_MIN_SAMPLE_RATE..=ALAC_MAX_SAMPLE_RATE).contains(&sample_rate) {
        return Err(AlacSpecError::InvalidAlacSampleRate { sample_rate });
    }

    Ok(AlacMagicCookie {
        frame_length,
        compatible_version,
        bit_depth,
        pb,
        mb,
        kb,
        channels,
        max_run,
        max_frame_bytes,
        avg_bit_rate,
        sample_rate,
    })
}

pub fn parse_stsz(payload: &[u8], policy: &ValidationPolicy) -> Result<StszTable, AlacSpecError> {
    if payload.len() < 12 {
        return Err(AlacSpecError::InvalidStszHeader {
            reason: format!("头部长度不足 12 字节，实际 {} 字节", payload.len()),
        });
    }
    let version = payload[0];
    if version != 0 {
        return Err(AlacSpecError::InvalidFullBoxVersion {
            box_type: "stsz".to_string(),
            version,
        });
    }
    let default_sample_size = read_u32_be(payload, 4, "stsz 默认样本大小")?;
    let sample_count = read_u32_be(payload, 8, "stsz 样本数量")?;
    if sample_count > policy.max_sample_count {
        return Err(AlacSpecError::ValidationLimitExceeded {
            reason: format!(
                "stsz 样本数量 {sample_count} 超出策略上限 {}",
                policy.max_sample_count
            ),
        });
    }

    if default_sample_size != 0 {
        if default_sample_size > policy.max_sample_size_bytes {
            return Err(AlacSpecError::StszSampleExceedsLimit {
                sample_index: 0,
                size: default_sample_size,
                limit: policy.max_sample_size_bytes,
            });
        }
        return Ok(StszTable {
            default_sample_size,
            sample_count,
            sizes: Vec::new(),
        });
    }

    let entry_bytes = &payload[12..];
    let available_entries = u32::try_from(entry_bytes.len() / 4).unwrap_or(u32::MAX);
    if available_entries < sample_count || entry_bytes.len() < (sample_count as usize) * 4 {
        return Err(AlacSpecError::StszCountMismatch {
            declared: sample_count,
            parsed: available_entries,
        });
    }
    let mut sizes = Vec::with_capacity(sample_count as usize);
    for idx in 0..sample_count {
        let size = read_u32_be(entry_bytes, (idx as usize) * 4, "stsz 样本大小项")?;
        if policy.reject_zero_byte_samples && size == 0 {
            return Err(AlacSpecError::StszSampleZeroSize { sample_index: idx });
        }
        if size > policy.max_sample_size_bytes {
            return Err(AlacSpecError::StszSampleExceedsLimit {
                sample_index: idx,
                size,
                limit: policy.max_sample_size_bytes,
            });
        }
        sizes.push(size);
    }
    Ok(StszTable {
        default_sample_size,
        sample_count,
        sizes,
    })
}

pub fn parse_stco(payload: &[u8], policy: &ValidationPolicy) -> Result<StcoTable, AlacSpecError> {
    parse_chunk_offsets(payload, false, policy)
}

pub fn parse_co64(payload: &[u8], policy: &ValidationPolicy) -> Result<StcoTable, AlacSpecError> {
    parse_chunk_offsets(payload, true, policy)
}

fn parse_chunk_offsets(
    payload: &[u8],
    is_co64: bool,
    policy: &ValidationPolicy,
) -> Result<StcoTable, AlacSpecError> {
    let box_name = if is_co64 { "co64" } else { "stco" };
    if payload.len() < 8 {
        return Err(AlacSpecError::InvalidStcoHeader {
            reason: format!(
                "{box_name} 头部长度不足 8 字节，实际 {} 字节",
                payload.len()
            ),
        });
    }
    let version = payload[0];
    if version != 0 {
        return Err(AlacSpecError::InvalidFullBoxVersion {
            box_type: box_name.to_string(),
            version,
        });
    }
    let entry_count = read_u32_be(payload, 4, "stco/co64 块数量")?;
    if entry_count > policy.max_sample_count {
        return Err(AlacSpecError::ValidationLimitExceeded {
            reason: format!(
                "{box_name} 块数量 {entry_count} 超出策略上限 {}",
                policy.max_sample_count
            ),
        });
    }
    let stride = if is_co64 { 8usize } else { 4usize };
    let entry_bytes = &payload[8..];
    let available_entries = u32::try_from(entry_bytes.len() / stride).unwrap_or(u32::MAX);
    if available_entries < entry_count {
        return Err(AlacSpecError::StcoCountMismatch {
            declared: entry_count,
            parsed: available_entries,
        });
    }
    let mut offsets = Vec::with_capacity(entry_count as usize);
    let mut prev = None;
    for idx in 0..entry_count {
        let pos = (idx as usize) * stride;
        let offset = if is_co64 {
            read_u64_be(entry_bytes, pos, "co64 块偏移")?
        } else {
            read_u32_be(entry_bytes, pos, "stco 块偏移")? as u64
        };
        if policy.require_monotonic_offsets
            && let Some(previous) = prev
            && offset < previous
        {
            return Err(AlacSpecError::StcoNonMonotonicOffset {
                chunk_index: idx,
                previous,
                current: offset,
            });
        }
        prev = Some(offset);
        offsets.push(offset);
    }
    Ok(StcoTable {
        is_co64,
        entry_count,
        offsets,
    })
}

pub fn parse_stsc(payload: &[u8]) -> Result<StscTable, AlacSpecError> {
    if payload.len() < 8 {
        return Err(AlacSpecError::InvalidStscHeader {
            reason: format!("头部长度不足 8 字节，实际 {} 字节", payload.len()),
        });
    }
    let version = payload[0];
    if version != 0 {
        return Err(AlacSpecError::InvalidFullBoxVersion {
            box_type: "stsc".to_string(),
            version,
        });
    }
    let entry_count = read_u32_be(payload, 4, "stsc 条目数量")?;
    let entry_bytes = &payload[8..];
    let needed =
        (entry_count as usize)
            .checked_mul(12)
            .ok_or_else(|| AlacSpecError::InvalidStscHeader {
                reason: "条目表字节长度溢出".to_string(),
            })?;
    if entry_bytes.len() < needed {
        return Err(AlacSpecError::InvalidStscHeader {
            reason: format!("条目表需要 {needed} 字节，实际 {} 字节", entry_bytes.len()),
        });
    }
    let mut entries = Vec::with_capacity(entry_count as usize);
    let mut prev_first_chunk = 0u32;
    for idx in 0..entry_count {
        let base = (idx as usize) * 12;
        let first_chunk = read_u32_be(entry_bytes, base, "stsc 首块编号")?;
        let samples_per_chunk = read_u32_be(entry_bytes, base + 4, "stsc 每块样本数")?;
        let sample_description_index = read_u32_be(entry_bytes, base + 8, "stsc 样本描述索引")?;
        if first_chunk == 0 || first_chunk <= prev_first_chunk {
            return Err(AlacSpecError::InvalidStscFirstChunk {
                entry_index: idx,
                first_chunk,
            });
        }
        prev_first_chunk = first_chunk;
        entries.push(StscEntry {
            first_chunk,
            samples_per_chunk,
            sample_description_index,
        });
    }
    Ok(StscTable { entries })
}

pub fn resolve_and_validate_sample_spans(
    stsz: &StszTable,
    stco: &StcoTable,
    stsc: &StscTable,
    file_len: u64,
    mdat_ranges: &[(u64, u64)],
    policy: &ValidationPolicy,
) -> Result<Vec<SampleSpan>, AlacSpecError> {
    if stsz.sample_count == 0 {
        return Ok(Vec::new());
    }
    let mut spans = Vec::with_capacity(stsz.sample_count as usize);
    let mut sample_index = 0u32;

    for (chunk_idx_zero, &chunk_offset) in stco.offsets.iter().enumerate() {
        if sample_index >= stsz.sample_count {
            break;
        }
        let chunk_one_based = u32::try_from(chunk_idx_zero)
            .ok()
            .and_then(|v| v.checked_add(1))
            .ok_or(AlacSpecError::StscSampleMappingOverflow)?;
        let count_in_chunk = stsc.samples_in_chunk(chunk_one_based).unwrap_or(0);
        let mut cursor = chunk_offset;

        for _ in 0..count_in_chunk {
            if sample_index >= stsz.sample_count {
                break;
            }
            let size =
                stsz.sample_size_at(sample_index)
                    .ok_or(AlacSpecError::StszCountMismatch {
                        declared: stsz.sample_count,
                        parsed: sample_index,
                    })?;
            let end_offset = cursor.checked_add(size as u64).ok_or(
                AlacSpecError::SampleBoundaryOutOfBounds {
                    sample_index,
                    offset: cursor,
                    size,
                    media_limit: file_len,
                },
            )?;
            if end_offset > file_len {
                return Err(AlacSpecError::SampleBoundaryOutOfBounds {
                    sample_index,
                    offset: cursor,
                    size,
                    media_limit: file_len,
                });
            }
            if policy.require_mdat_containment {
                let inside = mdat_ranges
                    .iter()
                    .any(|&(start, end)| cursor >= start && end_offset <= end);
                if !inside {
                    return Err(AlacSpecError::SampleOutsideMdat {
                        sample_index,
                        offset: cursor,
                        size,
                    });
                }
            }
            spans.push(SampleSpan {
                sample_index,
                chunk_index: chunk_one_based,
                offset: cursor,
                size,
                end_offset,
            });
            cursor = end_offset;
            sample_index = sample_index
                .checked_add(1)
                .ok_or(AlacSpecError::StscSampleMappingOverflow)?;
        }
    }

    if sample_index != stsz.sample_count {
        return Err(AlacSpecError::StszCountMismatch {
            declared: stsz.sample_count,
            parsed: sample_index,
        });
    }

    if policy.reject_overlapping_samples && spans.len() > 1 {
        let mut sorted = spans.clone();
        sorted.sort_by_key(|s| (s.offset, s.end_offset));
        for pair in sorted.windows(2) {
            if pair[1].offset < pair[0].end_offset {
                return Err(AlacSpecError::SampleChunkOverlap {
                    previous_index: pair[0].sample_index,
                    previous_end: pair[0].end_offset,
                    next_index: pair[1].sample_index,
                    next_start: pair[1].offset,
                });
            }
        }
    }

    Ok(spans)
}

#[derive(Default)]
struct StblScratch {
    alac: Option<AlacMagicCookie>,
    stsz: Option<StszTable>,
    stco: Option<StcoTable>,
    stsc: Option<StscTable>,
}

struct ParseCtx<'a> {
    data: &'a [u8],
    policy: &'a ValidationPolicy,
    box_counts: BTreeMap<String, usize>,
    seen_required: BTreeSet<String>,
    total_boxes: usize,
    mdat_ranges: Vec<(u64, u64)>,
    ftyp: Option<FtypInfo>,
    tracks: Vec<StblScratch>,
}

impl<'a> ParseCtx<'a> {
    fn record_box(&mut self, header: &BoxHeader) -> Result<(), AlacSpecError> {
        self.total_boxes += 1;
        if self.total_boxes > self.policy.max_box_count {
            return Err(AlacSpecError::MaxBoxCountExceeded {
                count: self.total_boxes,
                limit: self.policy.max_box_count,
            });
        }
        let key = header.box_type.as_ascii_lossy();
        *self.box_counts.entry(key.clone()).or_insert(0) += 1;
        if matches!(
            key.as_str(),
            "ftyp" | "moov" | "mdat" | "stbl" | "stsd" | "alac" | "stsz" | "stco" | "co64" | "stsc"
        ) {
            self.seen_required.insert(key);
        }
        Ok(())
    }

    fn walk_container(
        &mut self,
        start: usize,
        end: usize,
        depth: usize,
        stbl_slot: Option<usize>,
        in_stsd: bool,
    ) -> Result<(), AlacSpecError> {
        if depth > self.policy.max_nesting_depth {
            return Err(AlacSpecError::MaxNestingExceeded {
                depth,
                limit: self.policy.max_nesting_depth,
            });
        }
        let mut cursor = start;
        while cursor < end {
            let header = parse_box_header(self.data, cursor, end)?;
            self.record_box(&header)?;
            let payload = &self.data[header.payload_offset..header.end_offset];
            match header.box_type.as_bytes() {
                b"ftyp" => {
                    if self.ftyp.is_some() {
                        return Err(AlacSpecError::DuplicateSingletonBox {
                            box_type: "ftyp".to_string(),
                        });
                    }
                    self.ftyp = Some(parse_ftyp(payload)?);
                }
                b"mdat" => {
                    self.mdat_ranges
                        .push((header.payload_offset as u64, header.end_offset as u64));
                }
                b"moov" => {
                    if depth == 0 && self.box_counts.get("moov").copied().unwrap_or(0) > 1 {
                        return Err(AlacSpecError::DuplicateSingletonBox {
                            box_type: "moov".to_string(),
                        });
                    }
                    self.walk_container(
                        header.payload_offset,
                        header.end_offset,
                        depth + 1,
                        None,
                        false,
                    )?;
                }
                b"trak" | b"mdia" | b"minf" => {
                    self.walk_container(
                        header.payload_offset,
                        header.end_offset,
                        depth + 1,
                        stbl_slot,
                        false,
                    )?;
                }
                b"stbl" => {
                    let idx = self.tracks.len();
                    self.tracks.push(StblScratch::default());
                    self.walk_container(
                        header.payload_offset,
                        header.end_offset,
                        depth + 1,
                        Some(idx),
                        false,
                    )?;
                }
                b"stsd" => {
                    if payload.len() < 8 {
                        return Err(AlacSpecError::BufferTooShort {
                            context: "stsd 头部",
                            offset: header.payload_offset,
                            needed: 8,
                            available: payload.len(),
                        });
                    }
                    let version = payload[0];
                    if version != 0 {
                        return Err(AlacSpecError::InvalidFullBoxVersion {
                            box_type: "stsd".to_string(),
                            version,
                        });
                    }
                    self.walk_container(
                        header.payload_offset + 8,
                        header.end_offset,
                        depth + 1,
                        stbl_slot,
                        true,
                    )?;
                }
                b"alac" => {
                    if let Some(idx) = stbl_slot {
                        if in_stsd {
                            if payload.len() < 28 {
                                return Err(AlacSpecError::BufferTooShort {
                                    context: "alac 样本条目头部",
                                    offset: header.payload_offset,
                                    needed: 28,
                                    available: payload.len(),
                                });
                            }
                            self.walk_container(
                                header.payload_offset + 28,
                                header.end_offset,
                                depth + 1,
                                Some(idx),
                                false,
                            )?;
                        } else {
                            let cookie = parse_alac_magic_cookie(payload)?;
                            self.tracks[idx].alac = Some(cookie);
                        }
                    }
                }
                b"stsz" => {
                    if let Some(idx) = stbl_slot {
                        let table = parse_stsz(payload, self.policy)?;
                        self.tracks[idx].stsz = Some(table);
                    }
                }
                b"stco" => {
                    if let Some(idx) = stbl_slot {
                        let table = parse_stco(payload, self.policy)?;
                        self.tracks[idx].stco = Some(table);
                    }
                }
                b"co64" => {
                    if let Some(idx) = stbl_slot {
                        let table = parse_co64(payload, self.policy)?;
                        self.tracks[idx].stco = Some(table);
                    }
                }
                b"stsc" => {
                    if let Some(idx) = stbl_slot {
                        let table = parse_stsc(payload)?;
                        self.tracks[idx].stsc = Some(table);
                    }
                }
                _ => {}
            }
            cursor = header.end_offset;
        }
        Ok(())
    }
}

pub fn parse_alac_mp4_container(
    data: &[u8],
    policy: &ValidationPolicy,
) -> Result<AlacContainerReport, AlacSpecError> {
    let mut ctx = ParseCtx {
        data,
        policy,
        box_counts: BTreeMap::new(),
        seen_required: BTreeSet::new(),
        total_boxes: 0,
        mdat_ranges: Vec::new(),
        ftyp: None,
        tracks: Vec::new(),
    };
    ctx.walk_container(0, data.len(), 0, None, false)?;

    if policy.require_ftyp && ctx.ftyp.is_none() {
        return Err(AlacSpecError::MissingRequiredBox {
            box_type: "ftyp".to_string(),
        });
    }
    if !ctx.seen_required.contains("moov") {
        return Err(AlacSpecError::MissingRequiredBox {
            box_type: "moov".to_string(),
        });
    }
    if policy.require_mdat_containment && ctx.mdat_ranges.is_empty() {
        return Err(AlacSpecError::MissingRequiredBox {
            box_type: "mdat".to_string(),
        });
    }

    let mut tracks = Vec::new();
    let mut validated_spans = Vec::new();
    let file_len = data.len() as u64;

    for scratch in ctx.tracks {
        let Some(magic_cookie) = scratch.alac else {
            continue;
        };
        let stsz = scratch
            .stsz
            .ok_or_else(|| AlacSpecError::MissingRequiredBox {
                box_type: "stsz".to_string(),
            })?;
        let stco = scratch
            .stco
            .ok_or_else(|| AlacSpecError::MissingRequiredBox {
                box_type: "stco".to_string(),
            })?;
        let stsc = scratch
            .stsc
            .ok_or_else(|| AlacSpecError::MissingRequiredBox {
                box_type: "stsc".to_string(),
            })?;

        let spans = resolve_and_validate_sample_spans(
            &stsz,
            &stco,
            &stsc,
            file_len,
            &ctx.mdat_ranges,
            policy,
        )?;
        let total_sample_bytes = stsz.total_bytes()?;
        let (min_sample_size, max_sample_size) = if spans.is_empty() {
            (0, 0)
        } else {
            let mut min_s = u32::MAX;
            let mut max_s = 0u32;
            for sp in &spans {
                if sp.size < min_s {
                    min_s = sp.size;
                }
                if sp.size > max_s {
                    max_s = sp.size;
                }
            }
            (min_s, max_s)
        };
        let sample_count = stsz.sample_count;
        let estimated_duration_samples = (sample_count as u64)
            .checked_mul(magic_cookie.frame_length as u64)
            .ok_or_else(|| AlacSpecError::ValidationLimitExceeded {
                reason: "估算总采样帧数溢出".to_string(),
            })?;

        validated_spans.extend(spans);
        tracks.push(AlacTrackSummary {
            magic_cookie,
            stsz,
            stco,
            stsc,
            sample_count,
            total_sample_bytes,
            min_sample_size,
            max_sample_size,
            estimated_duration_samples,
        });
    }

    if tracks.is_empty() {
        return Err(AlacSpecError::NoAlacTrackFound);
    }

    Ok(AlacContainerReport {
        ftyp: ctx.ftyp,
        mdat_ranges: ctx.mdat_ranges,
        box_counts: ctx.box_counts,
        seen_required_boxes: ctx.seen_required,
        tracks,
        validated_spans,
        total_boxes_parsed: ctx.total_boxes,
    })
}

#[cfg(test)]
mod tests;
