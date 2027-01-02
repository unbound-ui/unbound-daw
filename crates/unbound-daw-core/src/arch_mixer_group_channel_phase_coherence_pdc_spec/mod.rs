use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdcSpecError {
    EmptyTopology,
    DuplicateNodeId(u64),
    MissingNode(u64),
    MissingGroupBus(u64),
    DuplicateEdge(u64, u64),
    InvalidEdgeTargetKind(u64),
    CycleDetected,
    InvalidSampleRate,
    InvalidMaxCompensation,
    LatencyOverflow,
    NegativeDelayClampRejected(u64),
    PhasePolarityConflict(u64),
    BypassLatencyLeak(u64),
    CompensationLimitExceeded {
        node_id: u64,
        required: u64,
        limit: u64,
    },
    UnalignedConvergentPath {
        group_node_id: u64,
        skew_samples: u64,
    },
    InvalidFrequency,
}

impl fmt::Display for PdcSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTopology => write!(f, "编组母线拓扑节点列表为空"),
            Self::DuplicateNodeId(id) => write!(f, "存在重复的节点标识：{id}"),
            Self::MissingNode(id) => write!(f, "引用了不存在的节点标识：{id}"),
            Self::MissingGroupBus(id) => write!(f, "引用了不存在的编组母线节点：{id}"),
            Self::DuplicateEdge(from, to) => write!(f, "存在重复的路由连接：{from} -> {to}"),
            Self::InvalidEdgeTargetKind(id) => {
                write!(f, "路由目标节点必须是编组母线、辅助返回或主输出总线：{id}")
            }
            Self::CycleDetected => write!(f, "编组母线路由拓扑中存在循环依赖"),
            Self::InvalidSampleRate => write!(f, "采样率必须大于零"),
            Self::InvalidMaxCompensation => write!(f, "最大延迟补偿上限必须大于零"),
            Self::LatencyOverflow => write!(f, "延迟样本累加发生算术溢出"),
            Self::NegativeDelayClampRejected(id) => {
                write!(f, "策略禁止对节点 {id} 的负延迟执行截断")
            }
            Self::PhasePolarityConflict(id) => {
                write!(f, "编组母线 {id} 的并行汇合路径存在极性反相冲突")
            }
            Self::BypassLatencyLeak(id) => {
                write!(f, "零样本旁通节点 {id} 残留非零内部延迟")
            }
            Self::CompensationLimitExceeded {
                node_id,
                required,
                limit,
            } => write!(
                f,
                "节点 {node_id} 所需延迟补偿 {required} 样本超过上限 {limit} 样本"
            ),
            Self::UnalignedConvergentPath {
                group_node_id,
                skew_samples,
            } => write!(
                f,
                "编组母线 {group_node_id} 并行汇合路径未达到采样级对齐，剩余偏差 {skew_samples} 样本"
            ),
            Self::InvalidFrequency => write!(f, "频率参数必须为有限正数"),
        }
    }
}

impl Error for PdcSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelKind {
    AudioTrack,
    InstrumentTrack,
    GroupBus,
    AuxReturn,
    MasterBus,
}

impl ChannelKind {
    pub fn can_be_routing_target(self) -> bool {
        matches!(self, Self::GroupBus | Self::AuxReturn | Self::MasterBus)
    }

