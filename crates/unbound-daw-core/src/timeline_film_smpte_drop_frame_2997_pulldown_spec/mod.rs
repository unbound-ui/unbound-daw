use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub type SpecResult<T> = Result<T, TimecodeError>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimecodeError {
    InvalidFormat(String),
    InvalidSeparator {
        expected: char,
        actual: char,
    },
    HoursOutOfRange {
        hours: u8,
    },
    MinutesOutOfRange {
        minutes: u8,
    },
    SecondsOutOfRange {
        seconds: u8,
    },
    FrameOutOfRange {
        frame: u8,
        nominal_fps: u8,
    },
    DroppedFrameIllegal {
        minutes: u8,
        frame: u8,
        drop_count: u8,
    },
    MidnightOverflow {
        frame_index: u64,
        frames_per_day: u64,
    },
    NegativeTimelineUnderflow {
        base_frame: u64,
        delta: i64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidDuration {
        message: String,
    },
    InvalidFrameRateForPulldown {
        expected: String,
        actual: String,
    },
    ArithmeticOverflow {
        context: String,
    },
    ConversionMismatch {
        context: String,
    },
}

impl fmt::Display for TimecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFormat(detail) => write!(f, "时间码格式无效：{}", detail),
            Self::InvalidSeparator { expected, actual } => {
                write!(
                    f,
                    "时间码帧分隔符无效：当前帧率要求 '{}'，实际输入 '{}'",
                    expected, actual
                )
            }
            Self::HoursOutOfRange { hours } => {
                write!(f, "小时字段超出 24 小时范围：{}（合法范围 0..=23）", hours)
            }
            Self::MinutesOutOfRange { minutes } => {
                write!(f, "分钟字段超出范围：{}（合法范围 0..=59）", minutes)
            }
            Self::SecondsOutOfRange { seconds } => {
                write!(f, "秒字段超出范围：{}（合法范围 0..=59）", seconds)
            }
            Self::FrameOutOfRange { frame, nominal_fps } => {
                write!(
                    f,
                    "帧字段超出范围：{}（合法范围 0..={}）",
                    frame,
                    nominal_fps.saturating_sub(1)
                )
            }
            Self::DroppedFrameIllegal {
                minutes,
                frame,
                drop_count,
            } => {
                write!(
                    f,
                    "丢帧时间码非法帧号：在非十分钟整点（第 {} 分钟 00 秒）必须跳过前 {} 帧，不允许出现帧号 {}",
                    minutes, drop_count, frame
                )
            }
            Self::MidnightOverflow {
                frame_index,
                frames_per_day,
            } => {
                write!(
                    f,
                    "帧序号超出 24 小时午夜上限：{}（每日总帧数 {}）",
                    frame_index, frames_per_day
                )
            }
            Self::NegativeTimelineUnderflow { base_frame, delta } => {
                write!(
                    f,
                    "时间码偏移后低于零点：基准帧 {}，偏移量 {}",
                    base_frame, delta
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率参数无效：{} Hz（必须大于 0）", sample_rate_hz)
            }
            Self::InvalidDuration { message } => write!(f, "时长参数无效：{}", message),
            Self::InvalidFrameRateForPulldown { expected, actual } => {
                write!(
                    f,
                    "Pulldown 转换帧率不匹配：期望 {}，实际为 {}",
                    expected, actual
                )
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "时间码换算发生整数溢出：{}", context)
            }
            Self::ConversionMismatch { context } => write!(f, "时间码换算校验失败：{}", context),
        }
    }
}

impl Error for TimecodeError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Df,
    Fps2997Ndf,
    Fps30,
    Fps5994Df,
    Fps60,
}

impl FrameRate {
    pub fn all_supported() -> Vec<Self> {
        vec![
            Self::Fps23976,
            Self::Fps24,
            Self::Fps25,
            Self::Fps2997Df,
            Self::Fps2997Ndf,
            Self::Fps30,
            Self::Fps5994Df,
            Self::Fps60,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976",
            Self::Fps24 => "24",
            Self::Fps25 => "25",
            Self::Fps2997Df => "29.97DF",
            Self::Fps2997Ndf => "29.97NDF",
            Self::Fps30 => "30",
            Self::Fps5994Df => "59.94DF",
            Self::Fps60 => "60",
        }
    }

