use core::error::Error;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FORM_MAGIC: [u8; 4] = *b"FORM";
const AIFF_MAGIC: [u8; 4] = *b"AIFF";
const AIFC_MAGIC: [u8; 4] = *b"AIFC";
const COMM_MAGIC: [u8; 4] = *b"COMM";
const SSND_MAGIC: [u8; 4] = *b"SSND";
const FVER_MAGIC: [u8; 4] = *b"FVER";
const NONE_MAGIC: [u8; 4] = *b"NONE";
const SOWT_MAGIC: [u8; 4] = *b"sowt";
const FL32_LOWER_MAGIC: [u8; 4] = *b"fl32";
const FL32_UPPER_MAGIC: [u8; 4] = *b"FL32";
const FL64_LOWER_MAGIC: [u8; 4] = *b"fl64";
const FL64_UPPER_MAGIC: [u8; 4] = *b"FL64";
const AIFC_STANDARD_FVER_TIMESTAMP: u32 = 0xA280_5140;
const EXTENDED80_EXP_BIAS: i32 = 16383;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct FourCc(pub [u8; 4]);

impl FourCc {
    pub fn form() -> Self {
        Self(FORM_MAGIC)
    }

    pub fn aiff() -> Self {
        Self(AIFF_MAGIC)
    }

    pub fn aifc() -> Self {
        Self(AIFC_MAGIC)
    }

    pub fn comm() -> Self {
        Self(COMM_MAGIC)
    }

    pub fn ssnd() -> Self {
        Self(SSND_MAGIC)
    }

    pub fn fver() -> Self {
        Self(FVER_MAGIC)
    }

    pub fn none() -> Self {
        Self(NONE_MAGIC)
    }

    pub fn from_bytes(bytes: [u8; 4]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 4] {
        &self.0
    }

    pub fn is_printable_ascii(&self) -> bool {
        self.0.iter().all(|b| (0x20..=0x7E).contains(b))
    }

    pub fn display_ascii(&self) -> String {
        let mut out = String::with_capacity(4);
        for b in self.0 {
            if (0x20..=0x7E).contains(&b) {
                out.push(b as char);
            } else {
                out.push('?');
            }
        }
        out
    }
}

impl fmt::Display for FourCc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_ascii())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AiffFormKind {
    Aiff,
    Aifc,
}

impl AiffFormKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Aiff => "标准 AIFF 容器",
            Self::Aifc => "扩展 AIFF-C 容器",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AiffCompressionKind {
    None,
    LittleEndianPcm,
    Float32,
    Float64,
    Other(FourCc),
}

impl AiffCompressionKind {
    pub fn from_fourcc(cc: FourCc) -> Self {
        if cc.0 == NONE_MAGIC {
            Self::None
        } else if cc.0 == SOWT_MAGIC {
            Self::LittleEndianPcm
        } else if cc.0 == FL32_LOWER_MAGIC || cc.0 == FL32_UPPER_MAGIC {
            Self::Float32
        } else if cc.0 == FL64_LOWER_MAGIC || cc.0 == FL64_UPPER_MAGIC {
            Self::Float64
        } else {
            Self::Other(cc)
        }
    }

