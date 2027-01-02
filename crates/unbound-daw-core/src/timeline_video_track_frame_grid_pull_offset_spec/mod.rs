use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const PULL_DOWN_DENOMINATOR: u64 = 1001;
const MAX_FRAME_SPAN_COUNT: usize = 4096;
const MAX_ABS_LATENCY_MS: i32 = 10_000;
const MAX_ABS_SUBFRAME_TRIM: i32 = 10_000;
const MICROS_PER_SECOND: u128 = 1_000_000;
const MILLIS_PER_SECOND: u128 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VideoFrameRate {
    Fps23_976,
    Fps24,
    Fps25,
    Fps29_97,
    Fps30,
    Fps50,
    Fps59_94,
    Fps60,
}

impl VideoFrameRate {
    pub fn all() -> [VideoFrameRate; 8] {
        [
            VideoFrameRate::Fps23_976,
            VideoFrameRate::Fps24,
            VideoFrameRate::Fps25,
            VideoFrameRate::Fps29_97,
            VideoFrameRate::Fps30,
            VideoFrameRate::Fps50,
            VideoFrameRate::Fps59_94,
            VideoFrameRate::Fps60,
        ]
    }

    pub fn numerator(self) -> u64 {
        match self {
            VideoFrameRate::Fps23_976 => 24_000,
            VideoFrameRate::Fps24 => 24,
            VideoFrameRate::Fps25 => 25,
            VideoFrameRate::Fps29_97 => 30_000,
            VideoFrameRate::Fps30 => 30,
            VideoFrameRate::Fps50 => 50,
            VideoFrameRate::Fps59_94 => 60_000,
            VideoFrameRate::Fps60 => 60,
        }
    }

    pub fn denominator(self) -> u64 {
        match self {
            VideoFrameRate::Fps23_976 | VideoFrameRate::Fps29_97 | VideoFrameRate::Fps59_94 => {
                PULL_DOWN_DENOMINATOR
            }
            VideoFrameRate::Fps24
            | VideoFrameRate::Fps25
            | VideoFrameRate::Fps30
            | VideoFrameRate::Fps50
            | VideoFrameRate::Fps60 => 1,
        }
    }

    pub fn nominal_fps(self) -> u32 {
        match self {
            VideoFrameRate::Fps23_976 | VideoFrameRate::Fps24 => 24,
            VideoFrameRate::Fps25 => 25,
            VideoFrameRate::Fps29_97 | VideoFrameRate::Fps30 => 30,
            VideoFrameRate::Fps50 => 50,
            VideoFrameRate::Fps59_94 | VideoFrameRate::Fps60 => 60,
        }
    }

    pub fn is_pull_down(self) -> bool {
        self.denominator() == PULL_DOWN_DENOMINATOR
    }

    pub fn supports_drop_frame(self) -> bool {
        matches!(self, VideoFrameRate::Fps29_97 | VideoFrameRate::Fps59_94)
    }

