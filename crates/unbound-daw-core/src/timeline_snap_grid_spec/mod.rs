#[cfg(test)]
mod tests;

use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapGridError {
    InvalidPpq,
    InvalidTempo,
    InvalidSampleRate,
    InvalidTimeSignature,
    InvalidFrameRate,
    InvalidTimelineBounds,
    InvalidZoom,
    InvalidDensityThreshold,
    InvalidSelection,
    InvalidEventRange,
    InvalidAnchorIndex,
    InvalidSnapStrength,
    EventOutOfBounds,
    ArithmeticOverflow,
    InvalidTimecode,
    InvalidGridStep,
}

impl SnapGridError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidPpq => "PPQ 分辨率必须大于 0",
            Self::InvalidTempo => "BPM 速度必须为有限正数",
            Self::InvalidSampleRate => "采样率必须大于 0",
            Self::InvalidTimeSignature => "拍号分子必须大于 0 且分母必须为 2 的幂",
            Self::InvalidFrameRate => "帧率分子与分母必须大于 0",
            Self::InvalidTimelineBounds => "时间线边界上限必须大于下限",
            Self::InvalidZoom => "缩放比例必须为有限正数",
            Self::InvalidDensityThreshold => "自适应网格像素间距阈值必须为有限正数且上限不小于下限",
            Self::InvalidSelection => "多选事件列表不能为空",
            Self::InvalidEventRange => "事件结束刻度必须不小于起始刻度",
            Self::InvalidAnchorIndex => "参考锚点索引超出多选事件范围",
            Self::InvalidSnapStrength => "吸附强度必须位于 0.0 至 1.0 之间",
            Self::EventOutOfBounds => "吸附后事件超出时间线安全边界",
            Self::ArithmeticOverflow => "时间线刻度计算发生溢出",
            Self::InvalidTimecode => "时间码分或秒字段超出合法范围",
            Self::InvalidGridStep => "网格步长必须大于 0",
        }
    }
}

impl fmt::Display for SnapGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for SnapGridError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoteDenominator {
    Whole = 1,
    Half = 2,
    Quarter = 4,
    Eighth = 8,
    Sixteenth = 16,
    ThirtySecond = 32,
    SixtyFourth = 64,
    OneTwentyEighth = 128,
}

impl NoteDenominator {
    pub const ALL: [Self; 8] = [
        Self::Whole,
        Self::Half,
        Self::Quarter,
        Self::Eighth,
        Self::Sixteenth,
        Self::ThirtySecond,
        Self::SixtyFourth,
        Self::OneTwentyEighth,
    ];

    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Whole => "全音符",
            Self::Half => "二分音符",
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::ThirtySecond => "三十二分音符",
            Self::SixtyFourth => "六十四分音符",
            Self::OneTwentyEighth => "一百二十八分音符",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteModifier {
    Straight,
    Dotted,
    Triplet,
}

impl NoteModifier {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Straight => "常规",
            Self::Dotted => "附点",
            Self::Triplet => "三连音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteDivision {
    pub denominator: NoteDenominator,
    pub modifier: NoteModifier,
}

impl NoteDivision {
    pub const fn new(denominator: NoteDenominator, modifier: NoteModifier) -> Self {
        Self {
            denominator,
            modifier,
        }
    }

    pub const fn straight(denominator: NoteDenominator) -> Self {
        Self::new(denominator, NoteModifier::Straight)
    }

    pub const fn dotted(denominator: NoteDenominator) -> Self {
        Self::new(denominator, NoteModifier::Dotted)
    }

    pub const fn triplet(denominator: NoteDenominator) -> Self {
        Self::new(denominator, NoteModifier::Triplet)
    }

    pub const fn beats_ratio(self) -> (u64, u64) {
        let den = self.denominator as u64;
        match self.modifier {
            NoteModifier::Straight => (4, den),
            NoteModifier::Dotted => (6, den),
            NoteModifier::Triplet => (8, den * 3),
        }
    }

