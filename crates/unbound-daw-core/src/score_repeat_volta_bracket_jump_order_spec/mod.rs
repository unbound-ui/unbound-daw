use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const DEFAULT_MAX_EXPANDED_MEASURES: usize = 4096;
const DEFAULT_MAX_JUMP_STEPS: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepeatJumpSpecError {
    EmptyScore,
    MeasureOutOfRange {
        measure: u32,
        measure_count: u32,
    },
    InvalidRepeatCount {
        repeat_id: u32,
        count: u32,
    },
    InvalidRepeatRange {
        repeat_id: u32,
        start_measure: u32,
        end_measure: u32,
    },
    DuplicateRepeatId {
        repeat_id: u32,
    },
    InvalidVoltaBracket {
        start_measure: u32,
        end_measure: u32,
    },
    EmptyVoltaPassNumbers {
        start_measure: u32,
    },
    ZeroVoltaPassNumber {
        start_measure: u32,
    },
    DuplicateVoltaPassNumber {
        repeat_id: u32,
        pass: u32,
    },
    OverlappingVoltaBrackets {
        first_start: u32,
        second_start: u32,
    },
    UnknownRepeatReference {
        repeat_id: u32,
        volta_start: u32,
    },
    VoltaExceedsRepeatSpan {
        volta_start: u32,
        volta_end: u32,
        repeat_start: u32,
        repeat_end: u32,
    },
    DuplicateSignMarker {
        kind: &'static str,
        measure: u32,
    },
    MissingTargetMarker {
        kind: &'static str,
    },
    InvalidJumpDirection {
        jump_kind: &'static str,
        from_measure: u32,
        target_measure: u32,
    },
    InvalidCodaPosition {
        to_coda_measure: u32,
        coda_measure: u32,
    },
    InvalidFinePosition {
        fine_measure: u32,
        jump_measure: u32,
    },
    InvalidJumpOrder {
        message: String,
    },
    MaxExpandedMeasuresExceeded {
        limit: usize,
    },
    MaxJumpStepsExceeded {
        limit: usize,
    },
}

impl fmt::Display for RepeatJumpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyScore => write!(f, "乐谱小节数必须大于零"),
            Self::MeasureOutOfRange {
                measure,
                measure_count,
            } => write!(
                f,
                "小节号 {} 超出乐谱有效范围 1..={}",
                measure, measure_count
            ),
            Self::InvalidRepeatCount { repeat_id, count } => {
                write!(
                    f,
                    "反复区间 {} 的遍数 {} 无效，必须大于等于 2",
                    repeat_id, count
                )
            }
            Self::InvalidRepeatRange {
                repeat_id,
                start_measure,
                end_measure,
            } => write!(
                f,
                "反复区间 {} 的范围 {}..={} 无效，起始小节不得大于终止小节",
                repeat_id, start_measure, end_measure
            ),
            Self::DuplicateRepeatId { repeat_id } => {
                write!(f, "反复区间编号 {} 重复定义", repeat_id)
            }
            Self::InvalidVoltaBracket {
                start_measure,
                end_measure,
            } => write!(
                f,
                "跳房子括弧范围 {}..={} 无效，起始小节不得大于终止小节",
                start_measure, end_measure
            ),
            Self::EmptyVoltaPassNumbers { start_measure } => {
                write!(
                    f,
                    "起始于小节 {} 的跳房子括弧必须至少包含一个遍次编号",
                    start_measure
                )
            }
            Self::ZeroVoltaPassNumber { start_measure } => {
                write!(
                    f,
                    "起始于小节 {} 的跳房子括弧包含无效遍次编号 0",
                    start_measure
                )
            }
            Self::DuplicateVoltaPassNumber { repeat_id, pass } => {
                write!(
                    f,
                    "反复区间 {} 内跳房子括弧遍次编号 {} 重复定义",
                    repeat_id, pass
                )
            }
            Self::OverlappingVoltaBrackets {
                first_start,
                second_start,
            } => write!(
                f,
                "起始于小节 {} 与小节 {} 的跳房子括弧区间重叠",
                first_start, second_start
            ),
            Self::UnknownRepeatReference {
                repeat_id,
                volta_start,
            } => write!(
                f,
                "起始于小节 {} 的跳房子括弧引用了不存在的反复区间 {}",
                volta_start, repeat_id
            ),
            Self::VoltaExceedsRepeatSpan {
                volta_start,
                volta_end,
                repeat_start,
                repeat_end,
            } => write!(
                f,
                "跳房子括弧 {}..={} 超出关联反复区间 {}..={} 的范围",
                volta_start, volta_end, repeat_start, repeat_end
            ),
            Self::DuplicateSignMarker { kind, measure } => {
                write!(f, "跳转记号 {} 在小节 {} 重复定义", kind, measure)
            }
            Self::MissingTargetMarker { kind } => {
                write!(f, "缺少必需的跳转目标记号 {}", kind)
            }
            Self::InvalidJumpDirection {
                jump_kind,
                from_measure,
                target_measure,
            } => write!(
                f,
                "跳转指令 {} 位于小节 {}，目标小节 {} 必须位于跳转点之前",
                jump_kind, from_measure, target_measure
            ),
            Self::InvalidCodaPosition {
                to_coda_measure,
                coda_measure,
            } => write!(
                f,
                "尾声记号 Coda（小节 {}）必须位于 To Coda（小节 {}）之后",
                coda_measure, to_coda_measure
            ),
            Self::InvalidFinePosition {
                fine_measure,
                jump_measure,
            } => write!(
                f,
                "终止记号 Fine（小节 {}）必须位于跳转指令（小节 {}）之前",
                fine_measure, jump_measure
            ),
            Self::InvalidJumpOrder { message } => {
                write!(f, "演奏展开次序校验失败：{}", message)
            }
            Self::MaxExpandedMeasuresExceeded { limit } => {
                write!(f, "展开后的小节数量超过安全上限 {}，疑似存在死循环", limit)
            }
            Self::MaxJumpStepsExceeded { limit } => {
                write!(f, "演奏跳转次数超过安全上限 {}，疑似存在死循环", limit)
            }
        }
    }
}

