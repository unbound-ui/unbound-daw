use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LatencyDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeRole {
    Driver,
    Follower,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpaLatencyParam {
    pub direction: LatencyDirection,
    pub min_quantum: f32,
    pub max_quantum: f32,
    pub min_rate: i32,
    pub max_rate: i32,
    pub min_ns: u64,
    pub max_ns: u64,
}

impl SpaLatencyParam {
    pub fn zero(direction: LatencyDirection) -> Self {
        Self {
            direction,
            min_quantum: 0.0,
            max_quantum: 0.0,
            min_rate: 0,
            max_rate: 0,
            min_ns: 0,
            max_ns: 0,
        }
    }

    pub fn validate(&self) -> Result<(), LatencySyncError> {
        if !self.min_quantum.is_finite()
            || !self.max_quantum.is_finite()
            || self.min_quantum < 0.0
            || self.max_quantum < 0.0
        {
            return Err(LatencySyncError::InvalidLatencyParam(
                "量子延迟值必须为非负有限浮点数".to_string(),
            ));
        }
        if self.min_quantum > self.max_quantum {
            return Err(LatencySyncError::InvalidLatencyParam(
                "最小量子延迟不能大于最大量子延迟".to_string(),
            ));
        }
        if self.min_rate < 0 || self.max_rate < 0 {
            return Err(LatencySyncError::InvalidLatencyParam(
                "采样率帧延迟值不能为负数".to_string(),
            ));
        }
        if self.min_rate > self.max_rate {
            return Err(LatencySyncError::InvalidLatencyParam(
                "最小采样帧延迟不能大于最大采样帧延迟".to_string(),
            ));
        }
        if self.min_ns > self.max_ns {
            return Err(LatencySyncError::InvalidLatencyParam(
                "最小纳秒延迟不能大于最大纳秒延迟".to_string(),
            ));
        }
        Ok(())
    }

    pub fn min_total_ns(&self, quantum: u32, sample_rate: u32) -> Result<u64, LatencySyncError> {
        total_ns(
            self.min_quantum,
            self.min_rate,
            self.min_ns,
            quantum,
            sample_rate,
        )
    }

    pub fn max_total_ns(&self, quantum: u32, sample_rate: u32) -> Result<u64, LatencySyncError> {
        total_ns(
            self.max_quantum,
            self.max_rate,
            self.max_ns,
            quantum,
            sample_rate,
        )
    }

    pub fn merge_union(&self, other: &Self) -> Result<Self, LatencySyncError> {
        if self.direction != other.direction {
            return Err(LatencySyncError::DirectionMismatch);
        }
        self.validate()?;
        other.validate()?;
        Ok(Self {
            direction: self.direction,
            min_quantum: self.min_quantum.min(other.min_quantum),
            max_quantum: self.max_quantum.max(other.max_quantum),
            min_rate: self.min_rate.min(other.min_rate),
            max_rate: self.max_rate.max(other.max_rate),
            min_ns: self.min_ns.min(other.min_ns),
            max_ns: self.max_ns.max(other.max_ns),
        })
    }

    pub fn add_offset(&self, offset: &Self) -> Result<Self, LatencySyncError> {
        if self.direction != offset.direction {
            return Err(LatencySyncError::DirectionMismatch);
        }
        self.validate()?;
        offset.validate()?;
        let min_rate = self.min_rate.checked_add(offset.min_rate).ok_or_else(|| {
            LatencySyncError::ArithmeticOverflow("采样帧下界相加溢出".to_string())
        })?;
        let max_rate = self.max_rate.checked_add(offset.max_rate).ok_or_else(|| {
            LatencySyncError::ArithmeticOverflow("采样帧上界相加溢出".to_string())
        })?;
        let min_ns = self.min_ns.checked_add(offset.min_ns).ok_or_else(|| {
            LatencySyncError::ArithmeticOverflow("纳秒延迟下界相加溢出".to_string())
        })?;
        let max_ns = self.max_ns.checked_add(offset.max_ns).ok_or_else(|| {
            LatencySyncError::ArithmeticOverflow("纳秒延迟上界相加溢出".to_string())
        })?;
        let min_quantum = self.min_quantum + offset.min_quantum;
        let max_quantum = self.max_quantum + offset.max_quantum;
        if !min_quantum.is_finite() || !max_quantum.is_finite() {
            return Err(LatencySyncError::ArithmeticOverflow(
                "量子延迟相加溢出".to_string(),
            ));
        }
        Ok(Self {
            direction: self.direction,
            min_quantum,
            max_quantum,
            min_rate,
            max_rate,
            min_ns,
            max_ns,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LatencySyncError {
    NodeNotFound(NodeId),
    DuplicateNode(NodeId),
    CycleDetected,
    InvalidSampleRate(u32),
    InvalidQuantum(u32),
    InvalidQuantumPolicy(String),
    InvalidLatencyParam(String),
    DirectionMismatch,
    ArithmeticOverflow(String),
}

impl core::fmt::Display for LatencySyncError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NodeNotFound(id) => write!(f, "未找到图节点 {}", id.0),
            Self::DuplicateNode(id) => write!(f, "图节点 {} 重复注册", id.0),
            Self::CycleDetected => write!(f, "检测到图拓扑环路，无法传播延迟"),
            Self::InvalidSampleRate(rate) => write!(f, "无效采样率 {}", rate),
            Self::InvalidQuantum(quantum) => write!(f, "无效量子大小 {}", quantum),
            Self::InvalidQuantumPolicy(msg) => write!(f, "无效量子策略：{}", msg),
            Self::InvalidLatencyParam(msg) => write!(f, "无效延迟参数：{}", msg),
            Self::DirectionMismatch => write!(f, "延迟参数方向不匹配"),
            Self::ArithmeticOverflow(msg) => write!(f, "延迟计算溢出：{}", msg),
        }
    }
}

impl std::error::Error for LatencySyncError {}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeDescriptor {
    pub id: NodeId,
    pub role: NodeRole,
    pub min_quantum: u32,
    pub max_quantum: u32,
    pub intrinsic_input: SpaLatencyParam,
    pub intrinsic_output: SpaLatencyParam,
}

impl NodeDescriptor {
    pub fn new(id: NodeId, role: NodeRole, min_quantum: u32, max_quantum: u32) -> Self {
        Self {
            id,
            role,
            min_quantum,
            max_quantum,
            intrinsic_input: SpaLatencyParam::zero(LatencyDirection::Input),
            intrinsic_output: SpaLatencyParam::zero(LatencyDirection::Output),
        }
    }

    pub fn validate(&self) -> Result<(), LatencySyncError> {
        if self.min_quantum == 0 || self.max_quantum == 0 || self.min_quantum > self.max_quantum {
            return Err(LatencySyncError::InvalidQuantumPolicy(format!(
                "节点 {} 的量子范围非法",
                self.id.0
            )));
        }
        if self.intrinsic_input.direction != LatencyDirection::Input
            || self.intrinsic_output.direction != LatencyDirection::Output
        {
            return Err(LatencySyncError::DirectionMismatch);
        }
        self.intrinsic_input.validate()?;
        self.intrinsic_output.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantumPolicy {
    pub min_quantum: u32,
    pub max_quantum: u32,
    pub default_quantum: u32,
    pub force_quantum: Option<u32>,
    pub require_power_of_two: bool,
    pub cooldown_cycles: u32,
}

impl QuantumPolicy {
    pub fn validate(&self) -> Result<(), LatencySyncError> {
        if self.min_quantum == 0 || self.max_quantum == 0 || self.min_quantum > self.max_quantum {
            return Err(LatencySyncError::InvalidQuantumPolicy(
                "全局最小与最大量子配置非法".to_string(),
            ));
        }
        if self.default_quantum < self.min_quantum || self.default_quantum > self.max_quantum {
            return Err(LatencySyncError::InvalidQuantumPolicy(
                "默认量子必须位于最小与最大量子之间".to_string(),
            ));
        }
        if let Some(forced) = self.force_quantum
            && (forced == 0 || forced < self.min_quantum || forced > self.max_quantum)
        {
            return Err(LatencySyncError::InvalidQuantumPolicy(
                "强制量子超出全局允许范围".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeLatencyReport {
    pub node_id: NodeId,
    pub input_latency: SpaLatencyParam,
    pub output_latency: SpaLatencyParam,
    pub input_max_ns: u64,
    pub output_max_ns: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncSnapshot {
    pub revision: u64,
    pub sample_rate: u32,
    pub active_quantum: u32,
    pub requested_quantum: u32,
    pub quantum_changed: bool,
    pub cooldown_remaining: u32,
    pub max_input_ns: u64,
    pub max_output_ns: u64,
    pub critical_path_ns: u64,
    pub reports: BTreeMap<NodeId, NodeLatencyReport>,
    pub changed_nodes: BTreeSet<NodeId>,
}

#[derive(Debug, Clone)]
pub struct PipewireLatencyGraph {
    sample_rate: u32,
    policy: QuantumPolicy,
    active_quantum: u32,
    cooldown_remaining: u32,
    revision: u64,
    nodes: BTreeMap<NodeId, NodeDescriptor>,
    downstream_adj: BTreeMap<NodeId, BTreeSet<NodeId>>,
    upstream_adj: BTreeMap<NodeId, BTreeSet<NodeId>>,
    last_reports: BTreeMap<NodeId, NodeLatencyReport>,
}

impl PipewireLatencyGraph {
    pub fn new(sample_rate: u32, policy: QuantumPolicy) -> Result<Self, LatencySyncError> {
        if sample_rate == 0 {
            return Err(LatencySyncError::InvalidSampleRate(sample_rate));
        }
        policy.validate()?;
        let active_quantum = resolve_initial_quantum(&policy);
        Ok(Self {
            sample_rate,
            policy,
            active_quantum,
            cooldown_remaining: 0,
            revision: 0,
            nodes: BTreeMap::new(),
            downstream_adj: BTreeMap::new(),
            upstream_adj: BTreeMap::new(),
            last_reports: BTreeMap::new(),
        })
    }

    pub fn add_node(&mut self, descriptor: NodeDescriptor) -> Result<(), LatencySyncError> {
        descriptor.validate()?;
        if self.nodes.contains_key(&descriptor.id) {
            return Err(LatencySyncError::DuplicateNode(descriptor.id));
        }
        let id = descriptor.id;
        self.nodes.insert(id, descriptor);
        self.downstream_adj.insert(id, BTreeSet::new());
        self.upstream_adj.insert(id, BTreeSet::new());
        Ok(())
    }

    pub fn connect(&mut self, source: NodeId, target: NodeId) -> Result<(), LatencySyncError> {
        if !self.nodes.contains_key(&source) {
            return Err(LatencySyncError::NodeNotFound(source));
        }
        if !self.nodes.contains_key(&target) {
            return Err(LatencySyncError::NodeNotFound(target));
        }
        if let Some(edges) = self.downstream_adj.get_mut(&source) {
            edges.insert(target);
        }
        if let Some(edges) = self.upstream_adj.get_mut(&target) {
            edges.insert(source);
        }
        Ok(())
    }

    pub fn update_intrinsic_latency(
        &mut self,
        node_id: NodeId,
        param: SpaLatencyParam,
    ) -> Result<(), LatencySyncError> {
        param.validate()?;
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(LatencySyncError::NodeNotFound(node_id))?;
        match param.direction {
            LatencyDirection::Input => node.intrinsic_input = param,
            LatencyDirection::Output => node.intrinsic_output = param,
        }
        Ok(())
    }

    pub fn update_force_quantum(
        &mut self,
        force_quantum: Option<u32>,
    ) -> Result<(), LatencySyncError> {
        let mut next = self.policy.clone();
        next.force_quantum = force_quantum;
        next.validate()?;
        self.policy = next;
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) -> Result<(), LatencySyncError> {
        if sample_rate == 0 {
            return Err(LatencySyncError::InvalidSampleRate(sample_rate));
        }
        self.sample_rate = sample_rate;
        Ok(())
    }

    pub fn topological_order(&self) -> Result<Vec<NodeId>, LatencySyncError> {
        let mut indegree: BTreeMap<NodeId, usize> = BTreeMap::new();
        for (&id, preds) in &self.upstream_adj {
            indegree.insert(id, preds.len());
        }
        let mut queue = VecDeque::new();
        for (&id, &deg) in &indegree {
            if deg == 0 {
                queue.push_back(id);
            }
        }
        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(id) = queue.pop_front() {
            order.push(id);
            if let Some(next_nodes) = self.downstream_adj.get(&id) {
                for &next_id in next_nodes {
                    if let Some(deg) = indegree.get_mut(&next_id) {
                        *deg -= 1;
                        if *deg == 0 {
                            queue.push_back(next_id);
                        }
                    }
                }
            }
        }
        if order.len() != self.nodes.len() {
            return Err(LatencySyncError::CycleDetected);
        }
        Ok(order)
    }

    pub fn recalculate(
        &mut self,
        desired_quantum: Option<u32>,
    ) -> Result<SyncSnapshot, LatencySyncError> {
        let order = self.topological_order()?;
        let requested_quantum = self.compute_target_quantum(desired_quantum)?;
        let (next_quantum, quantum_changed, next_cooldown) = self.apply_cooldown(requested_quantum);

        let mut propagated_input: BTreeMap<NodeId, SpaLatencyParam> = BTreeMap::new();
        for &id in &order {
            let node = self
                .nodes
                .get(&id)
                .ok_or(LatencySyncError::NodeNotFound(id))?;
            let mut incoming = SpaLatencyParam::zero(LatencyDirection::Input);
            if let Some(preds) = self.upstream_adj.get(&id) {
                for pred_id in preds {
                    if let Some(pred_lat) = propagated_input.get(pred_id) {
                        incoming = incoming.merge_union(pred_lat)?;
                    }
                }
            }
            let total_in = incoming.add_offset(&node.intrinsic_input)?;
            propagated_input.insert(id, total_in);
        }

        let mut propagated_output: BTreeMap<NodeId, SpaLatencyParam> = BTreeMap::new();
        for &id in order.iter().rev() {
            let node = self
                .nodes
                .get(&id)
                .ok_or(LatencySyncError::NodeNotFound(id))?;
            let mut outgoing = SpaLatencyParam::zero(LatencyDirection::Output);
            if let Some(succs) = self.downstream_adj.get(&id) {
                for succ_id in succs {
                    if let Some(succ_lat) = propagated_output.get(succ_id) {
                        outgoing = outgoing.merge_union(succ_lat)?;
                    }
                }
            }
            let total_out = outgoing.add_offset(&node.intrinsic_output)?;
            propagated_output.insert(id, total_out);
        }

        let mut reports = BTreeMap::new();
        let mut changed_nodes = BTreeSet::new();
        let mut max_input_ns = 0u64;
        let mut max_output_ns = 0u64;
        let mut critical_path_ns = 0u64;

        for id in order {
            let input_latency = propagated_input
                .get(&id)
                .cloned()
                .ok_or(LatencySyncError::NodeNotFound(id))?;
            let output_latency = propagated_output
                .get(&id)
                .cloned()
                .ok_or(LatencySyncError::NodeNotFound(id))?;
            let input_max_ns = input_latency.max_total_ns(next_quantum, self.sample_rate)?;
            let output_max_ns = output_latency.max_total_ns(next_quantum, self.sample_rate)?;
            max_input_ns = max_input_ns.max(input_max_ns);
            max_output_ns = max_output_ns.max(output_max_ns);
            let combined = input_max_ns.checked_add(output_max_ns).ok_or_else(|| {
                LatencySyncError::ArithmeticOverflow("关键路径纳秒相加溢出".to_string())
            })?;
            critical_path_ns = critical_path_ns.max(combined);

            let report = NodeLatencyReport {
                node_id: id,
                input_latency,
                output_latency,
                input_max_ns,
                output_max_ns,
            };
            let is_changed = match self.last_reports.get(&id) {
                Some(prev) => prev != &report,
                None => true,
            };
            if is_changed {
                changed_nodes.insert(id);
            }
            reports.insert(id, report);
        }

        self.active_quantum = next_quantum;
        self.cooldown_remaining = next_cooldown;
        self.revision = self.revision.saturating_add(1);
        self.last_reports = reports.clone();

        Ok(SyncSnapshot {
            revision: self.revision,
            sample_rate: self.sample_rate,
            active_quantum: self.active_quantum,
            requested_quantum,
            quantum_changed,
            cooldown_remaining: self.cooldown_remaining,
            max_input_ns,
            max_output_ns,
            critical_path_ns,
            reports,
            changed_nodes,
        })
    }

    fn compute_target_quantum(
        &self,
        desired_quantum: Option<u32>,
    ) -> Result<u32, LatencySyncError> {
        let mut low = self.policy.min_quantum;
        let mut high = self.policy.max_quantum;
        for node in self.nodes.values() {
            if node.role == NodeRole::Driver {
                low = low.max(node.min_quantum);
                high = high.min(node.max_quantum);
            }
        }
        if low > high {
            return Err(LatencySyncError::InvalidQuantumPolicy(
                "驱动节点量子区间无交集".to_string(),
            ));
        }

        let mut candidate = match self.policy.force_quantum {
            Some(forced) => forced,
            None => match desired_quantum {
                Some(value) => value,
                None => self.policy.default_quantum,
            },
        };
        if candidate == 0 {
            return Err(LatencySyncError::InvalidQuantum(candidate));
        }

        if candidate < low {
            candidate = low;
        } else if candidate > high {
            candidate = high;
        }

        if self.policy.require_power_of_two {
            candidate = clamp_power_of_two(candidate, low, high)?;
        }
        Ok(candidate)
    }

    fn apply_cooldown(&self, target: u32) -> (u32, bool, u32) {
        if self.policy.force_quantum.is_some() {
            let changed = target != self.active_quantum;
            let next_cooldown = if changed {
                self.policy.cooldown_cycles
            } else {
                0
            };
            return (target, changed, next_cooldown);
        }
        if target == self.active_quantum {
            let next_cooldown = self.cooldown_remaining.saturating_sub(1);
            return (self.active_quantum, false, next_cooldown);
        }
        if self.cooldown_remaining > 0 {
            return (self.active_quantum, false, self.cooldown_remaining - 1);
        }
        (target, true, self.policy.cooldown_cycles)
    }
}

fn resolve_initial_quantum(policy: &QuantumPolicy) -> u32 {
    let base = match policy.force_quantum {
        Some(value) => value,
        None => policy.default_quantum,
    };
    if policy.require_power_of_two {
        match clamp_power_of_two(base, policy.min_quantum, policy.max_quantum) {
            Ok(q) => q,
            Err(_) => base,
        }
    } else {
        base
    }
}

fn clamp_power_of_two(value: u32, low: u32, high: u32) -> Result<u32, LatencySyncError> {
    if low == 0 || high == 0 || low > high {
        return Err(LatencySyncError::InvalidQuantumPolicy(
            "二幂量化边界非法".to_string(),
        ));
    }
    let next_pow = value
        .checked_next_power_of_two()
        .ok_or_else(|| LatencySyncError::ArithmeticOverflow("量子二幂取整溢出".to_string()))?;
    let mut candidate = next_pow;
    if candidate > high {
        candidate = highest_power_of_two_le(high)?;
    }
    if candidate < low {
        candidate = low.checked_next_power_of_two().ok_or_else(|| {
            LatencySyncError::ArithmeticOverflow("最小量子二幂取整溢出".to_string())
        })?;
    }
    if candidate < low || candidate > high {
        return Err(LatencySyncError::InvalidQuantumPolicy(
            "允许区间内不存在合法二次幂量子".to_string(),
        ));
    }
    Ok(candidate)
}

fn highest_power_of_two_le(value: u32) -> Result<u32, LatencySyncError> {
    if value == 0 {
        return Err(LatencySyncError::InvalidQuantum(value));
    }
    let shift = 31u32.saturating_sub(value.leading_zeros());
    Ok(1u32 << shift)
}

fn total_ns(
    quantum_factor: f32,
    rate_samples: i32,
    base_ns: u64,
    quantum: u32,
    sample_rate: u32,
) -> Result<u64, LatencySyncError> {
    if sample_rate == 0 {
        return Err(LatencySyncError::InvalidSampleRate(sample_rate));
    }
    if quantum == 0 {
        return Err(LatencySyncError::InvalidQuantum(quantum));
    }
    if !quantum_factor.is_finite() || quantum_factor < 0.0 || rate_samples < 0 {
        return Err(LatencySyncError::InvalidLatencyParam(
            "延迟换算参数必须为非负有效值".to_string(),
        ));
    }
    let rate_u128 = u128::from(sample_rate);
    let quantum_samples = f64::from(quantum_factor) * f64::from(quantum);
    let quantum_ns_f64 = (quantum_samples * 1_000_000_000.0) / f64::from(sample_rate);
    if !quantum_ns_f64.is_finite() || quantum_ns_f64 < 0.0 || quantum_ns_f64 > u64::MAX as f64 {
        return Err(LatencySyncError::ArithmeticOverflow(
            "量子换算纳秒溢出".to_string(),
        ));
    }
    let quantum_ns = quantum_ns_f64.round() as u64;
    let rate_ns_u128 =
        (u128::from(rate_samples as u32) * 1_000_000_000u128 + (rate_u128 / 2)) / rate_u128;
    let rate_ns = u64::try_from(rate_ns_u128)
        .map_err(|_| LatencySyncError::ArithmeticOverflow("采样帧换算纳秒溢出".to_string()))?;
    base_ns
        .checked_add(quantum_ns)
        .and_then(|v| v.checked_add(rate_ns))
        .ok_or_else(|| LatencySyncError::ArithmeticOverflow("总纳秒延迟相加溢出".to_string()))
}

#[cfg(test)]
mod tests;
