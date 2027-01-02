use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarNumberingPolicy {
    pub start_bar_number: u32,
    pub exempt_anacrusis_from_numbering: bool,
    pub skip_volta_alternatives_in_display: bool,
    pub allow_coda_jump_without_rehearsal_mark: bool,
    pub max_repeat_iterations: u32,
    pub max_volta_endings: usize,
    pub max_bars: usize,
}

impl Default for BarNumberingPolicy {
    fn default() -> Self {
        Self {
            start_bar_number: 1,
            exempt_anacrusis_from_numbering: true,
            skip_volta_alternatives_in_display: false,
            allow_coda_jump_without_rehearsal_mark: false,
            max_repeat_iterations: 16,
            max_volta_endings: 8,
            max_bars: 4096,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BarKind {
    Normal,
    Anacrusis,
    VoltaEnding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RepeatDirection {
    None,
    Forward,
    Backward,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NavigationJumpKind {
    None,
    DaCapo,
    DaCapoAlFine,
    DaCapoAlCoda,
    DalSegno,
    DalSegnoAlFine,
    DalSegnoAlCoda,
    ToCoda,
    Fine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RehearsalMarkKind {
    Label,
    Segno,
    Coda,
    Fine,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RehearsalMark {
    pub id: String,
    pub kind: RehearsalMarkKind,
    pub bar_index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaBracket {
    pub id: String,
    pub ending_numbers: BTreeSet<u32>,
    pub start_bar_index: usize,
    pub end_bar_index: usize,
    pub is_closed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreBar {
    pub index: usize,
    pub display_number: u32,
    pub expected_ticks: u64,
    pub actual_ticks: u64,
    pub kind: BarKind,
    pub repeat: RepeatDirection,
    pub jump: NavigationJumpKind,
    pub target_mark_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreFlowSpec {
    pub bars: Vec<ScoreBar>,
    pub voltas: Vec<VoltaBracket>,
    pub rehearsal_marks: Vec<RehearsalMark>,
    pub policy: BarNumberingPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FlowViolationCode {
    InvalidPolicy,
    EmptyScore,
    TooManyBars,
    InvalidBarIndexSequence,
    InvalidBarTicks,
    MisplacedAnacrusis,
    InvalidAnacrusisDuration,
    AnacrusisNumberingMismatch,
    BarNumberDiscontinuity,
    InvalidVoltaRange,
    InvalidVoltaEndingNumber,
    OverlappingVoltaBracket,
    DuplicateVoltaEndingNumber,
    TooManyVoltaEndings,
    UnmatchedVoltaGroup,
    MissingRepeatBackward,
    DuplicateRehearsalMarkId,
    InvalidRehearsalMarkTarget,
    EmptyRehearsalMarkId,
    MissingSegnoMark,
    MissingCodaMark,
    MissingFineMark,
    InvalidJumpTarget,
    InfiniteJumpLoop,
    ExceedsMaxRepeatIterations,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowViolation {
    pub code: FlowViolationCode,
    pub bar_index: Option<usize>,
    pub message: String,
}

impl FlowViolation {
    fn new(code: FlowViolationCode, bar_index: Option<usize>, message: impl Into<String>) -> Self {
        Self {
            code,
            bar_index,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackStep {
    pub step_index: usize,
    pub bar_index: usize,
    pub display_number: u32,
    pub pass_number: u32,
    pub via_jump: NavigationJumpKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedFlowReport {
    pub total_bars: usize,
    pub numbered_bars: usize,
    pub anacrusis_exempt_bars: usize,
    pub volta_group_count: usize,
    pub rehearsal_mark_count: usize,
    pub expected_display_numbers: BTreeMap<usize, u32>,
    pub playback_sequence: Vec<PlaybackStep>,
    pub summary_zh: String,
}

pub fn validate_policy(policy: &BarNumberingPolicy) -> Vec<FlowViolation> {
    let mut violations = Vec::new();
    if policy.start_bar_number == 0 {
        violations.push(FlowViolation::new(
            FlowViolationCode::InvalidPolicy,
            None,
            "起始小节编号必须大于或等于 1",
        ));
    }
    if policy.max_repeat_iterations == 0 {
        violations.push(FlowViolation::new(
            FlowViolationCode::InvalidPolicy,
            None,
            "最大反复次数必须大于或等于 1",
        ));
    }
    if policy.max_volta_endings == 0 {
        violations.push(FlowViolation::new(
            FlowViolationCode::InvalidPolicy,
            None,
            "多房子结尾上限必须大于或等于 1",
        ));
    }
    if policy.max_bars == 0 {
        violations.push(FlowViolation::new(
            FlowViolationCode::InvalidPolicy,
            None,
            "最大小节数量必须大于或等于 1",
        ));
    }
    violations
}

pub fn compute_expected_bar_numbers(
    bars: &[ScoreBar],
    voltas: &[VoltaBracket],
    policy: &BarNumberingPolicy,
) -> Result<BTreeMap<usize, u32>, FlowViolation> {
    let mut expected = BTreeMap::new();
    let mut next_number = policy.start_bar_number;
    let mut volta_start_map: BTreeMap<usize, &VoltaBracket> = BTreeMap::new();
    let mut volta_bar_owner: BTreeMap<usize, usize> = BTreeMap::new();

    for (volta_idx, volta) in voltas.iter().enumerate() {
        volta_start_map.insert(volta.start_bar_index, volta);
        for bar_idx in volta.start_bar_index..=volta.end_bar_index {
            if bar_idx < bars.len() {
                volta_bar_owner.insert(bar_idx, volta_idx);
            }
        }
    }

    let mut group_anchor_number: Option<u32> = None;
    let mut prev_volta_end: Option<usize> = None;

    for bar in bars {
        if bar.kind == BarKind::Anacrusis && policy.exempt_anacrusis_from_numbering {
            expected.insert(bar.index, 0);
            continue;
        }

        if policy.skip_volta_alternatives_in_display {
            if let Some(volta) = volta_start_map.get(&bar.index) {
                let is_contiguous_group = match prev_volta_end {
                    Some(prev_end) => prev_end + 1 == volta.start_bar_index,
                    None => false,
                };
                if !is_contiguous_group || volta.ending_numbers.contains(&1) {
                    group_anchor_number = Some(next_number);
                } else if let Some(anchor) = group_anchor_number {
                    next_number = anchor;
                }
                prev_volta_end = Some(volta.end_bar_index);
            } else if !volta_bar_owner.contains_key(&bar.index) {
                group_anchor_number = None;
                prev_volta_end = None;
            }
        }

        expected.insert(bar.index, next_number);
        next_number = next_number.checked_add(1).ok_or_else(|| {
            FlowViolation::new(
                FlowViolationCode::BarNumberDiscontinuity,
                Some(bar.index),
                format!("第 {} 小节编号递增发生无符号整数溢出", bar.index),
            )
        })?;
    }

    Ok(expected)
}

pub fn validate_volta_groups(
    bars: &[ScoreBar],
    voltas: &[VoltaBracket],
    policy: &BarNumberingPolicy,
) -> (usize, Vec<FlowViolation>) {
    let mut violations = Vec::new();
    let mut occupied: BTreeSet<usize> = BTreeSet::new();
    let mut ordered_voltas: Vec<&VoltaBracket> = voltas.iter().collect();
    ordered_voltas.sort_by_key(|v| (v.start_bar_index, v.end_bar_index));

    for volta in &ordered_voltas {
        if volta.id.trim().is_empty() {
            violations.push(FlowViolation::new(
                FlowViolationCode::UnmatchedVoltaGroup,
                Some(volta.start_bar_index),
                "多房子结尾标识不能为空",
            ));
        }
        if volta.start_bar_index > volta.end_bar_index || volta.end_bar_index >= bars.len() {
            violations.push(FlowViolation::new(
                FlowViolationCode::InvalidVoltaRange,
                Some(volta.start_bar_index),
                format!(
                    "房子结尾“{}”的小节区间 [{}..={}] 越界或起止倒置",
                    volta.id, volta.start_bar_index, volta.end_bar_index
                ),
            ));
            continue;
        }
        if volta.ending_numbers.is_empty() {
            violations.push(FlowViolation::new(
                FlowViolationCode::InvalidVoltaEndingNumber,
                Some(volta.start_bar_index),
                format!("房子结尾“{}”未指定任何反复遍次编号", volta.id),
            ));
        }
        for &num in &volta.ending_numbers {
            if num == 0 {
                violations.push(FlowViolation::new(
                    FlowViolationCode::InvalidVoltaEndingNumber,
                    Some(volta.start_bar_index),
                    format!("房子结尾“{}”包含非法的 0 号反复遍次", volta.id),
                ));
            }
        }
        for bar_idx in volta.start_bar_index..=volta.end_bar_index {
            if !occupied.insert(bar_idx) {
                violations.push(FlowViolation::new(
                    FlowViolationCode::OverlappingVoltaBracket,
                    Some(bar_idx),
                    format!(
                        "第 {} 小节被多个多房子结尾括号重叠覆盖（冲突房子：“{}”）",
                        bar_idx, volta.id
                    ),
                ));
            }
        }
    }

    let mut group_count = 0usize;
    let mut current_group: Vec<&VoltaBracket> = Vec::new();

    for volta in ordered_voltas {
        let extends_group = match current_group.last() {
            Some(prev) => prev.end_bar_index.saturating_add(1) == volta.start_bar_index,
            None => false,
        };
        if !extends_group && !current_group.is_empty() {
            validate_single_volta_group(bars, &current_group, policy, &mut violations);
            group_count += 1;
            current_group.clear();
        }
        current_group.push(volta);
    }

    if !current_group.is_empty() {
        validate_single_volta_group(bars, &current_group, policy, &mut violations);
        group_count += 1;
    }

    (group_count, violations)
}

fn validate_single_volta_group(
    bars: &[ScoreBar],
    group: &[&VoltaBracket],
    policy: &BarNumberingPolicy,
    violations: &mut Vec<FlowViolation>,
) {
    if group.len() > policy.max_volta_endings {
        let first = group.first().map(|v| v.start_bar_index);
        violations.push(FlowViolation::new(
            FlowViolationCode::TooManyVoltaEndings,
            first,
            format!(
                "单组多房子结尾数量为 {}，超过策略上限 {}",
                group.len(),
                policy.max_volta_endings
            ),
        ));
    }

    let mut seen_numbers: BTreeSet<u32> = BTreeSet::new();
    let mut max_ending = 0u32;

    for (idx, volta) in group.iter().enumerate() {
        for &ending in &volta.ending_numbers {
            if !seen_numbers.insert(ending) {
                violations.push(FlowViolation::new(
                    FlowViolationCode::DuplicateVoltaEndingNumber,
                    Some(volta.start_bar_index),
                    format!("同一组多房子结尾中反复遍次 {} 重复出现", ending),
                ));
            }
            if ending > max_ending {
                max_ending = ending;
            }
        }

        if idx + 1 < group.len() && volta.end_bar_index < bars.len() {
            let end_repeat = bars[volta.end_bar_index].repeat;
            if !matches!(
                end_repeat,
                RepeatDirection::Backward | RepeatDirection::Both
            ) {
                violations.push(FlowViolation::new(
                    FlowViolationCode::MissingRepeatBackward,
                    Some(volta.end_bar_index),
                    format!(
                        "中间房子结尾“{}”末尾（第 {} 小节）缺少向后反复记号",
                        volta.id, volta.end_bar_index
                    ),
                ));
            }
        }
    }

    if !seen_numbers.is_empty() && !seen_numbers.contains(&1) {
        let first_idx = group.first().map(|v| v.start_bar_index);
        violations.push(FlowViolation::new(
            FlowViolationCode::UnmatchedVoltaGroup,
            first_idx,
            "多房子结尾分组缺少第 1 房子（首遍反复）编号",
        ));
    }

    for expected_num in 1..=max_ending {
        if !seen_numbers.contains(&expected_num) {
            let first_idx = group.first().map(|v| v.start_bar_index);
            violations.push(FlowViolation::new(
                FlowViolationCode::UnmatchedVoltaGroup,
                first_idx,
                format!("多房子结尾分组缺少第 {} 遍编号，编号不连续", expected_num),
            ));
        }
    }
}

pub fn validate_rehearsal_marks<'a>(
    bars: &[ScoreBar],
    marks: &'a [RehearsalMark],
) -> (BTreeMap<String, &'a RehearsalMark>, Vec<FlowViolation>) {
    let mut violations = Vec::new();
    let mut mark_map: BTreeMap<String, &'a RehearsalMark> = BTreeMap::new();

    for mark in marks {
        if mark.id.trim().is_empty() {
            violations.push(FlowViolation::new(
                FlowViolationCode::EmptyRehearsalMarkId,
                Some(mark.bar_index),
                "排练记号标识不能为空",
            ));
            continue;
        }
        if mark.bar_index >= bars.len() {
            violations.push(FlowViolation::new(
                FlowViolationCode::InvalidRehearsalMarkTarget,
                Some(mark.bar_index),
                format!("排练记号“{}”指向越界小节索引 {}", mark.id, mark.bar_index),
            ));
            continue;
        }
        if mark_map.contains_key(&mark.id) {
            violations.push(FlowViolation::new(
                FlowViolationCode::DuplicateRehearsalMarkId,
                Some(mark.bar_index),
                format!("排练记号标识“{}”重复定义", mark.id),
            ));
            continue;
        }
        mark_map.insert(mark.id.clone(), mark);
    }

    (mark_map, violations)
}

pub fn validate_navigation_jumps(
    bars: &[ScoreBar],
    mark_map: &BTreeMap<String, &RehearsalMark>,
    policy: &BarNumberingPolicy,
) -> Vec<FlowViolation> {
    let mut violations = Vec::new();
    let has_segno = mark_map
        .values()
        .any(|m| m.kind == RehearsalMarkKind::Segno);
    let has_coda = mark_map.values().any(|m| m.kind == RehearsalMarkKind::Coda);
    let has_fine = mark_map.values().any(|m| m.kind == RehearsalMarkKind::Fine)
        || bars.iter().any(|b| b.jump == NavigationJumpKind::Fine);

    for bar in bars {
        match bar.jump {
            NavigationJumpKind::None | NavigationJumpKind::Fine => {}
            NavigationJumpKind::DaCapo => {}
            NavigationJumpKind::DaCapoAlFine => {
                if !has_fine {
                    violations.push(FlowViolation::new(
                        FlowViolationCode::MissingFineMark,
                        Some(bar.index),
                        format!(
                            "第 {} 小节存在 D.C. al Fine 跳转，但乐谱中缺少 Fine 结束记号",
                            bar.index
                        ),
                    ));
                }
            }
            NavigationJumpKind::DaCapoAlCoda => {
                if !has_coda && !policy.allow_coda_jump_without_rehearsal_mark {
                    violations.push(FlowViolation::new(
                        FlowViolationCode::MissingCodaMark,
                        Some(bar.index),
                        format!(
                            "第 {} 小节存在 D.C. al Coda 跳转，但乐谱中缺少 Coda 尾声记号",
                            bar.index
                        ),
                    ));
                }
            }
            NavigationJumpKind::DalSegno => {
                if !has_segno {
                    violations.push(FlowViolation::new(
                        FlowViolationCode::MissingSegnoMark,
                        Some(bar.index),
                        format!(
                            "第 {} 小节存在 D.S. 跳转，但乐谱中缺少 Segno 记号",
                            bar.index
                        ),
                    ));
                }
            }
            NavigationJumpKind::DalSegnoAlFine => {
                if !has_segno {
                    violations.push(FlowViolation::new(
                        FlowViolationCode::MissingSegnoMark,
                        Some(bar.index),
                        format!(
                            "第 {} 小节存在 D.S. al Fine 跳转，但乐谱中缺少 Segno 记号",
                            bar.index
                        ),
                    ));
                }
                if !has_fine {
                    violations.push(FlowViolation::new(
                        FlowViolationCode::MissingFineMark,
                        Some(bar.index),
                        format!(
                            "第 {} 小节存在 D.S. al Fine 跳转，但乐谱中缺少 Fine 结束记号",
                            bar.index
                        ),
                    ));
                }
            }
            NavigationJumpKind::DalSegnoAlCoda => {
                if !has_segno {
                    violations.push(FlowViolation::new(
                        FlowViolationCode::MissingSegnoMark,
                        Some(bar.index),
                        format!(
                            "第 {} 小节存在 D.S. al Coda 跳转，但乐谱中缺少 Segno 记号",
                            bar.index
                        ),
                    ));
                }
                if !has_coda && !policy.allow_coda_jump_without_rehearsal_mark {
                    violations.push(FlowViolation::new(
                        FlowViolationCode::MissingCodaMark,
                        Some(bar.index),
                        format!(
                            "第 {} 小节存在 D.S. al Coda 跳转，但乐谱中缺少 Coda 尾声记号",
                            bar.index
                        ),
                    ));
                }
            }
            NavigationJumpKind::ToCoda => {
                if !has_coda && !policy.allow_coda_jump_without_rehearsal_mark {
                    violations.push(FlowViolation::new(
                        FlowViolationCode::MissingCodaMark,
                        Some(bar.index),
                        format!(
                            "第 {} 小节存在 To Coda 跳转，但乐谱中缺少 Coda 尾声记号",
                            bar.index
                        ),
                    ));
                }
            }
        }

        if let Some(target_id) = &bar.target_mark_id {
            if let Some(target_mark) = mark_map.get(target_id) {
                if matches!(
                    bar.jump,
                    NavigationJumpKind::DaCapo
                        | NavigationJumpKind::DaCapoAlFine
                        | NavigationJumpKind::DaCapoAlCoda
                        | NavigationJumpKind::DalSegno
                        | NavigationJumpKind::DalSegnoAlFine
                        | NavigationJumpKind::DalSegnoAlCoda
                ) && target_mark.bar_index == bar.index
                {
                    violations.push(FlowViolation::new(
                        FlowViolationCode::InfiniteJumpLoop,
                        Some(bar.index),
                        format!(
                            "第 {} 小节的跳转目标“{}”指向自身，会导致无限死循环",
                            bar.index, target_id
                        ),
                    ));
                }
            } else {
                violations.push(FlowViolation::new(
                    FlowViolationCode::InvalidJumpTarget,
                    Some(bar.index),
                    format!(
                        "第 {} 小节的跳转目标排练记号“{}”不存在",
                        bar.index, target_id
                    ),
                ));
            }
        }
    }

    violations
}

pub fn simulate_playback_flow(
    spec: &ScoreFlowSpec,
    expected_numbers: &BTreeMap<usize, u32>,
    mark_map: &BTreeMap<String, &RehearsalMark>,
) -> Result<Vec<PlaybackStep>, Vec<FlowViolation>> {
    let mut steps = Vec::new();
    let max_steps = spec
        .bars
        .len()
        .saturating_mul(spec.policy.max_repeat_iterations as usize)
        .saturating_add(spec.bars.len())
        .max(1);

    let first_segno = mark_map
        .values()
        .find(|m| m.kind == RehearsalMarkKind::Segno)
        .map(|m| m.bar_index);
    let first_coda = mark_map
        .values()
        .find(|m| m.kind == RehearsalMarkKind::Coda)
        .map(|m| m.bar_index);

    let mut repeat_start_stack: Vec<usize> = Vec::new();
    let mut repeat_counts: BTreeMap<usize, u32> = BTreeMap::new();
    let mut volta_by_bar: BTreeMap<usize, &VoltaBracket> = BTreeMap::new();
    for volta in &spec.voltas {
        for idx in volta.start_bar_index..=volta.end_bar_index {
            if idx < spec.bars.len() {
                volta_by_bar.insert(idx, volta);
            }
        }
    }

    let mut active_jump_mode: NavigationJumpKind = NavigationJumpKind::None;
    let mut jump_taken_at: BTreeSet<usize> = BTreeSet::new();
    let mut current_pass: u32 = 1;
    let mut cursor: usize = 0;
    let mut pending_via_jump = NavigationJumpKind::None;

    while cursor < spec.bars.len() {
        if steps.len() >= max_steps {
            return Err(vec![FlowViolation::new(
                FlowViolationCode::ExceedsMaxRepeatIterations,
                Some(cursor),
                format!(
                    "播放路径模拟步数达到上限 {}，疑似存在未收敛反复或跳转循环",
                    max_steps
                ),
            )]);
        }

        let bar = &spec.bars[cursor];
        if matches!(bar.repeat, RepeatDirection::Forward | RepeatDirection::Both)
            && repeat_start_stack.last().copied() != Some(cursor)
        {
            repeat_start_stack.push(cursor);
        }

        if let Some(volta) = volta_by_bar.get(&cursor)
            && !volta.ending_numbers.contains(&current_pass)
        {
            cursor = volta.end_bar_index.saturating_add(1);
            continue;
        }

        let display_number = expected_numbers
            .get(&bar.index)
            .copied()
            .unwrap_or(bar.display_number);
        steps.push(PlaybackStep {
            step_index: steps.len(),
            bar_index: bar.index,
            display_number,
            pass_number: current_pass,
            via_jump: pending_via_jump,
        });
        pending_via_jump = NavigationJumpKind::None;

        if bar.jump == NavigationJumpKind::Fine
            && matches!(
                active_jump_mode,
                NavigationJumpKind::DaCapoAlFine | NavigationJumpKind::DalSegnoAlFine
            )
        {
            break;
        }

        if bar.jump == NavigationJumpKind::ToCoda
            && matches!(
                active_jump_mode,
                NavigationJumpKind::DaCapoAlCoda | NavigationJumpKind::DalSegnoAlCoda
            )
            && let Some(coda_idx) = first_coda
        {
            pending_via_jump = NavigationJumpKind::ToCoda;
            cursor = coda_idx;
            continue;
        }

        if matches!(
            bar.repeat,
            RepeatDirection::Backward | RepeatDirection::Both
        ) {
            let count = repeat_counts.entry(cursor).or_insert(0);
            let volta_max_pass = volta_by_bar
                .get(&cursor)
                .and_then(|v| v.ending_numbers.iter().next_back().copied())
                .unwrap_or(1);
            if *count < volta_max_pass && current_pass <= volta_max_pass {
                *count += 1;
                if *count > spec.policy.max_repeat_iterations {
                    return Err(vec![FlowViolation::new(
                        FlowViolationCode::ExceedsMaxRepeatIterations,
                        Some(cursor),
                        format!(
                            "第 {} 小节反复次数超过策略上限 {}",
                            cursor, spec.policy.max_repeat_iterations
                        ),
                    )]);
                }
                let target = repeat_start_stack.last().copied().unwrap_or(0);
                current_pass = current_pass.saturating_add(1);
                cursor = target;
                continue;
            }
            if !repeat_start_stack.is_empty() {
                repeat_start_stack.pop();
            }
            current_pass = 1;
        }

        if matches!(
            bar.jump,
            NavigationJumpKind::DaCapo
                | NavigationJumpKind::DaCapoAlFine
                | NavigationJumpKind::DaCapoAlCoda
                | NavigationJumpKind::DalSegno
                | NavigationJumpKind::DalSegnoAlFine
                | NavigationJumpKind::DalSegnoAlCoda
        ) && jump_taken_at.insert(bar.index)
        {
            active_jump_mode = bar.jump;
            pending_via_jump = bar.jump;
            let explicit_target = bar
                .target_mark_id
                .as_ref()
                .and_then(|id| mark_map.get(id))
                .map(|m| m.bar_index);
            let target = match explicit_target {
                Some(idx) => idx,
                None => match bar.jump {
                    NavigationJumpKind::DalSegno
                    | NavigationJumpKind::DalSegnoAlFine
                    | NavigationJumpKind::DalSegnoAlCoda => first_segno.unwrap_or(0),
                    _ => 0,
                },
            };
            current_pass = 1;
            repeat_counts.clear();
            cursor = target;
            continue;
        }

        cursor = cursor.saturating_add(1);
    }

    Ok(steps)
}

pub fn validate_score_flow(
    spec: &ScoreFlowSpec,
) -> Result<ValidatedFlowReport, Vec<FlowViolation>> {
    let mut violations = validate_policy(&spec.policy);

    if spec.bars.is_empty() {
        violations.push(FlowViolation::new(
            FlowViolationCode::EmptyScore,
            None,
            "乐谱小节列表不能为空",
        ));
        return Err(violations);
    }

    if spec.bars.len() > spec.policy.max_bars {
        violations.push(FlowViolation::new(
            FlowViolationCode::TooManyBars,
            None,
            format!(
                "乐谱小节数量 {} 超过策略上限 {}",
                spec.bars.len(),
                spec.policy.max_bars
            ),
        ));
        return Err(violations);
    }

    let mut anacrusis_exempt_bars = 0usize;
    let mut numbered_bars = 0usize;

    for (pos, bar) in spec.bars.iter().enumerate() {
        if bar.index != pos {
            violations.push(FlowViolation::new(
                FlowViolationCode::InvalidBarIndexSequence,
                Some(bar.index),
                format!("小节内部索引不连续：期望 {}，实际 {}", pos, bar.index),
            ));
        }

        if bar.expected_ticks == 0 || bar.actual_ticks == 0 {
            violations.push(FlowViolation::new(
                FlowViolationCode::InvalidBarTicks,
                Some(bar.index),
                format!("第 {} 小节的理论或实际时值不能为 0", bar.index),
            ));
        }

        if bar.kind == BarKind::Anacrusis {
            if pos != 0 {
                violations.push(FlowViolation::new(
                    FlowViolationCode::MisplacedAnacrusis,
                    Some(bar.index),
                    format!("弱起小节只能位于乐谱首小节（索引 0），当前位于索引 {}", pos),
                ));
            }
            if bar.actual_ticks >= bar.expected_ticks {
                violations.push(FlowViolation::new(
                    FlowViolationCode::InvalidAnacrusisDuration,
                    Some(bar.index),
                    format!(
                        "弱起小节实际时值 {} 必须严格小于完整小节时值 {}",
                        bar.actual_ticks, bar.expected_ticks
                    ),
                ));
            }
            if spec.policy.exempt_anacrusis_from_numbering {
                anacrusis_exempt_bars += 1;
            } else {
                numbered_bars += 1;
            }
        } else {
            if bar.actual_ticks != bar.expected_ticks {
                violations.push(FlowViolation::new(
                    FlowViolationCode::InvalidBarTicks,
                    Some(bar.index),
                    format!(
                        "第 {} 小节实际时值 {} 与理论满小节时值 {} 不一致",
                        bar.index, bar.actual_ticks, bar.expected_ticks
                    ),
                ));
            }
            numbered_bars += 1;
        }
    }

    let (volta_group_count, volta_violations) =
        validate_volta_groups(&spec.bars, &spec.voltas, &spec.policy);
    violations.extend(volta_violations);

    let (mark_map, mark_violations) = validate_rehearsal_marks(&spec.bars, &spec.rehearsal_marks);
    violations.extend(mark_violations);

    let jump_violations = validate_navigation_jumps(&spec.bars, &mark_map, &spec.policy);
    violations.extend(jump_violations);

    let expected_display_numbers =
        match compute_expected_bar_numbers(&spec.bars, &spec.voltas, &spec.policy) {
            Ok(map) => map,
            Err(err) => {
                violations.push(err);
                return Err(violations);
            }
        };

    for bar in &spec.bars {
        if let Some(&exp_num) = expected_display_numbers.get(&bar.index)
            && bar.display_number != exp_num
        {
            if bar.kind == BarKind::Anacrusis && spec.policy.exempt_anacrusis_from_numbering {
                violations.push(FlowViolation::new(
                    FlowViolationCode::AnacrusisNumberingMismatch,
                    Some(bar.index),
                    format!(
                        "弱起小节已启用编号豁免，显示编号应为 0，实际为 {}",
                        bar.display_number
                    ),
                ));
            } else {
                violations.push(FlowViolation::new(
                    FlowViolationCode::BarNumberDiscontinuity,
                    Some(bar.index),
                    format!(
                        "第 {} 小节显示编号不连续：期望 {}，实际 {}",
                        bar.index, exp_num, bar.display_number
                    ),
                ));
            }
        }
    }

    if !violations.is_empty() {
        return Err(violations);
    }

    let playback_sequence = simulate_playback_flow(spec, &expected_display_numbers, &mark_map)?;
    let summary_zh = format!(
        "校验通过：共 {} 小节（编号小节 {}，弱起豁免 {}），多房子分组 {} 组，排练记号 {} 个，展开演奏 {} 步",
        spec.bars.len(),
        numbered_bars,
        anacrusis_exempt_bars,
        volta_group_count,
        spec.rehearsal_marks.len(),
        playback_sequence.len()
    );

    Ok(ValidatedFlowReport {
        total_bars: spec.bars.len(),
        numbered_bars,
        anacrusis_exempt_bars,
        volta_group_count,
        rehearsal_mark_count: spec.rehearsal_marks.len(),
        expected_display_numbers,
        playback_sequence,
        summary_zh,
    })
}

pub fn format_violations_zh(violations: &[FlowViolation]) -> String {
    let mut lines = Vec::with_capacity(violations.len());
    for (idx, item) in violations.iter().enumerate() {
        match item.bar_index {
            Some(bar_idx) => {
                lines.push(format!("{}. [小节 {}] {}", idx + 1, bar_idx, item.message))
            }
            None => lines.push(format!("{}. {}", idx + 1, item.message)),
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests;
