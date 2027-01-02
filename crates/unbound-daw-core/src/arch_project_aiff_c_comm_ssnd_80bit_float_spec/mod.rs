use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const EXT80_EXPONENT_BIAS: i32 = 16383;
const EXT80_EXPONENT_MAX: u16 = 0x7FFF;
const EXT80_INT_BIT: u64 = 1_u64 << 63;
const EXT80_FRAC_MASK: u64 = EXT80_INT_BIT - 1;
const MIN_SAMPLE_RATE_HZ: f64 = 1.0;
const MAX_SAMPLE_RATE_HZ: f64 = 1_536_000.0;
const MAX_SAMPLE_SIZE_BITS: u16 = 64;
const FORM_HEADER_LEN: usize = 12;
const CHUNK_HEADER_LEN: usize = 8;
const COMM_BASE_LEN: usize = 18;
const SSND_HEADER_LEN: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiffSpecError {
    InvalidFormHeader {
        actual_len: usize,
    },
    InvalidFormType {
        tag: [u8; 4],
    },
    TruncatedChunk {
        context: String,
        expected: usize,
        actual: usize,
    },
    ChunkSizeOverflow {
        context: String,
    },
    InvalidPadByte {
        chunk_id: [u8; 4],
        value: u8,
    },
    DuplicateChunk {
        chunk_id: [u8; 4],
    },
    MissingChunk {
        chunk_id: [u8; 4],
    },
    InvalidExtended80 {
        reason: String,
    },
    UnsupportedCompression {
        tag: [u8; 4],
    },
    InvalidChannelCount {
        channels: u16,
    },
    InvalidSampleSize {
        bits: u16,
    },
    InvalidSsndAlignment {
        reason: String,
    },
    InvalidPstring {
        reason: String,
    },
    FrameCountMismatch {
        expected_bytes: u64,
        actual_bytes: u64,
    },
    InvalidFourCc {
        bytes: [u8; 4],
    },
    SpecAuditFailure {
        reason: String,
    },
}

fn format_fourcc_lossy(tag: [u8; 4]) -> String {
    let mut out = String::with_capacity(4);
    for b in tag {
        if (0x20..=0x7E).contains(&b) {
            out.push(b as char);
        } else {
            out.push('?');
        }
    }
    out
}

impl fmt::Display for AiffSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFormHeader { actual_len } => {
                write!(f, "FORM 头长度或魔数无效，实际字节数：{actual_len}")
            }
            Self::InvalidFormType { tag } => {
                write!(f, "不支持的容器表单类型：{}", format_fourcc_lossy(*tag))
            }
            Self::TruncatedChunk {
                context,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "块数据被截断（{context}），预期至少 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::ChunkSizeOverflow { context } => {
                write!(f, "块长度计算溢出（{context}）")
            }
            Self::InvalidPadByte { chunk_id, value } => {
                write!(
                    f,
                    "块 {} 的偶字节对齐填充字节非零：0x{value:02X}",
                    format_fourcc_lossy(*chunk_id)
                )
            }
            Self::DuplicateChunk { chunk_id } => {
                write!(f, "检测到重复的关键块：{}", format_fourcc_lossy(*chunk_id))
            }
            Self::MissingChunk { chunk_id } => {
                write!(f, "缺少必需块：{}", format_fourcc_lossy(*chunk_id))
            }
            Self::InvalidExtended80 { reason } => {
                write!(f, "IEEE 754 80-bit 扩展浮点无效：{reason}")
            }
            Self::UnsupportedCompression { tag } => {
                write!(f, "不支持的压缩编码标识：{}", format_fourcc_lossy(*tag))
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "声道数无效：{channels}，至少需要 1 个声道")
            }
            Self::InvalidSampleSize { bits } => {
                write!(
                    f,
                    "采样位深无效：{bits}，允许范围为 1..={MAX_SAMPLE_SIZE_BITS}"
                )
            }
            Self::InvalidSsndAlignment { reason } => {
                write!(f, "SSND 块对齐校验失败：{reason}")
            }
            Self::InvalidPstring { reason } => {
                write!(f, "Pascal 字符串编解码失败：{reason}")
            }
            Self::FrameCountMismatch {
                expected_bytes,
                actual_bytes,
            } => {
                write!(
                    f,
                    "采样帧字节数不匹配：预期 {expected_bytes} 字节，实际 {actual_bytes} 字节"
                )
            }
            Self::InvalidFourCc { bytes } => {
                write!(f, "FourCC 包含非法非打印字符：{bytes:?}")
            }
            Self::SpecAuditFailure { reason } => {
                write!(f, "容器规范审计失败：{reason}")
            }
        }
    }
}

impl Error for AiffSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FourCc([u8; 4]);

