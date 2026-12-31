use std::fmt;

const MIN_PAPER_SIZE_MM: f64 = 100.0;
const MAX_PAPER_SIZE_MM: f64 = 1000.0;
const MIN_MARGIN_MM: f64 = 5.0;
const MAX_MARGIN_RATIO: f64 = 0.45;
const MIN_PRINTABLE_SPAN_MM: f64 = 40.0;
const MIN_STAFF_HEIGHT_MM: f64 = 3.0;
const MAX_STAFF_HEIGHT_MM: f64 = 16.0;
const MIN_STAFF_GAP_MM: f64 = 2.0;
const MAX_STAFF_GAP_MM: f64 = 40.0;
const MIN_SYSTEM_GAP_MM: f64 = 4.0;
const MAX_SYSTEM_GAP_MM: f64 = 80.0;
const MIN_BASE_MEASURE_WIDTH_MM: f64 = 8.0;
const MAX_BASE_MEASURE_WIDTH_MM: f64 = 120.0;
const MIN_ELASTIC_WEIGHT: f64 = 0.5;
const MAX_ELASTIC_WEIGHT: f64 = 4.0;
const MIN_MULTI_REST_THRESHOLD: usize = 2;
const MAX_MULTI_REST_SPAN: usize = 64;
const MIN_SYSTEM_FILL_RATIO: f64 = 0.55;
const MAX_SYSTEM_FILL_RATIO: f64 = 1.0;
const MAX_STAVES_PER_SYSTEM: usize = 48;
const MAX_MEASURES_PER_SCORE: usize = 10_000;
const NOTE_EVENT_WIDTH_MM: f64 = 2.4;
const ACCIDENTAL_WIDTH_MM: f64 = 1.8;
const SIGNATURE_WIDTH_MM: f64 = 4.5;
const LYRIC_SYLLABLE_WIDTH_MM: f64 = 2.6;
const MULTI_REST_BASE_WIDTH_MM: f64 = 18.0;
const MULTI_REST_PER_BAR_MM: f64 = 2.2;
const STRETCH_WARNING_THRESHOLD: f64 = 1.65;

#[derive(Debug, Clone, PartialEq)]
pub enum PageBreakSpecError {
    InvalidPaperSize {
        width_mm: f64,
        height_mm: f64,
    },
    InvalidMargin {
        side: &'static str,
        value_mm: f64,
    },
    InsufficientPrintableArea {
        width_mm: f64,
        height_mm: f64,
    },
    InvalidStaffSpacing {
        field: &'static str,
        value_mm: f64,
    },
    InvalidSpacingBounds {
        label: &'static str,
        min_mm: f64,
        max_mm: f64,
    },
    InvalidStavesPerSystem {
        count: usize,
    },
    EmptyMeasureSequence,
    TooManyMeasures {
        count: usize,
    },
    InvalidMeasureNumber {
        measure_number: usize,
    },
    DuplicateMeasureNumber {
        measure_number: usize,
    },
    MeasureNumberOutOfOrder {
        previous: usize,
        current: usize,
    },
    InvalidElasticWeight {
        measure_number: usize,
        weight: f64,
    },
    InvalidBaseWidth {
        width_mm: f64,
    },
    InvalidMultiRestPolicy {
        min_bars: usize,
        max_bars: usize,
    },
    InvalidSystemFillRatio {
        ratio: f64,
    },
    InvalidBreakLockTarget {
        measure_number: usize,
    },
    ConflictingBreakLock {
        measure_number: usize,
    },
    SystemOverflow {
        measure_number: usize,
        required_mm: f64,
        available_mm: f64,
    },
}

