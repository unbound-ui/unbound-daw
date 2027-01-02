use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeamLayoutError {
    InvalidConfig { reason: String },
    InsufficientNotes { count: usize },
    InvalidNoteOrder { index: usize },
    InvalidBeamLevel { index: usize, level: u8 },
    InvalidStaffIndex { index: usize, staff: u8 },
    InvalidMetricValue { field: &'static str },
    EmptyBeatGrouping,
    DuplicateGroupId { group_id: u64 },
}

impl fmt::Display for BeamLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { reason } => write!(f, "符杠排版配置无效：{}", reason),
            Self::InsufficientNotes { count } => {
                write!(f, "符杠分组至少需要 2 个音符，当前为 {}", count)
            }
            Self::InvalidNoteOrder { index } => {
                write!(f, "音符序列在索引 {} 处时间或横坐标未严格递增", index)
            }
            Self::InvalidBeamLevel { index, level } => {
                write!(
                    f,
                    "音符索引 {} 的符杠层级 {} 超出有效范围 1..=4",
                    index, level
                )
            }
            Self::InvalidStaffIndex { index, staff } => {
                write!(
                    f,
                    "音符索引 {} 的谱表索引 {} 超出有效范围 0..=1",
                    index, staff
                )
            }
            Self::InvalidMetricValue { field } => {
                write!(f, "数值字段 {} 不是有限值或超出允许范围", field)
            }
            Self::EmptyBeatGrouping => write!(f, "拍组细分配置不能为空"),
            Self::DuplicateGroupId { group_id } => {
                write!(f, "存在重复的符杠分组编号：{}", group_id)
            }
        }
    }
}

