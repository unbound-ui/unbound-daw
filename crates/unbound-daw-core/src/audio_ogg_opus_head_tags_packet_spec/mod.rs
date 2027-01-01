use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const OPUS_HEAD_MAGIC: [u8; 8] = *b"OpusHead";
const OPUS_TAGS_MAGIC: [u8; 8] = *b"OpusTags";
const OPUS_HEAD_MIN_LEN: usize = 19;
const OPUS_TAGS_MIN_LEN: usize = 16;
const OPUS_CANONICAL_VERSION: u8 = 1;
const OPUS_MAX_COMPATIBLE_VERSION: u8 = 15;
const OPUS_DECODE_SAMPLE_RATE_HZ: u32 = 48_000;
const OPUS_SILENT_CHANNEL_INDEX: u8 = 255;
const OPUS_Q7_8_SCALE: f64 = 256.0;
const OPUS_RECOMMENDED_PRE_SKIP_SAMPLES: u16 = 3840;
const R128_TRACK_GAIN_KEY: &str = "R128_TRACK_GAIN";
const R128_ALBUM_GAIN_KEY: &str = "R128_ALBUM_GAIN";
const R128_REFERENCE_LUFS: f64 = -23.0;
const MAX_TAG_COMMENTS: usize = 65_536;

pub fn opus_head_magic() -> [u8; 8] {
    OPUS_HEAD_MAGIC
}

pub fn opus_tags_magic() -> [u8; 8] {
    OPUS_TAGS_MAGIC
}

pub fn opus_decode_sample_rate_hz() -> u32 {
    OPUS_DECODE_SAMPLE_RATE_HZ
}

pub fn opus_recommended_pre_skip_samples() -> u16 {
    OPUS_RECOMMENDED_PRE_SKIP_SAMPLES
}

