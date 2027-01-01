use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const EPSILON: f64 = 1e-6;

#[derive(Debug, Clone, PartialEq)]
pub enum WedgeSpecError {
    NonFiniteValue {
        field: &'static str,
    },
    EmptyIdentifier {
        field: &'static str,
    },
    DuplicateIdentifier {
        id: String,
    },
    InvalidBounds {
        id: String,
    },
    InvalidWedgeSpan {
        id: String,
        start_x: f64,
        end_x: f64,
    },
    WedgeTooShort {
        id: String,
        length_sp: f64,
        min_length_sp: f64,
    },
    InvalidOpening {
        id: String,
        opening_sp: f64,
    },
    InvalidConfig {
        reason: &'static str,
    },
    InvalidSystemBreakRange {
        start_system: usize,
        end_system: usize,
    },
    MissingSystemWidth {
        system_index: usize,
    },
    NegativeBreakOffset {
        system_index: usize,
    },
    OverlapAfterTrim {
        id: String,
    },
}

impl WedgeSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteValue { field } => {
                format!("字段「{field}」包含非有限数值（NaN 或无穷大）")
            }
            Self::EmptyIdentifier { field } => format!("字段「{field}」标识符不能为空"),
            Self::DuplicateIdentifier { id } => format!("检测到重复的标识符：「{id}」"),
            Self::InvalidBounds { id } => format!("元素「{id}」包围盒边界非法（最小值大于最大值）"),
            Self::InvalidWedgeSpan { id, start_x, end_x } => {
                format!("楔形线「{id}」起止横坐标非法：起点 {start_x:.3} sp，终点 {end_x:.3} sp")
            }
            Self::WedgeTooShort {
                id,
                length_sp,
                min_length_sp,
            } => format!(
                "楔形线「{id}」跨度 {length_sp:.3} sp 小于最小允许长度 {min_length_sp:.3} sp"
            ),
            Self::InvalidOpening { id, opening_sp } => {
                format!("楔形线「{id}」开口高度 {opening_sp:.3} sp 非法，必须为非负有限值")
            }
            Self::InvalidConfig { reason } => format!("楔形线排版配置非法：{reason}"),
            Self::InvalidSystemBreakRange {
                start_system,
                end_system,
            } => format!("跨谱行范围非法：起始谱行 {start_system} 大于结束谱行 {end_system}"),
            Self::MissingSystemWidth { system_index } => {
                format!("缺少谱行 {system_index} 的版心宽度信息")
            }
            Self::NegativeBreakOffset { system_index } => {
                format!("谱行 {system_index} 的跨行截断偏移量不能为负数")
            }
            Self::OverlapAfterTrim { id } => {
                format!("楔形线「{id}」在避让相邻力度记号后长度不足或发生反转")
            }
        }
    }
}

impl fmt::Display for WedgeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for WedgeSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WedgeKind {
    Crescendo,
    Decrescendo,
    NienteCrescendo,
    NienteDecrescendo,
}

impl WedgeKind {
    pub fn is_crescendo(self) -> bool {
        matches!(self, Self::Crescendo | Self::NienteCrescendo)
    }

    pub fn has_niente_start(self) -> bool {
        matches!(self, Self::NienteCrescendo)
    }

