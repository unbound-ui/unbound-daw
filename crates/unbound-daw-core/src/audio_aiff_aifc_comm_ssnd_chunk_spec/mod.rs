use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FORM_CHUNK_ID: [u8; 4] = *b"FORM";
const AIFF_FORM_ID: [u8; 4] = *b"AIFF";
const AIFC_FORM_ID: [u8; 4] = *b"AIFC";
const FVER_CHUNK_ID: [u8; 4] = *b"FVER";
const COMM_CHUNK_ID: [u8; 4] = *b"COMM";
const SSND_CHUNK_ID: [u8; 4] = *b"SSND";
const MARK_CHUNK_ID: [u8; 4] = *b"MARK";
const AIFC_FORMAT_VERSION_TIMESTAMP: u32 = 0xA280_5140;
const COMPRESSION_NONE_FOURCC: [u8; 4] = *b"NONE";
const COMPRESSION_SOWT_FOURCC: [u8; 4] = *b"sowt";
const COMPRESSION_FL32_FOURCC: [u8; 4] = *b"fl32";
const COMPRESSION_FL64_FOURCC: [u8; 4] = *b"fl64";
const EXTENDED80_EXPONENT_BIAS: i32 = 16383;
const F64_EXPONENT_BIAS: i32 = 1023;
const MIN_SAMPLE_RATE_HZ: f64 = 1.0;
const MAX_SAMPLE_RATE_HZ: f64 = 5_644_800.0;
const MIN_SAMPLE_SIZE_BITS: u16 = 1;
const MAX_PCM_SAMPLE_SIZE_BITS: u16 = 32;
const MAX_PASCAL_STRING_LEN: usize = 255;

pub fn aifc_version_1_timestamp() -> u32 {
    AIFC_FORMAT_VERSION_TIMESTAMP
}

pub fn min_sample_rate_hz() -> f64 {
    MIN_SAMPLE_RATE_HZ
}

pub fn max_sample_rate_hz() -> f64 {
    MAX_SAMPLE_RATE_HZ
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiffChunkError {
    UnexpectedEof {
        context: String,
        expected: usize,
        actual: usize,
    },
    InvalidFormHeader {
        reason: String,
    },
    InvalidChunkSize {
        chunk_id: [u8; 4],
        reason: String,
    },
    InvalidPaddingByte {
        chunk_id: [u8; 4],
        actual: u8,
    },
    DuplicateChunk {
        chunk_id: [u8; 4],
    },
    MissingRequiredChunk {
        chunk_id: [u8; 4],
    },
    UnexpectedChunkForForm {
        chunk_id: [u8; 4],
        form_type: AiffFormType,
    },
    InvalidFverTimestamp {
        actual: u32,
        expected: u32,
    },
    InvalidExtended80 {
        reason: String,
    },
    InvalidSampleRate {
        reason: String,
    },
    InvalidCommChunk {
        reason: String,
    },
    UnsupportedCompression {
        fourcc: [u8; 4],
    },
    InvalidPascalString {
        reason: String,
    },
    InvalidSsndChunk {
        reason: String,
    },
    InvalidMarkChunk {
        reason: String,
    },
    NumericOverflow {
        context: String,
    },
}

fn format_fourcc(fourcc: [u8; 4]) -> String {
    let mut text = String::with_capacity(4);
    for byte in fourcc {
        if byte.is_ascii_graphic() || byte == b' ' {
            text.push(byte as char);
        } else {
            text.push('?');
        }
    }
    text
}

impl fmt::Display for AiffChunkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEof {
                context,
                expected,
                actual,
            } => write!(
                f,
                "数据长度不足（{context}）：至少需要 {expected} 字节，实际仅有 {actual} 字节"
            ),
            Self::InvalidFormHeader { reason } => {
                write!(f, "无效的 FORM 容器头：{reason}")
            }
            Self::InvalidChunkSize { chunk_id, reason } => {
                write!(f, "块 {} 长度非法：{reason}", format_fourcc(*chunk_id))
            }
            Self::InvalidPaddingByte { chunk_id, actual } => {
                write!(
                    f,
                    "块 {} 奇数长度末尾偶字节填充必须为 0x00，实际为 0x{actual:02X}",
                    format_fourcc(*chunk_id)
                )
            }
            Self::DuplicateChunk { chunk_id } => {
                write!(f, "容器包含重复的唯一块：{}", format_fourcc(*chunk_id))
            }
            Self::MissingRequiredChunk { chunk_id } => {
                write!(f, "容器缺少必需块：{}", format_fourcc(*chunk_id))
            }
            Self::UnexpectedChunkForForm {
                chunk_id,
                form_type,
            } => {
                write!(
                    f,
                    "块 {} 不允许出现在 {} 容器中",
                    format_fourcc(*chunk_id),
                    format_fourcc(form_type.fourcc())
                )
            }
            Self::InvalidFverTimestamp { actual, expected } => {
                write!(
                    f,
                    "FVER 版本时间戳非法：期望 0x{expected:08X}，实际为 0x{actual:08X}"
                )
            }
            Self::InvalidExtended80 { reason } => {
                write!(f, "无效的 80-bit IEEE 754 Extended 浮点值：{reason}")
            }
            Self::InvalidSampleRate { reason } => {
                write!(f, "无效的采样率：{reason}")
            }
            Self::InvalidCommChunk { reason } => {
                write!(f, "无效的 COMM 块：{reason}")
            }
            Self::UnsupportedCompression { fourcc } => {
                write!(
                    f,
                    "不支持的 AIFF-C 压缩编码标识：{}",
                    format_fourcc(*fourcc)
                )
            }
            Self::InvalidPascalString { reason } => {
                write!(f, "无效的 Pascal 字符串：{reason}")
            }
            Self::InvalidSsndChunk { reason } => {
                write!(f, "无效的 SSND 块：{reason}")
            }
            Self::InvalidMarkChunk { reason } => {
                write!(f, "无效的 MARK 块：{reason}")
            }
            Self::NumericOverflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
        }
    }
}

