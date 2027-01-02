use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[cfg(test)]
mod tests;

const MIN_CROSSFADE_SAMPLES: u32 = 16;
const MAX_CROSSFADE_SAMPLES: u32 = 65_536;
const MAX_AUDIT_ENTRIES: usize = 256;
const DEFAULT_GAIN_EPSILON: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EpochId(pub u64);

impl EpochId {
    pub fn next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LatencySamples(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    Hann,
    Blackman,
}

impl CrossfadeCurve {
    pub fn compute_gains(
        self,
        position: u64,
        length: u32,
    ) -> Result<(f64, f64), PdcRebalanceError> {
        if length < MIN_CROSSFADE_SAMPLES || length > MAX_CROSSFADE_SAMPLES {
            return Err(PdcRebalanceError::InvalidCrossfadeLength { length });
        }
        let max_pos = u64::from(length);
        if position > max_pos {
            return Err(PdcRebalanceError::GainComputationInvalid {
                reason: "交叉切换采样位置超出窗口长度",
            });
        }
        let t = (position as f64) / (max_pos as f64);
        let (fade_out, fade_in) = match self {
            Self::Linear => (1.0 - t, t),
            Self::EqualPower => {
                let angle = t * (PI * 0.5);
                (angle.cos(), angle.sin())
            }
            Self::Hann => {
                let w = 0.5 * (1.0 - (PI * t).cos());
                (1.0 - w, w)
            }
            Self::Blackman => {
                let phase = PI * t;
                let w = (0.42 - 0.5 * phase.cos() + 0.08 * (2.0 * phase).cos()).clamp(0.0, 1.0);
                (1.0 - w, w)
            }
        };
        if !fade_out.is_finite() || !fade_in.is_finite() {
            return Err(PdcRebalanceError::GainComputationInvalid {
                reason: "交叉切换增益结果非有限值",
            });
        }
        Ok((fade_out, fade_in))
    }

    pub fn is_constant_sum(self) -> bool {
        matches!(self, Self::Linear | Self::Hann | Self::Blackman)
    }

