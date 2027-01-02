use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u32 = 960;
const DEFAULT_MAX_TOTAL_MEASURES: usize = 4096;
const DEFAULT_MAX_TRANSITION_STEPS: usize = 8192;
const DEFAULT_MAX_JUMP_EXECUTIONS: usize = 16;
const DEFAULT_MAX_REPEAT_STACK_DEPTH: usize = 16;
const DEFAULT_MAX_STATE_REVISITS: usize = 4;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RepeatErrorSeverity {
    Warning,
    Error,
}

impl fmt::Display for RepeatErrorSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Warning => write!(f, "警告"),
            Self::Error => write!(f, "错误"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticCode {
    EmptyScore,
    InvalidConfig,
    MeasureIndexMismatch,
    DuplicateMeasureIndex,
    ZeroMeasureDuration,
    InvalidTimeSignature,
    UnmatchedRepeatEnd,
    UnclosedRepeatStart,
    NestedRepeatLimit,
    InvalidRepeatCount,
    EmptyVoltaPasses,
    ZeroVoltaPassNumber,
    VoltaOutOfRange,
    VoltaOutsideRepeat,
    VoltaOverlap,
    DuplicateVoltaPass,
    IncompleteVoltaCoverage,
    DuplicateMarker,
    MissingSegno,
    MissingCoda,
    MissingFine,
    MissingToCoda,
    ConflictingJumpDirective,
    CycleDetected,
    StepBudgetExceeded,
    MeasureLimitExceeded,
    JumpLimitExceeded,
    DurationOverflow,
    UnreachableMeasure,
    TempoInvalid,
}

impl DiagnosticCode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::EmptyScore => "S001",
            Self::InvalidConfig => "C001",
            Self::MeasureIndexMismatch => "M001",
            Self::DuplicateMeasureIndex => "M002",
            Self::ZeroMeasureDuration => "M003",
            Self::InvalidTimeSignature => "M004",
            Self::UnmatchedRepeatEnd => "R001",
            Self::UnclosedRepeatStart => "R002",
            Self::NestedRepeatLimit => "R003",
            Self::InvalidRepeatCount => "R004",
            Self::EmptyVoltaPasses => "V001",
            Self::ZeroVoltaPassNumber => "V002",
            Self::VoltaOutOfRange => "V003",
            Self::VoltaOutsideRepeat => "V004",
            Self::VoltaOverlap => "V005",
            Self::DuplicateVoltaPass => "V006",
            Self::IncompleteVoltaCoverage => "V007",
            Self::DuplicateMarker => "J001",
            Self::MissingSegno => "J002",
            Self::MissingCoda => "J003",
            Self::MissingFine => "J004",
            Self::MissingToCoda => "J005",
            Self::ConflictingJumpDirective => "J006",
            Self::CycleDetected => "L001",
            Self::StepBudgetExceeded => "L002",
            Self::MeasureLimitExceeded => "L003",
            Self::JumpLimitExceeded => "L004",
            Self::DurationOverflow => "T001",
            Self::UnreachableMeasure => "M005",
            Self::TempoInvalid => "T002",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderDiagnostic {
    pub code: DiagnosticCode,
    pub severity: RepeatErrorSeverity,
    pub measure_index: Option<usize>,
    pub message: String,
}

impl OrderDiagnostic {
    pub fn error(code: DiagnosticCode, measure_index: Option<usize>, message: String) -> Self {
        Self {
            code,
            severity: RepeatErrorSeverity::Error,
            measure_index,
            message,
        }
    }

    pub fn warning(code: DiagnosticCode, measure_index: Option<usize>, message: String) -> Self {
        Self {
            code,
            severity: RepeatErrorSeverity::Warning,
            measure_index,
            message,
        }
    }
}

impl fmt::Display for OrderDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.measure_index {
            Some(idx) => write!(
                f,
                "[{}][{}] 第 {} 小节：{}",
                self.severity,
                self.code.as_str(),
                idx + 1,
                self.message
            ),
            None => write!(
                f,
                "[{}][{}] {}",
                self.severity,
                self.code.as_str(),
                self.message
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackOrderError {
    EmptyScore,
    InvalidConfig {
        field: String,
        detail: String,
    },
    InvalidMeasureSequence {
        expected: usize,
        actual: usize,
    },
    DuplicateMeasureIndex {
        index: usize,
    },
    ZeroMeasureDuration {
        index: usize,
    },
    InvalidTimeSignature {
        index: usize,
        numerator: u16,
        denominator: u16,
    },
    UnmatchedRepeatEnd {
        index: usize,
    },
    UnclosedRepeatStart {
        index: usize,
    },
    NestedRepeatLimitExceeded {
        index: usize,
        max_depth: usize,
    },
    InvalidRepeatCount {
        index: usize,
        times: u8,
    },
    InvalidVolta {
        volta_id: String,
        detail: String,
    },
    DuplicateMarker {
        marker: String,
        first_index: usize,
        second_index: usize,
    },
    MissingTargetMarker {
        marker: String,
        jump_measure: usize,
    },
    ConflictingJumpDirective {
        index: usize,
        detail: String,
    },
    CycleDetected {
        measure_index: usize,
        revisits: usize,
    },
    StepBudgetExceeded {
        limit: usize,
    },
    MeasureLimitExceeded {
        limit: usize,
    },
    JumpLimitExceeded {
        limit: usize,
    },
    DurationOverflow {
        measure_index: usize,
    },
    UnreachableMeasures {
        indices: Vec<usize>,
    },
    InvalidTempo {
        bpm_milli: u32,
    },
    WarningsAsErrors {
        count: usize,
        first_message: String,
    },
}

impl PlaybackOrderError {
    pub fn diagnostic_code(&self) -> DiagnosticCode {
        match self {
            Self::EmptyScore => DiagnosticCode::EmptyScore,
            Self::InvalidConfig { .. } | Self::WarningsAsErrors { .. } => {
                DiagnosticCode::InvalidConfig
            }
            Self::InvalidMeasureSequence { .. } => DiagnosticCode::MeasureIndexMismatch,
            Self::DuplicateMeasureIndex { .. } => DiagnosticCode::DuplicateMeasureIndex,
            Self::ZeroMeasureDuration { .. } => DiagnosticCode::ZeroMeasureDuration,
            Self::InvalidTimeSignature { .. } => DiagnosticCode::InvalidTimeSignature,
            Self::UnmatchedRepeatEnd { .. } => DiagnosticCode::UnmatchedRepeatEnd,
            Self::UnclosedRepeatStart { .. } => DiagnosticCode::UnclosedRepeatStart,
            Self::NestedRepeatLimitExceeded { .. } => DiagnosticCode::NestedRepeatLimit,
            Self::InvalidRepeatCount { .. } => DiagnosticCode::InvalidRepeatCount,
            Self::InvalidVolta { .. } => DiagnosticCode::VoltaOutsideRepeat,
            Self::DuplicateMarker { .. } => DiagnosticCode::DuplicateMarker,
            Self::MissingTargetMarker { .. } => DiagnosticCode::MissingSegno,
            Self::ConflictingJumpDirective { .. } => DiagnosticCode::ConflictingJumpDirective,
            Self::CycleDetected { .. } => DiagnosticCode::CycleDetected,
            Self::StepBudgetExceeded { .. } => DiagnosticCode::StepBudgetExceeded,
            Self::MeasureLimitExceeded { .. } => DiagnosticCode::MeasureLimitExceeded,
            Self::JumpLimitExceeded { .. } => DiagnosticCode::JumpLimitExceeded,
            Self::DurationOverflow { .. } => DiagnosticCode::DurationOverflow,
            Self::UnreachableMeasures { .. } => DiagnosticCode::UnreachableMeasure,
            Self::InvalidTempo { .. } => DiagnosticCode::TempoInvalid,
        }
    }
}

impl fmt::Display for PlaybackOrderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyScore => write!(f, "乐谱小节列表为空，无法执行回放顺序展开"),
            Self::InvalidConfig { field, detail } => {
                write!(f, "回放顺序配置项 {} 非法：{}", field, detail)
            }
            Self::InvalidMeasureSequence { expected, actual } => {
                write!(
                    f,
                    "小节索引不连续：期望索引 {}，实际收到 {}",
                    expected, actual
                )
            }
            Self::DuplicateMeasureIndex { index } => write!(f, "检测到重复的小节索引：{}", index),
            Self::ZeroMeasureDuration { index } => write!(f, "第 {} 小节时值必须大于 0", index + 1),
            Self::InvalidTimeSignature {
                index,
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "第 {} 小节拍号非法：{}/{}",
                    index + 1,
                    numerator,
                    denominator
                )
            }
            Self::UnmatchedRepeatEnd { index } => {
                write!(f, "第 {} 小节存在未配对的反复结束小节线", index + 1)
            }
            Self::UnclosedRepeatStart { index } => {
                write!(f, "第 {} 小节存在未闭合的反复起始小节线", index + 1)
            }
            Self::NestedRepeatLimitExceeded { index, max_depth } => {
                write!(f, "第 {} 小节反复嵌套深度超过上限 {}", index + 1, max_depth)
            }
            Self::InvalidRepeatCount { index, times } => {
                write!(
                    f,
                    "第 {} 小节反复次数 {} 非法，必须至少为 2",
                    index + 1,
                    times
                )
            }
            Self::InvalidVolta { volta_id, detail } => {
                write!(f, "跳房标记 {} 非法：{}", volta_id, detail)
            }
            Self::DuplicateMarker {
                marker,
                first_index,
                second_index,
            } => {
                write!(
                    f,
                    "导航记号 {} 重复出现于第 {} 小节与第 {} 小节",
                    marker,
                    first_index + 1,
                    second_index + 1
                )
            }
            Self::MissingTargetMarker {
                marker,
                jump_measure,
            } => {
                write!(
                    f,
                    "第 {} 小节跳转指令缺少目标记号 {}",
                    jump_measure + 1,
                    marker
                )
            }
            Self::ConflictingJumpDirective { index, detail } => {
                write!(f, "第 {} 小节跳转指令冲突：{}", index + 1, detail)
            }
            Self::CycleDetected {
                measure_index,
                revisits,
            } => {
                write!(
                    f,
                    "在第 {} 小节检测到死循环风险，相同状态重复访问 {} 次",
                    measure_index + 1,
                    revisits
                )
            }
            Self::StepBudgetExceeded { limit } => write!(f, "回放展开步数超过安全上限 {}", limit),
            Self::MeasureLimitExceeded { limit } => {
                write!(f, "展开后的小节总数超过安全上限 {}", limit)
            }
            Self::JumpLimitExceeded { limit } => {
                write!(f, "D.C./D.S./Coda 跳转执行次数超过安全上限 {}", limit)
            }
            Self::DurationOverflow { measure_index } => {
                write!(f, "计算第 {} 小节累计时值时发生整数溢出", measure_index + 1)
            }
            Self::UnreachableMeasures { indices } => {
                let labels: Vec<String> = indices.iter().map(|i| format!("{}", i + 1)).collect();
                write!(f, "以下小节在回放路径中不可达：{}", labels.join("、"))
            }
            Self::InvalidTempo { bpm_milli } => {
                write!(f, "速度值 {}（千分比 BPM）非法，必须大于 0", bpm_milli)
            }
            Self::WarningsAsErrors {
                count,
                first_message,
            } => {
                write!(
                    f,
                    "严格模式下发现 {} 条警告，首条为：{}",
                    count, first_message
                )
            }
        }
    }
}

