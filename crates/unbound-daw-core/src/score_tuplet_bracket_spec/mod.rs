use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MAX_RATIO_TERM: u16 = 64;
const DEFAULT_STAFF_SPACE_CLEARANCE_SP: f64 = 1.1;
const DEFAULT_NESTING_STEP_SP: f64 = 1.85;
const DEFAULT_HOOK_HEIGHT_SP: f64 = 0.75;
const DEFAULT_LINE_THICKNESS_SP: f64 = 0.14;
const DEFAULT_MAX_SLOPE: f64 = 0.25;
const DEFAULT_LABEL_CHAR_WIDTH_SP: f64 = 0.72;
const DEFAULT_LABEL_PADDING_SP: f64 = 0.35;
const DEFAULT_ENDPOINT_EXTEND_SP: f64 = 0.45;
const DEFAULT_MAX_NESTING_DEPTH: u8 = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TupletSpecError {
    InvalidRatio {
        actual: u16,
        normal: u16,
    },
    ZeroBaseDuration,
    ZeroSpanDuration,
    EmptyMembers,
    MemberCountMismatch {
        expected: usize,
        actual: usize,
    },
    NonMonotonicStart {
        index: usize,
        previous: u64,
        current: u64,
    },
    ZeroMemberDuration {
        index: usize,
    },
    MemberOutsideSpan {
        index: usize,
        start_tick: u64,
        end_tick: u64,
        span_end_tick: u64,
    },
    DurationMismatch {
        expected_ticks: u64,
        actual_ticks: u64,
    },
    NestingDepthExceeded {
        depth: u8,
        max_depth: u8,
    },
    InvalidCoordinate {
        field: &'static str,
    },
    InvalidGeometry {
        reason: &'static str,
    },
    BarOverflow {
        start_tick: u64,
        span_ticks: u64,
        bar_ticks: u64,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for TupletSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRatio { actual, normal } => {
                write!(
                    f,
                    "多连音比例无效：实际音符数 {actual} 与常规音符数 {normal} 均须位于 1..={MAX_RATIO_TERM}"
                )
            }
            Self::ZeroBaseDuration => write!(f, "基准时值 tick 必须大于 0"),
            Self::ZeroSpanDuration => write!(f, "多连音跨度时值 tick 必须大于 0"),
            Self::EmptyMembers => write!(f, "多连音成员列表不能为空"),
            Self::MemberCountMismatch { expected, actual } => {
                write!(
                    f,
                    "多连音成员数量与比例不匹配：预期 {expected} 个，实际 {actual} 个"
                )
            }
            Self::NonMonotonicStart {
                index,
                previous,
                current,
            } => {
                write!(
                    f,
                    "多连音第 {index} 个成员起始 tick（{current}）早于前项（{previous}）"
                )
            }
            Self::ZeroMemberDuration { index } => {
                write!(f, "多连音第 {index} 个成员时值 tick 必须大于 0")
            }
            Self::MemberOutsideSpan {
                index,
                start_tick,
                end_tick,
                span_end_tick,
            } => {
                write!(
                    f,
                    "多连音第 {index} 个成员区间 [{start_tick}, {end_tick}) 超出总跨度终点 {span_end_tick}"
                )
            }
            Self::DurationMismatch {
                expected_ticks,
                actual_ticks,
            } => {
                write!(
                    f,
                    "多连音总时值不守恒：预期 {expected_ticks} tick，实际 {actual_ticks} tick"
                )
            }
            Self::NestingDepthExceeded { depth, max_depth } => {
                write!(f, "多连音嵌套层级 {depth} 超过允许上限 {max_depth}")
            }
            Self::InvalidCoordinate { field } => {
                write!(f, "排版坐标参数「{field}」必须为有限数值")
            }
            Self::InvalidGeometry { reason } => {
                write!(f, "连音括弧几何参数无效：{reason}")
            }
            Self::BarOverflow {
                start_tick,
                span_ticks,
                bar_ticks,
            } => {
                write!(
                    f,
                    "多连音跨度起始 {start_tick}、长度 {span_ticks} 超出小节总时值 {bar_ticks} tick"
                )
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "多连音计算发生数值溢出：{context}")
            }
        }
    }
}

impl Error for TupletSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TupletRatio {
    actual: u16,
    normal: u16,
}