    pub fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Df | Self::Fps2997Ndf | Self::Fps30 => 30,
            Self::Fps5994Df | Self::Fps60 => 60,
        }
    }

    pub fn exact_numerator(self) -> u64 {
        match self {
            Self::Fps23976 => 24_000,
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Df | Self::Fps2997Ndf => 30_000,
            Self::Fps30 => 30,
            Self::Fps5994Df => 60_000,
            Self::Fps60 => 60,
        }
    }

    pub fn exact_denominator(self) -> u64 {
        match self {
            Self::Fps23976 | Self::Fps2997Df | Self::Fps2997Ndf | Self::Fps5994Df => 1_001,
            Self::Fps24 | Self::Fps25 | Self::Fps30 | Self::Fps60 => 1,
        }
    }

    pub fn exact_fps_f64(self) -> f64 {
        (self.exact_numerator() as f64) / (self.exact_denominator() as f64)
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Df | Self::Fps5994Df)
    }

    pub fn is_ntsc_fractional(self) -> bool {
        self.exact_denominator() == 1_001
    }

    pub fn drop_frame_count(self) -> u8 {
        match self {
            Self::Fps2997Df => 2,
            Self::Fps5994Df => 4,
            Self::Fps23976
            | Self::Fps24
            | Self::Fps25
            | Self::Fps2997Ndf
            | Self::Fps30
            | Self::Fps60 => 0,
        }
    }

    pub fn separator(self) -> char {
        if self.is_drop_frame() { ';' } else { ':' }
    }

    pub fn frames_per_hour(self) -> u64 {
        match self {
            Self::Fps2997Df => 107_892,
            Self::Fps5994Df => 215_784,
            Self::Fps23976 | Self::Fps24 => 3_600 * 24,
            Self::Fps25 => 3_600 * 25,
            Self::Fps2997Ndf | Self::Fps30 => 3_600 * 30,
            Self::Fps60 => 3_600 * 60,
        }
    }

    pub fn frames_per_day(self) -> u64 {
        self.frames_per_hour() * 24
    }

    pub fn frames_per_minute_nominal(self) -> u64 {
        u64::from(self.nominal_fps()) * 60
    }

    pub fn frames_per_ten_minutes(self) -> u64 {
        let drop = u64::from(self.drop_frame_count());
        self.frames_per_minute_nominal() * 10 - drop * 9
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidnightWrapMode {
    Wrap24Hour,
    RejectOverflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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
    ) -> SpecResult<Self> {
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

    pub fn validate(&self) -> SpecResult<()> {
        if self.hours >= 24 {
            return Err(TimecodeError::HoursOutOfRange { hours: self.hours });
        }
        if self.minutes >= 60 {
            return Err(TimecodeError::MinutesOutOfRange {
                minutes: self.minutes,
            });
        }
        if self.seconds >= 60 {
            return Err(TimecodeError::SecondsOutOfRange {
                seconds: self.seconds,
            });
        }
        let nominal = self.frame_rate.nominal_fps();
        if self.frames >= nominal {
            return Err(TimecodeError::FrameOutOfRange {
                frame: self.frames,
                nominal_fps: nominal,
            });
        }
        let drop = self.frame_rate.drop_frame_count();
        if drop > 0 && self.seconds == 0 && self.minutes % 10 != 0 && self.frames < drop {
            return Err(TimecodeError::DroppedFrameIllegal {
                minutes: self.minutes,
                frame: self.frames,
                drop_count: drop,
            });
        }
        Ok(())
    }

    pub fn format_timecode(&self) -> String {
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours,
            self.minutes,
            self.seconds,
            self.frame_rate.separator(),
            self.frames
        )
    }

    pub fn to_frame_index(&self) -> SpecResult<u64> {
        timecode_to_frame(self)
    }

    pub fn from_frame_index(
        frame_index: u64,
        frame_rate: FrameRate,
        wrap_mode: MidnightWrapMode,
    ) -> SpecResult<Self> {
        frame_to_timecode(frame_index, frame_rate, wrap_mode)
    }

    pub fn parse(input: &str, frame_rate: FrameRate) -> SpecResult<Self> {
        parse_timecode(input, frame_rate)
    }
}

