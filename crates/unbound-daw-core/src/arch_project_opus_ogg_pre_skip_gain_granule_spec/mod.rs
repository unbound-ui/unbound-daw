use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const OPUS_HEAD_MAGIC: &[u8; 8] = b"OpusHead";
const OPUS_BASE_SAMPLE_RATE: u64 = 48_000;
const OPUS_DEFAULT_PRE_ROLL_SAMPLES: u64 = 3_840;
const OPUS_SENTINEL_GRANULE: u64 = u64::MAX;
const OPUS_Q7_8_SCALE: f64 = 256.0;
const OPUS_MIN_HEADER_LEN: usize = 19;
const OPUS_MAPPING_HEADER_LEN: usize = 21;
const OPUS_MAX_CHANNELS: u8 = 255;
const OPUS_VERSION_MASK: u8 = 0xF0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpusOggError {
    HeaderTooShort {
        actual: usize,
        minimum: usize,
    },
    InvalidMagic,
    UnsupportedVersion {
        version: u8,
    },
    InvalidChannelCount {
        channels: u8,
    },
    UnsupportedMappingFamily {
        family: u8,
        channels: u8,
    },
    MappingTableTooShort {
        actual: usize,
        expected: usize,
    },
    InvalidStreamCounts {
        streams: u8,
        coupled: u8,
        channels: u8,
    },
    InvalidChannelMappingIndex {
        index: u8,
        limit: u8,
    },
    InvalidSampleRate {
        sample_rate: u32,
    },
    NonFiniteGain {
        label: String,
    },
    GainOutOfRange {
        value_db: String,
    },
    GainOverflow {
        head_q7_8: i16,
        tag_q7_8: i16,
    },
    InvalidGranuleBeforePreSkip {
        granule: u64,
        pre_skip: u16,
    },
    InvalidTimestamp {
        reason: String,
    },
    NonMonotonicGranule {
        page_seq: u32,
        previous: u64,
        current: u64,
    },
    DuplicatePageSequence {
        page_seq: u32,
    },
    EmptySeekIndex,
    InvalidPacketLength {
        packet_samples: u64,
    },
    EndGranuleBeforePacketStart {
        packet_start: u64,
        end_granule: u64,
    },
    NegativeDuration {
        first_granule: u64,
        final_granule: u64,
    },
    NonFiniteSample {
        index: usize,
    },
}

