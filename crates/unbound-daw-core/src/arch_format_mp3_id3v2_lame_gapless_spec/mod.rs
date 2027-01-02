use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_DECODER_DELAY_SAMPLES: u32 = 529;
const MAX_DELAY_OR_PADDING_12BIT: u16 = 0x0FFF;
const MPEG1_SAMPLES_PER_FRAME: u64 = 1152;
const MPEG2_SAMPLES_PER_FRAME: u64 = 576;
const ID3_TAG_BYTES: [u8; 3] = *b"ID3";
const XING_TAG_BYTES: [u8; 4] = *b"Xing";
const INFO_TAG_BYTES: [u8; 4] = *b"Info";
const LAME_TAG_BYTES: [u8; 4] = *b"LAME";
const ID3_HEADER_LEN: usize = 10;
const ID3_FOOTER_LEN: usize = 10;
const ID3_FLAG_FOOTER_PRESENT: u8 = 0x10;
const XING_FLAG_FRAMES: u32 = 0x0001;
const XING_FLAG_BYTES: u32 = 0x0002;
const XING_FLAG_TOC: u32 = 0x0004;
const XING_FLAG_QUALITY: u32 = 0x0008;
const XING_TOC_LEN: usize = 100;
const LAME_HEADER_MIN_LEN: usize = 24;
const LAME_ENCODER_TAG_LEN: usize = 9;
const LAME_DELAY_OFFSET_FROM_TAG: usize = 21;
const MAX_CROSSFADE_SAMPLES: u64 = 48_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MpegAudioVersion {
    Mpeg1,
    Mpeg2,
    Mpeg25,
}

