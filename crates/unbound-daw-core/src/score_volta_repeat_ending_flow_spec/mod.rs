use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_EXPANDED_STEPS: usize = 4096;
const DEFAULT_MAX_REPEAT_STACK_DEPTH: usize = 16;
const DEFAULT_MAX_JUMP_STACK_DEPTH: usize = 8;
const DEFAULT_MAX_MEASURE_VISITS: u32 = 32;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BarlineRepeatKind {
    None,
    Start,
    End,
    StartAndEnd,
}

impl BarlineRepeatKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "普通小节线",
            Self::Start => "反复开始线",
            Self::End => "反复结束线",
            Self::StartAndEnd => "双向反复小节线",
        }
    }

    pub fn has_start(self) -> bool {
        matches!(self, Self::Start | Self::StartAndEnd)
    }

    pub fn has_end(self) -> bool {
        matches!(self, Self::End | Self::StartAndEnd)
    }
}

impl fmt::Display for BarlineRepeatKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoltaStatus {
    Closed,
    Open,
    Discontinued,
}

impl VoltaStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Closed => "闭合房子括号",
            Self::Open => "开放房子括号",
            Self::Discontinued => "中断房子括号",
        }
    }
}

impl fmt::Display for VoltaStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AnchorMarkKind {
    Segno,
    Coda,
    Fine,
    Custom,
}

impl AnchorMarkKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Segno => "记号处",
            Self::Coda => "尾声处",
            Self::Fine => "结束处",
            Self::Custom => "自定义锚点",
        }
    }
}

impl fmt::Display for AnchorMarkKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JumpDirectiveKind {
    DaCapo,
    DaCapoAlFine,
    DaCapoAlCoda,
    DalSegno,
    DalSegnoAlFine,
    DalSegnoAlCoda,
    ToCoda,
    JumpToMark,
}

impl JumpDirectiveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DaCapo => "从头反复",
            Self::DaCapoAlFine => "从头反复至结束处",
            Self::DaCapoAlCoda => "从头反复至尾声",
            Self::DalSegno => "从记号处反复",
            Self::DalSegnoAlFine => "从记号处反复至结束处",
            Self::DalSegnoAlCoda => "从记号处反复至尾声",
            Self::ToCoda => "跳转至尾声",
            Self::JumpToMark => "跳转至自定义锚点",
        }
    }

    pub fn is_backward_jump(self) -> bool {
        matches!(
            self,
            Self::DaCapo
                | Self::DaCapoAlFine
                | Self::DaCapoAlCoda
                | Self::DalSegno
                | Self::DalSegnoAlFine
                | Self::DalSegnoAlCoda
        )
    }

    pub fn activates_fine(self) -> bool {
        matches!(self, Self::DaCapoAlFine | Self::DalSegnoAlFine)
    }

    pub fn activates_coda(self) -> bool {
        matches!(self, Self::DaCapoAlCoda | Self::DalSegnoAlCoda)
    }
}

impl fmt::Display for JumpDirectiveKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RepeatAfterJumpPolicy {
    SkipRepeats,
    ReplayRepeats,
    PlayLastEndingOnly,
}

impl RepeatAfterJumpPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SkipRepeats => "跳转后跳过内部反复",
            Self::ReplayRepeats => "跳转后重演内部反复",
            Self::PlayLastEndingOnly => "跳转后仅演奏最终房子",
        }
    }
}

impl fmt::Display for RepeatAfterJumpPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FlowDiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl FlowDiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

impl fmt::Display for FlowDiagnosticSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FlowDiagnosticCode {
    EmptyScore,
    UnmatchedRepeatStart,
    UnmatchedRepeatEnd,
    InvalidVoltaNumber,
    DuplicateVoltaPass,
    OverlappingVoltaBracket,
    VoltaOutsideRepeat,
    GapInVoltaSequence,
    MissingAnchorTarget,
    DuplicateAnchorMark,
    LoopDetected,
    MaxStepsExceeded,
    JumpStackOverflow,
    FineBeforeJump,
    CodaWithoutToCoda,
}

impl FlowDiagnosticCode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EmptyScore => "总谱为空",
            Self::UnmatchedRepeatStart => "反复开始线未闭合",
            Self::UnmatchedRepeatEnd => "反复结束线缺少起点",
            Self::InvalidVoltaNumber => "房子编号非法",
            Self::DuplicateVoltaPass => "房子遍次重复",
            Self::OverlappingVoltaBracket => "房子括号区间重叠",
            Self::VoltaOutsideRepeat => "房子括号位于反复区间之外",
            Self::GapInVoltaSequence => "房子遍次序列存在断层",
            Self::MissingAnchorTarget => "跳转目标锚点缺失",
            Self::DuplicateAnchorMark => "锚点标记重复",
            Self::LoopDetected => "检测到控制流死循环",
            Self::MaxStepsExceeded => "展开小节步数超出上限",
            Self::JumpStackOverflow => "跳转栈深度超出上限",
            Self::FineBeforeJump => "结束处位于回跳指令之前",
            Self::CodaWithoutToCoda => "存在尾声标记但缺少跳转尾声指令",
        }
    }
}

impl fmt::Display for FlowDiagnosticCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowDiagnostic {
    pub severity: FlowDiagnosticSeverity,
    pub code: FlowDiagnosticCode,
    pub measure: Option<u32>,
    pub message_zh: String,
}

