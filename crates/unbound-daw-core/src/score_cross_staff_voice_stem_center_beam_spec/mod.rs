use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_STAFF_LINES: u8 = 5;
const DEFAULT_STAFF_SPACE_PT: f64 = 7.0;
const DEFAULT_INTER_STAFF_GAP_SP: f64 = 6.0;
const DEFAULT_BEAM_THICKNESS_SP: f64 = 0.5;
const DEFAULT_BEAM_GAP_SP: f64 = 0.25;
const DEFAULT_MIN_STEM_LENGTH_SP: f64 = 2.5;
const DEFAULT_PREFERRED_STEM_LENGTH_SP: f64 = 3.5;
const DEFAULT_MAX_STEM_LENGTH_SP: f64 = 8.5;
const DEFAULT_MAX_SLOPE_RATIO: f64 = 0.14;
const DEFAULT_NOTEHEAD_RADIUS_SP: f64 = 0.55;
const DEFAULT_STEM_THICKNESS_SP: f64 = 0.12;
const DEFAULT_STEM_ATTACH_X_OFFSET_SP: f64 = 0.52;
const DEFAULT_STUB_LENGTH_SP: f64 = 1.05;
const DEFAULT_MIN_NOTEHEAD_CLEARANCE_SP: f64 = 0.85;
const DEFAULT_COLLISION_AVOID_MARGIN_SP: f64 = 0.35;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const MAX_BEAM_LEVEL: u8 = 6;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StaffSide {
    Upper,
    Lower,
}

impl StaffSide {
    pub fn label_zh(self) -> &'static str {
        match self {
            StaffSide::Upper => "上谱表",
            StaffSide::Lower => "下谱表",
        }
    }

    pub fn musicxml_staff_number(self) -> u8 {
        match self {
            StaffSide::Upper => 1,
            StaffSide::Lower => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirection {
    Up,
    Down,
}

impl StemDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            StemDirection::Up => "向上",
            StemDirection::Down => "向下",
        }
    }

    pub fn musicxml_stem(self) -> &'static str {
        match self {
            StemDirection::Up => "up",
            StemDirection::Down => "down",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeamPositionMode {
    CenteredBetweenStaves,
    BiasedTowardUpper,
    BiasedTowardLower,
    DynamicMeanMidpoint,
    ManualOffset,
}

impl BeamPositionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            BeamPositionMode::CenteredBetweenStaves => "双谱表居中",
            BeamPositionMode::BiasedTowardUpper => "偏向上谱表",
            BeamPositionMode::BiasedTowardLower => "偏向下谱表",
            BeamPositionMode::DynamicMeanMidpoint => "动态质心中点",
            BeamPositionMode::ManualOffset => "手动偏移",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BevelSlopePolicy {
    FlatHorizontal,
    GentleBoundedSlope,
    FollowContourClamped,
}

impl BevelSlopePolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            BevelSlopePolicy::FlatHorizontal => "水平符杠",
            BevelSlopePolicy::GentleBoundedSlope => "受限柔和斜率",
            BevelSlopePolicy::FollowContourClamped => "跟随轮廓钳制",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubdivisionPolicy {
    PrimaryCenteredSecondaryOuter,
    AllCenteredSymmetric,
    StackedTowardNotehead,
}

impl SubdivisionPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            SubdivisionPolicy::PrimaryCenteredSecondaryOuter => "主杠居中次杠外展",
            SubdivisionPolicy::AllCenteredSymmetric => "全部符杠对称居中",
            SubdivisionPolicy::StackedTowardNotehead => "次级符杠朝音符堆叠",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CollisionKind {
    NoteheadOverlap,
    StemTooShort,
    StemTooLong,
    ObstacleOverlap,
    SlopeExceeded,
    BeamOutOfCorridor,
}

impl CollisionKind {
    pub fn code(self) -> &'static str {
        match self {
            CollisionKind::NoteheadOverlap => "NOTEHEAD_OVERLAP",
            CollisionKind::StemTooShort => "STEM_TOO_SHORT",
            CollisionKind::StemTooLong => "STEM_TOO_LONG",
            CollisionKind::ObstacleOverlap => "OBSTACLE_OVERLAP",
            CollisionKind::SlopeExceeded => "SLOPE_EXCEEDED",
            CollisionKind::BeamOutOfCorridor => "BEAM_OUT_OF_CORRIDOR",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            CollisionKind::NoteheadOverlap => "符杠与符头重叠",
            CollisionKind::StemTooShort => "符干过短",
            CollisionKind::StemTooLong => "符干过长",
            CollisionKind::ObstacleOverlap => "符杠与避让框重叠",
            CollisionKind::SlopeExceeded => "符杠斜率超限",
            CollisionKind::BeamOutOfCorridor => "符杠越出谱间走廊",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CollisionSeverity {
    Warning,
    Error,
}

impl CollisionSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            CollisionSeverity::Warning => "警告",
            CollisionSeverity::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeamSpecError {
    InvalidStaffLines(u8),
    InvalidMetricValue {
        field: String,
        detail: String,
    },
    InvalidConfigValue {
        field: String,
        detail: String,
    },
    EmptyNoteGroup(u64),
    TooFewColumns {
        group_id: u64,
        column_count: usize,
    },
    DuplicateNoteId {
        group_id: u64,
        note_id: u64,
    },
    InvalidBeamLevel {
        note_id: u64,
        level: u8,
    },
    NonFiniteCoordinate {
        target: String,
        field: String,
    },
    NonMonotonicTicks {
        group_id: u64,
        prev_tick: u64,
        next_tick: u64,
    },
    InvalidObstacleBox {
        obstacle_id: String,
        detail: String,
    },
    ZeroDurationNote {
        note_id: u64,
    },
}

impl BeamSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            BeamSpecError::InvalidStaffLines(lines) => {
                format!("谱线数量非法：{lines}，合法范围为 2 到 9")
            }
            BeamSpecError::InvalidMetricValue { field, detail } => {
                format!("大谱表度量字段「{field}」非法：{detail}")
            }
            BeamSpecError::InvalidConfigValue { field, detail } => {
                format!("符杠排布配置字段「{field}」非法：{detail}")
            }
            BeamSpecError::EmptyNoteGroup(group_id) => {
                format!("符杠分组 {group_id} 不包含任何音符")
            }
            BeamSpecError::TooFewColumns {
                group_id,
                column_count,
            } => {
                format!("符杠分组 {group_id} 的时间列数量不足：{column_count}，至少需要 2 列")
            }
            BeamSpecError::DuplicateNoteId { group_id, note_id } => {
                format!("符杠分组 {group_id} 存在重复音符编号：{note_id}")
            }
            BeamSpecError::InvalidBeamLevel { note_id, level } => {
                format!("音符 {note_id} 的符杠层级非法：{level}，合法范围为 1 到 {MAX_BEAM_LEVEL}")
            }
            BeamSpecError::NonFiniteCoordinate { target, field } => {
                format!("对象「{target}」的坐标字段「{field}」包含非有限数值")
            }
            BeamSpecError::NonMonotonicTicks {
                group_id,
                prev_tick,
                next_tick,
            } => {
                format!("符杠分组 {group_id} 的时值刻度未递增：{prev_tick} -> {next_tick}")
            }
            BeamSpecError::InvalidObstacleBox {
                obstacle_id,
                detail,
            } => {
                format!("避让框「{obstacle_id}」范围非法：{detail}")
            }
            BeamSpecError::ZeroDurationNote { note_id } => {
                format!("音符 {note_id} 的持续刻度必须大于 0")
            }
        }
    }
}

