use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_STAFF_SPACE_MM: f64 = 1.75;
const DEFAULT_MID_CLEF_SCALE: f64 = 0.667;
const DEFAULT_COURTESY_CLEF_SCALE: f64 = 0.667;
const DEFAULT_FULL_CLEF_WIDTH_SP: f64 = 2.8;
const DEFAULT_PRE_CLEF_PADDING_SP: f64 = 0.6;
const DEFAULT_POST_CLEF_PADDING_SP: f64 = 0.7;
const DEFAULT_MIN_BARLINE_CLEARANCE_SP: f64 = 0.45;
const DEFAULT_MIN_NOTE_CLEARANCE_SP: f64 = 0.5;
const DEFAULT_ACCIDENTAL_WIDTH_SP: f64 = 0.95;
const DEFAULT_ACCIDENTAL_GAP_SP: f64 = 0.22;
const DEFAULT_KEY_SIG_LEFT_PAD_SP: f64 = 0.4;
const DEFAULT_KEY_SIG_RIGHT_PAD_SP: f64 = 0.6;
const DEFAULT_COURTESY_BARLINE_GAP_SP: f64 = 0.55;
const DEFAULT_MIN_SCALE_RATIO: f64 = 0.5;
const DEFAULT_MAX_SCALE_RATIO: f64 = 0.85;
const STAFF_BOTTOM_POS: i32 = 0;
const STAFF_MIDDLE_POS: i32 = 4;
const STAFF_TOP_POS: i32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefKind {
    Treble,
    Treble8va,
    Treble8vb,
    Treble15ma,
    Treble15mb,
    Soprano,
    MezzoSoprano,
    Alto,
    Tenor,
    BaritoneC,
    Bass,
    Bass8va,
    Bass8vb,
    BaritoneF,
    SubBass,
}

