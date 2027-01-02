use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_DECODER_DELAY_SAMPLES: u32 = 529;
const MAX_U12_DELAY_OR_PADDING: u16 = 4095;
const MAX_REASONABLE_ENCODER_DELAY: u16 = 2880;
const MAX_REASONABLE_ENCODER_PADDING: u16 = 3456;
const LAME_EXT_MIN_LEN: usize = 36;
const XING_TOC_LEN: usize = 100;
const FLAG_FRAMES: u32 = 0x0001;
const FLAG_BYTES: u32 = 0x0002;
const FLAG_TOC: u32 = 0x0004;
const FLAG_QUALITY: u32 = 0x0008;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MpegVersion {
    Mpeg1,
    Mpeg2,
    Mpeg25,
}

impl MpegVersion {
    pub fn samples_per_frame(self) -> u32 {
        match self {
            Self::Mpeg1 => 1152,
            Self::Mpeg2 | Self::Mpeg25 => 576,
        }
    }

    pub fn side_info_size(self, mode: ChannelMode) -> usize {
        match (self, mode) {
            (Self::Mpeg1, ChannelMode::Mono) => 17,
            (Self::Mpeg1, _) => 32,
            (Self::Mpeg2 | Self::Mpeg25, ChannelMode::Mono) => 9,
            (Self::Mpeg2 | Self::Mpeg25, _) => 17,
        }
    }