pub fn r128_reference_lufs() -> f64 {
    R128_REFERENCE_LUFS
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpusPacketError {
    OpusHeadTooShort {
        actual: usize,
        min_required: usize,
    },
    InvalidOpusHeadMagic {
        actual: [u8; 8],
    },
    UnsupportedOpusVersion {
        version: u8,
    },
    ZeroChannelCount,
    UnsupportedMappingFamily {
        family: u8,
    },
    InvalidChannelCountForFamily {
        family: u8,
        channels: u8,
        max_allowed: u8,
    },
    UnexpectedMappingTableForFamilyZero,
    MissingMappingTable {
        family: u8,
    },
    OpusHeadLengthMismatch {
        expected: usize,
        actual: usize,
    },
    ZeroStreamCount,
    CoupledCountExceedsStreamCount {
        coupled: u8,
        streams: u8,
    },
    DecodedChannelCountOverflow {
        streams: u8,
        coupled: u8,
    },
    ChannelMappingLengthMismatch {
        expected: usize,
        actual: usize,
    },
    ChannelMappingIndexOutOfRange {
        output_channel: usize,
        index: u8,
        decoded_channels: u8,
    },
    NonFiniteGainDb,
    GainDbOutOfRange {
        gain_db: String,
    },
    OpusTagsTooShort {
        actual: usize,
        min_required: usize,
    },
    InvalidOpusTagsMagic {
        actual: [u8; 8],
    },
    TruncatedVendorString {
        declared_len: usize,
        remaining: usize,
    },
    InvalidVendorUtf8,
    TruncatedCommentCount {
        remaining: usize,
    },
    ExcessiveCommentCount {
        count: usize,
        max_allowed: usize,
    },
    TruncatedCommentLength {
        index: usize,
        remaining: usize,
    },
    TruncatedCommentPayload {
        index: usize,
        declared_len: usize,
        remaining: usize,
    },
    InvalidCommentUtf8 {
        index: usize,
    },
    MissingCommentSeparator {
        index: usize,
    },
    InvalidCommentFieldName {
        index: usize,
        name: String,
    },
    UnexpectedTrailingBytes {
        trailing_len: usize,
    },
    LengthOverflowU32 {
        field: &'static str,
        len: usize,
    },
    InvalidR128GainValue {
        key: String,
        value: String,
    },
    DuplicateR128GainTag {
        key: String,
        count: usize,
    },
    InvalidSampleRateForPreSkip {
        sample_rate_hz: u32,
    },
}

impl fmt::Display for OpusPacketError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OpusHeadTooShort {
                actual,
                min_required,
            } => write!(
                f,
                "OpusHead 数据包长度不足：实际 {actual} 字节，至少需要 {min_required} 字节"
            ),
            Self::InvalidOpusHeadMagic { actual } => {
                write!(f, "OpusHead 魔数无效：期望 OpusHead，实际字节为 {actual:?}")
            }
            Self::UnsupportedOpusVersion { version } => {
                write!(
                    f,
                    "不支持的 OpusHead 版本号：{version}（主版本号必须为 0 且版本号需在 1..=15 范围内）"
                )
            }
            Self::ZeroChannelCount => {
                write!(f, "OpusHead 输出声道数无效：声道数不能为 0")
            }
            Self::UnsupportedMappingFamily { family } => {
                write!(
                    f,
                    "不支持的声道映射族编号：{family}（仅支持 RFC 7845 映射族 0、1 与 255）"
                )
            }
            Self::InvalidChannelCountForFamily {
                family,
                channels,
                max_allowed,
            } => write!(
                f,
                "声道映射族 {family} 不支持 {channels} 声道（允许范围为 1..={max_allowed}）"
            ),
            Self::UnexpectedMappingTableForFamilyZero => {
                write!(f, "声道映射族 0 不允许携带显式声道映射表")
            }
            Self::MissingMappingTable { family } => {
                write!(f, "声道映射族 {family} 必须携带显式声道映射表")
            }
            Self::OpusHeadLengthMismatch { expected, actual } => write!(
                f,
                "OpusHead 数据包长度不匹配：期望 {expected} 字节，实际 {actual} 字节"
            ),
            Self::ZeroStreamCount => {
                write!(f, "声道映射表流数量无效：流数量不能为 0")
            }
            Self::CoupledCountExceedsStreamCount { coupled, streams } => {
                write!(f, "耦合立体声流数量 {coupled} 大于总流数量 {streams}")
            }
            Self::DecodedChannelCountOverflow { streams, coupled } => write!(
                f,
                "解码声道总数溢出：流数量 {streams} 与耦合流数量 {coupled} 之和超过上限 255"
            ),
            Self::ChannelMappingLengthMismatch { expected, actual } => write!(
                f,
                "声道映射表长度与输出声道数不一致：期望 {expected}，实际 {actual}"
            ),
            Self::ChannelMappingIndexOutOfRange {
                output_channel,
                index,
                decoded_channels,
            } => write!(
                f,
                "输出声道 {output_channel} 的映射索引 {index} 越界：有效范围为 0..{decoded_channels} 或静音标记 255"
            ),
            Self::NonFiniteGainDb => {
                write!(f, "输出增益分贝值必须为有限数值")
            }
            Self::GainDbOutOfRange { gain_db } => {
                write!(f, "输出增益 {gain_db} dB 超出 Q7.8 有符号定点数可表示范围")
            }
            Self::OpusTagsTooShort {
                actual,
                min_required,
            } => write!(
                f,
                "OpusTags 数据包长度不足：实际 {actual} 字节，至少需要 {min_required} 字节"
            ),
            Self::InvalidOpusTagsMagic { actual } => {
                write!(f, "OpusTags 魔数无效：期望 OpusTags，实际字节为 {actual:?}")
            }
            Self::TruncatedVendorString {
                declared_len,
                remaining,
            } => write!(
                f,
                "OpusTags 厂商字符串被截断：声明长度 {declared_len} 字节，剩余仅 {remaining} 字节"
            ),
            Self::InvalidVendorUtf8 => {
                write!(f, "OpusTags 厂商字符串不是合法的 UTF-8 编码")
            }
            Self::TruncatedCommentCount { remaining } => write!(
                f,
                "OpusTags 注释数量字段被截断：需要 4 字节，剩余仅 {remaining} 字节"
            ),
            Self::ExcessiveCommentCount { count, max_allowed } => write!(
                f,
                "OpusTags 注释条目数量 {count} 超过安全上限 {max_allowed}"
            ),
            Self::TruncatedCommentLength { index, remaining } => write!(
                f,
                "OpusTags 第 {index} 条注释长度字段被截断：需要 4 字节，剩余仅 {remaining} 字节"
            ),
            Self::TruncatedCommentPayload {
                index,
                declared_len,
                remaining,
            } => write!(
                f,
                "OpusTags 第 {index} 条注释内容被截断：声明长度 {declared_len} 字节，剩余仅 {remaining} 字节"
            ),
            Self::InvalidCommentUtf8 { index } => {
                write!(f, "OpusTags 第 {index} 条注释不是合法的 UTF-8 编码")
            }
            Self::MissingCommentSeparator { index } => {
                write!(f, "OpusTags 第 {index} 条注释缺少键值分隔符 '='")
            }
            Self::InvalidCommentFieldName { index, name } => write!(
                f,
                "OpusTags 第 {index} 条注释字段名 '{name}' 非法：必须为非空 ASCII 可打印字符且不含 '='"
            ),
            Self::UnexpectedTrailingBytes { trailing_len } => write!(
                f,
                "OpusTags 严格解析检测到 {trailing_len} 字节未预期的尾部填充数据"
            ),
            Self::LengthOverflowU32 { field, len } => {
                write!(f, "{field}长度 {len} 超出 32 位无符号整数上限")
            }
            Self::InvalidR128GainValue { key, value } => write!(
                f,
                "标签 {key} 的值 '{value}' 无效：必须为无空白且不含前导 '+' 的 Q7.8 十进制 16 位有符号整数"
            ),
            Self::DuplicateR128GainTag { key, count } => {
                write!(
                    f,
                    "检测到重复的 {key} 标签：共出现 {count} 次，RFC 7845 仅允许出现一次"
                )
            }
            Self::InvalidSampleRateForPreSkip { sample_rate_hz } => {
                write!(
                    f,
                    "用于换算预跳过采样的采样率无效：{sample_rate_hz} Hz 必须大于 0"
                )
            }
        }
    }
}

impl Error for OpusPacketError {}