impl std::error::Error for RepeatJumpSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NavigationMarkerKind {
    Segno,
    Fine,
    ToCoda,
    Coda,
}

impl NavigationMarkerKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Segno => "记号 S (Segno)",
            Self::Fine => "终止 (Fine)",
            Self::ToCoda => "跳往尾声 (To Coda)",
            Self::Coda => "尾声 (Coda)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JumpDirectiveKind {
    DalSegno,
    DalSegnoAlFine,
    DalSegnoAlCoda,
    DaCapo,
    DaCapoAlFine,
    DaCapoAlCoda,
}

impl JumpDirectiveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DalSegno => "D.S.",
            Self::DalSegnoAlFine => "D.S. al Fine",
            Self::DalSegnoAlCoda => "D.S. al Coda",
            Self::DaCapo => "D.C.",
            Self::DaCapoAlFine => "D.C. al Fine",
            Self::DaCapoAlCoda => "D.C. al Coda",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatSpan {
    pub id: u32,
    pub start_measure: u32,
    pub end_measure: u32,
    pub total_passes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaBracket {
    pub start_measure: u32,
    pub end_measure: u32,
    pub passes: BTreeSet<u32>,
    pub repeat_span_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpDirective {
    pub measure: u32,
    pub kind: JumpDirectiveKind,
    pub respect_inner_repeats_on_return: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScoreNavigationSpec {
    pub measure_count: u32,
    pub repeat_spans: Vec<RepeatSpan>,
    pub volta_brackets: Vec<VoltaBracket>,
    pub segno_measure: Option<u32>,
    pub fine_measure: Option<u32>,
    pub to_coda_measure: Option<u32>,
    pub coda_measure: Option<u32>,
    pub jump_directives: Vec<JumpDirective>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpansionLimits {
    pub max_expanded_measures: usize,
    pub max_jump_steps: usize,
}

impl Default for ExpansionLimits {
    fn default() -> Self {
        Self {
            max_expanded_measures: DEFAULT_MAX_EXPANDED_MEASURES,
            max_jump_steps: DEFAULT_MAX_JUMP_STEPS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaybackStep {
    pub step_index: usize,
    pub measure: u32,
    pub pass_in_repeat: u32,
    pub after_global_jump: bool,
    pub volta_pass: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JumpExecutionEvent {
    pub from_measure: u32,
    pub to_measure: u32,
    pub kind: JumpDirectiveKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackOrderReport {
    pub steps: Vec<PlaybackStep>,
    pub expanded_measures: Vec<u32>,
    pub jump_events: Vec<JumpExecutionEvent>,
    pub total_jumps: usize,
    pub fingerprint: u64,
}

fn check_measure(measure: u32, measure_count: u32) -> Result<(), RepeatJumpSpecError> {
    if measure == 0 || measure > measure_count {
        return Err(RepeatJumpSpecError::MeasureOutOfRange {
            measure,
            measure_count,
        });
    }
    Ok(())
}

pub fn compute_order_fingerprint(measures: &[u32]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for measure in measures {
        for byte in measure.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    hash
}

pub fn validate_navigation_spec(spec: &ScoreNavigationSpec) -> Result<(), RepeatJumpSpecError> {
    if spec.measure_count == 0 {
        return Err(RepeatJumpSpecError::EmptyScore);
    }

    let mut repeat_by_id: BTreeMap<u32, &RepeatSpan> = BTreeMap::new();
    for span in &spec.repeat_spans {
        check_measure(span.start_measure, spec.measure_count)?;
        check_measure(span.end_measure, spec.measure_count)?;
        if span.start_measure > span.end_measure {
            return Err(RepeatJumpSpecError::InvalidRepeatRange {
                repeat_id: span.id,
                start_measure: span.start_measure,
                end_measure: span.end_measure,
            });
        }
        if span.total_passes < 2 {
            return Err(RepeatJumpSpecError::InvalidRepeatCount {
                repeat_id: span.id,
                count: span.total_passes,
            });
        }
        if repeat_by_id.insert(span.id, span).is_some() {
            return Err(RepeatJumpSpecError::DuplicateRepeatId { repeat_id: span.id });
        }
    }

    let mut sorted_voltas: Vec<&VoltaBracket> = spec.volta_brackets.iter().collect();
    sorted_voltas.sort_by_key(|v| (v.start_measure, v.end_measure));

    let mut used_passes_per_repeat: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for idx in 0..sorted_voltas.len() {
        let volta = sorted_voltas[idx];
        check_measure(volta.start_measure, spec.measure_count)?;
        check_measure(volta.end_measure, spec.measure_count)?;
        if volta.start_measure > volta.end_measure {
            return Err(RepeatJumpSpecError::InvalidVoltaBracket {
                start_measure: volta.start_measure,
                end_measure: volta.end_measure,
            });
        }
        if volta.passes.is_empty() {
            return Err(RepeatJumpSpecError::EmptyVoltaPassNumbers {
                start_measure: volta.start_measure,
            });
        }
        if volta.passes.contains(&0) {
            return Err(RepeatJumpSpecError::ZeroVoltaPassNumber {
                start_measure: volta.start_measure,
            });
        }
        if idx > 0 {
            let prev = sorted_voltas[idx - 1];
            if volta.start_measure <= prev.end_measure {
                return Err(RepeatJumpSpecError::OverlappingVoltaBrackets {
                    first_start: prev.start_measure,
                    second_start: volta.start_measure,
                });
            }
        }
        if let Some(repeat_id) = volta.repeat_span_id {
            let Some(span) = repeat_by_id.get(&repeat_id) else {
                return Err(RepeatJumpSpecError::UnknownRepeatReference {
                    repeat_id,
                    volta_start: volta.start_measure,
                });
            };
            if volta.start_measure < span.start_measure || volta.end_measure > span.end_measure {
                return Err(RepeatJumpSpecError::VoltaExceedsRepeatSpan {
                    volta_start: volta.start_measure,
                    volta_end: volta.end_measure,
                    repeat_start: span.start_measure,
                    repeat_end: span.end_measure,
                });
            }
            let seen = used_passes_per_repeat.entry(repeat_id).or_default();
            for pass in &volta.passes {
                if !seen.insert(*pass) {
                    return Err(RepeatJumpSpecError::DuplicateVoltaPassNumber {
                        repeat_id,
                        pass: *pass,
                    });
                }
            }
        }
    }

    if let Some(m) = spec.segno_measure {
        check_measure(m, spec.measure_count)?;
    }
    if let Some(m) = spec.fine_measure {
        check_measure(m, spec.measure_count)?;
    }
    if let Some(m) = spec.to_coda_measure {
        check_measure(m, spec.measure_count)?;
    }
    if let Some(m) = spec.coda_measure {
        check_measure(m, spec.measure_count)?;
    }
    if let (Some(to_coda), Some(coda)) = (spec.to_coda_measure, spec.coda_measure)
        && coda <= to_coda
    {
        return Err(RepeatJumpSpecError::InvalidCodaPosition {
            to_coda_measure: to_coda,
            coda_measure: coda,
        });
    }

    let mut seen_jump_measures: BTreeSet<u32> = BTreeSet::new();
    for jump in &spec.jump_directives {
        check_measure(jump.measure, spec.measure_count)?;
        if !seen_jump_measures.insert(jump.measure) {
            return Err(RepeatJumpSpecError::DuplicateSignMarker {
                kind: jump.kind.label_zh(),
                measure: jump.measure,
            });
        }
        match jump.kind {
            JumpDirectiveKind::DalSegno
            | JumpDirectiveKind::DalSegnoAlFine
            | JumpDirectiveKind::DalSegnoAlCoda => {
                let Some(segno) = spec.segno_measure else {
                    return Err(RepeatJumpSpecError::MissingTargetMarker {
                        kind: NavigationMarkerKind::Segno.label_zh(),
                    });
                };
                if segno >= jump.measure {
                    return Err(RepeatJumpSpecError::InvalidJumpDirection {
                        jump_kind: jump.kind.label_zh(),
                        from_measure: jump.measure,
                        target_measure: segno,
                    });
                }
            }
            JumpDirectiveKind::DaCapo
            | JumpDirectiveKind::DaCapoAlFine
            | JumpDirectiveKind::DaCapoAlCoda => {
                if jump.measure <= 1 {
                    return Err(RepeatJumpSpecError::InvalidJumpDirection {
                        jump_kind: jump.kind.label_zh(),
                        from_measure: jump.measure,
                        target_measure: 1,
                    });
                }
            }
        }
        if matches!(
            jump.kind,
            JumpDirectiveKind::DalSegnoAlFine | JumpDirectiveKind::DaCapoAlFine
        ) {
            let Some(fine) = spec.fine_measure else {
                return Err(RepeatJumpSpecError::MissingTargetMarker {
                    kind: NavigationMarkerKind::Fine.label_zh(),
                });
            };
            if fine >= jump.measure {
                return Err(RepeatJumpSpecError::InvalidFinePosition {
                    fine_measure: fine,
                    jump_measure: jump.measure,
                });
            }
        }
        if matches!(
            jump.kind,
            JumpDirectiveKind::DalSegnoAlCoda | JumpDirectiveKind::DaCapoAlCoda
        ) {
            let Some(to_coda) = spec.to_coda_measure else {
                return Err(RepeatJumpSpecError::MissingTargetMarker {
                    kind: NavigationMarkerKind::ToCoda.label_zh(),
                });
            };
            let Some(coda) = spec.coda_measure else {
                return Err(RepeatJumpSpecError::MissingTargetMarker {
                    kind: NavigationMarkerKind::Coda.label_zh(),
                });
            };
            if to_coda >= jump.measure {
                return Err(RepeatJumpSpecError::InvalidJumpDirection {
                    jump_kind: NavigationMarkerKind::ToCoda.label_zh(),
                    from_measure: jump.measure,
                    target_measure: to_coda,
                });
            }
            if coda <= to_coda {
                return Err(RepeatJumpSpecError::InvalidCodaPosition {
                    to_coda_measure: to_coda,
                    coda_measure: coda,
                });
            }
        }
    }

    Ok(())
}

fn find_enclosing_repeat_pass(
    measure: u32,
    spans: &[RepeatSpan],
    pass_state: &BTreeMap<u32, u32>,
) -> u32 {
    let mut best_span: Option<&RepeatSpan> = None;
    for span in spans {
        if measure >= span.start_measure && measure <= span.end_measure {
            match best_span {
                None => best_span = Some(span),
                Some(current) => {
                    let current_len = current.end_measure - current.start_measure;
                    let candidate_len = span.end_measure - span.start_measure;
                    if candidate_len < current_len {
                        best_span = Some(span);
                    }
                }
            }
        }
    }
    match best_span {
        Some(span) => *pass_state.get(&span.id).unwrap_or(&1),
        None => 1,
    }
}

fn find_volta_at<'a>(measure: u32, voltas: &'a [VoltaBracket]) -> Option<&'a VoltaBracket> {
    voltas
        .iter()
        .find(|v| measure >= v.start_measure && measure <= v.end_measure)
}

fn active_volta_pass(
    volta: &VoltaBracket,
    spec: &ScoreNavigationSpec,
    pass_state: &BTreeMap<u32, u32>,
    pending_post_volta_pass: Option<(u32, u32)>,
) -> u32 {
    if let Some(repeat_id) = volta.repeat_span_id {
        return *pass_state.get(&repeat_id).unwrap_or(&1);
    }
    if let Some((start_measure, carried_pass)) = pending_post_volta_pass
        && start_measure == volta.start_measure
    {
        return carried_pass;
    }
    find_enclosing_repeat_pass(volta.start_measure, &spec.repeat_spans, pass_state)
}

pub fn expand_playback_order(
    spec: &ScoreNavigationSpec,
    limits: &ExpansionLimits,
) -> Result<PlaybackOrderReport, RepeatJumpSpecError> {
    validate_navigation_spec(spec)?;

    let mut repeat_ends: BTreeMap<u32, Vec<&RepeatSpan>> = BTreeMap::new();
    for span in &spec.repeat_spans {
        repeat_ends.entry(span.end_measure).or_default().push(span);
    }
    for list in repeat_ends.values_mut() {
        list.sort_by_key(|s| (s.end_measure - s.start_measure, s.id));
    }

    let mut jump_by_measure: BTreeMap<u32, &JumpDirective> = BTreeMap::new();
    for jump in &spec.jump_directives {
        jump_by_measure.insert(jump.measure, jump);
    }

    let mut pass_state: BTreeMap<u32, u32> = BTreeMap::new();
    let mut triggered_jumps: BTreeSet<u32> = BTreeSet::new();
    let mut steps: Vec<PlaybackStep> = Vec::new();
    let mut expanded_measures: Vec<u32> = Vec::new();
    let mut jump_events: Vec<JumpExecutionEvent> = Vec::new();

    let mut current_measure: u32 = 1;
    let mut after_global_jump = false;
    let mut active_fine_target: Option<u32> = None;
    let mut active_coda_target: Option<(u32, u32)> = None;
    let mut repeats_enabled = true;
    let mut pending_post_volta_pass: Option<(u32, u32)> = None;
    let mut total_jumps: usize = 0;

    while current_measure <= spec.measure_count {
        let current_volta = find_volta_at(current_measure, &spec.volta_brackets);
        let current_volta_pass = if let Some(volta) = current_volta {
            let pass_num = active_volta_pass(volta, spec, &pass_state, pending_post_volta_pass);
            if repeats_enabled && !volta.passes.contains(&pass_num) {
                pending_post_volta_pass = Some((volta.end_measure + 1, pass_num));
                current_measure = volta.end_measure + 1;
                continue;
            }
            Some(pass_num)
        } else {
            pending_post_volta_pass = None;
            None
        };

        if steps.len() >= limits.max_expanded_measures {
            return Err(RepeatJumpSpecError::MaxExpandedMeasuresExceeded {
                limit: limits.max_expanded_measures,
            });
        }

        let pass_in_repeat =
            find_enclosing_repeat_pass(current_measure, &spec.repeat_spans, &pass_state);

        steps.push(PlaybackStep {
            step_index: steps.len(),
            measure: current_measure,
            pass_in_repeat,
            after_global_jump,
            volta_pass: current_volta_pass,
        });
        expanded_measures.push(current_measure);

        if after_global_jump && active_fine_target == Some(current_measure) {
            break;
        }

        if after_global_jump
            && let Some((to_coda, coda)) = active_coda_target
            && current_measure == to_coda
        {
            total_jumps += 1;
            if total_jumps > limits.max_jump_steps {
                return Err(RepeatJumpSpecError::MaxJumpStepsExceeded {
                    limit: limits.max_jump_steps,
                });
            }
            jump_events.push(JumpExecutionEvent {
                from_measure: current_measure,
                to_measure: coda,
                kind: JumpDirectiveKind::DalSegnoAlCoda,
            });
            active_coda_target = None;
            pending_post_volta_pass = None;
            current_measure = coda;
            continue;
        }

        let mut jumped = false;
        if repeats_enabled && let Some(ending_spans) = repeat_ends.get(&current_measure) {
            for span in ending_spans {
                let current_pass = *pass_state.get(&span.id).unwrap_or(&1);
                if current_pass < span.total_passes {
                    total_jumps += 1;
                    if total_jumps > limits.max_jump_steps {
                        return Err(RepeatJumpSpecError::MaxJumpStepsExceeded {
                            limit: limits.max_jump_steps,
                        });
                    }
                    pass_state.insert(span.id, current_pass + 1);
                    pending_post_volta_pass = None;
                    current_measure = span.start_measure;
                    jumped = true;
                    break;
                }
            }
            if !jumped {
                for span in ending_spans {
                    pass_state.remove(&span.id);
                }
            }
        }
        if jumped {
            continue;
        }

        if !triggered_jumps.contains(&current_measure)
            && let Some(jump) = jump_by_measure.get(&current_measure)
        {
            triggered_jumps.insert(current_measure);
            total_jumps += 1;
            if total_jumps > limits.max_jump_steps {
                return Err(RepeatJumpSpecError::MaxJumpStepsExceeded {
                    limit: limits.max_jump_steps,
                });
            }
            let target = match jump.kind {
                JumpDirectiveKind::DalSegno
                | JumpDirectiveKind::DalSegnoAlFine
                | JumpDirectiveKind::DalSegnoAlCoda => spec.segno_measure.unwrap_or(1),
                JumpDirectiveKind::DaCapo
                | JumpDirectiveKind::DaCapoAlFine
                | JumpDirectiveKind::DaCapoAlCoda => 1,
            };
            jump_events.push(JumpExecutionEvent {
                from_measure: current_measure,
                to_measure: target,
                kind: jump.kind,
            });
            after_global_jump = true;
            pending_post_volta_pass = None;
            repeats_enabled = jump.respect_inner_repeats_on_return;
            if jump.respect_inner_repeats_on_return {
                pass_state.clear();
            }
            active_fine_target = if matches!(
                jump.kind,
                JumpDirectiveKind::DalSegnoAlFine | JumpDirectiveKind::DaCapoAlFine
            ) {
                spec.fine_measure
            } else {
                None
            };
            active_coda_target = if matches!(
                jump.kind,
                JumpDirectiveKind::DalSegnoAlCoda | JumpDirectiveKind::DaCapoAlCoda
            ) {
                match (spec.to_coda_measure, spec.coda_measure) {
                    (Some(tc), Some(c)) => Some((tc, c)),
                    _ => None,
                }
            } else {
                None
            };
            current_measure = target;
            continue;
        }

        current_measure += 1;
    }

    let fingerprint = compute_order_fingerprint(&expanded_measures);
    Ok(PlaybackOrderReport {
        steps,
        expanded_measures,
        jump_events,
        total_jumps,
        fingerprint,
    })
}

pub fn verify_expanded_order(
    spec: &ScoreNavigationSpec,
    candidate_measures: &[u32],
    limits: &ExpansionLimits,
) -> Result<PlaybackOrderReport, RepeatJumpSpecError> {
    let report = expand_playback_order(spec, limits)?;
    if report.expanded_measures.as_slice() != candidate_measures {
        let min_len = report.expanded_measures.len().min(candidate_measures.len());
        for idx in 0..min_len {
            if report.expanded_measures[idx] != candidate_measures[idx] {
                return Err(RepeatJumpSpecError::InvalidJumpOrder {
                    message: format!(
                        "第 {} 步小节不一致，期望小节 {}，实际小节 {}",
                        idx + 1,
                        report.expanded_measures[idx],
                        candidate_measures[idx]
                    ),
                });
            }
        }
        return Err(RepeatJumpSpecError::InvalidJumpOrder {
            message: format!(
                "展开长度不一致，期望 {} 小节，实际 {} 小节",
                report.expanded_measures.len(),
                candidate_measures.len()
            ),
        });
    }
    Ok(report)
}

#[cfg(test)]
mod tests;
