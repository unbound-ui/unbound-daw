use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

const SUBFRAMES_PER_FRAME: u64 = 80;
const MICROSECONDS_PER_SECOND: u128 = 1_000_000;
const MICROSECONDS_PER_MINUTE: u128 = 60_000_000;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 400_000;
const MAX_HOURS: u8 = 23;
const SECONDS_PER_MINUTE: u64 = 60;
const MINUTES_PER_HOUR: u64 = 60;
const HOURS_PER_DAY: u64 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmpteFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997NonDrop,
    Fps2997DropFrame,
    Fps30,
    Fps50,
    Fps5994NonDrop,
    Fps5994DropFrame,
    Fps60,
}

impl SmpteFrameRate {
    pub fn all() -> [Self; 10] {
        [
            Self::Fps23976,
            Self::Fps24,
            Self::Fps25,
            Self::Fps2997NonDrop,
            Self::Fps2997DropFrame,
            Self::Fps30,
            Self::Fps50,
            Self::Fps5994NonDrop,
            Self::Fps5994DropFrame,
            Self::Fps60,
        ]
    }

    pub fn rational_fps(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997NonDrop | Self::Fps2997DropFrame => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994NonDrop | Self::Fps5994DropFrame => (60_000, 1_001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997NonDrop | Self::Fps2997DropFrame | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994NonDrop | Self::Fps5994DropFrame | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997DropFrame | Self::Fps5994DropFrame)
    }

    pub fn drop_frames_per_minute(self) -> u32 {
        match self {
            Self::Fps2997DropFrame => 2,
            Self::Fps5994DropFrame => 4,
            _ => 0,
        }
    }

    pub fn frames_per_day(self) -> u64 {
        let nominal = u64::from(self.nominal_fps());
        let drop = u64::from(self.drop_frames_per_minute());
        let frames_per_ten_minutes = nominal * SECONDS_PER_MINUTE * 10 - drop * 9;
        frames_per_ten_minutes * 6 * HOURS_PER_DAY
    }

