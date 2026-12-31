use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const SCORE_PAGE_TURN_PLANNER_KEY: &str = "score_page_turn_planner_spec_v1";
pub const SCORE_PAGE_TURN_PLANNER_VERSION: u32 = 1;
pub const DEFAULT_MIN_SAFE_TURN_MS: u32 = 1500;
pub const DEFAULT_PREFERRED_TURN_MS: u32 = 2500;
pub const DEFAULT_MIN_MEASURES_PER_PAGE: u16 = 4;
pub const DEFAULT_TARGET_MEASURES_PER_PAGE: u16 = 16;
pub const DEFAULT_MAX_MEASURES_PER_PAGE: u16 = 28;
pub const DEFAULT_MIN_DENSITY_PER_PAGE: u32 = 16;
pub const DEFAULT_TARGET_DENSITY_PER_PAGE: u32 = 120;
pub const DEFAULT_MAX_DENSITY_PER_PAGE: u32 = 280;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandEngagement {
    BothFree,
    LeftOnlyFree,
    RightOnlyFree,
    BothBusy,
}

impl HandEngagement {
    pub fn turn_penalty(self, busy_weight: u32) -> u64 {
        let base = u64::from(busy_weight);
        match self {
            Self::BothFree => 0,
            Self::LeftOnlyFree => base / 4,
            Self::RightOnlyFree => base / 2,
            Self::BothBusy => base.saturating_mul(3),
        }
    }

