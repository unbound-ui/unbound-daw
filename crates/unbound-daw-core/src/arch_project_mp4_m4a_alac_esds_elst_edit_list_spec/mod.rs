use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FULL_BOX_HEADER_SIZE: usize = 12;
const ALAC_COOKIE_SIZE: usize = 24;
const ESDS_TAG_ES: u8 = 0x03;
const ESDS_TAG_DECODER_CONFIG: u8 = 0x04;
const ESDS_TAG_DECODER_SPECIFIC: u8 = 0x05;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mp4EditListError {
    BufferTooShort {
        box_name: &'static str,
        expected: usize,
        actual: usize,
    },
    InvalidBoxType {
        expected: &'static str,
        actual: [u8; 4],
    },
    InvalidBoxSize {
        box_name: &'static str,
        size: u64,
        available: usize,
    },
    UnsupportedBoxVersion {
        box_name: &'static str,
        version: u8,
    },
    InvalidEntryCount {
        box_name: &'static str,
        expected_bytes: usize,
        actual_bytes: usize,
    },
    InvalidTimescale {
        timescale: u32,
    },
    InvalidMediaRate {
        media_rate_integer: i16,
        media_rate_fraction: i16,
    },
    ZeroSampleDelta {
        entry_index: usize,
    },
    InvalidEditMediaTime {
        entry_index: usize,
        media_time: i64,
    },
    SampleIndexOutOfRange {
        sample_index: u64,
        total_samples: u64,
    },
    NegativePresentationTime {
        sample_index: u64,
        dts: i64,
        cto: i64,
    },
    DuplicateTrackId {
        track_id: u32,
    },
    EmptyEditList,
    ArithmeticOverflow {
        context: &'static str,
    },
    InvalidDescriptorLength {
        tag: u8,
        length: usize,
        remaining: usize,
    },
    MissingEsdsDecoderConfig,
    InvalidAlacCookieLength {
        expected: usize,
        actual: usize,
    },
    UnsupportedAudioObjectType {
        object_type: u8,
    },
}

impl fmt::Display for Mp4EditListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort {
                box_name,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "容器 {box_name} 缓冲区长度不足：期望至少 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidBoxType { expected, actual } => {
                write!(
                    f,
                    "容器类型不匹配：期望 {expected}，实际 [{:02X}, {:02X}, {:02X}, {:02X}]",
                    actual[0], actual[1], actual[2], actual[3]
                )
            }
            Self::InvalidBoxSize {
                box_name,
                size,
                available,
            } => {
                write!(
                    f,
                    "容器 {box_name} 声明大小 {size} 字节无效（可用 {available} 字节）"
                )
            }
            Self::UnsupportedBoxVersion { box_name, version } => {
                write!(f, "不支持的容器 {box_name} 版本号：{version}")
            }
            Self::InvalidEntryCount {
                box_name,
                expected_bytes,
                actual_bytes,
            } => {
                write!(
                    f,
                    "容器 {box_name} 条目数据长度不匹配：期望至少 {expected_bytes} 字节，实际 {actual_bytes} 字节"
                )
            }
            Self::InvalidTimescale { timescale } => {
                write!(f, "无效的时间刻度值：{timescale}（必须大于 0）")
            }
            Self::InvalidMediaRate {
                media_rate_integer,
                media_rate_fraction,
            } => {
                write!(
                    f,
                    "无效的媒体播放速率：整数部分 {media_rate_integer}，小数部分 {media_rate_fraction}"
                )
            }
            Self::ZeroSampleDelta { entry_index } => {
                write!(f, "采样表第 {entry_index} 项的时间增量为 0")
            }
            Self::InvalidEditMediaTime {
                entry_index,
                media_time,
            } => {
                write!(
                    f,
                    "编辑列表第 {entry_index} 项的媒体时间 {media_time} 无效（仅允许 -1 或非负值）"
                )
            }
            Self::SampleIndexOutOfRange {
                sample_index,
                total_samples,
            } => {
                write!(
                    f,
                    "采样索引 {sample_index} 超出范围（总采样数 {total_samples}）"
                )
            }
            Self::NegativePresentationTime {
                sample_index,
                dts,
                cto,
            } => {
                write!(
                    f,
                    "采样 {sample_index} 的显示时间戳为负值：DTS={dts}，CTO={cto}"
                )
            }
            Self::DuplicateTrackId { track_id } => {
                write!(f, "重复的轨道编号：{track_id}")
            }
            Self::EmptyEditList => write!(f, "编辑列表为空，无法生成延迟补偿计划"),
            Self::ArithmeticOverflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
            Self::InvalidDescriptorLength {
                tag,
                length,
                remaining,
            } => {
                write!(
                    f,
                    "描述符 0x{tag:02X} 长度 {length} 字节超出剩余缓冲区 {remaining} 字节"
                )
            }
            Self::MissingEsdsDecoderConfig => {
                write!(f, "esds 容器中缺少解码器配置描述符或音频特定配置")
            }
            Self::InvalidAlacCookieLength { expected, actual } => {
                write!(
                    f,
                    "ALAC 配置块长度无效：期望 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::UnsupportedAudioObjectType { object_type } => {
                write!(f, "不支持的音频对象类型：{object_type}")
            }
        }
    }
}