    pub fn frame_duration_us(self) -> f64 {
        let (num, den) = self.rational_fps();
        (MICROSECONDS_PER_SECOND as f64) * (den as f64) / (num as f64)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976 帧/秒（非丢帧）",
            Self::Fps24 => "24 帧/秒（非丢帧）",
            Self::Fps25 => "25 帧/秒（非丢帧）",
            Self::Fps2997NonDrop => "29.97 帧/秒（非丢帧）",
            Self::Fps2997DropFrame => "29.97 帧/秒（丢帧）",
            Self::Fps30 => "30 帧/秒（非丢帧）",
            Self::Fps50 => "50 帧/秒（非丢帧）",
            Self::Fps5994NonDrop => "59.94 帧/秒（非丢帧）",
            Self::Fps5994DropFrame => "59.94 帧/秒（丢帧）",
            Self::Fps60 => "60 帧/秒（非丢帧）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrameRoundingMode {
    NearestFrame,
    FloorFrame,
    CeilFrame,
    NearestQuarterFrame,
    ExactSubframe,
}

impl FrameRoundingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NearestFrame => "最近整帧",
            Self::FloorFrame => "向下整帧",
            Self::CeilFrame => "向上整帧",
            Self::NearestQuarterFrame => "四分之一帧",
            Self::ExactSubframe => "精确子帧",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PullDownMode {
    None,
    PullUp01Percent,
    PullDown01Percent,
}

impl PullDownMode {
    pub fn rational_factor(self) -> (u128, u128) {
        match self {
            Self::None => (1, 1),
            Self::PullUp01Percent => (1_001, 1_000),
            Self::PullDown01Percent => (1_000, 1_001),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无下拉",
            Self::PullUp01Percent => "上拉 +0.1%",
            Self::PullDown01Percent => "下拉 -0.1%",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VideoSmpteSpecError {
    InvalidTimecodeComponent {
        field_zh: &'static str,
        value: u8,
        max_allowed: u8,
    },
    InvalidDropFrameTimecode {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    TimecodeDayOverflow {
        total_frames: u64,
        max_frames: u64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidPpqn {
        ppqn: u32,
    },
    InvalidMeterSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidBpmMilli {
        bpm_milli: u32,
    },
    MissingZeroTickTempoPoint,
    EmptyHitpointLabel {
        hitpoint_id: u64,
    },
    DuplicateHitpointId {
        hitpoint_id: u64,
    },
    HitpointNotFound {
        hitpoint_id: u64,
    },
    InvalidSnapWindow {
        subframes: u16,
    },
    NonMonotonicAlignmentTarget {
        detail_zh: String,
    },
    NoFeasibleTempoWarp {
        required_bpm_milli: u32,
        min_bpm_milli: u32,
        max_bpm_milli: u32,
    },
    ArithmeticOverflow {
        context_zh: &'static str,
    },
}

impl fmt::Display for VideoSmpteSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimecodeComponent {
                field_zh,
                value,
                max_allowed,
            } => write!(
                f,
                "时间码字段“{field_zh}”数值越界：{value}（允许上限：{max_allowed}）"
            ),
            Self::InvalidDropFrameTimecode {
                hours,
                minutes,
                seconds,
                frames,
            } => write!(
                f,
                "丢帧时间码非法：{hours:02}:{minutes:02}:{seconds:02};{frames:02} 处于被跳过帧位"
            ),
            Self::TimecodeDayOverflow {
                total_frames,
                max_frames,
            } => write!(
                f,
                "总帧数 {total_frames} 超出 24 小时时间码上限（最大帧号：{max_frames}）"
            ),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "不支持的音频采样率：{sample_rate_hz} 赫兹")
            }
            Self::InvalidPpqn { ppqn } => {
                write!(f, "无效的每四分音符刻度数：{ppqn}")
            }
            Self::InvalidMeterSignature {
                numerator,
                denominator,
            } => write!(f, "无效的拍号设置：{numerator}/{denominator}"),
            Self::InvalidBpmMilli { bpm_milli } => {
                write!(
                    f,
                    "速度数值超出允许范围：{bpm_milli} 毫拍/分（允许范围：{MIN_BPM_MILLI} 至 {MAX_BPM_MILLI}）"
                )
            }
            Self::MissingZeroTickTempoPoint => {
                write!(f, "速度图缺少零时刻基准速度点")
            }
            Self::EmptyHitpointLabel { hitpoint_id } => {
                write!(f, "击打点编号 {hitpoint_id} 的名称不能为空")
            }
            Self::DuplicateHitpointId { hitpoint_id } => {
                write!(f, "击打点编号重复：{hitpoint_id}")
            }
            Self::HitpointNotFound { hitpoint_id } => {
                write!(f, "找不到指定的击打点编号：{hitpoint_id}")
            }
            Self::InvalidSnapWindow { subframes } => {
                write!(f, "吸附窗口子帧数无效：{subframes}（必须大于零）")
            }
            Self::NonMonotonicAlignmentTarget { detail_zh } => {
                write!(f, "对帧目标顺序非法：{detail_zh}")
            }
            Self::NoFeasibleTempoWarp {
                required_bpm_milli,
                min_bpm_milli,
                max_bpm_milli,
            } => write!(
                f,
                "无法满足变拍对帧速度约束：目标所需速度 {required_bpm_milli} 毫拍/分，允许区间 [{min_bpm_milli}, {max_bpm_milli}]"
            ),
            Self::ArithmeticOverflow { context_zh } => {
                write!(f, "时间换算发生算术溢出：{context_zh}")
            }
        }
    }
}

impl std::error::Error for VideoSmpteSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub subframes: u8,
    pub frame_rate: SmpteFrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        subframes: u8,
        frame_rate: SmpteFrameRate,
    ) -> Result<Self, VideoSmpteSpecError> {
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            subframes,
            frame_rate,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn validate(&self) -> Result<(), VideoSmpteSpecError> {
        if self.hours > MAX_HOURS {
            return Err(VideoSmpteSpecError::InvalidTimecodeComponent {
                field_zh: "小时",
                value: self.hours,
                max_allowed: MAX_HOURS,
            });
        }
        if self.minutes >= 60 {
            return Err(VideoSmpteSpecError::InvalidTimecodeComponent {
                field_zh: "分钟",
                value: self.minutes,
                max_allowed: 59,
            });
        }
        if self.seconds >= 60 {
            return Err(VideoSmpteSpecError::InvalidTimecodeComponent {
                field_zh: "秒",
                value: self.seconds,
                max_allowed: 59,
            });
        }
        let max_frame = (self.frame_rate.nominal_fps().saturating_sub(1)) as u8;
        if self.frames > max_frame {
            return Err(VideoSmpteSpecError::InvalidTimecodeComponent {
                field_zh: "帧",
                value: self.frames,
                max_allowed: max_frame,
            });
        }
        let max_subframe = (SUBFRAMES_PER_FRAME - 1) as u8;
        if self.subframes > max_subframe {
            return Err(VideoSmpteSpecError::InvalidTimecodeComponent {
                field_zh: "子帧",
                value: self.subframes,
                max_allowed: max_subframe,
            });
        }
        let drop = self.frame_rate.drop_frames_per_minute() as u8;
        if drop > 0 && self.seconds == 0 && self.minutes % 10 != 0 && self.frames < drop {
            return Err(VideoSmpteSpecError::InvalidDropFrameTimecode {
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            });
        }
        Ok(())
    }

    pub fn to_total_frames(&self) -> Result<u64, VideoSmpteSpecError> {
        self.validate()?;
        let nominal = u64::from(self.frame_rate.nominal_fps());
        let total_minutes = u64::from(self.hours) * MINUTES_PER_HOUR + u64::from(self.minutes);
        let raw_frames = ((total_minutes * SECONDS_PER_MINUTE) + u64::from(self.seconds)) * nominal
            + u64::from(self.frames);
        let drop = u64::from(self.frame_rate.drop_frames_per_minute());
        if drop == 0 {
            return Ok(raw_frames);
        }
        let dropped = drop * (total_minutes - (total_minutes / 10));
        Ok(raw_frames - dropped)
    }

    pub fn from_total_frames(
        total_frames: u64,
        subframes: u8,
        frame_rate: SmpteFrameRate,
    ) -> Result<Self, VideoSmpteSpecError> {
        let max_subframe = (SUBFRAMES_PER_FRAME - 1) as u8;
        if subframes > max_subframe {
            return Err(VideoSmpteSpecError::InvalidTimecodeComponent {
                field_zh: "子帧",
                value: subframes,
                max_allowed: max_subframe,
            });
        }
        let day_frames = frame_rate.frames_per_day();
        if total_frames >= day_frames {
            return Err(VideoSmpteSpecError::TimecodeDayOverflow {
                total_frames,
                max_frames: day_frames - 1,
            });
        }
        let nominal = u64::from(frame_rate.nominal_fps());
        let drop = u64::from(frame_rate.drop_frames_per_minute());
        let display_frames = if drop == 0 {
            total_frames
        } else {
            let frames_per_ten_min = nominal * SECONDS_PER_MINUTE * 10 - drop * 9;
            let frames_per_drop_min = nominal * SECONDS_PER_MINUTE - drop;
            let ten_min_blocks = total_frames / frames_per_ten_min;
            let rem = total_frames % frames_per_ten_min;
            let extra_drop_minutes = if rem < drop {
                0
            } else {
                (rem - drop) / frames_per_drop_min
            };
            total_frames + drop * 9 * ten_min_blocks + drop * extra_drop_minutes
        };

        let frames = (display_frames % nominal) as u8;
        let total_seconds = display_frames / nominal;
        let seconds = (total_seconds % SECONDS_PER_MINUTE) as u8;
        let total_minutes = total_seconds / SECONDS_PER_MINUTE;
        let minutes = (total_minutes % MINUTES_PER_HOUR) as u8;
        let hours = (total_minutes / MINUTES_PER_HOUR) as u8;
        Self::new(hours, minutes, seconds, frames, subframes, frame_rate)
    }

    pub fn to_microseconds(&self) -> Result<u64, VideoSmpteSpecError> {
        let total_frames = self.to_total_frames()?;
        frames_and_subframes_to_us(total_frames, self.subframes, self.frame_rate)
    }

    pub fn from_microseconds(
        us: u64,
        frame_rate: SmpteFrameRate,
        rounding: FrameRoundingMode,
    ) -> Result<Self, VideoSmpteSpecError> {
        let (total_frames, subframes) = us_to_frames_and_subframes(us, frame_rate, rounding)?;
        Self::from_total_frames(total_frames, subframes, frame_rate)
    }

    pub fn format_smpte(&self) -> String {
        let sep = if self.frame_rate.is_drop_frame() {
            ';'
        } else {
            ':'
        };
        format!(
            "{:02}:{:02}:{:02}{}{:02}.{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames, self.subframes
        )
    }
}

