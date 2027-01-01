use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 9600;
const MIN_SWING_PERCENT: f64 = 50.0;
const MAX_SWING_PERCENT: f64 = 75.0;
const TRIPLET_SWING_PERCENT: f64 = 200.0 / 3.0;
const MAX_TIME_SIG_NUMERATOR: u8 = 32;
const MAX_TIME_SIG_DENOMINATOR: u8 = 32;
const MIN_ALLOWED_DURATION: u64 = 1;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const EPSILON: f64 = 1e-9;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum QuantizeSpecError {
    InvalidPpq(u32),
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidSwingPercent(f64),
    InvalidStrength(f64),
    InvalidDurationStrength(f64),
    InvalidNoteChannel {
        note_id: u64,
        channel: u8,
    },
    InvalidNotePitch {
        note_id: u64,
        pitch: u8,
    },
    InvalidNoteVelocity {
        note_id: u64,
        velocity: u8,
    },
    ZeroNoteDuration {
        note_id: u64,
    },
    NoteTickOverflow {
        note_id: u64,
    },
    BarBoundaryViolation {
        note_id: u64,
        tick: u64,
        bar_start: u64,
        bar_end: u64,
    },
    DuplicateNoteId(u64),
    NonFiniteValue {
        field: &'static str,
    },
    InvalidMinDurationTicks(u64),
    EmptyNoteBatch,
}

impl QuantizeSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPpq(ppq) => {
                format!("无效的每四分音符脉冲数：{ppq}，允许范围为 {MIN_PPQ} 到 {MAX_PPQ}")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                format!(
                    "无效的拍号：{numerator}/{denominator}，分子须在 1 到 {MAX_TIME_SIG_NUMERATOR} 之间且分母须为 1 到 {MAX_TIME_SIG_DENOMINATOR} 之间的 2 的幂"
                )
            }
            Self::InvalidSwingPercent(percent) => {
                format!(
                    "无效的摇摆百分比：{percent:.2}%，允许范围为 {MIN_SWING_PERCENT:.1}% 到 {MAX_SWING_PERCENT:.1}%"
                )
            }
            Self::InvalidStrength(strength) => {
                format!("无效的起始点量化强度：{strength:.4}，允许范围为 0.0 到 1.0")
            }
            Self::InvalidDurationStrength(strength) => {
                format!("无效的时值量化强度：{strength:.4}，允许范围为 0.0 到 1.0")
            }
            Self::InvalidNoteChannel { note_id, channel } => {
                format!(
                    "音符 {note_id} 的通道号 {channel} 超出范围，允许值为 0 到 {MAX_MIDI_CHANNEL}"
                )
            }
            Self::InvalidNotePitch { note_id, pitch } => {
                format!("音符 {note_id} 的音高 {pitch} 超出范围，允许值为 0 到 {MAX_MIDI_PITCH}")
            }
            Self::InvalidNoteVelocity { note_id, velocity } => {
                format!(
                    "音符 {note_id} 的力度 {velocity} 超出范围，允许值为 0 到 {MAX_MIDI_VELOCITY}"
                )
            }
            Self::ZeroNoteDuration { note_id } => {
                format!("音符 {note_id} 的时值不能为 0 脉冲")
            }
            Self::NoteTickOverflow { note_id } => {
                format!("音符 {note_id} 的起始或结束脉冲发生算术溢出")
            }
            Self::BarBoundaryViolation {
                note_id,
                tick,
                bar_start,
                bar_end,
            } => {
                format!("音符 {note_id} 位置 {tick} 超出小节边界 [{bar_start}, {bar_end}]")
            }
            Self::DuplicateNoteId(note_id) => {
                format!("检测到重复的音符编号：{note_id}")
            }
            Self::NonFiniteValue { field } => {
                format!("字段 {field} 包含非有限数值（NaN 或无穷大）")
            }
            Self::InvalidMinDurationTicks(min_ticks) => {
                format!("无效的最短音符时值：{min_ticks}，必须至少为 {MIN_ALLOWED_DURATION} 脉冲")
            }
            Self::EmptyNoteBatch => String::from("音符批次为空，无法执行量化"),
        }
    }
}

impl fmt::Display for QuantizeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for QuantizeSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GridDivision {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    QuarterTriplet,
    EighthTriplet,
    SixteenthTriplet,
    ThirtySecondTriplet,
}

