#[cfg(test)]
mod tests;

use std::error::Error;
use std::fmt;

const CAF_FILE_MAGIC: [u8; 4] = *b"caff";
const CAF_SUPPORTED_VERSION: u16 = 1;
const CAF_FILE_HEADER_BYTES: usize = 8;
const CAF_CHUNK_HEADER_BYTES: usize = 12;
const CAF_DESC_PAYLOAD_BYTES: usize = 32;
const CAF_DATA_EDIT_COUNT_BYTES: usize = 4;
const CAF_STREAMING_UNKNOWN_SIZE: i64 = -1;

const CHUNK_TYPE_DESC: [u8; 4] = *b"desc";
const CHUNK_TYPE_DATA: [u8; 4] = *b"data";
const CHUNK_TYPE_FREE: [u8; 4] = *b"free";
const CHUNK_TYPE_PAKT: [u8; 4] = *b"pakt";
const CHUNK_TYPE_CHAN: [u8; 4] = *b"chan";
const CHUNK_TYPE_KUKI: [u8; 4] = *b"kuki";
const CHUNK_TYPE_INFO: [u8; 4] = *b"info";
const CHUNK_TYPE_STRG: [u8; 4] = *b"strg";
const CHUNK_TYPE_MARK: [u8; 4] = *b"mark";
const CHUNK_TYPE_REGN: [u8; 4] = *b"regn";
const CHUNK_TYPE_INST: [u8; 4] = *b"inst";
const CHUNK_TYPE_MIDI: [u8; 4] = *b"midi";
const CHUNK_TYPE_OVVW: [u8; 4] = *b"ovvw";
const CHUNK_TYPE_PEAK: [u8; 4] = *b"peak";
const CHUNK_TYPE_EDCT: [u8; 4] = *b"edct";
const CHUNK_TYPE_UMID: [u8; 4] = *b"umid";
const CHUNK_TYPE_UUID: [u8; 4] = *b"uuid";

const FORMAT_ID_LPCM: [u8; 4] = *b"lpcm";
const FORMAT_ID_IMA4: [u8; 4] = *b"ima4";
const FORMAT_ID_AAC: [u8; 4] = *b"aac ";
const FORMAT_ID_ULAW: [u8; 4] = *b"ulaw";
const FORMAT_ID_ALAW: [u8; 4] = *b"alaw";
const FORMAT_ID_ALAC: [u8; 4] = *b"alac";
const FORMAT_ID_FLAC: [u8; 4] = *b"flac";
const FORMAT_ID_OPUS: [u8; 4] = *b"opus";
const FORMAT_ID_MP3: [u8; 4] = *b".mp3";

const LPCM_FLAG_IS_FLOAT: u32 = 1 << 0;
const LPCM_FLAG_IS_LITTLE_ENDIAN: u32 = 1 << 1;
const LPCM_KNOWN_FLAGS_MASK: u32 = LPCM_FLAG_IS_FLOAT | LPCM_FLAG_IS_LITTLE_ENDIAN;

pub fn caf_file_header_bytes() -> usize {
    CAF_FILE_HEADER_BYTES
}

pub fn caf_chunk_header_bytes() -> usize {
    CAF_CHUNK_HEADER_BYTES
}

pub fn caf_desc_payload_bytes() -> usize {
    CAF_DESC_PAYLOAD_BYTES
}

pub fn caf_data_edit_count_bytes() -> usize {
    CAF_DATA_EDIT_COUNT_BYTES
}

