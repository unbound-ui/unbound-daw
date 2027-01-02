use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RulerSpecError {
    InvalidViewportWidth { width_px: String },
    InvalidPixelsPerSecond { value: String },
    InvalidDevicePixelRatio { value: String },
    InvalidStartTime { value: String },
    InvalidPpq { ppq: u32 },
    InvalidBpm { bpm: String },
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    UnsortedTempoMap { tick: u64, previous_tick: u64 },
    UnsortedTimeSignatureMap { tick: u64, previous_tick: u64 },
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidSmpteTimecode { detail: String },
    InvalidSpacingConstraint { field: String, detail: String },
    InvalidTrackGeometry { detail: String },
    InvalidGridBudget { max_grid_lines: usize },
}

impl fmt::Display for RulerSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidViewportWidth { width_px } => {
                write!(f, "视口宽度无效：{}（必须为有限正数）", width_px)
            }
            Self::InvalidPixelsPerSecond { value } => {
                write!(f, "每秒像素缩放比例无效：{}（必须为有限正数）", value)
            }
            Self::InvalidDevicePixelRatio { value } => {
                write!(f, "设备像素比无效：{}（必须位于正有限范围内）", value)
            }
            Self::InvalidStartTime { value } => {
                write!(f, "起始时间无效：{}（必须为非负有限数值）", value)
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符脉冲数 PPQ 无效：{}（必须大于 0）", ppq)
            }
            Self::InvalidBpm { bpm } => {
                write!(f, "速度 BPM 无效：{}（必须位于 1.0 至 999.0 之间）", bpm)
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号无效：{}/{}（分子须大于 0 且分母须为 1 至 32 的 2 的幂）",
                    numerator, denominator
                )
            }
            Self::UnsortedTempoMap {
                tick,
                previous_tick,
            } => {
                write!(
                    f,
                    "速度映射点未按脉冲位置严格递增：当前 {}，前一项 {}",
                    tick, previous_tick
                )
            }
            Self::UnsortedTimeSignatureMap {
                tick,
                previous_tick,
            } => {
                write!(
                    f,
                    "拍号映射点未按脉冲位置严格递增：当前 {}，前一项 {}",
                    tick, previous_tick
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{} Hz（必须位于 8000 至 768000 Hz 之间）",
                    sample_rate_hz
                )
            }
            Self::InvalidSmpteTimecode { detail } => {
                write!(f, "SMPTE 时间码无效：{}", detail)
            }
            Self::InvalidSpacingConstraint { field, detail } => {
                write!(f, "标尺间距约束字段 {} 无效：{}", field, detail)
            }
            Self::InvalidTrackGeometry { detail } => {
                write!(f, "双轨标尺几何参数无效：{}", detail)
            }
            Self::InvalidGridBudget { max_grid_lines } => {
                write!(
                    f,
                    "帧网格线渲染预算无效：{}（上限必须大于 0）",
                    max_grid_lines
                )
            }
        }
    }
}

