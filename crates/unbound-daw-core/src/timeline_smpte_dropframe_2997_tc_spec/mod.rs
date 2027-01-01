use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SmpteFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Ndf,
    Fps2997Df,
    Fps30,
    Fps5994Df,
    Fps60,
}

impl SmpteFrameRate {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Ndf | Self::Fps2997Df | Self::Fps30 => 30,
            Self::Fps5994Df | Self::Fps60 => 60,
        }
    }

    pub fn exact_rate_ratio(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Ndf | Self::Fps2997Df => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps5994Df => (60_000, 1_001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Df | Self::Fps5994Df)
    }

    pub fn drop_frames_per_minute(self) -> u32 {
        match self {
            Self::Fps2997Df => 2,
            Self::Fps5994Df => 4,
            _ => 0,
        }
    }

    pub fn separator(self) -> char {
        if self.is_drop_frame() { ';' } else { ':' }
    }

    pub fn frames_per_ten_minutes(self) -> u64 {
        let fps = u64::from(self.nominal_fps());
        let drop = u64::from(self.drop_frames_per_minute());
        fps * 600 - drop * 9
    }

    pub fn frames_per_day(self) -> u64 {
        self.frames_per_ten_minutes() * 144
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976fps",
            Self::Fps24 => "24fps",
            Self::Fps25 => "25fps",
            Self::Fps2997Ndf => "29.97NDF",
            Self::Fps2997Df => "29.97DF",
            Self::Fps30 => "30fps",
            Self::Fps5994Df => "59.94DF",
            Self::Fps60 => "60fps",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimecodeError {
    InvalidFormat,
    SeparatorMismatch {
        expected: char,
        found: char,
    },
    InvalidFieldNumber {
        field: &'static str,
    },
    OutOfRange {
        field: &'static str,
        value: u32,
        max: u32,
    },
    DroppedFrameNotAllowed {
        minutes: u8,
        frames: u8,
    },
    InvalidSampleRate {
        sample_rate: u32,
    },
    Overflow,
}

impl fmt::Display for TimecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFormat => write!(f, "时间码格式无效，应为 HH:MM:SS:FF 或 HH:MM:SS;FF"),
            Self::SeparatorMismatch { expected, found } => {
                write!(
                    f,
                    "帧分隔符与帧率不匹配：期望 '{expected}'，实际为 '{found}'"
                )
            }
            Self::InvalidFieldNumber { field } => {
                write!(f, "时间码字段 '{field}' 不是合法的两位十进制数字")
            }
            Self::OutOfRange { field, value, max } => {
                write!(
                    f,
                    "时间码字段 '{field}' 数值越界：{value}（允许范围 0..={max}）"
                )
            }
            Self::DroppedFrameNotAllowed { minutes, frames } => {
                write!(
                    f,
                    "丢帧时间码不允许在 {minutes:02} 分钟处出现第 {frames:02} 帧"
                )
            }
            Self::InvalidSampleRate { sample_rate } => {
                write!(f, "采样率无效：{sample_rate} Hz（必须大于 0）")
            }
            Self::Overflow => write!(f, "时间码或采样位置换算发生整数溢出"),
        }
    }
}

