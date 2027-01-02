use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_FORM_HEADER_BYTES: usize = 12;
const CHUNK_HEADER_BYTES: usize = 8;
const AIFF_COMM_BASE_BYTES: usize = 18;
const AIFC_COMM_MIN_BYTES: usize = 22;
const SSND_HEADER_BYTES: usize = 8;
const EXTENDED_BIAS: i32 = 16383;
const EXTENDED_EXP_MAX: u16 = 0x7FFF;
const MIN_SAMPLE_RATE_HZ: f64 = 1.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_SAMPLE_BITS: u16 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AiffFormType {
    Aiff,
    Aifc,
}

impl AiffFormType {
    pub fn as_bytes(&self) -> [u8; 4] {
        match self {
            Self::Aiff => *b"AIFF",
            Self::Aifc => *b"AIFC",
        }
    }

    pub fn from_bytes(bytes: [u8; 4]) -> Option<Self> {
        match &bytes {
            b"AIFF" => Some(Self::Aiff),
            b"AIFC" => Some(Self::Aifc),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiffCompressionKind {
    None,
    Sowt,
    Fl32,
    Fl64,
    Ulaw,
    Alaw,
    Other([u8; 4]),
}

pub fn classify_compression(code: [u8; 4]) -> AiffCompressionKind {
    match &code {
        b"NONE" => AiffCompressionKind::None,
        b"sowt" => AiffCompressionKind::Sowt,
        b"fl32" | b"FL32" => AiffCompressionKind::Fl32,
        b"fl64" | b"FL64" => AiffCompressionKind::Fl64,
        b"ulaw" | b"ULAW" => AiffCompressionKind::Ulaw,
        b"alaw" | b"ALAW" => AiffCompressionKind::Alaw,
        _ => AiffCompressionKind::Other(code),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiffChunkHeader {
    pub id: [u8; 4],
    pub size: u32,
    pub payload_offset: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiffExtended80 {
    pub raw: [u8; 10],
}

impl AiffExtended80 {
    pub fn from_bytes(raw: [u8; 10]) -> Self {
        Self { raw }
    }

    pub fn sign(&self) -> bool {
        (self.raw[0] & 0x80) != 0
    }

    pub fn exponent(&self) -> u16 {
        u16::from_be_bytes([self.raw[0] & 0x7F, self.raw[1]])
    }

    pub fn mantissa(&self) -> u64 {
        u64::from_be_bytes([
            self.raw[2],
            self.raw[3],
            self.raw[4],
            self.raw[5],
            self.raw[6],
            self.raw[7],
            self.raw[8],
            self.raw[9],
        ])
    }

    pub fn is_zero(&self) -> bool {
        self.exponent() == 0 && self.mantissa() == 0
    }

    pub fn is_subnormal(&self) -> bool {
        self.exponent() == 0 && self.mantissa() != 0
    }

    pub fn is_infinity(&self) -> bool {
        self.exponent() == EXTENDED_EXP_MAX && (self.mantissa() & 0x7FFF_FFFF_FFFF_FFFF) == 0
    }

    pub fn is_nan(&self) -> bool {
        self.exponent() == EXTENDED_EXP_MAX && (self.mantissa() & 0x7FFF_FFFF_FFFF_FFFF) != 0
    }

    pub fn to_sample_rate_hz(&self) -> Result<f64, AiffSpecError> {
        if self.is_nan() || self.is_infinity() {
            return Err(AiffSpecError::NonFiniteSampleRate);
        }
        if self.is_zero() {
            return Err(AiffSpecError::ZeroSampleRate);
        }
        if self.sign() {
            return Err(AiffSpecError::NegativeSampleRate);
        }
        if self.is_subnormal() {
            return Err(AiffSpecError::SubnormalSampleRate);
        }
        let exp = self.exponent() as i32 - EXTENDED_BIAS;
        let mant = self.mantissa();
        if (mant & 0x8000_0000_0000_0000) == 0 {
            return Err(AiffSpecError::NonNormalMantissa);
        }
        let shift = exp - 63;
        let value = (mant as f64) * 2.0_f64.powi(shift);
        if !value.is_finite() {
            return Err(AiffSpecError::NonFiniteSampleRate);
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&value) {
            return Err(AiffSpecError::SampleRateOutOfRange { hz: value });
        }
        Ok(value)
    }

    pub fn encode_sample_rate(hz: f64) -> Result<Self, AiffSpecError> {
        if !hz.is_finite() {
            return Err(AiffSpecError::NonFiniteSampleRate);
        }
        if hz == 0.0 {
            return Err(AiffSpecError::ZeroSampleRate);
        }
        if hz < 0.0 {
            return Err(AiffSpecError::NegativeSampleRate);
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&hz) {
            return Err(AiffSpecError::SampleRateOutOfRange { hz });
        }
        let bits = hz.to_bits();
        let f64_exp = ((bits >> 52) & 0x7FF) as i32;
        let f64_frac = bits & ((1_u64 << 52) - 1);
        if f64_exp == 0 {
            return Err(AiffSpecError::SubnormalSampleRate);
        }
        let unbiased = f64_exp - 1023;
        let ext_exp = (unbiased + EXTENDED_BIAS) as u16;
        let ext_mant = (1_u64 << 63) | (f64_frac << 11);
        let mut raw = [0_u8; 10];
        let exp_bytes = ext_exp.to_be_bytes();
        raw[0] = exp_bytes[0] & 0x7F;
        raw[1] = exp_bytes[1];
        let mant_bytes = ext_mant.to_be_bytes();
        raw[2..10].copy_from_slice(&mant_bytes);
        Ok(Self { raw })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AiffCommChunk {
    pub num_channels: u16,
    pub num_sample_frames: u32,
    pub sample_size_bits: u16,
    pub sample_rate_raw: AiffExtended80,
    pub sample_rate_hz: f64,
    pub compression_type: Option<[u8; 4]>,
    pub compression_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiffSsndChunk {
    pub offset: u32,
    pub block_size: u32,
    pub data_size: u32,
    pub payload_offset: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AiffValidationReport {
    pub form_type: AiffFormType,
    pub comm: AiffCommChunk,
    pub ssnd: AiffSsndChunk,
    pub chunk_counts: BTreeMap<String, usize>,
    pub chunk_order: Vec<String>,
    pub seen_ids: BTreeSet<String>,
    pub bytes_per_frame: u64,
    pub required_pcm_bytes: u64,
    pub duration_seconds: f64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AiffSpecError {
    FileTooShort {
        actual: usize,
        minimum: usize,
    },
    InvalidFormId([u8; 4]),
    InvalidFormSize {
        declared: u32,
        available: usize,
    },
    UnsupportedFormType([u8; 4]),
    TruncatedChunkHeader {
        offset: usize,
    },
    ChunkSizeOverflow {
        id: [u8; 4],
        size: u32,
        offset: usize,
    },
    InvalidCommSize {
        form_type: AiffFormType,
        size: usize,
    },
    InvalidChannelCount(u16),
    InvalidSampleSizeBits(u16),
    NegativeSampleRate,
    ZeroSampleRate,
    NonFiniteSampleRate,
    SubnormalSampleRate,
    NonNormalMantissa,
    SampleRateOutOfRange {
        hz: f64,
    },
    MissingRequiredChunk(String),
    DuplicateRequiredChunk(String),
    InvalidPstringLength {
        declared: usize,
        available: usize,
    },
    InvalidSsndSize(usize),
    InvalidBlockAlignment {
        block_size: u32,
        offset: u32,
    },
    FrameDataMismatch {
        required_bytes: u64,
        available_bytes: u64,
    },
}

impl fmt::Display for AiffSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FileTooShort { actual, minimum } => {
                write!(
                    f,
                    "文件长度不足：实际 {actual} 字节，至少需要 {minimum} 字节"
                )
            }
            Self::InvalidFormId(id) => {
                write!(f, "非法 FORM 容器标识：{}", format_chunk_id(*id))
            }
            Self::InvalidFormSize {
                declared,
                available,
            } => {
                write!(
                    f,
                    "FORM 声明长度 {declared} 字节超过可用数据长度 {available} 字节"
                )
            }
            Self::UnsupportedFormType(ft) => {
                write!(f, "不支持的容器类型：{}", format_chunk_id(*ft))
            }
            Self::TruncatedChunkHeader { offset } => {
                write!(f, "偏移 {offset} 处的块头被截断")
            }
            Self::ChunkSizeOverflow { id, size, offset } => {
                write!(
                    f,
                    "块 {}（偏移 {offset}）声明长度 {size} 字节超出容器边界",
                    format_chunk_id(*id)
                )
            }
            Self::InvalidCommSize { form_type, size } => {
                let kind = format_chunk_id(form_type.as_bytes());
                write!(f, "{kind} 的 COMM 块长度非法：实际 {size} 字节")
            }
            Self::InvalidChannelCount(ch) => {
                write!(f, "声道数非法：{ch}，必须大于 0")
            }
            Self::InvalidSampleSizeBits(bits) => {
                write!(
                    f,
                    "位深非法：{bits} 位，必须在 1 到 {MAX_SAMPLE_BITS} 位之间"
                )
            }
            Self::NegativeSampleRate => write!(f, "80 位采样率字段不能为负数"),
            Self::ZeroSampleRate => write!(f, "80 位采样率字段不能为零"),
            Self::NonFiniteSampleRate => write!(f, "80 位采样率字段不是有限数值"),
            Self::SubnormalSampleRate => write!(f, "80 位采样率字段为非规格化数，校验未通过"),
            Self::NonNormalMantissa => write!(f, "80 位采样率字段尾数最高整数位未置位"),
            Self::SampleRateOutOfRange { hz } => {
                write!(
                    f,
                    "采样率 {hz} 赫兹超出允许范围（{MIN_SAMPLE_RATE_HZ} 到 {MAX_SAMPLE_RATE_HZ}）"
                )
            }
            Self::MissingRequiredChunk(name) => write!(f, "缺少必需块：{name}"),
            Self::DuplicateRequiredChunk(name) => write!(f, "必需块重复出现：{name}"),
            Self::InvalidPstringLength {
                declared,
                available,
            } => {
                write!(
                    f,
                    "压缩名称字符串长度非法：声明 {declared} 字节，可用 {available} 字节"
                )
            }
            Self::InvalidSsndSize(size) => {
                write!(
                    f,
                    "SSND 块长度不足：实际 {size} 字节，至少需要 {SSND_HEADER_BYTES} 字节"
                )
            }
            Self::InvalidBlockAlignment { block_size, offset } => {
                write!(f, "SSND 偏移 {offset} 未按块大小 {block_size} 对齐")
            }
            Self::FrameDataMismatch {
                required_bytes,
                available_bytes,
            } => {
                write!(
                    f,
                    "SSND 音频数据不足：帧数需要 {required_bytes} 字节，可用 {available_bytes} 字节"
                )
            }
        }
    }
}

impl std::error::Error for AiffSpecError {}

pub fn format_chunk_id(id: [u8; 4]) -> String {
    let mut out = String::with_capacity(4);
    for b in id {
        if (0x20..=0x7E).contains(&b) {
            out.push(b as char);
        } else {
            out.push('?');
        }
    }
    out
}

pub fn bytes_per_sample(sample_size_bits: u16) -> u64 {
    u64::from(sample_size_bits).div_ceil(8)
}

pub fn parse_extended80(bytes: [u8; 10]) -> AiffExtended80 {
    AiffExtended80::from_bytes(bytes)
}

pub fn validate_sample_rate_80(raw: [u8; 10]) -> Result<f64, AiffSpecError> {
    AiffExtended80::from_bytes(raw).to_sample_rate_hz()
}

pub fn encode_extended80_sample_rate(hz: f64) -> Result<[u8; 10], AiffSpecError> {
    Ok(AiffExtended80::encode_sample_rate(hz)?.raw)
}

fn read_u16_be(slice: &[u8], offset: usize) -> Option<u16> {
    let end = offset.checked_add(2)?;
    let bytes = slice.get(offset..end)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_u32_be(slice: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let bytes = slice.get(offset..end)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_fourcc(slice: &[u8], offset: usize) -> Option<[u8; 4]> {
    let end = offset.checked_add(4)?;
    let bytes = slice.get(offset..end)?;
    Some([bytes[0], bytes[1], bytes[2], bytes[3]])
}

pub fn parse_comm_chunk(
    form_type: AiffFormType,
    payload: &[u8],
) -> Result<AiffCommChunk, AiffSpecError> {
    match form_type {
        AiffFormType::Aiff => {
            if payload.len() != AIFF_COMM_BASE_BYTES {
                return Err(AiffSpecError::InvalidCommSize {
                    form_type,
                    size: payload.len(),
                });
            }
        }
        AiffFormType::Aifc => {
            if payload.len() < AIFC_COMM_MIN_BYTES {
                return Err(AiffSpecError::InvalidCommSize {
                    form_type,
                    size: payload.len(),
                });
            }
        }
    }

    let num_channels = read_u16_be(payload, 0).ok_or(AiffSpecError::InvalidCommSize {
        form_type,
        size: payload.len(),
    })?;
    if num_channels == 0 {
        return Err(AiffSpecError::InvalidChannelCount(num_channels));
    }

    let num_sample_frames = read_u32_be(payload, 2).ok_or(AiffSpecError::InvalidCommSize {
        form_type,
        size: payload.len(),
    })?;

    let sample_size_bits = read_u16_be(payload, 6).ok_or(AiffSpecError::InvalidCommSize {
        form_type,
        size: payload.len(),
    })?;
    if sample_size_bits == 0 || sample_size_bits > MAX_SAMPLE_BITS {
        return Err(AiffSpecError::InvalidSampleSizeBits(sample_size_bits));
    }

    let mut raw_rate = [0_u8; 10];
    raw_rate.copy_from_slice(&payload[8..18]);
    let sample_rate_raw = AiffExtended80::from_bytes(raw_rate);
    let sample_rate_hz = sample_rate_raw.to_sample_rate_hz()?;

    let (compression_type, compression_name) = match form_type {
        AiffFormType::Aiff => (None, None),
        AiffFormType::Aifc => {
            let comp_code = read_fourcc(payload, 18).ok_or(AiffSpecError::InvalidCommSize {
                form_type,
                size: payload.len(),
            })?;
            let name = if payload.len() > AIFC_COMM_MIN_BYTES {
                let len = usize::from(payload[AIFC_COMM_MIN_BYTES]);
                let start = AIFC_COMM_MIN_BYTES + 1;
                let end = start
                    .checked_add(len)
                    .ok_or(AiffSpecError::InvalidPstringLength {
                        declared: len,
                        available: payload.len().saturating_sub(start),
                    })?;
                if end > payload.len() {
                    return Err(AiffSpecError::InvalidPstringLength {
                        declared: len,
                        available: payload.len().saturating_sub(start),
                    });
                }
                let text = String::from_utf8_lossy(&payload[start..end]).into_owned();
                Some(text)
            } else {
                None
            };
            (Some(comp_code), name)
        }
    };

    Ok(AiffCommChunk {
        num_channels,
        num_sample_frames,
        sample_size_bits,
        sample_rate_raw,
        sample_rate_hz,
        compression_type,
        compression_name,
    })
}

pub fn parse_ssnd_chunk(
    payload: &[u8],
    payload_offset: u64,
) -> Result<AiffSsndChunk, AiffSpecError> {
    if payload.len() < SSND_HEADER_BYTES {
        return Err(AiffSpecError::InvalidSsndSize(payload.len()));
    }
    let offset = read_u32_be(payload, 0).ok_or(AiffSpecError::InvalidSsndSize(payload.len()))?;
    let block_size =
        read_u32_be(payload, 4).ok_or(AiffSpecError::InvalidSsndSize(payload.len()))?;
    let remaining = payload.len() - SSND_HEADER_BYTES;
    let data_size =
        u32::try_from(remaining).map_err(|_| AiffSpecError::InvalidSsndSize(payload.len()))?;
    if block_size > 0 && (offset % block_size) != 0 {
        return Err(AiffSpecError::InvalidBlockAlignment { block_size, offset });
    }
    Ok(AiffSsndChunk {
        offset,
        block_size,
        data_size,
        payload_offset,
    })
}

pub fn validate_pcm_alignment(
    comm: &AiffCommChunk,
    ssnd: &AiffSsndChunk,
) -> Result<(u64, u64), AiffSpecError> {
    let bps = bytes_per_sample(comm.sample_size_bits);
    let bytes_per_frame = u64::from(comm.num_channels).saturating_mul(bps);
    let required_bytes = u64::from(comm.num_sample_frames).saturating_mul(bytes_per_frame);
    let available_bytes = u64::from(ssnd.data_size).saturating_sub(u64::from(ssnd.offset));

    let is_uncompressed = match comm.compression_type {
        None => true,
        Some(code) => matches!(
            classify_compression(code),
            AiffCompressionKind::None | AiffCompressionKind::Sowt
        ),
    };

    if is_uncompressed && available_bytes < required_bytes {
        return Err(AiffSpecError::FrameDataMismatch {
            required_bytes,
            available_bytes,
        });
    }

    Ok((bytes_per_frame, required_bytes))
}

pub fn validate_aiff_bytes(data: &[u8]) -> Result<AiffValidationReport, AiffSpecError> {
    if data.len() < MIN_FORM_HEADER_BYTES {
        return Err(AiffSpecError::FileTooShort {
            actual: data.len(),
            minimum: MIN_FORM_HEADER_BYTES,
        });
    }
    let form_id = read_fourcc(data, 0).ok_or(AiffSpecError::FileTooShort {
        actual: data.len(),
        minimum: MIN_FORM_HEADER_BYTES,
    })?;
    if &form_id != b"FORM" {
        return Err(AiffSpecError::InvalidFormId(form_id));
    }
    let form_size = read_u32_be(data, 4).ok_or(AiffSpecError::FileTooShort {
        actual: data.len(),
        minimum: MIN_FORM_HEADER_BYTES,
    })?;
    let available_after_header = data.len() - 8;
    if usize::try_from(form_size).map_err(|_| AiffSpecError::InvalidFormSize {
        declared: form_size,
        available: available_after_header,
    })? > available_after_header
    {
        return Err(AiffSpecError::InvalidFormSize {
            declared: form_size,
            available: available_after_header,
        });
    }
    let form_type_raw = read_fourcc(data, 8).ok_or(AiffSpecError::FileTooShort {
        actual: data.len(),
        minimum: MIN_FORM_HEADER_BYTES,
    })?;
    let form_type = AiffFormType::from_bytes(form_type_raw)
        .ok_or(AiffSpecError::UnsupportedFormType(form_type_raw))?;

    let form_end = 8 + form_size as usize;
    let mut cursor = MIN_FORM_HEADER_BYTES;
    let mut chunk_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut chunk_order: Vec<String> = Vec::new();
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut comm: Option<AiffCommChunk> = None;
    let mut ssnd: Option<AiffSsndChunk> = None;

    while cursor < form_end {
        if cursor + CHUNK_HEADER_BYTES > form_end {
            return Err(AiffSpecError::TruncatedChunkHeader { offset: cursor });
        }
        let id = read_fourcc(data, cursor)
            .ok_or(AiffSpecError::TruncatedChunkHeader { offset: cursor })?;
        let size = read_u32_be(data, cursor + 4)
            .ok_or(AiffSpecError::TruncatedChunkHeader { offset: cursor })?;
        let payload_start = cursor + CHUNK_HEADER_BYTES;
        let payload_end =
            payload_start
                .checked_add(size as usize)
                .ok_or(AiffSpecError::ChunkSizeOverflow {
                    id,
                    size,
                    offset: cursor,
                })?;
        if payload_end > form_end {
            return Err(AiffSpecError::ChunkSizeOverflow {
                id,
                size,
                offset: cursor,
            });
        }
        let payload = &data[payload_start..payload_end];
        let name = format_chunk_id(id);
        *chunk_counts.entry(name.clone()).or_insert(0) += 1;
        chunk_order.push(name.clone());
        seen_ids.insert(name.clone());

        match &id {
            b"COMM" => {
                if comm.is_some() {
                    return Err(AiffSpecError::DuplicateRequiredChunk(name));
                }
                comm = Some(parse_comm_chunk(form_type, payload)?);
            }
            b"SSND" => {
                if ssnd.is_some() {
                    return Err(AiffSpecError::DuplicateRequiredChunk(name));
                }
                ssnd = Some(parse_ssnd_chunk(payload, payload_start as u64)?);
            }
            b"FVER" => {
                if form_type == AiffFormType::Aiff {
                    warnings.push(String::from("AIFF 容器中出现 AIFF-C 的 FVER 块"));
                }
            }
            _ => {}
        }

        let pad = usize::from((size & 1) == 1);
        cursor = payload_end.saturating_add(pad);
        if cursor > form_end && pad == 1 && payload_end == form_end {
            warnings.push(format!("奇数长度块 {name} 末尾缺少对齐填充字节"));
            cursor = form_end;
        }
    }

    let comm_chunk =
        comm.ok_or_else(|| AiffSpecError::MissingRequiredChunk(String::from("COMM")))?;
    let ssnd_chunk =
        ssnd.ok_or_else(|| AiffSpecError::MissingRequiredChunk(String::from("SSND")))?;

    if form_type == AiffFormType::Aifc && !seen_ids.contains("FVER") {
        warnings.push(String::from("AIFF-C 容器缺少建议的 FVER 版本块"));
    }

    let (bytes_per_frame, required_pcm_bytes) = validate_pcm_alignment(&comm_chunk, &ssnd_chunk)?;
    let duration_seconds = f64::from(comm_chunk.num_sample_frames) / comm_chunk.sample_rate_hz;

    Ok(AiffValidationReport {
        form_type,
        comm: comm_chunk,
        ssnd: ssnd_chunk,
        chunk_counts,
        chunk_order,
        seen_ids,
        bytes_per_frame,
        required_pcm_bytes,
        duration_seconds,
        warnings,
    })
}

#[cfg(test)]
mod tests;
