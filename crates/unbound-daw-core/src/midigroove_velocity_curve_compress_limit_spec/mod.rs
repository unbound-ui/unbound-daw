use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIDI_NOTE_MAX: u8 = 127;
const MIDI_CHANNEL_MAX: u8 = 15;
const MIDI_VELOCITY_ZERO: u8 = 0;
const MIDI_VELOCITY_MIN: u8 = 1;
const MIDI_VELOCITY_MAX: u8 = 127;
const MIN_EXPONENT: f64 = 0.125;
const MAX_EXPONENT: f64 = 8.0;
const MIN_STEEPNESS: f64 = 0.25;
const MAX_STEEPNESS: f64 = 16.0;
const MIN_MIDPOINT: f64 = 0.1;
const MAX_MIDPOINT: f64 = 0.9;
const MIN_COMPRESSION_RATIO: f64 = 1.0;
const MAX_COMPRESSION_RATIO: f64 = 64.0;
const MIN_MAKEUP_OFFSET: i16 = -127;
const MAX_MAKEUP_OFFSET: i16 = 127;
const MAX_BATCH_EVENTS: usize = 65_536;

#[derive(Debug, Clone, PartialEq)]
pub enum VelocitySpecError {
    InvalidExponent(f64),
    InvalidSteepness(f64),
    InvalidMidpoint(f64),
    InvalidFixedVelocity(u8),
    InvalidLimitsOrder {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidLimitBound(u8),
    InvalidThreshold {
        threshold: u8,
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidCompressionRatio(f64),
    InvalidMakeupOffset(i16),
    InvalidNote(u8),
    InvalidChannel(u8),
    InvalidVelocity(u8),
    InvalidNormalizedInput(f64),
    BatchTooLarge {
        count: usize,
        limit: usize,
    },
    EmptyNoteOverrideMap,
}

impl fmt::Display for VelocitySpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidExponent(value) => {
                write!(
                    f,
                    "幂曲线指数无效：{value}，允许范围为 {MIN_EXPONENT} 至 {MAX_EXPONENT}"
                )
            }
            Self::InvalidSteepness(value) => {
                write!(
                    f,
                    "S 型曲线陡度无效：{value}，允许范围为 {MIN_STEEPNESS} 至 {MAX_STEEPNESS}"
                )
            }
            Self::InvalidMidpoint(value) => {
                write!(
                    f,
                    "S 型曲线拐点无效：{value}，允许范围为 {MIN_MIDPOINT} 至 {MAX_MIDPOINT}"
                )
            }
            Self::InvalidFixedVelocity(value) => {
                write!(
                    f,
                    "固定力度值无效：{value}，允许范围为 {MIDI_VELOCITY_MIN} 至 {MIDI_VELOCITY_MAX}"
                )
            }
            Self::InvalidLimitsOrder {
                min_velocity,
                max_velocity,
            } => {
                write!(
                    f,
                    "力度上下界顺序无效：下界 {min_velocity} 大于上界 {max_velocity}"
                )
            }
            Self::InvalidLimitBound(value) => {
                write!(
                    f,
                    "力度边界值无效：{value}，允许范围为 {MIDI_VELOCITY_MIN} 至 {MIDI_VELOCITY_MAX}"
                )
            }
            Self::InvalidThreshold {
                threshold,
                min_velocity,
                max_velocity,
            } => {
                write!(
                    f,
                    "压缩阈值无效：{threshold}，必须位于 [{min_velocity}, {max_velocity}] 区间内"
                )
            }
            Self::InvalidCompressionRatio(value) => {
                write!(
                    f,
                    "压缩比无效：{value}，允许范围为 {MIN_COMPRESSION_RATIO} 至 {MAX_COMPRESSION_RATIO}"
                )
            }
            Self::InvalidMakeupOffset(value) => {
                write!(
                    f,
                    "补偿偏移无效：{value}，允许范围为 {MIN_MAKEUP_OFFSET} 至 {MAX_MAKEUP_OFFSET}"
                )
            }
            Self::InvalidNote(note) => {
                write!(f, "MIDI 音高越界：{note}，允许范围为 0 至 {MIDI_NOTE_MAX}")
            }
            Self::InvalidChannel(channel) => {
                write!(
                    f,
                    "MIDI 通道越界：{channel}，允许范围为 0 至 {MIDI_CHANNEL_MAX}"
                )
            }
            Self::InvalidVelocity(velocity) => {
                write!(
                    f,
                    "MIDI 力度越界：{velocity}，允许范围为 {MIDI_VELOCITY_ZERO} 至 {MIDI_VELOCITY_MAX}"
                )
            }
            Self::InvalidNormalizedInput(value) => {
                write!(f, "归一化力度输入无效：{value}，必须位于 [0.0, 1.0] 区间内")
            }
            Self::BatchTooLarge { count, limit } => {
                write!(f, "批处理事件数量超限：{count}，上限为 {limit}")
            }
            Self::EmptyNoteOverrideMap => {
                write!(f, "按音高固定力度覆盖表不能为空")
            }
        }
    }
}

