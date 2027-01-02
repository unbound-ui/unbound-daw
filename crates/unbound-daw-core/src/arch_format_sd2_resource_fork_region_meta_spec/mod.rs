use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const RESOURCE_HEADER_LEN: usize = 16;
const RESOURCE_MAP_HEADER_LEN: usize = 28;
const RESOURCE_TYPE_ENTRY_LEN: usize = 8;
const RESOURCE_REF_ENTRY_LEN: usize = 12;
const DEFAULT_DATA_OFFSET: usize = 256;

const APPLE_DOUBLE_MAGIC: u32 = 0x0005_1607;
const APPLE_DOUBLE_HEADER_LEN: usize = 26;
const APPLE_DOUBLE_ENTRY_LEN: usize = 12;
const APPLE_DOUBLE_ENTRY_RESOURCE_FORK: u32 = 2;

const RES_TYPE_STR: [u8; 4] = *b"STR ";
const RES_TYPE_DDRL: [u8; 4] = *b"ddRL";
const RES_TYPE_SDML: [u8; 4] = *b"sdML";

const STR_ID_SAMPLE_SIZE: i16 = 1000;
const STR_ID_SAMPLE_RATE: i16 = 1001;
const STR_ID_CHANNELS: i16 = 1002;

const DDRL_HEADER_MIN_LEN: usize = 18;
const DDRL_REGION_MIN_LEN: usize = 56;
const DDRL_NAME_FIELD_LEN: usize = 32;

const SDML_HEADER_LEN: usize = 8;
const SDML_MARKER_MIN_LEN: usize = 16;

const MIN_SAMPLE_RATE_HZ: u32 = 4_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_CHANNELS: u16 = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sd2SpecError {
    BufferTooShort {
        context: &'static str,
        required: usize,
        actual: usize,
    },
    InvalidHeaderBounds {
        field: &'static str,
        offset: usize,
        length: usize,
        total: usize,
    },
    InvalidAppleDoubleMagic {
        actual: u32,
    },
    MissingAppleDoubleResourceFork,
    InvalidPascalString {
        declared_len: usize,
        available: usize,
    },
    InvalidUtf8 {
        context: &'static str,
    },
    InvalidBitDepth {
        value: String,
    },
    InvalidSampleRate {
        value: String,
    },
    InvalidChannelCount {
        value: String,
    },
    MissingRequiredMetadata {
        key: &'static str,
    },
    InvalidRegionHeader {
        detail: String,
    },
    InvalidRegionRange {
        region_id: u32,
        start_frame: u32,
        stop_frame: u32,
    },
    DuplicateRegionId {
        region_id: u32,
    },
    InvalidMarkerHeader {
        detail: String,
    },
    DuplicateMarkerId {
        marker_id: u32,
    },
    DataForkMisaligned {
        data_bytes: u64,
        frame_bytes: u64,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for Sd2SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort {
                context,
                required,
                actual,
            } => write!(
                f,
                "{context} 缓冲区长度不足：至少需要 {required} 字节，实际仅 {actual} 字节"
            ),
            Self::InvalidHeaderBounds {
                field,
                offset,
                length,
                total,
            } => write!(
                f,
                "资源叉头部字段 {field} 越界：偏移 {offset}，长度 {length}，总长度 {total}"
            ),
            Self::InvalidAppleDoubleMagic { actual } => {
                write!(f, "无效的 AppleDouble 魔数：0x{actual:08X}")
            }
            Self::MissingAppleDoubleResourceFork => {
                write!(f, "AppleDouble 容器中未找到资源叉条目")
            }
            Self::InvalidPascalString {
                declared_len,
                available,
            } => write!(
                f,
                "Pascal 字符串长度越界：声明 {declared_len} 字节，可用仅 {available} 字节"
            ),
            Self::InvalidUtf8 { context } => {
                write!(f, "{context} 包含无效的 UTF-8 字节序列")
            }
            Self::InvalidBitDepth { value } => {
                write!(f, "无效或不支持的 SD2 位深值：{value}")
            }
            Self::InvalidSampleRate { value } => {
                write!(f, "无效或超出范围的 SD2 采样率：{value}")
            }
            Self::InvalidChannelCount { value } => {
                write!(f, "无效或超出范围的 SD2 声道数：{value}")
            }
            Self::MissingRequiredMetadata { key } => {
                write!(f, "缺少必需的 SD2 资源叉元数据字段：{key}")
            }
            Self::InvalidRegionHeader { detail } => {
                write!(f, "无效的 ddRL 区域列表头部：{detail}")
            }
            Self::InvalidRegionRange {
                region_id,
                start_frame,
                stop_frame,
            } => write!(
                f,
                "区域 {region_id} 帧范围非法：起始帧 {start_frame} 大于结束帧 {stop_frame}"
            ),
            Self::DuplicateRegionId { region_id } => {
                write!(f, "检测到重复的区域编号：{region_id}")
            }
            Self::InvalidMarkerHeader { detail } => {
                write!(f, "无效的 sdML 标记列表头部：{detail}")
            }
            Self::DuplicateMarkerId { marker_id } => {
                write!(f, "检测到重复的标记编号：{marker_id}")
            }
            Self::DataForkMisaligned {
                data_bytes,
                frame_bytes,
            } => write!(
                f,
                "数据叉字节数 {data_bytes} 未按单帧大小 {frame_bytes} 字节对齐"
            ),
            Self::ArithmeticOverflow { context } => {
                write!(f, "{context} 计算发生算术溢出")
            }
        }
    }
}

impl std::error::Error for Sd2SpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sd2BitDepth {
    Pcm8,
    Pcm16,
    Pcm24,
    Pcm32,
}

