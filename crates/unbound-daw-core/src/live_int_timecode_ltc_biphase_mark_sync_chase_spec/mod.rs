use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const LTC_FRAME_BITS: usize = 80;
const LTC_FRAME_BYTES: usize = 10;
const LTC_HALF_CELLS_PER_FRAME: usize = 160;
const LTC_SYNC_WORD_FORWARD: u16 = 0x3FFD;
const LTC_SYNC_WORD_REVERSE: u16 = 0xBFFC;
const DF_FRAMES_PER_TEN_MINUTES: u64 = 17_982;
const DF_FRAMES_PER_NON_TENTH_MINUTE: u64 = 1_798;
const DF_FRAMES_PER_TENTH_MINUTE: u64 = 1_800;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LtcSpecError {
    InvalidTimecodeComponent {
        field: &'static str,
        value: u32,
        max: u32,
    },
    DropFrameIllegalTimecode {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    FrameIndexOutOfRange {
        index: u64,
        max_exclusive: u64,
    },
    InvalidUserBitsGroup {
        group_index: usize,
        value: u8,
    },
    InvalidSyncWord {
        observed_tail: u16,
        observed_head: u16,
    },
    BiphaseParityMismatch {
        ones_count: u8,
    },
    BcdDigitOutOfRange {
        field: &'static str,
        value: u8,
        max: u8,
    },
    FrameRateDropFlagMismatch {
        frame_rate_drop: bool,
        bit_drop_flag: bool,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBiphaseSignal {
        reason: String,
    },
    InvalidConfig {
        field: &'static str,
        reason: String,
    },
    InvalidTimeDelta {
        reason: String,
    },
    FrameRateMismatch {
        current_rate: LtcFrameRate,
        incoming_rate: LtcFrameRate,
    },
}

impl fmt::Display for LtcSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimecodeComponent { field, value, max } => {
                write!(
                    f,
                    "时间码字段「{}」数值 {} 超出允许上限 {}",
                    field, value, max
                )
            }
            Self::DropFrameIllegalTimecode {
                hours,
                minutes,
                seconds,
                frames,
            } => {
                write!(
                    f,
                    "掉帧时间码 {:02}:{:02}:{:02};{:02} 为非整十分钟跳过的非法帧号",
                    hours, minutes, seconds, frames
                )
            }
            Self::FrameIndexOutOfRange {
                index,
                max_exclusive,
            } => {
                write!(
                    f,
                    "帧序号 {} 超出单日时间码范围（上限不含 {}）",
                    index, max_exclusive
                )
            }
            Self::InvalidUserBitsGroup { group_index, value } => {
                write!(
                    f,
                    "用户位分组 BG{} 数值 {} 超出 4 位范围（0..=15）",
                    group_index + 1,
                    value
                )
            }
            Self::InvalidSyncWord {
                observed_tail,
                observed_head,
            } => {
                write!(
                    f,
                    "未识别到有效 16 位 LTC 同步字（尾部 0x{:04X}，头部 0x{:04X}）",
                    observed_tail, observed_head
                )
            }
            Self::BiphaseParityMismatch { ones_count } => {
                write!(
                    f,
                    "双相标记校正位校验失败：80 位帧中 1 的个数为 {}（应为偶数）",
                    ones_count
                )
            }
            Self::BcdDigitOutOfRange { field, value, max } => {
                write!(
                    f,
                    "BCD 字段「{}」解码值 {} 超出合法范围（0..={}）",
                    field, value, max
                )
            }
            Self::FrameRateDropFlagMismatch {
                frame_rate_drop,
                bit_drop_flag,
            } => {
                write!(
                    f,
                    "帧率掉帧属性（{}）与 LTC 掉帧标志位（{}）不一致",
                    frame_rate_drop, bit_drop_flag
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {} Hz 过低或无效，无法承载 LTC 双相标记音频信号",
                    sample_rate_hz
                )
            }
            Self::InvalidBiphaseSignal { reason } => {
                write!(f, "双相标记信号无效：{}", reason)
            }
            Self::InvalidConfig { field, reason } => {
                write!(f, "配置项「{}」无效：{}", field, reason)
            }
            Self::InvalidTimeDelta { reason } => {
                write!(f, "时间步长无效：{}", reason)
            }
            Self::FrameRateMismatch {
                current_rate,
                incoming_rate,
            } => {
                write!(
                    f,
                    "时间码帧率不一致：当前为 {}，输入为 {}",
                    current_rate.label(),
                    incoming_rate.label()
                )
            }
        }
    }
}

impl Error for LtcSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LtcFrameRate {
    Fps24,
    Fps25,
    Fps2997Df,
    Fps2997Ndf,
    Fps30,
}

