use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const MIN_POSITIVE_EPS: f64 = 1e-6;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DynamicLevel {
    Ppp,
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
    Fff,
}

impl DynamicLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ppp => "ppp",
            Self::Pp => "pp",
            Self::P => "p",
            Self::Mp => "mp",
            Self::Mf => "mf",
            Self::F => "f",
            Self::Ff => "ff",
            Self::Fff => "fff",
        }
    }

    pub fn all_levels() -> [Self; 8] {
        [
            Self::Ppp,
            Self::Pp,
            Self::P,
            Self::Mp,
            Self::Mf,
            Self::F,
            Self::Ff,
            Self::Fff,
        ]
    }

    pub fn level_index(self) -> u8 {
        match self {
            Self::Ppp => 0,
            Self::Pp => 1,
            Self::P => 2,
            Self::Mp => 3,
            Self::Mf => 4,
            Self::F => 5,
            Self::Ff => 6,
            Self::Fff => 7,
        }
    }

    pub fn glyph_width_sp(self) -> f64 {
        match self {
            Self::Ppp => 3.60,
            Self::Pp => 2.45,
            Self::P => 1.30,
            Self::Mp => 2.85,
            Self::Mf => 2.75,
            Self::F => 1.25,
            Self::Ff => 2.35,
            Self::Fff => 3.45,
        }
    }

    pub fn optical_center_ratio(self) -> f64 {
        match self {
            Self::Ppp => 0.46,
            Self::Pp => 0.47,
            Self::P => 0.44,
            Self::Mp => 0.48,
            Self::Mf => 0.51,
            Self::F => 0.54,
            Self::Ff => 0.52,
            Self::Fff => 0.53,
        }
    }

    pub fn optical_center_offset_sp(self) -> f64 {
        self.glyph_width_sp() * self.optical_center_ratio()
    }

    pub fn height_sp(self) -> f64 {
        match self {
            Self::Ppp | Self::Pp | Self::P | Self::Mp => 1.70,
            Self::Mf => 1.95,
            Self::F | Self::Ff | Self::Fff => 2.05,
        }
    }
}