fn format_fourcc(code: [u8; 4]) -> String {
    let mut out = String::with_capacity(4);
    for byte in code {
        if byte.is_ascii_graphic() || byte == b' ' {
            out.push(char::from(byte));
        } else {
            out.push('?');
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CafSpecError {
    BufferTooShort {
        stage: &'static str,
        expected: usize,
        actual: usize,
    },
    InvalidFileMagic {
        found: [u8; 4],
    },
    UnsupportedFileVersion {
        version: u16,
    },
    NonZeroFileFlags {
        flags: u16,
    },
    InvalidChunkSize {
        chunk_type: [u8; 4],
        declared_size: i64,
    },
    StreamingLengthNotAllowedForChunk {
        chunk_type: [u8; 4],
    },
    ChunkPayloadOutOfBounds {
        chunk_type: [u8; 4],
        payload_offset: u64,
        declared_size: u64,
        buffer_len: u64,
    },
    MissingDescChunk,
    FirstChunkNotDesc {
        found: [u8; 4],
    },
    DuplicateChunk {
        chunk_type: [u8; 4],
    },
    InvalidDescPayloadSize {
        actual: u64,
    },
    InvalidSampleRate {
        sample_rate_bits: u64,
    },
    EmptyFormatId,
    InvalidChannelCount {
        channels: u32,
    },
    InvalidLpcmDescriptor {
        detail: String,
    },
    InvalidDataChunkSize {
        declared_size: i64,
    },
    MissingDataChunk,
    InvalidAlignmentBoundary {
        alignment: u64,
    },
    DataPayloadUnaligned {
        audio_offset: u64,
        alignment: u64,
        remainder: u64,
    },
    AudioLengthPacketMisaligned {
        audio_bytes: u64,
        bytes_per_packet: u32,
        remainder: u64,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    ChunkSizeExceedsSignedLimit {
        size: u64,
    },
}

impl fmt::Display for CafSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort {
                stage,
                expected,
                actual,
            } => write!(
                f,
                "{stage}数据长度不足：至少需要 {expected} 字节，实际仅 {actual} 字节"
            ),
            Self::InvalidFileMagic { found } => write!(
                f,
                "CAF 文件头魔数无效：期望 caff，实际为 {} ({:02X?})",
                format_fourcc(*found),
                found
            ),
            Self::UnsupportedFileVersion { version } => {
                write!(f, "不支持的 CAF 容器版本号：{version}（仅支持版本 1）")
            }
            Self::NonZeroFileFlags { flags } => {
                write!(f, "CAF v1 文件头标志位必须为 0，实际为 0x{flags:04X}")
            }
            Self::InvalidChunkSize {
                chunk_type,
                declared_size,
            } => write!(
                f,
                "块 {} 的声明长度无效：{declared_size}（不能小于 -1）",
                format_fourcc(*chunk_type)
            ),
            Self::StreamingLengthNotAllowedForChunk { chunk_type } => write!(
                f,
                "块 {} 不允许使用 -1 流式未定长语义（仅末尾 data 块允许）",
                format_fourcc(*chunk_type)
            ),
            Self::ChunkPayloadOutOfBounds {
                chunk_type,
                payload_offset,
                declared_size,
                buffer_len,
            } => write!(
                f,
                "块 {} 载荷越界：起始偏移 {payload_offset}，声明长度 {declared_size}，缓冲区总长 {buffer_len}",
                format_fourcc(*chunk_type)
            ),
            Self::MissingDescChunk => write!(f, "CAF 容器缺少必需的 desc 音频格式描述块"),
            Self::FirstChunkNotDesc { found } => write!(
                f,
                "CAF 容器首个块必须为 desc，实际为 {}",
                format_fourcc(*found)
            ),
            Self::DuplicateChunk { chunk_type } => {
                write!(f, "CAF 容器出现重复的唯一块 {}", format_fourcc(*chunk_type))
            }
            Self::InvalidDescPayloadSize { actual } => {
                write!(f, "desc 块载荷长度必须为 32 字节，实际为 {actual} 字节")
            }
            Self::InvalidSampleRate { sample_rate_bits } => write!(
                f,
                "desc 块采样率无效：必须为有限正数（IEEE 754 位模式 0x{sample_rate_bits:016X}）"
            ),
            Self::EmptyFormatId => write!(f, "desc 块格式标识 FormatID 不能为空全零"),
            Self::InvalidChannelCount { channels } => {
                write!(f, "desc 块声道数无效：{channels}（必须大于 0）")
            }
            Self::InvalidLpcmDescriptor { detail } => {
                write!(f, "线性 PCM 描述符校验失败：{detail}")
            }
            Self::InvalidDataChunkSize { declared_size } => write!(
                f,
                "data 块声明长度无效：{declared_size}（定长模式至少需包含 4 字节 EditCount，流式模式必须为 -1）"
            ),
            Self::MissingDataChunk => write!(f, "CAF 容器缺少必需的 data 音频数据块"),
            Self::InvalidAlignmentBoundary { alignment } => {
                write!(f, "对齐边界无效：{alignment}（必须为非零的 2 的幂）")
            }
            Self::DataPayloadUnaligned {
                audio_offset,
                alignment,
                remainder,
            } => write!(
                f,
                "data 块音频起始偏移 {audio_offset} 未对齐到 {alignment} 字节边界（余数 {remainder}）"
            ),
            Self::AudioLengthPacketMisaligned {
                audio_bytes,
                bytes_per_packet,
                remainder,
            } => write!(
                f,
                "data 块音频载荷长度 {audio_bytes} 字节未按每包 {bytes_per_packet} 字节整除（余数 {remainder}）"
            ),
            Self::ArithmeticOverflow { context } => write!(f, "{context}发生整数溢出"),
            Self::ChunkSizeExceedsSignedLimit { size } => {
                write!(f, "块长度 {size} 超出 64 位有符号整数上限")
            }
        }
    }
}

impl Error for CafSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CafFileHeader {
    pub file_version: u16,
    pub file_flags: u16,
}

impl CafFileHeader {
    pub fn v1() -> Self {
        Self {
            file_version: CAF_SUPPORTED_VERSION,
            file_flags: 0,
        }
    }

    pub fn new(file_version: u16, file_flags: u16) -> Result<Self, CafSpecError> {
        let header = Self {
            file_version,
            file_flags,
        };
        header.validate()?;
        Ok(header)
    }

    pub fn validate(&self) -> Result<(), CafSpecError> {
        if self.file_version != CAF_SUPPORTED_VERSION {
            return Err(CafSpecError::UnsupportedFileVersion {
                version: self.file_version,
            });
        }
        if self.file_flags != 0 {
            return Err(CafSpecError::NonZeroFileFlags {
                flags: self.file_flags,
            });
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<[u8; 8], CafSpecError> {
        self.validate()?;
        let mut out = [0u8; CAF_FILE_HEADER_BYTES];
        out[0..4].copy_from_slice(&CAF_FILE_MAGIC);
        out[4..6].copy_from_slice(&self.file_version.to_be_bytes());
        out[6..8].copy_from_slice(&self.file_flags.to_be_bytes());
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, CafSpecError> {
        if bytes.len() < CAF_FILE_HEADER_BYTES {
            return Err(CafSpecError::BufferTooShort {
                stage: "CAF 文件头",
                expected: CAF_FILE_HEADER_BYTES,
                actual: bytes.len(),
            });
        }
        let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if magic != CAF_FILE_MAGIC {
            return Err(CafSpecError::InvalidFileMagic { found: magic });
        }
        let file_version = u16::from_be_bytes([bytes[4], bytes[5]]);
        let file_flags = u16::from_be_bytes([bytes[6], bytes[7]]);
        Self::new(file_version, file_flags)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CafChunkKind {
    Desc,
    Data,
    Free,
    PacketTable,
    ChannelLayout,
    MagicCookie,
    Information,
    Strings,
    Marker,
    Region,
    Instrument,
    Midi,
    Overview,
    Peak,
    EditComments,
    Umid,
    Uuid,
    Unknown([u8; 4]),
}

impl CafChunkKind {
    pub fn from_fourcc(fourcc: [u8; 4]) -> Self {
        match fourcc {
            CHUNK_TYPE_DESC => Self::Desc,
            CHUNK_TYPE_DATA => Self::Data,
            CHUNK_TYPE_FREE => Self::Free,
            CHUNK_TYPE_PAKT => Self::PacketTable,
            CHUNK_TYPE_CHAN => Self::ChannelLayout,
            CHUNK_TYPE_KUKI => Self::MagicCookie,
            CHUNK_TYPE_INFO => Self::Information,
            CHUNK_TYPE_STRG => Self::Strings,
            CHUNK_TYPE_MARK => Self::Marker,
            CHUNK_TYPE_REGN => Self::Region,
            CHUNK_TYPE_INST => Self::Instrument,
            CHUNK_TYPE_MIDI => Self::Midi,
            CHUNK_TYPE_OVVW => Self::Overview,
            CHUNK_TYPE_PEAK => Self::Peak,
            CHUNK_TYPE_EDCT => Self::EditComments,
            CHUNK_TYPE_UMID => Self::Umid,
            CHUNK_TYPE_UUID => Self::Uuid,
            other => Self::Unknown(other),
        }
    }

    pub fn to_fourcc(self) -> [u8; 4] {
        match self {
            Self::Desc => CHUNK_TYPE_DESC,
            Self::Data => CHUNK_TYPE_DATA,
            Self::Free => CHUNK_TYPE_FREE,
            Self::PacketTable => CHUNK_TYPE_PAKT,
            Self::ChannelLayout => CHUNK_TYPE_CHAN,
            Self::MagicCookie => CHUNK_TYPE_KUKI,
            Self::Information => CHUNK_TYPE_INFO,
            Self::Strings => CHUNK_TYPE_STRG,
            Self::Marker => CHUNK_TYPE_MARK,
            Self::Region => CHUNK_TYPE_REGN,
            Self::Instrument => CHUNK_TYPE_INST,
            Self::Midi => CHUNK_TYPE_MIDI,
            Self::Overview => CHUNK_TYPE_OVVW,
            Self::Peak => CHUNK_TYPE_PEAK,
            Self::EditComments => CHUNK_TYPE_EDCT,
            Self::Umid => CHUNK_TYPE_UMID,
            Self::Uuid => CHUNK_TYPE_UUID,
            Self::Unknown(code) => code,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CafChunkHeader {
    pub chunk_type: [u8; 4],
    pub chunk_size: i64,
}

impl CafChunkHeader {
    pub fn new(chunk_type: [u8; 4], chunk_size: i64) -> Result<Self, CafSpecError> {
        let header = Self {
            chunk_type,
            chunk_size,
        };
        header.validate()?;
        Ok(header)
    }

    pub fn kind(&self) -> CafChunkKind {
        CafChunkKind::from_fourcc(self.chunk_type)
    }

    pub fn is_streaming_undetermined(&self) -> bool {
        self.chunk_size == CAF_STREAMING_UNKNOWN_SIZE
    }

    pub fn validate(&self) -> Result<(), CafSpecError> {
        if self.chunk_size < CAF_STREAMING_UNKNOWN_SIZE {
            return Err(CafSpecError::InvalidChunkSize {
                chunk_type: self.chunk_type,
                declared_size: self.chunk_size,
            });
        }
        if self.chunk_size == CAF_STREAMING_UNKNOWN_SIZE && self.chunk_type != CHUNK_TYPE_DATA {
            return Err(CafSpecError::StreamingLengthNotAllowedForChunk {
                chunk_type: self.chunk_type,
            });
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<[u8; 12], CafSpecError> {
        self.validate()?;
        let mut out = [0u8; CAF_CHUNK_HEADER_BYTES];
        out[0..4].copy_from_slice(&self.chunk_type);
        out[4..12].copy_from_slice(&self.chunk_size.to_be_bytes());
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, CafSpecError> {
        if bytes.len() < CAF_CHUNK_HEADER_BYTES {
            return Err(CafSpecError::BufferTooShort {
                stage: "CAF 块头",
                expected: CAF_CHUNK_HEADER_BYTES,
                actual: bytes.len(),
            });
        }
        let chunk_type = [bytes[0], bytes[1], bytes[2], bytes[3]];
        let chunk_size = i64::from_be_bytes([
            bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9], bytes[10], bytes[11],
        ]);
        Self::new(chunk_type, chunk_size)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CafAudioFormatId {
    LinearPcm,
    Ima4,
    Aac,
    MuLaw,
    ALaw,
    Alac,
    Flac,
    Opus,
    Mp3,
    Other([u8; 4]),
}

impl CafAudioFormatId {
    pub fn from_fourcc(fourcc: [u8; 4]) -> Result<Self, CafSpecError> {
        if fourcc == [0u8; 4] {
            return Err(CafSpecError::EmptyFormatId);
        }
        let kind = match fourcc {
            FORMAT_ID_LPCM => Self::LinearPcm,
            FORMAT_ID_IMA4 => Self::Ima4,
            FORMAT_ID_AAC => Self::Aac,
            FORMAT_ID_ULAW => Self::MuLaw,
            FORMAT_ID_ALAW => Self::ALaw,
            FORMAT_ID_ALAC => Self::Alac,
            FORMAT_ID_FLAC => Self::Flac,
            FORMAT_ID_OPUS => Self::Opus,
            FORMAT_ID_MP3 => Self::Mp3,
            other => Self::Other(other),
        };
        Ok(kind)
    }

    pub fn to_fourcc(self) -> [u8; 4] {
        match self {
            Self::LinearPcm => FORMAT_ID_LPCM,
            Self::Ima4 => FORMAT_ID_IMA4,
            Self::Aac => FORMAT_ID_AAC,
            Self::MuLaw => FORMAT_ID_ULAW,
            Self::ALaw => FORMAT_ID_ALAW,
            Self::Alac => FORMAT_ID_ALAC,
            Self::Flac => FORMAT_ID_FLAC,
            Self::Opus => FORMAT_ID_OPUS,
            Self::Mp3 => FORMAT_ID_MP3,
            Self::Other(code) => code,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CafLinearPcmFlags {
    pub is_float: bool,
    pub is_little_endian: bool,
}

impl CafLinearPcmFlags {
    pub fn from_raw(raw: u32) -> Result<Self, CafSpecError> {
        if raw & !LPCM_KNOWN_FLAGS_MASK != 0 {
            return Err(CafSpecError::InvalidLpcmDescriptor {
                detail: format!("包含未定义的 LPCM 标志位 0x{raw:08X}"),
            });
        }
        Ok(Self {
            is_float: raw & LPCM_FLAG_IS_FLOAT != 0,
            is_little_endian: raw & LPCM_FLAG_IS_LITTLE_ENDIAN != 0,
        })
    }

    pub fn to_raw(self) -> u32 {
        let mut raw = 0u32;
        if self.is_float {
            raw |= LPCM_FLAG_IS_FLOAT;
        }
        if self.is_little_endian {
            raw |= LPCM_FLAG_IS_LITTLE_ENDIAN;
        }
        raw
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CafAudioDescription {
    pub sample_rate: f64,
    pub format_id: [u8; 4],
    pub format_flags: u32,
    pub bytes_per_packet: u32,
    pub frames_per_packet: u32,
    pub channels_per_frame: u32,
    pub bits_per_channel: u32,
}

impl CafAudioDescription {
    pub fn new_linear_pcm(
        sample_rate: f64,
        channels_per_frame: u32,
        bits_per_channel: u32,
        flags: CafLinearPcmFlags,
    ) -> Result<Self, CafSpecError> {
        let bytes_per_sample = bits_per_channel.div_ceil(8);
        let bytes_per_packet = bytes_per_sample.checked_mul(channels_per_frame).ok_or(
            CafSpecError::ArithmeticOverflow {
                context: "计算 LPCM 每包字节数",
            },
        )?;
        let desc = Self {
            sample_rate,
            format_id: FORMAT_ID_LPCM,
            format_flags: flags.to_raw(),
            bytes_per_packet,
            frames_per_packet: 1,
            channels_per_frame,
            bits_per_channel,
        };
        desc.validate()?;
        Ok(desc)
    }

    pub fn format_kind(&self) -> Result<CafAudioFormatId, CafSpecError> {
        CafAudioFormatId::from_fourcc(self.format_id)
    }

    pub fn lpcm_flags(&self) -> Result<Option<CafLinearPcmFlags>, CafSpecError> {
        if self.format_id != FORMAT_ID_LPCM {
            return Ok(None);
        }
        CafLinearPcmFlags::from_raw(self.format_flags).map(Some)
    }

    pub fn is_variable_bitrate(&self) -> bool {
        self.bytes_per_packet == 0
    }

    pub fn is_variable_frame_size(&self) -> bool {
        self.frames_per_packet == 0
    }

    pub fn validate(&self) -> Result<(), CafSpecError> {
        if !self.sample_rate.is_finite() || self.sample_rate <= 0.0 {
            return Err(CafSpecError::InvalidSampleRate {
                sample_rate_bits: self.sample_rate.to_bits(),
            });
        }
        let format_kind = self.format_kind()?;
        if self.channels_per_frame == 0 {
            return Err(CafSpecError::InvalidChannelCount {
                channels: self.channels_per_frame,
            });
        }
        if format_kind == CafAudioFormatId::LinearPcm {
            let flags = CafLinearPcmFlags::from_raw(self.format_flags)?;
            if self.frames_per_packet != 1 {
                return Err(CafSpecError::InvalidLpcmDescriptor {
                    detail: format!(
                        "FramesPerPacket 必须为 1，实际为 {}",
                        self.frames_per_packet
                    ),
                });
            }
            if self.bits_per_channel == 0 || self.bits_per_channel > 64 {
                return Err(CafSpecError::InvalidLpcmDescriptor {
                    detail: format!(
                        "BitsPerChannel 必须在 1..=64 范围内，实际为 {}",
                        self.bits_per_channel
                    ),
                });
            }
            if flags.is_float && self.bits_per_channel != 32 && self.bits_per_channel != 64 {
                return Err(CafSpecError::InvalidLpcmDescriptor {
                    detail: format!(
                        "浮点 LPCM 的 BitsPerChannel 仅支持 32 或 64，实际为 {}",
                        self.bits_per_channel
                    ),
                });
            }
            let min_sample_bytes = self.bits_per_channel.div_ceil(8);
            let min_packet_bytes = min_sample_bytes
                .checked_mul(self.channels_per_frame)
                .ok_or(CafSpecError::ArithmeticOverflow {
                    context: "校验 LPCM 最小包长",
                })?;
            if self.bytes_per_packet < min_packet_bytes {
                return Err(CafSpecError::InvalidLpcmDescriptor {
                    detail: format!(
                        "BytesPerPacket 过小：至少需要 {min_packet_bytes} 字节，实际为 {}",
                        self.bytes_per_packet
                    ),
                });
            }
            if !self
                .bytes_per_packet
                .is_multiple_of(self.channels_per_frame)
            {
                return Err(CafSpecError::InvalidLpcmDescriptor {
                    detail: format!(
                        "BytesPerPacket ({}) 必须能被声道数 ({}) 整除",
                        self.bytes_per_packet, self.channels_per_frame
                    ),
                });
            }
        }
        Ok(())
    }

    pub fn encode_payload(&self) -> Result<[u8; 32], CafSpecError> {
        self.validate()?;
        let mut out = [0u8; CAF_DESC_PAYLOAD_BYTES];
        out[0..8].copy_from_slice(&self.sample_rate.to_be_bytes());
        out[8..12].copy_from_slice(&self.format_id);
        out[12..16].copy_from_slice(&self.format_flags.to_be_bytes());
        out[16..20].copy_from_slice(&self.bytes_per_packet.to_be_bytes());
        out[20..24].copy_from_slice(&self.frames_per_packet.to_be_bytes());
        out[24..28].copy_from_slice(&self.channels_per_frame.to_be_bytes());
        out[28..32].copy_from_slice(&self.bits_per_channel.to_be_bytes());
        Ok(out)
    }

    pub fn decode_payload(bytes: &[u8]) -> Result<Self, CafSpecError> {
        if bytes.len() != CAF_DESC_PAYLOAD_BYTES {
            return Err(CafSpecError::InvalidDescPayloadSize {
                actual: bytes.len() as u64,
            });
        }
        let sample_rate = f64::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]);
        let format_id = [bytes[8], bytes[9], bytes[10], bytes[11]];
        let format_flags = u32::from_be_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        let bytes_per_packet = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let frames_per_packet = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        let channels_per_frame = u32::from_be_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
        let bits_per_channel = u32::from_be_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]);
        let desc = Self {
            sample_rate,
            format_id,
            format_flags,
            bytes_per_packet,
            frames_per_packet,
            channels_per_frame,
            bits_per_channel,
        };
        desc.validate()?;
        Ok(desc)
    }

    pub fn encode_chunk(&self) -> Result<Vec<u8>, CafSpecError> {
        let header = CafChunkHeader::new(CHUNK_TYPE_DESC, CAF_DESC_PAYLOAD_BYTES as i64)?;
        let header_bytes = header.encode()?;
        let payload_bytes = self.encode_payload()?;
        let mut out = Vec::with_capacity(CAF_CHUNK_HEADER_BYTES + CAF_DESC_PAYLOAD_BYTES);
        out.extend_from_slice(&header_bytes);
        out.extend_from_slice(&payload_bytes);
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CafDataLengthMode {
    FixedAudioBytes(u64),
    UndeterminedStreaming,
}

impl CafDataLengthMode {
    pub fn declared_chunk_size(self) -> Result<i64, CafSpecError> {
        match self {
            Self::FixedAudioBytes(audio_bytes) => {
                let total = audio_bytes
                    .checked_add(CAF_DATA_EDIT_COUNT_BYTES as u64)
                    .ok_or(CafSpecError::ArithmeticOverflow {
                        context: "计算 data 块声明长度",
                    })?;
                i64::try_from(total)
                    .map_err(|_| CafSpecError::ChunkSizeExceedsSignedLimit { size: total })
            }
            Self::UndeterminedStreaming => Ok(CAF_STREAMING_UNKNOWN_SIZE),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CafDataChunkHeader {
    pub edit_count: u32,
    pub length_mode: CafDataLengthMode,
}

impl CafDataChunkHeader {
    pub fn new_fixed(edit_count: u32, audio_byte_len: u64) -> Result<Self, CafSpecError> {
        let mode = CafDataLengthMode::FixedAudioBytes(audio_byte_len);
        let _ = mode.declared_chunk_size()?;
        Ok(Self {
            edit_count,
            length_mode: mode,
        })
    }

    pub fn new_streaming(edit_count: u32) -> Self {
        Self {
            edit_count,
            length_mode: CafDataLengthMode::UndeterminedStreaming,
        }
    }

    pub fn encode_header_and_edit_count(&self) -> Result<[u8; 16], CafSpecError> {
        let declared_size = self.length_mode.declared_chunk_size()?;
        let chunk_header = CafChunkHeader::new(CHUNK_TYPE_DATA, declared_size)?;
        let raw_chunk_header = chunk_header.encode()?;
        let mut out = [0u8; CAF_CHUNK_HEADER_BYTES + CAF_DATA_EDIT_COUNT_BYTES];
        out[0..12].copy_from_slice(&raw_chunk_header);
        out[12..16].copy_from_slice(&self.edit_count.to_be_bytes());
        Ok(out)
    }

    pub fn decode_from_chunk_slice(bytes: &[u8]) -> Result<(Self, u64), CafSpecError> {
        let chunk_header = CafChunkHeader::decode(bytes)?;
        if chunk_header.chunk_type != CHUNK_TYPE_DATA {
            return Err(CafSpecError::InvalidDataChunkSize {
                declared_size: chunk_header.chunk_size,
            });
        }
        let min_bytes = CAF_CHUNK_HEADER_BYTES + CAF_DATA_EDIT_COUNT_BYTES;
        if bytes.len() < min_bytes {
            return Err(CafSpecError::BufferTooShort {
                stage: "data 块头与 EditCount",
                expected: min_bytes,
                actual: bytes.len(),
            });
        }
        let edit_count = u32::from_be_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        if chunk_header.is_streaming_undetermined() {
            let resolved_audio = (bytes.len() - min_bytes) as u64;
            return Ok((Self::new_streaming(edit_count), resolved_audio));
        }
        if chunk_header.chunk_size < CAF_DATA_EDIT_COUNT_BYTES as i64 {
            return Err(CafSpecError::InvalidDataChunkSize {
                declared_size: chunk_header.chunk_size,
            });
        }
        let declared_payload = chunk_header.chunk_size as u64;
        let available_payload = (bytes.len() - CAF_CHUNK_HEADER_BYTES) as u64;
        if declared_payload > available_payload {
            return Err(CafSpecError::ChunkPayloadOutOfBounds {
                chunk_type: CHUNK_TYPE_DATA,
                payload_offset: CAF_CHUNK_HEADER_BYTES as u64,
                declared_size: declared_payload,
                buffer_len: bytes.len() as u64,
            });
        }
        let audio_bytes = declared_payload - CAF_DATA_EDIT_COUNT_BYTES as u64;
        Ok((Self::new_fixed(edit_count, audio_bytes)?, audio_bytes))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CafChunkRecord {
    pub header: CafChunkHeader,
    pub header_offset: u64,
    pub payload_offset: u64,
    pub effective_payload_len: u64,
}

impl CafChunkRecord {
    pub fn next_chunk_offset(&self) -> Result<u64, CafSpecError> {
        self.payload_offset
            .checked_add(self.effective_payload_len)
            .ok_or(CafSpecError::ArithmeticOverflow {
                context: "计算下一块偏移",
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CafDataChunkInfo {
    pub header_offset: u64,
    pub payload_offset: u64,
    pub audio_data_offset: u64,
    pub edit_count: u32,
    pub length_mode: CafDataLengthMode,
    pub resolved_audio_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CafAlignmentAudit {
    pub audio_data_offset: u64,
    pub target_alignment: u64,
    pub offset_remainder: u64,
    pub is_offset_aligned: bool,
    pub resolved_audio_bytes: u64,
    pub bytes_per_packet: u32,
    pub packet_remainder: u64,
    pub is_packet_aligned: bool,
    pub total_packets: Option<u64>,
    pub total_frames: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CafParsedContainer {
    pub file_header: CafFileHeader,
    pub description: CafAudioDescription,
    pub data_info: CafDataChunkInfo,
    pub chunks: Vec<CafChunkRecord>,
}

impl CafParsedContainer {
    pub fn audit_alignment(
        &self,
        target_alignment: u64,
    ) -> Result<CafAlignmentAudit, CafSpecError> {
        if target_alignment == 0 || !target_alignment.is_power_of_two() {
            return Err(CafSpecError::InvalidAlignmentBoundary {
                alignment: target_alignment,
            });
        }
        let offset_remainder = self.data_info.audio_data_offset % target_alignment;
        let is_offset_aligned = offset_remainder == 0;
        let bpp = self.description.bytes_per_packet;
        let (packet_remainder, is_packet_aligned, total_packets, total_frames) = if bpp > 0 {
            let bpp_u64 = u64::from(bpp);
            let rem = self.data_info.resolved_audio_bytes % bpp_u64;
            let aligned = rem == 0;
            let packets = if aligned {
                Some(self.data_info.resolved_audio_bytes / bpp_u64)
            } else {
                None
            };
            let frames = match (packets, self.description.frames_per_packet) {
                (Some(p), fpp) if fpp > 0 => p.checked_mul(u64::from(fpp)),
                _ => None,
            };
            (rem, aligned, packets, frames)
        } else {
            (0, true, None, None)
        };
        Ok(CafAlignmentAudit {
            audio_data_offset: self.data_info.audio_data_offset,
            target_alignment,
            offset_remainder,
            is_offset_aligned,
            resolved_audio_bytes: self.data_info.resolved_audio_bytes,
            bytes_per_packet: bpp,
            packet_remainder,
            is_packet_aligned,
            total_packets,
            total_frames,
        })
    }

    pub fn verify_strict_alignment(
        &self,
        target_alignment: u64,
    ) -> Result<CafAlignmentAudit, CafSpecError> {
        let audit = self.audit_alignment(target_alignment)?;
        if !audit.is_offset_aligned {
            return Err(CafSpecError::DataPayloadUnaligned {
                audio_offset: audit.audio_data_offset,
                alignment: audit.target_alignment,
                remainder: audit.offset_remainder,
            });
        }
        if !audit.is_packet_aligned {
            return Err(CafSpecError::AudioLengthPacketMisaligned {
                audio_bytes: audit.resolved_audio_bytes,
                bytes_per_packet: audit.bytes_per_packet,
                remainder: audit.packet_remainder,
            });
        }
        Ok(audit)
    }
}

pub fn iterate_caf_chunks(
    bytes: &[u8],
) -> Result<(CafFileHeader, Vec<CafChunkRecord>), CafSpecError> {
    let file_header = CafFileHeader::decode(bytes)?;
    let total_len = bytes.len() as u64;
    let mut cursor = CAF_FILE_HEADER_BYTES as u64;
    let mut records = Vec::new();
    while cursor < total_len {
        let cursor_usize =
            usize::try_from(cursor).map_err(|_| CafSpecError::ArithmeticOverflow {
                context: "转换块偏移索引",
            })?;
        let slice = &bytes[cursor_usize..];
        let header = CafChunkHeader::decode(slice)?;
        let payload_offset = cursor.checked_add(CAF_CHUNK_HEADER_BYTES as u64).ok_or(
            CafSpecError::ArithmeticOverflow {
                context: "计算块载荷起始偏移",
            },
        )?;
        if header.is_streaming_undetermined() {
            let effective_payload_len = total_len - payload_offset;
            records.push(CafChunkRecord {
                header,
                header_offset: cursor,
                payload_offset,
                effective_payload_len,
            });
            break;
        }
        let declared_u64 = header.chunk_size as u64;
        let end_offset =
            payload_offset
                .checked_add(declared_u64)
                .ok_or(CafSpecError::ArithmeticOverflow {
                    context: "计算块载荷结束偏移",
                })?;
        if end_offset > total_len {
            return Err(CafSpecError::ChunkPayloadOutOfBounds {
                chunk_type: header.chunk_type,
                payload_offset,
                declared_size: declared_u64,
                buffer_len: total_len,
            });
        }
        records.push(CafChunkRecord {
            header,
            header_offset: cursor,
            payload_offset,
            effective_payload_len: declared_u64,
        });
        cursor = end_offset;
    }
    Ok((file_header, records))
}

pub fn parse_caf_container(bytes: &[u8]) -> Result<CafParsedContainer, CafSpecError> {
    let (file_header, chunks) = iterate_caf_chunks(bytes)?;
    let first_chunk = chunks.first().ok_or(CafSpecError::MissingDescChunk)?;
    if first_chunk.header.chunk_type != CHUNK_TYPE_DESC {
        return Err(CafSpecError::FirstChunkNotDesc {
            found: first_chunk.header.chunk_type,
        });
    }
    if first_chunk.effective_payload_len != CAF_DESC_PAYLOAD_BYTES as u64 {
        return Err(CafSpecError::InvalidDescPayloadSize {
            actual: first_chunk.effective_payload_len,
        });
    }
    let desc_start = usize::try_from(first_chunk.payload_offset).map_err(|_| {
        CafSpecError::ArithmeticOverflow {
            context: "转换 desc 块偏移",
        }
    })?;
    let desc_end = desc_start + CAF_DESC_PAYLOAD_BYTES;
    let description = CafAudioDescription::decode_payload(&bytes[desc_start..desc_end])?;

    let mut seen_desc = false;
    let mut data_info: Option<CafDataChunkInfo> = None;

    for record in &chunks {
        match record.header.chunk_type {
            CHUNK_TYPE_DESC => {
                if seen_desc {
                    return Err(CafSpecError::DuplicateChunk {
                        chunk_type: CHUNK_TYPE_DESC,
                    });
                }
                seen_desc = true;
            }
            CHUNK_TYPE_DATA => {
                if data_info.is_some() {
                    return Err(CafSpecError::DuplicateChunk {
                        chunk_type: CHUNK_TYPE_DATA,
                    });
                }
                if !record.header.is_streaming_undetermined()
                    && record.header.chunk_size < CAF_DATA_EDIT_COUNT_BYTES as i64
                {
                    return Err(CafSpecError::InvalidDataChunkSize {
                        declared_size: record.header.chunk_size,
                    });
                }
                if record.effective_payload_len < CAF_DATA_EDIT_COUNT_BYTES as u64 {
                    return Err(CafSpecError::BufferTooShort {
                        stage: "data 块 EditCount",
                        expected: CAF_DATA_EDIT_COUNT_BYTES,
                        actual: record.effective_payload_len as usize,
                    });
                }
                let edit_start = usize::try_from(record.payload_offset).map_err(|_| {
                    CafSpecError::ArithmeticOverflow {
                        context: "转换 data 块偏移",
                    }
                })?;
                let edit_count = u32::from_be_bytes([
                    bytes[edit_start],
                    bytes[edit_start + 1],
                    bytes[edit_start + 2],
                    bytes[edit_start + 3],
                ]);
                let resolved_audio_bytes =
                    record.effective_payload_len - CAF_DATA_EDIT_COUNT_BYTES as u64;
                let length_mode = if record.header.is_streaming_undetermined() {
                    CafDataLengthMode::UndeterminedStreaming
                } else {
                    CafDataLengthMode::FixedAudioBytes(resolved_audio_bytes)
                };
                let audio_data_offset = record
                    .payload_offset
                    .checked_add(CAF_DATA_EDIT_COUNT_BYTES as u64)
                    .ok_or(CafSpecError::ArithmeticOverflow {
                        context: "计算音频数据起始偏移",
                    })?;
                data_info = Some(CafDataChunkInfo {
                    header_offset: record.header_offset,
                    payload_offset: record.payload_offset,
                    audio_data_offset,
                    edit_count,
                    length_mode,
                    resolved_audio_bytes,
                });
            }
            _ => {}
        }
    }

    let resolved_data = data_info.ok_or(CafSpecError::MissingDataChunk)?;
    Ok(CafParsedContainer {
        file_header,
        description,
        data_info: resolved_data,
        chunks,
    })
}

pub fn compute_free_chunk_payload_for_alignment(
    current_offset: u64,
    target_alignment: u64,
) -> Result<Option<u64>, CafSpecError> {
    if target_alignment == 0 || !target_alignment.is_power_of_two() {
        return Err(CafSpecError::InvalidAlignmentBoundary {
            alignment: target_alignment,
        });
    }
    let data_prefix = (CAF_CHUNK_HEADER_BYTES + CAF_DATA_EDIT_COUNT_BYTES) as u64;
    let direct_audio_offset =
        current_offset
            .checked_add(data_prefix)
            .ok_or(CafSpecError::ArithmeticOverflow {
                context: "计算直接写入 data 音频偏移",
            })?;
    if direct_audio_offset.is_multiple_of(target_alignment) {
        return Ok(None);
    }
    let with_free_header = direct_audio_offset
        .checked_add(CAF_CHUNK_HEADER_BYTES as u64)
        .ok_or(CafSpecError::ArithmeticOverflow {
            context: "计算插入 free 块后的音频偏移",
        })?;
    let rem = with_free_header % target_alignment;
    let pad = if rem == 0 { 0 } else { target_alignment - rem };
    Ok(Some(pad))
}

pub fn encode_free_chunk(payload_bytes: u64) -> Result<Vec<u8>, CafSpecError> {
    let declared =
        i64::try_from(payload_bytes).map_err(|_| CafSpecError::ChunkSizeExceedsSignedLimit {
            size: payload_bytes,
        })?;
    let header = CafChunkHeader::new(CHUNK_TYPE_FREE, declared)?;
    let header_bytes = header.encode()?;
    let payload_usize =
        usize::try_from(payload_bytes).map_err(|_| CafSpecError::ArithmeticOverflow {
            context: "分配 free 填充块缓冲区",
        })?;
    let total_len = CAF_CHUNK_HEADER_BYTES.checked_add(payload_usize).ok_or(
        CafSpecError::ArithmeticOverflow {
            context: "计算 free 填充块总长",
        },
    )?;
    let mut out = vec![0u8; total_len];
    out[0..CAF_CHUNK_HEADER_BYTES].copy_from_slice(&header_bytes);
    Ok(out)
}

pub fn encode_caf_container(
    description: &CafAudioDescription,
    edit_count: u32,
    audio_payload: &[u8],
    streaming_undetermined: bool,
    data_alignment: Option<u64>,
) -> Result<Vec<u8>, CafSpecError> {
    description.validate()?;
    let file_header = CafFileHeader::v1().encode()?;
    let desc_chunk = description.encode_chunk()?;
    let data_header = if streaming_undetermined {
        CafDataChunkHeader::new_streaming(edit_count)
    } else {
        CafDataChunkHeader::new_fixed(edit_count, audio_payload.len() as u64)?
    };
    let data_prefix = data_header.encode_header_and_edit_count()?;

    let mut out = Vec::new();
    out.extend_from_slice(&file_header);
    out.extend_from_slice(&desc_chunk);

    if let Some(alignment) = data_alignment
        && let Some(free_pad) =
            compute_free_chunk_payload_for_alignment(out.len() as u64, alignment)?
    {
        let free_chunk = encode_free_chunk(free_pad)?;
        out.extend_from_slice(&free_chunk);
    }

    out.extend_from_slice(&data_prefix);
    out.extend_from_slice(audio_payload);
    Ok(out)
}
