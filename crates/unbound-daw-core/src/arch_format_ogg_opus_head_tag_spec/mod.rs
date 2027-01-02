use std::collections::{BTreeMap, BTreeSet};

const OPUS_HEAD_MAGIC: [u8; 8] = *b"OpusHead";
const OPUS_HEAD_BASE_LEN: usize = 19;
const OPUS_HEAD_SILENT_INDEX: u8 = 255;
const OPUS_SAMPLE_RATE_HZ: f64 = 48_000.0;
const OPUS_RECOMMENDED_PRE_SKIP_SAMPLES: u16 = 3_840;
const Q7_8_SCALE: f64 = 256.0;
const DB_TO_LINEAR_DENOM: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OpusVersionClass {
    CanonicalV1,
    CompatibleMinor { major: u8, minor: u8 },
    InvalidZero,
    UnsupportedMajor { major: u8, minor: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OpusChannelMappingFamily {
    RtpStereoOrMono,
    VorbisOrder,
    UndefinedDiscrete,
    ReservedUnknown(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusChannelMappingTable {
    pub stream_count: u8,
    pub coupled_count: u8,
    pub mapping: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusHead {
    pub version: u8,
    pub channel_count: u8,
    pub pre_skip: u16,
    pub input_sample_rate: u32,
    pub output_gain_q7_8: i16,
    pub mapping_family: u8,
    pub mapping_table: Option<OpusChannelMappingTable>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpusHeadPolicy {
    pub require_exact_version_one: bool,
    pub allow_reserved_mapping_family: bool,
    pub require_exact_header_length: bool,
    pub max_pre_skip_samples: Option<u16>,
    pub max_abs_output_gain_q7_8: Option<i16>,
    pub allow_silent_channels: bool,
}

impl Default for OpusHeadPolicy {
    fn default() -> Self {
        Self {
            require_exact_version_one: false,
            allow_reserved_mapping_family: false,
            require_exact_header_length: true,
            max_pre_skip_samples: None,
            max_abs_output_gain_q7_8: None,
            allow_silent_channels: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpusHeadReport {
    pub version_class: OpusVersionClass,
    pub mapping_family_class: OpusChannelMappingFamily,
    pub pre_skip_ms: f64,
    pub is_pre_skip_recommended_min: bool,
    pub output_gain_db: f64,
    pub output_gain_linear: f64,
    pub decoded_stream_channels: u16,
    pub silent_channel_count: usize,
    pub used_stream_indices: BTreeSet<u8>,
    pub stream_to_output_channels: BTreeMap<u8, Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpusHeadError {
    HeaderTooShort {
        actual: usize,
        minimum: usize,
    },
    InvalidMagic {
        actual: [u8; 8],
    },
    InvalidVersionZero,
    UnsupportedMajorVersion {
        version: u8,
        major: u8,
        minor: u8,
    },
    NonCanonicalVersionRejected {
        version: u8,
    },
    ZeroChannelCount,
    InvalidFamilyZeroChannelCount {
        channel_count: u8,
    },
    InvalidFamilyOneChannelCount {
        channel_count: u8,
    },
    ReservedMappingFamilyRejected {
        mapping_family: u8,
    },
    UnexpectedTrailingBytes {
        expected: usize,
        actual: usize,
    },
    MissingMappingTable {
        mapping_family: u8,
        actual: usize,
        required: usize,
    },
    ZeroStreamCount,
    CoupledExceedsStreams {
        coupled_count: u8,
        stream_count: u8,
    },
    MappingLengthMismatch {
        expected: usize,
        actual: usize,
    },
    InvalidChannelMappingIndex {
        output_channel: usize,
        stream_index: u8,
        decoded_channels: u16,
    },
    SilentChannelDisallowed {
        output_channel: usize,
    },
    PreSkipExceedsLimit {
        pre_skip: u16,
        max_allowed: u16,
    },
    OutputGainExceedsLimit {
        output_gain_q7_8: i16,
        max_abs_allowed: i16,
    },
    NegativeGainLimit {
        max_abs_allowed: i16,
    },
    NonFiniteGainDb,
    GainDbOutOfRange {
        min_db_q7_8: i16,
        max_db_q7_8: i16,
    },
}

impl core::fmt::Display for OpusHeadError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::HeaderTooShort { actual, minimum } => {
                write!(
                    f,
                    "OpusHead 头部长度不足：实际 {actual} 字节，最少需要 {minimum} 字节"
                )
            }
            Self::InvalidMagic { actual } => {
                write!(f, "OpusHead 魔术字无效：实际为 {actual:?}")
            }
            Self::InvalidVersionZero => {
                write!(f, "OpusHead 版本号不能为 0")
            }
            Self::UnsupportedMajorVersion {
                version,
                major,
                minor,
            } => {
                write!(
                    f,
                    "不支持的 OpusHead 主版本号：版本字节 {version}（主版本 {major}，次版本 {minor}）"
                )
            }
            Self::NonCanonicalVersionRejected { version } => {
                write!(
                    f,
                    "严格模式拒绝非标准 OpusHead 版本号：实际 {version}，要求为 1"
                )
            }
            Self::ZeroChannelCount => {
                write!(f, "OpusHead 输出声道数不能为 0")
            }
            Self::InvalidFamilyZeroChannelCount { channel_count } => {
                write!(f, "声道映射族 0 仅支持 1 或 2 声道，实际为 {channel_count}")
            }
            Self::InvalidFamilyOneChannelCount { channel_count } => {
                write!(
                    f,
                    "声道映射族 1（Vorbis 顺序）仅支持 1 至 8 声道，实际为 {channel_count}"
                )
            }
            Self::ReservedMappingFamilyRejected { mapping_family } => {
                write!(f, "拒绝保留或未知的声道映射族：{mapping_family}")
            }
            Self::UnexpectedTrailingBytes { expected, actual } => {
                write!(
                    f,
                    "OpusHead 头部存在多余字节：预期 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::MissingMappingTable {
                mapping_family,
                actual,
                required,
            } => {
                write!(
                    f,
                    "声道映射族 {mapping_family} 缺少完整映射表：实际 {actual} 字节，需要至少 {required} 字节"
                )
            }
            Self::ZeroStreamCount => {
                write!(f, "声道映射表中的总流数 N 必须大于等于 1")
            }
            Self::CoupledExceedsStreams {
                coupled_count,
                stream_count,
            } => {
                write!(
                    f,
                    "耦合立体声流数 M（{coupled_count}）不能超过总流数 N（{stream_count}）"
                )
            }
            Self::MappingLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "声道映射数组长度不匹配：预期 {expected} 项，实际 {actual} 项"
                )
            }
            Self::InvalidChannelMappingIndex {
                output_channel,
                stream_index,
                decoded_channels,
            } => {
                write!(
                    f,
                    "输出声道 {output_channel} 映射索引 {stream_index} 越界，解码可用声道数为 {decoded_channels}"
                )
            }
            Self::SilentChannelDisallowed { output_channel } => {
                write!(
                    f,
                    "策略禁止静音占位声道（索引 255），出现在输出声道 {output_channel}"
                )
            }
            Self::PreSkipExceedsLimit {
                pre_skip,
                max_allowed,
            } => {
                write!(f, "预跳过采样数 {pre_skip} 超过策略上限 {max_allowed}")
            }
            Self::OutputGainExceedsLimit {
                output_gain_q7_8,
                max_abs_allowed,
            } => {
                write!(
                    f,
                    "输出增益 Q7.8 值 {output_gain_q7_8} 的绝对值超过策略上限 {max_abs_allowed}"
                )
            }
            Self::NegativeGainLimit { max_abs_allowed } => {
                write!(f, "策略中的输出增益绝对值上限不能为负数：{max_abs_allowed}")
            }
            Self::NonFiniteGainDb => {
                write!(f, "输出增益分贝值必须为有限实数")
            }
            Self::GainDbOutOfRange {
                min_db_q7_8,
                max_db_q7_8,
            } => {
                write!(
                    f,
                    "输出增益分贝值超出 Q7.8 表示范围（{min_db_q7_8}..={max_db_q7_8}）"
                )
            }
        }
    }
}

impl std::error::Error for OpusHeadError {}

pub fn classify_version(version: u8) -> OpusVersionClass {
    if version == 0 {
        return OpusVersionClass::InvalidZero;
    }
    let major = version >> 4;
    let minor = version & 0x0f;
    if version == 1 {
        OpusVersionClass::CanonicalV1
    } else if major == 0 {
        OpusVersionClass::CompatibleMinor { major, minor }
    } else {
        OpusVersionClass::UnsupportedMajor { major, minor }
    }
}

pub fn classify_channel_mapping_family(mapping_family: u8) -> OpusChannelMappingFamily {
    match mapping_family {
        0 => OpusChannelMappingFamily::RtpStereoOrMono,
        1 => OpusChannelMappingFamily::VorbisOrder,
        255 => OpusChannelMappingFamily::UndefinedDiscrete,
        other => OpusChannelMappingFamily::ReservedUnknown(other),
    }
}

pub fn pre_skip_to_ms(pre_skip: u16) -> f64 {
    f64::from(pre_skip) / (OPUS_SAMPLE_RATE_HZ / 1_000.0)
}

pub fn q7_8_to_db(output_gain_q7_8: i16) -> f64 {
    f64::from(output_gain_q7_8) / Q7_8_SCALE
}

pub fn q7_8_to_linear_gain(output_gain_q7_8: i16) -> f64 {
    let db = q7_8_to_db(output_gain_q7_8);
    10.0_f64.powf(db / DB_TO_LINEAR_DENOM)
}

pub fn db_to_q7_8(gain_db: f64) -> Result<i16, OpusHeadError> {
    if !gain_db.is_finite() {
        return Err(OpusHeadError::NonFiniteGainDb);
    }
    let scaled = (gain_db * Q7_8_SCALE).round();
    if scaled < f64::from(i16::MIN) || scaled > f64::from(i16::MAX) {
        return Err(OpusHeadError::GainDbOutOfRange {
            min_db_q7_8: i16::MIN,
            max_db_q7_8: i16::MAX,
        });
    }
    Ok(scaled as i16)
}

pub fn parse_opus_head(bytes: &[u8]) -> Result<OpusHead, OpusHeadError> {
    parse_opus_head_with_policy(bytes, OpusHeadPolicy::default())
}

pub fn parse_opus_head_with_policy(
    bytes: &[u8],
    policy: OpusHeadPolicy,
) -> Result<OpusHead, OpusHeadError> {
    if bytes.len() < OPUS_HEAD_BASE_LEN {
        return Err(OpusHeadError::HeaderTooShort {
            actual: bytes.len(),
            minimum: OPUS_HEAD_BASE_LEN,
        });
    }
    let mut magic = [0_u8; 8];
    magic.copy_from_slice(&bytes[0..8]);
    if magic != OPUS_HEAD_MAGIC {
        return Err(OpusHeadError::InvalidMagic { actual: magic });
    }
    let version = bytes[8];
    let channel_count = bytes[9];
    let pre_skip = u16::from_le_bytes([bytes[10], bytes[11]]);
    let input_sample_rate = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    let output_gain_q7_8 = i16::from_le_bytes([bytes[16], bytes[17]]);
    let mapping_family = bytes[18];

    let expected_len = if mapping_family == 0 {
        OPUS_HEAD_BASE_LEN
    } else {
        OPUS_HEAD_BASE_LEN + 2 + usize::from(channel_count)
    };

    let mapping_table = if mapping_family == 0 {
        if policy.require_exact_header_length && bytes.len() != OPUS_HEAD_BASE_LEN {
            return Err(OpusHeadError::UnexpectedTrailingBytes {
                expected: OPUS_HEAD_BASE_LEN,
                actual: bytes.len(),
            });
        }
        None
    } else {
        if bytes.len() < expected_len {
            return Err(OpusHeadError::MissingMappingTable {
                mapping_family,
                actual: bytes.len(),
                required: expected_len,
            });
        }
        if policy.require_exact_header_length && bytes.len() != expected_len {
            return Err(OpusHeadError::UnexpectedTrailingBytes {
                expected: expected_len,
                actual: bytes.len(),
            });
        }
        let stream_count = bytes[19];
        let coupled_count = bytes[20];
        let mapping = bytes[21..expected_len].to_vec();
        Some(OpusChannelMappingTable {
            stream_count,
            coupled_count,
            mapping,
        })
    };

    let head = OpusHead {
        version,
        channel_count,
        pre_skip,
        input_sample_rate,
        output_gain_q7_8,
        mapping_family,
        mapping_table,
    };
    validate_opus_head(&head, policy)?;
    Ok(head)
}

pub fn validate_opus_head(
    head: &OpusHead,
    policy: OpusHeadPolicy,
) -> Result<OpusHeadReport, OpusHeadError> {
    let version_class = classify_version(head.version);
    match version_class {
        OpusVersionClass::InvalidZero => return Err(OpusHeadError::InvalidVersionZero),
        OpusVersionClass::UnsupportedMajor { major, minor } => {
            return Err(OpusHeadError::UnsupportedMajorVersion {
                version: head.version,
                major,
                minor,
            });
        }
        OpusVersionClass::CompatibleMinor { .. } => {
            if policy.require_exact_version_one {
                return Err(OpusHeadError::NonCanonicalVersionRejected {
                    version: head.version,
                });
            }
        }
        OpusVersionClass::CanonicalV1 => {}
    }

    if head.channel_count == 0 {
        return Err(OpusHeadError::ZeroChannelCount);
    }

    if let Some(max_allowed) = policy.max_pre_skip_samples
        && head.pre_skip > max_allowed
    {
        return Err(OpusHeadError::PreSkipExceedsLimit {
            pre_skip: head.pre_skip,
            max_allowed,
        });
    }

    if let Some(max_abs_allowed) = policy.max_abs_output_gain_q7_8 {
        if max_abs_allowed < 0 {
            return Err(OpusHeadError::NegativeGainLimit { max_abs_allowed });
        }
        if head.output_gain_q7_8.unsigned_abs() > max_abs_allowed.unsigned_abs() {
            return Err(OpusHeadError::OutputGainExceedsLimit {
                output_gain_q7_8: head.output_gain_q7_8,
                max_abs_allowed,
            });
        }
    }

    let mapping_family_class = classify_channel_mapping_family(head.mapping_family);
    let mut decoded_stream_channels = u16::from(head.channel_count);
    let mut silent_channel_count = 0_usize;
    let mut used_stream_indices = BTreeSet::new();
    let mut stream_to_output_channels: BTreeMap<u8, Vec<u8>> = BTreeMap::new();

    match mapping_family_class {
        OpusChannelMappingFamily::RtpStereoOrMono => {
            if head.channel_count > 2 {
                return Err(OpusHeadError::InvalidFamilyZeroChannelCount {
                    channel_count: head.channel_count,
                });
            }
            if head.mapping_table.is_some() {
                return Err(OpusHeadError::UnexpectedTrailingBytes {
                    expected: OPUS_HEAD_BASE_LEN,
                    actual: OPUS_HEAD_BASE_LEN + 2 + usize::from(head.channel_count),
                });
            }
            for ch in 0..head.channel_count {
                used_stream_indices.insert(ch);
                stream_to_output_channels.entry(ch).or_default().push(ch);
            }
        }
        OpusChannelMappingFamily::VorbisOrder => {
            if head.channel_count > 8 {
                return Err(OpusHeadError::InvalidFamilyOneChannelCount {
                    channel_count: head.channel_count,
                });
            }
            let table = validate_mapping_table(
                head,
                policy,
                &mut decoded_stream_channels,
                &mut silent_channel_count,
                &mut used_stream_indices,
                &mut stream_to_output_channels,
            )?;
            let _ = table;
        }
        OpusChannelMappingFamily::UndefinedDiscrete => {
            let table = validate_mapping_table(
                head,
                policy,
                &mut decoded_stream_channels,
                &mut silent_channel_count,
                &mut used_stream_indices,
                &mut stream_to_output_channels,
            )?;
            let _ = table;
        }
        OpusChannelMappingFamily::ReservedUnknown(mapping_family) => {
            if !policy.allow_reserved_mapping_family {
                return Err(OpusHeadError::ReservedMappingFamilyRejected { mapping_family });
            }
            let table = validate_mapping_table(
                head,
                policy,
                &mut decoded_stream_channels,
                &mut silent_channel_count,
                &mut used_stream_indices,
                &mut stream_to_output_channels,
            )?;
            let _ = table;
        }
    }

    Ok(OpusHeadReport {
        version_class,
        mapping_family_class,
        pre_skip_ms: pre_skip_to_ms(head.pre_skip),
        is_pre_skip_recommended_min: head.pre_skip >= OPUS_RECOMMENDED_PRE_SKIP_SAMPLES,
        output_gain_db: q7_8_to_db(head.output_gain_q7_8),
        output_gain_linear: q7_8_to_linear_gain(head.output_gain_q7_8),
        decoded_stream_channels,
        silent_channel_count,
        used_stream_indices,
        stream_to_output_channels,
    })
}

fn validate_mapping_table<'a>(
    head: &'a OpusHead,
    policy: OpusHeadPolicy,
    decoded_stream_channels: &mut u16,
    silent_channel_count: &mut usize,
    used_stream_indices: &mut BTreeSet<u8>,
    stream_to_output_channels: &mut BTreeMap<u8, Vec<u8>>,
) -> Result<&'a OpusChannelMappingTable, OpusHeadError> {
    let required = OPUS_HEAD_BASE_LEN + 2 + usize::from(head.channel_count);
    let Some(table) = head.mapping_table.as_ref() else {
        return Err(OpusHeadError::MissingMappingTable {
            mapping_family: head.mapping_family,
            actual: OPUS_HEAD_BASE_LEN,
            required,
        });
    };
    if table.stream_count == 0 {
        return Err(OpusHeadError::ZeroStreamCount);
    }
    if table.coupled_count > table.stream_count {
        return Err(OpusHeadError::CoupledExceedsStreams {
            coupled_count: table.coupled_count,
            stream_count: table.stream_count,
        });
    }
    let expected_len = usize::from(head.channel_count);
    if table.mapping.len() != expected_len {
        return Err(OpusHeadError::MappingLengthMismatch {
            expected: expected_len,
            actual: table.mapping.len(),
        });
    }
    let decoded = u16::from(table.stream_count) + u16::from(table.coupled_count);
    *decoded_stream_channels = decoded;
    for (output_channel, &stream_index) in table.mapping.iter().enumerate() {
        if stream_index == OPUS_HEAD_SILENT_INDEX {
            if !policy.allow_silent_channels {
                return Err(OpusHeadError::SilentChannelDisallowed { output_channel });
            }
            *silent_channel_count += 1;
            continue;
        }
        if u16::from(stream_index) >= decoded {
            return Err(OpusHeadError::InvalidChannelMappingIndex {
                output_channel,
                stream_index,
                decoded_channels: decoded,
            });
        }
        used_stream_indices.insert(stream_index);
        stream_to_output_channels
            .entry(stream_index)
            .or_default()
            .push(output_channel as u8);
    }
    Ok(table)
}

pub fn encode_opus_head(head: &OpusHead, policy: OpusHeadPolicy) -> Result<Vec<u8>, OpusHeadError> {
    validate_opus_head(head, policy)?;
    let mut out = Vec::with_capacity(
        OPUS_HEAD_BASE_LEN
            + head
                .mapping_table
                .as_ref()
                .map_or(0, |t| 2 + t.mapping.len()),
    );
    out.extend_from_slice(&OPUS_HEAD_MAGIC);
    out.push(head.version);
    out.push(head.channel_count);
    out.extend_from_slice(&head.pre_skip.to_le_bytes());
    out.extend_from_slice(&head.input_sample_rate.to_le_bytes());
    out.extend_from_slice(&head.output_gain_q7_8.to_le_bytes());
    out.push(head.mapping_family);
    if let Some(table) = head.mapping_table.as_ref() {
        out.push(table.stream_count);
        out.push(table.coupled_count);
        out.extend_from_slice(&table.mapping);
    }
    Ok(out)
}

pub fn validate_header_batch(
    headers: &[&[u8]],
    policy: OpusHeadPolicy,
) -> (Vec<OpusHeadReport>, BTreeMap<usize, OpusHeadError>) {
    let mut reports = Vec::new();
    let mut errors = BTreeMap::new();
    for (idx, raw) in headers.iter().enumerate() {
        match parse_opus_head_with_policy(raw, policy) {
            Ok(head) => match validate_opus_head(&head, policy) {
                Ok(report) => reports.push(report),
                Err(err) => {
                    errors.insert(idx, err);
                }
            },
            Err(err) => {
                errors.insert(idx, err);
            }
        }
    }
    (reports, errors)
}

#[cfg(test)]
mod tests;
