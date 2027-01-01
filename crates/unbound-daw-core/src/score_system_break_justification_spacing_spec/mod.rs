use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq)]
pub enum ScoreSpacingError {
    InvalidDuration {
        numerator: u32,
        denominator: u32,
    },
    InvalidCurveParameter {
        field: &'static str,
        value: f64,
    },
    InvalidRodDimension {
        field: &'static str,
        value: f64,
    },
    InvalidStiffness {
        field: &'static str,
        value: f64,
    },
    InvalidWidthBounds {
        min_width_sp: f64,
        max_width_sp: f64,
    },
    EmptyScoreMeasures,
    EmptyMeasureColumns {
        measure_number: u32,
    },
    DuplicateMeasureNumber {
        measure_number: u32,
    },
    InvalidPageConfig {
        field: &'static str,
        value: f64,
    },
    InvalidMeasureCountConstraint {
        min_measures: usize,
        max_measures: usize,
    },
    LockedMeasureBreakConflict {
        measure_number: u32,
        locked_count: usize,
    },
    InfeasibleSystemBreak {
        reason: String,
    },
    InfeasiblePageCapacity {
        system_height_sp: f64,
        available_height_sp: f64,
    },
}

impl fmt::Display for ScoreSpacingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDuration {
                numerator,
                denominator,
            } => write!(
                f,
                "音符时值分数无效（{numerator}/{denominator}）：分子与分母必须均大于零"
            ),
            Self::InvalidCurveParameter { field, value } => {
                write!(f, "对数间距曲线参数 {field} 无效（当前值 {value}）")
            }
            Self::InvalidRodDimension { field, value } => write!(
                f,
                "防碰撞刚性杆件参数 {field} 无效（当前值 {value}）：必须为有限非负值"
            ),
            Self::InvalidStiffness { field, value } => write!(
                f,
                "弹性弹簧刚度参数 {field} 无效（当前值 {value}）：必须为有限正值"
            ),
            Self::InvalidWidthBounds {
                min_width_sp,
                max_width_sp,
            } => write!(
                f,
                "宽度上下限配置无效：最小宽度 {min_width_sp} 不得大于最大宽度 {max_width_sp}"
            ),
            Self::EmptyScoreMeasures => write!(f, "总谱小节序列不能为空"),
            Self::EmptyMeasureColumns { measure_number } => {
                write!(f, "第 {measure_number} 小节内音符间距列不能为空")
            }
            Self::DuplicateMeasureNumber { measure_number } => {
                write!(f, "总谱存在重复的小节编号：{measure_number}")
            }
            Self::InvalidPageConfig { field, value } => {
                write!(f, "页面与谱行配置参数 {field} 无效（当前值 {value}）")
            }
            Self::InvalidMeasureCountConstraint {
                min_measures,
                max_measures,
            } => write!(
                f,
                "每行小节数约束无效（下限 {min_measures}，上限 {max_measures}）：下限必须大于零且不得超过上限"
            ),
            Self::LockedMeasureBreakConflict {
                measure_number,
                locked_count,
            } => write!(
                f,
                "第 {measure_number} 小节的断行标记与锁定每行 {locked_count} 小节约束冲突"
            ),
            Self::InfeasibleSystemBreak { reason } => {
                write!(f, "动态规划断行求解无可行方案：{reason}")
            }
            Self::InfeasiblePageCapacity {
                system_height_sp,
                available_height_sp,
            } => write!(
                f,
                "页面垂直容量不足：单行谱行高度 {system_height_sp} 超过可用高度 {available_height_sp}"
            ),
        }
    }
}

impl Error for ScoreSpacingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DurationFraction {
    pub numerator: u32,
    pub denominator: u32,
}