pub fn q7_8_to_db(gain_q7_8: i16) -> f64 {
    f64::from(gain_q7_8) / OPUS_Q7_8_SCALE
}

pub fn q7_8_to_linear_gain(gain_q7_8: i16) -> f64 {
    10.0_f64.powf(f64::from(gain_q7_8) / (20.0 * OPUS_Q7_8_SCALE))
}

pub fn combined_q7_8_to_db(total_q7_8: i32) -> f64 {
    f64::from(total_q7_8) / OPUS_Q7_8_SCALE
}

pub fn combined_q7_8_to_linear_gain(total_q7_8: i32) -> f64 {
    10.0_f64.powf(f64::from(total_q7_8) / (20.0 * OPUS_Q7_8_SCALE))
}

pub fn db_to_q7_8(gain_db: f64) -> Result<i16, OpusPacketError> {
    if !gain_db.is_finite() {
        return Err(OpusPacketError::NonFiniteGainDb);
    }
    let scaled = (gain_db * OPUS_Q7_8_SCALE).round();
    if scaled < f64::from(i16::MIN) || scaled > f64::from(i16::MAX) {
        return Err(OpusPacketError::GainDbOutOfRange {
            gain_db: format!("{gain_db:.4}"),
        });
    }
    Ok(scaled as i16)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OpusChannelMappingFamily {
    RtpMonoOrStereo,
    VorbisSurround,
    UndefinedDiscrete,
}

impl OpusChannelMappingFamily {
    pub fn from_byte(value: u8) -> Result<Self, OpusPacketError> {
        match value {
            0 => Ok(Self::RtpMonoOrStereo),
            1 => Ok(Self::VorbisSurround),
            255 => Ok(Self::UndefinedDiscrete),
            other => Err(OpusPacketError::UnsupportedMappingFamily { family: other }),
        }
    }

    pub fn to_byte(self) -> u8 {
        match self {
            Self::RtpMonoOrStereo => 0,
            Self::VorbisSurround => 1,
            Self::UndefinedDiscrete => 255,
        }
    }

    pub fn requires_mapping_table(self) -> bool {
        !matches!(self, Self::RtpMonoOrStereo)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VorbisChannelRole {
    Mono,
    FrontLeft,
    FrontCenter,
    FrontRight,
    RearLeft,
    RearRight,
    SideLeft,
    SideRight,
    RearCenter,
    Lfe,
}

impl VorbisChannelRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::FrontLeft => "左前",
            Self::FrontCenter => "中置",
            Self::FrontRight => "右前",
            Self::RearLeft => "左后",
            Self::RearRight => "右后",
            Self::SideLeft => "左侧环绕",
            Self::SideRight => "右侧环绕",
            Self::RearCenter => "后中置",
            Self::Lfe => "低频效果",
        }
    }
}

