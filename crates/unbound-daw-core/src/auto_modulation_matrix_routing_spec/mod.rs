use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const DEFAULT_MAX_SLOTS: usize = 128;
const DEFAULT_MAX_CHAIN_DEPTH: usize = 32;
const DEFAULT_ZERO_TOLERANCE: f64 = 1e-9;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const MAX_AMOUNT_ABS: f64 = 1.0;

#[derive(Debug, Clone, PartialEq)]
pub enum ModMatrixError {
    InvalidCapacity(usize),
    InvalidDepthLimit(usize),
    InvalidTolerance(f64),
    InvalidAmount { slot_id: u32, value: f64 },
    InvalidViaDepth { slot_id: u32, value: f64 },
    InvalidNodeValue { node_id: u32, value: f64 },
    InvalidBaseValue { node_id: u32, value: f64 },
    DuplicateSlotId(u32),
    SlotNotFound(u32),
    CapacityExceeded { max_slots: usize },
    SelfLoopDetected { node_id: u32 },
    ViaCycleDetected { slot_id: u32, via_node: u32 },
    CycleDetected { cycle_nodes: Vec<u32> },
    ChainDepthExceeded { max_depth: usize, actual: usize },
    EmptySourceName(u32),
    EmptyTargetName(u32),
}

impl ModMatrixError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidCapacity(cap) => {
                format!("调制矩阵槽位容量必须大于 0，当前值为 {cap}")
            }
            Self::InvalidDepthLimit(depth) => {
                format!("调制链最大深度限制必须大于 0，当前值为 {depth}")
            }
            Self::InvalidTolerance(tol) => {
                format!("零值容差必须为有限非负数，当前值为 {tol}")
            }
            Self::InvalidAmount { slot_id, value } => {
                format!("槽位 {slot_id} 的调制深度必须在 [-1.0, 1.0] 有限区间内，当前值为 {value}")
            }
            Self::InvalidViaDepth { slot_id, value } => {
                format!(
                    "槽位 {slot_id} 的 via 辅助控制衰减深度必须在 [0.0, 1.0] 有限区间内，当前值为 {value}"
                )
            }
            Self::InvalidNodeValue { node_id, value } => {
                format!("节点 {node_id} 的调制输入值必须为有限数值，当前值为 {value}")
            }
            Self::InvalidBaseValue { node_id, value } => {
                format!("目标节点 {node_id} 的基础参数值必须为有限数值，当前值为 {value}")
            }
            Self::DuplicateSlotId(slot_id) => {
                format!("调制路由槽位编号 {slot_id} 已存在，不能重复添加")
            }
            Self::SlotNotFound(slot_id) => {
                format!("未找到编号为 {slot_id} 的调制路由槽位")
            }
            Self::CapacityExceeded { max_slots } => {
                format!("调制矩阵路由数量已达上限 {max_slots}，无法继续添加")
            }
            Self::SelfLoopDetected { node_id } => {
                format!("检测到自环调制：节点 {node_id} 不能直接调制自身")
            }
            Self::ViaCycleDetected { slot_id, via_node } => {
                format!("槽位 {slot_id} 的 via 辅助控制节点 {via_node} 与目标形成环路")
            }
            Self::CycleDetected { cycle_nodes } => {
                let path = cycle_nodes
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(" -> ");
                format!("检测到调制路由环路：{path}")
            }
            Self::ChainDepthExceeded { max_depth, actual } => {
                format!("调制链深度 {actual} 超过允许上限 {max_depth}")
            }
            Self::EmptySourceName(slot_id) => {
                format!("槽位 {slot_id} 的调制源名称不能为空")
            }
            Self::EmptyTargetName(slot_id) => {
                format!("槽位 {slot_id} 的调制目标名称不能为空")
            }
        }
    }
}

impl fmt::Display for ModMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ModMatrixError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Polarity {
    Unipolar,
    Bipolar,
}

impl Polarity {
    pub fn clamp(self, value: f64) -> f64 {
        match self {
            Self::Unipolar => value.clamp(0.0, 1.0),
            Self::Bipolar => value.clamp(-1.0, 1.0),
        }
    }

    pub fn map_value(self, raw: f64, inverted: bool) -> f64 {
        let clamped = self.clamp(raw);
        if !inverted {
            return clamped;
        }
        match self {
            Self::Unipolar => 1.0 - clamped,
            Self::Bipolar => -clamped,
        }
    }

    pub fn to_unipolar(self, value: f64) -> f64 {
        match self {
            Self::Unipolar => value.clamp(0.0, 1.0),
            Self::Bipolar => (value.clamp(-1.0, 1.0) + 1.0) * 0.5,
        }
    }