impl FlowDiagnostic {
    pub fn new(
        severity: FlowDiagnosticSeverity,
        code: FlowDiagnosticCode,
        measure: Option<u32>,
        message_zh: impl Into<String>,
    ) -> Self {
        Self {
            severity,
            code,
            measure,
            message_zh: message_zh.into(),
        }
    }
}

impl fmt::Display for FlowDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.measure {
            Some(m) => write!(
                f,
                "[{}][{}] 第 {} 小节：{}",
                self.severity.label_zh(),
                self.code.label_zh(),
                m,
                self.message_zh
            ),
            None => write!(
                f,
                "[{}][{}] {}",
                self.severity.label_zh(),
                self.code.label_zh(),
                self.message_zh
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoltaFlowError {
    EmptyScore,
    InvalidMeasureIndex {
        index: u32,
    },
    DuplicateMeasureIndex {
        index: u32,
    },
    InvalidRepeatTimes {
        measure: u32,
        times: u16,
    },
    InvalidVoltaRange {
        id: u32,
        start: u32,
        end: u32,
    },
    EmptyVoltaPasses {
        id: u32,
    },
    InvalidVoltaPassNumber {
        id: u32,
        pass: u16,
    },
    DuplicateVoltaPass {
        id: u32,
        pass: u16,
    },
    OverlappingVoltaBrackets {
        first_id: u32,
        second_id: u32,
    },
    MissingAnchorTarget {
        directive: JumpDirectiveKind,
        target: String,
    },
    DuplicateAnchorMark {
        kind: AnchorMarkKind,
        name: String,
    },
    UnmatchedRepeatEnd {
        measure: u32,
    },
    RepeatStackOverflow {
        depth: usize,
        limit: usize,
    },
    JumpStackOverflow {
        depth: usize,
        limit: usize,
    },
    LoopDetected {
        measure: u32,
        visits: u32,
        limit: u32,
    },
    MaxStepsExceeded {
        limit: usize,
    },
    InvalidConfig {
        reason_zh: String,
    },
}

impl VoltaFlowError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyScore => "总谱不包含任何小节，无法执行演奏展开".to_string(),
            Self::InvalidMeasureIndex { index } => {
                format!("小节编号 {} 非法，必须从 1 开始且连续有效", index)
            }
            Self::DuplicateMeasureIndex { index } => {
                format!("小节编号 {} 重复定义", index)
            }
            Self::InvalidRepeatTimes { measure, times } => {
                format!("第 {} 小节的反复次数 {} 非法，至少为 2 次", measure, times)
            }
            Self::InvalidVoltaRange { id, start, end } => {
                format!(
                    "房子括号 {} 的区间 [{}, {}] 非法，起点必须小于等于终点且大于 0",
                    id, start, end
                )
            }
            Self::EmptyVoltaPasses { id } => {
                format!("房子括号 {} 未声明任何有效遍次编号", id)
            }
            Self::InvalidVoltaPassNumber { id, pass } => {
                format!("房子括号 {} 包含非法遍次编号 {}，必须大于等于 1", id, pass)
            }
            Self::DuplicateVoltaPass { id, pass } => {
                format!("房子括号 {} 存在重复遍次编号 {}", id, pass)
            }
            Self::OverlappingVoltaBrackets {
                first_id,
                second_id,
            } => {
                format!("房子括号 {} 与 {} 存在区间重叠", first_id, second_id)
            }
            Self::MissingAnchorTarget { directive, target } => {
                format!(
                    "跳转指令 {} 找不到目标锚点 {}",
                    directive.label_zh(),
                    target
                )
            }
            Self::DuplicateAnchorMark { kind, name } => {
                format!("锚点 {}（{}）重复定义", kind.label_zh(), name)
            }
            Self::UnmatchedRepeatEnd { measure } => {
                format!("第 {} 小节的反复结束线缺少对应的反复开始线", measure)
            }
            Self::RepeatStackOverflow { depth, limit } => {
                format!("反复嵌套栈深度 {} 超出上限 {}", depth, limit)
            }
            Self::JumpStackOverflow { depth, limit } => {
                format!("跳转返回栈深度 {} 超出上限 {}", depth, limit)
            }
            Self::LoopDetected {
                measure,
                visits,
                limit,
            } => {
                format!(
                    "第 {} 小节访问次数达 {}（上限 {}），判定为控制流死循环",
                    measure, visits, limit
                )
            }
            Self::MaxStepsExceeded { limit } => {
                format!("展开后的演奏小节序列超过最大步数上限 {}", limit)
            }
            Self::InvalidConfig { reason_zh } => {
                format!("控制流配置非法：{}", reason_zh)
            }
        }
    }
}

impl fmt::Display for VoltaFlowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for VoltaFlowError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureNode {
    pub index: u32,
    pub barline_repeat: BarlineRepeatKind,
    pub repeat_times: u16,
    pub duration_ticks: u64,
}

impl MeasureNode {
    pub fn new(index: u32, duration_ticks: u64) -> Self {
        Self {
            index,
            barline_repeat: BarlineRepeatKind::None,
            repeat_times: 2,
            duration_ticks,
        }
    }