    pub fn xing_offset(self, mode: ChannelMode) -> usize {
        4 + self.side_info_size(mode)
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
    pub fn channel_count(self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo | Self::JointStereo | Self::DualChannel => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpegFrameHeader {
    pub version: MpegVersion,
    pub crc_protected: bool,
    pub bitrate_kbps: u16,
    pub sample_rate_hz: u32,
    pub padded: bool,
    pub channel_mode: ChannelMode,
}

impl MpegFrameHeader {
    pub fn parse(bytes: &[u8]) -> Result<Self, GaplessSpecError> {
        if bytes.len() < 4 {
            return Err(GaplessSpecError::FrameTooShort {
                actual: bytes.len(),
                expected: 4,
            });
        }
        let b0 = bytes[0];
        let b1 = bytes[1];
        let b2 = bytes[2];
        let b3 = bytes[3];
        if b0 != 0xFF || (b1 & 0xE0) != 0xE0 {
            return Err(GaplessSpecError::InvalidSyncWord {
                byte0: b0,
                byte1: b1,
            });
        }
        let version = match (b1 >> 3) & 0x03 {
            0b11 => MpegVersion::Mpeg1,
            0b10 => MpegVersion::Mpeg2,
            0b00 => MpegVersion::Mpeg25,
            raw => return Err(GaplessSpecError::InvalidMpegVersion { raw }),
        };
        let layer_bits = (b1 >> 1) & 0x03;
        if layer_bits != 0b01 {
            return Err(GaplessSpecError::UnsupportedLayer { raw: layer_bits });
        }
        let crc_protected = (b1 & 0x01) == 0;
        let bitrate_index = (b2 >> 4) & 0x0F;
        let bitrate_kbps = lookup_bitrate_kbps(version, bitrate_index)?;
        let sample_rate_index = (b2 >> 2) & 0x03;
        let sample_rate_hz = lookup_sample_rate_hz(version, sample_rate_index)?;
        let padded = ((b2 >> 1) & 0x01) != 0;
        let channel_mode = match (b3 >> 6) & 0x03 {
            0 => ChannelMode::Stereo,
            1 => ChannelMode::JointStereo,
            2 => ChannelMode::DualChannel,
            _ => ChannelMode::Mono,
        };
        Ok(Self {
            version,
            crc_protected,
            bitrate_kbps,
            sample_rate_hz,
            padded,
            channel_mode,
        })
    }

    pub fn samples_per_frame(self) -> u32 {
        self.version.samples_per_frame()
    }

    pub fn frame_size_bytes(self) -> usize {
        let coef = (self.samples_per_frame() as u64) / 8;
        let bitrate_bps = (self.bitrate_kbps as u64) * 1000;
        let pad = if self.padded { 1u64 } else { 0u64 };
        ((coef * bitrate_bps) / (self.sample_rate_hz as u64) + pad) as usize
    }

    pub fn xing_offset(self) -> usize {
        self.version.xing_offset(self.channel_mode)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum XingTagKind {
    XingVbr,
    InfoCbr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XingHeader {
    pub kind: XingTagKind,
    pub flags: u32,
    pub frame_count: Option<u32>,
    pub byte_count: Option<u32>,
    pub toc: Option<[u8; XING_TOC_LEN]>,
    pub vbr_quality: Option<u32>,
    pub lame_offset: usize,
}

impl XingHeader {
    pub fn parse_from_frame(
        frame_bytes: &[u8],
        frame_header: MpegFrameHeader,
    ) -> Result<Self, GaplessSpecError> {
        let offset = frame_header.xing_offset();
        if frame_bytes.len() < offset + 8 {
            return Err(GaplessSpecError::XingHeaderTruncated {
                offset,
                actual: frame_bytes.len(),
                needed: offset + 8,
            });
        }
        let kind = match &frame_bytes[offset..offset + 4] {
            b"Xing" => XingTagKind::XingVbr,
            b"Info" => XingTagKind::InfoCbr,
            tag => {
                let mut raw = [0u8; 4];
                raw.copy_from_slice(tag);
                return Err(GaplessSpecError::InvalidXingTag { raw });
            }
        };
        let mut cursor = offset + 4;
        let flags = read_u32_be(frame_bytes, cursor)?;
        cursor += 4;
        let frame_count = if (flags & FLAG_FRAMES) != 0 {
            let value = read_u32_be(frame_bytes, cursor)?;
            cursor += 4;
            Some(value)
        } else {
            None
        };
        let byte_count = if (flags & FLAG_BYTES) != 0 {
            let value = read_u32_be(frame_bytes, cursor)?;
            cursor += 4;
            Some(value)
        } else {
            None
        };
        let toc = if (flags & FLAG_TOC) != 0 {
            if frame_bytes.len() < cursor + XING_TOC_LEN {
                return Err(GaplessSpecError::XingHeaderTruncated {
                    offset: cursor,
                    actual: frame_bytes.len(),
                    needed: cursor + XING_TOC_LEN,
                });
            }
            let mut table = [0u8; XING_TOC_LEN];
            table.copy_from_slice(&frame_bytes[cursor..cursor + XING_TOC_LEN]);
            validate_toc_monotonic(&table)?;
            cursor += XING_TOC_LEN;
            Some(table)
        } else {
            None
        };
        let vbr_quality = if (flags & FLAG_QUALITY) != 0 {
            let value = read_u32_be(frame_bytes, cursor)?;
            if value > 100 {
                return Err(GaplessSpecError::InvalidVbrQuality { quality: value });
            }
            cursor += 4;
            Some(value)
        } else {
            None
        };
        Ok(Self {
            kind,
            flags,
            frame_count,
            byte_count,
            toc,
            vbr_quality,
            lame_offset: cursor,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VbrMethod {
    Unknown,
    Cbr,
    Abr,
    VbrOld,
    VbrNew,
    VbrMtrh,
    CbrTwoPass,
    AbrTwoPass,
    Other(u8),
}

impl VbrMethod {
    pub fn from_nibble(raw: u8) -> Self {
        match raw & 0x0F {
            0 => Self::Unknown,
            1 => Self::Cbr,
            2 => Self::Abr,
            3 => Self::VbrOld,
            4 => Self::VbrNew,
            5 => Self::VbrMtrh,
            8 => Self::CbrTwoPass,
            9 => Self::AbrTwoPass,
            other => Self::Other(other),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LameHeader {
    pub encoder_version: String,
    pub revision: u8,
    pub vbr_method: VbrMethod,
    pub lowpass_hz: u32,
    pub encoder_delay_samples: u16,
    pub encoder_padding_samples: u16,
    pub mp3_gain: i8,
    pub music_length_bytes: u32,
    pub music_crc16: u16,
    pub info_tag_crc16: u16,
    pub computed_info_crc16: u16,
    pub crc_valid: bool,
}

impl LameHeader {
    pub fn parse_from_frame(
        frame_bytes: &[u8],
        lame_offset: usize,
    ) -> Result<Self, GaplessSpecError> {
        if frame_bytes.len() < lame_offset + LAME_EXT_MIN_LEN {
            return Err(GaplessSpecError::LameHeaderTruncated {
                offset: lame_offset,
                actual: frame_bytes.len(),
                needed: lame_offset + LAME_EXT_MIN_LEN,
            });
        }
        let ext = &frame_bytes[lame_offset..lame_offset + LAME_EXT_MIN_LEN];
        let version_slice = &ext[0..9];
        if !version_slice
            .iter()
            .all(|byte| (0x20..=0x7E).contains(byte))
        {
            return Err(GaplessSpecError::InvalidEncoderVersion);
        }
        let encoder_version = String::from_utf8_lossy(version_slice)
            .trim_end()
            .to_string();
        let rev_vbr = ext[9];
        let revision = (rev_vbr >> 4) & 0x0F;
        if revision == 15 {
            return Err(GaplessSpecError::InvalidLameRevision { revision });
        }
        let vbr_method = VbrMethod::from_nibble(rev_vbr & 0x0F);
        let lowpass_hz = (ext[10] as u32) * 100;
        let delay_b0 = ext[21] as u16;
        let delay_b1 = ext[22] as u16;
        let delay_b2 = ext[23] as u16;
        let encoder_delay_samples = (delay_b0 << 4) | (delay_b1 >> 4);
        let encoder_padding_samples = ((delay_b1 & 0x0F) << 8) | delay_b2;
        let mp3_gain = ext[24] as i8;
        let music_length_bytes = read_u32_be(ext, 28)?;
        let music_crc16 = read_u16_be(ext, 32)?;
        let info_tag_crc16 = read_u16_be(ext, 34)?;
        let crc_end = lame_offset + 34;
        let computed_info_crc16 = compute_crc16_ibm(&frame_bytes[..crc_end]);
        let crc_valid = info_tag_crc16 == computed_info_crc16;
        Ok(Self {
            encoder_version,
            revision,
            vbr_method,
            lowpass_hz,
            encoder_delay_samples,
            encoder_padding_samples,
            mp3_gain,
            music_length_bytes,
            music_crc16,
            info_tag_crc16,
            computed_info_crc16,
            crc_valid,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaddingTrimMode {
    ExactEncoderPadding,
    CompensateDecoderDelay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GaplessTrimPolicy {
    pub decoder_delay_samples: u32,
    pub padding_mode: PaddingTrimMode,
    pub require_info_crc_match: bool,
    pub max_encoder_delay: u16,
    pub max_encoder_padding: u16,
    pub exclude_xing_frame_from_audio: bool,
}

impl GaplessTrimPolicy {
    pub fn standard() -> Self {
        Self {
            decoder_delay_samples: DEFAULT_DECODER_DELAY_SAMPLES,
            padding_mode: PaddingTrimMode::ExactEncoderPadding,
            require_info_crc_match: true,
            max_encoder_delay: MAX_REASONABLE_ENCODER_DELAY,
            max_encoder_padding: MAX_REASONABLE_ENCODER_PADDING,
            exclude_xing_frame_from_audio: true,
        }
    }

    pub fn validate(self) -> Result<(), GaplessSpecError> {
        if self.max_encoder_delay > MAX_U12_DELAY_OR_PADDING {
            return Err(GaplessSpecError::PolicyLimitOutOfRange {
                field: "最大编码器延迟",
                value: self.max_encoder_delay as u32,
                max: MAX_U12_DELAY_OR_PADDING as u32,
            });
        }
        if self.max_encoder_padding > MAX_U12_DELAY_OR_PADDING {
            return Err(GaplessSpecError::PolicyLimitOutOfRange {
                field: "最大编码器尾填充",
                value: self.max_encoder_padding as u32,
                max: MAX_U12_DELAY_OR_PADDING as u32,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GaplessTrimPlan {
    pub sample_rate_hz: u32,
    pub samples_per_frame: u32,
    pub audio_frame_count: u32,
    pub raw_total_samples: u64,
    pub encoder_delay_samples: u16,
    pub encoder_padding_samples: u16,
    pub decoder_delay_samples: u32,
    pub leading_trim_samples: u64,
    pub trailing_trim_samples: u64,
    pub start_sample_inclusive: u64,
    pub end_sample_exclusive: u64,
    pub effective_samples: u64,
    pub duration_ns: u128,
    pub crc_valid: bool,
    pub music_length_bytes: u32,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackTrimInput<'a> {
    pub track_id: String,
    pub xing_frame_bytes: &'a [u8],
    pub fallback_audio_frames: Option<u32>,
    pub actual_stream_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumGaplessAudit {
    pub plans: BTreeMap<String, GaplessTrimPlan>,
    pub total_effective_samples: u128,
    pub total_leading_trim: u128,
    pub total_trailing_trim: u128,
    pub total_duration_ns: u128,
    pub crc_failed_tracks: BTreeSet<String>,
    pub warned_tracks: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GaplessSpecError {
    FrameTooShort {
        actual: usize,
        expected: usize,
    },
    InvalidSyncWord {
        byte0: u8,
        byte1: u8,
    },
    InvalidMpegVersion {
        raw: u8,
    },
    UnsupportedLayer {
        raw: u8,
    },
    InvalidBitrateIndex {
        index: u8,
    },
    InvalidSampleRateIndex {
        index: u8,
    },
    XingHeaderTruncated {
        offset: usize,
        actual: usize,
        needed: usize,
    },
    InvalidXingTag {
        raw: [u8; 4],
    },
    TocNotMonotonic {
        index: usize,
        prev: u8,
        curr: u8,
    },
    InvalidVbrQuality {
        quality: u32,
    },
    LameHeaderTruncated {
        offset: usize,
        actual: usize,
        needed: usize,
    },
    InvalidEncoderVersion,
    InvalidLameRevision {
        revision: u8,
    },
    InfoCrcMismatch {
        expected: u16,
        actual: u16,
    },
    MissingFrameCount,
    ZeroAudioFrames,
    EncoderDelayExceeded {
        actual: u16,
        limit: u16,
    },
    EncoderPaddingExceeded {
        actual: u16,
        limit: u16,
    },
    TrimExceedsTotalSamples {
        total: u64,
        leading: u64,
        trailing: u64,
    },
    PolicyLimitOutOfRange {
        field: &'static str,
        value: u32,
        max: u32,
    },
    EmptyTrackId,
    DuplicateTrackId {
        track_id: String,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    StreamLengthMismatch {
        declared: u32,
        actual: u64,
    },
}

impl fmt::Display for GaplessSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FrameTooShort { actual, expected } => {
                write!(
                    f,
                    "帧头长度不足：实际 {actual} 字节，至少需要 {expected} 字节"
                )
            }
            Self::InvalidSyncWord { byte0, byte1 } => {
                write!(f, "无效的 MP3 帧同步字：0x{byte0:02X} 0x{byte1:02X}")
            }
            Self::InvalidMpegVersion { raw } => {
                write!(f, "保留或无效的 MPEG 版本位：{raw}")
            }
            Self::UnsupportedLayer { raw } => {
                write!(f, "仅支持 MPEG Layer III，检测到层标识位：{raw}")
            }
            Self::InvalidBitrateIndex { index } => {
                write!(f, "无效或不支持的比特率索引：{index}")
            }
            Self::InvalidSampleRateIndex { index } => {
                write!(f, "无效的采样率索引：{index}")
            }
            Self::XingHeaderTruncated {
                offset,
                actual,
                needed,
            } => {
                write!(
                    f,
                    "Xing/Info 头在偏移 {offset} 处被截断：实际 {actual} 字节，需要 {needed} 字节"
                )
            }
            Self::InvalidXingTag { raw } => {
                write!(
                    f,
                    "未识别的 Xing/Info 标签：{:02X} {:02X} {:02X} {:02X}",
                    raw[0], raw[1], raw[2], raw[3]
                )
            }
            Self::TocNotMonotonic { index, prev, curr } => {
                write!(
                    f,
                    "Xing TOC 索引 {index} 违反单调递增约束：前值 {prev}，当前 {curr}"
                )
            }
            Self::InvalidVbrQuality { quality } => {
                write!(f, "VBR 质量值越界：{quality}（合法范围 0..=100）")
            }
            Self::LameHeaderTruncated {
                offset,
                actual,
                needed,
            } => {
                write!(
                    f,
                    "LAME 扩展头在偏移 {offset} 处被截断：实际 {actual} 字节，需要 {needed} 字节"
                )
            }
            Self::InvalidEncoderVersion => {
                write!(f, "LAME 编码器版本字符串包含非可打印 ASCII 字符")
            }
            Self::InvalidLameRevision { revision } => {
                write!(f, "无效的 LAME 修订号：{revision}")
            }
            Self::InfoCrcMismatch { expected, actual } => {
                write!(
                    f,
                    "LAME Info CRC-16 校验失败：期望 0x{expected:04X}，实际计算 0x{actual:04X}"
                )
            }
            Self::MissingFrameCount => {
                write!(f, "Xing/Info 头缺少帧计数字段且未提供回退音频帧数")
            }
            Self::ZeroAudioFrames => {
                write!(f, "有效音频帧数为零，无法生成无缝裁切计划")
            }
            Self::EncoderDelayExceeded { actual, limit } => {
                write!(f, "编码器延迟 {actual} 采样超过策略上限 {limit} 采样")
            }
            Self::EncoderPaddingExceeded { actual, limit } => {
                write!(f, "编码器尾填充 {actual} 采样超过策略上限 {limit} 采样")
            }
            Self::TrimExceedsTotalSamples {
                total,
                leading,
                trailing,
            } => {
                write!(
                    f,
                    "裁切总量越界：总采样 {total}，前导裁切 {leading}，尾部裁切 {trailing}"
                )
            }
            Self::PolicyLimitOutOfRange { field, value, max } => {
                write!(f, "策略字段「{field}」取值 {value} 超过上限 {max}")
            }
            Self::EmptyTrackId => {
                write!(f, "音轨标识不能为空")
            }
            Self::DuplicateTrackId { track_id } => {
                write!(f, "检测到重复的音轨标识：{track_id}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "计算过程发生数值溢出：{context}")
            }
            Self::StreamLengthMismatch { declared, actual } => {
                write!(
                    f,
                    "LAME 声明的音乐字节长度 {declared} 与实际流长度 {actual} 不一致"
                )
            }
        }
    }
}

impl Error for GaplessSpecError {}

pub fn compute_crc16_ibm(data: &[u8]) -> u16 {
    let mut crc: u16 = 0x0000;
    for &byte in data {
        crc ^= byte as u16;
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

pub fn build_gapless_trim_plan(
    frame_bytes: &[u8],
    policy: GaplessTrimPolicy,
    fallback_audio_frames: Option<u32>,
    actual_stream_bytes: Option<u64>,
) -> Result<GaplessTrimPlan, GaplessSpecError> {
    policy.validate()?;
    let frame_header = MpegFrameHeader::parse(frame_bytes)?;
    let xing = XingHeader::parse_from_frame(frame_bytes, frame_header)?;
    let lame = LameHeader::parse_from_frame(frame_bytes, xing.lame_offset)?;
    let mut warnings = Vec::new();
    if policy.require_info_crc_match && !lame.crc_valid {
        return Err(GaplessSpecError::InfoCrcMismatch {
            expected: lame.info_tag_crc16,
            actual: lame.computed_info_crc16,
        });
    }
    if !lame.crc_valid {
        warnings.push(format!(
            "LAME Info CRC-16 不匹配：期望 0x{:04X}，实际 0x{:04X}",
            lame.info_tag_crc16, lame.computed_info_crc16
        ));
    }
    if lame.encoder_delay_samples > policy.max_encoder_delay {
        return Err(GaplessSpecError::EncoderDelayExceeded {
            actual: lame.encoder_delay_samples,
            limit: policy.max_encoder_delay,
        });
    }
    if lame.encoder_padding_samples > policy.max_encoder_padding {
        return Err(GaplessSpecError::EncoderPaddingExceeded {
            actual: lame.encoder_padding_samples,
            limit: policy.max_encoder_padding,
        });
    }
    if let Some(actual) = actual_stream_bytes
        && lame.music_length_bytes > 0
        && (lame.music_length_bytes as u64) != actual
    {
        return Err(GaplessSpecError::StreamLengthMismatch {
            declared: lame.music_length_bytes,
            actual,
        });
    }
    let raw_frames = match xing.frame_count.or(fallback_audio_frames) {
        Some(count) => count,
        None => return Err(GaplessSpecError::MissingFrameCount),
    };
    let audio_frame_count = if policy.exclude_xing_frame_from_audio && xing.frame_count.is_some() {
        raw_frames.saturating_sub(1)
    } else {
        raw_frames
    };
    if audio_frame_count == 0 {
        return Err(GaplessSpecError::ZeroAudioFrames);
    }
    let samples_per_frame = frame_header.samples_per_frame();
    let raw_total_samples = (audio_frame_count as u64)
        .checked_mul(samples_per_frame as u64)
        .ok_or(GaplessSpecError::ArithmeticOverflow {
            context: "音频总采样数",
        })?;
    let leading_trim_samples = (lame.encoder_delay_samples as u64)
        .checked_add(policy.decoder_delay_samples as u64)
        .ok_or(GaplessSpecError::ArithmeticOverflow {
            context: "前导裁切采样数",
        })?;
    let trailing_trim_samples = match policy.padding_mode {
        PaddingTrimMode::ExactEncoderPadding => lame.encoder_padding_samples as u64,
        PaddingTrimMode::CompensateDecoderDelay => (lame.encoder_padding_samples as u64)
            .saturating_sub(policy.decoder_delay_samples as u64),
    };
    let total_trim = leading_trim_samples
        .checked_add(trailing_trim_samples)
        .ok_or(GaplessSpecError::ArithmeticOverflow {
            context: "总裁切采样数",
        })?;
    if total_trim >= raw_total_samples {
        return Err(GaplessSpecError::TrimExceedsTotalSamples {
            total: raw_total_samples,
            leading: leading_trim_samples,
            trailing: trailing_trim_samples,
        });
    }
    let start_sample_inclusive = leading_trim_samples;
    let end_sample_exclusive = raw_total_samples - trailing_trim_samples;
    let effective_samples = end_sample_exclusive - start_sample_inclusive;
    let duration_ns = (effective_samples as u128)
        .checked_mul(1_000_000_000u128)
        .ok_or(GaplessSpecError::ArithmeticOverflow {
            context: "有效时长纳秒转换",
        })?
        / (frame_header.sample_rate_hz as u128);
    Ok(GaplessTrimPlan {
        sample_rate_hz: frame_header.sample_rate_hz,
        samples_per_frame,
        audio_frame_count,
        raw_total_samples,
        encoder_delay_samples: lame.encoder_delay_samples,
        encoder_padding_samples: lame.encoder_padding_samples,
        decoder_delay_samples: policy.decoder_delay_samples,
        leading_trim_samples,
        trailing_trim_samples,
        start_sample_inclusive,
        end_sample_exclusive,
        effective_samples,
        duration_ns,
        crc_valid: lame.crc_valid,
        music_length_bytes: lame.music_length_bytes,
        warnings,
    })
}

pub fn audit_album_gapless(
    tracks: &[TrackTrimInput<'_>],
    policy: GaplessTrimPolicy,
) -> Result<AlbumGaplessAudit, GaplessSpecError> {
    policy.validate()?;
    let mut plans = BTreeMap::new();
    let mut crc_failed_tracks = BTreeSet::new();
    let mut warned_tracks = BTreeSet::new();
    let mut total_effective_samples = 0u128;
    let mut total_leading_trim = 0u128;
    let mut total_trailing_trim = 0u128;
    let mut total_duration_ns = 0u128;
    for track in tracks {
        if track.track_id.trim().is_empty() {
            return Err(GaplessSpecError::EmptyTrackId);
        }
        if plans.contains_key(&track.track_id) {
            return Err(GaplessSpecError::DuplicateTrackId {
                track_id: track.track_id.clone(),
            });
        }
        let plan = build_gapless_trim_plan(
            track.xing_frame_bytes,
            policy,
            track.fallback_audio_frames,
            track.actual_stream_bytes,
        )?;
        if !plan.crc_valid {
            crc_failed_tracks.insert(track.track_id.clone());
        }
        if !plan.warnings.is_empty() {
            warned_tracks.insert(track.track_id.clone());
        }
        total_effective_samples = total_effective_samples
            .checked_add(plan.effective_samples as u128)
            .ok_or(GaplessSpecError::ArithmeticOverflow {
                context: "专辑总有效采样数",
            })?;
        total_leading_trim = total_leading_trim
            .checked_add(plan.leading_trim_samples as u128)
            .ok_or(GaplessSpecError::ArithmeticOverflow {
                context: "专辑总前导裁切数",
            })?;
        total_trailing_trim = total_trailing_trim
            .checked_add(plan.trailing_trim_samples as u128)
            .ok_or(GaplessSpecError::ArithmeticOverflow {
                context: "专辑总尾部裁切数",
            })?;
        total_duration_ns = total_duration_ns.checked_add(plan.duration_ns).ok_or(
            GaplessSpecError::ArithmeticOverflow {
                context: "专辑总时长纳秒",
            },
        )?;
        plans.insert(track.track_id.clone(), plan);
    }
    Ok(AlbumGaplessAudit {
        plans,
        total_effective_samples,
        total_leading_trim,
        total_trailing_trim,
        total_duration_ns,
        crc_failed_tracks,
        warned_tracks,
    })
}

fn lookup_bitrate_kbps(version: MpegVersion, index: u8) -> Result<u16, GaplessSpecError> {
    let table: [u16; 14] = match version {
        MpegVersion::Mpeg1 => [
            32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
        ],
        MpegVersion::Mpeg2 | MpegVersion::Mpeg25 => {
            [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160]
        }
    };
    if index == 0 || index >= 15 {
        return Err(GaplessSpecError::InvalidBitrateIndex { index });
    }
    Ok(table[(index - 1) as usize])
}

fn lookup_sample_rate_hz(version: MpegVersion, index: u8) -> Result<u32, GaplessSpecError> {
    let table: [u32; 3] = match version {
        MpegVersion::Mpeg1 => [44_100, 48_000, 32_000],
        MpegVersion::Mpeg2 => [22_050, 24_000, 16_000],
        MpegVersion::Mpeg25 => [11_025, 12_000, 8_000],
    };
    if index >= 3 {
        return Err(GaplessSpecError::InvalidSampleRateIndex { index });
    }
    Ok(table[index as usize])
}

fn read_u16_be(bytes: &[u8], offset: usize) -> Result<u16, GaplessSpecError> {
    if bytes.len() < offset + 2 {
        return Err(GaplessSpecError::LameHeaderTruncated {
            offset,
            actual: bytes.len(),
            needed: offset + 2,
        });
    }
    Ok(u16::from_be_bytes([bytes[offset], bytes[offset + 1]]))
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Result<u32, GaplessSpecError> {
    if bytes.len() < offset + 4 {
        return Err(GaplessSpecError::XingHeaderTruncated {
            offset,
            actual: bytes.len(),
            needed: offset + 4,
        });
    }
    Ok(u32::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]))
}

fn validate_toc_monotonic(toc: &[u8; XING_TOC_LEN]) -> Result<(), GaplessSpecError> {
    for idx in 1..XING_TOC_LEN {
        if toc[idx] < toc[idx - 1] {
            return Err(GaplessSpecError::TocNotMonotonic {
                index: idx,
                prev: toc[idx - 1],
                curr: toc[idx],
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
