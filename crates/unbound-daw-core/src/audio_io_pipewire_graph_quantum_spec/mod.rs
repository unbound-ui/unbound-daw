use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const MIN_SUPPORTED_RATE_HZ: u32 = 8_000;
const MAX_SUPPORTED_RATE_HZ: u32 = 384_000;
const MIN_QUANTUM_LIMIT: u32 = 16;
const MAX_QUANTUM_LIMIT: u32 = 8_192;

#[derive(Debug, Clone, PartialEq)]
pub enum QuantumSpecError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidQuantumValue {
        quantum: u32,
    },
    NonPowerOfTwoQuantum {
        quantum: u32,
    },
    InvalidQuantumBounds {
        min_quantum: u32,
        max_quantum: u32,
    },
    DefaultOutOfBounds {
        default_quantum: u32,
        min_quantum: u32,
        max_quantum: u32,
    },
    EmptyNodeId,
    EmptySourceId,
    DuplicateNodeId {
        node_id: String,
    },
    DuplicateSourceId {
        source_id: String,
    },
    UnknownNodeId {
        node_id: String,
    },
    ClockSourceNotFound {
        source_id: String,
    },
    EmptyAllowedRates,
    UnsupportedSampleRate {
        rate_hz: u32,
    },
    ForcedQuantumOutOfBounds {
        forced_quantum: u32,
        min_quantum: u32,
        max_quantum: u32,
    },
    ForcedPolicyConflict {
        detail: String,
    },
    InvalidLatencyBudgetMs {
        budget_ms: f64,
    },
    LatencyBudgetExceeded {
        actual_ms: f64,
        budget_ms: f64,
    },
    GraphEmpty,
    DynamicSwitchUnsupported {
        source_id: String,
    },
}

impl fmt::Display for QuantumSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "采样率 {rate_hz} Hz 超出有效范围")
            }
            Self::InvalidQuantumValue { quantum } => {
                write!(f, "量子大小 {quantum} 无效，必须位于允许范围内")
            }
            Self::NonPowerOfTwoQuantum { quantum } => {
                write!(f, "量子大小 {quantum} 不是 2 的正整数次幂")
            }
            Self::InvalidQuantumBounds {
                min_quantum,
                max_quantum,
            } => {
                write!(
                    f,
                    "缓冲边界无效：最小量子 {min_quantum} 大于最大量子 {max_quantum} 或超出限制"
                )
            }
            Self::DefaultOutOfBounds {
                default_quantum,
                min_quantum,
                max_quantum,
            } => {
                write!(
                    f,
                    "默认量子 {default_quantum} 超出缓冲边界 [{min_quantum}, {max_quantum}]"
                )
            }
            Self::EmptyNodeId => write!(f, "节点标识不能为空"),
            Self::EmptySourceId => write!(f, "时钟源标识不能为空"),
            Self::DuplicateNodeId { node_id } => {
                write!(f, "节点标识重复：{node_id}")
            }
            Self::DuplicateSourceId { source_id } => {
                write!(f, "时钟源标识重复：{source_id}")
            }
            Self::UnknownNodeId { node_id } => {
                write!(f, "未找到指定节点：{node_id}")
            }
            Self::ClockSourceNotFound { source_id } => {
                write!(f, "未找到指定时钟源：{source_id}")
            }
            Self::EmptyAllowedRates => write!(f, "允许的采样率集合不能为空"),
            Self::UnsupportedSampleRate { rate_hz } => {
                write!(f, "当前时钟源不支持采样率 {rate_hz} Hz")
            }
            Self::ForcedQuantumOutOfBounds {
                forced_quantum,
                min_quantum,
                max_quantum,
            } => {
                write!(
                    f,
                    "强制量子 {forced_quantum} 超出有效边界 [{min_quantum}, {max_quantum}]"
                )
            }
            Self::ForcedPolicyConflict { detail } => {
                write!(f, "强制时钟策略冲突：{detail}")
            }
            Self::InvalidLatencyBudgetMs { budget_ms } => {
                write!(f, "延迟预算无效：{budget_ms} 毫秒")
            }
            Self::LatencyBudgetExceeded {
                actual_ms,
                budget_ms,
            } => {
                write!(
                    f,
                    "协商周期延迟 {actual_ms:.3} 毫秒超出预算 {budget_ms:.3} 毫秒"
                )
            }
            Self::GraphEmpty => write!(f, "音频图中不存在任何已注册节点"),
            Self::DynamicSwitchUnsupported { source_id } => {
                write!(f, "时钟源 {source_id} 不支持动态量子切换")
            }
        }
    }
}