    pub fn fourcc(&self) -> FourCc {
        match self {
            Self::None => FourCc(NONE_MAGIC),
            Self::LittleEndianPcm => FourCc(SOWT_MAGIC),
            Self::Float32 => FourCc(FL32_LOWER_MAGIC),
            Self::Float64 => FourCc(FL64_LOWER_MAGIC),
            Self::Other(cc) => *cc,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Extended80Class {
    Zero,
    Normal,
    Subnormal,
    Unnormal,
    Infinity,
    NaN,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Extended80 {
    pub raw: [u8; 10],
    pub sign: bool,
    pub exponent: u16,
    pub mantissa: u64,
}

impl Extended80 {
    pub fn from_be_bytes(bytes: [u8; 10]) -> Self {
        let sign_exp = u16::from_be_bytes([bytes[0], bytes[1]]);
        let sign = (sign_exp & 0x8000) != 0;
        let exponent = sign_exp & 0x7FFF;
        let mantissa = u64::from_be_bytes([
            bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9],
        ]);
        Self {
            raw: bytes,
            sign,
            exponent,
            mantissa,
        }
    }

    pub fn to_be_bytes(&self) -> [u8; 10] {
        self.raw
    }

    pub fn classify(&self) -> Extended80Class {
        let j_bit = (self.mantissa & (1_u64 << 63)) != 0;
        if self.exponent == 0x7FFF {
            if (self.mantissa & !(1_u64 << 63)) == 0 {
                Extended80Class::Infinity
            } else {
                Extended80Class::NaN
            }
        } else if self.exponent == 0 {
            if self.mantissa == 0 {
                Extended80Class::Zero
            } else if j_bit {
                Extended80Class::Unnormal
            } else {
                Extended80Class::Subnormal
            }
        } else if j_bit {
            Extended80Class::Normal
        } else {
            Extended80Class::Unnormal
        }
    }

    pub fn to_f64_lossy(&self) -> f64 {
        let class = self.classify();
        let sign_val = if self.sign { -1.0_f64 } else { 1.0_f64 };
        match class {
            Extended80Class::Zero => 0.0_f64 * sign_val,
            Extended80Class::Infinity => f64::INFINITY * sign_val,
            Extended80Class::NaN => f64::NAN,
            Extended80Class::Normal | Extended80Class::Unnormal | Extended80Class::Subnormal => {
                let effective_exp = if self.exponent == 0 {
                    1 - EXTENDED80_EXP_BIAS - 63
                } else {
                    i32::from(self.exponent) - EXTENDED80_EXP_BIAS - 63
                };
                let mant = self.mantissa as f64;
                let scaled = ldexp_f64(mant, effective_exp);
                scaled * sign_val
            }
        }
    }
}

fn ldexp_f64(mut value: f64, mut exp: i32) -> f64 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    while exp > 0 {
        let step = exp.min(60);
        value *= (1_u64 << step) as f64;
        exp -= step;
    }
    while exp < 0 {
        let step = (-exp).min(60);
        value /= (1_u64 << step) as f64;
        exp += step;
    }
    value
}

pub fn encode_extended80_from_f64(value: f64) -> Result<[u8; 10], AiffChunkSpecError> {
    if value.is_nan() {
        return Err(AiffChunkSpecError::SampleRateNaN);
    }
    if value.is_infinite() {
        return Err(AiffChunkSpecError::SampleRateInfinite);
    }
    if value < 0.0 {
        return Err(AiffChunkSpecError::SampleRateNegative { value });
    }
    if value == 0.0 {
        return Ok([0_u8; 10]);
    }
    let bits = value.to_bits();
    let f64_exp = ((bits >> 52) & 0x7FF) as i32;
    let f64_frac = bits & ((1_u64 << 52) - 1);
    let (mut exp, mut mantissa) = if f64_exp == 0 {
        let mut frac = f64_frac;
        let mut shift = 0_i32;
        while (frac & (1_u64 << 52)) == 0 && frac != 0 {
            frac <<= 1;
            shift += 1;
        }
        let e = 1 - 1023 - shift;
        (e, frac << 11)
    } else {
        let e = f64_exp - 1023;
        (e, (1_u64 << 63) | (f64_frac << 11))
    };
    exp += EXTENDED80_EXP_BIAS;
    if exp <= 0 {
        return Err(AiffChunkSpecError::SampleRateSubnormal);
    }
    if exp >= 0x7FFF {
        return Err(AiffChunkSpecError::SampleRateInfinite);
    }
    let sign_exp = (exp as u16) & 0x7FFF;
    let se_bytes = sign_exp.to_be_bytes();
    mantissa |= 1_u64 << 63;
    let m_bytes = mantissa.to_be_bytes();
    Ok([
        se_bytes[0],
        se_bytes[1],
        m_bytes[0],
        m_bytes[1],
        m_bytes[2],
        m_bytes[3],
        m_bytes[4],
        m_bytes[5],
        m_bytes[6],
        m_bytes[7],
    ])
}

#[derive(Clone, PartialEq, Debug)]
pub struct AiffValidationPolicy {
    pub min_sample_rate_hz: f64,
    pub max_sample_rate_hz: f64,
    pub max_channels: u16,
    pub max_sample_size_bits: u16,
    pub max_pstring_len: usize,
    pub max_chunks: usize,
    pub allow_zero_frames: bool,
    pub require_fver_for_aifc: bool,
    pub require_standard_fver_timestamp: bool,
    pub require_frame_aligned_offset: bool,
    pub require_block_size_alignment: bool,
    pub allow_trailing_ssnd_bytes: bool,
    pub require_even_padding_byte: bool,
    pub reject_non_printable_fourcc: bool,
    pub reject_unknown_aifc_compression: bool,
}

impl Default for AiffValidationPolicy {
    fn default() -> Self {
        Self {
            min_sample_rate_hz: 1_000.0,
            max_sample_rate_hz: 768_000.0,
            max_channels: 128,
            max_sample_size_bits: 64,
            max_pstring_len: 255,
            max_chunks: 4_096,
            allow_zero_frames: false,
            require_fver_for_aifc: true,
            require_standard_fver_timestamp: false,
            require_frame_aligned_offset: true,
            require_block_size_alignment: true,
            allow_trailing_ssnd_bytes: false,
            require_even_padding_byte: true,
            reject_non_printable_fourcc: true,
            reject_unknown_aifc_compression: false,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct AiffCommChunk {
    pub chunk_offset: usize,
    pub chunk_size: u32,
    pub num_channels: u16,
    pub num_sample_frames: u32,
    pub sample_size_bits: u16,
    pub sample_byte_width: u16,
    pub frame_byte_width: u32,
    pub sample_rate_raw: [u8; 10],
    pub sample_rate_hz: f64,
    pub compression: Option<AiffCompressionKind>,
    pub compression_name: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AiffSsndChunk {
    pub chunk_offset: usize,
    pub chunk_size: u32,
    pub offset: u32,
    pub block_size: u32,
    pub payload_file_offset: usize,
    pub usable_payload_bytes: usize,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SsndAlignmentReport {
    pub payload_file_offset: usize,
    pub offset_mod_frame: u64,
    pub offset_mod_block: Option<u64>,
    pub file_offset_align_2: bool,
    pub file_offset_align_4: bool,
    pub file_offset_align_8: bool,
    pub file_offset_align_16: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct AiffValidationReport {
    pub form_kind: AiffFormKind,
    pub form_size: u32,
    pub comm: AiffCommChunk,
    pub ssnd: AiffSsndChunk,
    pub fver_timestamp: Option<u32>,
    pub chunk_counts: BTreeMap<FourCc, usize>,
    pub seen_chunks: BTreeSet<FourCc>,
    pub expected_audio_bytes: u64,
    pub actual_audio_bytes: u64,
    pub duration_seconds: f64,
    pub alignment: SsndAlignmentReport,
    pub warnings_zh: Vec<String>,
}

impl AiffValidationReport {
    pub fn summary_digest_hex(&self) -> String {
        let mut h = FNV1A_OFFSET_BASIS;
        fnv_update(&mut h, self.form_kind.label_zh().as_bytes());
        fnv_update(&mut h, &self.form_size.to_be_bytes());
        fnv_update(&mut h, &self.comm.num_channels.to_be_bytes());
        fnv_update(&mut h, &self.comm.num_sample_frames.to_be_bytes());
        fnv_update(&mut h, &self.comm.sample_size_bits.to_be_bytes());
        fnv_update(&mut h, &self.comm.sample_rate_raw);
        fnv_update(&mut h, &self.ssnd.offset.to_be_bytes());
        fnv_update(&mut h, &self.ssnd.block_size.to_be_bytes());
        fnv_update(&mut h, &self.expected_audio_bytes.to_be_bytes());
        for (cc, count) in &self.chunk_counts {
            fnv_update(&mut h, cc.as_bytes());
            fnv_update(&mut h, &(*count as u64).to_be_bytes());
        }
        format!("{h:016x}")
    }
}

fn fnv_update(state: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *state ^= u64::from(b);
        *state = state.wrapping_mul(FNV1A_PRIME);
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum AiffChunkSpecError {
    FileTooShort {
        actual: usize,
        minimum: usize,
    },
    InvalidFormMagic {
        found: FourCc,
    },
    UnsupportedFormType {
        found: FourCc,
    },
    FormSizeTooSmall {
        form_size: u32,
    },
    FormSizeMismatch {
        declared_total: u64,
        actual_total: usize,
    },
    NonPrintableChunkId {
        offset: usize,
        found: FourCc,
    },
    ChunkHeaderTruncated {
        offset: usize,
    },
    ChunkLengthOverflow {
        offset: usize,
        id: FourCc,
        size: u32,
    },
    ChunkOutOfBounds {
        offset: usize,
        id: FourCc,
        end: u64,
        limit: usize,
    },
    MissingEvenPaddingByte {
        offset: usize,
        id: FourCc,
    },
    TooManyChunks {
        limit: usize,
    },
    DuplicateCommChunk {
        offset: usize,
    },
    DuplicateSsndChunk {
        offset: usize,
    },
    DuplicateFverChunk {
        offset: usize,
    },
    MissingCommChunk,
    MissingSsndChunk,
    MissingFverChunk,
    InvalidFverSize {
        size: u32,
    },
    NonStandardFverTimestamp {
        found: u32,
        expected: u32,
    },
    InvalidCommSize {
        form_kind: AiffFormKind,
        actual: u32,
        minimum: u32,
    },
    InvalidChannelCount {
        channels: u16,
        max_channels: u16,
    },
    ZeroSampleFramesNotAllowed,
    InvalidSampleBitDepth {
        bits: u16,
        max_bits: u16,
    },
    SampleRateZero,
    SampleRateNegative {
        value: f64,
    },
    SampleRateSubnormal,
    SampleRateUnnormal,
    SampleRateInfinite,
    SampleRateNaN,
    SampleRateOutOfRange {
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidPstringBounds {
        declared_len: usize,
        available: usize,
    },
    PstringTooLong {
        len: usize,
        max_len: usize,
    },
    PstringInvalidUtf8,
    CompressionBitDepthMismatch {
        compression: FourCc,
        expected_bits: u16,
        actual_bits: u16,
    },
    UnknownAifcCompression {
        compression: FourCc,
    },
    InvalidSsndSize {
        actual: u32,
    },
    SsndOffsetExceedsData {
        offset: u32,
        data_bytes: usize,
    },
    SsndOffsetNotFrameAligned {
        offset: u32,
        frame_byte_width: u32,
    },
    SsndOffsetNotBlockAligned {
        offset: u32,
        block_size: u32,
    },
    SsndBlockSizeNotFrameMultiple {
        block_size: u32,
        frame_byte_width: u32,
    },
    AudioSizeOverflow,
    SsndPayloadTruncated {
        expected: u64,
        actual: u64,
    },
    SsndTrailingBytesNotAllowed {
        expected: u64,
        actual: u64,
    },
    CommBeforeSsndCheckRequired,
    InvalidPolicy {
        reason_zh: String,
    },
}

impl AiffChunkSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::FileTooShort { actual, minimum } => {
                format!("AIFF 文件长度不足：实际 {actual} 字节，至少需要 {minimum} 字节")
            }
            Self::InvalidFormMagic { found } => {
                format!("容器魔数不是 FORM：实际读到 {found}")
            }
            Self::UnsupportedFormType { found } => {
                format!("不支持的 FORM 类型：实际读到 {found}，仅支持 AIFF 或 AIFC")
            }
            Self::FormSizeTooSmall { form_size } => {
                format!("FORM 块声明长度过小：{form_size} 字节，至少需要 4 字节")
            }
            Self::FormSizeMismatch {
                declared_total,
                actual_total,
            } => {
                format!(
                    "FORM 声明总长度与文件不符：声明 {declared_total} 字节，实际 {actual_total} 字节"
                )
            }
            Self::NonPrintableChunkId { offset, found } => {
                format!("偏移 {offset} 处的块标识包含非可打印 ASCII 字符：{found}")
            }
            Self::ChunkHeaderTruncated { offset } => {
                format!("偏移 {offset} 处的块头被截断，不足 8 字节")
            }
            Self::ChunkLengthOverflow { offset, id, size } => {
                format!("偏移 {offset} 处的块 {id} 长度 {size} 计算发生溢出")
            }
            Self::ChunkOutOfBounds {
                offset,
                id,
                end,
                limit,
            } => {
                format!("偏移 {offset} 处的块 {id} 越界：结束位置 {end} 超过容器边界 {limit}")
            }
            Self::MissingEvenPaddingByte { offset, id } => {
                format!("偏移 {offset} 处的奇数长度块 {id} 缺少偶数字节对齐填充")
            }
            Self::TooManyChunks { limit } => {
                format!("容器块数量超过上限 {limit}")
            }
            Self::DuplicateCommChunk { offset } => {
                format!("偏移 {offset} 处出现重复的 COMM 块")
            }
            Self::DuplicateSsndChunk { offset } => {
                format!("偏移 {offset} 处出现重复的 SSND 块")
            }
            Self::DuplicateFverChunk { offset } => {
                format!("偏移 {offset} 处出现重复的 FVER 块")
            }
            Self::MissingCommChunk => "容器缺少必需的 COMM 块".to_string(),
            Self::MissingSsndChunk => "容器缺少必需的 SSND 块".to_string(),
            Self::MissingFverChunk => "AIFF-C 容器缺少必需的 FVER 格式版本块".to_string(),
            Self::InvalidFverSize { size } => {
                format!("FVER 块长度非法：实际 {size} 字节，必须为 4 字节")
            }
            Self::NonStandardFverTimestamp { found, expected } => {
                format!("FVER 时间戳非标准值：实际 0x{found:08x}，期望 0x{expected:08x}")
            }
            Self::InvalidCommSize {
                form_kind,
                actual,
                minimum,
            } => {
                format!(
                    "{}的 COMM 块长度不足：实际 {actual} 字节，至少需要 {minimum} 字节",
                    form_kind.label_zh()
                )
            }
            Self::InvalidChannelCount {
                channels,
                max_channels,
            } => {
                format!("声道数非法：实际 {channels}，允许范围为 1..={max_channels}")
            }
            Self::ZeroSampleFramesNotAllowed => "采样帧数为 0，当前策略不允许空音频".to_string(),
            Self::InvalidSampleBitDepth { bits, max_bits } => {
                format!("采样位深非法：实际 {bits} 位，允许范围为 1..={max_bits}")
            }
            Self::SampleRateZero => "80 位扩展精度采样率编码为零".to_string(),
            Self::SampleRateNegative { value } => {
                format!("80 位扩展精度采样率为负数：{value}")
            }
            Self::SampleRateSubnormal => "80 位扩展精度采样率为非规格化数，拒绝解析".to_string(),
            Self::SampleRateUnnormal => {
                "80 位扩展精度采样率整数位 J-bit 异常（非正常编码）".to_string()
            }
            Self::SampleRateInfinite => "80 位扩展精度采样率为无穷大".to_string(),
            Self::SampleRateNaN => "80 位扩展精度采样率为非数值 NaN".to_string(),
            Self::SampleRateOutOfRange { value, min, max } => {
                format!("采样率 {value} Hz 超出允许范围 [{min}, {max}] Hz")
            }
            Self::InvalidPstringBounds {
                declared_len,
                available,
            } => {
                format!(
                    "AIFF-C 压缩名称 Pascal 字符串越界：声明 {declared_len} 字节，可用 {available} 字节"
                )
            }
            Self::PstringTooLong { len, max_len } => {
                format!("AIFF-C 压缩名称长度 {len} 超过上限 {max_len}")
            }
            Self::PstringInvalidUtf8 => "AIFF-C 压缩名称不是合法的 UTF-8 字符串".to_string(),
            Self::CompressionBitDepthMismatch {
                compression,
                expected_bits,
                actual_bits,
            } => {
                format!(
                    "AIFF-C 压缩类型 {compression} 要求位深 {expected_bits}，实际为 {actual_bits}"
                )
            }
            Self::UnknownAifcCompression { compression } => {
                format!("AIFF-C 压缩类型 {compression} 未被当前策略允许")
            }
            Self::InvalidSsndSize { actual } => {
                format!("SSND 块长度不足：实际 {actual} 字节，至少需要 8 字节")
            }
            Self::SsndOffsetExceedsData { offset, data_bytes } => {
                format!("SSND offset（{offset} 字节）超出可用音频数据区（{data_bytes} 字节）")
            }
            Self::SsndOffsetNotFrameAligned {
                offset,
                frame_byte_width,
            } => {
                format!("SSND offset（{offset} 字节）未按帧字节宽度 {frame_byte_width} 对齐")
            }
            Self::SsndOffsetNotBlockAligned { offset, block_size } => {
                format!("SSND offset（{offset} 字节）未按块大小 {block_size} 对齐")
            }
            Self::SsndBlockSizeNotFrameMultiple {
                block_size,
                frame_byte_width,
            } => {
                format!(
                    "SSND block_size（{block_size} 字节）不是帧字节宽度 {frame_byte_width} 的整数倍"
                )
            }
            Self::AudioSizeOverflow => "计算预期音频负载字节数时发生算术溢出".to_string(),
            Self::SsndPayloadTruncated { expected, actual } => {
                format!("SSND 音频数据被截断：预期 {expected} 字节，实际仅 {actual} 字节")
            }
            Self::SsndTrailingBytesNotAllowed { expected, actual } => {
                format!("SSND 音频数据包含多余尾随字节：预期 {expected} 字节，实际 {actual} 字节")
            }
            Self::CommBeforeSsndCheckRequired => {
                "校验 SSND 之前必须先解析有效的 COMM 块".to_string()
            }
            Self::InvalidPolicy { reason_zh } => format!("校验策略配置非法：{reason_zh}"),
        }
    }
}

impl fmt::Display for AiffChunkSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for AiffChunkSpecError {}

pub fn padded_chunk_len(raw_len: usize) -> Option<usize> {
    if raw_len & 1 == 1 {
        raw_len.checked_add(1)
    } else {
        Some(raw_len)
    }
}

pub fn validate_policy(policy: &AiffValidationPolicy) -> Result<(), AiffChunkSpecError> {
    if !policy.min_sample_rate_hz.is_finite()
        || !policy.max_sample_rate_hz.is_finite()
        || policy.min_sample_rate_hz <= 0.0
        || policy.min_sample_rate_hz > policy.max_sample_rate_hz
    {
        return Err(AiffChunkSpecError::InvalidPolicy {
            reason_zh: "采样率范围必须为有限正数且最小值不大于最大值".to_string(),
        });
    }
    if policy.max_channels == 0 {
        return Err(AiffChunkSpecError::InvalidPolicy {
            reason_zh: "最大声道数必须大于 0".to_string(),
        });
    }
    if policy.max_sample_size_bits == 0 || policy.max_sample_size_bits > 64 {
        return Err(AiffChunkSpecError::InvalidPolicy {
            reason_zh: "最大采样位深必须在 1..=64 范围内".to_string(),
        });
    }
    if policy.max_chunks == 0 {
        return Err(AiffChunkSpecError::InvalidPolicy {
            reason_zh: "最大块数量必须大于 0".to_string(),
        });
    }
    Ok(())
}

pub fn decode_sample_rate_hz(
    bytes: [u8; 10],
    policy: &AiffValidationPolicy,
) -> Result<f64, AiffChunkSpecError> {
    let ext = Extended80::from_be_bytes(bytes);
    match ext.classify() {
        Extended80Class::Zero => return Err(AiffChunkSpecError::SampleRateZero),
        Extended80Class::Subnormal => return Err(AiffChunkSpecError::SampleRateSubnormal),
        Extended80Class::Unnormal => return Err(AiffChunkSpecError::SampleRateUnnormal),
        Extended80Class::Infinity => return Err(AiffChunkSpecError::SampleRateInfinite),
        Extended80Class::NaN => return Err(AiffChunkSpecError::SampleRateNaN),
        Extended80Class::Normal => {}
    }
    let value = ext.to_f64_lossy();
    if ext.sign || value < 0.0 {
        return Err(AiffChunkSpecError::SampleRateNegative { value });
    }
    if !value.is_finite() {
        return Err(AiffChunkSpecError::SampleRateInfinite);
    }
    if value < policy.min_sample_rate_hz || value > policy.max_sample_rate_hz {
        return Err(AiffChunkSpecError::SampleRateOutOfRange {
            value,
            min: policy.min_sample_rate_hz,
            max: policy.max_sample_rate_hz,
        });
    }
    Ok(value)
}

pub fn parse_comm_chunk(
    chunk_offset: usize,
    payload: &[u8],
    form_kind: AiffFormKind,
    policy: &AiffValidationPolicy,
) -> Result<AiffCommChunk, AiffChunkSpecError> {
    let minimum = match form_kind {
        AiffFormKind::Aiff => 18_u32,
        AiffFormKind::Aifc => 22_u32,
    };
    if (payload.len() as u32) < minimum {
        return Err(AiffChunkSpecError::InvalidCommSize {
            form_kind,
            actual: payload.len() as u32,
            minimum,
        });
    }
    let num_channels = u16::from_be_bytes([payload[0], payload[1]]);
    if num_channels == 0 || num_channels > policy.max_channels {
        return Err(AiffChunkSpecError::InvalidChannelCount {
            channels: num_channels,
            max_channels: policy.max_channels,
        });
    }
    let num_sample_frames = u32::from_be_bytes([payload[2], payload[3], payload[4], payload[5]]);
    if num_sample_frames == 0 && !policy.allow_zero_frames {
        return Err(AiffChunkSpecError::ZeroSampleFramesNotAllowed);
    }
    let sample_size_bits = u16::from_be_bytes([payload[6], payload[7]]);
    if sample_size_bits == 0 || sample_size_bits > policy.max_sample_size_bits {
        return Err(AiffChunkSpecError::InvalidSampleBitDepth {
            bits: sample_size_bits,
            max_bits: policy.max_sample_size_bits,
        });
    }
    let mut sample_rate_raw = [0_u8; 10];
    sample_rate_raw.copy_from_slice(&payload[8..18]);
    let sample_rate_hz = decode_sample_rate_hz(sample_rate_raw, policy)?;
    let sample_byte_width = sample_size_bits.div_ceil(8);
    let frame_byte_width = u32::from(num_channels)
        .checked_mul(u32::from(sample_byte_width))
        .ok_or(AiffChunkSpecError::AudioSizeOverflow)?;

    let (compression, compression_name) = match form_kind {
        AiffFormKind::Aiff => (None, None),
        AiffFormKind::Aifc => {
            let cc = FourCc::from_bytes([payload[18], payload[19], payload[20], payload[21]]);
            if policy.reject_non_printable_fourcc && !cc.is_printable_ascii() {
                return Err(AiffChunkSpecError::NonPrintableChunkId {
                    offset: chunk_offset + 8 + 18,
                    found: cc,
                });
            }
            let kind = AiffCompressionKind::from_fourcc(cc);
            match kind {
                AiffCompressionKind::Float32 if sample_size_bits != 32 => {
                    return Err(AiffChunkSpecError::CompressionBitDepthMismatch {
                        compression: cc,
                        expected_bits: 32,
                        actual_bits: sample_size_bits,
                    });
                }
                AiffCompressionKind::Float64 if sample_size_bits != 64 => {
                    return Err(AiffChunkSpecError::CompressionBitDepthMismatch {
                        compression: cc,
                        expected_bits: 64,
                        actual_bits: sample_size_bits,
                    });
                }
                AiffCompressionKind::Other(_) if policy.reject_unknown_aifc_compression => {
                    return Err(AiffChunkSpecError::UnknownAifcCompression { compression: cc });
                }
                _ => {}
            }
            let name = if payload.len() > 22 {
                let declared_len = usize::from(payload[22]);
                if declared_len > policy.max_pstring_len {
                    return Err(AiffChunkSpecError::PstringTooLong {
                        len: declared_len,
                        max_len: policy.max_pstring_len,
                    });
                }
                let available = payload.len() - 23;
                if declared_len > available {
                    return Err(AiffChunkSpecError::InvalidPstringBounds {
                        declared_len,
                        available,
                    });
                }
                let text = core::str::from_utf8(&payload[23..23 + declared_len])
                    .map_err(|_| AiffChunkSpecError::PstringInvalidUtf8)?;
                Some(text.to_string())
            } else {
                None
            };
            (Some(kind), name)
        }
    };

    Ok(AiffCommChunk {
        chunk_offset,
        chunk_size: payload.len() as u32,
        num_channels,
        num_sample_frames,
        sample_size_bits,
        sample_byte_width,
        frame_byte_width,
        sample_rate_raw,
        sample_rate_hz,
        compression,
        compression_name,
    })
}

pub fn validate_ssnd_chunk(
    chunk_offset: usize,
    payload: &[u8],
    comm: &AiffCommChunk,
    policy: &AiffValidationPolicy,
) -> Result<(AiffSsndChunk, SsndAlignmentReport, u64, u64, Vec<String>), AiffChunkSpecError> {
    if payload.len() < 8 {
        return Err(AiffChunkSpecError::InvalidSsndSize {
            actual: payload.len() as u32,
        });
    }
    let offset = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
    let block_size = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
    let data_region_bytes = payload.len() - 8;
    if (offset as usize) > data_region_bytes {
        return Err(AiffChunkSpecError::SsndOffsetExceedsData {
            offset,
            data_bytes: data_region_bytes,
        });
    }
    let frame_w = comm.frame_byte_width;
    let offset_mod_frame = u64::from(offset) % u64::from(frame_w);
    if policy.require_frame_aligned_offset && offset_mod_frame != 0 {
        return Err(AiffChunkSpecError::SsndOffsetNotFrameAligned {
            offset,
            frame_byte_width: frame_w,
        });
    }
    let offset_mod_block = if block_size > 0 {
        let rem = u64::from(offset) % u64::from(block_size);
        if policy.require_block_size_alignment && rem != 0 {
            return Err(AiffChunkSpecError::SsndOffsetNotBlockAligned { offset, block_size });
        }
        if policy.require_block_size_alignment && u64::from(block_size) % u64::from(frame_w) != 0 {
            return Err(AiffChunkSpecError::SsndBlockSizeNotFrameMultiple {
                block_size,
                frame_byte_width: frame_w,
            });
        }
        Some(rem)
    } else {
        None
    };

    let usable_payload_bytes = data_region_bytes - (offset as usize);
    let expected_audio_bytes = u64::from(comm.num_sample_frames)
        .checked_mul(u64::from(frame_w))
        .ok_or(AiffChunkSpecError::AudioSizeOverflow)?;
    let actual_audio_bytes = usable_payload_bytes as u64;

    if actual_audio_bytes < expected_audio_bytes {
        return Err(AiffChunkSpecError::SsndPayloadTruncated {
            expected: expected_audio_bytes,
            actual: actual_audio_bytes,
        });
    }
    let mut warnings_zh = Vec::new();
    if actual_audio_bytes > expected_audio_bytes {
        if !policy.allow_trailing_ssnd_bytes {
            return Err(AiffChunkSpecError::SsndTrailingBytesNotAllowed {
                expected: expected_audio_bytes,
                actual: actual_audio_bytes,
            });
        }
        let extra = actual_audio_bytes - expected_audio_bytes;
        warnings_zh.push(format!(
            "SSND 音频数据区末尾存在 {extra} 字节未声明尾随数据"
        ));
    }

    let payload_file_offset = chunk_offset
        .checked_add(16)
        .and_then(|v| v.checked_add(offset as usize))
        .ok_or(AiffChunkSpecError::AudioSizeOverflow)?;
    if payload_file_offset % 4 != 0 {
        warnings_zh.push(format!(
            "SSND PCM 起始文件偏移 {payload_file_offset} 未按 4 字节对齐"
        ));
    }

    let ssnd = AiffSsndChunk {
        chunk_offset,
        chunk_size: payload.len() as u32,
        offset,
        block_size,
        payload_file_offset,
        usable_payload_bytes,
    };
    let alignment = SsndAlignmentReport {
        payload_file_offset,
        offset_mod_frame,
        offset_mod_block,
        file_offset_align_2: payload_file_offset.is_multiple_of(2),
        file_offset_align_4: payload_file_offset.is_multiple_of(4),
        file_offset_align_8: payload_file_offset.is_multiple_of(8),
        file_offset_align_16: payload_file_offset.is_multiple_of(16),
    };
    Ok((
        ssnd,
        alignment,
        expected_audio_bytes,
        actual_audio_bytes,
        warnings_zh,
    ))
}

pub fn parse_and_validate_aiff(
    data: &[u8],
    policy: &AiffValidationPolicy,
) -> Result<AiffValidationReport, AiffChunkSpecError> {
    validate_policy(policy)?;
    if data.len() < 12 {
        return Err(AiffChunkSpecError::FileTooShort {
            actual: data.len(),
            minimum: 12,
        });
    }
    let form_magic = FourCc::from_bytes([data[0], data[1], data[2], data[3]]);
    if form_magic != FourCc::form() {
        return Err(AiffChunkSpecError::InvalidFormMagic { found: form_magic });
    }
    let form_size = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
    if form_size < 4 {
        return Err(AiffChunkSpecError::FormSizeTooSmall { form_size });
    }
    let declared_total = u64::from(form_size)
        .checked_add(8)
        .ok_or(AiffChunkSpecError::AudioSizeOverflow)?;
    if declared_total != data.len() as u64 {
        return Err(AiffChunkSpecError::FormSizeMismatch {
            declared_total,
            actual_total: data.len(),
        });
    }
    let form_type = FourCc::from_bytes([data[8], data[9], data[10], data[11]]);
    let form_kind = if form_type == FourCc::aiff() {
        AiffFormKind::Aiff
    } else if form_type == FourCc::aifc() {
        AiffFormKind::Aifc
    } else {
        return Err(AiffChunkSpecError::UnsupportedFormType { found: form_type });
    };

    let mut cursor = 12_usize;
    let mut chunk_count = 0_usize;
    let mut chunk_counts: BTreeMap<FourCc, usize> = BTreeMap::new();
    let mut seen_chunks: BTreeSet<FourCc> = BTreeSet::new();
    let mut comm: Option<AiffCommChunk> = None;
    let mut pending_ssnd: Option<(usize, &[u8])> = None;
    let mut fver_timestamp: Option<u32> = None;

    while cursor < data.len() {
        chunk_count += 1;
        if chunk_count > policy.max_chunks {
            return Err(AiffChunkSpecError::TooManyChunks {
                limit: policy.max_chunks,
            });
        }
        let remaining = data.len() - cursor;
        if remaining < 8 {
            return Err(AiffChunkSpecError::ChunkHeaderTruncated { offset: cursor });
        }
        let chunk_id = FourCc::from_bytes([
            data[cursor],
            data[cursor + 1],
            data[cursor + 2],
            data[cursor + 3],
        ]);
        if policy.reject_non_printable_fourcc && !chunk_id.is_printable_ascii() {
            return Err(AiffChunkSpecError::NonPrintableChunkId {
                offset: cursor,
                found: chunk_id,
            });
        }
        let chunk_size = u32::from_be_bytes([
            data[cursor + 4],
            data[cursor + 5],
            data[cursor + 6],
            data[cursor + 7],
        ]);
        let payload_start =
            cursor
                .checked_add(8)
                .ok_or(AiffChunkSpecError::ChunkLengthOverflow {
                    offset: cursor,
                    id: chunk_id,
                    size: chunk_size,
                })?;
        let payload_end_u64 = (payload_start as u64)
            .checked_add(u64::from(chunk_size))
            .ok_or(AiffChunkSpecError::ChunkLengthOverflow {
                offset: cursor,
                id: chunk_id,
                size: chunk_size,
            })?;
        if payload_end_u64 > data.len() as u64 {
            return Err(AiffChunkSpecError::ChunkOutOfBounds {
                offset: cursor,
                id: chunk_id,
                end: payload_end_u64,
                limit: data.len(),
            });
        }
        let payload_end = payload_end_u64 as usize;
        let payload = &data[payload_start..payload_end];
        let next_cursor = if (chunk_size & 1) == 1 {
            if payload_end >= data.len() {
                if policy.require_even_padding_byte {
                    return Err(AiffChunkSpecError::MissingEvenPaddingByte {
                        offset: cursor,
                        id: chunk_id,
                    });
                }
                payload_end
            } else {
                payload_end + 1
            }
        } else {
            payload_end
        };

        *chunk_counts.entry(chunk_id).or_insert(0) += 1;
        seen_chunks.insert(chunk_id);

        if chunk_id == FourCc::comm() {
            if comm.is_some() {
                return Err(AiffChunkSpecError::DuplicateCommChunk { offset: cursor });
            }
            comm = Some(parse_comm_chunk(cursor, payload, form_kind, policy)?);
        } else if chunk_id == FourCc::ssnd() {
            if pending_ssnd.is_some() {
                return Err(AiffChunkSpecError::DuplicateSsndChunk { offset: cursor });
            }
            pending_ssnd = Some((cursor, payload));
        } else if chunk_id == FourCc::fver() {
            if fver_timestamp.is_some() {
                return Err(AiffChunkSpecError::DuplicateFverChunk { offset: cursor });
            }
            if chunk_size != 4 {
                return Err(AiffChunkSpecError::InvalidFverSize { size: chunk_size });
            }
            let ts = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
            if policy.require_standard_fver_timestamp && ts != AIFC_STANDARD_FVER_TIMESTAMP {
                return Err(AiffChunkSpecError::NonStandardFverTimestamp {
                    found: ts,
                    expected: AIFC_STANDARD_FVER_TIMESTAMP,
                });
            }
            fver_timestamp = Some(ts);
        }

        cursor = next_cursor;
    }

    if form_kind == AiffFormKind::Aifc && policy.require_fver_for_aifc && fver_timestamp.is_none() {
        return Err(AiffChunkSpecError::MissingFverChunk);
    }
    let comm_chunk = comm.ok_or(AiffChunkSpecError::MissingCommChunk)?;
    let (ssnd_offset, ssnd_payload) = pending_ssnd.ok_or(AiffChunkSpecError::MissingSsndChunk)?;
    let (ssnd, alignment, expected_audio_bytes, actual_audio_bytes, warnings_zh) =
        validate_ssnd_chunk(ssnd_offset, ssnd_payload, &comm_chunk, policy)?;
    let duration_seconds = f64::from(comm_chunk.num_sample_frames) / comm_chunk.sample_rate_hz;

    Ok(AiffValidationReport {
        form_kind,
        form_size,
        comm: comm_chunk,
        ssnd,
        fver_timestamp,
        chunk_counts,
        seen_chunks,
        expected_audio_bytes,
        actual_audio_bytes,
        duration_seconds,
        alignment,
        warnings_zh,
    })
}

#[cfg(test)]
mod tests;
