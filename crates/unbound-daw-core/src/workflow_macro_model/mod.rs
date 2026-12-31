#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const WORKFLOW_MACRO_SCHEMA_VERSION: u32 = 1;
pub const WORKFLOW_MACRO_MAX_STEPS: usize = 64;
pub const WORKFLOW_MACRO_MAX_EDGES: usize = 128;
pub const WORKFLOW_MACRO_MAX_UNDO_DEPTH: usize = 8;
pub const WORKFLOW_MACRO_MAX_LABEL_LEN: usize = 64;
pub const WORKFLOW_MACRO_MAX_META_ENTRIES: usize = 32;
pub const WORKFLOW_MACRO_MAX_PARAMS: usize = 16;

const FNV1A_64_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WorkflowMacroError {
    #[error("宏命令标识无效：{reason}")]
    InvalidMacroId { reason: String },
    #[error("宏命令名称无效：{reason}")]
    InvalidMacroName { reason: String },
    #[error("工作流宏命令为空，至少需要一个步骤")]
    EmptyWorkflow,
    #[error("步骤数量超出上限：当前 {count}，最大允许 {max}")]
    TooManySteps { count: usize, max: usize },
    #[error("连线数量超出上限：当前 {count}，最大允许 {max}")]
    TooManyEdges { count: usize, max: usize },
    #[error("元数据条目超出上限：当前 {count}，最大允许 {max}")]
    TooManyMetaEntries { count: usize, max: usize },
    #[error("步骤槽位 {step_index} 的参数数量超出上限：当前 {count}，最大允许 {max}")]
    TooManyParams {
        step_index: usize,
        count: usize,
        max: usize,
    },
    #[error("步骤槽位索引越界：当前 {index}，最大允许小于 {max}")]
    InvalidSlotIndex { index: usize, max: usize },
    #[error("步骤槽位索引重复：{index}")]
    DuplicateSlotIndex { index: usize },
    #[error("步骤槽位 {index} 已被占用")]
    StepSlotOccupied { index: usize },
    #[error("步骤槽位 {index} 为空")]
    StepSlotEmpty { index: usize },
    #[error("步骤槽位 {index} 的标签无效：{reason}")]
    InvalidLabel { index: usize, reason: String },
    #[error("步骤槽位 {index} 的命令标识无效：{reason}")]
    InvalidCommandId { index: usize, reason: String },
    #[error("步骤槽位 {index} 的条件键无效：{reason}")]
    InvalidConditionKey { index: usize, reason: String },
    #[error("从槽位 {from} 跳转到槽位 {target} 无效：{reason}")]
    InvalidJumpTarget {
        from: usize,
        target: usize,
        reason: String,
    },
    #[error("不允许自循环跳转：槽位 {slot}")]
    SelfLoopNotAllowed { slot: usize },
    #[error("存在重复连线：从槽位 {from} 到槽位 {to}")]
    DuplicateEdge { from: usize, to: usize },
    #[error("检测到有向环路，涉及槽位 {slot}")]
    CycleDetected { slot: usize },
    #[error("撤销分组嵌套深度超限：槽位 {slot} 当前深度 {depth}，最大允许 {max}")]
    UndoDepthExceeded {
        slot: usize,
        depth: usize,
        max: usize,
    },
    #[error("撤销分组结束位置异常：槽位 {slot} 没有对应的开始标记")]
    UndoGroupUnderflow { slot: usize },
    #[error("存在未闭合的撤销分组：数量 {open_count}")]
    UnclosedUndoGroup { open_count: usize },
    #[error("撤销分组不匹配：槽位 {slot} 开启了 {open_group}，但尝试闭合 {close_group}")]
    UndoGroupMismatch {
        slot: usize,
        open_group: String,
        close_group: String,
    },
    #[error("步骤槽位 {slot} 的撤销分组名称无效：{reason}")]
    InvalidUndoGroupName { slot: usize, reason: String },
    #[error("条件跳转跨越了未对齐的撤销分组边界：从槽位 {from} 到槽位 {to}")]
    UndoBoundaryCrossed { from: usize, to: usize },
    #[error("缺少架构版本号字段 schema_version")]
    MissingSchemaVersion,
    #[error("不支持的架构版本号：当前 {found}，最高支持 {max_supported}")]
    UnsupportedSchemaVersion { found: u32, max_supported: u32 },
    #[error("校验和不匹配：目标值 {want}，实际值 {got}")]
    ChecksumMismatch { want: String, got: String },
    #[error("JSON 序列化失败：{message}")]
    Serialization { message: String },
    #[error("JSON 反序列化失败：{message}")]
    Deserialization { message: String },
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum MacroExecutionMode {
    #[default]
    Sequence,
    Dag,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ConditionOp {
    #[default]
    Equals,
    NotEquals,
    GreaterThan,
    LessThan,
    IsTrue,
    IsFalse,
    Exists,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchCondition {
    pub key: String,
    pub op: ConditionOp,
    pub operand: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JumpRule {
    pub condition: BranchCondition,
    pub target_slot: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UndoGroupAction {
    #[default]
    None,
    Begin {
        group_name: String,
    },
    End {
        group_name: String,
    },
    Atomic {
        group_name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroStep {
    pub slot_index: usize,
    pub label: String,
    pub command_id: String,
    pub params: BTreeMap<String, String>,
    pub enabled: bool,
    pub undo_action: UndoGroupAction,
    pub next_slot: Option<usize>,
    pub conditional_jumps: Vec<JumpRule>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MacroEdgeKind {
    Sequential,
    Conditional,
    Fallback,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroEdge {
    pub from_slot: usize,
    pub to_slot: usize,
    pub kind: MacroEdgeKind,
    pub condition: Option<BranchCondition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowMacroSpec {
    pub macro_id: String,
    pub name: String,
    pub mode: MacroExecutionMode,
    pub entry_slot: usize,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowMacro {
    pub spec: WorkflowMacroSpec,
    pub steps: Vec<MacroStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoSpan {
    pub group_name: String,
    pub start_slot: usize,
    pub end_slot: usize,
    pub depth: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroValidationReport {
    pub step_count: usize,
    pub edge_count: usize,
    pub execution_order: Vec<usize>,
    pub reachable_slots: Vec<usize>,
    pub unreachable_slots: Vec<usize>,
    pub undo_spans: Vec<UndoSpan>,
    pub max_undo_depth: usize,
    pub checksum_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowMacroEnvelope {
    pub schema_version: u32,
    pub checksum_hex: String,
    pub workflow: WorkflowMacro,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedStepSlotTable {
    slots: [Option<MacroStep>; WORKFLOW_MACRO_MAX_STEPS],
}

impl Default for FixedStepSlotTable {
    fn default() -> Self {
        Self::new()
    }
}

impl FixedStepSlotTable {
    pub fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| None),
        }
    }

    pub const fn capacity(&self) -> usize {
        WORKFLOW_MACRO_MAX_STEPS
    }

    pub fn occupied_count(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }

    pub fn free_count(&self) -> usize {
        WORKFLOW_MACRO_MAX_STEPS.saturating_sub(self.occupied_count())
    }

    pub fn insert(&mut self, step: MacroStep) -> Result<(), WorkflowMacroError> {
        let index = step.slot_index;
        let slot_ref = self
            .slots
            .get_mut(index)
            .ok_or(WorkflowMacroError::InvalidSlotIndex {
                index,
                max: WORKFLOW_MACRO_MAX_STEPS,
            })?;
        if slot_ref.is_some() {
            return Err(WorkflowMacroError::StepSlotOccupied { index });
        }
        *slot_ref = Some(step);
        Ok(())
    }

    pub fn remove(&mut self, index: usize) -> Result<MacroStep, WorkflowMacroError> {
        let slot_ref = self
            .slots
            .get_mut(index)
            .ok_or(WorkflowMacroError::InvalidSlotIndex {
                index,
                max: WORKFLOW_MACRO_MAX_STEPS,
            })?;
        slot_ref
            .take()
            .ok_or(WorkflowMacroError::StepSlotEmpty { index })
    }

    pub fn get(&self, index: usize) -> Result<&MacroStep, WorkflowMacroError> {
        let slot_ref = self
            .slots
            .get(index)
            .ok_or(WorkflowMacroError::InvalidSlotIndex {
                index,
                max: WORKFLOW_MACRO_MAX_STEPS,
            })?;
        slot_ref
            .as_ref()
            .ok_or(WorkflowMacroError::StepSlotEmpty { index })
    }

    pub fn contains(&self, index: usize) -> bool {
        self.slots.get(index).is_some_and(Option::is_some)
    }

    pub fn to_sorted_steps(&self) -> Vec<MacroStep> {
        self.slots.iter().flatten().cloned().collect()
    }

    pub fn from_steps(steps: &[MacroStep]) -> Result<Self, WorkflowMacroError> {
        if steps.len() > WORKFLOW_MACRO_MAX_STEPS {
            return Err(WorkflowMacroError::TooManySteps {
                count: steps.len(),
                max: WORKFLOW_MACRO_MAX_STEPS,
            });
        }
        let mut table = Self::new();
        for step in steps {
            let index = step.slot_index;
            let slot_ref =
                table
                    .slots
                    .get_mut(index)
                    .ok_or(WorkflowMacroError::InvalidSlotIndex {
                        index,
                        max: WORKFLOW_MACRO_MAX_STEPS,
                    })?;
            if slot_ref.is_some() {
                return Err(WorkflowMacroError::DuplicateSlotIndex { index });
            }
            *slot_ref = Some(step.clone());
        }
        Ok(table)
    }
}

fn validate_non_empty_trimmed(value: &str, max_len: usize, field_name: &str) -> Result<(), String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("{field_name}不能为空"));
    }
    if trimmed.chars().count() > max_len {
        return Err(format!("{field_name}长度超过限制 {max_len}"));
    }
    Ok(())
}

fn validate_spec(spec: &WorkflowMacroSpec) -> Result<(), WorkflowMacroError> {
    if let Err(reason) = validate_non_empty_trimmed(&spec.macro_id, WORKFLOW_MACRO_MAX_LABEL_LEN, "宏命令标识")
    {
        return Err(WorkflowMacroError::InvalidMacroId { reason });
    }
    if let Err(reason) = validate_non_empty_trimmed(&spec.name, WORKFLOW_MACRO_MAX_LABEL_LEN, "宏命令名称")
    {
        return Err(WorkflowMacroError::InvalidMacroName { reason });
    }
    if spec.entry_slot >= WORKFLOW_MACRO_MAX_STEPS {
        return Err(WorkflowMacroError::InvalidSlotIndex {
            index: spec.entry_slot,
            max: WORKFLOW_MACRO_MAX_STEPS,
        });
    }
    if spec.metadata.len() > WORKFLOW_MACRO_MAX_META_ENTRIES {
        return Err(WorkflowMacroError::TooManyMetaEntries {
            count: spec.metadata.len(),
            max: WORKFLOW_MACRO_MAX_META_ENTRIES,
        });
    }
    Ok(())
}

fn validate_undo_group_name(slot: usize, name: &str) -> Result<(), WorkflowMacroError> {
    validate_non_empty_trimmed(name, WORKFLOW_MACRO_MAX_LABEL_LEN, "撤销分组名称")
        .map_err(|reason| WorkflowMacroError::InvalidUndoGroupName { slot, reason })
}

fn validate_step(step: &MacroStep) -> Result<(), WorkflowMacroError> {
    let index = step.slot_index;
    if index >= WORKFLOW_MACRO_MAX_STEPS {
        return Err(WorkflowMacroError::InvalidSlotIndex {
            index,
            max: WORKFLOW_MACRO_MAX_STEPS,
        });
    }
    if let Err(reason) = validate_non_empty_trimmed(&step.label, WORKFLOW_MACRO_MAX_LABEL_LEN, "标签") {
        return Err(WorkflowMacroError::InvalidLabel { index, reason });
    }
    if let Err(reason) =
        validate_non_empty_trimmed(&step.command_id, WORKFLOW_MACRO_MAX_LABEL_LEN, "命令标识")
    {
        return Err(WorkflowMacroError::InvalidCommandId { index, reason });
    }
    if step.params.len() > WORKFLOW_MACRO_MAX_PARAMS {
        return Err(WorkflowMacroError::TooManyParams {
            step_index: index,
            count: step.params.len(),
            max: WORKFLOW_MACRO_MAX_PARAMS,
        });
    }
    match &step.undo_action {
        UndoGroupAction::None => {}
        UndoGroupAction::Begin { group_name }
        | UndoGroupAction::End { group_name }
        | UndoGroupAction::Atomic { group_name } => {
            validate_undo_group_name(index, group_name)?;
        }
    }
    for jump in &step.conditional_jumps {
        if let Err(reason) =
            validate_non_empty_trimmed(&jump.condition.key, WORKFLOW_MACRO_MAX_LABEL_LEN, "条件键")
        {
            return Err(WorkflowMacroError::InvalidConditionKey { index, reason });
        }
    }
    Ok(())
}

fn collect_edges(
    table: &FixedStepSlotTable,
    sorted_steps: &[MacroStep],
    mode: MacroExecutionMode,
) -> Result<Vec<MacroEdge>, WorkflowMacroError> {
    let mut edges = Vec::new();
    let mut seen_pairs = BTreeSet::new();

    for step in sorted_steps {
        let from = step.slot_index;
        if let Some(target) = step.next_slot {
            if target == from {
                return Err(WorkflowMacroError::SelfLoopNotAllowed { slot: from });
            }
            if target >= WORKFLOW_MACRO_MAX_STEPS {
                return Err(WorkflowMacroError::InvalidJumpTarget {
                    from,
                    target,
                    reason: format!("目标槽位越界，最大允许小于 {WORKFLOW_MACRO_MAX_STEPS}"),
                });
            }
            if !table.contains(target) {
                return Err(WorkflowMacroError::InvalidJumpTarget {
                    from,
                    target,
                    reason: "目标槽位为空".to_string(),
                });
            }
            if !seen_pairs.insert((from, target)) {
                return Err(WorkflowMacroError::DuplicateEdge { from, to: target });
            }
            edges.push(MacroEdge {
                from_slot: from,
                to_slot: target,
                kind: MacroEdgeKind::Sequential,
                condition: None,
            });
        }

        if mode == MacroExecutionMode::Sequence && !step.conditional_jumps.is_empty() {
            return Err(WorkflowMacroError::InvalidJumpTarget {
                from,
                target: step.conditional_jumps[0].target_slot,
                reason: "顺序模式不支持条件跳转，请切换为有向无环图模式".to_string(),
            });
        }

        for jump in &step.conditional_jumps {
            let target = jump.target_slot;
            if target == from {
                return Err(WorkflowMacroError::SelfLoopNotAllowed { slot: from });
            }
            if target >= WORKFLOW_MACRO_MAX_STEPS {
                return Err(WorkflowMacroError::InvalidJumpTarget {
                    from,
                    target,
                    reason: format!("目标槽位越界，最大允许小于 {WORKFLOW_MACRO_MAX_STEPS}"),
                });
            }
            if !table.contains(target) {
                return Err(WorkflowMacroError::InvalidJumpTarget {
                    from,
                    target,
                    reason: "目标槽位为空".to_string(),
                });
            }
            if !seen_pairs.insert((from, target)) {
                return Err(WorkflowMacroError::DuplicateEdge { from, to: target });
            }
            edges.push(MacroEdge {
                from_slot: from,
                to_slot: target,
                kind: MacroEdgeKind::Conditional,
                condition: Some(jump.condition.clone()),
            });
        }

        if edges.len() > WORKFLOW_MACRO_MAX_EDGES {
            return Err(WorkflowMacroError::TooManyEdges {
                count: edges.len(),
                max: WORKFLOW_MACRO_MAX_EDGES,
            });
        }
    }

    Ok(edges)
}

fn compute_topological_order(
    sorted_steps: &[MacroStep],
    edges: &[MacroEdge],
) -> Result<Vec<usize>, WorkflowMacroError> {
    let mut in_degree: BTreeMap<usize, usize> = BTreeMap::new();
    let mut adjacency: BTreeMap<usize, Vec<usize>> = BTreeMap::new();

    for step in sorted_steps {
        in_degree.insert(step.slot_index, 0);
        adjacency.insert(step.slot_index, Vec::new());
    }

    for edge in edges {
        if let Some(list) = adjacency.get_mut(&edge.from_slot) {
            list.push(edge.to_slot);
        }
        if let Some(deg) = in_degree.get_mut(&edge.to_slot) {
            *deg = deg.saturating_add(1);
        }
    }

    let mut ready: BTreeSet<usize> = in_degree
        .iter()
        .filter_map(|(slot, deg)| if *deg == 0 { Some(*slot) } else { None })
        .collect();

    let mut order = Vec::with_capacity(sorted_steps.len());

    while let Some(current) = ready.pop_first() {
        order.push(current);
        if let Some(neighbors) = adjacency.get(&current) {
            for neighbor in neighbors {
                if let Some(deg) = in_degree.get_mut(neighbor) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        ready.insert(*neighbor);
                    }
                }
            }
        }
    }

    if order.len() != sorted_steps.len() {
        let cycle_slot = match in_degree
            .iter()
            .find_map(|(slot, deg)| if *deg > 0 { Some(*slot) } else { None })
        {
            Some(slot) => slot,
            None => 0,
        };
        return Err(WorkflowMacroError::CycleDetected { slot: cycle_slot });
    }

    Ok(order)
}

fn compute_reachability(
    entry_slot: usize,
    sorted_steps: &[MacroStep],
    edges: &[MacroEdge],
) -> (Vec<usize>, Vec<usize>) {
    let mut adjacency: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for edge in edges {
        adjacency
            .entry(edge.from_slot)
            .or_default()
            .push(edge.to_slot);
    }

    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    visited.insert(entry_slot);
    queue.push_back(entry_slot);

    while let Some(current) = queue.pop_front() {
        if let Some(neighbors) = adjacency.get(&current) {
            for neighbor in neighbors {
                if visited.insert(*neighbor) {
                    queue.push_back(*neighbor);
                }
            }
        }
    }

    let reachable_slots: Vec<usize> = visited.iter().copied().collect();
    let unreachable_slots: Vec<usize> = sorted_steps
        .iter()
        .filter_map(|step| {
            if visited.contains(&step.slot_index) {
                None
            } else {
                Some(step.slot_index)
            }
        })
        .collect();

    (reachable_slots, unreachable_slots)
}

fn validate_undo_groups(
    table: &FixedStepSlotTable,
    execution_order: &[usize],
    edges: &[MacroEdge],
) -> Result<(Vec<UndoSpan>, usize), WorkflowMacroError> {
    let mut stack: Vec<(String, usize)> = Vec::new();
    let mut spans: Vec<UndoSpan> = Vec::new();
    let mut max_depth: usize = 0;
    let mut depth_after_slot: BTreeMap<usize, usize> = BTreeMap::new();

    for &slot in execution_order {
        let step = table.get(slot)?;
        match &step.undo_action {
            UndoGroupAction::None => {}
            UndoGroupAction::Begin { group_name } => {
                stack.push((group_name.clone(), slot));
                if stack.len() > WORKFLOW_MACRO_MAX_UNDO_DEPTH {
                    return Err(WorkflowMacroError::UndoDepthExceeded {
                        slot,
                        depth: stack.len(),
                        max: WORKFLOW_MACRO_MAX_UNDO_DEPTH,
                    });
                }
                if stack.len() > max_depth {
                    max_depth = stack.len();
                }
            }
            UndoGroupAction::End { group_name } => {
                let Some((open_group, start_slot)) = stack.pop() else {
                    return Err(WorkflowMacroError::UndoGroupUnderflow { slot });
                };
                if open_group != *group_name {
                    return Err(WorkflowMacroError::UndoGroupMismatch {
                        slot,
                        open_group,
                        close_group: group_name.clone(),
                    });
                }
                spans.push(UndoSpan {
                    group_name: open_group,
                    start_slot,
                    end_slot: slot,
                    depth: stack.len().saturating_add(1),
                });
            }
            UndoGroupAction::Atomic { group_name } => {
                let next_depth = stack.len().saturating_add(1);
                if next_depth > WORKFLOW_MACRO_MAX_UNDO_DEPTH {
                    return Err(WorkflowMacroError::UndoDepthExceeded {
                        slot,
                        depth: next_depth,
                        max: WORKFLOW_MACRO_MAX_UNDO_DEPTH,
                    });
                }
                if next_depth > max_depth {
                    max_depth = next_depth;
                }
                spans.push(UndoSpan {
                    group_name: group_name.clone(),
                    start_slot: slot,
                    end_slot: slot,
                    depth: next_depth,
                });
            }
        }
        depth_after_slot.insert(slot, stack.len());
    }

    if !stack.is_empty() {
        return Err(WorkflowMacroError::UnclosedUndoGroup {
            open_count: stack.len(),
        });
    }

    for edge in edges {
        if edge.kind == MacroEdgeKind::Conditional {
            let from_depth = match depth_after_slot.get(&edge.from_slot) {
                Some(depth) => *depth,
                None => 0,
            };
            let to_depth = match depth_after_slot.get(&edge.to_slot) {
                Some(depth) => *depth,
                None => 0,
            };
            let target_step = table.get(edge.to_slot)?;
            let target_entry_depth = match target_step.undo_action {
                UndoGroupAction::Begin { .. } => to_depth.saturating_sub(1),
                UndoGroupAction::End { .. } => to_depth.saturating_add(1),
                UndoGroupAction::None | UndoGroupAction::Atomic { .. } => to_depth,
            };
            if from_depth != target_entry_depth {
                return Err(WorkflowMacroError::UndoBoundaryCrossed {
                    from: edge.from_slot,
                    to: edge.to_slot,
                });
            }
        }
    }

    Ok((spans, max_depth))
}

pub fn validate_workflow_macro(
    workflow: &WorkflowMacro,
) -> Result<MacroValidationReport, WorkflowMacroError> {
    validate_spec(&workflow.spec)?;
    if workflow.steps.is_empty() {
        return Err(WorkflowMacroError::EmptyWorkflow);
    }

    let table = FixedStepSlotTable::from_steps(&workflow.steps)?;
    let sorted_steps = table.to_sorted_steps();

    if !table.contains(workflow.spec.entry_slot) {
        return Err(WorkflowMacroError::StepSlotEmpty {
            index: workflow.spec.entry_slot,
        });
    }

    for step in &sorted_steps {
        validate_step(step)?;
    }

    let edges = collect_edges(&table, &sorted_steps, workflow.spec.mode)?;
    let execution_order = compute_topological_order(&sorted_steps, &edges)?;
    let (reachable_slots, unreachable_slots) =
        compute_reachability(workflow.spec.entry_slot, &sorted_steps, &edges);
    let (undo_spans, max_undo_depth) = validate_undo_groups(&table, &execution_order, &edges)?;
    let digest = checksum_hex(workflow)?;

    Ok(MacroValidationReport {
        step_count: sorted_steps.len(),
        edge_count: edges.len(),
        execution_order,
        reachable_slots,
        unreachable_slots,
        undo_spans,
        max_undo_depth,
        checksum_hex: digest,
    })
}

pub fn canonicalize_workflow(workflow: &WorkflowMacro) -> Result<WorkflowMacro, WorkflowMacroError> {
    let table = FixedStepSlotTable::from_steps(&workflow.steps)?;
    Ok(WorkflowMacro {
        spec: workflow.spec.clone(),
        steps: table.to_sorted_steps(),
    })
}

pub fn encode_workflow_canonical_json(
    workflow: &WorkflowMacro,
) -> Result<String, WorkflowMacroError> {
    let canonical = canonicalize_workflow(workflow)?;
    serde_json::to_string(&canonical).map_err(|err| WorkflowMacroError::Serialization {
        message: err.to_string(),
    })
}

pub fn decode_workflow_json(raw: &str) -> Result<WorkflowMacro, WorkflowMacroError> {
    let workflow: WorkflowMacro =
        serde_json::from_str(raw).map_err(|err| WorkflowMacroError::Deserialization {
            message: err.to_string(),
        })?;
    let _report = validate_workflow_macro(&workflow)?;
    canonicalize_workflow(&workflow)
}

pub fn hash_workflow_fnv1a64(workflow: &WorkflowMacro) -> Result<u64, WorkflowMacroError> {
    let canonical_json = encode_workflow_canonical_json(workflow)?;
    let mut hash = FNV1A_64_OFFSET;
    for byte in canonical_json.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    Ok(hash)
}

pub fn checksum_hex(workflow: &WorkflowMacro) -> Result<String, WorkflowMacroError> {
    let hash = hash_workflow_fnv1a64(workflow)?;
    Ok(format!("{hash:016x}"))
}

pub fn build_workflow_envelope(
    workflow: &WorkflowMacro,
) -> Result<WorkflowMacroEnvelope, WorkflowMacroError> {
    let _report = validate_workflow_macro(workflow)?;
    let canonical = canonicalize_workflow(workflow)?;
    let digest = checksum_hex(&canonical)?;
    Ok(WorkflowMacroEnvelope {
        schema_version: WORKFLOW_MACRO_SCHEMA_VERSION,
        checksum_hex: digest,
        workflow: canonical,
    })
}

pub fn encode_envelope_canonical_json(
    envelope: &WorkflowMacroEnvelope,
) -> Result<String, WorkflowMacroError> {
    serde_json::to_string(envelope).map_err(|err| WorkflowMacroError::Serialization {
        message: err.to_string(),
    })
}

pub fn decode_envelope_json(raw: &str) -> Result<WorkflowMacroEnvelope, WorkflowMacroError> {
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|err| WorkflowMacroError::Deserialization {
            message: err.to_string(),
        })?;
    let version = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or(WorkflowMacroError::MissingSchemaVersion)?;
    let version_u32 = u32::try_from(version).map_err(|_| {
        WorkflowMacroError::UnsupportedSchemaVersion {
            found: u32::MAX,
            max_supported: WORKFLOW_MACRO_SCHEMA_VERSION,
        }
    })?;
    if version_u32 == 0 || version_u32 > WORKFLOW_MACRO_SCHEMA_VERSION {
        return Err(WorkflowMacroError::UnsupportedSchemaVersion {
            found: version_u32,
            max_supported: WORKFLOW_MACRO_SCHEMA_VERSION,
        });
    }
    let envelope: WorkflowMacroEnvelope =
        serde_json::from_value(value).map_err(|err| WorkflowMacroError::Deserialization {
            message: err.to_string(),
        })?;
    let _report = validate_workflow_macro(&envelope.workflow)?;
    let got = checksum_hex(&envelope.workflow)?;
    if envelope.checksum_hex != got {
        return Err(WorkflowMacroError::ChecksumMismatch {
            want: envelope.checksum_hex,
            got,
        });
    }
    Ok(WorkflowMacroEnvelope {
        schema_version: envelope.schema_version,
        checksum_hex: got,
        workflow: canonicalize_workflow(&envelope.workflow)?,
    })
}
