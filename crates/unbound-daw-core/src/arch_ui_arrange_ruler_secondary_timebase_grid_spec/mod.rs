use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub enum RulerTimebaseError {
    InvalidSampleRate {
        sample_rate: u32,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidTempoBpm {
        bpm: f64,
    },
    InvalidViewportRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidPixelWidth {
        width_px: f64,
    },
    InvalidSpacing {
        min_major_px: f64,
        min_minor_px: f64,
        min_sub_px: f64,
    },
    InvalidLaneHeight {
        primary_px: f32,
        secondary_px: f32,
    },
    MissingInitialEvent {
        kind: &'static str,
    },
    PrimarySecondaryConflict {
        timebase: TimebaseKind,
    },
    NegativeTimeSeconds {
        seconds: f64,
    },
    CannotRemoveInitialEvent {
        kind: &'static str,
    },
    UnknownPreset {
        name: String,
    },
    EmptyPresetName,
    TickOutOfRange {
        tick: u64,
    },
}

impl fmt::Display for RulerTimebaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate } => {
                write!(f, "采样率无效：{sample_rate}，允许范围为 8000 至 384000")
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符刻度数无效：{ppq}，允许范围为 24 至 9600")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号无效：{numerator}/{denominator}，分子需在 1 至 64 之间且分母需为 2 的幂（1 至 64）"
                )
            }
            Self::InvalidTempoBpm { bpm } => {
                write!(
                    f,
                    "速度值无效：{bpm} BPM，允许范围为 20.0 至 999.0 且须为有限数"
                )
            }
            Self::InvalidViewportRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "视口刻度范围无效：起始 {start_tick} 必须小于结束 {end_tick}"
                )
            }
            Self::InvalidPixelWidth { width_px } => {
                write!(f, "视口像素宽度无效：{width_px}，必须大于 0 且为有限数")
            }
            Self::InvalidSpacing {
                min_major_px,
                min_minor_px,
                min_sub_px,
            } => {
                write!(
                    f,
                    "标尺最小间距配置无效：主刻度 {min_major_px}px、次刻度 {min_minor_px}px、细分刻度 {min_sub_px}px 需为正有限数且满足递减关系"
                )
            }
            Self::InvalidLaneHeight {
                primary_px,
                secondary_px,
            } => {
                write!(
                    f,
                    "标尺轨道高度无效：主轨道 {primary_px}px、副轨道 {secondary_px}px 需为有限数且满足最小高度要求"
                )
            }
            Self::MissingInitialEvent { kind } => {
                write!(f, "缺少位于第 0 刻度的初始{kind}事件")
            }
            Self::PrimarySecondaryConflict { timebase } => {
                write!(
                    f,
                    "主副标尺不能同时使用相同的时基类型：{}",
                    timebase.display_name()
                )
            }
            Self::NegativeTimeSeconds { seconds } => {
                write!(f, "时间秒数无效：{seconds}，不能为负数或非有限数")
            }
            Self::CannotRemoveInitialEvent { kind } => {
                write!(f, "不能删除位于第 0 刻度的初始{kind}事件")
            }
            Self::UnknownPreset { name } => {
                write!(f, "未找到指定的标尺预设：{name}")
            }
            Self::EmptyPresetName => {
                write!(f, "标尺预设名称不能为空")
            }
            Self::TickOutOfRange { tick } => {
                write!(f, "刻度值超出可表示范围：{tick}")
            }
        }
    }
}

impl std::error::Error for RulerTimebaseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimebaseKind {
    BarsBeats,
    MinutesSeconds,
    SecondsMillis,
    Samples,
    SmpteTimecode,
}

