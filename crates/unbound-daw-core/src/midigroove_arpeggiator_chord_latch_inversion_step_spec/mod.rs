use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIDI_MIN: i16 = 0;
const MIDI_MAX: i16 = 127;
const OCTAVE_SEMITONES: i16 = 12;
const MAX_OCTAVE_SPAN: u8 = 8;
const MAX_GATE_PERCENT: u16 = 200;
const MAX_STEPS: usize = 64;
const MIN_ACCENT_OFFSET: i16 = -127;
const MAX_ACCENT_OFFSET: i16 = 127;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArpError {
    EmptyStepMatrix,
    TooManySteps { actual: usize, max: usize },
    InvalidOctaveSpan { actual: u8, max: u8 },
    InvalidGatePercent { actual: u16, max: u16 },
    InvalidStepIndex { index: usize, len: usize },
    InvalidVelocity { actual: u8 },
    InvalidMidiNote { actual: u8 },
    InvalidAccentOffset { actual: i16 },
    InvalidInversion { inversion: i16 },
    ZeroStepTicks,
}

impl fmt::Display for ArpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyStepMatrix => write!(f, "步进矩阵不能为空"),
            Self::TooManySteps { actual, max } => {
                write!(f, "步进数量 {actual} 超出上限 {max}")
            }
            Self::InvalidOctaveSpan { actual, max } => {
                write!(f, "八度跨度 {actual} 无效，必须在 1..={max} 范围内")
            }
            Self::InvalidGatePercent { actual, max } => {
                write!(f, "门限百分比 {actual}% 无效，必须在 0..={max} 范围内")
            }
            Self::InvalidStepIndex { index, len } => {
                write!(f, "步进索引 {index} 越界，当前矩阵长度为 {len}")
            }
            Self::InvalidVelocity { actual } => {
                write!(f, "力度值 {actual} 无效，必须在 0..=127 范围内")
            }
            Self::InvalidMidiNote { actual } => {
                write!(f, "MIDI 音高 {actual} 无效，必须在 0..=127 范围内")
            }
            Self::InvalidAccentOffset { actual } => {
                write!(f, "重音偏移 {actual} 无效，必须在 -127..=127 范围内")
            }
            Self::InvalidInversion { inversion } => {
                write!(f, "转位阶数 {inversion} 超出允许范围")
            }
            Self::ZeroStepTicks => write!(f, "单步时钟刻度数必须大于 0"),
        }
    }
}

