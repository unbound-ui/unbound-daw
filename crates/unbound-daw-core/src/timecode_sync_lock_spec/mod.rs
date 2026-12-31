use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const TIMECODE_SYNC_LOCK_SCHEMA_VERSION: u32 = 1;
pub const LTC_SYNC_WORD: u16 = 0xBFFC;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;
pub const DROP_FRAME_2997_PER_MINUTE: u64 = 2;
pub const DROP_FRAME_2997_PER_10_MIN: u64 = 17_982;
pub const DROP_FRAME_2997_PER_HOUR: u64 = 107_892;
pub const DROP_FRAME_2997_PER_DAY: u64 = 2_589_408;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncLockError {
    InvalidTimecodeComponent {
        field: &'static str,
        value: u32,
        max_exclusive: u32,
    },
    DroppedFrameNumber {
        minute: u32,
        frame: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTimecodeFormat {
        input: String,
    },
    InvalidFrameIndex {
        frame_index: u64,
        max_exclusive: u64,
    },
    InvalidLtcSyncWord {
        found: u16,
    },
    InvalidLtcBcdDigit {
        field: &'static str,
        value: u8,
    },
    InvalidMtcQuarterFrameCount {
        count: usize,
    },
    InvalidMtcPieceIndex {
        index: u8,
    },
    InvalidMtcFrameRateCode {
        code: u8,
    },
    InvalidMtcSysex {
        detail: String,
    },
    InvalidClockSample {
        detail: String,
    },
    NonFiniteMetric {
        field: &'static str,
    },
    InvalidLockConfig {
        detail: String,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for SyncLockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimecodeComponent {
                field,
                value,
                max_exclusive,
            } => write!(
                f,
                "时间码字段 {field} 超出合法范围：当前值为 {value}，必须小于 {max_exclusive}"
            ),
            Self::DroppedFrameNumber { minute, frame } => write!(
                f,
                "丢帧时间码不允许使用已丢弃帧号：第 {minute} 分钟的帧号 {frame} 无效"
            ),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率必须大于零，当前值为 {sample_rate_hz} Hz")
            }
            Self::InvalidTimecodeFormat { input } => {
                write!(f, "时间码文本格式无效，无法解析：{input}")
            }
            Self::InvalidFrameIndex {
                frame_index,
                max_exclusive,
            } => write!(
                f,
                "帧序号超出 24 小时范围：当前值为 {frame_index}，必须小于 {max_exclusive}"
            ),
            Self::InvalidLtcSyncWord { found } => {
                write!(f, "LTC 同步字校验失败：期望 0xBFFC，实际为 0x{found:04X}")
            }
            Self::InvalidLtcBcdDigit { field, value } => {
                write!(f, "LTC BCD 字段 {field} 数值非法：{value}")
            }
            Self::InvalidMtcQuarterFrameCount { count } => {
                write!(f, "MTC 四分之一帧消息数量必须为 8，实际为 {count}")
            }
            Self::InvalidMtcPieceIndex { index } => {
                write!(f, "MTC 四分之一帧分片序号无效：{index}，必须处于 0..=7")
            }
            Self::InvalidMtcFrameRateCode { code } => {
                write!(f, "MTC 帧率编码无效：{code}，必须处于 0..=3")
            }
            Self::InvalidMtcSysex { detail } => {
                write!(f, "MTC 全帧 SysEx 消息无效：{detail}")
            }
            Self::InvalidClockSample { detail } => {
                write!(f, "时钟采样点无效：{detail}")
            }
            Self::NonFiniteMetric { field } => {
                write!(f, "指标字段 {field} 必须为有限数值")
            }
            Self::InvalidLockConfig { detail } => {
                write!(f, "锁相或追赶配置参数无效：{detail}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "整数或时间换算发生溢出：{context}")
            }
        }
    }
}

impl Error for SyncLockError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Df,
    Fps30,
}

impl FrameRate {
    pub const fn all() -> [Self; 5] {
        [
            Self::Fps23976,
            Self::Fps24,
            Self::Fps25,
            Self::Fps2997Df,
            Self::Fps30,
        ]
    }

    pub const fn numerator(self) -> u64 {
        match self {
            Self::Fps23976 => 24_000,
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Df => 30_000,
            Self::Fps30 => 30,
        }
    }

    pub const fn denominator(self) -> u64 {
        match self {
            Self::Fps23976 | Self::Fps2997Df => 1_001,
            Self::Fps24 | Self::Fps25 | Self::Fps30 => 1,
        }
    }

