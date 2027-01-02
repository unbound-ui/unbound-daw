use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_MIN_APERTURE_SP: f64 = 0.85;
const DEFAULT_MAX_APERTURE_SP: f64 = 1.65;
const DEFAULT_BASE_APERTURE_SP: f64 = 1.25;
const DEFAULT_SPAN_REFERENCE_SP: f64 = 12.0;
const DEFAULT_SPAN_GAIN: f64 = 0.035;
const DEFAULT_FLARED_MULTIPLIER: f64 = 1.35;
const DEFAULT_NIENTE_RADIUS_SP: f64 = 0.32;
const DEFAULT_NIENTE_GAP_SP: f64 = 0.14;
const DEFAULT_HAIRPIN_STROKE_SP: f64 = 0.11;
const DEFAULT_MIN_DYNAMIC_GAP_SP: f64 = 0.55;
const DEFAULT_MIN_HAIRPIN_SPAN_SP: f64 = 2.0;
const DEFAULT_LEDGER_CLEARANCE_SP: f64 = 0.9;
const DEFAULT_BASELINE_GROUP_TOLERANCE_SP: f64 = 1.5;
const DEFAULT_BREAK_OVERHANG_SP: f64 = 0.65;
const DEFAULT_STAFF_BOTTOM_Y_SP: f64 = 4.0;
const DEFAULT_BASELINE_OFFSET_BELOW_STAFF_SP: f64 = 2.2;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq)]
pub enum HairpinSpecError {
    InvalidParameter {
        field: &'static str,
        reason: String,
    },
    InvalidRange {
        field: &'static str,
        start: f64,
        end: f64,
    },
    EmptyInput {
        context: &'static str,
    },
    InsufficientSpan {
        hairpin_id: String,
        available_sp: f64,
        minimum_sp: f64,
    },
    DuplicateIdentifier {
        kind: &'static str,
        id: String,
    },
    UnsortedSegments {
        system_index: usize,
    },
    MissingCoveringSegment {
        hairpin_id: String,
    },
}

impl fmt::Display for HairpinSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter { field, reason } => {
                write!(f, "参数 {} 无效：{}", field, reason)
            }
            Self::InvalidRange { field, start, end } => {
                write!(
                    f,
                    "区间 {} 无效：起点 {} 必须小于终点 {}",
                    field, start, end
                )
            }
            Self::EmptyInput { context } => {
                write!(f, "输入集合 {} 不能为空", context)
            }
            Self::InsufficientSpan {
                hairpin_id,
                available_sp,
                minimum_sp,
            } => {
                write!(
                    f,
                    "发夹线 {} 可用跨度 {:.3} 谱间不足，最小要求为 {:.3} 谱间",
                    hairpin_id, available_sp, minimum_sp
                )
            }
            Self::DuplicateIdentifier { kind, id } => {
                write!(f, "存在重复的 {} 标识符：{}", kind, id)
            }
            Self::UnsortedSegments { system_index } => {
                write!(f, "跨行谱表段顺序非法，异常行索引：{}", system_index)
            }
            Self::MissingCoveringSegment { hairpin_id } => {
                write!(f, "发夹线 {} 未能匹配到任何谱表行区段", hairpin_id)
            }
        }
    }
}

impl std::error::Error for HairpinSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HairpinKind {
    Crescendo,
    Diminuendo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HairpinTipStyle {
    ClosedTip,
    NienteCircle,
    FlaredOpen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ApertureInterpolation {
    Linear,
    GentleEaseIn,
    GentleEaseOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DynamicMarkingKind {
    Pppp,
    Ppp,
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
    Fff,
    Ffff,
    Sfz,
    Fp,
    Rfz,
}

impl DynamicMarkingKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pppp => "pppp",
            Self::Ppp => "ppp",
            Self::Pp => "pp",
            Self::P => "p",
            Self::Mp => "mp",
            Self::Mf => "mf",
            Self::F => "f",
            Self::Ff => "ff",
            Self::Fff => "fff",
            Self::Ffff => "ffff",
            Self::Sfz => "sfz",
            Self::Fp => "fp",
            Self::Rfz => "rfz",
        }
    }

    pub fn intensity_rank(self) -> u8 {
        match self {
            Self::Pppp => 0,
            Self::Ppp => 1,
            Self::Pp => 2,
            Self::P => 3,
            Self::Mp => 4,
            Self::Mf => 5,
            Self::F => 6,
            Self::Ff => 7,
            Self::Fff => 8,
            Self::Ffff => 9,
            Self::Fp => 6,
            Self::Rfz => 7,
            Self::Sfz => 8,
        }
    }