impl fmt::Display for SmpteTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_timecode())
    }
}

fn parse_two_digits(bytes: &[u8], field_name: &str) -> SpecResult<u8> {
    if bytes.len() != 2 || !bytes[0].is_ascii_digit() || !bytes[1].is_ascii_digit() {
        return Err(TimecodeError::InvalidFormat(format!(
            "{}字段必须为两位数字",
            field_name
        )));
    }
    Ok((bytes[0] - b'0') * 10 + (bytes[1] - b'0'))
}

pub fn parse_timecode(input: &str, frame_rate: FrameRate) -> SpecResult<SmpteTimecode> {
    let trimmed = input.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 11 {
        return Err(TimecodeError::InvalidFormat(format!(
            "长度必须为 11 字符（HH:MM:SS{}FF），实际输入 '{}'（{} 字符）",
            frame_rate.separator(),
            trimmed,
            trimmed.chars().count()
        )));
    }
    if bytes[2] != b':' || bytes[5] != b':' {
        return Err(TimecodeError::InvalidFormat(
            "时分秒分隔符必须为冒号 ':'".to_string(),
        ));
    }
    let sep = bytes[8] as char;
    let expected_sep = frame_rate.separator();
    if sep != expected_sep {
        return Err(TimecodeError::InvalidSeparator {
            expected: expected_sep,
            actual: sep,
        });
    }
    let hours = parse_two_digits(&bytes[0..2], "小时")?;
    let minutes = parse_two_digits(&bytes[3..5], "分钟")?;
    let seconds = parse_two_digits(&bytes[6..8], "秒")?;
    let frames = parse_two_digits(&bytes[9..11], "帧")?;
    SmpteTimecode::new(hours, minutes, seconds, frames, frame_rate)
}

pub fn normalize_frame_index(
    frame_index: u64,
    frame_rate: FrameRate,
    wrap_mode: MidnightWrapMode,
) -> SpecResult<u64> {
    let per_day = frame_rate.frames_per_day();
    match wrap_mode {
        MidnightWrapMode::Wrap24Hour => Ok(frame_index % per_day),
        MidnightWrapMode::RejectOverflow => {
            if frame_index >= per_day {
                Err(TimecodeError::MidnightOverflow {
                    frame_index,
                    frames_per_day: per_day,
                })
            } else {
                Ok(frame_index)
            }
        }
    }
}

pub fn timecode_to_frame(tc: &SmpteTimecode) -> SpecResult<u64> {
    tc.validate()?;
    let nominal = u64::from(tc.frame_rate.nominal_fps());
    let total_minutes = u64::from(tc.hours) * 60 + u64::from(tc.minutes);
    let raw_frames =
        total_minutes * 60 * nominal + u64::from(tc.seconds) * nominal + u64::from(tc.frames);
    let drop = u64::from(tc.frame_rate.drop_frame_count());
    if drop == 0 {
        return Ok(raw_frames);
    }
    let dropped_before = drop * (total_minutes - total_minutes / 10);
    raw_frames
        .checked_sub(dropped_before)
        .ok_or_else(|| TimecodeError::ConversionMismatch {
            context: "丢帧扣除后帧序号为负数".to_string(),
        })
}