    pub fn has_niente_end(self) -> bool {
        matches!(self, Self::NienteDecrescendo)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Crescendo => "渐强楔形线",
            Self::Decrescendo => "渐弱楔形线",
            Self::NienteCrescendo => "从无声渐强楔形线",
            Self::NienteDecrescendo => "渐弱至无声楔形线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StaffSide {
    Above,
    Below,
}

impl StaffSide {
    pub fn direction_sign(self) -> f64 {
        match self {
            Self::Above => -1.0,
            Self::Below => 1.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Above => "谱表上方",
            Self::Below => "谱表下方",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArticulationKind {
    Staccato,
    Staccatissimo,
    Tenuto,
    Portato,
    Accent,
    Marcato,
    SnapPizzicato,
    Harmonic,
    BowUp,
    BowDown,
    Fermata,
}

impl ArticulationKind {
    pub fn default_stack_rank(self) -> u8 {
        match self {
            Self::Staccato | Self::Staccatissimo => 1,
            Self::Tenuto => 2,
            Self::Portato => 3,
            Self::Accent => 4,
            Self::Marcato => 5,
            Self::Harmonic => 6,
            Self::SnapPizzicato => 7,
            Self::BowUp | Self::BowDown => 8,
            Self::Fermata => 9,
        }
    }

    pub fn default_size_sp(self) -> (f64, f64) {
        match self {
            Self::Staccato => (0.42, 0.42),
            Self::Staccatissimo => (0.46, 0.85),
            Self::Tenuto => (1.05, 0.24),
            Self::Portato => (1.05, 0.72),
            Self::Accent => (1.18, 0.78),
            Self::Marcato => (0.92, 0.95),
            Self::SnapPizzicato => (0.90, 1.05),
            Self::Harmonic => (0.72, 0.72),
            Self::BowUp => (0.85, 1.15),
            Self::BowDown => (1.02, 0.96),
            Self::Fermata => (1.65, 1.05),
        }
    }

    pub fn is_outer_ornament(self) -> bool {
        matches!(self, Self::Fermata | Self::BowUp | Self::BowDown)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DynamicLevel {
    Niente,
    Ppp,
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
    Fff,
    Sfz,
    Fp,
    Rfz,
}

impl DynamicLevel {
    pub fn relative_rank(self) -> u8 {
        match self {
            Self::Niente => 0,
            Self::Ppp => 1,
            Self::Pp => 2,
            Self::P => 3,
            Self::Mp => 4,
            Self::Mf => 5,
            Self::F => 6,
            Self::Ff => 7,
            Self::Fff => 8,
            Self::Fp => 4,
            Self::Rfz => 7,
            Self::Sfz => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl BoundingBox {
    pub fn new(
        id: &str,
        min_x: f64,
        min_y: f64,
        max_x: f64,
        max_y: f64,
    ) -> Result<Self, WedgeSpecError> {
        ensure_finite(min_x, "min_x")?;
        ensure_finite(min_y, "min_y")?;
        ensure_finite(max_x, "max_x")?;
        ensure_finite(max_y, "max_y")?;
        if min_x > max_x || min_y > max_y {
            return Err(WedgeSpecError::InvalidBounds { id: id.to_string() });
        }
        Ok(Self {
            min_x,
            min_y,
            max_x,
            max_y,
        })
    }

    pub fn validate(&self, id: &str) -> Result<(), WedgeSpecError> {
        ensure_finite(self.min_x, "min_x")?;
        ensure_finite(self.min_y, "min_y")?;
        ensure_finite(self.max_x, "max_x")?;
        ensure_finite(self.max_y, "max_y")?;
        if self.min_x > self.max_x || self.min_y > self.max_y {
            return Err(WedgeSpecError::InvalidBounds { id: id.to_string() });
        }
        Ok(())
    }

    pub fn width(&self) -> f64 {
        (self.max_x - self.min_x).max(0.0)
    }

    pub fn height(&self) -> f64 {
        (self.max_y - self.min_y).max(0.0)
    }

    pub fn center_x(&self) -> f64 {
        (self.min_x + self.max_x) * 0.5
    }

    pub fn center_y(&self) -> f64 {
        (self.min_y + self.max_y) * 0.5
    }

    pub fn translated_y(&self, delta_y: f64) -> Self {
        Self {
            min_x: self.min_x,
            min_y: self.min_y + delta_y,
            max_x: self.max_x,
            max_y: self.max_y + delta_y,
        }
    }

    pub fn expand(&self, margin_x: f64, margin_y: f64) -> Self {
        Self {
            min_x: self.min_x - margin_x,
            min_y: self.min_y - margin_y,
            max_x: self.max_x + margin_x,
            max_y: self.max_y + margin_y,
        }
    }

    pub fn overlaps_x(&self, other: &Self) -> bool {
        self.min_x < other.max_x - EPSILON && self.max_x > other.min_x + EPSILON
    }

    pub fn intersects(&self, other: &Self) -> bool {
        self.overlaps_x(other)
            && self.min_y < other.max_y - EPSILON
            && self.max_y > other.min_y + EPSILON
    }

    pub fn overlap_area(&self, other: &Self) -> f64 {
        let ox = (self.max_x.min(other.max_x) - self.min_x.max(other.min_x)).max(0.0);
        let oy = (self.max_y.min(other.max_y) - self.min_y.max(other.min_y)).max(0.0);
        ox * oy
    }

    pub fn vertical_gap_to(&self, other: &Self) -> f64 {
        if self.max_y <= other.min_y {
            other.min_y - self.max_y
        } else if other.max_y <= self.min_y {
            self.min_y - other.max_y
        } else {
            -((self.max_y.min(other.max_y) - self.min_y.max(other.min_y)).max(0.0))
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArticulationMark {
    pub id: String,
    pub column_index: u32,
    pub kind: ArticulationKind,
    pub side: StaffSide,
    pub anchor_x: f64,
    pub anchor_y: f64,
    pub bounds: BoundingBox,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedArticulation {
    pub id: String,
    pub column_index: u32,
    pub kind: ArticulationKind,
    pub side: StaffSide,
    pub original_bounds: BoundingBox,
    pub placed_bounds: BoundingBox,
    pub shift_y_sp: f64,
    pub stack_index: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObstacleBox {
    pub id: String,
    pub system_index: usize,
    pub side: StaffSide,
    pub is_lyric: bool,
    pub bounds: BoundingBox,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicAnchor {
    pub id: String,
    pub system_index: usize,
    pub level: DynamicLevel,
    pub side: StaffSide,
    pub bounds: BoundingBox,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WedgeSpec {
    pub id: String,
    pub kind: WedgeKind,
    pub side: StaffSide,
    pub start_system: usize,
    pub end_system: usize,
    pub start_x: f64,
    pub end_x: f64,
    pub baseline_y: f64,
    pub start_opening_sp: Option<f64>,
    pub end_opening_sp: Option<f64>,
    pub start_dynamic: Option<DynamicLevel>,
    pub end_dynamic: Option<DynamicLevel>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemHorizontalSpan {
    pub system_index: usize,
    pub content_start_x: f64,
    pub content_end_x: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WedgeLayoutConfig {
    pub min_length_sp: f64,
    pub default_opening_sp: f64,
    pub niente_circle_radius_sp: f64,
    pub stroke_width_sp: f64,
    pub min_clearance_from_articulation_sp: f64,
    pub min_clearance_from_obstacle_sp: f64,
    pub min_clearance_from_lyric_sp: f64,
    pub min_gap_to_dynamic_text_sp: f64,
    pub articulation_stack_gap_sp: f64,
    pub max_avoidance_shift_sp: f64,
    pub max_slope_ratio: f64,
    pub system_break_overhang_sp: f64,
    pub allow_slope_tilt: bool,
}

impl Default for WedgeLayoutConfig {
    fn default() -> Self {
        Self {
            min_length_sp: 1.75,
            default_opening_sp: 1.15,
            niente_circle_radius_sp: 0.36,
            stroke_width_sp: 0.14,
            min_clearance_from_articulation_sp: 0.55,
            min_clearance_from_obstacle_sp: 0.45,
            min_clearance_from_lyric_sp: 0.65,
            min_gap_to_dynamic_text_sp: 0.40,
            articulation_stack_gap_sp: 0.32,
            max_avoidance_shift_sp: 8.0,
            max_slope_ratio: 0.12,
            system_break_overhang_sp: 0.55,
            allow_slope_tilt: true,
        }
    }
}

impl WedgeLayoutConfig {
    pub fn validate(&self) -> Result<(), WedgeSpecError> {
        let checks = [
            (self.min_length_sp, "min_length_sp"),
            (self.default_opening_sp, "default_opening_sp"),
            (self.niente_circle_radius_sp, "niente_circle_radius_sp"),
            (self.stroke_width_sp, "stroke_width_sp"),
            (
                self.min_clearance_from_articulation_sp,
                "min_clearance_from_articulation_sp",
            ),
            (
                self.min_clearance_from_obstacle_sp,
                "min_clearance_from_obstacle_sp",
            ),
            (
                self.min_clearance_from_lyric_sp,
                "min_clearance_from_lyric_sp",
            ),
            (
                self.min_gap_to_dynamic_text_sp,
                "min_gap_to_dynamic_text_sp",
            ),
            (self.articulation_stack_gap_sp, "articulation_stack_gap_sp"),
            (self.max_avoidance_shift_sp, "max_avoidance_shift_sp"),
            (self.max_slope_ratio, "max_slope_ratio"),
            (self.system_break_overhang_sp, "system_break_overhang_sp"),
        ];
        for (value, field) in checks {
            ensure_finite(value, field)?;
        }
        if self.min_length_sp <= 0.0 {
            return Err(WedgeSpecError::InvalidConfig {
                reason: "最小楔形线长度必须大于 0",
            });
        }
        if self.default_opening_sp <= 0.0 {
            return Err(WedgeSpecError::InvalidConfig {
                reason: "默认开口高度必须大于 0",
            });
        }
        if self.stroke_width_sp <= 0.0 {
            return Err(WedgeSpecError::InvalidConfig {
                reason: "线条宽度必须大于 0",
            });
        }
        if self.min_clearance_from_articulation_sp < 0.0
            || self.min_clearance_from_obstacle_sp < 0.0
            || self.min_clearance_from_lyric_sp < 0.0
            || self.min_gap_to_dynamic_text_sp < 0.0
            || self.articulation_stack_gap_sp < 0.0
            || self.max_avoidance_shift_sp < 0.0
            || self.max_slope_ratio < 0.0
            || self.system_break_overhang_sp < 0.0
            || self.niente_circle_radius_sp < 0.0
        {
            return Err(WedgeSpecError::InvalidConfig {
                reason: "避让间距、偏移上限与斜率阈值不能为负数",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WedgeSegment {
    pub system_index: usize,
    pub start_x: f64,
    pub end_x: f64,
    pub start_y: f64,
    pub end_y: f64,
    pub start_opening_sp: f64,
    pub end_opening_sp: f64,
    pub niente_start: bool,
    pub niente_end: bool,
    pub is_continuation_left: bool,
    pub is_continuation_right: bool,
}

impl WedgeSegment {
    pub fn length_sp(&self) -> f64 {
        (self.end_x - self.start_x).max(0.0)
    }

    pub fn slope_ratio(&self) -> f64 {
        let len = self.length_sp();
        if len <= EPSILON {
            0.0
        } else {
            (self.end_y - self.start_y) / len
        }
    }

    pub fn bounds(&self, stroke_width_sp: f64, niente_radius_sp: f64) -> BoundingBox {
        let half_stroke = stroke_width_sp * 0.5;
        let left_extra = if self.niente_start {
            niente_radius_sp * 2.0
        } else {
            0.0
        };
        let right_extra = if self.niente_end {
            niente_radius_sp * 2.0
        } else {
            0.0
        };
        let top_start = self.start_y - self.start_opening_sp * 0.5 - half_stroke;
        let bot_start = self.start_y + self.start_opening_sp * 0.5 + half_stroke;
        let top_end = self.end_y - self.end_opening_sp * 0.5 - half_stroke;
        let bot_end = self.end_y + self.end_opening_sp * 0.5 + half_stroke;
        BoundingBox {
            min_x: self.start_x - left_extra,
            min_y: top_start.min(top_end),
            max_x: self.end_x + right_extra,
            max_y: bot_start.max(bot_end),
        }
    }

    pub fn y_band_at_x(&self, x: f64, stroke_width_sp: f64) -> (f64, f64) {
        let len = self.length_sp();
        let t = if len <= EPSILON {
            0.0
        } else {
            ((x - self.start_x) / len).clamp(0.0, 1.0)
        };
        let center_y = self.start_y + (self.end_y - self.start_y) * t;
        let opening = self.start_opening_sp + (self.end_opening_sp - self.start_opening_sp) * t;
        let half = opening * 0.5 + stroke_width_sp * 0.5;
        (center_y - half, center_y + half)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WedgeLayoutReport {
    pub wedge_id: String,
    pub kind: WedgeKind,
    pub side: StaffSide,
    pub segments: Vec<WedgeSegment>,
    pub placed_articulations: Vec<PlacedArticulation>,
    pub total_shift_y_sp: f64,
    pub max_slope_ratio_observed: f64,
    pub collision_count_before: usize,
    pub collision_count_after: usize,
    pub min_observed_clearance_sp: Option<f64>,
    pub clipped_to_max_shift: bool,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchWedgeLayoutSummary {
    pub reports: Vec<WedgeLayoutReport>,
    pub total_wedges: usize,
    pub total_segments: usize,
    pub total_collisions_before: usize,
    pub total_collisions_after: usize,
    pub total_collisions_resolved: usize,
    pub max_shift_y_sp: f64,
    pub deterministic_hash: u64,
}

fn ensure_finite(value: f64, field: &'static str) -> Result<(), WedgeSpecError> {
    if !value.is_finite() {
        return Err(WedgeSpecError::NonFiniteValue { field });
    }
    Ok(())
}

fn ensure_non_empty(value: &str, field: &'static str) -> Result<(), WedgeSpecError> {
    if value.trim().is_empty() {
        return Err(WedgeSpecError::EmptyIdentifier { field });
    }
    Ok(())
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_bytes(hash, &normalized.to_le_bytes());
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn default_openings(kind: WedgeKind, config: &WedgeLayoutConfig) -> (f64, f64) {
    if kind.is_crescendo() {
        (0.0, config.default_opening_sp)
    } else {
        (config.default_opening_sp, 0.0)
    }
}

fn validate_wedge_spec(
    spec: &WedgeSpec,
    config: &WedgeLayoutConfig,
) -> Result<(f64, f64), WedgeSpecError> {
    ensure_non_empty(&spec.id, "wedge.id")?;
    ensure_finite(spec.start_x, "wedge.start_x")?;
    ensure_finite(spec.end_x, "wedge.end_x")?;
    ensure_finite(spec.baseline_y, "wedge.baseline_y")?;
    if spec.start_system > spec.end_system {
        return Err(WedgeSpecError::InvalidSystemBreakRange {
            start_system: spec.start_system,
            end_system: spec.end_system,
        });
    }
    if spec.start_system == spec.end_system && spec.end_x <= spec.start_x {
        return Err(WedgeSpecError::InvalidWedgeSpan {
            id: spec.id.clone(),
            start_x: spec.start_x,
            end_x: spec.end_x,
        });
    }
    let (def_start, def_end) = default_openings(spec.kind, config);
    let start_open = spec.start_opening_sp.unwrap_or(def_start);
    let end_open = spec.end_opening_sp.unwrap_or(def_end);
    ensure_finite(start_open, "wedge.start_opening_sp")?;
    ensure_finite(end_open, "wedge.end_opening_sp")?;
    if start_open < 0.0 {
        return Err(WedgeSpecError::InvalidOpening {
            id: spec.id.clone(),
            opening_sp: start_open,
        });
    }
    if end_open < 0.0 {
        return Err(WedgeSpecError::InvalidOpening {
            id: spec.id.clone(),
            opening_sp: end_open,
        });
    }
    if spec.start_system == spec.end_system {
        let length = spec.end_x - spec.start_x;
        if length + EPSILON < config.min_length_sp {
            return Err(WedgeSpecError::WedgeTooShort {
                id: spec.id.clone(),
                length_sp: length,
                min_length_sp: config.min_length_sp,
            });
        }
    }
    Ok((start_open, end_open))
}

pub fn resolve_articulation_stack(
    marks: &[ArticulationMark],
    obstacles: &[ObstacleBox],
    config: &WedgeLayoutConfig,
) -> Result<Vec<PlacedArticulation>, WedgeSpecError> {
    config.validate()?;
    let mut seen_ids = BTreeSet::new();
    let mut grouped: BTreeMap<(u32, StaffSide), Vec<&ArticulationMark>> = BTreeMap::new();
    for mark in marks {
        ensure_non_empty(&mark.id, "articulation.id")?;
        ensure_finite(mark.anchor_x, "articulation.anchor_x")?;
        ensure_finite(mark.anchor_y, "articulation.anchor_y")?;
        mark.bounds.validate(&mark.id)?;
        if !seen_ids.insert(mark.id.clone()) {
            return Err(WedgeSpecError::DuplicateIdentifier {
                id: mark.id.clone(),
            });
        }
        grouped
            .entry((mark.column_index, mark.side))
            .or_default()
            .push(mark);
    }
    for obstacle in obstacles {
        ensure_non_empty(&obstacle.id, "obstacle.id")?;
        obstacle.bounds.validate(&obstacle.id)?;
    }

    let mut placed_all = Vec::with_capacity(marks.len());
    for ((col, side), mut list) in grouped {
        list.sort_by(|a, b| {
            a.kind
                .default_stack_rank()
                .cmp(&b.kind.default_stack_rank())
                .then_with(|| a.id.cmp(&b.id))
        });
        let mut cursor_y: Option<f64> = None;
        for (idx, mark) in list.into_iter().enumerate() {
            let mut candidate = mark.bounds;
            for obstacle in obstacles {
                if obstacle.side == side && candidate.intersects(&obstacle.bounds) {
                    let delta = match side {
                        StaffSide::Above => {
                            obstacle.bounds.min_y
                                - config.articulation_stack_gap_sp
                                - candidate.max_y
                        }
                        StaffSide::Below => {
                            obstacle.bounds.max_y + config.articulation_stack_gap_sp
                                - candidate.min_y
                        }
                    };
                    candidate = candidate.translated_y(delta);
                }
            }
            if let Some(edge_y) = cursor_y {
                let delta = match side {
                    StaffSide::Above => {
                        let required_max = edge_y - config.articulation_stack_gap_sp;
                        if candidate.max_y > required_max {
                            required_max - candidate.max_y
                        } else {
                            0.0
                        }
                    }
                    StaffSide::Below => {
                        let required_min = edge_y + config.articulation_stack_gap_sp;
                        if candidate.min_y < required_min {
                            required_min - candidate.min_y
                        } else {
                            0.0
                        }
                    }
                };
                if delta.abs() > EPSILON {
                    candidate = candidate.translated_y(delta);
                }
            }
            let shift = candidate.min_y - mark.bounds.min_y;
            cursor_y = Some(match side {
                StaffSide::Above => candidate.min_y,
                StaffSide::Below => candidate.max_y,
            });
            placed_all.push(PlacedArticulation {
                id: mark.id.clone(),
                column_index: col,
                kind: mark.kind,
                side,
                original_bounds: mark.bounds,
                placed_bounds: candidate,
                shift_y_sp: shift,
                stack_index: idx as u32,
            });
        }
    }
    placed_all.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(placed_all)
}

pub fn compute_wedge_segments(
    spec: &WedgeSpec,
    system_spans: &[SystemHorizontalSpan],
    config: &WedgeLayoutConfig,
) -> Result<Vec<WedgeSegment>, WedgeSpecError> {
    config.validate()?;
    let (start_open, end_open) = validate_wedge_spec(spec, config)?;
    if spec.start_system == spec.end_system {
        return Ok(vec![WedgeSegment {
            system_index: spec.start_system,
            start_x: spec.start_x,
            end_x: spec.end_x,
            start_y: spec.baseline_y,
            end_y: spec.baseline_y,
            start_opening_sp: start_open,
            end_opening_sp: end_open,
            niente_start: spec.kind.has_niente_start(),
            niente_end: spec.kind.has_niente_end(),
            is_continuation_left: false,
            is_continuation_right: false,
        }]);
    }

    let mut span_map = BTreeMap::new();
    for span in system_spans {
        ensure_finite(span.content_start_x, "system.content_start_x")?;
        ensure_finite(span.content_end_x, "system.content_end_x")?;
        if span.content_end_x <= span.content_start_x {
            return Err(WedgeSpecError::NegativeBreakOffset {
                system_index: span.system_index,
            });
        }
        span_map.insert(span.system_index, *span);
    }

    let mut raw_ranges = Vec::new();
    let mut total_length = 0.0;
    for sys_idx in spec.start_system..=spec.end_system {
        let Some(span) = span_map.get(&sys_idx) else {
            return Err(WedgeSpecError::MissingSystemWidth {
                system_index: sys_idx,
            });
        };
        let is_first = sys_idx == spec.start_system;
        let is_last = sys_idx == spec.end_system;
        let sx = if is_first {
            spec.start_x
        } else {
            span.content_start_x
        };
        let ex = if is_last {
            spec.end_x
        } else {
            span.content_end_x + config.system_break_overhang_sp
        };
        if ex <= sx {
            return Err(WedgeSpecError::InvalidWedgeSpan {
                id: spec.id.clone(),
                start_x: sx,
                end_x: ex,
            });
        }
        total_length += ex - sx;
        raw_ranges.push((sys_idx, sx, ex, is_first, is_last));
    }

    if total_length + EPSILON < config.min_length_sp {
        return Err(WedgeSpecError::WedgeTooShort {
            id: spec.id.clone(),
            length_sp: total_length,
            min_length_sp: config.min_length_sp,
        });
    }

    let mut segments = Vec::with_capacity(raw_ranges.len());
    let mut accum = 0.0;
    for (sys_idx, sx, ex, is_first, is_last) in raw_ranges {
        let seg_len = ex - sx;
        let t0 = accum / total_length;
        accum += seg_len;
        let t1 = accum / total_length;
        let o0 = start_open + (end_open - start_open) * t0;
        let o1 = start_open + (end_open - start_open) * t1;
        segments.push(WedgeSegment {
            system_index: sys_idx,
            start_x: sx,
            end_x: ex,
            start_y: spec.baseline_y,
            end_y: spec.baseline_y,
            start_opening_sp: o0,
            end_opening_sp: o1,
            niente_start: is_first && spec.kind.has_niente_start(),
            niente_end: is_last && spec.kind.has_niente_end(),
            is_continuation_left: !is_first,
            is_continuation_right: !is_last,
        });
    }
    Ok(segments)
}

fn trim_segment_against_dynamics(
    segment: &mut WedgeSegment,
    wedge_id: &str,
    side: StaffSide,
    dynamic_anchors: &[DynamicAnchor],
    config: &WedgeLayoutConfig,
) -> Result<(), WedgeSpecError> {
    for anchor in dynamic_anchors {
        ensure_non_empty(&anchor.id, "dynamic.id")?;
        anchor.bounds.validate(&anchor.id)?;
        if anchor.system_index != segment.system_index || anchor.side != side {
            continue;
        }
        let seg_bounds = segment.bounds(config.stroke_width_sp, config.niente_circle_radius_sp);
        if !seg_bounds.intersects(&anchor.bounds) {
            continue;
        }
        let center_seg = (segment.start_x + segment.end_x) * 0.5;
        let center_dyn = anchor.bounds.center_x();
        if center_dyn <= center_seg {
            let new_start = anchor.bounds.max_x + config.min_gap_to_dynamic_text_sp;
            if new_start > segment.start_x {
                segment.start_x = new_start;
            }
        } else {
            let new_end = anchor.bounds.min_x - config.min_gap_to_dynamic_text_sp;
            if new_end < segment.end_x {
                segment.end_x = new_end;
            }
        }
    }
    if segment.end_x <= segment.start_x + EPSILON {
        return Err(WedgeSpecError::OverlapAfterTrim {
            id: wedge_id.to_string(),
        });
    }
    Ok(())
}

fn collect_collision_metrics(
    segment: &WedgeSegment,
    side: StaffSide,
    obstacles: &[ObstacleBox],
    articulations: &[PlacedArticulation],
    config: &WedgeLayoutConfig,
) -> (usize, Option<f64>) {
    let seg_bounds = segment.bounds(config.stroke_width_sp, config.niente_circle_radius_sp);
    let mut collisions = 0usize;
    let mut min_clearance: Option<f64> = None;

    for obs in obstacles {
        if obs.system_index != segment.system_index || obs.side != side {
            continue;
        }
        if !seg_bounds.overlaps_x(&obs.bounds) {
            continue;
        }
        let required = if obs.is_lyric {
            config.min_clearance_from_lyric_sp
        } else {
            config.min_clearance_from_obstacle_sp
        };
        let gap = seg_bounds.vertical_gap_to(&obs.bounds);
        min_clearance = Some(match min_clearance {
            Some(prev) => prev.min(gap),
            None => gap,
        });
        if gap < required - EPSILON {
            collisions += 1;
        }
    }

    for art in articulations {
        if art.side != side {
            continue;
        }
        if !seg_bounds.overlaps_x(&art.placed_bounds) {
            continue;
        }
        let gap = seg_bounds.vertical_gap_to(&art.placed_bounds);
        min_clearance = Some(match min_clearance {
            Some(prev) => prev.min(gap),
            None => gap,
        });
        if gap < config.min_clearance_from_articulation_sp - EPSILON {
            collisions += 1;
        }
    }

    (collisions, min_clearance)
}

fn required_shift_for_box(
    segment: &WedgeSegment,
    side: StaffSide,
    target: &BoundingBox,
    clearance: f64,
    config: &WedgeLayoutConfig,
) -> f64 {
    let seg_bounds = segment.bounds(config.stroke_width_sp, config.niente_circle_radius_sp);
    if !seg_bounds.overlaps_x(target) {
        return 0.0;
    }
    let gap = seg_bounds.vertical_gap_to(target);
    if gap >= clearance - EPSILON {
        return 0.0;
    }
    match side {
        StaffSide::Above => {
            let needed = target.min_y - clearance - seg_bounds.max_y;
            if needed < 0.0 { needed } else { 0.0 }
        }
        StaffSide::Below => {
            let needed = target.max_y + clearance - seg_bounds.min_y;
            if needed > 0.0 { needed } else { 0.0 }
        }
    }
}

fn apply_optional_slope_tilt(
    segment: &mut WedgeSegment,
    side: StaffSide,
    obstacles: &[ObstacleBox],
    articulations: &[PlacedArticulation],
    config: &WedgeLayoutConfig,
) {
    if !config.allow_slope_tilt || config.max_slope_ratio <= EPSILON {
        return;
    }
    let len = segment.length_sp();
    if len <= EPSILON {
        return;
    }
    let mid_x = (segment.start_x + segment.end_x) * 0.5;
    let mut left_need = 0.0f64;
    let mut right_need = 0.0f64;
    let mut any_left = false;
    let mut any_right = false;

    for obs in obstacles {
        if obs.system_index != segment.system_index || obs.side != side {
            continue;
        }
        let req = if obs.is_lyric {
            config.min_clearance_from_lyric_sp
        } else {
            config.min_clearance_from_obstacle_sp
        };
        let shift = required_shift_for_box(segment, side, &obs.bounds, req, config);
        if shift.abs() > EPSILON {
            if obs.bounds.center_x() < mid_x {
                any_left = true;
                left_need = if side == StaffSide::Above {
                    left_need.min(shift)
                } else {
                    left_need.max(shift)
                };
            } else {
                any_right = true;
                right_need = if side == StaffSide::Above {
                    right_need.min(shift)
                } else {
                    right_need.max(shift)
                };
            }
        }
    }

    for art in articulations {
        if art.side != side {
            continue;
        }
        let shift = required_shift_for_box(
            segment,
            side,
            &art.placed_bounds,
            config.min_clearance_from_articulation_sp,
            config,
        );
        if shift.abs() > EPSILON {
            if art.placed_bounds.center_x() < mid_x {
                any_left = true;
                left_need = if side == StaffSide::Above {
                    left_need.min(shift)
                } else {
                    left_need.max(shift)
                };
            } else {
                any_right = true;
                right_need = if side == StaffSide::Above {
                    right_need.min(shift)
                } else {
                    right_need.max(shift)
                };
            }
        }
    }

    if any_left != any_right {
        let diff = (right_need - left_need)
            .clamp(-config.max_slope_ratio * len, config.max_slope_ratio * len);
        let half_diff = diff * 0.5;
        let cand_start = segment.start_y - half_diff;
        let cand_end = segment.end_y + half_diff;
        let mut test_seg = segment.clone();
        test_seg.start_y = cand_start;
        test_seg.end_y = cand_end;
        let (before, _) =
            collect_collision_metrics(segment, side, obstacles, articulations, config);
        let (after, _) =
            collect_collision_metrics(&test_seg, side, obstacles, articulations, config);
        if after <= before {
            segment.start_y = cand_start;
            segment.end_y = cand_end;
        }
    }
}

fn compute_report_fingerprint(
    wedge_id: &str,
    segments: &[WedgeSegment],
    placed_articulations: &[PlacedArticulation],
    collisions_after: usize,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update_bytes(&mut hash, wedge_id.as_bytes());
    fnv1a_update_u64(&mut hash, segments.len() as u64);
    for seg in segments {
        fnv1a_update_u64(&mut hash, seg.system_index as u64);
        fnv1a_update_f64(&mut hash, seg.start_x);
        fnv1a_update_f64(&mut hash, seg.end_x);
        fnv1a_update_f64(&mut hash, seg.start_y);
        fnv1a_update_f64(&mut hash, seg.end_y);
        fnv1a_update_f64(&mut hash, seg.start_opening_sp);
        fnv1a_update_f64(&mut hash, seg.end_opening_sp);
    }
    fnv1a_update_u64(&mut hash, placed_articulations.len() as u64);
    for art in placed_articulations {
        fnv1a_update_bytes(&mut hash, art.id.as_bytes());
        fnv1a_update_f64(&mut hash, art.placed_bounds.min_y);
        fnv1a_update_f64(&mut hash, art.placed_bounds.max_y);
    }
    fnv1a_update_u64(&mut hash, collisions_after as u64);
    hash
}

pub fn layout_wedge_with_avoidance(
    spec: &WedgeSpec,
    system_spans: &[SystemHorizontalSpan],
    articulations: &[ArticulationMark],
    obstacles: &[ObstacleBox],
    dynamic_anchors: &[DynamicAnchor],
    config: &WedgeLayoutConfig,
) -> Result<WedgeLayoutReport, WedgeSpecError> {
    config.validate()?;
    let placed_articulations = resolve_articulation_stack(articulations, obstacles, config)?;
    let mut segments = compute_wedge_segments(spec, system_spans, config)?;

    let mut total_collisions_before = 0usize;
    let mut total_collisions_after = 0usize;
    let mut max_shift = 0.0f64;
    let mut max_slope = 0.0f64;
    let mut min_clearance: Option<f64> = None;
    let mut clipped = false;

    for segment in &mut segments {
        trim_segment_against_dynamics(segment, &spec.id, spec.side, dynamic_anchors, config)?;
        let (before, _) =
            collect_collision_metrics(segment, spec.side, obstacles, &placed_articulations, config);
        total_collisions_before += before;

        let mut cumulative_shift = 0.0f64;
        for _ in 0..4 {
            let mut step_shift = 0.0f64;
            for obs in obstacles {
                if obs.system_index != segment.system_index || obs.side != spec.side {
                    continue;
                }
                let req = if obs.is_lyric {
                    config.min_clearance_from_lyric_sp
                } else {
                    config.min_clearance_from_obstacle_sp
                };
                let needed = required_shift_for_box(segment, spec.side, &obs.bounds, req, config);
                step_shift = match spec.side {
                    StaffSide::Above => step_shift.min(needed),
                    StaffSide::Below => step_shift.max(needed),
                };
            }
            for art in &placed_articulations {
                if art.side != spec.side {
                    continue;
                }
                let needed = required_shift_for_box(
                    segment,
                    spec.side,
                    &art.placed_bounds,
                    config.min_clearance_from_articulation_sp,
                    config,
                );
                step_shift = match spec.side {
                    StaffSide::Above => step_shift.min(needed),
                    StaffSide::Below => step_shift.max(needed),
                };
            }
            if step_shift.abs() <= EPSILON {
                break;
            }
            let remaining = config.max_avoidance_shift_sp - cumulative_shift.abs();
            let applied = if step_shift.abs() > remaining {
                clipped = true;
                step_shift.signum() * remaining.max(0.0)
            } else {
                step_shift
            };
            if applied.abs() <= EPSILON {
                break;
            }
            segment.start_y += applied;
            segment.end_y += applied;
            cumulative_shift += applied;
        }

        if config.allow_slope_tilt && !clipped {
            apply_optional_slope_tilt(segment, spec.side, obstacles, &placed_articulations, config);
        }

        let (after, seg_clearance) =
            collect_collision_metrics(segment, spec.side, obstacles, &placed_articulations, config);
        total_collisions_after += after;
        if let Some(c) = seg_clearance {
            min_clearance = Some(match min_clearance {
                Some(prev) => prev.min(c),
                None => c,
            });
        }
        max_shift = max_shift.max(cumulative_shift.abs());
        max_slope = max_slope.max(segment.slope_ratio().abs());
    }

    let fingerprint = compute_report_fingerprint(
        &spec.id,
        &segments,
        &placed_articulations,
        total_collisions_after,
    );

    Ok(WedgeLayoutReport {
        wedge_id: spec.id.clone(),
        kind: spec.kind,
        side: spec.side,
        segments,
        placed_articulations,
        total_shift_y_sp: max_shift,
        max_slope_ratio_observed: max_slope,
        collision_count_before: total_collisions_before,
        collision_count_after: total_collisions_after,
        min_observed_clearance_sp: min_clearance,
        clipped_to_max_shift: clipped,
        fingerprint,
    })
}

pub fn layout_wedge_batch(
    specs: &[WedgeSpec],
    system_spans: &[SystemHorizontalSpan],
    articulations: &[ArticulationMark],
    obstacles: &[ObstacleBox],
    dynamic_anchors: &[DynamicAnchor],
    config: &WedgeLayoutConfig,
) -> Result<BatchWedgeLayoutSummary, WedgeSpecError> {
    config.validate()?;
    let mut ordered_specs: BTreeMap<String, &WedgeSpec> = BTreeMap::new();
    for spec in specs {
        ensure_non_empty(&spec.id, "wedge.id")?;
        if ordered_specs.insert(spec.id.clone(), spec).is_some() {
            return Err(WedgeSpecError::DuplicateIdentifier {
                id: spec.id.clone(),
            });
        }
    }

    let mut reports = Vec::with_capacity(ordered_specs.len());
    let mut total_segments = 0usize;
    let mut total_before = 0usize;
    let mut total_after = 0usize;
    let mut max_shift = 0.0f64;
    let mut combined_hash = FNV_OFFSET_BASIS;

    for (_, spec) in ordered_specs {
        let report = layout_wedge_with_avoidance(
            spec,
            system_spans,
            articulations,
            obstacles,
            dynamic_anchors,
            config,
        )?;
        total_segments += report.segments.len();
        total_before += report.collision_count_before;
        total_after += report.collision_count_after;
        max_shift = max_shift.max(report.total_shift_y_sp);
        fnv1a_update_u64(&mut combined_hash, report.fingerprint);
        reports.push(report);
    }

    Ok(BatchWedgeLayoutSummary {
        total_wedges: reports.len(),
        reports,
        total_segments,
        total_collisions_before: total_before,
        total_collisions_after: total_after,
        total_collisions_resolved: total_before.saturating_sub(total_after),
        max_shift_y_sp: max_shift,
        deterministic_hash: combined_hash,
    })
}

pub fn validate_zero_overlap(
    report: &WedgeLayoutReport,
    obstacles: &[ObstacleBox],
    config: &WedgeLayoutConfig,
) -> Result<bool, WedgeSpecError> {
    config.validate()?;
    for seg in &report.segments {
        let (count, _) = collect_collision_metrics(
            seg,
            report.side,
            obstacles,
            &report.placed_articulations,
            config,
        );
        if count > 0 {
            return Ok(false);
        }
    }
    Ok(true)
}