impl GridDivision {
    pub fn is_triplet(self) -> bool {
        matches!(
            self,
            Self::QuarterTriplet
                | Self::EighthTriplet
                | Self::SixteenthTriplet
                | Self::ThirtySecondTriplet
        )
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Quarter => 1,
            Self::Eighth => 2,
            Self::Sixteenth => 3,
            Self::ThirtySecond => 4,
            Self::QuarterTriplet => 5,
            Self::EighthTriplet => 6,
            Self::SixteenthTriplet => 7,
            Self::ThirtySecondTriplet => 8,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::ThirtySecond => "三十二分音符",
            Self::QuarterTriplet => "四分三连音",
            Self::EighthTriplet => "八分三连音",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecondTriplet => "三十二分三连音",
        }
    }

    pub fn ticks_per_step(self, ppq: u32) -> Result<f64, QuantizeSpecError> {
        validate_ppq(ppq)?;
        let q = f64::from(ppq);
        let ticks = match self {
            Self::Quarter => q,
            Self::Eighth => q / 2.0,
            Self::Sixteenth => q / 4.0,
            Self::ThirtySecond => q / 8.0,
            Self::QuarterTriplet => q * 2.0 / 3.0,
            Self::EighthTriplet => q / 3.0,
            Self::SixteenthTriplet => q / 6.0,
            Self::ThirtySecondTriplet => q / 12.0,
        };
        Ok(ticks)
    }

    pub fn supports_pair_swing(self) -> bool {
        !self.is_triplet()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurationAlignPolicy {
    PreserveLength,
    AlignEndToGrid,
    SnapLengthToGrid,
    QuantizeStartAndEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarBoundaryPolicy {
    ClampToBar,
    PreserveAcrossBars,
    RejectOutsideBar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapResolution {
    AllowOverlap,
    TrimToNextSamePitch,
    ShortenToMinimum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, QuantizeSpecError> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate()?;
        Ok(sig)
    }

    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn validate(&self) -> Result<(), QuantizeSpecError> {
        let num_ok = self.numerator >= 1 && self.numerator <= MAX_TIME_SIG_NUMERATOR;
        let den_ok = self.denominator >= 1
            && self.denominator <= MAX_TIME_SIG_DENOMINATOR
            && self.denominator.is_power_of_two();
        if !num_ok || !den_ok {
            return Err(QuantizeSpecError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn bar_ticks(&self, ppq: u32) -> Result<u64, QuantizeSpecError> {
        validate_ppq(ppq)?;
        self.validate()?;
        let numerator_ticks = u64::from(ppq) * 4 * u64::from(self.numerator);
        Ok((numerator_ticks / u64::from(self.denominator)).max(MIN_ALLOWED_DURATION))
    }

    pub fn bar_range_for_tick(
        &self,
        tick: u64,
        ppq: u32,
    ) -> Result<(u64, u64, u64), QuantizeSpecError> {
        let bar_len = self.bar_ticks(ppq)?;
        let bar_index = tick / bar_len;
        let bar_start = bar_index.saturating_mul(bar_len);
        let bar_end = bar_start.saturating_add(bar_len);
        Ok((bar_index, bar_start, bar_end))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwingMapping {
    pub swing_percent: f64,
    pub apply_to_triplet: bool,
}

impl SwingMapping {
    pub fn new(swing_percent: f64, apply_to_triplet: bool) -> Result<Self, QuantizeSpecError> {
        validate_swing_percent(swing_percent)?;
        Ok(Self {
            swing_percent,
            apply_to_triplet,
        })
    }

    pub fn straight() -> Self {
        Self {
            swing_percent: MIN_SWING_PERCENT,
            apply_to_triplet: false,
        }
    }

    pub fn triplet_feel() -> Self {
        Self {
            swing_percent: TRIPLET_SWING_PERCENT,
            apply_to_triplet: false,
        }
    }

    pub fn offset_ratio(&self) -> Result<f64, QuantizeSpecError> {
        swing_percent_to_offset_ratio(self.swing_percent)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizeConfig {
    pub ppq: u32,
    pub time_signature: TimeSignature,
    pub division: GridDivision,
    pub swing_percent: f64,
    pub start_strength: f64,
    pub duration_strength: f64,
    pub duration_policy: DurationAlignPolicy,
    pub bar_policy: BarBoundaryPolicy,
    pub overlap_resolution: OverlapResolution,
    pub min_duration_ticks: u64,
    pub max_pull_distance_ticks: Option<u64>,
}

impl QuantizeConfig {
    pub fn straight(ppq: u32, division: GridDivision) -> Result<Self, QuantizeSpecError> {
        let cfg = Self {
            ppq,
            time_signature: TimeSignature::four_four(),
            division,
            swing_percent: MIN_SWING_PERCENT,
            start_strength: 1.0,
            duration_strength: 1.0,
            duration_policy: DurationAlignPolicy::PreserveLength,
            bar_policy: BarBoundaryPolicy::ClampToBar,
            overlap_resolution: OverlapResolution::AllowOverlap,
            min_duration_ticks: MIN_ALLOWED_DURATION,
            max_pull_distance_ticks: None,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn triplet_swing(ppq: u32, division: GridDivision) -> Result<Self, QuantizeSpecError> {
        let cfg = Self {
            ppq,
            time_signature: TimeSignature::four_four(),
            division,
            swing_percent: TRIPLET_SWING_PERCENT,
            start_strength: 1.0,
            duration_strength: 1.0,
            duration_policy: DurationAlignPolicy::PreserveLength,
            bar_policy: BarBoundaryPolicy::ClampToBar,
            overlap_resolution: OverlapResolution::AllowOverlap,
            min_duration_ticks: MIN_ALLOWED_DURATION,
            max_pull_distance_ticks: None,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), QuantizeSpecError> {
        validate_ppq(self.ppq)?;
        self.time_signature.validate()?;
        validate_swing_percent(self.swing_percent)?;
        validate_unit_interval(self.start_strength, "start_strength", false)?;
        validate_unit_interval(self.duration_strength, "duration_strength", true)?;
        if self.min_duration_ticks < MIN_ALLOWED_DURATION {
            return Err(QuantizeSpecError::InvalidMinDurationTicks(
                self.min_duration_ticks,
            ));
        }
        Ok(())
    }

    pub fn effective_swing_percent(&self) -> f64 {
        if self.division.supports_pair_swing() {
            self.swing_percent
        } else {
            MIN_SWING_PERCENT
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

impl MidiNoteEvent {
    pub fn validate(&self) -> Result<(), QuantizeSpecError> {
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(QuantizeSpecError::InvalidNoteChannel {
                note_id: self.id,
                channel: self.channel,
            });
        }
        if self.pitch > MAX_MIDI_PITCH {
            return Err(QuantizeSpecError::InvalidNotePitch {
                note_id: self.id,
                pitch: self.pitch,
            });
        }
        if self.velocity > MAX_MIDI_VELOCITY {
            return Err(QuantizeSpecError::InvalidNoteVelocity {
                note_id: self.id,
                velocity: self.velocity,
            });
        }
        if self.duration_ticks == 0 {
            return Err(QuantizeSpecError::ZeroNoteDuration { note_id: self.id });
        }
        let _ = self.end_tick()?;
        Ok(())
    }

    pub fn end_tick(&self) -> Result<u64, QuantizeSpecError> {
        self.start_tick
            .checked_add(self.duration_ticks)
            .ok_or(QuantizeSpecError::NoteTickOverflow { note_id: self.id })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizedNoteResult {
    pub id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub original_start: u64,
    pub original_duration: u64,
    pub target_grid_tick: f64,
    pub quantized_start: u64,
    pub quantized_duration: u64,
    pub start_delta_ticks: i64,
    pub duration_delta_ticks: i64,
    pub bar_index: u64,
    pub bar_clamped: bool,
    pub overlap_trimmed: bool,
    pub skipped_by_range: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizeBatchReport {
    pub results: Vec<QuantizedNoteResult>,
    pub total_notes: usize,
    pub moved_notes: usize,
    pub bar_clamped_notes: usize,
    pub overlap_trimmed_notes: usize,
    pub skipped_notes: usize,
    pub max_abs_shift_ticks: u64,
    pub mean_abs_shift_ticks: f64,
    pub digest_fnv1a64: u64,
}

pub fn validate_ppq(ppq: u32) -> Result<(), QuantizeSpecError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(QuantizeSpecError::InvalidPpq(ppq));
    }
    Ok(())
}

pub fn validate_swing_percent(swing_percent: f64) -> Result<(), QuantizeSpecError> {
    if !swing_percent.is_finite() {
        return Err(QuantizeSpecError::NonFiniteValue {
            field: "swing_percent",
        });
    }
    if swing_percent < MIN_SWING_PERCENT - EPSILON || swing_percent > MAX_SWING_PERCENT + EPSILON {
        return Err(QuantizeSpecError::InvalidSwingPercent(swing_percent));
    }
    Ok(())
}

fn validate_unit_interval(
    value: f64,
    field: &'static str,
    is_duration: bool,
) -> Result<(), QuantizeSpecError> {
    if !value.is_finite() {
        return Err(QuantizeSpecError::NonFiniteValue { field });
    }
    if !(0.0..=1.0).contains(&value) {
        if is_duration {
            return Err(QuantizeSpecError::InvalidDurationStrength(value));
        }
        return Err(QuantizeSpecError::InvalidStrength(value));
    }
    Ok(())
}

pub fn swing_percent_to_offset_ratio(swing_percent: f64) -> Result<f64, QuantizeSpecError> {
    validate_swing_percent(swing_percent)?;
    let clamped = swing_percent.clamp(MIN_SWING_PERCENT, MAX_SWING_PERCENT);
    Ok((clamped - MIN_SWING_PERCENT) / 50.0)
}

pub fn grid_step_tick(
    step_index: u64,
    division: GridDivision,
    ppq: u32,
    swing_percent: f64,
) -> Result<f64, QuantizeSpecError> {
    validate_ppq(ppq)?;
    validate_swing_percent(swing_percent)?;
    let step_ticks = division.ticks_per_step(ppq)?;
    let base = (step_index as f64) * step_ticks;
    if division.supports_pair_swing() && step_index % 2 == 1 {
        let ratio = swing_percent_to_offset_ratio(swing_percent)?;
        let pair_span = step_ticks * 2.0;
        Ok(base + ratio * pair_span)
    } else {
        Ok(base)
    }
}

pub fn nearest_grid_tick(
    tick: u64,
    config: &QuantizeConfig,
) -> Result<(f64, u64), QuantizeSpecError> {
    config.validate()?;
    let step_ticks = config.division.ticks_per_step(config.ppq)?;
    let eff_swing = config.effective_swing_percent();
    let approx = ((tick as f64) / step_ticks).floor().max(0.0) as u64;
    let start_idx = approx.saturating_sub(2);
    let end_idx = approx.saturating_add(3);
    let tick_f = tick as f64;
    let mut best_idx = start_idx;
    let mut best_pos = grid_step_tick(start_idx, config.division, config.ppq, eff_swing)?;
    let mut best_dist = (tick_f - best_pos).abs();
    for idx in (start_idx + 1)..=end_idx {
        let pos = grid_step_tick(idx, config.division, config.ppq, eff_swing)?;
        let dist = (tick_f - pos).abs();
        if dist + EPSILON < best_dist {
            best_dist = dist;
            best_pos = pos;
            best_idx = idx;
        }
    }
    Ok((best_pos, best_idx))
}

pub fn interpolate_tick(
    original: f64,
    target: f64,
    strength: f64,
) -> Result<f64, QuantizeSpecError> {
    if !original.is_finite() {
        return Err(QuantizeSpecError::NonFiniteValue { field: "original" });
    }
    if !target.is_finite() {
        return Err(QuantizeSpecError::NonFiniteValue { field: "target" });
    }
    validate_unit_interval(strength, "strength", false)?;
    Ok(original + (target - original) * strength)
}

pub fn align_note_duration(
    original_start: u64,
    quantized_start: u64,
    original_duration: u64,
    config: &QuantizeConfig,
) -> Result<u64, QuantizeSpecError> {
    config.validate()?;
    if original_duration == 0 {
        return Err(QuantizeSpecError::ZeroNoteDuration { note_id: 0 });
    }
    let step_ticks = config.division.ticks_per_step(config.ppq)?;
    let raw_target_dur = match config.duration_policy {
        DurationAlignPolicy::PreserveLength => original_duration as f64,
        DurationAlignPolicy::AlignEndToGrid => {
            let orig_end = original_start.saturating_add(original_duration);
            let (target_end, _) = nearest_grid_tick(orig_end, config)?;
            (target_end - (quantized_start as f64)).max(config.min_duration_ticks as f64)
        }
        DurationAlignPolicy::SnapLengthToGrid => {
            let snapped_steps = ((original_duration as f64) / step_ticks).round().max(1.0);
            snapped_steps * step_ticks
        }
        DurationAlignPolicy::QuantizeStartAndEnd => {
            let orig_end = original_start.saturating_add(original_duration);
            let (target_end, _) = nearest_grid_tick(orig_end, config)?;
            let desired = target_end - (quantized_start as f64);
            if desired >= (config.min_duration_ticks as f64) {
                desired
            } else {
                step_ticks.max(config.min_duration_ticks as f64)
            }
        }
    };
    let blended = (original_duration as f64)
        + (raw_target_dur - (original_duration as f64)) * config.duration_strength;
    let rounded = blended.round().max(config.min_duration_ticks as f64);
    Ok(rounded as u64)
}

pub fn apply_bar_boundary(
    start: u64,
    duration: u64,
    bar_start: u64,
    bar_end: u64,
    note_id: u64,
    policy: BarBoundaryPolicy,
    min_duration_ticks: u64,
) -> Result<(u64, u64, bool), QuantizeSpecError> {
    let end = start
        .checked_add(duration)
        .ok_or(QuantizeSpecError::NoteTickOverflow { note_id })?;
    let safe_min = min_duration_ticks.max(MIN_ALLOWED_DURATION);
    match policy {
        BarBoundaryPolicy::PreserveAcrossBars => Ok((start, duration.max(safe_min), false)),
        BarBoundaryPolicy::RejectOutsideBar => {
            if start < bar_start || end > bar_end {
                return Err(QuantizeSpecError::BarBoundaryViolation {
                    note_id,
                    tick: if start < bar_start { start } else { end },
                    bar_start,
                    bar_end,
                });
            }
            Ok((start, duration.max(safe_min), false))
        }
        BarBoundaryPolicy::ClampToBar => {
            let bar_span = bar_end.saturating_sub(bar_start).max(MIN_ALLOWED_DURATION);
            let mut clamped = false;
            let mut out_start = start;
            if out_start < bar_start {
                out_start = bar_start;
                clamped = true;
            }
            let max_start = bar_end.saturating_sub(safe_min.min(bar_span));
            if out_start > max_start {
                out_start = max_start;
                clamped = true;
            }
            let remaining = bar_end.saturating_sub(out_start).max(MIN_ALLOWED_DURATION);
            let mut out_dur = duration.max(safe_min.min(remaining));
            if out_dur > remaining {
                out_dur = remaining;
                clamped = true;
            }
            Ok((out_start, out_dur, clamped))
        }
    }
}

pub fn quantize_single_note(
    note: &MidiNoteEvent,
    config: &QuantizeConfig,
) -> Result<QuantizedNoteResult, QuantizeSpecError> {
    config.validate()?;
    note.validate()?;
    let (bar_index, bar_start, bar_end) = config
        .time_signature
        .bar_range_for_tick(note.start_tick, config.ppq)?;
    let (target_grid_tick, _) = nearest_grid_tick(note.start_tick, config)?;
    let distance = ((note.start_tick as f64) - target_grid_tick).abs();
    let skipped_by_range = match config.max_pull_distance_ticks {
        Some(limit) => distance > (limit as f64) + EPSILON,
        None => false,
    };
    let (raw_start, raw_duration) = if skipped_by_range {
        (note.start_tick, note.duration_ticks)
    } else {
        let interp = interpolate_tick(
            note.start_tick as f64,
            target_grid_tick,
            config.start_strength,
        )?;
        let q_start = interp.round().max(0.0) as u64;
        let q_dur = align_note_duration(note.start_tick, q_start, note.duration_ticks, config)?;
        (q_start, q_dur)
    };
    let (final_start, final_duration, bar_clamped) = apply_bar_boundary(
        raw_start,
        raw_duration,
        bar_start,
        bar_end,
        note.id,
        config.bar_policy,
        config.min_duration_ticks,
    )?;
    let start_delta_ticks = signed_diff(final_start, note.start_tick);
    let duration_delta_ticks = signed_diff(final_duration, note.duration_ticks);
    Ok(QuantizedNoteResult {
        id: note.id,
        channel: note.channel,
        pitch: note.pitch,
        velocity: note.velocity,
        original_start: note.start_tick,
        original_duration: note.duration_ticks,
        target_grid_tick,
        quantized_start: final_start,
        quantized_duration: final_duration,
        start_delta_ticks,
        duration_delta_ticks,
        bar_index,
        bar_clamped,
        overlap_trimmed: false,
        skipped_by_range,
    })
}

pub fn quantize_note_batch(
    notes: &[MidiNoteEvent],
    config: &QuantizeConfig,
) -> Result<QuantizeBatchReport, QuantizeSpecError> {
    config.validate()?;
    if notes.is_empty() {
        return Err(QuantizeSpecError::EmptyNoteBatch);
    }
    let mut seen_ids = BTreeSet::new();
    let mut results = Vec::with_capacity(notes.len());
    for note in notes {
        if !seen_ids.insert(note.id) {
            return Err(QuantizeSpecError::DuplicateNoteId(note.id));
        }
        results.push(quantize_single_note(note, config)?);
    }
    results.sort_by_key(|item| (item.quantized_start, item.channel, item.pitch, item.id));
    let overlap_trimmed_notes = resolve_overlaps(&mut results, config)?;
    let total_notes = results.len();
    let mut moved_notes = 0usize;
    let mut bar_clamped_notes = 0usize;
    let mut skipped_notes = 0usize;
    let mut max_abs_shift_ticks = 0u64;
    let mut sum_abs_shift = 0u128;
    for item in &results {
        let abs_shift = item.start_delta_ticks.unsigned_abs();
        if abs_shift > 0 {
            moved_notes += 1;
        }
        if item.bar_clamped {
            bar_clamped_notes += 1;
        }
        if item.skipped_by_range {
            skipped_notes += 1;
        }
        if abs_shift > max_abs_shift_ticks {
            max_abs_shift_ticks = abs_shift;
        }
        sum_abs_shift += u128::from(abs_shift);
    }
    let mean_abs_shift_ticks = (sum_abs_shift as f64) / (total_notes as f64);
    let digest_fnv1a64 = compute_results_digest(&results);
    Ok(QuantizeBatchReport {
        results,
        total_notes,
        moved_notes,
        bar_clamped_notes,
        overlap_trimmed_notes,
        skipped_notes,
        max_abs_shift_ticks,
        mean_abs_shift_ticks,
        digest_fnv1a64,
    })
}

fn resolve_overlaps(
    results: &mut [QuantizedNoteResult],
    config: &QuantizeConfig,
) -> Result<usize, QuantizeSpecError> {
    if config.overlap_resolution == OverlapResolution::AllowOverlap {
        return Ok(0);
    }
    let mut last_by_voice: BTreeMap<(u8, u8), usize> = BTreeMap::new();
    let mut trimmed = 0usize;
    let safe_min = config.min_duration_ticks.max(MIN_ALLOWED_DURATION);
    for idx in 0..results.len() {
        let key = (results[idx].channel, results[idx].pitch);
        let cur_start = results[idx].quantized_start;
        if let Some(&prev_idx) = last_by_voice.get(&key) {
            let prev_start = results[prev_idx].quantized_start;
            let prev_end = prev_start.saturating_add(results[prev_idx].quantized_duration);
            if prev_end > cur_start {
                let new_dur = match config.overlap_resolution {
                    OverlapResolution::TrimToNextSamePitch => {
                        cur_start.saturating_sub(prev_start).max(safe_min)
                    }
                    OverlapResolution::ShortenToMinimum => safe_min,
                    OverlapResolution::AllowOverlap => results[prev_idx].quantized_duration,
                };
                if new_dur < results[prev_idx].quantized_duration {
                    results[prev_idx].quantized_duration = new_dur;
                    results[prev_idx].duration_delta_ticks =
                        signed_diff(new_dur, results[prev_idx].original_duration);
                    results[prev_idx].overlap_trimmed = true;
                    trimmed += 1;
                }
            }
        }
        last_by_voice.insert(key, idx);
    }
    Ok(trimmed)
}

pub fn compute_results_digest(results: &[QuantizedNoteResult]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for item in results {
        hash = fnv_mix_u64(hash, item.id);
        hash = fnv_mix_u64(hash, u64::from(item.channel));
        hash = fnv_mix_u64(hash, u64::from(item.pitch));
        hash = fnv_mix_u64(hash, item.quantized_start);
        hash = fnv_mix_u64(hash, item.quantized_duration);
        hash = fnv_mix_u64(hash, u64::from(item.bar_clamped));
        hash = fnv_mix_u64(hash, u64::from(item.overlap_trimmed));
        hash = fnv_mix_u64(hash, u64::from(item.skipped_by_range));
    }
    hash
}

fn fnv_mix_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn signed_diff(after: u64, before: u64) -> i64 {
    if after >= before {
        let d = after - before;
        d.min(i64::MAX as u64) as i64
    } else {
        let d = before - after;
        if d >= (i64::MAX as u64) {
            i64::MIN
        } else {
            -(d as i64)
        }
    }
}

#[cfg(test)]
mod tests;