impl TupletRatio {
    pub fn new(actual: u16, normal: u16) -> Result<Self, TupletSpecError> {
        if actual == 0 || normal == 0 || actual > MAX_RATIO_TERM || normal > MAX_RATIO_TERM {
            return Err(TupletSpecError::InvalidRatio { actual, normal });
        }
        Ok(Self { actual, normal })
    }

    pub fn triplet() -> Self {
        Self {
            actual: 3,
            normal: 2,
        }
    }

    pub fn duplet() -> Self {
        Self {
            actual: 2,
            normal: 3,
        }
    }

    pub fn quadruplet() -> Self {
        Self {
            actual: 4,
            normal: 3,
        }
    }

    pub fn quintuplet() -> Self {
        Self {
            actual: 5,
            normal: 4,
        }
    }

    pub fn sextuplet() -> Self {
        Self {
            actual: 6,
            normal: 4,
        }
    }

    pub fn septuplet() -> Self {
        Self {
            actual: 7,
            normal: 4,
        }
    }

    pub fn actual(self) -> u16 {
        self.actual
    }

    pub fn normal(self) -> u16 {
        self.normal
    }

    pub fn reduced(self) -> Self {
        let divisor = gcd_u16(self.actual, self.normal);
        Self {
            actual: self.actual / divisor,
            normal: self.normal / divisor,
        }
    }

    pub fn is_identity(self) -> bool {
        self.actual == self.normal
    }

    pub fn expected_total_ticks(self, normal_unit_ticks: u64) -> Result<u64, TupletSpecError> {
        if normal_unit_ticks == 0 {
            return Err(TupletSpecError::ZeroBaseDuration);
        }
        u64::from(self.normal).checked_mul(normal_unit_ticks).ok_or(
            TupletSpecError::ArithmeticOverflow {
                context: "预期总时值",
            },
        )
    }

    pub fn scaled_duration_ticks(self, written_ticks: u64) -> Result<(u64, u64), TupletSpecError> {
        if written_ticks == 0 {
            return Err(TupletSpecError::ZeroBaseDuration);
        }
        let numerator = u128::from(written_ticks) * u128::from(self.normal);
        let denominator = u128::from(self.actual);
        let quotient = u64::try_from(numerator / denominator).map_err(|_| {
            TupletSpecError::ArithmeticOverflow {
                context: "折算时值商",
            }
        })?;
        let remainder = u64::try_from(numerator % denominator).map_err(|_| {
            TupletSpecError::ArithmeticOverflow {
                context: "折算时值余数",
            }
        })?;
        Ok((quotient, remainder))
    }

