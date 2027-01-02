use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const REDBOOK_SAMPLE_RATE_HZ: u32 = 44_100;
const REDBOOK_CHANNELS: u16 = 2;
const REDBOOK_BIT_DEPTH: u16 = 16;
const REDBOOK_BYTES_PER_SAMPLE_FRAME: u64 = 4;
const REDBOOK_FRAMES_PER_SECOND: u32 = 75;
const REDBOOK_SAMPLES_PER_FRAME: u64 = 588;
const REDBOOK_BYTES_PER_FRAME: u64 = 2_352;
const REDBOOK_MIN_TRACK1_PREGAP_FRAMES: u32 = 150;
const REDBOOK_MIN_TRACK_AUDIO_FRAMES: u32 = 300;
const REDBOOK_MAX_TRACKS: u8 = 99;
const REDBOOK_MAX_MINUTES: u8 = 99;
const REDBOOK_DISC_CAPACITY_74_MIN_FRAMES: u32 = 333_000;
const REDBOOK_DISC_CAPACITY_80_MIN_FRAMES: u32 = 360_000;
const DDPID_RECORD_LEN: usize = 128;
const DDPMS_RECORD_LEN: usize = 128;
const PQDESCR_RECORD_LEN: usize = 64;
const CD_TEXT_PACK_PAYLOAD_BYTES: usize = 12;
const CD_TEXT_MAX_FIELD_BYTES: usize = 160;
const CRC32_IEEE_POLY_REVERSED: u32 = 0xEDB8_8320;
const CRC16_CCITT_POLY: u16 = 0x1021;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DdpSpecError {
    InvalidAudioFormat {
        sample_rate_hz: u32,
        channels: u16,
        bit_depth: u16,
    },
    UnalignedSampleOffset {
        sample_offset: u64,
        remainder: u64,
    },
    InvalidImageLength {
        byte_len: u64,
        remainder: u64,
    },
    InvalidTimecode {
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    InvalidTimecodeFormat {
        input: String,
    },
    EmptyTrackList,
    TooManyTracks {
        count: usize,
    },
    InvalidTrackNumberSequence {
        expected: u8,
        actual: u8,
    },
    Track1PregapTooShort {
        actual_frames: u32,
        min_frames: u32,
    },
    SubsequentPregapTooShort {
        track_number: u8,
        actual_frames: u32,
        min_frames: u32,
    },
    TrackDurationTooShort {
        track_number: u8,
        actual_frames: u32,
        min_frames: u32,
    },
    InvalidSubIndex {
        track_number: u8,
        index_number: u8,
        detail: String,
    },
    DiscCapacityExceeded {
        total_frames: u32,
        max_frames: u32,
    },
    InvalidIsrc {
        raw: String,
        reason: String,
    },
    InvalidUpcEan {
        raw: String,
        reason: String,
    },
    RecordLengthMismatch {
        record_type: String,
        expected: usize,
        actual: usize,
    },
    RecordFieldOverflow {
        record_type: String,
        field: String,
        max_len: usize,
        actual_len: usize,
    },
    RecordFieldNonAscii {
        record_type: String,
        field: String,
    },
    RecordParseError {
        record_type: String,
        detail: String,
    },
    CdTextCharsetViolation {
        track_number: u8,
        field: String,
        ch: char,
    },
    CdTextFieldTooLong {
        track_number: u8,
        field: String,
        byte_len: usize,
        max_len: usize,
    },
    DuplicateCdTextTrack {
        track_number: u8,
    },
    ManifestVerificationFailed {
        file_name: String,
        expected_crc: String,
        actual_crc: String,
    },
    ArithmeticOverflow {
        context: String,
    },
}

impl fmt::Display for DdpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAudioFormat {
                sample_rate_hz,
                channels,
                bit_depth,
            } => write!(
                f,
                "音频格式不符合红皮书 CD-DA 规范：当前为 {sample_rate_hz} Hz / {channels} 声道 / {bit_depth} 位，要求为 44100 Hz / 2 声道 / 16 位"
            ),
            Self::UnalignedSampleOffset {
                sample_offset,
                remainder,
            } => write!(
                f,
                "采样偏移 {sample_offset} 未对齐到 588 采样/帧边界，余数为 {remainder}"
            ),
            Self::InvalidImageLength {
                byte_len,
                remainder,
            } => write!(
                f,
                "音频镜像字节长度 {byte_len} 未对齐到 2352 字节/扇区边界，余数为 {remainder}"
            ),
            Self::InvalidTimecode {
                minutes,
                seconds,
                frames,
            } => write!(
                f,
                "时间码 {minutes:02}:{seconds:02}:{frames:02} 超出红皮书合法范围（分 00-99、秒 00-59、帧 00-74）"
            ),
            Self::InvalidTimecodeFormat { input } => {
                write!(f, "时间码格式无效：{input}，期望格式为 MM:SS:FF")
            }
            Self::EmptyTrackList => write!(f, "母带工程不包含任何音轨，无法构建 DDP 镜像"),
            Self::TooManyTracks { count } => {
                write!(f, "音轨数量 {count} 超过红皮书上限 99 轨")
            }
            Self::InvalidTrackNumberSequence { expected, actual } => {
                write!(
                    f,
                    "音轨编号不连续：期望第 {expected} 轨，实际为第 {actual} 轨"
                )
            }
            Self::Track1PregapTooShort {
                actual_frames,
                min_frames,
            } => write!(
                f,
                "第 1 轨 Index 00 预间隙不足：当前 {actual_frames} 帧，红皮书硬约束至少 {min_frames} 帧（2 秒）"
            ),
            Self::SubsequentPregapTooShort {
                track_number,
                actual_frames,
                min_frames,
            } => write!(
                f,
                "第 {track_number} 轨 Index 00 预间隙不足：当前 {actual_frames} 帧，策略要求至少 {min_frames} 帧"
            ),
            Self::TrackDurationTooShort {
                track_number,
                actual_frames,
                min_frames,
            } => write!(
                f,
                "第 {track_number} 轨 Index 01 有效时长过短：当前 {actual_frames} 帧，红皮书硬约束至少 {min_frames} 帧（4 秒）"
            ),
            Self::InvalidSubIndex {
                track_number,
                index_number,
                detail,
            } => write!(
                f,
                "第 {track_number} 轨子索引 Index {index_number:02} 非法：{detail}"
            ),
            Self::DiscCapacityExceeded {
                total_frames,
                max_frames,
            } => write!(
                f,
                "光盘总时长 {total_frames} 帧超过容量上限 {max_frames} 帧"
            ),
            Self::InvalidIsrc { raw, reason } => write!(f, "ISRC 编码无效（{raw}）：{reason}"),
            Self::InvalidUpcEan { raw, reason } => write!(f, "EAN/UPC 编码无效（{raw}）：{reason}"),
            Self::RecordLengthMismatch {
                record_type,
                expected,
                actual,
            } => write!(
                f,
                "{record_type} 记录字节长度不匹配：期望 {expected} 字节，实际 {actual} 字节"
            ),
            Self::RecordFieldOverflow {
                record_type,
                field,
                max_len,
                actual_len,
            } => write!(
                f,
                "{record_type} 字段 {field} 长度超限：最大 {max_len} 字节，实际 {actual_len} 字节"
            ),
            Self::RecordFieldNonAscii { record_type, field } => {
                write!(f, "{record_type} 字段 {field} 包含非 ASCII 可打印字符")
            }
            Self::RecordParseError {
                record_type,
                detail,
            } => write!(f, "解析 {record_type} 记录失败：{detail}"),
            Self::CdTextCharsetViolation {
                track_number,
                field,
                ch,
            } => write!(
                f,
                "CD-Text 第 {track_number} 轨字段 {field} 包含超出所选字符集的字符：{ch}"
            ),
            Self::CdTextFieldTooLong {
                track_number,
                field,
                byte_len,
                max_len,
            } => write!(
                f,
                "CD-Text 第 {track_number} 轨字段 {field} 长度 {byte_len} 字节超过上限 {max_len} 字节"
            ),
            Self::DuplicateCdTextTrack { track_number } => {
                write!(f, "CD-Text 存在重复的音轨条目编号：{track_number}")
            }
            Self::ManifestVerificationFailed {
                file_name,
                expected_crc,
                actual_crc,
            } => write!(
                f,
                "DDP 清单文件 {file_name} CRC-32 校验失败：期望 {expected_crc}，实际 {actual_crc}"
            ),
            Self::ArithmeticOverflow { context } => {
                write!(f, "母带计算发生整数溢出：{context}")
            }
        }
    }
}

