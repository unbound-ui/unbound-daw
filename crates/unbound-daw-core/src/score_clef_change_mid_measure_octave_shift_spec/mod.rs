use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefKind {
    Treble,
    Bass,
    Alto,
    Tenor,
}

impl ClefKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::Bass => "低音谱号",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
        }
    }

    pub fn symbol_code(self) -> &'static str {
        match self {
            Self::Treble => "G2",
            Self::Bass => "F4",
            Self::Alto => "C3",
            Self::Tenor => "C4",
        }
    }

    pub fn bottom_line_diatonic_step(self) -> i32 {
        match self {
            Self::Treble => 30,
            Self::Bass => 18,
            Self::Alto => 24,
            Self::Tenor => 22,
        }
    }

    pub fn anchor_line_index(self) -> u8 {
        match self {
            Self::Treble => 2,
            Self::Bass => 4,
            Self::Alto => 3,
            Self::Tenor => 4,
        }
    }

    pub fn anchor_y_sp(self) -> f64 {
        f64::from(self.anchor_line_index().saturating_sub(1))
    }

    pub fn base_glyph_width_sp(self) -> f64 {
        match self {
            Self::Treble => 2.6,
            Self::Bass => 2.5,
            Self::Alto => 2.7,
            Self::Tenor => 2.7,
        }
    }

    pub fn base_glyph_above_sp(self) -> f64 {
        match self {
            Self::Treble => 5.5,
            Self::Bass => 4.2,
            Self::Alto => 4.0,
            Self::Tenor => 4.0,
        }
    }

    pub fn base_glyph_below_sp(self) -> f64 {
        match self {
            Self::Treble => -1.5,
            Self::Bass => 0.0,
            Self::Alto => 0.0,
            Self::Tenor => 0.0,
        }
    }

    pub fn all_kinds() -> [Self; 4] {
        [Self::Treble, Self::Bass, Self::Alto, Self::Tenor]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OctaveShiftKind {
    None,
    OttavaAlta,
    OttavaBassa,
    QuindicesimaAlta,
    QuindicesimaBassa,
}

impl OctaveShiftKind {
    pub fn octave_delta(self) -> i32 {
        match self {
            Self::None => 0,
            Self::OttavaAlta => 1,
            Self::OttavaBassa => -1,
            Self::QuindicesimaAlta => 2,
            Self::QuindicesimaBassa => -2,
        }
    }

    pub fn diatonic_step_delta(self) -> i32 {
        self.octave_delta().saturating_mul(7)
    }

    pub fn semitone_delta(self) -> i32 {
        self.octave_delta().saturating_mul(12)
    }

    pub fn tag_text(self) -> &'static str {
        match self {
            Self::None => "",
            Self::OttavaAlta => "8va",
            Self::OttavaBassa => "8vb",
            Self::QuindicesimaAlta => "15ma",
            Self::QuindicesimaBassa => "15mb",
        }
    }

    pub fn extra_vertical_sp(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::OttavaAlta | Self::OttavaBassa => 1.15,
            Self::QuindicesimaAlta | Self::QuindicesimaBassa => 1.35,
        }
    }

    pub fn extra_width_sp(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::OttavaAlta | Self::OttavaBassa => 0.35,
            Self::QuindicesimaAlta | Self::QuindicesimaBassa => 0.55,
        }
    }

    pub fn shifts_above(self) -> bool {
        matches!(self, Self::OttavaAlta | Self::QuindicesimaAlta)
    }

    pub fn shifts_below(self) -> bool {
        matches!(self, Self::OttavaBassa | Self::QuindicesimaBassa)
    }

    pub fn all_shifts() -> [Self; 5] {
        [
            Self::None,
            Self::OttavaAlta,
            Self::OttavaBassa,
            Self::QuindicesimaAlta,
            Self::QuindicesimaBassa,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClefSpec {
    pub kind: ClefKind,
    pub octave_shift: OctaveShiftKind,
}

impl ClefSpec {
    pub fn new(kind: ClefKind, octave_shift: OctaveShiftKind) -> Self {
        Self { kind, octave_shift }
    }

    pub fn treble() -> Self {
        Self::new(ClefKind::Treble, OctaveShiftKind::None)
    }

    pub fn bass() -> Self {
        Self::new(ClefKind::Bass, OctaveShiftKind::None)
    }

    pub fn alto() -> Self {
        Self::new(ClefKind::Alto, OctaveShiftKind::None)
    }

    pub fn tenor() -> Self {
        Self::new(ClefKind::Tenor, OctaveShiftKind::None)
    }

    pub fn treble_8vb() -> Self {
        Self::new(ClefKind::Treble, OctaveShiftKind::OttavaBassa)
    }

    pub fn treble_8va() -> Self {
        Self::new(ClefKind::Treble, OctaveShiftKind::OttavaAlta)
    }

    pub fn bass_8vb() -> Self {
        Self::new(ClefKind::Bass, OctaveShiftKind::OttavaBassa)
    }

    pub fn sounding_to_written_step(self, sounding_step: i32) -> i32 {
        sounding_step.saturating_sub(self.octave_shift.diatonic_step_delta())
    }

    pub fn written_to_sounding_step(self, written_step: i32) -> i32 {
        written_step.saturating_add(self.octave_shift.diatonic_step_delta())
    }

    pub fn staff_position_for_sounding_step(self, sounding_step: i32) -> i32 {
        let written_step = self.sounding_to_written_step(sounding_step);
        written_step.saturating_sub(self.kind.bottom_line_diatonic_step())
    }

    pub fn sounding_step_for_staff_position(self, staff_pos: i32) -> i32 {
        let written_step = staff_pos.saturating_add(self.kind.bottom_line_diatonic_step());
        self.written_to_sounding_step(written_step)
    }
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

    pub fn from_index(index: i32) -> Self {
        match index.rem_euclid(7) {
            0 => Self::C,
            1 => Self::D,
            2 => Self::E,
            3 => Self::F,
            4 => Self::G,
            5 => Self::A,
            _ => Self::B,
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DiatonicPitch {
    pub letter: DiatonicLetter,
    pub octave: i32,
    pub alter_semitones: i8,
}

impl DiatonicPitch {
    pub fn new(letter: DiatonicLetter, octave: i32, alter_semitones: i8) -> Self {
        Self {
            letter,
            octave,
            alter_semitones,
        }
    }

    pub fn diatonic_step(self) -> i32 {
        self.octave
            .saturating_mul(7)
            .saturating_add(self.letter.index())
    }

    pub fn from_diatonic_step(step: i32, alter_semitones: i8) -> Self {
        let octave = step.div_euclid(7);
        let letter = DiatonicLetter::from_index(step.rem_euclid(7));
        Self {
            letter,
            octave,
            alter_semitones,
        }
    }

    pub fn midi_note(self) -> i32 {
        self.octave
            .saturating_add(1)
            .saturating_mul(12)
            .saturating_add(self.letter.semitone_offset())
            .saturating_add(i32::from(self.alter_semitones))
    }

    pub fn shifted_by_octave(self, delta: i32) -> Self {
        Self {
            letter: self.letter,
            octave: self.octave.saturating_add(delta),
            alter_semitones: self.alter_semitones,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchStaffPlacement {
    pub written_pitch: DiatonicPitch,
    pub staff_pos: i32,
    pub ledger_positions: Vec<i32>,
    pub ledger_count: usize,
    pub default_stem_up: bool,
}

pub fn compute_ledger_positions(staff_pos: i32) -> Vec<i32> {
    let mut positions = Vec::new();
    if staff_pos <= -2 {
        let mut line = -2;
        while line >= staff_pos {
            positions.push(line);
            line = line.saturating_sub(2);
        }
    } else if staff_pos >= 10 {
        let mut line = 10;
        while line <= staff_pos {
            positions.push(line);
            line = line.saturating_add(2);
        }
    }
    positions
}

pub fn compute_pitch_staff_placement(
    sounding_pitch: DiatonicPitch,
    clef: ClefSpec,
) -> PitchStaffPlacement {
    let written_step = clef.sounding_to_written_step(sounding_pitch.diatonic_step());
    let written_pitch =
        DiatonicPitch::from_diatonic_step(written_step, sounding_pitch.alter_semitones);
    let staff_pos = clef.staff_position_for_sounding_step(sounding_pitch.diatonic_step());
    let ledger_positions = compute_ledger_positions(staff_pos);
    let ledger_count = ledger_positions.len();
    let default_stem_up = staff_pos < 4;
    PitchStaffPlacement {
        written_pitch,
        staff_pos,
        ledger_positions,
        ledger_count,
        default_stem_up,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClefSwitchPitchDelta {
    pub old_staff_pos: i32,
    pub new_staff_pos: i32,
    pub staff_pos_delta: i32,
    pub old_ledger_count: usize,
    pub new_ledger_count: usize,
    pub stem_flipped: bool,
}

pub fn recalculate_pitch_on_clef_switch(
    sounding_pitch: DiatonicPitch,
    from_clef: ClefSpec,
    to_clef: ClefSpec,
) -> ClefSwitchPitchDelta {
    let old_place = compute_pitch_staff_placement(sounding_pitch, from_clef);
    let new_place = compute_pitch_staff_placement(sounding_pitch, to_clef);
    ClefSwitchPitchDelta {
        old_staff_pos: old_place.staff_pos,
        new_staff_pos: new_place.staff_pos,
        staff_pos_delta: new_place.staff_pos.saturating_sub(old_place.staff_pos),
        old_ledger_count: old_place.ledger_count,
        new_ledger_count: new_place.ledger_count,
        stem_flipped: old_place.default_stem_up != new_place.default_stem_up,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefChangePlacement {
    MeasureStart,
    MidMeasure,
    CourtesyEndOfMeasure,
    CourtesyStartOfSystem,
}

impl ClefChangePlacement {
    pub fn uses_reduced_size(self) -> bool {
        matches!(self, Self::MidMeasure | Self::CourtesyEndOfMeasure)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MeasureStart => "小节开头",
            Self::MidMeasure => "小节内中途",
            Self::CourtesyEndOfMeasure => "小节末尾提示",
            Self::CourtesyStartOfSystem => "谱行开头提示",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidMeasureClefEvent {
    pub tick: u64,
    pub clef: ClefSpec,
    pub placement: ClefChangePlacement,
}

impl MidMeasureClefEvent {
    pub fn new(tick: u64, clef: ClefSpec, placement: ClefChangePlacement) -> Self {
        Self {
            tick,
            clef,
            placement,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClefLayoutMetrics {
    pub mid_measure_scale: f64,
    pub courtesy_scale: f64,
    pub leading_padding_sp: f64,
    pub trailing_padding_sp: f64,
    pub min_note_gap_sp: f64,
}

impl Default for ClefLayoutMetrics {
    fn default() -> Self {
        Self {
            mid_measure_scale: 0.75,
            courtesy_scale: 0.75,
            leading_padding_sp: 0.55,
            trailing_padding_sp: 0.65,
            min_note_gap_sp: 0.35,
        }
    }
}

impl ClefLayoutMetrics {
    pub fn validate(self) -> Result<(), MidMeasureClefError> {
        if !self.mid_measure_scale.is_finite() || !(0.50..=1.00).contains(&self.mid_measure_scale) {
            return Err(MidMeasureClefError::InvalidScale {
                value: self.mid_measure_scale,
            });
        }
        if !self.courtesy_scale.is_finite() || !(0.50..=1.00).contains(&self.courtesy_scale) {
            return Err(MidMeasureClefError::InvalidScale {
                value: self.courtesy_scale,
            });
        }
        if !self.leading_padding_sp.is_finite() || self.leading_padding_sp < 0.0 {
            return Err(MidMeasureClefError::InvalidPadding {
                field: "前置留白",
                value: self.leading_padding_sp,
            });
        }
        if !self.trailing_padding_sp.is_finite() || self.trailing_padding_sp < 0.0 {
            return Err(MidMeasureClefError::InvalidPadding {
                field: "后置留白",
                value: self.trailing_padding_sp,
            });
        }
        if !self.min_note_gap_sp.is_finite() || self.min_note_gap_sp < 0.0 {
            return Err(MidMeasureClefError::InvalidPadding {
                field: "音符最小间距",
                value: self.min_note_gap_sp,
            });
        }
        Ok(())
    }

    pub fn scale_for_placement(self, placement: ClefChangePlacement) -> f64 {
        match placement {
            ClefChangePlacement::MeasureStart | ClefChangePlacement::CourtesyStartOfSystem => 1.0,
            ClefChangePlacement::MidMeasure => self.mid_measure_scale,
            ClefChangePlacement::CourtesyEndOfMeasure => self.courtesy_scale,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngravedClefGlyph {
    pub tick: u64,
    pub clef: ClefSpec,
    pub placement: ClefChangePlacement,
    pub scale: f64,
    pub glyph_width_sp: f64,
    pub advance_sp: f64,
    pub x_start_sp: f64,
    pub x_glyph_start_sp: f64,
    pub x_glyph_end_sp: f64,
    pub x_end_sp: f64,
    pub y_anchor_sp: f64,
    pub y_min_sp: f64,
    pub y_max_sp: f64,
    pub has_octave_tag: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteEventInput {
    pub note_id: u64,
    pub tick: u64,
    pub sounding_pitch: DiatonicPitch,
    pub base_x_sp: f64,
    pub notehead_width_sp: f64,
    pub accidental_width_sp: f64,
}

impl NoteEventInput {
    pub fn new(note_id: u64, tick: u64, sounding_pitch: DiatonicPitch, base_x_sp: f64) -> Self {
        Self {
            note_id,
            tick,
            sounding_pitch,
            base_x_sp,
            notehead_width_sp: 1.18,
            accidental_width_sp: 0.0,
        }
    }

    pub fn with_accidental(mut self, accidental_width_sp: f64) -> Self {
        self.accidental_width_sp = accidental_width_sp;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedNotePosition {
    pub note_id: u64,
    pub tick: u64,
    pub active_clef: ClefSpec,
    pub placement: PitchStaffPlacement,
    pub base_x_sp: f64,
    pub resolved_x_sp: f64,
    pub shift_x_sp: f64,
    pub visual_left_sp: f64,
    pub visual_right_sp: f64,
    pub staff_y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasureClefSpec {
    pub measure_index: u32,
    pub ticks_per_measure: u64,
    pub initial_clef: ClefSpec,
    pub clef_changes: Vec<MidMeasureClefEvent>,
    pub notes: Vec<NoteEventInput>,
    pub metrics: ClefLayoutMetrics,
    pub allow_redundant_clef: bool,
}

impl MeasureClefSpec {
    pub fn new(measure_index: u32, ticks_per_measure: u64, initial_clef: ClefSpec) -> Self {
        Self {
            measure_index,
            ticks_per_measure,
            initial_clef,
            clef_changes: Vec::new(),
            notes: Vec::new(),
            metrics: ClefLayoutMetrics::default(),
            allow_redundant_clef: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidMeasureClefPlan {
    pub measure_index: u32,
    pub active_clef_spans: BTreeMap<u64, ClefSpec>,
    pub engraved_clefs: Vec<EngravedClefGlyph>,
    pub resolved_notes: Vec<ResolvedNotePosition>,
    pub total_extra_advance_sp: f64,
    pub courtesy_clefs_emitted: usize,
    pub max_ledger_lines_without_changes: usize,
    pub max_ledger_lines_with_changes: usize,
    pub clef_change_counts: BTreeMap<ClefKind, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MidMeasureClefError {
    ZeroMeasureTicks,
    InvalidScale {
        value: f64,
    },
    InvalidPadding {
        field: &'static str,
        value: f64,
    },
    InvalidNoteGeometry {
        note_id: u64,
    },
    NoteTickOutOfRange {
        note_id: u64,
        tick: u64,
        ticks_per_measure: u64,
    },
    ClefTickOutOfRange {
        tick: u64,
        ticks_per_measure: u64,
    },
    ClefPlacementTickMismatch {
        tick: u64,
        placement: ClefChangePlacement,
    },
    DuplicateClefTick {
        tick: u64,
    },
    RedundantClefChange {
        tick: u64,
        clef: ClefSpec,
    },
    ClefNoteOverlap {
        clef_tick: u64,
        note_id: u64,
        overlap_sp: f64,
    },
}

impl fmt::Display for MidMeasureClefError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroMeasureTicks => write!(f, "小节总时值不能为零"),
            Self::InvalidScale { value } => {
                write!(f, "谱号缩放比例超出允许范围 0.50..=1.00：{value:.3}")
            }
            Self::InvalidPadding { field, value } => {
                write!(f, "{field} 参数无效：{value:.3}")
            }
            Self::InvalidNoteGeometry { note_id } => {
                write!(f, "音符 {note_id} 的横向几何参数无效")
            }
            Self::NoteTickOutOfRange {
                note_id,
                tick,
                ticks_per_measure,
            } => write!(
                f,
                "音符 {note_id} 的位置 tick={tick} 超出小节范围 0..{ticks_per_measure}"
            ),
            Self::ClefTickOutOfRange {
                tick,
                ticks_per_measure,
            } => write!(
                f,
                "换谱号位置 tick={tick} 超出小节范围 0..={ticks_per_measure}"
            ),
            Self::ClefPlacementTickMismatch { tick, placement } => write!(
                f,
                "换谱号位置 tick={tick} 与排版位置 {} 不匹配",
                placement.label_zh()
            ),
            Self::DuplicateClefTick { tick } => {
                write!(f, "同一位置 tick={tick} 存在重复的换谱号事件")
            }
            Self::RedundantClefChange { tick, clef } => write!(
                f,
                "位置 tick={tick} 的换谱号与当前谱号 {}{} 相同",
                clef.kind.symbol_code(),
                clef.octave_shift.tag_text()
            ),
            Self::ClefNoteOverlap {
                clef_tick,
                note_id,
                overlap_sp,
            } => write!(
                f,
                "谱号（tick={clef_tick}）与音符 {note_id} 发生横向重叠：{overlap_sp:.3} sp"
            ),
        }
    }
}

impl std::error::Error for MidMeasureClefError {}

fn build_engraved_clef_glyph(
    event: MidMeasureClefEvent,
    metrics: ClefLayoutMetrics,
    x_start_sp: f64,
) -> EngravedClefGlyph {
    let scale = metrics.scale_for_placement(event.placement);
    let glyph_width_sp =
        (event.clef.kind.base_glyph_width_sp() + event.clef.octave_shift.extra_width_sp()) * scale;
    let advance_sp = metrics.leading_padding_sp + glyph_width_sp + metrics.trailing_padding_sp;
    let x_glyph_start_sp = x_start_sp + metrics.leading_padding_sp;
    let x_glyph_end_sp = x_glyph_start_sp + glyph_width_sp;
    let x_end_sp = x_start_sp + advance_sp;

    let extra_top = if event.clef.octave_shift.shifts_above() {
        event.clef.octave_shift.extra_vertical_sp() * scale
    } else {
        0.0
    };
    let extra_bottom = if event.clef.octave_shift.shifts_below() {
        event.clef.octave_shift.extra_vertical_sp() * scale
    } else {
        0.0
    };
    let anchor = event.clef.kind.anchor_y_sp();
    let y_max_sp = anchor + (event.clef.kind.base_glyph_above_sp() - anchor) * scale + extra_top;
    let y_min_sp = anchor - (anchor - event.clef.kind.base_glyph_below_sp()) * scale - extra_bottom;

    EngravedClefGlyph {
        tick: event.tick,
        clef: event.clef,
        placement: event.placement,
        scale,
        glyph_width_sp,
        advance_sp,
        x_start_sp,
        x_glyph_start_sp,
        x_glyph_end_sp,
        x_end_sp,
        y_anchor_sp: anchor,
        y_min_sp,
        y_max_sp,
        has_octave_tag: event.clef.octave_shift != OctaveShiftKind::None,
    }
}

pub fn resolve_mid_measure_clefs(
    spec: &MeasureClefSpec,
) -> Result<MidMeasureClefPlan, MidMeasureClefError> {
    if spec.ticks_per_measure == 0 {
        return Err(MidMeasureClefError::ZeroMeasureTicks);
    }
    spec.metrics.validate()?;

    let mut seen_ticks = BTreeSet::new();
    let mut sorted_changes = spec.clef_changes.clone();
    sorted_changes.sort_by_key(|ev| (ev.tick, ev.placement));

    for ev in &sorted_changes {
        if ev.tick > spec.ticks_per_measure {
            return Err(MidMeasureClefError::ClefTickOutOfRange {
                tick: ev.tick,
                ticks_per_measure: spec.ticks_per_measure,
            });
        }
        let valid_tick_for_placement = match ev.placement {
            ClefChangePlacement::MeasureStart | ClefChangePlacement::CourtesyStartOfSystem => {
                ev.tick == 0
            }
            ClefChangePlacement::MidMeasure => ev.tick > 0 && ev.tick < spec.ticks_per_measure,
            ClefChangePlacement::CourtesyEndOfMeasure => ev.tick == spec.ticks_per_measure,
        };
        if !valid_tick_for_placement {
            return Err(MidMeasureClefError::ClefPlacementTickMismatch {
                tick: ev.tick,
                placement: ev.placement,
            });
        }
        if !seen_ticks.insert(ev.tick) {
            return Err(MidMeasureClefError::DuplicateClefTick { tick: ev.tick });
        }
    }

    let mut active_clef = spec.initial_clef;
    let mut active_clef_spans = BTreeMap::new();
    active_clef_spans.insert(0, spec.initial_clef);
    let mut clef_change_counts: BTreeMap<ClefKind, usize> = BTreeMap::new();
    let mut courtesy_clefs_emitted = 0usize;

    for ev in &sorted_changes {
        if !spec.allow_redundant_clef && ev.clef == active_clef {
            return Err(MidMeasureClefError::RedundantClefChange {
                tick: ev.tick,
                clef: ev.clef,
            });
        }
        active_clef = ev.clef;
        active_clef_spans.insert(ev.tick, ev.clef);
        if matches!(
            ev.placement,
            ClefChangePlacement::CourtesyEndOfMeasure | ClefChangePlacement::CourtesyStartOfSystem
        ) {
            courtesy_clefs_emitted = courtesy_clefs_emitted.saturating_add(1);
        } else {
            let entry = clef_change_counts.entry(ev.clef.kind).or_insert(0usize);
            *entry = (*entry).saturating_add(1);
        }
    }

    let mut sorted_notes = spec.notes.clone();
    sorted_notes.sort_by_key(|n| (n.tick, n.note_id));
    for note in &sorted_notes {
        if note.tick >= spec.ticks_per_measure {
            return Err(MidMeasureClefError::NoteTickOutOfRange {
                note_id: note.note_id,
                tick: note.tick,
                ticks_per_measure: spec.ticks_per_measure,
            });
        }
        if !note.base_x_sp.is_finite()
            || !note.notehead_width_sp.is_finite()
            || note.notehead_width_sp <= 0.0
            || !note.accidental_width_sp.is_finite()
            || note.accidental_width_sp < 0.0
        {
            return Err(MidMeasureClefError::InvalidNoteGeometry {
                note_id: note.note_id,
            });
        }
    }

    let mut engraved_clefs = Vec::new();
    let mut cumulative_shift_sp = 0.0;
    let mut change_idx = 0usize;
    let mut resolved_notes = Vec::with_capacity(sorted_notes.len());
    let mut max_ledger_without = 0usize;
    let mut max_ledger_with = 0usize;
    let mut last_note_right_sp = 0.0;
    let mut has_previous_note = false;

    for note in &sorted_notes {
        while change_idx < sorted_changes.len() && sorted_changes[change_idx].tick <= note.tick {
            let ev = sorted_changes[change_idx];
            if ev.placement == ClefChangePlacement::MidMeasure {
                let raw_anchor_x = note.base_x_sp - note.accidental_width_sp + cumulative_shift_sp;
                let x_start_sp = if has_previous_note {
                    raw_anchor_x.max(last_note_right_sp)
                } else {
                    raw_anchor_x.max(0.0)
                };
                let glyph = build_engraved_clef_glyph(ev, spec.metrics, x_start_sp);
                let required_note_left = glyph.x_end_sp + spec.metrics.min_note_gap_sp;
                let current_note_left =
                    note.base_x_sp - note.accidental_width_sp + cumulative_shift_sp;
                if current_note_left < required_note_left {
                    cumulative_shift_sp += required_note_left - current_note_left;
                }
                engraved_clefs.push(glyph);
            } else if ev.placement == ClefChangePlacement::MeasureStart {
                let glyph = build_engraved_clef_glyph(ev, spec.metrics, 0.0);
                engraved_clefs.push(glyph);
            }
            change_idx = change_idx.saturating_add(1);
        }

        let current_clef = active_clef_spans
            .range(..=note.tick)
            .next_back()
            .map(|(_, c)| *c)
            .unwrap_or(spec.initial_clef);

        let without_place = compute_pitch_staff_placement(note.sounding_pitch, spec.initial_clef);
        max_ledger_without = max_ledger_without.max(without_place.ledger_count);

        let placement = compute_pitch_staff_placement(note.sounding_pitch, current_clef);
        max_ledger_with = max_ledger_with.max(placement.ledger_count);

        let resolved_x_sp = note.base_x_sp + cumulative_shift_sp;
        let visual_left_sp = resolved_x_sp - note.accidental_width_sp;
        let visual_right_sp = resolved_x_sp + note.notehead_width_sp;
        let staff_y_sp = f64::from(placement.staff_pos) * 0.5;

        last_note_right_sp = visual_right_sp;
        has_previous_note = true;

        resolved_notes.push(ResolvedNotePosition {
            note_id: note.note_id,
            tick: note.tick,
            active_clef: current_clef,
            placement,
            base_x_sp: note.base_x_sp,
            resolved_x_sp,
            shift_x_sp: cumulative_shift_sp,
            visual_left_sp,
            visual_right_sp,
            staff_y_sp,
        });
    }

    while change_idx < sorted_changes.len() {
        let ev = sorted_changes[change_idx];
        let x_start_sp = if has_previous_note {
            last_note_right_sp + spec.metrics.min_note_gap_sp
        } else {
            cumulative_shift_sp
        };
        let glyph = build_engraved_clef_glyph(ev, spec.metrics, x_start_sp);
        if ev.placement == ClefChangePlacement::MidMeasure
            || ev.placement == ClefChangePlacement::CourtesyEndOfMeasure
        {
            cumulative_shift_sp += glyph.advance_sp;
        }
        engraved_clefs.push(glyph);
        change_idx = change_idx.saturating_add(1);
    }

    Ok(MidMeasureClefPlan {
        measure_index: spec.measure_index,
        active_clef_spans,
        engraved_clefs,
        resolved_notes,
        total_extra_advance_sp: cumulative_shift_sp,
        courtesy_clefs_emitted,
        max_ledger_lines_without_changes: max_ledger_without,
        max_ledger_lines_with_changes: max_ledger_with,
        clef_change_counts,
    })
}

impl MidMeasureClefPlan {
    pub fn check_no_overlap(&self) -> Result<(), MidMeasureClefError> {
        for glyph in &self.engraved_clefs {
            if glyph.placement != ClefChangePlacement::MidMeasure {
                continue;
            }
            for note in &self.resolved_notes {
                let overlap = glyph.x_glyph_end_sp.min(note.visual_right_sp)
                    - glyph.x_glyph_start_sp.max(note.visual_left_sp);
                if overlap > 1.0e-6 {
                    return Err(MidMeasureClefError::ClefNoteOverlap {
                        clef_tick: glyph.tick,
                        note_id: note.note_id,
                        overlap_sp: overlap,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn active_clef_at(&self, tick: u64) -> Option<ClefSpec> {
        self.active_clef_spans
            .range(..=tick)
            .next_back()
            .map(|(_, c)| *c)
    }
}

pub fn suggest_optimal_clef_for_pitches(pitches: &[DiatonicPitch]) -> ClefSpec {
    if pitches.is_empty() {
        return ClefSpec::treble();
    }
    let mut best_clef = ClefSpec::treble();
    let mut best_score = usize::MAX;
    for kind in ClefKind::all_kinds() {
        for shift in OctaveShiftKind::all_shifts() {
            let candidate = ClefSpec::new(kind, shift);
            let mut ledger_sum = 0usize;
            for pitch in pitches {
                let placement = compute_pitch_staff_placement(*pitch, candidate);
                ledger_sum = ledger_sum.saturating_add(placement.ledger_count);
            }
            let shift_penalty: usize = match shift {
                OctaveShiftKind::None => 0,
                OctaveShiftKind::OttavaAlta | OctaveShiftKind::OttavaBassa => 1,
                OctaveShiftKind::QuindicesimaAlta | OctaveShiftKind::QuindicesimaBassa => 2,
            };
            let clef_order_penalty: usize = match kind {
                ClefKind::Treble => 0,
                ClefKind::Bass => 0,
                ClefKind::Alto => 1,
                ClefKind::Tenor => 1,
            };
            let total = ledger_sum
                .saturating_mul(10)
                .saturating_add(shift_penalty.saturating_mul(3))
                .saturating_add(clef_order_penalty);
            if total < best_score {
                best_score = total;
                best_clef = candidate;
            }
        }
    }
    best_clef
}

#[cfg(test)]
mod tests;