impl std::error::Error for TimecodeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub rate: SmpteFrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: SmpteFrameRate,
    ) -> Result<Self, TimecodeError> {
        if hours > 23 {
            return Err(TimecodeError::OutOfRange {
                field: "小时",
                value: u32::from(hours),
                max: 23,
            });
        }
        if minutes > 59 {
            return Err(TimecodeError::OutOfRange {
                field: "分钟",
                value: u32::from(minutes),
                max: 59,
            });
        }
        if seconds > 59 {
            return Err(TimecodeError::OutOfRange {
                field: "秒",
                value: u32::from(seconds),
                max: 59,
            });
        }
        let max_frame = rate.nominal_fps() - 1;
        if u32::from(frames) > max_frame {
            return Err(TimecodeError::OutOfRange {
                field: "帧",
                value: u32::from(frames),
                max: max_frame,
            });
        }
        let drop = rate.drop_frames_per_minute();
        if drop > 0 && seconds == 0 && minutes % 10 != 0 && u32::from(frames) < drop {
            return Err(TimecodeError::DroppedFrameNotAllowed { minutes, frames });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        })
    }

    pub fn format_tc(self) -> String {
        let sep = self.rate.separator();
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }

    pub fn parse_tc(input: &str, rate: SmpteFrameRate) -> Result<Self, TimecodeError> {
        let bytes = input.as_bytes();
        if bytes.len() != 11 || bytes[2] != b':' || bytes[5] != b':' {
            return Err(TimecodeError::InvalidFormat);
        }
        let found_sep = bytes[8] as char;
        if found_sep != ':' && found_sep != ';' {
            return Err(TimecodeError::InvalidFormat);
        }
        let expected_sep = rate.separator();
        if found_sep != expected_sep {
            return Err(TimecodeError::SeparatorMismatch {
                expected: expected_sep,
                found: found_sep,
            });
        }
        let hours = parse_two_digits(&bytes[0..2], "小时")?;
        let minutes = parse_two_digits(&bytes[3..5], "分钟")?;
        let seconds = parse_two_digits(&bytes[6..8], "秒")?;
        let frames = parse_two_digits(&bytes[9..11], "帧")?;
        Self::new(hours, minutes, seconds, frames, rate)
    }

    pub fn to_frame_number(self) -> u64 {
        let fps = u64::from(self.rate.nominal_fps());
        let drop = u64::from(self.rate.drop_frames_per_minute());
        let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let base_frames =
            total_minutes * 60 * fps + u64::from(self.seconds) * fps + u64::from(self.frames);
        if drop == 0 {
            base_frames
        } else {
            let skipped = drop * (total_minutes - total_minutes / 10);
            base_frames - skipped
        }
    }

    pub fn from_frame_number(frame: u64, rate: SmpteFrameRate) -> Result<Self, TimecodeError> {
        let wrapped = wrap_frame_24h(frame, rate);
        let fps = u64::from(rate.nominal_fps());
        let drop = u64::from(rate.drop_frames_per_minute());
        if drop == 0 {
            let frames = (wrapped % fps) as u8;
            let total_seconds = wrapped / fps;
            let seconds = (total_seconds % 60) as u8;
            let total_minutes = total_seconds / 60;
            let minutes = (total_minutes % 60) as u8;
            let hours = (total_minutes / 60) as u8;
            return Self::new(hours, minutes, seconds, frames, rate);
        }

        let frames_per_ten_min = rate.frames_per_ten_minutes();
        let frames_per_min = fps * 60 - drop;
        let d = wrapped / frames_per_ten_min;
        let m = wrapped % frames_per_ten_min;
        let adjusted = if m < drop {
            wrapped + drop * 9 * d
        } else {
            wrapped + drop * 9 * d + drop * ((m - drop) / frames_per_min)
        };

        let frames = (adjusted % fps) as u8;
        let total_seconds = adjusted / fps;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = ((total_minutes / 60) % 24) as u8;
        Self::new(hours, minutes, seconds, frames, rate)
    }

    pub fn add_frames_wrapped(self, delta: i64) -> Result<Self, TimecodeError> {
        let day = i128::from(self.rate.frames_per_day());
        let current = i128::from(self.to_frame_number());
        let wrapped = (current + i128::from(delta)).rem_euclid(day);
        let target = u64::try_from(wrapped).map_err(|_| TimecodeError::Overflow)?;
        Self::from_frame_number(target, self.rate)
    }

    pub fn to_sample_position(self, sample_rate: u32) -> Result<u64, TimecodeError> {
        frame_to_sample_position(self.to_frame_number(), sample_rate, self.rate)
    }

    pub fn from_sample_position(
        sample_position: u64,
        sample_rate: u32,
        rate: SmpteFrameRate,
    ) -> Result<Self, TimecodeError> {
        let frame = sample_position_to_frame(sample_position, sample_rate, rate)?;
        Self::from_frame_number(frame, rate)
    }
}

impl fmt::Display for SmpteTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_tc())
    }
}

pub fn wrap_frame_24h(frame: u64, rate: SmpteFrameRate) -> u64 {
    frame % rate.frames_per_day()
}

pub fn frame_to_sample_position(
    frame: u64,
    sample_rate: u32,
    rate: SmpteFrameRate,
) -> Result<u64, TimecodeError> {
    if sample_rate == 0 {
        return Err(TimecodeError::InvalidSampleRate { sample_rate });
    }
    let (num, den) = rate.exact_rate_ratio();
    let numerator = u128::from(frame)
        .checked_mul(u128::from(sample_rate))
        .and_then(|v| v.checked_mul(u128::from(den)))
        .and_then(|v| v.checked_add(u128::from(num) - 1))
        .ok_or(TimecodeError::Overflow)?;
    let sample = numerator / u128::from(num);
    u64::try_from(sample).map_err(|_| TimecodeError::Overflow)
}

pub fn sample_position_to_frame(
    sample_position: u64,
    sample_rate: u32,
    rate: SmpteFrameRate,
) -> Result<u64, TimecodeError> {
    if sample_rate == 0 {
        return Err(TimecodeError::InvalidSampleRate { sample_rate });
    }
    let (num, den) = rate.exact_rate_ratio();
    let numerator = u128::from(sample_position)
        .checked_mul(u128::from(num))
        .ok_or(TimecodeError::Overflow)?;
    let denom = u128::from(sample_rate)
        .checked_mul(u128::from(den))
        .ok_or(TimecodeError::Overflow)?;
    let frame = numerator / denom;
    u64::try_from(frame).map_err(|_| TimecodeError::Overflow)
}

fn parse_two_digits(slice: &[u8], field: &'static str) -> Result<u8, TimecodeError> {
    let hi = slice[0];
    let lo = slice[1];
    if !hi.is_ascii_digit() || !lo.is_ascii_digit() {
        return Err(TimecodeError::InvalidFieldNumber { field });
    }
    Ok((hi - b'0') * 10 + (lo - b'0'))
}

#[cfg(test)]
mod tests;