impl Error for DdpSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameAlignPolicy {
    Floor,
    Ceil,
    Nearest,
    RejectUnaligned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlignedOffset {
    pub original_sample: u64,
    pub aligned_frame: u32,
    pub aligned_sample: u64,
    pub delta_samples: i64,
    pub padding_samples: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CdTimecode {
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
}

impl CdTimecode {
    pub fn new(minutes: u8, seconds: u8, frames: u8) -> Result<Self, DdpSpecError> {
        if minutes > REDBOOK_MAX_MINUTES
            || seconds >= 60
            || frames >= REDBOOK_FRAMES_PER_SECOND as u8
        {
            return Err(DdpSpecError::InvalidTimecode {
                minutes,
                seconds,
                frames,
            });
        }
        Ok(Self {
            minutes,
            seconds,
            frames,
        })
    }

    pub fn from_total_frames(total_frames: u32) -> Result<Self, DdpSpecError> {
        let frames = (total_frames % REDBOOK_FRAMES_PER_SECOND) as u8;
        let total_seconds = total_frames / REDBOOK_FRAMES_PER_SECOND;
        let seconds = (total_seconds % 60) as u8;
        let minutes = total_seconds / 60;
        let minutes_u8 = u8::try_from(minutes).map_err(|_| DdpSpecError::InvalidTimecode {
            minutes: u8::MAX,
            seconds,
            frames,
        })?;
        Self::new(minutes_u8, seconds, frames)
    }

    pub fn to_total_frames(self) -> u32 {
        (u32::from(self.minutes) * 60 + u32::from(self.seconds)) * REDBOOK_FRAMES_PER_SECOND
            + u32::from(self.frames)
    }

    pub fn to_sample_offset(self) -> Result<u64, DdpSpecError> {
        u64::from(self.to_total_frames())
            .checked_mul(REDBOOK_SAMPLES_PER_FRAME)
            .ok_or_else(|| DdpSpecError::ArithmeticOverflow {
                context: String::from("时间码换算采样偏移"),
            })
    }

    pub fn format_msf(self) -> String {
        format!("{:02}:{:02}:{:02}", self.minutes, self.seconds, self.frames)
    }

    pub fn parse_msf(input: &str) -> Result<Self, DdpSpecError> {
        let trimmed = input.trim();
        let parts: Vec<&str> = trimmed.split(':').collect();
        if parts.len() != 3 || parts.iter().any(|p| p.len() != 2) {
            return Err(DdpSpecError::InvalidTimecodeFormat {
                input: input.to_string(),
            });
        }
        let minutes = parts[0]
            .parse::<u8>()
            .map_err(|_| DdpSpecError::InvalidTimecodeFormat {
                input: input.to_string(),
            })?;
        let seconds = parts[1]
            .parse::<u8>()
            .map_err(|_| DdpSpecError::InvalidTimecodeFormat {
                input: input.to_string(),
            })?;
        let frames = parts[2]
            .parse::<u8>()
            .map_err(|_| DdpSpecError::InvalidTimecodeFormat {
                input: input.to_string(),
            })?;
        Self::new(minutes, seconds, frames)
    }
}

pub fn validate_redbook_audio_format(
    sample_rate_hz: u32,
    channels: u16,
    bit_depth: u16,
) -> Result<(), DdpSpecError> {
    if sample_rate_hz != REDBOOK_SAMPLE_RATE_HZ
        || channels != REDBOOK_CHANNELS
        || bit_depth != REDBOOK_BIT_DEPTH
    {
        return Err(DdpSpecError::InvalidAudioFormat {
            sample_rate_hz,
            channels,
            bit_depth,
        });
    }
    Ok(())
}

pub fn align_sample_to_frame(
    sample_offset: u64,
    policy: FrameAlignPolicy,
) -> Result<AlignedOffset, DdpSpecError> {
    let remainder = sample_offset % REDBOOK_SAMPLES_PER_FRAME;
    let base_frames = sample_offset / REDBOOK_SAMPLES_PER_FRAME;
    let aligned_frames_u64 = match policy {
        FrameAlignPolicy::Floor => base_frames,
        FrameAlignPolicy::Ceil => {
            if remainder == 0 {
                base_frames
            } else {
                base_frames
                    .checked_add(1)
                    .ok_or_else(|| DdpSpecError::ArithmeticOverflow {
                        context: String::from("帧边界向上取整"),
                    })?
            }
        }
        FrameAlignPolicy::Nearest => {
            if remainder * 2 >= REDBOOK_SAMPLES_PER_FRAME {
                base_frames
                    .checked_add(1)
                    .ok_or_else(|| DdpSpecError::ArithmeticOverflow {
                        context: String::from("帧边界四舍五入"),
                    })?
            } else {
                base_frames
            }
        }
        FrameAlignPolicy::RejectUnaligned => {
            if remainder != 0 {
                return Err(DdpSpecError::UnalignedSampleOffset {
                    sample_offset,
                    remainder,
                });
            }
            base_frames
        }
    };
    let aligned_frame =
        u32::try_from(aligned_frames_u64).map_err(|_| DdpSpecError::ArithmeticOverflow {
            context: String::from("帧索引超出 u32 范围"),
        })?;
    let aligned_sample = aligned_frames_u64
        .checked_mul(REDBOOK_SAMPLES_PER_FRAME)
        .ok_or_else(|| DdpSpecError::ArithmeticOverflow {
            context: String::from("对齐后采样偏移计算"),
        })?;
    let delta_samples = if aligned_sample >= sample_offset {
        i64::try_from(aligned_sample - sample_offset).map_err(|_| {
            DdpSpecError::ArithmeticOverflow {
                context: String::from("对齐偏移差值超出 i64 范围"),
            }
        })?
    } else {
        -i64::try_from(sample_offset - aligned_sample).map_err(|_| {
            DdpSpecError::ArithmeticOverflow {
                context: String::from("对齐偏移差值超出 i64 范围"),
            }
        })?
    };
    let padding_samples = if aligned_sample >= sample_offset {
        aligned_sample - sample_offset
    } else {
        0
    };
    Ok(AlignedOffset {
        original_sample: sample_offset,
        aligned_frame,
        aligned_sample,
        delta_samples,
        padding_samples,
    })
}

pub fn calculate_audio_sector_bytes(frame_count: u32) -> Result<u64, DdpSpecError> {
    u64::from(frame_count)
        .checked_mul(REDBOOK_BYTES_PER_FRAME)
        .ok_or_else(|| DdpSpecError::ArithmeticOverflow {
            context: String::from("音频扇区字节总数计算"),
        })
}

pub fn samples_to_sector_bytes(sample_count: u64) -> Result<u64, DdpSpecError> {
    sample_count
        .checked_mul(REDBOOK_BYTES_PER_SAMPLE_FRAME)
        .ok_or_else(|| DdpSpecError::ArithmeticOverflow {
            context: String::from("立体声采样转字节数"),
        })
}

pub fn validate_image_length(byte_len: u64) -> Result<u32, DdpSpecError> {
    let remainder = byte_len % REDBOOK_BYTES_PER_FRAME;
    if remainder != 0 {
        return Err(DdpSpecError::InvalidImageLength {
            byte_len,
            remainder,
        });
    }
    u32::try_from(byte_len / REDBOOK_BYTES_PER_FRAME).map_err(|_| {
        DdpSpecError::ArithmeticOverflow {
            context: String::from("扇区总数超出 u32 范围"),
        }
    })
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct IsrcCode {
    compact: String,
}

impl IsrcCode {
    pub fn parse(raw: &str) -> Result<Self, DdpSpecError> {
        let stripped: String = raw
            .trim()
            .chars()
            .filter(|c| *c != '-' && *c != ' ')
            .map(|c| c.to_ascii_uppercase())
            .collect();
        if stripped.len() != 12 {
            return Err(DdpSpecError::InvalidIsrc {
                raw: raw.to_string(),
                reason: format!("去除分隔符后长度必须为 12 位，当前为 {} 位", stripped.len()),
            });
        }
        let bytes = stripped.as_bytes();
        if !bytes[0].is_ascii_uppercase() || !bytes[1].is_ascii_uppercase() {
            return Err(DdpSpecError::InvalidIsrc {
                raw: raw.to_string(),
                reason: String::from("前 2 位国家码必须为大写英文字母 A-Z"),
            });
        }
        for b in &bytes[2..5] {
            if !b.is_ascii_uppercase() && !b.is_ascii_digit() {
                return Err(DdpSpecError::InvalidIsrc {
                    raw: raw.to_string(),
                    reason: String::from("第 3-5 位注册者代码必须为大写英文字母或数字"),
                });
            }
        }
        for b in &bytes[5..12] {
            if !b.is_ascii_digit() {
                return Err(DdpSpecError::InvalidIsrc {
                    raw: raw.to_string(),
                    reason: String::from("第 6-12 位年份与顺序号必须全部为数字"),
                });
            }
        }
        Ok(Self { compact: stripped })
    }

    pub fn compact(&self) -> &str {
        &self.compact
    }

    pub fn hyphenated(&self) -> String {
        format!(
            "{}-{}-{}-{}",
            &self.compact[0..2],
            &self.compact[2..5],
            &self.compact[5..7],
            &self.compact[7..12]
        )
    }

    pub fn country_code(&self) -> &str {
        &self.compact[0..2]
    }

    pub fn registrant_code(&self) -> &str {
        &self.compact[2..5]
    }

    pub fn year_code(&self) -> &str {
        &self.compact[5..7]
    }

    pub fn designation_code(&self) -> &str {
        &self.compact[7..12]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct EanUpcCode {
    digits: String,
}

impl EanUpcCode {
    pub fn parse(raw: &str) -> Result<Self, DdpSpecError> {
        let cleaned: String = raw
            .trim()
            .chars()
            .filter(|c| *c != '-' && *c != ' ')
            .collect();
        let normalized = if cleaned.len() == 12 {
            format!("0{cleaned}")
        } else if cleaned.len() == 13 {
            cleaned
        } else {
            return Err(DdpSpecError::InvalidUpcEan {
                raw: raw.to_string(),
                reason: format!(
                    "长度必须为 12 位（UPC-A）或 13 位（EAN-13），当前为 {} 位",
                    cleaned.len()
                ),
            });
        };
        if !normalized.bytes().all(|b| b.is_ascii_digit()) {
            return Err(DdpSpecError::InvalidUpcEan {
                raw: raw.to_string(),
                reason: String::from("编码必须全部由 ASCII 数字 0-9 组成"),
            });
        }
        let expected = compute_ean13_check_digit(&normalized[0..12])?;
        let actual = normalized.as_bytes()[12] - b'0';
        if actual != expected {
            return Err(DdpSpecError::InvalidUpcEan {
                raw: raw.to_string(),
                reason: format!("校验位不匹配：期望 {expected}，实际 {actual}"),
            });
        }
        Ok(Self { digits: normalized })
    }

    pub fn as_str(&self) -> &str {
        &self.digits
    }

    pub fn check_digit(&self) -> u8 {
        self.digits.as_bytes()[12] - b'0'
    }
}

pub fn compute_ean13_check_digit(first12: &str) -> Result<u8, DdpSpecError> {
    if first12.len() != 12 || !first12.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DdpSpecError::InvalidUpcEan {
            raw: first12.to_string(),
            reason: String::from("计算校验位需要恰好 12 位 ASCII 数字"),
        });
    }
    let mut sum: u32 = 0;
    for (idx, b) in first12.bytes().enumerate() {
        let digit = u32::from(b - b'0');
        let weight = if idx % 2 == 0 { 1 } else { 3 };
        sum += digit * weight;
    }
    Ok(((10 - (sum % 10)) % 10) as u8)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PqSubcodeFlags {
    pub copy_permitted: bool,
    pub pre_emphasis: bool,
    pub four_channel: bool,
    pub data_track: bool,
}

impl Default for PqSubcodeFlags {
    fn default() -> Self {
        Self {
            copy_permitted: false,
            pre_emphasis: false,
            four_channel: false,
            data_track: false,
        }
    }
}

impl PqSubcodeFlags {
    pub fn control_nibble(self) -> u8 {
        let mut nibble: u8 = 0;
        if self.pre_emphasis {
            nibble |= 0x1;
        }
        if self.copy_permitted {
            nibble |= 0x2;
        }
        if self.data_track {
            nibble |= 0x4;
        }
        if self.four_channel {
            nibble |= 0x8;
        }
        nibble
    }

    pub fn cb1_byte(self, adr: u8) -> u8 {
        (self.control_nibble() << 4) | (adr & 0x0F)
    }
}

fn write_ascii_field(
    buf: &mut [u8],
    offset: usize,
    len: usize,
    value: &str,
    record_type: &str,
    field: &str,
) -> Result<(), DdpSpecError> {
    if value.len() > len {
        return Err(DdpSpecError::RecordFieldOverflow {
            record_type: record_type.to_string(),
            field: field.to_string(),
            max_len: len,
            actual_len: value.len(),
        });
    }
    if !value.bytes().all(|b| (0x20..=0x7E).contains(&b)) {
        return Err(DdpSpecError::RecordFieldNonAscii {
            record_type: record_type.to_string(),
            field: field.to_string(),
        });
    }
    let slice = &mut buf[offset..offset + len];
    slice.fill(b' ');
    slice[..value.len()].copy_from_slice(value.as_bytes());
    Ok(())
}

fn read_ascii_field(
    buf: &[u8],
    offset: usize,
    len: usize,
    record_type: &str,
    field: &str,
) -> Result<String, DdpSpecError> {
    let slice = &buf[offset..offset + len];
    if !slice.iter().all(|b| (0x20..=0x7E).contains(b)) {
        return Err(DdpSpecError::RecordParseError {
            record_type: record_type.to_string(),
            detail: format!("字段 {field} 含有非 ASCII 可打印字节"),
        });
    }
    let text = std::str::from_utf8(slice).map_err(|_| DdpSpecError::RecordParseError {
        record_type: record_type.to_string(),
        detail: format!("字段 {field} UTF-8 解码失败"),
    })?;
    Ok(text.trim_end_matches(' ').to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdpIdRecord {
    pub ddpid: String,
    pub upc: String,
    pub mss: String,
    pub msl: String,
    pub mssl: String,
    pub msv: String,
    pub med: String,
    pub mid: String,
    pub bk: String,
    pub record_type: String,
    pub ns: String,
    pub txt: String,
}

impl DdpIdRecord {
    pub fn new(upc: Option<&EanUpcCode>, master_id: &str) -> Self {
        Self {
            ddpid: String::from("DDP 2.00"),
            upc: upc
                .map(|code| code.as_str().to_string())
                .unwrap_or_default(),
            mss: String::from("00000000"),
            msl: String::new(),
            mssl: String::new(),
            msv: String::new(),
            med: String::from("0"),
            mid: master_id.to_string(),
            bk: String::new(),
            record_type: String::from("CD"),
            ns: String::new(),
            txt: String::new(),
        }
    }

    pub fn encode_record(&self) -> Result<[u8; DDPID_RECORD_LEN], DdpSpecError> {
        let mut buf = [b' '; DDPID_RECORD_LEN];
        write_ascii_field(&mut buf, 0, 8, &self.ddpid, "DDPID", "ddpid")?;
        write_ascii_field(&mut buf, 8, 13, &self.upc, "DDPID", "upc")?;
        write_ascii_field(&mut buf, 21, 8, &self.mss, "DDPID", "mss")?;
        write_ascii_field(&mut buf, 29, 8, &self.msl, "DDPID", "msl")?;
        write_ascii_field(&mut buf, 37, 8, &self.mssl, "DDPID", "mssl")?;
        write_ascii_field(&mut buf, 45, 8, &self.msv, "DDPID", "msv")?;
        write_ascii_field(&mut buf, 53, 1, &self.med, "DDPID", "med")?;
        write_ascii_field(&mut buf, 54, 48, &self.mid, "DDPID", "mid")?;
        write_ascii_field(&mut buf, 102, 1, &self.bk, "DDPID", "bk")?;
        write_ascii_field(&mut buf, 103, 2, &self.record_type, "DDPID", "type")?;
        write_ascii_field(&mut buf, 105, 1, &self.ns, "DDPID", "ns")?;
        write_ascii_field(&mut buf, 106, 22, &self.txt, "DDPID", "txt")?;
        Ok(buf)
    }

    pub fn parse_record(bytes: &[u8]) -> Result<Self, DdpSpecError> {
        if bytes.len() != DDPID_RECORD_LEN {
            return Err(DdpSpecError::RecordLengthMismatch {
                record_type: String::from("DDPID"),
                expected: DDPID_RECORD_LEN,
                actual: bytes.len(),
            });
        }
        let ddpid = read_ascii_field(bytes, 0, 8, "DDPID", "ddpid")?;
        if ddpid != "DDP 2.00" && ddpid != "DDP 1.00" {
            return Err(DdpSpecError::RecordParseError {
                record_type: String::from("DDPID"),
                detail: format!("不支持的 DDPID 版本标识：{ddpid}"),
            });
        }
        Ok(Self {
            ddpid,
            upc: read_ascii_field(bytes, 8, 13, "DDPID", "upc")?,
            mss: read_ascii_field(bytes, 21, 8, "DDPID", "mss")?,
            msl: read_ascii_field(bytes, 29, 8, "DDPID", "msl")?,
            mssl: read_ascii_field(bytes, 37, 8, "DDPID", "mssl")?,
            msv: read_ascii_field(bytes, 45, 8, "DDPID", "msv")?,
            med: read_ascii_field(bytes, 53, 1, "DDPID", "med")?,
            mid: read_ascii_field(bytes, 54, 48, "DDPID", "mid")?,
            bk: read_ascii_field(bytes, 102, 1, "DDPID", "bk")?,
            record_type: read_ascii_field(bytes, 103, 2, "DDPID", "type")?,
            ns: read_ascii_field(bytes, 105, 1, "DDPID", "ns")?,
            txt: read_ascii_field(bytes, 106, 22, "DDPID", "txt")?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdpMsRecord {
    pub mpv: String,
    pub dst: String,
    pub dsp: String,
    pub dsl: String,
    pub dss: String,
    pub sub: String,
    pub cdm: String,
    pub ssm: String,
    pub scr: String,
    pub pre1: String,
    pub pre2: String,
    pub pst: String,
    pub med: String,
    pub trk: String,
    pub idx: String,
    pub isrc: String,
    pub siz: String,
    pub dsi: String,
    pub new_flag: String,
    pub pre1nxt: String,
    pub pauseadd: String,
    pub ofs: String,
}

impl DdpMsRecord {
    pub fn audio_stream(
        dsi: &str,
        start_frame: u32,
        frame_count: u32,
        track_number: u8,
        index_number: u8,
        isrc: Option<&IsrcCode>,
    ) -> Self {
        Self {
            mpv: String::from("VVVM"),
            dst: String::from("D0"),
            dsp: format!("{start_frame:08}"),
            dsl: format!("{frame_count:08}"),
            dss: format!("{start_frame:08}"),
            sub: String::new(),
            cdm: String::from("DA"),
            ssm: String::from("0"),
            scr: String::from("0"),
            pre1: String::from("0000"),
            pre2: String::from("0000"),
            pst: String::from("0000"),
            med: String::from("0"),
            trk: format!("{track_number:02}"),
            idx: format!("{index_number:02}"),
            isrc: isrc
                .map(|code| code.compact().to_string())
                .unwrap_or_default(),
            siz: String::from("000"),
            dsi: dsi.to_string(),
            new_flag: String::new(),
            pre1nxt: String::from("0000"),
            pauseadd: String::from("00000000"),
            ofs: String::from("000000000"),
        }
    }

    pub fn pq_stream(dsi: &str, entry_count: usize) -> Self {
        Self {
            mpv: String::from("VVVM"),
            dst: String::from("D1"),
            dsp: String::from("00000000"),
            dsl: format!("{entry_count:08}"),
            dss: String::from("00000000"),
            sub: String::from("PQ DESCR"),
            cdm: String::from("DA"),
            ssm: String::from("0"),
            scr: String::from("0"),
            pre1: String::from("0000"),
            pre2: String::from("0000"),
            pst: String::from("0000"),
            med: String::from("0"),
            trk: String::from("00"),
            idx: String::from("00"),
            isrc: String::new(),
            siz: String::from("064"),
            dsi: dsi.to_string(),
            new_flag: String::new(),
            pre1nxt: String::from("0000"),
            pauseadd: String::from("00000000"),
            ofs: String::from("000000000"),
        }
    }

    pub fn encode_record(&self) -> Result<[u8; DDPMS_RECORD_LEN], DdpSpecError> {
        let mut buf = [b' '; DDPMS_RECORD_LEN];
        write_ascii_field(&mut buf, 0, 4, &self.mpv, "DDPMS", "mpv")?;
        write_ascii_field(&mut buf, 4, 2, &self.dst, "DDPMS", "dst")?;
        write_ascii_field(&mut buf, 6, 8, &self.dsp, "DDPMS", "dsp")?;
        write_ascii_field(&mut buf, 14, 8, &self.dsl, "DDPMS", "dsl")?;
        write_ascii_field(&mut buf, 22, 8, &self.dss, "DDPMS", "dss")?;
        write_ascii_field(&mut buf, 30, 8, &self.sub, "DDPMS", "sub")?;
        write_ascii_field(&mut buf, 38, 2, &self.cdm, "DDPMS", "cdm")?;
        write_ascii_field(&mut buf, 40, 1, &self.ssm, "DDPMS", "ssm")?;
        write_ascii_field(&mut buf, 41, 1, &self.scr, "DDPMS", "scr")?;
        write_ascii_field(&mut buf, 42, 4, &self.pre1, "DDPMS", "pre1")?;
        write_ascii_field(&mut buf, 46, 4, &self.pre2, "DDPMS", "pre2")?;
        write_ascii_field(&mut buf, 50, 4, &self.pst, "DDPMS", "pst")?;
        write_ascii_field(&mut buf, 54, 1, &self.med, "DDPMS", "med")?;
        write_ascii_field(&mut buf, 55, 2, &self.trk, "DDPMS", "trk")?;
        write_ascii_field(&mut buf, 57, 2, &self.idx, "DDPMS", "idx")?;
        write_ascii_field(&mut buf, 59, 12, &self.isrc, "DDPMS", "isrc")?;
        write_ascii_field(&mut buf, 71, 3, &self.siz, "DDPMS", "siz")?;
        write_ascii_field(&mut buf, 74, 17, &self.dsi, "DDPMS", "dsi")?;
        write_ascii_field(&mut buf, 91, 1, &self.new_flag, "DDPMS", "new")?;
        write_ascii_field(&mut buf, 92, 4, &self.pre1nxt, "DDPMS", "pre1nxt")?;
        write_ascii_field(&mut buf, 96, 8, &self.pauseadd, "DDPMS", "pauseadd")?;
        write_ascii_field(&mut buf, 104, 9, &self.ofs, "DDPMS", "ofs")?;
        Ok(buf)
    }

    pub fn parse_record(bytes: &[u8]) -> Result<Self, DdpSpecError> {
        if bytes.len() != DDPMS_RECORD_LEN {
            return Err(DdpSpecError::RecordLengthMismatch {
                record_type: String::from("DDPMS"),
                expected: DDPMS_RECORD_LEN,
                actual: bytes.len(),
            });
        }
        let mpv = read_ascii_field(bytes, 0, 4, "DDPMS", "mpv")?;
        if mpv != "VVVM" {
            return Err(DdpSpecError::RecordParseError {
                record_type: String::from("DDPMS"),
                detail: format!("非法的 DDPMS 魔数标识：{mpv}，期望为 VVVM"),
            });
        }
        Ok(Self {
            mpv,
            dst: read_ascii_field(bytes, 4, 2, "DDPMS", "dst")?,
            dsp: read_ascii_field(bytes, 6, 8, "DDPMS", "dsp")?,
            dsl: read_ascii_field(bytes, 14, 8, "DDPMS", "dsl")?,
            dss: read_ascii_field(bytes, 22, 8, "DDPMS", "dss")?,
            sub: read_ascii_field(bytes, 30, 8, "DDPMS", "sub")?,
            cdm: read_ascii_field(bytes, 38, 2, "DDPMS", "cdm")?,
            ssm: read_ascii_field(bytes, 40, 1, "DDPMS", "ssm")?,
            scr: read_ascii_field(bytes, 41, 1, "DDPMS", "scr")?,
            pre1: read_ascii_field(bytes, 42, 4, "DDPMS", "pre1")?,
            pre2: read_ascii_field(bytes, 46, 4, "DDPMS", "pre2")?,
            pst: read_ascii_field(bytes, 50, 4, "DDPMS", "pst")?,
            med: read_ascii_field(bytes, 54, 1, "DDPMS", "med")?,
            trk: read_ascii_field(bytes, 55, 2, "DDPMS", "trk")?,
            idx: read_ascii_field(bytes, 57, 2, "DDPMS", "idx")?,
            isrc: read_ascii_field(bytes, 59, 12, "DDPMS", "isrc")?,
            siz: read_ascii_field(bytes, 71, 3, "DDPMS", "siz")?,
            dsi: read_ascii_field(bytes, 74, 17, "DDPMS", "dsi")?,
            new_flag: read_ascii_field(bytes, 91, 1, "DDPMS", "new")?,
            pre1nxt: read_ascii_field(bytes, 92, 4, "DDPMS", "pre1nxt")?,
            pauseadd: read_ascii_field(bytes, 96, 8, "DDPMS", "pauseadd")?,
            ofs: read_ascii_field(bytes, 104, 9, "DDPMS", "ofs")?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PqDescrRecord {
    pub spv: String,
    pub trk: String,
    pub idx: String,
    pub hrs: String,
    pub min: String,
    pub sec: String,
    pub frm: String,
    pub cb1: String,
    pub cb2: String,
    pub isrc: String,
    pub upc: String,
    pub txt: String,
}

impl PqDescrRecord {
    pub fn from_timecode(
        trk: &str,
        idx: u8,
        timecode: CdTimecode,
        flags: PqSubcodeFlags,
        adr: u8,
        isrc: Option<&IsrcCode>,
        upc: Option<&EanUpcCode>,
    ) -> Self {
        Self {
            spv: String::from("VVVS"),
            trk: trk.to_string(),
            idx: format!("{idx:02}"),
            hrs: String::from("00"),
            min: format!("{:02}", timecode.minutes),
            sec: format!("{:02}", timecode.seconds),
            frm: format!("{:02}", timecode.frames),
            cb1: format!("{:02X}", flags.cb1_byte(adr)),
            cb2: String::from("00"),
            isrc: isrc
                .map(|code| code.compact().to_string())
                .unwrap_or_default(),
            upc: upc
                .map(|code| code.as_str().to_string())
                .unwrap_or_default(),
            txt: String::new(),
        }
    }

    pub fn encode_record(&self) -> Result<[u8; PQDESCR_RECORD_LEN], DdpSpecError> {
        let mut buf = [b' '; PQDESCR_RECORD_LEN];
        write_ascii_field(&mut buf, 0, 4, &self.spv, "PQDESCR", "spv")?;
        write_ascii_field(&mut buf, 4, 2, &self.trk, "PQDESCR", "trk")?;
        write_ascii_field(&mut buf, 6, 2, &self.idx, "PQDESCR", "idx")?;
        write_ascii_field(&mut buf, 8, 2, &self.hrs, "PQDESCR", "hrs")?;
        write_ascii_field(&mut buf, 10, 2, &self.min, "PQDESCR", "min")?;
        write_ascii_field(&mut buf, 12, 2, &self.sec, "PQDESCR", "sec")?;
        write_ascii_field(&mut buf, 14, 2, &self.frm, "PQDESCR", "frm")?;
        write_ascii_field(&mut buf, 16, 2, &self.cb1, "PQDESCR", "cb1")?;
        write_ascii_field(&mut buf, 18, 2, &self.cb2, "PQDESCR", "cb2")?;
        write_ascii_field(&mut buf, 20, 12, &self.isrc, "PQDESCR", "isrc")?;
        write_ascii_field(&mut buf, 32, 13, &self.upc, "PQDESCR", "upc")?;
        write_ascii_field(&mut buf, 45, 19, &self.txt, "PQDESCR", "txt")?;
        Ok(buf)
    }

    pub fn parse_record(bytes: &[u8]) -> Result<Self, DdpSpecError> {
        if bytes.len() != PQDESCR_RECORD_LEN {
            return Err(DdpSpecError::RecordLengthMismatch {
                record_type: String::from("PQDESCR"),
                expected: PQDESCR_RECORD_LEN,
                actual: bytes.len(),
            });
        }
        let spv = read_ascii_field(bytes, 0, 4, "PQDESCR", "spv")?;
        if spv != "VVVS" {
            return Err(DdpSpecError::RecordParseError {
                record_type: String::from("PQDESCR"),
                detail: format!("非法的 PQDESCR 魔数标识：{spv}，期望为 VVVS"),
            });
        }
        Ok(Self {
            spv,
            trk: read_ascii_field(bytes, 4, 2, "PQDESCR", "trk")?,
            idx: read_ascii_field(bytes, 6, 2, "PQDESCR", "idx")?,
            hrs: read_ascii_field(bytes, 8, 2, "PQDESCR", "hrs")?,
            min: read_ascii_field(bytes, 10, 2, "PQDESCR", "min")?,
            sec: read_ascii_field(bytes, 12, 2, "PQDESCR", "sec")?,
            frm: read_ascii_field(bytes, 14, 2, "PQDESCR", "frm")?,
            cb1: read_ascii_field(bytes, 16, 2, "PQDESCR", "cb1")?,
            cb2: read_ascii_field(bytes, 18, 2, "PQDESCR", "cb2")?,
            isrc: read_ascii_field(bytes, 20, 12, "PQDESCR", "isrc")?,
            upc: read_ascii_field(bytes, 32, 13, "PQDESCR", "upc")?,
            txt: read_ascii_field(bytes, 45, 19, "PQDESCR", "txt")?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackIndex {
    pub index_number: u8,
    pub offset_frames_from_index01: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterTrackSpec {
    pub track_number: u8,
    pub title: String,
    pub performer: String,
    pub isrc: Option<IsrcCode>,
    pub pregap_frames: u32,
    pub audio_frames: u32,
    pub sub_indices: Vec<TrackIndex>,
    pub flags: PqSubcodeFlags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscCapacity {
    Standard74Min,
    Extended80Min,
}

impl DiscCapacity {
    pub fn max_frames(self) -> u32 {
        match self {
            Self::Standard74Min => REDBOOK_DISC_CAPACITY_74_MIN_FRAMES,
            Self::Extended80Min => REDBOOK_DISC_CAPACITY_80_MIN_FRAMES,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterValidationPolicy {
    pub capacity: DiscCapacity,
    pub require_subsequent_pregap: bool,
    pub min_subsequent_pregap_frames: u32,
}

impl Default for MasterValidationPolicy {
    fn default() -> Self {
        Self {
            capacity: DiscCapacity::Extended80Min,
            require_subsequent_pregap: false,
            min_subsequent_pregap_frames: REDBOOK_MIN_TRACK1_PREGAP_FRAMES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CdTextCharset {
    Ascii,
    Iso8859_1,
    MsJis,
}

impl CdTextCharset {
    pub fn code(self) -> u8 {
        match self {
            Self::Iso8859_1 => 0x00,
            Self::Ascii => 0x01,
            Self::MsJis => 0x80,
        }
    }

    pub fn allows_char(self, ch: char) -> bool {
        let code = ch as u32;
        match self {
            Self::Ascii => (0x20..=0x7E).contains(&code),
            Self::Iso8859_1 => (0x20..=0x7E).contains(&code) || (0xA0..=0xFF).contains(&code),
            Self::MsJis => {
                (0x20..=0x7E).contains(&code)
                    || (0x3000..=0x30FF).contains(&code)
                    || (0x4E00..=0x9FFF).contains(&code)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CdTextLanguage {
    English,
    Chinese,
    Japanese,
    German,
    French,
    Spanish,
}

impl CdTextLanguage {
    pub fn code(self) -> u8 {
        match self {
            Self::English => 0x09,
            Self::Chinese => 0x75,
            Self::Japanese => 0x69,
            Self::German => 0x08,
            Self::French => 0x0F,
            Self::Spanish => 0x0A,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CdTextEntry {
    pub track_number: u8,
    pub title: String,
    pub performer: String,
    pub songwriter: String,
    pub composer: String,
    pub arranger: String,
    pub message: String,
    pub isrc: Option<String>,
}

impl CdTextEntry {
    pub fn album(title: &str, performer: &str) -> Self {
        Self {
            track_number: 0,
            title: title.to_string(),
            performer: performer.to_string(),
            songwriter: String::new(),
            composer: String::new(),
            arranger: String::new(),
            message: String::new(),
            isrc: None,
        }
    }

    pub fn track(track_number: u8, title: &str, performer: &str, isrc: Option<&IsrcCode>) -> Self {
        Self {
            track_number,
            title: title.to_string(),
            performer: performer.to_string(),
            songwriter: String::new(),
            composer: String::new(),
            arranger: String::new(),
            message: String::new(),
            isrc: isrc.map(|code| code.compact().to_string()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CdTextPack {
    pub pack_type: u8,
    pub track_number: u8,
    pub sequence_number: u8,
    pub block_char_pos: u8,
    pub payload: [u8; CD_TEXT_PACK_PAYLOAD_BYTES],
    pub crc16: u16,
}

impl CdTextPack {
    pub fn encode_bytes(&self) -> [u8; 18] {
        let mut out = [0u8; 18];
        out[0] = self.pack_type;
        out[1] = self.track_number;
        out[2] = self.sequence_number;
        out[3] = self.block_char_pos;
        out[4..16].copy_from_slice(&self.payload);
        let crc_bytes = self.crc16.to_be_bytes();
        out[16] = crc_bytes[0];
        out[17] = crc_bytes[1];
        out
    }
}

pub fn crc16_ccitt(data: &[u8]) -> u16 {
    let mut crc: u16 = 0x0000;
    for byte in data {
        crc ^= u16::from(*byte) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ CRC16_CCITT_POLY;
            } else {
                crc <<= 1;
            }
        }
    }
    !crc
}

pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ CRC32_IEEE_POLY_REVERSED;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

pub fn crc32_hex(data: &[u8]) -> String {
    format!("{:08X}", crc32_ieee(data))
}

fn validate_cd_text_field(
    track_number: u8,
    field: &str,
    value: &str,
    charset: CdTextCharset,
) -> Result<(), DdpSpecError> {
    if value.len() > CD_TEXT_MAX_FIELD_BYTES {
        return Err(DdpSpecError::CdTextFieldTooLong {
            track_number,
            field: field.to_string(),
            byte_len: value.len(),
            max_len: CD_TEXT_MAX_FIELD_BYTES,
        });
    }
    for ch in value.chars() {
        if !charset.allows_char(ch) {
            return Err(DdpSpecError::CdTextCharsetViolation {
                track_number,
                field: field.to_string(),
                ch,
            });
        }
    }
    Ok(())
}

pub fn build_cd_text_packs(
    entries: &[CdTextEntry],
    charset: CdTextCharset,
    language: CdTextLanguage,
) -> Result<Vec<CdTextPack>, DdpSpecError> {
    let mut seen_tracks = BTreeSet::new();
    let mut sorted: BTreeMap<u8, &CdTextEntry> = BTreeMap::new();
    for entry in entries {
        if !seen_tracks.insert(entry.track_number) {
            return Err(DdpSpecError::DuplicateCdTextTrack {
                track_number: entry.track_number,
            });
        }
        validate_cd_text_field(entry.track_number, "title", &entry.title, charset)?;
        validate_cd_text_field(entry.track_number, "performer", &entry.performer, charset)?;
        validate_cd_text_field(entry.track_number, "songwriter", &entry.songwriter, charset)?;
        validate_cd_text_field(entry.track_number, "composer", &entry.composer, charset)?;
        validate_cd_text_field(entry.track_number, "arranger", &entry.arranger, charset)?;
        validate_cd_text_field(entry.track_number, "message", &entry.message, charset)?;
        if let Some(isrc) = &entry.isrc {
            validate_cd_text_field(entry.track_number, "isrc", isrc, CdTextCharset::Ascii)?;
        }
        sorted.insert(entry.track_number, entry);
    }

    let mut packs = Vec::new();
    let mut seq: u8 = 0;

    let field_defs: [(u8, fn(&CdTextEntry) -> &str); 6] = [
        (0x80, |e| e.title.as_str()),
        (0x81, |e| e.performer.as_str()),
        (0x82, |e| e.songwriter.as_str()),
        (0x83, |e| e.composer.as_str()),
        (0x84, |e| e.arranger.as_str()),
        (0x85, |e| e.message.as_str()),
    ];

    for (pack_type, extractor) in field_defs {
        let has_any = sorted.values().any(|entry| !extractor(entry).is_empty());
        if !has_any {
            continue;
        }
        let mut payload = [0u8; CD_TEXT_PACK_PAYLOAD_BYTES];
        let mut fill = 0usize;
        let mut active_track: u8 = 0;
        for (trk, entry) in &sorted {
            let bytes = extractor(entry).as_bytes();
            let mut offset = 0usize;
            if fill == 0 {
                active_track = *trk;
            }
            while offset < bytes.len() {
                payload[fill] = bytes[offset];
                fill += 1;
                offset += 1;
                if fill == CD_TEXT_PACK_PAYLOAD_BYTES {
                    let mut header_and_payload = [0u8; 16];
                    header_and_payload[0] = pack_type;
                    header_and_payload[1] = active_track;
                    header_and_payload[2] = seq;
                    header_and_payload[3] = 0;
                    header_and_payload[4..16].copy_from_slice(&payload);
                    let crc16 = crc16_ccitt(&header_and_payload);
                    packs.push(CdTextPack {
                        pack_type,
                        track_number: active_track,
                        sequence_number: seq,
                        block_char_pos: 0,
                        payload,
                        crc16,
                    });
                    seq = seq.wrapping_add(1);
                    payload = [0u8; CD_TEXT_PACK_PAYLOAD_BYTES];
                    fill = 0;
                    active_track = *trk;
                }
            }
            payload[fill] = 0;
            fill += 1;
            if fill == CD_TEXT_PACK_PAYLOAD_BYTES {
                let mut header_and_payload = [0u8; 16];
                header_and_payload[0] = pack_type;
                header_and_payload[1] = active_track;
                header_and_payload[2] = seq;
                header_and_payload[3] = 0;
                header_and_payload[4..16].copy_from_slice(&payload);
                let crc16 = crc16_ccitt(&header_and_payload);
                packs.push(CdTextPack {
                    pack_type,
                    track_number: active_track,
                    sequence_number: seq,
                    block_char_pos: 0,
                    payload,
                    crc16,
                });
                seq = seq.wrapping_add(1);
                payload = [0u8; CD_TEXT_PACK_PAYLOAD_BYTES];
                fill = 0;
            }
        }
        if fill > 0 {
            let mut header_and_payload = [0u8; 16];
            header_and_payload[0] = pack_type;
            header_and_payload[1] = active_track;
            header_and_payload[2] = seq;
            header_and_payload[3] = 0;
            header_and_payload[4..16].copy_from_slice(&payload);
            let crc16 = crc16_ccitt(&header_and_payload);
            packs.push(CdTextPack {
                pack_type,
                track_number: active_track,
                sequence_number: seq,
                block_char_pos: 0,
                payload,
                crc16,
            });
            seq = seq.wrapping_add(1);
        }
    }

    let mut size_payload = [0u8; CD_TEXT_PACK_PAYLOAD_BYTES];
    size_payload[0] = charset.code();
    size_payload[1] = sorted.keys().copied().find(|t| *t > 0).unwrap_or(0);
    size_payload[2] = sorted.keys().copied().max().unwrap_or(0);
    size_payload[3] = 0x03;
    size_payload[4] = language.code();
    let mut header_and_payload = [0u8; 16];
    header_and_payload[0] = 0x8F;
    header_and_payload[1] = 0;
    header_and_payload[2] = seq;
    header_and_payload[3] = 0;
    header_and_payload[4..16].copy_from_slice(&size_payload);
    let crc16 = crc16_ccitt(&header_and_payload);
    packs.push(CdTextPack {
        pack_type: 0x8F,
        track_number: 0,
        sequence_number: seq,
        block_char_pos: 0,
        payload: size_payload,
        crc16,
    });

    Ok(packs)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdpManifestEntry {
    pub file_name: String,
    pub byte_len: u64,
    pub crc32_hex: String,
    pub record_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdpMasterPackage {
    pub ddpid_bytes: [u8; DDPID_RECORD_LEN],
    pub ddpms_records: Vec<[u8; DDPMS_RECORD_LEN]>,
    pub pqdescr_records: Vec<[u8; PQDESCR_RECORD_LEN]>,
    pub cd_text_packs: Vec<CdTextPack>,
    pub total_frames: u32,
    pub total_audio_bytes: u64,
    pub manifest: BTreeMap<String, DdpManifestEntry>,
    pub manifest_crc32_hex: String,
}

impl DdpMasterPackage {
    pub fn render_checksum_manifest(&self) -> String {
        let mut lines = Vec::new();
        for (name, entry) in &self.manifest {
            lines.push(format!(
                "{} {} {} {}",
                entry.crc32_hex, entry.byte_len, entry.record_count, name
            ));
        }
        lines.push(format!(
            "MANIFEST_CRC32 {} TOTAL_FRAMES {} AUDIO_BYTES {}",
            self.manifest_crc32_hex, self.total_frames, self.total_audio_bytes
        ));
        lines.join("\n")
    }

    pub fn verify_manifest(&self) -> Result<(), DdpSpecError> {
        let checks = [("DDPID", self.ddpid_bytes.as_slice())];
        for (name, data) in checks {
            if let Some(entry) = self.manifest.get(name) {
                let actual = crc32_hex(data);
                if actual != entry.crc32_hex {
                    return Err(DdpSpecError::ManifestVerificationFailed {
                        file_name: name.to_string(),
                        expected_crc: entry.crc32_hex.clone(),
                        actual_crc: actual,
                    });
                }
            }
        }
        if let Some(entry) = self.manifest.get("DDPMS") {
            let mut buf = Vec::with_capacity(self.ddpms_records.len() * DDPMS_RECORD_LEN);
            for rec in &self.ddpms_records {
                buf.extend_from_slice(rec);
            }
            let actual = crc32_hex(&buf);
            if actual != entry.crc32_hex {
                return Err(DdpSpecError::ManifestVerificationFailed {
                    file_name: String::from("DDPMS"),
                    expected_crc: entry.crc32_hex.clone(),
                    actual_crc: actual,
                });
            }
        }
        if let Some(entry) = self.manifest.get("PQDESCR") {
            let mut buf = Vec::with_capacity(self.pqdescr_records.len() * PQDESCR_RECORD_LEN);
            for rec in &self.pqdescr_records {
                buf.extend_from_slice(rec);
            }
            let actual = crc32_hex(&buf);
            if actual != entry.crc32_hex {
                return Err(DdpSpecError::ManifestVerificationFailed {
                    file_name: String::from("PQDESCR"),
                    expected_crc: entry.crc32_hex.clone(),
                    actual_crc: actual,
                });
            }
        }
        if let Some(entry) = self.manifest.get("CDTEXT.BIN") {
            let mut buf = Vec::with_capacity(self.cd_text_packs.len() * 18);
            for pack in &self.cd_text_packs {
                buf.extend_from_slice(&pack.encode_bytes());
            }
            let actual = crc32_hex(&buf);
            if actual != entry.crc32_hex {
                return Err(DdpSpecError::ManifestVerificationFailed {
                    file_name: String::from("CDTEXT.BIN"),
                    expected_crc: entry.crc32_hex.clone(),
                    actual_crc: actual,
                });
            }
        }
        Ok(())
    }
}

pub fn build_ddp_master_package(
    master_id: &str,
    upc: Option<&EanUpcCode>,
    tracks: &[MasterTrackSpec],
    album_cd_text: Option<&CdTextEntry>,
    charset: CdTextCharset,
    language: CdTextLanguage,
    policy: &MasterValidationPolicy,
) -> Result<DdpMasterPackage, DdpSpecError> {
    if tracks.is_empty() {
        return Err(DdpSpecError::EmptyTrackList);
    }
    if tracks.len() > usize::from(REDBOOK_MAX_TRACKS) {
        return Err(DdpSpecError::TooManyTracks {
            count: tracks.len(),
        });
    }

    let mut ddpms_records = Vec::new();
    let mut pqdescr_records = Vec::new();
    let mut cd_text_entries = Vec::new();
    if let Some(album) = album_cd_text {
        cd_text_entries.push(album.clone());
    }

    let lead_in_tc = CdTimecode::from_total_frames(0)?;
    let lead_in_pq =
        PqDescrRecord::from_timecode("00", 0, lead_in_tc, PqSubcodeFlags::default(), 2, None, upc);
    pqdescr_records.push(lead_in_pq.encode_record()?);

    let mut cursor_frames: u32 = 0;

    for (idx, track) in tracks.iter().enumerate() {
        let expected_number = (idx + 1) as u8;
        if track.track_number != expected_number {
            return Err(DdpSpecError::InvalidTrackNumberSequence {
                expected: expected_number,
                actual: track.track_number,
            });
        }

        if track.track_number == 1 && track.pregap_frames < REDBOOK_MIN_TRACK1_PREGAP_FRAMES {
            return Err(DdpSpecError::Track1PregapTooShort {
                actual_frames: track.pregap_frames,
                min_frames: REDBOOK_MIN_TRACK1_PREGAP_FRAMES,
            });
        }
        if track.track_number > 1
            && policy.require_subsequent_pregap
            && track.pregap_frames < policy.min_subsequent_pregap_frames
        {
            return Err(DdpSpecError::SubsequentPregapTooShort {
                track_number: track.track_number,
                actual_frames: track.pregap_frames,
                min_frames: policy.min_subsequent_pregap_frames,
            });
        }
        if track.audio_frames < REDBOOK_MIN_TRACK_AUDIO_FRAMES {
            return Err(DdpSpecError::TrackDurationTooShort {
                track_number: track.track_number,
                actual_frames: track.audio_frames,
                min_frames: REDBOOK_MIN_TRACK_AUDIO_FRAMES,
            });
        }

        let trk_str = format!("{:02}", track.track_number);

        if track.pregap_frames > 0 {
            let pregap_tc = CdTimecode::from_total_frames(cursor_frames)?;
            let pregap_pq = PqDescrRecord::from_timecode(
                &trk_str,
                0,
                pregap_tc,
                track.flags,
                1,
                track.isrc.as_ref(),
                None,
            );
            pqdescr_records.push(pregap_pq.encode_record()?);
            let pregap_ms = DdpMsRecord::audio_stream(
                "IMAGE.DAT",
                cursor_frames,
                track.pregap_frames,
                track.track_number,
                0,
                track.isrc.as_ref(),
            );
            ddpms_records.push(pregap_ms.encode_record()?);
            cursor_frames = cursor_frames
                .checked_add(track.pregap_frames)
                .ok_or_else(|| DdpSpecError::ArithmeticOverflow {
                    context: String::from("累加预间隙帧位置"),
                })?;
        }

        let index01_frame = cursor_frames;
        let index01_tc = CdTimecode::from_total_frames(index01_frame)?;
        let index01_pq = PqDescrRecord::from_timecode(
            &trk_str,
            1,
            index01_tc,
            track.flags,
            1,
            track.isrc.as_ref(),
            None,
        );
        pqdescr_records.push(index01_pq.encode_record()?);
        let audio_ms = DdpMsRecord::audio_stream(
            "IMAGE.DAT",
            index01_frame,
            track.audio_frames,
            track.track_number,
            1,
            track.isrc.as_ref(),
        );
        ddpms_records.push(audio_ms.encode_record()?);

        let mut last_sub_idx: u8 = 1;
        let mut last_sub_offset: u32 = 0;
        for sub in &track.sub_indices {
            if sub.index_number < 2 || sub.index_number > 99 {
                return Err(DdpSpecError::InvalidSubIndex {
                    track_number: track.track_number,
                    index_number: sub.index_number,
                    detail: String::from("子索引编号必须在 02-99 范围内"),
                });
            }
            if sub.index_number <= last_sub_idx {
                return Err(DdpSpecError::InvalidSubIndex {
                    track_number: track.track_number,
                    index_number: sub.index_number,
                    detail: String::from("子索引编号必须严格递增"),
                });
            }
            if sub.offset_frames_from_index01 == 0
                || sub.offset_frames_from_index01 <= last_sub_offset
                || sub.offset_frames_from_index01 >= track.audio_frames
            {
                return Err(DdpSpecError::InvalidSubIndex {
                    track_number: track.track_number,
                    index_number: sub.index_number,
                    detail: String::from("子索引帧偏移必须严格递增且位于音轨有效范围内"),
                });
            }
            let abs_frame = index01_frame
                .checked_add(sub.offset_frames_from_index01)
                .ok_or_else(|| DdpSpecError::ArithmeticOverflow {
                    context: String::from("计算子索引绝对帧位置"),
                })?;
            let sub_tc = CdTimecode::from_total_frames(abs_frame)?;
            let sub_pq = PqDescrRecord::from_timecode(
                &trk_str,
                sub.index_number,
                sub_tc,
                track.flags,
                1,
                track.isrc.as_ref(),
                None,
            );
            pqdescr_records.push(sub_pq.encode_record()?);
            last_sub_idx = sub.index_number;
            last_sub_offset = sub.offset_frames_from_index01;
        }

        cursor_frames = cursor_frames
            .checked_add(track.audio_frames)
            .ok_or_else(|| DdpSpecError::ArithmeticOverflow {
                context: String::from("累加音轨有效帧长度"),
            })?;

        cd_text_entries.push(CdTextEntry::track(
            track.track_number,
            &track.title,
            &track.performer,
            track.isrc.as_ref(),
        ));
    }

    let max_frames = policy.capacity.max_frames();
    if cursor_frames > max_frames {
        return Err(DdpSpecError::DiscCapacityExceeded {
            total_frames: cursor_frames,
            max_frames,
        });
    }

    let lead_out_tc = CdTimecode::from_total_frames(cursor_frames)?;
    let lead_out_pq = PqDescrRecord::from_timecode(
        "AA",
        1,
        lead_out_tc,
        PqSubcodeFlags::default(),
        1,
        None,
        None,
    );
    pqdescr_records.push(lead_out_pq.encode_record()?);

    let pq_ms = DdpMsRecord::pq_stream("PQDESCR", pqdescr_records.len());
    ddpms_records.push(pq_ms.encode_record()?);

    let ddpid_bytes = DdpIdRecord::new(upc, master_id).encode_record()?;
    let cd_text_packs = build_cd_text_packs(&cd_text_entries, charset, language)?;

    let mut ddpms_buf = Vec::with_capacity(ddpms_records.len() * DDPMS_RECORD_LEN);
    for rec in &ddpms_records {
        ddpms_buf.extend_from_slice(rec);
    }
    let mut pq_buf = Vec::with_capacity(pqdescr_records.len() * PQDESCR_RECORD_LEN);
    for rec in &pqdescr_records {
        pq_buf.extend_from_slice(rec);
    }
    let mut cdtext_buf = Vec::with_capacity(cd_text_packs.len() * 18);
    for pack in &cd_text_packs {
        cdtext_buf.extend_from_slice(&pack.encode_bytes());
    }

    let mut manifest = BTreeMap::new();
    manifest.insert(
        String::from("DDPID"),
        DdpManifestEntry {
            file_name: String::from("DDPID"),
            byte_len: ddpid_bytes.len() as u64,
            crc32_hex: crc32_hex(&ddpid_bytes),
            record_count: 1,
        },
    );
    manifest.insert(
        String::from("DDPMS"),
        DdpManifestEntry {
            file_name: String::from("DDPMS"),
            byte_len: ddpms_buf.len() as u64,
            crc32_hex: crc32_hex(&ddpms_buf),
            record_count: ddpms_records.len(),
        },
    );
    manifest.insert(
        String::from("PQDESCR"),
        DdpManifestEntry {
            file_name: String::from("PQDESCR"),
            byte_len: pq_buf.len() as u64,
            crc32_hex: crc32_hex(&pq_buf),
            record_count: pqdescr_records.len(),
        },
    );
    manifest.insert(
        String::from("CDTEXT.BIN"),
        DdpManifestEntry {
            file_name: String::from("CDTEXT.BIN"),
            byte_len: cdtext_buf.len() as u64,
            crc32_hex: crc32_hex(&cdtext_buf),
            record_count: cd_text_packs.len(),
        },
    );

    let mut combined = Vec::new();
    for entry in manifest.values() {
        combined.extend_from_slice(entry.file_name.as_bytes());
        combined.extend_from_slice(entry.crc32_hex.as_bytes());
        combined.extend_from_slice(&entry.byte_len.to_be_bytes());
    }
    let manifest_crc32_hex = crc32_hex(&combined);
    let total_audio_bytes = calculate_audio_sector_bytes(cursor_frames)?;

    Ok(DdpMasterPackage {
        ddpid_bytes,
        ddpms_records,
        pqdescr_records,
        cd_text_packs,
        total_frames: cursor_frames,
        total_audio_bytes,
        manifest,
        manifest_crc32_hex,
    })
}

#[cfg(test)]
mod tests;
