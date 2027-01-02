use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JumpMarkerKind {
    Segno,
    ToCoda,
    Coda,
    Fine,
}

impl JumpMarkerKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Segno => "Segno 记号",
            Self::ToCoda => "To Coda 跳出点",
            Self::Coda => "Coda 尾声起点",
            Self::Fine => "Fine 结束点",
        }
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatBarline {
    None,
    Start,
    End { repeat_count: u8 },
    StartAndEnd { repeat_count: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepeatJumpError {
    EmptyMeasureSequence,
    InvalidMeasureNumber {
        measure: u32,
        total_measures: u32,
    },
    InvalidMeasureRange {
        start: u32,
        end: u32,
    },
    InvalidRepeatCount {
        measure: u32,
        count: u8,
    },
    OverlappingRepeatSections {
        first_start: u32,
        second_start: u32,
    },
    VoltaOutsideRepeatSection {
        start: u32,
        end: u32,
    },
    VoltaEmptyPasses {
        start: u32,
        end: u32,
    },
    VoltaInvalidPassNumber {
        measure: u32,
        pass: u8,
        total_passes: u8,
    },
    VoltaConflict {
        measure: u32,
        pass: u8,
    },
    DuplicateMarker {
        kind: JumpMarkerKind,
        measure: u32,
    },
    MissingMarker {
        kind: JumpMarkerKind,
    },
    InvalidCodaOrder {
        to_coda_measure: u32,
        coda_measure: u32,
    },
    DuplicateJumpDirective {
        measure: u32,
    },
    ExpansionStepLimitExceeded {
        limit: usize,
    },
    InfiniteLoopDetected {
        measure: u32,
    },
}

impl fmt::Display for RepeatJumpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMeasureSequence => write!(f, "乐谱小节序列不能为空"),
            Self::InvalidMeasureNumber {
                measure,
                total_measures,
            } => write!(f, "小节号 {} 超出有效范围 1..={}", measure, total_measures),
            Self::InvalidMeasureRange { start, end } => {
                write!(f, "无效的小节范围 {}..={}", start, end)
            }
            Self::InvalidRepeatCount { measure, count } => {
                write!(f, "第 {} 小节的反复次数 {} 无效，至少为 2", measure, count)
            }
            Self::OverlappingRepeatSections {
                first_start,
                second_start,
            } => write!(
                f,
                "反复段落存在非法交叠（起始小节 {} 与 {}）",
                first_start, second_start
            ),
            Self::VoltaOutsideRepeatSection { start, end } => {
                write!(f, "跳房子括号 {}..={} 不在任何反复段落内", start, end)
            }
            Self::VoltaEmptyPasses { start, end } => {
                write!(f, "跳房子括号 {}..={} 未指定任何有效遍次", start, end)
            }
            Self::VoltaInvalidPassNumber {
                measure,
                pass,
                total_passes,
            } => write!(
                f,
                "第 {} 小节的跳房子遍次 {} 超出反复总遍次 1..={}",
                measure, pass, total_passes
            ),
            Self::VoltaConflict { measure, pass } => {
                write!(
                    f,
                    "第 {} 小节在第 {} 遍存在多个冲突的跳房子括号",
                    measure, pass
                )
            }
            Self::DuplicateMarker { kind, measure } => write!(
                f,
                "跳转标记「{}」重复定义（冲突小节 {}）",
                kind.display_name(),
                measure
            ),
            Self::MissingMarker { kind } => {
                write!(f, "缺少必需的跳转标记「{}」", kind.display_name())
            }
            Self::InvalidCodaOrder {
                to_coda_measure,
                coda_measure,
            } => write!(
                f,
                "To Coda 位置（第 {} 小节）必须早于 Coda 起点（第 {} 小节）",
                to_coda_measure, coda_measure
            ),
            Self::DuplicateJumpDirective { measure } => {
                write!(f, "第 {} 小节已存在跳转指令，不可重复添加", measure)
            }
            Self::ExpansionStepLimitExceeded { limit } => {
                write!(f, "展开后的播放小节数超过上限 {}", limit)
            }
            Self::InfiniteLoopDetected { measure } => {
                write!(f, "在第 {} 小节检测到死循环，已中止展开", measure)
            }
        }
    }
}

