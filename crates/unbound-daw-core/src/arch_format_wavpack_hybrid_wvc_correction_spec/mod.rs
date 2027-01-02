use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const WAVPACK_MAGIC: [u8; 4] = *b"wvpk";
const WAVPACK_HEADER_BYTES: usize = 32;
const WAVPACK_MIN_CK_SIZE: u32 = 24;
const WAVPACK_DEFAULT_MIN_VERSION: u16 = 0x0402;
const WAVPACK_DEFAULT_MAX_VERSION: u16 = 0x0410;
const WAVPACK_UNKNOWN_SAMPLES_LOW: u32 = 0xFFFF_FFFF;
const WAVPACK_UNKNOWN_SAMPLES_HIGH: u8 = 0xFF;

const FLAG_BYTES_PER_SAMPLE_MASK: u32 = 0x0000_0003;
const FLAG_MONO: u32 = 0x0000_0004;
const FLAG_HYBRID: u32 = 0x0000_0008;
const FLAG_FLOAT_DATA: u32 = 0x0000_0080;
const FLAG_INITIAL_BLOCK: u32 = 0x0000_0800;
const FLAG_FINAL_BLOCK: u32 = 0x0000_1000;
const FLAG_SAMPLE_RATE_SHIFT: u32 = 23;
const FLAG_SAMPLE_RATE_MASK: u32 = 0x0F;
const FLAG_HAS_CHECKSUM: u32 = 0x2000_0000;

