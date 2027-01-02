use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mp3Id3LameSpecError {
    BufferTooShort {
        expected: usize,
        actual: usize,
    },
    InvalidId3Magic,
    UnsupportedId3Version {
        major: u8,
        minor: u8,
    },
    InvalidSynchsafeByte {
        index: usize,
        value: u8,
    },
    TagSizeOverflow,
    TagExceedsBuffer {
        tag_end: usize,
        buffer_len: usize,
    },
    InvalidFrameId {
        offset: usize,
    },
    FrameExceedsTag {
        frame_id: String,
        frame_end: usize,
        tag_end: usize,
    },
    InvalidFrameSize {
        frame_id: String,
    },
    InvalidTextEncoding {
        frame_id: String,
        encoding: u8,
    },
    InvalidUtf8 {
        frame_id: String,
    },
    InvalidUtf16 {
        frame_id: String,
    },
    InvalidMpegSync,
    UnsupportedMpegVersion {
        version_bits: u8,
    },
    UnsupportedMpegLayer {
        layer_bits: u8,
    },
    InvalidBitrateIndex {
        index: u8,
    },
    InvalidSampleRateIndex {
        index: u8,
    },
    InvalidXingMagic,
    InvalidLameTag,
    InvalidGaplessRange {
        encoder_delay: u16,
        encoder_padding: u16,
        total_pcm_samples: u64,
    },
    SampleRateZero,
    IntegerOverflow,
}

impl fmt::Display for Mp3Id3LameSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort { expected, actual } => {
                write!(
                    f,
                    "缓冲区长度不足：需要 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidId3Magic => write!(f, "无效的 ID3v2 文件头标识"),
            Self::UnsupportedId3Version { major, minor } => {
                write!(f, "不支持的 ID3v2 版本：{major}.{minor}")
            }
            Self::InvalidSynchsafeByte { index, value } => {
                write!(
                    f,
                    "Synchsafe 整数字节非法：索引 {index} 的值为 0x{value:02X}"
                )
            }
            Self::TagSizeOverflow => write!(f, "ID3v2.4 标签尺寸超出 28 位 Synchsafe 整数上限"),
            Self::TagExceedsBuffer {
                tag_end,
                buffer_len,
            } => write!(
                f,
                "ID3v2.4 标签越界：结束偏移 {tag_end} 超过缓冲区长度 {buffer_len}"
            ),
            Self::InvalidFrameId { offset } => {
                write!(f, "偏移 {offset} 处的 ID3v2.4 帧标识非法")
            }
            Self::FrameExceedsTag {
                frame_id,
                frame_end,
                tag_end,
            } => write!(
                f,
                "帧 {frame_id} 越界：结束偏移 {frame_end} 超过标签边界 {tag_end}"
            ),
            Self::InvalidFrameSize { frame_id } => {
                write!(f, "帧 {frame_id} 的尺寸字段非法")
            }
            Self::InvalidTextEncoding { frame_id, encoding } => {
                write!(f, "帧 {frame_id} 使用了未知文本编码：{encoding}")
            }
            Self::InvalidUtf8 { frame_id } => {
                write!(f, "帧 {frame_id} 包含无效的 UTF-8 文本")
            }
            Self::InvalidUtf16 { frame_id } => {
                write!(f, "帧 {frame_id} 包含无效的 UTF-16 文本")
            }
            Self::InvalidMpegSync => write!(f, "未找到有效的 MPEG 帧同步字"),
            Self::UnsupportedMpegVersion { version_bits } => {
                write!(f, "不支持的 MPEG 版本位：{version_bits}")
            }
            Self::UnsupportedMpegLayer { layer_bits } => {
                write!(f, "仅支持 MPEG Layer III，收到层位：{layer_bits}")
            }
            Self::InvalidBitrateIndex { index } => write!(f, "非法的 MPEG 比特率索引：{index}"),
            Self::InvalidSampleRateIndex { index } => {
                write!(f, "非法的 MPEG 采样率索引：{index}")
            }
            Self::InvalidXingMagic => write!(f, "未检测到有效的 Xing 或 Info 头标识"),
            Self::InvalidLameTag => write!(f, "LAME 扩展标签缺失或长度不足"),
            Self::InvalidGaplessRange {
                encoder_delay,
                encoder_padding,
                total_pcm_samples,
            } => write!(
                f,
                "无缝播放裁剪范围非法：编码延迟 {encoder_delay} 与填充 {encoder_padding} 超过总采样数 {total_pcm_samples}"
            ),
            Self::SampleRateZero => write!(f, "采样率不能为 0"),
            Self::IntegerOverflow => write!(f, "解析过程中发生整数溢出"),
        }
    }
}

