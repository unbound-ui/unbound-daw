use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_EXPANSION_STEPS: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepeatJumpSpecError {
    EmptyMeasureSequence,
    InvalidMaxExpansionSteps {
        limit: usize,
    },
    OutOfRangeMeasure {
        measure: u32,
        total: u32,
    },
    MismatchedMeasureKey {
        key: u32,
        measure: u32,
    },
    InvalidRepeatCount {
        measure: u32,
        passes: u8,
    },
    NestedRepeatNotAllowed {
        measure: u32,
    },
    UnclosedRepeatStart {
        measure: u32,
    },
    InvalidVoltaRange {
        start_measure: u32,
        end_measure: u32,
    },
    EmptyVoltaPasses {
        start_measure: u32,
        end_measure: u32,
    },
    ZeroVoltaPass {
        start_measure: u32,
        end_measure: u32,
    },
    OverlappingVoltaBracket {
        measure: u32,
        pass: u8,
    },
    DuplicateJumpAnchor {
        anchor: &'static str,
        measure: u32,
    },
    DuplicateToCoda {
        measure: u32,
    },
    MissingJumpAnchor {
        anchor: &'static str,
        measure: u32,
    },
    MissingToCoda {
        measure: u32,
    },
    InvalidJumpTargetOrder {
        from_measure: u32,
        target_measure: u32,
        directive: &'static str,
    },
    ExpansionStepLimitExceeded {
        limit: usize,
    },
}

impl fmt::Display for RepeatJumpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMeasureSequence => write!(f, "乐谱小节总数必须大于 0"),
            Self::InvalidMaxExpansionSteps { limit } => {
                write!(f, "最大展开步数上限无效（当前值：{limit}），必须大于 0")
            }
            Self::OutOfRangeMeasure { measure, total } => {
                write!(f, "小节号 {measure} 超出有效范围 1..={total}")
            }
            Self::MismatchedMeasureKey { key, measure } => {
                write!(f, "小节索引键 {key} 与标注小节号 {measure} 不一致")
            }
            Self::InvalidRepeatCount { measure, passes } => {
                write!(f, "小节 {measure} 的反复遍次 {passes} 无效，必须大于 0")
            }
            Self::NestedRepeatNotAllowed { measure } => {
                write!(f, "小节 {measure} 存在不支持的嵌套开始反复小节线")
            }
            Self::UnclosedRepeatStart { measure } => {
                write!(f, "小节 {measure} 的开始反复小节线缺少匹配的结束反复小节线")
            }
            Self::InvalidVoltaRange {
                start_measure,
                end_measure,
            } => write!(
                f,
                "跳房子区间 {start_measure}..={end_measure} 无效，起始小节不能大于结束小节"
            ),
            Self::EmptyVoltaPasses {
                start_measure,
                end_measure,
            } => write!(
                f,
                "跳房子区间 {start_measure}..={end_measure} 的适用遍次列表不能为空"
            ),
            Self::ZeroVoltaPass {
                start_measure,
                end_measure,
            } => write!(
                f,
                "跳房子区间 {start_measure}..={end_measure} 包含无效遍次 0"
            ),
            Self::OverlappingVoltaBracket { measure, pass } => {
                write!(f, "小节 {measure} 在第 {pass} 遍存在重叠的跳房子区间")
            }
            Self::DuplicateJumpAnchor { anchor, measure } => {
                write!(f, "跳转锚点 {anchor} 在小节 {measure} 重复定义")
            }
            Self::DuplicateToCoda { measure } => {
                write!(f, "跳转标记 To Coda 在小节 {measure} 重复定义")
            }
            Self::MissingJumpAnchor { anchor, measure } => {
                write!(f, "小节 {measure} 的跳转指令缺少目标锚点 {anchor}")
            }
            Self::MissingToCoda { measure } => {
                write!(f, "小节 {measure} 的跳转指令缺少 To Coda 标记")
            }
            Self::InvalidJumpTargetOrder {
                from_measure,
                target_measure,
                directive,
            } => write!(
                f,
                "小节 {from_measure} 的 {directive} 跳转目标小节 {target_measure} 不能位于跳转点之后"
            ),
            Self::ExpansionStepLimitExceeded { limit } => {
                write!(f, "演奏展开步数超过安全上限 {limit}，可能存在无限循环")
            }
        }
    }
}