impl FourCc {
    pub fn from_bytes(bytes: [u8; 4]) -> Result<Self, AiffSpecError> {
        if bytes.iter().any(|b| !(0x20..=0x7E).contains(b)) {
            return Err(AiffSpecError::InvalidFourCc { bytes });
        }
        Ok(Self(bytes))
    }

    pub fn from_bytes_raw(bytes: [u8; 4]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> [u8; 4] {
        self.0
    }

    pub fn as_ascii(&self) -> String {
        format_fourcc_lossy(self.0)
    }

    pub fn form() -> Self {
        Self(*b"FORM")
    }

    pub fn aiff() -> Self {
        Self(*b"AIFF")
    }

    pub fn aifc() -> Self {
        Self(*b"AIFC")
    }

    pub fn comm() -> Self {
        Self(*b"COMM")
    }

    pub fn ssnd() -> Self {
        Self(*b"SSND")
    }

    pub fn fver() -> Self {
        Self(*b"FVER")
    }
}

impl fmt::Display for FourCc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.as_ascii())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiffFormType {
    Aiff,
    Aifc,
}

impl AiffFormType {
    pub fn from_fourcc(tag: FourCc) -> Result<Self, AiffSpecError> {
        match tag.as_bytes() {
            [b'A', b'I', b'F', b'F'] => Ok(Self::Aiff),
            [b'A', b'I', b'F', b'C'] => Ok(Self::Aifc),
            other => Err(AiffSpecError::InvalidFormType { tag: other }),
        }
    }