    pub fn drop_frames_per_minute(self) -> u64 {
        match self {
            VideoFrameRate::Fps29_97 => 2,
            VideoFrameRate::Fps59_94 => 4,
            _ => 0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            VideoFrameRate::Fps23_976 => "23.976 fps",
            VideoFrameRate::Fps24 => "24 fps",
            VideoFrameRate::Fps25 => "25 fps",
            VideoFrameRate::Fps29_97 => "29.97 fps",
            VideoFrameRate::Fps30 => "30 fps",
            VideoFrameRate::Fps50 => "50 fps",
            VideoFrameRate::Fps59_94 => "59.94 fps",
            VideoFrameRate::Fps60 => "60 fps",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubframeResolution {
    Subframes80,
    Subframes100,
}

impl SubframeResolution {
    pub fn divisor(self) -> u64 {
        match self {
            SubframeResolution::Subframes80 => 80,
            SubframeResolution::Subframes100 => 100,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SubframeResolution::Subframes80 => "1/80 帧",
            SubframeResolution::Subframes100 => "1/100 帧",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VideoSyncError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidHour {
        hours: u8,
    },
    InvalidMinute {
        minutes: u8,
    },
    InvalidSecond {
        seconds: u8,
    },
    InvalidFrame {
        frames: u32,
        nominal_fps: u32,
    },
    InvalidSubframe {
        subframes: u16,
        divisor: u64,
    },
    UnsupportedDropFrame {
        rate_label: &'static str,
    },
    InvalidDropFrameLabel {
        minutes: u8,
        seconds: u8,
        frames: u32,
    },
    AnchorOrderInvalid {
        two_pop_frame: u64,
        ffoa_frame: u64,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    LatencyOutOfRange {
        latency_ms: i32,
    },
    SubframeTrimOutOfRange {
        subframe_trim: i32,
    },
    FrameSpanCountOutOfRange {
        count: usize,
    },
    EmptyCheckpoints,
}

impl fmt::Display for VideoSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VideoSyncError::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "音频采样率无效：{sample_rate_hz} Hz")
            }
            VideoSyncError::InvalidHour { hours } => {
                write!(f, "时间码小时字段越界：{hours}，允许范围为 0 到 23")
            }
            VideoSyncError::InvalidMinute { minutes } => {
                write!(f, "时间码分钟字段越界：{minutes}，允许范围为 0 到 59")
            }
            VideoSyncError::InvalidSecond { seconds } => {
                write!(f, "时间码秒字段越界：{seconds}，允许范围为 0 到 59")
            }
            VideoSyncError::InvalidFrame {
                frames,
                nominal_fps,
            } => {
                write!(
                    f,
                    "时间码帧字段越界：{frames}，当前标称帧率为 {nominal_fps} fps"
                )
            }
            VideoSyncError::InvalidSubframe { subframes, divisor } => {
                write!(
                    f,
                    "子帧字段越界：{subframes}，当前子帧精度为 1/{divisor} 帧"
                )
            }
            VideoSyncError::UnsupportedDropFrame { rate_label } => {
                write!(f, "帧率 {rate_label} 不支持丢帧时间码")
            }
            VideoSyncError::InvalidDropFrameLabel {
                minutes,
                seconds,
                frames,
            } => {
                write!(
                    f,
                    "丢帧时间码存在非法跳帧标签：{:02}:{:02}:{:02}",
                    minutes, seconds, frames
                )
            }
            VideoSyncError::AnchorOrderInvalid {
                two_pop_frame,
                ffoa_frame,
            } => {
                write!(
                    f,
                    "同步锚点顺序无效：2-Pop 帧 {two_pop_frame} 必须早于首帧 {ffoa_frame}"
                )
            }
            VideoSyncError::ArithmeticOverflow { context } => {
                write!(f, "音画同步计算发生整数溢出：{context}")
            }
            VideoSyncError::LatencyOutOfRange { latency_ms } => {
                write!(f, "硬件视频输出延迟补偿越界：{latency_ms} ms")
            }
            VideoSyncError::SubframeTrimOutOfRange { subframe_trim } => {
                write!(f, "子帧微调量越界：{subframe_trim}")
            }
            VideoSyncError::FrameSpanCountOutOfRange { count } => {
                write!(
                    f,
                    "帧边界表请求数量越界：{count}，允许范围为 1 到 {MAX_FRAME_SPAN_COUNT}"
                )
            }
            VideoSyncError::EmptyCheckpoints => {
                write!(f, "音画同步漂移校验点集合不能为空")
            }
        }
    }
}

impl std::error::Error for VideoSyncError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimecodePosition {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u32,
    pub subframes: u16,
    pub drop_frame: bool,
}

impl TimecodePosition {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u32,
        subframes: u16,
        drop_frame: bool,
        rate: VideoFrameRate,
        resolution: SubframeResolution,
    ) -> Result<Self, VideoSyncError> {
        if hours >= 24 {
            return Err(VideoSyncError::InvalidHour { hours });
        }
        if minutes >= 60 {
            return Err(VideoSyncError::InvalidMinute { minutes });
        }
        if seconds >= 60 {
            return Err(VideoSyncError::InvalidSecond { seconds });
        }
        let nominal = rate.nominal_fps();
        if frames >= nominal {
            return Err(VideoSyncError::InvalidFrame {
                frames,
                nominal_fps: nominal,
            });
        }
        let divisor = resolution.divisor();
        if u64::from(subframes) >= divisor {
            return Err(VideoSyncError::InvalidSubframe { subframes, divisor });
        }
        if drop_frame {
            if !rate.supports_drop_frame() {
                return Err(VideoSyncError::UnsupportedDropFrame {
                    rate_label: rate.label(),
                });
            }
            let dropped = rate.drop_frames_per_minute() as u32;
            if seconds == 0 && minutes % 10 != 0 && frames < dropped {
                return Err(VideoSyncError::InvalidDropFrameLabel {
                    minutes,
                    seconds,
                    frames,
                });
            }
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            subframes,
            drop_frame,
        })
    }

    pub fn two_pop(drop_frame: bool) -> Self {
        Self {
            hours: 0,
            minutes: 59,
            seconds: 58,
            frames: 0,
            subframes: 0,
            drop_frame,
        }
    }

    pub fn ffoa(drop_frame: bool) -> Self {
        Self {
            hours: 1,
            minutes: 0,
            seconds: 0,
            frames: 0,
            subframes: 0,
            drop_frame,
        }
    }

    pub fn validate(
        self,
        rate: VideoFrameRate,
        resolution: SubframeResolution,
    ) -> Result<(), VideoSyncError> {
        let _ = Self::new(
            self.hours,
            self.minutes,
            self.seconds,
            self.frames,
            self.subframes,
            self.drop_frame,
            rate,
            resolution,
        )?;
        Ok(())
    }

    pub fn to_total_frames(self, rate: VideoFrameRate) -> Result<u64, VideoSyncError> {
        let resolution = SubframeResolution::Subframes100;
        if self.subframes >= 100 {
            return Err(VideoSyncError::InvalidSubframe {
                subframes: self.subframes,
                divisor: 100,
            });
        }
        self.validate(rate, resolution)?;
        let nominal = u64::from(rate.nominal_fps());
        let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let raw_frames = total_minutes * 60 * nominal
            + u64::from(self.seconds) * nominal
            + u64::from(self.frames);
        if self.drop_frame {
            let dropped_per_min = rate.drop_frames_per_minute();
            let dropped_total = dropped_per_min * (total_minutes - total_minutes / 10);
            raw_frames
                .checked_sub(dropped_total)
                .ok_or(VideoSyncError::ArithmeticOverflow {
                    context: "丢帧总帧数扣减",
                })
        } else {
            Ok(raw_frames)
        }
    }

    pub fn from_total_frames(
        total_frames: u64,
        rate: VideoFrameRate,
        drop_frame: bool,
    ) -> Result<Self, VideoSyncError> {
        if drop_frame && !rate.supports_drop_frame() {
            return Err(VideoSyncError::UnsupportedDropFrame {
                rate_label: rate.label(),
            });
        }
        let nominal = u64::from(rate.nominal_fps());
        let mut adjusted = total_frames;
        if drop_frame {
            let dropped_per_min = rate.drop_frames_per_minute();
            let frames_per_min = nominal * 60 - dropped_per_min;
            let frames_per_10_min = nominal * 600 - dropped_per_min * 9;
            let ten_min_blocks = total_frames / frames_per_10_min;
            let rem_in_10_min = total_frames % frames_per_10_min;
            let extra_minutes = if rem_in_10_min < dropped_per_min {
                0
            } else {
                (rem_in_10_min - dropped_per_min) / frames_per_min
            };
            let dropped_total = dropped_per_min * (9 * ten_min_blocks + extra_minutes);
            adjusted = total_frames.checked_add(dropped_total).ok_or(
                VideoSyncError::ArithmeticOverflow {
                    context: "丢帧时间码还原",
                },
            )?;
        }
        let frames = (adjusted % nominal) as u32;
        let total_seconds = adjusted / nominal;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = (total_minutes / 60) % 24;
        Ok(Self {
            hours: hours as u8,
            minutes,
            seconds,
            frames,
            subframes: 0,
            drop_frame,
        })
    }

    pub fn to_total_subframes(
        self,
        rate: VideoFrameRate,
        resolution: SubframeResolution,
    ) -> Result<u64, VideoSyncError> {
        self.validate(rate, resolution)?;
        let total_frames = self.to_total_frames(rate)?;
        total_frames
            .checked_mul(resolution.divisor())
            .and_then(|v| v.checked_add(u64::from(self.subframes)))
            .ok_or(VideoSyncError::ArithmeticOverflow {
                context: "总子帧数计算",
            })
    }

    pub fn from_total_subframes(
        total_subframes: u64,
        rate: VideoFrameRate,
        resolution: SubframeResolution,
        drop_frame: bool,
    ) -> Result<Self, VideoSyncError> {
        let divisor = resolution.divisor();
        let total_frames = total_subframes / divisor;
        let subframes = (total_subframes % divisor) as u16;
        let mut tc = Self::from_total_frames(total_frames, rate, drop_frame)?;
        tc.subframes = subframes;
        Ok(tc)
    }

    pub fn format_smpte(self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}.{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames, self.subframes
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameSampleSpan {
    pub frame_index: u64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub sample_count: u64,
    pub remainder_numerator: u64,
    pub frame_rate_numerator: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncDriftStatus {
    Aligned,
    WithinTolerance,
    ExceededDrift,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncAnchorSpec {
    pub two_pop: TimecodePosition,
    pub ffoa: TimecodePosition,
    pub target_lead_seconds: u32,
    pub frame_rate: VideoFrameRate,
    pub subframe_resolution: SubframeResolution,
    pub sample_rate_hz: u32,
    pub subframe_trim: i32,
    pub hardware_video_latency_ms: i32,
    pub max_drift_samples: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoSyncReport {
    pub two_pop_frame: u64,
    pub ffoa_frame: u64,
    pub measured_lead_frames: i64,
    pub target_lead_frames: u64,
    pub lead_delta_frames: i64,
    pub two_pop_sample: u64,
    pub ffoa_sample: u64,
    pub subframe_trim_samples: i64,
    pub latency_compensation_samples: i64,
    pub effective_ffoa_sample: i64,
    pub pull_offset_samples: i64,
    pub drift_samples: i64,
    pub drift_microseconds: i64,
    pub status: SyncDriftStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriftCheckpointResult {
    pub frame_index: u64,
    pub target_sample: u64,
    pub observed_sample: i64,
    pub drift_samples: i64,
    pub drift_microseconds: i64,
    pub exceeded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriftAuditSummary {
    pub total_checkpoints: usize,
    pub max_abs_drift_samples: u64,
    pub max_abs_drift_microseconds: u64,
    pub exceeding_frames: BTreeSet<u64>,
    pub checkpoints: BTreeMap<u64, DriftCheckpointResult>,
    pub status: SyncDriftStatus,
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<u128, VideoSyncError> {
    if sample_rate_hz == 0 {
        return Err(VideoSyncError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(u128::from(sample_rate_hz))
}

fn div_round_nearest_u128(numerator: u128, denominator: u128) -> Result<u128, VideoSyncError> {
    let half = denominator / 2;
    numerator
        .checked_add(half)
        .map(|v| v / denominator)
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "四舍五入整除",
        })
}

fn div_round_nearest_i128(numerator: i128, denominator: i128) -> Result<i128, VideoSyncError> {
    let abs_num = numerator.unsigned_abs();
    let abs_den = denominator.unsigned_abs();
    let rounded = div_round_nearest_u128(abs_num, abs_den)?;
    let signed = i128::try_from(rounded).map_err(|_| VideoSyncError::ArithmeticOverflow {
        context: "有符号舍入转换",
    })?;
    if numerator < 0 {
        Ok(-signed)
    } else {
        Ok(signed)
    }
}

fn samples_to_microseconds_signed(
    drift_samples: i64,
    sample_rate_hz: u32,
) -> Result<i64, VideoSyncError> {
    let sr = i128::from(validate_sample_rate(sample_rate_hz)? as u64);
    let num = i128::from(drift_samples)
        .checked_mul(MICROS_PER_SECOND as i128)
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "采样偏移转微秒",
        })?;
    let rounded = div_round_nearest_i128(num, sr)?;
    i64::try_from(rounded).map_err(|_| VideoSyncError::ArithmeticOverflow {
        context: "微秒偏移转换",
    })
}

pub fn frame_to_sample_floor(
    frame_index: u64,
    rate: VideoFrameRate,
    sample_rate_hz: u32,
) -> Result<u64, VideoSyncError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    let num = u128::from(frame_index)
        .checked_mul(sr)
        .and_then(|v| v.checked_mul(u128::from(rate.denominator())))
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "帧转采样点向下取整",
        })?;
    let val = num / u128::from(rate.numerator());
    u64::try_from(val).map_err(|_| VideoSyncError::ArithmeticOverflow {
        context: "采样索引越界",
    })
}

pub fn frame_to_sample_ceil(
    frame_index: u64,
    rate: VideoFrameRate,
    sample_rate_hz: u32,
) -> Result<u64, VideoSyncError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    let num = u128::from(frame_index)
        .checked_mul(sr)
        .and_then(|v| v.checked_mul(u128::from(rate.denominator())))
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "帧转采样点向上取整",
        })?;
    let den = u128::from(rate.numerator());
    let val = num.div_ceil(den);
    u64::try_from(val).map_err(|_| VideoSyncError::ArithmeticOverflow {
        context: "采样索引越界",
    })
}

