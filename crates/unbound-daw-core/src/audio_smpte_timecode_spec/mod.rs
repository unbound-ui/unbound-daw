use std::fmt;

const MAX_HOURS: u8 = 23;
const MAX_MINUTES: u8 = 59;
const MAX_SECONDS: u8 = 59;
const SECONDS_PER_MINUTE: u64 = 60;
const MINUTES_PER_HOUR: u64 = 60;
const SECONDS_PER_HOUR: u64 = 3_600;
const HOURS_PER_DAY: u64 = 24;

const DROP_FRAMES_2997: u64 = 2;
const DROP_INTERVAL_MINUTES: u64 = 10;
const NOMINAL_FPS_2997: u64 = 30;
const FRAMES_PER_10_MIN_2997_DF: u64 = 17_982;
const FRAMES_PER_MIN_2997_DF: u64 = 1_798;
const FRAMES_PER_HOUR_2997_DF: u64 = 107_892;
const FRAMES_PER_DAY_2997_DF: u64 = 2_589_408;

const MIN_SUBFRAMES_PER_FRAME: u16 = 1;
const MAX_SUBFRAMES_PER_FRAME: u16 = 1_000;
const DEFAULT_SUBFRAMES_PER_FRAME: u16 = 80;
const POST_PRODUCTION_SUBFRAMES_PER_FRAME: u16 = 100;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SmpteFrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps2997NonDrop,
    Fps30,
    Fps50,
    Fps60,
}

impl SmpteFrameRate {
    pub const fn all() -> [Self; 7] {
        [
            Self::Fps24,
            Self::Fps25,
            Self::Fps2997Drop,
            Self::Fps2997NonDrop,
            Self::Fps30,
            Self::Fps50,
            Self::Fps60,
        ]
    }

