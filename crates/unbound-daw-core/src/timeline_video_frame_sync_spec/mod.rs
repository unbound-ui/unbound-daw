use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_ABS_DRIFT_PPM: f64 = 1_000.0;
const DROP_FRAME_PER_MINUTE: u64 = 2;
const DROP_FRAMES_PER_10_MIN: u64 = 17_982;
const DROP_FRAMES_PER_MINUTE_BLOCK: u64 = 1_798;
const HOURS_PER_DAY: u64 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum VideoFrameRate {
    Fps23_976,
    Fps24,
    Fps25,
    Fps29_97DropFrame,
    Fps30,
    Fps60,
}

impl VideoFrameRate {
    pub fn all() -> [Self; 6] {
        [
            Self::Fps23_976,
            Self::Fps24,
            Self::Fps25,
            Self::Fps29_97DropFrame,
            Self::Fps30,
            Self::Fps60,
        ]
    }

    pub fn numerator(self) -> u64 {
        match self {
            Self::Fps23_976 => 24_000,
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29_97DropFrame => 30_000,
            Self::Fps30 => 30,
            Self::Fps60 => 60,
        }
    }

    pub fn denominator(self) -> u64 {
        match self {
            Self::Fps23_976 | Self::Fps29_97DropFrame => 1_001,
            Self::Fps24 | Self::Fps25 | Self::Fps30 | Self::Fps60 => 1,
        }
    }

    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23_976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29_97DropFrame | Self::Fps30 => 30,
            Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps29_97DropFrame)
    }

    pub fn fps_f64(self) -> f64 {
        self.numerator() as f64 / self.denominator() as f64
    }

    pub fn frame_duration_ms(self) -> f64 {
        1_000.0 * self.denominator() as f64 / self.numerator() as f64
    }

    pub fn max_frames_per_day(self) -> u64 {
        if self.is_drop_frame() {
            HOURS_PER_DAY * 6 * DROP_FRAMES_PER_10_MIN
        } else {
            HOURS_PER_DAY * 3_600 * u64::from(self.nominal_fps())
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fps23_976 => "23.976 帧/秒（电影 NTSC）",
            Self::Fps24 => "24 帧/秒（电影标准）",
            Self::Fps25 => "25 帧/秒（PAL 广播）",
            Self::Fps29_97DropFrame => "29.97 帧/秒（NTSC 丢帧）",
            Self::Fps30 => "30 帧/秒（非丢帧）",
            Self::Fps60 => "60 帧/秒（高帧率）",
        }
    }

    pub fn samples_per_frame(self, sample_rate_hz: u32) -> Result<f64, VideoSyncError> {
        validate_sample_rate(sample_rate_hz)?;
        Ok(f64::from(sample_rate_hz) * self.denominator() as f64 / self.numerator() as f64)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PullSyncMode {
    #[default]
    None,
    PullUp01Percent,
    PullDown01Percent,
    PalSpeedUp4Percent,
    PalSlowDown4Percent,
}

impl PullSyncMode {
    pub fn ratio(self) -> (u64, u64) {
        match self {
            Self::None => (1, 1),
            Self::PullUp01Percent => (1_001, 1_000),
            Self::PullDown01Percent => (1_000, 1_001),
            Self::PalSpeedUp4Percent => (25, 24),
            Self::PalSlowDown4Percent => (24, 25),
        }
    }

    pub fn factor_f64(self) -> f64 {
        let (num, den) = self.ratio();
        num as f64 / den as f64
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无拉伸同步",
            Self::PullUp01Percent => "上拉 0.1%（1001/1000）",
            Self::PullDown01Percent => "下拉 0.1%（1000/1001）",
            Self::PalSpeedUp4Percent => "PAL 加速 4%（25/24）",
            Self::PalSlowDown4Percent => "PAL 减速 4%（24/25）",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VideoSyncError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTicksPerSecond {
        ticks_per_second: u64,
    },
    InvalidTimecodeField {
        field: &'static str,
        value: u8,
        limit: u8,
    },
    DroppedFrameTimecode {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    FrameIndexOutOfRange {
        frame_index: u64,
        max_frames: u64,
    },
    InvalidTimecodeFormat {
        detail: String,
    },
    TimecodeSeparatorMismatch {
        expected: char,
        actual: char,
    },
    ArithmeticOverflow,
    NegativeSampleUnderflow,
    NonFiniteParameter {
        field: &'static str,
    },
    DriftOutOfRange {
        drift_ppm: String,
    },
    NegativeDuration,
}

impl fmt::Display for VideoSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出允许范围（{MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} 赫兹）：{sample_rate_hz}"
                )
            }
            Self::InvalidTicksPerSecond { ticks_per_second } => {
                write!(f, "每秒刻度数必须大于零：{ticks_per_second}")
            }
            Self::InvalidTimecodeField {
                field,
                value,
                limit,
            } => {
                write!(f, "时间码字段「{field}」取值 {value} 越界，应小于 {limit}")
            }
            Self::DroppedFrameTimecode {
                hours,
                minutes,
                seconds,
                frames,
            } => {
                write!(
                    f,
                    "29.97 丢帧制式下不允许出现被丢弃的帧编号：{hours:02}:{minutes:02}:{seconds:02};{frames:02}"
                )
            }
            Self::FrameIndexOutOfRange {
                frame_index,
                max_frames,
            } => {
                write!(f, "帧索引 {frame_index} 超出 24 小时上限 {max_frames}")
            }
            Self::InvalidTimecodeFormat { detail } => {
                write!(f, "时间码格式无效：{detail}")
            }
            Self::TimecodeSeparatorMismatch { expected, actual } => {
                write!(
                    f,
                    "时间码帧分隔符不匹配：期望 '{expected}'，实际 '{actual}'"
                )
            }
            Self::ArithmeticOverflow => write!(f, "时间线换算发生整数溢出"),
            Self::NegativeSampleUnderflow => write!(f, "校准后采样位置小于零，发生下溢"),
            Self::NonFiniteParameter { field } => {
                write!(f, "参数「{field}」包含非有限数值")
            }
            Self::DriftOutOfRange { drift_ppm } => {
                write!(
                    f,
                    "时钟漂移量超出允许范围（正负 {MAX_ABS_DRIFT_PPM} ppm）：{drift_ppm}"
                )
            }
            Self::NegativeDuration => write!(f, "时长参数不能为负数"),
        }
    }
}