fn frames_and_subframes_to_us(
    total_frames: u64,
    subframes: u8,
    frame_rate: SmpteFrameRate,
) -> Result<u64, VideoSmpteSpecError> {
    let (fps_num, fps_den) = frame_rate.rational_fps();
    let total_subframes = u128::from(total_frames)
        .checked_mul(u128::from(SUBFRAMES_PER_FRAME))
        .and_then(|v| v.checked_add(u128::from(subframes)))
        .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "总子帧计数",
        })?;
    let numerator = total_subframes
        .checked_mul(MICROSECONDS_PER_SECOND)
        .and_then(|v| v.checked_mul(u128::from(fps_den)))
        .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "子帧转微秒分子",
        })?;
    let denominator = u128::from(fps_num) * u128::from(SUBFRAMES_PER_FRAME);
    let rounded = (numerator + denominator / 2) / denominator;
    u64::try_from(rounded).map_err(|_| VideoSmpteSpecError::ArithmeticOverflow {
        context_zh: "微秒结果转 64 位整数",
    })
}

fn us_to_frames_and_subframes(
    us: u64,
    frame_rate: SmpteFrameRate,
    rounding: FrameRoundingMode,
) -> Result<(u64, u8), VideoSmpteSpecError> {
    let (fps_num, fps_den) = frame_rate.rational_fps();
    let scaled_num = u128::from(us)
        .checked_mul(u128::from(fps_num))
        .and_then(|v| v.checked_mul(u128::from(SUBFRAMES_PER_FRAME)))
        .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "微秒转子帧分子",
        })?;
    let scaled_den = MICROSECONDS_PER_SECOND
        .checked_mul(u128::from(fps_den))
        .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "微秒转子帧分母",
        })?;

    let raw_subframes = match rounding {
        FrameRoundingMode::ExactSubframe => (scaled_num + scaled_den / 2) / scaled_den,
        FrameRoundingMode::NearestFrame => {
            let exact = (scaled_num + scaled_den / 2) / scaled_den;
            let sf_per_frame = u128::from(SUBFRAMES_PER_FRAME);
            ((exact + sf_per_frame / 2) / sf_per_frame) * sf_per_frame
        }
        FrameRoundingMode::FloorFrame => {
            let exact = scaled_num / scaled_den;
            let sf_per_frame = u128::from(SUBFRAMES_PER_FRAME);
            (exact / sf_per_frame) * sf_per_frame
        }
        FrameRoundingMode::CeilFrame => {
            let exact = (scaled_num + scaled_den - 1) / scaled_den;
            let sf_per_frame = u128::from(SUBFRAMES_PER_FRAME);
            exact.div_ceil(sf_per_frame) * sf_per_frame
        }
        FrameRoundingMode::NearestQuarterFrame => {
            let exact = (scaled_num + scaled_den / 2) / scaled_den;
            let quarter = u128::from(SUBFRAMES_PER_FRAME / 4);
            ((exact + quarter / 2) / quarter) * quarter
        }
    };

    let sf_per_frame = u128::from(SUBFRAMES_PER_FRAME);
    let total_frames = u64::try_from(raw_subframes / sf_per_frame).map_err(|_| {
        VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "总帧号转 64 位整数",
        }
    })?;
    let subframes = (raw_subframes % sf_per_frame) as u8;
    Ok((total_frames, subframes))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoSyncConfig {
    pub frame_rate: SmpteFrameRate,
    pub project_start_offset_frames: u64,
    pub sample_rate_hz: u32,
    pub ppqn: u32,
    pub pull_mode: PullDownMode,
}

impl VideoSyncConfig {
    pub fn new(
        frame_rate: SmpteFrameRate,
        project_start_offset_frames: u64,
        sample_rate_hz: u32,
        ppqn: u32,
        pull_mode: PullDownMode,
    ) -> Result<Self, VideoSmpteSpecError> {
        let cfg = Self {
            frame_rate,
            project_start_offset_frames,
            sample_rate_hz,
            ppqn,
            pull_mode,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), VideoSmpteSpecError> {
        if !matches!(
            self.sample_rate_hz,
            44_100 | 48_000 | 88_200 | 96_000 | 192_000
        ) {
            return Err(VideoSmpteSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.ppqn == 0 || self.ppqn > 15_360 {
            return Err(VideoSmpteSpecError::InvalidPpqn { ppqn: self.ppqn });
        }
        let day_frames = self.frame_rate.frames_per_day();
        if self.project_start_offset_frames >= day_frames {
            return Err(VideoSmpteSpecError::TimecodeDayOverflow {
                total_frames: self.project_start_offset_frames,
                max_frames: day_frames - 1,
            });
        }
        Ok(())
    }

    pub fn samples_to_microseconds(&self, samples: u64) -> Result<u64, VideoSmpteSpecError> {
        self.validate()?;
        let (pull_num, pull_den) = self.pull_mode.rational_factor();
        let numerator = u128::from(samples)
            .checked_mul(MICROSECONDS_PER_SECOND)
            .and_then(|v| v.checked_mul(pull_den))
            .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
                context_zh: "采样转微秒分子",
            })?;
        let denominator = u128::from(self.sample_rate_hz) * pull_num;
        let rounded = (numerator + denominator / 2) / denominator;
        u64::try_from(rounded).map_err(|_| VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "采样转微秒结果",
        })
    }