    pub const fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps2997NonDrop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps60 => 60,
        }
    }

    pub const fn rational_fps(self) -> (u64, u64) {
        match self {
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Drop | Self::Fps2997NonDrop => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps60 => (60, 1),
        }
    }

    pub const fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub const fn frame_separator(self) -> char {
        if self.is_drop_frame() { ';' } else { ':' }
    }

    pub const fn max_frames_per_day(self) -> u64 {
        if self.is_drop_frame() {
            FRAMES_PER_DAY_2997_DF
        } else {
            HOURS_PER_DAY * SECONDS_PER_HOUR * (self.nominal_fps() as u64)
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Fps24 => "24fps",
            Self::Fps25 => "25fps",
            Self::Fps2997Drop => "29.97DF",
            Self::Fps2997NonDrop => "29.97NDF",
            Self::Fps30 => "30fps",
            Self::Fps50 => "50fps",
            Self::Fps60 => "60fps",
        }
    }

    pub const fn default_subframes(self) -> u16 {
        DEFAULT_SUBFRAMES_PER_FRAME
    }

    pub const fn post_production_subframes(self) -> u16 {
        POST_PRODUCTION_SUBFRAMES_PER_FRAME
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundingMode {
    Floor,
    NearestHalfUp,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmpteError {
    HoursOutOfRange {
        hours: u8,
    },
    MinutesOutOfRange {
        minutes: u8,
    },
    SecondsOutOfRange {
        seconds: u8,
    },
    FramesOutOfRange {
        frames: u8,
        nominal_fps: u8,
    },
    DroppedFrameLabel {
        minutes: u8,
        frames: u8,
    },
    SubframesPerFrameOutOfRange {
        resolution: u16,
    },
    SubframesOutOfRange {
        subframes: u16,
        resolution: u16,
    },
    SampleRateOutOfRange {
        sample_rate_hz: u32,
    },
    FrameIndexOutOfRange {
        frame_index: u64,
        max_exclusive: u64,
    },
    SubframeIndexOutOfRange {
        subframe_index: u128,
        max_exclusive: u128,
    },
    SubframeResolutionMismatch {
        left: u16,
        right: u16,
    },
    FrameRateMismatch {
        left: SmpteFrameRate,
        right: SmpteFrameRate,
    },
    ArithmeticOverflow,
    InvalidFormat,
    SeparatorMismatch {
        expected: char,
        found: char,
    },
}

impl fmt::Display for SmpteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::HoursOutOfRange { hours } => {
                write!(f, "小时字段越界：收到 {hours}，允许范围为 0 到 {MAX_HOURS}")
            }
            Self::MinutesOutOfRange { minutes } => {
                write!(
                    f,
                    "分钟字段越界：收到 {minutes}，允许范围为 0 到 {MAX_MINUTES}"
                )
            }
            Self::SecondsOutOfRange { seconds } => {
                write!(
                    f,
                    "秒字段越界：收到 {seconds}，允许范围为 0 到 {MAX_SECONDS}"
                )
            }
            Self::FramesOutOfRange {
                frames,
                nominal_fps,
            } => {
                let max_frame = nominal_fps.saturating_sub(1);
                write!(
                    f,
                    "帧字段越界：收到 {frames}，当前标称帧率 {nominal_fps} 允许范围为 0 到 {max_frame}"
                )
            }
            Self::DroppedFrameLabel { minutes, frames } => {
                write!(
                    f,
                    "丢帧时间码非法：第 {minutes} 分钟整点的第 {frames} 帧已被跳过，不能存在"
                )
            }
            Self::SubframesPerFrameOutOfRange { resolution } => {
                write!(
                    f,
                    "每帧子帧分辨率越界：收到 {resolution}，允许范围为 {MIN_SUBFRAMES_PER_FRAME} 到 {MAX_SUBFRAMES_PER_FRAME}"
                )
            }
            Self::SubframesOutOfRange {
                subframes,
                resolution,
            } => {
                let max_sub = resolution.saturating_sub(1);
                write!(
                    f,
                    "子帧字段越界：收到 {subframes}，分辨率 {resolution} 下允许范围为 0 到 {max_sub}"
                )
            }
            Self::SampleRateOutOfRange { sample_rate_hz } => {
                write!(
                    f,
                    "采样率越界：收到 {sample_rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ} Hz 到 {MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::FrameIndexOutOfRange {
                frame_index,
                max_exclusive,
            } => {
                write!(
                    f,
                    "帧索引越界：收到 {frame_index}，超出 24 小时上限（必须小于 {max_exclusive}）"
                )
            }
            Self::SubframeIndexOutOfRange {
                subframe_index,
                max_exclusive,
            } => {
                write!(
                    f,
                    "子帧索引越界：收到 {subframe_index}，超出 24 小时上限（必须小于 {max_exclusive}）"
                )
            }
            Self::SubframeResolutionMismatch { left, right } => {
                write!(f, "子帧分辨率不一致：左侧为 {left}，右侧为 {right}")
            }
            Self::FrameRateMismatch { left, right } => {
                write!(
                    f,
                    "帧率不一致：左侧为 {}，右侧为 {}",
                    left.label(),
                    right.label()
                )
            }
            Self::ArithmeticOverflow => write!(f, "换算过程中发生整数溢出或下溢"),
            Self::InvalidFormat => write!(
                f,
                "时间码文本格式无效，必须为 时:分:秒分隔符帧（可选.子帧）"
            ),
            Self::SeparatorMismatch { expected, found } => {
                write!(
                    f,
                    "时间码分隔符与帧率不匹配：期望 '{expected}'，实际为 '{found}'"
                )
            }
        }
    }
}

