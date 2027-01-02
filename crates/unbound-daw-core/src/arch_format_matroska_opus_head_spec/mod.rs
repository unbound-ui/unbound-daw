use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const OPUS_HEAD_MAGIC: &[u8; 8] = b"OpusHead";
const OPUS_HEAD_MIN_LEN: usize = 19;
const OPUS_HEAD_EXT_HEADER_LEN: usize = 21;
const OPUS_SUPPORTED_MAJOR_VERSION: u8 = 0;
const OPUS_INTERNAL_SAMPLE_RATE_HZ: u64 = 48_000;
const NANOS_PER_SECOND: u64 = 1_000_000_000;
const DEFAULT_SEEK_PRE_ROLL_NS: u64 = 80_000_000;
const DEFAULT_MAX_SEEK_PRE_ROLL_NS: u64 = 500_000_000;
const DEFAULT_MAX_CODEC_DELAY_NS: u64 = 1_000_000_000;
const DEFAULT_DELAY_TOLERANCE_NS: u64 = 20_834;
const DEFAULT_MAX_INPUT_SAMPLE_RATE_HZ: u32 = 384_000;
const SILENT_CHANNEL_INDEX: u8 = 255;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatroskaOpusHeadError {
    BufferTooShort {
        actual: usize,
        minimum: usize,
    },
    InvalidMagic {
        actual: [u8; 8],
    },
    UnsupportedMajorVersion {
        version: u8,
        major: u8,
    },
    ZeroChannelCount,
    InvalidFamilyZeroLength {
        actual: usize,
        expected: usize,
    },
    InvalidExtendedLength {
        actual: usize,
        expected: usize,
        channel_count: u8,
    },
    InvalidMappingFamily {
        family: u8,
    },
    InvalidFamilyChannelCount {
        family: u8,
        channel_count: u8,
    },
    InvalidAmbisonicsChannelCount {
        channel_count: u8,
    },
    InvalidStreamCount {
        stream_count: u8,
        channel_count: u8,
    },
    InvalidCoupledCount {
        coupled_count: u8,
        stream_count: u8,
    },
    StreamSumOverflow {
        stream_count: u8,
        coupled_count: u8,
        channel_count: u8,
    },
    InvalidChannelMappingIndex {
        position: usize,
        value: u8,
        limit: u8,
    },
    MissingMappingTable {
        family: u8,
    },
    UnexpectedMappingTable {
        family: u8,
    },
    MappingTableLengthMismatch {
        actual: usize,
        expected: usize,
    },
    ZeroInputSampleRateNotAllowed,
    InputSampleRateOutOfRange {
        actual: u32,
        maximum: u32,
    },
    CodecDelayExceedsMax {
        actual_ns: u64,
        max_ns: u64,
    },
    CodecDelayMismatch {
        actual_ns: u64,
        expected_ns: u64,
        delta_ns: u64,
        tolerance_ns: u64,
    },
    SeekPreRollTooSmall {
        actual_ns: u64,
        min_ns: u64,
    },
    SeekPreRollExceedsMax {
        actual_ns: u64,
        max_ns: u64,
    },
    NanosecondConversionOverflow {
        ns: u64,
    },
    InvalidTrackNumber,
    DuplicateTrackNumber {
        track_number: u64,
    },
    EmptyTrackList,
    InvalidPolicyRange {
        min_ns: u64,
        max_ns: u64,
    },
}

