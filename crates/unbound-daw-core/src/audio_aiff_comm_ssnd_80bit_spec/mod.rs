use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const FORM_ID: [u8; 4] = *b"FORM";
const AIFF_ID: [u8; 4] = *b"AIFF";
const AIFC_ID: [u8; 4] = *b"AIFC";
const COMM_ID: [u8; 4] = *b"COMM";
const SSND_ID: [u8; 4] = *b"SSND";
const FVER_ID: [u8; 4] = *b"FVER";
const MARK_ID: [u8; 4] = *b"MARK";
const INST_ID: [u8; 4] = *b"INST";

const NONE_COMP_ID: [u8; 4] = *b"NONE";
const SOWT_COMP_ID: [u8; 4] = *b"sowt";
const FL32_COMP_ID: [u8; 4] = *b"fl32";
const FL64_COMP_ID: [u8; 4] = *b"fl64";
const ULAW_COMP_ID: [u8; 4] = *b"ulaw";
const ALAW_COMP_ID: [u8; 4] = *b"alaw";

const AIFC_TIMESTAMP_V1: u32 = 0xA280_5140;
const FORM_HEADER_LEN: usize = 12;
const CHUNK_HEADER_LEN: usize = 8;
const AIFF_COMM_BASE_LEN: usize = 18;
const SSND_HEADER_LEN: usize = 8;
const EXTENDED_EXP_BIAS: i32 = 16383;
const EXTENDED_MAX_EXP: i32 = 0x7FFF;
const MIN_SAMPLE_RATE_HZ: f64 = 1.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MAX_CHANNELS: u16 = 64;
const MAX_SAMPLE_BITS: u16 = 64;
const FNV_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01B3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AiffFormType {
    Aiff,
    Aifc,
}

impl AiffFormType {
    pub fn fourcc(self) -> [u8; 4] {
        match self {
            Self::Aiff => AIFF_ID,
            Self::Aifc => AIFC_ID,
        }
    }

    pub fn from_fourcc(id: [u8; 4]) -> Result<Self, AiffSpecError> {
        if id == AIFF_ID {
            Ok(Self::Aiff)
        } else if id == AIFC_ID {
            Ok(Self::Aifc)
        } else {
            Err(AiffSpecError::UnsupportedFormType(id))
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Aiff => "标准 AIFF 格式",
            Self::Aifc => "压缩扩展 AIFF-C 格式",
        }
    }
}

impl fmt::Display for AiffFormType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AiffCompressionKind {
    NonePcm,
    LittleEndianPcm,
    Float32,
    Float64,
    MuLaw,
    ALaw,
    Custom([u8; 4]),
}

impl AiffCompressionKind {
    pub fn fourcc(self) -> [u8; 4] {
        match self {
            Self::NonePcm => NONE_COMP_ID,
            Self::LittleEndianPcm => SOWT_COMP_ID,
            Self::Float32 => FL32_COMP_ID,
            Self::Float64 => FL64_COMP_ID,
            Self::MuLaw => ULAW_COMP_ID,
            Self::ALaw => ALAW_COMP_ID,
            Self::Custom(id) => id,
        }
    }

    pub fn from_fourcc(id: [u8; 4]) -> Self {
        if id == NONE_COMP_ID {
            Self::NonePcm
        } else if id == SOWT_COMP_ID {
            Self::LittleEndianPcm
        } else if id == FL32_COMP_ID {
            Self::Float32
        } else if id == FL64_COMP_ID {
            Self::Float64
        } else if id == ULAW_COMP_ID {
            Self::MuLaw
        } else if id == ALAW_COMP_ID {
            Self::ALaw
        } else {
            Self::Custom(id)
        }
    }

    pub fn default_name_zh(self) -> &'static str {
        match self {
            Self::NonePcm => "未压缩大端 PCM",
            Self::LittleEndianPcm => "未压缩小端 PCM",
            Self::Float32 => "32 位浮点 PCM",
            Self::Float64 => "64 位浮点 PCM",
            Self::MuLaw => "μ-law 压缩音频",
            Self::ALaw => "A-law 压缩音频",
            Self::Custom(_) => "自定义压缩格式",
        }
    }

    pub fn default_ascii_name(self) -> &'static str {
        match self {
            Self::NonePcm => "not compressed",
            Self::LittleEndianPcm => "little-endian PCM",
            Self::Float32 => "IEEE 32-bit float",
            Self::Float64 => "IEEE 64-bit float",
            Self::MuLaw => "u-law 2:1",
            Self::ALaw => "A-law 2:1",
            Self::Custom(_) => "custom",
        }
    }

    pub fn label_zh(self) -> &'static str {
        self.default_name_zh()
    }
}