impl std::error::Error for SmpteError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    hours: u8,
    minutes: u8,
    seconds: u8,
    frames: u8,
    subframes: u16,
    subframes_per_frame: u16,
    rate: SmpteFrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: SmpteFrameRate,
    ) -> Result<Self, SmpteError> {
        Self::with_subframes(
            hours,
            minutes,
            seconds,
            frames,
            0,
            DEFAULT_SUBFRAMES_PER_FRAME,
            rate,
        )
    }

    pub fn with_subframes(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        subframes: u16,
        subframes_per_frame: u16,
        rate: SmpteFrameRate,
    ) -> Result<Self, SmpteError> {
        validate_subframe_resolution(subframes_per_frame)?;
        if hours > MAX_HOURS {
            return Err(SmpteError::HoursOutOfRange { hours });
        }
        if minutes > MAX_MINUTES {
            return Err(SmpteError::MinutesOutOfRange { minutes });
        }
        if seconds > MAX_SECONDS {
            return Err(SmpteError::SecondsOutOfRange { seconds });
        }
        let nominal_fps = rate.nominal_fps();
        if frames >= nominal_fps {
            return Err(SmpteError::FramesOutOfRange {
                frames,
                nominal_fps,
            });
        }
        if rate.is_drop_frame()
            && seconds == 0
            && (minutes as u64) % DROP_INTERVAL_MINUTES != 0
            && (frames as u64) < DROP_FRAMES_2997
        {
            return Err(SmpteError::DroppedFrameLabel { minutes, frames });
        }
        if subframes >= subframes_per_frame {
            return Err(SmpteError::SubframesOutOfRange {
                subframes,
                resolution: subframes_per_frame,
            });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            subframes,
            subframes_per_frame,
            rate,
        })
    }

    pub const fn hours(self) -> u8 {
        self.hours
    }

    pub const fn minutes(self) -> u8 {
        self.minutes
    }

    pub const fn seconds(self) -> u8 {
        self.seconds
    }

    pub const fn frames(self) -> u8 {
        self.frames
    }

    pub const fn subframes(self) -> u16 {
        self.subframes
    }

    pub const fn subframes_per_frame(self) -> u16 {
        self.subframes_per_frame
    }

    pub const fn rate(self) -> SmpteFrameRate {
        self.rate
    }

    pub fn to_frame_index(self) -> u64 {
        let hh = self.hours as u64;
        let mm = self.minutes as u64;
        let ss = self.seconds as u64;
        let ff = self.frames as u64;
        if self.rate.is_drop_frame() {
            let total_minutes = hh * MINUTES_PER_HOUR + mm;
            let dropped =
                DROP_FRAMES_2997 * (total_minutes - total_minutes / DROP_INTERVAL_MINUTES);
            (hh * SECONDS_PER_HOUR + mm * SECONDS_PER_MINUTE + ss) * NOMINAL_FPS_2997 + ff - dropped
        } else {
            (hh * SECONDS_PER_HOUR + mm * SECONDS_PER_MINUTE + ss)
                * (self.rate.nominal_fps() as u64)
                + ff
        }
    }

    pub fn from_frame_index(
        frame_index: u64,
        rate: SmpteFrameRate,
        subframes_per_frame: u16,
    ) -> Result<Self, SmpteError> {
        Self::from_frame_and_subframe(frame_index, 0, subframes_per_frame, rate)
    }

    pub fn from_frame_and_subframe(
        frame_index: u64,
        subframes: u16,
        subframes_per_frame: u16,
        rate: SmpteFrameRate,
    ) -> Result<Self, SmpteError> {
        validate_subframe_resolution(subframes_per_frame)?;
        let max_exclusive = rate.max_frames_per_day();
        if frame_index >= max_exclusive {
            return Err(SmpteError::FrameIndexOutOfRange {
                frame_index,
                max_exclusive,
            });
        }
        if subframes >= subframes_per_frame {
            return Err(SmpteError::SubframesOutOfRange {
                subframes,
                resolution: subframes_per_frame,
            });
        }
        let (hh, mm, ss, ff) = if rate.is_drop_frame() {
            let d = frame_index / FRAMES_PER_10_MIN_2997_DF;
            let m = frame_index % FRAMES_PER_10_MIN_2997_DF;
            let adjustment = if m < DROP_FRAMES_2997 {
                18 * d
            } else {
                18 * d + DROP_FRAMES_2997 * ((m - DROP_FRAMES_2997) / FRAMES_PER_MIN_2997_DF)
            };
            let adjusted = frame_index + adjustment;
            let frames = adjusted % NOMINAL_FPS_2997;
            let total_seconds = adjusted / NOMINAL_FPS_2997;
            let seconds = total_seconds % SECONDS_PER_MINUTE;
            let total_minutes = total_seconds / SECONDS_PER_MINUTE;
            let minutes = total_minutes % MINUTES_PER_HOUR;
            let hours = total_minutes / MINUTES_PER_HOUR;
            (hours as u8, minutes as u8, seconds as u8, frames as u8)
        } else {
            let nominal = rate.nominal_fps() as u64;
            let frames = frame_index % nominal;
            let total_seconds = frame_index / nominal;
            let seconds = total_seconds % SECONDS_PER_MINUTE;
            let total_minutes = total_seconds / SECONDS_PER_MINUTE;
            let minutes = total_minutes % MINUTES_PER_HOUR;
            let hours = total_minutes / MINUTES_PER_HOUR;
            (hours as u8, minutes as u8, seconds as u8, frames as u8)
        };
        Self::with_subframes(hh, mm, ss, ff, subframes, subframes_per_frame, rate)
    }

    pub fn to_subframe_index(self) -> u128 {
        (self.to_frame_index() as u128) * (self.subframes_per_frame as u128)
            + (self.subframes as u128)
    }

    pub fn from_subframe_index(
        subframe_index: u128,
        rate: SmpteFrameRate,
        subframes_per_frame: u16,
    ) -> Result<Self, SmpteError> {
        validate_subframe_resolution(subframes_per_frame)?;
        let spf = subframes_per_frame as u128;
        let max_exclusive = (rate.max_frames_per_day() as u128) * spf;
        if subframe_index >= max_exclusive {
            return Err(SmpteError::SubframeIndexOutOfRange {
                subframe_index,
                max_exclusive,
            });
        }
        let frame_index = (subframe_index / spf) as u64;
        let subframes = (subframe_index % spf) as u16;
        Self::from_frame_and_subframe(frame_index, subframes, subframes_per_frame, rate)
    }

    pub fn to_sample_frame(self, sample_rate_hz: u32) -> Result<u64, SmpteError> {
        self.to_sample_frame_with_rounding(sample_rate_hz, RoundingMode::NearestHalfUp)
    }

    pub fn to_sample_frame_with_rounding(
        self,
        sample_rate_hz: u32,
        rounding: RoundingMode,
    ) -> Result<u64, SmpteError> {
        validate_sample_rate(sample_rate_hz)?;
        let (num, den) = self.rate.rational_fps();
        let spf = self.subframes_per_frame as u128;
        let total_sub = self.to_subframe_index();
        let numerator = total_sub
            .checked_mul(sample_rate_hz as u128)
            .and_then(|v| v.checked_mul(den as u128))
            .ok_or(SmpteError::ArithmeticOverflow)?;
        let denominator = (num as u128)
            .checked_mul(spf)
            .ok_or(SmpteError::ArithmeticOverflow)?;
        let sample = div_round(numerator, denominator, rounding)?;
        u64::try_from(sample).map_err(|_| SmpteError::ArithmeticOverflow)
    }

    pub fn from_sample_frame(
        sample_frame: u64,
        sample_rate_hz: u32,
        rate: SmpteFrameRate,
        subframes_per_frame: u16,
    ) -> Result<Self, SmpteError> {
        Self::from_sample_frame_with_rounding(
            sample_frame,
            sample_rate_hz,
            rate,
            subframes_per_frame,
            RoundingMode::NearestHalfUp,
        )
    }

    pub fn from_sample_frame_with_rounding(
        sample_frame: u64,
        sample_rate_hz: u32,
        rate: SmpteFrameRate,
        subframes_per_frame: u16,
        rounding: RoundingMode,
    ) -> Result<Self, SmpteError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_subframe_resolution(subframes_per_frame)?;
        let (num, den) = rate.rational_fps();
        let spf = subframes_per_frame as u128;
        let numerator = (sample_frame as u128)
            .checked_mul(num as u128)
            .and_then(|v| v.checked_mul(spf))
            .ok_or(SmpteError::ArithmeticOverflow)?;
        let denominator = (sample_rate_hz as u128)
            .checked_mul(den as u128)
            .ok_or(SmpteError::ArithmeticOverflow)?;
        let total_sub = div_round(numerator, denominator, rounding)?;
        Self::from_subframe_index(total_sub, rate, subframes_per_frame)
    }

    pub fn sample_round_trip_drift(self, sample_rate_hz: u32) -> Result<i64, SmpteError> {
        let sample = self.to_sample_frame(sample_rate_hz)?;
        let round_tripped =
            Self::from_sample_frame(sample, sample_rate_hz, self.rate, self.subframes_per_frame)?;
        let sample_back = round_tripped.to_sample_frame(sample_rate_hz)?;
        i64::try_from((sample_back as i128) - (sample as i128))
            .map_err(|_| SmpteError::ArithmeticOverflow)
    }

    pub fn add_frames(self, delta: u64) -> Result<Self, SmpteError> {
        let next = self
            .to_frame_index()
            .checked_add(delta)
            .ok_or(SmpteError::ArithmeticOverflow)?;
        Self::from_frame_and_subframe(next, self.subframes, self.subframes_per_frame, self.rate)
    }

    pub fn sub_frames(self, delta: u64) -> Result<Self, SmpteError> {
        let next = self
            .to_frame_index()
            .checked_sub(delta)
            .ok_or(SmpteError::ArithmeticOverflow)?;
        Self::from_frame_and_subframe(next, self.subframes, self.subframes_per_frame, self.rate)
    }

    pub fn add_subframes(self, delta: u128) -> Result<Self, SmpteError> {
        let next = self
            .to_subframe_index()
            .checked_add(delta)
            .ok_or(SmpteError::ArithmeticOverflow)?;
        Self::from_subframe_index(next, self.rate, self.subframes_per_frame)
    }

    pub fn sub_subframes(self, delta: u128) -> Result<Self, SmpteError> {
        let next = self
            .to_subframe_index()
            .checked_sub(delta)
            .ok_or(SmpteError::ArithmeticOverflow)?;
        Self::from_subframe_index(next, self.rate, self.subframes_per_frame)
    }

    pub fn diff_frames(self, other: Self) -> Result<i64, SmpteError> {
        if self.rate != other.rate {
            return Err(SmpteError::FrameRateMismatch {
                left: self.rate,
                right: other.rate,
            });
        }
        Ok((self.to_frame_index() as i64) - (other.to_frame_index() as i64))
    }

    pub fn diff_subframes(self, other: Self) -> Result<i128, SmpteError> {
        if self.rate != other.rate {
            return Err(SmpteError::FrameRateMismatch {
                left: self.rate,
                right: other.rate,
            });
        }
        if self.subframes_per_frame != other.subframes_per_frame {
            return Err(SmpteError::SubframeResolutionMismatch {
                left: self.subframes_per_frame,
                right: other.subframes_per_frame,
            });
        }
        Ok((self.to_subframe_index() as i128) - (other.to_subframe_index() as i128))
    }

    pub fn format_compact(self) -> String {
        let sep = self.rate.frame_separator();
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }

    pub fn format_with_subframes(self) -> String {
        let sep = self.rate.frame_separator();
        let width = subframe_digits(self.subframes_per_frame);
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}.{:0width$}",
            self.hours,
            self.minutes,
            self.seconds,
            self.frames,
            self.subframes,
            width = width
        )
    }

    pub fn parse(
        input: &str,
        rate: SmpteFrameRate,
        subframes_per_frame: u16,
    ) -> Result<Self, SmpteError> {
        validate_subframe_resolution(subframes_per_frame)?;
        let bytes = input.as_bytes();
        let (base_bytes, sub_val) = match input.split_once('.') {
            Some((main_part, sub_part)) => {
                if sub_part.is_empty() || !sub_part.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(SmpteError::InvalidFormat);
                }
                let parsed_sub = sub_part
                    .parse::<u16>()
                    .map_err(|_| SmpteError::InvalidFormat)?;
                (main_part.as_bytes(), parsed_sub)
            }
            None => (bytes, 0),
        };
        if base_bytes.len() != 11 {
            return Err(SmpteError::InvalidFormat);
        }
        if base_bytes[2] != b':' || base_bytes[5] != b':' {
            return Err(SmpteError::InvalidFormat);
        }
        let found_sep = base_bytes[8] as char;
        let expected_sep = rate.frame_separator();
        if found_sep != ':' && found_sep != ';' {
            return Err(SmpteError::InvalidFormat);
        }
        if found_sep != expected_sep {
            return Err(SmpteError::SeparatorMismatch {
                expected: expected_sep,
                found: found_sep,
            });
        }
        let hours = parse_two_digits(&base_bytes[0..2])?;
        let minutes = parse_two_digits(&base_bytes[3..5])?;
        let seconds = parse_two_digits(&base_bytes[6..8])?;
        let frames = parse_two_digits(&base_bytes[9..11])?;
        Self::with_subframes(
            hours,
            minutes,
            seconds,
            frames,
            sub_val,
            subframes_per_frame,
            rate,
        )
    }

    pub const fn drop_frame_hour_frames() -> u64 {
        FRAMES_PER_HOUR_2997_DF
    }
}

