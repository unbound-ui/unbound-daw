use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum BeamSpecError {
    InvalidConfig {
        field: &'static str,
        detail: String,
    },
    EmptyNoteGroup,
    InsufficientNotes {
        actual: usize,
        required: usize,
    },
    DuplicateNoteId {
        note_id: u32,
    },
    InvalidBeamLevel {
        note_id: u32,
        level: u8,
    },
    NonFiniteCoordinate {
        note_id: u32,
        field: &'static str,
    },
    NonMonotonicX {
        prev_id: u32,
        next_id: u32,
        prev_x: f64,
        next_x: f64,
    },
    NonMonotonicBeat {
        prev_id: u32,
        next_id: u32,
        prev_beat: f64,
        next_beat: f64,
    },
    InvalidFeatherParam {
        field: &'static str,
        detail: String,
    },
    FeatherAngleExceeded {
        actual_deg: f64,
        max_deg: f64,
    },
    CrossStaffSingleSideOnly {
        side: &'static str,
    },
    CrossStaffInsufficientSpace {
        available_sp: f64,
        required_sp: f64,
    },
}

impl fmt::Display for BeamSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field, detail } => {
                write!(f, "符梁排版配置无效（{field}）：{detail}")
            }
            Self::EmptyNoteGroup => write!(f, "音符组为空，无法计算连符尾梁布局"),
            Self::InsufficientNotes { actual, required } => {
                write!(f, "音符数量不足：当前 {actual} 个，至少需要 {required} 个")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "音符编号重复：{note_id}")
            }
            Self::InvalidBeamLevel { note_id, level } => {
                write!(
                    f,
                    "音符 {note_id} 的符梁层级 {level} 非法，合法范围为 1 至 5"
                )
            }
            Self::NonFiniteCoordinate { note_id, field } => {
                write!(f, "音符 {note_id} 的坐标字段 {field} 包含非有限数值")
            }
            Self::NonMonotonicX {
                prev_id,
                next_id,
                prev_x,
                next_x,
            } => {
                write!(
                    f,
                    "音符水平坐标未严格递增：音符 {prev_id}({prev_x:.3}) -> 音符 {next_id}({next_x:.3})"
                )
            }
            Self::NonMonotonicBeat {
                prev_id,
                next_id,
                prev_beat,
                next_beat,
            } => {
                write!(
                    f,
                    "音符拍位偏移未严格递增：音符 {prev_id}({prev_beat:.3}) -> 音符 {next_id}({next_beat:.3})"
                )
            }
            Self::InvalidFeatherParam { field, detail } => {
                write!(f, "羽状符梁参数无效（{field}）：{detail}")
            }
            Self::FeatherAngleExceeded {
                actual_deg,
                max_deg,
            } => {
                write!(
                    f,
                    "羽状符梁张角超出上限：当前 {actual_deg:.2} 度，上限 {max_deg:.2} 度"
                )
            }
            Self::CrossStaffSingleSideOnly { side } => {
                write!(
                    f,
                    "跨谱表符梁必须同时包含上下谱表音符，当前仅包含{side}谱表"
                )
            }
            Self::CrossStaffInsufficientSpace {
                available_sp,
                required_sp,
            } => {
                write!(
                    f,
                    "跨谱表间距不足：可用 {available_sp:.2} sp，满足最小符干长度至少需要 {required_sp:.2} sp"
                )
            }
        }
    }
}

