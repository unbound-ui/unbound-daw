use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAGIC_BYTES: [u8; 4] = *b"wvpk";
const HEADER_SIZE: usize = 32;
const MIN_CK_SIZE: u32 = 24;
const MAX_CK_SIZE: u32 = 16 * 1024 * 1024;
const MIN_SUPPORTED_VERSION: u16 = 0x0402;
const MAX_SUPPORTED_VERSION: u16 = 0x0410;
const UNKNOWN_TOTAL_SAMPLES_40BIT: u64 = 0xFF_FFFF_FFFF;
const CUSTOM_SAMPLE_RATE_INDEX: u8 = 15;

const FLAG_BYTES_MASK: u32 = 0x0000_0003;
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
const FLAG_SHIFT_MASK: u32 = 0x0003_E000;
const FLAG_SHIFT_SHIFT: u32 = 13;
const FLAG_MAG_MASK: u32 = 0x007C_0000;
const FLAG_MAG_SHIFT: u32 = 18;
const FLAG_SRATE_MASK: u32 = 0x0780_0000;
const FLAG_SRATE_SHIFT: u32 = 23;
const FLAG_FALSE_STEREO: u32 = 0x0800_0000;
const FLAG_RESERVED_28: u32 = 0x1000_0000;
const FLAG_DSD_DATA: u32 = 0x2000_0000;
const FLAG_HAS_CHECKSUM: u32 = 0x4000_0000;
const FLAG_NEW_HIGH: u32 = 0x8000_0000;

