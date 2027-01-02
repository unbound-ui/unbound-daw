use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_EXPANDED_MEASURES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScoreRepeatSpecError {
    EmptyMeasureCount,
    MeasureOutOfRange {
        measure: usize,
        total_measures: usize,
    },
    InvalidRepeatRange {
        start: usize,
        end: usize,
    },
    ZeroRepeatPassCount {
        measure: usize,
    },
    InvalidVoltaNumbers {
        start: usize,
        end: usize,
    },
    OverlappingVoltaBracket {
        first_end: usize,
        second_start: usize,
    },
    MissingSegnoMarker,
    MissingCodaMarker,
    MissingToCodaMarker,
    MissingFineMarker,
    DuplicateMarker {
        kind_label: String,
        measure: usize,
    },
    InvalidMarkerOrder {
        reason: String,
    },
    ExpansionLimitExceeded {
        max_steps: usize,
    },
    UnclosedJumpLoop {
        reason: String,
    },
}

impl fmt::Display for ScoreRepeatSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMeasureCount => write!(f, "小节总数必须大于零"),
            Self::MeasureOutOfRange {
                measure,
                total_measures,
            } => write!(f, "小节序号 {measure} 超出有效范围 1..={total_measures}"),
            Self::InvalidRepeatRange { start, end } => {
                write!(f, "反复区间起始小节 {start} 不能大于结束小节 {end}")
            }
            Self::ZeroRepeatPassCount { measure } => {
                write!(f, "第 {measure} 小节反复结束记号的反复次数至少为 2 次")
            }
            Self::InvalidVoltaNumbers { start, end } => {
                write!(
                    f,
                    "跳房子括号 {start}..={end} 的遍数编号集合不能为空且不能包含 0"
                )
            }
            Self::OverlappingVoltaBracket {
                first_end,
                second_start,
            } => write!(
                f,
                "跳房子括号存在重叠：前一段结束于第 {first_end} 小节，后一段起始于第 {second_start} 小节"
            ),
            Self::MissingSegnoMarker => write!(f, "使用 D.S. 跳转时缺少记号标记"),
            Self::MissingCodaMarker => write!(f, "使用尾声跳转时缺少尾声标记"),
            Self::MissingToCodaMarker => write!(f, "使用尾声跳转时缺少进入尾声标记"),
            Self::MissingFineMarker => write!(f, "使用 Fine 终止跳转时缺少 Fine 标记"),
            Self::DuplicateMarker {
                kind_label,
                measure,
            } => write!(f, "重复定义了{kind_label}标记（第 {measure} 小节）"),
            Self::InvalidMarkerOrder { reason } => write!(f, "导航标记顺序不合法：{reason}"),
            Self::ExpansionLimitExceeded { max_steps } => {
                write!(f, "展开后的播放小节数量超过上限 {max_steps}")
            }
            Self::UnclosedJumpLoop { reason } => write!(f, "检测到异常跳转循环：{reason}"),
        }
    }
}

