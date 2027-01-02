use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MAX_QUANTUM_LIMIT: u32 = 16384;
const MIN_QUANTUM_LIMIT: u32 = 16;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum PipewireMetadataKey {
    ClockForceQuantum,
    ClockForceRate,
    ClockAllowedRates,
    ClockMinQuantum,
    ClockMaxQuantum,
}

impl PipewireMetadataKey {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ClockForceQuantum => "clock.force-quantum",
            Self::ClockForceRate => "clock.force-rate",
            Self::ClockAllowedRates => "clock.allowed-rates",
            Self::ClockMinQuantum => "clock.min-quantum",
            Self::ClockMaxQuantum => "clock.max-quantum",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum GraphNodeRole {
    AudioDriver,
    DspFilter,
    ClientSink,
    ClientSource,
    Bridge,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum NegotiationPhase {
    Idle,
    MetadataStaged,
    AwaitingNodeAck,
    Committed,
    RollingBack,
    RolledBack,
    TimedOut,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PipewireForceError {
    InvalidConstraints {
        reason: String,
    },
    InvalidInitialClock {
        quantum: u32,
        rate: u32,
    },
    InvalidTimeout {
        timeout_ticks: u64,
    },
    DuplicateNodeId {
        node_id: u64,
    },
    NodeNotFound {
        node_id: u64,
    },
    EmptyNodeName {
        node_id: u64,
    },
    UnsupportedQuantum {
        requested: u32,
        min_allowed: u32,
        max_allowed: u32,
    },
    UnsupportedRate {
        requested: u32,
    },
    NodeIncompatibleRate {
        node_id: u64,
        rate: u32,
    },
    NodeIncompatibleQuantum {
        node_id: u64,
        quantum: u32,
        node_min: u32,
        node_max: u32,
    },
    NodeDynamicSwitchDisabled {
        node_id: u64,
    },
    TransitionAlreadyActive {
        plan_id: u64,
    },
    NoActiveTransition,
    UnrecognizedNodeAck {
        node_id: u64,
    },
    MismatchedAckClock {
        node_id: u64,
        planned_quantum: u32,
        actual_quantum: u32,
        planned_rate: u32,
        actual_rate: u32,
    },
    NonMonotonicTick {
        current_tick: u64,
        provided_tick: u64,
    },
}

impl fmt::Display for PipewireForceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConstraints { reason } => {
                write!(f, "时钟约束配置无效：{}", reason)
            }
            Self::InvalidInitialClock { quantum, rate } => {
                write!(f, "初始时钟参数无效：量子={}，采样率={}", quantum, rate)
            }
            Self::InvalidTimeout { timeout_ticks } => {
                write!(f, "超时周期配置无效：{}", timeout_ticks)
            }
            Self::DuplicateNodeId { node_id } => {
                write!(f, "音频图节点标识重复：{}", node_id)
            }
            Self::NodeNotFound { node_id } => {
                write!(f, "未找到指定音频图节点：{}", node_id)
            }
            Self::EmptyNodeName { node_id } => {
                write!(f, "节点名称不能为空：{}", node_id)
            }
            Self::UnsupportedQuantum {
                requested,
                min_allowed,
                max_allowed,
            } => {
                write!(
                    f,
                    "请求量子值不受支持：{}（允许范围 {}..={}）",
                    requested, min_allowed, max_allowed
                )
            }
            Self::UnsupportedRate { requested } => {
                write!(f, "请求采样率不在允许列表中：{}", requested)
            }
            Self::NodeIncompatibleRate { node_id, rate } => {
                write!(f, "节点 {} 不支持目标采样率 {}", node_id, rate)
            }
            Self::NodeIncompatibleQuantum {
                node_id,
                quantum,
                node_min,
                node_max,
            } => {
                write!(
                    f,
                    "节点 {} 不兼容目标量子值 {}（节点范围 {}..={}）",
                    node_id, quantum, node_min, node_max
                )
            }
            Self::NodeDynamicSwitchDisabled { node_id } => {
                write!(f, "节点 {} 禁止动态重协商切换", node_id)
            }
            Self::TransitionAlreadyActive { plan_id } => {
                write!(f, "已有进行中的切换事务：{}", plan_id)
            }
            Self::NoActiveTransition => {
                write!(f, "当前没有进行中的切换事务")
            }
            Self::UnrecognizedNodeAck { node_id } => {
                write!(f, "收到非预期的节点确认：{}", node_id)
            }
            Self::MismatchedAckClock {
                node_id,
                planned_quantum,
                actual_quantum,
                planned_rate,
                actual_rate,
            } => {
                write!(
                    f,
                    "节点 {} 确认的时钟参数不匹配：期望 {}/{}，实际 {}/{}",
                    node_id, planned_quantum, planned_rate, actual_quantum, actual_rate
                )
            }
            Self::NonMonotonicTick {
                current_tick,
                provided_tick,
            } => {
                write!(
                    f,
                    "时钟节拍必须单调递增：当前 {}，收到 {}",
                    current_tick, provided_tick
                )
            }
        }
    }
}

