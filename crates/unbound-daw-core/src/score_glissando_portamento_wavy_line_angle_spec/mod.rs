use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const EPSILON_SP: f64 = 1.0e-6;
const MAX_WAVY_SEGMENTS: usize = 512;
const PI_F64: f64 = core::f64::consts::PI;

#[derive(Debug, Clone, PartialEq)]
pub enum GlissandoLayoutError {
    InvalidConfig {
        field: String,
        reason: String,
    },
    NonFiniteCoordinate {
        label: String,
    },
    DegenerateSpan {
        span_x_sp: f64,
        min_span_x_sp: f64,
    },
    SpanTooShortForWave {
        length_sp: f64,
        min_length_sp: f64,
    },
    TooManyWaveSegments {
        requested: usize,
        max_allowed: usize,
    },
    InvalidAnchor {
        id: u64,
        reason: String,
    },
    InvalidObstacle {
        id: u64,
        reason: String,
    },
    DuplicateLayoutId {
        id: u64,
    },
    LayoutNotFound {
        id: u64,
    },
    LayoutLocked {
        id: u64,
    },
    EmptyLabelText,
    ExcessiveAngle {
        angle_deg: f64,
        max_abs_angle_deg: f64,
    },
}

impl fmt::Display for GlissandoLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field, reason } => {
                write!(f, "配置项「{field}」非法：{reason}")
            }
            Self::NonFiniteCoordinate { label } => {
                write!(f, "坐标「{label}」包含非有限数值（NaN 或无穷大）")
            }
            Self::DegenerateSpan {
                span_x_sp,
                min_span_x_sp,
            } => {
                write!(
                    f,
                    "滑音水平跨度过小：当前 {span_x_sp:.3} sp，最小要求 {min_span_x_sp:.3} sp"
                )
            }
            Self::SpanTooShortForWave {
                length_sp,
                min_length_sp,
            } => {
                write!(
                    f,
                    "滑音长度不足以排布波浪线：当前 {length_sp:.3} sp，最小要求 {min_length_sp:.3} sp"
                )
            }
            Self::TooManyWaveSegments {
                requested,
                max_allowed,
            } => {
                write!(
                    f,
                    "波浪线分段数超限：请求 {requested} 段，允许上限 {max_allowed} 段"
                )
            }
            Self::InvalidAnchor { id, reason } => {
                write!(f, "音符锚点 {id} 非法：{reason}")
            }
            Self::InvalidObstacle { id, reason } => {
                write!(f, "避让障碍物 {id} 非法：{reason}")
            }
            Self::DuplicateLayoutId { id } => {
                write!(f, "滑音排版编号 {id} 已存在，不能重复登记")
            }
            Self::LayoutNotFound { id } => {
                write!(f, "未找到编号为 {id} 的滑音排版记录")
            }
            Self::LayoutLocked { id } => {
                write!(f, "滑音排版记录 {id} 处于锁定状态，禁止修改或移除")
            }
            Self::EmptyLabelText => write!(f, "滑音文本标签不能为空"),
            Self::ExcessiveAngle {
                angle_deg,
                max_abs_angle_deg,
            } => {
                write!(
                    f,
                    "滑音倾角超限：当前 {angle_deg:.2}°，最大允许绝对值 {max_abs_angle_deg:.2}°"
                )
            }
        }
    }
}

impl Error for GlissandoLayoutError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2d {
    pub x_sp: f64,
    pub y_sp: f64,
}

impl Point2d {
    pub fn new(x_sp: f64, y_sp: f64, label: &str) -> Result<Self, GlissandoLayoutError> {
        if !x_sp.is_finite() || !y_sp.is_finite() {
            return Err(GlissandoLayoutError::NonFiniteCoordinate {
                label: label.to_string(),
            });
        }
        Ok(Self { x_sp, y_sp })
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = other.x_sp - self.x_sp;
        let dy = other.y_sp - self.y_sp;
        (dx * dx + dy * dy).sqrt()
    }

