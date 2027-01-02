use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossStaffRole {
    Upper,
    Lower,
}

impl CrossStaffRole {
    pub fn index(self) -> u8 {
        match self {
            Self::Upper => 0,
            Self::Lower => 1,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Upper => "上谱表",
            Self::Lower => "下谱表",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemDirection {
    Up,
    Down,
}

impl StemDirection {
    pub fn sign(self) -> f64 {
        match self {
            Self::Up => 1.0,
            Self::Down => -1.0,
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Up,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "朝上",
            Self::Down => "朝下",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeamPlacementMode {
    OuterUpper,
    OuterLower,
    CenterBetweenStaves,
}

impl BeamPlacementMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::OuterUpper => "上谱表外侧连梁",
            Self::OuterLower => "下谱表外侧连梁",
            Self::CenterBetweenStaves => "跨谱表中置连梁",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeamCollisionTarget {
    Notehead,
    Accidental,
    LedgerLine,
    StaffBoundary,
}

impl BeamCollisionTarget {
    pub fn code(self) -> u8 {
        match self {
            Self::Notehead => 1,
            Self::Accidental => 2,
            Self::LedgerLine => 3,
            Self::StaffBoundary => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Notehead => "符头",
            Self::Accidental => "临时升降号",
            Self::LedgerLine => "加线",
            Self::StaffBoundary => "谱表边界",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CrossStaffSpecError {
    EmptyBeamGroup,
    InvalidStaffSpacing { value: f64 },
    InsufficientInterStaffGap { gap_sp: f64, minimum_sp: f64 },
    NonFiniteMetric { field: &'static str, value: f64 },
    InvalidSlopeLimit { slope: f64 },
    InvalidBeamLevel { note_id: u64, level: u8 },
    NonMonotonicTimeOffset { prev_tick: u64, curr_tick: u64 },
    NonMonotonicPosition { prev_x_sp: f64, curr_x_sp: f64 },
    DuplicateNoteId { note_id: u64 },
    InvalidClearance { field: &'static str, value: f64 },
    InvalidStemLengthRange { min_sp: f64, target_sp: f64 },
    InvalidObstacleBox { obstacle_id: u64 },
    MaxCollisionIterationsExceeded { limit: u8 },
    InvalidNoteSpan { note_id: u64, span_steps: i32 },
}

impl fmt::Display for CrossStaffSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBeamGroup => write!(f, "连梁音符组不能为空"),
            Self::InvalidStaffSpacing { value } => {
                write!(f, "五线谱线距必须为正有限数值，当前值为 {value}")
            }
            Self::InsufficientInterStaffGap { gap_sp, minimum_sp } => {
                write!(
                    f,
                    "跨谱表间距过小：当前 {gap_sp:.2} sp，最小要求 {minimum_sp:.2} sp"
                )
            }
            Self::NonFiniteMetric { field, value } => {
                write!(f, "几何参数「{field}」存在非有限数值：{value}")
            }
            Self::InvalidSlopeLimit { slope } => {
                write!(f, "连梁最大斜率必须在 0.0 至 0.5 之间，当前值为 {slope}")
            }
            Self::InvalidBeamLevel { note_id, level } => {
                write!(
                    f,
                    "音符 {note_id} 的连梁层级非法：当前 {level}，合法范围为 1 至 4"
                )
            }
            Self::NonMonotonicTimeOffset {
                prev_tick,
                curr_tick,
            } => {
                write!(
                    f,
                    "音符时间顺序非单调递增：前序 {prev_tick} ticks，当前 {curr_tick} ticks"
                )
            }
            Self::NonMonotonicPosition {
                prev_x_sp,
                curr_x_sp,
            } => {
                write!(
                    f,
                    "音符水平坐标非单调递增：前序 {prev_x_sp:.2} sp，当前 {curr_x_sp:.2} sp"
                )
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复的音符标识：{note_id}")
            }
            Self::InvalidClearance { field, value } => {
                write!(f, "避让间隙参数「{field}」必须非负且有限，当前值为 {value}")
            }
            Self::InvalidStemLengthRange { min_sp, target_sp } => {
                write!(
                    f,
                    "符干长度区间非法：最小 {min_sp:.2} sp，目标 {target_sp:.2} sp"
                )
            }
            Self::InvalidObstacleBox { obstacle_id } => {
                write!(f, "障碍包围盒 {obstacle_id} 坐标非法或包含非有限数值")
            }
            Self::MaxCollisionIterationsExceeded { limit } => {
                write!(f, "连梁碰撞规避已超过最大迭代上限（{limit} 次）")
            }
            Self::InvalidNoteSpan {
                note_id,
                span_steps,
            } => {
                write!(
                    f,
                    "音符 {note_id} 的和弦跨度步数非法：{span_steps}，不能为负数"
                )
            }
        }
    }
}

impl std::error::Error for CrossStaffSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossStaffConfig {
    pub staff_line_spacing_sp: f64,
    pub inter_staff_distance_sp: f64,
    pub max_beam_slope: f64,
    pub beam_thickness_sp: f64,
    pub beam_gap_sp: f64,
    pub min_stem_length_sp: f64,
    pub target_stem_length_sp: f64,
    pub notehead_width_sp: f64,
    pub notehead_height_sp: f64,
    pub min_beam_clearance_sp: f64,
    pub collision_lift_step_sp: f64,
    pub max_collision_iterations: u8,
    pub kneed_beam_threshold_sp: f64,
    pub fractional_hook_length_sp: f64,
}

impl Default for CrossStaffConfig {
    fn default() -> Self {
        Self {
            staff_line_spacing_sp: 1.0,
            inter_staff_distance_sp: 6.0,
            max_beam_slope: 0.25,
            beam_thickness_sp: 0.50,
            beam_gap_sp: 0.25,
            min_stem_length_sp: 2.50,
            target_stem_length_sp: 3.50,
            notehead_width_sp: 1.18,
            notehead_height_sp: 1.00,
            min_beam_clearance_sp: 0.55,
            collision_lift_step_sp: 0.35,
            max_collision_iterations: 6,
            kneed_beam_threshold_sp: 2.00,
            fractional_hook_length_sp: 1.10,
        }
    }
}

impl CrossStaffConfig {
    pub fn validate(&self) -> Result<(), CrossStaffSpecError> {
        if !self.staff_line_spacing_sp.is_finite() || self.staff_line_spacing_sp <= 0.0 {
            return Err(CrossStaffSpecError::InvalidStaffSpacing {
                value: self.staff_line_spacing_sp,
            });
        }
        let min_gap = 4.0 * self.staff_line_spacing_sp;
        if !self.inter_staff_distance_sp.is_finite() {
            return Err(CrossStaffSpecError::NonFiniteMetric {
                field: "跨谱表间距",
                value: self.inter_staff_distance_sp,
            });
        }
        if self.inter_staff_distance_sp < min_gap {
            return Err(CrossStaffSpecError::InsufficientInterStaffGap {
                gap_sp: self.inter_staff_distance_sp,
                minimum_sp: min_gap,
            });
        }
        if !self.max_beam_slope.is_finite()
            || self.max_beam_slope < 0.0
            || self.max_beam_slope > 0.5
        {
            return Err(CrossStaffSpecError::InvalidSlopeLimit {
                slope: self.max_beam_slope,
            });
        }
        if !self.beam_thickness_sp.is_finite() || self.beam_thickness_sp <= 0.0 {
            return Err(CrossStaffSpecError::InvalidClearance {
                field: "主连梁厚度",
                value: self.beam_thickness_sp,
            });
        }
        if !self.beam_gap_sp.is_finite() || self.beam_gap_sp < 0.0 {
            return Err(CrossStaffSpecError::InvalidClearance {
                field: "连梁层级间距",
                value: self.beam_gap_sp,
            });
        }
        if !self.min_stem_length_sp.is_finite()
            || !self.target_stem_length_sp.is_finite()
            || self.min_stem_length_sp <= 0.0
            || self.target_stem_length_sp < self.min_stem_length_sp
        {
            return Err(CrossStaffSpecError::InvalidStemLengthRange {
                min_sp: self.min_stem_length_sp,
                target_sp: self.target_stem_length_sp,
            });
        }
        if !self.notehead_width_sp.is_finite() || self.notehead_width_sp <= 0.0 {
            return Err(CrossStaffSpecError::InvalidClearance {
                field: "符头宽度",
                value: self.notehead_width_sp,
            });
        }
        if !self.notehead_height_sp.is_finite() || self.notehead_height_sp <= 0.0 {
            return Err(CrossStaffSpecError::InvalidClearance {
                field: "符头高度",
                value: self.notehead_height_sp,
            });
        }
        if !self.min_beam_clearance_sp.is_finite() || self.min_beam_clearance_sp < 0.0 {
            return Err(CrossStaffSpecError::InvalidClearance {
                field: "最小避让净空",
                value: self.min_beam_clearance_sp,
            });
        }
        if !self.collision_lift_step_sp.is_finite() || self.collision_lift_step_sp <= 0.0 {
            return Err(CrossStaffSpecError::InvalidClearance {
                field: "碰撞避让步进",
                value: self.collision_lift_step_sp,
            });
        }
        if !self.kneed_beam_threshold_sp.is_finite() || self.kneed_beam_threshold_sp < 0.0 {
            return Err(CrossStaffSpecError::InvalidClearance {
                field: "中置连梁触发阈值",
                value: self.kneed_beam_threshold_sp,
            });
        }
        if !self.fractional_hook_length_sp.is_finite() || self.fractional_hook_length_sp <= 0.0 {
            return Err(CrossStaffSpecError::InvalidClearance {
                field: "短横梁长度",
                value: self.fractional_hook_length_sp,
            });
        }
        Ok(())
    }

    pub fn upper_staff_center_y_sp(&self) -> f64 {
        self.inter_staff_distance_sp * 0.5 + 2.0 * self.staff_line_spacing_sp
    }

    pub fn lower_staff_center_y_sp(&self) -> f64 {
        -(self.inter_staff_distance_sp * 0.5 + 2.0 * self.staff_line_spacing_sp)
    }

    pub fn inter_staff_center_y_sp(&self) -> f64 {
        0.0
    }

    pub fn upper_staff_bottom_line_y_sp(&self) -> f64 {
        self.inter_staff_distance_sp * 0.5
    }

    pub fn lower_staff_top_line_y_sp(&self) -> f64 {
        -self.inter_staff_distance_sp * 0.5
    }

    pub fn beam_stride_sp(&self) -> f64 {
        self.beam_thickness_sp + self.beam_gap_sp
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossStaffNoteNode {
    pub note_id: u64,
    pub onset_tick: u64,
    pub x_sp: f64,
    pub staff: CrossStaffRole,
    pub staff_step_from_middle: i32,
    pub beam_level: u8,
    pub has_accidental: bool,
    pub accidental_height_sp: f64,
    pub preferred_stem: Option<StemDirection>,
    pub chord_span_steps: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaffObstacleBox {
    pub obstacle_id: u64,
    pub target: BeamCollisionTarget,
    pub min_x_sp: f64,
    pub max_x_sp: f64,
    pub min_y_sp: f64,
    pub max_y_sp: f64,
}

impl StaffObstacleBox {
    pub fn validate(&self) -> Result<(), CrossStaffSpecError> {
        let coords = [self.min_x_sp, self.max_x_sp, self.min_y_sp, self.max_y_sp];
        if coords.iter().any(|v| !v.is_finite())
            || self.min_x_sp > self.max_x_sp
            || self.min_y_sp > self.max_y_sp
        {
            return Err(CrossStaffSpecError::InvalidObstacleBox {
                obstacle_id: self.obstacle_id,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedNoteStem {
    pub note_id: u64,
    pub staff: CrossStaffRole,
    pub x_sp: f64,
    pub notehead_y_sp: f64,
    pub stem_direction: StemDirection,
    pub stem_start_y_sp: f64,
    pub stem_end_y_sp: f64,
    pub stem_length_sp: f64,
    pub flipped_for_center_beam: bool,
    pub shortened_warning: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamCollisionAdjustment {
    pub iteration: u8,
    pub obstacle_id: u64,
    pub target: BeamCollisionTarget,
    pub shift_y_sp: f64,
    pub resolved_y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossStaffBeamSegment {
    pub level: u8,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub start_y_sp: f64,
    pub end_y_sp: f64,
    pub slope: f64,
    pub is_fractional_hook: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossStaffBeamPlan {
    pub placement_mode: BeamPlacementMode,
    pub base_slope: f64,
    pub slope_clamped: bool,
    pub primary_start_y_sp: f64,
    pub primary_end_y_sp: f64,
    pub stems: Vec<ResolvedNoteStem>,
    pub beam_segments: Vec<CrossStaffBeamSegment>,
    pub adjustments: Vec<BeamCollisionAdjustment>,
    pub collision_count: usize,
    pub upper_count: usize,
    pub lower_count: usize,
    pub notes_by_staff: BTreeMap<u8, Vec<u64>>,
    pub collision_targets_hit: BTreeSet<u8>,
    pub min_achieved_clearance_sp: f64,
    pub inter_staff_center_y_sp: f64,
}

pub fn note_y_sp(node: &CrossStaffNoteNode, config: &CrossStaffConfig) -> f64 {
    let center = match node.staff {
        CrossStaffRole::Upper => config.upper_staff_center_y_sp(),
        CrossStaffRole::Lower => config.lower_staff_center_y_sp(),
    };
    center + (node.staff_step_from_middle as f64) * 0.5 * config.staff_line_spacing_sp
}

pub fn beam_y_at_x(start_x: f64, end_x: f64, start_y: f64, end_y: f64, x: f64) -> f64 {
    let dx = end_x - start_x;
    if dx.abs() <= 1e-9 {
        return (start_y + end_y) * 0.5;
    }
    let ratio = ((x - start_x) / dx).clamp(0.0, 1.0);
    start_y + (end_y - start_y) * ratio
}

pub fn validate_inputs(
    notes: &[CrossStaffNoteNode],
    obstacles: &[StaffObstacleBox],
    config: &CrossStaffConfig,
) -> Result<(), CrossStaffSpecError> {
    config.validate()?;
    if notes.is_empty() {
        return Err(CrossStaffSpecError::EmptyBeamGroup);
    }

    let mut seen_ids = BTreeSet::new();
    let mut prev_tick: Option<u64> = None;
    let mut prev_x: Option<f64> = None;

    for node in notes {
        if !seen_ids.insert(node.note_id) {
            return Err(CrossStaffSpecError::DuplicateNoteId {
                note_id: node.note_id,
            });
        }
        if !node.x_sp.is_finite() {
            return Err(CrossStaffSpecError::NonFiniteMetric {
                field: "音符水平坐标",
                value: node.x_sp,
            });
        }
        if !node.accidental_height_sp.is_finite() || node.accidental_height_sp < 0.0 {
            return Err(CrossStaffSpecError::InvalidClearance {
                field: "临时升降号高度",
                value: node.accidental_height_sp,
            });
        }
        if node.beam_level == 0 || node.beam_level > 4 {
            return Err(CrossStaffSpecError::InvalidBeamLevel {
                note_id: node.note_id,
                level: node.beam_level,
            });
        }
        if node.chord_span_steps < 0 {
            return Err(CrossStaffSpecError::InvalidNoteSpan {
                note_id: node.note_id,
                span_steps: node.chord_span_steps,
            });
        }
        if let Some(pt) = prev_tick
            && node.onset_tick < pt
        {
            return Err(CrossStaffSpecError::NonMonotonicTimeOffset {
                prev_tick: pt,
                curr_tick: node.onset_tick,
            });
        }
        if let Some(px) = prev_x
            && node.x_sp < px
        {
            return Err(CrossStaffSpecError::NonMonotonicPosition {
                prev_x_sp: px,
                curr_x_sp: node.x_sp,
            });
        }
        prev_tick = Some(node.onset_tick);
        prev_x = Some(node.x_sp);
    }

    for obstacle in obstacles {
        obstacle.validate()?;
    }

    Ok(())
}

pub fn determine_placement_mode(
    notes: &[CrossStaffNoteNode],
    config: &CrossStaffConfig,
) -> BeamPlacementMode {
    let mut upper_count = 0usize;
    let mut lower_count = 0usize;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for node in notes {
        match node.staff {
            CrossStaffRole::Upper => upper_count += 1,
            CrossStaffRole::Lower => lower_count += 1,
        }
        let y = note_y_sp(node, config);
        if y < min_y {
            min_y = y;
        }
        if y > max_y {
            max_y = y;
        }
    }

    if upper_count > 0 && lower_count > 0 {
        let vertical_span = max_y - min_y;
        if vertical_span >= config.kneed_beam_threshold_sp {
            return BeamPlacementMode::CenterBetweenStaves;
        }
    }

    if lower_count == 0 {
        let avg_step: f64 = notes
            .iter()
            .map(|n| n.staff_step_from_middle as f64)
            .sum::<f64>()
            / (notes.len().max(1) as f64);
        if avg_step >= 0.0 {
            return BeamPlacementMode::OuterLower;
        }
        return BeamPlacementMode::OuterUpper;
    }

    if upper_count == 0 {
        let avg_step: f64 = notes
            .iter()
            .map(|n| n.staff_step_from_middle as f64)
            .sum::<f64>()
            / (notes.len().max(1) as f64);
        if avg_step <= 0.0 {
            return BeamPlacementMode::OuterUpper;
        }
        return BeamPlacementMode::OuterLower;
    }

    BeamPlacementMode::CenterBetweenStaves
}

pub fn compute_group_slope(xs: &[f64], ys: &[f64], max_slope: f64) -> (f64, bool) {
    if xs.len() < 2 || ys.len() != xs.len() {
        return (0.0, false);
    }

    let first_y = ys[0];
    let last_y = ys[ys.len() - 1];
    let all_equal = ys.iter().all(|y| (*y - first_y).abs() <= 1e-6);
    if all_equal {
        return (0.0, false);
    }

    let has_interior_reversal = ys.windows(3).any(|w| {
        let d1 = w[1] - w[0];
        let d2 = w[2] - w[1];
        d1 * d2 < -1e-6
    });
    if has_interior_reversal && (last_y - first_y).abs() <= 0.25 {
        return (0.0, false);
    }

    let n = xs.len() as f64;
    let mean_x = xs.iter().sum::<f64>() / n;
    let mean_y = ys.iter().sum::<f64>() / n;

    let mut num = 0.0;
    let mut den = 0.0;
    for (x, y) in xs.iter().zip(ys.iter()) {
        let dx = *x - mean_x;
        num += dx * (*y - mean_y);
        den += dx * dx;
    }

    if den.abs() <= 1e-9 {
        return (0.0, false);
    }

    let raw_slope = num / den;
    if raw_slope > max_slope {
        (max_slope, true)
    } else if raw_slope < -max_slope {
        (-max_slope, true)
    } else {
        (raw_slope, false)
    }
}

pub fn segment_intersects_box(
    start_x: f64,
    end_x: f64,
    start_y: f64,
    end_y: f64,
    half_thickness: f64,
    box_item: &StaffObstacleBox,
    clearance: f64,
) -> Option<f64> {
    let min_seg_x = start_x.min(end_x);
    let max_seg_x = start_x.max(end_x);
    let expanded_min_x = box_item.min_x_sp - clearance * 0.25;
    let expanded_max_x = box_item.max_x_sp + clearance * 0.25;

    if max_seg_x < expanded_min_x || min_seg_x > expanded_max_x {
        return None;
    }

    let sample_left = min_seg_x.max(expanded_min_x);
    let sample_right = max_seg_x.min(expanded_max_x);
    let sample_mid = (sample_left + sample_right) * 0.5;
    let samples = [sample_left, sample_mid, sample_right];

    let obs_min_y = box_item.min_y_sp - clearance;
    let obs_max_y = box_item.max_y_sp + clearance;

    let mut max_overlap = 0.0;
    for sx in samples {
        let by = beam_y_at_x(start_x, end_x, start_y, end_y, sx);
        let seg_min_y = by - half_thickness;
        let seg_max_y = by + half_thickness;
        if seg_max_y > obs_min_y && seg_min_y < obs_max_y {
            let overlap = (seg_max_y - obs_min_y).min(obs_max_y - seg_min_y);
            if overlap > max_overlap {
                max_overlap = overlap;
            }
        }
    }

    if max_overlap > 0.0 {
        Some(max_overlap)
    } else {
        None
    }
}

fn resolve_stem_direction(
    node: &CrossStaffNoteNode,
    placement_mode: BeamPlacementMode,
    beam_y: f64,
    note_y: f64,
) -> (StemDirection, bool) {
    match placement_mode {
        BeamPlacementMode::OuterUpper => (StemDirection::Up, false),
        BeamPlacementMode::OuterLower => (StemDirection::Down, false),
        BeamPlacementMode::CenterBetweenStaves => {
            let target_dir = if beam_y >= note_y {
                StemDirection::Up
            } else {
                StemDirection::Down
            };
            let flipped = match node.preferred_stem {
                Some(pref) => pref != target_dir,
                None => match node.staff {
                    CrossStaffRole::Upper => target_dir != StemDirection::Down,
                    CrossStaffRole::Lower => target_dir != StemDirection::Up,
                },
            };
            (target_dir, flipped)
        }
    }
}

fn build_beam_segments(
    notes: &[CrossStaffNoteNode],
    primary_start_x: f64,
    primary_end_x: f64,
    primary_start_y: f64,
    primary_end_y: f64,
    slope: f64,
    placement_mode: BeamPlacementMode,
    config: &CrossStaffConfig,
) -> Vec<CrossStaffBeamSegment> {
    let mut segments = Vec::new();
    let max_level = notes.iter().map(|n| n.beam_level).max().unwrap_or(1);

    let level_offset_sign = match placement_mode {
        BeamPlacementMode::OuterUpper => -1.0,
        BeamPlacementMode::OuterLower => 1.0,
        BeamPlacementMode::CenterBetweenStaves => -1.0,
    };

    segments.push(CrossStaffBeamSegment {
        level: 1,
        start_x_sp: primary_start_x,
        end_x_sp: primary_end_x,
        start_y_sp: primary_start_y,
        end_y_sp: primary_end_y,
        slope,
        is_fractional_hook: false,
    });

    for level in 2..=max_level {
        let offset = (level - 1) as f64 * config.beam_stride_sp() * level_offset_sign;
        let mut idx = 0usize;
        while idx < notes.len() {
            if notes[idx].beam_level < level {
                idx += 1;
                continue;
            }
            let run_start = idx;
            while idx + 1 < notes.len() && notes[idx + 1].beam_level >= level {
                idx += 1;
            }
            let run_end = idx;
            if run_start == run_end {
                let anchor_x = notes[run_start].x_sp;
                let hook_dir = if run_start + 1 < notes.len() {
                    1.0
                } else {
                    -1.0
                };
                let target_x = (anchor_x + hook_dir * config.fractional_hook_length_sp)
                    .clamp(primary_start_x, primary_end_x);
                let sx = anchor_x.min(target_x);
                let ex = anchor_x.max(target_x);
                let sy = beam_y_at_x(
                    primary_start_x,
                    primary_end_x,
                    primary_start_y,
                    primary_end_y,
                    sx,
                ) + offset;
                let ey = beam_y_at_x(
                    primary_start_x,
                    primary_end_x,
                    primary_start_y,
                    primary_end_y,
                    ex,
                ) + offset;
                segments.push(CrossStaffBeamSegment {
                    level,
                    start_x_sp: sx,
                    end_x_sp: ex,
                    start_y_sp: sy,
                    end_y_sp: ey,
                    slope,
                    is_fractional_hook: true,
                });
            } else {
                let sx = notes[run_start].x_sp;
                let ex = notes[run_end].x_sp;
                let sy = beam_y_at_x(
                    primary_start_x,
                    primary_end_x,
                    primary_start_y,
                    primary_end_y,
                    sx,
                ) + offset;
                let ey = beam_y_at_x(
                    primary_start_x,
                    primary_end_x,
                    primary_start_y,
                    primary_end_y,
                    ex,
                ) + offset;
                segments.push(CrossStaffBeamSegment {
                    level,
                    start_x_sp: sx,
                    end_x_sp: ex,
                    start_y_sp: sy,
                    end_y_sp: ey,
                    slope,
                    is_fractional_hook: false,
                });
            }
            idx += 1;
        }
    }

    segments
}

pub fn resolve_cross_staff_beam(
    notes: &[CrossStaffNoteNode],
    obstacles: &[StaffObstacleBox],
    config: &CrossStaffConfig,
) -> Result<CrossStaffBeamPlan, CrossStaffSpecError> {
    validate_inputs(notes, obstacles, config)?;

    let placement_mode = determine_placement_mode(notes, config);
    let xs: Vec<f64> = notes.iter().map(|n| n.x_sp).collect();
    let ys: Vec<f64> = notes.iter().map(|n| note_y_sp(n, config)).collect();

    let (base_slope, slope_clamped) = compute_group_slope(&xs, &ys, config.max_beam_slope);
    let start_x = xs[0];
    let end_x = xs[xs.len() - 1];
    let mean_x = xs.iter().sum::<f64>() / (xs.len() as f64);

    let mut anchor_center_y = match placement_mode {
        BeamPlacementMode::OuterUpper => {
            let max_y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            max_y + config.target_stem_length_sp
        }
        BeamPlacementMode::OuterLower => {
            let min_y = ys.iter().copied().fold(f64::INFINITY, f64::min);
            min_y - config.target_stem_length_sp
        }
        BeamPlacementMode::CenterBetweenStaves => {
            let min_y = ys.iter().copied().fold(f64::INFINITY, f64::min);
            let max_y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let mid = (min_y + max_y) * 0.5;
            mid.clamp(
                config.lower_staff_top_line_y_sp() + config.min_beam_clearance_sp,
                config.upper_staff_bottom_line_y_sp() - config.min_beam_clearance_sp,
            )
        }
    };

    let mut primary_start_y = anchor_center_y + base_slope * (start_x - mean_x);
    let mut primary_end_y = anchor_center_y + base_slope * (end_x - mean_x);

    if placement_mode == BeamPlacementMode::OuterUpper {
        let mut required_shift = 0.0;
        for (i, node) in notes.iter().enumerate() {
            let by = beam_y_at_x(start_x, end_x, primary_start_y, primary_end_y, node.x_sp);
            let min_y = ys[i] + config.min_stem_length_sp;
            if by < min_y {
                required_shift = f64::max(required_shift, min_y - by);
            }
        }
        anchor_center_y += required_shift;
        primary_start_y += required_shift;
        primary_end_y += required_shift;
    } else if placement_mode == BeamPlacementMode::OuterLower {
        let mut required_shift = 0.0;
        for (i, node) in notes.iter().enumerate() {
            let by = beam_y_at_x(start_x, end_x, primary_start_y, primary_end_y, node.x_sp);
            let max_y = ys[i] - config.min_stem_length_sp;
            if by > max_y {
                required_shift = f64::max(required_shift, by - max_y);
            }
        }
        anchor_center_y -= required_shift;
        primary_start_y -= required_shift;
        primary_end_y -= required_shift;
    }

    let half_thickness = config.beam_thickness_sp * 0.5;
    let mut adjustments = Vec::new();
    let mut collision_targets_hit = BTreeSet::new();

    if !obstacles.is_empty() {
        let mut resolved = false;
        for iteration in 1..=config.max_collision_iterations {
            let mut hit_any = false;
            for obstacle in obstacles {
                if let Some(_overlap) = segment_intersects_box(
                    start_x,
                    end_x,
                    primary_start_y,
                    primary_end_y,
                    half_thickness,
                    obstacle,
                    config.min_beam_clearance_sp,
                ) {
                    hit_any = true;
                    collision_targets_hit.insert(obstacle.target.code());
                    let obs_mid_y = (obstacle.min_y_sp + obstacle.max_y_sp) * 0.5;
                    let beam_mid_y = (primary_start_y + primary_end_y) * 0.5;
                    let shift_dir = match placement_mode {
                        BeamPlacementMode::OuterUpper => 1.0,
                        BeamPlacementMode::OuterLower => -1.0,
                        BeamPlacementMode::CenterBetweenStaves => {
                            if beam_mid_y >= obs_mid_y {
                                1.0
                            } else {
                                -1.0
                            }
                        }
                    };
                    let delta = config.collision_lift_step_sp * shift_dir;
                    primary_start_y += delta;
                    primary_end_y += delta;
                    anchor_center_y += delta;
                    adjustments.push(BeamCollisionAdjustment {
                        iteration,
                        obstacle_id: obstacle.obstacle_id,
                        target: obstacle.target,
                        shift_y_sp: delta,
                        resolved_y_sp: anchor_center_y,
                    });
                }
            }
            if !hit_any {
                resolved = true;
                break;
            }
        }
        if !resolved && !obstacles.is_empty() {
            let still_hit = obstacles.iter().any(|obstacle| {
                segment_intersects_box(
                    start_x,
                    end_x,
                    primary_start_y,
                    primary_end_y,
                    half_thickness,
                    obstacle,
                    config.min_beam_clearance_sp,
                )
                .is_some()
            });
            if still_hit {
                return Err(CrossStaffSpecError::MaxCollisionIterationsExceeded {
                    limit: config.max_collision_iterations,
                });
            }
        }
    }

    let mut min_achieved_clearance_sp = f64::INFINITY;
    for obstacle in obstacles {
        if let Some(obs_x_overlap) = {
            let min_seg_x = start_x.min(end_x);
            let max_seg_x = start_x.max(end_x);
            if max_seg_x < obstacle.min_x_sp || min_seg_x > obstacle.max_x_sp {
                None
            } else {
                Some((min_seg_x.max(obstacle.min_x_sp) + max_seg_x.min(obstacle.max_x_sp)) * 0.5)
            }
        } {
            let by = beam_y_at_x(
                start_x,
                end_x,
                primary_start_y,
                primary_end_y,
                obs_x_overlap,
            );
            let dist = if by >= obstacle.max_y_sp {
                (by - half_thickness) - obstacle.max_y_sp
            } else if by <= obstacle.min_y_sp {
                obstacle.min_y_sp - (by + half_thickness)
            } else {
                0.0
            };
            if dist < min_achieved_clearance_sp {
                min_achieved_clearance_sp = dist;
            }
        }
    }
    if !min_achieved_clearance_sp.is_finite() {
        min_achieved_clearance_sp = config.inter_staff_distance_sp * 0.5;
    }

    let mut stems = Vec::with_capacity(notes.len());
    let mut upper_count = 0usize;
    let mut lower_count = 0usize;
    let mut notes_by_staff: BTreeMap<u8, Vec<u64>> = BTreeMap::new();

    for (i, node) in notes.iter().enumerate() {
        match node.staff {
            CrossStaffRole::Upper => upper_count += 1,
            CrossStaffRole::Lower => lower_count += 1,
        }
        notes_by_staff
            .entry(node.staff.index())
            .or_default()
            .push(node.note_id);

        let ny = ys[i];
        let beam_y = beam_y_at_x(start_x, end_x, primary_start_y, primary_end_y, node.x_sp);
        let (stem_dir, flipped) = resolve_stem_direction(node, placement_mode, beam_y, ny);
        let stem_len = (beam_y - ny).abs();
        let shortened_warning = stem_len + 1e-6 < config.min_stem_length_sp;

        stems.push(ResolvedNoteStem {
            note_id: node.note_id,
            staff: node.staff,
            x_sp: node.x_sp,
            notehead_y_sp: ny,
            stem_direction: stem_dir,
            stem_start_y_sp: ny,
            stem_end_y_sp: beam_y,
            stem_length_sp: stem_len,
            flipped_for_center_beam: flipped,
            shortened_warning,
        });
    }

    let beam_segments = build_beam_segments(
        notes,
        start_x,
        end_x,
        primary_start_y,
        primary_end_y,
        base_slope,
        placement_mode,
        config,
    );

    let collision_count = adjustments.len();

    Ok(CrossStaffBeamPlan {
        placement_mode,
        base_slope,
        slope_clamped,
        primary_start_y_sp: primary_start_y,
        primary_end_y_sp: primary_end_y,
        stems,
        beam_segments,
        adjustments,
        collision_count,
        upper_count,
        lower_count,
        notes_by_staff,
        collision_targets_hit,
        min_achieved_clearance_sp,
        inter_staff_center_y_sp: config.inter_staff_center_y_sp(),
    })
}

pub fn build_plan_summary_map(plan: &CrossStaffBeamPlan) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    map.insert(
        String::from("连梁模式"),
        String::from(plan.placement_mode.label_zh()),
    );
    map.insert(String::from("上谱表音符数"), plan.upper_count.to_string());
    map.insert(String::from("下谱表音符数"), plan.lower_count.to_string());
    map.insert(String::from("连梁斜率"), format!("{:.3}", plan.base_slope));
    map.insert(
        String::from("斜率是否钳位"),
        String::from(if plan.slope_clamped { "是" } else { "否" }),
    );
    map.insert(
        String::from("碰撞避让次数"),
        plan.collision_count.to_string(),
    );
    map.insert(
        String::from("最小净空_sp"),
        format!("{:.2}", plan.min_achieved_clearance_sp),
    );
    map
}

pub fn format_plan_report_zh(plan: &CrossStaffBeamPlan) -> String {
    format!(
        "模式={}，上谱表={}，下谱表={}，斜率={:.3}，钳位={}，避让={}次，最小净空={:.2} sp",
        plan.placement_mode.label_zh(),
        plan.upper_count,
        plan.lower_count,
        plan.base_slope,
        if plan.slope_clamped { "是" } else { "否" },
        plan.collision_count,
        plan.min_achieved_clearance_sp,
    )
}

#[cfg(test)]
mod tests;