impl fmt::Display for AiffCompressionKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AiffChunkKind {
    Comm,
    Ssnd,
    Fver,
    Mark,
    Inst,
    Other([u8; 4]),
}

impl AiffChunkKind {
    pub fn from_fourcc(id: [u8; 4]) -> Self {
        if id == COMM_ID {
            Self::Comm
        } else if id == SSND_ID {
            Self::Ssnd
        } else if id == FVER_ID {
            Self::Fver
        } else if id == MARK_ID {
            Self::Mark
        } else if id == INST_ID {
            Self::Inst
        } else {
            Self::Other(id)
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Comm => "通用参数块 (COMM)",
            Self::Ssnd => "采样数据块 (SSND)",
            Self::Fver => "格式版本块 (FVER)",
            Self::Mark => "标记块 (MARK)",
            Self::Inst => "乐器块 (INST)",
            Self::Other(_) => "扩展元数据块",
        }
    }
}

impl fmt::Display for AiffChunkKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AiffSpecError {
    BufferTooShort {
        expected: usize,
        actual: usize,
    },
    InvalidFormMagic([u8; 4]),
    UnsupportedFormType([u8; 4]),
    FormSizeMismatch {
        declared: u32,
        actual: usize,
    },
    ChunkTruncated {
        chunk_id: [u8; 4],
        expected: usize,
        actual: usize,
    },
    ChunkSizeOverflow([u8; 4]),
    MissingCommChunk,
    MissingSsndChunk,
    DuplicateCommChunk,
    DuplicateSsndChunk,
    InvalidCommSize {
        form_type: AiffFormType,
        actual: usize,
    },
    InvalidChannels(u16),
    InvalidBitDepth(u16),
    InvalidSampleRate(f64),
    InvalidExtendedFloat(String),
    InvalidCompressionNameLength(usize),
    InvalidCompressionNameEncoding,
    InvalidSsndSize(usize),
    SsndOffsetOutOfBounds {
        offset: u32,
        payload_len: usize,
    },
    SsndAudioLengthInsufficient {
        expected_min: u64,
        actual: usize,
    },
    InvalidFverSize(usize),
    NonZeroPadByte([u8; 4]),
    ArithmeticOverflow(&'static str),
}

impl AiffSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::BufferTooShort { expected, actual } => {
                format!("缓冲区长度不足：期望至少 {expected} 字节，实际 {actual} 字节")
            }
            Self::InvalidFormMagic(id) => {
                format!("无效的容器魔数：{}，期望 FORM", format_fourcc(*id))
            }
            Self::UnsupportedFormType(id) => {
                format!("不支持的 AIFF 格式标识：{}", format_fourcc(*id))
            }
            Self::FormSizeMismatch { declared, actual } => {
                format!("FORM 容器声明长度与实际不符：声明 {declared} 字节，实际负载 {actual} 字节")
            }
            Self::ChunkTruncated {
                chunk_id,
                expected,
                actual,
            } => {
                format!(
                    "数据块 {} 被截断：期望 {expected} 字节，实际剩余 {actual} 字节",
                    format_fourcc(*chunk_id)
                )
            }
            Self::ChunkSizeOverflow(id) => {
                format!("数据块 {} 长度超出计算上限", format_fourcc(*id))
            }
            Self::MissingCommChunk => "缺少必需的 COMM 参数块".to_string(),
            Self::MissingSsndChunk => "缺少必需的 SSND 采样数据块".to_string(),
            Self::DuplicateCommChunk => "检测到重复的 COMM 参数块".to_string(),
            Self::DuplicateSsndChunk => "检测到重复的 SSND 采样数据块".to_string(),
            Self::InvalidCommSize { form_type, actual } => {
                format!(
                    "{} 的 COMM 块长度无效：实际 {actual} 字节",
                    form_type.label_zh()
                )
            }
            Self::InvalidChannels(ch) => {
                format!("声道数无效：{ch}，合法范围为 1 至 {MAX_CHANNELS}")
            }
            Self::InvalidBitDepth(bits) => {
                format!("采样位深无效：{bits}，合法范围为 1 至 {MAX_SAMPLE_BITS}")
            }
            Self::InvalidSampleRate(rate) => {
                format!(
                    "采样率无效：{rate} Hz，合法范围为 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidExtendedFloat(reason) => {
                format!("80 位扩展精度浮点解码失败：{reason}")
            }
            Self::InvalidCompressionNameLength(len) => {
                format!("AIFF-C 压缩名称长度超出上限：{len}（最大 255 字节）")
            }
            Self::InvalidCompressionNameEncoding => {
                "AIFF-C 压缩名称包含无效的 ASCII/UTF-8 编码".to_string()
            }
            Self::InvalidSsndSize(actual) => {
                format!("SSND 块长度不足：至少需要 {SSND_HEADER_LEN} 字节，实际 {actual} 字节")
            }
            Self::SsndOffsetOutOfBounds {
                offset,
                payload_len,
            } => {
                format!("SSND 数据偏移量越界：偏移 {offset} 字节，可用音频负载 {payload_len} 字节")
            }
            Self::SsndAudioLengthInsufficient {
                expected_min,
                actual,
            } => {
                format!("SSND 音频数据长度不足：期望至少 {expected_min} 字节，实际 {actual} 字节")
            }
            Self::InvalidFverSize(actual) => {
                format!("FVER 版本块长度必须为 4 字节，实际 {actual} 字节")
            }
            Self::NonZeroPadByte(id) => {
                format!("奇数长度数据块 {} 的对齐填充字节非零", format_fourcc(*id))
            }
            Self::ArithmeticOverflow(op) => {
                format!("整数运算溢出：{op}")
            }
        }
    }
}

