use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;
const MICROS_PER_SECOND: u64 = 1_000_000;
const MICROS_PER_MILLI: u64 = 1_000;
const MICROS_PER_MINUTE: u64 = 60_000_000;
const MICROS_PER_HOUR: u64 = 3_600_000_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_MILLIBPM: u32 = 10_000;
const MAX_MILLIBPM: u32 = 999_000;
const MIN_PPQN: u16 = 24;
const MAX_PPQN: u16 = 15_360;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FrameRateSpec {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps2997NonDrop,
    Fps30,
    Fps50,
    Fps60,
}

impl FrameRateSpec {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps2997NonDrop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub fn is_ntsc_pulldown(self) -> bool {
        matches!(
            self,
            Self::Fps23976 | Self::Fps2997Drop | Self::Fps2997NonDrop
        )
    }

    pub fn rate_fraction(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Drop | Self::Fps2997NonDrop => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976 帧/秒（非丢帧）",
            Self::Fps24 => "24 帧/秒",
            Self::Fps25 => "25 帧/秒",
            Self::Fps2997Drop => "29.97 帧/秒（丢帧）",
            Self::Fps2997NonDrop => "29.97 帧/秒（非丢帧）",
            Self::Fps30 => "30 帧/秒",
            Self::Fps50 => "50 帧/秒",
            Self::Fps60 => "60 帧/秒",
        }
    }

    fn tag_id(self) -> u8 {
        match self {
            Self::Fps23976 => 1,
            Self::Fps24 => 2,
            Self::Fps25 => 3,
            Self::Fps2997Drop => 4,
            Self::Fps2997NonDrop => 5,
            Self::Fps30 => 6,
            Self::Fps50 => 7,
            Self::Fps60 => 8,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        drop_frame: bool,
        fps: FrameRateSpec,
    ) -> Result<Self, AnchorSpecError> {
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame,
        };
        tc.validate(fps)?;
        Ok(tc)
    }

    pub fn validate(self, fps: FrameRateSpec) -> Result<(), AnchorSpecError> {
        if self.hours > 23 {
            return Err(AnchorSpecError::InvalidSmpteField {
                field: "小时",
                value: u32::from(self.hours),
                limit: 23,
            });
        }
        if self.minutes > 59 {
            return Err(AnchorSpecError::InvalidSmpteField {
                field: "分钟",
                value: u32::from(self.minutes),
                limit: 59,
            });
        }
        if self.seconds > 59 {
            return Err(AnchorSpecError::InvalidSmpteField {
                field: "秒",
                value: u32::from(self.seconds),
                limit: 59,
            });
        }
        let max_frame = fps.nominal_fps().saturating_sub(1);
        if u32::from(self.frames) > max_frame {
            return Err(AnchorSpecError::InvalidSmpteField {
                field: "帧",
                value: u32::from(self.frames),
                limit: max_frame,
            });
        }
        if self.drop_frame && !fps.is_drop_frame() {
            return Err(AnchorSpecError::DropFrameRateMismatch { frame_rate: fps });
        }
        if self.drop_frame && self.seconds == 0 && self.minutes % 10 != 0 && self.frames < 2 {
            return Err(AnchorSpecError::IllegalDropFrameBoundary {
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            });
        }
        Ok(())
    }

    pub fn to_total_frames(self, fps: FrameRateSpec) -> Result<u64, AnchorSpecError> {
        self.validate(fps)?;
        let nominal = u64::from(fps.nominal_fps());
        let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let raw_frames = total_minutes * 60 * nominal
            + u64::from(self.seconds) * nominal
            + u64::from(self.frames);
        if self.drop_frame {
            let dropped = 2 * (total_minutes - (total_minutes / 10));
            Ok(raw_frames.saturating_sub(dropped))
        } else {
            Ok(raw_frames)
        }
    }

    pub fn to_microseconds(self, fps: FrameRateSpec) -> Result<u64, AnchorSpecError> {
        let total_frames = self.to_total_frames(fps)?;
        let (num, den) = fps.rate_fraction();
        let scaled = u128::from(total_frames)
            .checked_mul(u128::from(den))
            .and_then(|v| v.checked_mul(u128::from(MICROS_PER_SECOND)))
            .ok_or(AnchorSpecError::ArithmeticOverflow {
                context: "SMPTE 时间码转换为微秒",
            })?;
        let micros = (scaled + u128::from(num / 2)) / u128::from(num);
        u64::try_from(micros).map_err(|_| AnchorSpecError::ArithmeticOverflow {
            context: "SMPTE 微秒结果超出 u64 范围",
        })
    }

    pub fn from_microseconds(us: u64, fps: FrameRateSpec) -> Result<Self, AnchorSpecError> {
        let (num, den) = fps.rate_fraction();
        let numerator = u128::from(us).checked_mul(u128::from(num)).ok_or(
            AnchorSpecError::ArithmeticOverflow {
                context: "微秒转换为 SMPTE 总帧数",
            },
        )?;
        let divisor = u128::from(den) * u128::from(MICROS_PER_SECOND);
        let total_frames = ((numerator + divisor / 2) / divisor) as u64;
        Self::from_total_frames(total_frames, fps)
    }

    pub fn from_total_frames(
        total_frames: u64,
        fps: FrameRateSpec,
    ) -> Result<Self, AnchorSpecError> {
        let nominal = u64::from(fps.nominal_fps());
        let drop_frame = fps.is_drop_frame();
        let adjusted = if drop_frame {
            let frames_per_10min = 17_982u64;
            let frames_per_min_drop = 1_798u64;
            let d = total_frames / frames_per_10min;
            let m = total_frames % frames_per_10min;
            let extra_mins = if m >= 2 {
                (m - 2) / frames_per_min_drop
            } else {
                0
            };
            total_frames + 18 * d + 2 * extra_mins
        } else {
            total_frames
        };
        let frames = (adjusted % nominal) as u8;
        let total_secs = adjusted / nominal;
        let seconds = (total_secs % 60) as u8;
        let total_mins = total_secs / 60;
        let minutes = (total_mins % 60) as u8;
        let hours_u64 = total_mins / 60;
        if hours_u64 > 23 {
            return Err(AnchorSpecError::InvalidSmpteField {
                field: "小时",
                value: u32::try_from(hours_u64).unwrap_or(u32::MAX),
                limit: 23,
            });
        }
        let tc = Self {
            hours: hours_u64 as u8,
            minutes,
            seconds,
            frames,
            drop_frame,
        };
        tc.validate(fps)?;
        Ok(tc)
    }

    pub fn format_canonical(self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct WallClockTimecode {
    pub hours: u32,
    pub minutes: u8,
    pub seconds: u8,
    pub millis: u16,
}

impl WallClockTimecode {
    pub fn new(hours: u32, minutes: u8, seconds: u8, millis: u16) -> Result<Self, AnchorSpecError> {
        let wc = Self {
            hours,
            minutes,
            seconds,
            millis,
        };
        wc.validate()?;
        Ok(wc)
    }

    pub fn validate(self) -> Result<(), AnchorSpecError> {
        if self.minutes > 59 {
            return Err(AnchorSpecError::InvalidWallClockField {
                field: "分钟",
                value: u32::from(self.minutes),
                limit: 59,
            });
        }
        if self.seconds > 59 {
            return Err(AnchorSpecError::InvalidWallClockField {
                field: "秒",
                value: u32::from(self.seconds),
                limit: 59,
            });
        }
        if self.millis > 999 {
            return Err(AnchorSpecError::InvalidWallClockField {
                field: "毫秒",
                value: u32::from(self.millis),
                limit: 999,
            });
        }
        Ok(())
    }

    pub fn to_microseconds(self) -> Result<u64, AnchorSpecError> {
        self.validate()?;
        let h = u64::from(self.hours).checked_mul(MICROS_PER_HOUR).ok_or(
            AnchorSpecError::ArithmeticOverflow {
                context: "墙钟小时转换为微秒",
            },
        )?;
        let m = u64::from(self.minutes) * MICROS_PER_MINUTE;
        let s = u64::from(self.seconds) * MICROS_PER_SECOND;
        let ms = u64::from(self.millis) * MICROS_PER_MILLI;
        h.checked_add(m)
            .and_then(|v| v.checked_add(s))
            .and_then(|v| v.checked_add(ms))
            .ok_or(AnchorSpecError::ArithmeticOverflow {
                context: "墙钟时间累加为微秒",
            })
    }

    pub fn from_microseconds(us: u64) -> Self {
        let total_ms = (us + MICROS_PER_MILLI / 2) / MICROS_PER_MILLI;
        let millis = (total_ms % 1_000) as u16;
        let total_secs = total_ms / 1_000;
        let seconds = (total_secs % 60) as u8;
        let total_mins = total_secs / 60;
        let minutes = (total_mins % 60) as u8;
        let hours = (total_mins / 60) as u32;
        Self {
            hours,
            minutes,
            seconds,
            millis,
        }
    }

    pub fn format_canonical(self) -> String {
        if self.hours > 0 {
            if self.millis > 0 {
                format!(
                    "{:02}:{:02}:{:02}.{:03}",
                    self.hours, self.minutes, self.seconds, self.millis
                )
            } else {
                format!("{:02}:{:02}:{:02}", self.hours, self.minutes, self.seconds)
            }
        } else if self.millis > 0 {
            format!("{:02}:{:02}.{:03}", self.minutes, self.seconds, self.millis)
        } else {
            format!("{:02}:{:02}", self.minutes, self.seconds)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct BarsBeatsTicks {
    pub bar: u32,
    pub beat: u16,
    pub tick: u16,
}

impl BarsBeatsTicks {
    pub fn new(
        bar: u32,
        beat: u16,
        tick: u16,
        ctx: &TimelineContext,
    ) -> Result<Self, AnchorSpecError> {
        let bbt = Self { bar, beat, tick };
        bbt.validate(ctx)?;
        Ok(bbt)
    }

    pub fn validate(self, ctx: &TimelineContext) -> Result<(), AnchorSpecError> {
        if self.bar == 0 {
            return Err(AnchorSpecError::InvalidBarsBeatsField {
                field: "小节号",
                value: self.bar,
                min: 1,
                max: u32::MAX,
            });
        }
        let max_beat = u32::from(ctx.time_sig_numerator);
        if self.beat == 0 || u32::from(self.beat) > max_beat {
            return Err(AnchorSpecError::InvalidBarsBeatsField {
                field: "拍号内拍次",
                value: u32::from(self.beat),
                min: 1,
                max: max_beat,
            });
        }
        if self.tick >= ctx.ppqn {
            return Err(AnchorSpecError::InvalidBarsBeatsField {
                field: "刻度偏移",
                value: u32::from(self.tick),
                min: 0,
                max: u32::from(ctx.ppqn.saturating_sub(1)),
            });
        }
        Ok(())
    }

    pub fn to_total_ticks(self, ctx: &TimelineContext) -> Result<u64, AnchorSpecError> {
        self.validate(ctx)?;
        let beats_per_bar = u64::from(ctx.time_sig_numerator);
        let ticks_per_beat = u64::from(ctx.ppqn);
        let bar_index = u64::from(self.bar - 1);
        let beat_index = u64::from(self.beat - 1);
        let total_beats = bar_index
            .checked_mul(beats_per_bar)
            .and_then(|v| v.checked_add(beat_index))
            .ok_or(AnchorSpecError::ArithmeticOverflow {
                context: "小节拍次换算总拍数",
            })?;
        total_beats
            .checked_mul(ticks_per_beat)
            .and_then(|v| v.checked_add(u64::from(self.tick)))
            .ok_or(AnchorSpecError::ArithmeticOverflow {
                context: "总拍数换算总刻度",
            })
    }

    pub fn to_microseconds(self, ctx: &TimelineContext) -> Result<u64, AnchorSpecError> {
        let total_ticks = self.to_total_ticks(ctx)?;
        let quarter_us_num = 60_000_000_000u128;
        let beat_us_num =
            quarter_us_num
                .checked_mul(4)
                .ok_or(AnchorSpecError::ArithmeticOverflow {
                    context: "拍号微秒换算分子",
                })?;
        let beat_us_den = u128::from(ctx.bpm_millibpm) * u128::from(ctx.time_sig_denominator);
        let total_num = u128::from(total_ticks).checked_mul(beat_us_num).ok_or(
            AnchorSpecError::ArithmeticOverflow {
                context: "音乐位置刻度换算微秒",
            },
        )?;
        let total_den = beat_us_den * u128::from(ctx.ppqn);
        let micros = (total_num + total_den / 2) / total_den;
        u64::try_from(micros).map_err(|_| AnchorSpecError::ArithmeticOverflow {
            context: "音乐位置微秒超出 u64 范围",
        })
    }

    pub fn from_microseconds(us: u64, ctx: &TimelineContext) -> Result<Self, AnchorSpecError> {
        ctx.validate()?;
        let beat_us_num = 60_000_000_000u128 * 4;
        let beat_us_den = u128::from(ctx.bpm_millibpm) * u128::from(ctx.time_sig_denominator);
        let total_ticks_num = u128::from(us)
            .checked_mul(beat_us_den)
            .and_then(|v| v.checked_mul(u128::from(ctx.ppqn)))
            .ok_or(AnchorSpecError::ArithmeticOverflow {
                context: "微秒换算小节刻度",
            })?;
        let total_ticks = ((total_ticks_num + beat_us_num / 2) / beat_us_num) as u64;
        let ppqn = u64::from(ctx.ppqn);
        let tick = (total_ticks % ppqn) as u16;
        let total_beats = total_ticks / ppqn;
        let beats_per_bar = u64::from(ctx.time_sig_numerator);
        let beat = (total_beats % beats_per_bar) as u16 + 1;
        let bar_u64 = total_beats / beats_per_bar + 1;
        let bar = u32::try_from(bar_u64).map_err(|_| AnchorSpecError::ArithmeticOverflow {
            context: "小节号超出 u32 范围",
        })?;
        let bbt = Self { bar, beat, tick };
        bbt.validate(ctx)?;
        Ok(bbt)
    }

    pub fn format_canonical(self) -> String {
        format!("B{}.{}.{}", self.bar, self.beat, self.tick)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AnchorPosition {
    WallClock(WallClockTimecode),
    Smpte {
        timecode: SmpteTimecode,
        frame_rate: FrameRateSpec,
    },
    BarsBeats(BarsBeatsTicks),
    Sample(u64),
}

impl AnchorPosition {
    pub fn resolve_microseconds(self, ctx: &TimelineContext) -> Result<u64, AnchorSpecError> {
        ctx.validate()?;
        match self {
            Self::WallClock(wc) => wc.to_microseconds(),
            Self::Smpte {
                timecode,
                frame_rate,
            } => timecode.to_microseconds(frame_rate),
            Self::BarsBeats(bbt) => bbt.to_microseconds(ctx),
            Self::Sample(sample_idx) => {
                let scaled = u128::from(sample_idx)
                    .checked_mul(u128::from(MICROS_PER_SECOND))
                    .ok_or(AnchorSpecError::ArithmeticOverflow {
                        context: "采样索引换算微秒",
                    })?;
                let sr = u128::from(ctx.sample_rate_hz);
                let micros = (scaled + sr / 2) / sr;
                u64::try_from(micros).map_err(|_| AnchorSpecError::ArithmeticOverflow {
                    context: "采样索引微秒超出 u64 范围",
                })
            }
        }
    }

    pub fn resolve_sample(self, ctx: &TimelineContext) -> Result<u64, AnchorSpecError> {
        match self {
            Self::Sample(sample_idx) => {
                ctx.validate()?;
                Ok(sample_idx)
            }
            _ => {
                let us = self.resolve_microseconds(ctx)?;
                let scaled = u128::from(us)
                    .checked_mul(u128::from(ctx.sample_rate_hz))
                    .ok_or(AnchorSpecError::ArithmeticOverflow {
                        context: "微秒换算采样索引",
                    })?;
                let samples =
                    (scaled + u128::from(MICROS_PER_SECOND / 2)) / u128::from(MICROS_PER_SECOND);
                u64::try_from(samples).map_err(|_| AnchorSpecError::ArithmeticOverflow {
                    context: "采样索引超出 u64 范围",
                })
            }
        }
    }

    pub fn from_microseconds_preserving_kind(
        self,
        new_us: u64,
        ctx: &TimelineContext,
    ) -> Result<Self, AnchorSpecError> {
        ctx.validate()?;
        match self {
            Self::WallClock(_) => Ok(Self::WallClock(WallClockTimecode::from_microseconds(
                new_us,
            ))),
            Self::Smpte { frame_rate, .. } => {
                let tc = SmpteTimecode::from_microseconds(new_us, frame_rate)?;
                Ok(Self::Smpte {
                    timecode: tc,
                    frame_rate,
                })
            }
            Self::BarsBeats(_) => {
                let bbt = BarsBeatsTicks::from_microseconds(new_us, ctx)?;
                Ok(Self::BarsBeats(bbt))
            }
            Self::Sample(_) => {
                let scaled = u128::from(new_us)
                    .checked_mul(u128::from(ctx.sample_rate_hz))
                    .ok_or(AnchorSpecError::ArithmeticOverflow {
                        context: "平移后微秒换算采样索引",
                    })?;
                let sample =
                    (scaled + u128::from(MICROS_PER_SECOND / 2)) / u128::from(MICROS_PER_SECOND);
                let sample_u64 =
                    u64::try_from(sample).map_err(|_| AnchorSpecError::ArithmeticOverflow {
                        context: "平移后采样索引超出 u64 范围",
                    })?;
                Ok(Self::Sample(sample_u64))
            }
        }
    }

    pub fn format_canonical(self) -> String {
        match self {
            Self::WallClock(wc) => wc.format_canonical(),
            Self::Smpte { timecode, .. } => timecode.format_canonical(),
            Self::BarsBeats(bbt) => bbt.format_canonical(),
            Self::Sample(sample_idx) => format!("S{}", sample_idx),
        }
    }

    fn tag_id(self) -> u8 {
        match self {
            Self::WallClock(_) => 1,
            Self::Smpte { .. } => 2,
            Self::BarsBeats(_) => 3,
            Self::Sample(_) => 4,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AnchorSpan {
    Point(AnchorPosition),
    Range {
        start: AnchorPosition,
        end: AnchorPosition,
    },
}

impl AnchorSpan {
    pub fn resolve_bounds_us(self, ctx: &TimelineContext) -> Result<(u64, u64), AnchorSpecError> {
        match self {
            Self::Point(pos) => {
                let us = pos.resolve_microseconds(ctx)?;
                Ok((us, us))
            }
            Self::Range { start, end } => {
                let start_us = start.resolve_microseconds(ctx)?;
                let end_us = end.resolve_microseconds(ctx)?;
                if end_us < start_us {
                    return Err(AnchorSpecError::InvertedAnchorRange { start_us, end_us });
                }
                Ok((start_us, end_us))
            }
        }
    }

    pub fn is_range(self) -> bool {
        matches!(self, Self::Range { .. })
    }

    pub fn format_canonical(self) -> String {
        match self {
            Self::Point(p) => p.format_canonical(),
            Self::Range { start, end } => {
                format!("{}-{}", start.format_canonical(), end.format_canonical())
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TimelineContext {
    pub sample_rate_hz: u32,
    pub frame_rate: FrameRateSpec,
    pub bpm_millibpm: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub ppqn: u16,
    pub project_duration_us: Option<u64>,
}

impl Default for TimelineContext {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            frame_rate: FrameRateSpec::Fps25,
            bpm_millibpm: 120_000,
            time_sig_numerator: 4,
            time_sig_denominator: 4,
            ppqn: 960,
            project_duration_us: None,
        }
    }
}

impl TimelineContext {
    pub fn validate(&self) -> Result<(), AnchorSpecError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(AnchorSpecError::InvalidTimelineContext {
                reason: format!(
                    "采样率 {} Hz 超出允许范围（{}..={} Hz）",
                    self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                ),
            });
        }
        if self.bpm_millibpm < MIN_MILLIBPM || self.bpm_millibpm > MAX_MILLIBPM {
            return Err(AnchorSpecError::InvalidTimelineContext {
                reason: format!(
                    "曲速 {} 毫拍/分超出允许范围（{}..={}）",
                    self.bpm_millibpm, MIN_MILLIBPM, MAX_MILLIBPM
                ),
            });
        }
        if self.time_sig_numerator == 0 || self.time_sig_numerator > 32 {
            return Err(AnchorSpecError::InvalidTimelineContext {
                reason: format!(
                    "拍号分子 {} 无效，必须位于 1..=32 之间",
                    self.time_sig_numerator
                ),
            });
        }
        if !matches!(self.time_sig_denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(AnchorSpecError::InvalidTimelineContext {
                reason: format!(
                    "拍号分母 {} 无效，必须为 1/2/4/8/16/32 之一",
                    self.time_sig_denominator
                ),
            });
        }
        if self.ppqn < MIN_PPQN || self.ppqn > MAX_PPQN {
            return Err(AnchorSpecError::InvalidTimelineContext {
                reason: format!(
                    "每四分音符刻度数 {} 超出允许范围（{}..={}）",
                    self.ppqn, MIN_PPQN, MAX_PPQN
                ),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ParserConfig {
    pub max_document_bytes: usize,
    pub max_anchors_per_doc: usize,
    pub allow_out_of_bounds_warning: bool,
    pub strict_syntax: bool,
    pub dedupe_same_line_identical_span: bool,
}

impl Default for ParserConfig {
    fn default() -> Self {
        Self {
            max_document_bytes: 2 * 1024 * 1024,
            max_anchors_per_doc: 16_384,
            allow_out_of_bounds_warning: true,
            strict_syntax: false,
            dedupe_same_line_identical_span: true,
        }
    }
}

impl ParserConfig {
    pub fn validate(&self) -> Result<(), AnchorSpecError> {
        if self.max_document_bytes == 0 {
            return Err(AnchorSpecError::InvalidParserConfig {
                reason: "单篇工程笔记最大字节数必须大于 0".to_string(),
            });
        }
        if self.max_anchors_per_doc == 0 {
            return Err(AnchorSpecError::InvalidParserConfig {
                reason: "单篇工程笔记最大锚点数量必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AnchorSyntaxKind {
    BracketTimecode,
    AtTimecode,
    MarkdownLinkAnchor,
}

impl AnchorSyntaxKind {
    fn tag_id(self) -> u8 {
        match self {
            Self::BracketTimecode => 1,
            Self::AtTimecode => 2,
            Self::MarkdownLinkAnchor => 3,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum NotePriority {
    Low,
    Normal,
    High,
    Critical,
}

impl NotePriority {
    fn tag_id(self) -> u8 {
        match self {
            Self::Low => 1,
            Self::Normal => 2,
            Self::High => 3,
            Self::Critical => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Low => "低",
            Self::Normal => "普通",
            Self::High => "高",
            Self::Critical => "紧急",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TaskCheckboxState {
    None,
    Pending,
    Completed,
}

impl TaskCheckboxState {
    fn tag_id(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Pending => 1,
            Self::Completed => 2,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ParseDiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParseDiagnostic {
    pub line_number: usize,
    pub column: usize,
    pub severity: ParseDiagnosticSeverity,
    pub message: String,
    pub raw_fragment: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HeadingNode {
    pub heading_id: u64,
    pub level: u8,
    pub title: String,
    pub slug: String,
    pub line_number: usize,
    pub parent_heading_id: Option<u64>,
    pub breadcrumb: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AnchorEntry {
    pub anchor_id: u64,
    pub document_id: String,
    pub line_number: usize,
    pub byte_start: usize,
    pub byte_end: usize,
    pub raw_token: String,
    pub syntax_kind: AnchorSyntaxKind,
    pub label: String,
    pub span: AnchorSpan,
    pub start_us: u64,
    pub end_us: u64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub heading_id: Option<u64>,
    pub heading_path: Vec<String>,
    pub tags: BTreeSet<String>,
    pub track_refs: BTreeSet<String>,
    pub checkbox: TaskCheckboxState,
    pub priority: NotePriority,
    pub snippet: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParsedDocumentReport {
    pub document_id: String,
    pub revision: u64,
    pub content_checksum: u64,
    pub line_count: usize,
    pub headings: Vec<HeadingNode>,
    pub anchors: Vec<AnchorEntry>,
    pub diagnostics: Vec<ParseDiagnostic>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SeekDirection {
    Any,
    Backward,
    Forward,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct AnchorQueryFilter {
    pub document_ids: BTreeSet<String>,
    pub time_window_us: Option<(u64, u64)>,
    pub required_tags: BTreeSet<String>,
    pub any_tags: BTreeSet<String>,
    pub track_refs: BTreeSet<String>,
    pub checkbox_filter: Option<TaskCheckboxState>,
    pub min_priority: Option<NotePriority>,
    pub keyword: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RippleEditOp {
    InsertTime { at_us: u64, delta_us: u64 },
    DeleteTime { start_us: u64, end_us: u64 },
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RippleAnchorAction {
    Unchanged,
    Shifted,
    Clamped,
    OrphanedInDeletedRange,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RipplePlanItem {
    pub anchor_id: u64,
    pub document_id: String,
    pub line_number: usize,
    pub byte_start: usize,
    pub byte_end: usize,
    pub old_token: String,
    pub new_token: String,
    pub old_start_us: u64,
    pub old_end_us: u64,
    pub new_start_us: u64,
    pub new_end_us: u64,
    pub action: RippleAnchorAction,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TimelineMarkerProjection {
    pub marker_id: u64,
    pub position_us: u64,
    pub duration_us: u64,
    pub title: String,
    pub color_hint: String,
    pub source_document_id: String,
    pub source_line: usize,
    pub priority: NotePriority,
    pub completed: bool,
    pub tags: BTreeSet<String>,
    pub track_refs: BTreeSet<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IndexedDocumentMeta {
    pub document_id: String,
    pub revision: u64,
    pub content_checksum: u64,
    pub line_count: usize,
    pub heading_count: usize,
    pub anchor_count: usize,
    pub diagnostic_count: usize,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IndexSnapshot {
    pub timeline_context: TimelineContext,
    pub documents: BTreeMap<String, IndexedDocumentMeta>,
    pub anchors: BTreeMap<u64, AnchorEntry>,
    pub checksum: u64,
}

impl IndexSnapshot {
    pub fn verify_integrity(&self) -> Result<(), AnchorSpecError> {
        let computed =
            compute_snapshot_checksum(&self.timeline_context, &self.documents, &self.anchors);
        if computed != self.checksum {
            return Err(AnchorSpecError::SnapshotChecksumMismatch {
                expected: self.checksum,
                actual: computed,
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AnchorMovement {
    pub anchor_id: u64,
    pub document_id: String,
    pub old_start_us: u64,
    pub new_start_us: u64,
    pub old_end_us: u64,
    pub new_end_us: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SnapshotDiff {
    pub added_documents: BTreeSet<String>,
    pub removed_documents: BTreeSet<String>,
    pub updated_documents: BTreeSet<String>,
    pub added_anchor_ids: BTreeSet<u64>,
    pub removed_anchor_ids: BTreeSet<u64>,
    pub moved_anchors: Vec<AnchorMovement>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AnchorSpecError {
    EmptyDocumentId,
    DocumentNotFound {
        document_id: String,
    },
    DocumentTooLarge {
        document_id: String,
        size_bytes: usize,
        max_bytes: usize,
    },
    TooManyAnchors {
        document_id: String,
        count: usize,
        max_count: usize,
    },
    InvalidTimelineContext {
        reason: String,
    },
    InvalidParserConfig {
        reason: String,
    },
    InvalidSmpteField {
        field: &'static str,
        value: u32,
        limit: u32,
    },
    DropFrameRateMismatch {
        frame_rate: FrameRateSpec,
    },
    IllegalDropFrameBoundary {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    InvalidWallClockField {
        field: &'static str,
        value: u32,
        limit: u32,
    },
    InvalidBarsBeatsField {
        field: &'static str,
        value: u32,
        min: u32,
        max: u32,
    },
    InvertedAnchorRange {
        start_us: u64,
        end_us: u64,
    },
    MalformedTimecodeToken {
        line_number: usize,
        token: String,
        reason: String,
    },
    AnchorOutOfProjectBounds {
        line_number: usize,
        position_us: u64,
        project_duration_us: u64,
    },
    InvalidQueryWindow {
        start_us: u64,
        end_us: u64,
    },
    InvalidRippleOperation {
        reason: String,
    },
    RipplePatchOutOfBounds {
        byte_start: usize,
        byte_end: usize,
        markdown_len: usize,
    },
    RipplePatchOverlap {
        previous_start: usize,
        current_end: usize,
    },
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for AnchorSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDocumentId => write!(f, "工程笔记文档标识不能为空"),
            Self::DocumentNotFound { document_id } => {
                write!(f, "未找到标识为「{}」的工程笔记文档", document_id)
            }
            Self::DocumentTooLarge {
                document_id,
                size_bytes,
                max_bytes,
            } => write!(
                f,
                "工程笔记文档「{}」体积为 {} 字节，超过上限 {} 字节",
                document_id, size_bytes, max_bytes
            ),
            Self::TooManyAnchors {
                document_id,
                count,
                max_count,
            } => write!(
                f,
                "工程笔记文档「{}」包含 {} 个时间码锚点，超过单文档上限 {}",
                document_id, count, max_count
            ),
            Self::InvalidTimelineContext { reason } => {
                write!(f, "时间轴上下文配置无效：{}", reason)
            }
            Self::InvalidParserConfig { reason } => {
                write!(f, "解析器配置无效：{}", reason)
            }
            Self::InvalidSmpteField {
                field,
                value,
                limit,
            } => write!(
                f,
                "SMPTE 时间码字段「{}」数值 {} 超出合法上限 {}",
                field, value, limit
            ),
            Self::DropFrameRateMismatch { frame_rate } => write!(
                f,
                "丢帧时间码标记与当前帧率「{}」不兼容",
                frame_rate.label_zh()
            ),
            Self::IllegalDropFrameBoundary {
                hours,
                minutes,
                seconds,
                frames,
            } => write!(
                f,
                "丢帧时间码 {:02}:{:02}:{:02};{:02} 落在非整十分钟的丢帧禁用边界（00/01 帧）",
                hours, minutes, seconds, frames
            ),
            Self::InvalidWallClockField {
                field,
                value,
                limit,
            } => write!(
                f,
                "墙钟时间码字段「{}」数值 {} 超出合法上限 {}",
                field, value, limit
            ),
            Self::InvalidBarsBeatsField {
                field,
                value,
                min,
                max,
            } => write!(
                f,
                "小节拍次字段「{}」数值 {} 不在允许范围 {}..={} 内",
                field, value, min, max
            ),
            Self::InvertedAnchorRange { start_us, end_us } => write!(
                f,
                "时间码区间锚点起止倒置：起点 {} 微秒晚于终点 {} 微秒",
                start_us, end_us
            ),
            Self::MalformedTimecodeToken {
                line_number,
                token,
                reason,
            } => write!(
                f,
                "第 {} 行时间码锚点「{}」格式非法：{}",
                line_number, token, reason
            ),
            Self::AnchorOutOfProjectBounds {
                line_number,
                position_us,
                project_duration_us,
            } => write!(
                f,
                "第 {} 行时间码位置 {} 微秒超出工程总时长 {} 微秒",
                line_number, position_us, project_duration_us
            ),
            Self::InvalidQueryWindow { start_us, end_us } => write!(
                f,
                "查询时间窗口非法：起点 {} 微秒晚于终点 {} 微秒",
                start_us, end_us
            ),
            Self::InvalidRippleOperation { reason } => {
                write!(f, "波纹时间轴平移操作无效：{}", reason)
            }
            Self::RipplePatchOutOfBounds {
                byte_start,
                byte_end,
                markdown_len,
            } => write!(
                f,
                "波纹写回补丁字节区间 [{}..{}] 超出文档长度 {} 或未对齐 UTF-8 字符边界",
                byte_start, byte_end, markdown_len
            ),
            Self::RipplePatchOverlap {
                previous_start,
                current_end,
            } => write!(
                f,
                "波纹写回补丁存在重叠区间：后置起点 {} 早于前置终点 {}",
                previous_start, current_end
            ),
            Self::SnapshotChecksumMismatch { expected, actual } => write!(
                f,
                "锚点索引快照完整性校验失败：期望校验和 {:#018x}，实际计算 {:#018x}",
                expected, actual
            ),
            Self::ArithmeticOverflow { context } => {
                write!(f, "时间码数值计算发生算术溢出：{}", context)
            }
        }
    }
}

impl std::error::Error for AnchorSpecError {}

#[derive(Clone, Debug)]
struct StoredDocument {
    meta: IndexedDocumentMeta,
    markdown: String,
    headings: Vec<HeadingNode>,
    anchor_ids: Vec<u64>,
    diagnostics: Vec<ParseDiagnostic>,
}

#[derive(Clone, Debug)]
pub struct ProjectNotesAnchorIndex {
    timeline_context: TimelineContext,
    parser_config: ParserConfig,
    documents: BTreeMap<String, StoredDocument>,
    anchors: BTreeMap<u64, AnchorEntry>,
    by_start_us: BTreeMap<u64, BTreeSet<u64>>,
    by_tag: BTreeMap<String, BTreeSet<u64>>,
    by_track: BTreeMap<String, BTreeSet<u64>>,
    pending_task_ids: BTreeSet<u64>,
}

impl ProjectNotesAnchorIndex {
    pub fn new(
        timeline_context: TimelineContext,
        parser_config: ParserConfig,
    ) -> Result<Self, AnchorSpecError> {
        timeline_context.validate()?;
        parser_config.validate()?;
        Ok(Self {
            timeline_context,
            parser_config,
            documents: BTreeMap::new(),
            anchors: BTreeMap::new(),
            by_start_us: BTreeMap::new(),
            by_tag: BTreeMap::new(),
            by_track: BTreeMap::new(),
            pending_task_ids: BTreeSet::new(),
        })
    }

    pub fn timeline_context(&self) -> TimelineContext {
        self.timeline_context
    }

    pub fn parser_config(&self) -> ParserConfig {
        self.parser_config
    }

    pub fn document_count(&self) -> usize {
        self.documents.len()
    }

    pub fn anchor_count(&self) -> usize {
        self.anchors.len()
    }

    pub fn get_anchor(&self, anchor_id: u64) -> Option<&AnchorEntry> {
        self.anchors.get(&anchor_id)
    }

    pub fn document_meta(&self, document_id: &str) -> Option<&IndexedDocumentMeta> {
        self.documents.get(document_id).map(|d| &d.meta)
    }

    pub fn document_headings(&self, document_id: &str) -> Option<&[HeadingNode]> {
        self.documents
            .get(document_id)
            .map(|d| d.headings.as_slice())
    }

    pub fn document_diagnostics(&self, document_id: &str) -> Option<&[ParseDiagnostic]> {
        self.documents
            .get(document_id)
            .map(|d| d.diagnostics.as_slice())
    }

    pub fn upsert_document(
        &mut self,
        document_id: &str,
        markdown: &str,
        revision: u64,
    ) -> Result<ParsedDocumentReport, AnchorSpecError> {
        let report = parse_markdown_document(
            document_id,
            markdown,
            revision,
            &self.timeline_context,
            &self.parser_config,
        )?;
        if self.documents.contains_key(document_id) {
            self.remove_document_internal(document_id);
        }
        let mut anchor_ids = Vec::with_capacity(report.anchors.len());
        for anchor in &report.anchors {
            anchor_ids.push(anchor.anchor_id);
            self.insert_anchor_into_indices(anchor.clone());
        }
        let meta = IndexedDocumentMeta {
            document_id: report.document_id.clone(),
            revision: report.revision,
            content_checksum: report.content_checksum,
            line_count: report.line_count,
            heading_count: report.headings.len(),
            anchor_count: report.anchors.len(),
            diagnostic_count: report.diagnostics.len(),
        };
        self.documents.insert(
            report.document_id.clone(),
            StoredDocument {
                meta,
                markdown: markdown.to_string(),
                headings: report.headings.clone(),
                anchor_ids,
                diagnostics: report.diagnostics.clone(),
            },
        );
        Ok(report)
    }

    pub fn remove_document(&mut self, document_id: &str) -> Result<usize, AnchorSpecError> {
        if document_id.trim().is_empty() {
            return Err(AnchorSpecError::EmptyDocumentId);
        }
        if !self.documents.contains_key(document_id) {
            return Err(AnchorSpecError::DocumentNotFound {
                document_id: document_id.to_string(),
            });
        }
        Ok(self.remove_document_internal(document_id))
    }

    pub fn update_timeline_context(
        &mut self,
        new_context: TimelineContext,
    ) -> Result<usize, AnchorSpecError> {
        new_context.validate()?;
        let cached_docs: Vec<(String, String, u64)> = self
            .documents
            .iter()
            .map(|(id, doc)| (id.clone(), doc.markdown.clone(), doc.meta.revision))
            .collect();
        let mut rebuilt = Self::new(new_context, self.parser_config)?;
        for (doc_id, markdown, revision) in cached_docs {
            rebuilt.upsert_document(&doc_id, &markdown, revision)?;
        }
        let total = rebuilt.anchor_count();
        *self = rebuilt;
        Ok(total)
    }

    pub fn query_by_time_range(
        &self,
        start_us: u64,
        end_us: u64,
    ) -> Result<Vec<&AnchorEntry>, AnchorSpecError> {
        if end_us < start_us {
            return Err(AnchorSpecError::InvalidQueryWindow { start_us, end_us });
        }
        let mut matched: Vec<&AnchorEntry> = Vec::new();
        for (&anchor_start, ids) in self.by_start_us.range(..=end_us) {
            let _ = anchor_start;
            for id in ids {
                if let Some(entry) = self.anchors.get(id)
                    && entry.end_us >= start_us
                {
                    matched.push(entry);
                }
            }
        }
        sort_anchor_refs(&mut matched);
        Ok(matched)
    }

    pub fn nearest_anchor(
        &self,
        position_us: u64,
        direction: SeekDirection,
    ) -> Option<&AnchorEntry> {
        match direction {
            SeekDirection::Backward => {
                let mut best: Option<&AnchorEntry> = None;
                for (_, ids) in self.by_start_us.range(..=position_us).rev() {
                    for id in ids {
                        if let Some(entry) = self.anchors.get(id) {
                            match best {
                                None => best = Some(entry),
                                Some(curr) => {
                                    if anchor_sort_key(entry) > anchor_sort_key(curr) {
                                        best = Some(entry);
                                    }
                                }
                            }
                        }
                    }
                    if best.is_some() {
                        break;
                    }
                }
                best
            }
            SeekDirection::Forward => {
                let mut best: Option<&AnchorEntry> = None;
                for (_, ids) in self.by_start_us.range(position_us..) {
                    for id in ids {
                        if let Some(entry) = self.anchors.get(id) {
                            match best {
                                None => best = Some(entry),
                                Some(curr) => {
                                    if anchor_sort_key(entry) < anchor_sort_key(curr) {
                                        best = Some(entry);
                                    }
                                }
                            }
                        }
                    }
                    if best.is_some() {
                        break;
                    }
                }
                best
            }
            SeekDirection::Any => {
                let back = self.nearest_anchor(position_us, SeekDirection::Backward);
                let fwd = self.nearest_anchor(position_us, SeekDirection::Forward);
                match (back, fwd) {
                    (None, None) => None,
                    (Some(b), None) => Some(b),
                    (None, Some(f)) => Some(f),
                    (Some(b), Some(f)) => {
                        let dist_b = position_us.saturating_sub(b.start_us);
                        let dist_f = f.start_us.saturating_sub(position_us);
                        if dist_b <= dist_f { Some(b) } else { Some(f) }
                    }
                }
            }
        }
    }

    pub fn query_filtered(
        &self,
        filter: &AnchorQueryFilter,
    ) -> Result<Vec<&AnchorEntry>, AnchorSpecError> {
        if let Some((start_us, end_us)) = filter.time_window_us
            && end_us < start_us
        {
            return Err(AnchorSpecError::InvalidQueryWindow { start_us, end_us });
        }
        let keyword_lower = filter
            .keyword
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);
        let mut results: Vec<&AnchorEntry> = Vec::new();
        for entry in self.anchors.values() {
            if !filter.document_ids.is_empty() && !filter.document_ids.contains(&entry.document_id)
            {
                continue;
            }
            if let Some((w_start, w_end)) = filter.time_window_us
                && (entry.end_us < w_start || entry.start_us > w_end)
            {
                continue;
            }
            if !filter.required_tags.is_empty()
                && !filter
                    .required_tags
                    .iter()
                    .all(|tag| entry.tags.contains(tag))
            {
                continue;
            }
            if !filter.any_tags.is_empty()
                && !filter.any_tags.iter().any(|tag| entry.tags.contains(tag))
            {
                continue;
            }
            if !filter.track_refs.is_empty()
                && !filter
                    .track_refs
                    .iter()
                    .any(|trk| entry.track_refs.contains(trk))
            {
                continue;
            }
            if let Some(cb) = filter.checkbox_filter
                && entry.checkbox != cb
            {
                continue;
            }
            if let Some(min_p) = filter.min_priority
                && entry.priority < min_p
            {
                continue;
            }
            if let Some(kw) = &keyword_lower {
                let in_label = entry.label.to_lowercase().contains(kw);
                let in_snippet = entry.snippet.to_lowercase().contains(kw);
                let in_heading = entry
                    .heading_path
                    .iter()
                    .any(|h| h.to_lowercase().contains(kw));
                if !in_label && !in_snippet && !in_heading {
                    continue;
                }
            }
            results.push(entry);
        }
        sort_anchor_refs(&mut results);
        Ok(results)
    }

    pub fn pending_tasks_by_timeline(&self) -> Vec<&AnchorEntry> {
        let mut results: Vec<&AnchorEntry> = self
            .pending_task_ids
            .iter()
            .filter_map(|id| self.anchors.get(id))
            .collect();
        sort_anchor_refs(&mut results);
        results
    }

    pub fn list_tags_with_counts(&self) -> BTreeMap<String, usize> {
        self.by_tag
            .iter()
            .map(|(tag, ids)| (tag.clone(), ids.len()))
            .collect()
    }

    pub fn list_tracks_with_counts(&self) -> BTreeMap<String, usize> {
        self.by_track
            .iter()
            .map(|(trk, ids)| (trk.clone(), ids.len()))
            .collect()
    }

    pub fn plan_ripple_edit(
        &self,
        op: RippleEditOp,
    ) -> Result<Vec<RipplePlanItem>, AnchorSpecError> {
        match op {
            RippleEditOp::InsertTime { delta_us, .. } => {
                if delta_us == 0 {
                    return Err(AnchorSpecError::InvalidRippleOperation {
                        reason: "插入时长必须大于 0 微秒".to_string(),
                    });
                }
            }
            RippleEditOp::DeleteTime { start_us, end_us } => {
                if end_us <= start_us {
                    return Err(AnchorSpecError::InvalidRippleOperation {
                        reason: format!(
                            "删除区间终点 {} 微秒必须严格大于起点 {} 微秒",
                            end_us, start_us
                        ),
                    });
                }
            }
        }
        let mut plans = Vec::new();
        for entry in self.anchors.values() {
            let (new_start_us, new_end_us, action) =
                compute_ripple_bounds(entry.start_us, entry.end_us, op)?;
            let new_token = if action == RippleAnchorAction::Unchanged
                || action == RippleAnchorAction::OrphanedInDeletedRange
            {
                entry.raw_token.clone()
            } else {
                format_rewritten_token(entry, new_start_us, new_end_us, &self.timeline_context)?
            };
            plans.push(RipplePlanItem {
                anchor_id: entry.anchor_id,
                document_id: entry.document_id.clone(),
                line_number: entry.line_number,
                byte_start: entry.byte_start,
                byte_end: entry.byte_end,
                old_token: entry.raw_token.clone(),
                new_token,
                old_start_us: entry.start_us,
                old_end_us: entry.end_us,
                new_start_us,
                new_end_us,
                action,
            });
        }
        plans.sort_by(|a, b| {
            a.document_id
                .cmp(&b.document_id)
                .then_with(|| a.byte_start.cmp(&b.byte_start))
                .then_with(|| a.anchor_id.cmp(&b.anchor_id))
        });
        Ok(plans)
    }

    pub fn export_timeline_markers(
        &self,
        filter: &AnchorQueryFilter,
    ) -> Result<Vec<TimelineMarkerProjection>, AnchorSpecError> {
        let entries = self.query_filtered(filter)?;
        let mut markers = Vec::with_capacity(entries.len());
        for entry in entries {
            let color_hint = match entry.priority {
                NotePriority::Critical => "red",
                NotePriority::High => "orange",
                NotePriority::Normal => {
                    if entry.checkbox == TaskCheckboxState::Pending {
                        "amber"
                    } else if entry.checkbox == TaskCheckboxState::Completed {
                        "green"
                    } else {
                        "blue"
                    }
                }
                NotePriority::Low => "slate",
            };
            let title = if !entry.label.is_empty() {
                entry.label.clone()
            } else if !entry.snippet.is_empty() {
                entry.snippet.clone()
            } else {
                entry.span.format_canonical()
            };
            markers.push(TimelineMarkerProjection {
                marker_id: entry.anchor_id,
                position_us: entry.start_us,
                duration_us: entry.end_us.saturating_sub(entry.start_us),
                title,
                color_hint: color_hint.to_string(),
                source_document_id: entry.document_id.clone(),
                source_line: entry.line_number,
                priority: entry.priority,
                completed: entry.checkbox == TaskCheckboxState::Completed,
                tags: entry.tags.clone(),
                track_refs: entry.track_refs.clone(),
            });
        }
        Ok(markers)
    }

    pub fn snapshot(&self) -> IndexSnapshot {
        let documents: BTreeMap<String, IndexedDocumentMeta> = self
            .documents
            .iter()
            .map(|(k, v)| (k.clone(), v.meta.clone()))
            .collect();
        let checksum = compute_snapshot_checksum(&self.timeline_context, &documents, &self.anchors);
        IndexSnapshot {
            timeline_context: self.timeline_context,
            documents,
            anchors: self.anchors.clone(),
            checksum,
        }
    }

    pub fn render_summary_zh(&self) -> String {
        let snap = self.snapshot();
        format!(
            "工程笔记时间码锚点索引摘要：文档 {} 篇，锚点 {} 条，待办 {} 条，标签 {} 个，关联轨道 {} 条，帧率 {}，采样率 {} Hz，校验和 {:#018x}",
            self.documents.len(),
            self.anchors.len(),
            self.pending_task_ids.len(),
            self.by_tag.len(),
            self.by_track.len(),
            self.timeline_context.frame_rate.label_zh(),
            self.timeline_context.sample_rate_hz,
            snap.checksum
        )
    }

    fn insert_anchor_into_indices(&mut self, entry: AnchorEntry) {
        let id = entry.anchor_id;
        self.by_start_us
            .entry(entry.start_us)
            .or_default()
            .insert(id);
        for tag in &entry.tags {
            self.by_tag.entry(tag.clone()).or_default().insert(id);
        }
        for trk in &entry.track_refs {
            self.by_track.entry(trk.clone()).or_default().insert(id);
        }
        if entry.checkbox == TaskCheckboxState::Pending {
            self.pending_task_ids.insert(id);
        }
        self.anchors.insert(id, entry);
    }

    fn remove_document_internal(&mut self, document_id: &str) -> usize {
        let Some(stored) = self.documents.remove(document_id) else {
            return 0;
        };
        let removed_count = stored.anchor_ids.len();
        for id in stored.anchor_ids {
            if let Some(entry) = self.anchors.remove(&id) {
                if let Some(set) = self.by_start_us.get_mut(&entry.start_us) {
                    set.remove(&id);
                    if set.is_empty() {
                        self.by_start_us.remove(&entry.start_us);
                    }
                }
                for tag in &entry.tags {
                    if let Some(set) = self.by_tag.get_mut(tag) {
                        set.remove(&id);
                        if set.is_empty() {
                            self.by_tag.remove(tag);
                        }
                    }
                }
                for trk in &entry.track_refs {
                    if let Some(set) = self.by_track.get_mut(trk) {
                        set.remove(&id);
                        if set.is_empty() {
                            self.by_track.remove(trk);
                        }
                    }
                }
                self.pending_task_ids.remove(&id);
            }
        }
        removed_count
    }
}

pub fn apply_ripple_to_markdown(
    markdown: &str,
    plans: &[RipplePlanItem],
) -> Result<String, AnchorSpecError> {
    let mut editable: Vec<&RipplePlanItem> = plans
        .iter()
        .filter(|p| {
            matches!(
                p.action,
                RippleAnchorAction::Shifted | RippleAnchorAction::Clamped
            ) && p.old_token != p.new_token
        })
        .collect();
    editable.sort_by(|a, b| {
        b.byte_start
            .cmp(&a.byte_start)
            .then_with(|| b.byte_end.cmp(&a.byte_end))
    });
    let mut result = markdown.to_string();
    let mut last_start: Option<usize> = None;
    for item in editable {
        if item.byte_start > item.byte_end
            || item.byte_end > markdown.len()
            || !markdown.is_char_boundary(item.byte_start)
            || !markdown.is_char_boundary(item.byte_end)
        {
            return Err(AnchorSpecError::RipplePatchOutOfBounds {
                byte_start: item.byte_start,
                byte_end: item.byte_end,
                markdown_len: markdown.len(),
            });
        }
        if let Some(prev_start) = last_start
            && item.byte_end > prev_start
        {
            return Err(AnchorSpecError::RipplePatchOverlap {
                previous_start: prev_start,
                current_end: item.byte_end,
            });
        }
        result.replace_range(item.byte_start..item.byte_end, &item.new_token);
        last_start = Some(item.byte_start);
    }
    Ok(result)
}

pub fn diff_snapshots(before: &IndexSnapshot, after: &IndexSnapshot) -> SnapshotDiff {
    let mut added_documents = BTreeSet::new();
    let mut removed_documents = BTreeSet::new();
    let mut updated_documents = BTreeSet::new();

    for (doc_id, after_meta) in &after.documents {
        match before.documents.get(doc_id) {
            None => {
                added_documents.insert(doc_id.clone());
            }
            Some(before_meta) => {
                if before_meta.content_checksum != after_meta.content_checksum
                    || before_meta.revision != after_meta.revision
                {
                    updated_documents.insert(doc_id.clone());
                }
            }
        }
    }
    for doc_id in before.documents.keys() {
        if !after.documents.contains_key(doc_id) {
            removed_documents.insert(doc_id.clone());
        }
    }

    let mut added_anchor_ids = BTreeSet::new();
    let mut removed_anchor_ids = BTreeSet::new();
    let mut moved_anchors = Vec::new();

    for (&id, after_entry) in &after.anchors {
        match before.anchors.get(&id) {
            None => {
                added_anchor_ids.insert(id);
            }
            Some(before_entry) => {
                if before_entry.start_us != after_entry.start_us
                    || before_entry.end_us != after_entry.end_us
                {
                    moved_anchors.push(AnchorMovement {
                        anchor_id: id,
                        document_id: after_entry.document_id.clone(),
                        old_start_us: before_entry.start_us,
                        new_start_us: after_entry.start_us,
                        old_end_us: before_entry.end_us,
                        new_end_us: after_entry.end_us,
                    });
                }
            }
        }
    }
    for &id in before.anchors.keys() {
        if !after.anchors.contains_key(&id) {
            removed_anchor_ids.insert(id);
        }
    }
    moved_anchors.sort_by(|a, b| {
        a.document_id
            .cmp(&b.document_id)
            .then_with(|| a.new_start_us.cmp(&b.new_start_us))
            .then_with(|| a.anchor_id.cmp(&b.anchor_id))
    });

    SnapshotDiff {
        added_documents,
        removed_documents,
        updated_documents,
        added_anchor_ids,
        removed_anchor_ids,
        moved_anchors,
    }
}

pub fn parse_markdown_document(
    document_id: &str,
    markdown: &str,
    revision: u64,
    ctx: &TimelineContext,
    cfg: &ParserConfig,
) -> Result<ParsedDocumentReport, AnchorSpecError> {
    if document_id.trim().is_empty() {
        return Err(AnchorSpecError::EmptyDocumentId);
    }
    ctx.validate()?;
    cfg.validate()?;
    if markdown.len() > cfg.max_document_bytes {
        return Err(AnchorSpecError::DocumentTooLarge {
            document_id: document_id.to_string(),
            size_bytes: markdown.len(),
            max_bytes: cfg.max_document_bytes,
        });
    }

    let content_checksum = fnv1a_bytes(markdown.as_bytes());
    let mut headings: Vec<HeadingNode> = Vec::new();
    let mut heading_stack: Vec<(u8, u64, String)> = Vec::new();
    let mut anchors: Vec<AnchorEntry> = Vec::new();
    let mut diagnostics: Vec<ParseDiagnostic> = Vec::new();
    let mut in_fence: Option<(char, usize)> = None;
    let mut line_count: usize = 0;

    let mut offset = 0usize;
    for raw_line in markdown.split_inclusive('\n') {
        line_count += 1;
        let line_no_nl = raw_line.trim_end_matches(['\r', '\n']);
        let trimmed_start = line_no_nl.trim_start();

        if let Some((fence_ch, fence_len)) = detect_fence_marker(trimmed_start) {
            match in_fence {
                None => {
                    in_fence = Some((fence_ch, fence_len));
                    offset += raw_line.len();
                    continue;
                }
                Some((open_ch, open_len)) => {
                    if fence_ch == open_ch && fence_len >= open_len {
                        in_fence = None;
                    }
                    offset += raw_line.len();
                    continue;
                }
            }
        }

        if in_fence.is_some() {
            offset += raw_line.len();
            continue;
        }

        if let Some((level, title)) = parse_heading_line(trimmed_start) {
            while let Some((top_level, _, _)) = heading_stack.last() {
                if *top_level >= level {
                    heading_stack.pop();
                } else {
                    break;
                }
            }
            let parent_heading_id = heading_stack.last().map(|(_, id, _)| *id);
            let mut breadcrumb: Vec<String> =
                heading_stack.iter().map(|(_, _, t)| t.clone()).collect();
            breadcrumb.push(title.clone());
            let slug = slugify_heading(&title);
            let heading_id = compute_heading_id(document_id, line_count, level, &title);
            heading_stack.push((level, heading_id, title.clone()));
            headings.push(HeadingNode {
                heading_id,
                level,
                title,
                slug,
                line_number: line_count,
                parent_heading_id,
                breadcrumb,
            });
            offset += raw_line.len();
            continue;
        }

        let current_heading_id = heading_stack.last().map(|(_, id, _)| *id);
        let current_heading_path: Vec<String> =
            heading_stack.iter().map(|(_, _, t)| t.clone()).collect();

        let code_ranges = find_inline_code_ranges(line_no_nl);
        let checkbox = detect_checkbox_state(trimmed_start);
        let priority = detect_line_priority(line_no_nl, &code_ranges);
        let tags = extract_line_tags(line_no_nl, &code_ranges);
        let track_refs = extract_line_track_refs(line_no_nl, &code_ranges);
        let snippet = line_no_nl.trim().to_string();

        let candidates = extract_line_anchor_candidates(
            line_no_nl,
            &code_ranges,
            line_count,
            ctx,
            cfg,
            &mut diagnostics,
        )?;

        let mut seen_line_spans: BTreeSet<(u64, u64)> = BTreeSet::new();
        for cand in candidates {
            let (start_us, end_us) = match cand.span.resolve_bounds_us(ctx) {
                Ok(bounds) => bounds,
                Err(err) => {
                    if cfg.strict_syntax {
                        return Err(err);
                    }
                    diagnostics.push(ParseDiagnostic {
                        line_number: line_count,
                        column: cand.line_byte_start + 1,
                        severity: ParseDiagnosticSeverity::Error,
                        message: err.to_string(),
                        raw_fragment: cand.raw_token,
                    });
                    continue;
                }
            };

            if let Some(limit_us) = ctx.project_duration_us
                && end_us > limit_us
            {
                if !cfg.allow_out_of_bounds_warning {
                    return Err(AnchorSpecError::AnchorOutOfProjectBounds {
                        line_number: line_count,
                        position_us: end_us,
                        project_duration_us: limit_us,
                    });
                }
                diagnostics.push(ParseDiagnostic {
                    line_number: line_count,
                    column: cand.line_byte_start + 1,
                    severity: ParseDiagnosticSeverity::Warning,
                    message: format!(
                        "时间码锚点终点 {} 微秒超出当前工程总时长 {} 微秒",
                        end_us, limit_us
                    ),
                    raw_fragment: cand.raw_token.clone(),
                });
            }

            if cfg.dedupe_same_line_identical_span && !seen_line_spans.insert((start_us, end_us)) {
                diagnostics.push(ParseDiagnostic {
                    line_number: line_count,
                    column: cand.line_byte_start + 1,
                    severity: ParseDiagnosticSeverity::Info,
                    message: format!("同行存在重复时间码锚点「{}」，已按配置去重", cand.raw_token),
                    raw_fragment: cand.raw_token,
                });
                continue;
            }

            if anchors.len() >= cfg.max_anchors_per_doc {
                return Err(AnchorSpecError::TooManyAnchors {
                    document_id: document_id.to_string(),
                    count: anchors.len() + 1,
                    max_count: cfg.max_anchors_per_doc,
                });
            }

            let start_sample = match cand.span {
                AnchorSpan::Point(p) => p.resolve_sample(ctx)?,
                AnchorSpan::Range { start, .. } => start.resolve_sample(ctx)?,
            };
            let end_sample = match cand.span {
                AnchorSpan::Point(_) => start_sample,
                AnchorSpan::Range { end, .. } => end.resolve_sample(ctx)?,
            };
            let byte_start = offset + cand.line_byte_start;
            let byte_end = offset + cand.line_byte_end;
            let anchor_id = compute_anchor_id(
                document_id,
                line_count,
                cand.line_byte_start,
                cand.syntax_kind,
                start_us,
                end_us,
            );
            let label = if !cand.explicit_label.is_empty() {
                cand.explicit_label
            } else {
                derive_inline_label(line_no_nl, cand.line_byte_start, cand.line_byte_end)
            };

            anchors.push(AnchorEntry {
                anchor_id,
                document_id: document_id.to_string(),
                line_number: line_count,
                byte_start,
                byte_end,
                raw_token: cand.raw_token,
                syntax_kind: cand.syntax_kind,
                label,
                span: cand.span,
                start_us,
                end_us,
                start_sample,
                end_sample,
                heading_id: current_heading_id,
                heading_path: current_heading_path.clone(),
                tags: tags.clone(),
                track_refs: track_refs.clone(),
                checkbox,
                priority,
                snippet: snippet.clone(),
            });
        }

        offset += raw_line.len();
    }

    if markdown.is_empty() {
        line_count = 0;
    }

    Ok(ParsedDocumentReport {
        document_id: document_id.to_string(),
        revision,
        content_checksum,
        line_count,
        headings,
        anchors,
        diagnostics,
    })
}

pub fn parse_span_expression(
    expr: &str,
    ctx: &TimelineContext,
    line_number: usize,
) -> Result<AnchorSpan, AnchorSpecError> {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return Err(AnchorSpecError::MalformedTimecodeToken {
            line_number,
            token: expr.to_string(),
            reason: "时间码表达式为空".to_string(),
        });
    }
    if let Some((left, right)) = split_range_expression(trimmed) {
        let start = parse_position_expression(left, ctx, line_number)?;
        let end = parse_position_expression(right, ctx, line_number)?;
        let span = AnchorSpan::Range { start, end };
        let _ = span.resolve_bounds_us(ctx)?;
        Ok(span)
    } else {
        let pos = parse_position_expression(trimmed, ctx, line_number)?;
        Ok(AnchorSpan::Point(pos))
    }
}

pub fn parse_position_expression(
    expr: &str,
    ctx: &TimelineContext,
    line_number: usize,
) -> Result<AnchorPosition, AnchorSpecError> {
    let s = expr.trim();
    if s.is_empty() {
        return Err(AnchorSpecError::MalformedTimecodeToken {
            line_number,
            token: expr.to_string(),
            reason: "时间码内容为空".to_string(),
        });
    }
    if let Some(rest) = s.strip_prefix('B').or_else(|| s.strip_prefix('b')) {
        return parse_bbt_body(rest, ctx, line_number, s).map(AnchorPosition::BarsBeats);
    }
    if let Some(rest) = s.strip_prefix("bbt:") {
        return parse_bbt_body(rest, ctx, line_number, s).map(AnchorPosition::BarsBeats);
    }
    if let Some(rest) = s.strip_prefix('S').or_else(|| s.strip_prefix('s')) {
        let clean = rest.strip_prefix(':').unwrap_or(rest);
        if !clean.is_empty() && clean.bytes().all(|b| b.is_ascii_digit()) {
            let sample =
                clean
                    .parse::<u64>()
                    .map_err(|_| AnchorSpecError::MalformedTimecodeToken {
                        line_number,
                        token: s.to_string(),
                        reason: "采样索引整数溢出或非法".to_string(),
                    })?;
            return Ok(AnchorPosition::Sample(sample));
        }
    }
    if let Some(rest) = s.strip_prefix("sample:") {
        if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
            let sample =
                rest.parse::<u64>()
                    .map_err(|_| AnchorSpecError::MalformedTimecodeToken {
                        line_number,
                        token: s.to_string(),
                        reason: "采样索引整数溢出或非法".to_string(),
                    })?;
            return Ok(AnchorPosition::Sample(sample));
        }
    }
    let clean = s.strip_prefix("tc:").unwrap_or(s);
    if looks_like_smpte(clean) {
        let tc = parse_smpte_body(clean, ctx.frame_rate, line_number)?;
        return Ok(AnchorPosition::Smpte {
            timecode: tc,
            frame_rate: ctx.frame_rate,
        });
    }
    if clean.contains(':') {
        let wc = parse_wall_clock_body(clean, line_number)?;
        return Ok(AnchorPosition::WallClock(wc));
    }
    Err(AnchorSpecError::MalformedTimecodeToken {
        line_number,
        token: s.to_string(),
        reason: "无法识别的时间码格式，支持 MM:SS(.mmm)、HH:MM:SS:FF、B小节.拍.刻度 与 S采样点"
            .to_string(),
    })
}

struct LineAnchorCandidate {
    line_byte_start: usize,
    line_byte_end: usize,
    raw_token: String,
    syntax_kind: AnchorSyntaxKind,
    explicit_label: String,
    span: AnchorSpan,
}

fn extract_line_anchor_candidates(
    line: &str,
    code_ranges: &[(usize, usize)],
    line_number: usize,
    ctx: &TimelineContext,
    cfg: &ParserConfig,
    diagnostics: &mut Vec<ParseDiagnostic>,
) -> Result<Vec<LineAnchorCandidate>, AnchorSpecError> {
    let mut results: Vec<LineAnchorCandidate> = Vec::new();
    let mut occupied: Vec<(usize, usize)> = Vec::new();
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        if is_in_ranges(i, code_ranges) {
            i += 1;
            continue;
        }

        if bytes[i] == b'[' {
            if let Some(close_bracket) = find_byte_from(bytes, b']', i + 1) {
                if close_bracket + 1 < len && bytes[close_bracket + 1] == b'(' {
                    if let Some(close_paren) = find_byte_from(bytes, b')', close_bracket + 2) {
                        let label_text = &line[i + 1..close_bracket];
                        let target_text = line[close_bracket + 2..close_paren].trim();
                        if let Some(scheme_body) = strip_anchor_link_scheme(target_text) {
                            let raw_token = line[i..=close_paren].to_string();
                            match parse_span_expression(scheme_body, ctx, line_number) {
                                Ok(span) => {
                                    occupied.push((i, close_paren + 1));
                                    results.push(LineAnchorCandidate {
                                        line_byte_start: i,
                                        line_byte_end: close_paren + 1,
                                        raw_token,
                                        syntax_kind: AnchorSyntaxKind::MarkdownLinkAnchor,
                                        explicit_label: label_text.trim().to_string(),
                                        span,
                                    });
                                }
                                Err(err) => {
                                    if cfg.strict_syntax {
                                        return Err(err);
                                    }
                                    diagnostics.push(ParseDiagnostic {
                                        line_number,
                                        column: i + 1,
                                        severity: ParseDiagnosticSeverity::Error,
                                        message: err.to_string(),
                                        raw_fragment: raw_token,
                                    });
                                }
                            }
                            i = close_paren + 1;
                            continue;
                        }
                    }
                }

                let inner = line[i + 1..close_bracket].trim();
                if looks_like_anchor_candidate(inner) {
                    let raw_token = line[i..=close_bracket].to_string();
                    match parse_span_expression(inner, ctx, line_number) {
                        Ok(span) => {
                            occupied.push((i, close_bracket + 1));
                            results.push(LineAnchorCandidate {
                                line_byte_start: i,
                                line_byte_end: close_bracket + 1,
                                raw_token,
                                syntax_kind: AnchorSyntaxKind::BracketTimecode,
                                explicit_label: String::new(),
                                span,
                            });
                        }
                        Err(err) => {
                            if cfg.strict_syntax {
                                return Err(err);
                            }
                            diagnostics.push(ParseDiagnostic {
                                line_number,
                                column: i + 1,
                                severity: ParseDiagnosticSeverity::Error,
                                message: err.to_string(),
                                raw_fragment: raw_token,
                            });
                        }
                    }
                    i = close_bracket + 1;
                    continue;
                }
            }
        }

        if bytes[i] == b'@' && !is_in_ranges(i, &occupied) {
            let prev_is_word = i > 0
                && (bytes[i - 1].is_ascii_alphanumeric()
                    || bytes[i - 1] == b'_'
                    || bytes[i - 1] == b'.');
            if !prev_is_word {
                let mut end = i + 1;
                while end < len && is_at_anchor_char(bytes[end]) {
                    end += 1;
                }
                while end > i + 1 && matches!(bytes[end - 1], b'.' | b',' | b':' | b';' | b'-') {
                    end -= 1;
                }
                let inner = &line[i + 1..end];
                if looks_like_anchor_candidate(inner) {
                    let raw_token = line[i..end].to_string();
                    match parse_span_expression(inner, ctx, line_number) {
                        Ok(span) => {
                            occupied.push((i, end));
                            results.push(LineAnchorCandidate {
                                line_byte_start: i,
                                line_byte_end: end,
                                raw_token,
                                syntax_kind: AnchorSyntaxKind::AtTimecode,
                                explicit_label: String::new(),
                                span,
                            });
                        }
                        Err(err) => {
                            if cfg.strict_syntax {
                                return Err(err);
                            }
                            diagnostics.push(ParseDiagnostic {
                                line_number,
                                column: i + 1,
                                severity: ParseDiagnosticSeverity::Error,
                                message: err.to_string(),
                                raw_fragment: raw_token,
                            });
                        }
                    }
                    i = end;
                    continue;
                }
            }
        }

        i += 1;
    }

    Ok(results)
}

fn strip_anchor_link_scheme(target: &str) -> Option<&str> {
    if let Some(rest) = target.strip_prefix("tc:") {
        Some(rest)
    } else if target.starts_with("bbt:") || target.starts_with("sample:") {
        Some(target)
    } else {
        None
    }
}

fn looks_like_anchor_candidate(inner: &str) -> bool {
    if inner.is_empty() || inner.len() > 64 {
        return false;
    }
    if inner == "x" || inner == "X" || inner == " " || inner == "!" {
        return false;
    }
    let bytes = inner.as_bytes();
    let has_digit = bytes.iter().any(u8::is_ascii_digit);
    if !has_digit {
        return false;
    }
    if inner.contains(':') || inner.contains(';') {
        return bytes[0].is_ascii_digit();
    }
    if matches!(bytes[0], b'B' | b'b') && bytes.len() >= 2 && bytes[1].is_ascii_digit() {
        return inner.contains('.');
    }
    if matches!(bytes[0], b'S' | b's') && bytes.len() >= 2 && bytes[1].is_ascii_digit() {
        return bytes[1..]
            .iter()
            .all(|b| b.is_ascii_digit() || *b == b'-' || *b == b'S' || *b == b's');
    }
    false
}

fn is_at_anchor_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b':' | b';' | b'.' | b'-')
}

fn split_range_expression(expr: &str) -> Option<(&str, &str)> {
    let idx = expr.find('-')?;
    let left = expr[..idx].trim();
    let right = expr[idx + 1..].trim();
    if left.is_empty() || right.is_empty() || right.contains('-') {
        return None;
    }
    Some((left, right))
}

fn looks_like_smpte(s: &str) -> bool {
    let sep_count = s.bytes().filter(|&b| b == b':' || b == b';').count();
    sep_count == 3 && !s.contains('.')
}

fn parse_smpte_body(
    s: &str,
    fps: FrameRateSpec,
    line_number: usize,
) -> Result<SmpteTimecode, AnchorSpecError> {
    let drop_frame = s.contains(';');
    let parts: Vec<&str> = s.split([':', ';']).collect();
    if parts.len() != 4 {
        return Err(AnchorSpecError::MalformedTimecodeToken {
            line_number,
            token: s.to_string(),
            reason: "SMPTE 时间码必须包含 4 段（HH:MM:SS:FF 或 HH:MM:SS;FF）".to_string(),
        });
    }
    let hours = parse_u8_part(parts[0], "小时", s, line_number)?;
    let minutes = parse_u8_part(parts[1], "分钟", s, line_number)?;
    let seconds = parse_u8_part(parts[2], "秒", s, line_number)?;
    let frames = parse_u8_part(parts[3], "帧", s, line_number)?;
    SmpteTimecode::new(hours, minutes, seconds, frames, drop_frame, fps)
}

fn parse_wall_clock_body(
    s: &str,
    line_number: usize,
) -> Result<WallClockTimecode, AnchorSpecError> {
    let (time_part, millis) = if let Some((left, right)) = s.split_once('.') {
        if right.is_empty() || right.len() > 3 || !right.bytes().all(|b| b.is_ascii_digit()) {
            return Err(AnchorSpecError::MalformedTimecodeToken {
                line_number,
                token: s.to_string(),
                reason: "毫秒小数段必须为 1 到 3 位数字".to_string(),
            });
        }
        let raw_ms = right
            .parse::<u16>()
            .map_err(|_| AnchorSpecError::MalformedTimecodeToken {
                line_number,
                token: s.to_string(),
                reason: "毫秒小数段解析失败".to_string(),
            })?;
        let scaled_ms = match right.len() {
            1 => raw_ms * 100,
            2 => raw_ms * 10,
            _ => raw_ms,
        };
        (left, scaled_ms)
    } else {
        (s, 0u16)
    };

    let parts: Vec<&str> = time_part.split(':').collect();
    match parts.len() {
        2 => {
            let minutes = parse_u8_part(parts[0], "分钟", s, line_number)?;
            let seconds = parse_u8_part(parts[1], "秒", s, line_number)?;
            WallClockTimecode::new(0, minutes, seconds, millis)
        }
        3 => {
            let hours =
                parts[0]
                    .parse::<u32>()
                    .map_err(|_| AnchorSpecError::MalformedTimecodeToken {
                        line_number,
                        token: s.to_string(),
                        reason: "小时字段必须为非负整数".to_string(),
                    })?;
            let minutes = parse_u8_part(parts[1], "分钟", s, line_number)?;
            let seconds = parse_u8_part(parts[2], "秒", s, line_number)?;
            WallClockTimecode::new(hours, minutes, seconds, millis)
        }
        _ => Err(AnchorSpecError::MalformedTimecodeToken {
            line_number,
            token: s.to_string(),
            reason: "墙钟时间码必须为 MM:SS(.mmm) 或 HH:MM:SS(.mmm)".to_string(),
        }),
    }
}

fn parse_bbt_body(
    rest: &str,
    ctx: &TimelineContext,
    line_number: usize,
    raw_full: &str,
) -> Result<BarsBeatsTicks, AnchorSpecError> {
    let parts: Vec<&str> = rest.split(['.', ':']).collect();
    if parts.len() != 2 && parts.len() != 3 {
        return Err(AnchorSpecError::MalformedTimecodeToken {
            line_number,
            token: raw_full.to_string(),
            reason: "小节拍次格式必须为 B小节.拍 或 B小节.拍.刻度".to_string(),
        });
    }
    let bar = parts[0]
        .parse::<u32>()
        .map_err(|_| AnchorSpecError::MalformedTimecodeToken {
            line_number,
            token: raw_full.to_string(),
            reason: "小节号必须为正整数".to_string(),
        })?;
    let beat = parts[1]
        .parse::<u16>()
        .map_err(|_| AnchorSpecError::MalformedTimecodeToken {
            line_number,
            token: raw_full.to_string(),
            reason: "拍次必须为正整数".to_string(),
        })?;
    let tick = if parts.len() == 3 {
        parts[2]
            .parse::<u16>()
            .map_err(|_| AnchorSpecError::MalformedTimecodeToken {
                line_number,
                token: raw_full.to_string(),
                reason: "刻度偏移必须为非负整数".to_string(),
            })?
    } else {
        0u16
    };
    BarsBeatsTicks::new(bar, beat, tick, ctx)
}

fn parse_u8_part(
    part: &str,
    field_name: &'static str,
    full_token: &str,
    line_number: usize,
) -> Result<u8, AnchorSpecError> {
    if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AnchorSpecError::MalformedTimecodeToken {
            line_number,
            token: full_token.to_string(),
            reason: format!("字段「{}」包含非数字字符", field_name),
        });
    }
    part.parse::<u8>()
        .map_err(|_| AnchorSpecError::MalformedTimecodeToken {
            line_number,
            token: full_token.to_string(),
            reason: format!("字段「{}」数值超出 u8 范围", field_name),
        })
}

fn detect_fence_marker(trimmed: &str) -> Option<(char, usize)> {
    let first = trimmed.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let count = trimmed.chars().take_while(|&c| c == first).count();
    if count >= 3 {
        Some((first, count))
    } else {
        None
    }
}

fn parse_heading_line(trimmed: &str) -> Option<(u8, String)> {
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = &trimmed[hashes..];
    if !rest.starts_with(' ') && !rest.starts_with('\t') {
        return None;
    }
    let title = rest.trim().trim_end_matches('#').trim().to_string();
    if title.is_empty() {
        return None;
    }
    Some((hashes as u8, title))
}

fn slugify_heading(title: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in title.chars() {
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                slug.push(lower);
            }
            prev_dash = false;
        } else if (ch.is_whitespace() || ch == '-' || ch == '_') && !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    slug
}

fn find_inline_code_ranges(line: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        if bytes[i] == b'`' {
            let start = i;
            let mut ticks = 0usize;
            while i < len && bytes[i] == b'`' {
                ticks += 1;
                i += 1;
            }
            let mut j = i;
            let mut closed = false;
            while j < len {
                if bytes[j] == b'`' {
                    let mut close_ticks = 0usize;
                    while j + close_ticks < len && bytes[j + close_ticks] == b'`' {
                        close_ticks += 1;
                    }
                    if close_ticks == ticks {
                        ranges.push((start, j + close_ticks));
                        i = j + close_ticks;
                        closed = true;
                        break;
                    }
                    j += close_ticks;
                } else {
                    j += 1;
                }
            }
            if !closed {
                i = start + ticks;
            }
        } else {
            i += 1;
        }
    }
    ranges
}

fn is_in_ranges(idx: usize, ranges: &[(usize, usize)]) -> bool {
    ranges.iter().any(|&(s, e)| idx >= s && idx < e)
}

fn find_byte_from(bytes: &[u8], needle: u8, start: usize) -> Option<usize> {
    bytes
        .get(start..)?
        .iter()
        .position(|&b| b == needle)
        .map(|p| start + p)
}

fn detect_checkbox_state(trimmed: &str) -> TaskCheckboxState {
    let after_bullet = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .or_else(|| trimmed.strip_prefix("+ "));
    let Some(rest) = after_bullet else {
        return TaskCheckboxState::None;
    };
    if rest.starts_with("[ ]") {
        TaskCheckboxState::Pending
    } else if rest.starts_with("[x]") || rest.starts_with("[X]") {
        TaskCheckboxState::Completed
    } else {
        TaskCheckboxState::None
    }
}

fn detect_line_priority(line: &str, code_ranges: &[(usize, usize)]) -> NotePriority {
    let lower = line.to_lowercase();
    if contains_outside_code(&lower, "!p0", code_ranges)
        || contains_outside_code(&lower, "[!]", code_ranges)
    {
        NotePriority::Critical
    } else if contains_outside_code(&lower, "!p1", code_ranges) {
        NotePriority::High
    } else if contains_outside_code(&lower, "!p3", code_ranges) {
        NotePriority::Low
    } else {
        NotePriority::Normal
    }
}

fn contains_outside_code(haystack: &str, needle: &str, code_ranges: &[(usize, usize)]) -> bool {
    let mut start = 0usize;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        if !is_in_ranges(abs, code_ranges) {
            return true;
        }
        start = abs + needle.len();
    }
    false
}

fn extract_line_tags(line: &str, code_ranges: &[(usize, usize)]) -> BTreeSet<String> {
    let mut tags = BTreeSet::new();
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        if bytes[i] == b'#' && !is_in_ranges(i, code_ranges) {
            let prev_ok = i == 0 || bytes[i - 1].is_ascii_whitespace() || bytes[i - 1] == b'(';
            if prev_ok {
                let start = i + 1;
                let mut end = start;
                while end < len
                    && (bytes[end].is_ascii_alphanumeric()
                        || bytes[end] == b'-'
                        || bytes[end] == b'_')
                {
                    end += 1;
                }
                if end > start {
                    tags.insert(line[start..end].to_lowercase());
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    tags
}

fn extract_line_track_refs(line: &str, code_ranges: &[(usize, usize)]) -> BTreeSet<String> {
    let mut tracks = BTreeSet::new();
    for prefix in ["trk:", "track:"] {
        let mut search_from = 0usize;
        while let Some(pos) = line[search_from..].find(prefix) {
            let abs = search_from + pos;
            if !is_in_ranges(abs, code_ranges) {
                let prev_ok = abs == 0
                    || line.as_bytes()[abs - 1].is_ascii_whitespace()
                    || line.as_bytes()[abs - 1] == b'(';
                if prev_ok {
                    let val_start = abs + prefix.len();
                    let bytes = line.as_bytes();
                    let mut val_end = val_start;
                    while val_end < bytes.len()
                        && (bytes[val_end].is_ascii_alphanumeric()
                            || bytes[val_end] == b'-'
                            || bytes[val_end] == b'_')
                    {
                        val_end += 1;
                    }
                    if val_end > val_start {
                        tracks.insert(line[val_start..val_end].to_lowercase());
                    }
                }
            }
            search_from = abs + prefix.len();
        }
    }
    tracks
}

fn derive_inline_label(line: &str, token_start: usize, token_end: usize) -> String {
    let after = line[token_end..].trim();
    if !after.is_empty() {
        return after.trim_start_matches(['-', ':', ' ']).trim().to_string();
    }
    let before = line[..token_start].trim();
    before
        .trim_start_matches(['-', '*', '+', ' '])
        .trim()
        .to_string()
}

fn compute_ripple_bounds(
    start_us: u64,
    end_us: u64,
    op: RippleEditOp,
) -> Result<(u64, u64, RippleAnchorAction), AnchorSpecError> {
    match op {
        RippleEditOp::InsertTime { at_us, delta_us } => {
            if end_us < at_us {
                Ok((start_us, end_us, RippleAnchorAction::Unchanged))
            } else if start_us >= at_us {
                let new_start =
                    start_us
                        .checked_add(delta_us)
                        .ok_or(AnchorSpecError::ArithmeticOverflow {
                            context: "波纹插入平移锚点起点",
                        })?;
                let new_end =
                    end_us
                        .checked_add(delta_us)
                        .ok_or(AnchorSpecError::ArithmeticOverflow {
                            context: "波纹插入平移锚点终点",
                        })?;
                Ok((new_start, new_end, RippleAnchorAction::Shifted))
            } else {
                let new_end =
                    end_us
                        .checked_add(delta_us)
                        .ok_or(AnchorSpecError::ArithmeticOverflow {
                            context: "波纹插入扩展区间终点",
                        })?;
                Ok((start_us, new_end, RippleAnchorAction::Shifted))
            }
        }
        RippleEditOp::DeleteTime {
            start_us: del_start,
            end_us: del_end,
        } => {
            let del_len = del_end - del_start;
            if end_us <= del_start {
                Ok((start_us, end_us, RippleAnchorAction::Unchanged))
            } else if start_us >= del_end {
                Ok((
                    start_us - del_len,
                    end_us - del_len,
                    RippleAnchorAction::Shifted,
                ))
            } else if start_us >= del_start && end_us <= del_end {
                Ok((
                    del_start,
                    del_start,
                    RippleAnchorAction::OrphanedInDeletedRange,
                ))
            } else if start_us < del_start && end_us > del_end {
                Ok((start_us, end_us - del_len, RippleAnchorAction::Clamped))
            } else if start_us < del_start {
                Ok((start_us, del_start, RippleAnchorAction::Clamped))
            } else {
                Ok((del_start, end_us - del_len, RippleAnchorAction::Clamped))
            }
        }
    }
}

fn format_rewritten_token(
    entry: &AnchorEntry,
    new_start_us: u64,
    new_end_us: u64,
    ctx: &TimelineContext,
) -> Result<String, AnchorSpecError> {
    let new_span = match entry.span {
        AnchorSpan::Point(pos) => {
            AnchorSpan::Point(pos.from_microseconds_preserving_kind(new_start_us, ctx)?)
        }
        AnchorSpan::Range { start, end } => AnchorSpan::Range {
            start: start.from_microseconds_preserving_kind(new_start_us, ctx)?,
            end: end.from_microseconds_preserving_kind(new_end_us, ctx)?,
        },
    };
    let canonical = new_span.format_canonical();
    match entry.syntax_kind {
        AnchorSyntaxKind::BracketTimecode => Ok(format!("[{}]", canonical)),
        AnchorSyntaxKind::AtTimecode => Ok(format!("@{}", canonical)),
        AnchorSyntaxKind::MarkdownLinkAnchor => {
            let scheme_target = match new_span {
                AnchorSpan::Point(AnchorPosition::BarsBeats(bbt)) => {
                    format!("bbt:{}.{}.{}", bbt.bar, bbt.beat, bbt.tick)
                }
                AnchorSpan::Point(AnchorPosition::Sample(s)) => format!("sample:{}", s),
                _ => format!("tc:{}", canonical),
            };
            Ok(format!("[{}]({})", entry.label, scheme_target))
        }
    }
}

fn anchor_sort_key(entry: &AnchorEntry) -> (u64, u64, &str, usize, usize, u64) {
    (
        entry.start_us,
        entry.end_us,
        entry.document_id.as_str(),
        entry.line_number,
        entry.byte_start,
        entry.anchor_id,
    )
}

fn sort_anchor_refs(entries: &mut Vec<&AnchorEntry>) {
    entries.sort_by(|a, b| anchor_sort_key(a).cmp(&anchor_sort_key(b)));
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_bytes(bytes: &[u8]) -> u64 {
    fnv1a_update(FNV1A_OFFSET_BASIS, bytes)
}

fn compute_heading_id(document_id: &str, line_number: usize, level: u8, title: &str) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_update(h, b"heading:");
    h = fnv1a_update(h, document_id.as_bytes());
    h = fnv1a_update(h, &(line_number as u64).to_le_bytes());
    h = fnv1a_update(h, &[level]);
    h = fnv1a_update(h, title.as_bytes());
    h
}

fn compute_anchor_id(
    document_id: &str,
    line_number: usize,
    line_byte_start: usize,
    syntax_kind: AnchorSyntaxKind,
    start_us: u64,
    end_us: u64,
) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_update(h, b"anchor:");
    h = fnv1a_update(h, document_id.as_bytes());
    h = fnv1a_update(h, &(line_number as u64).to_le_bytes());
    h = fnv1a_update(h, &(line_byte_start as u64).to_le_bytes());
    h = fnv1a_update(h, &[syntax_kind.tag_id()]);
    h = fnv1a_update(h, &start_us.to_le_bytes());
    h = fnv1a_update(h, &end_us.to_le_bytes());
    h
}

fn compute_snapshot_checksum(
    ctx: &TimelineContext,
    documents: &BTreeMap<String, IndexedDocumentMeta>,
    anchors: &BTreeMap<u64, AnchorEntry>,
) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_update(h, b"snapshot-v1:");
    h = fnv1a_update(h, &ctx.sample_rate_hz.to_le_bytes());
    h = fnv1a_update(h, &[ctx.frame_rate.tag_id()]);
    h = fnv1a_update(h, &ctx.bpm_millibpm.to_le_bytes());
    h = fnv1a_update(h, &[ctx.time_sig_numerator, ctx.time_sig_denominator]);
    h = fnv1a_update(h, &ctx.ppqn.to_le_bytes());
    if let Some(dur) = ctx.project_duration_us {
        h = fnv1a_update(h, &[1]);
        h = fnv1a_update(h, &dur.to_le_bytes());
    } else {
        h = fnv1a_update(h, &[0]);
    }
    for (doc_id, meta) in documents {
        h = fnv1a_update(h, doc_id.as_bytes());
        h = fnv1a_update(h, &meta.revision.to_le_bytes());
        h = fnv1a_update(h, &meta.content_checksum.to_le_bytes());
        h = fnv1a_update(h, &(meta.anchor_count as u64).to_le_bytes());
    }
    for (&id, entry) in anchors {
        h = fnv1a_update(h, &id.to_le_bytes());
        h = fnv1a_update(h, entry.document_id.as_bytes());
        h = fnv1a_update(h, &(entry.line_number as u64).to_le_bytes());
        h = fnv1a_update(h, &entry.start_us.to_le_bytes());
        h = fnv1a_update(h, &entry.end_us.to_le_bytes());
        h = fnv1a_update(h, &[entry.syntax_kind.tag_id()]);
        h = fnv1a_update(h, &[entry.checkbox.tag_id()]);
        h = fnv1a_update(h, &[entry.priority.tag_id()]);
        match entry.span {
            AnchorSpan::Point(p) => {
                h = fnv1a_update(h, &[1, p.tag_id()]);
            }
            AnchorSpan::Range { start, end } => {
                h = fnv1a_update(h, &[2, start.tag_id(), end.tag_id()]);
            }
        }
        for tag in &entry.tags {
            h = fnv1a_update(h, tag.as_bytes());
        }
        for trk in &entry.track_refs {
            h = fnv1a_update(h, trk.as_bytes());
        }
    }
    h
}

#[cfg(test)]
mod tests;
