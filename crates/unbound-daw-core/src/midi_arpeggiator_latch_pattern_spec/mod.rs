use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MAX_MIDI_NOTE: u8 = 127;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_OCTAVE_SPAN: u8 = 1;
const MAX_OCTAVE_SPAN: u8 = 4;
const MIN_GATE_PERMILLE: u16 = 1;
const MAX_GATE_PERMILLE: u16 = 1000;
const MIN_SWING_PERMILLE: u16 = 500;
const MAX_SWING_PERMILLE: u16 = 750;
const MIN_TRANSPOSE_SEMITONES: i8 = -48;
const MAX_TRANSPOSE_SEMITONES: i8 = 48;
const MAX_LATCHED_NOTES: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArpeggiatorSpecError {
    InvalidMidiNote { note: u8 },
    InvalidVelocity { velocity: u8 },
    InvalidOctaveSpan { octave_span: u8 },
    InvalidGateLengthPermille { gate_permille: u16 },
    InvalidStepTicks { step_ticks: u64 },
    InvalidStepCount { step_count: usize },
    InvalidTransposeSemitones { semitones: i8 },
    InvalidSwingPermille { swing_permille: u16 },
    CapacityExceeded { max_notes: usize },
}

impl fmt::Display for ArpeggiatorSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音高超出合法范围 0..=127：{}", note)
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "MIDI 力度超出合法范围 1..=127：{}", velocity)
            }
            Self::InvalidOctaveSpan { octave_span } => {
                write!(f, "八度跨度超出合法范围 1..=4：{}", octave_span)
            }
            Self::InvalidGateLengthPermille { gate_permille } => {
                write!(
                    f,
                    "门限占空比千分比超出合法范围 1..=1000：{}",
                    gate_permille
                )
            }
            Self::InvalidStepTicks { step_ticks } => {
                write!(f, "步进时长 tick 必须大于 0，当前为 {}", step_ticks)
            }
            Self::InvalidStepCount { step_count } => {
                write!(f, "步进数量必须大于 0，当前为 {}", step_count)
            }
            Self::InvalidTransposeSemitones { semitones } => {
                write!(f, "移调半音数超出合法范围 -48..=48：{}", semitones)
            }
            Self::InvalidSwingPermille { swing_permille } => {
                write!(
                    f,
                    "摇摆偏移千分比超出合法范围 500..=750：{}",
                    swing_permille
                )
            }
            Self::CapacityExceeded { max_notes } => {
                write!(f, "保持锁定音符数量已达上限 {}", max_notes)
            }
        }
    }
}

