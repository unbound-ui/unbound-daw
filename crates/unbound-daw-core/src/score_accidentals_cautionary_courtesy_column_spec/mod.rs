use core::cmp::Reverse;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_FIFTHS: i8 = -7;
const MAX_FIFTHS: i8 = 7;
const MIN_ALTER: i8 = -2;
const MAX_ALTER: i8 = 2;
const MIN_VOICE_INDEX: u8 = 1;
const MAX_VOICE_INDEX: u8 = 8;
const MAX_STAFF_INDEX: u8 = 15;
const MIN_DIATONIC_STEP: i16 = 0;
const MAX_DIATONIC_STEP: i16 = 98;
const HALF_STAFF_SPACE_MILLI_SP: i32 = 500;
const DEFAULT_CAUTIONARY_WINDOW_BARS: u32 = 2;
const DEFAULT_COLUMN_STEP_MILLI_SP: i32 = 1050;
const DEFAULT_COLUMN_GAP_MILLI_SP: i32 = 180;
const DEFAULT_HEAD_CLEARANCE_MILLI_SP: i32 = 280;
const DEFAULT_VERTICAL_GAP_MILLI_SP: i32 = 150;
const DEFAULT_SECOND_INTERVAL_OFFSET_MILLI_SP: i32 = 1180;
const DEFAULT_MAX_COLUMNS_PER_CHORD: u16 = 16;
const DEFAULT_PARENTHESES_EXTRA_WIDTH_MILLI_SP: i32 = 420;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccidentalColumnError {
    EmptyMeasures,
    InvalidMeasureIndex {
        measure_index: u32,
    },
    DuplicateMeasureIndex {
        measure_index: u32,
    },
    InvalidFifths {
        fifths: i8,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    InvalidTickRange {
        note_id: u64,
        tick_in_measure: u32,
        duration_ticks: u32,
    },
    InvalidVoiceIndex {
        note_id: u64,
        voice_index: u8,
    },
    InvalidStaffIndex {
        note_id: u64,
        staff_index: u8,
    },
    InvalidStepRange {
        note_id: u64,
        diatonic_step: i16,
    },
    InvalidAlter {
        note_id: u64,
        alter: i8,
    },
    InvalidColumnStep {
        column_step_milli_sp: i32,
    },
    InvalidVerticalGap {
        vertical_gap_milli_sp: i32,
    },
    InvalidCrossMeasureWindow {
        cautionary_window_bars: u32,
    },
    InvalidMaxColumns {
        max_columns_per_chord: u16,
    },
    InvalidTieReference {
        note_id: u64,
        tied_from_note_id: u64,
    },
    ColumnPackingOverflow {
        measure_index: u32,
        tick_in_measure: u32,
        staff_index: u8,
    },
}

impl fmt::Display for AccidentalColumnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMeasures => write!(f, "小节列表不能为空"),
            Self::InvalidMeasureIndex { measure_index } => {
                write!(f, "小节索引无效：{measure_index}，必须从 1 开始")
            }
            Self::DuplicateMeasureIndex { measure_index } => {
                write!(f, "存在重复的小节索引：{measure_index}")
            }
            Self::InvalidFifths { fifths } => {
                write!(f, "调号升降号数量无效：{fifths}，有效范围为 -7 到 7")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "存在重复的音符标识：{note_id}")
            }
            Self::InvalidTickRange {
                note_id,
                tick_in_measure,
                duration_ticks,
            } => write!(
                f,
                "音符 {note_id} 的时值参数无效：起点 {tick_in_measure}，时值 {duration_ticks}"
            ),
            Self::InvalidVoiceIndex {
                note_id,
                voice_index,
            } => write!(
                f,
                "音符 {note_id} 的声部索引无效：{voice_index}，有效范围为 1 到 8"
            ),
            Self::InvalidStaffIndex {
                note_id,
                staff_index,
            } => write!(
                f,
                "音符 {note_id} 的谱表索引无效：{staff_index}，有效范围为 0 到 15"
            ),
            Self::InvalidStepRange {
                note_id,
                diatonic_step,
            } => write!(
                f,
                "音符 {note_id} 的谱位超出有效范围：{diatonic_step}，有效范围为 0 到 98"
            ),
            Self::InvalidAlter { note_id, alter } => {
                write!(
                    f,
                    "音符 {note_id} 的变音偏移量无效：{alter}，有效范围为 -2 到 2"
                )
            }
            Self::InvalidColumnStep {
                column_step_milli_sp,
            } => write!(f, "变音列步进无效：{column_step_milli_sp}，必须大于 0"),
            Self::InvalidVerticalGap {
                vertical_gap_milli_sp,
            } => write!(f, "纵向避让间隙无效：{vertical_gap_milli_sp}，不能为负数"),
            Self::InvalidCrossMeasureWindow {
                cautionary_window_bars,
            } => write!(
                f,
                "跨小节提示性变音窗口无效：{cautionary_window_bars}，至少为 1"
            ),
            Self::InvalidMaxColumns {
                max_columns_per_chord,
            } => write!(
                f,
                "单个和弦最大变音列数无效：{max_columns_per_chord}，必须大于 0"
            ),
            Self::InvalidTieReference {
                note_id,
                tied_from_note_id,
            } => write!(
                f,
                "音符 {note_id} 的延音线来源音符 {tied_from_note_id} 不存在或音高不一致"
            ),
            Self::ColumnPackingOverflow {
                measure_index,
                tick_in_measure,
                staff_index,
            } => write!(
                f,
                "第 {measure_index} 小节谱表 {staff_index} 拍位 {tick_in_measure} 的变音列数量超出上限"
            ),
        }
    }
}

