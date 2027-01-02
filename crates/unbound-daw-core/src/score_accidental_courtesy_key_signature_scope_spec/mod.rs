use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_LOOKBACK_BARS: u16 = 8;
const MIN_KEY_FIFTHS: i8 = -7;
const MAX_KEY_FIFTHS: i8 = 7;
const MIN_OCTAVE: i8 = -1;
const MAX_OCTAVE: i8 = 9;
const MIN_MIDI_SEMITONE: i16 = 0;
const MAX_MIDI_SEMITONE: i16 = 127;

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

const ALL_STEPS: [DiatonicStep; 7] = [
    DiatonicStep::C,
    DiatonicStep::D,
    DiatonicStep::E,
    DiatonicStep::F,
    DiatonicStep::G,
    DiatonicStep::A,
    DiatonicStep::B,
];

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
    pub fn index(self) -> usize {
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

    pub fn from_index(idx: usize) -> Option<Self> {
        match idx {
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

    pub fn natural_semitone(self) -> i8 {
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

    pub fn symbol(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
            Self::G => "G",
            Self::A => "A",
            Self::B => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccidentalKind {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl AccidentalKind {
    pub fn semitone_offset(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn from_semitone_offset(offset: i8) -> Result<Self, AccidentalScopeError> {
        match offset {
            -2 => Ok(Self::DoubleFlat),
            -1 => Ok(Self::Flat),
            0 => Ok(Self::Natural),
            1 => Ok(Self::Sharp),
            2 => Ok(Self::DoubleSharp),
            _ => Err(AccidentalScopeError::InvalidAccidentalOffset { offset }),
        }
    }

    pub fn is_double(self) -> bool {
        matches!(self, Self::DoubleFlat | Self::DoubleSharp)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DoubleFlat => "重降",
            Self::Flat => "降",
            Self::Natural => "还原",
            Self::Sharp => "升",
            Self::DoubleSharp => "重升",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WrittenPitchKey {
    pub staff_id: u16,
    pub octave: i8,
    pub step: DiatonicStep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpelledNoteIdentity {
    pub staff_id: u16,
    pub octave: i8,
    pub step: DiatonicStep,
    pub accidental: AccidentalKind,
}

impl SpelledNoteIdentity {
    pub fn to_key(self) -> WrittenPitchKey {
        WrittenPitchKey {
            staff_id: self.staff_id,
            octave: self.octave,
            step: self.step,
        }
    }

    pub fn midi_semitone(self) -> Result<i16, AccidentalScopeError> {
        if !(MIN_OCTAVE..=MAX_OCTAVE).contains(&self.octave) {
            return Err(AccidentalScopeError::InvalidOctave {
                event_id: 0,
                octave: self.octave,
            });
        }
        let semitone = i16::from(self.octave) * 12
            + 12
            + i16::from(self.step.natural_semitone())
            + i16::from(self.accidental.semitone_offset());
        if !(MIN_MIDI_SEMITONE..=MAX_MIDI_SEMITONE).contains(&semitone) {
            return Err(AccidentalScopeError::MidiPitchOutOfRange {
                event_id: 0,
                semitone,
            });
        }
        Ok(semitone)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySignatureSpec {
    fifths: i8,
}

impl KeySignatureSpec {
    pub fn new(fifths: i8) -> Result<Self, AccidentalScopeError> {
        if !(MIN_KEY_FIFTHS..=MAX_KEY_FIFTHS).contains(&fifths) {
            return Err(AccidentalScopeError::InvalidKeySignatureFifths { fifths });
        }
        Ok(Self { fifths })
    }

    pub fn fifths(self) -> i8 {
        self.fifths
    }

    pub fn accidental_for_step(self, step: DiatonicStep) -> AccidentalKind {
        if self.fifths > 0 {
            let count = usize::from(self.fifths.unsigned_abs());
            if SHARP_ORDER[..count].contains(&step) {
                AccidentalKind::Sharp
            } else {
                AccidentalKind::Natural
            }
        } else if self.fifths < 0 {
            let count = usize::from(self.fifths.unsigned_abs());
            if FLAT_ORDER[..count].contains(&step) {
                AccidentalKind::Flat
            } else {
                AccidentalKind::Natural
            }
        } else {
            AccidentalKind::Natural
        }
    }

    pub fn effective_alterations(self) -> BTreeMap<DiatonicStep, AccidentalKind> {
        let mut map = BTreeMap::new();
        for step in ALL_STEPS {
            let kind = self.accidental_for_step(step);
            if kind != AccidentalKind::Natural {
                map.insert(step, kind);
            }
        }
        map
    }

    pub fn has_cancellation_conflict(self, previous: Self, step: DiatonicStep) -> bool {
        previous.accidental_for_step(step) != self.accidental_for_step(step)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccidentalScopeMode {
    ModernBarAndOctave,
    BarAllOctaves,
    SingleNoteOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CourtesyTriggerRule {
    pub remind_after_previous_bar_alteration: bool,
    pub remind_across_octave_in_same_bar: bool,
    pub remind_after_key_signature_change: bool,
    pub remind_on_voice_cross: bool,
    pub remind_on_tie_across_barline: bool,
    pub repeat_courtesy_lookback_bars: u16,
}

impl CourtesyTriggerRule {
    pub fn modern_default() -> Self {
        Self {
            remind_after_previous_bar_alteration: true,
            remind_across_octave_in_same_bar: true,
            remind_after_key_signature_change: true,
            remind_on_voice_cross: false,
            remind_on_tie_across_barline: true,
            repeat_courtesy_lookback_bars: 1,
        }
    }

    pub fn strict_cautionary() -> Self {
        Self {
            remind_after_previous_bar_alteration: true,
            remind_across_octave_in_same_bar: true,
            remind_after_key_signature_change: true,
            remind_on_voice_cross: true,
            remind_on_tie_across_barline: true,
            repeat_courtesy_lookback_bars: 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccidentalScopePolicy {
    pub scope_mode: AccidentalScopeMode,
    pub courtesy_rule: CourtesyTriggerRule,
    pub parenthesize_courtesy: bool,
    pub require_explicit_cancel_from_double: bool,
}

impl AccidentalScopePolicy {
    pub fn modern_standard() -> Self {
        Self {
            scope_mode: AccidentalScopeMode::ModernBarAndOctave,
            courtesy_rule: CourtesyTriggerRule::modern_default(),
            parenthesize_courtesy: true,
            require_explicit_cancel_from_double: true,
        }
    }

    pub fn strict_cautionary() -> Self {
        Self {
            scope_mode: AccidentalScopeMode::ModernBarAndOctave,
            courtesy_rule: CourtesyTriggerRule::strict_cautionary(),
            parenthesize_courtesy: true,
            require_explicit_cancel_from_double: true,
        }
    }

    pub fn atonal_explicit() -> Self {
        Self {
            scope_mode: AccidentalScopeMode::SingleNoteOnly,
            courtesy_rule: CourtesyTriggerRule {
                remind_after_previous_bar_alteration: false,
                remind_across_octave_in_same_bar: false,
                remind_after_key_signature_change: false,
                remind_on_voice_cross: false,
                remind_on_tie_across_barline: false,
                repeat_courtesy_lookback_bars: 0,
            },
            parenthesize_courtesy: false,
            require_explicit_cancel_from_double: false,
        }
    }

    pub fn validate(&self) -> Result<(), AccidentalScopeError> {
        if self.courtesy_rule.repeat_courtesy_lookback_bars > MAX_LOOKBACK_BARS {
            return Err(AccidentalScopeError::InvalidLookbackBars {
                bars: self.courtesy_rule.repeat_courtesy_lookback_bars,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccidentalNoteInput {
    pub event_id: u64,
    pub measure_index: u32,
    pub tick_in_measure: u32,
    pub staff_id: u16,
    pub voice_id: u8,
    pub octave: i8,
    pub step: DiatonicStep,
    pub accidental: AccidentalKind,
    pub is_tied_continuation: bool,
    pub ends_tie: bool,
    pub force_display: Option<bool>,
}

impl AccidentalNoteInput {
    pub fn identity(&self) -> SpelledNoteIdentity {
        SpelledNoteIdentity {
            staff_id: self.staff_id,
            octave: self.octave,
            step: self.step,
            accidental: self.accidental,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccidentalDisplayKind {
    None,
    Mandatory,
    Courtesy,
    CourtesyParenthesized,
    TieRestatement,
    UserForced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CourtesyReason {
    None,
    PreviousBarAlteration,
    CrossOctaveSameBar,
    KeySignatureChange,
    CrossVoiceSameStaff,
    AfterTiedBarline,
    CancelDoubleAccidental,
    UserOverride,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccidentalEvaluationResult {
    pub event_id: u64,
    pub measure_index: u32,
    pub staff_id: u16,
    pub voice_id: u8,
    pub step: DiatonicStep,
    pub octave: i8,
    pub written_accidental: AccidentalKind,
    pub effective_before: AccidentalKind,
    pub key_signature_default: AccidentalKind,
    pub display_kind: AccidentalDisplayKind,
    pub rendered_accidental: Option<AccidentalKind>,
    pub parenthesized: bool,
    pub reason: CourtesyReason,
    pub needs_cancel_natural_prefix: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MeasureAccidentalSummary {
    pub total_notes: usize,
    pub mandatory_count: usize,
    pub courtesy_count: usize,
    pub suppressed_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccidentalScopeReport {
    pub results: Vec<AccidentalEvaluationResult>,
    pub mandatory_count: usize,
    pub courtesy_count: usize,
    pub suppressed_count: usize,
    pub cancel_prefix_count: usize,
    pub by_measure_counts: BTreeMap<u32, MeasureAccidentalSummary>,
    pub by_reason_counts: BTreeMap<CourtesyReason, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccidentalScopePlanInput {
    pub policy: AccidentalScopePolicy,
    pub initial_key_signature: KeySignatureSpec,
    pub measure_key_changes: BTreeMap<u32, KeySignatureSpec>,
    pub notes: Vec<AccidentalNoteInput>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccidentalScopeError {
    InvalidAccidentalOffset { offset: i8 },
    InvalidKeySignatureFifths { fifths: i8 },
    InvalidLookbackBars { bars: u16 },
    InvalidOctave { event_id: u64, octave: i8 },
    MidiPitchOutOfRange { event_id: u64, semitone: i16 },
    DuplicateEventId { event_id: u64 },
}

impl fmt::Display for AccidentalScopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAccidentalOffset { offset } => {
                write!(f, "变音记号半音偏移越界：{}（允许范围 -2..=2）", offset)
            }
            Self::InvalidKeySignatureFifths { fifths } => {
                write!(f, "调号升降号数量越界：{}（允许范围 -7..=7）", fifths)
            }
            Self::InvalidLookbackBars { bars } => {
                write!(f, "提醒变音回溯小节数越界：{}（允许范围 0..=8）", bars)
            }
            Self::InvalidOctave { event_id, octave } => {
                write!(
                    f,
                    "音符事件 {} 的八度值越界：{}（允许范围 -1..=9）",
                    event_id, octave
                )
            }
            Self::MidiPitchOutOfRange { event_id, semitone } => {
                write!(
                    f,
                    "音符事件 {} 的音高超出标准音域：{}（允许范围 0..=127）",
                    event_id, semitone
                )
            }
            Self::DuplicateEventId { event_id } => {
                write!(f, "检测到重复的音符事件编号：{}", event_id)
            }
        }
    }
}

impl Error for AccidentalScopeError {}

struct BarScopeState {
    measure_index: u32,
    active_by_key: BTreeMap<WrittenPitchKey, AccidentalKind>,
    active_by_step: BTreeMap<(u16, DiatonicStep), (AccidentalKind, i8, u8)>,
    last_voice_by_key: BTreeMap<WrittenPitchKey, u8>,
}

impl BarScopeState {
    fn new(measure_index: u32) -> Self {
        Self {
            measure_index,
            active_by_key: BTreeMap::new(),
            active_by_step: BTreeMap::new(),
            last_voice_by_key: BTreeMap::new(),
        }
    }
}

fn validate_note_inputs(notes: &[AccidentalNoteInput]) -> Result<(), AccidentalScopeError> {
    let mut seen_ids = BTreeSet::new();
    for note in notes {
        if !seen_ids.insert(note.event_id) {
            return Err(AccidentalScopeError::DuplicateEventId {
                event_id: note.event_id,
            });
        }
        if !(MIN_OCTAVE..=MAX_OCTAVE).contains(&note.octave) {
            return Err(AccidentalScopeError::InvalidOctave {
                event_id: note.event_id,
                octave: note.octave,
            });
        }
        let semitone = i16::from(note.octave) * 12
            + 12
            + i16::from(note.step.natural_semitone())
            + i16::from(note.accidental.semitone_offset());
        if !(MIN_MIDI_SEMITONE..=MAX_MIDI_SEMITONE).contains(&semitone) {
            return Err(AccidentalScopeError::MidiPitchOutOfRange {
                event_id: note.event_id,
                semitone,
            });
        }
    }
    Ok(())
}

fn courtesy_kind(policy: &AccidentalScopePolicy) -> AccidentalDisplayKind {
    if policy.parenthesize_courtesy {
        AccidentalDisplayKind::CourtesyParenthesized
    } else {
        AccidentalDisplayKind::Courtesy
    }
}

fn needs_double_cancel_prefix(
    policy: &AccidentalScopePolicy,
    previous: AccidentalKind,
    current: AccidentalKind,
) -> bool {
    if !policy.require_explicit_cancel_from_double {
        return false;
    }
    match (previous, current) {
        (AccidentalKind::DoubleSharp, AccidentalKind::Sharp) => true,
        (AccidentalKind::DoubleFlat, AccidentalKind::Flat) => true,
        _ => false,
    }
}

fn collect_key_change_steps(
    previous: KeySignatureSpec,
    next: KeySignatureSpec,
) -> BTreeSet<DiatonicStep> {
    let mut changed = BTreeSet::new();
    for step in ALL_STEPS {
        if next.has_cancellation_conflict(previous, step) {
            changed.insert(step);
        }
    }
    changed
}

fn resolve_measure_key(
    current_measure: u32,
    last_measure: u32,
    measure_key_changes: &BTreeMap<u32, KeySignatureSpec>,
    current_key: &mut KeySignatureSpec,
    pending_key_change_steps: &mut BTreeMap<u16, BTreeSet<DiatonicStep>>,
    known_staves: &BTreeSet<u16>,
) {
    let start = last_measure.saturating_add(1);
    for m in start..=current_measure {
        if let Some(next_key) = measure_key_changes.get(&m).copied() {
            let changed = collect_key_change_steps(*current_key, next_key);
            if !changed.is_empty() {
                for staff in known_staves {
                    pending_key_change_steps
                        .entry(*staff)
                        .or_default()
                        .extend(changed.iter().copied());
                }
            }
            *current_key = next_key;
        }
    }
}

pub fn evaluate_accidental_scope(
    input: &AccidentalScopePlanInput,
) -> Result<AccidentalScopeReport, AccidentalScopeError> {
    input.policy.validate()?;
    validate_note_inputs(&input.notes)?;

    let mut sorted_notes = input.notes.clone();
    sorted_notes.sort_by_key(|note| {
        (
            note.measure_index,
            note.tick_in_measure,
            note.staff_id,
            note.voice_id,
            note.step,
            note.octave,
            note.event_id,
        )
    });

    let mut known_staves = BTreeSet::new();
    for note in &sorted_notes {
        known_staves.insert(note.staff_id);
    }

    let mut current_key = input.initial_key_signature;
    let mut pending_key_change_steps: BTreeMap<u16, BTreeSet<DiatonicStep>> = BTreeMap::new();
    if let Some(initial_override) = input.measure_key_changes.get(&0).copied() {
        let changed = collect_key_change_steps(current_key, initial_override);
        if !changed.is_empty() {
            for staff in &known_staves {
                pending_key_change_steps
                    .entry(*staff)
                    .or_default()
                    .extend(changed.iter().copied());
            }
        }
        current_key = initial_override;
    }

    let mut bar_state = BarScopeState::new(0);
    let mut has_started = false;
    let mut previous_bar_alterations: BTreeMap<WrittenPitchKey, (AccidentalKind, u32)> =
        BTreeMap::new();
    let mut tied_across_bar_keys: BTreeSet<WrittenPitchKey> = BTreeSet::new();
    let mut active_ties: BTreeSet<WrittenPitchKey> = BTreeSet::new();

    let mut results = Vec::with_capacity(sorted_notes.len());
    let mut mandatory_count = 0usize;
    let mut courtesy_count = 0usize;
    let mut suppressed_count = 0usize;
    let mut cancel_prefix_count = 0usize;
    let mut by_measure_counts: BTreeMap<u32, MeasureAccidentalSummary> = BTreeMap::new();
    let mut by_reason_counts: BTreeMap<CourtesyReason, usize> = BTreeMap::new();

    for note in sorted_notes {
        if !has_started {
            if note.measure_index > 0 {
                resolve_measure_key(
                    note.measure_index,
                    0,
                    &input.measure_key_changes,
                    &mut current_key,
                    &mut pending_key_change_steps,
                    &known_staves,
                );
            }
            bar_state = BarScopeState::new(note.measure_index);
            has_started = true;
        } else if note.measure_index != bar_state.measure_index {
            for key in active_ties.iter().copied() {
                tied_across_bar_keys.insert(key);
            }
            resolve_measure_key(
                note.measure_index,
                bar_state.measure_index,
                &input.measure_key_changes,
                &mut current_key,
                &mut pending_key_change_steps,
                &known_staves,
            );
            bar_state = BarScopeState::new(note.measure_index);
        }

        let key = note.identity().to_key();
        let ks_default = current_key.accidental_for_step(note.step);

        let effective_before = match input.policy.scope_mode {
            AccidentalScopeMode::ModernBarAndOctave => bar_state
                .active_by_key
                .get(&key)
                .copied()
                .unwrap_or(ks_default),
            AccidentalScopeMode::BarAllOctaves => bar_state
                .active_by_step
                .get(&(note.staff_id, note.step))
                .map(|entry| entry.0)
                .unwrap_or(ks_default),
            AccidentalScopeMode::SingleNoteOnly => ks_default,
        };

        let mut display_kind = AccidentalDisplayKind::None;
        let mut rendered_accidental = None;
        let mut parenthesized = false;
        let mut reason = CourtesyReason::None;
        let mut needs_cancel_prefix = false;

        if note.is_tied_continuation {
            if note.force_display == Some(true) {
                display_kind = AccidentalDisplayKind::UserForced;
                rendered_accidental = Some(note.accidental);
                reason = CourtesyReason::UserOverride;
            }
            if note.ends_tie {
                active_ties.remove(&key);
            } else {
                active_ties.insert(key);
            }
        } else if let Some(forced) = note.force_display {
            if forced {
                display_kind = AccidentalDisplayKind::UserForced;
                rendered_accidental = Some(note.accidental);
                reason = CourtesyReason::UserOverride;
                needs_cancel_prefix =
                    needs_double_cancel_prefix(&input.policy, effective_before, note.accidental);
            }
        } else if input.policy.scope_mode == AccidentalScopeMode::SingleNoteOnly {
            display_kind = AccidentalDisplayKind::Mandatory;
            rendered_accidental = Some(note.accidental);
            if needs_double_cancel_prefix(&input.policy, effective_before, note.accidental) {
                reason = CourtesyReason::CancelDoubleAccidental;
                needs_cancel_prefix = true;
            }
        } else if input.policy.courtesy_rule.remind_on_tie_across_barline
            && tied_across_bar_keys.remove(&key)
        {
            display_kind = AccidentalDisplayKind::TieRestatement;
            rendered_accidental = Some(note.accidental);
            parenthesized = input.policy.parenthesize_courtesy;
            reason = CourtesyReason::AfterTiedBarline;
        } else if note.accidental != effective_before {
            display_kind = AccidentalDisplayKind::Mandatory;
            rendered_accidental = Some(note.accidental);
            if needs_double_cancel_prefix(&input.policy, effective_before, note.accidental) {
                reason = CourtesyReason::CancelDoubleAccidental;
                needs_cancel_prefix = true;
            }
        } else {
            let mut matched_reason = CourtesyReason::None;
            if input.policy.courtesy_rule.remind_after_key_signature_change {
                if let Some(steps) = pending_key_change_steps.get_mut(&note.staff_id) {
                    if steps.remove(&note.step) {
                        matched_reason = CourtesyReason::KeySignatureChange;
                    }
                }
            }
            if matched_reason == CourtesyReason::None
                && input.policy.courtesy_rule.remind_across_octave_in_same_bar
                && input.policy.scope_mode == AccidentalScopeMode::ModernBarAndOctave
            {
                if let Some((other_acc, other_oct, _)) =
                    bar_state.active_by_step.get(&(note.staff_id, note.step))
                {
                    if *other_oct != note.octave && *other_acc != note.accidental {
                        matched_reason = CourtesyReason::CrossOctaveSameBar;
                    }
                }
            }
            if matched_reason == CourtesyReason::None
                && input.policy.courtesy_rule.remind_on_voice_cross
            {
                if let Some(last_voice) = bar_state.last_voice_by_key.get(&key).copied() {
                    if last_voice != note.voice_id && effective_before != ks_default {
                        matched_reason = CourtesyReason::CrossVoiceSameStaff;
                    }
                }
            }
            if matched_reason == CourtesyReason::None
                && input
                    .policy
                    .courtesy_rule
                    .remind_after_previous_bar_alteration
                && input.policy.courtesy_rule.repeat_courtesy_lookback_bars > 0
            {
                if let Some((prev_acc, prev_bar)) = previous_bar_alterations.get(&key).copied() {
                    let distance = note.measure_index.saturating_sub(prev_bar);
                    if distance > 0
                        && distance
                            <= u32::from(input.policy.courtesy_rule.repeat_courtesy_lookback_bars)
                        && prev_acc != note.accidental
                    {
                        matched_reason = CourtesyReason::PreviousBarAlteration;
                    }
                }
            }

            if matched_reason != CourtesyReason::None {
                reason = matched_reason;
                rendered_accidental = Some(note.accidental);
                display_kind = courtesy_kind(&input.policy);
                parenthesized = input.policy.parenthesize_courtesy;
            }
        }

        if !note.is_tied_continuation {
            bar_state.active_by_key.insert(key, note.accidental);
            bar_state.active_by_step.insert(
                (note.staff_id, note.step),
                (note.accidental, note.octave, note.voice_id),
            );
            bar_state.last_voice_by_key.insert(key, note.voice_id);
            if note.accidental != ks_default {
                previous_bar_alterations.insert(key, (note.accidental, note.measure_index));
            }
            if !note.ends_tie {
                active_ties.remove(&key);
            }
        }

        let summary = by_measure_counts.entry(note.measure_index).or_default();
        summary.total_notes += 1;
        match display_kind {
            AccidentalDisplayKind::Mandatory | AccidentalDisplayKind::UserForced => {
                mandatory_count += 1;
                summary.mandatory_count += 1;
            }
            AccidentalDisplayKind::Courtesy
            | AccidentalDisplayKind::CourtesyParenthesized
            | AccidentalDisplayKind::TieRestatement => {
                courtesy_count += 1;
                summary.courtesy_count += 1;
            }
            AccidentalDisplayKind::None => {
                suppressed_count += 1;
                summary.suppressed_count += 1;
            }
        }
        if needs_cancel_prefix {
            cancel_prefix_count += 1;
        }
        if reason != CourtesyReason::None {
            *by_reason_counts.entry(reason).or_insert(0) += 1;
        }

        results.push(AccidentalEvaluationResult {
            event_id: note.event_id,
            measure_index: note.measure_index,
            staff_id: note.staff_id,
            voice_id: note.voice_id,
            step: note.step,
            octave: note.octave,
            written_accidental: note.accidental,
            effective_before,
            key_signature_default: ks_default,
            display_kind,
            rendered_accidental,
            parenthesized,
            reason,
            needs_cancel_natural_prefix: needs_cancel_prefix,
        });
    }

    Ok(AccidentalScopeReport {
        results,
        mandatory_count,
        courtesy_count,
        suppressed_count,
        cancel_prefix_count,
        by_measure_counts,
        by_reason_counts,
    })
}

#[cfg(test)]
mod tests;