    pub fn available_turn_factor_permille(self) -> u32 {
        match self {
            Self::BothFree => 1000,
            Self::LeftOnlyFree => 850,
            Self::RightOnlyFree => 700,
            Self::BothBusy => 250,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageSide {
    LeftVerso,
    RightRecto,
}

impl PageSide {
    pub fn from_page_number(page_number: u16) -> Self {
        if page_number.is_multiple_of(2) {
            Self::LeftVerso
        } else {
            Self::RightRecto
        }
    }

    pub fn is_physical_turn_boundary(self) -> bool {
        matches!(self, Self::RightRecto)
    }

    pub fn code(self) -> u8 {
        match self {
            Self::LeftVerso => 0,
            Self::RightRecto => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnSafetyStatus {
    SafeRest,
    SafeSingleHandFree,
    MarginalWindow,
    UnsafeBusyTurn,
}

impl TurnSafetyStatus {
    pub fn is_safe(self) -> bool {
        matches!(self, Self::SafeRest | Self::SafeSingleHandFree)
    }

    pub fn code(self) -> u8 {
        match self {
            Self::SafeRest => 0,
            Self::SafeSingleHandFree => 1,
            Self::MarginalWindow => 2,
            Self::UnsafeBusyTurn => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpreadSymmetryMode {
    EnforceOpenSpreadTurns,
    AllowSinglePageTurn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScorePageTurnError {
    EmptyMeasureSequence,
    InvalidMeasureNumber {
        index: usize,
        measure_number: u32,
    },
    NonContiguousMeasureNumber {
        expected: u32,
        actual: u32,
    },
    InvalidTempoBpm {
        measure_number: u32,
        tempo_bpm: u16,
    },
    InvalidTimeSignature {
        measure_number: u32,
        beats_per_bar: u8,
        beat_unit: u8,
    },
    InvalidPermilleValue {
        measure_number: u32,
        field: &'static str,
        value: u16,
    },
    InvalidPageCapacity {
        min_measures: u16,
        target_measures: u16,
        max_measures: u16,
    },
    InvalidDensityCapacity {
        min_density: u32,
        target_density: u32,
        max_density: u32,
    },
    InvalidTurnThreshold {
        min_safe_turn_ms: u32,
        preferred_turn_ms: u32,
    },
    InvalidMarginUm {
        field: &'static str,
        value_um: i32,
    },
    AsymmetricSpreadMargins {
        left_inner_um: i32,
        right_inner_um: i32,
    },
    AsymmetricOuterMargins {
        left_outer_um: i32,
        right_outer_um: i32,
    },
    NoFeasiblePagination {
        measure_count: usize,
    },
    PageTurnParityViolation {
        page_number: u16,
    },
    UnsafePageTurnWindow {
        after_measure: u32,
        available_ms: u32,
        required_ms: u32,
    },
    DuplicateSpreadPage {
        page_number: u16,
    },
    PageNumberOverflow,
}

impl fmt::Display for ScorePageTurnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMeasureSequence => write!(f, "乐谱小节序列为空，无法规划翻页点"),
            Self::InvalidMeasureNumber {
                index,
                measure_number,
            } => write!(
                f,
                "第 {index} 个小节编号无效：{measure_number}（必须大于 0）"
            ),
            Self::NonContiguousMeasureNumber { expected, actual } => {
                write!(f, "小节编号不连续：期望 {expected}，实际 {actual}")
            }
            Self::InvalidTempoBpm {
                measure_number,
                tempo_bpm,
            } => write!(
                f,
                "第 {measure_number} 小节速度值无效：{tempo_bpm} BPM（允许范围 20..=320）"
            ),
            Self::InvalidTimeSignature {
                measure_number,
                beats_per_bar,
                beat_unit,
            } => write!(
                f,
                "第 {measure_number} 小节拍号无效：{beats_per_bar}/{beat_unit}"
            ),
            Self::InvalidPermilleValue {
                measure_number,
                field,
                value,
            } => write!(
                f,
                "第 {measure_number} 小节字段 {field} 千分比超出范围：{value}（允许范围 0..=1000）"
            ),
            Self::InvalidPageCapacity {
                min_measures,
                target_measures,
                max_measures,
            } => write!(
                f,
                "单页小节容量配置无效：最小 {min_measures} / 目标 {target_measures} / 最大 {max_measures}"
            ),
            Self::InvalidDensityCapacity {
                min_density,
                target_density,
                max_density,
            } => write!(
                f,
                "单页密度容量配置无效：最小 {min_density} / 目标 {target_density} / 最大 {max_density}"
            ),
            Self::InvalidTurnThreshold {
                min_safe_turn_ms,
                preferred_turn_ms,
            } => write!(
                f,
                "翻页时间阈值无效：最小安全阈值 {min_safe_turn_ms} ms，建议阈值 {preferred_turn_ms} ms"
            ),
            Self::InvalidMarginUm { field, value_um } => {
                write!(f, "页边距字段 {field} 无效：{value_um} 微米（必须非负）")
            }
            Self::AsymmetricSpreadMargins {
                left_inner_um,
                right_inner_um,
            } => write!(
                f,
                "双页跨页内侧装订边距不对称：左页 {left_inner_um} 微米，右页 {right_inner_um} 微米"
            ),
            Self::AsymmetricOuterMargins {
                left_outer_um,
                right_outer_um,
            } => write!(
                f,
                "双页跨页外侧边距不对称：左页 {left_outer_um} 微米，右页 {right_outer_um} 微米"
            ),
            Self::NoFeasiblePagination { measure_count } => {
                write!(
                    f,
                    "在当前分页容量与安全翻页约束下，{measure_count} 小节不存在可行翻页方案"
                )
            }
            Self::PageTurnParityViolation { page_number } => {
                write!(f, "第 {page_number} 页为偶数左页，违反强制跨页翻页奇偶校验")
            }
            Self::UnsafePageTurnWindow {
                after_measure,
                available_ms,
                required_ms,
            } => write!(
                f,
                "第 {after_measure} 小节后翻页时间不足：可用 {available_ms} ms，要求至少 {required_ms} ms"
            ),
            Self::DuplicateSpreadPage { page_number } => {
                write!(f, "跨页校验检测到重复页码：第 {page_number} 页")
            }
            Self::PageNumberOverflow => write!(f, "页码超出 16 位无符号整数上限"),
        }
    }
}

impl Error for ScorePageTurnError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScorePageMarginsSpec {
    pub top_um: i32,
    pub bottom_um: i32,
    pub outer_um: i32,
    pub inner_gutter_um: i32,
    pub right_outer_override_um: Option<i32>,
    pub right_inner_override_um: Option<i32>,
}

impl ScorePageMarginsSpec {
    pub fn symmetric_mm(top_mm: u16, bottom_mm: u16, outer_mm: u16, inner_gutter_mm: u16) -> Self {
        Self {
            top_um: i32::from(top_mm) * 1000,
            bottom_um: i32::from(bottom_mm) * 1000,
            outer_um: i32::from(outer_mm) * 1000,
            inner_gutter_um: i32::from(inner_gutter_mm) * 1000,
            right_outer_override_um: None,
            right_inner_override_um: None,
        }
    }

    pub fn validate(&self) -> Result<(), ScorePageTurnError> {
        if self.top_um < 0 {
            return Err(ScorePageTurnError::InvalidMarginUm {
                field: "上边距",
                value_um: self.top_um,
            });
        }
        if self.bottom_um < 0 {
            return Err(ScorePageTurnError::InvalidMarginUm {
                field: "下边距",
                value_um: self.bottom_um,
            });
        }
        if self.outer_um < 0 {
            return Err(ScorePageTurnError::InvalidMarginUm {
                field: "外侧边距",
                value_um: self.outer_um,
            });
        }
        if self.inner_gutter_um < 0 {
            return Err(ScorePageTurnError::InvalidMarginUm {
                field: "内侧装订边距",
                value_um: self.inner_gutter_um,
            });
        }
        if let Some(right_outer) = self.right_outer_override_um {
            if right_outer < 0 {
                return Err(ScorePageTurnError::InvalidMarginUm {
                    field: "右页外侧边距",
                    value_um: right_outer,
                });
            }
            if right_outer != self.outer_um {
                return Err(ScorePageTurnError::AsymmetricOuterMargins {
                    left_outer_um: self.outer_um,
                    right_outer_um: right_outer,
                });
            }
        }
        if let Some(right_inner) = self.right_inner_override_um {
            if right_inner < 0 {
                return Err(ScorePageTurnError::InvalidMarginUm {
                    field: "右页内侧装订边距",
                    value_um: right_inner,
                });
            }
            if right_inner != self.inner_gutter_um {
                return Err(ScorePageTurnError::AsymmetricSpreadMargins {
                    left_inner_um: self.inner_gutter_um,
                    right_inner_um: right_inner,
                });
            }
        }
        Ok(())
    }

    pub fn resolve_for_side(&self, side: PageSide) -> ResolvedPageMargins {
        let outer = match side {
            PageSide::LeftVerso => self.outer_um,
            PageSide::RightRecto => self.right_outer_override_um.unwrap_or(self.outer_um),
        };
        let inner = match side {
            PageSide::LeftVerso => self.inner_gutter_um,
            PageSide::RightRecto => self.right_inner_override_um.unwrap_or(self.inner_gutter_um),
        };
        match side {
            PageSide::LeftVerso => ResolvedPageMargins {
                top_um: self.top_um,
                bottom_um: self.bottom_um,
                left_um: outer,
                right_um: inner,
                outer_um: outer,
                inner_gutter_um: inner,
            },
            PageSide::RightRecto => ResolvedPageMargins {
                top_um: self.top_um,
                bottom_um: self.bottom_um,
                left_um: inner,
                right_um: outer,
                outer_um: outer,
                inner_gutter_um: inner,
            },
        }
    }
}

impl Default for ScorePageMarginsSpec {
    fn default() -> Self {
        Self::symmetric_mm(15, 15, 14, 20)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedPageMargins {
    pub top_um: i32,
    pub bottom_um: i32,
    pub left_um: i32,
    pub right_um: i32,
    pub outer_um: i32,
    pub inner_gutter_um: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeasureTurnMetric {
    pub measure_number: u32,
    pub note_density: u16,
    pub trailing_rest_permille: u16,
    pub leading_rest_permille: u16,
    pub left_hand_busy_permille: u16,
    pub right_hand_busy_permille: u16,
    pub tempo_bpm: u16,
    pub beats_per_bar: u8,
    pub beat_unit: u8,
    pub is_section_end: bool,
    pub is_forced_page_break: bool,
}

impl MeasureTurnMetric {
    pub fn duration_ms(&self) -> u32 {
        let numerator = u64::from(self.beats_per_bar) * 4 * 60_000;
        let denominator = u64::from(self.tempo_bpm) * u64::from(self.beat_unit);
        if denominator == 0 {
            return 0;
        }
        let ms = numerator / denominator;
        u32::try_from(ms).unwrap_or(u32::MAX)
    }

    pub fn hand_engagement(&self) -> HandEngagement {
        let left_busy = self.left_hand_busy_permille > 350;
        let right_busy = self.right_hand_busy_permille > 350;
        match (left_busy, right_busy) {
            (false, false) => HandEngagement::BothFree,
            (false, true) => HandEngagement::LeftOnlyFree,
            (true, false) => HandEngagement::RightOnlyFree,
            (true, true) => HandEngagement::BothBusy,
        }
    }

    pub fn trailing_rest_ms(&self) -> u32 {
        let ms = u64::from(self.duration_ms()) * u64::from(self.trailing_rest_permille) / 1000;
        u32::try_from(ms).unwrap_or(u32::MAX)
    }

    pub fn leading_rest_ms(&self) -> u32 {
        let ms = u64::from(self.duration_ms()) * u64::from(self.leading_rest_permille) / 1000;
        u32::try_from(ms).unwrap_or(u32::MAX)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageTurnPlannerConfig {
    pub min_measures_per_page: u16,
    pub target_measures_per_page: u16,
    pub max_measures_per_page: u16,
    pub min_density_per_page: u32,
    pub target_density_per_page: u32,
    pub max_density_per_page: u32,
    pub min_safe_turn_ms: u32,
    pub preferred_turn_ms: u32,
    pub rest_bonus_weight: u32,
    pub busy_hand_penalty_weight: u32,
    pub unsafe_turn_penalty_weight: u64,
    pub section_end_bonus: u32,
    pub density_deviation_weight: u32,
    pub measure_deviation_weight: u32,
    pub strict_safe_turns: bool,
    pub spread_mode: SpreadSymmetryMode,
    pub margins: ScorePageMarginsSpec,
}

impl Default for PageTurnPlannerConfig {
    fn default() -> Self {
        Self {
            min_measures_per_page: DEFAULT_MIN_MEASURES_PER_PAGE,
            target_measures_per_page: DEFAULT_TARGET_MEASURES_PER_PAGE,
            max_measures_per_page: DEFAULT_MAX_MEASURES_PER_PAGE,
            min_density_per_page: DEFAULT_MIN_DENSITY_PER_PAGE,
            target_density_per_page: DEFAULT_TARGET_DENSITY_PER_PAGE,
            max_density_per_page: DEFAULT_MAX_DENSITY_PER_PAGE,
            min_safe_turn_ms: DEFAULT_MIN_SAFE_TURN_MS,
            preferred_turn_ms: DEFAULT_PREFERRED_TURN_MS,
            rest_bonus_weight: 220,
            busy_hand_penalty_weight: 1800,
            unsafe_turn_penalty_weight: 25_000,
            section_end_bonus: 900,
            density_deviation_weight: 2,
            measure_deviation_weight: 35,
            strict_safe_turns: false,
            spread_mode: SpreadSymmetryMode::EnforceOpenSpreadTurns,
            margins: ScorePageMarginsSpec::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedPage {
    pub page_number: u16,
    pub side: PageSide,
    pub start_measure: u32,
    pub end_measure: u32,
    pub measure_count: u16,
    pub total_density: u32,
    pub requires_physical_turn: bool,
    pub turn_window_ms: u32,
    pub safety_status: TurnSafetyStatus,
    pub turn_cost: u64,
    pub margins: ResolvedPageMargins,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpreadLayoutCheck {
    pub spread_index: u16,
    pub left_page: Option<u16>,
    pub right_page: Option<u16>,
    pub is_symmetric: bool,
    pub left_outer_um: Option<i32>,
    pub right_outer_um: Option<i32>,
    pub left_inner_um: Option<i32>,
    pub right_inner_um: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageTurnPlan {
    pub pages: BTreeMap<u16, PlannedPage>,
    pub turn_points: BTreeMap<u32, u16>,
    pub spread_checks: BTreeMap<u16, SpreadLayoutCheck>,
    pub total_cost: u64,
    pub unsafe_turn_count: usize,
    pub digest_fnv1a64: u64,
    pub digest_hex: String,
}

pub fn is_valid_beat_unit(beat_unit: u8) -> bool {
    matches!(beat_unit, 1 | 2 | 4 | 8 | 16 | 32)
}

pub fn validate_inputs(
    measures: &[MeasureTurnMetric],
    config: &PageTurnPlannerConfig,
) -> Result<(), ScorePageTurnError> {
    if measures.is_empty() {
        return Err(ScorePageTurnError::EmptyMeasureSequence);
    }
    if config.min_measures_per_page == 0
        || config.min_measures_per_page > config.target_measures_per_page
        || config.target_measures_per_page > config.max_measures_per_page
    {
        return Err(ScorePageTurnError::InvalidPageCapacity {
            min_measures: config.min_measures_per_page,
            target_measures: config.target_measures_per_page,
            max_measures: config.max_measures_per_page,
        });
    }
    if config.min_density_per_page > config.target_density_per_page
        || config.target_density_per_page > config.max_density_per_page
        || config.max_density_per_page == 0
    {
        return Err(ScorePageTurnError::InvalidDensityCapacity {
            min_density: config.min_density_per_page,
            target_density: config.target_density_per_page,
            max_density: config.max_density_per_page,
        });
    }
    if config.min_safe_turn_ms == 0 || config.min_safe_turn_ms > config.preferred_turn_ms {
        return Err(ScorePageTurnError::InvalidTurnThreshold {
            min_safe_turn_ms: config.min_safe_turn_ms,
            preferred_turn_ms: config.preferred_turn_ms,
        });
    }
    config.margins.validate()?;

    let mut expected_measure = measures[0].measure_number;
    for (index, item) in measures.iter().enumerate() {
        if item.measure_number == 0 {
            return Err(ScorePageTurnError::InvalidMeasureNumber {
                index,
                measure_number: item.measure_number,
            });
        }
        if item.measure_number != expected_measure {
            return Err(ScorePageTurnError::NonContiguousMeasureNumber {
                expected: expected_measure,
                actual: item.measure_number,
            });
        }
        expected_measure = expected_measure.saturating_add(1);
        if !(20..=320).contains(&item.tempo_bpm) {
            return Err(ScorePageTurnError::InvalidTempoBpm {
                measure_number: item.measure_number,
                tempo_bpm: item.tempo_bpm,
            });
        }
        if item.beats_per_bar == 0 || item.beats_per_bar > 32 || !is_valid_beat_unit(item.beat_unit)
        {
            return Err(ScorePageTurnError::InvalidTimeSignature {
                measure_number: item.measure_number,
                beats_per_bar: item.beats_per_bar,
                beat_unit: item.beat_unit,
            });
        }
        if item.trailing_rest_permille > 1000 {
            return Err(ScorePageTurnError::InvalidPermilleValue {
                measure_number: item.measure_number,
                field: "trailing_rest_permille",
                value: item.trailing_rest_permille,
            });
        }
        if item.leading_rest_permille > 1000 {
            return Err(ScorePageTurnError::InvalidPermilleValue {
                measure_number: item.measure_number,
                field: "leading_rest_permille",
                value: item.leading_rest_permille,
            });
        }
        if item.left_hand_busy_permille > 1000 {
            return Err(ScorePageTurnError::InvalidPermilleValue {
                measure_number: item.measure_number,
                field: "left_hand_busy_permille",
                value: item.left_hand_busy_permille,
            });
        }
        if item.right_hand_busy_permille > 1000 {
            return Err(ScorePageTurnError::InvalidPermilleValue {
                measure_number: item.measure_number,
                field: "right_hand_busy_permille",
                value: item.right_hand_busy_permille,
            });
        }
    }
    Ok(())
}

pub fn compute_turn_window_ms(
    current: &MeasureTurnMetric,
    next: Option<&MeasureTurnMetric>,
) -> u32 {
    let raw_trailing = current.trailing_rest_ms();
    let raw_leading = next.map_or(0, MeasureTurnMetric::leading_rest_ms);
    let combined_rest = raw_trailing.saturating_add(raw_leading);
    let hand_factor = current.hand_engagement().available_turn_factor_permille();
    let scaled_rest = u64::from(combined_rest) * u64::from(hand_factor) / 1000;
    let fallback = match current.hand_engagement() {
        HandEngagement::BothFree => current.duration_ms() / 2,
        HandEngagement::LeftOnlyFree => current.duration_ms() / 3,
        HandEngagement::RightOnlyFree => current.duration_ms() / 4,
        HandEngagement::BothBusy => 0,
    };
    let effective = scaled_rest.max(u64::from(fallback));
    u32::try_from(effective).unwrap_or(u32::MAX)
}

pub fn classify_turn_safety(
    current: &MeasureTurnMetric,
    next: Option<&MeasureTurnMetric>,
    available_ms: u32,
    min_safe_turn_ms: u32,
    preferred_turn_ms: u32,
) -> TurnSafetyStatus {
    if next.is_none() {
        return TurnSafetyStatus::SafeRest;
    }
    let engagement = current.hand_engagement();
    if available_ms >= preferred_turn_ms && matches!(engagement, HandEngagement::BothFree) {
        return TurnSafetyStatus::SafeRest;
    }
    if available_ms >= min_safe_turn_ms
        && matches!(
            engagement,
            HandEngagement::BothFree | HandEngagement::LeftOnlyFree | HandEngagement::RightOnlyFree
        )
    {
        return TurnSafetyStatus::SafeSingleHandFree;
    }
    if available_ms >= min_safe_turn_ms / 2 && !matches!(engagement, HandEngagement::BothBusy) {
        return TurnSafetyStatus::MarginalWindow;
    }
    TurnSafetyStatus::UnsafeBusyTurn
}

pub fn evaluate_boundary_turn_cost(
    current: &MeasureTurnMetric,
    next: Option<&MeasureTurnMetric>,
    requires_physical_turn: bool,
    config: &PageTurnPlannerConfig,
) -> (u32, TurnSafetyStatus, u64) {
    let available_ms = compute_turn_window_ms(current, next);
    let safety = classify_turn_safety(
        current,
        next,
        available_ms,
        config.min_safe_turn_ms,
        config.preferred_turn_ms,
    );
    if next.is_none() {
        return (available_ms, TurnSafetyStatus::SafeRest, 0);
    }
    if !requires_physical_turn {
        let bonus_reduction = if current.is_section_end { 0 } else { 80 };
        return (available_ms, safety, bonus_reduction);
    }
    let hand_penalty = current
        .hand_engagement()
        .turn_penalty(config.busy_hand_penalty_weight);
    let rest_ratio = current.trailing_rest_permille.min(1000);
    let rest_penalty = u64::from(1000 - rest_ratio) * u64::from(config.rest_bonus_weight) / 1000;
    let safety_penalty = match safety {
        TurnSafetyStatus::SafeRest => 0,
        TurnSafetyStatus::SafeSingleHandFree => 120,
        TurnSafetyStatus::MarginalWindow => config.unsafe_turn_penalty_weight / 4,
        TurnSafetyStatus::UnsafeBusyTurn => config.unsafe_turn_penalty_weight,
    };
    let section_penalty = if current.is_section_end {
        0
    } else {
        u64::from(config.section_end_bonus)
    };
    let total = hand_penalty
        .saturating_add(rest_penalty)
        .saturating_add(safety_penalty)
        .saturating_add(section_penalty);
    (available_ms, safety, total)
}

fn page_layout_cost(
    measure_count: u16,
    total_density: u32,
    is_last_page: bool,
    config: &PageTurnPlannerConfig,
) -> u64 {
    let count_diff = i64::from(measure_count) - i64::from(config.target_measures_per_page);
    let density_diff = i64::from(total_density) - i64::from(config.target_density_per_page);
    let count_penalty = count_diff
        .unsigned_abs()
        .saturating_mul(count_diff.unsigned_abs())
        .saturating_mul(u64::from(config.measure_deviation_weight));
    let density_penalty = (density_diff.unsigned_abs() / 4)
        .saturating_mul(density_diff.unsigned_abs() / 4)
        .saturating_mul(u64::from(config.density_deviation_weight));
    let base = count_penalty.saturating_add(density_penalty);
    if is_last_page { base / 3 } else { base }
}

pub fn validate_spread_symmetry(
    pages: &BTreeMap<u16, PlannedPage>,
    margins: &ScorePageMarginsSpec,
) -> Result<BTreeMap<u16, SpreadLayoutCheck>, ScorePageTurnError> {
    margins.validate()?;
    let mut spreads: BTreeMap<u16, (Option<u16>, Option<u16>)> = BTreeMap::new();
    for (&page_number, page) in pages {
        if page.side != PageSide::from_page_number(page_number) {
            return Err(ScorePageTurnError::PageTurnParityViolation { page_number });
        }
        let spread_index = page_number / 2;
        let entry = spreads.entry(spread_index).or_insert((None, None));
        match page.side {
            PageSide::LeftVerso => {
                if entry.0.is_some() {
                    return Err(ScorePageTurnError::DuplicateSpreadPage { page_number });
                }
                entry.0 = Some(page_number);
            }
            PageSide::RightRecto => {
                if entry.1.is_some() {
                    return Err(ScorePageTurnError::DuplicateSpreadPage { page_number });
                }
                entry.1 = Some(page_number);
            }
        }
    }

    let mut checks = BTreeMap::new();
    for (spread_index, (left_page, right_page)) in spreads {
        let left_margins = left_page.and_then(|num| pages.get(&num)).map(|p| p.margins);
        let right_margins = right_page
            .and_then(|num| pages.get(&num))
            .map(|p| p.margins);
        let is_symmetric = match (left_margins, right_margins) {
            (Some(l), Some(r)) => {
                l.inner_gutter_um == r.inner_gutter_um
                    && l.outer_um == r.outer_um
                    && l.top_um == r.top_um
                    && l.bottom_um == r.bottom_um
            }
            _ => true,
        };
        if !is_symmetric && let (Some(l), Some(r)) = (left_margins, right_margins) {
            if l.inner_gutter_um != r.inner_gutter_um {
                return Err(ScorePageTurnError::AsymmetricSpreadMargins {
                    left_inner_um: l.inner_gutter_um,
                    right_inner_um: r.inner_gutter_um,
                });
            }
            return Err(ScorePageTurnError::AsymmetricOuterMargins {
                left_outer_um: l.outer_um,
                right_outer_um: r.outer_um,
            });
        }
        checks.insert(
            spread_index,
            SpreadLayoutCheck {
                spread_index,
                left_page,
                right_page,
                is_symmetric,
                left_outer_um: left_margins.map(|m| m.outer_um),
                right_outer_um: right_margins.map(|m| m.outer_um),
                left_inner_um: left_margins.map(|m| m.inner_gutter_um),
                right_inner_um: right_margins.map(|m| m.inner_gutter_um),
            },
        );
    }
    Ok(checks)
}

pub fn fnv1a_64_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn compute_plan_digest_fnv1a64(
    pages: &BTreeMap<u16, PlannedPage>,
    turn_points: &BTreeMap<u32, u16>,
    spread_checks: &BTreeMap<u16, SpreadLayoutCheck>,
    total_cost: u64,
) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    hash = fnv1a_64_update(hash, SCORE_PAGE_TURN_PLANNER_KEY.as_bytes());
    hash = fnv1a_64_update(hash, &SCORE_PAGE_TURN_PLANNER_VERSION.to_le_bytes());
    hash = fnv1a_64_update(hash, &total_cost.to_le_bytes());
    for (&page_number, page) in pages {
        hash = fnv1a_64_update(hash, &page_number.to_le_bytes());
        hash = fnv1a_64_update(hash, &[page.side.code()]);
        hash = fnv1a_64_update(hash, &page.start_measure.to_le_bytes());
        hash = fnv1a_64_update(hash, &page.end_measure.to_le_bytes());
        hash = fnv1a_64_update(hash, &page.measure_count.to_le_bytes());
        hash = fnv1a_64_update(hash, &page.total_density.to_le_bytes());
        hash = fnv1a_64_update(hash, &[u8::from(page.requires_physical_turn)]);
        hash = fnv1a_64_update(hash, &page.turn_window_ms.to_le_bytes());
        hash = fnv1a_64_update(hash, &[page.safety_status.code()]);
        hash = fnv1a_64_update(hash, &page.turn_cost.to_le_bytes());
        hash = fnv1a_64_update(hash, &page.margins.outer_um.to_le_bytes());
        hash = fnv1a_64_update(hash, &page.margins.inner_gutter_um.to_le_bytes());
    }
    for (&after_measure, &page_number) in turn_points {
        hash = fnv1a_64_update(hash, &after_measure.to_le_bytes());
        hash = fnv1a_64_update(hash, &page_number.to_le_bytes());
    }
    for (&spread_index, check) in spread_checks {
        hash = fnv1a_64_update(hash, &spread_index.to_le_bytes());
        hash = fnv1a_64_update(hash, &[u8::from(check.is_symmetric)]);
        hash = fnv1a_64_update(hash, &check.left_page.unwrap_or(0).to_le_bytes());
        hash = fnv1a_64_update(hash, &check.right_page.unwrap_or(0).to_le_bytes());
    }
    hash
}

pub fn format_digest_hex(digest: u64) -> String {
    format!("{digest:016x}")
}

#[derive(Clone, Copy)]
struct DpState {
    cost: u64,
    prev_idx: usize,
    prev_parity: usize,
}

pub fn plan_score_page_turns(
    measures: &[MeasureTurnMetric],
    config: &PageTurnPlannerConfig,
) -> Result<PageTurnPlan, ScorePageTurnError> {
    validate_inputs(measures, config)?;

    let n = measures.len();
    let mut prefix_density = Vec::with_capacity(n + 1);
    prefix_density.push(0_u32);
    for m in measures {
        let last = prefix_density[prefix_density.len() - 1];
        prefix_density.push(last.saturating_add(u32::from(m.note_density)));
    }

    let mut dp = vec![[None::<DpState>; 2]; n + 1];
    dp[0][0] = Some(DpState {
        cost: 0,
        prev_idx: 0,
        prev_parity: 0,
    });

    for i in 0..n {
        for parity in 0..2 {
            let Some(current_state) = dp[i][parity] else {
                continue;
            };
            let is_right_recto = parity == 0;
            let next_parity = 1 - parity;
            let max_end = (i + usize::from(config.max_measures_per_page)).min(n);

            for j in (i + 1)..=max_end {
                let count = u16::try_from(j - i).unwrap_or(u16::MAX);
                let is_last_page = j == n;
                if !is_last_page && count < config.min_measures_per_page {
                    continue;
                }
                let total_density = prefix_density[j].saturating_sub(prefix_density[i]);
                if total_density > config.max_density_per_page && count > 1 {
                    break;
                }
                if !is_last_page && total_density < config.min_density_per_page {
                    continue;
                }
                let has_internal_forced_break =
                    (i..(j - 1)).any(|idx| measures[idx].is_forced_page_break);
                if has_internal_forced_break {
                    break;
                }

                let boundary_measure = &measures[j - 1];
                let next_measure = if is_last_page {
                    None
                } else {
                    Some(&measures[j])
                };
                let requires_physical_turn = !is_last_page
                    && match config.spread_mode {
                        SpreadSymmetryMode::EnforceOpenSpreadTurns => is_right_recto,
                        SpreadSymmetryMode::AllowSinglePageTurn => true,
                    };
                let (turn_window_ms, safety, turn_cost) = evaluate_boundary_turn_cost(
                    boundary_measure,
                    next_measure,
                    requires_physical_turn,
                    config,
                );
                if config.strict_safe_turns
                    && requires_physical_turn
                    && !safety.is_safe()
                    && turn_window_ms < config.min_safe_turn_ms
                {
                    continue;
                }

                let layout_cost = page_layout_cost(count, total_density, is_last_page, config);
                let candidate_cost = current_state
                    .cost
                    .saturating_add(layout_cost)
                    .saturating_add(turn_cost);

                let should_replace = match dp[j][next_parity] {
                    None => true,
                    Some(existing) => candidate_cost < existing.cost,
                };
                if should_replace {
                    dp[j][next_parity] = Some(DpState {
                        cost: candidate_cost,
                        prev_idx: i,
                        prev_parity: parity,
                    });
                }

                if boundary_measure.is_forced_page_break {
                    break;
                }
            }
        }
    }

    let best_end_parity = match (dp[n][0], dp[n][1]) {
        (Some(s0), Some(s1)) => {
            if s0.cost <= s1.cost {
                0
            } else {
                1
            }
        }
        (Some(_), None) => 0,
        (None, Some(_)) => 1,
        (None, None) => return Err(ScorePageTurnError::NoFeasiblePagination { measure_count: n }),
    };

    let mut ranges = Vec::new();
    let mut cur_idx = n;
    let mut cur_parity = best_end_parity;
    while cur_idx > 0 {
        let Some(state) = dp[cur_idx][cur_parity] else {
            return Err(ScorePageTurnError::NoFeasiblePagination { measure_count: n });
        };
        ranges.push((state.prev_idx, cur_idx));
        cur_idx = state.prev_idx;
        cur_parity = state.prev_parity;
    }
    ranges.reverse();

    let mut pages = BTreeMap::new();
    let mut turn_points = BTreeMap::new();
    let mut unsafe_turn_count = 0_usize;
    let mut recomputed_total_cost = 0_u64;

    for (page_offset, (start, end)) in ranges.into_iter().enumerate() {
        let page_number =
            u16::try_from(page_offset + 1).map_err(|_| ScorePageTurnError::PageNumberOverflow)?;
        let side = PageSide::from_page_number(page_number);
        let is_last_page = end == n;
        let requires_physical_turn = !is_last_page
            && match config.spread_mode {
                SpreadSymmetryMode::EnforceOpenSpreadTurns => side.is_physical_turn_boundary(),
                SpreadSymmetryMode::AllowSinglePageTurn => true,
            };
        let boundary_measure = &measures[end - 1];
        let next_measure = if is_last_page {
            None
        } else {
            Some(&measures[end])
        };
        let (turn_window_ms, safety_status, turn_cost) = evaluate_boundary_turn_cost(
            boundary_measure,
            next_measure,
            requires_physical_turn,
            config,
        );
        if requires_physical_turn {
            turn_points.insert(boundary_measure.measure_number, page_number);
            if !safety_status.is_safe() {
                unsafe_turn_count += 1;
            }
        }
        let measure_count = u16::try_from(end - start).unwrap_or(u16::MAX);
        let total_density = prefix_density[end].saturating_sub(prefix_density[start]);
        let layout_cost = page_layout_cost(measure_count, total_density, is_last_page, config);
        recomputed_total_cost = recomputed_total_cost
            .saturating_add(layout_cost)
            .saturating_add(turn_cost);

        pages.insert(
            page_number,
            PlannedPage {
                page_number,
                side,
                start_measure: measures[start].measure_number,
                end_measure: boundary_measure.measure_number,
                measure_count,
                total_density,
                requires_physical_turn,
                turn_window_ms,
                safety_status,
                turn_cost,
                margins: config.margins.resolve_for_side(side),
            },
        );
    }

    let spread_checks = validate_spread_symmetry(&pages, &config.margins)?;
    let digest_fnv1a64 =
        compute_plan_digest_fnv1a64(&pages, &turn_points, &spread_checks, recomputed_total_cost);
    let digest_hex = format_digest_hex(digest_fnv1a64);

    Ok(PageTurnPlan {
        pages,
        turn_points,
        spread_checks,
        total_cost: recomputed_total_cost,
        unsafe_turn_count,
        digest_fnv1a64,
        digest_hex,
    })
}

#[cfg(test)]
mod tests;
