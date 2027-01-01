use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArticulationSide {
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirection {
    Up,
    Down,
    Stemless,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArticulationKind {
    Staccato,
    Staccatissimo,
    Tenuto,
    Portato,
    Accent,
    Marcato,
    SnapPizzicato,
    Harmonic,
    Fingering,
    UpBow,
    DownBow,
    Trill,
    Mordent,
    Turn,
    Fermata,
    BreathMark,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArticulationPlacementRule {
    pub priority_rank: u16,
    pub default_side: ArticulationSide,
    pub prefers_notehead_side: bool,
    pub snaps_outside_staff: bool,
    pub requires_beam_clearance: bool,
    pub extra_top_pad_sp: f64,
    pub extra_bottom_pad_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HorizontalSpan {
    pub start_sp: f64,
    pub end_sp: f64,
}

impl HorizontalSpan {
    pub fn new(start_sp: f64, end_sp: f64) -> Self {
        Self { start_sp, end_sp }
    }

    pub fn overlaps(self, other: Self, epsilon_sp: f64) -> bool {
        self.start_sp < other.end_sp - epsilon_sp && other.start_sp < self.end_sp - epsilon_sp
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObstacleKind {
    StaffBody,
    Stem,
    Beam,
    Slur,
    Lyric,
    Dynamic,
    OtherMark,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AvoidanceObstacle {
    pub id: String,
    pub kind: ObstacleKind,
    pub side: ArticulationSide,
    pub span: HorizontalSpan,
    pub min_y_sp: f64,
    pub max_y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArticulationMarkInput {
    pub id: String,
    pub kind: ArticulationKind,
    pub side_override: Option<ArticulationSide>,
    pub anchor_x_sp: f64,
    pub width_sp: f64,
    pub height_sp: f64,
    pub notehead_edge_y_sp: f64,
    pub stem_tip_y_sp: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArticulationStackRequest {
    pub stem_direction: StemDirection,
    pub staff_half_height_sp: f64,
    pub marks: Vec<ArticulationMarkInput>,
    pub obstacles: Vec<AvoidanceObstacle>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArticulationStackPolicy {
    pub base_notehead_gap_sp: f64,
    pub inter_mark_gap_sp: f64,
    pub staff_outer_gap_sp: f64,
    pub stem_tip_gap_sp: f64,
    pub beam_gap_sp: f64,
    pub slur_gap_sp: f64,
    pub text_gap_sp: f64,
    pub max_shift_sp: f64,
    pub max_marks_per_stack: usize,
    pub max_obstacles: usize,
    pub max_avoidance_passes: usize,
    pub horizontal_epsilon_sp: f64,
}

impl Default for ArticulationStackPolicy {
    fn default() -> Self {
        Self {
            base_notehead_gap_sp: 0.55,
            inter_mark_gap_sp: 0.35,
            staff_outer_gap_sp: 0.45,
            stem_tip_gap_sp: 0.40,
            beam_gap_sp: 0.50,
            slur_gap_sp: 0.40,
            text_gap_sp: 0.45,
            max_shift_sp: 12.0,
            max_marks_per_stack: 16,
            max_obstacles: 64,
            max_avoidance_passes: 8,
            horizontal_epsilon_sp: 0.001,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedArticulationMark {
    pub id: String,
    pub kind: ArticulationKind,
    pub side: ArticulationSide,
    pub priority_rank: u16,
    pub stack_index: usize,
    pub center_x_sp: f64,
    pub min_x_sp: f64,
    pub max_x_sp: f64,
    pub min_y_sp: f64,
    pub max_y_sp: f64,
    pub shift_applied_sp: f64,
    pub shifted_for_staff: bool,
    pub shifted_for_stem: bool,
    pub shifted_for_obstacles: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArticulationStackSummary {
    pub total_marks: usize,
    pub above_count: usize,
    pub below_count: usize,
    pub shifted_mark_count: usize,
    pub max_above_y_sp: Option<f64>,
    pub min_below_y_sp: Option<f64>,
    pub max_shift_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArticulationStackPlan {
    pub placed_marks: Vec<PlacedArticulationMark>,
    pub summary: ArticulationStackSummary,
    pub deterministic_digest: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArticulationStackError {
    InvalidPolicy {
        field: &'static str,
        detail: String,
    },
    EmptyMarks,
    TooManyMarks {
        count: usize,
        max: usize,
    },
    TooManyObstacles {
        count: usize,
        max: usize,
    },
    EmptyIdentifier {
        scope: &'static str,
    },
    DuplicateMarkId {
        id: String,
    },
    DuplicateObstacleId {
        id: String,
    },
    InvalidDimension {
        scope: &'static str,
        id: String,
        field: &'static str,
        value: f64,
    },
    InvalidSpan {
        id: String,
        start_sp: f64,
        end_sp: f64,
    },
    InvalidStaffHalfHeight {
        value: f64,
    },
    NonFiniteCoordinate {
        scope: &'static str,
        id: String,
        field: &'static str,
        value: f64,
    },
    MaxShiftExceeded {
        id: String,
        required_shift_sp: f64,
        max_shift_sp: f64,
    },
    AvoidanceDidNotConverge {
        id: String,
        passes: usize,
    },
}

impl fmt::Display for ArticulationStackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy { field, detail } => {
                write!(f, "堆叠策略参数 {field} 无效：{detail}")
            }
            Self::EmptyMarks => write!(f, "待排布奏法记号列表不能为空"),
            Self::TooManyMarks { count, max } => {
                write!(f, "奏法记号数量 {count} 超过上限 {max}")
            }
            Self::TooManyObstacles { count, max } => {
                write!(f, "避让障碍物数量 {count} 超过上限 {max}")
            }
            Self::EmptyIdentifier { scope } => {
                write!(f, "{scope} 标识不能为空")
            }
            Self::DuplicateMarkId { id } => {
                write!(f, "存在重复的奏法记号标识：{id}")
            }
            Self::DuplicateObstacleId { id } => {
                write!(f, "存在重复的避让障碍物标识：{id}")
            }
            Self::InvalidDimension {
                scope,
                id,
                field,
                value,
            } => {
                write!(f, "{scope}（{id}）的尺寸字段 {field} 非法：{value}")
            }
            Self::InvalidSpan {
                id,
                start_sp,
                end_sp,
            } => {
                write!(f, "避让障碍物（{id}）的横向范围非法：{start_sp}..{end_sp}")
            }
            Self::InvalidStaffHalfHeight { value } => {
                write!(f, "谱表半高必须为有限正数：{value}")
            }
            Self::NonFiniteCoordinate {
                scope,
                id,
                field,
                value,
            } => {
                write!(f, "{scope}（{id}）的坐标字段 {field} 不是有限数值：{value}")
            }
            Self::MaxShiftExceeded {
                id,
                required_shift_sp,
                max_shift_sp,
            } => {
                write!(
                    f,
                    "奏法记号（{id}）所需避让位移 {required_shift_sp:.3} 超过上限 {max_shift_sp:.3}"
                )
            }
            Self::AvoidanceDidNotConverge { id, passes } => {
                write!(f, "奏法记号（{id}）在 {passes} 轮避让迭代后仍未收敛")
            }
        }
    }
}

impl Error for ArticulationStackError {}

pub fn placement_rule(kind: ArticulationKind) -> ArticulationPlacementRule {
    match kind {
        ArticulationKind::Staccato => ArticulationPlacementRule {
            priority_rank: 10,
            default_side: ArticulationSide::Below,
            prefers_notehead_side: true,
            snaps_outside_staff: false,
            requires_beam_clearance: false,
            extra_top_pad_sp: 0.0,
            extra_bottom_pad_sp: 0.0,
        },
        ArticulationKind::Staccatissimo => ArticulationPlacementRule {
            priority_rank: 12,
            default_side: ArticulationSide::Below,
            prefers_notehead_side: true,
            snaps_outside_staff: false,
            requires_beam_clearance: false,
            extra_top_pad_sp: 0.05,
            extra_bottom_pad_sp: 0.05,
        },
        ArticulationKind::Tenuto => ArticulationPlacementRule {
            priority_rank: 20,
            default_side: ArticulationSide::Below,
            prefers_notehead_side: true,
            snaps_outside_staff: false,
            requires_beam_clearance: false,
            extra_top_pad_sp: 0.05,
            extra_bottom_pad_sp: 0.05,
        },
        ArticulationKind::Portato => ArticulationPlacementRule {
            priority_rank: 25,
            default_side: ArticulationSide::Below,
            prefers_notehead_side: true,
            snaps_outside_staff: true,
            requires_beam_clearance: false,
            extra_top_pad_sp: 0.08,
            extra_bottom_pad_sp: 0.08,
        },
        ArticulationKind::Accent => ArticulationPlacementRule {
            priority_rank: 30,
            default_side: ArticulationSide::Below,
            prefers_notehead_side: true,
            snaps_outside_staff: true,
            requires_beam_clearance: true,
            extra_top_pad_sp: 0.10,
            extra_bottom_pad_sp: 0.10,
        },
        ArticulationKind::Marcato => ArticulationPlacementRule {
            priority_rank: 40,
            default_side: ArticulationSide::Above,
            prefers_notehead_side: false,
            snaps_outside_staff: true,
            requires_beam_clearance: true,
            extra_top_pad_sp: 0.12,
            extra_bottom_pad_sp: 0.08,
        },
        ArticulationKind::SnapPizzicato => ArticulationPlacementRule {
            priority_rank: 48,
            default_side: ArticulationSide::Above,
            prefers_notehead_side: false,
            snaps_outside_staff: true,
            requires_beam_clearance: true,
            extra_top_pad_sp: 0.12,
            extra_bottom_pad_sp: 0.10,
        },
        ArticulationKind::Harmonic => ArticulationPlacementRule {
            priority_rank: 50,
            default_side: ArticulationSide::Above,
            prefers_notehead_side: false,
            snaps_outside_staff: true,
            requires_beam_clearance: true,
            extra_top_pad_sp: 0.10,
            extra_bottom_pad_sp: 0.10,
        },
        ArticulationKind::Fingering => ArticulationPlacementRule {
            priority_rank: 60,
            default_side: ArticulationSide::Above,
            prefers_notehead_side: false,
            snaps_outside_staff: true,
            requires_beam_clearance: true,
            extra_top_pad_sp: 0.15,
            extra_bottom_pad_sp: 0.12,
        },
        ArticulationKind::UpBow => ArticulationPlacementRule {
            priority_rank: 70,
            default_side: ArticulationSide::Above,
            prefers_notehead_side: false,
            snaps_outside_staff: true,
            requires_beam_clearance: true,
            extra_top_pad_sp: 0.14,
            extra_bottom_pad_sp: 0.10,
        },
        ArticulationKind::DownBow => ArticulationPlacementRule {
            priority_rank: 72,
            default_side: ArticulationSide::Above,
            prefers_notehead_side: false,
            snaps_outside_staff: true,
            requires_beam_clearance: true,
            extra_top_pad_sp: 0.14,
            extra_bottom_pad_sp: 0.10,
        },
        ArticulationKind::Trill => ArticulationPlacementRule {
            priority_rank: 80,
            default_side: ArticulationSide::Above,
            prefers_notehead_side: false,
            snaps_outside_staff: true,
            requires_beam_clearance: true,
            extra_top_pad_sp: 0.18,
            extra_bottom_pad_sp: 0.14,
        },
        ArticulationKind::Mordent => ArticulationPlacementRule {
            priority_rank: 82,
            default_side: ArticulationSide::Above,
            prefers_notehead_side: false,
            snaps_outside_staff: true,
            requires_beam_clearance: true,
            extra_top_pad_sp: 0.16,
            extra_bottom_pad_sp: 0.14,
        },
        ArticulationKind::Turn => ArticulationPlacementRule {
            priority_rank: 84,
            default_side: ArticulationSide::Above,
            prefers_notehead_side: false,
            snaps_outside_staff: true,
            requires_beam_clearance: true,
            extra_top_pad_sp: 0.16,
            extra_bottom_pad_sp: 0.14,
        },
        ArticulationKind::Fermata => ArticulationPlacementRule {
            priority_rank: 95,
            default_side: ArticulationSide::Above,
            prefers_notehead_side: false,
            snaps_outside_staff: true,
            requires_beam_clearance: true,
            extra_top_pad_sp: 0.25,
            extra_bottom_pad_sp: 0.20,
        },
        ArticulationKind::BreathMark => ArticulationPlacementRule {
            priority_rank: 98,
            default_side: ArticulationSide::Above,
            prefers_notehead_side: false,
            snaps_outside_staff: true,
            requires_beam_clearance: true,
            extra_top_pad_sp: 0.22,
            extra_bottom_pad_sp: 0.18,
        },
    }
}

pub fn resolve_side(
    kind: ArticulationKind,
    stem_direction: StemDirection,
    side_override: Option<ArticulationSide>,
) -> ArticulationSide {
    if let Some(side) = side_override {
        return side;
    }
    let rule = placement_rule(kind);
    if rule.prefers_notehead_side {
        match stem_direction {
            StemDirection::Up => ArticulationSide::Below,
            StemDirection::Down => ArticulationSide::Above,
            StemDirection::Stemless => rule.default_side,
        }
    } else {
        rule.default_side
    }
}

fn validate_non_negative_finite(
    field: &'static str,
    value: f64,
) -> Result<(), ArticulationStackError> {
    if !value.is_finite() || value < 0.0 {
        return Err(ArticulationStackError::InvalidPolicy {
            field,
            detail: format!("必须为非负有限数值，当前为 {value}"),
        });
    }
    Ok(())
}

fn validate_positive_finite(field: &'static str, value: f64) -> Result<(), ArticulationStackError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(ArticulationStackError::InvalidPolicy {
            field,
            detail: format!("必须为有限正数，当前为 {value}"),
        });
    }
    Ok(())
}

fn validate_policy(policy: &ArticulationStackPolicy) -> Result<(), ArticulationStackError> {
    validate_non_negative_finite("base_notehead_gap_sp", policy.base_notehead_gap_sp)?;
    validate_non_negative_finite("inter_mark_gap_sp", policy.inter_mark_gap_sp)?;
    validate_non_negative_finite("staff_outer_gap_sp", policy.staff_outer_gap_sp)?;
    validate_non_negative_finite("stem_tip_gap_sp", policy.stem_tip_gap_sp)?;
    validate_non_negative_finite("beam_gap_sp", policy.beam_gap_sp)?;
    validate_non_negative_finite("slur_gap_sp", policy.slur_gap_sp)?;
    validate_non_negative_finite("text_gap_sp", policy.text_gap_sp)?;
    validate_positive_finite("max_shift_sp", policy.max_shift_sp)?;
    validate_non_negative_finite("horizontal_epsilon_sp", policy.horizontal_epsilon_sp)?;
    if policy.max_marks_per_stack == 0 {
        return Err(ArticulationStackError::InvalidPolicy {
            field: "max_marks_per_stack",
            detail: String::from("必须大于 0"),
        });
    }
    if policy.max_avoidance_passes == 0 {
        return Err(ArticulationStackError::InvalidPolicy {
            field: "max_avoidance_passes",
            detail: String::from("必须大于 0"),
        });
    }
    Ok(())
}

fn validate_request(
    request: &ArticulationStackRequest,
    policy: &ArticulationStackPolicy,
) -> Result<(), ArticulationStackError> {
    if !request.staff_half_height_sp.is_finite() || request.staff_half_height_sp <= 0.0 {
        return Err(ArticulationStackError::InvalidStaffHalfHeight {
            value: request.staff_half_height_sp,
        });
    }
    if request.marks.is_empty() {
        return Err(ArticulationStackError::EmptyMarks);
    }
    if request.marks.len() > policy.max_marks_per_stack {
        return Err(ArticulationStackError::TooManyMarks {
            count: request.marks.len(),
            max: policy.max_marks_per_stack,
        });
    }
    if request.obstacles.len() > policy.max_obstacles {
        return Err(ArticulationStackError::TooManyObstacles {
            count: request.obstacles.len(),
            max: policy.max_obstacles,
        });
    }

    let mut seen_marks = BTreeSet::new();
    for mark in &request.marks {
        if mark.id.trim().is_empty() {
            return Err(ArticulationStackError::EmptyIdentifier {
                scope: "奏法记号"
            });
        }
        if !seen_marks.insert(mark.id.as_str()) {
            return Err(ArticulationStackError::DuplicateMarkId {
                id: mark.id.clone(),
            });
        }
        if !mark.width_sp.is_finite() || mark.width_sp <= 0.0 {
            return Err(ArticulationStackError::InvalidDimension {
                scope: "奏法记号",
                id: mark.id.clone(),
                field: "width_sp",
                value: mark.width_sp,
            });
        }
        if !mark.height_sp.is_finite() || mark.height_sp <= 0.0 {
            return Err(ArticulationStackError::InvalidDimension {
                scope: "奏法记号",
                id: mark.id.clone(),
                field: "height_sp",
                value: mark.height_sp,
            });
        }
        if !mark.anchor_x_sp.is_finite() {
            return Err(ArticulationStackError::NonFiniteCoordinate {
                scope: "奏法记号",
                id: mark.id.clone(),
                field: "anchor_x_sp",
                value: mark.anchor_x_sp,
            });
        }
        if !mark.notehead_edge_y_sp.is_finite() {
            return Err(ArticulationStackError::NonFiniteCoordinate {
                scope: "奏法记号",
                id: mark.id.clone(),
                field: "notehead_edge_y_sp",
                value: mark.notehead_edge_y_sp,
            });
        }
        if let Some(stem_tip) = mark.stem_tip_y_sp
            && !stem_tip.is_finite()
        {
            return Err(ArticulationStackError::NonFiniteCoordinate {
                scope: "奏法记号",
                id: mark.id.clone(),
                field: "stem_tip_y_sp",
                value: stem_tip,
            });
        }
    }

    let mut seen_obstacles = BTreeSet::new();
    for obs in &request.obstacles {
        if obs.id.trim().is_empty() {
            return Err(ArticulationStackError::EmptyIdentifier {
                scope: "避让障碍物",
            });
        }
        if !seen_obstacles.insert(obs.id.as_str()) {
            return Err(ArticulationStackError::DuplicateObstacleId { id: obs.id.clone() });
        }
        if !obs.span.start_sp.is_finite()
            || !obs.span.end_sp.is_finite()
            || obs.span.end_sp <= obs.span.start_sp
        {
            return Err(ArticulationStackError::InvalidSpan {
                id: obs.id.clone(),
                start_sp: obs.span.start_sp,
                end_sp: obs.span.end_sp,
            });
        }
        if !obs.min_y_sp.is_finite() {
            return Err(ArticulationStackError::NonFiniteCoordinate {
                scope: "避让障碍物",
                id: obs.id.clone(),
                field: "min_y_sp",
                value: obs.min_y_sp,
            });
        }
        if !obs.max_y_sp.is_finite() {
            return Err(ArticulationStackError::NonFiniteCoordinate {
                scope: "避让障碍物",
                id: obs.id.clone(),
                field: "max_y_sp",
                value: obs.max_y_sp,
            });
        }
        if obs.max_y_sp < obs.min_y_sp {
            return Err(ArticulationStackError::InvalidDimension {
                scope: "避让障碍物",
                id: obs.id.clone(),
                field: "max_y_sp",
                value: obs.max_y_sp,
            });
        }
    }

    Ok(())
}

fn obstacle_clearance_gap(kind: ObstacleKind, policy: &ArticulationStackPolicy) -> f64 {
    match kind {
        ObstacleKind::StaffBody => policy.staff_outer_gap_sp,
        ObstacleKind::Stem => policy.stem_tip_gap_sp,
        ObstacleKind::Beam => policy.beam_gap_sp,
        ObstacleKind::Slur => policy.slur_gap_sp,
        ObstacleKind::Lyric | ObstacleKind::Dynamic => policy.text_gap_sp,
        ObstacleKind::OtherMark => policy.inter_mark_gap_sp,
    }
}

fn vertical_overlaps(a_min: f64, a_max: f64, b_min: f64, b_max: f64, eps: f64) -> bool {
    a_min < b_max - eps && b_min < a_max - eps
}

fn compare_f64_total(a: f64, b: f64) -> Ordering {
    a.total_cmp(&b)
}

fn layout_side(
    side: ArticulationSide,
    marks: &[&ArticulationMarkInput],
    obstacles: &[&AvoidanceObstacle],
    staff_half_height_sp: f64,
    policy: &ArticulationStackPolicy,
) -> Result<Vec<PlacedArticulationMark>, ArticulationStackError> {
    let mut ordered: Vec<&ArticulationMarkInput> = marks.to_vec();
    ordered.sort_by(|a, b| {
        let ra = placement_rule(a.kind).priority_rank;
        let rb = placement_rule(b.kind).priority_rank;
        ra.cmp(&rb)
            .then_with(|| compare_f64_total(a.anchor_x_sp, b.anchor_x_sp))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut placed = Vec::with_capacity(ordered.len());
    let mut cursor_y: Option<f64> = None;

    for (stack_index, mark) in ordered.into_iter().enumerate() {
        let rule = placement_rule(mark.kind);
        let half_w = mark.width_sp * 0.5;
        let span = HorizontalSpan::new(mark.anchor_x_sp - half_w, mark.anchor_x_sp + half_w);
        let effective_height = mark.height_sp + rule.extra_top_pad_sp + rule.extra_bottom_pad_sp;

        let initial_min_y = match side {
            ArticulationSide::Above => {
                let base_edge = mark.notehead_edge_y_sp + policy.base_notehead_gap_sp;
                match cursor_y {
                    Some(prev_top) => base_edge.max(prev_top + policy.inter_mark_gap_sp),
                    None => base_edge,
                }
            }
            ArticulationSide::Below => {
                let base_edge =
                    mark.notehead_edge_y_sp - policy.base_notehead_gap_sp - effective_height;
                match cursor_y {
                    Some(prev_bottom) => {
                        base_edge.min(prev_bottom - policy.inter_mark_gap_sp - effective_height)
                    }
                    None => base_edge,
                }
            }
        };

        let mut min_y = initial_min_y;
        let mut max_y = min_y + effective_height;
        let mut shifted_for_staff = false;
        let mut shifted_for_stem = false;
        let mut shifted_for_obstacles: Vec<String> = Vec::new();
        let mut seen_obs_hits: BTreeSet<String> = BTreeSet::new();

        if rule.snaps_outside_staff {
            match side {
                ArticulationSide::Above => {
                    let staff_floor = staff_half_height_sp + policy.staff_outer_gap_sp;
                    if min_y < staff_floor {
                        min_y = staff_floor;
                        max_y = min_y + effective_height;
                        shifted_for_staff = true;
                    }
                }
                ArticulationSide::Below => {
                    let staff_ceiling = -staff_half_height_sp - policy.staff_outer_gap_sp;
                    if max_y > staff_ceiling {
                        max_y = staff_ceiling;
                        min_y = max_y - effective_height;
                        shifted_for_staff = true;
                    }
                }
            }
        }

        if let Some(stem_tip) = mark.stem_tip_y_sp {
            match side {
                ArticulationSide::Above => {
                    let stem_floor = stem_tip + policy.stem_tip_gap_sp;
                    if min_y < stem_floor {
                        min_y = stem_floor;
                        max_y = min_y + effective_height;
                        shifted_for_stem = true;
                    }
                }
                ArticulationSide::Below => {
                    let stem_ceiling = stem_tip - policy.stem_tip_gap_sp;
                    if max_y > stem_ceiling {
                        max_y = stem_ceiling;
                        min_y = max_y - effective_height;
                        shifted_for_stem = true;
                    }
                }
            }
        }

        let mut sorted_obstacles: Vec<&AvoidanceObstacle> = obstacles
            .iter()
            .copied()
            .filter(|obs| obs.side == side && span.overlaps(obs.span, policy.horizontal_epsilon_sp))
            .collect();
        sorted_obstacles.sort_by(|a, b| match side {
            ArticulationSide::Above => {
                compare_f64_total(a.max_y_sp, b.max_y_sp).then_with(|| a.id.cmp(&b.id))
            }
            ArticulationSide::Below => {
                compare_f64_total(b.min_y_sp, a.min_y_sp).then_with(|| a.id.cmp(&b.id))
            }
        });

        let mut converged = false;
        for _pass in 0..policy.max_avoidance_passes {
            let mut moved = false;
            for obs in &sorted_obstacles {
                if obs.kind == ObstacleKind::Beam && !rule.requires_beam_clearance {
                    continue;
                }
                let gap = obstacle_clearance_gap(obs.kind, policy);
                let obs_min = obs.min_y_sp - gap;
                let obs_max = obs.max_y_sp + gap;
                if vertical_overlaps(min_y, max_y, obs_min, obs_max, policy.horizontal_epsilon_sp) {
                    match side {
                        ArticulationSide::Above => {
                            if min_y < obs_max {
                                min_y = obs_max;
                                max_y = min_y + effective_height;
                                moved = true;
                                if seen_obs_hits.insert(obs.id.clone()) {
                                    shifted_for_obstacles.push(obs.id.clone());
                                }
                            }
                        }
                        ArticulationSide::Below => {
                            if max_y > obs_min {
                                max_y = obs_min;
                                min_y = max_y - effective_height;
                                moved = true;
                                if seen_obs_hits.insert(obs.id.clone()) {
                                    shifted_for_obstacles.push(obs.id.clone());
                                }
                            }
                        }
                    }
                }
            }
            if !moved {
                converged = true;
                break;
            }
        }

        if !converged {
            return Err(ArticulationStackError::AvoidanceDidNotConverge {
                id: mark.id.clone(),
                passes: policy.max_avoidance_passes,
            });
        }

        let shift_applied_sp = (min_y - initial_min_y).abs();
        if shift_applied_sp > policy.max_shift_sp + policy.horizontal_epsilon_sp {
            return Err(ArticulationStackError::MaxShiftExceeded {
                id: mark.id.clone(),
                required_shift_sp: shift_applied_sp,
                max_shift_sp: policy.max_shift_sp,
            });
        }

        cursor_y = Some(match side {
            ArticulationSide::Above => max_y,
            ArticulationSide::Below => min_y,
        });

        placed.push(PlacedArticulationMark {
            id: mark.id.clone(),
            kind: mark.kind,
            side,
            priority_rank: rule.priority_rank,
            stack_index,
            center_x_sp: mark.anchor_x_sp,
            min_x_sp: span.start_sp,
            max_x_sp: span.end_sp,
            min_y_sp: min_y,
            max_y_sp: max_y,
            shift_applied_sp,
            shifted_for_staff,
            shifted_for_stem,
            shifted_for_obstacles,
        });
    }

    Ok(placed)
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
}

fn compute_digest(marks: &[PlacedArticulationMark]) -> u64 {
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    for m in marks {
        fnv1a_update(&mut hash, m.id.as_bytes());
        fnv1a_update(
            &mut hash,
            &[match m.side {
                ArticulationSide::Above => 1,
                ArticulationSide::Below => 2,
            }],
        );
        fnv1a_update(&mut hash, &m.priority_rank.to_le_bytes());
        fnv1a_update(&mut hash, &(m.stack_index as u64).to_le_bytes());
        fnv1a_update(&mut hash, &m.min_y_sp.to_bits().to_le_bytes());
        fnv1a_update(&mut hash, &m.max_y_sp.to_bits().to_le_bytes());
        fnv1a_update(&mut hash, &m.shift_applied_sp.to_bits().to_le_bytes());
    }
    hash
}

pub fn plan_articulation_stack(
    request: &ArticulationStackRequest,
    policy: &ArticulationStackPolicy,
) -> Result<ArticulationStackPlan, ArticulationStackError> {
    validate_policy(policy)?;
    validate_request(request, policy)?;

    let mut above_inputs = Vec::new();
    let mut below_inputs = Vec::new();
    for mark in &request.marks {
        match resolve_side(mark.kind, request.stem_direction, mark.side_override) {
            ArticulationSide::Above => above_inputs.push(mark),
            ArticulationSide::Below => below_inputs.push(mark),
        }
    }

    let obs_refs: Vec<&AvoidanceObstacle> = request.obstacles.iter().collect();
    let mut placed_marks = layout_side(
        ArticulationSide::Above,
        &above_inputs,
        &obs_refs,
        request.staff_half_height_sp,
        policy,
    )?;
    let below_placed = layout_side(
        ArticulationSide::Below,
        &below_inputs,
        &obs_refs,
        request.staff_half_height_sp,
        policy,
    )?;
    let above_count = placed_marks.len();
    let below_count = below_placed.len();
    placed_marks.extend(below_placed);

    let mut shifted_mark_count = 0usize;
    let mut max_above_y_sp: Option<f64> = None;
    let mut min_below_y_sp: Option<f64> = None;
    let mut max_shift_sp = 0.0_f64;

    for m in &placed_marks {
        if m.shift_applied_sp > policy.horizontal_epsilon_sp {
            shifted_mark_count += 1;
        }
        if m.shift_applied_sp > max_shift_sp {
            max_shift_sp = m.shift_applied_sp;
        }
        match m.side {
            ArticulationSide::Above => {
                max_above_y_sp = Some(match max_above_y_sp {
                    Some(prev) => prev.max(m.max_y_sp),
                    None => m.max_y_sp,
                });
            }
            ArticulationSide::Below => {
                min_below_y_sp = Some(match min_below_y_sp {
                    Some(prev) => prev.min(m.min_y_sp),
                    None => m.min_y_sp,
                });
            }
        }
    }

    let deterministic_digest = compute_digest(&placed_marks);
    let summary = ArticulationStackSummary {
        total_marks: placed_marks.len(),
        above_count,
        below_count,
        shifted_mark_count,
        max_above_y_sp,
        min_below_y_sp,
        max_shift_sp,
    };

    Ok(ArticulationStackPlan {
        placed_marks,
        summary,
        deterministic_digest,
    })
}

#[cfg(test)]
mod tests;
