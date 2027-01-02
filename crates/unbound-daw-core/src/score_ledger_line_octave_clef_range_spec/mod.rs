use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_MIDI_NOTE: i32 = 0;
const MAX_MIDI_NOTE: i32 = 127;
const MIN_ALTER: i8 = -2;
const MAX_ALTER: i8 = 2;
const MIN_OCTAVE: i8 = -1;
const MAX_OCTAVE: i8 = 9;
const MIN_MAX_LEDGER_LIMIT: u8 = 1;
const MAX_MAX_LEDGER_LIMIT: u8 = 10;
const DEFAULT_MAX_LEDGER_ABOVE: u8 = 4;
const DEFAULT_MAX_LEDGER_BELOW: u8 = 4;
const DEFAULT_WARNING_LEDGER: u8 = 3;
const DEFAULT_MIN_NOTES_FOR_OCTAVE_SPAN: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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
    pub fn step_index(self) -> i32 {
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

    pub fn label_en(self) -> &'static str {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DiatonicPitch {
    pub letter: DiatonicLetter,
    pub octave: i8,
    pub alter: i8,
}

impl DiatonicPitch {
    pub fn new(letter: DiatonicLetter, octave: i8, alter: i8) -> Result<Self, LedgerClefError> {
        let pitch = Self {
            letter,
            octave,
            alter,
        };
        pitch.validate()?;
        Ok(pitch)
    }

    pub fn validate(&self) -> Result<(), LedgerClefError> {
        if self.octave < MIN_OCTAVE || self.octave > MAX_OCTAVE {
            return Err(LedgerClefError::OctaveOutOfRange {
                octave: self.octave,
            });
        }
        if self.alter < MIN_ALTER || self.alter > MAX_ALTER {
            return Err(LedgerClefError::AlterOutOfRange { alter: self.alter });
        }
        let midi = self.raw_midi_value();
        if !(MIN_MIDI_NOTE..=MAX_MIDI_NOTE).contains(&midi) {
            return Err(LedgerClefError::MidiPitchOutOfRange { computed: midi });
        }
        Ok(())
    }

    fn raw_midi_value(&self) -> i32 {
        (i32::from(self.octave) + 1) * 12 + self.letter.semitone_offset() + i32::from(self.alter)
    }

    pub fn diatonic_step(&self) -> i32 {
        i32::from(self.octave) * 7 + self.letter.step_index()
    }

    pub fn midi_note(&self) -> Result<u8, LedgerClefError> {
        self.validate()?;
        u8::try_from(self.raw_midi_value()).map_err(|_| LedgerClefError::MidiPitchOutOfRange {
            computed: self.raw_midi_value(),
        })
    }

