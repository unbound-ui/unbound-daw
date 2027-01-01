use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const LTC_SYNC_WORD: u16 = 0xBFFC;
const LTC_FRAME_BYTES: usize = 10;
const MTC_SYSEX_LEN: usize = 10;
const MTC_QUARTER_STATUS: u8 = 0xF1;
const MTC_SYSEX_START: u8 = 0xF0;
const MTC_UNIVERSAL_RT: u8 = 0x7F;
const MTC_TIMECODE_SUB1: u8 = 0x01;
const MTC_FULL_FRAME_SUB2: u8 = 0x01;
const MTC_SYSEX_END: u8 = 0xF7;
const MAX_HOURS: u8 = 23;
const MAX_MINUTES: u8 = 59;
const MAX_SECONDS: u8 = 59;
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 384_000;
const MAX_FLYWHEEL_FRAMES: u32 = 3_600;
const MAX_AUDIT_EVENTS: usize = 256;
const MAX_CUES: usize = 512;
const FNV_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01B3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimecodeChaseError {
    InvalidHour { value: u8 },
    InvalidMinute { value: u8 },
    InvalidSecond { value: u8 },
    InvalidFrame { value: u8, limit: u8 },
    DropFrameForbidden { hour: u8, minute: u8, frame: u8 },
    InvalidFrameIndex { value: u64, limit: u64 },
    InvalidSampleRate { value: u32 },
    InvalidTimecodeText { text: String },
    InvalidLtcFrameLength { actual: usize },
    InvalidLtcSyncWord { actual: u16 },
    InvalidLtcBcdField { field: &'static str, value: u8 },
    InvalidMtcStatus { actual: u8 },
    InvalidMtcPieceIndex { actual: u8 },
    InvalidMtcSysexHeader,
    InvalidMtcSysexLength { actual: usize },
    InvalidMtcRateCode { actual: u8 },
    InvalidMtcDeviceId { actual: u8 },
    InvalidConfigParameter { name: &'static str },
    NonFiniteMeasurement { name: &'static str },
    InvalidSourcePair,
    DuplicateCueId { id: u32 },
    CueNotFound { id: u32 },
    CueCapacityExceeded { limit: usize },
}

impl TimecodeChaseError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidHour { value } => format!("小时字段越界：{value}，合法范围为 0 到 23"),
            Self::InvalidMinute { value } => format!("分钟字段越界：{value}，合法范围为 0 到 59"),
            Self::InvalidSecond { value } => format!("秒字段越界：{value}，合法范围为 0 到 59"),
            Self::InvalidFrame { value, limit } => {
                format!("帧字段越界：{value}，当前帧率最大允许 {limit}")
            }
            Self::DropFrameForbidden {
                hour,
                minute,
                frame,
            } => format!(
                "丢帧时间码非法位置：{hour:02}:{minute:02}:00;{frame:02}，非 10 的倍数分钟禁止出现 00 或 01 帧"
            ),
            Self::InvalidFrameIndex { value, limit } => {
                format!("帧序号越界：{value}，24 小时上限为 {limit}")
            }
            Self::InvalidSampleRate { value } => {
                format!(
                    "采样率越界：{value} Hz，合法范围为 {MIN_SAMPLE_RATE} 到 {MAX_SAMPLE_RATE} Hz"
                )
            }
            Self::InvalidTimecodeText { text } => format!("时间码文本格式无效：{text}"),
            Self::InvalidLtcFrameLength { actual } => {
                format!("LTC 帧字节长度无效：{actual}，固定为 {LTC_FRAME_BYTES} 字节")
            }
            Self::InvalidLtcSyncWord { actual } => {
                format!("LTC 同步字校验失败：实际为 0x{actual:04X}，应为 0x{LTC_SYNC_WORD:04X}")
            }
            Self::InvalidLtcBcdField { field, value } => {
                format!("LTC 字段 {field} 的 BCD 编码无效：{value}")
            }
            Self::InvalidMtcStatus { actual } => {
                format!(
                    "MTC 四分之一帧状态字节无效：0x{actual:02X}，应为 0x{MTC_QUARTER_STATUS:02X}"
                )
            }
            Self::InvalidMtcPieceIndex { actual } => {
                format!("MTC 四分之一帧分片序号越界：{actual}，合法范围为 0 到 7")
            }
            Self::InvalidMtcSysexHeader => "MTC 全帧 SysEx 报文头或结束字节无效".to_string(),
            Self::InvalidMtcSysexLength { actual } => {
                format!("MTC 全帧 SysEx 长度无效：{actual}，固定为 {MTC_SYSEX_LEN} 字节")
            }
            Self::InvalidMtcRateCode { actual } => {
                format!("MTC 帧率编码无效：{actual}，仅支持 0 到 3")
            }
            Self::InvalidMtcDeviceId { actual } => {
                format!("MTC 设备编号越界：0x{actual:02X}，合法范围为 0x00 到 0x7F")
            }
            Self::InvalidConfigParameter { name } => format!("追锁配置参数无效：{name}"),
            Self::NonFiniteMeasurement { name } => format!("测量值非有限数：{name}"),
            Self::InvalidSourcePair => {
                "主时间码源不能为内部飞轮，且主备源不能配置为同一来源".to_string()
            }
            Self::DuplicateCueId { id } => format!("触发点编号重复：{id}"),
            Self::CueNotFound { id } => format!("未找到触发点编号：{id}"),
            Self::CueCapacityExceeded { limit } => {
                format!("触发点数量超出上限：最多支持 {limit} 个")
            }
        }
    }
}

impl fmt::Display for TimecodeChaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message_zh())
    }
}

impl Error for TimecodeChaseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmpteFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Ndf,
    Fps2997Df,
    Fps30,
}

