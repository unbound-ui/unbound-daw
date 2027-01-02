use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const NS_PER_SECOND: i128 = 1_000_000_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_QUANTUM_FRAMES: u32 = 16_384;
const MAX_OFFSET_ABS_NS: i64 = 10_000_000_000;
const MAX_OFFSET_ABS_RATE: i32 = 4_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipewireLatencyOffsetError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidQuantum {
        quantum_frames: u32,
    },
    EmptyNodeName,
    DuplicateNodeId {
        node_id: u32,
    },
    NodeNotFound {
        node_id: u32,
    },
    OffsetOutOfRange {
        node_id: u32,
        offset_ns: i64,
        limit_ns: i64,
    },
    RateOffsetOutOfRange {
        node_id: u32,
        offset_rate: i32,
        limit_rate: i32,
    },
    DualUnitMismatch {
        node_id: u32,
        offset_ns: i64,
        offset_rate: i32,
        tolerance_ns: i64,
    },
    NegativeBaseLatency {
        node_id: u32,
        latency_ns: i64,
    },
    CycleDetected {
        node_id: u32,
    },
    SelfEdgeNotAllowed {
        node_id: u32,
    },
    ArithmeticOverflow,
    InvalidTolerance {
        tolerance_ns: i64,
    },
    MissingLatencyProperty {
        node_id: u32,
    },
}

impl fmt::Display for PipewireLatencyOffsetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{} Hz（有效范围 1..={} Hz）",
                    sample_rate_hz, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::InvalidQuantum { quantum_frames } => {
                write!(
                    f,
                    "量子缓冲帧数无效：{} 帧（有效范围 1..={} 帧）",
                    quantum_frames, MAX_QUANTUM_FRAMES
                )
            }
            Self::EmptyNodeName => write!(f, "节点名称不能为空"),
            Self::DuplicateNodeId { node_id } => {
                write!(f, "节点标识重复：{}", node_id)
            }
            Self::NodeNotFound { node_id } => {
                write!(f, "未找到节点标识：{}", node_id)
            }
            Self::OffsetOutOfRange {
                node_id,
                offset_ns,
                limit_ns,
            } => {
                write!(
                    f,
                    "节点 {} 的纳秒延迟偏移 {} ns 超出允许范围 ±{} ns",
                    node_id, offset_ns, limit_ns
                )
            }
            Self::RateOffsetOutOfRange {
                node_id,
                offset_rate,
                limit_rate,
            } => {
                write!(
                    f,
                    "节点 {} 的采样延迟偏移 {} 样本超出允许范围 ±{} 样本",
                    node_id, offset_rate, limit_rate
                )
            }
            Self::DualUnitMismatch {
                node_id,
                offset_ns,
                offset_rate,
                tolerance_ns,
            } => {
                write!(
                    f,
                    "节点 {} 的双单位偏移不一致：{} ns 与 {} 样本差异超过容差 {} ns",
                    node_id, offset_ns, offset_rate, tolerance_ns
                )
            }
            Self::NegativeBaseLatency {
                node_id,
                latency_ns,
            } => {
                write!(
                    f,
                    "节点 {} 的基础延迟不能为负值：{} ns",
                    node_id, latency_ns
                )
            }
            Self::CycleDetected { node_id } => {
                write!(f, "图拓扑存在环路，涉及节点 {}", node_id)
            }
            Self::SelfEdgeNotAllowed { node_id } => {
                write!(f, "不允许节点 {} 建立自环连接", node_id)
            }
            Self::ArithmeticOverflow => write!(f, "延迟补偿汇总计算发生整数溢出"),
            Self::InvalidTolerance { tolerance_ns } => {
                write!(
                    f,
                    "双单位容差值无效：{} ns（必须大于或等于 0）",
                    tolerance_ns
                )
            }
            Self::MissingLatencyProperty { node_id } => {
                write!(f, "节点 {} 缺少有效的延迟偏移属性", node_id)
            }
        }
    }
}