impl fmt::Display for PageBreakSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPaperSize {
                width_mm,
                height_mm,
            } => {
                write!(
                    f,
                    "纸张尺寸无效：宽度 {width_mm:.2} 毫米、高度 {height_mm:.2} 毫米，须在 {MIN_PAPER_SIZE_MM:.0} 至 {MAX_PAPER_SIZE_MM:.0} 毫米之间"
                )
            }
            Self::InvalidMargin { side, value_mm } => {
                write!(
                    f,
                    "页边距（{side}）无效：{value_mm:.2} 毫米，须为有限数值且不小于 {MIN_MARGIN_MM:.0} 毫米"
                )
            }
            Self::InsufficientPrintableArea {
                width_mm,
                height_mm,
            } => {
                write!(
                    f,
                    "可排印版心过小：宽度 {width_mm:.2} 毫米、高度 {height_mm:.2} 毫米，须均不小于 {MIN_PRINTABLE_SPAN_MM:.0} 毫米"
                )
            }
            Self::InvalidStaffSpacing { field, value_mm } => {
                write!(f, "谱距参数（{field}）无效：{value_mm:.2} 毫米")
            }
            Self::InvalidSpacingBounds {
                label,
                min_mm,
                max_mm,
            } => {
                write!(
                    f,
                    "{label}区间无效：下限 {min_mm:.2} 毫米不得大于上限 {max_mm:.2} 毫米"
                )
            }
            Self::InvalidStavesPerSystem { count } => {
                write!(
                    f,
                    "单谱行谱表数量无效：{count}，须在 1 至 {MAX_STAVES_PER_SYSTEM} 之间"
                )
            }
            Self::EmptyMeasureSequence => {
                write!(f, "小节序列为空，无法计算自动分页与谱行换行")
            }
            Self::TooManyMeasures { count } => {
                write!(
                    f,
                    "小节数量超出上限：{count}，最多支持 {MAX_MEASURES_PER_SCORE} 小节"
                )
            }
            Self::InvalidMeasureNumber { measure_number } => {
                write!(f, "小节号无效：{measure_number}，须从 1 开始编号")
            }
            Self::DuplicateMeasureNumber { measure_number } => {
                write!(f, "检测到重复的小节号：{measure_number}")
            }
            Self::MeasureNumberOutOfOrder { previous, current } => {
                write!(
                    f,
                    "小节号未按升序排列：前一小节 {previous}，当前小节 {current}"
                )
            }
            Self::InvalidElasticWeight {
                measure_number,
                weight,
            } => {
                write!(
                    f,
                    "第 {measure_number} 小节的弹性权重无效：{weight:.3}，须在 {MIN_ELASTIC_WEIGHT:.1} 至 {MAX_ELASTIC_WEIGHT:.1} 之间"
                )
            }
            Self::InvalidBaseWidth { width_mm } => {
                write!(
                    f,
                    "基准小节宽度无效：{width_mm:.2} 毫米，须在 {MIN_BASE_MEASURE_WIDTH_MM:.0} 至 {MAX_BASE_MEASURE_WIDTH_MM:.0} 毫米之间"
                )
            }
            Self::InvalidMultiRestPolicy { min_bars, max_bars } => {
                write!(
                    f,
                    "多小节休止合并规则无效：最少 {min_bars} 小节、最多 {max_bars} 小节，须满足 {MIN_MULTI_REST_THRESHOLD} <= 最少 <= 最多 <= {MAX_MULTI_REST_SPAN}"
                )
            }
            Self::InvalidSystemFillRatio { ratio } => {
                write!(
                    f,
                    "谱行最小填充比例无效：{ratio:.3}，须在 {MIN_SYSTEM_FILL_RATIO:.2} 至 {MAX_SYSTEM_FILL_RATIO:.2} 之间"
                )
            }
            Self::InvalidBreakLockTarget { measure_number } => {
                write!(f, "手动断行锁指向不存在的小节号：{measure_number}")
            }
            Self::ConflictingBreakLock { measure_number } => {
                write!(f, "第 {measure_number} 小节存在相互冲突的手动断行锁")
            }
            Self::SystemOverflow {
                measure_number,
                required_mm,
                available_mm,
            } => {
                write!(
                    f,
                    "第 {measure_number} 小节所需宽度 {required_mm:.2} 毫米超出谱行可用宽度 {available_mm:.2} 毫米"
                )
            }
        }
    }
}