impl fmt::Display for DynamicLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnchorMode {
    NoteheadCenter,
    OpticalCenter,
    StemAxis,
    LeadingEdge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StaffPlacement {
    Below,
    Above,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HairpinKind {
    Crescendo,
    Decrescendo,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicHairpinSpacingConfig {
    pub min_hairpin_length_sp: f64,
    pub hairpin_default_aperture_sp: f64,
    pub hairpin_min_angle_deg: f64,
    pub hairpin_max_angle_deg: f64,
    pub hairpin_gap_to_dynamic_sp: f64,
    pub adjacent_hairpin_gap_sp: f64,
    pub base_distance_from_staff_sp: f64,
    pub lyric_clearance_sp: f64,
    pub stem_clearance_sp: f64,
    pub min_continuation_stub_sp: f64,
    pub max_vertical_shift_sp: f64,
    pub continuation_aperture_ratio: f64,
}

impl Default for DynamicHairpinSpacingConfig {
    fn default() -> Self {
        Self {
            min_hairpin_length_sp: 2.50,
            hairpin_default_aperture_sp: 1.50,
            hairpin_min_angle_deg: 1.50,
            hairpin_max_angle_deg: 18.00,
            hairpin_gap_to_dynamic_sp: 0.75,
            adjacent_hairpin_gap_sp: 0.85,
            base_distance_from_staff_sp: 2.20,
            lyric_clearance_sp: 0.90,
            stem_clearance_sp: 0.80,
            min_continuation_stub_sp: 1.80,
            max_vertical_shift_sp: 8.00,
            continuation_aperture_ratio: 0.65,
        }
    }
}

impl DynamicHairpinSpacingConfig {
    pub fn validate(&self) -> Result<(), DynamicHairpinSpacingError> {
        ensure_positive_finite(self.min_hairpin_length_sp, "最小楔形线长度")?;
        ensure_positive_finite(self.hairpin_default_aperture_sp, "默认楔形线开口高度")?;
        ensure_positive_finite(self.hairpin_min_angle_deg, "最小楔形线开合角度")?;
        ensure_positive_finite(self.hairpin_max_angle_deg, "最大楔形线开合角度")?;
        if self.hairpin_min_angle_deg >= self.hairpin_max_angle_deg {
            return Err(DynamicHairpinSpacingError::InvalidConfig(
                "最小楔形线开合角度必须小于最大开合角度".to_string(),
            ));
        }
        if self.hairpin_max_angle_deg >= 90.0 {
            return Err(DynamicHairpinSpacingError::InvalidConfig(
                "最大楔形线开合角度必须小于 90 度".to_string(),
            ));
        }
        ensure_non_negative_finite(self.hairpin_gap_to_dynamic_sp, "楔形线与力度记号间距")?;
        ensure_non_negative_finite(self.adjacent_hairpin_gap_sp, "连续楔形线断点留白")?;
        ensure_non_negative_finite(self.base_distance_from_staff_sp, "谱表基准距离")?;
        ensure_non_negative_finite(self.lyric_clearance_sp, "歌词避让安全距离")?;
        ensure_non_negative_finite(self.stem_clearance_sp, "符尾避让安全距离")?;
        ensure_positive_finite(
            self.min_continuation_stub_sp,
            "跨系统续行楔形线最小保留长度",
        )?;
        ensure_positive_finite(self.max_vertical_shift_sp, "纵向避让最大位移")?;
        if !self.continuation_aperture_ratio.is_finite()
            || self.continuation_aperture_ratio <= 0.0
            || self.continuation_aperture_ratio >= 1.0
        {
            return Err(DynamicHairpinSpacingError::InvalidConfig(
                "跨系统续行开口比例必须严格位于 0 与 1 之间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DynamicHairpinSpacingError {
    InvalidConfig(String),
    InvalidCoordinate {
        label: String,
        value: f64,
    },
    InvalidIdentifier(String),
    MissingStemAxis(String),
    HairpinSpanInvalid {
        id: String,
        start_x_sp: f64,
        end_x_sp: f64,
    },
    HairpinTooShort {
        id: String,
        length_sp: f64,
        min_length_sp: f64,
    },
    HairpinAngleOutOfRange {
        id: String,
        angle_deg: f64,
        min_deg: f64,
        max_deg: f64,
    },
    HairpinGapCollapse {
        left_id: String,
        right_id: String,
        reason: String,
    },
    DynamicHairpinOverlap {
        dynamic_id: String,
        hairpin_id: String,
    },
    VerticalShiftExceeded {
        id: String,
        required_shift_sp: f64,
        max_shift_sp: f64,
    },
    EmptySystemList,
    InvalidSystemOrder {
        system_index: usize,
        prev_end_x_sp: f64,
        start_x_sp: f64,
    },
    HairpinOutsideSystems {
        id: String,
    },
    ContinuationStubTooShort {
        id: String,
        system_index: usize,
        stub_length_sp: f64,
        min_stub_sp: f64,
    },
    ObstacleSpanInvalid {
        id: String,
        start_x_sp: f64,
        end_x_sp: f64,
    },
}

impl fmt::Display for DynamicHairpinSpacingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "间距规范配置无效：{msg}"),
            Self::InvalidCoordinate { label, value } => {
                write!(f, "坐标参数「{label}」必须是有限实数，当前值为 {value}")
            }
            Self::InvalidIdentifier(label) => {
                write!(f, "标识符「{label}」不能为空")
            }
            Self::MissingStemAxis(id) => {
                write!(f, "力度记号「{id}」选择符干轴对齐时必须提供符干 X 坐标")
            }
            Self::HairpinSpanInvalid {
                id,
                start_x_sp,
                end_x_sp,
            } => {
                write!(
                    f,
                    "楔形线「{id}」水平区间无效：起点 {start_x_sp:.3} 不得大于或等于终点 {end_x_sp:.3}"
                )
            }
            Self::HairpinTooShort {
                id,
                length_sp,
                min_length_sp,
            } => {
                write!(
                    f,
                    "楔形线「{id}」长度 {length_sp:.3} 小于最小允许长度 {min_length_sp:.3}"
                )
            }
            Self::HairpinAngleOutOfRange {
                id,
                angle_deg,
                min_deg,
                max_deg,
            } => {
                write!(
                    f,
                    "楔形线「{id}」开合角度 {angle_deg:.2}° 超出允许范围 [{min_deg:.2}°, {max_deg:.2}°]"
                )
            }
            Self::HairpinGapCollapse {
                left_id,
                right_id,
                reason,
            } => {
                write!(
                    f,
                    "连续楔形线「{left_id}」与「{right_id}」留白调整失败：{reason}"
                )
            }
            Self::DynamicHairpinOverlap {
                dynamic_id,
                hairpin_id,
            } => {
                write!(
                    f,
                    "力度记号「{dynamic_id}」与楔形线「{hairpin_id}」避让后可用空间不足"
                )
            }
            Self::VerticalShiftExceeded {
                id,
                required_shift_sp,
                max_shift_sp,
            } => {
                write!(
                    f,
                    "记号「{id}」纵向避让位移 {required_shift_sp:.3} 超过上限 {max_shift_sp:.3}"
                )
            }
            Self::EmptySystemList => f.write_str("跨系统折行校验失败：系统区间列表不能为空"),
            Self::InvalidSystemOrder {
                system_index,
                prev_end_x_sp,
                start_x_sp,
            } => {
                write!(
                    f,
                    "系统 {system_index} 区间顺序无效：起点 {start_x_sp:.3} 小于上一系统终点 {prev_end_x_sp:.3}"
                )
            }
            Self::HairpinOutsideSystems { id } => {
                write!(f, "楔形线「{id}」未落在任何已定义系统区间内")
            }
            Self::ContinuationStubTooShort {
                id,
                system_index,
                stub_length_sp,
                min_stub_sp,
            } => {
                write!(
                    f,
                    "楔形线「{id}」在系统 {system_index} 的跨系统续行段长度 {stub_length_sp:.3} 小于最小要求 {min_stub_sp:.3}"
                )
            }
            Self::ObstacleSpanInvalid {
                id,
                start_x_sp,
                end_x_sp,
            } => {
                write!(
                    f,
                    "避让障碍物「{id}」区间无效：起点 {start_x_sp:.3} 不得大于终点 {end_x_sp:.3}"
                )
            }
        }
    }
}

impl Error for DynamicHairpinSpacingError {}

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicMarkInput {
    pub id: String,
    pub level: DynamicLevel,
    pub notehead_center_x_sp: f64,
    pub stem_axis_x_sp: Option<f64>,
    pub anchor_mode: AnchorMode,
    pub placement: StaffPlacement,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignedDynamicMark {
    pub id: String,
    pub level: DynamicLevel,
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub anchor_x_sp: f64,
    pub width_sp: f64,
    pub height_sp: f64,
    pub baseline_y_sp: f64,
    pub placement: StaffPlacement,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HairpinInput {
    pub id: String,
    pub kind: HairpinKind,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub start_aperture_sp: Option<f64>,
    pub end_aperture_sp: Option<f64>,
    pub placement: StaffPlacement,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HairpinGeometry {
    pub id: String,
    pub kind: HairpinKind,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub length_sp: f64,
    pub start_aperture_sp: f64,
    pub end_aperture_sp: f64,
    pub opening_angle_deg: f64,
    pub opening_angle_rad: f64,
    pub half_angle_deg: f64,
    pub angle_within_limits: bool,
    pub placement: StaffPlacement,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HairpinBreakReport {
    pub left_id: String,
    pub right_id: String,
    pub adjusted_left_end_x_sp: f64,
    pub adjusted_right_start_x_sp: f64,
    pub applied_gap_sp: f64,
    pub gap_adjusted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricObstacle {
    pub id: String,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub top_y_sp: f64,
    pub bottom_y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemObstacle {
    pub id: String,
    pub x_sp: f64,
    pub half_width_sp: f64,
    pub top_y_sp: f64,
    pub bottom_y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VerticalAvoidanceResult {
    pub id: String,
    pub base_y_sp: f64,
    pub resolved_y_sp: f64,
    pub shift_sp: f64,
    pub cleared_lyric_ids: Vec<String>,
    pub cleared_stem_ids: Vec<String>,
    pub applied_lyric_clearance_sp: f64,
    pub applied_stem_clearance_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemSpan {
    pub system_index: usize,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HairpinSystemSegment {
    pub source_id: String,
    pub system_index: usize,
    pub segment_index: usize,
    pub total_segments: usize,
    pub kind: HairpinKind,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub length_sp: f64,
    pub start_aperture_sp: f64,
    pub end_aperture_sp: f64,
    pub is_continuation_start: bool,
    pub is_continuation_end: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossSystemValidationReport {
    pub source_id: String,
    pub segments: Vec<HairpinSystemSegment>,
    pub system_count: usize,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicHairpinLayoutPlan {
    pub aligned_dynamics: Vec<AlignedDynamicMark>,
    pub hairpin_geometries: Vec<HairpinGeometry>,
    pub break_reports: Vec<HairpinBreakReport>,
    pub vertical_results: BTreeMap<String, VerticalAvoidanceResult>,
    pub checksum: u64,
}

pub fn align_dynamic_mark(
    input: &DynamicMarkInput,
    config: &DynamicHairpinSpacingConfig,
) -> Result<AlignedDynamicMark, DynamicHairpinSpacingError> {
    config.validate()?;
    ensure_non_empty_id(&input.id, "力度记号")?;
    ensure_finite(input.notehead_center_x_sp, "符头中心 X")?;

    let width_sp = input.level.glyph_width_sp();
    let height_sp = input.level.height_sp();

    let (left_x_sp, anchor_x_sp) = match input.anchor_mode {
        AnchorMode::NoteheadCenter => {
            let anchor = input.notehead_center_x_sp;
            (anchor - width_sp * 0.5, anchor)
        }
        AnchorMode::OpticalCenter => {
            let anchor = input.notehead_center_x_sp;
            (anchor - input.level.optical_center_offset_sp(), anchor)
        }
        AnchorMode::StemAxis => {
            let stem_x = input
                .stem_axis_x_sp
                .ok_or_else(|| DynamicHairpinSpacingError::MissingStemAxis(input.id.clone()))?;
            ensure_finite(stem_x, "符干轴 X")?;
            (stem_x - input.level.optical_center_offset_sp(), stem_x)
        }
        AnchorMode::LeadingEdge => {
            let anchor = input.notehead_center_x_sp;
            (anchor, anchor)
        }
    };

    let baseline_y_sp = match input.placement {
        StaffPlacement::Below => -config.base_distance_from_staff_sp,
        StaffPlacement::Above => config.base_distance_from_staff_sp,
    };

    Ok(AlignedDynamicMark {
        id: input.id.clone(),
        level: input.level,
        left_x_sp,
        right_x_sp: left_x_sp + width_sp,
        anchor_x_sp,
        width_sp,
        height_sp,
        baseline_y_sp,
        placement: input.placement,
    })
}

pub fn calculate_hairpin_geometry(
    input: &HairpinInput,
    config: &DynamicHairpinSpacingConfig,
) -> Result<HairpinGeometry, DynamicHairpinSpacingError> {
    config.validate()?;
    ensure_non_empty_id(&input.id, "楔形线")?;
    ensure_finite(input.start_x_sp, "楔形线起点 X")?;
    ensure_finite(input.end_x_sp, "楔形线终点 X")?;

    if input.end_x_sp <= input.start_x_sp {
        return Err(DynamicHairpinSpacingError::HairpinSpanInvalid {
            id: input.id.clone(),
            start_x_sp: input.start_x_sp,
            end_x_sp: input.end_x_sp,
        });
    }

    let length_sp = input.end_x_sp - input.start_x_sp;
    if length_sp + MIN_POSITIVE_EPS < config.min_hairpin_length_sp {
        return Err(DynamicHairpinSpacingError::HairpinTooShort {
            id: input.id.clone(),
            length_sp,
            min_length_sp: config.min_hairpin_length_sp,
        });
    }

    let (start_aperture_sp, end_aperture_sp) = match input.kind {
        HairpinKind::Crescendo => (
            input.start_aperture_sp.unwrap_or(0.0),
            input
                .end_aperture_sp
                .unwrap_or(config.hairpin_default_aperture_sp),
        ),
        HairpinKind::Decrescendo => (
            input
                .start_aperture_sp
                .unwrap_or(config.hairpin_default_aperture_sp),
            input.end_aperture_sp.unwrap_or(0.0),
        ),
    };

    ensure_non_negative_finite(start_aperture_sp, "楔形线起始开口高度")?;
    ensure_non_negative_finite(end_aperture_sp, "楔形线结束开口高度")?;

    let aperture_delta = (end_aperture_sp - start_aperture_sp).abs();
    let half_angle_rad = (aperture_delta * 0.5 / length_sp).atan();
    let opening_angle_rad = half_angle_rad * 2.0;
    let half_angle_deg = half_angle_rad * (180.0 / PI);
    let opening_angle_deg = opening_angle_rad * (180.0 / PI);

    let angle_within_limits = opening_angle_deg + MIN_POSITIVE_EPS >= config.hairpin_min_angle_deg
        && opening_angle_deg - MIN_POSITIVE_EPS <= config.hairpin_max_angle_deg;

    if !angle_within_limits {
        return Err(DynamicHairpinSpacingError::HairpinAngleOutOfRange {
            id: input.id.clone(),
            angle_deg: opening_angle_deg,
            min_deg: config.hairpin_min_angle_deg,
            max_deg: config.hairpin_max_angle_deg,
        });
    }

    Ok(HairpinGeometry {
        id: input.id.clone(),
        kind: input.kind,
        start_x_sp: input.start_x_sp,
        end_x_sp: input.end_x_sp,
        length_sp,
        start_aperture_sp,
        end_aperture_sp,
        opening_angle_deg,
        opening_angle_rad,
        half_angle_deg,
        angle_within_limits,
        placement: input.placement,
    })
}

pub fn resolve_continuous_hairpin_pair(
    left: &HairpinInput,
    right: &HairpinInput,
    config: &DynamicHairpinSpacingConfig,
) -> Result<(HairpinInput, HairpinInput, HairpinBreakReport), DynamicHairpinSpacingError> {
    config.validate()?;
    ensure_non_empty_id(&left.id, "左侧楔形线")?;
    ensure_non_empty_id(&right.id, "右侧楔形线")?;
    ensure_finite(left.start_x_sp, "左侧楔形线起点 X")?;
    ensure_finite(left.end_x_sp, "左侧楔形线终点 X")?;
    ensure_finite(right.start_x_sp, "右侧楔形线起点 X")?;
    ensure_finite(right.end_x_sp, "右侧楔形线终点 X")?;

    if left.start_x_sp >= right.end_x_sp {
        return Err(DynamicHairpinSpacingError::HairpinGapCollapse {
            left_id: left.id.clone(),
            right_id: right.id.clone(),
            reason: "左侧楔形线起点不早于右侧楔形线终点".to_string(),
        });
    }

    let current_gap = right.start_x_sp - left.end_x_sp;
    let required_gap = config.adjacent_hairpin_gap_sp;

    if current_gap + MIN_POSITIVE_EPS >= required_gap {
        let report = HairpinBreakReport {
            left_id: left.id.clone(),
            right_id: right.id.clone(),
            adjusted_left_end_x_sp: left.end_x_sp,
            adjusted_right_start_x_sp: right.start_x_sp,
            applied_gap_sp: current_gap,
            gap_adjusted: false,
        };
        return Ok((left.clone(), right.clone(), report));
    }

    let midpoint = (left.end_x_sp + right.start_x_sp) * 0.5;
    let half_gap = required_gap * 0.5;
    let adjusted_left_end = midpoint - half_gap;
    let adjusted_right_start = midpoint + half_gap;

    let left_len = adjusted_left_end - left.start_x_sp;
    let right_len = right.end_x_sp - adjusted_right_start;

    if left_len + MIN_POSITIVE_EPS < config.min_hairpin_length_sp
        || right_len + MIN_POSITIVE_EPS < config.min_hairpin_length_sp
    {
        return Err(DynamicHairpinSpacingError::HairpinGapCollapse {
            left_id: left.id.clone(),
            right_id: right.id.clone(),
            reason: "插入断点留白后剩余长度不足".to_string(),
        });
    }

    let mut new_left = left.clone();
    new_left.end_x_sp = adjusted_left_end;
    let mut new_right = right.clone();
    new_right.start_x_sp = adjusted_right_start;

    let report = HairpinBreakReport {
        left_id: left.id.clone(),
        right_id: right.id.clone(),
        adjusted_left_end_x_sp: adjusted_left_end,
        adjusted_right_start_x_sp: adjusted_right_start,
        applied_gap_sp: adjusted_right_start - adjusted_left_end,
        gap_adjusted: true,
    };

    Ok((new_left, new_right, report))
}

pub fn pad_hairpin_against_dynamics(
    hairpin: &HairpinInput,
    leading_dynamic: Option<&AlignedDynamicMark>,
    trailing_dynamic: Option<&AlignedDynamicMark>,
    config: &DynamicHairpinSpacingConfig,
) -> Result<HairpinInput, DynamicHairpinSpacingError> {
    config.validate()?;
    let mut adjusted = hairpin.clone();

    if let Some(mark) = leading_dynamic {
        let min_start = mark.right_x_sp + config.hairpin_gap_to_dynamic_sp;
        if adjusted.start_x_sp < min_start {
            adjusted.start_x_sp = min_start;
        }
    }

    if let Some(mark) = trailing_dynamic {
        let max_end = mark.left_x_sp - config.hairpin_gap_to_dynamic_sp;
        if adjusted.end_x_sp > max_end {
            adjusted.end_x_sp = max_end;
        }
    }

    if adjusted.end_x_sp <= adjusted.start_x_sp
        || (adjusted.end_x_sp - adjusted.start_x_sp) + MIN_POSITIVE_EPS
            < config.min_hairpin_length_sp
    {
        let dynamic_id = leading_dynamic
            .or(trailing_dynamic)
            .map(|m| m.id.clone())
            .unwrap_or_default();
        return Err(DynamicHairpinSpacingError::DynamicHairpinOverlap {
            dynamic_id,
            hairpin_id: hairpin.id.clone(),
        });
    }

    Ok(adjusted)
}

pub fn resolve_vertical_avoidance(
    id: &str,
    start_x_sp: f64,
    end_x_sp: f64,
    element_height_sp: f64,
    placement: StaffPlacement,
    lyrics: &[LyricObstacle],
    stems: &[StemObstacle],
    config: &DynamicHairpinSpacingConfig,
) -> Result<VerticalAvoidanceResult, DynamicHairpinSpacingError> {
    config.validate()?;
    ensure_non_empty_id(id, "排版元素")?;
    ensure_finite(start_x_sp, "元素起点 X")?;
    ensure_finite(end_x_sp, "元素终点 X")?;
    ensure_non_negative_finite(element_height_sp, "元素高度")?;

    if end_x_sp < start_x_sp {
        return Err(DynamicHairpinSpacingError::ObstacleSpanInvalid {
            id: id.to_string(),
            start_x_sp,
            end_x_sp,
        });
    }

    let half_h = element_height_sp * 0.5;
    let base_y_sp = match placement {
        StaffPlacement::Below => -config.base_distance_from_staff_sp,
        StaffPlacement::Above => config.base_distance_from_staff_sp,
    };

    let mut resolved_y_sp = base_y_sp;
    let mut cleared_lyric_ids = BTreeSet::new();
    let mut cleared_stem_ids = BTreeSet::new();
    let mut applied_lyric_clearance_sp = 0.0_f64;
    let mut applied_stem_clearance_sp = 0.0_f64;

    for lyric in lyrics {
        ensure_non_empty_id(&lyric.id, "歌词障碍物")?;
        ensure_finite(lyric.start_x_sp, "歌词起点 X")?;
        ensure_finite(lyric.end_x_sp, "歌词终点 X")?;
        ensure_finite(lyric.top_y_sp, "歌词顶部 Y")?;
        ensure_finite(lyric.bottom_y_sp, "歌词底部 Y")?;
        if lyric.end_x_sp < lyric.start_x_sp {
            return Err(DynamicHairpinSpacingError::ObstacleSpanInvalid {
                id: lyric.id.clone(),
                start_x_sp: lyric.start_x_sp,
                end_x_sp: lyric.end_x_sp,
            });
        }
        if !ranges_overlap(start_x_sp, end_x_sp, lyric.start_x_sp, lyric.end_x_sp) {
            continue;
        }
        match placement {
            StaffPlacement::Below => {
                let target_y = lyric.bottom_y_sp - config.lyric_clearance_sp - half_h;
                if target_y < resolved_y_sp {
                    resolved_y_sp = target_y;
                    cleared_lyric_ids.insert(lyric.id.clone());
                    applied_lyric_clearance_sp = config.lyric_clearance_sp;
                }
            }
            StaffPlacement::Above => {
                let target_y = lyric.top_y_sp + config.lyric_clearance_sp + half_h;
                if target_y > resolved_y_sp {
                    resolved_y_sp = target_y;
                    cleared_lyric_ids.insert(lyric.id.clone());
                    applied_lyric_clearance_sp = config.lyric_clearance_sp;
                }
            }
        }
    }

    for stem in stems {
        ensure_non_empty_id(&stem.id, "符尾障碍物")?;
        ensure_finite(stem.x_sp, "符尾 X")?;
        ensure_non_negative_finite(stem.half_width_sp, "符尾半宽")?;
        ensure_finite(stem.top_y_sp, "符尾顶部 Y")?;
        ensure_finite(stem.bottom_y_sp, "符尾底部 Y")?;
        if !ranges_overlap(
            start_x_sp,
            end_x_sp,
            stem.x_sp - stem.half_width_sp,
            stem.x_sp + stem.half_width_sp,
        ) {
            continue;
        }
        match placement {
            StaffPlacement::Below => {
                let target_y = stem.bottom_y_sp - config.stem_clearance_sp - half_h;
                if target_y < resolved_y_sp {
                    resolved_y_sp = target_y;
                    cleared_stem_ids.insert(stem.id.clone());
                    applied_stem_clearance_sp = config.stem_clearance_sp;
                }
            }
            StaffPlacement::Above => {
                let target_y = stem.top_y_sp + config.stem_clearance_sp + half_h;
                if target_y > resolved_y_sp {
                    resolved_y_sp = target_y;
                    cleared_stem_ids.insert(stem.id.clone());
                    applied_stem_clearance_sp = config.stem_clearance_sp;
                }
            }
        }
    }

    let shift_sp = (resolved_y_sp - base_y_sp).abs();
    if shift_sp - MIN_POSITIVE_EPS > config.max_vertical_shift_sp {
        return Err(DynamicHairpinSpacingError::VerticalShiftExceeded {
            id: id.to_string(),
            required_shift_sp: shift_sp,
            max_shift_sp: config.max_vertical_shift_sp,
        });
    }

    Ok(VerticalAvoidanceResult {
        id: id.to_string(),
        base_y_sp,
        resolved_y_sp,
        shift_sp,
        cleared_lyric_ids: cleared_lyric_ids.into_iter().collect(),
        cleared_stem_ids: cleared_stem_ids.into_iter().collect(),
        applied_lyric_clearance_sp,
        applied_stem_clearance_sp,
    })
}

pub fn split_and_validate_cross_system_hairpin(
    hairpin: &HairpinInput,
    systems: &[SystemSpan],
    config: &DynamicHairpinSpacingConfig,
) -> Result<CrossSystemValidationReport, DynamicHairpinSpacingError> {
    config.validate()?;
    ensure_non_empty_id(&hairpin.id, "楔形线")?;
    ensure_finite(hairpin.start_x_sp, "楔形线起点 X")?;
    ensure_finite(hairpin.end_x_sp, "楔形线终点 X")?;
    if hairpin.end_x_sp <= hairpin.start_x_sp {
        return Err(DynamicHairpinSpacingError::HairpinSpanInvalid {
            id: hairpin.id.clone(),
            start_x_sp: hairpin.start_x_sp,
            end_x_sp: hairpin.end_x_sp,
        });
    }
    if systems.is_empty() {
        return Err(DynamicHairpinSpacingError::EmptySystemList);
    }

    let mut ordered_systems: Vec<&SystemSpan> = systems.iter().collect();
    ordered_systems.sort_by_key(|s| s.system_index);

    let mut prev_end = f64::NEG_INFINITY;
    for sys in &ordered_systems {
        ensure_finite(sys.start_x_sp, "系统起点 X")?;
        ensure_finite(sys.end_x_sp, "系统终点 X")?;
        if sys.end_x_sp <= sys.start_x_sp {
            return Err(DynamicHairpinSpacingError::InvalidSystemOrder {
                system_index: sys.system_index,
                prev_end_x_sp: sys.start_x_sp,
                start_x_sp: sys.end_x_sp,
            });
        }
        if sys.start_x_sp + MIN_POSITIVE_EPS < prev_end {
            return Err(DynamicHairpinSpacingError::InvalidSystemOrder {
                system_index: sys.system_index,
                prev_end_x_sp: prev_end,
                start_x_sp: sys.start_x_sp,
            });
        }
        prev_end = sys.end_x_sp;
    }

    let mut slices: Vec<(usize, f64, f64)> = Vec::new();
    for sys in &ordered_systems {
        let seg_start = hairpin.start_x_sp.max(sys.start_x_sp);
        let seg_end = hairpin.end_x_sp.min(sys.end_x_sp);
        if seg_end > seg_start + MIN_POSITIVE_EPS {
            slices.push((sys.system_index, seg_start, seg_end));
        }
    }

    if slices.is_empty() {
        return Err(DynamicHairpinSpacingError::HairpinOutsideSystems {
            id: hairpin.id.clone(),
        });
    }

    let total_segments = slices.len();
    let full_start_aperture = match hairpin.kind {
        HairpinKind::Crescendo => hairpin.start_aperture_sp.unwrap_or(0.0),
        HairpinKind::Decrescendo => hairpin
            .start_aperture_sp
            .unwrap_or(config.hairpin_default_aperture_sp),
    };
    let full_end_aperture = match hairpin.kind {
        HairpinKind::Crescendo => hairpin
            .end_aperture_sp
            .unwrap_or(config.hairpin_default_aperture_sp),
        HairpinKind::Decrescendo => hairpin.end_aperture_sp.unwrap_or(0.0),
    };
    let full_length = hairpin.end_x_sp - hairpin.start_x_sp;

    let mut segments = Vec::with_capacity(total_segments);
    for (idx, (system_index, seg_start, seg_end)) in slices.into_iter().enumerate() {
        let stub_len = seg_end - seg_start;
        if total_segments > 1 && stub_len + MIN_POSITIVE_EPS < config.min_continuation_stub_sp {
            return Err(DynamicHairpinSpacingError::ContinuationStubTooShort {
                id: hairpin.id.clone(),
                system_index,
                stub_length_sp: stub_len,
                min_stub_sp: config.min_continuation_stub_sp,
            });
        }

        let t0 = ((seg_start - hairpin.start_x_sp) / full_length).clamp(0.0, 1.0);
        let t1 = ((seg_end - hairpin.start_x_sp) / full_length).clamp(0.0, 1.0);
        let raw_start_ap = lerp(full_start_aperture, full_end_aperture, t0);
        let raw_end_ap = lerp(full_start_aperture, full_end_aperture, t1);

        let is_continuation_start = idx > 0;
        let is_continuation_end = idx + 1 < total_segments;

        let start_aperture_sp = if is_continuation_start {
            raw_start_ap
                .max(config.hairpin_default_aperture_sp * config.continuation_aperture_ratio * 0.25)
        } else {
            raw_start_ap
        };
        let end_aperture_sp = if is_continuation_end {
            raw_end_ap.max(config.hairpin_default_aperture_sp * config.continuation_aperture_ratio)
        } else {
            raw_end_ap
        };

        segments.push(HairpinSystemSegment {
            source_id: hairpin.id.clone(),
            system_index,
            segment_index: idx,
            total_segments,
            kind: hairpin.kind,
            start_x_sp: seg_start,
            end_x_sp: seg_end,
            length_sp: stub_len,
            start_aperture_sp,
            end_aperture_sp,
            is_continuation_start,
            is_continuation_end,
        });
    }

    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_bytes(hash, hairpin.id.as_bytes());
    for seg in &segments {
        hash = fnv1a_u64(hash, seg.system_index as u64);
        hash = fnv1a_f64(hash, seg.start_x_sp);
        hash = fnv1a_f64(hash, seg.end_x_sp);
        hash = fnv1a_f64(hash, seg.start_aperture_sp);
        hash = fnv1a_f64(hash, seg.end_aperture_sp);
    }

    Ok(CrossSystemValidationReport {
        source_id: hairpin.id.clone(),
        segments,
        system_count: total_segments,
        checksum: hash,
    })
}

pub fn build_layout_plan(
    dynamics: &[DynamicMarkInput],
    hairpins: &[HairpinInput],
    lyrics: &[LyricObstacle],
    stems: &[StemObstacle],
    config: &DynamicHairpinSpacingConfig,
) -> Result<DynamicHairpinLayoutPlan, DynamicHairpinSpacingError> {
    config.validate()?;

    let mut aligned_dynamics = Vec::with_capacity(dynamics.len());
    for mark in dynamics {
        aligned_dynamics.push(align_dynamic_mark(mark, config)?);
    }
    aligned_dynamics.sort_by(|a, b| {
        a.left_x_sp
            .total_cmp(&b.left_x_sp)
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut working_hairpins: Vec<HairpinInput> = hairpins.to_vec();
    working_hairpins.sort_by(|a, b| {
        a.start_x_sp
            .total_cmp(&b.start_x_sp)
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut break_reports = Vec::new();
    if working_hairpins.len() >= 2 {
        for idx in 0..(working_hairpins.len() - 1) {
            if working_hairpins[idx].placement != working_hairpins[idx + 1].placement {
                continue;
            }
            let (new_left, new_right, report) = resolve_continuous_hairpin_pair(
                &working_hairpins[idx],
                &working_hairpins[idx + 1],
                config,
            )?;
            working_hairpins[idx] = new_left;
            working_hairpins[idx + 1] = new_right;
            break_reports.push(report);
        }
    }

    let mut hairpin_geometries = Vec::with_capacity(working_hairpins.len());
    for hp in &working_hairpins {
        hairpin_geometries.push(calculate_hairpin_geometry(hp, config)?);
    }

    let mut vertical_results = BTreeMap::new();
    for mark in &aligned_dynamics {
        let res = resolve_vertical_avoidance(
            &mark.id,
            mark.left_x_sp,
            mark.right_x_sp,
            mark.height_sp,
            mark.placement,
            lyrics,
            stems,
            config,
        )?;
        vertical_results.insert(mark.id.clone(), res);
    }

    for hp in &hairpin_geometries {
        let max_ap = hp.start_aperture_sp.max(hp.end_aperture_sp);
        let res = resolve_vertical_avoidance(
            &hp.id,
            hp.start_x_sp,
            hp.end_x_sp,
            max_ap,
            hp.placement,
            lyrics,
            stems,
            config,
        )?;
        vertical_results.insert(hp.id.clone(), res);
    }

    let mut hash = FNV_OFFSET_BASIS;
    for mark in &aligned_dynamics {
        hash = fnv1a_bytes(hash, mark.id.as_bytes());
        hash = fnv1a_u64(hash, mark.level.level_index() as u64);
        hash = fnv1a_f64(hash, mark.left_x_sp);
        hash = fnv1a_f64(hash, mark.right_x_sp);
    }
    for hp in &hairpin_geometries {
        hash = fnv1a_bytes(hash, hp.id.as_bytes());
        hash = fnv1a_f64(hash, hp.start_x_sp);
        hash = fnv1a_f64(hash, hp.end_x_sp);
        hash = fnv1a_f64(hash, hp.opening_angle_deg);
    }
    for (id, res) in &vertical_results {
        hash = fnv1a_bytes(hash, id.as_bytes());
        hash = fnv1a_f64(hash, res.resolved_y_sp);
    }

    Ok(DynamicHairpinLayoutPlan {
        aligned_dynamics,
        hairpin_geometries,
        break_reports,
        vertical_results,
        checksum: hash,
    })
}

fn ensure_non_empty_id(id: &str, label: &str) -> Result<(), DynamicHairpinSpacingError> {
    if id.trim().is_empty() {
        return Err(DynamicHairpinSpacingError::InvalidIdentifier(
            label.to_string(),
        ));
    }
    Ok(())
}

fn ensure_finite(value: f64, label: &str) -> Result<(), DynamicHairpinSpacingError> {
    if !value.is_finite() {
        return Err(DynamicHairpinSpacingError::InvalidCoordinate {
            label: label.to_string(),
            value,
        });
    }
    Ok(())
}

fn ensure_positive_finite(value: f64, label: &str) -> Result<(), DynamicHairpinSpacingError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(DynamicHairpinSpacingError::InvalidConfig(format!(
            "{label}必须为正有限实数"
        )));
    }
    Ok(())
}

fn ensure_non_negative_finite(value: f64, label: &str) -> Result<(), DynamicHairpinSpacingError> {
    if !value.is_finite() || value < 0.0 {
        return Err(DynamicHairpinSpacingError::InvalidConfig(format!(
            "{label}不能为负数或非有限实数"
        )));
    }
    Ok(())
}

fn ranges_overlap(a_start: f64, a_end: f64, b_start: f64, b_end: f64) -> bool {
    a_start <= b_end && b_start <= a_end
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_u64(hash, normalized.to_bits())
}
