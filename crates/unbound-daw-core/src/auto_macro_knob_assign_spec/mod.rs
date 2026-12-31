use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_MACRO_SLOTS: usize = 8;
const MAX_ASSIGNMENTS_PER_SLOT: usize = 16;
const MAX_LABEL_LEN: usize = 64;
const MAX_CASCADE_DEPTH: usize = 4;
const SUBNORMAL_FLUSH_THRESHOLD: f64 = 1e-24;
const MIN_RANGE_EPSILON: f64 = 1e-12;
const DEFAULT_TENSION: f64 = 2.0;

#[derive(Debug, Clone, PartialEq)]
pub enum MacroAssignError {
    InvalidSlotIndex {
        index: u8,
        max_slots: usize,
    },
    TooManySlots {
        count: usize,
        max_slots: usize,
    },
    TooManyAssignments {
        slot: u8,
        count: usize,
        max_assignments: usize,
    },
    EmptyTargetId,
    InvalidNormalizedValue {
        field: &'static str,
        value: f64,
    },
    InvalidCurveTension {
        tension: f64,
    },
    InvalidSteppedLevels {
        levels: u16,
    },
    InvalidPhysicalRange {
        min: f64,
        max: f64,
    },
    LogarithmicRangeRequiresPositive {
        min: f64,
        max: f64,
    },
    DuplicateAssignment {
        slot: u8,
        target: String,
    },
    SlotNotFound {
        slot: u8,
    },
    CascadeCycleDetected {
        path: String,
    },
    CascadeDepthExceeded {
        depth: usize,
        max_depth: usize,
    },
    EmptyLabel,
    LabelTooLong {
        len: usize,
        max_len: usize,
    },
    TargetRangeInvalid {
        min: f64,
        max: f64,
    },
}

impl fmt::Display for MacroAssignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSlotIndex { index, max_slots } => {
                write!(f, "宏旋钮槽位索引 {index} 越界，合法范围为 0..{max_slots}")
            }
            Self::TooManySlots { count, max_slots } => {
                write!(f, "宏旋钮槽位数量 {count} 超过上限 {max_slots}")
            }
            Self::TooManyAssignments {
                slot,
                count,
                max_assignments,
            } => {
                write!(
                    f,
                    "宏旋钮槽位 {slot} 的参数绑定数量 {count} 超过上限 {max_assignments}"
                )
            }
            Self::EmptyTargetId => write!(f, "目标参数标识不能为空"),
            Self::InvalidNormalizedValue { field, value } => {
                write!(f, "归一化字段「{field}」数值非法：{value}")
            }
            Self::InvalidCurveTension { tension } => {
                write!(f, "指数曲线张力必须为有限正数，当前为 {tension}")
            }
            Self::InvalidSteppedLevels { levels } => {
                write!(f, "阶梯曲线档位至少为 2，当前为 {levels}")
            }
            Self::InvalidPhysicalRange { min, max } => {
                write!(f, "物理量程上下限非法：min={min}，max={max}")
            }
            Self::LogarithmicRangeRequiresPositive { min, max } => {
                write!(
                    f,
                    "对数物理量程要求上下限均严格大于 0：min={min}，max={max}"
                )
            }
            Self::DuplicateAssignment { slot, target } => {
                write!(f, "宏旋钮槽位 {slot} 存在重复的参数绑定：{target}")
            }
            Self::SlotNotFound { slot } => {
                write!(f, "未找到宏旋钮槽位：{slot}")
            }
            Self::CascadeCycleDetected { path } => {
                write!(f, "检测到宏旋钮级联循环依赖：{path}")
            }
            Self::CascadeDepthExceeded { depth, max_depth } => {
                write!(f, "宏旋钮级联深度 {depth} 超过上限 {max_depth}")
            }
            Self::EmptyLabel => write!(f, "名称标签不能为空"),
            Self::LabelTooLong { len, max_len } => {
                write!(f, "名称标签长度 {len} 超过上限 {max_len}")
            }
            Self::TargetRangeInvalid { min, max } => {
                write!(f, "仲裁目标值域非法：min={min}，max={max}")
            }
        }
    }
}