impl Error for BeamSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StaffSide {
    Upper,
    Lower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeamContour {
    Ascending,
    Descending,
    Flat,
    Concave,
    Convex,
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeamletDirection {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeatherDirection {
    Accelerando,
    Ritardando,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeatherCurve {
    Power,
    Exponential,
    Smoothstep,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteBeamAnchor {
    pub note_id: u32,
    pub x_sp: f64,
    pub staff_pos_sp: f64,
    pub staff_side: StaffSide,
    pub beam_level: u8,
    pub beat_offset_q: f64,
    pub beat_group_index: u32,
    pub sub_group_index: u32,
}

impl NoteBeamAnchor {
    pub fn single_staff(
        note_id: u32,
        x_sp: f64,
        staff_pos_sp: f64,
        beam_level: u8,
        beat_offset_q: f64,
        beat_group_index: u32,
        sub_group_index: u32,
    ) -> Self {
        Self {
            note_id,
            x_sp,
            staff_pos_sp,
            staff_side: StaffSide::Upper,
            beam_level,
            beat_offset_q,
            beat_group_index,
            sub_group_index,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamEngravingConfig {
    pub beam_thickness_sp: f64,
    pub beam_gap_sp: f64,
    pub staff_height_sp: f64,
    pub min_stem_length_sp: f64,
    pub normal_stem_length_sp: f64,
    pub max_slope_ratio: f64,
    pub max_vertical_delta_two_notes_sp: f64,
    pub max_vertical_delta_multi_notes_sp: f64,
    pub slope_quantization_step_sp: f64,
    pub beamlet_length_sp: f64,
    pub beamlet_min_gap_sp: f64,
    pub cross_staff_gap_sp: f64,
    pub flat_outer_threshold_sp: f64,
    pub concave_flat_threshold_sp: f64,
    pub min_feathered_notes: usize,
    pub max_feathered_angle_deg: f64,
}

impl Default for BeamEngravingConfig {
    fn default() -> Self {
        Self {
            beam_thickness_sp: 0.50,
            beam_gap_sp: 0.25,
            staff_height_sp: 4.0,
            min_stem_length_sp: 2.5,
            normal_stem_length_sp: 3.5,
            max_slope_ratio: 0.25,
            max_vertical_delta_two_notes_sp: 1.0,
            max_vertical_delta_multi_notes_sp: 1.5,
            slope_quantization_step_sp: 0.25,
            beamlet_length_sp: 1.0,
            beamlet_min_gap_sp: 0.35,
            cross_staff_gap_sp: 7.0,
            flat_outer_threshold_sp: 0.05,
            concave_flat_threshold_sp: 0.10,
            min_feathered_notes: 3,
            max_feathered_angle_deg: 22.0,
        }
    }
}

impl BeamEngravingConfig {
    pub fn beam_pitch_sp(&self) -> f64 {
        self.beam_thickness_sp + self.beam_gap_sp
    }

    pub fn stack_height_sp(&self, max_level: u8) -> f64 {
        if max_level <= 1 {
            self.beam_thickness_sp
        } else {
            self.beam_thickness_sp + f64::from(max_level - 1) * self.beam_pitch_sp()
        }
    }

    pub fn validate(&self) -> Result<(), BeamSpecError> {
        check_positive("beam_thickness_sp", self.beam_thickness_sp)?;
        check_positive("beam_gap_sp", self.beam_gap_sp)?;
        check_positive("staff_height_sp", self.staff_height_sp)?;
        check_positive("min_stem_length_sp", self.min_stem_length_sp)?;
        check_positive("normal_stem_length_sp", self.normal_stem_length_sp)?;
        if self.normal_stem_length_sp < self.min_stem_length_sp {
            return Err(BeamSpecError::InvalidConfig {
                field: "normal_stem_length_sp",
                detail: String::from("标准符干长度不得小于最小符干长度"),
            });
        }
        if !self.max_slope_ratio.is_finite()
            || self.max_slope_ratio <= 0.0
            || self.max_slope_ratio > 0.75
        {
            return Err(BeamSpecError::InvalidConfig {
                field: "max_slope_ratio",
                detail: String::from("最大斜率比值必须在 (0, 0.75] 范围内"),
            });
        }
        check_positive(
            "max_vertical_delta_two_notes_sp",
            self.max_vertical_delta_two_notes_sp,
        )?;
        check_positive(
            "max_vertical_delta_multi_notes_sp",
            self.max_vertical_delta_multi_notes_sp,
        )?;
        check_positive(
            "slope_quantization_step_sp",
            self.slope_quantization_step_sp,
        )?;
        check_positive("beamlet_length_sp", self.beamlet_length_sp)?;
        check_positive("beamlet_min_gap_sp", self.beamlet_min_gap_sp)?;
        if !self.cross_staff_gap_sp.is_finite() || self.cross_staff_gap_sp < 3.0 {
            return Err(BeamSpecError::InvalidConfig {
                field: "cross_staff_gap_sp",
                detail: String::from("跨谱表中心间距必须为有限数且不小于 3.0 sp"),
            });
        }
        if !self.flat_outer_threshold_sp.is_finite() || self.flat_outer_threshold_sp < 0.0 {
            return Err(BeamSpecError::InvalidConfig {
                field: "flat_outer_threshold_sp",
                detail: String::from("水平外端音高差阈值不得为负数"),
            });
        }
        if !self.concave_flat_threshold_sp.is_finite() || self.concave_flat_threshold_sp < 0.0 {
            return Err(BeamSpecError::InvalidConfig {
                field: "concave_flat_threshold_sp",
                detail: String::from("凹凸平梁判定阈值不得为负数"),
            });
        }
        if self.min_feathered_notes < 2 {
            return Err(BeamSpecError::InvalidConfig {
                field: "min_feathered_notes",
                detail: String::from("羽状符梁最少音符数不得小于 2"),
            });
        }
        if !self.max_feathered_angle_deg.is_finite()
            || self.max_feathered_angle_deg <= 0.0
            || self.max_feathered_angle_deg > 45.0
        {
            return Err(BeamSpecError::InvalidConfig {
                field: "max_feathered_angle_deg",
                detail: String::from("羽状符梁最大张角必须在 (0, 45] 度范围内"),
            });
        }
        Ok(())
    }
}

fn check_positive(field: &'static str, value: f64) -> Result<(), BeamSpecError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(BeamSpecError::InvalidConfig {
            field,
            detail: String::from("必须为大于 0 的有限浮点数"),
        });
    }
    Ok(())
}

pub fn validate_note_group(notes: &[NoteBeamAnchor]) -> Result<(), BeamSpecError> {
    if notes.is_empty() {
        return Err(BeamSpecError::EmptyNoteGroup);
    }
    if notes.len() < 2 {
        return Err(BeamSpecError::InsufficientNotes {
            actual: notes.len(),
            required: 2,
        });
    }
    let mut seen_ids = BTreeSet::new();
    for (idx, note) in notes.iter().enumerate() {
        if !seen_ids.insert(note.note_id) {
            return Err(BeamSpecError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        if note.beam_level < 1 || note.beam_level > 5 {
            return Err(BeamSpecError::InvalidBeamLevel {
                note_id: note.note_id,
                level: note.beam_level,
            });
        }
        if !note.x_sp.is_finite() {
            return Err(BeamSpecError::NonFiniteCoordinate {
                note_id: note.note_id,
                field: "x_sp",
            });
        }
        if !note.staff_pos_sp.is_finite() {
            return Err(BeamSpecError::NonFiniteCoordinate {
                note_id: note.note_id,
                field: "staff_pos_sp",
            });
        }
        if !note.beat_offset_q.is_finite() {
            return Err(BeamSpecError::NonFiniteCoordinate {
                note_id: note.note_id,
                field: "beat_offset_q",
            });
        }
        if idx > 0 {
            let prev = &notes[idx - 1];
            if note.x_sp <= prev.x_sp {
                return Err(BeamSpecError::NonMonotonicX {
                    prev_id: prev.note_id,
                    next_id: note.note_id,
                    prev_x: prev.x_sp,
                    next_x: note.x_sp,
                });
            }
            if note.beat_offset_q <= prev.beat_offset_q {
                return Err(BeamSpecError::NonMonotonicBeat {
                    prev_id: prev.note_id,
                    next_id: note.note_id,
                    prev_beat: prev.beat_offset_q,
                    next_beat: note.beat_offset_q,
                });
            }
        }
    }
    Ok(())
}

pub fn determine_stem_direction(notes: &[NoteBeamAnchor]) -> StemDirection {
    let mut sum_pos = 0.0_f64;
    let mut max_abs = 0.0_f64;
    let mut extreme_pos = 0.0_f64;
    for note in notes {
        sum_pos += note.staff_pos_sp;
        let abs_pos = note.staff_pos_sp.abs();
        if abs_pos > max_abs {
            max_abs = abs_pos;
            extreme_pos = note.staff_pos_sp;
        }
    }
    if extreme_pos.abs() > 1e-6 {
        let same_side_count = notes
            .iter()
            .filter(|n| (n.staff_pos_sp - extreme_pos).abs() < 1e-6)
            .count();
        if same_side_count > 0 && sum_pos.abs() < 1e-6 {
            return if extreme_pos >= 0.0 {
                StemDirection::Down
            } else {
                StemDirection::Up
            };
        }
    }
    if sum_pos >= -1e-6 {
        StemDirection::Down
    } else {
        StemDirection::Up
    }
}

pub fn classify_beam_contour(notes: &[NoteBeamAnchor], flat_threshold_sp: f64) -> BeamContour {
    let len = notes.len();
    if len < 2 {
        return BeamContour::Flat;
    }
    let first_y = notes[0].staff_pos_sp;
    let last_y = notes[len - 1].staff_pos_sp;
    let outer_diff = last_y - first_y;

    let mut has_up = false;
    let mut has_down = false;
    for idx in 1..len {
        let d = notes[idx].staff_pos_sp - notes[idx - 1].staff_pos_sp;
        if d > flat_threshold_sp {
            has_up = true;
        } else if d < -flat_threshold_sp {
            has_down = true;
        }
    }

    if !has_up && !has_down {
        return BeamContour::Flat;
    }
    if outer_diff.abs() <= flat_threshold_sp {
        if has_up && has_down {
            let max_interior = notes[1..len - 1]
                .iter()
                .map(|n| n.staff_pos_sp)
                .fold(f64::NEG_INFINITY, f64::max);
            let min_interior = notes[1..len - 1]
                .iter()
                .map(|n| n.staff_pos_sp)
                .fold(f64::INFINITY, f64::min);
            let ref_y = 0.5 * (first_y + last_y);
            if max_interior > ref_y + flat_threshold_sp && min_interior >= ref_y - flat_threshold_sp
            {
                return BeamContour::Convex;
            }
            if min_interior < ref_y - flat_threshold_sp && max_interior <= ref_y + flat_threshold_sp
            {
                return BeamContour::Concave;
            }
            return BeamContour::Mixed;
        }
        return BeamContour::Flat;
    }
    if has_up && !has_down {
        return BeamContour::Ascending;
    }
    if has_down && !has_up {
        return BeamContour::Descending;
    }

    let x0 = notes[0].x_sp;
    let dx_total = notes[len - 1].x_sp - x0;
    let mut above_line = false;
    let mut below_line = false;
    for note in &notes[1..len - 1] {
        let t = if dx_total > 0.0 {
            (note.x_sp - x0) / dx_total
        } else {
            0.0
        };
        let line_y = first_y + t * outer_diff;
        if note.staff_pos_sp > line_y + flat_threshold_sp {
            above_line = true;
        } else if note.staff_pos_sp < line_y - flat_threshold_sp {
            below_line = true;
        }
    }
    if above_line && !below_line {
        BeamContour::Convex
    } else if below_line && !above_line {
        BeamContour::Concave
    } else {
        BeamContour::Mixed
    }
}

fn should_flatten_for_contour(
    contour: BeamContour,
    stem_direction: StemDirection,
    notes: &[NoteBeamAnchor],
    threshold: f64,
) -> bool {
    match contour {
        BeamContour::Flat => true,
        BeamContour::Convex => stem_direction == StemDirection::Up,
        BeamContour::Concave => stem_direction == StemDirection::Down,
        BeamContour::Mixed => {
            if notes.len() < 3 {
                return false;
            }
            let first_y = notes[0].staff_pos_sp;
            let last_y = notes[notes.len() - 1].staff_pos_sp;
            let outer_high = first_y.max(last_y);
            let outer_low = first_y.min(last_y);
            let interior = &notes[1..notes.len() - 1];
            match stem_direction {
                StemDirection::Up => interior
                    .iter()
                    .any(|n| n.staff_pos_sp > outer_high + threshold),
                StemDirection::Down => interior
                    .iter()
                    .any(|n| n.staff_pos_sp < outer_low - threshold),
            }
        }
        BeamContour::Ascending | BeamContour::Descending => false,
    }
}

fn quantize_to_step(value: f64, step: f64) -> f64 {
    if step <= 0.0 {
        return value;
    }
    (value / step).round() * step
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrimaryBeamGeometry {
    pub x_start_sp: f64,
    pub x_end_sp: f64,
    pub y_start_sp: f64,
    pub y_end_sp: f64,
    pub raw_slope_ratio: f64,
    pub slope_ratio: f64,
    pub contour: BeamContour,
    pub stem_direction: StemDirection,
    pub was_clamped: bool,
    pub was_flattened: bool,
    pub max_beam_level: u8,
    pub stem_lengths_sp: BTreeMap<u32, f64>,
}

impl PrimaryBeamGeometry {
    pub fn y_at(&self, x_sp: f64) -> f64 {
        let span = self.x_end_sp - self.x_start_sp;
        if span.abs() < 1e-9 {
            return self.y_start_sp;
        }
        let t = (x_sp - self.x_start_sp) / span;
        self.y_start_sp + t * (self.y_end_sp - self.y_start_sp)
    }
}

pub fn compute_primary_beam(
    notes: &[NoteBeamAnchor],
    config: &BeamEngravingConfig,
) -> Result<PrimaryBeamGeometry, BeamSpecError> {
    config.validate()?;
    validate_note_group(notes)?;

    let first = &notes[0];
    let last = &notes[notes.len() - 1];
    let dx = last.x_sp - first.x_sp;
    let raw_dy = last.staff_pos_sp - first.staff_pos_sp;
    let raw_slope = raw_dy / dx;

    let stem_direction = determine_stem_direction(notes);
    let contour = classify_beam_contour(notes, config.concave_flat_threshold_sp);
    let max_beam_level = notes.iter().map(|n| n.beam_level).max().unwrap_or(1);

    let mut was_flattened = false;
    let mut was_clamped = false;

    let mut target_dy = if (last.staff_pos_sp - first.staff_pos_sp).abs()
        <= config.flat_outer_threshold_sp
        || should_flatten_for_contour(
            contour,
            stem_direction,
            notes,
            config.concave_flat_threshold_sp,
        ) {
        was_flattened = true;
        0.0
    } else {
        raw_dy
    };

    if !was_flattened {
        let max_delta = if notes.len() == 2 {
            config.max_vertical_delta_two_notes_sp
        } else {
            config.max_vertical_delta_multi_notes_sp
        };
        let slope_cap_dy = config.max_slope_ratio * dx;
        let effective_cap = max_delta.min(slope_cap_dy);
        if target_dy.abs() > effective_cap {
            target_dy = target_dy.signum() * effective_cap;
            was_clamped = true;
        }
        let quantized = quantize_to_step(target_dy, config.slope_quantization_step_sp);
        if quantized.abs() > effective_cap + 1e-9 {
            let truncated = (effective_cap / config.slope_quantization_step_sp).floor()
                * config.slope_quantization_step_sp;
            target_dy = target_dy.signum() * truncated;
            was_clamped = true;
        } else {
            target_dy = quantized;
        }
    }

    let slope_ratio = target_dy / dx;
    let extra_stack = if max_beam_level > 1 {
        f64::from(max_beam_level - 1) * config.beam_pitch_sp()
    } else {
        0.0
    };
    let required_stem = config.min_stem_length_sp + extra_stack;
    let preferred_stem = config.normal_stem_length_sp + extra_stack * 0.5;

    let mut y_start = match stem_direction {
        StemDirection::Up => first.staff_pos_sp + preferred_stem,
        StemDirection::Down => first.staff_pos_sp - preferred_stem,
    };

    for note in notes {
        let rel_dy = slope_ratio * (note.x_sp - first.x_sp);
        match stem_direction {
            StemDirection::Up => {
                let min_y_start = note.staff_pos_sp + required_stem - rel_dy;
                if min_y_start > y_start {
                    y_start = min_y_start;
                }
            }
            StemDirection::Down => {
                let max_y_start = note.staff_pos_sp - required_stem - rel_dy;
                if max_y_start < y_start {
                    y_start = max_y_start;
                }
            }
        }
    }

    let y_end = y_start + target_dy;
    let mut stem_lengths_sp = BTreeMap::new();
    for note in notes {
        let t = (note.x_sp - first.x_sp) / dx;
        let beam_y = y_start + t * target_dy;
        let len = match stem_direction {
            StemDirection::Up => beam_y - note.staff_pos_sp,
            StemDirection::Down => note.staff_pos_sp - beam_y,
        };
        stem_lengths_sp.insert(note.note_id, len);
    }

    Ok(PrimaryBeamGeometry {
        x_start_sp: first.x_sp,
        x_end_sp: last.x_sp,
        y_start_sp: y_start,
        y_end_sp: y_end,
        raw_slope_ratio: raw_slope,
        slope_ratio,
        contour,
        stem_direction,
        was_clamped,
        was_flattened,
        max_beam_level,
        stem_lengths_sp,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamSegment {
    pub level: u8,
    pub x_start_sp: f64,
    pub x_end_sp: f64,
    pub y_start_sp: f64,
    pub y_end_sp: f64,
    pub start_note_id: u32,
    pub end_note_id: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamletHook {
    pub level: u8,
    pub note_id: u32,
    pub direction: BeamletDirection,
    pub x_start_sp: f64,
    pub x_end_sp: f64,
    pub y_start_sp: f64,
    pub y_end_sp: f64,
    pub length_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SecondaryBeamPlan {
    pub segments: Vec<BeamSegment>,
    pub beamlets: Vec<BeamletHook>,
    pub break_positions_sp: Vec<f64>,
    pub level_counts: BTreeMap<u8, usize>,
}

fn can_connect_secondary(left: &NoteBeamAnchor, right: &NoteBeamAnchor, level: u8) -> bool {
    if left.beam_level < level || right.beam_level < level {
        return false;
    }
    if left.beat_group_index != right.beat_group_index {
        return false;
    }
    if level >= 3 && left.sub_group_index != right.sub_group_index {
        return false;
    }
    true
}

fn decide_beamlet_direction(notes: &[NoteBeamAnchor], idx: usize, level: u8) -> BeamletDirection {
    let last_idx = notes.len() - 1;
    if idx == 0 {
        return BeamletDirection::Right;
    }
    if idx == last_idx {
        return BeamletDirection::Left;
    }
    let curr = &notes[idx];
    let left = &notes[idx - 1];
    let right = &notes[idx + 1];

    let same_left_group = left.beat_group_index == curr.beat_group_index
        && (level < 3 || left.sub_group_index == curr.sub_group_index);
    let same_right_group = right.beat_group_index == curr.beat_group_index
        && (level < 3 || right.sub_group_index == curr.sub_group_index);

    if same_right_group && !same_left_group {
        return BeamletDirection::Right;
    }
    if same_left_group && !same_right_group {
        return BeamletDirection::Left;
    }

    let left_dist = curr.beat_offset_q - left.beat_offset_q;
    let right_dist = right.beat_offset_q - curr.beat_offset_q;
    if right_dist + 1e-9 < left_dist {
        BeamletDirection::Right
    } else {
        BeamletDirection::Left
    }
}

pub fn compute_secondary_beams(
    notes: &[NoteBeamAnchor],
    primary: &PrimaryBeamGeometry,
    config: &BeamEngravingConfig,
) -> Result<SecondaryBeamPlan, BeamSpecError> {
    config.validate()?;
    validate_note_group(notes)?;

    let mut segments = Vec::new();
    let mut beamlets = Vec::new();
    let mut break_positions_sp = Vec::new();
    let mut level_counts: BTreeMap<u8, usize> = BTreeMap::new();

    let offset_sign = match primary.stem_direction {
        StemDirection::Up => -1.0,
        StemDirection::Down => 1.0,
    };

    for level in 2..=primary.max_beam_level {
        let level_offset = offset_sign * f64::from(level - 1) * config.beam_pitch_sp();
        let mut idx = 0_usize;
        let mut count_for_level = 0_usize;

        while idx < notes.len() {
            if notes[idx].beam_level < level {
                idx += 1;
                continue;
            }
            let run_start = idx;
            let mut run_end = idx;
            while run_end + 1 < notes.len()
                && can_connect_secondary(&notes[run_end], &notes[run_end + 1], level)
            {
                run_end += 1;
            }

            if run_end > run_start {
                let x_s = notes[run_start].x_sp;
                let x_e = notes[run_end].x_sp;
                let y_s = primary.y_at(x_s) + level_offset;
                let y_e = primary.y_at(x_e) + level_offset;
                segments.push(BeamSegment {
                    level,
                    x_start_sp: x_s,
                    x_end_sp: x_e,
                    y_start_sp: y_s,
                    y_end_sp: y_e,
                    start_note_id: notes[run_start].note_id,
                    end_note_id: notes[run_end].note_id,
                });
                count_for_level += 1;
                if run_end + 1 < notes.len() && notes[run_end + 1].beam_level >= level {
                    let mid_x = 0.5 * (notes[run_end].x_sp + notes[run_end + 1].x_sp);
                    break_positions_sp.push(mid_x);
                }
            } else {
                let note = &notes[run_start];
                let dir = decide_beamlet_direction(notes, run_start, level);
                let max_span = match dir {
                    BeamletDirection::Right => {
                        if run_start + 1 < notes.len() {
                            (notes[run_start + 1].x_sp - note.x_sp) * 0.5
                                - config.beamlet_min_gap_sp * 0.5
                        } else {
                            config.beamlet_length_sp
                        }
                    }
                    BeamletDirection::Left => {
                        if run_start > 0 {
                            (note.x_sp - notes[run_start - 1].x_sp) * 0.5
                                - config.beamlet_min_gap_sp * 0.5
                        } else {
                            config.beamlet_length_sp
                        }
                    }
                };
                let length = config
                    .beamlet_length_sp
                    .min(max_span.max(config.beamlet_min_gap_sp));
                let (x_s, x_e) = match dir {
                    BeamletDirection::Right => (note.x_sp, note.x_sp + length),
                    BeamletDirection::Left => (note.x_sp - length, note.x_sp),
                };
                let y_s = primary.y_at(x_s) + level_offset;
                let y_e = primary.y_at(x_e) + level_offset;
                beamlets.push(BeamletHook {
                    level,
                    note_id: note.note_id,
                    direction: dir,
                    x_start_sp: x_s,
                    x_end_sp: x_e,
                    y_start_sp: y_s,
                    y_end_sp: y_e,
                    length_sp: length,
                });
                count_for_level += 1;
            }
            idx = run_end + 1;
        }

        if count_for_level > 0 {
            level_counts.insert(level, count_for_level);
        }
    }

    break_positions_sp.sort_by(|a, b| a.total_cmp(b));
    break_positions_sp.dedup_by(|a, b| (*a - *b).abs() < 1e-6);

    Ok(SecondaryBeamPlan {
        segments,
        beamlets,
        break_positions_sp,
        level_counts,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeatheredBeamInput {
    pub note_count: usize,
    pub total_duration_q: f64,
    pub x_start_sp: f64,
    pub x_end_sp: f64,
    pub base_y_start_sp: f64,
    pub base_y_end_sp: f64,
    pub stem_direction: StemDirection,
    pub min_level: u8,
    pub max_level: u8,
    pub direction: FeatherDirection,
    pub curve: FeatherCurve,
    pub curve_strength: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeatheredBeamLine {
    pub level: u8,
    pub x_start_sp: f64,
    pub y_start_sp: f64,
    pub x_end_sp: f64,
    pub y_end_sp: f64,
    pub angle_deg: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeatheredNoteTiming {
    pub index: usize,
    pub onset_q: f64,
    pub duration_q: f64,
    pub x_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeatheredBeamPlan {
    pub direction: FeatherDirection,
    pub fan_angle_deg: f64,
    pub lines: Vec<FeatheredBeamLine>,
    pub timings: Vec<FeatheredNoteTiming>,
    pub duration_ratio_end_to_start: f64,
    pub total_duration_q: f64,
}

fn eval_feather_warp(u: f64, curve: FeatherCurve, strength: f64) -> f64 {
    let clamped = u.clamp(0.0, 1.0);
    match curve {
        FeatherCurve::Power => clamped.powf(strength),
        FeatherCurve::Exponential => {
            let denom = strength.exp() - 1.0;
            if denom.abs() < 1e-9 {
                clamped
            } else {
                ((strength * clamped).exp() - 1.0) / denom
            }
        }
        FeatherCurve::Smoothstep => {
            let s = clamped * clamped * (3.0 - 2.0 * clamped);
            s.powf(strength)
        }
    }
}

fn normalized_onset(
    u: f64,
    direction: FeatherDirection,
    curve: FeatherCurve,
    strength: f64,
) -> f64 {
    match direction {
        FeatherDirection::Accelerando => 1.0 - eval_feather_warp(1.0 - u, curve, strength),
        FeatherDirection::Ritardando => eval_feather_warp(u, curve, strength),
    }
}

pub fn compute_feathered_beam(
    input: &FeatheredBeamInput,
    config: &BeamEngravingConfig,
) -> Result<FeatheredBeamPlan, BeamSpecError> {
    config.validate()?;
    if input.note_count < config.min_feathered_notes {
        return Err(BeamSpecError::InsufficientNotes {
            actual: input.note_count,
            required: config.min_feathered_notes,
        });
    }
    if !input.total_duration_q.is_finite() || input.total_duration_q <= 0.0 {
        return Err(BeamSpecError::InvalidFeatherParam {
            field: "total_duration_q",
            detail: String::from("总时值必须为大于 0 的有限数"),
        });
    }
    if !input.x_start_sp.is_finite()
        || !input.x_end_sp.is_finite()
        || input.x_end_sp <= input.x_start_sp
    {
        return Err(BeamSpecError::InvalidFeatherParam {
            field: "x_end_sp",
            detail: String::from("羽状符梁终点水平坐标必须大于起点坐标"),
        });
    }
    if !input.base_y_start_sp.is_finite() || !input.base_y_end_sp.is_finite() {
        return Err(BeamSpecError::InvalidFeatherParam {
            field: "base_y",
            detail: String::from("基准纵坐标必须为有限数"),
        });
    }
    if input.min_level < 1 || input.max_level <= input.min_level || input.max_level > 5 {
        return Err(BeamSpecError::InvalidFeatherParam {
            field: "max_level",
            detail: String::from("羽状符梁层级必须满足 1 <= min_level < max_level <= 5"),
        });
    }
    if !input.curve_strength.is_finite()
        || input.curve_strength <= 1.0
        || input.curve_strength > 6.0
    {
        return Err(BeamSpecError::InvalidFeatherParam {
            field: "curve_strength",
            detail: String::from("非线性插值强度必须在 (1.0, 6.0] 范围内"),
        });
    }

    let dx = input.x_end_sp - input.x_start_sp;
    let offset_sign = match input.stem_direction {
        StemDirection::Up => -1.0,
        StemDirection::Down => 1.0,
    };

    let base_angle_deg = (input.base_y_end_sp - input.base_y_start_sp)
        .atan2(dx)
        .to_degrees();

    let mut lines = Vec::new();
    let mut max_fan_angle = 0.0_f64;

    for level in 1..=input.max_level {
        let full_offset = offset_sign * f64::from(level - 1) * config.beam_pitch_sp();
        let (start_off, end_off) = if level <= input.min_level {
            (full_offset, full_offset)
        } else {
            let narrow_off = offset_sign * f64::from(input.min_level - 1) * config.beam_pitch_sp();
            match input.direction {
                FeatherDirection::Accelerando => (narrow_off, full_offset),
                FeatherDirection::Ritardando => (full_offset, narrow_off),
            }
        };
        let y_s = input.base_y_start_sp + start_off;
        let y_e = input.base_y_end_sp + end_off;
        let line_angle_deg = (y_e - y_s).atan2(dx).to_degrees();
        let rel_angle = (line_angle_deg - base_angle_deg).abs();
        if rel_angle > max_fan_angle {
            max_fan_angle = rel_angle;
        }
        lines.push(FeatheredBeamLine {
            level,
            x_start_sp: input.x_start_sp,
            y_start_sp: y_s,
            x_end_sp: input.x_end_sp,
            y_end_sp: y_e,
            angle_deg: line_angle_deg,
        });
    }

    if max_fan_angle > config.max_feathered_angle_deg {
        return Err(BeamSpecError::FeatherAngleExceeded {
            actual_deg: max_fan_angle,
            max_deg: config.max_feathered_angle_deg,
        });
    }

    let n = input.note_count;
    let mut edges = Vec::with_capacity(n + 1);
    for k in 0..=n {
        let u = k as f64 / n as f64;
        edges.push(normalized_onset(
            u,
            input.direction,
            input.curve,
            input.curve_strength,
        ));
    }

    let mut timings = Vec::with_capacity(n);
    for k in 0..n {
        let onset_norm = edges[k];
        let next_norm = edges[k + 1];
        let onset_q = onset_norm * input.total_duration_q;
        let duration_q = (next_norm - onset_norm) * input.total_duration_q;
        let x_sp = input.x_start_sp + onset_norm * dx;
        timings.push(FeatheredNoteTiming {
            index: k,
            onset_q,
            duration_q,
            x_sp,
        });
    }

    let ratio = if timings[0].duration_q > 1e-12 {
        timings[n - 1].duration_q / timings[0].duration_q
    } else {
        1.0
    };

    Ok(FeatheredBeamPlan {
        direction: input.direction,
        fan_angle_deg: max_fan_angle,
        lines,
        timings,
        duration_ratio_end_to_start: ratio,
        total_duration_q: input.total_duration_q,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossStaffBeamLayout {
    pub is_cross_staff: bool,
    pub beam_center_y_sp: f64,
    pub beam_y_start_sp: f64,
    pub beam_y_end_sp: f64,
    pub slope_ratio: f64,
    pub upper_clearance_sp: f64,
    pub lower_clearance_sp: f64,
    pub stem_directions: BTreeMap<u32, StemDirection>,
    pub stem_lengths_sp: BTreeMap<u32, f64>,
    pub collisions_resolved: usize,
}

pub fn unified_staff_y(note: &NoteBeamAnchor, cross_staff_gap_sp: f64) -> f64 {
    match note.staff_side {
        StaffSide::Upper => note.staff_pos_sp,
        StaffSide::Lower => note.staff_pos_sp - cross_staff_gap_sp,
    }
}

pub fn compute_cross_staff_beam(
    notes: &[NoteBeamAnchor],
    config: &BeamEngravingConfig,
) -> Result<CrossStaffBeamLayout, BeamSpecError> {
    config.validate()?;
    validate_note_group(notes)?;

    let has_upper = notes.iter().any(|n| n.staff_side == StaffSide::Upper);
    let has_lower = notes.iter().any(|n| n.staff_side == StaffSide::Lower);
    if !has_upper {
        return Err(BeamSpecError::CrossStaffSingleSideOnly { side: "下" });
    }
    if !has_lower {
        return Err(BeamSpecError::CrossStaffSingleSideOnly { side: "上" });
    }

    let max_level = notes.iter().map(|n| n.beam_level).max().unwrap_or(1);
    let extra_stack = if max_level > 1 {
        f64::from(max_level - 1) * config.beam_pitch_sp()
    } else {
        0.0
    };
    let req_stem = config.min_stem_length_sp + extra_stack;

    let mut lowest_upper = f64::INFINITY;
    let mut highest_lower = f64::NEG_INFINITY;
    for note in notes {
        let y = unified_staff_y(note, config.cross_staff_gap_sp);
        match note.staff_side {
            StaffSide::Upper => {
                if y < lowest_upper {
                    lowest_upper = y;
                }
            }
            StaffSide::Lower => {
                if y > highest_lower {
                    highest_lower = y;
                }
            }
        }
    }

    let available_sp = lowest_upper - highest_lower;
    let required_sp = 2.0 * req_stem;
    if available_sp + 1e-6 < required_sp {
        return Err(BeamSpecError::CrossStaffInsufficientSpace {
            available_sp,
            required_sp,
        });
    }

    let first = &notes[0];
    let last = &notes[notes.len() - 1];
    let dx = last.x_sp - first.x_sp;
    let mid_x = 0.5 * (first.x_sp + last.x_sp);
    let raw_dy = unified_staff_y(last, config.cross_staff_gap_sp)
        - unified_staff_y(first, config.cross_staff_gap_sp);
    let max_dy = (config.max_slope_ratio * dx).min(config.max_vertical_delta_multi_notes_sp);
    let mut target_dy = raw_dy.clamp(-max_dy, max_dy);
    target_dy = quantize_to_step(target_dy, config.slope_quantization_step_sp);
    if target_dy.abs() > max_dy + 1e-9 {
        target_dy = target_dy.signum()
            * (max_dy / config.slope_quantization_step_sp).floor()
            * config.slope_quantization_step_sp;
    }
    let slope_ratio = target_dy / dx;

    let mut center_y = 0.5 * (lowest_upper + highest_lower);
    let mut collisions_resolved = 0_usize;

    let mut min_allowed_center = f64::NEG_INFINITY;
    let mut max_allowed_center = f64::INFINITY;
    for note in notes {
        let y = unified_staff_y(note, config.cross_staff_gap_sp);
        let rel = slope_ratio * (note.x_sp - mid_x);
        match note.staff_side {
            StaffSide::Upper => {
                let cap = y - req_stem - rel;
                if cap < max_allowed_center {
                    max_allowed_center = cap;
                }
            }
            StaffSide::Lower => {
                let floor = y + req_stem - rel;
                if floor > min_allowed_center {
                    min_allowed_center = floor;
                }
            }
        }
    }

    if min_allowed_center > max_allowed_center + 1e-6 {
        let flat_slope = 0.0;
        collisions_resolved += 1;
        let y_s = center_y;
        let y_e = center_y;
        let mut stem_directions = BTreeMap::new();
        let mut stem_lengths_sp = BTreeMap::new();
        let mut upper_clearance_sp = f64::INFINITY;
        let mut lower_clearance_sp = f64::INFINITY;
        for note in notes {
            let y = unified_staff_y(note, config.cross_staff_gap_sp);
            match note.staff_side {
                StaffSide::Upper => {
                    let len = y - y_s;
                    if len < upper_clearance_sp {
                        upper_clearance_sp = len;
                    }
                    stem_directions.insert(note.note_id, StemDirection::Down);
                    stem_lengths_sp.insert(note.note_id, len);
                }
                StaffSide::Lower => {
                    let len = y_s - y;
                    if len < lower_clearance_sp {
                        lower_clearance_sp = len;
                    }
                    stem_directions.insert(note.note_id, StemDirection::Up);
                    stem_lengths_sp.insert(note.note_id, len);
                }
            }
        }
        return Ok(CrossStaffBeamLayout {
            is_cross_staff: true,
            beam_center_y_sp: center_y,
            beam_y_start_sp: y_s,
            beam_y_end_sp: y_e,
            slope_ratio: flat_slope,
            upper_clearance_sp,
            lower_clearance_sp,
            stem_directions,
            stem_lengths_sp,
            collisions_resolved,
        });
    }

    if center_y < min_allowed_center {
        center_y = min_allowed_center;
        collisions_resolved += 1;
    } else if center_y > max_allowed_center {
        center_y = max_allowed_center;
        collisions_resolved += 1;
    }

    let beam_y_start_sp = center_y - 0.5 * target_dy;
    let beam_y_end_sp = center_y + 0.5 * target_dy;
    let mut stem_directions = BTreeMap::new();
    let mut stem_lengths_sp = BTreeMap::new();
    let mut upper_clearance_sp = f64::INFINITY;
    let mut lower_clearance_sp = f64::INFINITY;

    for note in notes {
        let y = unified_staff_y(note, config.cross_staff_gap_sp);
        let t = (note.x_sp - first.x_sp) / dx;
        let beam_y = beam_y_start_sp + t * target_dy;
        match note.staff_side {
            StaffSide::Upper => {
                let len = y - beam_y;
                if len < upper_clearance_sp {
                    upper_clearance_sp = len;
                }
                stem_directions.insert(note.note_id, StemDirection::Down);
                stem_lengths_sp.insert(note.note_id, len);
            }
            StaffSide::Lower => {
                let len = beam_y - y;
                if len < lower_clearance_sp {
                    lower_clearance_sp = len;
                }
                stem_directions.insert(note.note_id, StemDirection::Up);
                stem_lengths_sp.insert(note.note_id, len);
            }
        }
    }

    Ok(CrossStaffBeamLayout {
        is_cross_staff: true,
        beam_center_y_sp: center_y,
        beam_y_start_sp,
        beam_y_end_sp,
        slope_ratio,
        upper_clearance_sp,
        lower_clearance_sp,
        stem_directions,
        stem_lengths_sp,
        collisions_resolved,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamLayoutSummary {
    pub primary: PrimaryBeamGeometry,
    pub secondary: SecondaryBeamPlan,
    pub cross_staff: Option<CrossStaffBeamLayout>,
    pub warnings: Vec<String>,
    pub fingerprint: String,
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
}

fn compute_fingerprint(
    primary: &PrimaryBeamGeometry,
    secondary: &SecondaryBeamPlan,
    cross_staff: Option<&CrossStaffBeamLayout>,
) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_update(&mut hash, b"beam-w156-v1");
    fnv1a_update(&mut hash, &primary.y_start_sp.to_bits().to_le_bytes());
    fnv1a_update(&mut hash, &primary.y_end_sp.to_bits().to_le_bytes());
    fnv1a_update(&mut hash, &primary.slope_ratio.to_bits().to_le_bytes());
    fnv1a_update(&mut hash, &[primary.max_beam_level]);
    fnv1a_update(&mut hash, &(secondary.segments.len() as u64).to_le_bytes());
    fnv1a_update(&mut hash, &(secondary.beamlets.len() as u64).to_le_bytes());
    for seg in &secondary.segments {
        fnv1a_update(&mut hash, &[seg.level]);
        fnv1a_update(&mut hash, &seg.start_note_id.to_le_bytes());
        fnv1a_update(&mut hash, &seg.end_note_id.to_le_bytes());
    }
    for hook in &secondary.beamlets {
        fnv1a_update(&mut hash, &[hook.level]);
        fnv1a_update(&mut hash, &hook.note_id.to_le_bytes());
        let dir_byte = match hook.direction {
            BeamletDirection::Left => 0_u8,
            BeamletDirection::Right => 1_u8,
        };
        fnv1a_update(&mut hash, &[dir_byte]);
    }
    if let Some(cs) = cross_staff {
        fnv1a_update(&mut hash, &[1_u8]);
        fnv1a_update(&mut hash, &cs.beam_center_y_sp.to_bits().to_le_bytes());
    } else {
        fnv1a_update(&mut hash, &[0_u8]);
    }
    format!("beam-w156-v1:{hash:016x}")
}

pub fn compute_beam_layout(
    notes: &[NoteBeamAnchor],
    config: &BeamEngravingConfig,
) -> Result<BeamLayoutSummary, BeamSpecError> {
    let primary = compute_primary_beam(notes, config)?;
    let secondary = compute_secondary_beams(notes, &primary, config)?;
    let has_upper = notes.iter().any(|n| n.staff_side == StaffSide::Upper);
    let has_lower = notes.iter().any(|n| n.staff_side == StaffSide::Lower);

    let mut warnings = Vec::new();
    if primary.was_clamped {
        warnings.push(String::from("主符梁斜率已按传统制谱规范钳位"));
    }
    if primary.was_flattened {
        warnings.push(String::from("检测到平齐或凹凸音型，主符梁已自动水平拉平"));
    }

    let cross_staff = if has_upper && has_lower {
        let cs = compute_cross_staff_beam(notes, config)?;
        if cs.collisions_resolved > 0 {
            warnings.push(String::from("跨谱表符梁已自动修正中心高度以避免符干过短"));
        }
        Some(cs)
    } else {
        None
    };

    let fingerprint = compute_fingerprint(&primary, &secondary, cross_staff.as_ref());
    Ok(BeamLayoutSummary {
        primary,
        secondary,
        cross_staff,
        warnings,
        fingerprint,
    })
}

#[cfg(test)]
mod tests;