impl fmt::Display for OpusOggError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HeaderTooShort { actual, minimum } => {
                write!(
                    f,
                    "OpusHead 字节长度不足：实际 {actual} 字节，至少需要 {minimum} 字节"
                )
            }
            Self::InvalidMagic => write!(f, "OpusHead 魔数无效，必须为 OpusHead"),
            Self::UnsupportedVersion { version } => {
                write!(f, "不支持的 Opus 封装版本号：{version}")
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "非法的声道数量：{channels}，必须在 1 到 255 之间")
            }
            Self::UnsupportedMappingFamily { family, channels } => {
                write!(f, "声道映射家族 {family} 与声道数 {channels} 不兼容")
            }
            Self::MappingTableTooShort { actual, expected } => {
                write!(
                    f,
                    "声道映射表长度不足：实际 {actual} 字节，需要 {expected} 字节"
                )
            }
            Self::InvalidStreamCounts {
                streams,
                coupled,
                channels,
            } => {
                write!(
                    f,
                    "非法流计数：总流数 {streams}，耦合流数 {coupled}，声道数 {channels}"
                )
            }
            Self::InvalidChannelMappingIndex { index, limit } => {
                write!(f, "声道映射索引越界：索引 {index} 超出上限 {limit}")
            }
            Self::InvalidSampleRate { sample_rate } => {
                write!(f, "非法采样率：{sample_rate} Hz，必须大于 0")
            }
            Self::NonFiniteGain { label } => {
                write!(f, "{label} 增益值不是有限浮点数")
            }
            Self::GainOutOfRange { value_db } => {
                write!(f, "增益值超出 Q7.8 可表示范围：{value_db} dB")
            }
            Self::GainOverflow {
                head_q7_8,
                tag_q7_8,
            } => {
                write!(
                    f,
                    "头部输出增益 ({head_q7_8}) 与标签增益 ({tag_q7_8}) 叠加后超出 i16 范围"
                )
            }
            Self::InvalidGranuleBeforePreSkip { granule, pre_skip } => {
                write!(f, "颗粒位置 {granule} 小于 pre-skip 补偿值 {pre_skip}")
            }
            Self::InvalidTimestamp { reason } => {
                write!(f, "时间戳无效：{reason}")
            }
            Self::NonMonotonicGranule {
                page_seq,
                previous,
                current,
            } => {
                write!(
                    f,
                    "Ogg 页面序号 {page_seq} 的颗粒位置倒退：前值 {previous}，当前值 {current}"
                )
            }
            Self::DuplicatePageSequence { page_seq } => {
                write!(f, "Ogg 页面序号重复：{page_seq}")
            }
            Self::EmptySeekIndex => write!(f, "Ogg 寻道索引为空，无法执行精确寻道"),
            Self::InvalidPacketLength { packet_samples } => {
                write!(f, "数据包采样数无效：{packet_samples}，必须大于 0")
            }
            Self::EndGranuleBeforePacketStart {
                packet_start,
                end_granule,
            } => {
                write!(
                    f,
                    "结束颗粒位置 {end_granule} 早于数据包起始位置 {packet_start}"
                )
            }
            Self::NegativeDuration {
                first_granule,
                final_granule,
            } => {
                write!(
                    f,
                    "末页颗粒位置 {final_granule} 小于首页颗粒位置 {first_granule}"
                )
            }
            Self::NonFiniteSample { index } => {
                write!(f, "音频缓冲区第 {index} 个采样值不是有限浮点数")
            }
        }
    }
}

impl std::error::Error for OpusOggError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMappingTable {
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
    pub channel_mapping_family: u8,
    pub mapping_table: Option<ChannelMappingTable>,
}