    pub fn midpoint(self, other: Self) -> Self {
        Self {
            x_sp: (self.x_sp + other.x_sp) * 0.5,
            y_sp: (self.y_sp + other.y_sp) * 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect2d {
    pub min_x_sp: f64,
    pub min_y_sp: f64,
    pub max_x_sp: f64,
    pub max_y_sp: f64,
}

impl Rect2d {
    pub fn new(
        min_x_sp: f64,
        min_y_sp: f64,
        max_x_sp: f64,
        max_y_sp: f64,
    ) -> Result<Self, GlissandoLayoutError> {
        if !min_x_sp.is_finite()
            || !min_y_sp.is_finite()
            || !max_x_sp.is_finite()
            || !max_y_sp.is_finite()
        {
            return Err(GlissandoLayoutError::NonFiniteCoordinate {
                label: "矩形包围盒".to_string(),
            });
        }
        if max_x_sp < min_x_sp || max_y_sp < min_y_sp {
            return Err(GlissandoLayoutError::InvalidConfig {
                field: "bounds".to_string(),
                reason: "矩形最大边界不能小于最小边界".to_string(),
            });
        }
        Ok(Self {
            min_x_sp,
            min_y_sp,
            max_x_sp,
            max_y_sp,
        })
    }

    pub fn expand(self, margin_sp: f64) -> Self {
        Self {
            min_x_sp: self.min_x_sp - margin_sp,
            min_y_sp: self.min_y_sp - margin_sp,
            max_x_sp: self.max_x_sp + margin_sp,
            max_y_sp: self.max_y_sp + margin_sp,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LineStyle {
    Straight,
    Wavy,
    Dashed,
    Dotted,
}

impl LineStyle {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Straight => "直线",
            Self::Wavy => "波浪线",
            Self::Dashed => "虚线",
            Self::Dotted => "点线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GlissandoKind {
    Glissando,
    Portamento,
    SlideIn,
    SlideOut,
}

impl GlissandoKind {
    pub fn default_label(self) -> &'static str {
        match self {
            Self::Glissando => "gliss.",
            Self::Portamento => "port.",
            Self::SlideIn => "slide",
            Self::SlideOut => "fall",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Glissando => "滑音",
            Self::Portamento => "连滑",
            Self::SlideIn => "上滑切入",
            Self::SlideOut => "下滑释放",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObstacleKind {
    AugmentationDot,
    Accidental,
    LedgerLine,
    Notehead,
    TieOrSlur,
    FlagOrBeam,
    Barline,
}

impl ObstacleKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AugmentationDot => "附点",
            Self::Accidental => "变音记号",
            Self::LedgerLine => "加线",
            Self::Notehead => "符头",
            Self::TieOrSlur => "连音线",
            Self::FlagOrBeam => "符尾或符杠",
            Self::Barline => "小节线",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObstacleBox {
    pub id: u64,
    pub kind: ObstacleKind,
    pub bounds: Rect2d,
    pub extra_margin_sp: f64,
}

impl ObstacleBox {
    pub fn validate(&self) -> Result<(), GlissandoLayoutError> {
        if !self.extra_margin_sp.is_finite() || self.extra_margin_sp < 0.0 {
            return Err(GlissandoLayoutError::InvalidObstacle {
                id: self.id,
                reason: "障碍物额外边距必须为非负有限数值".to_string(),
            });
        }
        if !self.bounds.min_x_sp.is_finite()
            || !self.bounds.min_y_sp.is_finite()
            || !self.bounds.max_x_sp.is_finite()
            || !self.bounds.max_y_sp.is_finite()
        {
            return Err(GlissandoLayoutError::InvalidObstacle {
                id: self.id,
                reason: "障碍物包围盒包含非有限数值".to_string(),
            });
        }
        if self.bounds.max_x_sp < self.bounds.min_x_sp
            || self.bounds.max_y_sp < self.bounds.min_y_sp
        {
            return Err(GlissandoLayoutError::InvalidObstacle {
                id: self.id,
                reason: "障碍物包围盒上下界颠倒".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteAnchor {
    pub id: u64,
    pub x_sp: f64,
    pub y_sp: f64,
    pub notehead_width_sp: f64,
    pub notehead_height_sp: f64,
    pub dot_count: u8,
    pub dot_width_sp: f64,
    pub dot_gap_sp: f64,
    pub has_accidental: bool,
    pub accidental_width_sp: f64,
}

impl NoteAnchor {
    pub fn validate(&self) -> Result<(), GlissandoLayoutError> {
        if !self.x_sp.is_finite() || !self.y_sp.is_finite() {
            return Err(GlissandoLayoutError::InvalidAnchor {
                id: self.id,
                reason: "音符坐标必须为有限数值".to_string(),
            });
        }
        if !self.notehead_width_sp.is_finite() || self.notehead_width_sp <= 0.0 {
            return Err(GlissandoLayoutError::InvalidAnchor {
                id: self.id,
                reason: "符头宽度必须为正有限数值".to_string(),
            });
        }
        if !self.notehead_height_sp.is_finite() || self.notehead_height_sp <= 0.0 {
            return Err(GlissandoLayoutError::InvalidAnchor {
                id: self.id,
                reason: "符头高度必须为正有限数值".to_string(),
            });
        }
        if self.dot_count > 3 {
            return Err(GlissandoLayoutError::InvalidAnchor {
                id: self.id,
                reason: "附点数量超出常规范围（0 至 3）".to_string(),
            });
        }
        if !self.dot_width_sp.is_finite() || self.dot_width_sp < 0.0 {
            return Err(GlissandoLayoutError::InvalidAnchor {
                id: self.id,
                reason: "附点宽度必须为非负有限数值".to_string(),
            });
        }
        if !self.dot_gap_sp.is_finite() || self.dot_gap_sp < 0.0 {
            return Err(GlissandoLayoutError::InvalidAnchor {
                id: self.id,
                reason: "附点间距必须为非负有限数值".to_string(),
            });
        }
        if self.has_accidental
            && (!self.accidental_width_sp.is_finite() || self.accidental_width_sp < 0.0)
        {
            return Err(GlissandoLayoutError::InvalidAnchor {
                id: self.id,
                reason: "变音记号宽度必须为非负有限数值".to_string(),
            });
        }
        Ok(())
    }

    pub fn right_edge_x_sp(&self) -> f64 {
        self.x_sp + self.notehead_width_sp * 0.5
    }

    pub fn left_edge_x_sp(&self) -> f64 {
        self.x_sp - self.notehead_width_sp * 0.5
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlissandoConfig {
    pub default_line_thickness_sp: f64,
    pub start_gap_sp: f64,
    pub end_gap_sp: f64,
    pub dot_avoidance_gap_sp: f64,
    pub accidental_avoidance_gap_sp: f64,
    pub min_span_x_sp: f64,
    pub max_abs_angle_deg: f64,
    pub min_wavy_length_sp: f64,
    pub wave_period_sp: f64,
    pub wave_amplitude_sp: f64,
    pub label_min_line_length_sp: f64,
    pub label_font_size_sp: f64,
    pub label_gap_above_sp: f64,
    pub label_horizontal_padding_sp: f64,
    pub label_max_rotation_deg: f64,
    pub collision_step_sp: f64,
    pub max_y_shift_sp: f64,
    pub reject_excessive_angle: bool,
}

impl Default for GlissandoConfig {
    fn default() -> Self {
        Self {
            default_line_thickness_sp: 0.14,
            start_gap_sp: 0.35,
            end_gap_sp: 0.35,
            dot_avoidance_gap_sp: 0.30,
            accidental_avoidance_gap_sp: 0.30,
            min_span_x_sp: 0.60,
            max_abs_angle_deg: 75.0,
            min_wavy_length_sp: 1.0,
            wave_period_sp: 0.75,
            wave_amplitude_sp: 0.18,
            label_min_line_length_sp: 2.2,
            label_font_size_sp: 1.15,
            label_gap_above_sp: 0.25,
            label_horizontal_padding_sp: 0.25,
            label_max_rotation_deg: 60.0,
            collision_step_sp: 0.20,
            max_y_shift_sp: 1.60,
            reject_excessive_angle: false,
        }
    }
}

impl GlissandoConfig {
    pub fn validate(&self) -> Result<(), GlissandoLayoutError> {
        let positive_fields = [
            ("default_line_thickness_sp", self.default_line_thickness_sp),
            ("min_span_x_sp", self.min_span_x_sp),
            ("max_abs_angle_deg", self.max_abs_angle_deg),
            ("min_wavy_length_sp", self.min_wavy_length_sp),
            ("wave_period_sp", self.wave_period_sp),
            ("wave_amplitude_sp", self.wave_amplitude_sp),
            ("label_font_size_sp", self.label_font_size_sp),
            ("collision_step_sp", self.collision_step_sp),
        ];
        for (field, value) in positive_fields {
            if !value.is_finite() || value <= 0.0 {
                return Err(GlissandoLayoutError::InvalidConfig {
                    field: field.to_string(),
                    reason: "必须为正有限数值".to_string(),
                });
            }
        }
        let non_negative_fields = [
            ("start_gap_sp", self.start_gap_sp),
            ("end_gap_sp", self.end_gap_sp),
            ("dot_avoidance_gap_sp", self.dot_avoidance_gap_sp),
            (
                "accidental_avoidance_gap_sp",
                self.accidental_avoidance_gap_sp,
            ),
            ("label_min_line_length_sp", self.label_min_line_length_sp),
            ("label_gap_above_sp", self.label_gap_above_sp),
            (
                "label_horizontal_padding_sp",
                self.label_horizontal_padding_sp,
            ),
            ("max_y_shift_sp", self.max_y_shift_sp),
        ];
        for (field, value) in non_negative_fields {
            if !value.is_finite() || value < 0.0 {
                return Err(GlissandoLayoutError::InvalidConfig {
                    field: field.to_string(),
                    reason: "必须为非负有限数值".to_string(),
                });
            }
        }
        if self.max_abs_angle_deg > 89.0 {
            return Err(GlissandoLayoutError::InvalidConfig {
                field: "max_abs_angle_deg".to_string(),
                reason: "最大倾角不能超过 89 度".to_string(),
            });
        }
        if !self.label_max_rotation_deg.is_finite()
            || self.label_max_rotation_deg <= 0.0
            || self.label_max_rotation_deg > 89.0
        {
            return Err(GlissandoLayoutError::InvalidConfig {
                field: "label_max_rotation_deg".to_string(),
                reason: "文本最大旋转角度必须在 (0, 89] 度范围内".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WavySegment {
    pub index: usize,
    pub start: Point2d,
    pub control1: Point2d,
    pub control2: Point2d,
    pub end: Point2d,
    pub half_cycle_sign: i8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RotatedLabelLayout {
    pub text: String,
    pub anchor_point: Point2d,
    pub rotation_deg: f64,
    pub rotation_rad: f64,
    pub width_sp: f64,
    pub height_sp: f64,
    pub normal_offset_sp: f64,
    pub above_line: bool,
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AvoidanceAdjustment {
    pub start_x_shift_sp: f64,
    pub end_x_shift_sp: f64,
    pub y_shift_sp: f64,
    pub avoided_obstacle_ids: BTreeSet<u64>,
    pub unresolved_collision_ids: BTreeSet<u64>,
    pub dot_cleared: bool,
    pub accidental_cleared: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlissandoLayout {
    pub id: u64,
    pub kind: GlissandoKind,
    pub style: LineStyle,
    pub start: Point2d,
    pub end: Point2d,
    pub length_sp: f64,
    pub dx_sp: f64,
    pub dy_sp: f64,
    pub angle_rad: f64,
    pub angle_deg: f64,
    pub effective_angle_deg: f64,
    pub wavy_segments: Vec<WavySegment>,
    pub label: RotatedLabelLayout,
    pub avoidance: AvoidanceAdjustment,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlissandoBatchSummary {
    pub total_count: usize,
    pub straight_count: usize,
    pub wavy_count: usize,
    pub dashed_count: usize,
    pub dotted_count: usize,
    pub visible_label_count: usize,
    pub dot_cleared_count: usize,
    pub accidental_cleared_count: usize,
    pub unresolved_collision_count: usize,
    pub max_abs_angle_deg: f64,
}

pub fn normalize_reading_angle_deg(angle_deg: f64) -> f64 {
    let mut normalized = angle_deg % 360.0;
    if normalized > 180.0 {
        normalized -= 360.0;
    } else if normalized < -180.0 {
        normalized += 360.0;
    }
    if normalized > 90.0 {
        normalized -= 180.0;
    } else if normalized < -90.0 {
        normalized += 180.0;
    }
    normalized
}

pub fn compute_dot_clearance_offset_sp(anchor: &NoteAnchor, cfg: &GlissandoConfig) -> f64 {
    if anchor.dot_count == 0 {
        return 0.0;
    }
    let dots = f64::from(anchor.dot_count);
    dots * anchor.dot_gap_sp + dots * anchor.dot_width_sp + cfg.dot_avoidance_gap_sp
}

pub fn compute_accidental_clearance_offset_sp(anchor: &NoteAnchor, cfg: &GlissandoConfig) -> f64 {
    if !anchor.has_accidental {
        return 0.0;
    }
    anchor.accidental_width_sp + cfg.accidental_avoidance_gap_sp
}

pub fn estimate_label_width_sp(text: &str, font_size_sp: f64, padding_sp: f64) -> f64 {
    let char_count = text.chars().count() as f64;
    char_count * font_size_sp * 0.46 + padding_sp * 2.0
}

pub fn segment_intersects_rect(start: Point2d, end: Point2d, rect: &Rect2d) -> bool {
    let dx = end.x_sp - start.x_sp;
    let dy = end.y_sp - start.y_sp;
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;

    let checks = [
        (-dx, start.x_sp - rect.min_x_sp),
        (dx, rect.max_x_sp - start.x_sp),
        (-dy, start.y_sp - rect.min_y_sp),
        (dy, rect.max_y_sp - start.y_sp),
    ];

    for (p, q) in checks {
        if p.abs() <= EPSILON_SP {
            if q < 0.0 {
                return false;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return false;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return false;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    t0 <= t1
}

pub fn build_wavy_segments(
    start: Point2d,
    end: Point2d,
    cfg: &GlissandoConfig,
) -> Result<Vec<WavySegment>, GlissandoLayoutError> {
    cfg.validate()?;
    let length_sp = start.distance_to(end);
    if length_sp < cfg.min_wavy_length_sp {
        return Err(GlissandoLayoutError::SpanTooShortForWave {
            length_sp,
            min_length_sp: cfg.min_wavy_length_sp,
        });
    }
    let half_period = cfg.wave_period_sp * 0.5;
    let raw_count = (length_sp / half_period).round().max(2.0) as usize;
    if raw_count > MAX_WAVY_SEGMENTS {
        return Err(GlissandoLayoutError::TooManyWaveSegments {
            requested: raw_count,
            max_allowed: MAX_WAVY_SEGMENTS,
        });
    }

    let dx = end.x_sp - start.x_sp;
    let dy = end.y_sp - start.y_sp;
    let inv_len = 1.0 / length_sp;
    let ux = dx * inv_len;
    let uy = dy * inv_len;
    let nx = -uy;
    let ny = ux;
    let seg_len = length_sp / (raw_count as f64);

    let mut segments = Vec::with_capacity(raw_count);
    for idx in 0..raw_count {
        let sign = if idx % 2 == 0 { 1.0_f64 } else { -1.0_f64 };
        let half_cycle_sign = if idx % 2 == 0 { 1_i8 } else { -1_i8 };
        let d0 = seg_len * (idx as f64);
        let d1 = seg_len * ((idx + 1) as f64);
        let c1_d = d0 + seg_len * 0.30;
        let c2_d = d0 + seg_len * 0.70;
        let amp = cfg.wave_amplitude_sp * sign;

        let p_start = Point2d {
            x_sp: start.x_sp + ux * d0,
            y_sp: start.y_sp + uy * d0,
        };
        let p_end = Point2d {
            x_sp: start.x_sp + ux * d1,
            y_sp: start.y_sp + uy * d1,
        };
        let c1 = Point2d {
            x_sp: start.x_sp + ux * c1_d + nx * amp,
            y_sp: start.y_sp + uy * c1_d + ny * amp,
        };
        let c2 = Point2d {
            x_sp: start.x_sp + ux * c2_d + nx * amp,
            y_sp: start.y_sp + uy * c2_d + ny * amp,
        };

        segments.push(WavySegment {
            index: idx,
            start: p_start,
            control1: c1,
            control2: c2,
            end: p_end,
            half_cycle_sign,
        });
    }
    Ok(segments)
}

pub fn compute_rotated_label(
    kind: GlissandoKind,
    style: LineStyle,
    start: Point2d,
    end: Point2d,
    custom_text: Option<&str>,
    cfg: &GlissandoConfig,
) -> Result<RotatedLabelLayout, GlissandoLayoutError> {
    cfg.validate()?;
    let text = match custom_text {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err(GlissandoLayoutError::EmptyLabelText);
            }
            trimmed.to_string()
        }
        None => kind.default_label().to_string(),
    };

    let dx = end.x_sp - start.x_sp;
    let dy = end.y_sp - start.y_sp;
    let length_sp = (dx * dx + dy * dy).sqrt();
    let raw_angle_deg = dy.atan2(dx) * (180.0 / PI_F64);
    let readable_deg = normalize_reading_angle_deg(raw_angle_deg);
    let clamped_deg = readable_deg.clamp(-cfg.label_max_rotation_deg, cfg.label_max_rotation_deg);
    let rotation_rad = clamped_deg * (PI_F64 / 180.0);

    let wave_extra = if style == LineStyle::Wavy {
        cfg.wave_amplitude_sp
    } else {
        0.0
    };
    let normal_offset_sp = cfg.label_gap_above_sp + cfg.label_font_size_sp * 0.5 + wave_extra;
    let mid = start.midpoint(end);

    let nx = if length_sp > EPSILON_SP {
        -dy / length_sp
    } else {
        0.0
    };
    let ny = if length_sp > EPSILON_SP {
        dx / length_sp
    } else {
        -1.0
    };
    let flip = if ny > 0.0 { -1.0 } else { 1.0 };

    let anchor_point = Point2d {
        x_sp: mid.x_sp + nx * flip * normal_offset_sp,
        y_sp: mid.y_sp + ny * flip * normal_offset_sp,
    };

    let width_sp = estimate_label_width_sp(
        &text,
        cfg.label_font_size_sp,
        cfg.label_horizontal_padding_sp,
    );
    let height_sp = cfg.label_font_size_sp;
    let visible = length_sp >= cfg.label_min_line_length_sp && length_sp >= width_sp * 0.85;

    Ok(RotatedLabelLayout {
        text,
        anchor_point,
        rotation_deg: clamped_deg,
        rotation_rad,
        width_sp,
        height_sp,
        normal_offset_sp,
        above_line: true,
        visible,
    })
}

fn find_colliding_obstacles(
    start: Point2d,
    end: Point2d,
    obstacles: &[ObstacleBox],
    base_margin_sp: f64,
) -> BTreeSet<u64> {
    let mut hits = BTreeSet::new();
    for obs in obstacles {
        let expanded = obs.bounds.expand(base_margin_sp + obs.extra_margin_sp);
        if segment_intersects_rect(start, end, &expanded) {
            hits.insert(obs.id);
        }
    }
    hits
}

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn hash_f64(hash: &mut u64, val: f64) {
    let normalized = if val == 0.0 { 0.0_f64 } else { val };
    hash_bytes(hash, &normalized.to_le_bytes());
}

pub fn compute_layout_fingerprint(layout: &GlissandoLayout) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash_bytes(&mut hash, &layout.id.to_le_bytes());
    hash_bytes(&mut hash, &[layout.kind as u8, layout.style as u8]);
    hash_f64(&mut hash, layout.start.x_sp);
    hash_f64(&mut hash, layout.start.y_sp);
    hash_f64(&mut hash, layout.end.x_sp);
    hash_f64(&mut hash, layout.end.y_sp);
    hash_f64(&mut hash, layout.angle_deg);
    hash_f64(&mut hash, layout.label.rotation_deg);
    hash_bytes(&mut hash, layout.label.text.as_bytes());
    hash_bytes(&mut hash, &[u8::from(layout.label.visible)]);
    hash_bytes(
        &mut hash,
        &(layout.wavy_segments.len() as u64).to_le_bytes(),
    );
    hash_bytes(&mut hash, &[u8::from(layout.avoidance.dot_cleared)]);
    hash_bytes(&mut hash, &[u8::from(layout.avoidance.accidental_cleared)]);
    hash
}

pub fn layout_glissando(
    id: u64,
    kind: GlissandoKind,
    style: LineStyle,
    start_anchor: &NoteAnchor,
    end_anchor: &NoteAnchor,
    obstacles: &[ObstacleBox],
    custom_label: Option<&str>,
    cfg: &GlissandoConfig,
) -> Result<GlissandoLayout, GlissandoLayoutError> {
    cfg.validate()?;
    start_anchor.validate()?;
    end_anchor.validate()?;
    for obs in obstacles {
        obs.validate()?;
    }

    let dot_offset = compute_dot_clearance_offset_sp(start_anchor, cfg);
    let accidental_offset = compute_accidental_clearance_offset_sp(end_anchor, cfg);

    let start_x = start_anchor.right_edge_x_sp() + cfg.start_gap_sp + dot_offset;
    let end_x = end_anchor.left_edge_x_sp() - cfg.end_gap_sp - accidental_offset;

    let span_x = end_x - start_x;
    if span_x < cfg.min_span_x_sp {
        return Err(GlissandoLayoutError::DegenerateSpan {
            span_x_sp: span_x,
            min_span_x_sp: cfg.min_span_x_sp,
        });
    }

    let mut start = Point2d::new(start_x, start_anchor.y_sp, "滑音起点")?;
    let mut end = Point2d::new(end_x, end_anchor.y_sp, "滑音终点")?;

    let base_margin = cfg.default_line_thickness_sp * 0.5
        + if style == LineStyle::Wavy {
            cfg.wave_amplitude_sp
        } else {
            0.0
        };

    let initial_hits = find_colliding_obstacles(start, end, obstacles, base_margin);
    let mut y_shift_sp = 0.0_f64;
    let mut unresolved_hits = initial_hits.clone();
    let mut avoided_ids = BTreeSet::new();

    if !initial_hits.is_empty() && cfg.max_y_shift_sp > 0.0 {
        let max_steps = (cfg.max_y_shift_sp / cfg.collision_step_sp).ceil() as usize;
        for step in 1..=max_steps {
            let delta = (step as f64) * cfg.collision_step_sp;
            if delta > cfg.max_y_shift_sp + EPSILON_SP {
                break;
            }
            for dir in [-1.0_f64, 1.0_f64] {
                let candidate_shift = delta * dir;
                let cand_start = Point2d {
                    x_sp: start.x_sp,
                    y_sp: start.y_sp + candidate_shift,
                };
                let cand_end = Point2d {
                    x_sp: end.x_sp,
                    y_sp: end.y_sp + candidate_shift,
                };
                let cand_hits =
                    find_colliding_obstacles(cand_start, cand_end, obstacles, base_margin);
                if cand_hits.len() < unresolved_hits.len() {
                    y_shift_sp = candidate_shift;
                    unresolved_hits = cand_hits;
                    if unresolved_hits.is_empty() {
                        break;
                    }
                }
            }
            if unresolved_hits.is_empty() {
                break;
            }
        }
        start.y_sp += y_shift_sp;
        end.y_sp += y_shift_sp;
        for hit_id in &initial_hits {
            if !unresolved_hits.contains(hit_id) {
                avoided_ids.insert(*hit_id);
            }
        }
    }

    let dx_sp = end.x_sp - start.x_sp;
    let dy_sp = end.y_sp - start.y_sp;
    let length_sp = (dx_sp * dx_sp + dy_sp * dy_sp).sqrt();
    let angle_rad = dy_sp.atan2(dx_sp);
    let angle_deg = angle_rad * (180.0 / PI_F64);

    if cfg.reject_excessive_angle && angle_deg.abs() > cfg.max_abs_angle_deg {
        return Err(GlissandoLayoutError::ExcessiveAngle {
            angle_deg,
            max_abs_angle_deg: cfg.max_abs_angle_deg,
        });
    }
    let effective_angle_deg = angle_deg.clamp(-cfg.max_abs_angle_deg, cfg.max_abs_angle_deg);

    let wavy_segments = if style == LineStyle::Wavy {
        build_wavy_segments(start, end, cfg)?
    } else {
        Vec::new()
    };

    let label = compute_rotated_label(kind, style, start, end, custom_label, cfg)?;

    let mut dot_cleared = start_anchor.dot_count > 0;
    let mut accidental_cleared = end_anchor.has_accidental;
    for obs in obstacles {
        if unresolved_hits.contains(&obs.id) {
            match obs.kind {
                ObstacleKind::AugmentationDot => dot_cleared = false,
                ObstacleKind::Accidental => accidental_cleared = false,
                _ => {}
            }
        }
    }

    let mut layout = GlissandoLayout {
        id,
        kind,
        style,
        start,
        end,
        length_sp,
        dx_sp,
        dy_sp,
        angle_rad,
        angle_deg,
        effective_angle_deg,
        wavy_segments,
        label,
        avoidance: AvoidanceAdjustment {
            start_x_shift_sp: dot_offset,
            end_x_shift_sp: -accidental_offset,
            y_shift_sp,
            avoided_obstacle_ids: avoided_ids,
            unresolved_collision_ids: unresolved_hits,
            dot_cleared,
            accidental_cleared,
        },
        fingerprint: 0,
    };
    layout.fingerprint = compute_layout_fingerprint(&layout);
    Ok(layout)
}

#[derive(Debug, Clone, Default)]
pub struct GlissandoRegistry {
    layouts: BTreeMap<u64, GlissandoLayout>,
    locked_ids: BTreeSet<u64>,
}

impl GlissandoRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, layout: GlissandoLayout) -> Result<(), GlissandoLayoutError> {
        if self.layouts.contains_key(&layout.id) {
            return Err(GlissandoLayoutError::DuplicateLayoutId { id: layout.id });
        }
        self.layouts.insert(layout.id, layout);
        Ok(())
    }

    pub fn update(&mut self, layout: GlissandoLayout) -> Result<(), GlissandoLayoutError> {
        if !self.layouts.contains_key(&layout.id) {
            return Err(GlissandoLayoutError::LayoutNotFound { id: layout.id });
        }
        if self.locked_ids.contains(&layout.id) {
            return Err(GlissandoLayoutError::LayoutLocked { id: layout.id });
        }
        self.layouts.insert(layout.id, layout);
        Ok(())
    }

    pub fn remove(&mut self, id: u64) -> Result<GlissandoLayout, GlissandoLayoutError> {
        if !self.layouts.contains_key(&id) {
            return Err(GlissandoLayoutError::LayoutNotFound { id });
        }
        if self.locked_ids.contains(&id) {
            return Err(GlissandoLayoutError::LayoutLocked { id });
        }
        match self.layouts.remove(&id) {
            Some(removed) => Ok(removed),
            None => Err(GlissandoLayoutError::LayoutNotFound { id }),
        }
    }

    pub fn lock(&mut self, id: u64) -> Result<(), GlissandoLayoutError> {
        if !self.layouts.contains_key(&id) {
            return Err(GlissandoLayoutError::LayoutNotFound { id });
        }
        self.locked_ids.insert(id);
        Ok(())
    }

    pub fn unlock(&mut self, id: u64) -> Result<(), GlissandoLayoutError> {
        if !self.layouts.contains_key(&id) {
            return Err(GlissandoLayoutError::LayoutNotFound { id });
        }
        self.locked_ids.remove(&id);
        Ok(())
    }

    pub fn get(&self, id: u64) -> Option<&GlissandoLayout> {
        self.layouts.get(&id)
    }

    pub fn len(&self) -> usize {
        self.layouts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.layouts.is_empty()
    }

    pub fn summary(&self) -> GlissandoBatchSummary {
        let mut straight_count = 0_usize;
        let mut wavy_count = 0_usize;
        let mut dashed_count = 0_usize;
        let mut dotted_count = 0_usize;
        let mut visible_label_count = 0_usize;
        let mut dot_cleared_count = 0_usize;
        let mut accidental_cleared_count = 0_usize;
        let mut unresolved_collision_count = 0_usize;
        let mut max_abs_angle_deg = 0.0_f64;

        for layout in self.layouts.values() {
            match layout.style {
                LineStyle::Straight => straight_count += 1,
                LineStyle::Wavy => wavy_count += 1,
                LineStyle::Dashed => dashed_count += 1,
                LineStyle::Dotted => dotted_count += 1,
            }
            if layout.label.visible {
                visible_label_count += 1;
            }
            if layout.avoidance.dot_cleared {
                dot_cleared_count += 1;
            }
            if layout.avoidance.accidental_cleared {
                accidental_cleared_count += 1;
            }
            unresolved_collision_count += layout.avoidance.unresolved_collision_ids.len();
            let abs_ang = layout.angle_deg.abs();
            if abs_ang > max_abs_angle_deg {
                max_abs_angle_deg = abs_ang;
            }
        }

        GlissandoBatchSummary {
            total_count: self.layouts.len(),
            straight_count,
            wavy_count,
            dashed_count,
            dotted_count,
            visible_label_count,
            dot_cleared_count,
            accidental_cleared_count,
            unresolved_collision_count,
            max_abs_angle_deg,
        }
    }
}

#[cfg(test)]
mod tests;