impl std::error::Error for PipewireLatencyOffsetError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LatencyDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatencyUnitPreference {
    PreferNanoseconds,
    PreferSamples,
    RequireConsistent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedUnitSource {
    FromNanoseconds,
    FromSamples,
    DualVerified,
    ZeroDefault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipewireQuantumConfig {
    sample_rate_hz: u32,
    quantum_frames: u32,
}

impl PipewireQuantumConfig {
    pub fn new(
        sample_rate_hz: u32,
        quantum_frames: u32,
    ) -> Result<Self, PipewireLatencyOffsetError> {
        if sample_rate_hz == 0 || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(PipewireLatencyOffsetError::InvalidSampleRate { sample_rate_hz });
        }
        if quantum_frames == 0 || quantum_frames > MAX_QUANTUM_FRAMES {
            return Err(PipewireLatencyOffsetError::InvalidQuantum { quantum_frames });
        }
        Ok(Self {
            sample_rate_hz,
            quantum_frames,
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn quantum_frames(&self) -> u32 {
        self.quantum_frames
    }

    pub fn quantum_duration_ns(&self) -> Result<i64, PipewireLatencyOffsetError> {
        let sr = i128::from(self.sample_rate_hz);
        let q = i128::from(self.quantum_frames);
        let numer = q
            .checked_mul(NS_PER_SECOND)
            .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?;
        let rounded = div_round_half_away(numer, sr)?;
        i64::try_from(rounded).map_err(|_| PipewireLatencyOffsetError::ArithmeticOverflow)
    }

    pub fn ns_to_samples_round(&self, offset_ns: i64) -> Result<i32, PipewireLatencyOffsetError> {
        let sr = i128::from(self.sample_rate_hz);
        let numer = i128::from(offset_ns)
            .checked_mul(sr)
            .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?;
        let rounded = div_round_half_away(numer, NS_PER_SECOND)?;
        i32::try_from(rounded).map_err(|_| PipewireLatencyOffsetError::ArithmeticOverflow)
    }

    pub fn samples_to_ns_round(&self, samples: i32) -> Result<i64, PipewireLatencyOffsetError> {
        let sr = i128::from(self.sample_rate_hz);
        let numer = i128::from(samples)
            .checked_mul(NS_PER_SECOND)
            .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?;
        let rounded = div_round_half_away(numer, sr)?;
        i64::try_from(rounded).map_err(|_| PipewireLatencyOffsetError::ArithmeticOverflow)
    }

    pub fn default_dual_unit_tolerance_ns(&self) -> Result<i64, PipewireLatencyOffsetError> {
        let sr = i128::from(self.sample_rate_hz);
        let half_sample_ns = div_round_half_away(NS_PER_SECOND, sr.saturating_mul(2))?;
        let raw = half_sample_ns.saturating_add(1);
        i64::try_from(raw).map_err(|_| PipewireLatencyOffsetError::ArithmeticOverflow)
    }
}

fn div_round_half_away(numer: i128, denom: i128) -> Result<i128, PipewireLatencyOffsetError> {
    if denom <= 0 {
        return Err(PipewireLatencyOffsetError::ArithmeticOverflow);
    }
    let abs_num = numer
        .checked_abs()
        .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?;
    let half = denom / 2;
    let rounded_abs = abs_num
        .checked_add(half)
        .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?
        / denom;
    if numer < 0 {
        Ok(-rounded_abs)
    } else {
        Ok(rounded_abs)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaLatencyOffsetProp {
    node_id: u32,
    direction: LatencyDirection,
    offset_ns: Option<i64>,
    offset_rate: Option<i32>,
}

impl SpaLatencyOffsetProp {
    pub fn empty(node_id: u32, direction: LatencyDirection) -> Self {
        Self {
            node_id,
            direction,
            offset_ns: None,
            offset_rate: None,
        }
    }

    pub fn with_nanoseconds(
        node_id: u32,
        direction: LatencyDirection,
        offset_ns: i64,
    ) -> Result<Self, PipewireLatencyOffsetError> {
        if offset_ns.unsigned_abs() > MAX_OFFSET_ABS_NS as u64 {
            return Err(PipewireLatencyOffsetError::OffsetOutOfRange {
                node_id,
                offset_ns,
                limit_ns: MAX_OFFSET_ABS_NS,
            });
        }
        Ok(Self {
            node_id,
            direction,
            offset_ns: Some(offset_ns),
            offset_rate: None,
        })
    }

    pub fn with_samples(
        node_id: u32,
        direction: LatencyDirection,
        offset_rate: i32,
    ) -> Result<Self, PipewireLatencyOffsetError> {
        if offset_rate.unsigned_abs() > MAX_OFFSET_ABS_RATE as u32 {
            return Err(PipewireLatencyOffsetError::RateOffsetOutOfRange {
                node_id,
                offset_rate,
                limit_rate: MAX_OFFSET_ABS_RATE,
            });
        }
        Ok(Self {
            node_id,
            direction,
            offset_ns: None,
            offset_rate: Some(offset_rate),
        })
    }

    pub fn with_dual_units(
        node_id: u32,
        direction: LatencyDirection,
        offset_ns: i64,
        offset_rate: i32,
    ) -> Result<Self, PipewireLatencyOffsetError> {
        if offset_ns.unsigned_abs() > MAX_OFFSET_ABS_NS as u64 {
            return Err(PipewireLatencyOffsetError::OffsetOutOfRange {
                node_id,
                offset_ns,
                limit_ns: MAX_OFFSET_ABS_NS,
            });
        }
        if offset_rate.unsigned_abs() > MAX_OFFSET_ABS_RATE as u32 {
            return Err(PipewireLatencyOffsetError::RateOffsetOutOfRange {
                node_id,
                offset_rate,
                limit_rate: MAX_OFFSET_ABS_RATE,
            });
        }
        Ok(Self {
            node_id,
            direction,
            offset_ns: Some(offset_ns),
            offset_rate: Some(offset_rate),
        })
    }

    pub fn node_id(&self) -> u32 {
        self.node_id
    }

    pub fn direction(&self) -> LatencyDirection {
        self.direction
    }

    pub fn offset_ns(&self) -> Option<i64> {
        self.offset_ns
    }

    pub fn offset_rate(&self) -> Option<i32> {
        self.offset_rate
    }

    pub fn resolve(
        &self,
        config: &PipewireQuantumConfig,
        preference: LatencyUnitPreference,
        tolerance_ns: i64,
    ) -> Result<CompensationResolution, PipewireLatencyOffsetError> {
        if tolerance_ns < 0 {
            return Err(PipewireLatencyOffsetError::InvalidTolerance { tolerance_ns });
        }
        match (self.offset_ns, self.offset_rate) {
            (None, None) => {
                if preference == LatencyUnitPreference::RequireConsistent {
                    return Err(PipewireLatencyOffsetError::MissingLatencyProperty {
                        node_id: self.node_id,
                    });
                }
                Ok(CompensationResolution {
                    node_id: self.node_id,
                    direction: self.direction,
                    resolved_ns: 0,
                    resolved_samples: 0,
                    rounding_error_ns: 0,
                    source_unit: ResolvedUnitSource::ZeroDefault,
                })
            }
            (Some(ns), None) => {
                let samples = config.ns_to_samples_round(ns)?;
                let back_ns = config.samples_to_ns_round(samples)?;
                let err_ns = ns
                    .checked_sub(back_ns)
                    .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?
                    .abs();
                Ok(CompensationResolution {
                    node_id: self.node_id,
                    direction: self.direction,
                    resolved_ns: ns,
                    resolved_samples: samples,
                    rounding_error_ns: err_ns,
                    source_unit: ResolvedUnitSource::FromNanoseconds,
                })
            }
            (None, Some(rate)) => {
                let ns = config.samples_to_ns_round(rate)?;
                Ok(CompensationResolution {
                    node_id: self.node_id,
                    direction: self.direction,
                    resolved_ns: ns,
                    resolved_samples: rate,
                    rounding_error_ns: 0,
                    source_unit: ResolvedUnitSource::FromSamples,
                })
            }
            (Some(ns), Some(rate)) => {
                let rate_as_ns = config.samples_to_ns_round(rate)?;
                let diff_ns = ns
                    .checked_sub(rate_as_ns)
                    .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?
                    .abs();
                match preference {
                    LatencyUnitPreference::PreferNanoseconds => {
                        let samples = config.ns_to_samples_round(ns)?;
                        let back_ns = config.samples_to_ns_round(samples)?;
                        let err_ns = ns
                            .checked_sub(back_ns)
                            .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?
                            .abs();
                        Ok(CompensationResolution {
                            node_id: self.node_id,
                            direction: self.direction,
                            resolved_ns: ns,
                            resolved_samples: samples,
                            rounding_error_ns: err_ns,
                            source_unit: ResolvedUnitSource::FromNanoseconds,
                        })
                    }
                    LatencyUnitPreference::PreferSamples => Ok(CompensationResolution {
                        node_id: self.node_id,
                        direction: self.direction,
                        resolved_ns: rate_as_ns,
                        resolved_samples: rate,
                        rounding_error_ns: diff_ns,
                        source_unit: ResolvedUnitSource::FromSamples,
                    }),
                    LatencyUnitPreference::RequireConsistent => {
                        if diff_ns > tolerance_ns {
                            return Err(PipewireLatencyOffsetError::DualUnitMismatch {
                                node_id: self.node_id,
                                offset_ns: ns,
                                offset_rate: rate,
                                tolerance_ns,
                            });
                        }
                        Ok(CompensationResolution {
                            node_id: self.node_id,
                            direction: self.direction,
                            resolved_ns: ns,
                            resolved_samples: rate,
                            rounding_error_ns: diff_ns,
                            source_unit: ResolvedUnitSource::DualVerified,
                        })
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompensationResolution {
    pub node_id: u32,
    pub direction: LatencyDirection,
    pub resolved_ns: i64,
    pub resolved_samples: i32,
    pub rounding_error_ns: i64,
    pub source_unit: ResolvedUnitSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeLatencySpec {
    node_id: u32,
    name: String,
    direction: LatencyDirection,
    base_latency_ns: i64,
    process_latency_ns: i64,
    quantum_multiplier: u32,
    offset_prop: SpaLatencyOffsetProp,
    bypassed: bool,
}

impl NodeLatencySpec {
    pub fn new(
        node_id: u32,
        name: impl Into<String>,
        direction: LatencyDirection,
        base_latency_ns: i64,
        process_latency_ns: i64,
        quantum_multiplier: u32,
        offset_prop: SpaLatencyOffsetProp,
    ) -> Result<Self, PipewireLatencyOffsetError> {
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(PipewireLatencyOffsetError::EmptyNodeName);
        }
        if base_latency_ns < 0 {
            return Err(PipewireLatencyOffsetError::NegativeBaseLatency {
                node_id,
                latency_ns: base_latency_ns,
            });
        }
        if process_latency_ns < 0 {
            return Err(PipewireLatencyOffsetError::NegativeBaseLatency {
                node_id,
                latency_ns: process_latency_ns,
            });
        }
        Ok(Self {
            node_id,
            name: name_str,
            direction,
            base_latency_ns,
            process_latency_ns,
            quantum_multiplier,
            offset_prop,
            bypassed: false,
        })
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn node_id(&self) -> u32 {
        self.node_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn direction(&self) -> LatencyDirection {
        self.direction
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn evaluate(
        &self,
        config: &PipewireQuantumConfig,
        preference: LatencyUnitPreference,
        tolerance_ns: i64,
    ) -> Result<NodeLatencyBreakdown, PipewireLatencyOffsetError> {
        let compensation = self.offset_prop.resolve(config, preference, tolerance_ns)?;
        if self.bypassed {
            return Ok(NodeLatencyBreakdown {
                node_id: self.node_id,
                name: self.name.clone(),
                direction: self.direction,
                base_latency_ns: 0,
                process_latency_ns: 0,
                quantum_latency_ns: 0,
                compensation,
                total_node_ns: 0,
                total_node_samples: 0,
                underflow_clamped: false,
                bypassed: true,
            });
        }
        let one_quantum_ns = config.quantum_duration_ns()?;
        let quantum_latency_ns = one_quantum_ns
            .checked_mul(i64::from(self.quantum_multiplier))
            .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?;
        let raw_total = self
            .base_latency_ns
            .checked_add(self.process_latency_ns)
            .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?
            .checked_add(quantum_latency_ns)
            .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?
            .checked_add(compensation.resolved_ns)
            .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?;
        let (total_node_ns, underflow_clamped) = if raw_total < 0 {
            (0, true)
        } else {
            (raw_total, false)
        };
        let total_node_samples = config.ns_to_samples_round(total_node_ns)?;
        Ok(NodeLatencyBreakdown {
            node_id: self.node_id,
            name: self.name.clone(),
            direction: self.direction,
            base_latency_ns: self.base_latency_ns,
            process_latency_ns: self.process_latency_ns,
            quantum_latency_ns,
            compensation,
            total_node_ns,
            total_node_samples,
            underflow_clamped,
            bypassed: false,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeLatencyBreakdown {
    pub node_id: u32,
    pub name: String,
    pub direction: LatencyDirection,
    pub base_latency_ns: i64,
    pub process_latency_ns: i64,
    pub quantum_latency_ns: i64,
    pub compensation: CompensationResolution,
    pub total_node_ns: i64,
    pub total_node_samples: i32,
    pub underflow_clamped: bool,
    pub bypassed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphLatencySummary {
    pub sample_rate_hz: u32,
    pub quantum_frames: u32,
    pub node_breakdowns: BTreeMap<u32, NodeLatencyBreakdown>,
    pub cumulative_path_ns: BTreeMap<u32, i64>,
    pub branch_alignment_delays_ns: BTreeMap<u32, i64>,
    pub critical_path: Vec<u32>,
    pub total_end_to_end_ns: i64,
    pub total_end_to_end_samples: i32,
    pub total_input_offset_ns: i64,
    pub total_output_offset_ns: i64,
    pub max_rounding_error_ns: i64,
    pub underflow_clamped_nodes: BTreeSet<u32>,
}

impl GraphLatencySummary {
    pub fn within_budget_ns(&self, budget_ns: i64) -> bool {
        budget_ns >= 0 && self.total_end_to_end_ns <= budget_ns
    }

    pub fn within_budget_samples(&self, budget_samples: i32) -> bool {
        budget_samples >= 0 && self.total_end_to_end_samples <= budget_samples
    }
}

#[derive(Debug, Clone)]
pub struct PipewireLatencyGraph {
    config: PipewireQuantumConfig,
    nodes: BTreeMap<u32, NodeLatencySpec>,
    outgoing: BTreeMap<u32, BTreeSet<u32>>,
    incoming: BTreeMap<u32, BTreeSet<u32>>,
}

impl PipewireLatencyGraph {
    pub fn new(config: PipewireQuantumConfig) -> Self {
        Self {
            config,
            nodes: BTreeMap::new(),
            outgoing: BTreeMap::new(),
            incoming: BTreeMap::new(),
        }
    }

    pub fn config(&self) -> PipewireQuantumConfig {
        self.config
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn add_node(&mut self, node: NodeLatencySpec) -> Result<(), PipewireLatencyOffsetError> {
        let id = node.node_id();
        if self.nodes.contains_key(&id) {
            return Err(PipewireLatencyOffsetError::DuplicateNodeId { node_id: id });
        }
        self.nodes.insert(id, node);
        self.outgoing.insert(id, BTreeSet::new());
        self.incoming.insert(id, BTreeSet::new());
        Ok(())
    }

    pub fn update_offset_prop(
        &mut self,
        prop: SpaLatencyOffsetProp,
    ) -> Result<(), PipewireLatencyOffsetError> {
        let id = prop.node_id();
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or(PipewireLatencyOffsetError::NodeNotFound { node_id: id })?;
        node.offset_prop = prop;
        Ok(())
    }

    pub fn connect(
        &mut self,
        from_node_id: u32,
        to_node_id: u32,
    ) -> Result<(), PipewireLatencyOffsetError> {
        if !self.nodes.contains_key(&from_node_id) {
            return Err(PipewireLatencyOffsetError::NodeNotFound {
                node_id: from_node_id,
            });
        }
        if !self.nodes.contains_key(&to_node_id) {
            return Err(PipewireLatencyOffsetError::NodeNotFound {
                node_id: to_node_id,
            });
        }
        if from_node_id == to_node_id {
            return Err(PipewireLatencyOffsetError::SelfEdgeNotAllowed {
                node_id: from_node_id,
            });
        }
        if let Some(targets) = self.outgoing.get_mut(&from_node_id) {
            targets.insert(to_node_id);
        }
        if let Some(sources) = self.incoming.get_mut(&to_node_id) {
            sources.insert(from_node_id);
        }
        if let Err(err) = self.topological_order() {
            if let Some(targets) = self.outgoing.get_mut(&from_node_id) {
                targets.remove(&to_node_id);
            }
            if let Some(sources) = self.incoming.get_mut(&to_node_id) {
                sources.remove(&from_node_id);
            }
            return Err(err);
        }
        Ok(())
    }

    pub fn topological_order(&self) -> Result<Vec<u32>, PipewireLatencyOffsetError> {
        let mut in_degree: BTreeMap<u32, usize> = BTreeMap::new();
        let mut ready = BTreeSet::new();
        for (&id, preds) in &self.incoming {
            let deg = preds.len();
            in_degree.insert(id, deg);
            if deg == 0 {
                ready.insert(id);
            }
        }
        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(&current) = ready.first() {
            ready.remove(&current);
            order.push(current);
            if let Some(succs) = self.outgoing.get(&current) {
                for &succ in succs {
                    if let Some(deg) = in_degree.get_mut(&succ) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.insert(succ);
                        }
                    }
                }
            }
        }
        if order.len() != self.nodes.len() {
            let cycle_node = in_degree
                .into_iter()
                .find(|&(_, deg)| deg > 0)
                .map(|(id, _)| id)
                .unwrap_or(0);
            return Err(PipewireLatencyOffsetError::CycleDetected {
                node_id: cycle_node,
            });
        }
        Ok(order)
    }

    pub fn aggregate_end_to_end(
        &self,
        preference: LatencyUnitPreference,
        tolerance_ns: i64,
    ) -> Result<GraphLatencySummary, PipewireLatencyOffsetError> {
        let order = self.topological_order()?;
        let mut node_breakdowns = BTreeMap::new();
        let mut total_input_offset_ns: i64 = 0;
        let mut total_output_offset_ns: i64 = 0;
        let mut max_rounding_error_ns: i64 = 0;
        let mut underflow_clamped_nodes = BTreeSet::new();

        for &id in &order {
            if let Some(spec) = self.nodes.get(&id) {
                let breakdown = spec.evaluate(&self.config, preference, tolerance_ns)?;
                match breakdown.direction {
                    LatencyDirection::Input => {
                        total_input_offset_ns = total_input_offset_ns
                            .checked_add(breakdown.compensation.resolved_ns)
                            .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?;
                    }
                    LatencyDirection::Output => {
                        total_output_offset_ns = total_output_offset_ns
                            .checked_add(breakdown.compensation.resolved_ns)
                            .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?;
                    }
                }
                if breakdown.compensation.rounding_error_ns > max_rounding_error_ns {
                    max_rounding_error_ns = breakdown.compensation.rounding_error_ns;
                }
                if breakdown.underflow_clamped {
                    underflow_clamped_nodes.insert(id);
                }
                node_breakdowns.insert(id, breakdown);
            }
        }

        let mut cumulative_path_ns: BTreeMap<u32, i64> = BTreeMap::new();
        let mut critical_pred: BTreeMap<u32, u32> = BTreeMap::new();
        let mut branch_alignment_delays_ns: BTreeMap<u32, i64> = BTreeMap::new();

        for &id in &order {
            let own_ns = node_breakdowns
                .get(&id)
                .map(|b| b.total_node_ns)
                .unwrap_or(0);
            let mut max_pred_ns: i64 = 0;
            let mut chosen_pred: Option<u32> = None;
            let mut min_pred_ns: Option<i64> = None;
            if let Some(preds) = self.incoming.get(&id) {
                for &pred in preds {
                    let pred_total = cumulative_path_ns.get(&pred).copied().unwrap_or(0);
                    if chosen_pred.is_none() || pred_total > max_pred_ns {
                        max_pred_ns = pred_total;
                        chosen_pred = Some(pred);
                    }
                    min_pred_ns = Some(match min_pred_ns {
                        Some(m) => m.min(pred_total),
                        None => pred_total,
                    });
                }
            }
            if let Some(pred_id) = chosen_pred {
                critical_pred.insert(id, pred_id);
                let min_ns = min_pred_ns.unwrap_or(max_pred_ns);
                let spread = max_pred_ns
                    .checked_sub(min_ns)
                    .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?;
                branch_alignment_delays_ns.insert(id, spread);
            } else {
                branch_alignment_delays_ns.insert(id, 0);
            }
            let total_here = max_pred_ns
                .checked_add(own_ns)
                .ok_or(PipewireLatencyOffsetError::ArithmeticOverflow)?;
            cumulative_path_ns.insert(id, total_here);
        }

        let mut total_end_to_end_ns: i64 = 0;
        let mut terminal_node: Option<u32> = None;
        for (&id, &cum) in &cumulative_path_ns {
            if terminal_node.is_none() || cum > total_end_to_end_ns {
                total_end_to_end_ns = cum;
                terminal_node = Some(id);
            }
        }

        let mut critical_path = Vec::new();
        let mut cursor = terminal_node;
        while let Some(id) = cursor {
            critical_path.push(id);
            cursor = critical_pred.get(&id).copied();
        }
        critical_path.reverse();

        let total_end_to_end_samples = self.config.ns_to_samples_round(total_end_to_end_ns)?;

        Ok(GraphLatencySummary {
            sample_rate_hz: self.config.sample_rate_hz(),
            quantum_frames: self.config.quantum_frames(),
            node_breakdowns,
            cumulative_path_ns,
            branch_alignment_delays_ns,
            critical_path,
            total_end_to_end_ns,
            total_end_to_end_samples,
            total_input_offset_ns,
            total_output_offset_ns,
            max_rounding_error_ns,
            underflow_clamped_nodes,
        })
    }

    pub fn simulate_offset_sweep(
        &self,
        node_id: u32,
        offsets_ns: &[i64],
        preference: LatencyUnitPreference,
        tolerance_ns: i64,
    ) -> Result<Vec<GraphLatencySummary>, PipewireLatencyOffsetError> {
        let direction = self
            .nodes
            .get(&node_id)
            .ok_or(PipewireLatencyOffsetError::NodeNotFound { node_id })?
            .direction();
        let mut cloned = self.clone();
        let mut results = Vec::with_capacity(offsets_ns.len());
        for &offset_ns in offsets_ns {
            let prop = SpaLatencyOffsetProp::with_nanoseconds(node_id, direction, offset_ns)?;
            cloned.update_offset_prop(prop)?;
            results.push(cloned.aggregate_end_to_end(preference, tolerance_ns)?);
        }
        Ok(results)
    }
}

#[cfg(test)]
mod tests;
