use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SHARP_ORDER: [DiatonicLetter; 7] = [
    DiatonicLetter::F,
    DiatonicLetter::C,
    DiatonicLetter::G,
    DiatonicLetter::D,
    DiatonicLetter::A,
    DiatonicLetter::E,
    DiatonicLetter::B,
];

const FLAT_ORDER: [DiatonicLetter; 7] = [
    DiatonicLetter::B,
    DiatonicLetter::E,
    DiatonicLetter::A,
    DiatonicLetter::D,
    DiatonicLetter::G,
    DiatonicLetter::C,
    DiatonicLetter::F,
];

const MIN_FIFTHS: i8 = -7;
const MAX_FIFTHS: i8 = 7;
const MAX_MIDI_PITCH: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiatonicLetter {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl DiatonicLetter {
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

    pub fn semitone_offset(self) -> i8 {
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

    pub fn diatonic_index(self) -> usize {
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

    pub fn from_diatonic_index(index: usize) -> Option<Self> {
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

    pub fn label(self) -> &'static str {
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
pub enum Accidental {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl Accidental {
    pub fn semitone_delta(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn from_semitone_delta(delta: i8) -> Option<Self> {
        match delta {
            -2 => Some(Self::DoubleFlat),
            -1 => Some(Self::Flat),
            0 => Some(Self::Natural),
            1 => Some(Self::Sharp),
            2 => Some(Self::DoubleSharp),
            _ => None,
        }
    }

    pub fn complexity_cost(self) -> i32 {
        match self {
            Self::Natural => 0,
            Self::Flat | Self::Sharp => 1,
            Self::DoubleFlat | Self::DoubleSharp => 2,
        }
    }

    pub fn is_double(self) -> bool {
        matches!(self, Self::DoubleFlat | Self::DoubleSharp)
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "𝄫",
            Self::Flat => "♭",
            Self::Natural => "",
            Self::Sharp => "♯",
            Self::DoubleSharp => "𝄪",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DoubleFlat => "重降记号",
            Self::Flat => "降记号",
            Self::Natural => "还原记号",
            Self::Sharp => "升记号",
            Self::DoubleSharp => "重升记号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccidentalGlyph {
    None,
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
    NaturalSharp,
    NaturalFlat,
}

impl AccidentalGlyph {
    pub fn from_accidental(accidental: Accidental) -> Self {
        match accidental {
            Accidental::DoubleFlat => Self::DoubleFlat,
            Accidental::Flat => Self::Flat,
            Accidental::Natural => Self::Natural,
            Accidental::Sharp => Self::Sharp,
            Accidental::DoubleSharp => Self::DoubleSharp,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::None => "",
            Self::DoubleFlat => "𝄫",
            Self::Flat => "♭",
            Self::Natural => "♮",
            Self::Sharp => "♯",
            Self::DoubleSharp => "𝄪",
            Self::NaturalSharp => "♮♯",
            Self::NaturalFlat => "♮♭",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无记号",
            Self::DoubleFlat => "重降记号",
            Self::Flat => "降记号",
            Self::Natural => "还原记号",
            Self::Sharp => "升记号",
            Self::DoubleSharp => "重升记号",
            Self::NaturalSharp => "还原升复合记号",
            Self::NaturalFlat => "还原降复合记号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccidentalDisplayMode {
    Hidden,
    Standard,
    CourtesyParenthesized,
    CourtesyPlain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccidentalReason {
    KeySignatureInherited,
    MeasureStateInherited,
    TieContinuationHidden,
    TieSystemBreakReminder,
    ExplicitAlteration,
    PostTieRestoredToKey,
    PostTieRearticulatedAltered,
    CrossMeasureCourtesy,
    CrossOctaveCourtesy,
    KeyChangeCourtesy,
}

impl AccidentalReason {
    pub fn description_zh(self) -> &'static str {
        match self {
            Self::KeySignatureInherited => "继承当前调号默认升降状态，无需重复标注",
            Self::MeasureStateInherited => "继承同小节同八度前序临时记号状态，无需重复标注",
            Self::TieContinuationHidden => "跨小节延音线延续前序临时记号状态，隐藏重复记号",
            Self::TieSystemBreakReminder => "延音线跨谱表换行，自动补标提示性临时记号",
            Self::ExplicitAlteration => "当前音高偏离生效状态，标注标准临时记号",
            Self::PostTieRestoredToKey => "跨小节延音线结束后恢复调号原音，补标提示性还原记号",
            Self::PostTieRearticulatedAltered => "跨小节延音线结束后同音重新起音，显式补标临时记号",
            Self::CrossMeasureCourtesy => "前一小节同音曾被临时变音，跨小节恢复时插入提示性记号",
            Self::CrossOctaveCourtesy => "同音名不同八度存在临时变音，插入跨八度提示性记号",
            Self::KeyChangeCourtesy => "转调后该音级升降状态发生变化，插入提示性临时记号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchSpelling {
    pub letter: DiatonicLetter,
    pub accidental: Accidental,
    pub octave: i8,
}

impl PitchSpelling {
    pub fn new(letter: DiatonicLetter, accidental: Accidental, octave: i8) -> Self {
        Self {
            letter,
            accidental,
            octave,
        }
    }

    pub fn to_midi_pitch(self) -> Result<u8, ScoreRuleError> {
        let computed = (i32::from(self.octave) + 1) * 12
            + i32::from(self.letter.semitone_offset())
            + i32::from(self.accidental.semitone_delta());
        if !(0..=i32::from(MAX_MIDI_PITCH)).contains(&computed) {
            return Err(ScoreRuleError::PitchOutOfMidiRange {
                letter: self.letter,
                accidental: self.accidental,
                octave: self.octave,
                computed,
            });
        }
        Ok(computed as u8)
    }

    pub fn staff_step(self) -> i32 {
        i32::from(self.octave) * 7 + self.letter.diatonic_index() as i32
    }

    pub fn letter_octave(self) -> (DiatonicLetter, i8) {
        (self.letter, self.octave)
    }

    pub fn format_scientific(self) -> String {
        format!(
            "{}{}{}",
            self.letter.label(),
            self.accidental.symbol(),
            self.octave
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyMode {
    Major,
    Minor,
}

impl KeyMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::Minor => "小调",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    fifths: i8,
    mode: KeyMode,
}

impl KeySignature {
    pub fn new(fifths: i8, mode: KeyMode) -> Result<Self, ScoreRuleError> {
        if !(MIN_FIFTHS..=MAX_FIFTHS).contains(&fifths) {
            return Err(ScoreRuleError::InvalidFifths(fifths));
        }
        Ok(Self { fifths, mode })
    }

    pub fn fifths(self) -> i8 {
        self.fifths
    }

    pub fn mode(self) -> KeyMode {
        self.mode
    }

    pub fn all_major_keys() -> Vec<Self> {
        (MIN_FIFTHS..=MAX_FIFTHS)
            .map(|fifths| Self {
                fifths,
                mode: KeyMode::Major,
            })
            .collect()
    }

    pub fn all_minor_keys() -> Vec<Self> {
        (MIN_FIFTHS..=MAX_FIFTHS)
            .map(|fifths| Self {
                fifths,
                mode: KeyMode::Minor,
            })
            .collect()
    }

    pub fn all_thirty_keys() -> Vec<Self> {
        let mut keys = Self::all_major_keys();
        keys.extend(Self::all_minor_keys());
        keys
    }

    pub fn tonic(self) -> (DiatonicLetter, Accidental) {
        let letter = match self.mode {
            KeyMode::Major => match self.fifths {
                -7 | 0 | 7 => DiatonicLetter::C,
                -6 | 1 => DiatonicLetter::G,
                -5 | 2 => DiatonicLetter::D,
                -4 | 3 => DiatonicLetter::A,
                -3 | 4 => DiatonicLetter::E,
                -2 | 5 => DiatonicLetter::B,
                -1 | 6 => DiatonicLetter::F,
                _ => DiatonicLetter::C,
            },
            KeyMode::Minor => match self.fifths {
                -7 | 0 | 7 => DiatonicLetter::A,
                -6 | 1 => DiatonicLetter::E,
                -5 | 2 => DiatonicLetter::B,
                -4 | 3 => DiatonicLetter::F,
                -3 | 4 => DiatonicLetter::C,
                -2 | 5 => DiatonicLetter::G,
                -1 | 6 => DiatonicLetter::D,
                _ => DiatonicLetter::A,
            },
        };
        (letter, self.accidental_for(letter))
    }

    pub fn relative_key(self) -> Self {
        let mode = match self.mode {
            KeyMode::Major => KeyMode::Minor,
            KeyMode::Minor => KeyMode::Major,
        };
        Self {
            fifths: self.fifths,
            mode,
        }
    }

    pub fn parallel_key(self) -> Result<Self, ScoreRuleError> {
        let target_fifths = match self.mode {
            KeyMode::Major => self.fifths - 3,
            KeyMode::Minor => self.fifths + 3,
        };
        if !(MIN_FIFTHS..=MAX_FIFTHS).contains(&target_fifths) {
            return Err(ScoreRuleError::ParallelKeyOutOfRange {
                from_fifths: self.fifths,
                target_fifths,
            });
        }
        let target_mode = match self.mode {
            KeyMode::Major => KeyMode::Minor,
            KeyMode::Minor => KeyMode::Major,
        };
        Ok(Self {
            fifths: target_fifths,
            mode: target_mode,
        })
    }

    pub fn accidental_for(self, letter: DiatonicLetter) -> Accidental {
        if self.fifths > 0 {
            let count = self.fifths as usize;
            if SHARP_ORDER[..count].contains(&letter) {
                return Accidental::Sharp;
            }
        } else if self.fifths < 0 {
            let count = self.fifths.unsigned_abs() as usize;
            if FLAT_ORDER[..count].contains(&letter) {
                return Accidental::Flat;
            }
        }
        Accidental::Natural
    }

    pub fn accidental_map(self) -> BTreeMap<DiatonicLetter, Accidental> {
        let mut map = BTreeMap::new();
        for letter in DiatonicLetter::all() {
            map.insert(letter, self.accidental_for(letter));
        }
        map
    }

    pub fn ordered_signature_accidentals(self) -> Vec<(DiatonicLetter, Accidental)> {
        if self.fifths > 0 {
            SHARP_ORDER[..self.fifths as usize]
                .iter()
                .map(|&letter| (letter, Accidental::Sharp))
                .collect()
        } else if self.fifths < 0 {
            FLAT_ORDER[..self.fifths.unsigned_abs() as usize]
                .iter()
                .map(|&letter| (letter, Accidental::Flat))
                .collect()
        } else {
            Vec::new()
        }
    }

    pub fn harmonic_minor_leading_tone(self) -> Option<(DiatonicLetter, Accidental)> {
        if self.mode != KeyMode::Minor {
            return None;
        }
        let (tonic_letter, _) = self.tonic();
        let leading_index = (tonic_letter.diatonic_index() + 6) % 7;
        let leading_letter = DiatonicLetter::from_diatonic_index(leading_index)?;
        let natural_acc = self.accidental_for(leading_letter);
        let raised_delta = natural_acc.semitone_delta() + 1;
        let raised_acc = Accidental::from_semitone_delta(raised_delta)?;
        Some((leading_letter, raised_acc))
    }

    pub fn display_name_zh(self) -> String {
        let (tonic_letter, tonic_acc) = self.tonic();
        format!(
            "{}{} {}",
            tonic_letter.label(),
            tonic_acc.symbol(),
            self.mode.label_zh()
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NotationRuleStyle {
    Modern,
    Traditional,
}

impl NotationRuleStyle {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Modern => "现代记谱规范",
            Self::Traditional => "传统记谱规范",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyChangeNaturalCancellation {
    pub letter: DiatonicLetter,
    pub previous_accidental: Accidental,
    pub cancellation_glyph: AccidentalGlyph,
    pub order_index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyChangePlan {
    pub from_key: KeySignature,
    pub to_key: KeySignature,
    pub rule_style: NotationRuleStyle,
    pub cancellations: Vec<KeyChangeNaturalCancellation>,
    pub new_signature_accidentals: Vec<(DiatonicLetter, Accidental)>,
    pub changed_letters: BTreeSet<DiatonicLetter>,
    pub diagnostic_zh: String,
}

pub fn plan_key_signature_change(
    from_key: KeySignature,
    to_key: KeySignature,
    rule_style: NotationRuleStyle,
) -> KeyChangePlan {
    let mut changed_letters = BTreeSet::new();
    for letter in DiatonicLetter::all() {
        if from_key.accidental_for(letter) != to_key.accidental_for(letter) {
            changed_letters.insert(letter);
        }
    }

    let previous_ordered = from_key.ordered_signature_accidentals();
    let new_signature_accidentals = to_key.ordered_signature_accidentals();
    let mut cancellations = Vec::new();

    if from_key.fifths() != to_key.fifths() {
        let switching_sides = from_key.fifths() * to_key.fifths() < 0;
        let to_open_key = to_key.fifths() == 0;

        for (order_index, (letter, prev_acc)) in previous_ordered.iter().copied().enumerate() {
            let next_acc = to_key.accidental_for(letter);
            let needs_cancel = match rule_style {
                NotationRuleStyle::Traditional => next_acc != prev_acc,
                NotationRuleStyle::Modern => {
                    if to_open_key {
                        true
                    } else if switching_sides {
                        false
                    } else {
                        next_acc == Accidental::Natural
                    }
                }
            };
            if needs_cancel {
                cancellations.push(KeyChangeNaturalCancellation {
                    letter,
                    previous_accidental: prev_acc,
                    cancellation_glyph: AccidentalGlyph::Natural,
                    order_index,
                });
            }
        }
    }

    let diagnostic_zh = if from_key.fifths() == to_key.fifths() {
        format!(
            "由 {} 切换至 {}，调号升降表未变化，无需还原记号",
            from_key.display_name_zh(),
            to_key.display_name_zh()
        )
    } else if cancellations.is_empty() {
        format!(
            "按{}由 {} 转调至 {}，无需前置还原记号，启用 {} 个新调号记号",
            rule_style.label_zh(),
            from_key.display_name_zh(),
            to_key.display_name_zh(),
            new_signature_accidentals.len()
        )
    } else {
        format!(
            "按{}由 {} 转调至 {}，生成 {} 个还原记号并启用 {} 个新调号记号",
            rule_style.label_zh(),
            from_key.display_name_zh(),
            to_key.display_name_zh(),
            cancellations.len(),
            new_signature_accidentals.len()
        )
    };

    KeyChangePlan {
        from_key,
        to_key,
        rule_style,
        cancellations,
        new_signature_accidentals,
        changed_letters,
        diagnostic_zh,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CourtesyAccidentalPolicy {
    pub rule_style: NotationRuleStyle,
    pub cross_measure_lookback: u32,
    pub parenthesize_courtesy: bool,
    pub cross_octave_courtesy_in_measure: bool,
    pub cross_octave_courtesy_next_measure: bool,
    pub key_change_courtesy_for_altered_letters: bool,
    pub tie_system_break_courtesy: bool,
    pub use_compound_double_resolution: bool,
}

impl CourtesyAccidentalPolicy {
    pub fn modern() -> Self {
        Self {
            rule_style: NotationRuleStyle::Modern,
            cross_measure_lookback: 1,
            parenthesize_courtesy: true,
            cross_octave_courtesy_in_measure: true,
            cross_octave_courtesy_next_measure: true,
            key_change_courtesy_for_altered_letters: true,
            tie_system_break_courtesy: true,
            use_compound_double_resolution: false,
        }
    }

    pub fn traditional() -> Self {
        Self {
            rule_style: NotationRuleStyle::Traditional,
            cross_measure_lookback: 1,
            parenthesize_courtesy: true,
            cross_octave_courtesy_in_measure: false,
            cross_octave_courtesy_next_measure: false,
            key_change_courtesy_for_altered_letters: true,
            tie_system_break_courtesy: true,
            use_compound_double_resolution: true,
        }
    }

    fn courtesy_display_mode(self) -> AccidentalDisplayMode {
        if self.parenthesize_courtesy {
            AccidentalDisplayMode::CourtesyParenthesized
        } else {
            AccidentalDisplayMode::CourtesyPlain
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteEventInput {
    pub event_id: u64,
    pub measure_index: u32,
    pub tick_in_measure: u32,
    pub voice: u8,
    pub spelling: PitchSpelling,
    pub is_tied_from_previous: bool,
    pub ties_to_next: bool,
    pub starts_new_system: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeasureKeyChange {
    pub measure_index: u32,
    pub new_key: KeySignature,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedNoteAccidental {
    pub event_id: u64,
    pub measure_index: u32,
    pub tick_in_measure: u32,
    pub voice: u8,
    pub spelling: PitchSpelling,
    pub glyph: AccidentalGlyph,
    pub display_mode: AccidentalDisplayMode,
    pub reason: AccidentalReason,
    pub active_key: KeySignature,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreAccidentalResolution {
    pub policy: CourtesyAccidentalPolicy,
    pub key_changes: Vec<(u32, KeyChangePlan)>,
    pub resolved_notes: Vec<ResolvedNoteAccidental>,
    pub courtesy_count: usize,
    pub explicit_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MeasurePitchState {
    effective_accidental: Accidental,
    printed_explicit_in_measure: bool,
    arrived_via_tie_only: bool,
    altered_from_key: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HistoricalAlteration {
    measure_index: u32,
    accidental: Accidental,
}

pub struct ScoreAccidentalResolver {
    initial_key: KeySignature,
    policy: CourtesyAccidentalPolicy,
}

impl ScoreAccidentalResolver {
    pub fn new(initial_key: KeySignature, policy: CourtesyAccidentalPolicy) -> Self {
        Self {
            initial_key,
            policy,
        }
    }

    pub fn resolve(
        &self,
        events: &[NoteEventInput],
        key_changes: &[MeasureKeyChange],
    ) -> Result<ScoreAccidentalResolution, ScoreRuleError> {
        let mut seen_event_ids = BTreeSet::new();
        for event in events {
            event.spelling.to_midi_pitch()?;
            if !seen_event_ids.insert(event.event_id) {
                return Err(ScoreRuleError::DuplicateEventId(event.event_id));
            }
        }

        let mut key_change_map: BTreeMap<u32, KeySignature> = BTreeMap::new();
        for change in key_changes {
            if let Some(existing) = key_change_map.get(&change.measure_index) {
                if *existing != change.new_key {
                    return Err(ScoreRuleError::ConflictingKeyChange {
                        measure_index: change.measure_index,
                    });
                }
            } else {
                key_change_map.insert(change.measure_index, change.new_key);
            }
        }

        let mut sorted_events: Vec<NoteEventInput> = events.to_vec();
        sorted_events.sort_by_key(|event| {
            (
                event.measure_index,
                event.tick_in_measure,
                event.voice,
                event.event_id,
            )
        });

        let mut planned_key_changes: Vec<(u32, KeyChangePlan)> = Vec::new();
        let mut active_key = self.initial_key;
        let mut current_measure: Option<u32> = None;
        let mut current_measure_changed_letters: BTreeSet<DiatonicLetter> = BTreeSet::new();

        let mut measure_states: BTreeMap<(DiatonicLetter, i8), MeasurePitchState> = BTreeMap::new();
        let mut measure_altered_by_letter: BTreeMap<DiatonicLetter, BTreeMap<i8, Accidental>> =
            BTreeMap::new();
        let mut historical_same_octave: BTreeMap<(DiatonicLetter, i8), HistoricalAlteration> =
            BTreeMap::new();
        let mut historical_by_letter: BTreeMap<DiatonicLetter, BTreeMap<i8, HistoricalAlteration>> =
            BTreeMap::new();
        let mut open_ties: BTreeMap<(u8, DiatonicLetter, i8), Accidental> = BTreeMap::new();

        let mut resolved_notes = Vec::with_capacity(sorted_events.len());
        let mut courtesy_count = 0usize;
        let mut explicit_count = 0usize;

        for event in sorted_events {
            if current_measure != Some(event.measure_index) {
                let start_measure = match current_measure {
                    Some(prev) => {
                        for (&(letter, octave), state) in &measure_states {
                            if state.altered_from_key {
                                let record = HistoricalAlteration {
                                    measure_index: prev,
                                    accidental: state.effective_accidental,
                                };
                                historical_same_octave.insert((letter, octave), record);
                                historical_by_letter
                                    .entry(letter)
                                    .or_default()
                                    .insert(octave, record);
                            }
                        }
                        prev + 1
                    }
                    None => 0,
                };

                current_measure_changed_letters.clear();
                for measure_idx in start_measure..=event.measure_index {
                    if let Some(&next_key) = key_change_map.get(&measure_idx) {
                        let plan =
                            plan_key_signature_change(active_key, next_key, self.policy.rule_style);
                        if measure_idx == event.measure_index {
                            current_measure_changed_letters = plan.changed_letters.clone();
                        }
                        active_key = next_key;
                        planned_key_changes.push((measure_idx, plan));
                    }
                }

                measure_states.clear();
                measure_altered_by_letter.clear();
                current_measure = Some(event.measure_index);
            }

            let key_acc = active_key.accidental_for(event.spelling.letter);
            let target_acc = event.spelling.accidental;
            let pitch_key = event.spelling.letter_octave();
            let tie_key = (event.voice, event.spelling.letter, event.spelling.octave);

            let (glyph, display_mode, reason) = if event.is_tied_from_previous {
                let prev_tie_acc =
                    open_ties
                        .remove(&tie_key)
                        .ok_or(ScoreRuleError::TieWithoutPrecedingNote {
                            event_id: event.event_id,
                            measure_index: event.measure_index,
                        })?;
                if prev_tie_acc != target_acc {
                    return Err(ScoreRuleError::TiePitchMismatch {
                        event_id: event.event_id,
                        expected: prev_tie_acc,
                        actual: target_acc,
                    });
                }

                let existing_printed = measure_states
                    .get(&pitch_key)
                    .map(|state| state.printed_explicit_in_measure)
                    .unwrap_or(false);
                measure_states.insert(
                    pitch_key,
                    MeasurePitchState {
                        effective_accidental: target_acc,
                        printed_explicit_in_measure: existing_printed,
                        arrived_via_tie_only: !existing_printed,
                        altered_from_key: target_acc != key_acc,
                    },
                );
                if target_acc != key_acc {
                    measure_altered_by_letter
                        .entry(event.spelling.letter)
                        .or_default()
                        .insert(event.spelling.octave, target_acc);
                }

                if event.starts_new_system
                    && self.policy.tie_system_break_courtesy
                    && target_acc != key_acc
                {
                    (
                        AccidentalGlyph::from_accidental(target_acc),
                        self.policy.courtesy_display_mode(),
                        AccidentalReason::TieSystemBreakReminder,
                    )
                } else {
                    (
                        AccidentalGlyph::None,
                        AccidentalDisplayMode::Hidden,
                        AccidentalReason::TieContinuationHidden,
                    )
                }
            } else {
                let decision = self.resolve_untied_note(
                    event,
                    key_acc,
                    &measure_states,
                    &measure_altered_by_letter,
                    &historical_same_octave,
                    &historical_by_letter,
                    &current_measure_changed_letters,
                );

                let printed_now = !matches!(decision.1, AccidentalDisplayMode::Hidden);
                let prev_printed = measure_states
                    .get(&pitch_key)
                    .map(|state| state.printed_explicit_in_measure)
                    .unwrap_or(false);

                measure_states.insert(
                    pitch_key,
                    MeasurePitchState {
                        effective_accidental: target_acc,
                        printed_explicit_in_measure: prev_printed || printed_now,
                        arrived_via_tie_only: false,
                        altered_from_key: target_acc != key_acc,
                    },
                );
                if target_acc != key_acc {
                    measure_altered_by_letter
                        .entry(event.spelling.letter)
                        .or_default()
                        .insert(event.spelling.octave, target_acc);
                }

                decision
            };

            if event.ties_to_next {
                open_ties.insert(tie_key, target_acc);
            }

            match display_mode {
                AccidentalDisplayMode::Standard => explicit_count += 1,
                AccidentalDisplayMode::CourtesyParenthesized
                | AccidentalDisplayMode::CourtesyPlain => courtesy_count += 1,
                AccidentalDisplayMode::Hidden => {}
            }

            let diagnostic_zh = format!(
                "第 {} 小节 {}：{}（{}）",
                event.measure_index + 1,
                event.spelling.format_scientific(),
                glyph.label_zh(),
                reason.description_zh()
            );

            resolved_notes.push(ResolvedNoteAccidental {
                event_id: event.event_id,
                measure_index: event.measure_index,
                tick_in_measure: event.tick_in_measure,
                voice: event.voice,
                spelling: event.spelling,
                glyph,
                display_mode,
                reason,
                active_key,
                diagnostic_zh,
            });
        }

        let last_processed = current_measure.map(|m| m + 1).unwrap_or(0);
        for (&measure_idx, &next_key) in key_change_map.range(last_processed..) {
            let plan = plan_key_signature_change(active_key, next_key, self.policy.rule_style);
            active_key = next_key;
            planned_key_changes.push((measure_idx, plan));
        }

        Ok(ScoreAccidentalResolution {
            policy: self.policy,
            key_changes: planned_key_changes,
            resolved_notes,
            courtesy_count,
            explicit_count,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_untied_note(
        &self,
        event: NoteEventInput,
        key_acc: Accidental,
        measure_states: &BTreeMap<(DiatonicLetter, i8), MeasurePitchState>,
        measure_altered_by_letter: &BTreeMap<DiatonicLetter, BTreeMap<i8, Accidental>>,
        historical_same_octave: &BTreeMap<(DiatonicLetter, i8), HistoricalAlteration>,
        historical_by_letter: &BTreeMap<DiatonicLetter, BTreeMap<i8, HistoricalAlteration>>,
        current_measure_changed_letters: &BTreeSet<DiatonicLetter>,
    ) -> (AccidentalGlyph, AccidentalDisplayMode, AccidentalReason) {
        let target_acc = event.spelling.accidental;
        let pitch_key = event.spelling.letter_octave();

        if let Some(state) = measure_states.get(&pitch_key) {
            if state.arrived_via_tie_only {
                if target_acc == state.effective_accidental {
                    if target_acc != key_acc {
                        return (
                            AccidentalGlyph::from_accidental(target_acc),
                            AccidentalDisplayMode::Standard,
                            AccidentalReason::PostTieRearticulatedAltered,
                        );
                    }
                    return (
                        AccidentalGlyph::None,
                        AccidentalDisplayMode::Hidden,
                        AccidentalReason::KeySignatureInherited,
                    );
                }
                let glyph = self.resolve_glyph(state.effective_accidental, target_acc);
                if target_acc == key_acc {
                    return (
                        glyph,
                        self.policy.courtesy_display_mode(),
                        AccidentalReason::PostTieRestoredToKey,
                    );
                }
                return (
                    glyph,
                    AccidentalDisplayMode::Standard,
                    AccidentalReason::ExplicitAlteration,
                );
            }

            if state.effective_accidental == target_acc {
                return (
                    AccidentalGlyph::None,
                    AccidentalDisplayMode::Hidden,
                    AccidentalReason::MeasureStateInherited,
                );
            }

            let glyph = self.resolve_glyph(state.effective_accidental, target_acc);
            return (
                glyph,
                AccidentalDisplayMode::Standard,
                AccidentalReason::ExplicitAlteration,
            );
        }

        if target_acc != key_acc {
            let glyph = self.resolve_glyph(key_acc, target_acc);
            return (
                glyph,
                AccidentalDisplayMode::Standard,
                AccidentalReason::ExplicitAlteration,
            );
        }

        if self.policy.cross_octave_courtesy_in_measure
            && let Some(octaves) = measure_altered_by_letter.get(&event.spelling.letter)
            && octaves
                .iter()
                .any(|(&oct, &acc)| oct != event.spelling.octave && acc != target_acc)
        {
            return (
                AccidentalGlyph::from_accidental(target_acc),
                self.policy.courtesy_display_mode(),
                AccidentalReason::CrossOctaveCourtesy,
            );
        }

        if self.policy.cross_measure_lookback > 0
            && let Some(history) = historical_same_octave.get(&pitch_key)
            && event.measure_index > history.measure_index
            && event.measure_index - history.measure_index <= self.policy.cross_measure_lookback
            && history.accidental != target_acc
        {
            let glyph = self.resolve_glyph(history.accidental, target_acc);
            return (
                glyph,
                self.policy.courtesy_display_mode(),
                AccidentalReason::CrossMeasureCourtesy,
            );
        }

        if self.policy.cross_octave_courtesy_next_measure
            && self.policy.cross_measure_lookback > 0
            && let Some(octaves) = historical_by_letter.get(&event.spelling.letter)
            && octaves.iter().any(|(&oct, history)| {
                oct != event.spelling.octave
                    && event.measure_index > history.measure_index
                    && event.measure_index - history.measure_index
                        <= self.policy.cross_measure_lookback
                    && history.accidental != target_acc
            })
        {
            return (
                AccidentalGlyph::from_accidental(target_acc),
                self.policy.courtesy_display_mode(),
                AccidentalReason::CrossOctaveCourtesy,
            );
        }

        if self.policy.key_change_courtesy_for_altered_letters
            && current_measure_changed_letters.contains(&event.spelling.letter)
        {
            return (
                AccidentalGlyph::from_accidental(target_acc),
                self.policy.courtesy_display_mode(),
                AccidentalReason::KeyChangeCourtesy,
            );
        }

        (
            AccidentalGlyph::None,
            AccidentalDisplayMode::Hidden,
            AccidentalReason::KeySignatureInherited,
        )
    }

    fn resolve_glyph(&self, previous: Accidental, target: Accidental) -> AccidentalGlyph {
        if self.policy.use_compound_double_resolution {
            match (previous, target) {
                (Accidental::DoubleSharp, Accidental::Sharp) => {
                    return AccidentalGlyph::NaturalSharp;
                }
                (Accidental::DoubleFlat, Accidental::Flat) => {
                    return AccidentalGlyph::NaturalFlat;
                }
                _ => {}
            }
        }
        AccidentalGlyph::from_accidental(target)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MelodicDirection {
    Ascending,
    Descending,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpellingContext {
    pub key_signature: KeySignature,
    pub melodic_direction: MelodicDirection,
    pub allow_double_accidentals: bool,
    pub prefer_harmonic_minor_leading_tone: bool,
    pub previous_midi: Option<u8>,
}

impl SpellingContext {
    pub fn for_key(key_signature: KeySignature) -> Self {
        Self {
            key_signature,
            melodic_direction: MelodicDirection::Neutral,
            allow_double_accidentals: false,
            prefer_harmonic_minor_leading_tone: true,
            previous_midi: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnharmonicCandidate {
    pub spelling: PitchSpelling,
    pub penalty_score: i32,
    pub is_diatonic_in_key: bool,
    pub matches_harmonic_minor_leading_tone: bool,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiSpellingResult {
    pub midi_pitch: u8,
    pub best: EnharmonicCandidate,
    pub alternatives: Vec<EnharmonicCandidate>,
}

pub fn enumerate_enharmonic_spellings(
    midi_pitch: u8,
    allow_double_accidentals: bool,
) -> Result<Vec<PitchSpelling>, ScoreRuleError> {
    if midi_pitch > MAX_MIDI_PITCH {
        return Err(ScoreRuleError::InvalidMidiPitch(midi_pitch));
    }

    let target = i32::from(midi_pitch);
    let base_octave = (target / 12) - 1;
    let accidentals: &[Accidental] = if allow_double_accidentals {
        &[
            Accidental::DoubleFlat,
            Accidental::Flat,
            Accidental::Natural,
            Accidental::Sharp,
            Accidental::DoubleSharp,
        ]
    } else {
        &[Accidental::Flat, Accidental::Natural, Accidental::Sharp]
    };

    let mut results = Vec::new();
    for octave in (base_octave - 1)..=(base_octave + 1) {
        if !(-2..=10).contains(&octave) {
            continue;
        }
        for letter in DiatonicLetter::all() {
            for &accidental in accidentals {
                let computed = (octave + 1) * 12
                    + i32::from(letter.semitone_offset())
                    + i32::from(accidental.semitone_delta());
                if computed == target {
                    results.push(PitchSpelling::new(letter, accidental, octave as i8));
                }
            }
        }
    }
    results.sort_by_key(|spelling| {
        (
            spelling.accidental.complexity_cost(),
            spelling.octave,
            spelling.letter,
            spelling.accidental,
        )
    });
    Ok(results)
}

pub fn spell_midi_pitch(
    midi_pitch: u8,
    context: &SpellingContext,
) -> Result<MidiSpellingResult, ScoreRuleError> {
    let candidates_raw =
        enumerate_enharmonic_spellings(midi_pitch, context.allow_double_accidentals)?;
    let effective_direction = match context.melodic_direction {
        MelodicDirection::Neutral => match context.previous_midi {
            Some(prev) if midi_pitch > prev => MelodicDirection::Ascending,
            Some(prev) if midi_pitch < prev => MelodicDirection::Descending,
            _ => MelodicDirection::Neutral,
        },
        other => other,
    };

    let leading_tone = if context.prefer_harmonic_minor_leading_tone {
        context.key_signature.harmonic_minor_leading_tone()
    } else {
        None
    };

    let mut scored: Vec<EnharmonicCandidate> = candidates_raw
        .into_iter()
        .map(|spelling| {
            let key_acc = context.key_signature.accidental_for(spelling.letter);
            let is_diatonic_in_key = key_acc == spelling.accidental;
            let matches_harmonic_minor_leading_tone = leading_tone
                .map(|(lead_letter, lead_acc)| {
                    lead_letter == spelling.letter && lead_acc == spelling.accidental
                })
                .unwrap_or(false);

            let mut penalty = 0i32;

            if is_diatonic_in_key {
                penalty -= 100;
            } else {
                penalty += 20;
            }

            if matches_harmonic_minor_leading_tone {
                penalty -= 80;
            }

            penalty += spelling.accidental.complexity_cost() * 12;

            let is_white_key_enharmonic = matches!(
                (spelling.letter, spelling.accidental),
                (DiatonicLetter::E, Accidental::Sharp)
                    | (DiatonicLetter::B, Accidental::Sharp)
                    | (DiatonicLetter::F, Accidental::Flat)
                    | (DiatonicLetter::C, Accidental::Flat)
            );
            if is_white_key_enharmonic
                && !is_diatonic_in_key
                && !matches_harmonic_minor_leading_tone
            {
                penalty += 35;
            }

            let fifths = context.key_signature.fifths();
            if fifths > 0 {
                match spelling.accidental {
                    Accidental::Sharp => penalty -= 8,
                    Accidental::Flat => penalty += 8,
                    _ => {}
                }
            } else if fifths < 0 {
                match spelling.accidental {
                    Accidental::Flat => penalty -= 8,
                    Accidental::Sharp => penalty += 8,
                    _ => {}
                }
            }

            match effective_direction {
                MelodicDirection::Ascending => match spelling.accidental {
                    Accidental::Sharp | Accidental::DoubleSharp => penalty -= 6,
                    Accidental::Flat | Accidental::DoubleFlat => penalty += 6,
                    Accidental::Natural => {}
                },
                MelodicDirection::Descending => match spelling.accidental {
                    Accidental::Flat | Accidental::DoubleFlat => penalty -= 6,
                    Accidental::Sharp | Accidental::DoubleSharp => penalty += 6,
                    Accidental::Natural => {}
                },
                MelodicDirection::Neutral => {}
            }

            let reason_zh = if is_diatonic_in_key {
                format!(
                    "完全符合 {} 调号自然音级",
                    context.key_signature.display_name_zh()
                )
            } else if matches_harmonic_minor_leading_tone {
                format!(
                    "符合 {} 和声小调升高导音拼写",
                    context.key_signature.display_name_zh()
                )
            } else if spelling.accidental.is_double() {
                "使用重升降记号以满足同音异名拼写需求".to_string()
            } else {
                format!(
                    "按 {} 调性倾向与旋律进行方向优选同音异名拼写",
                    context.key_signature.display_name_zh()
                )
            };

            EnharmonicCandidate {
                spelling,
                penalty_score: penalty,
                is_diatonic_in_key,
                matches_harmonic_minor_leading_tone,
                reason_zh,
            }
        })
        .collect();

    scored.sort_by_key(|candidate| {
        (
            candidate.penalty_score,
            candidate.spelling.accidental.complexity_cost(),
            candidate.spelling.octave,
            candidate.spelling.letter,
            candidate.spelling.accidental,
        )
    });

    let mut iter = scored.into_iter();
    let best = iter
        .next()
        .ok_or(ScoreRuleError::InvalidMidiPitch(midi_pitch))?;
    let alternatives: Vec<EnharmonicCandidate> = iter.collect();

    Ok(MidiSpellingResult {
        midi_pitch,
        best,
        alternatives,
    })
}

pub fn spell_midi_sequence(
    pitches: &[u8],
    key_signature: KeySignature,
    allow_double_accidentals: bool,
    prefer_harmonic_minor_leading_tone: bool,
) -> Result<Vec<MidiSpellingResult>, ScoreRuleError> {
    let mut results = Vec::with_capacity(pitches.len());
    let mut previous_midi = None;
    for &pitch in pitches {
        let context = SpellingContext {
            key_signature,
            melodic_direction: MelodicDirection::Neutral,
            allow_double_accidentals,
            prefer_harmonic_minor_leading_tone,
            previous_midi,
        };
        let spelled = spell_midi_pitch(pitch, &context)?;
        previous_midi = Some(pitch);
        results.push(spelled);
    }
    Ok(results)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScoreRuleError {
    InvalidFifths(i8),
    InvalidMidiPitch(u8),
    PitchOutOfMidiRange {
        letter: DiatonicLetter,
        accidental: Accidental,
        octave: i8,
        computed: i32,
    },
    DuplicateEventId(u64),
    ConflictingKeyChange {
        measure_index: u32,
    },
    TieWithoutPrecedingNote {
        event_id: u64,
        measure_index: u32,
    },
    TiePitchMismatch {
        event_id: u64,
        expected: Accidental,
        actual: Accidental,
    },
    ParallelKeyOutOfRange {
        from_fifths: i8,
        target_fifths: i8,
    },
}

impl fmt::Display for ScoreRuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFifths(fifths) => {
                write!(f, "无效的五度圈升降号数量：{fifths}，合法范围为 -7 至 +7")
            }
            Self::InvalidMidiPitch(pitch) => {
                write!(f, "无效的 MIDI 音高值：{pitch}，合法范围为 0 至 127")
            }
            Self::PitchOutOfMidiRange {
                letter,
                accidental,
                octave,
                computed,
            } => write!(
                f,
                "拼写音高超出 MIDI 合法范围（0 至 127）：{}{}{} 对应数值 {}",
                letter.label(),
                accidental.symbol(),
                octave,
                computed
            ),
            Self::DuplicateEventId(event_id) => {
                write!(f, "音符事件编号重复：{event_id}")
            }
            Self::ConflictingKeyChange { measure_index } => {
                write!(f, "第 {} 小节存在冲突的重复调号变更定义", measure_index + 1)
            }
            Self::TieWithoutPrecedingNote {
                event_id,
                measure_index,
            } => write!(
                f,
                "事件 {event_id}（第 {} 小节）声明承接前序延音线，但未找到匹配的前序延音线起点",
                measure_index + 1
            ),
            Self::TiePitchMismatch {
                event_id,
                expected,
                actual,
            } => write!(
                f,
                "事件 {event_id} 的延音线临时记号不一致：前序为{}，当前为{}",
                expected.label_zh(),
                actual.label_zh()
            ),
            Self::ParallelKeyOutOfRange {
                from_fifths,
                target_fifths,
            } => write!(
                f,
                "调号五度圈值 {from_fifths} 的同主音大小调超出 -7 至 +7 合法范围（目标值 {target_fifths}）"
            ),
        }
    }
}

impl Error for ScoreRuleError {}

#[cfg(test)]
mod tests;
