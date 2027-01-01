use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_STAFF_SPACE_PT: f64 = 3.0;
const MAX_STAFF_SPACE_PT: f64 = 16.0;
const DEFAULT_STAFF_SPACE_PT: f64 = 7.0;
const DEFAULT_MAX_BEAM_SLOPE: f64 = 0.25;
const MAX_ALLOWED_BEAM_SLOPE: f64 = 0.75;
const DEFAULT_BEAM_THICKNESS_SP: f64 = 0.5;
const DEFAULT_BEAM_GAP_SP: f64 = 0.25;
const DEFAULT_MIN_STEM_LENGTH_SP: f64 = 2.5;
const DEFAULT_MAX_STEM_LENGTH_SP: f64 = 6.5;
const DEFAULT_BRACKET_CLEARANCE_SP: f64 = 0.65;
const DEFAULT_BRACKET_HOOK_HEIGHT_SP: f64 = 0.75;
const DEFAULT_BRACKET_THICKNESS_SP: f64 = 0.16;
const DEFAULT_ALIGN_TOLERANCE_SP: f64 = 0.05;
const DEFAULT_CROSS_VOICE_GAP_SP: f64 = 0.5;
const REPEATED_PITCH_EPS_SP: f64 = 1e-6;
const FNV_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;

#[derive(Debug, Clone, PartialEq)]
pub enum BeamTupletError {
    InvalidStaffSpace(f64),
    InvalidSlopeLimit(f64),
    InvalidBeamGeometry,
    InvalidStemBounds,
    InvalidBracketClearance(f64),
    InvalidAlignTolerance(f64),
    InsufficientBeamNotes(usize),
    NonIncreasingNoteX { note_id: u64, x_sp: f64 },
    NonFiniteCoordinate(u64),
    InvalidBeamCount { note_id: u64, beam_count: u8 },
    InvalidTupletRatio { actual: u16, normal: u16 },
    DuplicateNoteId(u64),
    InvalidObstacleBounds(u64),
    EmptyCrossVoiceAnchors,
    CrossVoiceSpanInvalid,
    DuplicateTickAnchor(u64),
}

impl BeamTupletError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidStaffSpace(value) => {
                format!(
                    "谱线间距无效：{value:.3} 磅，必须在 {MIN_STAFF_SPACE_PT:.1} 到 {MAX_STAFF_SPACE_PT:.1} 磅之间"
                )
            }
            Self::InvalidSlopeLimit(value) => {
                format!(
                    "符杠斜率上限无效：{value:.3}，必须在 (0, {MAX_ALLOWED_BEAM_SLOPE:.2}] 范围内"
                )
            }
            Self::InvalidBeamGeometry => "符杠厚度或间距参数无效，必须为有限正数".to_string(),
            Self::InvalidStemBounds => {
                "符干最短或最长长度约束无效，必须满足 0 < 最短 <= 最长".to_string()
            }
            Self::InvalidBracketClearance(value) => {
                format!("连音符括号避让间隙无效：{value:.3}，必须为非负有限数")
            }
            Self::InvalidAlignTolerance(value) => {
                format!("跨声部对齐容差无效：{value:.3}，必须为非负有限数")
            }
            Self::InsufficientBeamNotes(count) => {
                format!("符杠分组音符数量不足：{count}，至少需要 2 个音符")
            }
            Self::NonIncreasingNoteX { note_id, x_sp } => {
                format!("音符 {note_id} 横坐标 {x_sp:.3} 未严格递增，无法计算符杠斜率")
            }
            Self::NonFiniteCoordinate(id) => format!("对象 {id} 存在非有限坐标值"),
            Self::InvalidBeamCount {
                note_id,
                beam_count,
            } => {
                format!("音符 {note_id} 符杠层数无效：{beam_count}，必须在 1 到 6 层之间")
            }
            Self::InvalidTupletRatio { actual, normal } => {
                format!("连音符比例无效：{actual}:{normal}，分子与分母均必须大于 0")
            }
            Self::DuplicateNoteId(note_id) => format!("检测到重复音符编号：{note_id}"),
            Self::InvalidObstacleBounds(id) => format!("避让障碍物 {id} 边界框无效"),
            Self::EmptyCrossVoiceAnchors => "跨声部对齐时间锚点不能为空".to_string(),
            Self::CrossVoiceSpanInvalid => "跨声部符杠横坐标区间无效".to_string(),
            Self::DuplicateTickAnchor(tick) => format!("跨声部对齐存在重复时值刻度：{tick}"),
        }
    }
}