impl Sd2BitDepth {
    pub fn bytes_per_sample(self) -> u8 {
        match self {
            Self::Pcm8 => 1,
            Self::Pcm16 => 2,
            Self::Pcm24 => 3,
            Self::Pcm32 => 4,
        }
    }

    pub fn bits(self) -> u16 {
        u16::from(self.bytes_per_sample()) * 8
    }

    pub fn from_bytes_per_sample(bytes: u8) -> Result<Self, Sd2SpecError> {
        match bytes {
            1 => Ok(Self::Pcm8),
            2 => Ok(Self::Pcm16),
            3 => Ok(Self::Pcm24),
            4 => Ok(Self::Pcm32),
            other => Err(Sd2SpecError::InvalidBitDepth {
                value: other.to_string(),
            }),
        }
    }

    pub fn from_bits(bits: u16) -> Result<Self, Sd2SpecError> {
        match bits {
            8 => Ok(Self::Pcm8),
            16 => Ok(Self::Pcm16),
            24 => Ok(Self::Pcm24),
            32 => Ok(Self::Pcm32),
            other => Err(Sd2SpecError::InvalidBitDepth {
                value: other.to_string(),
            }),
        }
    }

    pub fn parse_sample_size_str(raw: &str) -> Result<Self, Sd2SpecError> {
        let trimmed = raw.trim();
        let parsed = trimmed
            .parse::<u8>()
            .map_err(|_| Sd2SpecError::InvalidBitDepth {
                value: trimmed.to_string(),
            })?;
        Self::from_bytes_per_sample(parsed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sd2SampleRate {
    hz_integer: u32,
    hz_thousandths: u16,
}

impl Sd2SampleRate {
    pub fn new(hz_integer: u32, hz_thousandths: u16) -> Result<Self, Sd2SpecError> {
        if hz_thousandths >= 1000
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&hz_integer)
        {
            return Err(Sd2SpecError::InvalidSampleRate {
                value: format!("{hz_integer}.{hz_thousandths:03}"),
            });
        }
        Ok(Self {
            hz_integer,
            hz_thousandths,
        })
    }

    pub fn from_hz_int(hz: u32) -> Result<Self, Sd2SpecError> {
        Self::new(hz, 0)
    }

    pub fn hz_integer(&self) -> u32 {
        self.hz_integer
    }

    pub fn hz_thousandths(&self) -> u16 {
        self.hz_thousandths
    }

    pub fn millihertz(&self) -> u64 {
        u64::from(self.hz_integer) * 1000 + u64::from(self.hz_thousandths)
    }

    pub fn as_f64(&self) -> f64 {
        f64::from(self.hz_integer) + f64::from(self.hz_thousandths) / 1000.0
    }

    pub fn is_standard_rate(&self) -> bool {
        self.hz_thousandths == 0
            && matches!(
                self.hz_integer,
                8_000
                    | 11_025
                    | 16_000
                    | 22_050
                    | 32_000
                    | 44_100
                    | 48_000
                    | 88_200
                    | 96_000
                    | 176_400
                    | 192_000
            )
    }

    pub fn to_sd2_string(&self) -> String {
        if self.hz_thousandths == 0 {
            format!("{}.0000", self.hz_integer)
        } else {
            format!("{}.{:03}0", self.hz_integer, self.hz_thousandths)
        }
    }

    pub fn parse_str(raw: &str) -> Result<Self, Sd2SpecError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(Sd2SpecError::InvalidSampleRate {
                value: String::new(),
            });
        }
        let mut parts = trimmed.split('.');
        let int_part = parts
            .next()
            .ok_or_else(|| Sd2SpecError::InvalidSampleRate {
                value: trimmed.to_string(),
            })?;
        let frac_part = parts.next();
        if parts.next().is_some() {
            return Err(Sd2SpecError::InvalidSampleRate {
                value: trimmed.to_string(),
            });
        }
        let hz_integer = int_part
            .parse::<u32>()
            .map_err(|_| Sd2SpecError::InvalidSampleRate {
                value: trimmed.to_string(),
            })?;
        let hz_thousandths = match frac_part {
            None | Some("") => 0,
            Some(frac) => {
                if !frac.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(Sd2SpecError::InvalidSampleRate {
                        value: trimmed.to_string(),
                    });
                }
                let mut acc: u16 = 0;
                for idx in 0..3 {
                    let digit = frac
                        .as_bytes()
                        .get(idx)
                        .map(|b| u16::from(b - b'0'))
                        .unwrap_or(0);
                    acc = acc * 10 + digit;
                }
                acc
            }
        };
        Self::new(hz_integer, hz_thousandths)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sd2AudioFormat {
    pub sample_rate: Sd2SampleRate,
    pub bit_depth: Sd2BitDepth,
    pub channels: u16,
}

impl Sd2AudioFormat {
    pub fn new(
        sample_rate: Sd2SampleRate,
        bit_depth: Sd2BitDepth,
        channels: u16,
    ) -> Result<Self, Sd2SpecError> {
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(Sd2SpecError::InvalidChannelCount {
                value: channels.to_string(),
            });
        }
        Ok(Self {
            sample_rate,
            bit_depth,
            channels,
        })
    }

