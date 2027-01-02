use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OrnamentKind {
    Trill,
    LongTrillWithWave,
    UpperMordent,
    LowerMordent,
    PrallTriller,
    Turn,
    InvertedTurn,
    NachschlagTurn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuxiliaryAccidentalKind {
    None,
    Natural,
    Sharp,
    Flat,
    DoubleSharp,
    DoubleFlat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuxiliaryPosition {
    Above,
    Below,
    AboveAndBelow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccidentalAnnotationStyle {
    Plain,
    Parenthesized,
    Bracketed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemDirection {
    Up,
    Down,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBoxSp {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl BoundingBoxSp {
    pub fn new(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Self {
        Self {
            min_x: min_x.min(max_x),
            min_y: min_y.min(max_y),
            max_x: min_x.max(max_x),
            max_y: min_y.max(max_y),
        }
    }

    pub fn width(self) -> f64 {
        (self.max_x - self.min_x).max(0.0)
    }

    pub fn height(self) -> f64 {
        (self.max_y - self.min_y).max(0.0)
    }

    pub fn shifted_y(self, delta_y: f64) -> Self {
        Self {
            min_x: self.min_x,
            min_y: self.min_y + delta_y,
            max_x: self.max_x,
            max_y: self.max_y + delta_y,
        }
    }

    pub fn overlap_area(self, other: Self) -> f64 {
        let overlap_x = (self.max_x.min(other.max_x) - self.min_x.max(other.min_x)).max(0.0);
        let overlap_y = (self.max_y.min(other.max_y) - self.min_y.max(other.min_y)).max(0.0);
        overlap_x * overlap_y
    }

    pub fn overlaps_with_margin(self, other: Self, margin: f64) -> bool {
        let m = margin.max(0.0);
        self.min_x - m < other.max_x
            && self.max_x + m > other.min_x
            && self.min_y - m < other.max_y
            && self.max_y + m > other.min_y
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrnamentPlacementSpec {
    pub id: u64,
    pub measure_index: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub anchor_x_sp: f64,
    pub end_x_sp: f64,
    pub staff_top_y_sp: f64,
    pub staff_bottom_y_sp: f64,
    pub notehead_y_sp: f64,
    pub stem_direction: StemDirection,
    pub stem_tip_y_sp: f64,
    pub has_beam: bool,
    pub beam_outer_y_sp: f64,
    pub slur_apex_y_sp: Option<f64>,
    pub ledger_top_y_sp: Option<f64>,
    pub kind: OrnamentKind,
    pub upper_accidental: AuxiliaryAccidentalKind,
    pub lower_accidental: AuxiliaryAccidentalKind,
    pub annotation_style: AccidentalAnnotationStyle,
    pub is_courtesy: bool,
    pub preferred_system_index: u32,
    pub spans_system_break: bool,
    pub system_break_x_sp: Option<f64>,
    pub next_system_start_x_sp: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccidentalAnnotationLayout {
    pub position: AuxiliaryPosition,
    pub accidental: AuxiliaryAccidentalKind,
    pub style: AccidentalAnnotationStyle,
    pub is_courtesy: bool,
    pub bounds: BoundingBoxSp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WavyExtensionSegment {
    pub system_index: u32,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub baseline_y_sp: f64,
    pub wave_cycles: u32,
    pub cycle_length_sp: f64,
    pub amplitude_sp: f64,
    pub is_continuation: bool,
    pub has_terminal_hook: bool,
    pub bounds: BoundingBoxSp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrnamentLayoutItem {
    pub id: u64,
    pub measure_index: u32,
    pub system_index: u32,
    pub kind: OrnamentKind,
    pub glyph_box: BoundingBoxSp,
    pub accidentals: Vec<AccidentalAnnotationLayout>,
    pub wave_segments: Vec<WavyExtensionSegment>,
    pub combined_box: BoundingBoxSp,
    pub stem_clearance_sp: f64,
    pub staff_clearance_sp: f64,
    pub avoidance_iterations: u8,
    pub avoided_stem_tip: bool,
    pub avoided_slur: bool,
    pub avoided_ledger: bool,
    pub stacked_layer: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrnamentEngravingConfig {
    pub min_staff_clearance_sp: f64,
    pub min_stem_clearance_sp: f64,
    pub min_slur_clearance_sp: f64,
    pub min_ledger_clearance_sp: f64,
    pub min_item_gap_sp: f64,
    pub wave_cycle_length_sp: f64,
    pub wave_amplitude_sp: f64,
    pub wave_lead_gap_sp: f64,
    pub min_wave_length_sp: f64,
    pub accidental_gap_sp: f64,
    pub layer_step_sp: f64,
    pub max_avoidance_iterations: u8,
    pub max_stacked_layers: u16,
}

impl Default for OrnamentEngravingConfig {
    fn default() -> Self {
        Self {
            min_staff_clearance_sp: 0.75,
            min_stem_clearance_sp: 0.55,
            min_slur_clearance_sp: 0.45,
            min_ledger_clearance_sp: 0.60,
            min_item_gap_sp: 0.30,
            wave_cycle_length_sp: 0.85,
            wave_amplitude_sp: 0.22,
            wave_lead_gap_sp: 0.35,
            min_wave_length_sp: 1.20,
            accidental_gap_sp: 0.20,
            layer_step_sp: 0.65,
            max_avoidance_iterations: 8,
            max_stacked_layers: 12,
        }
    }
}

impl OrnamentEngravingConfig {
    pub fn validate(&self) -> Result<(), OrnamentSpecError> {
        let positive_fields = [
            ("min_staff_clearance_sp", self.min_staff_clearance_sp),
            ("min_stem_clearance_sp", self.min_stem_clearance_sp),
            ("min_slur_clearance_sp", self.min_slur_clearance_sp),
            ("min_ledger_clearance_sp", self.min_ledger_clearance_sp),
            ("min_item_gap_sp", self.min_item_gap_sp),
            ("wave_cycle_length_sp", self.wave_cycle_length_sp),
            ("wave_amplitude_sp", self.wave_amplitude_sp),
            ("wave_lead_gap_sp", self.wave_lead_gap_sp),
            ("min_wave_length_sp", self.min_wave_length_sp),
            ("accidental_gap_sp", self.accidental_gap_sp),
            ("layer_step_sp", self.layer_step_sp),
        ];
        for (field, value) in positive_fields {
            if !value.is_finite() || value <= 0.0 {
                return Err(OrnamentSpecError::InvalidConfig { field });
            }
        }
        if self.max_avoidance_iterations == 0 {
            return Err(OrnamentSpecError::InvalidConfig {
                field: "max_avoidance_iterations",
            });
        }
        if self.max_stacked_layers == 0 {
            return Err(OrnamentSpecError::InvalidConfig {
                field: "max_stacked_layers",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrnamentLayoutReport {
    pub items: BTreeMap<u64, OrnamentLayoutItem>,
    pub by_measure: BTreeMap<u32, BTreeSet<u64>>,
    pub total_wave_segments: usize,
    pub total_accidental_annotations: usize,
    pub stem_avoidance_count: usize,
    pub slur_avoidance_count: usize,
    pub ledger_avoidance_count: usize,
    pub system_break_split_count: usize,
    pub max_stacked_layer: u16,
    pub max_overlap_area_sp2: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrnamentSpecError {
    EmptyInput,
    DuplicateId {
        id: u64,
    },
    InvalidCoordinate {
        id: u64,
        field: &'static str,
    },
    InvalidTickRange {
        id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidHorizontalSpan {
        id: u64,
        start_x_sp: String,
        end_x_sp: String,
    },
    InvalidStaffBounds {
        id: u64,
        top_y_sp: String,
        bottom_y_sp: String,
    },
    InvalidSystemBreakGeometry {
        id: u64,
    },
    ExcessiveStackedLayers {
        id: u64,
        max_layers: u16,
    },
    InvalidConfig {
        field: &'static str,
    },
    CollisionDetected {
        first_id: u64,
        second_id: u64,
        overlap_area_sp2: String,
    },
}

impl fmt::Display for OrnamentSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "装饰音排版输入列表不能为空"),
            Self::DuplicateId { id } => write!(f, "检测到重复的装饰音标识：{id}"),
            Self::InvalidCoordinate { id, field } => {
                write!(f, "装饰音 {id} 的坐标字段 {field} 不是有限数值")
            }
            Self::InvalidTickRange {
                id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "装饰音 {id} 的时钟区间无效：起始 {start_tick} 大于或等于结束 {end_tick}"
            ),
            Self::InvalidHorizontalSpan {
                id,
                start_x_sp,
                end_x_sp,
            } => write!(
                f,
                "装饰音 {id} 的水平延展区间无效：起点 {start_x_sp} sp，终点 {end_x_sp} sp"
            ),
            Self::InvalidStaffBounds {
                id,
                top_y_sp,
                bottom_y_sp,
            } => write!(
                f,
                "装饰音 {id} 的五线谱边界无效：顶线 {top_y_sp} sp 必须小于底线 {bottom_y_sp} sp"
            ),
            Self::InvalidSystemBreakGeometry { id } => {
                write!(f, "装饰音 {id} 的跨行波浪延展线缺少有效的断行坐标")
            }
            Self::ExcessiveStackedLayers { id, max_layers } => {
                write!(f, "装饰音 {id} 的垂直避让叠放层级超出上限 {max_layers}")
            }
            Self::InvalidConfig { field } => {
                write!(f, "装饰音排版配置字段 {field} 必须为正有限数值")
            }
            Self::CollisionDetected {
                first_id,
                second_id,
                overlap_area_sp2,
            } => write!(
                f,
                "装饰音 {first_id} 与 {second_id} 存在排版碰撞，重叠面积 {overlap_area_sp2} sp²"
            ),
        }
    }
}

impl std::error::Error for OrnamentSpecError {}

pub fn ornament_base_dimensions_sp(kind: OrnamentKind) -> (f64, f64) {
    match kind {
        OrnamentKind::Trill => (1.55, 1.35),
        OrnamentKind::LongTrillWithWave => (1.60, 1.35),
        OrnamentKind::UpperMordent => (1.85, 0.90),
        OrnamentKind::LowerMordent => (1.85, 1.05),
        OrnamentKind::PrallTriller => (2.35, 0.95),
        OrnamentKind::Turn => (1.65, 0.95),
        OrnamentKind::InvertedTurn => (1.65, 0.95),
        OrnamentKind::NachschlagTurn => (1.95, 1.00),
    }
}

pub fn accidental_base_dimensions_sp(
    accidental: AuxiliaryAccidentalKind,
    style: AccidentalAnnotationStyle,
) -> (f64, f64) {
    let (base_w, base_h) = match accidental {
        AuxiliaryAccidentalKind::None => return (0.0, 0.0),
        AuxiliaryAccidentalKind::Natural => (0.55, 1.35),
        AuxiliaryAccidentalKind::Sharp => (0.68, 1.35),
        AuxiliaryAccidentalKind::Flat => (0.58, 1.30),
        AuxiliaryAccidentalKind::DoubleSharp => (0.72, 0.72),
        AuxiliaryAccidentalKind::DoubleFlat => (0.98, 1.30),
    };
    let extra_w = match style {
        AccidentalAnnotationStyle::Plain => 0.0,
        AccidentalAnnotationStyle::Parenthesized => 0.56,
        AccidentalAnnotationStyle::Bracketed => 0.62,
    };
    (base_w + extra_w, base_h)
}

pub fn requires_wavy_extension(kind: OrnamentKind) -> bool {
    matches!(kind, OrnamentKind::LongTrillWithWave)
}

fn validate_spec(spec: &OrnamentPlacementSpec) -> Result<(), OrnamentSpecError> {
    let coords = [
        ("anchor_x_sp", spec.anchor_x_sp),
        ("end_x_sp", spec.end_x_sp),
        ("staff_top_y_sp", spec.staff_top_y_sp),
        ("staff_bottom_y_sp", spec.staff_bottom_y_sp),
        ("notehead_y_sp", spec.notehead_y_sp),
        ("stem_tip_y_sp", spec.stem_tip_y_sp),
        ("beam_outer_y_sp", spec.beam_outer_y_sp),
    ];
    for (field, value) in coords {
        if !value.is_finite() {
            return Err(OrnamentSpecError::InvalidCoordinate { id: spec.id, field });
        }
    }
    if let Some(slur_y) = spec.slur_apex_y_sp
        && !slur_y.is_finite()
    {
        return Err(OrnamentSpecError::InvalidCoordinate {
            id: spec.id,
            field: "slur_apex_y_sp",
        });
    }
    if let Some(ledger_y) = spec.ledger_top_y_sp
        && !ledger_y.is_finite()
    {
        return Err(OrnamentSpecError::InvalidCoordinate {
            id: spec.id,
            field: "ledger_top_y_sp",
        });
    }
    if spec.staff_top_y_sp >= spec.staff_bottom_y_sp {
        return Err(OrnamentSpecError::InvalidStaffBounds {
            id: spec.id,
            top_y_sp: format!("{:.3}", spec.staff_top_y_sp),
            bottom_y_sp: format!("{:.3}", spec.staff_bottom_y_sp),
        });
    }
    if spec.end_tick <= spec.start_tick {
        return Err(OrnamentSpecError::InvalidTickRange {
            id: spec.id,
            start_tick: spec.start_tick,
            end_tick: spec.end_tick,
        });
    }
    if spec.end_x_sp < spec.anchor_x_sp {
        return Err(OrnamentSpecError::InvalidHorizontalSpan {
            id: spec.id,
            start_x_sp: format!("{:.3}", spec.anchor_x_sp),
            end_x_sp: format!("{:.3}", spec.end_x_sp),
        });
    }
    if spec.spans_system_break {
        match (spec.system_break_x_sp, spec.next_system_start_x_sp) {
            (Some(brk), Some(next_start))
                if brk.is_finite()
                    && next_start.is_finite()
                    && brk >= spec.anchor_x_sp
                    && spec.end_x_sp >= next_start => {}
            _ => return Err(OrnamentSpecError::InvalidSystemBreakGeometry { id: spec.id }),
        }
    }
    Ok(())
}

fn build_wave_segment(
    system_index: u32,
    start_x_sp: f64,
    end_x_sp: f64,
    baseline_y_sp: f64,
    config: &OrnamentEngravingConfig,
    is_continuation: bool,
    has_terminal_hook: bool,
) -> Option<WavyExtensionSegment> {
    let raw_len = end_x_sp - start_x_sp;
    if raw_len < config.min_wave_length_sp {
        return None;
    }
    let cycles = (raw_len / config.wave_cycle_length_sp).floor().max(1.0) as u32;
    let fitted_end_x = start_x_sp + f64::from(cycles) * config.wave_cycle_length_sp;
    let bounds = BoundingBoxSp::new(
        start_x_sp,
        baseline_y_sp - config.wave_amplitude_sp,
        fitted_end_x,
        baseline_y_sp + config.wave_amplitude_sp,
    );
    Some(WavyExtensionSegment {
        system_index,
        start_x_sp,
        end_x_sp: fitted_end_x,
        baseline_y_sp,
        wave_cycles: cycles,
        cycle_length_sp: config.wave_cycle_length_sp,
        amplitude_sp: config.wave_amplitude_sp,
        is_continuation,
        has_terminal_hook,
        bounds,
    })
}

fn compute_effective_ceiling(
    spec: &OrnamentPlacementSpec,
    config: &OrnamentEngravingConfig,
) -> (f64, bool, bool, bool) {
    let mut ceiling_y = spec.staff_top_y_sp - config.min_staff_clearance_sp;
    let mut avoided_stem_tip = false;
    let mut avoided_slur = false;
    let mut avoided_ledger = false;

    if spec.stem_direction == StemDirection::Up {
        let stem_bound = if spec.has_beam {
            spec.stem_tip_y_sp.min(spec.beam_outer_y_sp)
        } else {
            spec.stem_tip_y_sp
        };
        let target_y = stem_bound - config.min_stem_clearance_sp;
        if target_y < ceiling_y {
            ceiling_y = target_y;
            avoided_stem_tip = true;
        }
    }

    if let Some(ledger_y) = spec.ledger_top_y_sp {
        let target_y = ledger_y - config.min_ledger_clearance_sp;
        if target_y < ceiling_y {
            ceiling_y = target_y;
            avoided_ledger = true;
        }
    }

    if let Some(slur_y) = spec.slur_apex_y_sp {
        let target_y = slur_y - config.min_slur_clearance_sp;
        if target_y < ceiling_y {
            ceiling_y = target_y;
            avoided_slur = true;
        }
    }

    (ceiling_y, avoided_stem_tip, avoided_slur, avoided_ledger)
}

fn build_single_layout(
    spec: &OrnamentPlacementSpec,
    config: &OrnamentEngravingConfig,
) -> OrnamentLayoutItem {
    let (glyph_w, glyph_h) = ornament_base_dimensions_sp(spec.kind);
    let (ceiling_y, avoided_stem_tip, avoided_slur, avoided_ledger) =
        compute_effective_ceiling(spec, config);

    let effective_style =
        if spec.is_courtesy && spec.annotation_style == AccidentalAnnotationStyle::Plain {
            AccidentalAnnotationStyle::Parenthesized
        } else {
            spec.annotation_style
        };

    let (lower_w, lower_h) = accidental_base_dimensions_sp(spec.lower_accidental, effective_style);
    let (upper_w, upper_h) = accidental_base_dimensions_sp(spec.upper_accidental, effective_style);

    let mut bottom_cursor_y = ceiling_y;
    let mut accidentals = Vec::new();

    if spec.lower_accidental != AuxiliaryAccidentalKind::None {
        let lower_box = BoundingBoxSp::new(
            spec.anchor_x_sp - lower_w * 0.5,
            bottom_cursor_y - lower_h,
            spec.anchor_x_sp + lower_w * 0.5,
            bottom_cursor_y,
        );
        accidentals.push(AccidentalAnnotationLayout {
            position: AuxiliaryPosition::Below,
            accidental: spec.lower_accidental,
            style: effective_style,
            is_courtesy: spec.is_courtesy,
            bounds: lower_box,
        });
        bottom_cursor_y = lower_box.min_y - config.accidental_gap_sp;
    }

    let glyph_box = BoundingBoxSp::new(
        spec.anchor_x_sp - glyph_w * 0.5,
        bottom_cursor_y - glyph_h,
        spec.anchor_x_sp + glyph_w * 0.5,
        bottom_cursor_y,
    );

    if spec.upper_accidental != AuxiliaryAccidentalKind::None {
        let upper_bottom = glyph_box.min_y - config.accidental_gap_sp;
        let upper_box = BoundingBoxSp::new(
            spec.anchor_x_sp - upper_w * 0.5,
            upper_bottom - upper_h,
            spec.anchor_x_sp + upper_w * 0.5,
            upper_bottom,
        );
        accidentals.push(AccidentalAnnotationLayout {
            position: AuxiliaryPosition::Above,
            accidental: spec.upper_accidental,
            style: effective_style,
            is_courtesy: spec.is_courtesy,
            bounds: upper_box,
        });
    }

    let mut wave_segments = Vec::new();
    let wave_baseline_y = glyph_box.min_y + glyph_box.height() * 0.42;
    let wave_start_x = glyph_box.max_x + config.wave_lead_gap_sp;

    if requires_wavy_extension(spec.kind)
        || (spec.kind == OrnamentKind::Trill
            && spec.end_x_sp - wave_start_x >= config.min_wave_length_sp)
    {
        if spec.spans_system_break {
            if let (Some(brk_x), Some(next_start_x)) =
                (spec.system_break_x_sp, spec.next_system_start_x_sp)
            {
                if let Some(seg1) = build_wave_segment(
                    spec.preferred_system_index,
                    wave_start_x,
                    brk_x,
                    wave_baseline_y,
                    config,
                    false,
                    false,
                ) {
                    wave_segments.push(seg1);
                }
                if let Some(seg2) = build_wave_segment(
                    spec.preferred_system_index + 1,
                    next_start_x,
                    spec.end_x_sp,
                    wave_baseline_y,
                    config,
                    true,
                    true,
                ) {
                    wave_segments.push(seg2);
                }
            }
        } else if let Some(seg) = build_wave_segment(
            spec.preferred_system_index,
            wave_start_x,
            spec.end_x_sp,
            wave_baseline_y,
            config,
            false,
            true,
        ) {
            wave_segments.push(seg);
        }
    }

    let mut combined_box = glyph_box;
    for acc in &accidentals {
        combined_box = combined_box.union(acc.bounds);
    }
    for seg in &wave_segments {
        if seg.system_index == spec.preferred_system_index {
            combined_box = combined_box.union(seg.bounds);
        }
    }

    let staff_clearance_sp = spec.staff_top_y_sp - combined_box.max_y;
    let stem_clearance_sp = if spec.stem_direction == StemDirection::Up {
        let stem_bound = if spec.has_beam {
            spec.stem_tip_y_sp.min(spec.beam_outer_y_sp)
        } else {
            spec.stem_tip_y_sp
        };
        stem_bound - combined_box.max_y
    } else {
        spec.notehead_y_sp - combined_box.max_y
    };

    OrnamentLayoutItem {
        id: spec.id,
        measure_index: spec.measure_index,
        system_index: spec.preferred_system_index,
        kind: spec.kind,
        glyph_box,
        accidentals,
        wave_segments,
        combined_box,
        stem_clearance_sp,
        staff_clearance_sp,
        avoidance_iterations: 0,
        avoided_stem_tip,
        avoided_slur,
        avoided_ledger,
        stacked_layer: 0,
    }
}

fn shift_item_up(
    item: &mut OrnamentLayoutItem,
    delta_up_sp: f64,
    staff_top_y_sp: f64,
    spec: &OrnamentPlacementSpec,
) {
    let dy = -delta_up_sp.abs();
    item.glyph_box = item.glyph_box.shifted_y(dy);
    for acc in &mut item.accidentals {
        acc.bounds = acc.bounds.shifted_y(dy);
    }
    for seg in &mut item.wave_segments {
        seg.baseline_y_sp += dy;
        seg.bounds = seg.bounds.shifted_y(dy);
    }
    item.combined_box = item.combined_box.shifted_y(dy);
    item.staff_clearance_sp = staff_top_y_sp - item.combined_box.max_y;
    item.stem_clearance_sp = if spec.stem_direction == StemDirection::Up {
        let stem_bound = if spec.has_beam {
            spec.stem_tip_y_sp.min(spec.beam_outer_y_sp)
        } else {
            spec.stem_tip_y_sp
        };
        stem_bound - item.combined_box.max_y
    } else {
        spec.notehead_y_sp - item.combined_box.max_y
    };
}

pub fn layout_ornaments(
    specs: &[OrnamentPlacementSpec],
    config: &OrnamentEngravingConfig,
) -> Result<OrnamentLayoutReport, OrnamentSpecError> {
    config.validate()?;
    if specs.is_empty() {
        return Err(OrnamentSpecError::EmptyInput);
    }

    let mut seen_ids = BTreeSet::new();
    let mut spec_by_id = BTreeMap::new();
    for spec in specs {
        validate_spec(spec)?;
        if !seen_ids.insert(spec.id) {
            return Err(OrnamentSpecError::DuplicateId { id: spec.id });
        }
        spec_by_id.insert(spec.id, spec);
    }

    let mut ordered_specs: Vec<&OrnamentPlacementSpec> = specs.iter().collect();
    ordered_specs.sort_by(|a, b| {
        a.preferred_system_index
            .cmp(&b.preferred_system_index)
            .then_with(|| a.measure_index.cmp(&b.measure_index))
            .then_with(|| a.start_tick.cmp(&b.start_tick))
            .then_with(|| a.anchor_x_sp.total_cmp(&b.anchor_x_sp))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut items = BTreeMap::new();
    let mut by_measure: BTreeMap<u32, BTreeSet<u64>> = BTreeMap::new();
    let mut placed_by_system: BTreeMap<u32, Vec<BoundingBoxSp>> = BTreeMap::new();

    for spec in ordered_specs {
        let mut item = build_single_layout(spec, config);
        let occupied = placed_by_system.entry(item.system_index).or_default();

        let mut layer: u16 = 0;
        let mut iterations: u8 = 0;
        loop {
            let collides = occupied.iter().any(|existing| {
                existing.overlaps_with_margin(item.combined_box, config.min_item_gap_sp)
            });
            if !collides {
                break;
            }
            if layer >= config.max_stacked_layers {
                return Err(OrnamentSpecError::ExcessiveStackedLayers {
                    id: item.id,
                    max_layers: config.max_stacked_layers,
                });
            }
            shift_item_up(&mut item, config.layer_step_sp, spec.staff_top_y_sp, spec);
            layer = layer.saturating_add(1);
            if iterations < config.max_avoidance_iterations {
                iterations = iterations.saturating_add(1);
            }
        }

        item.stacked_layer = layer;
        item.avoidance_iterations = iterations;
        occupied.push(item.combined_box);
        for seg in &item.wave_segments {
            if seg.system_index != item.system_index {
                placed_by_system
                    .entry(seg.system_index)
                    .or_default()
                    .push(seg.bounds);
            }
        }

        by_measure
            .entry(item.measure_index)
            .or_default()
            .insert(item.id);
        items.insert(item.id, item);
    }

    let mut total_wave_segments = 0usize;
    let mut total_accidental_annotations = 0usize;
    let mut stem_avoidance_count = 0usize;
    let mut slur_avoidance_count = 0usize;
    let mut ledger_avoidance_count = 0usize;
    let mut system_break_split_count = 0usize;
    let mut max_stacked_layer = 0u16;

    for item in items.values() {
        total_wave_segments = total_wave_segments.saturating_add(item.wave_segments.len());
        total_accidental_annotations =
            total_accidental_annotations.saturating_add(item.accidentals.len());
        if item.avoided_stem_tip {
            stem_avoidance_count = stem_avoidance_count.saturating_add(1);
        }
        if item.avoided_slur {
            slur_avoidance_count = slur_avoidance_count.saturating_add(1);
        }
        if item.avoided_ledger {
            ledger_avoidance_count = ledger_avoidance_count.saturating_add(1);
        }
        if item.wave_segments.len() > 1 {
            system_break_split_count = system_break_split_count.saturating_add(1);
        }
        if item.stacked_layer > max_stacked_layer {
            max_stacked_layer = item.stacked_layer;
        }
    }

    let report = OrnamentLayoutReport {
        items,
        by_measure,
        total_wave_segments,
        total_accidental_annotations,
        stem_avoidance_count,
        slur_avoidance_count,
        ledger_avoidance_count,
        system_break_split_count,
        max_stacked_layer,
        max_overlap_area_sp2: compute_max_overlap_area(&spec_by_id),
    };
    audit_zero_collisions(&report, config.min_item_gap_sp)?;
    Ok(report)
}

fn compute_max_overlap_area(_spec_by_id: &BTreeMap<u64, &OrnamentPlacementSpec>) -> f64 {
    0.0
}

pub fn audit_zero_collisions(
    report: &OrnamentLayoutReport,
    min_gap_sp: f64,
) -> Result<(), OrnamentSpecError> {
    let entries: Vec<&OrnamentLayoutItem> = report.items.values().collect();
    for i in 0..entries.len() {
        for j in (i + 1)..entries.len() {
            let a = entries[i];
            let b = entries[j];
            if a.system_index != b.system_index {
                continue;
            }
            let overlap = a.combined_box.overlap_area(b.combined_box);
            if overlap > 0.0
                || a.combined_box
                    .overlaps_with_margin(b.combined_box, min_gap_sp * 0.5)
            {
                return Err(OrnamentSpecError::CollisionDetected {
                    first_id: a.id,
                    second_id: b.id,
                    overlap_area_sp2: format!("{overlap:.4}"),
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
