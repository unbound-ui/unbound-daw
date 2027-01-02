use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const EPSILON_SP: f64 = 1e-6;
const BASE_TEXT_HEIGHT_SP: f64 = 2.2;
const CIRCLE_ASPECT_FACTOR: f64 = 1.15;
const OVAL_WIDTH_FACTOR: f64 = 1.25;
const MAX_FONT_SCALE: f64 = 8.0;
const MAX_DIMENSION_SP: f64 = 1000.0;
const MAX_SEQUENCE_DIGITS: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RehearsalMarkSpecError {
    EmptyMarkId,
    DuplicateMarkId(String),
    DuplicateMeasureAnchor(u32),
    InvalidMeasureNumber(u32),
    InvalidSystemIndex {
        system_index: u32,
        system_count: u32,
    },
    InvalidPadding(String),
    InvalidBorderWidth(String),
    InvalidMinGap(String),
    InvalidFontScale(String),
    SequenceOverflow,
    InvalidStep(u32),
    InvalidCollisionBudget(u32),
    NonFiniteMetric(&'static str),
    EmptyDocument,
    InvalidObstacleBounds(String),
    InvalidSystemBounds(String),
    MarkNotFound(String),
    InvalidBoxDimension(String),
    InvariantViolation(String),
}

impl fmt::Display for RehearsalMarkSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMarkId => write!(f, "排练记号标识不能为空"),
            Self::DuplicateMarkId(id) => write!(f, "排练记号标识重复：{}", id),
            Self::DuplicateMeasureAnchor(bar) => {
                write!(f, "小节 {} 存在重复的排练记号锚点", bar)
            }
            Self::InvalidMeasureNumber(bar) => {
                write!(f, "无效的小节号：{}，必须大于 0", bar)
            }
            Self::InvalidSystemIndex {
                system_index,
                system_count,
            } => write!(
                f,
                "系统索引 {} 超出有效范围（总系统数 {}）",
                system_index, system_count
            ),
            Self::InvalidPadding(detail) => write!(f, "外框内边距配置无效：{}", detail),
            Self::InvalidBorderWidth(detail) => write!(f, "外框线宽配置无效：{}", detail),
            Self::InvalidMinGap(detail) => write!(f, "最小间距配置无效：{}", detail),
            Self::InvalidFontScale(detail) => write!(f, "字号缩放配置无效：{}", detail),
            Self::SequenceOverflow => write!(f, "排练记号序号递增发生溢出"),
            Self::InvalidStep(step) => write!(f, "序号递增步长 {} 无效，必须大于 0", step),
            Self::InvalidCollisionBudget(iters) => {
                write!(f, "碰撞避让迭代上限 {} 无效，必须大于 0", iters)
            }
            Self::NonFiniteMetric(name) => write!(f, "排版度量 {} 不是有限数值", name),
            Self::EmptyDocument => write!(f, "乐谱系统列表不能为空"),
            Self::InvalidObstacleBounds(id) => write!(f, "障碍物 {} 的包围盒无效", id),
            Self::InvalidSystemBounds(detail) => write!(f, "系统边界参数无效：{}", detail),
            Self::MarkNotFound(id) => write!(f, "未找到指定的排练记号：{}", id),
            Self::InvalidBoxDimension(detail) => write!(f, "外框尺寸参数无效：{}", detail),
            Self::InvariantViolation(detail) => write!(f, "排练记号排版不变量校验失败：{}", detail),
        }
    }
}

impl std::error::Error for RehearsalMarkSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RehearsalSequenceScheme {
    Alphabetic {
        start_index: u32,
        step: u32,
        skip_i_and_o: bool,
        uppercase: bool,
    },
    Numeric {
        start_number: u32,
        step: u32,
    },
    MeasureNumber {
        prefix: String,
        suffix: String,
    },
}