impl TimebaseKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::BarsBeats => "小节/拍",
            Self::MinutesSeconds => "分:秒",
            Self::SecondsMillis => "秒.毫秒",
            Self::Samples => "采样点",
            Self::SmpteTimecode => "SMPTE 时间码",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::BarsBeats => "bars_beats",
            Self::MinutesSeconds => "minutes_seconds",
            Self::SecondsMillis => "seconds_millis",
            Self::Samples => "samples",
            Self::SmpteTimecode => "smpte_timecode",
        }
    }

    pub fn is_musical(self) -> bool {
        matches!(self, Self::BarsBeats)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmpteFrameRate {
    Fps24,
    Fps25,
    Fps2997NonDrop,
    Fps2997Drop,
    Fps30,
    Fps50,
    Fps5994,
    Fps60,
}

impl SmpteFrameRate {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997NonDrop | Self::Fps2997Drop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994 | Self::Fps60 => 60,
        }
    }

    pub fn exact_fps(self) -> f64 {
        match self {
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps2997NonDrop | Self::Fps2997Drop => 30_000.0 / 1001.0,
            Self::Fps30 => 30.0,
            Self::Fps50 => 50.0,
            Self::Fps5994 => 60_000.0 / 1001.0,
            Self::Fps60 => 60.0,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps24 => "24 fps",
            Self::Fps25 => "25 fps",
            Self::Fps2997NonDrop => "29.97 NDF",
            Self::Fps2997Drop => "29.97 DF",
            Self::Fps30 => "30 fps",
            Self::Fps50 => "50 fps",
            Self::Fps5994 => "59.94 fps",
            Self::Fps60 => "60 fps",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GridDivision {
    Adaptive,
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    TripletQuarter,
    TripletEighth,
    TripletSixteenth,
}

impl GridDivision {
    pub fn step_ticks(self, ppq: u32, signature: TimeSignature) -> Option<u64> {
        let quarter = u64::from(ppq);
        match self {
            Self::Adaptive => None,
            Self::Whole => Some(signature.ticks_per_bar(ppq)),
            Self::Half => Some(quarter.saturating_mul(2)),
            Self::Quarter => Some(quarter),
            Self::Eighth => Some((quarter / 2).max(1)),
            Self::Sixteenth => Some((quarter / 4).max(1)),
            Self::ThirtySecond => Some((quarter / 8).max(1)),
            Self::TripletQuarter => Some((quarter.saturating_mul(2) / 3).max(1)),
            Self::TripletEighth => Some((quarter / 3).max(1)),
            Self::TripletSixteenth => Some((quarter / 6).max(1)),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Adaptive => "自适应",
            Self::Whole => "整小节",
            Self::Half => "1/2 音符",
            Self::Quarter => "1/4 音符",
            Self::Eighth => "1/8 音符",
            Self::Sixteenth => "1/16 音符",
            Self::ThirtySecond => "1/32 音符",
            Self::TripletQuarter => "1/4 三连音",
            Self::TripletEighth => "1/8 三连音",
            Self::TripletSixteenth => "1/16 三连音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TickLevel {
    Major,
    Minor,
    Sub,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RulerLane {
    Primary,
    Secondary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    numerator: u16,
    denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, RulerTimebaseError> {
        let valid_num = (1..=64).contains(&numerator);
        let valid_den = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32 | 64);
        if !valid_num || !valid_den {
            return Err(RulerTimebaseError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn numerator(self) -> u16 {
        self.numerator
    }

    pub fn denominator(self) -> u16 {
        self.denominator
    }

    pub fn ticks_per_beat(self, ppq: u32) -> u64 {
        let quarter_x4 = u64::from(ppq).saturating_mul(4);
        (quarter_x4 / u64::from(self.denominator)).max(1)
    }

    pub fn ticks_per_bar(self, ppq: u32) -> u64 {
        self.ticks_per_beat(ppq)
            .saturating_mul(u64::from(self.numerator))
    }

    pub fn is_compound(self) -> bool {
        self.denominator == 8 && self.numerator >= 6 && self.numerator % 3 == 0
    }

    pub fn format_label(self) -> String {
        format!("{}/{}", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarBeatTick {
    pub bar: u64,
    pub beat: u16,
    pub tick: u32,
}

impl BarBeatTick {
    pub fn format_compact(self) -> String {
        format!("{}.{}", self.bar, self.beat)
    }

    pub fn format_full(self) -> String {
        format!("{}.{}.{:03}", self.bar, self.beat, self.tick)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecodeValue {
    pub hours: u32,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
}

impl SmpteTimecodeValue {
    pub fn from_seconds(seconds: f64, rate: SmpteFrameRate) -> Self {
        let clamped = if seconds.is_finite() && seconds > 0.0 {
            seconds
        } else {
            0.0
        };
        let total_frames = (clamped * rate.exact_fps()).floor() as u64;
        if rate.is_drop_frame() {
            let drop_frames: u64 = 2;
            let frames_per_10_min: u64 = 17_982;
            let frames_per_min: u64 = 1_798;
            let ten_min_blocks = total_frames / frames_per_10_min;
            let remainder = total_frames % frames_per_10_min;
            let adjusted = if remainder < drop_frames {
                total_frames + drop_frames * 9 * ten_min_blocks
            } else {
                total_frames
                    + drop_frames * 9 * ten_min_blocks
                    + drop_frames * ((remainder - drop_frames) / frames_per_min)
            };
            let fps = u64::from(rate.nominal_fps());
            let frames = (adjusted % fps) as u8;
            let total_secs = adjusted / fps;
            let secs = (total_secs % 60) as u8;
            let total_mins = total_secs / 60;
            let mins = (total_mins % 60) as u8;
            let hours = (total_mins / 60) as u32;
            Self {
                hours,
                minutes: mins,
                seconds: secs,
                frames,
                drop_frame: true,
            }
        } else {
            let fps = u64::from(rate.nominal_fps());
            let frames = (total_frames % fps) as u8;
            let total_secs = total_frames / fps;
            let secs = (total_secs % 60) as u8;
            let total_mins = total_secs / 60;
            let mins = (total_mins % 60) as u8;
            let hours = (total_mins / 60) as u32;
            Self {
                hours,
                minutes: mins,
                seconds: secs,
                frames,
                drop_frame: false,
            }
        }
    }

    pub fn format_label(self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineMeterMap {
    ppq: u32,
    sample_rate: u32,
    signatures: BTreeMap<u64, TimeSignature>,
    tempos: BTreeMap<u64, f64>,
}

impl TimelineMeterMap {
    pub fn new(
        ppq: u32,
        sample_rate: u32,
        initial_signature: TimeSignature,
        initial_bpm: f64,
    ) -> Result<Self, RulerTimebaseError> {
        if !(24..=9600).contains(&ppq) {
            return Err(RulerTimebaseError::InvalidPpq { ppq });
        }
        if !(8_000..=384_000).contains(&sample_rate) {
            return Err(RulerTimebaseError::InvalidSampleRate { sample_rate });
        }
        validate_bpm(initial_bpm)?;
        let mut signatures = BTreeMap::new();
        signatures.insert(0, initial_signature);
        let mut tempos = BTreeMap::new();
        tempos.insert(0, initial_bpm);
        Ok(Self {
            ppq,
            sample_rate,
            signatures,
            tempos,
        })
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn signatures(&self) -> &BTreeMap<u64, TimeSignature> {
        &self.signatures
    }

    pub fn tempos(&self) -> &BTreeMap<u64, f64> {
        &self.tempos
    }

    pub fn insert_time_signature(
        &mut self,
        tick: u64,
        signature: TimeSignature,
    ) -> Result<(), RulerTimebaseError> {
        self.signatures.insert(tick, signature);
        Ok(())
    }

    pub fn remove_time_signature(
        &mut self,
        tick: u64,
    ) -> Result<Option<TimeSignature>, RulerTimebaseError> {
        if tick == 0 {
            return Err(RulerTimebaseError::CannotRemoveInitialEvent { kind: "拍号" });
        }
        Ok(self.signatures.remove(&tick))
    }

    pub fn insert_tempo(&mut self, tick: u64, bpm: f64) -> Result<(), RulerTimebaseError> {
        validate_bpm(bpm)?;
        self.tempos.insert(tick, bpm);
        Ok(())
    }

    pub fn remove_tempo(&mut self, tick: u64) -> Result<Option<f64>, RulerTimebaseError> {
        if tick == 0 {
            return Err(RulerTimebaseError::CannotRemoveInitialEvent { kind: "速度" });
        }
        Ok(self.tempos.remove(&tick))
    }

    pub fn signature_at_tick(&self, tick: u64) -> Result<TimeSignature, RulerTimebaseError> {
        self.signatures
            .range(..=tick)
            .next_back()
            .map(|(_, sig)| *sig)
            .ok_or(RulerTimebaseError::MissingInitialEvent { kind: "拍号" })
    }

    pub fn tempo_at_tick(&self, tick: u64) -> Result<f64, RulerTimebaseError> {
        self.tempos
            .range(..=tick)
            .next_back()
            .map(|(_, bpm)| *bpm)
            .ok_or(RulerTimebaseError::MissingInitialEvent { kind: "速度" })
    }

    pub fn tick_to_seconds(&self, tick: u64) -> Result<f64, RulerTimebaseError> {
        let mut prev_bpm = match self.tempos.get(&0) {
            Some(&bpm) => bpm,
            None => return Err(RulerTimebaseError::MissingInitialEvent { kind: "速度" }),
        };
        let ppq = f64::from(self.ppq);
        let mut elapsed = 0.0;
        let mut prev_tick: u64 = 0;
        for (&event_tick, &event_bpm) in self.tempos.iter().skip(1) {
            if event_tick >= tick {
                break;
            }
            let delta = (event_tick - prev_tick) as f64;
            elapsed += (delta / ppq) * (60.0 / prev_bpm);
            prev_tick = event_tick;
            prev_bpm = event_bpm;
        }
        let tail = tick.saturating_sub(prev_tick) as f64;
        elapsed += (tail / ppq) * (60.0 / prev_bpm);
        Ok(elapsed)
    }

    pub fn seconds_to_tick(&self, seconds: f64) -> Result<u64, RulerTimebaseError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(RulerTimebaseError::NegativeTimeSeconds { seconds });
        }
        if !self.tempos.contains_key(&0) {
            return Err(RulerTimebaseError::MissingInitialEvent { kind: "速度" });
        }
        let ppq = f64::from(self.ppq);
        let mut remaining = seconds;
        let mut iter = self.tempos.iter().peekable();
        while let Some((&event_tick, &event_bpm)) = iter.next() {
            let sec_per_tick = 60.0 / (event_bpm * ppq);
            if let Some(&(&next_tick, _)) = iter.peek() {
                let seg_ticks = next_tick.saturating_sub(event_tick);
                let seg_secs = seg_ticks as f64 * sec_per_tick;
                if remaining <= seg_secs {
                    let offset = (remaining / sec_per_tick).round();
                    return Ok(event_tick.saturating_add(offset as u64));
                }
                remaining -= seg_secs;
            } else {
                let offset = (remaining / sec_per_tick).round();
                return Ok(event_tick.saturating_add(offset as u64));
            }
        }
        Ok(0)
    }

    pub fn tick_to_samples(&self, tick: u64) -> Result<u64, RulerTimebaseError> {
        let secs = self.tick_to_seconds(tick)?;
        Ok((secs * f64::from(self.sample_rate)).round() as u64)
    }

    pub fn samples_to_tick(&self, samples: u64) -> Result<u64, RulerTimebaseError> {
        let secs = samples as f64 / f64::from(self.sample_rate);
        self.seconds_to_tick(secs)
    }

    pub fn tick_to_bar_beat_tick(
        &self,
        target_tick: u64,
    ) -> Result<BarBeatTick, RulerTimebaseError> {
        if !self.signatures.contains_key(&0) {
            return Err(RulerTimebaseError::MissingInitialEvent { kind: "拍号" });
        }
        let mut current_bar: u64 = 1;
        let mut iter = self.signatures.iter().peekable();
        while let Some((&seg_start, &sig)) = iter.next() {
            let ticks_per_bar = sig.ticks_per_bar(self.ppq);
            let ticks_per_beat = sig.ticks_per_beat(self.ppq);
            let seg_end = iter.peek().map(|&(&t, _)| t).unwrap_or(u64::MAX);
            if target_tick < seg_end {
                let offset = target_tick.saturating_sub(seg_start);
                let bars_elapsed = offset / ticks_per_bar;
                let within_bar = offset % ticks_per_bar;
                let beat = (within_bar / ticks_per_beat) as u16 + 1;
                let tick = (within_bar % ticks_per_beat) as u32;
                return Ok(BarBeatTick {
                    bar: current_bar.saturating_add(bars_elapsed),
                    beat,
                    tick,
                });
            }
            let seg_span = seg_end.saturating_sub(seg_start);
            let full_bars = seg_span / ticks_per_bar;
            let partial = if seg_span % ticks_per_bar == 0 { 0 } else { 1 };
            current_bar = current_bar.saturating_add(full_bars + partial);
        }
        Err(RulerTimebaseError::TickOutOfRange { tick: target_tick })
    }

    pub fn bar_to_tick(&self, target_bar: u64) -> Result<u64, RulerTimebaseError> {
        if target_bar <= 1 {
            return Ok(0);
        }
        if !self.signatures.contains_key(&0) {
            return Err(RulerTimebaseError::MissingInitialEvent { kind: "拍号" });
        }
        let mut current_bar: u64 = 1;
        let mut iter = self.signatures.iter().peekable();
        while let Some((&seg_start, &sig)) = iter.next() {
            let ticks_per_bar = sig.ticks_per_bar(self.ppq);
            if let Some(&(&seg_end, _)) = iter.peek() {
                let seg_span = seg_end.saturating_sub(seg_start);
                let full_bars = seg_span / ticks_per_bar;
                let partial = if seg_span % ticks_per_bar == 0 { 0 } else { 1 };
                let seg_bars = full_bars + partial;
                if target_bar < current_bar.saturating_add(seg_bars) {
                    let delta_bars = target_bar.saturating_sub(current_bar);
                    return Ok(seg_start.saturating_add(delta_bars.saturating_mul(ticks_per_bar)));
                }
                current_bar = current_bar.saturating_add(seg_bars);
            } else {
                let delta_bars = target_bar.saturating_sub(current_bar);
                return Ok(seg_start.saturating_add(delta_bars.saturating_mul(ticks_per_bar)));
            }
        }
        Ok(0)
    }
}

fn validate_bpm(bpm: f64) -> Result<(), RulerTimebaseError> {
    if !bpm.is_finite() || !(20.0..=999.0).contains(&bpm) {
        return Err(RulerTimebaseError::InvalidTempoBpm { bpm });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct RulerDisplayConfig {
    pub primary_timebase: TimebaseKind,
    pub secondary_timebase: Option<TimebaseKind>,
    pub smpte_rate: SmpteFrameRate,
    pub division: GridDivision,
    pub min_major_px: f64,
    pub min_minor_px: f64,
    pub min_sub_px: f64,
    pub primary_lane_height_px: f32,
    pub secondary_lane_height_px: f32,
    pub show_meter_badges: bool,
    pub show_tempo_badges: bool,
    pub show_bar_change_accent: bool,
    pub min_badge_spacing_px: f64,
}

impl Default for RulerDisplayConfig {
    fn default() -> Self {
        Self {
            primary_timebase: TimebaseKind::BarsBeats,
            secondary_timebase: Some(TimebaseKind::MinutesSeconds),
            smpte_rate: SmpteFrameRate::Fps25,
            division: GridDivision::Adaptive,
            min_major_px: 64.0,
            min_minor_px: 20.0,
            min_sub_px: 8.0,
            primary_lane_height_px: 24.0,
            secondary_lane_height_px: 18.0,
            show_meter_badges: true,
            show_tempo_badges: true,
            show_bar_change_accent: true,
            min_badge_spacing_px: 42.0,
        }
    }
}

impl RulerDisplayConfig {
    pub fn validate(&self) -> Result<(), RulerTimebaseError> {
        if let Some(secondary) = self.secondary_timebase
            && secondary == self.primary_timebase
        {
            return Err(RulerTimebaseError::PrimarySecondaryConflict {
                timebase: self.primary_timebase,
            });
        }
        let spacing_valid = self.min_major_px.is_finite()
            && self.min_minor_px.is_finite()
            && self.min_sub_px.is_finite()
            && self.min_major_px > 0.0
            && self.min_minor_px > 0.0
            && self.min_sub_px > 0.0
            && self.min_major_px >= self.min_minor_px
            && self.min_minor_px >= self.min_sub_px;
        if !spacing_valid {
            return Err(RulerTimebaseError::InvalidSpacing {
                min_major_px: self.min_major_px,
                min_minor_px: self.min_minor_px,
                min_sub_px: self.min_sub_px,
            });
        }
        let primary_ok =
            self.primary_lane_height_px.is_finite() && self.primary_lane_height_px >= 16.0;
        let secondary_ok = if self.secondary_timebase.is_some() {
            self.secondary_lane_height_px.is_finite() && self.secondary_lane_height_px >= 12.0
        } else {
            self.secondary_lane_height_px.is_finite() && self.secondary_lane_height_px >= 0.0
        };
        if !primary_ok || !secondary_ok {
            return Err(RulerTimebaseError::InvalidLaneHeight {
                primary_px: self.primary_lane_height_px,
                secondary_px: self.secondary_lane_height_px,
            });
        }
        Ok(())
    }

    pub fn effective_secondary_height_px(&self) -> f32 {
        if self.secondary_timebase.is_some() {
            self.secondary_lane_height_px
        } else {
            0.0
        }
    }

    pub fn total_height_px(&self) -> f32 {
        self.primary_lane_height_px + self.effective_secondary_height_px()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RulerViewport {
    start_tick: u64,
    end_tick: u64,
    width_px: f64,
}

impl RulerViewport {
    pub fn new(start_tick: u64, end_tick: u64, width_px: f64) -> Result<Self, RulerTimebaseError> {
        if start_tick >= end_tick {
            return Err(RulerTimebaseError::InvalidViewportRange {
                start_tick,
                end_tick,
            });
        }
        if !width_px.is_finite() || width_px <= 0.0 {
            return Err(RulerTimebaseError::InvalidPixelWidth { width_px });
        }
        Ok(Self {
            start_tick,
            end_tick,
            width_px,
        })
    }

    pub fn start_tick(self) -> u64 {
        self.start_tick
    }

    pub fn end_tick(self) -> u64 {
        self.end_tick
    }

    pub fn width_px(self) -> f64 {
        self.width_px
    }

    pub fn span_ticks(self) -> u64 {
        self.end_tick - self.start_tick
    }

    pub fn px_per_tick(self) -> f64 {
        self.width_px / self.span_ticks() as f64
    }

    pub fn tick_to_px(self, tick: u64) -> f64 {
        (tick as f64 - self.start_tick as f64) * self.px_per_tick()
    }

    pub fn px_to_tick(self, px: f64) -> u64 {
        let clamped_px = if px.is_finite() && px > 0.0 {
            px.min(self.width_px)
        } else {
            0.0
        };
        let delta = (clamped_px / self.px_per_tick()).round() as u64;
        self.start_tick.saturating_add(delta).min(self.end_tick)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RulerTickMark {
    pub lane: RulerLane,
    pub tick: u64,
    pub x_px: f64,
    pub level: TickLevel,
    pub label: Option<String>,
    pub is_meter_change: bool,
    pub is_tempo_change: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeterBadge {
    pub tick: u64,
    pub x_px: f64,
    pub bar: u64,
    pub label: String,
    pub collides_with_prev: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RulerRenderPlan {
    pub primary_marks: Vec<RulerTickMark>,
    pub secondary_marks: Vec<RulerTickMark>,
    pub meter_badges: Vec<MeterBadge>,
    pub total_height_px: f32,
    pub lane_heights_px: (f32, f32),
    pub active_grid_step_ticks: u64,
    pub visible_meter_changes: usize,
    pub visible_tempo_changes: usize,
}

impl RulerRenderPlan {
    pub fn to_summary_map(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert(
            "primary_mark_count".to_string(),
            self.primary_marks.len().to_string(),
        );
        map.insert(
            "secondary_mark_count".to_string(),
            self.secondary_marks.len().to_string(),
        );
        map.insert(
            "meter_badge_count".to_string(),
            self.meter_badges.len().to_string(),
        );
        map.insert(
            "total_height_px".to_string(),
            format!("{:.1}", self.total_height_px),
        );
        map.insert(
            "active_grid_step_ticks".to_string(),
            self.active_grid_step_ticks.to_string(),
        );
        map.insert(
            "visible_meter_changes".to_string(),
            self.visible_meter_changes.to_string(),
        );
        map.insert(
            "visible_tempo_changes".to_string(),
            self.visible_tempo_changes.to_string(),
        );
        map
    }
}

pub fn build_default_presets() -> BTreeMap<String, RulerDisplayConfig> {
    let mut presets = BTreeMap::new();
    presets.insert("music_default".to_string(), RulerDisplayConfig::default());

    let post_production = RulerDisplayConfig {
        primary_timebase: TimebaseKind::SmpteTimecode,
        secondary_timebase: Some(TimebaseKind::BarsBeats),
        smpte_rate: SmpteFrameRate::Fps25,
        division: GridDivision::Adaptive,
        min_major_px: 76.0,
        min_minor_px: 22.0,
        min_sub_px: 8.0,
        primary_lane_height_px: 24.0,
        secondary_lane_height_px: 18.0,
        show_meter_badges: true,
        show_tempo_badges: false,
        show_bar_change_accent: true,
        min_badge_spacing_px: 44.0,
    };
    presets.insert("post_production".to_string(), post_production);

    let broadcast_df = RulerDisplayConfig {
        primary_timebase: TimebaseKind::SmpteTimecode,
        secondary_timebase: Some(TimebaseKind::SecondsMillis),
        smpte_rate: SmpteFrameRate::Fps2997Drop,
        division: GridDivision::Adaptive,
        min_major_px: 82.0,
        min_minor_px: 24.0,
        min_sub_px: 9.0,
        primary_lane_height_px: 26.0,
        secondary_lane_height_px: 18.0,
        show_meter_badges: false,
        show_tempo_badges: false,
        show_bar_change_accent: false,
        min_badge_spacing_px: 48.0,
    };
    presets.insert("broadcast_drop_frame".to_string(), broadcast_df);

    let sample_accurate = RulerDisplayConfig {
        primary_timebase: TimebaseKind::Samples,
        secondary_timebase: Some(TimebaseKind::SecondsMillis),
        smpte_rate: SmpteFrameRate::Fps30,
        division: GridDivision::Adaptive,
        min_major_px: 78.0,
        min_minor_px: 20.0,
        min_sub_px: 8.0,
        primary_lane_height_px: 24.0,
        secondary_lane_height_px: 18.0,
        show_meter_badges: false,
        show_tempo_badges: false,
        show_bar_change_accent: false,
        min_badge_spacing_px: 42.0,
    };
    presets.insert("sample_accurate".to_string(), sample_accurate);

    let compact_bars = RulerDisplayConfig {
        primary_timebase: TimebaseKind::BarsBeats,
        secondary_timebase: None,
        smpte_rate: SmpteFrameRate::Fps25,
        division: GridDivision::Quarter,
        min_major_px: 56.0,
        min_minor_px: 18.0,
        min_sub_px: 8.0,
        primary_lane_height_px: 22.0,
        secondary_lane_height_px: 0.0,
        show_meter_badges: true,
        show_tempo_badges: true,
        show_bar_change_accent: true,
        min_badge_spacing_px: 40.0,
    };
    presets.insert("compact_bars".to_string(), compact_bars);

    presets
}

pub fn resolve_preset(name: &str) -> Result<RulerDisplayConfig, RulerTimebaseError> {
    if name.trim().is_empty() {
        return Err(RulerTimebaseError::EmptyPresetName);
    }
    let presets = build_default_presets();
    presets
        .get(name)
        .cloned()
        .ok_or_else(|| RulerTimebaseError::UnknownPreset {
            name: name.to_string(),
        })
}

pub fn build_render_plan(
    meter: &TimelineMeterMap,
    viewport: &RulerViewport,
    config: &RulerDisplayConfig,
) -> Result<RulerRenderPlan, RulerTimebaseError> {
    config.validate()?;
    let active_sig = meter.signature_at_tick(viewport.start_tick())?;
    let active_grid_step_ticks = resolve_grid_step_ticks(meter.ppq(), active_sig, viewport, config);

    let meter_change_ticks: BTreeSet<u64> = meter
        .signatures()
        .keys()
        .copied()
        .filter(|&t| t >= viewport.start_tick() && t <= viewport.end_tick())
        .collect();
    let tempo_change_ticks: BTreeSet<u64> = meter
        .tempos()
        .keys()
        .copied()
        .filter(|&t| t >= viewport.start_tick() && t <= viewport.end_tick())
        .collect();

    let primary_marks = emit_lane_marks(
        RulerLane::Primary,
        config.primary_timebase,
        meter,
        viewport,
        config,
        &meter_change_ticks,
        &tempo_change_ticks,
    )?;

    let secondary_marks = if let Some(secondary_tb) = config.secondary_timebase {
        emit_lane_marks(
            RulerLane::Secondary,
            secondary_tb,
            meter,
            viewport,
            config,
            &meter_change_ticks,
            &tempo_change_ticks,
        )?
    } else {
        Vec::new()
    };

    let meter_badges = if config.show_meter_badges {
        emit_meter_badges(meter, viewport, config.min_badge_spacing_px)?
    } else {
        Vec::new()
    };

    let secondary_height = config.effective_secondary_height_px();
    Ok(RulerRenderPlan {
        primary_marks,
        secondary_marks,
        meter_badges,
        total_height_px: config.primary_lane_height_px + secondary_height,
        lane_heights_px: (config.primary_lane_height_px, secondary_height),
        active_grid_step_ticks,
        visible_meter_changes: meter_change_ticks.len(),
        visible_tempo_changes: tempo_change_ticks.len(),
    })
}

pub fn snap_tick(
    meter: &TimelineMeterMap,
    raw_tick: u64,
    viewport: &RulerViewport,
    config: &RulerDisplayConfig,
    snap_enabled: bool,
) -> Result<u64, RulerTimebaseError> {
    config.validate()?;
    if !snap_enabled {
        return Ok(raw_tick);
    }
    let sig = meter.signature_at_tick(raw_tick)?;
    let step = resolve_grid_step_ticks(meter.ppq(), sig, viewport, config);
    if step == 0 {
        return Ok(raw_tick);
    }
    let seg_start = meter
        .signatures()
        .range(..=raw_tick)
        .next_back()
        .map(|(&t, _)| t)
        .unwrap_or(0);
    let offset = raw_tick.saturating_sub(seg_start);
    let snapped_offset = ((offset + step / 2) / step).saturating_mul(step);
    Ok(seg_start.saturating_add(snapped_offset))
}

fn resolve_grid_step_ticks(
    ppq: u32,
    signature: TimeSignature,
    viewport: &RulerViewport,
    config: &RulerDisplayConfig,
) -> u64 {
    if let Some(fixed) = config.division.step_ticks(ppq, signature) {
        return fixed;
    }
    let quarter = u64::from(ppq);
    let bar_ticks = signature.ticks_per_bar(ppq);
    let candidates = [
        (quarter / 8).max(1),
        (quarter / 4).max(1),
        (quarter / 2).max(1),
        quarter,
        quarter.saturating_mul(2),
        bar_ticks,
        bar_ticks.saturating_mul(2),
        bar_ticks.saturating_mul(4),
        bar_ticks.saturating_mul(8),
    ];
    let px_per_tick = viewport.px_per_tick();
    for step in candidates {
        if step as f64 * px_per_tick >= config.min_minor_px {
            return step;
        }
    }
    bar_ticks.saturating_mul(16)
}

fn emit_lane_marks(
    lane: RulerLane,
    timebase: TimebaseKind,
    meter: &TimelineMeterMap,
    viewport: &RulerViewport,
    config: &RulerDisplayConfig,
    meter_changes: &BTreeSet<u64>,
    tempo_changes: &BTreeSet<u64>,
) -> Result<Vec<RulerTickMark>, RulerTimebaseError> {
    match timebase {
        TimebaseKind::BarsBeats => {
            emit_musical_marks(lane, meter, viewport, config, meter_changes, tempo_changes)
        }
        TimebaseKind::MinutesSeconds | TimebaseKind::SecondsMillis => emit_time_marks(
            lane,
            timebase,
            meter,
            viewport,
            config,
            meter_changes,
            tempo_changes,
        ),
        TimebaseKind::Samples => {
            emit_sample_marks(lane, meter, viewport, config, meter_changes, tempo_changes)
        }
        TimebaseKind::SmpteTimecode => {
            emit_smpte_marks(lane, meter, viewport, config, meter_changes, tempo_changes)
        }
    }
}

fn emit_musical_marks(
    lane: RulerLane,
    meter: &TimelineMeterMap,
    viewport: &RulerViewport,
    config: &RulerDisplayConfig,
    meter_changes: &BTreeSet<u64>,
    tempo_changes: &BTreeSet<u64>,
) -> Result<Vec<RulerTickMark>, RulerTimebaseError> {
    let mut marks = Vec::new();
    let px_per_tick = viewport.px_per_tick();
    let mut seg_start = meter
        .signatures()
        .range(..=viewport.start_tick())
        .next_back()
        .map(|(&t, _)| t)
        .unwrap_or(0);
    let mut seg_end_points: Vec<u64> = meter
        .signatures()
        .keys()
        .copied()
        .filter(|&t| t > viewport.start_tick() && t < viewport.end_tick())
        .collect();
    seg_end_points.push(viewport.end_tick());

    for seg_limit in seg_end_points {
        let sig = meter.signature_at_tick(seg_start)?;
        let bar_ticks = sig.ticks_per_bar(meter.ppq());
        let beat_ticks = sig.ticks_per_beat(meter.ppq());
        let bar_px = bar_ticks as f64 * px_per_tick;
        let beat_px = beat_ticks as f64 * px_per_tick;
        let bar_stride = if bar_px >= config.min_major_px {
            1u64
        } else {
            let ratio = (config.min_major_px / bar_px.max(0.001)).ceil() as u64;
            nice_bar_stride(ratio)
        };
        let show_beats = beat_px >= config.min_minor_px && bar_stride == 1;
        let sub_step = resolve_grid_step_ticks(meter.ppq(), sig, viewport, config);
        let show_subs = show_beats
            && sub_step < beat_ticks
            && sub_step as f64 * px_per_tick >= config.min_sub_px;

        let effective_start = viewport.start_tick().max(seg_start);
        let offset_bars = effective_start.saturating_sub(seg_start) / bar_ticks;
        let mut cursor = seg_start.saturating_add(offset_bars.saturating_mul(bar_ticks));
        let mut bar_counter = offset_bars;
        while cursor <= seg_limit {
            if cursor >= viewport.start_tick() && cursor <= viewport.end_tick() {
                let is_meter_change = meter_changes.contains(&cursor);
                let is_tempo_change = tempo_changes.contains(&cursor);
                if bar_counter % bar_stride == 0 || is_meter_change {
                    let bbt = meter.tick_to_bar_beat_tick(cursor)?;
                    marks.push(RulerTickMark {
                        lane,
                        tick: cursor,
                        x_px: viewport.tick_to_px(cursor),
                        level: TickLevel::Major,
                        label: Some(bbt.bar.to_string()),
                        is_meter_change,
                        is_tempo_change,
                    });
                }
            }
            if show_beats {
                let mut beat_idx = 1u64;
                while beat_idx < u64::from(sig.numerator()) {
                    let beat_tick = cursor.saturating_add(beat_idx.saturating_mul(beat_ticks));
                    if beat_tick >= seg_limit || beat_tick > viewport.end_tick() {
                        break;
                    }
                    if beat_tick >= viewport.start_tick() {
                        let bbt = meter.tick_to_bar_beat_tick(beat_tick)?;
                        let label = if beat_px >= config.min_major_px * 0.7 {
                            Some(bbt.format_compact())
                        } else {
                            None
                        };
                        marks.push(RulerTickMark {
                            lane,
                            tick: beat_tick,
                            x_px: viewport.tick_to_px(beat_tick),
                            level: TickLevel::Minor,
                            label,
                            is_meter_change: meter_changes.contains(&beat_tick),
                            is_tempo_change: tempo_changes.contains(&beat_tick),
                        });
                    }
                    beat_idx += 1;
                }
            }
            if show_subs && sub_step > 0 {
                let mut sub_tick = cursor.saturating_add(sub_step);
                let bar_end = cursor.saturating_add(bar_ticks).min(seg_limit);
                while sub_tick < bar_end && sub_tick <= viewport.end_tick() {
                    if sub_tick >= viewport.start_tick() && (sub_tick - cursor) % beat_ticks != 0 {
                        marks.push(RulerTickMark {
                            lane,
                            tick: sub_tick,
                            x_px: viewport.tick_to_px(sub_tick),
                            level: TickLevel::Sub,
                            label: None,
                            is_meter_change: meter_changes.contains(&sub_tick),
                            is_tempo_change: tempo_changes.contains(&sub_tick),
                        });
                    }
                    sub_tick = sub_tick.saturating_add(sub_step);
                }
            }
            cursor = cursor.saturating_add(bar_ticks);
            bar_counter = bar_counter.saturating_add(1);
        }
        seg_start = seg_limit;
    }

    Ok(marks)
}

fn emit_time_marks(
    lane: RulerLane,
    timebase: TimebaseKind,
    meter: &TimelineMeterMap,
    viewport: &RulerViewport,
    config: &RulerDisplayConfig,
    meter_changes: &BTreeSet<u64>,
    tempo_changes: &BTreeSet<u64>,
) -> Result<Vec<RulerTickMark>, RulerTimebaseError> {
    let start_sec = meter.tick_to_seconds(viewport.start_tick())?;
    let end_sec = meter.tick_to_seconds(viewport.end_tick())?;
    let span_sec = (end_sec - start_sec).max(0.000_001);
    let sec_per_px = span_sec / viewport.width_px();
    let major_step = pick_nice_seconds_step(config.min_major_px * sec_per_px);
    let minor_step = major_step / 4.0;
    let emit_minor = minor_step / sec_per_px >= config.min_minor_px;

    let mut marks = Vec::new();
    let first_idx = (start_sec / major_step).floor() as u64;
    let last_idx = (end_sec / major_step).ceil() as u64;
    for idx in first_idx..=last_idx {
        let sec = idx as f64 * major_step;
        if sec >= start_sec && sec <= end_sec {
            let tick = meter.seconds_to_tick(sec)?;
            if tick >= viewport.start_tick() && tick <= viewport.end_tick() {
                let label = format_time_label(sec, timebase, major_step < 1.0);
                marks.push(RulerTickMark {
                    lane,
                    tick,
                    x_px: viewport.tick_to_px(tick),
                    level: TickLevel::Major,
                    label: Some(label),
                    is_meter_change: meter_changes.contains(&tick),
                    is_tempo_change: tempo_changes.contains(&tick),
                });
            }
        }
        if emit_minor {
            for sub in 1..4u64 {
                let sub_sec = sec + sub as f64 * minor_step;
                if sub_sec >= start_sec && sub_sec <= end_sec {
                    let tick = meter.seconds_to_tick(sub_sec)?;
                    if tick >= viewport.start_tick() && tick <= viewport.end_tick() {
                        marks.push(RulerTickMark {
                            lane,
                            tick,
                            x_px: viewport.tick_to_px(tick),
                            level: TickLevel::Minor,
                            label: None,
                            is_meter_change: meter_changes.contains(&tick),
                            is_tempo_change: tempo_changes.contains(&tick),
                        });
                    }
                }
            }
        }
    }
    Ok(marks)
}

fn emit_sample_marks(
    lane: RulerLane,
    meter: &TimelineMeterMap,
    viewport: &RulerViewport,
    config: &RulerDisplayConfig,
    meter_changes: &BTreeSet<u64>,
    tempo_changes: &BTreeSet<u64>,
) -> Result<Vec<RulerTickMark>, RulerTimebaseError> {
    let start_sample = meter.tick_to_samples(viewport.start_tick())?;
    let end_sample = meter.tick_to_samples(viewport.end_tick())?;
    let span_samples = end_sample.saturating_sub(start_sample).max(1);
    let samples_per_px = span_samples as f64 / viewport.width_px();
    let major_step = pick_nice_integer_step((config.min_major_px * samples_per_px).ceil() as u64);

    let mut marks = Vec::new();
    let first = (start_sample / major_step).saturating_mul(major_step);
    let mut sample = first;
    while sample <= end_sample {
        if sample >= start_sample {
            let tick = meter.samples_to_tick(sample)?;
            if tick >= viewport.start_tick() && tick <= viewport.end_tick() {
                marks.push(RulerTickMark {
                    lane,
                    tick,
                    x_px: viewport.tick_to_px(tick),
                    level: TickLevel::Major,
                    label: Some(format!("{sample}s")),
                    is_meter_change: meter_changes.contains(&tick),
                    is_tempo_change: tempo_changes.contains(&tick),
                });
            }
        }
        sample = sample.saturating_add(major_step);
    }
    Ok(marks)
}

fn emit_smpte_marks(
    lane: RulerLane,
    meter: &TimelineMeterMap,
    viewport: &RulerViewport,
    config: &RulerDisplayConfig,
    meter_changes: &BTreeSet<u64>,
    tempo_changes: &BTreeSet<u64>,
) -> Result<Vec<RulerTickMark>, RulerTimebaseError> {
    let start_sec = meter.tick_to_seconds(viewport.start_tick())?;
    let end_sec = meter.tick_to_seconds(viewport.end_tick())?;
    let span_sec = (end_sec - start_sec).max(0.000_001);
    let sec_per_px = span_sec / viewport.width_px();
    let frame_step = 1.0 / config.smpte_rate.exact_fps();
    let min_sec = config.min_major_px * sec_per_px;
    let major_step = if min_sec <= frame_step {
        frame_step
    } else {
        pick_nice_seconds_step(min_sec)
    };

    let mut marks = Vec::new();
    let first_idx = (start_sec / major_step).floor() as u64;
    let last_idx = (end_sec / major_step).ceil() as u64;
    for idx in first_idx..=last_idx {
        let sec = idx as f64 * major_step;
        if sec >= start_sec && sec <= end_sec {
            let tick = meter.seconds_to_tick(sec)?;
            if tick >= viewport.start_tick() && tick <= viewport.end_tick() {
                let tc = SmpteTimecodeValue::from_seconds(sec, config.smpte_rate);
                marks.push(RulerTickMark {
                    lane,
                    tick,
                    x_px: viewport.tick_to_px(tick),
                    level: TickLevel::Major,
                    label: Some(tc.format_label()),
                    is_meter_change: meter_changes.contains(&tick),
                    is_tempo_change: tempo_changes.contains(&tick),
                });
            }
        }
    }
    Ok(marks)
}

fn emit_meter_badges(
    meter: &TimelineMeterMap,
    viewport: &RulerViewport,
    min_spacing_px: f64,
) -> Result<Vec<MeterBadge>, RulerTimebaseError> {
    let mut badges = Vec::new();
    let mut last_x: Option<f64> = None;
    for (&tick, &sig) in meter
        .signatures()
        .range(viewport.start_tick()..=viewport.end_tick())
    {
        let x_px = viewport.tick_to_px(tick);
        let bbt = meter.tick_to_bar_beat_tick(tick)?;
        let collides_with_prev = last_x.is_some_and(|prev| (x_px - prev) < min_spacing_px);
        badges.push(MeterBadge {
            tick,
            x_px,
            bar: bbt.bar,
            label: sig.format_label(),
            collides_with_prev,
        });
        last_x = Some(x_px);
    }
    Ok(badges)
}

fn nice_bar_stride(ratio: u64) -> u64 {
    let table = [1u64, 2, 4, 8, 16, 32, 64, 128];
    for step in table {
        if step >= ratio {
            return step;
        }
    }
    ratio.next_power_of_two()
}

fn pick_nice_seconds_step(min_step: f64) -> f64 {
    let table = [
        0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0,
        600.0,
    ];
    for step in table {
        if step >= min_step {
            return step;
        }
    }
    600.0
}

fn pick_nice_integer_step(min_step: u64) -> u64 {
    let table = [
        10u64, 50, 100, 500, 1_000, 2_000, 5_000, 10_000, 24_000, 48_000, 96_000, 192_000, 480_000,
        960_000,
    ];
    for step in table {
        if step >= min_step {
            return step;
        }
    }
    min_step.next_power_of_two().max(1)
}

fn format_time_label(seconds: f64, timebase: TimebaseKind, show_millis: bool) -> String {
    let total_ms = (seconds.max(0.0) * 1000.0).round() as u64;
    let ms = total_ms % 1000;
    let total_secs = total_ms / 1000;
    let secs = total_secs % 60;
    let mins = total_secs / 60;
    match timebase {
        TimebaseKind::MinutesSeconds => {
            if show_millis {
                format!("{mins}:{secs:02}.{ms:03}")
            } else {
                format!("{mins}:{secs:02}")
            }
        }
        TimebaseKind::SecondsMillis => format!("{total_secs}.{ms:03}s"),
        TimebaseKind::BarsBeats | TimebaseKind::Samples | TimebaseKind::SmpteTimecode => {
            format!("{mins}:{secs:02}")
        }
    }
}

#[cfg(test)]
mod tests;
