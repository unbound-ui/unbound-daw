use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TimecodeFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps2997NonDrop,
    Fps30,
    Fps50,
    Fps5994Drop,
    Fps5994NonDrop,
    Fps60,
}

impl TimecodeFrameRate {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps2997NonDrop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994Drop | Self::Fps5994NonDrop | Self::Fps60 => 60,
        }
    }

    pub fn exact_fps(self) -> f64 {
        match self {
            Self::Fps23976 => 24_000.0 / 1_001.0,
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps2997Drop | Self::Fps2997NonDrop => 30_000.0 / 1_001.0,
            Self::Fps30 => 30.0,
            Self::Fps50 => 50.0,
            Self::Fps5994Drop | Self::Fps5994NonDrop => 60_000.0 / 1_001.0,
            Self::Fps60 => 60.0,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop | Self::Fps5994Drop)
    }

    pub fn drop_frames_per_minute(self) -> u64 {
        match self {
            Self::Fps2997Drop => 2,
            Self::Fps5994Drop => 4,
            _ => 0,
        }
    }

    pub fn separator(self) -> char {
        if self.is_drop_frame() { ';' } else { ':' }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RulerLaneKind {
    BarsBeats,
    Timecode,
    Seconds,
    Samples,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DualRulerLayoutMode {
    StackedPrimaryTop,
    StackedSecondaryTop,
    SinglePrimary,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TickHierarchyLevel {
    Major,
    Minor,
    Subdivision,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TimecodeDisplayFormat {
    SmpteHmsf,
    Milliseconds,
    Samples,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum BarsDisplayFormat {
    BarsBeatsTicks,
    BarsBeatsSixteenths,
    BarsOnly,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RulerSyncError {
    InvalidPpq(u32),
    InvalidSampleRate(u32),
    InvalidTempo(u32),
    InvalidTimeSignature { numerator: u16, denominator: u16 },
    MissingInitialTempoAnchor,
    MissingInitialMeterAnchor,
    InvalidViewport,
    InvalidRulerHeight(u32),
    InvalidSpacingConstraint,
    InvalidMaxTicks,
    NegativeTimePosition,
    InvalidDropFrameTimecode,
    InvalidTimecodeField(&'static str),
    NonFiniteValue,
    EmptyAnchorLookup,
    NumericOverflow,
}

impl fmt::Display for RulerSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(v) => write!(f, "无效的每四分音符刻度数: {v}"),
            Self::InvalidSampleRate(v) => write!(f, "无效的采样率: {v}"),
            Self::InvalidTempo(v) => write!(f, "无效的速度值（毫 BPM）: {v}"),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "无效的拍号: {numerator}/{denominator}"),
            Self::MissingInitialTempoAnchor => write!(f, "缺少位于刻度 0 的初始速度锚点"),
            Self::MissingInitialMeterAnchor => write!(f, "缺少位于刻度 0 的初始拍号锚点"),
            Self::InvalidViewport => write!(f, "时间轴视口参数无效"),
            Self::InvalidRulerHeight(h) => write!(f, "无效的标尺总高度像素值: {h}"),
            Self::InvalidSpacingConstraint => write!(f, "标尺刻度最小间距约束无效"),
            Self::InvalidMaxTicks => write!(f, "单轨道标尺最大刻度数必须大于零"),
            Self::NegativeTimePosition => write!(f, "时间位置不能为负数"),
            Self::InvalidDropFrameTimecode => write!(f, "无效的丢帧时间码值"),
            Self::InvalidTimecodeField(name) => write!(f, "时间码字段超出合法范围: {name}"),
            Self::NonFiniteValue => write!(f, "计算结果包含非有限浮点数"),
            Self::EmptyAnchorLookup => write!(f, "未找到可用的时间锚点"),
            Self::NumericOverflow => write!(f, "时间或刻度换算发生数值溢出"),
        }
    }
}

impl std::error::Error for RulerSyncError {}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, RulerSyncError> {
        let valid_denom =
            matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32 | 64) && (1..=64).contains(&numerator);
        if !valid_denom {
            return Err(RulerSyncError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn ticks_per_beat(self, ppq: u32) -> Result<u64, RulerSyncError> {
        if ppq == 0 {
            return Err(RulerSyncError::InvalidPpq(ppq));
        }
        let num = u64::from(ppq)
            .checked_mul(4)
            .ok_or(RulerSyncError::NumericOverflow)?;
        let denom = u64::from(self.denominator);
        if !num.is_multiple_of(denom) {
            return Err(RulerSyncError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(num / denom)
    }

    pub fn ticks_per_bar(self, ppq: u32) -> Result<u64, RulerSyncError> {
        let per_beat = self.ticks_per_beat(ppq)?;
        per_beat
            .checked_mul(u64::from(self.numerator))
            .ok_or(RulerSyncError::NumericOverflow)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TempoEvent {
    pub tick: u64,
    pub bpm_milli: u32,
}

impl TempoEvent {
    pub fn new(tick: u64, bpm_milli: u32) -> Result<Self, RulerSyncError> {
        if !(10_000..=999_000).contains(&bpm_milli) {
            return Err(RulerSyncError::InvalidTempo(bpm_milli));
        }
        Ok(Self { tick, bpm_milli })
    }

    pub fn bpm(self) -> f64 {
        f64::from(self.bpm_milli) / 1_000.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MeterEvent {
    pub tick: u64,
    pub bar_index: u32,
    pub signature: TimeSignature,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct MusicalPosition {
    pub bar: u32,
    pub beat: u16,
    pub tick_in_beat: u32,
    pub sixteenth: u16,
}

impl MusicalPosition {
    pub fn format(self, mode: BarsDisplayFormat) -> String {
        match mode {
            BarsDisplayFormat::BarsBeatsTicks => {
                format!("{}.{}.{:03}", self.bar, self.beat, self.tick_in_beat)
            }
            BarsDisplayFormat::BarsBeatsSixteenths => {
                format!("{}.{}.{}", self.bar, self.beat, self.sixteenth)
            }
            BarsDisplayFormat::BarsOnly => format!("{}", self.bar),
        }
    }
}

#[derive(Clone, Debug)]
pub struct TempoMeterMap {
    ppq: u32,
    tempo_events: BTreeMap<u64, TempoEvent>,
    meter_events: BTreeMap<u64, MeterEvent>,
    tempo_anchors_sec: BTreeMap<u64, f64>,
}

impl TempoMeterMap {
    pub fn new(
        ppq: u32,
        initial_bpm_milli: u32,
        initial_signature: TimeSignature,
    ) -> Result<Self, RulerSyncError> {
        if !(24..=96_000).contains(&ppq) {
            return Err(RulerSyncError::InvalidPpq(ppq));
        }
        let _ = initial_signature.ticks_per_bar(ppq)?;
        let initial_tempo = TempoEvent::new(0, initial_bpm_milli)?;
        let initial_meter = MeterEvent {
            tick: 0,
            bar_index: 1,
            signature: initial_signature,
        };
        let mut tempo_events = BTreeMap::new();
        tempo_events.insert(0, initial_tempo);
        let mut meter_events = BTreeMap::new();
        meter_events.insert(0, initial_meter);
        let mut tempo_anchors_sec = BTreeMap::new();
        tempo_anchors_sec.insert(0, 0.0);
        Ok(Self {
            ppq,
            tempo_events,
            meter_events,
            tempo_anchors_sec,
        })
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn insert_tempo(&mut self, tick: u64, bpm_milli: u32) -> Result<(), RulerSyncError> {
        let ev = TempoEvent::new(tick, bpm_milli)?;
        self.tempo_events.insert(tick, ev);
        self.rebuild_tempo_anchors()
    }

    pub fn insert_meter(
        &mut self,
        tick: u64,
        signature: TimeSignature,
    ) -> Result<(), RulerSyncError> {
        let _ = signature.ticks_per_bar(self.ppq)?;
        self.meter_events.insert(
            tick,
            MeterEvent {
                tick,
                bar_index: 1,
                signature,
            },
        );
        self.rebuild_meter_bars()
    }

    pub fn tempo_events(&self) -> &BTreeMap<u64, TempoEvent> {
        &self.tempo_events
    }

    pub fn meter_events(&self) -> &BTreeMap<u64, MeterEvent> {
        &self.meter_events
    }

    fn rebuild_tempo_anchors(&mut self) -> Result<(), RulerSyncError> {
        if !self.tempo_events.contains_key(&0) {
            return Err(RulerSyncError::MissingInitialTempoAnchor);
        }
        let mut anchors = BTreeMap::new();
        let mut prev_tick = 0_u64;
        let mut prev_bpm = self
            .tempo_events
            .get(&0)
            .ok_or(RulerSyncError::MissingInitialTempoAnchor)?
            .bpm();
        let mut accum_sec = 0.0_f64;
        for (&tick, &ev) in &self.tempo_events {
            if tick > prev_tick {
                let delta_ticks = (tick - prev_tick) as f64;
                let sec_per_tick = 60.0 / (prev_bpm * f64::from(self.ppq));
                accum_sec += delta_ticks * sec_per_tick;
                if !accum_sec.is_finite() {
                    return Err(RulerSyncError::NonFiniteValue);
                }
            }
            anchors.insert(tick, accum_sec);
            prev_tick = tick;
            prev_bpm = ev.bpm();
        }
        self.tempo_anchors_sec = anchors;
        Ok(())
    }

    fn rebuild_meter_bars(&mut self) -> Result<(), RulerSyncError> {
        if !self.meter_events.contains_key(&0) {
            return Err(RulerSyncError::MissingInitialMeterAnchor);
        }
        let keys: Vec<u64> = self.meter_events.keys().copied().collect();
        let mut current_bar = 1_u32;
        let mut prev_tick = 0_u64;
        let mut prev_sig = self
            .meter_events
            .get(&0)
            .ok_or(RulerSyncError::MissingInitialMeterAnchor)?
            .signature;
        let mut rebuilt = BTreeMap::new();
        for key in keys {
            let ev = self
                .meter_events
                .get(&key)
                .ok_or(RulerSyncError::EmptyAnchorLookup)?;
            if key > prev_tick {
                let bar_ticks = prev_sig.ticks_per_bar(self.ppq)?;
                let elapsed = key - prev_tick;
                let full_bars = elapsed / bar_ticks;
                let add_bars =
                    u32::try_from(full_bars).map_err(|_| RulerSyncError::NumericOverflow)?;
                current_bar = current_bar
                    .checked_add(add_bars)
                    .ok_or(RulerSyncError::NumericOverflow)?;
            }
            rebuilt.insert(
                key,
                MeterEvent {
                    tick: key,
                    bar_index: current_bar,
                    signature: ev.signature,
                },
            );
            prev_tick = key;
            prev_sig = ev.signature;
        }
        self.meter_events = rebuilt;
        Ok(())
    }

    pub fn tick_to_seconds(&self, tick: u64) -> Result<f64, RulerSyncError> {
        let (&anchor_tick, &anchor_sec) = self
            .tempo_anchors_sec
            .range(..=tick)
            .next_back()
            .ok_or(RulerSyncError::MissingInitialTempoAnchor)?;
        let tempo = self
            .tempo_events
            .get(&anchor_tick)
            .ok_or(RulerSyncError::EmptyAnchorLookup)?;
        let delta_ticks = (tick - anchor_tick) as f64;
        let sec = anchor_sec + delta_ticks * (60.0 / (tempo.bpm() * f64::from(self.ppq)));
        if !sec.is_finite() {
            return Err(RulerSyncError::NonFiniteValue);
        }
        Ok(sec)
    }

    pub fn seconds_to_tick(&self, seconds: f64) -> Result<u64, RulerSyncError> {
        if !seconds.is_finite() {
            return Err(RulerSyncError::NonFiniteValue);
        }
        if seconds < 0.0 {
            return Err(RulerSyncError::NegativeTimePosition);
        }
        let mut chosen_tick = 0_u64;
        let mut chosen_sec = 0.0_f64;
        for (&tick, &sec) in &self.tempo_anchors_sec {
            if sec <= seconds {
                chosen_tick = tick;
                chosen_sec = sec;
            } else {
                break;
            }
        }
        let tempo = self
            .tempo_events
            .get(&chosen_tick)
            .ok_or(RulerSyncError::MissingInitialTempoAnchor)?;
        let ticks_per_sec = tempo.bpm() * f64::from(self.ppq) / 60.0;
        let delta_ticks = ((seconds - chosen_sec) * ticks_per_sec).round();
        if !delta_ticks.is_finite() || delta_ticks < 0.0 {
            return Err(RulerSyncError::NonFiniteValue);
        }
        let max_u64_f = u64::MAX as f64;
        if delta_ticks > max_u64_f {
            return Err(RulerSyncError::NumericOverflow);
        }
        chosen_tick
            .checked_add(delta_ticks as u64)
            .ok_or(RulerSyncError::NumericOverflow)
    }

    pub fn active_meter_at(&self, tick: u64) -> Result<MeterEvent, RulerSyncError> {
        self.meter_events
            .range(..=tick)
            .next_back()
            .map(|(_, &ev)| ev)
            .ok_or(RulerSyncError::MissingInitialMeterAnchor)
    }

    pub fn tick_to_musical_pos(&self, tick: u64) -> Result<MusicalPosition, RulerSyncError> {
        let meter = self.active_meter_at(tick)?;
        let ticks_per_beat = meter.signature.ticks_per_beat(self.ppq)?;
        let ticks_per_bar = meter.signature.ticks_per_bar(self.ppq)?;
        let offset = tick - meter.tick;
        let bars_elapsed = offset / ticks_per_bar;
        let in_bar = offset % ticks_per_bar;
        let beat_zero = in_bar / ticks_per_beat;
        let tick_in_beat_u64 = in_bar % ticks_per_beat;
        let bar_add = u32::try_from(bars_elapsed).map_err(|_| RulerSyncError::NumericOverflow)?;
        let bar = meter
            .bar_index
            .checked_add(bar_add)
            .ok_or(RulerSyncError::NumericOverflow)?;
        let beat = u16::try_from(beat_zero + 1).map_err(|_| RulerSyncError::NumericOverflow)?;
        let tick_in_beat =
            u32::try_from(tick_in_beat_u64).map_err(|_| RulerSyncError::NumericOverflow)?;
        let ticks_per_sixteenth = (self.ppq / 4).max(1);
        let sixteenth = u16::try_from((tick_in_beat / ticks_per_sixteenth) + 1)
            .map_err(|_| RulerSyncError::NumericOverflow)?;
        Ok(MusicalPosition {
            bar,
            beat,
            tick_in_beat,
            sixteenth,
        })
    }

    pub fn musical_pos_to_tick(
        &self,
        bar: u32,
        beat: u16,
        tick_in_beat: u32,
    ) -> Result<u64, RulerSyncError> {
        if bar == 0 || beat == 0 {
            return Err(RulerSyncError::EmptyAnchorLookup);
        }
        let mut chosen = self
            .meter_events
            .get(&0)
            .copied()
            .ok_or(RulerSyncError::MissingInitialMeterAnchor)?;
        for ev in self.meter_events.values() {
            if ev.bar_index <= bar {
                chosen = *ev;
            } else {
                break;
            }
        }
        let ticks_per_beat = chosen.signature.ticks_per_beat(self.ppq)?;
        let ticks_per_bar = chosen.signature.ticks_per_bar(self.ppq)?;
        let bar_offset = u64::from(bar - chosen.bar_index);
        let beat_offset = u64::from(beat - 1);
        let tick_sum = bar_offset
            .checked_mul(ticks_per_bar)
            .and_then(|v| v.checked_add(beat_offset.checked_mul(ticks_per_beat)?))
            .and_then(|v| v.checked_add(u64::from(tick_in_beat)))
            .ok_or(RulerSyncError::NumericOverflow)?;
        chosen
            .tick
            .checked_add(tick_sum)
            .ok_or(RulerSyncError::NumericOverflow)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SmpteTimecode {
    pub hours: u32,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub frame_rate: TimecodeFrameRate,
}

impl SmpteTimecode {
    pub fn validate(self) -> Result<(), RulerSyncError> {
        if self.minutes >= 60 {
            return Err(RulerSyncError::InvalidTimecodeField("minutes"));
        }
        if self.seconds >= 60 {
            return Err(RulerSyncError::InvalidTimecodeField("seconds"));
        }
        if u32::from(self.frames) >= self.frame_rate.nominal_fps() {
            return Err(RulerSyncError::InvalidTimecodeField("frames"));
        }
        if self.frame_rate.is_drop_frame()
            && self.seconds == 0
            && !self.minutes.is_multiple_of(10)
            && u64::from(self.frames) < self.frame_rate.drop_frames_per_minute()
        {
            return Err(RulerSyncError::InvalidDropFrameTimecode);
        }
        Ok(())
    }

    pub fn format_text(self) -> String {
        let sep = self.frame_rate.separator();
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

pub fn seconds_to_timecode(
    seconds: f64,
    frame_rate: TimecodeFrameRate,
    offset_seconds: f64,
) -> Result<SmpteTimecode, RulerSyncError> {
    if !seconds.is_finite() || !offset_seconds.is_finite() {
        return Err(RulerSyncError::NonFiniteValue);
    }
    let total = seconds + offset_seconds;
    if total < 0.0 {
        return Err(RulerSyncError::NegativeTimePosition);
    }
    let nominal = u64::from(frame_rate.nominal_fps());
    let total_frames_f = (total * frame_rate.exact_fps()).round();
    if !total_frames_f.is_finite() || total_frames_f < 0.0 {
        return Err(RulerSyncError::NonFiniteValue);
    }
    let mut frame_count = total_frames_f as u64;
    if frame_rate.is_drop_frame() {
        let drop_frames = frame_rate.drop_frames_per_minute();
        let frames_per_min = nominal * 60 - drop_frames;
        let frames_per_10min = nominal * 600 - drop_frames * 9;
        let d = frame_count / frames_per_10min;
        let m = frame_count % frames_per_10min;
        if m >= drop_frames {
            frame_count += drop_frames * 9 * d + drop_frames * ((m - drop_frames) / frames_per_min);
        } else {
            frame_count += drop_frames * 9 * d;
        }
    }
    let frames = (frame_count % nominal) as u8;
    let total_secs = frame_count / nominal;
    let secs = (total_secs % 60) as u8;
    let total_mins = total_secs / 60;
    let mins = (total_mins % 60) as u8;
    let hours = u32::try_from(total_mins / 60).map_err(|_| RulerSyncError::NumericOverflow)?;
    let tc = SmpteTimecode {
        hours,
        minutes: mins,
        seconds: secs,
        frames,
        frame_rate,
    };
    tc.validate()?;
    Ok(tc)
}

pub fn timecode_to_seconds(tc: SmpteTimecode, offset_seconds: f64) -> Result<f64, RulerSyncError> {
    if !offset_seconds.is_finite() {
        return Err(RulerSyncError::NonFiniteValue);
    }
    tc.validate()?;
    let nominal = u64::from(tc.frame_rate.nominal_fps());
    let total_minutes = u64::from(tc.hours) * 60 + u64::from(tc.minutes);
    let mut frame_count =
        total_minutes * 60 * nominal + u64::from(tc.seconds) * nominal + u64::from(tc.frames);
    if tc.frame_rate.is_drop_frame() {
        let drop_frames = tc.frame_rate.drop_frames_per_minute();
        let dropped = drop_frames * (total_minutes - total_minutes / 10);
        frame_count = frame_count
            .checked_sub(dropped)
            .ok_or(RulerSyncError::InvalidDropFrameTimecode)?;
    }
    let sec = (frame_count as f64) / tc.frame_rate.exact_fps() - offset_seconds;
    if !sec.is_finite() {
        return Err(RulerSyncError::NonFiniteValue);
    }
    Ok(sec)
}

#[derive(Clone, Debug)]
pub struct DualRulerConfig {
    pub layout_mode: DualRulerLayoutMode,
    pub primary_lane: RulerLaneKind,
    pub secondary_lane: RulerLaneKind,
    pub bars_format: BarsDisplayFormat,
    pub timecode_format: TimecodeDisplayFormat,
    pub frame_rate: TimecodeFrameRate,
    pub sample_rate: u32,
    pub timecode_offset_seconds: f64,
    pub ruler_height_px: u32,
    pub min_major_label_spacing_px: u32,
    pub min_minor_tick_spacing_px: u32,
    pub max_ticks_per_lane: usize,
}

impl Default for DualRulerConfig {
    fn default() -> Self {
        Self {
            layout_mode: DualRulerLayoutMode::StackedPrimaryTop,
            primary_lane: RulerLaneKind::BarsBeats,
            secondary_lane: RulerLaneKind::Timecode,
            bars_format: BarsDisplayFormat::BarsBeatsTicks,
            timecode_format: TimecodeDisplayFormat::SmpteHmsf,
            frame_rate: TimecodeFrameRate::Fps2997Drop,
            sample_rate: 48_000,
            timecode_offset_seconds: 0.0,
            ruler_height_px: 44,
            min_major_label_spacing_px: 64,
            min_minor_tick_spacing_px: 10,
            max_ticks_per_lane: 512,
        }
    }
}

impl DualRulerConfig {
    pub fn validate(&self) -> Result<(), RulerSyncError> {
        if self.sample_rate == 0 {
            return Err(RulerSyncError::InvalidSampleRate(self.sample_rate));
        }
        if !self.timecode_offset_seconds.is_finite() || self.timecode_offset_seconds < 0.0 {
            return Err(RulerSyncError::NegativeTimePosition);
        }
        if self.ruler_height_px < 16 || self.ruler_height_px > 240 {
            return Err(RulerSyncError::InvalidRulerHeight(self.ruler_height_px));
        }
        if self.min_major_label_spacing_px < 16
            || self.min_minor_tick_spacing_px < 2
            || self.min_major_label_spacing_px < self.min_minor_tick_spacing_px
        {
            return Err(RulerSyncError::InvalidSpacingConstraint);
        }
        if self.max_ticks_per_lane == 0 {
            return Err(RulerSyncError::InvalidMaxTicks);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RulerViewport {
    pub start_seconds: f64,
    pub duration_seconds: f64,
    pub width_px: f64,
}

impl RulerViewport {
    pub fn validate(self) -> Result<(), RulerSyncError> {
        if !self.start_seconds.is_finite()
            || !self.duration_seconds.is_finite()
            || !self.width_px.is_finite()
        {
            return Err(RulerSyncError::NonFiniteValue);
        }
        if self.start_seconds < 0.0 || self.duration_seconds <= 0.0 || self.width_px <= 0.0 {
            return Err(RulerSyncError::InvalidViewport);
        }
        Ok(())
    }

    pub fn end_seconds(self) -> f64 {
        self.start_seconds + self.duration_seconds
    }

    pub fn pixels_per_second(self) -> f64 {
        self.width_px / self.duration_seconds
    }

    pub fn seconds_to_x(self, seconds: f64) -> f64 {
        (seconds - self.start_seconds) * self.pixels_per_second()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RulerLaneGeometry {
    pub kind: RulerLaneKind,
    pub top_px: f64,
    pub height_px: f64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct RulerTickMark {
    pub lane: RulerLaneKind,
    pub level: TickHierarchyLevel,
    pub x_px: f64,
    pub seconds: f64,
    pub tick: u64,
    pub label: Option<String>,
    pub anchor_key: String,
}

#[derive(Clone, Debug)]
pub struct DualRulerPlan {
    pub lanes: Vec<RulerLaneGeometry>,
    pub primary_ticks: Vec<RulerTickMark>,
    pub secondary_ticks: Vec<RulerTickMark>,
    pub collision_pruned_count: usize,
    pub max_roundtrip_error_ms: f64,
    pub signature_digest: u64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct DualRulerSnapCandidate {
    pub lane: RulerLaneKind,
    pub seconds: f64,
    pub tick: u64,
    pub x_px: f64,
    pub label: String,
}

pub struct DualRulerPlanner;

impl DualRulerPlanner {
    pub fn plan(
        config: &DualRulerConfig,
        viewport: RulerViewport,
        map: &TempoMeterMap,
    ) -> Result<DualRulerPlan, RulerSyncError> {
        config.validate()?;
        viewport.validate()?;
        let lanes = compute_lane_geometry(config);
        let (mut primary_ticks, pruned_p) =
            build_lane_ticks(config.primary_lane, config, viewport, map)?;
        let (mut secondary_ticks, pruned_s) =
            if config.layout_mode == DualRulerLayoutMode::SinglePrimary {
                (Vec::new(), 0)
            } else {
                build_lane_ticks(config.secondary_lane, config, viewport, map)?
            };
        primary_ticks.sort_by(|a, b| a.x_px.total_cmp(&b.x_px));
        secondary_ticks.sort_by(|a, b| a.x_px.total_cmp(&b.x_px));
        let max_roundtrip_error_ms = compute_max_roundtrip_error_ms(viewport, map)?;
        let signature_digest = compute_plan_digest(&lanes, &primary_ticks, &secondary_ticks);
        Ok(DualRulerPlan {
            lanes,
            primary_ticks,
            secondary_ticks,
            collision_pruned_count: pruned_p + pruned_s,
            max_roundtrip_error_ms,
            signature_digest,
        })
    }

    pub fn resolve_nearest_snap(
        plan: &DualRulerPlan,
        target_x_px: f64,
        preferred_lane: Option<RulerLaneKind>,
        tolerance_px: f64,
    ) -> Option<DualRulerSnapCandidate> {
        if !target_x_px.is_finite() || !tolerance_px.is_finite() || tolerance_px < 0.0 {
            return None;
        }
        let mut best: Option<(bool, f64, DualRulerSnapCandidate)> = None;
        let iter = plan.primary_ticks.iter().chain(plan.secondary_ticks.iter());
        for mark in iter {
            let dist = (mark.x_px - target_x_px).abs();
            if dist > tolerance_px {
                continue;
            }
            let is_preferred = preferred_lane.is_none_or(|lane| lane == mark.lane);
            let candidate = DualRulerSnapCandidate {
                lane: mark.lane,
                seconds: mark.seconds,
                tick: mark.tick,
                x_px: mark.x_px,
                label: mark
                    .label
                    .clone()
                    .unwrap_or_else(|| mark.anchor_key.clone()),
            };
            let replace = match &best {
                None => true,
                Some((best_pref, best_dist, _)) => {
                    if is_preferred != *best_pref {
                        is_preferred
                    } else {
                        dist < *best_dist
                    }
                }
            };
            if replace {
                best = Some((is_preferred, dist, candidate));
            }
        }
        best.map(|(_, _, c)| c)
    }

    pub fn collect_unique_anchor_keys(plan: &DualRulerPlan) -> BTreeSet<String> {
        let mut keys = BTreeSet::new();
        for mark in plan.primary_ticks.iter().chain(plan.secondary_ticks.iter()) {
            keys.insert(mark.anchor_key.clone());
        }
        keys
    }
}

fn compute_lane_geometry(config: &DualRulerConfig) -> Vec<RulerLaneGeometry> {
    let total_h = f64::from(config.ruler_height_px);
    match config.layout_mode {
        DualRulerLayoutMode::SinglePrimary => vec![RulerLaneGeometry {
            kind: config.primary_lane,
            top_px: 0.0,
            height_px: total_h,
        }],
        DualRulerLayoutMode::StackedPrimaryTop => {
            let top_h = (total_h * 0.5).floor();
            let bot_h = total_h - top_h;
            vec![
                RulerLaneGeometry {
                    kind: config.primary_lane,
                    top_px: 0.0,
                    height_px: top_h,
                },
                RulerLaneGeometry {
                    kind: config.secondary_lane,
                    top_px: top_h,
                    height_px: bot_h,
                },
            ]
        }
        DualRulerLayoutMode::StackedSecondaryTop => {
            let top_h = (total_h * 0.5).floor();
            let bot_h = total_h - top_h;
            vec![
                RulerLaneGeometry {
                    kind: config.secondary_lane,
                    top_px: 0.0,
                    height_px: top_h,
                },
                RulerLaneGeometry {
                    kind: config.primary_lane,
                    top_px: top_h,
                    height_px: bot_h,
                },
            ]
        }
    }
}

fn build_lane_ticks(
    lane: RulerLaneKind,
    config: &DualRulerConfig,
    viewport: RulerViewport,
    map: &TempoMeterMap,
) -> Result<(Vec<RulerTickMark>, usize), RulerSyncError> {
    let raw = match lane {
        RulerLaneKind::BarsBeats => build_bars_ticks(config, viewport, map)?,
        RulerLaneKind::Timecode => build_timecode_ticks(config, viewport, map)?,
        RulerLaneKind::Seconds => build_seconds_ticks(config, viewport, map)?,
        RulerLaneKind::Samples => build_samples_ticks(config, viewport, map)?,
    };
    Ok(prune_overlapping_labels(
        raw,
        f64::from(config.min_major_label_spacing_px),
    ))
}

fn build_bars_ticks(
    config: &DualRulerConfig,
    viewport: RulerViewport,
    map: &TempoMeterMap,
) -> Result<Vec<RulerTickMark>, RulerSyncError> {
    let start_tick = map.seconds_to_tick(viewport.start_seconds)?;
    let end_tick = map.seconds_to_tick(viewport.end_seconds())?;
    let meter = map.active_meter_at(start_tick)?;
    let ticks_per_beat = meter.signature.ticks_per_beat(map.ppq())?;
    let ticks_per_bar = meter.signature.ticks_per_bar(map.ppq())?;
    let candidates = [
        ticks_per_beat / 4,
        ticks_per_beat / 2,
        ticks_per_beat,
        ticks_per_bar,
        ticks_per_bar * 2,
        ticks_per_bar * 4,
        ticks_per_bar * 8,
        ticks_per_bar * 16,
        ticks_per_bar * 32,
    ];
    let pps = viewport.pixels_per_second();
    let sample_sec = map.tick_to_seconds(start_tick.saturating_add(ticks_per_bar))?
        - map.tick_to_seconds(start_tick)?;
    let px_per_bar = sample_sec * pps;
    let min_minor = f64::from(config.min_minor_tick_spacing_px);
    let mut step = ticks_per_bar * 32;
    for cand in candidates {
        if cand == 0 {
            continue;
        }
        let ratio = (cand as f64) / (ticks_per_bar as f64);
        if ratio * px_per_bar >= min_minor {
            step = cand;
            break;
        }
    }
    let rel_start = start_tick.saturating_sub(meter.tick);
    let first_offset = (rel_start / step) * step;
    let mut cursor = meter.tick.saturating_add(first_offset);
    if cursor < start_tick {
        cursor = cursor.saturating_add(step);
    }
    let mut marks = Vec::new();
    while cursor <= end_tick && marks.len() < config.max_ticks_per_lane {
        let sec = map.tick_to_seconds(cursor)?;
        let x_px = viewport.seconds_to_x(sec);
        let pos = map.tick_to_musical_pos(cursor)?;
        let level = if cursor
            .saturating_sub(meter.tick)
            .is_multiple_of(ticks_per_bar)
        {
            TickHierarchyLevel::Major
        } else if cursor
            .saturating_sub(meter.tick)
            .is_multiple_of(ticks_per_beat)
        {
            TickHierarchyLevel::Minor
        } else {
            TickHierarchyLevel::Subdivision
        };
        let label = if level == TickHierarchyLevel::Major {
            Some(pos.format(config.bars_format))
        } else {
            None
        };
        marks.push(RulerTickMark {
            lane: RulerLaneKind::BarsBeats,
            level,
            x_px,
            seconds: sec,
            tick: cursor,
            label,
            anchor_key: format!("bar:{cursor}"),
        });
        cursor = match cursor.checked_add(step) {
            Some(next) if next > cursor => next,
            _ => break,
        };
    }
    Ok(marks)
}

fn build_timecode_ticks(
    config: &DualRulerConfig,
    viewport: RulerViewport,
    map: &TempoMeterMap,
) -> Result<Vec<RulerTickMark>, RulerSyncError> {
    let steps_sec = [
        1.0 / config.frame_rate.exact_fps(),
        0.1,
        0.5,
        1.0,
        2.0,
        5.0,
        10.0,
        15.0,
        30.0,
        60.0,
        120.0,
        300.0,
        600.0,
    ];
    let step_sec = choose_time_step(
        &steps_sec,
        viewport.pixels_per_second(),
        f64::from(config.min_major_label_spacing_px),
    );
    let first_idx = (viewport.start_seconds / step_sec).ceil() as u64;
    let mut marks = Vec::new();
    let mut idx = first_idx;
    while marks.len() < config.max_ticks_per_lane {
        let sec = (idx as f64) * step_sec;
        if sec > viewport.end_seconds() {
            break;
        }
        let tick = map.seconds_to_tick(sec)?;
        let label_text = match config.timecode_format {
            TimecodeDisplayFormat::SmpteHmsf => {
                seconds_to_timecode(sec, config.frame_rate, config.timecode_offset_seconds)?
                    .format_text()
            }
            TimecodeDisplayFormat::Milliseconds => format!("{:.0}ms", sec * 1_000.0),
            TimecodeDisplayFormat::Samples => {
                let smp = (sec * f64::from(config.sample_rate)).round() as u64;
                format!("{smp}")
            }
        };
        marks.push(RulerTickMark {
            lane: RulerLaneKind::Timecode,
            level: TickHierarchyLevel::Major,
            x_px: viewport.seconds_to_x(sec),
            seconds: sec,
            tick,
            label: Some(label_text),
            anchor_key: format!("tc:{idx}"),
        });
        idx = idx.saturating_add(1);
    }
    Ok(marks)
}

fn build_seconds_ticks(
    config: &DualRulerConfig,
    viewport: RulerViewport,
    map: &TempoMeterMap,
) -> Result<Vec<RulerTickMark>, RulerSyncError> {
    let steps = [0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 300.0];
    let step_sec = choose_time_step(
        &steps,
        viewport.pixels_per_second(),
        f64::from(config.min_major_label_spacing_px),
    );
    let first_idx = (viewport.start_seconds / step_sec).ceil() as u64;
    let mut marks = Vec::new();
    let mut idx = first_idx;
    while marks.len() < config.max_ticks_per_lane {
        let sec = (idx as f64) * step_sec;
        if sec > viewport.end_seconds() {
            break;
        }
        let tick = map.seconds_to_tick(sec)?;
        marks.push(RulerTickMark {
            lane: RulerLaneKind::Seconds,
            level: TickHierarchyLevel::Major,
            x_px: viewport.seconds_to_x(sec),
            seconds: sec,
            tick,
            label: Some(format!("{sec:.2}s")),
            anchor_key: format!("sec:{idx}"),
        });
        idx = idx.saturating_add(1);
    }
    Ok(marks)
}

fn build_samples_ticks(
    config: &DualRulerConfig,
    viewport: RulerViewport,
    map: &TempoMeterMap,
) -> Result<Vec<RulerTickMark>, RulerSyncError> {
    let sr = f64::from(config.sample_rate);
    let steps = [
        64.0,
        256.0,
        1_024.0,
        4_096.0,
        16_384.0,
        48_000.0,
        96_000.0,
        480_000.0,
        2_880_000.0,
    ];
    let px_per_sample = viewport.pixels_per_second() / sr;
    let step_smp = choose_time_step(
        &steps,
        px_per_sample,
        f64::from(config.min_major_label_spacing_px),
    );
    let start_smp = viewport.start_seconds * sr;
    let end_smp = viewport.end_seconds() * sr;
    let first_idx = (start_smp / step_smp).ceil() as u64;
    let mut marks = Vec::new();
    let mut idx = first_idx;
    while marks.len() < config.max_ticks_per_lane {
        let smp = (idx as f64) * step_smp;
        if smp > end_smp {
            break;
        }
        let sec = smp / sr;
        let tick = map.seconds_to_tick(sec)?;
        marks.push(RulerTickMark {
            lane: RulerLaneKind::Samples,
            level: TickHierarchyLevel::Major,
            x_px: viewport.seconds_to_x(sec),
            seconds: sec,
            tick,
            label: Some(format!("{}", smp.round() as u64)),
            anchor_key: format!("smp:{idx}"),
        });
        idx = idx.saturating_add(1);
    }
    Ok(marks)
}

fn choose_time_step(steps: &[f64], unit_per_px_scale: f64, min_spacing_px: f64) -> f64 {
    for &step in steps {
        if step * unit_per_px_scale >= min_spacing_px {
            return step;
        }
    }
    steps.last().copied().unwrap_or(60.0)
}

fn prune_overlapping_labels(
    mut ticks: Vec<RulerTickMark>,
    min_label_spacing_px: f64,
) -> (Vec<RulerTickMark>, usize) {
    let mut last_label_x = f64::NEG_INFINITY;
    let mut pruned = 0_usize;
    for mark in &mut ticks {
        if mark.label.is_some() {
            if mark.x_px - last_label_x < min_label_spacing_px {
                mark.label = None;
                pruned += 1;
            } else {
                last_label_x = mark.x_px;
            }
        }
    }
    (ticks, pruned)
}

fn compute_max_roundtrip_error_ms(
    viewport: RulerViewport,
    map: &TempoMeterMap,
) -> Result<f64, RulerSyncError> {
    let samples = 8_u32;
    let mut max_err = 0.0_f64;
    for i in 0..=samples {
        let ratio = f64::from(i) / f64::from(samples);
        let sec = viewport.start_seconds + viewport.duration_seconds * ratio;
        let tick = map.seconds_to_tick(sec)?;
        let back = map.tick_to_seconds(tick)?;
        let err_ms = (back - sec).abs() * 1_000.0;
        if err_ms > max_err {
            max_err = err_ms;
        }
    }
    Ok(max_err)
}

fn compute_plan_digest(
    lanes: &[RulerLaneGeometry],
    primary: &[RulerTickMark],
    secondary: &[RulerTickMark],
) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let prime = 0x0100_0000_01b3_u64;
    for lane in lanes {
        hash ^= lane.kind as u64;
        hash = hash.wrapping_mul(prime);
        hash ^= lane.height_px.to_bits();
        hash = hash.wrapping_mul(prime);
    }
    for mark in primary.iter().chain(secondary.iter()) {
        hash ^= mark.lane as u64;
        hash = hash.wrapping_mul(prime);
        hash ^= mark.tick;
        hash = hash.wrapping_mul(prime);
        hash ^= mark.x_px.to_bits();
        hash = hash.wrapping_mul(prime);
    }
    hash
}

#[cfg(test)]
mod tests;