impl SmpteFrameRate {
    pub fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Ndf | Self::Fps2997Df | Self::Fps30 => 30,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Df)
    }

    pub fn rational(self) -> (u128, u128) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Ndf | Self::Fps2997Df => (30_000, 1_001),
            Self::Fps30 => (30, 1),
        }
    }

    pub fn frames_per_24_hours(self) -> u64 {
        if self.is_drop_frame() {
            24 * 60 * 60 * 30 - 24 * 6 * 18
        } else {
            24 * 60 * 60 * u64::from(self.nominal_fps())
        }
    }

    pub fn mtc_rate_code(self) -> u8 {
        match self {
            Self::Fps23976 | Self::Fps24 => 0,
            Self::Fps25 => 1,
            Self::Fps2997Df => 2,
            Self::Fps2997Ndf | Self::Fps30 => 3,
        }
    }

    pub fn from_mtc_rate_code(code: u8) -> Result<Self, TimecodeChaseError> {
        match code {
            0 => Ok(Self::Fps24),
            1 => Ok(Self::Fps25),
            2 => Ok(Self::Fps2997Df),
            3 => Ok(Self::Fps30),
            other => Err(TimecodeChaseError::InvalidMtcRateCode { actual: other }),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976 帧/秒",
            Self::Fps24 => "24 帧/秒",
            Self::Fps25 => "25 帧/秒",
            Self::Fps2997Ndf => "29.97 非丢帧",
            Self::Fps2997Df => "29.97 丢帧",
            Self::Fps30 => "30 帧/秒",
        }
    }

    pub fn frame_duration_ms(self) -> f64 {
        let (num, den) = self.rational();
        (den as f64) * 1000.0 / (num as f64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SmpteTimecode {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub frame: u8,
    pub rate: SmpteFrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hour: u8,
        minute: u8,
        second: u8,
        frame: u8,
        rate: SmpteFrameRate,
    ) -> Result<Self, TimecodeChaseError> {
        if hour > MAX_HOURS {
            return Err(TimecodeChaseError::InvalidHour { value: hour });
        }
        if minute > MAX_MINUTES {
            return Err(TimecodeChaseError::InvalidMinute { value: minute });
        }
        if second > MAX_SECONDS {
            return Err(TimecodeChaseError::InvalidSecond { value: second });
        }
        let max_frame = rate.nominal_fps() - 1;
        if frame > max_frame {
            return Err(TimecodeChaseError::InvalidFrame {
                value: frame,
                limit: max_frame,
            });
        }
        if rate.is_drop_frame() && second == 0 && !minute.is_multiple_of(10) && frame < 2 {
            return Err(TimecodeChaseError::DropFrameForbidden {
                hour,
                minute,
                frame,
            });
        }
        Ok(Self {
            hour,
            minute,
            second,
            frame,
            rate,
        })
    }

    pub fn to_frame_index(self) -> u64 {
        let nominal = u64::from(self.rate.nominal_fps());
        let total_minutes = u64::from(self.hour) * 60 + u64::from(self.minute);
        let raw = (total_minutes * 60 + u64::from(self.second)) * nominal + u64::from(self.frame);
        if self.rate.is_drop_frame() {
            let dropped = 2 * (total_minutes - total_minutes / 10);
            raw - dropped
        } else {
            raw
        }
    }

    pub fn from_frame_index(index: u64, rate: SmpteFrameRate) -> Result<Self, TimecodeChaseError> {
        let total_limit = rate.frames_per_24_hours();
        if index >= total_limit {
            return Err(TimecodeChaseError::InvalidFrameIndex {
                value: index,
                limit: total_limit - 1,
            });
        }
        let nominal = u64::from(rate.nominal_fps());
        let adjusted = if rate.is_drop_frame() {
            let frames_per_10_min = nominal * 600 - 18;
            let frames_per_min = nominal * 60 - 2;
            let ten_min_blocks = index / frames_per_10_min;
            let remainder = index % frames_per_10_min;
            let extra_minutes = if remainder < 2 {
                0
            } else {
                (remainder - 2) / frames_per_min
            };
            index + 18 * ten_min_blocks + 2 * extra_minutes
        } else {
            index
        };
        let frame = (adjusted % nominal) as u8;
        let total_seconds = adjusted / nominal;
        let second = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minute = (total_minutes % 60) as u8;
        let hour = (total_minutes / 60) as u8;
        Self::new(hour, minute, second, frame, rate)
    }

    pub fn to_sample_frame(self, sample_rate: u32) -> Result<u64, TimecodeChaseError> {
        validate_sample_rate(sample_rate)?;
        let (num, den) = self.rate.rational();
        let numer = u128::from(self.to_frame_index()) * u128::from(sample_rate) * den;
        let rounded = (numer + num / 2) / num;
        Ok(rounded as u64)
    }

    pub fn from_sample_frame(
        sample_frame: u64,
        sample_rate: u32,
        rate: SmpteFrameRate,
    ) -> Result<Self, TimecodeChaseError> {
        validate_sample_rate(sample_rate)?;
        let (num, den) = rate.rational();
        let divisor = u128::from(sample_rate) * den;
        let numer = u128::from(sample_frame) * num;
        let idx = ((numer + divisor / 2) / divisor) as u64;
        Self::from_frame_index(idx, rate)
    }

    pub fn format_smpte(self) -> String {
        let sep = if self.rate.is_drop_frame() { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hour, self.minute, self.second, sep, self.frame
        )
    }

    pub fn parse(text: &str, rate: SmpteFrameRate) -> Result<Self, TimecodeChaseError> {
        let bytes = text.as_bytes();
        if bytes.len() != 11 {
            return Err(TimecodeChaseError::InvalidTimecodeText {
                text: text.to_string(),
            });
        }
        let sep_valid = bytes[2] == b':'
            && bytes[5] == b':'
            && ((rate.is_drop_frame() && bytes[8] == b';')
                || (!rate.is_drop_frame() && bytes[8] == b':'));
        if !sep_valid {
            return Err(TimecodeChaseError::InvalidTimecodeText {
                text: text.to_string(),
            });
        }
        let hour = parse_two_digits(&text[0..2], text)?;
        let minute = parse_two_digits(&text[3..5], text)?;
        let second = parse_two_digits(&text[6..8], text)?;
        let frame = parse_two_digits(&text[9..11], text)?;
        Self::new(hour, minute, second, frame, rate)
    }

    pub fn advance_frames(self, delta: i64) -> Result<Self, TimecodeChaseError> {
        let limit = self.rate.frames_per_24_hours() as i128;
        let shifted = (self.to_frame_index() as i128 + i128::from(delta)).rem_euclid(limit) as u64;
        Self::from_frame_index(shifted, self.rate)
    }

    pub fn signed_distance_frames(self, other: Self) -> i64 {
        let limit = self.rate.frames_per_24_hours() as i128;
        let diff = i128::from(self.to_frame_index()) - i128::from(other.to_frame_index());
        let half = limit / 2;
        if diff > half {
            (diff - limit) as i64
        } else if diff < -half {
            (diff + limit) as i64
        } else {
            diff as i64
        }
    }
}

impl fmt::Display for SmpteTimecode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.format_smpte())
    }
}