impl std::error::Error for RepeatJumpError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatSectionSpec {
    pub start_measure: u32,
    pub end_measure: u32,
    pub total_passes: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaBracketSpec {
    pub start_measure: u32,
    pub end_measure: u32,
    pub passes: BTreeSet<u8>,
    pub label: String,
    pub is_open_ended: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JumpDirectiveSpec {
    pub trigger_measure: u32,
    pub kind: JumpDirectiveKind,
    pub skip_repeats_after_jump: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreRepeatTimelineSpec {
    pub total_measures: u32,
    pub repeat_sections: Vec<RepeatSectionSpec>,
    pub volta_brackets: Vec<VoltaBracketSpec>,
    pub markers: BTreeMap<JumpMarkerKind, u32>,
    pub jump_directives: Vec<JumpDirectiveSpec>,
    pub max_expanded_steps: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedMeasureStep {
    pub playback_index: usize,
    pub measure_number: u32,
    pub pass_number: u8,
    pub after_jump: bool,
    pub in_coda: bool,
    pub volta_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackExpansionPlan {
    pub steps: Vec<ExpandedMeasureStep>,
    pub total_expanded_measures: usize,
    pub jump_count: usize,
    pub repeat_count: usize,
    pub coda_entered: bool,
    pub stopped_at_fine: bool,
}

pub fn format_volta_label(passes: &BTreeSet<u8>, is_open_ended: bool) -> String {
    let items: Vec<String> = passes.iter().map(|p| p.to_string()).collect();
    if items.is_empty() {
        return String::new();
    }
    let joined = items.join(", ");
    if is_open_ended {
        format!("{}.", joined)
    } else {
        format!("{}.", joined)
    }
}

pub fn compute_expanded_duration_ticks(
    plan: &PlaybackExpansionPlan,
    measure_ticks: &BTreeMap<u32, u64>,
    default_ticks: u64,
) -> u64 {
    let mut total: u64 = 0;
    for step in &plan.steps {
        let ticks = measure_ticks
            .get(&step.measure_number)
            .copied()
            .unwrap_or(default_ticks);
        total = total.saturating_add(ticks);
    }
    total
}

impl ScoreRepeatTimelineSpec {
    pub fn new(total_measures: u32) -> Result<Self, RepeatJumpError> {
        if total_measures == 0 {
            return Err(RepeatJumpError::EmptyMeasureSequence);
        }
        Ok(Self {
            total_measures,
            repeat_sections: Vec::new(),
            volta_brackets: Vec::new(),
            markers: BTreeMap::new(),
            jump_directives: Vec::new(),
            max_expanded_steps: 4096,
        })
    }

    pub fn add_repeat_section(
        &mut self,
        start_measure: u32,
        end_measure: u32,
        total_passes: u8,
    ) -> Result<(), RepeatJumpError> {
        self.check_measure_range(start_measure, end_measure)?;
        if total_passes < 2 {
            return Err(RepeatJumpError::InvalidRepeatCount {
                measure: end_measure,
                count: total_passes,
            });
        }
        self.repeat_sections.push(RepeatSectionSpec {
            start_measure,
            end_measure,
            total_passes,
        });
        Ok(())
    }

    pub fn add_volta_bracket(
        &mut self,
        start_measure: u32,
        end_measure: u32,
        passes: BTreeSet<u8>,
        label: String,
        is_open_ended: bool,
    ) -> Result<(), RepeatJumpError> {
        self.check_measure_range(start_measure, end_measure)?;
        if passes.is_empty() {
            return Err(RepeatJumpError::VoltaEmptyPasses {
                start: start_measure,
                end: end_measure,
            });
        }
        let resolved_label = if label.is_empty() {
            format_volta_label(&passes, is_open_ended)
        } else {
            label
        };
        self.volta_brackets.push(VoltaBracketSpec {
            start_measure,
            end_measure,
            passes,
            label: resolved_label,
            is_open_ended,
        });
        Ok(())
    }

    pub fn set_marker(
        &mut self,
        kind: JumpMarkerKind,
        measure: u32,
    ) -> Result<(), RepeatJumpError> {
        self.check_measure(measure)?;
        if self.markers.contains_key(&kind) {
            return Err(RepeatJumpError::DuplicateMarker { kind, measure });
        }
        self.markers.insert(kind, measure);
        Ok(())
    }

    pub fn add_jump_directive(
        &mut self,
        trigger_measure: u32,
        kind: JumpDirectiveKind,
        skip_repeats_after_jump: bool,
    ) -> Result<(), RepeatJumpError> {
        self.check_measure(trigger_measure)?;
        if self
            .jump_directives
            .iter()
            .any(|d| d.trigger_measure == trigger_measure)
        {
            return Err(RepeatJumpError::DuplicateJumpDirective {
                measure: trigger_measure,
            });
        }
        self.jump_directives.push(JumpDirectiveSpec {
            trigger_measure,
            kind,
            skip_repeats_after_jump,
        });
        Ok(())
    }

    fn check_measure(&self, measure: u32) -> Result<(), RepeatJumpError> {
        if measure == 0 || measure > self.total_measures {
            return Err(RepeatJumpError::InvalidMeasureNumber {
                measure,
                total_measures: self.total_measures,
            });
        }
        Ok(())
    }

    fn check_measure_range(&self, start: u32, end: u32) -> Result<(), RepeatJumpError> {
        if start == 0 || end == 0 || start > end || end > self.total_measures {
            return Err(RepeatJumpError::InvalidMeasureRange { start, end });
        }
        Ok(())
    }

    fn find_containing_repeat(&self, start: u32, end: u32) -> Option<(usize, &RepeatSectionSpec)> {
        let mut best: Option<(usize, &RepeatSectionSpec)> = None;
        for (idx, sec) in self.repeat_sections.iter().enumerate() {
            if sec.start_measure <= start && end <= sec.end_measure {
                match best {
                    None => best = Some((idx, sec)),
                    Some((_, prev)) => {
                        let prev_span = prev.end_measure.saturating_sub(prev.start_measure);
                        let cur_span = sec.end_measure.saturating_sub(sec.start_measure);
                        if cur_span < prev_span {
                            best = Some((idx, sec));
                        }
                    }
                }
            }
        }
        best
    }

    pub fn validate(&self) -> Result<(), RepeatJumpError> {
        if self.total_measures == 0 {
            return Err(RepeatJumpError::EmptyMeasureSequence);
        }
        for sec in &self.repeat_sections {
            self.check_measure_range(sec.start_measure, sec.end_measure)?;
            if sec.total_passes < 2 {
                return Err(RepeatJumpError::InvalidRepeatCount {
                    measure: sec.end_measure,
                    count: sec.total_passes,
                });
            }
        }
        for i in 0..self.repeat_sections.len() {
            for j in (i + 1)..self.repeat_sections.len() {
                let a = &self.repeat_sections[i];
                let b = &self.repeat_sections[j];
                let disjoint = a.end_measure < b.start_measure || b.end_measure < a.start_measure;
                let a_in_b = b.start_measure <= a.start_measure && a.end_measure <= b.end_measure;
                let b_in_a = a.start_measure <= b.start_measure && b.end_measure <= a.end_measure;
                if !disjoint && !a_in_b && !b_in_a {
                    return Err(RepeatJumpError::OverlappingRepeatSections {
                        first_start: a.start_measure,
                        second_start: b.start_measure,
                    });
                }
            }
        }
        let mut occupied: BTreeMap<(u32, u8), bool> = BTreeMap::new();
        for volta in &self.volta_brackets {
            self.check_measure_range(volta.start_measure, volta.end_measure)?;
            if volta.passes.is_empty() {
                return Err(RepeatJumpError::VoltaEmptyPasses {
                    start: volta.start_measure,
                    end: volta.end_measure,
                });
            }
            let (_, sec) = self
                .find_containing_repeat(volta.start_measure, volta.end_measure)
                .ok_or(RepeatJumpError::VoltaOutsideRepeatSection {
                    start: volta.start_measure,
                    end: volta.end_measure,
                })?;
            for &pass in &volta.passes {
                if pass == 0 || pass > sec.total_passes {
                    return Err(RepeatJumpError::VoltaInvalidPassNumber {
                        measure: volta.start_measure,
                        pass,
                        total_passes: sec.total_passes,
                    });
                }
                for m in volta.start_measure..=volta.end_measure {
                    if occupied.contains_key(&(m, pass)) {
                        return Err(RepeatJumpError::VoltaConflict { measure: m, pass });
                    }
                    occupied.insert((m, pass), true);
                }
            }
        }
        for &m in self.markers.values() {
            self.check_measure(m)?;
        }
        if let (Some(&to_coda), Some(&coda)) = (
            self.markers.get(&JumpMarkerKind::ToCoda),
            self.markers.get(&JumpMarkerKind::Coda),
        ) {
            if to_coda >= coda {
                return Err(RepeatJumpError::InvalidCodaOrder {
                    to_coda_measure: to_coda,
                    coda_measure: coda,
                });
            }
        }
        for dir in &self.jump_directives {
            self.check_measure(dir.trigger_measure)?;
            match dir.kind {
                JumpDirectiveKind::DaCapo => {}
                JumpDirectiveKind::DaCapoAlFine => {
                    if !self.markers.contains_key(&JumpMarkerKind::Fine) {
                        return Err(RepeatJumpError::MissingMarker {
                            kind: JumpMarkerKind::Fine,
                        });
                    }
                }
                JumpDirectiveKind::DaCapoAlCoda => {
                    if !self.markers.contains_key(&JumpMarkerKind::ToCoda) {
                        return Err(RepeatJumpError::MissingMarker {
                            kind: JumpMarkerKind::ToCoda,
                        });
                    }
                    if !self.markers.contains_key(&JumpMarkerKind::Coda) {
                        return Err(RepeatJumpError::MissingMarker {
                            kind: JumpMarkerKind::Coda,
                        });
                    }
                }
                JumpDirectiveKind::DalSegno => {
                    if !self.markers.contains_key(&JumpMarkerKind::Segno) {
                        return Err(RepeatJumpError::MissingMarker {
                            kind: JumpMarkerKind::Segno,
                        });
                    }
                }
                JumpDirectiveKind::DalSegnoAlFine => {
                    if !self.markers.contains_key(&JumpMarkerKind::Segno) {
                        return Err(RepeatJumpError::MissingMarker {
                            kind: JumpMarkerKind::Segno,
                        });
                    }
                    if !self.markers.contains_key(&JumpMarkerKind::Fine) {
                        return Err(RepeatJumpError::MissingMarker {
                            kind: JumpMarkerKind::Fine,
                        });
                    }
                }
                JumpDirectiveKind::DalSegnoAlCoda => {
                    if !self.markers.contains_key(&JumpMarkerKind::Segno) {
                        return Err(RepeatJumpError::MissingMarker {
                            kind: JumpMarkerKind::Segno,
                        });
                    }
                    if !self.markers.contains_key(&JumpMarkerKind::ToCoda) {
                        return Err(RepeatJumpError::MissingMarker {
                            kind: JumpMarkerKind::ToCoda,
                        });
                    }
                    if !self.markers.contains_key(&JumpMarkerKind::Coda) {
                        return Err(RepeatJumpError::MissingMarker {
                            kind: JumpMarkerKind::Coda,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn measure_barline_map(&self) -> BTreeMap<u32, RepeatBarline> {
        let mut map: BTreeMap<u32, RepeatBarline> = BTreeMap::new();
        for m in 1..=self.total_measures {
            map.insert(m, RepeatBarline::None);
        }
        for sec in &self.repeat_sections {
            let start_entry = map
                .get(&sec.start_measure)
                .copied()
                .unwrap_or(RepeatBarline::None);
            let next_start = match start_entry {
                RepeatBarline::End { repeat_count } => RepeatBarline::StartAndEnd { repeat_count },
                RepeatBarline::StartAndEnd { repeat_count } => {
                    RepeatBarline::StartAndEnd { repeat_count }
                }
                _ => RepeatBarline::Start,
            };
            map.insert(sec.start_measure, next_start);

            let end_entry = map
                .get(&sec.end_measure)
                .copied()
                .unwrap_or(RepeatBarline::None);
            let next_end = match end_entry {
                RepeatBarline::Start => RepeatBarline::StartAndEnd {
                    repeat_count: sec.total_passes,
                },
                RepeatBarline::StartAndEnd { .. } => RepeatBarline::StartAndEnd {
                    repeat_count: sec.total_passes,
                },
                _ => RepeatBarline::End {
                    repeat_count: sec.total_passes,
                },
            };
            map.insert(sec.end_measure, next_end);
        }
        map
    }

    pub fn expand_playback_order(&self) -> Result<PlaybackExpansionPlan, RepeatJumpError> {
        self.validate()?;

        let mut directive_by_measure: BTreeMap<u32, JumpDirectiveSpec> = BTreeMap::new();
        for dir in &self.jump_directives {
            directive_by_measure.insert(dir.trigger_measure, *dir);
        }

        let mut section_pass: BTreeMap<usize, u8> = BTreeMap::new();
        for idx in 0..self.repeat_sections.len() {
            section_pass.insert(idx, 1);
        }

        let mut fired_directives: BTreeSet<u32> = BTreeSet::new();
        let mut steps: Vec<ExpandedMeasureStep> = Vec::new();
        let mut current: u32 = 1;
        let mut after_jump = false;
        let mut skip_repeats_now = false;
        let mut in_coda = false;
        let mut coda_entered = false;
        let mut stopped_at_fine = false;
        let mut jump_count: usize = 0;
        let mut repeat_count: usize = 0;
        let mut guard_counter: usize = 0;
        let guard_limit = self.max_expanded_steps.saturating_mul(4).saturating_add(64);

        while current >= 1 && current <= self.total_measures {
            guard_counter = guard_counter.saturating_add(1);
            if guard_counter > guard_limit {
                return Err(RepeatJumpError::InfiniteLoopDetected { measure: current });
            }

            let active_sec = self.find_containing_repeat(current, current);
            let current_pass = match active_sec {
                Some((idx, _)) => section_pass.get(&idx).copied().unwrap_or(1),
                None => 1,
            };

            let mut matched_volta: Option<&VoltaBracketSpec> = None;
            let mut covered_by_other_volta = false;
            for volta in &self.volta_brackets {
                if volta.start_measure <= current && current <= volta.end_measure {
                    if volta.passes.contains(&current_pass) {
                        matched_volta = Some(volta);
                        break;
                    }
                    covered_by_other_volta = true;
                }
            }

            if matched_volta.is_none() && covered_by_other_volta {
                current = current.saturating_add(1);
                continue;
            }

            if steps.len() >= self.max_expanded_steps {
                return Err(RepeatJumpError::ExpansionStepLimitExceeded {
                    limit: self.max_expanded_steps,
                });
            }

            steps.push(ExpandedMeasureStep {
                playback_index: steps.len(),
                measure_number: current,
                pass_number: current_pass,
                after_jump,
                in_coda,
                volta_label: matched_volta.map(|v| v.label.clone()),
            });

            if after_jump && !in_coda {
                if self.markers.get(&JumpMarkerKind::Fine) == Some(&current) {
                    stopped_at_fine = true;
                    break;
                }
                if self.markers.get(&JumpMarkerKind::ToCoda) == Some(&current) {
                    if let Some(&coda_start) = self.markers.get(&JumpMarkerKind::Coda) {
                        current = coda_start;
                        in_coda = true;
                        coda_entered = true;
                        jump_count = jump_count.saturating_add(1);
                        continue;
                    }
                }
            }

            if let Some(dir) = directive_by_measure.get(&current).copied() {
                if !fired_directives.contains(&current) {
                    fired_directives.insert(current);
                    let target = match dir.kind {
                        JumpDirectiveKind::DaCapo
                        | JumpDirectiveKind::DaCapoAlFine
                        | JumpDirectiveKind::DaCapoAlCoda => 1,
                        JumpDirectiveKind::DalSegno
                        | JumpDirectiveKind::DalSegnoAlFine
                        | JumpDirectiveKind::DalSegnoAlCoda => self
                            .markers
                            .get(&JumpMarkerKind::Segno)
                            .copied()
                            .unwrap_or(1),
                    };
                    after_jump = true;
                    skip_repeats_now = dir.skip_repeats_after_jump;
                    jump_count = jump_count.saturating_add(1);
                    if !skip_repeats_now {
                        for idx in 0..self.repeat_sections.len() {
                            section_pass.insert(idx, 1);
                        }
                    }
                    current = target;
                    continue;
                }
            }

            if !skip_repeats_now {
                if let Some((sec_idx, sec)) = active_sec {
                    if let Some(volta) = matched_volta {
                        if !volta.is_open_ended
                            && current == volta.end_measure
                            && current_pass < sec.total_passes
                        {
                            section_pass.insert(sec_idx, current_pass.saturating_add(1));
                            repeat_count = repeat_count.saturating_add(1);
                            current = sec.start_measure;
                            continue;
                        }
                    }
                    if current == sec.end_measure && current_pass < sec.total_passes {
                        section_pass.insert(sec_idx, current_pass.saturating_add(1));
                        repeat_count = repeat_count.saturating_add(1);
                        current = sec.start_measure;
                        continue;
                    }
                }
            }

            current = current.saturating_add(1);
        }

        let total_expanded_measures = steps.len();
        Ok(PlaybackExpansionPlan {
            steps,
            total_expanded_measures,
            jump_count,
            repeat_count,
            coda_entered,
            stopped_at_fine,
        })
    }
}

#[cfg(test)]
mod tests;
