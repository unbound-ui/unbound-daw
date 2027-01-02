use std::collections::{BTreeMap, BTreeSet};

const MIN_FIFTHS: i8 = -7;
const MAX_FIFTHS: i8 = 7;
const MIN_OCTAVE_SHIFT: i8 = -2;
const MAX_OCTAVE_SHIFT: i8 = 2;
const MIN_SAFE_STAFF_POS: i8 = -2;
const MAX_SAFE_STAFF_POS: i8 = 10;
const MIN_MIDI_PITCH: i32 = 0;
const MAX_MIDI_PITCH: i32 = 127;
const DEFAULT_SHARP_STEP_SP: f64 = 1.05;
const DEFAULT_FLAT_STEP_SP: f64 = 1.0;
const DEFAULT_NATURAL_STEP_SP: f64 = 0.95;
const DEFAULT_CANCEL_GAP_SP: f64 = 0.6;

const SHARP_ORDER: [DiatonicStep; 7] = [
    DiatonicStep::F,
    DiatonicStep::C,
    DiatonicStep::G,
    DiatonicStep::D,
    DiatonicStep::A,
    DiatonicStep::E,
    DiatonicStep::B,
];

const FLAT_ORDER: [DiatonicStep; 7] = [
    DiatonicStep::B,
    DiatonicStep::E,
    DiatonicStep::A,
    DiatonicStep::D,
    DiatonicStep::G,
    DiatonicStep::C,
    DiatonicStep::F,
];

