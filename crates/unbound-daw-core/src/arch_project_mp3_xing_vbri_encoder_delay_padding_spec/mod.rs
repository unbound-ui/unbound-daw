use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_DECODER_DELAY_SAMPLES: u32 = 529;
const MAX_LAME_DELAY_OR_PADDING: u32 = 4095;
const VBRI_HEADER_OFFSET: usize = 36;
const VBRI_FIXED_LEN: usize = 26;
const XING_TOC_LEN: usize = 100;
const LAME_MIN_TAG_LEN: usize = 36;
const LAME_DELAY_PADDING_OFFSET: usize = 21;
const LAME_MUSIC_LEN_OFFSET: usize = 28;
const LAME_MUSIC_CRC_OFFSET: usize = 32;
const LAME_TAG_CRC_OFFSET: usize = 34;

const BITRATE_MPEG1_L3: [u32; 16] = [
    0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0,
];
const BITRATE_MPEG2_L3: [u32; 16] = [
    0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0,
];
const SAMPLE_RATE_MPEG1: [u32; 4] = [44100, 48000, 32000, 0];
const SAMPLE_RATE_MPEG2: [u32; 4] = [22050, 24000, 16000, 0];
const SAMPLE_RATE_MPEG25: [u32; 4] = [11025, 12000, 8000, 0];

const XING_FLAG_FRAMES: u32 = 0x0001;
const XING_FLAG_BYTES: u32 = 0x0002;
const XING_FLAG_TOC: u32 = 0x0004;
const XING_FLAG_QUALITY: u32 = 0x0008;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mp3VbrSpecError {
    FrameTooShort {
        actual: usize,
        required: usize,
    },
    InvalidFrameSync,
    InvalidMpegVersion {
        raw_bits: u8,
    },
    InvalidMpegLayer {
        raw_bits: u8,
    },
    InvalidBitrateIndex {
        index: u8,
    },
    InvalidSampleRateIndex {
        index: u8,
    },
    InvalidVbrTag {
        found: [u8; 4],
    },
    InvalidVbriVersion {
        version: u16,
    },
    InvalidVbriTable {
        entry_size: u16,
        entry_count: u16,
    },
    TruncatedPayload {
        field: &'static str,
        needed: usize,
        available: usize,
    },
    InvalidDelayValue {
        field: &'static str,
        value: u32,
        max_allowed: u32,
    },
    ZeroTotalFrames,
    ZeroSampleRate,
    TrimExceedsStream {
        total_samples: u64,
        leading_trim: u64,
        trailing_trim: u64,
    },
    SeekOutOfRange {
        target_sample: u64,
        max_sample: u64,
    },
    SeekFrameOutOfRange {
        target_frame: u32,
        total_frames: u32,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    DuplicateTrackRecord {
        track_id: String,
    },
    EmptyTrackId,
}

impl fmt::Display for Mp3VbrSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FrameTooShort { actual, required } => {
                write!(
                    f,
                    "帧数据过短：实际 {actual} 字节，至少需要 {required} 字节"
                )
            }
            Self::InvalidFrameSync => write!(f, "无效的 MPEG 帧同步字"),
            Self::InvalidMpegVersion { raw_bits } => {
                write!(f, "无效的 MPEG 版本编码：{raw_bits}")
            }
            Self::InvalidMpegLayer { raw_bits } => {
                write!(f, "不支持或无效的 MPEG 层编码：{raw_bits}")
            }
            Self::InvalidBitrateIndex { index } => {
                write!(f, "无效的比特率索引：{index}")
            }
            Self::InvalidSampleRateIndex { index } => {
                write!(f, "无效的采样率索引：{index}")
            }
            Self::InvalidVbrTag { found } => {
                write!(
                    f,
                    "无效的 VBR 帧头标记：{:02X} {:02X} {:02X} {:02X}",
                    found[0], found[1], found[2], found[3]
                )
            }
            Self::InvalidVbriVersion { version } => {
                write!(f, "不支持的 VBRI 版本号：{version}")
            }
            Self::InvalidVbriTable {
                entry_size,
                entry_count,
            } => {
                write!(
                    f,
                    "无效的 VBRI 寻址表参数：项大小 {entry_size} 字节，项数 {entry_count}"
                )
            }
            Self::TruncatedPayload {
                field,
                needed,
                available,
            } => {
                write!(
                    f,
                    "字段 {field} 数据截断：需要 {needed} 字节，可用 {available} 字节"
                )
            }
            Self::InvalidDelayValue {
                field,
                value,
                max_allowed,
            } => {
                write!(
                    f,
                    "字段 {field} 超出上限：{value}，允许最大值 {max_allowed}"
                )
            }
            Self::ZeroTotalFrames => write!(f, "总音频帧数不能为零"),
            Self::ZeroSampleRate => write!(f, "采样率不能为零"),
            Self::TrimExceedsStream {
                total_samples,
                leading_trim,
                trailing_trim,
            } => {
                write!(
                    f,
                    "无间隙裁剪样本数超出总长度：总样本 {total_samples}，前导裁剪 {leading_trim}，尾部裁剪 {trailing_trim}"
                )
            }
            Self::SeekOutOfRange {
                target_sample,
                max_sample,
            } => {
                write!(
                    f,
                    "寻址目标样本越界：{target_sample}，有效上限 {max_sample}"
                )
            }
            Self::SeekFrameOutOfRange {
                target_frame,
                total_frames,
            } => {
                write!(f, "寻址目标帧越界：{target_frame}，总帧数 {total_frames}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "计算发生溢出：{context}")
            }
            Self::DuplicateTrackRecord { track_id } => {
                write!(f, "音轨元数据标识重复：{track_id}")
            }
            Self::EmptyTrackId => write!(f, "音轨元数据标识不能为空"),
        }
    }
}

