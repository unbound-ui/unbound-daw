use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MAX_SECTIONS: usize = 256;
const DEFAULT_MAX_CHAIN_STEPS: usize = 512;
const DEFAULT_MAX_REPEAT_PER_STEP: u32 = 64;
const DEFAULT_MAX_EXPANDED_INSTANCES: usize = 2048;
const MAX_COLOR_INDEX: u8 = 11;
const DEFAULT_HISTORY_DEPTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SectionId(u64);

impl SectionId {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChainStepId(u64);

impl ChainStepId {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ExpandedInstanceId(u64);

impl ExpandedInstanceId {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum SectionKind {
    Intro,
    #[default]
    Verse,
    PreChorus,
    Chorus,
    Bridge,
    Interlude,
    Outro,
    Custom,
}

impl SectionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Intro => "前奏",
            Self::Verse => "主歌",
            Self::PreChorus => "导歌",
            Self::Chorus => "副歌",
            Self::Bridge => "桥段",
            Self::Interlude => "间奏",
            Self::Outro => "尾奏",
            Self::Custom => "自定义段落",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReorderPolicy {
    #[default]
    AllowLocked,
    RejectLocked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrangerChainSpecError {
    EmptySectionName(SectionId),
    ZeroDurationSection(SectionId),
    InvalidColorIndex {
        section_id: SectionId,
        color_index: u8,
    },
    DuplicateSectionId(SectionId),
    OverlappingSections {
        first: SectionId,
        second: SectionId,
    },
    TooManySections {
        count: usize,
        limit: usize,
    },
    DuplicateStepId(ChainStepId),
    UnknownSectionReference {
        step_id: ChainStepId,
        section_id: SectionId,
    },
    InvalidRepeatCount {
        step_id: ChainStepId,
        repeat_count: u32,
        limit: u32,
    },
    TooManyChainSteps {
        count: usize,
        limit: usize,
    },
    TooManyExpandedInstances {
        count: usize,
        limit: usize,
    },
    StepNotFound(ChainStepId),
    LockedSectionReorderForbidden {
        step_id: ChainStepId,
        section_id: SectionId,
    },
    ReorderIndexOutOfBounds {
        index: usize,
        len: usize,
    },
    TickOverflow,
    InvalidQueryRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidConfig,
    NothingToUndo,
    NothingToRedo,
}

impl fmt::Display for ArrangerChainSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySectionName(id) => {
                write!(f, "段落名称不能为空（段落编号：{}）", id.get())
            }
            Self::ZeroDurationSection(id) => {
                write!(f, "段落时长必须大于零（段落编号：{}）", id.get())
            }
            Self::InvalidColorIndex {
                section_id,
                color_index,
            } => write!(
                f,
                "段落颜色索引超出有效范围 0..=11（段落编号：{}，当前值：{}）",
                section_id.get(),
                color_index
            ),
            Self::DuplicateSectionId(id) => {
                write!(f, "存在重复的段落编号：{}", id.get())
            }
            Self::OverlappingSections { first, second } => write!(
                f,
                "源时间线段落区间存在重叠（{} 与 {}）",
                first.get(),
                second.get()
            ),
            Self::TooManySections { count, limit } => {
                write!(f, "段落数量超出上限（当前：{}，上限：{}）", count, limit)
            }
            Self::DuplicateStepId(id) => {
                write!(f, "存在重复的编排链步骤编号：{}", id.get())
            }
            Self::UnknownSectionReference {
                step_id,
                section_id,
            } => write!(
                f,
                "编排链步骤引用了不存在的段落（步骤编号：{}，段落编号：{}）",
                step_id.get(),
                section_id.get()
            ),
            Self::InvalidRepeatCount {
                step_id,
                repeat_count,
                limit,
            } => write!(
                f,
                "编排链步骤重复次数无效（步骤编号：{}，重复次数：{}，允许范围：1..={}）",
                step_id.get(),
                repeat_count,
                limit
            ),
            Self::TooManyChainSteps { count, limit } => {
                write!(
                    f,
                    "编排链步骤数量超出上限（当前：{}，上限：{}）",
                    count, limit
                )
            }
            Self::TooManyExpandedInstances { count, limit } => {
                write!(
                    f,
                    "展开后的段落实例总数超出上限（当前：{}，上限：{}）",
                    count, limit
                )
            }
            Self::StepNotFound(id) => {
                write!(f, "未找到指定的编排链步骤编号：{}", id.get())
            }
            Self::LockedSectionReorderForbidden {
                step_id,
                section_id,
            } => write!(
                f,
                "当前策略禁止重排已锁定的段落（步骤编号：{}，段落编号：{}）",
                step_id.get(),
                section_id.get()
            ),
            Self::ReorderIndexOutOfBounds { index, len } => {
                write!(f, "目标重排位置越界（索引：{}，当前长度：{}）", index, len)
            }
            Self::TickOverflow => write!(f, "时间刻度计算发生正向溢出"),
            Self::InvalidQueryRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "查询区间无效，结束刻度必须大于起始刻度（起始：{}，结束：{}）",
                start_tick, end_tick
            ),
            Self::InvalidConfig => write!(f, "编曲轨校验配置项必须全部大于零"),
            Self::NothingToUndo => write!(f, "编排历史栈为空，无可撤销记录"),
            Self::NothingToRedo => write!(f, "编排重做栈为空，无可重做记录"),
        }
    }
}

