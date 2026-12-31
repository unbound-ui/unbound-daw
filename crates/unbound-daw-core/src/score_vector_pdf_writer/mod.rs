use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Write as _};

pub const SCORE_VECTOR_PDF_WRITER_KEY: &str = "score_vector_pdf_writer_v1";

pub const MM_PER_STAFF_SPACE: f32 = 1.75;
pub const MIN_STAFF_SPACE_MM: f32 = 0.8;
pub const MAX_STAFF_SPACE_MM: f32 = 3.5;
pub const MM_TO_PT: f32 = 72.0 / 25.4;

pub const BEZIER_KAPPA: f32 = 0.552_284_8;
pub const NOTEHEAD_WIDTH_SP: f32 = 1.18;
pub const NOTEHEAD_HEIGHT_SP: f32 = 1.0;
pub const WHOLE_NOTEHEAD_WIDTH_SP: f32 = 1.5;
pub const NOTEHEAD_TILT_DEG: f32 = -20.0;
pub const HALF_NOTE_INNER_SCALE_X: f32 = 0.72;
pub const HALF_NOTE_INNER_SCALE_Y: f32 = 0.42;
pub const WHOLE_NOTE_INNER_SCALE_X: f32 = 0.54;
pub const WHOLE_NOTE_INNER_SCALE_Y: f32 = 0.62;

pub const MIN_BEAM_SLOPE: f32 = -0.25;
pub const MAX_BEAM_SLOPE: f32 = 0.25;
pub const BEAM_THICKNESS_SP: f32 = 0.5;
pub const BEAM_GAP_SP: f32 = 0.25;
pub const STEM_MIN_LENGTH_SP: f32 = 2.5;
pub const STEM_THICKNESS_SP: f32 = 0.12;

pub const STAFF_LINE_COUNT: usize = 5;
pub const STAFF_LINE_THICKNESS_SP: f32 = 0.13;
pub const BARLINE_THICKNESS_SP: f32 = 0.16;
pub const LEDGER_LINE_WIDTH_SP: f32 = 1.8;
pub const LEDGER_LINE_THICKNESS_SP: f32 = 0.16;
pub const DOT_RADIUS_SP: f32 = 0.2;

pub const TIE_ENDPOINT_CLEARANCE_SP: f32 = 0.35;
pub const TIE_DOT_CLEARANCE_SP: f32 = 0.25;
pub const TIE_HEIGHT_BASE_SP: f32 = 0.45;
pub const TIE_HEIGHT_SPAN_FACTOR: f32 = 0.08;
pub const TIE_MIN_HEIGHT_SP: f32 = 0.55;
pub const TIE_MAX_HEIGHT_SP: f32 = 1.8;
pub const TIE_COLLISION_LIFT_STEP_SP: f32 = 0.35;
pub const TIE_COLLISION_MAX_ROUNDS: usize = 3;
pub const TIE_MID_THICKNESS_SP: f32 = 0.2;
pub const SLUR_MID_THICKNESS_SP: f32 = 0.26;
pub const CURVE_TIP_THICKNESS_SP: f32 = 0.05;
pub const SYSTEM_BREAK_RIGHT_EXT_SP: f32 = 0.6;
pub const SYSTEM_BREAK_LEFT_EXT_SP: f32 = 0.5;

const FLOAT_EPS: f32 = 1e-4;
const PDF_HEADER: &[u8] = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n";
const CURVE_SAMPLE_STEPS: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScorePdfWriterError {
    InvalidPageDimensions,
    InvalidStaffSpace,
    InvalidMargins,
    EmptyDocument,
    InvalidCoordinate,
    InvalidBeamInput,
    InvalidPageIndex {
        page_index: usize,
        page_count: usize,
    },
    PdfValidationFailed(String),
}

impl fmt::Display for ScorePdfWriterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPageDimensions => formatter.write_str("页面宽高必须为有限正数"),
            Self::InvalidStaffSpace => {
                formatter.write_str("五线谱线距必须为有限正数且位于 0.8 到 3.5 毫米之间")
            }
            Self::InvalidMargins => {
                formatter.write_str("页面边距或装订线参数无效，版心宽高必须大于零")
            }
            Self::EmptyDocument => formatter.write_str("文档页数必须至少为一页"),
            Self::InvalidCoordinate => formatter.write_str("矢量坐标包含非有限数值"),
            Self::InvalidBeamInput => formatter.write_str("符杠计算至少需要两个有效锚点"),
            Self::InvalidPageIndex {
                page_index,
                page_count,
            } => write!(
                formatter,
                "页面索引 {page_index} 超出文档总页数 {page_count} 范围"
            ),
            Self::PdfValidationFailed(reason) => {
                write!(formatter, "PDF 结构校验失败：{reason}")
            }
        }
    }
}

impl Error for ScorePdfWriterError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointSp {
    pub x: f32,
    pub y: f32,
}

