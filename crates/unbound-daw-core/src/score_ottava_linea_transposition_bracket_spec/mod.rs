use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_STAFF_SPACE_PT: f64 = 7.0;
const DEFAULT_MIN_CLEARANCE_ABOVE_SP: f64 = 1.25;
const DEFAULT_MIN_CLEARANCE_BELOW_SP: f64 = 1.25;
const DEFAULT_HOOK_LENGTH_SP: f64 = 1.0;
const DEFAULT_LABEL_GAP_SP: f64 = 0.45;
const DEFAULT_LABEL_FONT_SIZE_SP: f64 = 1.75;
const DEFAULT_CONTINUATION_INDENT_SP: f64 = 0.35;
const DEFAULT_SYSTEM_END_PADDING_SP: f64 = 0.5;
const DEFAULT_MIN_BRACKET_LENGTH_SP: f64 = 1.5;
const DEFAULT_STACKING_GAP_SP: f64 = 1.8;
const DEFAULT_DASH_LEN_SP: f64 = 0.75;
const DEFAULT_GAP_LEN_SP: f64 = 0.55;
const DEFAULT_STROKE_WIDTH_SP: f64 = 0.12;
const STAFF_HALF_HEIGHT_SP: f64 = 2.0;
const MIN_MIDI_PITCH: i32 = 0;
const MAX_MIDI_PITCH: i32 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaKind {
    OttavaAlta,
    OttavaBassa,
    QuindicesimaAlta,
    QuindicesimaBassa,
    VentiduesimaAlta,
    VentiduesimaBassa,
}