const STANDARD_SAMPLE_RATES: [u32; 15] = [
    6000, 8000, 9600, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000, 64000, 88200, 96000,
    192000,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WavPackHybridError {
    HeaderTooShort {
        expected: usize,
        actual: usize,
    },
    InvalidMagic {
        actual: [u8; 4],
    },
    InvalidBlockSize {
        ck_size: u32,
        min_size: u32,
    },
    UnsupportedVersion {
        version: u16,
    },
    NotHybridStream,
    CorrectionFileMissing,
    CorrectionMagicInvalid {
        actual: [u8; 4],
    },
    CorrectionVersionMismatch {
        wv_version: u16,
        wvc_version: u16,
    },
    SampleRateMismatch {
        wv_rate_index: u8,
        wvc_rate_index: u8,
    },
    ChannelModeMismatch {
        wv_mono: bool,
        wvc_mono: bool,
    },
    BlockIndexMismatch {
        wv_index: u64,
        wvc_index: u64,
    },
    BlockSamplesMismatch {
        wv_samples: u32,
        wvc_samples: u32,
    },
    TotalSamplesMismatch {
        wv_total: Option<u64>,
        wvc_total: Option<u64>,
    },
    MissingCorrectionBlock {
        block_index: u64,
    },
    ExtraCorrectionBlock {
        block_index: u64,
    },
    DuplicateBlockIndex {
        stream_label: &'static str,
        block_index: u64,
    },
    FrameCountOverflow,
    CrcMismatch {
        block_index: u64,
        wv_crc: u32,
        wvc_crc: u32,
    },
}

impl fmt::Display for WavPackHybridError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HeaderTooShort { expected, actual } => {
                write!(
                    formatter,
                    "WavPack 块头长度不足，期望至少 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidMagic { actual } => {
                write!(
                    formatter,
                    "主文件 .wv 块头魔数无效，期望 wvpk，实际 {:02x}{:02x}{:02x}{:02x}",
                    actual[0], actual[1], actual[2], actual[3]
                )
            }
            Self::InvalidBlockSize { ck_size, min_size } => {
                write!(
                    formatter,
                    "WavPack 块体长度非法，ck_size={ck_size} 小于最小值 {min_size}"
                )
            }
            Self::UnsupportedVersion { version } => {
                write!(formatter, "不支持的 WavPack 格式版本号：0x{version:04x}")
            }
            Self::NotHybridStream => {
                write!(
                    formatter,
                    "主文件 .wv 未设置混合无损标志位，无法配对校正文件"
                )
            }
            Self::CorrectionFileMissing => {
                write!(formatter, "缺少校正文件 .wvc，且当前策略禁止回退有损解码")
            }
            Self::CorrectionMagicInvalid { actual } => {
                write!(
                    formatter,
                    "校正文件 .wvc 块头魔数无效，期望 wvpk，实际 {:02x}{:02x}{:02x}{:02x}",
                    actual[0], actual[1], actual[2], actual[3]
                )
            }
            Self::CorrectionVersionMismatch {
                wv_version,
                wvc_version,
            } => {
                write!(
                    formatter,
                    "主文件与校正文件版本号不一致：wv=0x{wv_version:04x}，wvc=0x{wvc_version:04x}"
                )
            }
            Self::SampleRateMismatch {
                wv_rate_index,
                wvc_rate_index,
            } => {
                write!(
                    formatter,
                    "主文件与校正文件采样率索引不一致：wv={wv_rate_index}，wvc={wvc_rate_index}"
                )
            }
            Self::ChannelModeMismatch { wv_mono, wvc_mono } => {
                write!(
                    formatter,
                    "主文件与校正文件声道模式不一致：wv_mono={wv_mono}，wvc_mono={wvc_mono}"
                )
            }
            Self::BlockIndexMismatch {
                wv_index,
                wvc_index,
            } => {
                write!(
                    formatter,
                    "块起始帧索引不一致：wv={wv_index}，wvc={wvc_index}"
                )
            }
            Self::BlockSamplesMismatch {
                wv_samples,
                wvc_samples,
            } => {
                write!(
                    formatter,
                    "块采样帧数不一致：wv={wv_samples}，wvc={wvc_samples}"
                )
            }
            Self::TotalSamplesMismatch {
                wv_total,
                wvc_total,
            } => {
                write!(
                    formatter,
                    "总采样帧数声明不一致：wv={wv_total:?}，wvc={wvc_total:?}"
                )
            }
            Self::MissingCorrectionBlock { block_index } => {
                write!(
                    formatter,
                    "校正文件 .wvc 缺失对应块，起始帧索引={block_index}"
                )
            }
            Self::ExtraCorrectionBlock { block_index } => {
                write!(
                    formatter,
                    "校正文件 .wvc 包含多余块，起始帧索引={block_index}"
                )
            }
            Self::DuplicateBlockIndex {
                stream_label,
                block_index,
            } => {
                write!(
                    formatter,
                    "{stream_label} 存在重复的块起始帧索引={block_index}"
                )
            }
            Self::FrameCountOverflow => write!(formatter, "WavPack 采样帧计数发生整数溢出"),
            Self::CrcMismatch {
                block_index,
                wv_crc,
                wvc_crc,
            } => {
                write!(
                    formatter,
                    "块 CRC 校验值不一致：起始帧索引={block_index}，wv=0x{wv_crc:08x}，wvc=0x{wvc_crc:08x}"
                )
            }
        }
    }
}

impl std::error::Error for WavPackHybridError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavPackBlockHeader {
    pub magic: [u8; 4],
    pub ck_size: u32,
    pub version: u16,
    pub block_index: u64,
    pub total_samples: Option<u64>,
    pub block_samples: u32,
    pub flags: u32,
    pub crc: u32,
}

