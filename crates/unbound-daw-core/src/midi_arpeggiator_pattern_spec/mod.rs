use std::error::Error;
use std::fmt;

const PPQ: u64 = 960;
const MAX_MIDI_NOTE: u8 = 127;
const MIN_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;
const MIN_OCTAVE_SPAN: u8 = 1;
const MAX_OCTAVE_SPAN: u8 = 4;
const MIN_GATE_BPS: u16 = 100;
const MAX_GATE_BPS: u16 = 20000;
const MIN_SWING_BPS: u16 = 5000;
const MAX_SWING_BPS: u16 = 7500;
const MAX_PATTERN_NOTES: usize = 32;
const MAX_STEPS: usize = 256;
const SEMITONES_PER_OCTAVE: u8 = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArpPatternError {
    EmptyNotes,
    TooManyNotes { count: usize, max: usize },
    NoteOutOfRange { note: u8 },
    VelocityOutOfRange { velocity: u8 },
    InvalidOctaveSpan { span: u8 },
    InvalidGateBps { gate_bps: u16 },
    InvalidSwingBps { swing_bps: u16 },
    InvalidStepCount { steps: usize },
    PitchOverflow { base_note: u8, octave_offset: u8 },
}

impl fmt::Display for ArpPatternError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNotes => write!(f, "琶音音符列表不能为空"),
            Self::TooManyNotes { count, max } => {
                write!(f, "琶音音符数量超出上限：{count} > {max}")
            }
            Self::NoteOutOfRange { note } => {
                write!(f, "MIDI 音高超出有效范围 0..=127：{note}")
            }
            Self::VelocityOutOfRange { velocity } => {
                write!(f, "MIDI 力度超出有效范围 1..=127：{velocity}")
            }
            Self::InvalidOctaveSpan { span } => {
                write!(f, "八度跨度超出有效范围 1..=4：{span}")
            }
            Self::InvalidGateBps { gate_bps } => {
                write!(f, "门限比例超出有效范围 100..=20000：{gate_bps}")
            }
            Self::InvalidSwingBps { swing_bps } => {
                write!(f, "摇摆比例超出有效范围 5000..=7500：{swing_bps}")
            }
            Self::InvalidStepCount { steps } => {
                write!(f, "步进总数超出有效范围 1..=256：{steps}")
            }
            Self::PitchOverflow {
                base_note,
                octave_offset,
            } => write!(
                f,
                "八度移调后音高溢出 MIDI 范围：{base_note} +{octave_offset} 八度"
            ),
        }
    }
}

impl Error for ArpPatternError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArpDirection {
    Up,
    Down,
    Converge,
    Random,
}

impl ArpDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "上行",
            Self::Down => "下行",
            Self::Converge => "向心收敛",
            Self::Random => "随机",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArpRate {
    Quarter,
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
}