impl OttavaKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::OttavaAlta => "8va",
            Self::OttavaBassa => "8vb",
            Self::QuindicesimaAlta => "15ma",
            Self::QuindicesimaBassa => "15mb",
            Self::VentiduesimaAlta => "22ma",
            Self::VentiduesimaBassa => "22mb",
        }
    }

    pub fn continuation_label(self, use_parentheses: bool) -> String {
        let base = self.label();
        if use_parentheses {
            format!("({base})")
        } else {
            base.to_string()
        }
    }

    pub fn semitone_offset(self) -> i32 {
        match self {
            Self::OttavaAlta => 12,
            Self::OttavaBassa => -12,
            Self::QuindicesimaAlta => 24,
            Self::QuindicesimaBassa => -24,
            Self::VentiduesimaAlta => 36,
            Self::VentiduesimaBassa => -36,
        }
    }

    pub fn octave_offset(self) -> i32 {
        self.semitone_offset() / 12
    }

    pub fn diatonic_offset(self) -> i32 {
        self.octave_offset() * 7
    }

    pub fn is_above_staff(self) -> bool {
        self.semitone_offset() > 0
    }

    pub fn placement(self) -> OttavaPlacement {
        if self.is_above_staff() {
            OttavaPlacement::AboveStaff
        } else {
            OttavaPlacement::BelowStaff
        }
    }

    pub fn hook_direction(self) -> HookDirection {
        if self.is_above_staff() {
            HookDirection::Down
        } else {
            HookDirection::Up
        }
    }

    pub fn label_width_estimate_sp(
        self,
        font_size_sp: f64,
        is_continuation: bool,
        parens: bool,
    ) -> f64 {
        let char_count = match self {
            Self::OttavaAlta | Self::OttavaBassa => 3.0,
            Self::QuindicesimaAlta
            | Self::QuindicesimaBassa
            | Self::VentiduesimaAlta
            | Self::VentiduesimaBassa => 4.0,
        };
        let extra_chars = if is_continuation && parens { 1.4 } else { 0.0 };
        (char_count + extra_chars) * font_size_sp * 0.56
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaPlacement {
    AboveStaff,
    BelowStaff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HookDirection {
    Down,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaStyle {
    BracketDashed,
    BracketSolid,
    TextOnly,
    TextWithHook,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OttavaError {
    InvalidTickRange {
        span_id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidSystemRange {
        span_id: u64,
        start_system: u32,
        end_system: u32,
    },
    InvalidStaffSpace {
        value: f64,
    },
    InvalidDashPattern {
        dash_len_sp: f64,
        gap_len_sp: f64,
        stroke_width_sp: f64,
    },
    InvalidHookLength {
        value: f64,
    },
    InvalidClearance {
        above_sp: f64,
        below_sp: f64,
    },
    InvalidFontSize {
        value: f64,
    },
    PitchOutOfRange {
        pitch: i32,
    },
    NonFiniteMetric {
        field: &'static str,
        value: f64,
    },
    EmptySpanSet,
    OverlappingSameDirection {
        first_id: u64,
        second_id: u64,
        staff_index: u32,
    },
    ConflictingContinuationAnchor {
        span_id: u64,
        system_index: u32,
    },
    MissingSystemBounds {
        span_id: u64,
        system_index: u32,
    },
    InvalidSystemCoordinate {
        system_index: u32,
        start_x: f64,
        end_x: f64,
    },
    LocoWithoutActiveOttava {
        staff_index: u32,
        tick: u64,
    },
}

impl fmt::Display for OttavaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTickRange {
                span_id,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "八度记号 {span_id} 的时值范围无效：起始 {start_tick} 必须小于结束 {end_tick}"
                )
            }
            Self::InvalidSystemRange {
                span_id,
                start_system,
                end_system,
            } => {
                write!(
                    f,
                    "八度记号 {span_id} 的谱表行范围无效：起始行 {start_system} 大于结束行 {end_system}"
                )
            }
            Self::InvalidStaffSpace { value } => {
                write!(f, "谱间高度 staff_space_pt 必须为正有限数，当前值：{value}")
            }
            Self::InvalidDashPattern {
                dash_len_sp,
                gap_len_sp,
                stroke_width_sp,
            } => {
                write!(
                    f,
                    "虚线样式参数无效：实线段={dash_len_sp}，间隙={gap_len_sp}，线宽={stroke_width_sp}"
                )
            }
            Self::InvalidHookLength { value } => {
                write!(f, "弯钩长度必须为正有限数，当前值：{value}")
            }
            Self::InvalidClearance { above_sp, below_sp } => {
                write!(
                    f,
                    "避让间距必须为非负有限数：上方={above_sp}，下方={below_sp}"
                )
            }
            Self::InvalidFontSize { value } => {
                write!(f, "八度记号字号必须为正有限数，当前值：{value}")
            }
            Self::PitchOutOfRange { pitch } => {
                write!(f, "移调后音高 {pitch} 超出 MIDI 有效范围 0..=127")
            }
            Self::NonFiniteMetric { field, value } => {
                write!(f, "排版度量字段 {field} 包含非有限数值：{value}")
            }
            Self::EmptySpanSet => {
                write!(f, "八度记号集合不能为空")
            }
            Self::OverlappingSameDirection {
                first_id,
                second_id,
                staff_index,
            } => {
                write!(
                    f,
                    "谱表 {staff_index} 上存在同向重叠的八度记号：{first_id} 与 {second_id}"
                )
            }
            Self::ConflictingContinuationAnchor {
                span_id,
                system_index,
            } => {
                write!(
                    f,
                    "八度记号 {span_id} 在谱表行 {system_index} 的跨行续接锚点冲突"
                )
            }
            Self::MissingSystemBounds {
                span_id,
                system_index,
            } => {
                write!(f, "八度记号 {span_id} 缺少谱表行 {system_index} 的边界信息")
            }
            Self::InvalidSystemCoordinate {
                system_index,
                start_x,
                end_x,
            } => {
                write!(
                    f,
                    "谱表行 {system_index} 的水平坐标无效：起点 {start_x} 大于终点 {end_x}"
                )
            }
            Self::LocoWithoutActiveOttava { staff_index, tick } => {
                write!(
                    f,
                    "谱表 {staff_index} 在时值 {tick} 处的 loco 标记没有对应生效的八度记号"
                )
            }
        }
    }
}

impl std::error::Error for OttavaError {}

#[derive(Debug, Clone, PartialEq)]
pub struct OttavaDashPattern {
    pub dash_len_sp: f64,
    pub gap_len_sp: f64,
    pub stroke_width_sp: f64,
}

impl OttavaDashPattern {
    pub fn standard() -> Self {
        Self {
            dash_len_sp: DEFAULT_DASH_LEN_SP,
            gap_len_sp: DEFAULT_GAP_LEN_SP,
            stroke_width_sp: DEFAULT_STROKE_WIDTH_SP,
        }
    }

    pub fn compact() -> Self {
        Self {
            dash_len_sp: 0.5,
            gap_len_sp: 0.4,
            stroke_width_sp: 0.1,
        }
    }

    pub fn period_sp(&self) -> f64 {
        self.dash_len_sp + self.gap_len_sp
    }

    pub fn validate(&self) -> Result<(), OttavaError> {
        if !self.dash_len_sp.is_finite()
            || !self.gap_len_sp.is_finite()
            || !self.stroke_width_sp.is_finite()
            || self.dash_len_sp <= 0.0
            || self.gap_len_sp <= 0.0
            || self.stroke_width_sp <= 0.0
        {
            return Err(OttavaError::InvalidDashPattern {
                dash_len_sp: self.dash_len_sp,
                gap_len_sp: self.gap_len_sp,
                stroke_width_sp: self.stroke_width_sp,
            });
        }
        Ok(())
    }
}

impl Default for OttavaDashPattern {
    fn default() -> Self {
        Self::standard()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OttavaLayoutConfig {
    pub staff_space_pt: f64,
    pub min_clearance_above_sp: f64,
    pub min_clearance_below_sp: f64,
    pub hook_length_sp: f64,
    pub label_gap_sp: f64,
    pub label_font_size_sp: f64,
    pub continuation_parens: bool,
    pub continuation_indent_sp: f64,
    pub system_end_padding_sp: f64,
    pub dash_pattern: OttavaDashPattern,
    pub min_bracket_length_sp: f64,
    pub stacking_gap_sp: f64,
    pub single_note_text_only: bool,
    pub allow_opposite_direction_overlap: bool,
}

impl Default for OttavaLayoutConfig {
    fn default() -> Self {
        Self {
            staff_space_pt: DEFAULT_STAFF_SPACE_PT,
            min_clearance_above_sp: DEFAULT_MIN_CLEARANCE_ABOVE_SP,
            min_clearance_below_sp: DEFAULT_MIN_CLEARANCE_BELOW_SP,
            hook_length_sp: DEFAULT_HOOK_LENGTH_SP,
            label_gap_sp: DEFAULT_LABEL_GAP_SP,
            label_font_size_sp: DEFAULT_LABEL_FONT_SIZE_SP,
            continuation_parens: true,
            continuation_indent_sp: DEFAULT_CONTINUATION_INDENT_SP,
            system_end_padding_sp: DEFAULT_SYSTEM_END_PADDING_SP,
            dash_pattern: OttavaDashPattern::standard(),
            min_bracket_length_sp: DEFAULT_MIN_BRACKET_LENGTH_SP,
            stacking_gap_sp: DEFAULT_STACKING_GAP_SP,
            single_note_text_only: true,
            allow_opposite_direction_overlap: true,
        }
    }
}

impl OttavaLayoutConfig {
    pub fn validate(&self) -> Result<(), OttavaError> {
        if !self.staff_space_pt.is_finite() || self.staff_space_pt <= 0.0 {
            return Err(OttavaError::InvalidStaffSpace {
                value: self.staff_space_pt,
            });
        }
        if !self.min_clearance_above_sp.is_finite()
            || !self.min_clearance_below_sp.is_finite()
            || self.min_clearance_above_sp < 0.0
            || self.min_clearance_below_sp < 0.0
        {
            return Err(OttavaError::InvalidClearance {
                above_sp: self.min_clearance_above_sp,
                below_sp: self.min_clearance_below_sp,
            });
        }
        if !self.hook_length_sp.is_finite() || self.hook_length_sp <= 0.0 {
            return Err(OttavaError::InvalidHookLength {
                value: self.hook_length_sp,
            });
        }
        if !self.label_font_size_sp.is_finite() || self.label_font_size_sp <= 0.0 {
            return Err(OttavaError::InvalidFontSize {
                value: self.label_font_size_sp,
            });
        }
        ensure_non_negative_finite("label_gap_sp", self.label_gap_sp)?;
        ensure_non_negative_finite("continuation_indent_sp", self.continuation_indent_sp)?;
        ensure_non_negative_finite("system_end_padding_sp", self.system_end_padding_sp)?;
        ensure_non_negative_finite("min_bracket_length_sp", self.min_bracket_length_sp)?;
        ensure_non_negative_finite("stacking_gap_sp", self.stacking_gap_sp)?;
        self.dash_pattern.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OttavaSpan {
    pub id: u64,
    pub staff_index: u32,
    pub voice_mask: u32,
    pub kind: OttavaKind,
    pub style: OttavaStyle,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_system: u32,
    pub end_system: u32,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub note_count: usize,
    pub explicit_loco_at_end: bool,
    pub max_extreme_staff_pos_sp: f64,
}

impl OttavaSpan {
    pub fn is_cross_line(&self) -> bool {
        self.end_system > self.start_system
    }

    pub fn system_count(&self) -> u32 {
        self.end_system
            .saturating_sub(self.start_system)
            .saturating_add(1)
    }

    pub fn overlaps_ticks(&self, other: &Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }

    pub fn validate(&self) -> Result<(), OttavaError> {
        if self.start_tick >= self.end_tick {
            return Err(OttavaError::InvalidTickRange {
                span_id: self.id,
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        if self.start_system > self.end_system {
            return Err(OttavaError::InvalidSystemRange {
                span_id: self.id,
                start_system: self.start_system,
                end_system: self.end_system,
            });
        }
        ensure_finite("start_x_sp", self.start_x_sp)?;
        ensure_finite("end_x_sp", self.end_x_sp)?;
        ensure_finite("max_extreme_staff_pos_sp", self.max_extreme_staff_pos_sp)?;
        if !self.is_cross_line() && self.start_x_sp > self.end_x_sp {
            return Err(OttavaError::InvalidSystemCoordinate {
                system_index: self.start_system,
                start_x: self.start_x_sp,
                end_x: self.end_x_sp,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemSpanBounds {
    pub system_index: u32,
    pub first_note_x_sp: f64,
    pub last_note_x_sp: f64,
    pub system_right_edge_sp: f64,
    pub staff_top_pos_sp: f64,
    pub staff_bottom_pos_sp: f64,
}

impl SystemSpanBounds {
    pub fn validate(&self) -> Result<(), OttavaError> {
        ensure_finite("first_note_x_sp", self.first_note_x_sp)?;
        ensure_finite("last_note_x_sp", self.last_note_x_sp)?;
        ensure_finite("system_right_edge_sp", self.system_right_edge_sp)?;
        ensure_finite("staff_top_pos_sp", self.staff_top_pos_sp)?;
        ensure_finite("staff_bottom_pos_sp", self.staff_bottom_pos_sp)?;
        if self.first_note_x_sp > self.last_note_x_sp
            || self.last_note_x_sp > self.system_right_edge_sp
        {
            return Err(OttavaError::InvalidSystemCoordinate {
                system_index: self.system_index,
                start_x: self.first_note_x_sp,
                end_x: self.system_right_edge_sp,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DashSegment {
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub is_clipped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OttavaLineSegment {
    pub span_id: u64,
    pub staff_index: u32,
    pub system_index: u32,
    pub segment_index: usize,
    pub total_segments: usize,
    pub kind: OttavaKind,
    pub placement: OttavaPlacement,
    pub style: OttavaStyle,
    pub label_text: String,
    pub is_continuation: bool,
    pub continues_to_next_system: bool,
    pub has_end_hook: bool,
    pub has_loco_marker: bool,
    pub hook_direction: HookDirection,
    pub hook_length_sp: f64,
    pub start_x_sp: f64,
    pub bracket_start_x_sp: f64,
    pub end_x_sp: f64,
    pub y_offset_sp: f64,
    pub stack_level: usize,
    pub dashes: Vec<DashSegment>,
    pub effective_semitone_shift: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranspositionResult {
    pub written_midi: i32,
    pub sounding_midi: i32,
    pub diatonic_shift: i32,
    pub semitone_shift: i32,
    pub applied_kind: Option<OttavaKind>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OttavaEngravingPlan {
    pub segments: Vec<OttavaLineSegment>,
    pub by_system: BTreeMap<u32, Vec<usize>>,
    pub by_span: BTreeMap<u64, Vec<usize>>,
    pub active_staff_indices: BTreeSet<u32>,
    pub total_cross_line_breaks: usize,
    pub total_dash_count: usize,
    pub max_stack_depth_above: usize,
    pub max_stack_depth_below: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaValidationReport {
    pub span_count: usize,
    pub cross_line_span_count: usize,
    pub single_note_span_count: usize,
    pub loco_terminated_count: usize,
    pub overlapping_pairs: BTreeSet<(u64, u64)>,
}

fn ensure_finite(field: &'static str, value: f64) -> Result<(), OttavaError> {
    if !value.is_finite() {
        return Err(OttavaError::NonFiniteMetric { field, value });
    }
    Ok(())
}

fn ensure_non_negative_finite(field: &'static str, value: f64) -> Result<(), OttavaError> {
    if !value.is_finite() || value < 0.0 {
        return Err(OttavaError::NonFiniteMetric { field, value });
    }
    Ok(())
}

pub fn transpose_written_to_sounding(
    written_midi: i32,
    kind: OttavaKind,
) -> Result<TranspositionResult, OttavaError> {
    if !(MIN_MIDI_PITCH..=MAX_MIDI_PITCH).contains(&written_midi) {
        return Err(OttavaError::PitchOutOfRange {
            pitch: written_midi,
        });
    }
    let semitone_shift = kind.semitone_offset();
    let sounding_midi = written_midi + semitone_shift;
    if !(MIN_MIDI_PITCH..=MAX_MIDI_PITCH).contains(&sounding_midi) {
        return Err(OttavaError::PitchOutOfRange {
            pitch: sounding_midi,
        });
    }
    Ok(TranspositionResult {
        written_midi,
        sounding_midi,
        diatonic_shift: kind.diatonic_offset(),
        semitone_shift,
        applied_kind: Some(kind),
    })
}

pub fn transpose_sounding_to_written(
    sounding_midi: i32,
    kind: OttavaKind,
) -> Result<TranspositionResult, OttavaError> {
    if !(MIN_MIDI_PITCH..=MAX_MIDI_PITCH).contains(&sounding_midi) {
        return Err(OttavaError::PitchOutOfRange {
            pitch: sounding_midi,
        });
    }
    let semitone_shift = kind.semitone_offset();
    let written_midi = sounding_midi - semitone_shift;
    if !(MIN_MIDI_PITCH..=MAX_MIDI_PITCH).contains(&written_midi) {
        return Err(OttavaError::PitchOutOfRange {
            pitch: written_midi,
        });
    }
    Ok(TranspositionResult {
        written_midi,
        sounding_midi,
        diatonic_shift: kind.diatonic_offset(),
        semitone_shift,
        applied_kind: Some(kind),
    })
}

pub fn effective_transposition_at_tick(
    spans: &[OttavaSpan],
    staff_index: u32,
    tick: u64,
) -> Option<OttavaKind> {
    spans
        .iter()
        .filter(|span| {
            span.staff_index == staff_index && span.start_tick <= tick && tick < span.end_tick
        })
        .max_by_key(|span| (span.start_tick, span.id))
        .map(|span| span.kind)
}

pub fn resolve_loco_termination(
    spans: &[OttavaSpan],
    staff_index: u32,
    loco_tick: u64,
) -> Result<Vec<u64>, OttavaError> {
    let mut terminated = Vec::new();
    for span in spans {
        if span.staff_index == staff_index
            && span.start_tick < loco_tick
            && loco_tick <= span.end_tick
        {
            terminated.push(span.id);
        }
    }
    if terminated.is_empty() {
        return Err(OttavaError::LocoWithoutActiveOttava {
            staff_index,
            tick: loco_tick,
        });
    }
    terminated.sort_unstable();
    Ok(terminated)
}

pub fn compute_dash_segments(
    start_x_sp: f64,
    end_x_sp: f64,
    pattern: &OttavaDashPattern,
) -> Result<Vec<DashSegment>, OttavaError> {
    pattern.validate()?;
    ensure_finite("start_x_sp", start_x_sp)?;
    ensure_finite("end_x_sp", end_x_sp)?;
    if end_x_sp <= start_x_sp {
        return Ok(Vec::new());
    }
    let mut result = Vec::new();
    let period = pattern.period_sp();
    let mut cursor = start_x_sp;
    while cursor < end_x_sp {
        let candidate_end = cursor + pattern.dash_len_sp;
        if candidate_end <= end_x_sp {
            result.push(DashSegment {
                start_x_sp: cursor,
                end_x_sp: candidate_end,
                is_clipped: false,
            });
        } else {
            let remaining = end_x_sp - cursor;
            if remaining > pattern.stroke_width_sp * 0.5 {
                result.push(DashSegment {
                    start_x_sp: cursor,
                    end_x_sp,
                    is_clipped: true,
                });
            }
            break;
        }
        cursor += period;
    }
    Ok(result)
}

pub fn compute_y_position_sp(
    kind: OttavaKind,
    extreme_pos_sp: f64,
    stack_level: usize,
    config: &OttavaLayoutConfig,
) -> f64 {
    let stack_offset = stack_level as f64 * config.stacking_gap_sp;
    if kind.is_above_staff() {
        let anchor = extreme_pos_sp.max(STAFF_HALF_HEIGHT_SP);
        anchor + config.min_clearance_above_sp + stack_offset
    } else {
        let anchor = extreme_pos_sp.min(-STAFF_HALF_HEIGHT_SP);
        anchor - config.min_clearance_below_sp - stack_offset
    }
}

pub fn validate_ottava_spans(
    spans: &[OttavaSpan],
    config: &OttavaLayoutConfig,
) -> Result<OttavaValidationReport, OttavaError> {
    config.validate()?;
    if spans.is_empty() {
        return Err(OttavaError::EmptySpanSet);
    }
    let mut cross_line_span_count = 0usize;
    let mut single_note_span_count = 0usize;
    let mut loco_terminated_count = 0usize;
    for span in spans {
        span.validate()?;
        if span.is_cross_line() {
            cross_line_span_count += 1;
        }
        if span.note_count <= 1 {
            single_note_span_count += 1;
        }
        if span.explicit_loco_at_end {
            loco_terminated_count += 1;
        }
    }
    let mut overlapping_pairs = BTreeSet::new();
    for i in 0..spans.len() {
        for j in (i + 1)..spans.len() {
            let a = &spans[i];
            let b = &spans[j];
            if a.staff_index != b.staff_index {
                continue;
            }
            if !a.overlaps_ticks(b) {
                continue;
            }
            let same_direction = a.kind.placement() == b.kind.placement();
            let same_voice = (a.voice_mask & b.voice_mask) != 0;
            if same_direction && same_voice {
                return Err(OttavaError::OverlappingSameDirection {
                    first_id: a.id.min(b.id),
                    second_id: a.id.max(b.id),
                    staff_index: a.staff_index,
                });
            }
            if !same_direction && !config.allow_opposite_direction_overlap {
                return Err(OttavaError::OverlappingSameDirection {
                    first_id: a.id.min(b.id),
                    second_id: a.id.max(b.id),
                    staff_index: a.staff_index,
                });
            }
            overlapping_pairs.insert((a.id.min(b.id), a.id.max(b.id)));
        }
    }
    Ok(OttavaValidationReport {
        span_count: spans.len(),
        cross_line_span_count,
        single_note_span_count,
        loco_terminated_count,
        overlapping_pairs,
    })
}

fn assign_stack_levels_for_system(
    indices: &[usize],
    segments: &mut [OttavaLineSegment],
    placement: OttavaPlacement,
    config: &OttavaLayoutConfig,
    extreme_by_span: &BTreeMap<u64, f64>,
) -> usize {
    let mut active: Vec<(f64, usize)> = Vec::new();
    let mut max_depth = 0usize;
    let mut matching: Vec<usize> = indices
        .iter()
        .copied()
        .filter(|&idx| segments[idx].placement == placement)
        .collect();
    matching.sort_by(|&a, &b| {
        let sa = &segments[a];
        let sb = &segments[b];
        sa.start_x_sp
            .total_cmp(&sb.start_x_sp)
            .then_with(|| sa.staff_index.cmp(&sb.staff_index))
            .then_with(|| sa.span_id.cmp(&sb.span_id))
    });
    for idx in matching {
        let start_x = segments[idx].start_x_sp;
        let end_x = segments[idx].end_x_sp;
        active.retain(|&(active_end, _)| active_end > start_x);
        let used_levels: BTreeSet<usize> = active.iter().map(|&(_, lvl)| lvl).collect();
        let mut level = 0usize;
        while used_levels.contains(&level) {
            level += 1;
        }
        active.push((end_x, level));
        if level + 1 > max_depth {
            max_depth = level + 1;
        }
        let extreme = extreme_by_span
            .get(&segments[idx].span_id)
            .copied()
            .unwrap_or(if placement == OttavaPlacement::AboveStaff {
                STAFF_HALF_HEIGHT_SP
            } else {
                -STAFF_HALF_HEIGHT_SP
            });
        segments[idx].stack_level = level;
        segments[idx].y_offset_sp =
            compute_y_position_sp(segments[idx].kind, extreme, level, config);
    }
    max_depth
}

pub fn plan_ottava_engraving(
    spans: &[OttavaSpan],
    systems: &BTreeMap<u32, SystemSpanBounds>,
    config: &OttavaLayoutConfig,
) -> Result<OttavaEngravingPlan, OttavaError> {
    let _report = validate_ottava_spans(spans, config)?;
    for bounds in systems.values() {
        bounds.validate()?;
    }
    let mut ordered_spans: Vec<&OttavaSpan> = spans.iter().collect();
    ordered_spans.sort_by_key(|s| (s.staff_index, s.start_system, s.start_tick, s.id));

    let mut segments = Vec::new();
    let mut by_system: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut by_span: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    let mut active_staff_indices = BTreeSet::new();
    let mut extreme_by_span = BTreeMap::new();
    let mut total_cross_line_breaks = 0usize;
    let mut total_dash_count = 0usize;

    for span in ordered_spans {
        active_staff_indices.insert(span.staff_index);
        extreme_by_span.insert(span.id, span.max_extreme_staff_pos_sp);
        let total_segments = span.system_count() as usize;
        if span.is_cross_line() {
            total_cross_line_breaks += total_segments.saturating_sub(1);
        }
        let effective_style =
            if config.single_note_text_only && span.note_count <= 1 && !span.is_cross_line() {
                OttavaStyle::TextOnly
            } else {
                span.style
            };

        for seg_idx in 0..total_segments {
            let sys_idx = span.start_system + seg_idx as u32;
            let bounds = systems
                .get(&sys_idx)
                .ok_or(OttavaError::MissingSystemBounds {
                    span_id: span.id,
                    system_index: sys_idx,
                })?;
            let is_continuation = seg_idx > 0;
            let continues_to_next_system = seg_idx + 1 < total_segments;

            let start_x_sp = if is_continuation {
                bounds.first_note_x_sp + config.continuation_indent_sp
            } else {
                span.start_x_sp
            };
            let end_x_sp = if continues_to_next_system {
                (bounds.system_right_edge_sp - config.system_end_padding_sp)
                    .max(bounds.last_note_x_sp)
            } else {
                span.end_x_sp
            };
            if end_x_sp < start_x_sp {
                return Err(OttavaError::ConflictingContinuationAnchor {
                    span_id: span.id,
                    system_index: sys_idx,
                });
            }

            let label_text = if is_continuation {
                span.kind.continuation_label(config.continuation_parens)
            } else {
                span.kind.label().to_string()
            };
            let label_width = span.kind.label_width_estimate_sp(
                config.label_font_size_sp,
                is_continuation,
                config.continuation_parens,
            );
            let bracket_start_x_sp = start_x_sp + label_width + config.label_gap_sp;
            let bracket_len = end_x_sp - bracket_start_x_sp;

            let has_end_hook = match effective_style {
                OttavaStyle::BracketDashed | OttavaStyle::BracketSolid => {
                    !continues_to_next_system && bracket_len >= config.min_bracket_length_sp * 0.25
                }
                OttavaStyle::TextWithHook => !continues_to_next_system,
                OttavaStyle::TextOnly => false,
            };
            let has_loco_marker = !continues_to_next_system && span.explicit_loco_at_end;

            let dashes = match effective_style {
                OttavaStyle::BracketDashed => {
                    if bracket_len >= config.min_bracket_length_sp
                        || is_continuation
                        || continues_to_next_system
                    {
                        compute_dash_segments(bracket_start_x_sp, end_x_sp, &config.dash_pattern)?
                    } else {
                        Vec::new()
                    }
                }
                OttavaStyle::BracketSolid => {
                    if bracket_len > 0.0 {
                        vec![DashSegment {
                            start_x_sp: bracket_start_x_sp,
                            end_x_sp,
                            is_clipped: false,
                        }]
                    } else {
                        Vec::new()
                    }
                }
                OttavaStyle::TextOnly | OttavaStyle::TextWithHook => Vec::new(),
            };
            total_dash_count += dashes.len();

            let initial_extreme = if span.kind.is_above_staff() {
                span.max_extreme_staff_pos_sp.max(bounds.staff_top_pos_sp)
            } else {
                span.max_extreme_staff_pos_sp
                    .min(bounds.staff_bottom_pos_sp)
            };
            extreme_by_span.insert(span.id, initial_extreme);

            let seg = OttavaLineSegment {
                span_id: span.id,
                staff_index: span.staff_index,
                system_index: sys_idx,
                segment_index: seg_idx,
                total_segments,
                kind: span.kind,
                placement: span.kind.placement(),
                style: effective_style,
                label_text,
                is_continuation,
                continues_to_next_system,
                has_end_hook,
                has_loco_marker,
                hook_direction: span.kind.hook_direction(),
                hook_length_sp: if has_end_hook {
                    config.hook_length_sp
                } else {
                    0.0
                },
                start_x_sp,
                bracket_start_x_sp,
                end_x_sp,
                y_offset_sp: compute_y_position_sp(span.kind, initial_extreme, 0, config),
                stack_level: 0,
                dashes,
                effective_semitone_shift: span.kind.semitone_offset(),
            };
            let global_idx = segments.len();
            segments.push(seg);
            by_system.entry(sys_idx).or_default().push(global_idx);
            by_span.entry(span.id).or_default().push(global_idx);
        }
    }

    let mut max_stack_depth_above = 0usize;
    let mut max_stack_depth_below = 0usize;
    for indices in by_system.values() {
        let mut by_staff: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for &idx in indices {
            by_staff
                .entry(segments[idx].staff_index)
                .or_default()
                .push(idx);
        }
        for staff_indices in by_staff.values() {
            let above_depth = assign_stack_levels_for_system(
                staff_indices,
                &mut segments,
                OttavaPlacement::AboveStaff,
                config,
                &extreme_by_span,
            );
            let below_depth = assign_stack_levels_for_system(
                staff_indices,
                &mut segments,
                OttavaPlacement::BelowStaff,
                config,
                &extreme_by_span,
            );
            max_stack_depth_above = max_stack_depth_above.max(above_depth);
            max_stack_depth_below = max_stack_depth_below.max(below_depth);
        }
    }

    Ok(OttavaEngravingPlan {
        segments,
        by_system,
        by_span,
        active_staff_indices,
        total_cross_line_breaks,
        total_dash_count,
        max_stack_depth_above,
        max_stack_depth_below,
    })
}

pub fn check_segment_collision(
    a: &OttavaLineSegment,
    b: &OttavaLineSegment,
    min_vertical_gap_sp: f64,
) -> bool {
    if a.system_index != b.system_index || a.staff_index != b.staff_index {
        return false;
    }
    let horizontal_overlap = a.start_x_sp < b.end_x_sp && b.start_x_sp < a.end_x_sp;
    if !horizontal_overlap {
        return false;
    }
    (a.y_offset_sp - b.y_offset_sp).abs() + 1e-9 < min_vertical_gap_sp
}

pub fn plan_has_zero_same_system_collisions(
    plan: &OttavaEngravingPlan,
    min_vertical_gap_sp: f64,
) -> bool {
    for indices in plan.by_system.values() {
        for i in 0..indices.len() {
            for j in (i + 1)..indices.len() {
                if check_segment_collision(
                    &plan.segments[indices[i]],
                    &plan.segments[indices[j]],
                    min_vertical_gap_sp,
                ) {
                    return false;
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests;
