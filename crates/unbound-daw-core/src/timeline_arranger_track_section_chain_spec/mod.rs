use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SectionId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChainEntryId(pub u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArrangerError {
    EmptySectionName,
    InvalidSectionLength {
        section_id: SectionId,
        length_ticks: u64,
    },
    DuplicateSectionId {
        section_id: SectionId,
    },
    SectionNotFound {
        section_id: SectionId,
    },
    SectionOverlap {
        existing_id: SectionId,
        start_tick: u64,
        end_tick: u64,
    },
    DuplicateChainEntryId {
        entry_id: ChainEntryId,
    },
    ChainEntryNotFound {
        entry_id: ChainEntryId,
    },
    InvalidRepeatCount {
        entry_id: ChainEntryId,
        repeat_count: u32,
    },
    InvalidMoveIndex {
        index: usize,
        len: usize,
    },
    InvalidReorderLength {
        expected: usize,
        actual: usize,
    },
    DuplicateReorderId {
        entry_id: ChainEntryId,
    },
    InvalidJumpTarget {
        entry_id: ChainEntryId,
        target_entry_id: ChainEntryId,
    },
    TransitionJumpLimitExceeded {
        limit: usize,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    EmptyChain,
    MaxExpandedLengthExceeded {
        total_ticks: u64,
        limit_ticks: u64,
    },
    MaxExpandedSpansExceeded {
        span_count: usize,
        limit_spans: usize,
    },
    FlattenRegionOutOfBounds {
        start_tick: u64,
        end_tick: u64,
        total_ticks: u64,
    },
}

impl fmt::Display for ArrangerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySectionName => write!(f, "段落名称不能为空"),
            Self::InvalidSectionLength {
                section_id,
                length_ticks,
            } => write!(
                f,
                "段落 {} 的长度无效（{} ticks），必须大于 0",
                section_id.0, length_ticks
            ),
            Self::DuplicateSectionId { section_id } => {
                write!(f, "段落编号 {} 已存在，无法重复注册", section_id.0)
            }
            Self::SectionNotFound { section_id } => {
                write!(f, "未找到编号为 {} 的编曲段落", section_id.0)
            }
            Self::SectionOverlap {
                existing_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "新段落区间 [{}, {}) 与既有段落 {} 发生重叠",
                start_tick, end_tick, existing_id.0
            ),
            Self::DuplicateChainEntryId { entry_id } => {
                write!(f, "链式节点编号 {} 已存在，无法重复插入", entry_id.0)
            }
            Self::ChainEntryNotFound { entry_id } => {
                write!(f, "未找到编号为 {} 的编曲链节点", entry_id.0)
            }
            Self::InvalidRepeatCount {
                entry_id,
                repeat_count,
            } => write!(
                f,
                "链式节点 {} 的重复次数 {} 无效，必须大于等于 1",
                entry_id.0, repeat_count
            ),
            Self::InvalidMoveIndex { index, len } => {
                write!(f, "重排目标索引 {} 超出有效范围（链长 {}）", index, len)
            }
            Self::InvalidReorderLength { expected, actual } => {
                write!(
                    f,
                    "重排序列长度不匹配，期望 {} 个节点，实际传入 {} 个",
                    expected, actual
                )
            }
            Self::DuplicateReorderId { entry_id } => {
                write!(f, "重排序列中包含重复节点编号 {}", entry_id.0)
            }
            Self::InvalidJumpTarget {
                entry_id,
                target_entry_id,
            } => write!(
                f,
                "节点 {} 的跳转目标节点 {} 不存在于当前编曲链中",
                entry_id.0, target_entry_id.0
            ),
            Self::TransitionJumpLimitExceeded { limit } => {
                write!(f, "段落链跳转次数超出上限 {}，已中止展平以防死循环", limit)
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "执行 {} 时发生算术溢出", context)
            }
            Self::EmptyChain => write!(f, "当前编曲链为空，无法执行展平"),
            Self::MaxExpandedLengthExceeded {
                total_ticks,
                limit_ticks,
            } => write!(
                f,
                "线性展平总时长 {} ticks 超出上限 {} ticks",
                total_ticks, limit_ticks
            ),
            Self::MaxExpandedSpansExceeded {
                span_count,
                limit_spans,
            } => write!(
                f,
                "线性展平片段数量 {} 超出上限 {}",
                span_count, limit_spans
            ),
            Self::FlattenRegionOutOfBounds {
                start_tick,
                end_tick,
                total_ticks,
            } => write!(
                f,
                "切片区间 [{}, {}) 非法或超出展平总时长 {} ticks",
                start_tick, end_tick, total_ticks
            ),
        }
    }
}