impl LtcFrameRate {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fps24 => "24fps",
            Self::Fps25 => "25fps",
            Self::Fps2997Df => "29.97fps-DF",
            Self::Fps2997Ndf => "29.97fps-NDF",
            Self::Fps30 => "30fps",
        }
    }

    pub fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Df | Self::Fps2997Ndf | Self::Fps30 => 30,
        }
    }

    pub fn exact_fps(self) -> f64 {
        match self {
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps2997Df | Self::Fps2997Ndf => 30_000.0 / 1_001.0,
            Self::Fps30 => 30.0,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Df)
    }

    pub fn is_ebu_25(self) -> bool {
        matches!(self, Self::Fps25)
    }

    pub fn frames_per_day(self) -> u64 {
        match self {
            Self::Fps24 => 24 * 3600 * 24,
            Self::Fps25 => 24 * 3600 * 25,
            Self::Fps2997Df => 24 * 6 * DF_FRAMES_PER_TEN_MINUTES,
            Self::Fps2997Ndf | Self::Fps30 => 24 * 3600 * 30,
        }
    }

    pub fn bit_rate_hz(self) -> f64 {
        self.exact_fps() * (LTC_FRAME_BITS as f64)
    }

    pub fn frame_duration_ms(self) -> f64 {
        1_000.0 / self.exact_fps()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LtcPlaybackDirection {
    Forward,
    Reverse,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LtcTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub frame_rate: LtcFrameRate,
}

impl LtcTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        frame_rate: LtcFrameRate,
    ) -> Result<Self, LtcSpecError> {
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            frame_rate,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn validate(&self) -> Result<(), LtcSpecError> {
        if self.hours > 23 {
            return Err(LtcSpecError::InvalidTimecodeComponent {
                field: "小时",
                value: u32::from(self.hours),
                max: 23,
            });
        }
        if self.minutes > 59 {
            return Err(LtcSpecError::InvalidTimecodeComponent {
                field: "分钟",
                value: u32::from(self.minutes),
                max: 59,
            });
        }
        if self.seconds > 59 {
            return Err(LtcSpecError::InvalidTimecodeComponent {
                field: "秒",
                value: u32::from(self.seconds),
                max: 59,
            });
        }
        let max_frame = self.frame_rate.nominal_fps() - 1;
        if self.frames > max_frame {
            return Err(LtcSpecError::InvalidTimecodeComponent {
                field: "帧",
                value: u32::from(self.frames),
                max: u32::from(max_frame),
            });
        }
        if self.frame_rate.is_drop_frame()
            && self.seconds == 0
            && (self.minutes % 10 != 0)
            && self.frames < 2
        {
            return Err(LtcSpecError::DropFrameIllegalTimecode {
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            });
        }
        Ok(())
    }

    pub fn to_frame_index(&self) -> Result<u64, LtcSpecError> {
        self.validate()?;
        let fps = u64::from(self.frame_rate.nominal_fps());
        let h = u64::from(self.hours);
        let m = u64::from(self.minutes);
        let s = u64::from(self.seconds);
        let f = u64::from(self.frames);
        let raw_index = ((h * 3600) + (m * 60) + s) * fps + f;
        if self.frame_rate.is_drop_frame() {
            let total_minutes = h * 60 + m;
            let dropped = 2 * (total_minutes - (total_minutes / 10));
            Ok(raw_index - dropped)
        } else {
            Ok(raw_index)
        }
    }

    pub fn from_frame_index(index: u64, frame_rate: LtcFrameRate) -> Result<Self, LtcSpecError> {
        let max_exclusive = frame_rate.frames_per_day();
        if index >= max_exclusive {
            return Err(LtcSpecError::FrameIndexOutOfRange {
                index,
                max_exclusive,
            });
        }
        if frame_rate.is_drop_frame() {
            let ten_min_blocks = index / DF_FRAMES_PER_TEN_MINUTES;
            let rem = index % DF_FRAMES_PER_TEN_MINUTES;
            let (extra_minutes, frame_in_minute) = if rem < DF_FRAMES_PER_TENTH_MINUTE {
                (0, rem)
            } else {
                let adjusted = rem - 2;
                let extra = adjusted / DF_FRAMES_PER_NON_TENTH_MINUTE;
                let finm = (adjusted % DF_FRAMES_PER_NON_TENTH_MINUTE) + 2;
                (extra, finm)
            };
            let total_minutes = ten_min_blocks * 10 + extra_minutes;
            let hours = (total_minutes / 60) as u8;
            let minutes = (total_minutes % 60) as u8;
            let seconds = (frame_in_minute / 30) as u8;
            let frames = (frame_in_minute % 30) as u8;
            Self::new(hours, minutes, seconds, frames, frame_rate)
        } else {
            let fps = u64::from(frame_rate.nominal_fps());
            let frames = (index % fps) as u8;
            let total_seconds = index / fps;
            let seconds = (total_seconds % 60) as u8;
            let total_minutes = total_seconds / 60;
            let minutes = (total_minutes % 60) as u8;
            let hours = (total_minutes / 60) as u8;
            Self::new(hours, minutes, seconds, frames, frame_rate)
        }
    }

    pub fn advance_frames(&self, delta: i64) -> Result<Self, LtcSpecError> {
        let current = self.to_frame_index()? as i128;
        let modulus = self.frame_rate.frames_per_day() as i128;
        let wrapped = (current + i128::from(delta)).rem_euclid(modulus) as u64;
        Self::from_frame_index(wrapped, self.frame_rate)
    }

    pub fn signed_frame_distance(&self, target: &Self) -> Result<i64, LtcSpecError> {
        if self.frame_rate != target.frame_rate {
            return Err(LtcSpecError::FrameRateMismatch {
                current_rate: self.frame_rate,
                incoming_rate: target.frame_rate,
            });
        }
        let a = self.to_frame_index()? as i64;
        let b = target.to_frame_index()? as i64;
        let day = self.frame_rate.frames_per_day() as i64;
        let mut diff = b - a;
        let half_day = day / 2;
        if diff > half_day {
            diff -= day;
        } else if diff < -half_day {
            diff += day;
        }
        Ok(diff)
    }

    pub fn format_smpte(&self) -> String {
        let sep = if self.frame_rate.is_drop_frame() {
            ';'
        } else {
            ':'
        };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LtcUserBits {
    pub groups: [u8; 8],
    pub bgf0: bool,
    pub bgf1: bool,
    pub bgf2: bool,
}

impl LtcUserBits {
    pub fn new(groups: [u8; 8], bgf0: bool, bgf1: bool, bgf2: bool) -> Result<Self, LtcSpecError> {
        let ub = Self {
            groups,
            bgf0,
            bgf1,
            bgf2,
        };
        ub.validate()?;
        Ok(ub)
    }

    pub fn zero() -> Self {
        Self::default()
    }

    pub fn validate(&self) -> Result<(), LtcSpecError> {
        for (idx, &val) in self.groups.iter().enumerate() {
            if val > 0x0F {
                return Err(LtcSpecError::InvalidUserBitsGroup {
                    group_index: idx,
                    value: val,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LtcFrame {
    pub timecode: LtcTimecode,
    pub user_bits: LtcUserBits,
    pub drop_frame_flag: bool,
    pub color_frame_flag: bool,
    pub biphase_correction_bit: bool,
    pub direction: LtcPlaybackDirection,
}

fn set_bit(bytes: &mut [u8; LTC_FRAME_BYTES], bit_index: usize, value: bool) {
    let byte_idx = bit_index / 8;
    let bit_in_byte = bit_index % 8;
    if value {
        bytes[byte_idx] |= 1u8 << bit_in_byte;
    } else {
        bytes[byte_idx] &= !(1u8 << bit_in_byte);
    }
}

fn get_bit(bytes: &[u8; LTC_FRAME_BYTES], bit_index: usize) -> bool {
    let byte_idx = bit_index / 8;
    let bit_in_byte = bit_index % 8;
    ((bytes[byte_idx] >> bit_in_byte) & 1) != 0
}

fn write_lsb_field(bytes: &mut [u8; LTC_FRAME_BYTES], start_bit: usize, width: usize, value: u8) {
    for offset in 0..width {
        let bit_val = ((value >> offset) & 1) != 0;
        set_bit(bytes, start_bit + offset, bit_val);
    }
}

fn read_lsb_field(bytes: &[u8; LTC_FRAME_BYTES], start_bit: usize, width: usize) -> u8 {
    let mut acc = 0u8;
    for offset in 0..width {
        if get_bit(bytes, start_bit + offset) {
            acc |= 1u8 << offset;
        }
    }
    acc
}

fn read_msb_u16(bytes: &[u8; LTC_FRAME_BYTES], start_bit: usize) -> u16 {
    let mut acc = 0u16;
    for offset in 0..16 {
        acc <<= 1;
        if get_bit(bytes, start_bit + offset) {
            acc |= 1;
        }
    }
    acc
}

fn write_msb_u16(bytes: &mut [u8; LTC_FRAME_BYTES], start_bit: usize, value: u16) {
    for offset in 0..16 {
        let shift = 15 - offset;
        let bit_val = ((value >> shift) & 1) != 0;
        set_bit(bytes, start_bit + offset, bit_val);
    }
}

fn reverse_80_bits(bytes: &[u8; LTC_FRAME_BYTES]) -> [u8; LTC_FRAME_BYTES] {
    let mut reversed = [0u8; LTC_FRAME_BYTES];
    for bit_idx in 0..LTC_FRAME_BITS {
        if get_bit(bytes, bit_idx) {
            set_bit(&mut reversed, (LTC_FRAME_BITS - 1) - bit_idx, true);
        }
    }
    reversed
}

fn count_ones(bytes: &[u8; LTC_FRAME_BYTES]) -> u8 {
    let mut total = 0u8;
    for &b in bytes {
        total += b.count_ones() as u8;
    }
    total
}

impl LtcFrame {
    pub fn new(
        timecode: LtcTimecode,
        user_bits: LtcUserBits,
        color_frame_flag: bool,
    ) -> Result<Self, LtcSpecError> {
        timecode.validate()?;
        user_bits.validate()?;
        Ok(Self {
            timecode,
            user_bits,
            drop_frame_flag: timecode.frame_rate.is_drop_frame(),
            color_frame_flag,
            biphase_correction_bit: false,
            direction: LtcPlaybackDirection::Forward,
        })
    }

    pub fn sync_word_forward() -> u16 {
        LTC_SYNC_WORD_FORWARD
    }

    pub fn sync_word_reverse() -> u16 {
        LTC_SYNC_WORD_REVERSE
    }

    pub fn encode_bits(&self) -> Result<[u8; LTC_FRAME_BYTES], LtcSpecError> {
        self.timecode.validate()?;
        self.user_bits.validate()?;
        if self.drop_frame_flag != self.timecode.frame_rate.is_drop_frame() {
            return Err(LtcSpecError::FrameRateDropFlagMismatch {
                frame_rate_drop: self.timecode.frame_rate.is_drop_frame(),
                bit_drop_flag: self.drop_frame_flag,
            });
        }
        let mut bytes = [0u8; LTC_FRAME_BYTES];
        write_lsb_field(&mut bytes, 0, 4, self.timecode.frames % 10);
        write_lsb_field(&mut bytes, 4, 4, self.user_bits.groups[0]);
        write_lsb_field(&mut bytes, 8, 2, self.timecode.frames / 10);
        set_bit(&mut bytes, 10, self.drop_frame_flag);
        set_bit(&mut bytes, 11, self.color_frame_flag);
        write_lsb_field(&mut bytes, 12, 4, self.user_bits.groups[1]);

        write_lsb_field(&mut bytes, 16, 4, self.timecode.seconds % 10);
        write_lsb_field(&mut bytes, 20, 4, self.user_bits.groups[2]);
        write_lsb_field(&mut bytes, 24, 3, self.timecode.seconds / 10);
        write_lsb_field(&mut bytes, 28, 4, self.user_bits.groups[3]);

        write_lsb_field(&mut bytes, 32, 4, self.timecode.minutes % 10);
        write_lsb_field(&mut bytes, 36, 4, self.user_bits.groups[4]);
        write_lsb_field(&mut bytes, 40, 3, self.timecode.minutes / 10);
        write_lsb_field(&mut bytes, 44, 4, self.user_bits.groups[5]);

        write_lsb_field(&mut bytes, 48, 4, self.timecode.hours % 10);
        write_lsb_field(&mut bytes, 52, 4, self.user_bits.groups[6]);
        write_lsb_field(&mut bytes, 56, 2, self.timecode.hours / 10);
        set_bit(&mut bytes, 58, self.user_bits.bgf1);
        write_lsb_field(&mut bytes, 60, 4, self.user_bits.groups[7]);

        write_msb_u16(&mut bytes, 64, LTC_SYNC_WORD_FORWARD);

        let parity_bit_pos = if self.timecode.frame_rate.is_ebu_25() {
            set_bit(&mut bytes, 27, self.user_bits.bgf0);
            set_bit(&mut bytes, 43, self.user_bits.bgf2);
            59
        } else {
            set_bit(&mut bytes, 43, self.user_bits.bgf0);
            set_bit(&mut bytes, 59, self.user_bits.bgf2);
            27
        };

        set_bit(&mut bytes, parity_bit_pos, false);
        let ones = count_ones(&bytes);
        if ones % 2 != 0 {
            set_bit(&mut bytes, parity_bit_pos, true);
        }

        Ok(bytes)
    }

    pub fn decode_bits(
        raw_bytes: &[u8; LTC_FRAME_BYTES],
        frame_rate: LtcFrameRate,
        strict_parity: bool,
    ) -> Result<Self, LtcSpecError> {
        let tail_sync = read_msb_u16(raw_bytes, 64);
        let head_sync = read_msb_u16(raw_bytes, 0);
        let (canonical, direction) = if tail_sync == LTC_SYNC_WORD_FORWARD {
            (*raw_bytes, LtcPlaybackDirection::Forward)
        } else if head_sync == LTC_SYNC_WORD_REVERSE {
            (reverse_80_bits(raw_bytes), LtcPlaybackDirection::Reverse)
        } else {
            return Err(LtcSpecError::InvalidSyncWord {
                observed_tail: tail_sync,
                observed_head: head_sync,
            });
        };

        let ones = count_ones(&canonical);
        if strict_parity && (ones % 2 != 0) {
            return Err(LtcSpecError::BiphaseParityMismatch { ones_count: ones });
        }

        let frame_units = read_lsb_field(&canonical, 0, 4);
        let frame_tens = read_lsb_field(&canonical, 8, 2);
        let sec_units = read_lsb_field(&canonical, 16, 4);
        let sec_tens = read_lsb_field(&canonical, 24, 3);
        let min_units = read_lsb_field(&canonical, 32, 4);
        let min_tens = read_lsb_field(&canonical, 40, 3);
        let hour_units = read_lsb_field(&canonical, 48, 4);
        let hour_tens = read_lsb_field(&canonical, 56, 2);

        if frame_units > 9 {
            return Err(LtcSpecError::BcdDigitOutOfRange {
                field: "帧个位",
                value: frame_units,
                max: 9,
            });
        }
        if sec_units > 9 {
            return Err(LtcSpecError::BcdDigitOutOfRange {
                field: "秒个位",
                value: sec_units,
                max: 9,
            });
        }
        if min_units > 9 {
            return Err(LtcSpecError::BcdDigitOutOfRange {
                field: "分个位",
                value: min_units,
                max: 9,
            });
        }
        if hour_units > 9 {
            return Err(LtcSpecError::BcdDigitOutOfRange {
                field: "时个位",
                value: hour_units,
                max: 9,
            });
        }

        let frames = frame_tens * 10 + frame_units;
        let seconds = sec_tens * 10 + sec_units;
        let minutes = min_tens * 10 + min_units;
        let hours = hour_tens * 10 + hour_units;

        let drop_frame_flag = get_bit(&canonical, 10);
        let color_frame_flag = get_bit(&canonical, 11);
        if drop_frame_flag != frame_rate.is_drop_frame() {
            return Err(LtcSpecError::FrameRateDropFlagMismatch {
                frame_rate_drop: frame_rate.is_drop_frame(),
                bit_drop_flag: drop_frame_flag,
            });
        }

        let timecode = LtcTimecode::new(hours, minutes, seconds, frames, frame_rate)?;

        let groups = [
            read_lsb_field(&canonical, 4, 4),
            read_lsb_field(&canonical, 12, 4),
            read_lsb_field(&canonical, 20, 4),
            read_lsb_field(&canonical, 28, 4),
            read_lsb_field(&canonical, 36, 4),
            read_lsb_field(&canonical, 44, 4),
            read_lsb_field(&canonical, 52, 4),
            read_lsb_field(&canonical, 60, 4),
        ];

        let (bgf0, bgf1, bgf2, biphase_correction_bit) = if frame_rate.is_ebu_25() {
            (
                get_bit(&canonical, 27),
                get_bit(&canonical, 58),
                get_bit(&canonical, 43),
                get_bit(&canonical, 59),
            )
        } else {
            (
                get_bit(&canonical, 43),
                get_bit(&canonical, 58),
                get_bit(&canonical, 59),
                get_bit(&canonical, 27),
            )
        };

        let user_bits = LtcUserBits::new(groups, bgf0, bgf1, bgf2)?;

        Ok(Self {
            timecode,
            user_bits,
            drop_frame_flag,
            color_frame_flag,
            biphase_correction_bit,
            direction,
        })
    }
}

pub struct BiphaseMarkCodec;

impl BiphaseMarkCodec {
    pub fn encode_half_cells(
        raw_bytes: &[u8; LTC_FRAME_BYTES],
        initial_level: i8,
    ) -> Result<Vec<i8>, LtcSpecError> {
        let mut level = if initial_level >= 0 { 1i8 } else { -1i8 };
        let mut out = Vec::with_capacity(LTC_HALF_CELLS_PER_FRAME);
        for bit_idx in 0..LTC_FRAME_BITS {
            level = -level;
            out.push(level);
            if get_bit(raw_bytes, bit_idx) {
                level = -level;
            }
            out.push(level);
        }
        Ok(out)
    }

    pub fn decode_half_cells(levels: &[i8]) -> Result<[u8; LTC_FRAME_BYTES], LtcSpecError> {
        if levels.len() != LTC_HALF_CELLS_PER_FRAME {
            return Err(LtcSpecError::InvalidBiphaseSignal {
                reason: format!(
                    "半码元序列长度为 {}，必须等于 {}",
                    levels.len(),
                    LTC_HALF_CELLS_PER_FRAME
                ),
            });
        }
        let mut bytes = [0u8; LTC_FRAME_BYTES];
        for bit_idx in 0..LTC_FRAME_BITS {
            let first = levels[bit_idx * 2];
            let second = levels[bit_idx * 2 + 1];
            if first == 0 || second == 0 {
                return Err(LtcSpecError::InvalidBiphaseSignal {
                    reason: format!("第 {} 位存在零电平半码元，无法判定双相跳变", bit_idx),
                });
            }
            let first_pos = first > 0;
            let second_pos = second > 0;
            if bit_idx > 0 {
                let prev_second_pos = levels[bit_idx * 2 - 1] > 0;
                if prev_second_pos == first_pos {
                    return Err(LtcSpecError::InvalidBiphaseSignal {
                        reason: format!("第 {} 位起始边界缺少必需的双相时钟跳变", bit_idx),
                    });
                }
            }
            set_bit(&mut bytes, bit_idx, first_pos != second_pos);
        }
        Ok(bytes)
    }

    pub fn encode_pcm_samples(
        raw_bytes: &[u8; LTC_FRAME_BYTES],
        sample_rate_hz: u32,
        frame_rate: LtcFrameRate,
        initial_level: i8,
        amplitude: f64,
        speed_ratio: f64,
    ) -> Result<Vec<f64>, LtcSpecError> {
        if sample_rate_hz < 8_000 {
            return Err(LtcSpecError::InvalidSampleRate { sample_rate_hz });
        }
        if !amplitude.is_finite() || amplitude <= 0.0 || amplitude > 1.0 {
            return Err(LtcSpecError::InvalidConfig {
                field: "幅值",
                reason: "幅值必须位于 (0.0, 1.0] 区间内".to_string(),
            });
        }
        if !speed_ratio.is_finite() || speed_ratio <= 0.0 {
            return Err(LtcSpecError::InvalidConfig {
                field: "播放倍率",
                reason: "播放倍率必须为有限正数".to_string(),
            });
        }
        let half_cells = Self::encode_half_cells(raw_bytes, initial_level)?;
        let half_cell_rate = frame_rate.bit_rate_hz() * 2.0 * speed_ratio;
        let samples_per_half_cell = f64::from(sample_rate_hz) / half_cell_rate;
        if samples_per_half_cell < 2.0 {
            return Err(LtcSpecError::InvalidSampleRate { sample_rate_hz });
        }
        let total_samples =
            (samples_per_half_cell * (LTC_HALF_CELLS_PER_FRAME as f64)).round() as usize;
        let mut pcm = Vec::with_capacity(total_samples);
        for sample_idx in 0..total_samples {
            let cell_idx = ((sample_idx as f64) / samples_per_half_cell).floor() as usize;
            let clamped_idx = cell_idx.min(LTC_HALF_CELLS_PER_FRAME - 1);
            let sample = f64::from(half_cells[clamped_idx]) * amplitude;
            pcm.push(sample);
        }
        Ok(pcm)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LtcStreamDecoderConfig {
    pub sample_rate_hz: u32,
    pub frame_rate: LtcFrameRate,
    pub hysteresis_threshold: f64,
    pub min_speed_ratio: f64,
    pub max_speed_ratio: f64,
    pub period_smoothing_alpha: f64,
    pub strict_parity: bool,
}

impl LtcStreamDecoderConfig {
    pub fn new(sample_rate_hz: u32, frame_rate: LtcFrameRate) -> Result<Self, LtcSpecError> {
        let cfg = Self {
            sample_rate_hz,
            frame_rate,
            hysteresis_threshold: 0.05,
            min_speed_ratio: 0.25,
            max_speed_ratio: 4.0,
            period_smoothing_alpha: 0.15,
            strict_parity: true,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), LtcSpecError> {
        if self.sample_rate_hz < 8_000 {
            return Err(LtcSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.hysteresis_threshold.is_finite()
            || self.hysteresis_threshold < 0.0
            || self.hysteresis_threshold >= 0.9
        {
            return Err(LtcSpecError::InvalidConfig {
                field: "滞回阈值",
                reason: "滞回阈值必须位于 [0.0, 0.9) 区间内".to_string(),
            });
        }
        if !self.min_speed_ratio.is_finite()
            || !self.max_speed_ratio.is_finite()
            || self.min_speed_ratio <= 0.0
            || self.min_speed_ratio > self.max_speed_ratio
        {
            return Err(LtcSpecError::InvalidConfig {
                field: "变速识别范围",
                reason: "最小倍率必须大于 0 且不大于最大倍率".to_string(),
            });
        }
        if !self.period_smoothing_alpha.is_finite()
            || self.period_smoothing_alpha <= 0.0
            || self.period_smoothing_alpha > 1.0
        {
            return Err(LtcSpecError::InvalidConfig {
                field: "周期平滑系数",
                reason: "平滑系数必须位于 (0.0, 1.0] 区间内".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct LtcStreamDecoder {
    config: LtcStreamDecoderConfig,
    last_state: i8,
    samples_since_transition: u64,
    has_seen_transition: bool,
    estimated_bit_period_samples: f64,
    pending_short_half: bool,
    shift_bits: Vec<bool>,
    bits_since_last_frame: usize,
    telemetry: BTreeMap<String, u64>,
}

impl LtcStreamDecoder {
    pub fn new(config: LtcStreamDecoderConfig) -> Result<Self, LtcSpecError> {
        config.validate()?;
        let nominal_bit_period = f64::from(config.sample_rate_hz) / config.frame_rate.bit_rate_hz();
        Ok(Self {
            config,
            last_state: 0,
            samples_since_transition: 0,
            has_seen_transition: false,
            estimated_bit_period_samples: nominal_bit_period,
            pending_short_half: false,
            shift_bits: Vec::with_capacity(LTC_FRAME_BITS),
            bits_since_last_frame: LTC_FRAME_BITS,
            telemetry: BTreeMap::new(),
        })
    }

    pub fn estimated_bit_period_samples(&self) -> f64 {
        self.estimated_bit_period_samples
    }

    pub fn telemetry(&self) -> &BTreeMap<String, u64> {
        &self.telemetry
    }

    fn bump_metric(&mut self, key: &str) {
        let entry = self.telemetry.entry(key.to_string()).or_insert(0);
        *entry += 1;
    }

    fn push_decoded_bit(&mut self, bit: bool, decoded_out: &mut Vec<LtcFrame>) {
        if self.shift_bits.len() == LTC_FRAME_BITS {
            self.shift_bits.remove(0);
        }
        self.shift_bits.push(bit);
        self.bits_since_last_frame = self.bits_since_last_frame.saturating_add(1);

        if self.shift_bits.len() < LTC_FRAME_BITS {
            return;
        }
        if self.bits_since_last_frame < LTC_FRAME_BITS {
            let mut tail_sync = 0u16;
            for offset in 0..16 {
                tail_sync <<= 1;
                if self.shift_bits[64 + offset] {
                    tail_sync |= 1;
                }
            }
            let mut head_sync = 0u16;
            for offset in 0..16 {
                head_sync <<= 1;
                if self.shift_bits[offset] {
                    head_sync |= 1;
                }
            }
            if tail_sync != LTC_SYNC_WORD_FORWARD && head_sync != LTC_SYNC_WORD_REVERSE {
                return;
            }
        }

        let mut candidate = [0u8; LTC_FRAME_BYTES];
        for (idx, &b) in self.shift_bits.iter().enumerate() {
            set_bit(&mut candidate, idx, b);
        }

        let tail_sync = read_msb_u16(&candidate, 64);
        let head_sync = read_msb_u16(&candidate, 0);
        if tail_sync != LTC_SYNC_WORD_FORWARD && head_sync != LTC_SYNC_WORD_REVERSE {
            return;
        }

        self.bump_metric("sync_word_hits");
        match LtcFrame::decode_bits(
            &candidate,
            self.config.frame_rate,
            self.config.strict_parity,
        ) {
            Ok(frame) => {
                self.bump_metric("frames_decoded");
                match frame.direction {
                    LtcPlaybackDirection::Forward => self.bump_metric("forward_frames"),
                    LtcPlaybackDirection::Reverse => self.bump_metric("reverse_frames"),
                    LtcPlaybackDirection::Unknown => {}
                }
                self.bits_since_last_frame = 0;
                decoded_out.push(frame);
            }
            Err(LtcSpecError::BiphaseParityMismatch { .. }) => {
                self.bump_metric("parity_errors");
            }
            Err(_) => {
                self.bump_metric("decode_rejections");
            }
        }
    }

    pub fn feed_samples(&mut self, samples: &[f64]) -> Vec<LtcFrame> {
        let mut decoded_out = Vec::new();
        let nominal_bit_period =
            f64::from(self.config.sample_rate_hz) / self.config.frame_rate.bit_rate_hz();
        let min_bit_period = nominal_bit_period / self.config.max_speed_ratio;
        let max_bit_period = nominal_bit_period / self.config.min_speed_ratio;

        for &sample in samples {
            if !sample.is_finite() {
                continue;
            }
            let new_state = if sample > self.config.hysteresis_threshold {
                1i8
            } else if sample < -self.config.hysteresis_threshold {
                -1i8
            } else {
                self.last_state
            };

            if new_state == 0 {
                continue;
            }

            if self.last_state == 0 {
                self.last_state = new_state;
                self.samples_since_transition = 1;
                self.has_seen_transition = true;
                continue;
            }

            if new_state != self.last_state {
                self.last_state = new_state;
                let interval = self.samples_since_transition as f64;
                self.samples_since_transition = 1;

                let split_threshold = self.estimated_bit_period_samples * 0.75;
                let min_valid_half = min_bit_period * 0.30;
                let max_valid_full = max_bit_period * 1.45;

                if interval < min_valid_half || interval > max_valid_full {
                    self.pending_short_half = false;
                    self.bump_metric("interval_outliers");
                    continue;
                }

                if interval < split_threshold {
                    if self.pending_short_half {
                        self.pending_short_half = false;
                        let measured_full = (interval * 2.0).clamp(min_bit_period, max_bit_period);
                        self.estimated_bit_period_samples = self.estimated_bit_period_samples
                            * (1.0 - self.config.period_smoothing_alpha)
                            + measured_full * self.config.period_smoothing_alpha;
                        self.push_decoded_bit(true, &mut decoded_out);
                    } else {
                        self.pending_short_half = true;
                    }
                } else {
                    if self.pending_short_half {
                        self.pending_short_half = false;
                        self.bump_metric("framing_slips");
                    }
                    let measured_full = interval.clamp(min_bit_period, max_bit_period);
                    self.estimated_bit_period_samples = self.estimated_bit_period_samples
                        * (1.0 - self.config.period_smoothing_alpha)
                        + measured_full * self.config.period_smoothing_alpha;
                    self.push_decoded_bit(false, &mut decoded_out);
                }
            } else {
                self.samples_since_transition = self.samples_since_transition.saturating_add(1);
            }
        }
        decoded_out
    }

    pub fn flush_trailing_edge(&mut self) -> Vec<LtcFrame> {
        let mut decoded_out = Vec::new();
        if !self.has_seen_transition || self.samples_since_transition == 0 {
            return decoded_out;
        }
        let interval = self.samples_since_transition as f64;
        let split_threshold = self.estimated_bit_period_samples * 0.75;
        if interval < split_threshold {
            if self.pending_short_half {
                self.pending_short_half = false;
                self.push_decoded_bit(true, &mut decoded_out);
            }
        } else {
            if self.pending_short_half {
                self.pending_short_half = false;
                self.bump_metric("framing_slips");
            }
            self.push_decoded_bit(false, &mut decoded_out);
        }
        self.samples_since_transition = 0;
        decoded_out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LtcSyncState {
    Unlocked,
    Acquiring,
    Locked,
    Freewheeling,
    HoldoverExpired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LtcFreewheelConfig {
    pub frame_rate: LtcFrameRate,
    pub lock_in_frames: u32,
    pub max_dropout_frames: u32,
    pub allow_reverse_lock: bool,
}

impl LtcFreewheelConfig {
    pub fn new(
        frame_rate: LtcFrameRate,
        lock_in_frames: u32,
        max_dropout_frames: u32,
        allow_reverse_lock: bool,
    ) -> Result<Self, LtcSpecError> {
        let cfg = Self {
            frame_rate,
            lock_in_frames,
            max_dropout_frames,
            allow_reverse_lock,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), LtcSpecError> {
        if self.lock_in_frames == 0 || self.lock_in_frames > 60 {
            return Err(LtcSpecError::InvalidConfig {
                field: "锁定确认帧数",
                reason: "锁定确认帧数必须位于 1..=60 范围内".to_string(),
            });
        }
        if self.max_dropout_frames == 0 || self.max_dropout_frames > 300 {
            return Err(LtcSpecError::InvalidConfig {
                field: "飞轮最大容忍掉帧数",
                reason: "飞轮最大容忍掉帧数必须位于 1..=300 范围内".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LtcFreewheelStep {
    pub state: LtcSyncState,
    pub direction: LtcPlaybackDirection,
    pub output_timecode: Option<LtcTimecode>,
    pub consecutive_dropouts: u32,
    pub is_extrapolated: bool,
    pub discontinuity_detected: bool,
}

#[derive(Debug, Clone)]
pub struct LtcFreewheelEngine {
    config: LtcFreewheelConfig,
    state: LtcSyncState,
    direction: LtcPlaybackDirection,
    current_timecode: Option<LtcTimecode>,
    consecutive_good_frames: u32,
    consecutive_dropouts: u32,
    event_counters: BTreeMap<String, u64>,
    observed_states: BTreeSet<LtcSyncState>,
}

impl LtcFreewheelEngine {
    pub fn new(config: LtcFreewheelConfig) -> Result<Self, LtcSpecError> {
        config.validate()?;
        let mut observed_states = BTreeSet::new();
        observed_states.insert(LtcSyncState::Unlocked);
        Ok(Self {
            config,
            state: LtcSyncState::Unlocked,
            direction: LtcPlaybackDirection::Unknown,
            current_timecode: None,
            consecutive_good_frames: 0,
            consecutive_dropouts: 0,
            event_counters: BTreeMap::new(),
            observed_states,
        })
    }

    pub fn state(&self) -> LtcSyncState {
        self.state
    }

    pub fn direction(&self) -> LtcPlaybackDirection {
        self.direction
    }

    pub fn current_timecode(&self) -> Option<LtcTimecode> {
        self.current_timecode
    }

    pub fn consecutive_dropout_frames(&self) -> u32 {
        self.consecutive_dropouts
    }

    pub fn event_counters(&self) -> &BTreeMap<String, u64> {
        &self.event_counters
    }

    pub fn observed_states(&self) -> &BTreeSet<LtcSyncState> {
        &self.observed_states
    }

    fn set_state(&mut self, next: LtcSyncState) {
        self.state = next;
        self.observed_states.insert(next);
    }

    fn bump(&mut self, key: &str) {
        let entry = self.event_counters.entry(key.to_string()).or_insert(0);
        *entry += 1;
    }

    pub fn on_valid_frame(&mut self, frame: &LtcFrame) -> Result<LtcFreewheelStep, LtcSpecError> {
        if frame.timecode.frame_rate != self.config.frame_rate {
            return Err(LtcSpecError::FrameRateMismatch {
                current_rate: self.config.frame_rate,
                incoming_rate: frame.timecode.frame_rate,
            });
        }
        frame.timecode.validate()?;

        if frame.direction == LtcPlaybackDirection::Reverse && !self.config.allow_reverse_lock {
            self.bump("reverse_rejected");
            self.set_state(LtcSyncState::Unlocked);
            self.direction = LtcPlaybackDirection::Unknown;
            self.consecutive_good_frames = 0;
            self.consecutive_dropouts = 0;
            self.current_timecode = None;
            return Ok(LtcFreewheelStep {
                state: self.state,
                direction: self.direction,
                output_timecode: None,
                consecutive_dropouts: 0,
                is_extrapolated: false,
                discontinuity_detected: true,
            });
        }

        let mut discontinuity = false;
        let unit_step: i64 = match frame.direction {
            LtcPlaybackDirection::Forward => 1,
            LtcPlaybackDirection::Reverse => -1,
            LtcPlaybackDirection::Unknown => 0,
        };

        if let Some(prev_tc) = self.current_timecode {
            let delta = prev_tc.signed_frame_distance(&frame.timecode)?;
            let same_dir = self.direction == frame.direction;
            if same_dir && delta == unit_step {
                self.consecutive_good_frames = self.consecutive_good_frames.saturating_add(1);
                if self.state == LtcSyncState::Freewheeling {
                    self.bump("freewheel_recovered");
                }
            } else {
                discontinuity = true;
                self.bump("discontinuities");
                self.consecutive_good_frames = 1;
                if self.direction != frame.direction
                    && self.direction != LtcPlaybackDirection::Unknown
                {
                    self.bump("direction_reversals");
                }
            }
        } else {
            self.consecutive_good_frames = 1;
        }

        self.direction = frame.direction;
        self.current_timecode = Some(frame.timecode);
        self.consecutive_dropouts = 0;

        if self.consecutive_good_frames >= self.config.lock_in_frames {
            if self.state != LtcSyncState::Locked {
                self.bump("lock_acquisitions");
            }
            self.set_state(LtcSyncState::Locked);
        } else {
            self.set_state(LtcSyncState::Acquiring);
        }

        Ok(LtcFreewheelStep {
            state: self.state,
            direction: self.direction,
            output_timecode: self.current_timecode,
            consecutive_dropouts: 0,
            is_extrapolated: false,
            discontinuity_detected: discontinuity,
        })
    }

    pub fn on_dropout_tick(&mut self) -> Result<LtcFreewheelStep, LtcSpecError> {
        self.bump("dropout_ticks");
        match self.state {
            LtcSyncState::Locked | LtcSyncState::Freewheeling => {
                let next_dropouts = self.consecutive_dropouts.saturating_add(1);
                if next_dropouts <= self.config.max_dropout_frames {
                    let step_delta = match self.direction {
                        LtcPlaybackDirection::Forward => 1i64,
                        LtcPlaybackDirection::Reverse => -1i64,
                        LtcPlaybackDirection::Unknown => 0i64,
                    };
                    let extrapolated = match self.current_timecode {
                        Some(tc) => Some(tc.advance_frames(step_delta)?),
                        None => None,
                    };
                    self.current_timecode = extrapolated;
                    self.consecutive_dropouts = next_dropouts;
                    if self.state == LtcSyncState::Locked {
                        self.bump("freewheel_entries");
                    }
                    self.set_state(LtcSyncState::Freewheeling);
                    Ok(LtcFreewheelStep {
                        state: self.state,
                        direction: self.direction,
                        output_timecode: self.current_timecode,
                        consecutive_dropouts: self.consecutive_dropouts,
                        is_extrapolated: true,
                        discontinuity_detected: false,
                    })
                } else {
                    self.consecutive_dropouts = next_dropouts;
                    self.consecutive_good_frames = 0;
                    self.bump("holdover_expirations");
                    self.set_state(LtcSyncState::HoldoverExpired);
                    Ok(LtcFreewheelStep {
                        state: self.state,
                        direction: self.direction,
                        output_timecode: self.current_timecode,
                        consecutive_dropouts: self.consecutive_dropouts,
                        is_extrapolated: false,
                        discontinuity_detected: true,
                    })
                }
            }
            LtcSyncState::Acquiring => {
                self.consecutive_good_frames = 0;
                self.consecutive_dropouts = self.consecutive_dropouts.saturating_add(1);
                self.set_state(LtcSyncState::Unlocked);
                Ok(LtcFreewheelStep {
                    state: self.state,
                    direction: self.direction,
                    output_timecode: None,
                    consecutive_dropouts: self.consecutive_dropouts,
                    is_extrapolated: false,
                    discontinuity_detected: true,
                })
            }
            LtcSyncState::Unlocked | LtcSyncState::HoldoverExpired => {
                self.consecutive_dropouts = self.consecutive_dropouts.saturating_add(1);
                Ok(LtcFreewheelStep {
                    state: self.state,
                    direction: self.direction,
                    output_timecode: None,
                    consecutive_dropouts: self.consecutive_dropouts,
                    is_extrapolated: false,
                    discontinuity_detected: false,
                })
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LtcChaseConfig {
    pub min_varispeed_ratio: f64,
    pub max_varispeed_ratio: f64,
    pub max_slew_rate_per_sec: f64,
    pub lock_deadband_ms: f64,
    pub hard_jam_threshold_ms: f64,
    pub proportional_gain_per_sec: f64,
    pub integral_gain_per_sec2: f64,
    pub integral_clamp_ms: f64,
}

impl LtcChaseConfig {
    pub fn default_broadcast() -> Self {
        Self {
            min_varispeed_ratio: 0.95,
            max_varispeed_ratio: 1.05,
            max_slew_rate_per_sec: 0.08,
            lock_deadband_ms: 0.5,
            hard_jam_threshold_ms: 500.0,
            proportional_gain_per_sec: 0.4,
            integral_gain_per_sec2: 0.05,
            integral_clamp_ms: 200.0,
        }
    }

    pub fn validate(&self) -> Result<(), LtcSpecError> {
        if !self.min_varispeed_ratio.is_finite()
            || !self.max_varispeed_ratio.is_finite()
            || self.min_varispeed_ratio <= 0.0
            || self.min_varispeed_ratio >= 1.0
            || self.max_varispeed_ratio <= 1.0
        {
            return Err(LtcSpecError::InvalidConfig {
                field: "变速追赶倍率范围",
                reason: "最小倍率须位于 (0.0, 1.0) 且最大倍率须大于 1.0".to_string(),
            });
        }
        if !self.max_slew_rate_per_sec.is_finite() || self.max_slew_rate_per_sec <= 0.0 {
            return Err(LtcSpecError::InvalidConfig {
                field: "追赶斜率限制",
                reason: "每秒最大变速斜率必须为有限正数".to_string(),
            });
        }
        if !self.lock_deadband_ms.is_finite() || self.lock_deadband_ms < 0.0 {
            return Err(LtcSpecError::InvalidConfig {
                field: "锁相死区",
                reason: "锁相死区毫秒数不能为负或非有限数".to_string(),
            });
        }
        if !self.hard_jam_threshold_ms.is_finite()
            || self.hard_jam_threshold_ms <= self.lock_deadband_ms
        {
            return Err(LtcSpecError::InvalidConfig {
                field: "硬跳转阈值",
                reason: "硬跳转阈值必须严格大于锁相死区".to_string(),
            });
        }
        if !self.proportional_gain_per_sec.is_finite() || self.proportional_gain_per_sec <= 0.0 {
            return Err(LtcSpecError::InvalidConfig {
                field: "比例增益",
                reason: "比例增益必须为有限正数".to_string(),
            });
        }
        if !self.integral_gain_per_sec2.is_finite() || self.integral_gain_per_sec2 < 0.0 {
            return Err(LtcSpecError::InvalidConfig {
                field: "积分增益",
                reason: "积分增益不能为负或非有限数".to_string(),
            });
        }
        if !self.integral_clamp_ms.is_finite() || self.integral_clamp_ms < 0.0 {
            return Err(LtcSpecError::InvalidConfig {
                field: "积分限幅",
                reason: "积分限幅不能为负或非有限数".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LtcChaseAction {
    HoldStopped,
    FreewheelCoast { ratio: f64 },
    LockedNominal { ratio: f64 },
    VarispeedChase { ratio: f64, slew_limited: bool },
    HardJam { phase_error_ms: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LtcChaseStep {
    pub action: LtcChaseAction,
    pub applied_ratio: f64,
    pub desired_ratio: f64,
    pub slew_clamped: bool,
}

#[derive(Debug, Clone)]
pub struct LtcPhaseChaseController {
    config: LtcChaseConfig,
    current_ratio: f64,
    integral_error_ms_sec: f64,
    metrics: BTreeMap<String, u64>,
}

impl LtcPhaseChaseController {
    pub fn new(config: LtcChaseConfig) -> Result<Self, LtcSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            current_ratio: 1.0,
            integral_error_ms_sec: 0.0,
            metrics: BTreeMap::new(),
        })
    }

    pub fn current_ratio(&self) -> f64 {
        self.current_ratio
    }

    pub fn metrics(&self) -> &BTreeMap<String, u64> {
        &self.metrics
    }

    pub fn reset(&mut self) {
        self.current_ratio = 1.0;
        self.integral_error_ms_sec = 0.0;
    }

    fn bump(&mut self, key: &str) {
        let entry = self.metrics.entry(key.to_string()).or_insert(0);
        *entry += 1;
    }

    pub fn step(
        &mut self,
        phase_error_ms: f64,
        direction: LtcPlaybackDirection,
        sync_state: LtcSyncState,
        dt_sec: f64,
    ) -> Result<LtcChaseStep, LtcSpecError> {
        if !dt_sec.is_finite() || dt_sec <= 0.0 {
            return Err(LtcSpecError::InvalidTimeDelta {
                reason: "步长秒数必须为有限正数".to_string(),
            });
        }
        if !phase_error_ms.is_finite() {
            return Err(LtcSpecError::InvalidTimeDelta {
                reason: "相位误差毫秒数必须为有限浮点数".to_string(),
            });
        }

        let dir_sign = match direction {
            LtcPlaybackDirection::Forward => 1.0,
            LtcPlaybackDirection::Reverse => -1.0,
            LtcPlaybackDirection::Unknown => {
                self.current_ratio = 0.0;
                self.integral_error_ms_sec = 0.0;
                self.bump("hold_stopped");
                return Ok(LtcChaseStep {
                    action: LtcChaseAction::HoldStopped,
                    applied_ratio: 0.0,
                    desired_ratio: 0.0,
                    slew_clamped: false,
                });
            }
        };

        match sync_state {
            LtcSyncState::Unlocked | LtcSyncState::HoldoverExpired | LtcSyncState::Acquiring => {
                self.current_ratio = 0.0;
                self.integral_error_ms_sec = 0.0;
                self.bump("hold_stopped");
                return Ok(LtcChaseStep {
                    action: LtcChaseAction::HoldStopped,
                    applied_ratio: 0.0,
                    desired_ratio: 0.0,
                    slew_clamped: false,
                });
            }
            LtcSyncState::Freewheeling => {
                let nominal = dir_sign;
                let max_delta = self.config.max_slew_rate_per_sec * dt_sec;
                let diff = nominal - self.current_ratio;
                let (next_ratio, slew_clamped) = if diff.abs() > max_delta {
                    (self.current_ratio + diff.signum() * max_delta, true)
                } else {
                    (nominal, false)
                };
                self.current_ratio = next_ratio;
                self.integral_error_ms_sec *= 0.9;
                self.bump("freewheel_coast_steps");
                if slew_clamped {
                    self.bump("slew_clamps");
                }
                return Ok(LtcChaseStep {
                    action: LtcChaseAction::FreewheelCoast { ratio: next_ratio },
                    applied_ratio: next_ratio,
                    desired_ratio: nominal,
                    slew_clamped,
                });
            }
            LtcSyncState::Locked => {}
        }

        if phase_error_ms.abs() > self.config.hard_jam_threshold_ms {
            self.current_ratio = dir_sign;
            self.integral_error_ms_sec = 0.0;
            self.bump("hard_jams");
            return Ok(LtcChaseStep {
                action: LtcChaseAction::HardJam { phase_error_ms },
                applied_ratio: self.current_ratio,
                desired_ratio: dir_sign,
                slew_clamped: false,
            });
        }

        if phase_error_ms.abs() <= self.config.lock_deadband_ms {
            let desired = dir_sign;
            let max_delta = self.config.max_slew_rate_per_sec * dt_sec;
            let diff = desired - self.current_ratio;
            let (next_ratio, slew_clamped) = if diff.abs() > max_delta {
                (self.current_ratio + diff.signum() * max_delta, true)
            } else {
                (desired, false)
            };
            self.current_ratio = next_ratio;
            self.integral_error_ms_sec *= 0.85;
            self.bump("locked_nominal_steps");
            if slew_clamped {
                self.bump("slew_clamps");
            }
            return Ok(LtcChaseStep {
                action: LtcChaseAction::LockedNominal { ratio: next_ratio },
                applied_ratio: next_ratio,
                desired_ratio: desired,
                slew_clamped,
            });
        }

        self.integral_error_ms_sec = (self.integral_error_ms_sec + phase_error_ms * dt_sec).clamp(
            -self.config.integral_clamp_ms,
            self.config.integral_clamp_ms,
        );

        let err_sec = phase_error_ms / 1_000.0;
        let int_sec2 = self.integral_error_ms_sec / 1_000.0;
        let correction = self.config.proportional_gain_per_sec * err_sec
            + self.config.integral_gain_per_sec2 * int_sec2;
        let raw_mag = (1.0 + correction * dir_sign).clamp(
            self.config.min_varispeed_ratio,
            self.config.max_varispeed_ratio,
        );
        let desired_ratio = raw_mag * dir_sign;

        if self.current_ratio == 0.0 {
            self.current_ratio = dir_sign;
        }
        let max_delta = self.config.max_slew_rate_per_sec * dt_sec;
        let diff = desired_ratio - self.current_ratio;
        let (next_ratio, slew_clamped) = if diff.abs() > max_delta {
            (self.current_ratio + diff.signum() * max_delta, true)
        } else {
            (desired_ratio, false)
        };

        self.current_ratio = next_ratio;
        self.bump("varispeed_chase_steps");
        if slew_clamped {
            self.bump("slew_clamps");
        }

        Ok(LtcChaseStep {
            action: LtcChaseAction::VarispeedChase {
                ratio: next_ratio,
                slew_limited: slew_clamped,
            },
            applied_ratio: next_ratio,
            desired_ratio,
            slew_clamped,
        })
    }
}

#[cfg(test)]
mod tests;