impl Error for RepeatJumpSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JumpAnchorKind {
    Segno,
    Coda,
    Fine,
}

impl JumpAnchorKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Segno => "Segno",
            Self::Coda => "Coda",
            Self::Fine => "Fine",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JumpDirectiveKind {
    DaCapo,
    DaCapoAlFine,
    DaCapoAlCoda,
    DalSegno,
    DalSegnoAlFine,
    DalSegnoAlCoda,
    ToCoda,
}

impl JumpDirectiveKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::DaCapo => "D.C.",
            Self::DaCapoAlFine => "D.C. al Fine",
            Self::DaCapoAlCoda => "D.C. al Coda",
            Self::DalSegno => "D.S.",
            Self::DalSegnoAlFine => "D.S. al Fine",
            Self::DalSegnoAlCoda => "D.S. al Coda",
            Self::ToCoda => "To Coda",
        }
    }

    pub fn is_jump_back(self) -> bool {
        !matches!(self, Self::ToCoda)
    }

    pub fn uses_fine(self) -> bool {
        matches!(self, Self::DaCapoAlFine | Self::DalSegnoAlFine)
    }

    pub fn uses_coda(self) -> bool {
        matches!(self, Self::DaCapoAlCoda | Self::DalSegnoAlCoda)
    }

    pub fn uses_segno(self) -> bool {
        matches!(
            self,
            Self::DalSegno | Self::DalSegnoAlFine | Self::DalSegnoAlCoda
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JumpRepeatPolicy {
    #[default]
    SkipRepeatsOnJump,
    HonorRepeatsOnJump,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaBracketSpec {
    pub start_measure: u32,
    pub end_measure: u32,
    pub passes: BTreeSet<u8>,
    pub label: String,
}

impl VoltaBracketSpec {
    pub fn new(start_measure: u32, end_measure: u32, passes: BTreeSet<u8>) -> Self {
        let label = Self::format_label(&passes);
        Self {
            start_measure,
            end_measure,
            passes,
            label,
        }
    }

    pub fn format_label(passes: &BTreeSet<u8>) -> String {
        let mut parts = Vec::new();
        for pass in passes {
            parts.push(format!("{pass}."));
        }
        parts.join(" ")
    }

    pub fn covers(&self, measure: u32) -> bool {
        measure >= self.start_measure && measure <= self.end_measure
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureRepeatAnnotation {
    pub measure: u32,
    pub starts_repeat: bool,
    pub end_repeat_passes: Option<u8>,
    pub anchors: BTreeSet<JumpAnchorKind>,
    pub jump_directive: Option<JumpDirectiveKind>,
}

impl MeasureRepeatAnnotation {
    pub fn new(measure: u32) -> Self {
        Self {
            measure,
            starts_repeat: false,
            end_repeat_passes: None,
            anchors: BTreeSet::new(),
            jump_directive: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatPairSpan {
    pub start_measure: u32,
    pub end_measure: u32,
    pub total_passes: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatVoltaValidationSummary {
    pub repeat_spans: Vec<RepeatPairSpan>,
    pub segno_measure: Option<u32>,
    pub coda_measure: Option<u32>,
    pub fine_measure: Option<u32>,
    pub to_coda_measure: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatVoltaJumpScoreSpec {
    pub total_measures: u32,
    pub measures: BTreeMap<u32, MeasureRepeatAnnotation>,
    pub voltas: Vec<VoltaBracketSpec>,
    pub jump_policy: JumpRepeatPolicy,
    pub max_expansion_steps: usize,
}

impl RepeatVoltaJumpScoreSpec {
    pub fn new(total_measures: u32) -> Self {
        Self {
            total_measures,
            measures: BTreeMap::new(),
            voltas: Vec::new(),
            jump_policy: JumpRepeatPolicy::SkipRepeatsOnJump,
            max_expansion_steps: DEFAULT_MAX_EXPANSION_STEPS,
        }
    }

    pub fn annotation_mut(&mut self, measure: u32) -> &mut MeasureRepeatAnnotation {
        self.measures
            .entry(measure)
            .or_insert_with(|| MeasureRepeatAnnotation::new(measure))
    }

    pub fn validate(&self) -> Result<RepeatVoltaValidationSummary, RepeatJumpSpecError> {
        if self.total_measures == 0 {
            return Err(RepeatJumpSpecError::EmptyMeasureSequence);
        }
        if self.max_expansion_steps == 0 {
            return Err(RepeatJumpSpecError::InvalidMaxExpansionSteps {
                limit: self.max_expansion_steps,
            });
        }

        for (&key, annotation) in &self.measures {
            if key != annotation.measure {
                return Err(RepeatJumpSpecError::MismatchedMeasureKey {
                    key,
                    measure: annotation.measure,
                });
            }
            if annotation.measure == 0 || annotation.measure > self.total_measures {
                return Err(RepeatJumpSpecError::OutOfRangeMeasure {
                    measure: annotation.measure,
                    total: self.total_measures,
                });
            }
        }

        let mut repeat_spans = Vec::new();
        let mut open_repeat_start: Option<u32> = None;
        let mut segno_measure: Option<u32> = None;
        let mut coda_measure: Option<u32> = None;
        let mut fine_measure: Option<u32> = None;
        let mut to_coda_measure: Option<u32> = None;

        for (&measure, annotation) in &self.measures {
            if let Some(passes) = annotation.end_repeat_passes {
                if passes == 0 {
                    return Err(RepeatJumpSpecError::InvalidRepeatCount { measure, passes });
                }
                let start_measure = open_repeat_start.take().unwrap_or(1);
                repeat_spans.push(RepeatPairSpan {
                    start_measure,
                    end_measure: measure,
                    total_passes: passes,
                });
            }

            if annotation.starts_repeat {
                if open_repeat_start.is_some() {
                    return Err(RepeatJumpSpecError::NestedRepeatNotAllowed { measure });
                }
                open_repeat_start = Some(measure);
            }

            for &anchor in &annotation.anchors {
                let slot = match anchor {
                    JumpAnchorKind::Segno => &mut segno_measure,
                    JumpAnchorKind::Coda => &mut coda_measure,
                    JumpAnchorKind::Fine => &mut fine_measure,
                };
                if slot.is_some() {
                    return Err(RepeatJumpSpecError::DuplicateJumpAnchor {
                        anchor: anchor.display_name(),
                        measure,
                    });
                }
                *slot = Some(measure);
            }

            if matches!(annotation.jump_directive, Some(JumpDirectiveKind::ToCoda)) {
                if to_coda_measure.is_some() {
                    return Err(RepeatJumpSpecError::DuplicateToCoda { measure });
                }
                to_coda_measure = Some(measure);
            }
        }

        if let Some(measure) = open_repeat_start {
            return Err(RepeatJumpSpecError::UnclosedRepeatStart { measure });
        }

        let mut occupied_volta: BTreeSet<(u32, u8)> = BTreeSet::new();
        for volta in &self.voltas {
            if volta.start_measure == 0 || volta.start_measure > self.total_measures {
                return Err(RepeatJumpSpecError::OutOfRangeMeasure {
                    measure: volta.start_measure,
                    total: self.total_measures,
                });
            }
            if volta.end_measure == 0 || volta.end_measure > self.total_measures {
                return Err(RepeatJumpSpecError::OutOfRangeMeasure {
                    measure: volta.end_measure,
                    total: self.total_measures,
                });
            }
            if volta.start_measure > volta.end_measure {
                return Err(RepeatJumpSpecError::InvalidVoltaRange {
                    start_measure: volta.start_measure,
                    end_measure: volta.end_measure,
                });
            }
            if volta.passes.is_empty() {
                return Err(RepeatJumpSpecError::EmptyVoltaPasses {
                    start_measure: volta.start_measure,
                    end_measure: volta.end_measure,
                });
            }
            for &pass in &volta.passes {
                if pass == 0 {
                    return Err(RepeatJumpSpecError::ZeroVoltaPass {
                        start_measure: volta.start_measure,
                        end_measure: volta.end_measure,
                    });
                }
                for m in volta.start_measure..=volta.end_measure {
                    if !occupied_volta.insert((m, pass)) {
                        return Err(RepeatJumpSpecError::OverlappingVoltaBracket {
                            measure: m,
                            pass,
                        });
                    }
                }
            }
        }

        for (&measure, annotation) in &self.measures {
            let Some(directive) = annotation.jump_directive else {
                continue;
            };
            if directive.uses_fine() && fine_measure.is_none() {
                return Err(RepeatJumpSpecError::MissingJumpAnchor {
                    anchor: JumpAnchorKind::Fine.display_name(),
                    measure,
                });
            }
            if directive.uses_coda() {
                if to_coda_measure.is_none() {
                    return Err(RepeatJumpSpecError::MissingToCoda { measure });
                }
                if coda_measure.is_none() {
                    return Err(RepeatJumpSpecError::MissingJumpAnchor {
                        anchor: JumpAnchorKind::Coda.display_name(),
                        measure,
                    });
                }
            }
            if directive.uses_segno() {
                let Some(segno) = segno_measure else {
                    return Err(RepeatJumpSpecError::MissingJumpAnchor {
                        anchor: JumpAnchorKind::Segno.display_name(),
                        measure,
                    });
                };
                if segno > measure {
                    return Err(RepeatJumpSpecError::InvalidJumpTargetOrder {
                        from_measure: measure,
                        target_measure: segno,
                        directive: directive.display_name(),
                    });
                }
            }
        }

        Ok(RepeatVoltaValidationSummary {
            repeat_spans,
            segno_measure,
            coda_measure,
            fine_measure,
            to_coda_measure,
        })
    }

    pub fn expand_playback(&self) -> Result<PlaybackExpansionPlan, RepeatJumpSpecError> {
        let summary = self.validate()?;
        let mut repeat_by_end: BTreeMap<u32, RepeatPairSpan> = BTreeMap::new();
        for span in &summary.repeat_spans {
            repeat_by_end.insert(span.end_measure, span.clone());
        }

        let mut steps = Vec::new();
        let mut repeat_passes: BTreeMap<u32, u8> = BTreeMap::new();
        let mut jump_consumed: BTreeSet<u32> = BTreeSet::new();

        let mut current_measure: u32 = 1;
        let mut after_jump = false;
        let mut active_jump_mode: Option<JumpDirectiveKind> = None;
        let mut in_coda = false;
        let mut trailing_volta_pass: Option<u8> = None;
        let mut pending_event: Option<PlaybackTransitionEvent> = None;

        let mut total_repeat_jumps = 0usize;
        let mut total_volta_skips = 0usize;
        let mut stopped_at_fine = false;
        let mut entered_coda = false;

        while current_measure >= 1 && current_measure <= self.total_measures {
            let enclosing_span = summary
                .repeat_spans
                .iter()
                .find(|s| current_measure >= s.start_measure && current_measure <= s.end_measure);

            let covering_voltas: Vec<&VoltaBracketSpec> = self
                .voltas
                .iter()
                .filter(|v| v.covers(current_measure))
                .collect();

            let active_pass = if let Some(span) = enclosing_span {
                if after_jump && self.jump_policy == JumpRepeatPolicy::SkipRepeatsOnJump {
                    span.total_passes
                } else {
                    repeat_passes.get(&span.end_measure).copied().unwrap_or(1)
                }
            } else if !covering_voltas.is_empty() {
                if after_jump && self.jump_policy == JumpRepeatPolicy::SkipRepeatsOnJump {
                    trailing_volta_pass.unwrap_or_else(|| {
                        covering_voltas
                            .iter()
                            .flat_map(|v| v.passes.iter().copied())
                            .max()
                            .unwrap_or(1)
                    })
                } else {
                    trailing_volta_pass.unwrap_or(1)
                }
            } else {
                trailing_volta_pass = None;
                1
            };

            if !covering_voltas.is_empty() {
                let matched_volta = covering_voltas
                    .iter()
                    .find(|v| v.passes.contains(&active_pass));
                if matched_volta.is_none() {
                    total_volta_skips += 1;
                    pending_event = Some(PlaybackTransitionEvent::VoltaSkipped {
                        measure: current_measure,
                        pass: active_pass,
                    });
                    if let Some(span) = enclosing_span {
                        if current_measure == span.end_measure {
                            trailing_volta_pass = Some(active_pass);
                        }
                    }
                    current_measure += 1;
                    continue;
                }
            }

            if steps.len() >= self.max_expansion_steps {
                return Err(RepeatJumpSpecError::ExpansionStepLimitExceeded {
                    limit: self.max_expansion_steps,
                });
            }

            let active_volta_passes = if covering_voltas.is_empty() {
                None
            } else {
                covering_voltas
                    .iter()
                    .find(|v| v.passes.contains(&active_pass))
                    .map(|v| v.passes.clone())
            };

            steps.push(PlaybackStep {
                step_index: steps.len(),
                measure: current_measure,
                pass_in_repeat: active_pass,
                after_jump,
                in_coda,
                active_volta_passes,
                triggered_event: pending_event.take(),
            });

            if after_jump
                && active_jump_mode.is_some_and(JumpDirectiveKind::uses_fine)
                && summary.fine_measure == Some(current_measure)
            {
                if let Some(last) = steps.last_mut() {
                    last.triggered_event = Some(PlaybackTransitionEvent::StoppedAtFine {
                        measure: current_measure,
                    });
                }
                stopped_at_fine = true;
                break;
            }

            if after_jump
                && active_jump_mode.is_some_and(JumpDirectiveKind::uses_coda)
                && summary.to_coda_measure == Some(current_measure)
                && let Some(coda_measure) = summary.coda_measure
            {
                in_coda = true;
                entered_coda = true;
                trailing_volta_pass = None;
                pending_event = Some(PlaybackTransitionEvent::JumpToCoda {
                    from_measure: current_measure,
                    to_measure: coda_measure,
                });
                current_measure = coda_measure;
                continue;
            }

            if let Some(span) = repeat_by_end.get(&current_measure)
                && !(after_jump && self.jump_policy == JumpRepeatPolicy::SkipRepeatsOnJump)
            {
                let current_pass = repeat_passes.get(&span.end_measure).copied().unwrap_or(1);
                if current_pass < span.total_passes {
                    let next_pass = current_pass + 1;
                    repeat_passes.insert(span.end_measure, next_pass);
                    total_repeat_jumps += 1;
                    trailing_volta_pass = None;
                    pending_event = Some(PlaybackTransitionEvent::RepeatJumpBack {
                        from_measure: current_measure,
                        to_measure: span.start_measure,
                        next_pass,
                    });
                    current_measure = span.start_measure;
                    continue;
                }
                trailing_volta_pass = Some(current_pass);
            }

            if let Some(directive) = self
                .measures
                .get(&current_measure)
                .and_then(|m| m.jump_directive)
                && directive.is_jump_back()
                && jump_consumed.insert(current_measure)
            {
                after_jump = true;
                active_jump_mode = Some(directive);
                trailing_volta_pass = None;
                if self.jump_policy == JumpRepeatPolicy::HonorRepeatsOnJump {
                    repeat_passes.clear();
                }
                let target = if directive.uses_segno() {
                    summary.segno_measure.unwrap_or(1)
                } else {
                    1
                };
                pending_event = Some(if directive.uses_segno() {
                    PlaybackTransitionEvent::JumpToSegno {
                        from_measure: current_measure,
                        to_measure: target,
                        kind: directive,
                    }
                } else {
                    PlaybackTransitionEvent::JumpToStart {
                        from_measure: current_measure,
                        kind: directive,
                    }
                });
                current_measure = target;
                continue;
            }

            current_measure += 1;
        }

        let total_played_measures = steps.len();
        Ok(PlaybackExpansionPlan {
            steps,
            total_played_measures,
            total_repeat_jumps,
            total_volta_skips,
            stopped_at_fine,
            entered_coda,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackTransitionEvent {
    RepeatJumpBack {
        from_measure: u32,
        to_measure: u32,
        next_pass: u8,
    },
    VoltaSkipped {
        measure: u32,
        pass: u8,
    },
    JumpToStart {
        from_measure: u32,
        kind: JumpDirectiveKind,
    },
    JumpToSegno {
        from_measure: u32,
        to_measure: u32,
        kind: JumpDirectiveKind,
    },
    JumpToCoda {
        from_measure: u32,
        to_measure: u32,
    },
    StoppedAtFine {
        measure: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackStep {
    pub step_index: usize,
    pub measure: u32,
    pub pass_in_repeat: u8,
    pub after_jump: bool,
    pub in_coda: bool,
    pub active_volta_passes: Option<BTreeSet<u8>>,
    pub triggered_event: Option<PlaybackTransitionEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackExpansionPlan {
    pub steps: Vec<PlaybackStep>,
    pub total_played_measures: usize,
    pub total_repeat_jumps: usize,
    pub total_volta_skips: usize,
    pub stopped_at_fine: bool,
    pub entered_coda: bool,
}

impl PlaybackExpansionPlan {
    pub fn measure_order(&self) -> Vec<u32> {
        self.steps.iter().map(|s| s.measure).collect()
    }
}

#[cfg(test)]
mod tests;
