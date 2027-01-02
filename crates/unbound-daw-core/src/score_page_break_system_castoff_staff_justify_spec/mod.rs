use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_STAFF_SPACE_MM: f64 = 1.75;
const MIN_STAFF_SPACE_MM: f64 = 0.8;
const MAX_STAFF_SPACE_MM: f64 = 3.5;
const STAFF_LINE_SPAN_SP: f64 = 4.0;
const EPSILON: f64 = 1e-6;
const LARGE_PENALTY: f64 = 1e12;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

const DEFAULT_MIN_HORIZONTAL_RATIO: f64 = 0.62;
const DEFAULT_MAX_HORIZONTAL_RATIO: f64 = 1.85;
const DEFAULT_LAST_SYSTEM_JUSTIFY_MIN: f64 = 0.60;
const DEFAULT_LAST_PAGE_JUSTIFY_MIN: f64 = 0.68;
const DEFAULT_NORMAL_PAGE_JUSTIFY_MIN: f64 = 0.55;
const DEFAULT_NORMAL_PAGE_MAX_STRETCH: f64 = 1.65;
const DEFAULT_LAST_PAGE_MAX_STRETCH: f64 = 1.15;
const DEFAULT_COMPRESSION_FLOOR_RATIO: f64 = 0.82;

const DEFAULT_INTRA_GROUP_GAP_SP: f64 = 6.0;
const DEFAULT_INTRA_GROUP_MIN_SP: f64 = 4.5;
const DEFAULT_INTRA_GROUP_MAX_SP: f64 = 11.0;

const DEFAULT_INTER_GROUP_GAP_SP: f64 = 9.0;
const DEFAULT_INTER_GROUP_MIN_SP: f64 = 6.5;
const DEFAULT_INTER_GROUP_MAX_SP: f64 = 16.0;

const DEFAULT_SYSTEM_GAP_SP: f64 = 12.0;
const DEFAULT_SYSTEM_MIN_SP: f64 = 8.0;
const DEFAULT_SYSTEM_MAX_SP: f64 = 24.0;

const DEFAULT_TITLE_GAP_SP: f64 = 10.0;
const DEFAULT_TITLE_MIN_SP: f64 = 6.0;
const DEFAULT_TITLE_MAX_SP: f64 = 18.0;

const DEFAULT_FOOTNOTE_GAP_SP: f64 = 4.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CastoffSpecError {
    EmptyMeasureSequence,
    InvalidMeasureIndex {
        expected: usize,
        actual: usize,
    },
    EmptyStaffCatalog,
    InvalidStaffSpaceMm {
        value_bits: u64,
    },
    InvalidPaperDimension {
        field: &'static str,
    },
    InvalidMargins {
        reason: String,
    },
    InvalidPenaltyWeight {
        name: &'static str,
    },
    InvalidRatioRange {
        name: &'static str,
    },
    InvalidGapBounds {
        kind: &'static str,
    },
    DuplicateStaffId {
        staff_id: u32,
    },
    UnknownStaffReference {
        staff_id: u32,
    },
    DuplicateGroupId {
        group_id: u32,
    },
    InvalidBreakRange {
        start: usize,
        end: usize,
    },
    ConflictingBreakPolicy {
        measure_index: usize,
    },
    OverfullSingleSystem {
        system_index: usize,
        needed_sp_x100: i64,
        available_sp_x100: i64,
    },
    TargetPageCountUnfeasible {
        target_pages: usize,
        system_count: usize,
    },
    NoFeasibleSystemBreak,
    NoFeasiblePageBreak,
    PlanAuditFailed {
        reason: String,
    },
}

impl fmt::Display for CastoffSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMeasureSequence => write!(f, "小节序列不能为空"),
            Self::InvalidMeasureIndex { expected, actual } => {
                write!(f, "小节索引不连续：期望 {expected}，实际 {actual}")
            }
            Self::EmptyStaffCatalog => write!(f, "谱表目录不能为空"),
            Self::InvalidStaffSpaceMm { value_bits } => {
                let value = f64::from_bits(*value_bits);
                write!(
                    f,
                    "五线谱线距无效：{value:.3} 毫米，必须在 {MIN_STAFF_SPACE_MM:.1} 至 {MAX_STAFF_SPACE_MM:.1} 毫米范围内"
                )
            }
            Self::InvalidPaperDimension { field } => {
                write!(f, "纸张尺寸参数无效：{field}")
            }
            Self::InvalidMargins { reason } => {
                write!(f, "页边距配置无效：{reason}")
            }
            Self::InvalidPenaltyWeight { name } => {
                write!(f, "惩罚权重必须为有限非负值：{name}")
            }
            Self::InvalidRatioRange { name } => {
                write!(f, "弹性比例范围无效：{name}")
            }
            Self::InvalidGapBounds { kind } => {
                write!(f, "垂直间距上下限无效：{kind}")
            }
            Self::DuplicateStaffId { staff_id } => {
                write!(f, "存在重复的谱表编号：{staff_id}")
            }
            Self::UnknownStaffReference { staff_id } => {
                write!(f, "引用了未定义的谱表编号：{staff_id}")
            }
            Self::DuplicateGroupId { group_id } => {
                write!(f, "存在重复的谱表分组编号：{group_id}")
            }
            Self::InvalidBreakRange { start, end } => {
                write!(f, "断行区间无效：起始 {start}，结束 {end}")
            }
            Self::ConflictingBreakPolicy { measure_index } => {
                write!(f, "小节 {measure_index} 存在相互冲突的手动断行约束")
            }
            Self::OverfullSingleSystem {
                system_index,
                needed_sp_x100,
                available_sp_x100,
            } => {
                let needed = *needed_sp_x100 as f64 / 100.0;
                let available = *available_sp_x100 as f64 / 100.0;
                write!(
                    f,
                    "第 {system_index} 行高度超出单页可用版心：需要 {needed:.2} sp，可用 {available:.2} sp"
                )
            }
            Self::TargetPageCountUnfeasible {
                target_pages,
                system_count,
            } => {
                write!(
                    f,
                    "目标页数 {target_pages} 不可行，当前仅有 {system_count} 个谱行"
                )
            }
            Self::NoFeasibleSystemBreak => write!(f, "无法求解可行的动态规划分行方案"),
            Self::NoFeasiblePageBreak => write!(f, "无法求解可行的动态规划分页方案"),
            Self::PlanAuditFailed { reason } => write!(f, "分页分行结果校验失败：{reason}"),
        }
    }
}

impl std::error::Error for CastoffSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScorePaperPreset {
    A4,
    A3,
    UsLetter,
    Tabloid,
    B4,
}