pub fn vorbis_channel_layout(channels: u8) -> Result<Vec<VorbisChannelRole>, OpusPacketError> {
    let layout = match channels {
        1 => vec![VorbisChannelRole::Mono],
        2 => vec![VorbisChannelRole::FrontLeft, VorbisChannelRole::FrontRight],
        3 => vec![
            VorbisChannelRole::FrontLeft,
            VorbisChannelRole::FrontCenter,
            VorbisChannelRole::FrontRight,
        ],
        4 => vec![
            VorbisChannelRole::FrontLeft,
            VorbisChannelRole::FrontRight,
            VorbisChannelRole::RearLeft,
            VorbisChannelRole::RearRight,
        ],
        5 => vec![
            VorbisChannelRole::FrontLeft,
            VorbisChannelRole::FrontCenter,
            VorbisChannelRole::FrontRight,
            VorbisChannelRole::RearLeft,
            VorbisChannelRole::RearRight,
        ],
        6 => vec![
            VorbisChannelRole::FrontLeft,
            VorbisChannelRole::FrontCenter,
            VorbisChannelRole::FrontRight,
            VorbisChannelRole::RearLeft,
            VorbisChannelRole::RearRight,
            VorbisChannelRole::Lfe,
        ],
        7 => vec![
            VorbisChannelRole::FrontLeft,
            VorbisChannelRole::FrontCenter,
            VorbisChannelRole::FrontRight,
            VorbisChannelRole::SideLeft,
            VorbisChannelRole::SideRight,
            VorbisChannelRole::RearCenter,
            VorbisChannelRole::Lfe,
        ],
        8 => vec![
            VorbisChannelRole::FrontLeft,
            VorbisChannelRole::FrontCenter,
            VorbisChannelRole::FrontRight,
            VorbisChannelRole::SideLeft,
            VorbisChannelRole::SideRight,
            VorbisChannelRole::RearLeft,
            VorbisChannelRole::RearRight,
            VorbisChannelRole::Lfe,
        ],
        0 => return Err(OpusPacketError::ZeroChannelCount),
        other => {
            return Err(OpusPacketError::InvalidChannelCountForFamily {
                family: 1,
                channels: other,
                max_allowed: 8,
            });
        }
    };
    Ok(layout)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusChannelMappingTable {
    pub stream_count: u8,
    pub coupled_count: u8,
    pub channel_mapping: Vec<u8>,
}

impl OpusChannelMappingTable {
    pub fn new(
        stream_count: u8,
        coupled_count: u8,
        channel_mapping: Vec<u8>,
    ) -> Result<Self, OpusPacketError> {
        let expected_channels = u8::try_from(channel_mapping.len()).map_err(|_| {
            OpusPacketError::InvalidChannelCountForFamily {
                family: 255,
                channels: u8::MAX,
                max_allowed: u8::MAX,
            }
        })?;
        let table = Self {
            stream_count,
            coupled_count,
            channel_mapping,
        };
        table.validate(expected_channels)?;
        Ok(table)
    }

    pub fn standard_vorbis(channels: u8) -> Result<Self, OpusPacketError> {
        let (stream_count, coupled_count, mapping) = match channels {
            1 => (1, 0, vec![0]),
            2 => (1, 1, vec![0, 1]),
            3 => (2, 1, vec![0, 2, 1]),
            4 => (2, 2, vec![0, 1, 2, 3]),
            5 => (3, 2, vec![0, 4, 1, 2, 3]),
            6 => (4, 2, vec![0, 4, 1, 2, 3, 5]),
            7 => (4, 3, vec![0, 6, 1, 2, 3, 4, 5]),
            8 => (5, 3, vec![0, 6, 1, 2, 3, 4, 5, 7]),
            0 => return Err(OpusPacketError::ZeroChannelCount),
            other => {
                return Err(OpusPacketError::InvalidChannelCountForFamily {
                    family: 1,
                    channels: other,
                    max_allowed: 8,
                });
            }
        };
        Ok(Self {
            stream_count,
            coupled_count,
            channel_mapping: mapping,
        })
    }

    pub fn validate(&self, expected_channels: u8) -> Result<(), OpusPacketError> {
        if expected_channels == 0 {
            return Err(OpusPacketError::ZeroChannelCount);
        }
        if self.stream_count == 0 {
            return Err(OpusPacketError::ZeroStreamCount);
        }
        if self.coupled_count > self.stream_count {
            return Err(OpusPacketError::CoupledCountExceedsStreamCount {
                coupled: self.coupled_count,
                streams: self.stream_count,
            });
        }
        let decoded_total = u16::from(self.stream_count) + u16::from(self.coupled_count);
        if decoded_total > u16::from(OPUS_SILENT_CHANNEL_INDEX) {
            return Err(OpusPacketError::DecodedChannelCountOverflow {
                streams: self.stream_count,
                coupled: self.coupled_count,
            });
        }
        let decoded_channels = decoded_total as u8;
        if self.channel_mapping.len() != usize::from(expected_channels) {
            return Err(OpusPacketError::ChannelMappingLengthMismatch {
                expected: usize::from(expected_channels),
                actual: self.channel_mapping.len(),
            });
        }
        for (output_channel, &index) in self.channel_mapping.iter().enumerate() {
            if index != OPUS_SILENT_CHANNEL_INDEX && index >= decoded_channels {
                return Err(OpusPacketError::ChannelMappingIndexOutOfRange {
                    output_channel,
                    index,
                    decoded_channels,
                });
            }
        }
        Ok(())
    }

    pub fn decoded_channel_count(&self) -> u8 {
        self.stream_count.saturating_add(self.coupled_count)
    }

    pub fn silent_channel_count(&self) -> usize {
        self.channel_mapping
            .iter()
            .filter(|&&idx| idx == OPUS_SILENT_CHANNEL_INDEX)
            .count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusHead {
    pub version: u8,
    pub channel_count: u8,
    pub pre_skip: u16,
    pub input_sample_rate_hz: u32,
    pub output_gain_q7_8: i16,
    pub mapping_family: OpusChannelMappingFamily,
    pub mapping_table: Option<OpusChannelMappingTable>,
}

impl OpusHead {
    pub fn new_rtp(
        channel_count: u8,
        pre_skip: u16,
        input_sample_rate_hz: u32,
        output_gain_q7_8: i16,
    ) -> Result<Self, OpusPacketError> {
        let head = Self {
            version: OPUS_CANONICAL_VERSION,
            channel_count,
            pre_skip,
            input_sample_rate_hz,
            output_gain_q7_8,
            mapping_family: OpusChannelMappingFamily::RtpMonoOrStereo,
            mapping_table: None,
        };
        head.validate()?;
        Ok(head)
    }

    pub fn new_vorbis_surround(
        channel_count: u8,
        pre_skip: u16,
        input_sample_rate_hz: u32,
        output_gain_q7_8: i16,
    ) -> Result<Self, OpusPacketError> {
        let table = OpusChannelMappingTable::standard_vorbis(channel_count)?;
        let head = Self {
            version: OPUS_CANONICAL_VERSION,
            channel_count,
            pre_skip,
            input_sample_rate_hz,
            output_gain_q7_8,
            mapping_family: OpusChannelMappingFamily::VorbisSurround,
            mapping_table: Some(table),
        };
        head.validate()?;
        Ok(head)
    }

    pub fn new_discrete(
        channel_count: u8,
        pre_skip: u16,
        input_sample_rate_hz: u32,
        output_gain_q7_8: i16,
        mapping_table: OpusChannelMappingTable,
    ) -> Result<Self, OpusPacketError> {
        let head = Self {
            version: OPUS_CANONICAL_VERSION,
            channel_count,
            pre_skip,
            input_sample_rate_hz,
            output_gain_q7_8,
            mapping_family: OpusChannelMappingFamily::UndefinedDiscrete,
            mapping_table: Some(mapping_table),
        };
        head.validate()?;
        Ok(head)
    }

    pub fn validate(&self) -> Result<(), OpusPacketError> {
        if self.version == 0 || self.version > OPUS_MAX_COMPATIBLE_VERSION {
            return Err(OpusPacketError::UnsupportedOpusVersion {
                version: self.version,
            });
        }
        if self.channel_count == 0 {
            return Err(OpusPacketError::ZeroChannelCount);
        }
        match self.mapping_family {
            OpusChannelMappingFamily::RtpMonoOrStereo => {
                if self.channel_count > 2 {
                    return Err(OpusPacketError::InvalidChannelCountForFamily {
                        family: 0,
                        channels: self.channel_count,
                        max_allowed: 2,
                    });
                }
                if self.mapping_table.is_some() {
                    return Err(OpusPacketError::UnexpectedMappingTableForFamilyZero);
                }
            }
            OpusChannelMappingFamily::VorbisSurround => {
                if self.channel_count > 8 {
                    return Err(OpusPacketError::InvalidChannelCountForFamily {
                        family: 1,
                        channels: self.channel_count,
                        max_allowed: 8,
                    });
                }
                let Some(table) = self.mapping_table.as_ref() else {
                    return Err(OpusPacketError::MissingMappingTable { family: 1 });
                };
                table.validate(self.channel_count)?;
            }
            OpusChannelMappingFamily::UndefinedDiscrete => {
                let Some(table) = self.mapping_table.as_ref() else {
                    return Err(OpusPacketError::MissingMappingTable { family: 255 });
                };
                table.validate(self.channel_count)?;
            }
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, OpusPacketError> {
        self.validate()?;
        let mut out = Vec::with_capacity(self.packet_byte_len());
        out.extend_from_slice(&OPUS_HEAD_MAGIC);
        out.push(self.version);
        out.push(self.channel_count);
        out.extend_from_slice(&self.pre_skip.to_le_bytes());
        out.extend_from_slice(&self.input_sample_rate_hz.to_le_bytes());
        out.extend_from_slice(&self.output_gain_q7_8.to_le_bytes());
        out.push(self.mapping_family.to_byte());
        if let Some(table) = self.mapping_table.as_ref() {
            out.push(table.stream_count);
            out.push(table.coupled_count);
            out.extend_from_slice(&table.channel_mapping);
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, OpusPacketError> {
        if bytes.len() < OPUS_HEAD_MIN_LEN {
            return Err(OpusPacketError::OpusHeadTooShort {
                actual: bytes.len(),
                min_required: OPUS_HEAD_MIN_LEN,
            });
        }
        let magic = [
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ];
        if magic != OPUS_HEAD_MAGIC {
            return Err(OpusPacketError::InvalidOpusHeadMagic { actual: magic });
        }
        let version = bytes[8];
        if version == 0 || version > OPUS_MAX_COMPATIBLE_VERSION {
            return Err(OpusPacketError::UnsupportedOpusVersion { version });
        }
        let channel_count = bytes[9];
        if channel_count == 0 {
            return Err(OpusPacketError::ZeroChannelCount);
        }
        let pre_skip = u16::from_le_bytes([bytes[10], bytes[11]]);
        let input_sample_rate_hz = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        let output_gain_q7_8 = i16::from_le_bytes([bytes[16], bytes[17]]);
        let mapping_family = OpusChannelMappingFamily::from_byte(bytes[18])?;

        let mapping_table = if mapping_family.requires_mapping_table() {
            let expected_len = OPUS_HEAD_MIN_LEN + 2 + usize::from(channel_count);
            if bytes.len() != expected_len {
                return Err(OpusPacketError::OpusHeadLengthMismatch {
                    expected: expected_len,
                    actual: bytes.len(),
                });
            }
            let stream_count = bytes[19];
            let coupled_count = bytes[20];
            let channel_mapping = bytes[21..expected_len].to_vec();
            Some(OpusChannelMappingTable {
                stream_count,
                coupled_count,
                channel_mapping,
            })
        } else {
            if bytes.len() != OPUS_HEAD_MIN_LEN {
                return Err(OpusPacketError::OpusHeadLengthMismatch {
                    expected: OPUS_HEAD_MIN_LEN,
                    actual: bytes.len(),
                });
            }
            None
        };

        let head = Self {
            version,
            channel_count,
            pre_skip,
            input_sample_rate_hz,
            output_gain_q7_8,
            mapping_family,
            mapping_table,
        };
        head.validate()?;
        Ok(head)
    }

    pub fn major_version(&self) -> u8 {
        self.version >> 4
    }

    pub fn minor_version(&self) -> u8 {
        self.version & 0x0F
    }

    pub fn is_canonical_v1(&self) -> bool {
        self.version == OPUS_CANONICAL_VERSION
    }

    pub fn output_gain_db(&self) -> f64 {
        q7_8_to_db(self.output_gain_q7_8)
    }

    pub fn output_gain_linear(&self) -> f64 {
        q7_8_to_linear_gain(self.output_gain_q7_8)
    }

    pub fn pre_skip_duration_ms(&self) -> f64 {
        f64::from(self.pre_skip) * 1000.0 / f64::from(OPUS_DECODE_SAMPLE_RATE_HZ)
    }

    pub fn pre_skip_scaled_samples(&self, sample_rate_hz: u32) -> Result<u64, OpusPacketError> {
        if sample_rate_hz == 0 {
            return Err(OpusPacketError::InvalidSampleRateForPreSkip { sample_rate_hz });
        }
        let numerator = u64::from(self.pre_skip) * u64::from(sample_rate_hz);
        let half = u64::from(OPUS_DECODE_SAMPLE_RATE_HZ) / 2;
        Ok((numerator + half) / u64::from(OPUS_DECODE_SAMPLE_RATE_HZ))
    }

    pub fn stream_count(&self) -> u8 {
        match self.mapping_table.as_ref() {
            Some(table) => table.stream_count,
            None => 1,
        }
    }

    pub fn coupled_count(&self) -> u8 {
        match self.mapping_table.as_ref() {
            Some(table) => table.coupled_count,
            None => {
                if self.channel_count == 2 {
                    1
                } else {
                    0
                }
            }
        }
    }

    pub fn decoded_channel_count(&self) -> u8 {
        match self.mapping_table.as_ref() {
            Some(table) => table.decoded_channel_count(),
            None => self.channel_count,
        }
    }

    pub fn effective_channel_mapping(&self) -> Vec<u8> {
        match self.mapping_table.as_ref() {
            Some(table) => table.channel_mapping.clone(),
            None => {
                if self.channel_count == 2 {
                    vec![0, 1]
                } else {
                    vec![0]
                }
            }
        }
    }

    pub fn packet_byte_len(&self) -> usize {
        if self.mapping_family.requires_mapping_table() {
            OPUS_HEAD_MIN_LEN + 2 + usize::from(self.channel_count)
        } else {
            OPUS_HEAD_MIN_LEN
        }
    }
}

pub fn is_valid_comment_field_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| (0x20..=0x7D).contains(&byte) && byte != b'=')
}

pub fn parse_r128_gain_q7_8(key: &str, raw: &str) -> Result<i16, OpusPacketError> {
    if raw.is_empty() {
        return Err(OpusPacketError::InvalidR128GainValue {
            key: key.to_string(),
            value: raw.to_string(),
        });
    }
    let digits = raw.strip_prefix('-').unwrap_or(raw);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(OpusPacketError::InvalidR128GainValue {
            key: key.to_string(),
            value: raw.to_string(),
        });
    }
    raw.parse::<i16>()
        .map_err(|_| OpusPacketError::InvalidR128GainValue {
            key: key.to_string(),
            value: raw.to_string(),
        })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusTagEntry {
    pub key: String,
    pub value: String,
}

impl OpusTagEntry {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Result<Self, OpusPacketError> {
        let key = key.into();
        if !is_valid_comment_field_name(&key) {
            return Err(OpusPacketError::InvalidCommentFieldName {
                index: 0,
                name: key,
            });
        }
        Ok(Self {
            key,
            value: value.into(),
        })
    }

    pub fn normalized_key(&self) -> String {
        self.key.to_ascii_uppercase()
    }

    pub fn to_comment_string(&self) -> String {
        format!("{}={}", self.key, self.value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackGainMode {
    HeaderOnly,
    TrackGain,
    AlbumGain,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusR128GainSummary {
    pub track_gain_q7_8: Option<i16>,
    pub album_gain_q7_8: Option<i16>,
}

impl OpusR128GainSummary {
    pub fn track_gain_db(&self) -> Option<f64> {
        self.track_gain_q7_8.map(q7_8_to_db)
    }

    pub fn album_gain_db(&self) -> Option<f64> {
        self.album_gain_q7_8.map(q7_8_to_db)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectivePlaybackGain {
    pub mode: PlaybackGainMode,
    pub header_gain_q7_8: i16,
    pub tag_gain_q7_8: i16,
    pub total_gain_q7_8: i32,
    pub total_gain_db: f64,
    pub linear_scale: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusTags {
    pub vendor: String,
    pub entries: Vec<OpusTagEntry>,
    pub trailing_padding: Vec<u8>,
}

impl OpusTags {
    pub fn new(vendor: impl Into<String>) -> Self {
        Self {
            vendor: vendor.into(),
            entries: Vec::new(),
            trailing_padding: Vec::new(),
        }
    }

    pub fn push_tag(
        &mut self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<(), OpusPacketError> {
        let entry = OpusTagEntry::new(key, value)?;
        self.entries.push(entry);
        Ok(())
    }

    pub fn set_r128_track_gain(&mut self, gain_q7_8: i16) {
        self.entries
            .retain(|entry| !entry.key.eq_ignore_ascii_case(R128_TRACK_GAIN_KEY));
        self.entries.push(OpusTagEntry {
            key: R128_TRACK_GAIN_KEY.to_string(),
            value: gain_q7_8.to_string(),
        });
    }

    pub fn set_r128_album_gain(&mut self, gain_q7_8: i16) {
        self.entries
            .retain(|entry| !entry.key.eq_ignore_ascii_case(R128_ALBUM_GAIN_KEY));
        self.entries.push(OpusTagEntry {
            key: R128_ALBUM_GAIN_KEY.to_string(),
            value: gain_q7_8.to_string(),
        });
    }

    pub fn set_r128_track_gain_db(&mut self, gain_db: f64) -> Result<i16, OpusPacketError> {
        let q7_8 = db_to_q7_8(gain_db)?;
        self.set_r128_track_gain(q7_8);
        Ok(q7_8)
    }

    pub fn set_r128_album_gain_db(&mut self, gain_db: f64) -> Result<i16, OpusPacketError> {
        let q7_8 = db_to_q7_8(gain_db)?;
        self.set_r128_album_gain(q7_8);
        Ok(q7_8)
    }

    pub fn validate(&self) -> Result<(), OpusPacketError> {
        let _ =
            u32::try_from(self.vendor.len()).map_err(|_| OpusPacketError::LengthOverflowU32 {
                field: "厂商字符串",
                len: self.vendor.len(),
            })?;
        if self.entries.len() > MAX_TAG_COMMENTS {
            return Err(OpusPacketError::ExcessiveCommentCount {
                count: self.entries.len(),
                max_allowed: MAX_TAG_COMMENTS,
            });
        }
        let _ =
            u32::try_from(self.entries.len()).map_err(|_| OpusPacketError::LengthOverflowU32 {
                field: "注释条目数量",
                len: self.entries.len(),
            })?;
        for (index, entry) in self.entries.iter().enumerate() {
            if !is_valid_comment_field_name(&entry.key) {
                return Err(OpusPacketError::InvalidCommentFieldName {
                    index,
                    name: entry.key.clone(),
                });
            }
            let comment_len = entry.key.len() + 1 + entry.value.len();
            let _ = u32::try_from(comment_len).map_err(|_| OpusPacketError::LengthOverflowU32 {
                field: "注释条目内容",
                len: comment_len,
            })?;
        }
        Ok(())
    }

    pub fn validate_r128_gains(&self) -> Result<OpusR128GainSummary, OpusPacketError> {
        let mut track_gain = None;
        let mut track_count = 0usize;
        let mut album_gain = None;
        let mut album_count = 0usize;

        for entry in &self.entries {
            if entry.key.eq_ignore_ascii_case(R128_TRACK_GAIN_KEY) {
                track_count += 1;
                if track_count > 1 {
                    continue;
                }
                track_gain = Some(parse_r128_gain_q7_8(R128_TRACK_GAIN_KEY, &entry.value)?);
            } else if entry.key.eq_ignore_ascii_case(R128_ALBUM_GAIN_KEY) {
                album_count += 1;
                if album_count > 1 {
                    continue;
                }
                album_gain = Some(parse_r128_gain_q7_8(R128_ALBUM_GAIN_KEY, &entry.value)?);
            }
        }

        if track_count > 1 {
            return Err(OpusPacketError::DuplicateR128GainTag {
                key: R128_TRACK_GAIN_KEY.to_string(),
                count: track_count,
            });
        }
        if album_count > 1 {
            return Err(OpusPacketError::DuplicateR128GainTag {
                key: R128_ALBUM_GAIN_KEY.to_string(),
                count: album_count,
            });
        }

        Ok(OpusR128GainSummary {
            track_gain_q7_8: track_gain,
            album_gain_q7_8: album_gain,
        })
    }

    pub fn grouped_entries(&self) -> BTreeMap<String, Vec<String>> {
        let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for entry in &self.entries {
            map.entry(entry.normalized_key())
                .or_default()
                .push(entry.value.clone());
        }
        map
    }

    pub fn values_for_key(&self, key: &str) -> Vec<&str> {
        self.entries
            .iter()
            .filter(|entry| entry.key.eq_ignore_ascii_case(key))
            .map(|entry| entry.value.as_str())
            .collect()
    }

    pub fn encode(&self) -> Result<Vec<u8>, OpusPacketError> {
        self.validate()?;
        let vendor_len =
            u32::try_from(self.vendor.len()).map_err(|_| OpusPacketError::LengthOverflowU32 {
                field: "厂商字符串",
                len: self.vendor.len(),
            })?;
        let comment_count =
            u32::try_from(self.entries.len()).map_err(|_| OpusPacketError::LengthOverflowU32 {
                field: "注释条目数量",
                len: self.entries.len(),
            })?;

        let mut total_len = OPUS_TAGS_MIN_LEN + self.vendor.len() + self.trailing_padding.len();
        for entry in &self.entries {
            total_len = total_len.saturating_add(4 + entry.key.len() + 1 + entry.value.len());
        }

        let mut out = Vec::with_capacity(total_len);
        out.extend_from_slice(&OPUS_TAGS_MAGIC);
        out.extend_from_slice(&vendor_len.to_le_bytes());
        out.extend_from_slice(self.vendor.as_bytes());
        out.extend_from_slice(&comment_count.to_le_bytes());

        for entry in &self.entries {
            let comment = entry.to_comment_string();
            let comment_len =
                u32::try_from(comment.len()).map_err(|_| OpusPacketError::LengthOverflowU32 {
                    field: "注释条目内容",
                    len: comment.len(),
                })?;
            out.extend_from_slice(&comment_len.to_le_bytes());
            out.extend_from_slice(comment.as_bytes());
        }

        out.extend_from_slice(&self.trailing_padding);
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, OpusPacketError> {
        if bytes.len() < OPUS_TAGS_MIN_LEN {
            return Err(OpusPacketError::OpusTagsTooShort {
                actual: bytes.len(),
                min_required: OPUS_TAGS_MIN_LEN,
            });
        }
        let magic = [
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ];
        if magic != OPUS_TAGS_MAGIC {
            return Err(OpusPacketError::InvalidOpusTagsMagic { actual: magic });
        }

        let vendor_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        let mut cursor = 12usize;
        let remaining_after_vendor_len = bytes.len() - cursor;
        if vendor_len > remaining_after_vendor_len {
            return Err(OpusPacketError::TruncatedVendorString {
                declared_len: vendor_len,
                remaining: remaining_after_vendor_len,
            });
        }
        let vendor = std::str::from_utf8(&bytes[cursor..cursor + vendor_len])
            .map_err(|_| OpusPacketError::InvalidVendorUtf8)?
            .to_string();
        cursor += vendor_len;

        let remaining_for_count = bytes.len() - cursor;
        if remaining_for_count < 4 {
            return Err(OpusPacketError::TruncatedCommentCount {
                remaining: remaining_for_count,
            });
        }
        let comment_count = u32::from_le_bytes([
            bytes[cursor],
            bytes[cursor + 1],
            bytes[cursor + 2],
            bytes[cursor + 3],
        ]) as usize;
        cursor += 4;

        if comment_count > MAX_TAG_COMMENTS {
            return Err(OpusPacketError::ExcessiveCommentCount {
                count: comment_count,
                max_allowed: MAX_TAG_COMMENTS,
            });
        }

        let mut entries = Vec::with_capacity(comment_count.min(256));
        for index in 0..comment_count {
            let remaining_for_len = bytes.len() - cursor;
            if remaining_for_len < 4 {
                return Err(OpusPacketError::TruncatedCommentLength {
                    index,
                    remaining: remaining_for_len,
                });
            }
            let comment_len = u32::from_le_bytes([
                bytes[cursor],
                bytes[cursor + 1],
                bytes[cursor + 2],
                bytes[cursor + 3],
            ]) as usize;
            cursor += 4;

            let remaining_for_payload = bytes.len() - cursor;
            if comment_len > remaining_for_payload {
                return Err(OpusPacketError::TruncatedCommentPayload {
                    index,
                    declared_len: comment_len,
                    remaining: remaining_for_payload,
                });
            }
            let comment = std::str::from_utf8(&bytes[cursor..cursor + comment_len])
                .map_err(|_| OpusPacketError::InvalidCommentUtf8 { index })?;
            cursor += comment_len;

            let Some((key, value)) = comment.split_once('=') else {
                return Err(OpusPacketError::MissingCommentSeparator { index });
            };
            if !is_valid_comment_field_name(key) {
                return Err(OpusPacketError::InvalidCommentFieldName {
                    index,
                    name: key.to_string(),
                });
            }
            entries.push(OpusTagEntry {
                key: key.to_string(),
                value: value.to_string(),
            });
        }

        let trailing_padding = bytes[cursor..].to_vec();
        Ok(Self {
            vendor,
            entries,
            trailing_padding,
        })
    }

    pub fn decode_strict(bytes: &[u8]) -> Result<Self, OpusPacketError> {
        let tags = Self::decode(bytes)?;
        if !tags.trailing_padding.is_empty() {
            return Err(OpusPacketError::UnexpectedTrailingBytes {
                trailing_len: tags.trailing_padding.len(),
            });
        }
        Ok(tags)
    }
}

pub fn compute_effective_playback_gain(
    head: &OpusHead,
    tags: &OpusTags,
    mode: PlaybackGainMode,
) -> Result<EffectivePlaybackGain, OpusPacketError> {
    head.validate()?;
    tags.validate()?;
    let summary = tags.validate_r128_gains()?;
    let tag_gain_q7_8 = match mode {
        PlaybackGainMode::HeaderOnly => 0,
        PlaybackGainMode::TrackGain => summary.track_gain_q7_8.unwrap_or(0),
        PlaybackGainMode::AlbumGain => summary.album_gain_q7_8.unwrap_or(0),
    };
    let total_gain_q7_8 = i32::from(head.output_gain_q7_8) + i32::from(tag_gain_q7_8);
    Ok(EffectivePlaybackGain {
        mode,
        header_gain_q7_8: head.output_gain_q7_8,
        tag_gain_q7_8,
        total_gain_q7_8,
        total_gain_db: combined_q7_8_to_db(total_gain_q7_8),
        linear_scale: combined_q7_8_to_linear_gain(total_gain_q7_8),
    })
}

#[cfg(test)]
mod tests;
