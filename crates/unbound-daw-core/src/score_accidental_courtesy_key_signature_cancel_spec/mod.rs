use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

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

const MIN_KEY_FIFTHS: i8 = -7;
const MAX_KEY_FIFTHS: i8 = 7;
const MIN_OCTAVE: i8 = -1;
const MAX_OCTAVE: i8 = 9;
const MAX_COURTESY_SPAN: u16 = 8;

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
    pub fn as_index(self) -> usize {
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

    pub fn semitone_offset(self) -> u8 {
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

    pub fn all() -> [Self; 7] {
        [
            Self::C,
            Self::D,
            Self::E,
            Self::F,
            Self::G,
            Self::A,
            Self::B,
        ]
    }
}

impl fmt::Display for DiatonicStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
            Self::G => "G",
            Self::A => "A",
            Self::B => "B",
        };
        f.write_str(label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WrittenPitch {
    pub step: DiatonicStep,
    pub octave: i8,
}

impl WrittenPitch {
    pub fn new(step: DiatonicStep, octave: i8) -> Result<Self, AccidentalSpecError> {
        if !(MIN_OCTAVE..=MAX_OCTAVE).contains(&octave) {
            return Err(AccidentalSpecError::InvalidOctave { octave });
        }
        Ok(Self { step, octave })
    }

    pub fn midi_note(self, alter: AccidentalAlter) -> i16 {
        let base = (i16::from(self.octave) + 1) * 12 + i16::from(self.step.semitone_offset());
        base + i16::from(alter.semitones())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccidentalAlter {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl AccidentalAlter {
    pub fn semitones(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn is_double(self) -> bool {
        matches!(self, Self::DoubleFlat | Self::DoubleSharp)
    }

    pub fn from_semitones(value: i8) -> Option<Self> {
        match value {
            -2 => Some(Self::DoubleFlat),
            -1 => Some(Self::Flat),
            0 => Some(Self::Natural),
            1 => Some(Self::Sharp),
            2 => Some(Self::DoubleSharp),
            _ => None,
        }
    }
}

impl fmt::Display for AccidentalAlter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::DoubleFlat => "重降号",
            Self::Flat => "降号",
            Self::Natural => "还原号",
            Self::Sharp => "升号",
            Self::DoubleSharp => "重升号",
        };
        f.write_str(label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    fifths: i8,
}

impl KeySignature {
    pub fn c_major() -> Self {
        Self { fifths: 0 }
    }

    pub fn new(fifths: i8) -> Result<Self, AccidentalSpecError> {
        if !(MIN_KEY_FIFTHS..=MAX_KEY_FIFTHS).contains(&fifths) {
            return Err(AccidentalSpecError::InvalidKeySignatureFifths { fifths });
        }
        Ok(Self { fifths })
    }

    pub fn fifths(self) -> i8 {
        self.fifths
    }

    pub fn alter_for_step(self, step: DiatonicStep) -> AccidentalAlter {
        if self.fifths > 0 {
            let count = usize::from(self.fifths.unsigned_abs());
            if SHARP_ORDER[..count].contains(&step) {
                return AccidentalAlter::Sharp;
            }
        } else if self.fifths < 0 {
            let count = usize::from(self.fifths.unsigned_abs());
            if FLAT_ORDER[..count].contains(&step) {
                return AccidentalAlter::Flat;
            }
        }
        AccidentalAlter::Natural
    }

    pub fn active_glyphs(self) -> Vec<(DiatonicStep, AccidentalAlter)> {
        if self.fifths > 0 {
            let count = usize::from(self.fifths.unsigned_abs());
            SHARP_ORDER[..count]
                .iter()
                .copied()
                .map(|step| (step, AccidentalAlter::Sharp))
                .collect()
        } else if self.fifths < 0 {
            let count = usize::from(self.fifths.unsigned_abs());
            FLAT_ORDER[..count]
                .iter()
                .copied()
                .map(|step| (step, AccidentalAlter::Flat))
                .collect()
        } else {
            Vec::new()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccidentalScopeRule {
    ModernMeasureOctave,
    ModernMeasureAllOctaves,
    StrictSingleNote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CourtesyStyle {
    None,
    Unparenthesized,
    Parenthesized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySignatureCancelPolicy {
    NaturalBeforeNewSignature,
    CancelToCOnly,
    DirectReplacement,
    NoCancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccidentalDisplayKind {
    None,
    Explicit(AccidentalAlter),
    Courtesy(AccidentalAlter, CourtesyStyle),
    CancelDoubleToSingle { target: AccidentalAlter },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccidentalReason {
    MatchesActiveState,
    KeySignatureOverride,
    MeasureStateChange,
    DoubleAccidentalCancelled,
    TieSuppressed,
    TieSystemBreakRestate,
    CourtesyNextMeasure,
    CourtesyOctaveConflict,
    CourtesyCrossVoice,
    StrictSingleNoteRule,
    ManualExplicitOverride,
    ManualSuppressOverride,
    ManualCourtesyOverride,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccidentalPolicyConfig {
    pub scope_rule: AccidentalScopeRule,
    pub courtesy_next_measure: bool,
    pub courtesy_octave_conflict: bool,
    pub courtesy_cross_voice: bool,
    pub courtesy_style: CourtesyStyle,
    pub use_natural_prefix_for_double_cancel: bool,
    pub restate_after_tie_across_barline: bool,
    pub restate_after_tie_across_system_break: bool,
    pub restate_on_new_system_same_measure: bool,
    pub max_measures_for_courtesy: u16,
    pub key_cancel_policy: KeySignatureCancelPolicy,
}

impl Default for AccidentalPolicyConfig {
    fn default() -> Self {
        Self {
            scope_rule: AccidentalScopeRule::ModernMeasureOctave,
            courtesy_next_measure: true,
            courtesy_octave_conflict: true,
            courtesy_cross_voice: true,
            courtesy_style: CourtesyStyle::Parenthesized,
            use_natural_prefix_for_double_cancel: true,
            restate_after_tie_across_barline: false,
            restate_after_tie_across_system_break: true,
            restate_on_new_system_same_measure: true,
            max_measures_for_courtesy: 1,
            key_cancel_policy: KeySignatureCancelPolicy::NaturalBeforeNewSignature,
        }
    }
}

impl AccidentalPolicyConfig {
    pub fn validate(&self) -> Result<(), AccidentalSpecError> {
        if self.max_measures_for_courtesy > MAX_COURTESY_SPAN {
            return Err(AccidentalSpecError::InvalidCourtesyMeasureLimit {
                limit: self.max_measures_for_courtesy,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreNoteEvent {
    pub id: u64,
    pub measure_index: u32,
    pub system_index: u32,
    pub tick_in_measure: u32,
    pub staff_id: u16,
    pub voice_id: u8,
    pub pitch: WrittenPitch,
    pub alter: AccidentalAlter,
    pub is_tied_continuation: bool,
    pub force_explicit: bool,
    pub force_suppress: bool,
    pub force_courtesy: Option<CourtesyStyle>,
    pub is_grace: bool,
}

impl ScoreNoteEvent {
    pub fn simple(
        id: u64,
        measure_index: u32,
        tick_in_measure: u32,
        staff_id: u16,
        voice_id: u8,
        pitch: WrittenPitch,
        alter: AccidentalAlter,
    ) -> Self {
        Self {
            id,
            measure_index,
            system_index: 0,
            tick_in_measure,
            staff_id,
            voice_id,
            pitch,
            alter,
            is_tied_continuation: false,
            force_explicit: false,
            force_suppress: false,
            force_courtesy: None,
            is_grace: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySignatureChange {
    pub measure_index: u32,
    pub staff_id: u16,
    pub new_key: KeySignature,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedAccidental {
    pub event_id: u64,
    pub display: AccidentalDisplayKind,
    pub reason: AccidentalReason,
    pub effective_alter: AccidentalAlter,
    pub active_key_alter: AccidentalAlter,
    pub needs_double_cancel_natural: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySignatureCancelGlyph {
    pub step: DiatonicStep,
    pub cancel_from: AccidentalAlter,
    pub to_key_alter: AccidentalAlter,
    pub display_natural: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedKeySignatureTransition {
    pub measure_index: u32,
    pub staff_id: u16,
    pub previous_key: KeySignature,
    pub new_key: KeySignature,
    pub cancel_glyphs: Vec<KeySignatureCancelGlyph>,
    pub new_signature_glyphs: Vec<(DiatonicStep, AccidentalAlter)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccidentalResolutionReport {
    pub notes: Vec<ResolvedAccidental>,
    pub key_transitions: Vec<ResolvedKeySignatureTransition>,
    pub explicit_count: usize,
    pub courtesy_count: usize,
    pub suppressed_count: usize,
    pub double_cancel_count: usize,
}

impl AccidentalResolutionReport {
    pub fn find_note(&self, event_id: u64) -> Option<&ResolvedAccidental> {
        self.notes.iter().find(|entry| entry.event_id == event_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccidentalSpecError {
    InvalidKeySignatureFifths {
        fifths: i8,
    },
    InvalidOctave {
        octave: i8,
    },
    DuplicateEventId {
        event_id: u64,
    },
    ConflictingManualOverride {
        event_id: u64,
    },
    InvalidCourtesyMeasureLimit {
        limit: u16,
    },
    UnsortedMeasureOrder {
        event_id: u64,
        previous_measure: u32,
        current_measure: u32,
    },
    DuplicateKeyChangeInMeasure {
        staff_id: u16,
        measure_index: u32,
    },
    TieContinuationWithoutPrevious {
        event_id: u64,
    },
}

impl fmt::Display for AccidentalSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKeySignatureFifths { fifths } => {
                write!(f, "调号升降数越界：当前值为 {fifths}，允许范围为 -7 到 7")
            }
            Self::InvalidOctave { octave } => {
                write!(f, "八度数值越界：当前值为 {octave}，允许范围为 -1 到 9")
            }
            Self::DuplicateEventId { event_id } => {
                write!(f, "音符事件编号重复：编号 {event_id}")
            }
            Self::ConflictingManualOverride { event_id } => {
                write!(
                    f,
                    "音符事件 {event_id} 存在冲突的手动覆盖标志：不能同时强制显示与强制隐藏"
                )
            }
            Self::InvalidCourtesyMeasureLimit { limit } => {
                write!(f, "提示变音跨小节上限越界：当前值为 {limit}，最大允许 8")
            }
            Self::UnsortedMeasureOrder {
                event_id,
                previous_measure,
                current_measure,
            } => {
                write!(
                    f,
                    "音符事件 {event_id} 小节顺序倒退：前一事件位于小节 {previous_measure}，当前事件位于小节 {current_measure}"
                )
            }
            Self::DuplicateKeyChangeInMeasure {
                staff_id,
                measure_index,
            } => {
                write!(
                    f,
                    "谱表 {staff_id} 在小节 {measure_index} 存在重复的调号变更定义"
                )
            }
            Self::TieContinuationWithoutPrevious { event_id } => {
                write!(f, "音符事件 {event_id} 标记为延音线续音，但未找到前驱音符")
            }
        }
    }
}

impl Error for AccidentalSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MeasurePitchState {
    last_alter: AccidentalAlter,
    last_voice: u8,
    last_system: u32,
    explicitly_altered: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PriorMeasureMemory {
    measure_index: u32,
    alter: AccidentalAlter,
    key_alter_at_time: AccidentalAlter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TieState {
    measure_index: u32,
    system_index: u32,
}

pub fn resolve_key_signature_transition(
    measure_index: u32,
    staff_id: u16,
    previous_key: KeySignature,
    new_key: KeySignature,
    policy: KeySignatureCancelPolicy,
) -> ResolvedKeySignatureTransition {
    let mut cancel_glyphs = Vec::new();
    let new_signature_glyphs = new_key.active_glyphs();

    let should_emit_cancel = match policy {
        KeySignatureCancelPolicy::NaturalBeforeNewSignature => true,
        KeySignatureCancelPolicy::CancelToCOnly => new_key.fifths() == 0,
        KeySignatureCancelPolicy::DirectReplacement => {
            new_key.fifths() == 0 && previous_key.fifths() != 0
        }
        KeySignatureCancelPolicy::NoCancel => false,
    };

    if should_emit_cancel {
        let prev_glyphs = previous_key.active_glyphs();
        for (step, prev_alter) in prev_glyphs {
            let target_alter = new_key.alter_for_step(step);
            let needs_cancel = match policy {
                KeySignatureCancelPolicy::NaturalBeforeNewSignature => {
                    (target_alter != prev_alter && target_alter == AccidentalAlter::Natural)
                        || (prev_alter == AccidentalAlter::Sharp
                            && target_alter == AccidentalAlter::Flat)
                        || (prev_alter == AccidentalAlter::Flat
                            && target_alter == AccidentalAlter::Sharp)
                }
                KeySignatureCancelPolicy::CancelToCOnly
                | KeySignatureCancelPolicy::DirectReplacement => {
                    target_alter == AccidentalAlter::Natural && prev_alter != target_alter
                }
                KeySignatureCancelPolicy::NoCancel => false,
            };
            if needs_cancel {
                cancel_glyphs.push(KeySignatureCancelGlyph {
                    step,
                    cancel_from: prev_alter,
                    to_key_alter: target_alter,
                    display_natural: true,
                });
            }
        }
    }

    ResolvedKeySignatureTransition {
        measure_index,
        staff_id,
        previous_key,
        new_key,
        cancel_glyphs,
        new_signature_glyphs,
    }
}

pub struct AccidentalScopeResolver {
    config: AccidentalPolicyConfig,
    initial_keys: BTreeMap<u16, KeySignature>,
}

impl AccidentalScopeResolver {
    pub fn new(config: AccidentalPolicyConfig) -> Result<Self, AccidentalSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            initial_keys: BTreeMap::new(),
        })
    }

    pub fn set_initial_key(&mut self, staff_id: u16, key: KeySignature) {
        self.initial_keys.insert(staff_id, key);
    }

    pub fn resolve(
        &self,
        events: &[ScoreNoteEvent],
        key_changes: &[KeySignatureChange],
    ) -> Result<AccidentalResolutionReport, AccidentalSpecError> {
        self.config.validate()?;

        let mut seen_ids = BTreeSet::new();
        let mut prev_measure: Option<u32> = None;
        for event in events {
            if !(MIN_OCTAVE..=MAX_OCTAVE).contains(&event.pitch.octave) {
                return Err(AccidentalSpecError::InvalidOctave {
                    octave: event.pitch.octave,
                });
            }
            if !seen_ids.insert(event.id) {
                return Err(AccidentalSpecError::DuplicateEventId { event_id: event.id });
            }
            if event.force_explicit && event.force_suppress {
                return Err(AccidentalSpecError::ConflictingManualOverride { event_id: event.id });
            }
            if let Some(prev) = prev_measure
                && event.measure_index < prev
            {
                return Err(AccidentalSpecError::UnsortedMeasureOrder {
                    event_id: event.id,
                    previous_measure: prev,
                    current_measure: event.measure_index,
                });
            }
            prev_measure = Some(event.measure_index);
        }

        let mut key_change_map: BTreeMap<(u32, u16), KeySignature> = BTreeMap::new();
        for change in key_changes {
            if key_change_map
                .insert((change.measure_index, change.staff_id), change.new_key)
                .is_some()
            {
                return Err(AccidentalSpecError::DuplicateKeyChangeInMeasure {
                    staff_id: change.staff_id,
                    measure_index: change.measure_index,
                });
            }
        }

        let mut staff_keys = self.initial_keys.clone();
        let mut key_transitions = Vec::new();
        let mut measure_state: BTreeMap<(u16, DiatonicStep, i8), MeasurePitchState> =
            BTreeMap::new();
        let mut measure_step_state: BTreeMap<(u16, DiatonicStep), MeasurePitchState> =
            BTreeMap::new();
        let mut octave_altered_in_measure: BTreeMap<(u16, DiatonicStep), BTreeMap<i8, u8>> =
            BTreeMap::new();
        let mut prior_measure_memory: BTreeMap<(u16, DiatonicStep, i8), PriorMeasureMemory> =
            BTreeMap::new();
        let mut active_ties: BTreeMap<(u16, u8, DiatonicStep, i8), TieState> = BTreeMap::new();

        let mut key_changes_iter = key_change_map.into_iter().peekable();
        let mut current_measure: Option<u32> = None;

        let mut notes = Vec::with_capacity(events.len());
        let mut explicit_count = 0usize;
        let mut courtesy_count = 0usize;
        let mut suppressed_count = 0usize;
        let mut double_cancel_count = 0usize;

        for event in events {
            if current_measure != Some(event.measure_index) {
                if let Some(ended_measure) = current_measure {
                    flush_measure_to_prior(
                        ended_measure,
                        &measure_state,
                        &staff_keys,
                        &mut prior_measure_memory,
                    );
                    measure_state.clear();
                    measure_step_state.clear();
                    octave_altered_in_measure.clear();
                }

                while let Some(&((km, staff_id), new_key)) = key_changes_iter.peek() {
                    if km <= event.measure_index {
                        let prev_key = match staff_keys.get(&staff_id).copied() {
                            Some(k) => k,
                            None => KeySignature::c_major(),
                        };
                        if prev_key != new_key {
                            key_transitions.push(resolve_key_signature_transition(
                                km,
                                staff_id,
                                prev_key,
                                new_key,
                                self.config.key_cancel_policy,
                            ));
                        }
                        staff_keys.insert(staff_id, new_key);
                        key_changes_iter.next();
                    } else {
                        break;
                    }
                }
                current_measure = Some(event.measure_index);
            }

            let active_key = match staff_keys.get(&event.staff_id).copied() {
                Some(k) => k,
                None => KeySignature::c_major(),
            };
            let active_key_alter = active_key.alter_for_step(event.pitch.step);

            let resolved = self.resolve_single_event(
                event,
                active_key_alter,
                &measure_state,
                &measure_step_state,
                &octave_altered_in_measure,
                &prior_measure_memory,
                &active_ties,
            )?;

            match resolved.display {
                AccidentalDisplayKind::None => suppressed_count += 1,
                AccidentalDisplayKind::Explicit(_) => explicit_count += 1,
                AccidentalDisplayKind::Courtesy(_, _) => courtesy_count += 1,
                AccidentalDisplayKind::CancelDoubleToSingle { .. } => {
                    explicit_count += 1;
                    double_cancel_count += 1;
                }
            }

            let explicitly_altered = !matches!(resolved.display, AccidentalDisplayKind::None)
                || event.alter != active_key_alter;
            let new_state = MeasurePitchState {
                last_alter: event.alter,
                last_voice: event.voice_id,
                last_system: event.system_index,
                explicitly_altered,
            };
            let pitch_key = (event.staff_id, event.pitch.step, event.pitch.octave);
            let step_key = (event.staff_id, event.pitch.step);
            measure_state.insert(pitch_key, new_state);
            measure_step_state.insert(step_key, new_state);
            if event.alter != active_key_alter {
                octave_altered_in_measure
                    .entry(step_key)
                    .or_default()
                    .insert(event.pitch.octave, event.voice_id);
            }

            let tie_key = (
                event.staff_id,
                event.voice_id,
                event.pitch.step,
                event.pitch.octave,
            );
            active_ties.insert(
                tie_key,
                TieState {
                    measure_index: event.measure_index,
                    system_index: event.system_index,
                },
            );

            notes.push(resolved);
        }

        for ((km, staff_id), new_key) in key_changes_iter {
            let prev_key = match staff_keys.get(&staff_id).copied() {
                Some(k) => k,
                None => KeySignature::c_major(),
            };
            if prev_key != new_key {
                key_transitions.push(resolve_key_signature_transition(
                    km,
                    staff_id,
                    prev_key,
                    new_key,
                    self.config.key_cancel_policy,
                ));
            }
            staff_keys.insert(staff_id, new_key);
        }

        Ok(AccidentalResolutionReport {
            notes,
            key_transitions,
            explicit_count,
            courtesy_count,
            suppressed_count,
            double_cancel_count,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_single_event(
        &self,
        event: &ScoreNoteEvent,
        active_key_alter: AccidentalAlter,
        measure_state: &BTreeMap<(u16, DiatonicStep, i8), MeasurePitchState>,
        measure_step_state: &BTreeMap<(u16, DiatonicStep), MeasurePitchState>,
        octave_altered_in_measure: &BTreeMap<(u16, DiatonicStep), BTreeMap<i8, u8>>,
        prior_measure_memory: &BTreeMap<(u16, DiatonicStep, i8), PriorMeasureMemory>,
        active_ties: &BTreeMap<(u16, u8, DiatonicStep, i8), TieState>,
    ) -> Result<ResolvedAccidental, AccidentalSpecError> {
        if event.force_suppress {
            return Ok(ResolvedAccidental {
                event_id: event.id,
                display: AccidentalDisplayKind::None,
                reason: AccidentalReason::ManualSuppressOverride,
                effective_alter: event.alter,
                active_key_alter,
                needs_double_cancel_natural: false,
            });
        }

        if event.force_explicit {
            return Ok(ResolvedAccidental {
                event_id: event.id,
                display: AccidentalDisplayKind::Explicit(event.alter),
                reason: AccidentalReason::ManualExplicitOverride,
                effective_alter: event.alter,
                active_key_alter,
                needs_double_cancel_natural: false,
            });
        }

        if let Some(style) = event.force_courtesy {
            let display = match style {
                CourtesyStyle::None => AccidentalDisplayKind::None,
                other => AccidentalDisplayKind::Courtesy(event.alter, other),
            };
            return Ok(ResolvedAccidental {
                event_id: event.id,
                display,
                reason: AccidentalReason::ManualCourtesyOverride,
                effective_alter: event.alter,
                active_key_alter,
                needs_double_cancel_natural: false,
            });
        }

        if event.is_tied_continuation {
            let tie_key = (
                event.staff_id,
                event.voice_id,
                event.pitch.step,
                event.pitch.octave,
            );
            let Some(prev_tie) = active_ties.get(&tie_key) else {
                return Err(AccidentalSpecError::TieContinuationWithoutPrevious {
                    event_id: event.id,
                });
            };
            let crossed_system = prev_tie.system_index != event.system_index;
            let crossed_bar = prev_tie.measure_index != event.measure_index;
            if crossed_system && self.config.restate_after_tie_across_system_break {
                return Ok(ResolvedAccidental {
                    event_id: event.id,
                    display: AccidentalDisplayKind::Explicit(event.alter),
                    reason: AccidentalReason::TieSystemBreakRestate,
                    effective_alter: event.alter,
                    active_key_alter,
                    needs_double_cancel_natural: false,
                });
            }
            if crossed_bar && self.config.restate_after_tie_across_barline {
                return Ok(ResolvedAccidental {
                    event_id: event.id,
                    display: AccidentalDisplayKind::Explicit(event.alter),
                    reason: AccidentalReason::MeasureStateChange,
                    effective_alter: event.alter,
                    active_key_alter,
                    needs_double_cancel_natural: false,
                });
            }
            return Ok(ResolvedAccidental {
                event_id: event.id,
                display: AccidentalDisplayKind::None,
                reason: AccidentalReason::TieSuppressed,
                effective_alter: event.alter,
                active_key_alter,
                needs_double_cancel_natural: false,
            });
        }

        if self.config.scope_rule == AccidentalScopeRule::StrictSingleNote {
            let display = if event.alter != active_key_alter {
                AccidentalDisplayKind::Explicit(event.alter)
            } else {
                AccidentalDisplayKind::None
            };
            let reason = if event.alter != active_key_alter {
                AccidentalReason::StrictSingleNoteRule
            } else {
                AccidentalReason::MatchesActiveState
            };
            return Ok(ResolvedAccidental {
                event_id: event.id,
                display,
                reason,
                effective_alter: event.alter,
                active_key_alter,
                needs_double_cancel_natural: false,
            });
        }

        let pitch_key = (event.staff_id, event.pitch.step, event.pitch.octave);
        let step_key = (event.staff_id, event.pitch.step);
        let current_state = match self.config.scope_rule {
            AccidentalScopeRule::ModernMeasureOctave => measure_state.get(&pitch_key),
            AccidentalScopeRule::ModernMeasureAllOctaves => measure_step_state.get(&step_key),
            AccidentalScopeRule::StrictSingleNote => None,
        };

        if let Some(state) = current_state {
            if state.last_alter != event.alter {
                let double_cancel = state.last_alter.is_double()
                    && !event.alter.is_double()
                    && event.alter != AccidentalAlter::Natural
                    && self.config.use_natural_prefix_for_double_cancel;
                let display = if double_cancel {
                    AccidentalDisplayKind::CancelDoubleToSingle {
                        target: event.alter,
                    }
                } else {
                    AccidentalDisplayKind::Explicit(event.alter)
                };
                let reason = if double_cancel {
                    AccidentalReason::DoubleAccidentalCancelled
                } else {
                    AccidentalReason::MeasureStateChange
                };
                return Ok(ResolvedAccidental {
                    event_id: event.id,
                    display,
                    reason,
                    effective_alter: event.alter,
                    active_key_alter,
                    needs_double_cancel_natural: double_cancel,
                });
            }

            if state.last_system != event.system_index
                && self.config.restate_on_new_system_same_measure
                && event.alter != active_key_alter
            {
                return Ok(ResolvedAccidental {
                    event_id: event.id,
                    display: AccidentalDisplayKind::Explicit(event.alter),
                    reason: AccidentalReason::TieSystemBreakRestate,
                    effective_alter: event.alter,
                    active_key_alter,
                    needs_double_cancel_natural: false,
                });
            }

            if self.config.courtesy_cross_voice
                && state.last_voice != event.voice_id
                && state.explicitly_altered
                && self.config.courtesy_style != CourtesyStyle::None
            {
                return Ok(ResolvedAccidental {
                    event_id: event.id,
                    display: AccidentalDisplayKind::Courtesy(
                        event.alter,
                        self.config.courtesy_style,
                    ),
                    reason: AccidentalReason::CourtesyCrossVoice,
                    effective_alter: event.alter,
                    active_key_alter,
                    needs_double_cancel_natural: false,
                });
            }

            return Ok(ResolvedAccidental {
                event_id: event.id,
                display: AccidentalDisplayKind::None,
                reason: AccidentalReason::MatchesActiveState,
                effective_alter: event.alter,
                active_key_alter,
                needs_double_cancel_natural: false,
            });
        }

        if event.alter != active_key_alter {
            return Ok(ResolvedAccidental {
                event_id: event.id,
                display: AccidentalDisplayKind::Explicit(event.alter),
                reason: AccidentalReason::KeySignatureOverride,
                effective_alter: event.alter,
                active_key_alter,
                needs_double_cancel_natural: false,
            });
        }

        if self.config.courtesy_octave_conflict
            && self.config.courtesy_style != CourtesyStyle::None
            && let Some(octaves) = octave_altered_in_measure.get(&step_key)
        {
            let other_octave_altered = octaves.keys().any(|&oct| oct != event.pitch.octave);
            if other_octave_altered {
                return Ok(ResolvedAccidental {
                    event_id: event.id,
                    display: AccidentalDisplayKind::Courtesy(
                        event.alter,
                        self.config.courtesy_style,
                    ),
                    reason: AccidentalReason::CourtesyOctaveConflict,
                    effective_alter: event.alter,
                    active_key_alter,
                    needs_double_cancel_natural: false,
                });
            }
        }

        if self.config.courtesy_next_measure
            && self.config.courtesy_style != CourtesyStyle::None
            && self.config.max_measures_for_courtesy > 0
            && let Some(prior) = prior_measure_memory.get(&pitch_key)
        {
            let delta = event.measure_index.saturating_sub(prior.measure_index);
            if delta >= 1
                && delta <= u32::from(self.config.max_measures_for_courtesy)
                && prior.alter != prior.key_alter_at_time
                && prior.alter != event.alter
            {
                return Ok(ResolvedAccidental {
                    event_id: event.id,
                    display: AccidentalDisplayKind::Courtesy(
                        event.alter,
                        self.config.courtesy_style,
                    ),
                    reason: AccidentalReason::CourtesyNextMeasure,
                    effective_alter: event.alter,
                    active_key_alter,
                    needs_double_cancel_natural: false,
                });
            }
        }

        Ok(ResolvedAccidental {
            event_id: event.id,
            display: AccidentalDisplayKind::None,
            reason: AccidentalReason::MatchesActiveState,
            effective_alter: event.alter,
            active_key_alter,
            needs_double_cancel_natural: false,
        })
    }
}

fn flush_measure_to_prior(
    ended_measure: u32,
    measure_state: &BTreeMap<(u16, DiatonicStep, i8), MeasurePitchState>,
    staff_keys: &BTreeMap<u16, KeySignature>,
    prior_measure_memory: &mut BTreeMap<(u16, DiatonicStep, i8), PriorMeasureMemory>,
) {
    for (&(staff_id, step, octave), state) in measure_state {
        let key_alter_at_time = match staff_keys.get(&staff_id).copied() {
            Some(k) => k,
            None => KeySignature::c_major(),
        }
        .alter_for_step(step);
        if state.last_alter != key_alter_at_time {
            prior_measure_memory.insert(
                (staff_id, step, octave),
                PriorMeasureMemory {
                    measure_index: ended_measure,
                    alter: state.last_alter,
                    key_alter_at_time,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests;