pub fn frame_to_sample_nearest(
    frame_index: u64,
    rate: VideoFrameRate,
    sample_rate_hz: u32,
) -> Result<u64, VideoSyncError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    let num = u128::from(frame_index)
        .checked_mul(sr)
        .and_then(|v| v.checked_mul(u128::from(rate.denominator())))
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "帧转采样点四舍五入",
        })?;
    let val = div_round_nearest_u128(num, u128::from(rate.numerator()))?;
    u64::try_from(val).map_err(|_| VideoSyncError::ArithmeticOverflow {
        context: "采样索引越界",
    })
}

pub fn subframe_to_sample_nearest(
    total_subframes: u64,
    rate: VideoFrameRate,
    resolution: SubframeResolution,
    sample_rate_hz: u32,
) -> Result<u64, VideoSyncError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    let num = u128::from(total_subframes)
        .checked_mul(sr)
        .and_then(|v| v.checked_mul(u128::from(rate.denominator())))
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "子帧转采样点",
        })?;
    let den = u128::from(rate.numerator())
        .checked_mul(u128::from(resolution.divisor()))
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "子帧分母计算",
        })?;
    let val = div_round_nearest_u128(num, den)?;
    u64::try_from(val).map_err(|_| VideoSyncError::ArithmeticOverflow {
        context: "子帧采样索引越界",
    })
}