    pub fn is_constant_power(self) -> bool {
        matches!(self, Self::EqualPower)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadePlan {
    pub curve: CrossfadeCurve,
    pub length_samples: u32,
    pub start_frame: u64,
    pub elapsed_samples: u64,
}

impl CrossfadePlan {
    pub fn new(
        curve: CrossfadeCurve,
        length_samples: u32,
        start_frame: u64,
    ) -> Result<Self, PdcRebalanceError> {
        if length_samples < MIN_CROSSFADE_SAMPLES || length_samples > MAX_CROSSFADE_SAMPLES {
            return Err(PdcRebalanceError::InvalidCrossfadeLength {
                length: length_samples,
            });
        }
        Ok(Self {
            curve,
            length_samples,
            start_frame,
            elapsed_samples: 0,
        })
    }

    pub fn current_gains(&self) -> Result<(f64, f64), PdcRebalanceError> {
        let clamped = self.elapsed_samples.min(u64::from(self.length_samples));
        self.curve.compute_gains(clamped, self.length_samples)
    }

    pub fn mix_sample(
        &self,
        old_sample: f64,
        new_sample: f64,
        offset: u64,
    ) -> Result<f64, PdcRebalanceError> {
        if !old_sample.is_finite() || !new_sample.is_finite() {
            return Err(PdcRebalanceError::GainComputationInvalid {
                reason: "输入音频样本包含非有限浮点值",
            });
        }
        let pos = offset.min(u64::from(self.length_samples));
        let (g_out, g_in) = self.curve.compute_gains(pos, self.length_samples)?;
        let mixed = old_sample * g_out + new_sample * g_in;
        if !mixed.is_finite() {
            return Err(PdcRebalanceError::GainComputationInvalid {
                reason: "混合输出样本溢出为非有限值",
            });
        }
        Ok(mixed)
    }

    pub fn is_complete(&self) -> bool {
        self.elapsed_samples >= u64::from(self.length_samples)
    }

    pub fn advance(&mut self, block_frames: u64) {
        let cap = u64::from(self.length_samples);
        self.elapsed_samples = self.elapsed_samples.saturating_add(block_frames).min(cap);
    }

    pub fn progress_ratio(&self) -> f64 {
        if self.length_samples == 0 {
            return 1.0;
        }
        (self.elapsed_samples as f64 / f64::from(self.length_samples)).clamp(0.0, 1.0)
    }

    pub fn verify_boundary_continuity(&self) -> Result<(), PdcRebalanceError> {
        let (start_out, start_in) = self.curve.compute_gains(0, self.length_samples)?;
        let (end_out, end_in) = self
            .curve
            .compute_gains(u64::from(self.length_samples), self.length_samples)?;
        let start_ok = (start_out - 1.0).abs() <= DEFAULT_GAIN_EPSILON
            && start_in.abs() <= DEFAULT_GAIN_EPSILON;
        let end_ok =
            end_out.abs() <= DEFAULT_GAIN_EPSILON && (end_in - 1.0).abs() <= DEFAULT_GAIN_EPSILON;
        if !start_ok || !end_ok {
            return Err(PdcRebalanceError::GainComputationInvalid {
                reason: "交叉切换首尾端点未满足连续性约束",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelayLinePlan {
    pub node: NodeId,
    pub old_delay: LatencySamples,
    pub new_delay: LatencySamples,
    pub capacity_samples: u32,
}

impl DelayLinePlan {
    pub fn validate(&self) -> Result<(), PdcRebalanceError> {
        let max_needed = self.old_delay.0.max(self.new_delay.0);
        if max_needed > self.capacity_samples {
            return Err(PdcRebalanceError::DelayExceedsCapacity {
                node: self.node,
                required: max_needed,
                capacity: self.capacity_samples,
            });
        }
        Ok(())
    }

    pub fn requires_crossfade(&self) -> bool {
        self.old_delay != self.new_delay
    }

    pub fn delta_samples(&self) -> u32 {
        self.old_delay.0.abs_diff(self.new_delay.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodePdcState {
    pub node: NodeId,
    pub reported_latency: LatencySamples,
    pub active_delay: LatencySamples,
    pub pending_delay: Option<LatencySamples>,
    pub acked_epoch: Option<EpochId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebalanceTopologySnapshot {
    pub node_latencies: BTreeMap<NodeId, LatencySamples>,
    pub edges: BTreeMap<NodeId, BTreeSet<NodeId>>,
}

impl RebalanceTopologySnapshot {
    pub fn new() -> Self {
        Self {
            node_latencies: BTreeMap::new(),
            edges: BTreeMap::new(),
        }
    }

    pub fn add_node(&mut self, node: NodeId, latency: LatencySamples) {
        self.node_latencies.insert(node, latency);
        self.edges.entry(node).or_default();
    }

    pub fn add_edge(&mut self, from: NodeId, to: NodeId) -> Result<(), PdcRebalanceError> {
        if !self.node_latencies.contains_key(&from) {
            return Err(PdcRebalanceError::InvalidTopologyNode { node: from });
        }
        if !self.node_latencies.contains_key(&to) {
            return Err(PdcRebalanceError::InvalidTopologyNode { node: to });
        }
        self.edges.entry(from).or_default().insert(to);
        Ok(())
    }

    pub fn topological_order(&self) -> Result<Vec<NodeId>, PdcRebalanceError> {
        let mut indegree: BTreeMap<NodeId, usize> = BTreeMap::new();
        for node in self.node_latencies.keys() {
            indegree.insert(*node, 0);
        }
        for targets in self.edges.values() {
            for target in targets {
                let entry = indegree
                    .get_mut(target)
                    .ok_or(PdcRebalanceError::InvalidTopologyNode { node: *target })?;
                *entry = entry.saturating_add(1);
            }
        }
        let mut queue: VecDeque<NodeId> = VecDeque::new();
        for (node, deg) in &indegree {
            if *deg == 0 {
                queue.push_back(*node);
            }
        }
        let mut order: Vec<NodeId> = Vec::with_capacity(self.node_latencies.len());
        while let Some(current) = queue.pop_front() {
            order.push(current);
            if let Some(targets) = self.edges.get(&current) {
                for target in targets {
                    if let Some(deg) = indegree.get_mut(target) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            queue.push_back(*target);
                        }
                    }
                }
            }
        }
        if order.len() != self.node_latencies.len() {
            return Err(PdcRebalanceError::CyclicDependency {
                node_count: self.node_latencies.len(),
                sorted_count: order.len(),
            });
        }
        Ok(order)
    }

    pub fn compute_compensation(
        &self,
        max_delay_samples: u32,
    ) -> Result<PdcCompensationPlan, PdcRebalanceError> {
        if self.node_latencies.is_empty() {
            return Err(PdcRebalanceError::EmptyParticipantSet);
        }
        let order = self.topological_order()?;
        let mut incoming: BTreeMap<NodeId, BTreeSet<NodeId>> = BTreeMap::new();
        for node in &order {
            incoming.insert(*node, BTreeSet::new());
        }
        for (from, targets) in &self.edges {
            for target in targets {
                incoming.entry(*target).or_default().insert(*from);
            }
        }
        let mut arrival_latency: BTreeMap<NodeId, u32> = BTreeMap::new();
        let mut compensation_delays: BTreeMap<NodeId, LatencySamples> = BTreeMap::new();
        let mut total_exit_latency: BTreeMap<NodeId, u32> = BTreeMap::new();

        for node in &order {
            let self_lat = self
                .node_latencies
                .get(node)
                .map(|v| v.0)
                .ok_or(PdcRebalanceError::InvalidTopologyNode { node: *node })?;
            let max_in = incoming
                .get(node)
                .into_iter()
                .flatten()
                .filter_map(|src| total_exit_latency.get(src).copied())
                .max()
                .unwrap_or(0);
            arrival_latency.insert(*node, max_in);
            let exit = max_in.saturating_add(self_lat);
            total_exit_latency.insert(*node, exit);
        }

        let max_chain_latency = total_exit_latency.values().copied().max().unwrap_or(0);
        for node in &order {
            let self_lat = self
                .node_latencies
                .get(node)
                .map(|v| v.0)
                .ok_or(PdcRebalanceError::InvalidTopologyNode { node: *node })?;
            let has_outgoing = self.edges.get(node).is_some_and(|s| !s.is_empty());
            let target_exit = if has_outgoing {
                let min_next_arrival = self
                    .edges
                    .get(node)
                    .into_iter()
                    .flatten()
                    .filter_map(|dst| arrival_latency.get(dst).copied())
                    .max()
                    .unwrap_or(max_chain_latency);
                min_next_arrival
            } else {
                max_chain_latency
            };
            let own_arrival = arrival_latency.get(node).copied().unwrap_or(0);
            let raw_exit = own_arrival.saturating_add(self_lat);
            let comp = target_exit.saturating_sub(raw_exit);
            if comp > max_delay_samples {
                return Err(PdcRebalanceError::DelayExceedsCapacity {
                    node: *node,
                    required: comp,
                    capacity: max_delay_samples,
                });
            }
            compensation_delays.insert(*node, LatencySamples(comp));
        }

        Ok(PdcCompensationPlan {
            max_chain_latency: LatencySamples(max_chain_latency),
            compensation_delays,
            topological_order: order,
        })
    }
}

impl Default for RebalanceTopologySnapshot {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcCompensationPlan {
    pub max_chain_latency: LatencySamples,
    pub compensation_delays: BTreeMap<NodeId, LatencySamples>,
    pub topological_order: Vec<NodeId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebalancePhase {
    Idle,
    Staged,
    BarrierWait,
    Crossfading,
    Committed,
    RolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpochBarrierState {
    pub epoch: EpochId,
    pub expected_nodes: BTreeSet<NodeId>,
    pub acknowledged_nodes: BTreeSet<NodeId>,
    pub deadline_frame: u64,
}

impl EpochBarrierState {
    pub fn new(
        epoch: EpochId,
        expected_nodes: BTreeSet<NodeId>,
        deadline_frame: u64,
    ) -> Result<Self, PdcRebalanceError> {
        if expected_nodes.is_empty() {
            return Err(PdcRebalanceError::EmptyParticipantSet);
        }
        Ok(Self {
            epoch,
            expected_nodes,
            acknowledged_nodes: BTreeSet::new(),
            deadline_frame,
        })
    }

    pub fn acknowledge(&mut self, epoch: EpochId, node: NodeId) -> Result<bool, PdcRebalanceError> {
        if epoch != self.epoch {
            return Err(PdcRebalanceError::SnapshotMismatch {
                expected_epoch: self.epoch,
                actual_epoch: epoch,
            });
        }
        if !self.expected_nodes.contains(&node) {
            return Err(PdcRebalanceError::UnknownParticipant { node });
        }
        self.acknowledged_nodes.insert(node);
        Ok(self.is_satisfied())
    }

    pub fn is_satisfied(&self) -> bool {
        self.acknowledged_nodes.len() == self.expected_nodes.len()
            && self.expected_nodes.is_subset(&self.acknowledged_nodes)
    }

    pub fn missing_nodes(&self) -> BTreeSet<NodeId> {
        self.expected_nodes
            .difference(&self.acknowledged_nodes)
            .copied()
            .collect()
    }

    pub fn is_timed_out(&self, current_frame: u64) -> bool {
        !self.is_satisfied() && current_frame > self.deadline_frame
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcRebalanceConfig {
    pub sample_rate_hz: u32,
    pub max_delay_samples: u32,
    pub crossfade_samples: u32,
    pub crossfade_curve: CrossfadeCurve,
    pub barrier_timeout_frames: u64,
}

impl PdcRebalanceConfig {
    pub fn validate(&self) -> Result<(), PdcRebalanceError> {
        if self.sample_rate_hz == 0 {
            return Err(PdcRebalanceError::SampleRateInvalid {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.max_delay_samples == 0 {
            return Err(PdcRebalanceError::InvalidMaxDelay {
                max_delay_samples: self.max_delay_samples,
            });
        }
        if self.crossfade_samples < MIN_CROSSFADE_SAMPLES
            || self.crossfade_samples > MAX_CROSSFADE_SAMPLES
        {
            return Err(PdcRebalanceError::InvalidCrossfadeLength {
                length: self.crossfade_samples,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebalanceAuditEntry {
    pub epoch: EpochId,
    pub start_frame: u64,
    pub end_frame: u64,
    pub outcome: RebalancePhase,
    pub max_chain_latency: LatencySamples,
    pub crossfade_samples: u32,
    pub affected_nodes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdcRebalanceError {
    InvalidMaxDelay {
        max_delay_samples: u32,
    },
    InvalidCrossfadeLength {
        length: u32,
    },
    InvalidTopologyNode {
        node: NodeId,
    },
    CyclicDependency {
        node_count: usize,
        sorted_count: usize,
    },
    EpochNotMonotonic {
        current: EpochId,
        attempted: EpochId,
    },
    InvalidPhaseTransition {
        from: RebalancePhase,
        to: RebalancePhase,
    },
    UnknownParticipant {
        node: NodeId,
    },
    BarrierIncomplete {
        missing_count: usize,
    },
    BarrierTimedOut {
        epoch: EpochId,
        current_frame: u64,
        deadline_frame: u64,
    },
    DelayExceedsCapacity {
        node: NodeId,
        required: u32,
        capacity: u32,
    },
    FrameOutOfOrder {
        last_frame: u64,
        attempted_frame: u64,
    },
    SampleRateInvalid {
        sample_rate_hz: u32,
    },
    EmptyParticipantSet,
    GainComputationInvalid {
        reason: &'static str,
    },
    SnapshotMismatch {
        expected_epoch: EpochId,
        actual_epoch: EpochId,
    },
}

impl fmt::Display for PdcRebalanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMaxDelay { max_delay_samples } => {
                write!(f, "最大延迟补偿容量无效：{} 采样点", max_delay_samples)
            }
            Self::InvalidCrossfadeLength { length } => {
                write!(
                    f,
                    "交叉切换窗口长度无效：{} 采样点（允许范围 {}..={}）",
                    length, MIN_CROSSFADE_SAMPLES, MAX_CROSSFADE_SAMPLES
                )
            }
            Self::InvalidTopologyNode { node } => {
                write!(f, "拓扑快照引用了未注册的节点：{}", node.0)
            }
            Self::CyclicDependency {
                node_count,
                sorted_count,
            } => {
                write!(
                    f,
                    "音频拓扑存在环状依赖：总节点 {}，完成拓扑排序 {}",
                    node_count, sorted_count
                )
            }
            Self::EpochNotMonotonic { current, attempted } => {
                write!(
                    f,
                    "重平衡纪元必须严格递增：当前 {}，尝试 {}",
                    current.0, attempted.0
                )
            }
            Self::InvalidPhaseTransition { from, to } => {
                write!(f, "非法的重平衡状态转移：{:?} -> {:?}", from, to)
            }
            Self::UnknownParticipant { node } => {
                write!(f, "未知的纪元屏障参与节点：{}", node.0)
            }
            Self::BarrierIncomplete { missing_count } => {
                write!(f, "纪元屏障尚未对齐，仍缺少 {} 个节点确认", missing_count)
            }
            Self::BarrierTimedOut {
                epoch,
                current_frame,
                deadline_frame,
            } => {
                write!(
                    f,
                    "纪元 {} 屏障超时：当前帧 {} 超过截止帧 {}",
                    epoch.0, current_frame, deadline_frame
                )
            }
            Self::DelayExceedsCapacity {
                node,
                required,
                capacity,
            } => {
                write!(
                    f,
                    "节点 {} 延迟补偿 {} 超出预分配缓冲上限 {}",
                    node.0, required, capacity
                )
            }
            Self::FrameOutOfOrder {
                last_frame,
                attempted_frame,
            } => {
                write!(
                    f,
                    "音频帧时钟倒退：上一帧 {}，当前尝试帧 {}",
                    last_frame, attempted_frame
                )
            }
            Self::SampleRateInvalid { sample_rate_hz } => {
                write!(f, "采样率配置无效：{} Hz", sample_rate_hz)
            }
            Self::EmptyParticipantSet => write!(f, "重平衡参与节点集合不能为空"),
            Self::GainComputationInvalid { reason } => {
                write!(f, "交叉切换增益计算失败：{}", reason)
            }
            Self::SnapshotMismatch {
                expected_epoch,
                actual_epoch,
            } => {
                write!(
                    f,
                    "纪元编号不匹配：期望 {}，实际 {}",
                    expected_epoch.0, actual_epoch.0
                )
            }
        }
    }
}

impl std::error::Error for PdcRebalanceError {}

#[derive(Debug, Clone)]
pub struct PdcRebalanceCoordinator {
    config: PdcRebalanceConfig,
    current_epoch: EpochId,
    phase: RebalancePhase,
    last_frame: u64,
    epoch_start_frame: u64,
    nodes: BTreeMap<NodeId, NodePdcState>,
    active_plan: Option<PdcCompensationPlan>,
    barrier: Option<EpochBarrierState>,
    crossfade: Option<CrossfadePlan>,
    audit_log: Vec<RebalanceAuditEntry>,
}

impl PdcRebalanceCoordinator {
    pub fn new(config: PdcRebalanceConfig) -> Result<Self, PdcRebalanceError> {
        config.validate()?;
        Ok(Self {
            config,
            current_epoch: EpochId(0),
            phase: RebalancePhase::Idle,
            last_frame: 0,
            epoch_start_frame: 0,
            nodes: BTreeMap::new(),
            active_plan: None,
            barrier: None,
            crossfade: None,
            audit_log: Vec::new(),
        })
    }

    pub fn current_epoch(&self) -> EpochId {
        self.current_epoch
    }

    pub fn phase(&self) -> RebalancePhase {
        self.phase
    }

    pub fn config(&self) -> &PdcRebalanceConfig {
        &self.config
    }

    pub fn audit_log(&self) -> &[RebalanceAuditEntry] {
        &self.audit_log
    }

    pub fn active_delay(&self, node: NodeId) -> Option<LatencySamples> {
        self.nodes.get(&node).map(|s| s.active_delay)
    }

    pub fn barrier_state(&self) -> Option<&EpochBarrierState> {
        self.barrier.as_ref()
    }

    pub fn crossfade_plan(&self) -> Option<&CrossfadePlan> {
        self.crossfade.as_ref()
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    fn advance_frame(&mut self, frame: u64) -> Result<(), PdcRebalanceError> {
        if frame < self.last_frame {
            return Err(PdcRebalanceError::FrameOutOfOrder {
                last_frame: self.last_frame,
                attempted_frame: frame,
            });
        }
        self.last_frame = frame;
        Ok(())
    }

    fn push_audit(&mut self, entry: RebalanceAuditEntry) {
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            self.audit_log.remove(0);
        }
        self.audit_log.push(entry);
    }

    pub fn stage_epoch(
        &mut self,
        epoch: EpochId,
        snapshot: &RebalanceTopologySnapshot,
        start_frame: u64,
    ) -> Result<PdcCompensationPlan, PdcRebalanceError> {
        if !matches!(
            self.phase,
            RebalancePhase::Idle | RebalancePhase::Committed | RebalancePhase::RolledBack
        ) {
            return Err(PdcRebalanceError::InvalidPhaseTransition {
                from: self.phase,
                to: RebalancePhase::Staged,
            });
        }
        if epoch.0 <= self.current_epoch.0 {
            return Err(PdcRebalanceError::EpochNotMonotonic {
                current: self.current_epoch,
                attempted: epoch,
            });
        }
        self.advance_frame(start_frame)?;
        let plan = snapshot.compute_compensation(self.config.max_delay_samples)?;
        for (node, latency) in &snapshot.node_latencies {
            let pending = plan.compensation_delays.get(node).copied();
            self.nodes
                .entry(*node)
                .and_modify(|state| {
                    state.reported_latency = *latency;
                    state.pending_delay = pending;
                    state.acked_epoch = None;
                })
                .or_insert_with(|| NodePdcState {
                    node: *node,
                    reported_latency: *latency,
                    active_delay: LatencySamples(0),
                    pending_delay: pending,
                    acked_epoch: None,
                });
        }
        self.current_epoch = epoch;
        self.epoch_start_frame = start_frame;
        self.active_plan = Some(plan.clone());
        self.barrier = None;
        self.crossfade = None;
        self.phase = RebalancePhase::Staged;
        Ok(plan)
    }

    pub fn enter_barrier(&mut self, current_frame: u64) -> Result<(), PdcRebalanceError> {
        if self.phase != RebalancePhase::Staged {
            return Err(PdcRebalanceError::InvalidPhaseTransition {
                from: self.phase,
                to: RebalancePhase::BarrierWait,
            });
        }
        self.advance_frame(current_frame)?;
        let plan = self
            .active_plan
            .as_ref()
            .ok_or(PdcRebalanceError::EmptyParticipantSet)?;
        let expected: BTreeSet<NodeId> = plan.compensation_delays.keys().copied().collect();
        let deadline = current_frame.saturating_add(self.config.barrier_timeout_frames);
        let barrier = EpochBarrierState::new(self.current_epoch, expected, deadline)?;
        self.barrier = Some(barrier);
        self.phase = RebalancePhase::BarrierWait;
        Ok(())
    }

    pub fn acknowledge_node(
        &mut self,
        epoch: EpochId,
        node: NodeId,
        current_frame: u64,
    ) -> Result<bool, PdcRebalanceError> {
        if self.phase != RebalancePhase::BarrierWait {
            return Err(PdcRebalanceError::InvalidPhaseTransition {
                from: self.phase,
                to: RebalancePhase::BarrierWait,
            });
        }
        self.advance_frame(current_frame)?;
        let barrier = self
            .barrier
            .as_mut()
            .ok_or(PdcRebalanceError::EmptyParticipantSet)?;
        if barrier.is_timed_out(current_frame) {
            return Err(PdcRebalanceError::BarrierTimedOut {
                epoch: barrier.epoch,
                current_frame,
                deadline_frame: barrier.deadline_frame,
            });
        }
        let satisfied = barrier.acknowledge(epoch, node)?;
        if let Some(state) = self.nodes.get_mut(&node) {
            state.acked_epoch = Some(epoch);
        }
        Ok(satisfied)
    }

    pub fn check_barrier_timeout(&mut self, current_frame: u64) -> Result<bool, PdcRebalanceError> {
        if self.phase != RebalancePhase::BarrierWait {
            return Err(PdcRebalanceError::InvalidPhaseTransition {
                from: self.phase,
                to: RebalancePhase::RolledBack,
            });
        }
        self.advance_frame(current_frame)?;
        let timed_out = self
            .barrier
            .as_ref()
            .is_some_and(|b| b.is_timed_out(current_frame));
        Ok(timed_out)
    }

    pub fn begin_crossfade(
        &mut self,
        current_frame: u64,
    ) -> Result<CrossfadePlan, PdcRebalanceError> {
        if self.phase != RebalancePhase::BarrierWait {
            return Err(PdcRebalanceError::InvalidPhaseTransition {
                from: self.phase,
                to: RebalancePhase::Crossfading,
            });
        }
        self.advance_frame(current_frame)?;
        let barrier = self
            .barrier
            .as_ref()
            .ok_or(PdcRebalanceError::EmptyParticipantSet)?;
        if barrier.is_timed_out(current_frame) {
            return Err(PdcRebalanceError::BarrierTimedOut {
                epoch: barrier.epoch,
                current_frame,
                deadline_frame: barrier.deadline_frame,
            });
        }
        if !barrier.is_satisfied() {
            return Err(PdcRebalanceError::BarrierIncomplete {
                missing_count: barrier.missing_nodes().len(),
            });
        }
        self.verify_zero_allocation_invariants()?;
        let cf = CrossfadePlan::new(
            self.config.crossfade_curve,
            self.config.crossfade_samples,
            current_frame,
        )?;
        cf.verify_boundary_continuity()?;
        self.crossfade = Some(cf.clone());
        self.phase = RebalancePhase::Crossfading;
        Ok(cf)
    }

    pub fn advance_crossfade_block(
        &mut self,
        block_frames: u64,
    ) -> Result<RebalancePhase, PdcRebalanceError> {
        if self.phase != RebalancePhase::Crossfading {
            return Err(PdcRebalanceError::InvalidPhaseTransition {
                from: self.phase,
                to: RebalancePhase::Committed,
            });
        }
        self.last_frame = self.last_frame.saturating_add(block_frames);
        let done = {
            let cf = self
                .crossfade
                .as_mut()
                .ok_or(PdcRebalanceError::GainComputationInvalid {
                    reason: "缺少活跃的交叉切换计划",
                })?;
            cf.advance(block_frames);
            cf.is_complete()
        };
        if done {
            let mut affected = 0usize;
            if let Some(plan) = &self.active_plan {
                for (node, new_delay) in &plan.compensation_delays {
                    if let Some(state) = self.nodes.get_mut(node) {
                        if state.active_delay != *new_delay {
                            affected = affected.saturating_add(1);
                        }
                        state.active_delay = *new_delay;
                        state.pending_delay = None;
                    }
                }
                self.push_audit(RebalanceAuditEntry {
                    epoch: self.current_epoch,
                    start_frame: self.epoch_start_frame,
                    end_frame: self.last_frame,
                    outcome: RebalancePhase::Committed,
                    max_chain_latency: plan.max_chain_latency,
                    crossfade_samples: self.config.crossfade_samples,
                    affected_nodes: affected,
                });
            }
            self.phase = RebalancePhase::Committed;
        }
        Ok(self.phase)
    }

    pub fn rollback(
        &mut self,
        epoch: EpochId,
        current_frame: u64,
    ) -> Result<(), PdcRebalanceError> {
        if epoch != self.current_epoch {
            return Err(PdcRebalanceError::SnapshotMismatch {
                expected_epoch: self.current_epoch,
                actual_epoch: epoch,
            });
        }
        if !matches!(
            self.phase,
            RebalancePhase::Staged | RebalancePhase::BarrierWait | RebalancePhase::Crossfading
        ) {
            return Err(PdcRebalanceError::InvalidPhaseTransition {
                from: self.phase,
                to: RebalancePhase::RolledBack,
            });
        }
        self.advance_frame(current_frame)?;
        let affected = self
            .nodes
            .values()
            .filter(|s| s.pending_delay.is_some())
            .count();
        for state in self.nodes.values_mut() {
            state.pending_delay = None;
            state.acked_epoch = None;
        }
        let max_chain = self
            .active_plan
            .as_ref()
            .map(|p| p.max_chain_latency)
            .unwrap_or(LatencySamples(0));
        self.push_audit(RebalanceAuditEntry {
            epoch: self.current_epoch,
            start_frame: self.epoch_start_frame,
            end_frame: current_frame,
            outcome: RebalancePhase::RolledBack,
            max_chain_latency: max_chain,
            crossfade_samples: self.config.crossfade_samples,
            affected_nodes: affected,
        });
        self.barrier = None;
        self.crossfade = None;
        self.phase = RebalancePhase::RolledBack;
        Ok(())
    }

    pub fn verify_zero_allocation_invariants(&self) -> Result<(), PdcRebalanceError> {
        for state in self.nodes.values() {
            let plan = DelayLinePlan {
                node: state.node,
                old_delay: state.active_delay,
                new_delay: state.pending_delay.unwrap_or(state.active_delay),
                capacity_samples: self.config.max_delay_samples,
            };
            plan.validate()?;
        }
        Ok(())
    }

    pub fn mix_crossfade_sample(
        &self,
        old_sample: f64,
        new_sample: f64,
        position: u64,
    ) -> Result<f64, PdcRebalanceError> {
        let cf = self
            .crossfade
            .as_ref()
            .ok_or(PdcRebalanceError::InvalidPhaseTransition {
                from: self.phase,
                to: RebalancePhase::Crossfading,
            })?;
        cf.mix_sample(old_sample, new_sample, position)
    }
}

pub fn estimate_effective_crossfade_ms(
    sample_rate_hz: u32,
    crossfade_samples: u32,
) -> Result<f64, PdcRebalanceError> {
    if sample_rate_hz == 0 {
        return Err(PdcRebalanceError::SampleRateInvalid { sample_rate_hz });
    }
    if crossfade_samples < MIN_CROSSFADE_SAMPLES || crossfade_samples > MAX_CROSSFADE_SAMPLES {
        return Err(PdcRebalanceError::InvalidCrossfadeLength {
            length: crossfade_samples,
        });
    }
    Ok((f64::from(crossfade_samples) * 1000.0) / f64::from(sample_rate_hz))
}

pub fn plan_adaptive_crossfade_samples(
    sample_rate_hz: u32,
    delta_latency: u32,
    min_samples: u32,
    max_samples: u32,
) -> Result<u32, PdcRebalanceError> {
    if sample_rate_hz == 0 {
        return Err(PdcRebalanceError::SampleRateInvalid { sample_rate_hz });
    }
    if min_samples < MIN_CROSSFADE_SAMPLES
        || max_samples > MAX_CROSSFADE_SAMPLES
        || min_samples > max_samples
    {
        return Err(PdcRebalanceError::InvalidCrossfadeLength {
            length: min_samples,
        });
    }
    let scaled = delta_latency.max(sample_rate_hz / 500);
    Ok(scaled.clamp(min_samples, max_samples))
}