impl std::error::Error for BeamLayoutError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossStaffMode {
    SingleUpper,
    SingleLower,
    CrossStaffKneed,
    CrossStaffAllAbove,
    CrossStaffAllBelow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamletSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamSubdivisionRule {
    BreakAtBeatGroup,
    KeepContinuous,
    SubdivideAtQuarter,
    SubdivideAtDottedQuarter,
    SubdivideAtEighth,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamLayoutConfig {
    pub sp_to_mm: f64,
    pub primary_thickness_sp: f64,
    pub secondary_stride_sp: f64,
    pub min_stem_sp: f64,
    pub max_stem_sp: f64,
    pub max_slope: f64,
    pub staff_distance_sp: f64,
    pub beamlet_length_sp: f64,
    pub kneed_corridor_margin_sp: f64,
    pub flatten_on_direction_reversal: bool,
    pub subdivision_rule: BeamSubdivisionRule,
}

impl Default for BeamLayoutConfig {
    fn default() -> Self {
        Self {
            sp_to_mm: 1.75,
            primary_thickness_sp: 0.50,
            secondary_stride_sp: 0.75,
            min_stem_sp: 2.50,
            max_stem_sp: 5.50,
            max_slope: 0.25,
            staff_distance_sp: 12.0,
            beamlet_length_sp: 1.10,
            kneed_corridor_margin_sp: 1.25,
            flatten_on_direction_reversal: true,
            subdivision_rule: BeamSubdivisionRule::BreakAtBeatGroup,
        }
    }
}

impl BeamLayoutConfig {
    pub fn validate(&self) -> Result<(), BeamLayoutError> {
        if !self.sp_to_mm.is_finite() || self.sp_to_mm <= 0.0 || self.sp_to_mm > 10.0 {
            return Err(BeamLayoutError::InvalidConfig {
                reason: "线距毫米换算系数必须位于 (0, 10]".to_string(),
            });
        }
        if !self.primary_thickness_sp.is_finite()
            || self.primary_thickness_sp <= 0.0
            || self.primary_thickness_sp > 2.0
        {
            return Err(BeamLayoutError::InvalidConfig {
                reason: "主符杠厚度必须位于 (0, 2] sp".to_string(),
            });
        }
        if !self.secondary_stride_sp.is_finite()
            || self.secondary_stride_sp < self.primary_thickness_sp
            || self.secondary_stride_sp > 3.0
        {
            return Err(BeamLayoutError::InvalidConfig {
                reason: "次符杠步进间距必须不小于主符杠厚度且不超过 3 sp".to_string(),
            });
        }
        if !self.min_stem_sp.is_finite() || self.min_stem_sp < 1.5 || self.min_stem_sp > 6.0 {
            return Err(BeamLayoutError::InvalidConfig {
                reason: "最短符杆长度必须位于 [1.5, 6.0] sp".to_string(),
            });
        }
        if !self.max_stem_sp.is_finite() || self.max_stem_sp < self.min_stem_sp {
            return Err(BeamLayoutError::InvalidConfig {
                reason: "最长符杆长度不得小于最短符杆长度".to_string(),
            });
        }
        if !self.max_slope.is_finite() || self.max_slope <= 0.0 || self.max_slope > 0.5 {
            return Err(BeamLayoutError::InvalidConfig {
                reason: "最大符杠斜率必须位于 (0, 0.5]".to_string(),
            });
        }
        if !self.staff_distance_sp.is_finite()
            || self.staff_distance_sp < 6.0
            || self.staff_distance_sp > 30.0
        {
            return Err(BeamLayoutError::InvalidConfig {
                reason: "跨谱表中心距必须位于 [6, 30] sp".to_string(),
            });
        }
        if !self.beamlet_length_sp.is_finite()
            || self.beamlet_length_sp <= 0.2
            || self.beamlet_length_sp > 3.0
        {
            return Err(BeamLayoutError::InvalidConfig {
                reason: "短符尾钩长度必须位于 (0.2, 3.0] sp".to_string(),
            });
        }
        if !self.kneed_corridor_margin_sp.is_finite()
            || self.kneed_corridor_margin_sp < 0.0
            || self.kneed_corridor_margin_sp > 4.0
        {
            return Err(BeamLayoutError::InvalidConfig {
                reason: "折膝走廊边距必须位于 [0, 4] sp".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignatureMeter {
    pub numerator: u8,
    pub denominator: u8,
    pub ppq: u32,
}

impl TimeSignatureMeter {
    pub fn subdivision_period_ticks(
        &self,
        rule: BeamSubdivisionRule,
    ) -> Result<u32, BeamLayoutError> {
        if self.numerator == 0 || self.denominator == 0 || self.ppq == 0 {
            return Err(BeamLayoutError::EmptyBeatGrouping);
        }
        let period = match rule {
            BeamSubdivisionRule::KeepContinuous => u32::MAX,
            BeamSubdivisionRule::SubdivideAtQuarter => self.ppq,
            BeamSubdivisionRule::SubdivideAtDottedQuarter => self.ppq.saturating_mul(3) / 2,
            BeamSubdivisionRule::SubdivideAtEighth => self.ppq / 2,
            BeamSubdivisionRule::BreakAtBeatGroup => {
                if self.denominator == 8 && self.numerator.is_multiple_of(3) {
                    self.ppq.saturating_mul(3) / 2
                } else if self.denominator == 4 {
                    self.ppq
                } else if self.denominator == 2 {
                    self.ppq.saturating_mul(2)
                } else {
                    self.ppq.saturating_mul(4) / u32::from(self.denominator)
                }
            }
        };
        if period == 0 {
            return Err(BeamLayoutError::EmptyBeatGrouping);
        }
        Ok(period)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamNotePoint {
    pub note_id: u64,
    pub tick_offset: u32,
    pub x_sp: f64,
    pub staff_local_y_sp: f64,
    pub staff_index: u8,
    pub beam_level: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamGroupInput {
    pub group_id: u64,
    pub meter: TimeSignatureMeter,
    pub notes: Vec<BeamNotePoint>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StemGeometry {
    pub note_id: u64,
    pub staff_index: u8,
    pub x_sp: f64,
    pub notehead_y_sp: f64,
    pub beam_attach_y_sp: f64,
    pub direction: StemDirection,
    pub length_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamSegment {
    pub level: u8,
    pub start_note_index: usize,
    pub end_note_index: usize,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub start_y_sp: f64,
    pub end_y_sp: f64,
    pub thickness_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beamlet {
    pub level: u8,
    pub note_index: usize,
    pub anchor_x_sp: f64,
    pub end_x_sp: f64,
    pub anchor_y_sp: f64,
    pub end_y_sp: f64,
    pub side: BeamletSide,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamLayoutMetrics {
    pub raw_slope: f64,
    pub clamped_slope: f64,
    pub was_clamped: bool,
    pub was_flattened: bool,
    pub min_stem_length_sp: f64,
    pub max_stem_length_sp: f64,
    pub cross_staff_span_sp: f64,
    pub beam_corridor_clearance_sp: f64,
    pub segment_count: usize,
    pub beamlet_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamLayoutPlan {
    pub group_id: u64,
    pub cross_staff_mode: CrossStaffMode,
    pub primary_intercept_sp: f64,
    pub primary_slope: f64,
    pub stems: Vec<StemGeometry>,
    pub segments: Vec<BeamSegment>,
    pub beamlets: Vec<Beamlet>,
    pub staff_distribution: BTreeMap<u8, usize>,
    pub subdivision_break_ticks: BTreeSet<u32>,
    pub metrics: BeamLayoutMetrics,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreBeamPlanSummary {
    pub plans: BTreeMap<u64, BeamLayoutPlan>,
    pub total_groups: usize,
    pub cross_staff_groups: usize,
    pub kneed_groups: usize,
    pub clamped_groups: usize,
    pub total_segments: usize,
    pub total_beamlets: usize,
    pub max_abs_slope: f64,
}

fn note_global_y_sp(note: &BeamNotePoint, staff_distance_sp: f64) -> f64 {
    if note.staff_index == 0 {
        note.staff_local_y_sp
    } else {
        note.staff_local_y_sp - staff_distance_sp
    }
}

fn validate_group_input(input: &BeamGroupInput) -> Result<(), BeamLayoutError> {
    if input.notes.len() < 2 {
        return Err(BeamLayoutError::InsufficientNotes {
            count: input.notes.len(),
        });
    }
    for (idx, note) in input.notes.iter().enumerate() {
        if !note.x_sp.is_finite() {
            return Err(BeamLayoutError::InvalidMetricValue { field: "x_sp" });
        }
        if !note.staff_local_y_sp.is_finite() {
            return Err(BeamLayoutError::InvalidMetricValue {
                field: "staff_local_y_sp",
            });
        }
        if note.staff_index > 1 {
            return Err(BeamLayoutError::InvalidStaffIndex {
                index: idx,
                staff: note.staff_index,
            });
        }
        if note.beam_level == 0 || note.beam_level > 4 {
            return Err(BeamLayoutError::InvalidBeamLevel {
                index: idx,
                level: note.beam_level,
            });
        }
        if idx > 0 {
            let prev = &input.notes[idx - 1];
            if note.tick_offset <= prev.tick_offset || note.x_sp <= prev.x_sp {
                return Err(BeamLayoutError::InvalidNoteOrder { index: idx });
            }
        }
    }
    Ok(())
}

fn classify_cross_staff_mode(
    notes: &[BeamNotePoint],
    global_ys: &[f64],
    staff_distance_sp: f64,
) -> CrossStaffMode {
    let has_upper = notes.iter().any(|n| n.staff_index == 0);
    let has_lower = notes.iter().any(|n| n.staff_index == 1);
    match (has_upper, has_lower) {
        (true, false) => CrossStaffMode::SingleUpper,
        (false, true) => CrossStaffMode::SingleLower,
        (true, true) => {
            let corridor_mid = -staff_distance_sp * 0.5;
            let avg_y = global_ys.iter().copied().sum::<f64>() / global_ys.len() as f64;
            let has_above_mid = global_ys.iter().any(|&y| y >= corridor_mid);
            let has_below_mid = global_ys.iter().any(|&y| y < corridor_mid);
            if has_above_mid && has_below_mid {
                CrossStaffMode::CrossStaffKneed
            } else if avg_y >= corridor_mid {
                CrossStaffMode::CrossStaffAllAbove
            } else {
                CrossStaffMode::CrossStaffAllBelow
            }
        }
        (false, false) => CrossStaffMode::SingleUpper,
    }
}

fn detect_flat_contour(global_ys: &[f64]) -> bool {
    if global_ys.len() < 2 {
        return true;
    }
    let first = global_ys[0];
    if global_ys.iter().all(|&y| (y - first).abs() < 1e-6) {
        return true;
    }
    if global_ys.len() >= 3 {
        let mut saw_up = false;
        let mut saw_down = false;
        for pair in global_ys.windows(2) {
            let delta = pair[1] - pair[0];
            if delta > 1e-6 {
                saw_up = true;
            } else if delta < -1e-6 {
                saw_down = true;
            }
        }
        if saw_up && saw_down {
            return true;
        }
    }
    false
}

fn fit_least_squares_slope(xs: &[f64], ys: &[f64]) -> f64 {
    let n = xs.len() as f64;
    let mean_x = xs.iter().copied().sum::<f64>() / n;
    let mean_y = ys.iter().copied().sum::<f64>() / n;
    let mut num = 0.0;
    let mut den = 0.0;
    for (&x, &y) in xs.iter().zip(ys.iter()) {
        let dx = x - mean_x;
        num += dx * (y - mean_y);
        den += dx * dx;
    }
    if den.abs() < 1e-9 { 0.0 } else { num / den }
}

fn resolve_primary_beam_line(
    xs: &[f64],
    global_ys: &[f64],
    mode: CrossStaffMode,
    slope: f64,
    config: &BeamLayoutConfig,
) -> f64 {
    let x0 = xs[0];
    match mode {
        CrossStaffMode::CrossStaffKneed => {
            let upper_bottom = -2.0;
            let lower_top = -config.staff_distance_sp + 2.0;
            let corridor_low = lower_top + config.kneed_corridor_margin_sp;
            let corridor_high = upper_bottom - config.kneed_corridor_margin_sp;
            let mid = (upper_bottom + lower_top) * 0.5;
            let target = mid.clamp(
                corridor_low.min(corridor_high),
                corridor_low.max(corridor_high),
            );
            target - slope * x0
        }
        CrossStaffMode::SingleUpper | CrossStaffMode::CrossStaffAllAbove => {
            let avg_offset = global_ys.iter().copied().sum::<f64>() / global_ys.len() as f64;
            let stems_up = avg_offset <= 0.0;
            if stems_up {
                let mut intercept = f64::NEG_INFINITY;
                for (&x, &y) in xs.iter().zip(global_ys.iter()) {
                    let needed = y + config.min_stem_sp - slope * x;
                    if needed > intercept {
                        intercept = needed;
                    }
                }
                intercept
            } else {
                let mut intercept = f64::INFINITY;
                for (&x, &y) in xs.iter().zip(global_ys.iter()) {
                    let needed = y - config.min_stem_sp - slope * x;
                    if needed < intercept {
                        intercept = needed;
                    }
                }
                intercept
            }
        }
        CrossStaffMode::SingleLower | CrossStaffMode::CrossStaffAllBelow => {
            let lower_mid = -config.staff_distance_sp;
            let avg_offset =
                global_ys.iter().copied().sum::<f64>() / global_ys.len() as f64 - lower_mid;
            let stems_up = avg_offset <= 0.0;
            if stems_up {
                let mut intercept = f64::NEG_INFINITY;
                for (&x, &y) in xs.iter().zip(global_ys.iter()) {
                    let needed = y + config.min_stem_sp - slope * x;
                    if needed > intercept {
                        intercept = needed;
                    }
                }
                intercept
            } else {
                let mut intercept = f64::INFINITY;
                for (&x, &y) in xs.iter().zip(global_ys.iter()) {
                    let needed = y - config.min_stem_sp - slope * x;
                    if needed < intercept {
                        intercept = needed;
                    }
                }
                intercept
            }
        }
    }
}

fn should_break_subdivision(prev_tick: u32, curr_tick: u32, period_ticks: u32, level: u8) -> bool {
    if level <= 1 || period_ticks == u32::MAX {
        return false;
    }
    (prev_tick / period_ticks) != (curr_tick / period_ticks)
}

fn build_subdivision_geometry(
    notes: &[BeamNotePoint],
    stems: &[StemGeometry],
    slope: f64,
    intercept: f64,
    period_ticks: u32,
    config: &BeamLayoutConfig,
) -> (Vec<BeamSegment>, Vec<Beamlet>, BTreeSet<u32>) {
    let mut segments = Vec::new();
    let mut beamlets = Vec::new();
    let mut break_ticks = BTreeSet::new();

    let max_level = notes.iter().map(|n| n.beam_level).max().unwrap_or(1);

    for level in 1..=max_level {
        let level_offset = f64::from(level - 1) * config.secondary_stride_sp;
        let mut idx = 0usize;
        while idx < notes.len() {
            if notes[idx].beam_level < level {
                idx += 1;
                continue;
            }
            let start = idx;
            while idx + 1 < notes.len() && notes[idx + 1].beam_level >= level {
                if should_break_subdivision(
                    notes[idx].tick_offset,
                    notes[idx + 1].tick_offset,
                    period_ticks,
                    level,
                ) {
                    break_ticks.insert(notes[idx + 1].tick_offset);
                    break;
                }
                idx += 1;
            }
            let end = idx;

            if end > start {
                let sign = match stems[start].direction {
                    StemDirection::Up => -1.0,
                    StemDirection::Down => 1.0,
                };
                let sx = notes[start].x_sp;
                let ex = notes[end].x_sp;
                let sy = slope * sx + intercept + sign * level_offset;
                let ey = slope * ex + intercept + sign * level_offset;
                segments.push(BeamSegment {
                    level,
                    start_note_index: start,
                    end_note_index: end,
                    start_x_sp: sx,
                    end_x_sp: ex,
                    start_y_sp: sy,
                    end_y_sp: ey,
                    thickness_sp: config.primary_thickness_sp,
                });
            } else if level > 1 {
                let side = if start == 0 {
                    BeamletSide::Right
                } else if start == notes.len() - 1 {
                    BeamletSide::Left
                } else {
                    let prev_break = should_break_subdivision(
                        notes[start - 1].tick_offset,
                        notes[start].tick_offset,
                        period_ticks,
                        level,
                    );
                    if prev_break {
                        BeamletSide::Right
                    } else {
                        BeamletSide::Left
                    }
                };
                let sign = match stems[start].direction {
                    StemDirection::Up => -1.0,
                    StemDirection::Down => 1.0,
                };
                let ax = notes[start].x_sp;
                let ex = match side {
                    BeamletSide::Right => ax + config.beamlet_length_sp,
                    BeamletSide::Left => ax - config.beamlet_length_sp,
                };
                let ay = slope * ax + intercept + sign * level_offset;
                let ey = slope * ex + intercept + sign * level_offset;
                beamlets.push(Beamlet {
                    level,
                    note_index: start,
                    anchor_x_sp: ax,
                    end_x_sp: ex,
                    anchor_y_sp: ay,
                    end_y_sp: ey,
                    side,
                });
            }
            idx += 1;
        }
    }

    (segments, beamlets, break_ticks)
}

pub fn plan_cross_staff_beam_layout(
    input: &BeamGroupInput,
    config: &BeamLayoutConfig,
) -> Result<BeamLayoutPlan, BeamLayoutError> {
    config.validate()?;
    validate_group_input(input)?;
    let period_ticks = input
        .meter
        .subdivision_period_ticks(config.subdivision_rule)?;

    let xs: Vec<f64> = input.notes.iter().map(|n| n.x_sp).collect();
    let global_ys: Vec<f64> = input
        .notes
        .iter()
        .map(|n| note_global_y_sp(n, config.staff_distance_sp))
        .collect();

    let mode = classify_cross_staff_mode(&input.notes, &global_ys, config.staff_distance_sp);
    let raw_slope = fit_least_squares_slope(&xs, &global_ys);
    let was_flattened = config.flatten_on_direction_reversal && detect_flat_contour(&global_ys);
    let effective_slope = if was_flattened { 0.0 } else { raw_slope };
    let clamped_slope = effective_slope.clamp(-config.max_slope, config.max_slope);
    let was_clamped = (clamped_slope - effective_slope).abs() > 1e-9;

    let intercept = resolve_primary_beam_line(&xs, &global_ys, mode, clamped_slope, config);

    let mut stems = Vec::with_capacity(input.notes.len());
    let mut staff_distribution = BTreeMap::new();
    let mut min_stem = f64::INFINITY;
    let mut max_stem = 0.0f64;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for (note, &gy) in input.notes.iter().zip(global_ys.iter()) {
        let beam_y = clamped_slope * note.x_sp + intercept;
        let direction = if beam_y >= gy {
            StemDirection::Up
        } else {
            StemDirection::Down
        };
        let length_sp = (beam_y - gy).abs();
        if length_sp < min_stem {
            min_stem = length_sp;
        }
        if length_sp > max_stem {
            max_stem = length_sp;
        }
        if gy < min_y {
            min_y = gy;
        }
        if gy > max_y {
            max_y = gy;
        }
        *staff_distribution.entry(note.staff_index).or_insert(0) += 1;
        stems.push(StemGeometry {
            note_id: note.note_id,
            staff_index: note.staff_index,
            x_sp: note.x_sp,
            notehead_y_sp: gy,
            beam_attach_y_sp: beam_y,
            direction,
            length_sp,
        });
    }

    let (segments, beamlets, subdivision_break_ticks) = build_subdivision_geometry(
        &input.notes,
        &stems,
        clamped_slope,
        intercept,
        period_ticks,
        config,
    );

    let upper_bottom = -2.0;
    let lower_top = -config.staff_distance_sp + 2.0;
    let mid_x = (xs[0] + xs[xs.len() - 1]) * 0.5;
    let mid_beam_y = clamped_slope * mid_x + intercept;
    let clearance = if mode == CrossStaffMode::CrossStaffKneed {
        (upper_bottom - mid_beam_y)
            .min(mid_beam_y - lower_top)
            .max(0.0)
    } else {
        0.0
    };

    let metrics = BeamLayoutMetrics {
        raw_slope,
        clamped_slope,
        was_clamped,
        was_flattened,
        min_stem_length_sp: min_stem,
        max_stem_length_sp: max_stem,
        cross_staff_span_sp: (max_y - min_y).max(0.0),
        beam_corridor_clearance_sp: clearance,
        segment_count: segments.len(),
        beamlet_count: beamlets.len(),
    };

    Ok(BeamLayoutPlan {
        group_id: input.group_id,
        cross_staff_mode: mode,
        primary_intercept_sp: intercept,
        primary_slope: clamped_slope,
        stems,
        segments,
        beamlets,
        staff_distribution,
        subdivision_break_ticks,
        metrics,
    })
}

pub fn plan_score_beam_groups(
    groups: &[BeamGroupInput],
    config: &BeamLayoutConfig,
) -> Result<ScoreBeamPlanSummary, BeamLayoutError> {
    config.validate()?;
    let mut plans = BTreeMap::new();
    let mut cross_staff_groups = 0usize;
    let mut kneed_groups = 0usize;
    let mut clamped_groups = 0usize;
    let mut total_segments = 0usize;
    let mut total_beamlets = 0usize;
    let mut max_abs_slope = 0.0f64;

    for group in groups {
        if plans.contains_key(&group.group_id) {
            return Err(BeamLayoutError::DuplicateGroupId {
                group_id: group.group_id,
            });
        }
        let plan = plan_cross_staff_beam_layout(group, config)?;
        if plan.staff_distribution.len() > 1 {
            cross_staff_groups += 1;
        }
        if plan.cross_staff_mode == CrossStaffMode::CrossStaffKneed {
            kneed_groups += 1;
        }
        if plan.metrics.was_clamped {
            clamped_groups += 1;
        }
        total_segments += plan.metrics.segment_count;
        total_beamlets += plan.metrics.beamlet_count;
        let abs_slope = plan.primary_slope.abs();
        if abs_slope > max_abs_slope {
            max_abs_slope = abs_slope;
        }
        plans.insert(group.group_id, plan);
    }

    let total_groups = plans.len();
    Ok(ScoreBeamPlanSummary {
        plans,
        total_groups,
        cross_staff_groups,
        kneed_groups,
        clamped_groups,
        total_segments,
        total_beamlets,
        max_abs_slope,
    })
}

#[cfg(test)]
mod tests;
