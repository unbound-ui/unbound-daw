use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RulerDualSpecError {
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidTempoBpm {
        bpm_milli: u32,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidViewport {
        start_sec: String,
        duration_sec: String,
        width_px: String,
    },
    InvalidLayoutHeight {
        primary_px: u32,
        secondary_px: u32,
    },
    InvalidZoomRange {
        min_px_per_sec: String,
        max_px_per_sec: String,
    },
    InvalidBarsBeats {
        bar: u64,
        beat: u16,
        tick: u32,
    },
    InvalidSmpteComponent {
        field: &'static str,
        value: u32,
        max_exclusive: u32,
    },
    DropFrameSkippedTimecode {
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    NegativeTimeOffset {
        seconds_text: String,
    },
    DuplicateTempoTick {
        tick: u64,
    },
    DuplicateTimeSigBar {
        bar_index: u64,
    },
    MissingInitialTempo,
    MissingInitialTimeSignature,
    InvalidTolerance {
        tolerance_px: String,
    },
    InvalidFrameOffset {
        offset_frames: i64,
    },
}

impl fmt::Display for RulerDualSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "无效拍号：{numerator}/{denominator}，分子须大于 0 且分母须为 1..=64 的 2 的幂"
                )
            }
            Self::InvalidTempoBpm { bpm_milli } => {
                write!(
                    f,
                    "无效速度：{bpm_milli} 毫拍每分，须处于 10000..=999000 区间"
                )
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "无效时间分辨率 PPQ：{ppq}，须处于 24..=15360 区间")
            }
            Self::InvalidViewport {
                start_sec,
                duration_sec,
                width_px,
            } => {
                write!(
                    f,
                    "无效标尺视口：起点={start_sec}s，时长={duration_sec}s，宽度={width_px}px"
                )
            }
            Self::InvalidLayoutHeight {
                primary_px,
                secondary_px,
            } => {
                write!(
                    f,
                    "无效标尺轨道高度：主带={primary_px}px，副带={secondary_px}px，至少需 12px"
                )
            }
            Self::InvalidZoomRange {
                min_px_per_sec,
                max_px_per_sec,
            } => {
                write!(
                    f,
                    "无效缩放范围：最小={min_px_per_sec}，最大={max_px_per_sec}"
                )
            }
            Self::InvalidBarsBeats { bar, beat, tick } => {
                write!(f, "无效小节节拍位置：小节={bar}，拍={beat}，刻={tick}")
            }
            Self::InvalidSmpteComponent {
                field,
                value,
                max_exclusive,
            } => {
                write!(
                    f,
                    "SMPTE 分量 {field} 越界：当前值={value}，上限（不含）={max_exclusive}"
                )
            }
            Self::DropFrameSkippedTimecode {
                minutes,
                seconds,
                frames,
            } => {
                write!(
                    f,
                    "掉帧时间码不存在该跳帧时刻：分={minutes}，秒={seconds}，帧={frames}"
                )
            }
            Self::NegativeTimeOffset { seconds_text } => {
                write!(f, "时间值不可为负：{seconds_text}s")
            }
            Self::DuplicateTempoTick { tick } => {
                write!(f, "速度映射存在重复刻度位置：{tick}")
            }
            Self::DuplicateTimeSigBar { bar_index } => {
                write!(f, "拍号映射存在重复小节索引：{bar_index}")
            }
            Self::MissingInitialTempo => {
                write!(f, "速度映射缺少起点（tick=0）的初始速度定义")
            }
            Self::MissingInitialTimeSignature => {
                write!(f, "拍号映射缺少起点（bar=0）的初始拍号定义")
            }
            Self::InvalidTolerance { tolerance_px } => {
                write!(f, "无效吸附容差：{tolerance_px}px，须为有限非负数")
            }
            Self::InvalidFrameOffset { offset_frames } => {
                write!(f, "无效 SMPTE 偏移帧数：{offset_frames}，超出允许范围")
            }
        }
    }
}

impl std::error::Error for RulerDualSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RulerBandKind {
    BarsBeats,
    Smpte,
    Seconds,
    Samples,
    Frames,
}

impl RulerBandKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::BarsBeats => "小节与节拍",
            Self::Smpte => "SMPTE 时间码",
            Self::Seconds => "秒数",
            Self::Samples => "采样点",
            Self::Frames => "帧序号",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RulerLayoutMode {
    BarsOnly,
    SmpteOnly,
    DualBarsPrimary,
    DualSmptePrimary,
}

impl RulerLayoutMode {
    pub fn primary_band(self) -> RulerBandKind {
        match self {
            Self::BarsOnly | Self::DualBarsPrimary => RulerBandKind::BarsBeats,
            Self::SmpteOnly | Self::DualSmptePrimary => RulerBandKind::Smpte,
        }
    }

    pub fn secondary_band(self) -> Option<RulerBandKind> {
        match self {
            Self::BarsOnly | Self::SmpteOnly => None,
            Self::DualBarsPrimary => Some(RulerBandKind::Smpte),
            Self::DualSmptePrimary => Some(RulerBandKind::BarsBeats),
        }
    }

    pub fn is_dual(self) -> bool {
        self.secondary_band().is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmpteFrameRate {
    Fps23_976,
    Fps24,
    Fps25,
    Fps29_97Ndf,
    Fps29_97Df,
    Fps30,
    Fps48,
    Fps50,
    Fps59_94Df,
    Fps60,
}

impl SmpteFrameRate {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23_976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29_97Ndf | Self::Fps29_97Df | Self::Fps30 => 30,
            Self::Fps48 => 48,
            Self::Fps50 => 50,
            Self::Fps59_94Df | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps29_97Df | Self::Fps59_94Df)
    }

