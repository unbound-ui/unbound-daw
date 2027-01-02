use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_STAFF_STEP_SP: f64 = 0.5;
const DEFAULT_WAVE_SEGMENT_HEIGHT_SP: f64 = 1.0;
const DEFAULT_WAVY_GLYPH_WIDTH_SP: f64 = 0.72;
const DEFAULT_STRAIGHT_ARROW_WIDTH_SP: f64 = 0.58;
const DEFAULT_BRACKET_STROKE_WIDTH_SP: f64 = 0.16;
const DEFAULT_BRACKET_HOOK_WIDTH_SP: f64 = 0.65;
const DEFAULT_ARROW_HEAD_WIDTH_SP: f64 = 0.76;
const DEFAULT_ARROW_HEAD_HEIGHT_SP: f64 = 0.85;
const DEFAULT_TOP_OVERHANG_SP: f64 = 0.55;
const DEFAULT_BOTTOM_OVERHANG_SP: f64 = 0.55;
const DEFAULT_ARROW_TIP_EXTENSION_SP: f64 = 0.45;
const DEFAULT_BRACKET_OVERHANG_SP: f64 = 0.60;
const DEFAULT_MIN_SPAN_HEIGHT_SP: f64 = 2.0;
const DEFAULT_BASE_GAP_FROM_NOTEHEAD_SP: f64 = 0.60;
const DEFAULT_ACCIDENTAL_CLEARANCE_SP: f64 = 0.45;
const DEFAULT_LEDGER_CLEARANCE_SP: f64 = 0.35;
const DEFAULT_PREVIOUS_COLUMN_CLEARANCE_SP: f64 = 0.50;
const DEFAULT_VERTICAL_COLLISION_PAD_SP: f64 = 0.25;
const DEFAULT_MIN_SOUNDING_DURATION_TICKS: u64 = 30;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 400.0;
const EPSILON_SP: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpeggioMarkKind {
    WavyAscending,
    WavyDescending,
    NonArpeggioBracket,
    StraightArrowAscending,
    StraightArrowDescending,
}

impl ArpeggioMarkKind {
    pub fn is_rolled(self) -> bool {
        !matches!(self, Self::NonArpeggioBracket)
    }

    pub fn is_descending(self) -> bool {
        matches!(self, Self::WavyDescending | Self::StraightArrowDescending)
    }

    pub fn is_wavy(self) -> bool {
        matches!(self, Self::WavyAscending | Self::WavyDescending)
    }