    pub const fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Df | Self::Fps30 => 30,
        }
    }

    pub const fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Df)
    }

    pub const fn mtc_rate_code(self) -> u8 {
        match self {
            Self::Fps23976 | Self::Fps24 => 0b00,
            Self::Fps25 => 0b01,
            Self::Fps2997Df => 0b10,
            Self::Fps30 => 0b11,
        }
    }

    pub fn from_mtc_rate_code(code: u8, prefer_23976: bool) -> Result<Self, SyncLockError> {
        match code {
            0b00 => {
                if prefer_23976 {
                    Ok(Self::Fps23976)
                } else {
                    Ok(Self::Fps24)
                }
            }
            0b01 => Ok(Self::Fps25),
            0b10 => Ok(Self::Fps2997Df),
            0b11 => Ok(Self::Fps30),
            other => Err(SyncLockError::InvalidMtcFrameRateCode { code: other }),
        }
    }

    pub const fn frames_per_day(self) -> u64 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24 * 3_600 * 24,
            Self::Fps25 => 24 * 3_600 * 25,
            Self::Fps2997Df => DROP_FRAME_2997_PER_DAY,
            Self::Fps30 => 24 * 3_600 * 30,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976",
            Self::Fps24 => "24",
            Self::Fps25 => "25",
            Self::Fps2997Df => "29.97DF",
            Self::Fps30 => "30",
        }
    }

    pub fn exact_fps(self) -> f64 {
        (self.numerator() as f64) / (self.denominator() as f64)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub frame_rate: FrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        frame_rate: FrameRate,
    ) -> Result<Self, SyncLockError> {
        if hours >= 24 {
            return Err(SyncLockError::InvalidTimecodeComponent {
                field: "hours",
                value: u32::from(hours),
                max_exclusive: 24,
            });
        }
        if minutes >= 60 {
            return Err(SyncLockError::InvalidTimecodeComponent {
                field: "minutes",
                value: u32::from(minutes),
                max_exclusive: 60,
            });
        }
        if seconds >= 60 {
            return Err(SyncLockError::InvalidTimecodeComponent {
                field: "seconds",
                value: u32::from(seconds),
                max_exclusive: 60,
            });
        }
        let max_frames = frame_rate.nominal_fps();
        if u32::from(frames) >= max_frames {
            return Err(SyncLockError::InvalidTimecodeComponent {
                field: "frames",
                value: u32::from(frames),
                max_exclusive: max_frames,
            });
        }
        if frame_rate.is_drop_frame() && seconds == 0 && minutes % 10 != 0 && frames < 2 {
            return Err(SyncLockError::DroppedFrameNumber {
                minute: u32::from(minutes),
                frame: u32::from(frames),
            });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            frame_rate,
        })
    }

    pub fn to_frame_index(&self) -> Result<u64, SyncLockError> {
        let validated = Self::new(
            self.hours,
            self.minutes,
            self.seconds,
            self.frames,
            self.frame_rate,
        )?;
        let h = u64::from(validated.hours);
        let m = u64::from(validated.minutes);
        let s = u64::from(validated.seconds);
        let f = u64::from(validated.frames);
        let nom = u64::from(validated.frame_rate.nominal_fps());
        let raw = h * 3_600 * nom + m * 60 * nom + s * nom + f;
        if validated.frame_rate.is_drop_frame() {
            let total_minutes = h * 60 + m;
            let dropped = DROP_FRAME_2997_PER_MINUTE * (total_minutes - total_minutes / 10);
            raw.checked_sub(dropped)
                .ok_or(SyncLockError::ArithmeticOverflow {
                    context: "丢帧序号扣减",
                })
        } else {
            Ok(raw)
        }
    }

    pub fn from_frame_index(
        frame_index: u64,
        frame_rate: FrameRate,
    ) -> Result<Self, SyncLockError> {
        let max_exclusive = frame_rate.frames_per_day();
        if frame_index >= max_exclusive {
            return Err(SyncLockError::InvalidFrameIndex {
                frame_index,
                max_exclusive,
            });
        }
        if frame_rate.is_drop_frame() {
            let d = frame_index / DROP_FRAME_2997_PER_10_MIN;
            let r = frame_index % DROP_FRAME_2997_PER_10_MIN;
            let adjusted = if r < DROP_FRAME_2997_PER_MINUTE {
                frame_index + 18 * d
            } else {
                frame_index + 18 * d + 2 * ((r - DROP_FRAME_2997_PER_MINUTE) / 1_798)
            };
            let frames = (adjusted % 30) as u8;
            let seconds = ((adjusted / 30) % 60) as u8;
            let minutes = ((adjusted / 1_800) % 60) as u8;
            let hours = (adjusted / 108_000) as u8;
            Self::new(hours, minutes, seconds, frames, frame_rate)
        } else {
            let nom = u64::from(frame_rate.nominal_fps());
            let frames = (frame_index % nom) as u8;
            let total_seconds = frame_index / nom;
            let seconds = (total_seconds % 60) as u8;
            let minutes = ((total_seconds / 60) % 60) as u8;
            let hours = (total_seconds / 3_600) as u8;
            Self::new(hours, minutes, seconds, frames, frame_rate)
        }
    }

    pub fn to_sample_position(&self, sample_rate_hz: u32) -> Result<u64, SyncLockError> {
        if sample_rate_hz == 0 {
            return Err(SyncLockError::InvalidSampleRate { sample_rate_hz });
        }
        let frame_index = u128::from(self.to_frame_index()?);
        let sr = u128::from(sample_rate_hz);
        let den = u128::from(self.frame_rate.denominator());
        let num = u128::from(self.frame_rate.numerator());
        let numer = frame_index
            .checked_mul(sr)
            .and_then(|v| v.checked_mul(den))
            .ok_or(SyncLockError::ArithmeticOverflow {
                context: "时间码转采样位置分子计算",
            })?;
        let rounded = numer
            .checked_add(num / 2)
            .ok_or(SyncLockError::ArithmeticOverflow {
                context: "时间码转采样位置舍入",
            })?
            / num;
        u64::try_from(rounded).map_err(|_| SyncLockError::ArithmeticOverflow {
            context: "采样位置超出 u64 范围",
        })
    }

    pub fn from_sample_position(
        sample_position: u64,
        sample_rate_hz: u32,
        frame_rate: FrameRate,
    ) -> Result<Self, SyncLockError> {
        if sample_rate_hz == 0 {
            return Err(SyncLockError::InvalidSampleRate { sample_rate_hz });
        }
        let pos = u128::from(sample_position);
        let num = u128::from(frame_rate.numerator());
        let sr = u128::from(sample_rate_hz);
        let den = u128::from(frame_rate.denominator());
        let denom = sr
            .checked_mul(den)
            .ok_or(SyncLockError::ArithmeticOverflow {
                context: "采样位置转时间码分母计算",
            })?;
        let numer = pos
            .checked_mul(num)
            .ok_or(SyncLockError::ArithmeticOverflow {
                context: "采样位置转时间码分子计算",
            })?;
        let frame_idx = numer
            .checked_add(denom / 2)
            .ok_or(SyncLockError::ArithmeticOverflow {
                context: "采样位置转时间码舍入",
            })?
            / denom;
        let idx_u64 = u64::try_from(frame_idx).map_err(|_| SyncLockError::ArithmeticOverflow {
            context: "帧序号超出 u64 范围",
        })?;
        Self::from_frame_index(idx_u64, frame_rate)
    }

    pub fn convert_frame_rate(&self, target: FrameRate) -> Result<Self, SyncLockError> {
        if self.frame_rate == target {
            return Self::new(self.hours, self.minutes, self.seconds, self.frames, target);
        }
        let src_index = u128::from(self.to_frame_index()?);
        let src_den = u128::from(self.frame_rate.denominator());
        let src_num = u128::from(self.frame_rate.numerator());
        let dst_num = u128::from(target.numerator());
        let dst_den = u128::from(target.denominator());
        let numer = src_index
            .checked_mul(src_den)
            .and_then(|v| v.checked_mul(dst_num))
            .ok_or(SyncLockError::ArithmeticOverflow {
                context: "跨帧率转换分子计算",
            })?;
        let denom = src_num
            .checked_mul(dst_den)
            .ok_or(SyncLockError::ArithmeticOverflow {
                context: "跨帧率转换分母计算",
            })?;
        let target_index =
            numer
                .checked_add(denom / 2)
                .ok_or(SyncLockError::ArithmeticOverflow {
                    context: "跨帧率转换舍入",
                })?
                / denom;
        let idx_u64 =
            u64::try_from(target_index).map_err(|_| SyncLockError::ArithmeticOverflow {
                context: "目标帧序号超出 u64 范围",
            })?;
        let capped = idx_u64.min(target.frames_per_day() - 1);
        Self::from_frame_index(capped, target)
    }

    pub fn format_display(&self) -> String {
        let sep = if self.frame_rate.is_drop_frame() {
            ';'
        } else {
            ':'
        };
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }

    pub fn parse(input: &str, frame_rate: FrameRate) -> Result<Self, SyncLockError> {
        let trimmed = input.trim();
        let bytes = trimmed.as_bytes();
        if bytes.len() != 11 || bytes[2] != b':' || bytes[5] != b':' {
            return Err(SyncLockError::InvalidTimecodeFormat {
                input: trimmed.to_string(),
            });
        }
        let frame_sep = bytes[8];
        if frame_rate.is_drop_frame() {
            if frame_sep != b';' && frame_sep != b':' {
                return Err(SyncLockError::InvalidTimecodeFormat {
                    input: trimmed.to_string(),
                });
            }
        } else if frame_sep != b':' {
            return Err(SyncLockError::InvalidTimecodeFormat {
                input: trimmed.to_string(),
            });
        }
        let parse_pair = |hi: u8, lo: u8| -> Result<u8, SyncLockError> {
            if !hi.is_ascii_digit() || !lo.is_ascii_digit() {
                return Err(SyncLockError::InvalidTimecodeFormat {
                    input: trimmed.to_string(),
                });
            }
            Ok((hi - b'0') * 10 + (lo - b'0'))
        };
        let hours = parse_pair(bytes[0], bytes[1])?;
        let minutes = parse_pair(bytes[3], bytes[4])?;
        let seconds = parse_pair(bytes[6], bytes[7])?;
        let frames = parse_pair(bytes[9], bytes[10])?;
        Self::new(hours, minutes, seconds, frames, frame_rate)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LtcFrame {
    bytes: [u8; 10],
}

fn write_bits(buf: &mut [u8; 10], start_bit: usize, count: usize, value: u16) {
    for offset in 0..count {
        let bit_index = start_bit + offset;
        let byte_index = bit_index / 8;
        let bit_in_byte = bit_index % 8;
        if ((value >> offset) & 1) != 0 {
            buf[byte_index] |= 1 << bit_in_byte;
        }
    }
}

fn read_bits(buf: &[u8; 10], start_bit: usize, count: usize) -> u16 {
    let mut out = 0u16;
    for offset in 0..count {
        let bit_index = start_bit + offset;
        let byte_index = bit_index / 8;
        let bit_in_byte = bit_index % 8;
        if ((buf[byte_index] >> bit_in_byte) & 1) != 0 {
            out |= 1 << offset;
        }
    }
    out
}

impl LtcFrame {
    pub fn encode(
        tc: SmpteTimecode,
        user_bits: [u8; 4],
        color_frame: bool,
    ) -> Result<Self, SyncLockError> {
        let valid = SmpteTimecode::new(tc.hours, tc.minutes, tc.seconds, tc.frames, tc.frame_rate)?;
        let mut bytes = [0u8; 10];
        write_bits(&mut bytes, 0, 4, u16::from(valid.frames % 10));
        write_bits(&mut bytes, 4, 4, u16::from(user_bits[0] & 0x0F));
        write_bits(&mut bytes, 8, 2, u16::from(valid.frames / 10));
        write_bits(
            &mut bytes,
            10,
            1,
            u16::from(u8::from(valid.frame_rate.is_drop_frame())),
        );
        write_bits(&mut bytes, 11, 1, u16::from(u8::from(color_frame)));
        write_bits(&mut bytes, 12, 4, u16::from((user_bits[0] >> 4) & 0x0F));
        write_bits(&mut bytes, 16, 4, u16::from(valid.seconds % 10));
        write_bits(&mut bytes, 20, 4, u16::from(user_bits[1] & 0x0F));
        write_bits(&mut bytes, 24, 3, u16::from(valid.seconds / 10));
        write_bits(&mut bytes, 28, 4, u16::from((user_bits[1] >> 4) & 0x0F));
        write_bits(&mut bytes, 32, 4, u16::from(valid.minutes % 10));
        write_bits(&mut bytes, 36, 4, u16::from(user_bits[2] & 0x0F));
        write_bits(&mut bytes, 40, 3, u16::from(valid.minutes / 10));
        write_bits(&mut bytes, 44, 4, u16::from((user_bits[2] >> 4) & 0x0F));
        write_bits(&mut bytes, 48, 4, u16::from(valid.hours % 10));
        write_bits(&mut bytes, 52, 4, u16::from(user_bits[3] & 0x0F));
        write_bits(&mut bytes, 56, 2, u16::from(valid.hours / 10));
        write_bits(&mut bytes, 60, 4, u16::from((user_bits[3] >> 4) & 0x0F));
        write_bits(&mut bytes, 64, 16, LTC_SYNC_WORD);
        Ok(Self { bytes })
    }

    pub fn from_raw_bytes(bytes: [u8; 10]) -> Result<Self, SyncLockError> {
        let sync = read_bits(&bytes, 64, 16);
        if sync != LTC_SYNC_WORD {
            return Err(SyncLockError::InvalidLtcSyncWord { found: sync });
        }
        Ok(Self { bytes })
    }

    pub fn decode(
        &self,
        frame_rate: FrameRate,
    ) -> Result<(SmpteTimecode, [u8; 4], bool), SyncLockError> {
        let sync = self.sync_word();
        if sync != LTC_SYNC_WORD {
            return Err(SyncLockError::InvalidLtcSyncWord { found: sync });
        }
        let check_bcd = |field: &'static str, value: u16| -> Result<u8, SyncLockError> {
            if value > 9 {
                return Err(SyncLockError::InvalidLtcBcdDigit {
                    field,
                    value: value as u8,
                });
            }
            Ok(value as u8)
        };
        let f_u = check_bcd("frame_units", read_bits(&self.bytes, 0, 4))?;
        let f_t = read_bits(&self.bytes, 8, 2) as u8;
        let s_u = check_bcd("second_units", read_bits(&self.bytes, 16, 4))?;
        let s_t = read_bits(&self.bytes, 24, 3) as u8;
        let m_u = check_bcd("minute_units", read_bits(&self.bytes, 32, 4))?;
        let m_t = read_bits(&self.bytes, 40, 3) as u8;
        let h_u = check_bcd("hour_units", read_bits(&self.bytes, 48, 4))?;
        let h_t = read_bits(&self.bytes, 56, 2) as u8;
        let frames = f_t * 10 + f_u;
        let seconds = s_t * 10 + s_u;
        let minutes = m_t * 10 + m_u;
        let hours = h_t * 10 + h_u;
        let drop_flag = read_bits(&self.bytes, 10, 1) != 0;
        let color_frame = read_bits(&self.bytes, 11, 1) != 0;
        let effective_rate = if drop_flag {
            FrameRate::Fps2997Df
        } else {
            frame_rate
        };
        let tc = SmpteTimecode::new(hours, minutes, seconds, frames, effective_rate)?;
        let user_bits = [
            (read_bits(&self.bytes, 4, 4) as u8) | ((read_bits(&self.bytes, 12, 4) as u8) << 4),
            (read_bits(&self.bytes, 20, 4) as u8) | ((read_bits(&self.bytes, 28, 4) as u8) << 4),
            (read_bits(&self.bytes, 36, 4) as u8) | ((read_bits(&self.bytes, 44, 4) as u8) << 4),
            (read_bits(&self.bytes, 52, 4) as u8) | ((read_bits(&self.bytes, 60, 4) as u8) << 4),
        ];
        Ok((tc, user_bits, color_frame))
    }

    pub fn sync_word(&self) -> u16 {
        read_bits(&self.bytes, 64, 16)
    }

    pub const fn raw_bytes(&self) -> [u8; 10] {
        self.bytes
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MtcQuarterFrame {
    pub piece_index: u8,
    pub nibble: u8,
}

impl MtcQuarterFrame {
    pub fn to_midi_bytes(self) -> Result<[u8; 2], SyncLockError> {
        if self.piece_index > 7 {
            return Err(SyncLockError::InvalidMtcPieceIndex {
                index: self.piece_index,
            });
        }
        Ok([0xF1, (self.piece_index << 4) | (self.nibble & 0x0F)])
    }

    pub fn from_midi_bytes(bytes: [u8; 2]) -> Result<Self, SyncLockError> {
        if bytes[0] != 0xF1 {
            return Err(SyncLockError::InvalidMtcSysex {
                detail: format!("四分之一帧状态字节期望 0xF1，实际为 0x{:02X}", bytes[0]),
            });
        }
        let piece_index = (bytes[1] >> 4) & 0x07;
        let nibble = bytes[1] & 0x0F;
        Ok(Self {
            piece_index,
            nibble,
        })
    }
}

pub fn encode_mtc_quarter_frames(tc: SmpteTimecode) -> Result<[MtcQuarterFrame; 8], SyncLockError> {
    let valid = SmpteTimecode::new(tc.hours, tc.minutes, tc.seconds, tc.frames, tc.frame_rate)?;
    let rate_code = valid.frame_rate.mtc_rate_code();
    Ok([
        MtcQuarterFrame {
            piece_index: 0,
            nibble: valid.frames & 0x0F,
        },
        MtcQuarterFrame {
            piece_index: 1,
            nibble: (valid.frames >> 4) & 0x01,
        },
        MtcQuarterFrame {
            piece_index: 2,
            nibble: valid.seconds & 0x0F,
        },
        MtcQuarterFrame {
            piece_index: 3,
            nibble: (valid.seconds >> 4) & 0x03,
        },
        MtcQuarterFrame {
            piece_index: 4,
            nibble: valid.minutes & 0x0F,
        },
        MtcQuarterFrame {
            piece_index: 5,
            nibble: (valid.minutes >> 4) & 0x03,
        },
        MtcQuarterFrame {
            piece_index: 6,
            nibble: valid.hours & 0x0F,
        },
        MtcQuarterFrame {
            piece_index: 7,
            nibble: ((valid.hours >> 4) & 0x01) | (rate_code << 1),
        },
    ])
}

pub fn decode_mtc_quarter_frames(
    frames: &[MtcQuarterFrame],
    prefer_23976: bool,
) -> Result<SmpteTimecode, SyncLockError> {
    if frames.len() != 8 {
        return Err(SyncLockError::InvalidMtcQuarterFrameCount {
            count: frames.len(),
        });
    }
    let mut nibbles = [0u8; 8];
    let mut seen = [false; 8];
    for qf in frames {
        if qf.piece_index > 7 {
            return Err(SyncLockError::InvalidMtcPieceIndex {
                index: qf.piece_index,
            });
        }
        let idx = usize::from(qf.piece_index);
        if seen[idx] {
            return Err(SyncLockError::InvalidMtcPieceIndex {
                index: qf.piece_index,
            });
        }
        seen[idx] = true;
        nibbles[idx] = qf.nibble & 0x0F;
    }
    let fr = nibbles[0] | ((nibbles[1] & 0x01) << 4);
    let sc = nibbles[2] | ((nibbles[3] & 0x03) << 4);
    let mn = nibbles[4] | ((nibbles[5] & 0x03) << 4);
    let hr = nibbles[6] | ((nibbles[7] & 0x01) << 4);
    let rate_code = (nibbles[7] >> 1) & 0x03;
    let frame_rate = FrameRate::from_mtc_rate_code(rate_code, prefer_23976)?;
    SmpteTimecode::new(hr, mn, sc, fr, frame_rate)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MtcFullFrameSysex {
    bytes: [u8; 10],
}

impl MtcFullFrameSysex {
    pub fn encode(tc: SmpteTimecode, device_id: u8) -> Result<Self, SyncLockError> {
        let valid = SmpteTimecode::new(tc.hours, tc.minutes, tc.seconds, tc.frames, tc.frame_rate)?;
        let hr_byte = (valid.frame_rate.mtc_rate_code() << 5) | (valid.hours & 0x1F);
        let bytes = [
            0xF0,
            0x7F,
            device_id & 0x7F,
            0x01,
            0x01,
            hr_byte,
            valid.minutes,
            valid.seconds,
            valid.frames,
            0xF7,
        ];
        Ok(Self { bytes })
    }

    pub fn from_bytes(bytes: [u8; 10]) -> Result<Self, SyncLockError> {
        if bytes[0] != 0xF0
            || bytes[1] != 0x7F
            || bytes[3] != 0x01
            || bytes[4] != 0x01
            || bytes[9] != 0xF7
        {
            return Err(SyncLockError::InvalidMtcSysex {
                detail: "消息头或结束字节不符合 MTC 全帧规范".to_string(),
            });
        }
        Ok(Self { bytes })
    }

    pub fn decode(&self, prefer_23976: bool) -> Result<(u8, SmpteTimecode), SyncLockError> {
        let device_id = self.bytes[2] & 0x7F;
        let hr_byte = self.bytes[5];
        let rate_code = (hr_byte >> 5) & 0x03;
        let hours = hr_byte & 0x1F;
        let minutes = self.bytes[6];
        let seconds = self.bytes[7];
        let frames = self.bytes[8];
        let frame_rate = FrameRate::from_mtc_rate_code(rate_code, prefer_23976)?;
        let tc = SmpteTimecode::new(hours, minutes, seconds, frames, frame_rate)?;
        Ok((device_id, tc))
    }

    pub const fn raw_bytes(&self) -> [u8; 10] {
        self.bytes
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LockState {
    Unlocked,
    Acquiring,
    Locked,
    Holdover,
}

impl LockState {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Unlocked => "unlocked",
            Self::Acquiring => "acquiring",
            Self::Locked => "locked",
            Self::Holdover => "holdover",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LockConfig {
    pub acquire_error_threshold_us: f64,
    pub acquire_stable_count: u32,
    pub lock_loss_threshold_us: f64,
    pub holdover_timeout_frames: u32,
    pub max_holdover_drift_ppm: f64,
}

impl Default for LockConfig {
    fn default() -> Self {
        Self {
            acquire_error_threshold_us: 250.0,
            acquire_stable_count: 4,
            lock_loss_threshold_us: 1_500.0,
            holdover_timeout_frames: 24,
            max_holdover_drift_ppm: 500.0,
        }
    }
}

impl LockConfig {
    pub fn validate(&self) -> Result<(), SyncLockError> {
        if !self.acquire_error_threshold_us.is_finite() || self.acquire_error_threshold_us <= 0.0 {
            return Err(SyncLockError::InvalidLockConfig {
                detail: "捕获误差阈值必须为正数".to_string(),
            });
        }
        if self.acquire_stable_count == 0 {
            return Err(SyncLockError::InvalidLockConfig {
                detail: "捕获稳定计数必须大于零".to_string(),
            });
        }
        if !self.lock_loss_threshold_us.is_finite()
            || self.lock_loss_threshold_us < self.acquire_error_threshold_us
        {
            return Err(SyncLockError::InvalidLockConfig {
                detail: "失锁阈值必须大于或等于捕获误差阈值".to_string(),
            });
        }
        if self.holdover_timeout_frames == 0 {
            return Err(SyncLockError::InvalidLockConfig {
                detail: "保持超时帧数必须大于零".to_string(),
            });
        }
        if !self.max_holdover_drift_ppm.is_finite() || self.max_holdover_drift_ppm <= 0.0 {
            return Err(SyncLockError::InvalidLockConfig {
                detail: "保持最大漂移必须为正数".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LockObservation {
    pub signal_present: bool,
    pub phase_error_us: f64,
    pub estimated_drift_ppm: f64,
    pub delta_frames: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LockTransition {
    pub from: LockState,
    pub to: LockState,
    pub reason: &'static str,
    pub step_index: u64,
}

#[derive(Clone, Debug)]
pub struct LockPhaseStateMachine {
    config: LockConfig,
    state: LockState,
    step_index: u64,
    consecutive_stable_frames: u32,
    holdover_elapsed_frames: u32,
    lock_entries: u64,
    holdover_entries: u64,
    loss_count: u64,
    last_phase_error_us: f64,
    last_trusted_drift_ppm: f64,
}

impl LockPhaseStateMachine {
    pub fn new(config: LockConfig) -> Result<Self, SyncLockError> {
        config.validate()?;
        Ok(Self {
            config,
            state: LockState::Unlocked,
            step_index: 0,
            consecutive_stable_frames: 0,
            holdover_elapsed_frames: 0,
            lock_entries: 0,
            holdover_entries: 0,
            loss_count: 0,
            last_phase_error_us: 0.0,
            last_trusted_drift_ppm: 0.0,
        })
    }

    pub const fn state(&self) -> LockState {
        self.state
    }

    pub const fn step_index(&self) -> u64 {
        self.step_index
    }

    pub const fn lock_entries(&self) -> u64 {
        self.lock_entries
    }

    pub const fn holdover_entries(&self) -> u64 {
        self.holdover_entries
    }

    pub const fn loss_count(&self) -> u64 {
        self.loss_count
    }

    pub const fn consecutive_stable_frames(&self) -> u32 {
        self.consecutive_stable_frames
    }

    pub const fn holdover_elapsed_frames(&self) -> u32 {
        self.holdover_elapsed_frames
    }

    pub const fn last_phase_error_us(&self) -> f64 {
        self.last_phase_error_us
    }

    pub const fn last_trusted_drift_ppm(&self) -> f64 {
        self.last_trusted_drift_ppm
    }

    pub fn update(
        &mut self,
        obs: LockObservation,
    ) -> Result<Option<LockTransition>, SyncLockError> {
        if !obs.phase_error_us.is_finite() {
            return Err(SyncLockError::NonFiniteMetric {
                field: "phase_error_us",
            });
        }
        if !obs.estimated_drift_ppm.is_finite() {
            return Err(SyncLockError::NonFiniteMetric {
                field: "estimated_drift_ppm",
            });
        }
        self.step_index = self.step_index.saturating_add(1);
        let delta = obs.delta_frames.max(1);
        let prev = self.state;
        let abs_err = obs.phase_error_us.abs();
        let abs_drift = obs.estimated_drift_ppm.abs();
        let mut reason: Option<&'static str> = None;

        match self.state {
            LockState::Unlocked => {
                if obs.signal_present {
                    self.state = LockState::Acquiring;
                    self.holdover_elapsed_frames = 0;
                    self.last_phase_error_us = obs.phase_error_us;
                    self.consecutive_stable_frames =
                        if abs_err <= self.config.acquire_error_threshold_us {
                            delta
                        } else {
                            0
                        };
                    reason = Some("检测到有效参考信号，进入捕获阶段");
                }
            }
            LockState::Acquiring => {
                if !obs.signal_present {
                    self.state = LockState::Unlocked;
                    self.consecutive_stable_frames = 0;
                    self.loss_count = self.loss_count.saturating_add(1);
                    reason = Some("捕获阶段参考信号丢失，退回未锁定");
                } else {
                    self.last_phase_error_us = obs.phase_error_us;
                    if abs_err <= self.config.acquire_error_threshold_us {
                        self.consecutive_stable_frames =
                            self.consecutive_stable_frames.saturating_add(delta);
                        self.last_trusted_drift_ppm = obs.estimated_drift_ppm;
                        if self.consecutive_stable_frames >= self.config.acquire_stable_count {
                            self.state = LockState::Locked;
                            self.lock_entries = self.lock_entries.saturating_add(1);
                            reason = Some("相位误差连续达标，进入锁定状态");
                        }
                    } else {
                        self.consecutive_stable_frames = 0;
                    }
                }
            }
            LockState::Locked => {
                if !obs.signal_present || abs_drift > self.config.max_holdover_drift_ppm {
                    self.state = LockState::Holdover;
                    self.holdover_elapsed_frames = 0;
                    self.consecutive_stable_frames = 0;
                    self.holdover_entries = self.holdover_entries.saturating_add(1);
                    reason = Some("参考信号中断或漂移超限，进入保持模式");
                } else if abs_err > self.config.lock_loss_threshold_us {
                    self.state = LockState::Acquiring;
                    self.consecutive_stable_frames = 0;
                    self.loss_count = self.loss_count.saturating_add(1);
                    self.last_phase_error_us = obs.phase_error_us;
                    reason = Some("相位误差超过失锁阈值，重新进入捕获");
                } else {
                    self.last_phase_error_us = obs.phase_error_us;
                    self.last_trusted_drift_ppm = obs.estimated_drift_ppm;
                    self.consecutive_stable_frames =
                        self.consecutive_stable_frames.saturating_add(delta);
                }
            }
            LockState::Holdover => {
                if obs.signal_present && abs_err <= self.config.acquire_error_threshold_us {
                    self.state = LockState::Locked;
                    self.holdover_elapsed_frames = 0;
                    self.consecutive_stable_frames = delta;
                    self.last_phase_error_us = obs.phase_error_us;
                    self.last_trusted_drift_ppm = obs.estimated_drift_ppm;
                    self.lock_entries = self.lock_entries.saturating_add(1);
                    reason = Some("参考信号恢复并满足锁定阈值，返回锁定");
                } else {
                    self.holdover_elapsed_frames =
                        self.holdover_elapsed_frames.saturating_add(delta);
                    if self.holdover_elapsed_frames >= self.config.holdover_timeout_frames {
                        self.state = LockState::Unlocked;
                        self.consecutive_stable_frames = 0;
                        self.loss_count = self.loss_count.saturating_add(1);
                        reason = Some("保持模式超时，退回未锁定状态");
                    }
                }
            }
        }

        if let Some(reason_text) = reason {
            Ok(Some(LockTransition {
                from: prev,
                to: self.state,
                reason: reason_text,
                step_index: self.step_index,
            }))
        } else {
            Ok(None)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockSample {
    pub remote_time_us: u64,
    pub local_time_us: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriftEstimate {
    pub drift_ppm: f64,
    pub residual_rms_us: f64,
    pub sample_count: usize,
}

#[derive(Clone, Debug)]
pub struct ClockDriftEstimator {
    window_capacity: usize,
    max_drift_ppm: f64,
    samples: Vec<ClockSample>,
}

impl ClockDriftEstimator {
    pub fn new(window_capacity: usize, max_drift_ppm: f64) -> Result<Self, SyncLockError> {
        if window_capacity < 2 {
            return Err(SyncLockError::InvalidLockConfig {
                detail: "漂移估算窗口容量必须至少为 2".to_string(),
            });
        }
        if !max_drift_ppm.is_finite() || max_drift_ppm <= 0.0 {
            return Err(SyncLockError::InvalidLockConfig {
                detail: "最大漂移限幅必须为正数".to_string(),
            });
        }
        Ok(Self {
            window_capacity,
            max_drift_ppm,
            samples: Vec::with_capacity(window_capacity),
        })
    }

    pub fn push(&mut self, sample: ClockSample) -> Result<(), SyncLockError> {
        if let Some(last) = self.samples.last()
            && sample.remote_time_us <= last.remote_time_us
        {
            return Err(SyncLockError::InvalidClockSample {
                detail: "远端时间戳必须严格单调递增".to_string(),
            });
        }
        if self.samples.len() == self.window_capacity {
            self.samples.remove(0);
        }
        self.samples.push(sample);
        Ok(())
    }

    pub fn estimate(&self) -> Result<DriftEstimate, SyncLockError> {
        if self.samples.len() < 2 {
            return Ok(DriftEstimate {
                drift_ppm: 0.0,
                residual_rms_us: 0.0,
                sample_count: self.samples.len(),
            });
        }
        let origin_r = self.samples[0].remote_time_us as f64;
        let origin_l = self.samples[0].local_time_us as f64;
        let n = self.samples.len() as f64;
        let mut sum_x = 0.0;
        let mut sum_y = 0.0;
        for s in &self.samples {
            let x = (s.remote_time_us as f64) - origin_r;
            let y = ((s.local_time_us as f64) - origin_l) - x;
            sum_x += x;
            sum_y += y;
        }
        let mean_x = sum_x / n;
        let mean_y = sum_y / n;
        let mut sxx = 0.0;
        let mut sxy = 0.0;
        for s in &self.samples {
            let x = (s.remote_time_us as f64) - origin_r;
            let y = ((s.local_time_us as f64) - origin_l) - x;
            let dx = x - mean_x;
            sxx += dx * dx;
            sxy += dx * (y - mean_y);
        }
        if sxx <= 0.0 {
            return Err(SyncLockError::InvalidClockSample {
                detail: "远端时间跨度为零，无法计算漂移斜率".to_string(),
            });
        }
        let slope = sxy / sxx;
        let raw_ppm = slope * 1_000_000.0;
        if !raw_ppm.is_finite() {
            return Err(SyncLockError::NonFiniteMetric { field: "drift_ppm" });
        }
        let intercept = mean_y - slope * mean_x;
        let mut sum_sq_err = 0.0;
        for s in &self.samples {
            let x = (s.remote_time_us as f64) - origin_r;
            let y = ((s.local_time_us as f64) - origin_l) - x;
            let pred = slope * x + intercept;
            let err = y - pred;
            sum_sq_err += err * err;
        }
        let residual_rms_us = (sum_sq_err / n).sqrt();
        let drift_ppm = raw_ppm.clamp(-self.max_drift_ppm, self.max_drift_ppm);
        Ok(DriftEstimate {
            drift_ppm,
            residual_rms_us,
            sample_count: self.samples.len(),
        })
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatchUpMode {
    DeadbandHold,
    SmoothSlew,
    HardSnap,
    HoldoverExtrapolate,
}

impl CatchUpMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::DeadbandHold => "deadband_hold",
            Self::SmoothSlew => "smooth_slew",
            Self::HardSnap => "hard_snap",
            Self::HoldoverExtrapolate => "holdover_extrapolate",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CatchUpPolicy {
    pub deadband_us: f64,
    pub hard_snap_threshold_us: f64,
    pub proportional_gain: f64,
    pub max_slew_ppm: f64,
    pub max_slew_step_ppm: f64,
}

impl Default for CatchUpPolicy {
    fn default() -> Self {
        Self {
            deadband_us: 25.0,
            hard_snap_threshold_us: 20_000.0,
            proportional_gain: 0.4,
            max_slew_ppm: 200.0,
            max_slew_step_ppm: 25.0,
        }
    }
}

impl CatchUpPolicy {
    pub fn validate(&self) -> Result<(), SyncLockError> {
        if !self.deadband_us.is_finite() || self.deadband_us < 0.0 {
            return Err(SyncLockError::InvalidLockConfig {
                detail: "死区阈值必须为非负数".to_string(),
            });
        }
        if !self.hard_snap_threshold_us.is_finite()
            || self.hard_snap_threshold_us <= self.deadband_us
        {
            return Err(SyncLockError::InvalidLockConfig {
                detail: "硬跳转阈值必须大于死区阈值".to_string(),
            });
        }
        if !self.proportional_gain.is_finite() || self.proportional_gain <= 0.0 {
            return Err(SyncLockError::InvalidLockConfig {
                detail: "比例追赶增益必须为正数".to_string(),
            });
        }
        if !self.max_slew_ppm.is_finite() || self.max_slew_ppm <= 0.0 {
            return Err(SyncLockError::InvalidLockConfig {
                detail: "最大追赶限速必须为正数".to_string(),
            });
        }
        if !self.max_slew_step_ppm.is_finite() || self.max_slew_step_ppm <= 0.0 {
            return Err(SyncLockError::InvalidLockConfig {
                detail: "单步斜率变化上限必须为正数".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CatchUpDecision {
    pub mode: CatchUpMode,
    pub target_correction_ppm: f64,
    pub applied_correction_ppm: f64,
    pub playback_ratio: f64,
    pub snap_delta_us: f64,
}

#[derive(Clone, Debug)]
pub struct CatchUpController {
    policy: CatchUpPolicy,
    current_slew_ppm: f64,
}

impl CatchUpController {
    pub fn new(policy: CatchUpPolicy) -> Result<Self, SyncLockError> {
        policy.validate()?;
        Ok(Self {
            policy,
            current_slew_ppm: 0.0,
        })
    }

    pub const fn current_slew_ppm(&self) -> f64 {
        self.current_slew_ppm
    }

    pub fn compute(
        &mut self,
        lock_state: LockState,
        phase_error_us: f64,
        estimated_drift_ppm: f64,
    ) -> Result<CatchUpDecision, SyncLockError> {
        if !phase_error_us.is_finite() {
            return Err(SyncLockError::NonFiniteMetric {
                field: "phase_error_us",
            });
        }
        if !estimated_drift_ppm.is_finite() {
            return Err(SyncLockError::NonFiniteMetric {
                field: "estimated_drift_ppm",
            });
        }
        if lock_state == LockState::Holdover {
            let target =
                estimated_drift_ppm.clamp(-self.policy.max_slew_ppm, self.policy.max_slew_ppm);
            let applied = self.apply_rate_limit(target);
            return Ok(CatchUpDecision {
                mode: CatchUpMode::HoldoverExtrapolate,
                target_correction_ppm: target,
                applied_correction_ppm: applied,
                playback_ratio: 1.0 + applied * 1e-6,
                snap_delta_us: 0.0,
            });
        }
        if phase_error_us.abs() >= self.policy.hard_snap_threshold_us {
            self.current_slew_ppm = 0.0;
            return Ok(CatchUpDecision {
                mode: CatchUpMode::HardSnap,
                target_correction_ppm: 0.0,
                applied_correction_ppm: 0.0,
                playback_ratio: 1.0,
                snap_delta_us: phase_error_us,
            });
        }
        if phase_error_us.abs() <= self.policy.deadband_us {
            let applied = self.apply_rate_limit(0.0);
            return Ok(CatchUpDecision {
                mode: CatchUpMode::DeadbandHold,
                target_correction_ppm: 0.0,
                applied_correction_ppm: applied,
                playback_ratio: 1.0 + applied * 1e-6,
                snap_delta_us: 0.0,
            });
        }
        let target_raw = estimated_drift_ppm + phase_error_us * self.policy.proportional_gain;
        let target = target_raw.clamp(-self.policy.max_slew_ppm, self.policy.max_slew_ppm);
        let applied = self.apply_rate_limit(target);
        Ok(CatchUpDecision {
            mode: CatchUpMode::SmoothSlew,
            target_correction_ppm: target,
            applied_correction_ppm: applied,
            playback_ratio: 1.0 + applied * 1e-6,
            snap_delta_us: 0.0,
        })
    }

    fn apply_rate_limit(&mut self, target_ppm: f64) -> f64 {
        let delta = target_ppm - self.current_slew_ppm;
        let clamped_delta = delta.clamp(
            -self.policy.max_slew_step_ppm,
            self.policy.max_slew_step_ppm,
        );
        let next = (self.current_slew_ppm + clamped_delta)
            .clamp(-self.policy.max_slew_ppm, self.policy.max_slew_ppm);
        self.current_slew_ppm = next;
        next
    }
}

pub fn fnv1a_64_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    fnv1a_64_update(FNV1A_64_OFFSET_BASIS, bytes)
}

pub fn format_digest_hex(digest: u64) -> String {
    format!("{digest:016x}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncAuditSnapshot {
    pub entries: BTreeMap<String, String>,
    pub digest: u64,
    pub digest_hex: String,
}

impl SyncAuditSnapshot {
    pub fn from_entries(entries: BTreeMap<String, String>) -> Self {
        let digest = compute_btreemap_digest(&entries);
        let digest_hex = format_digest_hex(digest);
        Self {
            entries,
            digest,
            digest_hex,
        }
    }

    pub fn verify(&self) -> bool {
        let expected = compute_btreemap_digest(&self.entries);
        expected == self.digest && format_digest_hex(expected) == self.digest_hex
    }
}

pub fn compute_btreemap_digest(entries: &BTreeMap<String, String>) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for (k, v) in entries {
        hash = fnv1a_64_update(hash, k.as_bytes());
        hash = fnv1a_64_update(hash, b"=");
        hash = fnv1a_64_update(hash, v.as_bytes());
        hash = fnv1a_64_update(hash, b"\n");
    }
    hash
}

pub fn build_sync_audit_snapshot(
    timecode: SmpteTimecode,
    sample_rate_hz: u32,
    lock_sm: &LockPhaseStateMachine,
    drift_ppm: f64,
    decision: CatchUpDecision,
) -> Result<SyncAuditSnapshot, SyncLockError> {
    if !drift_ppm.is_finite() {
        return Err(SyncLockError::NonFiniteMetric { field: "drift_ppm" });
    }
    let frame_index = timecode.to_frame_index()?;
    let sample_position = timecode.to_sample_position(sample_rate_hz)?;
    let mut entries = BTreeMap::new();
    entries.insert(
        "schema_version".to_string(),
        TIMECODE_SYNC_LOCK_SCHEMA_VERSION.to_string(),
    );
    entries.insert(
        "frame_rate".to_string(),
        timecode.frame_rate.label().to_string(),
    );
    entries.insert("timecode".to_string(), timecode.format_display());
    entries.insert("frame_index".to_string(), frame_index.to_string());
    entries.insert("sample_rate_hz".to_string(), sample_rate_hz.to_string());
    entries.insert("sample_position".to_string(), sample_position.to_string());
    entries.insert(
        "lock_state".to_string(),
        lock_sm.state().label().to_string(),
    );
    entries.insert(
        "lock_entries".to_string(),
        lock_sm.lock_entries().to_string(),
    );
    entries.insert(
        "holdover_entries".to_string(),
        lock_sm.holdover_entries().to_string(),
    );
    entries.insert("loss_count".to_string(), lock_sm.loss_count().to_string());
    entries.insert("drift_ppm".to_string(), format!("{drift_ppm:.4}"));
    entries.insert(
        "catchup_mode".to_string(),
        decision.mode.label().to_string(),
    );
    entries.insert(
        "applied_slew_ppm".to_string(),
        format!("{:.4}", decision.applied_correction_ppm),
    );
    entries.insert(
        "playback_ratio".to_string(),
        format!("{:.9}", decision.playback_ratio),
    );
    Ok(SyncAuditSnapshot::from_entries(entries))
}
