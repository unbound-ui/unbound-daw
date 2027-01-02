use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const AIFF_FORM_HEADER_LEN: u64 = 12;
const AIFF_CHUNK_HEADER_LEN: u64 = 8;
const CAF_FILE_HEADER_LEN: u64 = 8;
const CAF_CHUNK_HEADER_LEN: u64 = 12;
const CAF_DESC_PAYLOAD_LEN: u64 = 32;
const AIFF_COMM_BASE_LEN: u64 = 18;
const AIFF_SSND_HEADER_LEN: u64 = 8;
const AIFC_FVER_PAYLOAD_LEN: u64 = 4;
const AIFC_STANDARD_TIMESTAMP: u32 = 0xA2805140;
const IEEE80_EXPONENT_BIAS: i32 = 16383;
const IEEE80_EXPONENT_MASK: u16 = 0x7fff;
const IEEE80_SIGN_MASK: u16 = 0x8000;
const IEEE80_INTEGER_BIT: u64 = 1u64 << 63;
const DEFAULT_MAX_CHUNKS: usize = 4096;
const DEFAULT_MAX_FILE_BYTES: u64 = 1u64 << 42;
const DEFAULT_MIN_SAMPLE_RATE_HZ: f64 = 1.0;
const DEFAULT_MAX_SAMPLE_RATE_HZ: f64 = 1_536_000.0;
const CAF_UNKNOWN_DATA_SIZE: i64 = -1;
const CAF_SUPPORTED_VERSION: u16 = 1;
const CAF_SUPPORTED_FLAGS: u32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContainerFormat {
    Aiff,
    Aifc,
    Caf,
}

