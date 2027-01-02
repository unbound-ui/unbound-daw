use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlayRepeatsOnDaCapo {
    IgnoreInternalRepeats,
    HonorInternalRepeats,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JumpDirective {
    DaCapo,
    DaCapoAlFine,
    DaCapoAlCoda,
    DalSegno,
    DalSegnoAlFine,
    DalSegnoAlCoda,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnchorKind {
    Segno,
    Coda,
    Fine,
}

impl AnchorKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Segno => "记号锚点（Segno）",
            Self::Coda => "尾声锚点（Coda）",
            Self::Fine => "终止标记（Fine）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransitionKind {
    Sequential,
    RepeatBackJump,
    VoltaSkip,
    DaCapoJump,
    DalSegnoJump,
    ToCodaJump,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TerminationReason {
    ReachedScoreEnd,
    ReachedFine,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaBracket {
    pub start_measure: u32,
    pub end_measure: u32,
    pub passes: BTreeSet<u32>,
    pub is_open_ending: bool,
}

impl VoltaBracket {
    pub fn new(
        start_measure: u32,
        end_measure: u32,
        passes: BTreeSet<u32>,
        is_open_ending: bool,
    ) -> Self {
        Self {
            start_measure,
            end_measure,
            passes,
            is_open_ending,
        }
    }

    pub fn contains_measure(&self, measure: u32) -> bool {
        measure >= self.start_measure && measure <= self.end_measure
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MeasureNavigationMark {
    pub start_repeat: bool,
    pub end_repeat_total_passes: Option<u32>,
    pub segno: bool,
    pub coda: bool,
    pub to_coda: bool,
    pub fine: bool,
    pub jump_directive: Option<JumpDirective>,
    pub allow_repeat_jump_directive: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreNavigationSpec {
    pub total_measures: u32,
    pub marks: BTreeMap<u32, MeasureNavigationMark>,
    pub voltas: Vec<VoltaBracket>,
    pub da_capo_policy: PlayRepeatsOnDaCapo,
    pub max_unroll_steps: usize,
}

impl ScoreNavigationSpec {
    pub fn new(total_measures: u32) -> Self {
        Self {
            total_measures,
            marks: BTreeMap::new(),
            voltas: Vec::new(),
            da_capo_policy: PlayRepeatsOnDaCapo::IgnoreInternalRepeats,
            max_unroll_steps: default_max_unroll_steps(),
        }
    }

    pub fn with_da_capo_policy(mut self, policy: PlayRepeatsOnDaCapo) -> Self {
        self.da_capo_policy = policy;
        self
    }

    pub fn with_max_unroll_steps(mut self, max_steps: usize) -> Self {
        self.max_unroll_steps = max_steps;
        self
    }

    pub fn mark_mut(&mut self, measure: u32) -> &mut MeasureNavigationMark {
        self.marks.entry(measure).or_default()
    }

    pub fn add_volta(&mut self, volta: VoltaBracket) {
        self.voltas.push(volta);
    }

    pub fn validate(&self) -> Result<ResolvedAnchors, NavigationUnrollError> {
        if self.total_measures == 0 {
            return Err(NavigationUnrollError::EmptyScore);
        }
        if self.max_unroll_steps == 0 {
            return Err(NavigationUnrollError::InvalidMaxUnrollSteps);
        }

        let mut segno_measure: Option<u32> = None;
        let mut coda_measure: Option<u32> = None;
        let mut fine_measure: Option<u32> = None;
        let mut has_to_coda = false;
        let mut requires_segno = false;
        let mut requires_coda = false;
        let mut requires_fine = false;

        for (&measure, mark) in &self.marks {
            if measure == 0 || measure > self.total_measures {
                return Err(NavigationUnrollError::InvalidMeasureNumber {
                    measure,
                    total_measures: self.total_measures,
                });
            }
            if let Some(total_passes) = mark.end_repeat_total_passes {
                if total_passes < 2 {
                    return Err(NavigationUnrollError::InvalidRepeatCount {
                        measure,
                        total_passes,
                    });
                }
            }
            if mark.segno {
                if let Some(existing) = segno_measure {
                    return Err(NavigationUnrollError::DuplicateAnchor {
                        anchor: AnchorKind::Segno,
                        first_measure: existing,
                        duplicate_measure: measure,
                    });
                }
                segno_measure = Some(measure);
            }
            if mark.coda {
                if let Some(existing) = coda_measure {
                    return Err(NavigationUnrollError::DuplicateAnchor {
                        anchor: AnchorKind::Coda,
                        first_measure: existing,
                        duplicate_measure: measure,
                    });
                }
                coda_measure = Some(measure);
            }
            if mark.fine {
                if let Some(existing) = fine_measure {
                    return Err(NavigationUnrollError::DuplicateAnchor {
                        anchor: AnchorKind::Fine,
                        first_measure: existing,
                        duplicate_measure: measure,
                    });
                }
                fine_measure = Some(measure);
            }
            if mark.to_coda {
                has_to_coda = true;
            }
            if let Some(directive) = mark.jump_directive {
                match directive {
                    JumpDirective::DaCapo => {}
                    JumpDirective::DaCapoAlFine => {
                        requires_fine = true;
                    }
                    JumpDirective::DaCapoAlCoda => {
                        requires_coda = true;
                    }
                    JumpDirective::DalSegno => {
                        requires_segno = true;
                    }
                    JumpDirective::DalSegnoAlFine => {
                        requires_segno = true;
                        requires_fine = true;
                    }
                    JumpDirective::DalSegnoAlCoda => {
                        requires_segno = true;
                        requires_coda = true;
                    }
                }
            }
        }

        let mut sorted_voltas = self.voltas.clone();
        sorted_voltas.sort_by_key(|v| (v.start_measure, v.end_measure));
        for volta in &sorted_voltas {
            if volta.start_measure == 0
                || volta.end_measure < volta.start_measure
                || volta.end_measure > self.total_measures
                || volta.passes.is_empty()
                || volta.passes.contains(&0)
            {
                return Err(NavigationUnrollError::InvalidVoltaSpan {
                    start_measure: volta.start_measure,
                    end_measure: volta.end_measure,
                });
            }
        }
        for pair in sorted_voltas.windows(2) {
            if let [left, right] = pair {
                if right.start_measure <= left.end_measure {
                    return Err(NavigationUnrollError::OverlappingVoltaBrackets {
                        first_end: left.end_measure,
                        second_start: right.start_measure,
                    });
                }
            }
        }

        if requires_segno && segno_measure.is_none() {
            return Err(NavigationUnrollError::MissingSegnoAnchor);
        }
        if requires_coda {
            if coda_measure.is_none() {
                return Err(NavigationUnrollError::MissingCodaAnchor);
            }
            if !has_to_coda {
                return Err(NavigationUnrollError::MissingToCodaMarker);
            }
        }
        if requires_fine && fine_measure.is_none() {
            return Err(NavigationUnrollError::MissingFineMarker);
        }

        Ok(ResolvedAnchors {
            segno_measure,
            coda_measure,
            fine_measure,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedAnchors {
    pub segno_measure: Option<u32>,
    pub coda_measure: Option<u32>,
    pub fine_measure: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnrolledMeasureStep {
    pub timeline_index: usize,
    pub measure_number: u32,
    pub repeat_pass: u32,
    pub active_volta_passes: Option<BTreeSet<u32>>,
    pub in_da_capo_or_dal_segno_pass: bool,
    pub entered_via: TransitionKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnrolledMeasureTimeline {
    pub steps: Vec<UnrolledMeasureStep>,
    pub termination_reason: TerminationReason,
    pub total_jump_count: usize,
}

impl UnrolledMeasureTimeline {
    pub fn measure_sequence(&self) -> Vec<u32> {
        self.steps.iter().map(|step| step.measure_number).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationUnrollError {
    EmptyScore,
    InvalidMaxUnrollSteps,
    InvalidMeasureNumber {
        measure: u32,
        total_measures: u32,
    },
    InvalidRepeatCount {
        measure: u32,
        total_passes: u32,
    },
    InvalidVoltaSpan {
        start_measure: u32,
        end_measure: u32,
    },
    OverlappingVoltaBrackets {
        first_end: u32,
        second_start: u32,
    },
    DuplicateAnchor {
        anchor: AnchorKind,
        first_measure: u32,
        duplicate_measure: u32,
    },
    MissingSegnoAnchor,
    MissingCodaAnchor,
    MissingToCodaMarker,
    MissingFineMarker,
    InfiniteLoopDetected {
        measure: u32,
        step_index: usize,
    },
    MaxUnrollStepsExceeded {
        max_steps: usize,
        current_measure: u32,
    },
}

impl fmt::Display for NavigationUnrollError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyScore => write!(f, "乐谱小节总数必须大于零"),
            Self::InvalidMaxUnrollSteps => write!(f, "最大展开步数上限必须大于零"),
            Self::InvalidMeasureNumber {
                measure,
                total_measures,
            } => write!(
                f,
                "小节编号 {} 超出乐谱有效范围（1..={}）",
                measure, total_measures
            ),
            Self::InvalidRepeatCount {
                measure,
                total_passes,
            } => write!(
                f,
                "第 {} 小节的反复总遍数 {} 无效，反复至少需要执行 2 遍",
                measure, total_passes
            ),
            Self::InvalidVoltaSpan {
                start_measure,
                end_measure,
            } => write!(
                f,
                "房子记号范围 {}..={} 无效或未配置有效遍次",
                start_measure, end_measure
            ),
            Self::OverlappingVoltaBrackets {
                first_end,
                second_start,
            } => write!(
                f,
                "房子记号区间发生重叠：前段结束小节 {} 与后段起始小节 {} 冲突",
                first_end, second_start
            ),
            Self::DuplicateAnchor {
                anchor,
                first_measure,
                duplicate_measure,
            } => write!(
                f,
                "乐谱重复定义了唯一{}：首次出现在第 {} 小节，重复出现在第 {} 小节",
                anchor.label_zh(),
                first_measure,
                duplicate_measure
            ),
            Self::MissingSegnoAnchor => {
                write!(f, "存在 D.S. 跳转指令但乐谱缺失 Segno 记号锚点")
            }
            Self::MissingCodaAnchor => {
                write!(f, "存在 al Coda 跳转指令但乐谱缺失 Coda 目标锚点")
            }
            Self::MissingToCodaMarker => {
                write!(f, "存在 al Coda 跳转指令但乐谱缺失 To Coda 出口标记")
            }
            Self::MissingFineMarker => {
                write!(f, "存在 al Fine 跳转指令但乐谱缺失 Fine 终止标记")
            }
            Self::InfiniteLoopDetected {
                measure,
                step_index,
            } => write!(
                f,
                "检测到乐谱导航死循环：在第 {} 步重复进入完全相同的状态（第 {} 小节）",
                step_index, measure
            ),
            Self::MaxUnrollStepsExceeded {
                max_steps,
                current_measure,
            } => write!(
                f,
                "乐谱播放展开步数超出安全上限（上限 {} 步，当前停在第 {} 小节）",
                max_steps, current_measure
            ),
        }
    }
}

impl std::error::Error for NavigationUnrollError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum DaCapoPhase {
    Normal,
    AfterJump { seek_fine: bool, seek_coda: bool },
}

impl DaCapoPhase {
    fn is_after_jump(self) -> bool {
        match self {
            Self::Normal => false,
            Self::AfterJump { .. } => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ExecutionState {
    measure: u32,
    phase: DaCapoPhase,
    repeat_passes: BTreeMap<u32, u32>,
    consumed_jumps: BTreeSet<u32>,
}

pub fn default_max_unroll_steps() -> usize {
    4096
}

fn current_repeat_pass(repeat_passes: &BTreeMap<u32, u32>, repeat_start: u32) -> u32 {
    match repeat_passes.get(&repeat_start) {
        Some(&pass) => pass,
        None => 1,
    }
}

fn find_repeat_start(spec: &ScoreNavigationSpec, measure: u32) -> u32 {
    let mut anchor = 1;
    for (&m, mark) in spec.marks.range(..=measure) {
        if mark.start_repeat {
            anchor = m;
        }
    }
    anchor
}

fn find_volta_for_measure(spec: &ScoreNavigationSpec, measure: u32) -> Option<&VoltaBracket> {
    spec.voltas
        .iter()
        .find(|volta| volta.contains_measure(measure))
}

fn should_skip_volta(
    volta: &VoltaBracket,
    current_pass: u32,
    phase: DaCapoPhase,
    policy: PlayRepeatsOnDaCapo,
) -> bool {
    if phase.is_after_jump() && policy == PlayRepeatsOnDaCapo::IgnoreInternalRepeats {
        !volta.is_open_ending
    } else {
        !volta.passes.contains(&current_pass)
    }
}

pub fn unroll_score_navigation(
    spec: &ScoreNavigationSpec,
) -> Result<UnrolledMeasureTimeline, NavigationUnrollError> {
    let anchors = spec.validate()?;

    let mut current_measure: u32 = 1;
    let mut phase = DaCapoPhase::Normal;
    let mut repeat_passes: BTreeMap<u32, u32> = BTreeMap::new();
    let mut consumed_jumps: BTreeSet<u32> = BTreeSet::new();
    let mut visited_states: BTreeSet<ExecutionState> = BTreeSet::new();
    let mut steps: Vec<UnrolledMeasureStep> = Vec::new();
    let mut entered_via = TransitionKind::Sequential;
    let mut total_jump_count: usize = 0;

    while current_measure <= spec.total_measures {
        let mut skipped_volta = false;
        while current_measure <= spec.total_measures {
            if let Some(volta) = find_volta_for_measure(spec, current_measure) {
                if current_measure == volta.start_measure {
                    let repeat_start = find_repeat_start(spec, current_measure);
                    let current_pass = current_repeat_pass(&repeat_passes, repeat_start);
                    if should_skip_volta(volta, current_pass, phase, spec.da_capo_policy) {
                        current_measure = volta.end_measure.saturating_add(1);
                        skipped_volta = true;
                        continue;
                    }
                }
            }
            break;
        }

        if current_measure > spec.total_measures {
            break;
        }

        if skipped_volta {
            entered_via = TransitionKind::VoltaSkip;
        }

        let state = ExecutionState {
            measure: current_measure,
            phase,
            repeat_passes: repeat_passes.clone(),
            consumed_jumps: consumed_jumps.clone(),
        };
        if !visited_states.insert(state) {
            return Err(NavigationUnrollError::InfiniteLoopDetected {
                measure: current_measure,
                step_index: steps.len(),
            });
        }

        if steps.len() >= spec.max_unroll_steps {
            return Err(NavigationUnrollError::MaxUnrollStepsExceeded {
                max_steps: spec.max_unroll_steps,
                current_measure,
            });
        }

        let repeat_start = find_repeat_start(spec, current_measure);
        let current_pass = current_repeat_pass(&repeat_passes, repeat_start);
        let active_volta_passes =
            find_volta_for_measure(spec, current_measure).map(|v| v.passes.clone());

        steps.push(UnrolledMeasureStep {
            timeline_index: steps.len(),
            measure_number: current_measure,
            repeat_pass: current_pass,
            active_volta_passes,
            in_da_capo_or_dal_segno_pass: phase.is_after_jump(),
            entered_via,
        });

        let mark = spec.marks.get(&current_measure);

        if let Some(m) = mark {
            if let DaCapoPhase::AfterJump {
                seek_fine: true, ..
            } = phase
            {
                if m.fine {
                    return Ok(UnrolledMeasureTimeline {
                        steps,
                        termination_reason: TerminationReason::ReachedFine,
                        total_jump_count,
                    });
                }
            }

            if let DaCapoPhase::AfterJump {
                seek_coda: true, ..
            } = phase
            {
                if m.to_coda {
                    let coda_target = match anchors.coda_measure {
                        Some(target) => target,
                        None => return Err(NavigationUnrollError::MissingCodaAnchor),
                    };
                    current_measure = coda_target;
                    entered_via = TransitionKind::ToCodaJump;
                    total_jump_count += 1;
                    continue;
                }
            }

            let allow_internal_repeat = !phase.is_after_jump()
                || spec.da_capo_policy == PlayRepeatsOnDaCapo::HonorInternalRepeats;
            if allow_internal_repeat {
                if let Some(total_passes) = m.end_repeat_total_passes {
                    if current_pass < total_passes {
                        repeat_passes.insert(repeat_start, current_pass + 1);
                        current_measure = repeat_start;
                        entered_via = TransitionKind::RepeatBackJump;
                        total_jump_count += 1;
                        continue;
                    }
                }
            }

            if let Some(directive) = m.jump_directive {
                let can_fire =
                    m.allow_repeat_jump_directive || !consumed_jumps.contains(&current_measure);
                if can_fire {
                    if !m.allow_repeat_jump_directive {
                        consumed_jumps.insert(current_measure);
                    }
                    if spec.da_capo_policy == PlayRepeatsOnDaCapo::HonorInternalRepeats {
                        repeat_passes.clear();
                    }
                    let (target_measure, next_phase, transition) = match directive {
                        JumpDirective::DaCapo => (
                            1,
                            DaCapoPhase::AfterJump {
                                seek_fine: false,
                                seek_coda: false,
                            },
                            TransitionKind::DaCapoJump,
                        ),
                        JumpDirective::DaCapoAlFine => (
                            1,
                            DaCapoPhase::AfterJump {
                                seek_fine: true,
                                seek_coda: false,
                            },
                            TransitionKind::DaCapoJump,
                        ),
                        JumpDirective::DaCapoAlCoda => (
                            1,
                            DaCapoPhase::AfterJump {
                                seek_fine: false,
                                seek_coda: true,
                            },
                            TransitionKind::DaCapoJump,
                        ),
                        JumpDirective::DalSegno => {
                            let target = match anchors.segno_measure {
                                Some(segno) => segno,
                                None => return Err(NavigationUnrollError::MissingSegnoAnchor),
                            };
                            (
                                target,
                                DaCapoPhase::AfterJump {
                                    seek_fine: false,
                                    seek_coda: false,
                                },
                                TransitionKind::DalSegnoJump,
                            )
                        }
                        JumpDirective::DalSegnoAlFine => {
                            let target = match anchors.segno_measure {
                                Some(segno) => segno,
                                None => return Err(NavigationUnrollError::MissingSegnoAnchor),
                            };
                            (
                                target,
                                DaCapoPhase::AfterJump {
                                    seek_fine: true,
                                    seek_coda: false,
                                },
                                TransitionKind::DalSegnoJump,
                            )
                        }
                        JumpDirective::DalSegnoAlCoda => {
                            let target = match anchors.segno_measure {
                                Some(segno) => segno,
                                None => return Err(NavigationUnrollError::MissingSegnoAnchor),
                            };
                            (
                                target,
                                DaCapoPhase::AfterJump {
                                    seek_fine: false,
                                    seek_coda: true,
                                },
                                TransitionKind::DalSegnoJump,
                            )
                        }
                    };
                    phase = next_phase;
                    current_measure = target_measure;
                    entered_via = transition;
                    total_jump_count += 1;
                    continue;
                }
            }
        }

        current_measure += 1;
        entered_via = TransitionKind::Sequential;
    }

    Ok(UnrolledMeasureTimeline {
        steps,
        termination_reason: TerminationReason::ReachedScoreEnd,
        total_jump_count,
    })
}

#[cfg(test)]
mod tests;