impl fmt::Display for MatroskaOpusHeadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort { actual, minimum } => {
                write!(
                    f,
                    "私有数据头长度不足：实际 {actual} 字节，至少需要 {minimum} 字节"
                )
            }
            Self::InvalidMagic { actual } => {
                write!(f, "魔数签名非法：实际字节序列 {actual:?}，必须为 OpusHead")
            }
            Self::UnsupportedMajorVersion { version, major } => {
                write!(
                    f,
                    "不支持的主版本号：原始版本值 {version}（主版本 {major}，仅支持主版本 0）"
                )
            }
            Self::ZeroChannelCount => {
                write!(f, "声道数不能为 0")
            }
            Self::InvalidFamilyZeroLength { actual, expected } => {
                write!(
                    f,
                    "映射族 0 的私有数据头长度必须为 {expected} 字节，实际为 {actual} 字节"
                )
            }
            Self::InvalidExtendedLength {
                actual,
                expected,
                channel_count,
            } => {
                write!(
                    f,
                    "扩展映射表长度不匹配：声道数 {channel_count} 要求 {expected} 字节，实际为 {actual} 字节"
                )
            }
            Self::InvalidMappingFamily { family } => {
                write!(f, "不支持的声道映射族编号：{family}")
            }
            Self::InvalidFamilyChannelCount {
                family,
                channel_count,
            } => {
                write!(f, "映射族 {family} 不允许声道数 {channel_count}")
            }
            Self::InvalidAmbisonicsChannelCount { channel_count } => {
                write!(
                    f,
                    "全景声映射族 2 的声道数 {channel_count} 非法，不满足阶数平方或加二规则"
                )
            }
            Self::InvalidStreamCount {
                stream_count,
                channel_count,
            } => {
                write!(
                    f,
                    "基础流数量 {stream_count} 非法，必须在 1 至 {channel_count} 之间"
                )
            }
            Self::InvalidCoupledCount {
                coupled_count,
                stream_count,
            } => {
                write!(
                    f,
                    "耦合流数量 {coupled_count} 不能大于基础流数量 {stream_count}"
                )
            }
            Self::StreamSumOverflow {
                stream_count,
                coupled_count,
                channel_count,
            } => {
                write!(
                    f,
                    "基础流 {stream_count} 与耦合流 {coupled_count} 之和超出总声道数 {channel_count}"
                )
            }
            Self::InvalidChannelMappingIndex {
                position,
                value,
                limit,
            } => {
                write!(
                    f,
                    "声道映射索引越界：位置 {position} 的值为 {value}，有效上限小于 {limit} 或为静音标记 255"
                )
            }
            Self::MissingMappingTable { family } => {
                write!(f, "映射族 {family} 必须提供扩展声道映射表")
            }
            Self::UnexpectedMappingTable { family } => {
                write!(f, "映射族 {family} 不允许附带扩展声道映射表")
            }
            Self::MappingTableLengthMismatch { actual, expected } => {
                write!(f, "声道映射数组长度不匹配：实际 {actual}，要求 {expected}")
            }
            Self::ZeroInputSampleRateNotAllowed => {
                write!(f, "当前策略不允许输入采样率为 0")
            }
            Self::InputSampleRateOutOfRange { actual, maximum } => {
                write!(f, "输入采样率 {actual} 超出策略上限 {maximum}")
            }
            Self::CodecDelayExceedsMax { actual_ns, max_ns } => {
                write!(f, "编解码延迟 {actual_ns} 纳秒超出上限 {max_ns} 纳秒")
            }
            Self::CodecDelayMismatch {
                actual_ns,
                expected_ns,
                delta_ns,
                tolerance_ns,
            } => {
                write!(
                    f,
                    "编解码延迟不一致：实际 {actual_ns} 纳秒，预期 {expected_ns} 纳秒，偏差 {delta_ns} 纳秒超出容差 {tolerance_ns} 纳秒"
                )
            }
            Self::SeekPreRollTooSmall { actual_ns, min_ns } => {
                write!(f, "定位预卷 {actual_ns} 纳秒低于下限 {min_ns} 纳秒")
            }
            Self::SeekPreRollExceedsMax { actual_ns, max_ns } => {
                write!(f, "定位预卷 {actual_ns} 纳秒超出上限 {max_ns} 纳秒")
            }
            Self::NanosecondConversionOverflow { ns } => {
                write!(f, "纳秒值 {ns} 换算为 48 千赫采样点时发生溢出")
            }
            Self::InvalidTrackNumber => {
                write!(f, "轨道编号必须大于 0")
            }
            Self::DuplicateTrackNumber { track_number } => {
                write!(f, "检测到重复的轨道编号：{track_number}")
            }
            Self::EmptyTrackList => {
                write!(f, "轨道清单不能为空")
            }
            Self::InvalidPolicyRange { min_ns, max_ns } => {
                write!(
                    f,
                    "边界策略区间非法：下限 {min_ns} 纳秒大于上限 {max_ns} 纳秒"
                )
            }
        }
    }
}

impl std::error::Error for MatroskaOpusHeadError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OpusChannelMappingFamily {
    RtpMonoStereo,
    VorbisSurround,
    Ambisonics,
    DiscreteUndefined,
    Unknown(u8),
}

impl OpusChannelMappingFamily {
    pub fn from_byte(value: u8) -> Self {
        match value {
            0 => Self::RtpMonoStereo,
            1 => Self::VorbisSurround,
            2 => Self::Ambisonics,
            255 => Self::DiscreteUndefined,
            other => Self::Unknown(other),
        }
    }