impl std::error::Error for VelocitySpecError {}

#[derive(Debug, Clone, PartialEq)]
pub enum CurveKind {
    Linear,
    Power { exponent: f64 },
    SCurve { steepness: f64, midpoint: f64 },
    Fixed { velocity: u8 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityLimits {
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub threshold_velocity: u8,
    pub compression_ratio: f64,
    pub makeup_offset: i16,
}

impl Default for VelocityLimits {
    fn default() -> Self {
        Self {
            min_velocity: MIDI_VELOCITY_MIN,
            max_velocity: MIDI_VELOCITY_MAX,
            threshold_velocity: MIDI_VELOCITY_MAX,
            compression_ratio: MIN_COMPRESSION_RATIO,
            makeup_offset: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VelocityOverrideMode {
    None,
    Fixed(u8),
    ClampOnly,
    ByNote { map: BTreeMap<u8, u8> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityCurveSpec {
    pub curve: CurveKind,
    pub limits: VelocityLimits,
    pub override_mode: VelocityOverrideMode,
    pub preserve_note_off_zero: bool,
}

impl Default for VelocityCurveSpec {
    fn default() -> Self {
        Self {
            curve: CurveKind::Linear,
            limits: VelocityLimits::default(),
            override_mode: VelocityOverrideMode::None,
            preserve_note_off_zero: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteVelocityEvent {
    pub tick: u64,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MappedVelocityEvent {
    pub tick: u64,
    pub channel: u8,
    pub note: u8,
    pub source_velocity: u8,
    pub mapped_velocity: u8,
    pub was_clamped: bool,
    pub was_compressed: bool,
    pub was_overridden: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchVelocityReport {
    pub events: Vec<MappedVelocityEvent>,
    pub clamped_count: usize,
    pub compressed_count: usize,
    pub overridden_count: usize,
    pub note_off_preserved_count: usize,
    pub min_output: u8,
    pub max_output: u8,
    pub velocity_histogram: BTreeMap<u8, usize>,
    pub affected_notes: BTreeSet<u8>,
    pub monotonic_violations: usize,
}

pub fn validate_curve(curve: &CurveKind) -> Result<(), VelocitySpecError> {
    match curve {
        CurveKind::Linear => Ok(()),
        CurveKind::Power { exponent } => {
            if !exponent.is_finite() || *exponent < MIN_EXPONENT || *exponent > MAX_EXPONENT {
                return Err(VelocitySpecError::InvalidExponent(*exponent));
            }
            Ok(())
        }
        CurveKind::SCurve {
            steepness,
            midpoint,
        } => {
            if !steepness.is_finite() || *steepness < MIN_STEEPNESS || *steepness > MAX_STEEPNESS {
                return Err(VelocitySpecError::InvalidSteepness(*steepness));
            }
            if !midpoint.is_finite() || *midpoint < MIN_MIDPOINT || *midpoint > MAX_MIDPOINT {
                return Err(VelocitySpecError::InvalidMidpoint(*midpoint));
            }
            Ok(())
        }
        CurveKind::Fixed { velocity } => {
            if *velocity < MIDI_VELOCITY_MIN || *velocity > MIDI_VELOCITY_MAX {
                return Err(VelocitySpecError::InvalidFixedVelocity(*velocity));
            }
            Ok(())
        }
    }
}

pub fn validate_limits(limits: &VelocityLimits) -> Result<(), VelocitySpecError> {
    if limits.min_velocity < MIDI_VELOCITY_MIN || limits.min_velocity > MIDI_VELOCITY_MAX {
        return Err(VelocitySpecError::InvalidLimitBound(limits.min_velocity));
    }
    if limits.max_velocity < MIDI_VELOCITY_MIN || limits.max_velocity > MIDI_VELOCITY_MAX {
        return Err(VelocitySpecError::InvalidLimitBound(limits.max_velocity));
    }
    if limits.min_velocity > limits.max_velocity {
        return Err(VelocitySpecError::InvalidLimitsOrder {
            min_velocity: limits.min_velocity,
            max_velocity: limits.max_velocity,
        });
    }
    if limits.threshold_velocity < limits.min_velocity
        || limits.threshold_velocity > limits.max_velocity
    {
        return Err(VelocitySpecError::InvalidThreshold {
            threshold: limits.threshold_velocity,
            min_velocity: limits.min_velocity,
            max_velocity: limits.max_velocity,
        });
    }
    if !limits.compression_ratio.is_finite()
        || limits.compression_ratio < MIN_COMPRESSION_RATIO
        || limits.compression_ratio > MAX_COMPRESSION_RATIO
    {
        return Err(VelocitySpecError::InvalidCompressionRatio(
            limits.compression_ratio,
        ));
    }
    if limits.makeup_offset < MIN_MAKEUP_OFFSET || limits.makeup_offset > MAX_MAKEUP_OFFSET {
        return Err(VelocitySpecError::InvalidMakeupOffset(limits.makeup_offset));
    }
    Ok(())
}

pub fn validate_override(mode: &VelocityOverrideMode) -> Result<(), VelocitySpecError> {
    match mode {
        VelocityOverrideMode::None | VelocityOverrideMode::ClampOnly => Ok(()),
        VelocityOverrideMode::Fixed(value) => {
            if *value < MIDI_VELOCITY_MIN || *value > MIDI_VELOCITY_MAX {
                return Err(VelocitySpecError::InvalidFixedVelocity(*value));
            }
            Ok(())
        }
        VelocityOverrideMode::ByNote { map } => {
            if map.is_empty() {
                return Err(VelocitySpecError::EmptyNoteOverrideMap);
            }
            for (&note, &value) in map {
                if note > MIDI_NOTE_MAX {
                    return Err(VelocitySpecError::InvalidNote(note));
                }
                if value < MIDI_VELOCITY_MIN || value > MIDI_VELOCITY_MAX {
                    return Err(VelocitySpecError::InvalidFixedVelocity(value));
                }
            }
            Ok(())
        }
    }
}

pub fn evaluate_normalized(curve: &CurveKind, x: f64) -> Result<f64, VelocitySpecError> {
    validate_curve(curve)?;
    if !x.is_finite() || !(0.0..=1.0).contains(&x) {
        return Err(VelocitySpecError::InvalidNormalizedInput(x));
    }
    let y = match curve {
        CurveKind::Linear => x,
        CurveKind::Power { exponent } => x.powf(*exponent),
        CurveKind::SCurve {
            steepness,
            midpoint,
        } => {
            let s0 = logistic(0.0, *steepness, *midpoint);
            let s1 = logistic(1.0, *steepness, *midpoint);
            let sx = logistic(x, *steepness, *midpoint);
            let span = s1 - s0;
            if span.abs() <= f64::EPSILON {
                x
            } else {
                (sx - s0) / span
            }
        }
        CurveKind::Fixed { velocity } => {
            f64::from(*velocity - MIDI_VELOCITY_MIN)
                / f64::from(MIDI_VELOCITY_MAX - MIDI_VELOCITY_MIN)
        }
    };
    Ok(y.clamp(0.0, 1.0))
}

fn logistic(x: f64, steepness: f64, midpoint: f64) -> f64 {
    1.0 / (1.0 + (-steepness * (x - midpoint)).exp())
}

fn apply_compression(raw: f64, limits: &VelocityLimits) -> (f64, bool) {
    let threshold = f64::from(limits.threshold_velocity);
    let mut compressed = false;
    let shaped = if limits.compression_ratio > MIN_COMPRESSION_RATIO && raw > threshold {
        compressed = true;
        threshold + (raw - threshold) / limits.compression_ratio
    } else {
        raw
    };
    (shaped + f64::from(limits.makeup_offset), compressed)
}

fn round_and_clamp(value: f64, limits: &VelocityLimits) -> (u8, bool) {
    let rounded = value.round();
    let min_f = f64::from(limits.min_velocity);
    let max_f = f64::from(limits.max_velocity);
    if rounded < min_f {
        (limits.min_velocity, true)
    } else if rounded > max_f {
        (limits.max_velocity, true)
    } else {
        let clamped_byte = rounded as u8;
        (clamped_byte, false)
    }
}

impl VelocityCurveSpec {
    pub fn validate(&self) -> Result<(), VelocitySpecError> {
        validate_curve(&self.curve)?;
        validate_limits(&self.limits)?;
        validate_override(&self.override_mode)?;
        Ok(())
    }

    pub fn apply_velocity(
        &self,
        tick: u64,
        channel: u8,
        note: u8,
        input_velocity: u8,
    ) -> Result<MappedVelocityEvent, VelocitySpecError> {
        self.validate()?;
        if channel > MIDI_CHANNEL_MAX {
            return Err(VelocitySpecError::InvalidChannel(channel));
        }
        if note > MIDI_NOTE_MAX {
            return Err(VelocitySpecError::InvalidNote(note));
        }
        if input_velocity > MIDI_VELOCITY_MAX {
            return Err(VelocitySpecError::InvalidVelocity(input_velocity));
        }
        if input_velocity == MIDI_VELOCITY_ZERO && self.preserve_note_off_zero {
            return Ok(MappedVelocityEvent {
                tick,
                channel,
                note,
                source_velocity: input_velocity,
                mapped_velocity: MIDI_VELOCITY_ZERO,
                was_clamped: false,
                was_compressed: false,
                was_overridden: false,
            });
        }
        let effective_input = input_velocity.max(MIDI_VELOCITY_MIN);
        let (mapped_velocity, was_clamped, was_compressed, was_overridden) = match &self
            .override_mode
        {
            VelocityOverrideMode::Fixed(fixed_value) => {
                let (final_vel, clamped) = round_and_clamp(f64::from(*fixed_value), &self.limits);
                (final_vel, clamped, false, true)
            }
            VelocityOverrideMode::ClampOnly => {
                let (final_vel, clamped) =
                    round_and_clamp(f64::from(effective_input), &self.limits);
                (final_vel, clamped, false, false)
            }
            VelocityOverrideMode::ByNote { map } => {
                if let Some(&fixed_value) = map.get(&note) {
                    let (final_vel, clamped) =
                        round_and_clamp(f64::from(fixed_value), &self.limits);
                    (final_vel, clamped, false, true)
                } else {
                    let (final_vel, clamped, compressed, curve_override) =
                        self.evaluate_standard(effective_input)?;
                    (final_vel, clamped, compressed, curve_override)
                }
            }
            VelocityOverrideMode::None => self.evaluate_standard(effective_input)?,
        };

        Ok(MappedVelocityEvent {
            tick,
            channel,
            note,
            source_velocity: input_velocity,
            mapped_velocity,
            was_clamped,
            was_compressed,
            was_overridden,
        })
    }

    fn evaluate_standard(
        &self,
        effective_input: u8,
    ) -> Result<(u8, bool, bool, bool), VelocitySpecError> {
        let curve_override = matches!(self.curve, CurveKind::Fixed { .. });
        let normalized_in = f64::from(effective_input - MIDI_VELOCITY_MIN)
            / f64::from(MIDI_VELOCITY_MAX - MIDI_VELOCITY_MIN);
        let normalized_out = evaluate_normalized(&self.curve, normalized_in)?;
        let raw_out = f64::from(MIDI_VELOCITY_MIN)
            + normalized_out * f64::from(MIDI_VELOCITY_MAX - MIDI_VELOCITY_MIN);
        let (compressed_out, was_compressed) = apply_compression(raw_out, &self.limits);
        let (final_vel, was_clamped) = round_and_clamp(compressed_out, &self.limits);
        Ok((final_vel, was_clamped, was_compressed, curve_override))
    }

    pub fn build_lookup_table(&self, note: Option<u8>) -> Result<[u8; 128], VelocitySpecError> {
        self.validate()?;
        let target_note = match note {
            Some(val) => val,
            None => 60,
        };
        if target_note > MIDI_NOTE_MAX {
            return Err(VelocitySpecError::InvalidNote(target_note));
        }
        let mut table = [0u8; 128];
        for (idx, slot) in table.iter_mut().enumerate() {
            let velocity = idx as u8;
            let mapped = self.apply_velocity(0, 0, target_note, velocity)?;
            *slot = mapped.mapped_velocity;
        }
        Ok(table)
    }

    pub fn verify_monotonicity(
        &self,
        note: Option<u8>,
    ) -> Result<Vec<(u8, u8)>, VelocitySpecError> {
        let table = self.build_lookup_table(note)?;
        let mut violations = Vec::new();
        for velocity in MIDI_VELOCITY_MIN..MIDI_VELOCITY_MAX {
            let current = table[usize::from(velocity)];
            let next = table[usize::from(velocity + 1)];
            if next < current {
                violations.push((velocity, velocity + 1));
            }
        }
        Ok(violations)
    }

    pub fn apply_batch(
        &self,
        events: &[NoteVelocityEvent],
    ) -> Result<BatchVelocityReport, VelocitySpecError> {
        self.validate()?;
        if events.len() > MAX_BATCH_EVENTS {
            return Err(VelocitySpecError::BatchTooLarge {
                count: events.len(),
                limit: MAX_BATCH_EVENTS,
            });
        }
        let mut mapped_events = Vec::with_capacity(events.len());
        let mut clamped_count = 0usize;
        let mut compressed_count = 0usize;
        let mut overridden_count = 0usize;
        let mut note_off_preserved_count = 0usize;
        let mut min_output = MIDI_VELOCITY_MAX;
        let mut max_output = MIDI_VELOCITY_ZERO;
        let mut velocity_histogram = BTreeMap::new();
        let mut affected_notes = BTreeSet::new();

        for event in events {
            let mapped =
                self.apply_velocity(event.tick, event.channel, event.note, event.velocity)?;
            if event.velocity == MIDI_VELOCITY_ZERO && mapped.mapped_velocity == MIDI_VELOCITY_ZERO
            {
                note_off_preserved_count += 1;
            }
            if mapped.was_clamped {
                clamped_count += 1;
            }
            if mapped.was_compressed {
                compressed_count += 1;
            }
            if mapped.was_overridden {
                overridden_count += 1;
            }
            if mapped.mapped_velocity < min_output {
                min_output = mapped.mapped_velocity;
            }
            if mapped.mapped_velocity > max_output {
                max_output = mapped.mapped_velocity;
            }
            *velocity_histogram
                .entry(mapped.mapped_velocity)
                .or_insert(0usize) += 1;
            affected_notes.insert(event.note);
            mapped_events.push(mapped);
        }

        if mapped_events.is_empty() {
            min_output = 0;
            max_output = 0;
        }

        let monotonic_violations = self.verify_monotonicity(None)?.len();

        Ok(BatchVelocityReport {
            events: mapped_events,
            clamped_count,
            compressed_count,
            overridden_count,
            note_off_preserved_count,
            min_output,
            max_output,
            velocity_histogram,
            affected_notes,
            monotonic_violations,
        })
    }
}

#[cfg(test)]
mod tests;
