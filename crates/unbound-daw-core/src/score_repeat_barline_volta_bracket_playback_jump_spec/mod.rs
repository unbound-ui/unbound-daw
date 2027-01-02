use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_EXPANDED_BARS: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BarlineStyle {
    Single,
    Double,
    Final,
    RepeatStart,
    RepeatEnd,
    RepeatBoth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepeatBarline {
    pub bar_index: u32,
    pub start_repeat: bool,
    pub end_repeat: bool,
    pub repeat_count: u8,
}

impl RepeatBarline {
    pub fn start_only(bar_index: u32) -> Self {
        Self {
            bar_index,
            start_repeat: true,
            end_repeat: false,
            repeat_count: 1,
        }
    }

    pub fn end_only(bar_index: u32, repeat_count: u8) -> Self {
        Self {
            bar_index,
            start_repeat: false,
            end_repeat: true,
            repeat_count,
        }
    }

    pub fn both(bar_index: u32, repeat_count: u8) -> Self {
        Self {
            bar_index,
            start_repeat: true,
            end_repeat: true,
            repeat_count,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaBracket {
    pub id: u32,
    pub start_bar: u32,
    pub end_bar: u32,
    pub pass_numbers: BTreeSet<u8>,
    pub open_end: bool,
    pub label: String,
    pub discontinue_repeat_on_exit: bool,
}

impl VoltaBracket {
    pub fn new(
        id: u32,
        start_bar: u32,
        end_bar: u32,
        passes: &[u8],
        open_end: bool,
        discontinue_repeat_on_exit: bool,
    ) -> Self {
        let mut pass_numbers = BTreeSet::new();
        for pass in passes {
            pass_numbers.insert(*pass);
        }
        let label = format_volta_label(&pass_numbers);
        Self {
            id,
            start_bar,
            end_bar,
            pass_numbers,
            open_end,
            label,
            discontinue_repeat_on_exit,
        }
    }

    pub fn contains_bar(&self, bar: u32) -> bool {
        bar >= self.start_bar && bar <= self.end_bar
    }

    pub fn applies_to_pass(&self, pass: u8) -> bool {
        self.pass_numbers.contains(&pass)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpKind {
    Linear,
    RepeatBackward {
        target_bar: u32,
        pass_completed: u8,
    },
    VoltaSkip {
        from_bar: u32,
        to_bar: u32,
        pass_number: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedStep {
    pub playback_index: usize,
    pub measure_number: u32,
    pub pass_number: u8,
    pub active_volta_id: Option<u32>,
    pub jump_kind: JumpKind,
    pub is_repeat_tail: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackJumpSummary {
    pub original_measures: u32,
    pub expanded_measures: usize,
    pub total_jumps: usize,
    pub backward_jumps: usize,
    pub volta_skips: usize,
    pub visited_measures: BTreeSet<u32>,
    pub unvisited_measures: BTreeSet<u32>,
    pub steps: Vec<ExpandedStep>,
    pub barline_styles: BTreeMap<u32, BarlineStyle>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoltaBracketSpecError {
    EmptyScore,
    BarOutOfRange {
        bar: u32,
        measure_count: u32,
    },
    InvalidRepeatCount {
        bar: u32,
        count: u8,
    },
    InvalidVoltaRange {
        volta_id: u32,
        start_bar: u32,
        end_bar: u32,
    },
    EmptyVoltaPasses {
        volta_id: u32,
    },
    InvalidVoltaPassNumber {
        volta_id: u32,
        pass: u8,
    },
    DuplicateVoltaId {
        volta_id: u32,
    },
    OverlappingVoltaBrackets {
        first_id: u32,
        second_id: u32,
        bar: u32,
    },
    ConflictingVoltaPass {
        first_id: u32,
        second_id: u32,
        pass: u8,
    },
    MaxExpandedBarsExceeded {
        limit: usize,
    },
    InvalidMaxExpandedBars,
    DuplicateRepeatBarline {
        bar: u32,
    },
    MissingJumpTarget {
        from_bar: u32,
    },
}

impl fmt::Display for VoltaBracketSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyScore => write!(f, "乐谱小节数必须大于 0"),
            Self::BarOutOfRange { bar, measure_count } => {
                write!(f, "小节号 {bar} 超出有效范围 1..={measure_count}")
            }
            Self::InvalidRepeatCount { bar, count } => {
                write!(f, "小节 {bar} 的反复次数 {count} 无效，必须大于等于 2")
            }
            Self::InvalidVoltaRange {
                volta_id,
                start_bar,
                end_bar,
            } => {
                write!(
                    f,
                    "房子括号 {volta_id} 的小节范围 {start_bar}..={end_bar} 无效"
                )
            }
            Self::EmptyVoltaPasses { volta_id } => {
                write!(f, "房子括号 {volta_id} 未指定任何有效的反复遍次")
            }
            Self::InvalidVoltaPassNumber { volta_id, pass } => {
                write!(
                    f,
                    "房子括号 {volta_id} 包含无效的遍次编号 {pass}，必须大于等于 1"
                )
            }
            Self::DuplicateVoltaId { volta_id } => {
                write!(f, "存在重复的房子括号编号 {volta_id}")
            }
            Self::OverlappingVoltaBrackets {
                first_id,
                second_id,
                bar,
            } => {
                write!(
                    f,
                    "房子括号 {first_id} 与 {second_id} 在小节 {bar} 存在重叠"
                )
            }
            Self::ConflictingVoltaPass {
                first_id,
                second_id,
                pass,
            } => {
                write!(
                    f,
                    "同一反复区间的房子括号 {first_id} 与 {second_id} 在第 {pass} 遍存在遍次冲突"
                )
            }
            Self::MaxExpandedBarsExceeded { limit } => {
                write!(f, "展开后的总小节数超过安全上限 {limit}，可能存在异常循环")
            }
            Self::InvalidMaxExpandedBars => {
                write!(f, "展开小节安全上限必须大于 0")
            }
            Self::DuplicateRepeatBarline { bar } => {
                write!(f, "小节 {bar} 存在重复的反复小节线定义")
            }
            Self::MissingJumpTarget { from_bar } => {
                write!(f, "小节 {from_bar} 的结束反复线缺少有效的回跳起点")
            }
        }
    }
}

impl Error for VoltaBracketSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaJumpPlan {
    pub measure_count: u32,
    pub barlines: BTreeMap<u32, RepeatBarline>,
    pub voltas: Vec<VoltaBracket>,
    pub max_expanded_bars: usize,
    pub implicit_start_bar: bool,
    pub respect_nested_repeats: bool,
}

impl VoltaJumpPlan {
    pub fn new(measure_count: u32) -> Result<Self, VoltaBracketSpecError> {
        if measure_count == 0 {
            return Err(VoltaBracketSpecError::EmptyScore);
        }
        Ok(Self {
            measure_count,
            barlines: BTreeMap::new(),
            voltas: Vec::new(),
            max_expanded_bars: DEFAULT_MAX_EXPANDED_BARS,
            implicit_start_bar: true,
            respect_nested_repeats: true,
        })
    }

    pub fn set_max_expanded_bars(&mut self, limit: usize) -> Result<(), VoltaBracketSpecError> {
        if limit == 0 {
            return Err(VoltaBracketSpecError::InvalidMaxExpandedBars);
        }
        self.max_expanded_bars = limit;
        Ok(())
    }

    pub fn add_repeat_barline(
        &mut self,
        barline: RepeatBarline,
    ) -> Result<(), VoltaBracketSpecError> {
        if barline.bar_index == 0 || barline.bar_index > self.measure_count {
            return Err(VoltaBracketSpecError::BarOutOfRange {
                bar: barline.bar_index,
                measure_count: self.measure_count,
            });
        }
        if barline.end_repeat && barline.repeat_count < 2 {
            return Err(VoltaBracketSpecError::InvalidRepeatCount {
                bar: barline.bar_index,
                count: barline.repeat_count,
            });
        }
        if self.barlines.contains_key(&barline.bar_index) {
            return Err(VoltaBracketSpecError::DuplicateRepeatBarline {
                bar: barline.bar_index,
            });
        }
        self.barlines.insert(barline.bar_index, barline);
        Ok(())
    }

    pub fn add_volta_bracket(&mut self, volta: VoltaBracket) -> Result<(), VoltaBracketSpecError> {
        if volta.start_bar == 0
            || volta.end_bar > self.measure_count
            || volta.start_bar > volta.end_bar
        {
            return Err(VoltaBracketSpecError::InvalidVoltaRange {
                volta_id: volta.id,
                start_bar: volta.start_bar,
                end_bar: volta.end_bar,
            });
        }
        if volta.pass_numbers.is_empty() {
            return Err(VoltaBracketSpecError::EmptyVoltaPasses { volta_id: volta.id });
        }
        for pass in &volta.pass_numbers {
            if *pass == 0 {
                return Err(VoltaBracketSpecError::InvalidVoltaPassNumber {
                    volta_id: volta.id,
                    pass: *pass,
                });
            }
        }
        for existing in &self.voltas {
            if existing.id == volta.id {
                return Err(VoltaBracketSpecError::DuplicateVoltaId { volta_id: volta.id });
            }
            if existing.start_bar <= volta.end_bar && volta.start_bar <= existing.end_bar {
                let overlap_bar = existing.start_bar.max(volta.start_bar);
                return Err(VoltaBracketSpecError::OverlappingVoltaBrackets {
                    first_id: existing.id,
                    second_id: volta.id,
                    bar: overlap_bar,
                });
            }
        }
        self.voltas.push(volta);
        self.voltas.sort_by_key(|v| (v.start_bar, v.end_bar, v.id));
        Ok(())
    }

    pub fn validate(&self) -> Result<(), VoltaBracketSpecError> {
        if self.measure_count == 0 {
            return Err(VoltaBracketSpecError::EmptyScore);
        }
        if self.max_expanded_bars == 0 {
            return Err(VoltaBracketSpecError::InvalidMaxExpandedBars);
        }
        for (bar, barline) in &self.barlines {
            if *bar == 0 || *bar > self.measure_count {
                return Err(VoltaBracketSpecError::BarOutOfRange {
                    bar: *bar,
                    measure_count: self.measure_count,
                });
            }
            if barline.end_repeat && barline.repeat_count < 2 {
                return Err(VoltaBracketSpecError::InvalidRepeatCount {
                    bar: *bar,
                    count: barline.repeat_count,
                });
            }
            if barline.end_repeat && !self.implicit_start_bar {
                let has_target = self.find_repeat_start_for_end(*bar).is_some();
                if !has_target {
                    return Err(VoltaBracketSpecError::MissingJumpTarget { from_bar: *bar });
                }
            }
        }

        let mut seen_ids = BTreeSet::new();
        let mut sorted = self.voltas.clone();
        sorted.sort_by_key(|v| (v.start_bar, v.end_bar, v.id));
        for i in 0..sorted.len() {
            let cur = &sorted[i];
            if !seen_ids.insert(cur.id) {
                return Err(VoltaBracketSpecError::DuplicateVoltaId { volta_id: cur.id });
            }
            if cur.start_bar == 0 || cur.end_bar > self.measure_count || cur.start_bar > cur.end_bar
            {
                return Err(VoltaBracketSpecError::InvalidVoltaRange {
                    volta_id: cur.id,
                    start_bar: cur.start_bar,
                    end_bar: cur.end_bar,
                });
            }
            if cur.pass_numbers.is_empty() {
                return Err(VoltaBracketSpecError::EmptyVoltaPasses { volta_id: cur.id });
            }
            for pass in &cur.pass_numbers {
                if *pass == 0 {
                    return Err(VoltaBracketSpecError::InvalidVoltaPassNumber {
                        volta_id: cur.id,
                        pass: *pass,
                    });
                }
            }
            if i + 1 < sorted.len() {
                let next = &sorted[i + 1];
                if cur.end_bar >= next.start_bar {
                    return Err(VoltaBracketSpecError::OverlappingVoltaBrackets {
                        first_id: cur.id,
                        second_id: next.id,
                        bar: next.start_bar,
                    });
                }
            }
        }

        let groups = group_contiguous_voltas(&sorted);
        for group in groups {
            let mut pass_owner: BTreeMap<u8, u32> = BTreeMap::new();
            for volta in group {
                for pass in &volta.pass_numbers {
                    if let Some(prev_id) = pass_owner.insert(*pass, volta.id) {
                        return Err(VoltaBracketSpecError::ConflictingVoltaPass {
                            first_id: prev_id,
                            second_id: volta.id,
                            pass: *pass,
                        });
                    }
                }
            }
        }

        Ok(())
    }

    pub fn derive_barline_style(&self, bar: u32) -> BarlineStyle {
        if let Some(bl) = self.barlines.get(&bar) {
            return match (bl.start_repeat, bl.end_repeat) {
                (true, true) => BarlineStyle::RepeatBoth,
                (true, false) => BarlineStyle::RepeatStart,
                (false, true) => BarlineStyle::RepeatEnd,
                (false, false) => {
                    if bar == self.measure_count {
                        BarlineStyle::Final
                    } else {
                        BarlineStyle::Single
                    }
                }
            };
        }
        if bar == self.measure_count {
            BarlineStyle::Final
        } else {
            BarlineStyle::Single
        }
    }

    fn build_repeat_target_map(&self) -> BTreeMap<u32, u32> {
        let mut targets = BTreeMap::new();
        let mut stack: Vec<u32> = Vec::new();
        for (bar, bl) in &self.barlines {
            if bl.end_repeat {
                if let Some(start) = stack.pop() {
                    targets.insert(*bar, start);
                } else if self.implicit_start_bar {
                    targets.insert(*bar, 1);
                }
            }
            if bl.start_repeat {
                stack.push(*bar);
            }
        }
        targets
    }

    fn find_repeat_start_for_end(&self, end_bar: u32) -> Option<u32> {
        self.build_repeat_target_map().get(&end_bar).copied()
    }

    fn find_enclosing_repeat_start(&self, bar: u32) -> u32 {
        let mut start = 1u32;
        for (b, bl) in &self.barlines {
            if *b > bar {
                break;
            }
            if bl.start_repeat {
                start = *b;
            }
        }
        start
    }

    fn find_volta_at(&self, bar: u32) -> Option<&VoltaBracket> {
        self.voltas.iter().find(|v| v.contains_bar(bar))
    }

    fn find_next_volta_after(&self, end_bar: u32) -> Option<&VoltaBracket> {
        self.voltas.iter().find(|v| v.start_bar > end_bar)
    }

    pub fn expand_playback_timeline(&self) -> Result<PlaybackJumpSummary, VoltaBracketSpecError> {
        self.validate()?;

        let mut sorted_voltas = self.voltas.clone();
        sorted_voltas.sort_by_key(|v| (v.start_bar, v.end_bar, v.id));

        let mut steps: Vec<ExpandedStep> = Vec::new();
        let mut visited_measures = BTreeSet::new();
        let mut repeat_pass_counts: BTreeMap<u32, u8> = BTreeMap::new();
        let mut pending_jump_kind: Option<JumpKind> = None;
        let mut backward_jumps: usize = 0;
        let mut volta_skips: usize = 0;
        let mut active_pass_by_start: BTreeMap<u32, u8> = BTreeMap::new();

        let mut current_bar: u32 = 1;

        while current_bar <= self.measure_count {
            if steps.len() >= self.max_expanded_bars {
                return Err(VoltaBracketSpecError::MaxExpandedBarsExceeded {
                    limit: self.max_expanded_bars,
                });
            }

            let scope_start = self.find_enclosing_repeat_start(current_bar);
            let current_pass = *active_pass_by_start.get(&scope_start).unwrap_or(&1);

            if let Some(volta) = self.find_volta_at(current_bar) {
                if current_bar == volta.start_bar && !volta.applies_to_pass(current_pass) {
                    let from_bar = current_bar;
                    let mut target_bar = volta.end_bar.saturating_add(1);
                    while target_bar <= self.measure_count {
                        if let Some(next_v) = self.find_volta_at(target_bar) {
                            if next_v.applies_to_pass(current_pass) {
                                break;
                            }
                            if let Some(after) = self.find_next_volta_after(next_v.end_bar) {
                                if after.start_bar == next_v.end_bar.saturating_add(1) {
                                    target_bar = after.start_bar;
                                    continue;
                                }
                            }
                            target_bar = next_v.end_bar.saturating_add(1);
                            break;
                        }
                        break;
                    }
                    volta_skips = volta_skips.saturating_add(1);
                    pending_jump_kind = Some(JumpKind::VoltaSkip {
                        from_bar,
                        to_bar: target_bar,
                        pass_number: current_pass,
                    });
                    current_bar = target_bar;
                    continue;
                }
            }

            let active_volta = self.find_volta_at(current_bar);
            let active_volta_id = active_volta.map(|v| v.id);
            let jump_kind = pending_jump_kind.take().unwrap_or(JumpKind::Linear);

            let mut do_backward_jump: Option<(u32, u8)> = None;
            if let Some(bl) = self.barlines.get(&current_bar) {
                if bl.end_repeat {
                    let should_skip_repeat = active_volta
                        .map(|v| v.discontinue_repeat_on_exit && !v.applies_to_pass(current_pass))
                        .unwrap_or(false);
                    if !should_skip_repeat {
                        let played_so_far =
                            repeat_pass_counts.get(&current_bar).copied().unwrap_or(0);
                        let next_played = played_so_far.saturating_add(1);
                        let max_allowed = bl.repeat_count;
                        if next_played < max_allowed {
                            let target = match self.find_repeat_start_for_end(current_bar) {
                                Some(t) => t,
                                None => {
                                    return Err(VoltaBracketSpecError::MissingJumpTarget {
                                        from_bar: current_bar,
                                    });
                                }
                            };
                            repeat_pass_counts.insert(current_bar, next_played);
                            do_backward_jump = Some((target, next_played));
                        } else {
                            repeat_pass_counts.insert(current_bar, next_played);
                        }
                    }
                }
            }

            let is_repeat_tail = do_backward_jump.is_some();
            steps.push(ExpandedStep {
                playback_index: steps.len(),
                measure_number: current_bar,
                pass_number: current_pass,
                active_volta_id,
                jump_kind,
                is_repeat_tail,
            });
            visited_measures.insert(current_bar);

            if let Some((target_bar, pass_completed)) = do_backward_jump {
                backward_jumps = backward_jumps.saturating_add(1);
                let target_scope = self.find_enclosing_repeat_start(target_bar);
                active_pass_by_start.insert(target_scope, pass_completed.saturating_add(1));

                if self.respect_nested_repeats {
                    let keys_to_reset: Vec<u32> = repeat_pass_counts
                        .keys()
                        .copied()
                        .filter(|b| *b > target_bar && *b < current_bar)
                        .collect();
                    for k in keys_to_reset {
                        repeat_pass_counts.remove(&k);
                    }
                    let pass_keys_to_reset: Vec<u32> = active_pass_by_start
                        .keys()
                        .copied()
                        .filter(|s| *s > target_bar && *s < current_bar)
                        .collect();
                    for k in pass_keys_to_reset {
                        active_pass_by_start.remove(&k);
                    }
                }

                pending_jump_kind = Some(JumpKind::RepeatBackward {
                    target_bar,
                    pass_completed,
                });
                current_bar = target_bar;
            } else {
                if let Some(bl) = self.barlines.get(&current_bar) {
                    if bl.end_repeat {
                        let done_scope = self.find_enclosing_repeat_start(current_bar);
                        active_pass_by_start.remove(&done_scope);
                    }
                }
                current_bar = current_bar.saturating_add(1);
            }
        }

        let mut unvisited_measures = BTreeSet::new();
        for m in 1..=self.measure_count {
            if !visited_measures.contains(&m) {
                unvisited_measures.insert(m);
            }
        }

        let barline_styles = build_display_barline_map(self);
        let total_jumps = backward_jumps.saturating_add(volta_skips);

        Ok(PlaybackJumpSummary {
            original_measures: self.measure_count,
            expanded_measures: steps.len(),
            total_jumps,
            backward_jumps,
            volta_skips,
            visited_measures,
            unvisited_measures,
            steps,
            barline_styles,
        })
    }
}

fn group_contiguous_voltas(sorted: &[VoltaBracket]) -> Vec<Vec<&VoltaBracket>> {
    let mut groups: Vec<Vec<&VoltaBracket>> = Vec::new();
    for volta in sorted {
        let belongs_to_last = groups
            .last()
            .and_then(|g| g.last())
            .map(|prev| volta.start_bar == prev.end_bar.saturating_add(1))
            .unwrap_or(false);
        if belongs_to_last {
            if let Some(last_group) = groups.last_mut() {
                last_group.push(volta);
            }
        } else {
            groups.push(vec![volta]);
        }
    }
    groups
}

pub fn format_volta_label(pass_numbers: &BTreeSet<u8>) -> String {
    if pass_numbers.is_empty() {
        return String::new();
    }
    let parts: Vec<String> = pass_numbers.iter().map(|p| format!("{p}.")).collect();
    parts.join(", ")
}

pub fn build_display_barline_map(plan: &VoltaJumpPlan) -> BTreeMap<u32, BarlineStyle> {
    let mut map = BTreeMap::new();
    for bar in 1..=plan.measure_count {
        map.insert(bar, plan.derive_barline_style(bar));
    }
    map
}

pub fn map_playback_index_to_measure(
    summary: &PlaybackJumpSummary,
    playback_index: usize,
) -> Option<u32> {
    summary.steps.get(playback_index).map(|s| s.measure_number)
}

pub fn find_all_playback_indices_for_measure(
    summary: &PlaybackJumpSummary,
    measure_number: u32,
) -> Vec<usize> {
    summary
        .steps
        .iter()
        .filter(|s| s.measure_number == measure_number)
        .map(|s| s.playback_index)
        .collect()
}

#[cfg(test)]
mod tests;