    pub fn drop_frames_per_minute(self) -> u32 {
        match self {
            Self::Fps29_97Df => 2,
            Self::Fps59_94Df => 4,
            _ => 0,
        }
    }

    pub fn rational_fps(self) -> (u64, u64) {
        match self {
            Self::Fps23_976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps29_97Ndf | Self::Fps29_97Df => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps48 => (48, 1),
            Self::Fps50 => (50, 1),
            Self::Fps59_94Df => (60_000, 1_001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn exact_fps_f64(self) -> f64 {
        let (num, den) = self.rational_fps();
        (num as f64) / (den as f64)
    }

    pub fn separator(self) -> char {
        if self.is_drop_frame() { ';' } else { ':' }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BarGridDivision {
    FourBars,
    TwoBars,
    OneBar,
    HalfNote,
    QuarterNote,
    EighthNote,
    SixteenthNote,
    TripletQuarter,
    TripletEighth,
}

impl BarGridDivision {
    pub fn ticks(self, time_sig: TimeSignature, ppq: u32) -> u64 {
        let bar_ticks = time_sig.ticks_per_bar(ppq);
        let ppq64 = u64::from(ppq);
        match self {
            Self::FourBars => bar_ticks.saturating_mul(4),
            Self::TwoBars => bar_ticks.saturating_mul(2),
            Self::OneBar => bar_ticks,
            Self::HalfNote => ppq64.saturating_mul(2),
            Self::QuarterNote => ppq64,
            Self::EighthNote => (ppq64 / 2).max(1),
            Self::SixteenthNote => (ppq64 / 4).max(1),
            Self::TripletQuarter => ((ppq64.saturating_mul(2)) / 3).max(1),
            Self::TripletEighth => (ppq64 / 3).max(1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TickEmphasis {
    Primary,
    Secondary,
    Sub,
}

impl TickEmphasis {
    pub fn snap_priority(self) -> u8 {
        match self {
            Self::Primary => 3,
            Self::Secondary => 2,
            Self::Sub => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SyncAnchorMode {
    TempoLocked,
    TimeLocked,
    DualSnapPreferredBars,
    DualSnapPreferredSmpte,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TickConflictPolicy {
    PreferPrimary,
    StaggerVertically,
    DropMinor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, RulerDualSpecError> {
        let valid_den = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32 | 64);
        if numerator == 0 || !valid_den {
            return Err(RulerDualSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn common_four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn ticks_per_beat(self, ppq: u32) -> u64 {
        let num = u64::from(ppq).saturating_mul(4);
        (num / u64::from(self.denominator.max(1))).max(1)
    }

    pub fn ticks_per_bar(self, ppq: u32) -> u64 {
        self.ticks_per_beat(ppq)
            .saturating_mul(u64::from(self.numerator.max(1)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TempoChangePoint {
    pub tick: u64,
    pub bpm_milli: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSigChangePoint {
    pub bar_index: u64,
    pub time_sig: TimeSignature,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarsBeatsPosition {
    pub bar: u64,
    pub beat: u16,
    pub tick: u32,
}

impl BarsBeatsPosition {
    pub fn format_label(self) -> String {
        format!("{}.{}.{:03}", self.bar, self.beat, self.tick)
    }

    pub fn format_bar_beat(self) -> String {
        if self.beat == 1 && self.tick == 0 {
            format!("{}", self.bar)
        } else {
            format!("{}.{}", self.bar, self.beat)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u32,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub subframes: u8,
    pub rate: SmpteFrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u32,
        minutes: u8,
        seconds: u8,
        frames: u8,
        subframes: u8,
        rate: SmpteFrameRate,
    ) -> Result<Self, RulerDualSpecError> {
        if minutes >= 60 {
            return Err(RulerDualSpecError::InvalidSmpteComponent {
                field: "minutes",
                value: u32::from(minutes),
                max_exclusive: 60,
            });
        }
        if seconds >= 60 {
            return Err(RulerDualSpecError::InvalidSmpteComponent {
                field: "seconds",
                value: u32::from(seconds),
                max_exclusive: 60,
            });
        }
        let nominal = rate.nominal_fps();
        if u32::from(frames) >= nominal {
            return Err(RulerDualSpecError::InvalidSmpteComponent {
                field: "frames",
                value: u32::from(frames),
                max_exclusive: nominal,
            });
        }
        if subframes >= 80 {
            return Err(RulerDualSpecError::InvalidSmpteComponent {
                field: "subframes",
                value: u32::from(subframes),
                max_exclusive: 80,
            });
        }
        let drop = rate.drop_frames_per_minute();
        if drop > 0 && seconds == 0 && (minutes % 10 != 0) && u32::from(frames) < drop {
            return Err(RulerDualSpecError::DropFrameSkippedTimecode {
                minutes,
                seconds,
                frames,
            });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            subframes,
            rate,
        })
    }

    pub fn from_total_frames(total_frames: u64, rate: SmpteFrameRate) -> Self {
        let nominal = u64::from(rate.nominal_fps());
        let drop = u64::from(rate.drop_frames_per_minute());
        if drop == 0 {
            let frames = (total_frames % nominal) as u8;
            let total_secs = total_frames / nominal;
            let seconds = (total_secs % 60) as u8;
            let total_mins = total_secs / 60;
            let minutes = (total_mins % 60) as u8;
            let hours = (total_mins / 60) as u32;
            return Self {
                hours,
                minutes,
                seconds,
                frames,
                subframes: 0,
                rate,
            };
        }
        let frames_per_min_df = nominal.saturating_mul(60).saturating_sub(drop);
        let frames_per_10min = nominal
            .saturating_mul(600)
            .saturating_sub(drop.saturating_mul(9));
        let d = total_frames / frames_per_10min;
        let m = total_frames % frames_per_10min;
        let extra = if m < drop {
            0
        } else {
            ((m.saturating_sub(drop)) / frames_per_min_df).saturating_mul(drop)
        };
        let adjusted = total_frames
            .saturating_add(drop.saturating_mul(9).saturating_mul(d))
            .saturating_add(extra);
        let frames = (adjusted % nominal) as u8;
        let total_secs = adjusted / nominal;
        let seconds = (total_secs % 60) as u8;
        let total_mins = total_secs / 60;
        let minutes = (total_mins % 60) as u8;
        let hours = (total_mins / 60) as u32;
        Self {
            hours,
            minutes,
            seconds,
            frames,
            subframes: 0,
            rate,
        }
    }

    pub fn to_total_frames(self) -> Result<u64, RulerDualSpecError> {
        let _ = Self::new(
            self.hours,
            self.minutes,
            self.seconds,
            self.frames,
            self.subframes,
            self.rate,
        )?;
        let nominal = u64::from(self.rate.nominal_fps());
        let drop = u64::from(self.rate.drop_frames_per_minute());
        let total_mins = u64::from(self.hours)
            .saturating_mul(60)
            .saturating_add(u64::from(self.minutes));
        let raw = total_mins
            .saturating_mul(60)
            .saturating_add(u64::from(self.seconds))
            .saturating_mul(nominal)
            .saturating_add(u64::from(self.frames));
        if drop == 0 {
            return Ok(raw);
        }
        let non_tenth_mins = total_mins.saturating_sub(total_mins / 10);
        Ok(raw.saturating_sub(drop.saturating_mul(non_tenth_mins)))
    }

    pub fn format_label(self) -> String {
        let sep = self.rate.separator();
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }

    pub fn format_with_subframes(self) -> String {
        let sep = self.rate.separator();
        format!(
            "{:02}:{:02}:{:02}{}{:02}.{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames, self.subframes
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DualRulerLayoutSpec {
    pub layout_mode: RulerLayoutMode,
    pub primary_band_height_px: u32,
    pub secondary_band_height_px: u32,
    pub min_label_spacing_px: f64,
    pub major_tick_height_px: u32,
    pub minor_tick_height_px: u32,
    pub sub_tick_height_px: u32,
    pub conflict_policy: TickConflictPolicy,
    pub sync_anchor_mode: SyncAnchorMode,
    pub smpte_rate: SmpteFrameRate,
    pub smpte_offset_frames: i64,
    pub ppq: u32,
    pub min_zoom_px_per_sec: f64,
    pub max_zoom_px_per_sec: f64,
    pub default_zoom_px_per_sec: f64,
}

impl Default for DualRulerLayoutSpec {
    fn default() -> Self {
        Self {
            layout_mode: RulerLayoutMode::DualBarsPrimary,
            primary_band_height_px: 24,
            secondary_band_height_px: 18,
            min_label_spacing_px: 56.0,
            major_tick_height_px: 14,
            minor_tick_height_px: 9,
            sub_tick_height_px: 5,
            conflict_policy: TickConflictPolicy::PreferPrimary,
            sync_anchor_mode: SyncAnchorMode::DualSnapPreferredBars,
            smpte_rate: SmpteFrameRate::Fps29_97Df,
            smpte_offset_frames: 0,
            ppq: 960,
            min_zoom_px_per_sec: 4.0,
            max_zoom_px_per_sec: 4000.0,
            default_zoom_px_per_sec: 120.0,
        }
    }
}

impl DualRulerLayoutSpec {
    pub fn validate(&self) -> Result<(), RulerDualSpecError> {
        if self.ppq < 24 || self.ppq > 15_360 {
            return Err(RulerDualSpecError::InvalidPpq { ppq: self.ppq });
        }
        if self.primary_band_height_px < 12 {
            return Err(RulerDualSpecError::InvalidLayoutHeight {
                primary_px: self.primary_band_height_px,
                secondary_px: self.secondary_band_height_px,
            });
        }
        if self.layout_mode.is_dual() && self.secondary_band_height_px < 12 {
            return Err(RulerDualSpecError::InvalidLayoutHeight {
                primary_px: self.primary_band_height_px,
                secondary_px: self.secondary_band_height_px,
            });
        }
        if !self.min_zoom_px_per_sec.is_finite()
            || !self.max_zoom_px_per_sec.is_finite()
            || self.min_zoom_px_per_sec <= 0.0
            || self.max_zoom_px_per_sec < self.min_zoom_px_per_sec
        {
            return Err(RulerDualSpecError::InvalidZoomRange {
                min_px_per_sec: format!("{}", self.min_zoom_px_per_sec),
                max_px_per_sec: format!("{}", self.max_zoom_px_per_sec),
            });
        }
        if self.smpte_offset_frames.unsigned_abs() > 100_000_000 {
            return Err(RulerDualSpecError::InvalidFrameOffset {
                offset_frames: self.smpte_offset_frames,
            });
        }
        Ok(())
    }

    pub fn total_height_px(&self) -> u32 {
        if self.layout_mode.is_dual() {
            self.primary_band_height_px
                .saturating_add(self.secondary_band_height_px)
        } else {
            self.primary_band_height_px
        }
    }

    pub fn clamp_zoom(&self, px_per_sec: f64) -> f64 {
        if !px_per_sec.is_finite() {
            return self.default_zoom_px_per_sec;
        }
        px_per_sec.clamp(self.min_zoom_px_per_sec, self.max_zoom_px_per_sec)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RulerViewport {
    pub start_sec: f64,
    pub duration_sec: f64,
    pub width_px: f64,
}

impl RulerViewport {
    pub fn validate(&self) -> Result<(), RulerDualSpecError> {
        let ok = self.start_sec.is_finite()
            && self.start_sec >= 0.0
            && self.duration_sec.is_finite()
            && self.duration_sec > 0.0
            && self.width_px.is_finite()
            && self.width_px > 0.0;
        if !ok {
            return Err(RulerDualSpecError::InvalidViewport {
                start_sec: format!("{}", self.start_sec),
                duration_sec: format!("{}", self.duration_sec),
                width_px: format!("{}", self.width_px),
            });
        }
        Ok(())
    }

    pub fn end_sec(&self) -> f64 {
        self.start_sec + self.duration_sec
    }

    pub fn px_per_sec(&self) -> f64 {
        self.width_px / self.duration_sec
    }

    pub fn sec_to_x(&self, time_sec: f64) -> f64 {
        (time_sec - self.start_sec) * self.px_per_sec()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RulerTickMark {
    pub x_px: f64,
    pub time_sec: f64,
    pub band: RulerBandKind,
    pub emphasis: TickEmphasis,
    pub label: Option<String>,
    pub y_offset_px: u32,
    pub snap_priority: u8,
    pub conflict_resolved: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BandTickSummary {
    pub primary_count: usize,
    pub secondary_count: usize,
    pub sub_count: usize,
    pub label_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RulerRenderPlan {
    pub layout_mode: RulerLayoutMode,
    pub total_height_px: u32,
    pub primary_band_y: u32,
    pub primary_band_height: u32,
    pub secondary_band_y: u32,
    pub secondary_band_height: u32,
    pub ticks: Vec<RulerTickMark>,
    pub band_summaries: BTreeMap<RulerBandKind, BandTickSummary>,
    pub hidden_minor_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DualAnchorSnapshot {
    pub seconds: f64,
    pub tick: u64,
    pub bars_beats: BarsBeatsPosition,
    pub smpte: SmpteTimecode,
    pub tempo_bpm_milli: u32,
    pub time_sig: TimeSignature,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapResult {
    pub time_sec: f64,
    pub band: RulerBandKind,
    pub emphasis: TickEmphasis,
    pub distance_px: f64,
    pub label: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DualTimeMap {
    ppq: u32,
    tempos: BTreeMap<u64, u32>,
    time_sigs: BTreeMap<u64, TimeSignature>,
}

impl DualTimeMap {
    pub fn new(
        ppq: u32,
        tempo_points: &[TempoChangePoint],
        time_sig_points: &[TimeSigChangePoint],
    ) -> Result<Self, RulerDualSpecError> {
        if ppq < 24 || ppq > 15_360 {
            return Err(RulerDualSpecError::InvalidPpq { ppq });
        }
        let mut tempos = BTreeMap::new();
        for pt in tempo_points {
            if pt.bpm_milli < 10_000 || pt.bpm_milli > 999_000 {
                return Err(RulerDualSpecError::InvalidTempoBpm {
                    bpm_milli: pt.bpm_milli,
                });
            }
            if tempos.insert(pt.tick, pt.bpm_milli).is_some() {
                return Err(RulerDualSpecError::DuplicateTempoTick { tick: pt.tick });
            }
        }
        if !tempos.contains_key(&0) {
            return Err(RulerDualSpecError::MissingInitialTempo);
        }

        let mut time_sigs = BTreeMap::new();
        for pt in time_sig_points {
            let valid = TimeSignature::new(pt.time_sig.numerator, pt.time_sig.denominator)?;
            if time_sigs.insert(pt.bar_index, valid).is_some() {
                return Err(RulerDualSpecError::DuplicateTimeSigBar {
                    bar_index: pt.bar_index,
                });
            }
        }
        if !time_sigs.contains_key(&0) {
            return Err(RulerDualSpecError::MissingInitialTimeSignature);
        }

        Ok(Self {
            ppq,
            tempos,
            time_sigs,
        })
    }

    pub fn constant(
        ppq: u32,
        bpm_milli: u32,
        time_sig: TimeSignature,
    ) -> Result<Self, RulerDualSpecError> {
        Self::new(
            ppq,
            &[TempoChangePoint { tick: 0, bpm_milli }],
            &[TimeSigChangePoint {
                bar_index: 0,
                time_sig,
            }],
        )
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn tempo_at_tick(&self, tick: u64) -> u32 {
        self.tempos
            .range(..=tick)
            .next_back()
            .map(|(_, bpm)| *bpm)
            .unwrap_or(120_000)
    }

    pub fn time_sig_at_bar(&self, bar_index: u64) -> TimeSignature {
        self.time_sigs
            .range(..=bar_index)
            .next_back()
            .map(|(_, sig)| *sig)
            .unwrap_or_else(TimeSignature::common_four_four)
    }

    pub fn tick_to_seconds(&self, target_tick: u64) -> f64 {
        let mut acc_sec = 0.0_f64;
        let mut prev_tick = 0_u64;
        let mut prev_bpm = *self.tempos.get(&0).unwrap_or(&120_000);
        let ppq_f = f64::from(self.ppq);

        for (&t, &bpm) in &self.tempos {
            if t == 0 {
                prev_bpm = bpm;
                continue;
            }
            if t >= target_tick {
                break;
            }
            let delta = t.saturating_sub(prev_tick) as f64;
            acc_sec += (delta / ppq_f) * (60_000.0 / f64::from(prev_bpm));
            prev_tick = t;
            prev_bpm = bpm;
        }
        let rem = target_tick.saturating_sub(prev_tick) as f64;
        acc_sec + (rem / ppq_f) * (60_000.0 / f64::from(prev_bpm))
    }

    pub fn seconds_to_tick(&self, target_sec: f64) -> u64 {
        if !target_sec.is_finite() || target_sec <= 0.0 {
            return 0;
        }
        let mut acc_sec = 0.0_f64;
        let mut prev_tick = 0_u64;
        let mut prev_bpm = *self.tempos.get(&0).unwrap_or(&120_000);
        let ppq_f = f64::from(self.ppq);

        for (&t, &bpm) in &self.tempos {
            if t == 0 {
                prev_bpm = bpm;
                continue;
            }
            let seg_sec =
                (t.saturating_sub(prev_tick) as f64 / ppq_f) * (60_000.0 / f64::from(prev_bpm));
            if acc_sec + seg_sec >= target_sec {
                let rem_sec = target_sec - acc_sec;
                let rem_ticks = rem_sec * (f64::from(prev_bpm) / 60_000.0) * ppq_f;
                return prev_tick.saturating_add(rem_ticks.round().max(0.0) as u64);
            }
            acc_sec += seg_sec;
            prev_tick = t;
            prev_bpm = bpm;
        }
        let rem_sec = target_sec - acc_sec;
        let rem_ticks = rem_sec * (f64::from(prev_bpm) / 60_000.0) * ppq_f;
        prev_tick.saturating_add(rem_ticks.round().max(0.0) as u64)
    }

    pub fn bar_start_tick(&self, target_bar_index: u64) -> u64 {
        let mut acc_tick = 0_u64;
        let mut prev_bar = 0_u64;
        let mut prev_sig = *self.time_sigs.get(&0).unwrap_or(&TimeSignature {
            numerator: 4,
            denominator: 4,
        });

        for (&bar_idx, &sig) in &self.time_sigs {
            if bar_idx == 0 {
                prev_sig = sig;
                continue;
            }
            if bar_idx >= target_bar_index {
                break;
            }
            let bars = bar_idx.saturating_sub(prev_bar);
            acc_tick =
                acc_tick.saturating_add(bars.saturating_mul(prev_sig.ticks_per_bar(self.ppq)));
            prev_bar = bar_idx;
            prev_sig = sig;
        }
        let rem_bars = target_bar_index.saturating_sub(prev_bar);
        acc_tick.saturating_add(rem_bars.saturating_mul(prev_sig.ticks_per_bar(self.ppq)))
    }

    pub fn tick_to_bars_beats(&self, target_tick: u64) -> BarsBeatsPosition {
        let mut acc_tick = 0_u64;
        let mut prev_bar = 0_u64;
        let mut prev_sig = *self.time_sigs.get(&0).unwrap_or(&TimeSignature {
            numerator: 4,
            denominator: 4,
        });

        for (&bar_idx, &sig) in &self.time_sigs {
            if bar_idx == 0 {
                prev_sig = sig;
                continue;
            }
            let bar_ticks = prev_sig.ticks_per_bar(self.ppq);
            let seg_bars = bar_idx.saturating_sub(prev_bar);
            let seg_ticks = seg_bars.saturating_mul(bar_ticks);
            if acc_tick.saturating_add(seg_ticks) > target_tick {
                let offset = target_tick.saturating_sub(acc_tick);
                let whole_bars = offset / bar_ticks;
                let in_bar = offset % bar_ticks;
                let beat_ticks = prev_sig.ticks_per_beat(self.ppq);
                let beat_idx = (in_bar / beat_ticks) as u16;
                let tick_rem = (in_bar % beat_ticks) as u32;
                return BarsBeatsPosition {
                    bar: prev_bar.saturating_add(whole_bars).saturating_add(1),
                    beat: beat_idx.saturating_add(1),
                    tick: tick_rem,
                };
            }
            acc_tick = acc_tick.saturating_add(seg_ticks);
            prev_bar = bar_idx;
            prev_sig = sig;
        }

        let bar_ticks = prev_sig.ticks_per_bar(self.ppq);
        let offset = target_tick.saturating_sub(acc_tick);
        let whole_bars = offset / bar_ticks;
        let in_bar = offset % bar_ticks;
        let beat_ticks = prev_sig.ticks_per_beat(self.ppq);
        let beat_idx = (in_bar / beat_ticks) as u16;
        let tick_rem = (in_bar % beat_ticks) as u32;
        BarsBeatsPosition {
            bar: prev_bar.saturating_add(whole_bars).saturating_add(1),
            beat: beat_idx.saturating_add(1),
            tick: tick_rem,
        }
    }

    pub fn bars_beats_to_tick(&self, pos: BarsBeatsPosition) -> Result<u64, RulerDualSpecError> {
        if pos.bar == 0 || pos.beat == 0 {
            return Err(RulerDualSpecError::InvalidBarsBeats {
                bar: pos.bar,
                beat: pos.beat,
                tick: pos.tick,
            });
        }
        let bar_index = pos.bar.saturating_sub(1);
        let sig = self.time_sig_at_bar(bar_index);
        if pos.beat > sig.numerator {
            return Err(RulerDualSpecError::InvalidBarsBeats {
                bar: pos.bar,
                beat: pos.beat,
                tick: pos.tick,
            });
        }
        let beat_ticks = sig.ticks_per_beat(self.ppq);
        if u64::from(pos.tick) >= beat_ticks {
            return Err(RulerDualSpecError::InvalidBarsBeats {
                bar: pos.bar,
                beat: pos.beat,
                tick: pos.tick,
            });
        }
        let bar_start = self.bar_start_tick(bar_index);
        let beat_offset = u64::from(pos.beat.saturating_sub(1)).saturating_mul(beat_ticks);
        Ok(bar_start
            .saturating_add(beat_offset)
            .saturating_add(u64::from(pos.tick)))
    }

    pub fn seconds_to_smpte(
        &self,
        seconds: f64,
        rate: SmpteFrameRate,
        offset_frames: i64,
    ) -> Result<SmpteTimecode, RulerDualSpecError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(RulerDualSpecError::NegativeTimeOffset {
                seconds_text: format!("{seconds}"),
            });
        }
        let fps = rate.exact_fps_f64();
        let raw_frames = (seconds * fps).round() as i64;
        let shifted = raw_frames.saturating_add(offset_frames).max(0) as u64;
        Ok(SmpteTimecode::from_total_frames(shifted, rate))
    }

    pub fn smpte_to_seconds(
        &self,
        tc: SmpteTimecode,
        offset_frames: i64,
    ) -> Result<f64, RulerDualSpecError> {
        let total = tc.to_total_frames()? as i64;
        let rel = total.saturating_sub(offset_frames).max(0) as f64;
        Ok(rel / tc.rate.exact_fps_f64())
    }

    pub fn dual_anchor_at_seconds(
        &self,
        seconds: f64,
        rate: SmpteFrameRate,
        offset_frames: i64,
    ) -> Result<DualAnchorSnapshot, RulerDualSpecError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(RulerDualSpecError::NegativeTimeOffset {
                seconds_text: format!("{seconds}"),
            });
        }
        let tick = self.seconds_to_tick(seconds);
        let bars_beats = self.tick_to_bars_beats(tick);
        let bar_index = bars_beats.bar.saturating_sub(1);
        let smpte = self.seconds_to_smpte(seconds, rate, offset_frames)?;
        Ok(DualAnchorSnapshot {
            seconds,
            tick,
            bars_beats,
            smpte,
            tempo_bpm_milli: self.tempo_at_tick(tick),
            time_sig: self.time_sig_at_bar(bar_index),
        })
    }
}

pub fn choose_bar_division(
    px_per_sec: f64,
    bpm_milli: u32,
    time_sig: TimeSignature,
    min_spacing_px: f64,
) -> BarGridDivision {
    let sec_per_beat = (60_000.0 / f64::from(bpm_milli.max(10_000)))
        * (4.0 / f64::from(time_sig.denominator.max(1)));
    let px_per_beat = sec_per_beat * px_per_sec.max(0.001);
    let px_per_bar = px_per_beat * f64::from(time_sig.numerator.max(1));
    if px_per_bar * 4.0 < min_spacing_px {
        BarGridDivision::FourBars
    } else if px_per_bar * 2.0 < min_spacing_px {
        BarGridDivision::TwoBars
    } else if px_per_bar < min_spacing_px {
        BarGridDivision::OneBar
    } else if px_per_beat < min_spacing_px * 0.55 {
        BarGridDivision::HalfNote
    } else if px_per_beat < min_spacing_px * 1.4 {
        BarGridDivision::QuarterNote
    } else if px_per_beat * 0.5 >= min_spacing_px * 0.65 {
        BarGridDivision::SixteenthNote
    } else {
        BarGridDivision::EighthNote
    }
}

pub fn choose_smpte_step_frames(px_per_sec: f64, rate: SmpteFrameRate, min_spacing_px: f64) -> u64 {
    let nominal = u64::from(rate.nominal_fps());
    let candidates = [
        1_u64,
        2,
        5,
        10,
        nominal,
        nominal.saturating_mul(2),
        nominal.saturating_mul(5),
        nominal.saturating_mul(10),
        nominal.saturating_mul(30),
        nominal.saturating_mul(60),
        nominal.saturating_mul(300),
    ];
    let fps = rate.exact_fps_f64();
    for step in candidates {
        let px = ((step as f64) / fps) * px_per_sec.max(0.001);
        if px >= min_spacing_px {
            return step;
        }
    }
    nominal.saturating_mul(600)
}

fn build_bars_ticks(
    spec: &DualRulerLayoutSpec,
    time_map: &DualTimeMap,
    viewport: &RulerViewport,
    band_y: u32,
) -> Vec<RulerTickMark> {
    let mut out = Vec::new();
    let start_tick = time_map.seconds_to_tick(viewport.start_sec);
    let end_tick = time_map
        .seconds_to_tick(viewport.end_sec())
        .saturating_add(1);
    let start_pos = time_map.tick_to_bars_beats(start_tick);
    let mut cur_bar_idx = start_pos.bar.saturating_sub(1);
    let px_per_sec = spec.clamp_zoom(viewport.px_per_sec());
    let max_ticks = 2048_usize;

    while out.len() < max_ticks {
        let bar_start = time_map.bar_start_tick(cur_bar_idx);
        if bar_start > end_tick {
            break;
        }
        let sig = time_map.time_sig_at_bar(cur_bar_idx);
        let bpm = time_map.tempo_at_tick(bar_start);
        let div = choose_bar_division(px_per_sec, bpm, sig, spec.min_label_spacing_px);
        let beat_ticks = sig.ticks_per_beat(time_map.ppq());
        let bar_ticks = sig.ticks_per_bar(time_map.ppq());

        let bar_sec = time_map.tick_to_seconds(bar_start);
        if bar_sec >= viewport.start_sec - 0.000_001 && bar_sec <= viewport.end_sec() + 0.000_001 {
            let show_label = match div {
                BarGridDivision::FourBars => cur_bar_idx % 4 == 0,
                BarGridDivision::TwoBars => cur_bar_idx % 2 == 0,
                _ => true,
            };
            out.push(RulerTickMark {
                x_px: viewport.sec_to_x(bar_sec),
                time_sec: bar_sec,
                band: RulerBandKind::BarsBeats,
                emphasis: TickEmphasis::Primary,
                label: if show_label {
                    Some(format!("{}", cur_bar_idx.saturating_add(1)))
                } else {
                    None
                },
                y_offset_px: band_y,
                snap_priority: TickEmphasis::Primary.snap_priority(),
                conflict_resolved: false,
            });
        }

        let include_beats = matches!(
            div,
            BarGridDivision::HalfNote
                | BarGridDivision::QuarterNote
                | BarGridDivision::EighthNote
                | BarGridDivision::SixteenthNote
        );
        if include_beats {
            for beat in 1..sig.numerator {
                let tick = bar_start.saturating_add(u64::from(beat).saturating_mul(beat_ticks));
                if tick >= bar_start.saturating_add(bar_ticks) || tick > end_tick {
                    break;
                }
                let sec = time_map.tick_to_seconds(tick);
                if sec >= viewport.start_sec - 0.000_001 && sec <= viewport.end_sec() + 0.000_001 {
                    let show_beat_label = matches!(
                        div,
                        BarGridDivision::QuarterNote
                            | BarGridDivision::EighthNote
                            | BarGridDivision::SixteenthNote
                    );
                    out.push(RulerTickMark {
                        x_px: viewport.sec_to_x(sec),
                        time_sec: sec,
                        band: RulerBandKind::BarsBeats,
                        emphasis: TickEmphasis::Secondary,
                        label: if show_beat_label {
                            Some(format!(
                                "{}.{}",
                                cur_bar_idx.saturating_add(1),
                                beat.saturating_add(1)
                            ))
                        } else {
                            None
                        },
                        y_offset_px: band_y,
                        snap_priority: TickEmphasis::Secondary.snap_priority(),
                        conflict_resolved: false,
                    });
                }
            }
        }
        cur_bar_idx = cur_bar_idx.saturating_add(1);
    }
    out
}

fn build_smpte_ticks(
    spec: &DualRulerLayoutSpec,
    viewport: &RulerViewport,
    band_y: u32,
) -> Vec<RulerTickMark> {
    let mut out = Vec::new();
    let fps = spec.smpte_rate.exact_fps_f64();
    let px_per_sec = spec.clamp_zoom(viewport.px_per_sec());
    let step_frames =
        choose_smpte_step_frames(px_per_sec, spec.smpte_rate, spec.min_label_spacing_px);
    let start_abs = ((viewport.start_sec * fps).floor() as i64)
        .saturating_add(spec.smpte_offset_frames)
        .max(0) as u64;
    let end_abs = ((viewport.end_sec() * fps).ceil() as i64)
        .saturating_add(spec.smpte_offset_frames)
        .max(0) as u64;
    let first_aligned = (start_abs / step_frames).saturating_mul(step_frames);
    let nominal = u64::from(spec.smpte_rate.nominal_fps());
    let mut cur = first_aligned;
    let max_ticks = 2048_usize;

    while cur <= end_abs && out.len() < max_ticks {
        let rel_frames = (cur as i64).saturating_sub(spec.smpte_offset_frames);
        if rel_frames >= 0 {
            let sec = (rel_frames as f64) / fps;
            if sec >= viewport.start_sec - 0.000_001 && sec <= viewport.end_sec() + 0.000_001 {
                let tc = SmpteTimecode::from_total_frames(cur, spec.smpte_rate);
                let emphasis = if step_frames >= nominal || cur % nominal == 0 {
                    TickEmphasis::Primary
                } else if cur % (nominal / 2).max(1) == 0 {
                    TickEmphasis::Secondary
                } else {
                    TickEmphasis::Sub
                };
                out.push(RulerTickMark {
                    x_px: viewport.sec_to_x(sec),
                    time_sec: sec,
                    band: RulerBandKind::Smpte,
                    emphasis,
                    label: Some(tc.format_label()),
                    y_offset_px: band_y,
                    snap_priority: emphasis.snap_priority(),
                    conflict_resolved: false,
                });
            }
        }
        cur = cur.saturating_add(step_frames);
    }
    out
}

pub fn build_dual_ruler_plan(
    spec: &DualRulerLayoutSpec,
    time_map: &DualTimeMap,
    viewport: &RulerViewport,
) -> Result<RulerRenderPlan, RulerDualSpecError> {
    spec.validate()?;
    viewport.validate()?;

    let primary_band = spec.layout_mode.primary_band();
    let secondary_band = spec.layout_mode.secondary_band();
    let primary_band_y = 0_u32;
    let secondary_band_y = spec.primary_band_height_px;
    let secondary_band_height = if secondary_band.is_some() {
        spec.secondary_band_height_px
    } else {
        0
    };

    let mut ticks = match primary_band {
        RulerBandKind::BarsBeats => build_bars_ticks(spec, time_map, viewport, primary_band_y),
        RulerBandKind::Smpte => build_smpte_ticks(spec, viewport, primary_band_y),
        _ => Vec::new(),
    };

    if let Some(sec_band) = secondary_band {
        let mut sec_ticks = match sec_band {
            RulerBandKind::BarsBeats => {
                build_bars_ticks(spec, time_map, viewport, secondary_band_y)
            }
            RulerBandKind::Smpte => build_smpte_ticks(spec, viewport, secondary_band_y),
            _ => Vec::new(),
        };
        ticks.append(&mut sec_ticks);
    }

    let mut hidden_minor_count = 0_usize;
    let mut occupied_primary = BTreeSet::new();
    for tick in &ticks {
        if tick.band == primary_band && tick.label.is_some() {
            let bucket = (tick.x_px / spec.min_label_spacing_px.max(1.0)).round() as i64;
            occupied_primary.insert(bucket);
        }
    }

    match spec.conflict_policy {
        TickConflictPolicy::PreferPrimary => {
            for tick in &mut ticks {
                if Some(tick.band) == secondary_band && tick.label.is_some() {
                    let bucket = (tick.x_px / spec.min_label_spacing_px.max(1.0)).round() as i64;
                    if occupied_primary.contains(&bucket) && tick.emphasis != TickEmphasis::Primary
                    {
                        tick.label = None;
                        tick.conflict_resolved = true;
                        hidden_minor_count = hidden_minor_count.saturating_add(1);
                    }
                }
            }
        }
        TickConflictPolicy::StaggerVertically => {
            for tick in &mut ticks {
                if Some(tick.band) == secondary_band && tick.label.is_some() {
                    let bucket = (tick.x_px / spec.min_label_spacing_px.max(1.0)).round() as i64;
                    if occupied_primary.contains(&bucket) {
                        tick.y_offset_px = tick.y_offset_px.saturating_add(6);
                        tick.conflict_resolved = true;
                    }
                }
            }
        }
        TickConflictPolicy::DropMinor => {
            let before = ticks.len();
            ticks.retain(|tick| {
                if Some(tick.band) != secondary_band || tick.emphasis == TickEmphasis::Primary {
                    return true;
                }
                let bucket = (tick.x_px / spec.min_label_spacing_px.max(1.0)).round() as i64;
                !occupied_primary.contains(&bucket)
            });
            hidden_minor_count = before.saturating_sub(ticks.len());
        }
    }

    ticks.sort_by(|a, b| {
        a.band.cmp(&b.band).then_with(|| {
            a.time_sec
                .partial_cmp(&b.time_sec)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });

    let mut band_summaries: BTreeMap<RulerBandKind, BandTickSummary> = BTreeMap::new();
    for tick in &ticks {
        let entry = band_summaries.entry(tick.band).or_default();
        match tick.emphasis {
            TickEmphasis::Primary => entry.primary_count = entry.primary_count.saturating_add(1),
            TickEmphasis::Secondary => {
                entry.secondary_count = entry.secondary_count.saturating_add(1)
            }
            TickEmphasis::Sub => entry.sub_count = entry.sub_count.saturating_add(1),
        }
        if tick.label.is_some() {
            entry.label_count = entry.label_count.saturating_add(1);
        }
    }

    Ok(RulerRenderPlan {
        layout_mode: spec.layout_mode,
        total_height_px: spec.total_height_px(),
        primary_band_y,
        primary_band_height: spec.primary_band_height_px,
        secondary_band_y,
        secondary_band_height,
        ticks,
        band_summaries,
        hidden_minor_count,
    })
}

pub fn snap_time_to_ruler(
    raw_time_sec: f64,
    plan: &RulerRenderPlan,
    viewport: &RulerViewport,
    tolerance_px: f64,
    mode: SyncAnchorMode,
) -> Result<Option<SnapResult>, RulerDualSpecError> {
    viewport.validate()?;
    if !tolerance_px.is_finite() || tolerance_px < 0.0 {
        return Err(RulerDualSpecError::InvalidTolerance {
            tolerance_px: format!("{tolerance_px}"),
        });
    }
    if !raw_time_sec.is_finite() || raw_time_sec < 0.0 {
        return Err(RulerDualSpecError::NegativeTimeOffset {
            seconds_text: format!("{raw_time_sec}"),
        });
    }

    let raw_x = viewport.sec_to_x(raw_time_sec);
    let mut best: Option<(i32, f64, SnapResult)> = None;

    for tick in &plan.ticks {
        let band_allowed = match mode {
            SyncAnchorMode::TempoLocked => tick.band == RulerBandKind::BarsBeats,
            SyncAnchorMode::TimeLocked => tick.band == RulerBandKind::Smpte,
            SyncAnchorMode::DualSnapPreferredBars | SyncAnchorMode::DualSnapPreferredSmpte => true,
        };
        if !band_allowed {
            continue;
        }
        let dist_px = (tick.x_px - raw_x).abs();
        if dist_px > tolerance_px {
            continue;
        }
        let band_bonus = match mode {
            SyncAnchorMode::DualSnapPreferredBars if tick.band == RulerBandKind::BarsBeats => 10,
            SyncAnchorMode::DualSnapPreferredSmpte if tick.band == RulerBandKind::Smpte => 10,
            _ => 0,
        };
        let score = i32::from(tick.snap_priority) + band_bonus;
        let candidate = SnapResult {
            time_sec: tick.time_sec,
            band: tick.band,
            emphasis: tick.emphasis,
            distance_px: dist_px,
            label: tick.label.as_deref().and_then(|s| s.parse::<u64>().ok()),
        };
        let replace = match &best {
            None => true,
            Some((best_score, best_dist, _)) => {
                score > *best_score || (score == *best_score && dist_px < *best_dist)
            }
        };
        if replace {
            best = Some((score, dist_px, candidate));
        }
    }

    Ok(best.map(|(_, _, r)| r))
}

#[cfg(test)]
mod tests;