impl std::error::Error for MacroAssignError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MacroSlotId(pub u8);

impl MacroSlotId {
    pub fn new(index: u8) -> Result<Self, MacroAssignError> {
        if usize::from(index) >= MAX_MACRO_SLOTS {
            return Err(MacroAssignError::InvalidSlotIndex {
                index,
                max_slots: MAX_MACRO_SLOTS,
            });
        }
        Ok(Self(index))
    }

    pub fn index(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParamTargetId {
    pub node_id: String,
    pub param_key: String,
}

impl ParamTargetId {
    pub fn new(
        node_id: impl Into<String>,
        param_key: impl Into<String>,
    ) -> Result<Self, MacroAssignError> {
        let node = node_id.into();
        let key = param_key.into();
        if node.trim().is_empty() || key.trim().is_empty() {
            return Err(MacroAssignError::EmptyTargetId);
        }
        Ok(Self {
            node_id: node,
            param_key: key,
        })
    }

    pub fn canonical(&self) -> String {
        format!("{}:{}", self.node_id, self.param_key)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroPolarity {
    Normal,
    Inverted,
    Static,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MacroResponseCurve {
    Linear,
    Logarithmic,
    Exponential { tension: f64 },
    SCurve,
    Bipolar,
    Stepped { levels: u16 },
}

impl Default for MacroResponseCurve {
    fn default() -> Self {
        Self::Linear
    }
}

impl MacroResponseCurve {
    pub fn validate(&self) -> Result<(), MacroAssignError> {
        match *self {
            Self::Exponential { tension } => {
                if !tension.is_finite() || tension <= 0.0 {
                    return Err(MacroAssignError::InvalidCurveTension { tension });
                }
                Ok(())
            }
            Self::Stepped { levels } => {
                if levels < 2 {
                    return Err(MacroAssignError::InvalidSteppedLevels { levels });
                }
                Ok(())
            }
            Self::Linear | Self::Logarithmic | Self::SCurve | Self::Bipolar => Ok(()),
        }
    }

    pub fn shape(&self, unit: f64) -> Result<f64, MacroAssignError> {
        self.validate()?;
        let u = sanitize_unit_clamp(unit);
        let shaped = match *self {
            Self::Linear => u,
            Self::Logarithmic => {
                let k = 9.0_f64;
                (1.0_f64 + k * u).ln() / (1.0_f64 + k).ln()
            }
            Self::Exponential { tension } => u.powf(tension),
            Self::SCurve => u * u * (3.0 - 2.0 * u),
            Self::Bipolar => {
                let centered = u * 2.0 - 1.0;
                let magnitude = centered.abs();
                let curved = magnitude * magnitude * centered.signum();
                curved * 0.5 + 0.5
            }
            Self::Stepped { levels } => {
                let steps = f64::from(levels.saturating_sub(1));
                (u * steps).round() / steps
            }
        };
        Ok(flush_subnormal(shaped.clamp(0.0, 1.0)))
    }

    pub fn invert_shape(&self, shaped: f64) -> Result<f64, MacroAssignError> {
        self.validate()?;
        let y = sanitize_unit_clamp(shaped);
        let inverted = match *self {
            Self::Linear => y,
            Self::Logarithmic => {
                let k = 9.0_f64;
                ((1.0_f64 + k).powf(y) - 1.0_f64) / k
            }
            Self::Exponential { tension } => y.powf(1.0 / tension),
            Self::SCurve => invert_smoothstep(y),
            Self::Bipolar => {
                let centered = y * 2.0 - 1.0;
                let restored = centered.abs().sqrt() * centered.signum();
                restored * 0.5 + 0.5
            }
            Self::Stepped { levels } => {
                let steps = f64::from(levels.saturating_sub(1));
                (y * steps).round() / steps
            }
        };
        Ok(flush_subnormal(inverted.clamp(0.0, 1.0)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhysicalScale {
    Linear,
    Logarithmic,
    Decibel,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicalValueRange {
    pub min: f64,
    pub max: f64,
    pub scale: PhysicalScale,
}

impl PhysicalValueRange {
    pub fn new(min: f64, max: f64, scale: PhysicalScale) -> Result<Self, MacroAssignError> {
        let range = Self { min, max, scale };
        range.validate()?;
        Ok(range)
    }

    pub fn validate(&self) -> Result<(), MacroAssignError> {
        if !self.min.is_finite() || !self.max.is_finite() || self.max <= self.min {
            return Err(MacroAssignError::InvalidPhysicalRange {
                min: self.min,
                max: self.max,
            });
        }
        if self.scale == PhysicalScale::Logarithmic && self.min <= 0.0 {
            return Err(MacroAssignError::LogarithmicRangeRequiresPositive {
                min: self.min,
                max: self.max,
            });
        }
        Ok(())
    }

    pub fn norm_to_physical(&self, norm: f64) -> Result<f64, MacroAssignError> {
        self.validate()?;
        let t = sanitize_unit_clamp(norm);
        let value = match self.scale {
            PhysicalScale::Linear | PhysicalScale::Decibel => self.min + (self.max - self.min) * t,
            PhysicalScale::Logarithmic => self.min * (self.max / self.min).powf(t),
        };
        if !value.is_finite() {
            return Ok(self.min);
        }
        Ok(flush_subnormal(value.clamp(self.min, self.max)))
    }

    pub fn physical_to_norm(&self, physical: f64) -> Result<f64, MacroAssignError> {
        self.validate()?;
        let clamped = if physical.is_finite() {
            physical.clamp(self.min, self.max)
        } else {
            self.min
        };
        let norm = match self.scale {
            PhysicalScale::Linear | PhysicalScale::Decibel => {
                (clamped - self.min) / (self.max - self.min)
            }
            PhysicalScale::Logarithmic => (clamped / self.min).ln() / (self.max / self.min).ln(),
        };
        Ok(flush_subnormal(norm.clamp(0.0, 1.0)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MacroNormRange {
    pub start_norm: f64,
    pub end_norm: f64,
}

impl MacroNormRange {
    pub fn new(start_norm: f64, end_norm: f64) -> Result<Self, MacroAssignError> {
        let range = Self {
            start_norm,
            end_norm,
        };
        range.validate()?;
        Ok(range)
    }

    pub fn validate(&self) -> Result<(), MacroAssignError> {
        validate_unit("start_norm", self.start_norm)?;
        validate_unit("end_norm", self.end_norm)?;
        Ok(())
    }

    pub fn polarity(&self) -> MacroPolarity {
        if (self.end_norm - self.start_norm).abs() <= MIN_RANGE_EPSILON {
            MacroPolarity::Static
        } else if self.start_norm > self.end_norm {
            MacroPolarity::Inverted
        } else {
            MacroPolarity::Normal
        }
    }

    pub fn is_inverted(&self) -> bool {
        self.polarity() == MacroPolarity::Inverted
    }

    pub fn inverted(&self) -> Self {
        Self {
            start_norm: self.end_norm,
            end_norm: self.start_norm,
        }
    }

    pub fn map_curved(&self, curved: f64) -> f64 {
        let t = sanitize_unit_clamp(curved);
        let mapped = self.start_norm + (self.end_norm - self.start_norm) * t;
        let low = self.start_norm.min(self.end_norm);
        let high = self.start_norm.max(self.end_norm);
        flush_subnormal(mapped.clamp(low, high))
    }

    pub fn unmap_to_curved(&self, norm_out: f64) -> f64 {
        let span = self.end_norm - self.start_norm;
        if span.abs() <= MIN_RANGE_EPSILON {
            return 0.0;
        }
        let low = self.start_norm.min(self.end_norm);
        let high = self.start_norm.max(self.end_norm);
        let clamped = if norm_out.is_finite() {
            norm_out.clamp(low, high)
        } else {
            low
        };
        flush_subnormal(((clamped - self.start_norm) / span).clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroAssignment {
    pub target: ParamTargetId,
    pub range: MacroNormRange,
    pub curve: MacroResponseCurve,
    pub physical_range: Option<PhysicalValueRange>,
    pub enabled: bool,
    pub priority: u16,
    pub label: String,
}

impl MacroAssignment {
    pub fn validate(&self) -> Result<(), MacroAssignError> {
        if self.target.node_id.trim().is_empty() || self.target.param_key.trim().is_empty() {
            return Err(MacroAssignError::EmptyTargetId);
        }
        validate_label(&self.label)?;
        self.range.validate()?;
        self.curve.validate()?;
        if let Some(physical) = &self.physical_range {
            physical.validate()?;
        }
        Ok(())
    }

    pub fn invert_polarity(&mut self) {
        self.range = self.range.inverted();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroEvaluatedParam {
    pub slot: MacroSlotId,
    pub target: ParamTargetId,
    pub norm_value: f64,
    pub physical_value: Option<f64>,
    pub polarity: MacroPolarity,
    pub priority: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroKnobSlot {
    pub id: MacroSlotId,
    pub label: String,
    pub value_norm: f64,
    pub default_norm: f64,
    pub midi_cc: Option<u8>,
    pub assignments: Vec<MacroAssignment>,
}

impl MacroKnobSlot {
    pub fn new(id: MacroSlotId, label: impl Into<String>) -> Result<Self, MacroAssignError> {
        let name = label.into();
        validate_label(&name)?;
        Ok(Self {
            id,
            label: name,
            value_norm: 0.0,
            default_norm: 0.0,
            midi_cc: None,
            assignments: Vec::new(),
        })
    }

    pub fn set_value_norm(&mut self, value: f64) -> Result<(), MacroAssignError> {
        validate_unit("value_norm", value)?;
        self.value_norm = flush_subnormal(value);
        Ok(())
    }

    pub fn add_assignment(&mut self, assignment: MacroAssignment) -> Result<(), MacroAssignError> {
        assignment.validate()?;
        if self.assignments.len() >= MAX_ASSIGNMENTS_PER_SLOT {
            return Err(MacroAssignError::TooManyAssignments {
                slot: self.id.index(),
                count: self.assignments.len().saturating_add(1),
                max_assignments: MAX_ASSIGNMENTS_PER_SLOT,
            });
        }
        let key = assignment.target.canonical();
        if self
            .assignments
            .iter()
            .any(|item| item.target.canonical() == key)
        {
            return Err(MacroAssignError::DuplicateAssignment {
                slot: self.id.index(),
                target: key,
            });
        }
        self.assignments.push(assignment);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), MacroAssignError> {
        MacroSlotId::new(self.id.index())?;
        validate_label(&self.label)?;
        validate_unit("value_norm", self.value_norm)?;
        validate_unit("default_norm", self.default_norm)?;
        if self.assignments.len() > MAX_ASSIGNMENTS_PER_SLOT {
            return Err(MacroAssignError::TooManyAssignments {
                slot: self.id.index(),
                count: self.assignments.len(),
                max_assignments: MAX_ASSIGNMENTS_PER_SLOT,
            });
        }
        let mut seen = BTreeSet::new();
        for assignment in &self.assignments {
            assignment.validate()?;
            let key = assignment.target.canonical();
            if !seen.insert(key.clone()) {
                return Err(MacroAssignError::DuplicateAssignment {
                    slot: self.id.index(),
                    target: key,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroCascadeEdge {
    pub from_slot: MacroSlotId,
    pub to_slot: MacroSlotId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroBankConflict {
    pub target_key: String,
    pub slots: Vec<MacroSlotId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolution {
    KeepHighestPriority,
    KeepEarliestSlot,
    KeepLatestSlot,
    DisableDuplicates,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroBankSnapshot {
    pub values: BTreeMap<String, MacroEvaluatedParam>,
    pub conflicts: Vec<MacroBankConflict>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MacroBankSpec {
    pub slots: BTreeMap<MacroSlotId, MacroKnobSlot>,
    pub cascades: Vec<MacroCascadeEdge>,
}

impl MacroBankSpec {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_slot(&mut self, slot: MacroKnobSlot) -> Result<(), MacroAssignError> {
        slot.validate()?;
        if !self.slots.contains_key(&slot.id) && self.slots.len() >= MAX_MACRO_SLOTS {
            return Err(MacroAssignError::TooManySlots {
                count: self.slots.len().saturating_add(1),
                max_slots: MAX_MACRO_SLOTS,
            });
        }
        self.slots.insert(slot.id, slot);
        Ok(())
    }

    pub fn add_cascade(
        &mut self,
        from_slot: MacroSlotId,
        to_slot: MacroSlotId,
    ) -> Result<(), MacroAssignError> {
        if !self.slots.contains_key(&from_slot) {
            return Err(MacroAssignError::SlotNotFound {
                slot: from_slot.index(),
            });
        }
        if !self.slots.contains_key(&to_slot) {
            return Err(MacroAssignError::SlotNotFound {
                slot: to_slot.index(),
            });
        }
        self.cascades.push(MacroCascadeEdge { from_slot, to_slot });
        if let Err(err) = self.validate_cascade_acyclic() {
            self.cascades.pop();
            return Err(err);
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), MacroAssignError> {
        if self.slots.len() > MAX_MACRO_SLOTS {
            return Err(MacroAssignError::TooManySlots {
                count: self.slots.len(),
                max_slots: MAX_MACRO_SLOTS,
            });
        }
        for slot in self.slots.values() {
            slot.validate()?;
        }
        for edge in &self.cascades {
            if !self.slots.contains_key(&edge.from_slot) {
                return Err(MacroAssignError::SlotNotFound {
                    slot: edge.from_slot.index(),
                });
            }
            if !self.slots.contains_key(&edge.to_slot) {
                return Err(MacroAssignError::SlotNotFound {
                    slot: edge.to_slot.index(),
                });
            }
        }
        self.validate_cascade_acyclic()?;
        Ok(())
    }

    pub fn validate_cascade_acyclic(&self) -> Result<(), MacroAssignError> {
        let mut adjacency: BTreeMap<MacroSlotId, Vec<MacroSlotId>> = BTreeMap::new();
        let mut indegree: BTreeMap<MacroSlotId, usize> = BTreeMap::new();
        let mut depth: BTreeMap<MacroSlotId, usize> = BTreeMap::new();

        for &slot_id in self.slots.keys() {
            adjacency.entry(slot_id).or_default();
            indegree.insert(slot_id, 0);
            depth.insert(slot_id, 0);
        }

        for edge in &self.cascades {
            if edge.from_slot == edge.to_slot {
                return Err(MacroAssignError::CascadeCycleDetected {
                    path: format!("{}->{}", edge.from_slot.index(), edge.to_slot.index()),
                });
            }
            adjacency
                .entry(edge.from_slot)
                .or_default()
                .push(edge.to_slot);
            if let Some(count) = indegree.get_mut(&edge.to_slot) {
                *count = count.saturating_add(1);
            }
        }

        let mut queue: Vec<MacroSlotId> = indegree
            .iter()
            .filter_map(|(&slot_id, &deg)| if deg == 0 { Some(slot_id) } else { None })
            .collect();
        let mut visited = 0usize;

        while let Some(current) = queue.first().copied() {
            queue.remove(0);
            visited = visited.saturating_add(1);
            let current_depth = depth.get(&current).copied().unwrap_or(0);
            if let Some(neighbors) = adjacency.get(&current) {
                for &next in neighbors {
                    let next_depth = current_depth.saturating_add(1);
                    if next_depth > MAX_CASCADE_DEPTH {
                        return Err(MacroAssignError::CascadeDepthExceeded {
                            depth: next_depth,
                            max_depth: MAX_CASCADE_DEPTH,
                        });
                    }
                    if let Some(entry) = depth.get_mut(&next)
                        && next_depth > *entry
                    {
                        *entry = next_depth;
                    }
                    if let Some(deg) = indegree.get_mut(&next) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            queue.push(next);
                        }
                    }
                }
            }
        }

        if visited != self.slots.len() {
            let remaining: Vec<String> = indegree
                .iter()
                .filter_map(|(&slot_id, &deg)| {
                    if deg > 0 {
                        Some(slot_id.index().to_string())
                    } else {
                        None
                    }
                })
                .collect();
            return Err(MacroAssignError::CascadeCycleDetected {
                path: remaining.join("->"),
            });
        }

        Ok(())
    }

    pub fn detect_conflicts(&self) -> Vec<MacroBankConflict> {
        let mut map: BTreeMap<String, Vec<MacroSlotId>> = BTreeMap::new();
        for (&slot_id, slot) in &self.slots {
            for assignment in &slot.assignments {
                if assignment.enabled {
                    map.entry(assignment.target.canonical())
                        .or_default()
                        .push(slot_id);
                }
            }
        }
        map.into_iter()
            .filter_map(|(target_key, slots)| {
                if slots.len() > 1 {
                    Some(MacroBankConflict { target_key, slots })
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn resolve_conflicts(&mut self, strategy: ConflictResolution) {
        let conflicts = self.detect_conflicts();
        for conflict in conflicts {
            let mut winner: Option<MacroSlotId> = None;
            let mut winner_priority: u16 = 0;

            match strategy {
                ConflictResolution::KeepEarliestSlot => {
                    winner = conflict.slots.first().copied();
                }
                ConflictResolution::KeepLatestSlot => {
                    winner = conflict.slots.last().copied();
                }
                ConflictResolution::KeepHighestPriority => {
                    for &slot_id in &conflict.slots {
                        if let Some(slot) = self.slots.get(&slot_id)
                            && let Some(item) = slot
                                .assignments
                                .iter()
                                .find(|a| a.enabled && a.target.canonical() == conflict.target_key)
                            && (winner.is_none() || item.priority > winner_priority)
                        {
                            winner = Some(slot_id);
                            winner_priority = item.priority;
                        }
                    }
                }
                ConflictResolution::DisableDuplicates => {
                    winner = conflict.slots.first().copied();
                }
            }

            for &slot_id in &conflict.slots {
                if Some(slot_id) == winner {
                    continue;
                }
                if let Some(slot) = self.slots.get_mut(&slot_id) {
                    for item in &mut slot.assignments {
                        if item.target.canonical() == conflict.target_key {
                            item.enabled = false;
                        }
                    }
                }
            }
        }
    }

    pub fn evaluate(&self) -> Result<MacroBankSnapshot, MacroAssignError> {
        self.validate()?;
        let conflicts = self.detect_conflicts();
        let mut values: BTreeMap<String, MacroEvaluatedParam> = BTreeMap::new();

        for (&slot_id, slot) in &self.slots {
            for assignment in &slot.assignments {
                if !assignment.enabled {
                    continue;
                }
                let evaluated = evaluate_assignment(slot_id, assignment, slot.value_norm)?;
                let key = evaluated.target.canonical();
                let should_replace = match values.get(&key) {
                    None => true,
                    Some(existing) => {
                        evaluated.priority > existing.priority
                            || (evaluated.priority == existing.priority
                                && evaluated.slot > existing.slot)
                    }
                };
                if should_replace {
                    values.insert(key, evaluated);
                }
            }
        }

        Ok(MacroBankSnapshot { values, conflicts })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamArbitrationInput {
    pub hardware_touch_override: Option<f64>,
    pub automation_lane_value: Option<f64>,
    pub macro_value: Option<f64>,
    pub static_base: f64,
    pub modulation_offset: f64,
    pub min_val: f64,
    pub max_val: f64,
}

pub fn evaluate_assignment(
    slot: MacroSlotId,
    assignment: &MacroAssignment,
    value_norm: f64,
) -> Result<MacroEvaluatedParam, MacroAssignError> {
    assignment.validate()?;
    let curved = assignment.curve.shape(value_norm)?;
    let norm_value = assignment.range.map_curved(curved);
    let physical_value = match &assignment.physical_range {
        Some(range) => Some(range.norm_to_physical(norm_value)?),
        None => None,
    };
    Ok(MacroEvaluatedParam {
        slot,
        target: assignment.target.clone(),
        norm_value,
        physical_value,
        polarity: assignment.range.polarity(),
        priority: assignment.priority,
    })
}

pub fn invert_assignment_norm(
    assignment: &MacroAssignment,
    target_norm_out: f64,
) -> Result<f64, MacroAssignError> {
    assignment.validate()?;
    let curved = assignment.range.unmap_to_curved(target_norm_out);
    assignment.curve.invert_shape(curved)
}

pub fn evaluate_arbitrated(input: &ParamArbitrationInput) -> Result<f64, MacroAssignError> {
    if !input.min_val.is_finite() || !input.max_val.is_finite() || input.max_val < input.min_val {
        return Err(MacroAssignError::TargetRangeInvalid {
            min: input.min_val,
            max: input.max_val,
        });
    }
    let fallback = if input.static_base.is_finite() {
        input.static_base
    } else {
        input.min_val
    };
    let base = input
        .hardware_touch_override
        .filter(|v| v.is_finite())
        .or_else(|| input.automation_lane_value.filter(|v| v.is_finite()))
        .or_else(|| input.macro_value.filter(|v| v.is_finite()))
        .unwrap_or(fallback);
    let offset = if input.modulation_offset.is_finite() {
        input.modulation_offset
    } else {
        0.0
    };
    let result = (base + offset).clamp(input.min_val, input.max_val);
    Ok(flush_subnormal(result))
}

pub fn max_macro_slots() -> usize {
    MAX_MACRO_SLOTS
}

pub fn max_assignments_per_slot() -> usize {
    MAX_ASSIGNMENTS_PER_SLOT
}

pub fn default_exponential_tension() -> f64 {
    DEFAULT_TENSION
}

fn validate_unit(field: &'static str, value: f64) -> Result<(), MacroAssignError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(MacroAssignError::InvalidNormalizedValue { field, value });
    }
    Ok(())
}

fn validate_label(label: &str) -> Result<(), MacroAssignError> {
    let trimmed = label.trim();
    if trimmed.is_empty() {
        return Err(MacroAssignError::EmptyLabel);
    }
    let char_len = trimmed.chars().count();
    if char_len > MAX_LABEL_LEN {
        return Err(MacroAssignError::LabelTooLong {
            len: char_len,
            max_len: MAX_LABEL_LEN,
        });
    }
    Ok(())
}

fn sanitize_unit_clamp(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    flush_subnormal(value.clamp(0.0, 1.0))
}

fn flush_subnormal(value: f64) -> f64 {
    if value.abs() < SUBNORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn invert_smoothstep(y: f64) -> f64 {
    let mut low = 0.0_f64;
    let mut high = 1.0_f64;
    for _ in 0..32 {
        let mid = (low + high) * 0.5;
        let val = mid * mid * (3.0 - 2.0 * mid);
        if val < y {
            low = mid;
        } else {
            high = mid;
        }
    }
    (low + high) * 0.5
}

#[cfg(test)]
mod tests;