    pub fn beats_f64(self) -> f64 {
        let (num, den) = self.beats_ratio();
        num as f64 / den as f64
    }

    pub fn ticks(self, ppq: u64) -> Result<u64, SnapGridError> {
        if ppq == 0 {
            return Err(SnapGridError::InvalidPpq);
        }
        let (num, den) = self.beats_ratio();
        let numerator = (ppq as u128)
            .checked_mul(num as u128)
            .ok_or(SnapGridError::ArithmeticOverflow)?;
        let step = numerator / (den as u128);
        if step == 0 {
            return Err(SnapGridError::InvalidGridStep);
        }
        u64::try_from(step).map_err(|_| SnapGridError::ArithmeticOverflow)
    }

    pub fn standard_ladder() -> Vec<Self> {
        let mut ladder = Vec::with_capacity(NoteDenominator::ALL.len() * 3);
        for den in NoteDenominator::ALL {
            ladder.push(Self::dotted(den));
            ladder.push(Self::straight(den));
            ladder.push(Self::triplet(den));
        }
        ladder
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub const FOUR_FOUR: Self = Self {
        numerator: 4,
        denominator: 4,
    };

    pub const fn new(numerator: u16, denominator: u16) -> Self {
        Self {
            numerator,
            denominator,
        }
    }

    pub const fn validate(self) -> Result<(), SnapGridError> {
        if self.numerator == 0 || self.denominator == 0 || !self.denominator.is_power_of_two() {
            return Err(SnapGridError::InvalidTimeSignature);
        }
        Ok(())
    }

    pub fn ticks_per_beat(self, ppq: u64) -> Result<u64, SnapGridError> {
        self.validate()?;
        if ppq == 0 {
            return Err(SnapGridError::InvalidPpq);
        }
        let step = (ppq as u128)
            .checked_mul(4)
            .ok_or(SnapGridError::ArithmeticOverflow)?
            / (self.denominator as u128);
        if step == 0 {
            return Err(SnapGridError::InvalidGridStep);
        }
        u64::try_from(step).map_err(|_| SnapGridError::ArithmeticOverflow)
    }

    pub fn ticks_per_bar(self, ppq: u64) -> Result<u64, SnapGridError> {
        let beat = self.ticks_per_beat(ppq)?;
        beat.checked_mul(self.numerator as u64)
            .ok_or(SnapGridError::ArithmeticOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRate {
    pub numerator: u32,
    pub denominator: u32,
    pub drop_frame: bool,
}

impl FrameRate {
    pub const FPS_23_976: Self = Self {
        numerator: 24000,
        denominator: 1001,
        drop_frame: false,
    };
    pub const FPS_24: Self = Self {
        numerator: 24,
        denominator: 1,
        drop_frame: false,
    };
    pub const FPS_25: Self = Self {
        numerator: 25,
        denominator: 1,
        drop_frame: false,
    };
    pub const FPS_29_97_NDF: Self = Self {
        numerator: 30000,
        denominator: 1001,
        drop_frame: false,
    };
    pub const FPS_29_97_DF: Self = Self {
        numerator: 30000,
        denominator: 1001,
        drop_frame: true,
    };
    pub const FPS_30: Self = Self {
        numerator: 30,
        denominator: 1,
        drop_frame: false,
    };
    pub const FPS_50: Self = Self {
        numerator: 50,
        denominator: 1,
        drop_frame: false,
    };
    pub const FPS_59_94: Self = Self {
        numerator: 60000,
        denominator: 1001,
        drop_frame: false,
    };
    pub const FPS_60: Self = Self {
        numerator: 60,
        denominator: 1,
        drop_frame: false,
    };

    pub const fn validate(self) -> Result<(), SnapGridError> {
        if self.numerator == 0 || self.denominator == 0 {
            return Err(SnapGridError::InvalidFrameRate);
        }
        Ok(())
    }

    pub fn as_f64(self) -> Result<f64, SnapGridError> {
        self.validate()?;
        Ok(self.numerator as f64 / self.denominator as f64)
    }

    pub fn nominal_fps(self) -> Result<u32, SnapGridError> {
        self.validate()?;
        let rounded = self.as_f64()?.round();
        if !rounded.is_finite() || rounded < 1.0 {
            return Err(SnapGridError::InvalidFrameRate);
        }
        Ok(rounded as u32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapMode {
    Off,
    Musical(NoteDivision),
    Bar(TimeSignature),
    Beat(TimeSignature),
    TimecodeMs(u64),
    Frame(FrameRate),
    Samples(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapAnchorMode {
    Absolute,
    Relative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapRounding {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryPolicy {
    Reject,
    ClampDelta,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineConfig {
    pub ppq: u64,
    pub bpm: f64,
    pub sample_rate: u32,
    pub time_signature: TimeSignature,
    pub min_tick: u64,
    pub max_tick: u64,
}

impl TimelineConfig {
    pub fn validate(&self) -> Result<(), SnapGridError> {
        if self.ppq == 0 {
            return Err(SnapGridError::InvalidPpq);
        }
        if !self.bpm.is_finite() || self.bpm <= 0.0 {
            return Err(SnapGridError::InvalidTempo);
        }
        if self.sample_rate == 0 {
            return Err(SnapGridError::InvalidSampleRate);
        }
        self.time_signature.validate()?;
        if self.max_tick <= self.min_tick {
            return Err(SnapGridError::InvalidTimelineBounds);
        }
        Ok(())
    }

    pub fn ticks_per_second(&self) -> Result<f64, SnapGridError> {
        self.validate()?;
        let tps = (self.ppq as f64) * (self.bpm / 60.0);
        if !tps.is_finite() || tps <= 0.0 {
            return Err(SnapGridError::ArithmeticOverflow);
        }
        Ok(tps)
    }

    pub fn grid_step_ticks(&self, mode: SnapMode) -> Result<Option<u64>, SnapGridError> {
        self.validate()?;
        match mode {
            SnapMode::Off => Ok(None),
            SnapMode::Musical(division) => Ok(Some(division.ticks(self.ppq)?)),
            SnapMode::Bar(sig) => Ok(Some(sig.ticks_per_bar(self.ppq)?)),
            SnapMode::Beat(sig) => Ok(Some(sig.ticks_per_beat(self.ppq)?)),
            SnapMode::TimecodeMs(ms) => {
                if ms == 0 {
                    return Err(SnapGridError::InvalidGridStep);
                }
                let raw = self.ticks_per_second()? * (ms as f64 / 1000.0);
                f64_to_positive_u64(raw).map(Some)
            }
            SnapMode::Frame(fps) => {
                let rate = fps.as_f64()?;
                let raw = self.ticks_per_second()? / rate;
                f64_to_positive_u64(raw).map(Some)
            }
            SnapMode::Samples(samples) => {
                if samples == 0 {
                    return Err(SnapGridError::InvalidGridStep);
                }
                let seconds = samples as f64 / self.sample_rate as f64;
                let raw = self.ticks_per_second()? * seconds;
                f64_to_positive_u64(raw).map(Some)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapOptions {
    pub mode: SnapMode,
    pub anchor_mode: SnapAnchorMode,
    pub rounding: SnapRounding,
    pub strength: f64,
    pub boundary_policy: BoundaryPolicy,
}

impl SnapOptions {
    pub fn validate(&self) -> Result<(), SnapGridError> {
        if !self.strength.is_finite() || !(0.0..=1.0).contains(&self.strength) {
            return Err(SnapGridError::InvalidSnapStrength);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineEvent {
    pub id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TimelineEvent {
    pub const fn new(id: u64, start_tick: u64, end_tick: u64) -> Self {
        Self {
            id,
            start_tick,
            end_tick,
        }
    }

    pub const fn validate(self) -> Result<(), SnapGridError> {
        if self.end_tick < self.start_tick {
            return Err(SnapGridError::InvalidEventRange);
        }
        Ok(())
    }

    pub const fn duration(self) -> Result<u64, SnapGridError> {
        match self.validate() {
            Ok(()) => Ok(self.end_tick - self.start_tick),
            Err(err) => Err(err),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapResult {
    pub target_tick: u64,
    pub delta_ticks: i128,
    pub snapped_grid_tick: u64,
    pub preserved_offset_ticks: i128,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionSnapResult {
    pub events: Vec<TimelineEvent>,
    pub applied_delta_ticks: i128,
    pub clamped: bool,
    pub anchor_result: SnapResult,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoomDensityConfig {
    pub pixels_per_tick: f64,
    pub min_spacing_px: f64,
    pub max_spacing_px: f64,
}

impl ZoomDensityConfig {
    pub fn validate(&self) -> Result<(), SnapGridError> {
        if !self.pixels_per_tick.is_finite() || self.pixels_per_tick <= 0.0 {
            return Err(SnapGridError::InvalidZoom);
        }
        if !self.min_spacing_px.is_finite()
            || !self.max_spacing_px.is_finite()
            || self.min_spacing_px <= 0.0
            || self.max_spacing_px < self.min_spacing_px
        {
            return Err(SnapGridError::InvalidDensityThreshold);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaptiveGridChoice {
    pub mode: SnapMode,
    pub step_ticks: u64,
    pub spacing_px: f64,
    pub used_fallback: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timecode {
    pub hours: u32,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u32,
}

impl Timecode {
    pub const fn new(hours: u32, minutes: u8, seconds: u8, frames: u32) -> Self {
        Self {
            hours,
            minutes,
            seconds,
            frames,
        }
    }

    pub fn validate(self, frame_rate: FrameRate) -> Result<(), SnapGridError> {
        let nominal = frame_rate.nominal_fps()?;
        if self.minutes >= 60 || self.seconds >= 60 || self.frames >= nominal {
            return Err(SnapGridError::InvalidTimecode);
        }
        Ok(())
    }
}

fn f64_to_positive_u64(value: f64) -> Result<u64, SnapGridError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(SnapGridError::InvalidGridStep);
    }
    let rounded = value.round();
    if rounded < 1.0 {
        return Err(SnapGridError::InvalidGridStep);
    }
    if rounded > u64::MAX as f64 {
        return Err(SnapGridError::ArithmeticOverflow);
    }
    Ok(rounded as u64)
}

fn round_div_i128(value: i128, step: i128, rounding: SnapRounding) -> Result<i128, SnapGridError> {
    if step <= 0 {
        return Err(SnapGridError::InvalidGridStep);
    }
    let q = value.div_euclid(step);
    let r = value.rem_euclid(step);
    let chosen_q = match rounding {
        SnapRounding::Floor => q,
        SnapRounding::Ceil => {
            if r == 0 {
                q
            } else {
                q.checked_add(1).ok_or(SnapGridError::ArithmeticOverflow)?
            }
        }
        SnapRounding::Nearest => {
            if r.saturating_mul(2) >= step {
                q.checked_add(1).ok_or(SnapGridError::ArithmeticOverflow)?
            } else {
                q
            }
        }
    };
    chosen_q
        .checked_mul(step)
        .ok_or(SnapGridError::ArithmeticOverflow)
}

fn blend_tick(candidate: i128, snapped: i128, strength: f64) -> Result<i128, SnapGridError> {
    if strength == 1.0 {
        return Ok(snapped);
    }
    if strength == 0.0 {
        return Ok(candidate);
    }
    let diff = snapped
        .checked_sub(candidate)
        .ok_or(SnapGridError::ArithmeticOverflow)?;
    let scaled = (diff as f64 * strength).round();
    if !scaled.is_finite() {
        return Err(SnapGridError::ArithmeticOverflow);
    }
    candidate
        .checked_add(scaled as i128)
        .ok_or(SnapGridError::ArithmeticOverflow)
}

fn apply_single_bounds(
    tick: i128,
    min_tick: u64,
    max_tick: u64,
    policy: BoundaryPolicy,
) -> Result<(u64, bool), SnapGridError> {
    let min_i = min_tick as i128;
    let max_i = max_tick as i128;
    if tick < min_i {
        return match policy {
            BoundaryPolicy::Reject => Err(SnapGridError::EventOutOfBounds),
            BoundaryPolicy::ClampDelta => Ok((min_tick, true)),
        };
    }
    if tick > max_i {
        return match policy {
            BoundaryPolicy::Reject => Err(SnapGridError::EventOutOfBounds),
            BoundaryPolicy::ClampDelta => Ok((max_tick, true)),
        };
    }
    Ok((tick as u64, false))
}

pub fn snap_tick(
    config: &TimelineConfig,
    options: &SnapOptions,
    original_tick: u64,
    candidate_tick: u64,
) -> Result<SnapResult, SnapGridError> {
    config.validate()?;
    options.validate()?;

    let min_i = config.min_tick as i128;
    let orig_i = original_tick as i128;
    let cand_i = candidate_tick as i128;

    let Some(step) = config.grid_step_ticks(options.mode)? else {
        let (target, clamped) = apply_single_bounds(
            cand_i,
            config.min_tick,
            config.max_tick,
            options.boundary_policy,
        )?;
        let delta = target as i128 - orig_i;
        return Ok(SnapResult {
            target_tick: target,
            delta_ticks: delta,
            snapped_grid_tick: target,
            preserved_offset_ticks: 0,
            clamped,
        });
    };

    let step_i = step as i128;
    let (raw_snapped, snapped_grid, preserved_offset) = match options.anchor_mode {
        SnapAnchorMode::Absolute => {
            let relative_cand = cand_i
                .checked_sub(min_i)
                .ok_or(SnapGridError::ArithmeticOverflow)?;
            let snapped_rel = round_div_i128(relative_cand, step_i, options.rounding)?;
            let grid_tick = min_i
                .checked_add(snapped_rel)
                .ok_or(SnapGridError::ArithmeticOverflow)?;
            (grid_tick, grid_tick, 0)
        }
        SnapAnchorMode::Relative => {
            let orig_rel = orig_i
                .checked_sub(min_i)
                .ok_or(SnapGridError::ArithmeticOverflow)?;
            let phase = orig_rel.rem_euclid(step_i);
            let raw_delta = cand_i
                .checked_sub(orig_i)
                .ok_or(SnapGridError::ArithmeticOverflow)?;
            let snapped_delta = round_div_i128(raw_delta, step_i, options.rounding)?;
            let target_rel = orig_i
                .checked_add(snapped_delta)
                .ok_or(SnapGridError::ArithmeticOverflow)?;
            let base_grid = target_rel
                .checked_sub(phase)
                .ok_or(SnapGridError::ArithmeticOverflow)?;
            (target_rel, base_grid, phase)
        }
    };

    let blended = blend_tick(cand_i, raw_snapped, options.strength)?;
    let (target_tick, clamped) = apply_single_bounds(
        blended,
        config.min_tick,
        config.max_tick,
        options.boundary_policy,
    )?;
    let (snapped_grid_u64, _) = apply_single_bounds(
        snapped_grid,
        config.min_tick,
        config.max_tick,
        BoundaryPolicy::ClampDelta,
    )?;
    let delta_ticks = target_tick as i128 - orig_i;

    Ok(SnapResult {
        target_tick,
        delta_ticks,
        snapped_grid_tick: snapped_grid_u64,
        preserved_offset_ticks: preserved_offset,
        clamped,
    })
}

pub fn snap_selection(
    config: &TimelineConfig,
    options: &SnapOptions,
    events: &[TimelineEvent],
    anchor_index: usize,
    candidate_anchor_tick: u64,
) -> Result<SelectionSnapResult, SnapGridError> {
    config.validate()?;
    options.validate()?;
    if events.is_empty() {
        return Err(SnapGridError::InvalidSelection);
    }
    if anchor_index >= events.len() {
        return Err(SnapGridError::InvalidAnchorIndex);
    }

    let mut min_start = u64::MAX;
    let mut max_end = u64::MIN;
    for ev in events {
        ev.validate()?;
        if ev.start_tick < min_start {
            min_start = ev.start_tick;
        }
        if ev.end_tick > max_end {
            max_end = ev.end_tick;
        }
    }

    let anchor_event = events[anchor_index];
    let anchor_result = snap_tick(
        config,
        options,
        anchor_event.start_tick,
        candidate_anchor_tick,
    )?;

    let min_allowed_delta = config.min_tick as i128 - min_start as i128;
    let max_allowed_delta = config.max_tick as i128 - max_end as i128;
    if min_allowed_delta > max_allowed_delta {
        return Err(SnapGridError::EventOutOfBounds);
    }

    let mut applied_delta = anchor_result.delta_ticks;
    let mut clamped = anchor_result.clamped;
    if applied_delta < min_allowed_delta || applied_delta > max_allowed_delta {
        match options.boundary_policy {
            BoundaryPolicy::Reject => return Err(SnapGridError::EventOutOfBounds),
            BoundaryPolicy::ClampDelta => {
                applied_delta = applied_delta.clamp(min_allowed_delta, max_allowed_delta);
                clamped = true;
            }
        }
    }

    let mut out = Vec::with_capacity(events.len());
    for ev in events {
        let new_start = (ev.start_tick as i128)
            .checked_add(applied_delta)
            .ok_or(SnapGridError::ArithmeticOverflow)?;
        let new_end = (ev.end_tick as i128)
            .checked_add(applied_delta)
            .ok_or(SnapGridError::ArithmeticOverflow)?;
        let start_u64 = u64::try_from(new_start).map_err(|_| SnapGridError::EventOutOfBounds)?;
        let end_u64 = u64::try_from(new_end).map_err(|_| SnapGridError::EventOutOfBounds)?;
        out.push(TimelineEvent::new(ev.id, start_u64, end_u64));
    }

    Ok(SelectionSnapResult {
        events: out,
        applied_delta_ticks: applied_delta,
        clamped,
        anchor_result,
    })
}

pub fn select_adaptive_musical_grid(
    config: &TimelineConfig,
    zoom: &ZoomDensityConfig,
    candidates: &[NoteDivision],
) -> Result<AdaptiveGridChoice, SnapGridError> {
    config.validate()?;
    zoom.validate()?;
    if candidates.is_empty() {
        return Err(SnapGridError::InvalidGridStep);
    }

    let mut sorted = Vec::with_capacity(candidates.len());
    for &div in candidates {
        if let Ok(step) = div.ticks(config.ppq) {
            let spacing_px = step as f64 * zoom.pixels_per_tick;
            sorted.push((div, step, spacing_px));
        }
    }
    if sorted.is_empty() {
        return Err(SnapGridError::InvalidGridStep);
    }
    sorted.sort_by_key(|item| item.1);

    if let Some(&(div, step, spacing)) = sorted
        .iter()
        .find(|&&(_, _, spacing)| spacing >= zoom.min_spacing_px && spacing <= zoom.max_spacing_px)
    {
        return Ok(AdaptiveGridChoice {
            mode: SnapMode::Musical(div),
            step_ticks: step,
            spacing_px: spacing,
            used_fallback: false,
        });
    }

    if let Some(&(div, step, spacing)) = sorted
        .iter()
        .find(|&&(_, _, spacing)| spacing >= zoom.min_spacing_px)
    {
        return Ok(AdaptiveGridChoice {
            mode: SnapMode::Musical(div),
            step_ticks: step,
            spacing_px: spacing,
            used_fallback: true,
        });
    }

    let &(div, step, spacing) = &sorted[sorted.len() - 1];
    Ok(AdaptiveGridChoice {
        mode: SnapMode::Musical(div),
        step_ticks: step,
        spacing_px: spacing,
        used_fallback: true,
    })
}

pub fn select_adaptive_timecode_grid(
    config: &TimelineConfig,
    zoom: &ZoomDensityConfig,
    candidate_ms: &[u64],
) -> Result<AdaptiveGridChoice, SnapGridError> {
    config.validate()?;
    zoom.validate()?;
    if candidate_ms.is_empty() {
        return Err(SnapGridError::InvalidGridStep);
    }

    let mut sorted = Vec::with_capacity(candidate_ms.len());
    for &ms in candidate_ms {
        if let Some(step) = config.grid_step_ticks(SnapMode::TimecodeMs(ms))? {
            let spacing_px = step as f64 * zoom.pixels_per_tick;
            sorted.push((ms, step, spacing_px));
        }
    }
    sorted.sort_by_key(|item| item.1);

    if let Some(&(ms, step, spacing)) = sorted
        .iter()
        .find(|&&(_, _, spacing)| spacing >= zoom.min_spacing_px && spacing <= zoom.max_spacing_px)
    {
        return Ok(AdaptiveGridChoice {
            mode: SnapMode::TimecodeMs(ms),
            step_ticks: step,
            spacing_px: spacing,
            used_fallback: false,
        });
    }

    if let Some(&(ms, step, spacing)) = sorted
        .iter()
        .find(|&&(_, _, spacing)| spacing >= zoom.min_spacing_px)
    {
        return Ok(AdaptiveGridChoice {
            mode: SnapMode::TimecodeMs(ms),
            step_ticks: step,
            spacing_px: spacing,
            used_fallback: true,
        });
    }

    let &(ms, step, spacing) = &sorted[sorted.len() - 1];
    Ok(AdaptiveGridChoice {
        mode: SnapMode::TimecodeMs(ms),
        step_ticks: step,
        spacing_px: spacing,
        used_fallback: true,
    })
}

pub fn ticks_to_timecode(
    config: &TimelineConfig,
    tick: u64,
    frame_rate: FrameRate,
) -> Result<Timecode, SnapGridError> {
    let tps = config.ticks_per_second()?;
    let fps = frame_rate.as_f64()?;
    let nominal = frame_rate.nominal_fps()? as u64;
    let total_frames = ((tick as f64 / tps) * fps).round();
    if !total_frames.is_finite() || total_frames < 0.0 {
        return Err(SnapGridError::ArithmeticOverflow);
    }
    let total = total_frames as u64;
    let frames = (total % nominal) as u32;
    let total_seconds = total / nominal;
    let seconds = (total_seconds % 60) as u8;
    let total_minutes = total_seconds / 60;
    let minutes = (total_minutes % 60) as u8;
    let hours = u32::try_from(total_minutes / 60).map_err(|_| SnapGridError::ArithmeticOverflow)?;
    Ok(Timecode::new(hours, minutes, seconds, frames))
}

pub fn timecode_to_ticks(
    config: &TimelineConfig,
    tc: Timecode,
    frame_rate: FrameRate,
) -> Result<u64, SnapGridError> {
    tc.validate(frame_rate)?;
    let tps = config.ticks_per_second()?;
    let fps = frame_rate.as_f64()?;
    let nominal = frame_rate.nominal_fps()? as u64;
    let total_seconds = (tc.hours as u64)
        .checked_mul(3600)
        .and_then(|v| v.checked_add((tc.minutes as u64) * 60))
        .and_then(|v| v.checked_add(tc.seconds as u64))
        .ok_or(SnapGridError::ArithmeticOverflow)?;
    let total_frames = total_seconds
        .checked_mul(nominal)
        .and_then(|v| v.checked_add(tc.frames as u64))
        .ok_or(SnapGridError::ArithmeticOverflow)?;
    let raw_ticks = (total_frames as f64 / fps) * tps;
    if !raw_ticks.is_finite() || raw_ticks < 0.0 || raw_ticks > u64::MAX as f64 {
        return Err(SnapGridError::ArithmeticOverflow);
    }
    Ok(raw_ticks.round() as u64)
}