pub fn subframe_delta_to_samples(
    subframe_delta: i32,
    rate: VideoFrameRate,
    resolution: SubframeResolution,
    sample_rate_hz: u32,
) -> Result<i64, VideoSyncError> {
    if subframe_delta.unsigned_abs() > MAX_ABS_SUBFRAME_TRIM as u32 {
        return Err(VideoSyncError::SubframeTrimOutOfRange {
            subframe_trim: subframe_delta,
        });
    }
    let sr = i128::from(validate_sample_rate(sample_rate_hz)? as u64);
    let num = i128::from(subframe_delta)
        .checked_mul(sr)
        .and_then(|v| v.checked_mul(i128::from(rate.denominator())))
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "子帧微调量转采样",
        })?;
    let den = i128::from(rate.numerator())
        .checked_mul(i128::from(resolution.divisor()))
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "子帧微调分母",
        })?;
    let val = div_round_nearest_i128(num, den)?;
    i64::try_from(val).map_err(|_| VideoSyncError::ArithmeticOverflow {
        context: "微调采样越界",
    })
}

pub fn latency_ms_to_samples(latency_ms: i32, sample_rate_hz: u32) -> Result<i64, VideoSyncError> {
    if latency_ms.unsigned_abs() > MAX_ABS_LATENCY_MS as u32 {
        return Err(VideoSyncError::LatencyOutOfRange { latency_ms });
    }
    let sr = i128::from(validate_sample_rate(sample_rate_hz)? as u64);
    let num = i128::from(latency_ms)
        .checked_mul(sr)
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "硬件延迟转采样",
        })?;
    let val = div_round_nearest_i128(num, MILLIS_PER_SECOND as i128)?;
    i64::try_from(val).map_err(|_| VideoSyncError::ArithmeticOverflow {
        context: "延迟采样越界",
    })
}