impl WavPackBlockHeader {
    pub fn parse(bytes: &[u8]) -> Result<Self, WavPackHybridError> {
        if bytes.len() < WAVPACK_HEADER_BYTES {
            return Err(WavPackHybridError::HeaderTooShort {
                expected: WAVPACK_HEADER_BYTES,
                actual: bytes.len(),
            });
        }
        let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if magic != WAVPACK_MAGIC {
            return Err(WavPackHybridError::InvalidMagic { actual: magic });
        }
        let ck_size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        if ck_size < WAVPACK_MIN_CK_SIZE {
            return Err(WavPackHybridError::InvalidBlockSize {
                ck_size,
                min_size: WAVPACK_MIN_CK_SIZE,
            });
        }
        let version = u16::from_le_bytes([bytes[8], bytes[9]]);
        let block_index_high = u64::from(bytes[10]) << 32;
        let total_samples_high = bytes[11];
        let total_samples_low = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        let block_index_low = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let block_samples = u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        let flags = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
        let crc = u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]);

        let total_samples = if total_samples_high == WAVPACK_UNKNOWN_SAMPLES_HIGH
            && total_samples_low == WAVPACK_UNKNOWN_SAMPLES_LOW
        {
            None
        } else {
            Some((u64::from(total_samples_high) << 32) | u64::from(total_samples_low))
        };

        Ok(Self {
            magic,
            ck_size,
            version,
            block_index: block_index_high | u64::from(block_index_low),
            total_samples,
            block_samples,
            flags,
            crc,
        })
    }

    pub fn to_bytes(&self) -> [u8; 32] {
        let mut out = [0u8; WAVPACK_HEADER_BYTES];
        out[0..4].copy_from_slice(&self.magic);
        out[4..8].copy_from_slice(&self.ck_size.to_le_bytes());
        out[8..10].copy_from_slice(&self.version.to_le_bytes());
        out[10] = ((self.block_index >> 32) & 0xFF) as u8;
        match self.total_samples {
            Some(total) => {
                out[11] = ((total >> 32) & 0xFF) as u8;
                let low = (total & 0xFFFF_FFFF) as u32;
                out[12..16].copy_from_slice(&low.to_le_bytes());
            }
            None => {
                out[11] = WAVPACK_UNKNOWN_SAMPLES_HIGH;
                out[12..16].copy_from_slice(&WAVPACK_UNKNOWN_SAMPLES_LOW.to_le_bytes());
            }
        }
        let block_index_low = (self.block_index & 0xFFFF_FFFF) as u32;
        out[16..20].copy_from_slice(&block_index_low.to_le_bytes());
        out[20..24].copy_from_slice(&self.block_samples.to_le_bytes());
        out[24..28].copy_from_slice(&self.flags.to_le_bytes());
        out[28..32].copy_from_slice(&self.crc.to_le_bytes());
        out
    }

    pub fn total_block_bytes(&self) -> u64 {
        u64::from(self.ck_size) + 8
    }

    pub fn bytes_per_sample(&self) -> u8 {
        ((self.flags & FLAG_BYTES_PER_SAMPLE_MASK) + 1) as u8
    }

    pub fn is_mono(&self) -> bool {
        (self.flags & FLAG_MONO) != 0
    }

    pub fn is_hybrid(&self) -> bool {
        (self.flags & FLAG_HYBRID) != 0
    }

    pub fn is_float(&self) -> bool {
        (self.flags & FLAG_FLOAT_DATA) != 0
    }

    pub fn is_initial_block(&self) -> bool {
        (self.flags & FLAG_INITIAL_BLOCK) != 0
    }

    pub fn is_final_block(&self) -> bool {
        (self.flags & FLAG_FINAL_BLOCK) != 0
    }

    pub fn has_checksum(&self) -> bool {
        (self.flags & FLAG_HAS_CHECKSUM) != 0
    }

    pub fn sample_rate_index(&self) -> u8 {
        ((self.flags >> FLAG_SAMPLE_RATE_SHIFT) & FLAG_SAMPLE_RATE_MASK) as u8
    }

    pub fn sample_rate_hz(&self) -> Option<u32> {
        let index = usize::from(self.sample_rate_index());
        STANDARD_SAMPLE_RATES.get(index).copied()
    }

    pub fn end_sample_index(&self) -> Result<u64, WavPackHybridError> {
        self.block_index
            .checked_add(u64::from(self.block_samples))
            .ok_or(WavPackHybridError::FrameCountOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeFallbackMode {
    HybridLossless,
    LossyFallback,
    PureLossless,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignmentStatus {
    Aligned,
    Misaligned,
    NotApplicable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackReason {
    CorrectionFileAbsent,
    HeaderValidationFailed,
    BlockIndexMisaligned,
    BlockSamplesMisaligned,
    TotalSamplesMisaligned,
    FormatParameterMismatch,
    MissingOrExtraCorrectionBlock,
    ChecksumMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavPackPairVerificationReport {
    pub decode_mode: DecodeFallbackMode,
    pub alignment_status: AlignmentStatus,
    pub fallback_reason: Option<FallbackReason>,
    pub fallback_detail: Option<String>,
    pub verified_block_count: usize,
    pub total_wv_frames: u64,
    pub total_wvc_frames: u64,
    pub missing_wvc_indices: BTreeSet<u64>,
    pub extra_wvc_indices: BTreeSet<u64>,
    pub aligned_indices: BTreeMap<u64, u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavPackHybridValidator {
    pub allow_lossy_fallback: bool,
    pub require_matching_crc: bool,
    pub min_version: u16,
    pub max_version: u16,
}

impl Default for WavPackHybridValidator {
    fn default() -> Self {
        Self {
            allow_lossy_fallback: true,
            require_matching_crc: false,
            min_version: WAVPACK_DEFAULT_MIN_VERSION,
            max_version: WAVPACK_DEFAULT_MAX_VERSION,
        }
    }
}

impl WavPackHybridValidator {
    pub fn parse_wv_header(&self, bytes: &[u8]) -> Result<WavPackBlockHeader, WavPackHybridError> {
        let header = WavPackBlockHeader::parse(bytes)?;
        self.validate_version(header.version)?;
        Ok(header)
    }

    pub fn parse_wvc_header(&self, bytes: &[u8]) -> Result<WavPackBlockHeader, WavPackHybridError> {
        let header = match WavPackBlockHeader::parse(bytes) {
            Ok(parsed) => parsed,
            Err(WavPackHybridError::InvalidMagic { actual }) => {
                return Err(WavPackHybridError::CorrectionMagicInvalid { actual });
            }
            Err(err) => return Err(err),
        };
        self.validate_version(header.version)?;
        Ok(header)
    }

    pub fn verify_block_pair(
        &self,
        wv: &WavPackBlockHeader,
        wvc: &WavPackBlockHeader,
    ) -> Result<(), WavPackHybridError> {
        if wv.magic != WAVPACK_MAGIC {
            return Err(WavPackHybridError::InvalidMagic { actual: wv.magic });
        }
        if wvc.magic != WAVPACK_MAGIC {
            return Err(WavPackHybridError::CorrectionMagicInvalid { actual: wvc.magic });
        }
        self.validate_version(wv.version)?;
        self.validate_version(wvc.version)?;
        if !wv.is_hybrid() {
            return Err(WavPackHybridError::NotHybridStream);
        }
        if wv.version != wvc.version {
            return Err(WavPackHybridError::CorrectionVersionMismatch {
                wv_version: wv.version,
                wvc_version: wvc.version,
            });
        }
        if wv.sample_rate_index() != wvc.sample_rate_index() {
            return Err(WavPackHybridError::SampleRateMismatch {
                wv_rate_index: wv.sample_rate_index(),
                wvc_rate_index: wvc.sample_rate_index(),
            });
        }
        if wv.is_mono() != wvc.is_mono() {
            return Err(WavPackHybridError::ChannelModeMismatch {
                wv_mono: wv.is_mono(),
                wvc_mono: wvc.is_mono(),
            });
        }
        if wv.total_samples != wvc.total_samples {
            return Err(WavPackHybridError::TotalSamplesMismatch {
                wv_total: wv.total_samples,
                wvc_total: wvc.total_samples,
            });
        }
        if wv.block_index != wvc.block_index {
            return Err(WavPackHybridError::BlockIndexMismatch {
                wv_index: wv.block_index,
                wvc_index: wvc.block_index,
            });
        }
        if wv.block_samples != wvc.block_samples {
            return Err(WavPackHybridError::BlockSamplesMismatch {
                wv_samples: wv.block_samples,
                wvc_samples: wvc.block_samples,
            });
        }
        let _ = wv.end_sample_index()?;
        let _ = wvc.end_sample_index()?;
        if self.require_matching_crc && wv.crc != wvc.crc {
            return Err(WavPackHybridError::CrcMismatch {
                block_index: wv.block_index,
                wv_crc: wv.crc,
                wvc_crc: wvc.crc,
            });
        }
        Ok(())
    }

    pub fn verify_stream_pair(
        &self,
        wv_blocks: &[WavPackBlockHeader],
        wvc_blocks: Option<&[WavPackBlockHeader]>,
    ) -> Result<WavPackPairVerificationReport, WavPackHybridError> {
        let mut wv_map = BTreeMap::new();
        let mut total_wv_frames = 0u64;
        let mut any_hybrid = false;

        for block in wv_blocks {
            if block.magic != WAVPACK_MAGIC {
                return Err(WavPackHybridError::InvalidMagic {
                    actual: block.magic,
                });
            }
            self.validate_version(block.version)?;
            if block.is_hybrid() {
                any_hybrid = true;
            }
            let _ = block.end_sample_index()?;
            if wv_map.insert(block.block_index, block).is_some() {
                return Err(WavPackHybridError::DuplicateBlockIndex {
                    stream_label: "主文件 .wv",
                    block_index: block.block_index,
                });
            }
            total_wv_frames = total_wv_frames
                .checked_add(u64::from(block.block_samples))
                .ok_or(WavPackHybridError::FrameCountOverflow)?;
        }

        if !any_hybrid {
            return Ok(WavPackPairVerificationReport {
                decode_mode: DecodeFallbackMode::PureLossless,
                alignment_status: AlignmentStatus::NotApplicable,
                fallback_reason: None,
                fallback_detail: None,
                verified_block_count: wv_blocks.len(),
                total_wv_frames,
                total_wvc_frames: 0,
                missing_wvc_indices: BTreeSet::new(),
                extra_wvc_indices: BTreeSet::new(),
                aligned_indices: BTreeMap::new(),
            });
        }

        let Some(correction_blocks) = wvc_blocks else {
            return self.handle_fallback(
                WavPackHybridError::CorrectionFileMissing,
                FallbackReason::CorrectionFileAbsent,
                total_wv_frames,
                0,
                BTreeSet::new(),
                BTreeSet::new(),
                BTreeMap::new(),
            );
        };

        let mut wvc_map = BTreeMap::new();
        let mut total_wvc_frames = 0u64;
        for block in correction_blocks {
            if block.magic != WAVPACK_MAGIC {
                return self.handle_fallback(
                    WavPackHybridError::CorrectionMagicInvalid {
                        actual: block.magic,
                    },
                    FallbackReason::HeaderValidationFailed,
                    total_wv_frames,
                    total_wvc_frames,
                    BTreeSet::new(),
                    BTreeSet::new(),
                    BTreeMap::new(),
                );
            }
            if let Err(err) = self.validate_version(block.version) {
                return self.handle_fallback(
                    err,
                    FallbackReason::HeaderValidationFailed,
                    total_wv_frames,
                    total_wvc_frames,
                    BTreeSet::new(),
                    BTreeSet::new(),
                    BTreeMap::new(),
                );
            }
            if wvc_map.insert(block.block_index, block).is_some() {
                return self.handle_fallback(
                    WavPackHybridError::DuplicateBlockIndex {
                        stream_label: "校正文件 .wvc",
                        block_index: block.block_index,
                    },
                    FallbackReason::BlockIndexMisaligned,
                    total_wv_frames,
                    total_wvc_frames,
                    BTreeSet::new(),
                    BTreeSet::new(),
                    BTreeMap::new(),
                );
            }
            total_wvc_frames = total_wvc_frames
                .checked_add(u64::from(block.block_samples))
                .ok_or(WavPackHybridError::FrameCountOverflow)?;
        }

        let mut missing_wvc_indices = BTreeSet::new();
        let mut extra_wvc_indices = BTreeSet::new();
        let mut aligned_indices = BTreeMap::new();

        for index in wv_map.keys() {
            if !wvc_map.contains_key(index) {
                missing_wvc_indices.insert(*index);
            }
        }
        for index in wvc_map.keys() {
            if !wv_map.contains_key(index) {
                extra_wvc_indices.insert(*index);
            }
        }

        if let Some(first_missing) = missing_wvc_indices.iter().next().copied() {
            return self.handle_fallback(
                WavPackHybridError::MissingCorrectionBlock {
                    block_index: first_missing,
                },
                FallbackReason::MissingOrExtraCorrectionBlock,
                total_wv_frames,
                total_wvc_frames,
                missing_wvc_indices,
                extra_wvc_indices,
                aligned_indices,
            );
        }

        if let Some(first_extra) = extra_wvc_indices.iter().next().copied() {
            return self.handle_fallback(
                WavPackHybridError::ExtraCorrectionBlock {
                    block_index: first_extra,
                },
                FallbackReason::MissingOrExtraCorrectionBlock,
                total_wv_frames,
                total_wvc_frames,
                missing_wvc_indices,
                extra_wvc_indices,
                aligned_indices,
            );
        }

        for (index, wv_block) in &wv_map {
            let Some(wvc_block) = wvc_map.get(index) else {
                continue;
            };
            if let Err(err) = self.verify_block_pair(wv_block, wvc_block) {
                let reason = classify_fallback_reason(&err);
                return self.handle_fallback(
                    err,
                    reason,
                    total_wv_frames,
                    total_wvc_frames,
                    missing_wvc_indices,
                    extra_wvc_indices,
                    aligned_indices,
                );
            }
            aligned_indices.insert(*index, wv_block.block_samples);
        }

        Ok(WavPackPairVerificationReport {
            decode_mode: DecodeFallbackMode::HybridLossless,
            alignment_status: AlignmentStatus::Aligned,
            fallback_reason: None,
            fallback_detail: None,
            verified_block_count: aligned_indices.len(),
            total_wv_frames,
            total_wvc_frames,
            missing_wvc_indices,
            extra_wvc_indices,
            aligned_indices,
        })
    }

    fn validate_version(&self, version: u16) -> Result<(), WavPackHybridError> {
        if version < self.min_version || version > self.max_version {
            return Err(WavPackHybridError::UnsupportedVersion { version });
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_fallback(
        &self,
        error: WavPackHybridError,
        reason: FallbackReason,
        total_wv_frames: u64,
        total_wvc_frames: u64,
        missing_wvc_indices: BTreeSet<u64>,
        extra_wvc_indices: BTreeSet<u64>,
        aligned_indices: BTreeMap<u64, u32>,
    ) -> Result<WavPackPairVerificationReport, WavPackHybridError> {
        if !self.allow_lossy_fallback {
            return Err(error);
        }
        Ok(WavPackPairVerificationReport {
            decode_mode: DecodeFallbackMode::LossyFallback,
            alignment_status: AlignmentStatus::Misaligned,
            fallback_reason: Some(reason),
            fallback_detail: Some(error.to_string()),
            verified_block_count: aligned_indices.len(),
            total_wv_frames,
            total_wvc_frames,
            missing_wvc_indices,
            extra_wvc_indices,
            aligned_indices,
        })
    }
}

fn classify_fallback_reason(error: &WavPackHybridError) -> FallbackReason {
    match error {
        WavPackHybridError::CorrectionFileMissing => FallbackReason::CorrectionFileAbsent,
        WavPackHybridError::BlockIndexMismatch { .. }
        | WavPackHybridError::DuplicateBlockIndex { .. } => FallbackReason::BlockIndexMisaligned,
        WavPackHybridError::BlockSamplesMismatch { .. } => FallbackReason::BlockSamplesMisaligned,
        WavPackHybridError::TotalSamplesMismatch { .. } => FallbackReason::TotalSamplesMisaligned,
        WavPackHybridError::MissingCorrectionBlock { .. }
        | WavPackHybridError::ExtraCorrectionBlock { .. } => {
            FallbackReason::MissingOrExtraCorrectionBlock
        }
        WavPackHybridError::CrcMismatch { .. } => FallbackReason::ChecksumMismatch,
        WavPackHybridError::CorrectionVersionMismatch { .. }
        | WavPackHybridError::SampleRateMismatch { .. }
        | WavPackHybridError::ChannelModeMismatch { .. } => FallbackReason::FormatParameterMismatch,
        _ => FallbackReason::HeaderValidationFailed,
    }
}

#[cfg(test)]
mod tests;