    pub fn format_label(self, style: TupletLabelStyle) -> String {
        match style {
            TupletLabelStyle::NumberOnly => self.actual.to_string(),
            TupletLabelStyle::Ratio => format!("{}:{}", self.actual, self.normal),
            TupletLabelStyle::Hidden => String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TupletLabelStyle {
    NumberOnly,
    Ratio,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TupletBracketVisibility {
    Auto,
    Show,
    Hide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TupletPlacement {
    Above,
    Below,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TupletMember {
    pub note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub written_duration_ticks: u64,
    pub beamed: bool,
    pub staff_pos_sp: f64,
    pub stem_up: bool,
    pub has_flag_or_beam: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TupletGroup {
    pub id: u64,
    pub ratio: TupletRatio,
    pub start_tick: u64,
    pub normal_unit_ticks: u64,
    pub members: Vec<TupletMember>,
    pub nesting_depth: u8,
    pub bracket_visibility: TupletBracketVisibility,
    pub label_style: TupletLabelStyle,
    pub placement_override: Option<TupletPlacement>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TupletDurationAudit {
    pub expected_total_ticks: u64,
    pub actual_total_ticks: u64,
    pub residual_ticks: i128,
    pub is_exact: bool,
    pub per_member_ticks: Vec<u64>,
    pub remainder_distributed_ticks: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TupletLayoutParams {
    pub staff_space_clearance_sp: f64,
    pub nesting_step_sp: f64,
    pub hook_height_sp: f64,
    pub line_thickness_sp: f64,
    pub max_slope: f64,
    pub label_char_width_sp: f64,
    pub label_padding_sp: f64,
    pub endpoint_extend_sp: f64,
    pub max_nesting_depth: u8,
}

impl Default for TupletLayoutParams {
    fn default() -> Self {
        Self {
            staff_space_clearance_sp: DEFAULT_STAFF_SPACE_CLEARANCE_SP,
            nesting_step_sp: DEFAULT_NESTING_STEP_SP,
            hook_height_sp: DEFAULT_HOOK_HEIGHT_SP,
            line_thickness_sp: DEFAULT_LINE_THICKNESS_SP,
            max_slope: DEFAULT_MAX_SLOPE,
            label_char_width_sp: DEFAULT_LABEL_CHAR_WIDTH_SP,
            label_padding_sp: DEFAULT_LABEL_PADDING_SP,
            endpoint_extend_sp: DEFAULT_ENDPOINT_EXTEND_SP,
            max_nesting_depth: DEFAULT_MAX_NESTING_DEPTH,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TupletBracketGeometry {
    pub placement: TupletPlacement,
    pub show_bracket: bool,
    pub label_text: String,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub start_y_sp: f64,
    pub end_y_sp: f64,
    pub slope: f64,
    pub hook_height_sp: f64,
    pub line_thickness_sp: f64,
    pub label_center_x_sp: f64,
    pub label_center_y_sp: f64,
    pub label_gap_width_sp: f64,
    pub nesting_offset_sp: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TupletLayoutReport {
    pub group_id: u64,
    pub audit: TupletDurationAudit,
    pub geometry: TupletBracketGeometry,
    pub bar_aligned: bool,
}

pub fn gcd_u16(mut a: u16, mut b: u16) -> u16 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    if a == 0 { 1 } else { a }
}

pub fn distribute_tuplet_ticks(
    ratio: TupletRatio,
    normal_unit_ticks: u64,
) -> Result<Vec<u64>, TupletSpecError> {
    let total = ratio.expected_total_ticks(normal_unit_ticks)?;
    let count = u64::from(ratio.actual());
    let base = total / count;
    let remainder = total % count;
    let mut slots = Vec::with_capacity(usize::from(ratio.actual()));
    for idx in 0..count {
        let extra = u64::from(idx < remainder);
        slots.push(base + extra);
    }
    Ok(slots)
}

pub fn validate_tuplet_group(
    group: &TupletGroup,
    bar_ticks: Option<u64>,
    max_nesting_depth: u8,
) -> Result<TupletDurationAudit, TupletSpecError> {
    if group.nesting_depth > max_nesting_depth {
        return Err(TupletSpecError::NestingDepthExceeded {
            depth: group.nesting_depth,
            max_depth: max_nesting_depth,
        });
    }
    if group.members.is_empty() {
        return Err(TupletSpecError::EmptyMembers);
    }
    let expected_total_ticks = group.ratio.expected_total_ticks(group.normal_unit_ticks)?;
    if expected_total_ticks == 0 {
        return Err(TupletSpecError::ZeroSpanDuration);
    }
    if let Some(bar_len) = bar_ticks {
        let span_end = group.start_tick.checked_add(expected_total_ticks).ok_or(
            TupletSpecError::ArithmeticOverflow {
                context: "小节边界终点",
            },
        )?;
        if span_end > bar_len {
            return Err(TupletSpecError::BarOverflow {
                start_tick: group.start_tick,
                span_ticks: expected_total_ticks,
                bar_ticks: bar_len,
            });
        }
    }
    let span_end_tick = group.start_tick.checked_add(expected_total_ticks).ok_or(
        TupletSpecError::ArithmeticOverflow {
            context: "多连音跨度终点",
        },
    )?;
    let mut previous_start = group.start_tick;
    let mut actual_total_ticks: u64 = 0;
    let mut per_member_ticks = Vec::with_capacity(group.members.len());
    for (index, member) in group.members.iter().enumerate() {
        if member.start_tick < previous_start {
            return Err(TupletSpecError::NonMonotonicStart {
                index,
                previous: previous_start,
                current: member.start_tick,
            });
        }
        if member.duration_ticks == 0 {
            return Err(TupletSpecError::ZeroMemberDuration { index });
        }
        let end_tick = member.start_tick.checked_add(member.duration_ticks).ok_or(
            TupletSpecError::ArithmeticOverflow {
                context: "成员终点 tick",
            },
        )?;
        if end_tick > span_end_tick {
            return Err(TupletSpecError::MemberOutsideSpan {
                index,
                start_tick: member.start_tick,
                end_tick,
                span_end_tick,
            });
        }
        previous_start = member.start_tick;
        actual_total_ticks = actual_total_ticks
            .checked_add(member.duration_ticks)
            .ok_or(TupletSpecError::ArithmeticOverflow {
                context: "成员累计总时值",
            })?;
        per_member_ticks.push(member.duration_ticks);
    }
    if actual_total_ticks != expected_total_ticks {
        return Err(TupletSpecError::DurationMismatch {
            expected_ticks: expected_total_ticks,
            actual_ticks: actual_total_ticks,
        });
    }
    let remainder_distributed_ticks = expected_total_ticks % u64::from(group.ratio.actual());
    let residual_ticks = i128::from(actual_total_ticks) - i128::from(expected_total_ticks);
    Ok(TupletDurationAudit {
        expected_total_ticks,
        actual_total_ticks,
        residual_ticks,
        is_exact: residual_ticks == 0,
        per_member_ticks,
        remainder_distributed_ticks,
    })
}

pub fn resolve_bracket_visibility(group: &TupletGroup) -> bool {
    match group.bracket_visibility {
        TupletBracketVisibility::Show => true,
        TupletBracketVisibility::Hide => false,
        TupletBracketVisibility::Auto => {
            if group.nesting_depth > 0 {
                return true;
            }
            if group.members.len() < 2 {
                return true;
            }
            let all_beamed = group
                .members
                .iter()
                .all(|member| member.beamed && member.has_flag_or_beam);
            let same_written = group.members.first().is_some_and(|first| {
                group
                    .members
                    .iter()
                    .all(|member| member.written_duration_ticks == first.written_duration_ticks)
            });
            let matches_ratio = group.members.len() == usize::from(group.ratio.actual());
            !(all_beamed && same_written && matches_ratio)
        }
    }
}

pub fn resolve_placement(group: &TupletGroup) -> TupletPlacement {
    if let Some(placement) = group.placement_override {
        return placement;
    }
    let up_count = group.members.iter().filter(|m| m.stem_up).count();
    let down_count = group.members.len().saturating_sub(up_count);
    if up_count >= down_count {
        TupletPlacement::Above
    } else {
        TupletPlacement::Below
    }
}

fn require_finite(value: f64, field: &'static str) -> Result<f64, TupletSpecError> {
    if !value.is_finite() {
        return Err(TupletSpecError::InvalidCoordinate { field });
    }
    Ok(value)
}

pub fn compute_tuplet_bracket_geometry(
    group: &TupletGroup,
    member_x_sp: &[f64],
    params: &TupletLayoutParams,
) -> Result<TupletBracketGeometry, TupletSpecError> {
    if group.nesting_depth > params.max_nesting_depth {
        return Err(TupletSpecError::NestingDepthExceeded {
            depth: group.nesting_depth,
            max_depth: params.max_nesting_depth,
        });
    }
    if group.members.is_empty() {
        return Err(TupletSpecError::EmptyMembers);
    }
    if group.members.len() != member_x_sp.len() {
        return Err(TupletSpecError::MemberCountMismatch {
            expected: group.members.len(),
            actual: member_x_sp.len(),
        });
    }
    let clearance = require_finite(params.staff_space_clearance_sp, "staff_space_clearance_sp")?;
    let nesting_step = require_finite(params.nesting_step_sp, "nesting_step_sp")?;
    let hook_height = require_finite(params.hook_height_sp, "hook_height_sp")?;
    let line_thickness = require_finite(params.line_thickness_sp, "line_thickness_sp")?;
    let max_slope = require_finite(params.max_slope, "max_slope")?;
    let char_width = require_finite(params.label_char_width_sp, "label_char_width_sp")?;
    let padding = require_finite(params.label_padding_sp, "label_padding_sp")?;
    let extend = require_finite(params.endpoint_extend_sp, "endpoint_extend_sp")?;
    if clearance < 0.0
        || nesting_step < 0.0
        || hook_height < 0.0
        || line_thickness <= 0.0
        || max_slope < 0.0
        || char_width < 0.0
        || padding < 0.0
        || extend < 0.0
    {
        return Err(TupletSpecError::InvalidGeometry {
            reason: "间距、厚度、斜率或延伸量不可为负且线宽必须大于 0",
        });
    }
    for (idx, &x) in member_x_sp.iter().enumerate() {
        require_finite(x, "member_x_sp")?;
        if idx > 0 && x < member_x_sp[idx - 1] {
            return Err(TupletSpecError::InvalidGeometry {
                reason: "成员水平坐标必须单调不减",
            });
        }
    }
    for member in &group.members {
        require_finite(member.staff_pos_sp, "staff_pos_sp")?;
    }
    let first_x = member_x_sp[0];
    let last_x = member_x_sp[member_x_sp.len() - 1];
    let start_x_sp = first_x - extend;
    let end_x_sp = last_x + extend;
    let dx = end_x_sp - start_x_sp;
    let placement = resolve_placement(group);
    let show_bracket = resolve_bracket_visibility(group);
    let nesting_offset_sp = f64::from(group.nesting_depth) * nesting_step;
    let first_pos = group.members[0].staff_pos_sp;
    let last_pos = group.members[group.members.len() - 1].staff_pos_sp;
    let raw_slope = if dx.abs() <= f64::EPSILON {
        0.0
    } else {
        (last_pos - first_pos) / dx
    };
    let slope = raw_slope.clamp(-max_slope, max_slope);
    let mid_x_sp = (start_x_sp + end_x_sp) * 0.5;
    let offset_sign = match placement {
        TupletPlacement::Above => -1.0,
        TupletPlacement::Below => 1.0,
    };
    let extreme_pos = match placement {
        TupletPlacement::Above => group
            .members
            .iter()
            .map(|m| m.staff_pos_sp)
            .fold(f64::INFINITY, f64::min),
        TupletPlacement::Below => group
            .members
            .iter()
            .map(|m| m.staff_pos_sp)
            .fold(f64::NEG_INFINITY, f64::max),
    };
    let anchor_mid_y = extreme_pos + offset_sign * (clearance + nesting_offset_sp);
    let start_y_sp = anchor_mid_y - slope * (mid_x_sp - start_x_sp);
    let end_y_sp = anchor_mid_y + slope * (end_x_sp - mid_x_sp);
    let label_text = group.ratio.format_label(group.label_style);
    let label_gap_width_sp = if label_text.is_empty() {
        0.0
    } else {
        let char_count = label_text.chars().count() as f64;
        (char_count * char_width + padding * 2.0).min(dx)
    };
    let signed_hook = match placement {
        TupletPlacement::Above => hook_height,
        TupletPlacement::Below => -hook_height,
    };
    Ok(TupletBracketGeometry {
        placement,
        show_bracket,
        label_text,
        start_x_sp,
        end_x_sp,
        start_y_sp,
        end_y_sp,
        slope,
        hook_height_sp: signed_hook,
        line_thickness_sp: line_thickness,
        label_center_x_sp: mid_x_sp,
        label_center_y_sp: anchor_mid_y,
        label_gap_width_sp,
        nesting_offset_sp,
    })
}

pub fn plan_tuplet_layout(
    group: &TupletGroup,
    member_x_sp: &[f64],
    bar_ticks: Option<u64>,
    params: &TupletLayoutParams,
) -> Result<TupletLayoutReport, TupletSpecError> {
    let audit = validate_tuplet_group(group, bar_ticks, params.max_nesting_depth)?;
    let geometry = compute_tuplet_bracket_geometry(group, member_x_sp, params)?;
    let bar_aligned = match bar_ticks {
        Some(bar_len) => group.start_tick + audit.expected_total_ticks <= bar_len,
        None => true,
    };
    Ok(TupletLayoutReport {
        group_id: group.id,
        audit,
        geometry,
        bar_aligned,
    })
}

pub fn check_nested_bracket_clearance(
    outer: &TupletBracketGeometry,
    inner: &TupletBracketGeometry,
    min_clearance_sp: f64,
) -> Result<bool, TupletSpecError> {
    require_finite(min_clearance_sp, "min_clearance_sp")?;
    if min_clearance_sp < 0.0 {
        return Err(TupletSpecError::InvalidGeometry {
            reason: "最小嵌套间距不可为负",
        });
    }
    if outer.placement != inner.placement {
        return Ok(true);
    }
    let gap = (outer.label_center_y_sp - inner.label_center_y_sp).abs();
    Ok(gap >= min_clearance_sp)
}
