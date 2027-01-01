use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_SLOT_AMOUNT: f64 = -1.0;
const MAX_SLOT_AMOUNT: f64 = 1.0;
const MAX_SMOOTHING_MS: f64 = 10_000.0;
const MIN_CURVE_EXPONENT: f64 = 0.05;
const MAX_CURVE_EXPONENT: f64 = 16.0;
const MIN_SCURVE_STEEPNESS: f64 = 0.1;
const MAX_SCURVE_STEEPNESS: f64 = 20.0;
const MIN_QUANTIZED_STEPS: u16 = 2;
const MAX_QUANTIZED_STEPS: u16 = 1024;
const ZERO_EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModulationSource {
    Lfo(u16),
    Envelope(u16),
    Macro(u16),
    Velocity,
    Aftertouch,
    KeyTrack,
    Random(u16),
    Sidechain(u16),
}

impl ModulationSource {
    pub fn chinese_label(self) -> String {
        match self {
            Self::Lfo(index) => format!("低频振荡器通道{}", index),
            Self::Envelope(index) => format!("包络发生器通道{}", index),
            Self::Macro(index) => format!("宏控制旋钮通道{}", index),
            Self::Velocity => String::from("按键力度"),
            Self::Aftertouch => String::from("触后压力"),
            Self::KeyTrack => String::from("键位跟踪"),
            Self::Random(index) => format!("随机发生器通道{}", index),
            Self::Sidechain(index) => format!("侧链包络通道{}", index),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulationPolarity {
    Unipolar,
    Bipolar,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MappingCurve {
    Linear,
    Exponential { exponent: f64 },
    SCurve { steepness: f64 },
    Quantized { steps: u16 },
}

impl MappingCurve {
    pub fn validate(&self) -> Result<(), ModulationMatrixError> {
        match *self {
            Self::Linear => Ok(()),
            Self::Exponential { exponent } => {
                if !exponent.is_finite() {
                    return Err(ModulationMatrixError::NonFiniteValue {
                        field_name: "指数曲线幂次",
                    });
                }
                if !(MIN_CURVE_EXPONENT..=MAX_CURVE_EXPONENT).contains(&exponent) {
                    return Err(ModulationMatrixError::InvalidCurveExponent { exponent });
                }
                Ok(())
            }
            Self::SCurve { steepness } => {
                if !steepness.is_finite() {
                    return Err(ModulationMatrixError::NonFiniteValue {
                        field_name: "平滑曲线陡度",
                    });
                }
                if !(MIN_SCURVE_STEEPNESS..=MAX_SCURVE_STEEPNESS).contains(&steepness) {
                    return Err(ModulationMatrixError::InvalidSCurveSteepness { steepness });
                }
                Ok(())
            }
            Self::Quantized { steps } => {
                if !(MIN_QUANTIZED_STEPS..=MAX_QUANTIZED_STEPS).contains(&steps) {
                    return Err(ModulationMatrixError::InvalidQuantizedSteps { steps });
                }
                Ok(())
            }
        }
    }

    pub fn apply(
        &self,
        raw_input: f64,
        polarity: ModulationPolarity,
    ) -> Result<f64, ModulationMatrixError> {
        self.validate()?;
        if !raw_input.is_finite() {
            return Err(ModulationMatrixError::NonFiniteValue {
                field_name: "调制源输入值",
            });
        }
        let clamped = match polarity {
            ModulationPolarity::Unipolar => raw_input.clamp(0.0, 1.0),
            ModulationPolarity::Bipolar => raw_input.clamp(-1.0, 1.0),
        };
        let mapped = match *self {
            Self::Linear => clamped,
            Self::Exponential { exponent } => match polarity {
                ModulationPolarity::Unipolar => clamped.powf(exponent),
                ModulationPolarity::Bipolar => {
                    if clamped.abs() <= ZERO_EPSILON {
                        0.0
                    } else {
                        clamped.signum() * clamped.abs().powf(exponent)
                    }
                }
            },
            Self::SCurve { steepness } => {
                let denom = steepness.tanh();
                match polarity {
                    ModulationPolarity::Unipolar => {
                        let centered = clamped * 2.0 - 1.0;
                        let shaped = (steepness * centered).tanh() / denom;
                        ((shaped + 1.0) * 0.5).clamp(0.0, 1.0)
                    }
                    ModulationPolarity::Bipolar => {
                        ((steepness * clamped).tanh() / denom).clamp(-1.0, 1.0)
                    }
                }
            }
            Self::Quantized { steps } => {
                let intervals = f64::from(steps - 1);
                match polarity {
                    ModulationPolarity::Unipolar => {
                        ((clamped * intervals).round() / intervals).clamp(0.0, 1.0)
                    }
                    ModulationPolarity::Bipolar => {
                        let unit = (clamped + 1.0) * 0.5;
                        let quantized = (unit * intervals).round() / intervals;
                        (quantized * 2.0 - 1.0).clamp(-1.0, 1.0)
                    }
                }
            }
        };
        if !mapped.is_finite() {
            return Err(ModulationMatrixError::NonFiniteValue {
                field_name: "曲线映射结果",
            });
        }
        Ok(mapped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictMergeStrategy {
    Sum,
    Average,
    MaxAbs,
    LastWins,
    Product,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationTargetDescriptor {
    pub id: String,
    pub display_name: String,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub max_total_offset: f64,
    pub conflict_strategy: ConflictMergeStrategy,
    pub feedback_source: Option<ModulationSource>,
}

impl ModulationTargetDescriptor {
    pub fn validate(&self) -> Result<(), ModulationMatrixError> {
        if self.id.trim().is_empty() {
            return Err(ModulationMatrixError::EmptyTargetId);
        }
        if self.display_name.trim().is_empty() {
            return Err(ModulationMatrixError::EmptyTargetDisplayName);
        }
        if !self.min_value.is_finite() {
            return Err(ModulationMatrixError::NonFiniteValue {
                field_name: "目标最小值",
            });
        }
        if !self.max_value.is_finite() {
            return Err(ModulationMatrixError::NonFiniteValue {
                field_name: "目标最大值",
            });
        }
        if !self.default_value.is_finite() {
            return Err(ModulationMatrixError::NonFiniteValue {
                field_name: "目标默认值",
            });
        }
        if !self.max_total_offset.is_finite() {
            return Err(ModulationMatrixError::NonFiniteValue {
                field_name: "最大总调制偏移",
            });
        }
        if self.min_value >= self.max_value {
            return Err(ModulationMatrixError::InvalidTargetRange {
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        if self.default_value < self.min_value || self.default_value > self.max_value {
            return Err(ModulationMatrixError::DefaultValueOutOfRange {
                default_value: self.default_value,
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        let span = self.max_value - self.min_value;
        if !span.is_finite() {
            return Err(ModulationMatrixError::NonFiniteValue {
                field_name: "目标参数量程",
            });
        }
        if self.max_total_offset <= 0.0 || self.max_total_offset > span + ZERO_EPSILON {
            return Err(ModulationMatrixError::InvalidMaxTotalOffset {
                max_total_offset: self.max_total_offset,
            });
        }
        Ok(())
    }

    pub fn span(&self) -> f64 {
        self.max_value - self.min_value
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationSlot {
    pub slot_id: u32,
    pub source: ModulationSource,
    pub destination: String,
    pub via: Option<ModulationSource>,
    pub amount: f64,
    pub polarity: ModulationPolarity,
    pub curve: MappingCurve,
    pub bypass: bool,
    pub smoothing_ms: f64,
}

impl ModulationSlot {
    pub fn validate(&self) -> Result<(), ModulationMatrixError> {
        if self.destination.trim().is_empty() {
            return Err(ModulationMatrixError::EmptyTargetId);
        }
        if !self.amount.is_finite() {
            return Err(ModulationMatrixError::NonFiniteValue {
                field_name: "槽位调制深度",
            });
        }
        if !(MIN_SLOT_AMOUNT..=MAX_SLOT_AMOUNT).contains(&self.amount) {
            return Err(ModulationMatrixError::AmountOutOfRange {
                amount: self.amount,
            });
        }
        if !self.smoothing_ms.is_finite() {
            return Err(ModulationMatrixError::NonFiniteValue {
                field_name: "平滑时间毫秒数",
            });
        }
        if !(0.0..=MAX_SMOOTHING_MS).contains(&self.smoothing_ms) {
            return Err(ModulationMatrixError::InvalidSmoothingMs {
                smoothing_ms: self.smoothing_ms,
            });
        }
        self.curve.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DepthTrimRecord {
    pub slot_id: u32,
    pub original_amount: f64,
    pub trimmed_amount: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationEvalInput {
    pub source_values: BTreeMap<ModulationSource, f64>,
    pub base_target_values: BTreeMap<String, f64>,
    pub previous_smoothed_slots: BTreeMap<u32, f64>,
    pub delta_time_ms: f64,
}

impl Default for ModulationEvalInput {
    fn default() -> Self {
        Self {
            source_values: BTreeMap::new(),
            base_target_values: BTreeMap::new(),
            previous_smoothed_slots: BTreeMap::new(),
            delta_time_ms: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetModulationResult {
    pub target_id: String,
    pub base_value: f64,
    pub raw_merged_offset: f64,
    pub clamped_offset: f64,
    pub final_value: f64,
    pub was_offset_clamped: bool,
    pub was_value_clamped: bool,
    pub active_slot_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationEvalReport {
    pub topological_order: Vec<String>,
    pub slot_contributions: BTreeMap<u32, f64>,
    pub target_results: BTreeMap<String, TargetModulationResult>,
    pub resolved_sources: BTreeMap<ModulationSource, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModulationMatrixError {
    NonFiniteValue {
        field_name: &'static str,
    },
    EmptyTargetId,
    EmptyTargetDisplayName,
    InvalidTargetRange {
        min_value: f64,
        max_value: f64,
    },
    DefaultValueOutOfRange {
        default_value: f64,
        min_value: f64,
        max_value: f64,
    },
    InvalidMaxTotalOffset {
        max_total_offset: f64,
    },
    DuplicateTargetId,
    DuplicateFeedbackSource {
        source: ModulationSource,
    },
    TargetNotFound,
    TargetInUseBySlots {
        slot_count: usize,
    },
    DuplicateSlotId {
        slot_id: u32,
    },
    SlotNotFound {
        slot_id: u32,
    },
    AmountOutOfRange {
        amount: f64,
    },
    InvalidSmoothingMs {
        smoothing_ms: f64,
    },
    InvalidCurveExponent {
        exponent: f64,
    },
    InvalidSCurveSteepness {
        steepness: f64,
    },
    InvalidQuantizedSteps {
        steps: u16,
    },
    InvalidTrimLimit {
        limit: f64,
    },
    InvalidDeltaTimeMs {
        delta_time_ms: f64,
    },
    BaseValueOutOfRange {
        value: f64,
        min_value: f64,
        max_value: f64,
    },
    SelfFeedbackDetected {
        source: ModulationSource,
    },
    CyclicDependencyDetected {
        involved_target_count: usize,
    },
}

impl fmt::Display for ModulationMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field_name } => {
                write!(f, "参数「{}」包含非有限数值，已被拒绝", field_name)
            }
            Self::EmptyTargetId => write!(f, "调制目标标识符不能为空"),
            Self::EmptyTargetDisplayName => write!(f, "调制目标显示名称不能为空"),
            Self::InvalidTargetRange {
                min_value,
                max_value,
            } => write!(
                f,
                "调制目标取值范围无效：最小值 {} 必须严格小于最大值 {}",
                min_value, max_value
            ),
            Self::DefaultValueOutOfRange {
                default_value,
                min_value,
                max_value,
            } => write!(
                f,
                "调制目标默认值 {} 超出合法范围 [{}, {}]",
                default_value, min_value, max_value
            ),
            Self::InvalidMaxTotalOffset { max_total_offset } => write!(
                f,
                "最大总调制偏移上限 {} 无效，必须大于零且不超过目标量程",
                max_total_offset
            ),
            Self::DuplicateTargetId => write!(f, "调制目标标识符已存在，禁止重复注册"),
            Self::DuplicateFeedbackSource { source } => write!(
                f,
                "反馈调制源「{}」已绑定至其他目标，禁止重复绑定",
                source.chinese_label()
            ),
            Self::TargetNotFound => write!(f, "指定的调制目标不存在"),
            Self::TargetInUseBySlots { slot_count } => write!(
                f,
                "调制目标仍被 {} 个路由槽位引用，无法直接删除",
                slot_count
            ),
            Self::DuplicateSlotId { slot_id } => {
                write!(f, "调制槽位编号 {} 已存在，禁止重复创建", slot_id)
            }
            Self::SlotNotFound { slot_id } => write!(f, "调制槽位编号 {} 不存在", slot_id),
            Self::AmountOutOfRange { amount } => {
                write!(f, "槽位调制深度 {} 超出允许范围 [-1.0, 1.0]", amount)
            }
            Self::InvalidSmoothingMs { smoothing_ms } => write!(
                f,
                "平滑时间 {} 毫秒超出允许范围 [0.0, 10000.0]",
                smoothing_ms
            ),
            Self::InvalidCurveExponent { exponent } => {
                write!(f, "指数曲线幂次 {} 超出允许范围 [0.05, 16.0]", exponent)
            }
            Self::InvalidSCurveSteepness { steepness } => {
                write!(f, "平滑曲线陡度 {} 超出允许范围 [0.1, 20.0]", steepness)
            }
            Self::InvalidQuantizedSteps { steps } => {
                write!(f, "量化阶梯数 {} 超出允许范围 [2, 1024]", steps)
            }
            Self::InvalidTrimLimit { limit } => {
                write!(f, "深度裁剪上限 {} 超出允许范围 [0.0, 1.0]", limit)
            }
            Self::InvalidDeltaTimeMs { delta_time_ms } => {
                write!(f, "采样时间步长 {} 毫秒无效，不能为负数", delta_time_ms)
            }
            Self::BaseValueOutOfRange {
                value,
                min_value,
                max_value,
            } => write!(
                f,
                "目标基准参数值 {} 超出合法范围 [{}, {}]",
                value, min_value, max_value
            ),
            Self::SelfFeedbackDetected { source } => write!(
                f,
                "检测到调制源「{}」指向其自身反馈目标，已拦截自环依赖",
                source.chinese_label()
            ),
            Self::CyclicDependencyDetected {
                involved_target_count,
            } => write!(
                f,
                "检测到调制矩阵存在循环依赖闭环，涉及 {} 个调制目标",
                involved_target_count
            ),
        }
    }
}

impl std::error::Error for ModulationMatrixError {}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModulationMatrix {
    targets: BTreeMap<String, ModulationTargetDescriptor>,
    feedback_source_to_target: BTreeMap<ModulationSource, String>,
    slots: BTreeMap<u32, ModulationSlot>,
}

impl ModulationMatrix {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_target(
        &mut self,
        descriptor: ModulationTargetDescriptor,
    ) -> Result<(), ModulationMatrixError> {
        descriptor.validate()?;
        if self.targets.contains_key(&descriptor.id) {
            return Err(ModulationMatrixError::DuplicateTargetId);
        }
        if let Some(feedback_source) = descriptor.feedback_source {
            if self
                .feedback_source_to_target
                .contains_key(&feedback_source)
            {
                return Err(ModulationMatrixError::DuplicateFeedbackSource {
                    source: feedback_source,
                });
            }
            self.feedback_source_to_target
                .insert(feedback_source, descriptor.id.clone());
        }
        self.targets.insert(descriptor.id.clone(), descriptor);
        Ok(())
    }

    pub fn remove_target(
        &mut self,
        target_id: &str,
    ) -> Result<ModulationTargetDescriptor, ModulationMatrixError> {
        if !self.targets.contains_key(target_id) {
            return Err(ModulationMatrixError::TargetNotFound);
        }
        let referencing_count = self
            .slots
            .values()
            .filter(|slot| slot.destination == target_id)
            .count();
        if referencing_count > 0 {
            return Err(ModulationMatrixError::TargetInUseBySlots {
                slot_count: referencing_count,
            });
        }
        if let Some(removed) = self.targets.remove(target_id) {
            if let Some(feedback_source) = removed.feedback_source {
                self.feedback_source_to_target.remove(&feedback_source);
            }
            Ok(removed)
        } else {
            Err(ModulationMatrixError::TargetNotFound)
        }
    }

    pub fn get_target(&self, target_id: &str) -> Option<&ModulationTargetDescriptor> {
        self.targets.get(target_id)
    }

    pub fn targets(&self) -> &BTreeMap<String, ModulationTargetDescriptor> {
        &self.targets
    }

    pub fn add_slot(&mut self, slot: ModulationSlot) -> Result<(), ModulationMatrixError> {
        slot.validate()?;
        if self.slots.contains_key(&slot.slot_id) {
            return Err(ModulationMatrixError::DuplicateSlotId {
                slot_id: slot.slot_id,
            });
        }
        self.validate_slot_against_targets(&slot)?;
        let slot_id = slot.slot_id;
        self.slots.insert(slot_id, slot);
        if let Err(err) = self.topological_order() {
            self.slots.remove(&slot_id);
            return Err(err);
        }
        Ok(())
    }

    pub fn update_slot(&mut self, slot: ModulationSlot) -> Result<(), ModulationMatrixError> {
        slot.validate()?;
        if !self.slots.contains_key(&slot.slot_id) {
            return Err(ModulationMatrixError::SlotNotFound {
                slot_id: slot.slot_id,
            });
        }
        self.validate_slot_against_targets(&slot)?;
        let slot_id = slot.slot_id;
        let previous = self.slots.insert(slot_id, slot);
        if let Err(err) = self.topological_order() {
            if let Some(old_slot) = previous {
                self.slots.insert(slot_id, old_slot);
            }
            return Err(err);
        }
        Ok(())
    }

    pub fn remove_slot(&mut self, slot_id: u32) -> Result<ModulationSlot, ModulationMatrixError> {
        self.slots
            .remove(&slot_id)
            .ok_or(ModulationMatrixError::SlotNotFound { slot_id })
    }

    pub fn get_slot(&self, slot_id: u32) -> Option<&ModulationSlot> {
        self.slots.get(&slot_id)
    }

    pub fn set_slot_bypass(
        &mut self,
        slot_id: u32,
        bypass: bool,
    ) -> Result<(), ModulationMatrixError> {
        let Some(slot) = self.slots.get_mut(&slot_id) else {
            return Err(ModulationMatrixError::SlotNotFound { slot_id });
        };
        slot.bypass = bypass;
        Ok(())
    }

    pub fn slots(&self) -> &BTreeMap<u32, ModulationSlot> {
        &self.slots
    }

    pub fn slots_for_destination(&self, target_id: &str) -> Vec<&ModulationSlot> {
        self.slots
            .values()
            .filter(|slot| slot.destination == target_id)
            .collect()
    }

    pub fn slots_for_source(&self, source: ModulationSource) -> Vec<&ModulationSlot> {
        self.slots
            .values()
            .filter(|slot| slot.source == source || slot.via == Some(source))
            .collect()
    }

    pub fn trim_all_slot_depths(
        &mut self,
        max_abs_amount: f64,
    ) -> Result<Vec<DepthTrimRecord>, ModulationMatrixError> {
        validate_trim_limit(max_abs_amount)?;
        let mut records = Vec::new();
        for slot in self.slots.values_mut() {
            let trimmed = slot.amount.clamp(-max_abs_amount, max_abs_amount);
            if (trimmed - slot.amount).abs() > ZERO_EPSILON {
                records.push(DepthTrimRecord {
                    slot_id: slot.slot_id,
                    original_amount: slot.amount,
                    trimmed_amount: trimmed,
                });
                slot.amount = trimmed;
            }
        }
        Ok(records)
    }

    pub fn trim_destination_slot_depths(
        &mut self,
        target_id: &str,
        max_abs_amount: f64,
    ) -> Result<Vec<DepthTrimRecord>, ModulationMatrixError> {
        validate_trim_limit(max_abs_amount)?;
        if !self.targets.contains_key(target_id) {
            return Err(ModulationMatrixError::TargetNotFound);
        }
        let mut records = Vec::new();
        for slot in self.slots.values_mut() {
            if slot.destination != target_id {
                continue;
            }
            let trimmed = slot.amount.clamp(-max_abs_amount, max_abs_amount);
            if (trimmed - slot.amount).abs() > ZERO_EPSILON {
                records.push(DepthTrimRecord {
                    slot_id: slot.slot_id,
                    original_amount: slot.amount,
                    trimmed_amount: trimmed,
                });
                slot.amount = trimmed;
            }
        }
        Ok(records)
    }

    pub fn topological_order(&self) -> Result<Vec<String>, ModulationMatrixError> {
        let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

        for target_id in self.targets.keys() {
            in_degree.insert(target_id.clone(), 0);
            adjacency.insert(target_id.clone(), BTreeSet::new());
        }

        for slot in self.slots.values() {
            let mut upstream_sources = [Some(slot.source), slot.via];
            for maybe_src in upstream_sources.iter_mut().flatten() {
                if let Some(upstream_target_id) = self.feedback_source_to_target.get(maybe_src) {
                    if upstream_target_id == &slot.destination {
                        return Err(ModulationMatrixError::SelfFeedbackDetected {
                            source: *maybe_src,
                        });
                    }
                    let inserted = adjacency
                        .entry(upstream_target_id.clone())
                        .or_default()
                        .insert(slot.destination.clone());
                    if inserted {
                        if let Some(deg) = in_degree.get_mut(&slot.destination) {
                            *deg += 1;
                        }
                    }
                }
            }
        }

        let mut ready: BTreeSet<String> = in_degree
            .iter()
            .filter_map(|(id, deg)| if *deg == 0 { Some(id.clone()) } else { None })
            .collect();
        let mut order = Vec::with_capacity(self.targets.len());

        while let Some(current) = ready.pop_first() {
            order.push(current.clone());
            if let Some(neighbors) = adjacency.get(&current) {
                for next in neighbors {
                    if let Some(deg) = in_degree.get_mut(next) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(next.clone());
                        }
                    }
                }
            }
        }

        if order.len() != self.targets.len() {
            let remaining = self.targets.len() - order.len();
            return Err(ModulationMatrixError::CyclicDependencyDetected {
                involved_target_count: remaining,
            });
        }

        Ok(order)
    }

    pub fn evaluate(
        &self,
        input: &ModulationEvalInput,
    ) -> Result<ModulationEvalReport, ModulationMatrixError> {
        if !input.delta_time_ms.is_finite() {
            return Err(ModulationMatrixError::NonFiniteValue {
                field_name: "采样时间步长",
            });
        }
        if input.delta_time_ms < 0.0 {
            return Err(ModulationMatrixError::InvalidDeltaTimeMs {
                delta_time_ms: input.delta_time_ms,
            });
        }

        for value in input.source_values.values() {
            if !value.is_finite() {
                return Err(ModulationMatrixError::NonFiniteValue {
                    field_name: "调制源实时值",
                });
            }
        }
        for (target_id, value) in &input.base_target_values {
            if !value.is_finite() {
                return Err(ModulationMatrixError::NonFiniteValue {
                    field_name: "目标基准参数值",
                });
            }
            let Some(descriptor) = self.targets.get(target_id) else {
                return Err(ModulationMatrixError::TargetNotFound);
            };
            if *value < descriptor.min_value || *value > descriptor.max_value {
                return Err(ModulationMatrixError::BaseValueOutOfRange {
                    value: *value,
                    min_value: descriptor.min_value,
                    max_value: descriptor.max_value,
                });
            }
        }
        for value in input.previous_smoothed_slots.values() {
            if !value.is_finite() {
                return Err(ModulationMatrixError::NonFiniteValue {
                    field_name: "槽位历史平滑值",
                });
            }
        }

        let order = self.topological_order()?;
        let mut resolved_sources = input.source_values.clone();
        let mut slot_contributions: BTreeMap<u32, f64> = BTreeMap::new();
        let mut target_results: BTreeMap<String, TargetModulationResult> = BTreeMap::new();

        for target_id in &order {
            let Some(descriptor) = self.targets.get(target_id) else {
                return Err(ModulationMatrixError::TargetNotFound);
            };
            let base_value = match input.base_target_values.get(target_id) {
                Some(&value) => value,
                None => descriptor.default_value,
            };
            let span = descriptor.span();

            let mut active_contributions: Vec<f64> = Vec::new();
            for slot in self.slots.values() {
                if slot.destination != *target_id || slot.bypass {
                    continue;
                }
                let raw_source = match resolved_sources.get(&slot.source) {
                    Some(&value) => value,
                    None => 0.0,
                };
                let shaped = slot.curve.apply(raw_source, slot.polarity)?;
                let via_gain = match slot.via {
                    Some(via_source) => {
                        let raw_via = match resolved_sources.get(&via_source) {
                            Some(&value) => value,
                            None => 0.0,
                        };
                        raw_via.clamp(0.0, 1.0)
                    }
                    None => 1.0,
                };
                let target_offset = shaped * slot.amount * via_gain * span;
                if !target_offset.is_finite() {
                    return Err(ModulationMatrixError::NonFiniteValue {
                        field_name: "槽位调制偏移量",
                    });
                }
                let smoothed_offset = apply_slot_smoothing(
                    target_offset,
                    slot.smoothing_ms,
                    input.delta_time_ms,
                    input.previous_smoothed_slots.get(&slot.slot_id).copied(),
                )?;
                slot_contributions.insert(slot.slot_id, smoothed_offset);
                active_contributions.push(smoothed_offset);
            }

            let raw_merged_offset =
                merge_contributions(&active_contributions, descriptor.conflict_strategy, span)?;
            let clamped_offset =
                raw_merged_offset.clamp(-descriptor.max_total_offset, descriptor.max_total_offset);
            let was_offset_clamped = (clamped_offset - raw_merged_offset).abs() > ZERO_EPSILON;

            let unclamped_final = base_value + clamped_offset;
            if !unclamped_final.is_finite() {
                return Err(ModulationMatrixError::NonFiniteValue {
                    field_name: "目标合成参数值",
                });
            }
            let final_value = unclamped_final.clamp(descriptor.min_value, descriptor.max_value);
            let was_value_clamped = (final_value - unclamped_final).abs() > ZERO_EPSILON;

            if let Some(feedback_source) = descriptor.feedback_source {
                let normalized_unit = ((final_value - descriptor.min_value) / span).clamp(0.0, 1.0);
                let normalized_bipolar = (normalized_unit * 2.0 - 1.0).clamp(-1.0, 1.0);
                resolved_sources.insert(feedback_source, normalized_bipolar);
            }

            target_results.insert(
                target_id.clone(),
                TargetModulationResult {
                    target_id: target_id.clone(),
                    base_value,
                    raw_merged_offset,
                    clamped_offset,
                    final_value,
                    was_offset_clamped,
                    was_value_clamped,
                    active_slot_count: active_contributions.len(),
                },
            );
        }

        Ok(ModulationEvalReport {
            topological_order: order,
            slot_contributions,
            target_results,
            resolved_sources,
        })
    }

    fn validate_slot_against_targets(
        &self,
        slot: &ModulationSlot,
    ) -> Result<(), ModulationMatrixError> {
        let Some(target) = self.targets.get(&slot.destination) else {
            return Err(ModulationMatrixError::TargetNotFound);
        };
        if let Some(feedback_source) = target.feedback_source {
            if slot.source == feedback_source {
                return Err(ModulationMatrixError::SelfFeedbackDetected {
                    source: slot.source,
                });
            }
            if slot.via == Some(feedback_source) {
                return Err(ModulationMatrixError::SelfFeedbackDetected {
                    source: feedback_source,
                });
            }
        }
        Ok(())
    }
}

fn validate_trim_limit(limit: f64) -> Result<(), ModulationMatrixError> {
    if !limit.is_finite() {
        return Err(ModulationMatrixError::NonFiniteValue {
            field_name: "深度裁剪上限",
        });
    }
    if !(0.0..=MAX_SLOT_AMOUNT).contains(&limit) {
        return Err(ModulationMatrixError::InvalidTrimLimit { limit });
    }
    Ok(())
}

fn apply_slot_smoothing(
    target_offset: f64,
    smoothing_ms: f64,
    delta_time_ms: f64,
    previous_value: Option<f64>,
) -> Result<f64, ModulationMatrixError> {
    let Some(prev) = previous_value else {
        return Ok(target_offset);
    };
    if smoothing_ms <= ZERO_EPSILON {
        return Ok(target_offset);
    }
    if delta_time_ms <= ZERO_EPSILON {
        return Ok(prev);
    }
    let alpha = 1.0 - (-delta_time_ms / smoothing_ms).exp();
    let result = prev + alpha * (target_offset - prev);
    if !result.is_finite() {
        return Err(ModulationMatrixError::NonFiniteValue {
            field_name: "平滑后调制偏移量",
        });
    }
    Ok(result)
}

fn merge_contributions(
    contributions: &[f64],
    strategy: ConflictMergeStrategy,
    span: f64,
) -> Result<f64, ModulationMatrixError> {
    if contributions.is_empty() {
        return Ok(0.0);
    }
    let merged = match strategy {
        ConflictMergeStrategy::Sum => contributions.iter().copied().sum(),
        ConflictMergeStrategy::Average => {
            let total: f64 = contributions.iter().copied().sum();
            total / (contributions.len() as f64)
        }
        ConflictMergeStrategy::MaxAbs => {
            let mut winner = contributions[0];
            for &value in contributions.iter().skip(1) {
                if value.abs() > winner.abs() + ZERO_EPSILON {
                    winner = value;
                }
            }
            winner
        }
        ConflictMergeStrategy::LastWins => contributions[contributions.len() - 1],
        ConflictMergeStrategy::Product => {
            let mut factor = 1.0;
            for &value in contributions {
                let ratio = value / span;
                factor *= 1.0 + ratio;
            }
            (factor - 1.0) * span
        }
    };
    if !merged.is_finite() {
        return Err(ModulationMatrixError::NonFiniteValue {
            field_name: "合并后总调制偏移",
        });
    }
    Ok(merged)
}