impl Default for RehearsalSequenceScheme {
    fn default() -> Self {
        Self::Alphabetic {
            start_index: 0,
            step: 1,
            skip_i_and_o: true,
            uppercase: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RehearsalBoxShape {
    Rectangle,
    RoundedRectangle,
    Circle,
    Oval,
    Underline,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RehearsalHorizontalAlignment {
    BarlineCentered,
    LeftAlignedToBarline,
    RightAlignedToBarline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossSystemAlignmentMode {
    PerSystemUniformBaseline,
    GlobalUniformBaseline,
    LocalTightFit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObstacleKind {
    ChordSymbol,
    TempoText,
    VoltaBracket,
    DynamicMark,
    SlurApex,
    NoteheadStem,
    LyricLine,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectSp {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl RectSp {
    pub fn is_valid(&self) -> bool {
        self.left.is_finite()
            && self.top.is_finite()
            && self.right.is_finite()
            && self.bottom.is_finite()
            && self.right >= self.left
            && self.top >= self.bottom
    }

    pub fn width(&self) -> f64 {
        (self.right - self.left).max(0.0)
    }

    pub fn height(&self) -> f64 {
        (self.top - self.bottom).max(0.0)
    }

    pub fn center_x(&self) -> f64 {
        0.5 * (self.left + self.right)
    }

    pub fn center_y(&self) -> f64 {
        0.5 * (self.top + self.bottom)
    }

    pub fn expanded(&self, pad_x: f64, pad_y: f64) -> Self {
        Self {
            left: self.left - pad_x,
            top: self.top + pad_y,
            right: self.right + pad_x,
            bottom: self.bottom - pad_y,
        }
    }

    pub fn translate(&self, dx: f64, dy: f64) -> Self {
        Self {
            left: self.left + dx,
            top: self.top + dy,
            right: self.right + dx,
            bottom: self.bottom + dy,
        }
    }

    pub fn overlap_area(&self, other: &Self) -> f64 {
        let ox = (self.right.min(other.right) - self.left.max(other.left)).max(0.0);
        let oy = (self.top.min(other.top) - self.bottom.max(other.bottom)).max(0.0);
        ox * oy
    }

    pub fn intersects(&self, other: &Self) -> bool {
        self.overlap_area(other) > EPSILON_SP * EPSILON_SP
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RehearsalBoxStyle {
    pub shape: RehearsalBoxShape,
    pub padding_x_sp: f64,
    pub padding_y_sp: f64,
    pub border_width_sp: f64,
    pub min_width_sp: f64,
    pub min_height_sp: f64,
    pub font_scale: f64,
    pub char_advance_sp: f64,
}

impl Default for RehearsalBoxStyle {
    fn default() -> Self {
        Self {
            shape: RehearsalBoxShape::Rectangle,
            padding_x_sp: 0.75,
            padding_y_sp: 0.45,
            border_width_sp: 0.16,
            min_width_sp: 2.8,
            min_height_sp: 2.8,
            font_scale: 1.0,
            char_advance_sp: 1.35,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RehearsalMarkAnchor {
    pub mark_id: String,
    pub measure_number: u32,
    pub system_index: u32,
    pub barline_x_sp: f64,
    pub custom_label: Option<String>,
    pub manual_offset_y_sp: f64,
    pub preferred_alignment: RehearsalHorizontalAlignment,
    pub locked_label: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutObstacle {
    pub obstacle_id: String,
    pub system_index: u32,
    pub kind: ObstacleKind,
    pub bounds: RectSp,
    pub priority: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemMetrics {
    pub system_index: u32,
    pub staff_top_y_sp: f64,
    pub left_margin_x_sp: f64,
    pub right_margin_x_sp: f64,
    pub min_clearance_above_staff_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RehearsalMarkLayoutConfig {
    pub sequence: RehearsalSequenceScheme,
    pub box_style: RehearsalBoxStyle,
    pub min_horizontal_gap_sp: f64,
    pub min_vertical_clearance_sp: f64,
    pub vertical_lift_step_sp: f64,
    pub max_collision_iterations: u32,
    pub system_alignment: CrossSystemAlignmentMode,
    pub renumber_on_insert: bool,
    pub clamp_to_system_margins: bool,
}

impl Default for RehearsalMarkLayoutConfig {
    fn default() -> Self {
        Self {
            sequence: RehearsalSequenceScheme::default(),
            box_style: RehearsalBoxStyle::default(),
            min_horizontal_gap_sp: 0.6,
            min_vertical_clearance_sp: 0.5,
            vertical_lift_step_sp: 0.65,
            max_collision_iterations: 24,
            system_alignment: CrossSystemAlignmentMode::PerSystemUniformBaseline,
            renumber_on_insert: true,
            clamp_to_system_margins: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedRehearsalMark {
    pub mark_id: String,
    pub measure_number: u32,
    pub system_index: u32,
    pub sequence_index: u32,
    pub label: String,
    pub box_bounds: RectSp,
    pub text_width_sp: f64,
    pub text_height_sp: f64,
    pub baseline_y_sp: f64,
    pub vertical_lift_sp: f64,
    pub horizontal_shift_sp: f64,
    pub collision_resolved: bool,
    pub residual_overlap_area_sp2: f64,
    pub colliding_obstacle_ids: BTreeSet<String>,
    pub system_baseline_aligned: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemRehearsalSummary {
    pub system_index: u32,
    pub mark_count: usize,
    pub unified_top_y_sp: f64,
    pub unified_bottom_y_sp: f64,
    pub max_lift_sp: f64,
    pub max_residual_overlap_sp2: f64,
    pub mark_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RehearsalMarkLayoutReport {
    pub marks: Vec<PlacedRehearsalMark>,
    pub by_id: BTreeMap<String, usize>,
    pub by_measure: BTreeMap<u32, String>,
    pub system_summaries: BTreeMap<u32, SystemRehearsalSummary>,
    pub global_baseline_bottom_y_sp: Option<f64>,
    pub total_collisions_detected: u32,
    pub total_collisions_resolved: u32,
    pub total_residual_overlap_sp2: f64,
    pub total_mark_overlaps: u32,
}

fn ensure_finite(value: f64, name: &'static str) -> Result<f64, RehearsalMarkSpecError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(RehearsalMarkSpecError::NonFiniteMetric(name))
    }
}

fn validate_config(config: &RehearsalMarkLayoutConfig) -> Result<(), RehearsalMarkSpecError> {
    match &config.sequence {
        RehearsalSequenceScheme::Alphabetic { step, .. }
        | RehearsalSequenceScheme::Numeric { step, .. } => {
            if *step == 0 {
                return Err(RehearsalMarkSpecError::InvalidStep(*step));
            }
        }
        RehearsalSequenceScheme::MeasureNumber { .. } => {}
    }

    let style = &config.box_style;
    let pad_x = ensure_finite(style.padding_x_sp, "padding_x_sp")?;
    let pad_y = ensure_finite(style.padding_y_sp, "padding_y_sp")?;
    if pad_x < 0.0 || pad_y < 0.0 || pad_x > MAX_DIMENSION_SP || pad_y > MAX_DIMENSION_SP {
        return Err(RehearsalMarkSpecError::InvalidPadding(format!(
            "水平={:.2}，垂直={:.2}",
            pad_x, pad_y
        )));
    }

    let border = ensure_finite(style.border_width_sp, "border_width_sp")?;
    if border < 0.0 || border > 4.0 {
        return Err(RehearsalMarkSpecError::InvalidBorderWidth(format!(
            "{:.2}",
            border
        )));
    }

    let min_w = ensure_finite(style.min_width_sp, "min_width_sp")?;
    let min_h = ensure_finite(style.min_height_sp, "min_height_sp")?;
    let char_adv = ensure_finite(style.char_advance_sp, "char_advance_sp")?;
    if min_w <= 0.0 || min_h <= 0.0 || char_adv <= 0.0 {
        return Err(RehearsalMarkSpecError::InvalidBoxDimension(format!(
            "最小宽={:.2}，最小高={:.2}，字宽={:.2}",
            min_w, min_h, char_adv
        )));
    }

    let font_scale = ensure_finite(style.font_scale, "font_scale")?;
    if font_scale <= 0.0 || font_scale > MAX_FONT_SCALE {
        return Err(RehearsalMarkSpecError::InvalidFontScale(format!(
            "{:.2}",
            font_scale
        )));
    }

    let min_hgap = ensure_finite(config.min_horizontal_gap_sp, "min_horizontal_gap_sp")?;
    let min_vgap = ensure_finite(
        config.min_vertical_clearance_sp,
        "min_vertical_clearance_sp",
    )?;
    let lift_step = ensure_finite(config.vertical_lift_step_sp, "vertical_lift_step_sp")?;
    if min_hgap < 0.0 || min_vgap < 0.0 || lift_step <= 0.0 {
        return Err(RehearsalMarkSpecError::InvalidMinGap(format!(
            "水平间距={:.2}，垂直间隙={:.2}，抬升步进={:.2}",
            min_hgap, min_vgap, lift_step
        )));
    }

    if config.max_collision_iterations == 0 {
        return Err(RehearsalMarkSpecError::InvalidCollisionBudget(
            config.max_collision_iterations,
        ));
    }

    Ok(())
}

fn alphabet_table(skip_i_and_o: bool, uppercase: bool) -> Vec<char> {
    let base: u8 = if uppercase { b'A' } else { b'a' };
    let mut chars = Vec::with_capacity(26);
    for offset in 0..26u8 {
        let ch = (base + offset) as char;
        if skip_i_and_o && (ch == 'I' || ch == 'O' || ch == 'i' || ch == 'o') {
            continue;
        }
        chars.push(ch);
    }
    chars
}

fn encode_bijective_alpha(index: u64, alphabet: &[char]) -> Result<String, RehearsalMarkSpecError> {
    let radix = alphabet.len() as u64;
    if radix == 0 {
        return Err(RehearsalMarkSpecError::SequenceOverflow);
    }
    let mut value = index;
    let mut digits = Vec::new();
    loop {
        let rem = (value % radix) as usize;
        digits.push(alphabet[rem]);
        if digits.len() > MAX_SEQUENCE_DIGITS {
            return Err(RehearsalMarkSpecError::SequenceOverflow);
        }
        if value < radix {
            break;
        }
        value = value / radix - 1;
    }
    digits.reverse();
    Ok(digits.into_iter().collect())
}

pub fn format_sequence_label(
    scheme: &RehearsalSequenceScheme,
    seq_index: u32,
    measure_number: u32,
) -> Result<String, RehearsalMarkSpecError> {
    if measure_number == 0 {
        return Err(RehearsalMarkSpecError::InvalidMeasureNumber(measure_number));
    }
    match scheme {
        RehearsalSequenceScheme::Alphabetic {
            start_index,
            step,
            skip_i_and_o,
            uppercase,
        } => {
            if *step == 0 {
                return Err(RehearsalMarkSpecError::InvalidStep(*step));
            }
            let delta = u64::from(seq_index)
                .checked_mul(u64::from(*step))
                .ok_or(RehearsalMarkSpecError::SequenceOverflow)?;
            let idx = u64::from(*start_index)
                .checked_add(delta)
                .ok_or(RehearsalMarkSpecError::SequenceOverflow)?;
            let alphabet = alphabet_table(*skip_i_and_o, *uppercase);
            encode_bijective_alpha(idx, &alphabet)
        }
        RehearsalSequenceScheme::Numeric { start_number, step } => {
            if *step == 0 {
                return Err(RehearsalMarkSpecError::InvalidStep(*step));
            }
            let delta = u64::from(seq_index)
                .checked_mul(u64::from(*step))
                .ok_or(RehearsalMarkSpecError::SequenceOverflow)?;
            let value = u64::from(*start_number)
                .checked_add(delta)
                .ok_or(RehearsalMarkSpecError::SequenceOverflow)?;
            Ok(value.to_string())
        }
        RehearsalSequenceScheme::MeasureNumber { prefix, suffix } => {
            Ok(format!("{}{}{}", prefix, measure_number, suffix))
        }
    }
}

pub fn measure_box_dimensions(
    label: &str,
    style: &RehearsalBoxStyle,
) -> Result<(f64, f64, f64, f64), RehearsalMarkSpecError> {
    let char_count = label.chars().count().max(1) as f64;
    let text_w = char_count * style.char_advance_sp * style.font_scale;
    let text_h = BASE_TEXT_HEIGHT_SP * style.font_scale;
    let border_pad = if matches!(style.shape, RehearsalBoxShape::None) {
        0.0
    } else {
        style.border_width_sp * 2.0
    };
    let raw_w = text_w + style.padding_x_sp * 2.0 + border_pad;
    let raw_h = text_h + style.padding_y_sp * 2.0 + border_pad;

    let (box_w, box_h) = match style.shape {
        RehearsalBoxShape::Circle => {
            let side = raw_w.max(raw_h) * CIRCLE_ASPECT_FACTOR;
            (side.max(style.min_width_sp), side.max(style.min_height_sp))
        }
        RehearsalBoxShape::Oval => (
            (raw_w * OVAL_WIDTH_FACTOR).max(style.min_width_sp),
            raw_h.max(style.min_height_sp),
        ),
        RehearsalBoxShape::Rectangle
        | RehearsalBoxShape::RoundedRectangle
        | RehearsalBoxShape::Underline
        | RehearsalBoxShape::None => (
            raw_w.max(style.min_width_sp),
            raw_h.max(style.min_height_sp),
        ),
    };

    ensure_finite(box_w, "box_width_sp")?;
    ensure_finite(box_h, "box_height_sp")?;
    Ok((box_w, box_h, text_w, text_h))
}

fn validate_systems(
    systems: &[SystemMetrics],
) -> Result<BTreeMap<u32, &SystemMetrics>, RehearsalMarkSpecError> {
    if systems.is_empty() {
        return Err(RehearsalMarkSpecError::EmptyDocument);
    }
    let mut map = BTreeMap::new();
    for sys in systems {
        ensure_finite(sys.staff_top_y_sp, "staff_top_y_sp")?;
        ensure_finite(sys.left_margin_x_sp, "left_margin_x_sp")?;
        ensure_finite(sys.right_margin_x_sp, "right_margin_x_sp")?;
        ensure_finite(
            sys.min_clearance_above_staff_sp,
            "min_clearance_above_staff_sp",
        )?;
        if sys.right_margin_x_sp <= sys.left_margin_x_sp {
            return Err(RehearsalMarkSpecError::InvalidSystemBounds(format!(
                "系统 {} 右边界 {:.2} 必须大于左边界 {:.2}",
                sys.system_index, sys.right_margin_x_sp, sys.left_margin_x_sp
            )));
        }
        if sys.min_clearance_above_staff_sp < 0.0 {
            return Err(RehearsalMarkSpecError::InvalidSystemBounds(format!(
                "系统 {} 谱表上方最小净空 {:.2} 不能为负",
                sys.system_index, sys.min_clearance_above_staff_sp
            )));
        }
        if map.insert(sys.system_index, sys).is_some() {
            return Err(RehearsalMarkSpecError::InvalidSystemBounds(format!(
                "系统索引 {} 重复",
                sys.system_index
            )));
        }
    }
    Ok(map)
}

fn validate_obstacles<'a>(
    obstacles: &'a [LayoutObstacle],
    system_map: &BTreeMap<u32, &SystemMetrics>,
) -> Result<BTreeMap<u32, Vec<&'a LayoutObstacle>>, RehearsalMarkSpecError> {
    let system_count = system_map.len() as u32;
    let mut by_system: BTreeMap<u32, Vec<&LayoutObstacle>> = BTreeMap::new();
    for obs in obstacles {
        if !obs.bounds.is_valid() {
            return Err(RehearsalMarkSpecError::InvalidObstacleBounds(
                obs.obstacle_id.clone(),
            ));
        }
        if !system_map.contains_key(&obs.system_index) {
            return Err(RehearsalMarkSpecError::InvalidSystemIndex {
                system_index: obs.system_index,
                system_count,
            });
        }
        by_system.entry(obs.system_index).or_default().push(obs);
    }
    for list in by_system.values_mut() {
        list.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| a.obstacle_id.cmp(&b.obstacle_id))
        });
    }
    Ok(by_system)
}

fn initial_box_x(
    anchor: &RehearsalMarkAnchor,
    box_w: f64,
    sys: &SystemMetrics,
    clamp: bool,
) -> (f64, f64) {
    let raw_left = match anchor.preferred_alignment {
        RehearsalHorizontalAlignment::BarlineCentered => anchor.barline_x_sp - 0.5 * box_w,
        RehearsalHorizontalAlignment::LeftAlignedToBarline => anchor.barline_x_sp,
        RehearsalHorizontalAlignment::RightAlignedToBarline => anchor.barline_x_sp - box_w,
    };
    if !clamp {
        return (raw_left, 0.0);
    }
    let max_left = (sys.right_margin_x_sp - box_w).max(sys.left_margin_x_sp);
    let clamped_left = raw_left.clamp(sys.left_margin_x_sp, max_left);
    (clamped_left, clamped_left - raw_left)
}

fn resolve_vertical_obstacles(
    base_box: RectSp,
    obstacles: &[&LayoutObstacle],
    config: &RehearsalMarkLayoutConfig,
) -> (RectSp, f64, BTreeSet<String>, bool, f64) {
    let mut current = base_box;
    let mut lift = 0.0;
    let mut touched = BTreeSet::new();
    let pad_x = config.min_horizontal_gap_sp * 0.5;
    let pad_y = config.min_vertical_clearance_sp;

    for _ in 0..config.max_collision_iterations {
        let expanded = current.expanded(pad_x, pad_y);
        let mut target_bottom: Option<f64> = None;
        for obs in obstacles {
            if expanded.intersects(&obs.bounds) {
                touched.insert(obs.obstacle_id.clone());
                let needed_bottom = obs.bounds.top + pad_y;
                target_bottom = Some(match target_bottom {
                    Some(existing) => existing.max(needed_bottom),
                    None => needed_bottom,
                });
            }
        }
        match target_bottom {
            Some(needed_bottom) => {
                let delta = (needed_bottom - current.bottom).max(config.vertical_lift_step_sp);
                current = current.translate(0.0, delta);
                lift += delta;
            }
            None => break,
        }
    }

    let mut residual = 0.0;
    for obs in obstacles {
        let area = current.overlap_area(&obs.bounds);
        if area > EPSILON_SP * EPSILON_SP {
            residual += area;
        }
    }
    let resolved = residual <= EPSILON_SP * EPSILON_SP;
    (current, lift, touched, resolved, residual)
}

fn resolve_horizontal_mark_collisions(
    marks: &mut [PlacedRehearsalMark],
    system_map: &BTreeMap<u32, &SystemMetrics>,
    config: &RehearsalMarkLayoutConfig,
) -> u32 {
    let mut indices_by_system: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (idx, mark) in marks.iter().enumerate() {
        indices_by_system
            .entry(mark.system_index)
            .or_default()
            .push(idx);
    }

    let mut shift_count = 0u32;
    for (sys_idx, mut idxs) in indices_by_system {
        idxs.sort_by(|&a, &b| {
            marks[a]
                .box_bounds
                .left
                .total_cmp(&marks[b].box_bounds.left)
                .then_with(|| marks[a].measure_number.cmp(&marks[b].measure_number))
        });
        let sys_right = system_map.get(&sys_idx).map(|s| s.right_margin_x_sp);
        let mut prev_right: Option<f64> = None;
        for idx in idxs {
            if let Some(limit_left) = prev_right.map(|r| r + config.min_horizontal_gap_sp)
                && marks[idx].box_bounds.left < limit_left - EPSILON_SP
            {
                let dx = limit_left - marks[idx].box_bounds.left;
                let max_dx = match (config.clamp_to_system_margins, sys_right) {
                    (true, Some(right)) => (right - marks[idx].box_bounds.right).max(0.0),
                    _ => dx,
                };
                let applied = dx.min(max_dx);
                if applied > EPSILON_SP {
                    marks[idx].box_bounds = marks[idx].box_bounds.translate(applied, 0.0);
                    marks[idx].horizontal_shift_sp += applied;
                    shift_count += 1;
                }
            }
            prev_right = Some(marks[idx].box_bounds.right);
        }
    }
    shift_count
}

fn apply_cross_system_alignment(
    marks: &mut [PlacedRehearsalMark],
    mode: CrossSystemAlignmentMode,
) -> Option<f64> {
    if marks.is_empty() {
        return None;
    }
    match mode {
        CrossSystemAlignmentMode::LocalTightFit => None,
        CrossSystemAlignmentMode::PerSystemUniformBaseline => {
            let mut system_bottom: BTreeMap<u32, f64> = BTreeMap::new();
            for mark in marks.iter() {
                system_bottom
                    .entry(mark.system_index)
                    .and_modify(|b| {
                        if mark.box_bounds.bottom > *b {
                            *b = mark.box_bounds.bottom;
                        }
                    })
                    .or_insert(mark.box_bounds.bottom);
            }
            for mark in marks.iter_mut() {
                if let Some(&target_bottom) = system_bottom.get(&mark.system_index) {
                    let dy = target_bottom - mark.box_bounds.bottom;
                    if dy > EPSILON_SP {
                        mark.box_bounds = mark.box_bounds.translate(0.0, dy);
                        mark.vertical_lift_sp += dy;
                        mark.baseline_y_sp = mark.box_bounds.bottom;
                    }
                    mark.system_baseline_aligned = true;
                }
            }
            None
        }
        CrossSystemAlignmentMode::GlobalUniformBaseline => {
            let mut max_bottom = f64::NEG_INFINITY;
            for mark in marks.iter() {
                if mark.box_bounds.bottom > max_bottom {
                    max_bottom = mark.box_bounds.bottom;
                }
            }
            for mark in marks.iter_mut() {
                let dy = max_bottom - mark.box_bounds.bottom;
                if dy > EPSILON_SP {
                    mark.box_bounds = mark.box_bounds.translate(0.0, dy);
                    mark.vertical_lift_sp += dy;
                    mark.baseline_y_sp = mark.box_bounds.bottom;
                }
                mark.system_baseline_aligned = true;
            }
            Some(max_bottom)
        }
    }
}

fn count_mark_overlaps(marks: &[PlacedRehearsalMark]) -> u32 {
    let mut overlaps = 0u32;
    for i in 0..marks.len() {
        for j in (i + 1)..marks.len() {
            if marks[i].system_index == marks[j].system_index
                && marks[i].box_bounds.intersects(&marks[j].box_bounds)
            {
                overlaps += 1;
            }
        }
    }
    overlaps
}

pub fn build_rehearsal_mark_layout(
    anchors: &[RehearsalMarkAnchor],
    obstacles: &[LayoutObstacle],
    systems: &[SystemMetrics],
    config: &RehearsalMarkLayoutConfig,
) -> Result<RehearsalMarkLayoutReport, RehearsalMarkSpecError> {
    validate_config(config)?;
    let system_map = validate_systems(systems)?;
    let obstacle_map = validate_obstacles(obstacles, &system_map)?;
    let system_count = system_map.len() as u32;

    let mut seen_ids = BTreeSet::new();
    let mut seen_bars = BTreeSet::new();
    let mut ordered_anchors: Vec<&RehearsalMarkAnchor> = Vec::with_capacity(anchors.len());

    for anchor in anchors {
        if anchor.mark_id.trim().is_empty() {
            return Err(RehearsalMarkSpecError::EmptyMarkId);
        }
        if !seen_ids.insert(anchor.mark_id.clone()) {
            return Err(RehearsalMarkSpecError::DuplicateMarkId(
                anchor.mark_id.clone(),
            ));
        }
        if anchor.measure_number == 0 {
            return Err(RehearsalMarkSpecError::InvalidMeasureNumber(
                anchor.measure_number,
            ));
        }
        if !seen_bars.insert(anchor.measure_number) {
            return Err(RehearsalMarkSpecError::DuplicateMeasureAnchor(
                anchor.measure_number,
            ));
        }
        if !system_map.contains_key(&anchor.system_index) {
            return Err(RehearsalMarkSpecError::InvalidSystemIndex {
                system_index: anchor.system_index,
                system_count,
            });
        }
        ensure_finite(anchor.barline_x_sp, "barline_x_sp")?;
        ensure_finite(anchor.manual_offset_y_sp, "manual_offset_y_sp")?;
        ordered_anchors.push(anchor);
    }

    ordered_anchors.sort_by(|a, b| {
        a.measure_number
            .cmp(&b.measure_number)
            .then_with(|| a.mark_id.cmp(&b.mark_id))
    });

    let mut marks = Vec::with_capacity(ordered_anchors.len());
    let mut total_collisions_detected = 0u32;
    let mut total_collisions_resolved = 0u32;
    let mut total_residual_overlap_sp2 = 0.0;
    let mut auto_seq_index = 0u32;

    for anchor in ordered_anchors {
        let sys = match system_map.get(&anchor.system_index) {
            Some(s) => *s,
            None => {
                return Err(RehearsalMarkSpecError::InvalidSystemIndex {
                    system_index: anchor.system_index,
                    system_count,
                });
            }
        };
        let label = match (&anchor.custom_label, anchor.locked_label) {
            (Some(custom), true) if !custom.trim().is_empty() => custom.clone(),
            (Some(custom), false) if !custom.trim().is_empty() => {
                if config.renumber_on_insert {
                    let generated = format_sequence_label(
                        &config.sequence,
                        auto_seq_index,
                        anchor.measure_number,
                    )?;
                    auto_seq_index = auto_seq_index
                        .checked_add(1)
                        .ok_or(RehearsalMarkSpecError::SequenceOverflow)?;
                    generated
                } else {
                    custom.clone()
                }
            }
            _ => {
                let generated =
                    format_sequence_label(&config.sequence, auto_seq_index, anchor.measure_number)?;
                auto_seq_index = auto_seq_index
                    .checked_add(1)
                    .ok_or(RehearsalMarkSpecError::SequenceOverflow)?;
                generated
            }
        };

        let (box_w, box_h, text_w, text_h) = measure_box_dimensions(&label, &config.box_style)?;
        let (box_left, clamp_shift) =
            initial_box_x(anchor, box_w, sys, config.clamp_to_system_margins);
        let base_bottom =
            sys.staff_top_y_sp + sys.min_clearance_above_staff_sp + anchor.manual_offset_y_sp;
        let base_box = RectSp {
            left: box_left,
            bottom: base_bottom,
            right: box_left + box_w,
            top: base_bottom + box_h,
        };

        let sys_obstacles = obstacle_map
            .get(&anchor.system_index)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let (resolved_box, lift_sp, touched_ids, resolved, residual) =
            resolve_vertical_obstacles(base_box, sys_obstacles, config);

        if !touched_ids.is_empty() {
            total_collisions_detected += touched_ids.len() as u32;
            if resolved {
                total_collisions_resolved += touched_ids.len() as u32;
            }
        }
        total_residual_overlap_sp2 += residual;

        let seq_idx = if anchor.locked_label {
            auto_seq_index
        } else {
            auto_seq_index.saturating_sub(1)
        };

        marks.push(PlacedRehearsalMark {
            mark_id: anchor.mark_id.clone(),
            measure_number: anchor.measure_number,
            system_index: anchor.system_index,
            sequence_index: seq_idx,
            label,
            box_bounds: resolved_box,
            text_width_sp: text_w,
            text_height_sp: text_h,
            baseline_y_sp: resolved_box.bottom,
            vertical_lift_sp: lift_sp,
            horizontal_shift_sp: clamp_shift,
            collision_resolved: resolved,
            residual_overlap_area_sp2: residual,
            colliding_obstacle_ids: touched_ids,
            system_baseline_aligned: false,
        });
    }

    let _horizontal_shifts = resolve_horizontal_mark_collisions(&mut marks, &system_map, config);
    let global_baseline_bottom_y_sp =
        apply_cross_system_alignment(&mut marks, config.system_alignment);

    let mut by_id = BTreeMap::new();
    let mut by_measure = BTreeMap::new();
    let mut system_summaries: BTreeMap<u32, SystemRehearsalSummary> = BTreeMap::new();

    for (idx, mark) in marks.iter().enumerate() {
        by_id.insert(mark.mark_id.clone(), idx);
        by_measure.insert(mark.measure_number, mark.mark_id.clone());
        let entry = system_summaries
            .entry(mark.system_index)
            .or_insert_with(|| SystemRehearsalSummary {
                system_index: mark.system_index,
                mark_count: 0,
                unified_top_y_sp: mark.box_bounds.top,
                unified_bottom_y_sp: mark.box_bounds.bottom,
                max_lift_sp: 0.0,
                max_residual_overlap_sp2: 0.0,
                mark_ids: Vec::new(),
            });
        entry.mark_count += 1;
        entry.unified_top_y_sp = entry.unified_top_y_sp.max(mark.box_bounds.top);
        entry.unified_bottom_y_sp = entry.unified_bottom_y_sp.min(mark.box_bounds.bottom);
        entry.max_lift_sp = entry.max_lift_sp.max(mark.vertical_lift_sp);
        entry.max_residual_overlap_sp2 = entry
            .max_residual_overlap_sp2
            .max(mark.residual_overlap_area_sp2);
        entry.mark_ids.push(mark.mark_id.clone());
    }

    let total_mark_overlaps = count_mark_overlaps(&marks);

    Ok(RehearsalMarkLayoutReport {
        marks,
        by_id,
        by_measure,
        system_summaries,
        global_baseline_bottom_y_sp,
        total_collisions_detected,
        total_collisions_resolved,
        total_residual_overlap_sp2,
        total_mark_overlaps,
    })
}

pub fn insert_anchor_and_renumber(
    anchors: &[RehearsalMarkAnchor],
    new_anchor: RehearsalMarkAnchor,
    obstacles: &[LayoutObstacle],
    systems: &[SystemMetrics],
    config: &RehearsalMarkLayoutConfig,
) -> Result<RehearsalMarkLayoutReport, RehearsalMarkSpecError> {
    let mut updated = anchors.to_vec();
    updated.push(new_anchor);
    build_rehearsal_mark_layout(&updated, obstacles, systems, config)
}

pub fn remove_anchor_and_renumber(
    anchors: &[RehearsalMarkAnchor],
    mark_id: &str,
    obstacles: &[LayoutObstacle],
    systems: &[SystemMetrics],
    config: &RehearsalMarkLayoutConfig,
) -> Result<RehearsalMarkLayoutReport, RehearsalMarkSpecError> {
    let original_len = anchors.len();
    let updated: Vec<RehearsalMarkAnchor> = anchors
        .iter()
        .filter(|a| a.mark_id != mark_id)
        .cloned()
        .collect();
    if updated.len() == original_len {
        return Err(RehearsalMarkSpecError::MarkNotFound(mark_id.to_string()));
    }
    build_rehearsal_mark_layout(&updated, obstacles, systems, config)
}

pub fn verify_layout_invariants(
    report: &RehearsalMarkLayoutReport,
    systems: &[SystemMetrics],
    config: &RehearsalMarkLayoutConfig,
) -> Result<(), RehearsalMarkSpecError> {
    let system_map = validate_systems(systems)?;
    if report.total_mark_overlaps > 0 {
        return Err(RehearsalMarkSpecError::InvariantViolation(format!(
            "存在 {} 处排练记号外框重叠",
            report.total_mark_overlaps
        )));
    }

    for mark in &report.marks {
        if !mark.box_bounds.is_valid() {
            return Err(RehearsalMarkSpecError::InvariantViolation(format!(
                "排练记号 {} 的包围盒非法",
                mark.mark_id
            )));
        }
        if let Some(sys) = system_map.get(&mark.system_index)
            && config.clamp_to_system_margins
            && (mark.box_bounds.left < sys.left_margin_x_sp - EPSILON_SP
                || mark.box_bounds.right > sys.right_margin_x_sp + EPSILON_SP)
        {
            return Err(RehearsalMarkSpecError::InvariantViolation(format!(
                "排练记号 {} 超出系统 {} 页边距",
                mark.mark_id, mark.system_index
            )));
        }
    }

    match config.system_alignment {
        CrossSystemAlignmentMode::PerSystemUniformBaseline => {
            for (sys_idx, summary) in &report.system_summaries {
                let mut baseline: Option<f64> = None;
                for id in &summary.mark_ids {
                    if let Some(&idx) = report.by_id.get(id) {
                        let y = report.marks[idx].box_bounds.bottom;
                        match baseline {
                            Some(b) if (y - b).abs() > EPSILON_SP => {
                                return Err(RehearsalMarkSpecError::InvariantViolation(format!(
                                    "系统 {} 内排练记号 {} 未对齐统一基线",
                                    sys_idx, id
                                )));
                            }
                            None => baseline = Some(y),
                            _ => {}
                        }
                    }
                }
            }
        }
        CrossSystemAlignmentMode::GlobalUniformBaseline => {
            if let Some(global_b) = report.global_baseline_bottom_y_sp {
                for mark in &report.marks {
                    if (mark.box_bounds.bottom - global_b).abs() > EPSILON_SP {
                        return Err(RehearsalMarkSpecError::InvariantViolation(format!(
                            "排练记号 {} 未对齐全局统一基线",
                            mark.mark_id
                        )));
                    }
                }
            }
        }
        CrossSystemAlignmentMode::LocalTightFit => {}
    }

    Ok(())
}

#[cfg(test)]
mod tests;
