use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const WAVPACK_MAGIC: [u8; 4] = *b"wvpk";
const HEADER_SIZE: usize = 32;
const MIN_CK_SIZE: u32 = 24;
const MIN_VERSION: u16 = 0x0402;
const STANDARD_V4_VERSION: u16 = 0x0407;
const FALSE_STEREO_MIN_VERSION: u16 = 0x0406;
const V5_EXTENDED_VERSION: u16 = 0x0410;
const UNKNOWN_SAMPLES_40BIT: u64 = 0x00FF_FFFF_FFFF;
const MAX_MULTICHANNEL_COUNT: usize = 256;

const FLAG_BYTES_STORED_MASK: u32 = 0x0000_0003;
const FLAG_MONO: u32 = 0x0000_0004;
const FLAG_HYBRID: u32 = 0x0000_0008;
const FLAG_JOINT_STEREO: u32 = 0x0000_0010;
const FLAG_CROSS_DECORR: u32 = 0x0000_0020;
const FLAG_HYBRID_SHAPE: u32 = 0x0000_0040;
const FLAG_FLOAT_DATA: u32 = 0x0000_0080;
const FLAG_INT32_DATA: u32 = 0x0000_0100;
const FLAG_HYBRID_BITRATE: u32 = 0x0000_0200;
const FLAG_HYBRID_BALANCE: u32 = 0x0000_0400;
const FLAG_INITIAL_BLOCK: u32 = 0x0000_0800;
const FLAG_FINAL_BLOCK: u32 = 0x0000_1000;
const FLAG_LEFT_SHIFT_SHIFT: u32 = 13;
const FLAG_LEFT_SHIFT_MASK: u32 = 0x0003_E000;
const FLAG_MAX_MAG_SHIFT: u32 = 18;
const FLAG_MAX_MAG_MASK: u32 = 0x007C_0000;
const FLAG_SRATE_SHIFT: u32 = 23;
const FLAG_SRATE_MASK: u32 = 0x0780_0000;
const FLAG_USE_IIR: u32 = 0x0800_0000;
const FLAG_RESERVED_MASK: u32 = 0x3000_0000;
const FLAG_FALSE_STEREO: u32 = 0x4000_0000;
const FLAG_DSD: u32 = 0x8000_0000;

const STANDARD_SAMPLE_RATES: [u32; 15] = [
    6000, 8000, 9600, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000, 64000, 88200, 96000,
    192000,
];

const SUB_BLOCK_FUNC_MASK: u8 = 0x3F;
const SUB_BLOCK_NON_DECODER: u8 = 0x40;
const SUB_BLOCK_LARGE: u8 = 0x80;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WavpackSpecError {
    BufferTooShort { expected: usize, actual: usize },
    InvalidMagic { actual: [u8; 4] },
    InvalidCkSize { ck_size: u32, minimum: u32 },
    UnsupportedVersion { version: u16 },
    ReservedFlagsSet { bits: u32 },
    InvalidFlagCombination { detail: String },
    VersionFeatureMismatch { version: u16, detail: String },
    HybridPairMismatch { detail: String },
    MultichannelSequence { detail: String },
    ChannelLimitExceeded { count: usize, maximum: usize },
    DuplicateChannelIndex { index: usize },
    InvalidSubBlock { detail: String },
}