    pub fn to_bipolar(self, value: f64) -> f64 {
        match self {
            Self::Unipolar => value.clamp(0.0, 1.0) * 2.0 - 1.0,
            Self::Bipolar => value.clamp(-1.0, 1.0),
        }
    }

    pub fn convert_to(self, value: f64, target: Self) -> f64 {
        match (self, target) {
            (Self::Unipolar, Self::Unipolar) => value.clamp(0.0, 1.0),
            (Self::Bipolar, Self::Bipolar) => value.clamp(-1.0, 1.0),
            (Self::Unipolar, Self::Bipolar) => self.to_bipolar(value),
            (Self::Bipolar, Self::Unipolar) => self.to_unipolar(value),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MappingCurve {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
}

impl MappingCurve {
    pub fn apply(self, value: f64) -> f64 {
        let sign = if value < 0.0 { -1.0 } else { 1.0 };
        let mag = value.abs().clamp(0.0, 1.0);
        let shaped = match self {
            Self::Linear => mag,
            Self::Exponential => mag * mag,
            Self::Logarithmic => mag.sqrt(),
            Self::SCurve => mag * mag * (3.0 - 2.0 * mag),
        };
        sign * shaped
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WeightNormMode {
    None,
    SumAbsoluteClamp,
    SumAbsoluteUnit,
    MaxAbsoluteClamp,
    EqualSplit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CombineMode {
    Additive,
    Multiplicative,
    MinValue,
    MaxValue,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViaControl {
    pub source_id: u32,
    pub polarity: Polarity,
    pub depth: f64,
    pub inverted: bool,
}

impl ViaControl {
    pub fn attenuation_factor(&self, via_raw: f64) -> f64 {
        let mapped = self.polarity.map_value(via_raw, self.inverted);
        let uni = self.polarity.to_unipolar(mapped);
        1.0 - self.depth * (1.0 - uni)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationRoute {
    pub slot_id: u32,
    pub source_id: u32,
    pub source_name: String,
    pub target_id: u32,
    pub target_name: String,
    pub source_polarity: Polarity,
    pub target_polarity: Polarity,
    pub curve: MappingCurve,
    pub amount: f64,
    pub inverted: bool,
    pub enabled: bool,
    pub via: Option<ViaControl>,
    pub priority: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixConfig {
    pub max_slots: usize,
    pub max_chain_depth: usize,
    pub norm_mode: WeightNormMode,
    pub combine_mode: CombineMode,
    pub clamp_output: bool,
    pub zero_tolerance: f64,
}

impl Default for MatrixConfig {
    fn default() -> Self {
        Self {
            max_slots: DEFAULT_MAX_SLOTS,
            max_chain_depth: DEFAULT_MAX_CHAIN_DEPTH,
            norm_mode: WeightNormMode::SumAbsoluteClamp,
            combine_mode: CombineMode::Additive,
            clamp_output: true,
            zero_tolerance: DEFAULT_ZERO_TOLERANCE,
        }
    }
}

impl MatrixConfig {
    pub fn validate(&self) -> Result<(), ModMatrixError> {
        if self.max_slots == 0 {
            return Err(ModMatrixError::InvalidCapacity(self.max_slots));
        }
        if self.max_chain_depth == 0 {
            return Err(ModMatrixError::InvalidDepthLimit(self.max_chain_depth));
        }
        if !self.zero_tolerance.is_finite() || self.zero_tolerance < 0.0 {
            return Err(ModMatrixError::InvalidTolerance(self.zero_tolerance));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatedRoute {
    pub slot_id: u32,
    pub source_id: u32,
    pub target_id: u32,
    pub mapped_source: f64,
    pub via_factor: f64,
    pub effective_weight: f64,
    pub contribution: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetEvaluation {
    pub target_id: u32,
    pub base_value: f64,
    pub modulation_sum: f64,
    pub final_value: f64,
    pub active_routes: usize,
    pub weight_scale: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixEvalReport {
    pub topo_order: Vec<u32>,
    pub route_results: Vec<EvaluatedRoute>,
    pub targets: BTreeMap<u32, TargetEvaluation>,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone)]
pub struct ModulationMatrix {
    config: MatrixConfig,
    routes: BTreeMap<u32, ModulationRoute>,
}

impl ModulationMatrix {
    pub fn new(config: MatrixConfig) -> Result<Self, ModMatrixError> {
        config.validate()?;
        Ok(Self {
            config,
            routes: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &MatrixConfig {
        &self.config
    }

    pub fn route_count(&self) -> usize {
        self.routes.len()
    }

    pub fn routes(&self) -> Vec<&ModulationRoute> {
        self.routes.values().collect()
    }

    pub fn validate_route(route: &ModulationRoute) -> Result<(), ModMatrixError> {
        if route.source_name.trim().is_empty() {
            return Err(ModMatrixError::EmptySourceName(route.slot_id));
        }
        if route.target_name.trim().is_empty() {
            return Err(ModMatrixError::EmptyTargetName(route.slot_id));
        }
        if !route.amount.is_finite() || route.amount.abs() > MAX_AMOUNT_ABS {
            return Err(ModMatrixError::InvalidAmount {
                slot_id: route.slot_id,
                value: route.amount,
            });
        }
        if route.source_id == route.target_id {
            return Err(ModMatrixError::SelfLoopDetected {
                node_id: route.source_id,
            });
        }
        if let Some(via) = &route.via {
            if !via.depth.is_finite() || !(0.0..=1.0).contains(&via.depth) {
                return Err(ModMatrixError::InvalidViaDepth {
                    slot_id: route.slot_id,
                    value: via.depth,
                });
            }
            if via.source_id == route.target_id {
                return Err(ModMatrixError::ViaCycleDetected {
                    slot_id: route.slot_id,
                    via_node: via.source_id,
                });
            }
        }
        Ok(())
    }

    pub fn add_route(&mut self, route: ModulationRoute) -> Result<(), ModMatrixError> {
        Self::validate_route(&route)?;
        if self.routes.contains_key(&route.slot_id) {
            return Err(ModMatrixError::DuplicateSlotId(route.slot_id));
        }
        if self.routes.len() >= self.config.max_slots {
            return Err(ModMatrixError::CapacityExceeded {
                max_slots: self.config.max_slots,
            });
        }
        self.routes.insert(route.slot_id, route);
        Ok(())
    }

    pub fn remove_route(&mut self, slot_id: u32) -> Result<ModulationRoute, ModMatrixError> {
        self.routes
            .remove(&slot_id)
            .ok_or(ModMatrixError::SlotNotFound(slot_id))
    }

    pub fn set_enabled(&mut self, slot_id: u32, enabled: bool) -> Result<(), ModMatrixError> {
        let route = self
            .routes
            .get_mut(&slot_id)
            .ok_or(ModMatrixError::SlotNotFound(slot_id))?;
        route.enabled = enabled;
        Ok(())
    }

    pub fn detect_cycle_and_sort(&self) -> Result<Vec<u32>, ModMatrixError> {
        let mut nodes = BTreeSet::new();
        let mut adj: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();

        for route in self.routes.values() {
            if !route.enabled {
                continue;
            }
            nodes.insert(route.source_id);
            nodes.insert(route.target_id);
            adj.entry(route.source_id)
                .or_default()
                .insert(route.target_id);
            if let Some(via) = &route.via {
                nodes.insert(via.source_id);
                adj.entry(via.source_id)
                    .or_default()
                    .insert(route.target_id);
            }
        }

        let mut color: BTreeMap<u32, u8> = BTreeMap::new();
        let mut stack = Vec::new();
        let mut post_order = Vec::new();

        for &node in &nodes {
            if color.get(&node).copied().unwrap_or(0) == 0 {
                dfs_visit(node, &adj, &mut color, &mut stack, &mut post_order)?;
            }
        }

        post_order.reverse();
        self.verify_chain_depth(&post_order, &adj)?;
        Ok(post_order)
    }

    fn verify_chain_depth(
        &self,
        topo_order: &[u32],
        adj: &BTreeMap<u32, BTreeSet<u32>>,
    ) -> Result<(), ModMatrixError> {
        let mut dist: BTreeMap<u32, usize> = BTreeMap::new();
        let mut max_depth = 0usize;
        for &node in topo_order {
            let current = dist.get(&node).copied().unwrap_or(0);
            if let Some(neighbors) = adj.get(&node) {
                for &next in neighbors {
                    let candidate = current + 1;
                    let entry = dist.entry(next).or_insert(0);
                    if candidate > *entry {
                        *entry = candidate;
                    }
                    if candidate > max_depth {
                        max_depth = candidate;
                    }
                }
            }
        }
        if max_depth > self.config.max_chain_depth {
            return Err(ModMatrixError::ChainDepthExceeded {
                max_depth: self.config.max_chain_depth,
                actual: max_depth,
            });
        }
        Ok(())
    }

    pub fn compute_weight_scales(&self) -> BTreeMap<u32, f64> {
        let mut sum_abs: BTreeMap<u32, f64> = BTreeMap::new();
        let mut max_abs: BTreeMap<u32, f64> = BTreeMap::new();
        let mut counts: BTreeMap<u32, usize> = BTreeMap::new();

        for route in self.routes.values() {
            if !route.enabled {
                continue;
            }
            let mag = route.amount.abs();
            *sum_abs.entry(route.target_id).or_insert(0.0) += mag;
            let max_entry = max_abs.entry(route.target_id).or_insert(0.0);
            if mag > *max_entry {
                *max_entry = mag;
            }
            *counts.entry(route.target_id).or_insert(0) += 1;
        }

        let mut scales = BTreeMap::new();
        for (&target_id, &sum) in &sum_abs {
            let max_val = max_abs.get(&target_id).copied().unwrap_or(0.0);
            let count = counts.get(&target_id).copied().unwrap_or(0);
            let scale = match self.config.norm_mode {
                WeightNormMode::None => 1.0,
                WeightNormMode::SumAbsoluteClamp => {
                    if sum > 1.0 {
                        1.0 / sum
                    } else {
                        1.0
                    }
                }
                WeightNormMode::SumAbsoluteUnit => {
                    if sum > self.config.zero_tolerance {
                        1.0 / sum
                    } else {
                        0.0
                    }
                }
                WeightNormMode::MaxAbsoluteClamp => {
                    if max_val > 1.0 {
                        1.0 / max_val
                    } else {
                        1.0
                    }
                }
                WeightNormMode::EqualSplit => {
                    if count > 0 {
                        1.0 / (count as f64)
                    } else {
                        0.0
                    }
                }
            };
            scales.insert(target_id, scale);
        }
        scales
    }

    pub fn evaluate(
        &self,
        initial_values: &BTreeMap<u32, f64>,
        base_targets: &BTreeMap<u32, f64>,
    ) -> Result<MatrixEvalReport, ModMatrixError> {
        for (&node_id, &val) in initial_values {
            if !val.is_finite() {
                return Err(ModMatrixError::InvalidNodeValue {
                    node_id,
                    value: val,
                });
            }
        }
        for (&node_id, &val) in base_targets {
            if !val.is_finite() {
                return Err(ModMatrixError::InvalidBaseValue {
                    node_id,
                    value: val,
                });
            }
        }

        let topo_order = self.detect_cycle_and_sort()?;
        let scales = self.compute_weight_scales();
        let mut node_values: BTreeMap<u32, f64> = initial_values.clone();
        let mut incoming: BTreeMap<u32, Vec<&ModulationRoute>> = BTreeMap::new();
        let mut target_polarities: BTreeMap<u32, Polarity> = BTreeMap::new();

        for route in self.routes.values() {
            if !route.enabled {
                continue;
            }
            incoming.entry(route.target_id).or_default().push(route);
            target_polarities
                .entry(route.target_id)
                .or_insert(route.target_polarity);
        }

        for list in incoming.values_mut() {
            list.sort_by(|a, b| b.priority.cmp(&a.priority).then(a.slot_id.cmp(&b.slot_id)));
        }

        let mut route_results = Vec::new();
        let mut targets = BTreeMap::new();

        for &node_id in &topo_order {
            let Some(routes_for_target) = incoming.get(&node_id) else {
                continue;
            };
            let base_value = base_targets.get(&node_id).copied().unwrap_or(0.0);
            let scale = scales.get(&node_id).copied().unwrap_or(1.0);
            let target_pol = target_polarities
                .get(&node_id)
                .copied()
                .unwrap_or(Polarity::Unipolar);

            let mut contributions = Vec::with_capacity(routes_for_target.len());

            for route in routes_for_target {
                let raw_src = node_values.get(&route.source_id).copied().unwrap_or(0.0);
                let mapped_src = route.source_polarity.map_value(raw_src, route.inverted);
                let curved = route.curve.apply(mapped_src);
                let aligned = route
                    .source_polarity
                    .convert_to(curved, route.target_polarity);
                let via_factor = match &route.via {
                    Some(via) => {
                        let raw_via = node_values.get(&via.source_id).copied().unwrap_or(0.0);
                        via.attenuation_factor(raw_via)
                    }
                    None => 1.0,
                };
                let effective_weight = route.amount * scale * via_factor;
                let contribution = aligned * effective_weight;

                contributions.push(contribution);
                route_results.push(EvaluatedRoute {
                    slot_id: route.slot_id,
                    source_id: route.source_id,
                    target_id: route.target_id,
                    mapped_source: aligned,
                    via_factor,
                    effective_weight,
                    contribution,
                });
            }

            let modulation_sum = combine_contributions(self.config.combine_mode, &contributions);
            let mut final_value = match self.config.combine_mode {
                CombineMode::Additive => base_value + modulation_sum,
                CombineMode::Multiplicative => base_value * modulation_sum,
                CombineMode::MinValue => {
                    if contributions.is_empty() {
                        base_value
                    } else {
                        base_value.min(modulation_sum)
                    }
                }
                CombineMode::MaxValue => {
                    if contributions.is_empty() {
                        base_value
                    } else {
                        base_value.max(modulation_sum)
                    }
                }
            };

            if self.config.clamp_output {
                final_value = target_pol.clamp(final_value);
            }
            if final_value.abs() <= self.config.zero_tolerance {
                final_value = 0.0;
            }

            node_values.insert(node_id, final_value);
            targets.insert(
                node_id,
                TargetEvaluation {
                    target_id: node_id,
                    base_value,
                    modulation_sum,
                    final_value,
                    active_routes: routes_for_target.len(),
                    weight_scale: scale,
                },
            );
        }

        let digest_fnv1a64 = compute_report_digest(&topo_order, &route_results, &targets);
        Ok(MatrixEvalReport {
            topo_order,
            route_results,
            targets,
            digest_fnv1a64,
        })
    }
}

fn dfs_visit(
    node: u32,
    adj: &BTreeMap<u32, BTreeSet<u32>>,
    color: &mut BTreeMap<u32, u8>,
    stack: &mut Vec<u32>,
    post_order: &mut Vec<u32>,
) -> Result<(), ModMatrixError> {
    color.insert(node, 1);
    stack.push(node);

    if let Some(neighbors) = adj.get(&node) {
        for &next in neighbors {
            let state = color.get(&next).copied().unwrap_or(0);
            if state == 1 {
                let start = stack.iter().position(|&id| id == next).unwrap_or(0);
                let mut cycle_nodes = stack[start..].to_vec();
                cycle_nodes.push(next);
                return Err(ModMatrixError::CycleDetected { cycle_nodes });
            }
            if state == 0 {
                dfs_visit(next, adj, color, stack, post_order)?;
            }
        }
    }

    stack.pop();
    color.insert(node, 2);
    post_order.push(node);
    Ok(())
}

fn combine_contributions(mode: CombineMode, values: &[f64]) -> f64 {
    if values.is_empty() {
        return match mode {
            CombineMode::Multiplicative => 1.0,
            _ => 0.0,
        };
    }
    match mode {
        CombineMode::Additive => values.iter().copied().sum(),
        CombineMode::Multiplicative => values.iter().copied().fold(1.0, |acc, v| acc * v),
        CombineMode::MinValue => values.iter().copied().fold(f64::INFINITY, f64::min),
        CombineMode::MaxValue => values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    }
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_u64(hash, normalized.to_bits());
}

fn compute_report_digest(
    topo_order: &[u32],
    route_results: &[EvaluatedRoute],
    targets: &BTreeMap<u32, TargetEvaluation>,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update_u64(&mut hash, topo_order.len() as u64);
    for &node in topo_order {
        fnv1a_update_u64(&mut hash, u64::from(node));
    }
    fnv1a_update_u64(&mut hash, route_results.len() as u64);
    for item in route_results {
        fnv1a_update_u64(&mut hash, u64::from(item.slot_id));
        fnv1a_update_u64(&mut hash, u64::from(item.source_id));
        fnv1a_update_u64(&mut hash, u64::from(item.target_id));
        fnv1a_update_f64(&mut hash, item.mapped_source);
        fnv1a_update_f64(&mut hash, item.via_factor);
        fnv1a_update_f64(&mut hash, item.effective_weight);
        fnv1a_update_f64(&mut hash, item.contribution);
    }
    fnv1a_update_u64(&mut hash, targets.len() as u64);
    for (&target_id, eval) in targets {
        fnv1a_update_u64(&mut hash, u64::from(target_id));
        fnv1a_update_f64(&mut hash, eval.base_value);
        fnv1a_update_f64(&mut hash, eval.modulation_sum);
        fnv1a_update_f64(&mut hash, eval.final_value);
        fnv1a_update_u64(&mut hash, eval.active_routes as u64);
        fnv1a_update_f64(&mut hash, eval.weight_scale);
    }
    hash
}