impl Error for ArpeggiatorSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteSortOrder {
    PitchAscending,
    PitchDescending,
    InputOrder,
    InputOrderReverse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArpPatternMode {
    Up,
    Down,
    UpDown,
    UpDownInclusive,
    Converge,
    Diverge,
    Chord,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LatchMode {
    Off,
    ReplaceOnNewChord,
    Append,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OctaveOrder {
    Ascending,
    Descending,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArpeggiatorConfig {
    pub sort_order: NoteSortOrder,
    pub pattern_mode: ArpPatternMode,
    pub latch_mode: LatchMode,
    pub octave_span: u8,
    pub octave_order: OctaveOrder,
    pub gate_permille: u16,
    pub step_ticks: u64,
    pub swing_permille: u16,
    pub transpose_semitones: i8,
    pub retrigger_on_new_chord: bool,
}

impl Default for ArpeggiatorConfig {
    fn default() -> Self {
        Self {
            sort_order: NoteSortOrder::PitchAscending,
            pattern_mode: ArpPatternMode::Up,
            latch_mode: LatchMode::Off,
            octave_span: 1,
            octave_order: OctaveOrder::Ascending,
            gate_permille: 800,
            step_ticks: 240,
            swing_permille: 500,
            transpose_semitones: 0,
            retrigger_on_new_chord: true,
        }
    }
}

impl ArpeggiatorConfig {
    pub fn validate(&self) -> Result<(), ArpeggiatorSpecError> {
        if self.octave_span < MIN_OCTAVE_SPAN || self.octave_span > MAX_OCTAVE_SPAN {
            return Err(ArpeggiatorSpecError::InvalidOctaveSpan {
                octave_span: self.octave_span,
            });
        }
        if self.gate_permille < MIN_GATE_PERMILLE || self.gate_permille > MAX_GATE_PERMILLE {
            return Err(ArpeggiatorSpecError::InvalidGateLengthPermille {
                gate_permille: self.gate_permille,
            });
        }
        if self.step_ticks == 0 {
            return Err(ArpeggiatorSpecError::InvalidStepTicks {
                step_ticks: self.step_ticks,
            });
        }
        if self.swing_permille < MIN_SWING_PERMILLE || self.swing_permille > MAX_SWING_PERMILLE {
            return Err(ArpeggiatorSpecError::InvalidSwingPermille {
                swing_permille: self.swing_permille,
            });
        }
        if self.transpose_semitones < MIN_TRANSPOSE_SEMITONES
            || self.transpose_semitones > MAX_TRANSPOSE_SEMITONES
        {
            return Err(ArpeggiatorSpecError::InvalidTransposeSemitones {
                semitones: self.transpose_semitones,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldNote {
    pub note: u8,
    pub velocity: u8,
    pub order_seq: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatchSnapshot {
    pub latch_mode: LatchMode,
    pub physical_notes: Vec<HeldNote>,
    pub active_notes: Vec<HeldNote>,
    pub awaiting_new_chord_replace: bool,
    pub step_cursor: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpandedStepNote {
    pub note: u8,
    pub velocity: u8,
    pub octave_offset: i8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArpStepEvent {
    pub step_index: usize,
    pub note: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub end_tick: u64,
    pub octave_offset: i8,
    pub is_chord_unison: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArpStepBatch {
    pub step_index: usize,
    pub start_tick: u64,
    pub step_duration_ticks: u64,
    pub events: Vec<ArpStepEvent>,
}

#[derive(Clone, Debug)]
pub struct ArpeggiatorLatchEngine {
    config: ArpeggiatorConfig,
    next_order_seq: u64,
    physical_held: BTreeMap<u8, HeldNote>,
    latched_pool: BTreeMap<u8, HeldNote>,
    awaiting_new_chord_replace: bool,
    step_cursor: usize,
}

impl ArpeggiatorLatchEngine {
    pub fn new(config: ArpeggiatorConfig) -> Result<Self, ArpeggiatorSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            next_order_seq: 0,
            physical_held: BTreeMap::new(),
            latched_pool: BTreeMap::new(),
            awaiting_new_chord_replace: false,
            step_cursor: 0,
        })
    }

    pub fn config(&self) -> &ArpeggiatorConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: ArpeggiatorConfig) -> Result<(), ArpeggiatorSpecError> {
        config.validate()?;
        let prev_mode = self.config.latch_mode;
        let next_mode = config.latch_mode;
        self.config = config;

        if prev_mode != next_mode {
            match next_mode {
                LatchMode::Off => {
                    self.latched_pool = self.physical_held.clone();
                    self.awaiting_new_chord_replace = false;
                    if self.latched_pool.is_empty() {
                        self.step_cursor = 0;
                    }
                }
                LatchMode::ReplaceOnNewChord => {
                    if prev_mode == LatchMode::Off {
                        self.latched_pool = self.physical_held.clone();
                    }
                    self.awaiting_new_chord_replace =
                        self.physical_held.is_empty() && !self.latched_pool.is_empty();
                }
                LatchMode::Append => {
                    if prev_mode == LatchMode::Off {
                        self.latched_pool = self.physical_held.clone();
                    }
                    self.awaiting_new_chord_replace = false;
                }
            }
        }
        Ok(())
    }

    pub fn note_on(&mut self, note: u8, velocity: u8) -> Result<(), ArpeggiatorSpecError> {
        validate_midi_note(note)?;
        validate_velocity(velocity)?;

        let was_physically_empty = self.physical_held.is_empty();
        let seq = self.alloc_order_seq();
        let entry = HeldNote {
            note,
            velocity,
            order_seq: seq,
        };

        match self.config.latch_mode {
            LatchMode::Off => {
                if !self.physical_held.contains_key(&note)
                    && self.physical_held.len() >= MAX_LATCHED_NOTES
                {
                    return Err(ArpeggiatorSpecError::CapacityExceeded {
                        max_notes: MAX_LATCHED_NOTES,
                    });
                }
                self.physical_held.insert(note, entry);
                self.latched_pool.insert(note, entry);
                self.awaiting_new_chord_replace = false;
                if was_physically_empty && self.config.retrigger_on_new_chord {
                    self.step_cursor = 0;
                }
            }
            LatchMode::ReplaceOnNewChord => {
                if self.awaiting_new_chord_replace {
                    self.latched_pool.clear();
                    self.awaiting_new_chord_replace = false;
                    if self.config.retrigger_on_new_chord {
                        self.step_cursor = 0;
                    }
                }
                if !self.latched_pool.contains_key(&note)
                    && self.latched_pool.len() >= MAX_LATCHED_NOTES
                {
                    return Err(ArpeggiatorSpecError::CapacityExceeded {
                        max_notes: MAX_LATCHED_NOTES,
                    });
                }
                self.physical_held.insert(note, entry);
                if let Some(existing) = self.latched_pool.get_mut(&note) {
                    existing.velocity = velocity;
                } else {
                    self.latched_pool.insert(note, entry);
                }
            }
            LatchMode::Append => {
                if !self.latched_pool.contains_key(&note)
                    && self.latched_pool.len() >= MAX_LATCHED_NOTES
                {
                    return Err(ArpeggiatorSpecError::CapacityExceeded {
                        max_notes: MAX_LATCHED_NOTES,
                    });
                }
                self.physical_held.insert(note, entry);
                if let Some(existing) = self.latched_pool.get_mut(&note) {
                    existing.velocity = velocity;
                } else {
                    self.latched_pool.insert(note, entry);
                }
                self.awaiting_new_chord_replace = false;
            }
        }
        Ok(())
    }

    pub fn note_off(&mut self, note: u8) -> Result<bool, ArpeggiatorSpecError> {
        validate_midi_note(note)?;
        let removed_physical = self.physical_held.remove(&note).is_some();

        match self.config.latch_mode {
            LatchMode::Off => {
                self.latched_pool.remove(&note);
                if self.latched_pool.is_empty() {
                    self.step_cursor = 0;
                }
            }
            LatchMode::ReplaceOnNewChord => {
                if self.physical_held.is_empty() && !self.latched_pool.is_empty() {
                    self.awaiting_new_chord_replace = true;
                }
            }
            LatchMode::Append => {
                self.awaiting_new_chord_replace = false;
            }
        }
        Ok(removed_physical)
    }

    pub fn toggle_latched_note(
        &mut self,
        note: u8,
        velocity: u8,
    ) -> Result<bool, ArpeggiatorSpecError> {
        validate_midi_note(note)?;
        validate_velocity(velocity)?;

        if self.latched_pool.remove(&note).is_some() {
            self.physical_held.remove(&note);
            if self.latched_pool.is_empty() {
                self.awaiting_new_chord_replace = false;
                self.step_cursor = 0;
            }
            return Ok(false);
        }

        if self.latched_pool.len() >= MAX_LATCHED_NOTES {
            return Err(ArpeggiatorSpecError::CapacityExceeded {
                max_notes: MAX_LATCHED_NOTES,
            });
        }
        let seq = self.alloc_order_seq();
        let entry = HeldNote {
            note,
            velocity,
            order_seq: seq,
        };
        self.latched_pool.insert(note, entry);
        if self.config.latch_mode == LatchMode::Off {
            self.physical_held.insert(note, entry);
        }
        Ok(true)
    }

    pub fn clear_latch(&mut self) {
        self.physical_held.clear();
        self.latched_pool.clear();
        self.awaiting_new_chord_replace = false;
        self.step_cursor = 0;
    }

    pub fn reset_cursor(&mut self) {
        self.step_cursor = 0;
    }

    pub fn step_cursor(&self) -> usize {
        self.step_cursor
    }

    pub fn snapshot(&self) -> LatchSnapshot {
        LatchSnapshot {
            latch_mode: self.config.latch_mode,
            physical_notes: sort_notes(
                self.physical_held.values().copied().collect(),
                self.config.sort_order,
            ),
            active_notes: self.ordered_base_notes(),
            awaiting_new_chord_replace: self.awaiting_new_chord_replace,
            step_cursor: self.step_cursor,
        }
    }

    pub fn ordered_base_notes(&self) -> Vec<HeldNote> {
        sort_notes(
            self.latched_pool.values().copied().collect(),
            self.config.sort_order,
        )
    }

    pub fn expanded_pitch_pool(&self) -> Vec<ExpandedStepNote> {
        let base_notes = self.ordered_base_notes();
        if base_notes.is_empty() {
            return Vec::new();
        }
        let mut expanded =
            Vec::with_capacity(base_notes.len() * usize::from(self.config.octave_span));
        let transpose = i16::from(self.config.transpose_semitones);

        for oct in 0..self.config.octave_span {
            let octave_offset = match self.config.octave_order {
                OctaveOrder::Ascending => match i8::try_from(oct) {
                    Ok(v) => v,
                    Err(_) => 0,
                },
                OctaveOrder::Descending => match i8::try_from(oct) {
                    Ok(v) => -v,
                    Err(_) => 0,
                },
            };
            let octave_shift = i16::from(octave_offset) * 12;
            for item in &base_notes {
                let shifted = i16::from(item.note) + octave_shift + transpose;
                if (0..=i16::from(MAX_MIDI_NOTE)).contains(&shifted) {
                    if let Ok(midi_note) = u8::try_from(shifted) {
                        expanded.push(ExpandedStepNote {
                            note: midi_note,
                            velocity: item.velocity,
                            octave_offset,
                        });
                    }
                }
            }
        }
        expanded
    }

    pub fn pattern_sequence(&self) -> Vec<Vec<ExpandedStepNote>> {
        let pool = self.expanded_pitch_pool();
        if pool.is_empty() {
            return Vec::new();
        }

        match self.config.pattern_mode {
            ArpPatternMode::Up => pool.into_iter().map(|n| vec![n]).collect(),
            ArpPatternMode::Down => pool.into_iter().rev().map(|n| vec![n]).collect(),
            ArpPatternMode::UpDown => build_up_down(&pool, false),
            ArpPatternMode::UpDownInclusive => build_up_down(&pool, true),
            ArpPatternMode::Converge => build_converge(&pool),
            ArpPatternMode::Diverge => build_diverge(&pool),
            ArpPatternMode::Chord => vec![pool],
        }
    }

    pub fn next_step_at(&mut self, start_tick: u64) -> ArpStepBatch {
        let step_index = self.step_cursor;
        let step_duration_ticks = step_duration_for_index(
            step_index,
            self.config.step_ticks,
            self.config.swing_permille,
        );
        self.emit_step_with_duration(start_tick, step_duration_ticks)
    }

    pub fn render_steps(
        &mut self,
        start_tick: u64,
        step_count: usize,
    ) -> Result<Vec<ArpStepBatch>, ArpeggiatorSpecError> {
        if step_count == 0 {
            return Err(ArpeggiatorSpecError::InvalidStepCount { step_count });
        }
        let mut batches = Vec::with_capacity(step_count);
        let mut current_tick = start_tick;

        for _ in 0..step_count {
            let step_duration_ticks = step_duration_for_index(
                self.step_cursor,
                self.config.step_ticks,
                self.config.swing_permille,
            );
            let batch = self.emit_step_with_duration(current_tick, step_duration_ticks);
            current_tick = current_tick.saturating_add(step_duration_ticks);
            batches.push(batch);
        }
        Ok(batches)
    }

    pub fn flatten_events(batches: &[ArpStepBatch]) -> Vec<ArpStepEvent> {
        let mut all = Vec::new();
        for batch in batches {
            all.extend_from_slice(&batch.events);
        }
        all.sort_by_key(|ev| (ev.start_tick, ev.step_index, ev.note, ev.octave_offset));
        all
    }

    fn emit_step_with_duration(
        &mut self,
        start_tick: u64,
        step_duration_ticks: u64,
    ) -> ArpStepBatch {
        let step_index = self.step_cursor;
        let sequence = self.pattern_sequence();
        self.step_cursor = self.step_cursor.saturating_add(1);

        if sequence.is_empty() {
            return ArpStepBatch {
                step_index,
                start_tick,
                step_duration_ticks,
                events: Vec::new(),
            };
        }

        let slot = &sequence[step_index % sequence.len()];
        let gate_ticks = compute_gate_ticks(step_duration_ticks, self.config.gate_permille);
        let end_tick = start_tick.saturating_add(gate_ticks);
        let is_chord_unison = self.config.pattern_mode == ArpPatternMode::Chord;

        let events = slot
            .iter()
            .map(|item| ArpStepEvent {
                step_index,
                note: item.note,
                velocity: item.velocity,
                start_tick,
                duration_ticks: gate_ticks,
                end_tick,
                octave_offset: item.octave_offset,
                is_chord_unison,
            })
            .collect();

        ArpStepBatch {
            step_index,
            start_tick,
            step_duration_ticks,
            events,
        }
    }

    fn alloc_order_seq(&mut self) -> u64 {
        let current = self.next_order_seq;
        self.next_order_seq = self.next_order_seq.saturating_add(1);
        current
    }
}

fn validate_midi_note(note: u8) -> Result<(), ArpeggiatorSpecError> {
    if note > MAX_MIDI_NOTE {
        return Err(ArpeggiatorSpecError::InvalidMidiNote { note });
    }
    Ok(())
}

fn validate_velocity(velocity: u8) -> Result<(), ArpeggiatorSpecError> {
    if velocity < MIN_MIDI_VELOCITY || velocity > MAX_MIDI_VELOCITY {
        return Err(ArpeggiatorSpecError::InvalidVelocity { velocity });
    }
    Ok(())
}

fn sort_notes(mut notes: Vec<HeldNote>, sort_order: NoteSortOrder) -> Vec<HeldNote> {
    match sort_order {
        NoteSortOrder::PitchAscending => {
            notes.sort_by_key(|n| (n.note, n.order_seq));
        }
        NoteSortOrder::PitchDescending => {
            notes.sort_by(|a, b| {
                b.note
                    .cmp(&a.note)
                    .then_with(|| a.order_seq.cmp(&b.order_seq))
            });
        }
        NoteSortOrder::InputOrder => {
            notes.sort_by_key(|n| (n.order_seq, n.note));
        }
        NoteSortOrder::InputOrderReverse => {
            notes.sort_by(|a, b| {
                b.order_seq
                    .cmp(&a.order_seq)
                    .then_with(|| a.note.cmp(&b.note))
            });
        }
    }
    notes
}

fn build_up_down(pool: &[ExpandedStepNote], inclusive_ends: bool) -> Vec<Vec<ExpandedStepNote>> {
    let len = pool.len();
    if len == 0 {
        return Vec::new();
    }
    if len == 1 {
        return vec![vec![pool[0]]];
    }

    let mut out = Vec::with_capacity(len * 2);
    for item in pool {
        out.push(vec![*item]);
    }
    if inclusive_ends {
        for item in pool.iter().rev() {
            out.push(vec![*item]);
        }
    } else if len > 2 {
        for idx in (1..(len - 1)).rev() {
            out.push(vec![pool[idx]]);
        }
    }
    out
}

fn build_converge(pool: &[ExpandedStepNote]) -> Vec<Vec<ExpandedStepNote>> {
    let len = pool.len();
    if len == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(len);
    let mut left = 0usize;
    let mut right = len - 1;
    while left <= right {
        out.push(vec![pool[left]]);
        if left != right {
            out.push(vec![pool[right]]);
        }
        left += 1;
        if right == 0 {
            break;
        }
        right -= 1;
    }
    out
}

fn build_diverge(pool: &[ExpandedStepNote]) -> Vec<Vec<ExpandedStepNote>> {
    let mut converged = build_converge(pool);
    converged.reverse();
    converged
}

fn step_duration_for_index(step_index: usize, base_step_ticks: u64, swing_permille: u16) -> u64 {
    if swing_permille == MIN_SWING_PERMILLE {
        return base_step_ticks;
    }
    let pair_ticks = base_step_ticks.saturating_mul(2);
    let even_ticks = pair_ticks
        .saturating_mul(u64::from(swing_permille))
        .saturating_div(1000)
        .max(1)
        .min(pair_ticks.saturating_sub(1).max(1));
    let odd_ticks = pair_ticks.saturating_sub(even_ticks).max(1);
    if step_index % 2 == 0 {
        even_ticks
    } else {
        odd_ticks
    }
}

fn compute_gate_ticks(step_duration_ticks: u64, gate_permille: u16) -> u64 {
    step_duration_ticks
        .saturating_mul(u64::from(gate_permille))
        .saturating_div(1000)
        .max(1)
        .min(step_duration_ticks)
}