impl std::error::Error for PageBreakSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakLockKind {
    None,
    ForceSystemBreak,
    ForcePageBreak,
    PreventBreakAfter,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageGeometrySpec {
    pub paper_width_mm: f64,
    pub paper_height_mm: f64,
    pub margin_top_mm: f64,
    pub margin_bottom_mm: f64,
    pub margin_inner_mm: f64,
    pub margin_outer_mm: f64,
    pub header_clearance_mm: f64,
    pub footer_clearance_mm: f64,
    pub staff_height_mm: f64,
    pub min_staff_gap_mm: f64,
    pub max_staff_gap_mm: f64,
    pub min_system_gap_mm: f64,
    pub max_system_gap_mm: f64,
    pub staves_per_system: usize,
}

impl PageGeometrySpec {
    pub fn a4_portrait_default() -> Self {
        Self {
            paper_width_mm: 210.0,
            paper_height_mm: 297.0,
            margin_top_mm: 16.0,
            margin_bottom_mm: 16.0,
            margin_inner_mm: 18.0,
            margin_outer_mm: 14.0,
            header_clearance_mm: 8.0,
            footer_clearance_mm: 8.0,
            staff_height_mm: 7.0,
            min_staff_gap_mm: 6.0,
            max_staff_gap_mm: 14.0,
            min_system_gap_mm: 10.0,
            max_system_gap_mm: 26.0,
            staves_per_system: 2,
        }
    }

    pub fn printable_width_mm(&self) -> f64 {
        self.paper_width_mm - self.margin_inner_mm - self.margin_outer_mm
    }

    pub fn printable_height_mm(&self) -> f64 {
        self.paper_height_mm
            - self.margin_top_mm
            - self.margin_bottom_mm
            - self.header_clearance_mm
            - self.footer_clearance_mm
    }

    pub fn system_height_mm(&self) -> f64 {
        let gaps = self.staves_per_system.saturating_sub(1) as f64;
        self.staves_per_system as f64 * self.staff_height_mm + gaps * self.min_staff_gap_mm
    }

    pub fn max_systems_per_page(&self) -> usize {
        let printable_h = self.printable_height_mm();
        let sys_h = self.system_height_mm();
        if printable_h < sys_h {
            return 0;
        }
        let step = sys_h + self.min_system_gap_mm;
        if step <= 0.0 || !step.is_finite() {
            return 0;
        }
        1 + ((printable_h - sys_h) / step).floor() as usize
    }