    pub fn with_repeat(mut self, kind: BarlineRepeatKind, repeat_times: u16) -> Self {
        self.barline_repeat = kind;
        self.repeat_times = repeat_times;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaBracket {
    pub id: u32,
    pub start_measure: u32,
    pub end_measure: u32,
    pub pass_numbers: Vec<u16>,
    pub status: VoltaStatus,
    pub label: String,
}

impl VoltaBracket {
    pub fn new(
        id: u32,
        start_measure: u32,
        end_measure: u32,
        pass_numbers: Vec<u16>,
        status: VoltaStatus,
    ) -> Self {
        let label = format_volta_label(&pass_numbers);
        Self {
            id,
            start_measure,
            end_measure,
            pass_numbers,
            status,
            label,
        }
    }

    pub fn matches_pass(&self, pass: u16) -> bool {
        self.pass_numbers.contains(&pass)
    }

    pub fn max_pass(&self) -> u16 {
        self.pass_numbers.iter().copied().max().unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorMark {
    pub measure: u32,
    pub kind: AnchorMarkKind,
    pub name: String,
}

impl AnchorMark {
    pub fn new(measure: u32, kind: AnchorMarkKind, name: impl Into<String>) -> Self {
        Self {
            measure,
            kind,
            name: name.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpDirective {
    pub measure: u32,
    pub kind: JumpDirectiveKind,
    pub target_name: String,
    pub trigger_pass: u16,
    pub max_executions: u16,
    pub repeat_policy: RepeatAfterJumpPolicy,
}

impl JumpDirective {
    pub fn new(
        measure: u32,
        kind: JumpDirectiveKind,
        target_name: impl Into<String>,
        repeat_policy: RepeatAfterJumpPolicy,
    ) -> Self {
        Self {
            measure,
            kind,
            target_name: target_name.into(),
            trigger_pass: 1,
            max_executions: 1,
            repeat_policy,
        }
    }

    pub fn with_trigger(mut self, trigger_pass: u16, max_executions: u16) -> Self {
        self.trigger_pass = trigger_pass;
        self.max_executions = max_executions;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowConfig {
    pub max_expanded_steps: usize,
    pub max_repeat_stack_depth: usize,
    pub max_jump_stack_depth: usize,
    pub max_measure_visits: u32,
    pub allow_implicit_start_repeat: bool,
    pub default_repeat_after_jump: RepeatAfterJumpPolicy,
}

impl Default for FlowConfig {
    fn default() -> Self {
        Self {
            max_expanded_steps: DEFAULT_MAX_EXPANDED_STEPS,
            max_repeat_stack_depth: DEFAULT_MAX_REPEAT_STACK_DEPTH,
            max_jump_stack_depth: DEFAULT_MAX_JUMP_STACK_DEPTH,
            max_measure_visits: DEFAULT_MAX_MEASURE_VISITS,
            allow_implicit_start_repeat: true,
            default_repeat_after_jump: RepeatAfterJumpPolicy::SkipRepeats,
        }
    }
}

impl FlowConfig {
    pub fn validate(&self) -> Result<(), VoltaFlowError> {
        if self.max_expanded_steps == 0 {
            return Err(VoltaFlowError::InvalidConfig {
                reason_zh: "最大展开步数必须大于 0".to_string(),
            });
        }
        if self.max_repeat_stack_depth == 0 {
            return Err(VoltaFlowError::InvalidConfig {
                reason_zh: "最大反复嵌套栈深度必须大于 0".to_string(),
            });
        }
        if self.max_jump_stack_depth == 0 {
            return Err(VoltaFlowError::InvalidConfig {
                reason_zh: "最大跳转返回栈深度必须大于 0".to_string(),
            });
        }
        if self.max_measure_visits == 0 {
            return Err(VoltaFlowError::InvalidConfig {
                reason_zh: "单小节最大访问次数必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatFrame {
    pub start_measure: u32,
    pub end_measure: u32,
    pub current_pass: u16,
    pub max_passes: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedStep {
    pub step_index: usize,
    pub measure_index: u32,
    pub pass_number: u16,
    pub volta_pass: Option<u16>,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub source_jump: Option<JumpDirectiveKind>,
    pub repeat_stack_depth: usize,
    pub jump_stack_depth: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowExpansionReport {
    pub steps: Vec<ExpandedStep>,
    pub total_ticks: u64,
    pub total_jumps: usize,
    pub max_repeat_depth_reached: usize,
    pub max_jump_depth_reached: usize,
    pub measure_visit_counts: BTreeMap<u32, u32>,
    pub diagnostics: Vec<FlowDiagnostic>,
    pub fingerprint_fnv1a64: u64,
}

impl FlowExpansionReport {
    pub fn measure_sequence(&self) -> Vec<u32> {
        self.steps.iter().map(|s| s.measure_index).collect()
    }

    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == FlowDiagnosticSeverity::Error)
    }

    pub fn warning_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == FlowDiagnosticSeverity::Warning)
            .count()
    }
}

#[derive(Debug, Clone)]
pub struct VoltaFlowSpec {
    config: FlowConfig,
    measures: BTreeMap<u32, MeasureNode>,
    voltas: Vec<VoltaBracket>,
    anchors: Vec<AnchorMark>,
    jumps: Vec<JumpDirective>,
}

impl VoltaFlowSpec {
    pub fn new(config: FlowConfig) -> Result<Self, VoltaFlowError> {
        config.validate()?;
        Ok(Self {
            config,
            measures: BTreeMap::new(),
            voltas: Vec::new(),
            anchors: Vec::new(),
            jumps: Vec::new(),
        })
    }

    pub fn with_default_config() -> Self {
        Self {
            config: FlowConfig::default(),
            measures: BTreeMap::new(),
            voltas: Vec::new(),
            anchors: Vec::new(),
            jumps: Vec::new(),
        }
    }

    pub fn config(&self) -> &FlowConfig {
        &self.config
    }

    pub fn add_measure(&mut self, node: MeasureNode) -> Result<(), VoltaFlowError> {
        if node.index == 0 {
            return Err(VoltaFlowError::InvalidMeasureIndex { index: node.index });
        }
        if self.measures.contains_key(&node.index) {
            return Err(VoltaFlowError::DuplicateMeasureIndex { index: node.index });
        }
        if node.barline_repeat.has_end() && node.repeat_times < 2 {
            return Err(VoltaFlowError::InvalidRepeatTimes {
                measure: node.index,
                times: node.repeat_times,
            });
        }
        self.measures.insert(node.index, node);
        Ok(())
    }

    pub fn set_uniform_measures(
        &mut self,
        count: u32,
        duration_ticks: u64,
    ) -> Result<(), VoltaFlowError> {
        if count == 0 {
            return Err(VoltaFlowError::EmptyScore);
        }
        self.measures.clear();
        for i in 1..=count {
            self.measures.insert(i, MeasureNode::new(i, duration_ticks));
        }
        Ok(())
    }

    pub fn set_measure_repeat(
        &mut self,
        measure: u32,
        kind: BarlineRepeatKind,
        repeat_times: u16,
    ) -> Result<(), VoltaFlowError> {
        if kind.has_end() && repeat_times < 2 {
            return Err(VoltaFlowError::InvalidRepeatTimes {
                measure,
                times: repeat_times,
            });
        }
        let node = self
            .measures
            .get_mut(&measure)
            .ok_or(VoltaFlowError::InvalidMeasureIndex { index: measure })?;
        node.barline_repeat = kind;
        node.repeat_times = repeat_times;
        Ok(())
    }

    pub fn add_volta(&mut self, volta: VoltaBracket) -> Result<(), VoltaFlowError> {
        if volta.start_measure == 0 || volta.start_measure > volta.end_measure {
            return Err(VoltaFlowError::InvalidVoltaRange {
                id: volta.id,
                start: volta.start_measure,
                end: volta.end_measure,
            });
        }
        if volta.pass_numbers.is_empty() {
            return Err(VoltaFlowError::EmptyVoltaPasses { id: volta.id });
        }
        let mut seen = BTreeSet::new();
        for pass in &volta.pass_numbers {
            if *pass == 0 {
                return Err(VoltaFlowError::InvalidVoltaPassNumber {
                    id: volta.id,
                    pass: *pass,
                });
            }
            if !seen.insert(*pass) {
                return Err(VoltaFlowError::DuplicateVoltaPass {
                    id: volta.id,
                    pass: *pass,
                });
            }
        }
        for existing in &self.voltas {
            let overlaps = volta.start_measure <= existing.end_measure
                && existing.start_measure <= volta.end_measure;
            if overlaps {
                return Err(VoltaFlowError::OverlappingVoltaBrackets {
                    first_id: existing.id,
                    second_id: volta.id,
                });
            }
        }
        self.voltas.push(volta);
        self.voltas.sort_by_key(|v| (v.start_measure, v.id));
        Ok(())
    }

    pub fn add_anchor(&mut self, anchor: AnchorMark) -> Result<(), VoltaFlowError> {
        if anchor.measure == 0 {
            return Err(VoltaFlowError::InvalidMeasureIndex {
                index: anchor.measure,
            });
        }
        let key_name = canonical_anchor_name(&anchor.kind, &anchor.name);
        for existing in &self.anchors {
            let existing_name = canonical_anchor_name(&existing.kind, &existing.name);
            if existing.kind == anchor.kind && existing_name == key_name {
                return Err(VoltaFlowError::DuplicateAnchorMark {
                    kind: anchor.kind,
                    name: key_name,
                });
            }
        }
        self.anchors.push(anchor);
        Ok(())
    }

    pub fn add_jump(&mut self, jump: JumpDirective) -> Result<(), VoltaFlowError> {
        if jump.measure == 0 {
            return Err(VoltaFlowError::InvalidMeasureIndex {
                index: jump.measure,
            });
        }
        self.jumps.push(jump);
        Ok(())
    }

    pub fn validate_volta_numbers(&self) -> Result<(), VoltaFlowError> {
        for volta in &self.voltas {
            if volta.start_measure == 0 || volta.start_measure > volta.end_measure {
                return Err(VoltaFlowError::InvalidVoltaRange {
                    id: volta.id,
                    start: volta.start_measure,
                    end: volta.end_measure,
                });
            }
            if volta.pass_numbers.is_empty() {
                return Err(VoltaFlowError::EmptyVoltaPasses { id: volta.id });
            }
            let mut seen = BTreeSet::new();
            for pass in &volta.pass_numbers {
                if *pass == 0 {
                    return Err(VoltaFlowError::InvalidVoltaPassNumber {
                        id: volta.id,
                        pass: *pass,
                    });
                }
                if !seen.insert(*pass) {
                    return Err(VoltaFlowError::DuplicateVoltaPass {
                        id: volta.id,
                        pass: *pass,
                    });
                }
            }
        }
        for i in 0..self.voltas.len() {
            for j in (i + 1)..self.voltas.len() {
                let a = &self.voltas[i];
                let b = &self.voltas[j];
                if a.start_measure <= b.end_measure && b.start_measure <= a.end_measure {
                    return Err(VoltaFlowError::OverlappingVoltaBrackets {
                        first_id: a.id,
                        second_id: b.id,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn audit_stack_balance(&self) -> Result<usize, VoltaFlowError> {
        if self.measures.is_empty() {
            return Err(VoltaFlowError::EmptyScore);
        }
        let mut stack: Vec<u32> = Vec::new();
        let mut max_depth: usize = 0;

        for node in self.measures.values() {
            if node.barline_repeat.has_end() {
                if stack.is_empty() {
                    if !self.config.allow_implicit_start_repeat {
                        return Err(VoltaFlowError::UnmatchedRepeatEnd {
                            measure: node.index,
                        });
                    }
                } else {
                    stack.pop();
                }
            }
            if node.barline_repeat.has_start() {
                stack.push(node.index);
                if stack.len() > max_depth {
                    max_depth = stack.len();
                }
                if max_depth > self.config.max_repeat_stack_depth {
                    return Err(VoltaFlowError::RepeatStackOverflow {
                        depth: max_depth,
                        limit: self.config.max_repeat_stack_depth,
                    });
                }
            }
        }
        Ok(max_depth)
    }

    pub fn validate_structure(&self) -> Vec<FlowDiagnostic> {
        let mut diagnostics = Vec::new();
        if self.measures.is_empty() {
            diagnostics.push(FlowDiagnostic::new(
                FlowDiagnosticSeverity::Error,
                FlowDiagnosticCode::EmptyScore,
                None,
                "总谱未定义任何小节",
            ));
            return diagnostics;
        }

        let mut stack: Vec<u32> = Vec::new();
        let mut repeat_ranges: Vec<(u32, u32)> = Vec::new();
        let first_measure = self.measures.keys().next().copied().unwrap_or(1);

        for node in self.measures.values() {
            if node.barline_repeat.has_end() {
                if let Some(start) = stack.pop() {
                    repeat_ranges.push((start, node.index));
                } else if self.config.allow_implicit_start_repeat {
                    repeat_ranges.push((first_measure, node.index));
                } else {
                    diagnostics.push(FlowDiagnostic::new(
                        FlowDiagnosticSeverity::Error,
                        FlowDiagnosticCode::UnmatchedRepeatEnd,
                        Some(node.index),
                        "反复结束线缺少对应的反复开始线",
                    ));
                }
            }
            if node.barline_repeat.has_start() {
                stack.push(node.index);
            }
        }

        for open_start in stack {
            diagnostics.push(FlowDiagnostic::new(
                FlowDiagnosticSeverity::Warning,
                FlowDiagnosticCode::UnmatchedRepeatStart,
                Some(open_start),
                "反复开始线未找到对应的反复结束线",
            ));
        }

        for volta in &self.voltas {
            let inside_any = repeat_ranges
                .iter()
                .any(|(s, e)| volta.start_measure >= *s && volta.start_measure <= *e);
            if !inside_any && !repeat_ranges.is_empty() {
                diagnostics.push(FlowDiagnostic::new(
                    FlowDiagnosticSeverity::Warning,
                    FlowDiagnosticCode::VoltaOutsideRepeat,
                    Some(volta.start_measure),
                    format!("房子括号 {} 位于所有反复区间之外", volta.id),
                ));
            }
        }

        let mut seen_passes = BTreeSet::new();
        for volta in &self.voltas {
            for pass in &volta.pass_numbers {
                if *pass == 0 {
                    diagnostics.push(FlowDiagnostic::new(
                        FlowDiagnosticSeverity::Error,
                        FlowDiagnosticCode::InvalidVoltaNumber,
                        Some(volta.start_measure),
                        format!("房子括号 {} 包含非法编号 0", volta.id),
                    ));
                } else {
                    seen_passes.insert(*pass);
                }
            }
        }
        if let Some(&max_pass) = seen_passes.iter().next_back() {
            for expected in 1..=max_pass {
                if !seen_passes.contains(&expected) {
                    diagnostics.push(FlowDiagnostic::new(
                        FlowDiagnosticSeverity::Warning,
                        FlowDiagnosticCode::GapInVoltaSequence,
                        None,
                        format!("房子遍次序列缺少第 {} 遍", expected),
                    ));
                }
            }
        }

        let has_to_coda = self
            .jumps
            .iter()
            .any(|j| j.kind == JumpDirectiveKind::ToCoda);
        let has_coda_anchor = self.anchors.iter().any(|a| a.kind == AnchorMarkKind::Coda);
        if has_coda_anchor && !has_to_coda {
            diagnostics.push(FlowDiagnostic::new(
                FlowDiagnosticSeverity::Warning,
                FlowDiagnosticCode::CodaWithoutToCoda,
                self.anchors
                    .iter()
                    .find(|a| a.kind == AnchorMarkKind::Coda)
                    .map(|a| a.measure),
                "定义了尾声锚点但缺少跳转至尾声指令",
            ));
        }

        for jump in &self.jumps {
            if self.resolve_jump_target(jump).is_none() {
                diagnostics.push(FlowDiagnostic::new(
                    FlowDiagnosticSeverity::Error,
                    FlowDiagnosticCode::MissingAnchorTarget,
                    Some(jump.measure),
                    format!("跳转指令 {} 缺少目标锚点", jump.kind.label_zh()),
                ));
            }
        }

        let fine_measure = self
            .anchors
            .iter()
            .find(|a| a.kind == AnchorMarkKind::Fine)
            .map(|a| a.measure);
        if let Some(fine_m) = fine_measure {
            for jump in &self.jumps {
                if jump.kind.activates_fine() && fine_m > jump.measure {
                    diagnostics.push(FlowDiagnostic::new(
                        FlowDiagnosticSeverity::Warning,
                        FlowDiagnosticCode::FineBeforeJump,
                        Some(fine_m),
                        "结束处标记位于对应回跳指令之后",
                    ));
                }
            }
        }

        diagnostics
    }

    pub fn expand(&self) -> Result<FlowExpansionReport, VoltaFlowError> {
        self.config.validate()?;
        self.validate_volta_numbers()?;
        if self.measures.is_empty() {
            return Err(VoltaFlowError::EmptyScore);
        }

        let mut diagnostics = self.validate_structure();
        for jump in &self.jumps {
            if self.resolve_jump_target(jump).is_none() {
                return Err(VoltaFlowError::MissingAnchorTarget {
                    directive: jump.kind,
                    target: jump_target_display(jump),
                });
            }
        }

        let measure_ids: Vec<u32> = self.measures.keys().copied().collect();
        let mut cursor_pos: usize = 0;
        let mut repeat_stack: Vec<RepeatFrame> = Vec::new();
        let mut jump_return_stack: Vec<JumpDirectiveKind> = Vec::new();
        let mut visit_counts: BTreeMap<u32, u32> = BTreeMap::new();
        let mut jump_exec_counts: BTreeMap<usize, u16> = BTreeMap::new();
        let mut repeat_done_counts: BTreeMap<u32, u16> = BTreeMap::new();
        let mut steps: Vec<ExpandedStep> = Vec::new();

        let mut total_ticks: u64 = 0;
        let mut total_jumps: usize = 0;
        let mut max_repeat_depth_reached: usize = 0;
        let mut max_jump_depth_reached: usize = 0;
        let mut fine_armed = false;
        let mut coda_armed = false;
        let mut active_policy: Option<RepeatAfterJumpPolicy> = None;
        let mut last_jump_source: Option<JumpDirectiveKind> = None;

        let first_measure_id = measure_ids[0];
        let mut active_pass_for_start: BTreeMap<u32, u16> = BTreeMap::new();

        while cursor_pos < measure_ids.len() {
            if steps.len() >= self.config.max_expanded_steps {
                diagnostics.push(FlowDiagnostic::new(
                    FlowDiagnosticSeverity::Error,
                    FlowDiagnosticCode::MaxStepsExceeded,
                    Some(measure_ids[cursor_pos]),
                    "展开步数达到配置上限，已终止展开",
                ));
                return Err(VoltaFlowError::MaxStepsExceeded {
                    limit: self.config.max_expanded_steps,
                });
            }

            let m_id = measure_ids[cursor_pos];
            let node = match self.measures.get(&m_id) {
                Some(n) => n,
                None => {
                    return Err(VoltaFlowError::InvalidMeasureIndex { index: m_id });
                }
            };

            let current_pass = repeat_stack
                .last()
                .map(|f| f.current_pass)
                .unwrap_or_else(|| active_pass_for_start.get(&m_id).copied().unwrap_or(1));

            if let Some(volta) = self.find_volta_starting_at(m_id) {
                let effective_policy =
                    active_policy.unwrap_or(RepeatAfterJumpPolicy::ReplayRepeats);
                let should_enter =
                    if matches!(effective_policy, RepeatAfterJumpPolicy::PlayLastEndingOnly)
                        && !jump_return_stack.is_empty()
                    {
                        let max_ending = self.max_volta_pass_near(volta.start_measure);
                        volta.matches_pass(max_ending)
                    } else {
                        volta.matches_pass(current_pass)
                    };

                if !should_enter {
                    if let Some(next_pos) = find_first_pos_after(&measure_ids, volta.end_measure) {
                        cursor_pos = next_pos;
                        continue;
                    }
                    break;
                }
            }

            if node.barline_repeat.has_start() {
                let already_top = repeat_stack
                    .last()
                    .map(|f| f.start_measure == m_id)
                    .unwrap_or(false);
                if !already_top {
                    let frame = RepeatFrame {
                        start_measure: m_id,
                        end_measure: 0,
                        current_pass: active_pass_for_start.get(&m_id).copied().unwrap_or(1),
                        max_passes: 2,
                    };
                    repeat_stack.push(frame);
                    if repeat_stack.len() > max_repeat_depth_reached {
                        max_repeat_depth_reached = repeat_stack.len();
                    }
                    if repeat_stack.len() > self.config.max_repeat_stack_depth {
                        return Err(VoltaFlowError::RepeatStackOverflow {
                            depth: repeat_stack.len(),
                            limit: self.config.max_repeat_stack_depth,
                        });
                    }
                }
            }

            let visit_entry = visit_counts.entry(m_id).or_insert(0);
            *visit_entry = visit_entry.saturating_add(1);
            if *visit_entry > self.config.max_measure_visits {
                diagnostics.push(FlowDiagnostic::new(
                    FlowDiagnosticSeverity::Error,
                    FlowDiagnosticCode::LoopDetected,
                    Some(m_id),
                    "小节访问次数超出防死循环阈值",
                ));
                return Err(VoltaFlowError::LoopDetected {
                    measure: m_id,
                    visits: *visit_entry,
                    limit: self.config.max_measure_visits,
                });
            }

            let active_volta_pass = self.find_volta_containing(m_id).map(|_| current_pass);
            steps.push(ExpandedStep {
                step_index: steps.len(),
                measure_index: m_id,
                pass_number: current_pass,
                volta_pass: active_volta_pass,
                start_tick: total_ticks,
                duration_ticks: node.duration_ticks,
                source_jump: last_jump_source.take(),
                repeat_stack_depth: repeat_stack.len(),
                jump_stack_depth: jump_return_stack.len(),
            });
            total_ticks = total_ticks.saturating_add(node.duration_ticks);

            if fine_armed
                && self
                    .anchors
                    .iter()
                    .any(|a| a.kind == AnchorMarkKind::Fine && a.measure == m_id)
            {
                break;
            }

            if coda_armed {
                if let Some((j_idx, jump)) = self
                    .jumps
                    .iter()
                    .enumerate()
                    .find(|(_, j)| j.kind == JumpDirectiveKind::ToCoda && j.measure == m_id)
                {
                    let count = jump_exec_counts.entry(j_idx).or_insert(0);
                    if *count < jump.max_executions {
                        *count = count.saturating_add(1);
                        if let Some(target_m) = self.resolve_jump_target(jump) {
                            if let Some(pos) = measure_ids.iter().position(|&x| x == target_m) {
                                total_jumps = total_jumps.saturating_add(1);
                                last_jump_source = Some(jump.kind);
                                coda_armed = false;
                                cursor_pos = pos;
                                continue;
                            }
                        }
                    }
                }
            }

            if let Some((j_idx, jump)) = self.jumps.iter().enumerate().find(|(_, j)| {
                j.measure == m_id
                    && j.kind != JumpDirectiveKind::ToCoda
                    && (j.trigger_pass == 0 || j.trigger_pass == current_pass)
            }) {
                let count = jump_exec_counts.entry(j_idx).or_insert(0);
                if *count < jump.max_executions {
                    *count = count.saturating_add(1);
                    if let Some(target_m) = self.resolve_jump_target(jump) {
                        if let Some(pos) = measure_ids.iter().position(|&x| x == target_m) {
                            jump_return_stack.push(jump.kind);
                            if jump_return_stack.len() > max_jump_depth_reached {
                                max_jump_depth_reached = jump_return_stack.len();
                            }
                            if jump_return_stack.len() > self.config.max_jump_stack_depth {
                                return Err(VoltaFlowError::JumpStackOverflow {
                                    depth: jump_return_stack.len(),
                                    limit: self.config.max_jump_stack_depth,
                                });
                            }
                            if jump.kind.activates_fine() {
                                fine_armed = true;
                            }
                            if jump.kind.activates_coda() {
                                coda_armed = true;
                            }
                            active_policy = Some(jump.repeat_policy);
                            repeat_stack.clear();
                            active_pass_for_start.clear();
                            total_jumps = total_jumps.saturating_add(1);
                            last_jump_source = Some(jump.kind);
                            cursor_pos = pos;
                            continue;
                        }
                    }
                }
            }

            if node.barline_repeat.has_end() {
                let skip_due_to_jump = matches!(
                    active_policy,
                    Some(RepeatAfterJumpPolicy::SkipRepeats)
                        | Some(RepeatAfterJumpPolicy::PlayLastEndingOnly)
                ) && !jump_return_stack.is_empty();

                if !skip_due_to_jump {
                    let target_passes = self.effective_repeat_passes(node);
                    let start_m = match repeat_stack.last() {
                        Some(frame) => frame.start_measure,
                        None if self.config.allow_implicit_start_repeat => first_measure_id,
                        None => {
                            return Err(VoltaFlowError::UnmatchedRepeatEnd { measure: m_id });
                        }
                    };
                    let done = repeat_done_counts.entry(m_id).or_insert(0);
                    let next_pass = (*done).saturating_add(2);
                    if next_pass <= target_passes {
                        *done = (*done).saturating_add(1);
                        if let Some(frame) = repeat_stack.last_mut() {
                            frame.end_measure = m_id;
                            frame.max_passes = target_passes;
                            frame.current_pass = next_pass;
                        } else {
                            let frame = RepeatFrame {
                                start_measure: start_m,
                                end_measure: m_id,
                                current_pass: next_pass,
                                max_passes: target_passes,
                            };
                            repeat_stack.push(frame);
                            if repeat_stack.len() > max_repeat_depth_reached {
                                max_repeat_depth_reached = repeat_stack.len();
                            }
                            if repeat_stack.len() > self.config.max_repeat_stack_depth {
                                return Err(VoltaFlowError::RepeatStackOverflow {
                                    depth: repeat_stack.len(),
                                    limit: self.config.max_repeat_stack_depth,
                                });
                            }
                        }
                        active_pass_for_start.insert(start_m, next_pass);
                        if let Some(pos) = measure_ids.iter().position(|&x| x == start_m) {
                            cursor_pos = pos;
                            continue;
                        }
                    } else if let Some(frame) = repeat_stack.last() {
                        if frame.start_measure == start_m {
                            repeat_stack.pop();
                        }
                    }
                }
            }

            cursor_pos += 1;
        }

        let fingerprint_fnv1a64 = compute_fingerprint(&steps, total_ticks);
        Ok(FlowExpansionReport {
            steps,
            total_ticks,
            total_jumps,
            max_repeat_depth_reached,
            max_jump_depth_reached,
            measure_visit_counts: visit_counts,
            diagnostics,
            fingerprint_fnv1a64,
        })
    }

    pub fn format_sequence_compact(&self, report: &FlowExpansionReport) -> String {
        if report.steps.is_empty() {
            return String::new();
        }
        let mut parts: Vec<String> = Vec::with_capacity(report.steps.len());
        for step in &report.steps {
            match step.volta_pass {
                Some(vp) => parts.push(format!("{}[第{}遍]", step.measure_index, vp)),
                None => parts.push(step.measure_index.to_string()),
            }
        }
        parts.join(" -> ")
    }

    fn find_volta_starting_at(&self, measure: u32) -> Option<&VoltaBracket> {
        self.voltas.iter().find(|v| v.start_measure == measure)
    }

    fn find_volta_containing(&self, measure: u32) -> Option<&VoltaBracket> {
        self.voltas
            .iter()
            .find(|v| measure >= v.start_measure && measure <= v.end_measure)
    }

    fn max_volta_pass_near(&self, start_measure: u32) -> u16 {
        self.voltas
            .iter()
            .filter(|v| v.start_measure >= start_measure)
            .map(|v| v.max_pass())
            .max()
            .unwrap_or(1)
    }

    fn effective_repeat_passes(&self, end_node: &MeasureNode) -> u16 {
        let mut passes = end_node.repeat_times.max(2);
        if let Some(volta) = self.find_volta_containing(end_node.index) {
            let max_in_volta = volta.max_pass();
            if max_in_volta.saturating_add(1) > passes {
                passes = max_in_volta.saturating_add(1);
            }
        }
        passes
    }

    fn resolve_jump_target(&self, jump: &JumpDirective) -> Option<u32> {
        match jump.kind {
            JumpDirectiveKind::DaCapo
            | JumpDirectiveKind::DaCapoAlFine
            | JumpDirectiveKind::DaCapoAlCoda => self.measures.keys().next().copied(),
            JumpDirectiveKind::DalSegno
            | JumpDirectiveKind::DalSegnoAlFine
            | JumpDirectiveKind::DalSegnoAlCoda => self
                .anchors
                .iter()
                .find(|a| {
                    a.kind == AnchorMarkKind::Segno
                        && (jump.target_name.is_empty() || a.name == jump.target_name)
                })
                .map(|a| a.measure),
            JumpDirectiveKind::ToCoda => self
                .anchors
                .iter()
                .find(|a| {
                    a.kind == AnchorMarkKind::Coda
                        && (jump.target_name.is_empty() || a.name == jump.target_name)
                })
                .map(|a| a.measure),
            JumpDirectiveKind::JumpToMark => self
                .anchors
                .iter()
                .find(|a| a.kind == AnchorMarkKind::Custom && a.name == jump.target_name)
                .map(|a| a.measure),
        }
    }
}

pub fn format_volta_label(pass_numbers: &[u16]) -> String {
    if pass_numbers.is_empty() {
        return "空房子".to_string();
    }
    let mut sorted = pass_numbers.to_vec();
    sorted.sort_unstable();
    let mut items = Vec::with_capacity(sorted.len());
    for num in sorted {
        items.push(format!("{}.", num));
    }
    items.join(", ")
}

pub fn compute_fingerprint(steps: &[ExpandedStep], total_ticks: u64) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_update_u64(hash, steps.len() as u64);
    hash = fnv1a_update_u64(hash, total_ticks);
    for step in steps {
        hash = fnv1a_update_u64(hash, step.measure_index as u64);
        hash = fnv1a_update_u64(hash, step.pass_number as u64);
        hash = fnv1a_update_u64(hash, step.volta_pass.unwrap_or(0) as u64);
        hash = fnv1a_update_u64(hash, step.start_tick);
        hash = fnv1a_update_u64(hash, step.duration_ticks);
    }
    hash
}

fn fnv1a_update_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn canonical_anchor_name(kind: &AnchorMarkKind, name: &str) -> String {
    if name.is_empty() {
        kind.label_zh().to_string()
    } else {
        name.to_string()
    }
}

fn jump_target_display(jump: &JumpDirective) -> String {
    if jump.target_name.is_empty() {
        jump.kind.label_zh().to_string()
    } else {
        jump.target_name.clone()
    }
}

fn find_first_pos_after(measure_ids: &[u32], end_measure: u32) -> Option<usize> {
    measure_ids.iter().position(|&x| x > end_measure)
}

#[cfg(test)]
mod tests;
