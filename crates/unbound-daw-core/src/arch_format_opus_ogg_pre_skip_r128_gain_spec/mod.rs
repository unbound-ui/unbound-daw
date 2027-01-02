use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpusHeaderSpecError {
    BufferTooShort {
        required: usize,
        actual: usize,
    },
    InvalidMagicSignature {
        field: String,
    },
    UnsupportedVersion {
        version: u8,
    },
    InvalidChannelCount,
    InvalidChannelMapping {
        family: u8,
        channels: u8,
        streams: u8,
        coupled: u8,
    },
    MalformedTagsPacket {
        reason: String,
    },
    InvalidR128TagValue {
        tag: String,
        value: String,
    },
    InvalidSampleRate,
    InvalidFrameCount,
    TrimRangeOverflow,
    OggPageSyncNotFound,
    OggHeaderTruncated,
    OggSegmentOverflow,
}

impl fmt::Display for OpusHeaderSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort { required, actual } => {
                write!(
                    f,
                    "缓冲区长度不足：需要至少 {required} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidMagicSignature { field } => {
                write!(f, "无效的魔数签名：{field}")
            }
            Self::UnsupportedVersion { version } => {
                write!(f, "不支持的 Opus 头部版本：{version}")
            }
            Self::InvalidChannelCount => write!(f, "输出声道数不能为零"),
            Self::InvalidChannelMapping {
                family,
                channels,
                streams,
                coupled,
            } => {
                write!(
                    f,
                    "声道映射非法：族 {family}，声道数 {channels}，流数 {streams}，耦合流数 {coupled}"
                )
            }
            Self::MalformedTagsPacket { reason } => {
                write!(f, "OpusTags 元数据包格式错误：{reason}")
            }
            Self::InvalidR128TagValue { tag, value } => {
                write!(f, "R128 增益标签 {tag} 数值非法：{value}")
            }
            Self::InvalidSampleRate => write!(f, "目标采样率必须大于零"),
            Self::InvalidFrameCount => write!(f, "交错采样长度不是声道数的整数倍"),
            Self::TrimRangeOverflow => write!(f, "裁切样本范围发生整数溢出"),
            Self::OggPageSyncNotFound => write!(f, "未找到有效的 OggS 页同步标记"),
            Self::OggHeaderTruncated => write!(f, "Ogg 页头部数据被截断"),
            Self::OggSegmentOverflow => write!(f, "Ogg 页分段长度总和超出数据边界"),
        }
    }
}

impl Error for OpusHeaderSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMappingTable {
    pub stream_count: u8,
    pub coupled_count: u8,
    pub mapping: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusHead {
    pub version: u8,
    pub channels: u8,
    pub pre_skip_48k: u16,
    pub input_sample_rate_hz: u32,
    pub output_gain_q78: i16,
    pub channel_mapping_family: u8,
    pub channel_mapping: Option<ChannelMappingTable>,
}

impl OpusHead {
    pub fn output_gain_db(&self) -> f64 {
        q78_to_db(i32::from(self.output_gain_q78))
    }

    pub fn output_gain_linear(&self) -> f64 {
        q78_to_linear_gain(i32::from(self.output_gain_q78))
    }

    pub fn pre_skip_at_rate(&self, target_rate_hz: u32) -> Result<usize, OpusHeaderSpecError> {
        if target_rate_hz == 0 {
            return Err(OpusHeaderSpecError::InvalidSampleRate);
        }
        let numerator = u128::from(self.pre_skip_48k)
            .checked_mul(u128::from(target_rate_hz))
            .ok_or(OpusHeaderSpecError::TrimRangeOverflow)?;
        let rounded = numerator
            .checked_add(24_000)
            .ok_or(OpusHeaderSpecError::TrimRangeOverflow)?
            / 48_000;
        usize::try_from(rounded).map_err(|_| OpusHeaderSpecError::TrimRangeOverflow)
    }