impl std::error::Error for ArpError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpOrder {
    Up,
    Down,
    UpDownInclusive,
    UpDownExclusive,
    AsPlayed,
    Converge,
    Diverge,
    Chord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OctaveFoldMode {
    Clamp,
    FoldOctave,
    Mirror,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LatchMode {
    Off,
    Latch,
    Hold,
    Add,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepKind {
    Note,
    Rest,
    Tie,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepCell {
    pub kind: StepKind,
    pub gate_percent: u16,
    pub accent_offset: i16,
    pub octave_shift: i8,
    pub velocity_override: Option<u8>,
}

impl StepCell {
    pub fn note_default() -> Self {
        Self {
            kind: StepKind::Note,
            gate_percent: 80,
            accent_offset: 0,
            octave_shift: 0,
            velocity_override: None,
        }
    }

    pub fn rest() -> Self {
        Self {
            kind: StepKind::Rest,
            gate_percent: 0,
            accent_offset: 0,
            octave_shift: 0,
            velocity_override: None,
        }
    }

    pub fn tie() -> Self {
        Self {
            kind: StepKind::Tie,
            gate_percent: 100,
            accent_offset: 0,
            octave_shift: 0,
            velocity_override: None,
        }
    }

    pub fn validate(&self) -> Result<(), ArpError> {
        if self.gate_percent > MAX_GATE_PERCENT {
            return Err(ArpError::InvalidGatePercent {
                actual: self.gate_percent,
                max: MAX_GATE_PERCENT,
            });
        }
        if self.accent_offset < MIN_ACCENT_OFFSET || self.accent_offset > MAX_ACCENT_OFFSET {
            return Err(ArpError::InvalidAccentOffset {
                actual: self.accent_offset,
            });
        }
        if let Some(vel) = self.velocity_override {
            if vel > MIDI_MAX as u8 {
                return Err(ArpError::InvalidVelocity { actual: vel });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepMatrix {
    pub steps: Vec<StepCell>,
}

impl StepMatrix {
    pub fn new(steps: Vec<StepCell>) -> Result<Self, ArpError> {
        let matrix = Self { steps };
        matrix.validate()?;
        Ok(matrix)
    }

    pub fn uniform_notes(len: usize, gate_percent: u16) -> Result<Self, ArpError> {
        let mut cell = StepCell::note_default();
        cell.gate_percent = gate_percent;
        let steps = vec![cell; len];
        Self::new(steps)
    }

    pub fn len(&self) -> usize {
        self.steps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&StepCell> {
        self.steps.get(index)
    }

    pub fn set_step(&mut self, index: usize, cell: StepCell) -> Result<(), ArpError> {
        cell.validate()?;
        let len = self.steps.len();
        let target = self
            .steps
            .get_mut(index)
            .ok_or(ArpError::InvalidStepIndex { index, len })?;
        *target = cell;
        Ok(())
    }

    pub fn validate(&self) -> Result<(), ArpError> {
        if self.steps.is_empty() {
            return Err(ArpError::EmptyStepMatrix);
        }
        if self.steps.len() > MAX_STEPS {
            return Err(ArpError::TooManySteps {
                actual: self.steps.len(),
                max: MAX_STEPS,
            });
        }
        for cell in &self.steps {
            cell.validate()?;
        }
        Ok(())
    }

    pub fn rest_count(&self) -> usize {
        self.steps
            .iter()
            .filter(|s| s.kind == StepKind::Rest)
            .count()
    }

    pub fn tie_count(&self) -> usize {
        self.steps
            .iter()
            .filter(|s| s.kind == StepKind::Tie)
            .count()
    }

    pub fn note_count(&self) -> usize {
        self.steps
            .iter()
            .filter(|s| s.kind == StepKind::Note)
            .count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OctaveConfig {
    pub span: u8,
    pub base_offset: i8,
    pub inversion: i16,
    pub fold_mode: OctaveFoldMode,
}

impl OctaveConfig {
    pub fn validate(&self) -> Result<(), ArpError> {
        if self.span == 0 || self.span > MAX_OCTAVE_SPAN {
            return Err(ArpError::InvalidOctaveSpan {
                actual: self.span,
                max: MAX_OCTAVE_SPAN,
            });
        }
        if self.inversion < -24 || self.inversion > 24 {
            return Err(ArpError::InvalidInversion {
                inversion: self.inversion,
            });
        }
        Ok(())
    }

    pub fn expand_notes(&self, base_notes: &[u8]) -> Vec<u8> {
        if base_notes.is_empty() {
            return Vec::new();
        }
        let inverted = apply_chord_inversion(base_notes, self.inversion, self.fold_mode);
        let mut out = Vec::with_capacity(inverted.len() * usize::from(self.span));
        let base_shift = i16::from(self.base_offset) * OCTAVE_SEMITONES;
        for oct in 0..self.span {
            let oct_shift = base_shift + i16::from(oct) * OCTAVE_SEMITONES;
            for &note in &inverted {
                let raw = i16::from(note) + oct_shift;
                out.push(fold_midi_note(raw, self.fold_mode));
            }
        }
        out
    }
}

impl Default for OctaveConfig {
    fn default() -> Self {
        Self {
            span: 1,
            base_offset: 0,
            inversion: 0,
            fold_mode: OctaveFoldMode::Clamp,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatchSnapshot {
    pub mode: LatchMode,
    pub sorted_notes: Vec<u8>,
    pub as_played_notes: Vec<u8>,
    pub velocities: BTreeMap<u8, u8>,
    pub pedal_down: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordLatchState {
    mode: LatchMode,
    physical_keys: BTreeMap<u8, u8>,
    active_notes: BTreeMap<u8, u8>,
    play_order: Vec<u8>,
    latched_set: BTreeSet<u8>,
    pedal_down: bool,
    reset_on_next_press: bool,
}

impl ChordLatchState {
    pub fn new(mode: LatchMode) -> Self {
        Self {
            mode,
            physical_keys: BTreeMap::new(),
            active_notes: BTreeMap::new(),
            play_order: Vec::new(),
            latched_set: BTreeSet::new(),
            pedal_down: false,
            reset_on_next_press: false,
        }
    }

    pub fn mode(&self) -> LatchMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: LatchMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        match mode {
            LatchMode::Off => {
                if !self.pedal_down {
                    self.active_notes = self.physical_keys.clone();
                    self.rebuild_order_from_physical();
                }
                self.latched_set.clear();
                self.reset_on_next_press = false;
            }
            LatchMode::Latch => {
                self.latched_set = self.active_notes.keys().copied().collect();
                self.reset_on_next_press =
                    self.physical_keys.is_empty() && !self.active_notes.is_empty();
            }
            LatchMode::Hold => {
                self.latched_set = self.active_notes.keys().copied().collect();
                self.reset_on_next_press = false;
            }
            LatchMode::Add => {
                self.latched_set = self.active_notes.keys().copied().collect();
                self.reset_on_next_press = false;
            }
        }
    }

    pub fn set_pedal(&mut self, down: bool) {
        self.pedal_down = down;
        if !down && self.mode == LatchMode::Off {
            self.active_notes = self.physical_keys.clone();
            self.rebuild_order_from_physical();
        }
    }

    pub fn note_on(&mut self, note: u8, velocity: u8) -> Result<(), ArpError> {
        if note > MIDI_MAX as u8 {
            return Err(ArpError::InvalidMidiNote { actual: note });
        }
        if velocity > MIDI_MAX as u8 {
            return Err(ArpError::InvalidVelocity { actual: velocity });
        }
        if velocity == 0 {
            return self.note_off(note);
        }

        if self.mode == LatchMode::Latch
            && self.reset_on_next_press
            && self.physical_keys.is_empty()
        {
            self.active_notes.clear();
            self.play_order.clear();
            self.latched_set.clear();
            self.reset_on_next_press = false;
        }

        self.physical_keys.insert(note, velocity);

        if self.mode == LatchMode::Add && self.active_notes.contains_key(&note) {
            self.active_notes.remove(&note);
            self.latched_set.remove(&note);
            self.play_order.retain(|&n| n != note);
            return Ok(());
        }

        self.active_notes.insert(note, velocity);
        if self.mode != LatchMode::Off {
            self.latched_set.insert(note);
        }
        if !self.play_order.contains(&note) {
            self.play_order.push(note);
        }
        Ok(())
    }

    pub fn note_off(&mut self, note: u8) -> Result<(), ArpError> {
        if note > MIDI_MAX as u8 {
            return Err(ArpError::InvalidMidiNote { actual: note });
        }
        self.physical_keys.remove(&note);

        match self.mode {
            LatchMode::Off => {
                if !self.pedal_down {
                    self.active_notes.remove(&note);
                    self.play_order.retain(|&n| n != note);
                }
            }
            LatchMode::Latch => {
                if self.physical_keys.is_empty() && !self.active_notes.is_empty() {
                    self.reset_on_next_press = true;
                }
            }
            LatchMode::Hold | LatchMode::Add => {}
        }
        Ok(())
    }

    pub fn clear(&mut self) {
        self.physical_keys.clear();
        self.active_notes.clear();
        self.play_order.clear();
        self.latched_set.clear();
        self.reset_on_next_press = false;
    }

    pub fn active_sorted(&self) -> Vec<u8> {
        self.active_notes.keys().copied().collect()
    }

    pub fn active_as_played(&self) -> Vec<u8> {
        self.play_order
            .iter()
            .copied()
            .filter(|n| self.active_notes.contains_key(n))
            .collect()
    }

    pub fn velocity_of(&self, note: u8) -> Option<u8> {
        self.active_notes.get(&note).copied()
    }

    pub fn is_empty(&self) -> bool {
        self.active_notes.is_empty()
    }

    pub fn len(&self) -> usize {
        self.active_notes.len()
    }

    pub fn snapshot(&self) -> LatchSnapshot {
        LatchSnapshot {
            mode: self.mode,
            sorted_notes: self.active_sorted(),
            as_played_notes: self.active_as_played(),
            velocities: self.active_notes.clone(),
            pedal_down: self.pedal_down,
        }
    }

    fn rebuild_order_from_physical(&mut self) {
        self.play_order
            .retain(|n| self.physical_keys.contains_key(n));
        for &n in self.physical_keys.keys() {
            if !self.play_order.contains(&n) {
                self.play_order.push(n);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpConfig {
    pub order: ArpOrder,
    pub octave: OctaveConfig,
    pub latch_mode: LatchMode,
    pub step_ticks: u32,
    pub base_velocity: u8,
    pub matrix: StepMatrix,
}

impl ArpConfig {
    pub fn validate(&self) -> Result<(), ArpError> {
        self.octave.validate()?;
        self.matrix.validate()?;
        if self.step_ticks == 0 {
            return Err(ArpError::ZeroStepTicks);
        }
        if self.base_velocity > MIDI_MAX as u8 {
            return Err(ArpError::InvalidVelocity {
                actual: self.base_velocity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpEventNote {
    pub note: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArpStepOutcome {
    Play {
        step_index: usize,
        notes: Vec<ArpEventNote>,
        tie_count: usize,
    },
    Rest {
        step_index: usize,
        start_tick: u64,
    },
    Tie {
        step_index: usize,
        start_tick: u64,
        extended_ticks: u64,
    },
    Silent {
        step_index: usize,
        start_tick: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpSequencer {
    config: ArpConfig,
    latch: ChordLatchState,
    step_cursor: usize,
    pattern_cursor: usize,
    current_tick: u64,
}

impl ArpSequencer {
    pub fn new(config: ArpConfig) -> Result<Self, ArpError> {
        config.validate()?;
        let latch = ChordLatchState::new(config.latch_mode);
        Ok(Self {
            config,
            latch,
            step_cursor: 0,
            pattern_cursor: 0,
            current_tick: 0,
        })
    }

    pub fn config(&self) -> &ArpConfig {
        &self.config
    }

    pub fn latch(&self) -> &ChordLatchState {
        &self.latch
    }

    pub fn latch_mut(&mut self) -> &mut ChordLatchState {
        &mut self.latch
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn step_cursor(&self) -> usize {
        self.step_cursor
    }

    pub fn pattern_cursor(&self) -> usize {
        self.pattern_cursor
    }

    pub fn reset_transport(&mut self) {
        self.step_cursor = 0;
        self.pattern_cursor = 0;
        self.current_tick = 0;
    }

    pub fn build_ordered_pattern(&self) -> Vec<u8> {
        let sorted = self.latch.active_sorted();
        let played = self.latch.active_as_played();
        if sorted.is_empty() {
            return Vec::new();
        }
        match self.config.order {
            ArpOrder::AsPlayed => {
                let expanded_played = self.config.octave.expand_notes(&played);
                expanded_played
            }
            ArpOrder::Chord => {
                let expanded = self.config.octave.expand_notes(&sorted);
                let unique: BTreeSet<u8> = expanded.into_iter().collect();
                unique.into_iter().collect()
            }
            _ => {
                let expanded = self.config.octave.expand_notes(&sorted);
                order_pitches(&expanded, &expanded, self.config.order)
            }
        }
    }

    pub fn advance_step(&mut self) -> Result<ArpStepOutcome, ArpError> {
        let matrix_len = self.config.matrix.len();
        if matrix_len == 0 {
            return Err(ArpError::EmptyStepMatrix);
        }
        let step_index = self.step_cursor % matrix_len;
        let cell = self
            .config
            .matrix
            .get(step_index)
            .ok_or(ArpError::InvalidStepIndex {
                index: step_index,
                len: matrix_len,
            })?;
        let start_tick = self.current_tick;
        let step_ticks = u64::from(self.config.step_ticks);

        self.step_cursor = (self.step_cursor + 1) % matrix_len;
        self.current_tick = self.current_tick.saturating_add(step_ticks);

        match cell.kind {
            StepKind::Rest => Ok(ArpStepOutcome::Rest {
                step_index,
                start_tick,
            }),
            StepKind::Tie => Ok(ArpStepOutcome::Tie {
                step_index,
                start_tick,
                extended_ticks: step_ticks,
            }),
            StepKind::Note => {
                let pattern = self.build_ordered_pattern();
                if pattern.is_empty() {
                    return Ok(ArpStepOutcome::Silent {
                        step_index,
                        start_tick,
                    });
                }
                let (tie_count, tie_ticks) =
                    count_following_ties(&self.config.matrix, step_index, self.config.step_ticks);
                let base_gate = compute_gate_ticks(self.config.step_ticks, cell.gate_percent);
                let duration_ticks = base_gate.saturating_add(tie_ticks);
                let base_vel = cell.velocity_override.unwrap_or(self.config.base_velocity);
                let velocity = compute_accent_velocity(base_vel, cell.accent_offset);
                let step_shift = i16::from(cell.octave_shift) * OCTAVE_SEMITONES;

                let notes = if self.config.order == ArpOrder::Chord {
                    pattern
                        .into_iter()
                        .map(|p| ArpEventNote {
                            note: fold_midi_note(
                                i16::from(p) + step_shift,
                                self.config.octave.fold_mode,
                            ),
                            velocity,
                            start_tick,
                            duration_ticks,
                        })
                        .collect()
                } else {
                    let chosen = pattern[self.pattern_cursor % pattern.len()];
                    self.pattern_cursor = (self.pattern_cursor + 1) % pattern.len();
                    let shifted = fold_midi_note(
                        i16::from(chosen) + step_shift,
                        self.config.octave.fold_mode,
                    );
                    vec![ArpEventNote {
                        note: shifted,
                        velocity,
                        start_tick,
                        duration_ticks,
                    }]
                };

                Ok(ArpStepOutcome::Play {
                    step_index,
                    notes,
                    tie_count,
                })
            }
        }
    }

    pub fn run_steps(&mut self, count: usize) -> Result<Vec<ArpStepOutcome>, ArpError> {
        let mut results = Vec::with_capacity(count);
        for _ in 0..count {
            results.push(self.advance_step()?);
        }
        Ok(results)
    }
}

pub fn clamp_midi_note(raw: i16) -> u8 {
    raw.clamp(MIDI_MIN, MIDI_MAX) as u8
}

pub fn fold_midi_note(raw: i16, mode: OctaveFoldMode) -> u8 {
    match mode {
        OctaveFoldMode::Clamp => clamp_midi_note(raw),
        OctaveFoldMode::FoldOctave => {
            let mut val = raw;
            while val < MIDI_MIN {
                val += OCTAVE_SEMITONES;
            }
            while val > MIDI_MAX {
                val -= OCTAVE_SEMITONES;
            }
            val as u8
        }
        OctaveFoldMode::Mirror => {
            let mut val = raw;
            while val < MIDI_MIN || val > MIDI_MAX {
                if val < MIDI_MIN {
                    val = MIDI_MIN - val;
                } else if val > MIDI_MAX {
                    val = MIDI_MAX * 2 - val;
                }
            }
            val as u8
        }
    }
}

pub fn apply_chord_inversion(
    sorted_notes: &[u8],
    inversion: i16,
    fold_mode: OctaveFoldMode,
) -> Vec<u8> {
    if sorted_notes.is_empty() {
        return Vec::new();
    }
    let mut notes: Vec<i16> = sorted_notes.iter().map(|&n| i16::from(n)).collect();
    notes.sort();
    let len = notes.len();
    if len == 1 {
        let shifted = notes[0] + inversion * OCTAVE_SEMITONES;
        return vec![fold_midi_note(shifted, fold_mode)];
    }

    if inversion > 0 {
        for _ in 0..inversion {
            if let Some(low) = notes.first().copied() {
                notes.remove(0);
                notes.push(low + OCTAVE_SEMITONES);
            }
        }
    } else if inversion < 0 {
        for _ in 0..(-inversion) {
            if let Some(high) = notes.pop() {
                notes.insert(0, high - OCTAVE_SEMITONES);
            }
        }
    }

    let mut mapped: Vec<u8> = notes
        .into_iter()
        .map(|n| fold_midi_note(n, fold_mode))
        .collect();
    mapped.sort();
    mapped
}

pub fn order_pitches(sorted_notes: &[u8], as_played: &[u8], order: ArpOrder) -> Vec<u8> {
    if sorted_notes.is_empty() {
        return Vec::new();
    }
    match order {
        ArpOrder::Up | ArpOrder::Chord => sorted_notes.to_vec(),
        ArpOrder::Down => {
            let mut out = sorted_notes.to_vec();
            out.reverse();
            out
        }
        ArpOrder::UpDownInclusive => {
            if sorted_notes.len() == 1 {
                return sorted_notes.to_vec();
            }
            let mut out = sorted_notes.to_vec();
            for &n in sorted_notes.iter().rev() {
                out.push(n);
            }
            out
        }
        ArpOrder::UpDownExclusive => {
            if sorted_notes.len() <= 2 {
                return sorted_notes.to_vec();
            }
            let mut out = sorted_notes.to_vec();
            for &n in sorted_notes
                .iter()
                .rev()
                .skip(1)
                .take(sorted_notes.len() - 2)
            {
                out.push(n);
            }
            out
        }
        ArpOrder::AsPlayed => as_played.to_vec(),
        ArpOrder::Converge => {
            let mut out = Vec::with_capacity(sorted_notes.len());
            let mut left = 0usize;
            let mut right = sorted_notes.len() - 1;
            let mut take_left = true;
            while left <= right {
                if take_left {
                    out.push(sorted_notes[left]);
                    left += 1;
                } else {
                    out.push(sorted_notes[right]);
                    if right == 0 {
                        break;
                    }
                    right -= 1;
                }
                take_left = !take_left;
            }
            out
        }
        ArpOrder::Diverge => {
            let mut out = Vec::with_capacity(sorted_notes.len());
            let mid = (sorted_notes.len() - 1) / 2;
            out.push(sorted_notes[mid]);
            let mut offset = 1usize;
            while out.len() < sorted_notes.len() {
                if mid + offset < sorted_notes.len() {
                    out.push(sorted_notes[mid + offset]);
                }
                if offset <= mid {
                    out.push(sorted_notes[mid - offset]);
                }
                offset += 1;
            }
            out
        }
    }
}

pub fn compute_gate_ticks(step_ticks: u32, gate_percent: u16) -> u64 {
    (u64::from(step_ticks) * u64::from(gate_percent)) / 100
}

pub fn compute_accent_velocity(base_velocity: u8, accent_offset: i16) -> u8 {
    let raw = i16::from(base_velocity) + accent_offset;
    clamp_midi_note(raw)
}

pub fn count_following_ties(
    matrix: &StepMatrix,
    start_index: usize,
    step_ticks: u32,
) -> (usize, u64) {
    let len = matrix.len();
    if len <= 1 {
        return (0, 0);
    }
    let mut ties = 0usize;
    let mut cursor = (start_index + 1) % len;
    while cursor != start_index {
        match matrix.get(cursor) {
            Some(cell) if cell.kind == StepKind::Tie => {
                ties += 1;
                cursor = (cursor + 1) % len;
            }
            _ => break,
        }
    }
    (ties, (ties as u64).saturating_mul(u64::from(step_ticks)))
}

#[cfg(test)]
mod tests;