impl MpegAudioVersion {
    pub fn samples_per_frame(self) -> u64 {
        match self {
            Self::Mpeg1 => MPEG1_SAMPLES_PER_FRAME,
            Self::Mpeg2 | Self::Mpeg25 => MPEG2_SAMPLES_PER_FRAME,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum XingHeaderKind {
    XingVbr,
    InfoCbr,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GaplessTrimError {
    InvalidId3v2Header {
        reason: &'static str,
    },
    InvalidSyncsafeInteger {
        offset: usize,
    },
    BufferTooShort {
        actual: usize,
        required: usize,
    },
    MissingXingOrInfoTag,
    MissingLameTag,
    InvalidLameDelayField {
        value: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channels: usize,
    },
    EmptyFrameStream,
    TrimExceedsTotalSamples {
        total_samples: u64,
        head_trim: u64,
        tail_trim: u64,
    },
    LoopRangeInvalid {
        loop_start: u64,
        loop_end: u64,
        valid_samples: u64,
    },
    CrossfadeTooLong {
        crossfade_samples: u64,
        loop_length: u64,
    },
    ChannelFrameMismatch {
        raw_len: usize,
        channels: usize,
    },
}

impl fmt::Display for GaplessTrimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId3v2Header { reason } => {
                write!(f, "无效的 ID3v2 标签头：{reason}")
            }
            Self::InvalidSyncsafeInteger { offset } => {
                write!(f, "偏移 {offset} 处的 ID3v2 同步安全整数最高位非零")
            }
            Self::BufferTooShort { actual, required } => {
                write!(
                    f,
                    "输入缓冲区长度不足：实际 {actual} 字节，至少需要 {required} 字节"
                )
            }
            Self::MissingXingOrInfoTag => {
                write!(f, "未检测到 Xing 或 Info 帧头标识")
            }
            Self::MissingLameTag => {
                write!(f, "未检测到 LAME 扩展信息标签")
            }
            Self::InvalidLameDelayField { value } => {
                write!(f, "LAME 延迟或填充字段超出 12 位取值范围：{value}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "无效的采样率：{sample_rate_hz} Hz")
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "无效的声道数：{channels}")
            }
            Self::EmptyFrameStream => {
                write!(f, "音频帧数量为零，无法构建无缝循环裁切方案")
            }
            Self::TrimExceedsTotalSamples {
                total_samples,
                head_trim,
                tail_trim,
            } => {
                write!(
                    f,
                    "裁切采样数超出总长度：总计 {total_samples}，头部裁切 {head_trim}，尾部裁切 {tail_trim}"
                )
            }
            Self::LoopRangeInvalid {
                loop_start,
                loop_end,
                valid_samples,
            } => {
                write!(
                    f,
                    "无缝循环区间非法：起点 {loop_start}，终点 {loop_end}，有效总采样数 {valid_samples}"
                )
            }
            Self::CrossfadeTooLong {
                crossfade_samples,
                loop_length,
            } => {
                write!(
                    f,
                    "交叉淡化长度 {crossfade_samples} 超过允许上限或循环区间长度 {loop_length}"
                )
            }
            Self::ChannelFrameMismatch { raw_len, channels } => {
                write!(
                    f,
                    "交错 PCM 采样总数 {raw_len} 无法被声道数 {channels} 整除"
                )
            }
        }
    }
}

impl std::error::Error for GaplessTrimError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Id3v2SkipResult {
    pub tag_version_major: u8,
    pub tag_version_minor: u8,
    pub header_flags: u8,
    pub body_size: usize,
    pub has_footer: bool,
    pub audio_offset: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LameGaplessMetadata {
    pub header_kind: XingHeaderKind,
    pub mpeg_version: MpegAudioVersion,
    pub sample_rate_hz: u32,
    pub total_frames: u32,
    pub total_bytes: u32,
    pub encoder_short_name: String,
    pub encoder_delay_samples: u16,
    pub encoder_padding_samples: u16,
    pub decoder_delay_samples: u32,
    pub total_encoded_samples: u64,
    pub valid_audio_samples: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GaplessTrimPlan {
    pub head_trim_samples: u64,
    pub tail_trim_samples: u64,
    pub raw_total_samples: u64,
    pub valid_start_sample: u64,
    pub valid_end_sample: u64,
    pub valid_length_samples: u64,
    pub sample_rate_hz: u32,
    pub duration_seconds: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoopBoundaryPlan {
    pub loop_start_sample: u64,
    pub loop_end_sample: u64,
    pub loop_length_samples: u64,
    pub crossfade_samples: u64,
    pub head_fade_start: u64,
    pub tail_fade_start: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrimBatchSummary {
    pub entries: BTreeMap<String, GaplessTrimPlan>,
    pub unique_sample_rates: BTreeSet<u32>,
    pub total_valid_samples: u64,
    pub total_trimmed_samples: u64,
}

pub fn decode_id3v2_syncsafe_u32(bytes: [u8; 4], offset: usize) -> Result<u32, GaplessTrimError> {
    for (idx, b) in bytes.iter().enumerate() {
        if (b & 0x80) != 0 {
            return Err(GaplessTrimError::InvalidSyncsafeInteger {
                offset: offset.saturating_add(idx),
            });
        }
    }
    let v = (u32::from(bytes[0]) << 21)
        | (u32::from(bytes[1]) << 14)
        | (u32::from(bytes[2]) << 7)
        | u32::from(bytes[3]);
    Ok(v)
}

pub fn parse_id3v2_offset(data: &[u8]) -> Result<Id3v2SkipResult, GaplessTrimError> {
    if data.len() < 3 || data[0..3] != ID3_TAG_BYTES {
        return Ok(Id3v2SkipResult {
            tag_version_major: 0,
            tag_version_minor: 0,
            header_flags: 0,
            body_size: 0,
            has_footer: false,
            audio_offset: 0,
        });
    }
    if data.len() < ID3_HEADER_LEN {
        return Err(GaplessTrimError::BufferTooShort {
            actual: data.len(),
            required: ID3_HEADER_LEN,
        });
    }
    let major = data[3];
    let minor = data[4];
    if major == 0xFF || minor == 0xFF {
        return Err(GaplessTrimError::InvalidId3v2Header {
            reason: "版本号字节不得为 0xFF",
        });
    }
    let flags = data[5];
    let size_bytes = [data[6], data[7], data[8], data[9]];
    let body_size = decode_id3v2_syncsafe_u32(size_bytes, 6)? as usize;
    let has_footer = (flags & ID3_FLAG_FOOTER_PRESENT) != 0;
    let footer_len = if has_footer { ID3_FOOTER_LEN } else { 0 };
    let audio_offset = ID3_HEADER_LEN
        .saturating_add(body_size)
        .saturating_add(footer_len);
    if audio_offset > data.len() {
        return Err(GaplessTrimError::BufferTooShort {
            actual: data.len(),
            required: audio_offset,
        });
    }
    Ok(Id3v2SkipResult {
        tag_version_major: major,
        tag_version_minor: minor,
        header_flags: flags,
        body_size,
        has_footer,
        audio_offset,
    })
}

pub fn encode_lame_delay_padding(delay: u16, padding: u16) -> Result<[u8; 3], GaplessTrimError> {
    if delay > MAX_DELAY_OR_PADDING_12BIT {
        return Err(GaplessTrimError::InvalidLameDelayField {
            value: u32::from(delay),
        });
    }
    if padding > MAX_DELAY_OR_PADDING_12BIT {
        return Err(GaplessTrimError::InvalidLameDelayField {
            value: u32::from(padding),
        });
    }
    let b0 = ((delay >> 4) & 0xFF) as u8;
    let b1 = (((delay & 0x0F) << 4) | ((padding >> 8) & 0x0F)) as u8;
    let b2 = (padding & 0xFF) as u8;
    Ok([b0, b1, b2])
}

pub fn decode_lame_delay_padding(packed: [u8; 3]) -> (u16, u16) {
    let delay = (u16::from(packed[0]) << 4) | (u16::from(packed[1]) >> 4);
    let padding = (u16::from(packed[1] & 0x0F) << 8) | u16::from(packed[2]);
    (delay, padding)
}

fn read_be_u32(slice: &[u8], offset: usize) -> Result<u32, GaplessTrimError> {
    let end = offset.saturating_add(4);
    if end > slice.len() {
        return Err(GaplessTrimError::BufferTooShort {
            actual: slice.len(),
            required: end,
        });
    }
    Ok(u32::from_be_bytes([
        slice[offset],
        slice[offset + 1],
        slice[offset + 2],
        slice[offset + 3],
    ]))
}

pub fn parse_xing_lame_gapless_header(
    data: &[u8],
    mpeg_version: MpegAudioVersion,
    sample_rate_hz: u32,
    include_decoder_delay: bool,
) -> Result<LameGaplessMetadata, GaplessTrimError> {
    if sample_rate_hz == 0 {
        return Err(GaplessTrimError::InvalidSampleRate { sample_rate_hz });
    }
    let skip = parse_id3v2_offset(data)?;
    let body = &data[skip.audio_offset..];
    if body.len() < 8 {
        return Err(GaplessTrimError::BufferTooShort {
            actual: body.len(),
            required: 8,
        });
    }

    let mut found_tag: Option<(usize, XingHeaderKind)> = None;
    let mut i = 0usize;
    while i.saturating_add(4) <= body.len() {
        let tag = &body[i..i + 4];
        if tag == XING_TAG_BYTES {
            found_tag = Some((i, XingHeaderKind::XingVbr));
            break;
        }
        if tag == INFO_TAG_BYTES {
            found_tag = Some((i, XingHeaderKind::InfoCbr));
            break;
        }
        i += 1;
    }

    let (tag_pos, header_kind) = match found_tag {
        Some(val) => val,
        None => return Err(GaplessTrimError::MissingXingOrInfoTag),
    };

    let mut cursor = tag_pos.saturating_add(4);
    let flags = read_be_u32(body, cursor)?;
    cursor = cursor.saturating_add(4);

    let total_frames = if (flags & XING_FLAG_FRAMES) != 0 {
        let frames = read_be_u32(body, cursor)?;
        cursor = cursor.saturating_add(4);
        frames
    } else {
        0
    };

    let total_bytes = if (flags & XING_FLAG_BYTES) != 0 {
        let bytes = read_be_u32(body, cursor)?;
        cursor = cursor.saturating_add(4);
        bytes
    } else {
        0
    };

    if (flags & XING_FLAG_TOC) != 0 {
        let toc_end = cursor.saturating_add(XING_TOC_LEN);
        if toc_end > body.len() {
            return Err(GaplessTrimError::BufferTooShort {
                actual: body.len(),
                required: toc_end,
            });
        }
        cursor = toc_end;
    }

    if (flags & XING_FLAG_QUALITY) != 0 {
        let q_end = cursor.saturating_add(4);
        if q_end > body.len() {
            return Err(GaplessTrimError::BufferTooShort {
                actual: body.len(),
                required: q_end,
            });
        }
        cursor = q_end;
    }

    let lame_end = cursor.saturating_add(LAME_HEADER_MIN_LEN);
    if lame_end > body.len() {
        return Err(GaplessTrimError::BufferTooShort {
            actual: body.len(),
            required: lame_end,
        });
    }
    if body[cursor..cursor + 4] != LAME_TAG_BYTES {
        return Err(GaplessTrimError::MissingLameTag);
    }

    let name_slice = &body[cursor..cursor + LAME_ENCODER_TAG_LEN];
    let encoder_short_name = String::from_utf8_lossy(name_slice)
        .trim_end_matches('\0')
        .trim()
        .to_string();

    let packed_offset = cursor.saturating_add(LAME_DELAY_OFFSET_FROM_TAG);
    let packed = [
        body[packed_offset],
        body[packed_offset + 1],
        body[packed_offset + 2],
    ];
    let (encoder_delay_samples, encoder_padding_samples) = decode_lame_delay_padding(packed);

    if total_frames == 0 {
        return Err(GaplessTrimError::EmptyFrameStream);
    }

    let decoder_delay_samples = if include_decoder_delay {
        DEFAULT_DECODER_DELAY_SAMPLES
    } else {
        0
    };
    let total_encoded_samples =
        u64::from(total_frames).saturating_mul(mpeg_version.samples_per_frame());
    let head_trim =
        u64::from(encoder_delay_samples).saturating_add(u64::from(decoder_delay_samples));
    let tail_trim = u64::from(encoder_padding_samples);

    if head_trim.saturating_add(tail_trim) >= total_encoded_samples {
        return Err(GaplessTrimError::TrimExceedsTotalSamples {
            total_samples: total_encoded_samples,
            head_trim,
            tail_trim,
        });
    }

    let valid_audio_samples = total_encoded_samples
        .saturating_sub(head_trim)
        .saturating_sub(tail_trim);

    Ok(LameGaplessMetadata {
        header_kind,
        mpeg_version,
        sample_rate_hz,
        total_frames,
        total_bytes,
        encoder_short_name,
        encoder_delay_samples,
        encoder_padding_samples,
        decoder_delay_samples,
        total_encoded_samples,
        valid_audio_samples,
    })
}

pub fn build_gapless_trim_plan(
    meta: &LameGaplessMetadata,
    include_decoder_delay: bool,
) -> Result<GaplessTrimPlan, GaplessTrimError> {
    if meta.sample_rate_hz == 0 {
        return Err(GaplessTrimError::InvalidSampleRate {
            sample_rate_hz: meta.sample_rate_hz,
        });
    }
    if meta.total_frames == 0 || meta.total_encoded_samples == 0 {
        return Err(GaplessTrimError::EmptyFrameStream);
    }
    let decoder_delay = if include_decoder_delay {
        u64::from(DEFAULT_DECODER_DELAY_SAMPLES)
    } else {
        0
    };
    let head_trim_samples = u64::from(meta.encoder_delay_samples).saturating_add(decoder_delay);
    let tail_trim_samples = u64::from(meta.encoder_padding_samples);
    let combined = head_trim_samples.saturating_add(tail_trim_samples);
    if combined >= meta.total_encoded_samples {
        return Err(GaplessTrimError::TrimExceedsTotalSamples {
            total_samples: meta.total_encoded_samples,
            head_trim: head_trim_samples,
            tail_trim: tail_trim_samples,
        });
    }
    let valid_start_sample = head_trim_samples;
    let valid_end_sample = meta.total_encoded_samples.saturating_sub(tail_trim_samples);
    let valid_length_samples = valid_end_sample.saturating_sub(valid_start_sample);
    let duration_seconds = valid_length_samples as f64 / f64::from(meta.sample_rate_hz);

    Ok(GaplessTrimPlan {
        head_trim_samples,
        tail_trim_samples,
        raw_total_samples: meta.total_encoded_samples,
        valid_start_sample,
        valid_end_sample,
        valid_length_samples,
        sample_rate_hz: meta.sample_rate_hz,
        duration_seconds,
    })
}

pub fn compute_loop_boundary_plan(
    trim: &GaplessTrimPlan,
    requested_loop_start: Option<u64>,
    requested_loop_end: Option<u64>,
    crossfade_samples: u64,
) -> Result<LoopBoundaryPlan, GaplessTrimError> {
    let loop_start_sample = requested_loop_start.unwrap_or(0);
    let loop_end_sample = requested_loop_end.unwrap_or(trim.valid_length_samples);
    if loop_start_sample >= loop_end_sample || loop_end_sample > trim.valid_length_samples {
        return Err(GaplessTrimError::LoopRangeInvalid {
            loop_start: loop_start_sample,
            loop_end: loop_end_sample,
            valid_samples: trim.valid_length_samples,
        });
    }
    let loop_length_samples = loop_end_sample.saturating_sub(loop_start_sample);
    if crossfade_samples > MAX_CROSSFADE_SAMPLES
        || crossfade_samples.saturating_mul(2) > loop_length_samples
    {
        return Err(GaplessTrimError::CrossfadeTooLong {
            crossfade_samples,
            loop_length: loop_length_samples,
        });
    }
    let head_fade_start = loop_start_sample;
    let tail_fade_start = loop_end_sample.saturating_sub(crossfade_samples);
    Ok(LoopBoundaryPlan {
        loop_start_sample,
        loop_end_sample,
        loop_length_samples,
        crossfade_samples,
        head_fade_start,
        tail_fade_start,
    })
}

pub fn trim_pcm_frames_to_gapless(
    raw_frames: &[f32],
    channels: usize,
    plan: &GaplessTrimPlan,
) -> Result<Vec<f32>, GaplessTrimError> {
    if channels == 0 {
        return Err(GaplessTrimError::InvalidChannelCount { channels });
    }
    if raw_frames.len() % channels != 0 {
        return Err(GaplessTrimError::ChannelFrameMismatch {
            raw_len: raw_frames.len(),
            channels,
        });
    }
    let total_frames = (raw_frames.len() / channels) as u64;
    if plan.valid_end_sample > total_frames || plan.valid_start_sample >= plan.valid_end_sample {
        return Err(GaplessTrimError::TrimExceedsTotalSamples {
            total_samples: total_frames,
            head_trim: plan.head_trim_samples,
            tail_trim: plan.tail_trim_samples,
        });
    }
    let start_idx = (plan.valid_start_sample as usize).saturating_mul(channels);
    let end_idx = (plan.valid_end_sample as usize).saturating_mul(channels);
    Ok(raw_frames[start_idx..end_idx].to_vec())
}

pub fn slice_gapless_loop_window(
    valid_frames: &[f32],
    channels: usize,
    loop_plan: &LoopBoundaryPlan,
    start_cursor: u64,
    frame_count: usize,
) -> Result<Vec<f32>, GaplessTrimError> {
    if channels == 0 {
        return Err(GaplessTrimError::InvalidChannelCount { channels });
    }
    if valid_frames.len() % channels != 0 {
        return Err(GaplessTrimError::ChannelFrameMismatch {
            raw_len: valid_frames.len(),
            channels,
        });
    }
    let total_frames = (valid_frames.len() / channels) as u64;
    if loop_plan.loop_end_sample > total_frames || loop_plan.loop_length_samples == 0 {
        return Err(GaplessTrimError::LoopRangeInvalid {
            loop_start: loop_plan.loop_start_sample,
            loop_end: loop_plan.loop_end_sample,
            valid_samples: total_frames,
        });
    }
    let mut out = Vec::with_capacity(frame_count.saturating_mul(channels));
    let mut offset = start_cursor % loop_plan.loop_length_samples;
    for _ in 0..frame_count {
        let frame_pos = loop_plan.loop_start_sample.saturating_add(offset) as usize;
        let base_idx = frame_pos.saturating_mul(channels);
        let tail_dist = loop_plan.loop_end_sample.saturating_sub(frame_pos as u64);
        if loop_plan.crossfade_samples > 0 && tail_dist <= loop_plan.crossfade_samples {
            let fade_pos = loop_plan.crossfade_samples.saturating_sub(tail_dist);
            let alpha = fade_pos as f32 / loop_plan.crossfade_samples as f32;
            let head_pos = loop_plan.loop_start_sample.saturating_add(fade_pos) as usize;
            let head_base = head_pos.saturating_mul(channels);
            for ch in 0..channels {
                let s_tail = valid_frames[base_idx + ch];
                let s_head = valid_frames[head_base + ch];
                out.push(s_tail * (1.0 - alpha) + s_head * alpha);
            }
        } else {
            for ch in 0..channels {
                out.push(valid_frames[base_idx + ch]);
            }
        }
        offset = (offset + 1) % loop_plan.loop_length_samples;
    }
    Ok(out)
}

pub fn summarize_trim_batch(items: &BTreeMap<String, GaplessTrimPlan>) -> TrimBatchSummary {
    let mut entries = BTreeMap::new();
    let mut unique_sample_rates = BTreeSet::new();
    let mut total_valid_samples = 0u64;
    let mut total_trimmed_samples = 0u64;
    for (key, plan) in items {
        entries.insert(key.clone(), plan.clone());
        unique_sample_rates.insert(plan.sample_rate_hz);
        total_valid_samples = total_valid_samples.saturating_add(plan.valid_length_samples);
        let trimmed = plan
            .head_trim_samples
            .saturating_add(plan.tail_trim_samples);
        total_trimmed_samples = total_trimmed_samples.saturating_add(trimmed);
    }
    TrimBatchSummary {
        entries,
        unique_sample_rates,
        total_valid_samples,
        total_trimmed_samples,
    }
}

#[cfg(test)]
mod tests;