pub fn sample_to_frame_floor(
    sample_index: u64,
    rate: VideoFrameRate,
    sample_rate_hz: u32,
) -> Result<u64, VideoSyncError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    let num = u128::from(sample_index)
        .checked_mul(u128::from(rate.numerator()))
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "采样点转帧索引",
        })?;
    let den = sr.checked_mul(u128::from(rate.denominator())).ok_or(
        VideoSyncError::ArithmeticOverflow {
            context: "采样率分母乘积",
        },
    )?;
    let val = num / den;
    u64::try_from(val).map_err(|_| VideoSyncError::ArithmeticOverflow {
        context: "帧索引越界",
    })
}

pub fn sample_to_subframe_position(
    sample_index: u64,
    rate: VideoFrameRate,
    resolution: SubframeResolution,
    sample_rate_hz: u32,
    drop_frame: bool,
) -> Result<TimecodePosition, VideoSyncError> {
    if drop_frame && !rate.supports_drop_frame() {
        return Err(VideoSyncError::UnsupportedDropFrame {
            rate_label: rate.label(),
        });
    }
    let sr = validate_sample_rate(sample_rate_hz)?;
    let num = u128::from(sample_index)
        .checked_mul(u128::from(rate.numerator()))
        .and_then(|v| v.checked_mul(u128::from(resolution.divisor())))
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "采样点转子帧时间码",
        })?;
    let den = sr.checked_mul(u128::from(rate.denominator())).ok_or(
        VideoSyncError::ArithmeticOverflow {
            context: "采样率子帧分母",
        },
    )?;
    let total_subframes =
        u64::try_from(num / den).map_err(|_| VideoSyncError::ArithmeticOverflow {
            context: "总子帧索引越界",
        })?;
    TimecodePosition::from_total_subframes(total_subframes, rate, resolution, drop_frame)
}