impl std::error::Error for AccidentalColumnError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpellingMode {
    Modern,
    Classical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccidentalKind {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl AccidentalKind {
    pub fn alter(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn from_alter(alter: i8) -> Option<Self> {
        match alter {
            -2 => Some(Self::DoubleFlat),
            -1 => Some(Self::Flat),
            0 => Some(Self::Natural),
            1 => Some(Self::Sharp),
            2 => Some(Self::DoubleSharp),
            _ => None,
        }
    }

    pub fn glyph_width_milli_sp(self) -> i32 {
        match self {
            Self::DoubleFlat => 1180,
            Self::Flat => 720,
            Self::Natural => 680,
            Self::Sharp => 900,
            Self::DoubleSharp => 920,
        }
    }

    pub fn glyph_top_milli_sp(self) -> i32 {
        match self {
            Self::DoubleFlat => 1750,
            Self::Flat => 1750,
            Self::Natural => 1450,
            Self::Sharp => 1500,
            Self::DoubleSharp => 550,
        }
    }

    pub fn glyph_bottom_milli_sp(self) -> i32 {
        match self {
            Self::DoubleFlat => -650,
            Self::Flat => -650,
            Self::Natural => -1450,
            Self::Sharp => -1500,
            Self::DoubleSharp => -550,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DoubleFlat => "重降号",
            Self::Flat => "降号",
            Self::Natural => "还原号",
            Self::Sharp => "升号",
            Self::DoubleSharp => "重升号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccidentalVisibility {
    Hidden,
    Standard,
    CautionaryParenthesized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccidentalReason {
    None,
    InMeasureAlteration,
    InMeasureOctaveReminder,
    CrossMeasureCautionary,
    PostTieRearticulation,
    MultiVoiceConflictReminder,
    ForcedCautionary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreNoteInput {
    pub note_id: u64,
    pub measure_index: u32,
    pub tick_in_measure: u32,
    pub duration_ticks: u32,
    pub voice_index: u8,
    pub staff_index: u8,
    pub diatonic_step: i16,
    pub alter: i8,
    pub is_tied_from_prev: bool,
    pub tied_from_note_id: Option<u64>,
    pub force_cautionary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureAccidentalInput {
    pub measure_index: u32,
    pub key_fifths: i8,
    pub notes: Vec<ScoreNoteInput>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccidentalLayoutConfig {
    pub spelling_mode: SpellingMode,
    pub cautionary_window_bars: u32,
    pub enable_multi_voice_reminder: bool,
    pub enable_post_tie_rearticulation_courtesy: bool,
    pub enable_modern_octave_courtesy: bool,
    pub column_step_milli_sp: i32,
    pub column_gap_milli_sp: i32,
    pub head_clearance_milli_sp: i32,
    pub vertical_gap_milli_sp: i32,
    pub second_interval_offset_milli_sp: i32,
    pub max_columns_per_chord: u16,
    pub parentheses_extra_width_milli_sp: i32,
}

impl AccidentalLayoutConfig {
    pub fn modern_default() -> Self {
        Self {
            spelling_mode: SpellingMode::Modern,
            cautionary_window_bars: DEFAULT_CAUTIONARY_WINDOW_BARS,
            enable_multi_voice_reminder: true,
            enable_post_tie_rearticulation_courtesy: true,
            enable_modern_octave_courtesy: false,
            column_step_milli_sp: DEFAULT_COLUMN_STEP_MILLI_SP,
            column_gap_milli_sp: DEFAULT_COLUMN_GAP_MILLI_SP,
            head_clearance_milli_sp: DEFAULT_HEAD_CLEARANCE_MILLI_SP,
            vertical_gap_milli_sp: DEFAULT_VERTICAL_GAP_MILLI_SP,
            second_interval_offset_milli_sp: DEFAULT_SECOND_INTERVAL_OFFSET_MILLI_SP,
            max_columns_per_chord: DEFAULT_MAX_COLUMNS_PER_CHORD,
            parentheses_extra_width_milli_sp: DEFAULT_PARENTHESES_EXTRA_WIDTH_MILLI_SP,
        }
    }

    pub fn classical_default() -> Self {
        Self {
            spelling_mode: SpellingMode::Classical,
            cautionary_window_bars: 3,
            enable_multi_voice_reminder: true,
            enable_post_tie_rearticulation_courtesy: true,
            enable_modern_octave_courtesy: true,
            column_step_milli_sp: DEFAULT_COLUMN_STEP_MILLI_SP,
            column_gap_milli_sp: DEFAULT_COLUMN_GAP_MILLI_SP,
            head_clearance_milli_sp: DEFAULT_HEAD_CLEARANCE_MILLI_SP,
            vertical_gap_milli_sp: DEFAULT_VERTICAL_GAP_MILLI_SP,
            second_interval_offset_milli_sp: DEFAULT_SECOND_INTERVAL_OFFSET_MILLI_SP,
            max_columns_per_chord: DEFAULT_MAX_COLUMNS_PER_CHORD,
            parentheses_extra_width_milli_sp: DEFAULT_PARENTHESES_EXTRA_WIDTH_MILLI_SP,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccidentalGlyphBox {
    pub note_id: u64,
    pub staff_index: u8,
    pub voice_index: u8,
    pub diatonic_step: i16,
    pub column_index: u16,
    pub left_milli_sp: i32,
    pub right_milli_sp: i32,
    pub top_milli_sp: i32,
    pub bottom_milli_sp: i32,
    pub kind: AccidentalKind,
    pub visibility: AccidentalVisibility,
    pub reason: AccidentalReason,
}

impl AccidentalGlyphBox {
    pub fn width_milli_sp(&self) -> i32 {
        self.right_milli_sp - self.left_milli_sp
    }

    pub fn height_milli_sp(&self) -> i32 {
        self.top_milli_sp - self.bottom_milli_sp
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        let horiz =
            self.left_milli_sp < other.right_milli_sp && other.left_milli_sp < self.right_milli_sp;
        let vert =
            self.bottom_milli_sp < other.top_milli_sp && other.bottom_milli_sp < self.top_milli_sp;
        horiz && vert
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedAccidental {
    pub note_id: u64,
    pub measure_index: u32,
    pub tick_in_measure: u32,
    pub staff_index: u8,
    pub voice_index: u8,
    pub diatonic_step: i16,
    pub alter: i8,
    pub kind: AccidentalKind,
    pub visibility: AccidentalVisibility,
    pub reason: AccidentalReason,
    pub column_index: Option<u16>,
    pub glyph_box: Option<AccidentalGlyphBox>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordColumnPlan {
    pub measure_index: u32,
    pub tick_in_measure: u32,
    pub staff_index: u8,
    pub column_count: u16,
    pub total_left_clearance_milli_sp: i32,
    pub voice_count: usize,
    pub has_second_interval_cluster: bool,
    pub boxes: Vec<AccidentalGlyphBox>,
    pub overlap_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccidentalLayoutPlan {
    pub spelling_mode: SpellingMode,
    pub resolved_notes: BTreeMap<u64, ResolvedAccidental>,
    pub chord_plans: Vec<ChordColumnPlan>,
    pub standard_count: usize,
    pub cautionary_count: usize,
    pub hidden_count: usize,
    pub max_column_depth: u16,
    pub total_overlap_count: usize,
}

pub fn key_signature_alter(fifths: i8, diatonic_step: i16) -> i8 {
    let letter = diatonic_step.rem_euclid(7) as u8;
    let sharp_order: [u8; 7] = [3, 0, 4, 1, 5, 2, 6];
    let flat_order: [u8; 7] = [6, 2, 5, 1, 4, 0, 3];
    if fifths > 0 {
        let count = (fifths as usize).min(7);
        for item in sharp_order.iter().take(count) {
            if *item == letter {
                return 1;
            }
        }
    } else if fifths < 0 {
        let count = ((-fifths) as usize).min(7);
        for item in flat_order.iter().take(count) {
            if *item == letter {
                return -1;
            }
        }
    }
    0
}

pub fn validate_config(config: &AccidentalLayoutConfig) -> Result<(), AccidentalColumnError> {
    if config.cautionary_window_bars == 0 {
        return Err(AccidentalColumnError::InvalidCrossMeasureWindow {
            cautionary_window_bars: config.cautionary_window_bars,
        });
    }
    if config.column_step_milli_sp <= 0 {
        return Err(AccidentalColumnError::InvalidColumnStep {
            column_step_milli_sp: config.column_step_milli_sp,
        });
    }
    if config.vertical_gap_milli_sp < 0 {
        return Err(AccidentalColumnError::InvalidVerticalGap {
            vertical_gap_milli_sp: config.vertical_gap_milli_sp,
        });
    }
    if config.max_columns_per_chord == 0 {
        return Err(AccidentalColumnError::InvalidMaxColumns {
            max_columns_per_chord: config.max_columns_per_chord,
        });
    }
    Ok(())
}

pub fn validate_measures(measures: &[MeasureAccidentalInput]) -> Result<(), AccidentalColumnError> {
    if measures.is_empty() {
        return Err(AccidentalColumnError::EmptyMeasures);
    }
    let mut seen_measures = BTreeSet::new();
    let mut seen_notes: BTreeMap<u64, ScoreNoteInput> = BTreeMap::new();
    for measure in measures {
        if measure.measure_index == 0 {
            return Err(AccidentalColumnError::InvalidMeasureIndex {
                measure_index: measure.measure_index,
            });
        }
        if !seen_measures.insert(measure.measure_index) {
            return Err(AccidentalColumnError::DuplicateMeasureIndex {
                measure_index: measure.measure_index,
            });
        }
        if measure.key_fifths < MIN_FIFTHS || measure.key_fifths > MAX_FIFTHS {
            return Err(AccidentalColumnError::InvalidFifths {
                fifths: measure.key_fifths,
            });
        }
        for note in &measure.notes {
            if note.duration_ticks == 0 {
                return Err(AccidentalColumnError::InvalidTickRange {
                    note_id: note.note_id,
                    tick_in_measure: note.tick_in_measure,
                    duration_ticks: note.duration_ticks,
                });
            }
            if note.voice_index < MIN_VOICE_INDEX || note.voice_index > MAX_VOICE_INDEX {
                return Err(AccidentalColumnError::InvalidVoiceIndex {
                    note_id: note.note_id,
                    voice_index: note.voice_index,
                });
            }
            if note.staff_index > MAX_STAFF_INDEX {
                return Err(AccidentalColumnError::InvalidStaffIndex {
                    note_id: note.note_id,
                    staff_index: note.staff_index,
                });
            }
            if note.diatonic_step < MIN_DIATONIC_STEP || note.diatonic_step > MAX_DIATONIC_STEP {
                return Err(AccidentalColumnError::InvalidStepRange {
                    note_id: note.note_id,
                    diatonic_step: note.diatonic_step,
                });
            }
            if note.alter < MIN_ALTER || note.alter > MAX_ALTER {
                return Err(AccidentalColumnError::InvalidAlter {
                    note_id: note.note_id,
                    alter: note.alter,
                });
            }
            if seen_notes.insert(note.note_id, *note).is_some() {
                return Err(AccidentalColumnError::DuplicateNoteId {
                    note_id: note.note_id,
                });
            }
        }
    }
    for note in seen_notes.values() {
        if let Some(prev_id) = note.tied_from_note_id {
            match seen_notes.get(&prev_id) {
                Some(prev)
                    if prev.staff_index == note.staff_index
                        && prev.diatonic_step == note.diatonic_step
                        && prev.alter == note.alter => {}
                _ => {
                    return Err(AccidentalColumnError::InvalidTieReference {
                        note_id: note.note_id,
                        tied_from_note_id: prev_id,
                    });
                }
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Default)]
struct StaffHistory {
    last_measure_index: u32,
    recent_alterations: BTreeMap<i16, (u32, i8)>,
    pending_post_tie_courtesy: BTreeMap<i16, u32>,
    prev_key_fifths: Option<i8>,
}

#[derive(Debug, Clone, Default)]
struct MeasureStaffState {
    step_alters: BTreeMap<i16, i8>,
    letter_octaves: BTreeMap<u8, BTreeMap<i16, i8>>,
    letter_voices: BTreeMap<u8, BTreeMap<u8, i8>>,
}

struct PackingCandidate {
    note_id: u64,
    staff_index: u8,
    voice_index: u8,
    diatonic_step: i16,
    kind: AccidentalKind,
    visibility: AccidentalVisibility,
    reason: AccidentalReason,
    width_milli_sp: i32,
    top_milli_sp: i32,
    bottom_milli_sp: i32,
}

fn has_second_interval(steps: &[i16]) -> bool {
    let mut unique: Vec<i16> = steps.to_vec();
    unique.sort_unstable();
    unique.dedup();
    for pair in unique.windows(2) {
        if pair[1] - pair[0] == 1 {
            return true;
        }
    }
    false
}

fn intervals_overlap(a_bottom: i32, a_top: i32, b_bottom: i32, b_top: i32) -> bool {
    a_bottom < b_top && b_bottom < a_top
}

pub fn build_accidental_layout(
    measures: &[MeasureAccidentalInput],
    config: &AccidentalLayoutConfig,
) -> Result<AccidentalLayoutPlan, AccidentalColumnError> {
    validate_config(config)?;
    validate_measures(measures)?;

    let mut ordered_measures: Vec<&MeasureAccidentalInput> = measures.iter().collect();
    ordered_measures.sort_by_key(|m| m.measure_index);

    let mut staff_histories: BTreeMap<u8, StaffHistory> = BTreeMap::new();
    let mut resolved_notes: BTreeMap<u64, ResolvedAccidental> = BTreeMap::new();
    let mut chord_groups: BTreeMap<(u32, u32, u8), Vec<ScoreNoteInput>> = BTreeMap::new();

    let mut standard_count = 0usize;
    let mut cautionary_count = 0usize;
    let mut hidden_count = 0usize;

    for measure in ordered_measures {
        let mut measure_notes = measure.notes.clone();
        measure_notes.sort_by_key(|n| (n.staff_index, n.tick_in_measure, n.voice_index, n.note_id));

        let mut measure_states: BTreeMap<u8, MeasureStaffState> = BTreeMap::new();

        for note in measure_notes {
            chord_groups
                .entry((
                    measure.measure_index,
                    note.tick_in_measure,
                    note.staff_index,
                ))
                .or_default()
                .push(note);

            let history = staff_histories.entry(note.staff_index).or_default();
            if history.last_measure_index != measure.measure_index {
                history.last_measure_index = measure.measure_index;
            }
            let state = measure_states.entry(note.staff_index).or_default();
            let key_alter = key_signature_alter(measure.key_fifths, note.diatonic_step);
            let letter = note.diatonic_step.rem_euclid(7) as u8;
            let kind = AccidentalKind::from_alter(note.alter).unwrap_or(AccidentalKind::Natural);

            let (visibility, reason) = if note.is_tied_from_prev {
                history
                    .pending_post_tie_courtesy
                    .insert(note.diatonic_step, measure.measure_index);
                if note.force_cautionary {
                    (
                        AccidentalVisibility::CautionaryParenthesized,
                        AccidentalReason::ForcedCautionary,
                    )
                } else {
                    (AccidentalVisibility::Hidden, AccidentalReason::None)
                }
            } else {
                let current_step_alter = state.step_alters.get(&note.diatonic_step).copied();
                let is_octave_courtesy_enabled = config.spelling_mode == SpellingMode::Classical
                    || config.enable_modern_octave_courtesy;

                if let Some(active) = current_step_alter {
                    if active != note.alter {
                        (
                            AccidentalVisibility::Standard,
                            AccidentalReason::InMeasureAlteration,
                        )
                    } else if config.enable_multi_voice_reminder
                        && state.letter_voices.get(&letter).is_some_and(|voices| {
                            voices
                                .iter()
                                .any(|(v, a)| *v != note.voice_index && *a != note.alter)
                        })
                    {
                        (
                            AccidentalVisibility::CautionaryParenthesized,
                            AccidentalReason::MultiVoiceConflictReminder,
                        )
                    } else if note.force_cautionary {
                        (
                            AccidentalVisibility::CautionaryParenthesized,
                            AccidentalReason::ForcedCautionary,
                        )
                    } else {
                        (AccidentalVisibility::Hidden, AccidentalReason::None)
                    }
                } else if note.alter != key_alter {
                    (
                        AccidentalVisibility::Standard,
                        AccidentalReason::InMeasureAlteration,
                    )
                } else if let Some(prev_tie_bar) = history
                    .pending_post_tie_courtesy
                    .get(&note.diatonic_step)
                    .copied()
                    && (config.enable_post_tie_rearticulation_courtesy
                        || config.spelling_mode == SpellingMode::Classical)
                    && prev_tie_bar <= measure.measure_index
                    && measure.measure_index.saturating_sub(prev_tie_bar)
                        <= config.cautionary_window_bars
                {
                    (
                        AccidentalVisibility::CautionaryParenthesized,
                        AccidentalReason::PostTieRearticulation,
                    )
                } else if is_octave_courtesy_enabled
                    && state.letter_octaves.get(&letter).is_some_and(|octs| {
                        octs.iter()
                            .any(|(s, a)| *s != note.diatonic_step && *a != note.alter)
                    })
                {
                    (
                        AccidentalVisibility::CautionaryParenthesized,
                        AccidentalReason::InMeasureOctaveReminder,
                    )
                } else if config.enable_multi_voice_reminder
                    && state.letter_voices.get(&letter).is_some_and(|voices| {
                        voices
                            .iter()
                            .any(|(v, a)| *v != note.voice_index && *a != note.alter)
                    })
                {
                    (
                        AccidentalVisibility::CautionaryParenthesized,
                        AccidentalReason::MultiVoiceConflictReminder,
                    )
                } else if let Some((prev_bar, prev_alter)) =
                    history.recent_alterations.get(&note.diatonic_step).copied()
                    && prev_bar < measure.measure_index
                    && measure.measure_index.saturating_sub(prev_bar)
                        <= config.cautionary_window_bars
                    && prev_alter != note.alter
                {
                    (
                        AccidentalVisibility::CautionaryParenthesized,
                        AccidentalReason::CrossMeasureCautionary,
                    )
                } else if note.force_cautionary {
                    (
                        AccidentalVisibility::CautionaryParenthesized,
                        AccidentalReason::ForcedCautionary,
                    )
                } else {
                    (AccidentalVisibility::Hidden, AccidentalReason::None)
                }
            };

            if !note.is_tied_from_prev {
                history
                    .pending_post_tie_courtesy
                    .remove(&note.diatonic_step);
                state.step_alters.insert(note.diatonic_step, note.alter);
                state
                    .letter_octaves
                    .entry(letter)
                    .or_default()
                    .insert(note.diatonic_step, note.alter);
                state
                    .letter_voices
                    .entry(letter)
                    .or_default()
                    .insert(note.voice_index, note.alter);

                if note.alter != key_alter {
                    history
                        .recent_alterations
                        .insert(note.diatonic_step, (measure.measure_index, note.alter));
                } else if history
                    .recent_alterations
                    .get(&note.diatonic_step)
                    .is_some_and(|(bar, _)| *bar < measure.measure_index)
                {
                    history.recent_alterations.remove(&note.diatonic_step);
                }
            }

            match visibility {
                AccidentalVisibility::Hidden => hidden_count += 1,
                AccidentalVisibility::Standard => standard_count += 1,
                AccidentalVisibility::CautionaryParenthesized => cautionary_count += 1,
            }

            resolved_notes.insert(
                note.note_id,
                ResolvedAccidental {
                    note_id: note.note_id,
                    measure_index: measure.measure_index,
                    tick_in_measure: note.tick_in_measure,
                    staff_index: note.staff_index,
                    voice_index: note.voice_index,
                    diatonic_step: note.diatonic_step,
                    alter: note.alter,
                    kind,
                    visibility,
                    reason,
                    column_index: None,
                    glyph_box: None,
                },
            );
        }

        for history in staff_histories.values_mut() {
            history.prev_key_fifths = Some(measure.key_fifths);
        }
    }

    let mut chord_plans: Vec<ChordColumnPlan> = Vec::new();
    let mut max_column_depth: u16 = 0;
    let mut total_overlap_count = 0usize;

    for ((measure_index, tick_in_measure, staff_index), notes) in chord_groups {
        let mut voices = BTreeSet::new();
        let mut all_steps: Vec<i16> = Vec::new();
        let mut candidates: Vec<PackingCandidate> = Vec::new();

        for note in &notes {
            voices.insert(note.voice_index);
            all_steps.push(note.diatonic_step);
            if let Some(resolved) = resolved_notes.get(&note.note_id)
                && resolved.visibility != AccidentalVisibility::Hidden
            {
                let y_center = i32::from(note.diatonic_step) * HALF_STAFF_SPACE_MILLI_SP;
                let extra_w =
                    if resolved.visibility == AccidentalVisibility::CautionaryParenthesized {
                        config.parentheses_extra_width_milli_sp
                    } else {
                        0
                    };
                candidates.push(PackingCandidate {
                    note_id: note.note_id,
                    staff_index: note.staff_index,
                    voice_index: note.voice_index,
                    diatonic_step: note.diatonic_step,
                    kind: resolved.kind,
                    visibility: resolved.visibility,
                    reason: resolved.reason,
                    width_milli_sp: resolved.kind.glyph_width_milli_sp() + extra_w,
                    top_milli_sp: y_center + resolved.kind.glyph_top_milli_sp(),
                    bottom_milli_sp: y_center + resolved.kind.glyph_bottom_milli_sp(),
                });
            }
        }

        if candidates.is_empty() {
            continue;
        }

        let second_cluster = has_second_interval(&all_steps);
        candidates.sort_by_key(|c| (Reverse(c.diatonic_step), c.voice_index, c.note_id));

        let mut column_intervals: Vec<Vec<(i32, i32)>> = Vec::new();
        let mut column_max_widths: Vec<i32> = Vec::new();
        let mut assigned: Vec<(u16, PackingCandidate)> = Vec::new();

        for cand in candidates {
            let pad_bottom = cand.bottom_milli_sp - config.vertical_gap_milli_sp;
            let pad_top = cand.top_milli_sp + config.vertical_gap_milli_sp;

            let mut chosen_col: Option<usize> = None;
            for (idx, intervals) in column_intervals.iter().enumerate() {
                if !intervals
                    .iter()
                    .any(|(b, t)| intervals_overlap(pad_bottom, pad_top, *b, *t))
                {
                    chosen_col = Some(idx);
                    break;
                }
            }

            let col_idx = match chosen_col {
                Some(idx) => idx,
                None => {
                    if column_intervals.len() >= usize::from(config.max_columns_per_chord) {
                        return Err(AccidentalColumnError::ColumnPackingOverflow {
                            measure_index,
                            tick_in_measure,
                            staff_index,
                        });
                    }
                    column_intervals.push(Vec::new());
                    column_max_widths.push(0);
                    column_intervals.len() - 1
                }
            };

            column_intervals[col_idx].push((cand.bottom_milli_sp, cand.top_milli_sp));
            if cand.width_milli_sp > column_max_widths[col_idx] {
                column_max_widths[col_idx] = cand.width_milli_sp;
            }
            assigned.push((col_idx as u16, cand));
        }

        let col_count = column_intervals.len() as u16;
        if col_count > max_column_depth {
            max_column_depth = col_count;
        }

        let base_right = -(config.head_clearance_milli_sp
            + if second_cluster {
                config.second_interval_offset_milli_sp
            } else {
                0
            });

        let mut column_rights: Vec<i32> = Vec::with_capacity(column_max_widths.len());
        let mut cursor_right = base_right;
        for width in &column_max_widths {
            column_rights.push(cursor_right);
            let step = config
                .column_step_milli_sp
                .max(*width + config.column_gap_milli_sp);
            cursor_right -= step;
        }

        let mut boxes: Vec<AccidentalGlyphBox> = Vec::with_capacity(assigned.len());
        let mut min_left = base_right;

        for (col_idx, cand) in assigned {
            let right_edge = column_rights[usize::from(col_idx)];
            let left_edge = right_edge - cand.width_milli_sp;
            if left_edge < min_left {
                min_left = left_edge;
            }
            let glyph_box = AccidentalGlyphBox {
                note_id: cand.note_id,
                staff_index: cand.staff_index,
                voice_index: cand.voice_index,
                diatonic_step: cand.diatonic_step,
                column_index: col_idx,
                left_milli_sp: left_edge,
                right_milli_sp: right_edge,
                top_milli_sp: cand.top_milli_sp,
                bottom_milli_sp: cand.bottom_milli_sp,
                kind: cand.kind,
                visibility: cand.visibility,
                reason: cand.reason,
            };
            if let Some(entry) = resolved_notes.get_mut(&cand.note_id) {
                entry.column_index = Some(col_idx);
                entry.glyph_box = Some(glyph_box);
            }
            boxes.push(glyph_box);
        }

        let mut overlap_count = 0usize;
        for i in 0..boxes.len() {
            for j in (i + 1)..boxes.len() {
                if boxes[i].overlaps(&boxes[j]) {
                    overlap_count += 1;
                }
            }
        }
        total_overlap_count += overlap_count;

        chord_plans.push(ChordColumnPlan {
            measure_index,
            tick_in_measure,
            staff_index,
            column_count: col_count,
            total_left_clearance_milli_sp: -min_left,
            voice_count: voices.len(),
            has_second_interval_cluster: second_cluster,
            boxes,
            overlap_count,
        });
    }

    Ok(AccidentalLayoutPlan {
        spelling_mode: config.spelling_mode,
        resolved_notes,
        chord_plans,
        standard_count,
        cautionary_count,
        hidden_count,
        max_column_depth,
        total_overlap_count,
    })
}

#[cfg(test)]
mod tests;