impl std::error::Error for ArrangerError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionTransitionMode {
    ContinueNext,
    JumpTo(ChainEntryId),
    StopAtEnd,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrangerSection {
    pub id: SectionId,
    pub name: String,
    pub start_tick: u64,
    pub length_ticks: u64,
    pub color_index: u8,
    pub locked: bool,
}

impl ArrangerSection {
    pub fn end_tick(&self) -> Result<u64, ArrangerError> {
        self.start_tick
            .checked_add(self.length_ticks)
            .ok_or(ArrangerError::ArithmeticOverflow {
                context: "计算段落结束时刻",
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainEntry {
    pub entry_id: ChainEntryId,
    pub section_id: SectionId,
    pub repeat_count: u32,
    pub muted: bool,
    pub transition: SectionTransitionMode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlattenLimits {
    pub max_expanded_spans: usize,
    pub max_expanded_ticks: u64,
    pub max_transition_jumps: usize,
    pub include_muted: bool,
}

impl Default for FlattenLimits {
    fn default() -> Self {
        Self {
            max_expanded_spans: 4096,
            max_expanded_ticks: 100_000_000,
            max_transition_jumps: 256,
            include_muted: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlattenedSpan {
    pub span_index: usize,
    pub entry_id: ChainEntryId,
    pub section_id: SectionId,
    pub section_name: String,
    pub repeat_iteration: u32,
    pub repeat_total: u32,
    pub source_start_tick: u64,
    pub source_end_tick: u64,
    pub linear_start_tick: u64,
    pub linear_end_tick: u64,
    pub length_ticks: u64,
    pub muted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlattenPlan {
    pub spans: Vec<FlattenedSpan>,
    pub total_linear_ticks: u64,
    pub skipped_muted_entries: usize,
    pub jump_count: usize,
    pub terminated_early: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinearMapping {
    pub span_index: usize,
    pub entry_id: ChainEntryId,
    pub section_id: SectionId,
    pub repeat_iteration: u32,
    pub source_tick: u64,
    pub linear_tick: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChainReorderSummary {
    pub entry_id: ChainEntryId,
    pub from_index: usize,
    pub to_index: usize,
    pub total_entries: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArrangerTrackSpec {
    sections: BTreeMap<SectionId, ArrangerSection>,
    chain: Vec<ChainEntry>,
    next_section_id: u64,
    next_entry_id: u64,
}

impl ArrangerTrackSpec {
    pub fn new() -> Self {
        Self {
            sections: BTreeMap::new(),
            chain: Vec::new(),
            next_section_id: 1,
            next_entry_id: 1,
        }
    }

    pub fn sections(&self) -> &BTreeMap<SectionId, ArrangerSection> {
        &self.sections
    }

    pub fn chain(&self) -> &[ChainEntry] {
        &self.chain
    }

    pub fn get_section(&self, section_id: SectionId) -> Option<&ArrangerSection> {
        self.sections.get(&section_id)
    }

    pub fn register_section(
        &mut self,
        name: String,
        start_tick: u64,
        length_ticks: u64,
        color_index: u8,
        locked: bool,
    ) -> Result<SectionId, ArrangerError> {
        let id = SectionId(self.next_section_id);
        let section = ArrangerSection {
            id,
            name,
            start_tick,
            length_ticks,
            color_index,
            locked,
        };
        self.insert_section(section)?;
        Ok(id)
    }

    pub fn insert_section(&mut self, section: ArrangerSection) -> Result<(), ArrangerError> {
        if section.name.trim().is_empty() {
            return Err(ArrangerError::EmptySectionName);
        }
        if section.length_ticks == 0 {
            return Err(ArrangerError::InvalidSectionLength {
                section_id: section.id,
                length_ticks: section.length_ticks,
            });
        }
        if self.sections.contains_key(&section.id) {
            return Err(ArrangerError::DuplicateSectionId {
                section_id: section.id,
            });
        }
        let end_tick = section.end_tick()?;
        for existing in self.sections.values() {
            let existing_end = existing.end_tick()?;
            if section.start_tick < existing_end && existing.start_tick < end_tick {
                return Err(ArrangerError::SectionOverlap {
                    existing_id: existing.id,
                    start_tick: section.start_tick,
                    end_tick,
                });
            }
        }
        if section.id.0 >= self.next_section_id {
            self.next_section_id =
                section
                    .id
                    .0
                    .checked_add(1)
                    .ok_or(ArrangerError::ArithmeticOverflow {
                        context: "推进段落编号计数器",
                    })?;
        }
        self.sections.insert(section.id, section);
        Ok(())
    }

    pub fn append_entry(
        &mut self,
        section_id: SectionId,
        repeat_count: u32,
    ) -> Result<ChainEntryId, ArrangerError> {
        self.insert_entry_at(self.chain.len(), section_id, repeat_count)
    }

    pub fn insert_entry_at(
        &mut self,
        index: usize,
        section_id: SectionId,
        repeat_count: u32,
    ) -> Result<ChainEntryId, ArrangerError> {
        if index > self.chain.len() {
            return Err(ArrangerError::InvalidMoveIndex {
                index,
                len: self.chain.len(),
            });
        }
        if !self.sections.contains_key(&section_id) {
            return Err(ArrangerError::SectionNotFound { section_id });
        }
        let entry_id = ChainEntryId(self.next_entry_id);
        if repeat_count == 0 {
            return Err(ArrangerError::InvalidRepeatCount {
                entry_id,
                repeat_count,
            });
        }
        if self.chain.iter().any(|entry| entry.entry_id == entry_id) {
            return Err(ArrangerError::DuplicateChainEntryId { entry_id });
        }
        self.chain.insert(
            index,
            ChainEntry {
                entry_id,
                section_id,
                repeat_count,
                muted: false,
                transition: SectionTransitionMode::ContinueNext,
            },
        );
        self.next_entry_id =
            self.next_entry_id
                .checked_add(1)
                .ok_or(ArrangerError::ArithmeticOverflow {
                    context: "分配链式节点编号",
                })?;
        Ok(entry_id)
    }

    pub fn duplicate_entry(
        &mut self,
        entry_id: ChainEntryId,
    ) -> Result<ChainEntryId, ArrangerError> {
        let Some(pos) = self
            .chain
            .iter()
            .position(|entry| entry.entry_id == entry_id)
        else {
            return Err(ArrangerError::ChainEntryNotFound { entry_id });
        };
        let source = self.chain[pos].clone();
        let new_id = self.insert_entry_at(pos + 1, source.section_id, source.repeat_count)?;
        if let Some(created) = self.chain.get_mut(pos + 1) {
            created.muted = source.muted;
            created.transition = source.transition;
        }
        Ok(new_id)
    }

    pub fn remove_entry(&mut self, entry_id: ChainEntryId) -> Result<ChainEntry, ArrangerError> {
        let Some(pos) = self
            .chain
            .iter()
            .position(|entry| entry.entry_id == entry_id)
        else {
            return Err(ArrangerError::ChainEntryNotFound { entry_id });
        };
        let removed = self.chain.remove(pos);
        for entry in &mut self.chain {
            if entry.transition == SectionTransitionMode::JumpTo(entry_id) {
                entry.transition = SectionTransitionMode::ContinueNext;
            }
        }
        Ok(removed)
    }

    pub fn set_repeat_count(
        &mut self,
        entry_id: ChainEntryId,
        repeat_count: u32,
    ) -> Result<u32, ArrangerError> {
        if repeat_count == 0 {
            return Err(ArrangerError::InvalidRepeatCount {
                entry_id,
                repeat_count,
            });
        }
        let Some(entry) = self.chain.iter_mut().find(|item| item.entry_id == entry_id) else {
            return Err(ArrangerError::ChainEntryNotFound { entry_id });
        };
        let previous = entry.repeat_count;
        entry.repeat_count = repeat_count;
        Ok(previous)
    }

    pub fn increment_repeat(
        &mut self,
        entry_id: ChainEntryId,
        delta: u32,
    ) -> Result<u32, ArrangerError> {
        let Some(entry) = self.chain.iter_mut().find(|item| item.entry_id == entry_id) else {
            return Err(ArrangerError::ChainEntryNotFound { entry_id });
        };
        let next =
            entry
                .repeat_count
                .checked_add(delta)
                .ok_or(ArrangerError::ArithmeticOverflow {
                    context: "递增段落重复次数",
                })?;
        entry.repeat_count = next;
        Ok(next)
    }

    pub fn set_entry_muted(
        &mut self,
        entry_id: ChainEntryId,
        muted: bool,
    ) -> Result<bool, ArrangerError> {
        let Some(entry) = self.chain.iter_mut().find(|item| item.entry_id == entry_id) else {
            return Err(ArrangerError::ChainEntryNotFound { entry_id });
        };
        let previous = entry.muted;
        entry.muted = muted;
        Ok(previous)
    }

    pub fn set_transition(
        &mut self,
        entry_id: ChainEntryId,
        transition: SectionTransitionMode,
    ) -> Result<(), ArrangerError> {
        if let SectionTransitionMode::JumpTo(target_entry_id) = transition
            && !self
                .chain
                .iter()
                .any(|item| item.entry_id == target_entry_id)
        {
            return Err(ArrangerError::InvalidJumpTarget {
                entry_id,
                target_entry_id,
            });
        }
        let Some(entry) = self.chain.iter_mut().find(|item| item.entry_id == entry_id) else {
            return Err(ArrangerError::ChainEntryNotFound { entry_id });
        };
        entry.transition = transition;
        Ok(())
    }

    pub fn move_entry(
        &mut self,
        entry_id: ChainEntryId,
        target_index: usize,
    ) -> Result<ChainReorderSummary, ArrangerError> {
        let len = self.chain.len();
        if target_index >= len {
            return Err(ArrangerError::InvalidMoveIndex {
                index: target_index,
                len,
            });
        }
        let Some(from_index) = self.chain.iter().position(|item| item.entry_id == entry_id) else {
            return Err(ArrangerError::ChainEntryNotFound { entry_id });
        };
        if from_index != target_index {
            let entry = self.chain.remove(from_index);
            self.chain.insert(target_index, entry);
        }
        Ok(ChainReorderSummary {
            entry_id,
            from_index,
            to_index: target_index,
            total_entries: len,
        })
    }

    pub fn swap_entries(
        &mut self,
        first: ChainEntryId,
        second: ChainEntryId,
    ) -> Result<(), ArrangerError> {
        let Some(first_pos) = self.chain.iter().position(|item| item.entry_id == first) else {
            return Err(ArrangerError::ChainEntryNotFound { entry_id: first });
        };
        let Some(second_pos) = self.chain.iter().position(|item| item.entry_id == second) else {
            return Err(ArrangerError::ChainEntryNotFound { entry_id: second });
        };
        self.chain.swap(first_pos, second_pos);
        Ok(())
    }

    pub fn reorder_by_ids(&mut self, ordered_ids: &[ChainEntryId]) -> Result<(), ArrangerError> {
        if ordered_ids.len() != self.chain.len() {
            return Err(ArrangerError::InvalidReorderLength {
                expected: self.chain.len(),
                actual: ordered_ids.len(),
            });
        }
        let mut lookup: BTreeMap<ChainEntryId, ChainEntry> = BTreeMap::new();
        for entry in self.chain.drain(..) {
            lookup.insert(entry.entry_id, entry);
        }
        let mut seen = BTreeSet::new();
        let mut reordered = Vec::with_capacity(ordered_ids.len());
        let mut valid = true;
        let mut err_to_return = None;
        for id in ordered_ids {
            if !seen.insert(*id) {
                valid = false;
                err_to_return = Some(ArrangerError::DuplicateReorderId { entry_id: *id });
                break;
            }
            if let Some(entry) = lookup.remove(id) {
                reordered.push(entry);
            } else {
                valid = false;
                err_to_return = Some(ArrangerError::ChainEntryNotFound { entry_id: *id });
                break;
            }
        }
        if valid {
            self.chain = reordered;
            Ok(())
        } else {
            for entry in reordered {
                lookup.insert(entry.entry_id, entry);
            }
            self.chain = lookup.into_values().collect();
            match err_to_return {
                Some(err) => Err(err),
                None => Err(ArrangerError::EmptyChain),
            }
        }
    }

    pub fn referenced_section_ids(&self) -> BTreeSet<SectionId> {
        self.chain.iter().map(|entry| entry.section_id).collect()
    }

    pub fn unreferenced_section_ids(&self) -> BTreeSet<SectionId> {
        let referenced = self.referenced_section_ids();
        self.sections
            .keys()
            .copied()
            .filter(|id| !referenced.contains(id))
            .collect()
    }

    pub fn validate(&self) -> Result<(), ArrangerError> {
        let mut seen_entries = BTreeSet::new();
        for entry in &self.chain {
            if !seen_entries.insert(entry.entry_id) {
                return Err(ArrangerError::DuplicateChainEntryId {
                    entry_id: entry.entry_id,
                });
            }
            if entry.repeat_count == 0 {
                return Err(ArrangerError::InvalidRepeatCount {
                    entry_id: entry.entry_id,
                    repeat_count: entry.repeat_count,
                });
            }
            if !self.sections.contains_key(&entry.section_id) {
                return Err(ArrangerError::SectionNotFound {
                    section_id: entry.section_id,
                });
            }
        }
        for entry in &self.chain {
            if let SectionTransitionMode::JumpTo(target_entry_id) = entry.transition
                && !seen_entries.contains(&target_entry_id)
            {
                return Err(ArrangerError::InvalidJumpTarget {
                    entry_id: entry.entry_id,
                    target_entry_id,
                });
            }
        }
        Ok(())
    }

    pub fn flatten(&self, limits: &FlattenLimits) -> Result<FlattenPlan, ArrangerError> {
        if self.chain.is_empty() {
            return Err(ArrangerError::EmptyChain);
        }
        self.validate()?;

        let mut index_by_id: BTreeMap<ChainEntryId, usize> = BTreeMap::new();
        for (idx, entry) in self.chain.iter().enumerate() {
            index_by_id.insert(entry.entry_id, idx);
        }

        let mut spans = Vec::new();
        let mut cursor = 0u64;
        let mut skipped_muted_entries = 0usize;
        let mut jump_count = 0usize;
        let mut terminated_early = false;
        let mut current_idx = 0usize;

        while current_idx < self.chain.len() {
            let entry = &self.chain[current_idx];
            if entry.muted && !limits.include_muted {
                skipped_muted_entries = skipped_muted_entries.checked_add(1).ok_or(
                    ArrangerError::ArithmeticOverflow {
                        context: "统计静音跳过节点数量",
                    },
                )?;
            } else {
                let Some(section) = self.sections.get(&entry.section_id) else {
                    return Err(ArrangerError::SectionNotFound {
                        section_id: entry.section_id,
                    });
                };
                let source_end_tick = section.end_tick()?;
                for iteration in 1..=entry.repeat_count {
                    if spans.len() >= limits.max_expanded_spans {
                        return Err(ArrangerError::MaxExpandedSpansExceeded {
                            span_count: spans.len().saturating_add(1),
                            limit_spans: limits.max_expanded_spans,
                        });
                    }
                    let next_cursor = cursor.checked_add(section.length_ticks).ok_or(
                        ArrangerError::ArithmeticOverflow {
                            context: "推进线性展平时间游标",
                        },
                    )?;
                    if next_cursor > limits.max_expanded_ticks {
                        return Err(ArrangerError::MaxExpandedLengthExceeded {
                            total_ticks: next_cursor,
                            limit_ticks: limits.max_expanded_ticks,
                        });
                    }
                    spans.push(FlattenedSpan {
                        span_index: spans.len(),
                        entry_id: entry.entry_id,
                        section_id: section.id,
                        section_name: section.name.clone(),
                        repeat_iteration: iteration,
                        repeat_total: entry.repeat_count,
                        source_start_tick: section.start_tick,
                        source_end_tick,
                        linear_start_tick: cursor,
                        linear_end_tick: next_cursor,
                        length_ticks: section.length_ticks,
                        muted: entry.muted,
                    });
                    cursor = next_cursor;
                }
            }

            match entry.transition {
                SectionTransitionMode::ContinueNext => {
                    current_idx += 1;
                }
                SectionTransitionMode::StopAtEnd => {
                    terminated_early = true;
                    break;
                }
                SectionTransitionMode::JumpTo(target_entry_id) => {
                    jump_count =
                        jump_count
                            .checked_add(1)
                            .ok_or(ArrangerError::ArithmeticOverflow {
                                context: "累计链式跳转次数",
                            })?;
                    if jump_count > limits.max_transition_jumps {
                        return Err(ArrangerError::TransitionJumpLimitExceeded {
                            limit: limits.max_transition_jumps,
                        });
                    }
                    let Some(target_idx) = index_by_id.get(&target_entry_id).copied() else {
                        return Err(ArrangerError::InvalidJumpTarget {
                            entry_id: entry.entry_id,
                            target_entry_id,
                        });
                    };
                    current_idx = target_idx;
                }
            }
        }

        Ok(FlattenPlan {
            spans,
            total_linear_ticks: cursor,
            skipped_muted_entries,
            jump_count,
            terminated_early,
        })
    }
}

pub fn map_linear_to_source(plan: &FlattenPlan, linear_tick: u64) -> Option<LinearMapping> {
    for span in &plan.spans {
        if linear_tick >= span.linear_start_tick && linear_tick < span.linear_end_tick {
            let offset = linear_tick - span.linear_start_tick;
            let source_tick = span.source_start_tick.checked_add(offset)?;
            return Some(LinearMapping {
                span_index: span.span_index,
                entry_id: span.entry_id,
                section_id: span.section_id,
                repeat_iteration: span.repeat_iteration,
                source_tick,
                linear_tick,
            });
        }
    }
    None
}

pub fn map_source_to_linear_all(plan: &FlattenPlan, source_tick: u64) -> Vec<LinearMapping> {
    let mut results = Vec::new();
    for span in &plan.spans {
        if source_tick >= span.source_start_tick && source_tick < span.source_end_tick {
            let offset = source_tick - span.source_start_tick;
            if let Some(linear_tick) = span.linear_start_tick.checked_add(offset) {
                results.push(LinearMapping {
                    span_index: span.span_index,
                    entry_id: span.entry_id,
                    section_id: span.section_id,
                    repeat_iteration: span.repeat_iteration,
                    source_tick,
                    linear_tick,
                });
            }
        }
    }
    results
}

pub fn slice_plan_by_linear_range(
    plan: &FlattenPlan,
    start_tick: u64,
    end_tick: u64,
) -> Result<Vec<FlattenedSpan>, ArrangerError> {
    if start_tick >= end_tick || end_tick > plan.total_linear_ticks {
        return Err(ArrangerError::FlattenRegionOutOfBounds {
            start_tick,
            end_tick,
            total_ticks: plan.total_linear_ticks,
        });
    }
    let mut sliced = Vec::new();
    for span in &plan.spans {
        if span.linear_end_tick <= start_tick || span.linear_start_tick >= end_tick {
            continue;
        }
        let clipped_linear_start = span.linear_start_tick.max(start_tick);
        let clipped_linear_end = span.linear_end_tick.min(end_tick);
        let leading_offset = clipped_linear_start - span.linear_start_tick;
        let clipped_length = clipped_linear_end - clipped_linear_start;
        let clipped_source_start = span.source_start_tick.checked_add(leading_offset).ok_or(
            ArrangerError::ArithmeticOverflow {
                context: "计算切片源起始时刻",
            },
        )?;
        let clipped_source_end = clipped_source_start.checked_add(clipped_length).ok_or(
            ArrangerError::ArithmeticOverflow {
                context: "计算切片源结束时刻",
            },
        )?;
        sliced.push(FlattenedSpan {
            span_index: sliced.len(),
            entry_id: span.entry_id,
            section_id: span.section_id,
            section_name: span.section_name.clone(),
            repeat_iteration: span.repeat_iteration,
            repeat_total: span.repeat_total,
            source_start_tick: clipped_source_start,
            source_end_tick: clipped_source_end,
            linear_start_tick: clipped_linear_start,
            linear_end_tick: clipped_linear_end,
            length_ticks: clipped_length,
            muted: span.muted,
        });
    }
    Ok(sliced)
}

pub fn section_occurrence_counts(plan: &FlattenPlan) -> BTreeMap<SectionId, usize> {
    let mut counts = BTreeMap::new();
    for span in &plan.spans {
        let slot = counts.entry(span.section_id).or_insert(0);
        *slot += 1;
    }
    counts
}

pub fn total_ticks_by_section(plan: &FlattenPlan) -> BTreeMap<SectionId, u64> {
    let mut totals = BTreeMap::new();
    for span in &plan.spans {
        let slot = totals.entry(span.section_id).or_insert(0u64);
        *slot = slot.saturating_add(span.length_ticks);
    }
    totals
}

pub fn build_chain_signature(plan: &FlattenPlan) -> String {
    let mut parts = Vec::with_capacity(plan.spans.len());
    for span in &plan.spans {
        parts.push(format!(
            "S{}:{}of{}:{}..{}",
            span.section_id.0,
            span.repeat_iteration,
            span.repeat_total,
            span.linear_start_tick,
            span.linear_end_tick
        ));
    }
    parts.join("|")
}

#[cfg(test)]
mod tests;