    pub fn from_midi_note(midi: u8, prefer_flats: bool) -> Result<Self, LedgerClefError> {
        if midi > 127 {
            return Err(LedgerClefError::MidiPitchOutOfRange {
                computed: i32::from(midi),
            });
        }
        let octave = (i32::from(midi) / 12) - 1;
        let pc = midi % 12;
        let (letter, alter) = match pc {
            0 => (DiatonicLetter::C, 0),
            1 => {
                if prefer_flats {
                    (DiatonicLetter::D, -1)
                } else {
                    (DiatonicLetter::C, 1)
                }
            }
            2 => (DiatonicLetter::D, 0),
            3 => {
                if prefer_flats {
                    (DiatonicLetter::E, -1)
                } else {
                    (DiatonicLetter::D, 1)
                }
            }
            4 => (DiatonicLetter::E, 0),
            5 => (DiatonicLetter::F, 0),
            6 => {
                if prefer_flats {
                    (DiatonicLetter::G, -1)
                } else {
                    (DiatonicLetter::F, 1)
                }
            }
            7 => (DiatonicLetter::G, 0),
            8 => {
                if prefer_flats {
                    (DiatonicLetter::A, -1)
                } else {
                    (DiatonicLetter::G, 1)
                }
            }
            9 => (DiatonicLetter::A, 0),
            10 => {
                if prefer_flats {
                    (DiatonicLetter::B, -1)
                } else {
                    (DiatonicLetter::A, 1)
                }
            }
            _ => (DiatonicLetter::B, 0),
        };
        let oct_i8 = i8::try_from(octave).map_err(|_| LedgerClefError::MidiPitchOutOfRange {
            computed: i32::from(midi),
        })?;
        Self::new(letter, oct_i8, alter)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClefKind {
    Treble,
    TrebleOctaveUp,
    TrebleOctaveDown,
    Soprano,
    Alto,
    Tenor,
    Bass,
    BassOctaveUp,
    BassOctaveDown,
}

impl ClefKind {
    pub fn bottom_line_step(self) -> i32 {
        match self {
            Self::Treble | Self::TrebleOctaveUp | Self::TrebleOctaveDown => 30,
            Self::Soprano => 28,
            Self::Alto => 24,
            Self::Tenor => 22,
            Self::Bass | Self::BassOctaveUp | Self::BassOctaveDown => 18,
        }
    }

    pub fn top_line_step(self) -> i32 {
        self.bottom_line_step() + 8
    }

    pub fn middle_line_step(self) -> i32 {
        self.bottom_line_step() + 4
    }

    pub fn clef_octave_shift_steps(self) -> i32 {
        match self {
            Self::TrebleOctaveUp | Self::BassOctaveUp => -7,
            Self::TrebleOctaveDown | Self::BassOctaveDown => 7,
            Self::Treble | Self::Soprano | Self::Alto | Self::Tenor | Self::Bass => 0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::TrebleOctaveUp => "高音八度升高谱号",
            Self::TrebleOctaveDown => "高音八度降低谱号",
            Self::Soprano => "女高音谱号",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
            Self::Bass => "低音谱号",
            Self::BassOctaveUp => "低音八度升高谱号",
            Self::BassOctaveDown => "低音八度降低谱号",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OctaveSign {
    None,
    OttavaAlta,
    QuindicesimaAlta,
    OttavaBassa,
    QuindicesimaBassa,
}

impl OctaveSign {
    pub fn written_shift_steps(self) -> i32 {
        match self {
            Self::None => 0,
            Self::OttavaAlta => -7,
            Self::QuindicesimaAlta => -14,
            Self::OttavaBassa => 7,
            Self::QuindicesimaBassa => 14,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无八度记号",
            Self::OttavaAlta => "8va（高八度）",
            Self::QuindicesimaAlta => "15ma（高两个八度）",
            Self::OttavaBassa => "8vb（低八度）",
            Self::QuindicesimaBassa => "15mb（低两个八度）",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LedgerPosition {
    InsideStaff,
    AboveStaff(u8),
    BelowStaff(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LedgerSeverity {
    Normal,
    Warning,
    ExceedsLimit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LedgerPolicyConfig {
    pub max_ledger_lines_above: u8,
    pub max_ledger_lines_below: u8,
    pub warning_ledger_lines: u8,
    pub min_notes_for_octave_span: usize,
    pub allow_quindicesima: bool,
    pub allowed_clefs: BTreeSet<ClefKind>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteEventSpec {
    pub id: u64,
    pub tick: u64,
    pub pitch: DiatonicPitch,
    pub active_octave_sign: OctaveSign,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteLedgerAssessment {
    pub note_id: u64,
    pub tick: u64,
    pub written_step: i32,
    pub staff_offset: i32,
    pub position: LedgerPosition,
    pub ledger_count: u8,
    pub severity: LedgerSeverity,
    pub recommended_octave_sign: OctaveSign,
    pub reduced_ledger_count: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OctaveSpanSuggestion {
    pub clef: ClefKind,
    pub sign: OctaveSign,
    pub start_tick: u64,
    pub end_tick: u64,
    pub note_ids: Vec<u64>,
    pub max_raw_ledgers: u8,
    pub max_reduced_ledgers: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClefFitScore {
    pub clef: ClefKind,
    pub total_notes: usize,
    pub total_ledger_lines: u64,
    pub max_ledger_lines: u8,
    pub out_of_limit_count: usize,
    pub in_staff_count: usize,
    pub average_abs_staff_offset_milli: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreLedgerAuditReport {
    pub current_clef: ClefKind,
    pub assessments: Vec<NoteLedgerAssessment>,
    pub octave_suggestions: Vec<OctaveSpanSuggestion>,
    pub clef_scores: BTreeMap<ClefKind, ClefFitScore>,
    pub recommended_clef: ClefKind,
    pub warning_count: usize,
    pub violation_count: usize,
    pub max_ledger_seen: u8,
    pub ledger_histogram: BTreeMap<u8, usize>,
    pub summary_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LedgerClefError {
    OctaveOutOfRange { octave: i8 },
    AlterOutOfRange { alter: i8 },
    MidiPitchOutOfRange { computed: i32 },
    InvalidLedgerLimit { above: u8, below: u8 },
    InvalidWarningThreshold { warning: u8, min_limit: u8 },
    InvalidOctaveSpanMinNotes { count: usize },
    EmptyAllowedClefs,
    EmptyNoteSequence,
    DuplicateNoteId { id: u64 },
    ClefNotAllowed { clef: ClefKind },
}

impl LedgerClefError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::OctaveOutOfRange { octave } => {
                format!("音高八度值 {octave} 超出允许范围（{MIN_OCTAVE}..={MAX_OCTAVE}）")
            }
            Self::AlterOutOfRange { alter } => {
                format!("变音记号偏移值 {alter} 超出允许范围（{MIN_ALTER}..={MAX_ALTER}）")
            }
            Self::MidiPitchOutOfRange { computed } => {
                format!(
                    "换算后的 MIDI 音高 {computed} 超出有效范围（{MIN_MIDI_NOTE}..={MAX_MIDI_NOTE}）"
                )
            }
            Self::InvalidLedgerLimit { above, below } => {
                format!(
                    "加线数量上限非法（上方={above}，下方={below}），需位于 {MIN_MAX_LEDGER_LIMIT}..={MAX_MAX_LEDGER_LIMIT}"
                )
            }
            Self::InvalidWarningThreshold { warning, min_limit } => {
                format!("加线预警阈值 {warning} 非法，必须位于 1..={min_limit} 范围内")
            }
            Self::InvalidOctaveSpanMinNotes { count } => {
                format!("八度记号连续音符最小阈值 {count} 非法，必须大于等于 1")
            }
            Self::EmptyAllowedClefs => "允许评估的谱号集合不能为空".to_string(),
            Self::EmptyNoteSequence => "音符序列不能为空，无法执行加线与谱号适配校验".to_string(),
            Self::DuplicateNoteId { id } => format!("音符序列中存在重复音符编号：{id}"),
            Self::ClefNotAllowed { clef } => {
                format!("当前谱号“{}”不在允许评估的谱号集合中", clef.label_zh())
            }
        }
    }
}

impl fmt::Display for LedgerClefError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for LedgerClefError {}

pub fn default_policy_config() -> LedgerPolicyConfig {
    let mut allowed_clefs = BTreeSet::new();
    allowed_clefs.insert(ClefKind::Treble);
    allowed_clefs.insert(ClefKind::TrebleOctaveDown);
    allowed_clefs.insert(ClefKind::Alto);
    allowed_clefs.insert(ClefKind::Tenor);
    allowed_clefs.insert(ClefKind::Bass);
    LedgerPolicyConfig {
        max_ledger_lines_above: DEFAULT_MAX_LEDGER_ABOVE,
        max_ledger_lines_below: DEFAULT_MAX_LEDGER_BELOW,
        warning_ledger_lines: DEFAULT_WARNING_LEDGER,
        min_notes_for_octave_span: DEFAULT_MIN_NOTES_FOR_OCTAVE_SPAN,
        allow_quindicesima: true,
        allowed_clefs,
    }
}

pub fn validate_policy_config(config: &LedgerPolicyConfig) -> Result<(), LedgerClefError> {
    let above_ok =
        (MIN_MAX_LEDGER_LIMIT..=MAX_MAX_LEDGER_LIMIT).contains(&config.max_ledger_lines_above);
    let below_ok =
        (MIN_MAX_LEDGER_LIMIT..=MAX_MAX_LEDGER_LIMIT).contains(&config.max_ledger_lines_below);
    if !above_ok || !below_ok {
        return Err(LedgerClefError::InvalidLedgerLimit {
            above: config.max_ledger_lines_above,
            below: config.max_ledger_lines_below,
        });
    }
    let min_limit = config
        .max_ledger_lines_above
        .min(config.max_ledger_lines_below);
    if config.warning_ledger_lines == 0 || config.warning_ledger_lines > min_limit {
        return Err(LedgerClefError::InvalidWarningThreshold {
            warning: config.warning_ledger_lines,
            min_limit,
        });
    }
    if config.min_notes_for_octave_span == 0 {
        return Err(LedgerClefError::InvalidOctaveSpanMinNotes {
            count: config.min_notes_for_octave_span,
        });
    }
    if config.allowed_clefs.is_empty() {
        return Err(LedgerClefError::EmptyAllowedClefs);
    }
    Ok(())
}

pub fn calculate_ledger_position(
    clef: ClefKind,
    pitch: DiatonicPitch,
    sign: OctaveSign,
) -> Result<(i32, i32, LedgerPosition, u8), LedgerClefError> {
    pitch.validate()?;
    let written_step =
        pitch.diatonic_step() + clef.clef_octave_shift_steps() + sign.written_shift_steps();
    let bottom = clef.bottom_line_step();
    let top = clef.top_line_step();
    let staff_offset = written_step - clef.middle_line_step();
    if written_step > top + 1 {
        let diff = written_step - top;
        let count = match u8::try_from(diff / 2) {
            Ok(v) => v,
            Err(_) => u8::MAX,
        };
        Ok((
            written_step,
            staff_offset,
            LedgerPosition::AboveStaff(count),
            count,
        ))
    } else if written_step < bottom - 1 {
        let diff = bottom - written_step;
        let count = match u8::try_from(diff / 2) {
            Ok(v) => v,
            Err(_) => u8::MAX,
        };
        Ok((
            written_step,
            staff_offset,
            LedgerPosition::BelowStaff(count),
            count,
        ))
    } else {
        Ok((written_step, staff_offset, LedgerPosition::InsideStaff, 0))
    }
}

pub fn suggest_octave_sign(
    clef: ClefKind,
    pitch: DiatonicPitch,
    config: &LedgerPolicyConfig,
) -> Result<(OctaveSign, u8), LedgerClefError> {
    validate_policy_config(config)?;
    let (_, base_offset, base_pos, base_count) =
        calculate_ledger_position(clef, pitch, OctaveSign::None)?;
    let within_limit = match base_pos {
        LedgerPosition::InsideStaff => true,
        LedgerPosition::AboveStaff(n) => n <= config.max_ledger_lines_above,
        LedgerPosition::BelowStaff(n) => n <= config.max_ledger_lines_below,
    };
    if within_limit {
        return Ok((OctaveSign::None, base_count));
    }

    let candidates: &[OctaveSign] = match base_pos {
        LedgerPosition::AboveStaff(_) => {
            if config.allow_quindicesima {
                &[OctaveSign::OttavaAlta, OctaveSign::QuindicesimaAlta]
            } else {
                &[OctaveSign::OttavaAlta]
            }
        }
        LedgerPosition::BelowStaff(_) => {
            if config.allow_quindicesima {
                &[OctaveSign::OttavaBassa, OctaveSign::QuindicesimaBassa]
            } else {
                &[OctaveSign::OttavaBassa]
            }
        }
        LedgerPosition::InsideStaff => &[],
    };

    let mut best_sign = OctaveSign::None;
    let mut best_count = base_count;
    let mut best_abs_offset = base_offset.abs();

    for &sign in candidates {
        let (_, offset, _, count) = calculate_ledger_position(clef, pitch, sign)?;
        let abs_offset = offset.abs();
        if count < best_count || (count == best_count && abs_offset < best_abs_offset) {
            best_sign = sign;
            best_count = count;
            best_abs_offset = abs_offset;
        }
    }

    Ok((best_sign, best_count))
}

fn validate_notes(notes: &[NoteEventSpec]) -> Result<Vec<NoteEventSpec>, LedgerClefError> {
    if notes.is_empty() {
        return Err(LedgerClefError::EmptyNoteSequence);
    }
    let mut seen_ids = BTreeSet::new();
    let mut sorted = Vec::with_capacity(notes.len());
    for &note in notes {
        note.pitch.validate()?;
        if !seen_ids.insert(note.id) {
            return Err(LedgerClefError::DuplicateNoteId { id: note.id });
        }
        sorted.push(note);
    }
    sorted.sort_by_key(|note| (note.tick, note.id));
    Ok(sorted)
}

pub fn evaluate_clef_fit(
    clef: ClefKind,
    notes: &[NoteEventSpec],
    config: &LedgerPolicyConfig,
) -> Result<ClefFitScore, LedgerClefError> {
    validate_policy_config(config)?;
    let sorted = validate_notes(notes)?;
    evaluate_clef_fit_sorted(clef, &sorted, config)
}

fn evaluate_clef_fit_sorted(
    clef: ClefKind,
    sorted: &[NoteEventSpec],
    config: &LedgerPolicyConfig,
) -> Result<ClefFitScore, LedgerClefError> {
    let mut total_ledger_lines: u64 = 0;
    let mut max_ledger_lines: u8 = 0;
    let mut out_of_limit_count: usize = 0;
    let mut in_staff_count: usize = 0;
    let mut total_abs_offset: u64 = 0;

    for note in sorted {
        let (_, offset, pos, count) =
            calculate_ledger_position(clef, note.pitch, note.active_octave_sign)?;
        total_ledger_lines = total_ledger_lines.saturating_add(u64::from(count));
        if count > max_ledger_lines {
            max_ledger_lines = count;
        }
        let abs_offset = u64::from(offset.unsigned_abs());
        total_abs_offset = total_abs_offset.saturating_add(abs_offset);
        match pos {
            LedgerPosition::InsideStaff => in_staff_count += 1,
            LedgerPosition::AboveStaff(n) => {
                if n > config.max_ledger_lines_above {
                    out_of_limit_count += 1;
                }
            }
            LedgerPosition::BelowStaff(n) => {
                if n > config.max_ledger_lines_below {
                    out_of_limit_count += 1;
                }
            }
        }
    }

    let len_u64 = match u64::try_from(sorted.len()) {
        Ok(v) if v > 0 => v,
        _ => 1,
    };
    let average_abs_staff_offset_milli = total_abs_offset.saturating_mul(1000) / len_u64;

    Ok(ClefFitScore {
        clef,
        total_notes: sorted.len(),
        total_ledger_lines,
        max_ledger_lines,
        out_of_limit_count,
        in_staff_count,
        average_abs_staff_offset_milli,
    })
}

pub fn recommend_best_clef(
    notes: &[NoteEventSpec],
    config: &LedgerPolicyConfig,
) -> Result<(ClefKind, BTreeMap<ClefKind, ClefFitScore>), LedgerClefError> {
    validate_policy_config(config)?;
    let sorted = validate_notes(notes)?;
    recommend_best_clef_sorted(&sorted, config)
}

fn recommend_best_clef_sorted(
    sorted: &[NoteEventSpec],
    config: &LedgerPolicyConfig,
) -> Result<(ClefKind, BTreeMap<ClefKind, ClefFitScore>), LedgerClefError> {
    let mut scores = BTreeMap::new();
    let mut best: Option<ClefFitScore> = None;

    for &clef in &config.allowed_clefs {
        let score = evaluate_clef_fit_sorted(clef, sorted, config)?;
        let is_better = match best {
            None => true,
            Some(current) => {
                (
                    score.out_of_limit_count,
                    score.total_ledger_lines,
                    score.max_ledger_lines,
                    score.average_abs_staff_offset_milli,
                    score.clef,
                ) < (
                    current.out_of_limit_count,
                    current.total_ledger_lines,
                    current.max_ledger_lines,
                    current.average_abs_staff_offset_milli,
                    current.clef,
                )
            }
        };
        if is_better {
            best = Some(score);
        }
        scores.insert(clef, score);
    }

    let best_clef = best
        .map(|s| s.clef)
        .ok_or(LedgerClefError::EmptyAllowedClefs)?;
    Ok((best_clef, scores))
}

fn build_octave_spans(
    clef: ClefKind,
    assessments: &[NoteLedgerAssessment],
    min_notes: usize,
) -> Vec<OctaveSpanSuggestion> {
    let mut spans = Vec::new();
    let mut current_sign = OctaveSign::None;
    let mut start_tick: u64 = 0;
    let mut end_tick: u64 = 0;
    let mut note_ids: Vec<u64> = Vec::new();
    let mut max_raw: u8 = 0;
    let mut max_reduced: u8 = 0;

    let flush = |spans: &mut Vec<OctaveSpanSuggestion>,
                 sign: OctaveSign,
                 s_tick: u64,
                 e_tick: u64,
                 ids: &mut Vec<u64>,
                 m_raw: u8,
                 m_red: u8| {
        if sign != OctaveSign::None && ids.len() >= min_notes {
            spans.push(OctaveSpanSuggestion {
                clef,
                sign,
                start_tick: s_tick,
                end_tick: e_tick,
                note_ids: ids.clone(),
                max_raw_ledgers: m_raw,
                max_reduced_ledgers: m_red,
            });
        }
        ids.clear();
    };

    for item in assessments {
        if item.recommended_octave_sign == OctaveSign::None {
            flush(
                &mut spans,
                current_sign,
                start_tick,
                end_tick,
                &mut note_ids,
                max_raw,
                max_reduced,
            );
            current_sign = OctaveSign::None;
            max_raw = 0;
            max_reduced = 0;
            continue;
        }

        if current_sign == item.recommended_octave_sign {
            end_tick = item.tick;
            note_ids.push(item.note_id);
            if item.ledger_count > max_raw {
                max_raw = item.ledger_count;
            }
            if item.reduced_ledger_count > max_reduced {
                max_reduced = item.reduced_ledger_count;
            }
        } else {
            flush(
                &mut spans,
                current_sign,
                start_tick,
                end_tick,
                &mut note_ids,
                max_raw,
                max_reduced,
            );
            current_sign = item.recommended_octave_sign;
            start_tick = item.tick;
            end_tick = item.tick;
            note_ids.push(item.note_id);
            max_raw = item.ledger_count;
            max_reduced = item.reduced_ledger_count;
        }
    }

    flush(
        &mut spans,
        current_sign,
        start_tick,
        end_tick,
        &mut note_ids,
        max_raw,
        max_reduced,
    );

    spans
}

pub fn audit_score_ledger_lines(
    current_clef: ClefKind,
    notes: &[NoteEventSpec],
    config: &LedgerPolicyConfig,
) -> Result<ScoreLedgerAuditReport, LedgerClefError> {
    validate_policy_config(config)?;
    if !config.allowed_clefs.contains(&current_clef) {
        return Err(LedgerClefError::ClefNotAllowed { clef: current_clef });
    }
    let sorted = validate_notes(notes)?;

    let mut assessments = Vec::with_capacity(sorted.len());
    let mut ledger_histogram = BTreeMap::new();
    let mut warning_count: usize = 0;
    let mut violation_count: usize = 0;
    let mut max_ledger_seen: u8 = 0;

    for note in &sorted {
        let (written_step, staff_offset, position, ledger_count) =
            calculate_ledger_position(current_clef, note.pitch, note.active_octave_sign)?;
        let severity = match position {
            LedgerPosition::InsideStaff => LedgerSeverity::Normal,
            LedgerPosition::AboveStaff(n) => {
                if n > config.max_ledger_lines_above {
                    LedgerSeverity::ExceedsLimit
                } else if n >= config.warning_ledger_lines {
                    LedgerSeverity::Warning
                } else {
                    LedgerSeverity::Normal
                }
            }
            LedgerPosition::BelowStaff(n) => {
                if n > config.max_ledger_lines_below {
                    LedgerSeverity::ExceedsLimit
                } else if n >= config.warning_ledger_lines {
                    LedgerSeverity::Warning
                } else {
                    LedgerSeverity::Normal
                }
            }
        };

        match severity {
            LedgerSeverity::Normal => {}
            LedgerSeverity::Warning => warning_count += 1,
            LedgerSeverity::ExceedsLimit => violation_count += 1,
        }

        if ledger_count > max_ledger_seen {
            max_ledger_seen = ledger_count;
        }
        let bucket = ledger_histogram.entry(ledger_count).or_insert(0);
        *bucket += 1;

        let (recommended_octave_sign, reduced_ledger_count) =
            if note.active_octave_sign == OctaveSign::None {
                suggest_octave_sign(current_clef, note.pitch, config)?
            } else {
                (note.active_octave_sign, ledger_count)
            };

        assessments.push(NoteLedgerAssessment {
            note_id: note.id,
            tick: note.tick,
            written_step,
            staff_offset,
            position,
            ledger_count,
            severity,
            recommended_octave_sign,
            reduced_ledger_count,
        });
    }

    let octave_suggestions =
        build_octave_spans(current_clef, &assessments, config.min_notes_for_octave_span);
    let (recommended_clef, clef_scores) = recommend_best_clef_sorted(&sorted, config)?;

    let summary_zh = format!(
        "当前谱号：{}，共审计 {} 个音符，最大加线 {} 条，预警 {} 处，超限 {} 处，建议八度记号区间 {} 段，推荐谱号：{}",
        current_clef.label_zh(),
        assessments.len(),
        max_ledger_seen,
        warning_count,
        violation_count,
        octave_suggestions.len(),
        recommended_clef.label_zh(),
    );

    Ok(ScoreLedgerAuditReport {
        current_clef,
        assessments,
        octave_suggestions,
        clef_scores,
        recommended_clef,
        warning_count,
        violation_count,
        max_ledger_seen,
        ledger_histogram,
        summary_zh,
    })
}

#[cfg(test)]
mod tests;
