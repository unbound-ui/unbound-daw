use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_MIDI_NOTE: u8 = 127;
const MIN_OCTAVE_SPAN: u8 = 1;
const MAX_OCTAVE_SPAN: u8 = 5;
const MIN_OCTAVE_SHIFT: i8 = -2;
const MAX_OCTAVE_SHIFT: i8 = 2;
const MIN_GATE_BP: u16 = 100;
const MAX_GATE_BP: u16 = 15_000;
const FULL_GATE_BP: u16 = 10_000;
const MIN_SWING_BP: i16 = -2_500;
const MAX_SWING_BP: i16 = 2_500;
const MAX_TOTAL_STEPS: usize = 1_024;
const MAX_LATCH_NOTES_LIMIT: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LatchMode {
    Off,
    Hold,
    Toggle,
    Add,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepOrder {
    Up,
    Down,
    UpDownInclusive,
    UpDownExclusive,
    DownUpInclusive,
    DownUpExclusive,
    AsPlayed,
    RandomSeeded,
    Converge,
    Diverge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteEntry {
    pub note: u8,
    pub velocity: u8,
    pub play_index: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArpConfigError {
    EmptyHeldNotes,
    MidiNoteOutOfRange {
        note: u8,
    },
    VelocityOutOfRange {
        velocity: u8,
    },
    OctaveSpanOutOfRange {
        octaves: u8,
    },
    OctaveOffsetOutOfRange {
        base_note: u8,
        octave_shift: i8,
    },
    GateRatioOutOfRange {
        gate_bp: u16,
        min_bp: u16,
        max_bp: u16,
    },
    GateFloorExceedsCeiling {
        min_gate_bp: u16,
        max_gate_bp: u16,
    },
    StepCountOutOfRange {
        steps: usize,
    },
    BaseStepTicksZero,
    LatchLimitOutOfRange {
        limit: usize,
    },
    LatchNoteLimitExceeded {
        count: usize,
        limit: usize,
    },
    ZeroSeedForRandom,
    InvalidSwingBp {
        swing_bp: i16,
    },
    ArithmeticOverflow,
}

impl fmt::Display for ArpConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyHeldNotes => write!(f, "当前没有可供琶音的保持音符"),
            Self::MidiNoteOutOfRange { note } => {
                write!(f, "音高编号 {note} 超出 MIDI 有效范围 0..=127")
            }
            Self::VelocityOutOfRange { velocity } => {
                write!(f, "力度值 {velocity} 超出有效范围 1..=127")
            }
            Self::OctaveSpanOutOfRange { octaves } => {
                write!(
                    f,
                    "八度跨度 {octaves} 超出允许范围 {MIN_OCTAVE_SPAN}..={MAX_OCTAVE_SPAN}"
                )
            }
            Self::OctaveOffsetOutOfRange {
                base_note,
                octave_shift,
            } => write!(
                f,
                "基础音高 {base_note} 经八度偏移 {octave_shift} 后超出 MIDI 范围 0..=127"
            ),
            Self::GateRatioOutOfRange {
                gate_bp,
                min_bp,
                max_bp,
            } => write!(f, "门控占比 {gate_bp} 基点超出允许范围 {min_bp}..={max_bp}"),
            Self::GateFloorExceedsCeiling {
                min_gate_bp,
                max_gate_bp,
            } => write!(f, "门控下限 {min_gate_bp} 基点大于上限 {max_gate_bp} 基点"),
            Self::StepCountOutOfRange { steps } => {
                write!(f, "步进数量 {steps} 超出允许范围 1..={MAX_TOTAL_STEPS}")
            }
            Self::BaseStepTicksZero => write!(f, "单步时钟刻度不能为 0"),
            Self::LatchLimitOutOfRange { limit } => {
                write!(
                    f,
                    "保持音符上限 {limit} 超出允许范围 1..={MAX_LATCH_NOTES_LIMIT}"
                )
            }
            Self::LatchNoteLimitExceeded { count, limit } => {
                write!(f, "保持音符数量 {count} 超过上限 {limit}")
            }
            Self::ZeroSeedForRandom => write!(f, "随机步进模式要求提供非零确定性种子"),
            Self::InvalidSwingBp { swing_bp } => write!(
                f,
                "摇摆偏移 {swing_bp} 基点超出允许范围 {MIN_SWING_BP}..={MAX_SWING_BP}"
            ),
            Self::ArithmeticOverflow => write!(f, "琶音调度计算发生整数溢出"),
        }
    }
}