impl Error for QuantumSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockSourceKind {
    HardwareDriver,
    ForcedNode,
    Freewheel,
    SystemTimer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ForceClockPolicy {
    FollowGraph,
    ForceRate { rate_hz: u32 },
    ForceQuantum { quantum: u32 },
    ForceRateAndQuantum { rate_hz: u32, quantum: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeRole {
    Driver,
    DawEngine,
    CaptureClient,
    PlaybackClient,
    MonitorClient,
    BridgeClient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NegotiationReason {
    ForcedClockOverride,
    LockedNodeRequest,
    GraphMinimumDriver,
    DriverDefault,
    ClampedToBounds,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantumBounds {
    pub min_quantum: u32,
    pub max_quantum: u32,
    pub default_quantum: u32,
    pub require_power_of_two: bool,
}

impl QuantumBounds {
    pub fn new(
        min_quantum: u32,
        max_quantum: u32,
        default_quantum: u32,
        require_power_of_two: bool,
    ) -> Result<Self, QuantumSpecError> {
        let bounds = Self {
            min_quantum,
            max_quantum,
            default_quantum,
            require_power_of_two,
        };
        bounds.validate()?;
        Ok(bounds)
    }

    pub fn validate(&self) -> Result<(), QuantumSpecError> {
        if self.min_quantum < MIN_QUANTUM_LIMIT
            || self.max_quantum > MAX_QUANTUM_LIMIT
            || self.min_quantum > self.max_quantum
        {
            return Err(QuantumSpecError::InvalidQuantumBounds {
                min_quantum: self.min_quantum,
                max_quantum: self.max_quantum,
            });
        }
        if self.default_quantum < self.min_quantum || self.default_quantum > self.max_quantum {
            return Err(QuantumSpecError::DefaultOutOfBounds {
                default_quantum: self.default_quantum,
                min_quantum: self.min_quantum,
                max_quantum: self.max_quantum,
            });
        }
        if self.require_power_of_two {
            validate_power_of_two(self.min_quantum)?;
            validate_power_of_two(self.max_quantum)?;
            validate_power_of_two(self.default_quantum)?;
        }
        Ok(())
    }

    pub fn contains(&self, quantum: u32) -> bool {
        if quantum < self.min_quantum || quantum > self.max_quantum {
            return false;
        }
        if self.require_power_of_two && !is_power_of_two_positive(quantum) {
            return false;
        }
        true
    }

    pub fn clamp(&self, quantum: u32) -> u32 {
        let clamped = quantum.clamp(self.min_quantum, self.max_quantum);
        if self.require_power_of_two {
            nearest_power_of_two_within(clamped, self.min_quantum, self.max_quantum)
                .unwrap_or(self.default_quantum)
        } else {
            clamped
        }
    }

    pub fn intersect(&self, other: &Self) -> Option<Self> {
        let min_quantum = self.min_quantum.max(other.min_quantum);
        let max_quantum = self.max_quantum.min(other.max_quantum);
        if min_quantum > max_quantum {
            return None;
        }
        let require_power_of_two = self.require_power_of_two || other.require_power_of_two;
        let preferred = self.default_quantum.max(other.default_quantum);
        let clamped = preferred.clamp(min_quantum, max_quantum);
        let default_quantum = if require_power_of_two {
            nearest_power_of_two_within(clamped, min_quantum, max_quantum)?
        } else {
            clamped
        };
        let result = Self {
            min_quantum,
            max_quantum,
            default_quantum,
            require_power_of_two,
        };
        result.validate().ok()?;
        Some(result)
    }

    pub fn period_ms(&self, sample_rate_hz: u32, quantum: u32) -> Result<f64, QuantumSpecError> {
        if !self.contains(quantum) {
            return Err(QuantumSpecError::InvalidQuantumValue { quantum });
        }
        compute_period_ms(quantum, sample_rate_hz)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockSourceSpec {
    pub id: String,
    pub kind: ClockSourceKind,
    pub priority: u32,
    pub default_rate_hz: u32,
    pub allowed_rates_hz: BTreeSet<u32>,
    pub bounds: QuantumBounds,
    pub supports_dynamic_switch: bool,
}

impl ClockSourceSpec {
    pub fn validate(&self) -> Result<(), QuantumSpecError> {
        if self.id.trim().is_empty() {
            return Err(QuantumSpecError::EmptySourceId);
        }
        if self.allowed_rates_hz.is_empty() {
            return Err(QuantumSpecError::EmptyAllowedRates);
        }
        for &rate in &self.allowed_rates_hz {
            validate_sample_rate(rate)?;
        }
        validate_sample_rate(self.default_rate_hz)?;
        if !self.allowed_rates_hz.contains(&self.default_rate_hz) {
            return Err(QuantumSpecError::UnsupportedSampleRate {
                rate_hz: self.default_rate_hz,
            });
        }
        self.bounds.validate()
    }

    pub fn default_hardware(id: &str) -> Result<Self, QuantumSpecError> {
        let source = Self {
            id: id.to_string(),
            kind: ClockSourceKind::HardwareDriver,
            priority: 100,
            default_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            allowed_rates_hz: standard_allowed_rates_hz(),
            bounds: QuantumBounds::new(32, 2_048, 256, true)?,
            supports_dynamic_switch: true,
        };
        source.validate()?;
        Ok(source)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeQuantumRequest {
    pub node_id: String,
    pub role: NodeRole,
    pub min_quantum: u32,
    pub max_quantum: u32,
    pub preferred_quantum: u32,
    pub preferred_rate_hz: u32,
    pub latency_budget_ms: Option<f64>,
    pub force_policy: ForceClockPolicy,
    pub force_clock_source_id: Option<String>,
    pub locked: bool,
    pub priority: u32,
}

impl NodeQuantumRequest {
    pub fn validate(
        &self,
        allowed_rates_hz: &BTreeSet<u32>,
        require_power_of_two: bool,
    ) -> Result<(), QuantumSpecError> {
        if self.node_id.trim().is_empty() {
            return Err(QuantumSpecError::EmptyNodeId);
        }
        let bounds = QuantumBounds::new(
            self.min_quantum,
            self.max_quantum,
            self.preferred_quantum,
            require_power_of_two,
        )?;
        validate_sample_rate(self.preferred_rate_hz)?;
        if !allowed_rates_hz.contains(&self.preferred_rate_hz) {
            return Err(QuantumSpecError::UnsupportedSampleRate {
                rate_hz: self.preferred_rate_hz,
            });
        }
        if let Some(budget_ms) = self.latency_budget_ms
            && (!budget_ms.is_finite() || budget_ms <= 0.0)
        {
            return Err(QuantumSpecError::InvalidLatencyBudgetMs { budget_ms });
        }
        validate_force_policy(self.force_policy, allowed_rates_hz, &bounds)?;
        if let Some(source_id) = &self.force_clock_source_id
            && source_id.trim().is_empty()
        {
            return Err(QuantumSpecError::EmptySourceId);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NegotiatedQuantumPlan {
    pub clock_source_id: String,
    pub clock_source_kind: ClockSourceKind,
    pub sample_rate_hz: u32,
    pub quantum: u32,
    pub min_quantum: u32,
    pub max_quantum: u32,
    pub period_ms: f64,
    pub round_trip_estimate_ms: f64,
    pub winning_node_id: Option<String>,
    pub reason: NegotiationReason,
    pub node_clamped_flags: BTreeMap<String, bool>,
    pub metadata_properties: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PipeWireQuantumGraphSpec {
    sources: BTreeMap<String, ClockSourceSpec>,
    active_source_id: String,
    nodes: BTreeMap<String, NodeQuantumRequest>,
    global_force_policy: ForceClockPolicy,
    global_min_quantum: u32,
    global_max_quantum: u32,
    require_power_of_two: bool,
    allowed_rates_hz: BTreeSet<u32>,
}

impl PipeWireQuantumGraphSpec {
    pub fn new(
        default_source: ClockSourceSpec,
        global_min_quantum: u32,
        global_max_quantum: u32,
        require_power_of_two: bool,
    ) -> Result<Self, QuantumSpecError> {
        default_source.validate()?;
        if global_min_quantum < MIN_QUANTUM_LIMIT
            || global_max_quantum > MAX_QUANTUM_LIMIT
            || global_min_quantum > global_max_quantum
        {
            return Err(QuantumSpecError::InvalidQuantumBounds {
                min_quantum: global_min_quantum,
                max_quantum: global_max_quantum,
            });
        }
        if require_power_of_two {
            validate_power_of_two(global_min_quantum)?;
            validate_power_of_two(global_max_quantum)?;
        }
        let active_source_id = default_source.id.clone();
        let allowed_rates_hz = default_source.allowed_rates_hz.clone();
        let mut sources = BTreeMap::new();
        sources.insert(active_source_id.clone(), default_source);
        Ok(Self {
            sources,
            active_source_id,
            nodes: BTreeMap::new(),
            global_force_policy: ForceClockPolicy::FollowGraph,
            global_min_quantum,
            global_max_quantum,
            require_power_of_two,
            allowed_rates_hz,
        })
    }

    pub fn active_source_id(&self) -> &str {
        &self.active_source_id
    }

    pub fn global_force_policy(&self) -> ForceClockPolicy {
        self.global_force_policy
    }

    pub fn sources(&self) -> &BTreeMap<String, ClockSourceSpec> {
        &self.sources
    }

    pub fn nodes(&self) -> &BTreeMap<String, NodeQuantumRequest> {
        &self.nodes
    }

    pub fn register_source(&mut self, source: ClockSourceSpec) -> Result<(), QuantumSpecError> {
        source.validate()?;
        if self.sources.contains_key(&source.id) {
            return Err(QuantumSpecError::DuplicateSourceId {
                source_id: source.id,
            });
        }
        self.sources.insert(source.id.clone(), source);
        Ok(())
    }

    pub fn select_active_source(&mut self, source_id: &str) -> Result<(), QuantumSpecError> {
        let source =
            self.sources
                .get(source_id)
                .ok_or_else(|| QuantumSpecError::ClockSourceNotFound {
                    source_id: source_id.to_string(),
                })?;
        self.allowed_rates_hz = source.allowed_rates_hz.clone();
        self.active_source_id = source_id.to_string();
        Ok(())
    }

    pub fn upsert_node(&mut self, req: NodeQuantumRequest) -> Result<(), QuantumSpecError> {
        req.validate(&self.allowed_rates_hz, self.require_power_of_two)?;
        if let Some(source_id) = &req.force_clock_source_id
            && !self.sources.contains_key(source_id)
        {
            return Err(QuantumSpecError::ClockSourceNotFound {
                source_id: source_id.clone(),
            });
        }
        self.nodes.insert(req.node_id.clone(), req);
        Ok(())
    }

    pub fn add_node(&mut self, req: NodeQuantumRequest) -> Result<(), QuantumSpecError> {
        if self.nodes.contains_key(&req.node_id) {
            return Err(QuantumSpecError::DuplicateNodeId {
                node_id: req.node_id,
            });
        }
        self.upsert_node(req)
    }

    pub fn remove_node(&mut self, node_id: &str) -> Result<NodeQuantumRequest, QuantumSpecError> {
        self.nodes
            .remove(node_id)
            .ok_or_else(|| QuantumSpecError::UnknownNodeId {
                node_id: node_id.to_string(),
            })
    }

    pub fn set_global_force_policy(
        &mut self,
        policy: ForceClockPolicy,
    ) -> Result<(), QuantumSpecError> {
        let bounds = self.effective_bounds()?;
        validate_force_policy(policy, &self.allowed_rates_hz, &bounds)?;
        self.global_force_policy = policy;
        Ok(())
    }

    pub fn clear_global_force_policy(&mut self) {
        self.global_force_policy = ForceClockPolicy::FollowGraph;
    }

    pub fn effective_bounds(&self) -> Result<QuantumBounds, QuantumSpecError> {
        let source = self.resolve_active_source()?;
        let global_bounds = QuantumBounds::new(
            self.global_min_quantum,
            self.global_max_quantum,
            source
                .bounds
                .default_quantum
                .clamp(self.global_min_quantum, self.global_max_quantum),
            self.require_power_of_two,
        )?;
        global_bounds
            .intersect(&source.bounds)
            .ok_or(QuantumSpecError::InvalidQuantumBounds {
                min_quantum: self.global_min_quantum.max(source.bounds.min_quantum),
                max_quantum: self.global_max_quantum.min(source.bounds.max_quantum),
            })
    }

    pub fn validate_all(&self) -> Result<(), QuantumSpecError> {
        let _bounds = self.effective_bounds()?;
        let _source = self.resolve_active_source()?;
        for node in self.nodes.values() {
            node.validate(&self.allowed_rates_hz, self.require_power_of_two)?;
        }
        Ok(())
    }

    pub fn negotiate(&self) -> Result<NegotiatedQuantumPlan, QuantumSpecError> {
        if self.nodes.is_empty() {
            return Err(QuantumSpecError::GraphEmpty);
        }
        let source = self.resolve_forced_or_active_source()?;
        let bounds = self.bounds_for_source(source)?;
        let (sample_rate_hz, quantum, winning_node_id, reason) =
            self.choose_rate_and_quantum(source, &bounds)?;

        let period_ms = compute_period_ms(quantum, sample_rate_hz)?;
        let round_trip_estimate_ms = compute_round_trip_estimate_ms(quantum, sample_rate_hz)?;

        let mut node_clamped_flags = BTreeMap::new();
        for (node_id, req) in &self.nodes {
            let clamped = quantum < req.min_quantum || quantum > req.max_quantum;
            node_clamped_flags.insert(node_id.clone(), clamped);
            if let Some(budget_ms) = req.latency_budget_ms
                && period_ms > budget_ms
                && req.locked
            {
                return Err(QuantumSpecError::LatencyBudgetExceeded {
                    actual_ms: period_ms,
                    budget_ms,
                });
            }
        }

        let mut metadata_properties = BTreeMap::new();
        metadata_properties.insert("clock.rate".to_string(), sample_rate_hz.to_string());
        metadata_properties.insert("clock.quantum".to_string(), quantum.to_string());
        metadata_properties.insert(
            "clock.min-quantum".to_string(),
            bounds.min_quantum.to_string(),
        );
        metadata_properties.insert(
            "clock.max-quantum".to_string(),
            bounds.max_quantum.to_string(),
        );
        metadata_properties.insert("clock.source".to_string(), source.id.clone());

        match self.global_force_policy {
            ForceClockPolicy::FollowGraph => {
                metadata_properties.insert("clock.force-rate".to_string(), "0".to_string());
                metadata_properties.insert("clock.force-quantum".to_string(), "0".to_string());
            }
            ForceClockPolicy::ForceRate { rate_hz } => {
                metadata_properties.insert("clock.force-rate".to_string(), rate_hz.to_string());
                metadata_properties.insert("clock.force-quantum".to_string(), "0".to_string());
            }
            ForceClockPolicy::ForceQuantum { quantum: forced_q } => {
                metadata_properties.insert("clock.force-rate".to_string(), "0".to_string());
                metadata_properties.insert("clock.force-quantum".to_string(), forced_q.to_string());
            }
            ForceClockPolicy::ForceRateAndQuantum {
                rate_hz,
                quantum: forced_q,
            } => {
                metadata_properties.insert("clock.force-rate".to_string(), rate_hz.to_string());
                metadata_properties.insert("clock.force-quantum".to_string(), forced_q.to_string());
            }
        }

        Ok(NegotiatedQuantumPlan {
            clock_source_id: source.id.clone(),
            clock_source_kind: source.kind,
            sample_rate_hz,
            quantum,
            min_quantum: bounds.min_quantum,
            max_quantum: bounds.max_quantum,
            period_ms,
            round_trip_estimate_ms,
            winning_node_id,
            reason,
            node_clamped_flags,
            metadata_properties,
        })
    }

    pub fn plan_dynamic_switch(
        &self,
        target_quantum: u32,
        target_rate_hz: Option<u32>,
    ) -> Result<NegotiatedQuantumPlan, QuantumSpecError> {
        let source = self.resolve_forced_or_active_source()?;
        if !source.supports_dynamic_switch {
            return Err(QuantumSpecError::DynamicSwitchUnsupported {
                source_id: source.id.clone(),
            });
        }
        let bounds = self.bounds_for_source(source)?;
        if !bounds.contains(target_quantum) {
            return Err(QuantumSpecError::ForcedQuantumOutOfBounds {
                forced_quantum: target_quantum,
                min_quantum: bounds.min_quantum,
                max_quantum: bounds.max_quantum,
            });
        }
        let rate_hz = match target_rate_hz {
            Some(rate) => {
                validate_sample_rate(rate)?;
                if !source.allowed_rates_hz.contains(&rate) {
                    return Err(QuantumSpecError::UnsupportedSampleRate { rate_hz: rate });
                }
                rate
            }
            None => source.default_rate_hz,
        };
        let mut cloned = self.clone();
        cloned.global_force_policy = ForceClockPolicy::ForceRateAndQuantum {
            rate_hz,
            quantum: target_quantum,
        };
        cloned.negotiate()
    }

    fn resolve_active_source(&self) -> Result<&ClockSourceSpec, QuantumSpecError> {
        self.sources.get(&self.active_source_id).ok_or_else(|| {
            QuantumSpecError::ClockSourceNotFound {
                source_id: self.active_source_id.clone(),
            }
        })
    }

    fn resolve_forced_or_active_source(&self) -> Result<&ClockSourceSpec, QuantumSpecError> {
        let mut forced_winner: Option<(&NodeQuantumRequest, &ClockSourceSpec)> = None;
        for req in self.nodes.values() {
            if let Some(source_id) = &req.force_clock_source_id {
                let source = self.sources.get(source_id).ok_or_else(|| {
                    QuantumSpecError::ClockSourceNotFound {
                        source_id: source_id.clone(),
                    }
                })?;
                match forced_winner {
                    None => forced_winner = Some((req, source)),
                    Some((prev_req, prev_source)) => {
                        if req.priority > prev_req.priority {
                            forced_winner = Some((req, source));
                        } else if req.priority == prev_req.priority && source.id != prev_source.id {
                            return Err(QuantumSpecError::ForcedPolicyConflict {
                                detail: format!(
                                    "节点 {} 与 {} 对强制时钟源存在同优先级冲突",
                                    prev_req.node_id, req.node_id
                                ),
                            });
                        }
                    }
                }
            }
        }
        if let Some((_req, source)) = forced_winner {
            return Ok(source);
        }
        self.resolve_active_source()
    }

    fn bounds_for_source(
        &self,
        source: &ClockSourceSpec,
    ) -> Result<QuantumBounds, QuantumSpecError> {
        let global_bounds = QuantumBounds::new(
            self.global_min_quantum,
            self.global_max_quantum,
            source
                .bounds
                .default_quantum
                .clamp(self.global_min_quantum, self.global_max_quantum),
            self.require_power_of_two,
        )?;
        global_bounds
            .intersect(&source.bounds)
            .ok_or(QuantumSpecError::InvalidQuantumBounds {
                min_quantum: self.global_min_quantum.max(source.bounds.min_quantum),
                max_quantum: self.global_max_quantum.min(source.bounds.max_quantum),
            })
    }

    fn choose_rate_and_quantum(
        &self,
        source: &ClockSourceSpec,
        bounds: &QuantumBounds,
    ) -> Result<(u32, u32, Option<String>, NegotiationReason), QuantumSpecError> {
        match self.global_force_policy {
            ForceClockPolicy::ForceRateAndQuantum { rate_hz, quantum } => {
                if !source.allowed_rates_hz.contains(&rate_hz) {
                    return Err(QuantumSpecError::UnsupportedSampleRate { rate_hz });
                }
                if !bounds.contains(quantum) {
                    return Err(QuantumSpecError::ForcedQuantumOutOfBounds {
                        forced_quantum: quantum,
                        min_quantum: bounds.min_quantum,
                        max_quantum: bounds.max_quantum,
                    });
                }
                return Ok((
                    rate_hz,
                    quantum,
                    None,
                    NegotiationReason::ForcedClockOverride,
                ));
            }
            ForceClockPolicy::ForceQuantum { quantum } => {
                if !bounds.contains(quantum) {
                    return Err(QuantumSpecError::ForcedQuantumOutOfBounds {
                        forced_quantum: quantum,
                        min_quantum: bounds.min_quantum,
                        max_quantum: bounds.max_quantum,
                    });
                }
                return Ok((
                    source.default_rate_hz,
                    quantum,
                    None,
                    NegotiationReason::ForcedClockOverride,
                ));
            }
            ForceClockPolicy::ForceRate { rate_hz } => {
                if !source.allowed_rates_hz.contains(&rate_hz) {
                    return Err(QuantumSpecError::UnsupportedSampleRate { rate_hz });
                }
                let (quantum, winner, reason) = self.choose_node_quantum(source, bounds)?;
                return Ok((rate_hz, quantum, winner, reason));
            }
            ForceClockPolicy::FollowGraph => {}
        }

        let mut locked_winner: Option<&NodeQuantumRequest> = None;
        for req in self.nodes.values() {
            if req.locked {
                match locked_winner {
                    None => locked_winner = Some(req),
                    Some(prev) => {
                        if req.priority > prev.priority {
                            locked_winner = Some(req);
                        } else if req.priority == prev.priority
                            && req.preferred_quantum != prev.preferred_quantum
                        {
                            return Err(QuantumSpecError::ForcedPolicyConflict {
                                detail: format!(
                                    "锁定节点 {} 与 {} 对量子大小存在同优先级冲突",
                                    prev.node_id, req.node_id
                                ),
                            });
                        }
                    }
                }
            }
        }
        if let Some(req) = locked_winner {
            let clamped = bounds.clamp(req.preferred_quantum);
            let reason = if clamped == req.preferred_quantum {
                NegotiationReason::LockedNodeRequest
            } else {
                NegotiationReason::ClampedToBounds
            };
            return Ok((
                req.preferred_rate_hz,
                clamped,
                Some(req.node_id.clone()),
                reason,
            ));
        }

        let (quantum, winner, reason) = self.choose_node_quantum(source, bounds)?;
        let rate_hz = match &winner {
            Some(node_id) => self
                .nodes
                .get(node_id)
                .map(|r| r.preferred_rate_hz)
                .unwrap_or(source.default_rate_hz),
            None => source.default_rate_hz,
        };
        Ok((rate_hz, quantum, winner, reason))
    }

    fn choose_node_quantum(
        &self,
        source: &ClockSourceSpec,
        bounds: &QuantumBounds,
    ) -> Result<(u32, Option<String>, NegotiationReason), QuantumSpecError> {
        let mut best: Option<(&NodeQuantumRequest, u32, bool)> = None;
        for req in self.nodes.values() {
            let candidate = match req.force_policy {
                ForceClockPolicy::ForceQuantum { quantum }
                | ForceClockPolicy::ForceRateAndQuantum { quantum, .. } => quantum,
                ForceClockPolicy::FollowGraph | ForceClockPolicy::ForceRate { .. } => {
                    req.preferred_quantum
                }
            };
            let clamped = bounds.clamp(candidate);
            let was_clamped = clamped != candidate;
            match best {
                None => best = Some((req, clamped, was_clamped)),
                Some((prev_req, prev_q, _)) => {
                    if clamped < prev_q || (clamped == prev_q && req.priority > prev_req.priority) {
                        best = Some((req, clamped, was_clamped));
                    }
                }
            }
        }
        match best {
            Some((req, q, was_clamped)) => {
                let reason = if was_clamped {
                    NegotiationReason::ClampedToBounds
                } else {
                    NegotiationReason::GraphMinimumDriver
                };
                Ok((q, Some(req.node_id.clone()), reason))
            }
            None => Ok((
                bounds.clamp(source.bounds.default_quantum),
                None,
                NegotiationReason::DriverDefault,
            )),
        }
    }
}

pub fn is_power_of_two_positive(value: u32) -> bool {
    value > 0 && value.is_power_of_two()
}

pub fn compute_period_ms(quantum: u32, sample_rate_hz: u32) -> Result<f64, QuantumSpecError> {
    validate_sample_rate(sample_rate_hz)?;
    if quantum < MIN_QUANTUM_LIMIT || quantum > MAX_QUANTUM_LIMIT {
        return Err(QuantumSpecError::InvalidQuantumValue { quantum });
    }
    Ok((f64::from(quantum) / f64::from(sample_rate_hz)) * 1_000.0)
}

pub fn compute_round_trip_estimate_ms(
    quantum: u32,
    sample_rate_hz: u32,
) -> Result<f64, QuantumSpecError> {
    let period = compute_period_ms(quantum, sample_rate_hz)?;
    Ok(period * 2.0)
}

pub fn nearest_power_of_two_within(value: u32, min_q: u32, max_q: u32) -> Option<u32> {
    if min_q > max_q || min_q == 0 {
        return None;
    }
    let mut best: Option<(u32, u32)> = None;
    let mut current = 1_u32;
    loop {
        if current >= min_q && current <= max_q {
            let diff = current.abs_diff(value);
            match best {
                None => best = Some((current, diff)),
                Some((_, best_diff)) if diff < best_diff => best = Some((current, diff)),
                _ => {}
            }
        }
        if current > max_q / 2 {
            break;
        }
        current *= 2;
    }
    best.map(|(q, _)| q)
}

pub fn standard_allowed_rates_hz() -> BTreeSet<u32> {
    let mut set = BTreeSet::new();
    for rate in [44_100, 48_000, 88_200, 96_000, 176_400, 192_000] {
        set.insert(rate);
    }
    set
}

fn validate_sample_rate(rate_hz: u32) -> Result<(), QuantumSpecError> {
    if !(MIN_SUPPORTED_RATE_HZ..=MAX_SUPPORTED_RATE_HZ).contains(&rate_hz) {
        return Err(QuantumSpecError::InvalidSampleRate { rate_hz });
    }
    Ok(())
}

fn validate_power_of_two(quantum: u32) -> Result<(), QuantumSpecError> {
    if !is_power_of_two_positive(quantum) {
        return Err(QuantumSpecError::NonPowerOfTwoQuantum { quantum });
    }
    Ok(())
}

fn validate_force_policy(
    policy: ForceClockPolicy,
    allowed_rates_hz: &BTreeSet<u32>,
    bounds: &QuantumBounds,
) -> Result<(), QuantumSpecError> {
    match policy {
        ForceClockPolicy::FollowGraph => Ok(()),
        ForceClockPolicy::ForceRate { rate_hz } => {
            validate_sample_rate(rate_hz)?;
            if !allowed_rates_hz.contains(&rate_hz) {
                return Err(QuantumSpecError::UnsupportedSampleRate { rate_hz });
            }
            Ok(())
        }
        ForceClockPolicy::ForceQuantum { quantum } => {
            if !bounds.contains(quantum) {
                return Err(QuantumSpecError::ForcedQuantumOutOfBounds {
                    forced_quantum: quantum,
                    min_quantum: bounds.min_quantum,
                    max_quantum: bounds.max_quantum,
                });
            }
            Ok(())
        }
        ForceClockPolicy::ForceRateAndQuantum { rate_hz, quantum } => {
            validate_sample_rate(rate_hz)?;
            if !allowed_rates_hz.contains(&rate_hz) {
                return Err(QuantumSpecError::UnsupportedSampleRate { rate_hz });
            }
            if !bounds.contains(quantum) {
                return Err(QuantumSpecError::ForcedQuantumOutOfBounds {
                    forced_quantum: quantum,
                    min_quantum: bounds.min_quantum,
                    max_quantum: bounds.max_quantum,
                });
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests;
