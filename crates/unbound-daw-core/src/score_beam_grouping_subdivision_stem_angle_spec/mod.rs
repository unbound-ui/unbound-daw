use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_TICKS_PER_QUARTER: u32 = 480;
const DEFAULT_MAX_SLOPE: f64 = 0.50;
const DEFAULT_SLOPE_DAMPING: f64 = 0.65;
const DEFAULT_MIN_STEM_LENGTH_SPACES: f64 = 3.5;
const DEFAULT_BEAM_THICKNESS_SPACES: f64 = 0.5;
const DEFAULT_BEAM_GAP_SPACES: f64 = 0.25;
const DEFAULT_MIN_CLEARANCE_SPACES: f64 = 2.5;
const MAX_ALLOWED_SLOPE: f64 = 1.5;
const MAX_ALLOWED_DENOMINATOR: u16 = 64;
const MAX_BEAM_LEVEL: u8 = 4;
const FLOAT_EPSILON: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MeterKind {
    Simple,
    Compound,
    Irregular,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SecondaryBreakPolicy {
    BreakAtBeat,
    BreakAtSubGroup,
    KeepContinuous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RestBeamingPolicy {
    BreakAtRest,
    BeamOverShortRests,
    BeamOverAllRests,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BrokenBeamSide {
    None,
    LeftHook,
    RightHook,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NotationItemKind {
    Note,
    Rest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, BeamSpecError> {
        if numerator == 0 {
            return Err(BeamSpecError::InvalidTimeSignature(
                "拍号分子必须大于零".to_string(),
            ));
        }
        if denominator == 0
            || denominator > MAX_ALLOWED_DENOMINATOR
            || !denominator.is_power_of_two()
        {
            return Err(BeamSpecError::InvalidTimeSignature(
                "拍号分母必须为 1 至 64 之间的 2 的幂".to_string(),
            ));
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn meter_kind(self) -> MeterKind {
        if self.numerator >= 6 && self.numerator.is_multiple_of(3) && self.denominator >= 8 {
            MeterKind::Compound
        } else if matches!(self.numerator, 5 | 7 | 11 | 13) && self.denominator >= 4 {
            MeterKind::Irregular
        } else if self.numerator.is_multiple_of(2) || self.numerator == 3 {
            MeterKind::Simple
        } else {
            MeterKind::Irregular
        }
    }

    pub fn default_group_units(self) -> Vec<u16> {
        match (self.numerator, self.denominator) {
            (4, 4) => vec![2, 2],
            (2, 2) => vec![1, 1],
            (6, 8) => vec![3, 3],
            (9, 8) => vec![3, 3, 3],
            (12, 8) => vec![3, 3, 3, 3],
            (6, 4) => vec![3, 3],
            (5, 8) => vec![3, 2],
            (7, 8) => vec![2, 2, 3],
            (5, 4) => vec![3, 2],
            (7, 4) => vec![2, 2, 3],
            (11, 8) => vec![3, 3, 3, 2],
            (3, 8) => vec![3],
            (3, 4) => vec![3],
            _ => match self.meter_kind() {
                MeterKind::Compound => vec![3; usize::from(self.numerator / 3)],
                MeterKind::Simple => vec![1; usize::from(self.numerator)],
                MeterKind::Irregular => {
                    let mut groups = Vec::new();
                    let mut remaining = self.numerator;
                    while remaining > 3 {
                        groups.push(2);
                        remaining -= 2;
                    }
                    if remaining > 0 {
                        groups.push(remaining);
                    }
                    groups
                }
            },
        }
    }

    pub fn measure_ticks(self, ticks_per_quarter: u32) -> Result<u32, BeamSpecError> {
        if ticks_per_quarter == 0 {
            return Err(BeamSpecError::InvalidTicksPerQuarter(
                "每四分音符 Tick 数必须大于零".to_string(),
            ));
        }
        let numerator = u64::from(self.numerator);
        let denominator = u64::from(self.denominator);
        let quarter_ticks = u64::from(ticks_per_quarter) * 4;
        let total = quarter_ticks * numerator / denominator;
        u32::try_from(total)
            .map_err(|_| BeamSpecError::NumericOverflow("小节总 Tick 数超出表示范围".to_string()))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamLayoutConfig {
    pub ticks_per_quarter: u32,
    pub time_signature: TimeSignature,
    pub custom_groups: Option<Vec<u16>>,
    pub secondary_break_policy: SecondaryBreakPolicy,
    pub rest_policy: RestBeamingPolicy,
    pub max_bridged_rest_ticks: u32,
    pub max_slope: f64,
    pub slope_damping: f64,
    pub min_stem_length_spaces: f64,
    pub beam_thickness_spaces: f64,
    pub beam_gap_spaces: f64,
    pub min_clearance_spaces: f64,
    pub force_direction: Option<StemDirection>,
    pub snap_stem_to_middle_line: bool,
}

impl Default for BeamLayoutConfig {
    fn default() -> Self {
        Self {
            ticks_per_quarter: DEFAULT_TICKS_PER_QUARTER,
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            custom_groups: None,
            secondary_break_policy: SecondaryBreakPolicy::BreakAtBeat,
            rest_policy: RestBeamingPolicy::BreakAtRest,
            max_bridged_rest_ticks: DEFAULT_TICKS_PER_QUARTER / 2,
            max_slope: DEFAULT_MAX_SLOPE,
            slope_damping: DEFAULT_SLOPE_DAMPING,
            min_stem_length_spaces: DEFAULT_MIN_STEM_LENGTH_SPACES,
            beam_thickness_spaces: DEFAULT_BEAM_THICKNESS_SPACES,
            beam_gap_spaces: DEFAULT_BEAM_GAP_SPACES,
            min_clearance_spaces: DEFAULT_MIN_CLEARANCE_SPACES,
            force_direction: None,
            snap_stem_to_middle_line: true,
        }
    }
}

impl BeamLayoutConfig {
    pub fn validate(&self) -> Result<(), BeamSpecError> {
        let _ = TimeSignature::new(
            self.time_signature.numerator,
            self.time_signature.denominator,
        )?;
        if self.ticks_per_quarter == 0 {
            return Err(BeamSpecError::InvalidTicksPerQuarter(
                "每四分音符 Tick 数必须大于零".to_string(),
            ));
        }
        if let Some(groups) = &self.custom_groups {
            if groups.is_empty() {
                return Err(BeamSpecError::InvalidCustomGrouping(
                    "自定义符杠分组不能为空".to_string(),
                ));
            }
            let mut sum: u32 = 0;
            for unit in groups {
                if *unit == 0 {
                    return Err(BeamSpecError::InvalidCustomGrouping(
                        "自定义符杠分组中的拍数必须大于零".to_string(),
                    ));
                }
                sum += u32::from(*unit);
            }
            if sum != u32::from(self.time_signature.numerator) {
                return Err(BeamSpecError::InvalidCustomGrouping(
                    "自定义符杠分组总和必须等于拍号分子".to_string(),
                ));
            }
        }
        if !self.max_slope.is_finite()
            || self.max_slope <= 0.0
            || self.max_slope > MAX_ALLOWED_SLOPE
        {
            return Err(BeamSpecError::InvalidSlopeParameter(
                "最大符干斜率必须位于 (0, 1.5] 区间内".to_string(),
            ));
        }
        if !self.slope_damping.is_finite() || self.slope_damping < 0.0 || self.slope_damping > 1.0 {
            return Err(BeamSpecError::InvalidSlopeParameter(
                "符杠斜率阻尼系数必须位于 [0, 1] 区间内".to_string(),
            ));
        }
        if !self.min_stem_length_spaces.is_finite() || self.min_stem_length_spaces <= 0.0 {
            return Err(BeamSpecError::InvalidStemParameter(
                "最小符干长度必须大于零".to_string(),
            ));
        }
        if !self.beam_thickness_spaces.is_finite() || self.beam_thickness_spaces <= 0.0 {
            return Err(BeamSpecError::InvalidStemParameter(
                "符杠线宽必须大于零".to_string(),
            ));
        }
        if !self.beam_gap_spaces.is_finite() || self.beam_gap_spaces < 0.0 {
            return Err(BeamSpecError::InvalidStemParameter(
                "符杠间距不能为负数".to_string(),
            ));
        }
        if !self.min_clearance_spaces.is_finite() || self.min_clearance_spaces <= 0.0 {
            return Err(BeamSpecError::InvalidStemParameter(
                "符头与符杠最小避让间距必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn effective_group_units(&self) -> Vec<u16> {
        match &self.custom_groups {
            Some(groups) => groups.clone(),
            None => self.time_signature.default_group_units(),
        }
    }

    pub fn group_boundaries_ticks(&self) -> Result<Vec<(u32, u32)>, BeamSpecError> {
        self.validate()?;
        let measure_ticks = self.time_signature.measure_ticks(self.ticks_per_quarter)?;
        let unit_ticks =
            u64::from(self.ticks_per_quarter) * 4 / u64::from(self.time_signature.denominator);
        if unit_ticks == 0 {
            return Err(BeamSpecError::InvalidTicksPerQuarter(
                "拍号单位对应的 Tick 数过小".to_string(),
            ));
        }
        let groups = self.effective_group_units();
        let mut cursor: u64 = 0;
        let mut result = Vec::with_capacity(groups.len());
        for (idx, unit) in groups.iter().enumerate() {
            let start = u32::try_from(cursor)
                .map_err(|_| BeamSpecError::NumericOverflow("分组起始 Tick 溢出".to_string()))?;
            let end_raw = if idx + 1 == groups.len() {
                u64::from(measure_ticks)
            } else {
                cursor + unit_ticks * u64::from(*unit)
            };
            let end = u32::try_from(end_raw)
                .map_err(|_| BeamSpecError::NumericOverflow("分组结束 Tick 溢出".to_string()))?;
            result.push((start, end));
            cursor = end_raw;
        }
        Ok(result)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamInputItem {
    pub index: usize,
    pub voice: u16,
    pub start_tick: u32,
    pub duration_ticks: u32,
    pub kind: NotationItemKind,
    pub staff_position: i32,
    pub x_spaces: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeamSegment {
    pub level: u8,
    pub start_item_index: usize,
    pub end_item_index: usize,
    pub hook_side: BrokenBeamSide,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamGeometry {
    pub direction: StemDirection,
    pub raw_slope: f64,
    pub clamped_slope: f64,
    pub slope_clamped: bool,
    pub primary_start_y_spaces: f64,
    pub primary_end_y_spaces: f64,
    pub collisions_prevented: usize,
    pub per_note_stem_lengths: BTreeMap<usize, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamGroupLayout {
    pub group_id: usize,
    pub voice: u16,
    pub meter_group_index: usize,
    pub item_indices: Vec<usize>,
    pub note_indices: Vec<usize>,
    pub bridged_rest_count: usize,
    pub max_level: u8,
    pub segments: Vec<BeamSegment>,
    pub geometry: BeamGeometry,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamEngravingReport {
    pub meter_kind: MeterKind,
    pub measure_ticks: u32,
    pub groups: Vec<BeamGroupLayout>,
    pub group_count_by_voice: BTreeMap<u16, usize>,
    pub levels_used: BTreeSet<u8>,
    pub clamped_group_count: usize,
    pub collision_adjusted_count: usize,
    pub bridged_rest_count: usize,
    pub hook_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeamSpecError {
    InvalidTimeSignature(String),
    InvalidTicksPerQuarter(String),
    InvalidCustomGrouping(String),
    InvalidSlopeParameter(String),
    InvalidStemParameter(String),
    InvalidInputItem(String),
    NumericOverflow(String),
}

impl fmt::Display for BeamSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeSignature(msg) => write!(f, "拍号参数无效：{msg}"),
            Self::InvalidTicksPerQuarter(msg) => write!(f, "Tick 分辨率无效：{msg}"),
            Self::InvalidCustomGrouping(msg) => write!(f, "自定义分组无效：{msg}"),
            Self::InvalidSlopeParameter(msg) => write!(f, "斜率参数无效：{msg}"),
            Self::InvalidStemParameter(msg) => write!(f, "符干参数无效：{msg}"),
            Self::InvalidInputItem(msg) => write!(f, "输入音符项无效：{msg}"),
            Self::NumericOverflow(msg) => write!(f, "数值计算溢出：{msg}"),
        }
    }
}

impl std::error::Error for BeamSpecError {}

pub fn beam_count_for_duration(duration_ticks: u32, ticks_per_quarter: u32) -> u8 {
    if duration_ticks == 0 || ticks_per_quarter == 0 {
        return 0;
    }
    let ratio = u64::from(ticks_per_quarter) / u64::from(duration_ticks);
    if duration_ticks >= ticks_per_quarter {
        0
    } else if ratio <= 2 {
        1
    } else if ratio <= 4 {
        2
    } else if ratio <= 8 {
        3
    } else {
        MAX_BEAM_LEVEL
    }
}

pub fn resolve_stem_direction(
    notes: &[&BeamInputItem],
    force_direction: Option<StemDirection>,
) -> StemDirection {
    if let Some(dir) = force_direction {
        return dir;
    }
    let mut farthest_abs: i32 = -1;
    let mut farthest_pos: i32 = 0;
    let mut signed_sum: i64 = 0;
    for note in notes {
        let abs_pos = note.staff_position.saturating_abs();
        if abs_pos > farthest_abs {
            farthest_abs = abs_pos;
            farthest_pos = note.staff_position;
        }
        signed_sum += i64::from(note.staff_position);
    }
    if farthest_abs > 0 {
        if farthest_pos > 0 {
            StemDirection::Down
        } else if farthest_pos < 0 {
            StemDirection::Up
        } else if signed_sum >= 0 {
            StemDirection::Down
        } else {
            StemDirection::Up
        }
    } else {
        StemDirection::Down
    }
}

fn staff_pos_to_spaces(staff_position: i32) -> f64 {
    f64::from(staff_position) * 0.5
}

fn is_concave_contour(notes: &[&BeamInputItem], direction: StemDirection) -> bool {
    if notes.len() < 3 {
        return false;
    }
    let first = notes[0].staff_position;
    let last = notes[notes.len() - 1].staff_position;
    let mut has_outer_extreme = false;
    for note in &notes[1..notes.len() - 1] {
        match direction {
            StemDirection::Up => {
                if note.staff_position > first && note.staff_position > last {
                    has_outer_extreme = true;
                    break;
                }
            }
            StemDirection::Down => {
                if note.staff_position < first && note.staff_position < last {
                    has_outer_extreme = true;
                    break;
                }
            }
        }
    }
    has_outer_extreme
}

fn compute_beam_geometry(
    notes: &[&BeamInputItem],
    max_level: u8,
    config: &BeamLayoutConfig,
) -> Result<BeamGeometry, BeamSpecError> {
    if notes.len() < 2 {
        return Err(BeamSpecError::InvalidInputItem(
            "计算符杠几何至少需要两个音符".to_string(),
        ));
    }
    let first = notes[0];
    let last = notes[notes.len() - 1];
    let dx = last.x_spaces - first.x_spaces;
    if !dx.is_finite() || dx <= FLOAT_EPSILON {
        return Err(BeamSpecError::InvalidInputItem(
            "符杠组内音符的横向坐标必须严格递增".to_string(),
        ));
    }

    let direction = resolve_stem_direction(notes, config.force_direction);
    let first_y = staff_pos_to_spaces(first.staff_position);
    let last_y = staff_pos_to_spaces(last.staff_position);
    let raw_slope = if is_concave_contour(notes, direction) {
        0.0
    } else {
        (last_y - first_y) / dx
    };

    let damped_slope = raw_slope * config.slope_damping;
    let clamped_slope = damped_slope.clamp(-config.max_slope, config.max_slope);
    let slope_clamped = (raw_slope.abs() - config.max_slope) > FLOAT_EPSILON
        && (damped_slope.abs() - config.max_slope) > FLOAT_EPSILON;

    let extra_beam_depth = if max_level > 2 {
        f64::from(max_level - 2) * (config.beam_thickness_spaces + config.beam_gap_spaces)
    } else {
        0.0
    };
    let required_stem = config.min_stem_length_spaces + extra_beam_depth;
    let sign = match direction {
        StemDirection::Up => 1.0,
        StemDirection::Down => -1.0,
    };

    let mut base_start_y = first_y + sign * required_stem;
    if config.snap_stem_to_middle_line {
        let mid_candidate = 0.0;
        let reach_start = (base_start_y - first_y) * sign;
        if reach_start < required_stem {
            base_start_y = first_y + sign * required_stem;
        }
        if (mid_candidate - first_y) * sign > reach_start {
            base_start_y = mid_candidate;
        }
    }

    let mut max_deficit = 0.0;
    let mut collisions_prevented = 0usize;
    let inner_depth = if max_level > 1 {
        f64::from(max_level - 1) * (config.beam_thickness_spaces + config.beam_gap_spaces)
    } else {
        0.0
    };

    for note in notes {
        let note_y = staff_pos_to_spaces(note.staff_position);
        let beam_y = base_start_y + clamped_slope * (note.x_spaces - first.x_spaces);
        let stem_len = (beam_y - note_y) * sign;
        let inner_clearance = stem_len - inner_depth;

        let stem_deficit = required_stem - stem_len;
        let clearance_deficit = config.min_clearance_spaces - inner_clearance;
        let deficit = stem_deficit.max(clearance_deficit);
        if deficit > FLOAT_EPSILON {
            collisions_prevented += 1;
            if deficit > max_deficit {
                max_deficit = deficit;
            }
        }
    }

    let primary_start_y_spaces = base_start_y + sign * max_deficit;
    let primary_end_y_spaces = primary_start_y_spaces + clamped_slope * dx;

    let mut per_note_stem_lengths = BTreeMap::new();
    for note in notes {
        let note_y = staff_pos_to_spaces(note.staff_position);
        let beam_y = primary_start_y_spaces + clamped_slope * (note.x_spaces - first.x_spaces);
        let stem_len = (beam_y - note_y) * sign;
        per_note_stem_lengths.insert(note.index, stem_len);
    }

    Ok(BeamGeometry {
        direction,
        raw_slope,
        clamped_slope,
        slope_clamped,
        primary_start_y_spaces,
        primary_end_y_spaces,
        collisions_prevented,
        per_note_stem_lengths,
    })
}

fn subdivide_unit_ticks(config: &BeamLayoutConfig) -> u32 {
    match config.secondary_break_policy {
        SecondaryBreakPolicy::KeepContinuous => u32::MAX,
        SecondaryBreakPolicy::BreakAtBeat => config.ticks_per_quarter,
        SecondaryBreakPolicy::BreakAtSubGroup => {
            if config.time_signature.meter_kind() == MeterKind::Compound {
                config.ticks_per_quarter.saturating_mul(3) / 2
            } else {
                config.ticks_per_quarter / 2
            }
        }
    }
}

fn build_beam_segments(
    group_notes: &[&BeamInputItem],
    max_level: u8,
    config: &BeamLayoutConfig,
) -> (Vec<BeamSegment>, usize) {
    let mut segments = Vec::new();
    let mut hook_count = 0usize;
    if group_notes.len() < 2 || max_level == 0 {
        return (segments, hook_count);
    }

    let first_idx = group_notes[0].index;
    let last_idx = group_notes[group_notes.len() - 1].index;
    segments.push(BeamSegment {
        level: 1,
        start_item_index: first_idx,
        end_item_index: last_idx,
        hook_side: BrokenBeamSide::None,
    });

    let sub_unit = subdivide_unit_ticks(config);

    for level in 2..=max_level {
        let mut pos = 0usize;
        while pos < group_notes.len() {
            let item = group_notes[pos];
            if beam_count_for_duration(item.duration_ticks, config.ticks_per_quarter) < level {
                pos += 1;
                continue;
            }
            let run_start = pos;
            let bucket = if sub_unit == u32::MAX || sub_unit == 0 {
                0
            } else {
                item.start_tick / sub_unit
            };
            let mut run_end = pos;
            while run_end + 1 < group_notes.len() {
                let next_item = group_notes[run_end + 1];
                let next_level =
                    beam_count_for_duration(next_item.duration_ticks, config.ticks_per_quarter);
                let next_bucket = if sub_unit == u32::MAX || sub_unit == 0 {
                    0
                } else {
                    next_item.start_tick / sub_unit
                };
                if next_level >= level && next_bucket == bucket {
                    run_end += 1;
                } else {
                    break;
                }
            }

            if run_start == run_end {
                let hook_side = if run_start == 0 {
                    BrokenBeamSide::RightHook
                } else if run_start + 1 == group_notes.len() {
                    BrokenBeamSide::LeftHook
                } else {
                    let prev_level = beam_count_for_duration(
                        group_notes[run_start - 1].duration_ticks,
                        config.ticks_per_quarter,
                    );
                    let next_level = beam_count_for_duration(
                        group_notes[run_start + 1].duration_ticks,
                        config.ticks_per_quarter,
                    );
                    if next_level > prev_level {
                        BrokenBeamSide::RightHook
                    } else {
                        BrokenBeamSide::LeftHook
                    }
                };
                hook_count += 1;
                segments.push(BeamSegment {
                    level,
                    start_item_index: group_notes[run_start].index,
                    end_item_index: group_notes[run_start].index,
                    hook_side,
                });
            } else {
                segments.push(BeamSegment {
                    level,
                    start_item_index: group_notes[run_start].index,
                    end_item_index: group_notes[run_end].index,
                    hook_side: BrokenBeamSide::None,
                });
            }
            pos = run_end + 1;
        }
    }

    (segments, hook_count)
}

fn find_group_index(boundaries: &[(u32, u32)], tick: u32) -> Option<usize> {
    boundaries
        .iter()
        .position(|(start, end)| tick >= *start && tick < *end)
}

fn flush_candidate_group(
    candidate: &mut Vec<&BeamInputItem>,
    voice: u16,
    meter_group_index: usize,
    next_group_id: &mut usize,
    config: &BeamLayoutConfig,
    report: &mut BeamEngravingReport,
) -> Result<(), BeamSpecError> {
    while matches!(candidate.first(), Some(item) if item.kind == NotationItemKind::Rest) {
        candidate.remove(0);
    }
    while matches!(candidate.last(), Some(item) if item.kind == NotationItemKind::Rest) {
        candidate.pop();
    }

    let note_refs: Vec<&BeamInputItem> = candidate
        .iter()
        .copied()
        .filter(|item| item.kind == NotationItemKind::Note)
        .collect();
    if note_refs.len() < 2 {
        candidate.clear();
        return Ok(());
    }

    let bridged_rests = candidate
        .iter()
        .filter(|item| item.kind == NotationItemKind::Rest)
        .count();

    let mut max_level: u8 = 0;
    for note in &note_refs {
        let lvl = beam_count_for_duration(note.duration_ticks, config.ticks_per_quarter);
        if lvl > max_level {
            max_level = lvl;
        }
    }

    let geometry = compute_beam_geometry(&note_refs, max_level, config)?;
    let (segments, hooks) = build_beam_segments(&note_refs, max_level, config);

    for seg in &segments {
        report.levels_used.insert(seg.level);
    }
    if geometry.slope_clamped {
        report.clamped_group_count += 1;
    }
    if geometry.collisions_prevented > 0 {
        report.collision_adjusted_count += 1;
    }
    report.bridged_rest_count += bridged_rests;
    report.hook_count += hooks;
    *report.group_count_by_voice.entry(voice).or_insert(0) += 1;

    let group_id = *next_group_id;
    *next_group_id += 1;
    report.groups.push(BeamGroupLayout {
        group_id,
        voice,
        meter_group_index,
        item_indices: candidate.iter().map(|i| i.index).collect(),
        note_indices: note_refs.iter().map(|i| i.index).collect(),
        bridged_rest_count: bridged_rests,
        max_level,
        segments,
        geometry,
    });

    candidate.clear();
    Ok(())
}

pub fn plan_measure_beams(
    items: &[BeamInputItem],
    config: &BeamLayoutConfig,
) -> Result<BeamEngravingReport, BeamSpecError> {
    config.validate()?;
    let measure_ticks = config
        .time_signature
        .measure_ticks(config.ticks_per_quarter)?;
    let boundaries = config.group_boundaries_ticks()?;

    let mut by_voice: BTreeMap<u16, Vec<&BeamInputItem>> = BTreeMap::new();
    for item in items {
        if item.duration_ticks == 0 {
            return Err(BeamSpecError::InvalidInputItem(
                "音符或休止符时值必须大于零".to_string(),
            ));
        }
        if !item.x_spaces.is_finite() {
            return Err(BeamSpecError::InvalidInputItem(
                "音符横向坐标必须为有限数值".to_string(),
            ));
        }
        if item.start_tick >= measure_ticks {
            return Err(BeamSpecError::InvalidInputItem(
                "音符起始 Tick 超出小节范围".to_string(),
            ));
        }
        by_voice.entry(item.voice).or_default().push(item);
    }

    let mut report = BeamEngravingReport {
        meter_kind: config.time_signature.meter_kind(),
        measure_ticks,
        groups: Vec::new(),
        group_count_by_voice: BTreeMap::new(),
        levels_used: BTreeSet::new(),
        clamped_group_count: 0,
        collision_adjusted_count: 0,
        bridged_rest_count: 0,
        hook_count: 0,
    };

    let mut next_group_id = 0usize;

    for (voice, mut voice_items) in by_voice {
        voice_items.sort_by(|a, b| {
            a.start_tick
                .cmp(&b.start_tick)
                .then_with(|| a.index.cmp(&b.index))
        });

        let mut current_bucket: Option<usize> = None;
        let mut candidate: Vec<&BeamInputItem> = Vec::new();

        for item in voice_items {
            let Some(bucket) = find_group_index(&boundaries, item.start_tick) else {
                continue;
            };
            if current_bucket != Some(bucket) {
                if let Some(prev_bucket) = current_bucket {
                    flush_candidate_group(
                        &mut candidate,
                        voice,
                        prev_bucket,
                        &mut next_group_id,
                        config,
                        &mut report,
                    )?;
                }
                current_bucket = Some(bucket);
            }

            let level = beam_count_for_duration(item.duration_ticks, config.ticks_per_quarter);
            match item.kind {
                NotationItemKind::Note => {
                    if level == 0 {
                        flush_candidate_group(
                            &mut candidate,
                            voice,
                            bucket,
                            &mut next_group_id,
                            config,
                            &mut report,
                        )?;
                    } else {
                        candidate.push(item);
                    }
                }
                NotationItemKind::Rest => match config.rest_policy {
                    RestBeamingPolicy::BreakAtRest => {
                        flush_candidate_group(
                            &mut candidate,
                            voice,
                            bucket,
                            &mut next_group_id,
                            config,
                            &mut report,
                        )?;
                    }
                    RestBeamingPolicy::BeamOverShortRests => {
                        if item.duration_ticks <= config.max_bridged_rest_ticks && level > 0 {
                            candidate.push(item);
                        } else {
                            flush_candidate_group(
                                &mut candidate,
                                voice,
                                bucket,
                                &mut next_group_id,
                                config,
                                &mut report,
                            )?;
                        }
                    }
                    RestBeamingPolicy::BeamOverAllRests => {
                        if !candidate.is_empty() {
                            candidate.push(item);
                        }
                    }
                },
            }
        }

        if let Some(prev_bucket) = current_bucket {
            flush_candidate_group(
                &mut candidate,
                voice,
                prev_bucket,
                &mut next_group_id,
                config,
                &mut report,
            )?;
        }
    }

    Ok(report)
}

pub fn format_beam_report_summary(report: &BeamEngravingReport) -> String {
    let meter_label = match report.meter_kind {
        MeterKind::Simple => "单拍子",
        MeterKind::Compound => "复合拍子",
        MeterKind::Irregular => "不规则拍子",
    };
    format!(
        "节拍类型={meter_label} 小节Tick={} 符杠组={} 斜率钳位={} 防碰撞调整={} 跨休止符={} 勾杠={}",
        report.measure_ticks,
        report.groups.len(),
        report.clamped_group_count,
        report.collision_adjusted_count,
        report.bridged_rest_count,
        report.hook_count
    )
}

#[cfg(test)]
mod tests;