impl Error for PlaybackOrderError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn common_time() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn new(numerator: u16, denominator: u16) -> Self {
        Self {
            numerator,
            denominator,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.numerator > 0
            && self.denominator > 0
            && self.denominator <= 64
            && self.denominator.is_power_of_two()
    }

    pub fn duration_ticks(
        &self,
        measure_index: usize,
        ppq: u32,
    ) -> Result<u64, PlaybackOrderError> {
        if !self.is_valid() {
            return Err(PlaybackOrderError::InvalidTimeSignature {
                index: measure_index,
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        if ppq == 0 {
            return Err(PlaybackOrderError::InvalidConfig {
                field: "ppq".to_string(),
                detail: "每四分音符 tick 数必须大于 0".to_string(),
            });
        }
        let whole_ticks = u128::from(ppq)
            .checked_mul(4)
            .ok_or(PlaybackOrderError::DurationOverflow { measure_index })?;
        let scaled = whole_ticks
            .checked_mul(u128::from(self.numerator))
            .ok_or(PlaybackOrderError::DurationOverflow { measure_index })?;
        let result = scaled / u128::from(self.denominator);
        if result == 0 {
            return Err(PlaybackOrderError::ZeroMeasureDuration {
                index: measure_index,
            });
        }
        u64::try_from(result).map_err(|_| PlaybackOrderError::DurationOverflow { measure_index })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StartBarline {
    Normal,
    RepeatStart,
    DoubleBar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EndBarline {
    Normal,
    RepeatEnd { times: u8 },
    DoubleBar,
    FinalBar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NavigationMarker {
    Segno,
    Coda,
    ToCoda,
    Fine,
    SectionStart,
}

impl NavigationMarker {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Segno => "Segno",
            Self::Coda => "Coda",
            Self::ToCoda => "To Coda",
            Self::Fine => "Fine",
            Self::SectionStart => "段落起点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JumpDirective {
    DaCapo,
    DaCapoAlFine,
    DaCapoAlCoda,
    DalSegno,
    DalSegnoAlFine,
    DalSegnoAlCoda,
    ToCodaJump,
}

impl JumpDirective {
    pub fn is_backward_jump(&self) -> bool {
        !matches!(self, Self::ToCodaJump)
    }

    pub fn requires_segno(&self) -> bool {
        matches!(
            self,
            Self::DalSegno | Self::DalSegnoAlFine | Self::DalSegnoAlCoda
        )
    }

    pub fn requires_coda(&self) -> bool {
        matches!(
            self,
            Self::DaCapoAlCoda | Self::DalSegnoAlCoda | Self::ToCodaJump
        )
    }

    pub fn requires_fine(&self) -> bool {
        matches!(self, Self::DaCapoAlFine | Self::DalSegnoAlFine)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureSpec {
    pub index: usize,
    pub label: String,
    pub duration_ticks: u64,
    pub time_signature: TimeSignature,
    pub barline_start: StartBarline,
    pub barline_end: EndBarline,
    pub markers: BTreeSet<NavigationMarker>,
    pub jump: Option<JumpDirective>,
    pub tempo_bpm_milli: Option<u32>,
}

impl MeasureSpec {
    pub fn standard(index: usize, ppq: u32) -> Result<Self, PlaybackOrderError> {
        let ts = TimeSignature::common_time();
        let ticks = ts.duration_ticks(index, ppq)?;
        Ok(Self {
            index,
            label: format!("{}", index + 1),
            duration_ticks: ticks,
            time_signature: ts,
            barline_start: StartBarline::Normal,
            barline_end: EndBarline::Normal,
            markers: BTreeSet::new(),
            jump: None,
            tempo_bpm_milli: None,
        })
    }

    pub fn with_barlines(mut self, start: StartBarline, end: EndBarline) -> Self {
        self.barline_start = start;
        self.barline_end = end;
        self
    }

    pub fn with_marker(mut self, marker: NavigationMarker) -> Self {
        self.markers.insert(marker);
        self
    }

    pub fn with_jump(mut self, jump: JumpDirective) -> Self {
        self.jump = Some(jump);
        self
    }

    pub fn with_duration_ticks(mut self, duration_ticks: u64) -> Self {
        self.duration_ticks = duration_ticks;
        self
    }

    pub fn with_tempo_bpm_milli(mut self, bpm_milli: u32) -> Self {
        self.tempo_bpm_milli = Some(bpm_milli);
        self
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaBracket {
    pub id: String,
    pub repeat_group_index: Option<usize>,
    pub start_measure: usize,
    pub end_measure: usize,
    pub passes: BTreeSet<u8>,
    pub is_open_ended: bool,
    pub discontinues_after: bool,
}

impl VoltaBracket {
    pub fn new(
        id: impl Into<String>,
        start_measure: usize,
        end_measure: usize,
        pass_list: &[u8],
    ) -> Self {
        let mut passes = BTreeSet::new();
        for p in pass_list {
            passes.insert(*p);
        }
        Self {
            id: id.into(),
            repeat_group_index: None,
            start_measure,
            end_measure,
            passes,
            is_open_ended: false,
            discontinues_after: false,
        }
    }

    pub fn with_group(mut self, group_index: usize) -> Self {
        self.repeat_group_index = Some(group_index);
        self
    }

    pub fn with_open_ended(mut self, open: bool) -> Self {
        self.is_open_ended = open;
        self
    }

    pub fn with_discontinues_after(mut self, discontinues: bool) -> Self {
        self.discontinues_after = discontinues;
        self
    }

    pub fn matches_pass(&self, pass: u8) -> bool {
        if self.passes.contains(&pass) {
            return true;
        }
        if self.is_open_ended {
            if let Some(last) = self.passes.iter().next_back() {
                return pass >= *last;
            }
        }
        false
    }

    pub fn covers_measure(&self, measure_index: usize) -> bool {
        measure_index >= self.start_measure && measure_index <= self.end_measure
    }

    pub fn max_pass(&self) -> u8 {
        self.passes.iter().next_back().copied().unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatSpan {
    pub id: usize,
    pub start_measure: usize,
    pub end_measure: usize,
    pub depth: usize,
    pub total_passes: u8,
    pub implicit_start_from_beginning: bool,
    pub voltas: Vec<VoltaBracket>,
}

impl RepeatSpan {
    pub fn contains_measure(&self, measure_index: usize) -> bool {
        measure_index >= self.start_measure && measure_index <= self.end_measure
    }

    pub fn effective_total_passes(&self) -> u8 {
        let mut max_volta_pass = 0u8;
        for v in &self.voltas {
            let vp = v.max_pass();
            if vp > max_volta_pass {
                max_volta_pass = vp;
            }
        }
        if max_volta_pass > self.total_passes {
            max_volta_pass
        } else {
            self.total_passes
        }
    }

    pub fn active_volta_for_pass(&self, measure_index: usize, pass: u8) -> Option<&VoltaBracket> {
        self.voltas
            .iter()
            .find(|v| v.covers_measure(measure_index) && v.matches_pass(pass))
    }

    pub fn volta_at_measure(&self, measure_index: usize) -> Option<&VoltaBracket> {
        self.voltas.iter().find(|v| v.covers_measure(measure_index))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RepeatAfterJumpPolicy {
    IgnoreRepeats,
    HonorRepeats,
    IgnoreTopLevelOnly,
    HonorOnlyNested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CodaTriggerMode {
    OnlyAfterJump,
    AlwaysWhenActive,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnclosedRepeatPolicy {
    Error,
    ImplicitFromStart,
    IgnoreEndBarline,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackOrderConfig {
    pub repeat_after_jump: RepeatAfterJumpPolicy,
    pub implicit_repeat_from_measure_zero: bool,
    pub unclosed_repeat_policy: UnclosedRepeatPolicy,
    pub coda_trigger_mode: CodaTriggerMode,
    pub max_total_measures: usize,
    pub max_transition_steps: usize,
    pub max_jump_executions: usize,
    pub max_repeat_stack_depth: usize,
    pub max_state_revisits: usize,
    pub ppq: u32,
    pub require_fine_after_jump: bool,
    pub validate_measure_reachability: bool,
    pub emit_warnings_as_errors: bool,
}

impl Default for PlaybackOrderConfig {
    fn default() -> Self {
        Self {
            repeat_after_jump: RepeatAfterJumpPolicy::IgnoreRepeats,
            implicit_repeat_from_measure_zero: true,
            unclosed_repeat_policy: UnclosedRepeatPolicy::ImplicitFromStart,
            coda_trigger_mode: CodaTriggerMode::OnlyAfterJump,
            max_total_measures: DEFAULT_MAX_TOTAL_MEASURES,
            max_transition_steps: DEFAULT_MAX_TRANSITION_STEPS,
            max_jump_executions: DEFAULT_MAX_JUMP_EXECUTIONS,
            max_repeat_stack_depth: DEFAULT_MAX_REPEAT_STACK_DEPTH,
            max_state_revisits: DEFAULT_MAX_STATE_REVISITS,
            ppq: DEFAULT_PPQ,
            require_fine_after_jump: false,
            validate_measure_reachability: false,
            emit_warnings_as_errors: false,
        }
    }
}

impl PlaybackOrderConfig {
    pub fn validate(&self) -> Result<(), PlaybackOrderError> {
        let checks = [
            (
                self.max_total_measures,
                "max_total_measures",
                "最大展开小节数必须大于 0",
            ),
            (
                self.max_transition_steps,
                "max_transition_steps",
                "最大转移步数必须大于 0",
            ),
            (
                self.max_jump_executions,
                "max_jump_executions",
                "最大跳转次数必须大于 0",
            ),
            (
                self.max_repeat_stack_depth,
                "max_repeat_stack_depth",
                "最大反复嵌套深度必须大于 0",
            ),
            (
                self.max_state_revisits,
                "max_state_revisits",
                "状态重复访问上限必须大于 0",
            ),
            (self.ppq as usize, "ppq", "每四分音符 tick 数必须大于 0"),
        ];
        for (value, field, detail) in checks {
            if value == 0 {
                return Err(PlaybackOrderError::InvalidConfig {
                    field: field.to_string(),
                    detail: detail.to_string(),
                });
            }
        }
        Ok(())
    }

    pub fn should_honor_repeat(&self, after_jump: bool, depth: usize) -> bool {
        if !after_jump {
            return true;
        }
        match self.repeat_after_jump {
            RepeatAfterJumpPolicy::IgnoreRepeats => false,
            RepeatAfterJumpPolicy::HonorRepeats => true,
            RepeatAfterJumpPolicy::IgnoreTopLevelOnly | RepeatAfterJumpPolicy::HonorOnlyNested => {
                depth > 0
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScorePlaybackGraph {
    pub measure_count: usize,
    pub repeat_spans: Vec<RepeatSpan>,
    pub segno_measure: Option<usize>,
    pub coda_measure: Option<usize>,
    pub to_coda_measure: Option<usize>,
    pub fine_measure: Option<usize>,
    pub jump_measures: BTreeMap<usize, JumpDirective>,
    pub warnings: Vec<OrderDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaCoverageReport {
    pub span_id: usize,
    pub expected_passes: BTreeSet<u8>,
    pub covered_passes: BTreeSet<u8>,
    pub missing_passes: BTreeSet<u8>,
    pub overlapping_pairs: Vec<(String, String)>,
    pub is_complete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub diagnostics: Vec<OrderDiagnostic>,
    pub is_valid: bool,
    pub error_count: usize,
    pub warning_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpansionReason {
    LinearAdvance,
    RepeatBackwardJump { span_id: usize, pass: u8 },
    VoltaEntry { volta_id: String, pass: u8 },
    VoltaSkip { skipped_count: usize },
    DaCapoJump,
    DalSegnoJump,
    ToCodaJump,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JumpTraceKind {
    RepeatBack,
    VoltaBranch,
    DaCapo,
    DalSegno,
    ToCoda,
    FineExit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpTraceEvent {
    pub step_index: usize,
    pub from_measure: usize,
    pub to_measure: usize,
    pub kind: JumpTraceKind,
    pub pass_context: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedMeasure {
    pub step_index: usize,
    pub measure_index: usize,
    pub label: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub duration_ticks: u64,
    pub active_pass: u8,
    pub active_volta_id: Option<String>,
    pub after_jump: bool,
    pub in_coda: bool,
    pub reason: ExpansionReason,
    pub tempo_bpm_milli: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackOrderPlan {
    pub entries: Vec<ExpandedMeasure>,
    pub total_duration_ticks: u64,
    pub total_measures: usize,
    pub jump_trace: Vec<JumpTraceEvent>,
    pub visited_measures: BTreeSet<usize>,
    pub unvisited_measures: BTreeSet<usize>,
    pub repeat_pass_counts: BTreeMap<usize, u8>,
    pub diagnostics: Vec<OrderDiagnostic>,
    pub fingerprint_hex: String,
}

impl PlaybackOrderPlan {
    pub fn measure_sequence(&self) -> Vec<usize> {
        self.entries.iter().map(|e| e.measure_index).collect()
    }

    pub fn locate_tick(&self, tick: u64) -> Option<&ExpandedMeasure> {
        self.entries
            .iter()
            .find(|entry| tick >= entry.start_tick && tick < entry.end_tick)
    }

    pub fn occurrences_of_measure(&self, measure_index: usize) -> Vec<&ExpandedMeasure> {
        self.entries
            .iter()
            .filter(|entry| entry.measure_index == measure_index)
            .collect()
    }

    pub fn duration_ms_at_bpm(&self, bpm_milli: u32, ppq: u32) -> Result<u64, PlaybackOrderError> {
        if bpm_milli == 0 {
            return Err(PlaybackOrderError::InvalidTempo { bpm_milli });
        }
        if ppq == 0 {
            return Err(PlaybackOrderError::InvalidConfig {
                field: "ppq".to_string(),
                detail: "每四分音符 tick 数必须大于 0".to_string(),
            });
        }
        let numerator = u128::from(self.total_duration_ticks)
            .checked_mul(60_000_000)
            .ok_or(PlaybackOrderError::DurationOverflow { measure_index: 0 })?;
        let denominator = u128::from(bpm_milli)
            .checked_mul(u128::from(ppq))
            .ok_or(PlaybackOrderError::DurationOverflow { measure_index: 0 })?;
        u64::try_from(numerator / denominator)
            .map_err(|_| PlaybackOrderError::DurationOverflow { measure_index: 0 })
    }

    pub fn total_duration_ms_with_tempo_map(
        &self,
        default_bpm_milli: u32,
        ppq: u32,
    ) -> Result<u64, PlaybackOrderError> {
        if default_bpm_milli == 0 {
            return Err(PlaybackOrderError::InvalidTempo {
                bpm_milli: default_bpm_milli,
            });
        }
        if ppq == 0 {
            return Err(PlaybackOrderError::InvalidConfig {
                field: "ppq".to_string(),
                detail: "每四分音符 tick 数必须大于 0".to_string(),
            });
        }
        let mut current_bpm_milli = default_bpm_milli;
        let mut total_micros = 0u128;
        for entry in &self.entries {
            if let Some(tempo) = entry.tempo_bpm_milli {
                if tempo == 0 {
                    return Err(PlaybackOrderError::InvalidTempo { bpm_milli: tempo });
                }
                current_bpm_milli = tempo;
            }
            let num = u128::from(entry.duration_ticks)
                .checked_mul(60_000_000_000)
                .ok_or(PlaybackOrderError::DurationOverflow {
                    measure_index: entry.measure_index,
                })?;
            let den = u128::from(current_bpm_milli)
                .checked_mul(u128::from(ppq))
                .ok_or(PlaybackOrderError::DurationOverflow {
                    measure_index: entry.measure_index,
                })?;
            total_micros = total_micros.checked_add(num / den).ok_or(
                PlaybackOrderError::DurationOverflow {
                    measure_index: entry.measure_index,
                },
            )?;
        }
        let fallback_idx = self.entries.last().map(|e| e.measure_index).unwrap_or(0);
        u64::try_from(total_micros / 1000).map_err(|_| PlaybackOrderError::DurationOverflow {
            measure_index: fallback_idx,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanDiff {
    pub is_identical: bool,
    pub first_mismatch_step: Option<usize>,
    pub left_total_measures: usize,
    pub right_total_measures: usize,
    pub left_duration_ticks: u64,
    pub right_duration_ticks: u64,
    pub left_fingerprint: String,
    pub right_fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ExecutionStateKey {
    measure_index: usize,
    after_jump: bool,
    in_coda: bool,
    span_passes: Vec<(usize, u8)>,
}

fn hash_bytes(state: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *state ^= u64::from(*byte);
        *state = state.wrapping_mul(FNV1A_PRIME);
    }
}

fn compute_plan_fingerprint(entries: &[ExpandedMeasure], total_ticks: u64) -> String {
    let mut h = FNV1A_OFFSET_BASIS;
    hash_bytes(&mut h, &total_ticks.to_le_bytes());
    hash_bytes(&mut h, &(entries.len() as u64).to_le_bytes());
    for entry in entries {
        hash_bytes(&mut h, &(entry.measure_index as u64).to_le_bytes());
        hash_bytes(&mut h, &entry.start_tick.to_le_bytes());
        hash_bytes(&mut h, &entry.duration_ticks.to_le_bytes());
        hash_bytes(
            &mut h,
            &[
                entry.active_pass,
                u8::from(entry.after_jump),
                u8::from(entry.in_coda),
            ],
        );
        if let Some(vid) = &entry.active_volta_id {
            hash_bytes(&mut h, vid.as_bytes());
        }
    }
    format!("{:016x}", h)
}

fn validate_measure_list(measures: &[MeasureSpec]) -> Result<(), PlaybackOrderError> {
    if measures.is_empty() {
        return Err(PlaybackOrderError::EmptyScore);
    }
    let mut seen = BTreeSet::new();
    for (expected, measure) in measures.iter().enumerate() {
        if !seen.insert(measure.index) {
            return Err(PlaybackOrderError::DuplicateMeasureIndex {
                index: measure.index,
            });
        }
        if measure.index != expected {
            return Err(PlaybackOrderError::InvalidMeasureSequence {
                expected,
                actual: measure.index,
            });
        }
        if measure.duration_ticks == 0 {
            return Err(PlaybackOrderError::ZeroMeasureDuration {
                index: measure.index,
            });
        }
        if !measure.time_signature.is_valid() {
            return Err(PlaybackOrderError::InvalidTimeSignature {
                index: measure.index,
                numerator: measure.time_signature.numerator,
                denominator: measure.time_signature.denominator,
            });
        }
        if let Some(tempo) = measure.tempo_bpm_milli {
            if tempo == 0 {
                return Err(PlaybackOrderError::InvalidTempo { bpm_milli: tempo });
            }
        }
    }
    Ok(())
}

pub fn pair_repeat_barlines(
    measures: &[MeasureSpec],
    config: &PlaybackOrderConfig,
) -> Result<(Vec<RepeatSpan>, Vec<OrderDiagnostic>), PlaybackOrderError> {
    let mut spans: Vec<RepeatSpan> = Vec::new();
    let mut warnings: Vec<OrderDiagnostic> = Vec::new();
    let mut open_stack: Vec<usize> = Vec::new();
    let mut next_span_id = 0usize;

    for measure in measures {
        if measure.barline_start == StartBarline::RepeatStart {
            if open_stack.len() >= config.max_repeat_stack_depth {
                return Err(PlaybackOrderError::NestedRepeatLimitExceeded {
                    index: measure.index,
                    max_depth: config.max_repeat_stack_depth,
                });
            }
            open_stack.push(measure.index);
        }

        if let EndBarline::RepeatEnd { times } = measure.barline_end {
            if times < 2 {
                return Err(PlaybackOrderError::InvalidRepeatCount {
                    index: measure.index,
                    times,
                });
            }
            if let Some(start_measure) = open_stack.pop() {
                spans.push(RepeatSpan {
                    id: next_span_id,
                    start_measure,
                    end_measure: measure.index,
                    depth: open_stack.len(),
                    total_passes: times,
                    implicit_start_from_beginning: false,
                    voltas: Vec::new(),
                });
                next_span_id += 1;
            } else {
                match config.unclosed_repeat_policy {
                    UnclosedRepeatPolicy::Error => {
                        return Err(PlaybackOrderError::UnmatchedRepeatEnd {
                            index: measure.index,
                        });
                    }
                    UnclosedRepeatPolicy::ImplicitFromStart => {
                        if !config.implicit_repeat_from_measure_zero {
                            return Err(PlaybackOrderError::UnmatchedRepeatEnd {
                                index: measure.index,
                            });
                        }
                        spans.push(RepeatSpan {
                            id: next_span_id,
                            start_measure: 0,
                            end_measure: measure.index,
                            depth: 0,
                            total_passes: times,
                            implicit_start_from_beginning: true,
                            voltas: Vec::new(),
                        });
                        warnings.push(OrderDiagnostic::warning(
                            DiagnosticCode::UnmatchedRepeatEnd,
                            Some(measure.index),
                            "未找到显式反复起始线，已按规范隐式回到第 1 小节".to_string(),
                        ));
                        next_span_id += 1;
                    }
                    UnclosedRepeatPolicy::IgnoreEndBarline => {
                        warnings.push(OrderDiagnostic::warning(
                            DiagnosticCode::UnmatchedRepeatEnd,
                            Some(measure.index),
                            "未找到配对反复起始线，已忽略该反复结束小节线".to_string(),
                        ));
                    }
                }
            }
        }
    }

    if let Some(unclosed_start) = open_stack.pop() {
        match config.unclosed_repeat_policy {
            UnclosedRepeatPolicy::Error => {
                return Err(PlaybackOrderError::UnclosedRepeatStart {
                    index: unclosed_start,
                });
            }
            UnclosedRepeatPolicy::ImplicitFromStart | UnclosedRepeatPolicy::IgnoreEndBarline => {
                warnings.push(OrderDiagnostic::warning(
                    DiagnosticCode::UnclosedRepeatStart,
                    Some(unclosed_start),
                    "检测到未闭合的反复起始小节线，已忽略其回跳行为".to_string(),
                ));
            }
        }
    }

    spans.sort_by_key(|s| (s.start_measure, s.end_measure, s.id));
    Ok((spans, warnings))
}

pub fn attach_voltas_to_spans(
    spans: &mut [RepeatSpan],
    voltas: &[VoltaBracket],
    measure_count: usize,
) -> Result<Vec<OrderDiagnostic>, PlaybackOrderError> {
    let mut warnings = Vec::new();
    let mut seen_ids = BTreeSet::new();

    for volta in voltas {
        if !seen_ids.insert(volta.id.clone()) {
            return Err(PlaybackOrderError::InvalidVolta {
                volta_id: volta.id.clone(),
                detail: "跳房标记编号重复".to_string(),
            });
        }
        if volta.passes.is_empty() {
            return Err(PlaybackOrderError::InvalidVolta {
                volta_id: volta.id.clone(),
                detail: "跳房适用遍数集合不能为空".to_string(),
            });
        }
        if volta.passes.contains(&0) {
            return Err(PlaybackOrderError::InvalidVolta {
                volta_id: volta.id.clone(),
                detail: "跳房遍数编号必须从 1 开始，不能包含 0".to_string(),
            });
        }
        if volta.start_measure > volta.end_measure || volta.end_measure >= measure_count {
            return Err(PlaybackOrderError::InvalidVolta {
                volta_id: volta.id.clone(),
                detail: format!(
                    "跳房小节范围 [{}..={}] 超出乐谱边界（共 {} 小节）",
                    volta.start_measure, volta.end_measure, measure_count
                ),
            });
        }

        let target_span_idx = if let Some(group_idx) = volta.repeat_group_index {
            spans
                .iter()
                .position(|s| s.id == group_idx)
                .ok_or_else(|| PlaybackOrderError::InvalidVolta {
                    volta_id: volta.id.clone(),
                    detail: format!("指定的反复组编号 {} 不存在", group_idx),
                })?
        } else {
            let mut best: Option<(usize, usize)> = None;
            for (idx, span) in spans.iter().enumerate() {
                let starts_inside = volta.start_measure >= span.start_measure
                    && volta.start_measure <= span.end_measure;
                let near_end = volta.start_measure == span.end_measure.saturating_add(1);
                if starts_inside || near_end {
                    let width = span.end_measure.saturating_sub(span.start_measure);
                    if best.map(|(_, w)| width < w).unwrap_or(true) {
                        best = Some((idx, width));
                    }
                }
            }
            best.map(|(idx, _)| idx)
                .ok_or_else(|| PlaybackOrderError::InvalidVolta {
                    volta_id: volta.id.clone(),
                    detail: "未找到包含该跳房的反复区间".to_string(),
                })?
        };

        spans[target_span_idx].voltas.push(volta.clone());
    }

    for span in spans.iter_mut() {
        span.voltas
            .sort_by_key(|v| (v.start_measure, v.end_measure, v.id.clone()));
        let mut pass_owner: BTreeMap<u8, String> = BTreeMap::new();
        for i in 0..span.voltas.len() {
            let current = &span.voltas[i];
            for pass in &current.passes {
                if let Some(prev_id) = pass_owner.get(pass) {
                    return Err(PlaybackOrderError::InvalidVolta {
                        volta_id: current.id.clone(),
                        detail: format!("第 {} 遍已被同反复组内的跳房 {} 占用", pass, prev_id),
                    });
                }
                pass_owner.insert(*pass, current.id.clone());
            }
            if i + 1 < span.voltas.len() && span.voltas[i + 1].start_measure <= current.end_measure
            {
                return Err(PlaybackOrderError::InvalidVolta {
                    volta_id: span.voltas[i + 1].id.clone(),
                    detail: format!("与跳房 {} 的小节区间发生重叠", current.id),
                });
            }
        }

        let coverage = validate_volta_pass_coverage(span);
        if !coverage.is_complete && !span.voltas.is_empty() {
            let missing_str: Vec<String> = coverage
                .missing_passes
                .iter()
                .map(|p| format!("{}", p))
                .collect();
            warnings.push(OrderDiagnostic::warning(
                DiagnosticCode::IncompleteVoltaCoverage,
                Some(span.start_measure),
                format!(
                    "反复组 {} 的跳房未覆盖第 {} 遍，缺少对应跳房的小节将被跳过",
                    span.id,
                    missing_str.join("、")
                ),
            ));
        }
    }

    Ok(warnings)
}

pub fn validate_volta_pass_coverage(span: &RepeatSpan) -> VoltaCoverageReport {
    let total = span.effective_total_passes();
    let expected_passes: BTreeSet<u8> = (1..=total).collect();
    let covered_passes: BTreeSet<u8> = (1..=total)
        .filter(|p| span.voltas.iter().any(|v| v.matches_pass(*p)))
        .collect();
    let missing_passes: BTreeSet<u8> = expected_passes
        .difference(&covered_passes)
        .copied()
        .collect();

    let mut overlapping_pairs = Vec::new();
    for i in 0..span.voltas.len() {
        for j in (i + 1)..span.voltas.len() {
            let a = &span.voltas[i];
            let b = &span.voltas[j];
            let ranges_overlap =
                a.start_measure <= b.end_measure && b.start_measure <= a.end_measure;
            let passes_overlap = !a.passes.is_disjoint(&b.passes);
            if ranges_overlap || passes_overlap {
                overlapping_pairs.push((a.id.clone(), b.id.clone()));
            }
        }
    }

    VoltaCoverageReport {
        span_id: span.id,
        is_complete: missing_passes.is_empty() && overlapping_pairs.is_empty(),
        expected_passes,
        covered_passes,
        missing_passes,
        overlapping_pairs,
    }
}

fn assign_unique_marker(
    slot: &mut Option<usize>,
    marker: NavigationMarker,
    measure_index: usize,
) -> Result<(), PlaybackOrderError> {
    if let Some(first_index) = *slot {
        return Err(PlaybackOrderError::DuplicateMarker {
            marker: marker.display_name().to_string(),
            first_index,
            second_index: measure_index,
        });
    }
    *slot = Some(measure_index);
    Ok(())
}

pub fn build_playback_graph(
    measures: &[MeasureSpec],
    voltas: &[VoltaBracket],
    config: &PlaybackOrderConfig,
) -> Result<ScorePlaybackGraph, PlaybackOrderError> {
    config.validate()?;
    validate_measure_list(measures)?;

    let (mut repeat_spans, mut warnings) = pair_repeat_barlines(measures, config)?;
    warnings.extend(attach_voltas_to_spans(
        &mut repeat_spans,
        voltas,
        measures.len(),
    )?);

    let mut segno_measure = None;
    let mut coda_measure = None;
    let mut to_coda_measure = None;
    let mut fine_measure = None;
    let mut jump_measures = BTreeMap::new();

    for measure in measures {
        for marker in &measure.markers {
            match marker {
                NavigationMarker::Segno => {
                    assign_unique_marker(&mut segno_measure, *marker, measure.index)?
                }
                NavigationMarker::Coda => {
                    assign_unique_marker(&mut coda_measure, *marker, measure.index)?
                }
                NavigationMarker::ToCoda => {
                    assign_unique_marker(&mut to_coda_measure, *marker, measure.index)?
                }
                NavigationMarker::Fine => {
                    assign_unique_marker(&mut fine_measure, *marker, measure.index)?
                }
                NavigationMarker::SectionStart => {}
            }
        }
        if let Some(jump) = measure.jump {
            jump_measures.insert(measure.index, jump);
        }
    }

    let mut has_al_coda_jump = false;
    let mut has_al_fine_jump = false;
    for (idx, jump) in &jump_measures {
        if jump.requires_segno() && segno_measure.is_none() {
            return Err(PlaybackOrderError::MissingTargetMarker {
                marker: "Segno".to_string(),
                jump_measure: *idx,
            });
        }
        if jump.requires_coda() {
            has_al_coda_jump = true;
            if coda_measure.is_none() {
                return Err(PlaybackOrderError::MissingTargetMarker {
                    marker: "Coda".to_string(),
                    jump_measure: *idx,
                });
            }
            if to_coda_measure.is_none() && !matches!(jump, JumpDirective::ToCodaJump) {
                return Err(PlaybackOrderError::MissingTargetMarker {
                    marker: "To Coda".to_string(),
                    jump_measure: *idx,
                });
            }
        }
        if jump.requires_fine() {
            has_al_fine_jump = true;
            if fine_measure.is_none() {
                return Err(PlaybackOrderError::MissingTargetMarker {
                    marker: "Fine".to_string(),
                    jump_measure: *idx,
                });
            }
        }
    }

    if has_al_coda_jump && has_al_fine_jump {
        let first_idx = jump_measures.keys().next().copied().unwrap_or(0);
        return Err(PlaybackOrderError::ConflictingJumpDirective {
            index: first_idx,
            detail: "同一份乐谱中同时存在 al Coda 与 al Fine 回跳指令".to_string(),
        });
    }

    if config.require_fine_after_jump && !jump_measures.is_empty() && fine_measure.is_none() {
        let first_idx = jump_measures.keys().next().copied().unwrap_or(0);
        return Err(PlaybackOrderError::MissingTargetMarker {
            marker: "Fine".to_string(),
            jump_measure: first_idx,
        });
    }

    Ok(ScorePlaybackGraph {
        measure_count: measures.len(),
        repeat_spans,
        segno_measure,
        coda_measure,
        to_coda_measure,
        fine_measure,
        jump_measures,
        warnings,
    })
}

fn find_innermost_active_volta<'a>(
    spans: &'a [RepeatSpan],
    measure_index: usize,
    span_passes: &BTreeMap<usize, u8>,
) -> Option<(&'a RepeatSpan, &'a VoltaBracket, u8)> {
    let mut best: Option<(&RepeatSpan, &VoltaBracket, u8)> = None;
    for span in spans {
        if let Some(volta) = span.volta_at_measure(measure_index) {
            let pass = span_passes.get(&span.id).copied().unwrap_or(1);
            if best
                .map(|(prev, _, _)| span.depth >= prev.depth)
                .unwrap_or(true)
            {
                best = Some((span, volta, pass));
            }
        }
    }
    best
}

fn find_innermost_span_ending_at(
    spans: &[RepeatSpan],
    measure_index: usize,
) -> Option<&RepeatSpan> {
    let mut best: Option<&RepeatSpan> = None;
    for span in spans {
        if span.end_measure == measure_index
            && best.map(|prev| span.depth >= prev.depth).unwrap_or(true)
        {
            best = Some(span);
        }
    }
    best
}

fn current_pass_for_measure(
    spans: &[RepeatSpan],
    measure_index: usize,
    span_passes: &BTreeMap<usize, u8>,
) -> u8 {
    let mut best_depth: Option<usize> = None;
    let mut pass = 1u8;
    for span in spans {
        if span.contains_measure(measure_index)
            && best_depth.map(|d| span.depth >= d).unwrap_or(true)
        {
            best_depth = Some(span.depth);
            pass = span_passes.get(&span.id).copied().unwrap_or(1);
        }
    }
    pass
}

fn reset_inner_span_passes(
    spans: &[RepeatSpan],
    parent: &RepeatSpan,
    span_passes: &mut BTreeMap<usize, u8>,
) {
    for span in spans {
        if span.id != parent.id
            && span.start_measure >= parent.start_measure
            && span.end_measure <= parent.end_measure
            && span.depth > parent.depth
        {
            span_passes.insert(span.id, 1);
        }
    }
}

fn is_coda_jump_ready(
    config: &PlaybackOrderConfig,
    after_jump: bool,
    in_coda: bool,
    coda_armed: bool,
) -> bool {
    if in_coda {
        return false;
    }
    match config.coda_trigger_mode {
        CodaTriggerMode::OnlyAfterJump => after_jump && coda_armed,
        CodaTriggerMode::AlwaysWhenActive => coda_armed || after_jump,
        CodaTriggerMode::Disabled => false,
    }
}

pub fn expand_playback_order(
    measures: &[MeasureSpec],
    voltas: &[VoltaBracket],
    config: &PlaybackOrderConfig,
) -> Result<PlaybackOrderPlan, PlaybackOrderError> {
    let graph = build_playback_graph(measures, voltas, config)?;
    let mut diagnostics = graph.warnings.clone();

    if config.emit_warnings_as_errors && !diagnostics.is_empty() {
        return Err(PlaybackOrderError::WarningsAsErrors {
            count: diagnostics.len(),
            first_message: diagnostics[0].to_string(),
        });
    }

    let mut span_passes: BTreeMap<usize, u8> =
        graph.repeat_spans.iter().map(|s| (s.id, 1)).collect();
    let mut entries: Vec<ExpandedMeasure> = Vec::new();
    let mut jump_trace: Vec<JumpTraceEvent> = Vec::new();
    let mut visited_measures: BTreeSet<usize> = BTreeSet::new();
    let mut executed_jumps: BTreeSet<usize> = BTreeSet::new();
    let mut state_visits: BTreeMap<ExecutionStateKey, usize> = BTreeMap::new();

    let mut cursor = 0usize;
    let mut current_tick = 0u64;
    let mut total_steps = 0usize;
    let mut jump_count = 0usize;
    let mut after_jump = false;
    let mut in_coda = false;
    let mut coda_armed = false;
    let mut fine_armed = false;
    let mut pending_reason = ExpansionReason::LinearAdvance;

    while cursor < measures.len() {
        total_steps += 1;
        if total_steps > config.max_transition_steps {
            return Err(PlaybackOrderError::StepBudgetExceeded {
                limit: config.max_transition_steps,
            });
        }

        let state_key = ExecutionStateKey {
            measure_index: cursor,
            after_jump,
            in_coda,
            span_passes: span_passes.iter().map(|(k, v)| (*k, *v)).collect(),
        };
        let visits = state_visits.entry(state_key).or_insert(0);
        *visits += 1;
        if *visits > config.max_state_revisits {
            return Err(PlaybackOrderError::CycleDetected {
                measure_index: cursor,
                revisits: *visits,
            });
        }

        if let Some((span, volta, pass)) =
            find_innermost_active_volta(&graph.repeat_spans, cursor, &span_passes)
        {
            let honor_repeat = config.should_honor_repeat(after_jump, span.depth);
            if honor_repeat && !volta.matches_pass(pass) {
                let earlier_matched = span
                    .voltas
                    .iter()
                    .any(|v| v.end_measure < cursor && v.matches_pass(pass));
                if earlier_matched && pass < span.effective_total_passes() {
                    let next_pass = pass.saturating_add(1);
                    span_passes.insert(span.id, next_pass);
                    reset_inner_span_passes(&graph.repeat_spans, span, &mut span_passes);
                    jump_trace.push(JumpTraceEvent {
                        step_index: entries.len(),
                        from_measure: cursor.saturating_sub(1),
                        to_measure: span.start_measure,
                        kind: JumpTraceKind::RepeatBack,
                        pass_context: next_pass,
                    });
                    pending_reason = ExpansionReason::RepeatBackwardJump {
                        span_id: span.id,
                        pass: next_pass,
                    };
                    cursor = span.start_measure;
                    continue;
                }
                let next_cursor = volta.end_measure.saturating_add(1);
                jump_trace.push(JumpTraceEvent {
                    step_index: entries.len(),
                    from_measure: cursor,
                    to_measure: next_cursor,
                    kind: JumpTraceKind::VoltaBranch,
                    pass_context: pass,
                });
                pending_reason = ExpansionReason::VoltaSkip {
                    skipped_count: next_cursor.saturating_sub(cursor),
                };
                cursor = next_cursor;
                continue;
            }
            if honor_repeat && cursor == volta.start_measure {
                pending_reason = ExpansionReason::VoltaEntry {
                    volta_id: volta.id.clone(),
                    pass,
                };
            }
        }

        if entries.len() >= config.max_total_measures {
            return Err(PlaybackOrderError::MeasureLimitExceeded {
                limit: config.max_total_measures,
            });
        }

        let measure = &measures[cursor];
        let active_pass = current_pass_for_measure(&graph.repeat_spans, cursor, &span_passes);
        let active_volta_id =
            find_innermost_active_volta(&graph.repeat_spans, cursor, &span_passes).and_then(
                |(_, v, p)| {
                    if v.matches_pass(p) {
                        Some(v.id.clone())
                    } else {
                        None
                    }
                },
            );
        let end_tick = current_tick.checked_add(measure.duration_ticks).ok_or(
            PlaybackOrderError::DurationOverflow {
                measure_index: cursor,
            },
        )?;

        entries.push(ExpandedMeasure {
            step_index: entries.len(),
            measure_index: cursor,
            label: measure.label.clone(),
            start_tick: current_tick,
            end_tick,
            duration_ticks: measure.duration_ticks,
            active_pass,
            active_volta_id,
            after_jump,
            in_coda,
            reason: pending_reason.clone(),
            tempo_bpm_milli: measure.tempo_bpm_milli,
        });
        visited_measures.insert(cursor);
        current_tick = end_tick;
        pending_reason = ExpansionReason::LinearAdvance;

        if fine_armed && graph.fine_measure == Some(cursor) {
            jump_trace.push(JumpTraceEvent {
                step_index: entries.len().saturating_sub(1),
                from_measure: cursor,
                to_measure: measures.len(),
                kind: JumpTraceKind::FineExit,
                pass_context: active_pass,
            });
            break;
        }

        if is_coda_jump_ready(config, after_jump, in_coda, coda_armed)
            && (graph.to_coda_measure == Some(cursor)
                || matches!(measure.jump, Some(JumpDirective::ToCodaJump)))
        {
            if let Some(coda_idx) = graph.coda_measure {
                jump_count += 1;
                if jump_count > config.max_jump_executions {
                    return Err(PlaybackOrderError::JumpLimitExceeded {
                        limit: config.max_jump_executions,
                    });
                }
                jump_trace.push(JumpTraceEvent {
                    step_index: entries.len().saturating_sub(1),
                    from_measure: cursor,
                    to_measure: coda_idx,
                    kind: JumpTraceKind::ToCoda,
                    pass_context: active_pass,
                });
                in_coda = true;
                coda_armed = false;
                pending_reason = ExpansionReason::ToCodaJump;
                cursor = coda_idx;
                continue;
            }
        }

        if let Some(span) = find_innermost_span_ending_at(&graph.repeat_spans, cursor) {
            let honor_repeat = config.should_honor_repeat(after_jump, span.depth);
            let current_pass = span_passes.get(&span.id).copied().unwrap_or(1);
            let volta_blocks = span
                .active_volta_for_pass(cursor, current_pass)
                .map(|v| v.discontinues_after)
                .unwrap_or(false);
            if honor_repeat && !volta_blocks && current_pass < span.effective_total_passes() {
                let next_pass = current_pass.saturating_add(1);
                span_passes.insert(span.id, next_pass);
                reset_inner_span_passes(&graph.repeat_spans, span, &mut span_passes);
                jump_trace.push(JumpTraceEvent {
                    step_index: entries.len().saturating_sub(1),
                    from_measure: cursor,
                    to_measure: span.start_measure,
                    kind: JumpTraceKind::RepeatBack,
                    pass_context: next_pass,
                });
                pending_reason = ExpansionReason::RepeatBackwardJump {
                    span_id: span.id,
                    pass: next_pass,
                };
                cursor = span.start_measure;
                continue;
            }
        }

        if let Some(jump) = measure.jump {
            if jump.is_backward_jump() && executed_jumps.insert(cursor) {
                jump_count += 1;
                if jump_count > config.max_jump_executions {
                    return Err(PlaybackOrderError::JumpLimitExceeded {
                        limit: config.max_jump_executions,
                    });
                }
                match jump {
                    JumpDirective::DaCapo
                    | JumpDirective::DaCapoAlFine
                    | JumpDirective::DaCapoAlCoda => {
                        after_jump = true;
                        fine_armed = matches!(jump, JumpDirective::DaCapoAlFine);
                        coda_armed = matches!(jump, JumpDirective::DaCapoAlCoda);
                        jump_trace.push(JumpTraceEvent {
                            step_index: entries.len().saturating_sub(1),
                            from_measure: cursor,
                            to_measure: 0,
                            kind: JumpTraceKind::DaCapo,
                            pass_context: active_pass,
                        });
                        if config.repeat_after_jump == RepeatAfterJumpPolicy::HonorRepeats {
                            for span in &graph.repeat_spans {
                                span_passes.insert(span.id, 1);
                            }
                        }
                        pending_reason = ExpansionReason::DaCapoJump;
                        cursor = 0;
                        continue;
                    }
                    JumpDirective::DalSegno
                    | JumpDirective::DalSegnoAlFine
                    | JumpDirective::DalSegnoAlCoda => {
                        if let Some(segno_idx) = graph.segno_measure {
                            after_jump = true;
                            fine_armed = matches!(jump, JumpDirective::DalSegnoAlFine);
                            coda_armed = matches!(jump, JumpDirective::DalSegnoAlCoda);
                            jump_trace.push(JumpTraceEvent {
                                step_index: entries.len().saturating_sub(1),
                                from_measure: cursor,
                                to_measure: segno_idx,
                                kind: JumpTraceKind::DalSegno,
                                pass_context: active_pass,
                            });
                            if config.repeat_after_jump == RepeatAfterJumpPolicy::HonorRepeats {
                                for span in &graph.repeat_spans {
                                    if span.start_measure >= segno_idx {
                                        span_passes.insert(span.id, 1);
                                    }
                                }
                            }
                            pending_reason = ExpansionReason::DalSegnoJump;
                            cursor = segno_idx;
                            continue;
                        }
                    }
                    JumpDirective::ToCodaJump => {}
                }
            }
        }

        cursor += 1;
    }

    let unvisited_measures: BTreeSet<usize> = measures
        .iter()
        .map(|m| m.index)
        .filter(|idx| !visited_measures.contains(idx))
        .collect();

    if !unvisited_measures.is_empty() {
        let missing_list: Vec<usize> = unvisited_measures.iter().copied().collect();
        if config.validate_measure_reachability {
            return Err(PlaybackOrderError::UnreachableMeasures {
                indices: missing_list,
            });
        }
        diagnostics.push(OrderDiagnostic::warning(
            DiagnosticCode::UnreachableMeasure,
            missing_list.first().copied(),
            format!("存在 {} 个小节未出现在最终回放序列中", missing_list.len()),
        ));
    }

    let total_measures = entries.len();
    let fingerprint_hex = compute_plan_fingerprint(&entries, current_tick);
    Ok(PlaybackOrderPlan {
        entries,
        total_duration_ticks: current_tick,
        total_measures,
        jump_trace,
        visited_measures,
        unvisited_measures,
        repeat_pass_counts: span_passes,
        diagnostics,
        fingerprint_hex,
    })
}

pub fn validate_score_order(
    measures: &[MeasureSpec],
    voltas: &[VoltaBracket],
    config: &PlaybackOrderConfig,
) -> ValidationReport {
    match expand_playback_order(measures, voltas, config) {
        Ok(plan) => {
            let warning_count = plan
                .diagnostics
                .iter()
                .filter(|d| d.severity == RepeatErrorSeverity::Warning)
                .count();
            ValidationReport {
                diagnostics: plan.diagnostics,
                is_valid: true,
                error_count: 0,
                warning_count,
            }
        }
        Err(err) => {
            let diag = OrderDiagnostic::error(err.diagnostic_code(), None, err.to_string());
            ValidationReport {
                diagnostics: vec![diag],
                is_valid: false,
                error_count: 1,
                warning_count: 0,
            }
        }
    }
}

pub fn compare_plans(left: &PlaybackOrderPlan, right: &PlaybackOrderPlan) -> PlanDiff {
    let min_len = left.entries.len().min(right.entries.len());
    let mut first_mismatch_step = None;
    for i in 0..min_len {
        let (a, b) = (&left.entries[i], &right.entries[i]);
        if a.measure_index != b.measure_index
            || a.start_tick != b.start_tick
            || a.duration_ticks != b.duration_ticks
            || a.active_pass != b.active_pass
        {
            first_mismatch_step = Some(i);
            break;
        }
    }
    if first_mismatch_step.is_none() && left.entries.len() != right.entries.len() {
        first_mismatch_step = Some(min_len);
    }

    PlanDiff {
        is_identical: first_mismatch_step.is_none()
            && left.total_duration_ticks == right.total_duration_ticks
            && left.fingerprint_hex == right.fingerprint_hex,
        first_mismatch_step,
        left_total_measures: left.total_measures,
        right_total_measures: right.total_measures,
        left_duration_ticks: left.total_duration_ticks,
        right_duration_ticks: right.total_duration_ticks,
        left_fingerprint: left.fingerprint_hex.clone(),
        right_fingerprint: right.fingerprint_hex.clone(),
    }
}

pub fn verify_deterministic_expansion(
    measures: &[MeasureSpec],
    voltas: &[VoltaBracket],
    config: &PlaybackOrderConfig,
) -> Result<bool, PlaybackOrderError> {
    let first = expand_playback_order(measures, voltas, config)?;
    let second = expand_playback_order(measures, voltas, config)?;
    Ok(compare_plans(&first, &second).is_identical)
}

pub fn summarize_plan_chinese(plan: &PlaybackOrderPlan) -> String {
    let seq: Vec<String> = plan.entries.iter().map(|e| e.label.clone()).collect();
    format!(
        "共展开 {} 小节，总时值 {} tick，跳转事件 {} 次，指纹 {}，序列：{}",
        plan.total_measures,
        plan.total_duration_ticks,
        plan.jump_trace.len(),
        plan.fingerprint_hex,
        seq.join(" -> ")
    )
}

#[cfg(test)]
mod tests;