    pub fn default_has_arrow(self) -> bool {
        matches!(
            self,
            Self::WavyDescending | Self::StraightArrowAscending | Self::StraightArrowDescending
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpeggioArrowDirection {
    Upward,
    Downward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossStaffSpanMode {
    SingleStaff,
    GrandStaffUnified,
    GrandStaffSplitPerStaff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SplitStaffPlaybackSync {
    SimultaneousPerStaff,
    SequentialByDirection,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ArpeggioRollTimingMode {
    BeatFractionRatio {
        beat_fraction: f64,
    },
    FixedStepMilliseconds {
        step_ms: f64,
        max_beat_fraction: f64,
    },
    TempoAdaptive {
        base_step_ms: f64,
        min_total_ms: f64,
        max_beat_fraction: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RollSpreadCurve {
    Linear,
    Accelerando,
    Ritardando,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RollStartAnchor {
    OnBeat,
    BeforeBeat,
    CenteredOnBeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RollTailAlignmentPolicy {
    AlignAllTailsToChordEnd,
    PreserveOriginalDuration,
    SustainToCeilingTick { ceiling_tick: u64 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArpeggioSpecError {
    EmptyChordNotes,
    DuplicateNoteId {
        note_id: u64,
    },
    MissingStaffLayout {
        staff_index: u8,
    },
    InvalidStaffLayout {
        staff_index: u8,
    },
    SingleStaffModeMultipleStaves {
        staff_count: usize,
    },
    NonFiniteMetric {
        field_name: &'static str,
    },
    InvalidMetricRange {
        field_name: &'static str,
    },
    InvalidAccidentalObstacle {
        column_index: u16,
    },
    InvalidTempoBpm {
        tempo_bpm: f64,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidBeatUnitTicks {
        beat_unit_ticks: u64,
    },
    InvalidNoteDuration {
        note_id: u64,
    },
    InvalidTimingParameter {
        field_name: &'static str,
    },
    InvalidSustainCeiling {
        ceiling_tick: u64,
        chord_start_tick: u64,
    },
}

impl fmt::Display for ArpeggioSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChordNotes => write!(f, "和弦音符列表为空，无法计算琶音排版与回放偏移"),
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复的音符编号 {}，和弦输入不合法", note_id)
            }
            Self::MissingStaffLayout { staff_index } => {
                write!(f, "缺少谱表索引 {} 的垂直坐标定义", staff_index)
            }
            Self::InvalidStaffLayout { staff_index } => {
                write!(f, "谱表索引 {} 的垂直坐标不是有效有限数值", staff_index)
            }
            Self::SingleStaffModeMultipleStaves { staff_count } => write!(
                f,
                "单谱表模式不允许包含多张谱表，当前检测到 {} 张谱表",
                staff_count
            ),
            Self::NonFiniteMetric { field_name } => {
                write!(f, "排版度量参数 {} 包含非有限数值", field_name)
            }
            Self::InvalidMetricRange { field_name } => {
                write!(f, "排版度量参数 {} 超出允许的有效范围", field_name)
            }
            Self::InvalidAccidentalObstacle { column_index } => write!(
                f,
                "第 {} 列前置变音记号包围盒坐标无效或存在倒置",
                column_index
            ),
            Self::InvalidTempoBpm { tempo_bpm } => {
                write!(f, "拍速 {} 超出允许范围（20.0 至 400.0 BPM）", tempo_bpm)
            }
            Self::InvalidPpq { ppq } => write!(f, "每拍脉冲数 {} 必须大于零", ppq),
            Self::InvalidBeatUnitTicks { beat_unit_ticks } => {
                write!(f, "拍单位时值 {} 必须大于零", beat_unit_ticks)
            }
            Self::InvalidNoteDuration { note_id } => {
                write!(f, "音符编号 {} 的基础时值必须大于零", note_id)
            }
            Self::InvalidTimingParameter { field_name } => {
                write!(f, "滚动和弦回放参数 {} 不在有效范围内", field_name)
            }
            Self::InvalidSustainCeiling {
                ceiling_tick,
                chord_start_tick,
            } => write!(
                f,
                "延留上限时刻 {} 必须大于和弦起始时刻 {}",
                ceiling_tick, chord_start_tick
            ),
        }
    }
}

impl std::error::Error for ArpeggioSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArpeggioEngravingMetrics {
    pub wave_segment_height_sp: f64,
    pub wavy_glyph_width_sp: f64,
    pub straight_arrow_width_sp: f64,
    pub bracket_stroke_width_sp: f64,
    pub bracket_hook_width_sp: f64,
    pub arrow_head_width_sp: f64,
    pub arrow_head_height_sp: f64,
    pub top_overhang_sp: f64,
    pub bottom_overhang_sp: f64,
    pub arrow_tip_extension_sp: f64,
    pub bracket_overhang_sp: f64,
    pub min_span_height_sp: f64,
    pub base_gap_from_notehead_sp: f64,
    pub accidental_clearance_sp: f64,
    pub ledger_clearance_sp: f64,
    pub previous_column_clearance_sp: f64,
    pub vertical_collision_pad_sp: f64,
}

impl Default for ArpeggioEngravingMetrics {
    fn default() -> Self {
        Self {
            wave_segment_height_sp: DEFAULT_WAVE_SEGMENT_HEIGHT_SP,
            wavy_glyph_width_sp: DEFAULT_WAVY_GLYPH_WIDTH_SP,
            straight_arrow_width_sp: DEFAULT_STRAIGHT_ARROW_WIDTH_SP,
            bracket_stroke_width_sp: DEFAULT_BRACKET_STROKE_WIDTH_SP,
            bracket_hook_width_sp: DEFAULT_BRACKET_HOOK_WIDTH_SP,
            arrow_head_width_sp: DEFAULT_ARROW_HEAD_WIDTH_SP,
            arrow_head_height_sp: DEFAULT_ARROW_HEAD_HEIGHT_SP,
            top_overhang_sp: DEFAULT_TOP_OVERHANG_SP,
            bottom_overhang_sp: DEFAULT_BOTTOM_OVERHANG_SP,
            arrow_tip_extension_sp: DEFAULT_ARROW_TIP_EXTENSION_SP,
            bracket_overhang_sp: DEFAULT_BRACKET_OVERHANG_SP,
            min_span_height_sp: DEFAULT_MIN_SPAN_HEIGHT_SP,
            base_gap_from_notehead_sp: DEFAULT_BASE_GAP_FROM_NOTEHEAD_SP,
            accidental_clearance_sp: DEFAULT_ACCIDENTAL_CLEARANCE_SP,
            ledger_clearance_sp: DEFAULT_LEDGER_CLEARANCE_SP,
            previous_column_clearance_sp: DEFAULT_PREVIOUS_COLUMN_CLEARANCE_SP,
            vertical_collision_pad_sp: DEFAULT_VERTICAL_COLLISION_PAD_SP,
        }
    }
}

impl ArpeggioEngravingMetrics {
    pub fn validate(&self) -> Result<(), ArpeggioSpecError> {
        let positive_fields = [
            ("wave_segment_height_sp", self.wave_segment_height_sp),
            ("wavy_glyph_width_sp", self.wavy_glyph_width_sp),
            ("straight_arrow_width_sp", self.straight_arrow_width_sp),
            ("bracket_stroke_width_sp", self.bracket_stroke_width_sp),
            ("bracket_hook_width_sp", self.bracket_hook_width_sp),
            ("arrow_head_width_sp", self.arrow_head_width_sp),
            ("arrow_head_height_sp", self.arrow_head_height_sp),
            ("min_span_height_sp", self.min_span_height_sp),
        ];
        for (field_name, value) in positive_fields {
            if !value.is_finite() {
                return Err(ArpeggioSpecError::NonFiniteMetric { field_name });
            }
            if value <= 0.0 {
                return Err(ArpeggioSpecError::InvalidMetricRange { field_name });
            }
        }
        let non_negative_fields = [
            ("top_overhang_sp", self.top_overhang_sp),
            ("bottom_overhang_sp", self.bottom_overhang_sp),
            ("arrow_tip_extension_sp", self.arrow_tip_extension_sp),
            ("bracket_overhang_sp", self.bracket_overhang_sp),
            ("base_gap_from_notehead_sp", self.base_gap_from_notehead_sp),
            ("accidental_clearance_sp", self.accidental_clearance_sp),
            ("ledger_clearance_sp", self.ledger_clearance_sp),
            (
                "previous_column_clearance_sp",
                self.previous_column_clearance_sp,
            ),
            ("vertical_collision_pad_sp", self.vertical_collision_pad_sp),
        ];
        for (field_name, value) in non_negative_fields {
            if !value.is_finite() {
                return Err(ArpeggioSpecError::NonFiniteMetric { field_name });
            }
            if value < 0.0 {
                return Err(ArpeggioSpecError::InvalidMetricRange { field_name });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArpeggioChordNote {
    pub note_id: u64,
    pub staff_index: u8,
    pub voice_index: u8,
    pub midi_pitch: u8,
    pub pitch_step_from_middle_line: i16,
    pub notehead_left_x_sp: f64,
    pub ledger_left_x_sp: Option<f64>,
    pub base_duration_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AccidentalColumnObstacle {
    pub staff_index: u8,
    pub column_index: u16,
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub top_y_sp: f64,
    pub bottom_y_sp: f64,
}

impl AccidentalColumnObstacle {
    pub fn validate(&self) -> Result<(), ArpeggioSpecError> {
        let all_finite = self.left_x_sp.is_finite()
            && self.right_x_sp.is_finite()
            && self.top_y_sp.is_finite()
            && self.bottom_y_sp.is_finite();
        if !all_finite || self.right_x_sp < self.left_x_sp || self.bottom_y_sp < self.top_y_sp {
            return Err(ArpeggioSpecError::InvalidAccidentalObstacle {
                column_index: self.column_index,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpeggioLayoutRequest {
    pub mark_kind: ArpeggioMarkKind,
    pub show_direction_arrow: bool,
    pub span_mode: CrossStaffSpanMode,
    pub staff_middle_line_y_sp: BTreeMap<u8, f64>,
    pub notes: Vec<ArpeggioChordNote>,
    pub accidental_obstacles: Vec<AccidentalColumnObstacle>,
    pub previous_column_right_x_sp: Option<f64>,
    pub metrics: ArpeggioEngravingMetrics,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphBoundingBoxSp {
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub top_y_sp: f64,
    pub bottom_y_sp: f64,
}

impl GlyphBoundingBoxSp {
    pub fn width_sp(&self) -> f64 {
        (self.right_x_sp - self.left_x_sp).max(0.0)
    }

    pub fn height_sp(&self) -> f64 {
        (self.bottom_y_sp - self.top_y_sp).max(0.0)
    }

    pub fn overlap_area_sp(&self, other: &Self) -> f64 {
        let overlap_x =
            (self.right_x_sp.min(other.right_x_sp) - self.left_x_sp.max(other.left_x_sp)).max(0.0);
        let overlap_y =
            (self.bottom_y_sp.min(other.bottom_y_sp) - self.top_y_sp.max(other.top_y_sp)).max(0.0);
        overlap_x * overlap_y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArpeggioArrowGeometry {
    pub direction: ArpeggioArrowDirection,
    pub tip_x_sp: f64,
    pub tip_y_sp: f64,
    pub base_y_sp: f64,
    pub width_sp: f64,
    pub height_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NonArpeggioBracketGeometry {
    pub spine_x_sp: f64,
    pub hook_end_x_sp: f64,
    pub top_y_sp: f64,
    pub bottom_y_sp: f64,
    pub stroke_width_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HorizontalClearanceResult {
    pub baseline_right_x_sp: f64,
    pub resolved_right_x_sp: f64,
    pub resolved_left_x_sp: f64,
    pub retreat_offset_sp: f64,
    pub collided_accidental_count: usize,
    pub collided_ledger_count: usize,
    pub required_left_column_expansion_sp: f64,
    pub clearance_verified: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpeggioSpanSegment {
    pub mark_kind: ArpeggioMarkKind,
    pub spanned_staves: BTreeSet<u8>,
    pub note_ids: Vec<u64>,
    pub top_note_y_sp: f64,
    pub bottom_note_y_sp: f64,
    pub bridged_staff_gap_sp: f64,
    pub top_y_sp: f64,
    pub bottom_y_sp: f64,
    pub span_height_sp: f64,
    pub wave_cycle_count: u16,
    pub anchor_center_x_sp: f64,
    pub glyph_width_sp: f64,
    pub arrow_head: Option<ArpeggioArrowGeometry>,
    pub bracket_geometry: Option<NonArpeggioBracketGeometry>,
    pub clearance: HorizontalClearanceResult,
    pub bounding_box: GlyphBoundingBoxSp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpeggioLayoutResult {
    pub span_mode: CrossStaffSpanMode,
    pub segments: Vec<ArpeggioSpanSegment>,
    pub total_required_left_column_expansion_sp: f64,
    pub all_clearances_verified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RolledChordPlaybackPolicy {
    pub mark_kind: ArpeggioMarkKind,
    pub span_mode: CrossStaffSpanMode,
    pub split_staff_sync: SplitStaffPlaybackSync,
    pub tempo_bpm: f64,
    pub ppq: u32,
    pub beat_unit_ticks: u64,
    pub chord_start_tick: u64,
    pub timing_mode: ArpeggioRollTimingMode,
    pub spread_curve: RollSpreadCurve,
    pub start_anchor: RollStartAnchor,
    pub tail_alignment: RollTailAlignmentPolicy,
    pub min_sounding_duration_ticks: u64,
}

impl RolledChordPlaybackPolicy {
    pub fn default_for_mark(
        mark_kind: ArpeggioMarkKind,
        tempo_bpm: f64,
        chord_start_tick: u64,
    ) -> Self {
        Self {
            mark_kind,
            span_mode: CrossStaffSpanMode::GrandStaffUnified,
            split_staff_sync: SplitStaffPlaybackSync::SimultaneousPerStaff,
            tempo_bpm,
            ppq: 960,
            beat_unit_ticks: 960,
            chord_start_tick,
            timing_mode: ArpeggioRollTimingMode::BeatFractionRatio {
                beat_fraction: 0.25,
            },
            spread_curve: RollSpreadCurve::Linear,
            start_anchor: RollStartAnchor::OnBeat,
            tail_alignment: RollTailAlignmentPolicy::AlignAllTailsToChordEnd,
            min_sounding_duration_ticks: DEFAULT_MIN_SOUNDING_DURATION_TICKS,
        }
    }

    pub fn validate(&self) -> Result<(), ArpeggioSpecError> {
        if !self.tempo_bpm.is_finite()
            || self.tempo_bpm < MIN_TEMPO_BPM
            || self.tempo_bpm > MAX_TEMPO_BPM
        {
            return Err(ArpeggioSpecError::InvalidTempoBpm {
                tempo_bpm: self.tempo_bpm,
            });
        }
        if self.ppq == 0 {
            return Err(ArpeggioSpecError::InvalidPpq { ppq: self.ppq });
        }
        if self.beat_unit_ticks == 0 {
            return Err(ArpeggioSpecError::InvalidBeatUnitTicks {
                beat_unit_ticks: self.beat_unit_ticks,
            });
        }
        if self.min_sounding_duration_ticks == 0 {
            return Err(ArpeggioSpecError::InvalidTimingParameter {
                field_name: "min_sounding_duration_ticks",
            });
        }
        match self.timing_mode {
            ArpeggioRollTimingMode::BeatFractionRatio { beat_fraction } => {
                if !beat_fraction.is_finite() || beat_fraction <= 0.0 || beat_fraction > 1.0 {
                    return Err(ArpeggioSpecError::InvalidTimingParameter {
                        field_name: "beat_fraction",
                    });
                }
            }
            ArpeggioRollTimingMode::FixedStepMilliseconds {
                step_ms,
                max_beat_fraction,
            } => {
                if !step_ms.is_finite() || step_ms <= 0.0 {
                    return Err(ArpeggioSpecError::InvalidTimingParameter {
                        field_name: "step_ms",
                    });
                }
                if !max_beat_fraction.is_finite()
                    || max_beat_fraction <= 0.0
                    || max_beat_fraction > 1.0
                {
                    return Err(ArpeggioSpecError::InvalidTimingParameter {
                        field_name: "max_beat_fraction",
                    });
                }
            }
            ArpeggioRollTimingMode::TempoAdaptive {
                base_step_ms,
                min_total_ms,
                max_beat_fraction,
            } => {
                if !base_step_ms.is_finite() || base_step_ms <= 0.0 {
                    return Err(ArpeggioSpecError::InvalidTimingParameter {
                        field_name: "base_step_ms",
                    });
                }
                if !min_total_ms.is_finite() || min_total_ms < 0.0 {
                    return Err(ArpeggioSpecError::InvalidTimingParameter {
                        field_name: "min_total_ms",
                    });
                }
                if !max_beat_fraction.is_finite()
                    || max_beat_fraction <= 0.0
                    || max_beat_fraction > 1.0
                {
                    return Err(ArpeggioSpecError::InvalidTimingParameter {
                        field_name: "max_beat_fraction",
                    });
                }
            }
        }
        if let RollTailAlignmentPolicy::SustainToCeilingTick { ceiling_tick } = self.tail_alignment
            && ceiling_tick <= self.chord_start_tick
        {
            return Err(ArpeggioSpecError::InvalidSustainCeiling {
                ceiling_tick,
                chord_start_tick: self.chord_start_tick,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RolledChordNotePlayback {
    pub note_id: u64,
    pub staff_index: u8,
    pub midi_pitch: u8,
    pub roll_order_index: usize,
    pub onset_offset_ticks: i64,
    pub onset_offset_ms: f64,
    pub effective_start_tick: u64,
    pub effective_duration_ticks: u64,
    pub effective_end_tick: u64,
    pub was_clamped_to_min_duration: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RolledChordPlaybackPlan {
    pub mark_kind: ArpeggioMarkKind,
    pub is_rolled: bool,
    pub total_spread_ticks: u64,
    pub total_spread_ms: f64,
    pub notes: Vec<RolledChordNotePlayback>,
    pub all_tails_aligned: bool,
    pub max_end_tick: u64,
}

fn validate_chord_notes(notes: &[ArpeggioChordNote]) -> Result<BTreeSet<u8>, ArpeggioSpecError> {
    if notes.is_empty() {
        return Err(ArpeggioSpecError::EmptyChordNotes);
    }
    let mut seen_ids = BTreeSet::new();
    let mut staves = BTreeSet::new();
    for note in notes {
        if !seen_ids.insert(note.note_id) {
            return Err(ArpeggioSpecError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        if !note.notehead_left_x_sp.is_finite() {
            return Err(ArpeggioSpecError::NonFiniteMetric {
                field_name: "notehead_left_x_sp",
            });
        }
        if let Some(ledger_x) = note.ledger_left_x_sp
            && !ledger_x.is_finite()
        {
            return Err(ArpeggioSpecError::NonFiniteMetric {
                field_name: "ledger_left_x_sp",
            });
        }
        if note.base_duration_ticks == 0 {
            return Err(ArpeggioSpecError::InvalidNoteDuration {
                note_id: note.note_id,
            });
        }
        staves.insert(note.staff_index);
    }
    Ok(staves)
}

fn resolve_note_global_y_sp(
    note: &ArpeggioChordNote,
    staff_middle_line_y_sp: &BTreeMap<u8, f64>,
) -> Result<f64, ArpeggioSpecError> {
    let middle_y = match staff_middle_line_y_sp.get(&note.staff_index) {
        Some(value) => *value,
        None => {
            return Err(ArpeggioSpecError::MissingStaffLayout {
                staff_index: note.staff_index,
            });
        }
    };
    if !middle_y.is_finite() {
        return Err(ArpeggioSpecError::InvalidStaffLayout {
            staff_index: note.staff_index,
        });
    }
    Ok(middle_y - f64::from(note.pitch_step_from_middle_line) * DEFAULT_STAFF_STEP_SP)
}

fn vertical_intervals_overlap(top_a: f64, bottom_a: f64, top_b: f64, bottom_b: f64) -> bool {
    bottom_a > top_b + EPSILON_SP && bottom_b > top_a + EPSILON_SP
}

fn compute_segment_layout(
    request: &ArpeggioLayoutRequest,
    segment_notes: &[ArpeggioChordNote],
) -> Result<ArpeggioSpanSegment, ArpeggioSpecError> {
    let metrics = &request.metrics;
    let mut spanned_staves = BTreeSet::new();
    let mut note_ids = Vec::with_capacity(segment_notes.len());
    let mut note_y_values = Vec::with_capacity(segment_notes.len());
    let mut min_note_y = f64::INFINITY;
    let mut max_note_y = f64::NEG_INFINITY;
    let mut leftmost_notehead_x = f64::INFINITY;

    for note in segment_notes {
        let global_y = resolve_note_global_y_sp(note, &request.staff_middle_line_y_sp)?;
        spanned_staves.insert(note.staff_index);
        note_ids.push(note.note_id);
        note_y_values.push((note, global_y));
        if global_y < min_note_y {
            min_note_y = global_y;
        }
        if global_y > max_note_y {
            max_note_y = global_y;
        }
        if note.notehead_left_x_sp < leftmost_notehead_x {
            leftmost_notehead_x = note.notehead_left_x_sp;
        }
    }

    let mut staff_y_sorted = Vec::with_capacity(spanned_staves.len());
    for staff_index in &spanned_staves {
        if let Some(middle_y) = request.staff_middle_line_y_sp.get(staff_index) {
            staff_y_sorted.push(*middle_y);
        }
    }
    staff_y_sorted.sort_by(|a, b| a.total_cmp(b));
    let bridged_staff_gap_sp = if staff_y_sorted.len() >= 2 {
        let mut total_gap = 0.0;
        for pair in staff_y_sorted.windows(2) {
            let center_distance = (pair[1] - pair[0]).abs();
            total_gap += (center_distance - 4.0).max(0.0);
        }
        total_gap
    } else {
        0.0
    };

    let has_arrow = match request.mark_kind {
        ArpeggioMarkKind::NonArpeggioBracket => false,
        ArpeggioMarkKind::WavyAscending => request.show_direction_arrow,
        ArpeggioMarkKind::WavyDescending
        | ArpeggioMarkKind::StraightArrowAscending
        | ArpeggioMarkKind::StraightArrowDescending => true,
    };

    let arrow_direction = if has_arrow {
        if request.mark_kind.is_descending() {
            Some(ArpeggioArrowDirection::Downward)
        } else {
            Some(ArpeggioArrowDirection::Upward)
        }
    } else {
        None
    };

    let (raw_top_ext, raw_bottom_ext) = match request.mark_kind {
        ArpeggioMarkKind::NonArpeggioBracket => {
            (metrics.bracket_overhang_sp, metrics.bracket_overhang_sp)
        }
        _ => {
            let top_arrow = if matches!(arrow_direction, Some(ArpeggioArrowDirection::Upward)) {
                metrics.arrow_tip_extension_sp
            } else {
                0.0
            };
            let bottom_arrow = if matches!(arrow_direction, Some(ArpeggioArrowDirection::Downward))
            {
                metrics.arrow_tip_extension_sp
            } else {
                0.0
            };
            (
                metrics.top_overhang_sp + top_arrow,
                metrics.bottom_overhang_sp + bottom_arrow,
            )
        }
    };

    let mut top_y_sp = min_note_y - raw_top_ext;
    let mut bottom_y_sp = max_note_y + raw_bottom_ext;
    let current_height = bottom_y_sp - top_y_sp;
    if current_height < metrics.min_span_height_sp {
        let half_deficit = (metrics.min_span_height_sp - current_height) * 0.5;
        top_y_sp -= half_deficit;
        bottom_y_sp += half_deficit;
    }

    let wave_cycle_count = if request.mark_kind.is_wavy() {
        let raw_span = bottom_y_sp - top_y_sp;
        let cycles = (raw_span / metrics.wave_segment_height_sp).ceil().max(2.0);
        let quantized_span = cycles * metrics.wave_segment_height_sp;
        let extra = (quantized_span - raw_span).max(0.0);
        top_y_sp -= extra * 0.5;
        bottom_y_sp += extra * 0.5;
        cycles.min(f64::from(u16::MAX)) as u16
    } else {
        0
    };

    let span_height_sp = (bottom_y_sp - top_y_sp).max(0.0);

    let glyph_width_sp = match request.mark_kind {
        ArpeggioMarkKind::NonArpeggioBracket => {
            metrics.bracket_hook_width_sp + metrics.bracket_stroke_width_sp
        }
        ArpeggioMarkKind::WavyAscending | ArpeggioMarkKind::WavyDescending => {
            if has_arrow {
                metrics.wavy_glyph_width_sp.max(metrics.arrow_head_width_sp)
            } else {
                metrics.wavy_glyph_width_sp
            }
        }
        ArpeggioMarkKind::StraightArrowAscending | ArpeggioMarkKind::StraightArrowDescending => {
            metrics
                .straight_arrow_width_sp
                .max(metrics.arrow_head_width_sp)
        }
    };

    let baseline_right_x_sp = leftmost_notehead_x - metrics.base_gap_from_notehead_sp;
    let mut resolved_right_x_sp = baseline_right_x_sp;
    let mut collided_accidental_count = 0usize;
    let mut collided_ledger_count = 0usize;

    let padded_top = top_y_sp - metrics.vertical_collision_pad_sp;
    let padded_bottom = bottom_y_sp + metrics.vertical_collision_pad_sp;

    for obstacle in &request.accidental_obstacles {
        let staff_in_scope = spanned_staves.contains(&obstacle.staff_index);
        if !staff_in_scope {
            continue;
        }
        if vertical_intervals_overlap(
            padded_top,
            padded_bottom,
            obstacle.top_y_sp,
            obstacle.bottom_y_sp,
        ) {
            let candidate_right = obstacle.left_x_sp - metrics.accidental_clearance_sp;
            if candidate_right < baseline_right_x_sp - EPSILON_SP {
                collided_accidental_count += 1;
            }
            if candidate_right < resolved_right_x_sp {
                resolved_right_x_sp = candidate_right;
            }
        }
    }

    for (note, global_y) in &note_y_values {
        if let Some(ledger_left_x) = note.ledger_left_x_sp {
            let ledger_top = *global_y - 0.15;
            let ledger_bottom = *global_y + 0.15;
            if vertical_intervals_overlap(padded_top, padded_bottom, ledger_top, ledger_bottom) {
                let candidate_right = ledger_left_x - metrics.ledger_clearance_sp;
                if candidate_right < baseline_right_x_sp - EPSILON_SP {
                    collided_ledger_count += 1;
                }
                if candidate_right < resolved_right_x_sp {
                    resolved_right_x_sp = candidate_right;
                }
            }
        }
    }

    let resolved_left_x_sp = resolved_right_x_sp - glyph_width_sp;
    let retreat_offset_sp = (baseline_right_x_sp - resolved_right_x_sp).max(0.0);

    let required_left_column_expansion_sp = match request.previous_column_right_x_sp {
        Some(prev_right_x) => {
            let min_allowed_left = prev_right_x + metrics.previous_column_clearance_sp;
            (min_allowed_left - resolved_left_x_sp).max(0.0)
        }
        None => 0.0,
    };

    let bounding_box = GlyphBoundingBoxSp {
        left_x_sp: resolved_left_x_sp,
        right_x_sp: resolved_right_x_sp,
        top_y_sp,
        bottom_y_sp,
    };

    let mut clearance_verified = true;
    for obstacle in &request.accidental_obstacles {
        if !spanned_staves.contains(&obstacle.staff_index) {
            continue;
        }
        let obstacle_box = GlyphBoundingBoxSp {
            left_x_sp: obstacle.left_x_sp,
            right_x_sp: obstacle.right_x_sp,
            top_y_sp: obstacle.top_y_sp,
            bottom_y_sp: obstacle.bottom_y_sp,
        };
        if bounding_box.overlap_area_sp(&obstacle_box) > EPSILON_SP {
            clearance_verified = false;
        }
    }

    let anchor_center_x_sp = (resolved_left_x_sp + resolved_right_x_sp) * 0.5;

    let arrow_head = arrow_direction.map(|direction| match direction {
        ArpeggioArrowDirection::Upward => ArpeggioArrowGeometry {
            direction,
            tip_x_sp: anchor_center_x_sp,
            tip_y_sp: top_y_sp,
            base_y_sp: top_y_sp + metrics.arrow_head_height_sp,
            width_sp: metrics.arrow_head_width_sp,
            height_sp: metrics.arrow_head_height_sp,
        },
        ArpeggioArrowDirection::Downward => ArpeggioArrowGeometry {
            direction,
            tip_x_sp: anchor_center_x_sp,
            tip_y_sp: bottom_y_sp,
            base_y_sp: bottom_y_sp - metrics.arrow_head_height_sp,
            width_sp: metrics.arrow_head_width_sp,
            height_sp: metrics.arrow_head_height_sp,
        },
    });

    let bracket_geometry = if matches!(request.mark_kind, ArpeggioMarkKind::NonArpeggioBracket) {
        Some(NonArpeggioBracketGeometry {
            spine_x_sp: resolved_left_x_sp + metrics.bracket_stroke_width_sp * 0.5,
            hook_end_x_sp: resolved_right_x_sp,
            top_y_sp,
            bottom_y_sp,
            stroke_width_sp: metrics.bracket_stroke_width_sp,
        })
    } else {
        None
    };

    Ok(ArpeggioSpanSegment {
        mark_kind: request.mark_kind,
        spanned_staves,
        note_ids,
        top_note_y_sp: min_note_y,
        bottom_note_y_sp: max_note_y,
        bridged_staff_gap_sp,
        top_y_sp,
        bottom_y_sp,
        span_height_sp,
        wave_cycle_count,
        anchor_center_x_sp,
        glyph_width_sp,
        arrow_head,
        bracket_geometry,
        clearance: HorizontalClearanceResult {
            baseline_right_x_sp,
            resolved_right_x_sp,
            resolved_left_x_sp,
            retreat_offset_sp,
            collided_accidental_count,
            collided_ledger_count,
            required_left_column_expansion_sp,
            clearance_verified,
        },
        bounding_box,
    })
}

pub fn compute_arpeggio_layout(
    request: &ArpeggioLayoutRequest,
) -> Result<ArpeggioLayoutResult, ArpeggioSpecError> {
    request.metrics.validate()?;
    if let Some(prev_right_x) = request.previous_column_right_x_sp
        && !prev_right_x.is_finite()
    {
        return Err(ArpeggioSpecError::NonFiniteMetric {
            field_name: "previous_column_right_x_sp",
        });
    }
    for obstacle in &request.accidental_obstacles {
        obstacle.validate()?;
    }
    let staves = validate_chord_notes(&request.notes)?;
    if matches!(request.span_mode, CrossStaffSpanMode::SingleStaff) && staves.len() > 1 {
        return Err(ArpeggioSpecError::SingleStaffModeMultipleStaves {
            staff_count: staves.len(),
        });
    }

    let mut segments = Vec::new();
    match request.span_mode {
        CrossStaffSpanMode::SingleStaff | CrossStaffSpanMode::GrandStaffUnified => {
            segments.push(compute_segment_layout(request, &request.notes)?);
        }
        CrossStaffSpanMode::GrandStaffSplitPerStaff => {
            let mut by_staff: BTreeMap<u8, Vec<ArpeggioChordNote>> = BTreeMap::new();
            for note in &request.notes {
                by_staff.entry(note.staff_index).or_default().push(*note);
            }
            for staff_notes in by_staff.values() {
                segments.push(compute_segment_layout(request, staff_notes)?);
            }
        }
    }

    let mut total_required_left_column_expansion_sp = 0.0_f64;
    let mut all_clearances_verified = true;
    for segment in &segments {
        if segment.clearance.required_left_column_expansion_sp
            > total_required_left_column_expansion_sp
        {
            total_required_left_column_expansion_sp =
                segment.clearance.required_left_column_expansion_sp;
        }
        if !segment.clearance.clearance_verified {
            all_clearances_verified = false;
        }
    }

    Ok(ArpeggioLayoutResult {
        span_mode: request.span_mode,
        segments,
        total_required_left_column_expansion_sp,
        all_clearances_verified,
    })
}

fn ticks_to_ms(ticks: f64, tempo_bpm: f64, ppq: u32) -> f64 {
    let ms_per_quarter = 60_000.0 / tempo_bpm;
    ticks * ms_per_quarter / f64::from(ppq)
}

fn ms_to_ticks(ms: f64, tempo_bpm: f64, ppq: u32) -> f64 {
    let ms_per_quarter = 60_000.0 / tempo_bpm;
    ms * f64::from(ppq) / ms_per_quarter
}

fn evaluate_spread_curve(curve: RollSpreadCurve, normalized_pos: f64) -> f64 {
    let clamped = normalized_pos.clamp(0.0, 1.0);
    match curve {
        RollSpreadCurve::Linear => clamped,
        RollSpreadCurve::Accelerando => 1.0 - (1.0 - clamped) * (1.0 - clamped),
        RollSpreadCurve::Ritardando => clamped * clamped,
    }
}

fn sort_notes_for_roll(notes: &[ArpeggioChordNote], descending: bool) -> Vec<ArpeggioChordNote> {
    let mut ordered = notes.to_vec();
    ordered.sort_by(|a, b| {
        let pitch_cmp = if descending {
            b.midi_pitch.cmp(&a.midi_pitch)
        } else {
            a.midi_pitch.cmp(&b.midi_pitch)
        };
        pitch_cmp
            .then_with(|| {
                if descending {
                    a.staff_index.cmp(&b.staff_index)
                } else {
                    b.staff_index.cmp(&a.staff_index)
                }
            })
            .then_with(|| a.note_id.cmp(&b.note_id))
    });
    ordered
}

fn compute_total_spread_ticks(policy: &RolledChordPlaybackPolicy, group_len: usize) -> u64 {
    if !policy.mark_kind.is_rolled() || group_len <= 1 {
        return 0;
    }
    let step_count = (group_len - 1) as f64;
    let beat_ticks = policy.beat_unit_ticks as f64;
    let raw_ticks = match policy.timing_mode {
        ArpeggioRollTimingMode::BeatFractionRatio { beat_fraction } => beat_ticks * beat_fraction,
        ArpeggioRollTimingMode::FixedStepMilliseconds {
            step_ms,
            max_beat_fraction,
        } => {
            let requested = ms_to_ticks(step_ms * step_count, policy.tempo_bpm, policy.ppq);
            let max_allowed = beat_ticks * max_beat_fraction;
            requested.min(max_allowed)
        }
        ArpeggioRollTimingMode::TempoAdaptive {
            base_step_ms,
            min_total_ms,
            max_beat_fraction,
        } => {
            let tempo_scale = (120.0 / policy.tempo_bpm).clamp(0.55, 1.85);
            let adaptive_total_ms = (base_step_ms * tempo_scale * step_count).max(min_total_ms);
            let requested = ms_to_ticks(adaptive_total_ms, policy.tempo_bpm, policy.ppq);
            let max_allowed = beat_ticks * max_beat_fraction;
            requested.min(max_allowed)
        }
    };
    raw_ticks.round().max(0.0) as u64
}

fn build_group_playback(
    policy: &RolledChordPlaybackPolicy,
    ordered_group: &[ArpeggioChordNote],
) -> (u64, Vec<RolledChordNotePlayback>) {
    let total_spread_ticks = compute_total_spread_ticks(policy, ordered_group.len());
    let group_len = ordered_group.len();
    let max_base_duration = match ordered_group
        .iter()
        .map(|note| note.base_duration_ticks)
        .max()
    {
        Some(value) => value,
        None => 0,
    };
    let chord_nominal_end_tick = policy.chord_start_tick.saturating_add(max_base_duration);

    let anchor_shift_ticks: i64 = match policy.start_anchor {
        RollStartAnchor::OnBeat => 0,
        RollStartAnchor::BeforeBeat => -(total_spread_ticks as i64),
        RollStartAnchor::CenteredOnBeat => -((total_spread_ticks / 2) as i64),
    };

    let mut entries = Vec::with_capacity(group_len);
    for (idx, note) in ordered_group.iter().enumerate() {
        let rel_ticks = if group_len <= 1 || total_spread_ticks == 0 {
            0_i64
        } else {
            let norm = (idx as f64) / ((group_len - 1) as f64);
            let curved = evaluate_spread_curve(policy.spread_curve, norm);
            ((total_spread_ticks as f64) * curved).round() as i64
        };
        let requested_offset = anchor_shift_ticks + rel_ticks;
        let effective_start_tick = if requested_offset >= 0 {
            policy
                .chord_start_tick
                .saturating_add(requested_offset as u64)
        } else {
            policy
                .chord_start_tick
                .saturating_sub(requested_offset.unsigned_abs())
        };
        let actual_offset_ticks = (effective_start_tick as i128 - policy.chord_start_tick as i128)
            .clamp(i64::MIN as i128, i64::MAX as i128) as i64;
        let onset_offset_ms = ticks_to_ms(actual_offset_ticks as f64, policy.tempo_bpm, policy.ppq);

        let (effective_duration_ticks, was_clamped_to_min_duration) = match policy.tail_alignment {
            RollTailAlignmentPolicy::PreserveOriginalDuration => (note.base_duration_ticks, false),
            RollTailAlignmentPolicy::AlignAllTailsToChordEnd => {
                let target_end = chord_nominal_end_tick;
                if target_end > effective_start_tick {
                    let remaining = target_end - effective_start_tick;
                    if remaining < policy.min_sounding_duration_ticks {
                        (policy.min_sounding_duration_ticks, true)
                    } else {
                        (remaining, false)
                    }
                } else {
                    (policy.min_sounding_duration_ticks, true)
                }
            }
            RollTailAlignmentPolicy::SustainToCeilingTick { ceiling_tick } => {
                if ceiling_tick > effective_start_tick {
                    let remaining = ceiling_tick - effective_start_tick;
                    if remaining < policy.min_sounding_duration_ticks {
                        (policy.min_sounding_duration_ticks, true)
                    } else {
                        (remaining, false)
                    }
                } else {
                    (policy.min_sounding_duration_ticks, true)
                }
            }
        };

        let effective_end_tick = effective_start_tick.saturating_add(effective_duration_ticks);
        entries.push(RolledChordNotePlayback {
            note_id: note.note_id,
            staff_index: note.staff_index,
            midi_pitch: note.midi_pitch,
            roll_order_index: idx,
            onset_offset_ticks: actual_offset_ticks,
            onset_offset_ms,
            effective_start_tick,
            effective_duration_ticks,
            effective_end_tick,
            was_clamped_to_min_duration,
        });
    }

    (total_spread_ticks, entries)
}

pub fn compute_rolled_chord_playback(
    policy: &RolledChordPlaybackPolicy,
    notes: &[ArpeggioChordNote],
) -> Result<RolledChordPlaybackPlan, ArpeggioSpecError> {
    policy.validate()?;
    let staves = validate_chord_notes(notes)?;
    if matches!(policy.span_mode, CrossStaffSpanMode::SingleStaff) && staves.len() > 1 {
        return Err(ArpeggioSpecError::SingleStaffModeMultipleStaves {
            staff_count: staves.len(),
        });
    }

    let descending = policy.mark_kind.is_descending();
    let mut planned_notes = Vec::with_capacity(notes.len());
    let mut max_spread_ticks = 0_u64;

    if matches!(
        policy.span_mode,
        CrossStaffSpanMode::GrandStaffSplitPerStaff
    ) && matches!(
        policy.split_staff_sync,
        SplitStaffPlaybackSync::SimultaneousPerStaff
    ) {
        let mut by_staff: BTreeMap<u8, Vec<ArpeggioChordNote>> = BTreeMap::new();
        for note in notes {
            by_staff.entry(note.staff_index).or_default().push(*note);
        }
        for staff_notes in by_staff.values() {
            let ordered = sort_notes_for_roll(staff_notes, descending);
            let (spread_ticks, mut group_entries) = build_group_playback(policy, &ordered);
            if spread_ticks > max_spread_ticks {
                max_spread_ticks = spread_ticks;
            }
            planned_notes.append(&mut group_entries);
        }
    } else {
        let ordered = sort_notes_for_roll(notes, descending);
        let (spread_ticks, group_entries) = build_group_playback(policy, &ordered);
        max_spread_ticks = spread_ticks;
        planned_notes = group_entries;
    }

    let mut max_end_tick = 0_u64;
    let mut distinct_end_ticks = BTreeSet::new();
    for entry in &planned_notes {
        if entry.effective_end_tick > max_end_tick {
            max_end_tick = entry.effective_end_tick;
        }
        distinct_end_ticks.insert(entry.effective_end_tick);
    }

    let total_spread_ms = ticks_to_ms(max_spread_ticks as f64, policy.tempo_bpm, policy.ppq);

    Ok(RolledChordPlaybackPlan {
        mark_kind: policy.mark_kind,
        is_rolled: policy.mark_kind.is_rolled(),
        total_spread_ticks: max_spread_ticks,
        total_spread_ms,
        notes: planned_notes,
        all_tails_aligned: distinct_end_ticks.len() <= 1,
        max_end_tick,
    })
}

#[cfg(test)]
mod tests;
