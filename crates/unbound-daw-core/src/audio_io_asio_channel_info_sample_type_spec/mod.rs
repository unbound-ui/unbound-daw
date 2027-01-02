use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_CHANNEL_NAME_LEN: usize = 31;
const INT16_SCALE: f64 = 32_768.0;
const INT16_MAX_I32: i32 = 32_767;
const INT16_MIN_I32: i32 = -32_768;
const INT18_SCALE: f64 = 131_072.0;
const INT18_MAX_I32: i32 = 131_071;
const INT18_MIN_I32: i32 = -131_072;
const INT20_SCALE: f64 = 524_288.0;
const INT20_MAX_I32: i32 = 524_287;
const INT20_MIN_I32: i32 = -524_288;
const INT24_SCALE: f64 = 8_388_608.0;
const INT24_MAX_I32: i32 = 8_388_607;
const INT24_MIN_I32: i32 = -8_388_608;
const INT32_SCALE: f64 = 2_147_483_648.0;
const INT32_MAX_F64: f64 = 2_147_483_647.0;
const INT32_MIN_F64: f64 = -2_147_483_648.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioEndianness {
    Little,
    Big,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioSampleEncoding {
    SignedInt,
    Float,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioChannelDirection {
    Input,
    Output,
}

impl AsioChannelDirection {
    pub fn from_is_input(is_input: bool) -> Self {
        if is_input { Self::Input } else { Self::Output }
    }

    pub fn is_input(self) -> bool {
        matches!(self, Self::Input)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioSampleType {
    Int16Msb,
    Int24Msb,
    Int32Msb,
    Float32Msb,
    Float64Msb,
    Int32Msb16,
    Int32Msb18,
    Int32Msb20,
    Int32Msb24,
    Int16Lsb,
    Int24Lsb,
    Int32Lsb,
    Float32Lsb,
    Float64Lsb,
    Int32Lsb16,
    Int32Lsb18,
    Int32Lsb20,
    Int32Lsb24,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AsioSampleFormatSpec {
    pub sample_type: AsioSampleType,
    pub raw_code: i32,
    pub encoding: AsioSampleEncoding,
    pub endianness: AsioEndianness,
    pub container_bytes: usize,
    pub valid_bits: u8,
    pub full_scale_divisor: f64,
    pub is_packed_24bit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsioSampleTypeError {
    UnknownRawCode(i32),
    InvalidChannelIndex(i32),
    InvalidChannelGroup(i32),
    EmptyChannelName,
    ChannelNameTooLong {
        length: usize,
        max_length: usize,
    },
    DuplicateChannel {
        direction: AsioChannelDirection,
        channel: i32,
    },
    BufferSizeMismatch {
        expected: usize,
        actual: usize,
    },
    FrameCountOverflow,
    MixedFormatInGroup {
        direction: AsioChannelDirection,
        channel_group: i32,
        expected: AsioSampleType,
        actual: AsioSampleType,
    },
}

impl fmt::Display for AsioSampleTypeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownRawCode(code) => {
                write!(f, "未知的 ASIO 采样格式编码：{code}")
            }
            Self::InvalidChannelIndex(channel) => {
                write!(f, "非法的 ASIO 通道编号：{channel}，必须大于或等于 0")
            }
            Self::InvalidChannelGroup(group) => {
                write!(f, "非法的 ASIO 通道组编号：{group}，必须大于或等于 0")
            }
            Self::EmptyChannelName => write!(f, "ASIO 通道名称不能为空"),
            Self::ChannelNameTooLong { length, max_length } => {
                write!(
                    f,
                    "ASIO 通道名称长度为 {length} 字节，超出上限 {max_length} 字节"
                )
            }
            Self::DuplicateChannel { direction, channel } => {
                write!(
                    f,
                    "发现重复的 ASIO {}通道编号：{channel}",
                    direction.label_zh()
                )
            }
            Self::BufferSizeMismatch { expected, actual } => {
                write!(f, "采样缓冲区字节数不匹配：期望 {expected}，实际 {actual}")
            }
            Self::FrameCountOverflow => write!(f, "采样帧数量与字节步长相乘发生溢出"),
            Self::MixedFormatInGroup {
                direction,
                channel_group,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "ASIO {}通道组 {channel_group} 内存在不一致的采样格式：基准为 {expected:?}，当前为 {actual:?}",
                    direction.label_zh()
                )
            }
        }
    }
}

impl std::error::Error for AsioSampleTypeError {}

impl AsioSampleType {
    pub fn from_raw_code(code: i32) -> Result<Self, AsioSampleTypeError> {
        match code {
            0 => Ok(Self::Int16Msb),
            1 => Ok(Self::Int24Msb),
            2 => Ok(Self::Int32Msb),
            3 => Ok(Self::Float32Msb),
            4 => Ok(Self::Float64Msb),
            9 => Ok(Self::Int32Msb16),
            10 => Ok(Self::Int32Msb18),
            11 => Ok(Self::Int32Msb20),
            12 => Ok(Self::Int32Msb24),
            16 => Ok(Self::Int16Lsb),
            17 => Ok(Self::Int24Lsb),
            18 => Ok(Self::Int32Lsb),
            19 => Ok(Self::Float32Lsb),
            20 => Ok(Self::Float64Lsb),
            25 => Ok(Self::Int32Lsb16),
            26 => Ok(Self::Int32Lsb18),
            27 => Ok(Self::Int32Lsb20),
            28 => Ok(Self::Int32Lsb24),
            _ => Err(AsioSampleTypeError::UnknownRawCode(code)),
        }
    }

    pub fn raw_code(self) -> i32 {
        match self {
            Self::Int16Msb => 0,
            Self::Int24Msb => 1,
            Self::Int32Msb => 2,
            Self::Float32Msb => 3,
            Self::Float64Msb => 4,
            Self::Int32Msb16 => 9,
            Self::Int32Msb18 => 10,
            Self::Int32Msb20 => 11,
            Self::Int32Msb24 => 12,
            Self::Int16Lsb => 16,
            Self::Int24Lsb => 17,
            Self::Int32Lsb => 18,
            Self::Float32Lsb => 19,
            Self::Float64Lsb => 20,
            Self::Int32Lsb16 => 25,
            Self::Int32Lsb18 => 26,
            Self::Int32Lsb20 => 27,
            Self::Int32Lsb24 => 28,
        }
    }

    pub fn all_supported() -> Vec<Self> {
        vec![
            Self::Int16Msb,
            Self::Int24Msb,
            Self::Int32Msb,
            Self::Float32Msb,
            Self::Float64Msb,
            Self::Int32Msb16,
            Self::Int32Msb18,
            Self::Int32Msb20,
            Self::Int32Msb24,
            Self::Int16Lsb,
            Self::Int24Lsb,
            Self::Int32Lsb,
            Self::Float32Lsb,
            Self::Float64Lsb,
            Self::Int32Lsb16,
            Self::Int32Lsb18,
            Self::Int32Lsb20,
            Self::Int32Lsb24,
        ]
    }

    pub fn spec(self) -> AsioSampleFormatSpec {
        let (
            encoding,
            endianness,
            container_bytes,
            valid_bits,
            full_scale_divisor,
            is_packed_24bit,
        ) = match self {
            Self::Int16Msb => (
                AsioSampleEncoding::SignedInt,
                AsioEndianness::Big,
                2,
                16,
                INT16_SCALE,
                false,
            ),
            Self::Int24Msb => (
                AsioSampleEncoding::SignedInt,
                AsioEndianness::Big,
                3,
                24,
                INT24_SCALE,
                true,
            ),
            Self::Int32Msb => (
                AsioSampleEncoding::SignedInt,
                AsioEndianness::Big,
                4,
                32,
                INT32_SCALE,
                false,
            ),
            Self::Float32Msb => (
                AsioSampleEncoding::Float,
                AsioEndianness::Big,
                4,
                32,
                1.0,
                false,
            ),
            Self::Float64Msb => (
                AsioSampleEncoding::Float,
                AsioEndianness::Big,
                8,
                64,
                1.0,
                false,
            ),
            Self::Int32Msb16 => (
                AsioSampleEncoding::SignedInt,
                AsioEndianness::Big,
                4,
                16,
                INT16_SCALE,
                false,
            ),
            Self::Int32Msb18 => (
                AsioSampleEncoding::SignedInt,
                AsioEndianness::Big,
                4,
                18,
                INT18_SCALE,
                false,
            ),
            Self::Int32Msb20 => (
                AsioSampleEncoding::SignedInt,
                AsioEndianness::Big,
                4,
                20,
                INT20_SCALE,
                false,
            ),
            Self::Int32Msb24 => (
                AsioSampleEncoding::SignedInt,
                AsioEndianness::Big,
                4,
                24,
                INT24_SCALE,
                false,
            ),
            Self::Int16Lsb => (
                AsioSampleEncoding::SignedInt,
                AsioEndianness::Little,
                2,
                16,
                INT16_SCALE,
                false,
            ),
            Self::Int24Lsb => (
                AsioSampleEncoding::SignedInt,
                AsioEndianness::Little,
                3,
                24,
                INT24_SCALE,
                true,
            ),
            Self::Int32Lsb => (
                AsioSampleEncoding::SignedInt,
                AsioEndianness::Little,
                4,
                32,
                INT32_SCALE,
                false,
            ),
            Self::Float32Lsb => (
                AsioSampleEncoding::Float,
                AsioEndianness::Little,
                4,
                32,
                1.0,
                false,
            ),
            Self::Float64Lsb => (
                AsioSampleEncoding::Float,
                AsioEndianness::Little,
                8,
                64,
                1.0,
                false,
            ),
            Self::Int32Lsb16 => (
                AsioSampleEncoding::SignedInt,
                AsioEndianness::Little,
                4,
                16,
                INT16_SCALE,
                false,
            ),
            Self::Int32Lsb18 => (
                AsioSampleEncoding::SignedInt,
                AsioEndianness::Little,
                4,
                18,
                INT18_SCALE,
                false,
            ),
            Self::Int32Lsb20 => (
                AsioSampleEncoding::SignedInt,
                AsioEndianness::Little,
                4,
                20,
                INT20_SCALE,
                false,
            ),
            Self::Int32Lsb24 => (
                AsioSampleEncoding::SignedInt,
                AsioEndianness::Little,
                4,
                24,
                INT24_SCALE,
                false,
            ),
        };
        AsioSampleFormatSpec {
            sample_type: self,
            raw_code: self.raw_code(),
            encoding,
            endianness,
            container_bytes,
            valid_bits,
            full_scale_divisor,
            is_packed_24bit,
        }
    }

    pub fn byte_width(self) -> usize {
        self.spec().container_bytes
    }

    pub fn endianness(self) -> AsioEndianness {
        self.spec().endianness
    }

    pub fn swapped_endian(self) -> Self {
        match self {
            Self::Int16Msb => Self::Int16Lsb,
            Self::Int24Msb => Self::Int24Lsb,
            Self::Int32Msb => Self::Int32Lsb,
            Self::Float32Msb => Self::Float32Lsb,
            Self::Float64Msb => Self::Float64Lsb,
            Self::Int32Msb16 => Self::Int32Lsb16,
            Self::Int32Msb18 => Self::Int32Lsb18,
            Self::Int32Msb20 => Self::Int32Lsb20,
            Self::Int32Msb24 => Self::Int32Lsb24,
            Self::Int16Lsb => Self::Int16Msb,
            Self::Int24Lsb => Self::Int24Msb,
            Self::Int32Lsb => Self::Int32Msb,
            Self::Float32Lsb => Self::Float32Msb,
            Self::Float64Lsb => Self::Float64Msb,
            Self::Int32Lsb16 => Self::Int32Msb16,
            Self::Int32Lsb18 => Self::Int32Msb18,
            Self::Int32Lsb20 => Self::Int32Msb20,
            Self::Int32Lsb24 => Self::Int32Msb24,
        }
    }
}

fn sanitize_unit_f64(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn sign_extend_lsb(raw: i32, valid_bits: u8) -> i32 {
    let shift = 32 - u32::from(valid_bits);
    (raw << shift) >> shift
}

fn read_i16(bytes: &[u8], endianness: AsioEndianness) -> Result<i16, AsioSampleTypeError> {
    let arr: [u8; 2] = bytes
        .try_into()
        .map_err(|_| AsioSampleTypeError::BufferSizeMismatch {
            expected: 2,
            actual: bytes.len(),
        })?;
    Ok(match endianness {
        AsioEndianness::Little => i16::from_le_bytes(arr),
        AsioEndianness::Big => i16::from_be_bytes(arr),
    })
}

fn write_i16(
    value: i16,
    endianness: AsioEndianness,
    out: &mut [u8],
) -> Result<(), AsioSampleTypeError> {
    if out.len() != 2 {
        return Err(AsioSampleTypeError::BufferSizeMismatch {
            expected: 2,
            actual: out.len(),
        });
    }
    let bytes = match endianness {
        AsioEndianness::Little => value.to_le_bytes(),
        AsioEndianness::Big => value.to_be_bytes(),
    };
    out.copy_from_slice(&bytes);
    Ok(())
}

fn read_i24(bytes: &[u8], endianness: AsioEndianness) -> Result<i32, AsioSampleTypeError> {
    if bytes.len() != 3 {
        return Err(AsioSampleTypeError::BufferSizeMismatch {
            expected: 3,
            actual: bytes.len(),
        });
    }
    let raw = match endianness {
        AsioEndianness::Little => {
            i32::from(bytes[0]) | (i32::from(bytes[1]) << 8) | (i32::from(bytes[2]) << 16)
        }
        AsioEndianness::Big => {
            (i32::from(bytes[0]) << 16) | (i32::from(bytes[1]) << 8) | i32::from(bytes[2])
        }
    };
    Ok(sign_extend_lsb(raw, 24))
}

fn write_i24(
    value: i32,
    endianness: AsioEndianness,
    out: &mut [u8],
) -> Result<(), AsioSampleTypeError> {
    if out.len() != 3 {
        return Err(AsioSampleTypeError::BufferSizeMismatch {
            expected: 3,
            actual: out.len(),
        });
    }
    let clamped = value.clamp(INT24_MIN_I32, INT24_MAX_I32);
    let b0 = (clamped & 0xFF) as u8;
    let b1 = ((clamped >> 8) & 0xFF) as u8;
    let b2 = ((clamped >> 16) & 0xFF) as u8;
    match endianness {
        AsioEndianness::Little => {
            out[0] = b0;
            out[1] = b1;
            out[2] = b2;
        }
        AsioEndianness::Big => {
            out[0] = b2;
            out[1] = b1;
            out[2] = b0;
        }
    }
    Ok(())
}

fn read_i32(bytes: &[u8], endianness: AsioEndianness) -> Result<i32, AsioSampleTypeError> {
    let arr: [u8; 4] = bytes
        .try_into()
        .map_err(|_| AsioSampleTypeError::BufferSizeMismatch {
            expected: 4,
            actual: bytes.len(),
        })?;
    Ok(match endianness {
        AsioEndianness::Little => i32::from_le_bytes(arr),
        AsioEndianness::Big => i32::from_be_bytes(arr),
    })
}

fn write_i32(
    value: i32,
    endianness: AsioEndianness,
    out: &mut [u8],
) -> Result<(), AsioSampleTypeError> {
    if out.len() != 4 {
        return Err(AsioSampleTypeError::BufferSizeMismatch {
            expected: 4,
            actual: out.len(),
        });
    }
    let bytes = match endianness {
        AsioEndianness::Little => value.to_le_bytes(),
        AsioEndianness::Big => value.to_be_bytes(),
    };
    out.copy_from_slice(&bytes);
    Ok(())
}

fn read_f32(bytes: &[u8], endianness: AsioEndianness) -> Result<f32, AsioSampleTypeError> {
    let arr: [u8; 4] = bytes
        .try_into()
        .map_err(|_| AsioSampleTypeError::BufferSizeMismatch {
            expected: 4,
            actual: bytes.len(),
        })?;
    Ok(match endianness {
        AsioEndianness::Little => f32::from_le_bytes(arr),
        AsioEndianness::Big => f32::from_be_bytes(arr),
    })
}

fn write_f32(
    value: f32,
    endianness: AsioEndianness,
    out: &mut [u8],
) -> Result<(), AsioSampleTypeError> {
    if out.len() != 4 {
        return Err(AsioSampleTypeError::BufferSizeMismatch {
            expected: 4,
            actual: out.len(),
        });
    }
    let bytes = match endianness {
        AsioEndianness::Little => value.to_le_bytes(),
        AsioEndianness::Big => value.to_be_bytes(),
    };
    out.copy_from_slice(&bytes);
    Ok(())
}

fn read_f64(bytes: &[u8], endianness: AsioEndianness) -> Result<f64, AsioSampleTypeError> {
    let arr: [u8; 8] = bytes
        .try_into()
        .map_err(|_| AsioSampleTypeError::BufferSizeMismatch {
            expected: 8,
            actual: bytes.len(),
        })?;
    Ok(match endianness {
        AsioEndianness::Little => f64::from_le_bytes(arr),
        AsioEndianness::Big => f64::from_be_bytes(arr),
    })
}

fn write_f64(
    value: f64,
    endianness: AsioEndianness,
    out: &mut [u8],
) -> Result<(), AsioSampleTypeError> {
    if out.len() != 8 {
        return Err(AsioSampleTypeError::BufferSizeMismatch {
            expected: 8,
            actual: out.len(),
        });
    }
    let bytes = match endianness {
        AsioEndianness::Little => value.to_le_bytes(),
        AsioEndianness::Big => value.to_be_bytes(),
    };
    out.copy_from_slice(&bytes);
    Ok(())
}

pub fn calculate_buffer_bytes(
    sample_type: AsioSampleType,
    frame_count: usize,
) -> Result<usize, AsioSampleTypeError> {
    frame_count
        .checked_mul(sample_type.byte_width())
        .ok_or(AsioSampleTypeError::FrameCountOverflow)
}

pub fn decode_sample_to_f64(
    sample_type: AsioSampleType,
    bytes: &[u8],
) -> Result<f64, AsioSampleTypeError> {
    let spec = sample_type.spec();
    if bytes.len() != spec.container_bytes {
        return Err(AsioSampleTypeError::BufferSizeMismatch {
            expected: spec.container_bytes,
            actual: bytes.len(),
        });
    }
    let decoded = match sample_type {
        AsioSampleType::Int16Msb | AsioSampleType::Int16Lsb => {
            f64::from(read_i16(bytes, spec.endianness)?) / INT16_SCALE
        }
        AsioSampleType::Int24Msb | AsioSampleType::Int24Lsb => {
            f64::from(read_i24(bytes, spec.endianness)?) / INT24_SCALE
        }
        AsioSampleType::Int32Msb | AsioSampleType::Int32Lsb => {
            f64::from(read_i32(bytes, spec.endianness)?) / INT32_SCALE
        }
        AsioSampleType::Float32Msb | AsioSampleType::Float32Lsb => {
            f64::from(read_f32(bytes, spec.endianness)?)
        }
        AsioSampleType::Float64Msb | AsioSampleType::Float64Lsb => {
            read_f64(bytes, spec.endianness)?
        }
        AsioSampleType::Int32Msb16 | AsioSampleType::Int32Lsb16 => {
            f64::from(sign_extend_lsb(read_i32(bytes, spec.endianness)?, 16)) / INT16_SCALE
        }
        AsioSampleType::Int32Msb18 | AsioSampleType::Int32Lsb18 => {
            f64::from(sign_extend_lsb(read_i32(bytes, spec.endianness)?, 18)) / INT18_SCALE
        }
        AsioSampleType::Int32Msb20 | AsioSampleType::Int32Lsb20 => {
            f64::from(sign_extend_lsb(read_i32(bytes, spec.endianness)?, 20)) / INT20_SCALE
        }
        AsioSampleType::Int32Msb24 | AsioSampleType::Int32Lsb24 => {
            f64::from(sign_extend_lsb(read_i32(bytes, spec.endianness)?, 24)) / INT24_SCALE
        }
    };
    Ok(decoded)
}

pub fn encode_f64_to_sample(
    sample_type: AsioSampleType,
    value: f64,
    out: &mut [u8],
) -> Result<(), AsioSampleTypeError> {
    let spec = sample_type.spec();
    if out.len() != spec.container_bytes {
        return Err(AsioSampleTypeError::BufferSizeMismatch {
            expected: spec.container_bytes,
            actual: out.len(),
        });
    }
    let unit = sanitize_unit_f64(value);
    match sample_type {
        AsioSampleType::Int16Msb | AsioSampleType::Int16Lsb => {
            let scaled = (unit * INT16_SCALE)
                .round()
                .clamp(f64::from(INT16_MIN_I32), f64::from(INT16_MAX_I32));
            write_i16(scaled as i16, spec.endianness, out)
        }
        AsioSampleType::Int24Msb | AsioSampleType::Int24Lsb => {
            let scaled = (unit * INT24_SCALE)
                .round()
                .clamp(f64::from(INT24_MIN_I32), f64::from(INT24_MAX_I32));
            write_i24(scaled as i32, spec.endianness, out)
        }
        AsioSampleType::Int32Msb | AsioSampleType::Int32Lsb => {
            let scaled = (unit * INT32_SCALE)
                .round()
                .clamp(INT32_MIN_F64, INT32_MAX_F64);
            write_i32(scaled as i32, spec.endianness, out)
        }
        AsioSampleType::Float32Msb | AsioSampleType::Float32Lsb => {
            let sanitized = if value.is_finite() { value as f32 } else { 0.0 };
            write_f32(sanitized, spec.endianness, out)
        }
        AsioSampleType::Float64Msb | AsioSampleType::Float64Lsb => {
            let sanitized = if value.is_finite() { value } else { 0.0 };
            write_f64(sanitized, spec.endianness, out)
        }
        AsioSampleType::Int32Msb16 | AsioSampleType::Int32Lsb16 => {
            let scaled = (unit * INT16_SCALE)
                .round()
                .clamp(f64::from(INT16_MIN_I32), f64::from(INT16_MAX_I32));
            write_i32(scaled as i32, spec.endianness, out)
        }
        AsioSampleType::Int32Msb18 | AsioSampleType::Int32Lsb18 => {
            let scaled = (unit * INT18_SCALE)
                .round()
                .clamp(f64::from(INT18_MIN_I32), f64::from(INT18_MAX_I32));
            write_i32(scaled as i32, spec.endianness, out)
        }
        AsioSampleType::Int32Msb20 | AsioSampleType::Int32Lsb20 => {
            let scaled = (unit * INT20_SCALE)
                .round()
                .clamp(f64::from(INT20_MIN_I32), f64::from(INT20_MAX_I32));
            write_i32(scaled as i32, spec.endianness, out)
        }
        AsioSampleType::Int32Msb24 | AsioSampleType::Int32Lsb24 => {
            let scaled = (unit * INT24_SCALE)
                .round()
                .clamp(f64::from(INT24_MIN_I32), f64::from(INT24_MAX_I32));
            write_i32(scaled as i32, spec.endianness, out)
        }
    }
}

pub fn decode_sample_to_f32(
    sample_type: AsioSampleType,
    bytes: &[u8],
) -> Result<f32, AsioSampleTypeError> {
    Ok(decode_sample_to_f64(sample_type, bytes)? as f32)
}

pub fn encode_f32_to_sample(
    sample_type: AsioSampleType,
    value: f32,
    out: &mut [u8],
) -> Result<(), AsioSampleTypeError> {
    encode_f64_to_sample(sample_type, f64::from(value), out)
}

pub fn decode_buffer_to_f64(
    sample_type: AsioSampleType,
    src: &[u8],
    dst_frames: &mut [f64],
) -> Result<(), AsioSampleTypeError> {
    let expected = calculate_buffer_bytes(sample_type, dst_frames.len())?;
    if src.len() != expected {
        return Err(AsioSampleTypeError::BufferSizeMismatch {
            expected,
            actual: src.len(),
        });
    }
    let width = sample_type.byte_width();
    for (frame_idx, slot) in dst_frames.iter_mut().enumerate() {
        let start = frame_idx * width;
        *slot = decode_sample_to_f64(sample_type, &src[start..start + width])?;
    }
    Ok(())
}

pub fn encode_f64_to_buffer(
    sample_type: AsioSampleType,
    src_frames: &[f64],
    dst: &mut [u8],
) -> Result<(), AsioSampleTypeError> {
    let expected = calculate_buffer_bytes(sample_type, src_frames.len())?;
    if dst.len() != expected {
        return Err(AsioSampleTypeError::BufferSizeMismatch {
            expected,
            actual: dst.len(),
        });
    }
    let width = sample_type.byte_width();
    for (frame_idx, sample) in src_frames.iter().enumerate() {
        let start = frame_idx * width;
        encode_f64_to_sample(sample_type, *sample, &mut dst[start..start + width])?;
    }
    Ok(())
}

pub fn convert_sample_buffer(
    from_type: AsioSampleType,
    to_type: AsioSampleType,
    src: &[u8],
    dst: &mut [u8],
) -> Result<(), AsioSampleTypeError> {
    let from_width = from_type.byte_width();
    if src.len() % from_width != 0 {
        let expected = ((src.len() / from_width) + 1) * from_width;
        return Err(AsioSampleTypeError::BufferSizeMismatch {
            expected,
            actual: src.len(),
        });
    }
    let frame_count = src.len() / from_width;
    let expected_dst = calculate_buffer_bytes(to_type, frame_count)?;
    if dst.len() != expected_dst {
        return Err(AsioSampleTypeError::BufferSizeMismatch {
            expected: expected_dst,
            actual: dst.len(),
        });
    }
    let to_width = to_type.byte_width();
    for frame_idx in 0..frame_count {
        let src_start = frame_idx * from_width;
        let dst_start = frame_idx * to_width;
        let sample = decode_sample_to_f64(from_type, &src[src_start..src_start + from_width])?;
        encode_f64_to_sample(to_type, sample, &mut dst[dst_start..dst_start + to_width])?;
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioChannelInfo {
    pub channel: i32,
    pub direction: AsioChannelDirection,
    pub is_active: bool,
    pub channel_group: i32,
    pub sample_type: AsioSampleType,
    pub name: String,
}

impl AsioChannelInfo {
    pub fn new(
        channel: i32,
        is_input: bool,
        is_active: bool,
        channel_group: i32,
        sample_type: AsioSampleType,
        name: impl Into<String>,
    ) -> Result<Self, AsioSampleTypeError> {
        let info = Self {
            channel,
            direction: AsioChannelDirection::from_is_input(is_input),
            is_active,
            channel_group,
            sample_type,
            name: name.into(),
        };
        info.validate()?;
        Ok(info)
    }

    pub fn validate(&self) -> Result<(), AsioSampleTypeError> {
        if self.channel < 0 {
            return Err(AsioSampleTypeError::InvalidChannelIndex(self.channel));
        }
        if self.channel_group < 0 {
            return Err(AsioSampleTypeError::InvalidChannelGroup(self.channel_group));
        }
        let trimmed = self.name.trim();
        if trimmed.is_empty() {
            return Err(AsioSampleTypeError::EmptyChannelName);
        }
        if self.name.len() > MAX_CHANNEL_NAME_LEN {
            return Err(AsioSampleTypeError::ChannelNameTooLong {
                length: self.name.len(),
                max_length: MAX_CHANNEL_NAME_LEN,
            });
        }
        Ok(())
    }

    pub fn key(&self) -> (AsioChannelDirection, i32) {
        (self.direction, self.channel)
    }

    pub fn group_key(&self) -> (AsioChannelDirection, i32) {
        (self.direction, self.channel_group)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioChannelGroupSummary {
    pub direction: AsioChannelDirection,
    pub channel_group: i32,
    pub channels: Vec<i32>,
    pub active_channels: Vec<i32>,
    pub sample_types: BTreeSet<AsioSampleType>,
}

impl AsioChannelGroupSummary {
    pub fn is_uniform_format(&self) -> bool {
        self.sample_types.len() == 1
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn active_count(&self) -> usize {
        self.active_channels.len()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsioChannelRegistry {
    channels: BTreeMap<(AsioChannelDirection, i32), AsioChannelInfo>,
    groups: BTreeMap<(AsioChannelDirection, i32), BTreeSet<i32>>,
}

impl AsioChannelRegistry {
    pub fn from_channels(items: Vec<AsioChannelInfo>) -> Result<Self, AsioSampleTypeError> {
        let mut registry = Self::default();
        for item in items {
            registry.register(item)?;
        }
        Ok(registry)
    }

    pub fn register(&mut self, info: AsioChannelInfo) -> Result<(), AsioSampleTypeError> {
        info.validate()?;
        let key = info.key();
        if self.channels.contains_key(&key) {
            return Err(AsioSampleTypeError::DuplicateChannel {
                direction: info.direction,
                channel: info.channel,
            });
        }
        let group_key = info.group_key();
        self.groups
            .entry(group_key)
            .or_default()
            .insert(info.channel);
        self.channels.insert(key, info);
        Ok(())
    }

    pub fn get(&self, direction: AsioChannelDirection, channel: i32) -> Option<&AsioChannelInfo> {
        self.channels.get(&(direction, channel))
    }

    pub fn group_ids(&self, direction: AsioChannelDirection) -> BTreeSet<i32> {
        self.groups
            .keys()
            .filter_map(|(dir, group)| {
                if *dir == direction {
                    Some(*group)
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn channels_in_group(
        &self,
        direction: AsioChannelDirection,
        channel_group: i32,
    ) -> Vec<&AsioChannelInfo> {
        let Some(indices) = self.groups.get(&(direction, channel_group)) else {
            return Vec::new();
        };
        indices
            .iter()
            .filter_map(|idx| self.channels.get(&(direction, *idx)))
            .collect()
    }

    pub fn group_summary(
        &self,
        direction: AsioChannelDirection,
        channel_group: i32,
    ) -> Option<AsioChannelGroupSummary> {
        let indices = self.groups.get(&(direction, channel_group))?;
        let mut channels = Vec::with_capacity(indices.len());
        let mut active_channels = Vec::new();
        let mut sample_types = BTreeSet::new();
        for idx in indices {
            if let Some(info) = self.channels.get(&(direction, *idx)) {
                channels.push(info.channel);
                if info.is_active {
                    active_channels.push(info.channel);
                }
                sample_types.insert(info.sample_type);
            }
        }
        Some(AsioChannelGroupSummary {
            direction,
            channel_group,
            channels,
            active_channels,
            sample_types,
        })
    }

    pub fn list_groups(&self, direction: AsioChannelDirection) -> Vec<AsioChannelGroupSummary> {
        self.group_ids(direction)
            .into_iter()
            .filter_map(|group_id| self.group_summary(direction, group_id))
            .collect()
    }

    pub fn active_channels(&self, direction: AsioChannelDirection) -> Vec<&AsioChannelInfo> {
        self.channels
            .values()
            .filter(|info| info.direction == direction && info.is_active)
            .collect()
    }

    pub fn enforce_uniform_group_format(&self) -> Result<(), AsioSampleTypeError> {
        for ((direction, channel_group), indices) in &self.groups {
            let mut expected: Option<AsioSampleType> = None;
            for idx in indices {
                if let Some(info) = self.channels.get(&(*direction, *idx)) {
                    match expected {
                        None => expected = Some(info.sample_type),
                        Some(base) if base != info.sample_type => {
                            return Err(AsioSampleTypeError::MixedFormatInGroup {
                                direction: *direction,
                                channel_group: *channel_group,
                                expected: base,
                                actual: info.sample_type,
                            });
                        }
                        Some(_) => {}
                    }
                }
            }
        }
        Ok(())
    }

    pub fn total_channel_count(&self) -> usize {
        self.channels.len()
    }
}

#[cfg(test)]
mod tests;