    pub fn encode(&self) -> Result<Vec<u8>, OpusHeaderSpecError> {
        if self.channels == 0 {
            return Err(OpusHeaderSpecError::InvalidChannelCount);
        }
        if self.version > 15 {
            return Err(OpusHeaderSpecError::UnsupportedVersion {
                version: self.version,
            });
        }
        let mut out = Vec::with_capacity(21 + usize::from(self.channels));
        out.extend_from_slice(b"OpusHead");
        out.push(self.version);
        out.push(self.channels);
        out.extend_from_slice(&self.pre_skip_48k.to_le_bytes());
        out.extend_from_slice(&self.input_sample_rate_hz.to_le_bytes());
        out.extend_from_slice(&self.output_gain_q78.to_le_bytes());
        out.push(self.channel_mapping_family);

        if self.channel_mapping_family == 0 {
            if self.channels > 2 {
                return Err(OpusHeaderSpecError::InvalidChannelMapping {
                    family: 0,
                    channels: self.channels,
                    streams: 0,
                    coupled: 0,
                });
            }
            return Ok(out);
        }

        let table =
            self.channel_mapping
                .as_ref()
                .ok_or(OpusHeaderSpecError::InvalidChannelMapping {
                    family: self.channel_mapping_family,
                    channels: self.channels,
                    streams: 0,
                    coupled: 0,
                })?;
        validate_channel_mapping(self.channel_mapping_family, self.channels, table)?;
        out.push(table.stream_count);
        out.push(table.coupled_count);
        out.extend_from_slice(&table.mapping);
        Ok(out)
    }
}

fn validate_channel_mapping(
    family: u8,
    channels: u8,
    table: &ChannelMappingTable,
) -> Result<(), OpusHeaderSpecError> {
    if family == 1 && channels > 8 {
        return Err(OpusHeaderSpecError::InvalidChannelMapping {
            family,
            channels,
            streams: table.stream_count,
            coupled: table.coupled_count,
        });
    }
    if table.stream_count == 0
        || table.coupled_count > table.stream_count
        || table.mapping.len() != usize::from(channels)
    {
        return Err(OpusHeaderSpecError::InvalidChannelMapping {
            family,
            channels,
            streams: table.stream_count,
            coupled: table.coupled_count,
        });
    }
    let decoded_slots = u16::from(table.stream_count) + u16::from(table.coupled_count);
    for &idx in &table.mapping {
        if idx != 255 && u16::from(idx) >= decoded_slots {
            return Err(OpusHeaderSpecError::InvalidChannelMapping {
                family,
                channels,
                streams: table.stream_count,
                coupled: table.coupled_count,
            });
        }
    }
    Ok(())
}

pub fn parse_opus_head(bytes: &[u8]) -> Result<OpusHead, OpusHeaderSpecError> {
    if bytes.len() < 19 {
        return Err(OpusHeaderSpecError::BufferTooShort {
            required: 19,
            actual: bytes.len(),
        });
    }
    if &bytes[0..8] != b"OpusHead" {
        return Err(OpusHeaderSpecError::InvalidMagicSignature {
            field: String::from("OpusHead"),
        });
    }
    let version = bytes[8];
    if version > 15 {
        return Err(OpusHeaderSpecError::UnsupportedVersion { version });
    }
    let channels = bytes[9];
    if channels == 0 {
        return Err(OpusHeaderSpecError::InvalidChannelCount);
    }
    let pre_skip_48k = u16::from_le_bytes([bytes[10], bytes[11]]);
    let input_sample_rate_hz = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    let output_gain_q78 = i16::from_le_bytes([bytes[16], bytes[17]]);
    let channel_mapping_family = bytes[18];

    if channel_mapping_family == 0 {
        if channels > 2 {
            return Err(OpusHeaderSpecError::InvalidChannelMapping {
                family: 0,
                channels,
                streams: 0,
                coupled: 0,
            });
        }
        return Ok(OpusHead {
            version,
            channels,
            pre_skip_48k,
            input_sample_rate_hz,
            output_gain_q78,
            channel_mapping_family,
            channel_mapping: None,
        });
    }

    let required_len = 21 + usize::from(channels);
    if bytes.len() < required_len {
        return Err(OpusHeaderSpecError::BufferTooShort {
            required: required_len,
            actual: bytes.len(),
        });
    }
    let stream_count = bytes[19];
    let coupled_count = bytes[20];
    let mapping = bytes[21..required_len].to_vec();
    let table = ChannelMappingTable {
        stream_count,
        coupled_count,
        mapping,
    };
    validate_channel_mapping(channel_mapping_family, channels, &table)?;

    Ok(OpusHead {
        version,
        channels,
        pre_skip_48k,
        input_sample_rate_hz,
        output_gain_q78,
        channel_mapping_family,
        channel_mapping: Some(table),
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct R128GainMetadata {
    pub track_gain_q78: Option<i16>,
    pub album_gain_q78: Option<i16>,
    pub recognized_keys: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusTags {
    pub vendor: String,
    pub comments: BTreeMap<String, Vec<String>>,
    pub r128: R128GainMetadata,
}

impl OpusTags {
    pub fn encode(&self) -> Result<Vec<u8>, OpusHeaderSpecError> {
        let vendor_bytes = self.vendor.as_bytes();
        let vendor_len = u32::try_from(vendor_bytes.len()).map_err(|_| {
            OpusHeaderSpecError::MalformedTagsPacket {
                reason: String::from("供应商字符串过长"),
            }
        })?;
        let mut flat: Vec<String> = Vec::new();
        for (k, vals) in &self.comments {
            for v in vals {
                flat.push(format!("{k}={v}"));
            }
        }
        let count =
            u32::try_from(flat.len()).map_err(|_| OpusHeaderSpecError::MalformedTagsPacket {
                reason: String::from("注释条目数量过多"),
            })?;
        let mut out = Vec::new();
        out.extend_from_slice(b"OpusTags");
        out.extend_from_slice(&vendor_len.to_le_bytes());
        out.extend_from_slice(vendor_bytes);
        out.extend_from_slice(&count.to_le_bytes());
        for entry in flat {
            let eb = entry.as_bytes();
            let elen =
                u32::try_from(eb.len()).map_err(|_| OpusHeaderSpecError::MalformedTagsPacket {
                    reason: String::from("单条注释长度超出上限"),
                })?;
            out.extend_from_slice(&elen.to_le_bytes());
            out.extend_from_slice(eb);
        }
        Ok(out)
    }
}

fn parse_strict_q78_tag(tag: &str, raw: &str) -> Result<i16, OpusHeaderSpecError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(OpusHeaderSpecError::InvalidR128TagValue {
            tag: tag.to_string(),
            value: raw.to_string(),
        });
    }
    let body = if let Some(rest) = trimmed.strip_prefix('+') {
        rest
    } else if let Some(rest) = trimmed.strip_prefix('-') {
        rest
    } else {
        trimmed
    };
    if body.is_empty() || !body.bytes().all(|b| b.is_ascii_digit()) {
        return Err(OpusHeaderSpecError::InvalidR128TagValue {
            tag: tag.to_string(),
            value: raw.to_string(),
        });
    }
    trimmed
        .parse::<i16>()
        .map_err(|_| OpusHeaderSpecError::InvalidR128TagValue {
            tag: tag.to_string(),
            value: raw.to_string(),
        })
}

fn read_u32_le(bytes: &[u8], offset: &mut usize, reason: &str) -> Result<u32, OpusHeaderSpecError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| OpusHeaderSpecError::MalformedTagsPacket {
            reason: reason.to_string(),
        })?;
    if end > bytes.len() {
        return Err(OpusHeaderSpecError::MalformedTagsPacket {
            reason: reason.to_string(),
        });
    }
    let val = u32::from_le_bytes([
        bytes[*offset],
        bytes[*offset + 1],
        bytes[*offset + 2],
        bytes[*offset + 3],
    ]);
    *offset = end;
    Ok(val)
}

fn read_utf8_chunk(
    bytes: &[u8],
    offset: &mut usize,
    len: usize,
    reason: &str,
) -> Result<String, OpusHeaderSpecError> {
    let end = offset
        .checked_add(len)
        .ok_or_else(|| OpusHeaderSpecError::MalformedTagsPacket {
            reason: reason.to_string(),
        })?;
    if end > bytes.len() {
        return Err(OpusHeaderSpecError::MalformedTagsPacket {
            reason: reason.to_string(),
        });
    }
    let text = core::str::from_utf8(&bytes[*offset..end])
        .map_err(|_| OpusHeaderSpecError::MalformedTagsPacket {
            reason: String::from("包含非法 UTF-8 字节序列"),
        })?
        .to_string();
    *offset = end;
    Ok(text)
}

pub fn parse_opus_tags(bytes: &[u8]) -> Result<OpusTags, OpusHeaderSpecError> {
    if bytes.len() < 16 {
        return Err(OpusHeaderSpecError::BufferTooShort {
            required: 16,
            actual: bytes.len(),
        });
    }
    if &bytes[0..8] != b"OpusTags" {
        return Err(OpusHeaderSpecError::InvalidMagicSignature {
            field: String::from("OpusTags"),
        });
    }
    let mut offset = 8usize;
    let vendor_len = read_u32_le(bytes, &mut offset, "供应商长度字段截断")? as usize;
    let vendor = read_utf8_chunk(bytes, &mut offset, vendor_len, "供应商字符串截断")?;
    let comment_count = read_u32_le(bytes, &mut offset, "注释计数截断")? as usize;

    let mut comments: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut r128 = R128GainMetadata::default();

    for _ in 0..comment_count {
        let entry_len = read_u32_le(bytes, &mut offset, "注释条目长度截断")? as usize;
        let entry = read_utf8_chunk(bytes, &mut offset, entry_len, "注释条目内容截断")?;
        let Some((raw_key, raw_value)) = entry.split_once('=') else {
            return Err(OpusHeaderSpecError::MalformedTagsPacket {
                reason: String::from("注释条目缺少键值分隔符"),
            });
        };
        if raw_key.is_empty() {
            return Err(OpusHeaderSpecError::MalformedTagsPacket {
                reason: String::from("注释键名不能为空"),
            });
        }
        let key_upper = raw_key.to_ascii_uppercase();
        if key_upper == "R128_TRACK_GAIN" {
            let parsed = parse_strict_q78_tag("R128_TRACK_GAIN", raw_value)?;
            r128.track_gain_q78 = Some(parsed);
            r128.recognized_keys.insert(key_upper.clone());
        } else if key_upper == "R128_ALBUM_GAIN" {
            let parsed = parse_strict_q78_tag("R128_ALBUM_GAIN", raw_value)?;
            r128.album_gain_q78 = Some(parsed);
            r128.recognized_keys.insert(key_upper.clone());
        }
        comments
            .entry(key_upper)
            .or_default()
            .push(raw_value.to_string());
    }

    Ok(OpusTags {
        vendor,
        comments,
        r128,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GainApplicationMode {
    HeaderOnly,
    TrackWithHeader,
    AlbumWithHeader,
    BypassAll,
}

pub fn resolve_effective_gain_q78(
    head: &OpusHead,
    tags: &OpusTags,
    mode: GainApplicationMode,
) -> i32 {
    let base = i32::from(head.output_gain_q78);
    match mode {
        GainApplicationMode::BypassAll => 0,
        GainApplicationMode::HeaderOnly => base,
        GainApplicationMode::TrackWithHeader => {
            base + i32::from(match tags.r128.track_gain_q78 {
                Some(v) => v,
                None => 0,
            })
        }
        GainApplicationMode::AlbumWithHeader => {
            base + i32::from(match tags.r128.album_gain_q78 {
                Some(v) => v,
                None => 0,
            })
        }
    }
}

pub fn q78_to_db(q78: i32) -> f64 {
    f64::from(q78) / 256.0
}

pub fn q78_to_linear_gain(q78: i32) -> f64 {
    let db = q78_to_db(q78);
    10.0_f64.powf(db / 20.0)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggPageHeader {
    pub version: u8,
    pub continued_packet: bool,
    pub beginning_of_stream: bool,
    pub end_of_stream: bool,
    pub granule_position_48k: u64,
    pub serial_number: u32,
    pub page_sequence: u32,
    pub crc_checksum: u32,
    pub segment_table: Vec<u8>,
    pub header_size: usize,
    pub body_size: usize,
}

pub fn parse_ogg_page_header(bytes: &[u8]) -> Result<OggPageHeader, OpusHeaderSpecError> {
    if bytes.len() < 27 {
        return Err(OpusHeaderSpecError::OggHeaderTruncated);
    }
    if &bytes[0..4] != b"OggS" {
        return Err(OpusHeaderSpecError::OggPageSyncNotFound);
    }
    let version = bytes[4];
    if version != 0 {
        return Err(OpusHeaderSpecError::UnsupportedVersion { version });
    }
    let header_type = bytes[5];
    let granule_position_48k = u64::from_le_bytes([
        bytes[6], bytes[7], bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13],
    ]);
    let serial_number = u32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]);
    let page_sequence = u32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
    let crc_checksum = u32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]);
    let page_segments = usize::from(bytes[26]);
    let header_size = 27usize
        .checked_add(page_segments)
        .ok_or(OpusHeaderSpecError::OggSegmentOverflow)?;
    if bytes.len() < header_size {
        return Err(OpusHeaderSpecError::OggHeaderTruncated);
    }
    let segment_table = bytes[27..header_size].to_vec();
    let body_size: usize = segment_table.iter().map(|&s| usize::from(s)).sum();
    let total_size = header_size
        .checked_add(body_size)
        .ok_or(OpusHeaderSpecError::OggSegmentOverflow)?;
    if bytes.len() < total_size {
        return Err(OpusHeaderSpecError::OggSegmentOverflow);
    }
    Ok(OggPageHeader {
        version,
        continued_packet: (header_type & 0x01) != 0,
        beginning_of_stream: (header_type & 0x02) != 0,
        end_of_stream: (header_type & 0x04) != 0,
        granule_position_48k,
        serial_number,
        page_sequence,
        crc_checksum,
        segment_table,
        header_size,
        body_size,
    })
}