impl Error for VideoSyncError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub rate: VideoFrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: VideoFrameRate,
    ) -> Result<Self, VideoSyncError> {
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn validate(&self) -> Result<(), VideoSyncError> {
        if self.hours >= 24 {
            return Err(VideoSyncError::InvalidTimecodeField {
                field: "小时",
                value: self.hours,
                limit: 24,
            });
        }
        if self.minutes >= 60 {
            return Err(VideoSyncError::InvalidTimecodeField {
                field: "分钟",
                value: self.minutes,
                limit: 60,
            });
        }
        if self.seconds >= 60 {
            return Err(VideoSyncError::InvalidTimecodeField {
                field: "秒",
                value: self.seconds,
                limit: 60,
            });
        }
        let max_fps = self.rate.nominal_fps() as u8;
        if self.frames >= max_fps {
            return Err(VideoSyncError::InvalidTimecodeField {
                field: "帧",
                value: self.frames,
                limit: max_fps,
            });
        }
        if self.rate.is_drop_frame()
            && self.seconds == 0
            && !self.minutes.is_multiple_of(10)
            && self.frames < DROP_FRAME_PER_MINUTE as u8
        {
            return Err(VideoSyncError::DroppedFrameTimecode {
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            });
        }
        Ok(())
    }

    pub fn to_frame_index(&self) -> Result<u64, VideoSyncError> {
        self.validate()?;
        let fps = u64::from(self.rate.nominal_fps());
        let hours = u64::from(self.hours);
        let minutes = u64::from(self.minutes);
        let seconds = u64::from(self.seconds);
        let frames = u64::from(self.frames);
        let total_seconds = hours * 3_600 + minutes * 60 + seconds;
        let nominal_index = total_seconds * fps + frames;
        if self.rate.is_drop_frame() {
            let total_minutes = hours * 60 + minutes;
            let dropped = DROP_FRAME_PER_MINUTE * (total_minutes - total_minutes / 10);
            Ok(nominal_index - dropped)
        } else {
            Ok(nominal_index)
        }
    }

    pub fn from_frame_index(
        frame_index: u64,
        rate: VideoFrameRate,
    ) -> Result<Self, VideoSyncError> {
        let max_frames = rate.max_frames_per_day();
        if frame_index >= max_frames {
            return Err(VideoSyncError::FrameIndexOutOfRange {
                frame_index,
                max_frames,
            });
        }
        let fps = u64::from(rate.nominal_fps());
        let adjusted = if rate.is_drop_frame() {
            let d = frame_index / DROP_FRAMES_PER_10_MIN;
            let m = frame_index % DROP_FRAMES_PER_10_MIN;
            if m < DROP_FRAME_PER_MINUTE {
                frame_index + DROP_FRAME_PER_MINUTE * 9 * d
            } else {
                frame_index
                    + DROP_FRAME_PER_MINUTE * 9 * d
                    + DROP_FRAME_PER_MINUTE
                        * ((m - DROP_FRAME_PER_MINUTE) / DROP_FRAMES_PER_MINUTE_BLOCK)
            }
        } else {
            frame_index
        };
        let frames = (adjusted % fps) as u8;
        let total_seconds = adjusted / fps;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = (total_minutes / 60) as u8;
        Self::new(hours, minutes, seconds, frames, rate)
    }

    pub fn format_smpte(&self) -> String {
        let sep = if self.rate.is_drop_frame() { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }

    pub fn parse_smpte(input: &str, rate: VideoFrameRate) -> Result<Self, VideoSyncError> {
        let bytes = input.as_bytes();
        if bytes.len() != 11 {
            return Err(VideoSyncError::InvalidTimecodeFormat {
                detail: "长度必须为 11 个字符（HH:MM:SS:FF 或 HH:MM:SS;FF）".to_string(),
            });
        }
        if bytes[2] != b':' || bytes[5] != b':' {
            return Err(VideoSyncError::InvalidTimecodeFormat {
                detail: "小时与分钟分隔符必须为 ':'".to_string(),
            });
        }
        let expected_sep = if rate.is_drop_frame() { ';' } else { ':' };
        let actual_sep = bytes[8] as char;
        if actual_sep != expected_sep {
            return Err(VideoSyncError::TimecodeSeparatorMismatch {
                expected: expected_sep,
                actual: actual_sep,
            });
        }
        let hours = parse_two_digits(&input[0..2], "小时")?;
        let minutes = parse_two_digits(&input[3..5], "分钟")?;
        let seconds = parse_two_digits(&input[6..8], "秒")?;
        let frames = parse_two_digits(&input[9..11], "帧")?;
        Self::new(hours, minutes, seconds, frames, rate)
    }
}

fn parse_two_digits(slice: &str, field: &'static str) -> Result<u8, VideoSyncError> {
    if !slice.bytes().all(|b| b.is_ascii_digit()) {
        return Err(VideoSyncError::InvalidTimecodeFormat {
            detail: format!("字段「{field}」必须为两位十进制数字"),
        });
    }
    slice
        .parse::<u8>()
        .map_err(|_| VideoSyncError::InvalidTimecodeFormat {
            detail: format!("字段「{field}」无法解析为整数"),
        })
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), VideoSyncError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(VideoSyncError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

pub fn frame_to_sample(
    frame_index: u64,
    rate: VideoFrameRate,
    sample_rate_hz: u32,
) -> Result<u64, VideoSyncError> {
    validate_sample_rate(sample_rate_hz)?;
    let num = u128::from(rate.numerator());
    let den = u128::from(rate.denominator());
    let scaled = u128::from(frame_index)
        .checked_mul(den)
        .and_then(|v| v.checked_mul(u128::from(sample_rate_hz)))
        .and_then(|v| v.checked_add(num / 2))
        .ok_or(VideoSyncError::ArithmeticOverflow)?;
    let result = scaled / num;
    u64::try_from(result).map_err(|_| VideoSyncError::ArithmeticOverflow)
}

pub fn sample_to_frame(
    sample_index: u64,
    rate: VideoFrameRate,
    sample_rate_hz: u32,
) -> Result<u64, VideoSyncError> {
    validate_sample_rate(sample_rate_hz)?;
    let num = u128::from(rate.numerator());
    let den_rate = u128::from(rate.denominator())
        .checked_mul(u128::from(sample_rate_hz))
        .ok_or(VideoSyncError::ArithmeticOverflow)?;
    let scaled = u128::from(sample_index)
        .checked_mul(num)
        .ok_or(VideoSyncError::ArithmeticOverflow)?;
    let result = scaled / den_rate;
    u64::try_from(result).map_err(|_| VideoSyncError::ArithmeticOverflow)
}

pub fn sample_to_nearest_frame(
    sample_index: u64,
    rate: VideoFrameRate,
    sample_rate_hz: u32,
) -> Result<u64, VideoSyncError> {
    validate_sample_rate(sample_rate_hz)?;
    let num = u128::from(rate.numerator());
    let den_rate = u128::from(rate.denominator())
        .checked_mul(u128::from(sample_rate_hz))
        .ok_or(VideoSyncError::ArithmeticOverflow)?;
    let scaled = u128::from(sample_index)
        .checked_mul(num)
        .and_then(|v| v.checked_add(den_rate / 2))
        .ok_or(VideoSyncError::ArithmeticOverflow)?;
    let result = scaled / den_rate;
    u64::try_from(result).map_err(|_| VideoSyncError::ArithmeticOverflow)
}

pub fn snap_sample_to_frame(
    sample_index: u64,
    rate: VideoFrameRate,
    sample_rate_hz: u32,
) -> Result<u64, VideoSyncError> {
    let nearest = sample_to_nearest_frame(sample_index, rate, sample_rate_hz)?;
    frame_to_sample(nearest, rate, sample_rate_hz)
}

pub fn subframe_offset_samples(
    sample_index: u64,
    rate: VideoFrameRate,
    sample_rate_hz: u32,
) -> Result<i64, VideoSyncError> {
    let snapped = snap_sample_to_frame(sample_index, rate, sample_rate_hz)?;
    let diff = i128::from(sample_index) - i128::from(snapped);
    i64::try_from(diff).map_err(|_| VideoSyncError::ArithmeticOverflow)
}

pub fn frame_to_ticks(
    frame_index: u64,
    rate: VideoFrameRate,
    ticks_per_second: u64,
) -> Result<u64, VideoSyncError> {
    if ticks_per_second == 0 {
        return Err(VideoSyncError::InvalidTicksPerSecond { ticks_per_second });
    }
    let num = u128::from(rate.numerator());
    let den = u128::from(rate.denominator());
    let scaled = u128::from(frame_index)
        .checked_mul(den)
        .and_then(|v| v.checked_mul(u128::from(ticks_per_second)))
        .and_then(|v| v.checked_add(num / 2))
        .ok_or(VideoSyncError::ArithmeticOverflow)?;
    let result = scaled / num;
    u64::try_from(result).map_err(|_| VideoSyncError::ArithmeticOverflow)
}

pub fn ticks_to_frame(
    ticks: u64,
    rate: VideoFrameRate,
    ticks_per_second: u64,
) -> Result<u64, VideoSyncError> {
    if ticks_per_second == 0 {
        return Err(VideoSyncError::InvalidTicksPerSecond { ticks_per_second });
    }
    let num = u128::from(rate.numerator());
    let den_ticks = u128::from(rate.denominator())
        .checked_mul(u128::from(ticks_per_second))
        .ok_or(VideoSyncError::ArithmeticOverflow)?;
    let scaled = u128::from(ticks)
        .checked_mul(num)
        .ok_or(VideoSyncError::ArithmeticOverflow)?;
    let result = scaled / den_ticks;
    u64::try_from(result).map_err(|_| VideoSyncError::ArithmeticOverflow)
}

pub fn convert_frame_between_rates(
    frame_index: u64,
    from: VideoFrameRate,
    to: VideoFrameRate,
) -> Result<u64, VideoSyncError> {
    let from_num = u128::from(from.numerator());
    let from_den = u128::from(from.denominator());
    let to_num = u128::from(to.numerator());
    let to_den = u128::from(to.denominator());
    let numerator = u128::from(frame_index)
        .checked_mul(from_den)
        .and_then(|v| v.checked_mul(to_num))
        .ok_or(VideoSyncError::ArithmeticOverflow)?;
    let denominator = from_num
        .checked_mul(to_den)
        .ok_or(VideoSyncError::ArithmeticOverflow)?;
    let rounded = numerator
        .checked_add(denominator / 2)
        .ok_or(VideoSyncError::ArithmeticOverflow)?;
    let result = rounded / denominator;
    u64::try_from(result).map_err(|_| VideoSyncError::ArithmeticOverflow)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SyncOffsetCalibration {
    pub video_start_timecode: SmpteTimecode,
    pub audio_offset_samples: i64,
    pub sample_rate_hz: u32,
    pub pull_mode: PullSyncMode,
    pub drift_ppm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SyncCalibrationSnapshot {
    pub input_sample: u64,
    pub calibrated_sample: u64,
    pub frame_index: u64,
    pub timecode: SmpteTimecode,
    pub subframe_error_samples: i64,
    pub effective_fps: f64,
    pub in_frame_lock: bool,
}

impl SyncOffsetCalibration {
    pub fn validate(&self) -> Result<(), VideoSyncError> {
        self.video_start_timecode.validate()?;
        validate_sample_rate(self.sample_rate_hz)?;
        if !self.drift_ppm.is_finite() {
            return Err(VideoSyncError::NonFiniteParameter {
                field: "时钟漂移"
            });
        }
        if self.drift_ppm.abs() > MAX_ABS_DRIFT_PPM {
            return Err(VideoSyncError::DriftOutOfRange {
                drift_ppm: format!("{:.3}", self.drift_ppm),
            });
        }
        Ok(())
    }

    pub fn effective_fps(&self) -> Result<f64, VideoSyncError> {
        self.validate()?;
        let base = self.video_start_timecode.rate.fps_f64();
        let pulled = base * self.pull_mode.factor_f64();
        Ok(pulled * (1.0 + self.drift_ppm * 1e-6))
    }

    pub fn calibrated_audio_sample(&self, timeline_sample: u64) -> Result<u64, VideoSyncError> {
        self.validate()?;
        let adjusted = i128::from(timeline_sample) + i128::from(self.audio_offset_samples);
        if adjusted < 0 {
            return Err(VideoSyncError::NegativeSampleUnderflow);
        }
        u64::try_from(adjusted).map_err(|_| VideoSyncError::ArithmeticOverflow)
    }

    pub fn estimate_drift_samples(&self, duration_seconds: f64) -> Result<f64, VideoSyncError> {
        self.validate()?;
        if !duration_seconds.is_finite() {
            return Err(VideoSyncError::NonFiniteParameter { field: "时长" });
        }
        if duration_seconds < 0.0 {
            return Err(VideoSyncError::NegativeDuration);
        }
        Ok(duration_seconds * f64::from(self.sample_rate_hz) * self.drift_ppm * 1e-6)
    }

    pub fn apply_sync_calibration(
        &self,
        timeline_sample: u64,
    ) -> Result<SyncCalibrationSnapshot, VideoSyncError> {
        let calibrated_sample = self.calibrated_audio_sample(timeline_sample)?;
        let rate = self.video_start_timecode.rate;
        let base_frame = self.video_start_timecode.to_frame_index()?;
        let relative_frame = sample_to_nearest_frame(calibrated_sample, rate, self.sample_rate_hz)?;
        let frame_index = base_frame
            .checked_add(relative_frame)
            .ok_or(VideoSyncError::ArithmeticOverflow)?;
        let timecode = SmpteTimecode::from_frame_index(frame_index, rate)?;
        let subframe_error_samples =
            subframe_offset_samples(calibrated_sample, rate, self.sample_rate_hz)?;
        let effective_fps = self.effective_fps()?;
        let in_frame_lock = subframe_error_samples.abs() <= 1;
        Ok(SyncCalibrationSnapshot {
            input_sample: timeline_sample,
            calibrated_sample,
            frame_index,
            timecode,
            subframe_error_samples,
            effective_fps,
            in_frame_lock,
        })
    }
}