impl std::error::Error for ArrangerChainSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangerSectionSpec {
    pub id: SectionId,
    pub name: String,
    pub kind: SectionKind,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub color_index: u8,
    pub locked: bool,
}

impl ArrangerSectionSpec {
    pub fn end_tick(&self) -> Result<u64, ArrangerChainSpecError> {
        self.start_tick
            .checked_add(self.duration_ticks)
            .ok_or(ArrangerChainSpecError::TickOverflow)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainStepSpec {
    pub step_id: ChainStepId,
    pub section_id: SectionId,
    pub repeat_count: u32,
    pub enabled: bool,
    pub label_override: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainValidationConfig {
    pub max_sections: usize,
    pub max_chain_steps: usize,
    pub max_repeat_per_step: u32,
    pub max_expanded_instances: usize,
}

impl Default for ChainValidationConfig {
    fn default() -> Self {
        Self {
            max_sections: DEFAULT_MAX_SECTIONS,
            max_chain_steps: DEFAULT_MAX_CHAIN_STEPS,
            max_repeat_per_step: DEFAULT_MAX_REPEAT_PER_STEP,
            max_expanded_instances: DEFAULT_MAX_EXPANDED_INSTANCES,
        }
    }
}

impl ChainValidationConfig {
    pub fn validate(self) -> Result<(), ArrangerChainSpecError> {
        if self.max_sections == 0
            || self.max_chain_steps == 0
            || self.max_repeat_per_step == 0
            || self.max_expanded_instances == 0
        {
            return Err(ArrangerChainSpecError::InvalidConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangerChainPlan {
    pub sections: BTreeMap<SectionId, ArrangerSectionSpec>,
    pub steps: Vec<ChainStepSpec>,
    pub config: ChainValidationConfig,
}

impl ArrangerChainPlan {
    pub fn new(config: ChainValidationConfig) -> Result<Self, ArrangerChainSpecError> {
        config.validate()?;
        Ok(Self {
            sections: BTreeMap::new(),
            steps: Vec::new(),
            config,
        })
    }

    pub fn from_parts(
        sections: Vec<ArrangerSectionSpec>,
        steps: Vec<ChainStepSpec>,
        config: ChainValidationConfig,
    ) -> Result<Self, ArrangerChainSpecError> {
        config.validate()?;
        let mut section_map = BTreeMap::new();
        for section in sections {
            if section_map.contains_key(&section.id) {
                return Err(ArrangerChainSpecError::DuplicateSectionId(section.id));
            }
            section_map.insert(section.id, section);
        }
        let plan = Self {
            sections: section_map,
            steps,
            config,
        };
        plan.validate()?;
        Ok(plan)
    }

    pub fn validate(&self) -> Result<(), ArrangerChainSpecError> {
        self.config.validate()?;
        if self.sections.len() > self.config.max_sections {
            return Err(ArrangerChainSpecError::TooManySections {
                count: self.sections.len(),
                limit: self.config.max_sections,
            });
        }
        if self.steps.len() > self.config.max_chain_steps {
            return Err(ArrangerChainSpecError::TooManyChainSteps {
                count: self.steps.len(),
                limit: self.config.max_chain_steps,
            });
        }

        let mut ordered_ranges: Vec<(u64, u64, SectionId)> =
            Vec::with_capacity(self.sections.len());
        for (key, section) in &self.sections {
            if *key != section.id {
                return Err(ArrangerChainSpecError::DuplicateSectionId(section.id));
            }
            if section.name.trim().is_empty() {
                return Err(ArrangerChainSpecError::EmptySectionName(section.id));
            }
            if section.duration_ticks == 0 {
                return Err(ArrangerChainSpecError::ZeroDurationSection(section.id));
            }
            if section.color_index > MAX_COLOR_INDEX {
                return Err(ArrangerChainSpecError::InvalidColorIndex {
                    section_id: section.id,
                    color_index: section.color_index,
                });
            }
            let end_tick = section.end_tick()?;
            ordered_ranges.push((section.start_tick, end_tick, section.id));
        }
        ordered_ranges.sort_by_key(|item| (item.0, item.1, item.2));
        for pair in ordered_ranges.windows(2) {
            if pair[1].0 < pair[0].1 {
                return Err(ArrangerChainSpecError::OverlappingSections {
                    first: pair[0].2,
                    second: pair[1].2,
                });
            }
        }

        let mut seen_steps = BTreeSet::new();
        let mut expanded_total: usize = 0;
        for step in &self.steps {
            if !seen_steps.insert(step.step_id) {
                return Err(ArrangerChainSpecError::DuplicateStepId(step.step_id));
            }
            if !self.sections.contains_key(&step.section_id) {
                return Err(ArrangerChainSpecError::UnknownSectionReference {
                    step_id: step.step_id,
                    section_id: step.section_id,
                });
            }
            if step.repeat_count == 0 || step.repeat_count > self.config.max_repeat_per_step {
                return Err(ArrangerChainSpecError::InvalidRepeatCount {
                    step_id: step.step_id,
                    repeat_count: step.repeat_count,
                    limit: self.config.max_repeat_per_step,
                });
            }
            if step.enabled {
                let repeat_usize = usize::try_from(step.repeat_count).map_err(|_| {
                    ArrangerChainSpecError::TooManyExpandedInstances {
                        count: usize::MAX,
                        limit: self.config.max_expanded_instances,
                    }
                })?;
                expanded_total = expanded_total.checked_add(repeat_usize).ok_or(
                    ArrangerChainSpecError::TooManyExpandedInstances {
                        count: usize::MAX,
                        limit: self.config.max_expanded_instances,
                    },
                )?;
                if expanded_total > self.config.max_expanded_instances {
                    return Err(ArrangerChainSpecError::TooManyExpandedInstances {
                        count: expanded_total,
                        limit: self.config.max_expanded_instances,
                    });
                }
            }
        }

        Ok(())
    }

    pub fn reorder_step(
        &mut self,
        step_id: ChainStepId,
        target_index: usize,
        policy: ReorderPolicy,
    ) -> Result<ReorderOperationSummary, ArrangerChainSpecError> {
        self.validate()?;
        let len = self.steps.len();
        if target_index >= len {
            return Err(ArrangerChainSpecError::ReorderIndexOutOfBounds {
                index: target_index,
                len,
            });
        }
        let Some(from_index) = self.steps.iter().position(|s| s.step_id == step_id) else {
            return Err(ArrangerChainSpecError::StepNotFound(step_id));
        };
        let section_id = self.steps[from_index].section_id;
        if policy == ReorderPolicy::RejectLocked
            && self
                .sections
                .get(&section_id)
                .map(|s| s.locked)
                .unwrap_or(false)
        {
            return Err(ArrangerChainSpecError::LockedSectionReorderForbidden {
                step_id,
                section_id,
            });
        }
        let moved = self.steps.remove(from_index);
        self.steps.insert(target_index, moved);
        let moved_span = from_index.abs_diff(target_index);
        Ok(ReorderOperationSummary {
            step_id,
            section_id,
            from_index,
            to_index: target_index,
            shifted_step_count: moved_span,
        })
    }

    pub fn set_step_repeat(
        &mut self,
        step_id: ChainStepId,
        repeat_count: u32,
    ) -> Result<(), ArrangerChainSpecError> {
        if repeat_count == 0 || repeat_count > self.config.max_repeat_per_step {
            return Err(ArrangerChainSpecError::InvalidRepeatCount {
                step_id,
                repeat_count,
                limit: self.config.max_repeat_per_step,
            });
        }
        let Some(pos) = self.steps.iter().position(|s| s.step_id == step_id) else {
            return Err(ArrangerChainSpecError::StepNotFound(step_id));
        };
        let previous = self.steps[pos].repeat_count;
        self.steps[pos].repeat_count = repeat_count;
        if let Err(err) = self.validate() {
            self.steps[pos].repeat_count = previous;
            return Err(err);
        }
        Ok(())
    }

    pub fn expand(&self) -> Result<ExpandedArrangement, ArrangerChainSpecError> {
        self.validate()?;
        let mut instances = Vec::new();
        let mut cursor_tick: u64 = 0;
        let mut next_instance_id: u64 = 1;
        let mut active_step_count: usize = 0;
        let mut skipped_step_count: usize = 0;

        for step in &self.steps {
            if !step.enabled {
                skipped_step_count = skipped_step_count.saturating_add(1);
                continue;
            }
            active_step_count = active_step_count.saturating_add(1);
            let Some(section) = self.sections.get(&step.section_id) else {
                return Err(ArrangerChainSpecError::UnknownSectionReference {
                    step_id: step.step_id,
                    section_id: step.section_id,
                });
            };
            let source_end_tick = section.end_tick()?;
            let display_label = step
                .label_override
                .clone()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| section.name.clone());

            for repeat_index in 0..step.repeat_count {
                let dest_end_tick = cursor_tick
                    .checked_add(section.duration_ticks)
                    .ok_or(ArrangerChainSpecError::TickOverflow)?;
                instances.push(ExpandedSectionInstance {
                    instance_id: ExpandedInstanceId::new(next_instance_id),
                    step_id: step.step_id,
                    section_id: section.id,
                    section_kind: section.kind,
                    label: display_label.clone(),
                    repeat_index,
                    repeat_total: step.repeat_count,
                    source_start_tick: section.start_tick,
                    source_end_tick,
                    dest_start_tick: cursor_tick,
                    dest_end_tick,
                    duration_ticks: section.duration_ticks,
                });
                cursor_tick = dest_end_tick;
                next_instance_id = next_instance_id
                    .checked_add(1)
                    .ok_or(ArrangerChainSpecError::TickOverflow)?;
            }
        }

        Ok(ExpandedArrangement {
            instances,
            total_duration_ticks: cursor_tick,
            active_step_count,
            skipped_step_count,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReorderOperationSummary {
    pub step_id: ChainStepId,
    pub section_id: SectionId,
    pub from_index: usize,
    pub to_index: usize,
    pub shifted_step_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedSectionInstance {
    pub instance_id: ExpandedInstanceId,
    pub step_id: ChainStepId,
    pub section_id: SectionId,
    pub section_kind: SectionKind,
    pub label: String,
    pub repeat_index: u32,
    pub repeat_total: u32,
    pub source_start_tick: u64,
    pub source_end_tick: u64,
    pub dest_start_tick: u64,
    pub dest_end_tick: u64,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedArrangement {
    pub instances: Vec<ExpandedSectionInstance>,
    pub total_duration_ticks: u64,
    pub active_step_count: usize,
    pub skipped_step_count: usize,
}

impl ExpandedArrangement {
    pub fn build_reorder_mapping(&self) -> ReorderMapping {
        let mut by_section: BTreeMap<SectionId, Vec<usize>> = BTreeMap::new();
        for (idx, inst) in self.instances.iter().enumerate() {
            by_section.entry(inst.section_id).or_default().push(idx);
        }
        ReorderMapping {
            instances: self.instances.clone(),
            by_section,
            total_duration_ticks: self.total_duration_ticks,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestTickMapping {
    pub instance_id: ExpandedInstanceId,
    pub step_id: ChainStepId,
    pub section_id: SectionId,
    pub repeat_index: u32,
    pub dest_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceTickMapping {
    pub instance_id: ExpandedInstanceId,
    pub step_id: ChainStepId,
    pub section_id: SectionId,
    pub repeat_index: u32,
    pub source_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceSegmentMapping {
    pub instance_id: ExpandedInstanceId,
    pub step_id: ChainStepId,
    pub section_id: SectionId,
    pub repeat_index: u32,
    pub dest_start_tick: u64,
    pub dest_end_tick: u64,
    pub source_start_tick: u64,
    pub source_end_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReorderMapping {
    instances: Vec<ExpandedSectionInstance>,
    by_section: BTreeMap<SectionId, Vec<usize>>,
    total_duration_ticks: u64,
}

impl ReorderMapping {
    pub fn total_duration_ticks(&self) -> u64 {
        self.total_duration_ticks
    }

    pub fn instance_count(&self) -> usize {
        self.instances.len()
    }

    pub fn map_dest_tick_to_source(&self, dest_tick: u64) -> Option<SourceTickMapping> {
        if dest_tick >= self.total_duration_ticks {
            return None;
        }
        let idx = self
            .instances
            .partition_point(|inst| inst.dest_end_tick <= dest_tick);
        let inst = self.instances.get(idx)?;
        if dest_tick < inst.dest_start_tick || dest_tick >= inst.dest_end_tick {
            return None;
        }
        let offset = dest_tick.checked_sub(inst.dest_start_tick)?;
        let source_tick = inst.source_start_tick.checked_add(offset)?;
        Some(SourceTickMapping {
            instance_id: inst.instance_id,
            step_id: inst.step_id,
            section_id: inst.section_id,
            repeat_index: inst.repeat_index,
            source_tick,
        })
    }

    pub fn map_source_tick_to_dest(
        &self,
        section_id: SectionId,
        source_tick: u64,
    ) -> Vec<DestTickMapping> {
        let Some(indices) = self.by_section.get(&section_id) else {
            return Vec::new();
        };
        let mut results = Vec::new();
        for idx in indices {
            if let Some(inst) = self.instances.get(*idx)
                && source_tick >= inst.source_start_tick
                && source_tick < inst.source_end_tick
                && let Some(offset) = source_tick.checked_sub(inst.source_start_tick)
                && let Some(dest_tick) = inst.dest_start_tick.checked_add(offset)
            {
                results.push(DestTickMapping {
                    instance_id: inst.instance_id,
                    step_id: inst.step_id,
                    section_id: inst.section_id,
                    repeat_index: inst.repeat_index,
                    dest_tick,
                });
            }
        }
        results
    }

    pub fn map_dest_range_to_source_segments(
        &self,
        dest_start_tick: u64,
        dest_end_tick: u64,
    ) -> Result<Vec<SourceSegmentMapping>, ArrangerChainSpecError> {
        if dest_end_tick <= dest_start_tick {
            return Err(ArrangerChainSpecError::InvalidQueryRange {
                start_tick: dest_start_tick,
                end_tick: dest_end_tick,
            });
        }
        let mut segments = Vec::new();
        let start_idx = self
            .instances
            .partition_point(|inst| inst.dest_end_tick <= dest_start_tick);
        for inst in self.instances.iter().skip(start_idx) {
            if inst.dest_start_tick >= dest_end_tick {
                break;
            }
            let seg_dest_start = dest_start_tick.max(inst.dest_start_tick);
            let seg_dest_end = dest_end_tick.min(inst.dest_end_tick);
            if seg_dest_end <= seg_dest_start {
                continue;
            }
            let start_offset = seg_dest_start
                .checked_sub(inst.dest_start_tick)
                .ok_or(ArrangerChainSpecError::TickOverflow)?;
            let end_offset = seg_dest_end
                .checked_sub(inst.dest_start_tick)
                .ok_or(ArrangerChainSpecError::TickOverflow)?;
            let seg_source_start = inst
                .source_start_tick
                .checked_add(start_offset)
                .ok_or(ArrangerChainSpecError::TickOverflow)?;
            let seg_source_end = inst
                .source_start_tick
                .checked_add(end_offset)
                .ok_or(ArrangerChainSpecError::TickOverflow)?;
            segments.push(SourceSegmentMapping {
                instance_id: inst.instance_id,
                step_id: inst.step_id,
                section_id: inst.section_id,
                repeat_index: inst.repeat_index,
                dest_start_tick: seg_dest_start,
                dest_end_tick: seg_dest_end,
                source_start_tick: seg_source_start,
                source_end_tick: seg_source_end,
            });
        }
        Ok(segments)
    }

    pub fn verify_lossless_coverage(&self) -> bool {
        let mut cursor: u64 = 0;
        for inst in &self.instances {
            if inst.dest_start_tick != cursor {
                return false;
            }
            let Some(expected_end) = inst.dest_start_tick.checked_add(inst.duration_ticks) else {
                return false;
            };
            let Some(expected_src_end) = inst.source_start_tick.checked_add(inst.duration_ticks)
            else {
                return false;
            };
            if inst.dest_end_tick != expected_end || inst.source_end_tick != expected_src_end {
                return false;
            }
            cursor = expected_end;
        }
        cursor == self.total_duration_ticks
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainDiffSummary {
    pub before_total_duration_ticks: u64,
    pub after_total_duration_ticks: u64,
    pub before_instance_count: usize,
    pub after_instance_count: usize,
    pub moved_step_ids: Vec<ChainStepId>,
    pub added_step_ids: Vec<ChainStepId>,
    pub removed_step_ids: Vec<ChainStepId>,
}

pub fn diff_expanded_arrangements(
    before: &ExpandedArrangement,
    after: &ExpandedArrangement,
) -> ChainDiffSummary {
    let mut before_order: BTreeMap<ChainStepId, usize> = BTreeMap::new();
    for inst in &before.instances {
        let next = before_order.len();
        before_order.entry(inst.step_id).or_insert(next);
    }
    let mut after_order: BTreeMap<ChainStepId, usize> = BTreeMap::new();
    for inst in &after.instances {
        let next = after_order.len();
        after_order.entry(inst.step_id).or_insert(next);
    }

    let mut moved_step_ids = Vec::new();
    let mut added_step_ids = Vec::new();
    let mut removed_step_ids = Vec::new();

    for (step_id, before_pos) in &before_order {
        match after_order.get(step_id) {
            Some(after_pos) if after_pos != before_pos => moved_step_ids.push(*step_id),
            None => removed_step_ids.push(*step_id),
            Some(_) => {}
        }
    }
    for step_id in after_order.keys() {
        if !before_order.contains_key(step_id) {
            added_step_ids.push(*step_id);
        }
    }

    ChainDiffSummary {
        before_total_duration_ticks: before.total_duration_ticks,
        after_total_duration_ticks: after.total_duration_ticks,
        before_instance_count: before.instances.len(),
        after_instance_count: after.instances.len(),
        moved_step_ids,
        added_step_ids,
        removed_step_ids,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainReorderHistory {
    undo_stack: Vec<ArrangerChainPlan>,
    redo_stack: Vec<ArrangerChainPlan>,
    max_depth: usize,
}

impl Default for ChainReorderHistory {
    fn default() -> Self {
        Self::new(DEFAULT_HISTORY_DEPTH)
    }
}

impl ChainReorderHistory {
    pub fn new(max_depth: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth: max_depth.max(1),
        }
    }

    pub fn record_before_edit(&mut self, snapshot: ArrangerChainPlan) {
        if self.undo_stack.len() >= self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snapshot);
        self.redo_stack.clear();
    }

    pub fn undo(
        &mut self,
        current: ArrangerChainPlan,
    ) -> Result<ArrangerChainPlan, ArrangerChainSpecError> {
        let previous = self
            .undo_stack
            .pop()
            .ok_or(ArrangerChainSpecError::NothingToUndo)?;
        if self.redo_stack.len() >= self.max_depth {
            self.redo_stack.remove(0);
        }
        self.redo_stack.push(current);
        Ok(previous)
    }

    pub fn redo(
        &mut self,
        current: ArrangerChainPlan,
    ) -> Result<ArrangerChainPlan, ArrangerChainSpecError> {
        let next = self
            .redo_stack
            .pop()
            .ok_or(ArrangerChainSpecError::NothingToRedo)?;
        if self.undo_stack.len() >= self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(current);
        Ok(next)
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }
}

#[cfg(test)]
mod tests;