pub fn frame_boundary_span(
    frame_index: u64,
    rate: VideoFrameRate,
    sample_rate_hz: u32,
) -> Result<FrameSampleSpan, VideoSyncError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    let rate_num = u128::from(rate.numerator());
    let rate_den = u128::from(rate.denominator());
    let start_num = u128::from(frame_index)
        .checked_mul(sr)
        .and_then(|v| v.checked_mul(rate_den))
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "帧起始采样计算",
        })?;
    let next_frame = frame_index
        .checked_add(1)
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "下一帧索引递增",
        })?;
    let end_num = u128::from(next_frame)
        .checked_mul(sr)
        .and_then(|v| v.checked_mul(rate_den))
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "帧结束采样计算",
        })?;
    let start_sample =
        u64::try_from(start_num / rate_num).map_err(|_| VideoSyncError::ArithmeticOverflow {
            context: "起始采样越界",
        })?;
    let end_sample =
        u64::try_from(end_num / rate_num).map_err(|_| VideoSyncError::ArithmeticOverflow {
            context: "结束采样越界",
        })?;
    let remainder = (start_num % rate_num) as u64;
    Ok(FrameSampleSpan {
        frame_index,
        start_sample,
        end_sample,
        sample_count: end_sample.saturating_sub(start_sample),
        remainder_numerator: remainder,
        frame_rate_numerator: rate.numerator(),
    })
}

