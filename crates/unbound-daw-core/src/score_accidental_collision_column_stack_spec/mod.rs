use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_NOTEHEAD_TO_ACCIDENTAL_GAP: f64 = 0.30;
const DEFAULT_COLUMN_GAP: f64 = 0.22;
const DEFAULT_VERTICAL_GAP: f64 = 0.16;
const DEFAULT_PARENTHESIS_EXTRA_WIDTH: f64 = 0.72;
const DEFAULT_PARENTHESIS_EXTRA_VERTICAL: f64 = 0.10;
const DEFAULT_MAX_COLUMNS: usize = 16;
const DEFAULT_NOTEHEAD_HALF_HEIGHT: f64 = 0.50;
const DEFAULT_STAFF_STEP_HEIGHT: f64 = 0.50;
const GEOMETRY_EPSILON: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchLetter {
    C = 0,
    D = 1,
    E = 2,
    F = 3,
    G = 4,
    A = 5,
    B = 6,
}

impl PitchLetter {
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

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Option<Self> {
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

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::C => "C音",
            Self::D => "D音",
            Self::E => "E音",
            Self::F => "F音",
            Self::G => "G音",
            Self::A => "A音",
            Self::B => "B音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DiatonicPitch {
    pub octave: i8,
    pub letter: PitchLetter,
}

impl DiatonicPitch {
    pub fn new(letter: PitchLetter, octave: i8) -> Self {
        Self { octave, letter }
    }

    pub fn diatonic_number(self) -> i32 {
        (self.octave as i32) * 7 + (self.letter.index() as i32)
    }

    pub fn from_diatonic_number(number: i32) -> Self {
        let octave = number.div_euclid(7) as i8;
        let rem = number.rem_euclid(7) as usize;
        let letter = PitchLetter::from_index(rem).unwrap_or(PitchLetter::C);
        Self { octave, letter }
    }

