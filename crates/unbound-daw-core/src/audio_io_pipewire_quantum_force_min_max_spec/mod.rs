use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const HARD_MIN_QUANTUM: u32 = 16;
const HARD_MAX_QUANTUM: u32 = 8192;
const DEFAULT_MIN_QUANTUM: u32 = 32;
const DEFAULT_MAX_QUANTUM: u32 = 4096;
const DEFAULT_MIN_RATE_HZ: u32 = 8_000;
const DEFAULT_MAX_RATE_HZ: u32 = 384_000;
const DEFAULT_COOLDOWN_CYCLES: u64 = 2;
const MAX_HISTORY_ENTRIES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuantumAlignmentMode {
    FloorPow2,
    CeilPow2,
    NearestPow2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuantumConstraintSource {
    GlobalDefault,
    NodeLatency,
    ForceQuantum,
    NodeRangeClamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HotSwitchPolicy {
    ImmediateNextCycle,
    CrossfadeDrain,
    RequireIdle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HotSwitchDecision {
    NoChange,
    ScheduledNextCycle,
    DrainAndSwitch,
    DeferredUntilIdle,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidNodeLatencyFormat {
        raw: String,
    },
    InvalidQuantumBounds {
        min_quantum: u32,
        max_quantum: u32,
    },
    QuantumOutOfRange {
        value: u32,
        min_quantum: u32,
        max_quantum: u32,
    },
    NonPowerOfTwoQuantum {
        value: u32,
    },
    InvalidForceQuantum {
        value: u32,
    },
    EmptyNodeId,
    RateMismatch {
        node_rate_hz: u32,
        graph_rate_hz: u32,
    },
    NodeNotFound {
        node_id: String,
    },
    HotSwitchBlockedBusy {
        node_id: String,
    },
    HotSwitchCooldownActive {
        remaining_cycles: u64,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "无效采样率：{rate_hz} Hz")
            }
            Self::InvalidNodeLatencyFormat { raw } => {
                write!(f, "无效的 node.latency 格式：{raw}")
            }
            Self::InvalidQuantumBounds {
                min_quantum,
                max_quantum,
            } => {
                write!(
                    f,
                    "无效的 quantum 上下界：min={min_quantum}，max={max_quantum}"
                )
            }
            Self::QuantumOutOfRange {
                value,
                min_quantum,
                max_quantum,
            } => {
                write!(
                    f,
                    "quantum 值 {value} 超出允许范围 [{min_quantum}, {max_quantum}]"
                )
            }
            Self::NonPowerOfTwoQuantum { value } => {
                write!(f, "quantum 值 {value} 必须为 2 的幂次")
            }
            Self::InvalidForceQuantum { value } => {
                write!(f, "无效的 clock.force-quantum 值：{value}")
            }
            Self::EmptyNodeId => f.write_str("节点标识不能为空"),
            Self::RateMismatch {
                node_rate_hz,
                graph_rate_hz,
            } => {
                write!(
                    f,
                    "节点采样率 {node_rate_hz} Hz 与音频图采样率 {graph_rate_hz} Hz 不一致"
                )
            }
            Self::NodeNotFound { node_id } => {
                write!(f, "未找到已注册节点：{node_id}")
            }
            Self::HotSwitchBlockedBusy { node_id } => {
                write!(f, "节点 {node_id} 处于运行态，当前策略拒绝热切换")
            }
            Self::HotSwitchCooldownActive { remaining_cycles } => {
                write!(f, "热切换冷却中，剩余 {remaining_cycles} 个周期")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeLatencySpec {
    pub numerator: u32,
    pub denominator: u32,
}

impl NodeLatencySpec {
    pub fn new(numerator: u32, denominator: u32) -> Result<Self, SpecError> {
        if numerator == 0 || denominator < DEFAULT_MIN_RATE_HZ || denominator > DEFAULT_MAX_RATE_HZ
        {
            return Err(SpecError::InvalidNodeLatencyFormat {
                raw: format!("{numerator}/{denominator}"),
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn parse(raw: &str) -> Result<Self, SpecError> {
        let trimmed = raw.trim();
        let mut parts = trimmed.split('/');
        let num_str = parts
            .next()
            .ok_or_else(|| SpecError::InvalidNodeLatencyFormat {
                raw: trimmed.to_owned(),
            })?;
        let den_str = parts
            .next()
            .ok_or_else(|| SpecError::InvalidNodeLatencyFormat {
                raw: trimmed.to_owned(),
            })?;
        if parts.next().is_some() {
            return Err(SpecError::InvalidNodeLatencyFormat {
                raw: trimmed.to_owned(),
            });
        }
        let numerator =
            num_str
                .trim()
                .parse::<u32>()
                .map_err(|_| SpecError::InvalidNodeLatencyFormat {
                    raw: trimmed.to_owned(),
                })?;
        let denominator =
            den_str
                .trim()
                .parse::<u32>()
                .map_err(|_| SpecError::InvalidNodeLatencyFormat {
                    raw: trimmed.to_owned(),
                })?;
        Self::new(numerator, denominator)
    }

    pub fn format_prop(&self) -> String {
        format!("{}/{}", self.numerator, self.denominator)
    }

    pub fn rescaled_quantum(&self, graph_rate_hz: u32) -> Result<u32, SpecError> {
        validate_sample_rate(graph_rate_hz)?;
        let scaled = u128::from(self.numerator)
            .checked_mul(u128::from(graph_rate_hz))
            .ok_or(SpecError::ArithmeticOverflow {
                context: "node.latency 重缩放乘法溢出",
            })?;
        let den = u128::from(self.denominator);
        let rounded = scaled
            .checked_add(den / 2)
            .ok_or(SpecError::ArithmeticOverflow {
                context: "node.latency 四舍五入溢出",
            })?
            / den;
        let clamped = rounded.max(1);
        u32::try_from(clamped).map_err(|_| SpecError::ArithmeticOverflow {
            context: "node.latency 重缩放结果超出 u32 范围",
        })
    }

    pub fn latency_micros(&self) -> Result<f64, SpecError> {
        compute_latency_micros(self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantumBounds {
    pub min_quantum: u32,
    pub max_quantum: u32,
}

impl Default for QuantumBounds {
    fn default() -> Self {
        Self {
            min_quantum: DEFAULT_MIN_QUANTUM,
            max_quantum: DEFAULT_MAX_QUANTUM,
        }
    }
}

impl QuantumBounds {
    pub fn new(min_quantum: u32, max_quantum: u32) -> Result<Self, SpecError> {
        if min_quantum < HARD_MIN_QUANTUM
            || max_quantum > HARD_MAX_QUANTUM
            || min_quantum > max_quantum
            || !is_power_of_two_quantum(min_quantum)
            || !is_power_of_two_quantum(max_quantum)
        {
            return Err(SpecError::InvalidQuantumBounds {
                min_quantum,
                max_quantum,
            });
        }
        Ok(Self {
            min_quantum,
            max_quantum,
        })
    }

    pub fn intersect(&self, other: Self) -> Result<Self, SpecError> {
        let min_q = self.min_quantum.max(other.min_quantum);
        let max_q = self.max_quantum.min(other.max_quantum);
        if min_q > max_q {
            return Err(SpecError::InvalidQuantumBounds {
                min_quantum: min_q,
                max_quantum: max_q,
            });
        }
        Ok(Self {
            min_quantum: min_q,
            max_quantum: max_q,
        })
    }

    pub fn contains(&self, value: u32) -> bool {
        value >= self.min_quantum && value <= self.max_quantum
    }

    pub fn clamp(&self, value: u32) -> u32 {
        value.clamp(self.min_quantum, self.max_quantum)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipeWireNodeConfig {
    pub node_id: String,
    pub sample_rate_hz: u32,
    pub node_latency: Option<NodeLatencySpec>,
    pub force_quantum: Option<u32>,
    pub min_quantum: u32,
    pub max_quantum: u32,
    pub alignment: QuantumAlignmentMode,
    pub hot_switch_policy: HotSwitchPolicy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NegotiatedQuantum {
    pub node_id: String,
    pub effective_quantum: u32,
    pub graph_rate_hz: u32,
    pub latency_us: f64,
    pub source: QuantumConstraintSource,
    pub aligned_from: u32,
    pub was_clamped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotSwitchPlan {
    pub node_id: String,
    pub from_quantum: u32,
    pub to_quantum: u32,
    pub decision: HotSwitchDecision,
    pub transition_cycles: u32,
    pub property_updates: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotSwitchRecord {
    pub cycle: u64,
    pub node_id: String,
    pub from_quantum: u32,
    pub to_quantum: u32,
    pub decision: HotSwitchDecision,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphNegotiationSummary {
    pub graph_rate_hz: u32,
    pub effective_graph_quantum: u32,
    pub limiting_nodes: BTreeSet<String>,
    pub node_results: BTreeMap<String, NegotiatedQuantum>,
}

#[derive(Debug, Clone)]
pub struct PipeWireQuantumCoordinator {
    graph_rate_hz: u32,
    global_bounds: QuantumBounds,
    cooldown_cycles: u64,
    nodes: BTreeMap<String, PipeWireNodeConfig>,
    active_quantums: BTreeMap<String, u32>,
    last_switch_cycle: BTreeMap<String, u64>,
    history: Vec<HotSwitchRecord>,
}

pub fn validate_sample_rate(rate_hz: u32) -> Result<(), SpecError> {
    if !(DEFAULT_MIN_RATE_HZ..=DEFAULT_MAX_RATE_HZ).contains(&rate_hz) {
        return Err(SpecError::InvalidSampleRate { rate_hz });
    }
    Ok(())
}

pub fn is_power_of_two_quantum(value: u32) -> bool {
    value >= HARD_MIN_QUANTUM && value <= HARD_MAX_QUANTUM && value.is_power_of_two()
}

pub fn align_power_of_two(
    value: u32,
    mode: QuantumAlignmentMode,
    bounds: QuantumBounds,
) -> Result<u32, SpecError> {
    let valid_bounds = QuantumBounds::new(bounds.min_quantum, bounds.max_quantum)?;
    if value == 0 {
        return Err(SpecError::QuantumOutOfRange {
            value,
            min_quantum: valid_bounds.min_quantum,
            max_quantum: valid_bounds.max_quantum,
        });
    }
    let candidate = match mode {
        QuantumAlignmentMode::FloorPow2 => {
            if value.is_power_of_two() {
                value
            } else {
                let shift = 31_u32.saturating_sub(value.leading_zeros());
                1_u32 << shift
            }
        }
        QuantumAlignmentMode::CeilPow2 => value
            .checked_next_power_of_two()
            .unwrap_or(valid_bounds.max_quantum),
        QuantumAlignmentMode::NearestPow2 => {
            if value.is_power_of_two() {
                value
            } else {
                let low_shift = 31_u32.saturating_sub(value.leading_zeros());
                let low = 1_u32 << low_shift;
                let high = low.saturating_mul(2);
                let dist_low = value.saturating_sub(low);
                let dist_high = high.saturating_sub(value);
                if dist_low <= dist_high { low } else { high }
            }
        }
    };
    Ok(valid_bounds.clamp(candidate))
}

pub fn compute_latency_micros(quantum: u32, rate_hz: u32) -> Result<f64, SpecError> {
    validate_sample_rate(rate_hz)?;
    if quantum == 0 {
        return Err(SpecError::QuantumOutOfRange {
            value: quantum,
            min_quantum: HARD_MIN_QUANTUM,
            max_quantum: HARD_MAX_QUANTUM,
        });
    }
    Ok((f64::from(quantum) * 1_000_000.0) / f64::from(rate_hz))
}

pub fn build_property_updates(
    node_latency: Option<NodeLatencySpec>,
    force_quantum: Option<u32>,
    bounds: QuantumBounds,
) -> BTreeMap<String, String> {
    let mut props = BTreeMap::new();
    props.insert(
        "clock.min-quantum".to_owned(),
        bounds.min_quantum.to_string(),
    );
    props.insert(
        "clock.max-quantum".to_owned(),
        bounds.max_quantum.to_string(),
    );
    if let Some(latency) = node_latency {
        props.insert("node.latency".to_owned(), latency.format_prop());
    }
    match force_quantum {
        Some(value) => {
            props.insert("clock.force-quantum".to_owned(), value.to_string());
        }
        None => {
            props.insert("clock.force-quantum".to_owned(), "0".to_owned());
        }
    }
    props
}

pub fn negotiate_quantum(
    config: &PipeWireNodeConfig,
    graph_rate_hz: u32,
    global_bounds: QuantumBounds,
) -> Result<NegotiatedQuantum, SpecError> {
    if config.node_id.trim().is_empty() {
        return Err(SpecError::EmptyNodeId);
    }
    validate_sample_rate(graph_rate_hz)?;
    validate_sample_rate(config.sample_rate_hz)?;
    if config.sample_rate_hz != graph_rate_hz {
        return Err(SpecError::RateMismatch {
            node_rate_hz: config.sample_rate_hz,
            graph_rate_hz,
        });
    }
    let valid_global = QuantumBounds::new(global_bounds.min_quantum, global_bounds.max_quantum)?;
    let node_bounds = QuantumBounds::new(config.min_quantum, config.max_quantum)?;
    let effective_bounds = valid_global.intersect(node_bounds)?;

    let (raw_target, base_source) = match (config.force_quantum, config.node_latency) {
        (Some(forced), _) => {
            if forced == 0 {
                return Err(SpecError::InvalidForceQuantum { value: forced });
            }
            (forced, QuantumConstraintSource::ForceQuantum)
        }
        (None, Some(latency)) => (
            latency.rescaled_quantum(graph_rate_hz)?,
            QuantumConstraintSource::NodeLatency,
        ),
        (None, None) => (
            effective_bounds.min_quantum,
            QuantumConstraintSource::GlobalDefault,
        ),
    };

    let aligned = align_power_of_two(raw_target, config.alignment, effective_bounds)?;
    let out_of_bounds = !effective_bounds.contains(raw_target);
    let source = if out_of_bounds && base_source != QuantumConstraintSource::GlobalDefault {
        QuantumConstraintSource::NodeRangeClamp
    } else {
        base_source
    };
    let latency_us = compute_latency_micros(aligned, graph_rate_hz)?;

    Ok(NegotiatedQuantum {
        node_id: config.node_id.clone(),
        effective_quantum: aligned,
        graph_rate_hz,
        latency_us,
        source,
        aligned_from: raw_target,
        was_clamped: out_of_bounds,
    })
}

impl PipeWireQuantumCoordinator {
    pub fn new(graph_rate_hz: u32, global_bounds: QuantumBounds) -> Result<Self, SpecError> {
        validate_sample_rate(graph_rate_hz)?;
        let valid_bounds =
            QuantumBounds::new(global_bounds.min_quantum, global_bounds.max_quantum)?;
        Ok(Self {
            graph_rate_hz,
            global_bounds: valid_bounds,
            cooldown_cycles: DEFAULT_COOLDOWN_CYCLES,
            nodes: BTreeMap::new(),
            active_quantums: BTreeMap::new(),
            last_switch_cycle: BTreeMap::new(),
            history: Vec::new(),
        })
    }

    pub fn graph_rate_hz(&self) -> u32 {
        self.graph_rate_hz
    }

    pub fn global_bounds(&self) -> QuantumBounds {
        self.global_bounds
    }

    pub fn register_node(
        &mut self,
        config: PipeWireNodeConfig,
    ) -> Result<NegotiatedQuantum, SpecError> {
        let negotiated = negotiate_quantum(&config, self.graph_rate_hz, self.global_bounds)?;
        let node_id = config.node_id.clone();
        self.nodes.insert(node_id.clone(), config);
        self.active_quantums
            .insert(node_id, negotiated.effective_quantum);
        Ok(negotiated)
    }

    pub fn negotiate_node(
        &self,
        config: &PipeWireNodeConfig,
    ) -> Result<NegotiatedQuantum, SpecError> {
        negotiate_quantum(config, self.graph_rate_hz, self.global_bounds)
    }

    pub fn negotiate_graph(&self) -> Result<GraphNegotiationSummary, SpecError> {
        let mut node_results = BTreeMap::new();
        let mut min_effective = self.global_bounds.max_quantum;

        for (node_id, config) in &self.nodes {
            let negotiated = negotiate_quantum(config, self.graph_rate_hz, self.global_bounds)?;
            if negotiated.effective_quantum < min_effective {
                min_effective = negotiated.effective_quantum;
            }
            node_results.insert(node_id.clone(), negotiated);
        }

        if node_results.is_empty() {
            min_effective = self.global_bounds.min_quantum;
        }

        let mut limiting_nodes = BTreeSet::new();
        for (node_id, result) in &node_results {
            if result.effective_quantum == min_effective {
                limiting_nodes.insert(node_id.clone());
            }
        }

        Ok(GraphNegotiationSummary {
            graph_rate_hz: self.graph_rate_hz,
            effective_graph_quantum: min_effective,
            limiting_nodes,
            node_results,
        })
    }

    pub fn plan_hot_switch(
        &self,
        node_id: &str,
        new_force_quantum: Option<u32>,
        new_latency: Option<NodeLatencySpec>,
        stream_active: bool,
        current_cycle: u64,
    ) -> Result<HotSwitchPlan, SpecError> {
        let current = self
            .nodes
            .get(node_id)
            .ok_or_else(|| SpecError::NodeNotFound {
                node_id: node_id.to_owned(),
            })?;
        let from_quantum = self
            .active_quantums
            .get(node_id)
            .copied()
            .unwrap_or(self.global_bounds.min_quantum);

        let mut candidate = current.clone();
        candidate.force_quantum = new_force_quantum;
        candidate.node_latency = new_latency;

        let negotiated = negotiate_quantum(&candidate, self.graph_rate_hz, self.global_bounds)?;
        let node_bounds = QuantumBounds::new(candidate.min_quantum, candidate.max_quantum)?;
        let effective_bounds = self.global_bounds.intersect(node_bounds)?;
        let property_updates = build_property_updates(
            candidate.node_latency,
            candidate.force_quantum,
            effective_bounds,
        );

        if negotiated.effective_quantum == from_quantum {
            return Ok(HotSwitchPlan {
                node_id: node_id.to_owned(),
                from_quantum,
                to_quantum: negotiated.effective_quantum,
                decision: HotSwitchDecision::NoChange,
                transition_cycles: 0,
                property_updates,
            });
        }

        if let Some(last_cycle) = self.last_switch_cycle.get(node_id).copied() {
            let elapsed = current_cycle.saturating_sub(last_cycle);
            if elapsed < self.cooldown_cycles {
                return Err(SpecError::HotSwitchCooldownActive {
                    remaining_cycles: self.cooldown_cycles - elapsed,
                });
            }
        }

        let (decision, transition_cycles) = match current.hot_switch_policy {
            HotSwitchPolicy::ImmediateNextCycle => (HotSwitchDecision::ScheduledNextCycle, 1),
            HotSwitchPolicy::CrossfadeDrain => {
                if stream_active {
                    (HotSwitchDecision::DrainAndSwitch, 2)
                } else {
                    (HotSwitchDecision::ScheduledNextCycle, 1)
                }
            }
            HotSwitchPolicy::RequireIdle => {
                if stream_active {
                    return Ok(HotSwitchPlan {
                        node_id: node_id.to_owned(),
                        from_quantum,
                        to_quantum: negotiated.effective_quantum,
                        decision: HotSwitchDecision::DeferredUntilIdle,
                        transition_cycles: 0,
                        property_updates,
                    });
                }
                (HotSwitchDecision::ScheduledNextCycle, 1)
            }
        };

        Ok(HotSwitchPlan {
            node_id: node_id.to_owned(),
            from_quantum,
            to_quantum: negotiated.effective_quantum,
            decision,
            transition_cycles,
            property_updates,
        })
    }

    pub fn commit_hot_switch(
        &mut self,
        node_id: &str,
        new_force_quantum: Option<u32>,
        new_latency: Option<NodeLatencySpec>,
        stream_active: bool,
        current_cycle: u64,
    ) -> Result<HotSwitchPlan, SpecError> {
        let plan = self.plan_hot_switch(
            node_id,
            new_force_quantum,
            new_latency,
            stream_active,
            current_cycle,
        )?;
        match plan.decision {
            HotSwitchDecision::DeferredUntilIdle | HotSwitchDecision::Rejected => {
                return Err(SpecError::HotSwitchBlockedBusy {
                    node_id: node_id.to_owned(),
                });
            }
            HotSwitchDecision::NoChange => {
                if let Some(entry) = self.nodes.get_mut(node_id) {
                    entry.force_quantum = new_force_quantum;
                    entry.node_latency = new_latency;
                }
            }
            HotSwitchDecision::ScheduledNextCycle | HotSwitchDecision::DrainAndSwitch => {
                if let Some(entry) = self.nodes.get_mut(node_id) {
                    entry.force_quantum = new_force_quantum;
                    entry.node_latency = new_latency;
                }
                self.active_quantums
                    .insert(node_id.to_owned(), plan.to_quantum);
                self.last_switch_cycle
                    .insert(node_id.to_owned(), current_cycle);
            }
        }

        if self.history.len() >= MAX_HISTORY_ENTRIES {
            self.history.remove(0);
        }
        self.history.push(HotSwitchRecord {
            cycle: current_cycle,
            node_id: plan.node_id.clone(),
            from_quantum: plan.from_quantum,
            to_quantum: plan.to_quantum,
            decision: plan.decision,
        });
        Ok(plan)
    }

    pub fn history(&self) -> &[HotSwitchRecord] {
        &self.history
    }

    pub fn active_quantum(&self, node_id: &str) -> Option<u32> {
        self.active_quantums.get(node_id).copied()
    }
}

#[cfg(test)]
mod tests;
