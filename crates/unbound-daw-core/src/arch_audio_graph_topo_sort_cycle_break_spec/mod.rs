use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct NodeId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct EdgeId(pub u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NodeKind {
    Input,
    Track,
    Bus,
    Send,
    Effect,
    Master,
    Output,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FeedbackPolicy {
    RejectCycle,
    BreakWithBlockDelay,
    BreakWithMinDelay,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TieBreakStrategy {
    ByNodeId,
    ByPriorityDescThenNodeId,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AudioNode {
    pub id: NodeId,
    pub name: String,
    pub kind: NodeKind,
    pub priority: u32,
    pub processing_latency_samples: u64,
    pub bypassed: bool,
}

impl AudioNode {
    pub fn effective_latency_samples(&self) -> u64 {
        if self.bypassed {
            0
        } else {
            self.processing_latency_samples
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AudioEdge {
    pub id: EdgeId,
    pub from: NodeId,
    pub to: NodeId,
    pub gain_millidb: i32,
    pub weight: u32,
    pub allow_feedback_break: bool,
    pub explicit_feedback: bool,
    pub extra_delay_samples: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GraphConfig {
    pub sample_rate_hz: u32,
    pub block_size_samples: u32,
    pub max_nodes: usize,
    pub max_edges: usize,
    pub max_feedback_breaks: usize,
    pub max_total_latency_samples: u64,
    pub feedback_policy: FeedbackPolicy,
    pub tie_break: TieBreakStrategy,
}

impl Default for GraphConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            block_size_samples: 256,
            max_nodes: 4_096,
            max_edges: 16_384,
            max_feedback_breaks: 64,
            max_total_latency_samples: 960_000,
            feedback_policy: FeedbackPolicy::BreakWithBlockDelay,
            tie_break: TieBreakStrategy::ByPriorityDescThenNodeId,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GraphError {
    InvalidConfig(String),
    DuplicateNode(NodeId),
    DuplicateEdge(EdgeId),
    MissingNode { edge_id: EdgeId, node_id: NodeId },
    SelfLoopNotAllowed(EdgeId),
    LimitExceeded(String),
    CycleDetected(Vec<NodeId>),
    NoBreakableEdge(Vec<NodeId>),
    FeedbackBreakLimitExceeded { actual: usize, max: usize },
    LatencyLimitExceeded { actual: u64, max: u64 },
    InvalidSchedule(String),
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "图配置无效：{msg}"),
            Self::DuplicateNode(id) => write!(f, "节点编号重复：{}", id.0),
            Self::DuplicateEdge(id) => write!(f, "连线编号重复：{}", id.0),
            Self::MissingNode { edge_id, node_id } => {
                write!(f, "连线 {} 引用的节点 {} 不存在", edge_id.0, node_id.0)
            }
            Self::SelfLoopNotAllowed(id) => write!(f, "连线 {} 形成自环且当前策略禁止断环", id.0),
            Self::LimitExceeded(msg) => write!(f, "超出图规模上限：{msg}"),
            Self::CycleDetected(nodes) => {
                let ids: Vec<String> = nodes.iter().map(|n| n.0.to_string()).collect();
                write!(f, "检测到反馈环路，涉及节点：[{}]", ids.join(", "))
            }
            Self::NoBreakableEdge(nodes) => {
                let ids: Vec<String> = nodes.iter().map(|n| n.0.to_string()).collect();
                write!(
                    f,
                    "反馈环路中没有允许断开的连线，涉及节点：[{}]",
                    ids.join(", ")
                )
            }
            Self::FeedbackBreakLimitExceeded { actual, max } => {
                write!(f, "反馈断环数量超过上限：当前 {actual}，上限 {max}")
            }
            Self::LatencyLimitExceeded { actual, max } => {
                write!(f, "总路径延迟超过上限：当前 {actual} 采样，上限 {max} 采样")
            }
            Self::InvalidSchedule(msg) => write!(f, "调度结果校验失败：{msg}"),
        }
    }
}

impl std::error::Error for GraphError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BrokenFeedbackEdge {
    pub edge_id: EdgeId,
    pub from: NodeId,
    pub to: NodeId,
    pub inserted_delay_samples: u64,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompensationEntry {
    pub node_id: NodeId,
    pub intrinsic_latency_samples: u64,
    pub arrival_latency_samples: u64,
    pub exit_latency_samples: u64,
    pub max_branch_pdc_samples: u64,
    pub sink_alignment_samples: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParallelStage {
    pub level: usize,
    pub nodes: Vec<NodeId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TopoSchedule {
    pub execution_order: Vec<NodeId>,
    pub stages: Vec<ParallelStage>,
    pub active_edges: Vec<EdgeId>,
    pub broken_edges: Vec<BrokenFeedbackEdge>,
    pub compensation: BTreeMap<NodeId, CompensationEntry>,
    pub branch_pdc_samples: BTreeMap<EdgeId, u64>,
    pub total_path_latency_samples: u64,
    pub max_feedback_delay_samples: u64,
    pub has_cycles_broken: bool,
    pub fingerprint: u64,
}

#[derive(Clone, Debug)]
pub struct AudioRoutingGraph {
    config: GraphConfig,
    nodes: BTreeMap<NodeId, AudioNode>,
    edges: BTreeMap<EdgeId, AudioEdge>,
}

struct TarjanFrame {
    node: NodeId,
    next_idx: usize,
    neighbors: Vec<NodeId>,
}

impl AudioRoutingGraph {
    pub fn new(config: GraphConfig) -> Result<Self, GraphError> {
        Self::validate_config(&config)?;
        Ok(Self {
            config,
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
        })
    }

    pub fn validate_config(config: &GraphConfig) -> Result<(), GraphError> {
        if config.sample_rate_hz == 0 {
            return Err(GraphError::InvalidConfig("采样率必须大于 0".to_string()));
        }
        if config.block_size_samples == 0 {
            return Err(GraphError::InvalidConfig("块大小必须大于 0".to_string()));
        }
        if config.max_nodes == 0 {
            return Err(GraphError::InvalidConfig(
                "最大节点数必须大于 0".to_string(),
            ));
        }
        if config.max_edges == 0 {
            return Err(GraphError::InvalidConfig(
                "最大连线数必须大于 0".to_string(),
            ));
        }
        Ok(())
    }

    pub fn config(&self) -> &GraphConfig {
        &self.config
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn node(&self, id: NodeId) -> Option<&AudioNode> {
        self.nodes.get(&id)
    }

    pub fn edge(&self, id: EdgeId) -> Option<&AudioEdge> {
        self.edges.get(&id)
    }

    pub fn add_node(&mut self, node: AudioNode) -> Result<(), GraphError> {
        if self.nodes.len() >= self.config.max_nodes {
            return Err(GraphError::LimitExceeded(format!(
                "节点数已达上限 {}",
                self.config.max_nodes
            )));
        }
        if self.nodes.contains_key(&node.id) {
            return Err(GraphError::DuplicateNode(node.id));
        }
        self.nodes.insert(node.id, node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: AudioEdge) -> Result<(), GraphError> {
        if self.edges.len() >= self.config.max_edges {
            return Err(GraphError::LimitExceeded(format!(
                "连线数已达上限 {}",
                self.config.max_edges
            )));
        }
        if self.edges.contains_key(&edge.id) {
            return Err(GraphError::DuplicateEdge(edge.id));
        }
        if !self.nodes.contains_key(&edge.from) {
            return Err(GraphError::MissingNode {
                edge_id: edge.id,
                node_id: edge.from,
            });
        }
        if !self.nodes.contains_key(&edge.to) {
            return Err(GraphError::MissingNode {
                edge_id: edge.id,
                node_id: edge.to,
            });
        }
        self.edges.insert(edge.id, edge);
        Ok(())
    }

    pub fn remove_edge(&mut self, id: EdgeId) -> bool {
        self.edges.remove(&id).is_some()
    }

    pub fn remove_node(&mut self, id: NodeId) -> bool {
        if self.nodes.remove(&id).is_none() {
            return false;
        }
        self.edges
            .retain(|_, edge| edge.from != id && edge.to != id);
        true
    }

    pub fn find_sccs(&self) -> Vec<Vec<NodeId>> {
        let active_ids: BTreeSet<EdgeId> = self.edges.keys().copied().collect();
        self.find_sccs_for_edges(&active_ids)
    }

    pub fn is_dag(&self) -> bool {
        let active_ids: BTreeSet<EdgeId> = self.edges.keys().copied().collect();
        for edge_id in &active_ids {
            if let Some(edge) = self.edges.get(edge_id)
                && edge.from == edge.to
            {
                return false;
            }
        }
        self.find_sccs_for_edges(&active_ids)
            .into_iter()
            .all(|scc| scc.len() <= 1)
    }

    pub fn compile_schedule(&self) -> Result<TopoSchedule, GraphError> {
        Self::validate_config(&self.config)?;

        let mut active_ids: BTreeSet<EdgeId> = self.edges.keys().copied().collect();
        let mut broken_edges: Vec<BrokenFeedbackEdge> = Vec::new();

        self.break_explicit_feedback_edges(&mut active_ids, &mut broken_edges)?;
        self.break_self_loops(&mut active_ids, &mut broken_edges)?;

        loop {
            let sccs = self.find_sccs_for_edges(&active_ids);
            let Some(cycle_nodes) = sccs.into_iter().find(|scc| scc.len() > 1) else {
                break;
            };

            if self.config.feedback_policy == FeedbackPolicy::RejectCycle {
                return Err(GraphError::CycleDetected(cycle_nodes));
            }

            let chosen = self.pick_break_edge(&active_ids, &cycle_nodes)?;
            if broken_edges.len() >= self.config.max_feedback_breaks {
                return Err(GraphError::FeedbackBreakLimitExceeded {
                    actual: broken_edges.len() + 1,
                    max: self.config.max_feedback_breaks,
                });
            }

            active_ids.remove(&chosen.id);
            let delay = self.compute_break_delay(chosen);
            let reason = if chosen.explicit_feedback {
                "显式反馈连线断环补偿".to_string()
            } else {
                "反馈环路自动断环补偿".to_string()
            };
            broken_edges.push(BrokenFeedbackEdge {
                edge_id: chosen.id,
                from: chosen.from,
                to: chosen.to,
                inserted_delay_samples: delay,
                reason,
            });
        }

        let (execution_order, stages) = self.kahn_sort(&active_ids)?;
        let (compensation, branch_pdc_samples, total_path_latency_samples) =
            self.compute_compensation(&active_ids, &execution_order)?;

        if total_path_latency_samples > self.config.max_total_latency_samples {
            return Err(GraphError::LatencyLimitExceeded {
                actual: total_path_latency_samples,
                max: self.config.max_total_latency_samples,
            });
        }

        let max_feedback_delay_samples = broken_edges
            .iter()
            .map(|e| e.inserted_delay_samples)
            .max()
            .unwrap_or(0);
        let has_cycles_broken = !broken_edges.is_empty();
        let active_edges: Vec<EdgeId> = active_ids.into_iter().collect();
        let fingerprint = compute_fingerprint(
            &execution_order,
            &active_edges,
            &broken_edges,
            total_path_latency_samples,
        );

        Ok(TopoSchedule {
            execution_order,
            stages,
            active_edges,
            broken_edges,
            compensation,
            branch_pdc_samples,
            total_path_latency_samples,
            max_feedback_delay_samples,
            has_cycles_broken,
            fingerprint,
        })
    }

    pub fn verify_schedule(&self, schedule: &TopoSchedule) -> Result<(), GraphError> {
        if schedule.execution_order.len() != self.nodes.len() {
            return Err(GraphError::InvalidSchedule(format!(
                "执行顺序节点数不匹配：期望 {}，实际 {}",
                self.nodes.len(),
                schedule.execution_order.len()
            )));
        }

        let mut positions: BTreeMap<NodeId, usize> = BTreeMap::new();
        for (idx, &node_id) in schedule.execution_order.iter().enumerate() {
            if !self.nodes.contains_key(&node_id) {
                return Err(GraphError::InvalidSchedule(format!(
                    "执行顺序包含未知节点：{}",
                    node_id.0
                )));
            }
            if positions.insert(node_id, idx).is_some() {
                return Err(GraphError::InvalidSchedule(format!(
                    "执行顺序包含重复节点：{}",
                    node_id.0
                )));
            }
        }

        for &edge_id in &schedule.active_edges {
            let Some(edge) = self.edges.get(&edge_id) else {
                return Err(GraphError::InvalidSchedule(format!(
                    "活动连线不存在：{}",
                    edge_id.0
                )));
            };
            let (Some(&from_pos), Some(&to_pos)) =
                (positions.get(&edge.from), positions.get(&edge.to))
            else {
                return Err(GraphError::InvalidSchedule(format!(
                    "活动连线端点缺失：{}",
                    edge_id.0
                )));
            };
            if from_pos >= to_pos {
                return Err(GraphError::InvalidSchedule(format!(
                    "活动连线 {} 违反拓扑顺序：{} -> {}",
                    edge_id.0, edge.from.0, edge.to.0
                )));
            }
        }

        for broken in &schedule.broken_edges {
            if broken.inserted_delay_samples == 0 {
                return Err(GraphError::InvalidSchedule(format!(
                    "断环连线 {} 的补偿延迟必须大于 0",
                    broken.edge_id.0
                )));
            }
        }

        Ok(())
    }

    fn compute_break_delay(&self, edge: &AudioEdge) -> u64 {
        match self.config.feedback_policy {
            FeedbackPolicy::RejectCycle => 0,
            FeedbackPolicy::BreakWithBlockDelay => {
                u64::from(self.config.block_size_samples).max(edge.extra_delay_samples)
            }
            FeedbackPolicy::BreakWithMinDelay => 1u64.max(edge.extra_delay_samples),
        }
    }

    fn break_explicit_feedback_edges(
        &self,
        active_ids: &mut BTreeSet<EdgeId>,
        broken_edges: &mut Vec<BrokenFeedbackEdge>,
    ) -> Result<(), GraphError> {
        if self.config.feedback_policy == FeedbackPolicy::RejectCycle {
            return Ok(());
        }
        let explicit_ids: Vec<EdgeId> = active_ids
            .iter()
            .copied()
            .filter(|id| {
                self.edges
                    .get(id)
                    .is_some_and(|e| e.explicit_feedback && e.allow_feedback_break)
            })
            .collect();

        for id in explicit_ids {
            let Some(edge) = self.edges.get(&id) else {
                continue;
            };
            if broken_edges.len() >= self.config.max_feedback_breaks {
                return Err(GraphError::FeedbackBreakLimitExceeded {
                    actual: broken_edges.len() + 1,
                    max: self.config.max_feedback_breaks,
                });
            }
            active_ids.remove(&id);
            broken_edges.push(BrokenFeedbackEdge {
                edge_id: edge.id,
                from: edge.from,
                to: edge.to,
                inserted_delay_samples: self.compute_break_delay(edge),
                reason: "显式反馈连线预断环补偿".to_string(),
            });
        }
        Ok(())
    }

    fn break_self_loops(
        &self,
        active_ids: &mut BTreeSet<EdgeId>,
        broken_edges: &mut Vec<BrokenFeedbackEdge>,
    ) -> Result<(), GraphError> {
        let self_loop_ids: Vec<EdgeId> = active_ids
            .iter()
            .copied()
            .filter(|id| self.edges.get(id).is_some_and(|e| e.from == e.to))
            .collect();

        for id in self_loop_ids {
            let Some(edge) = self.edges.get(&id) else {
                continue;
            };
            if self.config.feedback_policy == FeedbackPolicy::RejectCycle
                || !edge.allow_feedback_break
            {
                return Err(GraphError::SelfLoopNotAllowed(edge.id));
            }
            if broken_edges.len() >= self.config.max_feedback_breaks {
                return Err(GraphError::FeedbackBreakLimitExceeded {
                    actual: broken_edges.len() + 1,
                    max: self.config.max_feedback_breaks,
                });
            }
            active_ids.remove(&id);
            broken_edges.push(BrokenFeedbackEdge {
                edge_id: edge.id,
                from: edge.from,
                to: edge.to,
                inserted_delay_samples: self.compute_break_delay(edge),
                reason: "自环反馈断环补偿".to_string(),
            });
        }
        Ok(())
    }

    fn pick_break_edge(
        &self,
        active_ids: &BTreeSet<EdgeId>,
        cycle_nodes: &[NodeId],
    ) -> Result<&AudioEdge, GraphError> {
        let node_set: BTreeSet<NodeId> = cycle_nodes.iter().copied().collect();
        let mut best: Option<&AudioEdge> = None;

        for edge_id in active_ids {
            let Some(edge) = self.edges.get(edge_id) else {
                continue;
            };
            if !edge.allow_feedback_break {
                continue;
            }
            if !node_set.contains(&edge.from) || !node_set.contains(&edge.to) {
                continue;
            }
            let key = (
                !edge.explicit_feedback,
                edge.weight,
                edge.from.0,
                edge.to.0,
                edge.id.0,
            );
            let is_better = match best {
                None => true,
                Some(current) => {
                    let cur_key = (
                        !current.explicit_feedback,
                        current.weight,
                        current.from.0,
                        current.to.0,
                        current.id.0,
                    );
                    key < cur_key
                }
            };
            if is_better {
                best = Some(edge);
            }
        }

        best.ok_or_else(|| GraphError::NoBreakableEdge(cycle_nodes.to_vec()))
    }

    fn find_sccs_for_edges(&self, active_ids: &BTreeSet<EdgeId>) -> Vec<Vec<NodeId>> {
        let mut adj: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
        for &node_id in self.nodes.keys() {
            adj.insert(node_id, Vec::new());
        }
        for edge_id in active_ids {
            if let Some(edge) = self.edges.get(edge_id)
                && let Some(list) = adj.get_mut(&edge.from)
            {
                list.push(edge.to);
            }
        }
        for list in adj.values_mut() {
            list.sort();
            list.dedup();
        }

        let mut next_index: usize = 0;
        let mut indices: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut lowlinks: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut on_stack: BTreeSet<NodeId> = BTreeSet::new();
        let mut tarjan_stack: Vec<NodeId> = Vec::new();
        let mut sccs: Vec<Vec<NodeId>> = Vec::new();

        for &start in self.nodes.keys() {
            if indices.contains_key(&start) {
                continue;
            }
            let start_neighbors = adj.get(&start).cloned().unwrap_or_default();
            indices.insert(start, next_index);
            lowlinks.insert(start, next_index);
            next_index += 1;
            tarjan_stack.push(start);
            on_stack.insert(start);

            let mut call_stack = vec![TarjanFrame {
                node: start,
                next_idx: 0,
                neighbors: start_neighbors,
            }];

            while let Some(frame) = call_stack.last_mut() {
                if frame.next_idx < frame.neighbors.len() {
                    let neighbor = frame.neighbors[frame.next_idx];
                    frame.next_idx += 1;

                    if !indices.contains_key(&neighbor) {
                        let neighbor_adj = adj.get(&neighbor).cloned().unwrap_or_default();
                        indices.insert(neighbor, next_index);
                        lowlinks.insert(neighbor, next_index);
                        next_index += 1;
                        tarjan_stack.push(neighbor);
                        on_stack.insert(neighbor);
                        call_stack.push(TarjanFrame {
                            node: neighbor,
                            next_idx: 0,
                            neighbors: neighbor_adj,
                        });
                    } else if on_stack.contains(&neighbor)
                        && let (Some(&cur_low), Some(&n_idx)) =
                            (lowlinks.get(&frame.node), indices.get(&neighbor))
                        && n_idx < cur_low
                    {
                        lowlinks.insert(frame.node, n_idx);
                    }
                } else {
                    let completed = frame.node;
                    call_stack.pop();

                    if let Some(parent) = call_stack.last()
                        && let (Some(&parent_low), Some(&child_low)) =
                            (lowlinks.get(&parent.node), lowlinks.get(&completed))
                        && child_low < parent_low
                    {
                        lowlinks.insert(parent.node, child_low);
                    }

                    if indices.get(&completed) == lowlinks.get(&completed) {
                        let mut scc = Vec::new();
                        while let Some(member) = tarjan_stack.pop() {
                            on_stack.remove(&member);
                            scc.push(member);
                            if member == completed {
                                break;
                            }
                        }
                        scc.sort();
                        sccs.push(scc);
                    }
                }
            }
        }

        sccs.sort();
        sccs
    }

    fn sort_key(&self, id: NodeId) -> (u32, u64) {
        match self.config.tie_break {
            TieBreakStrategy::ByNodeId => (0, id.0),
            TieBreakStrategy::ByPriorityDescThenNodeId => {
                let priority = self.nodes.get(&id).map(|n| n.priority).unwrap_or(0);
                (u32::MAX - priority, id.0)
            }
        }
    }

    fn kahn_sort(
        &self,
        active_ids: &BTreeSet<EdgeId>,
    ) -> Result<(Vec<NodeId>, Vec<ParallelStage>), GraphError> {
        let mut indegree: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut outgoing: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
        for &id in self.nodes.keys() {
            indegree.insert(id, 0);
            outgoing.insert(id, Vec::new());
        }

        for edge_id in active_ids {
            if let Some(edge) = self.edges.get(edge_id) {
                if let Some(deg) = indegree.get_mut(&edge.to) {
                    *deg += 1;
                }
                if let Some(list) = outgoing.get_mut(&edge.from) {
                    list.push(edge.to);
                }
            }
        }

        let mut ready: BTreeSet<(u32, u64)> = BTreeSet::new();
        for (&id, &deg) in &indegree {
            if deg == 0 {
                ready.insert(self.sort_key(id));
            }
        }

        let mut execution_order: Vec<NodeId> = Vec::with_capacity(self.nodes.len());
        let mut stages: Vec<ParallelStage> = Vec::new();
        let mut level: usize = 0;

        while !ready.is_empty() {
            let current_wave: Vec<(u32, u64)> = ready.iter().copied().collect();
            ready.clear();

            let mut wave_nodes = Vec::with_capacity(current_wave.len());
            for (_, raw_id) in current_wave {
                let node_id = NodeId(raw_id);
                wave_nodes.push(node_id);
                execution_order.push(node_id);

                if let Some(neighbors) = outgoing.get(&node_id) {
                    for &next in neighbors {
                        if let Some(deg) = indegree.get_mut(&next)
                            && *deg > 0
                        {
                            *deg -= 1;
                            if *deg == 0 {
                                ready.insert(self.sort_key(next));
                            }
                        }
                    }
                }
            }

            stages.push(ParallelStage {
                level,
                nodes: wave_nodes,
            });
            level += 1;
        }

        if execution_order.len() != self.nodes.len() {
            let remaining: Vec<NodeId> = indegree
                .into_iter()
                .filter_map(|(id, deg)| if deg > 0 { Some(id) } else { None })
                .collect();
            return Err(GraphError::CycleDetected(remaining));
        }

        Ok((execution_order, stages))
    }

    #[allow(clippy::type_complexity)]
    fn compute_compensation(
        &self,
        active_ids: &BTreeSet<EdgeId>,
        execution_order: &[NodeId],
    ) -> Result<
        (
            BTreeMap<NodeId, CompensationEntry>,
            BTreeMap<EdgeId, u64>,
            u64,
        ),
        GraphError,
    > {
        let mut incoming: BTreeMap<NodeId, Vec<&AudioEdge>> = BTreeMap::new();
        let mut has_outgoing: BTreeSet<NodeId> = BTreeSet::new();
        for &id in self.nodes.keys() {
            incoming.insert(id, Vec::new());
        }
        for edge_id in active_ids {
            if let Some(edge) = self.edges.get(edge_id) {
                has_outgoing.insert(edge.from);
                if let Some(list) = incoming.get_mut(&edge.to) {
                    list.push(edge);
                }
            }
        }

        let mut arrival_map: BTreeMap<NodeId, u64> = BTreeMap::new();
        let mut exit_map: BTreeMap<NodeId, u64> = BTreeMap::new();
        let mut branch_pdc: BTreeMap<EdgeId, u64> = BTreeMap::new();
        let mut max_branch_pdc_map: BTreeMap<NodeId, u64> = BTreeMap::new();

        for &node_id in execution_order {
            let intrinsic = self
                .nodes
                .get(&node_id)
                .map(AudioNode::effective_latency_samples)
                .unwrap_or(0);
            let in_edges = incoming.get(&node_id).map(Vec::as_slice).unwrap_or(&[]);

            let mut arrival: u64 = 0;
            for edge in in_edges {
                let upstream_exit = exit_map.get(&edge.from).copied().unwrap_or(0);
                let branch_latency = upstream_exit.saturating_add(edge.extra_delay_samples);
                if branch_latency > arrival {
                    arrival = branch_latency;
                }
            }

            let mut node_max_pdc: u64 = 0;
            for edge in in_edges {
                let upstream_exit = exit_map.get(&edge.from).copied().unwrap_or(0);
                let branch_latency = upstream_exit.saturating_add(edge.extra_delay_samples);
                let delta = arrival.saturating_sub(branch_latency);
                branch_pdc.insert(edge.id, delta);
                if delta > node_max_pdc {
                    node_max_pdc = delta;
                }
            }

            arrival_map.insert(node_id, arrival);
            exit_map.insert(node_id, arrival.saturating_add(intrinsic));
            max_branch_pdc_map.insert(node_id, node_max_pdc);
        }

        let total_path_latency = exit_map.values().copied().max().unwrap_or(0);
        let mut compensation = BTreeMap::new();
        for &node_id in execution_order {
            let intrinsic = self
                .nodes
                .get(&node_id)
                .map(AudioNode::effective_latency_samples)
                .unwrap_or(0);
            let arrival = arrival_map.get(&node_id).copied().unwrap_or(0);
            let exit = exit_map.get(&node_id).copied().unwrap_or(0);
            let max_branch_pdc = max_branch_pdc_map.get(&node_id).copied().unwrap_or(0);
            let sink_alignment_samples = if has_outgoing.contains(&node_id) {
                0
            } else {
                total_path_latency.saturating_sub(exit)
            };
            compensation.insert(
                node_id,
                CompensationEntry {
                    node_id,
                    intrinsic_latency_samples: intrinsic,
                    arrival_latency_samples: arrival,
                    exit_latency_samples: exit,
                    max_branch_pdc_samples: max_branch_pdc,
                    sink_alignment_samples,
                },
            );
        }

        Ok((compensation, branch_pdc, total_path_latency))
    }
}

fn compute_fingerprint(
    execution_order: &[NodeId],
    active_edges: &[EdgeId],
    broken_edges: &[BrokenFeedbackEdge],
    total_path_latency_samples: u64,
) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let prime: u64 = 0x0000_0100_0000_01b3;
    for node_id in execution_order {
        for byte in node_id.0.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
    }
    hash ^= 0xa5;
    hash = hash.wrapping_mul(prime);
    for edge_id in active_edges {
        for byte in edge_id.0.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
    }
    hash ^= 0x5a;
    hash = hash.wrapping_mul(prime);
    for broken in broken_edges {
        for byte in broken.edge_id.0.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in broken.inserted_delay_samples.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
    }
    for byte in total_path_latency_samples.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(prime);
    }
    hash
}

#[cfg(test)]
mod tests;
