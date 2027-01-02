use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_ALLOWED_BPM: f64 = 20.0;
const MAX_ALLOWED_BPM: f64 = 400.0;
const DEFAULT_INITIAL_BPM: f64 = 120.0;
const DEFAULT_TICKS_PER_QUARTER: u32 = 960;
const DEFAULT_MAX_ANCHORS: usize = 4096;
const DEFAULT_MIN_TIME_DELTA_SECONDS: f64 = 1e-4;
const SECONDS_PER_MINUTE: f64 = 60.0;
const FLOAT_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AnchorId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceEventId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LockedItemId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceEventKind {
    AudioTransient,
    MidiNoteOn,
    UserTap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailBpmMode {
    KeepLastSegment,
    RevertToInitial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmpteFrameRate {
    Fps24,
    Fps25,
    Fps2997,
    Fps30,
    Fps50,
    Fps5994,
    Fps60,
}

impl SmpteFrameRate {
    pub fn as_f64(self) -> f64 {
        match self {
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps2997 => 30000.0 / 1001.0,
            Self::Fps30 => 30.0,
            Self::Fps50 => 50.0,
            Self::Fps5994 => 60000.0 / 1001.0,
            Self::Fps60 => 60.0,
        }
    }

    pub fn nominal_integer_fps(self) -> u8 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997 | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994 | Self::Fps60 => 60,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmptePosition {
    pub hours: u32,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub subframe_fraction: f64,
}

impl SmptePosition {
    pub fn new(
        hours: u32,
        minutes: u8,
        seconds: u8,
        frames: u8,
        subframe_fraction: f64,
        rate: SmpteFrameRate,
    ) -> Result<Self, BeatMappingError> {
        let max_fps = rate.nominal_integer_fps();
        if minutes >= 60
            || seconds >= 60
            || frames >= max_fps
            || !subframe_fraction.is_finite()
            || subframe_fraction < 0.0
            || subframe_fraction >= 1.0
        {
            return Err(BeatMappingError::InvalidSmptePosition);
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            subframe_fraction,
        })
    }

    pub fn from_seconds(
        total_seconds: f64,
        rate: SmpteFrameRate,
    ) -> Result<Self, BeatMappingError> {
        if !total_seconds.is_finite() {
            return Err(BeatMappingError::NonFiniteParameter("时间秒数"));
        }
        if total_seconds < 0.0 {
            return Err(BeatMappingError::NegativeTime);
        }
        let fps = rate.as_f64();
        let total_frames_f64 = total_seconds * fps;
        if !total_frames_f64.is_finite() || total_frames_f64 > (u64::MAX as f64) {
            return Err(BeatMappingError::ArithmeticOverflow);
        }
        let whole_frames = total_frames_f64.floor() as u64;
        let subframe_fraction = (total_frames_f64 - (whole_frames as f64)).clamp(0.0, 1.0 - 1e-12);
        let nominal = u64::from(rate.nominal_integer_fps());
        let frames = (whole_frames % nominal) as u8;
        let total_secs_int = whole_frames / nominal;
        let seconds = (total_secs_int % 60) as u8;
        let total_mins_int = total_secs_int / 60;
        let minutes = (total_mins_int % 60) as u8;
        let hours_u64 = total_mins_int / 60;
        let hours = u32::try_from(hours_u64).map_err(|_| BeatMappingError::ArithmeticOverflow)?;
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            subframe_fraction,
        })
    }

    pub fn to_seconds(&self, rate: SmpteFrameRate) -> Result<f64, BeatMappingError> {
        let nominal = rate.nominal_integer_fps();
        if self.minutes >= 60
            || self.seconds >= 60
            || self.frames >= nominal
            || !self.subframe_fraction.is_finite()
            || self.subframe_fraction < 0.0
            || self.subframe_fraction >= 1.0
        {
            return Err(BeatMappingError::InvalidSmptePosition);
        }
        let nominal_u64 = u64::from(nominal);
        let total_secs_int = u64::from(self.hours)
            .checked_mul(3600)
            .and_then(|v| v.checked_add(u64::from(self.minutes) * 60))
            .and_then(|v| v.checked_add(u64::from(self.seconds)))
            .ok_or(BeatMappingError::ArithmeticOverflow)?;
        let whole_frames = total_secs_int
            .checked_mul(nominal_u64)
            .and_then(|v| v.checked_add(u64::from(self.frames)))
            .ok_or(BeatMappingError::ArithmeticOverflow)?;
        let seconds = ((whole_frames as f64) + self.subframe_fraction) / rate.as_f64();
        if !seconds.is_finite() {
            return Err(BeatMappingError::ArithmeticOverflow);
        }
        Ok(seconds)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, BeatMappingError> {
        if !(1..=32).contains(&numerator)
            || !denominator.is_power_of_two()
            || !(1..=64).contains(&denominator)
        {
            return Err(BeatMappingError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn common_time() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn ticks_per_beat(self, ticks_per_quarter: u32) -> Result<u64, BeatMappingError> {
        let num = u64::from(ticks_per_quarter)
            .checked_mul(4)
            .ok_or(BeatMappingError::ArithmeticOverflow)?;
        let denom = u64::from(self.denominator);
        if denom == 0 || !num.is_multiple_of(denom) {
            return Err(BeatMappingError::InvalidTicksPerQuarter(ticks_per_quarter));
        }
        Ok(num / denom)
    }

    pub fn ticks_per_bar(self, ticks_per_quarter: u32) -> Result<u64, BeatMappingError> {
        let per_beat = self.ticks_per_beat(ticks_per_quarter)?;
        per_beat
            .checked_mul(u64::from(self.numerator))
            .ok_or(BeatMappingError::ArithmeticOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MusicalPosition {
    pub bar: u32,
    pub beat: u32,
    pub tick_offset: u32,
}

impl MusicalPosition {
    pub fn new(bar: u32, beat: u32, tick_offset: u32) -> Result<Self, BeatMappingError> {
        if bar == 0 || beat == 0 {
            return Err(BeatMappingError::InvalidMusicalPosition);
        }
        Ok(Self {
            bar,
            beat,
            tick_offset,
        })
    }

    pub fn origin() -> Self {
        Self {
            bar: 1,
            beat: 1,
            tick_offset: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSignatureMap {
    entries: BTreeMap<u32, TimeSignature>,
}

impl TimeSignatureMap {
    pub fn new(initial: TimeSignature) -> Self {
        let mut entries = BTreeMap::new();
        entries.insert(1, initial);
        Self { entries }
    }

    pub fn insert(&mut self, bar: u32, signature: TimeSignature) -> Result<(), BeatMappingError> {
        if bar == 0 {
            return Err(BeatMappingError::InvalidMusicalPosition);
        }
        self.entries.insert(bar, signature);
        Ok(())
    }

    pub fn signature_at_bar(&self, bar: u32) -> Result<TimeSignature, BeatMappingError> {
        if bar == 0 {
            return Err(BeatMappingError::InvalidMusicalPosition);
        }
        self.entries
            .range(..=bar)
            .next_back()
            .map(|(_, sig)| *sig)
            .ok_or(BeatMappingError::InvalidMusicalPosition)
    }

    pub fn entries(&self) -> &BTreeMap<u32, TimeSignature> {
        &self.entries
    }

    pub fn validate_ticks_per_quarter(
        &self,
        ticks_per_quarter: u32,
    ) -> Result<(), BeatMappingError> {
        for sig in self.entries.values() {
            let _ = sig.ticks_per_bar(ticks_per_quarter)?;
        }
        Ok(())
    }

    pub fn position_to_ticks(
        &self,
        pos: MusicalPosition,
        ticks_per_quarter: u32,
    ) -> Result<u64, BeatMappingError> {
        if pos.bar == 0 || pos.beat == 0 {
            return Err(BeatMappingError::InvalidMusicalPosition);
        }
        let target_sig = self.signature_at_bar(pos.bar)?;
        let target_tpb = target_sig.ticks_per_beat(ticks_per_quarter)?;
        if pos.beat > u32::from(target_sig.numerator) || u64::from(pos.tick_offset) >= target_tpb {
            return Err(BeatMappingError::InvalidMusicalPosition);
        }

        let mut total_ticks = 0u64;
        let mut cursor_bar = 1u32;
        let mut active_sig = self.signature_at_bar(1)?;

        for (&change_bar, &next_sig) in &self.entries {
            if change_bar <= 1 {
                continue;
            }
            if change_bar >= pos.bar {
                break;
            }
            let span_bars = u64::from(change_bar - cursor_bar);
            let bar_ticks = active_sig.ticks_per_bar(ticks_per_quarter)?;
            let span_ticks = span_bars
                .checked_mul(bar_ticks)
                .ok_or(BeatMappingError::ArithmeticOverflow)?;
            total_ticks = total_ticks
                .checked_add(span_ticks)
                .ok_or(BeatMappingError::ArithmeticOverflow)?;
            cursor_bar = change_bar;
            active_sig = next_sig;
        }

        let remaining_bars = u64::from(pos.bar - cursor_bar);
        let remaining_bar_ticks = active_sig.ticks_per_bar(ticks_per_quarter)?;
        let remaining_ticks = remaining_bars
            .checked_mul(remaining_bar_ticks)
            .ok_or(BeatMappingError::ArithmeticOverflow)?;
        let beat_ticks = u64::from(pos.beat - 1)
            .checked_mul(target_tpb)
            .ok_or(BeatMappingError::ArithmeticOverflow)?;

        total_ticks
            .checked_add(remaining_ticks)
            .and_then(|v| v.checked_add(beat_ticks))
            .and_then(|v| v.checked_add(u64::from(pos.tick_offset)))
            .ok_or(BeatMappingError::ArithmeticOverflow)
    }

    pub fn ticks_to_position(
        &self,
        ticks: u64,
        ticks_per_quarter: u32,
    ) -> Result<MusicalPosition, BeatMappingError> {
        let mut remaining = ticks;
        let mut cursor_bar = 1u32;
        let mut active_sig = self.signature_at_bar(1)?;

        for (&change_bar, &next_sig) in &self.entries {
            if change_bar <= 1 {
                continue;
            }
            let span_bars = u64::from(change_bar - cursor_bar);
            let bar_ticks = active_sig.ticks_per_bar(ticks_per_quarter)?;
            let span_ticks = span_bars
                .checked_mul(bar_ticks)
                .ok_or(BeatMappingError::ArithmeticOverflow)?;
            if remaining < span_ticks {
                break;
            }
            remaining -= span_ticks;
            cursor_bar = change_bar;
            active_sig = next_sig;
        }

        let bar_ticks = active_sig.ticks_per_bar(ticks_per_quarter)?;
        let beat_ticks = active_sig.ticks_per_beat(ticks_per_quarter)?;
        let whole_bars_u64 = remaining / bar_ticks;
        let bar_offset_u32 =
            u32::try_from(whole_bars_u64).map_err(|_| BeatMappingError::ArithmeticOverflow)?;
        let bar = cursor_bar
            .checked_add(bar_offset_u32)
            .ok_or(BeatMappingError::ArithmeticOverflow)?;
        let rem_in_bar = remaining % bar_ticks;
        let beat_zero_based = rem_in_bar / beat_ticks;
        let tick_offset_u64 = rem_in_bar % beat_ticks;
        let beat =
            u32::try_from(beat_zero_based + 1).map_err(|_| BeatMappingError::ArithmeticOverflow)?;
        let tick_offset =
            u32::try_from(tick_offset_u64).map_err(|_| BeatMappingError::ArithmeticOverflow)?;
        Ok(MusicalPosition {
            bar,
            beat,
            tick_offset,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BpmBounds {
    pub min_bpm: f64,
    pub max_bpm: f64,
}

impl BpmBounds {
    pub fn new(min_bpm: f64, max_bpm: f64) -> Result<Self, BeatMappingError> {
        if !min_bpm.is_finite() || !max_bpm.is_finite() {
            return Err(BeatMappingError::NonFiniteParameter("速度边界"));
        }
        if min_bpm < MIN_ALLOWED_BPM || max_bpm > MAX_ALLOWED_BPM || min_bpm >= max_bpm {
            return Err(BeatMappingError::InvalidBpmBounds);
        }
        Ok(Self { min_bpm, max_bpm })
    }

    pub fn standard() -> Self {
        Self {
            min_bpm: MIN_ALLOWED_BPM,
            max_bpm: MAX_ALLOWED_BPM,
        }
    }

    pub fn validate(self, bpm: f64) -> Result<f64, BeatMappingError> {
        if !bpm.is_finite() {
            return Err(BeatMappingError::NonFiniteParameter("反推速度"));
        }
        if bpm < self.min_bpm - FLOAT_EPSILON {
            return Err(BeatMappingError::BpmBelowMinimum);
        }
        if bpm > self.max_bpm + FLOAT_EPSILON {
            return Err(BeatMappingError::BpmAboveMaximum);
        }
        Ok(bpm.clamp(self.min_bpm, self.max_bpm))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatMappingConfig {
    pub ticks_per_quarter: u32,
    pub initial_bpm: f64,
    pub bpm_bounds: BpmBounds,
    pub frame_rate: SmpteFrameRate,
    pub tail_bpm_mode: TailBpmMode,
    pub max_anchors: usize,
    pub min_time_delta_seconds: f64,
}

impl Default for BeatMappingConfig {
    fn default() -> Self {
        Self {
            ticks_per_quarter: DEFAULT_TICKS_PER_QUARTER,
            initial_bpm: DEFAULT_INITIAL_BPM,
            bpm_bounds: BpmBounds::standard(),
            frame_rate: SmpteFrameRate::Fps2997,
            tail_bpm_mode: TailBpmMode::KeepLastSegment,
            max_anchors: DEFAULT_MAX_ANCHORS,
            min_time_delta_seconds: DEFAULT_MIN_TIME_DELTA_SECONDS,
        }
    }
}

impl BeatMappingConfig {
    pub fn validate(self) -> Result<(), BeatMappingError> {
        if self.ticks_per_quarter == 0 || !self.ticks_per_quarter.is_multiple_of(16) {
            return Err(BeatMappingError::InvalidTicksPerQuarter(
                self.ticks_per_quarter,
            ));
        }
        let _ = BpmBounds::new(self.bpm_bounds.min_bpm, self.bpm_bounds.max_bpm)?;
        let _ = self.bpm_bounds.validate(self.initial_bpm)?;
        if self.max_anchors == 0 {
            return Err(BeatMappingError::InvalidConfig("锚点上限必须大于零"));
        }
        if !self.min_time_delta_seconds.is_finite() || self.min_time_delta_seconds <= 0.0 {
            return Err(BeatMappingError::InvalidConfig(
                "最小时间间隔必须为正有限值",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceEvent {
    pub id: SourceEventId,
    pub kind: SourceEventKind,
    pub time_seconds: f64,
    pub strength: f64,
    pub label: String,
}

impl SourceEvent {
    pub fn new(
        id: SourceEventId,
        kind: SourceEventKind,
        time_seconds: f64,
        strength: f64,
        label: String,
    ) -> Result<Self, BeatMappingError> {
        if !time_seconds.is_finite() {
            return Err(BeatMappingError::NonFiniteParameter("源事件时间"));
        }
        if time_seconds < 0.0 {
            return Err(BeatMappingError::NegativeTime);
        }
        if !strength.is_finite() || !(0.0..=1.0).contains(&strength) {
            return Err(BeatMappingError::InvalidEventStrength);
        }
        Ok(Self {
            id,
            kind,
            time_seconds,
            strength,
            label,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatMappingAnchor {
    pub id: AnchorId,
    pub source_event_id: SourceEventId,
    pub source_time_seconds: f64,
    pub target_position: MusicalPosition,
    pub target_ticks: u64,
    pub target_quarter_beats: f64,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoSegment {
    pub segment_index: usize,
    pub start_anchor_id: Option<AnchorId>,
    pub end_anchor_id: AnchorId,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub start_ticks: u64,
    pub end_ticks: u64,
    pub start_quarter_beats: f64,
    pub end_quarter_beats: f64,
    pub bpm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmpteLockedItem {
    pub id: LockedItemId,
    pub locked_time_seconds: f64,
    pub locked_smpte: SmptePosition,
    pub original_position: MusicalPosition,
    pub original_ticks: u64,
    pub recalculated_position: MusicalPosition,
    pub recalculated_ticks: u64,
    pub recalculated_quarter_beats: f64,
    pub tick_delta: i128,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpSolveReport {
    pub anchor_count: usize,
    pub segment_count: usize,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub average_bpm: f64,
    pub recalculated_locked_count: usize,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeatMappingError {
    InvalidConfig(&'static str),
    NonFiniteParameter(&'static str),
    InvalidTicksPerQuarter(u32),
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    InvalidMusicalPosition,
    InvalidBpmBounds,
    InvalidEventStrength,
    InvalidSmptePosition,
    NegativeTime,
    ArithmeticOverflow,
    DuplicateSourceEvent(SourceEventId),
    SourceEventNotFound(SourceEventId),
    SourceEventInUse(SourceEventId),
    DuplicateAnchor(AnchorId),
    AnchorNotFound(AnchorId),
    SourceEventAlreadyBound(SourceEventId),
    TargetTickAlreadyBound(u64),
    DuplicateLockedItem(LockedItemId),
    LockedItemNotFound(LockedItemId),
    AnchorLimitExceeded(usize),
    NonMonotonicSourceTime,
    NonMonotonicTargetPosition,
    TimeDeltaTooSmall,
    BpmBelowMinimum,
    BpmAboveMaximum,
    InvariantViolation(&'static str),
}

impl fmt::Display for BeatMappingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "配置无效：{msg}"),
            Self::NonFiniteParameter(name) => write!(f, "参数包含非有限数值：{name}"),
            Self::InvalidTicksPerQuarter(tpq) => {
                write!(f, "每四分音符刻度数无效（须为正且为 16 的倍数）：{tpq}")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "拍号无效：{numerator}/{denominator}"),
            Self::InvalidMusicalPosition => write!(f, "目标小节拍位无效"),
            Self::InvalidBpmBounds => write!(
                f,
                "速度边界配置无效（须在 20 至 400 BPM 之间且下限小于上限）"
            ),
            Self::InvalidEventStrength => write!(f, "源事件强度无效（须在 0.0 至 1.0 之间）"),
            Self::InvalidSmptePosition => write!(f, "SMPTE 时间码位置无效"),
            Self::NegativeTime => write!(f, "时间位置不能为负数"),
            Self::ArithmeticOverflow => write!(f, "时间换算发生数值溢出"),
            Self::DuplicateSourceEvent(id) => write!(f, "源事件编号已存在：{}", id.0),
            Self::SourceEventNotFound(id) => write!(f, "找不到指定源事件：{}", id.0),
            Self::SourceEventInUse(id) => write!(f, "源事件仍被锚点引用，无法移除：{}", id.0),
            Self::DuplicateAnchor(id) => write!(f, "锚点编号已存在：{}", id.0),
            Self::AnchorNotFound(id) => write!(f, "找不到指定锚点：{}", id.0),
            Self::SourceEventAlreadyBound(id) => write!(f, "源事件已绑定至其他锚点：{}", id.0),
            Self::TargetTickAlreadyBound(tick) => write!(f, "目标刻度位置已被其他锚点占用：{tick}"),
            Self::DuplicateLockedItem(id) => write!(f, "锁 SMPTE 对象编号已存在：{}", id.0),
            Self::LockedItemNotFound(id) => write!(f, "找不到指定锁 SMPTE 对象：{}", id.0),
            Self::AnchorLimitExceeded(limit) => write!(f, "锚点数量超出上限：{limit}"),
            Self::NonMonotonicSourceTime => write!(f, "锚点源时间违反严格单调递增约束，存在倒流"),
            Self::NonMonotonicTargetPosition => {
                write!(f, "锚点目标小节拍位违反严格单调递增约束，存在倒流")
            }
            Self::TimeDeltaTooSmall => write!(f, "相邻锚点源时间间隔过小，无法稳定反推速度"),
            Self::BpmBelowMinimum => write!(f, "反推速度低于允许下限"),
            Self::BpmAboveMaximum => write!(f, "反推速度高于允许上限"),
            Self::InvariantViolation(msg) => write!(f, "内部不变量校验失败：{msg}"),
        }
    }
}

impl Error for BeatMappingError {}

#[derive(Debug, Clone)]
pub struct BeatMappingWarpMap {
    config: BeatMappingConfig,
    time_signatures: TimeSignatureMap,
    source_events: BTreeMap<SourceEventId, SourceEvent>,
    anchors: BTreeMap<AnchorId, BeatMappingAnchor>,
    bound_sources: BTreeMap<SourceEventId, AnchorId>,
    segments: Vec<TempoSegment>,
    tail_bpm: f64,
    locked_items: BTreeMap<LockedItemId, SmpteLockedItem>,
    revision: u64,
}

impl BeatMappingWarpMap {
    pub fn new(config: BeatMappingConfig) -> Result<Self, BeatMappingError> {
        config.validate()?;
        let time_signatures = TimeSignatureMap::new(TimeSignature::common_time());
        time_signatures.validate_ticks_per_quarter(config.ticks_per_quarter)?;
        Ok(Self {
            tail_bpm: config.initial_bpm,
            config,
            time_signatures,
            source_events: BTreeMap::new(),
            anchors: BTreeMap::new(),
            bound_sources: BTreeMap::new(),
            segments: Vec::new(),
            locked_items: BTreeMap::new(),
            revision: 0,
        })
    }

    pub fn config(&self) -> BeatMappingConfig {
        self.config
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn segments(&self) -> &[TempoSegment] {
        &self.segments
    }

    pub fn tail_bpm(&self) -> f64 {
        self.tail_bpm
    }

    pub fn time_signatures(&self) -> &TimeSignatureMap {
        &self.time_signatures
    }

    pub fn source_events(&self) -> &BTreeMap<SourceEventId, SourceEvent> {
        &self.source_events
    }

    pub fn anchors(&self) -> &BTreeMap<AnchorId, BeatMappingAnchor> {
        &self.anchors
    }

    pub fn locked_items(&self) -> &BTreeMap<LockedItemId, SmpteLockedItem> {
        &self.locked_items
    }

    pub fn bound_anchor_ids(&self) -> BTreeSet<AnchorId> {
        self.anchors.keys().copied().collect()
    }

    pub fn set_time_signature(
        &mut self,
        bar: u32,
        signature: TimeSignature,
    ) -> Result<(), BeatMappingError> {
        let _ = signature.ticks_per_bar(self.config.ticks_per_quarter)?;
        self.time_signatures.insert(bar, signature)?;
        let mut updated_anchors = Vec::with_capacity(self.anchors.len());
        for (&id, anchor) in &self.anchors {
            let ticks = self
                .time_signatures
                .position_to_ticks(anchor.target_position, self.config.ticks_per_quarter)?;
            updated_anchors.push((id, ticks));
        }
        let mut seen_ticks = BTreeSet::new();
        for (_, ticks) in &updated_anchors {
            if !seen_ticks.insert(*ticks) {
                return Err(BeatMappingError::TargetTickAlreadyBound(*ticks));
            }
        }
        for (id, ticks) in updated_anchors {
            if let Some(anchor) = self.anchors.get_mut(&id) {
                anchor.target_ticks = ticks;
                anchor.target_quarter_beats =
                    (ticks as f64) / (self.config.ticks_per_quarter as f64);
            }
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn register_source_event(&mut self, event: SourceEvent) -> Result<(), BeatMappingError> {
        if self.source_events.contains_key(&event.id) {
            return Err(BeatMappingError::DuplicateSourceEvent(event.id));
        }
        let _ = SourceEvent::new(
            event.id,
            event.kind,
            event.time_seconds,
            event.strength,
            event.label.clone(),
        )?;
        self.source_events.insert(event.id, event);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_source_event(
        &mut self,
        id: SourceEventId,
    ) -> Result<SourceEvent, BeatMappingError> {
        if self.bound_sources.contains_key(&id) {
            return Err(BeatMappingError::SourceEventInUse(id));
        }
        let removed = self
            .source_events
            .remove(&id)
            .ok_or(BeatMappingError::SourceEventNotFound(id))?;
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn bind_anchor(
        &mut self,
        anchor_id: AnchorId,
        source_event_id: SourceEventId,
        target_position: MusicalPosition,
        pinned: bool,
    ) -> Result<BeatMappingAnchor, BeatMappingError> {
        if self.anchors.len() >= self.config.max_anchors {
            return Err(BeatMappingError::AnchorLimitExceeded(
                self.config.max_anchors,
            ));
        }
        if self.anchors.contains_key(&anchor_id) {
            return Err(BeatMappingError::DuplicateAnchor(anchor_id));
        }
        if self.bound_sources.contains_key(&source_event_id) {
            return Err(BeatMappingError::SourceEventAlreadyBound(source_event_id));
        }
        let source_event = self
            .source_events
            .get(&source_event_id)
            .ok_or(BeatMappingError::SourceEventNotFound(source_event_id))?;
        let target_ticks = self
            .time_signatures
            .position_to_ticks(target_position, self.config.ticks_per_quarter)?;
        if self
            .anchors
            .values()
            .any(|existing| existing.target_ticks == target_ticks)
        {
            return Err(BeatMappingError::TargetTickAlreadyBound(target_ticks));
        }
        let anchor = BeatMappingAnchor {
            id: anchor_id,
            source_event_id,
            source_time_seconds: source_event.time_seconds,
            target_position,
            target_ticks,
            target_quarter_beats: (target_ticks as f64) / (self.config.ticks_per_quarter as f64),
            pinned,
        };
        self.anchors.insert(anchor_id, anchor.clone());
        self.bound_sources.insert(source_event_id, anchor_id);
        self.revision = self.revision.saturating_add(1);
        Ok(anchor)
    }

    pub fn rebind_anchor_target(
        &mut self,
        anchor_id: AnchorId,
        new_target: MusicalPosition,
    ) -> Result<BeatMappingAnchor, BeatMappingError> {
        if !self.anchors.contains_key(&anchor_id) {
            return Err(BeatMappingError::AnchorNotFound(anchor_id));
        }
        let new_ticks = self
            .time_signatures
            .position_to_ticks(new_target, self.config.ticks_per_quarter)?;
        if self
            .anchors
            .values()
            .any(|existing| existing.id != anchor_id && existing.target_ticks == new_ticks)
        {
            return Err(BeatMappingError::TargetTickAlreadyBound(new_ticks));
        }
        let anchor = self
            .anchors
            .get_mut(&anchor_id)
            .ok_or(BeatMappingError::AnchorNotFound(anchor_id))?;
        anchor.target_position = new_target;
        anchor.target_ticks = new_ticks;
        anchor.target_quarter_beats = (new_ticks as f64) / (self.config.ticks_per_quarter as f64);
        let cloned = anchor.clone();
        self.revision = self.revision.saturating_add(1);
        Ok(cloned)
    }

    pub fn unbind_anchor(
        &mut self,
        anchor_id: AnchorId,
    ) -> Result<BeatMappingAnchor, BeatMappingError> {
        let removed = self
            .anchors
            .remove(&anchor_id)
            .ok_or(BeatMappingError::AnchorNotFound(anchor_id))?;
        self.bound_sources.remove(&removed.source_event_id);
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn register_smpte_locked_item(
        &mut self,
        id: LockedItemId,
        locked_time_seconds: f64,
    ) -> Result<SmpteLockedItem, BeatMappingError> {
        if self.locked_items.contains_key(&id) {
            return Err(BeatMappingError::DuplicateLockedItem(id));
        }
        let locked_smpte =
            SmptePosition::from_seconds(locked_time_seconds, self.config.frame_rate)?;
        let quarter_beats = self.seconds_to_quarter_beats(locked_time_seconds)?;
        let ticks = self.quarter_beats_to_ticks(quarter_beats)?;
        let position = self
            .time_signatures
            .ticks_to_position(ticks, self.config.ticks_per_quarter)?;
        let item = SmpteLockedItem {
            id,
            locked_time_seconds,
            locked_smpte,
            original_position: position,
            original_ticks: ticks,
            recalculated_position: position,
            recalculated_ticks: ticks,
            recalculated_quarter_beats: quarter_beats,
            tick_delta: 0,
        };
        self.locked_items.insert(id, item.clone());
        self.revision = self.revision.saturating_add(1);
        Ok(item)
    }

    pub fn remove_smpte_locked_item(
        &mut self,
        id: LockedItemId,
    ) -> Result<SmpteLockedItem, BeatMappingError> {
        let removed = self
            .locked_items
            .remove(&id)
            .ok_or(BeatMappingError::LockedItemNotFound(id))?;
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn solve_tempo_map(&mut self) -> Result<WarpSolveReport, BeatMappingError> {
        if self.anchors.is_empty() {
            self.segments.clear();
            self.tail_bpm = self.config.initial_bpm;
            let recalculated_locked_count = self.recalculate_smpte_locked_items()?.len();
            self.revision = self.revision.saturating_add(1);
            return Ok(WarpSolveReport {
                anchor_count: 0,
                segment_count: 0,
                min_bpm: self.config.initial_bpm,
                max_bpm: self.config.initial_bpm,
                average_bpm: self.config.initial_bpm,
                recalculated_locked_count,
                revision: self.revision,
            });
        }

        let mut ordered: Vec<BeatMappingAnchor> = self.anchors.values().cloned().collect();
        ordered.sort_by(|a, b| {
            a.source_time_seconds
                .total_cmp(&b.source_time_seconds)
                .then_with(|| a.target_ticks.cmp(&b.target_ticks))
                .then_with(|| a.id.cmp(&b.id))
        });

        let mut built_segments = Vec::with_capacity(ordered.len());
        let first = &ordered[0];

        if first.source_time_seconds < 0.0 || !first.source_time_seconds.is_finite() {
            return Err(BeatMappingError::NegativeTime);
        }

        for pair in ordered.windows(2) {
            let prev = &pair[0];
            let curr = &pair[1];
            let dt = curr.source_time_seconds - prev.source_time_seconds;
            if dt < -FLOAT_EPSILON {
                return Err(BeatMappingError::NonMonotonicSourceTime);
            }
            if dt < self.config.min_time_delta_seconds {
                return Err(BeatMappingError::TimeDeltaTooSmall);
            }
            if curr.target_ticks <= prev.target_ticks {
                return Err(BeatMappingError::NonMonotonicTargetPosition);
            }
        }

        if first.source_time_seconds <= FLOAT_EPSILON {
            if first.target_ticks > 0 {
                return Err(BeatMappingError::TimeDeltaTooSmall);
            }
        } else {
            if first.source_time_seconds < self.config.min_time_delta_seconds {
                return Err(BeatMappingError::TimeDeltaTooSmall);
            }
            if first.target_ticks == 0 {
                return Err(BeatMappingError::NonMonotonicTargetPosition);
            }
            let bpm_raw =
                (first.target_quarter_beats / first.source_time_seconds) * SECONDS_PER_MINUTE;
            let bpm = self.config.bpm_bounds.validate(bpm_raw)?;
            built_segments.push(TempoSegment {
                segment_index: built_segments.len(),
                start_anchor_id: None,
                end_anchor_id: first.id,
                start_seconds: 0.0,
                end_seconds: first.source_time_seconds,
                start_ticks: 0,
                end_ticks: first.target_ticks,
                start_quarter_beats: 0.0,
                end_quarter_beats: first.target_quarter_beats,
                bpm,
            });
        }

        for pair in ordered.windows(2) {
            let prev = &pair[0];
            let curr = &pair[1];
            let dt = curr.source_time_seconds - prev.source_time_seconds;
            let dq = curr.target_quarter_beats - prev.target_quarter_beats;
            let bpm_raw = (dq / dt) * SECONDS_PER_MINUTE;
            let bpm = self.config.bpm_bounds.validate(bpm_raw)?;
            built_segments.push(TempoSegment {
                segment_index: built_segments.len(),
                start_anchor_id: Some(prev.id),
                end_anchor_id: curr.id,
                start_seconds: prev.source_time_seconds,
                end_seconds: curr.source_time_seconds,
                start_ticks: prev.target_ticks,
                end_ticks: curr.target_ticks,
                start_quarter_beats: prev.target_quarter_beats,
                end_quarter_beats: curr.target_quarter_beats,
                bpm,
            });
        }

        let next_tail_bpm = match self.config.tail_bpm_mode {
            TailBpmMode::KeepLastSegment => built_segments
                .last()
                .map_or(self.config.initial_bpm, |seg| seg.bpm),
            TailBpmMode::RevertToInitial => self.config.initial_bpm,
        };

        self.segments = built_segments;
        self.tail_bpm = next_tail_bpm;

        let recalculated = self.recalculate_smpte_locked_items()?;
        self.validate_invariants()?;

        let (min_bpm, max_bpm, average_bpm) = if self.segments.is_empty() {
            (
                self.config.initial_bpm,
                self.config.initial_bpm,
                self.config.initial_bpm,
            )
        } else {
            let mut min_v = f64::INFINITY;
            let mut max_v = f64::NEG_INFINITY;
            let mut total_secs = 0.0;
            let mut total_q = 0.0;
            for seg in &self.segments {
                min_v = min_v.min(seg.bpm);
                max_v = max_v.max(seg.bpm);
                total_secs += seg.end_seconds - seg.start_seconds;
                total_q += seg.end_quarter_beats - seg.start_quarter_beats;
            }
            let avg = if total_secs > FLOAT_EPSILON {
                (total_q / total_secs) * SECONDS_PER_MINUTE
            } else {
                self.config.initial_bpm
            };
            (min_v, max_v, avg)
        };

        self.revision = self.revision.saturating_add(1);
        Ok(WarpSolveReport {
            anchor_count: ordered.len(),
            segment_count: self.segments.len(),
            min_bpm,
            max_bpm,
            average_bpm,
            recalculated_locked_count: recalculated.len(),
            revision: self.revision,
        })
    }

    pub fn recalculate_smpte_locked_items(
        &mut self,
    ) -> Result<Vec<SmpteLockedItem>, BeatMappingError> {
        let mut updates = Vec::with_capacity(self.locked_items.len());
        for (&id, item) in &self.locked_items {
            let q = self.seconds_to_quarter_beats(item.locked_time_seconds)?;
            let ticks = self.quarter_beats_to_ticks(q)?;
            let pos = self
                .time_signatures
                .ticks_to_position(ticks, self.config.ticks_per_quarter)?;
            let delta = i128::from(ticks) - i128::from(item.original_ticks);
            updates.push((id, q, ticks, pos, delta));
        }

        let mut results = Vec::with_capacity(updates.len());
        for (id, q, ticks, pos, delta) in updates {
            if let Some(item) = self.locked_items.get_mut(&id) {
                item.recalculated_quarter_beats = q;
                item.recalculated_ticks = ticks;
                item.recalculated_position = pos;
                item.tick_delta = delta;
                results.push(item.clone());
            }
        }
        Ok(results)
    }

    pub fn seconds_to_quarter_beats(&self, seconds: f64) -> Result<f64, BeatMappingError> {
        if !seconds.is_finite() {
            return Err(BeatMappingError::NonFiniteParameter("时间秒数"));
        }
        if seconds < 0.0 {
            return Err(BeatMappingError::NegativeTime);
        }
        if self.segments.is_empty() {
            return Ok((seconds * self.config.initial_bpm) / SECONDS_PER_MINUTE);
        }
        for seg in &self.segments {
            if seconds <= seg.end_seconds {
                let offset = (seconds - seg.start_seconds).max(0.0);
                return Ok(seg.start_quarter_beats + (offset * seg.bpm) / SECONDS_PER_MINUTE);
            }
        }
        let last = &self.segments[self.segments.len() - 1];
        let offset = (seconds - last.end_seconds).max(0.0);
        Ok(last.end_quarter_beats + (offset * self.tail_bpm) / SECONDS_PER_MINUTE)
    }

    pub fn quarter_beats_to_seconds(&self, quarter_beats: f64) -> Result<f64, BeatMappingError> {
        if !quarter_beats.is_finite() {
            return Err(BeatMappingError::NonFiniteParameter("四分音符拍数"));
        }
        if quarter_beats < 0.0 {
            return Err(BeatMappingError::NegativeTime);
        }
        if self.segments.is_empty() {
            return Ok((quarter_beats * SECONDS_PER_MINUTE) / self.config.initial_bpm);
        }
        for seg in &self.segments {
            if quarter_beats <= seg.end_quarter_beats {
                let offset = (quarter_beats - seg.start_quarter_beats).max(0.0);
                return Ok(seg.start_seconds + (offset * SECONDS_PER_MINUTE) / seg.bpm);
            }
        }
        let last = &self.segments[self.segments.len() - 1];
        let offset = (quarter_beats - last.end_quarter_beats).max(0.0);
        Ok(last.end_seconds + (offset * SECONDS_PER_MINUTE) / self.tail_bpm)
    }

    pub fn seconds_to_ticks(&self, seconds: f64) -> Result<u64, BeatMappingError> {
        let q = self.seconds_to_quarter_beats(seconds)?;
        self.quarter_beats_to_ticks(q)
    }

    pub fn ticks_to_seconds(&self, ticks: u64) -> Result<f64, BeatMappingError> {
        let q = (ticks as f64) / (self.config.ticks_per_quarter as f64);
        self.quarter_beats_to_seconds(q)
    }

    pub fn seconds_to_musical_position(
        &self,
        seconds: f64,
    ) -> Result<MusicalPosition, BeatMappingError> {
        let ticks = self.seconds_to_ticks(seconds)?;
        self.time_signatures
            .ticks_to_position(ticks, self.config.ticks_per_quarter)
    }

    pub fn bpm_at_seconds(&self, seconds: f64) -> Result<f64, BeatMappingError> {
        if !seconds.is_finite() {
            return Err(BeatMappingError::NonFiniteParameter("时间秒数"));
        }
        if seconds < 0.0 {
            return Err(BeatMappingError::NegativeTime);
        }
        if self.segments.is_empty() {
            return Ok(self.config.initial_bpm);
        }
        for seg in &self.segments {
            if seconds < seg.end_seconds {
                return Ok(seg.bpm);
            }
        }
        Ok(self.tail_bpm)
    }

    pub fn validate_invariants(&self) -> Result<(), BeatMappingError> {
        if self.bound_sources.len() != self.anchors.len() {
            return Err(BeatMappingError::InvariantViolation(
                "源事件与锚点反向索引数量不一致",
            ));
        }
        for (&src_id, &anchor_id) in &self.bound_sources {
            let anchor =
                self.anchors
                    .get(&anchor_id)
                    .ok_or(BeatMappingError::InvariantViolation(
                        "反向索引指向不存在的锚点",
                    ))?;
            if anchor.source_event_id != src_id {
                return Err(BeatMappingError::InvariantViolation(
                    "反向索引源事件编号不匹配",
                ));
            }
        }
        for (idx, seg) in self.segments.iter().enumerate() {
            if seg.segment_index != idx {
                return Err(BeatMappingError::InvariantViolation("速度分段索引不连续"));
            }
            if seg.end_seconds <= seg.start_seconds {
                return Err(BeatMappingError::InvariantViolation(
                    "速度分段源时间未严格递增",
                ));
            }
            if seg.end_ticks <= seg.start_ticks {
                return Err(BeatMappingError::InvariantViolation(
                    "速度分段目标刻度未严格递增",
                ));
            }
            let _ = self.config.bpm_bounds.validate(seg.bpm)?;
            if idx > 0 {
                let prev = &self.segments[idx - 1];
                if (seg.start_seconds - prev.end_seconds).abs() > FLOAT_EPSILON {
                    return Err(BeatMappingError::InvariantViolation(
                        "相邻速度分段源时间不连续",
                    ));
                }
                if seg.start_ticks != prev.end_ticks {
                    return Err(BeatMappingError::InvariantViolation(
                        "相邻速度分段目标刻度不连续",
                    ));
                }
            }
        }
        Ok(())
    }

    fn quarter_beats_to_ticks(&self, quarter_beats: f64) -> Result<u64, BeatMappingError> {
        if !quarter_beats.is_finite() || quarter_beats < 0.0 {
            return Err(BeatMappingError::NegativeTime);
        }
        let ticks_f64 = (quarter_beats * (self.config.ticks_per_quarter as f64)).round();
        if !ticks_f64.is_finite() || ticks_f64 > (u64::MAX as f64) {
            return Err(BeatMappingError::ArithmeticOverflow);
        }
        Ok(ticks_f64 as u64)
    }
}

#[cfg(test)]
mod tests;