impl fmt::Display for BeamSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for BeamSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct GrandStaffMetrics {
    pub staff_space_pt: f64,
    pub staff_lines: u8,
    pub inter_staff_gap_sp: f64,
}

impl GrandStaffMetrics {
    pub fn standard_piano() -> Self {
        Self {
            staff_space_pt: DEFAULT_STAFF_SPACE_PT,
            staff_lines: DEFAULT_STAFF_LINES,
            inter_staff_gap_sp: DEFAULT_INTER_STAFF_GAP_SP,
        }
    }

    pub fn validate(&self) -> Result<(), BeamSpecError> {
        if !(2..=9).contains(&self.staff_lines) {
            return Err(BeamSpecError::InvalidStaffLines(self.staff_lines));
        }
        if !self.staff_space_pt.is_finite() || self.staff_space_pt <= 0.0 {
            return Err(BeamSpecError::InvalidMetricValue {
                field: "staff_space_pt".to_string(),
                detail: "必须为大于 0 的有限数值".to_string(),
            });
        }
        if !self.inter_staff_gap_sp.is_finite() || self.inter_staff_gap_sp < 2.0 {
            return Err(BeamSpecError::InvalidMetricValue {
                field: "inter_staff_gap_sp".to_string(),
                detail: "必须为不小于 2.0 谱间的有限数值".to_string(),
            });
        }
        Ok(())
    }

    pub fn staff_height_sp(&self) -> f64 {
        f64::from(self.staff_lines.saturating_sub(1))
    }

    pub fn upper_staff_top_y_sp(&self) -> f64 {
        0.0
    }

    pub fn upper_staff_middle_y_sp(&self) -> f64 {
        self.staff_height_sp() * 0.5
    }

    pub fn upper_staff_bottom_y_sp(&self) -> f64 {
        self.staff_height_sp()
    }

    pub fn lower_staff_top_y_sp(&self) -> f64 {
        self.upper_staff_bottom_y_sp() + self.inter_staff_gap_sp
    }

    pub fn lower_staff_middle_y_sp(&self) -> f64 {
        self.lower_staff_top_y_sp() + self.staff_height_sp() * 0.5
    }

    pub fn lower_staff_bottom_y_sp(&self) -> f64 {
        self.lower_staff_top_y_sp() + self.staff_height_sp()
    }

    pub fn center_gap_midpoint_y_sp(&self) -> f64 {
        self.upper_staff_bottom_y_sp() + self.inter_staff_gap_sp * 0.5
    }

    pub fn notehead_center_y_sp(&self, side: StaffSide, diatonic_step_from_middle: i32) -> f64 {
        let middle = match side {
            StaffSide::Upper => self.upper_staff_middle_y_sp(),
            StaffSide::Lower => self.lower_staff_middle_y_sp(),
        };
        middle - (f64::from(diatonic_step_from_middle) * 0.5)
    }