impl Error for Mp3Id3LameSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Id3v24Flags {
    pub unsynchronisation: bool,
    pub extended_header: bool,
    pub experimental: bool,
    pub footer_present: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id3v24Header {
    pub major_version: u8,
    pub minor_version: u8,
    pub flags: Id3v24Flags,
    pub tag_body_size: u32,
    pub footer_present: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id3v24FrameHeader {
    pub id: String,
    pub size: u32,
    pub status_flags: u8,
    pub format_flags: u8,
    pub unsynchronised: bool,
    pub data_length_indicator: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id3v24Frame {
    pub header: Id3v24FrameHeader,
    pub payload: Vec<u8>,
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id3v24Tag {
    pub header: Id3v24Header,
    pub extended_header_size: u32,
    pub frames: Vec<Id3v24Frame>,
    pub text_frames: BTreeMap<String, Vec<String>>,
    pub total_bytes: usize,
    pub audio_data_offset: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpegVersion {
    V1,
    V2,
    V25,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelMode {
    Stereo,
    JointStereo,
    DualChannel,
    Mono,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpegFrameHeader {
    pub version: MpegVersion,
    pub layer: u8,
    pub crc_protected: bool,
    pub bitrate_kbps: u32,
    pub sample_rate_hz: u32,
    pub padding: bool,
    pub channel_mode: ChannelMode,
    pub frame_size_bytes: usize,
    pub samples_per_frame: u32,
    pub side_info_size: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XingHeaderKind {
    Xing,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XingHeader {
    pub kind: XingHeaderKind,
    pub flags: u32,
    pub frame_count: Option<u32>,
    pub byte_count: Option<u32>,
    pub toc: Option<[u8; 100]>,
    pub quality: Option<u32>,
    pub lame_offset: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LameReplayGain {
    pub peak_amplitude: f32,
    pub track_gain_db: Option<f32>,
    pub album_gain_db: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LameTag {
    pub encoder_string: String,
    pub tag_revision: u8,
    pub vbr_method: u8,
    pub lowpass_hz: u32,
    pub replay_gain: LameReplayGain,
    pub encoder_delay: u16,
    pub encoder_padding: u16,
    pub source_sample_rate_code: u8,
    pub music_length_bytes: u32,
    pub music_crc: u16,
    pub tag_crc: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mp3GaplessSpan {
    pub total_encoded_frames: u32,
    pub samples_per_frame: u32,
    pub sample_rate_hz: u32,
    pub raw_total_samples: u64,
    pub encoder_delay: u16,
    pub encoder_padding: u16,
    pub effective_start_sample: u64,
    pub effective_end_sample: u64,
    pub playable_samples: u64,
    pub playable_duration_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp3GaplessWindow {
    pub sample_index: u64,
    pub frame_index: u32,
    pub in_frame_offset: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mp3ContainerAudit {
    pub id3_tag: Option<Id3v24Tag>,
    pub first_mpeg_header: MpegFrameHeader,
    pub xing_header: Option<XingHeader>,
    pub lame_tag: Option<LameTag>,
    pub gapless_span: Option<Mp3GaplessSpan>,
    pub audio_start_offset: usize,
    pub payload_flags: BTreeSet<String>,
}

pub fn is_valid_synchsafe_u32(bytes: [u8; 4]) -> bool {
    bytes.iter().all(|b| (b & 0x80) == 0)
}

pub fn decode_synchsafe_u32(bytes: [u8; 4]) -> Result<u32, Mp3Id3LameSpecError> {
    for (index, &value) in bytes.iter().enumerate() {
        if (value & 0x80) != 0 {
            return Err(Mp3Id3LameSpecError::InvalidSynchsafeByte { index, value });
        }
    }
    Ok(((bytes[0] as u32) << 21)
        | ((bytes[1] as u32) << 14)
        | ((bytes[2] as u32) << 7)
        | (bytes[3] as u32))
}

pub fn encode_synchsafe_u32(value: u32) -> Result<[u8; 4], Mp3Id3LameSpecError> {
    if value > 0x0FFF_FFFF {
        return Err(Mp3Id3LameSpecError::TagSizeOverflow);
    }
    Ok([
        ((value >> 21) & 0x7F) as u8,
        ((value >> 14) & 0x7F) as u8,
        ((value >> 7) & 0x7F) as u8,
        (value & 0x7F) as u8,
    ])
}

pub fn remove_unsynchronisation(input: &[u8]) -> Vec<u8> {
    let mut output = Vec::with_capacity(input.len());
    let mut index = 0usize;
    while index < input.len() {
        let byte = input[index];
        output.push(byte);
        if byte == 0xFF && index + 1 < input.len() && input[index + 1] == 0x00 {
            let next_after_zero = input.get(index + 2).copied();
            if matches!(next_after_zero, Some(0x00) | Some(0xE0..=0xFF))
                || next_after_zero.is_none()
            {
                index += 2;
                continue;
            }
        }
        index += 1;
    }
    output
}

pub fn parse_id3v24_header(data: &[u8]) -> Result<Id3v24Header, Mp3Id3LameSpecError> {
    if data.len() < 10 {
        return Err(Mp3Id3LameSpecError::BufferTooShort {
            expected: 10,
            actual: data.len(),
        });
    }
    if &data[0..3] != b"ID3" {
        return Err(Mp3Id3LameSpecError::InvalidId3Magic);
    }
    let major_version = data[3];
    let minor_version = data[4];
    if major_version != 4 {
        return Err(Mp3Id3LameSpecError::UnsupportedId3Version {
            major: major_version,
            minor: minor_version,
        });
    }
    let flag_byte = data[5];
    let flags = Id3v24Flags {
        unsynchronisation: (flag_byte & 0x80) != 0,
        extended_header: (flag_byte & 0x40) != 0,
        experimental: (flag_byte & 0x20) != 0,
        footer_present: (flag_byte & 0x10) != 0,
    };
    let tag_body_size = decode_synchsafe_u32([data[6], data[7], data[8], data[9]])?;
    Ok(Id3v24Header {
        major_version,
        minor_version,
        flags,
        tag_body_size,
        footer_present: flags.footer_present,
    })
}

fn is_valid_frame_id_byte(byte: u8) -> bool {
    byte.is_ascii_uppercase() || byte.is_ascii_digit()
}

pub fn decode_id3v24_text(frame_id: &str, payload: &[u8]) -> Result<String, Mp3Id3LameSpecError> {
    if payload.is_empty() {
        return Err(Mp3Id3LameSpecError::InvalidFrameSize {
            frame_id: frame_id.to_string(),
        });
    }
    let encoding = payload[0];
    let raw = &payload[1..];
    match encoding {
        0 => {
            let trimmed = strip_trailing_nul_u8(raw);
            Ok(trimmed.iter().map(|&b| b as char).collect())
        }
        1 => decode_utf16_with_bom(frame_id, raw),
        2 => decode_utf16_bytes(frame_id, raw, true),
        3 => {
            let trimmed = strip_trailing_nul_u8(raw);
            let text =
                std::str::from_utf8(trimmed).map_err(|_| Mp3Id3LameSpecError::InvalidUtf8 {
                    frame_id: frame_id.to_string(),
                })?;
            Ok(text.to_string())
        }
        _ => Err(Mp3Id3LameSpecError::InvalidTextEncoding {
            frame_id: frame_id.to_string(),
            encoding,
        }),
    }
}

fn strip_trailing_nul_u8(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == 0 {
        end -= 1;
    }
    &bytes[..end]
}

fn decode_utf16_with_bom(frame_id: &str, bytes: &[u8]) -> Result<String, Mp3Id3LameSpecError> {
    if bytes.is_empty() {
        return Ok(String::new());
    }
    if bytes.len() < 2 {
        return Err(Mp3Id3LameSpecError::InvalidUtf16 {
            frame_id: frame_id.to_string(),
        });
    }
    let (big_endian, body) = if bytes[0] == 0xFE && bytes[1] == 0xFF {
        (true, &bytes[2..])
    } else if bytes[0] == 0xFF && bytes[1] == 0xFE {
        (false, &bytes[2..])
    } else {
        return Err(Mp3Id3LameSpecError::InvalidUtf16 {
            frame_id: frame_id.to_string(),
        });
    };
    decode_utf16_bytes(frame_id, body, big_endian)
}

fn decode_utf16_bytes(
    frame_id: &str,
    bytes: &[u8],
    big_endian: bool,
) -> Result<String, Mp3Id3LameSpecError> {
    if !bytes.len().is_multiple_of(2) {
        return Err(Mp3Id3LameSpecError::InvalidUtf16 {
            frame_id: frame_id.to_string(),
        });
    }
    let mut units = Vec::with_capacity(bytes.len() / 2);
    for chunk in bytes.chunks_exact(2) {
        let unit = if big_endian {
            u16::from_be_bytes([chunk[0], chunk[1]])
        } else {
            u16::from_le_bytes([chunk[0], chunk[1]])
        };
        units.push(unit);
    }
    while units.last() == Some(&0) {
        units.pop();
    }
    String::from_utf16(&units).map_err(|_| Mp3Id3LameSpecError::InvalidUtf16 {
        frame_id: frame_id.to_string(),
    })
}

pub fn parse_id3v24_tag(data: &[u8]) -> Result<Id3v24Tag, Mp3Id3LameSpecError> {
    let header = parse_id3v24_header(data)?;
    let footer_bytes = if header.footer_present {
        10usize
    } else {
        0usize
    };
    let body_size = header.tag_body_size as usize;
    let body_end = 10usize
        .checked_add(body_size)
        .ok_or(Mp3Id3LameSpecError::IntegerOverflow)?;
    let total_bytes = body_end
        .checked_add(footer_bytes)
        .ok_or(Mp3Id3LameSpecError::IntegerOverflow)?;
    if total_bytes > data.len() {
        return Err(Mp3Id3LameSpecError::TagExceedsBuffer {
            tag_end: total_bytes,
            buffer_len: data.len(),
        });
    }

    let raw_body = &data[10..body_end];
    let body_storage: Vec<u8>;
    let body = if header.flags.unsynchronisation {
        body_storage = remove_unsynchronisation(raw_body);
        body_storage.as_slice()
    } else {
        raw_body
    };

    let mut cursor = 0usize;
    let mut extended_header_size = 0u32;
    if header.flags.extended_header {
        if body.len() < 4 {
            return Err(Mp3Id3LameSpecError::BufferTooShort {
                expected: 4,
                actual: body.len(),
            });
        }
        let ext_size = decode_synchsafe_u32([body[0], body[1], body[2], body[3]])?;
        let ext_len = ext_size as usize;
        if ext_len < 6 || ext_len > body.len() {
            return Err(Mp3Id3LameSpecError::TagExceedsBuffer {
                tag_end: ext_len,
                buffer_len: body.len(),
            });
        }
        extended_header_size = ext_size;
        cursor = ext_len;
    }

    let mut frames = Vec::new();
    let mut text_frames: BTreeMap<String, Vec<String>> = BTreeMap::new();

    while cursor + 10 <= body.len() {
        if body[cursor..cursor + 4] == [0, 0, 0, 0] {
            break;
        }
        let id_bytes = &body[cursor..cursor + 4];
        if !id_bytes.iter().all(|&b| is_valid_frame_id_byte(b)) {
            return Err(Mp3Id3LameSpecError::InvalidFrameId { offset: cursor });
        }
        let id = id_bytes.iter().map(|&b| b as char).collect::<String>();
        let frame_size = decode_synchsafe_u32([
            body[cursor + 4],
            body[cursor + 5],
            body[cursor + 6],
            body[cursor + 7],
        ])?;
        let status_flags = body[cursor + 8];
        let format_flags = body[cursor + 9];
        let unsynchronised = (format_flags & 0x02) != 0;
        let data_length_indicator = (format_flags & 0x01) != 0;

        let payload_start = cursor + 10;
        let payload_end = payload_start
            .checked_add(frame_size as usize)
            .ok_or(Mp3Id3LameSpecError::IntegerOverflow)?;
        if payload_end > body.len() {
            return Err(Mp3Id3LameSpecError::FrameExceedsTag {
                frame_id: id,
                frame_end: payload_end,
                tag_end: body.len(),
            });
        }

        let raw_payload = &body[payload_start..payload_end];
        let cleaned_storage: Vec<u8>;
        let after_unsync = if unsynchronised && !header.flags.unsynchronisation {
            cleaned_storage = remove_unsynchronisation(raw_payload);
            cleaned_storage.as_slice()
        } else {
            raw_payload
        };

        let payload = if data_length_indicator {
            if after_unsync.len() < 4 {
                return Err(Mp3Id3LameSpecError::InvalidFrameSize { frame_id: id });
            }
            let _ = decode_synchsafe_u32([
                after_unsync[0],
                after_unsync[1],
                after_unsync[2],
                after_unsync[3],
            ])?;
            after_unsync[4..].to_vec()
        } else {
            after_unsync.to_vec()
        };

        let text = if id.starts_with('T') {
            let decoded = decode_id3v24_text(&id, &payload)?;
            text_frames
                .entry(id.clone())
                .or_default()
                .push(decoded.clone());
            Some(decoded)
        } else {
            None
        };

        frames.push(Id3v24Frame {
            header: Id3v24FrameHeader {
                id,
                size: frame_size,
                status_flags,
                format_flags,
                unsynchronised,
                data_length_indicator,
            },
            payload,
            text,
        });
        cursor = payload_end;
    }

    Ok(Id3v24Tag {
        header,
        extended_header_size,
        frames,
        text_frames,
        total_bytes,
        audio_data_offset: total_bytes,
    })
}

fn layer3_bitrate_kbps(version: MpegVersion, index: u8) -> Result<u32, Mp3Id3LameSpecError> {
    let table_v1 = [
        0u32, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0,
    ];
    let table_v2 = [
        0u32, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0,
    ];
    let table = match version {
        MpegVersion::V1 => table_v1,
        MpegVersion::V2 | MpegVersion::V25 => table_v2,
    };
    let value = table[index as usize];
    if value == 0 {
        return Err(Mp3Id3LameSpecError::InvalidBitrateIndex { index });
    }
    Ok(value)
}

fn mpeg_sample_rate_hz(version: MpegVersion, index: u8) -> Result<u32, Mp3Id3LameSpecError> {
    let table = match version {
        MpegVersion::V1 => [44_100u32, 48_000, 32_000, 0],
        MpegVersion::V2 => [22_050u32, 24_000, 16_000, 0],
        MpegVersion::V25 => [11_025u32, 12_000, 8_000, 0],
    };
    let value = table[index as usize];
    if value == 0 {
        return Err(Mp3Id3LameSpecError::InvalidSampleRateIndex { index });
    }
    Ok(value)
}

pub fn parse_mpeg_frame_header(data: &[u8]) -> Result<MpegFrameHeader, Mp3Id3LameSpecError> {
    if data.len() < 4 {
        return Err(Mp3Id3LameSpecError::BufferTooShort {
            expected: 4,
            actual: data.len(),
        });
    }
    let h = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
    if (h >> 21) != 0x7FF {
        return Err(Mp3Id3LameSpecError::InvalidMpegSync);
    }
    let version_bits = ((h >> 19) & 0x03) as u8;
    let version = match version_bits {
        0 => MpegVersion::V25,
        2 => MpegVersion::V2,
        3 => MpegVersion::V1,
        _ => return Err(Mp3Id3LameSpecError::UnsupportedMpegVersion { version_bits }),
    };
    let layer_bits = ((h >> 17) & 0x03) as u8;
    if layer_bits != 1 {
        return Err(Mp3Id3LameSpecError::UnsupportedMpegLayer { layer_bits });
    }
    let crc_protected = ((h >> 16) & 0x01) == 0;
    let bitrate_index = ((h >> 12) & 0x0F) as u8;
    let sample_rate_index = ((h >> 10) & 0x03) as u8;
    let padding = ((h >> 9) & 0x01) != 0;
    let channel_bits = ((h >> 6) & 0x03) as u8;
    let channel_mode = match channel_bits {
        0 => ChannelMode::Stereo,
        1 => ChannelMode::JointStereo,
        2 => ChannelMode::DualChannel,
        _ => ChannelMode::Mono,
    };

    let bitrate_kbps = layer3_bitrate_kbps(version, bitrate_index)?;
    let sample_rate_hz = mpeg_sample_rate_hz(version, sample_rate_index)?;
    let pad_byte = if padding { 1usize } else { 0usize };
    let (frame_size_bytes, samples_per_frame, side_info_size) = match version {
        MpegVersion::V1 => {
            let size =
                (144usize * bitrate_kbps as usize * 1000) / sample_rate_hz as usize + pad_byte;
            let side = if channel_mode == ChannelMode::Mono {
                17
            } else {
                32
            };
            (size, 1152u32, side)
        }
        MpegVersion::V2 | MpegVersion::V25 => {
            let size =
                (72usize * bitrate_kbps as usize * 1000) / sample_rate_hz as usize + pad_byte;
            let side = if channel_mode == ChannelMode::Mono {
                9
            } else {
                17
            };
            (size, 576u32, side)
        }
    };

    Ok(MpegFrameHeader {
        version,
        layer: 3,
        crc_protected,
        bitrate_kbps,
        sample_rate_hz,
        padding,
        channel_mode,
        frame_size_bytes,
        samples_per_frame,
        side_info_size,
    })
}

pub fn parse_xing_header(
    frame_data: &[u8],
    mpeg_header: &MpegFrameHeader,
) -> Result<XingHeader, Mp3Id3LameSpecError> {
    let crc_len = if mpeg_header.crc_protected {
        2usize
    } else {
        0usize
    };
    let xing_offset = 4usize + crc_len + mpeg_header.side_info_size;
    if frame_data.len() < xing_offset + 8 {
        return Err(Mp3Id3LameSpecError::BufferTooShort {
            expected: xing_offset + 8,
            actual: frame_data.len(),
        });
    }
    let kind = match &frame_data[xing_offset..xing_offset + 4] {
        b"Xing" => XingHeaderKind::Xing,
        b"Info" => XingHeaderKind::Info,
        _ => return Err(Mp3Id3LameSpecError::InvalidXingMagic),
    };
    let flags = u32::from_be_bytes([
        frame_data[xing_offset + 4],
        frame_data[xing_offset + 5],
        frame_data[xing_offset + 6],
        frame_data[xing_offset + 7],
    ]);
    let mut cursor = xing_offset + 8;

    let frame_count = if (flags & 0x01) != 0 {
        if cursor + 4 > frame_data.len() {
            return Err(Mp3Id3LameSpecError::BufferTooShort {
                expected: cursor + 4,
                actual: frame_data.len(),
            });
        }
        let val = u32::from_be_bytes([
            frame_data[cursor],
            frame_data[cursor + 1],
            frame_data[cursor + 2],
            frame_data[cursor + 3],
        ]);
        cursor += 4;
        Some(val)
    } else {
        None
    };

    let byte_count = if (flags & 0x02) != 0 {
        if cursor + 4 > frame_data.len() {
            return Err(Mp3Id3LameSpecError::BufferTooShort {
                expected: cursor + 4,
                actual: frame_data.len(),
            });
        }
        let val = u32::from_be_bytes([
            frame_data[cursor],
            frame_data[cursor + 1],
            frame_data[cursor + 2],
            frame_data[cursor + 3],
        ]);
        cursor += 4;
        Some(val)
    } else {
        None
    };

    let toc = if (flags & 0x04) != 0 {
        if cursor + 100 > frame_data.len() {
            return Err(Mp3Id3LameSpecError::BufferTooShort {
                expected: cursor + 100,
                actual: frame_data.len(),
            });
        }
        let mut table = [0u8; 100];
        table.copy_from_slice(&frame_data[cursor..cursor + 100]);
        cursor += 100;
        Some(table)
    } else {
        None
    };

    let quality = if (flags & 0x08) != 0 {
        if cursor + 4 > frame_data.len() {
            return Err(Mp3Id3LameSpecError::BufferTooShort {
                expected: cursor + 4,
                actual: frame_data.len(),
            });
        }
        let val = u32::from_be_bytes([
            frame_data[cursor],
            frame_data[cursor + 1],
            frame_data[cursor + 2],
            frame_data[cursor + 3],
        ]);
        cursor += 4;
        Some(val)
    } else {
        None
    };

    Ok(XingHeader {
        kind,
        flags,
        frame_count,
        byte_count,
        toc,
        quality,
        lame_offset: cursor,
    })
}

fn decode_replay_gain_field(raw: u16) -> Option<f32> {
    let name = (raw >> 13) & 0x07;
    if name == 0 {
        return None;
    }
    let sign = (raw >> 9) & 0x01;
    let magnitude = (raw & 0x01FF) as f32 / 10.0;
    Some(if sign == 1 { -magnitude } else { magnitude })
}

pub fn parse_lame_tag(xing_tail: &[u8]) -> Result<LameTag, Mp3Id3LameSpecError> {
    if xing_tail.len() < 36 {
        return Err(Mp3Id3LameSpecError::InvalidLameTag);
    }
    let encoder_bytes = &xing_tail[0..9];
    if !encoder_bytes.starts_with(b"LAME")
        && !encoder_bytes.starts_with(b"Lavc")
        && !encoder_bytes.starts_with(b"Lavf")
    {
        return Err(Mp3Id3LameSpecError::InvalidLameTag);
    }
    let encoder_string = encoder_bytes
        .iter()
        .take_while(|&&b| b != 0)
        .map(|&b| b as char)
        .collect::<String>();

    let rev_vbr = xing_tail[9];
    let tag_revision = (rev_vbr >> 4) & 0x0F;
    let vbr_method = rev_vbr & 0x0F;
    let lowpass_hz = (xing_tail[10] as u32) * 100;

    let peak_amplitude =
        f32::from_be_bytes([xing_tail[11], xing_tail[12], xing_tail[13], xing_tail[14]]);
    let track_gain_raw = u16::from_be_bytes([xing_tail[15], xing_tail[16]]);
    let album_gain_raw = u16::from_be_bytes([xing_tail[17], xing_tail[18]]);
    let replay_gain = LameReplayGain {
        peak_amplitude,
        track_gain_db: decode_replay_gain_field(track_gain_raw),
        album_gain_db: decode_replay_gain_field(album_gain_raw),
    };

    let source_sample_rate_code = (xing_tail[20] >> 6) & 0x03;

    let d0 = xing_tail[21];
    let d1 = xing_tail[22];
    let d2 = xing_tail[23];
    let encoder_delay = ((d0 as u16) << 4) | ((d1 as u16) >> 4);
    let encoder_padding = (((d1 & 0x0F) as u16) << 8) | (d2 as u16);

    let music_length_bytes =
        u32::from_be_bytes([xing_tail[28], xing_tail[29], xing_tail[30], xing_tail[31]]);
    let music_crc = u16::from_be_bytes([xing_tail[32], xing_tail[33]]);
    let tag_crc = u16::from_be_bytes([xing_tail[34], xing_tail[35]]);

    Ok(LameTag {
        encoder_string,
        tag_revision,
        vbr_method,
        lowpass_hz,
        replay_gain,
        encoder_delay,
        encoder_padding,
        source_sample_rate_code,
        music_length_bytes,
        music_crc,
        tag_crc,
    })
}

pub fn compute_gapless_span(
    total_encoded_frames: u32,
    samples_per_frame: u32,
    sample_rate_hz: u32,
    encoder_delay: u16,
    encoder_padding: u16,
) -> Result<Mp3GaplessSpan, Mp3Id3LameSpecError> {
    if sample_rate_hz == 0 {
        return Err(Mp3Id3LameSpecError::SampleRateZero);
    }
    let raw_total_samples = (total_encoded_frames as u64)
        .checked_mul(samples_per_frame as u64)
        .ok_or(Mp3Id3LameSpecError::IntegerOverflow)?;
    let trim_total = (encoder_delay as u64)
        .checked_add(encoder_padding as u64)
        .ok_or(Mp3Id3LameSpecError::IntegerOverflow)?;
    if trim_total > raw_total_samples {
        return Err(Mp3Id3LameSpecError::InvalidGaplessRange {
            encoder_delay,
            encoder_padding,
            total_pcm_samples: raw_total_samples,
        });
    }
    let effective_start_sample = encoder_delay as u64;
    let effective_end_sample = raw_total_samples - encoder_padding as u64;
    let playable_samples = effective_end_sample - effective_start_sample;
    let playable_duration_ms = (playable_samples as f64) * 1000.0 / (sample_rate_hz as f64);

    Ok(Mp3GaplessSpan {
        total_encoded_frames,
        samples_per_frame,
        sample_rate_hz,
        raw_total_samples,
        encoder_delay,
        encoder_padding,
        effective_start_sample,
        effective_end_sample,
        playable_samples,
        playable_duration_ms,
    })
}

pub fn map_logical_to_encoded_sample(
    span: &Mp3GaplessSpan,
    logical_sample: u64,
) -> Option<Mp3GaplessWindow> {
    if logical_sample >= span.playable_samples || span.samples_per_frame == 0 {
        return None;
    }
    let sample_index = span.effective_start_sample.checked_add(logical_sample)?;
    let spf = span.samples_per_frame as u64;
    let frame_index = u32::try_from(sample_index / spf).ok()?;
    let in_frame_offset = (sample_index % spf) as u32;
    Some(Mp3GaplessWindow {
        sample_index,
        frame_index,
        in_frame_offset,
    })
}

pub fn inspect_mp3_container(data: &[u8]) -> Result<Mp3ContainerAudit, Mp3Id3LameSpecError> {
    let mut payload_flags = BTreeSet::new();
    let (id3_tag, audio_start_offset) = if data.len() >= 3 && &data[0..3] == b"ID3" {
        let tag = parse_id3v24_tag(data)?;
        payload_flags.insert("id3v24".to_string());
        if tag.header.flags.unsynchronisation {
            payload_flags.insert("id3_unsync".to_string());
        }
        if tag.header.flags.extended_header {
            payload_flags.insert("id3_ext_header".to_string());
        }
        if tag.header.footer_present {
            payload_flags.insert("id3_footer".to_string());
        }
        let offset = tag.audio_data_offset;
        (Some(tag), offset)
    } else {
        (None, 0usize)
    };

    let audio = &data[audio_start_offset..];
    let first_mpeg_header = parse_mpeg_frame_header(audio)?;
    payload_flags.insert("mpeg_layer3".to_string());

    let xing_header = match parse_xing_header(audio, &first_mpeg_header) {
        Ok(xing) => {
            match xing.kind {
                XingHeaderKind::Xing => {
                    payload_flags.insert("xing_vbr".to_string());
                }
                XingHeaderKind::Info => {
                    payload_flags.insert("info_cbr".to_string());
                }
            }
            Some(xing)
        }
        Err(_) => None,
    };

    let lame_tag = if let Some(ref xing) = xing_header {
        if xing.lame_offset < audio.len() {
            match parse_lame_tag(&audio[xing.lame_offset..]) {
                Ok(lame) => {
                    payload_flags.insert("lame_gapless".to_string());
                    Some(lame)
                }
                Err(_) => None,
            }
        } else {
            None
        }
    } else {
        None
    };

    let gapless_span = match (&xing_header, &lame_tag) {
        (Some(xing), Some(lame)) => {
            if let Some(frames) = xing.frame_count {
                let span = compute_gapless_span(
                    frames,
                    first_mpeg_header.samples_per_frame,
                    first_mpeg_header.sample_rate_hz,
                    lame.encoder_delay,
                    lame.encoder_padding,
                )?;
                payload_flags.insert("gapless_span_ready".to_string());
                Some(span)
            } else {
                None
            }
        }
        _ => None,
    };

    Ok(Mp3ContainerAudit {
        id3_tag,
        first_mpeg_header,
        xing_header,
        lame_tag,
        gapless_span,
        audio_start_offset,
        payload_flags,
    })
}

#[cfg(test)]
mod tests;