pub fn build_frame_boundary_table(
    start_frame: u64,
    frame_count: usize,
    rate: VideoFrameRate,
    sample_rate_hz: u32,
) -> Result<BTreeMap<u64, FrameSampleSpan>, VideoSyncError> {
    if frame_count == 0 || frame_count > MAX_FRAME_SPAN_COUNT {
        return Err(VideoSyncError::FrameSpanCountOutOfRange { count: frame_count });
    }
    let _ = validate_sample_rate(sample_rate_hz)?;
    let mut table = BTreeMap::new();
    for offset in 0..frame_count {
        let frame_index =
            start_frame
                .checked_add(offset as u64)
                .ok_or(VideoSyncError::ArithmeticOverflow {
                    context: "帧边界表索引递增",
                })?;
        let span = frame_boundary_span(frame_index, rate, sample_rate_hz)?;
        table.insert(frame_index, span);
    }
    Ok(table)
}

pub fn validate_sync_anchor(spec: &SyncAnchorSpec) -> Result<VideoSyncReport, VideoSyncError> {
    let _ = validate_sample_rate(spec.sample_rate_hz)?;
    spec.two_pop
        .validate(spec.frame_rate, spec.subframe_resolution)?;
    spec.ffoa
        .validate(spec.frame_rate, spec.subframe_resolution)?;

    let two_pop_frame = spec.two_pop.to_total_frames(spec.frame_rate)?;
    let ffoa_frame = spec.ffoa.to_total_frames(spec.frame_rate)?;
    if two_pop_frame >= ffoa_frame {
        return Err(VideoSyncError::AnchorOrderInvalid {
            two_pop_frame,
            ffoa_frame,
        });
    }

    let two_pop_subframes = spec
        .two_pop
        .to_total_subframes(spec.frame_rate, spec.subframe_resolution)?;
    let ffoa_subframes = spec
        .ffoa
        .to_total_subframes(spec.frame_rate, spec.subframe_resolution)?;

    let two_pop_sample = subframe_to_sample_nearest(
        two_pop_subframes,
        spec.frame_rate,
        spec.subframe_resolution,
        spec.sample_rate_hz,
    )?;
    let ffoa_sample = subframe_to_sample_nearest(
        ffoa_subframes,
        spec.frame_rate,
        spec.subframe_resolution,
        spec.sample_rate_hz,
    )?;

    let target_lead_frames = u64::from(spec.target_lead_seconds)
        .checked_mul(u64::from(spec.frame_rate.nominal_fps()))
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "目标前置导片帧数",
        })?;
    let measured_lead_frames = i64::try_from(ffoa_frame - two_pop_frame).map_err(|_| {
        VideoSyncError::ArithmeticOverflow {
            context: "实测前置帧差",
        }
    })?;
    let lead_delta_frames = measured_lead_frames
        .checked_sub(i64::try_from(target_lead_frames).map_err(|_| {
            VideoSyncError::ArithmeticOverflow {
                context: "目标前置帧差",
            }
        })?)
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "导片帧差计算",
        })?;

    let target_ffoa_from_two_pop = two_pop_frame.checked_add(target_lead_frames).ok_or(
        VideoSyncError::ArithmeticOverflow {
            context: "由 2-Pop 推导首帧",
        },
    )?;
    let target_ffoa_sample = frame_to_sample_nearest(
        target_ffoa_from_two_pop,
        spec.frame_rate,
        spec.sample_rate_hz,
    )?;

    let subframe_trim_samples = subframe_delta_to_samples(
        spec.subframe_trim,
        spec.frame_rate,
        spec.subframe_resolution,
        spec.sample_rate_hz,
    )?;
    let latency_compensation_samples =
        latency_ms_to_samples(spec.hardware_video_latency_ms, spec.sample_rate_hz)?;

    let pull_offset_samples = subframe_trim_samples
        .checked_add(latency_compensation_samples)
        .ok_or(VideoSyncError::ArithmeticOverflow {
            context: "总拉取偏移量",
        })?;

    let ffoa_sample_i64 =
        i64::try_from(ffoa_sample).map_err(|_| VideoSyncError::ArithmeticOverflow {
            context: "首帧采样点转有符号",
        })?;
    let effective_ffoa_sample = ffoa_sample_i64.checked_add(pull_offset_samples).ok_or(
        VideoSyncError::ArithmeticOverflow {
            context: "补偿后首帧采样点",
        },
    )?;

    let target_ffoa_i64 =
        i64::try_from(target_ffoa_sample).map_err(|_| VideoSyncError::ArithmeticOverflow {
            context: "目标首帧采样点转有符号",
        })?;
    let drift_samples =
        ffoa_sample_i64
            .checked_sub(target_ffoa_i64)
            .ok_or(VideoSyncError::ArithmeticOverflow {
                context: "基础同步漂移计算",
            })?;
    let drift_microseconds = samples_to_microseconds_signed(drift_samples, spec.sample_rate_hz)?;

    let abs_drift = drift_samples.unsigned_abs();
    let status = if abs_drift == 0 {
        SyncDriftStatus::Aligned
    } else if abs_drift <= spec.max_drift_samples {
        SyncDriftStatus::WithinTolerance
    } else {
        SyncDriftStatus::ExceededDrift
    };

    Ok(VideoSyncReport {
        two_pop_frame,
        ffoa_frame,
        measured_lead_frames,
        target_lead_frames,
        lead_delta_frames,
        two_pop_sample,
        ffoa_sample,
        subframe_trim_samples,
        latency_compensation_samples,
        effective_ffoa_sample,
        pull_offset_samples,
        drift_samples,
        drift_microseconds,
        status,
    })
}