    pub fn pt_from_sp(&self, sp: f64) -> f64 {
        sp * self.staff_space_pt
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamLayoutConfig {
    pub position_mode: BeamPositionMode,
    pub bias_ratio: f64,
    pub manual_center_offset_sp: f64,
    pub slope_policy: BevelSlopePolicy,
    pub subdivision_policy: SubdivisionPolicy,
    pub beam_thickness_sp: f64,
    pub beam_gap_sp: f64,
    pub min_stem_length_sp: f64,
    pub preferred_stem_length_sp: f64,
    pub max_stem_length_sp: f64,
    pub max_slope_ratio: f64,
    pub notehead_radius_sp: f64,
    pub stem_thickness_sp: f64,
    pub stem_attach_x_offset_sp: f64,
    pub stub_length_sp: f64,
    pub min_notehead_clearance_sp: f64,
    pub collision_avoid_margin_sp: f64,
    pub avoid_obstacles: bool,
    pub force_horizontal_for_flat_contour: bool,
}

impl BeamLayoutConfig {
    pub fn classical_grand_staff() -> Self {
        Self {
            position_mode: BeamPositionMode::CenteredBetweenStaves,
            bias_ratio: 0.0,
            manual_center_offset_sp: 0.0,
            slope_policy: BevelSlopePolicy::GentleBoundedSlope,
            subdivision_policy: SubdivisionPolicy::PrimaryCenteredSecondaryOuter,
            beam_thickness_sp: DEFAULT_BEAM_THICKNESS_SP,
            beam_gap_sp: DEFAULT_BEAM_GAP_SP,
            min_stem_length_sp: DEFAULT_MIN_STEM_LENGTH_SP,
            preferred_stem_length_sp: DEFAULT_PREFERRED_STEM_LENGTH_SP,
            max_stem_length_sp: DEFAULT_MAX_STEM_LENGTH_SP,
            max_slope_ratio: DEFAULT_MAX_SLOPE_RATIO,
            notehead_radius_sp: DEFAULT_NOTEHEAD_RADIUS_SP,
            stem_thickness_sp: DEFAULT_STEM_THICKNESS_SP,
            stem_attach_x_offset_sp: DEFAULT_STEM_ATTACH_X_OFFSET_SP,
            stub_length_sp: DEFAULT_STUB_LENGTH_SP,
            min_notehead_clearance_sp: DEFAULT_MIN_NOTEHEAD_CLEARANCE_SP,
            collision_avoid_margin_sp: DEFAULT_COLLISION_AVOID_MARGIN_SP,
            avoid_obstacles: true,
            force_horizontal_for_flat_contour: true,
        }
    }

    pub fn modern_tight_knees() -> Self {
        let mut cfg = Self::classical_grand_staff();
        cfg.position_mode = BeamPositionMode::DynamicMeanMidpoint;
        cfg.slope_policy = BevelSlopePolicy::FollowContourClamped;
        cfg.subdivision_policy = SubdivisionPolicy::AllCenteredSymmetric;
        cfg.max_slope_ratio = 0.22;
        cfg.min_stem_length_sp = 2.0;
        cfg.max_stem_length_sp = 7.5;
        cfg
    }

    pub fn harp_wide_corridor() -> Self {
        let mut cfg = Self::classical_grand_staff();
        cfg.position_mode = BeamPositionMode::CenteredBetweenStaves;
        cfg.slope_policy = BevelSlopePolicy::FlatHorizontal;
        cfg.subdivision_policy = SubdivisionPolicy::PrimaryCenteredSecondaryOuter;
        cfg.max_slope_ratio = 0.08;
        cfg.min_notehead_clearance_sp = 1.05;
        cfg.collision_avoid_margin_sp = 0.45;
        cfg
    }

    pub fn organ_manual_split() -> Self {
        let mut cfg = Self::classical_grand_staff();
        cfg.position_mode = BeamPositionMode::BiasedTowardUpper;
        cfg.bias_ratio = 0.2;
        cfg.slope_policy = BevelSlopePolicy::GentleBoundedSlope;
        cfg.subdivision_policy = SubdivisionPolicy::StackedTowardNotehead;
        cfg.max_slope_ratio = 0.12;
        cfg
    }

    pub fn beam_pitch_sp(&self) -> f64 {
        self.beam_thickness_sp + self.beam_gap_sp
    }

    pub fn validate(&self) -> Result<(), BeamSpecError> {
        if !self.bias_ratio.is_finite() || !(-1.0..=1.0).contains(&self.bias_ratio) {
            return Err(BeamSpecError::InvalidConfigValue {
                field: "bias_ratio".to_string(),
                detail: "必须落在 -1.0 到 1.0 之间".to_string(),
            });
        }
        if !self.manual_center_offset_sp.is_finite() {
            return Err(BeamSpecError::InvalidConfigValue {
                field: "manual_center_offset_sp".to_string(),
                detail: "必须为有限数值".to_string(),
            });
        }
        if !self.beam_thickness_sp.is_finite() || self.beam_thickness_sp <= 0.0 {
            return Err(BeamSpecError::InvalidConfigValue {
                field: "beam_thickness_sp".to_string(),
                detail: "必须大于 0".to_string(),
            });
        }
        if !self.beam_gap_sp.is_finite() || self.beam_gap_sp <= 0.0 {
            return Err(BeamSpecError::InvalidConfigValue {
                field: "beam_gap_sp".to_string(),
                detail: "必须大于 0".to_string(),
            });
        }
        if !self.min_stem_length_sp.is_finite() || self.min_stem_length_sp <= 0.0 {
            return Err(BeamSpecError::InvalidConfigValue {
                field: "min_stem_length_sp".to_string(),
                detail: "必须大于 0".to_string(),
            });
        }
        if !self.preferred_stem_length_sp.is_finite()
            || self.preferred_stem_length_sp < self.min_stem_length_sp
        {
            return Err(BeamSpecError::InvalidConfigValue {
                field: "preferred_stem_length_sp".to_string(),
                detail: "必须不小于最小符干长度".to_string(),
            });
        }
        if !self.max_stem_length_sp.is_finite()
            || self.max_stem_length_sp < self.preferred_stem_length_sp
        {
            return Err(BeamSpecError::InvalidConfigValue {
                field: "max_stem_length_sp".to_string(),
                detail: "必须不小于首选符干长度".to_string(),
            });
        }
        if !self.max_slope_ratio.is_finite() || self.max_slope_ratio < 0.0 {
            return Err(BeamSpecError::InvalidConfigValue {
                field: "max_slope_ratio".to_string(),
                detail: "必须为不小于 0 的有限数值".to_string(),
            });
        }
        if !self.notehead_radius_sp.is_finite() || self.notehead_radius_sp <= 0.0 {
            return Err(BeamSpecError::InvalidConfigValue {
                field: "notehead_radius_sp".to_string(),
                detail: "必须大于 0".to_string(),
            });
        }
        if !self.stem_thickness_sp.is_finite() || self.stem_thickness_sp <= 0.0 {
            return Err(BeamSpecError::InvalidConfigValue {
                field: "stem_thickness_sp".to_string(),
                detail: "必须大于 0".to_string(),
            });
        }
        if !self.stem_attach_x_offset_sp.is_finite() || self.stem_attach_x_offset_sp < 0.0 {
            return Err(BeamSpecError::InvalidConfigValue {
                field: "stem_attach_x_offset_sp".to_string(),
                detail: "必须不小于 0".to_string(),
            });
        }
        if !self.stub_length_sp.is_finite() || self.stub_length_sp <= 0.0 {
            return Err(BeamSpecError::InvalidConfigValue {
                field: "stub_length_sp".to_string(),
                detail: "必须大于 0".to_string(),
            });
        }
        if !self.min_notehead_clearance_sp.is_finite() || self.min_notehead_clearance_sp < 0.0 {
            return Err(BeamSpecError::InvalidConfigValue {
                field: "min_notehead_clearance_sp".to_string(),
                detail: "必须不小于 0".to_string(),
            });
        }
        if !self.collision_avoid_margin_sp.is_finite() || self.collision_avoid_margin_sp < 0.0 {
            return Err(BeamSpecError::InvalidConfigValue {
                field: "collision_avoid_margin_sp".to_string(),
                detail: "必须不小于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceBeamNote {
    pub note_id: u64,
    pub voice_id: u32,
    pub tick: u64,
    pub duration_ticks: u64,
    pub staff_side: StaffSide,
    pub diatonic_step_from_middle: i32,
    pub x_sp: f64,
    pub beam_level: u8,
    pub is_grace: bool,
    pub has_dot: bool,
    pub chord_group_id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObstacleBox {
    pub obstacle_id: String,
    pub x_min_sp: f64,
    pub x_max_sp: f64,
    pub y_min_sp: f64,
    pub y_max_sp: f64,
    pub label: String,
}

impl ObstacleBox {
    pub fn validate(&self) -> Result<(), BeamSpecError> {
        if !self.x_min_sp.is_finite()
            || !self.x_max_sp.is_finite()
            || !self.y_min_sp.is_finite()
            || !self.y_max_sp.is_finite()
        {
            return Err(BeamSpecError::NonFiniteCoordinate {
                target: self.obstacle_id.clone(),
                field: "obstacle_bounds".to_string(),
            });
        }
        if self.x_max_sp <= self.x_min_sp || self.y_max_sp <= self.y_min_sp {
            return Err(BeamSpecError::InvalidObstacleBox {
                obstacle_id: self.obstacle_id.clone(),
                detail: "上界必须严格大于下界".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossStaffBeamGroup {
    pub group_id: u64,
    pub voice_id: u32,
    pub measure_index: u32,
    pub notes: Vec<VoiceBeamNote>,
    pub override_mode: Option<BeamPositionMode>,
    pub override_offset_sp: Option<f64>,
    pub obstacles: Vec<ObstacleBox>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemColumnPlan {
    pub column_index: usize,
    pub tick: u64,
    pub x_anchor_sp: f64,
    pub stem_x_sp: f64,
    pub staff_side: StaffSide,
    pub stem_direction: StemDirection,
    pub notehead_center_y_sp: f64,
    pub extreme_notehead_y_sp: f64,
    pub beam_attach_y_sp: f64,
    pub stem_start_y_sp: f64,
    pub stem_end_y_sp: f64,
    pub stem_length_sp: f64,
    pub max_beam_level: u8,
    pub note_ids: Vec<u64>,
    pub crosses_center_gap: bool,
    pub has_dot: bool,
    pub is_grace: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamSegmentGeometry {
    pub segment_id: u64,
    pub level: u8,
    pub is_stub: bool,
    pub stub_points_right: bool,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub start_y_sp: f64,
    pub end_y_sp: f64,
    pub thickness_sp: f64,
    pub slope_ratio: f64,
    pub side_sign: i8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutCollision {
    pub kind: CollisionKind,
    pub severity: CollisionSeverity,
    pub target_id: String,
    pub overlap_sp: f64,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamLayoutResult {
    pub group_id: u64,
    pub voice_id: u32,
    pub measure_index: u32,
    pub is_cross_staff: bool,
    pub effective_mode: BeamPositionMode,
    pub center_line_y_sp: f64,
    pub resolved_beam_left_y_sp: f64,
    pub resolved_beam_right_y_sp: f64,
    pub slope_ratio: f64,
    pub columns: Vec<StemColumnPlan>,
    pub segments: Vec<BeamSegmentGeometry>,
    pub collisions: Vec<LayoutCollision>,
    pub warnings: Vec<String>,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutAuditReport {
    pub total_groups: usize,
    pub cross_staff_groups: usize,
    pub total_columns: usize,
    pub total_segments: usize,
    pub collision_counts: BTreeMap<String, usize>,
    pub warning_count: usize,
    pub is_clean: bool,
    pub checksum_fnv1a64: u64,
}

struct ColumnAccumulator {
    tick: u64,
    x_sum: f64,
    count: usize,
    notes: Vec<VoiceBeamNote>,
}

fn fnv1a_update_bytes(state: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *state ^= u64::from(*byte);
        *state = state.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_update_f64(state: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    let quantized = (normalized * 10_000.0).round() as i64;
    fnv1a_update_bytes(state, &quantized.to_le_bytes());
}

fn compute_layout_checksum(result: &BeamLayoutResult) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update_bytes(&mut hash, &result.group_id.to_le_bytes());
    fnv1a_update_bytes(&mut hash, &result.voice_id.to_le_bytes());
    fnv1a_update_bytes(&mut hash, &result.measure_index.to_le_bytes());
    fnv1a_update_bytes(&mut hash, &[u8::from(result.is_cross_staff)]);
    fnv1a_update_f64(&mut hash, result.center_line_y_sp);
    fnv1a_update_f64(&mut hash, result.resolved_beam_left_y_sp);
    fnv1a_update_f64(&mut hash, result.resolved_beam_right_y_sp);
    fnv1a_update_f64(&mut hash, result.slope_ratio);
    for col in &result.columns {
        fnv1a_update_bytes(&mut hash, &(col.column_index as u64).to_le_bytes());
        fnv1a_update_bytes(&mut hash, &col.tick.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &[col.staff_side.musicxml_staff_number()]);
        fnv1a_update_bytes(
            &mut hash,
            &[u8::from(col.stem_direction == StemDirection::Up)],
        );
        fnv1a_update_f64(&mut hash, col.stem_x_sp);
        fnv1a_update_f64(&mut hash, col.stem_start_y_sp);
        fnv1a_update_f64(&mut hash, col.stem_end_y_sp);
        fnv1a_update_bytes(&mut hash, &[col.max_beam_level]);
    }
    for seg in &result.segments {
        fnv1a_update_bytes(&mut hash, &seg.segment_id.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &[seg.level, u8::from(seg.is_stub)]);
        fnv1a_update_f64(&mut hash, seg.start_x_sp);
        fnv1a_update_f64(&mut hash, seg.end_x_sp);
        fnv1a_update_f64(&mut hash, seg.start_y_sp);
        fnv1a_update_f64(&mut hash, seg.end_y_sp);
    }
    hash
}

fn validate_group_notes(group: &CrossStaffBeamGroup) -> Result<(), BeamSpecError> {
    if group.notes.is_empty() {
        return Err(BeamSpecError::EmptyNoteGroup(group.group_id));
    }
    let mut seen_ids = BTreeSet::new();
    let mut prev_tick: Option<u64> = None;
    for note in &group.notes {
        if !seen_ids.insert(note.note_id) {
            return Err(BeamSpecError::DuplicateNoteId {
                group_id: group.group_id,
                note_id: note.note_id,
            });
        }
        if note.duration_ticks == 0 {
            return Err(BeamSpecError::ZeroDurationNote {
                note_id: note.note_id,
            });
        }
        if note.beam_level == 0 || note.beam_level > MAX_BEAM_LEVEL {
            return Err(BeamSpecError::InvalidBeamLevel {
                note_id: note.note_id,
                level: note.beam_level,
            });
        }
        if !note.x_sp.is_finite() {
            return Err(BeamSpecError::NonFiniteCoordinate {
                target: format!("note:{}", note.note_id),
                field: "x_sp".to_string(),
            });
        }
        if let Some(prev) = prev_tick
            && note.tick < prev
        {
            return Err(BeamSpecError::NonMonotonicTicks {
                group_id: group.group_id,
                prev_tick: prev,
                next_tick: note.tick,
            });
        }
        prev_tick = Some(note.tick);
    }
    for obstacle in &group.obstacles {
        obstacle.validate()?;
    }
    if let Some(offset) = group.override_offset_sp
        && !offset.is_finite()
    {
        return Err(BeamSpecError::InvalidConfigValue {
            field: "override_offset_sp".to_string(),
            detail: "必须为有限数值".to_string(),
        });
    }
    Ok(())
}

fn build_columns(group: &CrossStaffBeamGroup) -> Vec<ColumnAccumulator> {
    let mut by_tick: BTreeMap<u64, ColumnAccumulator> = BTreeMap::new();
    for note in &group.notes {
        let entry = by_tick
            .entry(note.tick)
            .or_insert_with(|| ColumnAccumulator {
                tick: note.tick,
                x_sum: 0.0,
                count: 0,
                notes: Vec::new(),
            });
        entry.x_sum += note.x_sp;
        entry.count += 1;
        entry.notes.push(note.clone());
    }
    by_tick.into_values().collect()
}

fn choose_column_staff(notes: &[VoiceBeamNote]) -> StaffSide {
    let mut upper_count = 0usize;
    let mut lower_count = 0usize;
    for note in notes {
        match note.staff_side {
            StaffSide::Upper => upper_count += 1,
            StaffSide::Lower => lower_count += 1,
        }
    }
    if upper_count >= lower_count {
        StaffSide::Upper
    } else {
        StaffSide::Lower
    }
}

fn interpolate_y(x: f64, x_left: f64, y_left: f64, slope: f64) -> f64 {
    y_left + (x - x_left) * slope
}

fn resolve_center_line_y(
    mode: BeamPositionMode,
    metrics: &GrandStaffMetrics,
    config: &BeamLayoutConfig,
    override_offset_sp: Option<f64>,
    col_mean_ys: &[f64],
    is_cross_staff: bool,
) -> f64 {
    let corridor_top = metrics.upper_staff_bottom_y_sp();
    let corridor_bottom = metrics.lower_staff_top_y_sp();
    let midpoint = metrics.center_gap_midpoint_y_sp();
    let extra_offset = override_offset_sp.unwrap_or(0.0);

    if !is_cross_staff && !col_mean_ys.is_empty() {
        let avg = col_mean_ys.iter().sum::<f64>() / (col_mean_ys.len() as f64);
        let dir_offset = if avg <= metrics.upper_staff_bottom_y_sp() {
            if avg <= metrics.upper_staff_middle_y_sp() {
                config.preferred_stem_length_sp
            } else {
                -config.preferred_stem_length_sp
            }
        } else if avg <= metrics.lower_staff_middle_y_sp() {
            config.preferred_stem_length_sp
        } else {
            -config.preferred_stem_length_sp
        };
        return avg + dir_offset + extra_offset;
    }

    let base = match mode {
        BeamPositionMode::CenteredBetweenStaves => midpoint,
        BeamPositionMode::BiasedTowardUpper => {
            let ratio = if config.bias_ratio.abs() > EPSILON {
                config.bias_ratio.abs().clamp(0.0, 0.75)
            } else {
                0.22
            };
            midpoint - (midpoint - corridor_top) * ratio
        }
        BeamPositionMode::BiasedTowardLower => {
            let ratio = if config.bias_ratio.abs() > EPSILON {
                config.bias_ratio.abs().clamp(0.0, 0.75)
            } else {
                0.22
            };
            midpoint + (corridor_bottom - midpoint) * ratio
        }
        BeamPositionMode::DynamicMeanMidpoint => {
            if col_mean_ys.is_empty() {
                midpoint
            } else {
                let mean_y = col_mean_ys.iter().sum::<f64>() / (col_mean_ys.len() as f64);
                let margin = config.min_notehead_clearance_sp;
                mean_y.clamp(corridor_top + margin, corridor_bottom - margin)
            }
        }
        BeamPositionMode::ManualOffset => midpoint + config.manual_center_offset_sp,
    };

    base + extra_offset
}

fn resolve_slope(
    policy: BevelSlopePolicy,
    config: &BeamLayoutConfig,
    x_positions: &[f64],
    y_values: &[f64],
    is_cross_staff: bool,
) -> f64 {
    if x_positions.len() < 2 {
        return 0.0;
    }
    let first_x = x_positions[0];
    let last_x = x_positions[x_positions.len() - 1];
    let span = last_x - first_x;
    if span.abs() <= EPSILON {
        return 0.0;
    }
    let first_y = y_values[0];
    let last_y = y_values[y_values.len() - 1];
    if config.force_horizontal_for_flat_contour && (last_y - first_y).abs() < 0.25 {
        return 0.0;
    }
    match policy {
        BevelSlopePolicy::FlatHorizontal => 0.0,
        BevelSlopePolicy::GentleBoundedSlope => {
            let raw = (last_y - first_y) / span;
            let damped = if is_cross_staff {
                raw * 0.22
            } else {
                raw * 0.45
            };
            damped.clamp(-config.max_slope_ratio, config.max_slope_ratio)
        }
        BevelSlopePolicy::FollowContourClamped => {
            let raw = (last_y - first_y) / span;
            raw.clamp(-config.max_slope_ratio, config.max_slope_ratio)
        }
    }
}

fn apply_obstacle_avoidance(
    x_left: f64,
    x_right: f64,
    base_y_left: f64,
    slope: f64,
    obstacles: &[ObstacleBox],
    metrics: &GrandStaffMetrics,
    config: &BeamLayoutConfig,
    max_level: u8,
) -> (f64, Vec<String>) {
    if !config.avoid_obstacles || obstacles.is_empty() {
        return (base_y_left, Vec::new());
    }
    let half_band =
        (f64::from(max_level) * config.beam_pitch_sp()) * 0.5 + config.collision_avoid_margin_sp;
    let corridor_min = metrics.upper_staff_bottom_y_sp() - 0.5;
    let corridor_max = metrics.lower_staff_top_y_sp() + 0.5;
    let mut shifted_y_left = base_y_left;
    let mut warnings = Vec::new();

    for obs in obstacles {
        let overlap_x = x_right.min(obs.x_max_sp) - x_left.max(obs.x_min_sp);
        if overlap_x <= 0.0 {
            continue;
        }
        let sample_x = (x_left.max(obs.x_min_sp) + x_right.min(obs.x_max_sp)) * 0.5;
        let beam_mid_y = interpolate_y(sample_x, x_left, shifted_y_left, slope);
        let beam_top = beam_mid_y - half_band;
        let beam_bottom = beam_mid_y + half_band;
        if beam_bottom > obs.y_min_sp && beam_top < obs.y_max_sp {
            let shift_up = beam_bottom - obs.y_min_sp + config.collision_avoid_margin_sp;
            let shift_down = obs.y_max_sp - beam_top + config.collision_avoid_margin_sp;
            let candidate_up = shifted_y_left - shift_up;
            let candidate_down = shifted_y_left + shift_down;
            let chosen = if (candidate_up - corridor_min).abs()
                <= (candidate_down - corridor_max).abs()
                && candidate_up >= corridor_min
            {
                candidate_up
            } else if candidate_down <= corridor_max {
                candidate_down
            } else if shift_up <= shift_down {
                candidate_up
            } else {
                candidate_down
            };
            shifted_y_left = chosen;
            warnings.push(format!("符杠已针对避让框「{}」执行纵向微调偏移", obs.label));
        }
    }
    (shifted_y_left, warnings)
}

fn compute_level_offset_sp(
    level: u8,
    max_level: u8,
    policy: SubdivisionPolicy,
    dominant_side_sign: i8,
    config: &BeamLayoutConfig,
) -> (f64, i8) {
    let pitch = config.beam_pitch_sp();
    let idx = f64::from(level.saturating_sub(1));
    match policy {
        SubdivisionPolicy::PrimaryCenteredSecondaryOuter => {
            if level == 1 {
                (0.0, 0)
            } else {
                let sign = if level % 2 == 0 {
                    if dominant_side_sign == 0 {
                        -1
                    } else {
                        dominant_side_sign
                    }
                } else if dominant_side_sign == 0 {
                    1
                } else {
                    -dominant_side_sign
                };
                let step = f64::from(level / 2);
                (step * pitch * f64::from(sign), sign)
            }
        }
        SubdivisionPolicy::AllCenteredSymmetric => {
            let center_index = f64::from(max_level.saturating_sub(1)) * 0.5;
            let rel = idx - center_index;
            let sign = if rel.abs() <= EPSILON {
                0
            } else if rel < 0.0 {
                -1
            } else {
                1
            };
            (rel * pitch, sign)
        }
        SubdivisionPolicy::StackedTowardNotehead => {
            let sign = if dominant_side_sign == 0 {
                1
            } else {
                dominant_side_sign
            };
            (idx * pitch * f64::from(sign), sign)
        }
    }
}

fn build_beam_segments(
    columns: &[StemColumnPlan],
    x_left: f64,
    beam_left_y: f64,
    slope: f64,
    max_level: u8,
    config: &BeamLayoutConfig,
) -> Vec<BeamSegmentGeometry> {
    let mut segments = Vec::new();
    let mut next_seg_id = 1u64;

    for level in 1..=max_level {
        let mut i = 0usize;
        while i < columns.len() {
            if columns[i].max_beam_level < level {
                i += 1;
                continue;
            }
            let run_start = i;
            while i < columns.len() && columns[i].max_beam_level >= level {
                i += 1;
            }
            let run_end = i - 1;

            let dominant_sign = {
                let mut upper_votes = 0i32;
                let mut lower_votes = 0i32;
                for col in &columns[run_start..=run_end] {
                    match col.staff_side {
                        StaffSide::Upper => upper_votes += 1,
                        StaffSide::Lower => lower_votes += 1,
                    }
                }
                if upper_votes > lower_votes {
                    -1
                } else if lower_votes > upper_votes {
                    1
                } else {
                    0
                }
            };

            let (level_offset, side_sign) = compute_level_offset_sp(
                level,
                max_level,
                config.subdivision_policy,
                dominant_sign,
                config,
            );

            if run_start == run_end {
                let col = &columns[run_start];
                let points_right = if run_start == 0 {
                    true
                } else if run_start + 1 >= columns.len() {
                    false
                } else {
                    let prev_gap = col.tick.saturating_sub(columns[run_start - 1].tick);
                    let next_gap = columns[run_start + 1].tick.saturating_sub(col.tick);
                    next_gap <= prev_gap
                };
                let max_stub = if points_right && run_start + 1 < columns.len() {
                    ((columns[run_start + 1].stem_x_sp - col.stem_x_sp) * 0.45)
                        .max(config.stub_length_sp * 0.4)
                } else if !points_right && run_start > 0 {
                    ((col.stem_x_sp - columns[run_start - 1].stem_x_sp) * 0.45)
                        .max(config.stub_length_sp * 0.4)
                } else {
                    config.stub_length_sp
                };
                let stub_len = config.stub_length_sp.min(max_stub);
                let (sx, ex) = if points_right {
                    (col.stem_x_sp, col.stem_x_sp + stub_len)
                } else {
                    (col.stem_x_sp - stub_len, col.stem_x_sp)
                };
                let sy = interpolate_y(sx, x_left, beam_left_y, slope) + level_offset;
                let ey = interpolate_y(ex, x_left, beam_left_y, slope) + level_offset;
                segments.push(BeamSegmentGeometry {
                    segment_id: next_seg_id,
                    level,
                    is_stub: true,
                    stub_points_right: points_right,
                    start_x_sp: sx,
                    end_x_sp: ex,
                    start_y_sp: sy,
                    end_y_sp: ey,
                    thickness_sp: config.beam_thickness_sp,
                    slope_ratio: slope,
                    side_sign,
                });
                next_seg_id += 1;
            } else {
                let sx = columns[run_start].stem_x_sp;
                let ex = columns[run_end].stem_x_sp;
                let sy = interpolate_y(sx, x_left, beam_left_y, slope) + level_offset;
                let ey = interpolate_y(ex, x_left, beam_left_y, slope) + level_offset;
                segments.push(BeamSegmentGeometry {
                    segment_id: next_seg_id,
                    level,
                    is_stub: false,
                    stub_points_right: false,
                    start_x_sp: sx,
                    end_x_sp: ex,
                    start_y_sp: sy,
                    end_y_sp: ey,
                    thickness_sp: config.beam_thickness_sp,
                    slope_ratio: slope,
                    side_sign,
                });
                next_seg_id += 1;
            }
        }
    }

    segments
}

fn collect_collisions(
    columns: &[StemColumnPlan],
    segments: &[BeamSegmentGeometry],
    obstacles: &[ObstacleBox],
    metrics: &GrandStaffMetrics,
    config: &BeamLayoutConfig,
    slope: f64,
    is_cross_staff: bool,
) -> Vec<LayoutCollision> {
    let mut collisions = Vec::new();

    for col in columns {
        if col.stem_length_sp + EPSILON < config.min_stem_length_sp {
            collisions.push(LayoutCollision {
                kind: CollisionKind::StemTooShort,
                severity: CollisionSeverity::Error,
                target_id: format!("col:{}", col.column_index),
                overlap_sp: config.min_stem_length_sp - col.stem_length_sp,
                detail_zh: format!(
                    "第 {} 列符干长度为 {:.2} 谱间，低于下限 {:.2} 谱间",
                    col.column_index, col.stem_length_sp, config.min_stem_length_sp
                ),
            });
        }
        if col.stem_length_sp > config.max_stem_length_sp + EPSILON {
            collisions.push(LayoutCollision {
                kind: CollisionKind::StemTooLong,
                severity: CollisionSeverity::Warning,
                target_id: format!("col:{}", col.column_index),
                overlap_sp: col.stem_length_sp - config.max_stem_length_sp,
                detail_zh: format!(
                    "第 {} 列符干长度为 {:.2} 谱间，高于建议上限 {:.2} 谱间",
                    col.column_index, col.stem_length_sp, config.max_stem_length_sp
                ),
            });
        }
        let clearance =
            (col.beam_attach_y_sp - col.extreme_notehead_y_sp).abs() - config.notehead_radius_sp;
        if clearance + EPSILON < config.min_notehead_clearance_sp {
            collisions.push(LayoutCollision {
                kind: CollisionKind::NoteheadOverlap,
                severity: CollisionSeverity::Error,
                target_id: format!("col:{}", col.column_index),
                overlap_sp: config.min_notehead_clearance_sp - clearance,
                detail_zh: format!(
                    "第 {} 列符杠距符头净距仅为 {:.2} 谱间，存在碰撞风险",
                    col.column_index, clearance
                ),
            });
        }
    }

    if slope.abs() > config.max_slope_ratio + EPSILON {
        collisions.push(LayoutCollision {
            kind: CollisionKind::SlopeExceeded,
            severity: CollisionSeverity::Error,
            target_id: "beam:slope".to_string(),
            overlap_sp: slope.abs() - config.max_slope_ratio,
            detail_zh: format!(
                "符杠斜率 {:.3} 超过上限 {:.3}",
                slope.abs(),
                config.max_slope_ratio
            ),
        });
    }

    let corridor_top = metrics.upper_staff_bottom_y_sp() - 1.0;
    let corridor_bottom = metrics.lower_staff_top_y_sp() + 1.0;

    for seg in segments {
        let seg_min_y = seg.start_y_sp.min(seg.end_y_sp) - seg.thickness_sp * 0.5;
        let seg_max_y = seg.start_y_sp.max(seg.end_y_sp) + seg.thickness_sp * 0.5;

        if is_cross_staff && (seg_min_y < corridor_top || seg_max_y > corridor_bottom) {
            let overflow = (corridor_top - seg_min_y).max(seg_max_y - corridor_bottom);
            collisions.push(LayoutCollision {
                kind: CollisionKind::BeamOutOfCorridor,
                severity: CollisionSeverity::Warning,
                target_id: format!("seg:{}", seg.segment_id),
                overlap_sp: overflow.max(0.0),
                detail_zh: format!(
                    "跨谱表符杠段 {}（层级 {}）越出双谱表间走廊 {:.2} 谱间",
                    seg.segment_id, seg.level, overflow
                ),
            });
        }

        for obs in obstacles {
            let overlap_x = seg.end_x_sp.min(obs.x_max_sp) - seg.start_x_sp.max(obs.x_min_sp);
            let overlap_y = seg_max_y.min(obs.y_max_sp) - seg_min_y.max(obs.y_min_sp);
            if overlap_x > 0.0 && overlap_y > 0.0 {
                collisions.push(LayoutCollision {
                    kind: CollisionKind::ObstacleOverlap,
                    severity: CollisionSeverity::Error,
                    target_id: format!("seg:{}:obs:{}", seg.segment_id, obs.obstacle_id),
                    overlap_sp: overlap_y,
                    detail_zh: format!(
                        "符杠段 {} 与避让框「{}」存在纵向重叠 {:.2} 谱间",
                        seg.segment_id, obs.label, overlap_y
                    ),
                });
            }
        }
    }

    collisions
}

pub fn layout_cross_staff_voice_beam_group(
    group: &CrossStaffBeamGroup,
    metrics: &GrandStaffMetrics,
    config: &BeamLayoutConfig,
) -> Result<BeamLayoutResult, BeamSpecError> {
    metrics.validate()?;
    config.validate()?;
    validate_group_notes(group)?;

    let raw_columns = build_columns(group);
    if raw_columns.len() < 2 {
        return Err(BeamSpecError::TooFewColumns {
            group_id: group.group_id,
            column_count: raw_columns.len(),
        });
    }

    let mut staff_sides = BTreeSet::new();
    let mut x_positions = Vec::with_capacity(raw_columns.len());
    let mut col_mean_ys = Vec::with_capacity(raw_columns.len());
    let mut max_beam_level = 1u8;

    for col in &raw_columns {
        let mean_x = col.x_sum / (col.count as f64);
        x_positions.push(mean_x);
        let mut y_sum = 0.0;
        for note in &col.notes {
            staff_sides.insert(note.staff_side);
            y_sum += metrics.notehead_center_y_sp(note.staff_side, note.diatonic_step_from_middle);
            if note.beam_level > max_beam_level {
                max_beam_level = note.beam_level;
            }
        }
        col_mean_ys.push(y_sum / (col.notes.len() as f64));
    }

    let is_cross_staff = staff_sides.len() >= 2;
    let effective_mode = group.override_mode.unwrap_or(config.position_mode);
    let center_line_y = resolve_center_line_y(
        effective_mode,
        metrics,
        config,
        group.override_offset_sp,
        &col_mean_ys,
        is_cross_staff,
    );

    let slope = resolve_slope(
        config.slope_policy,
        config,
        &x_positions,
        &col_mean_ys,
        is_cross_staff,
    );
    let x_left = x_positions[0];
    let x_right = x_positions[x_positions.len() - 1];

    let (beam_left_y, warnings) = apply_obstacle_avoidance(
        x_left,
        x_right,
        center_line_y,
        slope,
        &group.obstacles,
        metrics,
        config,
        max_beam_level,
    );
    let beam_right_y = interpolate_y(x_right, x_left, beam_left_y, slope);

    let corridor_top = metrics.upper_staff_bottom_y_sp();
    let corridor_bottom = metrics.lower_staff_top_y_sp();

    let mut columns = Vec::with_capacity(raw_columns.len());
    for (idx, acc) in raw_columns.into_iter().enumerate() {
        let x_anchor = x_positions[idx];
        let staff_side = choose_column_staff(&acc.notes);
        let note_ys: Vec<f64> = acc
            .notes
            .iter()
            .map(|n| metrics.notehead_center_y_sp(n.staff_side, n.diatonic_step_from_middle))
            .collect();
        let mean_y = note_ys.iter().sum::<f64>() / (note_ys.len() as f64);
        let beam_y_at_x = interpolate_y(x_anchor, x_left, beam_left_y, slope);
        let stem_direction = if beam_y_at_x >= mean_y {
            StemDirection::Down
        } else {
            StemDirection::Up
        };
        let stem_x = match stem_direction {
            StemDirection::Up => x_anchor + config.stem_attach_x_offset_sp,
            StemDirection::Down => x_anchor - config.stem_attach_x_offset_sp,
        };
        let beam_attach_y = interpolate_y(stem_x, x_left, beam_left_y, slope);
        let extreme_notehead_y = match stem_direction {
            StemDirection::Up => note_ys.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            StemDirection::Down => note_ys.iter().copied().fold(f64::INFINITY, f64::min),
        };
        let stem_length = (beam_attach_y - extreme_notehead_y).abs();
        let col_max_level = acc.notes.iter().map(|n| n.beam_level).max().unwrap_or(1);
        let note_ids: Vec<u64> = acc.notes.iter().map(|n| n.note_id).collect();
        let has_dot = acc.notes.iter().any(|n| n.has_dot);
        let is_grace = acc.notes.iter().all(|n| n.is_grace);
        let crosses_center_gap = (extreme_notehead_y <= corridor_top
            && beam_attach_y >= corridor_top)
            || (extreme_notehead_y >= corridor_bottom && beam_attach_y <= corridor_bottom);

        columns.push(StemColumnPlan {
            column_index: idx,
            tick: acc.tick,
            x_anchor_sp: x_anchor,
            stem_x_sp: stem_x,
            staff_side,
            stem_direction,
            notehead_center_y_sp: mean_y,
            extreme_notehead_y_sp: extreme_notehead_y,
            beam_attach_y_sp: beam_attach_y,
            stem_start_y_sp: extreme_notehead_y,
            stem_end_y_sp: beam_attach_y,
            stem_length_sp: stem_length,
            max_beam_level: col_max_level,
            note_ids,
            crosses_center_gap,
            has_dot,
            is_grace,
        });
    }

    let segments =
        build_beam_segments(&columns, x_left, beam_left_y, slope, max_beam_level, config);
    let collisions = collect_collisions(
        &columns,
        &segments,
        &group.obstacles,
        metrics,
        config,
        slope,
        is_cross_staff,
    );

    let mut result = BeamLayoutResult {
        group_id: group.group_id,
        voice_id: group.voice_id,
        measure_index: group.measure_index,
        is_cross_staff,
        effective_mode,
        center_line_y_sp: center_line_y,
        resolved_beam_left_y_sp: beam_left_y,
        resolved_beam_right_y_sp: beam_right_y,
        slope_ratio: slope,
        columns,
        segments,
        collisions,
        warnings,
        checksum_fnv1a64: 0,
    };
    result.checksum_fnv1a64 = compute_layout_checksum(&result);
    Ok(result)
}

pub fn layout_cross_staff_voice_beam_groups(
    groups: &[CrossStaffBeamGroup],
    metrics: &GrandStaffMetrics,
    config: &BeamLayoutConfig,
) -> Result<Vec<BeamLayoutResult>, BeamSpecError> {
    let mut results = Vec::with_capacity(groups.len());
    for group in groups {
        results.push(layout_cross_staff_voice_beam_group(group, metrics, config)?);
    }
    Ok(results)
}

pub fn audit_cross_staff_beam_layouts(results: &[BeamLayoutResult]) -> LayoutAuditReport {
    let mut cross_staff_groups = 0usize;
    let mut total_columns = 0usize;
    let mut total_segments = 0usize;
    let mut collision_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut warning_count = 0usize;
    let mut hash = FNV1A_OFFSET_BASIS;

    for result in results {
        if result.is_cross_staff {
            cross_staff_groups += 1;
        }
        total_columns += result.columns.len();
        total_segments += result.segments.len();
        warning_count += result.warnings.len();
        for collision in &result.collisions {
            *collision_counts
                .entry(collision.kind.code().to_string())
                .or_insert(0) += 1;
        }
        fnv1a_update_bytes(&mut hash, &result.checksum_fnv1a64.to_le_bytes());
    }

    let is_clean = collision_counts.is_empty();
    LayoutAuditReport {
        total_groups: results.len(),
        cross_staff_groups,
        total_columns,
        total_segments,
        collision_counts,
        warning_count,
        is_clean,
        checksum_fnv1a64: hash,
    }
}

pub fn describe_musicxml_cross_staff_beam_tokens(result: &BeamLayoutResult) -> Vec<String> {
    let mut tokens = Vec::new();
    let col_count = result.columns.len();
    for (idx, col) in result.columns.iter().enumerate() {
        let mut beam_tags = Vec::new();
        for level in 1..=col.max_beam_level {
            let prev_active = idx > 0 && result.columns[idx - 1].max_beam_level >= level;
            let next_active =
                idx + 1 < col_count && result.columns[idx + 1].max_beam_level >= level;
            let state = match (prev_active, next_active) {
                (false, true) => "begin",
                (true, true) => "continue",
                (true, false) => "end",
                (false, false) => {
                    if idx + 1 < col_count {
                        "forward hook"
                    } else {
                        "backward hook"
                    }
                }
            };
            beam_tags.push(format!("<beam number=\"{level}\">{state}</beam>"));
        }
        tokens.push(format!(
            "group={} voice={} col={} staff={} stem={} {}",
            result.group_id,
            result.voice_id,
            col.column_index,
            col.staff_side.musicxml_staff_number(),
            col.stem_direction.musicxml_stem(),
            beam_tags.join(" ")
        ));
    }
    tokens
}

#[cfg(test)]
mod tests;