impl PointSp {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    pub fn offset(self, dx: f32, dy: f32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
        }
    }

    pub fn to_pdf_pt(
        self,
        origin_x_mm: f32,
        origin_y_mm: f32,
        page_height_mm: f32,
        staff_space_mm: f32,
    ) -> (f32, f32) {
        let x_mm = origin_x_mm + sp_to_mm(self.x, staff_space_mm);
        let y_mm = origin_y_mm + sp_to_mm(self.y, staff_space_mm);
        (mm_to_pt(x_mm), mm_to_pt(page_height_mm - y_mm))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectSp {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl RectSp {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn contains(self, point: PointSp) -> bool {
        point.x >= self.x - FLOAT_EPS
            && point.x <= self.x + self.width + FLOAT_EPS
            && point.y >= self.y - FLOAT_EPS
            && point.y <= self.y + self.height + FLOAT_EPS
    }

    pub fn intersects(self, other: Self) -> bool {
        self.x <= other.x + other.width + FLOAT_EPS
            && self.x + self.width >= other.x - FLOAT_EPS
            && self.y <= other.y + other.height + FLOAT_EPS
            && self.y + self.height >= other.y - FLOAT_EPS
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierSegment {
    pub p0: PointSp,
    pub p1: PointSp,
    pub p2: PointSp,
    pub p3: PointSp,
}

impl CubicBezierSegment {
    pub fn evaluate(self, t: f32) -> PointSp {
        let u = 1.0 - t;
        let uu = u * u;
        let tt = t * t;
        let uuu = uu * u;
        let ttt = tt * t;
        let b1 = 3.0 * uu * t;
        let b2 = 3.0 * u * tt;
        PointSp {
            x: uuu * self.p0.x + b1 * self.p1.x + b2 * self.p2.x + ttt * self.p3.x,
            y: uuu * self.p0.y + b1 * self.p1.y + b2 * self.p2.y + ttt * self.p3.y,
        }
    }

    pub fn reversed(self) -> Self {
        Self {
            p0: self.p3,
            p1: self.p2,
            p2: self.p1,
            p3: self.p0,
        }
    }

    pub fn bounding_box(self) -> RectSp {
        let mut min_x = self.p0.x;
        let mut max_x = self.p0.x;
        let mut min_y = self.p0.y;
        let mut max_y = self.p0.y;
        for step in 1..=CURVE_SAMPLE_STEPS {
            let t = step as f32 / CURVE_SAMPLE_STEPS as f32;
            let pt = self.evaluate(t);
            min_x = min_x.min(pt.x);
            max_x = max_x.max(pt.x);
            min_y = min_y.min(pt.y);
            max_y = max_y.max(pt.y);
        }
        RectSp::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CubicBezierPath {
    pub start: PointSp,
    pub segments: Vec<CubicBezierSegment>,
    pub closed: bool,
}

pub fn sp_to_mm(value_sp: f32, staff_space_mm: f32) -> f32 {
    value_sp * staff_space_mm
}

pub fn mm_to_pt(value_mm: f32) -> f32 {
    value_mm * MM_TO_PT
}

pub fn sp_to_pt(value_sp: f32, staff_space_mm: f32) -> f32 {
    mm_to_pt(sp_to_mm(value_sp, staff_space_mm))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteheadKind {
    Solid,
    Half,
    Whole,
}

fn rotate_point(dx: f32, dy: f32, cos_a: f32, sin_a: f32) -> (f32, f32) {
    (dx * cos_a - dy * sin_a, dx * sin_a + dy * cos_a)
}

fn build_rotated_ellipse(
    center: PointSp,
    rx: f32,
    ry: f32,
    angle_deg: f32,
    clockwise: bool,
) -> CubicBezierPath {
    let rad = angle_deg.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();
    let kx = rx * BEZIER_KAPPA;
    let ky = ry * BEZIER_KAPPA;

    let raw_quads: [((f32, f32), (f32, f32), (f32, f32), (f32, f32)); 4] = if clockwise {
        [
            ((rx, 0.0), (rx, ky), (kx, ry), (0.0, ry)),
            ((0.0, ry), (-kx, ry), (-rx, ky), (-rx, 0.0)),
            ((-rx, 0.0), (-rx, -ky), (-kx, -ry), (0.0, -ry)),
            ((0.0, -ry), (kx, -ry), (rx, -ky), (rx, 0.0)),
        ]
    } else {
        [
            ((rx, 0.0), (rx, -ky), (kx, -ry), (0.0, -ry)),
            ((0.0, -ry), (-kx, -ry), (-rx, -ky), (-rx, 0.0)),
            ((-rx, 0.0), (-rx, ky), (-kx, ry), (0.0, ry)),
            ((0.0, ry), (kx, ry), (rx, ky), (rx, 0.0)),
        ]
    };

    let map_pt = |(dx, dy): (f32, f32)| -> PointSp {
        let (rx_p, ry_p) = rotate_point(dx, dy, cos_a, sin_a);
        PointSp::new(center.x + rx_p, center.y + ry_p)
    };

    let start = map_pt(raw_quads[0].0);
    let mut segments = Vec::with_capacity(4);
    for quad in raw_quads {
        segments.push(CubicBezierSegment {
            p0: map_pt(quad.0),
            p1: map_pt(quad.1),
            p2: map_pt(quad.2),
            p3: map_pt(quad.3),
        });
    }

    CubicBezierPath {
        start,
        segments,
        closed: true,
    }
}

pub fn build_elliptical_notehead(
    center: PointSp,
    kind: NoteheadKind,
) -> Result<Vec<CubicBezierPath>, ScorePdfWriterError> {
    if !center.is_finite() {
        return Err(ScorePdfWriterError::InvalidCoordinate);
    }

    match kind {
        NoteheadKind::Solid => {
            let rx = NOTEHEAD_WIDTH_SP * 0.5;
            let ry = NOTEHEAD_HEIGHT_SP * 0.5;
            Ok(vec![build_rotated_ellipse(
                center,
                rx,
                ry,
                NOTEHEAD_TILT_DEG,
                true,
            )])
        }
        NoteheadKind::Half => {
            let outer_rx = NOTEHEAD_WIDTH_SP * 0.5;
            let outer_ry = NOTEHEAD_HEIGHT_SP * 0.5;
            let inner_rx = outer_rx * HALF_NOTE_INNER_SCALE_X;
            let inner_ry = outer_ry * HALF_NOTE_INNER_SCALE_Y;
            Ok(vec![
                build_rotated_ellipse(center, outer_rx, outer_ry, NOTEHEAD_TILT_DEG, true),
                build_rotated_ellipse(center, inner_rx, inner_ry, NOTEHEAD_TILT_DEG, false),
            ])
        }
        NoteheadKind::Whole => {
            let outer_rx = WHOLE_NOTEHEAD_WIDTH_SP * 0.5;
            let outer_ry = NOTEHEAD_HEIGHT_SP * 0.5;
            let inner_rx = outer_rx * WHOLE_NOTE_INNER_SCALE_X;
            let inner_ry = outer_ry * WHOLE_NOTE_INNER_SCALE_Y;
            Ok(vec![
                build_rotated_ellipse(center, outer_rx, outer_ry, 0.0, true),
                build_rotated_ellipse(center, inner_rx, inner_ry, -52.0, false),
            ])
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamAnchor {
    pub x_sp: f32,
    pub y_sp: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamGeometry {
    pub x_start_sp: f32,
    pub y_start_sp: f32,
    pub x_end_sp: f32,
    pub y_end_sp: f32,
    pub raw_slope: f32,
    pub clamped_slope: f32,
    pub forced_horizontal: bool,
    pub stem_up: bool,
    pub thickness_sp: f32,
    pub beam_level_count: u8,
}

impl BeamGeometry {
    pub fn y_at(self, x_sp: f32) -> f32 {
        let dx = x_sp - self.x_start_sp;
        self.y_start_sp + dx * self.clamped_slope
    }
}

fn should_force_horizontal_beam(anchors: &[BeamAnchor]) -> bool {
    if anchors.len() < 2 {
        return true;
    }
    let first_y = anchors[0].y_sp;
    if anchors
        .iter()
        .all(|a| (a.y_sp - first_y).abs() <= FLOAT_EPS)
    {
        return true;
    }
    let mut prev_sign: i8 = 0;
    let mut reversals = 0usize;
    for pair in anchors.windows(2) {
        let dy = pair[1].y_sp - pair[0].y_sp;
        if dy.abs() <= FLOAT_EPS {
            continue;
        }
        let sign = if dy > 0.0 { 1 } else { -1 };
        if prev_sign != 0 && sign != prev_sign {
            reversals = reversals.saturating_add(1);
        }
        prev_sign = sign;
    }
    reversals >= 1 && (anchors[anchors.len() - 1].y_sp - first_y).abs() <= 0.5
}

pub fn compute_beam_geometry(
    anchors: &[BeamAnchor],
    stem_up: bool,
    beam_level_count: u8,
) -> Result<BeamGeometry, ScorePdfWriterError> {
    if anchors.len() < 2 {
        return Err(ScorePdfWriterError::InvalidBeamInput);
    }
    if anchors
        .iter()
        .any(|a| !a.x_sp.is_finite() || !a.y_sp.is_finite())
    {
        return Err(ScorePdfWriterError::InvalidCoordinate);
    }

    let mut ordered: Vec<BeamAnchor> = anchors.to_vec();
    ordered.sort_by(|a, b| a.x_sp.total_cmp(&b.x_sp));

    let x_start = ordered[0].x_sp;
    let x_end = ordered[ordered.len() - 1].x_sp;
    let span_x = x_end - x_start;
    if span_x <= FLOAT_EPS {
        return Err(ScorePdfWriterError::InvalidBeamInput);
    }

    let n = ordered.len() as f32;
    let mean_x: f32 = ordered.iter().map(|a| a.x_sp).sum::<f32>() / n;
    let mean_y: f32 = ordered.iter().map(|a| a.y_sp).sum::<f32>() / n;

    let mut cov_xy = 0.0f32;
    let mut var_x = 0.0f32;
    for anchor in &ordered {
        let dx = anchor.x_sp - mean_x;
        let dy = anchor.y_sp - mean_y;
        cov_xy += dx * dy;
        var_x += dx * dx;
    }

    let raw_slope = if var_x > FLOAT_EPS {
        cov_xy / var_x
    } else {
        0.0
    };
    let forced_horizontal = should_force_horizontal_beam(&ordered);
    let clamped_slope = if forced_horizontal {
        0.0
    } else {
        raw_slope.clamp(MIN_BEAM_SLOPE, MAX_BEAM_SLOPE)
    };

    let stem_dir = if stem_up { -1.0f32 } else { 1.0f32 };
    let mut intercept = mean_y - clamped_slope * mean_x + stem_dir * STEM_MIN_LENGTH_SP;

    if stem_up {
        for anchor in &ordered {
            let max_allowed_beam_y = anchor.y_sp - STEM_MIN_LENGTH_SP;
            let current_beam_y = intercept + clamped_slope * anchor.x_sp;
            if current_beam_y > max_allowed_beam_y {
                intercept -= current_beam_y - max_allowed_beam_y;
            }
        }
    } else {
        for anchor in &ordered {
            let min_allowed_beam_y = anchor.y_sp + STEM_MIN_LENGTH_SP;
            let current_beam_y = intercept + clamped_slope * anchor.x_sp;
            if current_beam_y < min_allowed_beam_y {
                intercept += min_allowed_beam_y - current_beam_y;
            }
        }
    }

    let y_start = intercept + clamped_slope * x_start;
    let y_end = intercept + clamped_slope * x_end;

    Ok(BeamGeometry {
        x_start_sp: x_start,
        y_start_sp: y_start,
        x_end_sp: x_end,
        y_end_sp: y_end,
        raw_slope,
        clamped_slope,
        forced_horizontal,
        stem_up,
        thickness_sp: BEAM_THICKNESS_SP,
        beam_level_count: beam_level_count.max(1),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveDirection {
    Above,
    Below,
}

impl CurveDirection {
    fn sign_y(self) -> f32 {
        match self {
            Self::Above => -1.0,
            Self::Below => 1.0,
        }
    }

    fn flipped(self) -> Self {
        match self {
            Self::Above => Self::Below,
            Self::Below => Self::Above,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TieSlurKind {
    Tie,
    Slur,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TieSlurSpec {
    pub kind: TieSlurKind,
    pub start: PointSp,
    pub end: PointSp,
    pub stem_up: bool,
    pub has_dot_at_start: bool,
    pub direction_override: Option<CurveDirection>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TieSlurCurve {
    pub outer: CubicBezierSegment,
    pub inner: CubicBezierSegment,
    pub direction: CurveDirection,
    pub arc_height_sp: f32,
    pub lift_rounds: usize,
    pub flipped: bool,
}

pub fn compute_curve_arc_height_sp(span_x_sp: f32) -> f32 {
    (TIE_HEIGHT_BASE_SP + TIE_HEIGHT_SPAN_FACTOR * span_x_sp.abs())
        .clamp(TIE_MIN_HEIGHT_SP, TIE_MAX_HEIGHT_SP)
}

fn curve_hits_obstacles(segment: CubicBezierSegment, obstacles: &[RectSp]) -> bool {
    if obstacles.is_empty() {
        return false;
    }
    for step in 1..CURVE_SAMPLE_STEPS {
        let t = step as f32 / CURVE_SAMPLE_STEPS as f32;
        let pt = segment.evaluate(t);
        if obstacles.iter().any(|rect| rect.contains(pt)) {
            return true;
        }
    }
    false
}

fn make_ribbon_segments(
    p0: PointSp,
    p3: PointSp,
    direction: CurveDirection,
    arc_height_sp: f32,
    mid_thickness_sp: f32,
) -> (CubicBezierSegment, CubicBezierSegment) {
    let dir_y = direction.sign_y();
    let dx = p3.x - p0.x;
    let dy = p3.y - p0.y;
    let c1_x = p0.x + dx * 0.25;
    let c2_x = p0.x + dx * 0.75;
    let base_c1_y = p0.y + dy * 0.25;
    let base_c2_y = p0.y + dy * 0.75;

    let outer_lift = dir_y * (arc_height_sp + mid_thickness_sp * 0.5);
    let inner_lift = dir_y * (arc_height_sp - mid_thickness_sp * 0.5).max(0.05);

    let outer = CubicBezierSegment {
        p0: p0.offset(0.0, dir_y * CURVE_TIP_THICKNESS_SP * 0.5),
        p1: PointSp::new(c1_x, base_c1_y + outer_lift),
        p2: PointSp::new(c2_x, base_c2_y + outer_lift),
        p3: p3.offset(0.0, dir_y * CURVE_TIP_THICKNESS_SP * 0.5),
    };

    let inner = CubicBezierSegment {
        p0: p0.offset(0.0, -dir_y * CURVE_TIP_THICKNESS_SP * 0.5),
        p1: PointSp::new(c1_x, base_c1_y + inner_lift),
        p2: PointSp::new(c2_x, base_c2_y + inner_lift),
        p3: p3.offset(0.0, -dir_y * CURVE_TIP_THICKNESS_SP * 0.5),
    };

    (outer, inner)
}

pub fn build_tie_slur_curve(
    spec: TieSlurSpec,
    obstacles: &[RectSp],
) -> Result<TieSlurCurve, ScorePdfWriterError> {
    if !spec.start.is_finite() || !spec.end.is_finite() {
        return Err(ScorePdfWriterError::InvalidCoordinate);
    }

    let (left, right) = if spec.start.x <= spec.end.x {
        (spec.start, spec.end)
    } else {
        (spec.end, spec.start)
    };

    let start_pad = if spec.has_dot_at_start {
        TIE_ENDPOINT_CLEARANCE_SP + TIE_DOT_CLEARANCE_SP
    } else {
        TIE_ENDPOINT_CLEARANCE_SP
    };
    let end_pad = TIE_ENDPOINT_CLEARANCE_SP;
    let raw_span = right.x - left.x;

    let (p0, p3) = if raw_span > start_pad + end_pad + 0.3 {
        (left.offset(start_pad, 0.0), right.offset(-end_pad, 0.0))
    } else {
        (left, right)
    };

    let span_x = (p3.x - p0.x).abs();
    let base_height = compute_curve_arc_height_sp(span_x);
    let mid_thickness = match spec.kind {
        TieSlurKind::Tie => TIE_MID_THICKNESS_SP,
        TieSlurKind::Slur => SLUR_MID_THICKNESS_SP,
    };

    let initial_dir = spec.direction_override.unwrap_or(if spec.stem_up {
        CurveDirection::Below
    } else {
        CurveDirection::Above
    });

    let mut direction = initial_dir;
    let mut flipped = false;

    for flip_attempt in 0..=1 {
        if flip_attempt == 1 {
            direction = initial_dir.flipped();
            flipped = true;
        }
        let mut height = base_height;
        for round in 0..=TIE_COLLISION_MAX_ROUNDS {
            let (outer, inner) = make_ribbon_segments(p0, p3, direction, height, mid_thickness);
            if !curve_hits_obstacles(outer, obstacles) {
                return Ok(TieSlurCurve {
                    outer,
                    inner,
                    direction,
                    arc_height_sp: height,
                    lift_rounds: round,
                    flipped,
                });
            }
            if round < TIE_COLLISION_MAX_ROUNDS {
                height += TIE_COLLISION_LIFT_STEP_SP;
            }
        }
    }

    let fallback_height =
        base_height + TIE_COLLISION_LIFT_STEP_SP * TIE_COLLISION_MAX_ROUNDS as f32;
    let (outer, inner) = make_ribbon_segments(p0, p3, initial_dir, fallback_height, mid_thickness);
    Ok(TieSlurCurve {
        outer,
        inner,
        direction: initial_dir,
        arc_height_sp: fallback_height,
        lift_rounds: TIE_COLLISION_MAX_ROUNDS,
        flipped: false,
    })
}

pub fn split_cross_system_curve(
    kind: TieSlurKind,
    start: PointSp,
    first_system_barline_x: f32,
    second_system_clef_end_x: f32,
    end: PointSp,
    stem_up: bool,
) -> Result<(TieSlurCurve, TieSlurCurve), ScorePdfWriterError> {
    if !start.is_finite()
        || !end.is_finite()
        || !first_system_barline_x.is_finite()
        || !second_system_clef_end_x.is_finite()
    {
        return Err(ScorePdfWriterError::InvalidCoordinate);
    }

    let first_end = PointSp::new(first_system_barline_x + SYSTEM_BREAK_RIGHT_EXT_SP, start.y);
    let second_start = PointSp::new(second_system_clef_end_x - SYSTEM_BREAK_LEFT_EXT_SP, end.y);

    let first = build_tie_slur_curve(
        TieSlurSpec {
            kind,
            start,
            end: first_end,
            stem_up,
            has_dot_at_start: false,
            direction_override: None,
        },
        &[],
    )?;
    let second = build_tie_slur_curve(
        TieSlurSpec {
            kind,
            start: second_start,
            end,
            stem_up,
            has_dot_at_start: false,
            direction_override: None,
        },
        &[],
    )?;

    Ok((first, second))
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdfPageConfig {
    pub page_width_mm: f32,
    pub page_height_mm: f32,
    pub margin_left_mm: f32,
    pub margin_right_mm: f32,
    pub margin_top_mm: f32,
    pub margin_bottom_mm: f32,
    pub binding_gutter_mm: f32,
    pub staff_space_mm: f32,
    pub title: String,
}

impl PdfPageConfig {
    pub fn a4_default(title: &str) -> Self {
        Self {
            page_width_mm: 210.0,
            page_height_mm: 297.0,
            margin_left_mm: 16.0,
            margin_right_mm: 16.0,
            margin_top_mm: 18.0,
            margin_bottom_mm: 18.0,
            binding_gutter_mm: 6.0,
            staff_space_mm: MM_PER_STAFF_SPACE,
            title: String::from(title),
        }
    }

    pub fn validate(&self) -> Result<(), ScorePdfWriterError> {
        if !self.page_width_mm.is_finite()
            || !self.page_height_mm.is_finite()
            || self.page_width_mm <= 0.0
            || self.page_height_mm <= 0.0
        {
            return Err(ScorePdfWriterError::InvalidPageDimensions);
        }
        if !self.staff_space_mm.is_finite()
            || self.staff_space_mm < MIN_STAFF_SPACE_MM
            || self.staff_space_mm > MAX_STAFF_SPACE_MM
        {
            return Err(ScorePdfWriterError::InvalidStaffSpace);
        }
        let margins = [
            self.margin_left_mm,
            self.margin_right_mm,
            self.margin_top_mm,
            self.margin_bottom_mm,
            self.binding_gutter_mm,
        ];
        if margins.iter().any(|m| !m.is_finite() || *m < 0.0) {
            return Err(ScorePdfWriterError::InvalidMargins);
        }
        let usable_w = self.page_width_mm
            - self.margin_left_mm
            - self.margin_right_mm
            - self.binding_gutter_mm;
        let usable_h = self.page_height_mm - self.margin_top_mm - self.margin_bottom_mm;
        if usable_w <= 0.0 || usable_h <= 0.0 {
            return Err(ScorePdfWriterError::InvalidMargins);
        }
        Ok(())
    }

    pub fn content_origin_x_mm(&self, page_index: usize) -> f32 {
        if page_index % 2 == 0 {
            self.margin_left_mm + self.binding_gutter_mm
        } else {
            self.margin_left_mm
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfStaff {
    pub x_start_sp: f32,
    pub x_end_sp: f32,
    pub y_top_sp: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfBarline {
    pub x_sp: f32,
    pub y_top_sp: f32,
    pub y_bottom_sp: f32,
    pub thickness_sp: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfNotehead {
    pub center: PointSp,
    pub kind: NoteheadKind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfStem {
    pub x_sp: f32,
    pub y_start_sp: f32,
    pub y_end_sp: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfLedgerLine {
    pub center_x_sp: f32,
    pub y_sp: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfDot {
    pub center: PointSp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdfTextLabel {
    pub pos: PointSp,
    pub font_size_pt: f32,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PdfPageContent {
    pub staves: Vec<PdfStaff>,
    pub barlines: Vec<PdfBarline>,
    pub ledger_lines: Vec<PdfLedgerLine>,
    pub noteheads: Vec<PdfNotehead>,
    pub stems: Vec<PdfStem>,
    pub dots: Vec<PdfDot>,
    pub beams: Vec<BeamGeometry>,
    pub curves: Vec<TieSlurCurve>,
    pub labels: Vec<PdfTextLabel>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdfScoreDocument {
    pub config: PdfPageConfig,
    pub pages: Vec<PdfPageContent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfValidationReport {
    pub object_count: usize,
    pub page_count: usize,
    pub xref_offset: usize,
    pub has_elliptical_bezier: bool,
}

fn pdf_escape_ascii(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii_graphic() || c == ' ' => out.push(c),
            _ => {}
        }
    }
    out
}

fn write_path_ops(
    stream: &mut String,
    path: &CubicBezierPath,
    origin_x_mm: f32,
    origin_y_mm: f32,
    page_height_mm: f32,
    staff_space_mm: f32,
) {
    let (sx, sy) = path
        .start
        .to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);
    let _ = writeln!(stream, "{sx:.3} {sy:.3} m");
    for seg in &path.segments {
        let (x1, y1) = seg
            .p1
            .to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);
        let (x2, y2) = seg
            .p2
            .to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);
        let (x3, y3) = seg
            .p3
            .to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);
        let _ = writeln!(stream, "{x1:.3} {y1:.3} {x2:.3} {y2:.3} {x3:.3} {y3:.3} c");
    }
    if path.closed {
        stream.push_str("h\n");
    }
}

fn write_notehead_pdf_ops(
    stream: &mut String,
    notehead: PdfNotehead,
    origin_x_mm: f32,
    origin_y_mm: f32,
    page_height_mm: f32,
    staff_space_mm: f32,
) -> Result<(), ScorePdfWriterError> {
    let paths = build_elliptical_notehead(notehead.center, notehead.kind)?;
    for path in &paths {
        write_path_ops(
            stream,
            path,
            origin_x_mm,
            origin_y_mm,
            page_height_mm,
            staff_space_mm,
        );
    }
    match notehead.kind {
        NoteheadKind::Solid => stream.push_str("f\n"),
        NoteheadKind::Half | NoteheadKind::Whole => stream.push_str("f*\n"),
    }
    Ok(())
}

fn write_beam_pdf_ops(
    stream: &mut String,
    beam: BeamGeometry,
    origin_x_mm: f32,
    origin_y_mm: f32,
    page_height_mm: f32,
    staff_space_mm: f32,
) -> Result<(), ScorePdfWriterError> {
    let dir_y = if beam.stem_up { 1.0f32 } else { -1.0f32 };
    let step_y = beam.thickness_sp + BEAM_GAP_SP;
    for level in 0..beam.beam_level_count.max(1) {
        let level_offset = dir_y * (level as f32) * step_y;
        let top_start = PointSp::new(beam.x_start_sp, beam.y_start_sp + level_offset);
        let top_end = PointSp::new(beam.x_end_sp, beam.y_end_sp + level_offset);
        let bot_end = PointSp::new(
            beam.x_end_sp,
            beam.y_end_sp + level_offset + dir_y * beam.thickness_sp,
        );
        let bot_start = PointSp::new(
            beam.x_start_sp,
            beam.y_start_sp + level_offset + dir_y * beam.thickness_sp,
        );
        if !top_start.is_finite()
            || !top_end.is_finite()
            || !bot_end.is_finite()
            || !bot_start.is_finite()
        {
            return Err(ScorePdfWriterError::InvalidCoordinate);
        }
        let (x0, y0) =
            top_start.to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);
        let (x1, y1) = top_end.to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);
        let (x2, y2) = bot_end.to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);
        let (x3, y3) =
            bot_start.to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);
        let _ = writeln!(
            stream,
            "{x0:.3} {y0:.3} m {x1:.3} {y1:.3} l {x2:.3} {y2:.3} l {x3:.3} {y3:.3} l h f"
        );
    }
    Ok(())
}

fn write_curve_pdf_ops(
    stream: &mut String,
    curve: &TieSlurCurve,
    origin_x_mm: f32,
    origin_y_mm: f32,
    page_height_mm: f32,
    staff_space_mm: f32,
) {
    let inner_rev = curve.inner.reversed();
    let (sx, sy) =
        curve
            .outer
            .p0
            .to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);
    let (ox1, oy1) =
        curve
            .outer
            .p1
            .to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);
    let (ox2, oy2) =
        curve
            .outer
            .p2
            .to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);
    let (ox3, oy3) =
        curve
            .outer
            .p3
            .to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);
    let (ix0, iy0) =
        inner_rev
            .p0
            .to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);
    let (ix1, iy1) =
        inner_rev
            .p1
            .to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);
    let (ix2, iy2) =
        inner_rev
            .p2
            .to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);
    let (ix3, iy3) =
        inner_rev
            .p3
            .to_pdf_pt(origin_x_mm, origin_y_mm, page_height_mm, staff_space_mm);

    let _ = writeln!(stream, "{sx:.3} {sy:.3} m");
    let _ = writeln!(
        stream,
        "{ox1:.3} {oy1:.3} {ox2:.3} {oy2:.3} {ox3:.3} {oy3:.3} c"
    );
    let _ = writeln!(stream, "{ix0:.3} {iy0:.3} l");
    let _ = writeln!(
        stream,
        "{ix1:.3} {iy1:.3} {ix2:.3} {iy2:.3} {ix3:.3} {iy3:.3} c"
    );
    stream.push_str("h f\n");
}

fn push_pdf_object(
    buf: &mut Vec<u8>,
    offsets: &mut BTreeMap<usize, usize>,
    obj_id: usize,
    body: &[u8],
) {
    offsets.insert(obj_id, buf.len());
    let header = format!("{obj_id} 0 obj\n");
    buf.extend_from_slice(header.as_bytes());
    buf.extend_from_slice(body);
    if !body.ends_with(b"\n") {
        buf.push(b'\n');
    }
    buf.extend_from_slice(b"endobj\n");
}

pub fn render_page_stream(
    config: &PdfPageConfig,
    page: &PdfPageContent,
    page_index: usize,
    page_count: usize,
) -> Result<String, ScorePdfWriterError> {
    config.validate()?;
    if page_index >= page_count {
        return Err(ScorePdfWriterError::InvalidPageIndex {
            page_index,
            page_count,
        });
    }

    let origin_x_mm = config.content_origin_x_mm(page_index);
    let origin_y_mm = config.margin_top_mm;
    let page_h_mm = config.page_height_mm;
    let sp_mm = config.staff_space_mm;

    let mut stream = String::with_capacity(2048);
    stream.push_str("0 g 0 G\n");

    let safe_title = pdf_escape_ascii(&config.title);
    if page_index == 0 && !safe_title.is_empty() {
        let title_x = mm_to_pt(origin_x_mm);
        let title_y = mm_to_pt((page_h_mm - (config.margin_top_mm * 0.65)).max(6.0));
        let _ = writeln!(
            stream,
            "BT /F1 12 Tf {title_x:.3} {title_y:.3} Td ({safe_title}) Tj ET"
        );
    }

    if !page.staves.is_empty() {
        let w_pt = sp_to_pt(STAFF_LINE_THICKNESS_SP, sp_mm);
        let _ = writeln!(stream, "{w_pt:.3} w");
        for staff in &page.staves {
            if !staff.x_start_sp.is_finite()
                || !staff.x_end_sp.is_finite()
                || !staff.y_top_sp.is_finite()
            {
                return Err(ScorePdfWriterError::InvalidCoordinate);
            }
            for line_idx in 0..STAFF_LINE_COUNT {
                let y_sp = staff.y_top_sp + line_idx as f32;
                let (x0, y0) = PointSp::new(staff.x_start_sp, y_sp).to_pdf_pt(
                    origin_x_mm,
                    origin_y_mm,
                    page_h_mm,
                    sp_mm,
                );
                let (x1, y1) = PointSp::new(staff.x_end_sp, y_sp).to_pdf_pt(
                    origin_x_mm,
                    origin_y_mm,
                    page_h_mm,
                    sp_mm,
                );
                let _ = writeln!(stream, "{x0:.3} {y0:.3} m {x1:.3} {y1:.3} l S");
            }
        }
    }

    for barline in &page.barlines {
        if !barline.x_sp.is_finite()
            || !barline.y_top_sp.is_finite()
            || !barline.y_bottom_sp.is_finite()
            || !barline.thickness_sp.is_finite()
        {
            return Err(ScorePdfWriterError::InvalidCoordinate);
        }
        let w_pt = sp_to_pt(barline.thickness_sp.max(BARLINE_THICKNESS_SP * 0.5), sp_mm);
        let (x0, y0) = PointSp::new(barline.x_sp, barline.y_top_sp).to_pdf_pt(
            origin_x_mm,
            origin_y_mm,
            page_h_mm,
            sp_mm,
        );
        let (x1, y1) = PointSp::new(barline.x_sp, barline.y_bottom_sp).to_pdf_pt(
            origin_x_mm,
            origin_y_mm,
            page_h_mm,
            sp_mm,
        );
        let _ = writeln!(stream, "{w_pt:.3} w {x0:.3} {y0:.3} m {x1:.3} {y1:.3} l S");
    }

    if !page.ledger_lines.is_empty() {
        let w_pt = sp_to_pt(LEDGER_LINE_THICKNESS_SP, sp_mm);
        let half_w = LEDGER_LINE_WIDTH_SP * 0.5;
        let _ = writeln!(stream, "{w_pt:.3} w");
        for ledger in &page.ledger_lines {
            if !ledger.center_x_sp.is_finite() || !ledger.y_sp.is_finite() {
                return Err(ScorePdfWriterError::InvalidCoordinate);
            }
            let (x0, y0) = PointSp::new(ledger.center_x_sp - half_w, ledger.y_sp).to_pdf_pt(
                origin_x_mm,
                origin_y_mm,
                page_h_mm,
                sp_mm,
            );
            let (x1, y1) = PointSp::new(ledger.center_x_sp + half_w, ledger.y_sp).to_pdf_pt(
                origin_x_mm,
                origin_y_mm,
                page_h_mm,
                sp_mm,
            );
            let _ = writeln!(stream, "{x0:.3} {y0:.3} m {x1:.3} {y1:.3} l S");
        }
    }

    for notehead in &page.noteheads {
        write_notehead_pdf_ops(
            &mut stream,
            *notehead,
            origin_x_mm,
            origin_y_mm,
            page_h_mm,
            sp_mm,
        )?;
    }

    if !page.stems.is_empty() {
        let w_pt = sp_to_pt(STEM_THICKNESS_SP, sp_mm);
        let _ = writeln!(stream, "{w_pt:.3} w");
        for stem in &page.stems {
            if !stem.x_sp.is_finite() || !stem.y_start_sp.is_finite() || !stem.y_end_sp.is_finite()
            {
                return Err(ScorePdfWriterError::InvalidCoordinate);
            }
            let (x0, y0) = PointSp::new(stem.x_sp, stem.y_start_sp).to_pdf_pt(
                origin_x_mm,
                origin_y_mm,
                page_h_mm,
                sp_mm,
            );
            let (x1, y1) = PointSp::new(stem.x_sp, stem.y_end_sp).to_pdf_pt(
                origin_x_mm,
                origin_y_mm,
                page_h_mm,
                sp_mm,
            );
            let _ = writeln!(stream, "{x0:.3} {y0:.3} m {x1:.3} {y1:.3} l S");
        }
    }

    for beam in &page.beams {
        write_beam_pdf_ops(
            &mut stream,
            *beam,
            origin_x_mm,
            origin_y_mm,
            page_h_mm,
            sp_mm,
        )?;
    }

    for dot in &page.dots {
        if !dot.center.is_finite() {
            return Err(ScorePdfWriterError::InvalidCoordinate);
        }
        let dot_path = build_rotated_ellipse(dot.center, DOT_RADIUS_SP, DOT_RADIUS_SP, 0.0, true);
        write_path_ops(
            &mut stream,
            &dot_path,
            origin_x_mm,
            origin_y_mm,
            page_h_mm,
            sp_mm,
        );
        stream.push_str("f\n");
    }

    for curve in &page.curves {
        if !curve.outer.p0.is_finite()
            || !curve.outer.p3.is_finite()
            || !curve.inner.p0.is_finite()
            || !curve.inner.p3.is_finite()
        {
            return Err(ScorePdfWriterError::InvalidCoordinate);
        }
        write_curve_pdf_ops(
            &mut stream,
            curve,
            origin_x_mm,
            origin_y_mm,
            page_h_mm,
            sp_mm,
        );
    }

    for label in &page.labels {
        if !label.pos.is_finite() || !label.font_size_pt.is_finite() || label.font_size_pt <= 0.0 {
            return Err(ScorePdfWriterError::InvalidCoordinate);
        }
        let escaped = pdf_escape_ascii(&label.text);
        if escaped.is_empty() {
            continue;
        }
        let (lx, ly) = label
            .pos
            .to_pdf_pt(origin_x_mm, origin_y_mm, page_h_mm, sp_mm);
        let _ = writeln!(
            stream,
            "BT /F1 {:.2} Tf {lx:.3} {ly:.3} Td ({escaped}) Tj ET",
            label.font_size_pt
        );
    }

    Ok(stream)
}

pub fn encode_score_pdf_14(doc: &PdfScoreDocument) -> Result<Vec<u8>, ScorePdfWriterError> {
    doc.config.validate()?;
    if doc.pages.is_empty() {
        return Err(ScorePdfWriterError::EmptyDocument);
    }

    let page_count = doc.pages.len();
    let page_w_pt = mm_to_pt(doc.config.page_width_mm);
    let page_h_pt = mm_to_pt(doc.config.page_height_mm);

    let mut buf: Vec<u8> = Vec::with_capacity(4096 * page_count);
    let mut offsets: BTreeMap<usize, usize> = BTreeMap::new();

    buf.extend_from_slice(PDF_HEADER);

    push_pdf_object(
        &mut buf,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R >>",
    );

    let mut kids = String::new();
    for page_idx in 0..page_count {
        let page_obj_id = 4 + page_idx * 2;
        if page_idx > 0 {
            kids.push(' ');
        }
        let _ = write!(kids, "{page_obj_id} 0 R");
    }
    let pages_body = format!("<< /Type /Pages /Kids [ {kids} ] /Count {page_count} >>");
    push_pdf_object(&mut buf, &mut offsets, 2, pages_body.as_bytes());

    push_pdf_object(
        &mut buf,
        &mut offsets,
        3,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    );

    for (page_idx, page) in doc.pages.iter().enumerate() {
        let page_obj_id = 4 + page_idx * 2;
        let content_obj_id = page_obj_id + 1;
        let stream = render_page_stream(&doc.config, page, page_idx, page_count)?;
        let stream_bytes = stream.as_bytes();
        let mut content_obj = Vec::with_capacity(stream_bytes.len() + 64);
        let dict = format!("<< /Length {} >>\nstream\n", stream_bytes.len());
        content_obj.extend_from_slice(dict.as_bytes());
        content_obj.extend_from_slice(stream_bytes);
        content_obj.extend_from_slice(b"endstream");
        push_pdf_object(&mut buf, &mut offsets, content_obj_id, &content_obj);

        let page_obj = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w_pt:.3} {page_h_pt:.3}] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_obj_id} 0 R >>"
        );
        push_pdf_object(&mut buf, &mut offsets, page_obj_id, page_obj.as_bytes());
    }

    let xref_offset = buf.len();
    let total_objects = 4 + page_count * 2;
    let xref_header = format!("xref\n0 {total_objects}\n0000000000 65535 f \n");
    buf.extend_from_slice(xref_header.as_bytes());
    for obj_id in 1..total_objects {
        let offset = offsets.get(&obj_id).copied().unwrap_or(0);
        let entry = format!("{offset:010} 00000 n \n");
        buf.extend_from_slice(entry.as_bytes());
    }

    let trailer = format!(
        "trailer\n<< /Size {total_objects} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n"
    );
    buf.extend_from_slice(trailer.as_bytes());

    Ok(buf)
}

pub fn validate_pdf_14_bytes(bytes: &[u8]) -> Result<PdfValidationReport, ScorePdfWriterError> {
    if !bytes.starts_with(b"%PDF-1.4\n") {
        return Err(ScorePdfWriterError::PdfValidationFailed(String::from(
            "缺少标准 PDF 1.4 文件头",
        )));
    }
    if !bytes.ends_with(b"%%EOF\n") {
        return Err(ScorePdfWriterError::PdfValidationFailed(String::from(
            "缺少标准 EOF 结尾标记",
        )));
    }
    let startxref_marker = b"startxref\n";
    let Some(startxref_pos) = bytes
        .windows(startxref_marker.len())
        .rposition(|window| window == startxref_marker)
    else {
        return Err(ScorePdfWriterError::PdfValidationFailed(String::from(
            "缺少 startxref 索引标记",
        )));
    };
    let after_startxref = String::from_utf8_lossy(&bytes[startxref_pos + startxref_marker.len()..]);
    let Some(xref_line) = after_startxref.lines().next() else {
        return Err(ScorePdfWriterError::PdfValidationFailed(String::from(
            "startxref 后缺少偏移量",
        )));
    };
    let xref_offset = xref_line.trim().parse::<usize>().map_err(|_| {
        ScorePdfWriterError::PdfValidationFailed(String::from("xref 偏移量不是有效非负整数"))
    })?;
    if xref_offset >= bytes.len() || !bytes[xref_offset..].starts_with(b"xref\n") {
        return Err(ScorePdfWriterError::PdfValidationFailed(String::from(
            "startxref 偏移量未精确指向 xref 表起始字节",
        )));
    }

    if xref_offset >= startxref_pos {
        return Err(ScorePdfWriterError::PdfValidationFailed(String::from(
            "xref 偏移量越过 startxref 位置",
        )));
    }
    let xref_section = String::from_utf8_lossy(&bytes[xref_offset..startxref_pos]);
    let mut lines = xref_section.lines();
    let _ = lines.next();
    let Some(range_line) = lines.next() else {
        return Err(ScorePdfWriterError::PdfValidationFailed(String::from(
            "xref 表缺少对象数量声明",
        )));
    };
    let mut parts = range_line.split_whitespace();
    let _first = parts.next();
    let Some(count_str) = parts.next() else {
        return Err(ScorePdfWriterError::PdfValidationFailed(String::from(
            "xref 表对象范围格式错误",
        )));
    };
    let object_count = count_str.parse::<usize>().map_err(|_| {
        ScorePdfWriterError::PdfValidationFailed(String::from("xref 对象总数无法解析"))
    })?;

    let mut checked = 0usize;
    for obj_id in 0..object_count {
        let Some(entry) = lines.next() else {
            return Err(ScorePdfWriterError::PdfValidationFailed(String::from(
                "xref 条目数量不足",
            )));
        };
        let mut entry_parts = entry.split_whitespace();
        let Some(offset_str) = entry_parts.next() else {
            return Err(ScorePdfWriterError::PdfValidationFailed(String::from(
                "xref 条目缺少字节偏移",
            )));
        };
        let _gen_str = entry_parts.next();
        let Some(status) = entry_parts.next() else {
            return Err(ScorePdfWriterError::PdfValidationFailed(String::from(
                "xref 条目缺少状态标记",
            )));
        };
        if status == "n" {
            let offset = offset_str.parse::<usize>().map_err(|_| {
                ScorePdfWriterError::PdfValidationFailed(String::from("xref 对象偏移无法解析"))
            })?;
            let expected_header = format!("{obj_id} 0 obj\n");
            if offset >= bytes.len() || !bytes[offset..].starts_with(expected_header.as_bytes()) {
                return Err(ScorePdfWriterError::PdfValidationFailed(format!(
                    "对象 {obj_id} 的 xref 偏移量 {offset} 未命中真实对象头"
                )));
            }
            checked = checked.saturating_add(1);
        }
    }

    if checked == 0 {
        return Err(ScorePdfWriterError::PdfValidationFailed(String::from(
            "xref 表中不存在有效对象",
        )));
    }

    let body_text = String::from_utf8_lossy(bytes);
    let page_count = body_text.matches("/Type /Page ").count();
    let has_elliptical_bezier = body_text.contains(" c\n") && body_text.contains("h\n");

    Ok(PdfValidationReport {
        object_count,
        page_count,
        xref_offset,
        has_elliptical_bezier,
    })
}

#[cfg(test)]
mod tests;