impl OpusHead {
    pub fn parse(bytes: &[u8]) -> Result<Self, OpusOggError> {
        if bytes.len() < OPUS_MIN_HEADER_LEN {
            return Err(OpusOggError::HeaderTooShort {
                actual: bytes.len(),
                minimum: OPUS_MIN_HEADER_LEN,
            });
        }
        if &bytes[0..8] != OPUS_HEAD_MAGIC {
            return Err(OpusOggError::InvalidMagic);
        }
        let version = bytes[8];
        if (version & OPUS_VERSION_MASK) != 0 {
            return Err(OpusOggError::UnsupportedVersion { version });
        }
        let channel_count = bytes[9];
        if channel_count == 0 {
            return Err(OpusOggError::InvalidChannelCount {
                channels: channel_count,
            });
        }
        let pre_skip = u16::from_le_bytes([bytes[10], bytes[11]]);
        let input_sample_rate = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        let output_gain_q7_8 = i16::from_le_bytes([bytes[16], bytes[17]]);
        let channel_mapping_family = bytes[18];

        let mapping_table = if channel_mapping_family == 0 {
            if channel_count > 2 {
                return Err(OpusOggError::UnsupportedMappingFamily {
                    family: channel_mapping_family,
                    channels: channel_count,
                });
            }
            None
        } else {
            let expected = OPUS_MAPPING_HEADER_LEN.saturating_add(usize::from(channel_count));
            if bytes.len() < expected {
                return Err(OpusOggError::MappingTableTooShort {
                    actual: bytes.len(),
                    expected,
                });
            }
            let stream_count = bytes[19];
            let coupled_count = bytes[20];
            if stream_count == 0
                || coupled_count > stream_count
                || u16::from(stream_count) + u16::from(coupled_count) > u16::from(OPUS_MAX_CHANNELS)
            {
                return Err(OpusOggError::InvalidStreamCounts {
                    streams: stream_count,
                    coupled: coupled_count,
                    channels: channel_count,
                });
            }
            let max_index = stream_count.saturating_add(coupled_count);
            let mapping = bytes[21..expected].to_vec();
            for &idx in &mapping {
                if idx != 255 && idx >= max_index {
                    return Err(OpusOggError::InvalidChannelMappingIndex {
                        index: idx,
                        limit: max_index,
                    });
                }
            }
            Some(ChannelMappingTable {
                stream_count,
                coupled_count,
                mapping,
            })
        };

        Ok(Self {
            version,
            channel_count,
            pre_skip,
            input_sample_rate,
            output_gain_q7_8,
            channel_mapping_family,
            mapping_table,
        })
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, OpusOggError> {
        if (self.version & OPUS_VERSION_MASK) != 0 {
            return Err(OpusOggError::UnsupportedVersion {
                version: self.version,
            });
        }
        if self.channel_count == 0 {
            return Err(OpusOggError::InvalidChannelCount {
                channels: self.channel_count,
            });
        }
        let mut out = Vec::with_capacity(OPUS_MIN_HEADER_LEN + usize::from(self.channel_count) + 2);
        out.extend_from_slice(OPUS_HEAD_MAGIC);
        out.push(self.version);
        out.push(self.channel_count);
        out.extend_from_slice(&self.pre_skip.to_le_bytes());
        out.extend_from_slice(&self.input_sample_rate.to_le_bytes());
        out.extend_from_slice(&self.output_gain_q7_8.to_le_bytes());
        out.push(self.channel_mapping_family);

        if self.channel_mapping_family == 0 {
            if self.channel_count > 2 {
                return Err(OpusOggError::UnsupportedMappingFamily {
                    family: self.channel_mapping_family,
                    channels: self.channel_count,
                });
            }
        } else {
            let table = self
                .mapping_table
                .as_ref()
                .ok_or(OpusOggError::MappingTableTooShort {
                    actual: out.len(),
                    expected: OPUS_MAPPING_HEADER_LEN + usize::from(self.channel_count),
                })?;
            if table.mapping.len() != usize::from(self.channel_count) {
                return Err(OpusOggError::MappingTableTooShort {
                    actual: OPUS_MAPPING_HEADER_LEN + table.mapping.len(),
                    expected: OPUS_MAPPING_HEADER_LEN + usize::from(self.channel_count),
                });
            }
            if table.stream_count == 0 || table.coupled_count > table.stream_count {
                return Err(OpusOggError::InvalidStreamCounts {
                    streams: table.stream_count,
                    coupled: table.coupled_count,
                    channels: self.channel_count,
                });
            }
            let max_index = table.stream_count.saturating_add(table.coupled_count);
            for &idx in &table.mapping {
                if idx != 255 && idx >= max_index {
                    return Err(OpusOggError::InvalidChannelMappingIndex {
                        index: idx,
                        limit: max_index,
                    });
                }
            }
            out.push(table.stream_count);
            out.push(table.coupled_count);
            out.extend_from_slice(&table.mapping);
        }

        Ok(out)
    }

    pub fn output_gain_db(&self) -> f64 {
        q7_8_to_db(self.output_gain_q7_8)
    }

    pub fn output_gain_linear(&self) -> f64 {
        q7_8_to_linear(self.output_gain_q7_8)
    }
}

pub fn q7_8_to_db(value_q7_8: i16) -> f64 {
    f64::from(value_q7_8) / OPUS_Q7_8_SCALE
}

pub fn db_to_q7_8(value_db: f64) -> Result<i16, OpusOggError> {
    if !value_db.is_finite() {
        return Err(OpusOggError::NonFiniteGain {
            label: String::from("目标 dB"),
        });
    }
    let scaled = (value_db * OPUS_Q7_8_SCALE).round();
    if scaled < f64::from(i16::MIN) || scaled > f64::from(i16::MAX) {
        return Err(OpusOggError::GainOutOfRange {
            value_db: format!("{value_db:.4}"),
        });
    }
    Ok(scaled as i16)
}

pub fn q7_8_to_linear(value_q7_8: i16) -> f64 {
    let db = q7_8_to_db(value_q7_8);
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_q7_8(linear: f64) -> Result<i16, OpusOggError> {
    if !linear.is_finite() || linear <= 0.0 {
        return Err(OpusOggError::NonFiniteGain {
            label: String::from("线性幅度"),
        });
    }
    db_to_q7_8(20.0 * linear.log10())
}

pub fn combine_q7_8_gains(
    head_q7_8: i16,
    r128_tag_q7_8: i16,
    saturate: bool,
) -> Result<i16, OpusOggError> {
    let sum = i32::from(head_q7_8) + i32::from(r128_tag_q7_8);
    if saturate {
        Ok(sum.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16)
    } else if sum < i32::from(i16::MIN) || sum > i32::from(i16::MAX) {
        Err(OpusOggError::GainOverflow {
            head_q7_8,
            tag_q7_8: r128_tag_q7_8,
        })
    } else {
        Ok(sum as i16)
    }
}

pub fn apply_q7_8_gain_f32(
    samples: &mut [f32],
    gain_q7_8: i16,
    hard_limit: bool,
) -> Result<(), OpusOggError> {
    let linear = q7_8_to_linear(gain_q7_8) as f32;
    for (idx, sample) in samples.iter_mut().enumerate() {
        if !sample.is_finite() {
            return Err(OpusOggError::NonFiniteSample { index: idx });
        }
        let scaled = *sample * linear;
        *sample = if hard_limit {
            scaled.clamp(-1.0, 1.0)
        } else {
            scaled
        };
    }
    Ok(())
}

pub fn pre_skip_samples_for_rate(
    pre_skip_48k: u16,
    target_sample_rate: u32,
) -> Result<u64, OpusOggError> {
    if target_sample_rate == 0 {
        return Err(OpusOggError::InvalidSampleRate {
            sample_rate: target_sample_rate,
        });
    }
    let numerator = u128::from(pre_skip_48k) * u128::from(target_sample_rate);
    let denom = u128::from(OPUS_BASE_SAMPLE_RATE);
    let rounded = (numerator + (denom / 2)) / denom;
    Ok(rounded as u64)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreSkipTrimmer {
    remaining_pre_skip: u64,
    total_pre_skip: u64,
    emitted_samples: u64,
}

impl PreSkipTrimmer {
    pub fn new(pre_skip_48k: u16, target_sample_rate: u32) -> Result<Self, OpusOggError> {
        let scaled = pre_skip_samples_for_rate(pre_skip_48k, target_sample_rate)?;
        Ok(Self {
            remaining_pre_skip: scaled,
            total_pre_skip: scaled,
            emitted_samples: 0,
        })
    }

    pub fn remaining(&self) -> u64 {
        self.remaining_pre_skip
    }

    pub fn total_pre_skip(&self) -> u64 {
        self.total_pre_skip
    }

    pub fn emitted(&self) -> u64 {
        self.emitted_samples
    }

    pub fn trim_range(&mut self, packet_samples: u64) -> Result<(u64, u64), OpusOggError> {
        if packet_samples == 0 {
            return Err(OpusOggError::InvalidPacketLength { packet_samples });
        }
        if self.remaining_pre_skip >= packet_samples {
            self.remaining_pre_skip -= packet_samples;
            return Ok((packet_samples, 0));
        }
        let skip = self.remaining_pre_skip;
        let emit = packet_samples - skip;
        self.remaining_pre_skip = 0;
        self.emitted_samples = self.emitted_samples.saturating_add(emit);
        Ok((skip, emit))
    }

    pub fn reset(&mut self) {
        self.remaining_pre_skip = self.total_pre_skip;
        self.emitted_samples = 0;
    }
}

pub fn trim_eos_packet_samples(
    packet_start_granule: u64,
    packet_samples_48k: u64,
    eos_granule: u64,
) -> Result<u64, OpusOggError> {
    if packet_samples_48k == 0 {
        return Err(OpusOggError::InvalidPacketLength {
            packet_samples: packet_samples_48k,
        });
    }
    if eos_granule < packet_start_granule {
        return Err(OpusOggError::EndGranuleBeforePacketStart {
            packet_start: packet_start_granule,
            end_granule: eos_granule,
        });
    }
    let available = eos_granule - packet_start_granule;
    Ok(available.min(packet_samples_48k))
}

pub fn pcm_frame_48k_to_granule(pcm_frame_48k: u64, pre_skip: u16) -> u64 {
    pcm_frame_48k.saturating_add(u64::from(pre_skip))
}

pub fn granule_to_pcm_frame_48k(granule: u64, pre_skip: u16) -> Result<u64, OpusOggError> {
    let offset = u64::from(pre_skip);
    if granule < offset {
        return Err(OpusOggError::InvalidGranuleBeforePreSkip { granule, pre_skip });
    }
    Ok(granule - offset)
}

pub fn seconds_to_pcm_frame_48k(seconds: f64) -> Result<u64, OpusOggError> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(OpusOggError::InvalidTimestamp {
            reason: String::from("时间秒数必须是非负有限数"),
        });
    }
    let frames = (seconds * OPUS_BASE_SAMPLE_RATE as f64).round();
    if frames > u64::MAX as f64 {
        return Err(OpusOggError::InvalidTimestamp {
            reason: String::from("时间秒数换算采样帧超出 u64 上限"),
        });
    }
    Ok(frames as u64)
}

pub fn pcm_frame_48k_to_seconds(pcm_frame_48k: u64) -> f64 {
    pcm_frame_48k as f64 / OPUS_BASE_SAMPLE_RATE as f64
}

pub fn total_duration_samples_48k(
    first_granule: u64,
    final_granule: u64,
    pre_skip: u16,
) -> Result<u64, OpusOggError> {
    if final_granule < first_granule {
        return Err(OpusOggError::NegativeDuration {
            first_granule,
            final_granule,
        });
    }
    let start_pcm = granule_to_pcm_frame_48k(first_granule.max(u64::from(pre_skip)), pre_skip)?;
    let end_pcm = granule_to_pcm_frame_48k(final_granule, pre_skip)?;
    Ok(end_pcm.saturating_sub(start_pcm))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggPageAnchor {
    pub page_seq: u32,
    pub byte_offset: u64,
    pub granule_position: u64,
    pub is_bos: bool,
    pub is_eos: bool,
    pub is_continued: bool,
    pub completed_packets: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeekPlan {
    pub target_pcm_frame_48k: u64,
    pub target_granule: u64,
    pub pre_roll_granule: u64,
    pub anchor_page_seq: u32,
    pub anchor_byte_offset: u64,
    pub anchor_granule: u64,
    pub discard_samples_48k: u64,
    pub used_pre_skip_fallback: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GranuleSeekIndex {
    pre_skip: u16,
    pre_roll_samples: u64,
    pages_by_granule: BTreeMap<u64, OggPageAnchor>,
    seen_sequences: BTreeSet<u32>,
    last_valid_granule: Option<u64>,
    eos_granule: Option<u64>,
}

impl GranuleSeekIndex {
    pub fn new(pre_skip: u16) -> Self {
        Self {
            pre_skip,
            pre_roll_samples: OPUS_DEFAULT_PRE_ROLL_SAMPLES,
            pages_by_granule: BTreeMap::new(),
            seen_sequences: BTreeSet::new(),
            last_valid_granule: None,
            eos_granule: None,
        }
    }

    pub fn with_pre_roll(pre_skip: u16, pre_roll_samples: u64) -> Self {
        Self {
            pre_skip,
            pre_roll_samples,
            pages_by_granule: BTreeMap::new(),
            seen_sequences: BTreeSet::new(),
            last_valid_granule: None,
            eos_granule: None,
        }
    }

    pub fn insert_page(&mut self, page: OggPageAnchor) -> Result<(), OpusOggError> {
        if !self.seen_sequences.insert(page.page_seq) {
            return Err(OpusOggError::DuplicatePageSequence {
                page_seq: page.page_seq,
            });
        }
        if page.granule_position == OPUS_SENTINEL_GRANULE || page.completed_packets == 0 {
            return Ok(());
        }
        if let Some(prev) = self.last_valid_granule
            && page.granule_position < prev
        {
            return Err(OpusOggError::NonMonotonicGranule {
                page_seq: page.page_seq,
                previous: prev,
                current: page.granule_position,
            });
        }
        self.last_valid_granule = Some(page.granule_position);
        if page.is_eos {
            self.eos_granule = Some(page.granule_position);
        }
        self.pages_by_granule
            .entry(page.granule_position)
            .or_insert(page);
        Ok(())
    }

    pub fn page_count(&self) -> usize {
        self.pages_by_granule.len()
    }

    pub fn eos_granule(&self) -> Option<u64> {
        self.eos_granule
    }

    pub fn plan_seek(&self, target_pcm_frame_48k: u64) -> Result<SeekPlan, OpusOggError> {
        let (&first_granule, first_anchor) = self
            .pages_by_granule
            .first_key_value()
            .ok_or(OpusOggError::EmptySeekIndex)?;

        let raw_target_granule = pcm_frame_48k_to_granule(target_pcm_frame_48k, self.pre_skip);
        let target_granule = match self.eos_granule {
            Some(eos) => raw_target_granule.min(eos),
            None => raw_target_granule,
        };
        let pre_roll_granule = target_granule.saturating_sub(self.pre_roll_samples);

        if let Some((_, anchor)) = self.pages_by_granule.range(..=pre_roll_granule).next_back() {
            let discard = target_granule.saturating_sub(anchor.granule_position);
            Ok(SeekPlan {
                target_pcm_frame_48k: target_pcm_frame_48k,
                target_granule,
                pre_roll_granule,
                anchor_page_seq: anchor.page_seq,
                anchor_byte_offset: anchor.byte_offset,
                anchor_granule: anchor.granule_position,
                discard_samples_48k: discard,
                used_pre_skip_fallback: false,
            })
        } else {
            let discard = target_granule.saturating_sub(first_granule);
            Ok(SeekPlan {
                target_pcm_frame_48k,
                target_granule,
                pre_roll_granule,
                anchor_page_seq: first_anchor.page_seq,
                anchor_byte_offset: first_anchor.byte_offset,
                anchor_granule: first_anchor.granule_position,
                discard_samples_48k: discard,
                used_pre_skip_fallback: true,
            })
        }
    }

    pub fn plan_seek_seconds(&self, seconds: f64) -> Result<SeekPlan, OpusOggError> {
        let pcm_frame = seconds_to_pcm_frame_48k(seconds)?;
        self.plan_seek(pcm_frame)
    }

    pub fn diagnostic_summary(&self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        out.insert(String::from("pre_skip"), self.pre_skip.to_string());
        out.insert(
            String::from("pre_roll_samples"),
            self.pre_roll_samples.to_string(),
        );
        out.insert(
            String::from("indexed_pages"),
            self.pages_by_granule.len().to_string(),
        );
        if let Some(eos) = self.eos_granule {
            out.insert(String::from("eos_granule"), eos.to_string());
        }
        out
    }
}

#[cfg(test)]
mod tests;
