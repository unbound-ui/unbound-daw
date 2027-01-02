use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_CUE_NOTE_SCALE: f64 = 0.66;
const DEFAULT_GRACE_NOTE_SCALE: f64 = 0.60;
const DEFAULT_OSSIA_STAFF_SCALE: f64 = 0.66;
const DEFAULT_CUE_CLEF_SCALE: f64 = 0.75;
const DEFAULT_CUE_ACCIDENTAL_SCALE: f64 = 0.68;
const DEFAULT_CUE_ARTICULATION_SCALE: f64 = 0.70;
const DEFAULT_STAFF_SPACE_MM: f64 = 1.75;
const DEFAULT_NOTEHEAD_WIDTH_SP: f64 = 1.18;
const DEFAULT_NOTEHEAD_HEIGHT_SP: f64 = 0.96;
const DEFAULT_STEM_LENGTH_SP: f64 = 3.50;
const DEFAULT_STEM_THICKNESS_SP: f64 = 0.12;
const DEFAULT_BEAM_THICKNESS_SP: f64 = 0.50;
const DEFAULT_BEAM_GAP_SP: f64 = 0.25;
const DEFAULT_STAFF_LINE_THICKNESS_SP: f64 = 0.13;
const DEFAULT_ACCIDENTAL_STEP_SP: f64 = 1.05;
const DEFAULT_CLEF_HEIGHT_SP: f64 = 4.00;
const DEFAULT_MIN_OSSIA_HOST_GAP_SP: f64 = 2.20;
const DEFAULT_PREFERRED_OSSIA_HOST_GAP_SP: f64 = 3.50;
const DEFAULT_OSSIA_LABEL_GAP_SP: f64 = 0.75;
const DEFAULT_MIN_CUE_REST_CLEARANCE_SP: f64 = 0.60;
const DEFAULT_INTER_OSSIA_GAP_SP: f64 = 1.80;

const MIN_CUE_SCALE: f64 = 0.50;
const MAX_CUE_SCALE: f64 = 0.85;
const MIN_GRACE_SCALE: f64 = 0.45;
const MAX_GRACE_SCALE: f64 = 0.75;
const MIN_OSSIA_SCALE: f64 = 0.50;
const MAX_OSSIA_SCALE: f64 = 0.85;
const MIN_CLEF_SCALE: f64 = 0.55;
const MAX_CLEF_SCALE: f64 = 0.90;
const MIN_ACCIDENTAL_SCALE: f64 = 0.50;
const MAX_ACCIDENTAL_SCALE: f64 = 0.85;
const MIN_ARTICULATION_SCALE: f64 = 0.50;
const MAX_ARTICULATION_SCALE: f64 = 0.90;
const MIN_STAFF_SPACE_MM: f64 = 0.80;
const MAX_STAFF_SPACE_MM: f64 = 3.50;
const MIN_STEM_THICKNESS_FLOOR_SP: f64 = 0.085;
const MIN_BEAM_THICKNESS_FLOOR_SP: f64 = 0.34;
const MIN_STAFF_LINE_FLOOR_SP: f64 = 0.095;
const MIN_OSSIA_GAP_LIMIT_SP: f64 = 1.00;
const MAX_OSSIA_GAP_LIMIT_SP: f64 = 12.00;
const MIN_LABEL_GAP_SP: f64 = 0.20;
const MAX_LABEL_GAP_SP: f64 = 3.00;
const MIN_REST_CLEARANCE_SP: f64 = 0.20;
const MAX_REST_CLEARANCE_SP: f64 = 3.00;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueOssiaScaleTarget {
    CueNote,
    GraceNote,
    OssiaStaff,
    CueClef,
    CueAccidental,
    CueArticulation,
}