impl Error for Mp3VbrSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MpegVersion {
    Mpeg1,
    Mpeg2,
    Mpeg25,
}

impl MpegVersion {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mpeg1 => "MPEG-1",
            Self::Mpeg2 => "MPEG-2",
            Self::Mpeg25 => "MPEG-2.5",
        }
    }

    pub fn samples_per_frame_layer3(self) -> u32 {
        match self {
            Self::Mpeg1 => 1152,
            Self::Mpeg2 | Self::Mpeg25 => 576,
        }
    }

    pub fn side_info_bytes(self, channel_mode: ChannelMode) -> usize {
        match (self, channel_mode) {
            (Self::Mpeg1, ChannelMode::Mono) => 17,
            (Self::Mpeg1, _) => 32,
            (Self::Mpeg2 | Self::Mpeg25, ChannelMode::Mono) => 9,
            (Self::Mpeg2 | Self::Mpeg25, _) => 17,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MpegLayer {
    Layer1,
    Layer2,
    Layer3,
}

impl MpegLayer {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Layer1 => "Layer I",
            Self::Layer2 => "Layer II",
            Self::Layer3 => "Layer III",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelMode {
    Stereo,
    JointStereo,
    DualChannel,
    Mono,
}

impl ChannelMode {
    pub fn channels(self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo | Self::JointStereo | Self::DualChannel => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo => "立体声",
            Self::JointStereo => "联合立体声",
            Self::DualChannel => "双声道",
            Self::Mono => "单声道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpegFrameHeader {
    pub version: MpegVersion,
    pub layer: MpegLayer,
    pub crc_protected: bool,
    pub bitrate_kbps: u32,
    pub sample_rate_hz: u32,
    pub padding_bit: bool,
    pub channel_mode: ChannelMode,
    pub frame_byte_len: usize,
    pub samples_per_frame: u32,
}

impl MpegFrameHeader {
    pub fn side_info_len(&self) -> usize {
        self.version.side_info_bytes(self.channel_mode)
    }

    pub fn xing_offset(&self) -> usize {
        4 + self.side_info_len()
    }

    pub fn vbri_offset(&self) -> usize {
        VBRI_HEADER_OFFSET
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XingKind {
    Xing,
    Info,
}

impl XingKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Xing => "Xing 变比特率头",
            Self::Info => "Info 恒比特率头",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LameInfoTag {
    pub encoder_string: String,
    pub tag_revision: u8,
    pub vbr_method: u8,
    pub encoder_delay_samples: u32,
    pub encoder_padding_samples: u32,
    pub music_length_bytes: u32,
    pub music_crc: u16,
    pub tag_crc: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XingHeader {
    pub kind: XingKind,
    pub flags: u32,
    pub frames: Option<u32>,
    pub bytes: Option<u32>,
    pub toc: Option<[u8; XING_TOC_LEN]>,
    pub quality: Option<u32>,
    pub lame_tag: Option<LameInfoTag>,
}

impl XingHeader {
    pub fn seek_byte_offset(&self, percent: f64, fallback_total_bytes: u64) -> Option<u64> {
        let toc = self.toc?;
        let total_bytes = self.bytes.map(u64::from).unwrap_or(fallback_total_bytes);
        if total_bytes == 0 || !percent.is_finite() {
            return None;
        }
        let clamped = percent.clamp(0.0, 100.0);
        let scaled = clamped.floor() as usize;
        let idx = scaled.min(99);
        let fa = f64::from(toc[idx]);
        let fb = if idx < 99 {
            f64::from(toc[idx + 1])
        } else {
            256.0
        };
        let frac = (clamped - idx as f64).clamp(0.0, 1.0);
        let ratio = (fa + (fb - fa) * frac) / 256.0;
        let offset = (ratio * total_bytes as f64).round();
        if offset < 0.0 {
            Some(0)
        } else {
            Some((offset as u64).min(total_bytes))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VbriHeader {
    pub version: u16,
    pub delay: u16,
    pub quality: u16,
    pub bytes: u32,
    pub frames: u32,
    pub toc_scale: u16,
    pub toc_entry_size: u16,
    pub toc_frames_per_entry: u16,
    pub toc_offsets: Vec<u64>,
}

impl VbriHeader {
    pub fn seek_byte_offset(&self, target_frame: u32) -> Result<u64, Mp3VbrSpecError> {
        if self.frames == 0 {
            return Err(Mp3VbrSpecError::ZeroTotalFrames);
        }
        if target_frame >= self.frames {
            return Err(Mp3VbrSpecError::SeekFrameOutOfRange {
                target_frame,
                total_frames: self.frames,
            });
        }
        if self.toc_offsets.is_empty() || self.toc_frames_per_entry == 0 {
            let ratio = u64::from(target_frame)
                .checked_mul(u64::from(self.bytes))
                .ok_or(Mp3VbrSpecError::ArithmeticOverflow {
                    context: "VBRI 线性寻址乘法",
                })?;
            return Ok(ratio / u64::from(self.frames));
        }
        let idx = (target_frame / u32::from(self.toc_frames_per_entry)) as usize;
        let clamped = idx.min(self.toc_offsets.len() - 1);
        Ok(self.toc_offsets[clamped])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GaplessPolicy {
    pub decoder_delay_samples: u32,
    pub include_decoder_delay: bool,
    pub exclude_info_frame_from_audio: bool,
    pub max_allowed_delay_samples: u32,
    pub max_allowed_padding_samples: u32,
}

impl Default for GaplessPolicy {
    fn default() -> Self {
        Self {
            decoder_delay_samples: DEFAULT_DECODER_DELAY_SAMPLES,
            include_decoder_delay: true,
            exclude_info_frame_from_audio: true,
            max_allowed_delay_samples: MAX_LAME_DELAY_OR_PADDING,
            max_allowed_padding_samples: MAX_LAME_DELAY_OR_PADDING,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GaplessTrimPlan {
    pub sample_rate_hz: u32,
    pub samples_per_frame: u32,
    pub audio_frame_count: u64,
    pub raw_decoded_samples: u64,
    pub leading_trim_samples: u64,
    pub trailing_trim_samples: u64,
    pub effective_pcm_samples: u64,
    pub effective_duration_us: u64,
    pub first_valid_frame_index: u64,
    pub first_valid_sample_in_frame: u32,
    pub last_valid_frame_index: u64,
    pub last_valid_samples_in_frame: u32,
    pub is_gapless_certified: bool,
}

impl GaplessTrimPlan {
    pub fn map_pcm_sample_to_frame(&self, pcm_sample: u64) -> Result<(u64, u32), Mp3VbrSpecError> {
        if self.effective_pcm_samples == 0 || pcm_sample >= self.effective_pcm_samples {
            let max_sample = self.effective_pcm_samples.saturating_sub(1);
            return Err(Mp3VbrSpecError::SeekOutOfRange {
                target_sample: pcm_sample,
                max_sample,
            });
        }
        let raw_sample = self.leading_trim_samples.checked_add(pcm_sample).ok_or(
            Mp3VbrSpecError::ArithmeticOverflow {
                context: "PCM 样本映射到原始帧偏移",
            },
        )?;
        let spf = u64::from(self.samples_per_frame);
        let frame_idx = raw_sample / spf;
        let offset_in_frame = (raw_sample % spf) as u32;
        Ok((frame_idx, offset_in_frame))
    }

    pub fn trim_pcm_window(&self, window_start_raw: u64, window_len: usize) -> (usize, usize) {
        if window_len == 0 || self.effective_pcm_samples == 0 {
            return (0, 0);
        }
        let valid_start = self.leading_trim_samples;
        let valid_end = self
            .leading_trim_samples
            .saturating_add(self.effective_pcm_samples);
        let window_end = window_start_raw.saturating_add(window_len as u64);
        let clip_start = window_start_raw.max(valid_start);
        let clip_end = window_end.min(valid_end);
        if clip_start >= clip_end {
            return (0, 0);
        }
        let drop_front = (clip_start - window_start_raw) as usize;
        let keep_len = (clip_end - clip_start) as usize;
        (drop_front, keep_len)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mp3HeaderKind {
    XingVbr,
    XingInfoCbr,
    VbriVbr,
    RawFrameOnly,
}

impl Mp3HeaderKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::XingVbr => "Xing VBR 帧头",
            Self::XingInfoCbr => "Info CBR 帧头",
            Self::VbriVbr => "VBRI VBR 帧头",
            Self::RawFrameOnly => "无扩展 VBR 帧头",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp3StreamMetadata {
    pub header: MpegFrameHeader,
    pub kind: Mp3HeaderKind,
    pub xing: Option<XingHeader>,
    pub vbri: Option<VbriHeader>,
    pub trim_plan: Option<GaplessTrimPlan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrySummary {
    pub total_tracks: usize,
    pub gapless_certified_count: usize,
    pub kind_counts: BTreeMap<Mp3HeaderKind, usize>,
    pub total_effective_duration_us: u64,
    pub fingerprint: u64,
}

#[derive(Debug, Default, Clone)]
pub struct Mp3MetadataRegistry {
    records: BTreeMap<String, Mp3StreamMetadata>,
    gapless_ids: BTreeSet<String>,
}

impl Mp3MetadataRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(
        &mut self,
        track_id: impl Into<String>,
        metadata: Mp3StreamMetadata,
    ) -> Result<(), Mp3VbrSpecError> {
        let key = track_id.into();
        if key.trim().is_empty() {
            return Err(Mp3VbrSpecError::EmptyTrackId);
        }
        if self.records.contains_key(&key) {
            return Err(Mp3VbrSpecError::DuplicateTrackRecord { track_id: key });
        }
        if metadata
            .trim_plan
            .as_ref()
            .is_some_and(|plan| plan.is_gapless_certified)
        {
            self.gapless_ids.insert(key.clone());
        }
        self.records.insert(key, metadata);
        Ok(())
    }

    pub fn get(&self, track_id: &str) -> Option<&Mp3StreamMetadata> {
        self.records.get(track_id)
    }

    pub fn is_gapless_certified(&self, track_id: &str) -> bool {
        self.gapless_ids.contains(track_id)
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn summary(&self) -> RegistrySummary {
        let mut kind_counts: BTreeMap<Mp3HeaderKind, usize> = BTreeMap::new();
        let mut total_duration_us: u64 = 0;
        let mut hash = FNV_OFFSET_BASIS;
        for (id, meta) in &self.records {
            let count = kind_counts.entry(meta.kind).or_insert(0);
            *count += 1;
            let dur = meta
                .trim_plan
                .as_ref()
                .map_or(0, |plan| plan.effective_duration_us);
            total_duration_us = total_duration_us.saturating_add(dur);
            hash = fnv1a_update(hash, id.as_bytes());
            hash = fnv1a_update(hash, &meta.header.sample_rate_hz.to_be_bytes());
            hash = fnv1a_update(hash, &dur.to_be_bytes());
        }
        RegistrySummary {
            total_tracks: self.records.len(),
            gapless_certified_count: self.gapless_ids.len(),
            kind_counts,
            total_effective_duration_us: total_duration_us,
            fingerprint: hash,
        }
    }
}

pub fn parse_mpeg_frame_header(data: &[u8]) -> Result<MpegFrameHeader, Mp3VbrSpecError> {
    if data.len() < 4 {
        return Err(Mp3VbrSpecError::FrameTooShort {
            actual: data.len(),
            required: 4,
        });
    }
    let b0 = data[0];
    let b1 = data[1];
    let b2 = data[2];
    let b3 = data[3];

    if b0 != 0xFF || (b1 & 0xE0) != 0xE0 {
        return Err(Mp3VbrSpecError::InvalidFrameSync);
    }

    let ver_bits = (b1 >> 3) & 0x03;
    let version = match ver_bits {
        0b11 => MpegVersion::Mpeg1,
        0b10 => MpegVersion::Mpeg2,
        0b00 => MpegVersion::Mpeg25,
        other => return Err(Mp3VbrSpecError::InvalidMpegVersion { raw_bits: other }),
    };

    let layer_bits = (b1 >> 1) & 0x03;
    let layer = match layer_bits {
        0b01 => MpegLayer::Layer3,
        0b10 => MpegLayer::Layer2,
        0b11 => MpegLayer::Layer1,
        other => return Err(Mp3VbrSpecError::InvalidMpegLayer { raw_bits: other }),
    };
    if layer != MpegLayer::Layer3 {
        return Err(Mp3VbrSpecError::InvalidMpegLayer {
            raw_bits: layer_bits,
        });
    }

    let crc_protected = (b1 & 0x01) == 0;
    let bitrate_idx = ((b2 >> 4) & 0x0F) as usize;
    let bitrate_kbps = match version {
        MpegVersion::Mpeg1 => BITRATE_MPEG1_L3[bitrate_idx],
        MpegVersion::Mpeg2 | MpegVersion::Mpeg25 => BITRATE_MPEG2_L3[bitrate_idx],
    };
    if bitrate_kbps == 0 {
        return Err(Mp3VbrSpecError::InvalidBitrateIndex {
            index: bitrate_idx as u8,
        });
    }

    let sr_idx = ((b2 >> 2) & 0x03) as usize;
    let sample_rate_hz = match version {
        MpegVersion::Mpeg1 => SAMPLE_RATE_MPEG1[sr_idx],
        MpegVersion::Mpeg2 => SAMPLE_RATE_MPEG2[sr_idx],
        MpegVersion::Mpeg25 => SAMPLE_RATE_MPEG25[sr_idx],
    };
    if sample_rate_hz == 0 {
        return Err(Mp3VbrSpecError::InvalidSampleRateIndex {
            index: sr_idx as u8,
        });
    }

    let padding_bit = ((b2 >> 1) & 0x01) != 0;
    let padding_bytes: u32 = if padding_bit { 1 } else { 0 };
    let samples_per_frame = version.samples_per_frame_layer3();
    let frame_factor: u32 = match version {
        MpegVersion::Mpeg1 => 144,
        MpegVersion::Mpeg2 | MpegVersion::Mpeg25 => 72,
    };
    let frame_byte_len =
        ((frame_factor * bitrate_kbps * 1000) / sample_rate_hz + padding_bytes) as usize;

    let ch_bits = (b3 >> 6) & 0x03;
    let channel_mode = match ch_bits {
        0b00 => ChannelMode::Stereo,
        0b01 => ChannelMode::JointStereo,
        0b10 => ChannelMode::DualChannel,
        _ => ChannelMode::Mono,
    };

    Ok(MpegFrameHeader {
        version,
        layer,
        crc_protected,
        bitrate_kbps,
        sample_rate_hz,
        padding_bit,
        channel_mode,
        frame_byte_len,
        samples_per_frame,
    })
}

pub fn encode_delay_padding_24bit(delay: u32, padding: u32) -> Result<[u8; 3], Mp3VbrSpecError> {
    if delay > MAX_LAME_DELAY_OR_PADDING {
        return Err(Mp3VbrSpecError::InvalidDelayValue {
            field: "encoder_delay",
            value: delay,
            max_allowed: MAX_LAME_DELAY_OR_PADDING,
        });
    }
    if padding > MAX_LAME_DELAY_OR_PADDING {
        return Err(Mp3VbrSpecError::InvalidDelayValue {
            field: "encoder_padding",
            value: padding,
            max_allowed: MAX_LAME_DELAY_OR_PADDING,
        });
    }
    let b0 = ((delay >> 4) & 0xFF) as u8;
    let b1 = (((delay & 0x0F) << 4) | ((padding >> 8) & 0x0F)) as u8;
    let b2 = (padding & 0xFF) as u8;
    Ok([b0, b1, b2])
}

pub fn decode_delay_padding_24bit(bytes: [u8; 3]) -> (u32, u32) {
    let delay = (u32::from(bytes[0]) << 4) | (u32::from(bytes[1]) >> 4);
    let padding = ((u32::from(bytes[1]) & 0x0F) << 8) | u32::from(bytes[2]);
    (delay, padding)
}

pub fn crc16_ibm(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &byte in data {
        crc ^= u16::from(byte);
        for _ in 0..8 {
            if (crc & 0x0001) != 0 {
                crc = (crc >> 1) ^ 0xA001;
            } else {
                crc >>= 1;
            }
        }
    }
    crc
}

pub fn parse_lame_tag(slice: &[u8]) -> Result<LameInfoTag, Mp3VbrSpecError> {
    if slice.len() < LAME_MIN_TAG_LEN {
        return Err(Mp3VbrSpecError::TruncatedPayload {
            field: "LAME 信息标签",
            needed: LAME_MIN_TAG_LEN,
            available: slice.len(),
        });
    }
    let encoder_bytes = &slice[0..9];
    let encoder_string = String::from_utf8_lossy(encoder_bytes)
        .trim_end_matches('\0')
        .to_string();
    let rev_vbr = slice[9];
    let tag_revision = rev_vbr >> 4;
    let vbr_method = rev_vbr & 0x0F;
    let delay_bytes = [
        slice[LAME_DELAY_PADDING_OFFSET],
        slice[LAME_DELAY_PADDING_OFFSET + 1],
        slice[LAME_DELAY_PADDING_OFFSET + 2],
    ];
    let (encoder_delay_samples, encoder_padding_samples) = decode_delay_padding_24bit(delay_bytes);
    let music_length_bytes = read_u32_be(&slice[LAME_MUSIC_LEN_OFFSET..LAME_MUSIC_LEN_OFFSET + 4]);
    let music_crc = read_u16_be(&slice[LAME_MUSIC_CRC_OFFSET..LAME_MUSIC_CRC_OFFSET + 2]);
    let tag_crc = read_u16_be(&slice[LAME_TAG_CRC_OFFSET..LAME_TAG_CRC_OFFSET + 2]);
    Ok(LameInfoTag {
        encoder_string,
        tag_revision,
        vbr_method,
        encoder_delay_samples,
        encoder_padding_samples,
        music_length_bytes,
        music_crc,
        tag_crc,
    })
}

pub fn parse_xing_header(
    frame: &[u8],
    header: &MpegFrameHeader,
) -> Result<XingHeader, Mp3VbrSpecError> {
    let offset = header.xing_offset();
    if frame.len() < offset + 8 {
        return Err(Mp3VbrSpecError::TruncatedPayload {
            field: "Xing/Info 帧头",
            needed: 8,
            available: frame.len().saturating_sub(offset),
        });
    }
    let tag: [u8; 4] = [
        frame[offset],
        frame[offset + 1],
        frame[offset + 2],
        frame[offset + 3],
    ];
    let kind = match &tag {
        b"Xing" => XingKind::Xing,
        b"Info" => XingKind::Info,
        _ => return Err(Mp3VbrSpecError::InvalidVbrTag { found: tag }),
    };

    let flags = read_u32_be(&frame[offset + 4..offset + 8]);
    let mut cursor = offset + 8;

    let frames = if (flags & XING_FLAG_FRAMES) != 0 {
        ensure_available(frame.len(), cursor, 4, "Xing frames")?;
        let val = read_u32_be(&frame[cursor..cursor + 4]);
        cursor += 4;
        Some(val)
    } else {
        None
    };

    let bytes = if (flags & XING_FLAG_BYTES) != 0 {
        ensure_available(frame.len(), cursor, 4, "Xing bytes")?;
        let val = read_u32_be(&frame[cursor..cursor + 4]);
        cursor += 4;
        Some(val)
    } else {
        None
    };

    let toc = if (flags & XING_FLAG_TOC) != 0 {
        ensure_available(frame.len(), cursor, XING_TOC_LEN, "Xing TOC")?;
        let mut table = [0u8; XING_TOC_LEN];
        table.copy_from_slice(&frame[cursor..cursor + XING_TOC_LEN]);
        cursor += XING_TOC_LEN;
        Some(table)
    } else {
        None
    };

    let quality = if (flags & XING_FLAG_QUALITY) != 0 {
        ensure_available(frame.len(), cursor, 4, "Xing quality")?;
        let val = read_u32_be(&frame[cursor..cursor + 4]);
        cursor += 4;
        Some(val)
    } else {
        None
    };

    let lame_tag = if frame.len().saturating_sub(cursor) >= LAME_MIN_TAG_LEN
        && frame[cursor..cursor + 9].iter().any(|&b| b != 0)
    {
        Some(parse_lame_tag(&frame[cursor..cursor + LAME_MIN_TAG_LEN])?)
    } else {
        None
    };

    Ok(XingHeader {
        kind,
        flags,
        frames,
        bytes,
        toc,
        quality,
        lame_tag,
    })
}

pub fn parse_vbri_header(frame: &[u8]) -> Result<VbriHeader, Mp3VbrSpecError> {
    let offset = VBRI_HEADER_OFFSET;
    if frame.len() < offset + VBRI_FIXED_LEN {
        return Err(Mp3VbrSpecError::TruncatedPayload {
            field: "VBRI 固定头",
            needed: VBRI_FIXED_LEN,
            available: frame.len().saturating_sub(offset),
        });
    }
    let tag: [u8; 4] = [
        frame[offset],
        frame[offset + 1],
        frame[offset + 2],
        frame[offset + 3],
    ];
    if &tag != b"VBRI" {
        return Err(Mp3VbrSpecError::InvalidVbrTag { found: tag });
    }
    let version = read_u16_be(&frame[offset + 4..offset + 6]);
    if version != 1 {
        return Err(Mp3VbrSpecError::InvalidVbriVersion { version });
    }
    let delay = read_u16_be(&frame[offset + 6..offset + 8]);
    let quality = read_u16_be(&frame[offset + 8..offset + 10]);
    let bytes = read_u32_be(&frame[offset + 10..offset + 14]);
    let frames = read_u32_be(&frame[offset + 14..offset + 18]);
    let toc_entries = read_u16_be(&frame[offset + 18..offset + 20]);
    let toc_scale = read_u16_be(&frame[offset + 20..offset + 22]);
    let toc_entry_size = read_u16_be(&frame[offset + 22..offset + 24]);
    let toc_frames_per_entry = read_u16_be(&frame[offset + 24..offset + 26]);

    if toc_entries > 0 && !(1..=4).contains(&toc_entry_size) {
        return Err(Mp3VbrSpecError::InvalidVbriTable {
            entry_size: toc_entry_size,
            entry_count: toc_entries,
        });
    }

    let mut cursor = offset + VBRI_FIXED_LEN;
    let toc_byte_len = usize::from(toc_entries) * usize::from(toc_entry_size);
    ensure_available(frame.len(), cursor, toc_byte_len, "VBRI 寻址表")?;

    let mut toc_offsets = Vec::with_capacity(usize::from(toc_entries));
    let mut cumulative: u64 = 0;
    let scale = u64::from(toc_scale.max(1));
    for _ in 0..toc_entries {
        let entry_raw = match toc_entry_size {
            1 => u64::from(frame[cursor]),
            2 => u64::from(read_u16_be(&frame[cursor..cursor + 2])),
            3 => {
                (u64::from(frame[cursor]) << 16)
                    | (u64::from(frame[cursor + 1]) << 8)
                    | u64::from(frame[cursor + 2])
            }
            4 => u64::from(read_u32_be(&frame[cursor..cursor + 4])),
            _ => {
                return Err(Mp3VbrSpecError::InvalidVbriTable {
                    entry_size: toc_entry_size,
                    entry_count: toc_entries,
                });
            }
        };
        cursor += usize::from(toc_entry_size);
        let scaled = entry_raw
            .checked_mul(scale)
            .ok_or(Mp3VbrSpecError::ArithmeticOverflow {
                context: "VBRI 寻址表缩放",
            })?;
        cumulative = cumulative
            .checked_add(scaled)
            .ok_or(Mp3VbrSpecError::ArithmeticOverflow {
                context: "VBRI 寻址表累加",
            })?;
        toc_offsets.push(cumulative);
    }

    Ok(VbriHeader {
        version,
        delay,
        quality,
        bytes,
        frames,
        toc_scale,
        toc_entry_size,
        toc_frames_per_entry,
        toc_offsets,
    })
}

pub fn compute_gapless_trim_plan(
    sample_rate_hz: u32,
    samples_per_frame: u32,
    total_frames: u64,
    encoder_delay: u32,
    encoder_padding: u32,
    policy: &GaplessPolicy,
) -> Result<GaplessTrimPlan, Mp3VbrSpecError> {
    if sample_rate_hz == 0 {
        return Err(Mp3VbrSpecError::ZeroSampleRate);
    }
    if total_frames == 0 {
        return Err(Mp3VbrSpecError::ZeroTotalFrames);
    }
    if encoder_delay > policy.max_allowed_delay_samples {
        return Err(Mp3VbrSpecError::InvalidDelayValue {
            field: "encoder_delay",
            value: encoder_delay,
            max_allowed: policy.max_allowed_delay_samples,
        });
    }
    if encoder_padding > policy.max_allowed_padding_samples {
        return Err(Mp3VbrSpecError::InvalidDelayValue {
            field: "encoder_padding",
            value: encoder_padding,
            max_allowed: policy.max_allowed_padding_samples,
        });
    }

    let audio_frame_count = if policy.exclude_info_frame_from_audio {
        total_frames
    } else {
        total_frames.saturating_sub(1).max(1)
    };
    let spf = u64::from(samples_per_frame);
    let raw_decoded_samples =
        audio_frame_count
            .checked_mul(spf)
            .ok_or(Mp3VbrSpecError::ArithmeticOverflow {
                context: "计算总解码样本数",
            })?;

    let dec_delay = if policy.include_decoder_delay {
        u64::from(policy.decoder_delay_samples)
    } else {
        0
    };
    let leading_trim_samples = u64::from(encoder_delay).checked_add(dec_delay).ok_or(
        Mp3VbrSpecError::ArithmeticOverflow {
            context: "计算前导裁剪样本数",
        },
    )?;
    let trailing_trim_samples = u64::from(encoder_padding).saturating_sub(dec_delay);

    let total_trim = leading_trim_samples
        .checked_add(trailing_trim_samples)
        .ok_or(Mp3VbrSpecError::ArithmeticOverflow {
            context: "计算总裁剪样本数",
        })?;
    if total_trim >= raw_decoded_samples {
        return Err(Mp3VbrSpecError::TrimExceedsStream {
            total_samples: raw_decoded_samples,
            leading_trim: leading_trim_samples,
            trailing_trim: trailing_trim_samples,
        });
    }

    let effective_pcm_samples = raw_decoded_samples - total_trim;
    let effective_duration_us =
        (u128::from(effective_pcm_samples) * 1_000_000u128 / u128::from(sample_rate_hz)) as u64;

    let first_valid_frame_index = leading_trim_samples / spf;
    let first_valid_sample_in_frame = (leading_trim_samples % spf) as u32;
    let last_inclusive_raw = leading_trim_samples + effective_pcm_samples - 1;
    let last_valid_frame_index = last_inclusive_raw / spf;
    let last_valid_samples_in_frame = (last_inclusive_raw % spf) as u32 + 1;
    let is_gapless_certified = encoder_delay > 0 || encoder_padding > 0;

    Ok(GaplessTrimPlan {
        sample_rate_hz,
        samples_per_frame,
        audio_frame_count,
        raw_decoded_samples,
        leading_trim_samples,
        trailing_trim_samples,
        effective_pcm_samples,
        effective_duration_us,
        first_valid_frame_index,
        first_valid_sample_in_frame,
        last_valid_frame_index,
        last_valid_samples_in_frame,
        is_gapless_certified,
    })
}

pub fn parse_mp3_vbr_metadata(
    first_frame: &[u8],
    policy: &GaplessPolicy,
) -> Result<Mp3StreamMetadata, Mp3VbrSpecError> {
    let header = parse_mpeg_frame_header(first_frame)?;
    let xing_off = header.xing_offset();
    if first_frame.len() >= xing_off + 8 {
        let tag = &first_frame[xing_off..xing_off + 4];
        if tag == b"Xing" || tag == b"Info" {
            let xing = parse_xing_header(first_frame, &header)?;
            let kind = match xing.kind {
                XingKind::Xing => Mp3HeaderKind::XingVbr,
                XingKind::Info => Mp3HeaderKind::XingInfoCbr,
            };
            let trim_plan = if let Some(frames) = xing.frames {
                if frames > 0 {
                    let (delay, padding) = xing.lame_tag.as_ref().map_or((0, 0), |t| {
                        (t.encoder_delay_samples, t.encoder_padding_samples)
                    });
                    Some(compute_gapless_trim_plan(
                        header.sample_rate_hz,
                        header.samples_per_frame,
                        u64::from(frames),
                        delay,
                        padding,
                        policy,
                    )?)
                } else {
                    None
                }
            } else {
                None
            };
            return Ok(Mp3StreamMetadata {
                header,
                kind,
                xing: Some(xing),
                vbri: None,
                trim_plan,
            });
        }
    }

    if first_frame.len() >= VBRI_HEADER_OFFSET + 4
        && &first_frame[VBRI_HEADER_OFFSET..VBRI_HEADER_OFFSET + 4] == b"VBRI"
    {
        let vbri = parse_vbri_header(first_frame)?;
        let trim_plan = if vbri.frames > 0 {
            Some(compute_gapless_trim_plan(
                header.sample_rate_hz,
                header.samples_per_frame,
                u64::from(vbri.frames),
                u32::from(vbri.delay),
                0,
                policy,
            )?)
        } else {
            None
        };
        return Ok(Mp3StreamMetadata {
            header,
            kind: Mp3HeaderKind::VbriVbr,
            xing: None,
            vbri: Some(vbri),
            trim_plan,
        });
    }

    Ok(Mp3StreamMetadata {
        header,
        kind: Mp3HeaderKind::RawFrameOnly,
        xing: None,
        vbri: None,
        trim_plan: None,
    })
}

fn ensure_available(
    total_len: usize,
    offset: usize,
    needed: usize,
    field: &'static str,
) -> Result<(), Mp3VbrSpecError> {
    let available = total_len.saturating_sub(offset);
    if available < needed {
        return Err(Mp3VbrSpecError::TruncatedPayload {
            field,
            needed,
            available,
        });
    }
    Ok(())
}

fn read_u16_be(bytes: &[u8]) -> u16 {
    u16::from_be_bytes([bytes[0], bytes[1]])
}

fn read_u32_be(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