impl Error for RulerSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RgbaColorToken {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaColorToken {
    pub fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RulerThemeTokens {
    pub primary_bg: RgbaColorToken,
    pub secondary_bg: RgbaColorToken,
    pub divider_color: RgbaColorToken,
    pub primary_major_tick: RgbaColorToken,
    pub primary_minor_tick: RgbaColorToken,
    pub secondary_major_tick: RgbaColorToken,
    pub secondary_minor_tick: RgbaColorToken,
    pub primary_label: RgbaColorToken,
    pub secondary_label: RgbaColorToken,
    pub primary_grid_bar: RgbaColorToken,
    pub primary_grid_beat: RgbaColorToken,
    pub primary_grid_sub: RgbaColorToken,
    pub secondary_grid_major: RgbaColorToken,
    pub secondary_grid_minor: RgbaColorToken,
    pub drop_frame_marker: RgbaColorToken,
    pub tempo_marker: RgbaColorToken,
}

impl Default for RulerThemeTokens {
    fn default() -> Self {
        Self {
            primary_bg: RgbaColorToken::from_rgba(28, 30, 36, 255),
            secondary_bg: RgbaColorToken::from_rgba(22, 24, 29, 255),
            divider_color: RgbaColorToken::from_rgba(58, 63, 75, 255),
            primary_major_tick: RgbaColorToken::from_rgba(196, 204, 218, 255),
            primary_minor_tick: RgbaColorToken::from_rgba(112, 120, 136, 255),
            secondary_major_tick: RgbaColorToken::from_rgba(146, 178, 216, 255),
            secondary_minor_tick: RgbaColorToken::from_rgba(86, 108, 136, 255),
            primary_label: RgbaColorToken::from_rgba(232, 236, 244, 255),
            secondary_label: RgbaColorToken::from_rgba(166, 194, 228, 255),
            primary_grid_bar: RgbaColorToken::from_rgba(255, 255, 255, 42),
            primary_grid_beat: RgbaColorToken::from_rgba(255, 255, 255, 22),
            primary_grid_sub: RgbaColorToken::from_rgba(255, 255, 255, 11),
            secondary_grid_major: RgbaColorToken::from_rgba(104, 168, 238, 36),
            secondary_grid_minor: RgbaColorToken::from_rgba(104, 168, 238, 16),
            drop_frame_marker: RgbaColorToken::from_rgba(242, 168, 68, 220),
            tempo_marker: RgbaColorToken::from_rgba(118, 214, 152, 230),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, RulerSpecError> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || !valid_denom {
            return Err(RulerSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn ticks_per_beat(self, ppq: u32) -> u64 {
        let quarter = u64::from(ppq);
        let denom = u64::from(self.denominator);
        (quarter * 4) / denom
    }

    pub fn ticks_per_bar(self, ppq: u32) -> u64 {
        self.ticks_per_beat(ppq) * u64::from(self.numerator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoPoint {
    pub tick: u64,
    pub bpm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignaturePoint {
    pub tick: u64,
    pub signature: TimeSignature,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalPosition {
    pub bar: u64,
    pub beat: u32,
    pub sixteenth: u32,
    pub tick_remainder: u64,
}

impl MusicalPosition {
    pub fn format_full(self) -> String {
        if self.sixteenth == 1 && self.tick_remainder == 0 {
            if self.beat == 1 {
                format!("{}", self.bar)
            } else {
                format!("{}.{}", self.bar, self.beat)
            }
        } else if self.tick_remainder == 0 {
            format!("{}.{}.{}", self.bar, self.beat, self.sixteenth)
        } else {
            format!(
                "{}.{}.{}+{}",
                self.bar, self.beat, self.sixteenth, self.tick_remainder
            )
        }
    }

    pub fn format_compact(self) -> String {
        if self.beat == 1 && self.sixteenth == 1 && self.tick_remainder == 0 {
            format!("{}", self.bar)
        } else {
            format!("{}.{}", self.bar, self.beat)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MusicalTimebase {
    ppq: u32,
    tempo_points: Vec<TempoPoint>,
    tempo_times_sec: Vec<f64>,
    time_signatures: Vec<TimeSignaturePoint>,
}

impl MusicalTimebase {
    pub fn new(
        ppq: u32,
        mut tempo_points: Vec<TempoPoint>,
        mut time_signatures: Vec<TimeSignaturePoint>,
    ) -> Result<Self, RulerSpecError> {
        if ppq == 0 {
            return Err(RulerSpecError::InvalidPpq { ppq });
        }
        if tempo_points.is_empty() {
            tempo_points.push(TempoPoint {
                tick: 0,
                bpm: 120.0,
            });
        }
        if time_signatures.is_empty() {
            let default_sig = TimeSignature::new(4, 4)?;
            time_signatures.push(TimeSignaturePoint {
                tick: 0,
                signature: default_sig,
            });
        }
        for (idx, pt) in tempo_points.iter().enumerate() {
            if !pt.bpm.is_finite() || pt.bpm < 1.0 || pt.bpm > 999.0 {
                return Err(RulerSpecError::InvalidBpm {
                    bpm: format!("{}", pt.bpm),
                });
            }
            if idx > 0 {
                let prev = tempo_points[idx - 1].tick;
                if pt.tick <= prev {
                    return Err(RulerSpecError::UnsortedTempoMap {
                        tick: pt.tick,
                        previous_tick: prev,
                    });
                }
            }
        }
        if tempo_points[0].tick != 0 {
            let first_bpm = tempo_points[0].bpm;
            tempo_points.insert(
                0,
                TempoPoint {
                    tick: 0,
                    bpm: first_bpm,
                },
            );
        }
        for (idx, sig_pt) in time_signatures.iter().enumerate() {
            TimeSignature::new(sig_pt.signature.numerator, sig_pt.signature.denominator)?;
            if idx > 0 {
                let prev = time_signatures[idx - 1].tick;
                if sig_pt.tick <= prev {
                    return Err(RulerSpecError::UnsortedTimeSignatureMap {
                        tick: sig_pt.tick,
                        previous_tick: prev,
                    });
                }
            }
        }
        if time_signatures[0].tick != 0 {
            let first_sig = time_signatures[0].signature;
            time_signatures.insert(
                0,
                TimeSignaturePoint {
                    tick: 0,
                    signature: first_sig,
                },
            );
        }
        let mut tempo_times_sec = Vec::with_capacity(tempo_points.len());
        let mut acc_sec = 0.0;
        tempo_times_sec.push(0.0);
        for idx in 1..tempo_points.len() {
            let prev = tempo_points[idx - 1];
            let curr = tempo_points[idx];
            let delta_ticks = (curr.tick - prev.tick) as f64;
            let sec_per_tick = 60.0 / (prev.bpm * f64::from(ppq));
            acc_sec += delta_ticks * sec_per_tick;
            tempo_times_sec.push(acc_sec);
        }
        Ok(Self {
            ppq,
            tempo_points,
            tempo_times_sec,
            time_signatures,
        })
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn tempo_points(&self) -> &[TempoPoint] {
        &self.tempo_points
    }

    pub fn time_signatures(&self) -> &[TimeSignaturePoint] {
        &self.time_signatures
    }

    pub fn tick_to_seconds(&self, tick: u64) -> f64 {
        let idx = match self.tempo_points.binary_search_by_key(&tick, |p| p.tick) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        let base = self.tempo_points[idx];
        let base_sec = self.tempo_times_sec[idx];
        let delta_ticks = tick.saturating_sub(base.tick) as f64;
        let sec_per_tick = 60.0 / (base.bpm * f64::from(self.ppq));
        base_sec + delta_ticks * sec_per_tick
    }

    pub fn seconds_to_tick(&self, seconds: f64) -> u64 {
        if !seconds.is_finite() || seconds <= 0.0 {
            return 0;
        }
        let mut idx = 0usize;
        for (i, &t) in self.tempo_times_sec.iter().enumerate() {
            if t <= seconds {
                idx = i;
            } else {
                break;
            }
        }
        let base = self.tempo_points[idx];
        let base_sec = self.tempo_times_sec[idx];
        let delta_sec = (seconds - base_sec).max(0.0);
        let ticks_per_sec = (base.bpm * f64::from(self.ppq)) / 60.0;
        base.tick
            .saturating_add((delta_sec * ticks_per_sec).round() as u64)
    }

    pub fn bpm_at_tick(&self, tick: u64) -> f64 {
        let idx = match self.tempo_points.binary_search_by_key(&tick, |p| p.tick) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        self.tempo_points[idx].bpm
    }

    pub fn signature_at_tick(&self, tick: u64) -> TimeSignature {
        let idx = match self.time_signatures.binary_search_by_key(&tick, |p| p.tick) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        self.time_signatures[idx].signature
    }

    pub fn tick_to_musical_position(&self, tick: u64) -> MusicalPosition {
        let mut bar_acc = 1u64;
        let mut seg_idx = 0usize;
        while seg_idx + 1 < self.time_signatures.len()
            && self.time_signatures[seg_idx + 1].tick <= tick
        {
            let seg = self.time_signatures[seg_idx];
            let next_tick = self.time_signatures[seg_idx + 1].tick;
            let bar_ticks = seg.signature.ticks_per_bar(self.ppq).max(1);
            let span = next_tick.saturating_sub(seg.tick);
            let whole_bars = span / bar_ticks;
            let rem = span % bar_ticks;
            bar_acc = bar_acc.saturating_add(whole_bars);
            if rem > 0 {
                bar_acc = bar_acc.saturating_add(1);
            }
            seg_idx += 1;
        }
        let seg = self.time_signatures[seg_idx];
        let local_tick = tick.saturating_sub(seg.tick);
        let bar_ticks = seg.signature.ticks_per_bar(self.ppq).max(1);
        let beat_ticks = seg.signature.ticks_per_beat(self.ppq).max(1);
        let sixteenth_ticks = (u64::from(self.ppq) / 4).max(1);
        let bars_in_seg = local_tick / bar_ticks;
        let rem_bar = local_tick % bar_ticks;
        let beats_in_bar = rem_bar / beat_ticks;
        let rem_beat = rem_bar % beat_ticks;
        let sixteenths_in_beat = rem_beat / sixteenth_ticks;
        let rem_tick = rem_beat % sixteenth_ticks;
        MusicalPosition {
            bar: bar_acc.saturating_add(bars_in_seg),
            beat: (beats_in_bar as u32).saturating_add(1),
            sixteenth: (sixteenths_in_beat as u32).saturating_add(1),
            tick_remainder: rem_tick,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmpteFrameRate {
    Fps23_976,
    Fps24,
    Fps25,
    Fps29_97NonDrop,
    Fps29_97DropFrame,
    Fps30,
    Fps50,
    Fps59_94NonDrop,
    Fps59_94DropFrame,
    Fps60,
}

impl SmpteFrameRate {
    pub fn exact_fps(self) -> f64 {
        match self {
            Self::Fps23_976 => 24_000.0 / 1001.0,
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps29_97NonDrop | Self::Fps29_97DropFrame => 30_000.0 / 1001.0,
            Self::Fps30 => 30.0,
            Self::Fps50 => 50.0,
            Self::Fps59_94NonDrop | Self::Fps59_94DropFrame => 60_000.0 / 1001.0,
            Self::Fps60 => 60.0,
        }
    }

    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23_976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29_97NonDrop | Self::Fps29_97DropFrame | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps59_94NonDrop | Self::Fps59_94DropFrame | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps29_97DropFrame | Self::Fps59_94DropFrame)
    }

    pub fn drop_frames_per_minute(self) -> u64 {
        match self {
            Self::Fps29_97DropFrame => 2,
            Self::Fps59_94DropFrame => 4,
            _ => 0,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Fps23_976 => "23.976 NDF",
            Self::Fps24 => "24 NDF",
            Self::Fps25 => "25 NDF",
            Self::Fps29_97NonDrop => "29.97 NDF",
            Self::Fps29_97DropFrame => "29.97 DF",
            Self::Fps30 => "30 NDF",
            Self::Fps50 => "50 NDF",
            Self::Fps59_94NonDrop => "59.94 NDF",
            Self::Fps59_94DropFrame => "59.94 DF",
            Self::Fps60 => "60 NDF",
        }
    }

    pub fn seconds_to_frame_index(self, seconds: f64) -> u64 {
        if !seconds.is_finite() || seconds <= 0.0 {
            return 0;
        }
        (seconds * self.exact_fps()).round() as u64
    }

    pub fn frame_index_to_seconds(self, frame_index: u64) -> f64 {
        (frame_index as f64) / self.exact_fps()
    }

    pub fn frame_index_to_timecode(self, frame_index: u64) -> SmpteTimecode {
        let nominal = u64::from(self.nominal_fps());
        if !self.is_drop_frame() {
            let frames = (frame_index % nominal) as u32;
            let total_secs = frame_index / nominal;
            let seconds = (total_secs % 60) as u32;
            let total_mins = total_secs / 60;
            let minutes = (total_mins % 60) as u32;
            let hours = (total_mins / 60) as u32;
            return SmpteTimecode {
                hours,
                minutes,
                seconds,
                frames,
                drop_frame: false,
            };
        }
        let drop = self.drop_frames_per_minute();
        let frames_per_min_nominal = nominal * 60;
        let frames_per_10_min = frames_per_min_nominal * 10 - drop * 9;
        let frames_per_non_tenth_min = frames_per_min_nominal - drop;
        let d = frame_index / frames_per_10_min;
        let m = frame_index % frames_per_10_min;
        let adjusted = if m < drop {
            frame_index + drop * 9 * d
        } else {
            let extra_mins = (m - drop) / frames_per_non_tenth_min;
            frame_index + drop * 9 * d + drop * extra_mins
        };
        let frames = (adjusted % nominal) as u32;
        let total_secs = adjusted / nominal;
        let seconds = (total_secs % 60) as u32;
        let total_mins = total_secs / 60;
        let minutes = (total_mins % 60) as u32;
        let hours = (total_mins / 60) as u32;
        SmpteTimecode {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame: true,
        }
    }

    pub fn timecode_to_frame_index(self, tc: SmpteTimecode) -> Result<u64, RulerSpecError> {
        let nominal = self.nominal_fps();
        if tc.minutes >= 60 || tc.seconds >= 60 || tc.frames >= nominal {
            return Err(RulerSpecError::InvalidSmpteTimecode {
                detail: format!(
                    "字段越界 {:02}:{:02}:{:02}{}{:02}（标称帧率 {}）",
                    tc.hours,
                    tc.minutes,
                    tc.seconds,
                    if tc.drop_frame { ";" } else { ":" },
                    tc.frames,
                    nominal
                ),
            });
        }
        if self.is_drop_frame() != tc.drop_frame {
            return Err(RulerSpecError::InvalidSmpteTimecode {
                detail: format!("丢帧标记与帧率 {} 不匹配", self.display_name()),
            });
        }
        let drop = self.drop_frames_per_minute();
        if self.is_drop_frame()
            && tc.seconds == 0
            && tc.minutes % 10 != 0
            && u64::from(tc.frames) < drop
        {
            return Err(RulerSpecError::InvalidSmpteTimecode {
                detail: format!(
                    "非法丢帧时间码 {:02}:{:02}:{:02};{:02}（非整十分钟边界已跳过前 {} 帧）",
                    tc.hours, tc.minutes, tc.seconds, tc.frames, drop
                ),
            });
        }
        let total_mins = u64::from(tc.hours) * 60 + u64::from(tc.minutes);
        let nominal_u64 = u64::from(nominal);
        let raw_frames =
            (total_mins * 60 + u64::from(tc.seconds)) * nominal_u64 + u64::from(tc.frames);
        if !self.is_drop_frame() {
            return Ok(raw_frames);
        }
        let dropped_total = drop * (total_mins - total_mins / 10);
        Ok(raw_frames - dropped_total)
    }

    pub fn is_drop_frame_minute_boundary(self, frame_index: u64) -> bool {
        if !self.is_drop_frame() || frame_index == 0 {
            return false;
        }
        let tc = self.frame_index_to_timecode(frame_index);
        tc.seconds == 0
            && tc.minutes % 10 != 0
            && u64::from(tc.frames) == self.drop_frames_per_minute()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SmpteTimecode {
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
    pub frames: u32,
    pub drop_frame: bool,
}

impl SmpteTimecode {
    pub fn format_full(self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }

    pub fn format_compact(self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        if self.hours == 0 && self.frames == 0 {
            format!("{:02}:{:02}", self.minutes, self.seconds)
        } else if self.hours == 0 {
            format!(
                "{:02}:{:02}{}{:02}",
                self.minutes, self.seconds, sep, self.frames
            )
        } else if self.frames == 0 {
            format!("{:02}:{:02}:{:02}", self.hours, self.minutes, self.seconds)
        } else {
            self.format_full()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondaryTimecodeMode {
    Seconds,
    Smpte {
        frame_rate: SmpteFrameRate,
        start_offset_frames: u64,
    },
    Samples {
        sample_rate_hz: u32,
    },
}

impl SecondaryTimecodeMode {
    pub fn validate(self) -> Result<(), RulerSpecError> {
        match self {
            Self::Seconds => Ok(()),
            Self::Smpte { .. } => Ok(()),
            Self::Samples { sample_rate_hz } => {
                if !(8_000..=768_000).contains(&sample_rate_hz) {
                    return Err(RulerSpecError::InvalidSampleRate { sample_rate_hz });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondaryTrackVisibility {
    Visible,
    Hidden,
    AutoCompact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridSourceMode {
    PrimaryMusical,
    SecondaryTimecode,
    DualOverlay,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineViewportSpec {
    pub viewport_width_px: f64,
    pub view_start_sec: f64,
    pub pixels_per_second: f64,
    pub device_pixel_ratio: f64,
}

impl TimelineViewportSpec {
    pub fn validate(&self) -> Result<(), RulerSpecError> {
        if !self.viewport_width_px.is_finite() || self.viewport_width_px <= 0.0 {
            return Err(RulerSpecError::InvalidViewportWidth {
                width_px: format!("{}", self.viewport_width_px),
            });
        }
        if !self.view_start_sec.is_finite() || self.view_start_sec < 0.0 {
            return Err(RulerSpecError::InvalidStartTime {
                value: format!("{}", self.view_start_sec),
            });
        }
        if !self.pixels_per_second.is_finite() || self.pixels_per_second <= 0.0 {
            return Err(RulerSpecError::InvalidPixelsPerSecond {
                value: format!("{}", self.pixels_per_second),
            });
        }
        if !self.device_pixel_ratio.is_finite()
            || self.device_pixel_ratio <= 0.0
            || self.device_pixel_ratio > 8.0
        {
            return Err(RulerSpecError::InvalidDevicePixelRatio {
                value: format!("{}", self.device_pixel_ratio),
            });
        }
        Ok(())
    }

    pub fn view_end_sec(&self) -> f64 {
        self.view_start_sec + self.viewport_width_px / self.pixels_per_second
    }

    pub fn seconds_to_x(&self, seconds: f64) -> f64 {
        (seconds - self.view_start_sec) * self.pixels_per_second
    }

    pub fn snap_stroke_x(&self, x_px: f64) -> f64 {
        let dpr = self.device_pixel_ratio;
        ((x_px * dpr).floor() + 0.5) / dpr
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RulerDensityPolicy {
    pub min_major_tick_px: f64,
    pub min_minor_tick_px: f64,
    pub min_grid_line_px: f64,
    pub min_label_gap_px: f64,
    pub label_padding_px: f64,
    pub char_width_px: f64,
    pub narrow_char_width_px: f64,
    pub max_grid_lines: usize,
    pub enable_compact_fallback: bool,
}

impl Default for RulerDensityPolicy {
    fn default() -> Self {
        Self {
            min_major_tick_px: 72.0,
            min_minor_tick_px: 12.0,
            min_grid_line_px: 8.0,
            min_label_gap_px: 8.0,
            label_padding_px: 4.0,
            char_width_px: 7.0,
            narrow_char_width_px: 3.5,
            max_grid_lines: 512,
            enable_compact_fallback: true,
        }
    }
}

impl RulerDensityPolicy {
    pub fn validate(&self) -> Result<(), RulerSpecError> {
        let checks = [
            ("min_major_tick_px", self.min_major_tick_px, true),
            ("min_minor_tick_px", self.min_minor_tick_px, true),
            ("min_grid_line_px", self.min_grid_line_px, true),
            ("min_label_gap_px", self.min_label_gap_px, false),
            ("label_padding_px", self.label_padding_px, false),
            ("char_width_px", self.char_width_px, true),
            ("narrow_char_width_px", self.narrow_char_width_px, true),
        ];
        for (name, val, strictly_positive) in checks {
            let invalid = if strictly_positive {
                !val.is_finite() || val <= 0.0
            } else {
                !val.is_finite() || val < 0.0
            };
            if invalid {
                return Err(RulerSpecError::InvalidSpacingConstraint {
                    field: name.to_string(),
                    detail: format!("数值 {} 不满足约束要求", val),
                });
            }
        }
        if self.min_minor_tick_px > self.min_major_tick_px {
            return Err(RulerSpecError::InvalidSpacingConstraint {
                field: "min_minor_tick_px".to_string(),
                detail: "次刻度最小间距不能大于主刻度最小间距".to_string(),
            });
        }
        if self.max_grid_lines == 0 {
            return Err(RulerSpecError::InvalidGridBudget {
                max_grid_lines: self.max_grid_lines,
            });
        }
        Ok(())
    }

    pub fn estimate_label_width_px(&self, text: &str) -> f64 {
        let mut width = self.label_padding_px * 2.0;
        for ch in text.chars() {
            if matches!(ch, ':' | ';' | '.' | ',' | ' ') {
                width += self.narrow_char_width_px;
            } else {
                width += self.char_width_px;
            }
        }
        width
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DualRulerGeometrySpec {
    pub primary_height_px: f64,
    pub secondary_height_px: f64,
    pub divider_height_px: f64,
    pub auto_compact_width_threshold_px: f64,
    pub secondary_visibility: SecondaryTrackVisibility,
}

impl Default for DualRulerGeometrySpec {
    fn default() -> Self {
        Self {
            primary_height_px: 26.0,
            secondary_height_px: 22.0,
            divider_height_px: 1.0,
            auto_compact_width_threshold_px: 360.0,
            secondary_visibility: SecondaryTrackVisibility::Visible,
        }
    }
}

impl DualRulerGeometrySpec {
    pub fn validate(&self) -> Result<(), RulerSpecError> {
        if !self.primary_height_px.is_finite() || self.primary_height_px < 12.0 {
            return Err(RulerSpecError::InvalidTrackGeometry {
                detail: format!(
                    "主标尺高度 {} 无效（必须不少于 12.0 像素）",
                    self.primary_height_px
                ),
            });
        }
        if !self.secondary_height_px.is_finite() || self.secondary_height_px < 10.0 {
            return Err(RulerSpecError::InvalidTrackGeometry {
                detail: format!(
                    "副标尺高度 {} 无效（必须不少于 10.0 像素）",
                    self.secondary_height_px
                ),
            });
        }
        if !self.divider_height_px.is_finite() || self.divider_height_px < 0.0 {
            return Err(RulerSpecError::InvalidTrackGeometry {
                detail: format!(
                    "分隔线高度 {} 无效（必须为非负有限数）",
                    self.divider_height_px
                ),
            });
        }
        if !self.auto_compact_width_threshold_px.is_finite()
            || self.auto_compact_width_threshold_px < 0.0
        {
            return Err(RulerSpecError::InvalidTrackGeometry {
                detail: format!(
                    "自动折叠宽度阈值 {} 无效（必须为非负有限数）",
                    self.auto_compact_width_threshold_px
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackRect {
    pub x_px: f64,
    pub y_px: f64,
    pub width_px: f64,
    pub height_px: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DualRulerTrackLayout {
    pub primary_rect: TrackRect,
    pub secondary_rect: Option<TrackRect>,
    pub divider_y_px: Option<f64>,
    pub total_height_px: f64,
    pub secondary_collapsed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RulerTrackKind {
    PrimaryMusical,
    SecondaryTimecode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TickTier {
    Major,
    Minor,
    Subdivision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LabelPriority {
    BoundaryAnchor = 4,
    MajorTick = 3,
    MinorTick = 2,
    SecondaryDetail = 1,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RulerTickMark {
    pub track: RulerTrackKind,
    pub tier: TickTier,
    pub x_px: f64,
    pub snapped_x_px: f64,
    pub time_sec: f64,
    pub height_ratio: f64,
    pub color: RgbaColorToken,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedRulerLabel {
    pub track: RulerTrackKind,
    pub priority: LabelPriority,
    pub x_px: f64,
    pub width_px: f64,
    pub time_sec: f64,
    pub text: String,
    pub used_compact_form: bool,
    pub color: RgbaColorToken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GridLineTier {
    PrimaryBar,
    PrimaryBeat,
    PrimarySubdivision,
    SecondaryMajor,
    SecondaryMinor,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineGridLine {
    pub source: RulerTrackKind,
    pub tier: GridLineTier,
    pub x_px: f64,
    pub snapped_x_px: f64,
    pub time_sec: f64,
    pub stroke_width_px: f64,
    pub opacity: f64,
    pub dash_pattern: Option<(f64, f64)>,
    pub z_order: u8,
    pub color: RgbaColorToken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BoundaryMarkerKind {
    TempoChange,
    TimeSignatureChange,
    SmpteDropFrameJump,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RulerBoundaryMarker {
    pub kind: BoundaryMarkerKind,
    pub x_px: f64,
    pub snapped_x_px: f64,
    pub time_sec: f64,
    pub label: String,
    pub color: RgbaColorToken,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapTarget {
    pub time_sec: f64,
    pub x_px: f64,
    pub source: RulerTrackKind,
    pub tier: GridLineTier,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DensityDecimationMetrics {
    pub major_step_label: String,
    pub minor_step_label: String,
    pub effective_major_px: f64,
    pub effective_minor_px: f64,
    pub decimation_factor: u32,
    pub minor_ticks_suppressed: bool,
    pub sub_grid_suppressed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LabelCollisionStats {
    pub total_candidates: usize,
    pub placed_full: usize,
    pub placed_compact: usize,
    pub culled_by_collision: usize,
    pub culled_out_of_bounds: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RulerLayoutAuditReport {
    pub primary_labels_overlap_free: bool,
    pub secondary_labels_overlap_free: bool,
    pub grid_lines_within_budget: bool,
    pub grid_lines_truncated: bool,
    pub primary_tick_count: usize,
    pub secondary_tick_count: usize,
    pub grid_line_count: usize,
    pub snap_target_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RulerRenderPlan {
    pub layout: DualRulerTrackLayout,
    pub primary_metrics: DensityDecimationMetrics,
    pub secondary_metrics: Option<DensityDecimationMetrics>,
    pub primary_ticks: Vec<RulerTickMark>,
    pub primary_labels: Vec<PlacedRulerLabel>,
    pub primary_collision_stats: LabelCollisionStats,
    pub secondary_ticks: Vec<RulerTickMark>,
    pub secondary_labels: Vec<PlacedRulerLabel>,
    pub secondary_collision_stats: LabelCollisionStats,
    pub grid_lines: Vec<TimelineGridLine>,
    pub boundary_markers: Vec<RulerBoundaryMarker>,
    pub snap_targets_by_micros: BTreeMap<i64, SnapTarget>,
    pub audit_report: RulerLayoutAuditReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualRulerRenderRequest {
    pub timebase: MusicalTimebase,
    pub viewport: TimelineViewportSpec,
    pub secondary_mode: SecondaryTimecodeMode,
    pub grid_mode: GridSourceMode,
    pub density_policy: RulerDensityPolicy,
    pub geometry: DualRulerGeometrySpec,
    pub theme: RulerThemeTokens,
}

#[derive(Debug, Clone)]
struct LabelCandidate {
    track: RulerTrackKind,
    priority: LabelPriority,
    x_px: f64,
    time_sec: f64,
    full_text: String,
    compact_text: String,
    color: RgbaColorToken,
}

#[derive(Debug, Clone, Copy)]
struct MusicalStepSelection {
    major_ticks: u64,
    minor_ticks: u64,
    sub_ticks: u64,
    major_label: &'static str,
    minor_label: &'static str,
    decimation_factor: u32,
}

#[derive(Debug, Clone, Copy)]
struct NumericStepSelection {
    major_units: u64,
    minor_units: u64,
    decimation_factor: u32,
}

pub fn build_dual_ruler_render_plan(
    request: &DualRulerRenderRequest,
) -> Result<RulerRenderPlan, RulerSpecError> {
    request.viewport.validate()?;
    request.secondary_mode.validate()?;
    request.density_policy.validate()?;
    request.geometry.validate()?;

    let layout = compute_dual_track_layout(&request.viewport, &request.geometry);
    let (primary_metrics, primary_ticks, primary_candidates, mut primary_grid, mut markers) =
        compute_primary_musical_track(request);

    let (primary_labels, primary_collision_stats) = resolve_label_collisions(
        primary_candidates,
        request.viewport.viewport_width_px,
        &request.density_policy,
    );

    let (
        secondary_metrics,
        secondary_ticks,
        secondary_labels,
        secondary_collision_stats,
        mut secondary_grid,
        secondary_markers,
    ) = if layout.secondary_collapsed {
        (
            None,
            Vec::new(),
            Vec::new(),
            LabelCollisionStats::default(),
            Vec::new(),
            Vec::new(),
        )
    } else {
        let (metrics, ticks, candidates, grid, sec_markers) =
            compute_secondary_timecode_track(request);
        let (labels, stats) = resolve_label_collisions(
            candidates,
            request.viewport.viewport_width_px,
            &request.density_policy,
        );
        (Some(metrics), ticks, labels, stats, grid, sec_markers)
    };

    markers.extend(secondary_markers);
    markers.sort_by(|a, b| a.x_px.total_cmp(&b.x_px).then_with(|| a.kind.cmp(&b.kind)));

    let mut combined_grid = match request.grid_mode {
        GridSourceMode::PrimaryMusical => {
            let mut lines = Vec::new();
            lines.append(&mut primary_grid);
            lines
        }
        GridSourceMode::SecondaryTimecode => {
            let mut lines = Vec::new();
            if layout.secondary_collapsed {
                let (_, _, _, sec_grid, _) = compute_secondary_timecode_track(request);
                lines.extend(sec_grid);
            } else {
                lines.append(&mut secondary_grid);
            }
            lines
        }
        GridSourceMode::DualOverlay => {
            let mut lines = Vec::with_capacity(primary_grid.len() + secondary_grid.len());
            lines.append(&mut secondary_grid);
            lines.append(&mut primary_grid);
            lines
        }
    };

    combined_grid.sort_by(|a, b| {
        a.z_order
            .cmp(&b.z_order)
            .then_with(|| a.x_px.total_cmp(&b.x_px))
    });

    let mut grid_lines_truncated = false;
    if combined_grid.len() > request.density_policy.max_grid_lines {
        combined_grid =
            trim_grid_lines_by_priority(combined_grid, request.density_policy.max_grid_lines);
        grid_lines_truncated = true;
    }

    let snap_targets_by_micros = build_snap_targets(&combined_grid, request);

    let primary_overlap_free =
        verify_labels_non_overlapping(&primary_labels, request.density_policy.min_label_gap_px);
    let secondary_overlap_free =
        verify_labels_non_overlapping(&secondary_labels, request.density_policy.min_label_gap_px);

    let audit_report = RulerLayoutAuditReport {
        primary_labels_overlap_free: primary_overlap_free,
        secondary_labels_overlap_free: secondary_overlap_free,
        grid_lines_within_budget: combined_grid.len() <= request.density_policy.max_grid_lines,
        grid_lines_truncated,
        primary_tick_count: primary_ticks.len(),
        secondary_tick_count: secondary_ticks.len(),
        grid_line_count: combined_grid.len(),
        snap_target_count: snap_targets_by_micros.len(),
    };

    Ok(RulerRenderPlan {
        layout,
        primary_metrics,
        secondary_metrics,
        primary_ticks,
        primary_labels,
        primary_collision_stats,
        secondary_ticks,
        secondary_labels,
        secondary_collision_stats,
        grid_lines: combined_grid,
        boundary_markers: markers,
        snap_targets_by_micros,
        audit_report,
    })
}

pub fn find_nearest_snap_target<'a>(
    plan: &'a RulerRenderPlan,
    query_time_sec: f64,
    max_distance_px: f64,
    viewport: &TimelineViewportSpec,
) -> Option<&'a SnapTarget> {
    if !query_time_sec.is_finite() || !max_distance_px.is_finite() || max_distance_px < 0.0 {
        return None;
    }
    let query_x = viewport.seconds_to_x(query_time_sec);
    let query_micros = (query_time_sec * 1_000_000.0).round() as i64;
    let mut best: Option<(f64, &'a SnapTarget)> = None;
    if let Some((_, target)) = plan
        .snap_targets_by_micros
        .range(..=query_micros)
        .next_back()
    {
        let dist = (target.x_px - query_x).abs();
        if dist <= max_distance_px {
            best = Some((dist, target));
        }
    }
    if let Some((_, target)) = plan.snap_targets_by_micros.range(query_micros..).next() {
        let dist = (target.x_px - query_x).abs();
        if dist <= max_distance_px {
            best = match best {
                Some((best_dist, best_target)) if best_dist <= dist => {
                    Some((best_dist, best_target))
                }
                _ => Some((dist, target)),
            };
        }
    }
    best.map(|(_, t)| t)
}

fn compute_dual_track_layout(
    viewport: &TimelineViewportSpec,
    geometry: &DualRulerGeometrySpec,
) -> DualRulerTrackLayout {
    let secondary_collapsed = match geometry.secondary_visibility {
        SecondaryTrackVisibility::Visible => false,
        SecondaryTrackVisibility::Hidden => true,
        SecondaryTrackVisibility::AutoCompact => {
            viewport.viewport_width_px < geometry.auto_compact_width_threshold_px
        }
    };
    let primary_rect = TrackRect {
        x_px: 0.0,
        y_px: 0.0,
        width_px: viewport.viewport_width_px,
        height_px: geometry.primary_height_px,
    };
    if secondary_collapsed {
        DualRulerTrackLayout {
            primary_rect,
            secondary_rect: None,
            divider_y_px: None,
            total_height_px: geometry.primary_height_px,
            secondary_collapsed: true,
        }
    } else {
        let divider_y = geometry.primary_height_px;
        let secondary_y = divider_y + geometry.divider_height_px;
        let secondary_rect = TrackRect {
            x_px: 0.0,
            y_px: secondary_y,
            width_px: viewport.viewport_width_px,
            height_px: geometry.secondary_height_px,
        };
        DualRulerTrackLayout {
            primary_rect,
            secondary_rect: Some(secondary_rect),
            divider_y_px: Some(divider_y),
            total_height_px: secondary_y + geometry.secondary_height_px,
            secondary_collapsed: false,
        }
    }
}

fn select_musical_step(
    ppq: u32,
    sig: TimeSignature,
    bpm: f64,
    pixels_per_second: f64,
    policy: &RulerDensityPolicy,
) -> MusicalStepSelection {
    let bar_ticks = sig.ticks_per_bar(ppq).max(1);
    let beat_ticks = sig.ticks_per_beat(ppq).max(1);
    let eighth_ticks = (beat_ticks / 2).max(1);
    let sixteenth_ticks = (u64::from(ppq) / 4).max(1);
    let thirty_second_ticks = (u64::from(ppq) / 8).max(1);
    let sec_per_tick = 60.0 / (bpm * f64::from(ppq));
    let px_per_tick = sec_per_tick * pixels_per_second;

    let candidates: [(u64, u64, u64, &'static str, &'static str, u32); 11] = [
        (
            beat_ticks,
            sixteenth_ticks,
            thirty_second_ticks,
            "1 拍",
            "1/16 音符",
            1,
        ),
        (bar_ticks, beat_ticks, sixteenth_ticks, "1 小节", "1 拍", 1),
        (bar_ticks, beat_ticks, eighth_ticks, "1 小节", "1 拍", 1),
        (bar_ticks * 2, bar_ticks, beat_ticks, "2 小节", "1 小节", 2),
        (bar_ticks * 4, bar_ticks, beat_ticks, "4 小节", "1 小节", 4),
        (
            bar_ticks * 8,
            bar_ticks * 2,
            bar_ticks,
            "8 小节",
            "2 小节",
            8,
        ),
        (
            bar_ticks * 16,
            bar_ticks * 4,
            bar_ticks,
            "16 小节",
            "4 小节",
            16,
        ),
        (
            bar_ticks * 32,
            bar_ticks * 8,
            bar_ticks * 2,
            "32 小节",
            "8 小节",
            32,
        ),
        (
            bar_ticks * 64,
            bar_ticks * 16,
            bar_ticks * 4,
            "64 小节",
            "16 小节",
            64,
        ),
        (
            bar_ticks * 128,
            bar_ticks * 32,
            bar_ticks * 8,
            "128 小节",
            "32 小节",
            128,
        ),
        (
            bar_ticks * 256,
            bar_ticks * 64,
            bar_ticks * 16,
            "256 小节",
            "64 小节",
            256,
        ),
    ];

    for (major, minor, sub, major_lbl, minor_lbl, factor) in candidates {
        let major_px = (major as f64) * px_per_tick;
        if major_px >= policy.min_major_tick_px {
            return MusicalStepSelection {
                major_ticks: major,
                minor_ticks: minor,
                sub_ticks: sub,
                major_label: major_lbl,
                minor_label: minor_lbl,
                decimation_factor: factor,
            };
        }
    }

    let last = candidates[candidates.len() - 1];
    MusicalStepSelection {
        major_ticks: last.0,
        minor_ticks: last.1,
        sub_ticks: last.2,
        major_label: last.3,
        minor_label: last.4,
        decimation_factor: last.5,
    }
}

fn compute_primary_musical_track(
    request: &DualRulerRenderRequest,
) -> (
    DensityDecimationMetrics,
    Vec<RulerTickMark>,
    Vec<LabelCandidate>,
    Vec<TimelineGridLine>,
    Vec<RulerBoundaryMarker>,
) {
    let tb = &request.timebase;
    let vp = &request.viewport;
    let policy = &request.density_policy;
    let theme = &request.theme;

    let start_sec = vp.view_start_sec;
    let end_sec = vp.view_end_sec();
    let start_tick = tb.seconds_to_tick(start_sec);
    let end_tick = tb
        .seconds_to_tick(end_sec)
        .saturating_add(u64::from(tb.ppq()));

    let mid_tick = start_tick.saturating_add(end_tick.saturating_sub(start_tick) / 2);
    let ref_sig = tb.signature_at_tick(mid_tick);
    let ref_bpm = tb.bpm_at_tick(mid_tick);
    let step = select_musical_step(tb.ppq(), ref_sig, ref_bpm, vp.pixels_per_second, policy);

    let sec_per_tick = 60.0 / (ref_bpm * f64::from(tb.ppq()));
    let px_per_tick = sec_per_tick * vp.pixels_per_second;
    let effective_major_px = (step.major_ticks as f64) * px_per_tick;
    let effective_minor_px = (step.minor_ticks as f64) * px_per_tick;
    let effective_sub_px = (step.sub_ticks as f64) * px_per_tick;

    let minor_suppressed = effective_minor_px < policy.min_minor_tick_px;
    let sub_suppressed = effective_sub_px < policy.min_grid_line_px;

    let iter_step = if !sub_suppressed && step.sub_ticks > 0 {
        step.sub_ticks
    } else if !minor_suppressed && step.minor_ticks > 0 {
        step.minor_ticks
    } else {
        step.major_ticks.max(1)
    };

    let mut ticks = Vec::new();
    let mut labels = Vec::new();
    let mut grid_lines = Vec::new();
    let mut markers = Vec::new();
    let mut emitted_ticks = BTreeSet::new();

    for pt in tb.tempo_points() {
        let t_sec = tb.tick_to_seconds(pt.tick);
        let x = vp.seconds_to_x(t_sec);
        if x >= -1.0 && x <= vp.viewport_width_px + 1.0 && pt.tick > 0 {
            markers.push(RulerBoundaryMarker {
                kind: BoundaryMarkerKind::TempoChange,
                x_px: x,
                snapped_x_px: vp.snap_stroke_x(x),
                time_sec: t_sec,
                label: format!("{:.1} BPM", pt.bpm),
                color: theme.tempo_marker,
            });
        }
    }

    for sig_pt in tb.time_signatures() {
        let t_sec = tb.tick_to_seconds(sig_pt.tick);
        let x = vp.seconds_to_x(t_sec);
        if x >= -1.0 && x <= vp.viewport_width_px + 1.0 && sig_pt.tick > 0 {
            markers.push(RulerBoundaryMarker {
                kind: BoundaryMarkerKind::TimeSignatureChange,
                x_px: x,
                snapped_x_px: vp.snap_stroke_x(x),
                time_sec: t_sec,
                label: format!(
                    "{}/{}",
                    sig_pt.signature.numerator, sig_pt.signature.denominator
                ),
                color: theme.tempo_marker,
            });
        }
    }

    let first_aligned = (start_tick / iter_step) * iter_step;
    let mut current_tick = first_aligned;
    let max_iterations = 16_384usize;
    let mut iter_count = 0usize;

    while current_tick <= end_tick && iter_count < max_iterations {
        iter_count += 1;
        if emitted_ticks.insert(current_tick) {
            let t_sec = tb.tick_to_seconds(current_tick);
            let x = vp.seconds_to_x(t_sec);
            if x >= -1.0 && x <= vp.viewport_width_px + 1.0 {
                let snapped_x = vp.snap_stroke_x(x);
                let is_major = current_tick % step.major_ticks == 0;
                let is_minor =
                    !is_major && !minor_suppressed && current_tick % step.minor_ticks == 0;
                let pos = tb.tick_to_musical_position(current_tick);
                let is_bar_boundary =
                    pos.beat == 1 && pos.sixteenth == 1 && pos.tick_remainder == 0;

                if is_major {
                    ticks.push(RulerTickMark {
                        track: RulerTrackKind::PrimaryMusical,
                        tier: TickTier::Major,
                        x_px: x,
                        snapped_x_px: snapped_x,
                        time_sec: t_sec,
                        height_ratio: 0.58,
                        color: theme.primary_major_tick,
                    });
                    labels.push(LabelCandidate {
                        track: RulerTrackKind::PrimaryMusical,
                        priority: if is_bar_boundary {
                            LabelPriority::BoundaryAnchor
                        } else {
                            LabelPriority::MajorTick
                        },
                        x_px: x,
                        time_sec: t_sec,
                        full_text: pos.format_full(),
                        compact_text: pos.format_compact(),
                        color: theme.primary_label,
                    });
                    grid_lines.push(TimelineGridLine {
                        source: RulerTrackKind::PrimaryMusical,
                        tier: if is_bar_boundary {
                            GridLineTier::PrimaryBar
                        } else {
                            GridLineTier::PrimaryBeat
                        },
                        x_px: x,
                        snapped_x_px: snapped_x,
                        time_sec: t_sec,
                        stroke_width_px: if is_bar_boundary { 1.0 } else { 0.75 },
                        opacity: if is_bar_boundary { 0.35 } else { 0.22 },
                        dash_pattern: None,
                        z_order: if is_bar_boundary { 5 } else { 4 },
                        color: if is_bar_boundary {
                            theme.primary_grid_bar
                        } else {
                            theme.primary_grid_beat
                        },
                    });
                } else if is_minor {
                    ticks.push(RulerTickMark {
                        track: RulerTrackKind::PrimaryMusical,
                        tier: TickTier::Minor,
                        x_px: x,
                        snapped_x_px: snapped_x,
                        time_sec: t_sec,
                        height_ratio: 0.32,
                        color: theme.primary_minor_tick,
                    });
                    if effective_minor_px >= policy.min_major_tick_px * 0.65 {
                        labels.push(LabelCandidate {
                            track: RulerTrackKind::PrimaryMusical,
                            priority: LabelPriority::MinorTick,
                            x_px: x,
                            time_sec: t_sec,
                            full_text: pos.format_full(),
                            compact_text: pos.format_compact(),
                            color: theme.primary_label,
                        });
                    }
                    grid_lines.push(TimelineGridLine {
                        source: RulerTrackKind::PrimaryMusical,
                        tier: GridLineTier::PrimaryBeat,
                        x_px: x,
                        snapped_x_px: snapped_x,
                        time_sec: t_sec,
                        stroke_width_px: 0.75,
                        opacity: 0.18,
                        dash_pattern: None,
                        z_order: 3,
                        color: theme.primary_grid_beat,
                    });
                } else if !sub_suppressed {
                    ticks.push(RulerTickMark {
                        track: RulerTrackKind::PrimaryMusical,
                        tier: TickTier::Subdivision,
                        x_px: x,
                        snapped_x_px: snapped_x,
                        time_sec: t_sec,
                        height_ratio: 0.18,
                        color: theme.primary_minor_tick,
                    });
                    grid_lines.push(TimelineGridLine {
                        source: RulerTrackKind::PrimaryMusical,
                        tier: GridLineTier::PrimarySubdivision,
                        x_px: x,
                        snapped_x_px: snapped_x,
                        time_sec: t_sec,
                        stroke_width_px: 0.5,
                        opacity: 0.10,
                        dash_pattern: None,
                        z_order: 2,
                        color: theme.primary_grid_sub,
                    });
                }
            }
        }
        current_tick = current_tick.saturating_add(iter_step);
    }

    let metrics = DensityDecimationMetrics {
        major_step_label: step.major_label.to_string(),
        minor_step_label: step.minor_label.to_string(),
        effective_major_px,
        effective_minor_px,
        decimation_factor: step.decimation_factor,
        minor_ticks_suppressed: minor_suppressed,
        sub_grid_suppressed: sub_suppressed,
    };

    (metrics, ticks, labels, grid_lines, markers)
}

fn select_seconds_step_ms(
    pixels_per_second: f64,
    policy: &RulerDensityPolicy,
) -> NumericStepSelection {
    let ladder: [(u64, u64, u32); 18] = [
        (1, 1, 1),
        (5, 1, 1),
        (10, 2, 1),
        (25, 5, 1),
        (50, 10, 1),
        (100, 20, 1),
        (250, 50, 1),
        (500, 100, 1),
        (1_000, 200, 1),
        (2_000, 500, 2),
        (5_000, 1_000, 5),
        (10_000, 2_000, 10),
        (15_000, 5_000, 15),
        (30_000, 5_000, 30),
        (60_000, 15_000, 60),
        (300_000, 60_000, 300),
        (600_000, 120_000, 600),
        (3_600_000, 600_000, 3600),
    ];
    for (major_ms, minor_ms, factor) in ladder {
        let px = (major_ms as f64 / 1000.0) * pixels_per_second;
        if px >= policy.min_major_tick_px {
            return NumericStepSelection {
                major_units: major_ms,
                minor_units: minor_ms,
                decimation_factor: factor,
            };
        }
    }
    let last = ladder[ladder.len() - 1];
    NumericStepSelection {
        major_units: last.0,
        minor_units: last.1,
        decimation_factor: last.2,
    }
}

fn select_smpte_step_frames(
    rate: SmpteFrameRate,
    pixels_per_second: f64,
    policy: &RulerDensityPolicy,
) -> NumericStepSelection {
    let fps = u64::from(rate.nominal_fps());
    let half_sec = (fps / 2).max(1);
    let quarter_sec = (fps / 4).max(1);
    let ladder: [(u64, u64, u32); 14] = [
        (1, 1, 1),
        (2, 1, 2),
        (5, 1, 5),
        (quarter_sec, 1, quarter_sec as u32),
        (half_sec, quarter_sec, half_sec as u32),
        (fps, quarter_sec, 1),
        (fps * 2, half_sec, 2),
        (fps * 5, fps, 5),
        (fps * 10, fps * 2, 10),
        (fps * 15, fps * 5, 15),
        (fps * 30, fps * 5, 30),
        (fps * 60, fps * 15, 60),
        (fps * 300, fps * 60, 300),
        (fps * 600, fps * 120, 600),
    ];
    let exact_fps = rate.exact_fps();
    for (major_f, minor_f, factor) in ladder {
        let px = (major_f as f64 / exact_fps) * pixels_per_second;
        if px >= policy.min_major_tick_px {
            return NumericStepSelection {
                major_units: major_f,
                minor_units: minor_f.max(1),
                decimation_factor: factor,
            };
        }
    }
    let last = ladder[ladder.len() - 1];
    NumericStepSelection {
        major_units: last.0,
        minor_units: last.1.max(1),
        decimation_factor: last.2,
    }
}

fn select_samples_step(
    sample_rate_hz: u32,
    pixels_per_second: f64,
    policy: &RulerDensityPolicy,
) -> NumericStepSelection {
    let mut base = 1u64;
    let multipliers = [1u64, 2u64, 5u64];
    for _ in 0..10 {
        for &mult in &multipliers {
            let major = base.saturating_mul(mult);
            let px = (major as f64 / f64::from(sample_rate_hz)) * pixels_per_second;
            if px >= policy.min_major_tick_px {
                let minor = if mult == 2 {
                    (major / 4).max(1)
                } else {
                    (major / 5).max(1)
                };
                return NumericStepSelection {
                    major_units: major,
                    minor_units: minor,
                    decimation_factor: (major.min(u64::from(u32::MAX))) as u32,
                };
            }
        }
        base = base.saturating_mul(10);
    }
    NumericStepSelection {
        major_units: 10_000_000_000,
        minor_units: 2_000_000_000,
        decimation_factor: u32::MAX,
    }
}

fn format_seconds_full(ms: u64) -> String {
    let total_secs = ms / 1000;
    let rem_ms = ms % 1000;
    let secs = total_secs % 60;
    let total_mins = total_secs / 60;
    let mins = total_mins % 60;
    let hours = total_mins / 60;
    if hours > 0 {
        if rem_ms == 0 {
            format!("{:02}:{:02}:{:02}", hours, mins, secs)
        } else {
            format!("{:02}:{:02}:{:02}.{:03}", hours, mins, secs, rem_ms)
        }
    } else if rem_ms == 0 {
        format!("{:02}:{:02}", mins, secs)
    } else {
        format!("{:02}:{:02}.{:03}", mins, secs, rem_ms)
    }
}

fn format_seconds_compact(ms: u64) -> String {
    let total_secs = ms / 1000;
    let rem_ms = ms % 1000;
    let secs = total_secs % 60;
    let total_mins = total_secs / 60;
    let mins = total_mins % 60;
    let hours = total_mins / 60;
    if hours > 0 {
        format!("{}:{:02}:{:02}", hours, mins, secs)
    } else if rem_ms == 0 {
        format!("{}:{:02}", mins, secs)
    } else {
        format!("{}:{:02}.{}", mins, secs, rem_ms / 100)
    }
}

fn format_samples_full(sample: u64) -> String {
    let s = sample.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (idx, &b) in bytes.iter().enumerate() {
        if idx > 0 && (bytes.len() - idx) % 3 == 0 {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

fn format_samples_compact(sample: u64) -> String {
    if sample >= 1_000_000 {
        format!("{:.2}M", (sample as f64) / 1_000_000.0)
    } else if sample >= 1_000 {
        format!("{:.1}k", (sample as f64) / 1_000.0)
    } else {
        format!("{} smp", sample)
    }
}

fn compute_secondary_timecode_track(
    request: &DualRulerRenderRequest,
) -> (
    DensityDecimationMetrics,
    Vec<RulerTickMark>,
    Vec<LabelCandidate>,
    Vec<TimelineGridLine>,
    Vec<RulerBoundaryMarker>,
) {
    let vp = &request.viewport;
    let policy = &request.density_policy;
    let theme = &request.theme;
    let start_sec = vp.view_start_sec;
    let end_sec = vp.view_end_sec();

    let mut ticks = Vec::new();
    let mut labels = Vec::new();
    let mut grid_lines = Vec::new();
    let mut markers = Vec::new();
    let dash_for_overlay = if request.grid_mode == GridSourceMode::DualOverlay {
        Some((3.0, 3.0))
    } else {
        None
    };

    match request.secondary_mode {
        SecondaryTimecodeMode::Seconds => {
            let step = select_seconds_step_ms(vp.pixels_per_second, policy);
            let major_px = (step.major_units as f64 / 1000.0) * vp.pixels_per_second;
            let minor_px = (step.minor_units as f64 / 1000.0) * vp.pixels_per_second;
            let minor_suppressed =
                minor_px < policy.min_minor_tick_px || step.minor_units == step.major_units;
            let iter_step = if minor_suppressed {
                step.major_units
            } else {
                step.minor_units
            };
            let start_ms = (start_sec * 1000.0).floor() as u64;
            let end_ms = (end_sec * 1000.0).ceil() as u64;
            let mut cur_ms = (start_ms / iter_step) * iter_step;
            let mut count = 0usize;
            while cur_ms <= end_ms && count < 16_384 {
                count += 1;
                let t_sec = (cur_ms as f64) / 1000.0;
                let x = vp.seconds_to_x(t_sec);
                if x >= -1.0 && x <= vp.viewport_width_px + 1.0 {
                    let snapped_x = vp.snap_stroke_x(x);
                    let is_major = cur_ms % step.major_units == 0;
                    if is_major {
                        let is_minute_anchor = cur_ms % 60_000 == 0;
                        ticks.push(RulerTickMark {
                            track: RulerTrackKind::SecondaryTimecode,
                            tier: TickTier::Major,
                            x_px: x,
                            snapped_x_px: snapped_x,
                            time_sec: t_sec,
                            height_ratio: 0.55,
                            color: theme.secondary_major_tick,
                        });
                        labels.push(LabelCandidate {
                            track: RulerTrackKind::SecondaryTimecode,
                            priority: if is_minute_anchor {
                                LabelPriority::BoundaryAnchor
                            } else {
                                LabelPriority::MajorTick
                            },
                            x_px: x,
                            time_sec: t_sec,
                            full_text: format_seconds_full(cur_ms),
                            compact_text: format_seconds_compact(cur_ms),
                            color: theme.secondary_label,
                        });
                        grid_lines.push(TimelineGridLine {
                            source: RulerTrackKind::SecondaryTimecode,
                            tier: GridLineTier::SecondaryMajor,
                            x_px: x,
                            snapped_x_px: snapped_x,
                            time_sec: t_sec,
                            stroke_width_px: 0.75,
                            opacity: 0.24,
                            dash_pattern: dash_for_overlay,
                            z_order: 2,
                            color: theme.secondary_grid_major,
                        });
                    } else {
                        ticks.push(RulerTickMark {
                            track: RulerTrackKind::SecondaryTimecode,
                            tier: TickTier::Minor,
                            x_px: x,
                            snapped_x_px: snapped_x,
                            time_sec: t_sec,
                            height_ratio: 0.28,
                            color: theme.secondary_minor_tick,
                        });
                        if minor_px >= policy.min_grid_line_px {
                            grid_lines.push(TimelineGridLine {
                                source: RulerTrackKind::SecondaryTimecode,
                                tier: GridLineTier::SecondaryMinor,
                                x_px: x,
                                snapped_x_px: snapped_x,
                                time_sec: t_sec,
                                stroke_width_px: 0.5,
                                opacity: 0.12,
                                dash_pattern: dash_for_overlay,
                                z_order: 1,
                                color: theme.secondary_grid_minor,
                            });
                        }
                    }
                }
                cur_ms = cur_ms.saturating_add(iter_step);
            }
            let metrics = DensityDecimationMetrics {
                major_step_label: format!("{} ms", step.major_units),
                minor_step_label: format!("{} ms", step.minor_units),
                effective_major_px: major_px,
                effective_minor_px: minor_px,
                decimation_factor: step.decimation_factor,
                minor_ticks_suppressed: minor_suppressed,
                sub_grid_suppressed: minor_px < policy.min_grid_line_px,
            };
            (metrics, ticks, labels, grid_lines, markers)
        }
        SecondaryTimecodeMode::Smpte {
            frame_rate,
            start_offset_frames,
        } => {
            let step = select_smpte_step_frames(frame_rate, vp.pixels_per_second, policy);
            let exact_fps = frame_rate.exact_fps();
            let major_px = (step.major_units as f64 / exact_fps) * vp.pixels_per_second;
            let minor_px = (step.minor_units as f64 / exact_fps) * vp.pixels_per_second;
            let minor_suppressed =
                minor_px < policy.min_minor_tick_px || step.minor_units == step.major_units;
            let iter_step = if minor_suppressed {
                step.major_units
            } else {
                step.minor_units
            };
            let start_frame = frame_rate.seconds_to_frame_index(start_sec);
            let end_frame = frame_rate.seconds_to_frame_index(end_sec).saturating_add(1);
            let mut cur_frame = (start_frame / iter_step) * iter_step;
            let mut count = 0usize;
            while cur_frame <= end_frame && count < 16_384 {
                count += 1;
                let t_sec = frame_rate.frame_index_to_seconds(cur_frame);
                let x = vp.seconds_to_x(t_sec);
                if x >= -1.0 && x <= vp.viewport_width_px + 1.0 {
                    let snapped_x = vp.snap_stroke_x(x);
                    let display_frame = cur_frame.saturating_add(start_offset_frames);
                    let tc = frame_rate.frame_index_to_timecode(display_frame);
                    let is_major = cur_frame % step.major_units == 0;
                    if is_major {
                        let is_boundary = tc.seconds == 0
                            && tc.frames <= frame_rate.drop_frames_per_minute() as u32;
                        ticks.push(RulerTickMark {
                            track: RulerTrackKind::SecondaryTimecode,
                            tier: TickTier::Major,
                            x_px: x,
                            snapped_x_px: snapped_x,
                            time_sec: t_sec,
                            height_ratio: 0.58,
                            color: theme.secondary_major_tick,
                        });
                        labels.push(LabelCandidate {
                            track: RulerTrackKind::SecondaryTimecode,
                            priority: if is_boundary {
                                LabelPriority::BoundaryAnchor
                            } else {
                                LabelPriority::MajorTick
                            },
                            x_px: x,
                            time_sec: t_sec,
                            full_text: tc.format_full(),
                            compact_text: tc.format_compact(),
                            color: theme.secondary_label,
                        });
                        grid_lines.push(TimelineGridLine {
                            source: RulerTrackKind::SecondaryTimecode,
                            tier: GridLineTier::SecondaryMajor,
                            x_px: x,
                            snapped_x_px: snapped_x,
                            time_sec: t_sec,
                            stroke_width_px: 0.75,
                            opacity: 0.26,
                            dash_pattern: dash_for_overlay,
                            z_order: 2,
                            color: theme.secondary_grid_major,
                        });
                    } else {
                        ticks.push(RulerTickMark {
                            track: RulerTrackKind::SecondaryTimecode,
                            tier: TickTier::Minor,
                            x_px: x,
                            snapped_x_px: snapped_x,
                            time_sec: t_sec,
                            height_ratio: 0.30,
                            color: theme.secondary_minor_tick,
                        });
                        if minor_px >= policy.min_grid_line_px {
                            grid_lines.push(TimelineGridLine {
                                source: RulerTrackKind::SecondaryTimecode,
                                tier: GridLineTier::SecondaryMinor,
                                x_px: x,
                                snapped_x_px: snapped_x,
                                time_sec: t_sec,
                                stroke_width_px: 0.5,
                                opacity: 0.13,
                                dash_pattern: dash_for_overlay,
                                z_order: 1,
                                color: theme.secondary_grid_minor,
                            });
                        }
                    }
                }
                cur_frame = cur_frame.saturating_add(iter_step);
            }

            if frame_rate.is_drop_frame() {
                let nominal = u64::from(frame_rate.nominal_fps());
                let drop = frame_rate.drop_frames_per_minute();
                let frames_per_non_tenth = nominal * 60 - drop;
                let first_total = start_frame.saturating_add(start_offset_frames);
                let last_total = end_frame.saturating_add(start_offset_frames);
                let start_min_est = first_total / frames_per_non_tenth;
                let end_min_est = (last_total / frames_per_non_tenth).saturating_add(2);
                let mut m_idx = start_min_est.max(1);
                let mut marker_cap = 0usize;
                while m_idx <= end_min_est && marker_cap < 512 {
                    if m_idx % 10 != 0 {
                        let hours = (m_idx / 60) as u32;
                        let mins = (m_idx % 60) as u32;
                        let tc = SmpteTimecode {
                            hours,
                            minutes: mins,
                            seconds: 0,
                            frames: drop as u32,
                            drop_frame: true,
                        };
                        if let Ok(abs_frame) = frame_rate.timecode_to_frame_index(tc) {
                            if abs_frame >= start_offset_frames {
                                let rel_frame = abs_frame - start_offset_frames;
                                let t_sec = frame_rate.frame_index_to_seconds(rel_frame);
                                let x = vp.seconds_to_x(t_sec);
                                if x >= -1.0 && x <= vp.viewport_width_px + 1.0 {
                                    marker_cap += 1;
                                    markers.push(RulerBoundaryMarker {
                                        kind: BoundaryMarkerKind::SmpteDropFrameJump,
                                        x_px: x,
                                        snapped_x_px: vp.snap_stroke_x(x),
                                        time_sec: t_sec,
                                        label: format!("DF+{} {}", drop, tc.format_full()),
                                        color: theme.drop_frame_marker,
                                    });
                                }
                            }
                        }
                    }
                    m_idx += 1;
                }
            }

            let metrics = DensityDecimationMetrics {
                major_step_label: format!(
                    "{} 帧 ({})",
                    step.major_units,
                    frame_rate.display_name()
                ),
                minor_step_label: format!("{} 帧", step.minor_units),
                effective_major_px: major_px,
                effective_minor_px: minor_px,
                decimation_factor: step.decimation_factor,
                minor_ticks_suppressed: minor_suppressed,
                sub_grid_suppressed: minor_px < policy.min_grid_line_px,
            };
            (metrics, ticks, labels, grid_lines, markers)
        }
        SecondaryTimecodeMode::Samples { sample_rate_hz } => {
            let step = select_samples_step(sample_rate_hz, vp.pixels_per_second, policy);
            let sr = f64::from(sample_rate_hz);
            let major_px = (step.major_units as f64 / sr) * vp.pixels_per_second;
            let minor_px = (step.minor_units as f64 / sr) * vp.pixels_per_second;
            let minor_suppressed =
                minor_px < policy.min_minor_tick_px || step.minor_units == step.major_units;
            let iter_step = if minor_suppressed {
                step.major_units
            } else {
                step.minor_units
            };
            let start_sample = (start_sec * sr).floor() as u64;
            let end_sample = (end_sec * sr).ceil() as u64;
            let mut cur_sample = (start_sample / iter_step) * iter_step;
            let mut count = 0usize;
            while cur_sample <= end_sample && count < 16_384 {
                count += 1;
                let t_sec = (cur_sample as f64) / sr;
                let x = vp.seconds_to_x(t_sec);
                if x >= -1.0 && x <= vp.viewport_width_px + 1.0 {
                    let snapped_x = vp.snap_stroke_x(x);
                    let is_major = cur_sample % step.major_units == 0;
                    if is_major {
                        let is_sec_anchor = cur_sample % u64::from(sample_rate_hz) == 0;
                        ticks.push(RulerTickMark {
                            track: RulerTrackKind::SecondaryTimecode,
                            tier: TickTier::Major,
                            x_px: x,
                            snapped_x_px: snapped_x,
                            time_sec: t_sec,
                            height_ratio: 0.55,
                            color: theme.secondary_major_tick,
                        });
                        labels.push(LabelCandidate {
                            track: RulerTrackKind::SecondaryTimecode,
                            priority: if is_sec_anchor {
                                LabelPriority::BoundaryAnchor
                            } else {
                                LabelPriority::MajorTick
                            },
                            x_px: x,
                            time_sec: t_sec,
                            full_text: format_samples_full(cur_sample),
                            compact_text: format_samples_compact(cur_sample),
                            color: theme.secondary_label,
                        });
                        grid_lines.push(TimelineGridLine {
                            source: RulerTrackKind::SecondaryTimecode,
                            tier: GridLineTier::SecondaryMajor,
                            x_px: x,
                            snapped_x_px: snapped_x,
                            time_sec: t_sec,
                            stroke_width_px: 0.75,
                            opacity: 0.24,
                            dash_pattern: dash_for_overlay,
                            z_order: 2,
                            color: theme.secondary_grid_major,
                        });
                    } else {
                        ticks.push(RulerTickMark {
                            track: RulerTrackKind::SecondaryTimecode,
                            tier: TickTier::Minor,
                            x_px: x,
                            snapped_x_px: snapped_x,
                            time_sec: t_sec,
                            height_ratio: 0.28,
                            color: theme.secondary_minor_tick,
                        });
                        if minor_px >= policy.min_grid_line_px {
                            grid_lines.push(TimelineGridLine {
                                source: RulerTrackKind::SecondaryTimecode,
                                tier: GridLineTier::SecondaryMinor,
                                x_px: x,
                                snapped_x_px: snapped_x,
                                time_sec: t_sec,
                                stroke_width_px: 0.5,
                                opacity: 0.12,
                                dash_pattern: dash_for_overlay,
                                z_order: 1,
                                color: theme.secondary_grid_minor,
                            });
                        }
                    }
                }
                cur_sample = cur_sample.saturating_add(iter_step);
            }
            let metrics = DensityDecimationMetrics {
                major_step_label: format!("{} 采样", step.major_units),
                minor_step_label: format!("{} 采样", step.minor_units),
                effective_major_px: major_px,
                effective_minor_px: minor_px,
                decimation_factor: step.decimation_factor,
                minor_ticks_suppressed: minor_suppressed,
                sub_grid_suppressed: minor_px < policy.min_grid_line_px,
            };
            (metrics, ticks, labels, grid_lines, markers)
        }
    }
}

fn resolve_label_collisions(
    mut candidates: Vec<LabelCandidate>,
    viewport_width_px: f64,
    policy: &RulerDensityPolicy,
) -> (Vec<PlacedRulerLabel>, LabelCollisionStats) {
    let mut stats = LabelCollisionStats {
        total_candidates: candidates.len(),
        ..LabelCollisionStats::default()
    };

    candidates.sort_by(|a, b| {
        b.priority
            .cmp(&a.priority)
            .then_with(|| a.x_px.total_cmp(&b.x_px))
    });

    let mut placed: Vec<PlacedRulerLabel> = Vec::new();
    let gap = policy.min_label_gap_px;

    for cand in candidates {
        let full_w = policy.estimate_label_width_px(&cand.full_text);
        let full_left = cand.x_px;
        let full_right = full_left + full_w;
        let full_in_bounds = full_left >= 0.0 && full_right <= viewport_width_px;

        if full_in_bounds && !collides_with_any(full_left, full_right, gap, &placed) {
            stats.placed_full += 1;
            placed.push(PlacedRulerLabel {
                track: cand.track,
                priority: cand.priority,
                x_px: full_left,
                width_px: full_w,
                time_sec: cand.time_sec,
                text: cand.full_text,
                used_compact_form: false,
                color: cand.color,
            });
            continue;
        }

        if policy.enable_compact_fallback && cand.compact_text != cand.full_text {
            let compact_w = policy.estimate_label_width_px(&cand.compact_text);
            let compact_left = cand.x_px;
            let compact_right = compact_left + compact_w;
            let compact_in_bounds = compact_left >= 0.0 && compact_right <= viewport_width_px;
            if compact_in_bounds && !collides_with_any(compact_left, compact_right, gap, &placed) {
                stats.placed_compact += 1;
                placed.push(PlacedRulerLabel {
                    track: cand.track,
                    priority: cand.priority,
                    x_px: compact_left,
                    width_px: compact_w,
                    time_sec: cand.time_sec,
                    text: cand.compact_text,
                    used_compact_form: true,
                    color: cand.color,
                });
                continue;
            }
            if !full_in_bounds && !compact_in_bounds {
                stats.culled_out_of_bounds += 1;
            } else {
                stats.culled_by_collision += 1;
            }
        } else if !full_in_bounds {
            stats.culled_out_of_bounds += 1;
        } else {
            stats.culled_by_collision += 1;
        }
    }

    placed.sort_by(|a, b| a.x_px.total_cmp(&b.x_px));
    (placed, stats)
}

fn collides_with_any(left: f64, right: f64, min_gap_px: f64, placed: &[PlacedRulerLabel]) -> bool {
    for item in placed {
        let item_left = item.x_px;
        let item_right = item.x_px + item.width_px;
        if left < item_right + min_gap_px && right + min_gap_px > item_left {
            return true;
        }
    }
    false
}

fn verify_labels_non_overlapping(labels: &[PlacedRulerLabel], min_gap_px: f64) -> bool {
    for window in labels.windows(2) {
        let prev = &window[0];
        let next = &window[1];
        if prev.x_px + prev.width_px + min_gap_px > next.x_px + 1e-6 {
            return false;
        }
    }
    true
}

fn trim_grid_lines_by_priority(
    mut lines: Vec<TimelineGridLine>,
    budget: usize,
) -> Vec<TimelineGridLine> {
    lines.sort_by(|a, b| {
        b.z_order
            .cmp(&a.z_order)
            .then_with(|| a.x_px.total_cmp(&b.x_px))
    });
    lines.truncate(budget);
    lines.sort_by(|a, b| {
        a.z_order
            .cmp(&b.z_order)
            .then_with(|| a.x_px.total_cmp(&b.x_px))
    });
    lines
}

fn build_snap_targets(
    grid_lines: &[TimelineGridLine],
    request: &DualRulerRenderRequest,
) -> BTreeMap<i64, SnapTarget> {
    let mut map: BTreeMap<i64, SnapTarget> = BTreeMap::new();
    for line in grid_lines {
        let micros = (line.time_sec * 1_000_000.0).round() as i64;
        let replace = match map.get(&micros) {
            Some(existing) => tier_rank(line.tier) > tier_rank(existing.tier),
            None => true,
        };
        if replace {
            let label = match line.source {
                RulerTrackKind::PrimaryMusical => {
                    let tick = request.timebase.seconds_to_tick(line.time_sec);
                    request
                        .timebase
                        .tick_to_musical_position(tick)
                        .format_full()
                }
                RulerTrackKind::SecondaryTimecode => match request.secondary_mode {
                    SecondaryTimecodeMode::Seconds => {
                        format_seconds_full((line.time_sec * 1000.0).round() as u64)
                    }
                    SecondaryTimecodeMode::Smpte {
                        frame_rate,
                        start_offset_frames,
                    } => {
                        let f = frame_rate
                            .seconds_to_frame_index(line.time_sec)
                            .saturating_add(start_offset_frames);
                        frame_rate.frame_index_to_timecode(f).format_full()
                    }
                    SecondaryTimecodeMode::Samples { sample_rate_hz } => {
                        let smp = (line.time_sec * f64::from(sample_rate_hz)).round() as u64;
                        format_samples_full(smp)
                    }
                },
            };
            map.insert(
                micros,
                SnapTarget {
                    time_sec: line.time_sec,
                    x_px: line.x_px,
                    source: line.source,
                    tier: line.tier,
                    label,
                },
            );
        }
    }
    map
}

fn tier_rank(tier: GridLineTier) -> u8 {
    match tier {
        GridLineTier::PrimaryBar => 5,
        GridLineTier::PrimaryBeat => 4,
        GridLineTier::SecondaryMajor => 3,
        GridLineTier::PrimarySubdivision => 2,
        GridLineTier::SecondaryMinor => 1,
    }
}

#[cfg(test)]
mod tests;