impl ClefKind {
    pub fn symbol_code(self) -> &'static str {
        match self {
            Self::Treble => "G2",
            Self::Treble8va => "G2+8va",
            Self::Treble8vb => "G2-8vb",
            Self::Treble15ma => "G2+15ma",
            Self::Treble15mb => "G2-15mb",
            Self::Soprano => "C1",
            Self::MezzoSoprano => "C2",
            Self::Alto => "C3",
            Self::Tenor => "C4",
            Self::BaritoneC => "C5",
            Self::Bass => "F4",
            Self::Bass8va => "F4+8va",
            Self::Bass8vb => "F4-8vb",
            Self::BaritoneF => "F3",
            Self::SubBass => "F5",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::Treble8va => "高音高八度谱号",
            Self::Treble8vb => "高音低八度谱号",
            Self::Treble15ma => "高音高十五度谱号",
            Self::Treble15mb => "高音低十五度谱号",
            Self::Soprano => "女高音谱号",
            Self::MezzoSoprano => "女中音谱号",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
            Self::BaritoneC => "男中音C谱号",
            Self::Bass => "低音谱号",
            Self::Bass8va => "低音高八度谱号",
            Self::Bass8vb => "低音低八度谱号",
            Self::BaritoneF => "男中音F谱号",
            Self::SubBass => "倍低音谱号",
        }
    }

    pub fn octave_shift(self) -> i32 {
        match self {
            Self::Treble8va | Self::Bass8va => 1,
            Self::Treble8vb | Self::Bass8vb => -1,
            Self::Treble15ma => 2,
            Self::Treble15mb => -2,
            Self::Treble
            | Self::Soprano
            | Self::MezzoSoprano
            | Self::Alto
            | Self::Tenor
            | Self::BaritoneC
            | Self::Bass
            | Self::BaritoneF
            | Self::SubBass => 0,
        }
    }

    pub fn reference_staff_pos(self) -> i32 {
        match self {
            Self::Treble
            | Self::Treble8va
            | Self::Treble8vb
            | Self::Treble15ma
            | Self::Treble15mb => 2,
            Self::Soprano => 0,
            Self::MezzoSoprano => 2,
            Self::Alto => 4,
            Self::Tenor => 6,
            Self::BaritoneC => 8,
            Self::Bass | Self::Bass8va | Self::Bass8vb => 6,
            Self::BaritoneF => 4,
            Self::SubBass => 8,
        }
    }

    pub fn written_reference_diatonic(self) -> i32 {
        match self {
            Self::Treble
            | Self::Treble8va
            | Self::Treble8vb
            | Self::Treble15ma
            | Self::Treble15mb => diatonic_index(DiatonicLetter::G, 4),
            Self::Soprano | Self::MezzoSoprano | Self::Alto | Self::Tenor | Self::BaritoneC => {
                diatonic_index(DiatonicLetter::C, 4)
            }
            Self::Bass | Self::Bass8va | Self::Bass8vb | Self::BaritoneF | Self::SubBass => {
                diatonic_index(DiatonicLetter::F, 3)
            }
        }
    }

    pub fn family(self) -> ClefFamily {
        match self {
            Self::Treble
            | Self::Treble8va
            | Self::Treble8vb
            | Self::Treble15ma
            | Self::Treble15mb => ClefFamily::GClef,
            Self::Soprano | Self::MezzoSoprano | Self::Alto | Self::Tenor | Self::BaritoneC => {
                ClefFamily::CClef
            }
            Self::Bass | Self::Bass8va | Self::Bass8vb | Self::BaritoneF | Self::SubBass => {
                ClefFamily::FClef
            }
        }
    }

    pub fn full_width_ratio(self) -> f64 {
        match self.family() {
            ClefFamily::GClef => 1.0,
            ClefFamily::CClef => 0.96,
            ClefFamily::FClef => 0.92,
        }
    }

    pub fn key_sig_sharp_positions(self) -> [i32; 7] {
        match self.family() {
            ClefFamily::GClef => [8, 5, 9, 6, 3, 7, 4],
            ClefFamily::FClef => [6, 3, 7, 4, 1, 5, 2],
            ClefFamily::CClef => match self {
                Self::Soprano => [4, 1, 5, 2, 6, 3, 7],
                Self::MezzoSoprano => [6, 3, 7, 4, 8, 5, 2],
                Self::Alto => [7, 4, 8, 5, 2, 6, 3],
                Self::Tenor => [2, 6, 3, 7, 4, 8, 5],
                Self::BaritoneC => [4, 1, 5, 2, 6, 3, 7],
                _ => [7, 4, 8, 5, 2, 6, 3],
            },
        }
    }

    pub fn key_sig_flat_positions(self) -> [i32; 7] {
        match self.family() {
            ClefFamily::GClef => [4, 7, 3, 6, 2, 5, 1],
            ClefFamily::FClef => [2, 5, 1, 4, 0, 3, -1],
            ClefFamily::CClef => match self {
                Self::Soprano => [7, 3, 6, 2, 5, 1, 4],
                Self::MezzoSoprano => [2, 5, 1, 4, 0, 3, -1],
                Self::Alto => [3, 6, 2, 5, 1, 4, 0],
                Self::Tenor => [5, 8, 4, 7, 3, 6, 2],
                Self::BaritoneC => [7, 3, 6, 2, 5, 1, 4],
                _ => [3, 6, 2, 5, 1, 4, 0],
            },
        }
    }

    pub fn is_octave_transposing(self) -> bool {
        self.octave_shift() != 0
    }

    pub fn same_base_staff_mapping(self, other: Self) -> bool {
        self.reference_staff_pos() == other.reference_staff_pos()
            && self.written_reference_diatonic() == other.written_reference_diatonic()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefFamily {
    GClef,
    CClef,
    FClef,
}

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
    pub fn index(self) -> i32 {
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

    pub fn from_index(idx: i32) -> Self {
        match idx.rem_euclid(7) {
            0 => Self::C,
            1 => Self::D,
            2 => Self::E,
            3 => Self::F,
            4 => Self::G,
            5 => Self::A,
            _ => Self::B,
        }
    }

    pub fn base_semitone(self) -> i32 {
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

    pub fn as_str(self) -> &'static str {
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

pub fn diatonic_index(letter: DiatonicLetter, octave: i32) -> i32 {
    octave * 7 + letter.index()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WrittenPitch {
    pub letter: DiatonicLetter,
    pub octave: i32,
}

impl WrittenPitch {
    pub fn new(letter: DiatonicLetter, octave: i32) -> Result<Self, ClefShiftError> {
        if !(-1..=10).contains(&octave) {
            return Err(ClefShiftError::InvalidPitchOctave { octave });
        }
        Ok(Self { letter, octave })
    }

    pub fn diatonic_step(self) -> i32 {
        diatonic_index(self.letter, self.octave)
    }

    pub fn from_diatonic_step(step: i32) -> Self {
        let octave = step.div_euclid(7);
        let letter = DiatonicLetter::from_index(step);
        Self { letter, octave }
    }

    pub fn to_sounding_pitch(self, clef: ClefKind) -> WrittenPitch {
        Self {
            letter: self.letter,
            octave: self.octave + clef.octave_shift(),
        }
    }

    pub fn from_sounding_pitch(sounding: WrittenPitch, clef: ClefKind) -> Self {
        Self {
            letter: sounding.letter,
            octave: sounding.octave - clef.octave_shift(),
        }
    }

    pub fn to_midi_note(
        self,
        accidental: Accidental,
        clef: ClefKind,
    ) -> Result<u8, ClefShiftError> {
        let sounding_octave = self.octave + clef.octave_shift();
        let raw = (sounding_octave + 1) * 12 + self.letter.base_semitone() + accidental.semitones();
        if !(0..=127).contains(&raw) {
            return Err(ClefShiftError::MidiPitchOutOfRange { value: raw });
        }
        Ok(raw as u8)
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
    pub fn semitones(self) -> i32 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn from_semitones(delta: i32) -> Option<Self> {
        match delta {
            -2 => Some(Self::DoubleFlat),
            -1 => Some(Self::Flat),
            0 => Some(Self::Natural),
            1 => Some(Self::Sharp),
            2 => Some(Self::DoubleSharp),
            _ => None,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "n",
            Self::Sharp => "#",
            Self::DoubleSharp => "x",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    pub fifths: i8,
}

impl KeySignature {
    pub fn new(fifths: i8) -> Result<Self, ClefShiftError> {
        if !(-7..=7).contains(&fifths) {
            return Err(ClefShiftError::InvalidKeySignature { fifths });
        }
        Ok(Self { fifths })
    }

    pub fn alteration_for(self, letter: DiatonicLetter) -> Accidental {
        let sharp_order = [
            DiatonicLetter::F,
            DiatonicLetter::C,
            DiatonicLetter::G,
            DiatonicLetter::D,
            DiatonicLetter::A,
            DiatonicLetter::E,
            DiatonicLetter::B,
        ];
        let flat_order = [
            DiatonicLetter::B,
            DiatonicLetter::E,
            DiatonicLetter::A,
            DiatonicLetter::D,
            DiatonicLetter::G,
            DiatonicLetter::C,
            DiatonicLetter::F,
        ];
        if self.fifths > 0 {
            let count = self.fifths as usize;
            if sharp_order[..count].contains(&letter) {
                return Accidental::Sharp;
            }
        } else if self.fifths < 0 {
            let count = (-self.fifths) as usize;
            if flat_order[..count].contains(&letter) {
                return Accidental::Flat;
            }
        }
        Accidental::Natural
    }

    pub fn accidental_letters(self) -> Vec<(DiatonicLetter, Accidental)> {
        let sharp_order = [
            DiatonicLetter::F,
            DiatonicLetter::C,
            DiatonicLetter::G,
            DiatonicLetter::D,
            DiatonicLetter::A,
            DiatonicLetter::E,
            DiatonicLetter::B,
        ];
        let flat_order = [
            DiatonicLetter::B,
            DiatonicLetter::E,
            DiatonicLetter::A,
            DiatonicLetter::D,
            DiatonicLetter::G,
            DiatonicLetter::C,
            DiatonicLetter::F,
        ];
        if self.fifths > 0 {
            sharp_order[..self.fifths as usize]
                .iter()
                .map(|letter| (*letter, Accidental::Sharp))
                .collect()
        } else if self.fifths < 0 {
            flat_order[..(-self.fifths) as usize]
                .iter()
                .map(|letter| (*letter, Accidental::Flat))
                .collect()
        } else {
            Vec::new()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraceAnchorPolicy {
    BeforeGraceNotes,
    AfterGraceNotes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MiddleLineStemPolicy {
    Down,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedgerDirection {
    None,
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossClefAccidentalPolicy {
    ContinueAcrossClef,
    ContinueWithCautionaryOnClefChange,
    ResetOnClefChange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccidentalScopeMode {
    SoundingPitchInMeasure,
    WrittenPitchInMeasure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CourtesyPlacement {
    BeforeBarline,
    AfterBarline,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClefShiftConfig {
    pub staff_space_mm: f64,
    pub mid_measure_scale_ratio: f64,
    pub courtesy_scale_ratio: f64,
    pub full_clef_width_sp: f64,
    pub pre_clef_padding_sp: f64,
    pub post_clef_padding_sp: f64,
    pub min_barline_clearance_sp: f64,
    pub min_note_clearance_sp: f64,
    pub accidental_width_sp: f64,
    pub accidental_gap_sp: f64,
    pub key_sig_left_pad_sp: f64,
    pub key_sig_right_pad_sp: f64,
    pub courtesy_barline_gap_sp: f64,
    pub grace_anchor_policy: GraceAnchorPolicy,
    pub middle_line_stem_policy: MiddleLineStemPolicy,
    pub cross_clef_accidental_policy: CrossClefAccidentalPolicy,
    pub accidental_scope_mode: AccidentalScopeMode,
    pub courtesy_placement: CourtesyPlacement,
    pub allow_redundant_clef_change: bool,
    pub suppress_accidental_on_tie_same_system: bool,
}

impl ClefShiftConfig {
    pub fn standard() -> Self {
        Self {
            staff_space_mm: DEFAULT_STAFF_SPACE_MM,
            mid_measure_scale_ratio: DEFAULT_MID_CLEF_SCALE,
            courtesy_scale_ratio: DEFAULT_COURTESY_CLEF_SCALE,
            full_clef_width_sp: DEFAULT_FULL_CLEF_WIDTH_SP,
            pre_clef_padding_sp: DEFAULT_PRE_CLEF_PADDING_SP,
            post_clef_padding_sp: DEFAULT_POST_CLEF_PADDING_SP,
            min_barline_clearance_sp: DEFAULT_MIN_BARLINE_CLEARANCE_SP,
            min_note_clearance_sp: DEFAULT_MIN_NOTE_CLEARANCE_SP,
            accidental_width_sp: DEFAULT_ACCIDENTAL_WIDTH_SP,
            accidental_gap_sp: DEFAULT_ACCIDENTAL_GAP_SP,
            key_sig_left_pad_sp: DEFAULT_KEY_SIG_LEFT_PAD_SP,
            key_sig_right_pad_sp: DEFAULT_KEY_SIG_RIGHT_PAD_SP,
            courtesy_barline_gap_sp: DEFAULT_COURTESY_BARLINE_GAP_SP,
            grace_anchor_policy: GraceAnchorPolicy::BeforeGraceNotes,
            middle_line_stem_policy: MiddleLineStemPolicy::Down,
            cross_clef_accidental_policy:
                CrossClefAccidentalPolicy::ContinueWithCautionaryOnClefChange,
            accidental_scope_mode: AccidentalScopeMode::SoundingPitchInMeasure,
            courtesy_placement: CourtesyPlacement::BeforeBarline,
            allow_redundant_clef_change: false,
            suppress_accidental_on_tie_same_system: true,
        }
    }

    pub fn validate(&self) -> Result<(), ClefShiftError> {
        if !self.staff_space_mm.is_finite() || self.staff_space_mm <= 0.0 {
            return Err(ClefShiftError::InvalidConfigParameter {
                name: "staff_space_mm",
                value: self.staff_space_mm,
            });
        }
        if !self.mid_measure_scale_ratio.is_finite()
            || !(DEFAULT_MIN_SCALE_RATIO..=DEFAULT_MAX_SCALE_RATIO)
                .contains(&self.mid_measure_scale_ratio)
        {
            return Err(ClefShiftError::InvalidScaleRatio {
                name: "mid_measure_scale_ratio",
                ratio: self.mid_measure_scale_ratio,
                min: DEFAULT_MIN_SCALE_RATIO,
                max: DEFAULT_MAX_SCALE_RATIO,
            });
        }
        if !self.courtesy_scale_ratio.is_finite()
            || !(DEFAULT_MIN_SCALE_RATIO..=DEFAULT_MAX_SCALE_RATIO)
                .contains(&self.courtesy_scale_ratio)
        {
            return Err(ClefShiftError::InvalidScaleRatio {
                name: "courtesy_scale_ratio",
                ratio: self.courtesy_scale_ratio,
                min: DEFAULT_MIN_SCALE_RATIO,
                max: DEFAULT_MAX_SCALE_RATIO,
            });
        }
        for (name, val) in [
            ("full_clef_width_sp", self.full_clef_width_sp),
            ("accidental_width_sp", self.accidental_width_sp),
        ] {
            if !val.is_finite() || val <= 0.0 {
                return Err(ClefShiftError::InvalidConfigParameter { name, value: val });
            }
        }
        for (name, val) in [
            ("pre_clef_padding_sp", self.pre_clef_padding_sp),
            ("post_clef_padding_sp", self.post_clef_padding_sp),
            ("min_barline_clearance_sp", self.min_barline_clearance_sp),
            ("min_note_clearance_sp", self.min_note_clearance_sp),
            ("accidental_gap_sp", self.accidental_gap_sp),
            ("key_sig_left_pad_sp", self.key_sig_left_pad_sp),
            ("key_sig_right_pad_sp", self.key_sig_right_pad_sp),
            ("courtesy_barline_gap_sp", self.courtesy_barline_gap_sp),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(ClefShiftError::InvalidConfigParameter { name, value: val });
            }
        }
        Ok(())
    }

    pub fn sp_to_mm(&self, sp: f64) -> f64 {
        sp * self.staff_space_mm
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClefShiftError {
    InvalidConfigParameter {
        name: &'static str,
        value: f64,
    },
    InvalidScaleRatio {
        name: &'static str,
        ratio: f64,
        min: f64,
        max: f64,
    },
    InvalidMeasureLength {
        measure_index: u32,
        measure_ticks: u32,
    },
    InvalidPitchOctave {
        octave: i32,
    },
    MidiPitchOutOfRange {
        value: i32,
    },
    InvalidKeySignature {
        fifths: i8,
    },
    ClefChangeOutOfMeasure {
        tick: u32,
        measure_ticks: u32,
    },
    DuplicateClefChangeTick {
        tick: u32,
    },
    RedundantClefChange {
        tick: u32,
        clef: ClefKind,
    },
    NoteTickOutOfMeasure {
        note_id: u32,
        tick: u32,
        measure_ticks: u32,
    },
    InvalidBarlinePosition {
        start_x_sp: f64,
        end_x_sp: f64,
    },
    UnsortedNoteEvents {
        prev_tick: u32,
        curr_tick: u32,
    },
}

impl fmt::Display for ClefShiftError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfigParameter { name, value } => {
                write!(f, "配置参数 {name} 非法：{value}")
            }
            Self::InvalidScaleRatio {
                name,
                ratio,
                min,
                max,
            } => {
                write!(
                    f,
                    "谱号缩放比例 {name}={ratio:.3} 超出允许范围 [{min:.2}, {max:.2}]"
                )
            }
            Self::InvalidMeasureLength {
                measure_index,
                measure_ticks,
            } => {
                write!(f, "第 {measure_index} 小节长度非法：{measure_ticks} ticks")
            }
            Self::InvalidPitchOctave { octave } => {
                write!(f, "音高八度值非法：{octave}（有效范围 -1..=10）")
            }
            Self::MidiPitchOutOfRange { value } => {
                write!(f, "换算后的 MIDI 音高越界：{value}（有效范围 0..=127）")
            }
            Self::InvalidKeySignature { fifths } => {
                write!(f, "调号五度圈索引非法：{fifths}（有效范围 -7..=7）")
            }
            Self::ClefChangeOutOfMeasure {
                tick,
                measure_ticks,
            } => {
                write!(
                    f,
                    "中途换谱号位置 {tick} 超出小节有效范围 0..{measure_ticks}"
                )
            }
            Self::DuplicateClefChangeTick { tick } => {
                write!(f, "小节内位置 {tick} 存在重复换谱号事件")
            }
            Self::RedundantClefChange { tick, clef } => {
                write!(f, "位置 {tick} 重复切换到相同谱号：{}", clef.display_name())
            }
            Self::NoteTickOutOfMeasure {
                note_id,
                tick,
                measure_ticks,
            } => {
                write!(
                    f,
                    "音符 #{note_id} 位置 {tick} 超出小节长度 {measure_ticks}"
                )
            }
            Self::InvalidBarlinePosition {
                start_x_sp,
                end_x_sp,
            } => {
                write!(
                    f,
                    "小节线横坐标非法：起点 {start_x_sp:.2} sp 必须小于终点 {end_x_sp:.2} sp"
                )
            }
            Self::UnsortedNoteEvents {
                prev_tick,
                curr_tick,
            } => {
                write!(
                    f,
                    "音符事件未按时间升序排列：{prev_tick} 之后出现 {curr_tick}"
                )
            }
        }
    }
}

impl std::error::Error for ClefShiftError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ClefChangeEvent {
    pub tick: u32,
    pub target_clef: ClefKind,
    pub has_preceding_grace: bool,
    pub force_courtesy_key_sig_check: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnchoredClefPlacement {
    pub tick: u32,
    pub previous_clef: ClefKind,
    pub target_clef: ClefKind,
    pub scale_ratio: f64,
    pub glyph_width_sp: f64,
    pub anchor_x_sp: f64,
    pub content_right_x_sp: f64,
    pub pre_padding_sp: f64,
    pub post_padding_sp: f64,
    pub reserved_span_sp: f64,
    pub collision_shift_sp: f64,
    pub anchored_before_grace: bool,
    pub is_at_measure_start: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeasureGeometry {
    pub measure_index: u32,
    pub measure_ticks: u32,
    pub start_barline_x_sp: f64,
    pub end_barline_x_sp: f64,
    pub is_system_end: bool,
    pub next_system_start_clef: Option<ClefKind>,
}

impl MeasureGeometry {
    pub fn validate(&self) -> Result<(), ClefShiftError> {
        if self.measure_ticks == 0 {
            return Err(ClefShiftError::InvalidMeasureLength {
                measure_index: self.measure_index,
                measure_ticks: self.measure_ticks,
            });
        }
        if !self.start_barline_x_sp.is_finite()
            || !self.end_barline_x_sp.is_finite()
            || self.end_barline_x_sp <= self.start_barline_x_sp
        {
            return Err(ClefShiftError::InvalidBarlinePosition {
                start_x_sp: self.start_barline_x_sp,
                end_x_sp: self.end_barline_x_sp,
            });
        }
        Ok(())
    }

    pub fn width_sp(&self) -> f64 {
        self.end_barline_x_sp - self.start_barline_x_sp
    }

    pub fn nominal_x_for_tick(&self, tick: u32) -> f64 {
        let ratio = (tick as f64 / self.measure_ticks as f64).clamp(0.0, 1.0);
        self.start_barline_x_sp + ratio * self.width_sp()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteEvent {
    pub note_id: u32,
    pub tick: u32,
    pub voice: u8,
    pub written_pitch: WrittenPitch,
    pub requested_accidental: Accidental,
    pub is_tie_continuation: bool,
    pub is_grace_note: bool,
    pub has_preceding_dot_or_stem_extent_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchStaffMapping {
    pub clef: ClefKind,
    pub written_pitch: WrittenPitch,
    pub sounding_pitch: WrittenPitch,
    pub staff_pos: i32,
    pub y_from_middle_sp: f64,
    pub y_from_top_sp: f64,
    pub ledger_line_count: u8,
    pub ledger_direction: LedgerDirection,
    pub stem_direction_hint: StemDirection,
}

pub fn map_pitch_to_staff(
    pitch: WrittenPitch,
    clef: ClefKind,
    middle_line_policy: MiddleLineStemPolicy,
) -> PitchStaffMapping {
    let delta = pitch.diatonic_step() - clef.written_reference_diatonic();
    let staff_pos = clef.reference_staff_pos() + delta;
    let y_from_middle_sp = (STAFF_MIDDLE_POS - staff_pos) as f64 * 0.5;
    let y_from_top_sp = (STAFF_TOP_POS - staff_pos) as f64 * 0.5;
    let (ledger_line_count, ledger_direction) = if staff_pos > STAFF_TOP_POS + 1 {
        let count = ((staff_pos - STAFF_TOP_POS) / 2) as u8;
        (count, LedgerDirection::Above)
    } else if staff_pos < STAFF_BOTTOM_POS - 1 {
        let count = ((STAFF_BOTTOM_POS - staff_pos) / 2) as u8;
        (count, LedgerDirection::Below)
    } else {
        (0, LedgerDirection::None)
    };
    let stem_direction_hint = if staff_pos < STAFF_MIDDLE_POS {
        StemDirection::Up
    } else if staff_pos > STAFF_MIDDLE_POS {
        StemDirection::Down
    } else {
        match middle_line_policy {
            MiddleLineStemPolicy::Up => StemDirection::Up,
            MiddleLineStemPolicy::Down => StemDirection::Down,
        }
    };
    PitchStaffMapping {
        clef,
        written_pitch: pitch,
        sounding_pitch: pitch.to_sounding_pitch(clef),
        staff_pos,
        y_from_middle_sp,
        y_from_top_sp,
        ledger_line_count,
        ledger_direction,
        stem_direction_hint,
    }
}

pub fn compute_clef_pitch_shift(
    pitch: WrittenPitch,
    from_clef: ClefKind,
    to_clef: ClefKind,
    middle_line_policy: MiddleLineStemPolicy,
) -> ClefPitchShiftDelta {
    let before = map_pitch_to_staff(pitch, from_clef, middle_line_policy);
    let after = map_pitch_to_staff(pitch, to_clef, middle_line_policy);
    ClefPitchShiftDelta {
        from_clef,
        to_clef,
        written_pitch: pitch,
        before_staff_pos: before.staff_pos,
        after_staff_pos: after.staff_pos,
        staff_pos_delta: after.staff_pos - before.staff_pos,
        y_delta_sp: after.y_from_middle_sp - before.y_from_middle_sp,
        before_ledger_lines: before.ledger_line_count,
        after_ledger_lines: after.ledger_line_count,
        sounding_octave_delta: to_clef.octave_shift() - from_clef.octave_shift(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClefPitchShiftDelta {
    pub from_clef: ClefKind,
    pub to_clef: ClefKind,
    pub written_pitch: WrittenPitch,
    pub before_staff_pos: i32,
    pub after_staff_pos: i32,
    pub staff_pos_delta: i32,
    pub y_delta_sp: f64,
    pub before_ledger_lines: u8,
    pub after_ledger_lines: u8,
    pub sounding_octave_delta: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccidentalDisplay {
    KeySignatureDefault,
    InheritedSilent(Accidental),
    Printed(Accidental),
    CautionaryParenthesized(Accidental),
    SuppressedByTie(Accidental),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedNoteLayout {
    pub note_id: u32,
    pub tick: u32,
    pub voice: u8,
    pub active_clef: ClefKind,
    pub mapping: PitchStaffMapping,
    pub effective_accidental: Accidental,
    pub accidental_display: AccidentalDisplay,
    pub staff_pos_delta_from_initial_clef: i32,
    pub crossed_clef_change_since_last_accidental: bool,
    pub note_x_sp: f64,
    pub midi_note: Option<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CourtesyClefDirective {
    pub clef: ClefKind,
    pub scale_ratio: f64,
    pub glyph_width_sp: f64,
    pub anchor_x_sp: f64,
    pub placement: CourtesyPlacement,
    pub reason: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeySigGlyphPlacement {
    pub letter: DiatonicLetter,
    pub accidental: Accidental,
    pub staff_pos: i32,
    pub y_from_middle_sp: f64,
    pub x_offset_sp: f64,
    pub within_staff_bounds: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeySigRelayoutPlan {
    pub clef: ClefKind,
    pub key_signature: KeySignature,
    pub glyphs: Vec<KeySigGlyphPlacement>,
    pub total_width_sp: f64,
    pub needs_relayout: bool,
    pub all_within_bounds: bool,
    pub warnings: Vec<String>,
}

pub fn build_key_sig_relayout_plan(
    previous_clef: Option<ClefKind>,
    target_clef: ClefKind,
    key_signature: KeySignature,
    config: &ClefShiftConfig,
) -> Result<KeySigRelayoutPlan, ClefShiftError> {
    config.validate()?;
    let items = key_signature.accidental_letters();
    let mut glyphs = Vec::with_capacity(items.len());
    let mut warnings = Vec::new();
    let mut cursor_x = config.key_sig_left_pad_sp;
    let mut all_within_bounds = true;
    let sharp_positions = target_clef.key_sig_sharp_positions();
    let flat_positions = target_clef.key_sig_flat_positions();

    for (idx, (letter, accidental)) in items.iter().enumerate() {
        let staff_pos = match accidental {
            Accidental::Sharp => sharp_positions[idx],
            Accidental::Flat => flat_positions[idx],
            _ => STAFF_MIDDLE_POS,
        };
        let within_staff_bounds = (STAFF_BOTTOM_POS - 1..=STAFF_TOP_POS + 1).contains(&staff_pos);
        if !within_staff_bounds {
            all_within_bounds = false;
            warnings.push(format!(
                "调号升降号 {}{} 在{}中的谱线位置 {staff_pos} 超出五线谱常规界限",
                letter.as_str(),
                accidental.symbol(),
                target_clef.display_name()
            ));
        }
        glyphs.push(KeySigGlyphPlacement {
            letter: *letter,
            accidental: *accidental,
            staff_pos,
            y_from_middle_sp: (STAFF_MIDDLE_POS - staff_pos) as f64 * 0.5,
            x_offset_sp: cursor_x,
            within_staff_bounds,
        });
        cursor_x += config.accidental_width_sp;
        if idx + 1 < items.len() {
            cursor_x += config.accidental_gap_sp;
        }
    }

    let total_width_sp = if glyphs.is_empty() {
        0.0
    } else {
        cursor_x + config.key_sig_right_pad_sp
    };

    let needs_relayout = match previous_clef {
        Some(prev) => {
            if glyphs.is_empty() {
                false
            } else {
                !prev.same_base_staff_mapping(target_clef)
            }
        }
        None => !glyphs.is_empty(),
    };

    if needs_relayout && target_clef.is_octave_transposing() {
        warnings.push(format!(
            "{}带八度移调标记，调号仍按书写谱线位置排布",
            target_clef.display_name()
        ));
    }

    Ok(KeySigRelayoutPlan {
        clef: target_clef,
        key_signature,
        glyphs,
        total_width_sp,
        needs_relayout,
        all_within_bounds,
        warnings,
    })
}

pub fn generate_courtesy_clef(
    geometry: &MeasureGeometry,
    current_end_clef: ClefKind,
    config: &ClefShiftConfig,
) -> Result<Option<CourtesyClefDirective>, ClefShiftError> {
    config.validate()?;
    geometry.validate()?;
    if !geometry.is_system_end {
        return Ok(None);
    }
    let Some(next_clef) = geometry.next_system_start_clef else {
        return Ok(None);
    };
    if next_clef == current_end_clef {
        return Ok(None);
    }
    let glyph_width_sp =
        config.full_clef_width_sp * next_clef.full_width_ratio() * config.courtesy_scale_ratio;
    let anchor_x_sp = match config.courtesy_placement {
        CourtesyPlacement::BeforeBarline => {
            geometry.end_barline_x_sp - config.courtesy_barline_gap_sp - glyph_width_sp
        }
        CourtesyPlacement::AfterBarline => {
            geometry.end_barline_x_sp + config.courtesy_barline_gap_sp
        }
    };
    Ok(Some(CourtesyClefDirective {
        clef: next_clef,
        scale_ratio: config.courtesy_scale_ratio,
        glyph_width_sp,
        anchor_x_sp,
        placement: config.courtesy_placement,
        reason: "跨系统首小节换谱号，行尾生成缩小尺寸预告谱号",
    }))
}

pub fn anchor_mid_measure_clefs(
    geometry: &MeasureGeometry,
    initial_clef: ClefKind,
    clef_changes: &[ClefChangeEvent],
    notes: &[NoteEvent],
    config: &ClefShiftConfig,
) -> Result<Vec<AnchoredClefPlacement>, ClefShiftError> {
    config.validate()?;
    geometry.validate()?;

    let mut ordered_changes = clef_changes.to_vec();
    ordered_changes.sort_by_key(|ev| ev.tick);

    let mut seen_ticks = BTreeSet::new();
    let mut current_clef = initial_clef;
    let mut placements = Vec::with_capacity(ordered_changes.len());
    let mut last_reserved_end_x = geometry.start_barline_x_sp + config.min_barline_clearance_sp;

    for ev in ordered_changes {
        if ev.tick >= geometry.measure_ticks {
            return Err(ClefShiftError::ClefChangeOutOfMeasure {
                tick: ev.tick,
                measure_ticks: geometry.measure_ticks,
            });
        }
        if !seen_ticks.insert(ev.tick) {
            return Err(ClefShiftError::DuplicateClefChangeTick { tick: ev.tick });
        }
        if !config.allow_redundant_clef_change && ev.target_clef == current_clef {
            return Err(ClefShiftError::RedundantClefChange {
                tick: ev.tick,
                clef: ev.target_clef,
            });
        }

        let is_at_measure_start = ev.tick == 0;
        let scale_ratio = if is_at_measure_start {
            1.0
        } else {
            config.mid_measure_scale_ratio
        };
        let glyph_width_sp =
            config.full_clef_width_sp * ev.target_clef.full_width_ratio() * scale_ratio;

        let nominal_x = geometry.nominal_x_for_tick(ev.tick);
        let mut prev_content_right = last_reserved_end_x;
        for note in notes {
            if note.tick < ev.tick {
                let note_x = geometry.nominal_x_for_tick(note.tick);
                let extent = note_x + note.has_preceding_dot_or_stem_extent_sp.max(0.0);
                if extent > prev_content_right {
                    prev_content_right = extent;
                }
            }
        }

        let min_allowed_x = prev_content_right + config.pre_clef_padding_sp;
        let ideal_x = if is_at_measure_start {
            geometry.start_barline_x_sp + config.min_barline_clearance_sp
        } else {
            nominal_x - glyph_width_sp - config.post_clef_padding_sp
        };
        let (anchor_x_sp, collision_shift_sp) = if ideal_x < min_allowed_x {
            (min_allowed_x, min_allowed_x - ideal_x)
        } else {
            (ideal_x, 0.0)
        };

        let content_right_x_sp = anchor_x_sp + glyph_width_sp;
        let reserved_span_sp =
            config.pre_clef_padding_sp + glyph_width_sp + config.post_clef_padding_sp;
        let anchored_before_grace = ev.has_preceding_grace
            && matches!(
                config.grace_anchor_policy,
                GraceAnchorPolicy::BeforeGraceNotes
            );

        last_reserved_end_x = content_right_x_sp + config.post_clef_padding_sp;
        placements.push(AnchoredClefPlacement {
            tick: ev.tick,
            previous_clef: current_clef,
            target_clef: ev.target_clef,
            scale_ratio,
            glyph_width_sp,
            anchor_x_sp,
            content_right_x_sp,
            pre_padding_sp: config.pre_clef_padding_sp,
            post_padding_sp: config.post_clef_padding_sp,
            reserved_span_sp,
            collision_shift_sp,
            anchored_before_grace,
            is_at_measure_start,
        });
        current_clef = ev.target_clef;
    }

    Ok(placements)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct AccidentalKey {
    voice: u8,
    diatonic_step: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveAccidentalState {
    accidental: Accidental,
    set_at_clef_epoch: usize,
    set_at_staff_pos: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasureClefLayoutReport {
    pub measure_index: u32,
    pub initial_clef: ClefKind,
    pub final_clef: ClefKind,
    pub key_signature: KeySignature,
    pub anchored_clefs: Vec<AnchoredClefPlacement>,
    pub notes: Vec<ResolvedNoteLayout>,
    pub courtesy_clef: Option<CourtesyClefDirective>,
    pub key_sig_relayouts: Vec<KeySigRelayoutPlan>,
    pub cautionary_accidental_count: usize,
    pub printed_accidental_count: usize,
    pub total_added_clef_width_sp: f64,
    pub max_ledger_line_count: u8,
    pub has_overflow_past_end_barline: bool,
    pub warnings: Vec<String>,
}

pub fn layout_measure_with_clef_changes(
    geometry: &MeasureGeometry,
    initial_clef: ClefKind,
    key_signature: KeySignature,
    clef_changes: &[ClefChangeEvent],
    notes: &[NoteEvent],
    config: &ClefShiftConfig,
) -> Result<MeasureClefLayoutReport, ClefShiftError> {
    config.validate()?;
    geometry.validate()?;

    let mut prev_tick = 0u32;
    for (idx, note) in notes.iter().enumerate() {
        if note.tick >= geometry.measure_ticks {
            return Err(ClefShiftError::NoteTickOutOfMeasure {
                note_id: note.note_id,
                tick: note.tick,
                measure_ticks: geometry.measure_ticks,
            });
        }
        if idx > 0 && note.tick < prev_tick {
            return Err(ClefShiftError::UnsortedNoteEvents {
                prev_tick,
                curr_tick: note.tick,
            });
        }
        prev_tick = note.tick;
    }

    let anchored_clefs =
        anchor_mid_measure_clefs(geometry, initial_clef, clef_changes, notes, config)?;

    let mut active_clef = initial_clef;
    let mut clef_epoch = 0usize;
    let mut next_clef_idx = 0usize;
    let mut cumulative_shift_sp = 0.0f64;
    let mut key_sig_relayouts = Vec::new();
    let mut active_accidentals: BTreeMap<AccidentalKey, ActiveAccidentalState> = BTreeMap::new();
    let mut resolved_notes = Vec::with_capacity(notes.len());
    let mut cautionary_accidental_count = 0usize;
    let mut printed_accidental_count = 0usize;
    let mut max_ledger_line_count = 0u8;
    let mut warnings = Vec::new();

    for note in notes {
        while next_clef_idx < anchored_clefs.len()
            && anchored_clefs[next_clef_idx].tick <= note.tick
        {
            let placement = &anchored_clefs[next_clef_idx];
            if placement.tick == note.tick && note.is_grace_note && !placement.anchored_before_grace
            {
                break;
            }
            let prev = active_clef;
            active_clef = placement.target_clef;
            clef_epoch += 1;
            if placement.collision_shift_sp > 0.0 {
                cumulative_shift_sp += placement.collision_shift_sp;
            }
            if matches!(
                config.cross_clef_accidental_policy,
                CrossClefAccidentalPolicy::ResetOnClefChange
            ) {
                active_accidentals.clear();
            }
            let relayout =
                build_key_sig_relayout_plan(Some(prev), active_clef, key_signature, config)?;
            for w in &relayout.warnings {
                warnings.push(w.clone());
            }
            key_sig_relayouts.push(relayout);
            next_clef_idx += 1;
        }

        let mapping = map_pitch_to_staff(
            note.written_pitch,
            active_clef,
            config.middle_line_stem_policy,
        );
        let initial_mapping = map_pitch_to_staff(
            note.written_pitch,
            initial_clef,
            config.middle_line_stem_policy,
        );
        if mapping.ledger_line_count > max_ledger_line_count {
            max_ledger_line_count = mapping.ledger_line_count;
        }

        let scope_step = match config.accidental_scope_mode {
            AccidentalScopeMode::SoundingPitchInMeasure => mapping.sounding_pitch.diatonic_step(),
            AccidentalScopeMode::WrittenPitchInMeasure => note.written_pitch.diatonic_step(),
        };
        let key = AccidentalKey {
            voice: note.voice,
            diatonic_step: scope_step,
        };
        let key_sig_default = key_signature.alteration_for(note.written_pitch.letter);
        let prior_state = active_accidentals.get(&key).copied();
        let current_expected = prior_state
            .map(|st| st.accidental)
            .unwrap_or(key_sig_default);

        let crossed_clef = prior_state
            .map(|st| st.set_at_clef_epoch < clef_epoch)
            .unwrap_or(false);

        let accidental_display = if note.is_tie_continuation
            && config.suppress_accidental_on_tie_same_system
        {
            AccidentalDisplay::SuppressedByTie(note.requested_accidental)
        } else if note.requested_accidental != current_expected {
            printed_accidental_count += 1;
            active_accidentals.insert(
                key,
                ActiveAccidentalState {
                    accidental: note.requested_accidental,
                    set_at_clef_epoch: clef_epoch,
                    set_at_staff_pos: mapping.staff_pos,
                },
            );
            AccidentalDisplay::Printed(note.requested_accidental)
        } else if let Some(st) = prior_state {
            let need_cautionary = crossed_clef
                && matches!(
                    config.cross_clef_accidental_policy,
                    CrossClefAccidentalPolicy::ContinueWithCautionaryOnClefChange
                )
                && (st.set_at_staff_pos != mapping.staff_pos
                    || config.accidental_scope_mode == AccidentalScopeMode::SoundingPitchInMeasure);
            if need_cautionary {
                cautionary_accidental_count += 1;
                active_accidentals.insert(
                    key,
                    ActiveAccidentalState {
                        accidental: st.accidental,
                        set_at_clef_epoch: clef_epoch,
                        set_at_staff_pos: mapping.staff_pos,
                    },
                );
                AccidentalDisplay::CautionaryParenthesized(st.accidental)
            } else {
                AccidentalDisplay::InheritedSilent(st.accidental)
            }
        } else {
            AccidentalDisplay::KeySignatureDefault
        };

        let base_note_x = geometry.nominal_x_for_tick(note.tick) + cumulative_shift_sp;
        let min_x_after_clefs = if next_clef_idx > 0 {
            anchored_clefs[next_clef_idx - 1].content_right_x_sp + config.min_note_clearance_sp
        } else {
            geometry.start_barline_x_sp + config.min_note_clearance_sp
        };
        let note_x_sp = base_note_x.max(min_x_after_clefs);
        let midi_note = note
            .written_pitch
            .to_midi_note(note.requested_accidental, active_clef)
            .ok();

        resolved_notes.push(ResolvedNoteLayout {
            note_id: note.note_id,
            tick: note.tick,
            voice: note.voice,
            active_clef,
            mapping,
            effective_accidental: note.requested_accidental,
            accidental_display,
            staff_pos_delta_from_initial_clef: 0,
            crossed_clef_change_since_last_accidental: crossed_clef,
            note_x_sp,
            midi_note,
        });
        if let Some(last) = resolved_notes.last_mut() {
            last.staff_pos_delta_from_initial_clef =
                last.mapping.staff_pos - initial_mapping.staff_pos;
        }
    }

    while next_clef_idx < anchored_clefs.len() {
        let placement = &anchored_clefs[next_clef_idx];
        let prev = active_clef;
        active_clef = placement.target_clef;
        let relayout = build_key_sig_relayout_plan(Some(prev), active_clef, key_signature, config)?;
        for w in &relayout.warnings {
            warnings.push(w.clone());
        }
        key_sig_relayouts.push(relayout);
        next_clef_idx += 1;
    }

    let courtesy_clef = generate_courtesy_clef(geometry, active_clef, config)?;
    let total_added_clef_width_sp = anchored_clefs
        .iter()
        .map(|p| p.reserved_span_sp)
        .sum::<f64>();

    let max_note_x = resolved_notes
        .iter()
        .map(|n| n.note_x_sp)
        .fold(geometry.start_barline_x_sp, f64::max);
    let max_clef_x = anchored_clefs
        .iter()
        .map(|c| c.content_right_x_sp)
        .fold(geometry.start_barline_x_sp, f64::max);
    let right_limit = courtesy_clef
        .as_ref()
        .filter(|c| c.placement == CourtesyPlacement::BeforeBarline)
        .map(|c| c.anchor_x_sp)
        .unwrap_or(geometry.end_barline_x_sp);
    let has_overflow_past_end_barline = max_note_x > right_limit || max_clef_x > right_limit;
    if has_overflow_past_end_barline {
        warnings.push(format!(
            "第 {} 小节排布内容超出右边界 {:.2} sp（最右音符 {:.2} sp，最右谱号 {:.2} sp）",
            geometry.measure_index, right_limit, max_note_x, max_clef_x
        ));
    }

    Ok(MeasureClefLayoutReport {
        measure_index: geometry.measure_index,
        initial_clef,
        final_clef: active_clef,
        key_signature,
        anchored_clefs,
        notes: resolved_notes,
        courtesy_clef,
        key_sig_relayouts,
        cautionary_accidental_count,
        printed_accidental_count,
        total_added_clef_width_sp,
        max_ledger_line_count,
        has_overflow_past_end_barline,
        warnings,
    })
}

#[cfg(test)]
mod tests;