const STANDARD_SAMPLE_RATES: [u32; 15] = [
    6_000, 8_000, 9_600, 11_025, 12_000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000, 64_000,
    88_200, 96_000, 192_000,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WavPackStreamKind {
    Lossless,
    HybridLossy,
    HybridCorrection,
    DsdLossless,
    MetadataOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavPackFlags {
    pub raw: u32,
}

impl WavPackFlags {
    pub fn from_raw(raw: u32) -> Self {
        Self { raw }
    }

    pub fn bytes_per_sample(&self) -> u8 {
        ((self.raw & FLAG_BYTES_MASK) + 1) as u8
    }

    pub fn bit_depth(&self) -> u8 {
        self.bytes_per_sample() * 8
    }

    pub fn is_mono(&self) -> bool {
        (self.raw & FLAG_MONO) != 0
    }

    pub fn is_hybrid(&self) -> bool {
        (self.raw & FLAG_HYBRID) != 0
    }

    pub fn is_joint_stereo(&self) -> bool {
        (self.raw & FLAG_JOINT_STEREO) != 0
    }

    pub fn is_cross_decorr(&self) -> bool {
        (self.raw & FLAG_CROSS_DECORR) != 0
    }

    pub fn is_hybrid_shape(&self) -> bool {
        (self.raw & FLAG_HYBRID_SHAPE) != 0
    }

    pub fn is_float_data(&self) -> bool {
        (self.raw & FLAG_FLOAT_DATA) != 0
    }

    pub fn is_int32_data(&self) -> bool {
        (self.raw & FLAG_INT32_DATA) != 0
    }

    pub fn is_hybrid_bitrate(&self) -> bool {
        (self.raw & FLAG_HYBRID_BITRATE) != 0
    }

    pub fn is_hybrid_balance(&self) -> bool {
        (self.raw & FLAG_HYBRID_BALANCE) != 0
    }

    pub fn is_initial_block(&self) -> bool {
        (self.raw & FLAG_INITIAL_BLOCK) != 0
    }

    pub fn is_final_block(&self) -> bool {
        (self.raw & FLAG_FINAL_BLOCK) != 0
    }

    pub fn shift_bits(&self) -> u8 {
        ((self.raw & FLAG_SHIFT_MASK) >> FLAG_SHIFT_SHIFT) as u8
    }

    pub fn max_magnitude(&self) -> u8 {
        ((self.raw & FLAG_MAG_MASK) >> FLAG_MAG_SHIFT) as u8
    }

    pub fn sample_rate_index(&self) -> u8 {
        ((self.raw & FLAG_SRATE_MASK) >> FLAG_SRATE_SHIFT) as u8
    }

    pub fn standard_sample_rate(&self) -> Option<u32> {
        let idx = self.sample_rate_index() as usize;
        STANDARD_SAMPLE_RATES.get(idx).copied()
    }

    pub fn is_false_stereo(&self) -> bool {
        (self.raw & FLAG_FALSE_STEREO) != 0
    }

    pub fn has_reserved_flag(&self) -> bool {
        (self.raw & FLAG_RESERVED_28) != 0
    }

    pub fn is_dsd_data(&self) -> bool {
        (self.raw & FLAG_DSD_DATA) != 0
    }

    pub fn has_checksum(&self) -> bool {
        (self.raw & FLAG_HAS_CHECKSUM) != 0
    }

    pub fn is_new_high(&self) -> bool {
        (self.raw & FLAG_NEW_HIGH) != 0
    }

    pub fn validate(&self, block_samples: u32) -> Result<(), WavPackHeaderError> {
        if self.has_reserved_flag() {
            return Err(WavPackHeaderError::ReservedFlagSet(self.raw));
        }
        if !self.is_hybrid()
            && (self.is_hybrid_shape() || self.is_hybrid_bitrate() || self.is_hybrid_balance())
        {
            return Err(WavPackHeaderError::HybridSubflagWithoutHybrid(self.raw));
        }
        if self.is_mono() && (self.is_joint_stereo() || self.is_false_stereo()) {
            return Err(WavPackHeaderError::MonoStereoFlagConflict(self.raw));
        }
        if self.is_mono() && self.is_cross_decorr() {
            return Err(WavPackHeaderError::MonoCrossDecorrConflict(self.raw));
        }
        if self.is_float_data() && self.is_int32_data() {
            return Err(WavPackHeaderError::FloatInt32Conflict(self.raw));
        }
        if self.is_float_data() && self.bytes_per_sample() != 4 {
            return Err(WavPackHeaderError::InvalidFloatSampleWidth(
                self.bytes_per_sample(),
            ));
        }
        if self.is_dsd_data() && (self.is_float_data() || self.is_int32_data()) {
            return Err(WavPackHeaderError::DsdPcmFlagConflict(self.raw));
        }
        if self.is_dsd_data() && self.is_hybrid() {
            return Err(WavPackHeaderError::DsdHybridNotAllowed);
        }
        if self.sample_rate_index() > CUSTOM_SAMPLE_RATE_INDEX {
            return Err(WavPackHeaderError::InvalidSampleRateIndex(
                self.sample_rate_index(),
            ));
        }
        if block_samples > 0 && self.max_magnitude() > 31 {
            return Err(WavPackHeaderError::InvalidMagnitude(self.max_magnitude()));
        }
        if self.shift_bits() > 31 {
            return Err(WavPackHeaderError::InvalidShiftBits(self.shift_bits()));
        }
        Ok(())
    }

    pub fn active_flag_names(&self) -> BTreeSet<&'static str> {
        let mut names = BTreeSet::new();
        if self.is_mono() {
            names.insert("mono");
        }
        if self.is_hybrid() {
            names.insert("hybrid");
        }
        if self.is_joint_stereo() {
            names.insert("joint_stereo");
        }
        if self.is_cross_decorr() {
            names.insert("cross_decorr");
        }
        if self.is_hybrid_shape() {
            names.insert("hybrid_shape");
        }
        if self.is_float_data() {
            names.insert("float_data");
        }
        if self.is_int32_data() {
            names.insert("int32_data");
        }
        if self.is_hybrid_bitrate() {
            names.insert("hybrid_bitrate");
        }
        if self.is_hybrid_balance() {
            names.insert("hybrid_balance");
        }
        if self.is_initial_block() {
            names.insert("initial_block");
        }
        if self.is_final_block() {
            names.insert("final_block");
        }
        if self.is_false_stereo() {
            names.insert("false_stereo");
        }
        if self.is_dsd_data() {
            names.insert("dsd_data");
        }
        if self.has_checksum() {
            names.insert("has_checksum");
        }
        if self.is_new_high() {
            names.insert("new_high");
        }
        names
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavPackBlockHeader {
    pub ck_id: [u8; 4],
    pub ck_size: u32,
    pub version: u16,
    pub block_index_u8: u8,
    pub total_samples_u8: u8,
    pub total_samples_low: u32,
    pub block_index_low: u32,
    pub block_samples: u32,
    pub flags: WavPackFlags,
    pub crc: u32,
}

impl WavPackBlockHeader {
    pub fn total_samples(&self) -> Option<u64> {
        let combined = ((self.total_samples_u8 as u64) << 32) | (self.total_samples_low as u64);
        if combined == UNKNOWN_TOTAL_SAMPLES_40BIT {
            None
        } else {
            Some(combined)
        }
    }

    pub fn block_index(&self) -> u64 {
        ((self.block_index_u8 as u64) << 32) | (self.block_index_low as u64)
    }

    pub fn end_sample_index(&self) -> Result<u64, WavPackHeaderError> {
        self.block_index()
            .checked_add(self.block_samples as u64)
            .ok_or(WavPackHeaderError::SampleIndexOverflow)
    }

    pub fn payload_size(&self) -> u32 {
        self.ck_size.saturating_sub(MIN_CK_SIZE)
    }

    pub fn classify_stream(&self, is_correction_stream: bool) -> WavPackStreamKind {
        if self.block_samples == 0 {
            return WavPackStreamKind::MetadataOnly;
        }
        if self.flags.is_dsd_data() {
            return WavPackStreamKind::DsdLossless;
        }
        if self.flags.is_hybrid() {
            if is_correction_stream {
                WavPackStreamKind::HybridCorrection
            } else {
                WavPackStreamKind::HybridLossy
            }
        } else {
            WavPackStreamKind::Lossless
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WavPackHeaderError {
    BufferTooShort {
        actual: usize,
        expected: usize,
    },
    InvalidMagic([u8; 4]),
    InvalidChunkSize(u32),
    UnsupportedVersion(u16),
    ReservedFlagSet(u32),
    HybridSubflagWithoutHybrid(u32),
    MonoStereoFlagConflict(u32),
    MonoCrossDecorrConflict(u32),
    FloatInt32Conflict(u32),
    InvalidFloatSampleWidth(u8),
    DsdPcmFlagConflict(u32),
    DsdHybridNotAllowed,
    InvalidSampleRateIndex(u8),
    InvalidMagnitude(u8),
    InvalidShiftBits(u8),
    SampleIndexOverflow,
    TotalSamplesExceeded {
        end_index: u64,
        total_samples: u64,
    },
    HybridPairFlagMissing,
    HybridPairMismatch(&'static str),
    SequenceNotStarted,
    SequenceGap {
        expected: u64,
        actual: u64,
    },
    SequenceTotalSamplesMismatch {
        expected: Option<u64>,
        actual: Option<u64>,
    },
    SequenceSampleRateMismatch {
        expected: u8,
        actual: u8,
    },
    SequenceChannelModeMismatch {
        expected_mono: bool,
        actual_mono: bool,
    },
    SequenceAlreadyFinalized,
    SequenceMissingInitialBlock,
    SequenceMissingFinalBlock,
}

impl fmt::Display for WavPackHeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort { actual, expected } => {
                write!(
                    f,
                    "块头缓冲区长度不足：实际 {actual} 字节，至少需要 {expected} 字节"
                )
            }
            Self::InvalidMagic(magic) => {
                write!(f, "无效的块头魔数：{magic:?}，期望 wvpk")
            }
            Self::InvalidChunkSize(size) => {
                write!(
                    f,
                    "无效的块大小 ck_size：{size}，必须在 {MIN_CK_SIZE} 到 {MAX_CK_SIZE} 之间"
                )
            }
            Self::UnsupportedVersion(version) => {
                write!(
                    f,
                    "不支持的格式版本：0x{version:04x}，允许范围为 0x{MIN_SUPPORTED_VERSION:04x} 至 0x{MAX_SUPPORTED_VERSION:04x}"
                )
            }
            Self::ReservedFlagSet(raw) => {
                write!(f, "检测到保留标志位被置位：0x{raw:08x}")
            }
            Self::HybridSubflagWithoutHybrid(raw) => {
                write!(f, "未启用混合模式标志却设置了混合子标志：0x{raw:08x}")
            }
            Self::MonoStereoFlagConflict(raw) => {
                write!(f, "单声道标志与联合立体声或伪立体声标志冲突：0x{raw:08x}")
            }
            Self::MonoCrossDecorrConflict(raw) => {
                write!(f, "单声道标志与交叉去相关标志冲突：0x{raw:08x}")
            }
            Self::FloatInt32Conflict(raw) => {
                write!(f, "浮点标志与 32 位整数标志冲突：0x{raw:08x}")
            }
            Self::InvalidFloatSampleWidth(width) => {
                write!(f, "浮点采样必须为 4 字节宽度，当前为 {width} 字节")
            }
            Self::DsdPcmFlagConflict(raw) => {
                write!(f, "DSD 标志与 PCM 浮点或 32 位整数标志冲突：0x{raw:08x}")
            }
            Self::DsdHybridNotAllowed => write!(f, "DSD 音频块不允许启用混合有损模式"),
            Self::InvalidSampleRateIndex(idx) => {
                write!(
                    f,
                    "无效的采样率索引：{idx}，合法范围为 0 到 {CUSTOM_SAMPLE_RATE_INDEX}"
                )
            }
            Self::InvalidMagnitude(mag) => {
                write!(f, "无效的最大幅值字段：{mag}，合法范围为 0 到 31")
            }
            Self::InvalidShiftBits(shift) => {
                write!(f, "无效的左移位数字段：{shift}，合法范围为 0 到 31")
            }
            Self::SampleIndexOverflow => write!(f, "块起始索引与采样数相加发生整数溢出"),
            Self::TotalSamplesExceeded {
                end_index,
                total_samples,
            } => {
                write!(f, "块结束采样位置 {end_index} 超过总采样数 {total_samples}")
            }
            Self::HybridPairFlagMissing => {
                write!(f, "混合流配对校验要求主块与修正块均启用混合模式标志")
            }
            Self::HybridPairMismatch(field) => write!(f, "混合主块与修正块在字段 {field} 上不一致"),
            Self::SequenceNotStarted => write!(f, "块序列尚未接收初始块"),
            Self::SequenceGap { expected, actual } => {
                write!(f, "块序列索引不连续：期望 {expected}，实际 {actual}")
            }
            Self::SequenceTotalSamplesMismatch { expected, actual } => {
                write!(
                    f,
                    "块序列总采样数不一致：期望 {expected:?}，实际 {actual:?}"
                )
            }
            Self::SequenceSampleRateMismatch { expected, actual } => {
                write!(f, "块序列采样率索引不一致：期望 {expected}，实际 {actual}")
            }
            Self::SequenceChannelModeMismatch {
                expected_mono,
                actual_mono,
            } => {
                write!(
                    f,
                    "块序列声道模式不一致：期望单声道={expected_mono}，实际单声道={actual_mono}"
                )
            }
            Self::SequenceAlreadyFinalized => write!(f, "块序列已包含最终块，不能继续追加音频块"),
            Self::SequenceMissingInitialBlock => write!(f, "块序列首块必须标记初始块标志"),
            Self::SequenceMissingFinalBlock => write!(f, "块序列尚未包含最终块，校验未完成"),
        }
    }
}

impl Error for WavPackHeaderError {}

pub fn header_byte_len() -> usize {
    HEADER_SIZE
}

pub fn parse_block_header(bytes: &[u8]) -> Result<WavPackBlockHeader, WavPackHeaderError> {
    if bytes.len() < HEADER_SIZE {
        return Err(WavPackHeaderError::BufferTooShort {
            actual: bytes.len(),
            expected: HEADER_SIZE,
        });
    }
    let ck_id = [bytes[0], bytes[1], bytes[2], bytes[3]];
    let ck_size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let version = u16::from_le_bytes([bytes[8], bytes[9]]);
    let block_index_u8 = bytes[10];
    let total_samples_u8 = bytes[11];
    let total_samples_low = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    let block_index_low = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let block_samples = u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    let flags_raw = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
    let crc = u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]);

    let header = WavPackBlockHeader {
        ck_id,
        ck_size,
        version,
        block_index_u8,
        total_samples_u8,
        total_samples_low,
        block_index_low,
        block_samples,
        flags: WavPackFlags::from_raw(flags_raw),
        crc,
    };
    validate_block_header(&header)?;
    Ok(header)
}

pub fn encode_block_header(header: &WavPackBlockHeader) -> Result<[u8; 32], WavPackHeaderError> {
    validate_block_header(header)?;
    let mut out = [0u8; HEADER_SIZE];
    out[0..4].copy_from_slice(&header.ck_id);
    out[4..8].copy_from_slice(&header.ck_size.to_le_bytes());
    out[8..10].copy_from_slice(&header.version.to_le_bytes());
    out[10] = header.block_index_u8;
    out[11] = header.total_samples_u8;
    out[12..16].copy_from_slice(&header.total_samples_low.to_le_bytes());
    out[16..20].copy_from_slice(&header.block_index_low.to_le_bytes());
    out[20..24].copy_from_slice(&header.block_samples.to_le_bytes());
    out[24..28].copy_from_slice(&header.flags.raw.to_le_bytes());
    out[28..32].copy_from_slice(&header.crc.to_le_bytes());
    Ok(out)
}

pub fn validate_block_header(header: &WavPackBlockHeader) -> Result<(), WavPackHeaderError> {
    if header.ck_id != MAGIC_BYTES {
        return Err(WavPackHeaderError::InvalidMagic(header.ck_id));
    }
    if header.ck_size < MIN_CK_SIZE || header.ck_size > MAX_CK_SIZE {
        return Err(WavPackHeaderError::InvalidChunkSize(header.ck_size));
    }
    if header.version < MIN_SUPPORTED_VERSION || header.version > MAX_SUPPORTED_VERSION {
        return Err(WavPackHeaderError::UnsupportedVersion(header.version));
    }
    header.flags.validate(header.block_samples)?;
    let end_index = header.end_sample_index()?;
    if let Some(total) = header.total_samples()
        && end_index > total
    {
        return Err(WavPackHeaderError::TotalSamplesExceeded {
            end_index,
            total_samples: total,
        });
    }
    Ok(())
}

pub fn validate_hybrid_pair(
    lossy: &WavPackBlockHeader,
    correction: &WavPackBlockHeader,
) -> Result<(), WavPackHeaderError> {
    validate_block_header(lossy)?;
    validate_block_header(correction)?;
    if !lossy.flags.is_hybrid() || !correction.flags.is_hybrid() {
        return Err(WavPackHeaderError::HybridPairFlagMissing);
    }
    if lossy.version != correction.version {
        return Err(WavPackHeaderError::HybridPairMismatch("version"));
    }
    if lossy.block_index() != correction.block_index() {
        return Err(WavPackHeaderError::HybridPairMismatch("block_index"));
    }
    if lossy.block_samples != correction.block_samples {
        return Err(WavPackHeaderError::HybridPairMismatch("block_samples"));
    }
    if lossy.total_samples() != correction.total_samples() {
        return Err(WavPackHeaderError::HybridPairMismatch("total_samples"));
    }
    if lossy.flags.sample_rate_index() != correction.flags.sample_rate_index() {
        return Err(WavPackHeaderError::HybridPairMismatch("sample_rate_index"));
    }
    if lossy.flags.bytes_per_sample() != correction.flags.bytes_per_sample() {
        return Err(WavPackHeaderError::HybridPairMismatch("bytes_per_sample"));
    }
    if lossy.flags.is_mono() != correction.flags.is_mono() {
        return Err(WavPackHeaderError::HybridPairMismatch("mono"));
    }
    if lossy.crc != correction.crc {
        return Err(WavPackHeaderError::HybridPairMismatch("crc"));
    }
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct WavPackSequenceValidator {
    started: bool,
    finalized: bool,
    expected_next_index: u64,
    total_samples: Option<u64>,
    sample_rate_index: Option<u8>,
    is_mono: Option<bool>,
    block_count: usize,
    stream_kind_counts: BTreeMap<WavPackStreamKind, usize>,
}

impl WavPackSequenceValidator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_block(
        &mut self,
        header: &WavPackBlockHeader,
        is_correction_stream: bool,
    ) -> Result<(), WavPackHeaderError> {
        if self.finalized {
            return Err(WavPackHeaderError::SequenceAlreadyFinalized);
        }
        validate_block_header(header)?;
        let idx = header.block_index();
        let total = header.total_samples();
        let srate_idx = header.flags.sample_rate_index();
        let mono = header.flags.is_mono();

        if !self.started {
            if !header.flags.is_initial_block() && header.block_samples > 0 {
                return Err(WavPackHeaderError::SequenceMissingInitialBlock);
            }
            self.started = true;
            self.expected_next_index = idx;
            self.total_samples = total;
            self.sample_rate_index = Some(srate_idx);
            self.is_mono = Some(mono);
        } else {
            if idx != self.expected_next_index {
                return Err(WavPackHeaderError::SequenceGap {
                    expected: self.expected_next_index,
                    actual: idx,
                });
            }
            if total != self.total_samples {
                return Err(WavPackHeaderError::SequenceTotalSamplesMismatch {
                    expected: self.total_samples,
                    actual: total,
                });
            }
            if let Some(expected_srate) = self.sample_rate_index
                && srate_idx != expected_srate
            {
                return Err(WavPackHeaderError::SequenceSampleRateMismatch {
                    expected: expected_srate,
                    actual: srate_idx,
                });
            }
            if let Some(expected_mono) = self.is_mono
                && mono != expected_mono
            {
                return Err(WavPackHeaderError::SequenceChannelModeMismatch {
                    expected_mono,
                    actual_mono: mono,
                });
            }
        }

        self.expected_next_index = header.end_sample_index()?;
        self.block_count += 1;
        let kind = header.classify_stream(is_correction_stream);
        *self.stream_kind_counts.entry(kind).or_insert(0) += 1;
        if header.flags.is_final_block() {
            self.finalized = true;
        }
        Ok(())
    }

    pub fn finish(&self) -> Result<usize, WavPackHeaderError> {
        if !self.started {
            return Err(WavPackHeaderError::SequenceNotStarted);
        }
        if !self.finalized {
            return Err(WavPackHeaderError::SequenceMissingFinalBlock);
        }
        Ok(self.block_count)
    }

    pub fn expected_next_index(&self) -> u64 {
        self.expected_next_index
    }

    pub fn stream_kind_counts(&self) -> &BTreeMap<WavPackStreamKind, usize> {
        &self.stream_kind_counts
    }
}

#[cfg(test)]
mod tests;