    pub fn optical_width_sp(self) -> f64 {
        match self {
            Self::Pppp => 3.55,
            Self::Ppp => 2.75,
            Self::Pp => 1.95,
            Self::P => 1.05,
            Self::Mp => 2.15,
            Self::Mf => 2.05,
            Self::F => 0.95,
            Self::Ff => 1.80,
            Self::Fff => 2.60,
            Self::Ffff => 3.40,
            Self::Sfz => 2.55,
            Self::Fp => 1.90,
            Self::Rfz => 2.65,
        }
    }

    pub fn ascent_sp(self) -> f64 {
        match self {
            Self::Pppp | Self::Ppp | Self::Pp | Self::P => 0.90,
            Self::Mp => 0.92,
            Self::Mf | Self::F | Self::Ff | Self::Fff | Self::Ffff => 1.38,
            Self::Sfz | Self::Fp | Self::Rfz => 1.35,
        }
    }

    pub fn descent_sp(self) -> f64 {
        match self {
            Self::Pppp | Self::Ppp | Self::Pp | Self::P | Self::Mp | Self::Fp => 0.62,
            Self::Mf => 0.58,
            Self::F | Self::Ff | Self::Fff | Self::Ffff => 0.56,
            Self::Sfz | Self::Rfz => 0.58,
        }
    }

