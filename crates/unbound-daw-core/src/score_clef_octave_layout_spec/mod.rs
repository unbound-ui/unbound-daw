use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIN_MIDI_NOTE: u8 = 0;
const MAX_MIDI_NOTE: u8 = 127;
const TOP_STAFF_POS: i32 = 4;
const BOTTOM_STAFF_POS: i32 = -4;
const HALF_SPACE_TO_SP: f64 = 0.5;
const MID_MEASURE_CLEF_SCALE: f64 = 0.66;
const COURTESY_CLEF_SCALE: f64 = 0.66;
const OTTAVA_CLEARANCE_SP: f64 = 1.25;
const OTTAVA_HOOK_HEIGHT_SP: f64 = 0.8;
const OTTAVA_DASH_LENGTH_SP: f64 = 0.9;
const OTTAVA_DASH_GAP_SP: f64 = 0.6;
const DEFAULT_SWITCH_PENALTY: f64 = 2.5;
const DEFAULT_OTTAVA_PENALTY: f64 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefKind {
    Treble,
    Treble8va,
    Treble8vb,
    Bass,
    Bass8va,
    Bass8vb,
    Alto,
    Tenor,
    Soprano,
    MezzoSoprano,
    BaritoneC,
    Percussion,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClefSpec {
    pub kind: ClefKind,
    pub code: &'static str,
    pub anchor_line: u8,
    pub anchor_diatonic_step: i32,
    pub middle_line_diatonic_step: i32,
    pub octave_displacement_semitones: i8,
    pub default_min_midi: u8,
    pub default_max_midi: u8,
    pub glyph_width_sp: f64,
    pub right_padding_sp: f64,
    pub display_label_zh: &'static str,
}

impl ClefKind {
    pub fn all() -> [ClefKind; 12] {
        [
            ClefKind::Treble,
            ClefKind::Treble8va,
            ClefKind::Treble8vb,
            ClefKind::Bass,
            ClefKind::Bass8va,
            ClefKind::Bass8vb,
            ClefKind::Alto,
            ClefKind::Tenor,
            ClefKind::Soprano,
            ClefKind::MezzoSoprano,
            ClefKind::BaritoneC,
            ClefKind::Percussion,
        ]
    }

    pub fn spec(self) -> ClefSpec {
        match self {
            ClefKind::Treble => ClefSpec {
                kind: self,
                code: "G2",
                anchor_line: 2,
                anchor_diatonic_step: 32,
                middle_line_diatonic_step: 34,
                octave_displacement_semitones: 0,
                default_min_midi: 60,
                default_max_midi: 84,
                glyph_width_sp: 2.8,
                right_padding_sp: 1.0,
                display_label_zh: "高音谱号",
            },
            ClefKind::Treble8va => ClefSpec {
                kind: self,
                code: "G2_8va",
                anchor_line: 2,
                anchor_diatonic_step: 39,
                middle_line_diatonic_step: 41,
                octave_displacement_semitones: 12,
                default_min_midi: 72,
                default_max_midi: 96,
                glyph_width_sp: 2.8,
                right_padding_sp: 1.05,
                display_label_zh: "高音谱号（高八度）",
            },
            ClefKind::Treble8vb => ClefSpec {
                kind: self,
                code: "G2_8vb",
                anchor_line: 2,
                anchor_diatonic_step: 25,
                middle_line_diatonic_step: 27,
                octave_displacement_semitones: -12,
                default_min_midi: 48,
                default_max_midi: 72,
                glyph_width_sp: 2.8,
                right_padding_sp: 1.05,
                display_label_zh: "高音谱号（低八度）",
            },
            ClefKind::Bass => ClefSpec {
                kind: self,
                code: "F4",
                anchor_line: 4,
                anchor_diatonic_step: 24,
                middle_line_diatonic_step: 22,
                octave_displacement_semitones: 0,
                default_min_midi: 40,
                default_max_midi: 64,
                glyph_width_sp: 2.7,
                right_padding_sp: 1.0,
                display_label_zh: "低音谱号",
            },
            ClefKind::Bass8va => ClefSpec {
                kind: self,
                code: "F4_8va",
                anchor_line: 4,
                anchor_diatonic_step: 31,
                middle_line_diatonic_step: 29,
                octave_displacement_semitones: 12,
                default_min_midi: 52,
                default_max_midi: 76,
                glyph_width_sp: 2.7,
                right_padding_sp: 1.05,
                display_label_zh: "低音谱号（高八度）",
            },
            ClefKind::Bass8vb => ClefSpec {
                kind: self,
                code: "F4_8vb",
                anchor_line: 4,
                anchor_diatonic_step: 17,
                middle_line_diatonic_step: 15,
                octave_displacement_semitones: -12,
                default_min_midi: 28,
                default_max_midi: 52,
                glyph_width_sp: 2.7,
                right_padding_sp: 1.05,
                display_label_zh: "低音谱号（低八度）",
            },
            ClefKind::Alto => ClefSpec {
                kind: self,
                code: "C3",
                anchor_line: 3,
                anchor_diatonic_step: 28,
                middle_line_diatonic_step: 28,
                octave_displacement_semitones: 0,
                default_min_midi: 48,
                default_max_midi: 72,
                glyph_width_sp: 2.9,
                right_padding_sp: 1.0,
                display_label_zh: "中音谱号",
            },
            ClefKind::Tenor => ClefSpec {
                kind: self,
                code: "C4",
                anchor_line: 4,
                anchor_diatonic_step: 28,
                middle_line_diatonic_step: 26,
                octave_displacement_semitones: 0,
                default_min_midi: 45,
                default_max_midi: 69,
                glyph_width_sp: 2.9,
                right_padding_sp: 1.0,
                display_label_zh: "次中音谱号",
            },
            ClefKind::Soprano => ClefSpec {
                kind: self,
                code: "C1",
                anchor_line: 1,
                anchor_diatonic_step: 28,
                middle_line_diatonic_step: 32,
                octave_displacement_semitones: 0,
                default_min_midi: 57,
                default_max_midi: 81,
                glyph_width_sp: 2.9,
                right_padding_sp: 1.0,
                display_label_zh: "女高音谱号",
            },
            ClefKind::MezzoSoprano => ClefSpec {
                kind: self,
                code: "C2",
                anchor_line: 2,
                anchor_diatonic_step: 28,
                middle_line_diatonic_step: 30,
                octave_displacement_semitones: 0,
                default_min_midi: 53,
                default_max_midi: 77,
                glyph_width_sp: 2.9,
                right_padding_sp: 1.0,
                display_label_zh: "女中音谱号",
            },
            ClefKind::BaritoneC => ClefSpec {
                kind: self,
                code: "C5",
                anchor_line: 5,
                anchor_diatonic_step: 28,
                middle_line_diatonic_step: 24,
                octave_displacement_semitones: 0,
                default_min_midi: 41,
                default_max_midi: 65,
                glyph_width_sp: 2.9,
                right_padding_sp: 1.0,
                display_label_zh: "男中音谱号",
            },
            ClefKind::Percussion => ClefSpec {
                kind: self,
                code: "PERC",
                anchor_line: 3,
                anchor_diatonic_step: 28,
                middle_line_diatonic_step: 28,
                octave_displacement_semitones: 0,
                default_min_midi: 35,
                default_max_midi: 81,
                glyph_width_sp: 2.2,
                right_padding_sp: 0.9,
                display_label_zh: "打击乐谱号",
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaPlacement {
    Above,
    Below,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaKind {
    Loco,
    OttavaAlta,
    OttavaBassa,
    QuindicesimaAlta,
    QuindicesimaBassa,
}

impl OttavaKind {
    pub fn all() -> [OttavaKind; 5] {
        [
            OttavaKind::Loco,
            OttavaKind::OttavaAlta,
            OttavaKind::OttavaBassa,
            OttavaKind::QuindicesimaAlta,
            OttavaKind::QuindicesimaBassa,
        ]
    }

    pub fn semitone_shift(self) -> i8 {
        match self {
            OttavaKind::Loco => 0,
            OttavaKind::OttavaAlta => 12,
            OttavaKind::OttavaBassa => -12,
            OttavaKind::QuindicesimaAlta => 24,
            OttavaKind::QuindicesimaBassa => -24,
        }
    }

    pub fn written_diatonic_shift(self) -> i32 {
        match self {
            OttavaKind::Loco => 0,
            OttavaKind::OttavaAlta => -7,
            OttavaKind::OttavaBassa => 7,
            OttavaKind::QuindicesimaAlta => -14,
            OttavaKind::QuindicesimaBassa => 14,
        }
    }

    pub fn placement(self) -> OttavaPlacement {
        match self {
            OttavaKind::Loco => OttavaPlacement::None,
            OttavaKind::OttavaAlta | OttavaKind::QuindicesimaAlta => OttavaPlacement::Above,
            OttavaKind::OttavaBassa | OttavaKind::QuindicesimaBassa => OttavaPlacement::Below,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            OttavaKind::Loco => "loco",
            OttavaKind::OttavaAlta => "8va",
            OttavaKind::OttavaBassa => "8vb",
            OttavaKind::QuindicesimaAlta => "15ma",
            OttavaKind::QuindicesimaBassa => "15mb",
        }
    }

    pub fn display_label_zh(self) -> &'static str {
        match self {
            OttavaKind::Loco => "还原八度",
            OttavaKind::OttavaAlta => "高八度记号",
            OttavaKind::OttavaBassa => "低八度记号",
            OttavaKind::QuindicesimaAlta => "高十五度记号",
            OttavaKind::QuindicesimaBassa => "低十五度记号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScorePosition {
    pub measure: u32,
    pub tick: u32,
}

impl ScorePosition {
    pub fn new(measure: u32, tick: u32) -> Self {
        Self { measure, tick }
    }

    pub fn key(self) -> (u32, u32) {
        (self.measure, self.tick)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClefChangeEvent {
    pub staff_index: u8,
    pub position: ScorePosition,
    pub clef: ClefKind,
    pub is_courtesy: bool,
    pub is_mid_measure: bool,
}

impl ClefChangeEvent {
    pub fn scale_factor(&self) -> f64 {
        if self.is_courtesy {
            COURTESY_CLEF_SCALE
        } else if self.is_mid_measure {
            MID_MEASURE_CLEF_SCALE
        } else {
            1.0
        }
    }

    pub fn layout_width_sp(&self) -> f64 {
        let spec = self.clef.spec();
        let scale = self.scale_factor();
        (spec.glyph_width_sp + spec.right_padding_sp) * scale
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OttavaSpan {
    pub staff_index: u8,
    pub start: ScorePosition,
    pub end: ScorePosition,
    pub kind: OttavaKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiatonicPitch {
    pub letter_index: u8,
    pub octave: i32,
    pub diatonic_step: i32,
    pub alter: i8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedNoteLayout {
    pub sounding_midi: u8,
    pub active_clef: ClefKind,
    pub active_ottava: OttavaKind,
    pub written_diatonic_step: i32,
    pub staff_position: i32,
    pub y_offset_sp: f64,
    pub ledger_lines_above: u8,
    pub ledger_lines_below: u8,
    pub accidental_alter: i8,
    pub recommended_stem_up: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClefRecommendationPolicy {
    pub max_ledger_lines: u8,
    pub allow_ottava: bool,
    pub switch_penalty: f64,
    pub ottava_penalty: f64,
    pub candidate_clefs: Vec<ClefKind>,
}

impl Default for ClefRecommendationPolicy {
    fn default() -> Self {
        Self {
            max_ledger_lines: 2,
            allow_ottava: true,
            switch_penalty: DEFAULT_SWITCH_PENALTY,
            ottava_penalty: DEFAULT_OTTAVA_PENALTY,
            candidate_clefs: vec![
                ClefKind::Treble,
                ClefKind::Bass,
                ClefKind::Alto,
                ClefKind::Tenor,
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClefRecommendation {
    pub clef: ClefKind,
    pub ottava: OttavaKind,
    pub score: f64,
    pub total_ledger_lines: u32,
    pub out_of_range_ratio: f64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OttavaBracketGeometry {
    pub staff_index: u8,
    pub kind: OttavaKind,
    pub placement: OttavaPlacement,
    pub label: &'static str,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub y_offset_sp: f64,
    pub hook_direction_down: bool,
    pub hook_height_sp: f64,
    pub dash_length_sp: f64,
    pub dash_gap_sp: f64,
    pub has_leading_label: bool,
    pub has_trailing_hook: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClefOctaveLayoutError {
    InvalidMidiPitch(u8),
    InvalidOttavaSpan {
        staff_index: u8,
        start_measure: u32,
        start_tick: u32,
        end_measure: u32,
        end_tick: u32,
    },
    OverlappingOttavaSpan {
        staff_index: u8,
        measure: u32,
        tick: u32,
    },
    DuplicateClefChange {
        staff_index: u8,
        measure: u32,
        tick: u32,
    },
    UnsortedClefChanges {
        staff_index: u8,
    },
    EmptyMidiNotes,
    EmptyCandidateClefs,
    InvalidLayoutCoordinate(&'static str),
    InvalidSystemBreakRange,
}

impl fmt::Display for ClefOctaveLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClefOctaveLayoutError::InvalidMidiPitch(midi) => {
                write!(f, "音高编号超出有效范围（0 至 127）：{midi}")
            }
            ClefOctaveLayoutError::InvalidOttavaSpan {
                staff_index,
                start_measure,
                start_tick,
                end_measure,
                end_tick,
            } => {
                write!(
                    f,
                    "第 {staff_index} 谱表八度记号区间无效：起点（第 {start_measure} 小节 {start_tick} 拍点）必须早于终点（第 {end_measure} 小节 {end_tick} 拍点）"
                )
            }
            ClefOctaveLayoutError::OverlappingOttavaSpan {
                staff_index,
                measure,
                tick,
            } => {
                write!(
                    f,
                    "第 {staff_index} 谱表在第 {measure} 小节 {tick} 拍点存在重叠的八度记号"
                )
            }
            ClefOctaveLayoutError::DuplicateClefChange {
                staff_index,
                measure,
                tick,
            } => {
                write!(
                    f,
                    "第 {staff_index} 谱表在第 {measure} 小节 {tick} 拍点存在重复的谱号切换"
                )
            }
            ClefOctaveLayoutError::UnsortedClefChanges { staff_index } => {
                write!(f, "第 {staff_index} 谱表的谱号切换事件未按时间顺序排列")
            }
            ClefOctaveLayoutError::EmptyMidiNotes => {
                write!(f, "音符列表为空，无法执行谱号与八度记号推荐")
            }
            ClefOctaveLayoutError::EmptyCandidateClefs => {
                write!(f, "候选谱号列表为空，无法执行推荐计算")
            }
            ClefOctaveLayoutError::InvalidLayoutCoordinate(field) => {
                write!(f, "排版几何参数无效（必须为有限数值）：{field}")
            }
            ClefOctaveLayoutError::InvalidSystemBreakRange => {
                write!(f, "跨行拆分的系统边界无效，终点坐标必须大于起点坐标")
            }
        }
    }
}

impl Error for ClefOctaveLayoutError {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClefOctaveTimeline {
    default_clefs: BTreeMap<u8, ClefKind>,
    clef_changes: BTreeMap<u8, Vec<ClefChangeEvent>>,
    ottava_spans: BTreeMap<u8, Vec<OttavaSpan>>,
}

impl ClefOctaveTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_default_clef(&mut self, staff_index: u8, clef: ClefKind) {
        self.default_clefs.insert(staff_index, clef);
    }

    pub fn add_clef_change(&mut self, event: ClefChangeEvent) -> Result<(), ClefOctaveLayoutError> {
        let list = self.clef_changes.entry(event.staff_index).or_default();
        let event_key = event.position.key();
        if let Some(last) = list.last() {
            let last_key = last.position.key();
            if event_key == last_key {
                return Err(ClefOctaveLayoutError::DuplicateClefChange {
                    staff_index: event.staff_index,
                    measure: event.position.measure,
                    tick: event.position.tick,
                });
            }
            if event_key < last_key {
                return Err(ClefOctaveLayoutError::UnsortedClefChanges {
                    staff_index: event.staff_index,
                });
            }
        }
        list.push(event);
        Ok(())
    }

    pub fn add_ottava_span(&mut self, span: OttavaSpan) -> Result<(), ClefOctaveLayoutError> {
        if span.end.key() <= span.start.key() {
            return Err(ClefOctaveLayoutError::InvalidOttavaSpan {
                staff_index: span.staff_index,
                start_measure: span.start.measure,
                start_tick: span.start.tick,
                end_measure: span.end.measure,
                end_tick: span.end.tick,
            });
        }
        if span.kind == OttavaKind::Loco {
            return Ok(());
        }
        let list = self.ottava_spans.entry(span.staff_index).or_default();
        for existing in list.iter() {
            let overlaps =
                span.start.key() < existing.end.key() && existing.start.key() < span.end.key();
            if overlaps {
                return Err(ClefOctaveLayoutError::OverlappingOttavaSpan {
                    staff_index: span.staff_index,
                    measure: span.start.measure,
                    tick: span.start.tick,
                });
            }
        }
        list.push(span);
        list.sort_by_key(|item| item.start.key());
        Ok(())
    }

    pub fn active_clef(&self, staff_index: u8, position: ScorePosition) -> ClefKind {
        let mut current = self
            .default_clefs
            .get(&staff_index)
            .copied()
            .unwrap_or(ClefKind::Treble);
        if let Some(list) = self.clef_changes.get(&staff_index) {
            let target = position.key();
            for event in list {
                if event.position.key() <= target {
                    current = event.clef;
                } else {
                    break;
                }
            }
        }
        current
    }

    pub fn active_ottava(&self, staff_index: u8, position: ScorePosition) -> OttavaKind {
        if let Some(list) = self.ottava_spans.get(&staff_index) {
            let target = position.key();
            for span in list {
                if span.start.key() <= target && target < span.end.key() {
                    return span.kind;
                }
            }
        }
        OttavaKind::Loco
    }

    pub fn clef_changes_for_staff(&self, staff_index: u8) -> &[ClefChangeEvent] {
        self.clef_changes
            .get(&staff_index)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn ottava_spans_for_staff(&self, staff_index: u8) -> &[OttavaSpan] {
        self.ottava_spans
            .get(&staff_index)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

pub fn midi_to_diatonic_pitch(
    midi: u8,
    prefer_flat: bool,
) -> Result<DiatonicPitch, ClefOctaveLayoutError> {
    if !(MIN_MIDI_NOTE..=MAX_MIDI_NOTE).contains(&midi) {
        return Err(ClefOctaveLayoutError::InvalidMidiPitch(midi));
    }
    let octave = (midi as i32) / 12 - 1;
    let pitch_class = midi % 12;
    let (letter_index, alter) = if prefer_flat {
        match pitch_class {
            0 => (0, 0),
            1 => (1, -1),
            2 => (1, 0),
            3 => (2, -1),
            4 => (2, 0),
            5 => (3, 0),
            6 => (4, -1),
            7 => (4, 0),
            8 => (5, -1),
            9 => (5, 0),
            10 => (6, -1),
            _ => (6, 0),
        }
    } else {
        match pitch_class {
            0 => (0, 0),
            1 => (0, 1),
            2 => (1, 0),
            3 => (1, 1),
            4 => (2, 0),
            5 => (3, 0),
            6 => (3, 1),
            7 => (4, 0),
            8 => (4, 1),
            9 => (5, 0),
            10 => (5, 1),
            _ => (6, 0),
        }
    };
    let diatonic_step = octave * 7 + (letter_index as i32);
    Ok(DiatonicPitch {
        letter_index,
        octave,
        diatonic_step,
        alter,
    })
}

pub fn ledger_lines_for_position(staff_position: i32) -> (u8, u8) {
    let above = if staff_position > TOP_STAFF_POS + 1 {
        ((staff_position - TOP_STAFF_POS) / 2) as u8
    } else {
        0
    };
    let below = if staff_position < BOTTOM_STAFF_POS - 1 {
        ((BOTTOM_STAFF_POS - staff_position) / 2) as u8
    } else {
        0
    };
    (above, below)
}

pub fn resolve_note_layout(
    sounding_midi: u8,
    clef: ClefKind,
    ottava: OttavaKind,
    prefer_flat: bool,
) -> Result<ResolvedNoteLayout, ClefOctaveLayoutError> {
    let pitch = midi_to_diatonic_pitch(sounding_midi, prefer_flat)?;
    let spec = clef.spec();
    let written_diatonic_step = if clef == ClefKind::Percussion {
        spec.middle_line_diatonic_step
    } else {
        pitch.diatonic_step + ottava.written_diatonic_shift()
    };
    let staff_position = written_diatonic_step - spec.middle_line_diatonic_step;
    let y_offset_sp = -(staff_position as f64) * HALF_SPACE_TO_SP;
    let (ledger_lines_above, ledger_lines_below) = ledger_lines_for_position(staff_position);
    let recommended_stem_up = staff_position < 0;
    Ok(ResolvedNoteLayout {
        sounding_midi,
        active_clef: clef,
        active_ottava: ottava,
        written_diatonic_step,
        staff_position,
        y_offset_sp,
        ledger_lines_above,
        ledger_lines_below,
        accidental_alter: if clef == ClefKind::Percussion {
            0
        } else {
            pitch.alter
        },
        recommended_stem_up,
    })
}

pub fn resolve_note_in_timeline(
    timeline: &ClefOctaveTimeline,
    staff_index: u8,
    position: ScorePosition,
    sounding_midi: u8,
    prefer_flat: bool,
) -> Result<ResolvedNoteLayout, ClefOctaveLayoutError> {
    let clef = timeline.active_clef(staff_index, position);
    let ottava = timeline.active_ottava(staff_index, position);
    resolve_note_layout(sounding_midi, clef, ottava, prefer_flat)
}

pub fn recommend_clef_or_ottava(
    sounding_midis: &[u8],
    current_clef: ClefKind,
    policy: &ClefRecommendationPolicy,
) -> Result<ClefRecommendation, ClefOctaveLayoutError> {
    if sounding_midis.is_empty() {
        return Err(ClefOctaveLayoutError::EmptyMidiNotes);
    }
    if policy.candidate_clefs.is_empty() {
        return Err(ClefOctaveLayoutError::EmptyCandidateClefs);
    }
    let ottava_candidates: &[OttavaKind] = if policy.allow_ottava {
        &[
            OttavaKind::Loco,
            OttavaKind::OttavaAlta,
            OttavaKind::OttavaBassa,
            OttavaKind::QuindicesimaAlta,
            OttavaKind::QuindicesimaBassa,
        ]
    } else {
        &[OttavaKind::Loco]
    };

    let mut best: Option<ClefRecommendation> = None;
    let total_notes = sounding_midis.len() as f64;

    for &clef in &policy.candidate_clefs {
        for &ottava in ottava_candidates {
            if clef == ClefKind::Percussion && ottava != OttavaKind::Loco {
                continue;
            }
            let mut total_ledgers: u32 = 0;
            let mut out_of_range: u32 = 0;
            let mut excess_penalty = 0.0_f64;

            for &midi in sounding_midis {
                let resolved = resolve_note_layout(midi, clef, ottava, false)?;
                let ledgers =
                    (resolved.ledger_lines_above as u32) + (resolved.ledger_lines_below as u32);
                total_ledgers += ledgers;
                if ledgers > policy.max_ledger_lines as u32 {
                    out_of_range += 1;
                    excess_penalty += (ledgers - policy.max_ledger_lines as u32) as f64 * 2.0;
                }
            }

            let switch_cost = if clef == current_clef {
                0.0
            } else {
                policy.switch_penalty
            };
            let ottava_cost = match ottava {
                OttavaKind::Loco => 0.0,
                OttavaKind::OttavaAlta | OttavaKind::OttavaBassa => policy.ottava_penalty,
                OttavaKind::QuindicesimaAlta | OttavaKind::QuindicesimaBassa => {
                    policy.ottava_penalty * 1.8
                }
            };
            let score = total_ledgers as f64 + excess_penalty + switch_cost + ottava_cost;
            let out_of_range_ratio = out_of_range as f64 / total_notes;

            let summary_zh = if ottava == OttavaKind::Loco {
                format!(
                    "建议使用{}，累计加线 {} 条",
                    clef.spec().display_label_zh,
                    total_ledgers
                )
            } else {
                format!(
                    "建议使用{}配合{}，累计加线 {} 条",
                    clef.spec().display_label_zh,
                    ottava.display_label_zh(),
                    total_ledgers
                )
            };

            let candidate = ClefRecommendation {
                clef,
                ottava,
                score,
                total_ledger_lines: total_ledgers,
                out_of_range_ratio,
                summary_zh,
            };

            let replace = match &best {
                None => true,
                Some(current_best) => candidate.score < current_best.score,
            };
            if replace {
                best = Some(candidate);
            }
        }
    }

    best.ok_or(ClefOctaveLayoutError::EmptyCandidateClefs)
}

pub fn layout_ottava_bracket(
    staff_index: u8,
    kind: OttavaKind,
    start_x_sp: f64,
    end_x_sp: f64,
    extreme_note_y_sp: f64,
) -> Result<Option<OttavaBracketGeometry>, ClefOctaveLayoutError> {
    if !start_x_sp.is_finite() || !end_x_sp.is_finite() {
        return Err(ClefOctaveLayoutError::InvalidLayoutCoordinate("x_sp"));
    }
    if !extreme_note_y_sp.is_finite() {
        return Err(ClefOctaveLayoutError::InvalidLayoutCoordinate(
            "extreme_note_y_sp",
        ));
    }
    if end_x_sp <= start_x_sp {
        return Err(ClefOctaveLayoutError::InvalidSystemBreakRange);
    }
    if kind == OttavaKind::Loco {
        return Ok(None);
    }

    let placement = kind.placement();
    let (y_offset_sp, hook_direction_down) = match placement {
        OttavaPlacement::Above => {
            let staff_top_y = -2.0_f64;
            let anchor = staff_top_y.min(extreme_note_y_sp);
            (anchor - OTTAVA_CLEARANCE_SP, true)
        }
        OttavaPlacement::Below => {
            let staff_bottom_y = 2.0_f64;
            let anchor = staff_bottom_y.max(extreme_note_y_sp);
            (anchor + OTTAVA_CLEARANCE_SP, false)
        }
        OttavaPlacement::None => return Ok(None),
    };

    Ok(Some(OttavaBracketGeometry {
        staff_index,
        kind,
        placement,
        label: kind.label(),
        start_x_sp,
        end_x_sp,
        y_offset_sp,
        hook_direction_down,
        hook_height_sp: OTTAVA_HOOK_HEIGHT_SP,
        dash_length_sp: OTTAVA_DASH_LENGTH_SP,
        dash_gap_sp: OTTAVA_DASH_GAP_SP,
        has_leading_label: true,
        has_trailing_hook: true,
    }))
}

pub fn split_ottava_for_system_break(
    bracket: OttavaBracketGeometry,
    first_system_end_x_sp: f64,
    second_system_start_x_sp: f64,
) -> Result<(OttavaBracketGeometry, OttavaBracketGeometry), ClefOctaveLayoutError> {
    if !first_system_end_x_sp.is_finite() || !second_system_start_x_sp.is_finite() {
        return Err(ClefOctaveLayoutError::InvalidLayoutCoordinate(
            "system_break_x_sp",
        ));
    }
    if first_system_end_x_sp <= bracket.start_x_sp || bracket.end_x_sp <= second_system_start_x_sp {
        return Err(ClefOctaveLayoutError::InvalidSystemBreakRange);
    }

    let first = OttavaBracketGeometry {
        end_x_sp: first_system_end_x_sp,
        has_leading_label: bracket.has_leading_label,
        has_trailing_hook: false,
        ..bracket
    };
    let second = OttavaBracketGeometry {
        start_x_sp: second_system_start_x_sp,
        has_leading_label: true,
        has_trailing_hook: bracket.has_trailing_hook,
        ..bracket
    };
    Ok((first, second))
}

#[cfg(test)]
mod tests;
