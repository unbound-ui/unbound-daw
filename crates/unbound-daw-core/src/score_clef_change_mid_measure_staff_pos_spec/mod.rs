use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_STAFF_SPACE_MM: f64 = 1.75;
const DEFAULT_MID_MEASURE_SCALE: f64 = 0.75;
const DEFAULT_COURTESY_SCALE: f64 = 0.68;
const MIN_SCALE_RATIO: f64 = 0.50;
const MAX_SCALE_RATIO: f64 = 1.00;
const TOP_LINE_STEP: i32 = 8;
const MIDDLE_LINE_STEP: i32 = 4;
const BOTTOM_LINE_STEP: i32 = 0;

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
    pub fn as_index(self) -> i32 {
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DiatonicPitch {
    pub octave: i8,
    pub letter: DiatonicLetter,
}

impl DiatonicPitch {
    pub fn new(octave: i8, letter: DiatonicLetter) -> Self {
        Self { octave, letter }
    }

    pub fn diatonic_index(self) -> i32 {
        i32::from(self.octave) * 7 + self.letter.as_index()
    }

    pub fn from_diatonic_index(index: i32) -> Self {
        let octave = index.div_euclid(7) as i8;
        let letter = DiatonicLetter::from_index(index);
        Self { octave, letter }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefKind {
    Treble,
    Treble8vaUp,
    Treble8vbDown,
    Bass,
    Bass8vaUp,
    Bass8vbDown,
    Alto,
    Tenor,
}

impl ClefKind {
    pub fn all() -> [Self; 8] {
        [
            Self::Treble,
            Self::Treble8vaUp,
            Self::Treble8vbDown,
            Self::Bass,
            Self::Bass8vaUp,
            Self::Bass8vbDown,
            Self::Alto,
            Self::Tenor,
        ]
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::Treble8vaUp => "高音高八度谱号",
            Self::Treble8vbDown => "高音低八度谱号",
            Self::Bass => "低音谱号",
            Self::Bass8vaUp => "低音高八度谱号",
            Self::Bass8vbDown => "低音低八度谱号",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
        }
    }

    pub fn anchor_line_number(self) -> u8 {
        match self {
            Self::Treble | Self::Treble8vaUp | Self::Treble8vbDown => 2,
            Self::Bass | Self::Bass8vaUp | Self::Bass8vbDown => 4,
            Self::Alto => 3,
            Self::Tenor => 4,
        }
    }

    pub fn anchor_staff_step(self) -> i32 {
        i32::from(self.anchor_line_number().saturating_sub(1)) * 2
    }

    pub fn octave_shift(self) -> i8 {
        match self {
            Self::Treble8vaUp | Self::Bass8vaUp => 1,
            Self::Treble8vbDown | Self::Bass8vbDown => -1,
            Self::Treble | Self::Bass | Self::Alto | Self::Tenor => 0,
        }
    }

    pub fn bottom_line_diatonic_index(self) -> i32 {
        match self {
            Self::Treble => 30,
            Self::Treble8vaUp => 37,
            Self::Treble8vbDown => 23,
            Self::Bass => 18,
            Self::Bass8vaUp => 25,
            Self::Bass8vbDown => 11,
            Self::Alto => 24,
            Self::Tenor => 22,
        }
    }

    pub fn middle_line_pitch(self) -> DiatonicPitch {
        DiatonicPitch::from_diatonic_index(self.bottom_line_diatonic_index() + MIDDLE_LINE_STEP)
    }

    pub fn staff_step_for_pitch(self, pitch: DiatonicPitch) -> i32 {
        pitch.diatonic_index() - self.bottom_line_diatonic_index()
    }

    pub fn base_width_sp(self) -> f64 {
        match self {
            Self::Treble | Self::Treble8vaUp | Self::Treble8vbDown => 2.85,
            Self::Bass | Self::Bass8vaUp | Self::Bass8vbDown => 2.55,
            Self::Alto | Self::Tenor => 2.65,
        }
    }

    pub fn octave_numeral_position(self) -> OctaveNumeralPosition {
        match self {
            Self::Treble8vaUp | Self::Bass8vaUp => OctaveNumeralPosition::Above,
            Self::Treble8vbDown | Self::Bass8vbDown => OctaveNumeralPosition::Below,
            Self::Treble | Self::Bass | Self::Alto | Self::Tenor => OctaveNumeralPosition::None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OctaveNumeralPosition {
    None,
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefPlacementKind {
    MeasureStart,
    MidMeasure,
    BeforeBarlineCourtesy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClefPreviewPolicy {
    pub mid_measure_scale: f64,
    pub courtesy_scale: f64,
    pub leading_padding_sp: f64,
    pub trailing_padding_sp: f64,
    pub courtesy_parenthesized: bool,
    pub staff_space_mm: f64,
}

impl Default for ClefPreviewPolicy {
    fn default() -> Self {
        Self {
            mid_measure_scale: DEFAULT_MID_MEASURE_SCALE,
            courtesy_scale: DEFAULT_COURTESY_SCALE,
            leading_padding_sp: 0.65,
            trailing_padding_sp: 0.55,
            courtesy_parenthesized: true,
            staff_space_mm: DEFAULT_STAFF_SPACE_MM,
        }
    }
}

impl ClefPreviewPolicy {
    pub fn validate(&self) -> Result<(), ClefChangeSpecError> {
        if !is_valid_scale(self.mid_measure_scale) || !is_valid_scale(self.courtesy_scale) {
            return Err(ClefChangeSpecError::InvalidScaleRatio);
        }
        if !self.staff_space_mm.is_finite() || self.staff_space_mm <= 0.0 {
            return Err(ClefChangeSpecError::InvalidStaffSpace);
        }
        if !self.leading_padding_sp.is_finite()
            || self.leading_padding_sp < 0.0
            || !self.trailing_padding_sp.is_finite()
            || self.trailing_padding_sp < 0.0
        {
            return Err(ClefChangeSpecError::InvalidPadding);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClefGlyphMetrics {
    pub clef: ClefKind,
    pub placement: ClefPlacementKind,
    pub scale_ratio: f64,
    pub width_sp: f64,
    pub leading_padding_sp: f64,
    pub trailing_padding_sp: f64,
    pub total_advance_sp: f64,
    pub anchor_line_y_from_top_sp: f64,
    pub parenthesized: bool,
    pub octave_numeral_position: OctaveNumeralPosition,
}

impl ClefGlyphMetrics {
    pub fn for_placement(
        clef: ClefKind,
        placement: ClefPlacementKind,
        scale_override: Option<f64>,
        policy: &ClefPreviewPolicy,
    ) -> Result<Self, ClefChangeSpecError> {
        policy.validate()?;
        let default_scale = match placement {
            ClefPlacementKind::MeasureStart => 1.0,
            ClefPlacementKind::MidMeasure => policy.mid_measure_scale,
            ClefPlacementKind::BeforeBarlineCourtesy => policy.courtesy_scale,
        };
        let scale_ratio = scale_override.unwrap_or(default_scale);
        if !is_valid_scale(scale_ratio) {
            return Err(ClefChangeSpecError::InvalidScaleRatio);
        }
        let parenthesized = match placement {
            ClefPlacementKind::BeforeBarlineCourtesy => policy.courtesy_parenthesized,
            ClefPlacementKind::MeasureStart | ClefPlacementKind::MidMeasure => false,
        };
        let paren_extra_sp = if parenthesized {
            0.85 * scale_ratio
        } else {
            0.0
        };
        let width_sp = clef.base_width_sp() * scale_ratio;
        let leading_padding_sp = match placement {
            ClefPlacementKind::MeasureStart => 0.35,
            ClefPlacementKind::MidMeasure => policy.leading_padding_sp,
            ClefPlacementKind::BeforeBarlineCourtesy => policy.leading_padding_sp * 0.85,
        };
        let trailing_padding_sp = match placement {
            ClefPlacementKind::MeasureStart => 0.65,
            ClefPlacementKind::MidMeasure => policy.trailing_padding_sp,
            ClefPlacementKind::BeforeBarlineCourtesy => policy.trailing_padding_sp * 0.70,
        };
        let total_advance_sp = leading_padding_sp + width_sp + paren_extra_sp + trailing_padding_sp;
        let anchor_line_y_from_top_sp = f64::from(TOP_LINE_STEP - clef.anchor_staff_step()) * 0.5;
        Ok(Self {
            clef,
            placement,
            scale_ratio,
            width_sp,
            leading_padding_sp,
            trailing_padding_sp,
            total_advance_sp,
            anchor_line_y_from_top_sp,
            parenthesized,
            octave_numeral_position: clef.octave_numeral_position(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidMeasureClefChange {
    pub change_id: u64,
    pub staff_index: u16,
    pub measure_index: u32,
    pub tick_in_measure: u32,
    pub ticks_per_measure: u32,
    pub target_clef: ClefKind,
    pub is_courtesy: bool,
    pub scale_override: Option<f64>,
}

impl MidMeasureClefChange {
    pub fn placement_kind(&self) -> ClefPlacementKind {
        if self.is_courtesy || self.tick_in_measure == self.ticks_per_measure {
            ClefPlacementKind::BeforeBarlineCourtesy
        } else if self.tick_in_measure == 0 {
            ClefPlacementKind::MeasureStart
        } else {
            ClefPlacementKind::MidMeasure
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotePositionInput {
    pub note_id: u64,
    pub staff_index: u16,
    pub measure_index: u32,
    pub tick_in_measure: u32,
    pub pitch: DiatonicPitch,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaffCoordinate {
    pub clef: ClefKind,
    pub staff_step: i32,
    pub y_from_top_sp: f64,
    pub y_from_bottom_sp: f64,
    pub y_from_top_mm: f64,
    pub ledger_lines_above: u8,
    pub ledger_lines_below: u8,
    pub total_ledger_lines: u8,
    pub in_staff: bool,
    pub stem_direction: StemDirection,
}

impl StaffCoordinate {
    pub fn compute(clef: ClefKind, pitch: DiatonicPitch, staff_space_mm: f64) -> Self {
        let staff_step = clef.staff_step_for_pitch(pitch);
        let y_from_top_sp = f64::from(TOP_LINE_STEP - staff_step) * 0.5;
        let y_from_bottom_sp = f64::from(staff_step) * 0.5;
        let y_from_top_mm = y_from_top_sp * staff_space_mm;
        let ledger_lines_above = if staff_step > TOP_LINE_STEP {
            ((staff_step - TOP_LINE_STEP) / 2) as u8
        } else {
            0
        };
        let ledger_lines_below = if staff_step < BOTTOM_LINE_STEP {
            ((BOTTOM_LINE_STEP - staff_step) / 2) as u8
        } else {
            0
        };
        let total_ledger_lines = ledger_lines_above.saturating_add(ledger_lines_below);
        let in_staff = (BOTTOM_LINE_STEP..=TOP_LINE_STEP).contains(&staff_step);
        let stem_direction = if staff_step >= MIDDLE_LINE_STEP {
            StemDirection::Down
        } else {
            StemDirection::Up
        };
        Self {
            clef,
            staff_step,
            y_from_top_sp,
            y_from_bottom_sp,
            y_from_top_mm,
            ledger_lines_above,
            ledger_lines_below,
            total_ledger_lines,
            in_staff,
            stem_direction,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecalculatedNotePosition {
    pub note_id: u64,
    pub staff_index: u16,
    pub measure_index: u32,
    pub tick_in_measure: u32,
    pub pitch: DiatonicPitch,
    pub baseline_coord: StaffCoordinate,
    pub active_coord: StaffCoordinate,
    pub step_delta: i32,
    pub clef_changed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CourtesyPreviewMarker {
    pub measure_index: u32,
    pub staff_index: u16,
    pub upcoming_clef: ClefKind,
    pub glyph: ClefGlyphMetrics,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClefRecalcSummary {
    pub total_notes: usize,
    pub repositioned_notes: usize,
    pub mid_measure_change_count: usize,
    pub courtesy_preview_count: usize,
    pub max_ledger_before: u8,
    pub max_ledger_after: u8,
    pub max_abs_step_delta: i32,
    pub active_change_ids: BTreeSet<u64>,
    pub changes_by_measure: BTreeMap<u32, Vec<ClefGlyphMetrics>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClefRecalcReport {
    pub positions: Vec<RecalculatedNotePosition>,
    pub courtesy_previews: Vec<CourtesyPreviewMarker>,
    pub summary: ClefRecalcSummary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClefChangeSpecError {
    ZeroTicksPerMeasure,
    TickOutOfMeasure {
        measure_index: u32,
        tick: u32,
        max_tick: u32,
    },
    DuplicateChangeId {
        change_id: u64,
    },
    InvalidScaleRatio,
    InvalidStaffSpace,
    InvalidPadding,
    ConflictingClefAtSameTick {
        measure_index: u32,
        tick_in_measure: u32,
    },
    EmptyNoteBatch,
    StaffMismatch {
        expected: u16,
        actual: u16,
    },
}

impl fmt::Display for ClefChangeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroTicksPerMeasure => write!(f, "每小节拍点总数必须大于零"),
            Self::TickOutOfMeasure {
                measure_index,
                tick,
                max_tick,
            } => write!(
                f,
                "第 {measure_index} 小节换谱号位置 {tick} 超出小节上限 {max_tick}"
            ),
            Self::DuplicateChangeId { change_id } => {
                write!(f, "检测到重复的换谱号事件编号 {change_id}")
            }
            Self::InvalidScaleRatio => {
                write!(f, "谱号缩放比例必须为有限数值且位于 0.50 至 1.00 之间")
            }
            Self::InvalidStaffSpace => write!(f, "五线谱线距必须为大于零的有限数值"),
            Self::InvalidPadding => write!(f, "谱号前后留白必须为非负有限数值"),
            Self::ConflictingClefAtSameTick {
                measure_index,
                tick_in_measure,
            } => write!(
                f,
                "第 {measure_index} 小节位置 {tick_in_measure} 存在冲突的换谱号事件"
            ),
            Self::EmptyNoteBatch => write!(f, "待重算音符列表不能为空"),
            Self::StaffMismatch { expected, actual } => {
                write!(f, "谱表索引不匹配：预期 {expected}，实际 {actual}")
            }
        }
    }
}

impl std::error::Error for ClefChangeSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ClefTimelinePlan {
    pub staff_index: u16,
    pub initial_clef: ClefKind,
    pub policy: ClefPreviewPolicy,
    pub ordered_changes: Vec<MidMeasureClefChange>,
}

impl ClefTimelinePlan {
    pub fn build(
        staff_index: u16,
        initial_clef: ClefKind,
        changes: &[MidMeasureClefChange],
        policy: ClefPreviewPolicy,
    ) -> Result<Self, ClefChangeSpecError> {
        policy.validate()?;
        let mut seen_ids = BTreeSet::new();
        let mut seen_positions = BTreeMap::<(u32, u32, bool), ClefKind>::new();
        let mut ordered = Vec::with_capacity(changes.len());
        for change in changes {
            if change.staff_index != staff_index {
                return Err(ClefChangeSpecError::StaffMismatch {
                    expected: staff_index,
                    actual: change.staff_index,
                });
            }
            if change.ticks_per_measure == 0 {
                return Err(ClefChangeSpecError::ZeroTicksPerMeasure);
            }
            if change.tick_in_measure > change.ticks_per_measure {
                return Err(ClefChangeSpecError::TickOutOfMeasure {
                    measure_index: change.measure_index,
                    tick: change.tick_in_measure,
                    max_tick: change.ticks_per_measure,
                });
            }
            if let Some(scale) = change.scale_override
                && !is_valid_scale(scale)
            {
                return Err(ClefChangeSpecError::InvalidScaleRatio);
            }
            if !seen_ids.insert(change.change_id) {
                return Err(ClefChangeSpecError::DuplicateChangeId {
                    change_id: change.change_id,
                });
            }
            let key = (
                change.measure_index,
                change.tick_in_measure,
                change.is_courtesy,
            );
            if let Some(existing) = seen_positions.get(&key) {
                if *existing != change.target_clef {
                    return Err(ClefChangeSpecError::ConflictingClefAtSameTick {
                        measure_index: change.measure_index,
                        tick_in_measure: change.tick_in_measure,
                    });
                }
                continue;
            }
            seen_positions.insert(key, change.target_clef);
            ordered.push(*change);
        }
        ordered.sort_by_key(|c| (c.measure_index, c.tick_in_measure, c.change_id));
        Ok(Self {
            staff_index,
            initial_clef,
            policy,
            ordered_changes: ordered,
        })
    }

    pub fn active_clef_at(&self, measure_index: u32, tick_in_measure: u32) -> ClefKind {
        let mut current = self.initial_clef;
        for change in &self.ordered_changes {
            if change.is_courtesy {
                continue;
            }
            if (change.measure_index, change.tick_in_measure) <= (measure_index, tick_in_measure) {
                current = change.target_clef;
            } else {
                break;
            }
        }
        current
    }

    pub fn recalculate_notes(
        &self,
        notes: &[NotePositionInput],
        system_end_measures: &BTreeSet<u32>,
    ) -> Result<ClefRecalcReport, ClefChangeSpecError> {
        if notes.is_empty() {
            return Err(ClefChangeSpecError::EmptyNoteBatch);
        }
        let mut positions = Vec::with_capacity(notes.len());
        let mut repositioned_notes = 0usize;
        let mut max_ledger_before = 0u8;
        let mut max_ledger_after = 0u8;
        let mut max_abs_step_delta = 0i32;

        for note in notes {
            if note.staff_index != self.staff_index {
                return Err(ClefChangeSpecError::StaffMismatch {
                    expected: self.staff_index,
                    actual: note.staff_index,
                });
            }
            let active_clef = self.active_clef_at(note.measure_index, note.tick_in_measure);
            let baseline_coord =
                StaffCoordinate::compute(self.initial_clef, note.pitch, self.policy.staff_space_mm);
            let active_coord =
                StaffCoordinate::compute(active_clef, note.pitch, self.policy.staff_space_mm);
            let step_delta = active_coord.staff_step - baseline_coord.staff_step;
            let clef_changed = active_clef != self.initial_clef;
            if clef_changed {
                repositioned_notes += 1;
            }
            if baseline_coord.total_ledger_lines > max_ledger_before {
                max_ledger_before = baseline_coord.total_ledger_lines;
            }
            if active_coord.total_ledger_lines > max_ledger_after {
                max_ledger_after = active_coord.total_ledger_lines;
            }
            let abs_delta = step_delta.abs();
            if abs_delta > max_abs_step_delta {
                max_abs_step_delta = abs_delta;
            }
            positions.push(RecalculatedNotePosition {
                note_id: note.note_id,
                staff_index: note.staff_index,
                measure_index: note.measure_index,
                tick_in_measure: note.tick_in_measure,
                pitch: note.pitch,
                baseline_coord,
                active_coord,
                step_delta,
                clef_changed,
            });
        }

        let mut active_change_ids = BTreeSet::new();
        let mut changes_by_measure = BTreeMap::<u32, Vec<ClefGlyphMetrics>>::new();
        let mut mid_measure_change_count = 0usize;
        let mut courtesy_previews = Vec::new();

        for change in &self.ordered_changes {
            let placement = change.placement_kind();
            let glyph = ClefGlyphMetrics::for_placement(
                change.target_clef,
                placement,
                change.scale_override,
                &self.policy,
            )?;
            active_change_ids.insert(change.change_id);
            if placement == ClefPlacementKind::MidMeasure {
                mid_measure_change_count += 1;
            }
            if placement == ClefPlacementKind::BeforeBarlineCourtesy {
                courtesy_previews.push(CourtesyPreviewMarker {
                    measure_index: change.measure_index,
                    staff_index: self.staff_index,
                    upcoming_clef: change.target_clef,
                    glyph,
                });
            }
            changes_by_measure
                .entry(change.measure_index)
                .or_default()
                .push(glyph);
        }

        let mut existing_courtesy_measures = BTreeSet::new();
        for marker in &courtesy_previews {
            existing_courtesy_measures.insert(marker.measure_index);
        }

        for &end_measure in system_end_measures {
            if existing_courtesy_measures.contains(&end_measure) {
                continue;
            }
            let end_clef = self.active_clef_at(end_measure, u32::MAX);
            let next_start_clef = self.active_clef_at(end_measure.saturating_add(1), 0);
            if next_start_clef != end_clef {
                let glyph = ClefGlyphMetrics::for_placement(
                    next_start_clef,
                    ClefPlacementKind::BeforeBarlineCourtesy,
                    None,
                    &self.policy,
                )?;
                courtesy_previews.push(CourtesyPreviewMarker {
                    measure_index: end_measure,
                    staff_index: self.staff_index,
                    upcoming_clef: next_start_clef,
                    glyph,
                });
                changes_by_measure
                    .entry(end_measure)
                    .or_default()
                    .push(glyph);
            }
        }

        courtesy_previews.sort_by_key(|m| m.measure_index);
        let courtesy_preview_count = courtesy_previews.len();

        Ok(ClefRecalcReport {
            positions,
            courtesy_previews,
            summary: ClefRecalcSummary {
                total_notes: notes.len(),
                repositioned_notes,
                mid_measure_change_count,
                courtesy_preview_count,
                max_ledger_before,
                max_ledger_after,
                max_abs_step_delta,
                active_change_ids,
                changes_by_measure,
            },
        })
    }
}

pub fn recommend_best_clef(pitches: &[DiatonicPitch]) -> Option<ClefKind> {
    if pitches.is_empty() {
        return None;
    }
    let mut best_clef = ClefKind::Treble;
    let mut best_score = i64::MAX;
    for clef in ClefKind::all() {
        let mut ledger_sum = 0i64;
        let mut distance_sum = 0i64;
        for &pitch in pitches {
            let coord = StaffCoordinate::compute(clef, pitch, DEFAULT_STAFF_SPACE_MM);
            ledger_sum += i64::from(coord.total_ledger_lines);
            distance_sum += i64::from((coord.staff_step - MIDDLE_LINE_STEP).abs());
        }
        let score = ledger_sum * 100 + distance_sum;
        if score < best_score {
            best_score = score;
            best_clef = clef;
        }
    }
    Some(best_clef)
}

fn is_valid_scale(scale: f64) -> bool {
    scale.is_finite() && (MIN_SCALE_RATIO..=MAX_SCALE_RATIO).contains(&scale)
}

#[cfg(test)]
mod tests;