pub fn compute_end_trim_frames(
    granule_position_48k: u64,
    decoded_total_48k: u64,
    pre_skip_48k: u16,
) -> u64 {
    let valid_total = granule_position_48k.saturating_add(u64::from(pre_skip_48k));
    decoded_total_48k.saturating_sub(valid_total)
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimOutcome {
    pub samples: Vec<f32>,
    pub dropped_frames: usize,
    pub kept_frames: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreSkipTrimmer {
    remaining_pre_skip: usize,
    trimmed_leading_frames: usize,
    emitted_frames: usize,
    channels: usize,
}

impl PreSkipTrimmer {
    pub fn new(pre_skip_frames: usize, channels: usize) -> Result<Self, OpusHeaderSpecError> {
        if channels == 0 {
            return Err(OpusHeaderSpecError::InvalidChannelCount);
        }
        Ok(Self {
            remaining_pre_skip: pre_skip_frames,
            trimmed_leading_frames: 0,
            emitted_frames: 0,
            channels,
        })
    }

    pub fn remaining_pre_skip(&self) -> usize {
        self.remaining_pre_skip
    }

    pub fn trimmed_leading_frames(&self) -> usize {
        self.trimmed_leading_frames
    }

    pub fn emitted_frames(&self) -> usize {
        self.emitted_frames
    }

    pub fn push_interleaved_f32(
        &mut self,
        input: &[f32],
        linear_gain: f64,
    ) -> Result<TrimOutcome, OpusHeaderSpecError> {
        if !input.len().is_multiple_of(self.channels) {
            return Err(OpusHeaderSpecError::InvalidFrameCount);
        }
        let total_frames = input.len() / self.channels;
        let dropped = total_frames.min(self.remaining_pre_skip);
        let kept = total_frames - dropped;

        self.remaining_pre_skip = self
            .remaining_pre_skip
            .checked_sub(dropped)
            .ok_or(OpusHeaderSpecError::TrimRangeOverflow)?;
        self.trimmed_leading_frames = self
            .trimmed_leading_frames
            .checked_add(dropped)
            .ok_or(OpusHeaderSpecError::TrimRangeOverflow)?;
        self.emitted_frames = self
            .emitted_frames
            .checked_add(kept)
            .ok_or(OpusHeaderSpecError::TrimRangeOverflow)?;

        let start_sample = dropped
            .checked_mul(self.channels)
            .ok_or(OpusHeaderSpecError::TrimRangeOverflow)?;
        let gain_f32 = linear_gain as f32;
        let samples: Vec<f32> = input[start_sample..]
            .iter()
            .map(|&s| s * gain_f32)
            .collect();

        Ok(TrimOutcome {
            samples,
            dropped_frames: dropped,
            kept_frames: kept,
        })
    }
}

pub fn trim_packet_with_end_cap(
    input: &[f32],
    channels: usize,
    pre_skip_frames: usize,
    max_output_frames: Option<usize>,
    linear_gain: f64,
) -> Result<TrimOutcome, OpusHeaderSpecError> {
    let mut trimmer = PreSkipTrimmer::new(pre_skip_frames, channels)?;
    let mut outcome = trimmer.push_interleaved_f32(input, linear_gain)?;
    if let Some(cap) = max_output_frames
        && outcome.kept_frames > cap
    {
        let trim_tail = outcome.kept_frames - cap;
        let keep_samples = cap
            .checked_mul(channels)
            .ok_or(OpusHeaderSpecError::TrimRangeOverflow)?;
        outcome.samples.truncate(keep_samples);
        outcome.kept_frames = cap;
        outcome.dropped_frames = outcome
            .dropped_frames
            .checked_add(trim_tail)
            .ok_or(OpusHeaderSpecError::TrimRangeOverflow)?;
    }
    Ok(outcome)
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpusHeaderAudit {
    pub channels: u8,
    pub pre_skip_48k: u16,
    pub pre_skip_target_frames: usize,
    pub effective_gain_q78: i32,
    pub effective_gain_db: f64,
    pub effective_linear_gain: f64,
    pub r128_keys: BTreeSet<String>,
    pub fingerprint_u64: u64,
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
}

pub fn audit_opus_headers(
    head: &OpusHead,
    tags: &OpusTags,
    target_rate_hz: u32,
    mode: GainApplicationMode,
) -> Result<OpusHeaderAudit, OpusHeaderSpecError> {
    let pre_skip_target_frames = head.pre_skip_at_rate(target_rate_hz)?;
    let effective_gain_q78 = resolve_effective_gain_q78(head, tags, mode);
    let effective_gain_db = q78_to_db(effective_gain_q78);
    let effective_linear_gain = q78_to_linear_gain(effective_gain_q78);

    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    fnv1a_update(
        &mut hash,
        &[head.version, head.channels, head.channel_mapping_family],
    );
    fnv1a_update(&mut hash, &head.pre_skip_48k.to_le_bytes());
    fnv1a_update(&mut hash, &target_rate_hz.to_le_bytes());
    fnv1a_update(&mut hash, &effective_gain_q78.to_le_bytes());
    for key in &tags.r128.recognized_keys {
        fnv1a_update(&mut hash, key.as_bytes());
    }

    Ok(OpusHeaderAudit {
        channels: head.channels,
        pre_skip_48k: head.pre_skip_48k,
        pre_skip_target_frames,
        effective_gain_q78,
        effective_gain_db,
        effective_linear_gain,
        r128_keys: tags.r128.recognized_keys.clone(),
        fingerprint_u64: hash,
    })
}

#[cfg(test)]
mod tests;
