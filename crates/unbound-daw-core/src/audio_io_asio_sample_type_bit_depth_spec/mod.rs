use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioByteOrder {
    Lsb,
    Msb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioSampleEncoding {
    SignedInt,
    IeeeFloat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioBitAlignment {
    TightPacked,
    LsbAligned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AsioSampleTypeSpec {
    pub sample_type: AsioSampleType,
    pub asio_code: u32,
    pub encoding: AsioSampleEncoding,
    pub byte_order: AsioByteOrder,
    pub container_bits: u16,
    pub valid_bits: u16,
    pub byte_stride: usize,
    pub padding_bits: u16,
    pub alignment: AsioBitAlignment,
    pub canonical_name: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AsioChannelFormatSpec {
    pub channel_index: usize,
    pub sample_type: AsioSampleType,
    pub byte_order: AsioByteOrder,
    pub container_bits: u16,
    pub valid_bits: u16,
    pub alignment: AsioBitAlignment,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsioStreamAlignmentReport {
    pub total_channels: usize,
    pub frame_stride_bytes: usize,
    pub required_buffer_bytes: usize,
    pub byte_order_counts: BTreeMap<AsioByteOrder, usize>,
    pub valid_bit_depths: BTreeSet<u16>,
    pub sample_type_counts: BTreeMap<AsioSampleType, usize>,
    pub all_channels_uniform: bool,
    pub is_valid: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AsioFormatValidationError {
    UnknownAsioCode {
        code: u32,
    },
    ByteOrderMismatch {
        sample_type: AsioSampleType,
        expected: AsioByteOrder,
        actual: AsioByteOrder,
    },
    ContainerWidthMismatch {
        sample_type: AsioSampleType,
        expected_bits: u16,
        actual_bits: u16,
    },
    ValidBitDepthInvalid {
        sample_type: AsioSampleType,
        valid_bits: u16,
        container_bits: u16,
    },
    AlignmentMismatch {
        sample_type: AsioSampleType,
        expected: AsioBitAlignment,
        actual: AsioBitAlignment,
    },
    BufferNotAligned {
        required_stride: usize,
        actual_len: usize,
    },
    BufferTooShort {
        expected_bytes: usize,
        actual_bytes: usize,
    },
    InvalidChannelCount {
        channels: usize,
    },
    InvalidFrameCount {
        frames: usize,
    },
    FrameSizeOverflow,
    PaddingBitsNonZero {
        valid_bits: u16,
        sample_index: usize,
        raw_word: u32,
    },
    NonFiniteFloatSample {
        sample_index: usize,
    },
    ChannelFormatMismatch {
        channel_index: usize,
        expected: AsioSampleType,
        actual: AsioSampleType,
    },
    DuplicateChannelIndex {
        channel_index: usize,
    },
    EmptyChannelSpec,
    UnsupportedPaddingCheck {
        sample_type: AsioSampleType,
    },
    UnsupportedFloatCheck {
        sample_type: AsioSampleType,
    },
    InvalidSampleSliceLength {
        sample_type: AsioSampleType,
        expected_bytes: usize,
        actual_bytes: usize,
    },
    NonFiniteInputValue,
}

impl fmt::Display for AsioFormatValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownAsioCode { code } => write!(f, "未知的 ASIO 采样格式编码：{code}"),
            Self::ByteOrderMismatch {
                sample_type,
                expected,
                actual,
            } => write!(
                f,
                "采样格式 {sample_type:?} 字节序不匹配：期望 {expected:?}，实际 {actual:?}"
            ),
            Self::ContainerWidthMismatch {
                sample_type,
                expected_bits,
                actual_bits,
            } => write!(
                f,
                "采样格式 {sample_type:?} 容器位宽不匹配：期望 {expected_bits} 位，实际 {actual_bits} 位"
            ),
            Self::ValidBitDepthInvalid {
                sample_type,
                valid_bits,
                container_bits,
            } => write!(
                f,
                "采样格式 {sample_type:?} 有效位深非法：有效位深 {valid_bits}，容器位宽 {container_bits}"
            ),
            Self::AlignmentMismatch {
                sample_type,
                expected,
                actual,
            } => write!(
                f,
                "采样格式 {sample_type:?} 对齐方式不匹配：期望 {expected:?}，实际 {actual:?}"
            ),
            Self::BufferNotAligned {
                required_stride,
                actual_len,
            } => write!(
                f,
                "缓冲区长度未按样本步长对齐：要求步长 {required_stride} 字节，实际长度 {actual_len} 字节"
            ),
            Self::BufferTooShort {
                expected_bytes,
                actual_bytes,
            } => write!(
                f,
                "缓冲区长度不足：至少需要 {expected_bytes} 字节，实际仅 {actual_bytes} 字节"
            ),
            Self::InvalidChannelCount { channels } => write!(f, "通道数量无效：{channels}"),
            Self::InvalidFrameCount { frames } => write!(f, "帧数量无效：{frames}"),
            Self::FrameSizeOverflow => write!(f, "帧字节数计算发生溢出"),
            Self::PaddingBitsNonZero {
                valid_bits,
                sample_index,
                raw_word,
            } => write!(
                f,
                "第 {sample_index} 个样本的填充位非零（有效位深 {valid_bits} 位，原始值 {raw_word:#010x}）"
            ),
            Self::NonFiniteFloatSample { sample_index } => {
                write!(f, "第 {sample_index} 个浮点样本为非有限值（NaN 或无穷大）")
            }
            Self::ChannelFormatMismatch {
                channel_index,
                expected,
                actual,
            } => write!(
                f,
                "通道 {channel_index} 采样格式不一致：期望 {expected:?}，实际 {actual:?}"
            ),
            Self::DuplicateChannelIndex { channel_index } => {
                write!(f, "存在重复的通道索引：{channel_index}")
            }
            Self::EmptyChannelSpec => write!(f, "通道格式规范列表不能为空"),
            Self::UnsupportedPaddingCheck { sample_type } => {
                write!(f, "采样格式 {sample_type:?} 不支持 32 位填充位校验")
            }
            Self::UnsupportedFloatCheck { sample_type } => {
                write!(f, "采样格式 {sample_type:?} 不是 IEEE 浮点格式")
            }
            Self::InvalidSampleSliceLength {
                sample_type,
                expected_bytes,
                actual_bytes,
            } => write!(
                f,
                "采样格式 {sample_type:?} 样本切片长度错误：期望 {expected_bytes} 字节，实际 {actual_bytes} 字节"
            ),
            Self::NonFiniteInputValue => write!(f, "输入采样值为非有限浮点数（NaN 或无穷大）"),
        }
    }
}

impl std::error::Error for AsioFormatValidationError {}

pub fn all_asio_sample_types() -> [AsioSampleType; 18] {
    [
        AsioSampleType::Int16Msb,
        AsioSampleType::Int24Msb,
        AsioSampleType::Int32Msb,
        AsioSampleType::Float32Msb,
        AsioSampleType::Float64Msb,
        AsioSampleType::Int32Msb16,
        AsioSampleType::Int32Msb18,
        AsioSampleType::Int32Msb20,
        AsioSampleType::Int32Msb24,
        AsioSampleType::Int16Lsb,
        AsioSampleType::Int24Lsb,
        AsioSampleType::Int32Lsb,
        AsioSampleType::Float32Lsb,
        AsioSampleType::Float64Lsb,
        AsioSampleType::Int32Lsb16,
        AsioSampleType::Int32Lsb18,
        AsioSampleType::Int32Lsb20,
        AsioSampleType::Int32Lsb24,
    ]
}

pub fn spec_for_sample_type(sample_type: AsioSampleType) -> AsioSampleTypeSpec {
    match sample_type {
        AsioSampleType::Int16Msb => AsioSampleTypeSpec {
            sample_type,
            asio_code: 0,
            encoding: AsioSampleEncoding::SignedInt,
            byte_order: AsioByteOrder::Msb,
            container_bits: 16,
            valid_bits: 16,
            byte_stride: 2,
            padding_bits: 0,
            alignment: AsioBitAlignment::TightPacked,
            canonical_name: "ASIOSTInt16MSB",
        },
        AsioSampleType::Int24Msb => AsioSampleTypeSpec {
            sample_type,
            asio_code: 1,
            encoding: AsioSampleEncoding::SignedInt,
            byte_order: AsioByteOrder::Msb,
            container_bits: 24,
            valid_bits: 24,
            byte_stride: 3,
            padding_bits: 0,
            alignment: AsioBitAlignment::TightPacked,
            canonical_name: "ASIOSTInt24MSB",
        },
        AsioSampleType::Int32Msb => AsioSampleTypeSpec {
            sample_type,
            asio_code: 2,
            encoding: AsioSampleEncoding::SignedInt,
            byte_order: AsioByteOrder::Msb,
            container_bits: 32,
            valid_bits: 32,
            byte_stride: 4,
            padding_bits: 0,
            alignment: AsioBitAlignment::TightPacked,
            canonical_name: "ASIOSTInt32MSB",
        },
        AsioSampleType::Float32Msb => AsioSampleTypeSpec {
            sample_type,
            asio_code: 3,
            encoding: AsioSampleEncoding::IeeeFloat,
            byte_order: AsioByteOrder::Msb,
            container_bits: 32,
            valid_bits: 32,
            byte_stride: 4,
            padding_bits: 0,
            alignment: AsioBitAlignment::TightPacked,
            canonical_name: "ASIOSTFloat32MSB",
        },
        AsioSampleType::Float64Msb => AsioSampleTypeSpec {
            sample_type,
            asio_code: 4,
            encoding: AsioSampleEncoding::IeeeFloat,
            byte_order: AsioByteOrder::Msb,
            container_bits: 64,
            valid_bits: 64,
            byte_stride: 8,
            padding_bits: 0,
            alignment: AsioBitAlignment::TightPacked,
            canonical_name: "ASIOSTFloat64MSB",
        },
        AsioSampleType::Int32Msb16 => AsioSampleTypeSpec {
            sample_type,
            asio_code: 8,
            encoding: AsioSampleEncoding::SignedInt,
            byte_order: AsioByteOrder::Msb,
            container_bits: 32,
            valid_bits: 16,
            byte_stride: 4,
            padding_bits: 16,
            alignment: AsioBitAlignment::LsbAligned,
            canonical_name: "ASIOSTInt32MSB16",
        },
        AsioSampleType::Int32Msb18 => AsioSampleTypeSpec {
            sample_type,
            asio_code: 9,
            encoding: AsioSampleEncoding::SignedInt,
            byte_order: AsioByteOrder::Msb,
            container_bits: 32,
            valid_bits: 18,
            byte_stride: 4,
            padding_bits: 14,
            alignment: AsioBitAlignment::LsbAligned,
            canonical_name: "ASIOSTInt32MSB18",
        },
        AsioSampleType::Int32Msb20 => AsioSampleTypeSpec {
            sample_type,
            asio_code: 10,
            encoding: AsioSampleEncoding::SignedInt,
            byte_order: AsioByteOrder::Msb,
            container_bits: 32,
            valid_bits: 20,
            byte_stride: 4,
            padding_bits: 12,
            alignment: AsioBitAlignment::LsbAligned,
            canonical_name: "ASIOSTInt32MSB20",
        },
        AsioSampleType::Int32Msb24 => AsioSampleTypeSpec {
            sample_type,
            asio_code: 11,
            encoding: AsioSampleEncoding::SignedInt,
            byte_order: AsioByteOrder::Msb,
            container_bits: 32,
            valid_bits: 24,
            byte_stride: 4,
            padding_bits: 8,
            alignment: AsioBitAlignment::LsbAligned,
            canonical_name: "ASIOSTInt32MSB24",
        },
        AsioSampleType::Int16Lsb => AsioSampleTypeSpec {
            sample_type,
            asio_code: 16,
            encoding: AsioSampleEncoding::SignedInt,
            byte_order: AsioByteOrder::Lsb,
            container_bits: 16,
            valid_bits: 16,
            byte_stride: 2,
            padding_bits: 0,
            alignment: AsioBitAlignment::TightPacked,
            canonical_name: "ASIOSTInt16LSB",
        },
        AsioSampleType::Int24Lsb => AsioSampleTypeSpec {
            sample_type,
            asio_code: 17,
            encoding: AsioSampleEncoding::SignedInt,
            byte_order: AsioByteOrder::Lsb,
            container_bits: 24,
            valid_bits: 24,
            byte_stride: 3,
            padding_bits: 0,
            alignment: AsioBitAlignment::TightPacked,
            canonical_name: "ASIOSTInt24LSB",
        },
        AsioSampleType::Int32Lsb => AsioSampleTypeSpec {
            sample_type,
            asio_code: 18,
            encoding: AsioSampleEncoding::SignedInt,
            byte_order: AsioByteOrder::Lsb,
            container_bits: 32,
            valid_bits: 32,
            byte_stride: 4,
            padding_bits: 0,
            alignment: AsioBitAlignment::TightPacked,
            canonical_name: "ASIOSTInt32LSB",
        },
        AsioSampleType::Float32Lsb => AsioSampleTypeSpec {
            sample_type,
            asio_code: 19,
            encoding: AsioSampleEncoding::IeeeFloat,
            byte_order: AsioByteOrder::Lsb,
            container_bits: 32,
            valid_bits: 32,
            byte_stride: 4,
            padding_bits: 0,
            alignment: AsioBitAlignment::TightPacked,
            canonical_name: "ASIOSTFloat32LSB",
        },
        AsioSampleType::Float64Lsb => AsioSampleTypeSpec {
            sample_type,
            asio_code: 20,
            encoding: AsioSampleEncoding::IeeeFloat,
            byte_order: AsioByteOrder::Lsb,
            container_bits: 64,
            valid_bits: 64,
            byte_stride: 8,
            padding_bits: 0,
            alignment: AsioBitAlignment::TightPacked,
            canonical_name: "ASIOSTFloat64LSB",
        },
        AsioSampleType::Int32Lsb16 => AsioSampleTypeSpec {
            sample_type,
            asio_code: 24,
            encoding: AsioSampleEncoding::SignedInt,
            byte_order: AsioByteOrder::Lsb,
            container_bits: 32,
            valid_bits: 16,
            byte_stride: 4,
            padding_bits: 16,
            alignment: AsioBitAlignment::LsbAligned,
            canonical_name: "ASIOSTInt32LSB16",
        },
        AsioSampleType::Int32Lsb18 => AsioSampleTypeSpec {
            sample_type,
            asio_code: 25,
            encoding: AsioSampleEncoding::SignedInt,
            byte_order: AsioByteOrder::Lsb,
            container_bits: 32,
            valid_bits: 18,
            byte_stride: 4,
            padding_bits: 14,
            alignment: AsioBitAlignment::LsbAligned,
            canonical_name: "ASIOSTInt32LSB18",
        },
        AsioSampleType::Int32Lsb20 => AsioSampleTypeSpec {
            sample_type,
            asio_code: 26,
            encoding: AsioSampleEncoding::SignedInt,
            byte_order: AsioByteOrder::Lsb,
            container_bits: 32,
            valid_bits: 20,
            byte_stride: 4,
            padding_bits: 12,
            alignment: AsioBitAlignment::LsbAligned,
            canonical_name: "ASIOSTInt32LSB20",
        },
        AsioSampleType::Int32Lsb24 => AsioSampleTypeSpec {
            sample_type,
            asio_code: 27,
            encoding: AsioSampleEncoding::SignedInt,
            byte_order: AsioByteOrder::Lsb,
            container_bits: 32,
            valid_bits: 24,
            byte_stride: 4,
            padding_bits: 8,
            alignment: AsioBitAlignment::LsbAligned,
            canonical_name: "ASIOSTInt32LSB24",
        },
    }
}

pub fn sample_type_from_asio_code(code: u32) -> Result<AsioSampleType, AsioFormatValidationError> {
    match code {
        0 => Ok(AsioSampleType::Int16Msb),
        1 => Ok(AsioSampleType::Int24Msb),
        2 => Ok(AsioSampleType::Int32Msb),
        3 => Ok(AsioSampleType::Float32Msb),
        4 => Ok(AsioSampleType::Float64Msb),
        8 => Ok(AsioSampleType::Int32Msb16),
        9 => Ok(AsioSampleType::Int32Msb18),
        10 => Ok(AsioSampleType::Int32Msb20),
        11 => Ok(AsioSampleType::Int32Msb24),
        16 => Ok(AsioSampleType::Int16Lsb),
        17 => Ok(AsioSampleType::Int24Lsb),
        18 => Ok(AsioSampleType::Int32Lsb),
        19 => Ok(AsioSampleType::Float32Lsb),
        20 => Ok(AsioSampleType::Float64Lsb),
        24 => Ok(AsioSampleType::Int32Lsb16),
        25 => Ok(AsioSampleType::Int32Lsb18),
        26 => Ok(AsioSampleType::Int32Lsb20),
        27 => Ok(AsioSampleType::Int32Lsb24),
        _ => Err(AsioFormatValidationError::UnknownAsioCode { code }),
    }
}

pub fn is_endian_swap_pair(lhs: AsioSampleType, rhs: AsioSampleType) -> bool {
    let a = spec_for_sample_type(lhs);
    let b = spec_for_sample_type(rhs);
    a.encoding == b.encoding
        && a.container_bits == b.container_bits
        && a.valid_bits == b.valid_bits
        && a.alignment == b.alignment
        && a.byte_order != b.byte_order
}

pub fn validate_channel_spec(
    channel: &AsioChannelFormatSpec,
) -> Result<AsioSampleTypeSpec, AsioFormatValidationError> {
    let expected = spec_for_sample_type(channel.sample_type);
    if channel.byte_order != expected.byte_order {
        return Err(AsioFormatValidationError::ByteOrderMismatch {
            sample_type: channel.sample_type,
            expected: expected.byte_order,
            actual: channel.byte_order,
        });
    }
    if channel.container_bits != expected.container_bits {
        return Err(AsioFormatValidationError::ContainerWidthMismatch {
            sample_type: channel.sample_type,
            expected_bits: expected.container_bits,
            actual_bits: channel.container_bits,
        });
    }
    if channel.valid_bits != expected.valid_bits || channel.valid_bits > channel.container_bits {
        return Err(AsioFormatValidationError::ValidBitDepthInvalid {
            sample_type: channel.sample_type,
            valid_bits: channel.valid_bits,
            container_bits: channel.container_bits,
        });
    }
    if channel.alignment != expected.alignment {
        return Err(AsioFormatValidationError::AlignmentMismatch {
            sample_type: channel.sample_type,
            expected: expected.alignment,
            actual: channel.alignment,
        });
    }
    Ok(expected)
}

pub fn validate_buffer_layout(
    sample_type: AsioSampleType,
    frame_count: usize,
    channel_count: usize,
    buffer_len_bytes: usize,
) -> Result<usize, AsioFormatValidationError> {
    if channel_count == 0 {
        return Err(AsioFormatValidationError::InvalidChannelCount {
            channels: channel_count,
        });
    }
    if frame_count == 0 {
        return Err(AsioFormatValidationError::InvalidFrameCount {
            frames: frame_count,
        });
    }
    let spec = spec_for_sample_type(sample_type);
    let frame_stride = channel_count
        .checked_mul(spec.byte_stride)
        .ok_or(AsioFormatValidationError::FrameSizeOverflow)?;
    if !buffer_len_bytes.is_multiple_of(spec.byte_stride) {
        return Err(AsioFormatValidationError::BufferNotAligned {
            required_stride: spec.byte_stride,
            actual_len: buffer_len_bytes,
        });
    }
    let required_bytes = frame_count
        .checked_mul(frame_stride)
        .ok_or(AsioFormatValidationError::FrameSizeOverflow)?;
    if buffer_len_bytes < required_bytes {
        return Err(AsioFormatValidationError::BufferTooShort {
            expected_bytes: required_bytes,
            actual_bytes: buffer_len_bytes,
        });
    }
    Ok(required_bytes)
}

fn read_u32_word(bytes: &[u8], byte_order: AsioByteOrder) -> Option<u32> {
    if bytes.len() != 4 {
        return None;
    }
    let arr = [bytes[0], bytes[1], bytes[2], bytes[3]];
    Some(match byte_order {
        AsioByteOrder::Lsb => u32::from_le_bytes(arr),
        AsioByteOrder::Msb => u32::from_be_bytes(arr),
    })
}

pub fn validate_int32_padding_words(
    sample_type: AsioSampleType,
    bytes: &[u8],
) -> Result<usize, AsioFormatValidationError> {
    let spec = spec_for_sample_type(sample_type);
    if spec.encoding != AsioSampleEncoding::SignedInt
        || spec.container_bits != 32
        || spec.padding_bits == 0
    {
        return Err(AsioFormatValidationError::UnsupportedPaddingCheck { sample_type });
    }
    if !bytes.len().is_multiple_of(4) {
        return Err(AsioFormatValidationError::BufferNotAligned {
            required_stride: 4,
            actual_len: bytes.len(),
        });
    }
    let valid_mask = (1u32 << spec.valid_bits) - 1;
    let padding_mask = !valid_mask;
    let mut sample_count = 0usize;
    for chunk in bytes.chunks_exact(4) {
        let word = read_u32_word(chunk, spec.byte_order).ok_or(
            AsioFormatValidationError::InvalidSampleSliceLength {
                sample_type,
                expected_bytes: 4,
                actual_bytes: chunk.len(),
            },
        )?;
        if (word & padding_mask) != 0 {
            return Err(AsioFormatValidationError::PaddingBitsNonZero {
                valid_bits: spec.valid_bits,
                sample_index: sample_count,
                raw_word: word,
            });
        }
        sample_count += 1;
    }
    Ok(sample_count)
}

pub fn validate_float_buffer_finite(
    sample_type: AsioSampleType,
    bytes: &[u8],
) -> Result<usize, AsioFormatValidationError> {
    let spec = spec_for_sample_type(sample_type);
    if spec.encoding != AsioSampleEncoding::IeeeFloat {
        return Err(AsioFormatValidationError::UnsupportedFloatCheck { sample_type });
    }
    if !bytes.len().is_multiple_of(spec.byte_stride) {
        return Err(AsioFormatValidationError::BufferNotAligned {
            required_stride: spec.byte_stride,
            actual_len: bytes.len(),
        });
    }
    let mut count = 0usize;
    match spec.byte_stride {
        4 => {
            for chunk in bytes.chunks_exact(4) {
                let arr = [chunk[0], chunk[1], chunk[2], chunk[3]];
                let val = match spec.byte_order {
                    AsioByteOrder::Lsb => f32::from_le_bytes(arr),
                    AsioByteOrder::Msb => f32::from_be_bytes(arr),
                };
                if !val.is_finite() {
                    return Err(AsioFormatValidationError::NonFiniteFloatSample {
                        sample_index: count,
                    });
                }
                count += 1;
            }
        }
        8 => {
            for chunk in bytes.chunks_exact(8) {
                let arr = [
                    chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
                ];
                let val = match spec.byte_order {
                    AsioByteOrder::Lsb => f64::from_le_bytes(arr),
                    AsioByteOrder::Msb => f64::from_be_bytes(arr),
                };
                if !val.is_finite() {
                    return Err(AsioFormatValidationError::NonFiniteFloatSample {
                        sample_index: count,
                    });
                }
                count += 1;
            }
        }
        _ => return Err(AsioFormatValidationError::UnsupportedFloatCheck { sample_type }),
    }
    Ok(count)
}

fn sign_extend_u32(word: u32, valid_bits: u16) -> i32 {
    if valid_bits >= 32 {
        return word as i32;
    }
    let shift = 32u32.saturating_sub(u32::from(valid_bits));
    ((word << shift) as i32) >> shift
}

pub fn decode_sample_to_f64(
    sample_type: AsioSampleType,
    raw: &[u8],
) -> Result<f64, AsioFormatValidationError> {
    let spec = spec_for_sample_type(sample_type);
    if raw.len() != spec.byte_stride {
        return Err(AsioFormatValidationError::InvalidSampleSliceLength {
            sample_type,
            expected_bytes: spec.byte_stride,
            actual_bytes: raw.len(),
        });
    }
    match spec.encoding {
        AsioSampleEncoding::IeeeFloat => match spec.byte_stride {
            4 => {
                let arr = [raw[0], raw[1], raw[2], raw[3]];
                let val = match spec.byte_order {
                    AsioByteOrder::Lsb => f32::from_le_bytes(arr),
                    AsioByteOrder::Msb => f32::from_be_bytes(arr),
                };
                if !val.is_finite() {
                    return Err(AsioFormatValidationError::NonFiniteFloatSample {
                        sample_index: 0,
                    });
                }
                Ok(f64::from(val))
            }
            8 => {
                let arr = [
                    raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
                ];
                let val = match spec.byte_order {
                    AsioByteOrder::Lsb => f64::from_le_bytes(arr),
                    AsioByteOrder::Msb => f64::from_be_bytes(arr),
                };
                if !val.is_finite() {
                    return Err(AsioFormatValidationError::NonFiniteFloatSample {
                        sample_index: 0,
                    });
                }
                Ok(val)
            }
            _ => Err(AsioFormatValidationError::UnsupportedFloatCheck { sample_type }),
        },
        AsioSampleEncoding::SignedInt => match spec.byte_stride {
            2 => {
                let arr = [raw[0], raw[1]];
                let val = match spec.byte_order {
                    AsioByteOrder::Lsb => i16::from_le_bytes(arr),
                    AsioByteOrder::Msb => i16::from_be_bytes(arr),
                };
                Ok(f64::from(val) / 32768.0)
            }
            3 => {
                let word = match spec.byte_order {
                    AsioByteOrder::Lsb => {
                        u32::from(raw[0]) | (u32::from(raw[1]) << 8) | (u32::from(raw[2]) << 16)
                    }
                    AsioByteOrder::Msb => {
                        (u32::from(raw[0]) << 16) | (u32::from(raw[1]) << 8) | u32::from(raw[2])
                    }
                };
                let signed = sign_extend_u32(word, 24);
                Ok(f64::from(signed) / 8_388_608.0)
            }
            4 => {
                let word = read_u32_word(raw, spec.byte_order).ok_or(
                    AsioFormatValidationError::InvalidSampleSliceLength {
                        sample_type,
                        expected_bytes: 4,
                        actual_bytes: raw.len(),
                    },
                )?;
                let signed = sign_extend_u32(word, spec.valid_bits);
                let scale = f64::from(1u32 << (spec.valid_bits - 1));
                Ok(f64::from(signed) / scale)
            }
            _ => Err(AsioFormatValidationError::InvalidSampleSliceLength {
                sample_type,
                expected_bytes: spec.byte_stride,
                actual_bytes: raw.len(),
            }),
        },
    }
}

pub fn encode_f64_to_sample(
    sample_type: AsioSampleType,
    value: f64,
    out: &mut [u8],
) -> Result<(), AsioFormatValidationError> {
    if !value.is_finite() {
        return Err(AsioFormatValidationError::NonFiniteInputValue);
    }
    let spec = spec_for_sample_type(sample_type);
    if out.len() != spec.byte_stride {
        return Err(AsioFormatValidationError::InvalidSampleSliceLength {
            sample_type,
            expected_bytes: spec.byte_stride,
            actual_bytes: out.len(),
        });
    }
    match spec.encoding {
        AsioSampleEncoding::IeeeFloat => match spec.byte_stride {
            4 => {
                let bytes = match spec.byte_order {
                    AsioByteOrder::Lsb => (value as f32).to_le_bytes(),
                    AsioByteOrder::Msb => (value as f32).to_be_bytes(),
                };
                out.copy_from_slice(&bytes);
                Ok(())
            }
            8 => {
                let bytes = match spec.byte_order {
                    AsioByteOrder::Lsb => value.to_le_bytes(),
                    AsioByteOrder::Msb => value.to_be_bytes(),
                };
                out.copy_from_slice(&bytes);
                Ok(())
            }
            _ => Err(AsioFormatValidationError::UnsupportedFloatCheck { sample_type }),
        },
        AsioSampleEncoding::SignedInt => {
            let clamped = value.clamp(-1.0, 1.0);
            let max_pos = i64::from((1u32 << (spec.valid_bits - 1)) - 1);
            let min_neg = -i64::from(1u32 << (spec.valid_bits - 1));
            let scale = f64::from(1u32 << (spec.valid_bits - 1));
            let scaled = (clamped * scale).round() as i64;
            let quant = scaled.clamp(min_neg, max_pos) as i32;
            match spec.byte_stride {
                2 => {
                    let bytes = match spec.byte_order {
                        AsioByteOrder::Lsb => (quant as i16).to_le_bytes(),
                        AsioByteOrder::Msb => (quant as i16).to_be_bytes(),
                    };
                    out.copy_from_slice(&bytes);
                    Ok(())
                }
                3 => {
                    let masked = (quant as u32) & 0x00FF_FFFF;
                    match spec.byte_order {
                        AsioByteOrder::Lsb => {
                            out[0] = (masked & 0xFF) as u8;
                            out[1] = ((masked >> 8) & 0xFF) as u8;
                            out[2] = ((masked >> 16) & 0xFF) as u8;
                        }
                        AsioByteOrder::Msb => {
                            out[0] = ((masked >> 16) & 0xFF) as u8;
                            out[1] = ((masked >> 8) & 0xFF) as u8;
                            out[2] = (masked & 0xFF) as u8;
                        }
                    }
                    Ok(())
                }
                4 => {
                    let word = if spec.valid_bits < 32 {
                        let mask = (1u32 << spec.valid_bits) - 1;
                        (quant as u32) & mask
                    } else {
                        quant as u32
                    };
                    let bytes = match spec.byte_order {
                        AsioByteOrder::Lsb => word.to_le_bytes(),
                        AsioByteOrder::Msb => word.to_be_bytes(),
                    };
                    out.copy_from_slice(&bytes);
                    Ok(())
                }
                _ => Err(AsioFormatValidationError::InvalidSampleSliceLength {
                    sample_type,
                    expected_bytes: spec.byte_stride,
                    actual_bytes: out.len(),
                }),
            }
        }
    }
}

pub fn validate_stream_channel_specs(
    specs: &[AsioChannelFormatSpec],
    frame_count: usize,
    require_uniform: bool,
) -> Result<AsioStreamAlignmentReport, AsioFormatValidationError> {
    if specs.is_empty() {
        return Err(AsioFormatValidationError::EmptyChannelSpec);
    }
    if frame_count == 0 {
        return Err(AsioFormatValidationError::InvalidFrameCount {
            frames: frame_count,
        });
    }
    let mut seen_channels = BTreeSet::new();
    let mut byte_order_counts = BTreeMap::new();
    let mut valid_bit_depths = BTreeSet::new();
    let mut sample_type_counts = BTreeMap::new();
    let mut frame_stride_bytes = 0usize;
    let first_type = specs[0].sample_type;
    let mut all_channels_uniform = true;

    for ch in specs {
        if !seen_channels.insert(ch.channel_index) {
            return Err(AsioFormatValidationError::DuplicateChannelIndex {
                channel_index: ch.channel_index,
            });
        }
        let validated = validate_channel_spec(ch)?;
        if ch.sample_type != first_type {
            all_channels_uniform = false;
            if require_uniform {
                return Err(AsioFormatValidationError::ChannelFormatMismatch {
                    channel_index: ch.channel_index,
                    expected: first_type,
                    actual: ch.sample_type,
                });
            }
        }
        frame_stride_bytes = frame_stride_bytes
            .checked_add(validated.byte_stride)
            .ok_or(AsioFormatValidationError::FrameSizeOverflow)?;
        *byte_order_counts.entry(validated.byte_order).or_insert(0) += 1;
        valid_bit_depths.insert(validated.valid_bits);
        *sample_type_counts.entry(validated.sample_type).or_insert(0) += 1;
    }

    let required_buffer_bytes = frame_count
        .checked_mul(frame_stride_bytes)
        .ok_or(AsioFormatValidationError::FrameSizeOverflow)?;

    Ok(AsioStreamAlignmentReport {
        total_channels: specs.len(),
        frame_stride_bytes,
        required_buffer_bytes,
        byte_order_counts,
        valid_bit_depths,
        sample_type_counts,
        all_channels_uniform,
        is_valid: true,
    })
}

#[cfg(test)]
mod tests;
