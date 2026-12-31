use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_EXPANDED_STEPS: usize = 4096;
const DEFAULT_MAX_REPEAT_DEPTH: usize = 8;

pub fn default_max_expanded_steps() -> usize {
    DEFAULT_MAX_EXPANDED_STEPS
}

pub fn default_max_repeat_depth() -> usize {
    DEFAULT_MAX_REPEAT_DEPTH
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavError {
    EmptyMeasureList,
    DuplicateMeasureIndex {
        measure: u32,
    },
    ZeroMaxSteps,
    StepLimitExceeded {
        max_steps: usize,
    },
    InvalidBarlineTicks {
        measure: u32,
        ticks: u64,
    },
    InvalidRepeatCount {
        measure: u32,
        count: u8,
    },
    InvalidVoltaRange {
        start: u32,
        end: u32,
    },
    EmptyVoltaPasses {
        start: u32,
        end: u32,
    },
    InvalidVoltaPass {
        start: u32,
        end: u32,
        pass: u8,
    },
    VoltaMeasureOutOfBounds {
        measure: u32,
    },
    OverlappingVoltaBrackets {
        measure: u32,
        pass: u8,
    },
    DuplicateAnchor {
        anchor: AnchorKind,
    },
    MissingAnchor {
        anchor: AnchorKind,
        from_measure: u32,
    },
    MissingToCodaMarker {
        from_measure: u32,
    },
    NestedRepeatOverflow {
        measure: u32,
        max_depth: usize,
    },
    InfiniteLoopDetected {
        measure: u32,
    },
    NonMonotonicTicks {
        expanded_index: usize,
        expected: u64,
        actual: u64,
    },
}

impl NavError {
    fn anchor_label(anchor: AnchorKind) -> &'static str {
        match anchor {
            AnchorKind::Segno => "记号（Segno）",
            AnchorKind::Coda => "尾声（Coda）",
            AnchorKind::Fine => "终结（Fine）",
        }
    }
}

impl fmt::Display for NavError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMeasureList => write!(f, "小节列表不能为空"),
            Self::DuplicateMeasureIndex { measure } => {
                write!(f, "存在重复的小节编号：第 {} 小节", measure)
            }
            Self::ZeroMaxSteps => write!(f, "最大展开步数必须大于 0"),
            Self::StepLimitExceeded { max_steps } => {
                write!(f, "回放展开步数超出上限（{} 步）", max_steps)
            }
            Self::InvalidBarlineTicks { measure, ticks } => {
                write!(f, "第 {} 小节时值无效：{} ticks", measure, ticks)
            }
            Self::InvalidRepeatCount { measure, count } => {
                write!(f, "第 {} 小节反复次数无效：{}（至少为 2）", measure, count)
            }
            Self::InvalidVoltaRange { start, end } => {
                write!(f, "房子区间无效：起始 {} 大于结束 {}", start, end)
            }
            Self::EmptyVoltaPasses { start, end } => {
                write!(f, "房子区间 [{}, {}] 未指定任何遍次", start, end)
            }
            Self::InvalidVoltaPass { start, end, pass } => {
                write!(
                    f,
                    "房子区间 [{}, {}] 包含无效遍次：{}（至少为 1）",
                    start, end, pass
                )
            }
            Self::VoltaMeasureOutOfBounds { measure } => {
                write!(f, "房子引用的小节不存在：第 {} 小节", measure)
            }
            Self::OverlappingVoltaBrackets { measure, pass } => {
                write!(f, "第 {} 小节的第 {} 遍存在重叠房子定义", measure, pass)
            }
            Self::DuplicateAnchor { anchor } => {
                write!(f, "导航锚点重复定义：{}", Self::anchor_label(*anchor))
            }
            Self::MissingAnchor {
                anchor,
                from_measure,
            } => {
                write!(
                    f,
                    "第 {} 小节跳转缺少目标锚点：{}",
                    from_measure,
                    Self::anchor_label(*anchor)
                )
            }
            Self::MissingToCodaMarker { from_measure } => {
                write!(
                    f,
                    "第 {} 小节包含 al Coda 跳转但乐谱中缺少 To Coda 标记",
                    from_measure
                )
            }
            Self::NestedRepeatOverflow { measure, max_depth } => {
                write!(
                    f,
                    "第 {} 小节嵌套反复深度超出上限（{} 层）",
                    measure, max_depth
                )
            }
            Self::InfiniteLoopDetected { measure } => {
                write!(f, "第 {} 小节检测到死循环跳转", measure)
            }
            Self::NonMonotonicTicks {
                expanded_index,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "展开步骤 {} 的起始 tick 不连续：期望 {}，实际 {}",
                    expanded_index, expected, actual
                )
            }
        }
    }
}