impl ContainerFormat {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Aiff => "AIFF 音频交换文件",
            Self::Aifc => "AIFC 压缩音频交换文件",
            Self::Caf => "CAF 核心音频容器",
        }
    }

    pub fn byte_order(self) -> ByteOrder {
        match self {
            Self::Aiff | Self::Aifc | Self::Caf => ByteOrder::BigEndian,
        }
    }

    pub fn supports_64bit_length(self) -> bool {
        matches!(self, Self::Caf)
    }

    pub fn requires_even_padding(self) -> bool {
        matches!(self, Self::Aiff | Self::Aifc)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ByteOrder {
    BigEndian,
    LittleEndian,
}

impl ByteOrder {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BigEndian => "大端序",
            Self::LittleEndian => "小端序",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChunkId(pub [u8; 4]);

impl ChunkId {
    pub fn new(bytes: [u8; 4]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(self) -> [u8; 4] {
        self.0
    }

    pub fn is_printable_ascii(self) -> bool {
        self.0.iter().all(|b| (0x20..=0x7e).contains(b))
    }

    pub fn display_text(self) -> String {
        let mut out = String::with_capacity(4);
        for b in self.0 {
            if (0x20..=0x7e).contains(&b) {
                out.push(b as char);
            } else {
                out.push('?');
            }
        }
        out
    }

    pub fn is_aiff_critical(self) -> bool {
        matches!(&self.0, b"COMM" | b"SSND" | b"FVER")
    }

    pub fn is_caf_critical(self) -> bool {
        matches!(&self.0, b"desc" | b"data")
    }
}

impl fmt::Display for ChunkId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_text())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PaddingPolicy {
    StrictZero,
    AllowNonZeroWithWarning,
    SkipContentCheck,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationDiagnostic {
    pub code: &'static str,
    pub severity: DiagnosticSeverity,
    pub chunk_id: Option<ChunkId>,
    pub offset: u64,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContainerValidationError {
    InputTooShort {
        expected: u64,
        actual: u64,
    },
    UnknownContainerMagic {
        found: [u8; 4],
    },
    UnsupportedFormType {
        form_type: [u8; 4],
    },
    UnsupportedCafVersion {
        version: u16,
    },
    UnsupportedCafFlags {
        flags: u32,
    },
    NonAsciiChunkId {
        chunk_id: [u8; 4],
        offset: u64,
    },
    ChunkHeaderTruncated {
        offset: u64,
        remaining: u64,
        required: u64,
    },
    ChunkPayloadOverflow {
        chunk_id: ChunkId,
        offset: u64,
        declared_size: u64,
    },
    ChunkExceedsFileBounds {
        chunk_id: ChunkId,
        offset: u64,
        declared_end: u64,
        file_len: u64,
    },
    FormSizeMismatch {
        declared_form_size: u64,
        expected_max_bytes: u64,
    },
    FormSizeOverflow {
        raw_size: u32,
    },
    MissingPaddingByte {
        chunk_id: ChunkId,
        offset: u64,
    },
    NonZeroPaddingByte {
        chunk_id: ChunkId,
        offset: u64,
        byte: u8,
    },
    InvalidCafNegativeSize {
        chunk_id: ChunkId,
        offset: u64,
        signed_size: i64,
    },
    CafUnknownLengthNotAllowed {
        chunk_id: ChunkId,
        offset: u64,
    },
    CafUnknownLengthNotFinal {
        chunk_id: ChunkId,
        offset: u64,
    },
    ChunkCountLimitExceeded {
        limit: usize,
    },
    FileSizeLimitExceeded {
        actual: u64,
        limit: u64,
    },
    DuplicateCriticalChunk {
        chunk_id: ChunkId,
        offset: u64,
    },
    MissingRequiredChunk {
        chunk_id: ChunkId,
    },
    InvalidExtendedFloat {
        reason: &'static str,
    },
    SampleRateOutOfRange {
        sample_rate_hz: String,
    },
    InvalidChunkPayloadLength {
        chunk_id: ChunkId,
        expected_min: u64,
        actual: u64,
    },
    InvalidChannelCount {
        channels: u32,
    },
    InvalidSampleBitDepth {
        bits: u32,
    },
    InvalidCafDescLayout {
        detail: &'static str,
    },
    InvalidAiffSsndLayout {
        detail: &'static str,
    },
    InvalidAifcCompression {
        detail: &'static str,
    },
}

impl fmt::Display for ContainerValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputTooShort { expected, actual } => {
                write!(
                    f,
                    "输入数据过短：至少需要 {} 字节，实际仅 {} 字节",
                    expected, actual
                )
            }
            Self::UnknownContainerMagic { found } => {
                write!(
                    f,
                    "无法识别的音频容器魔数：{:02X} {:02X} {:02X} {:02X}",
                    found[0], found[1], found[2], found[3]
                )
            }
            Self::UnsupportedFormType { form_type } => {
                write!(
                    f,
                    "不支持的 AIFF 表单类型：{:02X} {:02X} {:02X} {:02X}",
                    form_type[0], form_type[1], form_type[2], form_type[3]
                )
            }
            Self::UnsupportedCafVersion { version } => {
                write!(f, "不支持的 CAF 容器版本号：{}，当前仅支持版本 1", version)
            }
            Self::UnsupportedCafFlags { flags } => {
                write!(f, "不支持的 CAF 文件头标志位：0x{:08X}，必须为 0", flags)
            }
            Self::NonAsciiChunkId { chunk_id, offset } => {
                write!(
                    f,
                    "偏移 {} 处的块标识包含非可打印 ASCII 字节：{:02X} {:02X} {:02X} {:02X}",
                    offset, chunk_id[0], chunk_id[1], chunk_id[2], chunk_id[3]
                )
            }
            Self::ChunkHeaderTruncated {
                offset,
                remaining,
                required,
            } => {
                write!(
                    f,
                    "偏移 {} 处的块头被截断：剩余 {} 字节，需要 {} 字节",
                    offset, remaining, required
                )
            }
            Self::ChunkPayloadOverflow {
                chunk_id,
                offset,
                declared_size,
            } => {
                write!(
                    f,
                    "块 {}（偏移 {}）的长度 {} 导致 64 位偏移算术溢出",
                    chunk_id, offset, declared_size
                )
            }
            Self::ChunkExceedsFileBounds {
                chunk_id,
                offset,
                declared_end,
                file_len,
            } => {
                write!(
                    f,
                    "块 {}（偏移 {}）声明结束位置 {} 超出文件长度 {}",
                    chunk_id, offset, declared_end, file_len
                )
            }
            Self::FormSizeMismatch {
                declared_form_size,
                expected_max_bytes,
            } => {
                write!(
                    f,
                    "AIFF FORM 声明总长度 {} 与实际可用长度 {} 不一致",
                    declared_form_size, expected_max_bytes
                )
            }
            Self::FormSizeOverflow { raw_size } => {
                write!(f, "AIFF FORM 原始长度 {} 计算总长度时发生溢出", raw_size)
            }
            Self::MissingPaddingByte { chunk_id, offset } => {
                write!(
                    f,
                    "奇数长度块 {}（偏移 {}）缺少末尾偶字节填充",
                    chunk_id, offset
                )
            }
            Self::NonZeroPaddingByte {
                chunk_id,
                offset,
                byte,
            } => {
                write!(
                    f,
                    "奇数长度块 {}（偏移 {}）的填充字节非零：0x{:02X}",
                    chunk_id, offset, byte
                )
            }
            Self::InvalidCafNegativeSize {
                chunk_id,
                offset,
                signed_size,
            } => {
                write!(
                    f,
                    "CAF 块 {}（偏移 {}）包含非法负长度：{}",
                    chunk_id, offset, signed_size
                )
            }
            Self::CafUnknownLengthNotAllowed { chunk_id, offset } => {
                write!(
                    f,
                    "CAF 非数据块 {}（偏移 {}）不允许使用 -1 未知长度标记",
                    chunk_id, offset
                )
            }
            Self::CafUnknownLengthNotFinal { chunk_id, offset } => {
                write!(
                    f,
                    "CAF 未知长度 data 块（块 {}，偏移 {}）之后不允许存在其他块",
                    chunk_id, offset
                )
            }
            Self::ChunkCountLimitExceeded { limit } => {
                write!(f, "容器块数量超过安全上限 {}", limit)
            }
            Self::FileSizeLimitExceeded { actual, limit } => {
                write!(f, "容器文件长度 {} 超过安全上限 {}", actual, limit)
            }
            Self::DuplicateCriticalChunk { chunk_id, offset } => {
                write!(f, "关键块 {} 在偏移 {} 处重复出现", chunk_id, offset)
            }
            Self::MissingRequiredChunk { chunk_id } => {
                write!(f, "容器缺少必需的关键块：{}", chunk_id)
            }
            Self::InvalidExtendedFloat { reason } => {
                write!(f, "AIFF 80 位扩展浮点采样率非法：{}", reason)
            }
            Self::SampleRateOutOfRange { sample_rate_hz } => {
                write!(f, "解码采样率 {} Hz 超出允许范围", sample_rate_hz)
            }
            Self::InvalidChunkPayloadLength {
                chunk_id,
                expected_min,
                actual,
            } => {
                write!(
                    f,
                    "块 {} 载荷长度不足：至少需要 {} 字节，实际 {} 字节",
                    chunk_id, expected_min, actual
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "非法声道数：{}", channels)
            }
            Self::InvalidSampleBitDepth { bits } => {
                write!(f, "非法采样位深：{}", bits)
            }
            Self::InvalidCafDescLayout { detail } => {
                write!(f, "CAF desc 描述块布局非法：{}", detail)
            }
            Self::InvalidAiffSsndLayout { detail } => {
                write!(f, "AIFF SSND 音频数据块布局非法：{}", detail)
            }
            Self::InvalidAifcCompression { detail } => {
                write!(f, "AIFC 压缩参数非法：{}", detail)
            }
        }
    }
}

impl std::error::Error for ContainerValidationError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidatorConfig {
    pub padding_policy: PaddingPolicy,
    pub strict_form_size: bool,
    pub require_ascii_chunk_id: bool,
    pub allow_caf_unknown_data_length: bool,
    pub max_chunks: usize,
    pub max_file_bytes: u64,
    pub min_sample_rate_hz: f64,
    pub max_sample_rate_hz: f64,
}

impl Default for ValidatorConfig {
    fn default() -> Self {
        Self {
            padding_policy: PaddingPolicy::StrictZero,
            strict_form_size: true,
            require_ascii_chunk_id: true,
            allow_caf_unknown_data_length: true,
            max_chunks: DEFAULT_MAX_CHUNKS,
            max_file_bytes: DEFAULT_MAX_FILE_BYTES,
            min_sample_rate_hz: DEFAULT_MIN_SAMPLE_RATE_HZ,
            max_sample_rate_hz: DEFAULT_MAX_SAMPLE_RATE_HZ,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtendedFloatClass {
    Zero,
    Normal,
    Subnormal,
    Infinity,
    NaN,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecodedExtendedFloat {
    pub raw: [u8; 10],
    pub negative: bool,
    pub raw_exponent: u16,
    pub mantissa: u64,
    pub class: ExtendedFloatClass,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AiffCommInfo {
    pub channels: u16,
    pub num_sample_frames: u32,
    pub sample_size_bits: u16,
    pub sample_rate_raw: [u8; 10],
    pub sample_rate_hz: f64,
    pub compression_type: Option<ChunkId>,
    pub compression_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiffSsndInfo {
    pub offset_bytes: u32,
    pub block_size_bytes: u32,
    pub audio_data_len: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CafDescInfo {
    pub sample_rate_hz: f64,
    pub format_id: ChunkId,
    pub format_flags: u32,
    pub bytes_per_packet: u32,
    pub frames_per_packet: u32,
    pub channels_per_frame: u32,
    pub bits_per_channel: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafDataInfo {
    pub edit_count: u32,
    pub declared_size: i64,
    pub unknown_length: bool,
    pub resolved_audio_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkRecord {
    pub index: usize,
    pub chunk_id: ChunkId,
    pub header_offset: u64,
    pub payload_offset: u64,
    pub payload_size: u64,
    pub signed_size: Option<i64>,
    pub unknown_length: bool,
    pub padding_bytes: u64,
    pub next_offset: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContainerValidationReport {
    pub format: ContainerFormat,
    pub byte_order: ByteOrder,
    pub file_len: u64,
    pub declared_container_bytes: Option<u64>,
    pub caf_version: Option<u16>,
    pub caf_flags: Option<u32>,
    pub aifc_format_version_timestamp: Option<u32>,
    pub aiff_comm: Option<AiffCommInfo>,
    pub aiff_ssnd: Option<AiffSsndInfo>,
    pub caf_desc: Option<CafDescInfo>,
    pub caf_data: Option<CafDataInfo>,
    pub chunks: Vec<ChunkRecord>,
    pub chunk_counts: BTreeMap<ChunkId, usize>,
    pub seen_critical_chunks: BTreeSet<ChunkId>,
    pub odd_chunk_count: usize,
    pub total_padding_bytes: u64,
    pub has_64bit_unknown_length_data: bool,
    pub fingerprint_fnv64: u64,
    pub diagnostics: Vec<ValidationDiagnostic>,
}

impl ContainerValidationReport {
    pub fn warning_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Warning)
            .count()
    }

    pub fn is_clean(&self) -> bool {
        self.diagnostics
            .iter()
            .all(|d| d.severity != DiagnosticSeverity::Error)
    }

    pub fn sample_rate_hz(&self) -> Option<f64> {
        if let Some(comm) = &self.aiff_comm {
            return Some(comm.sample_rate_hz);
        }
        if let Some(desc) = &self.caf_desc {
            return Some(desc.sample_rate_hz);
        }
        None
    }

    pub fn audio_payload_bytes(&self) -> Option<u64> {
        if let Some(ssnd) = self.aiff_ssnd {
            return Some(ssnd.audio_data_len);
        }
        if let Some(data) = self.caf_data {
            return Some(data.resolved_audio_bytes);
        }
        None
    }
}

pub fn read_be_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let end = offset.checked_add(2)?;
    let slice = bytes.get(offset..end)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

pub fn read_be_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

pub fn read_be_u64(bytes: &[u8], offset: usize) -> Option<u64> {
    let end = offset.checked_add(8)?;
    let slice = bytes.get(offset..end)?;
    Some(u64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

pub fn read_be_i64(bytes: &[u8], offset: usize) -> Option<i64> {
    let end = offset.checked_add(8)?;
    let slice = bytes.get(offset..end)?;
    Some(i64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

pub fn read_be_f64(bytes: &[u8], offset: usize) -> Option<f64> {
    let bits = read_be_u64(bytes, offset)?;
    Some(f64::from_bits(bits))
}

pub fn read_chunk_id(bytes: &[u8], offset: usize) -> Option<ChunkId> {
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    Some(ChunkId([slice[0], slice[1], slice[2], slice[3]]))
}

pub fn even_padded_length(size: u64) -> Option<(u64, u64)> {
    let pad = size & 1;
    let total = size.checked_add(pad)?;
    Some((total, pad))
}

pub fn inspect_ieee80_extended(raw: [u8; 10]) -> DecodedExtendedFloat {
    let exp_raw = u16::from_be_bytes([raw[0], raw[1]]);
    let negative = (exp_raw & IEEE80_SIGN_MASK) != 0;
    let raw_exponent = exp_raw & IEEE80_EXPONENT_MASK;
    let mantissa = u64::from_be_bytes([
        raw[2], raw[3], raw[4], raw[5], raw[6], raw[7], raw[8], raw[9],
    ]);

    if raw_exponent == IEEE80_EXPONENT_MASK {
        let frac = mantissa & !IEEE80_INTEGER_BIT;
        if frac == 0 {
            let val = if negative {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            };
            return DecodedExtendedFloat {
                raw,
                negative,
                raw_exponent,
                mantissa,
                class: ExtendedFloatClass::Infinity,
                value: val,
            };
        }
        return DecodedExtendedFloat {
            raw,
            negative,
            raw_exponent,
            mantissa,
            class: ExtendedFloatClass::NaN,
            value: f64::NAN,
        };
    }

    if raw_exponent == 0 && mantissa == 0 {
        let val = if negative { -0.0 } else { 0.0 };
        return DecodedExtendedFloat {
            raw,
            negative,
            raw_exponent,
            mantissa,
            class: ExtendedFloatClass::Zero,
            value: val,
        };
    }

    let class = if raw_exponent == 0 || (mantissa & IEEE80_INTEGER_BIT) == 0 {
        ExtendedFloatClass::Subnormal
    } else {
        ExtendedFloatClass::Normal
    };

    let exponent = (raw_exponent as i32) - IEEE80_EXPONENT_BIAS - 63;
    let mag = (mantissa as f64) * 2.0_f64.powi(exponent);
    let value = if negative { -mag } else { mag };

    DecodedExtendedFloat {
        raw,
        negative,
        raw_exponent,
        mantissa,
        class,
        value,
    }
}

pub fn decode_ieee80_sample_rate(raw: [u8; 10]) -> Result<f64, ContainerValidationError> {
    let decoded = inspect_ieee80_extended(raw);
    match decoded.class {
        ExtendedFloatClass::NaN => Err(ContainerValidationError::InvalidExtendedFloat {
            reason: "值为 NaN",
        }),
        ExtendedFloatClass::Infinity => Err(ContainerValidationError::InvalidExtendedFloat {
            reason: "值为无穷大",
        }),
        ExtendedFloatClass::Zero => Err(ContainerValidationError::InvalidExtendedFloat {
            reason: "采样率不能为零",
        }),
        ExtendedFloatClass::Subnormal => Err(ContainerValidationError::InvalidExtendedFloat {
            reason: "不支持非规格化或缺少显式整数位的扩展浮点",
        }),
        ExtendedFloatClass::Normal => {
            if decoded.negative {
                return Err(ContainerValidationError::InvalidExtendedFloat {
                    reason: "采样率不能为负数",
                });
            }
            if !decoded.value.is_finite() || decoded.value <= 0.0 {
                return Err(ContainerValidationError::InvalidExtendedFloat {
                    reason: "转换后的浮点采样率非正或非有限值",
                });
            }
            Ok(decoded.value)
        }
    }
}

pub fn encode_ieee80_sample_rate(rate: f64) -> Result<[u8; 10], ContainerValidationError> {
    if !rate.is_finite() {
        return Err(ContainerValidationError::InvalidExtendedFloat {
            reason: "编码输入不是有限浮点数",
        });
    }
    if rate <= 0.0 {
        return Err(ContainerValidationError::InvalidExtendedFloat {
            reason: "编码输入必须为正数",
        });
    }

    let bits = rate.to_bits();
    let f64_exp = ((bits >> 52) & 0x7ff) as i32;
    let f64_frac = bits & ((1u64 << 52) - 1);

    let (unbiased_exp, mantissa) = if f64_exp == 0 {
        let mut frac = f64_frac;
        let mut exp = -1022 - 52;
        while (frac & (1u64 << 52)) == 0 {
            frac <<= 1;
            exp -= 1;
        }
        (exp + 52, frac << 11)
    } else {
        let mant = (1u64 << 63) | (f64_frac << 11);
        (f64_exp - 1023, mant)
    };

    let ext_exp = unbiased_exp + IEEE80_EXPONENT_BIAS;
    if !(1..0x7fff).contains(&ext_exp) {
        return Err(ContainerValidationError::InvalidExtendedFloat {
            reason: "指数超出 80 位扩展浮点规格化范围",
        });
    }

    let exp_bytes = (ext_exp as u16).to_be_bytes();
    let mant_bytes = mantissa.to_be_bytes();
    Ok([
        exp_bytes[0],
        exp_bytes[1],
        mant_bytes[0],
        mant_bytes[1],
        mant_bytes[2],
        mant_bytes[3],
        mant_bytes[4],
        mant_bytes[5],
        mant_bytes[6],
        mant_bytes[7],
    ])
}

pub fn sniff_container_format(bytes: &[u8]) -> Result<ContainerFormat, ContainerValidationError> {
    if bytes.len() < 4 {
        return Err(ContainerValidationError::InputTooShort {
            expected: 4,
            actual: bytes.len() as u64,
        });
    }
    let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
    match &magic {
        b"caff" => Ok(ContainerFormat::Caf),
        b"FORM" => {
            if bytes.len() < AIFF_FORM_HEADER_LEN as usize {
                return Err(ContainerValidationError::InputTooShort {
                    expected: AIFF_FORM_HEADER_LEN,
                    actual: bytes.len() as u64,
                });
            }
            let form_type = [bytes[8], bytes[9], bytes[10], bytes[11]];
            match &form_type {
                b"AIFF" => Ok(ContainerFormat::Aiff),
                b"AIFC" => Ok(ContainerFormat::Aifc),
                _ => Err(ContainerValidationError::UnsupportedFormType { form_type }),
            }
        }
        _ => Err(ContainerValidationError::UnknownContainerMagic { found: magic }),
    }
}

pub fn validate_container(
    bytes: &[u8],
    config: &ValidatorConfig,
) -> Result<ContainerValidationReport, ContainerValidationError> {
    let file_len = bytes.len() as u64;
    if file_len > config.max_file_bytes {
        return Err(ContainerValidationError::FileSizeLimitExceeded {
            actual: file_len,
            limit: config.max_file_bytes,
        });
    }

    let format = sniff_container_format(bytes)?;
    match format {
        ContainerFormat::Aiff | ContainerFormat::Aifc => validate_aiff(bytes, format, config),
        ContainerFormat::Caf => validate_caf(bytes, config),
    }
}

fn fnv1a_update(hash: u64, data: &[u8]) -> u64 {
    let mut h = hash;
    for b in data {
        h ^= u64::from(*b);
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

fn parse_aiff_pstring(
    payload: &[u8],
    start: usize,
) -> Result<(String, usize), ContainerValidationError> {
    let len_byte = *payload
        .get(start)
        .ok_or(ContainerValidationError::InvalidAifcCompression {
            detail: "缺少压缩名称长度字节",
        })?;
    let name_len = usize::from(len_byte);
    let text_start =
        start
            .checked_add(1)
            .ok_or(ContainerValidationError::InvalidAifcCompression {
                detail: "压缩名称偏移溢出",
            })?;
    let text_end = text_start.checked_add(name_len).ok_or(
        ContainerValidationError::InvalidAifcCompression {
            detail: "压缩名称长度溢出",
        },
    )?;
    let raw_name = payload.get(text_start..text_end).ok_or(
        ContainerValidationError::InvalidAifcCompression {
            detail: "压缩名称内容被截断",
        },
    )?;
    let name = String::from_utf8_lossy(raw_name).into_owned();
    let total =
        1usize
            .checked_add(name_len)
            .ok_or(ContainerValidationError::InvalidAifcCompression {
                detail: "压缩名称总长度溢出",
            })?;
    let pad = if total & 1 == 1 { 1 } else { 0 };
    let next = start
        .checked_add(total)
        .and_then(|v| v.checked_add(pad))
        .ok_or(ContainerValidationError::InvalidAifcCompression {
            detail: "压缩名称填充偏移溢出",
        })?;
    Ok((name, next))
}

fn parse_aiff_comm(
    payload: &[u8],
    format: ContainerFormat,
    config: &ValidatorConfig,
) -> Result<AiffCommInfo, ContainerValidationError> {
    let comm_id = ChunkId::new(*b"COMM");
    let min_len = match format {
        ContainerFormat::Aiff => AIFF_COMM_BASE_LEN,
        ContainerFormat::Aifc => AIFF_COMM_BASE_LEN + 4,
        ContainerFormat::Caf => AIFF_COMM_BASE_LEN,
    };
    let actual_len = payload.len() as u64;
    if actual_len < min_len {
        return Err(ContainerValidationError::InvalidChunkPayloadLength {
            chunk_id: comm_id,
            expected_min: min_len,
            actual: actual_len,
        });
    }

    let channels =
        read_be_u16(payload, 0).ok_or(ContainerValidationError::InvalidChunkPayloadLength {
            chunk_id: comm_id,
            expected_min: min_len,
            actual: actual_len,
        })?;
    if channels == 0 {
        return Err(ContainerValidationError::InvalidChannelCount { channels: 0 });
    }

    let num_sample_frames =
        read_be_u32(payload, 2).ok_or(ContainerValidationError::InvalidChunkPayloadLength {
            chunk_id: comm_id,
            expected_min: min_len,
            actual: actual_len,
        })?;

    let sample_size_bits =
        read_be_u16(payload, 6).ok_or(ContainerValidationError::InvalidChunkPayloadLength {
            chunk_id: comm_id,
            expected_min: min_len,
            actual: actual_len,
        })?;
    if sample_size_bits == 0 || sample_size_bits > 64 {
        return Err(ContainerValidationError::InvalidSampleBitDepth {
            bits: u32::from(sample_size_bits),
        });
    }

    let rate_slice =
        payload
            .get(8..18)
            .ok_or(ContainerValidationError::InvalidChunkPayloadLength {
                chunk_id: comm_id,
                expected_min: min_len,
                actual: actual_len,
            })?;
    let sample_rate_raw = [
        rate_slice[0],
        rate_slice[1],
        rate_slice[2],
        rate_slice[3],
        rate_slice[4],
        rate_slice[5],
        rate_slice[6],
        rate_slice[7],
        rate_slice[8],
        rate_slice[9],
    ];
    let sample_rate_hz = decode_ieee80_sample_rate(sample_rate_raw)?;
    if sample_rate_hz < config.min_sample_rate_hz || sample_rate_hz > config.max_sample_rate_hz {
        return Err(ContainerValidationError::SampleRateOutOfRange {
            sample_rate_hz: format!("{:.3}", sample_rate_hz),
        });
    }

    let (compression_type, compression_name) = if format == ContainerFormat::Aifc {
        let comp_id =
            read_chunk_id(payload, 18).ok_or(ContainerValidationError::InvalidAifcCompression {
                detail: "缺少 AIFC 压缩类型标识",
            })?;
        let comp_name = if payload.len() > 22 {
            let (parsed, _) = parse_aiff_pstring(payload, 22)?;
            Some(parsed)
        } else {
            None
        };
        (Some(comp_id), comp_name)
    } else {
        (None, None)
    };

    Ok(AiffCommInfo {
        channels,
        num_sample_frames,
        sample_size_bits,
        sample_rate_raw,
        sample_rate_hz,
        compression_type,
        compression_name,
    })
}

fn parse_aiff_ssnd(payload: &[u8]) -> Result<AiffSsndInfo, ContainerValidationError> {
    let ssnd_id = ChunkId::new(*b"SSND");
    let actual_len = payload.len() as u64;
    if actual_len < AIFF_SSND_HEADER_LEN {
        return Err(ContainerValidationError::InvalidChunkPayloadLength {
            chunk_id: ssnd_id,
            expected_min: AIFF_SSND_HEADER_LEN,
            actual: actual_len,
        });
    }
    let offset_bytes =
        read_be_u32(payload, 0).ok_or(ContainerValidationError::InvalidAiffSsndLayout {
            detail: "读取 SSND offset 字段失败",
        })?;
    let block_size_bytes =
        read_be_u32(payload, 4).ok_or(ContainerValidationError::InvalidAiffSsndLayout {
            detail: "读取 SSND blockSize 字段失败",
        })?;
    let remaining = actual_len.checked_sub(AIFF_SSND_HEADER_LEN).ok_or(
        ContainerValidationError::InvalidAiffSsndLayout {
            detail: "SSND 载荷长度计算下溢",
        },
    )?;
    let offset_u64 = u64::from(offset_bytes);
    if offset_u64 > remaining {
        return Err(ContainerValidationError::InvalidAiffSsndLayout {
            detail: "SSND offset 超出可用音频数据长度",
        });
    }
    let audio_data_len = remaining.checked_sub(offset_u64).ok_or(
        ContainerValidationError::InvalidAiffSsndLayout {
            detail: "SSND 音频数据长度计算下溢",
        },
    )?;
    Ok(AiffSsndInfo {
        offset_bytes,
        block_size_bytes,
        audio_data_len,
    })
}

fn validate_aiff(
    bytes: &[u8],
    format: ContainerFormat,
    config: &ValidatorConfig,
) -> Result<ContainerValidationReport, ContainerValidationError> {
    let file_len = bytes.len() as u64;
    if file_len < AIFF_FORM_HEADER_LEN {
        return Err(ContainerValidationError::InputTooShort {
            expected: AIFF_FORM_HEADER_LEN,
            actual: file_len,
        });
    }

    let raw_form_size = read_be_u32(bytes, 4).ok_or(ContainerValidationError::InputTooShort {
        expected: AIFF_FORM_HEADER_LEN,
        actual: file_len,
    })?;
    let declared_total = u64::from(raw_form_size).checked_add(8).ok_or(
        ContainerValidationError::FormSizeOverflow {
            raw_size: raw_form_size,
        },
    )?;
    if declared_total < AIFF_FORM_HEADER_LEN {
        return Err(ContainerValidationError::FormSizeMismatch {
            declared_form_size: declared_total,
            expected_max_bytes: file_len,
        });
    }

    let mut diagnostics = Vec::new();
    let parse_end = if declared_total > file_len {
        if config.strict_form_size {
            return Err(ContainerValidationError::FormSizeMismatch {
                declared_form_size: declared_total,
                expected_max_bytes: file_len,
            });
        }
        diagnostics.push(ValidationDiagnostic {
            code: "AIFF_FORM_TRUNCATED",
            severity: DiagnosticSeverity::Warning,
            chunk_id: None,
            offset: 4,
            message_zh: format!(
                "AIFF FORM 声明总长度 {} 大于实际文件长度 {}，已按实际文件长度截断解析",
                declared_total, file_len
            ),
        });
        file_len
    } else {
        if declared_total < file_len {
            if config.strict_form_size {
                return Err(ContainerValidationError::FormSizeMismatch {
                    declared_form_size: declared_total,
                    expected_max_bytes: file_len,
                });
            }
            diagnostics.push(ValidationDiagnostic {
                code: "AIFF_TRAILING_BYTES",
                severity: DiagnosticSeverity::Warning,
                chunk_id: None,
                offset: declared_total,
                message_zh: format!(
                    "AIFF FORM 声明总长度 {} 小于文件长度 {}，末尾存在 {} 字节附加数据",
                    declared_total,
                    file_len,
                    file_len - declared_total
                ),
            });
        }
        declared_total
    };

    let mut cursor = AIFF_FORM_HEADER_LEN;
    let mut chunks = Vec::new();
    let mut chunk_counts: BTreeMap<ChunkId, usize> = BTreeMap::new();
    let mut seen_critical: BTreeSet<ChunkId> = BTreeSet::new();
    let mut aiff_comm: Option<AiffCommInfo> = None;
    let mut aiff_ssnd: Option<AiffSsndInfo> = None;
    let mut aifc_fver_ts: Option<u32> = None;
    let mut odd_chunk_count = 0usize;
    let mut total_padding_bytes = 0u64;
    let mut fp = fnv1a_update(FNV_OFFSET_BASIS, &bytes[..AIFF_FORM_HEADER_LEN as usize]);

    while cursor < parse_end {
        if chunks.len() >= config.max_chunks {
            return Err(ContainerValidationError::ChunkCountLimitExceeded {
                limit: config.max_chunks,
            });
        }
        let remaining = parse_end.checked_sub(cursor).ok_or(
            ContainerValidationError::ChunkHeaderTruncated {
                offset: cursor,
                remaining: 0,
                required: AIFF_CHUNK_HEADER_LEN,
            },
        )?;
        if remaining < AIFF_CHUNK_HEADER_LEN {
            return Err(ContainerValidationError::ChunkHeaderTruncated {
                offset: cursor,
                remaining,
                required: AIFF_CHUNK_HEADER_LEN,
            });
        }

        let header_off_usize = usize::try_from(cursor).map_err(|_| {
            ContainerValidationError::ChunkPayloadOverflow {
                chunk_id: ChunkId::new(*b"????"),
                offset: cursor,
                declared_size: AIFF_CHUNK_HEADER_LEN,
            }
        })?;
        let chunk_id = read_chunk_id(bytes, header_off_usize).ok_or(
            ContainerValidationError::ChunkHeaderTruncated {
                offset: cursor,
                remaining,
                required: AIFF_CHUNK_HEADER_LEN,
            },
        )?;
        if config.require_ascii_chunk_id && !chunk_id.is_printable_ascii() {
            return Err(ContainerValidationError::NonAsciiChunkId {
                chunk_id: chunk_id.as_bytes(),
                offset: cursor,
            });
        }

        let raw_size = read_be_u32(bytes, header_off_usize + 4).ok_or(
            ContainerValidationError::ChunkHeaderTruncated {
                offset: cursor,
                remaining,
                required: AIFF_CHUNK_HEADER_LEN,
            },
        )?;
        let payload_size = u64::from(raw_size);
        let payload_offset = cursor.checked_add(AIFF_CHUNK_HEADER_LEN).ok_or(
            ContainerValidationError::ChunkPayloadOverflow {
                chunk_id,
                offset: cursor,
                declared_size: payload_size,
            },
        )?;
        let payload_end = payload_offset.checked_add(payload_size).ok_or(
            ContainerValidationError::ChunkPayloadOverflow {
                chunk_id,
                offset: cursor,
                declared_size: payload_size,
            },
        )?;
        if payload_end > parse_end {
            return Err(ContainerValidationError::ChunkExceedsFileBounds {
                chunk_id,
                offset: cursor,
                declared_end: payload_end,
                file_len: parse_end,
            });
        }

        let (padded_size, pad_bytes) = even_padded_length(payload_size).ok_or(
            ContainerValidationError::ChunkPayloadOverflow {
                chunk_id,
                offset: cursor,
                declared_size: payload_size,
            },
        )?;
        let next_offset = payload_offset.checked_add(padded_size).ok_or(
            ContainerValidationError::ChunkPayloadOverflow {
                chunk_id,
                offset: cursor,
                declared_size: padded_size,
            },
        )?;
        if pad_bytes == 1 {
            odd_chunk_count += 1;
            total_padding_bytes = total_padding_bytes.saturating_add(1);
            if payload_end >= parse_end {
                return Err(ContainerValidationError::MissingPaddingByte {
                    chunk_id,
                    offset: payload_end,
                });
            }
            let pad_idx = usize::try_from(payload_end).map_err(|_| {
                ContainerValidationError::ChunkPayloadOverflow {
                    chunk_id,
                    offset: cursor,
                    declared_size: padded_size,
                }
            })?;
            let pad_byte =
                *bytes
                    .get(pad_idx)
                    .ok_or(ContainerValidationError::MissingPaddingByte {
                        chunk_id,
                        offset: payload_end,
                    })?;
            if pad_byte != 0 {
                match config.padding_policy {
                    PaddingPolicy::StrictZero => {
                        return Err(ContainerValidationError::NonZeroPaddingByte {
                            chunk_id,
                            offset: payload_end,
                            byte: pad_byte,
                        });
                    }
                    PaddingPolicy::AllowNonZeroWithWarning => {
                        diagnostics.push(ValidationDiagnostic {
                            code: "AIFF_NON_ZERO_PAD",
                            severity: DiagnosticSeverity::Warning,
                            chunk_id: Some(chunk_id),
                            offset: payload_end,
                            message_zh: format!(
                                "块 {} 末尾偶字节填充值非零（0x{:02X}），建议规范为零字节",
                                chunk_id, pad_byte
                            ),
                        });
                    }
                    PaddingPolicy::SkipContentCheck => {}
                }
            }
        }

        if chunk_id.is_aiff_critical() && !seen_critical.insert(chunk_id) {
            return Err(ContainerValidationError::DuplicateCriticalChunk {
                chunk_id,
                offset: cursor,
            });
        }

        let payload_start_usize = usize::try_from(payload_offset).map_err(|_| {
            ContainerValidationError::ChunkPayloadOverflow {
                chunk_id,
                offset: cursor,
                declared_size: payload_size,
            }
        })?;
        let payload_end_usize = usize::try_from(payload_end).map_err(|_| {
            ContainerValidationError::ChunkPayloadOverflow {
                chunk_id,
                offset: cursor,
                declared_size: payload_size,
            }
        })?;
        let payload = &bytes[payload_start_usize..payload_end_usize];

        match &chunk_id.0 {
            b"COMM" => {
                aiff_comm = Some(parse_aiff_comm(payload, format, config)?);
            }
            b"SSND" => {
                if aiff_comm.is_none() {
                    diagnostics.push(ValidationDiagnostic {
                        code: "AIFF_SSND_BEFORE_COMM",
                        severity: DiagnosticSeverity::Warning,
                        chunk_id: Some(chunk_id),
                        offset: cursor,
                        message_zh: String::from(
                            "SSND 音频数据块出现在 COMM 块之前，部分解析器可能无法流式解码",
                        ),
                    });
                }
                aiff_ssnd = Some(parse_aiff_ssnd(payload)?);
            }
            b"FVER" => {
                if payload_size < AIFC_FVER_PAYLOAD_LEN {
                    return Err(ContainerValidationError::InvalidChunkPayloadLength {
                        chunk_id,
                        expected_min: AIFC_FVER_PAYLOAD_LEN,
                        actual: payload_size,
                    });
                }
                let ts = read_be_u32(payload, 0).ok_or(
                    ContainerValidationError::InvalidChunkPayloadLength {
                        chunk_id,
                        expected_min: AIFC_FVER_PAYLOAD_LEN,
                        actual: payload_size,
                    },
                )?;
                aifc_fver_ts = Some(ts);
                if format == ContainerFormat::Aifc && ts != AIFC_STANDARD_TIMESTAMP {
                    diagnostics.push(ValidationDiagnostic {
                        code: "AIFC_FVER_TIMESTAMP",
                        severity: DiagnosticSeverity::Warning,
                        chunk_id: Some(chunk_id),
                        offset: cursor,
                        message_zh: format!(
                            "AIFC FVER 时间戳为 0x{:08X}，与标准值 0x{:08X} 不同",
                            ts, AIFC_STANDARD_TIMESTAMP
                        ),
                    });
                }
            }
            _ => {}
        }

        fp = fnv1a_update(fp, &chunk_id.0);
        fp = fnv1a_update(fp, &raw_size.to_be_bytes());
        *chunk_counts.entry(chunk_id).or_insert(0) += 1;

        chunks.push(ChunkRecord {
            index: chunks.len(),
            chunk_id,
            header_offset: cursor,
            payload_offset,
            payload_size,
            signed_size: None,
            unknown_length: false,
            padding_bytes: pad_bytes,
            next_offset,
        });
        cursor = next_offset;
    }

    let comm_id = ChunkId::new(*b"COMM");
    if !seen_critical.contains(&comm_id) {
        return Err(ContainerValidationError::MissingRequiredChunk { chunk_id: comm_id });
    }
    if format == ContainerFormat::Aifc {
        let fver_id = ChunkId::new(*b"FVER");
        if !seen_critical.contains(&fver_id) {
            return Err(ContainerValidationError::MissingRequiredChunk { chunk_id: fver_id });
        }
    }
    if let Some(comm) = &aiff_comm {
        let ssnd_id = ChunkId::new(*b"SSND");
        if comm.num_sample_frames > 0 && !seen_critical.contains(&ssnd_id) {
            return Err(ContainerValidationError::MissingRequiredChunk { chunk_id: ssnd_id });
        }
    }

    Ok(ContainerValidationReport {
        format,
        byte_order: ByteOrder::BigEndian,
        file_len,
        declared_container_bytes: Some(declared_total),
        caf_version: None,
        caf_flags: None,
        aifc_format_version_timestamp: aifc_fver_ts,
        aiff_comm,
        aiff_ssnd,
        caf_desc: None,
        caf_data: None,
        chunks,
        chunk_counts,
        seen_critical_chunks: seen_critical,
        odd_chunk_count,
        total_padding_bytes,
        has_64bit_unknown_length_data: false,
        fingerprint_fnv64: fp,
        diagnostics,
    })
}

fn parse_caf_desc(
    payload: &[u8],
    config: &ValidatorConfig,
) -> Result<CafDescInfo, ContainerValidationError> {
    let desc_id = ChunkId::new(*b"desc");
    let actual_len = payload.len() as u64;
    if actual_len != CAF_DESC_PAYLOAD_LEN {
        return Err(ContainerValidationError::InvalidChunkPayloadLength {
            chunk_id: desc_id,
            expected_min: CAF_DESC_PAYLOAD_LEN,
            actual: actual_len,
        });
    }

    let sample_rate_hz =
        read_be_f64(payload, 0).ok_or(ContainerValidationError::InvalidCafDescLayout {
            detail: "无法读取采样率字段",
        })?;
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(ContainerValidationError::InvalidCafDescLayout {
            detail: "CAF 采样率必须为正有限值",
        });
    }
    if sample_rate_hz < config.min_sample_rate_hz || sample_rate_hz > config.max_sample_rate_hz {
        return Err(ContainerValidationError::SampleRateOutOfRange {
            sample_rate_hz: format!("{:.3}", sample_rate_hz),
        });
    }

    let format_id =
        read_chunk_id(payload, 8).ok_or(ContainerValidationError::InvalidCafDescLayout {
            detail: "无法读取格式标识字段",
        })?;
    let format_flags =
        read_be_u32(payload, 12).ok_or(ContainerValidationError::InvalidCafDescLayout {
            detail: "无法读取格式标志字段",
        })?;
    let bytes_per_packet =
        read_be_u32(payload, 16).ok_or(ContainerValidationError::InvalidCafDescLayout {
            detail: "无法读取每包字节数字段",
        })?;
    let frames_per_packet =
        read_be_u32(payload, 20).ok_or(ContainerValidationError::InvalidCafDescLayout {
            detail: "无法读取每包帧数字段",
        })?;
    let channels_per_frame =
        read_be_u32(payload, 24).ok_or(ContainerValidationError::InvalidCafDescLayout {
            detail: "无法读取声道数字段",
        })?;
    let bits_per_channel =
        read_be_u32(payload, 28).ok_or(ContainerValidationError::InvalidCafDescLayout {
            detail: "无法读取位深字段",
        })?;

    if channels_per_frame == 0 {
        return Err(ContainerValidationError::InvalidChannelCount { channels: 0 });
    }
    if &format_id.0 == b"lpcm" {
        if bits_per_channel == 0 || bits_per_channel > 64 {
            return Err(ContainerValidationError::InvalidSampleBitDepth {
                bits: bits_per_channel,
            });
        }
        if frames_per_packet != 1 {
            return Err(ContainerValidationError::InvalidCafDescLayout {
                detail: "线性 PCM 的 framesPerPacket 必须为 1",
            });
        }
        if bytes_per_packet == 0 {
            return Err(ContainerValidationError::InvalidCafDescLayout {
                detail: "线性 PCM 的 bytesPerPacket 不能为 0",
            });
        }
    }

    Ok(CafDescInfo {
        sample_rate_hz,
        format_id,
        format_flags,
        bytes_per_packet,
        frames_per_packet,
        channels_per_frame,
        bits_per_channel,
    })
}

fn validate_caf(
    bytes: &[u8],
    config: &ValidatorConfig,
) -> Result<ContainerValidationReport, ContainerValidationError> {
    let file_len = bytes.len() as u64;
    if file_len < CAF_FILE_HEADER_LEN {
        return Err(ContainerValidationError::InputTooShort {
            expected: CAF_FILE_HEADER_LEN,
            actual: file_len,
        });
    }

    let caf_version = read_be_u16(bytes, 4).ok_or(ContainerValidationError::InputTooShort {
        expected: CAF_FILE_HEADER_LEN,
        actual: file_len,
    })?;
    if caf_version != CAF_SUPPORTED_VERSION {
        return Err(ContainerValidationError::UnsupportedCafVersion {
            version: caf_version,
        });
    }

    let caf_flags = u32::from(read_be_u16(bytes, 6).ok_or(
        ContainerValidationError::InputTooShort {
            expected: CAF_FILE_HEADER_LEN,
            actual: file_len,
        },
    )?);
    if caf_flags != CAF_SUPPORTED_FLAGS {
        return Err(ContainerValidationError::UnsupportedCafFlags { flags: caf_flags });
    }

    let mut cursor = CAF_FILE_HEADER_LEN;
    let mut chunks = Vec::new();
    let mut chunk_counts: BTreeMap<ChunkId, usize> = BTreeMap::new();
    let mut seen_critical: BTreeSet<ChunkId> = BTreeSet::new();
    let mut caf_desc: Option<CafDescInfo> = None;
    let mut caf_data: Option<CafDataInfo> = None;
    let mut has_unknown_data = false;
    let mut diagnostics = Vec::new();
    let mut fp = fnv1a_update(FNV_OFFSET_BASIS, &bytes[..CAF_FILE_HEADER_LEN as usize]);

    while cursor < file_len {
        if chunks.len() >= config.max_chunks {
            return Err(ContainerValidationError::ChunkCountLimitExceeded {
                limit: config.max_chunks,
            });
        }
        if has_unknown_data {
            let chunk_id = match read_chunk_id(bytes, cursor as usize) {
                Some(id) => id,
                None => ChunkId::new(*b"????"),
            };
            return Err(ContainerValidationError::CafUnknownLengthNotFinal {
                chunk_id,
                offset: cursor,
            });
        }

        let remaining =
            file_len
                .checked_sub(cursor)
                .ok_or(ContainerValidationError::ChunkHeaderTruncated {
                    offset: cursor,
                    remaining: 0,
                    required: CAF_CHUNK_HEADER_LEN,
                })?;
        if remaining < CAF_CHUNK_HEADER_LEN {
            return Err(ContainerValidationError::ChunkHeaderTruncated {
                offset: cursor,
                remaining,
                required: CAF_CHUNK_HEADER_LEN,
            });
        }

        let header_off_usize = usize::try_from(cursor).map_err(|_| {
            ContainerValidationError::ChunkPayloadOverflow {
                chunk_id: ChunkId::new(*b"????"),
                offset: cursor,
                declared_size: CAF_CHUNK_HEADER_LEN,
            }
        })?;
        let chunk_id = read_chunk_id(bytes, header_off_usize).ok_or(
            ContainerValidationError::ChunkHeaderTruncated {
                offset: cursor,
                remaining,
                required: CAF_CHUNK_HEADER_LEN,
            },
        )?;
        if config.require_ascii_chunk_id && !chunk_id.is_printable_ascii() {
            return Err(ContainerValidationError::NonAsciiChunkId {
                chunk_id: chunk_id.as_bytes(),
                offset: cursor,
            });
        }

        let signed_size = read_be_i64(bytes, header_off_usize + 4).ok_or(
            ContainerValidationError::ChunkHeaderTruncated {
                offset: cursor,
                remaining,
                required: CAF_CHUNK_HEADER_LEN,
            },
        )?;
        let payload_offset = cursor.checked_add(CAF_CHUNK_HEADER_LEN).ok_or(
            ContainerValidationError::ChunkPayloadOverflow {
                chunk_id,
                offset: cursor,
                declared_size: CAF_CHUNK_HEADER_LEN,
            },
        )?;

        let (payload_size, unknown_length) = if signed_size < 0 {
            if signed_size == CAF_UNKNOWN_DATA_SIZE && &chunk_id.0 == b"data" {
                if !config.allow_caf_unknown_data_length {
                    return Err(ContainerValidationError::CafUnknownLengthNotAllowed {
                        chunk_id,
                        offset: cursor,
                    });
                }
                let avail = file_len.checked_sub(payload_offset).ok_or(
                    ContainerValidationError::ChunkExceedsFileBounds {
                        chunk_id,
                        offset: cursor,
                        declared_end: payload_offset,
                        file_len,
                    },
                )?;
                has_unknown_data = true;
                diagnostics.push(ValidationDiagnostic {
                    code: "CAF_UNKNOWN_DATA_LEN",
                    severity: DiagnosticSeverity::Info,
                    chunk_id: Some(chunk_id),
                    offset: cursor,
                    message_zh: format!(
                        "CAF data 块使用 64 位未知长度标记（-1），已按文件末尾解析为 {} 字节",
                        avail
                    ),
                });
                (avail, true)
            } else if signed_size == CAF_UNKNOWN_DATA_SIZE {
                return Err(ContainerValidationError::CafUnknownLengthNotAllowed {
                    chunk_id,
                    offset: cursor,
                });
            } else {
                return Err(ContainerValidationError::InvalidCafNegativeSize {
                    chunk_id,
                    offset: cursor,
                    signed_size,
                });
            }
        } else {
            (signed_size as u64, false)
        };

        let payload_end = payload_offset.checked_add(payload_size).ok_or(
            ContainerValidationError::ChunkPayloadOverflow {
                chunk_id,
                offset: cursor,
                declared_size: payload_size,
            },
        )?;
        if payload_end > file_len {
            return Err(ContainerValidationError::ChunkExceedsFileBounds {
                chunk_id,
                offset: cursor,
                declared_end: payload_end,
                file_len,
            });
        }

        if chunk_id.is_caf_critical() && !seen_critical.insert(chunk_id) {
            return Err(ContainerValidationError::DuplicateCriticalChunk {
                chunk_id,
                offset: cursor,
            });
        }

        let payload_start_usize = usize::try_from(payload_offset).map_err(|_| {
            ContainerValidationError::ChunkPayloadOverflow {
                chunk_id,
                offset: cursor,
                declared_size: payload_size,
            }
        })?;
        let payload_end_usize = usize::try_from(payload_end).map_err(|_| {
            ContainerValidationError::ChunkPayloadOverflow {
                chunk_id,
                offset: cursor,
                declared_size: payload_size,
            }
        })?;
        let payload = &bytes[payload_start_usize..payload_end_usize];

        match &chunk_id.0 {
            b"desc" => {
                caf_desc = Some(parse_caf_desc(payload, config)?);
            }
            b"data" => {
                if payload_size < 4 {
                    return Err(ContainerValidationError::InvalidChunkPayloadLength {
                        chunk_id,
                        expected_min: 4,
                        actual: payload_size,
                    });
                }
                if caf_desc.is_none() {
                    diagnostics.push(ValidationDiagnostic {
                        code: "CAF_DATA_BEFORE_DESC",
                        severity: DiagnosticSeverity::Warning,
                        chunk_id: Some(chunk_id),
                        offset: cursor,
                        message_zh: String::from(
                            "CAF data 块出现在 desc 描述块之前，建议将 desc 置于文件首块",
                        ),
                    });
                }
                let edit_count = read_be_u32(payload, 0).ok_or(
                    ContainerValidationError::InvalidChunkPayloadLength {
                        chunk_id,
                        expected_min: 4,
                        actual: payload_size,
                    },
                )?;
                let resolved_audio_bytes = payload_size.saturating_sub(4);
                caf_data = Some(CafDataInfo {
                    edit_count,
                    declared_size: signed_size,
                    unknown_length,
                    resolved_audio_bytes,
                });
            }
            _ => {}
        }

        fp = fnv1a_update(fp, &chunk_id.0);
        fp = fnv1a_update(fp, &signed_size.to_be_bytes());
        *chunk_counts.entry(chunk_id).or_insert(0) += 1;

        chunks.push(ChunkRecord {
            index: chunks.len(),
            chunk_id,
            header_offset: cursor,
            payload_offset,
            payload_size,
            signed_size: Some(signed_size),
            unknown_length,
            padding_bytes: 0,
            next_offset: payload_end,
        });
        cursor = payload_end;
    }

    let desc_id = ChunkId::new(*b"desc");
    if !seen_critical.contains(&desc_id) {
        return Err(ContainerValidationError::MissingRequiredChunk { chunk_id: desc_id });
    }
    let data_id = ChunkId::new(*b"data");
    if !seen_critical.contains(&data_id) {
        return Err(ContainerValidationError::MissingRequiredChunk { chunk_id: data_id });
    }

    Ok(ContainerValidationReport {
        format: ContainerFormat::Caf,
        byte_order: ByteOrder::BigEndian,
        file_len,
        declared_container_bytes: None,
        caf_version: Some(caf_version),
        caf_flags: Some(caf_flags),
        aifc_format_version_timestamp: None,
        aiff_comm: None,
        aiff_ssnd: None,
        caf_desc,
        caf_data,
        chunks,
        chunk_counts,
        seen_critical_chunks: seen_critical,
        odd_chunk_count: 0,
        total_padding_bytes: 0,
        has_64bit_unknown_length_data: has_unknown_data,
        fingerprint_fnv64: fp,
        diagnostics,
    })
}

pub fn check_caf_64bit_span(
    header_offset: u64,
    signed_size: i64,
    chunk_id: ChunkId,
    file_len: u64,
    allow_unknown_data: bool,
) -> Result<(u64, bool), ContainerValidationError> {
    let payload_offset = header_offset.checked_add(CAF_CHUNK_HEADER_LEN).ok_or(
        ContainerValidationError::ChunkPayloadOverflow {
            chunk_id,
            offset: header_offset,
            declared_size: CAF_CHUNK_HEADER_LEN,
        },
    )?;

    if signed_size < 0 {
        if signed_size == CAF_UNKNOWN_DATA_SIZE && &chunk_id.0 == b"data" {
            if !allow_unknown_data {
                return Err(ContainerValidationError::CafUnknownLengthNotAllowed {
                    chunk_id,
                    offset: header_offset,
                });
            }
            if payload_offset > file_len {
                return Err(ContainerValidationError::ChunkExceedsFileBounds {
                    chunk_id,
                    offset: header_offset,
                    declared_end: payload_offset,
                    file_len,
                });
            }
            return Ok((file_len - payload_offset, true));
        }
        if signed_size == CAF_UNKNOWN_DATA_SIZE {
            return Err(ContainerValidationError::CafUnknownLengthNotAllowed {
                chunk_id,
                offset: header_offset,
            });
        }
        return Err(ContainerValidationError::InvalidCafNegativeSize {
            chunk_id,
            offset: header_offset,
            signed_size,
        });
    }

    let size_u64 = signed_size as u64;
    let end = payload_offset.checked_add(size_u64).ok_or(
        ContainerValidationError::ChunkPayloadOverflow {
            chunk_id,
            offset: header_offset,
            declared_size: size_u64,
        },
    )?;
    if end > file_len {
        return Err(ContainerValidationError::ChunkExceedsFileBounds {
            chunk_id,
            offset: header_offset,
            declared_end: end,
            file_len,
        });
    }
    Ok((size_u64, false))
}

#[cfg(test)]
mod tests;