    pub fn baseline_bias_sp(self) -> f64 {
        match self {
            Self::Pppp | Self::Ppp | Self::Pp | Self::P => 0.0,
            Self::Mp => 0.02,
            Self::Mf | Self::F | Self::Ff | Self::Fff | Self::Ffff => -0.04,
            Self::Sfz | Self::Fp | Self::Rfz => -0.02,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HairpinConfig {
    pub min_aperture_sp: f64,
    pub max_aperture_sp: f64,
    pub base_aperture_sp: f64,
    pub span_reference_sp: f64,
    pub span_gain: f64,
    pub flared_multiplier: f64,
    pub niente_radius_sp: f64,
    pub niente_gap_sp: f64,
    pub stroke_width_sp: f64,
    pub min_dynamic_gap_sp: f64,
    pub min_hairpin_span_sp: f64,
    pub ledger_clearance_sp: f64,
    pub baseline_group_tolerance_sp: f64,
    pub break_overhang_sp: f64,
    pub staff_bottom_y_sp: f64,
    pub default_baseline_offset_sp: f64,
    pub interpolation: ApertureInterpolation,
}

impl Default for HairpinConfig {
    fn default() -> Self {
        Self {
            min_aperture_sp: DEFAULT_MIN_APERTURE_SP,
            max_aperture_sp: DEFAULT_MAX_APERTURE_SP,
            base_aperture_sp: DEFAULT_BASE_APERTURE_SP,
            span_reference_sp: DEFAULT_SPAN_REFERENCE_SP,
            span_gain: DEFAULT_SPAN_GAIN,
            flared_multiplier: DEFAULT_FLARED_MULTIPLIER,
            niente_radius_sp: DEFAULT_NIENTE_RADIUS_SP,
            niente_gap_sp: DEFAULT_NIENTE_GAP_SP,
            stroke_width_sp: DEFAULT_HAIRPIN_STROKE_SP,
            min_dynamic_gap_sp: DEFAULT_MIN_DYNAMIC_GAP_SP,
            min_hairpin_span_sp: DEFAULT_MIN_HAIRPIN_SPAN_SP,
            ledger_clearance_sp: DEFAULT_LEDGER_CLEARANCE_SP,
            baseline_group_tolerance_sp: DEFAULT_BASELINE_GROUP_TOLERANCE_SP,
            break_overhang_sp: DEFAULT_BREAK_OVERHANG_SP,
            staff_bottom_y_sp: DEFAULT_STAFF_BOTTOM_Y_SP,
            default_baseline_offset_sp: DEFAULT_BASELINE_OFFSET_BELOW_STAFF_SP,
            interpolation: ApertureInterpolation::Linear,
        }
    }
}

impl HairpinConfig {
    pub fn validate(&self) -> Result<(), HairpinSpecError> {
        require_positive_finite("min_aperture_sp", self.min_aperture_sp)?;
        require_positive_finite("max_aperture_sp", self.max_aperture_sp)?;
        require_positive_finite("base_aperture_sp", self.base_aperture_sp)?;
        require_positive_finite("span_reference_sp", self.span_reference_sp)?;
        require_non_negative_finite("span_gain", self.span_gain)?;
        require_positive_finite("flared_multiplier", self.flared_multiplier)?;
        require_positive_finite("niente_radius_sp", self.niente_radius_sp)?;
        require_non_negative_finite("niente_gap_sp", self.niente_gap_sp)?;
        require_positive_finite("stroke_width_sp", self.stroke_width_sp)?;
        require_non_negative_finite("min_dynamic_gap_sp", self.min_dynamic_gap_sp)?;
        require_positive_finite("min_hairpin_span_sp", self.min_hairpin_span_sp)?;
        require_non_negative_finite("ledger_clearance_sp", self.ledger_clearance_sp)?;
        require_non_negative_finite(
            "baseline_group_tolerance_sp",
            self.baseline_group_tolerance_sp,
        )?;
        require_non_negative_finite("break_overhang_sp", self.break_overhang_sp)?;
        require_finite("staff_bottom_y_sp", self.staff_bottom_y_sp)?;
        require_non_negative_finite(
            "default_baseline_offset_sp",
            self.default_baseline_offset_sp,
        )?;

        if self.min_aperture_sp > self.max_aperture_sp {
            return Err(HairpinSpecError::InvalidParameter {
                field: "min_aperture_sp",
                reason: String::from("最小开口高度不能大于最大开口高度"),
            });
        }
        if self.base_aperture_sp < self.min_aperture_sp
            || self.base_aperture_sp > self.max_aperture_sp
        {
            return Err(HairpinSpecError::InvalidParameter {
                field: "base_aperture_sp",
                reason: String::from("基准开口高度必须位于最小与最大开口高度区间内"),
            });
        }
        if self.flared_multiplier < 1.0 {
            return Err(HairpinSpecError::InvalidParameter {
                field: "flared_multiplier",
                reason: String::from("喇叭形展开倍率不能小于 1.0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HairpinSpec {
    pub id: String,
    pub kind: HairpinKind,
    pub start_beat: f64,
    pub end_beat: f64,
    pub raw_start_x_sp: f64,
    pub raw_end_x_sp: f64,
    pub start_tip: HairpinTipStyle,
    pub end_tip: HairpinTipStyle,
    pub start_dynamic: Option<DynamicMarkingKind>,
    pub end_dynamic: Option<DynamicMarkingKind>,
    pub explicit_aperture_ratio: Option<f64>,
    pub preferred_baseline_y_sp: Option<f64>,
}

impl HairpinSpec {
    pub fn validate(&self) -> Result<(), HairpinSpecError> {
        if self.id.trim().is_empty() {
            return Err(HairpinSpecError::InvalidParameter {
                field: "id",
                reason: String::from("发夹线标识符不能为空"),
            });
        }
        require_finite("start_beat", self.start_beat)?;
        require_finite("end_beat", self.end_beat)?;
        if self.start_beat >= self.end_beat {
            return Err(HairpinSpecError::InvalidRange {
                field: "beat_span",
                start: self.start_beat,
                end: self.end_beat,
            });
        }
        require_finite("raw_start_x_sp", self.raw_start_x_sp)?;
        require_finite("raw_end_x_sp", self.raw_end_x_sp)?;
        if self.raw_start_x_sp >= self.raw_end_x_sp {
            return Err(HairpinSpecError::InvalidRange {
                field: "x_span_sp",
                start: self.raw_start_x_sp,
                end: self.raw_end_x_sp,
            });
        }
        if let Some(ratio) = self.explicit_aperture_ratio {
            require_positive_finite("explicit_aperture_ratio", ratio)?;
            if ratio > 2.5 {
                return Err(HairpinSpecError::InvalidParameter {
                    field: "explicit_aperture_ratio",
                    reason: String::from("显式开口比例不能超过 2.5"),
                });
            }
        }
        if let Some(y) = self.preferred_baseline_y_sp {
            require_finite("preferred_baseline_y_sp", y)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HairpinApertureResult {
    pub kind: HairpinKind,
    pub start_aperture_sp: f64,
    pub end_aperture_sp: f64,
    pub max_aperture_sp: f64,
    pub aperture_ratio: f64,
    pub half_start_sp: f64,
    pub half_end_sp: f64,
    pub niente_circle_center_offset_sp: f64,
    pub niente_radius_sp: f64,
    pub has_niente_start: bool,
    pub has_niente_end: bool,
    pub stroke_width_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicAnchor {
    pub id: String,
    pub kind: DynamicMarkingKind,
    pub system_index: usize,
    pub center_x_sp: f64,
    pub raw_baseline_y_sp: f64,
}

impl DynamicAnchor {
    pub fn validate(&self) -> Result<(), HairpinSpecError> {
        if self.id.trim().is_empty() {
            return Err(HairpinSpecError::InvalidParameter {
                field: "id",
                reason: String::from("力度记号标识符不能为空"),
            });
        }
        require_finite("center_x_sp", self.center_x_sp)?;
        require_finite("raw_baseline_y_sp", self.raw_baseline_y_sp)?;
        Ok(())
    }

    pub fn left_edge_sp(&self) -> f64 {
        self.center_x_sp - self.kind.optical_width_sp() * 0.5
    }

    pub fn right_edge_sp(&self) -> f64 {
        self.center_x_sp + self.kind.optical_width_sp() * 0.5
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignedDynamicPlacement {
    pub id: String,
    pub kind: DynamicMarkingKind,
    pub system_index: usize,
    pub center_x_sp: f64,
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub aligned_baseline_y_sp: f64,
    pub visual_baseline_y_sp: f64,
    pub gap_adjusted_dx_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicHairpinGapAdjustment {
    pub hairpin_id: String,
    pub left_dynamic_id: Option<String>,
    pub right_dynamic_id: Option<String>,
    pub adjusted_start_x_sp: f64,
    pub adjusted_end_x_sp: f64,
    pub left_clearance_sp: f64,
    pub right_clearance_sp: f64,
    pub shifted_start_sp: f64,
    pub shifted_end_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemSegmentSpan {
    pub system_index: usize,
    pub start_beat: f64,
    pub end_beat: f64,
    pub x_start_sp: f64,
    pub x_end_sp: f64,
    pub start_bar: u32,
    pub end_bar: u32,
}

impl SystemSegmentSpan {
    pub fn validate(&self) -> Result<(), HairpinSpecError> {
        require_finite("start_beat", self.start_beat)?;
        require_finite("end_beat", self.end_beat)?;
        if self.start_beat >= self.end_beat {
            return Err(HairpinSpecError::InvalidRange {
                field: "segment_beat_span",
                start: self.start_beat,
                end: self.end_beat,
            });
        }
        require_finite("x_start_sp", self.x_start_sp)?;
        require_finite("x_end_sp", self.x_end_sp)?;
        if self.x_start_sp >= self.x_end_sp {
            return Err(HairpinSpecError::InvalidRange {
                field: "segment_x_span_sp",
                start: self.x_start_sp,
                end: self.x_end_sp,
            });
        }
        if self.start_bar > self.end_bar {
            return Err(HairpinSpecError::InvalidParameter {
                field: "start_bar",
                reason: String::from("起始小节号不能大于结束小节号"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HairpinRenderSegment {
    pub hairpin_id: String,
    pub kind: HairpinKind,
    pub system_index: usize,
    pub segment_index: usize,
    pub total_segments: usize,
    pub start_bar: u32,
    pub end_bar: u32,
    pub start_beat: f64,
    pub end_beat: f64,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub start_aperture_sp: f64,
    pub end_aperture_sp: f64,
    pub start_ratio: f64,
    pub end_ratio: f64,
    pub has_niente_start: bool,
    pub has_niente_end: bool,
    pub is_continuation_from_prev: bool,
    pub continues_to_next: bool,
    pub baseline_y_sp: f64,
    pub ledger_shift_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObstacleKind {
    LedgerLine,
    Stem,
    Slur,
    Lyric,
    Articulation,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaffObstacle {
    pub system_index: usize,
    pub kind: ObstacleKind,
    pub x_start_sp: f64,
    pub x_end_sp: f64,
    pub bottom_y_sp: f64,
}

impl StaffObstacle {
    pub fn validate(&self) -> Result<(), HairpinSpecError> {
        require_finite("x_start_sp", self.x_start_sp)?;
        require_finite("x_end_sp", self.x_end_sp)?;
        require_finite("bottom_y_sp", self.bottom_y_sp)?;
        if self.x_start_sp > self.x_end_sp {
            return Err(HairpinSpecError::InvalidRange {
                field: "obstacle_x_span_sp",
                start: self.x_start_sp,
                end: self.x_end_sp,
            });
        }
        Ok(())
    }

    fn overlaps_x(&self, x_start: f64, x_end: f64) -> bool {
        self.x_start_sp <= x_end && self.x_end_sp >= x_start
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemHairpinLayoutSummary {
    pub system_count: usize,
    pub segment_count: usize,
    pub dynamic_count: usize,
    pub shifted_system_count: usize,
    pub max_ledger_shift_sp: f64,
    pub system_baselines_sp: BTreeMap<usize, f64>,
    pub system_segment_counts: BTreeMap<usize, usize>,
    pub dynamic_labels_seen: BTreeSet<String>,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreHairpinLayoutPlan {
    pub segments: Vec<HairpinRenderSegment>,
    pub dynamics: Vec<AlignedDynamicPlacement>,
    pub summary: SystemHairpinLayoutSummary,
}

fn require_finite(field: &'static str, value: f64) -> Result<(), HairpinSpecError> {
    if !value.is_finite() {
        return Err(HairpinSpecError::InvalidParameter {
            field,
            reason: String::from("数值必须为有限浮点数"),
        });
    }
    Ok(())
}

fn require_positive_finite(field: &'static str, value: f64) -> Result<(), HairpinSpecError> {
    require_finite(field, value)?;
    if value <= 0.0 {
        return Err(HairpinSpecError::InvalidParameter {
            field,
            reason: String::from("数值必须严格大于 0"),
        });
    }
    Ok(())
}

fn require_non_negative_finite(field: &'static str, value: f64) -> Result<(), HairpinSpecError> {
    require_finite(field, value)?;
    if value < 0.0 {
        return Err(HairpinSpecError::InvalidParameter {
            field,
            reason: String::from("数值不能为负数"),
        });
    }
    Ok(())
}

fn apply_interpolation(t: f64, mode: ApertureInterpolation) -> f64 {
    let clamped = t.clamp(0.0, 1.0);
    match mode {
        ApertureInterpolation::Linear => clamped,
        ApertureInterpolation::GentleEaseIn => clamped * clamped * (1.25 - 0.25 * clamped),
        ApertureInterpolation::GentleEaseOut => {
            let inv = 1.0 - clamped;
            1.0 - inv * inv * (1.25 - 0.25 * inv)
        }
    }
}

fn dynamic_delta_boost(start: Option<DynamicMarkingKind>, end: Option<DynamicMarkingKind>) -> f64 {
    match (start, end) {
        (Some(s), Some(e)) => {
            let diff = (e.intensity_rank() as i32 - s.intensity_rank() as i32).abs() as f64;
            (diff * 0.055).min(0.32)
        }
        _ => 0.0,
    }
}

pub fn compute_hairpin_aperture(
    spec: &HairpinSpec,
    config: &HairpinConfig,
) -> Result<HairpinApertureResult, HairpinSpecError> {
    config.validate()?;
    spec.validate()?;

    let span_sp = spec.raw_end_x_sp - spec.raw_start_x_sp;
    let span_factor = ((span_sp - config.span_reference_sp) * config.span_gain).clamp(-0.28, 0.35);
    let delta_factor = dynamic_delta_boost(spec.start_dynamic, spec.end_dynamic);
    let computed_ratio = (1.0 + span_factor + delta_factor).clamp(0.68, 1.45);
    let ratio = spec.explicit_aperture_ratio.unwrap_or(computed_ratio);

    let mut max_aperture =
        (config.base_aperture_sp * ratio).clamp(config.min_aperture_sp, config.max_aperture_sp);

    let has_niente_start = matches!(spec.kind, HairpinKind::Crescendo)
        && matches!(spec.start_tip, HairpinTipStyle::NienteCircle);
    let has_niente_end = matches!(spec.kind, HairpinKind::Diminuendo)
        && matches!(spec.end_tip, HairpinTipStyle::NienteCircle);

    let is_flared_open = match spec.kind {
        HairpinKind::Crescendo => matches!(spec.end_tip, HairpinTipStyle::FlaredOpen),
        HairpinKind::Diminuendo => matches!(spec.start_tip, HairpinTipStyle::FlaredOpen),
    };
    if is_flared_open {
        max_aperture = (max_aperture * config.flared_multiplier).min(config.max_aperture_sp * 1.25);
    }

    let (start_aperture_sp, end_aperture_sp) = match spec.kind {
        HairpinKind::Crescendo => (0.0, max_aperture),
        HairpinKind::Diminuendo => (max_aperture, 0.0),
    };

    let niente_radius_sp = if has_niente_start || has_niente_end {
        config.niente_radius_sp
    } else {
        0.0
    };
    let niente_circle_center_offset_sp = if has_niente_start || has_niente_end {
        config.niente_radius_sp + config.niente_gap_sp
    } else {
        0.0
    };

    Ok(HairpinApertureResult {
        kind: spec.kind,
        start_aperture_sp,
        end_aperture_sp,
        max_aperture_sp: max_aperture,
        aperture_ratio: max_aperture / config.base_aperture_sp,
        half_start_sp: start_aperture_sp * 0.5,
        half_end_sp: end_aperture_sp * 0.5,
        niente_circle_center_offset_sp,
        niente_radius_sp,
        has_niente_start,
        has_niente_end,
        stroke_width_sp: config.stroke_width_sp,
    })
}

pub fn align_dynamic_baselines(
    dynamics: &[DynamicAnchor],
    config: &HairpinConfig,
) -> Result<Vec<AlignedDynamicPlacement>, HairpinSpecError> {
    config.validate()?;
    if dynamics.is_empty() {
        return Ok(Vec::new());
    }

    let mut seen_ids = BTreeSet::new();
    let mut by_system: BTreeMap<usize, Vec<&DynamicAnchor>> = BTreeMap::new();
    for item in dynamics {
        item.validate()?;
        if !seen_ids.insert(item.id.as_str()) {
            return Err(HairpinSpecError::DuplicateIdentifier {
                kind: "力度记号",
                id: item.id.clone(),
            });
        }
        by_system.entry(item.system_index).or_default().push(item);
    }

    let mut placed = Vec::with_capacity(dynamics.len());
    for (system_index, mut items) in by_system {
        items.sort_by(|a, b| a.center_x_sp.total_cmp(&b.center_x_sp));

        let mut max_raw_y = f64::NEG_INFINITY;
        for item in &items {
            if item.raw_baseline_y_sp > max_raw_y {
                max_raw_y = item.raw_baseline_y_sp;
            }
        }
        let shared_y = max_raw_y.max(config.staff_bottom_y_sp + config.default_baseline_offset_sp);

        let mut prev_right: Option<f64> = None;
        for item in items {
            let half_w = item.kind.optical_width_sp() * 0.5;
            let mut center_x = item.center_x_sp;
            let mut dx = 0.0;
            if let Some(prev_r) = prev_right {
                let min_left = prev_r + config.min_dynamic_gap_sp;
                let raw_left = center_x - half_w;
                if raw_left < min_left {
                    dx = min_left - raw_left;
                    center_x += dx;
                }
            }
            let left_x = center_x - half_w;
            let right_x = center_x + half_w;
            prev_right = Some(right_x);

            placed.push(AlignedDynamicPlacement {
                id: item.id.clone(),
                kind: item.kind,
                system_index,
                center_x_sp: center_x,
                left_x_sp: left_x,
                right_x_sp: right_x,
                aligned_baseline_y_sp: shared_y,
                visual_baseline_y_sp: shared_y + item.kind.baseline_bias_sp(),
                gap_adjusted_dx_sp: dx,
            });
        }
    }

    Ok(placed)
}

pub fn resolve_dynamic_hairpin_clearance(
    spec: &HairpinSpec,
    left_dynamic: Option<&AlignedDynamicPlacement>,
    right_dynamic: Option<&AlignedDynamicPlacement>,
    config: &HairpinConfig,
) -> Result<DynamicHairpinGapAdjustment, HairpinSpecError> {
    config.validate()?;
    spec.validate()?;

    let aperture = compute_hairpin_aperture(spec, config)?;
    let left_niente_pad = if aperture.has_niente_start {
        aperture.niente_circle_center_offset_sp + aperture.niente_radius_sp
    } else {
        0.0
    };
    let right_niente_pad = if aperture.has_niente_end {
        aperture.niente_circle_center_offset_sp + aperture.niente_radius_sp
    } else {
        0.0
    };

    let mut start_x = spec.raw_start_x_sp;
    let mut end_x = spec.raw_end_x_sp;

    if let Some(left) = left_dynamic {
        let min_start = left.right_x_sp + config.min_dynamic_gap_sp + left_niente_pad;
        if start_x < min_start {
            start_x = min_start;
        }
    }
    if let Some(right) = right_dynamic {
        let max_end = right.left_x_sp - config.min_dynamic_gap_sp - right_niente_pad;
        if end_x > max_end {
            end_x = max_end;
        }
    }

    let available = end_x - start_x;
    if available < config.min_hairpin_span_sp {
        return Err(HairpinSpecError::InsufficientSpan {
            hairpin_id: spec.id.clone(),
            available_sp: available,
            minimum_sp: config.min_hairpin_span_sp,
        });
    }

    let left_clearance = match left_dynamic {
        Some(left) => (start_x - left_niente_pad) - left.right_x_sp,
        None => config.min_dynamic_gap_sp,
    };
    let right_clearance = match right_dynamic {
        Some(right) => right.left_x_sp - (end_x + right_niente_pad),
        None => config.min_dynamic_gap_sp,
    };

    Ok(DynamicHairpinGapAdjustment {
        hairpin_id: spec.id.clone(),
        left_dynamic_id: left_dynamic.map(|d| d.id.clone()),
        right_dynamic_id: right_dynamic.map(|d| d.id.clone()),
        adjusted_start_x_sp: start_x,
        adjusted_end_x_sp: end_x,
        left_clearance_sp: left_clearance,
        right_clearance_sp: right_clearance,
        shifted_start_sp: start_x - spec.raw_start_x_sp,
        shifted_end_sp: end_x - spec.raw_end_x_sp,
    })
}

pub fn split_hairpin_across_systems(
    spec: &HairpinSpec,
    systems: &[SystemSegmentSpan],
    config: &HairpinConfig,
) -> Result<Vec<HairpinRenderSegment>, HairpinSpecError> {
    config.validate()?;
    spec.validate()?;
    if systems.is_empty() {
        return Err(HairpinSpecError::EmptyInput { context: "systems" });
    }

    for i in 0..systems.len() {
        systems[i].validate()?;
        if i > 0 {
            let prev = &systems[i - 1];
            let curr = &systems[i];
            if curr.system_index <= prev.system_index || curr.start_beat < prev.end_beat {
                return Err(HairpinSpecError::UnsortedSegments {
                    system_index: curr.system_index,
                });
            }
        }
    }

    let aperture = compute_hairpin_aperture(spec, config)?;
    let total_beats = spec.end_beat - spec.start_beat;
    let base_y = spec
        .preferred_baseline_y_sp
        .unwrap_or(config.staff_bottom_y_sp + config.default_baseline_offset_sp);

    let mut covered: Vec<&SystemSegmentSpan> = Vec::new();
    for seg in systems {
        if seg.end_beat > spec.start_beat && seg.start_beat < spec.end_beat {
            covered.push(seg);
        }
    }

    if covered.is_empty() {
        return Err(HairpinSpecError::MissingCoveringSegment {
            hairpin_id: spec.id.clone(),
        });
    }

    let total_segments = covered.len();
    let mut results = Vec::with_capacity(total_segments);

    for (idx, seg) in covered.iter().enumerate() {
        let clip_start = seg.start_beat.max(spec.start_beat);
        let clip_end = seg.end_beat.min(spec.end_beat);

        let t0 = apply_interpolation(
            (clip_start - spec.start_beat) / total_beats,
            config.interpolation,
        );
        let t1 = apply_interpolation(
            (clip_end - spec.start_beat) / total_beats,
            config.interpolation,
        );

        let (r0, r1) = match spec.kind {
            HairpinKind::Crescendo => (t0, t1),
            HairpinKind::Diminuendo => (1.0 - t0, 1.0 - t1),
        };

        let seg_beat_span = seg.end_beat - seg.start_beat;
        let seg_x_span = seg.x_end_sp - seg.x_start_sp;

        let local_start_x = if idx == 0 {
            seg.x_start_sp + ((clip_start - seg.start_beat) / seg_beat_span) * seg_x_span
        } else {
            seg.x_start_sp
        };
        let local_end_x = if idx + 1 == total_segments {
            seg.x_start_sp + ((clip_end - seg.start_beat) / seg_beat_span) * seg_x_span
        } else {
            seg.x_end_sp + config.break_overhang_sp
        };

        let is_first = idx == 0;
        let is_last = idx + 1 == total_segments;

        results.push(HairpinRenderSegment {
            hairpin_id: spec.id.clone(),
            kind: spec.kind,
            system_index: seg.system_index,
            segment_index: idx,
            total_segments,
            start_bar: seg.start_bar,
            end_bar: seg.end_bar,
            start_beat: clip_start,
            end_beat: clip_end,
            start_x_sp: local_start_x,
            end_x_sp: local_end_x,
            start_aperture_sp: aperture.max_aperture_sp * r0,
            end_aperture_sp: aperture.max_aperture_sp * r1,
            start_ratio: r0,
            end_ratio: r1,
            has_niente_start: is_first && aperture.has_niente_start,
            has_niente_end: is_last && aperture.has_niente_end,
            is_continuation_from_prev: !is_first,
            continues_to_next: !is_last,
            baseline_y_sp: base_y,
            ledger_shift_sp: 0.0,
        });
    }

    Ok(results)
}

pub fn build_score_hairpin_layout(
    hairpins: &[HairpinSpec],
    dynamics: &[DynamicAnchor],
    systems: &[SystemSegmentSpan],
    obstacles: &[StaffObstacle],
    config: &HairpinConfig,
) -> Result<ScoreHairpinLayoutPlan, HairpinSpecError> {
    config.validate()?;
    if hairpins.is_empty() && dynamics.is_empty() {
        return Err(HairpinSpecError::EmptyInput {
            context: "hairpins 与 dynamics",
        });
    }

    for obs in obstacles {
        obs.validate()?;
    }

    let mut seen_hairpins = BTreeSet::new();
    let mut all_segments = Vec::new();
    for hp in hairpins {
        hp.validate()?;
        if !seen_hairpins.insert(hp.id.as_str()) {
            return Err(HairpinSpecError::DuplicateIdentifier {
                kind: "发夹线",
                id: hp.id.clone(),
            });
        }
        let segs = split_hairpin_across_systems(hp, systems, config)?;
        all_segments.extend(segs);
    }

    let mut aligned_dynamics = align_dynamic_baselines(dynamics, config)?;

    let mut system_baselines: BTreeMap<usize, f64> = BTreeMap::new();
    let mut initial_baselines: BTreeMap<usize, f64> = BTreeMap::new();
    let mut system_segment_counts: BTreeMap<usize, usize> = BTreeMap::new();
    let mut dynamic_labels_seen: BTreeSet<String> = BTreeSet::new();

    for seg in &all_segments {
        let entry = system_baselines
            .entry(seg.system_index)
            .or_insert(seg.baseline_y_sp);
        if seg.baseline_y_sp > *entry {
            *entry = seg.baseline_y_sp;
        }
        *system_segment_counts.entry(seg.system_index).or_insert(0) += 1;
    }

    for dyn_item in &aligned_dynamics {
        let entry = system_baselines
            .entry(dyn_item.system_index)
            .or_insert(dyn_item.aligned_baseline_y_sp);
        if dyn_item.aligned_baseline_y_sp > *entry {
            *entry = dyn_item.aligned_baseline_y_sp;
        }
        dynamic_labels_seen.insert(String::from(dyn_item.kind.label()));
    }

    for (sys_idx, &base_y) in &system_baselines {
        initial_baselines.insert(*sys_idx, base_y);
    }

    for seg in &all_segments {
        let half_max = seg.start_aperture_sp.max(seg.end_aperture_sp) * 0.5;
        let current_base = system_baselines
            .get(&seg.system_index)
            .copied()
            .unwrap_or(seg.baseline_y_sp);
        let mut required_base = current_base;

        for obs in obstacles {
            if obs.system_index == seg.system_index && obs.overlaps_x(seg.start_x_sp, seg.end_x_sp)
            {
                let candidate = obs.bottom_y_sp + config.ledger_clearance_sp + half_max;
                if candidate > required_base {
                    required_base = candidate;
                }
            }
        }
        system_baselines.insert(seg.system_index, required_base);
    }

    for dyn_item in &aligned_dynamics {
        let current_base = system_baselines
            .get(&dyn_item.system_index)
            .copied()
            .unwrap_or(dyn_item.aligned_baseline_y_sp);
        let mut required_base = current_base;

        for obs in obstacles {
            if obs.system_index == dyn_item.system_index
                && obs.overlaps_x(dyn_item.left_x_sp, dyn_item.right_x_sp)
            {
                let candidate =
                    obs.bottom_y_sp + config.ledger_clearance_sp + dyn_item.kind.ascent_sp();
                if candidate > required_base {
                    required_base = candidate;
                }
            }
        }
        system_baselines.insert(dyn_item.system_index, required_base);
    }

    let mut shifted_system_count = 0usize;
    let mut max_ledger_shift_sp = 0.0f64;
    for (sys_idx, &final_y) in &system_baselines {
        let init_y = initial_baselines.get(sys_idx).copied().unwrap_or(final_y);
        let shift = (final_y - init_y).max(0.0);
        if shift > 1e-6 {
            shifted_system_count += 1;
        }
        if shift > max_ledger_shift_sp {
            max_ledger_shift_sp = shift;
        }
    }

    for seg in &mut all_segments {
        let final_y = system_baselines
            .get(&seg.system_index)
            .copied()
            .unwrap_or(seg.baseline_y_sp);
        let init_y = initial_baselines
            .get(&seg.system_index)
            .copied()
            .unwrap_or(final_y);
        seg.baseline_y_sp = final_y;
        seg.ledger_shift_sp = (final_y - init_y).max(0.0);
    }

    for dyn_item in &mut aligned_dynamics {
        let final_y = system_baselines
            .get(&dyn_item.system_index)
            .copied()
            .unwrap_or(dyn_item.aligned_baseline_y_sp);
        dyn_item.aligned_baseline_y_sp = final_y;
        dyn_item.visual_baseline_y_sp = final_y + dyn_item.kind.baseline_bias_sp();
    }

    let fingerprint = compute_layout_fingerprint(&all_segments, &aligned_dynamics);
    let summary = SystemHairpinLayoutSummary {
        system_count: system_baselines.len(),
        segment_count: all_segments.len(),
        dynamic_count: aligned_dynamics.len(),
        shifted_system_count,
        max_ledger_shift_sp,
        system_baselines_sp: system_baselines,
        system_segment_counts,
        dynamic_labels_seen,
        fingerprint,
    };

    Ok(ScoreHairpinLayoutPlan {
        segments: all_segments,
        dynamics: aligned_dynamics,
        summary,
    })
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_layout_fingerprint(
    segments: &[HairpinRenderSegment],
    dynamics: &[AlignedDynamicPlacement],
) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update(&mut hash, &(segments.len() as u64).to_le_bytes());
    for seg in segments {
        fnv1a_update(&mut hash, seg.hairpin_id.as_bytes());
        fnv1a_update(&mut hash, &(seg.system_index as u64).to_le_bytes());
        fnv1a_update(&mut hash, &(seg.start_aperture_sp.to_bits()).to_le_bytes());
        fnv1a_update(&mut hash, &(seg.end_aperture_sp.to_bits()).to_le_bytes());
        fnv1a_update(&mut hash, &(seg.baseline_y_sp.to_bits()).to_le_bytes());
    }
    fnv1a_update(&mut hash, &(dynamics.len() as u64).to_le_bytes());
    for dyn_item in dynamics {
        fnv1a_update(&mut hash, dyn_item.id.as_bytes());
        fnv1a_update(&mut hash, dyn_item.kind.label().as_bytes());
        fnv1a_update(
            &mut hash,
            &(dyn_item.aligned_baseline_y_sp.to_bits()).to_le_bytes(),
        );
    }
    format!("score-hairpin-v1:{:016x}", hash)
}

#[cfg(test)]
mod tests;