impl fmt::Display for AiffSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for AiffSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Extended80 {
    bytes: [u8; 10],
}

impl Extended80 {
    pub fn from_be_bytes(bytes: [u8; 10]) -> Self {
        Self { bytes }
    }

    pub fn to_be_bytes(self) -> [u8; 10] {
        self.bytes
    }

    pub fn is_negative(self) -> bool {
        (self.bytes[0] & 0x80) != 0
    }

    pub fn raw_exponent(self) -> u16 {
        u16::from_be_bytes([self.bytes[0] & 0x7F, self.bytes[1]])
    }

    pub fn mantissa(self) -> u64 {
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

    pub fn encode_f64(value: f64) -> Result<Self, AiffSpecError> {
        if !value.is_finite() {
            return Err(AiffSpecError::InvalidExtendedFloat(
                "不支持无穷大或非数字 (NaN)".to_string(),
            ));
        }
        let bits = value.to_bits();
        let sign = ((bits >> 63) & 1) as u8;
        let f64_exp = ((bits >> 52) & 0x7FF) as i32;
        let f64_frac = bits & 0x000F_FFFF_FFFF_FFFF;

        if f64_exp == 0 && f64_frac == 0 {
            let mut bytes = [0u8; 10];
            bytes[0] = sign << 7;
            return Ok(Self { bytes });
        }

        let (ext_exp, ext_mant) = if f64_exp == 0 {
            let mut frac = f64_frac;
            let mut shift = 0i32;
            while (frac & 0x0010_0000_0000_0000) == 0 {
                frac <<= 1;
                shift += 1;
            }
            let unbiased = -1022 - shift;
            let exp_biased = unbiased + EXTENDED_EXP_BIAS;
            let mant = frac << 11;
            (exp_biased as u16, mant)
        } else {
            let unbiased = f64_exp - 1023;
            let exp_biased = unbiased + EXTENDED_EXP_BIAS;
            let mant = (1u64 << 63) | (f64_frac << 11);
            (exp_biased as u16, mant)
        };

        let exp_be = ext_exp.to_be_bytes();
        let mant_be = ext_mant.to_be_bytes();
        let bytes = [
            (sign << 7) | (exp_be[0] & 0x7F),
            exp_be[1],
            mant_be[0],
            mant_be[1],
            mant_be[2],
            mant_be[3],
            mant_be[4],
            mant_be[5],
            mant_be[6],
            mant_be[7],
        ];
        Ok(Self { bytes })
    }

    pub fn decode_f64(self) -> Result<f64, AiffSpecError> {
        let sign = self.is_negative();
        let raw_exp = self.raw_exponent() as i32;
        let mant = self.mantissa();

        if raw_exp == EXTENDED_MAX_EXP {
            if mant == 0 || mant == (1u64 << 63) {
                return Err(AiffSpecError::InvalidExtendedFloat(
                    "检测到无穷大编码".to_string(),
                ));
            }
            return Err(AiffSpecError::InvalidExtendedFloat(
                "检测到非数字 (NaN) 编码".to_string(),
            ));
        }

        if raw_exp == 0 && mant == 0 {
            return Ok(if sign { -0.0 } else { 0.0 });
        }

        if raw_exp > 0 && (mant & (1u64 << 63)) == 0 {
            return Err(AiffSpecError::InvalidExtendedFloat(
                "正规数显式整数位必须为 1".to_string(),
            ));
        }

        let unbiased = if raw_exp == 0 {
            -16382
        } else {
            raw_exp - EXTENDED_EXP_BIAS
        };
        let scale_exp = unbiased - 63;
        let abs_val = (mant as f64) * pow2_f64(scale_exp)?;
        if !abs_val.is_finite() {
            return Err(AiffSpecError::InvalidExtendedFloat(
                "转换至 64 位浮点后溢出".to_string(),
            ));
        }
        Ok(if sign { -abs_val } else { abs_val })
    }

    pub fn encode_sample_rate(hz: f64) -> Result<Self, AiffSpecError> {
        validate_sample_rate(hz)?;
        Self::encode_f64(hz)
    }

    pub fn decode_sample_rate(self) -> Result<f64, AiffSpecError> {
        let hz = self.decode_f64()?;
        validate_sample_rate(hz)?;
        Ok(hz)
    }
}

pub fn validate_sample_rate(hz: f64) -> Result<(), AiffSpecError> {
    if !hz.is_finite() || hz < MIN_SAMPLE_RATE_HZ || hz > MAX_SAMPLE_RATE_HZ {
        return Err(AiffSpecError::InvalidSampleRate(hz));
    }
    Ok(())
}

pub fn standard_sample_rates() -> Vec<f64> {
    vec![
        8_000.0, 11_025.0, 16_000.0, 22_050.0, 32_000.0, 44_100.0, 48_000.0, 88_200.0, 96_000.0,
        176_400.0, 192_000.0, 384_000.0,
    ]
}

pub fn aifc_default_timestamp() -> u32 {
    AIFC_TIMESTAMP_V1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiffFormHeader {
    pub form_type: AiffFormType,
    pub form_size: u32,
}

impl AiffFormHeader {
    pub fn encode(self) -> [u8; FORM_HEADER_LEN] {
        let size_be = self.form_size.to_be_bytes();
        let ft = self.form_type.fourcc();
        [
            FORM_ID[0], FORM_ID[1], FORM_ID[2], FORM_ID[3], size_be[0], size_be[1], size_be[2],
            size_be[3], ft[0], ft[1], ft[2], ft[3],
        ]
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, AiffSpecError> {
        if bytes.len() < FORM_HEADER_LEN {
            return Err(AiffSpecError::BufferTooShort {
                expected: FORM_HEADER_LEN,
                actual: bytes.len(),
            });
        }
        let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if magic != FORM_ID {
            return Err(AiffSpecError::InvalidFormMagic(magic));
        }
        let form_size = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let form_fourcc = [bytes[8], bytes[9], bytes[10], bytes[11]];
        let form_type = AiffFormType::from_fourcc(form_fourcc)?;
        Ok(Self {
            form_type,
            form_size,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiffChunkHeader {
    pub id: [u8; 4],
    pub size: u32,
}

impl AiffChunkHeader {
    pub fn kind(self) -> AiffChunkKind {
        AiffChunkKind::from_fourcc(self.id)
    }

    pub fn padded_size(self) -> Result<u64, AiffSpecError> {
        let sz = u64::from(self.size);
        let pad = sz & 1;
        sz.checked_add(pad)
            .ok_or(AiffSpecError::ChunkSizeOverflow(self.id))
    }

    pub fn encode(self) -> [u8; CHUNK_HEADER_LEN] {
        let size_be = self.size.to_be_bytes();
        [
            self.id[0], self.id[1], self.id[2], self.id[3], size_be[0], size_be[1], size_be[2],
            size_be[3],
        ]
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, AiffSpecError> {
        if bytes.len() < CHUNK_HEADER_LEN {
            return Err(AiffSpecError::BufferTooShort {
                expected: CHUNK_HEADER_LEN,
                actual: bytes.len(),
            });
        }
        let id = [bytes[0], bytes[1], bytes[2], bytes[3]];
        let size = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        Ok(Self { id, size })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AiffCommChunk {
    pub num_channels: u16,
    pub num_sample_frames: u32,
    pub sample_size_bits: u16,
    pub sample_rate_extended: Extended80,
    pub sample_rate_hz: f64,
    pub compression: Option<AiffCompressionKind>,
    pub compression_name: Option<String>,
}

impl AiffCommChunk {
    pub fn new_aiff(
        num_channels: u16,
        num_sample_frames: u32,
        sample_size_bits: u16,
        sample_rate_hz: f64,
    ) -> Result<Self, AiffSpecError> {
        let sample_rate_extended = Extended80::encode_sample_rate(sample_rate_hz)?;
        let decoded_hz = sample_rate_extended.decode_sample_rate()?;
        let chunk = Self {
            num_channels,
            num_sample_frames,
            sample_size_bits,
            sample_rate_extended,
            sample_rate_hz: decoded_hz,
            compression: None,
            compression_name: None,
        };
        chunk.validate(AiffFormType::Aiff)?;
        Ok(chunk)
    }

    pub fn new_aifc(
        num_channels: u16,
        num_sample_frames: u32,
        sample_size_bits: u16,
        sample_rate_hz: f64,
        compression: AiffCompressionKind,
        compression_name: Option<String>,
    ) -> Result<Self, AiffSpecError> {
        let sample_rate_extended = Extended80::encode_sample_rate(sample_rate_hz)?;
        let decoded_hz = sample_rate_extended.decode_sample_rate()?;
        let name = match compression_name {
            Some(n) => n,
            None => compression.default_ascii_name().to_string(),
        };
        let chunk = Self {
            num_channels,
            num_sample_frames,
            sample_size_bits,
            sample_rate_extended,
            sample_rate_hz: decoded_hz,
            compression: Some(compression),
            compression_name: Some(name),
        };
        chunk.validate(AiffFormType::Aifc)?;
        Ok(chunk)
    }

    pub fn validate(&self, form_type: AiffFormType) -> Result<(), AiffSpecError> {
        if self.num_channels == 0 || self.num_channels > MAX_CHANNELS {
            return Err(AiffSpecError::InvalidChannels(self.num_channels));
        }
        if self.sample_size_bits == 0 || self.sample_size_bits > MAX_SAMPLE_BITS {
            return Err(AiffSpecError::InvalidBitDepth(self.sample_size_bits));
        }
        let decoded = self.sample_rate_extended.decode_sample_rate()?;
        validate_sample_rate(self.sample_rate_hz)?;
        if (decoded - self.sample_rate_hz).abs() > 1e-6 {
            return Err(AiffSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        if form_type == AiffFormType::Aifc {
            if let Some(name) = &self.compression_name {
                if name.len() > 255 {
                    return Err(AiffSpecError::InvalidCompressionNameLength(name.len()));
                }
            }
        }
        Ok(())
    }

    pub fn bytes_per_sample(&self) -> u16 {
        self.sample_size_bits.div_ceil(8)
    }

    pub fn frame_align_bytes(&self) -> Result<usize, AiffSpecError> {
        let bps = usize::from(self.bytes_per_sample());
        usize::from(self.num_channels)
            .checked_mul(bps)
            .ok_or(AiffSpecError::ArithmeticOverflow("计算每帧字节数"))
    }

    pub fn expected_pcm_bytes(&self) -> Result<u64, AiffSpecError> {
        let frame_bytes = self.frame_align_bytes()? as u64;
        u64::from(self.num_sample_frames)
            .checked_mul(frame_bytes)
            .ok_or(AiffSpecError::ArithmeticOverflow(
                "计算预期采样数据总字节数",
            ))
    }

    pub fn duration_seconds(&self) -> Result<f64, AiffSpecError> {
        validate_sample_rate(self.sample_rate_hz)?;
        Ok(f64::from(self.num_sample_frames) / self.sample_rate_hz)
    }

    pub fn encode(&self, form_type: AiffFormType) -> Result<Vec<u8>, AiffSpecError> {
        self.validate(form_type)?;
        let mut out = Vec::with_capacity(AIFF_COMM_BASE_LEN + 32);
        out.extend_from_slice(&self.num_channels.to_be_bytes());
        out.extend_from_slice(&self.num_sample_frames.to_be_bytes());
        out.extend_from_slice(&self.sample_size_bits.to_be_bytes());
        out.extend_from_slice(&self.sample_rate_extended.to_be_bytes());

        if form_type == AiffFormType::Aifc {
            let comp = match self.compression {
                Some(c) => c,
                None => AiffCompressionKind::NonePcm,
            };
            out.extend_from_slice(&comp.fourcc());
            let name_bytes = match self.compression_name.as_deref() {
                Some(n) => n.as_bytes(),
                None => comp.default_ascii_name().as_bytes(),
            };
            if name_bytes.len() > 255 {
                return Err(AiffSpecError::InvalidCompressionNameLength(
                    name_bytes.len(),
                ));
            }
            out.push(name_bytes.len() as u8);
            out.extend_from_slice(name_bytes);
            if (1 + name_bytes.len()) % 2 != 0 {
                out.push(0);
            }
        }
        Ok(out)
    }

    pub fn decode(form_type: AiffFormType, payload: &[u8]) -> Result<Self, AiffSpecError> {
        match form_type {
            AiffFormType::Aiff => {
                if payload.len() != AIFF_COMM_BASE_LEN {
                    return Err(AiffSpecError::InvalidCommSize {
                        form_type,
                        actual: payload.len(),
                    });
                }
            }
            AiffFormType::Aifc => {
                if payload.len() < AIFF_COMM_BASE_LEN + 4 {
                    return Err(AiffSpecError::InvalidCommSize {
                        form_type,
                        actual: payload.len(),
                    });
                }
            }
        }

        let num_channels = u16::from_be_bytes([payload[0], payload[1]]);
        let num_sample_frames =
            u32::from_be_bytes([payload[2], payload[3], payload[4], payload[5]]);
        let sample_size_bits = u16::from_be_bytes([payload[6], payload[7]]);
        let ext = Extended80::from_be_bytes([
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
        ]);
        let sample_rate_hz = ext.decode_sample_rate()?;

        let (compression, compression_name) = if form_type == AiffFormType::Aifc {
            let comp_id = [payload[18], payload[19], payload[20], payload[21]];
            let comp = AiffCompressionKind::from_fourcc(comp_id);
            let name = if payload.len() > 22 {
                let pstr_len = usize::from(payload[22]);
                let name_end = 23usize
                    .checked_add(pstr_len)
                    .ok_or(AiffSpecError::InvalidCompressionNameLength(pstr_len))?;
                if name_end > payload.len() {
                    return Err(AiffSpecError::InvalidCommSize {
                        form_type,
                        actual: payload.len(),
                    });
                }
                let raw_name = &payload[23..name_end];
                let decoded_name = std::str::from_utf8(raw_name)
                    .map_err(|_| AiffSpecError::InvalidCompressionNameEncoding)?
                    .to_string();
                Some(decoded_name)
            } else {
                None
            };
            (Some(comp), name)
        } else {
            (None, None)
        };

        let chunk = Self {
            num_channels,
            num_sample_frames,
            sample_size_bits,
            sample_rate_extended: ext,
            sample_rate_hz,
            compression,
            compression_name,
        };
        chunk.validate(form_type)?;
        Ok(chunk)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiffSsndChunkHeader {
    pub offset: u32,
    pub block_size: u32,
}

impl AiffSsndChunkHeader {
    pub fn encode(self) -> [u8; SSND_HEADER_LEN] {
        let off_be = self.offset.to_be_bytes();
        let blk_be = self.block_size.to_be_bytes();
        [
            off_be[0], off_be[1], off_be[2], off_be[3], blk_be[0], blk_be[1], blk_be[2], blk_be[3],
        ]
    }

    pub fn decode(payload: &[u8]) -> Result<Self, AiffSpecError> {
        if payload.len() < SSND_HEADER_LEN {
            return Err(AiffSpecError::InvalidSsndSize(payload.len()));
        }
        let offset = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
        let block_size = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
        Ok(Self { offset, block_size })
    }

    pub fn audio_data_slice<'a>(self, payload: &'a [u8]) -> Result<&'a [u8], AiffSpecError> {
        if payload.len() < SSND_HEADER_LEN {
            return Err(AiffSpecError::InvalidSsndSize(payload.len()));
        }
        let after_header = &payload[SSND_HEADER_LEN..];
        let off = self.offset as usize;
        if off > after_header.len() {
            return Err(AiffSpecError::SsndOffsetOutOfBounds {
                offset: self.offset,
                payload_len: after_header.len(),
            });
        }
        Ok(&after_header[off..])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiffParsedChunkIndex {
    pub offset: usize,
    pub header: AiffChunkHeader,
    pub data_start: usize,
    pub data_end: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AiffContainerAudit {
    pub form_header: AiffFormHeader,
    pub comm: AiffCommChunk,
    pub ssnd_header: AiffSsndChunkHeader,
    pub ssnd_audio_offset: usize,
    pub ssnd_audio_len: usize,
    pub chunks: Vec<AiffParsedChunkIndex>,
    pub chunk_counts: BTreeMap<[u8; 4], usize>,
    pub has_fver: bool,
    pub fver_timestamp: Option<u32>,
    pub digest_fnv1a64: u64,
}

pub fn build_aiff_container(
    form_type: AiffFormType,
    comm: &AiffCommChunk,
    ssnd_header: &AiffSsndChunkHeader,
    audio_data: &[u8],
) -> Result<Vec<u8>, AiffSpecError> {
    let comm_payload = comm.encode(form_type)?;
    let fver_len = if form_type == AiffFormType::Aifc {
        CHUNK_HEADER_LEN + 4
    } else {
        0
    };
    let comm_padded = padded_len(comm_payload.len())?;
    let ssnd_payload_len = SSND_HEADER_LEN
        .checked_add(ssnd_header.offset as usize)
        .and_then(|v| v.checked_add(audio_data.len()))
        .ok_or(AiffSpecError::ArithmeticOverflow("计算 SSND 块负载长度"))?;
    let ssnd_padded = padded_len(ssnd_payload_len)?;

    let body_size = 4usize
        .checked_add(fver_len)
        .and_then(|v| v.checked_add(CHUNK_HEADER_LEN))
        .and_then(|v| v.checked_add(comm_padded))
        .and_then(|v| v.checked_add(CHUNK_HEADER_LEN))
        .and_then(|v| v.checked_add(ssnd_padded))
        .ok_or(AiffSpecError::ArithmeticOverflow("计算 FORM 容器总长度"))?;
    let form_size = u32::try_from(body_size)
        .map_err(|_| AiffSpecError::ArithmeticOverflow("FORM 容器超过 u32 上限"))?;

    let mut out = Vec::with_capacity(8 + body_size);
    let form_header = AiffFormHeader {
        form_type,
        form_size,
    };
    out.extend_from_slice(&form_header.encode());

    if form_type == AiffFormType::Aifc {
        let fver_header = AiffChunkHeader {
            id: FVER_ID,
            size: 4,
        };
        out.extend_from_slice(&fver_header.encode());
        out.extend_from_slice(&AIFC_TIMESTAMP_V1.to_be_bytes());
    }

    let comm_size =
        u32::try_from(comm_payload.len()).map_err(|_| AiffSpecError::ChunkSizeOverflow(COMM_ID))?;
    let comm_header = AiffChunkHeader {
        id: COMM_ID,
        size: comm_size,
    };
    out.extend_from_slice(&comm_header.encode());
    out.extend_from_slice(&comm_payload);
    if comm_payload.len() % 2 != 0 {
        out.push(0);
    }

    let ssnd_size =
        u32::try_from(ssnd_payload_len).map_err(|_| AiffSpecError::ChunkSizeOverflow(SSND_ID))?;
    let ssnd_chunk_header = AiffChunkHeader {
        id: SSND_ID,
        size: ssnd_size,
    };
    out.extend_from_slice(&ssnd_chunk_header.encode());
    out.extend_from_slice(&ssnd_header.encode());
    if ssnd_header.offset > 0 {
        out.resize(out.len() + ssnd_header.offset as usize, 0);
    }
    out.extend_from_slice(audio_data);
    if ssnd_payload_len % 2 != 0 {
        out.push(0);
    }

    Ok(out)
}

pub fn audit_aiff_container(data: &[u8]) -> Result<AiffContainerAudit, AiffSpecError> {
    let form_header = AiffFormHeader::decode(data)?;
    let expected_total = 8usize
        .checked_add(form_header.form_size as usize)
        .ok_or(AiffSpecError::ArithmeticOverflow("计算容器边界"))?;
    if data.len() < expected_total {
        return Err(AiffSpecError::FormSizeMismatch {
            declared: form_header.form_size,
            actual: data.len().saturating_sub(8),
        });
    }

    let mut cursor = FORM_HEADER_LEN;
    let mut chunks = Vec::new();
    let mut chunk_counts = BTreeMap::new();
    let mut comm: Option<AiffCommChunk> = None;
    let mut ssnd_info: Option<(AiffSsndChunkHeader, usize, usize)> = None;
    let mut has_fver = false;
    let mut fver_timestamp = None;

    while cursor < expected_total {
        let remaining = expected_total - cursor;
        if remaining < CHUNK_HEADER_LEN {
            return Err(AiffSpecError::BufferTooShort {
                expected: CHUNK_HEADER_LEN,
                actual: remaining,
            });
        }
        let header = AiffChunkHeader::decode(&data[cursor..cursor + CHUNK_HEADER_LEN])?;
        let data_start = cursor + CHUNK_HEADER_LEN;
        let data_len = header.size as usize;
        let padded = header.padded_size()? as usize;
        let data_end = data_start
            .checked_add(data_len)
            .ok_or(AiffSpecError::ChunkSizeOverflow(header.id))?;
        let next_cursor = data_start
            .checked_add(padded)
            .ok_or(AiffSpecError::ChunkSizeOverflow(header.id))?;

        if next_cursor > expected_total {
            return Err(AiffSpecError::ChunkTruncated {
                chunk_id: header.id,
                expected: padded,
                actual: expected_total.saturating_sub(data_start),
            });
        }

        if padded > data_len && data[data_end] != 0 {
            return Err(AiffSpecError::NonZeroPadByte(header.id));
        }

        let payload = &data[data_start..data_end];
        match header.kind() {
            AiffChunkKind::Comm => {
                if comm.is_some() {
                    return Err(AiffSpecError::DuplicateCommChunk);
                }
                comm = Some(AiffCommChunk::decode(form_header.form_type, payload)?);
            }
            AiffChunkKind::Ssnd => {
                if ssnd_info.is_some() {
                    return Err(AiffSpecError::DuplicateSsndChunk);
                }
                let ssnd_header = AiffSsndChunkHeader::decode(payload)?;
                let audio_slice = ssnd_header.audio_data_slice(payload)?;
                let audio_offset = data_start + SSND_HEADER_LEN + ssnd_header.offset as usize;
                ssnd_info = Some((ssnd_header, audio_offset, audio_slice.len()));
            }
            AiffChunkKind::Fver => {
                if payload.len() != 4 {
                    return Err(AiffSpecError::InvalidFverSize(payload.len()));
                }
                has_fver = true;
                fver_timestamp = Some(u32::from_be_bytes([
                    payload[0], payload[1], payload[2], payload[3],
                ]));
            }
            AiffChunkKind::Mark | AiffChunkKind::Inst | AiffChunkKind::Other(_) => {}
        }

        *chunk_counts.entry(header.id).or_insert(0) += 1;
        chunks.push(AiffParsedChunkIndex {
            offset: cursor,
            header,
            data_start,
            data_end,
        });
        cursor = next_cursor;
    }

    let comm = comm.ok_or(AiffSpecError::MissingCommChunk)?;
    let (ssnd_header, ssnd_audio_offset, ssnd_audio_len) =
        ssnd_info.ok_or(AiffSpecError::MissingSsndChunk)?;

    if matches!(
        comm.compression,
        None | Some(AiffCompressionKind::NonePcm) | Some(AiffCompressionKind::LittleEndianPcm)
    ) {
        let expected_min = comm.expected_pcm_bytes()?;
        if (ssnd_audio_len as u64) < expected_min {
            return Err(AiffSpecError::SsndAudioLengthInsufficient {
                expected_min,
                actual: ssnd_audio_len,
            });
        }
    }

    let digest_fnv1a64 = compute_fnv1a64(&data[..expected_total]);

    Ok(AiffContainerAudit {
        form_header,
        comm,
        ssnd_header,
        ssnd_audio_offset,
        ssnd_audio_len,
        chunks,
        chunk_counts,
        has_fver,
        fver_timestamp,
        digest_fnv1a64,
    })
}

pub fn compute_fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn padded_len(len: usize) -> Result<usize, AiffSpecError> {
    let pad = len & 1;
    len.checked_add(pad)
        .ok_or(AiffSpecError::ArithmeticOverflow("计算偶数字节对齐长度"))
}

fn pow2_f64(exp: i32) -> Result<f64, AiffSpecError> {
    if !(-1074..=1023).contains(&exp) {
        if exp < -1074 {
            return Ok(0.0);
        }
        return Err(AiffSpecError::InvalidExtendedFloat(
            "指数超出 f64 表示范围".to_string(),
        ));
    }
    let result = if exp >= -1022 {
        let biased = (exp + 1023) as u64;
        f64::from_bits(biased << 52)
    } else {
        let shift = exp + 1074;
        f64::from_bits(1u64 << shift)
    };
    Ok(result)
}

fn format_fourcc(id: [u8; 4]) -> String {
    let mut s = String::with_capacity(4);
    for b in id {
        if b.is_ascii_graphic() || b == b' ' {
            s.push(b as char);
        } else {
            s.push('?');
        }
    }
    s
}

#[cfg(test)]
mod tests;
