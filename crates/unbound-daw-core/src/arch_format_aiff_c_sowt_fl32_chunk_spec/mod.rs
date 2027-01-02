use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FORM_ID: [u8; 4] = *b"FORM";
const AIFC_ID: [u8; 4] = *b"AIFC";
const FVER_ID: [u8; 4] = *b"FVER";
const COMM_ID: [u8; 4] = *b"COMM";
const SSND_ID: [u8; 4] = *b"SSND";

const AIFC_VERSION_1_TIMESTAMP: u32 = 0xA280_5140;
const FVER_BODY_SIZE: usize = 4;
const COMM_MIN_BODY_SIZE: usize = 22;
const FORM_HEADER_SIZE: usize = 12;
const CHUNK_HEADER_SIZE: usize = 8;

const TAG_NONE: [u8; 4] = *b"NONE";
const TAG_SOWT: [u8; 4] = *b"sowt";
const TAG_FL32_LOWER: [u8; 4] = *b"fl32";
const TAG_FL32_UPPER: [u8; 4] = *b"FL32";
const TAG_FL64_LOWER: [u8; 4] = *b"fl64";
const TAG_FL64_UPPER: [u8; 4] = *b"FL64";

const SOWT_SAMPLE_BITS: [u16; 3] = [8, 16, 24];
const SOWT_EXTENDED_BITS: [u16; 4] = [8, 16, 24, 32];
const FL32_SAMPLE_BITS: [u16; 1] = [32];
const FL64_SAMPLE_BITS: [u16; 1] = [64];

const EXT80_EXPONENT_BIAS: i32 = 16_383;
const EXT80_EXPONENT_MAX: u16 = 0x7FFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompressionType {
    None,
    Sowt,
    Fl32,
    Fl64,
}

impl CompressionType {
    pub fn from_fourcc(tag: [u8; 4], allow_uppercase_float: bool) -> Result<Self, AiffCError> {
        if tag == TAG_NONE {
            return Ok(Self::None);
        }
        if tag == TAG_SOWT {
            return Ok(Self::Sowt);
        }
        if tag == TAG_FL32_LOWER || (allow_uppercase_float && tag == TAG_FL32_UPPER) {
            return Ok(Self::Fl32);
        }
        if tag == TAG_FL64_LOWER || (allow_uppercase_float && tag == TAG_FL64_UPPER) {
            return Ok(Self::Fl64);
        }
        Err(AiffCError::UnsupportedCompression(tag))
    }

    pub fn fourcc(self) -> [u8; 4] {
        match self {
            Self::None => TAG_NONE,
            Self::Sowt => TAG_SOWT,
            Self::Fl32 => TAG_FL32_LOWER,
            Self::Fl64 => TAG_FL64_LOWER,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "未压缩大端脉冲编码调制",
            Self::Sowt => "小端线性脉冲编码调制",
            Self::Fl32 => "三十二位大端单精度浮点",
            Self::Fl64 => "六十四位大端双精度浮点",
        }
    }

    pub fn is_little_endian(self) -> bool {
        matches!(self, Self::Sowt)
    }

    pub fn is_float(self) -> bool {
        matches!(self, Self::Fl32 | Self::Fl64)
    }