impl ArpRate {
    pub fn step_ticks(self) -> u64 {
        match self {
            Self::Quarter => PPQ,
            Self::Eighth => PPQ / 2,
            Self::EighthTriplet => PPQ / 3,
            Self::Sixteenth => PPQ / 4,
            Self::SixteenthTriplet => PPQ / 6,
            Self::ThirtySecond => PPQ / 8,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::EighthTriplet => "八分三连音",
            Self::Sixteenth => "十六分音符",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecond => "三十二分音符",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OctaveExpansion {
    Ascending,
    Descending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpInputNote {
    pub midi_note: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpPatternConfig {
    pub direction: ArpDirection,
    pub rate: ArpRate,
    pub octave_span: u8,
    pub octave_expansion: OctaveExpansion,
    pub gate_bps: u16,
    pub swing_bps: u16,
    pub step_count: usize,
    pub start_tick: u64,
    pub seed: u64,
    pub retrigger: bool,
}

impl ArpPatternConfig {
    pub fn default_config() -> Self {
        Self {
            direction: ArpDirection::Up,
            rate: ArpRate::Sixteenth,
            octave_span: 1,
            octave_expansion: OctaveExpansion::Ascending,
            gate_bps: 7500,
            swing_bps: 5000,
            step_count: 8,
            start_tick: 0,
            seed: 1,
            retrigger: true,
        }
    }

    pub fn validate(&self) -> Result<(), ArpPatternError> {
        if !(MIN_OCTAVE_SPAN..=MAX_OCTAVE_SPAN).contains(&self.octave_span) {
            return Err(ArpPatternError::InvalidOctaveSpan {
                span: self.octave_span,
            });
        }
        if !(MIN_GATE_BPS..=MAX_GATE_BPS).contains(&self.gate_bps) {
            return Err(ArpPatternError::InvalidGateBps {
                gate_bps: self.gate_bps,
            });
        }
        if !(MIN_SWING_BPS..=MAX_SWING_BPS).contains(&self.swing_bps) {
            return Err(ArpPatternError::InvalidSwingBps {
                swing_bps: self.swing_bps,
            });
        }
        if self.step_count == 0 || self.step_count > MAX_STEPS {
            return Err(ArpPatternError::InvalidStepCount {
                steps: self.step_count,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpStepEvent {
    pub step_index: usize,
    pub tick: u64,
    pub gate_ticks: u64,
    pub midi_note: u8,
    pub velocity: u8,
    pub octave_offset: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpPatternSummary {
    pub total_steps: usize,
    pub expanded_pool_len: usize,
    pub min_note: u8,
    pub max_note: u8,
    pub total_span_ticks: u64,
}

pub fn ppq_ticks() -> u64 {
    PPQ
}

pub fn validate_input_notes(notes: &[ArpInputNote]) -> Result<(), ArpPatternError> {
    if notes.is_empty() {
        return Err(ArpPatternError::EmptyNotes);
    }
    if notes.len() > MAX_PATTERN_NOTES {
        return Err(ArpPatternError::TooManyNotes {
            count: notes.len(),
            max: MAX_PATTERN_NOTES,
        });
    }
    for item in notes {
        if item.midi_note > MAX_MIDI_NOTE {
            return Err(ArpPatternError::NoteOutOfRange {
                note: item.midi_note,
            });
        }
        if item.velocity < MIN_VELOCITY || item.velocity > MAX_VELOCITY {
            return Err(ArpPatternError::VelocityOutOfRange {
                velocity: item.velocity,
            });
        }
    }
    Ok(())
}

pub fn expand_note_pool(
    notes: &[ArpInputNote],
    octave_span: u8,
    expansion: OctaveExpansion,
) -> Result<Vec<(ArpInputNote, u8)>, ArpPatternError> {
    validate_input_notes(notes)?;
    if !(MIN_OCTAVE_SPAN..=MAX_OCTAVE_SPAN).contains(&octave_span) {
        return Err(ArpPatternError::InvalidOctaveSpan { span: octave_span });
    }
    let mut sorted = notes.to_vec();
    sorted.sort_by_key(|n| (n.midi_note, n.velocity));
    let mut unique: Vec<ArpInputNote> = Vec::with_capacity(sorted.len());
    for item in sorted {
        if let Some(last) = unique.last_mut()
            && last.midi_note == item.midi_note
        {
            if item.velocity > last.velocity {
                last.velocity = item.velocity;
            }
            continue;
        }
        unique.push(item);
    }

    let mut pool = Vec::with_capacity(unique.len() * usize::from(octave_span));
    for slot in 0..octave_span {
        let octave_offset = match expansion {
            OctaveExpansion::Ascending => slot,
            OctaveExpansion::Descending => octave_span - 1 - slot,
        };
        let semitones = u16::from(octave_offset) * u16::from(SEMITONES_PER_OCTAVE);
        for base in &unique {
            let shifted = u16::from(base.midi_note) + semitones;
            if shifted > u16::from(MAX_MIDI_NOTE) {
                return Err(ArpPatternError::PitchOverflow {
                    base_note: base.midi_note,
                    octave_offset,
                });
            }
            pool.push((
                ArpInputNote {
                    midi_note: shifted as u8,
                    velocity: base.velocity,
                },
                octave_offset,
            ));
        }
    }
    Ok(pool)
}

pub fn order_pool(pool: &[(ArpInputNote, u8)], direction: ArpDirection) -> Vec<(ArpInputNote, u8)> {
    let mut ordered = pool.to_vec();
    ordered.sort_by_key(|(note, octave)| (note.midi_note, *octave, note.velocity));
    match direction {
        ArpDirection::Up | ArpDirection::Random => ordered,
        ArpDirection::Down => {
            ordered.reverse();
            ordered
        }
        ArpDirection::Converge => {
            let len = ordered.len();
            let mut result = Vec::with_capacity(len);
            let mut left = 0usize;
            let mut right = len;
            let mut take_left = true;
            while left < right {
                if take_left {
                    result.push(ordered[left]);
                    left += 1;
                } else {
                    right -= 1;
                    result.push(ordered[right]);
                }
                take_left = !take_left;
            }
            result
        }
    }
}

pub fn compute_step_tick(
    start_tick: u64,
    step_index: usize,
    step_ticks: u64,
    swing_bps: u16,
) -> u64 {
    let base = start_tick.saturating_add((step_index as u64).saturating_mul(step_ticks));
    if step_index % 2 == 0 || swing_bps <= MIN_SWING_BPS {
        return base;
    }
    let delta_bps = u128::from(swing_bps - MIN_SWING_BPS);
    let offset = (u128::from(step_ticks) * delta_bps + 2500) / 5000;
    base.saturating_add(offset as u64)
}

pub fn compute_gate_ticks(step_ticks: u64, gate_bps: u16, retrigger: bool) -> u64 {
    let raw = (u128::from(step_ticks) * u128::from(gate_bps) + 5000) / 10000;
    let clamped = (raw as u64).max(1);
    if retrigger {
        clamped.min(step_ticks.max(1))
    } else {
        clamped
    }
}

pub fn build_arpeggiator_pattern(
    notes: &[ArpInputNote],
    config: &ArpPatternConfig,
) -> Result<(Vec<ArpStepEvent>, ArpPatternSummary), ArpPatternError> {
    config.validate()?;
    let pool = expand_note_pool(notes, config.octave_span, config.octave_expansion)?;
    let ordered = order_pool(&pool, config.direction);
    let pool_len = ordered.len();
    let step_ticks = config.rate.step_ticks();
    let gate_ticks = compute_gate_ticks(step_ticks, config.gate_bps, config.retrigger);

    let mut events = Vec::with_capacity(config.step_count);
    let mut min_note = MAX_MIDI_NOTE;
    let mut max_note = 0u8;

    for step_index in 0..config.step_count {
        let pick_idx = match config.direction {
            ArpDirection::Random => {
                let mixed = splitmix64(
                    config.seed ^ (step_index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15),
                );
                (mixed as usize) % pool_len
            }
            ArpDirection::Up | ArpDirection::Down | ArpDirection::Converge => step_index % pool_len,
        };
        let (note, octave_offset) = ordered[pick_idx];
        let tick = compute_step_tick(config.start_tick, step_index, step_ticks, config.swing_bps);
        if note.midi_note < min_note {
            min_note = note.midi_note;
        }
        if note.midi_note > max_note {
            max_note = note.midi_note;
        }
        events.push(ArpStepEvent {
            step_index,
            tick,
            gate_ticks,
            midi_note: note.midi_note,
            velocity: note.velocity,
            octave_offset,
        });
    }

    let total_span_ticks = (config.step_count as u64).saturating_mul(step_ticks);
    let summary = ArpPatternSummary {
        total_steps: events.len(),
        expanded_pool_len: pool_len,
        min_note,
        max_note,
        total_span_ticks,
    };
    Ok((events, summary))
}

fn splitmix64(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests;
