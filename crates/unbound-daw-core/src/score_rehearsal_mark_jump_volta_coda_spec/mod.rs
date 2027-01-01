use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x00000100000001b3;
const DEFAULT_MAX_STEPS: usize = 4096;
const DEFAULT_MAX_EXPANDED_MEASURES: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RehearsalMarkStyle {
    Letter,
    Number,
    MeasureNumber,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RehearsalMarkConfig {
    pub style: RehearsalMarkStyle,
    pub skip_letter_i: bool,
    pub prefix: String,
    pub start_index: u32,
}

impl Default for RehearsalMarkConfig {
    fn default() -> Self {
        Self {
            style: RehearsalMarkStyle::Letter,
            skip_letter_i: true,
            prefix: String::new(),
            start_index: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RehearsalMark {
    pub measure: u32,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AnchorKind {
    Segno,
    Coda,
    ToCoda,
    Fine,
}

impl AnchorKind {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Segno => "Segno（记号）",
            Self::Coda => "Coda（尾声落点）",
            Self::ToCoda => "To Coda（跳转尾声）",
            Self::Fine => "Fine（终止点）",
        }
    }

    pub fn required_edge(self) -> AnchorEdge {
        match self {
            Self::Segno | Self::Coda => AnchorEdge::StartOfMeasure,
            Self::ToCoda | Self::Fine => AnchorEdge::EndOfMeasure,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AnchorEdge {
    StartOfMeasure,
    EndOfMeasure,
}

impl AnchorEdge {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::StartOfMeasure => "小节起始",
            Self::EndOfMeasure => "小节末尾",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationAnchor {
    pub kind: AnchorKind,
    pub measure: u32,
    pub edge: AnchorEdge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatBarlineKind {
    StartRepeat,
    EndRepeat { repeat_count: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatBarline {
    pub measure: u32,
    pub kind: RepeatBarlineKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaBracket {
    pub id: usize,
    pub start_measure: u32,
    pub end_measure: u32,
    pub pass_numbers: BTreeSet<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRepeatSection {
    pub start_measure: u32,
    pub end_measure: u32,
    pub repeat_count: u8,
    pub volta_bracket_ids: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JumpKind {
    DaCapo,
    DaCapoAlFine,
    DaCapoAlCoda,
    DalSegno,
    DalSegnoAlFine,
    DalSegnoAlCoda,
}

impl JumpKind {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::DaCapo => "D.C.（从头反复）",
            Self::DaCapoAlFine => "D.C. al Fine（从头反复至 Fine 结束）",
            Self::DaCapoAlCoda => "D.C. al Coda（从头反复并跳转 Coda）",
            Self::DalSegno => "D.S.（从 Segno 反复）",
            Self::DalSegnoAlFine => "D.S. al Fine（从 Segno 反复至 Fine 结束）",
            Self::DalSegnoAlCoda => "D.S. al Coda（从 Segno 反复并跳转 Coda）",
        }
    }

    pub fn requires_segno(self) -> bool {
        matches!(
            self,
            Self::DalSegno | Self::DalSegnoAlFine | Self::DalSegnoAlCoda
        )
    }

    pub fn requires_fine(self) -> bool {
        matches!(self, Self::DaCapoAlFine | Self::DalSegnoAlFine)
    }

    pub fn requires_coda(self) -> bool {
        matches!(self, Self::DaCapoAlCoda | Self::DalSegnoAlCoda)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatPolicyAfterJump {
    SkipRepeats,
    HonorRepeats,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpInstruction {
    pub measure: u32,
    pub kind: JumpKind,
    pub repeat_policy: RepeatPolicyAfterJump,
    pub allow_retrigger: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpansionLimits {
    pub max_steps: usize,
    pub max_expanded_measures: usize,
}

impl Default for ExpansionLimits {
    fn default() -> Self {
        Self {
            max_steps: DEFAULT_MAX_STEPS,
            max_expanded_measures: DEFAULT_MAX_EXPANDED_MEASURES,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreNavigationSpec {
    pub measure_count: u32,
    pub rehearsal_marks: Vec<RehearsalMark>,
    pub anchors: Vec<NavigationAnchor>,
    pub repeat_barlines: Vec<RepeatBarline>,
    pub volta_brackets: Vec<VoltaBracket>,
    pub jumps: Vec<JumpInstruction>,
    pub limits: ExpansionLimits,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScoreNavigationError {
    InvalidMeasureCount {
        measure_count: u32,
    },
    InvalidLimits {
        max_steps: usize,
        max_expanded_measures: usize,
    },
    MeasureOutOfRange {
        context: String,
        measure: u32,
        measure_count: u32,
    },
    InvalidRehearsalSequence {
        sequence_index: u32,
    },
    DuplicateRehearsalMeasure {
        measure: u32,
    },
    DuplicateRehearsalLabel {
        label: String,
    },
    EmptyRehearsalLabel {
        measure: u32,
    },
    DuplicateAnchor {
        kind: AnchorKind,
        first_measure: u32,
        second_measure: u32,
    },
    InvalidAnchorEdge {
        kind: AnchorKind,
        measure: u32,
        edge: AnchorEdge,
    },
    InvalidAnchorOrder {
        detail: String,
    },
    MissingRequiredAnchor {
        kind: AnchorKind,
        required_by: String,
    },
    InvalidRepeatCount {
        measure: u32,
        repeat_count: u8,
    },
    DuplicateRepeatBarline {
        measure: u32,
        is_start: bool,
    },
    NestedStartRepeat {
        first_measure: u32,
        second_measure: u32,
    },
    UnclosedStartRepeat {
        start_measure: u32,
    },
    DuplicateVoltaId {
        id: usize,
    },
    InvalidVoltaRange {
        id: usize,
        start_measure: u32,
        end_measure: u32,
    },
    EmptyVoltaPasses {
        id: usize,
    },
    InvalidVoltaPassNumber {
        id: usize,
        pass: u8,
    },
    OverlappingVoltaBrackets {
        first_id: usize,
        second_id: usize,
    },
    NonContiguousVoltaBrackets {
        first_id: usize,
        second_id: usize,
        gap_start: u32,
        gap_end: u32,
    },
    DuplicateVoltaPass {
        pass: u8,
        first_id: usize,
        second_id: usize,
    },
    IncompleteVoltaPassCoverage {
        max_pass: u8,
        missing_passes: Vec<u8>,
    },
    VoltaRepeatMismatch {
        detail: String,
    },
    DuplicateJumpMeasure {
        measure: u32,
    },
    MaxStepsExceeded {
        max_steps: usize,
        at_measure: u32,
    },
    MaxExpandedMeasuresExceeded {
        max_expanded_measures: usize,
        at_measure: u32,
    },
}

impl fmt::Display for ScoreNavigationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMeasureCount { measure_count } => {
                write!(
                    f,
                    "总谱小节总数非法：{}，必须至少包含 1 个小节",
                    measure_count
                )
            }
            Self::InvalidLimits {
                max_steps,
                max_expanded_measures,
            } => {
                write!(
                    f,
                    "展开保护上限非法：最大步数={}，最大展开小节数={}，二者均须大于 0",
                    max_steps, max_expanded_measures
                )
            }
            Self::MeasureOutOfRange {
                context,
                measure,
                measure_count,
            } => {
                write!(
                    f,
                    "{}指向的小节号 {} 超出合法范围（1..={}）",
                    context, measure, measure_count
                )
            }
            Self::InvalidRehearsalSequence { sequence_index } => {
                write!(
                    f,
                    "排练记号序号 {} 非法，自动递增序号必须从 1 开始",
                    sequence_index
                )
            }
            Self::DuplicateRehearsalMeasure { measure } => {
                write!(f, "第 {} 小节存在重复的排练记号", measure)
            }
            Self::DuplicateRehearsalLabel { label } => {
                write!(f, "排练记号标签「{}」重复出现，必须全局唯一", label)
            }
            Self::EmptyRehearsalLabel { measure } => {
                write!(f, "第 {} 小节的排练记号标签不能为空", measure)
            }
            Self::DuplicateAnchor {
                kind,
                first_measure,
                second_measure,
            } => {
                write!(
                    f,
                    "锚点 {} 违反唯一性约束：已在第 {} 小节定义，又在第 {} 小节重复定义",
                    kind.display_name_zh(),
                    first_measure,
                    second_measure
                )
            }
            Self::InvalidAnchorEdge {
                kind,
                measure,
                edge,
            } => {
                write!(
                    f,
                    "第 {} 小节的锚点 {} 放置位置非法：当前位于{}，要求位于{}",
                    measure,
                    kind.display_name_zh(),
                    edge.display_name_zh(),
                    kind.required_edge().display_name_zh()
                )
            }
            Self::InvalidAnchorOrder { detail } => {
                write!(f, "锚点相对位置非法：{}", detail)
            }
            Self::MissingRequiredAnchor { kind, required_by } => {
                write!(
                    f,
                    "{}缺少必需的锚点 {}",
                    required_by,
                    kind.display_name_zh()
                )
            }
            Self::InvalidRepeatCount {
                measure,
                repeat_count,
            } => {
                write!(
                    f,
                    "第 {} 小节的终止反复记号反复次数为 {}，必须至少为 2",
                    measure, repeat_count
                )
            }
            Self::DuplicateRepeatBarline { measure, is_start } => {
                let kind_zh = if *is_start {
                    "起始反复"
                } else {
                    "终止反复"
                };
                write!(f, "第 {} 小节存在重复的{}小节线", measure, kind_zh)
            }
            Self::NestedStartRepeat {
                first_measure,
                second_measure,
            } => {
                write!(
                    f,
                    "检测到非法嵌套的起始反复记号：第 {} 小节尚未闭合，又在第 {} 小节开启新反复",
                    first_measure, second_measure
                )
            }
            Self::UnclosedStartRepeat { start_measure } => {
                write!(
                    f,
                    "第 {} 小节的起始反复记号缺少对应的终止反复记号",
                    start_measure
                )
            }
            Self::DuplicateVoltaId { id } => {
                write!(f, "跳房子括号编号 {} 重复，必须唯一", id)
            }
            Self::InvalidVoltaRange {
                id,
                start_measure,
                end_measure,
            } => {
                write!(
                    f,
                    "跳房子括号 #{} 小节范围非法（{}..={}），起始小节不能大于结束小节",
                    id, start_measure, end_measure
                )
            }
            Self::EmptyVoltaPasses { id } => {
                write!(f, "跳房子括号 #{} 必须至少包含一个有效演奏遍数", id)
            }
            Self::InvalidVoltaPassNumber { id, pass } => {
                write!(
                    f,
                    "跳房子括号 #{} 包含非法遍数 {}，遍数必须大于等于 1",
                    id, pass
                )
            }
            Self::OverlappingVoltaBrackets {
                first_id,
                second_id,
            } => {
                write!(
                    f,
                    "跳房子括号 #{} 与 #{} 小节范围重叠，违反不重叠约束",
                    first_id, second_id
                )
            }
            Self::NonContiguousVoltaBrackets {
                first_id,
                second_id,
                gap_start,
                gap_end,
            } => {
                write!(
                    f,
                    "跳房子括号 #{} 与 #{} 不连续，中间存在未归属小节区间 {}..={}",
                    first_id, second_id, gap_start, gap_end
                )
            }
            Self::DuplicateVoltaPass {
                pass,
                first_id,
                second_id,
            } => {
                write!(
                    f,
                    "跳房子组内遍数 {} 在括号 #{} 与 #{} 中重复声明",
                    pass, first_id, second_id
                )
            }
            Self::IncompleteVoltaPassCoverage {
                max_pass,
                missing_passes,
            } => {
                write!(
                    f,
                    "跳房子遍数覆盖不完整（最大遍数 {}），缺少遍数：{:?}",
                    max_pass, missing_passes
                )
            }
            Self::VoltaRepeatMismatch { detail } => {
                write!(f, "跳房子括号与反复记号拓扑不匹配：{}", detail)
            }
            Self::DuplicateJumpMeasure { measure } => {
                write!(
                    f,
                    "第 {} 小节存在多条跳转指令，同一小节最多允许一条",
                    measure
                )
            }
            Self::MaxStepsExceeded {
                max_steps,
                at_measure,
            } => {
                write!(
                    f,
                    "触发防死循环保护：执行步数超过上限 {}（中止于第 {} 小节）",
                    max_steps, at_measure
                )
            }
            Self::MaxExpandedMeasuresExceeded {
                max_expanded_measures,
                at_measure,
            } => {
                write!(
                    f,
                    "触发展开长度保护：展开小节数超过上限 {}（中止于第 {} 小节）",
                    max_expanded_measures, at_measure
                )
            }
        }
    }
}

impl Error for ScoreNavigationError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackPhase {
    Initial,
    PostJump,
    InCoda,
}

impl PlaybackPhase {
    fn tag(self) -> u8 {
        match self {
            Self::Initial => 1,
            Self::PostJump => 2,
            Self::InCoda => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedMeasureEntry {
    pub linear_index: usize,
    pub source_measure: u32,
    pub visit_count: u32,
    pub phase: PlaybackPhase,
    pub volta_bracket_id: Option<usize>,
    pub rehearsal_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceLinearMapping {
    pub linear_to_source: Vec<u32>,
    pub source_to_linear: BTreeMap<u32, Vec<usize>>,
}

impl SourceLinearMapping {
    pub fn source_for_linear(&self, linear_index: usize) -> Option<u32> {
        self.linear_to_source.get(linear_index).copied()
    }

    pub fn linear_positions_for_source(&self, source_measure: u32) -> &[usize] {
        match self.source_to_linear.get(&source_measure) {
            Some(positions) => positions.as_slice(),
            None => &[],
        }
    }

    pub fn play_count_for_source(&self, source_measure: u32) -> usize {
        self.linear_positions_for_source(source_measure).len()
    }

    pub fn skipped_source_measures(&self, total_measures: u32) -> Vec<u32> {
        let mut skipped = Vec::new();
        for measure in 1..=total_measures {
            if !self.source_to_linear.contains_key(&measure) {
                skipped.push(measure);
            }
        }
        skipped
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpTraceKind {
    RepeatBack,
    VoltaSkip,
    NavigationJump,
    ToCodaJump,
    FineStop,
}

impl JumpTraceKind {
    fn tag(self) -> u8 {
        match self {
            Self::RepeatBack => 1,
            Self::VoltaSkip => 2,
            Self::NavigationJump => 3,
            Self::ToCodaJump => 4,
            Self::FineStop => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpTraceEvent {
    pub step: usize,
    pub from_measure: u32,
    pub to_measure: Option<u32>,
    pub kind: JumpTraceKind,
    pub description_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RejectedJumpDiagnostic {
    pub step: usize,
    pub measure: u32,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpansionDiagnosticReport {
    pub total_source_measures: u32,
    pub total_expanded_measures: usize,
    pub total_steps: usize,
    pub skipped_measures: Vec<u32>,
    pub measure_play_counts: BTreeMap<u32, usize>,
    pub repeated_measures: BTreeMap<u32, usize>,
    pub jump_events: Vec<JumpTraceEvent>,
    pub rejected_jumps: Vec<RejectedJumpDiagnostic>,
    pub fingerprint_fnv1a64: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreExpansionResult {
    pub expanded_measures: Vec<ExpandedMeasureEntry>,
    pub mapping: SourceLinearMapping,
    pub resolved_repeats: Vec<ResolvedRepeatSection>,
    pub fingerprint_fnv1a64: u64,
    pub diagnostics: ExpansionDiagnosticReport,
}

#[derive(Debug, Clone)]
struct ResolvedVoltaGroup {
    repeat_index: usize,
    start_measure: u32,
    end_measure: u32,
    max_pass: u8,
    brackets: Vec<VoltaBracket>,
}

#[derive(Debug, Clone)]
struct ValidatedTopology {
    rehearsal_by_measure: BTreeMap<u32, String>,
    segno_measure: Option<u32>,
    coda_measure: Option<u32>,
    to_coda_measure: Option<u32>,
    fine_measure: Option<u32>,
    resolved_repeats: Vec<ResolvedRepeatSection>,
    volta_groups: Vec<ResolvedVoltaGroup>,
    end_repeat_to_section: BTreeMap<u32, usize>,
    jumps_by_measure: BTreeMap<u32, JumpInstruction>,
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: FNV1A_64_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV1A_64_PRIME);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.write_bytes(&[value]);
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_str(&mut self, text: &str) {
        self.write_u64(text.len() as u64);
        self.write_bytes(text.as_bytes());
    }

    fn finish(self) -> u64 {
        self.state
    }
}

pub fn format_rehearsal_label(
    style: RehearsalMarkStyle,
    sequence_index: u32,
    measure: u32,
    skip_letter_i: bool,
    prefix: &str,
) -> Result<String, ScoreNavigationError> {
    if sequence_index == 0 {
        return Err(ScoreNavigationError::InvalidRehearsalSequence { sequence_index });
    }
    if measure == 0 {
        return Err(ScoreNavigationError::MeasureOutOfRange {
            context: String::from("排练记号"),
            measure,
            measure_count: 0,
        });
    }
    let body = match style {
        RehearsalMarkStyle::Letter => format_letter_sequence(sequence_index, skip_letter_i),
        RehearsalMarkStyle::Number => sequence_index.to_string(),
        RehearsalMarkStyle::MeasureNumber => measure.to_string(),
    };
    Ok(format!("{}{}", prefix, body))
}

fn format_letter_sequence(sequence_index: u32, skip_letter_i: bool) -> String {
    let mut alphabet = Vec::with_capacity(26);
    for ch in b'A'..=b'Z' {
        if skip_letter_i && ch == b'I' {
            continue;
        }
        alphabet.push(ch as char);
    }
    let base = alphabet.len() as u32;
    let mut remaining = sequence_index;
    let mut chars = Vec::new();
    while remaining > 0 {
        let zero_based = remaining - 1;
        let idx = (zero_based % base) as usize;
        if let Some(&letter) = alphabet.get(idx) {
            chars.push(letter);
        }
        remaining = zero_based / base;
    }
    chars.reverse();
    chars.into_iter().collect()
}

pub fn generate_rehearsal_marks(
    measure_count: u32,
    anchor_measures: &[u32],
    config: &RehearsalMarkConfig,
) -> Result<Vec<RehearsalMark>, ScoreNavigationError> {
    if measure_count == 0 {
        return Err(ScoreNavigationError::InvalidMeasureCount { measure_count });
    }
    if config.start_index == 0 {
        return Err(ScoreNavigationError::InvalidRehearsalSequence {
            sequence_index: config.start_index,
        });
    }
    let mut sorted_measures = Vec::with_capacity(anchor_measures.len());
    let mut seen = BTreeSet::new();
    for &measure in anchor_measures {
        if measure == 0 || measure > measure_count {
            return Err(ScoreNavigationError::MeasureOutOfRange {
                context: String::from("排练记号生成"),
                measure,
                measure_count,
            });
        }
        if !seen.insert(measure) {
            return Err(ScoreNavigationError::DuplicateRehearsalMeasure { measure });
        }
        sorted_measures.push(measure);
    }
    sorted_measures.sort_unstable();

    let mut marks = Vec::with_capacity(sorted_measures.len());
    for (offset, measure) in sorted_measures.into_iter().enumerate() {
        let seq = config.start_index.saturating_add(offset as u32);
        let label = format_rehearsal_label(
            config.style,
            seq,
            measure,
            config.skip_letter_i,
            &config.prefix,
        )?;
        marks.push(RehearsalMark { measure, label });
    }
    Ok(marks)
}

pub fn validate_spec(
    spec: &ScoreNavigationSpec,
) -> Result<Vec<ResolvedRepeatSection>, ScoreNavigationError> {
    let topology = validate_and_resolve(spec)?;
    Ok(topology.resolved_repeats)
}

fn validate_and_resolve(
    spec: &ScoreNavigationSpec,
) -> Result<ValidatedTopology, ScoreNavigationError> {
    if spec.measure_count == 0 {
        return Err(ScoreNavigationError::InvalidMeasureCount {
            measure_count: spec.measure_count,
        });
    }
    if spec.limits.max_steps == 0 || spec.limits.max_expanded_measures == 0 {
        return Err(ScoreNavigationError::InvalidLimits {
            max_steps: spec.limits.max_steps,
            max_expanded_measures: spec.limits.max_expanded_measures,
        });
    }

    let rehearsal_by_measure = validate_rehearsal_marks(spec)?;
    let (segno_measure, coda_measure, to_coda_measure, fine_measure) = validate_anchors(spec)?;
    let jumps_by_measure = validate_jumps(
        spec,
        segno_measure,
        coda_measure,
        to_coda_measure,
        fine_measure,
    )?;
    let (resolved_repeats, volta_groups, end_repeat_to_section) =
        validate_repeats_and_voltas(spec)?;

    Ok(ValidatedTopology {
        rehearsal_by_measure,
        segno_measure,
        coda_measure,
        to_coda_measure,
        fine_measure,
        resolved_repeats,
        volta_groups,
        end_repeat_to_section,
        jumps_by_measure,
    })
}

fn validate_rehearsal_marks(
    spec: &ScoreNavigationSpec,
) -> Result<BTreeMap<u32, String>, ScoreNavigationError> {
    let mut by_measure = BTreeMap::new();
    let mut seen_labels = BTreeSet::new();
    for mark in &spec.rehearsal_marks {
        if mark.measure == 0 || mark.measure > spec.measure_count {
            return Err(ScoreNavigationError::MeasureOutOfRange {
                context: String::from("排练记号"),
                measure: mark.measure,
                measure_count: spec.measure_count,
            });
        }
        let trimmed = mark.label.trim();
        if trimmed.is_empty() {
            return Err(ScoreNavigationError::EmptyRehearsalLabel {
                measure: mark.measure,
            });
        }
        if by_measure.contains_key(&mark.measure) {
            return Err(ScoreNavigationError::DuplicateRehearsalMeasure {
                measure: mark.measure,
            });
        }
        if !seen_labels.insert(trimmed.to_string()) {
            return Err(ScoreNavigationError::DuplicateRehearsalLabel {
                label: trimmed.to_string(),
            });
        }
        by_measure.insert(mark.measure, trimmed.to_string());
    }
    Ok(by_measure)
}

fn validate_anchors(
    spec: &ScoreNavigationSpec,
) -> Result<(Option<u32>, Option<u32>, Option<u32>, Option<u32>), ScoreNavigationError> {
    let mut by_kind: BTreeMap<AnchorKind, u32> = BTreeMap::new();
    for anchor in &spec.anchors {
        if anchor.measure == 0 || anchor.measure > spec.measure_count {
            return Err(ScoreNavigationError::MeasureOutOfRange {
                context: format!("锚点 {}", anchor.kind.display_name_zh()),
                measure: anchor.measure,
                measure_count: spec.measure_count,
            });
        }
        if anchor.edge != anchor.kind.required_edge() {
            return Err(ScoreNavigationError::InvalidAnchorEdge {
                kind: anchor.kind,
                measure: anchor.measure,
                edge: anchor.edge,
            });
        }
        if let Some(&first_measure) = by_kind.get(&anchor.kind) {
            return Err(ScoreNavigationError::DuplicateAnchor {
                kind: anchor.kind,
                first_measure,
                second_measure: anchor.measure,
            });
        }
        by_kind.insert(anchor.kind, anchor.measure);
    }

    let segno = by_kind.get(&AnchorKind::Segno).copied();
    let coda = by_kind.get(&AnchorKind::Coda).copied();
    let to_coda = by_kind.get(&AnchorKind::ToCoda).copied();
    let fine = by_kind.get(&AnchorKind::Fine).copied();

    match (to_coda, coda) {
        (Some(tc), None) => {
            return Err(ScoreNavigationError::MissingRequiredAnchor {
                kind: AnchorKind::Coda,
                required_by: format!("第 {} 小节的 To Coda 锚点", tc),
            });
        }
        (Some(tc), Some(cd)) => {
            if tc >= cd {
                return Err(ScoreNavigationError::InvalidAnchorOrder {
                    detail: format!(
                        "To Coda（第 {} 小节）必须严格位于 Coda（第 {} 小节）之前",
                        tc, cd
                    ),
                });
            }
        }
        _ => {}
    }

    Ok((segno, coda, to_coda, fine))
}

fn validate_jumps(
    spec: &ScoreNavigationSpec,
    segno_measure: Option<u32>,
    coda_measure: Option<u32>,
    to_coda_measure: Option<u32>,
    fine_measure: Option<u32>,
) -> Result<BTreeMap<u32, JumpInstruction>, ScoreNavigationError> {
    let mut jumps_by_measure = BTreeMap::new();
    for jump in &spec.jumps {
        if jump.measure == 0 || jump.measure > spec.measure_count {
            return Err(ScoreNavigationError::MeasureOutOfRange {
                context: format!("跳转指令 {}", jump.kind.display_name_zh()),
                measure: jump.measure,
                measure_count: spec.measure_count,
            });
        }
        if jumps_by_measure.contains_key(&jump.measure) {
            return Err(ScoreNavigationError::DuplicateJumpMeasure {
                measure: jump.measure,
            });
        }
        let required_by = format!(
            "第 {} 小节的跳转指令 {}",
            jump.measure,
            jump.kind.display_name_zh()
        );
        if jump.kind.requires_segno() {
            let Some(segno) = segno_measure else {
                return Err(ScoreNavigationError::MissingRequiredAnchor {
                    kind: AnchorKind::Segno,
                    required_by,
                });
            };
            if segno > jump.measure {
                return Err(ScoreNavigationError::InvalidAnchorOrder {
                    detail: format!(
                        "Segno（第 {} 小节）不能位于跳转指令（第 {} 小节）之后",
                        segno, jump.measure
                    ),
                });
            }
        }
        if jump.kind.requires_fine() {
            let Some(fine) = fine_measure else {
                return Err(ScoreNavigationError::MissingRequiredAnchor {
                    kind: AnchorKind::Fine,
                    required_by,
                });
            };
            if fine > jump.measure {
                return Err(ScoreNavigationError::InvalidAnchorOrder {
                    detail: format!(
                        "Fine（第 {} 小节）不能位于跳转指令（第 {} 小节）之后",
                        fine, jump.measure
                    ),
                });
            }
            if let Some(segno) = segno_measure
                && jump.kind == JumpKind::DalSegnoAlFine
                && segno > fine
            {
                return Err(ScoreNavigationError::InvalidAnchorOrder {
                    detail: format!(
                        "D.S. al Fine 要求 Segno（第 {} 小节）不晚于 Fine（第 {} 小节）",
                        segno, fine
                    ),
                });
            }
        }
        if jump.kind.requires_coda() {
            let Some(tc) = to_coda_measure else {
                return Err(ScoreNavigationError::MissingRequiredAnchor {
                    kind: AnchorKind::ToCoda,
                    required_by,
                });
            };
            let Some(cd) = coda_measure else {
                return Err(ScoreNavigationError::MissingRequiredAnchor {
                    kind: AnchorKind::Coda,
                    required_by,
                });
            };
            if tc > jump.measure {
                return Err(ScoreNavigationError::InvalidAnchorOrder {
                    detail: format!(
                        "To Coda（第 {} 小节）不能位于跳转指令（第 {} 小节）之后",
                        tc, jump.measure
                    ),
                });
            }
            if cd <= jump.measure {
                return Err(ScoreNavigationError::InvalidAnchorOrder {
                    detail: format!(
                        "Coda（第 {} 小节）必须严格位于跳转指令（第 {} 小节）之后",
                        cd, jump.measure
                    ),
                });
            }
            if let Some(segno) = segno_measure
                && jump.kind == JumpKind::DalSegnoAlCoda
                && segno > tc
            {
                return Err(ScoreNavigationError::InvalidAnchorOrder {
                    detail: format!(
                        "D.S. al Coda 要求 Segno（第 {} 小节）不晚于 To Coda（第 {} 小节）",
                        segno, tc
                    ),
                });
            }
        }
        jumps_by_measure.insert(jump.measure, jump.clone());
    }
    Ok(jumps_by_measure)
}

fn validate_repeats_and_voltas(
    spec: &ScoreNavigationSpec,
) -> Result<
    (
        Vec<ResolvedRepeatSection>,
        Vec<ResolvedVoltaGroup>,
        BTreeMap<u32, usize>,
    ),
    ScoreNavigationError,
> {
    let mut start_measures = BTreeSet::new();
    let mut end_repeats: BTreeMap<u32, u8> = BTreeMap::new();

    for barline in &spec.repeat_barlines {
        if barline.measure == 0 || barline.measure > spec.measure_count {
            return Err(ScoreNavigationError::MeasureOutOfRange {
                context: String::from("反复小节线"),
                measure: barline.measure,
                measure_count: spec.measure_count,
            });
        }
        match barline.kind {
            RepeatBarlineKind::StartRepeat => {
                if !start_measures.insert(barline.measure) {
                    return Err(ScoreNavigationError::DuplicateRepeatBarline {
                        measure: barline.measure,
                        is_start: true,
                    });
                }
            }
            RepeatBarlineKind::EndRepeat { repeat_count } => {
                if repeat_count < 2 {
                    return Err(ScoreNavigationError::InvalidRepeatCount {
                        measure: barline.measure,
                        repeat_count,
                    });
                }
                if end_repeats.insert(barline.measure, repeat_count).is_some() {
                    return Err(ScoreNavigationError::DuplicateRepeatBarline {
                        measure: barline.measure,
                        is_start: false,
                    });
                }
            }
        }
    }

    let mut sorted_voltas = spec.volta_brackets.clone();
    let mut seen_volta_ids = BTreeSet::new();
    for volta in &sorted_voltas {
        if !seen_volta_ids.insert(volta.id) {
            return Err(ScoreNavigationError::DuplicateVoltaId { id: volta.id });
        }
        if volta.start_measure == 0
            || volta.start_measure > spec.measure_count
            || volta.end_measure == 0
            || volta.end_measure > spec.measure_count
        {
            return Err(ScoreNavigationError::MeasureOutOfRange {
                context: format!("跳房子括号 #{}", volta.id),
                measure: if volta.start_measure == 0 || volta.start_measure > spec.measure_count {
                    volta.start_measure
                } else {
                    volta.end_measure
                },
                measure_count: spec.measure_count,
            });
        }
        if volta.start_measure > volta.end_measure {
            return Err(ScoreNavigationError::InvalidVoltaRange {
                id: volta.id,
                start_measure: volta.start_measure,
                end_measure: volta.end_measure,
            });
        }
        if volta.pass_numbers.is_empty() {
            return Err(ScoreNavigationError::EmptyVoltaPasses { id: volta.id });
        }
        for &pass in &volta.pass_numbers {
            if pass == 0 {
                return Err(ScoreNavigationError::InvalidVoltaPassNumber { id: volta.id, pass });
            }
        }
    }
    sorted_voltas.sort_by_key(|v| (v.start_measure, v.end_measure, v.id));

    for pair in sorted_voltas.windows(2) {
        let first = &pair[0];
        let second = &pair[1];
        if first.end_measure >= second.start_measure {
            return Err(ScoreNavigationError::OverlappingVoltaBrackets {
                first_id: first.id,
                second_id: second.id,
            });
        }
    }

    let mut raw_groups: Vec<Vec<VoltaBracket>> = Vec::new();
    for volta in sorted_voltas {
        let starts_new_group = match raw_groups.last() {
            None => true,
            Some(group) => match group.last() {
                None => true,
                Some(prev) => {
                    let has_start_between = start_measures
                        .range((prev.end_measure + 1)..=volta.start_measure)
                        .next()
                        .is_some();
                    if has_start_between {
                        true
                    } else if volta.start_measure == prev.end_measure + 1 {
                        false
                    } else {
                        let prev_group_has_end_repeat = group
                            .iter()
                            .any(|b| end_repeats.contains_key(&b.end_measure));
                        let prev_group_complete = is_volta_group_passes_complete(group);
                        if prev_group_has_end_repeat && prev_group_complete {
                            let has_other_end_between = end_repeats
                                .range((prev.end_measure + 1)..volta.start_measure)
                                .next()
                                .is_some();
                            if has_other_end_between {
                                true
                            } else {
                                return Err(ScoreNavigationError::NonContiguousVoltaBrackets {
                                    first_id: prev.id,
                                    second_id: volta.id,
                                    gap_start: prev.end_measure + 1,
                                    gap_end: volta.start_measure - 1,
                                });
                            }
                        } else {
                            return Err(ScoreNavigationError::NonContiguousVoltaBrackets {
                                first_id: prev.id,
                                second_id: volta.id,
                                gap_start: prev.end_measure + 1,
                                gap_end: volta.start_measure - 1,
                            });
                        }
                    }
                }
            },
        };
        if starts_new_group {
            raw_groups.push(vec![volta]);
        } else if let Some(group) = raw_groups.last_mut() {
            group.push(volta);
        }
    }

    let mut validated_groups_meta: Vec<(u32, u32, u8, Vec<VoltaBracket>)> = Vec::new();
    let mut volta_chained_end_measures = BTreeSet::new();

    for group in raw_groups {
        let mut seen_passes: BTreeMap<u8, usize> = BTreeMap::new();
        let mut max_pass: u8 = 0;
        for bracket in &group {
            for &pass in &bracket.pass_numbers {
                if let Some(&first_id) = seen_passes.get(&pass) {
                    return Err(ScoreNavigationError::DuplicateVoltaPass {
                        pass,
                        first_id,
                        second_id: bracket.id,
                    });
                }
                seen_passes.insert(pass, bracket.id);
                if pass > max_pass {
                    max_pass = pass;
                }
            }
        }
        if max_pass < 2 {
            return Err(ScoreNavigationError::IncompleteVoltaPassCoverage {
                max_pass: 2,
                missing_passes: vec![2],
            });
        }
        let mut missing_passes = Vec::new();
        for pass in 1..=max_pass {
            if !seen_passes.contains_key(&pass) {
                missing_passes.push(pass);
            }
        }
        if !missing_passes.is_empty() {
            return Err(ScoreNavigationError::IncompleteVoltaPassCoverage {
                max_pass,
                missing_passes,
            });
        }
        let Some(first_bracket) = group.first() else {
            continue;
        };
        let Some(last_bracket) = group.last() else {
            continue;
        };
        if !last_bracket.pass_numbers.contains(&max_pass) {
            return Err(ScoreNavigationError::VoltaRepeatMismatch {
                detail: format!(
                    "最后一个跳房子括号 #{} 必须包含最终演奏遍数 {}",
                    last_bracket.id, max_pass
                ),
            });
        }
        let non_final_count = group.len().saturating_sub(1);
        for bracket in group.iter().take(non_final_count) {
            let Some(&declared_repeat) = end_repeats.get(&bracket.end_measure) else {
                return Err(ScoreNavigationError::VoltaRepeatMismatch {
                    detail: format!(
                        "非末尾跳房子括号 #{} 的结束小节 {} 缺少终止反复记号",
                        bracket.id, bracket.end_measure
                    ),
                });
            };
            if non_final_count == 1 && declared_repeat != max_pass {
                return Err(ScoreNavigationError::VoltaRepeatMismatch {
                    detail: format!(
                        "第 {} 小节的终止反复次数（{}）与跳房子最大遍数（{}）不一致",
                        bracket.end_measure, declared_repeat, max_pass
                    ),
                });
            }
            if non_final_count > 1 && declared_repeat > max_pass {
                return Err(ScoreNavigationError::VoltaRepeatMismatch {
                    detail: format!(
                        "第 {} 小节的终止反复次数（{}）超过跳房子最大遍数（{}）",
                        bracket.end_measure, declared_repeat, max_pass
                    ),
                });
            }
            volta_chained_end_measures.insert(bracket.end_measure);
        }
        if end_repeats.contains_key(&last_bracket.end_measure) {
            return Err(ScoreNavigationError::VoltaRepeatMismatch {
                detail: format!(
                    "末尾跳房子括号 #{} 的结束小节 {} 不应再放置终止反复记号",
                    last_bracket.id, last_bracket.end_measure
                ),
            });
        }
        validated_groups_meta.push((
            first_bracket.start_measure,
            last_bracket.end_measure,
            max_pass,
            group,
        ));
    }

    let mut repeat_events: Vec<(u32, bool, u8)> = Vec::new();
    for &start_m in &start_measures {
        repeat_events.push((start_m, true, 0));
    }
    for (&end_m, &count) in &end_repeats {
        repeat_events.push((end_m, false, count));
    }
    repeat_events
        .sort_by_key(|&(measure, is_start, _)| (measure, if is_start { 0_u8 } else { 1_u8 }));

    let mut resolved_repeats: Vec<ResolvedRepeatSection> = Vec::new();
    let mut end_repeat_to_section: BTreeMap<u32, usize> = BTreeMap::new();
    let mut volta_groups: Vec<ResolvedVoltaGroup> = Vec::new();

    let mut open_start: Option<u32> = None;
    let mut last_section_end: u32 = 0;

    for (measure, is_start, repeat_count) in repeat_events {
        if is_start {
            if let Some(first_start) = open_start {
                return Err(ScoreNavigationError::NestedStartRepeat {
                    first_measure: first_start,
                    second_measure: measure,
                });
            }
            open_start = Some(measure);
        } else {
            let matching_volta_group_idx = validated_groups_meta
                .iter()
                .position(|(g_start, g_end, _, _)| measure >= *g_start && measure <= *g_end);

            if let Some(vg_idx) = matching_volta_group_idx {
                let (g_start, g_end, max_pass, ref brackets) = validated_groups_meta[vg_idx];
                if let Some(existing_group_pos) = volta_groups
                    .iter()
                    .position(|g| g.start_measure == g_start && g.end_measure == g_end)
                {
                    let section_idx = volta_groups[existing_group_pos].repeat_index;
                    end_repeat_to_section.insert(measure, section_idx);
                    continue;
                }
                let start_measure = match open_start {
                    Some(m) => m,
                    None => {
                        if last_section_end == 0 {
                            1
                        } else {
                            last_section_end + 1
                        }
                    }
                };
                if start_measure > g_start {
                    return Err(ScoreNavigationError::VoltaRepeatMismatch {
                        detail: format!(
                            "起始反复小节 {} 晚于跳房子组起始小节 {}",
                            start_measure, g_start
                        ),
                    });
                }
                let section_idx = resolved_repeats.len();
                let bracket_ids = brackets.iter().map(|b| b.id).collect();
                resolved_repeats.push(ResolvedRepeatSection {
                    start_measure,
                    end_measure: g_end,
                    repeat_count: max_pass,
                    volta_bracket_ids: bracket_ids,
                });
                end_repeat_to_section.insert(measure, section_idx);
                volta_groups.push(ResolvedVoltaGroup {
                    repeat_index: section_idx,
                    start_measure: g_start,
                    end_measure: g_end,
                    max_pass,
                    brackets: brackets.clone(),
                });
                open_start = None;
                last_section_end = g_end;
            } else {
                let start_measure = match open_start {
                    Some(m) => m,
                    None => {
                        if last_section_end == 0 {
                            1
                        } else {
                            last_section_end + 1
                        }
                    }
                };
                if start_measure > measure {
                    return Err(ScoreNavigationError::VoltaRepeatMismatch {
                        detail: format!(
                            "起始反复小节 {} 晚于终止反复小节 {}",
                            start_measure, measure
                        ),
                    });
                }
                let section_idx = resolved_repeats.len();
                resolved_repeats.push(ResolvedRepeatSection {
                    start_measure,
                    end_measure: measure,
                    repeat_count,
                    volta_bracket_ids: Vec::new(),
                });
                end_repeat_to_section.insert(measure, section_idx);
                open_start = None;
                last_section_end = measure;
            }
        }
    }

    if let Some(unclosed) = open_start {
        return Err(ScoreNavigationError::UnclosedStartRepeat {
            start_measure: unclosed,
        });
    }

    for (g_start, g_end, _, _) in &validated_groups_meta {
        let attached = volta_groups
            .iter()
            .any(|g| g.start_measure == *g_start && g.end_measure == *g_end);
        if !attached {
            return Err(ScoreNavigationError::VoltaRepeatMismatch {
                detail: format!(
                    "小节区间 {}..={} 的跳房子组未关联到任何反复段落",
                    g_start, g_end
                ),
            });
        }
    }

    let _ = volta_chained_end_measures;
    Ok((resolved_repeats, volta_groups, end_repeat_to_section))
}

fn is_volta_group_passes_complete(group: &[VoltaBracket]) -> bool {
    let mut passes = BTreeSet::new();
    let mut max_pass = 0_u8;
    for bracket in group {
        for &p in &bracket.pass_numbers {
            passes.insert(p);
            if p > max_pass {
                max_pass = p;
            }
        }
    }
    if max_pass < 2 {
        return false;
    }
    (1..=max_pass).all(|p| passes.contains(&p))
}

pub fn expand_score_navigation(
    spec: &ScoreNavigationSpec,
) -> Result<ScoreExpansionResult, ScoreNavigationError> {
    let topology = validate_and_resolve(spec)?;

    let mut expanded_measures: Vec<ExpandedMeasureEntry> = Vec::new();
    let mut linear_to_source: Vec<u32> = Vec::new();
    let mut source_to_linear: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut visit_counts: BTreeMap<u32, u32> = BTreeMap::new();
    let mut jump_events: Vec<JumpTraceEvent> = Vec::new();
    let mut rejected_jumps: Vec<RejectedJumpDiagnostic> = Vec::new();

    let mut repeat_passes: BTreeMap<usize, u8> = BTreeMap::new();
    let mut triggered_jumps: BTreeSet<u32> = BTreeSet::new();

    let mut current_measure: u32 = 1;
    let mut step: usize = 0;
    let mut phase = PlaybackPhase::Initial;
    let mut active_jump_kind: Option<JumpKind> = None;
    let mut honor_repeats = true;

    while current_measure <= spec.measure_count {
        step += 1;
        if step > spec.limits.max_steps {
            return Err(ScoreNavigationError::MaxStepsExceeded {
                max_steps: spec.limits.max_steps,
                at_measure: current_measure,
            });
        }

        if let Some((group, bracket_opt)) =
            locate_volta_entry(&topology.volta_groups, current_measure)
        {
            let pass_for_section = if honor_repeats {
                match repeat_passes.get(&group.repeat_index) {
                    Some(&p) => p,
                    None => 1,
                }
            } else {
                group.max_pass
            };
            let needs_routing = match bracket_opt {
                Some(b) => !b.pass_numbers.contains(&pass_for_section),
                None => false,
            };
            if needs_routing {
                if let Some(target_bracket) = group
                    .brackets
                    .iter()
                    .find(|b| b.pass_numbers.contains(&pass_for_section))
                {
                    let target_measure = target_bracket.start_measure;
                    jump_events.push(JumpTraceEvent {
                        step,
                        from_measure: current_measure,
                        to_measure: Some(target_measure),
                        kind: JumpTraceKind::VoltaSkip,
                        description_zh: format!(
                            "第 {} 遍演奏跳过第 {} 小节，进入跳房子括号 #{}（第 {} 小节）",
                            pass_for_section, current_measure, target_bracket.id, target_measure
                        ),
                    });
                    current_measure = target_measure;
                    continue;
                }
            }
        }

        if expanded_measures.len() >= spec.limits.max_expanded_measures {
            return Err(ScoreNavigationError::MaxExpandedMeasuresExceeded {
                max_expanded_measures: spec.limits.max_expanded_measures,
                at_measure: current_measure,
            });
        }

        let visit_entry = visit_counts.entry(current_measure).or_insert(0);
        *visit_entry += 1;
        let visit_count = *visit_entry;
        let linear_index = expanded_measures.len();
        let volta_bracket_id = find_containing_volta_id(&topology.volta_groups, current_measure);
        let rehearsal_label = topology.rehearsal_by_measure.get(&current_measure).cloned();

        expanded_measures.push(ExpandedMeasureEntry {
            linear_index,
            source_measure: current_measure,
            visit_count,
            phase,
            volta_bracket_id,
            rehearsal_label,
        });
        linear_to_source.push(current_measure);
        source_to_linear
            .entry(current_measure)
            .or_default()
            .push(linear_index);

        if phase == PlaybackPhase::PostJump
            && let Some(kind) = active_jump_kind
        {
            if kind.requires_fine() && topology.fine_measure == Some(current_measure) {
                jump_events.push(JumpTraceEvent {
                    step,
                    from_measure: current_measure,
                    to_measure: None,
                    kind: JumpTraceKind::FineStop,
                    description_zh: format!(
                        "在 {} 跳转后到达第 {} 小节 Fine 终止点，演奏结束",
                        kind.display_name_zh(),
                        current_measure
                    ),
                });
                break;
            }
            if kind.requires_coda()
                && topology.to_coda_measure == Some(current_measure)
                && let Some(coda_m) = topology.coda_measure
            {
                jump_events.push(JumpTraceEvent {
                    step,
                    from_measure: current_measure,
                    to_measure: Some(coda_m),
                    kind: JumpTraceKind::ToCodaJump,
                    description_zh: format!(
                        "到达第 {} 小节 To Coda 标记，跳转至第 {} 小节 Coda 尾声",
                        current_measure, coda_m
                    ),
                });
                phase = PlaybackPhase::InCoda;
                current_measure = coda_m;
                continue;
            }
        }

        if let Some(&section_idx) = topology.end_repeat_to_section.get(&current_measure) {
            let section = &topology.resolved_repeats[section_idx];
            let current_pass = match repeat_passes.get(&section_idx) {
                Some(&p) => p,
                None => 1,
            };
            if !honor_repeats {
                rejected_jumps.push(RejectedJumpDiagnostic {
                    step,
                    measure: current_measure,
                    reason_zh: format!(
                        "跳转后遵循不再反复规则，跳过第 {} 小节的终止反复跳转",
                        current_measure
                    ),
                });
            } else if current_pass < section.repeat_count {
                let next_pass = current_pass + 1;
                repeat_passes.insert(section_idx, next_pass);
                jump_events.push(JumpTraceEvent {
                    step,
                    from_measure: current_measure,
                    to_measure: Some(section.start_measure),
                    kind: JumpTraceKind::RepeatBack,
                    description_zh: format!(
                        "第 {} 小节终止反复跳转回第 {} 小节（开始第 {}/{} 遍）",
                        current_measure, section.start_measure, next_pass, section.repeat_count
                    ),
                });
                current_measure = section.start_measure;
                continue;
            }
        }

        if let Some(jump) = topology.jumps_by_measure.get(&current_measure) {
            let already_triggered = triggered_jumps.contains(&current_measure);
            if already_triggered && !jump.allow_retrigger {
                rejected_jumps.push(RejectedJumpDiagnostic {
                    step,
                    measure: current_measure,
                    reason_zh: format!(
                        "第 {} 小节的 {} 跳转指令已触发过，为防止死循环已忽略重复跳转",
                        current_measure,
                        jump.kind.display_name_zh()
                    ),
                });
            } else {
                triggered_jumps.insert(current_measure);
                let target_measure = if jump.kind.requires_segno() {
                    match topology.segno_measure {
                        Some(segno) => segno,
                        None => {
                            return Err(ScoreNavigationError::MissingRequiredAnchor {
                                kind: AnchorKind::Segno,
                                required_by: format!(
                                    "第 {} 小节的 {}",
                                    current_measure,
                                    jump.kind.display_name_zh()
                                ),
                            });
                        }
                    }
                } else {
                    1
                };
                phase = PlaybackPhase::PostJump;
                active_jump_kind = Some(jump.kind);
                honor_repeats = jump.repeat_policy == RepeatPolicyAfterJump::HonorRepeats;
                if honor_repeats {
                    repeat_passes.clear();
                }
                jump_events.push(JumpTraceEvent {
                    step,
                    from_measure: current_measure,
                    to_measure: Some(target_measure),
                    kind: JumpTraceKind::NavigationJump,
                    description_zh: format!(
                        "执行第 {} 小节的 {}，跳转至第 {} 小节",
                        current_measure,
                        jump.kind.display_name_zh(),
                        target_measure
                    ),
                });
                current_measure = target_measure;
                continue;
            }
        }

        current_measure += 1;
    }

    let mapping = SourceLinearMapping {
        linear_to_source,
        source_to_linear,
    };
    let skipped_measures = mapping.skipped_source_measures(spec.measure_count);
    let mut measure_play_counts = BTreeMap::new();
    let mut repeated_measures = BTreeMap::new();
    for measure in 1..=spec.measure_count {
        let count = mapping.play_count_for_source(measure);
        measure_play_counts.insert(measure, count);
        if count > 1 {
            repeated_measures.insert(measure, count);
        }
    }

    let fingerprint_fnv1a64 = compute_expansion_fingerprint(
        spec.measure_count,
        &expanded_measures,
        &jump_events,
        &rejected_jumps,
    );

    let summary_zh = build_summary_zh(
        spec.measure_count,
        expanded_measures.len(),
        step,
        &skipped_measures,
        &repeated_measures,
        &rejected_jumps,
        fingerprint_fnv1a64,
    );

    let diagnostics = ExpansionDiagnosticReport {
        total_source_measures: spec.measure_count,
        total_expanded_measures: expanded_measures.len(),
        total_steps: step,
        skipped_measures,
        measure_play_counts,
        repeated_measures,
        jump_events,
        rejected_jumps,
        fingerprint_fnv1a64,
        summary_zh,
    };

    Ok(ScoreExpansionResult {
        expanded_measures,
        mapping,
        resolved_repeats: topology.resolved_repeats,
        fingerprint_fnv1a64,
        diagnostics,
    })
}

fn locate_volta_entry(
    groups: &[ResolvedVoltaGroup],
    measure: u32,
) -> Option<(&ResolvedVoltaGroup, Option<&VoltaBracket>)> {
    for group in groups {
        if measure >= group.start_measure && measure <= group.end_measure {
            let bracket = group
                .brackets
                .iter()
                .find(|b| measure >= b.start_measure && measure <= b.end_measure);
            return Some((group, bracket));
        }
    }
    None
}

fn find_containing_volta_id(groups: &[ResolvedVoltaGroup], measure: u32) -> Option<usize> {
    for group in groups {
        if measure >= group.start_measure && measure <= group.end_measure {
            for bracket in &group.brackets {
                if measure >= bracket.start_measure && measure <= bracket.end_measure {
                    return Some(bracket.id);
                }
            }
        }
    }
    None
}

fn compute_expansion_fingerprint(
    measure_count: u32,
    expanded: &[ExpandedMeasureEntry],
    jump_events: &[JumpTraceEvent],
    rejected_jumps: &[RejectedJumpDiagnostic],
) -> u64 {
    let mut hasher = Fnv1a64::new();
    hasher.write_str("unbound-daw:score-navigation-v1");
    hasher.write_u32(measure_count);
    hasher.write_u64(expanded.len() as u64);
    for entry in expanded {
        hasher.write_u64(entry.linear_index as u64);
        hasher.write_u32(entry.source_measure);
        hasher.write_u32(entry.visit_count);
        hasher.write_u8(entry.phase.tag());
        match entry.volta_bracket_id {
            Some(id) => {
                hasher.write_u8(1);
                hasher.write_u64(id as u64);
            }
            None => hasher.write_u8(0),
        }
        match &entry.rehearsal_label {
            Some(label) => {
                hasher.write_u8(1);
                hasher.write_str(label);
            }
            None => hasher.write_u8(0),
        }
    }
    hasher.write_u64(jump_events.len() as u64);
    for event in jump_events {
        hasher.write_u64(event.step as u64);
        hasher.write_u32(event.from_measure);
        match event.to_measure {
            Some(target) => {
                hasher.write_u8(1);
                hasher.write_u32(target);
            }
            None => hasher.write_u8(0),
        }
        hasher.write_u8(event.kind.tag());
    }
    hasher.write_u64(rejected_jumps.len() as u64);
    for rejected in rejected_jumps {
        hasher.write_u64(rejected.step as u64);
        hasher.write_u32(rejected.measure);
        hasher.write_str(&rejected.reason_zh);
    }
    hasher.finish()
}

fn build_summary_zh(
    total_source_measures: u32,
    total_expanded_measures: usize,
    total_steps: usize,
    skipped_measures: &[u32],
    repeated_measures: &BTreeMap<u32, usize>,
    rejected_jumps: &[RejectedJumpDiagnostic],
    fingerprint: u64,
) -> String {
    let skipped_text = if skipped_measures.is_empty() {
        String::from("无")
    } else {
        skipped_measures
            .iter()
            .map(|m| m.to_string())
            .collect::<Vec<_>>()
            .join("、")
    };
    let repeated_text = if repeated_measures.is_empty() {
        String::from("无")
    } else {
        repeated_measures
            .iter()
            .map(|(m, c)| format!("第{}小节×{}", m, c))
            .collect::<Vec<_>>()
            .join("，")
    };
    let rejected_text = if rejected_jumps.is_empty() {
        String::from("无")
    } else {
        rejected_jumps
            .iter()
            .map(|r| r.reason_zh.as_str())
            .collect::<Vec<_>>()
            .join("；")
    };
    format!(
        "总谱展开完成：源小节 {} 个，展开后 {} 小节，执行 {} 步；跳过小节：{}；重复演奏：{}；异常/忽略跳转：{}；FNV-1a 指纹：{:016x}",
        total_source_measures,
        total_expanded_measures,
        total_steps,
        skipped_text,
        repeated_text,
        rejected_text,
        fingerprint
    )
}

#[cfg(test)]
mod tests;
