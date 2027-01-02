use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackJumpSpecError {
    EmptyScore,
    MeasureOutOfRange {
        measure: usize,
        total: usize,
    },
    DuplicateMarker {
        label: String,
        measure: usize,
    },
    UnmatchedRepeatEnd {
        measure: usize,
    },
    UnmatchedRepeatStart {
        measure: usize,
    },
    InvalidRepeatRange {
        start: usize,
        end: usize,
    },
    InvalidRepeatPlayCount {
        start: usize,
        end: usize,
        play_count: usize,
    },
    OverlappingRepeatSections {
        first_end: usize,
        second_start: usize,
    },
    EmptyVoltaPasses {
        start: usize,
        end: usize,
    },
    InvalidVoltaRange {
        start: usize,
        end: usize,
        total: usize,
    },
    VoltaPassOutOfBounds {
        start: usize,
        end: usize,
        pass: usize,
        max_pass: usize,
    },
    VoltaPassOverlap {
        pass: usize,
        first_start: usize,
        second_start: usize,
    },
    VoltaOutsideRepeat {
        start: usize,
        end: usize,
    },
    MissingSegnoTarget {
        jump_measure: usize,
    },
    MissingFineTarget {
        jump_measure: usize,
    },
    MissingCodaTarget {
        jump_measure: usize,
    },
    MissingToCodaMarker {
        jump_measure: usize,
    },
    ToCodaWithoutCoda {
        to_coda_measure: usize,
    },
    InvalidGuardLimit {
        limit: usize,
    },
    MaxExpandedMeasuresExceeded {
        limit: usize,
        produced: usize,
    },
}

impl fmt::Display for PlaybackJumpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyScore => write!(f, "乐谱总小节数必须大于零"),
            Self::MeasureOutOfRange { measure, total } => {
                write!(f, "小节号 {measure} 超出乐谱范围 1..={total}")
            }
            Self::DuplicateMarker { label, measure } => {
                write!(f, "记号「{label}」在小节 {measure} 重复定义")
            }
            Self::UnmatchedRepeatEnd { measure } => {
                write!(f, "小节 {measure} 的反复终止线缺少配对的反复起始线")
            }
            Self::UnmatchedRepeatStart { measure } => {
                write!(f, "小节 {measure} 的反复起始线缺少配对的反复终止线")
            }
            Self::InvalidRepeatRange { start, end } => {
                write!(f, "反复区间起止非法：{start}..={end}")
            }
            Self::InvalidRepeatPlayCount {
                start,
                end,
                play_count,
            } => {
                write!(
                    f,
                    "反复区间 {start}..={end} 的演奏次数必须至少为 2，当前为 {play_count}"
                )
            }
            Self::OverlappingRepeatSections {
                first_end,
                second_start,
            } => {
                write!(
                    f,
                    "反复区间存在重叠：前一段终止于小节 {first_end}，后一段起始于小节 {second_start}"
                )
            }
            Self::EmptyVoltaPasses { start, end } => {
                write!(f, "跳房子括号 {start}..={end} 的匹配遍次集合不能为空")
            }
            Self::InvalidVoltaRange { start, end, total } => {
                write!(f, "跳房子括号区间 {start}..={end} 超出乐谱范围 1..={total}")
            }
            Self::VoltaPassOutOfBounds {
                start,
                end,
                pass,
                max_pass,
            } => {
                write!(
                    f,
                    "跳房子括号 {start}..={end} 包含非法遍次 {pass}，合法范围为 1..={max_pass}"
                )
            }
            Self::VoltaPassOverlap {
                pass,
                first_start,
                second_start,
            } => {
                write!(
                    f,
                    "遍次 {pass} 存在多个重叠跳房子括号（起始小节 {first_start} 与 {second_start}）"
                )
            }
            Self::VoltaOutsideRepeat { start, end } => {
                write!(f, "跳房子括号 {start}..={end} 未归属于任何反复区间")
            }
            Self::MissingSegnoTarget { jump_measure } => {
                write!(f, "小节 {jump_measure} 的 D.S. 跳转指令缺少 Segno 记号")
            }
            Self::MissingFineTarget { jump_measure } => {
                write!(
                    f,
                    "小节 {jump_measure} 的 al Fine 跳转指令缺少 Fine 终止记号"
                )
            }
            Self::MissingCodaTarget { jump_measure } => {
                write!(
                    f,
                    "小节 {jump_measure} 的 al Coda 跳转指令缺少 Coda 起始记号"
                )
            }
            Self::MissingToCodaMarker { jump_measure } => {
                write!(
                    f,
                    "小节 {jump_measure} 的 al Coda 跳转指令缺少 To Coda 触发记号"
                )
            }
            Self::ToCodaWithoutCoda { to_coda_measure } => {
                write!(
                    f,
                    "小节 {to_coda_measure} 存在 To Coda 记号但缺少 Coda 目标小节"
                )
            }
            Self::InvalidGuardLimit { limit } => {
                write!(f, "最大展开小节护栏上限必须大于零，当前为 {limit}")
            }
            Self::MaxExpandedMeasuresExceeded { limit, produced } => {
                write!(
                    f,
                    "演奏展开小节数超出防死循环护栏上限（上限 {limit}，已展开 {produced}）"
                )
            }
        }
    }
}