    pub fn allowed_sample_bits(self) -> &'static [u16] {
        match self {
            Self::None | Self::Sowt => &SOWT_EXTENDED_BITS,
            Self::Fl32 => &FL32_SAMPLE_BITS,
            Self::Fl64 => &FL64_SAMPLE_BITS,
        }
    }

    pub fn standard_sowt_bits() -> &'static [u16] {
        &SOWT_SAMPLE_BITS
    }

    pub fn validate_sample_size(self, sample_size: u16) -> Result<(), AiffCError> {
        let allowed = self.allowed_sample_bits();
        if allowed.contains(&sample_size) {
            Ok(())
        } else {
            Err(AiffCError::InvalidSampleSize {
                compression: self,
                sample_size,
            })
        }
    }

    pub fn bytes_per_sample(self, sample_size: u16) -> Result<usize, AiffCError> {
        self.validate_sample_size(sample_size)?;
        let bits = usize::from(sample_size);
        Ok(bits.div_ceil(8))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AiffCError {
    BufferTooShort {
        required: usize,
        actual: usize,
        stage: &'static str,
    },
    InvalidFormId([u8; 4]),
    InvalidFormType([u8; 4]),
    DeclaredFormSizeOverflow {
        declared: u64,
        available: u64,
    },
    ChunkSizeOverflow {
        chunk_id: [u8; 4],
        declared: u32,
        remaining: usize,
    },
    InvalidFverSize(u32),
    UnsupportedFverTimestamp(u32),
    DuplicateChunk([u8; 4]),
    MissingFverChunk,
    MissingCommChunk,
    FverAfterComm,
    CommTooShort(usize),
    InvalidChannelCount {
        channels: u16,
        max_channels: u16,
    },
    InvalidSampleSize {
        compression: CompressionType,
        sample_size: u16,
    },
    InvalidSampleRate {
        raw: [u8; 10],
    },
    SampleRateOutOfRange {
        sample_rate_hz: f64,
        max_sample_rate_hz: f64,
    },
    UnsupportedCompression([u8; 4]),
    InvalidPstringLength {
        declared: usize,
        remaining: usize,
    },
    ByteAlignmentOverflow,
    FrameByteCountOverflow,
}

impl fmt::Display for AiffCError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort {
                required,
                actual,
                stage,
            } => write!(
                f,
                "解析阶段“{}”数据长度不足：至少需要 {} 字节，实际仅 {} 字节",
                stage, required, actual
            ),
            Self::InvalidFormId(id) => {
                write!(f, "无效的文件容器标识：{}", format_fourcc(*id))
            }
            Self::InvalidFormType(form_type) => {
                write!(
                    f,
                    "无效的表单类型，要求为 AIFC，实际为 {}",
                    format_fourcc(*form_type)
                )
            }
            Self::DeclaredFormSizeOverflow {
                declared,
                available,
            } => write!(
                f,
                "容器声明体长度 {} 字节超出可用数据 {} 字节",
                declared, available
            ),
            Self::ChunkSizeOverflow {
                chunk_id,
                declared,
                remaining,
            } => write!(
                f,
                "数据块 {} 声明长度 {} 字节超出剩余缓冲区 {} 字节",
                format_fourcc(*chunk_id),
                declared,
                remaining
            ),
            Self::InvalidFverSize(size) => {
                write!(f, "FVER 块体长度非法：必须为 4 字节，实际为 {} 字节", size)
            }
            Self::UnsupportedFverTimestamp(ts) => {
                write!(
                    f,
                    "不支持的 FVER 格式版本时间戳：0x{:08X}（要求 0x{:08X}）",
                    ts, AIFC_VERSION_1_TIMESTAMP
                )
            }
            Self::DuplicateChunk(id) => {
                write!(f, "检测到重复的关键数据块：{}", format_fourcc(*id))
            }
            Self::MissingFverChunk => write!(f, "缺少必需的 FVER 版本块"),
            Self::MissingCommChunk => write!(f, "缺少必需的 COMM 通用参数块"),
            Self::FverAfterComm => write!(f, "规范要求 FVER 版本块必须出现在 COMM 块之前"),
            Self::CommTooShort(actual) => {
                write!(
                    f,
                    "COMM 块体长度不足：至少需要 {} 字节，实际仅 {} 字节",
                    COMM_MIN_BODY_SIZE, actual
                )
            }
            Self::InvalidChannelCount {
                channels,
                max_channels,
            } => write!(
                f,
                "声道数非法：实际为 {}，允许范围为 1 至 {}",
                channels, max_channels
            ),
            Self::InvalidSampleSize {
                compression,
                sample_size,
            } => write!(
                f,
                "压缩格式“{}”不支持位深 {} 位",
                compression.label_zh(),
                sample_size
            ),
            Self::InvalidSampleRate { raw } => {
                write!(f, "COMM 块中的 80 位扩展浮点采样率无法解析：{:02X?}", raw)
            }
            Self::SampleRateOutOfRange {
                sample_rate_hz,
                max_sample_rate_hz,
            } => write!(
                f,
                "采样率 {:.2} 赫兹超出允许上限 {:.2} 赫兹",
                sample_rate_hz, max_sample_rate_hz
            ),
            Self::UnsupportedCompression(tag) => {
                write!(f, "不支持的压缩格式标识：{}", format_fourcc(*tag))
            }
            Self::InvalidPstringLength {
                declared,
                remaining,
            } => write!(
                f,
                "压缩名称长度字段非法：声明 {} 字节，剩余仅 {} 字节",
                declared, remaining
            ),
            Self::ByteAlignmentOverflow => write!(f, "数据块偶字节对齐计算发生溢出"),
            Self::FrameByteCountOverflow => write!(f, "音频帧字节大小或载荷总字节计算发生溢出"),
        }
    }
}