pub fn frame_to_timecode(
    frame_index: u64,
    frame_rate: FrameRate,
    wrap_mode: MidnightWrapMode,
) -> SpecResult<SmpteTimecode> {
    let normalized = normalize_frame_index(frame_index, frame_rate, wrap_mode)?;
    let nominal = u64::from(frame_rate.nominal_fps());
    let drop = u64::from(frame_rate.drop_frame_count());

    let adjusted = if drop == 0 {
        normalized
    } else {
        let frames_per_ten_min = frame_rate.frames_per_ten_minutes();
        let frames_per_min_df = frame_rate.frames_per_minute_nominal() - drop;
        let d = normalized / frames_per_ten_min;
        let m = normalized % frames_per_ten_min;
        let extra = if m < drop {
            drop * 9 * d
        } else {
            drop * 9 * d + drop * ((m - drop) / frames_per_min_df)
        };
        normalized
            .checked_add(extra)
            .ok_or_else(|| TimecodeError::ArithmeticOverflow {
                context: "丢帧补偿累加溢出".to_string(),
            })?
    };

    let frames = (adjusted % nominal) as u8;
    let total_seconds = adjusted / nominal;
    let seconds = (total_seconds % 60) as u8;
    let total_minutes = total_seconds / 60;
    let minutes = (total_minutes % 60) as u8;
    let hours = ((total_minutes / 60) % 24) as u8;

    SmpteTimecode::new(hours, minutes, seconds, frames, frame_rate)
}

pub fn add_frames(
    tc: &SmpteTimecode,
    delta: i64,
    wrap_mode: MidnightWrapMode,
) -> SpecResult<SmpteTimecode> {
    let base = timecode_to_frame(tc)?;
    let per_day = i128::from(tc.frame_rate.frames_per_day());
    let candidate = i128::from(base) + i128::from(delta);
    let target = match wrap_mode {
        MidnightWrapMode::Wrap24Hour => candidate.rem_euclid(per_day) as u64,
        MidnightWrapMode::RejectOverflow => {
            if candidate < 0 {
                return Err(TimecodeError::NegativeTimelineUnderflow {
                    base_frame: base,
                    delta,
                });
            }
            if candidate >= per_day {
                return Err(TimecodeError::MidnightOverflow {
                    frame_index: candidate as u64,
                    frames_per_day: per_day as u64,
                });
            }
            candidate as u64
        }
    };
    frame_to_timecode(target, tc.frame_rate, MidnightWrapMode::RejectOverflow)
}