impl Error for PlaybackJumpSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JumpDirectiveKind {
    DaCapo,
    DaCapoAlFine,
    DaCapoAlCoda,
    DalSegno,
    DalSegnoAlFine,
    DalSegnoAlCoda,
}

impl JumpDirectiveKind {
    pub fn target_is_segno(self) -> bool {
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
pub enum RepeatBarlineSide {
    Start,
    End { play_count: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawRepeatBarline {
    pub measure: usize,
    pub side: RepeatBarlineSide,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatBarline {
    pub start_measure: usize,
    pub end_measure: usize,
    pub play_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaBracket {
    pub start_measure: usize,
    pub end_measure: usize,
    pub passes: BTreeSet<usize>,
}

impl VoltaBracket {
    pub fn from_pass_slice(start_measure: usize, end_measure: usize, pass_list: &[usize]) -> Self {
        let mut passes = BTreeSet::new();
        for pass in pass_list {
            passes.insert(*pass);
        }
        Self {
            start_measure,
            end_measure,
            passes,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NavigationMarkers {
    pub segno_measure: Option<usize>,
    pub fine_measure: Option<usize>,
    pub to_coda_measure: Option<usize>,
    pub coda_measure: Option<usize>,
    pub jump_measure: Option<usize>,
    pub jump_kind: Option<JumpDirectiveKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpansionPolicy {
    pub ignore_repeats_after_jump: bool,
    pub max_expanded_measures: usize,
    pub implicit_start_at_first_measure: bool,
}

impl Default for ExpansionPolicy {
    fn default() -> Self {
        Self {
            ignore_repeats_after_jump: true,
            max_expanded_measures: 512,
            implicit_start_at_first_measure: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreJumpSpec {
    pub total_measures: usize,
    pub repeat_sections: Vec<RepeatBarline>,
    pub volta_brackets: Vec<VoltaBracket>,
    pub markers: NavigationMarkers,
    pub policy: ExpansionPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackPhase {
    Initial,
    RepeatPass(usize),
    PostJump,
    Coda,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackStep {
    pub sequence_index: usize,
    pub measure: usize,
    pub phase: PlaybackPhase,
    pub repeat_section_index: Option<usize>,
    pub volta_pass: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpansionReport {
    pub steps: Vec<PlaybackStep>,
    pub total_expanded: usize,
    pub triggered_jump: Option<JumpDirectiveKind>,
    pub triggered_to_coda: bool,
    pub stopped_at_fine: bool,
    pub repeat_jump_count: usize,
    pub ignored_repeat_after_jump_count: usize,
}

pub fn pair_repeat_barlines(
    total_measures: usize,
    marks: &[RawRepeatBarline],
    implicit_start_at_first_measure: bool,
) -> Result<Vec<RepeatBarline>, PlaybackJumpSpecError> {
    if total_measures == 0 {
        return Err(PlaybackJumpSpecError::EmptyScore);
    }

    let mut ordered: Vec<(usize, u8, usize)> = Vec::with_capacity(marks.len());
    for mark in marks {
        if mark.measure == 0 || mark.measure > total_measures {
            return Err(PlaybackJumpSpecError::MeasureOutOfRange {
                measure: mark.measure,
                total: total_measures,
            });
        }
        match mark.side {
            RepeatBarlineSide::Start => ordered.push((mark.measure, 0, 0)),
            RepeatBarlineSide::End { play_count } => ordered.push((mark.measure, 1, play_count)),
        }
    }
    ordered.sort_by_key(|item| (item.0, item.1));

    let mut result = Vec::new();
    let mut open_start: Option<usize> = None;

    for (measure, side_tag, play_count) in ordered {
        if side_tag == 0 {
            if let Some(prev_start) = open_start {
                return Err(PlaybackJumpSpecError::UnmatchedRepeatStart {
                    measure: prev_start,
                });
            }
            open_start = Some(measure);
        } else {
            let start = match open_start.take() {
                Some(s) => s,
                None => {
                    if implicit_start_at_first_measure && result.is_empty() {
                        1
                    } else {
                        return Err(PlaybackJumpSpecError::UnmatchedRepeatEnd { measure });
                    }
                }
            };
            if start > measure {
                return Err(PlaybackJumpSpecError::InvalidRepeatRange {
                    start,
                    end: measure,
                });
            }
            if play_count < 2 {
                return Err(PlaybackJumpSpecError::InvalidRepeatPlayCount {
                    start,
                    end: measure,
                    play_count,
                });
            }
            result.push(RepeatBarline {
                start_measure: start,
                end_measure: measure,
                play_count,
            });
        }
    }

    if let Some(remaining_start) = open_start {
        return Err(PlaybackJumpSpecError::UnmatchedRepeatStart {
            measure: remaining_start,
        });
    }

    Ok(result)
}

pub fn validate_volta_brackets(
    total_measures: usize,
    repeat_sections: &[RepeatBarline],
    brackets: &[VoltaBracket],
) -> Result<(), PlaybackJumpSpecError> {
    let mut pass_owner: BTreeMap<(usize, usize), usize> = BTreeMap::new();

    for bracket in brackets {
        if bracket.start_measure == 0
            || bracket.end_measure == 0
            || bracket.start_measure > bracket.end_measure
            || bracket.end_measure > total_measures
        {
            return Err(PlaybackJumpSpecError::InvalidVoltaRange {
                start: bracket.start_measure,
                end: bracket.end_measure,
                total: total_measures,
            });
        }
        if bracket.passes.is_empty() {
            return Err(PlaybackJumpSpecError::EmptyVoltaPasses {
                start: bracket.start_measure,
                end: bracket.end_measure,
            });
        }

        let owner_idx = repeat_sections.iter().position(|section| {
            bracket.start_measure >= section.start_measure
                && bracket.end_measure <= section.end_measure
        });
        let section_idx = match owner_idx {
            Some(idx) => idx,
            None => {
                return Err(PlaybackJumpSpecError::VoltaOutsideRepeat {
                    start: bracket.start_measure,
                    end: bracket.end_measure,
                });
            }
        };
        let section = &repeat_sections[section_idx];

        for pass in &bracket.passes {
            if *pass == 0 || *pass > section.play_count {
                return Err(PlaybackJumpSpecError::VoltaPassOutOfBounds {
                    start: bracket.start_measure,
                    end: bracket.end_measure,
                    pass: *pass,
                    max_pass: section.play_count,
                });
            }
            if let Some(first_start) =
                pass_owner.insert((section_idx, *pass), bracket.start_measure)
            {
                return Err(PlaybackJumpSpecError::VoltaPassOverlap {
                    pass: *pass,
                    first_start,
                    second_start: bracket.start_measure,
                });
            }
        }
    }

    Ok(())
}

impl ScoreJumpSpec {
    pub fn validate(&self) -> Result<(), PlaybackJumpSpecError> {
        if self.total_measures == 0 {
            return Err(PlaybackJumpSpecError::EmptyScore);
        }
        if self.policy.max_expanded_measures == 0 {
            return Err(PlaybackJumpSpecError::InvalidGuardLimit {
                limit: self.policy.max_expanded_measures,
            });
        }

        let mut prev_end: Option<usize> = None;
        for section in &self.repeat_sections {
            if section.start_measure == 0 || section.start_measure > self.total_measures {
                return Err(PlaybackJumpSpecError::MeasureOutOfRange {
                    measure: section.start_measure,
                    total: self.total_measures,
                });
            }
            if section.end_measure == 0 || section.end_measure > self.total_measures {
                return Err(PlaybackJumpSpecError::MeasureOutOfRange {
                    measure: section.end_measure,
                    total: self.total_measures,
                });
            }
            if section.start_measure > section.end_measure {
                return Err(PlaybackJumpSpecError::InvalidRepeatRange {
                    start: section.start_measure,
                    end: section.end_measure,
                });
            }
            if section.play_count < 2 {
                return Err(PlaybackJumpSpecError::InvalidRepeatPlayCount {
                    start: section.start_measure,
                    end: section.end_measure,
                    play_count: section.play_count,
                });
            }
            if let Some(end) = prev_end {
                if section.start_measure <= end {
                    return Err(PlaybackJumpSpecError::OverlappingRepeatSections {
                        first_end: end,
                        second_start: section.start_measure,
                    });
                }
            }
            prev_end = Some(section.end_measure);
        }

        validate_volta_brackets(
            self.total_measures,
            &self.repeat_sections,
            &self.volta_brackets,
        )?;

        self.validate_markers()?;
        Ok(())
    }

    fn validate_marker_measure(&self, measure: Option<usize>) -> Result<(), PlaybackJumpSpecError> {
        if let Some(m) = measure {
            if m == 0 || m > self.total_measures {
                return Err(PlaybackJumpSpecError::MeasureOutOfRange {
                    measure: m,
                    total: self.total_measures,
                });
            }
        }
        Ok(())
    }

    fn validate_markers(&self) -> Result<(), PlaybackJumpSpecError> {
        self.validate_marker_measure(self.markers.segno_measure)?;
        self.validate_marker_measure(self.markers.fine_measure)?;
        self.validate_marker_measure(self.markers.to_coda_measure)?;
        self.validate_marker_measure(self.markers.coda_measure)?;
        self.validate_marker_measure(self.markers.jump_measure)?;

        if let Some(to_coda) = self.markers.to_coda_measure {
            if self.markers.coda_measure.is_none() {
                return Err(PlaybackJumpSpecError::ToCodaWithoutCoda {
                    to_coda_measure: to_coda,
                });
            }
        }

        if let (Some(jump_measure), Some(kind)) =
            (self.markers.jump_measure, self.markers.jump_kind)
        {
            if kind.target_is_segno() && self.markers.segno_measure.is_none() {
                return Err(PlaybackJumpSpecError::MissingSegnoTarget { jump_measure });
            }
            if kind.requires_fine() && self.markers.fine_measure.is_none() {
                return Err(PlaybackJumpSpecError::MissingFineTarget { jump_measure });
            }
            if kind.requires_coda() {
                if self.markers.coda_measure.is_none() {
                    return Err(PlaybackJumpSpecError::MissingCodaTarget { jump_measure });
                }
                if self.markers.to_coda_measure.is_none() {
                    return Err(PlaybackJumpSpecError::MissingToCodaMarker { jump_measure });
                }
            }
        }

        Ok(())
    }

    fn volta_for_measure(&self, section_idx: usize, measure: usize) -> Option<&VoltaBracket> {
        let section = self.repeat_sections.get(section_idx)?;
        self.volta_brackets.iter().find(|bracket| {
            bracket.start_measure >= section.start_measure
                && bracket.end_measure <= section.end_measure
                && measure >= bracket.start_measure
                && measure <= bracket.end_measure
        })
    }

    pub fn expanded_measure_sequence(&self) -> Result<Vec<usize>, PlaybackJumpSpecError> {
        let report = self.expand()?;
        Ok(report.steps.into_iter().map(|step| step.measure).collect())
    }

    pub fn expand(&self) -> Result<ExpansionReport, PlaybackJumpSpecError> {
        self.validate()?;

        let mut steps = Vec::new();
        let mut cursor = 1usize;
        let mut in_post_jump = false;
        let mut in_coda = false;
        let mut jump_executed = false;
        let mut triggered_jump = None;
        let mut triggered_to_coda = false;
        let mut stopped_at_fine = false;
        let mut repeat_jump_count = 0usize;
        let mut ignored_repeat_after_jump_count = 0usize;

        let mut current_pass_by_section: BTreeMap<usize, usize> = BTreeMap::new();
        let mut repeat_completed_sections: BTreeSet<usize> = BTreeSet::new();

        while cursor <= self.total_measures {
            let section_idx = self
                .repeat_sections
                .iter()
                .position(|s| cursor >= s.start_measure && cursor <= s.end_measure);

            let repeats_enabled =
                !in_coda && (!in_post_jump || !self.policy.ignore_repeats_after_jump);
            let mut active_volta_pass = None;

            if let Some(sec_idx) = section_idx {
                let pass = *current_pass_by_section.get(&sec_idx).unwrap_or(&1);
                if let Some(volta) = self.volta_for_measure(sec_idx, cursor) {
                    if !volta.passes.contains(&pass) {
                        let next_cursor = volta.end_measure + 1;
                        let section = &self.repeat_sections[sec_idx];
                        if next_cursor > section.end_measure {
                            if repeats_enabled
                                && !repeat_completed_sections.contains(&sec_idx)
                                && pass < section.play_count
                            {
                                current_pass_by_section.insert(sec_idx, pass + 1);
                                repeat_jump_count += 1;
                                cursor = section.start_measure;
                                continue;
                            }
                            repeat_completed_sections.insert(sec_idx);
                        }
                        cursor = next_cursor;
                        continue;
                    }
                    active_volta_pass = Some(pass);
                }
            }

            if steps.len() >= self.policy.max_expanded_measures {
                return Err(PlaybackJumpSpecError::MaxExpandedMeasuresExceeded {
                    limit: self.policy.max_expanded_measures,
                    produced: steps.len() + 1,
                });
            }

            let phase = if in_coda {
                PlaybackPhase::Coda
            } else if in_post_jump {
                PlaybackPhase::PostJump
            } else if let Some(sec_idx) = section_idx {
                let pass = *current_pass_by_section.get(&sec_idx).unwrap_or(&1);
                if pass > 1 {
                    PlaybackPhase::RepeatPass(pass)
                } else {
                    PlaybackPhase::Initial
                }
            } else {
                PlaybackPhase::Initial
            };

            steps.push(PlaybackStep {
                sequence_index: steps.len(),
                measure: cursor,
                phase,
                repeat_section_index: section_idx,
                volta_pass: active_volta_pass,
            });

            if in_post_jump {
                if let (Some(kind), Some(fine_m)) =
                    (self.markers.jump_kind, self.markers.fine_measure)
                {
                    if kind.requires_fine() && cursor == fine_m {
                        stopped_at_fine = true;
                        break;
                    }
                }
                if let (Some(kind), Some(to_coda_m), Some(coda_m)) = (
                    self.markers.jump_kind,
                    self.markers.to_coda_measure,
                    self.markers.coda_measure,
                ) {
                    if kind.requires_coda() && !in_coda && cursor == to_coda_m {
                        triggered_to_coda = true;
                        in_coda = true;
                        cursor = coda_m;
                        continue;
                    }
                }
            }

            if !jump_executed {
                if let (Some(jump_m), Some(kind)) =
                    (self.markers.jump_measure, self.markers.jump_kind)
                {
                    if cursor == jump_m {
                        jump_executed = true;
                        in_post_jump = true;
                        triggered_jump = Some(kind);
                        if !self.policy.ignore_repeats_after_jump {
                            current_pass_by_section.clear();
                            repeat_completed_sections.clear();
                        }
                        cursor = if kind.target_is_segno() {
                            self.markers.segno_measure.unwrap_or(1)
                        } else {
                            1
                        };
                        continue;
                    }
                }
            }

            if let Some(sec_idx) = section_idx {
                let section = &self.repeat_sections[sec_idx];
                if cursor == section.end_measure {
                    let pass = *current_pass_by_section.get(&sec_idx).unwrap_or(&1);
                    let already_done = repeat_completed_sections.contains(&sec_idx);
                    if repeats_enabled && !already_done && pass < section.play_count {
                        current_pass_by_section.insert(sec_idx, pass + 1);
                        repeat_jump_count += 1;
                        cursor = section.start_measure;
                        continue;
                    } else if !repeats_enabled
                        && in_post_jump
                        && self.policy.ignore_repeats_after_jump
                    {
                        ignored_repeat_after_jump_count += 1;
                    }
                    repeat_completed_sections.insert(sec_idx);
                }
            }

            cursor += 1;
        }

        let total_expanded = steps.len();
        Ok(ExpansionReport {
            steps,
            total_expanded,
            triggered_jump,
            triggered_to_coda,
            stopped_at_fine,
            repeat_jump_count,
            ignored_repeat_after_jump_count,
        })
    }
}

#[cfg(test)]
mod tests;