impl std::error::Error for PipewireForceError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClockConstraints {
    pub min_quantum: u32,
    pub max_quantum: u32,
    pub default_quantum: u32,
    pub allowed_rates: BTreeSet<u32>,
    pub default_rate: u32,
}

impl ClockConstraints {
    pub fn validate(&self) -> Result<(), PipewireForceError> {
        if self.min_quantum < MIN_QUANTUM_LIMIT || self.max_quantum > MAX_QUANTUM_LIMIT {
            return Err(PipewireForceError::InvalidConstraints {
                reason: String::from("量子范围超出全局硬件界限"),
            });
        }
        if self.min_quantum > self.max_quantum {
            return Err(PipewireForceError::InvalidConstraints {
                reason: String::from("最小量子值大于最大量子值"),
            });
        }
        if !is_power_of_two_quantum(self.min_quantum)
            || !is_power_of_two_quantum(self.max_quantum)
            || !is_power_of_two_quantum(self.default_quantum)
        {
            return Err(PipewireForceError::InvalidConstraints {
                reason: String::from("量子边界及默认值必须为二的幂"),
            });
        }
        if self.default_quantum < self.min_quantum || self.default_quantum > self.max_quantum {
            return Err(PipewireForceError::InvalidConstraints {
                reason: String::from("默认量子值超出允许范围"),
            });
        }
        if self.allowed_rates.is_empty() {
            return Err(PipewireForceError::InvalidConstraints {
                reason: String::from("允许的采样率集合不能为空"),
            });
        }
        if self.allowed_rates.contains(&0) {
            return Err(PipewireForceError::InvalidConstraints {
                reason: String::from("允许的采样率不能包含零"),
            });
        }
        if !self.allowed_rates.contains(&self.default_rate) {
            return Err(PipewireForceError::InvalidConstraints {
                reason: String::from("默认采样率必须在允许列表中"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ForceClockTarget {
    pub force_quantum: u32,
    pub force_rate: u32,
    pub allow_rate_clamping: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GraphNodeCapability {
    pub node_id: u64,
    pub name: String,
    pub role: GraphNodeRole,
    pub min_quantum: u32,
    pub max_quantum: u32,
    pub supported_rates: BTreeSet<u32>,
    pub supports_dynamic_renegotiation: bool,
    pub current_quantum: u32,
    pub current_rate: u32,
    pub last_ack_tick: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MetadataUpdateRecord {
    pub sequence: u64,
    pub key: PipewireMetadataKey,
    pub previous_value: u32,
    pub next_value: u32,
    pub applied_tick: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransitionPlan {
    pub plan_id: u64,
    pub previous_quantum: u32,
    pub previous_rate: u32,
    pub target_quantum: u32,
    pub target_rate: u32,
    pub pending_nodes: BTreeSet<u64>,
    pub acked_nodes: BTreeSet<u64>,
    pub failed_nodes: BTreeMap<u64, String>,
    pub phase: NegotiationPhase,
    pub started_tick: u64,
    pub timeout_ticks: u64,
    pub clamped_from_quantum: Option<u32>,
    pub estimated_latency_us: u64,
    pub metadata_updates: Vec<MetadataUpdateRecord>,
    pub fingerprint_hex: String,
}

#[derive(Clone, Debug)]
pub struct PipewireQuantumForceCoordinator {
    constraints: ClockConstraints,
    nodes: BTreeMap<u64, GraphNodeCapability>,
    metadata: BTreeMap<PipewireMetadataKey, u32>,
    effective_quantum: u32,
    effective_rate: u32,
    timeout_ticks: u64,
    last_tick: u64,
    next_plan_id: u64,
    next_metadata_seq: u64,
    active_plan: Option<TransitionPlan>,
    history: Vec<TransitionPlan>,
}

impl PipewireQuantumForceCoordinator {
    pub fn new(
        constraints: ClockConstraints,
        initial_quantum: u32,
        initial_rate: u32,
        timeout_ticks: u64,
    ) -> Result<Self, PipewireForceError> {
        constraints.validate()?;
        if timeout_ticks == 0 {
            return Err(PipewireForceError::InvalidTimeout { timeout_ticks });
        }
        if !is_power_of_two_quantum(initial_quantum)
            || initial_quantum < constraints.min_quantum
            || initial_quantum > constraints.max_quantum
            || !constraints.allowed_rates.contains(&initial_rate)
        {
            return Err(PipewireForceError::InvalidInitialClock {
                quantum: initial_quantum,
                rate: initial_rate,
            });
        }
        let mut metadata = BTreeMap::new();
        metadata.insert(PipewireMetadataKey::ClockForceQuantum, 0);
        metadata.insert(PipewireMetadataKey::ClockForceRate, 0);
        metadata.insert(
            PipewireMetadataKey::ClockMinQuantum,
            constraints.min_quantum,
        );
        metadata.insert(
            PipewireMetadataKey::ClockMaxQuantum,
            constraints.max_quantum,
        );
        metadata.insert(
            PipewireMetadataKey::ClockAllowedRates,
            constraints.allowed_rates.len() as u32,
        );

        Ok(Self {
            constraints,
            nodes: BTreeMap::new(),
            metadata,
            effective_quantum: initial_quantum,
            effective_rate: initial_rate,
            timeout_ticks,
            last_tick: 0,
            next_plan_id: 1,
            next_metadata_seq: 1,
            active_plan: None,
            history: Vec::new(),
        })
    }

    pub fn register_node(&mut self, node: GraphNodeCapability) -> Result<(), PipewireForceError> {
        if node.name.trim().is_empty() {
            return Err(PipewireForceError::EmptyNodeName {
                node_id: node.node_id,
            });
        }
        if self.nodes.contains_key(&node.node_id) {
            return Err(PipewireForceError::DuplicateNodeId {
                node_id: node.node_id,
            });
        }
        if node.min_quantum > node.max_quantum || !is_power_of_two_quantum(node.min_quantum) {
            return Err(PipewireForceError::InvalidConstraints {
                reason: String::from("节点量子范围非法"),
            });
        }
        if node.supported_rates.is_empty() || node.supported_rates.contains(&0) {
            return Err(PipewireForceError::InvalidConstraints {
                reason: String::from("节点支持采样率集合非法"),
            });
        }
        self.nodes.insert(node.node_id, node);
        Ok(())
    }

    pub fn unregister_node(
        &mut self,
        node_id: u64,
    ) -> Result<GraphNodeCapability, PipewireForceError> {
        match self.nodes.remove(&node_id) {
            Some(node) => Ok(node),
            None => Err(PipewireForceError::NodeNotFound { node_id }),
        }
    }

    pub fn stage_force_switch(
        &mut self,
        target: ForceClockTarget,
        now_tick: u64,
    ) -> Result<TransitionPlan, PipewireForceError> {
        self.advance_tick(now_tick)?;
        if let Some(active) = &self.active_plan {
            return Err(PipewireForceError::TransitionAlreadyActive {
                plan_id: active.plan_id,
            });
        }

        let (resolved_quantum, clamped_from_quantum) = self.resolve_target_quantum(target)?;
        let resolved_rate = self.resolve_target_rate(target)?;

        for node in self.nodes.values() {
            if !node.supports_dynamic_renegotiation
                && (node.current_quantum != resolved_quantum || node.current_rate != resolved_rate)
            {
                return Err(PipewireForceError::NodeDynamicSwitchDisabled {
                    node_id: node.node_id,
                });
            }
            if !node.supported_rates.contains(&resolved_rate) {
                return Err(PipewireForceError::NodeIncompatibleRate {
                    node_id: node.node_id,
                    rate: resolved_rate,
                });
            }
            if resolved_quantum < node.min_quantum || resolved_quantum > node.max_quantum {
                return Err(PipewireForceError::NodeIncompatibleQuantum {
                    node_id: node.node_id,
                    quantum: resolved_quantum,
                    node_min: node.min_quantum,
                    node_max: node.max_quantum,
                });
            }
        }

        let mut updates = Vec::new();
        let prev_force_q = self.get_metadata_value(PipewireMetadataKey::ClockForceQuantum);
        let prev_force_r = self.get_metadata_value(PipewireMetadataKey::ClockForceRate);

        if prev_force_q != target.force_quantum {
            updates.push(self.apply_metadata(
                PipewireMetadataKey::ClockForceQuantum,
                target.force_quantum,
                now_tick,
            ));
        }
        if prev_force_r != target.force_rate {
            updates.push(self.apply_metadata(
                PipewireMetadataKey::ClockForceRate,
                target.force_rate,
                now_tick,
            ));
        }

        let mut pending_nodes = BTreeSet::new();
        let mut acked_nodes = BTreeSet::new();
        for node in self.nodes.values() {
            if node.current_quantum == resolved_quantum && node.current_rate == resolved_rate {
                acked_nodes.insert(node.node_id);
            } else {
                pending_nodes.insert(node.node_id);
            }
        }

        let plan_id = self.next_plan_id;
        self.next_plan_id += 1;

        let phase = if pending_nodes.is_empty() {
            NegotiationPhase::Committed
        } else {
            NegotiationPhase::AwaitingNodeAck
        };

        let fingerprint_hex = format!("{:016x}", self.compute_state_fingerprint());
        let mut plan = TransitionPlan {
            plan_id,
            previous_quantum: self.effective_quantum,
            previous_rate: self.effective_rate,
            target_quantum: resolved_quantum,
            target_rate: resolved_rate,
            pending_nodes,
            acked_nodes,
            failed_nodes: BTreeMap::new(),
            phase,
            started_tick: now_tick,
            timeout_ticks: self.timeout_ticks,
            clamped_from_quantum,
            estimated_latency_us: estimate_latency_us(resolved_quantum, resolved_rate),
            metadata_updates: updates,
            fingerprint_hex,
        };

        if phase == NegotiationPhase::Committed {
            self.effective_quantum = resolved_quantum;
            self.effective_rate = resolved_rate;
            plan.fingerprint_hex = format!("{:016x}", self.compute_state_fingerprint());
            self.history.push(plan.clone());
        } else {
            self.active_plan = Some(plan.clone());
        }

        Ok(plan)
    }

    pub fn acknowledge_node(
        &mut self,
        node_id: u64,
        ack_quantum: u32,
        ack_rate: u32,
        now_tick: u64,
    ) -> Result<NegotiationPhase, PipewireForceError> {
        self.advance_tick(now_tick)?;
        let (target_quantum, target_rate) = match &self.active_plan {
            Some(plan) => {
                if !plan.pending_nodes.contains(&node_id) {
                    return Err(PipewireForceError::UnrecognizedNodeAck { node_id });
                }
                (plan.target_quantum, plan.target_rate)
            }
            None => return Err(PipewireForceError::NoActiveTransition),
        };

        if ack_quantum != target_quantum || ack_rate != target_rate {
            return Err(PipewireForceError::MismatchedAckClock {
                node_id,
                planned_quantum: target_quantum,
                actual_quantum: ack_quantum,
                planned_rate: target_rate,
                actual_rate: ack_rate,
            });
        }

        if let Some(node) = self.nodes.get_mut(&node_id) {
            node.current_quantum = ack_quantum;
            node.current_rate = ack_rate;
            node.last_ack_tick = now_tick;
        }

        let mut committed_plan: Option<TransitionPlan> = None;
        let phase = match &mut self.active_plan {
            Some(plan) => {
                plan.pending_nodes.remove(&node_id);
                plan.acked_nodes.insert(node_id);
                if plan.pending_nodes.is_empty() {
                    plan.phase = NegotiationPhase::Committed;
                    committed_plan = Some(plan.clone());
                }
                plan.phase
            }
            None => return Err(PipewireForceError::NoActiveTransition),
        };

        if let Some(mut finished) = committed_plan {
            self.active_plan = None;
            self.effective_quantum = finished.target_quantum;
            self.effective_rate = finished.target_rate;
            finished.fingerprint_hex = format!("{:016x}", self.compute_state_fingerprint());
            self.history.push(finished);
        }

        Ok(phase)
    }

    pub fn report_node_rejection(
        &mut self,
        node_id: u64,
        reason: String,
        now_tick: u64,
    ) -> Result<NegotiationPhase, PipewireForceError> {
        self.advance_tick(now_tick)?;
        let Some(plan) = &mut self.active_plan else {
            return Err(PipewireForceError::NoActiveTransition);
        };
        if !plan.pending_nodes.contains(&node_id) {
            return Err(PipewireForceError::UnrecognizedNodeAck { node_id });
        }
        plan.pending_nodes.remove(&node_id);
        plan.failed_nodes.insert(node_id, reason);
        plan.phase = NegotiationPhase::RollingBack;
        Ok(plan.phase)
    }

    pub fn poll_timeout(&mut self, now_tick: u64) -> Result<NegotiationPhase, PipewireForceError> {
        self.advance_tick(now_tick)?;
        let Some(plan) = &mut self.active_plan else {
            return Err(PipewireForceError::NoActiveTransition);
        };
        if plan.phase == NegotiationPhase::AwaitingNodeAck
            && now_tick.saturating_sub(plan.started_tick) >= plan.timeout_ticks
        {
            plan.phase = NegotiationPhase::TimedOut;
        }
        Ok(plan.phase)
    }

    pub fn rollback_active(&mut self, now_tick: u64) -> Result<TransitionPlan, PipewireForceError> {
        self.advance_tick(now_tick)?;
        let Some(mut plan) = self.active_plan.take() else {
            return Err(PipewireForceError::NoActiveTransition);
        };

        let prev_quantum = plan.previous_quantum;
        let prev_rate = plan.previous_rate;

        for update in plan.metadata_updates.iter().rev() {
            let current = self.get_metadata_value(update.key);
            if current != update.previous_value {
                self.metadata.insert(update.key, update.previous_value);
                self.next_metadata_seq += 1;
            }
        }

        for node in self.nodes.values_mut() {
            node.current_quantum = prev_quantum;
            node.current_rate = prev_rate;
            node.last_ack_tick = now_tick;
        }

        self.effective_quantum = prev_quantum;
        self.effective_rate = prev_rate;
        plan.phase = NegotiationPhase::RolledBack;
        plan.fingerprint_hex = format!("{:016x}", self.compute_state_fingerprint());
        self.history.push(plan.clone());
        Ok(plan)
    }

    pub fn effective_quantum(&self) -> u32 {
        self.effective_quantum
    }

    pub fn effective_rate(&self) -> u32 {
        self.effective_rate
    }

    pub fn effective_latency_us(&self) -> u64 {
        estimate_latency_us(self.effective_quantum, self.effective_rate)
    }

    pub fn active_plan(&self) -> Option<&TransitionPlan> {
        self.active_plan.as_ref()
    }

    pub fn history(&self) -> &[TransitionPlan] {
        &self.history
    }

    pub fn metadata_snapshot(&self) -> &BTreeMap<PipewireMetadataKey, u32> {
        &self.metadata
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn get_node(&self, node_id: u64) -> Option<&GraphNodeCapability> {
        self.nodes.get(&node_id)
    }

    pub fn compute_state_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_feed_u32(hash, self.effective_quantum);
        hash = fnv1a_feed_u32(hash, self.effective_rate);
        for (key, value) in &self.metadata {
            hash = fnv1a_feed_bytes(hash, key.as_str().as_bytes());
            hash = fnv1a_feed_u32(hash, *value);
        }
        for (id, node) in &self.nodes {
            hash = fnv1a_feed_u64(hash, *id);
            hash = fnv1a_feed_u32(hash, node.current_quantum);
            hash = fnv1a_feed_u32(hash, node.current_rate);
        }
        hash
    }

    fn advance_tick(&mut self, now_tick: u64) -> Result<(), PipewireForceError> {
        if now_tick < self.last_tick {
            return Err(PipewireForceError::NonMonotonicTick {
                current_tick: self.last_tick,
                provided_tick: now_tick,
            });
        }
        self.last_tick = now_tick;
        Ok(())
    }

    fn resolve_target_quantum(
        &self,
        target: ForceClockTarget,
    ) -> Result<(u32, Option<u32>), PipewireForceError> {
        if target.force_quantum == 0 {
            return Ok((self.constraints.default_quantum, None));
        }
        if !is_power_of_two_quantum(target.force_quantum) {
            return Err(PipewireForceError::UnsupportedQuantum {
                requested: target.force_quantum,
                min_allowed: self.constraints.min_quantum,
                max_allowed: self.constraints.max_quantum,
            });
        }
        if target.force_quantum < self.constraints.min_quantum {
            if target.allow_rate_clamping {
                return Ok((self.constraints.min_quantum, Some(target.force_quantum)));
            }
            return Err(PipewireForceError::UnsupportedQuantum {
                requested: target.force_quantum,
                min_allowed: self.constraints.min_quantum,
                max_allowed: self.constraints.max_quantum,
            });
        }
        if target.force_quantum > self.constraints.max_quantum {
            if target.allow_rate_clamping {
                return Ok((self.constraints.max_quantum, Some(target.force_quantum)));
            }
            return Err(PipewireForceError::UnsupportedQuantum {
                requested: target.force_quantum,
                min_allowed: self.constraints.min_quantum,
                max_allowed: self.constraints.max_quantum,
            });
        }
        Ok((target.force_quantum, None))
    }

    fn resolve_target_rate(&self, target: ForceClockTarget) -> Result<u32, PipewireForceError> {
        if target.force_rate == 0 {
            return Ok(self.constraints.default_rate);
        }
        if !self.constraints.allowed_rates.contains(&target.force_rate) {
            return Err(PipewireForceError::UnsupportedRate {
                requested: target.force_rate,
            });
        }
        Ok(target.force_rate)
    }

    fn get_metadata_value(&self, key: PipewireMetadataKey) -> u32 {
        match self.metadata.get(&key) {
            Some(v) => *v,
            None => 0,
        }
    }

    fn apply_metadata(
        &mut self,
        key: PipewireMetadataKey,
        next_value: u32,
        now_tick: u64,
    ) -> MetadataUpdateRecord {
        let previous_value = self.get_metadata_value(key);
        let sequence = self.next_metadata_seq;
        self.next_metadata_seq += 1;
        self.metadata.insert(key, next_value);
        MetadataUpdateRecord {
            sequence,
            key,
            previous_value,
            next_value,
            applied_tick: now_tick,
        }
    }
}

pub fn is_power_of_two_quantum(quantum: u32) -> bool {
    quantum >= MIN_QUANTUM_LIMIT && quantum <= MAX_QUANTUM_LIMIT && quantum.is_power_of_two()
}

pub fn estimate_latency_us(quantum: u32, rate: u32) -> u64 {
    if rate == 0 {
        return 0;
    }
    ((quantum as u64).saturating_mul(1_000_000)) / (rate as u64)
}

fn fnv1a_feed_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_feed_u32(hash: u64, value: u32) -> u64 {
    fnv1a_feed_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_feed_u64(hash: u64, value: u64) -> u64 {
    fnv1a_feed_bytes(hash, &value.to_le_bytes())
}

#[cfg(test)]
mod tests;