impl fmt::Display for WavpackSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort { expected, actual } => {
                write!(
                    f,
                    "缓冲区长度不足：需要至少 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidMagic { actual } => {
                write!(
                    f,
                    "块标识无效：期望 wvpk，实际为 [{}, {}, {}, {}]",
                    actual[0], actual[1], actual[2], actual[3]
                )
            }
            Self::InvalidCkSize { ck_size, minimum } => {
                write!(
                    f,
                    "块体长度字段无效：最小需要 {minimum} 字节，实际 {ck_size} 字节"
                )
            }
            Self::UnsupportedVersion { version } => {
                write!(f, "不支持的 WavPack 流版本：0x{version:04x}")
            }
            Self::ReservedFlagsSet { bits } => {
                write!(f, "检测到非零保留标志位：0x{bits:08x}")
            }
            Self::InvalidFlagCombination { detail } => {
                write!(f, "块标志位组合无效：{detail}")
            }
            Self::VersionFeatureMismatch { version, detail } => {
                write!(f, "版本 0x{version:04x} 与特性不兼容：{detail}")
            }
            Self::HybridPairMismatch { detail } => {
                write!(f, "混合模式与校正文件配对失败：{detail}")
            }
            Self::MultichannelSequence { detail } => {
                write!(f, "多声道块序列校验失败：{detail}")
            }
            Self::ChannelLimitExceeded { count, maximum } => {
                write!(f, "声道数超出上限：当前 {count}，最大允许 {maximum}")
            }
            Self::DuplicateChannelIndex { index } => {
                write!(f, "存在重复的声道索引：{index}")
            }
            Self::InvalidSubBlock { detail } => {
                write!(f, "元数据子块校验失败：{detail}")
            }
        }
    }
}

impl Error for WavpackSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WavpackVersionTier {
    V4Legacy,
    V4Standard,
    V5Extended,
}

impl WavpackVersionTier {
    pub fn from_version(version: u16) -> Result<Self, WavpackSpecError> {
        if !(MIN_VERSION..=V5_EXTENDED_VERSION).contains(&version) {
            return Err(WavpackSpecError::UnsupportedVersion { version });
        }
        if version == V5_EXTENDED_VERSION {
            Ok(Self::V5Extended)
        } else if version >= STANDARD_V4_VERSION {
            Ok(Self::V4Standard)
        } else {
            Ok(Self::V4Legacy)
        }
    }

    pub fn supports_extended_40bit(self) -> bool {
        self == Self::V5Extended
    }

    pub fn supports_dsd(self) -> bool {
        self == Self::V5Extended
    }