    pub fn validate(&self) -> Result<(), PageBreakSpecError> {
        if !self.paper_width_mm.is_finite()
            || !self.paper_height_mm.is_finite()
            || !(MIN_PAPER_SIZE_MM..=MAX_PAPER_SIZE_MM).contains(&self.paper_width_mm)
            || !(MIN_PAPER_SIZE_MM..=MAX_PAPER_SIZE_MM).contains(&self.paper_height_mm)
        {
            return Err(PageBreakSpecError::InvalidPaperSize {
                width_mm: self.paper_width_mm,
                height_mm: self.paper_height_mm,
            });
        }

        let horizontal_cap = self.paper_width_mm * MAX_MARGIN_RATIO;
        let vertical_cap = self.paper_height_mm * MAX_MARGIN_RATIO;

        validate_margin("上边距", self.margin_top_mm, vertical_cap)?;
        validate_margin("下边距", self.margin_bottom_mm, vertical_cap)?;
        validate_margin("内侧边距", self.margin_inner_mm, horizontal_cap)?;
        validate_margin("外侧边距", self.margin_outer_mm, horizontal_cap)?;

        if !self.header_clearance_mm.is_finite() || self.header_clearance_mm < 0.0 {
            return Err(PageBreakSpecError::InvalidMargin {
                side: "页眉留白",
                value_mm: self.header_clearance_mm,
            });
        }
        if !self.footer_clearance_mm.is_finite() || self.footer_clearance_mm < 0.0 {
            return Err(PageBreakSpecError::InvalidMargin {
                side: "页脚留白",
                value_mm: self.footer_clearance_mm,
            });
        }

        let printable_w = self.printable_width_mm();
        let printable_h = self.printable_height_mm();
        if !printable_w.is_finite()
            || !printable_h.is_finite()
            || printable_w < MIN_PRINTABLE_SPAN_MM
            || printable_h < MIN_PRINTABLE_SPAN_MM
        {
            return Err(PageBreakSpecError::InsufficientPrintableArea {
                width_mm: printable_w,
                height_mm: printable_h,
            });
        }

        if !self.staff_height_mm.is_finite()
            || !(MIN_STAFF_HEIGHT_MM..=MAX_STAFF_HEIGHT_MM).contains(&self.staff_height_mm)
        {
            return Err(PageBreakSpecError::InvalidStaffSpacing {
                field: "五线谱高度",
                value_mm: self.staff_height_mm,
            });
        }
        if !self.min_staff_gap_mm.is_finite()
            || !self.max_staff_gap_mm.is_finite()
            || !(MIN_STAFF_GAP_MM..=MAX_STAFF_GAP_MM).contains(&self.min_staff_gap_mm)
            || !(MIN_STAFF_GAP_MM..=MAX_STAFF_GAP_MM).contains(&self.max_staff_gap_mm)
        {
            return Err(PageBreakSpecError::InvalidStaffSpacing {
                field: "谱表间距",
                value_mm: self.min_staff_gap_mm,
            });
        }
        if self.min_staff_gap_mm > self.max_staff_gap_mm {
            return Err(PageBreakSpecError::InvalidSpacingBounds {
                label: "谱表间距",
                min_mm: self.min_staff_gap_mm,
                max_mm: self.max_staff_gap_mm,
            });
        }
        if !self.min_system_gap_mm.is_finite()
            || !self.max_system_gap_mm.is_finite()
            || !(MIN_SYSTEM_GAP_MM..=MAX_SYSTEM_GAP_MM).contains(&self.min_system_gap_mm)
            || !(MIN_SYSTEM_GAP_MM..=MAX_SYSTEM_GAP_MM).contains(&self.max_system_gap_mm)
        {
            return Err(PageBreakSpecError::InvalidStaffSpacing {
                field: "谱行间距",
                value_mm: self.min_system_gap_mm,
            });
        }
        if self.min_system_gap_mm > self.max_system_gap_mm {
            return Err(PageBreakSpecError::InvalidSpacingBounds {
                label: "谱行间距",
                min_mm: self.min_system_gap_mm,
                max_mm: self.max_system_gap_mm,
            });
        }
        if self.staves_per_system == 0 || self.staves_per_system > MAX_STAVES_PER_SYSTEM {
            return Err(PageBreakSpecError::InvalidStavesPerSystem {
                count: self.staves_per_system,
            });
        }
        if self.max_systems_per_page() == 0 {
            return Err(PageBreakSpecError::InsufficientPrintableArea {
                width_mm: printable_w,
                height_mm: printable_h,
            });
        }

        Ok(())
    }
}

fn validate_margin(
    side: &'static str,
    value_mm: f64,
    max_mm: f64,
) -> Result<(), PageBreakSpecError> {
    if !value_mm.is_finite() || value_mm < MIN_MARGIN_MM || value_mm > max_mm {
        return Err(PageBreakSpecError::InvalidMargin { side, value_mm });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultiRestPolicy {
    pub enabled: bool,
    pub min_consecutive_bars: usize,
    pub max_bars_per_block: usize,
    pub split_on_rehearsal_mark: bool,
    pub split_on_signature_change: bool,
    pub split_on_double_bar: bool,
    pub split_on_tempo_change: bool,
}

impl MultiRestPolicy {
    pub fn orchestral_default() -> Self {
        Self {
            enabled: true,
            min_consecutive_bars: 2,
            max_bars_per_block: 16,
            split_on_rehearsal_mark: true,
            split_on_signature_change: true,
            split_on_double_bar: true,
            split_on_tempo_change: true,
        }
    }

    pub fn validate(&self) -> Result<(), PageBreakSpecError> {
        if self.enabled
            && (self.min_consecutive_bars < MIN_MULTI_REST_THRESHOLD
                || self.max_bars_per_block < self.min_consecutive_bars
                || self.max_bars_per_block > MAX_MULTI_REST_SPAN)
        {
            return Err(PageBreakSpecError::InvalidMultiRestPolicy {
                min_bars: self.min_consecutive_bars,
                max_bars: self.max_bars_per_block,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutRuleConfig {
    pub geometry: PageGeometrySpec,
    pub multi_rest: MultiRestPolicy,
    pub base_measure_width_mm: f64,
    pub min_system_fill_ratio: f64,
    pub ragged_last_system: bool,
}

impl LayoutRuleConfig {
    pub fn default_spec() -> Self {
        Self {
            geometry: PageGeometrySpec::a4_portrait_default(),
            multi_rest: MultiRestPolicy::orchestral_default(),
            base_measure_width_mm: 24.0,
            min_system_fill_ratio: 0.72,
            ragged_last_system: true,
        }
    }

    pub fn validate(&self) -> Result<(), PageBreakSpecError> {
        self.geometry.validate()?;
        self.multi_rest.validate()?;
        if !self.base_measure_width_mm.is_finite()
            || !(MIN_BASE_MEASURE_WIDTH_MM..=MAX_BASE_MEASURE_WIDTH_MM)
                .contains(&self.base_measure_width_mm)
        {
            return Err(PageBreakSpecError::InvalidBaseWidth {
                width_mm: self.base_measure_width_mm,
            });
        }
        if !self.min_system_fill_ratio.is_finite()
            || !(MIN_SYSTEM_FILL_RATIO..=MAX_SYSTEM_FILL_RATIO)
                .contains(&self.min_system_fill_ratio)
        {
            return Err(PageBreakSpecError::InvalidSystemFillRatio {
                ratio: self.min_system_fill_ratio,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasureInput {
    pub measure_number: usize,
    pub note_events: usize,
    pub accidental_count: usize,
    pub lyric_syllables: usize,
    pub has_signature_change: bool,
    pub has_rehearsal_mark: bool,
    pub has_double_bar: bool,
    pub has_tempo_change: bool,
    pub is_full_measure_rest: bool,
    pub elastic_weight: f64,
    pub break_lock: BreakLockKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BreakLockOverride {
    pub measure_number: usize,
    pub kind: BreakLockKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LayoutEntry {
    SingleMeasure {
        measure_number: usize,
        ideal_width_mm: f64,
        assigned_width_mm: f64,
        elastic_weight: f64,
        break_lock: BreakLockKind,
    },
    MultiRestBlock {
        start_measure: usize,
        end_measure: usize,
        bar_count: usize,
        ideal_width_mm: f64,
        assigned_width_mm: f64,
    },
}

impl LayoutEntry {
    pub fn ideal_width_mm(&self) -> f64 {
        match self {
            Self::SingleMeasure { ideal_width_mm, .. }
            | Self::MultiRestBlock { ideal_width_mm, .. } => *ideal_width_mm,
        }
    }

    pub fn elastic_weight(&self) -> f64 {
        match self {
            Self::SingleMeasure { elastic_weight, .. } => *elastic_weight,
            Self::MultiRestBlock { .. } => 1.0,
        }
    }

    pub fn first_measure_number(&self) -> usize {
        match self {
            Self::SingleMeasure { measure_number, .. } => *measure_number,
            Self::MultiRestBlock { start_measure, .. } => *start_measure,
        }
    }

    pub fn break_lock(&self) -> BreakLockKind {
        match self {
            Self::SingleMeasure { break_lock, .. } => *break_lock,
            Self::MultiRestBlock { .. } => BreakLockKind::None,
        }
    }

    fn set_assigned_width(&mut self, width_mm: f64) {
        match self {
            Self::SingleMeasure {
                assigned_width_mm, ..
            }
            | Self::MultiRestBlock {
                assigned_width_mm, ..
            } => *assigned_width_mm = width_mm,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemLayout {
    pub page_index: usize,
    pub system_index: usize,
    pub entries: Vec<LayoutEntry>,
    pub used_width_mm: f64,
    pub available_width_mm: f64,
    pub stretch_ratio: f64,
    pub forced_break_after: bool,
    pub forced_page_break_after: bool,
    pub is_ragged: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageLayout {
    pub page_index: usize,
    pub systems: Vec<SystemLayout>,
    pub vertical_gap_mm: f64,
    pub remaining_height_mm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScorePaginationPlan {
    pub pages: Vec<PageLayout>,
    pub total_measures: usize,
    pub total_multi_rest_blocks: usize,
    pub total_systems: usize,
    pub max_stretch_ratio: f64,
    pub warnings: Vec<String>,
}

pub fn compute_measure_ideal_width(
    measure: &MeasureInput,
    base_width_mm: f64,
) -> Result<f64, PageBreakSpecError> {
    if !base_width_mm.is_finite()
        || !(MIN_BASE_MEASURE_WIDTH_MM..=MAX_BASE_MEASURE_WIDTH_MM).contains(&base_width_mm)
    {
        return Err(PageBreakSpecError::InvalidBaseWidth {
            width_mm: base_width_mm,
        });
    }
    if !measure.elastic_weight.is_finite()
        || !(MIN_ELASTIC_WEIGHT..=MAX_ELASTIC_WEIGHT).contains(&measure.elastic_weight)
    {
        return Err(PageBreakSpecError::InvalidElasticWeight {
            measure_number: measure.measure_number,
            weight: measure.elastic_weight,
        });
    }

    let note_extra = measure.note_events as f64 * NOTE_EVENT_WIDTH_MM;
    let accidental_extra = measure.accidental_count as f64 * ACCIDENTAL_WIDTH_MM;
    let lyric_extra = measure.lyric_syllables as f64 * LYRIC_SYLLABLE_WIDTH_MM;
    let signature_extra = if measure.has_signature_change {
        SIGNATURE_WIDTH_MM
    } else {
        0.0
    };
    let raw = base_width_mm + note_extra + accidental_extra + lyric_extra + signature_extra;
    Ok(raw * measure.elastic_weight)
}

pub fn validate_break_locks(
    measures: &[MeasureInput],
    overrides: &[BreakLockOverride],
) -> Result<Vec<BreakLockKind>, PageBreakSpecError> {
    if measures.is_empty() {
        return Err(PageBreakSpecError::EmptyMeasureSequence);
    }
    if measures.len() > MAX_MEASURES_PER_SCORE {
        return Err(PageBreakSpecError::TooManyMeasures {
            count: measures.len(),
        });
    }

    let mut resolved = Vec::with_capacity(measures.len());
    let mut prev_num = 0usize;

    for (idx, m) in measures.iter().enumerate() {
        if m.measure_number == 0 {
            return Err(PageBreakSpecError::InvalidMeasureNumber { measure_number: 0 });
        }
        if idx > 0 {
            if m.measure_number == prev_num {
                return Err(PageBreakSpecError::DuplicateMeasureNumber {
                    measure_number: m.measure_number,
                });
            }
            if m.measure_number < prev_num {
                return Err(PageBreakSpecError::MeasureNumberOutOfOrder {
                    previous: prev_num,
                    current: m.measure_number,
                });
            }
        }
        prev_num = m.measure_number;
        resolved.push(m.break_lock);
    }

    for item in overrides {
        let Some(pos) = measures
            .iter()
            .position(|m| m.measure_number == item.measure_number)
        else {
            return Err(PageBreakSpecError::InvalidBreakLockTarget {
                measure_number: item.measure_number,
            });
        };

        let existing = resolved[pos];
        if existing != BreakLockKind::None
            && existing != item.kind
            && item.kind != BreakLockKind::None
        {
            return Err(PageBreakSpecError::ConflictingBreakLock {
                measure_number: item.measure_number,
            });
        }
        resolved[pos] = item.kind;
    }

    Ok(resolved)
}

pub fn build_layout_entries(
    measures: &[MeasureInput],
    locks: &[BreakLockKind],
    config: &LayoutRuleConfig,
) -> Result<(Vec<LayoutEntry>, usize), PageBreakSpecError> {
    config.validate()?;
    if measures.is_empty() {
        return Err(PageBreakSpecError::EmptyMeasureSequence);
    }

    let mut entries = Vec::new();
    let mut multi_rest_blocks = 0usize;
    let mut i = 0usize;

    while i < measures.len() {
        let current = &measures[i];
        let current_lock = locks.get(i).copied().unwrap_or(BreakLockKind::None);

        if config.multi_rest.enabled
            && current.is_full_measure_rest
            && current_lock == BreakLockKind::None
        {
            let mut run_end = i;
            let mut run_len = 1usize;

            while run_end + 1 < measures.len() && run_len < config.multi_rest.max_bars_per_block {
                let next = &measures[run_end + 1];
                let next_lock = locks
                    .get(run_end + 1)
                    .copied()
                    .unwrap_or(BreakLockKind::None);
                let prev = &measures[run_end];

                if !next.is_full_measure_rest || next_lock != BreakLockKind::None {
                    break;
                }
                if config.multi_rest.split_on_rehearsal_mark && next.has_rehearsal_mark {
                    break;
                }
                if config.multi_rest.split_on_signature_change && next.has_signature_change {
                    break;
                }
                if config.multi_rest.split_on_tempo_change && next.has_tempo_change {
                    break;
                }
                if config.multi_rest.split_on_double_bar && prev.has_double_bar {
                    break;
                }
                if next.measure_number != prev.measure_number.saturating_add(1) {
                    break;
                }

                run_end += 1;
                run_len += 1;
            }

            if run_len >= config.multi_rest.min_consecutive_bars {
                let ideal = MULTI_REST_BASE_WIDTH_MM + run_len as f64 * MULTI_REST_PER_BAR_MM;
                entries.push(LayoutEntry::MultiRestBlock {
                    start_measure: measures[i].measure_number,
                    end_measure: measures[run_end].measure_number,
                    bar_count: run_len,
                    ideal_width_mm: ideal,
                    assigned_width_mm: ideal,
                });
                multi_rest_blocks += 1;
                i = run_end + 1;
                continue;
            }
        }

        let ideal = compute_measure_ideal_width(current, config.base_measure_width_mm)?;
        entries.push(LayoutEntry::SingleMeasure {
            measure_number: current.measure_number,
            ideal_width_mm: ideal,
            assigned_width_mm: ideal,
            elastic_weight: current.elastic_weight,
            break_lock: current_lock,
        });
        i += 1;
    }

    Ok((entries, multi_rest_blocks))
}

fn justify_system(
    entries: &mut [LayoutEntry],
    available_width_mm: f64,
    is_ragged: bool,
) -> (f64, f64) {
    let total_ideal: f64 = entries.iter().map(LayoutEntry::ideal_width_mm).sum();
    if total_ideal <= 0.0 || is_ragged {
        for entry in entries.iter_mut() {
            let w = entry.ideal_width_mm();
            entry.set_assigned_width(w);
        }
        return (total_ideal, 1.0);
    }

    let extra = available_width_mm - total_ideal;
    let total_weight: f64 = entries.iter().map(LayoutEntry::elastic_weight).sum();
    let safe_weight = if total_weight > 0.0 {
        total_weight
    } else {
        entries.len() as f64
    };

    for entry in entries.iter_mut() {
        let share = extra * (entry.elastic_weight() / safe_weight);
        let assigned = (entry.ideal_width_mm() + share).max(0.0);
        entry.set_assigned_width(assigned);
    }

    (available_width_mm, available_width_mm / total_ideal)
}

pub fn plan_score_pagination(
    measures: &[MeasureInput],
    overrides: &[BreakLockOverride],
    config: &LayoutRuleConfig,
) -> Result<ScorePaginationPlan, PageBreakSpecError> {
    config.validate()?;
    let locks = validate_break_locks(measures, overrides)?;
    let (entries, total_multi_rest_blocks) = build_layout_entries(measures, &locks, config)?;

    let available_width = config.geometry.printable_width_mm();
    let max_systems_per_page = config.geometry.max_systems_per_page();
    let sys_height = config.geometry.system_height_mm();
    let printable_height = config.geometry.printable_height_mm();

    let mut pages: Vec<PageLayout> = Vec::new();
    let mut current_page_systems: Vec<SystemLayout> = Vec::new();
    let mut current_entries: Vec<LayoutEntry> = Vec::new();
    let mut current_width = 0.0f64;
    let mut page_index = 0usize;
    let mut system_index = 0usize;
    let mut total_systems = 0usize;
    let mut max_stretch_ratio = 1.0f64;
    let mut warnings: Vec<String> = Vec::new();

    for (idx, entry) in entries.into_iter().enumerate() {
        let ideal = entry.ideal_width_mm();
        if ideal > available_width {
            return Err(PageBreakSpecError::SystemOverflow {
                measure_number: entry.first_measure_number(),
                required_mm: ideal,
                available_mm: available_width,
            });
        }

        let prev_prevented = current_entries
            .last()
            .is_some_and(|e| e.break_lock() == BreakLockKind::PreventBreakAfter);

        let would_overflow = !current_entries.is_empty() && current_width + ideal > available_width;
        if would_overflow && prev_prevented {
            warnings.push(format!(
                "第 {} 小节存在禁止断行锁，但谱行宽度已满，已按版心边界强制换行",
                entry.first_measure_number()
            ));
        }

        if would_overflow {
            let (used, stretch) = justify_system(&mut current_entries, available_width, false);
            if stretch > max_stretch_ratio {
                max_stretch_ratio = stretch;
            }
            if stretch > STRETCH_WARNING_THRESHOLD {
                warnings.push(format!(
                    "第 {} 页第 {} 谱行横向拉伸系数偏高（{stretch:.2}）",
                    page_index + 1,
                    system_index + 1
                ));
            }
            current_page_systems.push(SystemLayout {
                page_index,
                system_index,
                entries: std::mem::take(&mut current_entries),
                used_width_mm: used,
                available_width_mm: available_width,
                stretch_ratio: stretch,
                forced_break_after: false,
                forced_page_break_after: false,
                is_ragged: false,
            });
            total_systems += 1;
            system_index += 1;
            current_width = 0.0;

            if current_page_systems.len() >= max_systems_per_page {
                let (gap, remain) = compute_page_spacing(
                    &current_page_systems,
                    printable_height,
                    sys_height,
                    &config.geometry,
                );
                pages.push(PageLayout {
                    page_index,
                    systems: std::mem::take(&mut current_page_systems),
                    vertical_gap_mm: gap,
                    remaining_height_mm: remain,
                });
                page_index += 1;
                system_index = 0;
            }
        }

        let lock = entry.break_lock();
        current_width += ideal;
        current_entries.push(entry);

        let force_sys = lock == BreakLockKind::ForceSystemBreak;
        let force_page = lock == BreakLockKind::ForcePageBreak;
        let _ = idx;

        if force_sys || force_page {
            let ragged = current_width / available_width < config.min_system_fill_ratio;
            let (used, stretch) = justify_system(&mut current_entries, available_width, ragged);
            if stretch > max_stretch_ratio {
                max_stretch_ratio = stretch;
            }
            current_page_systems.push(SystemLayout {
                page_index,
                system_index,
                entries: std::mem::take(&mut current_entries),
                used_width_mm: used,
                available_width_mm: available_width,
                stretch_ratio: stretch,
                forced_break_after: force_sys,
                forced_page_break_after: force_page,
                is_ragged: ragged,
            });
            total_systems += 1;
            system_index += 1;
            current_width = 0.0;

            if force_page || current_page_systems.len() >= max_systems_per_page {
                let (gap, remain) = compute_page_spacing(
                    &current_page_systems,
                    printable_height,
                    sys_height,
                    &config.geometry,
                );
                pages.push(PageLayout {
                    page_index,
                    systems: std::mem::take(&mut current_page_systems),
                    vertical_gap_mm: gap,
                    remaining_height_mm: remain,
                });
                page_index += 1;
                system_index = 0;
            }
        }
    }

    if !current_entries.is_empty() {
        let ragged = config.ragged_last_system
            && (current_width / available_width < config.min_system_fill_ratio);
        let (used, stretch) = justify_system(&mut current_entries, available_width, ragged);
        if stretch > max_stretch_ratio {
            max_stretch_ratio = stretch;
        }
        current_page_systems.push(SystemLayout {
            page_index,
            system_index,
            entries: current_entries,
            used_width_mm: used,
            available_width_mm: available_width,
            stretch_ratio: stretch,
            forced_break_after: false,
            forced_page_break_after: false,
            is_ragged: ragged,
        });
        total_systems += 1;
    }

    if !current_page_systems.is_empty() {
        let (gap, remain) = compute_page_spacing(
            &current_page_systems,
            printable_height,
            sys_height,
            &config.geometry,
        );
        pages.push(PageLayout {
            page_index,
            systems: current_page_systems,
            vertical_gap_mm: gap,
            remaining_height_mm: remain,
        });
    }

    Ok(ScorePaginationPlan {
        pages,
        total_measures: measures.len(),
        total_multi_rest_blocks,
        total_systems,
        max_stretch_ratio,
        warnings,
    })
}

fn compute_page_spacing(
    systems: &[SystemLayout],
    printable_height_mm: f64,
    system_height_mm: f64,
    geometry: &PageGeometrySpec,
) -> (f64, f64) {
    let count = systems.len();
    if count == 0 {
        return (geometry.min_system_gap_mm, printable_height_mm);
    }
    let occupied = count as f64 * system_height_mm;
    let slack = (printable_height_mm - occupied).max(0.0);
    if count == 1 {
        return (geometry.min_system_gap_mm, slack);
    }
    let gap_count = (count - 1) as f64;
    let ideal_gap = slack / gap_count;
    let clamped_gap = ideal_gap.clamp(geometry.min_system_gap_mm, geometry.max_system_gap_mm);
    let remaining = (slack - clamped_gap * gap_count).max(0.0);
    (clamped_gap, remaining)
}

#[cfg(test)]
mod tests;