impl ScorePaperPreset {
    pub fn dimensions_mm(self) -> (f64, f64) {
        match self {
            Self::A4 => (210.0, 297.0),
            Self::A3 => (297.0, 420.0),
            Self::UsLetter => (215.9, 279.4),
            Self::Tabloid => (279.4, 431.8),
            Self::B4 => (250.0, 353.0),
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::A3 => "A3",
            Self::UsLetter => "US Letter",
            Self::Tabloid => "Tabloid",
            Self::B4 => "B4",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PageOrientation {
    Portrait,
    Landscape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PageSide {
    LeftEven,
    RightOdd,
}

impl PageSide {
    pub fn from_page_index(page_index: usize) -> Self {
        if page_index % 2 == 0 {
            Self::RightOdd
        } else {
            Self::LeftEven
        }
    }

    pub fn requires_physical_page_turn(self) -> bool {
        matches!(self, Self::RightOdd)
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::LeftEven => "偶页（左侧）",
            Self::RightOdd => "奇页（右侧）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageMarginsMm {
    pub top: f64,
    pub bottom: f64,
    pub inner: f64,
    pub outer: f64,
    pub binding_gutter: f64,
}

impl Default for PageMarginsMm {
    fn default() -> Self {
        Self {
            top: 16.0,
            bottom: 16.0,
            inner: 14.0,
            outer: 14.0,
            binding_gutter: 4.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScorePageGeometry {
    pub paper_width_mm: f64,
    pub paper_height_mm: f64,
    pub orientation: PageOrientation,
    pub margins_mm: PageMarginsMm,
    pub staff_space_mm: f64,
    pub first_page_header_sp: f64,
    pub running_header_sp: f64,
    pub footer_sp: f64,
    pub first_system_indent_sp: f64,
    pub subsequent_system_indent_sp: f64,
}

impl ScorePageGeometry {
    pub fn from_preset(preset: ScorePaperPreset, orientation: PageOrientation) -> Self {
        let (raw_w, raw_h) = preset.dimensions_mm();
        let (paper_width_mm, paper_height_mm) = match orientation {
            PageOrientation::Portrait => (raw_w, raw_h),
            PageOrientation::Landscape => (raw_h, raw_w),
        };
        Self {
            paper_width_mm,
            paper_height_mm,
            orientation,
            margins_mm: PageMarginsMm::default(),
            staff_space_mm: DEFAULT_STAFF_SPACE_MM,
            first_page_header_sp: 18.0,
            running_header_sp: 7.0,
            footer_sp: 6.0,
            first_system_indent_sp: 12.0,
            subsequent_system_indent_sp: 4.5,
        }
    }

    pub fn validate(&self) -> Result<(), CastoffSpecError> {
        if !self.staff_space_mm.is_finite()
            || self.staff_space_mm < MIN_STAFF_SPACE_MM
            || self.staff_space_mm > MAX_STAFF_SPACE_MM
        {
            return Err(CastoffSpecError::InvalidStaffSpaceMm {
                value_bits: self.staff_space_mm.to_bits(),
            });
        }
        if !self.paper_width_mm.is_finite() || self.paper_width_mm <= 20.0 {
            return Err(CastoffSpecError::InvalidPaperDimension {
                field: "纸张宽度"
            });
        }
        if !self.paper_height_mm.is_finite() || self.paper_height_mm <= 20.0 {
            return Err(CastoffSpecError::InvalidPaperDimension {
                field: "纸张高度"
            });
        }
        let m = &self.margins_mm;
        if !m.top.is_finite()
            || !m.bottom.is_finite()
            || !m.inner.is_finite()
            || !m.outer.is_finite()
            || !m.binding_gutter.is_finite()
            || m.top < 0.0
            || m.bottom < 0.0
            || m.inner < 0.0
            || m.outer < 0.0
            || m.binding_gutter < 0.0
        {
            return Err(CastoffSpecError::InvalidMargins {
                reason: "页边距与装订线不能为负数或非有限数值".to_string(),
            });
        }
        let usable_w_mm = self.paper_width_mm - m.inner - m.outer - m.binding_gutter;
        if usable_w_mm < self.staff_space_mm * 20.0 {
            return Err(CastoffSpecError::InvalidMargins {
                reason: "扣除左右边距与装订线后可用宽度过窄".to_string(),
            });
        }
        let usable_h_mm = self.paper_height_mm - m.top - m.bottom;
        let max_header = self.first_page_header_sp.max(self.running_header_sp);
        let usable_h_sp = usable_h_mm / self.staff_space_mm - max_header - self.footer_sp;
        if usable_h_sp < 12.0 {
            return Err(CastoffSpecError::InvalidMargins {
                reason: "扣除页边距、页眉与页脚后可用版心高度不足".to_string(),
            });
        }
        Ok(())
    }

    pub fn printable_width_sp(&self) -> f64 {
        let usable_mm = self.paper_width_mm
            - self.margins_mm.inner
            - self.margins_mm.outer
            - self.margins_mm.binding_gutter;
        (usable_mm / self.staff_space_mm).max(0.0)
    }

    pub fn system_width_sp(&self, is_first_system: bool) -> f64 {
        let indent = if is_first_system {
            self.first_system_indent_sp
        } else {
            self.subsequent_system_indent_sp
        };
        (self.printable_width_sp() - indent).max(0.0)
    }

    pub fn usable_height_sp(&self, is_first_page: bool) -> f64 {
        let total_mm = self.paper_height_mm - self.margins_mm.top - self.margins_mm.bottom;
        let header = if is_first_page {
            self.first_page_header_sp
        } else {
            self.running_header_sp
        };
        (total_mm / self.staff_space_mm - header - self.footer_sp).max(0.0)
    }

    pub fn left_margin_mm_for_page(&self, page_index: usize) -> f64 {
        match PageSide::from_page_index(page_index) {
            PageSide::RightOdd => self.margins_mm.inner + self.margins_mm.binding_gutter,
            PageSide::LeftEven => self.margins_mm.outer,
        }
    }

    pub fn right_margin_mm_for_page(&self, page_index: usize) -> f64 {
        match PageSide::from_page_index(page_index) {
            PageSide::RightOdd => self.margins_mm.outer,
            PageSide::LeftEven => self.margins_mm.inner + self.margins_mm.binding_gutter,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BarlineKind {
    Single,
    Double,
    RepeatStart,
    RepeatEnd,
    RepeatBoth,
    Final,
    Dashed,
}

impl BarlineKind {
    pub fn is_structural_boundary(self) -> bool {
        matches!(
            self,
            Self::Double | Self::RepeatStart | Self::RepeatEnd | Self::RepeatBoth | Self::Final
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ManualBreakPolicy {
    Auto,
    ForceSystemBreakAfter,
    ForcePageBreakAfter,
    ForbidSystemBreakAfter,
    ForbidPageBreakAfter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StaffFamilyKind {
    Woodwind,
    Brass,
    Percussion,
    Keyboard,
    Vocal,
    Strings,
    Plucked,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StaffVisibilityMode {
    AlwaysShow,
    HideWhenEmpty,
    HideAfterFirstSystem,
    NeverShow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BracketKeepTogetherMode {
    AllowPartialHide,
    KeepAllIfAnyActive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TurnabilityProfile {
    SoloUnshared,
    SharedStand,
    DifficultTurn,
}

impl TurnabilityProfile {
    pub fn rest_importance_multiplier(self) -> f64 {
        match self {
            Self::SoloUnshared => 1.0,
            Self::SharedStand => 0.72,
            Self::DifficultTurn => 1.35,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaffDescriptor {
    pub staff_id: u32,
    pub family: StaffFamilyKind,
    pub group_id: Option<u32>,
    pub display_name: String,
    pub staff_height_sp: f64,
    pub upper_margin_sp: f64,
    pub lower_margin_sp: f64,
    pub visibility_mode: StaffVisibilityMode,
    pub turnability: TurnabilityProfile,
    pub is_ossia: bool,
}

impl StaffDescriptor {
    pub fn standard(
        staff_id: u32,
        family: StaffFamilyKind,
        display_name: impl Into<String>,
    ) -> Self {
        Self {
            staff_id,
            family,
            group_id: None,
            display_name: display_name.into(),
            staff_height_sp: STAFF_LINE_SPAN_SP,
            upper_margin_sp: 1.5,
            lower_margin_sp: 1.5,
            visibility_mode: StaffVisibilityMode::HideWhenEmpty,
            turnability: TurnabilityProfile::SoloUnshared,
            is_ossia: false,
        }
    }

    pub fn effective_height_sp(&self) -> f64 {
        self.staff_height_sp + self.upper_margin_sp + self.lower_margin_sp
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaffGroupRule {
    pub group_id: u32,
    pub family: StaffFamilyKind,
    pub staff_ids: Vec<u32>,
    pub keep_together_mode: BracketKeepTogetherMode,
    pub use_brace: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaffMeasureContent {
    pub staff_id: u32,
    pub has_notes: bool,
    pub has_lyrics: bool,
    pub has_chord_symbols: bool,
    pub has_dynamics_or_hairpins: bool,
    pub has_cue_notes: bool,
    pub has_active_pedal_or_slur: bool,
    pub is_full_bar_rest: bool,
    pub trailing_rest_beats: f64,
    pub leading_rest_beats: f64,
    pub note_onset_density: f64,
    pub crosses_barline_tie_out: bool,
    pub crosses_barline_slur_out: bool,
    pub extra_above_sp: f64,
    pub extra_below_sp: f64,
    pub multi_bar_rest_span: u16,
}

impl StaffMeasureContent {
    pub fn full_rest(staff_id: u32, beats: f64) -> Self {
        Self {
            staff_id,
            has_notes: false,
            has_lyrics: false,
            has_chord_symbols: false,
            has_dynamics_or_hairpins: false,
            has_cue_notes: false,
            has_active_pedal_or_slur: false,
            is_full_bar_rest: true,
            trailing_rest_beats: beats.max(0.0),
            leading_rest_beats: beats.max(0.0),
            note_onset_density: 0.0,
            crosses_barline_tie_out: false,
            crosses_barline_slur_out: false,
            extra_above_sp: 0.0,
            extra_below_sp: 0.0,
            multi_bar_rest_span: 1,
        }
    }

    pub fn active(staff_id: u32, note_onset_density: f64) -> Self {
        Self {
            staff_id,
            has_notes: true,
            has_lyrics: false,
            has_chord_symbols: false,
            has_dynamics_or_hairpins: false,
            has_cue_notes: false,
            has_active_pedal_or_slur: false,
            is_full_bar_rest: false,
            trailing_rest_beats: 0.0,
            leading_rest_beats: 0.0,
            note_onset_density: note_onset_density.max(0.0),
            crosses_barline_tie_out: false,
            crosses_barline_slur_out: false,
            extra_above_sp: 0.0,
            extra_below_sp: 0.0,
            multi_bar_rest_span: 0,
        }
    }

    pub fn is_empty_for_hiding(&self, rules: &EmptyStaffHideRules) -> bool {
        if self.has_notes || self.has_cue_notes {
            return false;
        }
        if rules.keep_if_lyrics && self.has_lyrics {
            return false;
        }
        if rules.keep_if_chord_symbols && self.has_chord_symbols {
            return false;
        }
        if rules.keep_if_dynamics && self.has_dynamics_or_hairpins {
            return false;
        }
        if rules.keep_if_active_pedal_or_slur && self.has_active_pedal_or_slur {
            return false;
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasureCastoffMetric {
    pub measure_index: usize,
    pub bar_number: u32,
    pub natural_width_sp: f64,
    pub min_width_sp: f64,
    pub max_width_sp: f64,
    pub beats_in_bar: f64,
    pub barline_after: BarlineKind,
    pub has_key_change_next: bool,
    pub has_time_change_next: bool,
    pub has_clef_change_next: bool,
    pub has_rehearsal_mark_next: bool,
    pub has_tempo_change_next: bool,
    pub is_section_end: bool,
    pub break_policy_after: ManualBreakPolicy,
    pub staff_contents: Vec<StaffMeasureContent>,
}

impl MeasureCastoffMetric {
    pub fn simple(measure_index: usize, natural_width_sp: f64) -> Self {
        let clamped = natural_width_sp.max(2.0);
        Self {
            measure_index,
            bar_number: measure_index as u32 + 1,
            natural_width_sp: clamped,
            min_width_sp: clamped * 0.65,
            max_width_sp: clamped * 1.9,
            beats_in_bar: 4.0,
            barline_after: BarlineKind::Single,
            has_key_change_next: false,
            has_time_change_next: false,
            has_clef_change_next: false,
            has_rehearsal_mark_next: false,
            has_tempo_change_next: false,
            is_section_end: false,
            break_policy_after: ManualBreakPolicy::Auto,
            staff_contents: Vec::new(),
        }
    }

    pub fn has_cross_barline_slur_or_tie(&self) -> bool {
        self.staff_contents
            .iter()
            .any(|s| s.crosses_barline_tie_out || s.crosses_barline_slur_out)
    }

    pub fn cross_barline_tie_count(&self) -> usize {
        self.staff_contents
            .iter()
            .filter(|s| s.crosses_barline_tie_out)
            .count()
    }

    pub fn cross_barline_slur_count(&self) -> usize {
        self.staff_contents
            .iter()
            .filter(|s| s.crosses_barline_slur_out)
            .count()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CastoffPenaltyWeights {
    pub stretch_weight: f64,
    pub compress_weight: f64,
    pub hard_overfull_penalty: f64,
    pub last_system_underfill_weight: f64,
    pub single_bar_system_penalty: f64,
    pub key_change_courtesy_penalty: f64,
    pub time_change_courtesy_penalty: f64,
    pub clef_change_courtesy_penalty: f64,
    pub tie_across_break_penalty: f64,
    pub slur_across_break_penalty: f64,
    pub rehearsal_mark_bonus: f64,
    pub double_barline_bonus: f64,
    pub tempo_change_bonus: f64,
    pub section_end_bonus: f64,
    pub measure_count_variance_weight: f64,
    pub target_measures_per_system: Option<usize>,
    pub min_horizontal_ratio: f64,
    pub max_horizontal_ratio: f64,
    pub last_system_justify_min_fill: f64,
    pub system_preamble_width_sp: f64,
    pub courtesy_signature_width_sp: f64,
}

impl Default for CastoffPenaltyWeights {
    fn default() -> Self {
        Self {
            stretch_weight: 100.0,
            compress_weight: 145.0,
            hard_overfull_penalty: 50_000.0,
            last_system_underfill_weight: 60.0,
            single_bar_system_penalty: 85.0,
            key_change_courtesy_penalty: 18.0,
            time_change_courtesy_penalty: 20.0,
            clef_change_courtesy_penalty: 10.0,
            tie_across_break_penalty: 28.0,
            slur_across_break_penalty: 16.0,
            rehearsal_mark_bonus: 24.0,
            double_barline_bonus: 30.0,
            tempo_change_bonus: 18.0,
            section_end_bonus: 45.0,
            measure_count_variance_weight: 6.0,
            target_measures_per_system: None,
            min_horizontal_ratio: DEFAULT_MIN_HORIZONTAL_RATIO,
            max_horizontal_ratio: DEFAULT_MAX_HORIZONTAL_RATIO,
            last_system_justify_min_fill: DEFAULT_LAST_SYSTEM_JUSTIFY_MIN,
            system_preamble_width_sp: 6.5,
            courtesy_signature_width_sp: 3.5,
        }
    }
}

impl CastoffPenaltyWeights {
    pub fn validate(&self) -> Result<(), CastoffSpecError> {
        let checks = [
            ("stretch_weight", self.stretch_weight),
            ("compress_weight", self.compress_weight),
            ("hard_overfull_penalty", self.hard_overfull_penalty),
            (
                "last_system_underfill_weight",
                self.last_system_underfill_weight,
            ),
            ("single_bar_system_penalty", self.single_bar_system_penalty),
            (
                "key_change_courtesy_penalty",
                self.key_change_courtesy_penalty,
            ),
            (
                "time_change_courtesy_penalty",
                self.time_change_courtesy_penalty,
            ),
            (
                "clef_change_courtesy_penalty",
                self.clef_change_courtesy_penalty,
            ),
            ("tie_across_break_penalty", self.tie_across_break_penalty),
            ("slur_across_break_penalty", self.slur_across_break_penalty),
            ("rehearsal_mark_bonus", self.rehearsal_mark_bonus),
            ("double_barline_bonus", self.double_barline_bonus),
            ("tempo_change_bonus", self.tempo_change_bonus),
            ("section_end_bonus", self.section_end_bonus),
            (
                "measure_count_variance_weight",
                self.measure_count_variance_weight,
            ),
            ("system_preamble_width_sp", self.system_preamble_width_sp),
            (
                "courtesy_signature_width_sp",
                self.courtesy_signature_width_sp,
            ),
        ];
        for (name, val) in checks {
            if !val.is_finite() || val < 0.0 {
                return Err(CastoffSpecError::InvalidPenaltyWeight { name });
            }
        }
        if !self.min_horizontal_ratio.is_finite()
            || !self.max_horizontal_ratio.is_finite()
            || self.min_horizontal_ratio <= 0.1
            || self.min_horizontal_ratio >= 1.0
            || self.max_horizontal_ratio <= 1.0
            || self.min_horizontal_ratio >= self.max_horizontal_ratio
        {
            return Err(CastoffSpecError::InvalidRatioRange {
                name: "水平弹性伸缩比例",
            });
        }
        if !self.last_system_justify_min_fill.is_finite()
            || self.last_system_justify_min_fill < 0.0
            || self.last_system_justify_min_fill > 1.0
        {
            return Err(CastoffSpecError::InvalidRatioRange {
                name: "末行两端对齐填充阈值",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CastoffPenaltyBreakdown {
    pub horizontal_badness: f64,
    pub break_boundary_penalty: f64,
    pub tie_slur_penalty: f64,
    pub measure_count_penalty: f64,
    pub structural_bonus: f64,
    pub total_cost: f64,
}

impl CastoffPenaltyBreakdown {
    pub fn zero() -> Self {
        Self {
            horizontal_badness: 0.0,
            break_boundary_penalty: 0.0,
            tie_slur_penalty: 0.0,
            measure_count_penalty: 0.0,
            structural_bonus: 0.0,
            total_cost: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemHorizontalFit {
    pub start_measure: usize,
    pub end_measure_exclusive: usize,
    pub target_width_sp: f64,
    pub preamble_width_sp: f64,
    pub natural_measures_width_sp: f64,
    pub min_measures_width_sp: f64,
    pub max_measures_width_sp: f64,
    pub fill_ratio: f64,
    pub stretch_ratio: f64,
    pub justified: bool,
    pub is_overfull: bool,
    pub breakdown: CastoffPenaltyBreakdown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemBreakSegment {
    pub system_index: usize,
    pub start_measure: usize,
    pub end_measure_exclusive: usize,
    pub bar_count: usize,
    pub is_first_system: bool,
    pub is_last_system: bool,
    pub horizontal_fit: SystemHorizontalFit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CastoffSolution {
    pub systems: Vec<SystemBreakSegment>,
    pub total_dp_cost: f64,
    pub max_stretch_ratio: f64,
    pub min_stretch_ratio: f64,
    pub forced_break_count: usize,
}

pub fn compute_system_stretch_ratio(available_measures_width_sp: f64, natural_sum_sp: f64) -> f64 {
    if natural_sum_sp <= EPSILON {
        return 1.0;
    }
    (available_measures_width_sp / natural_sum_sp).max(0.0)
}

pub fn evaluate_system_horizontal_fit(
    measures: &[MeasureCastoffMetric],
    start: usize,
    end: usize,
    system_target_width_sp: f64,
    is_last_system: bool,
    weights: &CastoffPenaltyWeights,
) -> Result<SystemHorizontalFit, CastoffSpecError> {
    if start >= end || end > measures.len() {
        return Err(CastoffSpecError::InvalidBreakRange { start, end });
    }
    let last = &measures[end - 1];
    let mut natural_sum = 0.0;
    let mut min_sum = 0.0;
    let mut max_sum = 0.0;
    for m in &measures[start..end] {
        natural_sum += m.natural_width_sp;
        min_sum += m.min_width_sp;
        max_sum += m.max_width_sp;
    }

    let mut preamble = weights.system_preamble_width_sp;
    if !is_last_system && (last.has_key_change_next || last.has_time_change_next) {
        preamble += weights.courtesy_signature_width_sp;
    }

    let avail = (system_target_width_sp - preamble).max(1.0);
    let raw_ratio = compute_system_stretch_ratio(avail, natural_sum);
    let fill_ratio = if avail > EPSILON {
        (natural_sum / avail).max(0.0)
    } else {
        1.0
    };
    let is_overfull = min_sum > avail + EPSILON || raw_ratio < weights.min_horizontal_ratio;

    let mut horizontal_badness = 0.0;
    let justified;
    let effective_ratio;

    if is_last_system && raw_ratio > 1.0 && fill_ratio < weights.last_system_justify_min_fill {
        justified = false;
        effective_ratio = 1.0;
        let underfill = weights.last_system_justify_min_fill - fill_ratio;
        horizontal_badness += underfill * underfill * weights.last_system_underfill_weight;
    } else if raw_ratio >= 1.0 {
        justified = true;
        effective_ratio = raw_ratio.min(weights.max_horizontal_ratio);
        let diff = raw_ratio - 1.0;
        horizontal_badness += diff * diff * weights.stretch_weight;
        if raw_ratio > weights.max_horizontal_ratio {
            let excess = raw_ratio - weights.max_horizontal_ratio;
            horizontal_badness += excess * excess * weights.stretch_weight * 4.0;
        }
    } else {
        justified = true;
        effective_ratio = raw_ratio.max(weights.min_horizontal_ratio);
        let diff = 1.0 - raw_ratio;
        horizontal_badness += diff * diff * weights.compress_weight;
        if is_overfull {
            let overflow = (min_sum - avail).max(0.0) / avail;
            horizontal_badness += weights.hard_overfull_penalty * (1.0 + overflow * 4.0);
        }
    }

    let mut break_boundary_penalty = 0.0;
    let mut tie_slur_penalty = 0.0;
    let mut structural_bonus = 0.0;

    if !is_last_system {
        if last.has_key_change_next {
            break_boundary_penalty += weights.key_change_courtesy_penalty;
        }
        if last.has_time_change_next {
            break_boundary_penalty += weights.time_change_courtesy_penalty;
        }
        if last.has_clef_change_next {
            break_boundary_penalty += weights.clef_change_courtesy_penalty;
        }
        let ties = last.cross_barline_tie_count() as f64;
        let slurs = last.cross_barline_slur_count() as f64;
        tie_slur_penalty +=
            ties * weights.tie_across_break_penalty + slurs * weights.slur_across_break_penalty;

        if last.has_rehearsal_mark_next {
            structural_bonus += weights.rehearsal_mark_bonus;
        }
        if last.barline_after.is_structural_boundary() {
            structural_bonus += weights.double_barline_bonus;
        }
        if last.has_tempo_change_next {
            structural_bonus += weights.tempo_change_bonus;
        }
        if last.is_section_end {
            structural_bonus += weights.section_end_bonus;
        }
    }

    let bar_count = end - start;
    let mut measure_count_penalty = 0.0;
    if bar_count == 1 && measures.len() > 1 && !is_last_system {
        measure_count_penalty += weights.single_bar_system_penalty;
    }
    if let Some(target) = weights.target_measures_per_system {
        let delta = bar_count as f64 - target as f64;
        measure_count_penalty += delta * delta * weights.measure_count_variance_weight;
    }

    let raw_total =
        horizontal_badness + break_boundary_penalty + tie_slur_penalty + measure_count_penalty
            - structural_bonus;
    let total_cost = raw_total.max(0.0);

    Ok(SystemHorizontalFit {
        start_measure: start,
        end_measure_exclusive: end,
        target_width_sp: system_target_width_sp,
        preamble_width_sp: preamble,
        natural_measures_width_sp: natural_sum,
        min_measures_width_sp: min_sum,
        max_measures_width_sp: max_sum,
        fill_ratio,
        stretch_ratio: effective_ratio,
        justified,
        is_overfull,
        breakdown: CastoffPenaltyBreakdown {
            horizontal_badness,
            break_boundary_penalty,
            tie_slur_penalty,
            measure_count_penalty,
            structural_bonus,
            total_cost,
        },
    })
}

pub fn solve_system_castoff_dp(
    measures: &[MeasureCastoffMetric],
    geometry: &ScorePageGeometry,
    weights: &CastoffPenaltyWeights,
) -> Result<CastoffSolution, CastoffSpecError> {
    if measures.is_empty() {
        return Err(CastoffSpecError::EmptyMeasureSequence);
    }
    geometry.validate()?;
    weights.validate()?;

    let n = measures.len();
    for (idx, m) in measures.iter().enumerate() {
        if m.measure_index != idx {
            return Err(CastoffSpecError::InvalidMeasureIndex {
                expected: idx,
                actual: m.measure_index,
            });
        }
    }

    let mut mandatory_break_after = vec![false; n];
    let mut forbidden_break_after = vec![false; n];
    let mut forced_break_count = 0usize;
    for (idx, m) in measures.iter().enumerate() {
        if idx + 1 == n {
            continue;
        }
        match m.break_policy_after {
            ManualBreakPolicy::Auto => {}
            ManualBreakPolicy::ForceSystemBreakAfter | ManualBreakPolicy::ForcePageBreakAfter => {
                mandatory_break_after[idx] = true;
                forced_break_count += 1;
            }
            ManualBreakPolicy::ForbidSystemBreakAfter => {
                forbidden_break_after[idx] = true;
            }
            ManualBreakPolicy::ForbidPageBreakAfter => {}
        }
    }

    let mut dp = vec![LARGE_PENALTY; n + 1];
    let mut prev = vec![None::<usize>; n + 1];
    let mut fit_cache: BTreeMap<(usize, usize), SystemHorizontalFit> = BTreeMap::new();
    dp[0] = 0.0;

    for i in 0..n {
        if dp[i] >= LARGE_PENALTY * 0.5 {
            continue;
        }
        let target_w = geometry.system_width_sp(i == 0);
        let max_j = n;
        for j in (i + 1)..=max_j {
            let break_idx = j - 1;
            if j < n && forbidden_break_after[break_idx] {
                if mandatory_break_after[break_idx] {
                    return Err(CastoffSpecError::ConflictingBreakPolicy {
                        measure_index: break_idx,
                    });
                }
                continue;
            }

            let is_last = j == n;
            let fit = evaluate_system_horizontal_fit(measures, i, j, target_w, is_last, weights)?;
            let fit_is_overfull = fit.is_overfull;
            let candidate_cost = dp[i] + fit.breakdown.total_cost;
            let better = candidate_cost + EPSILON < dp[j]
                || ((candidate_cost - dp[j]).abs() <= EPSILON && prev[j].is_none_or(|p| i > p));
            if better {
                dp[j] = candidate_cost;
                prev[j] = Some(i);
                fit_cache.insert((i, j), fit);
            }

            if j < n && mandatory_break_after[break_idx] {
                break;
            }
            if fit_is_overfull && j > i + 1 {
                break;
            }
        }
    }

    if dp[n] >= LARGE_PENALTY * 0.5 {
        return Err(CastoffSpecError::NoFeasibleSystemBreak);
    }

    let mut ranges = Vec::new();
    let mut cursor = n;
    while cursor > 0 {
        let Some(start) = prev[cursor] else {
            return Err(CastoffSpecError::NoFeasibleSystemBreak);
        };
        ranges.push((start, cursor));
        cursor = start;
    }
    ranges.reverse();

    let total_systems = ranges.len();
    let mut systems = Vec::with_capacity(total_systems);
    let mut max_stretch = 0.0f64;
    let mut min_stretch = f64::MAX;

    for (sys_idx, (start, end)) in ranges.into_iter().enumerate() {
        let target_w = geometry.system_width_sp(sys_idx == 0);
        let fit = if let Some(cached) = fit_cache.remove(&(start, end)) {
            cached
        } else {
            evaluate_system_horizontal_fit(
                measures,
                start,
                end,
                target_w,
                sys_idx + 1 == total_systems,
                weights,
            )?
        };
        max_stretch = max_stretch.max(fit.stretch_ratio);
        min_stretch = min_stretch.min(fit.stretch_ratio);
        systems.push(SystemBreakSegment {
            system_index: sys_idx,
            start_measure: start,
            end_measure_exclusive: end,
            bar_count: end - start,
            is_first_system: sys_idx == 0,
            is_last_system: sys_idx + 1 == total_systems,
            horizontal_fit: fit,
        });
    }

    if min_stretch == f64::MAX {
        min_stretch = 1.0;
    }

    Ok(CastoffSolution {
        systems,
        total_dp_cost: dp[n],
        max_stretch_ratio: max_stretch,
        min_stretch_ratio: min_stretch,
        forced_break_count,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct EmptyStaffHideRules {
    pub enable_hiding: bool,
    pub keep_all_staves_on_first_system: bool,
    pub keep_if_lyrics: bool,
    pub keep_if_chord_symbols: bool,
    pub keep_if_dynamics: bool,
    pub keep_if_active_pedal_or_slur: bool,
    pub minimum_visible_staves: usize,
}

impl Default for EmptyStaffHideRules {
    fn default() -> Self {
        Self {
            enable_hiding: true,
            keep_all_staves_on_first_system: true,
            keep_if_lyrics: true,
            keep_if_chord_symbols: true,
            keep_if_dynamics: false,
            keep_if_active_pedal_or_slur: true,
            minimum_visible_staves: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VisibleStaffSlot {
    pub slot_index: usize,
    pub staff_id: u32,
    pub family: StaffFamilyKind,
    pub group_id: Option<u32>,
    pub effective_height_sp: f64,
    pub max_extra_above_sp: f64,
    pub max_extra_below_sp: f64,
    pub kept_by_group_rule: bool,
    pub kept_by_first_system_rule: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VisibleGroupSpan {
    pub group_id: u32,
    pub start_slot_index: usize,
    pub end_slot_index_inclusive: usize,
    pub use_brace: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemStaffOptimization {
    pub system_index: usize,
    pub visible_staves: Vec<VisibleStaffSlot>,
    pub hidden_staff_ids: Vec<u32>,
    pub visible_groups: Vec<VisibleGroupSpan>,
    pub staff_body_height_sp: f64,
    pub total_intra_gap_natural_sp: f64,
    pub total_inter_gap_natural_sp: f64,
    pub natural_system_height_sp: f64,
    pub empty_hide_savings_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VerticalGapKind {
    IntraGroupStaff,
    InterGroupStaff,
    SystemToSystem,
    TitleToFirstSystem,
    FootnoteReserve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VerticalGapSpec {
    pub natural_sp: f64,
    pub min_sp: f64,
    pub max_stretch_sp: f64,
    pub elastic_weight: f64,
}

impl VerticalGapSpec {
    pub fn validate(&self, kind: &'static str) -> Result<(), CastoffSpecError> {
        if !self.natural_sp.is_finite()
            || !self.min_sp.is_finite()
            || !self.max_stretch_sp.is_finite()
            || !self.elastic_weight.is_finite()
            || self.min_sp < 0.0
            || self.natural_sp < self.min_sp
            || self.max_stretch_sp < self.natural_sp
            || self.elastic_weight <= 0.0
        {
            return Err(CastoffSpecError::InvalidGapBounds { kind });
        }
        Ok(())
    }

    pub fn stretch_capacity_sp(&self) -> f64 {
        (self.max_stretch_sp - self.natural_sp).max(0.0)
    }

    pub fn compress_capacity_sp(&self) -> f64 {
        (self.natural_sp - self.min_sp).max(0.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VerticalJustifyConfig {
    pub intra_group_gap: VerticalGapSpec,
    pub inter_group_gap: VerticalGapSpec,
    pub system_gap: VerticalGapSpec,
    pub title_gap: VerticalGapSpec,
    pub footnote_reserve_sp: f64,
    pub normal_page_justify_min_fill: f64,
    pub last_page_justify_min_fill: f64,
    pub normal_page_max_stretch_factor: f64,
    pub last_page_max_stretch_factor: f64,
    pub enable_inter_staff_stretch: bool,
    pub staff_stretch_share_after_system_saturated: f64,
    pub min_compression_ratio: f64,
}

impl Default for VerticalJustifyConfig {
    fn default() -> Self {
        Self {
            intra_group_gap: VerticalGapSpec {
                natural_sp: DEFAULT_INTRA_GROUP_GAP_SP,
                min_sp: DEFAULT_INTRA_GROUP_MIN_SP,
                max_stretch_sp: DEFAULT_INTRA_GROUP_MAX_SP,
                elastic_weight: 0.65,
            },
            inter_group_gap: VerticalGapSpec {
                natural_sp: DEFAULT_INTER_GROUP_GAP_SP,
                min_sp: DEFAULT_INTER_GROUP_MIN_SP,
                max_stretch_sp: DEFAULT_INTER_GROUP_MAX_SP,
                elastic_weight: 1.0,
            },
            system_gap: VerticalGapSpec {
                natural_sp: DEFAULT_SYSTEM_GAP_SP,
                min_sp: DEFAULT_SYSTEM_MIN_SP,
                max_stretch_sp: DEFAULT_SYSTEM_MAX_SP,
                elastic_weight: 1.85,
            },
            title_gap: VerticalGapSpec {
                natural_sp: DEFAULT_TITLE_GAP_SP,
                min_sp: DEFAULT_TITLE_MIN_SP,
                max_stretch_sp: DEFAULT_TITLE_MAX_SP,
                elastic_weight: 1.1,
            },
            footnote_reserve_sp: DEFAULT_FOOTNOTE_GAP_SP,
            normal_page_justify_min_fill: DEFAULT_NORMAL_PAGE_JUSTIFY_MIN,
            last_page_justify_min_fill: DEFAULT_LAST_PAGE_JUSTIFY_MIN,
            normal_page_max_stretch_factor: DEFAULT_NORMAL_PAGE_MAX_STRETCH,
            last_page_max_stretch_factor: DEFAULT_LAST_PAGE_MAX_STRETCH,
            enable_inter_staff_stretch: true,
            staff_stretch_share_after_system_saturated: 0.85,
            min_compression_ratio: DEFAULT_COMPRESSION_FLOOR_RATIO,
        }
    }
}

impl VerticalJustifyConfig {
    pub fn validate(&self) -> Result<(), CastoffSpecError> {
        self.intra_group_gap.validate("组内谱表间距")?;
        self.inter_group_gap.validate("组间谱表间距")?;
        self.system_gap.validate("谱行间距")?;
        self.title_gap.validate("标题间距")?;
        if !self.footnote_reserve_sp.is_finite() || self.footnote_reserve_sp < 0.0 {
            return Err(CastoffSpecError::InvalidGapBounds {
                kind: "脚注预留高度",
            });
        }
        if !self.normal_page_justify_min_fill.is_finite()
            || !(0.0..=1.0).contains(&self.normal_page_justify_min_fill)
        {
            return Err(CastoffSpecError::InvalidRatioRange {
                name: "常规页垂直两端对齐阈值",
            });
        }
        if !self.last_page_justify_min_fill.is_finite()
            || !(0.0..=1.0).contains(&self.last_page_justify_min_fill)
        {
            return Err(CastoffSpecError::InvalidRatioRange {
                name: "末页垂直两端对齐阈值",
            });
        }
        if !self.normal_page_max_stretch_factor.is_finite()
            || self.normal_page_max_stretch_factor < 1.0
        {
            return Err(CastoffSpecError::InvalidRatioRange {
                name: "常规页最大垂直拉伸系数",
            });
        }
        if !self.last_page_max_stretch_factor.is_finite() || self.last_page_max_stretch_factor < 1.0
        {
            return Err(CastoffSpecError::InvalidRatioRange {
                name: "末页最大垂直拉伸系数",
            });
        }
        if !self.min_compression_ratio.is_finite()
            || !(0.5..=1.0).contains(&self.min_compression_ratio)
        {
            return Err(CastoffSpecError::InvalidRatioRange {
                name: "垂直最小压缩比",
            });
        }
        Ok(())
    }
}

pub fn validate_staff_catalog_and_groups(
    staves: &[StaffDescriptor],
    groups: &[StaffGroupRule],
) -> Result<(), CastoffSpecError> {
    if staves.is_empty() {
        return Err(CastoffSpecError::EmptyStaffCatalog);
    }
    let mut staff_ids = BTreeSet::new();
    for s in staves {
        if !staff_ids.insert(s.staff_id) {
            return Err(CastoffSpecError::DuplicateStaffId {
                staff_id: s.staff_id,
            });
        }
    }
    let mut group_ids = BTreeSet::new();
    for g in groups {
        if !group_ids.insert(g.group_id) {
            return Err(CastoffSpecError::DuplicateGroupId {
                group_id: g.group_id,
            });
        }
        for sid in &g.staff_ids {
            if !staff_ids.contains(sid) {
                return Err(CastoffSpecError::UnknownStaffReference { staff_id: *sid });
            }
        }
    }
    Ok(())
}

pub fn optimize_system_staff_visibility(
    system: &SystemBreakSegment,
    measures: &[MeasureCastoffMetric],
    staves: &[StaffDescriptor],
    groups: &[StaffGroupRule],
    rules: &EmptyStaffHideRules,
    justify_cfg: &VerticalJustifyConfig,
) -> Result<SystemStaffOptimization, CastoffSpecError> {
    validate_staff_catalog_and_groups(staves, groups)?;
    if system.start_measure >= system.end_measure_exclusive
        || system.end_measure_exclusive > measures.len()
    {
        return Err(CastoffSpecError::InvalidBreakRange {
            start: system.start_measure,
            end: system.end_measure_exclusive,
        });
    }

    let mut content_active: BTreeMap<u32, bool> = BTreeMap::new();
    let mut extra_above: BTreeMap<u32, f64> = BTreeMap::new();
    let mut extra_below: BTreeMap<u32, f64> = BTreeMap::new();
    for s in staves {
        content_active.insert(s.staff_id, false);
        extra_above.insert(s.staff_id, 0.0);
        extra_below.insert(s.staff_id, 0.0);
    }

    for m in &measures[system.start_measure..system.end_measure_exclusive] {
        for sc in &m.staff_contents {
            if !sc.is_empty_for_hiding(rules) {
                content_active.insert(sc.staff_id, true);
            }
            if let Some(v) = extra_above.get_mut(&sc.staff_id) {
                *v = (*v).max(sc.extra_above_sp.max(0.0));
            }
            if let Some(v) = extra_below.get_mut(&sc.staff_id) {
                *v = (*v).max(sc.extra_below_sp.max(0.0));
            }
        }
    }

    let mut keep_map: BTreeMap<u32, (bool, bool, bool)> = BTreeMap::new();
    for s in staves {
        let is_active = content_active.get(&s.staff_id).copied().unwrap_or(false);
        let (keep, by_first) = match s.visibility_mode {
            StaffVisibilityMode::NeverShow => (false, false),
            StaffVisibilityMode::AlwaysShow => (true, false),
            StaffVisibilityMode::HideAfterFirstSystem => {
                if system.is_first_system {
                    (true, true)
                } else {
                    (is_active, false)
                }
            }
            StaffVisibilityMode::HideWhenEmpty => {
                if !rules.enable_hiding {
                    (true, false)
                } else if system.is_first_system
                    && rules.keep_all_staves_on_first_system
                    && !s.is_ossia
                {
                    (true, !is_active)
                } else {
                    (is_active, false)
                }
            }
        };
        keep_map.insert(s.staff_id, (keep, false, by_first));
    }

    for g in groups {
        if g.keep_together_mode == BracketKeepTogetherMode::KeepAllIfAnyActive {
            let any_visible = g
                .staff_ids
                .iter()
                .any(|sid| keep_map.get(sid).map(|v| v.0).unwrap_or(false));
            if any_visible {
                for sid in &g.staff_ids {
                    if let Some(entry) = keep_map.get_mut(sid) {
                        if !entry.0 {
                            entry.0 = true;
                            entry.1 = true;
                        }
                    }
                }
            }
        }
    }

    let mut visible_count = keep_map.values().filter(|v| v.0).count();
    if visible_count < rules.minimum_visible_staves {
        for s in staves {
            if visible_count >= rules.minimum_visible_staves {
                break;
            }
            if s.visibility_mode == StaffVisibilityMode::NeverShow {
                continue;
            }
            if let Some(entry) = keep_map.get_mut(&s.staff_id) {
                if !entry.0 {
                    entry.0 = true;
                    visible_count += 1;
                }
            }
        }
    }

    let mut visible_staves = Vec::new();
    let mut hidden_staff_ids = Vec::new();
    let mut staff_body_height = 0.0;
    let mut savings = 0.0;

    for s in staves {
        let (keep, by_group, by_first) = keep_map
            .get(&s.staff_id)
            .copied()
            .unwrap_or((false, false, false));
        if keep {
            let ea = extra_above.get(&s.staff_id).copied().unwrap_or(0.0);
            let eb = extra_below.get(&s.staff_id).copied().unwrap_or(0.0);
            let h = s.effective_height_sp() + ea + eb;
            staff_body_height += h;
            visible_staves.push(VisibleStaffSlot {
                slot_index: visible_staves.len(),
                staff_id: s.staff_id,
                family: s.family,
                group_id: s.group_id,
                effective_height_sp: h,
                max_extra_above_sp: ea,
                max_extra_below_sp: eb,
                kept_by_group_rule: by_group,
                kept_by_first_system_rule: by_first,
            });
        } else {
            hidden_staff_ids.push(s.staff_id);
            savings += s.effective_height_sp() + justify_cfg.intra_group_gap.natural_sp;
        }
    }

    let visible_groups = recompute_visible_group_spans(&visible_staves, groups);

    let mut total_intra_gap = 0.0;
    let mut total_inter_gap = 0.0;
    for pair in visible_staves.windows(2) {
        let same_group = pair[0].group_id.is_some() && pair[0].group_id == pair[1].group_id;
        if same_group {
            total_intra_gap += justify_cfg.intra_group_gap.natural_sp;
        } else {
            total_inter_gap += justify_cfg.inter_group_gap.natural_sp;
        }
    }

    let natural_system_height = staff_body_height + total_intra_gap + total_inter_gap;

    Ok(SystemStaffOptimization {
        system_index: system.system_index,
        visible_staves,
        hidden_staff_ids,
        visible_groups,
        staff_body_height_sp: staff_body_height,
        total_intra_gap_natural_sp: total_intra_gap,
        total_inter_gap_natural_sp: total_inter_gap,
        natural_system_height_sp: natural_system_height,
        empty_hide_savings_sp: savings,
    })
}

pub fn recompute_visible_group_spans(
    visible_staves: &[VisibleStaffSlot],
    groups: &[StaffGroupRule],
) -> Vec<VisibleGroupSpan> {
    let mut staff_to_slot = BTreeMap::new();
    for slot in visible_staves {
        staff_to_slot.insert(slot.staff_id, slot.slot_index);
    }
    let mut spans = Vec::new();
    for g in groups {
        let mut min_slot: Option<usize> = None;
        let mut max_slot: Option<usize> = None;
        for sid in &g.staff_ids {
            if let Some(slot_idx) = staff_to_slot.get(sid).copied() {
                min_slot = Some(min_slot.map_or(slot_idx, |m| m.min(slot_idx)));
                max_slot = Some(max_slot.map_or(slot_idx, |m| m.max(slot_idx)));
            }
        }
        if let (Some(start), Some(end)) = (min_slot, max_slot) {
            spans.push(VisibleGroupSpan {
                group_id: g.group_id,
                start_slot_index: start,
                end_slot_index_inclusive: end,
                use_brace: g.use_brace,
            });
        }
    }
    spans.sort_by_key(|s| (s.start_slot_index, s.end_slot_index_inclusive, s.group_id));
    spans
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageTurnRestPreferences {
    pub prefer_right_odd_turn_weight: f64,
    pub full_bar_rest_bonus: f64,
    pub multi_bar_rest_bonus: f64,
    pub trailing_rest_beat_bonus: f64,
    pub leading_rest_beat_bonus: f64,
    pub active_note_end_penalty: f64,
    pub active_note_start_penalty: f64,
    pub tie_across_turn_penalty: f64,
    pub slur_across_turn_penalty: f64,
    pub double_barline_turn_bonus: f64,
    pub section_end_turn_bonus: f64,
    pub vertical_fill_weight: f64,
    pub orphan_last_page_penalty: f64,
    pub sparse_last_page_weight: f64,
    pub overfull_page_penalty: f64,
}

impl Default for PageTurnRestPreferences {
    fn default() -> Self {
        Self {
            prefer_right_odd_turn_weight: 1.6,
            full_bar_rest_bonus: 32.0,
            multi_bar_rest_bonus: 18.0,
            trailing_rest_beat_bonus: 9.0,
            leading_rest_beat_bonus: 6.0,
            active_note_end_penalty: 24.0,
            active_note_start_penalty: 10.0,
            tie_across_turn_penalty: 65.0,
            slur_across_turn_penalty: 38.0,
            double_barline_turn_bonus: 28.0,
            section_end_turn_bonus: 45.0,
            vertical_fill_weight: 120.0,
            orphan_last_page_penalty: 95.0,
            sparse_last_page_weight: 70.0,
            overfull_page_penalty: 80_000.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageTurnRestCandidate {
    pub after_system_index: usize,
    pub page_side: PageSide,
    pub turn_quality_score: f64,
    pub turn_penalty: f64,
    pub full_bar_rest_staff_ratio: f64,
    pub avg_trailing_rest_beats: f64,
    pub avg_leading_rest_beats: f64,
    pub has_cross_turn_tie: bool,
    pub has_cross_turn_slur: bool,
    pub is_physical_turn: bool,
}

pub fn evaluate_page_turn_rest_candidate(
    system_before: &SystemBreakSegment,
    system_after: Option<&SystemBreakSegment>,
    measures: &[MeasureCastoffMetric],
    staves: &[StaffDescriptor],
    visible_staff_ids: &[u32],
    page_side: PageSide,
    prefs: &PageTurnRestPreferences,
) -> PageTurnRestCandidate {
    let last_m = &measures[system_before.end_measure_exclusive - 1];
    let first_next = system_after.map(|s| &measures[s.start_measure]);
    let mut staff_map = BTreeMap::new();
    for s in staves {
        staff_map.insert(s.staff_id, s);
    }

    let is_physical_turn = page_side.requires_physical_page_turn();
    let side_mult = if is_physical_turn {
        prefs.prefer_right_odd_turn_weight
    } else {
        0.45
    };

    let mut total_weight = 0.0;
    let mut full_rest_w = 0.0;
    let mut trailing_beats_sum = 0.0;
    let mut leading_beats_sum = 0.0;
    let mut end_density_sum = 0.0;
    let mut start_density_sum = 0.0;
    let mut multi_bar_bonus = 0.0;
    let mut has_tie = false;
    let mut has_slur = false;

    for sid in visible_staff_ids {
        let turn_mult = staff_map
            .get(sid)
            .map(|d| d.turnability.rest_importance_multiplier())
            .unwrap_or(1.0);
        total_weight += turn_mult;

        if let Some(sc) = last_m.staff_contents.iter().find(|c| c.staff_id == *sid) {
            if sc.is_full_bar_rest {
                full_rest_w += turn_mult;
            }
            if sc.multi_bar_rest_span >= 2 {
                multi_bar_bonus += prefs.multi_bar_rest_bonus * turn_mult;
            }
            trailing_beats_sum += sc.trailing_rest_beats * turn_mult;
            end_density_sum += sc.note_onset_density * turn_mult;
            if sc.crosses_barline_tie_out {
                has_tie = true;
            }
            if sc.crosses_barline_slur_out {
                has_slur = true;
            }
        }

        if let Some(nm) = first_next {
            if let Some(sc) = nm.staff_contents.iter().find(|c| c.staff_id == *sid) {
                leading_beats_sum += sc.leading_rest_beats * turn_mult;
                start_density_sum += sc.note_onset_density * turn_mult;
            }
        }
    }

    let denom = total_weight.max(1.0);
    let full_bar_ratio = (full_rest_w / denom).clamp(0.0, 1.0);
    let avg_trailing = trailing_beats_sum / denom;
    let avg_leading = leading_beats_sum / denom;
    let avg_end_density = end_density_sum / denom;
    let avg_start_density = start_density_sum / denom;

    let mut bonus = full_bar_ratio * prefs.full_bar_rest_bonus
        + avg_trailing * prefs.trailing_rest_beat_bonus
        + avg_leading * prefs.leading_rest_beat_bonus
        + (multi_bar_bonus / denom);
    if last_m.barline_after.is_structural_boundary() {
        bonus += prefs.double_barline_turn_bonus;
    }
    if last_m.is_section_end {
        bonus += prefs.section_end_turn_bonus;
    }

    let mut penalty = avg_end_density * prefs.active_note_end_penalty
        + avg_start_density * prefs.active_note_start_penalty;
    if has_tie {
        penalty += prefs.tie_across_turn_penalty;
    }
    if has_slur {
        penalty += prefs.slur_across_turn_penalty;
    }

    let score = (bonus - penalty) * side_mult;
    let turn_penalty = (-score).max(0.0);

    PageTurnRestCandidate {
        after_system_index: system_before.system_index,
        page_side,
        turn_quality_score: score,
        turn_penalty,
        full_bar_rest_staff_ratio: full_bar_ratio,
        avg_trailing_rest_beats: avg_trailing,
        avg_leading_rest_beats: avg_leading,
        has_cross_turn_tie: has_tie,
        has_cross_turn_slur: has_slur,
        is_physical_turn,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PageTargetMode {
    AutoOptimal,
    FixedPageCount(usize),
    MaxPageCount(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageBreakAssignment {
    pub page_index: usize,
    pub page_side: PageSide,
    pub is_first_page: bool,
    pub is_last_page: bool,
    pub start_system_index: usize,
    pub end_system_index_exclusive: usize,
    pub system_count: usize,
    pub usable_height_sp: f64,
    pub natural_height_sp: f64,
    pub natural_fill_ratio: f64,
    pub turn_candidate_after: Option<PageTurnRestCandidate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageBreakSolution {
    pub pages: Vec<PageBreakAssignment>,
    pub total_dp_cost: f64,
    pub physical_turn_count: usize,
    pub clean_turn_count: usize,
}

fn page_natural_height_sp(
    opt_systems: &[SystemStaffOptimization],
    start: usize,
    end: usize,
    is_first_page: bool,
    justify_cfg: &VerticalJustifyConfig,
) -> f64 {
    if start >= end {
        return 0.0;
    }
    let mut sum = 0.0;
    if is_first_page {
        sum += justify_cfg.title_gap.natural_sp;
    }
    for sys in &opt_systems[start..end] {
        sum += sys.natural_system_height_sp;
    }
    let gap_count = (end - start).saturating_sub(1);
    sum += gap_count as f64 * justify_cfg.system_gap.natural_sp;
    sum += justify_cfg.footnote_reserve_sp;
    sum
}

fn page_min_height_sp(
    opt_systems: &[SystemStaffOptimization],
    start: usize,
    end: usize,
    is_first_page: bool,
    justify_cfg: &VerticalJustifyConfig,
) -> f64 {
    if start >= end {
        return 0.0;
    }
    let mut sum = 0.0;
    if is_first_page {
        sum += justify_cfg.title_gap.min_sp;
    }
    for sys in &opt_systems[start..end] {
        sum += sys.staff_body_height_sp;
        let intra_units = if justify_cfg.intra_group_gap.natural_sp > EPSILON {
            sys.total_intra_gap_natural_sp / justify_cfg.intra_group_gap.natural_sp
        } else {
            0.0
        };
        let inter_units = if justify_cfg.inter_group_gap.natural_sp > EPSILON {
            sys.total_inter_gap_natural_sp / justify_cfg.inter_group_gap.natural_sp
        } else {
            0.0
        };
        sum += intra_units * justify_cfg.intra_group_gap.min_sp
            + inter_units * justify_cfg.inter_group_gap.min_sp;
    }
    let gap_count = (end - start).saturating_sub(1);
    sum += gap_count as f64 * justify_cfg.system_gap.min_sp;
    sum += justify_cfg.footnote_reserve_sp;
    sum
}

pub fn solve_page_break_dp(
    systems: &[SystemBreakSegment],
    opt_systems: &[SystemStaffOptimization],
    measures: &[MeasureCastoffMetric],
    staves: &[StaffDescriptor],
    geometry: &ScorePageGeometry,
    justify_cfg: &VerticalJustifyConfig,
    turn_prefs: &PageTurnRestPreferences,
    target_mode: PageTargetMode,
) -> Result<PageBreakSolution, CastoffSpecError> {
    if systems.is_empty() || systems.len() != opt_systems.len() {
        return Err(CastoffSpecError::NoFeasiblePageBreak);
    }
    geometry.validate()?;
    justify_cfg.validate()?;

    let s_count = systems.len();
    for idx in 0..opt_systems.len() {
        let usable = geometry.usable_height_sp(idx == 0);
        let single_min = page_min_height_sp(opt_systems, idx, idx + 1, idx == 0, justify_cfg);
        if single_min > usable + EPSILON {
            return Err(CastoffSpecError::OverfullSingleSystem {
                system_index: idx,
                needed_sp_x100: (single_min * 100.0).round() as i64,
                available_sp_x100: (usable * 100.0).round() as i64,
            });
        }
    }

    let max_pages = match target_mode {
        PageTargetMode::AutoOptimal => s_count,
        PageTargetMode::FixedPageCount(k) => {
            if k == 0 || k > s_count {
                return Err(CastoffSpecError::TargetPageCountUnfeasible {
                    target_pages: k,
                    system_count: s_count,
                });
            }
            k
        }
        PageTargetMode::MaxPageCount(k) => {
            if k == 0 {
                return Err(CastoffSpecError::TargetPageCountUnfeasible {
                    target_pages: 0,
                    system_count: s_count,
                });
            }
            k.min(s_count)
        }
    };

    let mut mandatory_page_break = vec![false; s_count];
    let mut forbidden_page_break = vec![false; s_count];
    for (idx, sys) in systems.iter().enumerate() {
        if idx + 1 == s_count {
            continue;
        }
        let last_m = &measures[sys.end_measure_exclusive - 1];
        match last_m.break_policy_after {
            ManualBreakPolicy::ForcePageBreakAfter => mandatory_page_break[idx] = true,
            ManualBreakPolicy::ForbidPageBreakAfter => forbidden_page_break[idx] = true,
            _ => {}
        }
    }

    let mut dp = vec![vec![LARGE_PENALTY; s_count + 1]; max_pages + 1];
    let mut prev: Vec<Vec<Option<usize>>> = vec![vec![None; s_count + 1]; max_pages + 1];
    dp[0][0] = 0.0;

    for p in 0..max_pages {
        let is_first_page = p == 0;
        let usable = geometry.usable_height_sp(is_first_page);
        let page_side = PageSide::from_page_index(p);
        for i in 0..s_count {
            if dp[p][i] >= LARGE_PENALTY * 0.5 {
                continue;
            }
            for j in (i + 1)..=s_count {
                let break_sys = j - 1;
                if j < s_count && forbidden_page_break[break_sys] {
                    continue;
                }
                let is_last_page = j == s_count;
                let nat_h = page_natural_height_sp(opt_systems, i, j, is_first_page, justify_cfg);
                let min_h = page_min_height_sp(opt_systems, i, j, is_first_page, justify_cfg);
                let overfull = min_h > usable + EPSILON;
                if overfull && j > i + 1 {
                    break;
                }

                let fill = if usable > EPSILON {
                    nat_h / usable
                } else {
                    1.0
                };
                let mut cost = 0.0;
                if overfull {
                    cost += turn_prefs.overfull_page_penalty * (1.0 + (min_h - usable) / usable);
                } else if is_last_page {
                    if fill < justify_cfg.last_page_justify_min_fill {
                        let gap = justify_cfg.last_page_justify_min_fill - fill;
                        cost += gap * gap * turn_prefs.sparse_last_page_weight;
                    }
                    if j - i == 1 && s_count > 2 {
                        cost += turn_prefs.orphan_last_page_penalty;
                    }
                } else {
                    let target = 0.94;
                    let delta = (target - fill).abs();
                    cost += delta * delta * turn_prefs.vertical_fill_weight;
                    if nat_h > usable {
                        let comp = (nat_h - usable) / usable;
                        cost += comp * comp * turn_prefs.vertical_fill_weight * 2.2;
                    }
                }

                if !is_last_page {
                    let vis_ids: Vec<u32> = opt_systems[break_sys]
                        .visible_staves
                        .iter()
                        .map(|v| v.staff_id)
                        .collect();
                    let cand = evaluate_page_turn_rest_candidate(
                        &systems[break_sys],
                        systems.get(j),
                        measures,
                        staves,
                        &vis_ids,
                        page_side,
                        turn_prefs,
                    );
                    cost += cand.turn_penalty;
                }

                let total = dp[p][i] + cost;
                if total + EPSILON < dp[p + 1][j] {
                    dp[p + 1][j] = total;
                    prev[p + 1][j] = Some(i);
                }

                if j < s_count && mandatory_page_break[break_sys] {
                    break;
                }
            }
        }
    }

    let chosen_pages = match target_mode {
        PageTargetMode::FixedPageCount(k) => {
            if dp[k][s_count] >= LARGE_PENALTY * 0.5 {
                return Err(CastoffSpecError::NoFeasiblePageBreak);
            }
            k
        }
        PageTargetMode::AutoOptimal | PageTargetMode::MaxPageCount(_) => {
            let mut best_k = None;
            let mut best_cost = LARGE_PENALTY;
            for k in 1..=max_pages {
                if dp[k][s_count] + EPSILON < best_cost {
                    best_cost = dp[k][s_count];
                    best_k = Some(k);
                }
            }
            best_k.ok_or(CastoffSpecError::NoFeasiblePageBreak)?
        }
    };

    let mut ranges = Vec::with_capacity(chosen_pages);
    let mut cur_s = s_count;
    for k in (1..=chosen_pages).rev() {
        let start = prev[k][cur_s].ok_or(CastoffSpecError::NoFeasiblePageBreak)?;
        ranges.push((start, cur_s));
        cur_s = start;
    }
    ranges.reverse();

    let mut pages = Vec::with_capacity(ranges.len());
    let mut physical_turn_count = 0usize;
    let mut clean_turn_count = 0usize;

    for (p_idx, (start_s, end_s)) in ranges.into_iter().enumerate() {
        let is_first = p_idx == 0;
        let is_last = p_idx + 1 == chosen_pages;
        let page_side = PageSide::from_page_index(p_idx);
        let usable = geometry.usable_height_sp(is_first);
        let nat_h = page_natural_height_sp(opt_systems, start_s, end_s, is_first, justify_cfg);
        let fill = if usable > EPSILON {
            nat_h / usable
        } else {
            1.0
        };
        let turn_after = if !is_last {
            let vis_ids: Vec<u32> = opt_systems[end_s - 1]
                .visible_staves
                .iter()
                .map(|v| v.staff_id)
                .collect();
            let cand = evaluate_page_turn_rest_candidate(
                &systems[end_s - 1],
                systems.get(end_s),
                measures,
                staves,
                &vis_ids,
                page_side,
                turn_prefs,
            );
            if cand.is_physical_turn {
                physical_turn_count += 1;
            }
            if cand.turn_quality_score >= 0.0 && !cand.has_cross_turn_tie {
                clean_turn_count += 1;
            }
            Some(cand)
        } else {
            None
        };

        pages.push(PageBreakAssignment {
            page_index: p_idx,
            page_side,
            is_first_page: is_first,
            is_last_page: is_last,
            start_system_index: start_s,
            end_system_index_exclusive: end_s,
            system_count: end_s - start_s,
            usable_height_sp: usable,
            natural_height_sp: nat_h,
            natural_fill_ratio: fill,
            turn_candidate_after: turn_after,
        });
    }

    Ok(PageBreakSolution {
        pages,
        total_dp_cost: dp[chosen_pages][s_count],
        physical_turn_count,
        clean_turn_count,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JustificationMode {
    FullJustified,
    ClampedAntiOverstretch,
    NaturalTopAligned,
    CompressedToFit,
    OverflowClamped,
}

impl JustificationMode {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::FullJustified => "全弹性两端对齐",
            Self::ClampedAntiOverstretch => "防过度拉伸钳位",
            Self::NaturalTopAligned => "自然顶对齐（末页防拉伸）",
            Self::CompressedToFit => "弹性压缩适配",
            Self::OverflowClamped => "版心溢出已钳位",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JustifiedStaffPosition {
    pub staff_id: u32,
    pub y_top_sp: f64,
    pub y_bottom_sp: f64,
    pub gap_below_sp: f64,
    pub gap_below_kind: Option<VerticalGapKind>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JustifiedSystemLayout {
    pub system_index: usize,
    pub y_top_sp: f64,
    pub y_bottom_sp: f64,
    pub rendered_height_sp: f64,
    pub gap_below_sp: f64,
    pub staves: Vec<JustifiedStaffPosition>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JustifiedPageLayout {
    pub page_index: usize,
    pub page_side: PageSide,
    pub is_first_page: bool,
    pub is_last_page: bool,
    pub mode: JustificationMode,
    pub usable_height_sp: f64,
    pub natural_height_sp: f64,
    pub final_height_sp: f64,
    pub fill_ratio: f64,
    pub effective_stretch_ratio: f64,
    pub anti_overstretch_triggered: bool,
    pub title_gap_sp: f64,
    pub footnote_reserve_sp: f64,
    pub residual_slack_sp: f64,
    pub left_margin_mm: f64,
    pub right_margin_mm: f64,
    pub systems: Vec<JustifiedSystemLayout>,
}

fn distribute_positive_delta(
    values: &mut [f64],
    capacities: &[f64],
    weights: &[f64],
    delta_sp: f64,
) -> f64 {
    if delta_sp <= EPSILON || values.is_empty() {
        return 0.0;
    }
    let mut remaining = delta_sp;
    let mut active: Vec<bool> = capacities.iter().map(|c| *c > EPSILON).collect();

    for _ in 0..8 {
        if remaining <= EPSILON {
            break;
        }
        let mut weight_sum = 0.0;
        for (idx, is_act) in active.iter().enumerate() {
            if *is_act {
                weight_sum += weights[idx];
            }
        }
        if weight_sum <= EPSILON {
            break;
        }
        let mut saturated_any = false;
        let mut consumed = 0.0;
        for idx in 0..values.len() {
            if !active[idx] {
                continue;
            }
            let share = remaining * (weights[idx] / weight_sum);
            let used_cap = values[idx];
            let room = (capacities[idx] - used_cap).max(0.0);
            if share >= room - EPSILON {
                values[idx] += room;
                consumed += room;
                active[idx] = false;
                saturated_any = true;
            } else {
                values[idx] += share;
                consumed += share;
            }
        }
        remaining = (remaining - consumed).max(0.0);
        if !saturated_any {
            break;
        }
    }
    delta_sp - remaining
}

pub fn justify_page_vertical(
    assignment: &PageBreakAssignment,
    opt_systems: &[SystemStaffOptimization],
    geometry: &ScorePageGeometry,
    cfg: &VerticalJustifyConfig,
) -> Result<JustifiedPageLayout, CastoffSpecError> {
    cfg.validate()?;
    geometry.validate()?;

    let start = assignment.start_system_index;
    let end = assignment.end_system_index_exclusive;
    if start >= end || end > opt_systems.len() {
        return Err(CastoffSpecError::InvalidBreakRange { start, end });
    }

    let slice = &opt_systems[start..end];
    let sys_count = slice.len();
    let gap_count = sys_count.saturating_sub(1);
    let usable = assignment.usable_height_sp;
    let natural = assignment.natural_height_sp;
    let fill_ratio = if usable > EPSILON {
        natural / usable
    } else {
        1.0
    };

    let mut title_gap_sp = if assignment.is_first_page {
        cfg.title_gap.natural_sp
    } else {
        0.0
    };
    let mut sys_gaps = vec![cfg.system_gap.natural_sp; gap_count];
    let mut intra_adds: Vec<Vec<f64>> = slice
        .iter()
        .map(|s| {
            let n = s.visible_staves.len().saturating_sub(1);
            vec![0.0; n]
        })
        .collect();

    let min_fill = if assignment.is_last_page {
        cfg.last_page_justify_min_fill
    } else {
        cfg.normal_page_justify_min_fill
    };
    let max_stretch_factor = if assignment.is_last_page {
        cfg.last_page_max_stretch_factor
    } else {
        cfg.normal_page_max_stretch_factor
    };

    let mode;
    let mut anti_overstretch_triggered = false;

    if natural < usable - EPSILON {
        if fill_ratio < min_fill {
            mode = JustificationMode::NaturalTopAligned;
            anti_overstretch_triggered = true;
        } else {
            let raw_slack = usable - natural;
            let capped_max_final = natural * max_stretch_factor;
            let allowed_slack = if natural + raw_slack > capped_max_final + EPSILON {
                anti_overstretch_triggered = true;
                (capped_max_final - natural).max(0.0)
            } else {
                raw_slack
            };

            let mut remaining = allowed_slack;

            if gap_count > 0 || assignment.is_first_page {
                let mut stage1_adds = vec![0.0; gap_count + usize::from(assignment.is_first_page)];
                let mut stage1_caps = Vec::with_capacity(stage1_adds.len());
                let mut stage1_weights = Vec::with_capacity(stage1_adds.len());
                for _ in 0..gap_count {
                    stage1_caps.push(cfg.system_gap.stretch_capacity_sp());
                    stage1_weights.push(cfg.system_gap.elastic_weight);
                }
                if assignment.is_first_page {
                    stage1_caps.push(cfg.title_gap.stretch_capacity_sp());
                    stage1_weights.push(cfg.title_gap.elastic_weight);
                }
                let used1 = distribute_positive_delta(
                    &mut stage1_adds,
                    &stage1_caps,
                    &stage1_weights,
                    remaining,
                );
                for g_idx in 0..gap_count {
                    sys_gaps[g_idx] += stage1_adds[g_idx];
                }
                if assignment.is_first_page {
                    title_gap_sp += stage1_adds[gap_count];
                }
                remaining = (remaining - used1).max(0.0);
            }

            if cfg.enable_inter_staff_stretch && remaining > EPSILON {
                let staff_budget = remaining * cfg.staff_stretch_share_after_system_saturated;
                let mut flat_adds = Vec::new();
                let mut flat_caps = Vec::new();
                let mut flat_weights = Vec::new();
                let mut index_map = Vec::new();

                for (local_s, sys_opt) in slice.iter().enumerate() {
                    for (slot_idx, pair) in sys_opt.visible_staves.windows(2).enumerate() {
                        let same_group =
                            pair[0].group_id.is_some() && pair[0].group_id == pair[1].group_id;
                        let spec = if same_group {
                            &cfg.intra_group_gap
                        } else {
                            &cfg.inter_group_gap
                        };
                        flat_adds.push(0.0);
                        flat_caps.push(spec.stretch_capacity_sp());
                        flat_weights.push(spec.elastic_weight);
                        index_map.push((local_s, slot_idx));
                    }
                }
                if !flat_adds.is_empty() {
                    let used2 = distribute_positive_delta(
                        &mut flat_adds,
                        &flat_caps,
                        &flat_weights,
                        staff_budget,
                    );
                    for ((ls, si), add) in index_map.into_iter().zip(flat_adds.into_iter()) {
                        intra_adds[ls][si] += add;
                    }
                    remaining = (remaining - used2).max(0.0);
                }
            }

            mode = if anti_overstretch_triggered || remaining > 0.5 {
                JustificationMode::ClampedAntiOverstretch
            } else {
                JustificationMode::FullJustified
            };
        }
    } else if natural > usable + EPSILON {
        let deficit = natural - usable;
        let mut comp_adds = Vec::new();
        let mut comp_caps = Vec::new();
        let mut comp_weights = Vec::new();
        enum CompTarget {
            Title,
            SysGap(usize),
            StaffGap(usize, usize),
        }
        let mut targets = Vec::new();

        if assignment.is_first_page {
            comp_adds.push(0.0);
            comp_caps.push(cfg.title_gap.compress_capacity_sp());
            comp_weights.push(1.0 / cfg.title_gap.elastic_weight);
            targets.push(CompTarget::Title);
        }
        for g_idx in 0..gap_count {
            comp_adds.push(0.0);
            comp_caps.push(cfg.system_gap.compress_capacity_sp());
            comp_weights.push(1.0 / cfg.system_gap.elastic_weight);
            targets.push(CompTarget::SysGap(g_idx));
        }
        for (local_s, sys_opt) in slice.iter().enumerate() {
            for (slot_idx, pair) in sys_opt.visible_staves.windows(2).enumerate() {
                let same_group = pair[0].group_id.is_some() && pair[0].group_id == pair[1].group_id;
                let spec = if same_group {
                    &cfg.intra_group_gap
                } else {
                    &cfg.inter_group_gap
                };
                comp_adds.push(0.0);
                comp_caps.push(spec.compress_capacity_sp());
                comp_weights.push(1.0 / spec.elastic_weight);
                targets.push(CompTarget::StaffGap(local_s, slot_idx));
            }
        }

        let reduced = distribute_positive_delta(&mut comp_adds, &comp_caps, &comp_weights, deficit);
        for (target, amount) in targets.into_iter().zip(comp_adds.into_iter()) {
            match target {
                CompTarget::Title => {
                    title_gap_sp = (title_gap_sp - amount).max(cfg.title_gap.min_sp)
                }
                CompTarget::SysGap(g_idx) => {
                    sys_gaps[g_idx] = (sys_gaps[g_idx] - amount).max(cfg.system_gap.min_sp);
                }
                CompTarget::StaffGap(ls, si) => {
                    intra_adds[ls][si] -= amount;
                }
            }
        }
        mode = if reduced + 0.5 >= deficit {
            JustificationMode::CompressedToFit
        } else {
            JustificationMode::OverflowClamped
        };
    } else {
        mode = JustificationMode::FullJustified;
    }

    let mut cursor_y = title_gap_sp;
    let mut justified_systems = Vec::with_capacity(sys_count);

    for (local_s, sys_opt) in slice.iter().enumerate() {
        let sys_top = cursor_y;
        let mut staff_y = sys_top;
        let mut staff_positions = Vec::with_capacity(sys_opt.visible_staves.len());

        for (slot_idx, slot) in sys_opt.visible_staves.iter().enumerate() {
            let st_top = staff_y;
            let st_bot = st_top + slot.effective_height_sp;
            let (gap_below, gap_kind) = if slot_idx + 1 < sys_opt.visible_staves.len() {
                let next_slot = &sys_opt.visible_staves[slot_idx + 1];
                let same_group = slot.group_id.is_some() && slot.group_id == next_slot.group_id;
                let spec = if same_group {
                    &cfg.intra_group_gap
                } else {
                    &cfg.inter_group_gap
                };
                let kind = if same_group {
                    VerticalGapKind::IntraGroupStaff
                } else {
                    VerticalGapKind::InterGroupStaff
                };
                let g = (spec.natural_sp + intra_adds[local_s][slot_idx]).max(spec.min_sp);
                (g, Some(kind))
            } else {
                (0.0, None)
            };
            staff_positions.push(JustifiedStaffPosition {
                staff_id: slot.staff_id,
                y_top_sp: st_top,
                y_bottom_sp: st_bot,
                gap_below_sp: gap_below,
                gap_below_kind: gap_kind,
            });
            staff_y = st_bot + gap_below;
        }

        let sys_bot = staff_positions
            .last()
            .map(|p| p.y_bottom_sp)
            .unwrap_or(sys_top);
        let gap_below_sys = if local_s < gap_count {
            sys_gaps[local_s]
        } else {
            0.0
        };
        justified_systems.push(JustifiedSystemLayout {
            system_index: sys_opt.system_index,
            y_top_sp: sys_top,
            y_bottom_sp: sys_bot,
            rendered_height_sp: sys_bot - sys_top,
            gap_below_sp: gap_below_sys,
            staves: staff_positions,
        });
        cursor_y = sys_bot + gap_below_sys;
    }

    let final_height = cursor_y + cfg.footnote_reserve_sp;
    let effective_stretch_ratio = if natural > EPSILON {
        final_height / natural
    } else {
        1.0
    };
    let residual_slack = (usable - final_height).max(0.0);

    Ok(JustifiedPageLayout {
        page_index: assignment.page_index,
        page_side: assignment.page_side,
        is_first_page: assignment.is_first_page,
        is_last_page: assignment.is_last_page,
        mode,
        usable_height_sp: usable,
        natural_height_sp: natural,
        final_height_sp: final_height,
        fill_ratio,
        effective_stretch_ratio,
        anti_overstretch_triggered,
        title_gap_sp,
        footnote_reserve_sp: cfg.footnote_reserve_sp,
        residual_slack_sp: residual_slack,
        left_margin_mm: geometry.left_margin_mm_for_page(assignment.page_index),
        right_margin_mm: geometry.right_margin_mm_for_page(assignment.page_index),
        systems: justified_systems,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreCastoffPipelineConfig {
    pub geometry: ScorePageGeometry,
    pub castoff_weights: CastoffPenaltyWeights,
    pub empty_hide_rules: EmptyStaffHideRules,
    pub justify_config: VerticalJustifyConfig,
    pub page_turn_preferences: PageTurnRestPreferences,
    pub page_target_mode: PageTargetMode,
}

impl Default for ScoreCastoffPipelineConfig {
    fn default() -> Self {
        Self {
            geometry: ScorePageGeometry::from_preset(
                ScorePaperPreset::A4,
                PageOrientation::Portrait,
            ),
            castoff_weights: CastoffPenaltyWeights::default(),
            empty_hide_rules: EmptyStaffHideRules::default(),
            justify_config: VerticalJustifyConfig::default(),
            page_turn_preferences: PageTurnRestPreferences::default(),
            page_target_mode: PageTargetMode::AutoOptimal,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreCastoffPlan {
    pub castoff: CastoffSolution,
    pub system_optimizations: Vec<SystemStaffOptimization>,
    pub page_breaks: PageBreakSolution,
    pub pages: Vec<JustifiedPageLayout>,
    pub total_hidden_staff_slots: usize,
    pub total_height_saved_sp: f64,
    pub fingerprint_fnv1a64: u64,
}

pub fn run_castoff_and_justify_pipeline(
    measures: &[MeasureCastoffMetric],
    staves: &[StaffDescriptor],
    groups: &[StaffGroupRule],
    config: &ScoreCastoffPipelineConfig,
) -> Result<ScoreCastoffPlan, CastoffSpecError> {
    validate_staff_catalog_and_groups(staves, groups)?;
    let castoff = solve_system_castoff_dp(measures, &config.geometry, &config.castoff_weights)?;

    let mut system_optimizations = Vec::with_capacity(castoff.systems.len());
    let mut total_hidden_slots = 0usize;
    let mut total_saved_sp = 0.0;

    for sys in &castoff.systems {
        let opt = optimize_system_staff_visibility(
            sys,
            measures,
            staves,
            groups,
            &config.empty_hide_rules,
            &config.justify_config,
        )?;
        total_hidden_slots += opt.hidden_staff_ids.len();
        total_saved_sp += opt.empty_hide_savings_sp;
        system_optimizations.push(opt);
    }

    let page_breaks = solve_page_break_dp(
        &castoff.systems,
        &system_optimizations,
        measures,
        staves,
        &config.geometry,
        &config.justify_config,
        &config.page_turn_preferences,
        config.page_target_mode,
    )?;

    let mut pages = Vec::with_capacity(page_breaks.pages.len());
    for assignment in &page_breaks.pages {
        let justified = justify_page_vertical(
            assignment,
            &system_optimizations,
            &config.geometry,
            &config.justify_config,
        )?;
        pages.push(justified);
    }

    let mut plan = ScoreCastoffPlan {
        castoff,
        system_optimizations,
        page_breaks,
        pages,
        total_hidden_staff_slots: total_hidden_slots,
        total_height_saved_sp: total_saved_sp,
        fingerprint_fnv1a64: 0,
    };
    audit_castoff_plan(&plan, measures.len(), &config.justify_config)?;
    plan.fingerprint_fnv1a64 = compute_plan_fingerprint(&plan);
    Ok(plan)
}

pub fn audit_castoff_plan(
    plan: &ScoreCastoffPlan,
    expected_measure_count: usize,
    justify_cfg: &VerticalJustifyConfig,
) -> Result<(), CastoffSpecError> {
    if plan.castoff.systems.is_empty() || plan.pages.is_empty() {
        return Err(CastoffSpecError::PlanAuditFailed {
            reason: "谱行或页面集合为空".to_string(),
        });
    }

    let mut cursor = 0usize;
    for (idx, sys) in plan.castoff.systems.iter().enumerate() {
        if sys.system_index != idx {
            return Err(CastoffSpecError::PlanAuditFailed {
                reason: format!("谱行索引不连续：期望 {idx}，实际 {}", sys.system_index),
            });
        }
        if sys.start_measure != cursor || sys.end_measure_exclusive <= sys.start_measure {
            return Err(CastoffSpecError::PlanAuditFailed {
                reason: format!("第 {idx} 行小节区间不连续或为空"),
            });
        }
        cursor = sys.end_measure_exclusive;
    }
    if cursor != expected_measure_count {
        return Err(CastoffSpecError::PlanAuditFailed {
            reason: format!("小节覆盖不完整：覆盖 {cursor}，总计 {expected_measure_count}"),
        });
    }

    for (p_idx, page) in plan.pages.iter().enumerate() {
        if page.page_index != p_idx {
            return Err(CastoffSpecError::PlanAuditFailed {
                reason: format!("页索引不连续：期望 {p_idx}，实际 {}", page.page_index),
            });
        }
        let max_cap = if page.is_last_page {
            justify_cfg.last_page_max_stretch_factor + 0.02
        } else {
            justify_cfg.normal_page_max_stretch_factor + 0.02
        };
        if page.effective_stretch_ratio > max_cap {
            return Err(CastoffSpecError::PlanAuditFailed {
                reason: format!(
                    "第 {p_idx} 页垂直拉伸系数超出上限：{:.3} > {:.3}",
                    page.effective_stretch_ratio, max_cap
                ),
            });
        }
        let mut prev_sys_bottom = 0.0f64;
        for sys in &page.systems {
            if sys.y_top_sp + EPSILON < prev_sys_bottom {
                return Err(CastoffSpecError::PlanAuditFailed {
                    reason: format!("第 {p_idx} 页内存在谱行垂直重叠"),
                });
            }
            let mut prev_st_bottom = sys.y_top_sp;
            for st in &sys.staves {
                if st.y_top_sp + EPSILON < prev_st_bottom {
                    return Err(CastoffSpecError::PlanAuditFailed {
                        reason: format!(
                            "第 {p_idx} 页第 {} 行内存在谱表垂直重叠",
                            sys.system_index
                        ),
                    });
                }
                prev_st_bottom = st.y_bottom_sp;
            }
            prev_sys_bottom = sys.y_bottom_sp;
        }
    }

    Ok(())
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    for b in value.to_le_bytes() {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

pub fn compute_plan_fingerprint(plan: &ScoreCastoffPlan) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update_u64(&mut hash, plan.castoff.systems.len() as u64);
    fnv1a_update_u64(&mut hash, plan.pages.len() as u64);
    for sys in &plan.castoff.systems {
        fnv1a_update_u64(&mut hash, sys.start_measure as u64);
        fnv1a_update_u64(&mut hash, sys.end_measure_exclusive as u64);
        fnv1a_update_u64(
            &mut hash,
            (sys.horizontal_fit.stretch_ratio * 10_000.0).round() as u64,
        );
    }
    for opt in &plan.system_optimizations {
        fnv1a_update_u64(&mut hash, opt.visible_staves.len() as u64);
        for st in &opt.visible_staves {
            fnv1a_update_u64(&mut hash, u64::from(st.staff_id));
        }
    }
    for page in &plan.pages {
        fnv1a_update_u64(&mut hash, page.systems.len() as u64);
        fnv1a_update_u64(&mut hash, (page.final_height_sp * 100.0).round() as u64);
        fnv1a_update_u64(
            &mut hash,
            (page.effective_stretch_ratio * 10_000.0).round() as u64,
        );
    }
    hash
}

pub fn format_plan_summary_zh(plan: &ScoreCastoffPlan) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "乐谱分页分行结果：共 {} 页，{} 个谱行，隐藏空谱表槽位 {} 处，节省高度 {:.2} sp，指纹 {:016x}\n",
        plan.pages.len(),
        plan.castoff.systems.len(),
        plan.total_hidden_staff_slots,
        plan.total_height_saved_sp,
        plan.fingerprint_fnv1a64
    ));
    for page in &plan.pages {
        out.push_str(&format!(
            "  第 {} 页 [{}]：{} 行，自然高度 {:.2}/{:.2} sp，最终 {:.2} sp，拉伸比 {:.3}，模式：{}\n",
            page.page_index + 1,
            page.page_side.display_name_zh(),
            page.systems.len(),
            page.natural_height_sp,
            page.usable_height_sp,
            page.final_height_sp,
            page.effective_stretch_ratio,
            page.mode.display_name_zh()
        ));
    }
    out
}

#[cfg(test)]
mod tests;