    pub fn supports_iir_filter(self) -> bool {
        matches!(self, Self::V4Standard | Self::V5Extended)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavpackFlags {
    raw: u32,
}

impl WavpackFlags {
    pub fn from_raw(raw: u32) -> Self {
        Self { raw }
    }

    pub fn raw(self) -> u32 {
        self.raw
    }

    pub fn bytes_per_sample(self) -> u8 {
        ((self.raw & FLAG_BYTES_STORED_MASK) as u8) + 1
    }

    pub fn is_mono(self) -> bool {
        (self.raw & FLAG_MONO) != 0
    }

    pub fn is_hybrid(self) -> bool {
        (self.raw & FLAG_HYBRID) != 0
    }

    pub fn is_joint_stereo(self) -> bool {
        (self.raw & FLAG_JOINT_STEREO) != 0
    }

    pub fn is_cross_decorr(self) -> bool {
        (self.raw & FLAG_CROSS_DECORR) != 0
    }

    pub fn is_hybrid_shaping(self) -> bool {
        (self.raw & FLAG_HYBRID_SHAPE) != 0
    }

    pub fn is_float_data(self) -> bool {
        (self.raw & FLAG_FLOAT_DATA) != 0
    }

    pub fn is_int32_data(self) -> bool {
        (self.raw & FLAG_INT32_DATA) != 0
    }

    pub fn is_hybrid_bitrate(self) -> bool {
        (self.raw & FLAG_HYBRID_BITRATE) != 0
    }

    pub fn is_hybrid_balance(self) -> bool {
        (self.raw & FLAG_HYBRID_BALANCE) != 0
    }

    pub fn is_initial_block(self) -> bool {
        (self.raw & FLAG_INITIAL_BLOCK) != 0
    }

    pub fn is_final_block(self) -> bool {
        (self.raw & FLAG_FINAL_BLOCK) != 0
    }

    pub fn left_shift(self) -> u8 {
        ((self.raw & FLAG_LEFT_SHIFT_MASK) >> FLAG_LEFT_SHIFT_SHIFT) as u8
    }

    pub fn max_magnitude(self) -> u8 {
        ((self.raw & FLAG_MAX_MAG_MASK) >> FLAG_MAX_MAG_SHIFT) as u8
    }

    pub fn sample_rate_index(self) -> u8 {
        ((self.raw & FLAG_SRATE_MASK) >> FLAG_SRATE_SHIFT) as u8
    }

    pub fn standard_sample_rate(self) -> Option<u32> {
        let idx = usize::from(self.sample_rate_index());
        STANDARD_SAMPLE_RATES.get(idx).copied()
    }

    pub fn uses_iir(self) -> bool {
        (self.raw & FLAG_USE_IIR) != 0
    }

    pub fn is_false_stereo(self) -> bool {
        (self.raw & FLAG_FALSE_STEREO) != 0
    }

    pub fn is_dsd(self) -> bool {
        (self.raw & FLAG_DSD) != 0
    }

    pub fn reserved_bits(self) -> u32 {
        self.raw & FLAG_RESERVED_MASK
    }

    pub fn physical_channels(self) -> usize {
        if self.is_mono() || self.is_false_stereo() {
            1
        } else {
            2
        }
    }

    pub fn logical_channels(self) -> usize {
        if self.is_mono() { 1 } else { 2 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavpackBlockHeader {
    pub ck_id: [u8; 4],
    pub ck_size: u32,
    pub version: u16,
    pub block_index_u8: u8,
    pub total_samples_u8: u8,
    pub total_samples_low: u32,
    pub block_index_low: u32,
    pub block_samples: u32,
    pub flags: WavpackFlags,
    pub crc: u32,
}

impl WavpackBlockHeader {
    pub fn parse(bytes: &[u8]) -> Result<Self, WavpackSpecError> {
        if bytes.len() < HEADER_SIZE {
            return Err(WavpackSpecError::BufferTooShort {
                expected: HEADER_SIZE,
                actual: bytes.len(),
            });
        }
        let ck_id = [bytes[0], bytes[1], bytes[2], bytes[3]];
        let ck_size = read_u32_le(&bytes[4..8])?;
        let version = read_u16_le(&bytes[8..10])?;
        let block_index_u8 = bytes[10];
        let total_samples_u8 = bytes[11];
        let total_samples_low = read_u32_le(&bytes[12..16])?;
        let block_index_low = read_u32_le(&bytes[16..20])?;
        let block_samples = read_u32_le(&bytes[20..24])?;
        let flags = WavpackFlags::from_raw(read_u32_le(&bytes[24..28])?);
        let crc = read_u32_le(&bytes[28..32])?;

        let header = Self {
            ck_id,
            ck_size,
            version,
            block_index_u8,
            total_samples_u8,
            total_samples_low,
            block_index_low,
            block_samples,
            flags,
            crc,
        };
        header.validate()?;
        Ok(header)
    }

    pub fn encode(&self) -> Result<[u8; HEADER_SIZE], WavpackSpecError> {
        self.validate()?;
        let mut out = [0u8; HEADER_SIZE];
        out[0..4].copy_from_slice(&self.ck_id);
        out[4..8].copy_from_slice(&self.ck_size.to_le_bytes());
        out[8..10].copy_from_slice(&self.version.to_le_bytes());
        out[10] = self.block_index_u8;
        out[11] = self.total_samples_u8;
        out[12..16].copy_from_slice(&self.total_samples_low.to_le_bytes());
        out[16..20].copy_from_slice(&self.block_index_low.to_le_bytes());
        out[20..24].copy_from_slice(&self.block_samples.to_le_bytes());
        out[24..28].copy_from_slice(&self.flags.raw().to_le_bytes());
        out[28..32].copy_from_slice(&self.crc.to_le_bytes());
        Ok(out)
    }

    pub fn full_block_index(&self) -> u64 {
        (u64::from(self.block_index_u8) << 32) | u64::from(self.block_index_low)
    }

    pub fn full_total_samples(&self) -> Option<u64> {
        let value = (u64::from(self.total_samples_u8) << 32) | u64::from(self.total_samples_low);
        if value == UNKNOWN_SAMPLES_40BIT
            || (self.version < V5_EXTENDED_VERSION && self.total_samples_low == u32::MAX)
        {
            None
        } else {
            Some(value)
        }
    }

    pub fn payload_len(&self) -> usize {
        self.ck_size.saturating_sub(MIN_CK_SIZE) as usize
    }

    pub fn total_block_len(&self) -> Option<usize> {
        let total = u64::from(self.ck_size).checked_add(8)?;
        usize::try_from(total).ok()
    }

    pub fn validate(&self) -> Result<(), WavpackSpecError> {
        if self.ck_id != WAVPACK_MAGIC {
            return Err(WavpackSpecError::InvalidMagic { actual: self.ck_id });
        }
        if self.ck_size < MIN_CK_SIZE {
            return Err(WavpackSpecError::InvalidCkSize {
                ck_size: self.ck_size,
                minimum: MIN_CK_SIZE,
            });
        }
        let tier = WavpackVersionTier::from_version(self.version)?;
        let reserved = self.flags.reserved_bits();
        if reserved != 0 {
            return Err(WavpackSpecError::ReservedFlagsSet { bits: reserved });
        }
        validate_flag_semantics(self.flags)?;
        validate_version_features(self, tier)?;
        Ok(())
    }
}

fn validate_flag_semantics(flags: WavpackFlags) -> Result<(), WavpackSpecError> {
    if flags.is_mono() && flags.is_joint_stereo() {
        return Err(WavpackSpecError::InvalidFlagCombination {
            detail: String::from("单声道块不能启用联合立体声"),
        });
    }
    if flags.is_mono() && flags.is_false_stereo() {
        return Err(WavpackSpecError::InvalidFlagCombination {
            detail: String::from("单声道块不能标记为伪立体声"),
        });
    }
    if flags.is_false_stereo() && flags.is_joint_stereo() {
        return Err(WavpackSpecError::InvalidFlagCombination {
            detail: String::from("伪立体声块不能启用联合立体声"),
        });
    }
    if !flags.is_hybrid()
        && (flags.is_hybrid_shaping() || flags.is_hybrid_bitrate() || flags.is_hybrid_balance())
    {
        return Err(WavpackSpecError::InvalidFlagCombination {
            detail: String::from("非混合模式块不能设置混合噪声整形、码率或平衡标志"),
        });
    }
    if flags.is_dsd() && flags.is_float_data() {
        return Err(WavpackSpecError::InvalidFlagCombination {
            detail: String::from("DSD 块不能同时标记为浮点采样"),
        });
    }
    if flags.is_dsd() && flags.is_hybrid() {
        return Err(WavpackSpecError::InvalidFlagCombination {
            detail: String::from("DSD 块不支持混合有损模式"),
        });
    }
    if flags.is_float_data() && flags.bytes_per_sample() != 4 {
        return Err(WavpackSpecError::InvalidFlagCombination {
            detail: String::from("浮点采样块必须使用 4 字节每采样存储"),
        });
    }
    if flags.left_shift() >= 32 {
        return Err(WavpackSpecError::InvalidFlagCombination {
            detail: String::from("左移位数超出有效范围"),
        });
    }
    Ok(())
}

fn validate_version_features(
    header: &WavpackBlockHeader,
    tier: WavpackVersionTier,
) -> Result<(), WavpackSpecError> {
    if (header.block_index_u8 != 0 || header.total_samples_u8 != 0)
        && !tier.supports_extended_40bit()
    {
        return Err(WavpackSpecError::VersionFeatureMismatch {
            version: header.version,
            detail: String::from("40 位块索引或总采样数扩展仅在版本 0x0410 受支持"),
        });
    }
    if header.flags.is_dsd() && !tier.supports_dsd() {
        return Err(WavpackSpecError::VersionFeatureMismatch {
            version: header.version,
            detail: String::from("DSD 标志仅在版本 0x0410 受支持"),
        });
    }
    if header.flags.is_false_stereo() && header.version < FALSE_STEREO_MIN_VERSION {
        return Err(WavpackSpecError::VersionFeatureMismatch {
            version: header.version,
            detail: String::from("伪立体声标志需要版本不低于 0x0406"),
        });
    }
    if header.flags.uses_iir() && !tier.supports_iir_filter() {
        return Err(WavpackSpecError::VersionFeatureMismatch {
            version: header.version,
            detail: String::from("IIR 滤波器标志需要版本不低于 0x0407"),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionCompatReport {
    pub version: u16,
    pub tier: WavpackVersionTier,
    pub uses_extended_40bit: bool,
    pub uses_dsd: bool,
    pub uses_false_stereo: bool,
    pub uses_iir: bool,
    pub minimum_decoder_version: u16,
}

pub fn evaluate_version_compat(
    header: &WavpackBlockHeader,
) -> Result<VersionCompatReport, WavpackSpecError> {
    header.validate()?;
    let tier = WavpackVersionTier::from_version(header.version)?;
    let uses_extended_40bit = header.block_index_u8 != 0 || header.total_samples_u8 != 0;
    let uses_dsd = header.flags.is_dsd();
    let uses_false_stereo = header.flags.is_false_stereo();
    let uses_iir = header.flags.uses_iir();

    let mut minimum_decoder_version = MIN_VERSION;
    if uses_false_stereo && minimum_decoder_version < FALSE_STEREO_MIN_VERSION {
        minimum_decoder_version = FALSE_STEREO_MIN_VERSION;
    }
    if uses_iir && minimum_decoder_version < STANDARD_V4_VERSION {
        minimum_decoder_version = STANDARD_V4_VERSION;
    }
    if (uses_extended_40bit || uses_dsd) && minimum_decoder_version < V5_EXTENDED_VERSION {
        minimum_decoder_version = V5_EXTENDED_VERSION;
    }

    Ok(VersionCompatReport {
        version: header.version,
        tier,
        uses_extended_40bit,
        uses_dsd,
        uses_false_stereo,
        uses_iir,
        minimum_decoder_version,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HybridPairStatus {
    pub block_index: u64,
    pub block_samples: u32,
    pub restores_lossless: bool,
    pub wv_crc: u32,
    pub wvc_crc: u32,
    pub sample_rate: Option<u32>,
    pub bytes_per_sample: u8,
}

pub fn validate_hybrid_pair(
    wv: &WavpackBlockHeader,
    wvc: &WavpackBlockHeader,
) -> Result<HybridPairStatus, WavpackSpecError> {
    wv.validate()?;
    wvc.validate()?;

    if !wv.flags.is_hybrid() {
        return Err(WavpackSpecError::HybridPairMismatch {
            detail: String::from("主文件为纯无损块，不应配对校正文件"),
        });
    }
    if !wvc.flags.is_hybrid() {
        return Err(WavpackSpecError::HybridPairMismatch {
            detail: String::from("校正文件未设置混合模式标志"),
        });
    }
    if wv.version != wvc.version {
        return Err(WavpackSpecError::HybridPairMismatch {
            detail: format!(
                "流版本不一致：主文件 0x{:04x}，校正文件 0x{:04x}",
                wv.version, wvc.version
            ),
        });
    }
    if wv.full_block_index() != wvc.full_block_index() {
        return Err(WavpackSpecError::HybridPairMismatch {
            detail: format!(
                "块索引不一致：主文件 {}，校正文件 {}",
                wv.full_block_index(),
                wvc.full_block_index()
            ),
        });
    }
    if wv.block_samples != wvc.block_samples {
        return Err(WavpackSpecError::HybridPairMismatch {
            detail: format!(
                "块采样数不一致：主文件 {}，校正文件 {}",
                wv.block_samples, wvc.block_samples
            ),
        });
    }
    if wv.full_total_samples() != wvc.full_total_samples() {
        return Err(WavpackSpecError::HybridPairMismatch {
            detail: String::from("总采样数声明不一致"),
        });
    }
    if wv.flags.is_mono() != wvc.flags.is_mono() {
        return Err(WavpackSpecError::HybridPairMismatch {
            detail: String::from("单声道标志不一致"),
        });
    }
    if wv.flags.bytes_per_sample() != wvc.flags.bytes_per_sample() {
        return Err(WavpackSpecError::HybridPairMismatch {
            detail: String::from("每采样字节数不一致"),
        });
    }
    if wv.flags.sample_rate_index() != wvc.flags.sample_rate_index() {
        return Err(WavpackSpecError::HybridPairMismatch {
            detail: String::from("采样率索引不一致"),
        });
    }
    if wv.flags.is_float_data() != wvc.flags.is_float_data()
        || wv.flags.is_int32_data() != wvc.flags.is_int32_data()
        || wv.flags.is_dsd() != wvc.flags.is_dsd()
    {
        return Err(WavpackSpecError::HybridPairMismatch {
            detail: String::from("采样格式标志不一致"),
        });
    }
    if wv.flags.is_initial_block() != wvc.flags.is_initial_block()
        || wv.flags.is_final_block() != wvc.flags.is_final_block()
    {
        return Err(WavpackSpecError::HybridPairMismatch {
            detail: String::from("多声道首尾块边界标志不一致"),
        });
    }

    Ok(HybridPairStatus {
        block_index: wv.full_block_index(),
        block_samples: wv.block_samples,
        restores_lossless: true,
        wv_crc: wv.crc,
        wvc_crc: wvc.crc,
        sample_rate: wv.flags.standard_sample_rate(),
        bytes_per_sample: wv.flags.bytes_per_sample(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelBlockEntry {
    pub sequence_order: usize,
    pub logical_channels: usize,
    pub physical_channels: usize,
    pub is_false_stereo: bool,
    pub crc: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultichannelAssembly {
    pub block_index: u64,
    pub block_samples: u32,
    pub version: u16,
    pub sample_rate_index: u8,
    pub is_hybrid: bool,
    pub total_logical_channels: usize,
    pub total_physical_channels: usize,
    pub entries: BTreeMap<usize, ChannelBlockEntry>,
    pub assigned_channels: BTreeSet<usize>,
}

pub fn assemble_multichannel_group(
    blocks: &[WavpackBlockHeader],
) -> Result<MultichannelAssembly, WavpackSpecError> {
    if blocks.is_empty() {
        return Err(WavpackSpecError::MultichannelSequence {
            detail: String::from("块序列为空"),
        });
    }

    let first = &blocks[0];
    first.validate()?;
    if !first.flags.is_initial_block() {
        return Err(WavpackSpecError::MultichannelSequence {
            detail: String::from("首个块必须设置 INITIAL_BLOCK 标志"),
        });
    }

    let block_index = first.full_block_index();
    let block_samples = first.block_samples;
    let version = first.version;
    let sample_rate_index = first.flags.sample_rate_index();
    let is_hybrid = first.flags.is_hybrid();

    let mut entries = BTreeMap::new();
    let mut assigned_channels = BTreeSet::new();
    let mut total_logical_channels = 0usize;
    let mut total_physical_channels = 0usize;
    let mut saw_final = false;

    for (order, block) in blocks.iter().enumerate() {
        block.validate()?;
        if saw_final {
            return Err(WavpackSpecError::MultichannelSequence {
                detail: String::from("FINAL_BLOCK 之后不允许继续追加声道块"),
            });
        }
        if order > 0 && block.flags.is_initial_block() {
            return Err(WavpackSpecError::MultichannelSequence {
                detail: String::from("同一声道组内出现重复的 INITIAL_BLOCK 标志"),
            });
        }
        if block.full_block_index() != block_index {
            return Err(WavpackSpecError::MultichannelSequence {
                detail: format!(
                    "声道块索引不一致：期望 {block_index}，实际 {}",
                    block.full_block_index()
                ),
            });
        }
        if block.block_samples != block_samples {
            return Err(WavpackSpecError::MultichannelSequence {
                detail: format!(
                    "声道块采样数不一致：期望 {block_samples}，实际 {}",
                    block.block_samples
                ),
            });
        }
        if block.version != version {
            return Err(WavpackSpecError::MultichannelSequence {
                detail: format!(
                    "声道块版本不一致：期望 0x{version:04x}，实际 0x{:04x}",
                    block.version
                ),
            });
        }
        if block.flags.sample_rate_index() != sample_rate_index {
            return Err(WavpackSpecError::MultichannelSequence {
                detail: String::from("声道块采样率索引不一致"),
            });
        }
        if block.flags.is_hybrid() != is_hybrid {
            return Err(WavpackSpecError::MultichannelSequence {
                detail: String::from("声道块混合模式标志不一致"),
            });
        }

        let logical = block.flags.logical_channels();
        let physical = block.flags.physical_channels();
        let next_total = total_logical_channels.saturating_add(logical);
        if next_total > MAX_MULTICHANNEL_COUNT {
            return Err(WavpackSpecError::ChannelLimitExceeded {
                count: next_total,
                maximum: MAX_MULTICHANNEL_COUNT,
            });
        }

        for offset in 0..logical {
            let channel_idx = total_logical_channels + offset;
            if !assigned_channels.insert(channel_idx) {
                return Err(WavpackSpecError::DuplicateChannelIndex { index: channel_idx });
            }
        }

        total_logical_channels = next_total;
        total_physical_channels = total_physical_channels.saturating_add(physical);
        entries.insert(
            order,
            ChannelBlockEntry {
                sequence_order: order,
                logical_channels: logical,
                physical_channels: physical,
                is_false_stereo: block.flags.is_false_stereo(),
                crc: block.crc,
            },
        );

        if block.flags.is_final_block() {
            saw_final = true;
        }
    }

    if !saw_final {
        return Err(WavpackSpecError::MultichannelSequence {
            detail: String::from("声道组末尾缺少 FINAL_BLOCK 标志"),
        });
    }

    Ok(MultichannelAssembly {
        block_index,
        block_samples,
        version,
        sample_rate_index,
        is_hybrid,
        total_logical_channels,
        total_physical_channels,
        entries,
        assigned_channels,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavpackSubBlockHeader {
    pub raw_id: u8,
    pub function_id: u8,
    pub non_decoder: bool,
    pub large: bool,
    pub word_count: usize,
    pub header_len: usize,
    pub payload_bytes: usize,
    pub odd_size_padded: bool,
}

impl WavpackSubBlockHeader {
    pub fn parse(bytes: &[u8]) -> Result<Self, WavpackSpecError> {
        if bytes.len() < 2 {
            return Err(WavpackSpecError::InvalidSubBlock {
                detail: String::from("子块头长度不足 2 字节"),
            });
        }
        let raw_id = bytes[0];
        let function_id = raw_id & SUB_BLOCK_FUNC_MASK;
        let non_decoder = (raw_id & SUB_BLOCK_NON_DECODER) != 0;
        let large = (raw_id & SUB_BLOCK_LARGE) != 0;
        let odd_size_padded = (raw_id & 0x40) == 0 && function_id == 0x20;

        let (word_count, header_len) = if large {
            if bytes.len() < 4 {
                return Err(WavpackSpecError::InvalidSubBlock {
                    detail: String::from("大尺寸子块头长度不足 4 字节"),
                });
            }
            let count = usize::from(bytes[1])
                | (usize::from(bytes[2]) << 8)
                | (usize::from(bytes[3]) << 16);
            (count, 4usize)
        } else {
            (usize::from(bytes[1]), 2usize)
        };

        let payload_bytes =
            word_count
                .checked_mul(2)
                .ok_or_else(|| WavpackSpecError::InvalidSubBlock {
                    detail: String::from("子块数据长度计算溢出"),
                })?;

        let total_needed = header_len.checked_add(payload_bytes).ok_or_else(|| {
            WavpackSpecError::InvalidSubBlock {
                detail: String::from("子块总长度计算溢出"),
            }
        })?;

        if bytes.len() < total_needed {
            return Err(WavpackSpecError::InvalidSubBlock {
                detail: format!(
                    "子块数据被截断：需要 {total_needed} 字节，实际 {} 字节",
                    bytes.len()
                ),
            });
        }

        Ok(Self {
            raw_id,
            function_id,
            non_decoder,
            large,
            word_count,
            header_len,
            payload_bytes,
            odd_size_padded,
        })
    }
}

fn read_u16_le(slice: &[u8]) -> Result<u16, WavpackSpecError> {
    if slice.len() < 2 {
        return Err(WavpackSpecError::BufferTooShort {
            expected: 2,
            actual: slice.len(),
        });
    }
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(slice: &[u8]) -> Result<u32, WavpackSpecError> {
    if slice.len() < 4 {
        return Err(WavpackSpecError::BufferTooShort {
            expected: 4,
            actual: slice.len(),
        });
    }
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

#[cfg(test)]
mod tests;
