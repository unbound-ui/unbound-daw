use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_OCTAVE_SPAN: u8 = 1;
const MAX_OCTAVE_SPAN: u8 = 4;
const MIN_GATE_RATIO_BPS: u16 = 1_000;
const MAX_GATE_RATIO_BPS: u16 = 10_000;
const MIN_MAX_LATCHED_NOTES: usize = 1;
const MAX_MAX_LATCHED_NOTES: usize = 32;
const MAX_MIDI_NOTE: u8 = 127;
const SEMITONES_PER_OCTAVE: u8 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpOrderMode {
    Up,
    Down,
    UpDown,
    AsPlayed,
}

impl ArpOrderMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "上行",
            Self::Down => "下行",
            Self::UpDown => "往返",
            Self::AsPlayed => "按序",
        }
    }

    pub fn is_bidirectional(self) -> bool {
        matches!(self, Self::UpDown)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LatchMode {
    Off,
    Hold,
    Toggle,
}

impl LatchMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Hold => "锁定",
            Self::Toggle => "切换",
        }
    }

    pub fn retains_after_release(self) -> bool {
        !matches!(self, Self::Off)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpConfig {
    pub order: ArpOrderMode,
    pub latch: LatchMode,
    pub octave_span: u8,
    pub gate_ratio_bps: u16,
    pub max_latched_notes: usize,
}

impl Default for ArpConfig {
    fn default() -> Self {
        Self {
            order: ArpOrderMode::Up,
            latch: LatchMode::Hold,
            octave_span: 1,
            gate_ratio_bps: 5_000,
            max_latched_notes: 16,
        }
    }
}

impl ArpConfig {
    pub fn validate(&self) -> Result<(), ArpSpecError> {
        if !(MIN_OCTAVE_SPAN..=MAX_OCTAVE_SPAN).contains(&self.octave_span) {
            return Err(ArpSpecError::InvalidOctaveSpan {
                value: self.octave_span,
            });
        }
        if !(MIN_GATE_RATIO_BPS..=MAX_GATE_RATIO_BPS).contains(&self.gate_ratio_bps) {
            return Err(ArpSpecError::InvalidGateRatioBps {
                value: self.gate_ratio_bps,
            });
        }
        if !(MIN_MAX_LATCHED_NOTES..=MAX_MAX_LATCHED_NOTES).contains(&self.max_latched_notes) {
            return Err(ArpSpecError::InvalidMaxLatchedNotes {
                value: self.max_latched_notes,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArpSpecError {
    InvalidOctaveSpan { value: u8 },
    InvalidGateRatioBps { value: u16 },
    InvalidMaxLatchedNotes { value: usize },
    InvalidMidiNote { note: u8 },
    CapacityExceeded { max: usize },
    EmptyInput,
}

impl fmt::Display for ArpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOctaveSpan { value } => {
                write!(
                    f,
                    "八度跨度超出范围：{value}，合法区间为 {MIN_OCTAVE_SPAN}..={MAX_OCTAVE_SPAN}"
                )
            }
            Self::InvalidGateRatioBps { value } => {
                write!(
                    f,
                    "门限比例超出范围：{value}，合法区间为 {MIN_GATE_RATIO_BPS}..={MAX_GATE_RATIO_BPS}"
                )
            }
            Self::InvalidMaxLatchedNotes { value } => {
                write!(
                    f,
                    "锁定音符上限超出范围：{value}，合法区间为 {MIN_MAX_LATCHED_NOTES}..={MAX_MAX_LATCHED_NOTES}"
                )
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "无效的音符编号：{note}，必须不大于 {MAX_MIDI_NOTE}")
            }
            Self::CapacityExceeded { max } => {
                write!(f, "锁定缓冲已满，最多仅支持 {max} 个音符")
            }
            Self::EmptyInput => write!(f, "音符输入列表不能为空"),
        }
    }
}

impl std::error::Error for ArpSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpStep {
    pub step_index: usize,
    pub source_note: u8,
    pub output_note: u8,
    pub octave_offset: u8,
    pub gate_ratio_bps: u16,
}

impl ArpStep {
    pub fn gate_ticks(&self, step_ticks: u32) -> Result<u32, ArpSpecError> {
        step_gate_ticks(step_ticks, self.gate_ratio_bps)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatchBuffer {
    order_seq: BTreeMap<u8, u64>,
    held: BTreeSet<u8>,
    next_seq: u64,
    max_notes: usize,
}

impl LatchBuffer {
    pub fn new(max_notes: usize) -> Result<Self, ArpSpecError> {
        if !(MIN_MAX_LATCHED_NOTES..=MAX_MAX_LATCHED_NOTES).contains(&max_notes) {
            return Err(ArpSpecError::InvalidMaxLatchedNotes { value: max_notes });
        }
        Ok(Self {
            order_seq: BTreeMap::new(),
            held: BTreeSet::new(),
            next_seq: 0,
            max_notes,
        })
    }

    pub fn note_on(&mut self, note: u8, mode: LatchMode) -> Result<(), ArpSpecError> {
        validate_midi_note(note)?;
        match mode {
            LatchMode::Off => {
                if !self.order_seq.contains_key(&note) && self.order_seq.len() >= self.max_notes {
                    return Err(ArpSpecError::CapacityExceeded {
                        max: self.max_notes,
                    });
                }
                self.held.insert(note);
                self.insert_preserving_seq(note);
            }
            LatchMode::Hold => {
                if self.held.is_empty() && !self.order_seq.is_empty() {
                    self.order_seq.clear();
                }
                if !self.order_seq.contains_key(&note) && self.order_seq.len() >= self.max_notes {
                    return Err(ArpSpecError::CapacityExceeded {
                        max: self.max_notes,
                    });
                }
                self.held.insert(note);
                self.insert_preserving_seq(note);
            }
            LatchMode::Toggle => {
                if self.order_seq.contains_key(&note) {
                    self.order_seq.remove(&note);
                    self.held.remove(&note);
                } else {
                    if self.order_seq.len() >= self.max_notes {
                        return Err(ArpSpecError::CapacityExceeded {
                            max: self.max_notes,
                        });
                    }
                    self.held.insert(note);
                    self.insert_preserving_seq(note);
                }
            }
        }
        Ok(())
    }

    pub fn note_off(&mut self, note: u8, mode: LatchMode) {
        self.held.remove(&note);
        if matches!(mode, LatchMode::Off) {
            self.order_seq.remove(&note);
        }
    }

    pub fn clear(&mut self) {
        self.order_seq.clear();
        self.held.clear();
    }

    pub fn active_count(&self) -> usize {
        self.order_seq.len()
    }

    pub fn held_count(&self) -> usize {
        self.held.len()
    }

    pub fn snapshot_as_played(&self) -> Vec<u8> {
        let mut pairs: BTreeMap<u64, u8> = BTreeMap::new();
        for (&note, &seq) in &self.order_seq {
            pairs.insert(seq, note);
        }
        pairs.into_values().collect()
    }

    pub fn snapshot_sorted_asc(&self) -> Vec<u8> {
        self.order_seq.keys().copied().collect()
    }

    fn insert_preserving_seq(&mut self, note: u8) {
        if !self.order_seq.contains_key(&note) {
            let seq = self.next_seq;
            self.next_seq = self.next_seq.saturating_add(1);
            self.order_seq.insert(note, seq);
        }
    }
}

pub fn validate_midi_note(note: u8) -> Result<(), ArpSpecError> {
    if note > MAX_MIDI_NOTE {
        return Err(ArpSpecError::InvalidMidiNote { note });
    }
    Ok(())
}

pub fn step_gate_ticks(step_ticks: u32, gate_ratio_bps: u16) -> Result<u32, ArpSpecError> {
    if !(MIN_GATE_RATIO_BPS..=MAX_GATE_RATIO_BPS).contains(&gate_ratio_bps) {
        return Err(ArpSpecError::InvalidGateRatioBps {
            value: gate_ratio_bps,
        });
    }
    if step_ticks == 0 {
        return Ok(0);
    }
    let scaled = (u64::from(step_ticks) * u64::from(gate_ratio_bps)) / 10_000;
    let clamped = scaled.max(1);
    Ok(clamped.min(u64::from(step_ticks)) as u32)
}

pub fn build_base_order(notes: &[u8], mode: ArpOrderMode) -> Result<Vec<u8>, ArpSpecError> {
    if notes.is_empty() {
        return Err(ArpSpecError::EmptyInput);
    }
    for &note in notes {
        validate_midi_note(note)?;
    }

    match mode {
        ArpOrderMode::Up => {
            let unique: BTreeSet<u8> = notes.iter().copied().collect();
            Ok(unique.into_iter().collect())
        }
        ArpOrderMode::Down => {
            let unique: BTreeSet<u8> = notes.iter().copied().collect();
            Ok(unique.into_iter().rev().collect())
        }
        ArpOrderMode::UpDown => {
            let unique: BTreeSet<u8> = notes.iter().copied().collect();
            let asc: Vec<u8> = unique.into_iter().collect();
            if asc.len() <= 2 {
                return Ok(asc);
            }
            let mut result = Vec::with_capacity(asc.len() * 2 - 2);
            result.extend_from_slice(&asc);
            for &note in asc.iter().rev().skip(1).take(asc.len() - 2) {
                result.push(note);
            }
            Ok(result)
        }
        ArpOrderMode::AsPlayed => {
            let mut seen = BTreeSet::new();
            let mut ordered = Vec::with_capacity(notes.len());
            for &note in notes {
                if seen.insert(note) {
                    ordered.push(note);
                }
            }
            Ok(ordered)
        }
    }
}

pub fn expand_with_octaves(
    base_order: &[u8],
    octave_span: u8,
    gate_ratio_bps: u16,
) -> Result<Vec<ArpStep>, ArpSpecError> {
    if base_order.is_empty() {
        return Err(ArpSpecError::EmptyInput);
    }
    if !(MIN_OCTAVE_SPAN..=MAX_OCTAVE_SPAN).contains(&octave_span) {
        return Err(ArpSpecError::InvalidOctaveSpan { value: octave_span });
    }
    if !(MIN_GATE_RATIO_BPS..=MAX_GATE_RATIO_BPS).contains(&gate_ratio_bps) {
        return Err(ArpSpecError::InvalidGateRatioBps {
            value: gate_ratio_bps,
        });
    }
    for &note in base_order {
        validate_midi_note(note)?;
    }

    let total = base_order.len() * usize::from(octave_span);
    let mut steps = Vec::with_capacity(total);
    let mut index = 0usize;
    for octave_offset in 0..octave_span {
        let shift = octave_offset.saturating_mul(SEMITONES_PER_OCTAVE);
        for &source_note in base_order {
            let output_note = source_note.saturating_add(shift).min(MAX_MIDI_NOTE);
            steps.push(ArpStep {
                step_index: index,
                source_note,
                output_note,
                octave_offset,
                gate_ratio_bps,
            });
            index = index.saturating_add(1);
        }
    }
    Ok(steps)
}

pub fn build_sequence(notes: &[u8], config: &ArpConfig) -> Result<Vec<ArpStep>, ArpSpecError> {
    config.validate()?;
    let base_order = build_base_order(notes, config.order)?;
    expand_with_octaves(&base_order, config.octave_span, config.gate_ratio_bps)
}

#[cfg(test)]
mod tests;