impl DurationFraction {
    pub fn new(numerator: u32, denominator: u32) -> Result<Self, ScoreSpacingError> {
        if numerator == 0 || denominator == 0 {
            return Err(ScoreSpacingError::InvalidDuration {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn as_whole_notes(self) -> f64 {
        f64::from(self.numerator) / f64::from(self.denominator)
    }

    pub fn as_quarter_beats(self) -> f64 {
        self.as_whole_notes() * 4.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpacingCurveKind {
    GourlayLogarithmic,
    RaderPowerLog,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GourlaySpacingCurve {
    pub kind: SpacingCurveKind,
    pub reference_duration: DurationFraction,
    pub reference_width_sp: f64,
    pub log_slope: f64,
    pub rader_exponent: f64,
    pub min_width_sp: f64,
    pub max_width_sp: f64,
    pub grace_note_width_sp: f64,
}

impl GourlaySpacingCurve {
    pub fn default_engraving() -> Self {
        Self {
            kind: SpacingCurveKind::GourlayLogarithmic,
            reference_duration: DurationFraction {
                numerator: 1,
                denominator: 4,
            },
            reference_width_sp: 3.2,
            log_slope: 0.35,
            rader_exponent: 0.62,
            min_width_sp: 0.9,
            max_width_sp: 9.0,
            grace_note_width_sp: 1.25,
        }
    }

    pub fn validate(&self) -> Result<(), ScoreSpacingError> {
        if self.reference_duration.numerator == 0 || self.reference_duration.denominator == 0 {
            return Err(ScoreSpacingError::InvalidDuration {
                numerator: self.reference_duration.numerator,
                denominator: self.reference_duration.denominator,
            });
        }
        ensure_positive_finite("reference_width_sp", self.reference_width_sp, true)?;
        ensure_positive_finite("log_slope", self.log_slope, true)?;
        ensure_positive_finite("rader_exponent", self.rader_exponent, true)?;
        ensure_positive_finite("min_width_sp", self.min_width_sp, true)?;
        ensure_positive_finite("max_width_sp", self.max_width_sp, true)?;
        ensure_positive_finite("grace_note_width_sp", self.grace_note_width_sp, true)?;
        if self.min_width_sp > self.max_width_sp {
            return Err(ScoreSpacingError::InvalidWidthBounds {
                min_width_sp: self.min_width_sp,
                max_width_sp: self.max_width_sp,
            });
        }
        Ok(())
    }

    pub fn ideal_width_for_duration(
        &self,
        duration: DurationFraction,
    ) -> Result<f64, ScoreSpacingError> {
        self.validate()?;
        if duration.numerator == 0 || duration.denominator == 0 {
            return Err(ScoreSpacingError::InvalidDuration {
                numerator: duration.numerator,
                denominator: duration.denominator,
            });
        }
        let ratio = duration.as_whole_notes() / self.reference_duration.as_whole_notes();
        let raw = match self.kind {
            SpacingCurveKind::GourlayLogarithmic => {
                let factor = 1.0 + self.log_slope * ratio.log2();
                self.reference_width_sp * factor.max(0.25)
            }
            SpacingCurveKind::RaderPowerLog => {
                let power_part = ratio.powf(self.rader_exponent);
                let log_part = (1.0 + self.log_slope * ratio.log2()).max(0.25);
                self.reference_width_sp * (0.5 * power_part + 0.5 * log_part)
            }
        };
        Ok(raw.clamp(self.min_width_sp, self.max_width_sp))
    }

    pub fn ideal_width_for_grace(&self) -> Result<f64, ScoreSpacingError> {
        self.validate()?;
        Ok(self.grace_note_width_sp)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollisionRodBreakdown {
    pub notehead_width_sp: f64,
    pub accidental_prefix_sp: f64,
    pub augmentation_dot_sp: f64,
    pub lyric_syllable_sp: f64,
    pub barline_clearance_sp: f64,
    pub courtesy_clef_key_prefix_sp: f64,
    pub extra_collision_margin_sp: f64,
}

impl CollisionRodBreakdown {
    pub fn validate(&self) -> Result<(), ScoreSpacingError> {
        ensure_non_negative_rod("notehead_width_sp", self.notehead_width_sp)?;
        ensure_non_negative_rod("accidental_prefix_sp", self.accidental_prefix_sp)?;
        ensure_non_negative_rod("augmentation_dot_sp", self.augmentation_dot_sp)?;
        ensure_non_negative_rod("lyric_syllable_sp", self.lyric_syllable_sp)?;
        ensure_non_negative_rod("barline_clearance_sp", self.barline_clearance_sp)?;
        ensure_non_negative_rod(
            "courtesy_clef_key_prefix_sp",
            self.courtesy_clef_key_prefix_sp,
        )?;
        ensure_non_negative_rod("extra_collision_margin_sp", self.extra_collision_margin_sp)?;
        Ok(())
    }

    pub fn total_rod_width_sp(&self) -> Result<f64, ScoreSpacingError> {
        self.validate()?;
        let glyph_cluster =
            self.notehead_width_sp + self.accidental_prefix_sp + self.augmentation_dot_sp;
        let core_body = glyph_cluster.max(self.lyric_syllable_sp);
        Ok(core_body
            + self.barline_clearance_sp
            + self.courtesy_clef_key_prefix_sp
            + self.extra_collision_margin_sp)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpacingColumnInput {
    pub column_id: u32,
    pub duration: Option<DurationFraction>,
    pub rod: CollisionRodBreakdown,
    pub stretch_stiffness: f64,
    pub compress_stiffness: f64,
    pub max_width_sp: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpringRodElement {
    pub column_id: u32,
    pub ideal_width_sp: f64,
    pub rod_min_width_sp: f64,
    pub stretch_stiffness: f64,
    pub compress_stiffness: f64,
    pub max_width_sp: Option<f64>,
}

impl SpringRodElement {
    pub fn from_input(
        input: &SpacingColumnInput,
        curve: &GourlaySpacingCurve,
    ) -> Result<Self, ScoreSpacingError> {
        ensure_positive_stiffness("stretch_stiffness", input.stretch_stiffness)?;
        ensure_positive_stiffness("compress_stiffness", input.compress_stiffness)?;
        let rod_min_width_sp = input.rod.total_rod_width_sp()?;
        let curve_ideal = match input.duration {
            Some(dur) => curve.ideal_width_for_duration(dur)?,
            None => curve.ideal_width_for_grace()?,
        };
        let ideal_width_sp = curve_ideal.max(rod_min_width_sp);
        if let Some(max_w) = input.max_width_sp {
            if !max_w.is_finite() || max_w < rod_min_width_sp {
                return Err(ScoreSpacingError::InvalidWidthBounds {
                    min_width_sp: rod_min_width_sp,
                    max_width_sp: max_w,
                });
            }
        }
        let clamped_ideal = match input.max_width_sp {
            Some(max_w) => ideal_width_sp.min(max_w),
            None => ideal_width_sp,
        };
        Ok(Self {
            column_id: input.column_id,
            ideal_width_sp: clamped_ideal,
            rod_min_width_sp,
            stretch_stiffness: input.stretch_stiffness,
            compress_stiffness: input.compress_stiffness,
            max_width_sp: input.max_width_sp,
        })
    }

    pub fn width_at_force(&self, force: f64) -> f64 {
        let raw = if force >= 0.0 {
            self.ideal_width_sp + force / self.stretch_stiffness
        } else {
            self.ideal_width_sp + force / self.compress_stiffness
        };
        let lower_clamped = raw.max(self.rod_min_width_sp);
        match self.max_width_sp {
            Some(max_w) => lower_clamped.min(max_w),
            None => lower_clamped,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpringChainSummary {
    pub ideal_width_sp: f64,
    pub rod_min_width_sp: f64,
    pub composite_stretch_stiffness: f64,
    pub composite_compress_stiffness: f64,
    pub max_width_sp: Option<f64>,
}

pub fn compose_spring_chain(
    elements: &[SpringRodElement],
) -> Result<SpringChainSummary, ScoreSpacingError> {
    if elements.is_empty() {
        return Err(ScoreSpacingError::InfeasibleSystemBreak {
            reason: String::from("弹簧链合成元素集合不能为空"),
        });
    }
    let mut ideal_sum = 0.0;
    let mut rod_sum = 0.0;
    let mut stretch_compliance = 0.0;
    let mut compress_compliance = 0.0;
    let mut max_sum: Option<f64> = Some(0.0);

    for elem in elements {
        ensure_positive_stiffness("stretch_stiffness", elem.stretch_stiffness)?;
        ensure_positive_stiffness("compress_stiffness", elem.compress_stiffness)?;
        ideal_sum += elem.ideal_width_sp;
        rod_sum += elem.rod_min_width_sp;
        stretch_compliance += 1.0 / elem.stretch_stiffness;
        compress_compliance += 1.0 / elem.compress_stiffness;
        max_sum = match (max_sum, elem.max_width_sp) {
            (Some(acc), Some(mw)) => Some(acc + mw),
            _ => None,
        };
    }

    Ok(SpringChainSummary {
        ideal_width_sp: ideal_sum,
        rod_min_width_sp: rod_sum,
        composite_stretch_stiffness: 1.0 / stretch_compliance,
        composite_compress_stiffness: 1.0 / compress_compliance,
        max_width_sp: max_sum,
    })
}

pub fn solve_spring_rod_force(
    elements: &[SpringRodElement],
    target_width_sp: f64,
) -> (f64, Vec<f64>, bool) {
    let rod_sum: f64 = elements.iter().map(|e| e.rod_min_width_sp).sum();
    let ideal_sum: f64 = elements.iter().map(|e| e.ideal_width_sp).sum();

    if target_width_sp <= rod_sum + 1e-9 {
        let widths = elements.iter().map(|e| e.rod_min_width_sp).collect();
        let is_overfull = target_width_sp + 1e-6 < rod_sum;
        let max_compress_force = elements
            .iter()
            .map(|e| (e.rod_min_width_sp - e.ideal_width_sp) * e.compress_stiffness)
            .fold(0.0_f64, f64::min);
        let extra_deficit = (rod_sum - target_width_sp).max(0.0);
        let force = max_compress_force - extra_deficit;
        return (force, widths, is_overfull);
    }

    if (target_width_sp - ideal_sum).abs() <= 1e-9 {
        let widths = elements.iter().map(|e| e.ideal_width_sp).collect();
        return (0.0, widths, false);
    }

    if target_width_sp > ideal_sum {
        let all_bounded = elements.iter().all(|e| e.max_width_sp.is_some());
        if all_bounded {
            let max_total: f64 = elements
                .iter()
                .map(|e| match e.max_width_sp {
                    Some(v) => v,
                    None => e.ideal_width_sp,
                })
                .sum();
            if target_width_sp >= max_total - 1e-9 {
                let widths = elements
                    .iter()
                    .map(|e| match e.max_width_sp {
                        Some(v) => v,
                        None => e.ideal_width_sp,
                    })
                    .collect();
                let max_force = elements
                    .iter()
                    .map(|e| {
                        let bound = match e.max_width_sp {
                            Some(v) => v,
                            None => e.ideal_width_sp,
                        };
                        (bound - e.ideal_width_sp) * e.stretch_stiffness
                    })
                    .fold(0.0_f64, f64::max);
                return (max_force, widths, false);
            }
        }

        let mut lo = 0.0_f64;
        let mut hi = 1.0_f64;
        for _ in 0..48 {
            let w: f64 = elements.iter().map(|e| e.width_at_force(hi)).sum();
            if w >= target_width_sp {
                break;
            }
            hi *= 2.0;
        }
        for _ in 0..64 {
            let mid = 0.5 * (lo + hi);
            let w: f64 = elements.iter().map(|e| e.width_at_force(mid)).sum();
            if w < target_width_sp {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let force = 0.5 * (lo + hi);
        let widths = elements.iter().map(|e| e.width_at_force(force)).collect();
        (force, widths, false)
    } else {
        let mut hi = 0.0_f64;
        let mut lo = -1.0_f64;
        for _ in 0..48 {
            let w: f64 = elements.iter().map(|e| e.width_at_force(lo)).sum();
            if w <= target_width_sp {
                break;
            }
            lo *= 2.0;
        }
        for _ in 0..64 {
            let mid = 0.5 * (lo + hi);
            let w: f64 = elements.iter().map(|e| e.width_at_force(mid)).sum();
            if w > target_width_sp {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let force = 0.5 * (lo + hi);
        let widths = elements.iter().map(|e| e.width_at_force(force)).collect();
        (force, widths, false)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasureBreakDirective {
    Normal,
    ForceBreakAfter,
    ForbidBreakAfter,
    ForcePageBreakAfter,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasureLayoutInput {
    pub measure_number: u32,
    pub columns: Vec<SpacingColumnInput>,
    pub break_directive: MeasureBreakDirective,
    pub system_start_preamble_sp: f64,
    pub courtesy_end_width_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LastLineAlignmentMode {
    AutoAdaptive,
    ForceJustify,
    LeftAlignedRagged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LastLineDecision {
    JustifiedFull,
    NaturalLeftAligned,
    TooShortWarning,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemBreakConfig {
    pub page_content_width_sp: f64,
    pub first_system_indent_sp: f64,
    pub subsequent_system_indent_sp: f64,
    pub locked_measures_per_system: Option<usize>,
    pub min_measures_per_system: usize,
    pub max_measures_per_system: usize,
    pub stretch_penalty_weight: f64,
    pub compress_penalty_weight: f64,
    pub overfull_penalty_weight: f64,
    pub underfull_penalty_weight: f64,
    pub inconsistency_penalty_weight: f64,
    pub system_count_penalty: f64,
    pub ragged_last_line_threshold: f64,
    pub last_line_justify_threshold: f64,
    pub last_line_mode: LastLineAlignmentMode,
    pub page_vertical_capacity_sp: f64,
    pub first_page_header_height_sp: f64,
    pub system_height_sp: f64,
    pub system_vertical_gap_sp: f64,
}

impl SystemBreakConfig {
    pub fn default_engraving() -> Self {
        Self {
            page_content_width_sp: 100.0,
            first_system_indent_sp: 8.0,
            subsequent_system_indent_sp: 2.0,
            locked_measures_per_system: None,
            min_measures_per_system: 1,
            max_measures_per_system: 8,
            stretch_penalty_weight: 25.0,
            compress_penalty_weight: 45.0,
            overfull_penalty_weight: 10000.0,
            underfull_penalty_weight: 400.0,
            inconsistency_penalty_weight: 35.0,
            system_count_penalty: 18.0,
            ragged_last_line_threshold: 0.45,
            last_line_justify_threshold: 0.72,
            last_line_mode: LastLineAlignmentMode::AutoAdaptive,
            page_vertical_capacity_sp: 140.0,
            first_page_header_height_sp: 24.0,
            system_height_sp: 20.0,
            system_vertical_gap_sp: 8.0,
        }
    }

    pub fn validate(&self) -> Result<(), ScoreSpacingError> {
        ensure_positive_page("page_content_width_sp", self.page_content_width_sp)?;
        ensure_non_negative_page("first_system_indent_sp", self.first_system_indent_sp)?;
        ensure_non_negative_page(
            "subsequent_system_indent_sp",
            self.subsequent_system_indent_sp,
        )?;
        if self.first_system_indent_sp >= self.page_content_width_sp {
            return Err(ScoreSpacingError::InvalidPageConfig {
                field: "first_system_indent_sp",
                value: self.first_system_indent_sp,
            });
        }
        if self.subsequent_system_indent_sp >= self.page_content_width_sp {
            return Err(ScoreSpacingError::InvalidPageConfig {
                field: "subsequent_system_indent_sp",
                value: self.subsequent_system_indent_sp,
            });
        }
        if self.min_measures_per_system == 0
            || self.min_measures_per_system > self.max_measures_per_system
        {
            return Err(ScoreSpacingError::InvalidMeasureCountConstraint {
                min_measures: self.min_measures_per_system,
                max_measures: self.max_measures_per_system,
            });
        }
        if let Some(locked) = self.locked_measures_per_system {
            if locked == 0 {
                return Err(ScoreSpacingError::InvalidMeasureCountConstraint {
                    min_measures: 0,
                    max_measures: self.max_measures_per_system,
                });
            }
        }
        ensure_non_negative_page("stretch_penalty_weight", self.stretch_penalty_weight)?;
        ensure_non_negative_page("compress_penalty_weight", self.compress_penalty_weight)?;
        ensure_non_negative_page("overfull_penalty_weight", self.overfull_penalty_weight)?;
        ensure_non_negative_page("underfull_penalty_weight", self.underfull_penalty_weight)?;
        ensure_non_negative_page(
            "inconsistency_penalty_weight",
            self.inconsistency_penalty_weight,
        )?;
        ensure_non_negative_page("system_count_penalty", self.system_count_penalty)?;
        if !self.ragged_last_line_threshold.is_finite()
            || self.ragged_last_line_threshold <= 0.0
            || self.ragged_last_line_threshold >= 1.0
        {
            return Err(ScoreSpacingError::InvalidPageConfig {
                field: "ragged_last_line_threshold",
                value: self.ragged_last_line_threshold,
            });
        }
        if !self.last_line_justify_threshold.is_finite()
            || self.last_line_justify_threshold < self.ragged_last_line_threshold
            || self.last_line_justify_threshold > 1.0
        {
            return Err(ScoreSpacingError::InvalidPageConfig {
                field: "last_line_justify_threshold",
                value: self.last_line_justify_threshold,
            });
        }
        ensure_positive_page("page_vertical_capacity_sp", self.page_vertical_capacity_sp)?;
        ensure_non_negative_page(
            "first_page_header_height_sp",
            self.first_page_header_height_sp,
        )?;
        ensure_positive_page("system_height_sp", self.system_height_sp)?;
        ensure_non_negative_page("system_vertical_gap_sp", self.system_vertical_gap_sp)?;
        let first_page_avail = self.page_vertical_capacity_sp - self.first_page_header_height_sp;
        if self.system_height_sp > first_page_avail {
            return Err(ScoreSpacingError::InfeasiblePageCapacity {
                system_height_sp: self.system_height_sp,
                available_height_sp: first_page_avail.max(0.0),
            });
        }
        if self.system_height_sp > self.page_vertical_capacity_sp {
            return Err(ScoreSpacingError::InfeasiblePageCapacity {
                system_height_sp: self.system_height_sp,
                available_height_sp: self.page_vertical_capacity_sp,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedColumnLayout {
    pub column_id: u32,
    pub x_start_sp: f64,
    pub width_sp: f64,
    pub ideal_width_sp: f64,
    pub rod_min_width_sp: f64,
    pub applied_delta_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedMeasureLayout {
    pub measure_number: u32,
    pub x_start_sp: f64,
    pub width_sp: f64,
    pub ideal_width_sp: f64,
    pub rod_min_width_sp: f64,
    pub columns: Vec<ResolvedColumnLayout>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedSystemLayout {
    pub system_index: usize,
    pub page_index: usize,
    pub y_top_sp: f64,
    pub indent_sp: f64,
    pub preamble_width_sp: f64,
    pub courtesy_end_width_sp: f64,
    pub available_music_width_sp: f64,
    pub resolved_music_width_sp: f64,
    pub ideal_music_width_sp: f64,
    pub rod_min_music_width_sp: f64,
    pub composite_stretch_stiffness: f64,
    pub composite_compress_stiffness: f64,
    pub equilibrium_force: f64,
    pub fill_ratio: f64,
    pub demerits: f64,
    pub is_justified: bool,
    pub is_overfull: bool,
    pub last_line_decision: Option<LastLineDecision>,
    pub measures: Vec<ResolvedMeasureLayout>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedPageLayout {
    pub page_index: usize,
    pub available_height_sp: f64,
    pub used_height_sp: f64,
    pub remaining_height_sp: f64,
    pub vertical_fill_ratio: f64,
    pub system_indices: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LayoutDiagnosticCode {
    OverfullSystem,
    UnderfullSystem,
    ShortLastSystem,
    HighCompressionStress,
    HighStretchStress,
    TightRodCollisionRisk,
    PageVerticalUnderfill,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutDiagnostic {
    pub code: LayoutDiagnosticCode,
    pub system_index: Option<usize>,
    pub page_index: Option<usize>,
    pub severity_value: f64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutDiagnosticsSummary {
    pub total_measures: usize,
    pub total_systems: usize,
    pub total_pages: usize,
    pub total_demerits: f64,
    pub mean_fill_ratio: f64,
    pub max_stretch_force: f64,
    pub max_compression_force: f64,
    pub overfull_system_count: usize,
    pub has_short_last_system: bool,
    pub counts_by_code: BTreeMap<LayoutDiagnosticCode, usize>,
    pub affected_systems: BTreeSet<usize>,
    pub diagnostics: Vec<LayoutDiagnostic>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreLayoutSolution {
    pub systems: Vec<ResolvedSystemLayout>,
    pub pages: Vec<ResolvedPageLayout>,
    pub summary: LayoutDiagnosticsSummary,
}

struct PreparedMeasure {
    measure_number: u32,
    elements: Vec<SpringRodElement>,
    break_directive: MeasureBreakDirective,
    system_start_preamble_sp: f64,
    courtesy_end_width_sp: f64,
}

struct CandidateLineEval {
    available_music_width_sp: f64,
    indent_sp: f64,
    preamble_width_sp: f64,
    courtesy_end_width_sp: f64,
    summary: SpringChainSummary,
    force: f64,
    resolved_widths: Vec<f64>,
    is_justified: bool,
    is_overfull: bool,
    last_line_decision: Option<LastLineDecision>,
    demerits: f64,
    fitness_class: usize,
}

pub fn solve_score_layout(
    measures: &[MeasureLayoutInput],
    curve: &GourlaySpacingCurve,
    config: &SystemBreakConfig,
) -> Result<ScoreLayoutSolution, ScoreSpacingError> {
    curve.validate()?;
    config.validate()?;
    if measures.is_empty() {
        return Err(ScoreSpacingError::EmptyScoreMeasures);
    }

    let prepared = prepare_measures(measures, curve)?;
    validate_locked_directives(&prepared, config)?;

    let n = prepared.len();
    let inf = f64::INFINITY;
    let mut dp = vec![[inf; 3]; n + 1];
    let mut prev: Vec<[Option<(usize, usize)>; 3]> = vec![[None; 3]; n + 1];
    dp[0][1] = 0.0;

    for j in 1..=n {
        let is_last_line = j == n;
        if !is_last_line
            && prepared[j - 1].break_directive == MeasureBreakDirective::ForbidBreakAfter
        {
            continue;
        }

        for i in (0..j).rev() {
            let count = j - i;
            if let Some(locked) = config.locked_measures_per_system {
                if !is_last_line && count != locked {
                    continue;
                }
                if is_last_line && count > locked {
                    break;
                }
            } else {
                if count > config.max_measures_per_system {
                    break;
                }
                let forced_break_at_j = matches!(
                    prepared[j - 1].break_directive,
                    MeasureBreakDirective::ForceBreakAfter
                        | MeasureBreakDirective::ForcePageBreakAfter
                );
                if !is_last_line && !forced_break_at_j && count < config.min_measures_per_system {
                    continue;
                }
            }

            if has_internal_forced_break(&prepared, i, j) {
                break;
            }

            let any_reachable = dp[i].iter().any(|cost| cost.is_finite());
            if !any_reachable {
                continue;
            }

            let eval = match evaluate_candidate_system(&prepared, i, j, is_last_line, config) {
                Ok(v) => v,
                Err(_) => continue,
            };

            let curr_class = eval.fitness_class;
            let prev_costs = dp[i];
            for (prev_class, base_cost) in prev_costs.into_iter().enumerate() {
                if !base_cost.is_finite() {
                    continue;
                }
                let inconsistency = if i > 0 && prev_class.abs_diff(curr_class) >= 2 {
                    config.inconsistency_penalty_weight
                } else {
                    0.0
                };
                let total_cost = base_cost + eval.demerits + inconsistency;
                if total_cost < dp[j][curr_class] {
                    dp[j][curr_class] = total_cost;
                    prev[j][curr_class] = Some((i, prev_class));
                }
            }
        }
    }

    let mut best_class = None;
    let mut best_cost = inf;
    for (cls, &cost) in dp[n].iter().enumerate() {
        if cost < best_cost {
            best_cost = cost;
            best_class = Some(cls);
        }
    }

    let Some(mut curr_cls) = best_class else {
        return Err(ScoreSpacingError::InfeasibleSystemBreak {
            reason: String::from("在当前行宽、强制断行与每行小节数约束下无法找到任何合法断行路径"),
        });
    };

    let mut ranges = Vec::new();
    let mut cursor = n;
    while cursor > 0 {
        let Some((start, prev_cls)) = prev[cursor][curr_cls] else {
            return Err(ScoreSpacingError::InfeasibleSystemBreak {
                reason: String::from("动态规划回溯路径不完整"),
            });
        };
        ranges.push((start, cursor));
        cursor = start;
        curr_cls = prev_cls;
    }
    ranges.reverse();

    let mut systems = Vec::with_capacity(ranges.len());
    for (sys_idx, &(start, end)) in ranges.iter().enumerate() {
        let is_last_line = end == n;
        let eval = evaluate_candidate_system(&prepared, start, end, is_last_line, config)?;
        let resolved_system = build_resolved_system(sys_idx, &prepared, start, end, eval);
        systems.push(resolved_system);
    }

    let pages = paginate_systems(&mut systems, &prepared, &ranges, config)?;
    let summary = build_diagnostics_summary(n, &systems, &pages, best_cost, config);

    Ok(ScoreLayoutSolution {
        systems,
        pages,
        summary,
    })
}

fn prepare_measures(
    measures: &[MeasureLayoutInput],
    curve: &GourlaySpacingCurve,
) -> Result<Vec<PreparedMeasure>, ScoreSpacingError> {
    let mut seen_numbers = BTreeSet::new();
    let mut prepared = Vec::with_capacity(measures.len());

    for measure in measures {
        if !seen_numbers.insert(measure.measure_number) {
            return Err(ScoreSpacingError::DuplicateMeasureNumber {
                measure_number: measure.measure_number,
            });
        }
        if measure.columns.is_empty() {
            return Err(ScoreSpacingError::EmptyMeasureColumns {
                measure_number: measure.measure_number,
            });
        }
        ensure_non_negative_rod("system_start_preamble_sp", measure.system_start_preamble_sp)?;
        ensure_non_negative_rod("courtesy_end_width_sp", measure.courtesy_end_width_sp)?;

        let mut elements = Vec::with_capacity(measure.columns.len());
        for col in &measure.columns {
            elements.push(SpringRodElement::from_input(col, curve)?);
        }

        prepared.push(PreparedMeasure {
            measure_number: measure.measure_number,
            elements,
            break_directive: measure.break_directive,
            system_start_preamble_sp: measure.system_start_preamble_sp,
            courtesy_end_width_sp: measure.courtesy_end_width_sp,
        });
    }

    Ok(prepared)
}

fn validate_locked_directives(
    prepared: &[PreparedMeasure],
    config: &SystemBreakConfig,
) -> Result<(), ScoreSpacingError> {
    let Some(locked) = config.locked_measures_per_system else {
        return Ok(());
    };
    let n = prepared.len();
    for (idx, measure) in prepared.iter().enumerate() {
        if idx + 1 == n {
            continue;
        }
        let is_locked_boundary = (idx + 1).is_multiple_of(locked);
        if is_locked_boundary && measure.break_directive == MeasureBreakDirective::ForbidBreakAfter
        {
            return Err(ScoreSpacingError::LockedMeasureBreakConflict {
                measure_number: measure.measure_number,
                locked_count: locked,
            });
        }
        if !is_locked_boundary
            && matches!(
                measure.break_directive,
                MeasureBreakDirective::ForceBreakAfter | MeasureBreakDirective::ForcePageBreakAfter
            )
        {
            return Err(ScoreSpacingError::LockedMeasureBreakConflict {
                measure_number: measure.measure_number,
                locked_count: locked,
            });
        }
    }
    Ok(())
}

fn has_internal_forced_break(prepared: &[PreparedMeasure], start: usize, end: usize) -> bool {
    if end <= start + 1 {
        return false;
    }
    for item in &prepared[start..(end - 1)] {
        if matches!(
            item.break_directive,
            MeasureBreakDirective::ForceBreakAfter | MeasureBreakDirective::ForcePageBreakAfter
        ) {
            return true;
        }
    }
    false
}

fn evaluate_candidate_system(
    prepared: &[PreparedMeasure],
    start: usize,
    end: usize,
    is_last_line: bool,
    config: &SystemBreakConfig,
) -> Result<CandidateLineEval, ScoreSpacingError> {
    let indent_sp = if start == 0 {
        config.first_system_indent_sp
    } else {
        config.subsequent_system_indent_sp
    };
    let preamble_width_sp = prepared[start].system_start_preamble_sp;
    let courtesy_end_width_sp = if is_last_line {
        0.0
    } else {
        prepared[end - 1].courtesy_end_width_sp
    };
    let available_music_width_sp =
        config.page_content_width_sp - indent_sp - preamble_width_sp - courtesy_end_width_sp;
    if available_music_width_sp <= 1e-6 {
        return Err(ScoreSpacingError::InfeasibleSystemBreak {
            reason: String::from("谱行扣除缩进与谱号调号前置宽度后可用乐谱宽度不足"),
        });
    }

    let mut all_elements = Vec::new();
    for measure in &prepared[start..end] {
        all_elements.extend(measure.elements.iter().cloned());
    }
    let summary = compose_spring_chain(&all_elements)?;
    let natural_fill_ratio = summary.ideal_width_sp / available_music_width_sp;

    let (should_justify, last_line_decision) = if !is_last_line {
        (true, None)
    } else {
        match config.last_line_mode {
            LastLineAlignmentMode::ForceJustify => (true, Some(LastLineDecision::JustifiedFull)),
            LastLineAlignmentMode::LeftAlignedRagged => {
                let decision = if natural_fill_ratio < config.ragged_last_line_threshold {
                    LastLineDecision::TooShortWarning
                } else {
                    LastLineDecision::NaturalLeftAligned
                };
                (false, Some(decision))
            }
            LastLineAlignmentMode::AutoAdaptive => {
                if natural_fill_ratio >= config.last_line_justify_threshold {
                    (true, Some(LastLineDecision::JustifiedFull))
                } else if natural_fill_ratio < config.ragged_last_line_threshold {
                    (false, Some(LastLineDecision::TooShortWarning))
                } else {
                    (false, Some(LastLineDecision::NaturalLeftAligned))
                }
            }
        }
    };

    let (force, resolved_widths, is_overfull) = if should_justify {
        solve_spring_rod_force(&all_elements, available_music_width_sp)
    } else if summary.ideal_width_sp > available_music_width_sp {
        solve_spring_rod_force(&all_elements, available_music_width_sp)
    } else {
        let natural_widths = all_elements.iter().map(|e| e.ideal_width_sp).collect();
        (0.0, natural_widths, false)
    };

    let mut demerits = config.system_count_penalty;
    if is_overfull {
        let overflow = (summary.rod_min_width_sp - available_music_width_sp).max(0.0);
        let overflow_ratio = overflow / available_music_width_sp;
        demerits += config.overfull_penalty_weight * (1.0 + overflow_ratio * 10.0).powi(2);
    } else if force > 0.0 {
        let stretch_ratio =
            (available_music_width_sp - summary.ideal_width_sp).max(0.0) / summary.ideal_width_sp;
        let force_term = force.abs().powi(2) + (stretch_ratio * 3.0).powi(3);
        demerits += config.stretch_penalty_weight * force_term;
        if !is_last_line && natural_fill_ratio < 0.55 {
            let deficit = 0.55 - natural_fill_ratio;
            demerits += config.underfull_penalty_weight * deficit * deficit;
        }
    } else if force < 0.0 {
        let compress_ratio =
            (summary.ideal_width_sp - available_music_width_sp).max(0.0) / summary.ideal_width_sp;
        let force_term = force.abs().powi(2) + (compress_ratio * 3.5).powi(3);
        demerits += config.compress_penalty_weight * force_term;
    } else if let Some(LastLineDecision::TooShortWarning) = last_line_decision {
        let shortfall = (config.ragged_last_line_threshold - natural_fill_ratio).max(0.0);
        demerits += config.underfull_penalty_weight * 0.5 * shortfall * shortfall;
    }

    let fitness_class = if force < -0.75 {
        0
    } else if force <= 0.75 {
        1
    } else {
        2
    };

    let is_justified = should_justify || summary.ideal_width_sp > available_music_width_sp;

    Ok(CandidateLineEval {
        available_music_width_sp,
        indent_sp,
        preamble_width_sp,
        courtesy_end_width_sp,
        summary,
        force,
        resolved_widths,
        is_justified,
        is_overfull,
        last_line_decision,
        demerits,
        fitness_class,
    })
}

fn build_resolved_system(
    system_index: usize,
    prepared: &[PreparedMeasure],
    start: usize,
    end: usize,
    eval: CandidateLineEval,
) -> ResolvedSystemLayout {
    let mut measures_out = Vec::with_capacity(end - start);
    let mut x_cursor = eval.indent_sp + eval.preamble_width_sp;
    let mut width_cursor = 0usize;
    let mut total_resolved_music_width = 0.0;

    for measure in &prepared[start..end] {
        let measure_x_start = x_cursor;
        let mut measure_width = 0.0;
        let mut measure_ideal = 0.0;
        let mut measure_rod = 0.0;
        let mut cols_out = Vec::with_capacity(measure.elements.len());

        for elem in &measure.elements {
            let w = eval.resolved_widths[width_cursor];
            width_cursor += 1;
            cols_out.push(ResolvedColumnLayout {
                column_id: elem.column_id,
                x_start_sp: x_cursor,
                width_sp: w,
                ideal_width_sp: elem.ideal_width_sp,
                rod_min_width_sp: elem.rod_min_width_sp,
                applied_delta_sp: w - elem.ideal_width_sp,
            });
            x_cursor += w;
            measure_width += w;
            measure_ideal += elem.ideal_width_sp;
            measure_rod += elem.rod_min_width_sp;
        }

        total_resolved_music_width += measure_width;
        measures_out.push(ResolvedMeasureLayout {
            measure_number: measure.measure_number,
            x_start_sp: measure_x_start,
            width_sp: measure_width,
            ideal_width_sp: measure_ideal,
            rod_min_width_sp: measure_rod,
            columns: cols_out,
        });
    }

    let fill_ratio = total_resolved_music_width / eval.available_music_width_sp;

    ResolvedSystemLayout {
        system_index,
        page_index: 0,
        y_top_sp: 0.0,
        indent_sp: eval.indent_sp,
        preamble_width_sp: eval.preamble_width_sp,
        courtesy_end_width_sp: eval.courtesy_end_width_sp,
        available_music_width_sp: eval.available_music_width_sp,
        resolved_music_width_sp: total_resolved_music_width,
        ideal_music_width_sp: eval.summary.ideal_width_sp,
        rod_min_music_width_sp: eval.summary.rod_min_width_sp,
        composite_stretch_stiffness: eval.summary.composite_stretch_stiffness,
        composite_compress_stiffness: eval.summary.composite_compress_stiffness,
        equilibrium_force: eval.force,
        fill_ratio,
        demerits: eval.demerits,
        is_justified: eval.is_justified,
        is_overfull: eval.is_overfull,
        last_line_decision: eval.last_line_decision,
        measures: measures_out,
    }
}

fn paginate_systems(
    systems: &mut [ResolvedSystemLayout],
    prepared: &[PreparedMeasure],
    ranges: &[(usize, usize)],
    config: &SystemBreakConfig,
) -> Result<Vec<ResolvedPageLayout>, ScoreSpacingError> {
    let mut pages = Vec::new();
    let mut current_page_index = 0usize;
    let mut page_avail = config.page_vertical_capacity_sp - config.first_page_header_height_sp;
    let mut current_y = config.first_page_header_height_sp;
    let mut used_height = 0.0_f64;
    let mut page_systems = Vec::new();

    for (sys_idx, system) in systems.iter_mut().enumerate() {
        let extra_gap = if page_systems.is_empty() {
            0.0
        } else {
            config.system_vertical_gap_sp
        };
        let needed = used_height + extra_gap + config.system_height_sp;
        if !page_systems.is_empty() && needed > page_avail + 1e-9 {
            let remaining = (page_avail - used_height).max(0.0);
            pages.push(ResolvedPageLayout {
                page_index: current_page_index,
                available_height_sp: page_avail,
                used_height_sp: used_height,
                remaining_height_sp: remaining,
                vertical_fill_ratio: used_height / page_avail,
                system_indices: page_systems,
            });
            current_page_index += 1;
            page_avail = config.page_vertical_capacity_sp;
            current_y = 0.0;
            used_height = 0.0;
            page_systems = Vec::new();
        }

        if !page_systems.is_empty() {
            current_y += config.system_vertical_gap_sp;
            used_height += config.system_vertical_gap_sp;
        }
        system.page_index = current_page_index;
        system.y_top_sp = current_y;
        current_y += config.system_height_sp;
        used_height += config.system_height_sp;
        page_systems.push(sys_idx);

        let (_, end) = ranges[sys_idx];
        let is_force_page_break = end < prepared.len()
            && prepared[end - 1].break_directive == MeasureBreakDirective::ForcePageBreakAfter;
        if is_force_page_break {
            let remaining = (page_avail - used_height).max(0.0);
            pages.push(ResolvedPageLayout {
                page_index: current_page_index,
                available_height_sp: page_avail,
                used_height_sp: used_height,
                remaining_height_sp: remaining,
                vertical_fill_ratio: used_height / page_avail,
                system_indices: page_systems,
            });
            current_page_index += 1;
            page_avail = config.page_vertical_capacity_sp;
            current_y = 0.0;
            used_height = 0.0;
            page_systems = Vec::new();
        }
    }

    if !page_systems.is_empty() {
        let remaining = (page_avail - used_height).max(0.0);
        pages.push(ResolvedPageLayout {
            page_index: current_page_index,
            available_height_sp: page_avail,
            used_height_sp: used_height,
            remaining_height_sp: remaining,
            vertical_fill_ratio: used_height / page_avail,
            system_indices: page_systems,
        });
    }

    Ok(pages)
}

fn build_diagnostics_summary(
    total_measures: usize,
    systems: &[ResolvedSystemLayout],
    pages: &[ResolvedPageLayout],
    total_demerits: f64,
    config: &SystemBreakConfig,
) -> LayoutDiagnosticsSummary {
    let mut diagnostics = Vec::new();
    let mut counts_by_code = BTreeMap::new();
    let mut affected_systems = BTreeSet::new();
    let mut max_stretch_force = 0.0_f64;
    let mut max_compression_force = 0.0_f64;
    let mut overfull_system_count = 0usize;
    let mut has_short_last_system = false;
    let mut fill_sum = 0.0_f64;

    for sys in systems {
        fill_sum += sys.fill_ratio;
        if sys.equilibrium_force > max_stretch_force {
            max_stretch_force = sys.equilibrium_force;
        }
        if sys.equilibrium_force < 0.0 && sys.equilibrium_force.abs() > max_compression_force {
            max_compression_force = sys.equilibrium_force.abs();
        }

        if sys.is_overfull {
            overfull_system_count += 1;
            push_diagnostic(
                &mut diagnostics,
                &mut counts_by_code,
                &mut affected_systems,
                LayoutDiagnosticCode::OverfullSystem,
                Some(sys.system_index),
                Some(sys.page_index),
                sys.rod_min_music_width_sp - sys.available_music_width_sp,
                format!(
                    "第 {} 谱行发生刚性杆件溢出：最小防碰撞宽度 {:.2} 超过可用宽度 {:.2}",
                    sys.system_index + 1,
                    sys.rod_min_music_width_sp,
                    sys.available_music_width_sp
                ),
            );
        }

        if sys.last_line_decision == Some(LastLineDecision::TooShortWarning) {
            has_short_last_system = true;
            push_diagnostic(
                &mut diagnostics,
                &mut counts_by_code,
                &mut affected_systems,
                LayoutDiagnosticCode::ShortLastSystem,
                Some(sys.system_index),
                Some(sys.page_index),
                config.ragged_last_line_threshold - sys.fill_ratio,
                format!(
                    "末行（第 {} 谱行）填充率 {:.1}% 低于过短阈值 {:.1}%，建议微调前序断行以均衡版面",
                    sys.system_index + 1,
                    sys.fill_ratio * 100.0,
                    config.ragged_last_line_threshold * 100.0
                ),
            );
        } else if sys.last_line_decision.is_none()
            && sys.ideal_music_width_sp / sys.available_music_width_sp < 0.55
        {
            push_diagnostic(
                &mut diagnostics,
                &mut counts_by_code,
                &mut affected_systems,
                LayoutDiagnosticCode::UnderfullSystem,
                Some(sys.system_index),
                Some(sys.page_index),
                0.55 - sys.ideal_music_width_sp / sys.available_music_width_sp,
                format!(
                    "第 {} 谱行内容过疏，自然宽度占比仅 {:.1}%",
                    sys.system_index + 1,
                    (sys.ideal_music_width_sp / sys.available_music_width_sp) * 100.0
                ),
            );
        }

        if sys.equilibrium_force < -2.0 {
            push_diagnostic(
                &mut diagnostics,
                &mut counts_by_code,
                &mut affected_systems,
                LayoutDiagnosticCode::HighCompressionStress,
                Some(sys.system_index),
                Some(sys.page_index),
                sys.equilibrium_force.abs(),
                format!(
                    "第 {} 谱行压缩张力偏高（力值 {:.2}）",
                    sys.system_index + 1,
                    sys.equilibrium_force
                ),
            );
        }

        if sys.equilibrium_force > 2.5 {
            push_diagnostic(
                &mut diagnostics,
                &mut counts_by_code,
                &mut affected_systems,
                LayoutDiagnosticCode::HighStretchStress,
                Some(sys.system_index),
                Some(sys.page_index),
                sys.equilibrium_force,
                format!(
                    "第 {} 谱行拉伸张力偏高（力值 {:.2}）",
                    sys.system_index + 1,
                    sys.equilibrium_force
                ),
            );
        }

        let tight_ratio = sys.rod_min_music_width_sp / sys.available_music_width_sp;
        if !sys.is_overfull && tight_ratio > 0.92 {
            push_diagnostic(
                &mut diagnostics,
                &mut counts_by_code,
                &mut affected_systems,
                LayoutDiagnosticCode::TightRodCollisionRisk,
                Some(sys.system_index),
                Some(sys.page_index),
                tight_ratio,
                format!(
                    "第 {} 谱行接近防碰撞下限（杆件占比 {:.1}%）",
                    sys.system_index + 1,
                    tight_ratio * 100.0
                ),
            );
        }
    }

    if pages.len() > 1 {
        if let Some(last_page) = pages.last() {
            if last_page.vertical_fill_ratio < 0.30 {
                push_diagnostic(
                    &mut diagnostics,
                    &mut counts_by_code,
                    &mut affected_systems,
                    LayoutDiagnosticCode::PageVerticalUnderfill,
                    None,
                    Some(last_page.page_index),
                    0.30 - last_page.vertical_fill_ratio,
                    format!(
                        "末页（第 {} 页）垂直谱行填充率仅 {:.1}%，存在孤立尾页风险",
                        last_page.page_index + 1,
                        last_page.vertical_fill_ratio * 100.0
                    ),
                );
            }
        }
    }

    let mean_fill_ratio = if systems.is_empty() {
        0.0
    } else {
        fill_sum / systems.len() as f64
    };

    LayoutDiagnosticsSummary {
        total_measures,
        total_systems: systems.len(),
        total_pages: pages.len(),
        total_demerits,
        mean_fill_ratio,
        max_stretch_force,
        max_compression_force,
        overfull_system_count,
        has_short_last_system,
        counts_by_code,
        affected_systems,
        diagnostics,
    }
}

#[allow(clippy::too_many_arguments)]
fn push_diagnostic(
    diagnostics: &mut Vec<LayoutDiagnostic>,
    counts_by_code: &mut BTreeMap<LayoutDiagnosticCode, usize>,
    affected_systems: &mut BTreeSet<usize>,
    code: LayoutDiagnosticCode,
    system_index: Option<usize>,
    page_index: Option<usize>,
    severity_value: f64,
    message: String,
) {
    *counts_by_code.entry(code).or_insert(0) += 1;
    if let Some(idx) = system_index {
        affected_systems.insert(idx);
    }
    diagnostics.push(LayoutDiagnostic {
        code,
        system_index,
        page_index,
        severity_value,
        message,
    });
}

fn ensure_positive_finite(
    field: &'static str,
    value: f64,
    is_curve: bool,
) -> Result<(), ScoreSpacingError> {
    if !value.is_finite() || value <= 0.0 {
        if is_curve {
            return Err(ScoreSpacingError::InvalidCurveParameter { field, value });
        }
        return Err(ScoreSpacingError::InvalidPageConfig { field, value });
    }
    Ok(())
}

fn ensure_non_negative_rod(field: &'static str, value: f64) -> Result<(), ScoreSpacingError> {
    if !value.is_finite() || value < 0.0 {
        return Err(ScoreSpacingError::InvalidRodDimension { field, value });
    }
    Ok(())
}

fn ensure_positive_stiffness(field: &'static str, value: f64) -> Result<(), ScoreSpacingError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(ScoreSpacingError::InvalidStiffness { field, value });
    }
    Ok(())
}

fn ensure_positive_page(field: &'static str, value: f64) -> Result<(), ScoreSpacingError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(ScoreSpacingError::InvalidPageConfig { field, value });
    }
    Ok(())
}

fn ensure_non_negative_page(field: &'static str, value: f64) -> Result<(), ScoreSpacingError> {
    if !value.is_finite() || value < 0.0 {
        return Err(ScoreSpacingError::InvalidPageConfig { field, value });
    }
    Ok(())
}