fn validate_sample_rate(sample_rate: u32) -> Result<(), TimecodeChaseError> {
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
        return Err(TimecodeChaseError::InvalidSampleRate { value: sample_rate });
    }
    Ok(())
}

fn parse_two_digits(segment: &str, full: &str) -> Result<u8, TimecodeChaseError> {
    let bytes = segment.as_bytes();
    if bytes.len() != 2 || !bytes[0].is_ascii_digit() || !bytes[1].is_ascii_digit() {
        return Err(TimecodeChaseError::InvalidTimecodeText {
            text: full.to_string(),
        });
    }
    Ok((bytes[0] - b'0') * 10 + (bytes[1] - b'0'))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimecodeSource {
    Ltc,
    Mtc,
    InternalFreewheel,
}

impl TimecodeSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ltc => "LTC 音频时间码",
            Self::Mtc => "MTC MIDI 时间码",
            Self::InternalFreewheel => "内部飞轮时钟",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LtcFrame {
    pub timecode: SmpteTimecode,
    pub user_bits: [u8; 8],
    pub color_frame: bool,
    pub bgf0: bool,
    pub bgf1: bool,
    pub bgf2: bool,
}

impl LtcFrame {
    pub fn new(timecode: SmpteTimecode) -> Self {
        Self {
            timecode,
            user_bits: [0; 8],
            color_frame: false,
            bgf0: false,
            bgf1: false,
            bgf2: false,
        }
    }

    pub fn encode(self) -> [u8; LTC_FRAME_BYTES] {
        let mut bytes = [0u8; LTC_FRAME_BYTES];
        let f_u = self.timecode.frame % 10;
        let f_t = self.timecode.frame / 10;
        let s_u = self.timecode.second % 10;
        let s_t = self.timecode.second / 10;
        let m_u = self.timecode.minute % 10;
        let m_t = self.timecode.minute / 10;
        let h_u = self.timecode.hour % 10;
        let h_t = self.timecode.hour / 10;

        bytes[0] = (f_u & 0x0F) | ((self.user_bits[0] & 0x0F) << 4);
        let mut flags_b1 = f_t & 0x03;
        if self.timecode.rate.is_drop_frame() {
            flags_b1 |= 0x04;
        }
        if self.color_frame {
            flags_b1 |= 0x08;
        }
        bytes[1] = flags_b1 | ((self.user_bits[1] & 0x0F) << 4);

        bytes[2] = (s_u & 0x0F) | ((self.user_bits[2] & 0x0F) << 4);
        let mut flags_b3 = s_t & 0x07;
        if self.bgf0 {
            flags_b3 |= 0x08;
        }
        bytes[3] = flags_b3 | ((self.user_bits[3] & 0x0F) << 4);

        bytes[4] = (m_u & 0x0F) | ((self.user_bits[4] & 0x0F) << 4);
        let mut flags_b5 = m_t & 0x07;
        if self.bgf2 {
            flags_b5 |= 0x08;
        }
        bytes[5] = flags_b5 | ((self.user_bits[5] & 0x0F) << 4);

        bytes[6] = (h_u & 0x0F) | ((self.user_bits[6] & 0x0F) << 4);
        let mut flags_b7 = h_t & 0x03;
        if self.bgf1 {
            flags_b7 |= 0x04;
        }
        bytes[7] = flags_b7 | ((self.user_bits[7] & 0x0F) << 4);

        let sync = LTC_SYNC_WORD.to_le_bytes();
        bytes[8] = sync[0];
        bytes[9] = sync[1];
        bytes
    }

    pub fn decode(raw: &[u8], rate: SmpteFrameRate) -> Result<Self, TimecodeChaseError> {
        if raw.len() != LTC_FRAME_BYTES {
            return Err(TimecodeChaseError::InvalidLtcFrameLength { actual: raw.len() });
        }
        let sync = u16::from_le_bytes([raw[8], raw[9]]);
        if sync != LTC_SYNC_WORD {
            return Err(TimecodeChaseError::InvalidLtcSyncWord { actual: sync });
        }
        let f_u = raw[0] & 0x0F;
        let f_t = raw[1] & 0x03;
        let drop_flag = (raw[1] & 0x04) != 0;
        let color_frame = (raw[1] & 0x08) != 0;
        let s_u = raw[2] & 0x0F;
        let s_t = raw[3] & 0x07;
        let bgf0 = (raw[3] & 0x08) != 0;
        let m_u = raw[4] & 0x0F;
        let m_t = raw[5] & 0x07;
        let bgf2 = (raw[5] & 0x08) != 0;
        let h_u = raw[6] & 0x0F;
        let h_t = raw[7] & 0x03;
        let bgf1 = (raw[7] & 0x04) != 0;

        if f_u > 9 {
            return Err(TimecodeChaseError::InvalidLtcBcdField {
                field: "帧个位",
                value: f_u,
            });
        }
        if s_u > 9 {
            return Err(TimecodeChaseError::InvalidLtcBcdField {
                field: "秒个位",
                value: s_u,
            });
        }
        if m_u > 9 {
            return Err(TimecodeChaseError::InvalidLtcBcdField {
                field: "分个位",
                value: m_u,
            });
        }
        if h_u > 9 {
            return Err(TimecodeChaseError::InvalidLtcBcdField {
                field: "时个位",
                value: h_u,
            });
        }

        let effective_rate = if drop_flag && !rate.is_drop_frame() && rate.nominal_fps() == 30 {
            SmpteFrameRate::Fps2997Df
        } else {
            rate
        };

        let timecode = SmpteTimecode::new(
            h_t * 10 + h_u,
            m_t * 10 + m_u,
            s_t * 10 + s_u,
            f_t * 10 + f_u,
            effective_rate,
        )?;
        let user_bits = [
            raw[0] >> 4,
            raw[1] >> 4,
            raw[2] >> 4,
            raw[3] >> 4,
            raw[4] >> 4,
            raw[5] >> 4,
            raw[6] >> 4,
            raw[7] >> 4,
        ];
        Ok(Self {
            timecode,
            user_bits,
            color_frame,
            bgf0,
            bgf1,
            bgf2,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtcQuarterFrame {
    pub piece_index: u8,
    pub value: u8,
}

impl MtcQuarterFrame {
    pub fn new(piece_index: u8, value: u8) -> Result<Self, TimecodeChaseError> {
        if piece_index > 7 {
            return Err(TimecodeChaseError::InvalidMtcPieceIndex {
                actual: piece_index,
            });
        }
        Ok(Self {
            piece_index,
            value: value & 0x0F,
        })
    }

    pub fn encode(self) -> [u8; 2] {
        [
            MTC_QUARTER_STATUS,
            (self.piece_index << 4) | (self.value & 0x0F),
        ]
    }

    pub fn decode(bytes: [u8; 2]) -> Result<Self, TimecodeChaseError> {
        if bytes[0] != MTC_QUARTER_STATUS {
            return Err(TimecodeChaseError::InvalidMtcStatus { actual: bytes[0] });
        }
        let piece_index = (bytes[1] >> 4) & 0x07;
        let value = bytes[1] & 0x0F;
        Self::new(piece_index, value)
    }

    pub fn encode_timecode(tc: SmpteTimecode) -> [Self; 8] {
        let rate_bits = tc.rate.mtc_rate_code() << 1;
        [
            Self {
                piece_index: 0,
                value: tc.frame & 0x0F,
            },
            Self {
                piece_index: 1,
                value: (tc.frame >> 4) & 0x01,
            },
            Self {
                piece_index: 2,
                value: tc.second & 0x0F,
            },
            Self {
                piece_index: 3,
                value: (tc.second >> 4) & 0x03,
            },
            Self {
                piece_index: 4,
                value: tc.minute & 0x0F,
            },
            Self {
                piece_index: 5,
                value: (tc.minute >> 4) & 0x03,
            },
            Self {
                piece_index: 6,
                value: tc.hour & 0x0F,
            },
            Self {
                piece_index: 7,
                value: rate_bits | ((tc.hour >> 4) & 0x01),
            },
        ]
    }
}

#[derive(Debug, Clone)]
pub struct MtcQuarterFrameAssembler {
    nibbles: [u8; 8],
    received_mask: u8,
    last_piece: Option<u8>,
    gap_resets: u64,
    assembled_frames: u64,
}

impl Default for MtcQuarterFrameAssembler {
    fn default() -> Self {
        Self::new()
    }
}

impl MtcQuarterFrameAssembler {
    pub fn new() -> Self {
        Self {
            nibbles: [0; 8],
            received_mask: 0,
            last_piece: None,
            gap_resets: 0,
            assembled_frames: 0,
        }
    }

    pub fn reset(&mut self) {
        self.nibbles = [0; 8];
        self.received_mask = 0;
        self.last_piece = None;
    }

    pub fn gap_resets(&self) -> u64 {
        self.gap_resets
    }

    pub fn assembled_frames(&self) -> u64 {
        self.assembled_frames
    }

    pub fn push(
        &mut self,
        qf: MtcQuarterFrame,
    ) -> Result<Option<SmpteTimecode>, TimecodeChaseError> {
        if qf.piece_index > 7 {
            return Err(TimecodeChaseError::InvalidMtcPieceIndex {
                actual: qf.piece_index,
            });
        }
        if let Some(prev) = self.last_piece
            && prev != 7
            && qf.piece_index != prev + 1
        {
            self.reset();
            self.gap_resets = self.gap_resets.saturating_add(1);
            if qf.piece_index != 0 {
                return Ok(None);
            }
        }
        if self.last_piece.is_none() && qf.piece_index != 0 {
            return Ok(None);
        }
        self.nibbles[usize::from(qf.piece_index)] = qf.value & 0x0F;
        self.received_mask |= 1 << qf.piece_index;
        self.last_piece = Some(qf.piece_index);

        if self.received_mask == 0xFF {
            let frame = (self.nibbles[0] & 0x0F) | ((self.nibbles[1] & 0x01) << 4);
            let second = (self.nibbles[2] & 0x0F) | ((self.nibbles[3] & 0x03) << 4);
            let minute = (self.nibbles[4] & 0x0F) | ((self.nibbles[5] & 0x03) << 4);
            let hour = (self.nibbles[6] & 0x0F) | ((self.nibbles[7] & 0x01) << 4);
            let rate_code = (self.nibbles[7] >> 1) & 0x03;
            let rate = SmpteFrameRate::from_mtc_rate_code(rate_code)?;
            self.reset();
            let tc = SmpteTimecode::new(hour, minute, second, frame, rate)?;
            self.assembled_frames = self.assembled_frames.saturating_add(1);
            return Ok(Some(tc));
        }
        Ok(None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtcFullFrameSysex {
    pub device_id: u8,
    pub timecode: SmpteTimecode,
}

impl MtcFullFrameSysex {
    pub fn new(device_id: u8, timecode: SmpteTimecode) -> Result<Self, TimecodeChaseError> {
        if device_id > 0x7F {
            return Err(TimecodeChaseError::InvalidMtcDeviceId { actual: device_id });
        }
        Ok(Self {
            device_id,
            timecode,
        })
    }

    pub fn encode(self) -> [u8; MTC_SYSEX_LEN] {
        let rate_bits = self.timecode.rate.mtc_rate_code() << 5;
        [
            MTC_SYSEX_START,
            MTC_UNIVERSAL_RT,
            self.device_id & 0x7F,
            MTC_TIMECODE_SUB1,
            MTC_FULL_FRAME_SUB2,
            rate_bits | (self.timecode.hour & 0x1F),
            self.timecode.minute & 0x3F,
            self.timecode.second & 0x3F,
            self.timecode.frame & 0x1F,
            MTC_SYSEX_END,
        ]
    }

    pub fn decode(raw: &[u8]) -> Result<Self, TimecodeChaseError> {
        if raw.len() != MTC_SYSEX_LEN {
            return Err(TimecodeChaseError::InvalidMtcSysexLength { actual: raw.len() });
        }
        if raw[0] != MTC_SYSEX_START
            || raw[1] != MTC_UNIVERSAL_RT
            || raw[3] != MTC_TIMECODE_SUB1
            || raw[4] != MTC_FULL_FRAME_SUB2
            || raw[9] != MTC_SYSEX_END
        {
            return Err(TimecodeChaseError::InvalidMtcSysexHeader);
        }
        let device_id = raw[2];
        if device_id > 0x7F {
            return Err(TimecodeChaseError::InvalidMtcDeviceId { actual: device_id });
        }
        let rate_code = (raw[5] >> 5) & 0x03;
        let rate = SmpteFrameRate::from_mtc_rate_code(rate_code)?;
        let hour = raw[5] & 0x1F;
        let minute = raw[6] & 0x3F;
        let second = raw[7] & 0x3F;
        let frame = raw[8] & 0x1F;
        let timecode = SmpteTimecode::new(hour, minute, second, frame, rate)?;
        Ok(Self {
            device_id,
            timecode,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChaseState {
    Unlocked,
    Acquiring,
    Slewing,
    Locked,
    FlywheelHold,
    Faulted,
}

impl ChaseState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::Acquiring => "捕获中",
            Self::Slewing => "牵引校准",
            Self::Locked => "已锁定",
            Self::FlywheelHold => "飞轮保持",
            Self::Faulted => "失锁故障",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceSwitchReason {
    InitialPrimary,
    PrimaryDropoutFailover,
    PrimaryRecovered,
    ManualOverride,
}

impl SourceSwitchReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InitialPrimary => "初始主源",
            Self::PrimaryDropoutFailover => "主源丢帧倒换至备源",
            Self::PrimaryRecovered => "主源稳定恢复切回",
            Self::ManualOverride => "人工强制切换",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChaseLockConfig {
    pub rate: SmpteFrameRate,
    pub primary_source: TimecodeSource,
    pub secondary_source: Option<TimecodeSource>,
    pub lock_confirm_frames: u32,
    pub lock_window_frames: u32,
    pub unlock_window_frames: u32,
    pub hard_jump_threshold_frames: u32,
    pub flywheel_hold_frames: u32,
    pub primary_dropout_failover_frames: u32,
    pub recovery_stable_frames: u32,
    pub auto_revert_to_primary: bool,
    pub max_slew_ppm: f64,
    pub slew_gain_ppm_per_frame: f64,
    pub jitter_tolerance_ms: f64,
}

impl ChaseLockConfig {
    pub fn live_default(rate: SmpteFrameRate) -> Self {
        Self {
            rate,
            primary_source: TimecodeSource::Ltc,
            secondary_source: Some(TimecodeSource::Mtc),
            lock_confirm_frames: 4,
            lock_window_frames: 1,
            unlock_window_frames: 3,
            hard_jump_threshold_frames: 15,
            flywheel_hold_frames: 60,
            primary_dropout_failover_frames: 6,
            recovery_stable_frames: 12,
            auto_revert_to_primary: true,
            max_slew_ppm: 500.0,
            slew_gain_ppm_per_frame: 40.0,
            jitter_tolerance_ms: 4.0,
        }
    }

    pub fn validate(&self) -> Result<(), TimecodeChaseError> {
        if self.primary_source == TimecodeSource::InternalFreewheel {
            return Err(TimecodeChaseError::InvalidSourcePair);
        }
        if let Some(sec) = self.secondary_source
            && (sec == self.primary_source || sec == TimecodeSource::InternalFreewheel)
        {
            return Err(TimecodeChaseError::InvalidSourcePair);
        }
        if self.lock_confirm_frames == 0 {
            return Err(TimecodeChaseError::InvalidConfigParameter {
                name: "锁定确认帧数",
            });
        }
        if self.unlock_window_frames < self.lock_window_frames {
            return Err(TimecodeChaseError::InvalidConfigParameter {
                name: "失锁窗口小于锁定窗口",
            });
        }
        if self.hard_jump_threshold_frames <= self.unlock_window_frames {
            return Err(TimecodeChaseError::InvalidConfigParameter {
                name: "硬跳阈值必须大于失锁窗口",
            });
        }
        if self.flywheel_hold_frames == 0 || self.flywheel_hold_frames > MAX_FLYWHEEL_FRAMES {
            return Err(TimecodeChaseError::InvalidConfigParameter {
                name: "飞轮保持帧数",
            });
        }
        if self.primary_dropout_failover_frames == 0 {
            return Err(TimecodeChaseError::InvalidConfigParameter {
                name: "主源丢帧倒换阈值",
            });
        }
        if self.recovery_stable_frames == 0 {
            return Err(TimecodeChaseError::InvalidConfigParameter {
                name: "主源恢复稳定帧数",
            });
        }
        if !self.max_slew_ppm.is_finite() || self.max_slew_ppm <= 0.0 || self.max_slew_ppm > 5000.0
        {
            return Err(TimecodeChaseError::InvalidConfigParameter {
                name: "最大变速牵引 ppm",
            });
        }
        if !self.slew_gain_ppm_per_frame.is_finite() || self.slew_gain_ppm_per_frame <= 0.0 {
            return Err(TimecodeChaseError::InvalidConfigParameter {
                name: "牵引增益系数",
            });
        }
        if !self.jitter_tolerance_ms.is_finite() || self.jitter_tolerance_ms < 0.0 {
            return Err(TimecodeChaseError::InvalidConfigParameter {
                name: "抖动容差毫秒数",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChaseTickInput {
    pub primary_timecode: Option<SmpteTimecode>,
    pub secondary_timecode: Option<SmpteTimecode>,
    pub local_playhead: SmpteTimecode,
    pub measured_jitter_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChaseAction {
    Hold,
    TrackLocked,
    ApplySlew { ppm: f64 },
    JumpToTarget { target: SmpteTimecode },
    ExtrapolateFlywheel { next_playhead: SmpteTimecode },
    StopFaulted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChaseDecision {
    pub state: ChaseState,
    pub active_source: TimecodeSource,
    pub action: ChaseAction,
    pub error_frames: i64,
    pub slew_ppm: f64,
    pub switched_source: Option<SourceSwitchReason>,
    pub jitter_exceeded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChaseAuditEvent {
    pub tick: u64,
    pub state: ChaseState,
    pub source: TimecodeSource,
    pub reason: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChaseAuditSnapshot {
    pub fields: BTreeMap<String, String>,
    pub digest_hex: String,
}

impl ChaseAuditSnapshot {
    pub fn verify(&self) -> bool {
        compute_fields_digest(&self.fields) == self.digest_hex
    }
}

#[derive(Debug, Clone)]
pub struct ChaseLockEngine {
    config: ChaseLockConfig,
    state: ChaseState,
    active_source: TimecodeSource,
    tick_count: u64,
    in_window_streak: u32,
    dropout_streak: u32,
    primary_dropout_streak: u32,
    primary_recovery_streak: u32,
    total_dropouts: u64,
    total_hard_jumps: u64,
    total_source_switches: u64,
    last_good_timecode: Option<SmpteTimecode>,
    peak_abs_error_frames: u64,
    audit_log: Vec<ChaseAuditEvent>,
}

impl ChaseLockEngine {
    pub fn new(config: ChaseLockConfig) -> Result<Self, TimecodeChaseError> {
        config.validate()?;
        let initial_source = config.primary_source;
        Ok(Self {
            config,
            state: ChaseState::Unlocked,
            active_source: initial_source,
            tick_count: 0,
            in_window_streak: 0,
            dropout_streak: 0,
            primary_dropout_streak: 0,
            primary_recovery_streak: 0,
            total_dropouts: 0,
            total_hard_jumps: 0,
            total_source_switches: 0,
            last_good_timecode: None,
            peak_abs_error_frames: 0,
            audit_log: Vec::new(),
        })
    }

    pub fn state(&self) -> ChaseState {
        self.state
    }

    pub fn active_source(&self) -> TimecodeSource {
        self.active_source
    }

    pub fn total_dropouts(&self) -> u64 {
        self.total_dropouts
    }

    pub fn total_hard_jumps(&self) -> u64 {
        self.total_hard_jumps
    }

    pub fn total_source_switches(&self) -> u64 {
        self.total_source_switches
    }

    pub fn peak_abs_error_frames(&self) -> u64 {
        self.peak_abs_error_frames
    }

    pub fn audit_log(&self) -> &[ChaseAuditEvent] {
        &self.audit_log
    }

    pub fn reset(&mut self) {
        self.state = ChaseState::Unlocked;
        self.active_source = self.config.primary_source;
        self.tick_count = 0;
        self.in_window_streak = 0;
        self.dropout_streak = 0;
        self.primary_dropout_streak = 0;
        self.primary_recovery_streak = 0;
        self.total_dropouts = 0;
        self.total_hard_jumps = 0;
        self.total_source_switches = 0;
        self.last_good_timecode = None;
        self.peak_abs_error_frames = 0;
        self.audit_log.clear();
    }

    pub fn step(&mut self, input: ChaseTickInput) -> Result<ChaseDecision, TimecodeChaseError> {
        if !input.measured_jitter_ms.is_finite() || input.measured_jitter_ms < 0.0 {
            return Err(TimecodeChaseError::NonFiniteMeasurement {
                name: "抖动测量值"
            });
        }
        self.tick_count = self.tick_count.saturating_add(1);
        let jitter_exceeded = input.measured_jitter_ms > self.config.jitter_tolerance_ms;
        let switched_source = self.update_active_source(&input);

        let selected_tc = match self.active_source {
            src if src == self.config.primary_source => input.primary_timecode,
            src if Some(src) == self.config.secondary_source => input.secondary_timecode,
            _ => None,
        };

        let Some(target_tc) = selected_tc else {
            return self.handle_dropout(input.local_playhead, switched_source, jitter_exceeded);
        };

        self.dropout_streak = 0;
        self.last_good_timecode = Some(target_tc);

        let err = target_tc.signed_distance_frames(input.local_playhead);
        let abs_err = err.unsigned_abs();
        if abs_err > self.peak_abs_error_frames {
            self.peak_abs_error_frames = abs_err;
        }

        if abs_err >= u64::from(self.config.hard_jump_threshold_frames) {
            self.in_window_streak = 0;
            self.total_hard_jumps = self.total_hard_jumps.saturating_add(1);
            self.transition_to(ChaseState::Acquiring, "偏差超过硬跳阈值执行定位跳转");
            return Ok(ChaseDecision {
                state: self.state,
                active_source: self.active_source,
                action: ChaseAction::JumpToTarget { target: target_tc },
                error_frames: err,
                slew_ppm: 0.0,
                switched_source,
                jitter_exceeded,
            });
        }

        let in_lock_win = abs_err <= u64::from(self.config.lock_window_frames) && !jitter_exceeded;
        let out_unlock_win = abs_err > u64::from(self.config.unlock_window_frames);

        if in_lock_win {
            self.in_window_streak = self.in_window_streak.saturating_add(1);
        } else if out_unlock_win || self.state != ChaseState::Locked {
            self.in_window_streak = 0;
        }

        let raw_ppm = (err as f64) * self.config.slew_gain_ppm_per_frame;
        let clamped_ppm = raw_ppm.clamp(-self.config.max_slew_ppm, self.config.max_slew_ppm);

        let (next_state, action, slew_ppm, reason) = match self.state {
            ChaseState::Unlocked | ChaseState::Faulted => {
                if self.in_window_streak >= self.config.lock_confirm_frames {
                    (
                        ChaseState::Locked,
                        ChaseAction::TrackLocked,
                        0.0,
                        "连续命中锁定窗口进入已锁定",
                    )
                } else {
                    (
                        ChaseState::Acquiring,
                        ChaseAction::ApplySlew { ppm: clamped_ppm },
                        clamped_ppm,
                        "捕获外部时间码信号",
                    )
                }
            }
            ChaseState::Acquiring | ChaseState::FlywheelHold => {
                if self.in_window_streak >= self.config.lock_confirm_frames {
                    (
                        ChaseState::Locked,
                        ChaseAction::TrackLocked,
                        0.0,
                        "收敛完成进入已锁定",
                    )
                } else {
                    (
                        ChaseState::Slewing,
                        ChaseAction::ApplySlew { ppm: clamped_ppm },
                        clamped_ppm,
                        "牵引校准追随目标",
                    )
                }
            }
            ChaseState::Slewing => {
                if self.in_window_streak >= self.config.lock_confirm_frames {
                    (
                        ChaseState::Locked,
                        ChaseAction::TrackLocked,
                        0.0,
                        "牵引收敛进入已锁定",
                    )
                } else {
                    (
                        ChaseState::Slewing,
                        ChaseAction::ApplySlew { ppm: clamped_ppm },
                        clamped_ppm,
                        "继续牵引校准",
                    )
                }
            }
            ChaseState::Locked => {
                if out_unlock_win {
                    (
                        ChaseState::Slewing,
                        ChaseAction::ApplySlew { ppm: clamped_ppm },
                        clamped_ppm,
                        "偏差超出迟滞窗口转入牵引校准",
                    )
                } else {
                    (
                        ChaseState::Locked,
                        ChaseAction::TrackLocked,
                        0.0,
                        "保持锁定",
                    )
                }
            }
        };

        self.transition_to(next_state, reason);
        Ok(ChaseDecision {
            state: self.state,
            active_source: self.active_source,
            action,
            error_frames: err,
            slew_ppm,
            switched_source,
            jitter_exceeded,
        })
    }

    pub fn build_audit_snapshot(&self) -> ChaseAuditSnapshot {
        let mut fields = BTreeMap::new();
        fields.insert("state".to_string(), self.state.label_zh().to_string());
        fields.insert(
            "active_source".to_string(),
            self.active_source.label_zh().to_string(),
        );
        fields.insert("rate".to_string(), self.config.rate.label_zh().to_string());
        fields.insert("tick_count".to_string(), self.tick_count.to_string());
        fields.insert(
            "total_dropouts".to_string(),
            self.total_dropouts.to_string(),
        );
        fields.insert(
            "total_hard_jumps".to_string(),
            self.total_hard_jumps.to_string(),
        );
        fields.insert(
            "total_source_switches".to_string(),
            self.total_source_switches.to_string(),
        );
        fields.insert(
            "peak_abs_error_frames".to_string(),
            self.peak_abs_error_frames.to_string(),
        );
        fields.insert(
            "last_good_timecode".to_string(),
            self.last_good_timecode
                .map_or_else(|| "无".to_string(), SmpteTimecode::format_smpte),
        );
        let digest_hex = compute_fields_digest(&fields);
        ChaseAuditSnapshot { fields, digest_hex }
    }

    fn update_active_source(&mut self, input: &ChaseTickInput) -> Option<SourceSwitchReason> {
        let Some(secondary) = self.config.secondary_source else {
            return None;
        };

        if input.primary_timecode.is_some() {
            self.primary_dropout_streak = 0;
            self.primary_recovery_streak = self.primary_recovery_streak.saturating_add(1);
            if self.active_source == secondary
                && self.config.auto_revert_to_primary
                && self.primary_recovery_streak >= self.config.recovery_stable_frames
            {
                self.active_source = self.config.primary_source;
                self.total_source_switches = self.total_source_switches.saturating_add(1);
                self.push_audit("主源稳定恢复切回");
                return Some(SourceSwitchReason::PrimaryRecovered);
            }
        } else {
            self.primary_recovery_streak = 0;
            self.primary_dropout_streak = self.primary_dropout_streak.saturating_add(1);
            if self.active_source == self.config.primary_source
                && input.secondary_timecode.is_some()
                && self.primary_dropout_streak >= self.config.primary_dropout_failover_frames
            {
                self.active_source = secondary;
                self.total_source_switches = self.total_source_switches.saturating_add(1);
                self.push_audit("主源丢帧倒换至备源");
                return Some(SourceSwitchReason::PrimaryDropoutFailover);
            }
        }
        None
    }

    fn handle_dropout(
        &mut self,
        local_playhead: SmpteTimecode,
        switched_source: Option<SourceSwitchReason>,
        jitter_exceeded: bool,
    ) -> Result<ChaseDecision, TimecodeChaseError> {
        self.dropout_streak = self.dropout_streak.saturating_add(1);
        self.total_dropouts = self.total_dropouts.saturating_add(1);
        self.in_window_streak = 0;

        if self.state == ChaseState::Unlocked {
            return Ok(ChaseDecision {
                state: ChaseState::Unlocked,
                active_source: self.active_source,
                action: ChaseAction::Hold,
                error_frames: 0,
                slew_ppm: 0.0,
                switched_source,
                jitter_exceeded,
            });
        }

        if self.dropout_streak <= self.config.flywheel_hold_frames {
            let next_playhead = local_playhead.advance_frames(1)?;
            self.transition_to(ChaseState::FlywheelHold, "外部时间码丢失进入飞轮保持");
            Ok(ChaseDecision {
                state: self.state,
                active_source: self.active_source,
                action: ChaseAction::ExtrapolateFlywheel { next_playhead },
                error_frames: 0,
                slew_ppm: 0.0,
                switched_source,
                jitter_exceeded,
            })
        } else {
            self.transition_to(ChaseState::Faulted, "飞轮保持超时触发失锁故障");
            Ok(ChaseDecision {
                state: self.state,
                active_source: self.active_source,
                action: ChaseAction::StopFaulted,
                error_frames: 0,
                slew_ppm: 0.0,
                switched_source,
                jitter_exceeded,
            })
        }
    }

    fn transition_to(&mut self, next: ChaseState, reason: &'static str) {
        if self.state != next {
            self.state = next;
            self.push_audit(reason);
        }
    }

    fn push_audit(&mut self, reason: &'static str) {
        if self.audit_log.len() >= MAX_AUDIT_EVENTS {
            self.audit_log.remove(0);
        }
        self.audit_log.push(ChaseAuditEvent {
            tick: self.tick_count,
            state: self.state,
            source: self.active_source,
            reason,
        });
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChaseCue {
    pub id: u32,
    pub label: String,
    pub position: SmpteTimecode,
    pub tolerance_frames: u32,
    pub armed: bool,
    pub fire_count: u64,
}

#[derive(Debug, Clone)]
pub struct ChaseCueTable {
    cues: BTreeMap<u32, ChaseCue>,
}

impl Default for ChaseCueTable {
    fn default() -> Self {
        Self::new()
    }
}

impl ChaseCueTable {
    pub fn new() -> Self {
        Self {
            cues: BTreeMap::new(),
        }
    }

    pub fn insert(
        &mut self,
        id: u32,
        label: String,
        position: SmpteTimecode,
        tolerance_frames: u32,
    ) -> Result<(), TimecodeChaseError> {
        if self.cues.contains_key(&id) {
            return Err(TimecodeChaseError::DuplicateCueId { id });
        }
        if self.cues.len() >= MAX_CUES {
            return Err(TimecodeChaseError::CueCapacityExceeded { limit: MAX_CUES });
        }
        self.cues.insert(
            id,
            ChaseCue {
                id,
                label,
                position,
                tolerance_frames,
                armed: true,
                fire_count: 0,
            },
        );
        Ok(())
    }

    pub fn rearm(&mut self, id: u32) -> Result<(), TimecodeChaseError> {
        let cue = self
            .cues
            .get_mut(&id)
            .ok_or(TimecodeChaseError::CueNotFound { id })?;
        cue.armed = true;
        Ok(())
    }

    pub fn rearm_all(&mut self) {
        for cue in self.cues.values_mut() {
            cue.armed = true;
        }
    }

    pub fn evaluate(&mut self, current: SmpteTimecode) -> Vec<u32> {
        let mut fired = Vec::new();
        for cue in self.cues.values_mut() {
            if !cue.armed || cue.position.rate != current.rate {
                continue;
            }
            let dist = current.signed_distance_frames(cue.position).unsigned_abs();
            if dist <= u64::from(cue.tolerance_frames) {
                cue.armed = false;
                cue.fire_count = cue.fire_count.saturating_add(1);
                fired.push(cue.id);
            }
        }
        fired
    }

    pub fn len(&self) -> usize {
        self.cues.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cues.is_empty()
    }

    pub fn get(&self, id: u32) -> Option<&ChaseCue> {
        self.cues.get(&id)
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_fields_digest(fields: &BTreeMap<String, String>) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    for (key, value) in fields {
        fnv1a_update(&mut hash, key.as_bytes());
        fnv1a_update(&mut hash, b"=");
        fnv1a_update(&mut hash, value.as_bytes());
        fnv1a_update(&mut hash, b"\n");
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests;