impl CueOssiaScaleTarget {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CueNote => "提示小音符",
            Self::GraceNote => "装饰小音符",
            Self::OssiaStaff => "备选谱表",
            Self::CueClef => "提示谱号",
            Self::CueAccidental => "提示临时记号",
            Self::CueArticulation => "提示奏法记号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueKind {
    InstrumentalEntry,
    VocalEntry,
    RhythmicCue,
    SmallSoloOverlay,
    EditorialHint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueVisibilityMode {
    AutoScoreAndPart,
    PartsOnly,
    FullScoreOnly,
    AlwaysVisible,
    AlwaysHidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueRestSuppressionPolicy {
    KeepFullBarRestBeneath,
    OffsetRestAwayFromCue,
    HideUnderlyingRest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OssiaKind {
    AlternatePassage,
    SimplifiedVersion,
    CadenzaOption,
    HistoricalEdition,
    FingeringOrVoicing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OssiaPlacement {
    AboveHost,
    BelowHost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OssiaVisibilityMode {
    AutoWhenNonEmpty,
    AlwaysVisible,
    PartsOnly,
    FullScoreOnly,
    CollapsedHidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OssiaStaffSizePreset {
    Compact55,
    Standard66,
    Prominent75,
    CustomBasisPoints(u16),
}

impl OssiaStaffSizePreset {
    pub fn to_ratio(self) -> f64 {
        match self {
            Self::Compact55 => 0.55,
            Self::Standard66 => 0.66,
            Self::Prominent75 => 0.75,
            Self::CustomBasisPoints(bp) => (bp as f64) / 10000.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OssiaBracketStyle {
    None,
    ThinBrace,
    SquareBracket,
    ShortVerticalBar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OssiaLabelPlacement {
    LeftOfOpeningBar,
    AboveOpeningBar,
    InlinePrefix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutputTargetKind {
    FullScore,
    ExtractedPart,
    CondensedScore,
    LeadSheet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnchorAlignmentMode {
    ExactTick,
    SnapToBarline,
    SnapToBeat,
    CenteredInMeasure,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CueOssiaLayoutError {
    InvalidScaleRatio {
        target: CueOssiaScaleTarget,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidStaffSpaceMm {
        value: f64,
    },
    InvalidStaffLines {
        count: u8,
    },
    InvalidBarRange {
        start_bar: u32,
        end_bar: u32,
    },
    InvalidTickRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidGapSp {
        label: String,
        value: f64,
        min: f64,
        max: f64,
    },
    DuplicateCueId {
        cue_id: String,
    },
    CueNotFound {
        cue_id: String,
    },
    DuplicateOssiaId {
        ossia_id: String,
    },
    OssiaNotFound {
        ossia_id: String,
    },
    HostStaffNotFound {
        staff_id: String,
    },
    EmptyStaffId,
    EmptyCueId,
    EmptyCueSourceName {
        cue_id: String,
    },
    EmptyOssiaId,
    EmptyOssiaLabel {
        ossia_id: String,
    },
    NonFiniteMetric {
        field: String,
    },
    InvalidGapHierarchy {
        min_gap_sp: f64,
        preferred_gap_sp: f64,
    },
    EmptySystems,
}

impl fmt::Display for CueOssiaLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidScaleRatio {
                target,
                value,
                min,
                max,
            } => write!(
                f,
                "{}缩放比例无效：{value:.3}，允许范围为 {min:.2}..={max:.2}",
                target.label_zh()
            ),
            Self::InvalidStaffSpaceMm { value } => write!(
                f,
                "谱线间距物理尺寸无效：{value:.3} 毫米，允许范围为 {MIN_STAFF_SPACE_MM:.2}..={MAX_STAFF_SPACE_MM:.2} 毫米"
            ),
            Self::InvalidStaffLines { count } => {
                write!(f, "谱表线数无效：{count}，允许范围为 1..=6")
            }
            Self::InvalidBarRange { start_bar, end_bar } => {
                write!(
                    f,
                    "小节区间无效：起始小节 {start_bar} 大于结束小节 {end_bar}"
                )
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "时间刻度区间无效：起始 {start_tick} 不得大于或等于结束 {end_tick}"
                )
            }
            Self::InvalidGapSp {
                label,
                value,
                min,
                max,
            } => write!(
                f,
                "{label}间距无效：{value:.3} 线距，允许范围为 {min:.2}..={max:.2} 线距"
            ),
            Self::DuplicateCueId { cue_id } => write!(f, "提示音符段落标识重复：{cue_id}"),
            Self::CueNotFound { cue_id } => write!(f, "未找到提示音符段落：{cue_id}"),
            Self::DuplicateOssiaId { ossia_id } => write!(f, "备选谱表标识重复：{ossia_id}"),
            Self::OssiaNotFound { ossia_id } => write!(f, "未找到备选谱表：{ossia_id}"),
            Self::HostStaffNotFound { staff_id } => write!(f, "未找到宿主谱表：{staff_id}"),
            Self::EmptyStaffId => write!(f, "宿主谱表标识不能为空"),
            Self::EmptyCueId => write!(f, "提示音符段落标识不能为空"),
            Self::EmptyCueSourceName { cue_id } => {
                write!(f, "提示音符段落 {cue_id} 缺少来源乐器名称")
            }
            Self::EmptyOssiaId => write!(f, "备选谱表标识不能为空"),
            Self::EmptyOssiaLabel { ossia_id } => {
                write!(f, "备选谱表 {ossia_id} 缺少显示标签")
            }
            Self::NonFiniteMetric { field } => write!(f, "排版度量字段存在非有限数值：{field}"),
            Self::InvalidGapHierarchy {
                min_gap_sp,
                preferred_gap_sp,
            } => write!(
                f,
                "备选谱表最小间距 {min_gap_sp:.2} 大于推荐间距 {preferred_gap_sp:.2}"
            ),
            Self::EmptySystems => write!(f, "分页谱行集合不能为空"),
        }
    }
}

impl Error for CueOssiaLayoutError {}

#[derive(Debug, Clone, PartialEq)]
pub struct CueOssiaScaleSpec {
    pub cue_note_scale: f64,
    pub grace_note_scale: f64,
    pub ossia_staff_scale: f64,
    pub cue_clef_scale: f64,
    pub cue_accidental_scale: f64,
    pub cue_articulation_scale: f64,
    pub staff_space_mm: f64,
    pub base_notehead_width_sp: f64,
    pub base_notehead_height_sp: f64,
    pub base_stem_length_sp: f64,
    pub base_stem_thickness_sp: f64,
    pub base_beam_thickness_sp: f64,
    pub base_beam_gap_sp: f64,
    pub base_staff_line_thickness_sp: f64,
    pub base_accidental_step_sp: f64,
    pub base_clef_height_sp: f64,
    pub min_ossia_host_gap_sp: f64,
    pub preferred_ossia_host_gap_sp: f64,
    pub inter_ossia_gap_sp: f64,
    pub ossia_label_gap_sp: f64,
    pub min_cue_rest_clearance_sp: f64,
}

impl Default for CueOssiaScaleSpec {
    fn default() -> Self {
        Self::standard()
    }
}

impl CueOssiaScaleSpec {
    pub fn standard() -> Self {
        Self {
            cue_note_scale: DEFAULT_CUE_NOTE_SCALE,
            grace_note_scale: DEFAULT_GRACE_NOTE_SCALE,
            ossia_staff_scale: DEFAULT_OSSIA_STAFF_SCALE,
            cue_clef_scale: DEFAULT_CUE_CLEF_SCALE,
            cue_accidental_scale: DEFAULT_CUE_ACCIDENTAL_SCALE,
            cue_articulation_scale: DEFAULT_CUE_ARTICULATION_SCALE,
            staff_space_mm: DEFAULT_STAFF_SPACE_MM,
            base_notehead_width_sp: DEFAULT_NOTEHEAD_WIDTH_SP,
            base_notehead_height_sp: DEFAULT_NOTEHEAD_HEIGHT_SP,
            base_stem_length_sp: DEFAULT_STEM_LENGTH_SP,
            base_stem_thickness_sp: DEFAULT_STEM_THICKNESS_SP,
            base_beam_thickness_sp: DEFAULT_BEAM_THICKNESS_SP,
            base_beam_gap_sp: DEFAULT_BEAM_GAP_SP,
            base_staff_line_thickness_sp: DEFAULT_STAFF_LINE_THICKNESS_SP,
            base_accidental_step_sp: DEFAULT_ACCIDENTAL_STEP_SP,
            base_clef_height_sp: DEFAULT_CLEF_HEIGHT_SP,
            min_ossia_host_gap_sp: DEFAULT_MIN_OSSIA_HOST_GAP_SP,
            preferred_ossia_host_gap_sp: DEFAULT_PREFERRED_OSSIA_HOST_GAP_SP,
            inter_ossia_gap_sp: DEFAULT_INTER_OSSIA_GAP_SP,
            ossia_label_gap_sp: DEFAULT_OSSIA_LABEL_GAP_SP,
            min_cue_rest_clearance_sp: DEFAULT_MIN_CUE_REST_CLEARANCE_SP,
        }
    }

    pub fn validate(&self) -> Result<(), CueOssiaLayoutError> {
        check_scale(
            CueOssiaScaleTarget::CueNote,
            self.cue_note_scale,
            MIN_CUE_SCALE,
            MAX_CUE_SCALE,
        )?;
        check_scale(
            CueOssiaScaleTarget::GraceNote,
            self.grace_note_scale,
            MIN_GRACE_SCALE,
            MAX_GRACE_SCALE,
        )?;
        check_scale(
            CueOssiaScaleTarget::OssiaStaff,
            self.ossia_staff_scale,
            MIN_OSSIA_SCALE,
            MAX_OSSIA_SCALE,
        )?;
        check_scale(
            CueOssiaScaleTarget::CueClef,
            self.cue_clef_scale,
            MIN_CLEF_SCALE,
            MAX_CLEF_SCALE,
        )?;
        check_scale(
            CueOssiaScaleTarget::CueAccidental,
            self.cue_accidental_scale,
            MIN_ACCIDENTAL_SCALE,
            MAX_ACCIDENTAL_SCALE,
        )?;
        check_scale(
            CueOssiaScaleTarget::CueArticulation,
            self.cue_articulation_scale,
            MIN_ARTICULATION_SCALE,
            MAX_ARTICULATION_SCALE,
        )?;
        if !self.staff_space_mm.is_finite()
            || self.staff_space_mm < MIN_STAFF_SPACE_MM
            || self.staff_space_mm > MAX_STAFF_SPACE_MM
        {
            return Err(CueOssiaLayoutError::InvalidStaffSpaceMm {
                value: self.staff_space_mm,
            });
        }
        check_positive_finite("基准符头宽度", self.base_notehead_width_sp)?;
        check_positive_finite("基准符头高度", self.base_notehead_height_sp)?;
        check_positive_finite("基准符干长度", self.base_stem_length_sp)?;
        check_positive_finite("基准符干粗细", self.base_stem_thickness_sp)?;
        check_positive_finite("基准符杠厚度", self.base_beam_thickness_sp)?;
        check_positive_finite("基准符杠间距", self.base_beam_gap_sp)?;
        check_positive_finite("基准谱线粗细", self.base_staff_line_thickness_sp)?;
        check_positive_finite("基准临时记号步进", self.base_accidental_step_sp)?;
        check_positive_finite("基准谱号高度", self.base_clef_height_sp)?;
        check_gap(
            "备选谱表最小间距",
            self.min_ossia_host_gap_sp,
            MIN_OSSIA_GAP_LIMIT_SP,
            MAX_OSSIA_GAP_LIMIT_SP,
        )?;
        check_gap(
            "备选谱表推荐间距",
            self.preferred_ossia_host_gap_sp,
            MIN_OSSIA_GAP_LIMIT_SP,
            MAX_OSSIA_GAP_LIMIT_SP,
        )?;
        if self.min_ossia_host_gap_sp > self.preferred_ossia_host_gap_sp {
            return Err(CueOssiaLayoutError::InvalidGapHierarchy {
                min_gap_sp: self.min_ossia_host_gap_sp,
                preferred_gap_sp: self.preferred_ossia_host_gap_sp,
            });
        }
        check_gap(
            "备选谱表间垂直间距",
            self.inter_ossia_gap_sp,
            MIN_OSSIA_GAP_LIMIT_SP,
            MAX_OSSIA_GAP_LIMIT_SP,
        )?;
        check_gap(
            "备选谱表标签间距",
            self.ossia_label_gap_sp,
            MIN_LABEL_GAP_SP,
            MAX_LABEL_GAP_SP,
        )?;
        check_gap(
            "提示音符与休止符避让间距",
            self.min_cue_rest_clearance_sp,
            MIN_REST_CLEARANCE_SP,
            MAX_REST_CLEARANCE_SP,
        )?;
        Ok(())
    }
}

fn check_scale(
    target: CueOssiaScaleTarget,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), CueOssiaLayoutError> {
    if !value.is_finite() || value < min || value > max {
        return Err(CueOssiaLayoutError::InvalidScaleRatio {
            target,
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn check_gap(label: &str, value: f64, min: f64, max: f64) -> Result<(), CueOssiaLayoutError> {
    if !value.is_finite() || value < min || value > max {
        return Err(CueOssiaLayoutError::InvalidGapSp {
            label: label.to_owned(),
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn check_positive_finite(field: &str, value: f64) -> Result<(), CueOssiaLayoutError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(CueOssiaLayoutError::NonFiniteMetric {
            field: field.to_owned(),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScaledCueGlyphMetrics {
    pub effective_scale: f64,
    pub notehead_width_sp: f64,
    pub notehead_height_sp: f64,
    pub stem_length_sp: f64,
    pub stem_thickness_sp: f64,
    pub beam_thickness_sp: f64,
    pub beam_gap_sp: f64,
    pub staff_line_thickness_sp: f64,
    pub accidental_column_step_sp: f64,
    pub clef_height_sp: f64,
    pub articulation_scale: f64,
    pub physical_staff_space_mm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CuePassage {
    pub cue_id: String,
    pub host_staff_id: String,
    pub source_instrument_name: String,
    pub kind: CueKind,
    pub visibility: CueVisibilityMode,
    pub rest_policy: CueRestSuppressionPolicy,
    pub start_bar: u32,
    pub end_bar: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub scale_override: Option<f64>,
    pub show_cue_clef: bool,
    pub show_source_label: bool,
    pub show_restore_clef: bool,
    pub octave_shift_semitones: i8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueVisibilityDecision {
    pub cue_id: String,
    pub host_staff_id: String,
    pub visible: bool,
    pub effective_scale: f64,
    pub show_cue_clef: bool,
    pub show_restore_clef: bool,
    pub show_source_label: bool,
    pub suppress_underlying_rest: bool,
    pub rest_vertical_offset_sp: f64,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OssiaStaffPassage {
    pub ossia_id: String,
    pub host_staff_id: String,
    pub label: String,
    pub kind: OssiaKind,
    pub placement: OssiaPlacement,
    pub visibility: OssiaVisibilityMode,
    pub size_preset: OssiaStaffSizePreset,
    pub bracket_style: OssiaBracketStyle,
    pub label_placement: OssiaLabelPlacement,
    pub alignment_mode: AnchorAlignmentMode,
    pub staff_lines: u8,
    pub start_bar: u32,
    pub end_bar: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub has_notated_content: bool,
    pub show_opening_clef: bool,
    pub show_opening_key_sig: bool,
    pub show_opening_time_sig: bool,
    pub connect_barlines_to_host: bool,
    pub extra_top_clearance_sp: f64,
    pub extra_bottom_clearance_sp: f64,
    pub manual_gap_override_sp: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HostStaffEnvelope {
    pub staff_id: String,
    pub staff_lines: u8,
    pub top_y_sp: f64,
    pub bottom_y_sp: f64,
    pub highest_content_above_sp: f64,
    pub lowest_content_below_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemBarWindow {
    pub system_index: u32,
    pub start_bar: u32,
    pub end_bar: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub bar_x_spans_sp: BTreeMap<u32, (f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OssiaSystemSlice {
    pub ossia_id: String,
    pub system_index: u32,
    pub start_bar: u32,
    pub end_bar: u32,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub is_continuation_from_prev: bool,
    pub continues_to_next: bool,
    pub show_courtesy_clef: bool,
    pub show_courtesy_key_sig: bool,
    pub show_label: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OssiaVerticalLayout {
    pub ossia_id: String,
    pub host_staff_id: String,
    pub system_index: u32,
    pub placement: OssiaPlacement,
    pub effective_scale: f64,
    pub staff_height_sp: f64,
    pub gap_from_host_sp: f64,
    pub top_y_sp: f64,
    pub bottom_y_sp: f64,
    pub label_x_sp: f64,
    pub label_y_sp: f64,
    pub bracket_x_sp: f64,
    pub barline_connected: bool,
    pub slice: OssiaSystemSlice,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HostStaffExpansion {
    pub staff_id: String,
    pub extra_above_sp: f64,
    pub extra_below_sp: f64,
    pub active_ossia_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemCueOssiaLayoutReport {
    pub system_index: u32,
    pub target: OutputTargetKind,
    pub ossia_layouts: Vec<OssiaVerticalLayout>,
    pub host_expansions: BTreeMap<String, HostStaffExpansion>,
    pub visible_cue_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutPlanSummary {
    pub total_host_staves: usize,
    pub total_cues: usize,
    pub visible_cues: usize,
    pub total_ossias: usize,
    pub visible_ossias: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueOssiaLayoutPlanner {
    scale_spec: CueOssiaScaleSpec,
    host_staff_lines: BTreeMap<String, u8>,
    cues: BTreeMap<String, CuePassage>,
    ossias: BTreeMap<String, OssiaStaffPassage>,
}

impl CueOssiaLayoutPlanner {
    pub fn new(scale_spec: CueOssiaScaleSpec) -> Result<Self, CueOssiaLayoutError> {
        scale_spec.validate()?;
        Ok(Self {
            scale_spec,
            host_staff_lines: BTreeMap::new(),
            cues: BTreeMap::new(),
            ossias: BTreeMap::new(),
        })
    }

    pub fn scale_spec(&self) -> &CueOssiaScaleSpec {
        &self.scale_spec
    }

    pub fn register_host_staff(
        &mut self,
        staff_id: String,
        staff_lines: u8,
    ) -> Result<(), CueOssiaLayoutError> {
        if staff_id.trim().is_empty() {
            return Err(CueOssiaLayoutError::EmptyStaffId);
        }
        if !(1..=6).contains(&staff_lines) {
            return Err(CueOssiaLayoutError::InvalidStaffLines { count: staff_lines });
        }
        self.host_staff_lines.insert(staff_id, staff_lines);
        Ok(())
    }

    pub fn add_cue_passage(&mut self, passage: CuePassage) -> Result<(), CueOssiaLayoutError> {
        if passage.cue_id.trim().is_empty() {
            return Err(CueOssiaLayoutError::EmptyCueId);
        }
        if self.cues.contains_key(&passage.cue_id) {
            return Err(CueOssiaLayoutError::DuplicateCueId {
                cue_id: passage.cue_id,
            });
        }
        if !self.host_staff_lines.contains_key(&passage.host_staff_id) {
            return Err(CueOssiaLayoutError::HostStaffNotFound {
                staff_id: passage.host_staff_id,
            });
        }
        if passage.source_instrument_name.trim().is_empty() {
            return Err(CueOssiaLayoutError::EmptyCueSourceName {
                cue_id: passage.cue_id,
            });
        }
        if passage.start_bar > passage.end_bar {
            return Err(CueOssiaLayoutError::InvalidBarRange {
                start_bar: passage.start_bar,
                end_bar: passage.end_bar,
            });
        }
        if passage.start_tick >= passage.end_tick {
            return Err(CueOssiaLayoutError::InvalidTickRange {
                start_tick: passage.start_tick,
                end_tick: passage.end_tick,
            });
        }
        if let Some(scale) = passage.scale_override {
            check_scale(
                CueOssiaScaleTarget::CueNote,
                scale,
                MIN_CUE_SCALE,
                MAX_CUE_SCALE,
            )?;
        }
        self.cues.insert(passage.cue_id.clone(), passage);
        Ok(())
    }

    pub fn remove_cue_passage(&mut self, cue_id: &str) -> Result<CuePassage, CueOssiaLayoutError> {
        match self.cues.remove(cue_id) {
            Some(item) => Ok(item),
            None => Err(CueOssiaLayoutError::CueNotFound {
                cue_id: cue_id.to_owned(),
            }),
        }
    }

    pub fn set_cue_visibility(
        &mut self,
        cue_id: &str,
        mode: CueVisibilityMode,
    ) -> Result<(), CueOssiaLayoutError> {
        match self.cues.get_mut(cue_id) {
            Some(item) => {
                item.visibility = mode;
                Ok(())
            }
            None => Err(CueOssiaLayoutError::CueNotFound {
                cue_id: cue_id.to_owned(),
            }),
        }
    }

    pub fn add_ossia_passage(
        &mut self,
        passage: OssiaStaffPassage,
    ) -> Result<(), CueOssiaLayoutError> {
        if passage.ossia_id.trim().is_empty() {
            return Err(CueOssiaLayoutError::EmptyOssiaId);
        }
        if self.ossias.contains_key(&passage.ossia_id) {
            return Err(CueOssiaLayoutError::DuplicateOssiaId {
                ossia_id: passage.ossia_id,
            });
        }
        if !self.host_staff_lines.contains_key(&passage.host_staff_id) {
            return Err(CueOssiaLayoutError::HostStaffNotFound {
                staff_id: passage.host_staff_id,
            });
        }
        if passage.label.trim().is_empty() {
            return Err(CueOssiaLayoutError::EmptyOssiaLabel {
                ossia_id: passage.ossia_id,
            });
        }
        if !(1..=6).contains(&passage.staff_lines) {
            return Err(CueOssiaLayoutError::InvalidStaffLines {
                count: passage.staff_lines,
            });
        }
        if passage.start_bar > passage.end_bar {
            return Err(CueOssiaLayoutError::InvalidBarRange {
                start_bar: passage.start_bar,
                end_bar: passage.end_bar,
            });
        }
        if passage.start_tick >= passage.end_tick {
            return Err(CueOssiaLayoutError::InvalidTickRange {
                start_tick: passage.start_tick,
                end_tick: passage.end_tick,
            });
        }
        let ratio = passage.size_preset.to_ratio();
        check_scale(
            CueOssiaScaleTarget::OssiaStaff,
            ratio,
            MIN_OSSIA_SCALE,
            MAX_OSSIA_SCALE,
        )?;
        if !passage.extra_top_clearance_sp.is_finite() || passage.extra_top_clearance_sp < 0.0 {
            return Err(CueOssiaLayoutError::NonFiniteMetric {
                field: "备选谱表顶部附加避让".to_owned(),
            });
        }
        if !passage.extra_bottom_clearance_sp.is_finite() || passage.extra_bottom_clearance_sp < 0.0
        {
            return Err(CueOssiaLayoutError::NonFiniteMetric {
                field: "备选谱表底部附加避让".to_owned(),
            });
        }
        if let Some(gap) = passage.manual_gap_override_sp {
            check_gap(
                "备选谱表手动间距",
                gap,
                MIN_OSSIA_GAP_LIMIT_SP,
                MAX_OSSIA_GAP_LIMIT_SP,
            )?;
        }
        self.ossias.insert(passage.ossia_id.clone(), passage);
        Ok(())
    }

    pub fn remove_ossia_passage(
        &mut self,
        ossia_id: &str,
    ) -> Result<OssiaStaffPassage, CueOssiaLayoutError> {
        match self.ossias.remove(ossia_id) {
            Some(item) => Ok(item),
            None => Err(CueOssiaLayoutError::OssiaNotFound {
                ossia_id: ossia_id.to_owned(),
            }),
        }
    }

    pub fn set_ossia_visibility(
        &mut self,
        ossia_id: &str,
        mode: OssiaVisibilityMode,
    ) -> Result<(), CueOssiaLayoutError> {
        match self.ossias.get_mut(ossia_id) {
            Some(item) => {
                item.visibility = mode;
                Ok(())
            }
            None => Err(CueOssiaLayoutError::OssiaNotFound {
                ossia_id: ossia_id.to_owned(),
            }),
        }
    }

    pub fn compute_cue_glyph_metrics(
        &self,
        scale_override: Option<f64>,
    ) -> Result<ScaledCueGlyphMetrics, CueOssiaLayoutError> {
        let scale = match scale_override {
            Some(s) => {
                check_scale(
                    CueOssiaScaleTarget::CueNote,
                    s,
                    MIN_CUE_SCALE,
                    MAX_CUE_SCALE,
                )?;
                s
            }
            None => self.scale_spec.cue_note_scale,
        };
        let raw_stem_thickness = self.scale_spec.base_stem_thickness_sp * scale;
        let raw_beam_thickness = self.scale_spec.base_beam_thickness_sp * scale;
        let raw_line_thickness = self.scale_spec.base_staff_line_thickness_sp * scale;
        Ok(ScaledCueGlyphMetrics {
            effective_scale: scale,
            notehead_width_sp: self.scale_spec.base_notehead_width_sp * scale,
            notehead_height_sp: self.scale_spec.base_notehead_height_sp * scale,
            stem_length_sp: self.scale_spec.base_stem_length_sp * scale,
            stem_thickness_sp: raw_stem_thickness.max(MIN_STEM_THICKNESS_FLOOR_SP),
            beam_thickness_sp: raw_beam_thickness.max(MIN_BEAM_THICKNESS_FLOOR_SP),
            beam_gap_sp: self.scale_spec.base_beam_gap_sp * scale,
            staff_line_thickness_sp: raw_line_thickness.max(MIN_STAFF_LINE_FLOOR_SP),
            accidental_column_step_sp: self.scale_spec.base_accidental_step_sp
                * self.scale_spec.cue_accidental_scale,
            clef_height_sp: self.scale_spec.base_clef_height_sp * self.scale_spec.cue_clef_scale,
            articulation_scale: self.scale_spec.cue_articulation_scale,
            physical_staff_space_mm: self.scale_spec.staff_space_mm * scale,
        })
    }

    pub fn compute_grace_glyph_metrics(&self) -> ScaledCueGlyphMetrics {
        let scale = self.scale_spec.grace_note_scale;
        let raw_stem_thickness = self.scale_spec.base_stem_thickness_sp * scale;
        let raw_beam_thickness = self.scale_spec.base_beam_thickness_sp * scale;
        let raw_line_thickness = self.scale_spec.base_staff_line_thickness_sp * scale;
        ScaledCueGlyphMetrics {
            effective_scale: scale,
            notehead_width_sp: self.scale_spec.base_notehead_width_sp * scale,
            notehead_height_sp: self.scale_spec.base_notehead_height_sp * scale,
            stem_length_sp: self.scale_spec.base_stem_length_sp * scale,
            stem_thickness_sp: raw_stem_thickness.max(MIN_STEM_THICKNESS_FLOOR_SP),
            beam_thickness_sp: raw_beam_thickness.max(MIN_BEAM_THICKNESS_FLOOR_SP),
            beam_gap_sp: self.scale_spec.base_beam_gap_sp * scale,
            staff_line_thickness_sp: raw_line_thickness.max(MIN_STAFF_LINE_FLOOR_SP),
            accidental_column_step_sp: self.scale_spec.base_accidental_step_sp * scale,
            clef_height_sp: self.scale_spec.base_clef_height_sp * scale,
            articulation_scale: self.scale_spec.cue_articulation_scale,
            physical_staff_space_mm: self.scale_spec.staff_space_mm * scale,
        }
    }

    pub fn compute_ossia_staff_height_sp(
        &self,
        staff_lines: u8,
        scale: f64,
    ) -> Result<f64, CueOssiaLayoutError> {
        if !(1..=6).contains(&staff_lines) {
            return Err(CueOssiaLayoutError::InvalidStaffLines { count: staff_lines });
        }
        check_scale(
            CueOssiaScaleTarget::OssiaStaff,
            scale,
            MIN_OSSIA_SCALE,
            MAX_OSSIA_SCALE,
        )?;
        let spaces = staff_lines.saturating_sub(1) as f64;
        Ok(spaces * scale)
    }

    pub fn evaluate_cue_visibility(&self, target: OutputTargetKind) -> Vec<CueVisibilityDecision> {
        let mut decisions = Vec::new();
        for passage in self.cues.values() {
            let (visible, reason_zh) = match passage.visibility {
                CueVisibilityMode::AlwaysVisible => (true, "强制显示".to_owned()),
                CueVisibilityMode::AlwaysHidden => (false, "强制隐藏".to_owned()),
                CueVisibilityMode::PartsOnly => match target {
                    OutputTargetKind::ExtractedPart => (true, "仅分谱显示".to_owned()),
                    _ => (false, "非分谱输出隐藏".to_owned()),
                },
                CueVisibilityMode::FullScoreOnly => match target {
                    OutputTargetKind::FullScore => (true, "仅总谱显示".to_owned()),
                    _ => (false, "非总谱输出隐藏".to_owned()),
                },
                CueVisibilityMode::AutoScoreAndPart => match target {
                    OutputTargetKind::ExtractedPart => (true, "分谱默认显示提示".to_owned()),
                    OutputTargetKind::FullScore => {
                        if matches!(
                            passage.kind,
                            CueKind::SmallSoloOverlay | CueKind::EditorialHint
                        ) {
                            (true, "总谱保留独奏叠加或校订提示".to_owned())
                        } else {
                            (false, "总谱默认省略进拍提示".to_owned())
                        }
                    }
                    OutputTargetKind::CondensedScore | OutputTargetKind::LeadSheet => {
                        (false, "缩编总谱与和弦谱默认隐藏提示音符".to_owned())
                    }
                },
            };
            let effective_scale = match passage.scale_override {
                Some(s) => s,
                None => self.scale_spec.cue_note_scale,
            };
            let (suppress_underlying_rest, rest_vertical_offset_sp) = if visible {
                match passage.rest_policy {
                    CueRestSuppressionPolicy::KeepFullBarRestBeneath => (false, 0.0),
                    CueRestSuppressionPolicy::OffsetRestAwayFromCue => {
                        (false, self.scale_spec.min_cue_rest_clearance_sp + 0.90)
                    }
                    CueRestSuppressionPolicy::HideUnderlyingRest => (true, 0.0),
                }
            } else {
                (false, 0.0)
            };
            decisions.push(CueVisibilityDecision {
                cue_id: passage.cue_id.clone(),
                host_staff_id: passage.host_staff_id.clone(),
                visible,
                effective_scale,
                show_cue_clef: visible && passage.show_cue_clef,
                show_restore_clef: visible && passage.show_restore_clef,
                show_source_label: visible && passage.show_source_label,
                suppress_underlying_rest,
                rest_vertical_offset_sp,
                reason_zh,
            });
        }
        decisions
    }

    pub fn evaluate_ossia_visibility(&self, target: OutputTargetKind) -> BTreeMap<String, bool> {
        let mut out = BTreeMap::new();
        for passage in self.ossias.values() {
            let visible = match passage.visibility {
                OssiaVisibilityMode::CollapsedHidden => false,
                OssiaVisibilityMode::AlwaysVisible => true,
                OssiaVisibilityMode::PartsOnly => matches!(target, OutputTargetKind::ExtractedPart),
                OssiaVisibilityMode::FullScoreOnly => matches!(target, OutputTargetKind::FullScore),
                OssiaVisibilityMode::AutoWhenNonEmpty => {
                    passage.has_notated_content
                        && !matches!(
                            target,
                            OutputTargetKind::CondensedScore | OutputTargetKind::LeadSheet
                        )
                }
            };
            out.insert(passage.ossia_id.clone(), visible);
        }
        out
    }

    pub fn split_ossia_across_systems(
        &self,
        ossia_id: &str,
        systems: &[SystemBarWindow],
    ) -> Result<Vec<OssiaSystemSlice>, CueOssiaLayoutError> {
        let passage = match self.ossias.get(ossia_id) {
            Some(p) => p,
            None => {
                return Err(CueOssiaLayoutError::OssiaNotFound {
                    ossia_id: ossia_id.to_owned(),
                });
            }
        };
        if systems.is_empty() {
            return Err(CueOssiaLayoutError::EmptySystems);
        }
        let mut matching_indices = Vec::new();
        for (idx, sys) in systems.iter().enumerate() {
            if sys.start_bar <= passage.end_bar && sys.end_bar >= passage.start_bar {
                matching_indices.push(idx);
            }
        }
        let mut slices = Vec::new();
        let total = matching_indices.len();
        for (pos, &sys_idx) in matching_indices.iter().enumerate() {
            let sys = &systems[sys_idx];
            let slice_start = passage.start_bar.max(sys.start_bar);
            let slice_end = passage.end_bar.min(sys.end_bar);
            let (start_x_sp, end_x_sp) = resolve_bar_x_range(sys, slice_start, slice_end);
            let is_continuation = pos > 0;
            let continues_to_next = pos + 1 < total;
            slices.push(OssiaSystemSlice {
                ossia_id: passage.ossia_id.clone(),
                system_index: sys.system_index,
                start_bar: slice_start,
                end_bar: slice_end,
                start_x_sp,
                end_x_sp,
                is_continuation_from_prev: is_continuation,
                continues_to_next,
                show_courtesy_clef: is_continuation || passage.show_opening_clef,
                show_courtesy_key_sig: is_continuation || passage.show_opening_key_sig,
                show_label: !is_continuation,
            });
        }
        Ok(slices)
    }

    pub fn snap_tick_to_alignment(
        tick: u64,
        bar_start_tick: u64,
        bar_end_tick: u64,
        ticks_per_beat: u64,
        mode: AnchorAlignmentMode,
    ) -> u64 {
        let clamped = tick.clamp(bar_start_tick, bar_end_tick);
        match mode {
            AnchorAlignmentMode::ExactTick => clamped,
            AnchorAlignmentMode::SnapToBarline => {
                let dist_start = clamped.saturating_sub(bar_start_tick);
                let dist_end = bar_end_tick.saturating_sub(clamped);
                if dist_start <= dist_end {
                    bar_start_tick
                } else {
                    bar_end_tick
                }
            }
            AnchorAlignmentMode::SnapToBeat => {
                if ticks_per_beat == 0 {
                    return clamped;
                }
                let offset = clamped.saturating_sub(bar_start_tick);
                let rem = offset % ticks_per_beat;
                let snapped_offset = if rem * 2 >= ticks_per_beat {
                    offset.saturating_add(ticks_per_beat.saturating_sub(rem))
                } else {
                    offset.saturating_sub(rem)
                };
                bar_start_tick
                    .saturating_add(snapped_offset)
                    .min(bar_end_tick)
            }
            AnchorAlignmentMode::CenteredInMeasure => {
                bar_start_tick.saturating_add(bar_end_tick.saturating_sub(bar_start_tick) / 2)
            }
        }
    }

    pub fn compute_system_layout(
        &self,
        target: OutputTargetKind,
        system: &SystemBarWindow,
        hosts: &BTreeMap<String, HostStaffEnvelope>,
    ) -> Result<SystemCueOssiaLayoutReport, CueOssiaLayoutError> {
        let ossia_vis = self.evaluate_ossia_visibility(target);
        let cue_decisions = self.evaluate_cue_visibility(target);

        let mut visible_cue_ids = Vec::new();
        for decision in &cue_decisions {
            if !decision.visible {
                continue;
            }
            if let Some(cue) = self.cues.get(&decision.cue_id)
                && cue.start_bar <= system.end_bar
                && cue.end_bar >= system.start_bar
            {
                visible_cue_ids.push(cue.cue_id.clone());
            }
        }

        let mut grouped_above: BTreeMap<String, Vec<&OssiaStaffPassage>> = BTreeMap::new();
        let mut grouped_below: BTreeMap<String, Vec<&OssiaStaffPassage>> = BTreeMap::new();

        for passage in self.ossias.values() {
            let is_vis = match ossia_vis.get(&passage.ossia_id) {
                Some(v) => *v,
                None => false,
            };
            if !is_vis {
                continue;
            }
            if passage.start_bar > system.end_bar || passage.end_bar < system.start_bar {
                continue;
            }
            match passage.placement {
                OssiaPlacement::AboveHost => {
                    grouped_above
                        .entry(passage.host_staff_id.clone())
                        .or_default()
                        .push(passage);
                }
                OssiaPlacement::BelowHost => {
                    grouped_below
                        .entry(passage.host_staff_id.clone())
                        .or_default()
                        .push(passage);
                }
            }
        }

        let mut ossia_layouts = Vec::new();
        let mut host_expansions: BTreeMap<String, HostStaffExpansion> = BTreeMap::new();

        for (staff_id, env) in hosts {
            let mut extra_above_sp = 0.0;
            let mut extra_below_sp = 0.0;
            let mut active_ossia_ids = BTreeSet::new();

            if let Some(mut list) = grouped_above.remove(staff_id) {
                list.sort_by(|a, b| {
                    a.start_bar
                        .cmp(&b.start_bar)
                        .then(a.ossia_id.cmp(&b.ossia_id))
                });
                let mut cursor_top_y = env.top_y_sp - env.highest_content_above_sp;
                for (stack_idx, passage) in list.into_iter().enumerate() {
                    let scale = passage.size_preset.to_ratio();
                    let height = self.compute_ossia_staff_height_sp(passage.staff_lines, scale)?;
                    let base_gap = match passage.manual_gap_override_sp {
                        Some(g) => g.max(self.scale_spec.min_ossia_host_gap_sp),
                        None => {
                            if stack_idx == 0 {
                                self.scale_spec.preferred_ossia_host_gap_sp
                            } else {
                                self.scale_spec.inter_ossia_gap_sp
                            }
                        }
                    };
                    let gap_from_prev = base_gap + passage.extra_bottom_clearance_sp;
                    let bottom_y_sp = cursor_top_y - gap_from_prev;
                    let top_y_sp = bottom_y_sp - height;
                    cursor_top_y = top_y_sp - passage.extra_top_clearance_sp;

                    let total_above = (env.top_y_sp - cursor_top_y).max(0.0);
                    if total_above > extra_above_sp {
                        extra_above_sp = total_above;
                    }

                    let slice = build_single_slice(passage, system);
                    let (label_x_sp, label_y_sp) = compute_label_anchor(
                        passage.label_placement,
                        slice.start_x_sp,
                        top_y_sp,
                        bottom_y_sp,
                        self.scale_spec.ossia_label_gap_sp,
                    );
                    active_ossia_ids.insert(passage.ossia_id.clone());
                    ossia_layouts.push(OssiaVerticalLayout {
                        ossia_id: passage.ossia_id.clone(),
                        host_staff_id: passage.host_staff_id.clone(),
                        system_index: system.system_index,
                        placement: OssiaPlacement::AboveHost,
                        effective_scale: scale,
                        staff_height_sp: height,
                        gap_from_host_sp: env.top_y_sp - bottom_y_sp,
                        top_y_sp,
                        bottom_y_sp,
                        label_x_sp,
                        label_y_sp,
                        bracket_x_sp: (slice.start_x_sp - 0.55).max(0.0),
                        barline_connected: passage.connect_barlines_to_host,
                        slice,
                    });
                }
            }

            if let Some(mut list) = grouped_below.remove(staff_id) {
                list.sort_by(|a, b| {
                    a.start_bar
                        .cmp(&b.start_bar)
                        .then(a.ossia_id.cmp(&b.ossia_id))
                });
                let mut cursor_bottom_y = env.bottom_y_sp + env.lowest_content_below_sp;
                for (stack_idx, passage) in list.into_iter().enumerate() {
                    let scale = passage.size_preset.to_ratio();
                    let height = self.compute_ossia_staff_height_sp(passage.staff_lines, scale)?;
                    let base_gap = match passage.manual_gap_override_sp {
                        Some(g) => g.max(self.scale_spec.min_ossia_host_gap_sp),
                        None => {
                            if stack_idx == 0 {
                                self.scale_spec.preferred_ossia_host_gap_sp
                            } else {
                                self.scale_spec.inter_ossia_gap_sp
                            }
                        }
                    };
                    let gap_from_prev = base_gap + passage.extra_top_clearance_sp;
                    let top_y_sp = cursor_bottom_y + gap_from_prev;
                    let bottom_y_sp = top_y_sp + height;
                    cursor_bottom_y = bottom_y_sp + passage.extra_bottom_clearance_sp;

                    let total_below = (cursor_bottom_y - env.bottom_y_sp).max(0.0);
                    if total_below > extra_below_sp {
                        extra_below_sp = total_below;
                    }

                    let slice = build_single_slice(passage, system);
                    let (label_x_sp, label_y_sp) = compute_label_anchor(
                        passage.label_placement,
                        slice.start_x_sp,
                        top_y_sp,
                        bottom_y_sp,
                        self.scale_spec.ossia_label_gap_sp,
                    );
                    active_ossia_ids.insert(passage.ossia_id.clone());
                    ossia_layouts.push(OssiaVerticalLayout {
                        ossia_id: passage.ossia_id.clone(),
                        host_staff_id: passage.host_staff_id.clone(),
                        system_index: system.system_index,
                        placement: OssiaPlacement::BelowHost,
                        effective_scale: scale,
                        staff_height_sp: height,
                        gap_from_host_sp: top_y_sp - env.bottom_y_sp,
                        top_y_sp,
                        bottom_y_sp,
                        label_x_sp,
                        label_y_sp,
                        bracket_x_sp: (slice.start_x_sp - 0.55).max(0.0),
                        barline_connected: passage.connect_barlines_to_host,
                        slice,
                    });
                }
            }

            if !active_ossia_ids.is_empty() {
                host_expansions.insert(
                    staff_id.clone(),
                    HostStaffExpansion {
                        staff_id: staff_id.clone(),
                        extra_above_sp,
                        extra_below_sp,
                        active_ossia_ids,
                    },
                );
            }
        }

        ossia_layouts.sort_by(|a, b| {
            a.host_staff_id
                .cmp(&b.host_staff_id)
                .then(a.ossia_id.cmp(&b.ossia_id))
        });

        Ok(SystemCueOssiaLayoutReport {
            system_index: system.system_index,
            target,
            ossia_layouts,
            host_expansions,
            visible_cue_ids,
        })
    }

    pub fn plan_summary(&self, target: OutputTargetKind) -> LayoutPlanSummary {
        let visible_cues = self
            .evaluate_cue_visibility(target)
            .iter()
            .filter(|d| d.visible)
            .count();
        let visible_ossias = self
            .evaluate_ossia_visibility(target)
            .values()
            .filter(|&&v| v)
            .count();
        LayoutPlanSummary {
            total_host_staves: self.host_staff_lines.len(),
            total_cues: self.cues.len(),
            visible_cues,
            total_ossias: self.ossias.len(),
            visible_ossias,
        }
    }
}

fn resolve_bar_x_range(sys: &SystemBarWindow, start_bar: u32, end_bar: u32) -> (f64, f64) {
    let start_x = match sys.bar_x_spans_sp.get(&start_bar) {
        Some(&(sx, _)) => sx,
        None => 0.0,
    };
    let end_x = match sys.bar_x_spans_sp.get(&end_bar) {
        Some(&(_, ex)) => ex,
        None => start_x + 12.0,
    };
    (start_x, end_x)
}

fn build_single_slice(passage: &OssiaStaffPassage, sys: &SystemBarWindow) -> OssiaSystemSlice {
    let slice_start = passage.start_bar.max(sys.start_bar);
    let slice_end = passage.end_bar.min(sys.end_bar);
    let (start_x_sp, end_x_sp) = resolve_bar_x_range(sys, slice_start, slice_end);
    let is_continuation = passage.start_bar < sys.start_bar;
    let continues_to_next = passage.end_bar > sys.end_bar;
    OssiaSystemSlice {
        ossia_id: passage.ossia_id.clone(),
        system_index: sys.system_index,
        start_bar: slice_start,
        end_bar: slice_end,
        start_x_sp,
        end_x_sp,
        is_continuation_from_prev: is_continuation,
        continues_to_next,
        show_courtesy_clef: is_continuation || passage.show_opening_clef,
        show_courtesy_key_sig: is_continuation || passage.show_opening_key_sig,
        show_label: !is_continuation,
    }
}

fn compute_label_anchor(
    placement: OssiaLabelPlacement,
    start_x_sp: f64,
    top_y_sp: f64,
    bottom_y_sp: f64,
    label_gap_sp: f64,
) -> (f64, f64) {
    match placement {
        OssiaLabelPlacement::LeftOfOpeningBar => (
            (start_x_sp - label_gap_sp).max(0.0),
            (top_y_sp + bottom_y_sp) * 0.5,
        ),
        OssiaLabelPlacement::AboveOpeningBar => (start_x_sp, top_y_sp - label_gap_sp),
        OssiaLabelPlacement::InlinePrefix => (start_x_sp + 0.35, top_y_sp - label_gap_sp * 0.5),
    }
}

#[cfg(test)]
mod tests;