impl std::error::Error for AiffChunkError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AiffFormType {
    Aiff,
    Aifc,
}

impl AiffFormType {
    pub fn fourcc(self) -> [u8; 4] {
        match self {
            Self::Aiff => AIFF_FORM_ID,
            Self::Aifc => AIFC_FORM_ID,
        }
    }

    pub fn from_fourcc(fourcc: [u8; 4]) -> Result<Self, AiffChunkError> {
        match fourcc {
            AIFF_FORM_ID => Ok(Self::Aiff),
            AIFC_FORM_ID => Ok(Self::Aifc),
            _ => Err(AiffChunkError::InvalidFormHeader {
                reason: format!(
                    "不支持的容器类型标识 {}，仅支持 AIFF 或 AIFC",
                    format_fourcc(fourcc)
                ),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AifcCompression {
    None,
    Sowt,
    Fl32,
    Fl64,
}

impl AifcCompression {
    pub fn fourcc(self) -> [u8; 4] {
        match self {
            Self::None => COMPRESSION_NONE_FOURCC,
            Self::Sowt => COMPRESSION_SOWT_FOURCC,
            Self::Fl32 => COMPRESSION_FL32_FOURCC,
            Self::Fl64 => COMPRESSION_FL64_FOURCC,
        }
    }

    pub fn from_fourcc(fourcc: [u8; 4]) -> Result<Self, AiffChunkError> {
        match fourcc {
            COMPRESSION_NONE_FOURCC => Ok(Self::None),
            COMPRESSION_SOWT_FOURCC => Ok(Self::Sowt),
            COMPRESSION_FL32_FOURCC => Ok(Self::Fl32),
            COMPRESSION_FL64_FOURCC => Ok(Self::Fl64),
            _ => Err(AiffChunkError::UnsupportedCompression { fourcc }),
        }
    }

    pub fn default_name(self) -> &'static str {
        match self {
            Self::None => "not compressed",
            Self::Sowt => "sowt little-endian PCM",
            Self::Fl32 => "32-bit IEEE float",
            Self::Fl64 => "64-bit IEEE float",
        }
    }

    pub fn validate_sample_size(self, sample_size_bits: u16) -> Result<(), AiffChunkError> {
        match self {
            Self::None | Self::Sowt => {
                if !(MIN_SAMPLE_SIZE_BITS..=MAX_PCM_SAMPLE_SIZE_BITS).contains(&sample_size_bits) {
                    return Err(AiffChunkError::InvalidCommChunk {
                        reason: format!(
                            "PCM 压缩格式 {} 的位深必须在 1..=32 之间，实际为 {sample_size_bits}",
                            format_fourcc(self.fourcc())
                        ),
                    });
                }
                Ok(())
            }
            Self::Fl32 => {
                if sample_size_bits != 32 {
                    return Err(AiffChunkError::InvalidCommChunk {
                        reason: format!("fl32 浮点格式要求位深为 32，实际为 {sample_size_bits}"),
                    });
                }
                Ok(())
            }
            Self::Fl64 => {
                if sample_size_bits != 64 {
                    return Err(AiffChunkError::InvalidCommChunk {
                        reason: format!("fl64 浮点格式要求位深为 64，实际为 {sample_size_bits}"),
                    });
                }
                Ok(())
            }
        }
    }
}

pub fn encode_extended80_f64(value: f64) -> Result<[u8; 10], AiffChunkError> {
    if value.is_nan() {
        return Err(AiffChunkError::InvalidExtended80 {
            reason: "输入 f64 值为 NaN，禁止编码".to_string(),
        });
    }
    if value.is_infinite() {
        return Err(AiffChunkError::InvalidExtended80 {
            reason: "输入 f64 值为无穷大，禁止编码".to_string(),
        });
    }

    let bits = value.to_bits();
    let sign = ((bits >> 63) & 1) as u16;
    let raw_exp = ((bits >> 52) & 0x7FF) as i32;
    let frac = bits & 0x000F_FFFF_FFFF_FFFF;

    let (ext_exp, mantissa) = if raw_exp == 0 && frac == 0 {
        (0u16, 0u64)
    } else if raw_exp == 0 {
        let shift = frac.leading_zeros();
        let norm_mantissa = frac << shift;
        let unbiased_exp = -1022 - (shift as i32 - 11);
        let biased = unbiased_exp + EXTENDED80_EXPONENT_BIAS;
        (biased as u16, norm_mantissa)
    } else {
        let unbiased_exp = raw_exp - F64_EXPONENT_BIAS;
        let biased = unbiased_exp + EXTENDED80_EXPONENT_BIAS;
        let norm_mantissa = (1u64 << 63) | (frac << 11);
        (biased as u16, norm_mantissa)
    };

    let sign_exp = (sign << 15) | (ext_exp & 0x7FFF);
    let mut out = [0u8; 10];
    let exp_bytes = sign_exp.to_be_bytes();
    out[0] = exp_bytes[0];
    out[1] = exp_bytes[1];
    let mant_bytes = mantissa.to_be_bytes();
    out[2..10].copy_from_slice(&mant_bytes);
    Ok(out)
}

pub fn decode_extended80_f64(bytes: [u8; 10]) -> Result<f64, AiffChunkError> {
    let sign_exp = u16::from_be_bytes([bytes[0], bytes[1]]);
    let sign = (sign_exp >> 15) != 0;
    let raw_exp = (sign_exp & 0x7FFF) as i32;
    let mantissa = u64::from_be_bytes([
        bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9],
    ]);

    if raw_exp == 0x7FFF {
        let frac_part = mantissa & 0x7FFF_FFFF_FFFF_FFFF;
        if frac_part == 0 {
            return Err(AiffChunkError::InvalidExtended80 {
                reason: "80-bit 扩展浮点值为无穷大".to_string(),
            });
        }
        return Err(AiffChunkError::InvalidExtended80 {
            reason: "80-bit 扩展浮点值为 NaN".to_string(),
        });
    }

    if raw_exp == 0 && mantissa == 0 {
        return Ok(if sign { -0.0 } else { 0.0 });
    }

    let (unbiased_exp, norm_mantissa) = if raw_exp == 0 {
        let shift = mantissa.leading_zeros();
        let shifted = mantissa << shift;
        let exp = (1 - EXTENDED80_EXPONENT_BIAS) - (shift as i32);
        (exp, shifted)
    } else {
        if (mantissa >> 63) == 0 {
            return Err(AiffChunkError::InvalidExtended80 {
                reason: "80-bit 扩展浮点规格化数的显式整数位必须为 1".to_string(),
            });
        }
        (raw_exp - EXTENDED80_EXPONENT_BIAS, mantissa)
    };

    let mut f64_exp = unbiased_exp + F64_EXPONENT_BIAS;
    if f64_exp >= 0x7FF {
        return Err(AiffChunkError::InvalidExtended80 {
            reason: "80-bit 扩展浮点值超出 f64 有限范围".to_string(),
        });
    }

    let sign_bit = (sign as u64) << 63;
    if f64_exp > 0 {
        let frac63 = norm_mantissa & 0x7FFF_FFFF_FFFF_FFFF;
        let mut frac52 = frac63 >> 11;
        let rem = frac63 & 0x7FF;
        let round_bit = (rem >> 10) & 1;
        let sticky = (rem & 0x3FF) != 0;
        if round_bit == 1 && (sticky || (frac52 & 1) == 1) {
            frac52 += 1;
            if frac52 == (1u64 << 52) {
                frac52 = 0;
                f64_exp += 1;
                if f64_exp >= 0x7FF {
                    return Err(AiffChunkError::InvalidExtended80 {
                        reason: "80-bit 扩展浮点值舍入后超出 f64 有限范围".to_string(),
                    });
                }
            }
        }
        let bits = sign_bit | ((f64_exp as u64) << 52) | frac52;
        return Ok(f64::from_bits(bits));
    }

    let subnormal_shift = (1 - f64_exp) as u32;
    let total_shift = 11u32.saturating_add(subnormal_shift);
    if total_shift >= 64 {
        if total_shift == 64 {
            let round_bit = norm_mantissa >> 63;
            let sticky = (norm_mantissa & 0x7FFF_FFFF_FFFF_FFFF) != 0;
            if round_bit == 1 && sticky {
                return Ok(f64::from_bits(sign_bit | 1));
            }
        }
        return Ok(if sign { -0.0 } else { 0.0 });
    }

    let mut sub_frac = norm_mantissa >> total_shift;
    let mask = (1u64 << total_shift) - 1;
    let rem = norm_mantissa & mask;
    let half = 1u64 << (total_shift - 1);
    if rem > half || (rem == half && (sub_frac & 1) == 1) {
        sub_frac += 1;
    }
    let bits = sign_bit | sub_frac;
    Ok(f64::from_bits(bits))
}

pub fn validate_sample_rate_hz(sample_rate_hz: f64) -> Result<(), AiffChunkError> {
    if sample_rate_hz.is_nan() {
        return Err(AiffChunkError::InvalidSampleRate {
            reason: "采样率不能为 NaN".to_string(),
        });
    }
    if sample_rate_hz.is_infinite() {
        return Err(AiffChunkError::InvalidSampleRate {
            reason: "采样率不能为无穷大".to_string(),
        });
    }
    if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(AiffChunkError::InvalidSampleRate {
            reason: format!(
                "采样率 {sample_rate_hz} Hz 超出合法范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
            ),
        });
    }
    Ok(())
}

pub fn encode_sample_rate_extended80(sample_rate_hz: f64) -> Result<[u8; 10], AiffChunkError> {
    validate_sample_rate_hz(sample_rate_hz)?;
    encode_extended80_f64(sample_rate_hz)
}

pub fn decode_sample_rate_extended80(bytes: [u8; 10]) -> Result<f64, AiffChunkError> {
    let rate = decode_extended80_f64(bytes)?;
    validate_sample_rate_hz(rate)?;
    Ok(rate)
}

pub fn encode_pascal_string(text: &str) -> Result<Vec<u8>, AiffChunkError> {
    let raw = text.as_bytes();
    if raw.len() > MAX_PASCAL_STRING_LEN {
        return Err(AiffChunkError::InvalidPascalString {
            reason: format!(
                "Pascal 字符串字节长度为 {}，超过最大上限 {MAX_PASCAL_STRING_LEN}",
                raw.len()
            ),
        });
    }
    let total_len = 1 + raw.len();
    let padded_len = total_len + (total_len % 2);
    let mut out = Vec::with_capacity(padded_len);
    out.push(raw.len() as u8);
    out.extend_from_slice(raw);
    if total_len % 2 == 1 {
        out.push(0);
    }
    Ok(out)
}

pub fn decode_pascal_string(bytes: &[u8]) -> Result<(String, usize), AiffChunkError> {
    if bytes.is_empty() {
        return Err(AiffChunkError::InvalidPascalString {
            reason: "Pascal 字符串缺少长度前缀字节".to_string(),
        });
    }
    let str_len = bytes[0] as usize;
    let unpadded_len = 1 + str_len;
    let consumed = unpadded_len + (unpadded_len % 2);
    if bytes.len() < consumed {
        return Err(AiffChunkError::InvalidPascalString {
            reason: format!(
                "Pascal 字符串数据截断：需要 {consumed} 字节（含偶字节对齐），实际仅有 {} 字节",
                bytes.len()
            ),
        });
    }
    if unpadded_len % 2 == 1 && bytes[unpadded_len] != 0 {
        return Err(AiffChunkError::InvalidPascalString {
            reason: format!(
                "Pascal 字符串末尾偶字节填充必须为 0x00，实际为 0x{:02X}",
                bytes[unpadded_len]
            ),
        });
    }
    let text = String::from_utf8(bytes[1..unpadded_len].to_vec()).map_err(|_| {
        AiffChunkError::InvalidPascalString {
            reason: "Pascal 字符串包含非法 UTF-8 字节序列".to_string(),
        }
    })?;
    Ok((text, consumed))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FverChunk {
    pub timestamp: u32,
}

impl FverChunk {
    pub fn version_1() -> Self {
        Self {
            timestamp: AIFC_FORMAT_VERSION_TIMESTAMP,
        }
    }

    pub fn validate(&self) -> Result<(), AiffChunkError> {
        if self.timestamp != AIFC_FORMAT_VERSION_TIMESTAMP {
            return Err(AiffChunkError::InvalidFverTimestamp {
                actual: self.timestamp,
                expected: AIFC_FORMAT_VERSION_TIMESTAMP,
            });
        }
        Ok(())
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>, AiffChunkError> {
        self.validate()?;
        Ok(self.timestamp.to_be_bytes().to_vec())
    }

    pub fn decode_payload(payload: &[u8]) -> Result<Self, AiffChunkError> {
        if payload.len() != 4 {
            return Err(AiffChunkError::InvalidChunkSize {
                chunk_id: FVER_CHUNK_ID,
                reason: format!("FVER 块载荷必须为 4 字节，实际为 {} 字节", payload.len()),
            });
        }
        let timestamp = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
        let chunk = Self { timestamp };
        chunk.validate()?;
        Ok(chunk)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommChunk {
    pub num_channels: u16,
    pub num_sample_frames: u32,
    pub sample_size_bits: u16,
    pub sample_rate_hz: f64,
    pub compression: Option<AifcCompression>,
    pub compression_name: Option<String>,
}

impl CommChunk {
    pub fn new_aiff(
        num_channels: u16,
        num_sample_frames: u32,
        sample_size_bits: u16,
        sample_rate_hz: f64,
    ) -> Self {
        Self {
            num_channels,
            num_sample_frames,
            sample_size_bits,
            sample_rate_hz,
            compression: None,
            compression_name: None,
        }
    }

    pub fn new_aifc(
        num_channels: u16,
        num_sample_frames: u32,
        sample_size_bits: u16,
        sample_rate_hz: f64,
        compression: AifcCompression,
        compression_name: Option<String>,
    ) -> Self {
        let name = compression_name.unwrap_or_else(|| compression.default_name().to_string());
        Self {
            num_channels,
            num_sample_frames,
            sample_size_bits,
            sample_rate_hz,
            compression: Some(compression),
            compression_name: Some(name),
        }
    }

    pub fn frame_byte_size(&self) -> Result<usize, AiffChunkError> {
        let bytes_per_sample = usize::from(self.sample_size_bits).div_ceil(8);
        bytes_per_sample
            .checked_mul(usize::from(self.num_channels))
            .ok_or_else(|| AiffChunkError::NumericOverflow {
                context: "计算单帧音频字节数".to_string(),
            })
    }

    pub fn expected_audio_data_bytes(&self) -> Result<u64, AiffChunkError> {
        let frame_bytes = self.frame_byte_size()? as u64;
        u64::from(self.num_sample_frames)
            .checked_mul(frame_bytes)
            .ok_or_else(|| AiffChunkError::NumericOverflow {
                context: "计算音频总采样字节数".to_string(),
            })
    }

    pub fn validate(&self, form_type: AiffFormType) -> Result<(), AiffChunkError> {
        if self.num_channels == 0 {
            return Err(AiffChunkError::InvalidCommChunk {
                reason: "声道数必须大于 0".to_string(),
            });
        }
        validate_sample_rate_hz(self.sample_rate_hz)?;

        match form_type {
            AiffFormType::Aiff => {
                if self.compression.is_some() || self.compression_name.is_some() {
                    return Err(AiffChunkError::InvalidCommChunk {
                        reason: "标准 AIFF 的 COMM 块不能携带压缩编码字段".to_string(),
                    });
                }
                if !(MIN_SAMPLE_SIZE_BITS..=MAX_PCM_SAMPLE_SIZE_BITS)
                    .contains(&self.sample_size_bits)
                {
                    return Err(AiffChunkError::InvalidCommChunk {
                        reason: format!(
                            "标准 AIFF 位深必须在 1..=32 之间，实际为 {}",
                            self.sample_size_bits
                        ),
                    });
                }
            }
            AiffFormType::Aifc => {
                let compression =
                    self.compression
                        .ok_or_else(|| AiffChunkError::InvalidCommChunk {
                            reason: "AIFF-C 的 COMM 块必须指定压缩编码类型".to_string(),
                        })?;
                compression.validate_sample_size(self.sample_size_bits)?;
                let name = self.compression_name.as_deref().ok_or_else(|| {
                    AiffChunkError::InvalidCommChunk {
                        reason: "AIFF-C 的 COMM 块必须提供压缩名称 Pascal 字符串".to_string(),
                    }
                })?;
                if name.len() > MAX_PASCAL_STRING_LEN {
                    return Err(AiffChunkError::InvalidPascalString {
                        reason: format!(
                            "COMM 压缩名称长度为 {} 字节，超过上限 {MAX_PASCAL_STRING_LEN}",
                            name.len()
                        ),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn encode_payload(&self, form_type: AiffFormType) -> Result<Vec<u8>, AiffChunkError> {
        self.validate(form_type)?;
        let rate_bytes = encode_sample_rate_extended80(self.sample_rate_hz)?;
        let mut out = Vec::with_capacity(32);
        out.extend_from_slice(&self.num_channels.to_be_bytes());
        out.extend_from_slice(&self.num_sample_frames.to_be_bytes());
        out.extend_from_slice(&self.sample_size_bits.to_be_bytes());
        out.extend_from_slice(&rate_bytes);

        if form_type == AiffFormType::Aifc {
            if let (Some(compression), Some(name)) =
                (self.compression, self.compression_name.as_deref())
            {
                out.extend_from_slice(&compression.fourcc());
                let pstr = encode_pascal_string(name)?;
                out.extend_from_slice(&pstr);
            }
        }
        Ok(out)
    }

    pub fn decode_payload(payload: &[u8], form_type: AiffFormType) -> Result<Self, AiffChunkError> {
        if payload.len() < 18 {
            return Err(AiffChunkError::InvalidChunkSize {
                chunk_id: COMM_CHUNK_ID,
                reason: format!("COMM 块载荷至少需要 18 字节，实际为 {} 字节", payload.len()),
            });
        }
        let num_channels = u16::from_be_bytes([payload[0], payload[1]]);
        let num_sample_frames =
            u32::from_be_bytes([payload[2], payload[3], payload[4], payload[5]]);
        let sample_size_bits = u16::from_be_bytes([payload[6], payload[7]]);
        let mut rate_raw = [0u8; 10];
        rate_raw.copy_from_slice(&payload[8..18]);
        let sample_rate_hz = decode_sample_rate_extended80(rate_raw)?;

        let chunk = match form_type {
            AiffFormType::Aiff => {
                if payload.len() != 18 {
                    return Err(AiffChunkError::InvalidChunkSize {
                        chunk_id: COMM_CHUNK_ID,
                        reason: format!(
                            "标准 AIFF 的 COMM 块载荷必须为 18 字节，实际为 {} 字节",
                            payload.len()
                        ),
                    });
                }
                Self::new_aiff(
                    num_channels,
                    num_sample_frames,
                    sample_size_bits,
                    sample_rate_hz,
                )
            }
            AiffFormType::Aifc => {
                if payload.len() < 24 {
                    return Err(AiffChunkError::InvalidChunkSize {
                        chunk_id: COMM_CHUNK_ID,
                        reason: format!(
                            "AIFF-C 的 COMM 块载荷至少需要 24 字节，实际为 {} 字节",
                            payload.len()
                        ),
                    });
                }
                let fourcc = [payload[18], payload[19], payload[20], payload[21]];
                let compression = AifcCompression::from_fourcc(fourcc)?;
                let (name, consumed) = decode_pascal_string(&payload[22..])?;
                let expected_len = 22 + consumed;
                if payload.len() != expected_len {
                    return Err(AiffChunkError::InvalidChunkSize {
                        chunk_id: COMM_CHUNK_ID,
                        reason: format!(
                            "AIFF-C 的 COMM 块存在多余尾随字节：期望 {expected_len} 字节，实际为 {} 字节",
                            payload.len()
                        ),
                    });
                }
                Self::new_aifc(
                    num_channels,
                    num_sample_frames,
                    sample_size_bits,
                    sample_rate_hz,
                    compression,
                    Some(name),
                )
            }
        };

        chunk.validate(form_type)?;
        Ok(chunk)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SsndChunk {
    pub offset: u32,
    pub block_size: u32,
    pub sound_data: Vec<u8>,
}

impl SsndChunk {
    pub fn new(offset: u32, block_size: u32, sound_data: Vec<u8>) -> Self {
        Self {
            offset,
            block_size,
            sound_data,
        }
    }

    pub fn validate(&self) -> Result<(), AiffChunkError> {
        let offset_usize = self.offset as usize;
        if offset_usize > self.sound_data.len() {
            return Err(AiffChunkError::InvalidSsndChunk {
                reason: format!(
                    "SSND offset（{}）超出音频数据总长度（{} 字节）",
                    self.offset,
                    self.sound_data.len()
                ),
            });
        }
        if self.block_size > 0 && self.offset >= self.block_size {
            return Err(AiffChunkError::InvalidSsndChunk {
                reason: format!(
                    "当 block_size（{}）大于 0 时，offset（{}）必须小于 block_size",
                    self.block_size, self.offset
                ),
            });
        }
        if self.block_size == 0 && self.offset > 0 && self.sound_data.is_empty() {
            return Err(AiffChunkError::InvalidSsndChunk {
                reason: "SSND 音频数据为空时 offset 必须为 0".to_string(),
            });
        }
        Ok(())
    }

    pub fn validate_against_comm(&self, comm: &CommChunk) -> Result<(), AiffChunkError> {
        self.validate()?;
        let available = (self.sound_data.len() - self.offset as usize) as u64;
        let required = comm.expected_audio_data_bytes()?;
        if available < required {
            return Err(AiffChunkError::InvalidSsndChunk {
                reason: format!(
                    "SSND 有效音频字节数不足：COMM 需要至少 {required} 字节，扣除 offset 后仅剩 {available} 字节"
                ),
            });
        }
        Ok(())
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>, AiffChunkError> {
        self.validate()?;
        let total = 8usize.checked_add(self.sound_data.len()).ok_or_else(|| {
            AiffChunkError::NumericOverflow {
                context: "计算 SSND 载荷长度".to_string(),
            }
        })?;
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&self.offset.to_be_bytes());
        out.extend_from_slice(&self.block_size.to_be_bytes());
        out.extend_from_slice(&self.sound_data);
        Ok(out)
    }

    pub fn decode_payload(payload: &[u8]) -> Result<Self, AiffChunkError> {
        if payload.len() < 8 {
            return Err(AiffChunkError::InvalidChunkSize {
                chunk_id: SSND_CHUNK_ID,
                reason: format!("SSND 块载荷至少需要 8 字节，实际为 {} 字节", payload.len()),
            });
        }
        let offset = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
        let block_size = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
        let chunk = Self {
            offset,
            block_size,
            sound_data: payload[8..].to_vec(),
        };
        chunk.validate()?;
        Ok(chunk)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerEntry {
    pub id: i16,
    pub position: u32,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkChunk {
    pub markers: Vec<MarkerEntry>,
}

impl MarkChunk {
    pub fn new(markers: Vec<MarkerEntry>) -> Self {
        Self { markers }
    }

    pub fn validate(&self, max_sample_frames: Option<u32>) -> Result<(), AiffChunkError> {
        if self.markers.len() > usize::from(u16::MAX) {
            return Err(AiffChunkError::InvalidMarkChunk {
                reason: format!(
                    "MARK 标记数量 {} 超过 16 位无符号上限 {}",
                    self.markers.len(),
                    u16::MAX
                ),
            });
        }
        let mut seen_ids = BTreeSet::new();
        for marker in &self.markers {
            if marker.id <= 0 {
                return Err(AiffChunkError::InvalidMarkChunk {
                    reason: format!("MARK 标记 ID 必须为正整数，实际为 {}", marker.id),
                });
            }
            if !seen_ids.insert(marker.id) {
                return Err(AiffChunkError::InvalidMarkChunk {
                    reason: format!("MARK 块包含重复的标记 ID：{}", marker.id),
                });
            }
            if marker.name.len() > MAX_PASCAL_STRING_LEN {
                return Err(AiffChunkError::InvalidPascalString {
                    reason: format!(
                        "MARK 标记 {} 的名称长度为 {} 字节，超过上限 {MAX_PASCAL_STRING_LEN}",
                        marker.id,
                        marker.name.len()
                    ),
                });
            }
            if let Some(limit) = max_sample_frames {
                if marker.position > limit {
                    return Err(AiffChunkError::InvalidMarkChunk {
                        reason: format!(
                            "MARK 标记 {} 的帧位置 {} 超出 COMM 总帧数 {limit}",
                            marker.id, marker.position
                        ),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>, AiffChunkError> {
        self.validate(None)?;
        let mut out = Vec::new();
        let count = self.markers.len() as u16;
        out.extend_from_slice(&count.to_be_bytes());
        for marker in &self.markers {
            out.extend_from_slice(&marker.id.to_be_bytes());
            out.extend_from_slice(&marker.position.to_be_bytes());
            let pstr = encode_pascal_string(&marker.name)?;
            out.extend_from_slice(&pstr);
        }
        Ok(out)
    }

    pub fn decode_payload(payload: &[u8]) -> Result<Self, AiffChunkError> {
        if payload.len() < 2 {
            return Err(AiffChunkError::InvalidChunkSize {
                chunk_id: MARK_CHUNK_ID,
                reason: format!("MARK 块载荷至少需要 2 字节，实际为 {} 字节", payload.len()),
            });
        }
        let count = u16::from_be_bytes([payload[0], payload[1]]) as usize;
        let mut cursor = 2usize;
        let mut markers = Vec::with_capacity(count);
        for index in 0..count {
            if payload.len().saturating_sub(cursor) < 6 {
                return Err(AiffChunkError::InvalidMarkChunk {
                    reason: format!("MARK 块第 {index} 个标记头截断"),
                });
            }
            let id = i16::from_be_bytes([payload[cursor], payload[cursor + 1]]);
            let position = u32::from_be_bytes([
                payload[cursor + 2],
                payload[cursor + 3],
                payload[cursor + 4],
                payload[cursor + 5],
            ]);
            cursor += 6;
            let (name, consumed) = decode_pascal_string(&payload[cursor..])?;
            cursor += consumed;
            markers.push(MarkerEntry { id, position, name });
        }
        if cursor != payload.len() {
            return Err(AiffChunkError::InvalidChunkSize {
                chunk_id: MARK_CHUNK_ID,
                reason: format!(
                    "MARK 块存在多余尾随字节：解析结束位置为 {cursor}，总长度为 {}",
                    payload.len()
                ),
            });
        }
        let chunk = Self { markers };
        chunk.validate(None)?;
        Ok(chunk)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AiffContainer {
    pub form_type: AiffFormType,
    pub fver: Option<FverChunk>,
    pub comm: CommChunk,
    pub ssnd: Option<SsndChunk>,
    pub mark: Option<MarkChunk>,
    pub unknown_chunk_sizes: BTreeMap<[u8; 4], Vec<u32>>,
}

fn append_chunk(
    out: &mut Vec<u8>,
    chunk_id: [u8; 4],
    payload: &[u8],
) -> Result<(), AiffChunkError> {
    let size = u32::try_from(payload.len()).map_err(|_| AiffChunkError::NumericOverflow {
        context: format!("块 {} 长度超出 u32 上限", format_fourcc(chunk_id)),
    })?;
    out.extend_from_slice(&chunk_id);
    out.extend_from_slice(&size.to_be_bytes());
    out.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        out.push(0);
    }
    Ok(())
}

impl AiffContainer {
    pub fn validate(&self) -> Result<(), AiffChunkError> {
        match self.form_type {
            AiffFormType::Aiff => {
                if self.fver.is_some() {
                    return Err(AiffChunkError::UnexpectedChunkForForm {
                        chunk_id: FVER_CHUNK_ID,
                        form_type: self.form_type,
                    });
                }
            }
            AiffFormType::Aifc => {
                let fver = self.fver.ok_or(AiffChunkError::MissingRequiredChunk {
                    chunk_id: FVER_CHUNK_ID,
                })?;
                fver.validate()?;
            }
        }

        self.comm.validate(self.form_type)?;

        match &self.ssnd {
            Some(ssnd) => ssnd.validate_against_comm(&self.comm)?,
            None => {
                if self.comm.num_sample_frames > 0 {
                    return Err(AiffChunkError::MissingRequiredChunk {
                        chunk_id: SSND_CHUNK_ID,
                    });
                }
            }
        }

        if let Some(mark) = &self.mark {
            mark.validate(Some(self.comm.num_sample_frames))?;
        }

        Ok(())
    }

    pub fn marker_by_id(&self) -> BTreeMap<i16, &MarkerEntry> {
        let mut map = BTreeMap::new();
        if let Some(mark) = &self.mark {
            for entry in &mark.markers {
                map.insert(entry.id, entry);
            }
        }
        map
    }

    pub fn encode(&self) -> Result<Vec<u8>, AiffChunkError> {
        self.validate()?;

        let mut body = Vec::new();
        body.extend_from_slice(&self.form_type.fourcc());

        if let Some(fver) = self.fver {
            let payload = fver.encode_payload()?;
            append_chunk(&mut body, FVER_CHUNK_ID, &payload)?;
        }

        let comm_payload = self.comm.encode_payload(self.form_type)?;
        append_chunk(&mut body, COMM_CHUNK_ID, &comm_payload)?;

        if let Some(mark) = &self.mark {
            let payload = mark.encode_payload()?;
            append_chunk(&mut body, MARK_CHUNK_ID, &payload)?;
        }

        if let Some(ssnd) = &self.ssnd {
            let payload = ssnd.encode_payload()?;
            append_chunk(&mut body, SSND_CHUNK_ID, &payload)?;
        }

        let form_size = u32::try_from(body.len()).map_err(|_| AiffChunkError::NumericOverflow {
            context: "FORM 容器总长度超出 u32 上限".to_string(),
        })?;
        let mut out = Vec::with_capacity(8 + body.len());
        out.extend_from_slice(&FORM_CHUNK_ID);
        out.extend_from_slice(&form_size.to_be_bytes());
        out.extend_from_slice(&body);
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, AiffChunkError> {
        if bytes.len() < 12 {
            return Err(AiffChunkError::UnexpectedEof {
                context: "读取 FORM 容器头".to_string(),
                expected: 12,
                actual: bytes.len(),
            });
        }
        if bytes[0..4] != FORM_CHUNK_ID {
            return Err(AiffChunkError::InvalidFormHeader {
                reason: format!(
                    "魔数标识必须为 FORM，实际为 {}",
                    format_fourcc([bytes[0], bytes[1], bytes[2], bytes[3]])
                ),
            });
        }
        let form_size = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
        if form_size < 4 {
            return Err(AiffChunkError::InvalidFormHeader {
                reason: format!("FORM 长度至少为 4 字节，实际为 {form_size}"),
            });
        }
        let total_expected =
            8usize
                .checked_add(form_size)
                .ok_or_else(|| AiffChunkError::NumericOverflow {
                    context: "计算 FORM 容器总字节数".to_string(),
                })?;
        if bytes.len() < total_expected {
            return Err(AiffChunkError::UnexpectedEof {
                context: "读取 FORM 容器体".to_string(),
                expected: total_expected,
                actual: bytes.len(),
            });
        }
        if bytes.len() > total_expected {
            return Err(AiffChunkError::InvalidFormHeader {
                reason: format!(
                    "FORM 容器后存在多余字节：声明总长度 {total_expected}，实际输入 {} 字节",
                    bytes.len()
                ),
            });
        }

        let form_type = AiffFormType::from_fourcc([bytes[8], bytes[9], bytes[10], bytes[11]])?;
        let mut cursor = 12usize;
        let mut fver: Option<FverChunk> = None;
        let mut comm: Option<CommChunk> = None;
        let mut ssnd: Option<SsndChunk> = None;
        let mut mark: Option<MarkChunk> = None;
        let mut unknown_chunk_sizes: BTreeMap<[u8; 4], Vec<u32>> = BTreeMap::new();

        while cursor < total_expected {
            if total_expected - cursor < 8 {
                return Err(AiffChunkError::UnexpectedEof {
                    context: "读取子块头".to_string(),
                    expected: cursor + 8,
                    actual: total_expected,
                });
            }
            let chunk_id = [
                bytes[cursor],
                bytes[cursor + 1],
                bytes[cursor + 2],
                bytes[cursor + 3],
            ];
            let chunk_size_u32 = u32::from_be_bytes([
                bytes[cursor + 4],
                bytes[cursor + 5],
                bytes[cursor + 6],
                bytes[cursor + 7],
            ]);
            let chunk_size = chunk_size_u32 as usize;
            cursor += 8;

            let payload_end =
                cursor
                    .checked_add(chunk_size)
                    .ok_or_else(|| AiffChunkError::NumericOverflow {
                        context: format!("计算块 {} 载荷结束位置", format_fourcc(chunk_id)),
                    })?;
            if payload_end > total_expected {
                return Err(AiffChunkError::UnexpectedEof {
                    context: format!("读取块 {} 载荷", format_fourcc(chunk_id)),
                    expected: payload_end,
                    actual: total_expected,
                });
            }
            let payload = &bytes[cursor..payload_end];
            cursor = payload_end;

            if chunk_size % 2 == 1 {
                if cursor >= total_expected {
                    return Err(AiffChunkError::UnexpectedEof {
                        context: format!("读取块 {} 末尾偶字节填充", format_fourcc(chunk_id)),
                        expected: cursor + 1,
                        actual: total_expected,
                    });
                }
                let pad_byte = bytes[cursor];
                if pad_byte != 0 {
                    return Err(AiffChunkError::InvalidPaddingByte {
                        chunk_id,
                        actual: pad_byte,
                    });
                }
                cursor += 1;
            }

            match chunk_id {
                FVER_CHUNK_ID => {
                    if fver.is_some() {
                        return Err(AiffChunkError::DuplicateChunk { chunk_id });
                    }
                    fver = Some(FverChunk::decode_payload(payload)?);
                }
                COMM_CHUNK_ID => {
                    if comm.is_some() {
                        return Err(AiffChunkError::DuplicateChunk { chunk_id });
                    }
                    comm = Some(CommChunk::decode_payload(payload, form_type)?);
                }
                SSND_CHUNK_ID => {
                    if ssnd.is_some() {
                        return Err(AiffChunkError::DuplicateChunk { chunk_id });
                    }
                    ssnd = Some(SsndChunk::decode_payload(payload)?);
                }
                MARK_CHUNK_ID => {
                    if mark.is_some() {
                        return Err(AiffChunkError::DuplicateChunk { chunk_id });
                    }
                    mark = Some(MarkChunk::decode_payload(payload)?);
                }
                other => {
                    unknown_chunk_sizes
                        .entry(other)
                        .or_default()
                        .push(chunk_size_u32);
                }
            }
        }

        let comm = comm.ok_or(AiffChunkError::MissingRequiredChunk {
            chunk_id: COMM_CHUNK_ID,
        })?;
        let container = Self {
            form_type,
            fver,
            comm,
            ssnd,
            mark,
            unknown_chunk_sizes,
        };
        container.validate()?;
        Ok(container)
    }
}

#[cfg(test)]
mod tests;