impl fmt::Display for SmpteTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.subframes == 0 {
            f.write_str(&self.format_compact())
        } else {
            f.write_str(&self.format_with_subframes())
        }
    }
}

fn validate_subframe_resolution(resolution: u16) -> Result<(), SmpteError> {
    if resolution < MIN_SUBFRAMES_PER_FRAME || resolution > MAX_SUBFRAMES_PER_FRAME {
        return Err(SmpteError::SubframesPerFrameOutOfRange { resolution });
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), SmpteError> {
    if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(SmpteError::SampleRateOutOfRange { sample_rate_hz });
    }
    Ok(())
}

fn parse_two_digits(slice: &[u8]) -> Result<u8, SmpteError> {
    if slice.len() != 2 || !slice[0].is_ascii_digit() || !slice[1].is_ascii_digit() {
        return Err(SmpteError::InvalidFormat);
    }
    Ok((slice[0] - b'0') * 10 + (slice[1] - b'0'))
}

fn subframe_digits(resolution: u16) -> usize {
    if resolution <= 10 {
        1
    } else if resolution <= 100 {
        2
    } else {
        3
    }
}

fn div_round(
    numerator: u128,
    denominator: u128,
    rounding: RoundingMode,
) -> Result<u128, SmpteError> {
    if denominator == 0 {
        return Err(SmpteError::ArithmeticOverflow);
    }
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let bump = match rounding {
        RoundingMode::Floor => false,
        RoundingMode::NearestHalfUp => {
            remainder
                .checked_mul(2)
                .ok_or(SmpteError::ArithmeticOverflow)?
                >= denominator
        }
        RoundingMode::Ceil => remainder > 0,
    };
    if bump {
        quotient
            .checked_add(1)
            .ok_or(SmpteError::ArithmeticOverflow)
    } else {
        Ok(quotient)
    }
}

#[cfg(test)]
mod tests;
