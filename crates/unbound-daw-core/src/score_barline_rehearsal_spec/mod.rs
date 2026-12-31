use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const SCORE_BARLINE_REHEARSAL_SPEC_KEY: &str = "score_barline_rehearsal_spec_v1";
pub const SCORE_BARLINE_REHEARSAL_SPEC_VERSION: u32 = 1;
pub const MAX_MEASURE_COUNT: u32 = 65_536;
pub const MAX_REPEAT_PASSES: u8 = 16;
pub const MAX_VOLTA_PASS: u8 = 16;
pub const MAX_PLAYBACK_STEPS: usize = 131_072;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarlineStyle {
    Regular,
    Double,
    Final,
    Dashed,
    Tick,
    Short,
    RepeatStart,
    RepeatEnd,
    RepeatBoth,
}

impl BarlineStyle {
    pub fn as_musicxml_style(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Double => "light-light",
            Self::Final => "light-heavy",
            Self::Dashed => "dashed",
            Self::Tick => "tick",
            Self::Short => "short",
            Self::RepeatStart => "heavy-light",
            Self::RepeatEnd => "light-heavy",
            Self::RepeatBoth => "heavy-heavy",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Regular => "普通小节线",
            Self::Double => "双小节线",
            Self::Final => "终止线",
            Self::Dashed => "虚线小节线",
            Self::Tick => "短竖线小节线",
            Self::Short => "短小节线",
            Self::RepeatStart => "反复开始记号",
            Self::RepeatEnd => "反复结束记号",
            Self::RepeatBoth => "双向反复记号",
        }
    }

    pub fn is_repeat_start(self) -> bool {
        matches!(self, Self::RepeatStart | Self::RepeatBoth)
    }

    pub fn is_repeat_end(self) -> bool {
        matches!(self, Self::RepeatEnd | Self::RepeatBoth)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarlineSpec {
    pub measure: u32,
    pub left_style: BarlineStyle,
    pub right_style: BarlineStyle,
    pub repeat_count: Option<u8>,
}

impl BarlineSpec {
    pub fn regular(measure: u32) -> Self {
        Self {
            measure,
            left_style: BarlineStyle::Regular,
            right_style: BarlineStyle::Regular,
            repeat_count: None,
        }
    }

    pub fn double_bar(measure: u32) -> Self {
        Self {
            measure,
            left_style: BarlineStyle::Regular,
            right_style: BarlineStyle::Double,
            repeat_count: None,
        }
    }

    pub fn final_bar(measure: u32) -> Self {
        Self {
            measure,
            left_style: BarlineStyle::Regular,
            right_style: BarlineStyle::Final,
            repeat_count: None,
        }
    }

    pub fn repeat_start(measure: u32) -> Self {
        Self {
            measure,
            left_style: BarlineStyle::RepeatStart,
            right_style: BarlineStyle::Regular,
            repeat_count: None,
        }
    }

    pub fn repeat_end(measure: u32, repeat_count: u8) -> Self {
        Self {
            measure,
            left_style: BarlineStyle::Regular,
            right_style: BarlineStyle::RepeatEnd,
            repeat_count: Some(repeat_count),
        }
    }

    pub fn repeat_both(measure: u32, repeat_count: u8) -> Self {
        Self {
            measure,
            left_style: BarlineStyle::RepeatStart,
            right_style: BarlineStyle::RepeatBoth,
            repeat_count: Some(repeat_count),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaEnding {
    pub id: u32,
    pub start_measure: u32,
    pub end_measure: u32,
    pub pass_numbers: BTreeSet<u8>,
    pub label: String,
    pub discontinue_open: bool,
}

impl VoltaEnding {
    pub fn new(
        id: u32,
        start_measure: u32,
        end_measure: u32,
        passes: &[u8],
        label: &str,
        discontinue_open: bool,
    ) -> Self {
        let mut pass_numbers = BTreeSet::new();
        for pass in passes {
            pass_numbers.insert(*pass);
        }
        Self {
            id,
            start_measure,
            end_measure,
            pass_numbers,
            label: label.to_owned(),
            discontinue_open,
        }
    }

    pub fn contains_measure(&self, measure: u32) -> bool {
        measure >= self.start_measure && measure <= self.end_measure
    }

    pub fn applies_to_pass(&self, pass: u8) -> bool {
        self.pass_numbers.contains(&pass)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationMarkerKind {
    Segno,
    Coda,
    Fine,
    DaCapo,
    DaCapoAlFine,
    DaCapoAlCoda,
    DalSegno,
    DalSegnoAlFine,
    DalSegnoAlCoda,
    ToCoda,
}

impl NavigationMarkerKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Segno => "记号",
            Self::Coda => "尾声记号",
            Self::Fine => "结束记号",
            Self::DaCapo => "从头反复",
            Self::DaCapoAlFine => "从头反复至结束",
            Self::DaCapoAlCoda => "从头反复至尾声",
            Self::DalSegno => "从记号反复",
            Self::DalSegnoAlFine => "从记号反复至结束",
            Self::DalSegnoAlCoda => "从记号反复至尾声",
            Self::ToCoda => "跳至尾声",
        }
    }

    pub fn is_jump(self) -> bool {
        matches!(
            self,
            Self::DaCapo
                | Self::DaCapoAlFine
                | Self::DaCapoAlCoda
                | Self::DalSegno
                | Self::DalSegnoAlFine
                | Self::DalSegnoAlCoda
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavigationMarker {
    pub measure: u32,
    pub kind: NavigationMarkerKind,
    pub symbol_id: u32,
    pub only_on_repeat: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RehearsalMarkStyle {
    Letter,
    Number,
    MeasureNumber,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RehearsalMark {
    pub measure: u32,
    pub label: String,
    pub style: RehearsalMarkStyle,
    pub enclosure_box: bool,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BarlineRehearsalError {
    InvalidMeasureCount {
        count: u32,
    },
    MeasureOutOfRange {
        measure: u32,
        total_measures: u32,
    },
    InvalidRepeatCount {
        measure: u32,
        count: u8,
    },
    InvalidVoltaRange {
        start_measure: u32,
        end_measure: u32,
    },
    EmptyVoltaPasses {
        start_measure: u32,
    },
    InvalidVoltaPass {
        start_measure: u32,
        pass: u8,
    },
    OverlappingVoltaEnding {
        first_measure: u32,
        second_measure: u32,
    },
    DuplicateRehearsalMark {
        measure: u32,
    },
    DuplicateRehearsalLabel {
        label: String,
    },
    EmptyRehearsalLabel {
        measure: u32,
    },
    MissingJumpTarget {
        kind: &'static str,
        measure: u32,
    },
    DuplicateNavigationAnchor {
        kind: &'static str,
        measure: u32,
    },
    PlaybackStepLimitExceeded {
        max_steps: usize,
    },
}

impl fmt::Display for BarlineRehearsalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMeasureCount { count } => {
                write!(
                    f,
                    "小节总数无效：{count}，允许范围为 1 至 {MAX_MEASURE_COUNT}"
                )
            }
            Self::MeasureOutOfRange {
                measure,
                total_measures,
            } => {
                write!(
                    f,
                    "小节号超出范围：第 {measure} 小节（总小节数：{total_measures}）"
                )
            }
            Self::InvalidRepeatCount { measure, count } => {
                write!(
                    f,
                    "第 {measure} 小节反复次数无效：{count}，允许范围为 2 至 {MAX_REPEAT_PASSES}"
                )
            }
            Self::InvalidVoltaRange {
                start_measure,
                end_measure,
            } => {
                write!(
                    f,
                    "反复房子区间无效：第 {start_measure} 至 {end_measure} 小节"
                )
            }
            Self::EmptyVoltaPasses { start_measure } => {
                write!(f, "第 {start_measure} 小节的反复房子未指定生效遍次")
            }
            Self::InvalidVoltaPass {
                start_measure,
                pass,
            } => {
                write!(
                    f,
                    "第 {start_measure} 小节的反复房子遍次无效：{pass}，允许范围为 1 至 {MAX_VOLTA_PASS}"
                )
            }
            Self::OverlappingVoltaEnding {
                first_measure,
                second_measure,
            } => {
                write!(
                    f,
                    "反复房子区间存在重叠：第 {first_measure} 小节与第 {second_measure} 小节"
                )
            }
            Self::DuplicateRehearsalMark { measure } => {
                write!(f, "第 {measure} 小节存在重复的排练号")
            }
            Self::DuplicateRehearsalLabel { label } => {
                write!(f, "排练号标签重复：{label}")
            }
            Self::EmptyRehearsalLabel { measure } => {
                write!(f, "第 {measure} 小节的排练号标签不能为空")
            }
            Self::MissingJumpTarget { kind, measure } => {
                write!(f, "第 {measure} 小节的跳转记号“{kind}”缺少对应目标记号")
            }
            Self::DuplicateNavigationAnchor { kind, measure } => {
                write!(f, "第 {measure} 小节存在重复的导航锚点“{kind}”")
            }
            Self::PlaybackStepLimitExceeded { max_steps } => {
                write!(
                    f,
                    "展开播放序列超出安全步数上限：{max_steps}，可能存在死循环跳转"
                )
            }
        }
    }
}

impl Error for BarlineRehearsalError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackMeasureStep {
    pub step_index: usize,
    pub measure: u32,
    pub pass_number: u8,
    pub after_jump: bool,
    pub rehearsal_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackSequence {
    pub steps: Vec<PlaybackMeasureStep>,
    pub terminated_by_fine: bool,
}

impl PlaybackSequence {
    pub fn total_played_measures(&self) -> usize {
        self.steps.len()
    }

    pub fn first_step_for_measure(&self, measure: u32) -> Option<usize> {
        self.steps
            .iter()
            .find(|step| step.measure == measure)
            .map(|step| step.step_index)
    }

    pub fn first_step_for_rehearsal(&self, label: &str) -> Option<usize> {
        self.steps
            .iter()
            .find(|step| step.rehearsal_label.as_deref() == Some(label))
            .map(|step| step.step_index)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlBarlineSummary {
    pub measure: u32,
    pub left_style: &'static str,
    pub right_style: &'static str,
    pub left_repeat_forward: bool,
    pub right_repeat_backward: bool,
    pub repeat_times: Option<u8>,
    pub ending_start: Option<String>,
    pub ending_stop: Option<String>,
    pub ending_discontinue: bool,
    pub rehearsal_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreNavigationPlan {
    pub total_measures: u32,
    pub barlines: BTreeMap<u32, BarlineSpec>,
    pub endings: Vec<VoltaEnding>,
    pub markers: Vec<NavigationMarker>,
    pub rehearsal_marks: BTreeMap<u32, RehearsalMark>,
}

impl ScoreNavigationPlan {
    pub fn new(total_measures: u32) -> Result<Self, BarlineRehearsalError> {
        if total_measures == 0 || total_measures > MAX_MEASURE_COUNT {
            return Err(BarlineRehearsalError::InvalidMeasureCount {
                count: total_measures,
            });
        }
        Ok(Self {
            total_measures,
            barlines: BTreeMap::new(),
            endings: Vec::new(),
            markers: Vec::new(),
            rehearsal_marks: BTreeMap::new(),
        })
    }

    pub fn format_rehearsal_label(index: usize, style: RehearsalMarkStyle, measure: u32) -> String {
        match style {
            RehearsalMarkStyle::Letter => {
                let mut n = index;
                let mut chars = Vec::new();
                loop {
                    let rem = (n % 26) as u8;
                    chars.push((b'A' + rem) as char);
                    if n < 26 {
                        break;
                    }
                    n = (n / 26) - 1;
                }
                chars.into_iter().rev().collect()
            }
            RehearsalMarkStyle::Number => (index + 1).to_string(),
            RehearsalMarkStyle::MeasureNumber | RehearsalMarkStyle::Custom => measure.to_string(),
        }
    }

    fn ensure_measure_in_range(&self, measure: u32) -> Result<(), BarlineRehearsalError> {
        if measure == 0 || measure > self.total_measures {
            return Err(BarlineRehearsalError::MeasureOutOfRange {
                measure,
                total_measures: self.total_measures,
            });
        }
        Ok(())
    }

    pub fn set_barline(&mut self, spec: BarlineSpec) -> Result<(), BarlineRehearsalError> {
        self.ensure_measure_in_range(spec.measure)?;
        if let Some(count) = spec.repeat_count
            && !(2..=MAX_REPEAT_PASSES).contains(&count)
        {
            return Err(BarlineRehearsalError::InvalidRepeatCount {
                measure: spec.measure,
                count,
            });
        }
        self.barlines.insert(spec.measure, spec);
        Ok(())
    }

    pub fn add_ending(&mut self, ending: VoltaEnding) -> Result<(), BarlineRehearsalError> {
        self.ensure_measure_in_range(ending.start_measure)?;
        self.ensure_measure_in_range(ending.end_measure)?;
        if ending.start_measure > ending.end_measure {
            return Err(BarlineRehearsalError::InvalidVoltaRange {
                start_measure: ending.start_measure,
                end_measure: ending.end_measure,
            });
        }
        if ending.pass_numbers.is_empty() {
            return Err(BarlineRehearsalError::EmptyVoltaPasses {
                start_measure: ending.start_measure,
            });
        }
        for pass in &ending.pass_numbers {
            if *pass == 0 || *pass > MAX_VOLTA_PASS {
                return Err(BarlineRehearsalError::InvalidVoltaPass {
                    start_measure: ending.start_measure,
                    pass: *pass,
                });
            }
        }
        for existing in &self.endings {
            let disjoint = ending.end_measure < existing.start_measure
                || existing.end_measure < ending.start_measure;
            if !disjoint {
                return Err(BarlineRehearsalError::OverlappingVoltaEnding {
                    first_measure: existing.start_measure,
                    second_measure: ending.start_measure,
                });
            }
        }
        self.endings.push(ending);
        self.endings.sort_by_key(|item| item.start_measure);
        Ok(())
    }

    pub fn add_marker(&mut self, marker: NavigationMarker) -> Result<(), BarlineRehearsalError> {
        self.ensure_measure_in_range(marker.measure)?;
        self.markers.push(marker);
        self.markers.sort_by_key(|item| item.measure);
        Ok(())
    }

    pub fn add_rehearsal_mark(&mut self, mark: RehearsalMark) -> Result<(), BarlineRehearsalError> {
        self.ensure_measure_in_range(mark.measure)?;
        let trimmed = mark.label.trim();
        if trimmed.is_empty() {
            return Err(BarlineRehearsalError::EmptyRehearsalLabel {
                measure: mark.measure,
            });
        }
        if self.rehearsal_marks.contains_key(&mark.measure) {
            return Err(BarlineRehearsalError::DuplicateRehearsalMark {
                measure: mark.measure,
            });
        }
        if self
            .rehearsal_marks
            .values()
            .any(|existing| existing.label == trimmed)
        {
            return Err(BarlineRehearsalError::DuplicateRehearsalLabel {
                label: trimmed.to_owned(),
            });
        }
        self.rehearsal_marks.insert(
            mark.measure,
            RehearsalMark {
                label: trimmed.to_owned(),
                ..mark
            },
        );
        Ok(())
    }

    pub fn validate(&self) -> Result<(), BarlineRehearsalError> {
        if self.total_measures == 0 || self.total_measures > MAX_MEASURE_COUNT {
            return Err(BarlineRehearsalError::InvalidMeasureCount {
                count: self.total_measures,
            });
        }

        for spec in self.barlines.values() {
            self.ensure_measure_in_range(spec.measure)?;
            if let Some(count) = spec.repeat_count
                && !(2..=MAX_REPEAT_PASSES).contains(&count)
            {
                return Err(BarlineRehearsalError::InvalidRepeatCount {
                    measure: spec.measure,
                    count,
                });
            }
        }

        let mut sorted_endings = self.endings.clone();
        sorted_endings.sort_by_key(|item| item.start_measure);
        let mut prev_end: Option<(u32, u32)> = None;
        for ending in &sorted_endings {
            self.ensure_measure_in_range(ending.start_measure)?;
            self.ensure_measure_in_range(ending.end_measure)?;
            if ending.start_measure > ending.end_measure {
                return Err(BarlineRehearsalError::InvalidVoltaRange {
                    start_measure: ending.start_measure,
                    end_measure: ending.end_measure,
                });
            }
            if ending.pass_numbers.is_empty() {
                return Err(BarlineRehearsalError::EmptyVoltaPasses {
                    start_measure: ending.start_measure,
                });
            }
            for pass in &ending.pass_numbers {
                if *pass == 0 || *pass > MAX_VOLTA_PASS {
                    return Err(BarlineRehearsalError::InvalidVoltaPass {
                        start_measure: ending.start_measure,
                        pass: *pass,
                    });
                }
            }
            if let Some((prev_start, prev_stop)) = prev_end
                && ending.start_measure <= prev_stop
            {
                return Err(BarlineRehearsalError::OverlappingVoltaEnding {
                    first_measure: prev_start,
                    second_measure: ending.start_measure,
                });
            }
            prev_end = Some((ending.start_measure, ending.end_measure));
        }

        let mut segnos = BTreeMap::new();
        let mut codas = BTreeMap::new();
        let mut fine_measure: Option<u32> = None;
        for marker in &self.markers {
            self.ensure_measure_in_range(marker.measure)?;
            match marker.kind {
                NavigationMarkerKind::Segno => {
                    if segnos.insert(marker.symbol_id, marker.measure).is_some() {
                        return Err(BarlineRehearsalError::DuplicateNavigationAnchor {
                            kind: marker.kind.display_name(),
                            measure: marker.measure,
                        });
                    }
                }
                NavigationMarkerKind::Coda => {
                    if codas.insert(marker.symbol_id, marker.measure).is_some() {
                        return Err(BarlineRehearsalError::DuplicateNavigationAnchor {
                            kind: marker.kind.display_name(),
                            measure: marker.measure,
                        });
                    }
                }
                NavigationMarkerKind::Fine => {
                    if fine_measure.is_some() {
                        return Err(BarlineRehearsalError::DuplicateNavigationAnchor {
                            kind: marker.kind.display_name(),
                            measure: marker.measure,
                        });
                    }
                    fine_measure = Some(marker.measure);
                }
                _ => {}
            }
        }

        for marker in &self.markers {
            match marker.kind {
                NavigationMarkerKind::DaCapoAlFine => {
                    if fine_measure.is_none() {
                        return Err(BarlineRehearsalError::MissingJumpTarget {
                            kind: marker.kind.display_name(),
                            measure: marker.measure,
                        });
                    }
                }
                NavigationMarkerKind::DaCapoAlCoda => {
                    if !codas.contains_key(&marker.symbol_id) {
                        return Err(BarlineRehearsalError::MissingJumpTarget {
                            kind: marker.kind.display_name(),
                            measure: marker.measure,
                        });
                    }
                }
                NavigationMarkerKind::DalSegno => {
                    if !segnos.contains_key(&marker.symbol_id) {
                        return Err(BarlineRehearsalError::MissingJumpTarget {
                            kind: marker.kind.display_name(),
                            measure: marker.measure,
                        });
                    }
                }
                NavigationMarkerKind::DalSegnoAlFine => {
                    if !segnos.contains_key(&marker.symbol_id) || fine_measure.is_none() {
                        return Err(BarlineRehearsalError::MissingJumpTarget {
                            kind: marker.kind.display_name(),
                            measure: marker.measure,
                        });
                    }
                }
                NavigationMarkerKind::DalSegnoAlCoda => {
                    if !segnos.contains_key(&marker.symbol_id)
                        || !codas.contains_key(&marker.symbol_id)
                    {
                        return Err(BarlineRehearsalError::MissingJumpTarget {
                            kind: marker.kind.display_name(),
                            measure: marker.measure,
                        });
                    }
                }
                NavigationMarkerKind::ToCoda => {
                    if !codas.contains_key(&marker.symbol_id) {
                        return Err(BarlineRehearsalError::MissingJumpTarget {
                            kind: marker.kind.display_name(),
                            measure: marker.measure,
                        });
                    }
                }
                _ => {}
            }
        }

        let mut labels = BTreeSet::new();
        for mark in self.rehearsal_marks.values() {
            self.ensure_measure_in_range(mark.measure)?;
            let trimmed = mark.label.trim();
            if trimmed.is_empty() {
                return Err(BarlineRehearsalError::EmptyRehearsalLabel {
                    measure: mark.measure,
                });
            }
            if !labels.insert(trimmed.to_owned()) {
                return Err(BarlineRehearsalError::DuplicateRehearsalLabel {
                    label: trimmed.to_owned(),
                });
            }
        }

        Ok(())
    }

    pub fn expand_playback_sequence(&self) -> Result<PlaybackSequence, BarlineRehearsalError> {
        self.validate()?;

        let mut segnos = BTreeMap::new();
        let mut codas = BTreeMap::new();
        for marker in &self.markers {
            match marker.kind {
                NavigationMarkerKind::Segno => {
                    segnos.insert(marker.symbol_id, marker.measure);
                }
                NavigationMarkerKind::Coda => {
                    codas.insert(marker.symbol_id, marker.measure);
                }
                _ => {}
            }
        }

        let mut markers_by_measure: BTreeMap<u32, Vec<&NavigationMarker>> = BTreeMap::new();
        for marker in &self.markers {
            markers_by_measure
                .entry(marker.measure)
                .or_default()
                .push(marker);
        }

        let mut repeat_starts: Vec<u32> = Vec::new();
        for spec in self.barlines.values() {
            if spec.left_style.is_repeat_start() {
                repeat_starts.push(spec.measure);
            }
        }

        let mut repeat_taken_counts: BTreeMap<u32, u8> = BTreeMap::new();
        let mut executed_jumps: BTreeSet<(u32, u32)> = BTreeSet::new();
        let mut steps = Vec::new();
        let mut terminated_by_fine = false;

        let mut current_measure: u32 = 1;
        let mut active_repeat_pass: u8 = 1;
        let mut after_jump = false;
        let mut stop_at_fine = false;
        let mut active_coda_symbol: Option<u32> = None;

        while current_measure <= self.total_measures {
            if let Some(ending) = self
                .endings
                .iter()
                .find(|item| item.contains_measure(current_measure))
                && !ending.applies_to_pass(active_repeat_pass)
            {
                current_measure = ending.end_measure.saturating_add(1);
                continue;
            }

            if steps.len() >= MAX_PLAYBACK_STEPS {
                return Err(BarlineRehearsalError::PlaybackStepLimitExceeded {
                    max_steps: MAX_PLAYBACK_STEPS,
                });
            }

            let rehearsal_label = self
                .rehearsal_marks
                .get(&current_measure)
                .map(|mark| mark.label.clone());
            steps.push(PlaybackMeasureStep {
                step_index: steps.len(),
                measure: current_measure,
                pass_number: active_repeat_pass,
                after_jump,
                rehearsal_label,
            });

            if let Some(measure_markers) = markers_by_measure.get(&current_measure) {
                if stop_at_fine
                    && measure_markers
                        .iter()
                        .any(|marker| marker.kind == NavigationMarkerKind::Fine)
                {
                    terminated_by_fine = true;
                    break;
                }

                if let Some(coda_sym) = active_coda_symbol
                    && measure_markers.iter().any(|marker| {
                        marker.kind == NavigationMarkerKind::ToCoda && marker.symbol_id == coda_sym
                    })
                    && let Some(target_coda) = codas.get(&coda_sym)
                {
                    active_coda_symbol = None;
                    current_measure = *target_coda;
                    continue;
                }

                let mut jumped_to: Option<u32> = None;
                for marker in measure_markers {
                    if !marker.kind.is_jump() {
                        continue;
                    }
                    if marker.only_on_repeat && active_repeat_pass < 2 && !after_jump {
                        continue;
                    }
                    let jump_key = (marker.measure, marker.symbol_id);
                    if executed_jumps.contains(&jump_key) {
                        continue;
                    }
                    executed_jumps.insert(jump_key);
                    after_jump = true;
                    active_repeat_pass = 1;
                    match marker.kind {
                        NavigationMarkerKind::DaCapo => {
                            jumped_to = Some(1);
                        }
                        NavigationMarkerKind::DaCapoAlFine => {
                            stop_at_fine = true;
                            jumped_to = Some(1);
                        }
                        NavigationMarkerKind::DaCapoAlCoda => {
                            active_coda_symbol = Some(marker.symbol_id);
                            jumped_to = Some(1);
                        }
                        NavigationMarkerKind::DalSegno => {
                            if let Some(target) = segnos.get(&marker.symbol_id) {
                                jumped_to = Some(*target);
                            }
                        }
                        NavigationMarkerKind::DalSegnoAlFine => {
                            stop_at_fine = true;
                            if let Some(target) = segnos.get(&marker.symbol_id) {
                                jumped_to = Some(*target);
                            }
                        }
                        NavigationMarkerKind::DalSegnoAlCoda => {
                            active_coda_symbol = Some(marker.symbol_id);
                            if let Some(target) = segnos.get(&marker.symbol_id) {
                                jumped_to = Some(*target);
                            }
                        }
                        _ => {}
                    }
                    if jumped_to.is_some() {
                        break;
                    }
                }
                if let Some(target) = jumped_to {
                    current_measure = target;
                    continue;
                }
            }

            if let Some(spec) = self.barlines.get(&current_measure)
                && spec.right_style.is_repeat_end()
            {
                let total_passes = spec.repeat_count.unwrap_or(2);
                let taken = repeat_taken_counts
                    .get(&current_measure)
                    .copied()
                    .unwrap_or(0);
                if taken.saturating_add(1) < total_passes {
                    repeat_taken_counts.insert(current_measure, taken.saturating_add(1));
                    let start_measure = repeat_starts
                        .iter()
                        .copied()
                        .filter(|start| *start <= current_measure)
                        .next_back()
                        .unwrap_or(1);
                    active_repeat_pass = taken.saturating_add(2);
                    current_measure = start_measure;
                    continue;
                }
            }

            if let Some(ending) = self
                .endings
                .iter()
                .find(|item| item.end_measure == current_measure)
                && !ending.applies_to_pass(active_repeat_pass.saturating_add(1))
                && self
                    .barlines
                    .get(&current_measure)
                    .is_none_or(|spec| !spec.right_style.is_repeat_end())
            {
                active_repeat_pass = 1;
            }

            current_measure = current_measure.saturating_add(1);
        }

        Ok(PlaybackSequence {
            steps,
            terminated_by_fine,
        })
    }

    pub fn jump_to_rehearsal_label(&self, label: &str) -> Option<u32> {
        self.rehearsal_marks
            .values()
            .find(|mark| mark.label == label)
            .map(|mark| mark.measure)
    }

    pub fn prev_rehearsal_mark(&self, current_measure: u32) -> Option<&RehearsalMark> {
        self.rehearsal_marks
            .range(..current_measure)
            .next_back()
            .map(|(_, mark)| mark)
    }

    pub fn next_rehearsal_mark(&self, current_measure: u32) -> Option<&RehearsalMark> {
        self.rehearsal_marks
            .range(current_measure.saturating_add(1)..)
            .next()
            .map(|(_, mark)| mark)
    }

    pub fn musicxml_barline_summary(&self, measure: u32) -> MusicXmlBarlineSummary {
        let spec = self.barlines.get(&measure).copied();
        let left = spec.map_or(BarlineStyle::Regular, |item| item.left_style);
        let right = spec.map_or(BarlineStyle::Regular, |item| item.right_style);
        let repeat_times = if right.is_repeat_end() {
            spec.and_then(|item| item.repeat_count)
        } else {
            None
        };

        let ending_start = self
            .endings
            .iter()
            .find(|item| item.start_measure == measure)
            .map(|item| item.label.clone());
        let ending_stop_item = self.endings.iter().find(|item| item.end_measure == measure);
        let ending_stop = ending_stop_item.map(|item| item.label.clone());
        let ending_discontinue = ending_stop_item.is_some_and(|item| item.discontinue_open);

        MusicXmlBarlineSummary {
            measure,
            left_style: left.as_musicxml_style(),
            right_style: right.as_musicxml_style(),
            left_repeat_forward: left.is_repeat_start(),
            right_repeat_backward: right.is_repeat_end(),
            repeat_times,
            ending_start,
            ending_stop,
            ending_discontinue,
            rehearsal_label: self
                .rehearsal_marks
                .get(&measure)
                .map(|mark| mark.label.clone()),
        }
    }
}

#[cfg(test)]
mod tests;