    pub fn is_summing_bus(self) -> bool {
        matches!(self, Self::GroupBus | Self::MasterBus)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BypassMode {
    Active,
    ZeroSampleBypass,
    LatencyPreservingMute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Polarity {
    Normal,
    Inverted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NegativeDelayPolicy {
    ClampToZero,
    Reject,
    ShiftGlobalTimeline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignmentStatus {
    Aligned,
    Compensated,
    ClampedNegative,
    ZeroSampleBypassed,
    PhaseRisk,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InsertSlotSpec {
    pub slot_id: u32,
    pub plugin_latency_samples: u64,
    pub lookahead_samples: u64,
    pub bypass: BypassMode,
    pub oversampling_factor: u32,
}

impl InsertSlotSpec {
    pub fn new(
        slot_id: u32,
        plugin_latency_samples: u64,
        lookahead_samples: u64,
        bypass: BypassMode,
        oversampling_factor: u32,
    ) -> Self {
        Self {
            slot_id,
            plugin_latency_samples,
            lookahead_samples,
            bypass,
            oversampling_factor,
        }
    }

    pub fn effective_latency_samples(&self) -> Result<u64, PdcSpecError> {
        match self.bypass {
            BypassMode::ZeroSampleBypass => Ok(0),
            BypassMode::Active | BypassMode::LatencyPreservingMute => self
                .plugin_latency_samples
                .checked_add(self.lookahead_samples)
                .ok_or(PdcSpecError::LatencyOverflow),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MixerNodeSpec {
    pub node_id: u64,
    pub label: String,
    pub kind: ChannelKind,
    pub inserts: Vec<InsertSlotSpec>,
    pub manual_delay_offset_samples: i64,
    pub polarity: Polarity,
    pub bypass: BypassMode,
    pub is_parallel_dry_path: bool,
}

impl MixerNodeSpec {
    pub fn new(node_id: u64, label: impl Into<String>, kind: ChannelKind) -> Self {
        Self {
            node_id,
            label: label.into(),
            kind,
            inserts: Vec::new(),
            manual_delay_offset_samples: 0,
            polarity: Polarity::Normal,
            bypass: BypassMode::Active,
            is_parallel_dry_path: false,
        }
    }

    pub fn with_inserts(mut self, inserts: Vec<InsertSlotSpec>) -> Self {
        self.inserts = inserts;
        self
    }

    pub fn with_manual_offset(mut self, offset_samples: i64) -> Self {
        self.manual_delay_offset_samples = offset_samples;
        self
    }

    pub fn with_polarity(mut self, polarity: Polarity) -> Self {
        self.polarity = polarity;
        self
    }

    pub fn with_bypass(mut self, bypass: BypassMode) -> Self {
        self.bypass = bypass;
        self
    }

    pub fn with_parallel_dry_path(mut self, is_dry: bool) -> Self {
        self.is_parallel_dry_path = is_dry;
        self
    }

    pub fn intrinsic_latency_samples(&self) -> Result<u64, PdcSpecError> {
        if self.bypass == BypassMode::ZeroSampleBypass {
            return Ok(0);
        }
        let mut total = 0_u64;
        for slot in &self.inserts {
            let slot_latency = slot.effective_latency_samples()?;
            total = total
                .checked_add(slot_latency)
                .ok_or(PdcSpecError::LatencyOverflow)?;
        }
        Ok(total)
    }

    pub fn signed_raw_latency_samples(&self) -> Result<i128, PdcSpecError> {
        if self.bypass == BypassMode::ZeroSampleBypass {
            return Ok(0);
        }
        let intrinsic = i128::from(self.intrinsic_latency_samples()?);
        intrinsic
            .checked_add(i128::from(self.manual_delay_offset_samples))
            .ok_or(PdcSpecError::LatencyOverflow)
    }

    pub fn is_effective_zero_sample_bypass(&self) -> bool {
        if self.bypass == BypassMode::ZeroSampleBypass {
            return true;
        }
        !self.inserts.is_empty()
            && self
                .inserts
                .iter()
                .all(|slot| slot.bypass == BypassMode::ZeroSampleBypass)
            && self.manual_delay_offset_samples == 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutingEdgeSpec {
    pub from_node_id: u64,
    pub to_node_id: u64,
    pub is_parallel_send: bool,
    pub send_gain_mdb: i32,
}

impl RoutingEdgeSpec {
    pub fn new(
        from_node_id: u64,
        to_node_id: u64,
        is_parallel_send: bool,
        send_gain_mdb: i32,
    ) -> Self {
        Self {
            from_node_id,
            to_node_id,
            is_parallel_send,
            send_gain_mdb,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdcPolicySpec {
    pub sample_rate_hz: u32,
    pub max_compensation_samples: u64,
    pub negative_delay_policy: NegativeDelayPolicy,
    pub enforce_phase_coherence: bool,
    pub require_zero_sample_bypass_isolation: bool,
}

impl PdcPolicySpec {
    pub fn new(
        sample_rate_hz: u32,
        max_compensation_samples: u64,
        negative_delay_policy: NegativeDelayPolicy,
    ) -> Self {
        Self {
            sample_rate_hz,
            max_compensation_samples,
            negative_delay_policy,
            enforce_phase_coherence: true,
            require_zero_sample_bypass_isolation: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeAlignmentPlan {
    pub node_id: u64,
    pub kind: ChannelKind,
    pub intrinsic_latency_samples: u64,
    pub signed_raw_latency_samples: i128,
    pub effective_arrival_samples: u64,
    pub required_compensation_samples: u64,
    pub clamped_negative_samples: u64,
    pub output_aligned_samples: u64,
    pub is_zero_sample_bypass_path: bool,
    pub status: AlignmentStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupConvergenceReport {
    pub group_node_id: u64,
    pub upstream_node_ids: BTreeSet<u64>,
    pub target_arrival_samples: u64,
    pub max_skew_before_samples: u64,
    pub max_skew_after_samples: u64,
    pub has_polarity_conflict: bool,
    pub has_zero_sample_bypass_member: bool,
    pub status: AlignmentStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdcAlignmentPlan {
    pub global_timeline_shift_samples: u64,
    pub max_group_latency_samples: u64,
    pub total_clamped_negative_samples: u64,
    pub node_plans: BTreeMap<u64, NodeAlignmentPlan>,
    pub group_reports: BTreeMap<u64, GroupConvergenceReport>,
    pub zero_sample_bypass_nodes: BTreeSet<u64>,
    pub topological_order: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdcGraphSpec {
    pub policy: PdcPolicySpec,
    pub nodes: Vec<MixerNodeSpec>,
    pub edges: Vec<RoutingEdgeSpec>,
}

impl PdcGraphSpec {
    pub fn new(
        policy: PdcPolicySpec,
        nodes: Vec<MixerNodeSpec>,
        edges: Vec<RoutingEdgeSpec>,
    ) -> Self {
        Self {
            policy,
            nodes,
            edges,
        }
    }

    pub fn validate(&self) -> Result<Vec<u64>, PdcSpecError> {
        if self.policy.sample_rate_hz == 0 {
            return Err(PdcSpecError::InvalidSampleRate);
        }
        if self.policy.max_compensation_samples == 0 {
            return Err(PdcSpecError::InvalidMaxCompensation);
        }
        if self.nodes.is_empty() {
            return Err(PdcSpecError::EmptyTopology);
        }

        let mut node_map: BTreeMap<u64, &MixerNodeSpec> = BTreeMap::new();
        let mut indegree: BTreeMap<u64, usize> = BTreeMap::new();
        let mut outgoing: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();

        for node in &self.nodes {
            if node_map.contains_key(&node.node_id) {
                return Err(PdcSpecError::DuplicateNodeId(node.node_id));
            }
            node_map.insert(node.node_id, node);
            indegree.insert(node.node_id, 0);
            outgoing.insert(node.node_id, BTreeSet::new());
        }

        let mut seen_edges: BTreeSet<(u64, u64)> = BTreeSet::new();
        for edge in &self.edges {
            if !node_map.contains_key(&edge.from_node_id) {
                return Err(PdcSpecError::MissingNode(edge.from_node_id));
            }
            let target = node_map
                .get(&edge.to_node_id)
                .ok_or(PdcSpecError::MissingNode(edge.to_node_id))?;
            if !target.kind.can_be_routing_target() {
                return Err(PdcSpecError::InvalidEdgeTargetKind(edge.to_node_id));
            }
            if !seen_edges.insert((edge.from_node_id, edge.to_node_id)) {
                return Err(PdcSpecError::DuplicateEdge(
                    edge.from_node_id,
                    edge.to_node_id,
                ));
            }
            if let Some(adj) = outgoing.get_mut(&edge.from_node_id) {
                adj.insert(edge.to_node_id);
            }
            if let Some(deg) = indegree.get_mut(&edge.to_node_id) {
                *deg += 1;
            }
        }

        let mut ready: BTreeSet<u64> = indegree
            .iter()
            .filter_map(|(&id, &deg)| if deg == 0 { Some(id) } else { None })
            .collect();
        let mut topo = Vec::with_capacity(self.nodes.len());

        while let Some(&current) = ready.first() {
            ready.remove(&current);
            topo.push(current);
            if let Some(neighbors) = outgoing.get(&current) {
                for &next in neighbors {
                    if let Some(deg) = indegree.get_mut(&next) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(next);
                        }
                    }
                }
            }
        }

        if topo.len() != self.nodes.len() {
            return Err(PdcSpecError::CycleDetected);
        }

        Ok(topo)
    }

    pub fn compute_alignment_plan(&self) -> Result<PdcAlignmentPlan, PdcSpecError> {
        let topo = self.validate()?;

        let node_map: BTreeMap<u64, &MixerNodeSpec> =
            self.nodes.iter().map(|node| (node.node_id, node)).collect();
        let mut incoming: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
        for node in &self.nodes {
            incoming.insert(node.node_id, BTreeSet::new());
        }
        for edge in &self.edges {
            if let Some(parents) = incoming.get_mut(&edge.to_node_id) {
                parents.insert(edge.from_node_id);
            }
        }

        let mut raw_arrival: BTreeMap<u64, i128> = BTreeMap::new();
        let mut intrinsic_map: BTreeMap<u64, u64> = BTreeMap::new();
        let mut signed_raw_map: BTreeMap<u64, i128> = BTreeMap::new();
        let mut zero_sample_bypass_nodes: BTreeSet<u64> = BTreeSet::new();

        let mut min_raw_arrival = 0_i128;

        for &node_id in &topo {
            let node = node_map
                .get(&node_id)
                .ok_or(PdcSpecError::MissingNode(node_id))?;
            let intrinsic = node.intrinsic_latency_samples()?;
            let signed_raw = node.signed_raw_latency_samples()?;

            if node.bypass == BypassMode::ZeroSampleBypass
                && self.policy.require_zero_sample_bypass_isolation
                && intrinsic != 0
            {
                return Err(PdcSpecError::BypassLatencyLeak(node_id));
            }
            if node.is_effective_zero_sample_bypass() {
                zero_sample_bypass_nodes.insert(node_id);
            }

            let upstream_max = match incoming.get(&node_id) {
                Some(parents) if !parents.is_empty() => {
                    let mut current_max = i128::MIN;
                    for &pid in parents {
                        let parent_val = raw_arrival
                            .get(&pid)
                            .copied()
                            .ok_or(PdcSpecError::MissingNode(pid))?;
                        if parent_val > current_max {
                            current_max = parent_val;
                        }
                    }
                    current_max
                }
                _ => 0_i128,
            };

            let arrival = upstream_max
                .checked_add(signed_raw)
                .ok_or(PdcSpecError::LatencyOverflow)?;

            if arrival < min_raw_arrival {
                min_raw_arrival = arrival;
            }

            intrinsic_map.insert(node_id, intrinsic);
            signed_raw_map.insert(node_id, signed_raw);
            raw_arrival.insert(node_id, arrival);
        }

        let mut global_timeline_shift_samples = 0_u64;
        if min_raw_arrival < 0 {
            match self.policy.negative_delay_policy {
                NegativeDelayPolicy::Reject => {
                    let first_negative = topo
                        .iter()
                        .copied()
                        .find(|id| raw_arrival.get(id).copied().unwrap_or(0) < 0)
                        .unwrap_or(0);
                    return Err(PdcSpecError::NegativeDelayClampRejected(first_negative));
                }
                NegativeDelayPolicy::ShiftGlobalTimeline => {
                    let shift_i128 = min_raw_arrival
                        .checked_neg()
                        .ok_or(PdcSpecError::LatencyOverflow)?;
                    global_timeline_shift_samples =
                        u64::try_from(shift_i128).map_err(|_| PdcSpecError::LatencyOverflow)?;
                }
                NegativeDelayPolicy::ClampToZero => {}
            }
        }

        let mut node_plans: BTreeMap<u64, NodeAlignmentPlan> = BTreeMap::new();
        let mut total_clamped_negative_samples = 0_u64;

        for &node_id in &topo {
            let node = node_map
                .get(&node_id)
                .ok_or(PdcSpecError::MissingNode(node_id))?;
            let intrinsic = intrinsic_map.get(&node_id).copied().unwrap_or(0);
            let signed_raw = signed_raw_map.get(&node_id).copied().unwrap_or(0);
            let arrival_raw = raw_arrival.get(&node_id).copied().unwrap_or(0);

            let (effective_arrival_samples, clamped_negative_samples) =
                match self.policy.negative_delay_policy {
                    NegativeDelayPolicy::ShiftGlobalTimeline => {
                        let shifted = arrival_raw
                            .checked_add(i128::from(global_timeline_shift_samples))
                            .ok_or(PdcSpecError::LatencyOverflow)?;
                        let eff =
                            u64::try_from(shifted).map_err(|_| PdcSpecError::LatencyOverflow)?;
                        (eff, 0)
                    }
                    NegativeDelayPolicy::ClampToZero => {
                        if arrival_raw < 0 {
                            let clamped_i128 = arrival_raw
                                .checked_neg()
                                .ok_or(PdcSpecError::LatencyOverflow)?;
                            let clamped = u64::try_from(clamped_i128)
                                .map_err(|_| PdcSpecError::LatencyOverflow)?;
                            (0, clamped)
                        } else {
                            let eff = u64::try_from(arrival_raw)
                                .map_err(|_| PdcSpecError::LatencyOverflow)?;
                            (eff, 0)
                        }
                    }
                    NegativeDelayPolicy::Reject => {
                        let eff = u64::try_from(arrival_raw)
                            .map_err(|_| PdcSpecError::LatencyOverflow)?;
                        (eff, 0)
                    }
                };

            total_clamped_negative_samples = total_clamped_negative_samples
                .checked_add(clamped_negative_samples)
                .ok_or(PdcSpecError::LatencyOverflow)?;

            let is_bypass = zero_sample_bypass_nodes.contains(&node_id);
            let status = if is_bypass {
                AlignmentStatus::ZeroSampleBypassed
            } else if clamped_negative_samples > 0 {
                AlignmentStatus::ClampedNegative
            } else {
                AlignmentStatus::Aligned
            };

            node_plans.insert(
                node_id,
                NodeAlignmentPlan {
                    node_id,
                    kind: node.kind,
                    intrinsic_latency_samples: intrinsic,
                    signed_raw_latency_samples: signed_raw,
                    effective_arrival_samples,
                    required_compensation_samples: 0,
                    clamped_negative_samples,
                    output_aligned_samples: effective_arrival_samples,
                    is_zero_sample_bypass_path: is_bypass,
                    status,
                },
            );
        }

        let mut group_reports: BTreeMap<u64, GroupConvergenceReport> = BTreeMap::new();
        let mut max_group_latency_samples = 0_u64;

        for &node_id in &topo {
            let node = node_map
                .get(&node_id)
                .ok_or(PdcSpecError::MissingNode(node_id))?;
            if !node.kind.is_summing_bus() {
                continue;
            }
            let parents = match incoming.get(&node_id) {
                Some(set) => set,
                None => continue,
            };
            if parents.is_empty() {
                group_reports.insert(
                    node_id,
                    GroupConvergenceReport {
                        group_node_id: node_id,
                        upstream_node_ids: BTreeSet::new(),
                        target_arrival_samples: node_plans
                            .get(&node_id)
                            .map(|p| p.effective_arrival_samples)
                            .unwrap_or(0),
                        max_skew_before_samples: 0,
                        max_skew_after_samples: 0,
                        has_polarity_conflict: false,
                        has_zero_sample_bypass_member: false,
                        status: AlignmentStatus::Aligned,
                    },
                );
                continue;
            }

            let mut min_arrival = u64::MAX;
            let mut max_arrival = 0_u64;
            let mut has_normal_polarity = false;
            let mut has_inverted_polarity = false;
            let mut has_bypass_member = false;

            for &pid in parents {
                let p_plan = node_plans.get(&pid).ok_or(PdcSpecError::MissingNode(pid))?;
                let p_node = node_map.get(&pid).ok_or(PdcSpecError::MissingNode(pid))?;
                if p_plan.effective_arrival_samples < min_arrival {
                    min_arrival = p_plan.effective_arrival_samples;
                }
                if p_plan.effective_arrival_samples > max_arrival {
                    max_arrival = p_plan.effective_arrival_samples;
                }
                match p_node.polarity {
                    Polarity::Normal => has_normal_polarity = true,
                    Polarity::Inverted => has_inverted_polarity = true,
                }
                if p_plan.is_zero_sample_bypass_path {
                    has_bypass_member = true;
                }
            }

            let max_skew_before_samples = max_arrival.saturating_sub(min_arrival);
            let has_polarity_conflict =
                parents.len() > 1 && has_normal_polarity && has_inverted_polarity;

            if has_polarity_conflict && self.policy.enforce_phase_coherence {
                return Err(PdcSpecError::PhasePolarityConflict(node_id));
            }

            for &pid in parents {
                if let Some(p_plan) = node_plans.get_mut(&pid) {
                    let needed = max_arrival.saturating_sub(p_plan.effective_arrival_samples);
                    if needed > self.policy.max_compensation_samples {
                        return Err(PdcSpecError::CompensationLimitExceeded {
                            node_id: pid,
                            required: needed,
                            limit: self.policy.max_compensation_samples,
                        });
                    }
                    if needed > p_plan.required_compensation_samples {
                        p_plan.required_compensation_samples = needed;
                        p_plan.output_aligned_samples = p_plan
                            .effective_arrival_samples
                            .checked_add(needed)
                            .ok_or(PdcSpecError::LatencyOverflow)?;
                        if needed > 0
                            && p_plan.status != AlignmentStatus::ClampedNegative
                            && p_plan.status != AlignmentStatus::ZeroSampleBypassed
                        {
                            p_plan.status = AlignmentStatus::Compensated;
                        }
                    }
                }
            }

            if max_arrival > max_group_latency_samples {
                max_group_latency_samples = max_arrival;
            }

            let status = if has_polarity_conflict {
                AlignmentStatus::PhaseRisk
            } else if max_skew_before_samples > 0 {
                AlignmentStatus::Compensated
            } else {
                AlignmentStatus::Aligned
            };

            group_reports.insert(
                node_id,
                GroupConvergenceReport {
                    group_node_id: node_id,
                    upstream_node_ids: parents.clone(),
                    target_arrival_samples: max_arrival,
                    max_skew_before_samples,
                    max_skew_after_samples: 0,
                    has_polarity_conflict,
                    has_zero_sample_bypass_member: has_bypass_member,
                    status,
                },
            );
        }

        let plan = PdcAlignmentPlan {
            global_timeline_shift_samples,
            max_group_latency_samples,
            total_clamped_negative_samples,
            node_plans,
            group_reports,
            zero_sample_bypass_nodes,
            topological_order: topo,
        };

        self.verify_coherence(&plan)?;
        Ok(plan)
    }

    pub fn verify_coherence(&self, plan: &PdcAlignmentPlan) -> Result<(), PdcSpecError> {
        for (&node_id, node_plan) in &plan.node_plans {
            if node_plan.required_compensation_samples > self.policy.max_compensation_samples {
                return Err(PdcSpecError::CompensationLimitExceeded {
                    node_id,
                    required: node_plan.required_compensation_samples,
                    limit: self.policy.max_compensation_samples,
                });
            }
            if node_plan.is_zero_sample_bypass_path
                && self.policy.require_zero_sample_bypass_isolation
                && node_plan.intrinsic_latency_samples != 0
            {
                return Err(PdcSpecError::BypassLatencyLeak(node_id));
            }
        }

        for (&group_id, report) in &plan.group_reports {
            if !plan.node_plans.contains_key(&group_id) {
                return Err(PdcSpecError::MissingGroupBus(group_id));
            }
            if report.max_skew_after_samples != 0 {
                return Err(PdcSpecError::UnalignedConvergentPath {
                    group_node_id: group_id,
                    skew_samples: report.max_skew_after_samples,
                });
            }
            if report.has_polarity_conflict && self.policy.enforce_phase_coherence {
                return Err(PdcSpecError::PhasePolarityConflict(group_id));
            }
            for &pid in &report.upstream_node_ids {
                let p_plan = plan
                    .node_plans
                    .get(&pid)
                    .ok_or(PdcSpecError::MissingNode(pid))?;
                let aligned = p_plan
                    .effective_arrival_samples
                    .checked_add(p_plan.required_compensation_samples)
                    .ok_or(PdcSpecError::LatencyOverflow)?;
                if aligned < report.target_arrival_samples {
                    return Err(PdcSpecError::UnalignedConvergentPath {
                        group_node_id: group_id,
                        skew_samples: report.target_arrival_samples.saturating_sub(aligned),
                    });
                }
            }
        }

        Ok(())
    }
}

pub fn samples_to_milliseconds(samples: u64, sample_rate_hz: u32) -> Result<f64, PdcSpecError> {
    if sample_rate_hz == 0 {
        return Err(PdcSpecError::InvalidSampleRate);
    }
    Ok((samples as f64) * 1000.0 / f64::from(sample_rate_hz))
}

pub fn phase_offset_degrees(
    skew_samples: u64,
    frequency_hz: f64,
    sample_rate_hz: u32,
) -> Result<f64, PdcSpecError> {
    if sample_rate_hz == 0 {
        return Err(PdcSpecError::InvalidSampleRate);
    }
    if !frequency_hz.is_finite() || frequency_hz <= 0.0 {
        return Err(PdcSpecError::InvalidFrequency);
    }
    let delay_seconds = (skew_samples as f64) / f64::from(sample_rate_hz);
    Ok((delay_seconds * frequency_hz * 360.0).rem_euclid(360.0))
}

pub fn comb_filter_notch_hz(
    skew_samples: u64,
    sample_rate_hz: u32,
) -> Result<Option<f64>, PdcSpecError> {
    if sample_rate_hz == 0 {
        return Err(PdcSpecError::InvalidSampleRate);
    }
    if skew_samples == 0 {
        return Ok(None);
    }
    Ok(Some(
        f64::from(sample_rate_hz) / (2.0 * (skew_samples as f64)),
    ))
}

#[cfg(test)]
mod tests;