    pub fn microseconds_to_samples(&self, us: u64) -> Result<u64, VideoSmpteSpecError> {
        self.validate()?;
        let (pull_num, pull_den) = self.pull_mode.rational_factor();
        let numerator = u128::from(us)
            .checked_mul(u128::from(self.sample_rate_hz))
            .and_then(|v| v.checked_mul(pull_num))
            .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
                context_zh: "微秒转采样分子",
            })?;
        let denominator = MICROSECONDS_PER_SECOND * pull_den;
        let rounded = (numerator + denominator / 2) / denominator;
        u64::try_from(rounded).map_err(|_| VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "微秒转采样结果",
        })
    }

    pub fn timeline_us_to_timecode(
        &self,
        timeline_us: u64,
        rounding: FrameRoundingMode,
    ) -> Result<SmpteTimecode, VideoSmpteSpecError> {
        self.validate()?;
        let (rel_frames, subframes) =
            us_to_frames_and_subframes(timeline_us, self.frame_rate, rounding)?;
        let abs_frames = self
            .project_start_offset_frames
            .checked_add(rel_frames)
            .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
                context_zh: "叠加工程起始时间码偏置",
            })?;
        SmpteTimecode::from_total_frames(abs_frames, subframes, self.frame_rate)
    }

    pub fn timecode_to_timeline_us(&self, tc: &SmpteTimecode) -> Result<u64, VideoSmpteSpecError> {
        self.validate()?;
        let abs_frames = tc.to_total_frames()?;
        let rel_frames = abs_frames
            .checked_sub(self.project_start_offset_frames)
            .ok_or(VideoSmpteSpecError::NonMonotonicAlignmentTarget {
                detail_zh: "时间码早于工程起始时间码偏置".to_owned(),
            })?;
        frames_and_subframes_to_us(rel_frames, tc.subframes, tc.frame_rate)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HitpointPriority {
    Critical,
    Accent,
    Subtle,
}

impl HitpointPriority {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Critical => "关键硬切",
            Self::Accent => "情绪重音",
            Self::Subtle => "柔和过渡",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitpointMarker {
    pub id: u64,
    pub label_zh: String,
    pub raw_us: u64,
    pub priority: HitpointPriority,
    pub smpte_locked: bool,
    pub tolerance_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HitpointSnapPolicy {
    pub rounding_mode: FrameRoundingMode,
    pub snap_window_subframes: u16,
    pub enforce_strict_frame_for_critical: bool,
}

impl HitpointSnapPolicy {
    pub fn validate(&self) -> Result<(), VideoSmpteSpecError> {
        if self.snap_window_subframes == 0 {
            return Err(VideoSmpteSpecError::InvalidSnapWindow {
                subframes: self.snap_window_subframes,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitpointSnapResult {
    pub hitpoint_id: u64,
    pub label_zh: String,
    pub original_us: u64,
    pub snapped_us: u64,
    pub snapped_timecode: SmpteTimecode,
    pub delta_us: i64,
    pub snapped_to_frame_grid: bool,
    pub within_tolerance: bool,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmpteLockShiftRecord {
    pub hitpoint_id: u64,
    pub physical_us: u64,
    pub timecode: SmpteTimecode,
    pub old_tick: u64,
    pub new_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HitpointRegistry {
    markers: BTreeMap<u64, HitpointMarker>,
}

impl HitpointRegistry {
    pub fn new() -> Self {
        Self {
            markers: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, marker: HitpointMarker) -> Result<(), VideoSmpteSpecError> {
        if marker.label_zh.trim().is_empty() {
            return Err(VideoSmpteSpecError::EmptyHitpointLabel {
                hitpoint_id: marker.id,
            });
        }
        if self.markers.contains_key(&marker.id) {
            return Err(VideoSmpteSpecError::DuplicateHitpointId {
                hitpoint_id: marker.id,
            });
        }
        self.markers.insert(marker.id, marker);
        Ok(())
    }

    pub fn remove(&mut self, hitpoint_id: u64) -> Result<HitpointMarker, VideoSmpteSpecError> {
        self.markers
            .remove(&hitpoint_id)
            .ok_or(VideoSmpteSpecError::HitpointNotFound { hitpoint_id })
    }

    pub fn get(&self, hitpoint_id: u64) -> Option<&HitpointMarker> {
        self.markers.get(&hitpoint_id)
    }

    pub fn len(&self) -> usize {
        self.markers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.markers.is_empty()
    }

    pub fn chronological_markers(&self) -> Vec<&HitpointMarker> {
        let mut ordered: Vec<&HitpointMarker> = self.markers.values().collect();
        ordered.sort_by_key(|m| (m.raw_us, m.id));
        ordered
    }

    pub fn snap_marker(
        &self,
        hitpoint_id: u64,
        sync: &VideoSyncConfig,
        policy: &HitpointSnapPolicy,
    ) -> Result<HitpointSnapResult, VideoSmpteSpecError> {
        sync.validate()?;
        policy.validate()?;
        let marker = self
            .markers
            .get(&hitpoint_id)
            .ok_or(VideoSmpteSpecError::HitpointNotFound { hitpoint_id })?;

        let exact_tc =
            sync.timeline_us_to_timecode(marker.raw_us, FrameRoundingMode::ExactSubframe)?;
        let effective_mode = if policy.enforce_strict_frame_for_critical
            && marker.priority == HitpointPriority::Critical
        {
            FrameRoundingMode::NearestFrame
        } else {
            policy.rounding_mode
        };

        let candidate_tc = sync.timeline_us_to_timecode(marker.raw_us, effective_mode)?;
        let exact_sf =
            exact_tc.to_total_frames()? * SUBFRAMES_PER_FRAME + u64::from(exact_tc.subframes);
        let cand_sf = candidate_tc.to_total_frames()? * SUBFRAMES_PER_FRAME
            + u64::from(candidate_tc.subframes);
        let distance_sf = exact_sf.abs_diff(cand_sf);

        let must_snap = (policy.enforce_strict_frame_for_critical
            && marker.priority == HitpointPriority::Critical)
            || distance_sf <= u64::from(policy.snap_window_subframes);

        let (final_tc, snapped_to_grid) = if must_snap {
            (candidate_tc, true)
        } else {
            (exact_tc, false)
        };

        let snapped_us = sync.timecode_to_timeline_us(&final_tc)?;
        let delta_us = i128::from(snapped_us) - i128::from(marker.raw_us);
        let delta_us_i64 =
            i64::try_from(delta_us).map_err(|_| VideoSmpteSpecError::ArithmeticOverflow {
                context_zh: "击打点吸附偏移微秒",
            })?;
        let tolerance_us = u64::from(marker.tolerance_ms) * 1_000;
        let within_tolerance = delta_us.unsigned_abs() <= u128::from(tolerance_us);

        let diagnostic_zh = if snapped_to_grid {
            if within_tolerance {
                format!(
                    "击打点“{}”（{}）已按{}吸附至 {}，偏移 {} 微秒，满足容限",
                    marker.label_zh,
                    marker.priority.label_zh(),
                    effective_mode.label_zh(),
                    final_tc.format_smpte(),
                    delta_us_i64
                )
            } else {
                format!(
                    "击打点“{}”（{}）吸附至 {}，偏移 {} 微秒，超出 {} 毫秒容限",
                    marker.label_zh,
                    marker.priority.label_zh(),
                    final_tc.format_smpte(),
                    delta_us_i64,
                    marker.tolerance_ms
                )
            }
        } else {
            format!(
                "击打点“{}”距离目标帧网 {} 子帧，超出 {} 子帧吸附窗口，保持原时间码 {}",
                marker.label_zh,
                distance_sf,
                policy.snap_window_subframes,
                final_tc.format_smpte()
            )
        };

        Ok(HitpointSnapResult {
            hitpoint_id: marker.id,
            label_zh: marker.label_zh.clone(),
            original_us: marker.raw_us,
            snapped_us,
            snapped_timecode: final_tc,
            delta_us: delta_us_i64,
            snapped_to_frame_grid: snapped_to_grid,
            within_tolerance,
            diagnostic_zh,
        })
    }

    pub fn snap_all(
        &self,
        sync: &VideoSyncConfig,
        policy: &HitpointSnapPolicy,
    ) -> Result<Vec<HitpointSnapResult>, VideoSmpteSpecError> {
        let mut results = Vec::with_capacity(self.markers.len());
        for marker in self.chronological_markers() {
            results.push(self.snap_marker(marker.id, sync, policy)?);
        }
        Ok(results)
    }

    pub fn remap_smpte_locked_ticks(
        &self,
        sync: &VideoSyncConfig,
        old_tempo: &TempoMap,
        new_tempo: &TempoMap,
    ) -> Result<Vec<SmpteLockShiftRecord>, VideoSmpteSpecError> {
        sync.validate()?;
        let mut records = Vec::new();
        for marker in self.chronological_markers() {
            if !marker.smpte_locked {
                continue;
            }
            let tc =
                sync.timeline_us_to_timecode(marker.raw_us, FrameRoundingMode::ExactSubframe)?;
            let old_tick = old_tempo.us_to_tick(marker.raw_us, sync.ppqn)?;
            let new_tick = new_tempo.us_to_tick(marker.raw_us, sync.ppqn)?;
            records.push(SmpteLockShiftRecord {
                hitpoint_id: marker.id,
                physical_us: marker.raw_us,
                timecode: tc,
                old_tick,
                new_tick,
            });
        }
        Ok(records)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MeterSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl MeterSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, VideoSmpteSpecError> {
        if numerator == 0 || numerator > 32 || !matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(VideoSmpteSpecError::InvalidMeterSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn bar_ticks(self, ppqn: u32) -> Result<u64, VideoSmpteSpecError> {
        if ppqn == 0 {
            return Err(VideoSmpteSpecError::InvalidPpqn { ppqn });
        }
        let whole_note_ticks =
            u64::from(ppqn)
                .checked_mul(4)
                .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
                    context_zh: "全音符刻度计算",
                })?;
        let num = whole_note_ticks
            .checked_mul(u64::from(self.numerator))
            .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
                context_zh: "小节刻度分子计算",
            })?;
        Ok(num / u64::from(self.denominator))
    }

    pub fn label_zh(self) -> String {
        format!("{}/{} 拍", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoMapPoint {
    pub tick: u64,
    pub bpm_milli: u32,
    pub meter: MeterSignature,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoMap {
    points: BTreeMap<u64, TempoMapPoint>,
}

impl TempoMap {
    pub fn new(
        initial_bpm_milli: u32,
        initial_meter: MeterSignature,
    ) -> Result<Self, VideoSmpteSpecError> {
        validate_bpm_milli(initial_bpm_milli)?;
        let mut points = BTreeMap::new();
        points.insert(
            0,
            TempoMapPoint {
                tick: 0,
                bpm_milli: initial_bpm_milli,
                meter: initial_meter,
            },
        );
        Ok(Self { points })
    }

    pub fn set_point(
        &mut self,
        tick: u64,
        bpm_milli: u32,
        meter: MeterSignature,
    ) -> Result<(), VideoSmpteSpecError> {
        validate_bpm_milli(bpm_milli)?;
        self.points.insert(
            tick,
            TempoMapPoint {
                tick,
                bpm_milli,
                meter,
            },
        );
        Ok(())
    }

    pub fn points(&self) -> &BTreeMap<u64, TempoMapPoint> {
        &self.points
    }

    pub fn active_point_at_tick(&self, tick: u64) -> Result<TempoMapPoint, VideoSmpteSpecError> {
        self.points
            .range(..=tick)
            .next_back()
            .map(|(_, pt)| *pt)
            .ok_or(VideoSmpteSpecError::MissingZeroTickTempoPoint)
    }

    pub fn tick_to_us(&self, target_tick: u64, ppqn: u32) -> Result<u64, VideoSmpteSpecError> {
        if ppqn == 0 {
            return Err(VideoSmpteSpecError::InvalidPpqn { ppqn });
        }
        let first = self
            .points
            .get(&0)
            .ok_or(VideoSmpteSpecError::MissingZeroTickTempoPoint)?;
        let mut current_tick = 0u64;
        let mut current_bpm = first.bpm_milli;
        let mut acc_us = 0u128;

        for (&next_tick, pt) in self.points.range(1..) {
            if next_tick >= target_tick {
                break;
            }
            let seg_ticks = next_tick - current_tick;
            acc_us = acc_us
                .checked_add(ticks_to_us_segment(seg_ticks, current_bpm, ppqn)?)
                .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
                    context_zh: "分段速度累计微秒",
                })?;
            current_tick = next_tick;
            current_bpm = pt.bpm_milli;
        }

        let tail_ticks = target_tick - current_tick;
        acc_us = acc_us
            .checked_add(ticks_to_us_segment(tail_ticks, current_bpm, ppqn)?)
            .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
                context_zh: "尾段速度累计微秒",
            })?;
        u64::try_from(acc_us).map_err(|_| VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "速度图微秒结果",
        })
    }

    pub fn us_to_tick(&self, target_us: u64, ppqn: u32) -> Result<u64, VideoSmpteSpecError> {
        if ppqn == 0 {
            return Err(VideoSmpteSpecError::InvalidPpqn { ppqn });
        }
        let first = self
            .points
            .get(&0)
            .ok_or(VideoSmpteSpecError::MissingZeroTickTempoPoint)?;
        let mut current_tick = 0u64;
        let mut current_bpm = first.bpm_milli;
        let mut acc_us = 0u128;
        let goal_us = u128::from(target_us);

        for (&next_tick, pt) in self.points.range(1..) {
            let seg_ticks = next_tick - current_tick;
            let seg_us = ticks_to_us_segment(seg_ticks, current_bpm, ppqn)?;
            if acc_us + seg_us >= goal_us {
                let rem_us = goal_us.saturating_sub(acc_us);
                let delta_ticks = us_to_ticks_segment(rem_us, current_bpm, ppqn)?;
                return current_tick.checked_add(delta_ticks).ok_or(
                    VideoSmpteSpecError::ArithmeticOverflow {
                        context_zh: "微秒反推刻度",
                    },
                );
            }
            acc_us += seg_us;
            current_tick = next_tick;
            current_bpm = pt.bpm_milli;
        }

        let rem_us = goal_us.saturating_sub(acc_us);
        let delta_ticks = us_to_ticks_segment(rem_us, current_bpm, ppqn)?;
        current_tick
            .checked_add(delta_ticks)
            .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
                context_zh: "尾段微秒反推刻度",
            })
    }

    pub fn hitpoint_beat_error_us(
        &self,
        hitpoint_us: u64,
        target_tick: u64,
        ppqn: u32,
    ) -> Result<i64, VideoSmpteSpecError> {
        let beat_us = self.tick_to_us(target_tick, ppqn)?;
        let diff = i128::from(beat_us) - i128::from(hitpoint_us);
        i64::try_from(diff).map_err(|_| VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "节拍与击打点误差计算",
        })
    }
}

fn validate_bpm_milli(bpm_milli: u32) -> Result<(), VideoSmpteSpecError> {
    if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&bpm_milli) {
        return Err(VideoSmpteSpecError::InvalidBpmMilli { bpm_milli });
    }
    Ok(())
}

fn ticks_to_us_segment(ticks: u64, bpm_milli: u32, ppqn: u32) -> Result<u128, VideoSmpteSpecError> {
    let numerator = u128::from(ticks)
        .checked_mul(MICROSECONDS_PER_MINUTE)
        .and_then(|v| v.checked_mul(1_000))
        .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "刻度转微秒分子",
        })?;
    let denominator = u128::from(ppqn) * u128::from(bpm_milli);
    Ok((numerator + denominator / 2) / denominator)
}

fn us_to_ticks_segment(us: u128, bpm_milli: u32, ppqn: u32) -> Result<u64, VideoSmpteSpecError> {
    let numerator = us
        .checked_mul(u128::from(ppqn))
        .and_then(|v| v.checked_mul(u128::from(bpm_milli)))
        .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "微秒转刻度分子",
        })?;
    let denominator = MICROSECONDS_PER_MINUTE * 1_000;
    let rounded = (numerator + denominator / 2) / denominator;
    u64::try_from(rounded).map_err(|_| VideoSmpteSpecError::ArithmeticOverflow {
        context_zh: "微秒转刻度结果",
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoWarpConstraint {
    pub min_bpm_milli: u32,
    pub max_bpm_milli: u32,
    pub max_bpm_delta_milli: u32,
    pub max_residual_error_us: u64,
    pub allowed_buffer_meters: Vec<MeterSignature>,
}

impl TempoWarpConstraint {
    pub fn validate(&self) -> Result<(), VideoSmpteSpecError> {
        validate_bpm_milli(self.min_bpm_milli)?;
        validate_bpm_milli(self.max_bpm_milli)?;
        if self.min_bpm_milli > self.max_bpm_milli {
            return Err(VideoSmpteSpecError::InvalidBpmMilli {
                bpm_milli: self.min_bpm_milli,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoWarpSolution {
    pub anchor_tick: u64,
    pub target_tick: u64,
    pub solved_bpm_milli: u32,
    pub bpm_delta_milli: i64,
    pub actual_target_us: u64,
    pub residual_error_us: i64,
    pub buffer_meter: Option<MeterSignature>,
    pub regular_bar_count: u32,
    pub within_constraints: bool,
    pub summary_zh: String,
}

pub fn solve_tempo_warp_to_hitpoint(
    anchor_tick: u64,
    anchor_us: u64,
    target_tick: u64,
    target_us: u64,
    reference_bpm_milli: u32,
    ppqn: u32,
    constraint: &TempoWarpConstraint,
) -> Result<TempoWarpSolution, VideoSmpteSpecError> {
    if ppqn == 0 {
        return Err(VideoSmpteSpecError::InvalidPpqn { ppqn });
    }
    validate_bpm_milli(reference_bpm_milli)?;
    constraint.validate()?;
    if target_tick <= anchor_tick {
        return Err(VideoSmpteSpecError::NonMonotonicAlignmentTarget {
            detail_zh: "目标拍位必须严格大于锚点拍位".to_owned(),
        });
    }
    if target_us <= anchor_us {
        return Err(VideoSmpteSpecError::NonMonotonicAlignmentTarget {
            detail_zh: "目标击打点时刻必须严格大于锚点时刻".to_owned(),
        });
    }

    let delta_ticks = target_tick - anchor_tick;
    let delta_us = target_us - anchor_us;

    let numerator = u128::from(delta_ticks)
        .checked_mul(MICROSECONDS_PER_MINUTE)
        .and_then(|v| v.checked_mul(1_000))
        .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "变拍速度求解分子",
        })?;
    let denominator = u128::from(ppqn).checked_mul(u128::from(delta_us)).ok_or(
        VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "变拍速度求解分母",
        },
    )?;
    let raw_bpm = (numerator + denominator / 2) / denominator;
    let solved_bpm_milli =
        u32::try_from(raw_bpm).map_err(|_| VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "求解速度超出 32 位上限",
        })?;

    if solved_bpm_milli < constraint.min_bpm_milli || solved_bpm_milli > constraint.max_bpm_milli {
        return Err(VideoSmpteSpecError::NoFeasibleTempoWarp {
            required_bpm_milli: solved_bpm_milli,
            min_bpm_milli: constraint.min_bpm_milli,
            max_bpm_milli: constraint.max_bpm_milli,
        });
    }

    let seg_us = ticks_to_us_segment(delta_ticks, solved_bpm_milli, ppqn)?;
    let actual_target_us = u64::try_from(u128::from(anchor_us) + seg_us).map_err(|_| {
        VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "计算实际落地微秒",
        }
    })?;
    let residual_error_us = i64::try_from(i128::from(actual_target_us) - i128::from(target_us))
        .map_err(|_| VideoSmpteSpecError::ArithmeticOverflow {
            context_zh: "计算对帧残留误差",
        })?;
    let bpm_delta_milli = i64::from(solved_bpm_milli) - i64::from(reference_bpm_milli);
    let within_constraints = bpm_delta_milli.unsigned_abs()
        <= u64::from(constraint.max_bpm_delta_milli)
        && residual_error_us.unsigned_abs() <= constraint.max_residual_error_us;

    let summary_zh = format!(
        "区间 [{} -> {}] 求解速度 {}.{:03} 拍/分（较基准偏移 {:+} 毫拍/分），对帧残留误差 {:+} 微秒",
        anchor_tick,
        target_tick,
        solved_bpm_milli / 1_000,
        solved_bpm_milli % 1_000,
        bpm_delta_milli,
        residual_error_us
    );

    Ok(TempoWarpSolution {
        anchor_tick,
        target_tick,
        solved_bpm_milli,
        bpm_delta_milli,
        actual_target_us,
        residual_error_us,
        buffer_meter: None,
        regular_bar_count: 0,
        within_constraints,
        summary_zh,
    })
}

pub fn search_buffer_meter_candidates(
    anchor_tick: u64,
    anchor_us: u64,
    target_us: u64,
    base_meter: MeterSignature,
    reference_bpm_milli: u32,
    ppqn: u32,
    constraint: &TempoWarpConstraint,
) -> Result<Vec<TempoWarpSolution>, VideoSmpteSpecError> {
    if ppqn == 0 {
        return Err(VideoSmpteSpecError::InvalidPpqn { ppqn });
    }
    validate_bpm_milli(reference_bpm_milli)?;
    constraint.validate()?;
    if target_us <= anchor_us {
        return Err(VideoSmpteSpecError::NonMonotonicAlignmentTarget {
            detail_zh: "搜索过渡拍号时目标时刻必须严格大于锚点时刻".to_owned(),
        });
    }

    let delta_us = u128::from(target_us - anchor_us);
    let base_bar_ticks = base_meter.bar_ticks(ppqn)?;
    let approx_ticks = us_to_ticks_segment(delta_us, reference_bpm_milli, ppqn)?;
    let approx_bars = (approx_ticks / base_bar_ticks) as u32;
    let min_bars = approx_bars.saturating_sub(2);
    let max_bars = approx_bars.saturating_add(2);

    let mut meter_options: Vec<Option<MeterSignature>> = vec![None];
    let mut seen_meters = BTreeSet::new();
    for &m in &constraint.allowed_buffer_meters {
        if m != base_meter && seen_meters.insert(m) {
            meter_options.push(Some(m));
        }
    }

    let mut candidates = Vec::new();
    for buffer_opt in meter_options {
        let buffer_ticks = match buffer_opt {
            Some(m) => m.bar_ticks(ppqn)?,
            None => 0,
        };
        for regular_bars in min_bars..=max_bars {
            let total_delta_ticks = u64::from(regular_bars)
                .checked_mul(base_bar_ticks)
                .and_then(|v| v.checked_add(buffer_ticks))
                .ok_or(VideoSmpteSpecError::ArithmeticOverflow {
                    context_zh: "候选过渡小节总刻度",
                })?;
            if total_delta_ticks == 0 {
                continue;
            }
            let target_tick = anchor_tick.checked_add(total_delta_ticks).ok_or(
                VideoSmpteSpecError::ArithmeticOverflow {
                    context_zh: "候选目标拍位",
                },
            )?;
            if let Ok(mut sol) = solve_tempo_warp_to_hitpoint(
                anchor_tick,
                anchor_us,
                target_tick,
                target_us,
                reference_bpm_milli,
                ppqn,
                constraint,
            ) {
                sol.buffer_meter = buffer_opt;
                sol.regular_bar_count = regular_bars;
                let meter_desc = match buffer_opt {
                    Some(m) => format!("含 1 小节 {} 过渡", m.label_zh()),
                    None => "无过渡拍号".to_owned(),
                };
                sol.summary_zh = format!(
                    "{} 小节 {}（{}）-> 速度 {}.{:03} 拍/分，残留误差 {:+} 微秒",
                    regular_bars,
                    base_meter.label_zh(),
                    meter_desc,
                    sol.solved_bpm_milli / 1_000,
                    sol.solved_bpm_milli % 1_000,
                    sol.residual_error_us
                );
                candidates.push(sol);
            }
        }
    }

    candidates.sort_by_key(|c| {
        (
            !c.within_constraints,
            c.bpm_delta_milli.unsigned_abs(),
            c.residual_error_us.unsigned_abs(),
            c.buffer_meter.is_some(),
            c.target_tick,
        )
    });
    Ok(candidates)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitpointAlignmentTarget {
    pub hitpoint_id: u64,
    pub target_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiHitpointSegmentOutcome {
    pub hitpoint_id: u64,
    pub label_zh: String,
    pub target_tick: u64,
    pub target_timecode: SmpteTimecode,
    pub solved_bpm_milli: u32,
    pub residual_error_us: i64,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiHitpointAlignmentReport {
    pub aligned_tempo_map: TempoMap,
    pub segments: Vec<MultiHitpointSegmentOutcome>,
    pub all_within_tolerance: bool,
    pub max_abs_error_us: u64,
    pub summary_zh: String,
}

pub fn plan_multi_hitpoint_alignment(
    sync: &VideoSyncConfig,
    registry: &HitpointRegistry,
    snap_policy: &HitpointSnapPolicy,
    base_tempo: &TempoMap,
    targets: &[HitpointAlignmentTarget],
    constraint: &TempoWarpConstraint,
) -> Result<MultiHitpointAlignmentReport, VideoSmpteSpecError> {
    sync.validate()?;
    snap_policy.validate()?;
    constraint.validate()?;

    let mut aligned_tempo = base_tempo.clone();
    let initial_pt = aligned_tempo.active_point_at_tick(0)?;
    let mut anchor_tick = 0u64;
    let mut anchor_us = 0u64;
    let mut current_ref_bpm = initial_pt.bpm_milli;
    let base_meter = initial_pt.meter;

    let mut segments = Vec::with_capacity(targets.len());
    let mut max_abs_error_us = 0u64;
    let mut all_within_tolerance = true;

    for target in targets {
        let marker =
            registry
                .get(target.hitpoint_id)
                .ok_or(VideoSmpteSpecError::HitpointNotFound {
                    hitpoint_id: target.hitpoint_id,
                })?;
        let snap = registry.snap_marker(target.hitpoint_id, sync, snap_policy)?;
        let sol = solve_tempo_warp_to_hitpoint(
            anchor_tick,
            anchor_us,
            target.target_tick,
            snap.snapped_us,
            current_ref_bpm,
            sync.ppqn,
            constraint,
        )?;
        aligned_tempo.set_point(anchor_tick, sol.solved_bpm_milli, base_meter)?;

        let actual_us = aligned_tempo.tick_to_us(target.target_tick, sync.ppqn)?;
        let err_us =
            i64::try_from(i128::from(actual_us) - i128::from(snap.snapped_us)).map_err(|_| {
                VideoSmpteSpecError::ArithmeticOverflow {
                    context_zh: "多击打点误差校验",
                }
            })?;
        let abs_err = err_us.unsigned_abs();
        if abs_err > max_abs_error_us {
            max_abs_error_us = abs_err;
        }
        let tol_us = u64::from(marker.tolerance_ms) * 1_000;
        let within_tol = abs_err <= tol_us && sol.within_constraints;
        if !within_tol {
            all_within_tolerance = false;
        }

        segments.push(MultiHitpointSegmentOutcome {
            hitpoint_id: marker.id,
            label_zh: marker.label_zh.clone(),
            target_tick: target.target_tick,
            target_timecode: snap.snapped_timecode,
            solved_bpm_milli: sol.solved_bpm_milli,
            residual_error_us: err_us,
            within_tolerance: within_tol,
        });

        anchor_tick = target.target_tick;
        anchor_us = actual_us;
        current_ref_bpm = sol.solved_bpm_milli;
    }

    let summary_zh = if all_within_tolerance {
        format!(
            "已完成 {} 个击打点变拍对帧，全部达标，最大绝对误差 {} 微秒",
            segments.len(),
            max_abs_error_us
        )
    } else {
        format!(
            "已完成 {} 个击打点变拍对帧，存在超出容限或速度约束区段，最大绝对误差 {} 微秒",
            segments.len(),
            max_abs_error_us
        )
    };

    Ok(MultiHitpointAlignmentReport {
        aligned_tempo_map: aligned_tempo,
        segments,
        all_within_tolerance,
        max_abs_error_us,
        summary_zh,
    })
}
