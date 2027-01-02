use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_UNROLLED_MEASURES: usize = 2048;
const DEFAULT_MAX_JUMP_TRANSITIONS: usize = 64;

pub fn default_max_unrolled_measures() -> usize {
    DEFAULT_MAX_UNROLLED_MEASURES
}

pub fn default_max_jump_transitions() -> usize {
    DEFAULT_MAX_JUMP_TRANSITIONS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftBarline {
    Normal,
    RepeatStart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightBarline {
    Normal,
    RepeatEnd { repeat_count: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationMarker {
    Segno {
        label: String,
    },
    Coda {
        label: String,
    },
    Fine,
    ToCoda {
        target_coda_label: String,
        trigger_after_jump_only: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JumpDirective {
    DaCapo,
    DaCapoAlFine,
    DaCapoAlCoda {
        target_coda_label: String,
    },
    DalSegno {
        target_segno_label: String,
    },
    DalSegnoAlFine {
        target_segno_label: String,
    },
    DalSegnoAlCoda {
        target_segno_label: String,
        target_coda_label: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpRepeatPolicy {
    SkipInnerRepeats,
    PlayInnerRepeats,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaBracket {
    pub id: u32,
    pub start_measure: usize,
    pub end_measure: usize,
    pub passes: BTreeSet<u32>,
    pub open_ended: bool,
}

impl VoltaBracket {
    pub fn new(
        id: u32,
        start_measure: usize,
        end_measure: usize,
        passes: BTreeSet<u32>,
        open_ended: bool,
    ) -> Self {
        Self {
            id,
            start_measure,
            end_measure,
            passes,
            open_ended,
        }
    }

    pub fn contains_measure(&self, measure_index: usize) -> bool {
        measure_index >= self.start_measure && measure_index <= self.end_measure
    }

    pub fn max_pass(&self) -> Option<u32> {
        self.passes.iter().next_back().copied()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureSpec {
    pub measure_index: usize,
    pub duration_ticks: u64,
    pub left_barline: LeftBarline,
    pub right_barline: RightBarline,
    pub markers: Vec<NavigationMarker>,
    pub jump_directive: Option<JumpDirective>,
}

impl MeasureSpec {
    pub fn plain(measure_index: usize, duration_ticks: u64) -> Self {
        Self {
            measure_index,
            duration_ticks,
            left_barline: LeftBarline::Normal,
            right_barline: RightBarline::Normal,
            markers: Vec::new(),
            jump_directive: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreRepeatSpec {
    pub measures: Vec<MeasureSpec>,
    pub voltas: Vec<VoltaBracket>,
}

impl ScoreRepeatSpec {
    pub fn new(measures: Vec<MeasureSpec>, voltas: Vec<VoltaBracket>) -> Self {
        Self { measures, voltas }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnrollConfig {
    pub max_unrolled_measures: usize,
    pub max_jump_transitions: usize,
    pub dc_ds_repeat_policy: JumpRepeatPolicy,
    pub strict_nesting_validation: bool,
    pub allow_implicit_start_repeat: bool,
}

impl Default for UnrollConfig {
    fn default() -> Self {
        Self {
            max_unrolled_measures: DEFAULT_MAX_UNROLLED_MEASURES,
            max_jump_transitions: DEFAULT_MAX_JUMP_TRANSITIONS,
            dc_ds_repeat_policy: JumpRepeatPolicy::SkipInnerRepeats,
            strict_nesting_validation: true,
            allow_implicit_start_repeat: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnrollDiagnostic {
    pub severity: DiagnosticSeverity,
    pub measure_index: Option<usize>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatSpan {
    pub span_id: usize,
    pub start_measure: usize,
    pub end_measure: usize,
    pub total_passes: u32,
    pub depth: usize,
    pub parent_span_id: Option<usize>,
    pub volta_ids: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionReason {
    Start,
    Sequential,
    RepeatBack {
        from_measure: usize,
        span_id: usize,
        next_pass: u32,
    },
    VoltaSkip {
        from_measure: usize,
        skipped_volta_id: u32,
        target_volta_id: Option<u32>,
    },
    DaCapoJump {
        from_measure: usize,
    },
    DalSegnoJump {
        from_measure: usize,
        segno_label: String,
    },
    ToCodaJump {
        from_measure: usize,
        coda_label: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnrolledMeasureEvent {
    pub playback_index: usize,
    pub source_measure: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub duration_ticks: u64,
    pub pass_number: u32,
    pub active_volta_id: Option<u32>,
    pub in_dc_ds_tail: bool,
    pub in_coda: bool,
    pub transition_reason: TransitionReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaybackPosition {
    pub playback_index: usize,
    pub source_measure: usize,
    pub offset_in_measure_ticks: u64,
    pub pass_number: u32,
    pub active_volta_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnrolledTimeline {
    pub events: Vec<UnrolledMeasureEvent>,
    pub total_ticks: u64,
    pub total_measures: usize,
    pub repeat_spans: Vec<RepeatSpan>,
    pub diagnostics: Vec<UnrollDiagnostic>,
    pub source_to_playback_indices: BTreeMap<usize, Vec<usize>>,
}

impl UnrolledTimeline {
    pub fn locate_by_tick(&self, tick: u64) -> Option<PlaybackPosition> {
        if self.events.is_empty() || tick >= self.total_ticks {
            return None;
        }
        let mut low = 0usize;
        let mut high = self.events.len();
        while low < high {
            let mid = low + (high - low) / 2;
            let ev = &self.events[mid];
            if tick < ev.start_tick {
                high = mid;
            } else if tick >= ev.end_tick {
                low = mid + 1;
            } else {
                return Some(PlaybackPosition {
                    playback_index: ev.playback_index,
                    source_measure: ev.source_measure,
                    offset_in_measure_ticks: tick - ev.start_tick,
                    pass_number: ev.pass_number,
                    active_volta_id: ev.active_volta_id,
                });
            }
        }
        None
    }

    pub fn playback_occurrences(&self, source_measure: usize) -> &[usize] {
        match self.source_to_playback_indices.get(&source_measure) {
            Some(indices) => indices.as_slice(),
            None => &[],
        }
    }

    pub fn source_tick_to_playback_ticks(
        &self,
        source_measure: usize,
        offset_ticks: u64,
    ) -> Vec<u64> {
        let mut out = Vec::new();
        for &playback_idx in self.playback_occurrences(source_measure) {
            if let Some(ev) = self.events.get(playback_idx)
                && offset_ticks < ev.duration_ticks
                && let Some(abs_tick) = ev.start_tick.checked_add(offset_ticks)
            {
                out.push(abs_tick);
            }
        }
        out
    }

    pub fn source_sequence(&self) -> Vec<usize> {
        self.events.iter().map(|ev| ev.source_measure).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnrollError {
    EmptyScore,
    NonSequentialMeasureIndex {
        wanted_index: usize,
        actual_index: usize,
    },
    ZeroDurationMeasure {
        measure_index: usize,
    },
    InvalidRepeatCount {
        measure_index: usize,
        repeat_count: u32,
    },
    UnmatchedRepeatEnd {
        measure_index: usize,
    },
    UnclosedRepeatStart {
        measure_index: usize,
    },
    InvalidVoltaRange {
        volta_id: u32,
        start_measure: usize,
        end_measure: usize,
        measure_count: usize,
    },
    EmptyVoltaPasses {
        volta_id: u32,
    },
    InvalidVoltaPassNumber {
        volta_id: u32,
        pass_number: u32,
    },
    DuplicateVoltaId {
        volta_id: u32,
    },
    OverlappingVoltaPass {
        volta_id_a: u32,
        volta_id_b: u32,
        pass_number: u32,
        measure_index: usize,
    },
    DuplicateSegnoLabel {
        label: String,
        first_measure: usize,
        second_measure: usize,
    },
    DuplicateCodaLabel {
        label: String,
        first_measure: usize,
        second_measure: usize,
    },
    MissingSegnoTarget {
        from_measure: usize,
        label: String,
    },
    MissingCodaTarget {
        from_measure: usize,
        label: String,
    },
    MissingFineMarker {
        from_measure: usize,
    },
    InvalidMaxLimits {
        max_unrolled_measures: usize,
        max_jump_transitions: usize,
    },
    InfiniteLoopDetected {
        measure_index: usize,
        transition_count: usize,
    },
    MaxUnrolledMeasuresExceeded {
        limit: usize,
    },
    MaxJumpTransitionsExceeded {
        limit: usize,
    },
    TickOverflow {
        measure_index: usize,
    },
}

impl fmt::Display for UnrollError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyScore => write!(f, "乐谱小节列表为空，无法执行反复与跳转展开"),
            Self::NonSequentialMeasureIndex {
                wanted_index,
                actual_index,
            } => write!(
                f,
                "小节索引不连续：第 {} 个小节应标记为索引 {}，实际为 {}",
                wanted_index + 1,
                wanted_index,
                actual_index
            ),
            Self::ZeroDurationMeasure { measure_index } => write!(
                f,
                "第 {} 小节时长为 0，无法构建线性播放时间轴",
                measure_index + 1
            ),
            Self::InvalidRepeatCount {
                measure_index,
                repeat_count,
            } => write!(
                f,
                "第 {} 小节的反复结束小节线遍数无效（{}），至少应为 2 遍",
                measure_index + 1,
                repeat_count
            ),
            Self::UnmatchedRepeatEnd { measure_index } => write!(
                f,
                "第 {} 小节存在未配对的反复结束小节线，且当前配置不允许隐式反复起点",
                measure_index + 1
            ),
            Self::UnclosedRepeatStart { measure_index } => write!(
                f,
                "第 {} 小节的反复起始小节线缺少配对的反复结束小节线",
                measure_index + 1
            ),
            Self::InvalidVoltaRange {
                volta_id,
                start_measure,
                end_measure,
                measure_count,
            } => write!(
                f,
                "跳房子 #{} 的小节范围无效（起止索引 {}..={}，总小节数 {}）",
                volta_id, start_measure, end_measure, measure_count
            ),
            Self::EmptyVoltaPasses { volta_id } => {
                write!(f, "跳房子 #{} 未指定任何有效演奏遍次", volta_id)
            }
            Self::InvalidVoltaPassNumber {
                volta_id,
                pass_number,
            } => write!(
                f,
                "跳房子 #{} 包含无效遍次编号 {}（遍次必须大于或等于 1）",
                volta_id, pass_number
            ),
            Self::DuplicateVoltaId { volta_id } => {
                write!(f, "检测到重复的跳房子编号 #{}", volta_id)
            }
            Self::OverlappingVoltaPass {
                volta_id_a,
                volta_id_b,
                pass_number,
                measure_index,
            } => write!(
                f,
                "第 {} 小节处跳房子 #{} 与 #{} 在第 {} 遍发生重叠冲突",
                measure_index + 1,
                volta_id_a,
                volta_id_b,
                pass_number
            ),
            Self::DuplicateSegnoLabel {
                label,
                first_measure,
                second_measure,
            } => write!(
                f,
                "记号 Segno「{}」重复定义于第 {} 小节与第 {} 小节",
                label,
                first_measure + 1,
                second_measure + 1
            ),
            Self::DuplicateCodaLabel {
                label,
                first_measure,
                second_measure,
            } => write!(
                f,
                "尾声 Coda「{}」重复定义于第 {} 小节与第 {} 小节",
                label,
                first_measure + 1,
                second_measure + 1
            ),
            Self::MissingSegnoTarget {
                from_measure,
                label,
            } => write!(
                f,
                "第 {} 小节的 Dal Segno 跳转目标「{}」在乐谱中不存在",
                from_measure + 1,
                label
            ),
            Self::MissingCodaTarget {
                from_measure,
                label,
            } => write!(
                f,
                "第 {} 小节指向的尾声目标 Coda「{}」在乐谱中不存在",
                from_measure + 1,
                label
            ),
            Self::MissingFineMarker { from_measure } => write!(
                f,
                "第 {} 小节使用了 al Fine 跳转指令，但乐谱中未定义 Fine 结束记号",
                from_measure + 1
            ),
            Self::InvalidMaxLimits {
                max_unrolled_measures,
                max_jump_transitions,
            } => write!(
                f,
                "展开安全上限配置无效：最大展开小节数为 {}，最大跳转次数为 {}（均须大于 0）",
                max_unrolled_measures, max_jump_transitions
            ),
            Self::InfiniteLoopDetected {
                measure_index,
                transition_count,
            } => write!(
                f,
                "在第 {} 小节检测到无限循环死锁（已累计 {} 次控制流跳转），已强制中止展开",
                measure_index + 1,
                transition_count
            ),
            Self::MaxUnrolledMeasuresExceeded { limit } => {
                write!(f, "展开后的总小节数超过最大保护上限（{} 小节）", limit)
            }
            Self::MaxJumpTransitionsExceeded { limit } => {
                write!(f, "反复与导航跳转总次数超过最大保护上限（{} 次）", limit)
            }
            Self::TickOverflow { measure_index } => {
                write!(
                    f,
                    "第 {} 小节累加播放时间轴时钟刻度发生整数溢出",
                    measure_index + 1
                )
            }
        }
    }
}

impl Error for UnrollError {}

struct ParsedNavigation {
    segno_positions: BTreeMap<String, usize>,
    coda_positions: BTreeMap<String, usize>,
    fine_measures: BTreeSet<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct StateSignature {
    measure_index: usize,
    dc_ds_active: bool,
    stop_at_fine: bool,
    pending_coda: Option<String>,
    in_coda: bool,
    pass_snapshot: Vec<(usize, u32)>,
}

pub fn parse_repeat_spans(
    spec: &ScoreRepeatSpec,
    config: &UnrollConfig,
) -> Result<(Vec<RepeatSpan>, Vec<UnrollDiagnostic>), UnrollError> {
    if spec.measures.is_empty() {
        return Err(UnrollError::EmptyScore);
    }
    let mut diagnostics = Vec::new();
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut spans: Vec<RepeatSpan> = Vec::new();
    let mut last_closed_end: Option<usize> = None;

    for (idx, measure) in spec.measures.iter().enumerate() {
        if measure.measure_index != idx {
            return Err(UnrollError::NonSequentialMeasureIndex {
                wanted_index: idx,
                actual_index: measure.measure_index,
            });
        }
        if measure.duration_ticks == 0 {
            return Err(UnrollError::ZeroDurationMeasure { measure_index: idx });
        }

        if measure.left_barline == LeftBarline::RepeatStart {
            let depth = stack.len();
            stack.push((idx, depth));
        }

        if let RightBarline::RepeatEnd { repeat_count } = measure.right_barline {
            if repeat_count < 2 {
                return Err(UnrollError::InvalidRepeatCount {
                    measure_index: idx,
                    repeat_count,
                });
            }
            let (start_measure, depth) = match stack.pop() {
                Some(entry) => entry,
                None => {
                    if config.allow_implicit_start_repeat {
                        let implicit_start = match last_closed_end {
                            Some(prev_end) if prev_end + 1 <= idx => prev_end + 1,
                            _ => 0,
                        };
                        diagnostics.push(UnrollDiagnostic {
                            severity: DiagnosticSeverity::Warning,
                            measure_index: Some(idx),
                            message: format!(
                                "第 {} 小节的反复结束线缺少显式反复起始线，已自动回锚至第 {} 小节",
                                idx + 1,
                                implicit_start + 1
                            ),
                        });
                        (implicit_start, 0)
                    } else {
                        return Err(UnrollError::UnmatchedRepeatEnd { measure_index: idx });
                    }
                }
            };

            let span_id = spans.len();
            spans.push(RepeatSpan {
                span_id,
                start_measure,
                end_measure: idx,
                total_passes: repeat_count,
                depth,
                parent_span_id: None,
                volta_ids: Vec::new(),
            });
            last_closed_end = Some(idx);
        }
    }

    if let Some((unclosed_start, _)) = stack.pop() {
        if config.strict_nesting_validation {
            return Err(UnrollError::UnclosedRepeatStart {
                measure_index: unclosed_start,
            });
        }
        diagnostics.push(UnrollDiagnostic {
            severity: DiagnosticSeverity::Warning,
            measure_index: Some(unclosed_start),
            message: format!(
                "第 {} 小节存在未闭合的反复起始小节线，非严格模式下已忽略",
                unclosed_start + 1
            ),
        });
    }

    spans.sort_by_key(|s| (s.start_measure, std::cmp::Reverse(s.end_measure)));
    for (new_id, span) in spans.iter_mut().enumerate() {
        span.span_id = new_id;
    }

    let span_count = spans.len();
    for i in 0..span_count {
        let mut parent: Option<usize> = None;
        let child_start = spans[i].start_measure;
        let child_end = spans[i].end_measure;
        for j in 0..span_count {
            if i == j {
                continue;
            }
            let cand_start = spans[j].start_measure;
            let cand_end = spans[j].end_measure;
            if cand_start <= child_start
                && cand_end >= child_end
                && (cand_start < child_start || cand_end > child_end)
            {
                match parent {
                    None => parent = Some(j),
                    Some(prev_p) => {
                        let prev_len = spans[prev_p].end_measure - spans[prev_p].start_measure;
                        let cand_len = cand_end - cand_start;
                        if cand_len < prev_len {
                            parent = Some(j);
                        }
                    }
                }
            }
        }
        spans[i].parent_span_id = parent;
    }

    for i in 0..span_count {
        let mut depth = 0usize;
        let mut cursor = spans[i].parent_span_id;
        while let Some(p) = cursor {
            depth += 1;
            cursor = spans[p].parent_span_id;
        }
        spans[i].depth = depth;
    }

    let measure_count = spec.measures.len();
    let mut seen_volta_ids = BTreeSet::new();
    let mut volta_occupancy: BTreeMap<(usize, u32), u32> = BTreeMap::new();

    for volta in &spec.voltas {
        if !seen_volta_ids.insert(volta.id) {
            return Err(UnrollError::DuplicateVoltaId { volta_id: volta.id });
        }
        if volta.start_measure > volta.end_measure || volta.end_measure >= measure_count {
            return Err(UnrollError::InvalidVoltaRange {
                volta_id: volta.id,
                start_measure: volta.start_measure,
                end_measure: volta.end_measure,
                measure_count,
            });
        }
        if volta.passes.is_empty() {
            return Err(UnrollError::EmptyVoltaPasses { volta_id: volta.id });
        }
        for &pass_num in &volta.passes {
            if pass_num == 0 {
                return Err(UnrollError::InvalidVoltaPassNumber {
                    volta_id: volta.id,
                    pass_number: pass_num,
                });
            }
            for m in volta.start_measure..=volta.end_measure {
                if let Some(&prev_id) = volta_occupancy.get(&(m, pass_num)) {
                    return Err(UnrollError::OverlappingVoltaPass {
                        volta_id_a: prev_id,
                        volta_id_b: volta.id,
                        pass_number: pass_num,
                        measure_index: m,
                    });
                }
                volta_occupancy.insert((m, pass_num), volta.id);
            }
        }

        if let Some(owner_idx) = find_owner_span_for_volta(&spans, volta) {
            spans[owner_idx].volta_ids.push(volta.id);
            if let Some(max_p) = volta.max_pass()
                && max_p > spans[owner_idx].total_passes
            {
                spans[owner_idx].total_passes = max_p;
            }
        }
    }

    Ok((spans, diagnostics))
}

fn find_owner_span_for_volta(spans: &[RepeatSpan], volta: &VoltaBracket) -> Option<usize> {
    let mut best_inside: Option<(usize, usize)> = None;
    for (idx, span) in spans.iter().enumerate() {
        if volta.start_measure >= span.start_measure && volta.end_measure <= span.end_measure {
            let width = span.end_measure - span.start_measure;
            match best_inside {
                None => best_inside = Some((idx, width)),
                Some((_, best_w)) if width < best_w => best_inside = Some((idx, width)),
                _ => {}
            }
        }
    }
    if let Some((idx, _)) = best_inside {
        return Some(idx);
    }

    let mut best_adjacent: Option<(usize, usize)> = None;
    for (idx, span) in spans.iter().enumerate() {
        if volta.start_measure > span.end_measure {
            let gap = volta.start_measure - span.end_measure;
            match best_adjacent {
                None => best_adjacent = Some((idx, gap)),
                Some((_, best_gap)) if gap < best_gap => best_adjacent = Some((idx, gap)),
                _ => {}
            }
        }
    }
    best_adjacent.map(|(idx, _)| idx)
}

fn parse_navigation(spec: &ScoreRepeatSpec) -> Result<ParsedNavigation, UnrollError> {
    let mut segno_positions: BTreeMap<String, usize> = BTreeMap::new();
    let mut coda_positions: BTreeMap<String, usize> = BTreeMap::new();
    let mut fine_measures: BTreeSet<usize> = BTreeSet::new();

    for measure in &spec.measures {
        for marker in &measure.markers {
            match marker {
                NavigationMarker::Segno { label } => {
                    if let Some(&first_m) = segno_positions.get(label) {
                        return Err(UnrollError::DuplicateSegnoLabel {
                            label: label.clone(),
                            first_measure: first_m,
                            second_measure: measure.measure_index,
                        });
                    }
                    segno_positions.insert(label.clone(), measure.measure_index);
                }
                NavigationMarker::Coda { label } => {
                    if let Some(&first_m) = coda_positions.get(label) {
                        return Err(UnrollError::DuplicateCodaLabel {
                            label: label.clone(),
                            first_measure: first_m,
                            second_measure: measure.measure_index,
                        });
                    }
                    coda_positions.insert(label.clone(), measure.measure_index);
                }
                NavigationMarker::Fine => {
                    fine_measures.insert(measure.measure_index);
                }
                NavigationMarker::ToCoda { .. } => {}
            }
        }
    }

    for measure in &spec.measures {
        for marker in &measure.markers {
            if let NavigationMarker::ToCoda {
                target_coda_label, ..
            } = marker
                && !coda_positions.contains_key(target_coda_label)
            {
                return Err(UnrollError::MissingCodaTarget {
                    from_measure: measure.measure_index,
                    label: target_coda_label.clone(),
                });
            }
        }
        if let Some(directive) = &measure.jump_directive {
            match directive {
                JumpDirective::DaCapo => {}
                JumpDirective::DaCapoAlFine => {
                    if fine_measures.is_empty() {
                        return Err(UnrollError::MissingFineMarker {
                            from_measure: measure.measure_index,
                        });
                    }
                }
                JumpDirective::DaCapoAlCoda { target_coda_label } => {
                    if !coda_positions.contains_key(target_coda_label) {
                        return Err(UnrollError::MissingCodaTarget {
                            from_measure: measure.measure_index,
                            label: target_coda_label.clone(),
                        });
                    }
                }
                JumpDirective::DalSegno { target_segno_label } => {
                    if !segno_positions.contains_key(target_segno_label) {
                        return Err(UnrollError::MissingSegnoTarget {
                            from_measure: measure.measure_index,
                            label: target_segno_label.clone(),
                        });
                    }
                }
                JumpDirective::DalSegnoAlFine { target_segno_label } => {
                    if !segno_positions.contains_key(target_segno_label) {
                        return Err(UnrollError::MissingSegnoTarget {
                            from_measure: measure.measure_index,
                            label: target_segno_label.clone(),
                        });
                    }
                    if fine_measures.is_empty() {
                        return Err(UnrollError::MissingFineMarker {
                            from_measure: measure.measure_index,
                        });
                    }
                }
                JumpDirective::DalSegnoAlCoda {
                    target_segno_label,
                    target_coda_label,
                } => {
                    if !segno_positions.contains_key(target_segno_label) {
                        return Err(UnrollError::MissingSegnoTarget {
                            from_measure: measure.measure_index,
                            label: target_segno_label.clone(),
                        });
                    }
                    if !coda_positions.contains_key(target_coda_label) {
                        return Err(UnrollError::MissingCodaTarget {
                            from_measure: measure.measure_index,
                            label: target_coda_label.clone(),
                        });
                    }
                }
            }
        }
    }

    Ok(ParsedNavigation {
        segno_positions,
        coda_positions,
        fine_measures,
    })
}

fn find_innermost_span(spans: &[RepeatSpan], measure_index: usize) -> Option<&RepeatSpan> {
    let mut best: Option<&RepeatSpan> = None;
    for span in spans {
        if measure_index >= span.start_measure && measure_index <= span.end_measure {
            match best {
                None => best = Some(span),
                Some(prev) => {
                    if span.depth > prev.depth
                        || (span.depth == prev.depth
                            && (span.end_measure - span.start_measure)
                                < (prev.end_measure - prev.start_measure))
                    {
                        best = Some(span);
                    }
                }
            }
        }
    }
    best
}

fn find_span_ending_at(spans: &[RepeatSpan], measure_index: usize) -> Vec<&RepeatSpan> {
    let mut matching: Vec<&RepeatSpan> = spans
        .iter()
        .filter(|s| s.end_measure == measure_index)
        .collect();
    matching.sort_by_key(|s| std::cmp::Reverse(s.depth));
    matching
}

fn reset_descendant_spans(
    spans: &[RepeatSpan],
    parent_span_id: usize,
    pass_map: &mut BTreeMap<usize, u32>,
) {
    for span in spans {
        let mut cursor = span.parent_span_id;
        while let Some(p) = cursor {
            if p == parent_span_id {
                pass_map.remove(&span.span_id);
                break;
            }
            cursor = spans[p].parent_span_id;
        }
    }
}

fn find_volta_at<'a>(
    voltas: &'a [VoltaBracket],
    measure_index: usize,
    active_pass: u32,
) -> Option<&'a VoltaBracket> {
    for volta in voltas {
        if volta.contains_measure(measure_index) && volta.passes.contains(&active_pass) {
            return Some(volta);
        }
    }
    None
}

fn find_blocking_volta<'a>(
    voltas: &'a [VoltaBracket],
    measure_index: usize,
    active_pass: u32,
) -> Option<&'a VoltaBracket> {
    let mut any_at_measure: Option<&VoltaBracket> = None;
    for volta in voltas {
        if volta.contains_measure(measure_index) {
            if volta.passes.contains(&active_pass) {
                return None;
            }
            if any_at_measure.is_none() {
                any_at_measure = Some(volta);
            }
        }
    }
    any_at_measure
}

fn find_owner_span_for_measure_volta<'a>(
    spans: &'a [RepeatSpan],
    volta: &VoltaBracket,
) -> Option<&'a RepeatSpan> {
    for span in spans {
        if span.volta_ids.contains(&volta.id) {
            return Some(span);
        }
    }
    None
}

fn find_next_matching_volta<'a>(
    voltas: &'a [VoltaBracket],
    owner_span: Option<&RepeatSpan>,
    after_measure: usize,
    active_pass: u32,
) -> Option<&'a VoltaBracket> {
    let mut candidates: Vec<&VoltaBracket> = voltas
        .iter()
        .filter(|v| {
            let same_owner = match owner_span {
                Some(span) => span.volta_ids.contains(&v.id),
                None => true,
            };
            same_owner && v.start_measure > after_measure && v.passes.contains(&active_pass)
        })
        .collect();
    candidates.sort_by_key(|v| v.start_measure);
    candidates.into_iter().next()
}

pub fn unroll_score_repeats(
    spec: &ScoreRepeatSpec,
    config: &UnrollConfig,
) -> Result<UnrolledTimeline, UnrollError> {
    if config.max_unrolled_measures == 0 || config.max_jump_transitions == 0 {
        return Err(UnrollError::InvalidMaxLimits {
            max_unrolled_measures: config.max_unrolled_measures,
            max_jump_transitions: config.max_jump_transitions,
        });
    }

    let (spans, mut diagnostics) = parse_repeat_spans(spec, config)?;
    let navigation = parse_navigation(spec)?;
    let measure_count = spec.measures.len();

    let mut events: Vec<UnrolledMeasureEvent> = Vec::new();
    let mut source_to_playback_indices: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut pass_map: BTreeMap<usize, u32> = BTreeMap::new();
    let mut visited_signatures: BTreeSet<StateSignature> = BTreeSet::new();
    let mut executed_jumps: BTreeSet<usize> = BTreeSet::new();

    let mut current_measure: usize = 0;
    let mut current_tick: u64 = 0;
    let mut jump_transitions: usize = 0;
    let mut dc_ds_active = false;
    let mut stop_at_fine = false;
    let mut pending_coda: Option<String> = None;
    let mut in_coda = false;
    let mut next_reason = TransitionReason::Start;

    while current_measure < measure_count {
        if events.len() >= config.max_unrolled_measures {
            return Err(UnrollError::MaxUnrolledMeasuresExceeded {
                limit: config.max_unrolled_measures,
            });
        }

        let effective_pass = resolve_effective_pass(
            &spans,
            &spec.voltas,
            current_measure,
            &pass_map,
            dc_ds_active,
            config.dc_ds_repeat_policy,
        );

        if let Some(blocking) = find_blocking_volta(&spec.voltas, current_measure, effective_pass) {
            let owner_span = find_owner_span_for_measure_volta(&spans, blocking);
            let target_volta = find_next_matching_volta(
                &spec.voltas,
                owner_span,
                blocking.end_measure,
                effective_pass,
            );
            let next_target = match target_volta {
                Some(tv) => tv.start_measure,
                None => blocking.end_measure + 1,
            };
            jump_transitions += 1;
            if jump_transitions > config.max_jump_transitions {
                return Err(UnrollError::MaxJumpTransitionsExceeded {
                    limit: config.max_jump_transitions,
                });
            }
            next_reason = TransitionReason::VoltaSkip {
                from_measure: current_measure,
                skipped_volta_id: blocking.id,
                target_volta_id: target_volta.map(|tv| tv.id),
            };
            current_measure = next_target;
            continue;
        }

        let pass_snapshot: Vec<(usize, u32)> = pass_map.iter().map(|(&k, &v)| (k, v)).collect();
        let sig = StateSignature {
            measure_index: current_measure,
            dc_ds_active,
            stop_at_fine,
            pending_coda: pending_coda.clone(),
            in_coda,
            pass_snapshot,
        };
        if !visited_signatures.insert(sig) {
            return Err(UnrollError::InfiniteLoopDetected {
                measure_index: current_measure,
                transition_count: jump_transitions,
            });
        }

        let measure = &spec.measures[current_measure];
        let active_volta = find_volta_at(&spec.voltas, current_measure, effective_pass);
        let end_tick = match current_tick.checked_add(measure.duration_ticks) {
            Some(v) => v,
            None => {
                return Err(UnrollError::TickOverflow {
                    measure_index: current_measure,
                });
            }
        };

        let playback_index = events.len();
        events.push(UnrolledMeasureEvent {
            playback_index,
            source_measure: current_measure,
            start_tick: current_tick,
            end_tick,
            duration_ticks: measure.duration_ticks,
            pass_number: effective_pass,
            active_volta_id: active_volta.map(|v| v.id),
            in_dc_ds_tail: dc_ds_active,
            in_coda,
            transition_reason: next_reason.clone(),
        });
        source_to_playback_indices
            .entry(current_measure)
            .or_default()
            .push(playback_index);
        current_tick = end_tick;

        if stop_at_fine && navigation.fine_measures.contains(&current_measure) {
            diagnostics.push(UnrollDiagnostic {
                severity: DiagnosticSeverity::Info,
                measure_index: Some(current_measure),
                message: format!(
                    "已在第 {} 小节触发 Fine 结束记号，播放展开正常终止",
                    current_measure + 1
                ),
            });
            break;
        }

        if let Some(coda_label) = check_to_coda_trigger(measure, dc_ds_active, &pending_coda)
            && let Some(&coda_start) = navigation.coda_positions.get(&coda_label)
        {
            jump_transitions += 1;
            if jump_transitions > config.max_jump_transitions {
                return Err(UnrollError::MaxJumpTransitionsExceeded {
                    limit: config.max_jump_transitions,
                });
            }
            pending_coda = None;
            in_coda = true;
            next_reason = TransitionReason::ToCodaJump {
                from_measure: current_measure,
                coda_label,
            };
            current_measure = coda_start;
            continue;
        }

        let repeats_enabled =
            !dc_ds_active || config.dc_ds_repeat_policy == JumpRepeatPolicy::PlayInnerRepeats;

        let mut jumped_by_repeat = false;
        if repeats_enabled {
            let ending_spans = find_span_ending_at(&spans, current_measure);
            for span in ending_spans {
                let current_pass = match pass_map.get(&span.span_id) {
                    Some(&p) => p,
                    None => 1,
                };
                if current_pass < span.total_passes {
                    let next_pass = current_pass + 1;
                    pass_map.insert(span.span_id, next_pass);
                    reset_descendant_spans(&spans, span.span_id, &mut pass_map);
                    jump_transitions += 1;
                    if jump_transitions > config.max_jump_transitions {
                        return Err(UnrollError::MaxJumpTransitionsExceeded {
                            limit: config.max_jump_transitions,
                        });
                    }
                    next_reason = TransitionReason::RepeatBack {
                        from_measure: current_measure,
                        span_id: span.span_id,
                        next_pass,
                    };
                    current_measure = span.start_measure;
                    jumped_by_repeat = true;
                    break;
                }
            }
        }
        if jumped_by_repeat {
            continue;
        }

        if let Some(directive) = &measure.jump_directive {
            if !executed_jumps.contains(&current_measure) {
                executed_jumps.insert(current_measure);
                jump_transitions += 1;
                if jump_transitions > config.max_jump_transitions {
                    return Err(UnrollError::MaxJumpTransitionsExceeded {
                        limit: config.max_jump_transitions,
                    });
                }

                if config.dc_ds_repeat_policy == JumpRepeatPolicy::PlayInnerRepeats {
                    pass_map.clear();
                }

                match directive {
                    JumpDirective::DaCapo => {
                        dc_ds_active = true;
                        stop_at_fine = false;
                        pending_coda = None;
                        next_reason = TransitionReason::DaCapoJump {
                            from_measure: current_measure,
                        };
                        current_measure = 0;
                        continue;
                    }
                    JumpDirective::DaCapoAlFine => {
                        dc_ds_active = true;
                        stop_at_fine = true;
                        pending_coda = None;
                        next_reason = TransitionReason::DaCapoJump {
                            from_measure: current_measure,
                        };
                        current_measure = 0;
                        continue;
                    }
                    JumpDirective::DaCapoAlCoda { target_coda_label } => {
                        dc_ds_active = true;
                        stop_at_fine = false;
                        pending_coda = Some(target_coda_label.clone());
                        next_reason = TransitionReason::DaCapoJump {
                            from_measure: current_measure,
                        };
                        current_measure = 0;
                        continue;
                    }
                    JumpDirective::DalSegno { target_segno_label } => {
                        if let Some(&segno_m) = navigation.segno_positions.get(target_segno_label) {
                            dc_ds_active = true;
                            stop_at_fine = false;
                            pending_coda = None;
                            next_reason = TransitionReason::DalSegnoJump {
                                from_measure: current_measure,
                                segno_label: target_segno_label.clone(),
                            };
                            current_measure = segno_m;
                            continue;
                        }
                    }
                    JumpDirective::DalSegnoAlFine { target_segno_label } => {
                        if let Some(&segno_m) = navigation.segno_positions.get(target_segno_label) {
                            dc_ds_active = true;
                            stop_at_fine = true;
                            pending_coda = None;
                            next_reason = TransitionReason::DalSegnoJump {
                                from_measure: current_measure,
                                segno_label: target_segno_label.clone(),
                            };
                            current_measure = segno_m;
                            continue;
                        }
                    }
                    JumpDirective::DalSegnoAlCoda {
                        target_segno_label,
                        target_coda_label,
                    } => {
                        if let Some(&segno_m) = navigation.segno_positions.get(target_segno_label) {
                            dc_ds_active = true;
                            stop_at_fine = false;
                            pending_coda = Some(target_coda_label.clone());
                            next_reason = TransitionReason::DalSegnoJump {
                                from_measure: current_measure,
                                segno_label: target_segno_label.clone(),
                            };
                            current_measure = segno_m;
                            continue;
                        }
                    }
                }
            } else {
                diagnostics.push(UnrollDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    measure_index: Some(current_measure),
                    message: format!(
                        "第 {} 小节的 D.C./D.S. 跳转指令已执行过一次，再次经过时自动忽略以防死循环",
                        current_measure + 1
                    ),
                });
            }
        }

        next_reason = TransitionReason::Sequential;
        current_measure += 1;
    }

    let total_measures = events.len();
    Ok(UnrolledTimeline {
        events,
        total_ticks: current_tick,
        total_measures,
        repeat_spans: spans,
        diagnostics,
        source_to_playback_indices,
    })
}

fn resolve_effective_pass(
    spans: &[RepeatSpan],
    voltas: &[VoltaBracket],
    measure_index: usize,
    pass_map: &BTreeMap<usize, u32>,
    dc_ds_active: bool,
    policy: JumpRepeatPolicy,
) -> u32 {
    for volta in voltas {
        if volta.contains_measure(measure_index)
            && let Some(owner) = find_owner_span_for_measure_volta(spans, volta)
        {
            if dc_ds_active && policy == JumpRepeatPolicy::SkipInnerRepeats {
                return owner.total_passes;
            }
            return match pass_map.get(&owner.span_id) {
                Some(&p) => p,
                None => 1,
            };
        }
    }

    if let Some(span) = find_innermost_span(spans, measure_index) {
        if dc_ds_active && policy == JumpRepeatPolicy::SkipInnerRepeats {
            return span.total_passes;
        }
        return match pass_map.get(&span.span_id) {
            Some(&p) => p,
            None => 1,
        };
    }

    1
}

fn check_to_coda_trigger(
    measure: &MeasureSpec,
    dc_ds_active: bool,
    pending_coda: &Option<String>,
) -> Option<String> {
    for marker in &measure.markers {
        if let NavigationMarker::ToCoda {
            target_coda_label,
            trigger_after_jump_only,
        } = marker
        {
            if let Some(pending_label) = pending_coda
                && pending_label == target_coda_label
            {
                return Some(target_coda_label.clone());
            }
            if !trigger_after_jump_only && (!dc_ds_active || pending_coda.is_none()) {
                return Some(target_coda_label.clone());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests;
