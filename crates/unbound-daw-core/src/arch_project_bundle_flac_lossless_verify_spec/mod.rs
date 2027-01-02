use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SampleDepth {
    Bits16,
    Bits24,
    Bits32,
}

impl SampleDepth {
    pub fn bits(self) -> u8 {
        match self {
            Self::Bits16 => 16,
            Self::Bits24 => 24,
            Self::Bits32 => 32,
        }
    }

    pub fn bytes_per_sample(self) -> usize {
        match self {
            Self::Bits16 => 2,
            Self::Bits24 => 3,
            Self::Bits32 => 4,
        }
    }

    pub fn from_bits(bits: u8) -> Result<Self, BundleFlacError> {
        match bits {
            16 => Ok(Self::Bits16),
            24 => Ok(Self::Bits24),
            32 => Ok(Self::Bits32),
            other => Err(BundleFlacError::UnsupportedBitDepth { bits: other }),
        }
    }

    pub fn signed_bounds(self) -> (i64, i64) {
        match self {
            Self::Bits16 => (-32_768, 32_767),
            Self::Bits24 => (-8_388_608, 8_388_607),
            Self::Bits32 => (i32::MIN as i64, i32::MAX as i64),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ChannelAssignment {
    Independent(u8),
    LeftSide,
    RightSide,
    MidSide,
}

impl ChannelAssignment {
    pub fn channel_count(self) -> u8 {
        match self {
            Self::Independent(n) => n,
            Self::LeftSide | Self::RightSide | Self::MidSide => 2,
        }
    }

    pub fn to_header_code(self) -> Result<u8, BundleFlacError> {
        match self {
            Self::Independent(n) if (1..=8).contains(&n) => Ok(n - 1),
            Self::Independent(n) => Err(BundleFlacError::InvalidChannelCount { channels: n }),
            Self::LeftSide => Ok(8),
            Self::RightSide => Ok(9),
            Self::MidSide => Ok(10),
        }
    }

    pub fn from_header_code(code: u8) -> Result<Self, BundleFlacError> {
        match code {
            0..=7 => Ok(Self::Independent(code + 1)),
            8 => Ok(Self::LeftSide),
            9 => Ok(Self::RightSide),
            10 => Ok(Self::MidSide),
            other => Err(BundleFlacError::InvalidChannelAssignmentCode { code: other }),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CompressionProfile {
    FastArchive,
    BalancedArchive,
    MaxArchive,
    Custom(u8),
}

impl CompressionProfile {
    pub fn level(self) -> Result<u8, BundleFlacError> {
        match self {
            Self::FastArchive => Ok(1),
            Self::BalancedArchive => Ok(5),
            Self::MaxArchive => Ok(8),
            Self::Custom(v) if v <= 8 => Ok(v),
            Self::Custom(v) => Err(BundleFlacError::InvalidCompressionLevel { level: v }),
        }
    }

    pub fn recommended_block_size(self) -> Result<u16, BundleFlacError> {
        let lvl = self.level()?;
        match lvl {
            0..=2 => Ok(1152),
            3..=6 => Ok(4096),
            _ => Ok(4608),
        }
    }

    pub fn max_lpc_order(self) -> Result<u8, BundleFlacError> {
        let lvl = self.level()?;
        match lvl {
            0 => Ok(0),
            1..=2 => Ok(4),
            3..=5 => Ok(8),
            6..=7 => Ok(12),
            _ => Ok(12),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FlacBlockingStrategy {
    FixedBlockSize,
    VariableBlockSize,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum BundleAssetKind {
    AudioStemFlac,
    AudioClipFlac,
    FreezeTrackFlac,
    ImpulseResponseFlac,
    ProjectDocumentJson,
    MidiSequence,
    PluginPresetBlob,
    CueSheetMetadata,
}

impl BundleAssetKind {
    pub fn is_flac_audio(self) -> bool {
        matches!(
            self,
            Self::AudioStemFlac
                | Self::AudioClipFlac
                | Self::FreezeTrackFlac
                | Self::ImpulseResponseFlac
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioStemFlac => "无损分轨音频",
            Self::AudioClipFlac => "无损素材片段",
            Self::FreezeTrackFlac => "无损冻结音轨",
            Self::ImpulseResponseFlac => "无损脉冲响应",
            Self::ProjectDocumentJson => "工程描述文档",
            Self::MidiSequence => "标准音序文件",
            Self::PluginPresetBlob => "插件预设数据",
            Self::CueSheetMetadata => "分轨索引清单",
        }
    }

    fn tag_code(self) -> u8 {
        match self {
            Self::AudioStemFlac => 1,
            Self::AudioClipFlac => 2,
            Self::FreezeTrackFlac => 3,
            Self::ImpulseResponseFlac => 4,
            Self::ProjectDocumentJson => 5,
            Self::MidiSequence => 6,
            Self::PluginPresetBlob => 7,
            Self::CueSheetMetadata => 8,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum IssueSeverity {
    Warning,
    Error,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum BundleVerifyVerdict {
    Passed,
    PassedWithWarnings,
    Failed,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BundleFlacError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidRelativePath {
        path: String,
    },
    DuplicateAssetId {
        asset_id: String,
    },
    DuplicateRelativePath {
        path: String,
    },
    AssetKindMismatch {
        asset_id: String,
        kind_label: &'static str,
    },
    UnsupportedBitDepth {
        bits: u8,
    },
    InvalidChannelCount {
        channels: u8,
    },
    InvalidChannelAssignmentCode {
        code: u8,
    },
    InvalidCompressionLevel {
        level: u8,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBlockSizeRange {
        min_block_size: u16,
        max_block_size: u16,
    },
    InvalidFrameSizeRange {
        min_frame_size: u32,
        max_frame_size: u32,
    },
    TotalSamplesOverflow {
        total_samples: u64,
    },
    InvalidStreamInfoLength {
        actual_len: usize,
    },
    InvalidFrameHeaderLength {
        actual_len: usize,
    },
    InvalidFrameSyncCode {
        sync_word: u16,
    },
    FrameHeaderCrc8Mismatch {
        recorded: u8,
        computed: u8,
    },
    FrameFooterCrc16Mismatch {
        recorded: u16,
        computed: u16,
    },
    InvalidUtf8CodedNumber {
        value: u64,
    },
    TruncatedUtf8CodedNumber,
    FrameBlockSizeOutOfBounds {
        frame_index: usize,
        block_size: u16,
        min_block_size: u16,
        max_block_size: u16,
    },
    FrameStreamParameterMismatch {
        frame_index: usize,
        detail: String,
    },
    VariableBlockSizeDisallowed {
        asset_id: String,
        frame_index: usize,
    },
    FrameSequenceDiscontinuity {
        asset_id: String,
        frame_index: usize,
        target_position: u64,
        actual_position: u64,
    },
    EmptyFlacFrameList {
        asset_id: String,
    },
    TotalSamplesMismatch {
        asset_id: String,
        header_samples: u64,
        frame_sum_samples: u64,
    },
    MissingPcmMd5 {
        asset_id: String,
    },
    NonMonotonicSeekTable {
        asset_id: String,
        index: usize,
    },
    SeekPointOutOfRange {
        asset_id: String,
        sample_number: u64,
        total_samples: u64,
    },
    InvalidVorbisTagKey {
        key: String,
    },
    AssetSizeLimitExceeded {
        asset_id: String,
        actual_bytes: u64,
        limit_bytes: u64,
    },
    BundleSizeLimitExceeded {
        actual_bytes: u64,
        limit_bytes: u64,
    },
    EmptyBundle,
    PcmAlignmentInvalid {
        sample_len: usize,
        channels: u8,
    },
    PcmSampleOutOfRange {
        index: usize,
        value: i32,
        bits_per_sample: u8,
    },
    PcmFormatMismatch {
        detail: String,
    },
    ManifestFingerprintMismatch {
        recorded: u64,
        computed: u64,
    },
    ManifestMd5Mismatch,
    InvalidPolicyLimit {
        field: &'static str,
    },
}

impl fmt::Display for BundleFlacError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段「{field}」不能为空或仅包含空白字符")
            }
            Self::InvalidRelativePath { path } => {
                write!(f, "归档相对路径不合法或存在越界风险：{path}")
            }
            Self::DuplicateAssetId { asset_id } => {
                write!(f, "工程归档中存在重复的资源标识：{asset_id}")
            }
            Self::DuplicateRelativePath { path } => {
                write!(f, "工程归档中存在重复的相对路径：{path}")
            }
            Self::AssetKindMismatch {
                asset_id,
                kind_label,
            } => {
                write!(
                    f,
                    "资源「{asset_id}」的资产类型「{kind_label}」与当前写入接口不匹配"
                )
            }
            Self::UnsupportedBitDepth { bits } => {
                write!(f, "不支持的采样位深：{bits} 位，无损归档仅支持 16/24/32 位")
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "声道数 {channels} 超出无损音频合法范围（1 至 8 声道）")
            }
            Self::InvalidChannelAssignmentCode { code } => {
                write!(f, "无效的声道分配编码：{code}（合法范围 0 至 10）")
            }
            Self::InvalidCompressionLevel { level } => {
                write!(f, "压缩等级 {level} 超出合法范围（0 至 8）")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 超出合法范围（1 至 655350 Hz）"
                )
            }
            Self::InvalidBlockSizeRange {
                min_block_size,
                max_block_size,
            } => {
                write!(
                    f,
                    "块大小区间不合法：最小块 {min_block_size}，最大块 {max_block_size}（要求 16 <= 最小块 <= 最大块 <= 65535）"
                )
            }
            Self::InvalidFrameSizeRange {
                min_frame_size,
                max_frame_size,
            } => {
                write!(
                    f,
                    "帧字节大小区间不合法：最小帧 {min_frame_size}，最大帧 {max_frame_size}"
                )
            }
            Self::TotalSamplesOverflow { total_samples } => {
                write!(f, "总采样点数 {total_samples} 超出 36 位无符号整数上限")
            }
            Self::InvalidStreamInfoLength { actual_len } => {
                write!(
                    f,
                    "流信息元数据块长度必须为 34 字节，实际为 {actual_len} 字节"
                )
            }
            Self::InvalidFrameHeaderLength { actual_len } => {
                write!(f, "音频帧头字节长度不足或越界，实际为 {actual_len} 字节")
            }
            Self::InvalidFrameSyncCode { sync_word } => {
                write!(
                    f,
                    "音频帧同步码无效：读取到 0x{sync_word:04X}，必须满足 14 位同步前缀与保留位归零"
                )
            }
            Self::FrameHeaderCrc8Mismatch { recorded, computed } => {
                write!(
                    f,
                    "音频帧头校验和不一致：记录值为 0x{recorded:02X}，计算值为 0x{computed:02X}"
                )
            }
            Self::FrameFooterCrc16Mismatch { recorded, computed } => {
                write!(
                    f,
                    "音频帧尾校验和不一致：记录值为 0x{recorded:04X}，计算值为 0x{computed:04X}"
                )
            }
            Self::InvalidUtf8CodedNumber { value } => {
                write!(f, "帧序号或采样序号 {value} 超出变长编码允许上限")
            }
            Self::TruncatedUtf8CodedNumber => {
                write!(f, "变长编码的帧序号或采样序号数据不完整或首字节非法")
            }
            Self::FrameBlockSizeOutOfBounds {
                frame_index,
                block_size,
                min_block_size,
                max_block_size,
            } => {
                write!(
                    f,
                    "第 {frame_index} 帧块大小 {block_size} 超出流信息声明范围 [{min_block_size}, {max_block_size}]"
                )
            }
            Self::FrameStreamParameterMismatch {
                frame_index,
                detail,
            } => {
                write!(f, "第 {frame_index} 帧参数与流信息不一致：{detail}")
            }
            Self::VariableBlockSizeDisallowed {
                asset_id,
                frame_index,
            } => {
                write!(
                    f,
                    "当前归档策略禁止可变块长，资源「{asset_id}」第 {frame_index} 帧使用了可变块长策略"
                )
            }
            Self::FrameSequenceDiscontinuity {
                asset_id,
                frame_index,
                target_position,
                actual_position,
            } => {
                write!(
                    f,
                    "资源「{asset_id}」第 {frame_index} 帧序号不连续：目标位置 {target_position}，实际位置 {actual_position}"
                )
            }
            Self::EmptyFlacFrameList { asset_id } => {
                write!(f, "无损音频资源「{asset_id}」至少需要包含一个有效帧")
            }
            Self::TotalSamplesMismatch {
                asset_id,
                header_samples,
                frame_sum_samples,
            } => {
                write!(
                    f,
                    "资源「{asset_id}」总采样数不一致：流信息声明 {header_samples}，各帧累计 {frame_sum_samples}"
                )
            }
            Self::MissingPcmMd5 { asset_id } => {
                write!(
                    f,
                    "当前策略要求必须写入原始采样摘要，但资源「{asset_id}」的摘要全为零"
                )
            }
            Self::NonMonotonicSeekTable { asset_id, index } => {
                write!(
                    f,
                    "资源「{asset_id}」的定位表在第 {index} 项处未保持严格单调递增"
                )
            }
            Self::SeekPointOutOfRange {
                asset_id,
                sample_number,
                total_samples,
            } => {
                write!(
                    f,
                    "资源「{asset_id}」定位点采样号 {sample_number} 越界，总采样数为 {total_samples}"
                )
            }
            Self::InvalidVorbisTagKey { key } => {
                write!(
                    f,
                    "元数据标签键名「{key}」不合法：必须非空且仅含可见 ASCII 字符（不含等号）"
                )
            }
            Self::AssetSizeLimitExceeded {
                asset_id,
                actual_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "资源「{asset_id}」大小 {actual_bytes} 字节超出单文件上限 {limit_bytes} 字节"
                )
            }
            Self::BundleSizeLimitExceeded {
                actual_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "工程归档总大小 {actual_bytes} 字节超出归档上限 {limit_bytes} 字节"
                )
            }
            Self::EmptyBundle => write!(f, "工程归档清单不能为空，至少需要包含一个资产文件"),
            Self::PcmAlignmentInvalid {
                sample_len,
                channels,
            } => {
                write!(
                    f,
                    "交织采样数组长度 {sample_len} 无法被声道数 {channels} 整除"
                )
            }
            Self::PcmSampleOutOfRange {
                index,
                value,
                bits_per_sample,
            } => {
                write!(
                    f,
                    "第 {index} 个采样点数值 {value} 超出 {bits_per_sample} 位有符号整数表示范围"
                )
            }
            Self::PcmFormatMismatch { detail } => {
                write!(f, "原始音频与解码音频格式不一致：{detail}")
            }
            Self::ManifestFingerprintMismatch { recorded, computed } => {
                write!(
                    f,
                    "归档清单指纹校验失败：记录值为 0x{recorded:016X}，计算值为 0x{computed:016X}"
                )
            }
            Self::ManifestMd5Mismatch => {
                write!(f, "归档清单完整性摘要校验失败，清单内容可能已被篡改")
            }
            Self::InvalidPolicyLimit { field } => {
                write!(f, "归档策略限额配置「{field}」必须大于零")
            }
        }
    }
}

impl Error for BundleFlacError {}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FlacStreamInfo {
    pub min_block_size: u16,
    pub max_block_size: u16,
    pub min_frame_size: u32,
    pub max_frame_size: u32,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub bits_per_sample: u8,
    pub total_samples: u64,
    pub pcm_md5: [u8; 16],
}

impl FlacStreamInfo {
    pub fn validate(&self) -> Result<(), BundleFlacError> {
        if self.min_block_size < 16 || self.min_block_size > self.max_block_size {
            return Err(BundleFlacError::InvalidBlockSizeRange {
                min_block_size: self.min_block_size,
                max_block_size: self.max_block_size,
            });
        }
        if self.min_frame_size > 0x00FF_FFFF
            || self.max_frame_size > 0x00FF_FFFF
            || (self.max_frame_size != 0 && self.min_frame_size > self.max_frame_size)
        {
            return Err(BundleFlacError::InvalidFrameSizeRange {
                min_frame_size: self.min_frame_size,
                max_frame_size: self.max_frame_size,
            });
        }
        if self.sample_rate_hz == 0 || self.sample_rate_hz > 655_350 {
            return Err(BundleFlacError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !(1..=8).contains(&self.channels) {
            return Err(BundleFlacError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        let _ = SampleDepth::from_bits(self.bits_per_sample)?;
        if self.total_samples > 0x000F_FFFF_FFFF {
            return Err(BundleFlacError::TotalSamplesOverflow {
                total_samples: self.total_samples,
            });
        }
        Ok(())
    }

    pub fn encode_streaminfo_bytes(&self) -> Result<[u8; 34], BundleFlacError> {
        self.validate()?;
        let mut out = [0u8; 34];
        out[0..2].copy_from_slice(&self.min_block_size.to_be_bytes());
        out[2..4].copy_from_slice(&self.max_block_size.to_be_bytes());
        out[4] = ((self.min_frame_size >> 16) & 0xFF) as u8;
        out[5] = ((self.min_frame_size >> 8) & 0xFF) as u8;
        out[6] = (self.min_frame_size & 0xFF) as u8;
        out[7] = ((self.max_frame_size >> 16) & 0xFF) as u8;
        out[8] = ((self.max_frame_size >> 8) & 0xFF) as u8;
        out[9] = (self.max_frame_size & 0xFF) as u8;

        let sr = u64::from(self.sample_rate_hz);
        let ch = u64::from(self.channels - 1);
        let bps = u64::from(self.bits_per_sample - 1);
        let total = self.total_samples;

        let packed: u64 = (sr << 44) | (ch << 41) | (bps << 36) | total;
        out[10..18].copy_from_slice(&packed.to_be_bytes());
        out[18..34].copy_from_slice(&self.pcm_md5);
        Ok(out)
    }

    pub fn decode_streaminfo_bytes(bytes: &[u8]) -> Result<Self, BundleFlacError> {
        if bytes.len() != 34 {
            return Err(BundleFlacError::InvalidStreamInfoLength {
                actual_len: bytes.len(),
            });
        }
        let min_block_size = u16::from_be_bytes([bytes[0], bytes[1]]);
        let max_block_size = u16::from_be_bytes([bytes[2], bytes[3]]);
        let min_frame_size =
            (u32::from(bytes[4]) << 16) | (u32::from(bytes[5]) << 8) | u32::from(bytes[6]);
        let max_frame_size =
            (u32::from(bytes[7]) << 16) | (u32::from(bytes[8]) << 8) | u32::from(bytes[9]);

        let packed = u64::from_be_bytes([
            bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15], bytes[16], bytes[17],
        ]);
        let sample_rate_hz = ((packed >> 44) & 0x000F_FFFF) as u32;
        let channels = (((packed >> 41) & 0x07) as u8) + 1;
        let bits_per_sample = (((packed >> 36) & 0x1F) as u8) + 1;
        let total_samples = packed & 0x000F_FFFF_FFFF;

        let mut pcm_md5 = [0u8; 16];
        pcm_md5.copy_from_slice(&bytes[18..34]);

        let info = Self {
            min_block_size,
            max_block_size,
            min_frame_size,
            max_frame_size,
            sample_rate_hz,
            channels,
            bits_per_sample,
            total_samples,
            pcm_md5,
        };
        info.validate()?;
        Ok(info)
    }

    pub fn uncompressed_pcm_bytes(&self) -> Result<u64, BundleFlacError> {
        self.validate()?;
        let depth = SampleDepth::from_bits(self.bits_per_sample)?;
        let per_frame = u64::from(self.channels).saturating_mul(depth.bytes_per_sample() as u64);
        Ok(self.total_samples.saturating_mul(per_frame))
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FlacFrameHeader {
    pub blocking_strategy: FlacBlockingStrategy,
    pub block_size: u16,
    pub sample_rate_hz: u32,
    pub channel_assignment: ChannelAssignment,
    pub bits_per_sample: u8,
    pub frame_or_sample_number: u64,
    pub header_crc8: u8,
}

impl FlacFrameHeader {
    pub fn build(
        blocking_strategy: FlacBlockingStrategy,
        block_size: u16,
        sample_rate_hz: u32,
        channel_assignment: ChannelAssignment,
        bits_per_sample: u8,
        frame_or_sample_number: u64,
    ) -> Result<Self, BundleFlacError> {
        let mut header = Self {
            blocking_strategy,
            block_size,
            sample_rate_hz,
            channel_assignment,
            bits_per_sample,
            frame_or_sample_number,
            header_crc8: 0,
        };
        let raw_without_crc = header.encode_without_crc()?;
        header.header_crc8 = crc8_flac(&raw_without_crc);
        Ok(header)
    }

    fn encode_without_crc(&self) -> Result<Vec<u8>, BundleFlacError> {
        if self.block_size == 0 {
            return Err(BundleFlacError::InvalidBlockSizeRange {
                min_block_size: 0,
                max_block_size: 0,
            });
        }
        if self.sample_rate_hz == 0 || self.sample_rate_hz > 655_350 {
            return Err(BundleFlacError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        let _ = SampleDepth::from_bits(self.bits_per_sample)?;
        let ch_code = self.channel_assignment.to_header_code()?;

        let mut out = Vec::with_capacity(16);
        out.push(0xFF);
        let strategy_bit = match self.blocking_strategy {
            FlacBlockingStrategy::FixedBlockSize => 0u8,
            FlacBlockingStrategy::VariableBlockSize => 1u8,
        };
        out.push(0xF8 | strategy_bit);

        let (bs_code, bs_ext): (u8, Option<Vec<u8>>) = match self.block_size {
            192 => (1, None),
            576 => (2, None),
            1152 => (3, None),
            2304 => (4, None),
            4608 => (5, None),
            256 => (8, None),
            512 => (9, None),
            1024 => (10, None),
            2048 => (11, None),
            4096 => (12, None),
            8192 => (13, None),
            16384 => (14, None),
            32768 => (15, None),
            n if n <= 256 => (6, Some(vec![(n - 1) as u8])),
            n => {
                let v = n - 1;
                (7, Some(v.to_be_bytes().to_vec()))
            }
        };

        let (sr_code, sr_ext): (u8, Option<Vec<u8>>) = match self.sample_rate_hz {
            88_200 => (1, None),
            176_400 => (2, None),
            192_000 => (3, None),
            8_000 => (4, None),
            16_000 => (5, None),
            22_050 => (6, None),
            24_000 => (7, None),
            32_000 => (8, None),
            44_100 => (9, None),
            48_000 => (10, None),
            96_000 => (11, None),
            sr if sr <= 255_000 && sr % 1000 == 0 => (12, Some(vec![(sr / 1000) as u8])),
            sr if sr <= 65_535 => (13, Some((sr as u16).to_be_bytes().to_vec())),
            sr if sr % 10 == 0 && sr / 10 <= 65_535 => {
                (14, Some(((sr / 10) as u16).to_be_bytes().to_vec()))
            }
            _ => (0, None),
        };

        out.push((bs_code << 4) | sr_code);

        let depth_code = match self.bits_per_sample {
            16 => 4u8,
            24 => 6u8,
            32 => 7u8,
            other => return Err(BundleFlacError::UnsupportedBitDepth { bits: other }),
        };
        out.push((ch_code << 4) | (depth_code << 1));

        let max_num = match self.blocking_strategy {
            FlacBlockingStrategy::FixedBlockSize => 0x7FFF_FFFFu64,
            FlacBlockingStrategy::VariableBlockSize => 0x000F_FFFF_FFFFu64,
        };
        if self.frame_or_sample_number > max_num {
            return Err(BundleFlacError::InvalidUtf8CodedNumber {
                value: self.frame_or_sample_number,
            });
        }
        let encoded_num = encode_utf8_coded_u64(self.frame_or_sample_number)?;
        out.extend_from_slice(&encoded_num);

        if let Some(ext) = bs_ext {
            out.extend_from_slice(&ext);
        }
        if let Some(ext) = sr_ext {
            out.extend_from_slice(&ext);
        }
        Ok(out)
    }

    pub fn encode_header(&self) -> Result<Vec<u8>, BundleFlacError> {
        let mut raw = self.encode_without_crc()?;
        let computed = crc8_flac(&raw);
        if self.header_crc8 != computed {
            return Err(BundleFlacError::FrameHeaderCrc8Mismatch {
                recorded: self.header_crc8,
                computed,
            });
        }
        raw.push(self.header_crc8);
        Ok(raw)
    }

    pub fn decode_and_verify(
        bytes: &[u8],
        stream_info: &FlacStreamInfo,
    ) -> Result<(Self, usize), BundleFlacError> {
        stream_info.validate()?;
        if bytes.len() < 6 {
            return Err(BundleFlacError::InvalidFrameHeaderLength {
                actual_len: bytes.len(),
            });
        }
        let sync_word = u16::from_be_bytes([bytes[0], bytes[1]]);
        if (sync_word & 0xFFFE) != 0xFFF8 {
            return Err(BundleFlacError::InvalidFrameSyncCode { sync_word });
        }
        let blocking_strategy = if (sync_word & 0x0001) == 0 {
            FlacBlockingStrategy::FixedBlockSize
        } else {
            FlacBlockingStrategy::VariableBlockSize
        };

        let bs_code = bytes[2] >> 4;
        let sr_code = bytes[2] & 0x0F;
        let ch_code = bytes[3] >> 4;
        let depth_code = (bytes[3] >> 1) & 0x07;
        if (bytes[3] & 0x01) != 0 {
            return Err(BundleFlacError::InvalidFrameSyncCode { sync_word });
        }

        let channel_assignment = ChannelAssignment::from_header_code(ch_code)?;
        let bits_per_sample = match depth_code {
            0 => stream_info.bits_per_sample,
            4 => 16,
            6 => 24,
            7 => 32,
            _ => {
                return Err(BundleFlacError::UnsupportedBitDepth { bits: depth_code });
            }
        };

        let mut cursor = 4usize;
        let (frame_or_sample_number, num_len) = decode_utf8_coded_u64(&bytes[cursor..])?;
        cursor += num_len;

        let block_size: u16 = match bs_code {
            1 => 192,
            2 => 576,
            3 => 1152,
            4 => 2304,
            5 => 4608,
            6 => {
                if cursor >= bytes.len() {
                    return Err(BundleFlacError::InvalidFrameHeaderLength {
                        actual_len: bytes.len(),
                    });
                }
                let v = u16::from(bytes[cursor]) + 1;
                cursor += 1;
                v
            }
            7 => {
                if cursor + 2 > bytes.len() {
                    return Err(BundleFlacError::InvalidFrameHeaderLength {
                        actual_len: bytes.len(),
                    });
                }
                let v = u16::from_be_bytes([bytes[cursor], bytes[cursor + 1]]).saturating_add(1);
                cursor += 2;
                v
            }
            8 => 256,
            9 => 512,
            10 => 1024,
            11 => 2048,
            12 => 4096,
            13 => 8192,
            14 => 16384,
            15 => 32768,
            _ => {
                return Err(BundleFlacError::InvalidBlockSizeRange {
                    min_block_size: 0,
                    max_block_size: 0,
                });
            }
        };

        let sample_rate_hz: u32 = match sr_code {
            0 => stream_info.sample_rate_hz,
            1 => 88_200,
            2 => 176_400,
            3 => 192_000,
            4 => 8_000,
            5 => 16_000,
            6 => 22_050,
            7 => 24_000,
            8 => 32_000,
            9 => 44_100,
            10 => 48_000,
            11 => 96_000,
            12 => {
                if cursor >= bytes.len() {
                    return Err(BundleFlacError::InvalidFrameHeaderLength {
                        actual_len: bytes.len(),
                    });
                }
                let v = u32::from(bytes[cursor]) * 1000;
                cursor += 1;
                v
            }
            13 => {
                if cursor + 2 > bytes.len() {
                    return Err(BundleFlacError::InvalidFrameHeaderLength {
                        actual_len: bytes.len(),
                    });
                }
                let v = u32::from(u16::from_be_bytes([bytes[cursor], bytes[cursor + 1]]));
                cursor += 2;
                v
            }
            14 => {
                if cursor + 2 > bytes.len() {
                    return Err(BundleFlacError::InvalidFrameHeaderLength {
                        actual_len: bytes.len(),
                    });
                }
                let v = u32::from(u16::from_be_bytes([bytes[cursor], bytes[cursor + 1]])) * 10;
                cursor += 2;
                v
            }
            _ => {
                return Err(BundleFlacError::InvalidSampleRate { sample_rate_hz: 0 });
            }
        };

        if cursor >= bytes.len() {
            return Err(BundleFlacError::InvalidFrameHeaderLength {
                actual_len: bytes.len(),
            });
        }
        let recorded_crc8 = bytes[cursor];
        let computed_crc8 = crc8_flac(&bytes[..cursor]);
        if recorded_crc8 != computed_crc8 {
            return Err(BundleFlacError::FrameHeaderCrc8Mismatch {
                recorded: recorded_crc8,
                computed: computed_crc8,
            });
        }
        cursor += 1;

        Ok((
            Self {
                blocking_strategy,
                block_size,
                sample_rate_hz,
                channel_assignment,
                bits_per_sample,
                frame_or_sample_number,
                header_crc8: recorded_crc8,
            },
            cursor,
        ))
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FlacFramePacket {
    pub header: FlacFrameHeader,
    pub payload: Vec<u8>,
    pub footer_crc16: u16,
}

impl FlacFramePacket {
    pub fn build_verified(
        header: FlacFrameHeader,
        payload: Vec<u8>,
    ) -> Result<Self, BundleFlacError> {
        let mut wire = header.encode_header()?;
        wire.extend_from_slice(&payload);
        let footer_crc16 = crc16_flac(&wire);
        Ok(Self {
            header,
            payload,
            footer_crc16,
        })
    }

    pub fn to_wire_bytes(&self) -> Result<Vec<u8>, BundleFlacError> {
        let mut wire = self.header.encode_header()?;
        wire.extend_from_slice(&self.payload);
        wire.extend_from_slice(&self.footer_crc16.to_be_bytes());
        Ok(wire)
    }

    pub fn verify_frame_integrity(
        &self,
        frame_index: usize,
        stream_info: &FlacStreamInfo,
        is_last_frame: bool,
    ) -> Result<usize, BundleFlacError> {
        let header_bytes = self.header.encode_header()?;
        let (decoded, decoded_len) =
            FlacFrameHeader::decode_and_verify(&header_bytes, stream_info)?;
        if decoded_len != header_bytes.len() || decoded.header_crc8 != self.header.header_crc8 {
            return Err(BundleFlacError::FrameHeaderCrc8Mismatch {
                recorded: self.header.header_crc8,
                computed: decoded.header_crc8,
            });
        }
        if self.header.sample_rate_hz != stream_info.sample_rate_hz {
            return Err(BundleFlacError::FrameStreamParameterMismatch {
                frame_index,
                detail: format!(
                    "帧采样率 {} Hz 与流信息 {} Hz 不匹配",
                    self.header.sample_rate_hz, stream_info.sample_rate_hz
                ),
            });
        }
        if self.header.channel_assignment.channel_count() != stream_info.channels {
            return Err(BundleFlacError::FrameStreamParameterMismatch {
                frame_index,
                detail: format!(
                    "帧声道数 {} 与流信息 {} 声道不匹配",
                    self.header.channel_assignment.channel_count(),
                    stream_info.channels
                ),
            });
        }
        if self.header.bits_per_sample != stream_info.bits_per_sample {
            return Err(BundleFlacError::FrameStreamParameterMismatch {
                frame_index,
                detail: format!(
                    "帧位深 {} 位与流信息 {} 位不匹配",
                    self.header.bits_per_sample, stream_info.bits_per_sample
                ),
            });
        }
        let min_allowed = if is_last_frame {
            1
        } else {
            stream_info.min_block_size
        };
        if self.header.block_size < min_allowed
            || self.header.block_size > stream_info.max_block_size
        {
            return Err(BundleFlacError::FrameBlockSizeOutOfBounds {
                frame_index,
                block_size: self.header.block_size,
                min_block_size: min_allowed,
                max_block_size: stream_info.max_block_size,
            });
        }

        let mut body = header_bytes;
        body.extend_from_slice(&self.payload);
        let computed_crc16 = crc16_flac(&body);
        if self.footer_crc16 != computed_crc16 {
            return Err(BundleFlacError::FrameFooterCrc16Mismatch {
                recorded: self.footer_crc16,
                computed: computed_crc16,
            });
        }
        Ok(body.len() + 2)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SeekPoint {
    pub sample_number: u64,
    pub stream_offset: u64,
    pub frame_samples: u16,
}

impl SeekPoint {
    pub fn is_placeholder(self) -> bool {
        self.sample_number == u64::MAX
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PcmAssetBuffer {
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub bits_per_sample: u8,
    pub interleaved_samples: Vec<i32>,
}

impl PcmAssetBuffer {
    pub fn validate(&self) -> Result<(), BundleFlacError> {
        if self.sample_rate_hz == 0 || self.sample_rate_hz > 655_350 {
            return Err(BundleFlacError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !(1..=8).contains(&self.channels) {
            return Err(BundleFlacError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        let depth = SampleDepth::from_bits(self.bits_per_sample)?;
        if !self
            .interleaved_samples
            .len()
            .is_multiple_of(usize::from(self.channels))
        {
            return Err(BundleFlacError::PcmAlignmentInvalid {
                sample_len: self.interleaved_samples.len(),
                channels: self.channels,
            });
        }
        let (lo, hi) = depth.signed_bounds();
        for (idx, &sample) in self.interleaved_samples.iter().enumerate() {
            let s64 = i64::from(sample);
            if s64 < lo || s64 > hi {
                return Err(BundleFlacError::PcmSampleOutOfRange {
                    index: idx,
                    value: sample,
                    bits_per_sample: self.bits_per_sample,
                });
            }
        }
        Ok(())
    }

    pub fn frame_count(&self) -> Result<u64, BundleFlacError> {
        self.validate()?;
        Ok((self.interleaved_samples.len() / usize::from(self.channels)) as u64)
    }

    pub fn compute_pcm_md5(&self) -> Result<[u8; 16], BundleFlacError> {
        self.validate()?;
        let depth = SampleDepth::from_bits(self.bits_per_sample)?;
        let width = depth.bytes_per_sample();
        let mut raw = Vec::with_capacity(self.interleaved_samples.len() * width);
        for &sample in &self.interleaved_samples {
            let le = sample.to_le_bytes();
            raw.extend_from_slice(&le[..width]);
        }
        Ok(md5_digest(&raw))
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LosslessComparisonResult {
    pub is_bit_exact: bool,
    pub total_frames: u64,
    pub mismatch_count: u64,
    pub max_abs_diff: u64,
    pub first_mismatch_frame: Option<u64>,
    pub first_mismatch_channel: Option<u8>,
    pub source_md5: [u8; 16],
    pub decoded_md5: [u8; 16],
}

pub fn verify_pcm_bit_exact(
    source: &PcmAssetBuffer,
    decoded: &PcmAssetBuffer,
) -> Result<LosslessComparisonResult, BundleFlacError> {
    source.validate()?;
    decoded.validate()?;
    if source.sample_rate_hz != decoded.sample_rate_hz {
        return Err(BundleFlacError::PcmFormatMismatch {
            detail: format!(
                "采样率不同：源为 {} Hz，解码为 {} Hz",
                source.sample_rate_hz, decoded.sample_rate_hz
            ),
        });
    }
    if source.channels != decoded.channels {
        return Err(BundleFlacError::PcmFormatMismatch {
            detail: format!(
                "声道数不同：源为 {} 声道，解码为 {} 声道",
                source.channels, decoded.channels
            ),
        });
    }
    if source.bits_per_sample != decoded.bits_per_sample {
        return Err(BundleFlacError::PcmFormatMismatch {
            detail: format!(
                "位深不同：源为 {} 位，解码为 {} 位",
                source.bits_per_sample, decoded.bits_per_sample
            ),
        });
    }
    if source.interleaved_samples.len() != decoded.interleaved_samples.len() {
        return Err(BundleFlacError::PcmFormatMismatch {
            detail: format!(
                "总采样长度不同：源为 {}，解码为 {}",
                source.interleaved_samples.len(),
                decoded.interleaved_samples.len()
            ),
        });
    }

    let channels_usize = usize::from(source.channels);
    let mut mismatch_count = 0u64;
    let mut max_abs_diff = 0u64;
    let mut first_mismatch_frame = None;
    let mut first_mismatch_channel = None;

    for (idx, (&a, &b)) in source
        .interleaved_samples
        .iter()
        .zip(decoded.interleaved_samples.iter())
        .enumerate()
    {
        if a != b {
            mismatch_count += 1;
            let diff = (i64::from(a) - i64::from(b)).unsigned_abs();
            if diff > max_abs_diff {
                max_abs_diff = diff;
            }
            if first_mismatch_frame.is_none() {
                first_mismatch_frame = Some((idx / channels_usize) as u64);
                first_mismatch_channel = Some((idx % channels_usize) as u8);
            }
        }
    }

    let source_md5 = source.compute_pcm_md5()?;
    let decoded_md5 = decoded.compute_pcm_md5()?;
    let is_bit_exact = mismatch_count == 0 && source_md5 == decoded_md5;

    Ok(LosslessComparisonResult {
        is_bit_exact,
        total_frames: (source.interleaved_samples.len() / channels_usize) as u64,
        mismatch_count,
        max_abs_diff,
        first_mismatch_frame,
        first_mismatch_channel,
        source_md5,
        decoded_md5,
    })
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BundleCompressionPolicy {
    pub compression_profile: CompressionProfile,
    pub require_pcm_md5: bool,
    pub require_frame_crc_check: bool,
    pub require_seektable_monotonic: bool,
    pub require_streaminfo_total_samples_match: bool,
    pub allow_variable_block_size: bool,
    pub max_single_asset_bytes: u64,
    pub max_total_bundle_bytes: u64,
    pub strict_path_normalization: bool,
}

impl BundleCompressionPolicy {
    pub fn studio_archival_default() -> Self {
        Self {
            compression_profile: CompressionProfile::MaxArchive,
            require_pcm_md5: true,
            require_frame_crc_check: true,
            require_seektable_monotonic: true,
            require_streaminfo_total_samples_match: true,
            allow_variable_block_size: false,
            max_single_asset_bytes: 2 * 1024 * 1024 * 1024,
            max_total_bundle_bytes: 32 * 1024 * 1024 * 1024,
            strict_path_normalization: true,
        }
    }

    pub fn fast_transfer_preset() -> Self {
        Self {
            compression_profile: CompressionProfile::FastArchive,
            require_pcm_md5: true,
            require_frame_crc_check: true,
            require_seektable_monotonic: true,
            require_streaminfo_total_samples_match: true,
            allow_variable_block_size: true,
            max_single_asset_bytes: 1024 * 1024 * 1024,
            max_total_bundle_bytes: 8 * 1024 * 1024 * 1024,
            strict_path_normalization: true,
        }
    }

    pub fn validate(&self) -> Result<(), BundleFlacError> {
        let _ = self.compression_profile.level()?;
        if self.max_single_asset_bytes == 0 {
            return Err(BundleFlacError::InvalidPolicyLimit {
                field: "max_single_asset_bytes",
            });
        }
        if self.max_total_bundle_bytes == 0
            || self.max_total_bundle_bytes < self.max_single_asset_bytes
        {
            return Err(BundleFlacError::InvalidPolicyLimit {
                field: "max_total_bundle_bytes",
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FlacAssetArchiveRecord {
    pub asset_id: String,
    pub relative_path: String,
    pub kind: BundleAssetKind,
    pub stream_info: FlacStreamInfo,
    pub vorbis_tags: BTreeMap<String, String>,
    pub seek_table: Vec<SeekPoint>,
    pub frames: Vec<FlacFramePacket>,
    pub original_pcm_bytes: u64,
    pub encoded_flac_bytes: u64,
    pub archive_md5: [u8; 16],
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AuxiliaryBundleFile {
    pub entry_id: String,
    pub relative_path: String,
    pub kind: BundleAssetKind,
    pub payload_bytes: u64,
    pub payload_md5: [u8; 16],
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectBundleManifest {
    pub bundle_id: String,
    pub project_name: String,
    pub schema_version: u32,
    pub created_timestamp_ms: u64,
    pub sample_rate_hz: u32,
    pub policy: BundleCompressionPolicy,
    pub flac_assets: BTreeMap<String, FlacAssetArchiveRecord>,
    pub auxiliary_files: BTreeMap<String, AuxiliaryBundleFile>,
    pub total_original_pcm_bytes: u64,
    pub total_archive_bytes: u64,
    pub compression_ratio_bps: u32,
    pub manifest_fingerprint_fnv1a: u64,
    pub manifest_md5: [u8; 16],
}

#[derive(Clone, Debug)]
pub struct ProjectFlacArchiveBuilder {
    bundle_id: String,
    project_name: String,
    schema_version: u32,
    created_timestamp_ms: u64,
    sample_rate_hz: u32,
    policy: BundleCompressionPolicy,
    flac_assets: BTreeMap<String, FlacAssetArchiveRecord>,
    auxiliary_files: BTreeMap<String, AuxiliaryBundleFile>,
    registered_paths: BTreeSet<String>,
    accumulated_bytes: u64,
}

impl ProjectFlacArchiveBuilder {
    pub fn new(
        bundle_id: String,
        project_name: String,
        created_timestamp_ms: u64,
        sample_rate_hz: u32,
        policy: BundleCompressionPolicy,
    ) -> Result<Self, BundleFlacError> {
        if bundle_id.trim().is_empty() {
            return Err(BundleFlacError::EmptyIdentifier { field: "bundle_id" });
        }
        if project_name.trim().is_empty() {
            return Err(BundleFlacError::EmptyIdentifier {
                field: "project_name",
            });
        }
        if sample_rate_hz == 0 || sample_rate_hz > 655_350 {
            return Err(BundleFlacError::InvalidSampleRate { sample_rate_hz });
        }
        policy.validate()?;
        Ok(Self {
            bundle_id,
            project_name,
            schema_version: 1,
            created_timestamp_ms,
            sample_rate_hz,
            policy,
            flac_assets: BTreeMap::new(),
            auxiliary_files: BTreeMap::new(),
            registered_paths: BTreeSet::new(),
            accumulated_bytes: 0,
        })
    }

    pub fn add_flac_asset(
        &mut self,
        asset_id: String,
        relative_path: String,
        kind: BundleAssetKind,
        stream_info: FlacStreamInfo,
        vorbis_tags: BTreeMap<String, String>,
        seek_table: Vec<SeekPoint>,
        frames: Vec<FlacFramePacket>,
    ) -> Result<(), BundleFlacError> {
        if asset_id.trim().is_empty() {
            return Err(BundleFlacError::EmptyIdentifier { field: "asset_id" });
        }
        if !kind.is_flac_audio() {
            return Err(BundleFlacError::AssetKindMismatch {
                asset_id,
                kind_label: kind.label_zh(),
            });
        }
        validate_relative_path(&relative_path, self.policy.strict_path_normalization)?;
        if self.flac_assets.contains_key(&asset_id) || self.auxiliary_files.contains_key(&asset_id)
        {
            return Err(BundleFlacError::DuplicateAssetId { asset_id });
        }
        if self.registered_paths.contains(&relative_path) {
            return Err(BundleFlacError::DuplicateRelativePath {
                path: relative_path,
            });
        }
        for key in vorbis_tags.keys() {
            validate_vorbis_tag_key(key)?;
        }

        stream_info.validate()?;
        if self.policy.require_pcm_md5 && stream_info.pcm_md5 == [0u8; 16] {
            return Err(BundleFlacError::MissingPcmMd5 { asset_id });
        }
        if frames.is_empty() {
            return Err(BundleFlacError::EmptyFlacFrameList { asset_id });
        }

        let mut encoded_stream = Vec::new();
        encoded_stream.extend_from_slice(b"fLaC");
        let streaminfo_bytes = stream_info.encode_streaminfo_bytes()?;
        encoded_stream.push(0x80);
        encoded_stream.push(0x00);
        encoded_stream.push(0x00);
        encoded_stream.push(34);
        encoded_stream.extend_from_slice(&streaminfo_bytes);

        let mut sum_samples = 0u64;
        let last_idx = frames.len() - 1;
        for (idx, frame) in frames.iter().enumerate() {
            if !self.policy.allow_variable_block_size
                && frame.header.blocking_strategy == FlacBlockingStrategy::VariableBlockSize
            {
                return Err(BundleFlacError::VariableBlockSizeDisallowed {
                    asset_id,
                    frame_index: idx,
                });
            }
            let target_pos = match frame.header.blocking_strategy {
                FlacBlockingStrategy::FixedBlockSize => idx as u64,
                FlacBlockingStrategy::VariableBlockSize => sum_samples,
            };
            if frame.header.frame_or_sample_number != target_pos {
                return Err(BundleFlacError::FrameSequenceDiscontinuity {
                    asset_id,
                    frame_index: idx,
                    target_position: target_pos,
                    actual_position: frame.header.frame_or_sample_number,
                });
            }
            if self.policy.require_frame_crc_check {
                let _ = frame.verify_frame_integrity(idx, &stream_info, idx == last_idx)?;
            }
            let wire = frame.to_wire_bytes()?;
            encoded_stream.extend_from_slice(&wire);
            sum_samples = sum_samples.saturating_add(u64::from(frame.header.block_size));
        }

        if self.policy.require_streaminfo_total_samples_match
            && stream_info.total_samples != sum_samples
        {
            return Err(BundleFlacError::TotalSamplesMismatch {
                asset_id,
                header_samples: stream_info.total_samples,
                frame_sum_samples: sum_samples,
            });
        }

        if self.policy.require_seektable_monotonic {
            validate_seek_table(&asset_id, &seek_table, stream_info.total_samples)?;
        }

        let encoded_flac_bytes = encoded_stream.len() as u64;
        if encoded_flac_bytes > self.policy.max_single_asset_bytes {
            return Err(BundleFlacError::AssetSizeLimitExceeded {
                asset_id,
                actual_bytes: encoded_flac_bytes,
                limit_bytes: self.policy.max_single_asset_bytes,
            });
        }
        let next_total = self.accumulated_bytes.saturating_add(encoded_flac_bytes);
        if next_total > self.policy.max_total_bundle_bytes {
            return Err(BundleFlacError::BundleSizeLimitExceeded {
                actual_bytes: next_total,
                limit_bytes: self.policy.max_total_bundle_bytes,
            });
        }

        let original_pcm_bytes = stream_info.uncompressed_pcm_bytes()?;
        let archive_md5 = md5_digest(&encoded_stream);

        self.registered_paths.insert(relative_path.clone());
        self.accumulated_bytes = next_total;
        self.flac_assets.insert(
            asset_id.clone(),
            FlacAssetArchiveRecord {
                asset_id,
                relative_path,
                kind,
                stream_info,
                vorbis_tags,
                seek_table,
                frames,
                original_pcm_bytes,
                encoded_flac_bytes,
                archive_md5,
            },
        );
        Ok(())
    }

    pub fn add_auxiliary_file(
        &mut self,
        entry_id: String,
        relative_path: String,
        kind: BundleAssetKind,
        payload: &[u8],
    ) -> Result<(), BundleFlacError> {
        if entry_id.trim().is_empty() {
            return Err(BundleFlacError::EmptyIdentifier { field: "entry_id" });
        }
        if kind.is_flac_audio() {
            return Err(BundleFlacError::AssetKindMismatch {
                asset_id: entry_id,
                kind_label: kind.label_zh(),
            });
        }
        validate_relative_path(&relative_path, self.policy.strict_path_normalization)?;
        if self.flac_assets.contains_key(&entry_id) || self.auxiliary_files.contains_key(&entry_id)
        {
            return Err(BundleFlacError::DuplicateAssetId { asset_id: entry_id });
        }
        if self.registered_paths.contains(&relative_path) {
            return Err(BundleFlacError::DuplicateRelativePath {
                path: relative_path,
            });
        }

        let payload_bytes = payload.len() as u64;
        if payload_bytes > self.policy.max_single_asset_bytes {
            return Err(BundleFlacError::AssetSizeLimitExceeded {
                asset_id: entry_id,
                actual_bytes: payload_bytes,
                limit_bytes: self.policy.max_single_asset_bytes,
            });
        }
        let next_total = self.accumulated_bytes.saturating_add(payload_bytes);
        if next_total > self.policy.max_total_bundle_bytes {
            return Err(BundleFlacError::BundleSizeLimitExceeded {
                actual_bytes: next_total,
                limit_bytes: self.policy.max_total_bundle_bytes,
            });
        }

        let payload_md5 = md5_digest(payload);
        self.registered_paths.insert(relative_path.clone());
        self.accumulated_bytes = next_total;
        self.auxiliary_files.insert(
            entry_id.clone(),
            AuxiliaryBundleFile {
                entry_id,
                relative_path,
                kind,
                payload_bytes,
                payload_md5,
            },
        );
        Ok(())
    }

    pub fn seal(self) -> Result<ProjectBundleManifest, BundleFlacError> {
        if self.flac_assets.is_empty() && self.auxiliary_files.is_empty() {
            return Err(BundleFlacError::EmptyBundle);
        }

        let mut total_original_pcm_bytes = 0u64;
        let mut total_flac_bytes = 0u64;
        for rec in self.flac_assets.values() {
            total_original_pcm_bytes =
                total_original_pcm_bytes.saturating_add(rec.original_pcm_bytes);
            total_flac_bytes = total_flac_bytes.saturating_add(rec.encoded_flac_bytes);
        }

        let compression_ratio_bps = if total_original_pcm_bytes == 0 {
            10_000
        } else {
            let scaled = u128::from(total_flac_bytes)
                .saturating_mul(10_000)
                .checked_div(u128::from(total_original_pcm_bytes))
                .map_or(10_000, |v| v);
            if scaled > u128::from(u32::MAX) {
                u32::MAX
            } else {
                scaled as u32
            }
        };

        let mut manifest = ProjectBundleManifest {
            bundle_id: self.bundle_id,
            project_name: self.project_name,
            schema_version: self.schema_version,
            created_timestamp_ms: self.created_timestamp_ms,
            sample_rate_hz: self.sample_rate_hz,
            policy: self.policy,
            flac_assets: self.flac_assets,
            auxiliary_files: self.auxiliary_files,
            total_original_pcm_bytes,
            total_archive_bytes: self.accumulated_bytes,
            compression_ratio_bps,
            manifest_fingerprint_fnv1a: 0,
            manifest_md5: [0u8; 16],
        };

        let canonical = serialize_manifest_canonical(&manifest);
        manifest.manifest_fingerprint_fnv1a = fnv1a_64(&canonical);
        manifest.manifest_md5 = md5_digest(&canonical);
        Ok(manifest)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BundleVerifyIssue {
    pub severity: IssueSeverity,
    pub asset_id: Option<String>,
    pub message_zh: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AssetVerifySummary {
    pub asset_id: String,
    pub relative_path: String,
    pub frames_verified: usize,
    pub samples_verified: u64,
    pub pcm_bit_exact_checked: bool,
    pub pcm_bit_exact_passed: bool,
    pub compression_ratio_bps: u32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BundleVerifyReport {
    pub bundle_id: String,
    pub verdict: BundleVerifyVerdict,
    pub total_flac_assets: usize,
    pub total_auxiliary_files: usize,
    pub total_frames_verified: usize,
    pub total_samples_verified: u64,
    pub compression_ratio_bps: u32,
    pub asset_summaries: BTreeMap<String, AssetVerifySummary>,
    pub issues: Vec<BundleVerifyIssue>,
}

pub fn verify_project_bundle(
    manifest: &ProjectBundleManifest,
    decoded_pcm_map: &BTreeMap<String, PcmAssetBuffer>,
) -> Result<BundleVerifyReport, BundleFlacError> {
    manifest.policy.validate()?;

    let canonical = serialize_manifest_canonical(manifest);
    let computed_fp = fnv1a_64(&canonical);
    if computed_fp != manifest.manifest_fingerprint_fnv1a {
        return Err(BundleFlacError::ManifestFingerprintMismatch {
            recorded: manifest.manifest_fingerprint_fnv1a,
            computed: computed_fp,
        });
    }
    let computed_md5 = md5_digest(&canonical);
    if computed_md5 != manifest.manifest_md5 {
        return Err(BundleFlacError::ManifestMd5Mismatch);
    }

    let mut issues = Vec::new();
    let mut asset_summaries = BTreeMap::new();
    let mut seen_paths = BTreeSet::new();
    let mut total_frames_verified = 0usize;
    let mut total_samples_verified = 0u64;

    for (asset_id, rec) in &manifest.flac_assets {
        if !seen_paths.insert(rec.relative_path.clone()) {
            issues.push(BundleVerifyIssue {
                severity: IssueSeverity::Error,
                asset_id: Some(asset_id.clone()),
                message_zh: format!("归档内存在冲突路径：{}", rec.relative_path),
            });
        }
        if let Err(err) = validate_relative_path(
            &rec.relative_path,
            manifest.policy.strict_path_normalization,
        ) {
            issues.push(BundleVerifyIssue {
                severity: IssueSeverity::Error,
                asset_id: Some(asset_id.clone()),
                message_zh: err.to_string(),
            });
        }
        if let Err(err) = rec.stream_info.validate() {
            issues.push(BundleVerifyIssue {
                severity: IssueSeverity::Error,
                asset_id: Some(asset_id.clone()),
                message_zh: err.to_string(),
            });
        }
        if manifest.policy.require_pcm_md5 && rec.stream_info.pcm_md5 == [0u8; 16] {
            issues.push(BundleVerifyIssue {
                severity: IssueSeverity::Error,
                asset_id: Some(asset_id.clone()),
                message_zh: "流信息缺少原始采样完整性摘要".to_string(),
            });
        }
        if rec.stream_info.sample_rate_hz != manifest.sample_rate_hz {
            issues.push(BundleVerifyIssue {
                severity: IssueSeverity::Warning,
                asset_id: Some(asset_id.clone()),
                message_zh: format!(
                    "资产采样率 {} Hz 与工程基准采样率 {} Hz 不同，打开时需重采样",
                    rec.stream_info.sample_rate_hz, manifest.sample_rate_hz
                ),
            });
        }

        let mut asset_samples = 0u64;
        let last_idx = rec.frames.len().saturating_sub(1);
        for (idx, frame) in rec.frames.iter().enumerate() {
            if manifest.policy.require_frame_crc_check
                && let Err(err) =
                    frame.verify_frame_integrity(idx, &rec.stream_info, idx == last_idx)
            {
                issues.push(BundleVerifyIssue {
                    severity: IssueSeverity::Error,
                    asset_id: Some(asset_id.clone()),
                    message_zh: err.to_string(),
                });
            }
            let target_pos = match frame.header.blocking_strategy {
                FlacBlockingStrategy::FixedBlockSize => idx as u64,
                FlacBlockingStrategy::VariableBlockSize => asset_samples,
            };
            if frame.header.frame_or_sample_number != target_pos {
                issues.push(BundleVerifyIssue {
                    severity: IssueSeverity::Error,
                    asset_id: Some(asset_id.clone()),
                    message_zh: format!(
                        "第 {idx} 帧序号连续性中断：目标位置 {target_pos}，实际位置 {}",
                        frame.header.frame_or_sample_number
                    ),
                });
            }
            asset_samples = asset_samples.saturating_add(u64::from(frame.header.block_size));
        }

        if manifest.policy.require_streaminfo_total_samples_match
            && asset_samples != rec.stream_info.total_samples
        {
            issues.push(BundleVerifyIssue {
                severity: IssueSeverity::Error,
                asset_id: Some(asset_id.clone()),
                message_zh: format!(
                    "流信息声明总采样数 {} 与帧累计采样数 {} 不一致",
                    rec.stream_info.total_samples, asset_samples
                ),
            });
        }

        if manifest.policy.require_seektable_monotonic
            && let Err(err) =
                validate_seek_table(asset_id, &rec.seek_table, rec.stream_info.total_samples)
        {
            issues.push(BundleVerifyIssue {
                severity: IssueSeverity::Error,
                asset_id: Some(asset_id.clone()),
                message_zh: err.to_string(),
            });
        }

        let mut pcm_checked = false;
        let mut pcm_passed = true;
        if let Some(decoded_pcm) = decoded_pcm_map.get(asset_id) {
            pcm_checked = true;
            match decoded_pcm.compute_pcm_md5() {
                Ok(decoded_md5) => {
                    if decoded_md5 != rec.stream_info.pcm_md5 {
                        pcm_passed = false;
                        issues.push(BundleVerifyIssue {
                            severity: IssueSeverity::Error,
                            asset_id: Some(asset_id.clone()),
                            message_zh: "解码后原始采样摘要与流信息记录不一致，未能保证逐比特无损"
                                .to_string(),
                        });
                    }
                    match decoded_pcm.frame_count() {
                        Ok(fc) if fc != rec.stream_info.total_samples => {
                            pcm_passed = false;
                            issues.push(BundleVerifyIssue {
                                severity: IssueSeverity::Error,
                                asset_id: Some(asset_id.clone()),
                                message_zh: format!(
                                    "解码采样帧数 {fc} 与流信息声明 {} 不一致",
                                    rec.stream_info.total_samples
                                ),
                            });
                        }
                        Ok(_) => {}
                        Err(err) => {
                            pcm_passed = false;
                            issues.push(BundleVerifyIssue {
                                severity: IssueSeverity::Error,
                                asset_id: Some(asset_id.clone()),
                                message_zh: err.to_string(),
                            });
                        }
                    }
                }
                Err(err) => {
                    pcm_passed = false;
                    issues.push(BundleVerifyIssue {
                        severity: IssueSeverity::Error,
                        asset_id: Some(asset_id.clone()),
                        message_zh: err.to_string(),
                    });
                }
            }
        }

        let asset_ratio_bps = if rec.original_pcm_bytes == 0 {
            10_000
        } else {
            let scaled = u128::from(rec.encoded_flac_bytes)
                .saturating_mul(10_000)
                .checked_div(u128::from(rec.original_pcm_bytes))
                .map_or(10_000, |v| v);
            if scaled > u128::from(u32::MAX) {
                u32::MAX
            } else {
                scaled as u32
            }
        };

        total_frames_verified += rec.frames.len();
        total_samples_verified = total_samples_verified.saturating_add(asset_samples);

        asset_summaries.insert(
            asset_id.clone(),
            AssetVerifySummary {
                asset_id: asset_id.clone(),
                relative_path: rec.relative_path.clone(),
                frames_verified: rec.frames.len(),
                samples_verified: asset_samples,
                pcm_bit_exact_checked: pcm_checked,
                pcm_bit_exact_passed: pcm_passed,
                compression_ratio_bps: asset_ratio_bps,
            },
        );
    }

    for (entry_id, aux) in &manifest.auxiliary_files {
        if !seen_paths.insert(aux.relative_path.clone()) {
            issues.push(BundleVerifyIssue {
                severity: IssueSeverity::Error,
                asset_id: Some(entry_id.clone()),
                message_zh: format!("辅助文件路径与已有条目冲突：{}", aux.relative_path),
            });
        }
    }

    let has_error = issues.iter().any(|i| i.severity == IssueSeverity::Error);
    let has_warning = issues.iter().any(|i| i.severity == IssueSeverity::Warning);
    let verdict = if has_error {
        BundleVerifyVerdict::Failed
    } else if has_warning {
        BundleVerifyVerdict::PassedWithWarnings
    } else {
        BundleVerifyVerdict::Passed
    };

    Ok(BundleVerifyReport {
        bundle_id: manifest.bundle_id.clone(),
        verdict,
        total_flac_assets: manifest.flac_assets.len(),
        total_auxiliary_files: manifest.auxiliary_files.len(),
        total_frames_verified,
        total_samples_verified,
        compression_ratio_bps: manifest.compression_ratio_bps,
        asset_summaries,
        issues,
    })
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BundleManifestDiff {
    pub added_flac_assets: BTreeSet<String>,
    pub removed_flac_assets: BTreeSet<String>,
    pub modified_flac_assets: BTreeSet<String>,
    pub added_auxiliary_files: BTreeSet<String>,
    pub removed_auxiliary_files: BTreeSet<String>,
    pub modified_auxiliary_files: BTreeSet<String>,
    pub archive_bytes_delta: i128,
    pub fingerprint_changed: bool,
}

pub fn diff_bundle_manifests(
    before: &ProjectBundleManifest,
    after: &ProjectBundleManifest,
) -> BundleManifestDiff {
    let mut added_flac_assets = BTreeSet::new();
    let mut removed_flac_assets = BTreeSet::new();
    let mut modified_flac_assets = BTreeSet::new();

    for (id, after_rec) in &after.flac_assets {
        match before.flac_assets.get(id) {
            None => {
                added_flac_assets.insert(id.clone());
            }
            Some(before_rec) => {
                if before_rec.archive_md5 != after_rec.archive_md5
                    || before_rec.stream_info.pcm_md5 != after_rec.stream_info.pcm_md5
                    || before_rec.relative_path != after_rec.relative_path
                {
                    modified_flac_assets.insert(id.clone());
                }
            }
        }
    }
    for id in before.flac_assets.keys() {
        if !after.flac_assets.contains_key(id) {
            removed_flac_assets.insert(id.clone());
        }
    }

    let mut added_auxiliary_files = BTreeSet::new();
    let mut removed_auxiliary_files = BTreeSet::new();
    let mut modified_auxiliary_files = BTreeSet::new();

    for (id, after_aux) in &after.auxiliary_files {
        match before.auxiliary_files.get(id) {
            None => {
                added_auxiliary_files.insert(id.clone());
            }
            Some(before_aux) => {
                if before_aux.payload_md5 != after_aux.payload_md5
                    || before_aux.relative_path != after_aux.relative_path
                {
                    modified_auxiliary_files.insert(id.clone());
                }
            }
        }
    }
    for id in before.auxiliary_files.keys() {
        if !after.auxiliary_files.contains_key(id) {
            removed_auxiliary_files.insert(id.clone());
        }
    }

    BundleManifestDiff {
        added_flac_assets,
        removed_flac_assets,
        modified_flac_assets,
        added_auxiliary_files,
        removed_auxiliary_files,
        modified_auxiliary_files,
        archive_bytes_delta: i128::from(after.total_archive_bytes)
            - i128::from(before.total_archive_bytes),
        fingerprint_changed: before.manifest_fingerprint_fnv1a != after.manifest_fingerprint_fnv1a,
    }
}

pub fn crc8_flac(data: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &byte in data {
        crc ^= byte;
        for _ in 0..8 {
            if (crc & 0x80) != 0 {
                crc = (crc << 1) ^ 0x07;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

pub fn crc16_flac(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &byte in data {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x8005;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

pub fn fnv1a_64(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn md5_digest(input: &[u8]) -> [u8; 16] {
    const SHIFTS: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76a_a478,
        0xe8c7_b756,
        0x2420_70db,
        0xc1bd_ceee,
        0xf57c_0faf,
        0x4787_c62a,
        0xa830_4613,
        0xfd46_9501,
        0x6980_98d8,
        0x8b44_f7af,
        0xffff_5bb1,
        0x895c_d7be,
        0x6b90_1122,
        0xfd98_7193,
        0xa679_438e,
        0x49b4_0821,
        0xf61e_2562,
        0xc040_b340,
        0x265e_5a51,
        0xe9b6_c7aa,
        0xd62f_105d,
        0x0244_1453,
        0xd8a1_e681,
        0xe7d3_fbc8,
        0x21e1_cde6,
        0xc337_07d6,
        0xf4d5_0d87,
        0x455a_14ed,
        0xa9e3_e905,
        0xfcef_a3f8,
        0x676f_02d9,
        0x8d2a_4c8a,
        0xfffa_3942,
        0x8771_f681,
        0x6d9d_6122,
        0xfde5_380c,
        0xa4be_ea44,
        0x4bde_cfa9,
        0xf6bb_4b60,
        0xbebf_bc70,
        0x289b_7ec6,
        0xeaa1_27fa,
        0xd4ef_3085,
        0x0488_1d05,
        0xd9d4_d039,
        0xe6db_99e5,
        0x1fa2_7cf8,
        0xc4ac_5665,
        0xf429_2244,
        0x432a_ff97,
        0xab94_23a7,
        0xfc93_a039,
        0x655b_59c3,
        0x8f0c_cc92,
        0xffef_f47d,
        0x8584_5dd1,
        0x6fa8_7e4f,
        0xfe2c_e6e0,
        0xa301_4314,
        0x4e08_11a1,
        0xf753_7e82,
        0xbd3a_f235,
        0x2ad7_d2bb,
        0xeb86_d391,
    ];

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(input.len() + 72);
    padded.extend_from_slice(input);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x6745_2301;
    let mut b0: u32 = 0xefcd_ab89;
    let mut c0: u32 = 0x98ba_dcfe;
    let mut d0: u32 = 0x1032_5476;

    for chunk in padded.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            let base = i * 4;
            m[i] = u32::from_le_bytes([
                chunk[base],
                chunk[base + 1],
                chunk[base + 2],
                chunk[base + 3],
            ]);
        }

        let mut a = a0;
        let mut b = b0;
        let mut c = c0;
        let mut d = d0;

        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(SHIFTS[i]));
            a = temp;
        }

        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

pub fn encode_utf8_coded_u64(value: u64) -> Result<Vec<u8>, BundleFlacError> {
    if value <= 0x7F {
        Ok(vec![value as u8])
    } else if value <= 0x07FF {
        Ok(vec![
            0xC0 | ((value >> 6) as u8),
            0x80 | ((value & 0x3F) as u8),
        ])
    } else if value <= 0xFFFF {
        Ok(vec![
            0xE0 | ((value >> 12) as u8),
            0x80 | (((value >> 6) & 0x3F) as u8),
            0x80 | ((value & 0x3F) as u8),
        ])
    } else if value <= 0x001F_FFFF {
        Ok(vec![
            0xF0 | ((value >> 18) as u8),
            0x80 | (((value >> 12) & 0x3F) as u8),
            0x80 | (((value >> 6) & 0x3F) as u8),
            0x80 | ((value & 0x3F) as u8),
        ])
    } else if value <= 0x03FF_FFFF {
        Ok(vec![
            0xF8 | ((value >> 24) as u8),
            0x80 | (((value >> 18) & 0x3F) as u8),
            0x80 | (((value >> 12) & 0x3F) as u8),
            0x80 | (((value >> 6) & 0x3F) as u8),
            0x80 | ((value & 0x3F) as u8),
        ])
    } else if value <= 0x7FFF_FFFF {
        Ok(vec![
            0xFC | ((value >> 30) as u8),
            0x80 | (((value >> 24) & 0x3F) as u8),
            0x80 | (((value >> 18) & 0x3F) as u8),
            0x80 | (((value >> 12) & 0x3F) as u8),
            0x80 | (((value >> 6) & 0x3F) as u8),
            0x80 | ((value & 0x3F) as u8),
        ])
    } else if value <= 0x000F_FFFF_FFFF {
        Ok(vec![
            0xFE,
            0x80 | (((value >> 30) & 0x3F) as u8),
            0x80 | (((value >> 24) & 0x3F) as u8),
            0x80 | (((value >> 18) & 0x3F) as u8),
            0x80 | (((value >> 12) & 0x3F) as u8),
            0x80 | (((value >> 6) & 0x3F) as u8),
            0x80 | ((value & 0x3F) as u8),
        ])
    } else {
        Err(BundleFlacError::InvalidUtf8CodedNumber { value })
    }
}

pub fn decode_utf8_coded_u64(bytes: &[u8]) -> Result<(u64, usize), BundleFlacError> {
    if bytes.is_empty() {
        return Err(BundleFlacError::TruncatedUtf8CodedNumber);
    }
    let first = bytes[0];
    let (total_len, mut acc): (usize, u64) = if (first & 0x80) == 0 {
        return Ok((u64::from(first), 1));
    } else if (first & 0xE0) == 0xC0 {
        (2, u64::from(first & 0x1F))
    } else if (first & 0xF0) == 0xE0 {
        (3, u64::from(first & 0x0F))
    } else if (first & 0xF8) == 0xF0 {
        (4, u64::from(first & 0x07))
    } else if (first & 0xFC) == 0xF8 {
        (5, u64::from(first & 0x03))
    } else if (first & 0xFE) == 0xFC {
        (6, u64::from(first & 0x01))
    } else if first == 0xFE {
        (7, 0)
    } else {
        return Err(BundleFlacError::TruncatedUtf8CodedNumber);
    };

    if bytes.len() < total_len {
        return Err(BundleFlacError::TruncatedUtf8CodedNumber);
    }
    for &b in &bytes[1..total_len] {
        if (b & 0xC0) != 0x80 {
            return Err(BundleFlacError::TruncatedUtf8CodedNumber);
        }
        acc = (acc << 6) | u64::from(b & 0x3F);
    }
    Ok((acc, total_len))
}

fn validate_relative_path(path: &str, strict: bool) -> Result<(), BundleFlacError> {
    if path.is_empty() || path.contains('\0') {
        return Err(BundleFlacError::InvalidRelativePath {
            path: path.to_string(),
        });
    }
    if strict {
        if path.starts_with('/') || path.ends_with('/') || path.contains('\\') {
            return Err(BundleFlacError::InvalidRelativePath {
                path: path.to_string(),
            });
        }
        for segment in path.split('/') {
            if segment.is_empty() || segment == "." || segment == ".." {
                return Err(BundleFlacError::InvalidRelativePath {
                    path: path.to_string(),
                });
            }
        }
    }
    Ok(())
}

fn validate_vorbis_tag_key(key: &str) -> Result<(), BundleFlacError> {
    if key.is_empty() {
        return Err(BundleFlacError::InvalidVorbisTagKey {
            key: key.to_string(),
        });
    }
    for byte in key.bytes() {
        if !(0x20..=0x7D).contains(&byte) || byte == b'=' {
            return Err(BundleFlacError::InvalidVorbisTagKey {
                key: key.to_string(),
            });
        }
    }
    Ok(())
}

fn validate_seek_table(
    asset_id: &str,
    seek_table: &[SeekPoint],
    total_samples: u64,
) -> Result<(), BundleFlacError> {
    let mut prev_sample: Option<u64> = None;
    let mut seen_placeholder = false;
    for (idx, pt) in seek_table.iter().enumerate() {
        if pt.is_placeholder() {
            seen_placeholder = true;
            continue;
        }
        if seen_placeholder {
            return Err(BundleFlacError::NonMonotonicSeekTable {
                asset_id: asset_id.to_string(),
                index: idx,
            });
        }
        if total_samples > 0 && pt.sample_number >= total_samples {
            return Err(BundleFlacError::SeekPointOutOfRange {
                asset_id: asset_id.to_string(),
                sample_number: pt.sample_number,
                total_samples,
            });
        }
        if let Some(prev) = prev_sample
            && pt.sample_number <= prev
        {
            return Err(BundleFlacError::NonMonotonicSeekTable {
                asset_id: asset_id.to_string(),
                index: idx,
            });
        }
        prev_sample = Some(pt.sample_number);
    }
    Ok(())
}

fn serialize_manifest_canonical(manifest: &ProjectBundleManifest) -> Vec<u8> {
    let mut buf = Vec::new();
    push_str_len_prefixed(&mut buf, &manifest.bundle_id);
    push_str_len_prefixed(&mut buf, &manifest.project_name);
    buf.extend_from_slice(&manifest.schema_version.to_be_bytes());
    buf.extend_from_slice(&manifest.created_timestamp_ms.to_be_bytes());
    buf.extend_from_slice(&manifest.sample_rate_hz.to_be_bytes());
    buf.extend_from_slice(&manifest.total_original_pcm_bytes.to_be_bytes());
    buf.extend_from_slice(&manifest.total_archive_bytes.to_be_bytes());
    buf.extend_from_slice(&manifest.compression_ratio_bps.to_be_bytes());

    buf.extend_from_slice(&(manifest.flac_assets.len() as u64).to_be_bytes());
    for (id, rec) in &manifest.flac_assets {
        push_str_len_prefixed(&mut buf, id);
        push_str_len_prefixed(&mut buf, &rec.relative_path);
        buf.push(rec.kind.tag_code());
        buf.extend_from_slice(&rec.stream_info.sample_rate_hz.to_be_bytes());
        buf.push(rec.stream_info.channels);
        buf.push(rec.stream_info.bits_per_sample);
        buf.extend_from_slice(&rec.stream_info.total_samples.to_be_bytes());
        buf.extend_from_slice(&rec.stream_info.pcm_md5);
        buf.extend_from_slice(&rec.original_pcm_bytes.to_be_bytes());
        buf.extend_from_slice(&rec.encoded_flac_bytes.to_be_bytes());
        buf.extend_from_slice(&rec.archive_md5);
        buf.extend_from_slice(&(rec.vorbis_tags.len() as u64).to_be_bytes());
        for (k, v) in &rec.vorbis_tags {
            push_str_len_prefixed(&mut buf, k);
            push_str_len_prefixed(&mut buf, v);
        }
        buf.extend_from_slice(&(rec.frames.len() as u64).to_be_bytes());
        for frame in &rec.frames {
            buf.extend_from_slice(&frame.header.block_size.to_be_bytes());
            buf.extend_from_slice(&frame.header.frame_or_sample_number.to_be_bytes());
            buf.push(frame.header.header_crc8);
            buf.extend_from_slice(&frame.footer_crc16.to_be_bytes());
        }
    }

    buf.extend_from_slice(&(manifest.auxiliary_files.len() as u64).to_be_bytes());
    for (id, aux) in &manifest.auxiliary_files {
        push_str_len_prefixed(&mut buf, id);
        push_str_len_prefixed(&mut buf, &aux.relative_path);
        buf.push(aux.kind.tag_code());
        buf.extend_from_slice(&aux.payload_bytes.to_be_bytes());
        buf.extend_from_slice(&aux.payload_md5);
    }

    buf
}

fn push_str_len_prefixed(buf: &mut Vec<u8>, text: &str) {
    buf.extend_from_slice(&(text.len() as u64).to_be_bytes());
    buf.extend_from_slice(text.as_bytes());
}

#[cfg(test)]
mod tests;