    pub fn to_fourcc(self) -> FourCc {
        match self {
            Self::Aiff => FourCc::aiff(),
            Self::Aifc => FourCc::aifc(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionType {
    None,
    Sowt,
    Fl32,
    Fl64,
    Ulaw,
    Alaw,
    Custom(FourCc),
}

impl CompressionType {
    pub fn from_fourcc(tag: FourCc) -> Self {
        match &tag.as_bytes() {
            b"NONE" => Self::None,
            b"sowt" => Self::Sowt,
            b"fl32" | b"FL32" => Self::Fl32,
            b"fl64" | b"FL64" => Self::Fl64,
            b"ulaw" | b"ULAW" => Self::Ulaw,
            b"alaw" | b"ALAW" => Self::Alaw,
            _ => Self::Custom(tag),
        }
    }

    pub fn to_fourcc(self) -> FourCc {
        match self {
            Self::None => FourCc::from_bytes_raw(*b"NONE"),
            Self::Sowt => FourCc::from_bytes_raw(*b"sowt"),
            Self::Fl32 => FourCc::from_bytes_raw(*b"fl32"),
            Self::Fl64 => FourCc::from_bytes_raw(*b"fl64"),
            Self::Ulaw => FourCc::from_bytes_raw(*b"ulaw"),
            Self::Alaw => FourCc::from_bytes_raw(*b"alaw"),
            Self::Custom(tag) => tag,
        }
    }

    pub fn is_known_standard(self) -> bool {
        !matches!(self, Self::Custom(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extended80 {
    bytes: [u8; 10],
}

impl Extended80 {
    pub fn from_be_bytes(bytes: [u8; 10]) -> Self {
        Self { bytes }
    }

    pub fn to_be_bytes(&self) -> [u8; 10] {
        self.bytes
    }

    pub fn sign(&self) -> bool {
        (self.bytes[0] & 0x80) != 0
    }

    pub fn biased_exponent(&self) -> u16 {
        u16::from_be_bytes([self.bytes[0] & 0x7F, self.bytes[1]])
    }

    pub fn mantissa(&self) -> u64 {
        u64::from_be_bytes([
            self.bytes[2],
            self.bytes[3],
            self.bytes[4],
            self.bytes[5],
            self.bytes[6],
            self.bytes[7],
            self.bytes[8],
            self.bytes[9],
        ])
    }

    pub fn is_zero(&self) -> bool {
        self.biased_exponent() == 0 && self.mantissa() == 0
    }

    pub fn is_inf(&self) -> bool {
        self.biased_exponent() == EXT80_EXPONENT_MAX && (self.mantissa() & EXT80_FRAC_MASK) == 0
    }

    pub fn is_nan(&self) -> bool {
        self.biased_exponent() == EXT80_EXPONENT_MAX && (self.mantissa() & EXT80_FRAC_MASK) != 0
    }

    pub fn is_normal(&self) -> bool {
        let exp = self.biased_exponent();
        exp > 0 && exp < EXT80_EXPONENT_MAX && (self.mantissa() & EXT80_INT_BIT) != 0
    }

    pub fn to_f64(&self) -> Result<f64, AiffSpecError> {
        if self.is_nan() {
            return Err(AiffSpecError::InvalidExtended80 {
                reason: "值为 NaN，无法作为有效浮点数使用".to_string(),
            });
        }
        if self.is_inf() {
            return Err(AiffSpecError::InvalidExtended80 {
                reason: "值为无穷大，超出有效采样率范围".to_string(),
            });
        }
        let sign = self.sign();
        let exp = self.biased_exponent();
        let mant = self.mantissa();
        if exp == 0 && mant == 0 {
            return Ok(if sign { -0.0 } else { 0.0 });
        }
        if exp == 0 {
            return Err(AiffSpecError::InvalidExtended80 {
                reason: "非规格化数（subnormal）不被允许".to_string(),
            });
        }
        if (mant & EXT80_INT_BIT) == 0 {
            return Err(AiffSpecError::InvalidExtended80 {
                reason: "显式整数位（J-bit）为 0，编码不规范".to_string(),
            });
        }

        let unbiased = i32::from(exp) - EXT80_EXPONENT_BIAS;
        if unbiased > 1023 {
            return Err(AiffSpecError::InvalidExtended80 {
                reason: format!("指数超出 f64 最大范围：{unbiased}"),
            });
        }
        if unbiased < -1022 {
            return Err(AiffSpecError::InvalidExtended80 {
                reason: format!("指数低于 f64 规格化下限：{unbiased}"),
            });
        }

        let frac63 = mant & EXT80_FRAC_MASK;
        let round_bit = (frac63 >> 10) & 1;
        let sticky_bits = frac63 & ((1_u64 << 10) - 1);
        let mut frac52 = frac63 >> 11;
        let mut f64_exp = unbiased + 1023;
        if round_bit == 1 && (sticky_bits != 0 || (frac52 & 1) == 1) {
            frac52 += 1;
            if frac52 >= (1_u64 << 52) {
                frac52 = 0;
                f64_exp += 1;
                if f64_exp >= 0x7FF {
                    return Err(AiffSpecError::InvalidExtended80 {
                        reason: "舍入后指数溢出 f64 范围".to_string(),
                    });
                }
            }
        }

        let sign_bit = if sign { 1_u64 << 63 } else { 0 };
        let exp_bits = (f64_exp as u64) << 52;
        Ok(f64::from_bits(sign_bit | exp_bits | frac52))
    }

    pub fn from_f64(value: f64) -> Result<Self, AiffSpecError> {
        if value.is_nan() {
            return Err(AiffSpecError::InvalidExtended80 {
                reason: "输入 f64 为 NaN".to_string(),
            });
        }
        if value.is_infinite() {
            return Err(AiffSpecError::InvalidExtended80 {
                reason: "输入 f64 为无穷大".to_string(),
            });
        }
        let bits = value.to_bits();
        let sign = (bits >> 63) != 0;
        let f64_exp = ((bits >> 52) & 0x7FF) as i32;
        let f64_frac = bits & ((1_u64 << 52) - 1);

        if f64_exp == 0 && f64_frac == 0 {
            let mut bytes = [0_u8; 10];
            if sign {
                bytes[0] = 0x80;
            }
            return Ok(Self { bytes });
        }
        if f64_exp == 0 {
            return Err(AiffSpecError::InvalidExtended80 {
                reason: "输入 f64 为非规格化数".to_string(),
            });
        }

        let unbiased = f64_exp - 1023;
        let ext_exp = (unbiased + EXT80_EXPONENT_BIAS) as u16;
        let ext_mant = EXT80_INT_BIT | (f64_frac << 11);
        let exp_bytes = ext_exp.to_be_bytes();
        let mant_bytes = ext_mant.to_be_bytes();
        let first_byte = if sign {
            exp_bytes[0] | 0x80
        } else {
            exp_bytes[0] & 0x7F
        };
        Ok(Self {
            bytes: [
                first_byte,
                exp_bytes[1],
                mant_bytes[0],
                mant_bytes[1],
                mant_bytes[2],
                mant_bytes[3],
                mant_bytes[4],
                mant_bytes[5],
                mant_bytes[6],
                mant_bytes[7],
            ],
        })
    }

    pub fn to_sample_rate_hz(&self) -> Result<f64, AiffSpecError> {
        if self.sign() {
            return Err(AiffSpecError::InvalidExtended80 {
                reason: "采样率不能为负数".to_string(),
            });
        }
        if !self.is_normal() {
            return Err(AiffSpecError::InvalidExtended80 {
                reason: "采样率必须为规格化正数".to_string(),
            });
        }
        let hz = self.to_f64()?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&hz) {
            return Err(AiffSpecError::InvalidExtended80 {
                reason: format!(
                    "采样率超出规范允许范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）：{hz}"
                ),
            });
        }
        Ok(hz)
    }

    pub fn from_sample_rate_hz(hz: f64) -> Result<Self, AiffSpecError> {
        if !hz.is_finite() {
            return Err(AiffSpecError::InvalidExtended80 {
                reason: "采样率必须为有限实数".to_string(),
            });
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&hz) {
            return Err(AiffSpecError::InvalidExtended80 {
                reason: format!(
                    "采样率超出规范允许范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）：{hz}"
                ),
            });
        }
        Self::from_f64(hz)
    }
}

pub fn aligned_chunk_len(ck_size: u32) -> Result<u64, AiffSpecError> {
    let base = u64::from(ck_size);
    let pad = base & 1;
    base.checked_add(pad)
        .ok_or_else(|| AiffSpecError::ChunkSizeOverflow {
            context: "偶字节对齐长度".to_string(),
        })
}

pub fn encode_pstring(text: &str) -> Result<Vec<u8>, AiffSpecError> {
    let bytes = text.as_bytes();
    if bytes.len() > u8::MAX as usize {
        return Err(AiffSpecError::InvalidPstring {
            reason: format!("字符串字节长度超出 255 上限：{}", bytes.len()),
        });
    }
    let mut out = Vec::with_capacity(bytes.len() + 2);
    out.push(bytes.len() as u8);
    out.extend_from_slice(bytes);
    if !out.len().is_multiple_of(2) {
        out.push(0);
    }
    Ok(out)
}

pub fn decode_pstring(input: &[u8]) -> Result<(String, usize), AiffSpecError> {
    let Some(&str_len_u8) = input.first() else {
        return Err(AiffSpecError::InvalidPstring {
            reason: "输入为空，缺少长度前缀字节".to_string(),
        });
    };
    let str_len = str_len_u8 as usize;
    let total_unpadded = 1 + str_len;
    let total_padded = total_unpadded + (total_unpadded & 1);
    if input.len() < total_unpadded {
        return Err(AiffSpecError::InvalidPstring {
            reason: format!(
                "Pascal 字符串被截断，声明长度 {str_len}，可用数据 {} 字节",
                input.len().saturating_sub(1)
            ),
        });
    }
    let slice = &input[1..total_unpadded];
    let text = String::from_utf8(slice.to_vec()).map_err(|_| AiffSpecError::InvalidPstring {
        reason: "Pascal 字符串内容不是合法 UTF-8".to_string(),
    })?;
    let consumed = if input.len() >= total_padded {
        total_padded
    } else {
        total_unpadded
    };
    Ok((text, consumed))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkHeader {
    pub id: FourCc,
    pub size: u32,
}

pub fn encode_chunk(id: FourCc, payload: &[u8]) -> Result<Vec<u8>, AiffSpecError> {
    let size_u32 = u32::try_from(payload.len()).map_err(|_| AiffSpecError::ChunkSizeOverflow {
        context: format!("编码块 {}", id.as_ascii()),
    })?;
    let aligned = aligned_chunk_len(size_u32)?;
    let total = aligned
        .checked_add(CHUNK_HEADER_LEN as u64)
        .ok_or_else(|| AiffSpecError::ChunkSizeOverflow {
            context: format!("编码块头 {}", id.as_ascii()),
        })?;
    let total_usize = usize::try_from(total).map_err(|_| AiffSpecError::ChunkSizeOverflow {
        context: format!("转换块长度 {}", id.as_ascii()),
    })?;
    let mut out = Vec::with_capacity(total_usize);
    out.extend_from_slice(&id.as_bytes());
    out.extend_from_slice(&size_u32.to_be_bytes());
    out.extend_from_slice(payload);
    if !payload.len().is_multiple_of(2) {
        out.push(0);
    }
    Ok(out)
}

pub fn parse_chunk_headers(data: &[u8]) -> Result<Vec<ChunkHeader>, AiffSpecError> {
    let mut headers = Vec::new();
    let mut cursor = 0_usize;
    while cursor < data.len() {
        let remaining = data.len() - cursor;
        if remaining < CHUNK_HEADER_LEN {
            return Err(AiffSpecError::TruncatedChunk {
                context: "解析块头".to_string(),
                expected: CHUNK_HEADER_LEN,
                actual: remaining,
            });
        }
        let id_bytes = [
            data[cursor],
            data[cursor + 1],
            data[cursor + 2],
            data[cursor + 3],
        ];
        let size = u32::from_be_bytes([
            data[cursor + 4],
            data[cursor + 5],
            data[cursor + 6],
            data[cursor + 7],
        ]);
        let id = FourCc::from_bytes(id_bytes)?;
        let padded = aligned_chunk_len(size)?;
        let step = padded.checked_add(CHUNK_HEADER_LEN as u64).ok_or_else(|| {
            AiffSpecError::ChunkSizeOverflow {
                context: format!("推进块 {}", id.as_ascii()),
            }
        })?;
        let step_usize = usize::try_from(step).map_err(|_| AiffSpecError::ChunkSizeOverflow {
            context: format!("转换步长 {}", id.as_ascii()),
        })?;
        if remaining < step_usize {
            return Err(AiffSpecError::TruncatedChunk {
                context: format!("块 {} 载荷及对齐字节", id.as_ascii()),
                expected: step_usize,
                actual: remaining,
            });
        }
        if size % 2 == 1 {
            let pad_index = cursor + CHUNK_HEADER_LEN + size as usize;
            let pad = data[pad_index];
            if pad != 0 {
                return Err(AiffSpecError::InvalidPadByte {
                    chunk_id: id_bytes,
                    value: pad,
                });
            }
        }
        headers.push(ChunkHeader { id, size });
        cursor += step_usize;
    }
    Ok(headers)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommChunk {
    pub num_channels: u16,
    pub num_sample_frames: u32,
    pub sample_size: u16,
    pub sample_rate_ext: Extended80,
    pub compression_type: Option<CompressionType>,
    pub compression_name: Option<String>,
}

impl CommChunk {
    pub fn bytes_per_sample(&self) -> u32 {
        u32::from(self.sample_size.div_ceil(8))
    }

    pub fn frame_size_bytes(&self) -> Result<u32, AiffSpecError> {
        if self.num_channels == 0 {
            return Err(AiffSpecError::InvalidChannelCount { channels: 0 });
        }
        if self.sample_size == 0 || self.sample_size > MAX_SAMPLE_SIZE_BITS {
            return Err(AiffSpecError::InvalidSampleSize {
                bits: self.sample_size,
            });
        }
        u32::from(self.num_channels)
            .checked_mul(self.bytes_per_sample())
            .ok_or_else(|| AiffSpecError::ChunkSizeOverflow {
                context: "计算单帧字节数".to_string(),
            })
    }

    pub fn expected_pcm_payload_bytes(&self) -> Result<u64, AiffSpecError> {
        let frame_size = u64::from(self.frame_size_bytes()?);
        u64::from(self.num_sample_frames)
            .checked_mul(frame_size)
            .ok_or_else(|| AiffSpecError::ChunkSizeOverflow {
                context: "计算总 PCM 字节数".to_string(),
            })
    }

    pub fn duration_seconds(&self) -> Result<f64, AiffSpecError> {
        let rate = self.sample_rate_ext.to_sample_rate_hz()?;
        Ok(f64::from(self.num_sample_frames) / rate)
    }

    pub fn decode(form_type: AiffFormType, payload: &[u8]) -> Result<Self, AiffSpecError> {
        if payload.len() < COMM_BASE_LEN {
            return Err(AiffSpecError::TruncatedChunk {
                context: "COMM 基础字段".to_string(),
                expected: COMM_BASE_LEN,
                actual: payload.len(),
            });
        }
        let num_channels = u16::from_be_bytes([payload[0], payload[1]]);
        if num_channels == 0 {
            return Err(AiffSpecError::InvalidChannelCount { channels: 0 });
        }
        let num_sample_frames =
            u32::from_be_bytes([payload[2], payload[3], payload[4], payload[5]]);
        let sample_size = u16::from_be_bytes([payload[6], payload[7]]);
        if sample_size == 0 || sample_size > MAX_SAMPLE_SIZE_BITS {
            return Err(AiffSpecError::InvalidSampleSize { bits: sample_size });
        }
        let ext_bytes = [
            payload[8],
            payload[9],
            payload[10],
            payload[11],
            payload[12],
            payload[13],
            payload[14],
            payload[15],
            payload[16],
            payload[17],
        ];
        let sample_rate_ext = Extended80::from_be_bytes(ext_bytes);
        let _ = sample_rate_ext.to_sample_rate_hz()?;

        match form_type {
            AiffFormType::Aiff => Ok(Self {
                num_channels,
                num_sample_frames,
                sample_size,
                sample_rate_ext,
                compression_type: None,
                compression_name: None,
            }),
            AiffFormType::Aifc => {
                if payload.len() < COMM_BASE_LEN + 4 {
                    return Err(AiffSpecError::TruncatedChunk {
                        context: "AIFF-C COMM 压缩标识".to_string(),
                        expected: COMM_BASE_LEN + 4,
                        actual: payload.len(),
                    });
                }
                let tag_bytes = [payload[18], payload[19], payload[20], payload[21]];
                let tag = FourCc::from_bytes(tag_bytes)?;
                let compression_type = CompressionType::from_fourcc(tag);
                let compression_name = if payload.len() > COMM_BASE_LEN + 4 {
                    let (name, _consumed) = decode_pstring(&payload[COMM_BASE_LEN + 4..])?;
                    Some(name)
                } else {
                    Some(String::new())
                };
                Ok(Self {
                    num_channels,
                    num_sample_frames,
                    sample_size,
                    sample_rate_ext,
                    compression_type: Some(compression_type),
                    compression_name,
                })
            }
        }
    }

    pub fn encode(&self, form_type: AiffFormType) -> Result<Vec<u8>, AiffSpecError> {
        let _ = self.frame_size_bytes()?;
        let _ = self.sample_rate_ext.to_sample_rate_hz()?;
        let mut out = Vec::with_capacity(64);
        out.extend_from_slice(&self.num_channels.to_be_bytes());
        out.extend_from_slice(&self.num_sample_frames.to_be_bytes());
        out.extend_from_slice(&self.sample_size.to_be_bytes());
        out.extend_from_slice(&self.sample_rate_ext.to_be_bytes());

        if form_type == AiffFormType::Aifc {
            let comp = self.compression_type.unwrap_or(CompressionType::None);
            out.extend_from_slice(&comp.to_fourcc().as_bytes());
            let name = self.compression_name.as_deref().unwrap_or("");
            let pstr = encode_pstring(name)?;
            out.extend_from_slice(&pstr);
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SsndChunk {
    pub offset: u32,
    pub block_size: u32,
    pub sound_data: Vec<u8>,
}

impl SsndChunk {
    pub fn decode(payload: &[u8]) -> Result<Self, AiffSpecError> {
        if payload.len() < SSND_HEADER_LEN {
            return Err(AiffSpecError::TruncatedChunk {
                context: "SSND 头部".to_string(),
                expected: SSND_HEADER_LEN,
                actual: payload.len(),
            });
        }
        let offset = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
        let block_size = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
        let sound_data = payload[SSND_HEADER_LEN..].to_vec();
        if (offset as usize) > sound_data.len() {
            return Err(AiffSpecError::InvalidSsndAlignment {
                reason: format!(
                    "offset ({offset}) 超出 SSND 音数据长度 ({})",
                    sound_data.len()
                ),
            });
        }
        Ok(Self {
            offset,
            block_size,
            sound_data,
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, AiffSpecError> {
        if (self.offset as usize) > self.sound_data.len() {
            return Err(AiffSpecError::InvalidSsndAlignment {
                reason: format!(
                    "offset ({}) 超出 SSND 音数据长度 ({})",
                    self.offset,
                    self.sound_data.len()
                ),
            });
        }
        let mut out = Vec::with_capacity(SSND_HEADER_LEN + self.sound_data.len());
        out.extend_from_slice(&self.offset.to_be_bytes());
        out.extend_from_slice(&self.block_size.to_be_bytes());
        out.extend_from_slice(&self.sound_data);
        Ok(out)
    }

    pub fn aligned_data_start(&self, chunk_payload_file_offset: u64) -> Result<u64, AiffSpecError> {
        chunk_payload_file_offset
            .checked_add(SSND_HEADER_LEN as u64)
            .and_then(|v| v.checked_add(u64::from(self.offset)))
            .ok_or_else(|| AiffSpecError::ChunkSizeOverflow {
                context: "计算 SSND 采样起始偏移".to_string(),
            })
    }

    pub fn effective_audio_bytes(&self) -> Result<&[u8], AiffSpecError> {
        let start = self.offset as usize;
        if start > self.sound_data.len() {
            return Err(AiffSpecError::InvalidSsndAlignment {
                reason: format!(
                    "offset ({}) 超出 SSND 音数据长度 ({})",
                    self.offset,
                    self.sound_data.len()
                ),
            });
        }
        Ok(&self.sound_data[start..])
    }

    pub fn validate_alignment(&self, frame_size: u32) -> Result<(), AiffSpecError> {
        if frame_size == 0 {
            return Err(AiffSpecError::InvalidSsndAlignment {
                reason: "单帧字节数不能为 0".to_string(),
            });
        }
        if self.block_size > 0 && !self.offset.is_multiple_of(self.block_size) {
            return Err(AiffSpecError::InvalidSsndAlignment {
                reason: format!(
                    "offset ({}) 未按 block_size ({}) 对齐",
                    self.offset, self.block_size
                ),
            });
        }
        let audio = self.effective_audio_bytes()?;
        if !audio.len().is_multiple_of(frame_size as usize) {
            return Err(AiffSpecError::InvalidSsndAlignment {
                reason: format!(
                    "有效音频字节数 ({}) 不是单帧大小 ({frame_size}) 的整数倍",
                    audio.len()
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkOffsetEntry {
    pub id: FourCc,
    pub header_offset: u64,
    pub payload_offset: u64,
    pub size: u32,
    pub padded_size: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AiffContainer {
    pub form_type: AiffFormType,
    pub comm: CommChunk,
    pub ssnd: Option<SsndChunk>,
    pub extra_chunks: BTreeMap<String, Vec<Vec<u8>>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AiffSpecAuditReport {
    pub form_type: AiffFormType,
    pub sample_rate_hz: f64,
    pub num_channels: u16,
    pub sample_size: u16,
    pub num_sample_frames: u32,
    pub frame_size_bytes: u32,
    pub total_file_bytes: u64,
    pub chunk_counts: BTreeMap<String, usize>,
    pub chunk_offsets: Vec<ChunkOffsetEntry>,
    pub seen_fourcc: BTreeSet<String>,
    pub ssnd_present: bool,
    pub alignment_ok: bool,
    pub warnings: Vec<String>,
}

pub fn decode_aiff(bytes: &[u8]) -> Result<AiffContainer, AiffSpecError> {
    if bytes.len() < FORM_HEADER_LEN || &bytes[0..4] != b"FORM" {
        return Err(AiffSpecError::InvalidFormHeader {
            actual_len: bytes.len(),
        });
    }
    let declared_form_size = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let total_expected = u64::from(declared_form_size)
        .checked_add(8)
        .ok_or_else(|| AiffSpecError::ChunkSizeOverflow {
            context: "FORM 总长度".to_string(),
        })?;
    if (bytes.len() as u64) < total_expected {
        return Err(AiffSpecError::TruncatedChunk {
            context: "FORM 容器".to_string(),
            expected: total_expected as usize,
            actual: bytes.len(),
        });
    }
    if declared_form_size < 4 {
        return Err(AiffSpecError::InvalidFormHeader {
            actual_len: bytes.len(),
        });
    }
    let form_tag = FourCc::from_bytes([bytes[8], bytes[9], bytes[10], bytes[11]])?;
    let form_type = AiffFormType::from_fourcc(form_tag)?;

    let body_end = 8 + declared_form_size as usize;
    let body = &bytes[FORM_HEADER_LEN..body_end];
    let mut cursor = 0_usize;
    let mut comm: Option<CommChunk> = None;
    let mut ssnd: Option<SsndChunk> = None;
    let mut extra_chunks: BTreeMap<String, Vec<Vec<u8>>> = BTreeMap::new();

    while cursor < body.len() {
        let remaining = body.len() - cursor;
        if remaining < CHUNK_HEADER_LEN {
            return Err(AiffSpecError::TruncatedChunk {
                context: "容器内块头".to_string(),
                expected: CHUNK_HEADER_LEN,
                actual: remaining,
            });
        }
        let id_bytes = [
            body[cursor],
            body[cursor + 1],
            body[cursor + 2],
            body[cursor + 3],
        ];
        let size = u32::from_be_bytes([
            body[cursor + 4],
            body[cursor + 5],
            body[cursor + 6],
            body[cursor + 7],
        ]);
        let id = FourCc::from_bytes(id_bytes)?;
        let padded = aligned_chunk_len(size)?;
        let step = padded.checked_add(CHUNK_HEADER_LEN as u64).ok_or_else(|| {
            AiffSpecError::ChunkSizeOverflow {
                context: format!("容器推进块 {}", id.as_ascii()),
            }
        })?;
        let step_usize = usize::try_from(step).map_err(|_| AiffSpecError::ChunkSizeOverflow {
            context: format!("容器步长 {}", id.as_ascii()),
        })?;
        if remaining < step_usize {
            return Err(AiffSpecError::TruncatedChunk {
                context: format!("容器块 {}", id.as_ascii()),
                expected: step_usize,
                actual: remaining,
            });
        }
        let payload_start = cursor + CHUNK_HEADER_LEN;
        let payload_end = payload_start + size as usize;
        if size % 2 == 1 {
            let pad = body[payload_end];
            if pad != 0 {
                return Err(AiffSpecError::InvalidPadByte {
                    chunk_id: id_bytes,
                    value: pad,
                });
            }
        }
        let payload = &body[payload_start..payload_end];
        match &id_bytes {
            b"COMM" => {
                if comm.is_some() {
                    return Err(AiffSpecError::DuplicateChunk { chunk_id: id_bytes });
                }
                comm = Some(CommChunk::decode(form_type, payload)?);
            }
            b"SSND" => {
                if ssnd.is_some() {
                    return Err(AiffSpecError::DuplicateChunk { chunk_id: id_bytes });
                }
                ssnd = Some(SsndChunk::decode(payload)?);
            }
            _ => {
                extra_chunks
                    .entry(id.as_ascii())
                    .or_default()
                    .push(payload.to_vec());
            }
        }
        cursor += step_usize;
    }

    let comm = comm.ok_or_else(|| AiffSpecError::MissingChunk { chunk_id: *b"COMM" })?;

    Ok(AiffContainer {
        form_type,
        comm,
        ssnd,
        extra_chunks,
    })
}

pub fn encode_aiff(container: &AiffContainer) -> Result<Vec<u8>, AiffSpecError> {
    let mut body = Vec::new();
    body.extend_from_slice(&container.form_type.to_fourcc().as_bytes());

    let comm_payload = container.comm.encode(container.form_type)?;
    let comm_chunk = encode_chunk(FourCc::comm(), &comm_payload)?;
    body.extend_from_slice(&comm_chunk);

    for (key, payloads) in &container.extra_chunks {
        let key_bytes = key.as_bytes();
        if key_bytes.len() != 4 {
            return Err(AiffSpecError::SpecAuditFailure {
                reason: format!("附加块标识长度必须为 4：{key}"),
            });
        }
        let tag = FourCc::from_bytes([key_bytes[0], key_bytes[1], key_bytes[2], key_bytes[3]])?;
        for payload in payloads {
            let chunk = encode_chunk(tag, payload)?;
            body.extend_from_slice(&chunk);
        }
    }

    if let Some(ssnd) = &container.ssnd {
        let ssnd_payload = ssnd.encode()?;
        let ssnd_chunk = encode_chunk(FourCc::ssnd(), &ssnd_payload)?;
        body.extend_from_slice(&ssnd_chunk);
    }

    let form_size = u32::try_from(body.len()).map_err(|_| AiffSpecError::ChunkSizeOverflow {
        context: "编码 FORM 容器长度".to_string(),
    })?;
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(b"FORM");
    out.extend_from_slice(&form_size.to_be_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

pub fn audit_aiff_container(bytes: &[u8]) -> Result<AiffSpecAuditReport, AiffSpecError> {
    let container = decode_aiff(bytes)?;
    let sample_rate_hz = container.comm.sample_rate_ext.to_sample_rate_hz()?;
    let frame_size_bytes = container.comm.frame_size_bytes()?;

    let declared_form_size = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let body_end = 8 + declared_form_size as usize;
    let body = &bytes[FORM_HEADER_LEN..body_end];
    let mut cursor = 0_usize;
    let mut chunk_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut chunk_offsets = Vec::new();
    let mut seen_fourcc: BTreeSet<String> = BTreeSet::new();

    while cursor < body.len() {
        let id = FourCc::from_bytes([
            body[cursor],
            body[cursor + 1],
            body[cursor + 2],
            body[cursor + 3],
        ])?;
        let size = u32::from_be_bytes([
            body[cursor + 4],
            body[cursor + 5],
            body[cursor + 6],
            body[cursor + 7],
        ]);
        let padded = aligned_chunk_len(size)?;
        let header_offset = (FORM_HEADER_LEN + cursor) as u64;
        let payload_offset = header_offset + CHUNK_HEADER_LEN as u64;
        let name = id.as_ascii();
        *chunk_counts.entry(name.clone()).or_insert(0) += 1;
        seen_fourcc.insert(name);
        chunk_offsets.push(ChunkOffsetEntry {
            id,
            header_offset,
            payload_offset,
            size,
            padded_size: padded,
        });
        cursor += CHUNK_HEADER_LEN + padded as usize;
    }

    let mut warnings = Vec::new();
    let mut alignment_ok = true;
    let ssnd_present = container.ssnd.is_some();

    if let Some(ssnd) = &container.ssnd {
        if let Err(err) = ssnd.validate_alignment(frame_size_bytes) {
            alignment_ok = false;
            warnings.push(err.to_string());
        } else if container.form_type == AiffFormType::Aiff
            || matches!(
                container.comm.compression_type,
                Some(CompressionType::None | CompressionType::Sowt)
            )
        {
            let expected = container.comm.expected_pcm_payload_bytes()?;
            let actual = ssnd.effective_audio_bytes()?.len() as u64;
            if actual != expected {
                alignment_ok = false;
                warnings.push(format!(
                    "PCM 有效载荷长度与 num_sample_frames 不一致：预期 {expected} 字节，实际 {actual} 字节"
                ));
            }
        }
    } else if container.comm.num_sample_frames > 0 {
        warnings.push("COMM 声明了非零采样帧数，但容器中缺少 SSND 块".to_string());
    }

    if container.form_type == AiffFormType::Aifc && !seen_fourcc.contains("FVER") {
        warnings.push("AIFF-C 容器缺少建议的 FVER 版本块".to_string());
    }

    Ok(AiffSpecAuditReport {
        form_type: container.form_type,
        sample_rate_hz,
        num_channels: container.comm.num_channels,
        sample_size: container.comm.sample_size,
        num_sample_frames: container.comm.num_sample_frames,
        frame_size_bytes,
        total_file_bytes: body_end as u64,
        chunk_counts,
        chunk_offsets,
        seen_fourcc,
        ssnd_present,
        alignment_ok,
        warnings,
    })
}

#[cfg(test)]
mod tests;