const TREBLE_SHARP_POS: [i8; 7] = [8, 5, 9, 6, 3, 7, 4];
const TREBLE_FLAT_POS: [i8; 7] = [4, 7, 3, 6, 2, 5, 1];
const BASS_SHARP_POS: [i8; 7] = [6, 3, 7, 4, 1, 5, 2];
const BASS_FLAT_POS: [i8; 7] = [2, 5, 1, 4, 0, 3, -1];
const ALTO_SHARP_POS: [i8; 7] = [7, 4, 8, 5, 2, 6, 3];
const ALTO_FLAT_POS: [i8; 7] = [3, 6, 2, 5, 1, 4, 0];
const TENOR_SHARP_POS: [i8; 7] = [2, 6, 3, 7, 4, 8, 5];
const TENOR_FLAT_POS: [i8; 7] = [5, 8, 4, 7, 3, 6, 2];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiatonicStep {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl DiatonicStep {
    pub fn step_index(self) -> u8 {
        match self {
            Self::C => 0,
            Self::D => 1,
            Self::E => 2,
            Self::F => 3,
            Self::G => 4,
            Self::A => 5,
            Self::B => 6,
        }
    }

    pub fn semitone_offset(self) -> i32 {
        match self {
            Self::C => 0,
            Self::D => 2,
            Self::E => 4,
            Self::F => 5,
            Self::G => 7,
            Self::A => 9,
            Self::B => 11,
        }
    }

    pub fn from_index(index: u8) -> Option<Self> {
        match index {
            0 => Some(Self::C),
            1 => Some(Self::D),
            2 => Some(Self::E),
            3 => Some(Self::F),
            4 => Some(Self::G),
            5 => Some(Self::A),
            6 => Some(Self::B),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccidentalKind {
    Natural,
    Sharp,
    Flat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefKind {
    Treble,
    Bass,
    Alto,
    Tenor,
}

impl ClefKind {
    pub fn bottom_line_diatonic_index(self) -> i32 {
        match self {
            Self::Treble => 30,
            Self::Bass => 18,
            Self::Alto => 24,
            Self::Tenor => 22,
        }
    }

    pub fn sharp_positions(self) -> [i8; 7] {
        match self {
            Self::Treble => TREBLE_SHARP_POS,
            Self::Bass => BASS_SHARP_POS,
            Self::Alto => ALTO_SHARP_POS,
            Self::Tenor => TENOR_SHARP_POS,
        }
    }

    pub fn flat_positions(self) -> [i8; 7] {
        match self {
            Self::Treble => TREBLE_FLAT_POS,
            Self::Bass => BASS_FLAT_POS,
            Self::Alto => ALTO_FLAT_POS,
            Self::Tenor => TENOR_FLAT_POS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClefSpec {
    pub clef: ClefKind,
    pub octave_shift: i8,
}

impl ClefSpec {
    pub fn new(clef: ClefKind, octave_shift: i8) -> Result<Self, KeySigCancelError> {
        if !(MIN_OCTAVE_SHIFT..=MAX_OCTAVE_SHIFT).contains(&octave_shift) {
            return Err(KeySigCancelError::InvalidOctaveShift {
                shift: octave_shift,
            });
        }
        Ok(Self { clef, octave_shift })
    }

    pub fn written_to_sounding_midi(
        self,
        written_step: DiatonicStep,
        written_octave: i8,
        accidental: AccidentalKind,
    ) -> Result<u8, KeySigCancelError> {
        let alter = match accidental {
            AccidentalKind::Natural => 0,
            AccidentalKind::Sharp => 1,
            AccidentalKind::Flat => -1,
        };
        let written_midi =
            (i32::from(written_octave) + 1) * 12 + written_step.semitone_offset() + alter;
        let sounding_midi = written_midi + i32::from(self.octave_shift) * 12;
        if !(MIN_MIDI_PITCH..=MAX_MIDI_PITCH).contains(&sounding_midi) {
            return Err(KeySigCancelError::MidiPitchOutOfRange {
                pitch: sounding_midi,
            });
        }
        Ok(sounding_midi as u8)
    }

    pub fn staff_position_for_written(self, written_step: DiatonicStep, written_octave: i8) -> i8 {
        let diatonic = i32::from(written_octave) * 7 + i32::from(written_step.step_index());
        (diatonic - self.clef.bottom_line_diatonic_index()) as i8
    }

    pub fn sounding_diatonic_index(self, written_step: DiatonicStep, written_octave: i8) -> i32 {
        i32::from(written_octave) * 7
            + i32::from(written_step.step_index())
            + i32::from(self.octave_shift) * 7
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyMode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySignatureSpec {
    pub fifths: i8,
    pub mode: KeyMode,
}

impl KeySignatureSpec {
    pub fn new(fifths: i8, mode: KeyMode) -> Result<Self, KeySigCancelError> {
        validate_fifths(fifths)?;
        Ok(Self { fifths, mode })
    }

    pub fn accidental_map(self) -> BTreeMap<DiatonicStep, AccidentalKind> {
        let mut map = BTreeMap::new();
        if self.fifths > 0 {
            let count = usize::from(self.fifths.unsigned_abs());
            for step in SHARP_ORDER.iter().take(count) {
                map.insert(*step, AccidentalKind::Sharp);
            }
        } else if self.fifths < 0 {
            let count = usize::from(self.fifths.unsigned_abs());
            for step in FLAT_ORDER.iter().take(count) {
                map.insert(*step, AccidentalKind::Flat);
            }
        }
        map
    }

    pub fn effective_accidental(self, step: DiatonicStep) -> AccidentalKind {
        self.accidental_map()
            .get(&step)
            .copied()
            .unwrap_or(AccidentalKind::Natural)
    }

    pub fn is_enharmonic_with(self, other: Self) -> bool {
        if self.fifths == other.fifths {
            return false;
        }
        i32::from(self.fifths.abs()) + i32::from(other.fifths.abs()) == 12
            && self.fifths.signum() != other.fifths.signum()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancellationPolicy {
    CancelToC,
    CancelOpposingAndRemoved,
    AlwaysCancelPrevious,
    Suppress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancellationPlacement {
    BeforeBarline,
    AfterBarline,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeySignatureSpacingConfig {
    pub sharp_step_sp: f64,
    pub flat_step_sp: f64,
    pub natural_step_sp: f64,
    pub cancel_gap_sp: f64,
}

impl Default for KeySignatureSpacingConfig {
    fn default() -> Self {
        Self {
            sharp_step_sp: DEFAULT_SHARP_STEP_SP,
            flat_step_sp: DEFAULT_FLAT_STEP_SP,
            natural_step_sp: DEFAULT_NATURAL_STEP_SP,
            cancel_gap_sp: DEFAULT_CANCEL_GAP_SP,
        }
    }
}

impl KeySignatureSpacingConfig {
    pub fn validate(self) -> Result<(), KeySigCancelError> {
        for step_sp in [self.sharp_step_sp, self.flat_step_sp, self.natural_step_sp] {
            if !step_sp.is_finite() || step_sp <= 0.0 {
                return Err(KeySigCancelError::InvalidGlyphStep { step_sp });
            }
        }
        if !self.cancel_gap_sp.is_finite() || self.cancel_gap_sp < 0.0 {
            return Err(KeySigCancelError::InvalidGapWidth {
                gap_sp: self.cancel_gap_sp,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeySignatureGlyphSlot {
    pub order_index: usize,
    pub step: DiatonicStep,
    pub accidental: AccidentalKind,
    pub staff_position: i8,
    pub x_offset_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeySignatureLayout {
    pub clef: ClefSpec,
    pub fifths: i8,
    pub slots: Vec<KeySignatureGlyphSlot>,
    pub total_width_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModulationEvent {
    pub measure_number: u32,
    pub from_fifths: i8,
    pub to_fifths: i8,
    pub is_system_start: bool,
    pub force_restate: bool,
    pub placement: CancellationPlacement,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CancellationLayoutPlan {
    pub measure_number: u32,
    pub from_fifths: i8,
    pub to_fifths: i8,
    pub placement: CancellationPlacement,
    pub cancel_slots: Vec<KeySignatureGlyphSlot>,
    pub new_key_slots: Vec<KeySignatureGlyphSlot>,
    pub courtesy_at_prev_system_end: bool,
    pub cancel_width_sp: f64,
    pub gap_sp: f64,
    pub total_width_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrittenNoteRef {
    pub note_index: usize,
    pub step: DiatonicStep,
    pub octave: i8,
    pub written_accidental: AccidentalKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CourtesyAccidentalHint {
    pub note_index: usize,
    pub step: DiatonicStep,
    pub octave: i8,
    pub hint_accidental: AccidentalKind,
    pub parenthesized: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeySignatureSequenceAudit {
    pub transition_count: usize,
    pub total_cancel_glyphs: usize,
    pub total_new_key_glyphs: usize,
    pub system_end_courtesy_count: usize,
    pub max_transition_width_sp: f64,
    pub affected_steps_histogram: BTreeMap<DiatonicStep, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum KeySigCancelError {
    InvalidFifths { value: i8 },
    InvalidOctaveShift { shift: i8 },
    InvalidMeasureNumber,
    InvalidStaffPosition { position: i8 },
    MidiPitchOutOfRange { pitch: i32 },
    InvalidGlyphStep { step_sp: f64 },
    InvalidGapWidth { gap_sp: f64 },
    EmptyCancellationSequence,
    NonIncreasingMeasureOrder { previous: u32, current: u32 },
    DuplicateKeyTransition { measure_number: u32, fifths: i8 },
}

impl core::fmt::Display for KeySigCancelError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidFifths { value } => {
                write!(f, "调号升降号数量超出合法范围：{}", value)
            }
            Self::InvalidOctaveShift { shift } => {
                write!(f, "谱号八度偏移超出合法范围：{}", shift)
            }
            Self::InvalidMeasureNumber => write!(f, "小节编号必须从一开始"),
            Self::InvalidStaffPosition { position } => {
                write!(f, "调号记号谱表位置超出安全视觉范围：{}", position)
            }
            Self::MidiPitchOutOfRange { pitch } => {
                write!(f, "换算后的演奏音高超出合法范围：{}", pitch)
            }
            Self::InvalidGlyphStep { step_sp } => {
                write!(f, "调号记号水平步进间距必须为有限正数：{}", step_sp)
            }
            Self::InvalidGapWidth { gap_sp } => {
                write!(f, "还原记号与新调号间距必须为有限非负数：{}", gap_sp)
            }
            Self::EmptyCancellationSequence => write!(f, "转调序列不能为空"),
            Self::NonIncreasingMeasureOrder { previous, current } => {
                write!(
                    f,
                    "转调序列小节编号必须严格递增：前项 {}，当前项 {}",
                    previous, current
                )
            }
            Self::DuplicateKeyTransition {
                measure_number,
                fifths,
            } => {
                write!(
                    f,
                    "第 {} 小节转调前后调号相同且未请求强制重申：{}",
                    measure_number, fifths
                )
            }
        }
    }
}

impl core::error::Error for KeySigCancelError {}

pub fn validate_fifths(fifths: i8) -> Result<(), KeySigCancelError> {
    if !(MIN_FIFTHS..=MAX_FIFTHS).contains(&fifths) {
        return Err(KeySigCancelError::InvalidFifths { value: fifths });
    }
    Ok(())
}

pub fn build_key_signature_layout(
    clef: ClefSpec,
    fifths: i8,
    spacing: KeySignatureSpacingConfig,
) -> Result<KeySignatureLayout, KeySigCancelError> {
    ClefSpec::new(clef.clef, clef.octave_shift)?;
    validate_fifths(fifths)?;
    spacing.validate()?;

    let mut slots = Vec::new();
    let total_width_sp = if fifths > 0 {
        let count = usize::from(fifths.unsigned_abs());
        let positions = clef.clef.sharp_positions();
        for idx in 0..count {
            let pos = positions[idx];
            if !(MIN_SAFE_STAFF_POS..=MAX_SAFE_STAFF_POS).contains(&pos) {
                return Err(KeySigCancelError::InvalidStaffPosition { position: pos });
            }
            slots.push(KeySignatureGlyphSlot {
                order_index: idx,
                step: SHARP_ORDER[idx],
                accidental: AccidentalKind::Sharp,
                staff_position: pos,
                x_offset_sp: (idx as f64) * spacing.sharp_step_sp,
            });
        }
        (count as f64) * spacing.sharp_step_sp
    } else if fifths < 0 {
        let count = usize::from(fifths.unsigned_abs());
        let positions = clef.clef.flat_positions();
        for idx in 0..count {
            let pos = positions[idx];
            if !(MIN_SAFE_STAFF_POS..=MAX_SAFE_STAFF_POS).contains(&pos) {
                return Err(KeySigCancelError::InvalidStaffPosition { position: pos });
            }
            slots.push(KeySignatureGlyphSlot {
                order_index: idx,
                step: FLAT_ORDER[idx],
                accidental: AccidentalKind::Flat,
                staff_position: pos,
                x_offset_sp: (idx as f64) * spacing.flat_step_sp,
            });
        }
        (count as f64) * spacing.flat_step_sp
    } else {
        0.0
    };

    Ok(KeySignatureLayout {
        clef,
        fifths,
        slots,
        total_width_sp,
    })
}

pub fn plan_modulation_cancellation(
    clef: ClefSpec,
    event: ModulationEvent,
    policy: CancellationPolicy,
    spacing: KeySignatureSpacingConfig,
) -> Result<CancellationLayoutPlan, KeySigCancelError> {
    if event.measure_number == 0 {
        return Err(KeySigCancelError::InvalidMeasureNumber);
    }
    ClefSpec::new(clef.clef, clef.octave_shift)?;
    validate_fifths(event.from_fifths)?;
    validate_fifths(event.to_fifths)?;
    spacing.validate()?;

    if event.from_fifths == event.to_fifths && !event.force_restate {
        return Err(KeySigCancelError::DuplicateKeyTransition {
            measure_number: event.measure_number,
            fifths: event.to_fifths,
        });
    }

    let from_layout = build_key_signature_layout(clef, event.from_fifths, spacing)?;
    let to_layout = build_key_signature_layout(clef, event.to_fifths, spacing)?;

    let should_cancel = match policy {
        CancellationPolicy::Suppress => false,
        CancellationPolicy::CancelToC => event.to_fifths == 0 && event.from_fifths != 0,
        CancellationPolicy::CancelOpposingAndRemoved => true,
        CancellationPolicy::AlwaysCancelPrevious => event.from_fifths != event.to_fifths,
    };

    let mut cancel_slots = Vec::new();
    if should_cancel && event.placement != CancellationPlacement::None {
        let same_sign = event.from_fifths.signum() == event.to_fifths.signum()
            && event.from_fifths != 0
            && event.to_fifths != 0;
        let to_count = usize::from(event.to_fifths.unsigned_abs());
        let mut out_idx = 0usize;
        for slot in &from_layout.slots {
            let keep = match policy {
                CancellationPolicy::CancelOpposingAndRemoved => {
                    same_sign && slot.order_index < to_count
                }
                CancellationPolicy::AlwaysCancelPrevious => {
                    same_sign && slot.order_index < to_count
                }
                CancellationPolicy::CancelToC => false,
                CancellationPolicy::Suppress => true,
            };
            if !keep {
                cancel_slots.push(KeySignatureGlyphSlot {
                    order_index: out_idx,
                    step: slot.step,
                    accidental: AccidentalKind::Natural,
                    staff_position: slot.staff_position,
                    x_offset_sp: (out_idx as f64) * spacing.natural_step_sp,
                });
                out_idx += 1;
            }
        }
    }

    let cancel_width_sp = (cancel_slots.len() as f64) * spacing.natural_step_sp;
    let gap_sp = if !cancel_slots.is_empty() && !to_layout.slots.is_empty() {
        spacing.cancel_gap_sp
    } else {
        0.0
    };
    let total_width_sp = cancel_width_sp + gap_sp + to_layout.total_width_sp;
    let courtesy_at_prev_system_end = event.is_system_start && event.from_fifths != event.to_fifths;

    Ok(CancellationLayoutPlan {
        measure_number: event.measure_number,
        from_fifths: event.from_fifths,
        to_fifths: event.to_fifths,
        placement: event.placement,
        cancel_slots,
        new_key_slots: to_layout.slots,
        courtesy_at_prev_system_end,
        cancel_width_sp,
        gap_sp,
        total_width_sp,
    })
}

pub fn resolve_courtesy_accidentals(
    from_key: KeySignatureSpec,
    to_key: KeySignatureSpec,
    first_measure_notes: &[WrittenNoteRef],
    parenthesized: bool,
) -> Result<Vec<CourtesyAccidentalHint>, KeySigCancelError> {
    validate_fifths(from_key.fifths)?;
    validate_fifths(to_key.fifths)?;

    let mut canceled_steps = BTreeSet::new();
    for (step, old_acc) in from_key.accidental_map() {
        let new_acc = to_key.effective_accidental(step);
        if old_acc != AccidentalKind::Natural && new_acc == AccidentalKind::Natural {
            canceled_steps.insert(step);
        }
    }

    let mut emitted_steps = BTreeSet::new();
    let mut hints = Vec::new();
    for note in first_measure_notes {
        if canceled_steps.contains(&note.step)
            && !emitted_steps.contains(&note.step)
            && note.written_accidental == AccidentalKind::Natural
        {
            emitted_steps.insert(note.step);
            hints.push(CourtesyAccidentalHint {
                note_index: note.note_index,
                step: note.step,
                octave: note.octave,
                hint_accidental: AccidentalKind::Natural,
                parenthesized,
            });
        }
    }
    Ok(hints)
}

pub fn audit_modulation_sequence(
    clef: ClefSpec,
    events: &[ModulationEvent],
    policy: CancellationPolicy,
    spacing: KeySignatureSpacingConfig,
) -> Result<KeySignatureSequenceAudit, KeySigCancelError> {
    if events.is_empty() {
        return Err(KeySigCancelError::EmptyCancellationSequence);
    }

    let mut previous_measure = 0u32;
    let mut total_cancel_glyphs = 0usize;
    let mut total_new_key_glyphs = 0usize;
    let mut system_end_courtesy_count = 0usize;
    let mut max_transition_width_sp = 0.0f64;
    let mut affected_steps_histogram = BTreeMap::new();

    for event in events {
        if previous_measure > 0 && event.measure_number <= previous_measure {
            return Err(KeySigCancelError::NonIncreasingMeasureOrder {
                previous: previous_measure,
                current: event.measure_number,
            });
        }
        let plan = plan_modulation_cancellation(clef, *event, policy, spacing)?;
        previous_measure = event.measure_number;
        total_cancel_glyphs += plan.cancel_slots.len();
        total_new_key_glyphs += plan.new_key_slots.len();
        if plan.courtesy_at_prev_system_end {
            system_end_courtesy_count += 1;
        }
        if plan.total_width_sp > max_transition_width_sp {
            max_transition_width_sp = plan.total_width_sp;
        }
        for slot in plan.cancel_slots.iter().chain(plan.new_key_slots.iter()) {
            *affected_steps_histogram.entry(slot.step).or_insert(0) += 1;
        }
    }

    Ok(KeySignatureSequenceAudit {
        transition_count: events.len(),
        total_cancel_glyphs,
        total_new_key_glyphs,
        system_end_courtesy_count,
        max_transition_width_sp,
        affected_steps_histogram,
    })
}

#[cfg(test)]
mod tests;