impl std::error::Error for Mp4EditListError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioCodecKind {
    Alac,
    AacLc,
    AacHe,
    AacHeV2,
}

impl AudioCodecKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Alac => "ALAC",
            Self::AacLc => "AAC-LC",
            Self::AacHe => "HE-AAC",
            Self::AacHeV2 => "HE-AACv2",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlacMagicCookie {
    pub frame_length: u32,
    pub compatible_version: u8,
    pub bit_depth: u8,
    pub pb: u8,
    pub mb: u8,
    pub kb: u8,
    pub num_channels: u8,
    pub max_run: u16,
    pub max_frame_bytes: u32,
    pub avg_bit_rate: u32,
    pub sample_rate: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EsdsAudioConfig {
    pub object_type_indication: u8,
    pub stream_type: u8,
    pub audio_object_type: u8,
    pub sampling_frequency_hz: u32,
    pub channel_configuration: u8,
    pub codec_kind: AudioCodecKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElstEntry {
    pub segment_duration: u64,
    pub media_time: i64,
    pub media_rate_integer: i16,
    pub media_rate_fraction: i16,
}

impl ElstEntry {
    pub fn is_empty_edit(self) -> bool {
        self.media_time == -1
    }

    pub fn is_normal_rate(self) -> bool {
        self.media_rate_integer == 1 && self.media_rate_fraction == 0
    }

    pub fn is_dwell(self) -> bool {
        self.media_rate_integer == 0 && self.media_rate_fraction == 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElstBox {
    pub version: u8,
    pub flags: u32,
    pub entries: Vec<ElstEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SttsEntry {
    pub sample_count: u32,
    pub sample_delta: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SttsBox {
    pub version: u8,
    pub flags: u32,
    pub entries: Vec<SttsEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CttsEntry {
    pub sample_count: u32,
    pub sample_offset: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CttsBox {
    pub version: u8,
    pub flags: u32,
    pub entries: Vec<CttsEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditTimelineSegment {
    pub movie_start_ticks: u64,
    pub movie_duration_ticks: u64,
    pub media_start_time: i64,
    pub is_empty: bool,
    pub media_rate_integer: i16,
    pub media_rate_fraction: i16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElstCompensationPlan {
    pub movie_timescale: u32,
    pub media_timescale: u32,
    pub leading_empty_ticks: u64,
    pub encoder_delay_samples: u64,
    pub effective_duration_ticks: u64,
    pub segments: Vec<EditTimelineSegment>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrackTimingLedger {
    plans: BTreeMap<u32, ElstCompensationPlan>,
    media_timescales: BTreeSet<u32>,
}

impl TrackTimingLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(
        &mut self,
        track_id: u32,
        plan: ElstCompensationPlan,
    ) -> Result<(), Mp4EditListError> {
        if self.plans.contains_key(&track_id) {
            return Err(Mp4EditListError::DuplicateTrackId { track_id });
        }
        self.media_timescales.insert(plan.media_timescale);
        self.plans.insert(track_id, plan);
        Ok(())
    }

    pub fn get(&self, track_id: u32) -> Option<&ElstCompensationPlan> {
        self.plans.get(&track_id)
    }

    pub fn len(&self) -> usize {
        self.plans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plans.is_empty()
    }

    pub fn distinct_media_timescales(&self) -> &BTreeSet<u32> {
        &self.media_timescales
    }

    pub fn max_encoder_delay_samples(&self) -> u64 {
        let mut max_delay = 0_u64;
        for plan in self.plans.values() {
            if plan.encoder_delay_samples > max_delay {
                max_delay = plan.encoder_delay_samples;
            }
        }
        max_delay
    }
}

fn read_u16_be(
    bytes: &[u8],
    offset: usize,
    box_name: &'static str,
) -> Result<u16, Mp4EditListError> {
    let end = offset
        .checked_add(2)
        .ok_or(Mp4EditListError::ArithmeticOverflow {
            context: "读取 u16 大端偏移",
        })?;
    let slice = bytes
        .get(offset..end)
        .ok_or(Mp4EditListError::BufferTooShort {
            box_name,
            expected: end,
            actual: bytes.len(),
        })?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_i16_be(
    bytes: &[u8],
    offset: usize,
    box_name: &'static str,
) -> Result<i16, Mp4EditListError> {
    let raw = read_u16_be(bytes, offset, box_name)?;
    Ok(i16::from_be_bytes(raw.to_be_bytes()))
}

fn read_u32_be(
    bytes: &[u8],
    offset: usize,
    box_name: &'static str,
) -> Result<u32, Mp4EditListError> {
    let end = offset
        .checked_add(4)
        .ok_or(Mp4EditListError::ArithmeticOverflow {
            context: "读取 u32 大端偏移",
        })?;
    let slice = bytes
        .get(offset..end)
        .ok_or(Mp4EditListError::BufferTooShort {
            box_name,
            expected: end,
            actual: bytes.len(),
        })?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i32_be(
    bytes: &[u8],
    offset: usize,
    box_name: &'static str,
) -> Result<i32, Mp4EditListError> {
    let raw = read_u32_be(bytes, offset, box_name)?;
    Ok(i32::from_be_bytes(raw.to_be_bytes()))
}

fn read_u64_be(
    bytes: &[u8],
    offset: usize,
    box_name: &'static str,
) -> Result<u64, Mp4EditListError> {
    let end = offset
        .checked_add(8)
        .ok_or(Mp4EditListError::ArithmeticOverflow {
            context: "读取 u64 大端偏移",
        })?;
    let slice = bytes
        .get(offset..end)
        .ok_or(Mp4EditListError::BufferTooShort {
            box_name,
            expected: end,
            actual: bytes.len(),
        })?;
    Ok(u64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_i64_be(
    bytes: &[u8],
    offset: usize,
    box_name: &'static str,
) -> Result<i64, Mp4EditListError> {
    let raw = read_u64_be(bytes, offset, box_name)?;
    Ok(i64::from_be_bytes(raw.to_be_bytes()))
}

fn parse_full_box_header(
    bytes: &[u8],
    expected_tag: [u8; 4],
    box_name: &'static str,
) -> Result<(u8, u32, usize), Mp4EditListError> {
    if bytes.len() < FULL_BOX_HEADER_SIZE {
        return Err(Mp4EditListError::BufferTooShort {
            box_name,
            expected: FULL_BOX_HEADER_SIZE,
            actual: bytes.len(),
        });
    }
    let size = u64::from(read_u32_be(bytes, 0, box_name)?);
    let actual_tag = [bytes[4], bytes[5], bytes[6], bytes[7]];
    if actual_tag != expected_tag {
        return Err(Mp4EditListError::InvalidBoxType {
            expected: box_name,
            actual: actual_tag,
        });
    }
    let box_end = if size == 0 {
        bytes.len()
    } else {
        let size_usize = usize::try_from(size).map_err(|_| Mp4EditListError::InvalidBoxSize {
            box_name,
            size,
            available: bytes.len(),
        })?;
        if size_usize < FULL_BOX_HEADER_SIZE || size_usize > bytes.len() {
            return Err(Mp4EditListError::InvalidBoxSize {
                box_name,
                size,
                available: bytes.len(),
            });
        }
        size_usize
    };
    let version = bytes[8];
    let flags = u32::from_be_bytes([0, bytes[9], bytes[10], bytes[11]]);
    Ok((version, flags, box_end))
}

fn read_descriptor_length(
    bytes: &[u8],
    offset: usize,
    tag: u8,
) -> Result<(usize, usize), Mp4EditListError> {
    let mut pos = offset;
    let mut length = 0_usize;
    let mut count = 0_usize;
    while count < 4 {
        let byte = *bytes.get(pos).ok_or(Mp4EditListError::BufferTooShort {
            box_name: "esds",
            expected: pos.saturating_add(1),
            actual: bytes.len(),
        })?;
        pos += 1;
        length = (length << 7) | usize::from(byte & 0x7F);
        count += 1;
        if (byte & 0x80) == 0 {
            let remaining = bytes.len().saturating_sub(pos);
            if length > remaining {
                return Err(Mp4EditListError::InvalidDescriptorLength {
                    tag,
                    length,
                    remaining,
                });
            }
            return Ok((length, pos));
        }
    }
    Err(Mp4EditListError::InvalidDescriptorLength {
        tag,
        length,
        remaining: bytes.len().saturating_sub(pos),
    })
}

fn sampling_frequency_from_index(index: u8) -> Option<u32> {
    match index {
        0 => Some(96_000),
        1 => Some(88_200),
        2 => Some(64_000),
        3 => Some(48_000),
        4 => Some(44_100),
        5 => Some(32_000),
        6 => Some(24_000),
        7 => Some(22_050),
        8 => Some(16_000),
        9 => Some(12_000),
        10 => Some(11_025),
        11 => Some(8_000),
        12 => Some(7_350),
        _ => None,
    }
}

pub fn parse_alac_cookie(bytes: &[u8]) -> Result<AlacMagicCookie, Mp4EditListError> {
    if bytes.len() != ALAC_COOKIE_SIZE {
        return Err(Mp4EditListError::InvalidAlacCookieLength {
            expected: ALAC_COOKIE_SIZE,
            actual: bytes.len(),
        });
    }
    let frame_length = read_u32_be(bytes, 0, "alac")?;
    let compatible_version = bytes[4];
    let bit_depth = bytes[5];
    let pb = bytes[6];
    let mb = bytes[7];
    let kb = bytes[8];
    let num_channels = bytes[9];
    let max_run = read_u16_be(bytes, 10, "alac")?;
    let max_frame_bytes = read_u32_be(bytes, 12, "alac")?;
    let avg_bit_rate = read_u32_be(bytes, 16, "alac")?;
    let sample_rate = read_u32_be(bytes, 20, "alac")?;
    if sample_rate == 0 {
        return Err(Mp4EditListError::InvalidTimescale { timescale: 0 });
    }
    Ok(AlacMagicCookie {
        frame_length,
        compatible_version,
        bit_depth,
        pb,
        mb,
        kb,
        num_channels,
        max_run,
        max_frame_bytes,
        avg_bit_rate,
        sample_rate,
    })
}

pub fn parse_esds_box(bytes: &[u8]) -> Result<EsdsAudioConfig, Mp4EditListError> {
    let (version, _flags, box_end) = parse_full_box_header(bytes, *b"esds", "esds")?;
    if version != 0 {
        return Err(Mp4EditListError::UnsupportedBoxVersion {
            box_name: "esds",
            version,
        });
    }
    let payload = &bytes[FULL_BOX_HEADER_SIZE..box_end];
    let mut pos = 0_usize;
    let tag = *payload.get(pos).ok_or(Mp4EditListError::BufferTooShort {
        box_name: "esds",
        expected: 1,
        actual: 0,
    })?;
    if tag != ESDS_TAG_ES {
        return Err(Mp4EditListError::MissingEsdsDecoderConfig);
    }
    let (es_len, es_start) = read_descriptor_length(payload, pos + 1, tag)?;
    let es_end = es_start
        .checked_add(es_len)
        .ok_or(Mp4EditListError::ArithmeticOverflow {
            context: "计算 ES 描述符结束位置",
        })?;
    if es_end < es_start + 3 {
        return Err(Mp4EditListError::MissingEsdsDecoderConfig);
    }
    let es_flags = payload[es_start + 2];
    pos = es_start + 3;
    if (es_flags & 0x80) != 0 {
        pos = pos
            .checked_add(2)
            .ok_or(Mp4EditListError::ArithmeticOverflow {
                context: "跳过 ES 依赖流标识",
            })?;
    }
    if (es_flags & 0x40) != 0 {
        let url_len = usize::from(*payload.get(pos).ok_or(Mp4EditListError::BufferTooShort {
            box_name: "esds",
            expected: pos.saturating_add(1),
            actual: payload.len(),
        })?);
        pos = pos
            .checked_add(1)
            .and_then(|v| v.checked_add(url_len))
            .ok_or(Mp4EditListError::ArithmeticOverflow {
                context: "跳过 ES URL 字段",
            })?;
    }
    if (es_flags & 0x20) != 0 {
        pos = pos
            .checked_add(2)
            .ok_or(Mp4EditListError::ArithmeticOverflow {
                context: "跳过 ES OCR 流标识",
            })?;
    }
    if pos >= es_end {
        return Err(Mp4EditListError::MissingEsdsDecoderConfig);
    }
    let dc_tag = payload[pos];
    if dc_tag != ESDS_TAG_DECODER_CONFIG {
        return Err(Mp4EditListError::MissingEsdsDecoderConfig);
    }
    let (dc_len, dc_start) = read_descriptor_length(payload, pos + 1, dc_tag)?;
    let dc_end = dc_start
        .checked_add(dc_len)
        .ok_or(Mp4EditListError::ArithmeticOverflow {
            context: "计算解码器配置描述符结束位置",
        })?;
    if dc_len < 13 || dc_end > es_end {
        return Err(Mp4EditListError::MissingEsdsDecoderConfig);
    }
    let object_type_indication = payload[dc_start];
    let stream_type = payload[dc_start + 1] >> 2;
    let dsi_pos = dc_start + 13;
    if dsi_pos >= dc_end {
        return Err(Mp4EditListError::MissingEsdsDecoderConfig);
    }
    let dsi_tag = payload[dsi_pos];
    if dsi_tag != ESDS_TAG_DECODER_SPECIFIC {
        return Err(Mp4EditListError::MissingEsdsDecoderConfig);
    }
    let (dsi_len, dsi_start) = read_descriptor_length(payload, dsi_pos + 1, dsi_tag)?;
    if dsi_len < 2 || dsi_start + dsi_len > dc_end {
        return Err(Mp4EditListError::MissingEsdsDecoderConfig);
    }
    let b0 = payload[dsi_start];
    let b1 = payload[dsi_start + 1];
    let audio_object_type = b0 >> 3;
    let freq_index = ((b0 & 0x07) << 1) | (b1 >> 7);
    let sampling_frequency_hz =
        sampling_frequency_from_index(freq_index).ok_or(Mp4EditListError::InvalidTimescale {
            timescale: u32::from(freq_index),
        })?;
    let channel_configuration = (b1 >> 3) & 0x0F;
    let codec_kind = match audio_object_type {
        2 => AudioCodecKind::AacLc,
        5 => AudioCodecKind::AacHe,
        29 => AudioCodecKind::AacHeV2,
        other => {
            return Err(Mp4EditListError::UnsupportedAudioObjectType { object_type: other });
        }
    };
    Ok(EsdsAudioConfig {
        object_type_indication,
        stream_type,
        audio_object_type,
        sampling_frequency_hz,
        channel_configuration,
        codec_kind,
    })
}

pub fn parse_elst_box(bytes: &[u8]) -> Result<ElstBox, Mp4EditListError> {
    let (version, flags, box_end) = parse_full_box_header(bytes, *b"elst", "elst")?;
    if version != 0 && version != 1 {
        return Err(Mp4EditListError::UnsupportedBoxVersion {
            box_name: "elst",
            version,
        });
    }
    let entry_count = read_u32_be(bytes, FULL_BOX_HEADER_SIZE, "elst")?;
    let entry_size = if version == 1 { 20_usize } else { 12_usize };
    let count_usize =
        usize::try_from(entry_count).map_err(|_| Mp4EditListError::ArithmeticOverflow {
            context: "elst 条目数转换",
        })?;
    let expected_bytes =
        count_usize
            .checked_mul(entry_size)
            .ok_or(Mp4EditListError::ArithmeticOverflow {
                context: "计算 elst 条目总字节数",
            })?;
    let entries_start = FULL_BOX_HEADER_SIZE + 4;
    let actual_bytes = box_end.saturating_sub(entries_start);
    if actual_bytes < expected_bytes {
        return Err(Mp4EditListError::InvalidEntryCount {
            box_name: "elst",
            expected_bytes,
            actual_bytes,
        });
    }
    let mut entries = Vec::with_capacity(count_usize);
    let mut offset = entries_start;
    for idx in 0..count_usize {
        let (segment_duration, media_time, rate_offset) = if version == 1 {
            let dur = read_u64_be(bytes, offset, "elst")?;
            let mt = read_i64_be(bytes, offset + 8, "elst")?;
            (dur, mt, offset + 16)
        } else {
            let dur = u64::from(read_u32_be(bytes, offset, "elst")?);
            let mt = i64::from(read_i32_be(bytes, offset + 4, "elst")?);
            (dur, mt, offset + 8)
        };
        if media_time < -1 {
            return Err(Mp4EditListError::InvalidEditMediaTime {
                entry_index: idx,
                media_time,
            });
        }
        let media_rate_integer = read_i16_be(bytes, rate_offset, "elst")?;
        let media_rate_fraction = read_i16_be(bytes, rate_offset + 2, "elst")?;
        if media_rate_integer < 0 {
            return Err(Mp4EditListError::InvalidMediaRate {
                media_rate_integer,
                media_rate_fraction,
            });
        }
        entries.push(ElstEntry {
            segment_duration,
            media_time,
            media_rate_integer,
            media_rate_fraction,
        });
        offset += entry_size;
    }
    Ok(ElstBox {
        version,
        flags,
        entries,
    })
}

pub fn encode_elst_box(elst: &ElstBox) -> Result<Vec<u8>, Mp4EditListError> {
    if elst.version != 0 && elst.version != 1 {
        return Err(Mp4EditListError::UnsupportedBoxVersion {
            box_name: "elst",
            version: elst.version,
        });
    }
    let entry_size = if elst.version == 1 {
        20_usize
    } else {
        12_usize
    };
    let total_size = elst
        .entries
        .len()
        .checked_mul(entry_size)
        .and_then(|v| v.checked_add(16))
        .ok_or(Mp4EditListError::ArithmeticOverflow {
            context: "计算编码 elst 容器长度",
        })?;
    let size_u32 = u32::try_from(total_size).map_err(|_| Mp4EditListError::ArithmeticOverflow {
        context: "编码 elst 长度超过 u32",
    })?;
    let count_u32 =
        u32::try_from(elst.entries.len()).map_err(|_| Mp4EditListError::ArithmeticOverflow {
            context: "编码 elst 条目数超过 u32",
        })?;
    let mut out = Vec::with_capacity(total_size);
    out.extend_from_slice(&size_u32.to_be_bytes());
    out.extend_from_slice(b"elst");
    let flag_bytes = elst.flags.to_be_bytes();
    out.push(elst.version);
    out.extend_from_slice(&flag_bytes[1..4]);
    out.extend_from_slice(&count_u32.to_be_bytes());
    for (idx, entry) in elst.entries.iter().enumerate() {
        if entry.media_time < -1 {
            return Err(Mp4EditListError::InvalidEditMediaTime {
                entry_index: idx,
                media_time: entry.media_time,
            });
        }
        if entry.media_rate_integer < 0 {
            return Err(Mp4EditListError::InvalidMediaRate {
                media_rate_integer: entry.media_rate_integer,
                media_rate_fraction: entry.media_rate_fraction,
            });
        }
        if elst.version == 1 {
            out.extend_from_slice(&entry.segment_duration.to_be_bytes());
            out.extend_from_slice(&entry.media_time.to_be_bytes());
        } else {
            let dur_u32 = u32::try_from(entry.segment_duration).map_err(|_| {
                Mp4EditListError::ArithmeticOverflow {
                    context: "elst v0 分段时长超过 u32",
                }
            })?;
            let mt_i32 = i32::try_from(entry.media_time).map_err(|_| {
                Mp4EditListError::ArithmeticOverflow {
                    context: "elst v0 媒体时间超过 i32",
                }
            })?;
            out.extend_from_slice(&dur_u32.to_be_bytes());
            out.extend_from_slice(&mt_i32.to_be_bytes());
        }
        out.extend_from_slice(&entry.media_rate_integer.to_be_bytes());
        out.extend_from_slice(&entry.media_rate_fraction.to_be_bytes());
    }
    Ok(out)
}

pub fn parse_stts_box(bytes: &[u8]) -> Result<SttsBox, Mp4EditListError> {
    let (version, flags, box_end) = parse_full_box_header(bytes, *b"stts", "stts")?;
    if version != 0 {
        return Err(Mp4EditListError::UnsupportedBoxVersion {
            box_name: "stts",
            version,
        });
    }
    let entry_count = read_u32_be(bytes, FULL_BOX_HEADER_SIZE, "stts")?;
    let count_usize =
        usize::try_from(entry_count).map_err(|_| Mp4EditListError::ArithmeticOverflow {
            context: "stts 条目数转换",
        })?;
    let expected_bytes =
        count_usize
            .checked_mul(8)
            .ok_or(Mp4EditListError::ArithmeticOverflow {
                context: "计算 stts 条目总字节数",
            })?;
    let entries_start = FULL_BOX_HEADER_SIZE + 4;
    let actual_bytes = box_end.saturating_sub(entries_start);
    if actual_bytes < expected_bytes {
        return Err(Mp4EditListError::InvalidEntryCount {
            box_name: "stts",
            expected_bytes,
            actual_bytes,
        });
    }
    let mut entries = Vec::with_capacity(count_usize);
    let mut offset = entries_start;
    for idx in 0..count_usize {
        let sample_count = read_u32_be(bytes, offset, "stts")?;
        let sample_delta = read_u32_be(bytes, offset + 4, "stts")?;
        if sample_count > 0 && sample_delta == 0 {
            return Err(Mp4EditListError::ZeroSampleDelta { entry_index: idx });
        }
        entries.push(SttsEntry {
            sample_count,
            sample_delta,
        });
        offset += 8;
    }
    Ok(SttsBox {
        version,
        flags,
        entries,
    })
}

impl SttsBox {
    pub fn total_samples(&self) -> Result<u64, Mp4EditListError> {
        let mut total = 0_u64;
        for entry in &self.entries {
            total = total.checked_add(u64::from(entry.sample_count)).ok_or(
                Mp4EditListError::ArithmeticOverflow {
                    context: "汇总 stts 采样总数",
                },
            )?;
        }
        Ok(total)
    }

    pub fn total_duration(&self) -> Result<u64, Mp4EditListError> {
        let mut total = 0_u64;
        for entry in &self.entries {
            let span = u64::from(entry.sample_count)
                .checked_mul(u64::from(entry.sample_delta))
                .ok_or(Mp4EditListError::ArithmeticOverflow {
                    context: "计算 stts 分段时长",
                })?;
            total = total
                .checked_add(span)
                .ok_or(Mp4EditListError::ArithmeticOverflow {
                    context: "汇总 stts 总时长",
                })?;
        }
        Ok(total)
    }

    pub fn dts_for_sample(&self, sample_index: u64) -> Result<u64, Mp4EditListError> {
        let mut cursor = 0_u64;
        let mut dts = 0_u64;
        for entry in &self.entries {
            let count = u64::from(entry.sample_count);
            let next_cursor =
                cursor
                    .checked_add(count)
                    .ok_or(Mp4EditListError::ArithmeticOverflow {
                        context: "推进 stts 采样游标",
                    })?;
            if sample_index < next_cursor {
                let offset = sample_index - cursor;
                let delta_span = offset.checked_mul(u64::from(entry.sample_delta)).ok_or(
                    Mp4EditListError::ArithmeticOverflow {
                        context: "计算采样 DTS 偏移",
                    },
                )?;
                return dts
                    .checked_add(delta_span)
                    .ok_or(Mp4EditListError::ArithmeticOverflow {
                        context: "计算采样 DTS",
                    });
            }
            let span = count.checked_mul(u64::from(entry.sample_delta)).ok_or(
                Mp4EditListError::ArithmeticOverflow {
                    context: "累加 stts 分段时长",
                },
            )?;
            dts = dts
                .checked_add(span)
                .ok_or(Mp4EditListError::ArithmeticOverflow {
                    context: "累加 stts DTS",
                })?;
            cursor = next_cursor;
        }
        Err(Mp4EditListError::SampleIndexOutOfRange {
            sample_index,
            total_samples: cursor,
        })
    }

    pub fn sample_at_dts(&self, target_dts: u64) -> Result<u64, Mp4EditListError> {
        let mut cursor = 0_u64;
        let mut dts = 0_u64;
        for entry in &self.entries {
            let count = u64::from(entry.sample_count);
            let delta = u64::from(entry.sample_delta);
            if count == 0 {
                continue;
            }
            let span = count
                .checked_mul(delta)
                .ok_or(Mp4EditListError::ArithmeticOverflow {
                    context: "计算 stts 查询区间长度",
                })?;
            let next_dts = dts
                .checked_add(span)
                .ok_or(Mp4EditListError::ArithmeticOverflow {
                    context: "推进 stts 查询时间",
                })?;
            if target_dts < next_dts {
                let offset = (target_dts - dts) / delta;
                return Ok(cursor + offset);
            }
            dts = next_dts;
            cursor = cursor
                .checked_add(count)
                .ok_or(Mp4EditListError::ArithmeticOverflow {
                    context: "推进 stts 查询采样游标",
                })?;
        }
        Err(Mp4EditListError::SampleIndexOutOfRange {
            sample_index: cursor,
            total_samples: cursor,
        })
    }
}

pub fn parse_ctts_box(bytes: &[u8]) -> Result<CttsBox, Mp4EditListError> {
    let (version, flags, box_end) = parse_full_box_header(bytes, *b"ctts", "ctts")?;
    if version != 0 && version != 1 {
        return Err(Mp4EditListError::UnsupportedBoxVersion {
            box_name: "ctts",
            version,
        });
    }
    let entry_count = read_u32_be(bytes, FULL_BOX_HEADER_SIZE, "ctts")?;
    let count_usize =
        usize::try_from(entry_count).map_err(|_| Mp4EditListError::ArithmeticOverflow {
            context: "ctts 条目数转换",
        })?;
    let expected_bytes =
        count_usize
            .checked_mul(8)
            .ok_or(Mp4EditListError::ArithmeticOverflow {
                context: "计算 ctts 条目总字节数",
            })?;
    let entries_start = FULL_BOX_HEADER_SIZE + 4;
    let actual_bytes = box_end.saturating_sub(entries_start);
    if actual_bytes < expected_bytes {
        return Err(Mp4EditListError::InvalidEntryCount {
            box_name: "ctts",
            expected_bytes,
            actual_bytes,
        });
    }
    let mut entries = Vec::with_capacity(count_usize);
    let mut offset = entries_start;
    for _ in 0..count_usize {
        let sample_count = read_u32_be(bytes, offset, "ctts")?;
        let sample_offset = if version == 1 {
            i64::from(read_i32_be(bytes, offset + 4, "ctts")?)
        } else {
            i64::from(read_u32_be(bytes, offset + 4, "ctts")?)
        };
        entries.push(CttsEntry {
            sample_count,
            sample_offset,
        });
        offset += 8;
    }
    Ok(CttsBox {
        version,
        flags,
        entries,
    })
}

impl CttsBox {
    pub fn total_samples(&self) -> Result<u64, Mp4EditListError> {
        let mut total = 0_u64;
        for entry in &self.entries {
            total = total.checked_add(u64::from(entry.sample_count)).ok_or(
                Mp4EditListError::ArithmeticOverflow {
                    context: "汇总 ctts 采样总数",
                },
            )?;
        }
        Ok(total)
    }

    pub fn offset_for_sample(&self, sample_index: u64) -> Result<i64, Mp4EditListError> {
        let mut cursor = 0_u64;
        for entry in &self.entries {
            let next_cursor = cursor.checked_add(u64::from(entry.sample_count)).ok_or(
                Mp4EditListError::ArithmeticOverflow {
                    context: "推进 ctts 采样游标",
                },
            )?;
            if sample_index < next_cursor {
                return Ok(entry.sample_offset);
            }
            cursor = next_cursor;
        }
        Err(Mp4EditListError::SampleIndexOutOfRange {
            sample_index,
            total_samples: cursor,
        })
    }

    pub fn min_offset(&self) -> Option<i64> {
        self.entries
            .iter()
            .filter(|e| e.sample_count > 0)
            .map(|e| e.sample_offset)
            .min()
    }

    pub fn max_offset(&self) -> Option<i64> {
        self.entries
            .iter()
            .filter(|e| e.sample_count > 0)
            .map(|e| e.sample_offset)
            .max()
    }
}

pub fn rescale_ticks(
    ticks: u64,
    src_timescale: u32,
    dst_timescale: u32,
) -> Result<u64, Mp4EditListError> {
    if src_timescale == 0 {
        return Err(Mp4EditListError::InvalidTimescale { timescale: 0 });
    }
    if dst_timescale == 0 {
        return Err(Mp4EditListError::InvalidTimescale { timescale: 0 });
    }
    let scaled = u128::from(ticks)
        .checked_mul(u128::from(dst_timescale))
        .ok_or(Mp4EditListError::ArithmeticOverflow {
            context: "时间刻度换算乘法",
        })?
        / u128::from(src_timescale);
    u64::try_from(scaled).map_err(|_| Mp4EditListError::ArithmeticOverflow {
        context: "时间刻度换算结果溢出 u64",
    })
}

pub fn build_compensation_plan(
    elst: &ElstBox,
    movie_timescale: u32,
    media_timescale: u32,
) -> Result<ElstCompensationPlan, Mp4EditListError> {
    if movie_timescale == 0 {
        return Err(Mp4EditListError::InvalidTimescale { timescale: 0 });
    }
    if media_timescale == 0 {
        return Err(Mp4EditListError::InvalidTimescale { timescale: 0 });
    }
    if elst.entries.is_empty() {
        return Err(Mp4EditListError::EmptyEditList);
    }
    let mut movie_cursor = 0_u64;
    let mut leading_empty_ticks = 0_u64;
    let mut seen_media_segment = false;
    let mut encoder_delay_samples = 0_u64;
    let mut segments = Vec::with_capacity(elst.entries.len());

    for entry in &elst.entries {
        let is_empty = entry.is_empty_edit();
        if !seen_media_segment {
            if is_empty {
                leading_empty_ticks = leading_empty_ticks
                    .checked_add(entry.segment_duration)
                    .ok_or(Mp4EditListError::ArithmeticOverflow {
                        context: "累加前置空白编辑时长",
                    })?;
            } else {
                seen_media_segment = true;
                if entry.media_time > 0 {
                    encoder_delay_samples = entry.media_time as u64;
                }
            }
        }
        segments.push(EditTimelineSegment {
            movie_start_ticks: movie_cursor,
            movie_duration_ticks: entry.segment_duration,
            media_start_time: entry.media_time,
            is_empty,
            media_rate_integer: entry.media_rate_integer,
            media_rate_fraction: entry.media_rate_fraction,
        });
        movie_cursor = movie_cursor.checked_add(entry.segment_duration).ok_or(
            Mp4EditListError::ArithmeticOverflow {
                context: "累加电影时间轴总时长",
            },
        )?;
    }

    Ok(ElstCompensationPlan {
        movie_timescale,
        media_timescale,
        leading_empty_ticks,
        encoder_delay_samples,
        effective_duration_ticks: movie_cursor,
        segments,
    })
}

pub fn compute_compensated_pts(
    sample_index: u64,
    stts: &SttsBox,
    ctts: Option<&CttsBox>,
    plan: &ElstCompensationPlan,
) -> Result<Option<i64>, Mp4EditListError> {
    let dts_u64 = stts.dts_for_sample(sample_index)?;
    let dts = i64::try_from(dts_u64).map_err(|_| Mp4EditListError::ArithmeticOverflow {
        context: "DTS 转换为 i64",
    })?;
    let cto = match ctts {
        Some(table) => table.offset_for_sample(sample_index)?,
        None => 0,
    };
    let raw_pts = dts
        .checked_add(cto)
        .ok_or(Mp4EditListError::ArithmeticOverflow {
            context: "计算原始 PTS",
        })?;
    if raw_pts < 0 {
        return Err(Mp4EditListError::NegativePresentationTime {
            sample_index,
            dts,
            cto,
        });
    }
    let delay = i64::try_from(plan.encoder_delay_samples).map_err(|_| {
        Mp4EditListError::ArithmeticOverflow {
            context: "编码延迟转换为 i64",
        }
    })?;
    let shifted = raw_pts
        .checked_sub(delay)
        .ok_or(Mp4EditListError::ArithmeticOverflow {
            context: "扣除编码器预热延迟",
        })?;
    if shifted < 0 {
        return Ok(None);
    }
    let leading_media_ticks = rescale_ticks(
        plan.leading_empty_ticks,
        plan.movie_timescale,
        plan.media_timescale,
    )?;
    let leading_i64 =
        i64::try_from(leading_media_ticks).map_err(|_| Mp4EditListError::ArithmeticOverflow {
            context: "前置空白时长转换为 i64",
        })?;
    let compensated =
        shifted
            .checked_add(leading_i64)
            .ok_or(Mp4EditListError::ArithmeticOverflow {
                context: "叠加前置空白编辑偏移",
            })?;
    Ok(Some(compensated))
}

#[cfg(test)]
mod tests;