    pub fn frame_size_bytes(&self) -> u64 {
        u64::from(self.bit_depth.bytes_per_sample()) * u64::from(self.channels)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sd2Region {
    pub region_id: u32,
    pub start_frame: u32,
    pub stop_frame: u32,
    pub synch_frame: u32,
    pub timestamp_ms_first: u32,
    pub timestamp_ms_second: u32,
    pub name: String,
}

impl Sd2Region {
    pub fn frame_length(&self) -> u32 {
        self.stop_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sd2Marker {
    pub marker_id: u32,
    pub frame_position: u32,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sd2ResourceEntry {
    pub res_type: [u8; 4],
    pub res_id: i16,
    pub name: Option<String>,
    pub attributes: u8,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sd2ResourceFork {
    pub entries: Vec<Sd2ResourceEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sd2DocumentMetadata {
    pub format: Sd2AudioFormat,
    pub regions: Vec<Sd2Region>,
    pub markers: Vec<Sd2Marker>,
    pub extra_str_entries: BTreeMap<i16, String>,
    pub dd_rl_version: Option<u16>,
    pub dd_rl_resource_date: Option<u32>,
    pub dd_rl_next_region_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sd2ValidationReport {
    pub total_frames: Option<u64>,
    pub duration_ms: Option<u64>,
    pub warnings: Vec<String>,
}

fn read_u16_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<u16, Sd2SpecError> {
    let end = offset
        .checked_add(2)
        .ok_or(Sd2SpecError::ArithmeticOverflow { context })?;
    let slice = bytes.get(offset..end).ok_or(Sd2SpecError::BufferTooShort {
        context,
        required: end,
        actual: bytes.len(),
    })?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_i16_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<i16, Sd2SpecError> {
    Ok(read_u16_be(bytes, offset, context)? as i16)
}

fn read_u32_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<u32, Sd2SpecError> {
    let end = offset
        .checked_add(4)
        .ok_or(Sd2SpecError::ArithmeticOverflow { context })?;
    let slice = bytes.get(offset..end).ok_or(Sd2SpecError::BufferTooShort {
        context,
        required: end,
        actual: bytes.len(),
    })?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_fourcc(
    bytes: &[u8],
    offset: usize,
    context: &'static str,
) -> Result<[u8; 4], Sd2SpecError> {
    let end = offset
        .checked_add(4)
        .ok_or(Sd2SpecError::ArithmeticOverflow { context })?;
    let slice = bytes.get(offset..end).ok_or(Sd2SpecError::BufferTooShort {
        context,
        required: end,
        actual: bytes.len(),
    })?;
    Ok([slice[0], slice[1], slice[2], slice[3]])
}

pub fn decode_pascal_string(bytes: &[u8], offset: usize) -> Result<String, Sd2SpecError> {
    let len_byte = *bytes.get(offset).ok_or(Sd2SpecError::BufferTooShort {
        context: "Pascal 字符串长度字节",
        required: offset.saturating_add(1),
        actual: bytes.len(),
    })?;
    let declared_len = usize::from(len_byte);
    let start = offset
        .checked_add(1)
        .ok_or(Sd2SpecError::ArithmeticOverflow {
            context: "Pascal 字符串起始偏移",
        })?;
    let end = start
        .checked_add(declared_len)
        .ok_or(Sd2SpecError::ArithmeticOverflow {
            context: "Pascal 字符串结束偏移",
        })?;
    if end > bytes.len() {
        return Err(Sd2SpecError::InvalidPascalString {
            declared_len,
            available: bytes.len().saturating_sub(start),
        });
    }
    let slice = &bytes[start..end];
    std::str::from_utf8(slice)
        .map(ToOwned::to_owned)
        .map_err(|_| Sd2SpecError::InvalidUtf8 {
            context: "Pascal 字符串",
        })
}

pub fn encode_pascal_string(text: &str) -> Result<Vec<u8>, Sd2SpecError> {
    let raw = text.as_bytes();
    if raw.len() > 255 {
        return Err(Sd2SpecError::InvalidPascalString {
            declared_len: raw.len(),
            available: 255,
        });
    }
    let mut out = Vec::with_capacity(1 + raw.len());
    out.push(raw.len() as u8);
    out.extend_from_slice(raw);
    Ok(out)
}

pub fn extract_resource_fork_from_apple_double(bytes: &[u8]) -> Result<&[u8], Sd2SpecError> {
    if bytes.len() < APPLE_DOUBLE_HEADER_LEN {
        return Err(Sd2SpecError::BufferTooShort {
            context: "AppleDouble 头部",
            required: APPLE_DOUBLE_HEADER_LEN,
            actual: bytes.len(),
        });
    }
    let magic = read_u32_be(bytes, 0, "AppleDouble 魔数")?;
    if magic != APPLE_DOUBLE_MAGIC {
        return Err(Sd2SpecError::InvalidAppleDoubleMagic { actual: magic });
    }
    let entry_count = usize::from(read_u16_be(bytes, 24, "AppleDouble 条目数")?);
    let table_end = entry_count
        .checked_mul(APPLE_DOUBLE_ENTRY_LEN)
        .and_then(|v| v.checked_add(APPLE_DOUBLE_HEADER_LEN))
        .ok_or(Sd2SpecError::ArithmeticOverflow {
            context: "AppleDouble 目录表",
        })?;
    if table_end > bytes.len() {
        return Err(Sd2SpecError::BufferTooShort {
            context: "AppleDouble 目录表",
            required: table_end,
            actual: bytes.len(),
        });
    }
    for idx in 0..entry_count {
        let base = APPLE_DOUBLE_HEADER_LEN + idx * APPLE_DOUBLE_ENTRY_LEN;
        let entry_id = read_u32_be(bytes, base, "AppleDouble 条目 ID")?;
        let offset = read_u32_be(bytes, base + 4, "AppleDouble 条目偏移")? as usize;
        let length = read_u32_be(bytes, base + 8, "AppleDouble 条目长度")? as usize;
        let end = offset
            .checked_add(length)
            .ok_or(Sd2SpecError::ArithmeticOverflow {
                context: "AppleDouble 条目范围",
            })?;
        if end > bytes.len() {
            return Err(Sd2SpecError::InvalidHeaderBounds {
                field: "AppleDouble 条目",
                offset,
                length,
                total: bytes.len(),
            });
        }
        if entry_id == APPLE_DOUBLE_ENTRY_RESOURCE_FORK {
            return Ok(&bytes[offset..end]);
        }
    }
    Err(Sd2SpecError::MissingAppleDoubleResourceFork)
}

pub fn parse_resource_fork(bytes: &[u8]) -> Result<Sd2ResourceFork, Sd2SpecError> {
    if bytes.len() < RESOURCE_HEADER_LEN {
        return Err(Sd2SpecError::BufferTooShort {
            context: "资源叉头部",
            required: RESOURCE_HEADER_LEN,
            actual: bytes.len(),
        });
    }
    let data_offset = read_u32_be(bytes, 0, "data_offset")? as usize;
    let map_offset = read_u32_be(bytes, 4, "map_offset")? as usize;
    let data_length = read_u32_be(bytes, 8, "data_length")? as usize;
    let map_length = read_u32_be(bytes, 12, "map_length")? as usize;

    let data_end =
        data_offset
            .checked_add(data_length)
            .ok_or(Sd2SpecError::ArithmeticOverflow {
                context: "数据区范围",
            })?;
    if data_end > bytes.len() {
        return Err(Sd2SpecError::InvalidHeaderBounds {
            field: "data",
            offset: data_offset,
            length: data_length,
            total: bytes.len(),
        });
    }
    let map_end = map_offset
        .checked_add(map_length)
        .ok_or(Sd2SpecError::ArithmeticOverflow {
            context: "映射区范围",
        })?;
    if map_end > bytes.len() || map_length < RESOURCE_MAP_HEADER_LEN {
        return Err(Sd2SpecError::InvalidHeaderBounds {
            field: "map",
            offset: map_offset,
            length: map_length,
            total: bytes.len(),
        });
    }

    let map_slice = &bytes[map_offset..map_end];
    let data_slice = &bytes[data_offset..data_end];
    let type_list_rel = usize::from(read_u16_be(map_slice, 24, "type_list_offset")?);
    let name_list_rel = usize::from(read_u16_be(map_slice, 26, "name_list_offset")?);

    if type_list_rel + 2 > map_slice.len() {
        return Err(Sd2SpecError::InvalidHeaderBounds {
            field: "type_list",
            offset: type_list_rel,
            length: 2,
            total: map_slice.len(),
        });
    }
    if name_list_rel > map_slice.len() {
        return Err(Sd2SpecError::InvalidHeaderBounds {
            field: "name_list",
            offset: name_list_rel,
            length: 0,
            total: map_slice.len(),
        });
    }

    let type_count_raw = read_u16_be(map_slice, type_list_rel, "type_count")?;
    if type_count_raw == u16::MAX {
        return Ok(Sd2ResourceFork {
            entries: Vec::new(),
        });
    }
    let type_count = usize::from(type_count_raw) + 1;
    let type_list_slice = &map_slice[type_list_rel..];
    let types_end = 2usize
        .checked_add(type_count.checked_mul(RESOURCE_TYPE_ENTRY_LEN).ok_or(
            Sd2SpecError::ArithmeticOverflow {
                context: "类型列表长度",
            },
        )?)
        .ok_or(Sd2SpecError::ArithmeticOverflow {
            context: "类型列表范围",
        })?;
    if types_end > type_list_slice.len() {
        return Err(Sd2SpecError::BufferTooShort {
            context: "资源类型列表",
            required: types_end,
            actual: type_list_slice.len(),
        });
    }

    let name_list_slice = &map_slice[name_list_rel..];
    let mut entries = Vec::new();
    for t_idx in 0..type_count {
        let t_off = 2 + t_idx * RESOURCE_TYPE_ENTRY_LEN;
        let res_type = read_fourcc(type_list_slice, t_off, "res_type")?;
        let res_count = usize::from(read_u16_be(type_list_slice, t_off + 4, "res_count")?) + 1;
        let ref_list_rel = usize::from(read_u16_be(type_list_slice, t_off + 6, "ref_list_rel")?);

        let refs_end = ref_list_rel
            .checked_add(res_count.checked_mul(RESOURCE_REF_ENTRY_LEN).ok_or(
                Sd2SpecError::ArithmeticOverflow {
                    context: "引用列表长度",
                },
            )?)
            .ok_or(Sd2SpecError::ArithmeticOverflow {
                context: "引用列表范围",
            })?;
        if refs_end > type_list_slice.len() {
            return Err(Sd2SpecError::BufferTooShort {
                context: "资源引用列表",
                required: refs_end,
                actual: type_list_slice.len(),
            });
        }

        for r_idx in 0..res_count {
            let r_off = ref_list_rel + r_idx * RESOURCE_REF_ENTRY_LEN;
            let res_id = read_i16_be(type_list_slice, r_off, "res_id")?;
            let name_offset = read_i16_be(type_list_slice, r_off + 2, "name_offset")?;
            let attr_and_off = read_u32_be(type_list_slice, r_off + 4, "attr_and_off")?;
            let attributes = (attr_and_off >> 24) as u8;
            let entry_data_rel = (attr_and_off & 0x00FF_FFFF) as usize;

            let name = if name_offset >= 0 {
                Some(decode_pascal_string(name_list_slice, name_offset as usize)?)
            } else {
                None
            };

            let payload_len =
                read_u32_be(data_slice, entry_data_rel, "resource_data_len")? as usize;
            let payload_start =
                entry_data_rel
                    .checked_add(4)
                    .ok_or(Sd2SpecError::ArithmeticOverflow {
                        context: "资源数据起始偏移",
                    })?;
            let payload_end =
                payload_start
                    .checked_add(payload_len)
                    .ok_or(Sd2SpecError::ArithmeticOverflow {
                        context: "资源数据结束偏移",
                    })?;
            let payload =
                data_slice
                    .get(payload_start..payload_end)
                    .ok_or(Sd2SpecError::BufferTooShort {
                        context: "资源数据载荷",
                        required: payload_end,
                        actual: data_slice.len(),
                    })?;

            entries.push(Sd2ResourceEntry {
                res_type,
                res_id,
                name,
                attributes,
                data: payload.to_vec(),
            });
        }
    }

    Ok(Sd2ResourceFork { entries })
}

pub fn parse_ddrl_regions(bytes: &[u8]) -> Result<(u16, u32, u32, Vec<Sd2Region>), Sd2SpecError> {
    if bytes.len() < DDRL_HEADER_MIN_LEN {
        return Err(Sd2SpecError::BufferTooShort {
            context: "ddRL 区域列表头部",
            required: DDRL_HEADER_MIN_LEN,
            actual: bytes.len(),
        });
    }
    let version = read_u16_be(bytes, 0, "ddRL.version")?;
    let header_size = read_u32_be(bytes, 2, "ddRL.header_size")? as usize;
    let region_size = read_u32_be(bytes, 6, "ddRL.region_size")? as usize;
    let resource_date = read_u32_be(bytes, 10, "ddRL.resource_date")?;
    let next_region_id = read_u32_be(bytes, 14, "ddRL.next_region_id")?;

    if header_size < DDRL_HEADER_MIN_LEN || header_size > bytes.len() {
        return Err(Sd2SpecError::InvalidRegionHeader {
            detail: format!("头部长度 {header_size} 非法（总长 {}）", bytes.len()),
        });
    }
    if region_size < DDRL_REGION_MIN_LEN {
        return Err(Sd2SpecError::InvalidRegionHeader {
            detail: format!("单条区域记录长度 {region_size} 小于最小值 {DDRL_REGION_MIN_LEN}"),
        });
    }
    let body = &bytes[header_size..];
    if body.len() % region_size != 0 {
        return Err(Sd2SpecError::InvalidRegionHeader {
            detail: format!(
                "区域体长度 {} 不能被记录长度 {region_size} 整除",
                body.len()
            ),
        });
    }

    let count = body.len() / region_size;
    let mut regions = Vec::with_capacity(count);
    let mut seen_ids = BTreeSet::new();

    for idx in 0..count {
        let base = idx * region_size;
        let region_id = read_u32_be(body, base, "region_id")?;
        let start_frame = read_u32_be(body, base + 4, "start_frame")?;
        let stop_frame = read_u32_be(body, base + 8, "stop_frame")?;
        let synch_frame = read_u32_be(body, base + 12, "synch_frame")?;
        let timestamp_ms_first = read_u32_be(body, base + 16, "timestamp_ms_first")?;
        let timestamp_ms_second = read_u32_be(body, base + 20, "timestamp_ms_second")?;

        if stop_frame < start_frame {
            return Err(Sd2SpecError::InvalidRegionRange {
                region_id,
                start_frame,
                stop_frame,
            });
        }
        if !seen_ids.insert(region_id) {
            return Err(Sd2SpecError::DuplicateRegionId { region_id });
        }

        let name_field = &body[base + 24..base + 24 + DDRL_NAME_FIELD_LEN];
        let name = decode_pascal_string(name_field, 0)?;

        regions.push(Sd2Region {
            region_id,
            start_frame,
            stop_frame,
            synch_frame,
            timestamp_ms_first,
            timestamp_ms_second,
            name,
        });
    }

    Ok((version, resource_date, next_region_id, regions))
}

pub fn parse_sdml_markers(bytes: &[u8]) -> Result<Vec<Sd2Marker>, Sd2SpecError> {
    if bytes.len() < SDML_HEADER_LEN {
        return Err(Sd2SpecError::BufferTooShort {
            context: "sdML 标记列表头部",
            required: SDML_HEADER_LEN,
            actual: bytes.len(),
        });
    }
    let _version = read_u16_be(bytes, 0, "sdML.version")?;
    let marker_size = read_u32_be(bytes, 2, "sdML.marker_size")? as usize;
    let marker_count = usize::from(read_u16_be(bytes, 6, "sdML.marker_count")?);

    if marker_size < SDML_MARKER_MIN_LEN {
        return Err(Sd2SpecError::InvalidMarkerHeader {
            detail: format!("单条标记记录长度 {marker_size} 小于最小值 {SDML_MARKER_MIN_LEN}"),
        });
    }
    let required = SDML_HEADER_LEN
        .checked_add(marker_count.checked_mul(marker_size).ok_or(
            Sd2SpecError::ArithmeticOverflow {
                context: "sdML 记录体长度",
            },
        )?)
        .ok_or(Sd2SpecError::ArithmeticOverflow {
            context: "sdML 总长度",
        })?;
    if required > bytes.len() {
        return Err(Sd2SpecError::BufferTooShort {
            context: "sdML 标记记录体",
            required,
            actual: bytes.len(),
        });
    }

    let mut markers = Vec::with_capacity(marker_count);
    let mut seen_ids = BTreeSet::new();

    for idx in 0..marker_count {
        let base = SDML_HEADER_LEN + idx * marker_size;
        let marker_id = read_u32_be(bytes, base, "marker_id")?;
        let frame_position = read_u32_be(bytes, base + 4, "frame_position")?;
        if !seen_ids.insert(marker_id) {
            return Err(Sd2SpecError::DuplicateMarkerId { marker_id });
        }
        let label_field = &bytes[base + 8..base + marker_size];
        let label = decode_pascal_string(label_field, 0)?;
        markers.push(Sd2Marker {
            marker_id,
            frame_position,
            label,
        });
    }

    Ok(markers)
}

pub fn parse_sd2_metadata(fork: &Sd2ResourceFork) -> Result<Sd2DocumentMetadata, Sd2SpecError> {
    let mut named_str_values: BTreeMap<String, String> = BTreeMap::new();
    let mut str_by_id: BTreeMap<i16, String> = BTreeMap::new();
    let mut dd_rl_data: Option<&[u8]> = None;
    let mut sd_ml_data: Option<&[u8]> = None;

    for entry in &fork.entries {
        if entry.res_type == RES_TYPE_STR {
            let value = decode_pascal_string(&entry.data, 0)?;
            if let Some(ref name) = entry.name {
                named_str_values.insert(name.trim().to_ascii_lowercase(), value.clone());
            }
            str_by_id.insert(entry.res_id, value);
        } else if entry.res_type == RES_TYPE_DDRL && dd_rl_data.is_none() {
            dd_rl_data = Some(&entry.data);
        } else if entry.res_type == RES_TYPE_SDML && sd_ml_data.is_none() {
            sd_ml_data = Some(&entry.data);
        }
    }

    let sample_size_raw = named_str_values
        .get("sample-size")
        .or_else(|| str_by_id.get(&STR_ID_SAMPLE_SIZE))
        .ok_or(Sd2SpecError::MissingRequiredMetadata { key: "sample-size" })?;
    let sample_rate_raw = named_str_values
        .get("sample-rate")
        .or_else(|| str_by_id.get(&STR_ID_SAMPLE_RATE))
        .ok_or(Sd2SpecError::MissingRequiredMetadata { key: "sample-rate" })?;
    let channels_raw = named_str_values
        .get("channels")
        .or_else(|| str_by_id.get(&STR_ID_CHANNELS))
        .ok_or(Sd2SpecError::MissingRequiredMetadata { key: "channels" })?;

    let bit_depth = Sd2BitDepth::parse_sample_size_str(sample_size_raw)?;
    let sample_rate = Sd2SampleRate::parse_str(sample_rate_raw)?;
    let channels_num =
        channels_raw
            .trim()
            .parse::<u16>()
            .map_err(|_| Sd2SpecError::InvalidChannelCount {
                value: channels_raw.trim().to_string(),
            })?;
    let format = Sd2AudioFormat::new(sample_rate, bit_depth, channels_num)?;

    let (dd_rl_version, dd_rl_resource_date, dd_rl_next_region_id, regions) = match dd_rl_data {
        Some(raw) => {
            let (ver, date, next_id, list) = parse_ddrl_regions(raw)?;
            (Some(ver), Some(date), Some(next_id), list)
        }
        None => (None, None, None, Vec::new()),
    };

    let markers = match sd_ml_data {
        Some(raw) => parse_sdml_markers(raw)?,
        None => Vec::new(),
    };

    let mut extra_str_entries = BTreeMap::new();
    for (id, value) in str_by_id {
        if id != STR_ID_SAMPLE_SIZE && id != STR_ID_SAMPLE_RATE && id != STR_ID_CHANNELS {
            extra_str_entries.insert(id, value);
        }
    }

    Ok(Sd2DocumentMetadata {
        format,
        regions,
        markers,
        extra_str_entries,
        dd_rl_version,
        dd_rl_resource_date,
        dd_rl_next_region_id,
    })
}

pub fn parse_sd2_metadata_from_bytes(bytes: &[u8]) -> Result<Sd2DocumentMetadata, Sd2SpecError> {
    let fork_bytes = if bytes.len() >= 4
        && u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) == APPLE_DOUBLE_MAGIC
    {
        extract_resource_fork_from_apple_double(bytes)?
    } else {
        bytes
    };
    let fork = parse_resource_fork(fork_bytes)?;
    parse_sd2_metadata(&fork)
}

pub fn compute_frame_count(
    data_fork_bytes: u64,
    format: &Sd2AudioFormat,
) -> Result<u64, Sd2SpecError> {
    let frame_bytes = format.frame_size_bytes();
    if data_fork_bytes % frame_bytes != 0 {
        return Err(Sd2SpecError::DataForkMisaligned {
            data_bytes: data_fork_bytes,
            frame_bytes,
        });
    }
    Ok(data_fork_bytes / frame_bytes)
}

pub fn compute_duration_ms(
    frame_count: u64,
    sample_rate: &Sd2SampleRate,
) -> Result<u64, Sd2SpecError> {
    let mhz = sample_rate.millihertz();
    let numerator = frame_count
        .checked_mul(1_000_000)
        .ok_or(Sd2SpecError::ArithmeticOverflow {
            context: "音频时长毫秒计算",
        })?;
    Ok(numerator / mhz)
}

pub fn validate_metadata(
    meta: &Sd2DocumentMetadata,
    data_fork_bytes: Option<u64>,
) -> Result<Sd2ValidationReport, Sd2SpecError> {
    let mut warnings = Vec::new();
    let (total_frames, duration_ms) = match data_fork_bytes {
        Some(bytes) => {
            let frames = compute_frame_count(bytes, &meta.format)?;
            let dur = compute_duration_ms(frames, &meta.format.sample_rate)?;
            (Some(frames), Some(dur))
        }
        None => (None, None),
    };

    for region in &meta.regions {
        if region.synch_frame < region.start_frame || region.synch_frame > region.stop_frame {
            warnings.push(format!(
                "区域 {} ({}) 的同步帧 {} 超出自身区间 [{}, {}]",
                region.region_id,
                region.name,
                region.synch_frame,
                region.start_frame,
                region.stop_frame
            ));
        }
        if let Some(frames) = total_frames
            && u64::from(region.stop_frame) > frames
        {
            warnings.push(format!(
                "区域 {} ({}) 的结束帧 {} 超出数据叉总帧数 {}",
                region.region_id, region.name, region.stop_frame, frames
            ));
        }
    }

    if let Some(frames) = total_frames {
        for marker in &meta.markers {
            if u64::from(marker.frame_position) > frames {
                warnings.push(format!(
                    "标记 {} ({}) 的帧位置 {} 超出数据叉总帧数 {}",
                    marker.marker_id, marker.label, marker.frame_position, frames
                ));
            }
        }
    }

    Ok(Sd2ValidationReport {
        total_frames,
        duration_ms,
        warnings,
    })
}

fn encode_ddrl_regions(
    version: u16,
    resource_date: u32,
    next_region_id: u32,
    regions: &[Sd2Region],
) -> Result<Vec<u8>, Sd2SpecError> {
    let mut out = Vec::with_capacity(DDRL_HEADER_MIN_LEN + regions.len() * DDRL_REGION_MIN_LEN);
    out.extend_from_slice(&version.to_be_bytes());
    out.extend_from_slice(&(DDRL_HEADER_MIN_LEN as u32).to_be_bytes());
    out.extend_from_slice(&(DDRL_REGION_MIN_LEN as u32).to_be_bytes());
    out.extend_from_slice(&resource_date.to_be_bytes());
    out.extend_from_slice(&next_region_id.to_be_bytes());

    for region in regions {
        if region.stop_frame < region.start_frame {
            return Err(Sd2SpecError::InvalidRegionRange {
                region_id: region.region_id,
                start_frame: region.start_frame,
                stop_frame: region.stop_frame,
            });
        }
        let name_bytes = region.name.as_bytes();
        if name_bytes.len() > DDRL_NAME_FIELD_LEN - 1 {
            return Err(Sd2SpecError::InvalidPascalString {
                declared_len: name_bytes.len(),
                available: DDRL_NAME_FIELD_LEN - 1,
            });
        }
        out.extend_from_slice(&region.region_id.to_be_bytes());
        out.extend_from_slice(&region.start_frame.to_be_bytes());
        out.extend_from_slice(&region.stop_frame.to_be_bytes());
        out.extend_from_slice(&region.synch_frame.to_be_bytes());
        out.extend_from_slice(&region.timestamp_ms_first.to_be_bytes());
        out.extend_from_slice(&region.timestamp_ms_second.to_be_bytes());
        let mut name_slot = [0u8; DDRL_NAME_FIELD_LEN];
        name_slot[0] = name_bytes.len() as u8;
        name_slot[1..1 + name_bytes.len()].copy_from_slice(name_bytes);
        out.extend_from_slice(&name_slot);
    }

    Ok(out)
}

fn encode_sdml_markers(markers: &[Sd2Marker]) -> Result<Vec<u8>, Sd2SpecError> {
    let mut max_label_len: usize = 7;
    for marker in markers {
        if marker.label.len() > max_label_len {
            max_label_len = marker.label.len();
        }
    }
    let marker_size = (8 + 1 + max_label_len).max(SDML_MARKER_MIN_LEN);
    let mut out = Vec::with_capacity(SDML_HEADER_LEN + markers.len() * marker_size);
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&(marker_size as u32).to_be_bytes());
    out.extend_from_slice(&(markers.len() as u16).to_be_bytes());

    for marker in markers {
        let pstr = encode_pascal_string(&marker.label)?;
        if pstr.len() > marker_size - 8 {
            return Err(Sd2SpecError::InvalidPascalString {
                declared_len: marker.label.len(),
                available: marker_size - 9,
            });
        }
        out.extend_from_slice(&marker.marker_id.to_be_bytes());
        out.extend_from_slice(&marker.frame_position.to_be_bytes());
        out.extend_from_slice(&pstr);
        let pad = marker_size - 8 - pstr.len();
        if pad > 0 {
            out.resize(out.len() + pad, 0);
        }
    }

    Ok(out)
}

pub fn encode_sd2_resource_fork(meta: &Sd2DocumentMetadata) -> Result<Vec<u8>, Sd2SpecError> {
    let mut entries: Vec<Sd2ResourceEntry> = vec![
        Sd2ResourceEntry {
            res_type: RES_TYPE_STR,
            res_id: STR_ID_SAMPLE_SIZE,
            name: Some("sample-size".to_string()),
            attributes: 0,
            data: encode_pascal_string(&meta.format.bit_depth.bytes_per_sample().to_string())?,
        },
        Sd2ResourceEntry {
            res_type: RES_TYPE_STR,
            res_id: STR_ID_SAMPLE_RATE,
            name: Some("sample-rate".to_string()),
            attributes: 0,
            data: encode_pascal_string(&meta.format.sample_rate.to_sd2_string())?,
        },
        Sd2ResourceEntry {
            res_type: RES_TYPE_STR,
            res_id: STR_ID_CHANNELS,
            name: Some("channels".to_string()),
            attributes: 0,
            data: encode_pascal_string(&meta.format.channels.to_string())?,
        },
    ];

    for (id, value) in &meta.extra_str_entries {
        entries.push(Sd2ResourceEntry {
            res_type: RES_TYPE_STR,
            res_id: *id,
            name: None,
            attributes: 0,
            data: encode_pascal_string(value)?,
        });
    }

    if !meta.regions.is_empty() || meta.dd_rl_version.is_some() {
        let ver = meta.dd_rl_version.unwrap_or(1);
        let date = meta.dd_rl_resource_date.unwrap_or(0);
        let next_id = meta.dd_rl_next_region_id.unwrap_or(
            meta.regions
                .iter()
                .map(|r| r.region_id)
                .max()
                .map_or(1, |m| m.saturating_add(1)),
        );
        entries.push(Sd2ResourceEntry {
            res_type: RES_TYPE_DDRL,
            res_id: 1000,
            name: None,
            attributes: 0,
            data: encode_ddrl_regions(ver, date, next_id, &meta.regions)?,
        });
    }

    if !meta.markers.is_empty() {
        entries.push(Sd2ResourceEntry {
            res_type: RES_TYPE_SDML,
            res_id: 1000,
            name: None,
            attributes: 0,
            data: encode_sdml_markers(&meta.markers)?,
        });
    }

    let mut grouped: BTreeMap<[u8; 4], Vec<Sd2ResourceEntry>> = BTreeMap::new();
    for entry in entries {
        grouped.entry(entry.res_type).or_default().push(entry);
    }

    let mut data_section: Vec<u8> = Vec::new();
    let mut name_section: Vec<u8> = Vec::new();
    let mut type_entries: Vec<u8> = Vec::new();
    let mut ref_entries: Vec<u8> = Vec::new();

    let type_count = grouped.len();
    let ref_base_offset = 2 + type_count * RESOURCE_TYPE_ENTRY_LEN;

    type_entries.extend_from_slice(&((type_count - 1) as u16).to_be_bytes());

    for (res_type, list) in grouped {
        let ref_rel = ref_base_offset + ref_entries.len();
        type_entries.extend_from_slice(&res_type);
        type_entries.extend_from_slice(&((list.len() - 1) as u16).to_be_bytes());
        type_entries.extend_from_slice(&(ref_rel as u16).to_be_bytes());

        for item in list {
            let name_offset: i16 = match item.name {
                Some(ref name) => {
                    let off = name_section.len() as i16;
                    name_section.extend_from_slice(&encode_pascal_string(name)?);
                    off
                }
                None => -1,
            };
            let data_rel = data_section.len() as u32;
            data_section.extend_from_slice(&(item.data.len() as u32).to_be_bytes());
            data_section.extend_from_slice(&item.data);

            let attr_and_off = (u32::from(item.attributes) << 24) | (data_rel & 0x00FF_FFFF);
            ref_entries.extend_from_slice(&item.res_id.to_be_bytes());
            ref_entries.extend_from_slice(&name_offset.to_be_bytes());
            ref_entries.extend_from_slice(&attr_and_off.to_be_bytes());
            ref_entries.extend_from_slice(&0u32.to_be_bytes());
        }
    }

    let mut type_and_ref = Vec::with_capacity(type_entries.len() + ref_entries.len());
    type_and_ref.extend_from_slice(&type_entries);
    type_and_ref.extend_from_slice(&ref_entries);

    let type_list_offset = RESOURCE_MAP_HEADER_LEN as u16;
    let name_list_offset = (RESOURCE_MAP_HEADER_LEN + type_and_ref.len()) as u16;
    let map_length = RESOURCE_MAP_HEADER_LEN + type_and_ref.len() + name_section.len();
    let data_offset = DEFAULT_DATA_OFFSET;
    let data_length = data_section.len();
    let map_offset = data_offset + data_length;

    let mut out = vec![0u8; DEFAULT_DATA_OFFSET];
    out[0..4].copy_from_slice(&(data_offset as u32).to_be_bytes());
    out[4..8].copy_from_slice(&(map_offset as u32).to_be_bytes());
    out[8..12].copy_from_slice(&(data_length as u32).to_be_bytes());
    out[12..16].copy_from_slice(&(map_length as u32).to_be_bytes());

    out.extend_from_slice(&data_section);

    let mut map_header = [0u8; RESOURCE_MAP_HEADER_LEN];
    map_header[0..16].copy_from_slice(&out[0..16]);
    map_header[24..26].copy_from_slice(&type_list_offset.to_be_bytes());
    map_header[26..28].copy_from_slice(&name_list_offset.to_be_bytes());
    out.extend_from_slice(&map_header);
    out.extend_from_slice(&type_and_ref);
    out.extend_from_slice(&name_section);

    Ok(out)
}

pub fn encode_apple_double(resource_fork: &[u8]) -> Result<Vec<u8>, Sd2SpecError> {
    let data_offset = APPLE_DOUBLE_HEADER_LEN + APPLE_DOUBLE_ENTRY_LEN;
    let mut out = Vec::with_capacity(data_offset + resource_fork.len());
    out.extend_from_slice(&APPLE_DOUBLE_MAGIC.to_be_bytes());
    out.extend_from_slice(&0x0002_0000u32.to_be_bytes());
    out.extend_from_slice(&[0u8; 16]);
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&APPLE_DOUBLE_ENTRY_RESOURCE_FORK.to_be_bytes());
    out.extend_from_slice(&(data_offset as u32).to_be_bytes());
    out.extend_from_slice(&(resource_fork.len() as u32).to_be_bytes());
    out.extend_from_slice(resource_fork);
    Ok(out)
}

#[cfg(test)]
mod tests;