    pub fn staff_step_relative_to(self, reference_middle_line: Self) -> i32 {
        self.diatonic_number() - reference_middle_line.diatonic_number()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccidentalKind {
    DoubleFlat,
    ThreeQuarterFlat,
    Flat,
    QuarterFlat,
    Natural,
    QuarterSharp,
    Sharp,
    ThreeQuarterSharp,
    DoubleSharp,
}

impl AccidentalKind {
    pub fn quarter_tone_offset(self) -> i8 {
        match self {
            Self::DoubleFlat => -4,
            Self::ThreeQuarterFlat => -3,
            Self::Flat => -2,
            Self::QuarterFlat => -1,
            Self::Natural => 0,
            Self::QuarterSharp => 1,
            Self::Sharp => 2,
            Self::ThreeQuarterSharp => 3,
            Self::DoubleSharp => 4,
        }
    }

    pub fn is_microtonal(self) -> bool {
        matches!(
            self,
            Self::ThreeQuarterFlat
                | Self::QuarterFlat
                | Self::QuarterSharp
                | Self::ThreeQuarterSharp
        )
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::DoubleFlat => "重降号",
            Self::ThreeQuarterFlat => "四分之三降号",
            Self::Flat => "降号",
            Self::QuarterFlat => "四分之一降号",
            Self::Natural => "还原号",
            Self::QuarterSharp => "四分之一升号",
            Self::Sharp => "升号",
            Self::ThreeQuarterSharp => "四分之三升号",
            Self::DoubleSharp => "重升号",
        }
    }

    pub fn default_metrics(self) -> AccidentalGlyphMetrics {
        match self {
            Self::DoubleFlat => AccidentalGlyphMetrics {
                width: 1.65,
                ascent: 1.75,
                descent: 0.72,
            },
            Self::ThreeQuarterFlat => AccidentalGlyphMetrics {
                width: 1.72,
                ascent: 1.75,
                descent: 0.72,
            },
            Self::Flat => AccidentalGlyphMetrics {
                width: 0.92,
                ascent: 1.75,
                descent: 0.72,
            },
            Self::QuarterFlat => AccidentalGlyphMetrics {
                width: 0.95,
                ascent: 1.75,
                descent: 0.72,
            },
            Self::Natural => AccidentalGlyphMetrics {
                width: 0.78,
                ascent: 1.38,
                descent: 1.38,
            },
            Self::QuarterSharp => AccidentalGlyphMetrics {
                width: 0.86,
                ascent: 1.42,
                descent: 1.42,
            },
            Self::Sharp => AccidentalGlyphMetrics {
                width: 1.04,
                ascent: 1.42,
                descent: 1.42,
            },
            Self::ThreeQuarterSharp => AccidentalGlyphMetrics {
                width: 1.48,
                ascent: 1.42,
                descent: 1.42,
            },
            Self::DoubleSharp => AccidentalGlyphMetrics {
                width: 1.05,
                ascent: 0.54,
                descent: 0.54,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AccidentalGlyphMetrics {
    pub width: f64,
    pub ascent: f64,
    pub descent: f64,
}

impl AccidentalGlyphMetrics {
    pub fn new(width: f64, ascent: f64, descent: f64) -> Self {
        Self {
            width,
            ascent,
            descent,
        }
    }

    pub fn is_valid(self) -> bool {
        self.width.is_finite()
            && self.ascent.is_finite()
            && self.descent.is_finite()
            && self.width > 0.0
            && self.ascent >= 0.0
            && self.descent >= 0.0
            && (self.ascent + self.descent) > 0.0
    }

    pub fn with_parentheses(self, extra_width: f64, extra_vertical: f64) -> Self {
        Self {
            width: self.width + extra_width,
            ascent: self.ascent + extra_vertical,
            descent: self.descent + extra_vertical,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AccidentalBox {
    pub left: f64,
    pub right: f64,
    pub bottom: f64,
    pub top: f64,
}

impl AccidentalBox {
    pub fn new(left: f64, right: f64, bottom: f64, top: f64) -> Self {
        Self {
            left,
            right,
            bottom,
            top,
        }
    }

    pub fn is_valid(self) -> bool {
        self.left.is_finite()
            && self.right.is_finite()
            && self.bottom.is_finite()
            && self.top.is_finite()
            && self.right >= self.left
            && self.top >= self.bottom
    }

    pub fn width(self) -> f64 {
        self.right - self.left
    }

    pub fn height(self) -> f64 {
        self.top - self.bottom
    }

    pub fn center_x(self) -> f64 {
        (self.left + self.right) * 0.5
    }

    pub fn center_y(self) -> f64 {
        (self.bottom + self.top) * 0.5
    }

    pub fn padded(self, horizontal_gap: f64, vertical_gap: f64) -> Self {
        Self {
            left: self.left - horizontal_gap,
            right: self.right + horizontal_gap,
            bottom: self.bottom - vertical_gap,
            top: self.top + vertical_gap,
        }
    }

    pub fn vertical_overlaps_with_clearance(self, other: Self, vertical_gap: f64) -> bool {
        self.bottom < other.top + vertical_gap - GEOMETRY_EPSILON
            && other.bottom < self.top + vertical_gap - GEOMETRY_EPSILON
    }

    pub fn horizontal_overlaps_with_clearance(self, other: Self, horizontal_gap: f64) -> bool {
        self.left < other.right + horizontal_gap - GEOMETRY_EPSILON
            && other.left < self.right + horizontal_gap - GEOMETRY_EPSILON
    }

    pub fn intersects(self, other: Self) -> bool {
        self.intersects_with_clearance(other, 0.0, 0.0)
    }

    pub fn intersects_with_clearance(
        self,
        other: Self,
        horizontal_gap: f64,
        vertical_gap: f64,
    ) -> bool {
        self.horizontal_overlaps_with_clearance(other, horizontal_gap)
            && self.vertical_overlaps_with_clearance(other, vertical_gap)
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            right: self.right.max(other.right),
            bottom: self.bottom.min(other.bottom),
            top: self.top.max(other.top),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AccidentalLayoutError {
    InvalidSpacingParam {
        field: &'static str,
        value: f64,
    },
    InvalidGlyphMetrics {
        kind: AccidentalKind,
    },
    InvalidNoteheadBounds {
        note_id: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    InvalidKeySignatureFifths {
        fifths: i8,
    },
    ColumnLimitExceeded {
        max_columns: usize,
        note_id: u64,
    },
    NonFiniteCoordinate {
        note_id: u64,
    },
    CollisionDetected {
        left_note_id: u64,
        right_note_id: u64,
    },
    NoteheadCollisionDetected {
        accidental_note_id: u64,
        obstacle_note_id: u64,
    },
}

impl fmt::Display for AccidentalLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSpacingParam { field, value } => {
                write!(
                    f,
                    "布局间距参数无效：字段「{}」取值 {} 不合法",
                    field, value
                )
            }
            Self::InvalidGlyphMetrics { kind } => {
                write!(f, "临时变音记号字形度量无效：{}", kind.display_name_zh())
            }
            Self::InvalidNoteheadBounds { note_id } => {
                write!(f, "音头包围盒边界无效：音符编号 {}", note_id)
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "同一拍内存在重复的音符编号：{}", note_id)
            }
            Self::InvalidKeySignatureFifths { fifths } => {
                write!(f, "调号五度圈数量越界：{}（允许范围 -7 至 7）", fifths)
            }
            Self::ColumnLimitExceeded {
                max_columns,
                note_id,
            } => {
                write!(
                    f,
                    "临时变音记号列堆叠数量超出上限 {}：音符编号 {}",
                    max_columns, note_id
                )
            }
            Self::NonFiniteCoordinate { note_id } => {
                write!(f, "音符或音头坐标包含非有限浮点数：音符编号 {}", note_id)
            }
            Self::CollisionDetected {
                left_note_id,
                right_note_id,
            } => {
                write!(
                    f,
                    "检测到临时变音记号包围盒碰撞：音符 {} 与音符 {}",
                    left_note_id, right_note_id
                )
            }
            Self::NoteheadCollisionDetected {
                accidental_note_id,
                obstacle_note_id,
            } => {
                write!(
                    f,
                    "检测到临时变音记号与音头发生碰撞：变音音符 {} 与音头音符 {}",
                    accidental_note_id, obstacle_note_id
                )
            }
        }
    }
}

impl Error for AccidentalLayoutError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeySignatureState {
    alterations: BTreeMap<PitchLetter, AccidentalKind>,
}

impl Default for KeySignatureState {
    fn default() -> Self {
        Self::c_major()
    }
}

impl KeySignatureState {
    pub fn c_major() -> Self {
        Self {
            alterations: BTreeMap::new(),
        }
    }

    pub fn from_fifths(fifths: i8) -> Result<Self, AccidentalLayoutError> {
        if !(-7..=7).contains(&fifths) {
            return Err(AccidentalLayoutError::InvalidKeySignatureFifths { fifths });
        }
        let sharp_order = [
            PitchLetter::F,
            PitchLetter::C,
            PitchLetter::G,
            PitchLetter::D,
            PitchLetter::A,
            PitchLetter::E,
            PitchLetter::B,
        ];
        let flat_order = [
            PitchLetter::B,
            PitchLetter::E,
            PitchLetter::A,
            PitchLetter::D,
            PitchLetter::G,
            PitchLetter::C,
            PitchLetter::F,
        ];
        let mut alterations = BTreeMap::new();
        if fifths > 0 {
            for letter in sharp_order.iter().take(fifths as usize) {
                alterations.insert(*letter, AccidentalKind::Sharp);
            }
        } else if fifths < 0 {
            for letter in flat_order.iter().take(fifths.unsigned_abs() as usize) {
                alterations.insert(*letter, AccidentalKind::Flat);
            }
        }
        Ok(Self { alterations })
    }

    pub fn from_custom(alterations: BTreeMap<PitchLetter, AccidentalKind>) -> Self {
        let mut cleaned = BTreeMap::new();
        for (letter, kind) in alterations {
            if kind != AccidentalKind::Natural {
                cleaned.insert(letter, kind);
            }
        }
        Self {
            alterations: cleaned,
        }
    }

    pub fn accidental_for(&self, letter: PitchLetter) -> AccidentalKind {
        self.alterations
            .get(&letter)
            .copied()
            .unwrap_or(AccidentalKind::Natural)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CautionaryReason {
    CrossOctaveConflict,
    PreviousMeasureAlteration,
    CrossVoiceSameStaff,
    ExplicitUserCautionary,
}

impl CautionaryReason {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::CrossOctaveConflict => "跨八度同音名变音提示",
            Self::PreviousMeasureAlteration => "前一小节变音跨小节还原提示",
            Self::CrossVoiceSameStaff => "同谱表跨声部变音提示",
            Self::ExplicitUserCautionary => "显式指定提示性变音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccidentalVisibility {
    Hidden,
    Standard,
    Cautionary {
        parenthesized: bool,
        reason: CautionaryReason,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeasureAccidentalRuleConfig {
    pub carry_within_measure_same_octave: bool,
    pub cautionary_on_cross_octave_conflict: bool,
    pub cautionary_after_previous_measure_alteration: bool,
    pub cautionary_cross_voice_same_staff: bool,
    pub cautionary_use_parentheses: bool,
    pub tied_continuation_suppresses_accidental: bool,
}

impl Default for MeasureAccidentalRuleConfig {
    fn default() -> Self {
        Self {
            carry_within_measure_same_octave: true,
            cautionary_on_cross_octave_conflict: true,
            cautionary_after_previous_measure_alteration: true,
            cautionary_cross_voice_same_staff: true,
            cautionary_use_parentheses: true,
            tied_continuation_suppresses_accidental: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeasureNoteEvent {
    pub note_id: u64,
    pub voice_id: u8,
    pub pitch: DiatonicPitch,
    pub sounding_accidental: AccidentalKind,
    pub is_tied_continuation: bool,
    pub force_show: bool,
    pub force_cautionary: bool,
    pub shared_notehead_group: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccidentalResolution {
    pub note_id: u64,
    pub voice_id: u8,
    pub pitch: DiatonicPitch,
    pub displayed_accidental: Option<AccidentalKind>,
    pub visibility: AccidentalVisibility,
}

#[derive(Debug, Clone)]
pub struct MeasureAccidentalTracker {
    key_signature: KeySignatureState,
    config: MeasureAccidentalRuleConfig,
    current_measure_active: BTreeMap<DiatonicPitch, AccidentalKind>,
    current_measure_altered_octaves: BTreeMap<PitchLetter, BTreeMap<i8, AccidentalKind>>,
    current_measure_voice_state: BTreeMap<DiatonicPitch, BTreeMap<u8, AccidentalKind>>,
    previous_measure_deviations: BTreeMap<DiatonicPitch, AccidentalKind>,
}

impl MeasureAccidentalTracker {
    pub fn new(key_signature: KeySignatureState, config: MeasureAccidentalRuleConfig) -> Self {
        Self {
            key_signature,
            config,
            current_measure_active: BTreeMap::new(),
            current_measure_altered_octaves: BTreeMap::new(),
            current_measure_voice_state: BTreeMap::new(),
            previous_measure_deviations: BTreeMap::new(),
        }
    }

    pub fn key_signature(&self) -> &KeySignatureState {
        &self.key_signature
    }

    pub fn config(&self) -> MeasureAccidentalRuleConfig {
        self.config
    }

    pub fn active_accidental_for(&self, pitch: DiatonicPitch) -> AccidentalKind {
        self.current_measure_active
            .get(&pitch)
            .copied()
            .unwrap_or_else(|| self.key_signature.accidental_for(pitch.letter))
    }

    pub fn advance_measure(&mut self) {
        self.previous_measure_deviations.clear();
        for (pitch, kind) in &self.current_measure_active {
            let key_kind = self.key_signature.accidental_for(pitch.letter);
            if *kind != key_kind {
                self.previous_measure_deviations.insert(*pitch, *kind);
            }
        }
        self.current_measure_active.clear();
        self.current_measure_altered_octaves.clear();
        self.current_measure_voice_state.clear();
    }

    pub fn resolve_note(&mut self, event: &MeasureNoteEvent) -> AccidentalResolution {
        let resolution = self.evaluate_note(event, &BTreeMap::new(), &BTreeSet::new());
        self.commit_note(event);
        resolution
    }

    pub fn resolve_beat_chord(&mut self, events: &[MeasureNoteEvent]) -> Vec<AccidentalResolution> {
        let mut beat_letter_octaves: BTreeMap<PitchLetter, BTreeMap<i8, BTreeSet<AccidentalKind>>> =
            BTreeMap::new();
        for ev in events {
            beat_letter_octaves
                .entry(ev.pitch.letter)
                .or_default()
                .entry(ev.pitch.octave)
                .or_default()
                .insert(ev.sounding_accidental);
        }

        let mut shown_shared_groups: BTreeSet<(u32, DiatonicPitch, AccidentalKind)> =
            BTreeSet::new();
        let mut results = Vec::with_capacity(events.len());
        for ev in events {
            let resolution = self.evaluate_note(ev, &beat_letter_octaves, &shown_shared_groups);
            if let Some(group_id) = ev.shared_notehead_group
                && resolution.displayed_accidental.is_some()
            {
                shown_shared_groups.insert((group_id, ev.pitch, ev.sounding_accidental));
            }
            results.push(resolution);
        }

        for ev in events {
            self.commit_note(ev);
        }
        results
    }

    fn evaluate_note(
        &self,
        event: &MeasureNoteEvent,
        beat_letter_octaves: &BTreeMap<PitchLetter, BTreeMap<i8, BTreeSet<AccidentalKind>>>,
        shown_shared_groups: &BTreeSet<(u32, DiatonicPitch, AccidentalKind)>,
    ) -> AccidentalResolution {
        if let Some(group_id) = event.shared_notehead_group
            && !event.force_show
            && !event.force_cautionary
            && shown_shared_groups.contains(&(group_id, event.pitch, event.sounding_accidental))
        {
            return AccidentalResolution {
                note_id: event.note_id,
                voice_id: event.voice_id,
                pitch: event.pitch,
                displayed_accidental: None,
                visibility: AccidentalVisibility::Hidden,
            };
        }

        if event.is_tied_continuation
            && self.config.tied_continuation_suppresses_accidental
            && !event.force_show
            && !event.force_cautionary
        {
            return AccidentalResolution {
                note_id: event.note_id,
                voice_id: event.voice_id,
                pitch: event.pitch,
                displayed_accidental: None,
                visibility: AccidentalVisibility::Hidden,
            };
        }

        if event.force_cautionary {
            return AccidentalResolution {
                note_id: event.note_id,
                voice_id: event.voice_id,
                pitch: event.pitch,
                displayed_accidental: Some(event.sounding_accidental),
                visibility: AccidentalVisibility::Cautionary {
                    parenthesized: self.config.cautionary_use_parentheses,
                    reason: CautionaryReason::ExplicitUserCautionary,
                },
            };
        }

        let key_kind = self.key_signature.accidental_for(event.pitch.letter);
        let active_kind = self.active_accidental_for(event.pitch);
        let pitch_already_set_in_measure = self.current_measure_active.contains_key(&event.pitch);

        if event.force_show {
            return AccidentalResolution {
                note_id: event.note_id,
                voice_id: event.voice_id,
                pitch: event.pitch,
                displayed_accidental: Some(event.sounding_accidental),
                visibility: AccidentalVisibility::Standard,
            };
        }

        if !self.config.carry_within_measure_same_octave {
            if event.sounding_accidental != key_kind {
                return AccidentalResolution {
                    note_id: event.note_id,
                    voice_id: event.voice_id,
                    pitch: event.pitch,
                    displayed_accidental: Some(event.sounding_accidental),
                    visibility: AccidentalVisibility::Standard,
                };
            }
        } else if event.sounding_accidental != active_kind {
            return AccidentalResolution {
                note_id: event.note_id,
                voice_id: event.voice_id,
                pitch: event.pitch,
                displayed_accidental: Some(event.sounding_accidental),
                visibility: AccidentalVisibility::Standard,
            };
        }

        if let Some(oct_map) = beat_letter_octaves.get(&event.pitch.letter)
            && let Some(same_oct_kinds) = oct_map.get(&event.pitch.octave)
            && same_oct_kinds.len() > 1
        {
            return AccidentalResolution {
                note_id: event.note_id,
                voice_id: event.voice_id,
                pitch: event.pitch,
                displayed_accidental: Some(event.sounding_accidental),
                visibility: AccidentalVisibility::Standard,
            };
        }

        if self.config.cautionary_cross_voice_same_staff
            && let Some(voice_map) = self.current_measure_voice_state.get(&event.pitch)
        {
            let other_voice_altered = voice_map.iter().any(|(&v, &k)| {
                v != event.voice_id && k == event.sounding_accidental && k != key_kind
            });
            let self_voice_seen = voice_map.contains_key(&event.voice_id);
            if other_voice_altered && !self_voice_seen {
                return AccidentalResolution {
                    note_id: event.note_id,
                    voice_id: event.voice_id,
                    pitch: event.pitch,
                    displayed_accidental: Some(event.sounding_accidental),
                    visibility: AccidentalVisibility::Cautionary {
                        parenthesized: self.config.cautionary_use_parentheses,
                        reason: CautionaryReason::CrossVoiceSameStaff,
                    },
                };
            }
        }

        if self.config.cautionary_on_cross_octave_conflict && !pitch_already_set_in_measure {
            let earlier_other_octave_conflict = self
                .current_measure_altered_octaves
                .get(&event.pitch.letter)
                .is_some_and(|octaves| {
                    octaves.iter().any(|(&oct, &kind)| {
                        oct != event.pitch.octave && kind != event.sounding_accidental
                    })
                });
            let same_beat_other_octave_conflict = beat_letter_octaves
                .get(&event.pitch.letter)
                .is_some_and(|octaves| {
                    octaves.iter().any(|(&oct, kinds)| {
                        oct != event.pitch.octave
                            && kinds.iter().any(|&k| k != event.sounding_accidental)
                    })
                });
            if earlier_other_octave_conflict || same_beat_other_octave_conflict {
                return AccidentalResolution {
                    note_id: event.note_id,
                    voice_id: event.voice_id,
                    pitch: event.pitch,
                    displayed_accidental: Some(event.sounding_accidental),
                    visibility: AccidentalVisibility::Cautionary {
                        parenthesized: self.config.cautionary_use_parentheses,
                        reason: CautionaryReason::CrossOctaveConflict,
                    },
                };
            }
        }

        if self.config.cautionary_after_previous_measure_alteration
            && !pitch_already_set_in_measure
            && let Some(&prev_kind) = self.previous_measure_deviations.get(&event.pitch)
            && prev_kind != event.sounding_accidental
        {
            return AccidentalResolution {
                note_id: event.note_id,
                voice_id: event.voice_id,
                pitch: event.pitch,
                displayed_accidental: Some(event.sounding_accidental),
                visibility: AccidentalVisibility::Cautionary {
                    parenthesized: self.config.cautionary_use_parentheses,
                    reason: CautionaryReason::PreviousMeasureAlteration,
                },
            };
        }

        AccidentalResolution {
            note_id: event.note_id,
            voice_id: event.voice_id,
            pitch: event.pitch,
            displayed_accidental: None,
            visibility: AccidentalVisibility::Hidden,
        }
    }

    fn commit_note(&mut self, event: &MeasureNoteEvent) {
        self.current_measure_active
            .insert(event.pitch, event.sounding_accidental);
        self.current_measure_altered_octaves
            .entry(event.pitch.letter)
            .or_default()
            .insert(event.pitch.octave, event.sounding_accidental);
        self.current_measure_voice_state
            .entry(event.pitch)
            .or_default()
            .insert(event.voice_id, event.sounding_accidental);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteheadObstacle {
    pub note_id: u64,
    pub voice_id: u8,
    pub diatonic_step: i32,
    pub left_x: f64,
    pub right_x: f64,
    pub half_height: f64,
    pub shared_notehead_group: Option<u32>,
}

impl NoteheadObstacle {
    pub fn standard(note_id: u64, voice_id: u8, diatonic_step: i32, notehead_width: f64) -> Self {
        Self {
            note_id,
            voice_id,
            diatonic_step,
            left_x: 0.0,
            right_x: notehead_width,
            half_height: DEFAULT_NOTEHEAD_HALF_HEIGHT,
            shared_notehead_group: None,
        }
    }

    pub fn displaced(
        note_id: u64,
        voice_id: u8,
        diatonic_step: i32,
        left_x: f64,
        notehead_width: f64,
    ) -> Self {
        Self {
            note_id,
            voice_id,
            diatonic_step,
            left_x,
            right_x: left_x + notehead_width,
            half_height: DEFAULT_NOTEHEAD_HALF_HEIGHT,
            shared_notehead_group: None,
        }
    }

    pub fn bounding_box(&self, staff_step_height: f64) -> AccidentalBox {
        let center_y = (self.diatonic_step as f64) * staff_step_height;
        AccidentalBox::new(
            self.left_x,
            self.right_x,
            center_y - self.half_height,
            center_y + self.half_height,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackingOrderPolicy {
    ElaineGouldClassic,
    TopToBottomStrict,
    OutsideInAlternating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteheadAvoidanceMode {
    UniformChordAnchor,
    PerZoneObstacleAvoidance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnAlignment {
    RightAligned,
    Centered,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccidentalLayoutConfig {
    pub notehead_to_accidental_gap: f64,
    pub column_gap: f64,
    pub vertical_gap: f64,
    pub staff_step_height: f64,
    pub parenthesis_extra_width: f64,
    pub parenthesis_extra_vertical: f64,
    pub max_columns: usize,
    pub stacking_policy: StackingOrderPolicy,
    pub avoidance_mode: NoteheadAvoidanceMode,
    pub column_alignment: ColumnAlignment,
    pub custom_metrics: BTreeMap<AccidentalKind, AccidentalGlyphMetrics>,
}

impl Default for AccidentalLayoutConfig {
    fn default() -> Self {
        Self {
            notehead_to_accidental_gap: DEFAULT_NOTEHEAD_TO_ACCIDENTAL_GAP,
            column_gap: DEFAULT_COLUMN_GAP,
            vertical_gap: DEFAULT_VERTICAL_GAP,
            staff_step_height: DEFAULT_STAFF_STEP_HEIGHT,
            parenthesis_extra_width: DEFAULT_PARENTHESIS_EXTRA_WIDTH,
            parenthesis_extra_vertical: DEFAULT_PARENTHESIS_EXTRA_VERTICAL,
            max_columns: DEFAULT_MAX_COLUMNS,
            stacking_policy: StackingOrderPolicy::ElaineGouldClassic,
            avoidance_mode: NoteheadAvoidanceMode::UniformChordAnchor,
            column_alignment: ColumnAlignment::RightAligned,
            custom_metrics: BTreeMap::new(),
        }
    }
}

impl AccidentalLayoutConfig {
    pub fn validate(&self) -> Result<(), AccidentalLayoutError> {
        let checks = [
            (
                "notehead_to_accidental_gap",
                self.notehead_to_accidental_gap,
                false,
            ),
            ("column_gap", self.column_gap, false),
            ("vertical_gap", self.vertical_gap, false),
            ("staff_step_height", self.staff_step_height, true),
            (
                "parenthesis_extra_width",
                self.parenthesis_extra_width,
                false,
            ),
            (
                "parenthesis_extra_vertical",
                self.parenthesis_extra_vertical,
                false,
            ),
        ];
        for (field, value, strictly_positive) in checks {
            if !value.is_finite()
                || (strictly_positive && value <= 0.0)
                || (!strictly_positive && value < 0.0)
            {
                return Err(AccidentalLayoutError::InvalidSpacingParam { field, value });
            }
        }
        if self.max_columns == 0 {
            return Err(AccidentalLayoutError::InvalidSpacingParam {
                field: "max_columns",
                value: 0.0,
            });
        }
        for (&kind, &metrics) in &self.custom_metrics {
            if !metrics.is_valid() {
                return Err(AccidentalLayoutError::InvalidGlyphMetrics { kind });
            }
        }
        Ok(())
    }

    pub fn metrics_for(&self, kind: AccidentalKind, parenthesized: bool) -> AccidentalGlyphMetrics {
        let base = self
            .custom_metrics
            .get(&kind)
            .copied()
            .unwrap_or_else(|| kind.default_metrics());
        if parenthesized {
            base.with_parentheses(
                self.parenthesis_extra_width,
                self.parenthesis_extra_vertical,
            )
        } else {
            base
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AccidentalRequest {
    pub note_id: u64,
    pub voice_id: u8,
    pub diatonic_step: i32,
    pub kind: AccidentalKind,
    pub is_cautionary: bool,
    pub parenthesized: bool,
}

impl AccidentalRequest {
    pub fn standard(note_id: u64, voice_id: u8, diatonic_step: i32, kind: AccidentalKind) -> Self {
        Self {
            note_id,
            voice_id,
            diatonic_step,
            kind,
            is_cautionary: false,
            parenthesized: false,
        }
    }

    pub fn cautionary(
        note_id: u64,
        voice_id: u8,
        diatonic_step: i32,
        kind: AccidentalKind,
        parenthesized: bool,
    ) -> Self {
        Self {
            note_id,
            voice_id,
            diatonic_step,
            kind,
            is_cautionary: true,
            parenthesized,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedAccidental {
    pub note_id: u64,
    pub voice_id: u8,
    pub diatonic_step: i32,
    pub kind: AccidentalKind,
    pub is_cautionary: bool,
    pub parenthesized: bool,
    pub column_index: usize,
    pub bbox: AccidentalBox,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnLayoutSummary {
    pub column_index: usize,
    pub left_x: f64,
    pub right_x: f64,
    pub width: f64,
    pub item_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccidentalStackLayoutResult {
    pub placements: Vec<PlacedAccidental>,
    pub columns: Vec<ColumnLayoutSummary>,
    pub left_boundary_x: f64,
    pub right_boundary_x: f64,
    pub accidental_total_width: f64,
    pub pre_chord_left_extension: f64,
    pub chord_total_width: f64,
    pub notehead_left_boundary_x: f64,
    pub notehead_right_boundary_x: f64,
    pub cautionary_count: usize,
    pub microtonal_count: usize,
    pub max_column_index: Option<usize>,
}

impl AccidentalStackLayoutResult {
    pub fn placement_for(&self, note_id: u64) -> Option<&PlacedAccidental> {
        self.placements.iter().find(|p| p.note_id == note_id)
    }

    pub fn verify_collision_free(
        &self,
        noteheads: &[NoteheadObstacle],
        config: &AccidentalLayoutConfig,
    ) -> Result<(), AccidentalLayoutError> {
        for i in 0..self.placements.len() {
            let a = self.placements[i];
            for b in self.placements.iter().skip(i + 1) {
                if a.bbox
                    .intersects_with_clearance(b.bbox, config.column_gap, config.vertical_gap)
                {
                    return Err(AccidentalLayoutError::CollisionDetected {
                        left_note_id: a.note_id,
                        right_note_id: b.note_id,
                    });
                }
            }
            for obs in noteheads {
                let obs_box = obs.bounding_box(config.staff_step_height);
                if a.bbox.intersects_with_clearance(
                    obs_box,
                    config.notehead_to_accidental_gap,
                    config.vertical_gap,
                ) {
                    return Err(AccidentalLayoutError::NoteheadCollisionDetected {
                        accidental_note_id: a.note_id,
                        obstacle_note_id: obs.note_id,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn summary_zh(&self) -> String {
        format!(
            "已排布 {} 个临时变音记号（含 {} 个提示性变音、{} 个微分音），占用 {} 列，左边界 {:.3} 谱间，变音区总宽 {:.3} 谱间，和弦前左伸出 {:.3} 谱间",
            self.placements.len(),
            self.cautionary_count,
            self.microtonal_count,
            self.columns.len(),
            self.left_boundary_x,
            self.accidental_total_width,
            self.pre_chord_left_extension
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct PreparedItem {
    request: AccidentalRequest,
    metrics: AccidentalGlyphMetrics,
    bottom: f64,
    top: f64,
}

pub fn layout_chord_accidentals(
    requests: &[AccidentalRequest],
    noteheads: &[NoteheadObstacle],
    config: &AccidentalLayoutConfig,
) -> Result<AccidentalStackLayoutResult, AccidentalLayoutError> {
    config.validate()?;
    validate_noteheads(noteheads, config.staff_step_height)?;

    let mut seen_note_ids = BTreeSet::new();
    for req in requests {
        if !seen_note_ids.insert(req.note_id) {
            return Err(AccidentalLayoutError::DuplicateNoteId {
                note_id: req.note_id,
            });
        }
    }

    let (notehead_left_boundary_x, notehead_right_boundary_x) =
        compute_notehead_horizontal_bounds(noteheads);

    if requests.is_empty() {
        let chord_total_width = (notehead_right_boundary_x - notehead_left_boundary_x).max(0.0);
        let pre_chord_left_extension = (-notehead_left_boundary_x).max(0.0);
        return Ok(AccidentalStackLayoutResult {
            placements: Vec::new(),
            columns: Vec::new(),
            left_boundary_x: notehead_left_boundary_x,
            right_boundary_x: notehead_left_boundary_x,
            accidental_total_width: 0.0,
            pre_chord_left_extension,
            chord_total_width,
            notehead_left_boundary_x,
            notehead_right_boundary_x,
            cautionary_count: 0,
            microtonal_count: 0,
            max_column_index: None,
        });
    }

    let mut prepared = Vec::with_capacity(requests.len());
    for &request in requests {
        let metrics = config.metrics_for(request.kind, request.parenthesized);
        if !metrics.is_valid() {
            return Err(AccidentalLayoutError::InvalidGlyphMetrics { kind: request.kind });
        }
        let center_y = (request.diatonic_step as f64) * config.staff_step_height;
        if !center_y.is_finite() {
            return Err(AccidentalLayoutError::NonFiniteCoordinate {
                note_id: request.note_id,
            });
        }
        prepared.push(PreparedItem {
            request,
            metrics,
            bottom: center_y - metrics.descent,
            top: center_y + metrics.ascent,
        });
    }

    prepared.sort_by(|a, b| {
        b.request
            .diatonic_step
            .cmp(&a.request.diatonic_step)
            .then_with(|| a.request.voice_id.cmp(&b.request.voice_id))
            .then_with(|| a.request.note_id.cmp(&b.request.note_id))
    });

    let processing_order = build_processing_order(prepared.len(), config.stacking_policy);

    let mut column_buckets: Vec<Vec<usize>> = Vec::new();
    for item_idx in processing_order {
        let candidate = prepared[item_idx];
        let mut assigned_col = None;
        for (col_idx, members) in column_buckets.iter().enumerate() {
            let collides = members.iter().any(|&member_idx| {
                let other = prepared[member_idx];
                vertical_spans_collide(
                    candidate.bottom,
                    candidate.top,
                    other.bottom,
                    other.top,
                    config.vertical_gap,
                )
            });
            if !collides {
                assigned_col = Some(col_idx);
                break;
            }
        }
        let col_idx = match assigned_col {
            Some(c) => c,
            None => {
                if column_buckets.len() >= config.max_columns {
                    return Err(AccidentalLayoutError::ColumnLimitExceeded {
                        max_columns: config.max_columns,
                        note_id: candidate.request.note_id,
                    });
                }
                column_buckets.push(Vec::new());
                column_buckets.len() - 1
            }
        };
        column_buckets[col_idx].push(item_idx);
    }

    let notehead_boxes: Vec<AccidentalBox> = noteheads
        .iter()
        .map(|obs| obs.bounding_box(config.staff_step_height))
        .collect();

    let placements = match config.avoidance_mode {
        NoteheadAvoidanceMode::UniformChordAnchor => {
            place_uniform_columns(&prepared, &column_buckets, notehead_left_boundary_x, config)
        }
        NoteheadAvoidanceMode::PerZoneObstacleAvoidance => {
            place_per_zone_columns(&prepared, &column_buckets, &notehead_boxes, config)
        }
    };

    let mut sorted_placements = placements;
    sorted_placements.sort_by(|a, b| {
        b.diatonic_step
            .cmp(&a.diatonic_step)
            .then_with(|| a.column_index.cmp(&b.column_index))
            .then_with(|| a.voice_id.cmp(&b.voice_id))
            .then_with(|| a.note_id.cmp(&b.note_id))
    });

    let columns = summarize_columns(&sorted_placements, column_buckets.len());

    let mut left_boundary_x = f64::INFINITY;
    let mut right_boundary_x = f64::NEG_INFINITY;
    let mut cautionary_count = 0usize;
    let mut microtonal_count = 0usize;
    let mut max_column_index: Option<usize> = None;

    for placed in &sorted_placements {
        left_boundary_x = left_boundary_x.min(placed.bbox.left);
        right_boundary_x = right_boundary_x.max(placed.bbox.right);
        if placed.is_cautionary {
            cautionary_count += 1;
        }
        if placed.kind.is_microtonal() {
            microtonal_count += 1;
        }
        max_column_index = Some(match max_column_index {
            Some(prev) => prev.max(placed.column_index),
            None => placed.column_index,
        });
    }

    let accidental_total_width = (right_boundary_x - left_boundary_x).max(0.0);
    let overall_left = left_boundary_x.min(notehead_left_boundary_x);
    let overall_right = right_boundary_x.max(notehead_right_boundary_x);
    let pre_chord_left_extension = (-overall_left).max(0.0);
    let chord_total_width = (overall_right - overall_left).max(0.0);

    let result = AccidentalStackLayoutResult {
        placements: sorted_placements,
        columns,
        left_boundary_x,
        right_boundary_x,
        accidental_total_width,
        pre_chord_left_extension,
        chord_total_width,
        notehead_left_boundary_x,
        notehead_right_boundary_x,
        cautionary_count,
        microtonal_count,
        max_column_index,
    };

    result.verify_collision_free(noteheads, config)?;
    Ok(result)
}

pub fn build_requests_from_resolutions(
    resolutions: &[AccidentalResolution],
    reference_middle_line: DiatonicPitch,
) -> Vec<AccidentalRequest> {
    let mut requests = Vec::new();
    for res in resolutions {
        if let Some(kind) = res.displayed_accidental {
            let (is_cautionary, parenthesized) = match res.visibility {
                AccidentalVisibility::Cautionary { parenthesized, .. } => (true, parenthesized),
                AccidentalVisibility::Standard | AccidentalVisibility::Hidden => (false, false),
            };
            requests.push(AccidentalRequest {
                note_id: res.note_id,
                voice_id: res.voice_id,
                diatonic_step: res.pitch.staff_step_relative_to(reference_middle_line),
                kind,
                is_cautionary,
                parenthesized,
            });
        }
    }
    requests
}

fn validate_noteheads(
    noteheads: &[NoteheadObstacle],
    staff_step_height: f64,
) -> Result<(), AccidentalLayoutError> {
    for obs in noteheads {
        if !obs.left_x.is_finite() || !obs.right_x.is_finite() || !obs.half_height.is_finite() {
            return Err(AccidentalLayoutError::NonFiniteCoordinate {
                note_id: obs.note_id,
            });
        }
        if obs.right_x < obs.left_x || obs.half_height <= 0.0 {
            return Err(AccidentalLayoutError::InvalidNoteheadBounds {
                note_id: obs.note_id,
            });
        }
        let bbox = obs.bounding_box(staff_step_height);
        if !bbox.is_valid() {
            return Err(AccidentalLayoutError::InvalidNoteheadBounds {
                note_id: obs.note_id,
            });
        }
    }
    Ok(())
}

fn compute_notehead_horizontal_bounds(noteheads: &[NoteheadObstacle]) -> (f64, f64) {
    if noteheads.is_empty() {
        return (0.0, 0.0);
    }
    let mut min_left = f64::INFINITY;
    let mut max_right = f64::NEG_INFINITY;
    for obs in noteheads {
        min_left = min_left.min(obs.left_x);
        max_right = max_right.max(obs.right_x);
    }
    (min_left, max_right)
}

fn build_processing_order(count: usize, policy: StackingOrderPolicy) -> Vec<usize> {
    if count <= 1 {
        return (0..count).collect();
    }
    match policy {
        StackingOrderPolicy::ElaineGouldClassic => {
            let mut order = Vec::with_capacity(count);
            order.push(0);
            order.push(count - 1);
            for idx in 1..(count - 1) {
                order.push(idx);
            }
            order
        }
        StackingOrderPolicy::TopToBottomStrict => (0..count).collect(),
        StackingOrderPolicy::OutsideInAlternating => {
            let mut order = Vec::with_capacity(count);
            let mut low = 0usize;
            let mut high = count - 1;
            while low <= high {
                order.push(low);
                if low != high {
                    order.push(high);
                }
                low += 1;
                if high == 0 {
                    break;
                }
                high -= 1;
            }
            order
        }
    }
}

fn vertical_spans_collide(
    bottom_a: f64,
    top_a: f64,
    bottom_b: f64,
    top_b: f64,
    vertical_gap: f64,
) -> bool {
    bottom_a < top_b + vertical_gap - GEOMETRY_EPSILON
        && bottom_b < top_a + vertical_gap - GEOMETRY_EPSILON
}

fn place_uniform_columns(
    prepared: &[PreparedItem],
    column_buckets: &[Vec<usize>],
    notehead_left_boundary_x: f64,
    config: &AccidentalLayoutConfig,
) -> Vec<PlacedAccidental> {
    let mut column_widths = Vec::with_capacity(column_buckets.len());
    for members in column_buckets {
        let mut max_w = 0.0f64;
        for &idx in members {
            max_w = max_w.max(prepared[idx].metrics.width);
        }
        column_widths.push(max_w);
    }

    let mut placements = Vec::with_capacity(prepared.len());
    let mut current_right = notehead_left_boundary_x - config.notehead_to_accidental_gap;

    for (col_idx, members) in column_buckets.iter().enumerate() {
        let col_width = column_widths[col_idx];
        let col_left = current_right - col_width;
        for &idx in members {
            let item = prepared[idx];
            let (left, right) = match config.column_alignment {
                ColumnAlignment::RightAligned => {
                    (current_right - item.metrics.width, current_right)
                }
                ColumnAlignment::Centered => {
                    let inset = (col_width - item.metrics.width) * 0.5;
                    (col_left + inset, current_right - inset)
                }
            };
            placements.push(PlacedAccidental {
                note_id: item.request.note_id,
                voice_id: item.request.voice_id,
                diatonic_step: item.request.diatonic_step,
                kind: item.request.kind,
                is_cautionary: item.request.is_cautionary,
                parenthesized: item.request.parenthesized,
                column_index: col_idx,
                bbox: AccidentalBox::new(left, right, item.bottom, item.top),
            });
        }
        current_right = col_left - config.column_gap;
    }

    placements
}

fn place_per_zone_columns(
    prepared: &[PreparedItem],
    column_buckets: &[Vec<usize>],
    notehead_boxes: &[AccidentalBox],
    config: &AccidentalLayoutConfig,
) -> Vec<PlacedAccidental> {
    let mut placements: Vec<PlacedAccidental> = Vec::with_capacity(prepared.len());
    let baseline_anchor = -config.notehead_to_accidental_gap;

    for (col_idx, members) in column_buckets.iter().enumerate() {
        let mut sorted_members = members.clone();
        sorted_members.sort_by(|&a, &b| {
            prepared[b]
                .request
                .diatonic_step
                .cmp(&prepared[a].request.diatonic_step)
                .then_with(|| {
                    prepared[a]
                        .request
                        .note_id
                        .cmp(&prepared[b].request.note_id)
                })
        });

        for idx in sorted_members {
            let item = prepared[idx];
            let mut right_limit = baseline_anchor;

            for obs in notehead_boxes {
                if vertical_spans_collide(
                    item.bottom,
                    item.top,
                    obs.bottom,
                    obs.top,
                    config.vertical_gap,
                ) {
                    right_limit = right_limit.min(obs.left - config.notehead_to_accidental_gap);
                }
            }

            for prior in &placements {
                if vertical_spans_collide(
                    item.bottom,
                    item.top,
                    prior.bbox.bottom,
                    prior.bbox.top,
                    config.vertical_gap,
                ) {
                    right_limit = right_limit.min(prior.bbox.left - config.column_gap);
                }
            }

            let left = right_limit - item.metrics.width;
            placements.push(PlacedAccidental {
                note_id: item.request.note_id,
                voice_id: item.request.voice_id,
                diatonic_step: item.request.diatonic_step,
                kind: item.request.kind,
                is_cautionary: item.request.is_cautionary,
                parenthesized: item.request.parenthesized,
                column_index: col_idx,
                bbox: AccidentalBox::new(left, right_limit, item.bottom, item.top),
            });
        }
    }

    placements
}

fn summarize_columns(
    placements: &[PlacedAccidental],
    column_count: usize,
) -> Vec<ColumnLayoutSummary> {
    let mut grouped: BTreeMap<usize, Vec<&PlacedAccidental>> = BTreeMap::new();
    for p in placements {
        grouped.entry(p.column_index).or_default().push(p);
    }

    let mut summaries = Vec::with_capacity(column_count);
    for (col_idx, items) in grouped {
        let mut left_x = f64::INFINITY;
        let mut right_x = f64::NEG_INFINITY;
        for item in &items {
            left_x = left_x.min(item.bbox.left);
            right_x = right_x.max(item.bbox.right);
        }
        summaries.push(ColumnLayoutSummary {
            column_index: col_idx,
            left_x,
            right_x,
            width: (right_x - left_x).max(0.0),
            item_count: items.len(),
        });
    }
    summaries.sort_by(|a, b| a.column_index.cmp(&b.column_index));
    summaries
}

pub fn compare_accidental_stack_order(a: &PlacedAccidental, b: &PlacedAccidental) -> Ordering {
    a.column_index
        .cmp(&b.column_index)
        .then_with(|| b.diatonic_step.cmp(&a.diatonic_step))
        .then_with(|| a.voice_id.cmp(&b.voice_id))
        .then_with(|| a.note_id.cmp(&b.note_id))
}

#[cfg(test)]
mod tests;