impl fmt::Display for BeamTupletError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for BeamTupletError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BracketPlacement {
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BracketVisibility {
    Show,
    HideOnMatchingBeam,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlopeClampReason {
    WithinLimit,
    ClampedPositive,
    ClampedNegative,
    FlattenedRepeatedPitches,
    FlattenedConcaveContour,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamTupletSpecConfig {
    pub staff_space_pt: f64,
    pub max_beam_slope: f64,
    pub beam_thickness_sp: f64,
    pub beam_gap_sp: f64,
    pub min_stem_length_sp: f64,
    pub max_stem_length_sp: f64,
    pub bracket_clearance_sp: f64,
    pub bracket_hook_height_sp: f64,
    pub bracket_thickness_sp: f64,
    pub align_tolerance_sp: f64,
    pub cross_voice_gap_sp: f64,
    pub flatten_repeated_pitches: bool,
    pub flatten_concave_contour: bool,
}

impl Default for BeamTupletSpecConfig {
    fn default() -> Self {
        Self {
            staff_space_pt: DEFAULT_STAFF_SPACE_PT,
            max_beam_slope: DEFAULT_MAX_BEAM_SLOPE,
            beam_thickness_sp: DEFAULT_BEAM_THICKNESS_SP,
            beam_gap_sp: DEFAULT_BEAM_GAP_SP,
            min_stem_length_sp: DEFAULT_MIN_STEM_LENGTH_SP,
            max_stem_length_sp: DEFAULT_MAX_STEM_LENGTH_SP,
            bracket_clearance_sp: DEFAULT_BRACKET_CLEARANCE_SP,
            bracket_hook_height_sp: DEFAULT_BRACKET_HOOK_HEIGHT_SP,
            bracket_thickness_sp: DEFAULT_BRACKET_THICKNESS_SP,
            align_tolerance_sp: DEFAULT_ALIGN_TOLERANCE_SP,
            cross_voice_gap_sp: DEFAULT_CROSS_VOICE_GAP_SP,
            flatten_repeated_pitches: true,
            flatten_concave_contour: true,
        }
    }
}

impl BeamTupletSpecConfig {
    pub fn validate(&self) -> Result<(), BeamTupletError> {
        if !self.staff_space_pt.is_finite()
            || self.staff_space_pt < MIN_STAFF_SPACE_PT
            || self.staff_space_pt > MAX_STAFF_SPACE_PT
        {
            return Err(BeamTupletError::InvalidStaffSpace(self.staff_space_pt));
        }
        if !self.max_beam_slope.is_finite()
            || self.max_beam_slope <= 0.0
            || self.max_beam_slope > MAX_ALLOWED_BEAM_SLOPE
        {
            return Err(BeamTupletError::InvalidSlopeLimit(self.max_beam_slope));
        }
        if !self.beam_thickness_sp.is_finite()
            || self.beam_thickness_sp <= 0.0
            || !self.beam_gap_sp.is_finite()
            || self.beam_gap_sp < 0.0
            || !self.bracket_thickness_sp.is_finite()
            || self.bracket_thickness_sp <= 0.0
        {
            return Err(BeamTupletError::InvalidBeamGeometry);
        }
        if !self.min_stem_length_sp.is_finite()
            || !self.max_stem_length_sp.is_finite()
            || self.min_stem_length_sp <= 0.0
            || self.max_stem_length_sp < self.min_stem_length_sp
        {
            return Err(BeamTupletError::InvalidStemBounds);
        }
        if !self.bracket_clearance_sp.is_finite()
            || self.bracket_clearance_sp < 0.0
            || !self.bracket_hook_height_sp.is_finite()
            || self.bracket_hook_height_sp < 0.0
            || !self.cross_voice_gap_sp.is_finite()
            || self.cross_voice_gap_sp < 0.0
        {
            return Err(BeamTupletError::InvalidBracketClearance(
                self.bracket_clearance_sp,
            ));
        }
        if !self.align_tolerance_sp.is_finite() || self.align_tolerance_sp < 0.0 {
            return Err(BeamTupletError::InvalidAlignTolerance(
                self.align_tolerance_sp,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamNoteAnchor {
    pub note_id: u64,
    pub voice_id: u16,
    pub x_sp: f64,
    pub staff_pos_sp: f64,
    pub beam_count: u8,
    pub tick: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamGroupInput {
    pub group_id: u64,
    pub voice_id: u16,
    pub stem_direction: StemDirection,
    pub notes: Vec<BeamNoteAnchor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedStem {
    pub note_id: u64,
    pub x_sp: f64,
    pub notehead_y_sp: f64,
    pub beam_y_sp: f64,
    pub stem_length_sp: f64,
    pub clamped_to_min: bool,
    pub clamped_to_max: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamLayoutResult {
    pub group_id: u64,
    pub voice_id: u16,
    pub stem_direction: StemDirection,
    pub raw_slope: f64,
    pub clamped_slope: f64,
    pub slope_reason: SlopeClampReason,
    pub start_x_sp: f64,
    pub start_y_sp: f64,
    pub end_x_sp: f64,
    pub end_y_sp: f64,
    pub beam_stack_height_sp: f64,
    pub stems: Vec<ResolvedStem>,
    pub digest: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObstacleBox {
    pub label_id: u64,
    pub min_x_sp: f64,
    pub max_x_sp: f64,
    pub min_y_sp: f64,
    pub max_y_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TupletRatio {
    pub actual_notes: u16,
    pub normal_notes: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletBracketInput {
    pub tuplet_id: u64,
    pub voice_id: u16,
    pub ratio: TupletRatio,
    pub placement: BracketPlacement,
    pub beam_fully_covers: bool,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub base_y_sp: f64,
    pub obstacles: Vec<ObstacleBox>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletBracketResult {
    pub tuplet_id: u64,
    pub voice_id: u16,
    pub visibility: BracketVisibility,
    pub placement: BracketPlacement,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub left_y_sp: f64,
    pub right_y_sp: f64,
    pub hook_height_sp: f64,
    pub avoidance_shift_sp: f64,
    pub avoided_obstacle_count: usize,
    pub ratio_text: String,
    pub digest: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossVoiceAlignEntry {
    pub tick: u64,
    pub voice_a_x_sp: f64,
    pub voice_b_x_sp: f64,
    pub aligned_x_sp: f64,
    pub drift_sp: f64,
    pub needs_adjustment: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossVoiceAlignmentReport {
    pub entries: Vec<CrossVoiceAlignEntry>,
    pub max_drift_sp: f64,
    pub adjusted_count: usize,
    pub collision_avoided_pairs: usize,
    pub recommended_voice_gap_sp: f64,
    pub digest: u64,
}

fn fnv1a_update(state: u64, bytes: &[u8]) -> u64 {
    let mut hash = state;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn hash_f64(state: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update(state, &normalized.to_le_bytes())
}

pub fn compute_beam_stack_height_sp(
    config: &BeamTupletSpecConfig,
    max_beam_count: u8,
) -> Result<f64, BeamTupletError> {
    config.validate()?;
    if max_beam_count == 0 || max_beam_count > 6 {
        return Err(BeamTupletError::InvalidBeamCount {
            note_id: 0,
            beam_count: max_beam_count,
        });
    }
    let layers = f64::from(max_beam_count);
    let gaps = f64::from(max_beam_count.saturating_sub(1));
    Ok(layers * config.beam_thickness_sp + gaps * config.beam_gap_sp)
}

pub fn detect_concave_contour(positions: &[f64]) -> bool {
    if positions.len() < 3 {
        return false;
    }
    let first = positions[0];
    let last = positions[positions.len() - 1];
    let mut above_count = 0usize;
    let mut below_count = 0usize;
    let span = (positions.len() - 1) as f64;
    for (idx, pos) in positions
        .iter()
        .enumerate()
        .take(positions.len() - 1)
        .skip(1)
    {
        let t = idx as f64 / span;
        let line_y = first + (last - first) * t;
        let delta = *pos - line_y;
        if delta > REPEATED_PITCH_EPS_SP {
            above_count += 1;
        } else if delta < -REPEATED_PITCH_EPS_SP {
            below_count += 1;
        }
    }
    above_count > 0 && below_count > 0
}

pub fn format_tuplet_ratio(ratio: TupletRatio) -> Result<String, BeamTupletError> {
    if ratio.actual_notes == 0 || ratio.normal_notes == 0 {
        return Err(BeamTupletError::InvalidTupletRatio {
            actual: ratio.actual_notes,
            normal: ratio.normal_notes,
        });
    }
    Ok(format!("{}:{}", ratio.actual_notes, ratio.normal_notes))
}

pub fn layout_beam_group(
    config: &BeamTupletSpecConfig,
    input: &BeamGroupInput,
) -> Result<BeamLayoutResult, BeamTupletError> {
    config.validate()?;
    if input.notes.len() < 2 {
        return Err(BeamTupletError::InsufficientBeamNotes(input.notes.len()));
    }

    let mut seen_ids = BTreeSet::new();
    let mut max_beam_count = 0u8;
    let mut prev_x = f64::NEG_INFINITY;
    let mut positions = Vec::with_capacity(input.notes.len());

    for note in &input.notes {
        if !seen_ids.insert(note.note_id) {
            return Err(BeamTupletError::DuplicateNoteId(note.note_id));
        }
        if !note.x_sp.is_finite() || !note.staff_pos_sp.is_finite() {
            return Err(BeamTupletError::NonFiniteCoordinate(note.note_id));
        }
        if note.x_sp <= prev_x {
            return Err(BeamTupletError::NonIncreasingNoteX {
                note_id: note.note_id,
                x_sp: note.x_sp,
            });
        }
        if note.beam_count == 0 || note.beam_count > 6 {
            return Err(BeamTupletError::InvalidBeamCount {
                note_id: note.note_id,
                beam_count: note.beam_count,
            });
        }
        prev_x = note.x_sp;
        if note.beam_count > max_beam_count {
            max_beam_count = note.beam_count;
        }
        positions.push(note.staff_pos_sp);
    }

    let first = &input.notes[0];
    let last = &input.notes[input.notes.len() - 1];
    let dx = last.x_sp - first.x_sp;
    let dy = last.staff_pos_sp - first.staff_pos_sp;
    let raw_slope = dy / dx;

    let first_pos = positions[0];
    let all_equal = positions
        .iter()
        .all(|p| (*p - first_pos).abs() <= REPEATED_PITCH_EPS_SP);
    let concave = detect_concave_contour(&positions);

    let (clamped_slope, slope_reason) = if config.flatten_repeated_pitches && all_equal {
        (0.0, SlopeClampReason::FlattenedRepeatedPitches)
    } else if config.flatten_concave_contour && concave {
        (0.0, SlopeClampReason::FlattenedConcaveContour)
    } else if raw_slope > config.max_beam_slope {
        (config.max_beam_slope, SlopeClampReason::ClampedPositive)
    } else if raw_slope < -config.max_beam_slope {
        (-config.max_beam_slope, SlopeClampReason::ClampedNegative)
    } else {
        (raw_slope, SlopeClampReason::WithinLimit)
    };

    let beam_stack_height_sp = compute_beam_stack_height_sp(config, max_beam_count)?;
    let extra_stack = (beam_stack_height_sp - config.beam_thickness_sp).max(0.0);
    let base_stem = config.min_stem_length_sp + extra_stack;
    let dir_sign = match input.stem_direction {
        StemDirection::Up => 1.0,
        StemDirection::Down => -1.0,
    };

    let mid_x = 0.5 * (first.x_sp + last.x_sp);
    let mut start_y_sp = first.staff_pos_sp + dir_sign * base_stem;
    let mut required_shift = 0.0f64;

    for note in &input.notes {
        let line_y = start_y_sp + clamped_slope * (note.x_sp - first.x_sp);
        let needed_y = note.staff_pos_sp + dir_sign * config.min_stem_length_sp;
        let shortfall = dir_sign * (needed_y - line_y);
        if shortfall > required_shift {
            required_shift = shortfall;
        }
    }
    start_y_sp += dir_sign * required_shift;

    if !start_y_sp.is_finite() || !mid_x.is_finite() {
        return Err(BeamTupletError::NonFiniteCoordinate(input.group_id));
    }

    let end_y_sp = start_y_sp + clamped_slope * dx;
    let mut stems = Vec::with_capacity(input.notes.len());
    let mut hash = fnv1a_update(FNV_OFFSET_BASIS, &input.group_id.to_le_bytes());
    hash = fnv1a_update(hash, &input.voice_id.to_le_bytes());
    hash = hash_f64(hash, clamped_slope);
    hash = hash_f64(hash, start_y_sp);
    hash = hash_f64(hash, end_y_sp);

    for note in &input.notes {
        let beam_y_sp = start_y_sp + clamped_slope * (note.x_sp - first.x_sp);
        let raw_len = (beam_y_sp - note.staff_pos_sp).abs();
        let clamped_to_min = raw_len <= config.min_stem_length_sp + REPEATED_PITCH_EPS_SP;
        let clamped_to_max = raw_len > config.max_stem_length_sp + REPEATED_PITCH_EPS_SP;
        let stem_length_sp = raw_len.min(config.max_stem_length_sp);
        hash = fnv1a_update(hash, &note.note_id.to_le_bytes());
        hash = hash_f64(hash, stem_length_sp);
        stems.push(ResolvedStem {
            note_id: note.note_id,
            x_sp: note.x_sp,
            notehead_y_sp: note.staff_pos_sp,
            beam_y_sp,
            stem_length_sp,
            clamped_to_min,
            clamped_to_max,
        });
    }

    Ok(BeamLayoutResult {
        group_id: input.group_id,
        voice_id: input.voice_id,
        stem_direction: input.stem_direction,
        raw_slope,
        clamped_slope,
        slope_reason,
        start_x_sp: first.x_sp,
        start_y_sp,
        end_x_sp: last.x_sp,
        end_y_sp,
        beam_stack_height_sp,
        stems,
        digest: hash,
    })
}

pub fn layout_tuplet_bracket(
    config: &BeamTupletSpecConfig,
    input: &TupletBracketInput,
) -> Result<TupletBracketResult, BeamTupletError> {
    config.validate()?;
    let ratio_text = format_tuplet_ratio(input.ratio)?;

    if !input.start_x_sp.is_finite() || !input.end_x_sp.is_finite() || !input.base_y_sp.is_finite()
    {
        return Err(BeamTupletError::NonFiniteCoordinate(input.tuplet_id));
    }
    if input.end_x_sp <= input.start_x_sp {
        return Err(BeamTupletError::NonIncreasingNoteX {
            note_id: input.tuplet_id,
            x_sp: input.end_x_sp,
        });
    }

    let visibility = if input.beam_fully_covers && input.obstacles.is_empty() {
        BracketVisibility::HideOnMatchingBeam
    } else {
        BracketVisibility::Show
    };

    let dir_sign = match input.placement {
        BracketPlacement::Above => 1.0,
        BracketPlacement::Below => -1.0,
    };

    let mut target_y = input.base_y_sp + dir_sign * config.bracket_clearance_sp;
    let mut avoided_obstacle_count = 0usize;

    let mut sorted_obstacles = input.obstacles.clone();
    sorted_obstacles.sort_by_key(|o| o.label_id);

    for obs in &sorted_obstacles {
        if !obs.min_x_sp.is_finite()
            || !obs.max_x_sp.is_finite()
            || !obs.min_y_sp.is_finite()
            || !obs.max_y_sp.is_finite()
            || obs.max_x_sp < obs.min_x_sp
            || obs.max_y_sp < obs.min_y_sp
        {
            return Err(BeamTupletError::InvalidObstacleBounds(obs.label_id));
        }
        let overlaps_x = obs.max_x_sp >= input.start_x_sp && obs.min_x_sp <= input.end_x_sp;
        if !overlaps_x {
            continue;
        }
        match input.placement {
            BracketPlacement::Above => {
                let required = obs.max_y_sp + config.bracket_clearance_sp;
                if target_y < required {
                    target_y = required;
                    avoided_obstacle_count += 1;
                }
            }
            BracketPlacement::Below => {
                let required = obs.min_y_sp - config.bracket_clearance_sp;
                if target_y > required {
                    target_y = required;
                    avoided_obstacle_count += 1;
                }
            }
        }
    }

    let avoidance_shift_sp =
        (target_y - (input.base_y_sp + dir_sign * config.bracket_clearance_sp)).abs();
    let hook_height_sp = match visibility {
        BracketVisibility::Show => config.bracket_hook_height_sp,
        BracketVisibility::HideOnMatchingBeam => 0.0,
    };

    let mut hash = fnv1a_update(FNV_OFFSET_BASIS, &input.tuplet_id.to_le_bytes());
    hash = fnv1a_update(hash, &input.voice_id.to_le_bytes());
    hash = fnv1a_update(hash, ratio_text.as_bytes());
    hash = hash_f64(hash, target_y);
    hash = hash_f64(hash, avoidance_shift_sp);
    hash = fnv1a_update(hash, &(avoided_obstacle_count as u64).to_le_bytes());

    Ok(TupletBracketResult {
        tuplet_id: input.tuplet_id,
        voice_id: input.voice_id,
        visibility,
        placement: input.placement,
        start_x_sp: input.start_x_sp,
        end_x_sp: input.end_x_sp,
        left_y_sp: target_y,
        right_y_sp: target_y,
        hook_height_sp,
        avoidance_shift_sp,
        avoided_obstacle_count,
        ratio_text,
        digest: hash,
    })
}

pub fn align_cross_voices(
    config: &BeamTupletSpecConfig,
    voice_a: &BeamLayoutResult,
    voice_b: &BeamLayoutResult,
    tick_anchors_a: &[(u64, f64)],
    tick_anchors_b: &[(u64, f64)],
) -> Result<CrossVoiceAlignmentReport, BeamTupletError> {
    config.validate()?;
    if tick_anchors_a.is_empty() || tick_anchors_b.is_empty() {
        return Err(BeamTupletError::EmptyCrossVoiceAnchors);
    }
    if voice_a.end_x_sp <= voice_a.start_x_sp || voice_b.end_x_sp <= voice_b.start_x_sp {
        return Err(BeamTupletError::CrossVoiceSpanInvalid);
    }

    let mut map_a = BTreeMap::new();
    for (tick, x_sp) in tick_anchors_a {
        if !x_sp.is_finite() {
            return Err(BeamTupletError::NonFiniteCoordinate(*tick));
        }
        if map_a.insert(*tick, *x_sp).is_some() {
            return Err(BeamTupletError::DuplicateTickAnchor(*tick));
        }
    }

    let mut map_b = BTreeMap::new();
    for (tick, x_sp) in tick_anchors_b {
        if !x_sp.is_finite() {
            return Err(BeamTupletError::NonFiniteCoordinate(*tick));
        }
        if map_b.insert(*tick, *x_sp).is_some() {
            return Err(BeamTupletError::DuplicateTickAnchor(*tick));
        }
    }

    let mut entries = Vec::new();
    let mut max_drift_sp = 0.0f64;
    let mut adjusted_count = 0usize;
    let mut collision_avoided_pairs = 0usize;
    let mut recommended_voice_gap_sp = config.cross_voice_gap_sp;

    let mut hash = fnv1a_update(FNV_OFFSET_BASIS, &voice_a.group_id.to_le_bytes());
    hash = fnv1a_update(hash, &voice_b.group_id.to_le_bytes());

    for (tick, x_a) in &map_a {
        if let Some(x_b) = map_b.get(tick) {
            let drift_sp = (x_a - x_b).abs();
            let needs_adjustment = drift_sp > config.align_tolerance_sp;
            if drift_sp > max_drift_sp {
                max_drift_sp = drift_sp;
            }
            if needs_adjustment {
                adjusted_count += 1;
            }
            let aligned_x_sp = 0.5 * (*x_a + *x_b);
            hash = fnv1a_update(hash, &tick.to_le_bytes());
            hash = hash_f64(hash, aligned_x_sp);
            hash = hash_f64(hash, drift_sp);
            entries.push(CrossVoiceAlignEntry {
                tick: *tick,
                voice_a_x_sp: *x_a,
                voice_b_x_sp: *x_b,
                aligned_x_sp,
                drift_sp,
                needs_adjustment,
            });
        }
    }

    let overlaps_x =
        voice_a.end_x_sp >= voice_b.start_x_sp && voice_b.end_x_sp >= voice_a.start_x_sp;
    if overlaps_x {
        let a_mid = 0.5 * (voice_a.start_y_sp + voice_a.end_y_sp);
        let b_mid = 0.5 * (voice_b.start_y_sp + voice_b.end_y_sp);
        let center_gap = (a_mid - b_mid).abs();
        let min_safe_gap = 0.5 * (voice_a.beam_stack_height_sp + voice_b.beam_stack_height_sp)
            + config.cross_voice_gap_sp;
        if center_gap < min_safe_gap {
            collision_avoided_pairs += 1;
            recommended_voice_gap_sp = min_safe_gap - center_gap + config.cross_voice_gap_sp;
        }
    }

    hash = fnv1a_update(hash, &(collision_avoided_pairs as u64).to_le_bytes());
    hash = hash_f64(hash, recommended_voice_gap_sp);

    Ok(CrossVoiceAlignmentReport {
        entries,
        max_drift_sp,
        adjusted_count,
        collision_avoided_pairs,
        recommended_voice_gap_sp,
        digest: hash,
    })
}

#[cfg(test)]
mod tests;