    pub fn to_byte(self) -> u8 {
        match self {
            Self::RtpMonoStereo => 0,
            Self::VorbisSurround => 1,
            Self::Ambisonics => 2,
            Self::DiscreteUndefined => 255,
            Self::Unknown(other) => other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusChannelMappingTable {
    pub stream_count: u8,
    pub coupled_count: u8,
    pub channel_mapping: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusHead {
    pub version: u8,
    pub channel_count: u8,
    pub pre_skip: u16,
    pub input_sample_rate: u32,
    pub output_gain_q7_8: i16,
    pub mapping_family: OpusChannelMappingFamily,
    pub mapping_table: Option<OpusChannelMappingTable>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusBoundaryPolicy {
    pub max_codec_delay_ns: u64,
    pub min_seek_pre_roll_ns: u64,
    pub max_seek_pre_roll_ns: u64,
    pub max_delay_rounding_tolerance_ns: u64,
    pub require_matching_codec_delay: bool,
    pub allow_zero_input_sample_rate: bool,
    pub reject_unknown_mapping_family: bool,
    pub max_input_sample_rate_hz: u32,
}

impl Default for OpusBoundaryPolicy {
    fn default() -> Self {
        Self {
            max_codec_delay_ns: DEFAULT_MAX_CODEC_DELAY_NS,
            min_seek_pre_roll_ns: DEFAULT_SEEK_PRE_ROLL_NS,
            max_seek_pre_roll_ns: DEFAULT_MAX_SEEK_PRE_ROLL_NS,
            max_delay_rounding_tolerance_ns: DEFAULT_DELAY_TOLERANCE_NS,
            require_matching_codec_delay: true,
            allow_zero_input_sample_rate: true,
            reject_unknown_mapping_family: true,
            max_input_sample_rate_hz: DEFAULT_MAX_INPUT_SAMPLE_RATE_HZ,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatroskaOpusTrackSpec {
    pub track_number: u64,
    pub codec_private: Vec<u8>,
    pub codec_delay_ns: u64,
    pub seek_pre_roll_ns: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedOpusTrack {
    pub track_number: u64,
    pub head: OpusHead,
    pub codec_delay_ns: u64,
    pub expected_codec_delay_ns: u64,
    pub codec_delay_delta_ns: u64,
    pub seek_pre_roll_ns: u64,
    pub seek_pre_roll_samples_48k: u64,
    pub active_channel_count: usize,
    pub silent_channel_count: usize,
    pub used_stream_indices: BTreeSet<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusContainerAudit {
    pub track_count: usize,
    pub tracks: BTreeMap<u64, ValidatedOpusTrack>,
    pub family_counts: BTreeMap<u8, usize>,
    pub max_pre_skip: u16,
    pub max_codec_delay_ns: u64,
    pub max_seek_pre_roll_ns: u64,
}

pub fn pre_skip_to_codec_delay_ns(pre_skip: u16) -> u64 {
    let numerator = (pre_skip as u128).saturating_mul(NANOS_PER_SECOND as u128);
    (numerator / (OPUS_INTERNAL_SAMPLE_RATE_HZ as u128)) as u64
}

pub fn pre_skip_to_codec_delay_ns_rounded(pre_skip: u16) -> u64 {
    let numerator = (pre_skip as u128)
        .saturating_mul(NANOS_PER_SECOND as u128)
        .saturating_add((OPUS_INTERNAL_SAMPLE_RATE_HZ / 2) as u128);
    (numerator / (OPUS_INTERNAL_SAMPLE_RATE_HZ as u128)) as u64
}

pub fn ns_to_samples_48k_checked(ns: u64) -> Result<u64, MatroskaOpusHeadError> {
    let product = (ns as u128).checked_mul(OPUS_INTERNAL_SAMPLE_RATE_HZ as u128);
    let Some(numerator) = product else {
        return Err(MatroskaOpusHeadError::NanosecondConversionOverflow { ns });
    };
    let samples = numerator / (NANOS_PER_SECOND as u128);
    u64::try_from(samples).map_err(|_| MatroskaOpusHeadError::NanosecondConversionOverflow { ns })
}

pub fn is_valid_ambisonics_channel_count(channel_count: u8) -> bool {
    if channel_count == 0 {
        return false;
    }
    let ch = channel_count as u32;
    let mut order: u32 = 0;
    loop {
        let base = (order + 1) * (order + 1);
        if base > ch {
            return false;
        }
        if base == ch || base + 2 == ch {
            return true;
        }
        order += 1;
    }
}

fn validate_family_channel_count(
    family: OpusChannelMappingFamily,
    channel_count: u8,
) -> Result<(), MatroskaOpusHeadError> {
    match family {
        OpusChannelMappingFamily::RtpMonoStereo => {
            if channel_count == 1 || channel_count == 2 {
                Ok(())
            } else {
                Err(MatroskaOpusHeadError::InvalidFamilyChannelCount {
                    family: 0,
                    channel_count,
                })
            }
        }
        OpusChannelMappingFamily::VorbisSurround => {
            if (1..=8).contains(&channel_count) {
                Ok(())
            } else {
                Err(MatroskaOpusHeadError::InvalidFamilyChannelCount {
                    family: 1,
                    channel_count,
                })
            }
        }
        OpusChannelMappingFamily::Ambisonics => {
            if is_valid_ambisonics_channel_count(channel_count) {
                Ok(())
            } else {
                Err(MatroskaOpusHeadError::InvalidAmbisonicsChannelCount { channel_count })
            }
        }
        OpusChannelMappingFamily::DiscreteUndefined => Ok(()),
        OpusChannelMappingFamily::Unknown(_) => Ok(()),
    }
}

fn validate_mapping_table(
    channel_count: u8,
    table: &OpusChannelMappingTable,
) -> Result<(usize, usize, BTreeSet<u8>), MatroskaOpusHeadError> {
    if table.stream_count == 0 || table.stream_count > channel_count {
        return Err(MatroskaOpusHeadError::InvalidStreamCount {
            stream_count: table.stream_count,
            channel_count,
        });
    }
    if table.coupled_count > table.stream_count {
        return Err(MatroskaOpusHeadError::InvalidCoupledCount {
            coupled_count: table.coupled_count,
            stream_count: table.stream_count,
        });
    }
    let total_decoded = (table.stream_count as u16) + (table.coupled_count as u16);
    if total_decoded > (channel_count as u16) {
        return Err(MatroskaOpusHeadError::StreamSumOverflow {
            stream_count: table.stream_count,
            coupled_count: table.coupled_count,
            channel_count,
        });
    }
    let expected_len = channel_count as usize;
    if table.channel_mapping.len() != expected_len {
        return Err(MatroskaOpusHeadError::MappingTableLengthMismatch {
            actual: table.channel_mapping.len(),
            expected: expected_len,
        });
    }

    let limit = total_decoded as u8;
    let mut active_count: usize = 0;
    let mut silent_count: usize = 0;
    let mut used_indices = BTreeSet::new();

    for (position, value) in table.channel_mapping.iter().copied().enumerate() {
        if value == SILENT_CHANNEL_INDEX {
            silent_count += 1;
        } else if value < limit {
            active_count += 1;
            used_indices.insert(value);
        } else {
            return Err(MatroskaOpusHeadError::InvalidChannelMappingIndex {
                position,
                value,
                limit,
            });
        }
    }

    Ok((active_count, silent_count, used_indices))
}

pub fn parse_opus_head(bytes: &[u8]) -> Result<OpusHead, MatroskaOpusHeadError> {
    if bytes.len() < OPUS_HEAD_MIN_LEN {
        return Err(MatroskaOpusHeadError::BufferTooShort {
            actual: bytes.len(),
            minimum: OPUS_HEAD_MIN_LEN,
        });
    }

    let magic: [u8; 8] = [
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ];
    if &magic != OPUS_HEAD_MAGIC {
        return Err(MatroskaOpusHeadError::InvalidMagic { actual: magic });
    }

    let version = bytes[8];
    let major = version >> 4;
    if major != OPUS_SUPPORTED_MAJOR_VERSION {
        return Err(MatroskaOpusHeadError::UnsupportedMajorVersion { version, major });
    }

    let channel_count = bytes[9];
    if channel_count == 0 {
        return Err(MatroskaOpusHeadError::ZeroChannelCount);
    }

    let pre_skip = u16::from_le_bytes([bytes[10], bytes[11]]);
    let input_sample_rate = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    let output_gain_q7_8 = i16::from_le_bytes([bytes[16], bytes[17]]);
    let mapping_family = OpusChannelMappingFamily::from_byte(bytes[18]);

    validate_family_channel_count(mapping_family, channel_count)?;

    let mapping_table = match mapping_family {
        OpusChannelMappingFamily::RtpMonoStereo => {
            if bytes.len() != OPUS_HEAD_MIN_LEN {
                return Err(MatroskaOpusHeadError::InvalidFamilyZeroLength {
                    actual: bytes.len(),
                    expected: OPUS_HEAD_MIN_LEN,
                });
            }
            None
        }
        _ => {
            let expected = OPUS_HEAD_EXT_HEADER_LEN + (channel_count as usize);
            if bytes.len() != expected {
                return Err(MatroskaOpusHeadError::InvalidExtendedLength {
                    actual: bytes.len(),
                    expected,
                    channel_count,
                });
            }
            let table = OpusChannelMappingTable {
                stream_count: bytes[19],
                coupled_count: bytes[20],
                channel_mapping: bytes[OPUS_HEAD_EXT_HEADER_LEN..expected].to_vec(),
            };
            let _ = validate_mapping_table(channel_count, &table)?;
            Some(table)
        }
    };

    Ok(OpusHead {
        version,
        channel_count,
        pre_skip,
        input_sample_rate,
        output_gain_q7_8,
        mapping_family,
        mapping_table,
    })
}

pub fn encode_opus_head(head: &OpusHead) -> Result<Vec<u8>, MatroskaOpusHeadError> {
    let major = head.version >> 4;
    if major != OPUS_SUPPORTED_MAJOR_VERSION {
        return Err(MatroskaOpusHeadError::UnsupportedMajorVersion {
            version: head.version,
            major,
        });
    }
    if head.channel_count == 0 {
        return Err(MatroskaOpusHeadError::ZeroChannelCount);
    }
    validate_family_channel_count(head.mapping_family, head.channel_count)?;

    let mut out = Vec::with_capacity(OPUS_HEAD_EXT_HEADER_LEN + (head.channel_count as usize));
    out.extend_from_slice(OPUS_HEAD_MAGIC);
    out.push(head.version);
    out.push(head.channel_count);
    out.extend_from_slice(&head.pre_skip.to_le_bytes());
    out.extend_from_slice(&head.input_sample_rate.to_le_bytes());
    out.extend_from_slice(&head.output_gain_q7_8.to_le_bytes());
    out.push(head.mapping_family.to_byte());

    match head.mapping_family {
        OpusChannelMappingFamily::RtpMonoStereo => {
            if head.mapping_table.is_some() {
                return Err(MatroskaOpusHeadError::UnexpectedMappingTable { family: 0 });
            }
        }
        other => {
            let Some(table) = head.mapping_table.as_ref() else {
                return Err(MatroskaOpusHeadError::MissingMappingTable {
                    family: other.to_byte(),
                });
            };
            let _ = validate_mapping_table(head.channel_count, table)?;
            out.push(table.stream_count);
            out.push(table.coupled_count);
            out.extend_from_slice(&table.channel_mapping);
        }
    }

    Ok(out)
}

pub fn validate_codec_delay_ns(
    pre_skip: u16,
    codec_delay_ns: u64,
    policy: &OpusBoundaryPolicy,
) -> Result<(u64, u64), MatroskaOpusHeadError> {
    if codec_delay_ns > policy.max_codec_delay_ns {
        return Err(MatroskaOpusHeadError::CodecDelayExceedsMax {
            actual_ns: codec_delay_ns,
            max_ns: policy.max_codec_delay_ns,
        });
    }
    let expected_ns = pre_skip_to_codec_delay_ns_rounded(pre_skip);
    let delta_ns = codec_delay_ns.abs_diff(expected_ns);
    if policy.require_matching_codec_delay && delta_ns > policy.max_delay_rounding_tolerance_ns {
        return Err(MatroskaOpusHeadError::CodecDelayMismatch {
            actual_ns: codec_delay_ns,
            expected_ns,
            delta_ns,
            tolerance_ns: policy.max_delay_rounding_tolerance_ns,
        });
    }
    Ok((expected_ns, delta_ns))
}

pub fn validate_seek_pre_roll_ns(
    seek_pre_roll_ns: u64,
    policy: &OpusBoundaryPolicy,
) -> Result<u64, MatroskaOpusHeadError> {
    if policy.min_seek_pre_roll_ns > policy.max_seek_pre_roll_ns {
        return Err(MatroskaOpusHeadError::InvalidPolicyRange {
            min_ns: policy.min_seek_pre_roll_ns,
            max_ns: policy.max_seek_pre_roll_ns,
        });
    }
    if seek_pre_roll_ns < policy.min_seek_pre_roll_ns {
        return Err(MatroskaOpusHeadError::SeekPreRollTooSmall {
            actual_ns: seek_pre_roll_ns,
            min_ns: policy.min_seek_pre_roll_ns,
        });
    }
    if seek_pre_roll_ns > policy.max_seek_pre_roll_ns {
        return Err(MatroskaOpusHeadError::SeekPreRollExceedsMax {
            actual_ns: seek_pre_roll_ns,
            max_ns: policy.max_seek_pre_roll_ns,
        });
    }
    ns_to_samples_48k_checked(seek_pre_roll_ns)
}

pub fn validate_matroska_opus_track(
    spec: &MatroskaOpusTrackSpec,
    policy: &OpusBoundaryPolicy,
) -> Result<ValidatedOpusTrack, MatroskaOpusHeadError> {
    if spec.track_number == 0 {
        return Err(MatroskaOpusHeadError::InvalidTrackNumber);
    }

    let head = parse_opus_head(&spec.codec_private)?;

    if policy.reject_unknown_mapping_family
        && let OpusChannelMappingFamily::Unknown(family) = head.mapping_family
    {
        return Err(MatroskaOpusHeadError::InvalidMappingFamily { family });
    }

    if head.input_sample_rate == 0 {
        if !policy.allow_zero_input_sample_rate {
            return Err(MatroskaOpusHeadError::ZeroInputSampleRateNotAllowed);
        }
    } else if head.input_sample_rate > policy.max_input_sample_rate_hz {
        return Err(MatroskaOpusHeadError::InputSampleRateOutOfRange {
            actual: head.input_sample_rate,
            maximum: policy.max_input_sample_rate_hz,
        });
    }

    let (expected_codec_delay_ns, codec_delay_delta_ns) =
        validate_codec_delay_ns(head.pre_skip, spec.codec_delay_ns, policy)?;
    let seek_pre_roll_samples_48k = validate_seek_pre_roll_ns(spec.seek_pre_roll_ns, policy)?;

    let (active_channel_count, silent_channel_count, used_stream_indices) =
        match head.mapping_table.as_ref() {
            Some(table) => validate_mapping_table(head.channel_count, table)?,
            None => {
                let mut indices = BTreeSet::new();
                for ch in 0..head.channel_count {
                    indices.insert(ch);
                }
                (head.channel_count as usize, 0, indices)
            }
        };

    Ok(ValidatedOpusTrack {
        track_number: spec.track_number,
        head,
        codec_delay_ns: spec.codec_delay_ns,
        expected_codec_delay_ns,
        codec_delay_delta_ns,
        seek_pre_roll_ns: spec.seek_pre_roll_ns,
        seek_pre_roll_samples_48k,
        active_channel_count,
        silent_channel_count,
        used_stream_indices,
    })
}

pub fn audit_matroska_opus_tracks(
    specs: &[MatroskaOpusTrackSpec],
    policy: &OpusBoundaryPolicy,
) -> Result<OpusContainerAudit, MatroskaOpusHeadError> {
    if specs.is_empty() {
        return Err(MatroskaOpusHeadError::EmptyTrackList);
    }

    let mut tracks = BTreeMap::new();
    let mut family_counts = BTreeMap::new();
    let mut max_pre_skip: u16 = 0;
    let mut max_codec_delay_ns: u64 = 0;
    let mut max_seek_pre_roll_ns: u64 = 0;

    for spec in specs {
        if tracks.contains_key(&spec.track_number) {
            return Err(MatroskaOpusHeadError::DuplicateTrackNumber {
                track_number: spec.track_number,
            });
        }
        let validated = validate_matroska_opus_track(spec, policy)?;
        let family_key = validated.head.mapping_family.to_byte();
        let entry = family_counts.entry(family_key).or_insert(0);
        *entry += 1;
        if validated.head.pre_skip > max_pre_skip {
            max_pre_skip = validated.head.pre_skip;
        }
        if validated.codec_delay_ns > max_codec_delay_ns {
            max_codec_delay_ns = validated.codec_delay_ns;
        }
        if validated.seek_pre_roll_ns > max_seek_pre_roll_ns {
            max_seek_pre_roll_ns = validated.seek_pre_roll_ns;
        }
        tracks.insert(validated.track_number, validated);
    }

    Ok(OpusContainerAudit {
        track_count: tracks.len(),
        tracks,
        family_counts,
        max_pre_skip,
        max_codec_delay_ns,
        max_seek_pre_roll_ns,
    })
}

#[cfg(test)]
mod tests;