pub fn diff_frames(
    from: &SmpteTimecode,
    to: &SmpteTimecode,
    shortest_midnight_arc: bool,
) -> SpecResult<i64> {
    if from.frame_rate != to.frame_rate {
        return Err(TimecodeError::ConversionMismatch {
            context: format!(
                "帧率不一致，无法直接计算帧差：{} 与 {}",
                from.frame_rate.label(),
                to.frame_rate.label()
            ),
        });
    }
    let a = i128::from(timecode_to_frame(from)?);
    let b = i128::from(timecode_to_frame(to)?);
    let mut delta = b - a;
    if shortest_midnight_arc {
        let per_day = i128::from(from.frame_rate.frames_per_day());
        let half = per_day / 2;
        if delta > half {
            delta -= per_day;
        } else if delta < -half {
            delta += per_day;
        }
    }
    Ok(delta as i64)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PulldownCadence {
    Normal2323,
    Advanced2332,
}

impl PulldownCadence {
    pub fn film_field_counts(self) -> [u8; 4] {
        match self {
            Self::Normal2323 => [2, 3, 2, 3],
            Self::Advanced2332 => [2, 3, 3, 2],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal2323 => "2:3:2:3",
            Self::Advanced2332 => "2:3:3:2",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PulldownPhase {
    A,
    B,
    C,
    D,
}

impl PulldownPhase {
    pub fn from_index(idx: u64) -> Self {
        match idx % 4 {
            0 => Self::A,
            1 => Self::B,
            2 => Self::C,
            _ => Self::D,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PulldownVideoMapping {
    pub film_frame: u64,
    pub start_video_frame: u64,
    pub field_count: u8,
    pub phase: PulldownPhase,
    pub cadence: PulldownCadence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PulldownFilmMapping {
    pub video_frame: u64,
    pub upper_field_film_frame: u64,
    pub lower_field_film_frame: u64,
    pub is_split_frame: bool,
    pub cycle_position: u8,
    pub cadence: PulldownCadence,
}

pub fn film_frame_to_video_position(
    film_frame: u64,
    cadence: PulldownCadence,
) -> SpecResult<PulldownVideoMapping> {
    let cycle = film_frame / 4;
    let rem = (film_frame % 4) as usize;
    let counts = cadence.film_field_counts();
    let mut fields_before =
        cycle
            .checked_mul(10)
            .ok_or_else(|| TimecodeError::ArithmeticOverflow {
                context: "Pulldown 胶片周期场数计算溢出".to_string(),
            })?;
    let mut i = 0;
    while i < rem {
        fields_before += u64::from(counts[i]);
        i += 1;
    }
    let start_video_frame = fields_before / 2;
    Ok(PulldownVideoMapping {
        film_frame,
        start_video_frame,
        field_count: counts[rem],
        phase: PulldownPhase::from_index(film_frame),
        cadence,
    })
}

pub fn video_frame_to_film_frame(
    video_frame: u64,
    cadence: PulldownCadence,
) -> SpecResult<PulldownFilmMapping> {
    let cycle = video_frame / 5;
    let pos = (video_frame % 5) as u8;
    let counts = cadence.film_field_counts();
    let mut field_to_film = [0_u64; 10];
    let mut cursor = 0_usize;
    let mut film_offset = 0_u64;
    while film_offset < 4 {
        let mut f = 0_u8;
        while f < counts[film_offset as usize] {
            field_to_film[cursor] = film_offset;
            cursor += 1;
            f += 1;
        }
        film_offset += 1;
    }
    let base_film = cycle
        .checked_mul(4)
        .ok_or_else(|| TimecodeError::ArithmeticOverflow {
            context: "Pulldown 视频周期映射溢出".to_string(),
        })?;
    let upper_field_index = usize::from(pos) * 2;
    let lower_field_index = upper_field_index + 1;
    let upper = base_film + field_to_film[upper_field_index];
    let lower = base_film + field_to_film[lower_field_index];
    Ok(PulldownFilmMapping {
        video_frame,
        upper_field_film_frame: upper,
        lower_field_film_frame: lower,
        is_split_frame: upper != lower,
        cycle_position: pos,
        cadence,
    })
}

pub fn timecode_23976_to_2997df(
    film_tc: &SmpteTimecode,
    cadence: PulldownCadence,
    wrap_mode: MidnightWrapMode,
) -> SpecResult<SmpteTimecode> {
    if !matches!(film_tc.frame_rate, FrameRate::Fps23976 | FrameRate::Fps24) {
        return Err(TimecodeError::InvalidFrameRateForPulldown {
            expected: "23.976 或 24".to_string(),
            actual: film_tc.frame_rate.label().to_string(),
        });
    }
    let film_frame = timecode_to_frame(film_tc)?;
    let mapping = film_frame_to_video_position(film_frame, cadence)?;
    frame_to_timecode(mapping.start_video_frame, FrameRate::Fps2997Df, wrap_mode)
}

pub fn timecode_2997df_to_23976(
    video_tc: &SmpteTimecode,
    cadence: PulldownCadence,
) -> SpecResult<PulldownFilmMapping> {
    if !matches!(
        video_tc.frame_rate,
        FrameRate::Fps2997Df | FrameRate::Fps2997Ndf | FrameRate::Fps30
    ) {
        return Err(TimecodeError::InvalidFrameRateForPulldown {
            expected: "29.97DF、29.97NDF 或 30".to_string(),
            actual: video_tc.frame_rate.label().to_string(),
        });
    }
    let video_frame = timecode_to_frame(video_tc)?;
    video_frame_to_film_frame(video_frame, cadence)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PullMode {
    None,
    PullUp,
    PullDown,
}

impl PullMode {
    pub fn ratio_numerator(self) -> u64 {
        match self {
            Self::None => 1_000,
            Self::PullUp => 1_001,
            Self::PullDown => 1_000,
        }
    }

    pub fn ratio_denominator(self) -> u64 {
        match self {
            Self::None => 1_000,
            Self::PullUp => 1_000,
            Self::PullDown => 1_001,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "无下拉(1:1)",
            Self::PullUp => "上拉(+0.1%, 48048Hz)",
            Self::PullDown => "下拉(-0.1%, 47952Hz)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PullAudioConfig {
    pub base_sample_rate_hz: u32,
    pub pull_mode: PullMode,
}

impl PullAudioConfig {
    pub fn new(base_sample_rate_hz: u32, pull_mode: PullMode) -> SpecResult<Self> {
        if base_sample_rate_hz == 0 {
            return Err(TimecodeError::InvalidSampleRate { sample_rate_hz: 0 });
        }
        Ok(Self {
            base_sample_rate_hz,
            pull_mode,
        })
    }

    pub fn effective_sample_rate_hz(&self) -> f64 {
        (f64::from(self.base_sample_rate_hz) * (self.pull_mode.ratio_numerator() as f64))
            / (self.pull_mode.ratio_denominator() as f64)
    }

    pub fn nominal_pulled_rate_hz(&self) -> u32 {
        match (self.base_sample_rate_hz, self.pull_mode) {
            (48_000, PullMode::PullUp) => 48_048,
            (48_000, PullMode::PullDown) => 47_952,
            (44_100, PullMode::PullUp) => 44_144,
            (44_100, PullMode::PullDown) => 44_056,
            (rate, PullMode::None) => rate,
            (rate, mode) => {
                let num = u128::from(rate) * u128::from(mode.ratio_numerator());
                let den = u128::from(mode.ratio_denominator());
                ((num + den / 2) / den) as u32
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleDriftReport {
    pub base_sample_rate_hz: u32,
    pub pull_mode: PullMode,
    pub duration_seconds: f64,
    pub base_samples: f64,
    pub compensated_samples: f64,
    pub drift_samples: f64,
    pub drift_milliseconds: f64,
}

pub fn compensated_sample_count(samples: u64, pull_mode: PullMode) -> SpecResult<u64> {
    let num = u128::from(samples)
        .checked_mul(u128::from(pull_mode.ratio_numerator()))
        .ok_or_else(|| TimecodeError::ArithmeticOverflow {
            context: "采样漂移补偿乘法溢出".to_string(),
        })?;
    let den = u128::from(pull_mode.ratio_denominator());
    let rounded = (num + den / 2) / den;
    u64::try_from(rounded).map_err(|_| TimecodeError::ArithmeticOverflow {
        context: "采样漂移补偿结果超出 u64".to_string(),
    })
}

pub fn sample_drift_after_seconds(
    duration_seconds: f64,
    config: PullAudioConfig,
) -> SpecResult<SampleDriftReport> {
    if config.base_sample_rate_hz == 0 {
        return Err(TimecodeError::InvalidSampleRate { sample_rate_hz: 0 });
    }
    if !duration_seconds.is_finite() || duration_seconds < 0.0 {
        return Err(TimecodeError::InvalidDuration {
            message: format!("时长必须为非负有限数，实际输入 {}", duration_seconds),
        });
    }
    let base_rate = f64::from(config.base_sample_rate_hz);
    let effective_rate = config.effective_sample_rate_hz();
    let base_samples = duration_seconds * base_rate;
    let compensated_samples = duration_seconds * effective_rate;
    let drift_samples = compensated_samples - base_samples;
    let drift_milliseconds = (drift_samples / base_rate) * 1_000.0;
    Ok(SampleDriftReport {
        base_sample_rate_hz: config.base_sample_rate_hz,
        pull_mode: config.pull_mode,
        duration_seconds,
        base_samples,
        compensated_samples,
        drift_samples,
        drift_milliseconds,
    })
}

pub fn frame_to_samples(
    frame_index: u64,
    frame_rate: FrameRate,
    config: PullAudioConfig,
) -> SpecResult<u64> {
    if config.base_sample_rate_hz == 0 {
        return Err(TimecodeError::InvalidSampleRate { sample_rate_hz: 0 });
    }
    let num = u128::from(frame_index)
        .checked_mul(u128::from(config.base_sample_rate_hz))
        .and_then(|v| v.checked_mul(u128::from(frame_rate.exact_denominator())))
        .and_then(|v| v.checked_mul(u128::from(config.pull_mode.ratio_numerator())))
        .ok_or_else(|| TimecodeError::ArithmeticOverflow {
            context: "帧序号转采样数分子溢出".to_string(),
        })?;
    let den = u128::from(frame_rate.exact_numerator())
        .checked_mul(u128::from(config.pull_mode.ratio_denominator()))
        .ok_or_else(|| TimecodeError::ArithmeticOverflow {
            context: "帧序号转采样数分母溢出".to_string(),
        })?;
    let rounded = (num + den / 2) / den;
    u64::try_from(rounded).map_err(|_| TimecodeError::ArithmeticOverflow {
        context: "帧序号转采样数结果超出 u64".to_string(),
    })
}

pub fn samples_to_frame(
    sample_index: u64,
    frame_rate: FrameRate,
    config: PullAudioConfig,
) -> SpecResult<u64> {
    if config.base_sample_rate_hz == 0 {
        return Err(TimecodeError::InvalidSampleRate { sample_rate_hz: 0 });
    }
    let num = u128::from(sample_index)
        .checked_mul(u128::from(frame_rate.exact_numerator()))
        .and_then(|v| v.checked_mul(u128::from(config.pull_mode.ratio_denominator())))
        .ok_or_else(|| TimecodeError::ArithmeticOverflow {
            context: "采样数转帧序号分子溢出".to_string(),
        })?;
    let den = u128::from(config.base_sample_rate_hz)
        .checked_mul(u128::from(frame_rate.exact_denominator()))
        .and_then(|v| v.checked_mul(u128::from(config.pull_mode.ratio_numerator())))
        .ok_or_else(|| TimecodeError::ArithmeticOverflow {
            context: "采样数转帧序号分母溢出".to_string(),
        })?;
    let rounded = (num + den / 2) / den;
    u64::try_from(rounded).map_err(|_| TimecodeError::ArithmeticOverflow {
        context: "采样数转帧序号结果超出 u64".to_string(),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RateSpecSummary {
    pub label: String,
    pub nominal_fps: u8,
    pub exact_numerator: u64,
    pub exact_denominator: u64,
    pub is_drop_frame: bool,
    pub drop_frame_count: u8,
    pub separator: char,
    pub frames_per_hour: u64,
    pub frames_per_day: u64,
}

pub fn build_rate_spec_table() -> BTreeMap<String, RateSpecSummary> {
    let mut table = BTreeMap::new();
    for rate in FrameRate::all_supported() {
        table.insert(
            rate.label().to_string(),
            RateSpecSummary {
                label: rate.label().to_string(),
                nominal_fps: rate.nominal_fps(),
                exact_numerator: rate.exact_numerator(),
                exact_denominator: rate.exact_denominator(),
                is_drop_frame: rate.is_drop_frame(),
                drop_frame_count: rate.drop_frame_count(),
                separator: rate.separator(),
                frames_per_hour: rate.frames_per_hour(),
                frames_per_day: rate.frames_per_day(),
            },
        );
    }
    table
}

pub fn collect_split_video_positions(cadence: PulldownCadence) -> BTreeSet<u8> {
    let mut set = BTreeSet::new();
    for pos in 0_u64..5 {
        if let Ok(mapping) = video_frame_to_film_frame(pos, cadence)
            && mapping.is_split_frame
        {
            set.insert(mapping.cycle_position);
        }
    }
    set
}

pub fn spec_fingerprint(frame_rate: FrameRate, cadence: PulldownCadence, pull: PullMode) -> String {
    let payload = format!(
        "{}|{}|{}|{}|{}",
        frame_rate.label(),
        frame_rate.frames_per_day(),
        frame_rate.drop_frame_count(),
        cadence.label(),
        pull.label()
    );
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in payload.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3_u64);
    }
    format!("smpte-df-v1:{:016x}", hash)
}

#[cfg(test)]
mod tests;