impl std::error::Error for AiffCError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FverChunk {
    pub timestamp: u32,
}

impl FverChunk {
    pub fn is_version_1(&self) -> bool {
        self.timestamp == AIFC_VERSION_1_TIMESTAMP
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommChunk {
    pub num_channels: u16,
    pub num_sample_frames: u32,
    pub sample_size: u16,
    pub sample_rate_hz: f64,
    pub raw_sample_rate: [u8; 10],
    pub compression_type: CompressionType,
    pub compression_tag: [u8; 4],
    pub compression_name: String,
}

impl CommChunk {
    pub fn frame_bytes(&self) -> Result<usize, AiffCError> {
        let per_sample = self.compression_type.bytes_per_sample(self.sample_size)?;
        usize::from(self.num_channels)
            .checked_mul(per_sample)
            .ok_or(AiffCError::FrameByteCountOverflow)
    }

    pub fn payload_bytes(&self) -> Result<u64, AiffCError> {
        let frame_size = self.frame_bytes()? as u64;
        u64::from(self.num_sample_frames)
            .checked_mul(frame_size)
            .ok_or(AiffCError::FrameByteCountOverflow)
    }

    pub fn duration_seconds(&self) -> f64 {
        if self.sample_rate_hz <= 0.0 || !self.sample_rate_hz.is_finite() {
            return 0.0;
        }
        f64::from(self.num_sample_frames) / self.sample_rate_hz
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkSpan {
    pub id: [u8; 4],
    pub offset: usize,
    pub data_offset: usize,
    pub size: u32,
    pub padded_size: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AiffCParseSpec {
    pub strict_version: bool,
    pub allow_uppercase_float_tags: bool,
    pub require_fver_before_comm: bool,
    pub max_channels: u16,
    pub max_sample_rate_hz: f64,
}

impl Default for AiffCParseSpec {
    fn default() -> Self {
        Self {
            strict_version: true,
            allow_uppercase_float_tags: true,
            require_fver_before_comm: false,
            max_channels: 64,
            max_sample_rate_hz: 768_000.0,
        }
    }
}

impl AiffCParseSpec {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn version_1_timestamp() -> u32 {
        AIFC_VERSION_1_TIMESTAMP
    }

    pub fn with_strict_version(mut self, strict: bool) -> Self {
        self.strict_version = strict;
        self
    }

    pub fn with_uppercase_float_tags(mut self, allow: bool) -> Self {
        self.allow_uppercase_float_tags = allow;
        self
    }

    pub fn with_fver_before_comm(mut self, required: bool) -> Self {
        self.require_fver_before_comm = required;
        self
    }

    pub fn with_max_channels(mut self, max_channels: u16) -> Self {
        self.max_channels = max_channels;
        self
    }

    pub fn with_max_sample_rate_hz(mut self, max_rate: f64) -> Self {
        self.max_sample_rate_hz = max_rate;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AiffCParseReport {
    pub form_size: u32,
    pub fver: FverChunk,
    pub comm: CommChunk,
    pub chunk_index: BTreeMap<[u8; 4], ChunkSpan>,
    pub seen_order: Vec<[u8; 4]>,
    pub unknown_chunks: BTreeSet<[u8; 4]>,
    pub has_ssnd: bool,
    pub ssnd_data_offset: Option<usize>,
}

pub fn decode_extended_80_be(raw: [u8; 10]) -> Result<f64, AiffCError> {
    let sign_bit = (raw[0] & 0x80) != 0;
    let raw_exp = u16::from_be_bytes([raw[0] & 0x7F, raw[1]]);
    let mantissa = u64::from_be_bytes([
        raw[2], raw[3], raw[4], raw[5], raw[6], raw[7], raw[8], raw[9],
    ]);

    if raw_exp == 0 && mantissa == 0 {
        return Err(AiffCError::InvalidSampleRate { raw });
    }
    if sign_bit || raw_exp == EXT80_EXPONENT_MAX {
        return Err(AiffCError::InvalidSampleRate { raw });
    }

    let exponent = i32::from(raw_exp) - EXT80_EXPONENT_BIAS - 63;
    let value = (mantissa as f64) * 2.0_f64.powi(exponent);
    if !value.is_finite() || value <= 0.0 {
        return Err(AiffCError::InvalidSampleRate { raw });
    }
    Ok(value)
}

pub fn encode_extended_80_be(sample_rate_hz: f64) -> Result<[u8; 10], AiffCError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(AiffCError::InvalidSampleRate { raw: [0; 10] });
    }

    let mut value = sample_rate_hz;
    let mut exp: i32 = EXT80_EXPONENT_BIAS;
    while value >= 2.0 {
        value *= 0.5;
        exp += 1;
    }
    while value < 1.0 {
        value *= 2.0;
        exp -= 1;
    }

    if exp <= 0 || exp >= i32::from(EXT80_EXPONENT_MAX) {
        return Err(AiffCError::InvalidSampleRate { raw: [0; 10] });
    }

    let scaled = value * 2.0_f64.powi(63);
    let mantissa = scaled.round() as u64;
    let exp_bytes = (exp as u16).to_be_bytes();
    let man_bytes = mantissa.to_be_bytes();

    Ok([
        exp_bytes[0],
        exp_bytes[1],
        man_bytes[0],
        man_bytes[1],
        man_bytes[2],
        man_bytes[3],
        man_bytes[4],
        man_bytes[5],
        man_bytes[6],
        man_bytes[7],
    ])
}

pub fn parse_fver_body(body: &[u8], strict_version: bool) -> Result<FverChunk, AiffCError> {
    if body.len() != FVER_BODY_SIZE {
        return Err(AiffCError::InvalidFverSize(body.len() as u32));
    }
    let timestamp = u32::from_be_bytes([body[0], body[1], body[2], body[3]]);
    if strict_version && timestamp != AIFC_VERSION_1_TIMESTAMP {
        return Err(AiffCError::UnsupportedFverTimestamp(timestamp));
    }
    Ok(FverChunk { timestamp })
}

pub fn parse_pstring(input: &[u8]) -> Result<(String, usize), AiffCError> {
    let Some((&declared_u8, rest)) = input.split_first() else {
        return Ok((String::new(), 0));
    };
    let declared = usize::from(declared_u8);
    if declared > rest.len() {
        return Err(AiffCError::InvalidPstringLength {
            declared,
            remaining: rest.len(),
        });
    }
    let text_bytes = &rest[..declared];
    let text = String::from_utf8_lossy(text_bytes).into_owned();
    let unpadded = 1_usize
        .checked_add(declared)
        .ok_or(AiffCError::ByteAlignmentOverflow)?;
    let consumed = if unpadded % 2 == 1 {
        unpadded
            .checked_add(1)
            .ok_or(AiffCError::ByteAlignmentOverflow)?
            .min(input.len())
    } else {
        unpadded
    };
    Ok((text, consumed))
}

pub fn parse_comm_body(body: &[u8], spec: &AiffCParseSpec) -> Result<CommChunk, AiffCError> {
    if body.len() < COMM_MIN_BODY_SIZE {
        return Err(AiffCError::CommTooShort(body.len()));
    }

    let num_channels = u16::from_be_bytes([body[0], body[1]]);
    if num_channels == 0 || num_channels > spec.max_channels {
        return Err(AiffCError::InvalidChannelCount {
            channels: num_channels,
            max_channels: spec.max_channels,
        });
    }

    let num_sample_frames = u32::from_be_bytes([body[2], body[3], body[4], body[5]]);
    let sample_size = u16::from_be_bytes([body[6], body[7]]);

    let raw_sample_rate = [
        body[8], body[9], body[10], body[11], body[12], body[13], body[14], body[15], body[16],
        body[17],
    ];
    let sample_rate_hz = decode_extended_80_be(raw_sample_rate)?;
    if sample_rate_hz > spec.max_sample_rate_hz {
        return Err(AiffCError::SampleRateOutOfRange {
            sample_rate_hz,
            max_sample_rate_hz: spec.max_sample_rate_hz,
        });
    }

    let compression_tag = [body[18], body[19], body[20], body[21]];
    let compression_type =
        CompressionType::from_fourcc(compression_tag, spec.allow_uppercase_float_tags)?;
    compression_type.validate_sample_size(sample_size)?;

    let (compression_name, _) = parse_pstring(&body[COMM_MIN_BODY_SIZE..])?;

    Ok(CommChunk {
        num_channels,
        num_sample_frames,
        sample_size,
        sample_rate_hz,
        raw_sample_rate,
        compression_type,
        compression_tag,
        compression_name,
    })
}

pub fn parse_aiff_c_header(
    bytes: &[u8],
    spec: &AiffCParseSpec,
) -> Result<AiffCParseReport, AiffCError> {
    if bytes.len() < FORM_HEADER_SIZE {
        return Err(AiffCError::BufferTooShort {
            required: FORM_HEADER_SIZE,
            actual: bytes.len(),
            stage: "FORM 头",
        });
    }

    let form_id = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if form_id != FORM_ID {
        return Err(AiffCError::InvalidFormId(form_id));
    }

    let form_size = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let form_type = [bytes[8], bytes[9], bytes[10], bytes[11]];
    if form_type != AIFC_ID {
        return Err(AiffCError::InvalidFormType(form_type));
    }

    let available_after_size = (bytes.len() - 8) as u64;
    if u64::from(form_size) > available_after_size {
        return Err(AiffCError::DeclaredFormSizeOverflow {
            declared: u64::from(form_size),
            available: available_after_size,
        });
    }

    let limit = 8_usize
        .checked_add(form_size as usize)
        .ok_or(AiffCError::ByteAlignmentOverflow)?;

    let mut cursor = FORM_HEADER_SIZE;
    let mut fver: Option<FverChunk> = None;
    let mut comm: Option<CommChunk> = None;
    let mut chunk_index = BTreeMap::new();
    let mut seen_order = Vec::new();
    let mut unknown_chunks = BTreeSet::new();
    let mut has_ssnd = false;
    let mut ssnd_data_offset = None;

    while cursor < limit {
        let remaining = limit - cursor;
        if remaining < CHUNK_HEADER_SIZE {
            return Err(AiffCError::BufferTooShort {
                required: CHUNK_HEADER_SIZE,
                actual: remaining,
                stage: "子块头",
            });
        }

        let chunk_id = [
            bytes[cursor],
            bytes[cursor + 1],
            bytes[cursor + 2],
            bytes[cursor + 3],
        ];
        let chunk_size = u32::from_be_bytes([
            bytes[cursor + 4],
            bytes[cursor + 5],
            bytes[cursor + 6],
            bytes[cursor + 7],
        ]);
        let data_offset = cursor
            .checked_add(CHUNK_HEADER_SIZE)
            .ok_or(AiffCError::ByteAlignmentOverflow)?;
        let body_remaining = limit - data_offset;
        let chunk_size_usize = chunk_size as usize;

        if chunk_size_usize > body_remaining {
            return Err(AiffCError::ChunkSizeOverflow {
                chunk_id,
                declared: chunk_size,
                remaining: body_remaining,
            });
        }

        let padded_size = if chunk_size_usize % 2 == 1 {
            chunk_size_usize
                .checked_add(1)
                .ok_or(AiffCError::ByteAlignmentOverflow)?
        } else {
            chunk_size_usize
        };

        let next_cursor = data_offset
            .checked_add(padded_size)
            .ok_or(AiffCError::ByteAlignmentOverflow)?;
        if next_cursor > limit && padded_size != chunk_size_usize {
            return Err(AiffCError::ChunkSizeOverflow {
                chunk_id,
                declared: chunk_size.saturating_add(1),
                remaining: body_remaining,
            });
        }

        let body = &bytes[data_offset..data_offset + chunk_size_usize];
        let span = ChunkSpan {
            id: chunk_id,
            offset: cursor,
            data_offset,
            size: chunk_size,
            padded_size,
        };

        if chunk_id == FVER_ID {
            if fver.is_some() {
                return Err(AiffCError::DuplicateChunk(FVER_ID));
            }
            if spec.require_fver_before_comm && comm.is_some() {
                return Err(AiffCError::FverAfterComm);
            }
            fver = Some(parse_fver_body(body, spec.strict_version)?);
            chunk_index.insert(chunk_id, span);
        } else if chunk_id == COMM_ID {
            if comm.is_some() {
                return Err(AiffCError::DuplicateChunk(COMM_ID));
            }
            comm = Some(parse_comm_body(body, spec)?);
            chunk_index.insert(chunk_id, span);
        } else if chunk_id == SSND_ID {
            has_ssnd = true;
            if chunk_size_usize >= 8 {
                let ssnd_offset = u32::from_be_bytes([body[0], body[1], body[2], body[3]]) as usize;
                let audio_start = data_offset
                    .checked_add(8)
                    .and_then(|base| base.checked_add(ssnd_offset))
                    .ok_or(AiffCError::ByteAlignmentOverflow)?;
                ssnd_data_offset = Some(audio_start);
            }
            chunk_index.insert(chunk_id, span);
        } else {
            unknown_chunks.insert(chunk_id);
            chunk_index.entry(chunk_id).or_insert(span);
        }

        seen_order.push(chunk_id);
        cursor = next_cursor;
    }

    let fver = fver.ok_or(AiffCError::MissingFverChunk)?;
    let comm = comm.ok_or(AiffCError::MissingCommChunk)?;

    Ok(AiffCParseReport {
        form_size,
        fver,
        comm,
        chunk_index,
        seen_order,
        unknown_chunks,
        has_ssnd,
        ssnd_data_offset,
    })
}

pub fn decode_sample_sowt_16_le(bytes: [u8; 2]) -> i16 {
    i16::from_le_bytes(bytes)
}

pub fn decode_sample_sowt_24_le(bytes: [u8; 3]) -> i32 {
    let raw = [
        bytes[0],
        bytes[1],
        bytes[2],
        if bytes[2] & 0x80 != 0 { 0xFF } else { 0x00 },
    ];
    i32::from_le_bytes(raw)
}

pub fn decode_sample_fl32_be(bytes: [u8; 4]) -> f32 {
    f32::from_be_bytes(bytes)
}

pub fn decode_sample_fl64_be(bytes: [u8; 8]) -> f64 {
    f64::from_be_bytes(bytes)
}

fn format_fourcc(tag: [u8; 4]) -> String {
    let mut out = String::with_capacity(4);
    for byte in tag {
        if byte.is_ascii_graphic() || byte == b' ' {
            out.push(char::from(byte));
        } else {
            out.push('?');
        }
    }
    out
}

#[cfg(test)]
mod tests;