impl std::error::Error for ArpConfigError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpSpec {
    pub latch_mode: LatchMode,
    pub step_order: StepOrder,
    pub octave_span: u8,
    pub base_octave_shift: i8,
    pub gate_bp: u16,
    pub min_gate_bp: u16,
    pub max_gate_bp: u16,
    pub step_ticks: u32,
    pub swing_bp: i16,
    pub max_latch_notes: usize,
    pub random_seed: u64,
}

impl Default for ArpSpec {
    fn default() -> Self {
        Self {
            latch_mode: LatchMode::Hold,
            step_order: StepOrder::Up,
            octave_span: 1,
            base_octave_shift: 0,
            gate_bp: 7_500,
            min_gate_bp: MIN_GATE_BP,
            max_gate_bp: FULL_GATE_BP,
            step_ticks: 240,
            swing_bp: 0,
            max_latch_notes: 16,
            random_seed: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatchState {
    mode: LatchMode,
    max_notes: usize,
    held_notes: BTreeMap<u8, NoteEntry>,
    latched_notes: BTreeMap<u8, NoteEntry>,
    play_sequence: Vec<u8>,
    next_index: u64,
}

impl LatchState {
    pub fn new(mode: LatchMode, max_notes: usize) -> Result<Self, ArpConfigError> {
        if max_notes == 0 || max_notes > MAX_LATCH_NOTES_LIMIT {
            return Err(ArpConfigError::LatchLimitOutOfRange { limit: max_notes });
        }
        Ok(Self {
            mode,
            max_notes,
            held_notes: BTreeMap::new(),
            latched_notes: BTreeMap::new(),
            play_sequence: Vec::new(),
            next_index: 0,
        })
    }

    pub fn mode(&self) -> LatchMode {
        self.mode
    }

    pub fn max_notes(&self) -> usize {
        self.max_notes
    }

    pub fn note_on(&mut self, note: u8, velocity: u8) -> Result<(), ArpConfigError> {
        if note > MAX_MIDI_NOTE {
            return Err(ArpConfigError::MidiNoteOutOfRange { note });
        }
        if velocity == 0 || velocity > MAX_MIDI_NOTE {
            return Err(ArpConfigError::VelocityOutOfRange { velocity });
        }

        let entry = NoteEntry {
            note,
            velocity,
            play_index: self.next_index,
        };
        self.next_index = self.next_index.saturating_add(1);

        match self.mode {
            LatchMode::Off => {
                if !self.held_notes.contains_key(&note) && self.held_notes.len() >= self.max_notes {
                    return Err(ArpConfigError::LatchNoteLimitExceeded {
                        count: self.held_notes.len().saturating_add(1),
                        limit: self.max_notes,
                    });
                }
                self.held_notes.insert(note, entry);
                self.latched_notes = self.held_notes.clone();
                if !self.play_sequence.contains(&note) {
                    self.play_sequence.push(note);
                }
            }
            LatchMode::Hold => {
                if self.held_notes.is_empty() {
                    self.latched_notes.clear();
                    self.play_sequence.clear();
                }
                if !self.latched_notes.contains_key(&note)
                    && self.latched_notes.len() >= self.max_notes
                {
                    return Err(ArpConfigError::LatchNoteLimitExceeded {
                        count: self.latched_notes.len().saturating_add(1),
                        limit: self.max_notes,
                    });
                }
                self.held_notes.insert(note, entry);
                self.latched_notes.insert(note, entry);
                if !self.play_sequence.contains(&note) {
                    self.play_sequence.push(note);
                }
            }
            LatchMode::Toggle => {
                self.held_notes.insert(note, entry);
                if self.latched_notes.contains_key(&note) {
                    self.latched_notes.remove(&note);
                    self.play_sequence.retain(|n| *n != note);
                } else {
                    if self.latched_notes.len() >= self.max_notes {
                        return Err(ArpConfigError::LatchNoteLimitExceeded {
                            count: self.latched_notes.len().saturating_add(1),
                            limit: self.max_notes,
                        });
                    }
                    self.latched_notes.insert(note, entry);
                    self.play_sequence.push(note);
                }
            }
            LatchMode::Add => {
                if !self.latched_notes.contains_key(&note)
                    && self.latched_notes.len() >= self.max_notes
                {
                    return Err(ArpConfigError::LatchNoteLimitExceeded {
                        count: self.latched_notes.len().saturating_add(1),
                        limit: self.max_notes,
                    });
                }
                self.held_notes.insert(note, entry);
                self.latched_notes.insert(note, entry);
                if !self.play_sequence.contains(&note) {
                    self.play_sequence.push(note);
                }
            }
        }

        Ok(())
    }

    pub fn note_off(&mut self, note: u8) {
        self.held_notes.remove(&note);
        if self.mode == LatchMode::Off {
            self.latched_notes.remove(&note);
            self.play_sequence.retain(|n| *n != note);
        }
    }

    pub fn clear_latch(&mut self) {
        self.held_notes.clear();
        self.latched_notes.clear();
        self.play_sequence.clear();
    }

    pub fn active_count(&self) -> usize {
        self.latched_notes.len()
    }

    pub fn active_notes(&self) -> Vec<NoteEntry> {
        self.latched_notes.values().copied().collect()
    }

    pub fn active_as_played(&self) -> Vec<NoteEntry> {
        let mut out = Vec::with_capacity(self.play_sequence.len());
        for note in &self.play_sequence {
            if let Some(entry) = self.latched_notes.get(note) {
                out.push(*entry);
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpStepEvent {
    pub step_index: usize,
    pub note: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub gate_ticks: u64,
    pub gate_bp: u16,
    pub octave_index: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpValidationReport {
    pub expanded_note_count: usize,
    pub min_note: u8,
    pub max_note: u8,
    pub effective_gate_ticks: u64,
    pub is_legato_overlap: bool,
    pub unique_pitch_classes: BTreeSet<u8>,
    pub cycle_length: usize,
}

pub fn validate_gate_ratio(
    gate_bp: u16,
    min_gate_bp: u16,
    max_gate_bp: u16,
) -> Result<(), ArpConfigError> {
    if min_gate_bp < MIN_GATE_BP || max_gate_bp > MAX_GATE_BP {
        return Err(ArpConfigError::GateRatioOutOfRange {
            gate_bp,
            min_bp: MIN_GATE_BP,
            max_bp: MAX_GATE_BP,
        });
    }
    if min_gate_bp > max_gate_bp {
        return Err(ArpConfigError::GateFloorExceedsCeiling {
            min_gate_bp,
            max_gate_bp,
        });
    }
    if gate_bp < min_gate_bp || gate_bp > max_gate_bp {
        return Err(ArpConfigError::GateRatioOutOfRange {
            gate_bp,
            min_bp: min_gate_bp,
            max_bp: max_gate_bp,
        });
    }
    Ok(())
}

pub fn validate_arp_spec(spec: &ArpSpec) -> Result<(), ArpConfigError> {
    if spec.octave_span < MIN_OCTAVE_SPAN || spec.octave_span > MAX_OCTAVE_SPAN {
        return Err(ArpConfigError::OctaveSpanOutOfRange {
            octaves: spec.octave_span,
        });
    }
    if spec.base_octave_shift < MIN_OCTAVE_SHIFT || spec.base_octave_shift > MAX_OCTAVE_SHIFT {
        return Err(ArpConfigError::OctaveOffsetOutOfRange {
            base_note: 0,
            octave_shift: spec.base_octave_shift,
        });
    }
    validate_gate_ratio(spec.gate_bp, spec.min_gate_bp, spec.max_gate_bp)?;
    if spec.step_ticks == 0 {
        return Err(ArpConfigError::BaseStepTicksZero);
    }
    if spec.swing_bp < MIN_SWING_BP || spec.swing_bp > MAX_SWING_BP {
        return Err(ArpConfigError::InvalidSwingBp {
            swing_bp: spec.swing_bp,
        });
    }
    if spec.max_latch_notes == 0 || spec.max_latch_notes > MAX_LATCH_NOTES_LIMIT {
        return Err(ArpConfigError::LatchLimitOutOfRange {
            limit: spec.max_latch_notes,
        });
    }
    if spec.step_order == StepOrder::RandomSeeded && spec.random_seed == 0 {
        return Err(ArpConfigError::ZeroSeedForRandom);
    }
    Ok(())
}

pub fn compute_gate_ticks(step_ticks: u32, gate_bp: u16) -> Result<u64, ArpConfigError> {
    if step_ticks == 0 {
        return Err(ArpConfigError::BaseStepTicksZero);
    }
    let numerator = u64::from(step_ticks)
        .checked_mul(u64::from(gate_bp))
        .ok_or(ArpConfigError::ArithmeticOverflow)?;
    let raw = numerator / u64::from(FULL_GATE_BP);
    Ok(raw.max(1))
}

pub fn expand_octaves(
    notes: &[NoteEntry],
    octave_span: u8,
    base_octave_shift: i8,
) -> Result<Vec<(NoteEntry, u8)>, ArpConfigError> {
    if notes.is_empty() {
        return Err(ArpConfigError::EmptyHeldNotes);
    }
    if !(MIN_OCTAVE_SPAN..=MAX_OCTAVE_SPAN).contains(&octave_span) {
        return Err(ArpConfigError::OctaveSpanOutOfRange {
            octaves: octave_span,
        });
    }
    if !(MIN_OCTAVE_SHIFT..=MAX_OCTAVE_SHIFT).contains(&base_octave_shift) {
        return Err(ArpConfigError::OctaveOffsetOutOfRange {
            base_note: notes[0].note,
            octave_shift: base_octave_shift,
        });
    }

    let capacity = notes
        .len()
        .checked_mul(usize::from(octave_span))
        .ok_or(ArpConfigError::ArithmeticOverflow)?;
    let mut expanded = Vec::with_capacity(capacity);

    for oct in 0..octave_span {
        let total_shift = i16::from(base_octave_shift)
            .checked_add(i16::from(oct))
            .ok_or(ArpConfigError::ArithmeticOverflow)?;
        let semitones = total_shift
            .checked_mul(12)
            .ok_or(ArpConfigError::ArithmeticOverflow)?;

        for entry in notes {
            if entry.note > MAX_MIDI_NOTE {
                return Err(ArpConfigError::MidiNoteOutOfRange { note: entry.note });
            }
            if entry.velocity == 0 || entry.velocity > MAX_MIDI_NOTE {
                return Err(ArpConfigError::VelocityOutOfRange {
                    velocity: entry.velocity,
                });
            }
            let shifted = i16::from(entry.note)
                .checked_add(semitones)
                .ok_or(ArpConfigError::ArithmeticOverflow)?;
            if !(0..=i16::from(MAX_MIDI_NOTE)).contains(&shifted) {
                let shift_i8 = i8::try_from(total_shift).unwrap_or(base_octave_shift);
                return Err(ArpConfigError::OctaveOffsetOutOfRange {
                    base_note: entry.note,
                    octave_shift: shift_i8,
                });
            }
            let shifted_note =
                u8::try_from(shifted).map_err(|_| ArpConfigError::OctaveOffsetOutOfRange {
                    base_note: entry.note,
                    octave_shift: base_octave_shift,
                })?;
            expanded.push((
                NoteEntry {
                    note: shifted_note,
                    velocity: entry.velocity,
                    play_index: entry.play_index,
                },
                oct,
            ));
        }
    }

    Ok(expanded)
}

fn xorshift64_next(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

fn build_up_down_cycle(base: &[(NoteEntry, u8)], inclusive: bool) -> Vec<(NoteEntry, u8)> {
    let mut out = base.to_vec();
    if base.len() <= 1 {
        return out;
    }
    if inclusive {
        for item in base.iter().rev() {
            out.push(*item);
        }
    } else {
        for item in base.iter().rev().skip(1).take(base.len() - 2) {
            out.push(*item);
        }
    }
    out
}

fn build_converge_cycle(base: &[(NoteEntry, u8)]) -> Vec<(NoteEntry, u8)> {
    let mut out = Vec::with_capacity(base.len());
    let mut left = 0usize;
    let mut right = base.len();
    let mut take_left = true;
    while left < right {
        if take_left {
            out.push(base[left]);
            left += 1;
        } else {
            right -= 1;
            out.push(base[right]);
        }
        take_left = !take_left;
    }
    out
}

fn build_diverge_cycle(base: &[(NoteEntry, u8)]) -> Vec<(NoteEntry, u8)> {
    let mut out = build_converge_cycle(base);
    out.reverse();
    out
}

pub fn build_ordered_cycle(
    entries: &[(NoteEntry, u8)],
    order: StepOrder,
    seed: u64,
) -> Result<Vec<(NoteEntry, u8)>, ArpConfigError> {
    if entries.is_empty() {
        return Err(ArpConfigError::EmptyHeldNotes);
    }

    let mut sorted = entries.to_vec();
    if order != StepOrder::AsPlayed {
        sorted.sort_by_key(|(entry, oct)| (entry.note, *oct, entry.play_index));
    }

    let cycle = match order {
        StepOrder::Up | StepOrder::AsPlayed => sorted,
        StepOrder::Down => {
            sorted.reverse();
            sorted
        }
        StepOrder::UpDownInclusive => build_up_down_cycle(&sorted, true),
        StepOrder::UpDownExclusive => build_up_down_cycle(&sorted, false),
        StepOrder::DownUpInclusive => {
            sorted.reverse();
            build_up_down_cycle(&sorted, true)
        }
        StepOrder::DownUpExclusive => {
            sorted.reverse();
            build_up_down_cycle(&sorted, false)
        }
        StepOrder::Converge => build_converge_cycle(&sorted),
        StepOrder::Diverge => build_diverge_cycle(&sorted),
        StepOrder::RandomSeeded => {
            if seed == 0 {
                return Err(ArpConfigError::ZeroSeedForRandom);
            }
            let mut rng = seed;
            let mut shuffled = sorted;
            for i in (1..shuffled.len()).rev() {
                let bound = (i + 1) as u64;
                let j = (xorshift64_next(&mut rng) % bound) as usize;
                shuffled.swap(i, j);
            }
            shuffled
        }
    };

    Ok(cycle)
}

fn compute_swing_offset(step_index: usize, step_ticks: u32, swing_bp: i16) -> i64 {
    if step_index % 2 == 1 {
        (i64::from(step_ticks) * i64::from(swing_bp)) / i64::from(FULL_GATE_BP)
    } else {
        0
    }
}

pub fn build_arp_schedule(
    spec: &ArpSpec,
    latch: &LatchState,
    total_steps: usize,
) -> Result<Vec<ArpStepEvent>, ArpConfigError> {
    validate_arp_spec(spec)?;
    if total_steps == 0 || total_steps > MAX_TOTAL_STEPS {
        return Err(ArpConfigError::StepCountOutOfRange { steps: total_steps });
    }
    if latch.active_count() > spec.max_latch_notes {
        return Err(ArpConfigError::LatchNoteLimitExceeded {
            count: latch.active_count(),
            limit: spec.max_latch_notes,
        });
    }

    let base_notes = match spec.step_order {
        StepOrder::AsPlayed => latch.active_as_played(),
        _ => latch.active_notes(),
    };
    let expanded = expand_octaves(&base_notes, spec.octave_span, spec.base_octave_shift)?;
    let cycle = build_ordered_cycle(&expanded, spec.step_order, spec.random_seed)?;
    let gate_ticks = compute_gate_ticks(spec.step_ticks, spec.gate_bp)?;

    let mut events = Vec::with_capacity(total_steps);
    for step_index in 0..total_steps {
        let (entry, octave_index) = cycle[step_index % cycle.len()];
        let base_tick = (step_index as u64)
            .checked_mul(u64::from(spec.step_ticks))
            .ok_or(ArpConfigError::ArithmeticOverflow)?;
        let swing_offset = compute_swing_offset(step_index, spec.step_ticks, spec.swing_bp);
        let start_tick = if swing_offset >= 0 {
            base_tick.saturating_add(swing_offset as u64)
        } else {
            base_tick.saturating_sub(swing_offset.unsigned_abs())
        };
        events.push(ArpStepEvent {
            step_index,
            note: entry.note,
            velocity: entry.velocity,
            start_tick,
            gate_ticks,
            gate_bp: spec.gate_bp,
            octave_index,
        });
    }

    Ok(events)
}

pub fn validate_arp_state(
    spec: &ArpSpec,
    latch: &LatchState,
) -> Result<ArpValidationReport, ArpConfigError> {
    validate_arp_spec(spec)?;
    if latch.active_count() > spec.max_latch_notes {
        return Err(ArpConfigError::LatchNoteLimitExceeded {
            count: latch.active_count(),
            limit: spec.max_latch_notes,
        });
    }

    let base_notes = match spec.step_order {
        StepOrder::AsPlayed => latch.active_as_played(),
        _ => latch.active_notes(),
    };
    let expanded = expand_octaves(&base_notes, spec.octave_span, spec.base_octave_shift)?;
    let cycle = build_ordered_cycle(&expanded, spec.step_order, spec.random_seed)?;
    let effective_gate_ticks = compute_gate_ticks(spec.step_ticks, spec.gate_bp)?;

    let mut min_note = MAX_MIDI_NOTE;
    let mut max_note = 0u8;
    let mut unique_pitch_classes = BTreeSet::new();
    for (entry, _) in &expanded {
        min_note = min_note.min(entry.note);
        max_note = max_note.max(entry.note);
        unique_pitch_classes.insert(entry.note % 12);
    }

    Ok(ArpValidationReport {
        expanded_note_count: expanded.len(),
        min_note,
        max_note,
        effective_gate_ticks,
        is_legato_overlap: spec.gate_bp > FULL_GATE_BP,
        unique_pitch_classes,
        cycle_length: cycle.len(),
    })
}

#[cfg(test)]
mod tests;