impl Error for NavError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnchorKind {
    Segno,
    Coda,
    Fine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpKind {
    DaCapo,
    DaCapoAlFine,
    DaCapoAlCoda,
    DalSegno,
    DalSegnoAlFine,
    DalSegnoAlCoda,
    ToCoda,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatBarline {
    None,
    Start,
    End { times: u8 },
    StartAndEnd { end_times: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaBracket {
    pub start_measure: u32,
    pub end_measure: u32,
    pub passes: BTreeSet<u8>,
}

impl VoltaBracket {
    pub fn new(start_measure: u32, end_measure: u32, passes: BTreeSet<u8>) -> Self {
        Self {
            start_measure,
            end_measure,
            passes,
        }
    }

    pub fn max_pass(&self) -> u8 {
        self.passes.iter().next_back().copied().unwrap_or(0)
    }

    pub fn contains_measure(&self, measure: u32) -> bool {
        measure >= self.start_measure && measure <= self.end_measure
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatPolicy {
    SkipRepeatsOnJump,
    PlayRepeatsOnJump,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureNavSpec {
    pub measure_index: u32,
    pub duration_ticks: u64,
    pub repeat_barline: RepeatBarline,
    pub anchors: BTreeSet<AnchorKind>,
    pub jump: Option<JumpKind>,
}

impl MeasureNavSpec {
    pub fn simple(measure_index: u32, duration_ticks: u64) -> Self {
        Self {
            measure_index,
            duration_ticks,
            repeat_barline: RepeatBarline::None,
            anchors: BTreeSet::new(),
            jump: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavScoreInput {
    pub measures: Vec<MeasureNavSpec>,
    pub voltas: Vec<VoltaBracket>,
    pub repeat_policy: RepeatPolicy,
    pub max_expanded_steps: usize,
    pub max_repeat_depth: usize,
}

impl NavScoreInput {
    pub fn new(measures: Vec<MeasureNavSpec>) -> Self {
        Self {
            measures,
            voltas: Vec::new(),
            repeat_policy: RepeatPolicy::SkipRepeatsOnJump,
            max_expanded_steps: DEFAULT_MAX_EXPANDED_STEPS,
            max_repeat_depth: DEFAULT_MAX_REPEAT_DEPTH,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpEventKind {
    RepeatBack,
    VoltaSkip,
    DaCapo,
    DalSegno,
    ToCoda,
    FineStop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpEvent {
    pub from_expanded_index: usize,
    pub from_measure: u32,
    pub to_measure: u32,
    pub kind: JumpEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedStep {
    pub expanded_index: usize,
    pub source_measure: u32,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub visit_number: u32,
    pub active_pass: u8,
    pub after_jump: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedPlaybackMap {
    pub steps: Vec<ExpandedStep>,
    pub jump_events: Vec<JumpEvent>,
    pub total_ticks: u64,
    pub total_measures_played: usize,
    pub did_stop_at_fine: bool,
    pub source_to_expanded: BTreeMap<u32, Vec<usize>>,
}

impl ExpandedPlaybackMap {
    pub fn step_at_tick(&self, tick: u64) -> Option<&ExpandedStep> {
        let idx = self.steps.partition_point(|s| s.start_tick <= tick);
        if idx == 0 {
            return None;
        }
        let candidate = self.steps.get(idx - 1)?;
        let end_tick = candidate
            .start_tick
            .saturating_add(candidate.duration_ticks);
        if tick < end_tick {
            Some(candidate)
        } else {
            None
        }
    }

    pub fn expanded_indices_for_source(&self, source_measure: u32) -> &[usize] {
        self.source_to_expanded
            .get(&source_measure)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn ticks_for_visit(&self, source_measure: u32, visit_number: u32) -> Option<(u64, u64)> {
        if visit_number == 0 {
            return None;
        }
        let indices = self.source_to_expanded.get(&source_measure)?;
        let target_idx = indices.get((visit_number - 1) as usize)?;
        let step = self.steps.get(*target_idx)?;
        Some((step.start_tick, step.duration_ticks))
    }

    pub fn has_jumps(&self) -> bool {
        !self.jump_events.is_empty()
    }

    pub fn validate_monotonic_ticks(&self) -> Result<(), NavError> {
        let mut expected = 0u64;
        for step in &self.steps {
            if step.start_tick != expected {
                return Err(NavError::NonMonotonicTicks {
                    expanded_index: step.expanded_index,
                    expected,
                    actual: step.start_tick,
                });
            }
            expected = expected.saturating_add(step.duration_ticks);
        }
        Ok(())
    }
}

struct PreparedScore<'a> {
    ordered: Vec<&'a MeasureNavSpec>,
    pos_by_measure: BTreeMap<u32, usize>,
    anchor_pos: BTreeMap<AnchorKind, usize>,
    volta_indices_by_pos: BTreeMap<usize, Vec<usize>>,
    end_pos_for_volta: BTreeMap<usize, Option<usize>>,
    max_pass_for_volta: BTreeMap<usize, u8>,
}

fn prepare_score(input: &NavScoreInput) -> Result<PreparedScore<'_>, NavError> {
    if input.measures.is_empty() {
        return Err(NavError::EmptyMeasureList);
    }
    if input.max_expanded_steps == 0 {
        return Err(NavError::ZeroMaxSteps);
    }

    let mut by_index: BTreeMap<u32, &MeasureNavSpec> = BTreeMap::new();
    for m in &input.measures {
        if m.duration_ticks == 0 {
            return Err(NavError::InvalidBarlineTicks {
                measure: m.measure_index,
                ticks: m.duration_ticks,
            });
        }
        match m.repeat_barline {
            RepeatBarline::End { times } if times < 2 => {
                return Err(NavError::InvalidRepeatCount {
                    measure: m.measure_index,
                    count: times,
                });
            }
            RepeatBarline::StartAndEnd { end_times } if end_times < 2 => {
                return Err(NavError::InvalidRepeatCount {
                    measure: m.measure_index,
                    count: end_times,
                });
            }
            _ => {}
        }
        if by_index.insert(m.measure_index, m).is_some() {
            return Err(NavError::DuplicateMeasureIndex {
                measure: m.measure_index,
            });
        }
    }

    let ordered: Vec<&MeasureNavSpec> = by_index.values().copied().collect();
    let mut pos_by_measure: BTreeMap<u32, usize> = BTreeMap::new();
    let mut anchor_pos: BTreeMap<AnchorKind, usize> = BTreeMap::new();
    let mut has_to_coda = false;

    for (pos, m) in ordered.iter().enumerate() {
        pos_by_measure.insert(m.measure_index, pos);
        for anchor in &m.anchors {
            if anchor_pos.insert(*anchor, pos).is_some() {
                return Err(NavError::DuplicateAnchor { anchor: *anchor });
            }
        }
        if m.jump == Some(JumpKind::ToCoda) {
            has_to_coda = true;
        }
    }

    for m in &ordered {
        if let Some(jump) = m.jump {
            match jump {
                JumpKind::DaCapo => {}
                JumpKind::DaCapoAlFine => {
                    if !anchor_pos.contains_key(&AnchorKind::Fine) {
                        return Err(NavError::MissingAnchor {
                            anchor: AnchorKind::Fine,
                            from_measure: m.measure_index,
                        });
                    }
                }
                JumpKind::DaCapoAlCoda => {
                    if !anchor_pos.contains_key(&AnchorKind::Coda) {
                        return Err(NavError::MissingAnchor {
                            anchor: AnchorKind::Coda,
                            from_measure: m.measure_index,
                        });
                    }
                    if !has_to_coda {
                        return Err(NavError::MissingToCodaMarker {
                            from_measure: m.measure_index,
                        });
                    }
                }
                JumpKind::DalSegno => {
                    if !anchor_pos.contains_key(&AnchorKind::Segno) {
                        return Err(NavError::MissingAnchor {
                            anchor: AnchorKind::Segno,
                            from_measure: m.measure_index,
                        });
                    }
                }
                JumpKind::DalSegnoAlFine => {
                    if !anchor_pos.contains_key(&AnchorKind::Segno) {
                        return Err(NavError::MissingAnchor {
                            anchor: AnchorKind::Segno,
                            from_measure: m.measure_index,
                        });
                    }
                    if !anchor_pos.contains_key(&AnchorKind::Fine) {
                        return Err(NavError::MissingAnchor {
                            anchor: AnchorKind::Fine,
                            from_measure: m.measure_index,
                        });
                    }
                }
                JumpKind::DalSegnoAlCoda => {
                    if !anchor_pos.contains_key(&AnchorKind::Segno) {
                        return Err(NavError::MissingAnchor {
                            anchor: AnchorKind::Segno,
                            from_measure: m.measure_index,
                        });
                    }
                    if !anchor_pos.contains_key(&AnchorKind::Coda) {
                        return Err(NavError::MissingAnchor {
                            anchor: AnchorKind::Coda,
                            from_measure: m.measure_index,
                        });
                    }
                    if !has_to_coda {
                        return Err(NavError::MissingToCodaMarker {
                            from_measure: m.measure_index,
                        });
                    }
                }
                JumpKind::ToCoda => {
                    if !anchor_pos.contains_key(&AnchorKind::Coda) {
                        return Err(NavError::MissingAnchor {
                            anchor: AnchorKind::Coda,
                            from_measure: m.measure_index,
                        });
                    }
                }
            }
        }
    }

    let mut seen_measure_pass: BTreeSet<(u32, u8)> = BTreeSet::new();
    let mut volta_indices_by_pos: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut end_pos_for_volta: BTreeMap<usize, Option<usize>> = BTreeMap::new();
    let mut max_pass_for_volta: BTreeMap<usize, u8> = BTreeMap::new();

    for (v_idx, volta) in input.voltas.iter().enumerate() {
        if volta.start_measure > volta.end_measure {
            return Err(NavError::InvalidVoltaRange {
                start: volta.start_measure,
                end: volta.end_measure,
            });
        }
        if volta.passes.is_empty() {
            return Err(NavError::EmptyVoltaPasses {
                start: volta.start_measure,
                end: volta.end_measure,
            });
        }
        for pass in &volta.passes {
            if *pass == 0 {
                return Err(NavError::InvalidVoltaPass {
                    start: volta.start_measure,
                    end: volta.end_measure,
                    pass: *pass,
                });
            }
        }
        let start_pos = pos_by_measure.get(&volta.start_measure).copied().ok_or(
            NavError::VoltaMeasureOutOfBounds {
                measure: volta.start_measure,
            },
        )?;
        let end_pos = pos_by_measure.get(&volta.end_measure).copied().ok_or(
            NavError::VoltaMeasureOutOfBounds {
                measure: volta.end_measure,
            },
        )?;
        for pos in start_pos..=end_pos {
            let measure = ordered[pos].measure_index;
            for pass in &volta.passes {
                if !seen_measure_pass.insert((measure, *pass)) {
                    return Err(NavError::OverlappingVoltaBrackets {
                        measure,
                        pass: *pass,
                    });
                }
            }
            volta_indices_by_pos.entry(pos).or_default().push(v_idx);
        }

        let mut associated_end: Option<usize> = None;
        for pos in start_pos..=end_pos {
            match ordered[pos].repeat_barline {
                RepeatBarline::End { .. } | RepeatBarline::StartAndEnd { .. } => {
                    associated_end = Some(pos);
                    break;
                }
                _ => {}
            }
        }
        if associated_end.is_none() {
            for pos in (0..start_pos).rev() {
                match ordered[pos].repeat_barline {
                    RepeatBarline::End { .. } | RepeatBarline::StartAndEnd { .. } => {
                        associated_end = Some(pos);
                        break;
                    }
                    _ => {}
                }
            }
        }
        end_pos_for_volta.insert(v_idx, associated_end);
        max_pass_for_volta.insert(v_idx, volta.max_pass());
    }

    Ok(PreparedScore {
        ordered,
        pos_by_measure,
        anchor_pos,
        volta_indices_by_pos,
        end_pos_for_volta,
        max_pass_for_volta,
    })
}

pub fn validate_nav_input(input: &NavScoreInput) -> Result<(), NavError> {
    let _ = prepare_score(input)?;
    Ok(())
}

fn find_group_max_pass(
    prepared: &PreparedScore<'_>,
    input: &NavScoreInput,
    target_pos: usize,
) -> u8 {
    let Some(v_list) = prepared.volta_indices_by_pos.get(&target_pos) else {
        return 1;
    };
    let mut best = 1u8;
    for v_idx in v_list {
        let p = prepared.max_pass_for_volta.get(v_idx).copied().unwrap_or(1);
        if p > best {
            best = p;
        }
    }
    let associated_end = v_list
        .iter()
        .find_map(|v_idx| prepared.end_pos_for_volta.get(v_idx).copied().flatten());
    if let Some(end_p) = associated_end {
        for (v_idx, v) in input.voltas.iter().enumerate() {
            if prepared.end_pos_for_volta.get(&v_idx).copied().flatten() == Some(end_p) {
                let p = v.max_pass();
                if p > best {
                    best = p;
                }
            }
        }
    }
    best
}

pub fn expand_playback_map(input: &NavScoreInput) -> Result<ExpandedPlaybackMap, NavError> {
    let prepared = prepare_score(input)?;
    let total_len = prepared.ordered.len();

    let mut steps: Vec<ExpandedStep> = Vec::new();
    let mut jump_events: Vec<JumpEvent> = Vec::new();
    let mut source_to_expanded: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut visit_counts: BTreeMap<u32, u32> = BTreeMap::new();
    let mut start_stack: Vec<usize> = Vec::new();
    let mut end_completed: BTreeMap<usize, u8> = BTreeMap::new();
    let mut executed_jumps: BTreeSet<u32> = BTreeSet::new();

    let mut pos: usize = 0;
    let mut current_tick: u64 = 0;
    let mut after_jump = false;
    let mut active_jump_mode: Option<JumpKind> = None;
    let mut did_stop_at_fine = false;
    let mut consecutive_skips: usize = 0;

    while pos < total_len {
        let measure_spec = prepared.ordered[pos];
        let measure_id = measure_spec.measure_index;

        let skip_repeats_now = after_jump && input.repeat_policy == RepeatPolicy::SkipRepeatsOnJump;

        if let Some(v_indices) = prepared.volta_indices_by_pos.get(&pos) {
            let mut matched = false;
            let mut skip_to_pos: Option<usize> = None;
            let max_group_pass = find_group_max_pass(&prepared, input, pos);

            for v_idx in v_indices {
                let volta = &input.voltas[*v_idx];
                let effective_pass = if skip_repeats_now {
                    max_group_pass
                } else if let Some(Some(end_p)) = prepared.end_pos_for_volta.get(v_idx) {
                    end_completed
                        .get(end_p)
                        .copied()
                        .unwrap_or(0)
                        .saturating_add(1)
                } else {
                    1
                };
                if volta.passes.contains(&effective_pass) {
                    matched = true;
                    break;
                }
                if let Some(v_end_pos) = prepared.pos_by_measure.get(&volta.end_measure).copied() {
                    let candidate = v_end_pos + 1;
                    skip_to_pos = match skip_to_pos {
                        Some(prev) => Some(prev.max(candidate)),
                        None => Some(candidate),
                    };
                }
            }

            if !matched {
                consecutive_skips += 1;
                if consecutive_skips > total_len.saturating_mul(2).max(8) {
                    return Err(NavError::InfiniteLoopDetected {
                        measure: measure_id,
                    });
                }
                let next_pos = skip_to_pos.unwrap_or(pos + 1);
                let to_measure = if next_pos < total_len {
                    prepared.ordered[next_pos].measure_index
                } else {
                    measure_id
                };
                let from_expanded_index = steps.len().saturating_sub(1);
                jump_events.push(JumpEvent {
                    from_expanded_index,
                    from_measure: measure_id,
                    to_measure,
                    kind: JumpEventKind::VoltaSkip,
                });
                pos = next_pos;
                continue;
            }
        }

        consecutive_skips = 0;

        if !skip_repeats_now
            && matches!(measure_spec.repeat_barline, RepeatBarline::Start)
            && start_stack.last().copied() != Some(pos)
        {
            if start_stack.len() >= input.max_repeat_depth {
                return Err(NavError::NestedRepeatOverflow {
                    measure: measure_id,
                    max_depth: input.max_repeat_depth,
                });
            }
            start_stack.push(pos);
        }

        if steps.len() >= input.max_expanded_steps {
            return Err(NavError::StepLimitExceeded {
                max_steps: input.max_expanded_steps,
            });
        }

        let active_pass = if let Some(v_indices) = prepared.volta_indices_by_pos.get(&pos) {
            if skip_repeats_now {
                find_group_max_pass(&prepared, input, pos)
            } else if let Some(Some(end_p)) = v_indices
                .iter()
                .find_map(|i| prepared.end_pos_for_volta.get(i))
            {
                end_completed
                    .get(end_p)
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(1)
            } else {
                1
            }
        } else {
            end_completed
                .get(&pos)
                .copied()
                .unwrap_or(0)
                .saturating_add(1)
        };

        let visit_number = {
            let entry = visit_counts.entry(measure_id).or_insert(0);
            *entry = entry.saturating_add(1);
            *entry
        };

        let expanded_index = steps.len();
        steps.push(ExpandedStep {
            expanded_index,
            source_measure: measure_id,
            start_tick: current_tick,
            duration_ticks: measure_spec.duration_ticks,
            visit_number,
            active_pass,
            after_jump,
        });
        source_to_expanded
            .entry(measure_id)
            .or_default()
            .push(expanded_index);
        current_tick = current_tick.saturating_add(measure_spec.duration_ticks);

        if after_jump
            && matches!(
                active_jump_mode,
                Some(JumpKind::DaCapoAlFine | JumpKind::DalSegnoAlFine)
            )
            && measure_spec.anchors.contains(&AnchorKind::Fine)
        {
            did_stop_at_fine = true;
            jump_events.push(JumpEvent {
                from_expanded_index: expanded_index,
                from_measure: measure_id,
                to_measure: measure_id,
                kind: JumpEventKind::FineStop,
            });
            break;
        }

        if after_jump
            && matches!(
                active_jump_mode,
                Some(JumpKind::DaCapoAlCoda | JumpKind::DalSegnoAlCoda)
            )
            && measure_spec.jump == Some(JumpKind::ToCoda)
            && let Some(coda_pos) = prepared.anchor_pos.get(&AnchorKind::Coda).copied()
        {
            let to_measure = prepared.ordered[coda_pos].measure_index;
            jump_events.push(JumpEvent {
                from_expanded_index: expanded_index,
                from_measure: measure_id,
                to_measure,
                kind: JumpEventKind::ToCoda,
            });
            active_jump_mode = None;
            pos = coda_pos;
            continue;
        }

        if let Some(jump) = measure_spec.jump
            && matches!(
                jump,
                JumpKind::DaCapo
                    | JumpKind::DaCapoAlFine
                    | JumpKind::DaCapoAlCoda
                    | JumpKind::DalSegno
                    | JumpKind::DalSegnoAlFine
                    | JumpKind::DalSegnoAlCoda
            )
            && !executed_jumps.contains(&measure_id)
        {
            let should_trigger_jump = match measure_spec.repeat_barline {
                RepeatBarline::End { times } | RepeatBarline::StartAndEnd { end_times: times }
                    if !skip_repeats_now =>
                {
                    let done = end_completed.get(&pos).copied().unwrap_or(0);
                    done.saturating_add(1) >= times
                }
                _ => true,
            };

            if should_trigger_jump {
                executed_jumps.insert(measure_id);
                let (target_pos, event_kind) = match jump {
                    JumpKind::DaCapo | JumpKind::DaCapoAlFine | JumpKind::DaCapoAlCoda => {
                        (0usize, JumpEventKind::DaCapo)
                    }
                    JumpKind::DalSegno | JumpKind::DalSegnoAlFine | JumpKind::DalSegnoAlCoda => {
                        let s_pos = prepared.anchor_pos.get(&AnchorKind::Segno).copied().ok_or(
                            NavError::MissingAnchor {
                                anchor: AnchorKind::Segno,
                                from_measure: measure_id,
                            },
                        )?;
                        (s_pos, JumpEventKind::DalSegno)
                    }
                    JumpKind::ToCoda => (pos + 1, JumpEventKind::ToCoda),
                };
                let to_measure = prepared.ordered[target_pos].measure_index;
                jump_events.push(JumpEvent {
                    from_expanded_index: expanded_index,
                    from_measure: measure_id,
                    to_measure,
                    kind: event_kind,
                });
                after_jump = true;
                active_jump_mode = Some(jump);
                if input.repeat_policy == RepeatPolicy::PlayRepeatsOnJump {
                    end_completed.clear();
                    start_stack.clear();
                }
                pos = target_pos;
                continue;
            }
        }

        let end_times_opt = match measure_spec.repeat_barline {
            RepeatBarline::End { times } => Some((times, false)),
            RepeatBarline::StartAndEnd { end_times } => Some((end_times, true)),
            _ => None,
        };

        if let Some((times, restarts_here)) = end_times_opt
            && !skip_repeats_now
        {
            let completed = end_completed.entry(pos).or_insert(0);
            let current_pass_done = completed.saturating_add(1);
            if current_pass_done < times {
                *completed = current_pass_done;
                let target_pos = start_stack.last().copied().unwrap_or(0);
                let to_measure = prepared.ordered[target_pos].measure_index;
                let inner_keys: Vec<usize> = end_completed
                    .range((target_pos + 1)..pos)
                    .map(|(k, _)| *k)
                    .collect();
                for k in inner_keys {
                    end_completed.remove(&k);
                }
                jump_events.push(JumpEvent {
                    from_expanded_index: expanded_index,
                    from_measure: measure_id,
                    to_measure,
                    kind: JumpEventKind::RepeatBack,
                });
                pos = target_pos;
                continue;
            }
            *completed = current_pass_done;
            if let Some(top) = start_stack.last().copied()
                && top <= pos
            {
                start_stack.pop();
            }
            if restarts_here {
                if start_stack.len() >= input.max_repeat_depth {
                    return Err(NavError::NestedRepeatOverflow {
                        measure: measure_id,
                        max_depth: input.max_repeat_depth,
                    });
                }
                start_stack.push(pos);
            }
        }

        pos += 1;
    }

    let total_measures_played = steps.len();
    Ok(ExpandedPlaybackMap {
        steps,
        jump_events,
        total_ticks: current_tick,
        total_measures_played,
        did_stop_at_fine,
        source_to_expanded,
    })
}

#[cfg(test)]
mod tests;