pub fn evaluate_drift_checkpoints(
    observed_samples: &BTreeMap<u64, i64>,
    rate: VideoFrameRate,
    sample_rate_hz: u32,
    max_drift_samples: u64,
) -> Result<DriftAuditSummary, VideoSyncError> {
    if observed_samples.is_empty() {
        return Err(VideoSyncError::EmptyCheckpoints);
    }
    let _ = validate_sample_rate(sample_rate_hz)?;
    let mut checkpoints = BTreeMap::new();
    let mut exceeding_frames = BTreeSet::new();
    let mut max_abs_drift_samples = 0u64;
    let mut max_abs_drift_microseconds = 0u64;

    for (&frame_index, &observed_sample) in observed_samples {
        let target_sample = frame_to_sample_nearest(frame_index, rate, sample_rate_hz)?;
        let target_i64 =
            i64::try_from(target_sample).map_err(|_| VideoSyncError::ArithmeticOverflow {
                context: "校验点目标采样点越界",
            })?;
        let drift_samples =
            observed_sample
                .checked_sub(target_i64)
                .ok_or(VideoSyncError::ArithmeticOverflow {
                    context: "校验点漂移计算",
                })?;
        let drift_microseconds = samples_to_microseconds_signed(drift_samples, sample_rate_hz)?;
        let abs_samples = drift_samples.unsigned_abs();
        let abs_micros = drift_microseconds.unsigned_abs();
        let exceeded = abs_samples > max_drift_samples;
        if abs_samples > max_abs_drift_samples {
            max_abs_drift_samples = abs_samples;
        }
        if abs_micros > max_abs_drift_microseconds {
            max_abs_drift_microseconds = abs_micros;
        }
        if exceeded {
            exceeding_frames.insert(frame_index);
        }
        checkpoints.insert(
            frame_index,
            DriftCheckpointResult {
                frame_index,
                target_sample,
                observed_sample,
                drift_samples,
                drift_microseconds,
                exceeded,
            },
        );
    }

    let status = if max_abs_drift_samples == 0 {
        SyncDriftStatus::Aligned
    } else if exceeding_frames.is_empty() {
        SyncDriftStatus::WithinTolerance
    } else {
        SyncDriftStatus::ExceededDrift
    };

    Ok(DriftAuditSummary {
        total_checkpoints: observed_samples.len(),
        max_abs_drift_samples,
        max_abs_drift_microseconds,
        exceeding_frames,
        checkpoints,
        status,
    })
}

#[cfg(test)]
mod tests;