impl Error for ScoreRepeatSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatBarlineKind {
    Start,
    End { passes: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepeatBarlineSpec {
    pub measure: usize,
    pub kind: RepeatBarlineKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaBracketSpec {
    pub start_measure: usize,
    pub end_measure: usize,
    pub pass_numbers: BTreeSet<u32>,
    pub label: String,
    pub closed_end: bool,
}

impl VoltaBracketSpec {
    pub fn new(
        start_measure: usize,
        end_measure: usize,
        pass_numbers: BTreeSet<u32>,
        closed_end: bool,
    ) -> Result<Self, ScoreRepeatSpecError> {
        if start_measure == 0 || end_measure == 0 || start_measure > end_measure {
            return Err(ScoreRepeatSpecError::InvalidRepeatRange {
                start: start_measure,
                end: end_measure,
            });
        }
        let label = ScoreRepeatLayoutSpec::format_volta_label(&pass_numbers)?;
        Ok(Self {
            start_measure,
            end_measure,
            pass_numbers,
            label,
            closed_end,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NavigationMarkerKind {
    Segno,
    Fine,
    ToCoda,
    Coda,
}

impl NavigationMarkerKind {
    pub fn chinese_label(self) -> &'static str {
        match self {
            Self::Segno => "记号",
            Self::Fine => "终止",
            Self::ToCoda => "进入尾声",
            Self::Coda => "尾声",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavigationMarkerSpec {
    pub measure: usize,
    pub kind: NavigationMarkerKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationJumpKind {
    DcAlFine,
    DcAlCoda,
    DsAlFine,
    DsAlCoda,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavigationJumpSpec {
    pub trigger_measure: usize,
    pub kind: NavigationJumpKind,
    pub honor_repeats_on_return: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreRepeatLayoutSpec {
    pub total_measures: usize,
    pub repeat_barlines: Vec<RepeatBarlineSpec>,
    pub volta_brackets: Vec<VoltaBracketSpec>,
    pub markers: Vec<NavigationMarkerSpec>,
    pub jump: Option<NavigationJumpSpec>,
    pub max_expanded_measures: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackSegmentRole {
    Linear,
    RepeatPass { pass_number: u32, total_passes: u32 },
    VoltaEnding { pass_number: u32, label: String },
    ReturnPass,
    CodaSection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedMeasureStep {
    pub step_index: usize,
    pub measure: usize,
    pub visit_count: u32,
    pub role: PlaybackSegmentRole,
    pub active_volta: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedPlaybackSequence {
    pub total_written_measures: usize,
    pub steps: Vec<ExpandedMeasureStep>,
    pub measure_visit_counts: BTreeMap<usize, u32>,
    pub jumped_to_coda: bool,
    pub stopped_at_fine: bool,
    pub jump_applied: Option<NavigationJumpKind>,
}

impl ExpandedPlaybackSequence {
    pub fn measure_order(&self) -> Vec<usize> {
        self.steps.iter().map(|step| step.measure).collect()
    }

    pub fn total_playback_measures(&self) -> usize {
        self.steps.len()
    }

    pub fn first_step_for_measure(&self, measure: usize) -> Option<usize> {
        self.steps
            .iter()
            .find(|step| step.measure == measure)
            .map(|step| step.step_index)
    }

    pub fn last_step_for_measure(&self, measure: usize) -> Option<usize> {
        self.steps
            .iter()
            .rev()
            .find(|step| step.measure == measure)
            .map(|step| step.step_index)
    }

    pub fn steps_for_measure(&self, measure: usize) -> Vec<&ExpandedMeasureStep> {
        self.steps
            .iter()
            .filter(|step| step.measure == measure)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaBracketSpan {
    pub start_measure: usize,
    pub end_measure: usize,
    pub label: String,
    pub closed_end: bool,
    pub hook_left: bool,
    pub hook_right: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RepeatSection {
    start_measure: usize,
    end_measure: usize,
    passes: u32,
}

impl ScoreRepeatLayoutSpec {
    pub fn new(total_measures: usize) -> Result<Self, ScoreRepeatSpecError> {
        if total_measures == 0 {
            return Err(ScoreRepeatSpecError::EmptyMeasureCount);
        }
        Ok(Self {
            total_measures,
            repeat_barlines: Vec::new(),
            volta_brackets: Vec::new(),
            markers: Vec::new(),
            jump: None,
            max_expanded_measures: DEFAULT_MAX_EXPANDED_MEASURES,
        })
    }

    pub fn format_volta_label(
        pass_numbers: &BTreeSet<u32>,
    ) -> Result<String, ScoreRepeatSpecError> {
        if pass_numbers.is_empty() || pass_numbers.contains(&0) {
            return Err(ScoreRepeatSpecError::InvalidVoltaNumbers { start: 0, end: 0 });
        }
        let formatted: Vec<String> = pass_numbers.iter().map(|n| format!("{n}.")).collect();
        Ok(formatted.join(" "))
    }

    pub fn validate(&self) -> Result<(), ScoreRepeatSpecError> {
        if self.total_measures == 0 {
            return Err(ScoreRepeatSpecError::EmptyMeasureCount);
        }
        if self.max_expanded_measures == 0 {
            return Err(ScoreRepeatSpecError::ExpansionLimitExceeded { max_steps: 0 });
        }

        for barline in &self.repeat_barlines {
            self.check_measure(barline.measure)?;
            if let RepeatBarlineKind::End { passes } = barline.kind
                && passes < 2
            {
                return Err(ScoreRepeatSpecError::ZeroRepeatPassCount {
                    measure: barline.measure,
                });
            }
        }

        let mut sorted_voltas: Vec<&VoltaBracketSpec> = self.volta_brackets.iter().collect();
        sorted_voltas.sort_by_key(|v| (v.start_measure, v.end_measure));
        for pair in sorted_voltas.iter() {
            self.check_measure(pair.start_measure)?;
            self.check_measure(pair.end_measure)?;
            if pair.start_measure > pair.end_measure {
                return Err(ScoreRepeatSpecError::InvalidRepeatRange {
                    start: pair.start_measure,
                    end: pair.end_measure,
                });
            }
            if pair.pass_numbers.is_empty() || pair.pass_numbers.contains(&0) {
                return Err(ScoreRepeatSpecError::InvalidVoltaNumbers {
                    start: pair.start_measure,
                    end: pair.end_measure,
                });
            }
        }
        for window in sorted_voltas.windows(2) {
            if window[0].end_measure >= window[1].start_measure {
                return Err(ScoreRepeatSpecError::OverlappingVoltaBracket {
                    first_end: window[0].end_measure,
                    second_start: window[1].start_measure,
                });
            }
        }

        let marker_map = self.collect_markers()?;
        if let Some(jump) = self.jump {
            self.check_measure(jump.trigger_measure)?;
            match jump.kind {
                NavigationJumpKind::DcAlFine => {
                    let fine = *marker_map
                        .get(&NavigationMarkerKind::Fine)
                        .ok_or(ScoreRepeatSpecError::MissingFineMarker)?;
                    if fine > jump.trigger_measure {
                        return Err(ScoreRepeatSpecError::InvalidMarkerOrder {
                            reason: format!(
                                "Fine 标记（第 {fine} 小节）不能位于 D.C. 触发小节（第 {} 小节）之后",
                                jump.trigger_measure
                            ),
                        });
                    }
                }
                NavigationJumpKind::DsAlFine => {
                    let segno = *marker_map
                        .get(&NavigationMarkerKind::Segno)
                        .ok_or(ScoreRepeatSpecError::MissingSegnoMarker)?;
                    let fine = *marker_map
                        .get(&NavigationMarkerKind::Fine)
                        .ok_or(ScoreRepeatSpecError::MissingFineMarker)?;
                    if segno > fine {
                        return Err(ScoreRepeatSpecError::InvalidMarkerOrder {
                            reason: format!(
                                "记号标记（第 {segno} 小节）不能位于 Fine 标记（第 {fine} 小节）之后"
                            ),
                        });
                    }
                    if fine > jump.trigger_measure {
                        return Err(ScoreRepeatSpecError::InvalidMarkerOrder {
                            reason: format!(
                                "Fine 标记（第 {fine} 小节）不能位于 D.S. 触发小节（第 {} 小节）之后",
                                jump.trigger_measure
                            ),
                        });
                    }
                }
                NavigationJumpKind::DcAlCoda => {
                    let to_coda = *marker_map
                        .get(&NavigationMarkerKind::ToCoda)
                        .ok_or(ScoreRepeatSpecError::MissingToCodaMarker)?;
                    let coda = *marker_map
                        .get(&NavigationMarkerKind::Coda)
                        .ok_or(ScoreRepeatSpecError::MissingCodaMarker)?;
                    if to_coda > jump.trigger_measure {
                        return Err(ScoreRepeatSpecError::InvalidMarkerOrder {
                            reason: format!(
                                "进入尾声标记（第 {to_coda} 小节）不能位于 D.C. 触发小节（第 {} 小节）之后",
                                jump.trigger_measure
                            ),
                        });
                    }
                    if coda <= jump.trigger_measure {
                        return Err(ScoreRepeatSpecError::InvalidMarkerOrder {
                            reason: format!(
                                "尾声标记（第 {coda} 小节）必须位于 D.C. 触发小节（第 {} 小节）之后",
                                jump.trigger_measure
                            ),
                        });
                    }
                }
                NavigationJumpKind::DsAlCoda => {
                    let segno = *marker_map
                        .get(&NavigationMarkerKind::Segno)
                        .ok_or(ScoreRepeatSpecError::MissingSegnoMarker)?;
                    let to_coda = *marker_map
                        .get(&NavigationMarkerKind::ToCoda)
                        .ok_or(ScoreRepeatSpecError::MissingToCodaMarker)?;
                    let coda = *marker_map
                        .get(&NavigationMarkerKind::Coda)
                        .ok_or(ScoreRepeatSpecError::MissingCodaMarker)?;
                    if segno > to_coda {
                        return Err(ScoreRepeatSpecError::InvalidMarkerOrder {
                            reason: format!(
                                "记号标记（第 {segno} 小节）不能位于进入尾声标记（第 {to_coda} 小节）之后"
                            ),
                        });
                    }
                    if to_coda > jump.trigger_measure {
                        return Err(ScoreRepeatSpecError::InvalidMarkerOrder {
                            reason: format!(
                                "进入尾声标记（第 {to_coda} 小节）不能位于 D.S. 触发小节（第 {} 小节）之后",
                                jump.trigger_measure
                            ),
                        });
                    }
                    if coda <= jump.trigger_measure {
                        return Err(ScoreRepeatSpecError::InvalidMarkerOrder {
                            reason: format!(
                                "尾声标记（第 {coda} 小节）必须位于 D.S. 触发小节（第 {} 小节）之后",
                                jump.trigger_measure
                            ),
                        });
                    }
                }
            }
        }

        let _ = self.build_repeat_sections()?;
        Ok(())
    }

    pub fn resolve_volta_spans(&self) -> Result<Vec<VoltaBracketSpan>, ScoreRepeatSpecError> {
        self.validate()?;
        let mut sorted: Vec<&VoltaBracketSpec> = self.volta_brackets.iter().collect();
        sorted.sort_by_key(|v| (v.start_measure, v.end_measure));
        let spans = sorted
            .into_iter()
            .map(|v| VoltaBracketSpan {
                start_measure: v.start_measure,
                end_measure: v.end_measure,
                label: v.label.clone(),
                closed_end: v.closed_end,
                hook_left: true,
                hook_right: v.closed_end,
            })
            .collect();
        Ok(spans)
    }

    pub fn expand_playback_sequence(
        &self,
    ) -> Result<ExpandedPlaybackSequence, ScoreRepeatSpecError> {
        self.validate()?;
        let marker_map = self.collect_markers()?;
        let repeat_sections = self.build_repeat_sections()?;
        let repeat_end_map: BTreeMap<usize, RepeatSection> = repeat_sections
            .iter()
            .map(|sec| (sec.end_measure, *sec))
            .collect();

        let mut sorted_voltas: Vec<&VoltaBracketSpec> = self.volta_brackets.iter().collect();
        sorted_voltas.sort_by_key(|v| (v.start_measure, v.end_measure));

        let volta_repeat_owner = self.map_voltas_to_repeat_ends(&sorted_voltas, &repeat_sections);

        let mut repeat_pass_counts: BTreeMap<usize, u32> = BTreeMap::new();
        let mut steps: Vec<ExpandedMeasureStep> = Vec::new();
        let mut measure_visit_counts: BTreeMap<usize, u32> = BTreeMap::new();

        let mut current: usize = 1;
        let mut returned_from_jump = false;
        let mut in_coda = false;
        let mut jumped_to_coda = false;
        let mut stopped_at_fine = false;
        let mut jump_applied: Option<NavigationJumpKind> = None;
        let mut guard_transitions: usize = 0;
        let max_transitions = self
            .max_expanded_measures
            .saturating_mul(4)
            .saturating_add(16);

        while current <= self.total_measures {
            guard_transitions = guard_transitions.saturating_add(1);
            if guard_transitions > max_transitions {
                return Err(ScoreRepeatSpecError::UnclosedJumpLoop {
                    reason: format!("状态转移次数超过安全上限 {max_transitions}"),
                });
            }

            let repeats_active = !in_coda
                && (!returned_from_jump
                    || self.jump.is_some_and(|jump| jump.honor_repeats_on_return));

            let matched_volta = sorted_voltas
                .iter()
                .copied()
                .find(|v| current >= v.start_measure && current <= v.end_measure);

            let mut active_volta_label: Option<String> = None;
            let mut active_pass_for_role: Option<(u32, u32)> = None;

            if let Some(volta) = matched_volta {
                let owner_end = volta_repeat_owner
                    .get(&(volta.start_measure, volta.end_measure))
                    .copied();
                let current_pass = if let Some(end_m) = owner_end {
                    let pass = *repeat_pass_counts.get(&end_m).unwrap_or(&1);
                    if let Some(sec) = repeat_end_map.get(&end_m) {
                        active_pass_for_role = Some((pass, sec.passes));
                    }
                    pass
                } else {
                    1
                };

                if repeats_active && !volta.pass_numbers.contains(&current_pass) {
                    current = volta.end_measure.saturating_add(1);
                    continue;
                }
                if !repeats_active {
                    let max_pass = volta.pass_numbers.iter().copied().max().unwrap_or(1);
                    let owner_passes = owner_end
                        .and_then(|end_m| repeat_end_map.get(&end_m))
                        .map(|sec| sec.passes)
                        .unwrap_or(1);
                    if !volta.pass_numbers.contains(&owner_passes) && max_pass < owner_passes {
                        current = volta.end_measure.saturating_add(1);
                        continue;
                    }
                }
                active_volta_label = Some(volta.label.clone());
            } else if repeats_active
                && let Some(sec) = repeat_sections
                    .iter()
                    .find(|s| current >= s.start_measure && current <= s.end_measure)
            {
                let pass = *repeat_pass_counts.get(&sec.end_measure).unwrap_or(&1);
                active_pass_for_role = Some((pass, sec.passes));
            }

            if steps.len() >= self.max_expanded_measures {
                return Err(ScoreRepeatSpecError::ExpansionLimitExceeded {
                    max_steps: self.max_expanded_measures,
                });
            }

            let count_entry = measure_visit_counts.entry(current).or_insert(0);
            *count_entry = count_entry.saturating_add(1);
            let visit_count = *count_entry;

            let role = if in_coda {
                PlaybackSegmentRole::CodaSection
            } else if let Some(ref label) = active_volta_label {
                let pass_number = active_pass_for_role.map(|(p, _)| p).unwrap_or(1);
                PlaybackSegmentRole::VoltaEnding {
                    pass_number,
                    label: label.clone(),
                }
            } else if returned_from_jump {
                PlaybackSegmentRole::ReturnPass
            } else if let Some((pass_number, total_passes)) = active_pass_for_role {
                PlaybackSegmentRole::RepeatPass {
                    pass_number,
                    total_passes,
                }
            } else {
                PlaybackSegmentRole::Linear
            };

            steps.push(ExpandedMeasureStep {
                step_index: steps.len(),
                measure: current,
                visit_count,
                role,
                active_volta: active_volta_label,
            });

            if returned_from_jump && !in_coda {
                if let Some(jump) = self.jump {
                    match jump.kind {
                        NavigationJumpKind::DcAlFine | NavigationJumpKind::DsAlFine => {
                            if let Some(&fine_measure) = marker_map.get(&NavigationMarkerKind::Fine)
                                && current == fine_measure
                            {
                                stopped_at_fine = true;
                                break;
                            }
                        }
                        NavigationJumpKind::DcAlCoda | NavigationJumpKind::DsAlCoda => {
                            if let Some(&to_coda_measure) =
                                marker_map.get(&NavigationMarkerKind::ToCoda)
                                && current == to_coda_measure
                                && let Some(&coda_measure) =
                                    marker_map.get(&NavigationMarkerKind::Coda)
                            {
                                in_coda = true;
                                jumped_to_coda = true;
                                current = coda_measure;
                                continue;
                            }
                        }
                    }
                }
            }

            if repeats_active && let Some(sec) = repeat_end_map.get(&current) {
                let pass = *repeat_pass_counts.get(&sec.end_measure).unwrap_or(&1);
                if pass < sec.passes {
                    repeat_pass_counts.insert(sec.end_measure, pass.saturating_add(1));
                    current = sec.start_measure;
                    continue;
                }
            }

            if !returned_from_jump
                && let Some(jump) = self.jump
                && current == jump.trigger_measure
            {
                returned_from_jump = true;
                jump_applied = Some(jump.kind);
                if jump.honor_repeats_on_return {
                    repeat_pass_counts.clear();
                }
                match jump.kind {
                    NavigationJumpKind::DcAlFine | NavigationJumpKind::DcAlCoda => {
                        current = 1;
                    }
                    NavigationJumpKind::DsAlFine | NavigationJumpKind::DsAlCoda => {
                        if let Some(&segno_measure) = marker_map.get(&NavigationMarkerKind::Segno) {
                            current = segno_measure;
                        } else {
                            return Err(ScoreRepeatSpecError::MissingSegnoMarker);
                        }
                    }
                }
                continue;
            }

            current = current.saturating_add(1);
        }

        Ok(ExpandedPlaybackSequence {
            total_written_measures: self.total_measures,
            steps,
            measure_visit_counts,
            jumped_to_coda,
            stopped_at_fine,
            jump_applied,
        })
    }

    fn check_measure(&self, measure: usize) -> Result<(), ScoreRepeatSpecError> {
        if measure == 0 || measure > self.total_measures {
            return Err(ScoreRepeatSpecError::MeasureOutOfRange {
                measure,
                total_measures: self.total_measures,
            });
        }
        Ok(())
    }

    fn collect_markers(
        &self,
    ) -> Result<BTreeMap<NavigationMarkerKind, usize>, ScoreRepeatSpecError> {
        let mut map = BTreeMap::new();
        for marker in &self.markers {
            self.check_measure(marker.measure)?;
            if map.insert(marker.kind, marker.measure).is_some() {
                return Err(ScoreRepeatSpecError::DuplicateMarker {
                    kind_label: marker.kind.chinese_label().to_string(),
                    measure: marker.measure,
                });
            }
        }
        Ok(map)
    }

    fn build_repeat_sections(&self) -> Result<Vec<RepeatSection>, ScoreRepeatSpecError> {
        let mut events = self.repeat_barlines.clone();
        events.sort_by_key(|barline| {
            let order = match barline.kind {
                RepeatBarlineKind::Start => 0u8,
                RepeatBarlineKind::End { .. } => 1u8,
            };
            (barline.measure, order)
        });

        let mut start_stack: Vec<usize> = Vec::new();
        let mut sections: Vec<RepeatSection> = Vec::new();

        for event in events {
            match event.kind {
                RepeatBarlineKind::Start => {
                    start_stack.push(event.measure);
                }
                RepeatBarlineKind::End { passes } => {
                    let start_measure = start_stack.pop().unwrap_or(1);
                    if start_measure > event.measure {
                        return Err(ScoreRepeatSpecError::InvalidRepeatRange {
                            start: start_measure,
                            end: event.measure,
                        });
                    }
                    sections.push(RepeatSection {
                        start_measure,
                        end_measure: event.measure,
                        passes,
                    });
                }
            }
        }

        sections.sort_by_key(|sec| (sec.end_measure, sec.start_measure));
        Ok(sections)
    }

    fn map_voltas_to_repeat_ends(
        &self,
        sorted_voltas: &[&VoltaBracketSpec],
        repeat_sections: &[RepeatSection],
    ) -> BTreeMap<(usize, usize), usize> {
        let mut owners = BTreeMap::new();
        let mut current_owner: Option<usize> = None;

        for volta in sorted_voltas {
            if let Some(sec) = repeat_sections.iter().find(|s| {
                s.end_measure >= volta.start_measure && s.end_measure <= volta.end_measure
            }) {
                current_owner = Some(sec.end_measure);
                owners.insert((volta.start_measure, volta.end_measure), sec.end_measure);
            } else if let Some(prev_end) = current_owner {
                owners.insert((volta.start_measure, volta.end_measure), prev_end);
            } else if let Some(sec) = repeat_sections
                .iter()
                .rev()
                .find(|s| s.end_measure < volta.start_measure)
            {
                current_owner = Some(sec.end_measure);
                owners.insert((volta.start_measure, volta.end_measure), sec.end_measure);
            }
        }

        owners
    }
}

#[cfg(test)]
mod tests;
