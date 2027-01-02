use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const DEFAULT_MAX_NODES: usize = 64;
const DEFAULT_MAX_LEGS_PER_NODE: usize = 8;
const DEFAULT_MAX_WEIGHT: u32 = 10_000;
const DEFAULT_MAX_ROLLOUT_STEPS: usize = 512;
const DEFAULT_MAX_CLIP_LENGTH_SIXTEENTHS: u32 = 1_024;
const DEFAULT_MIN_PROBABILITY_EPSILON: f64 = 1e-6;
const STATIONARY_ITERATIONS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FollowActionKind {
    None,
    Stop,
    PlayAgain,
    Previous,
    Next,
    First,
    Last,
    Any,
    Other,
    JumpToSlot(usize),
}

impl FollowActionKind {
    pub fn label_zh(&self) -> String {
        match self {
            Self::None => String::from("无动作"),
            Self::Stop => String::from("停止"),
            Self::PlayAgain => String::from("重播当前"),
            Self::Previous => String::from("上一片段"),
            Self::Next => String::from("下一片段"),
            Self::First => String::from("首个片段"),
            Self::Last => String::from("末尾片段"),
            Self::Any => String::from("任意片段"),
            Self::Other => String::from("其他片段"),
            Self::JumpToSlot(idx) => format!("跳转槽位 {}", idx),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionLeg {
    pub action: FollowActionKind,
    pub chance_weight: u32,
    pub cooldown_cycles: u32,
    pub allow_repeat: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainTriggerMode {
    AfterBarsBeats {
        bars: u32,
        beats: u32,
        sixteenths: u32,
    },
    LinkedToClipLength,
    OnQuantizedBoundary {
        grid_sixteenths: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionNode {
    pub slot_index: usize,
    pub label: String,
    pub clip_length_sixteenths: u32,
    pub trigger_mode: ChainTriggerMode,
    pub legs: Vec<FollowActionLeg>,
    pub max_consecutive_visits: u32,
    pub scene_group: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProbChainLimits {
    pub max_nodes: usize,
    pub max_legs_per_node: usize,
    pub max_weight: u32,
    pub max_rollout_steps: usize,
    pub max_clip_length_sixteenths: u32,
    pub min_probability_epsilon: f64,
}

impl ProbChainLimits {
    pub fn default_spec() -> Self {
        Self {
            max_nodes: DEFAULT_MAX_NODES,
            max_legs_per_node: DEFAULT_MAX_LEGS_PER_NODE,
            max_weight: DEFAULT_MAX_WEIGHT,
            max_rollout_steps: DEFAULT_MAX_ROLLOUT_STEPS,
            max_clip_length_sixteenths: DEFAULT_MAX_CLIP_LENGTH_SIXTEENTHS,
            min_probability_epsilon: DEFAULT_MIN_PROBABILITY_EPSILON,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProbChainError {
    EmptyChain,
    TooManyNodes {
        count: usize,
        limit: usize,
    },
    StartSlotMissing {
        slot: usize,
    },
    DuplicateSlot {
        slot: usize,
    },
    EmptyLabel {
        slot: usize,
    },
    InvalidClipLength {
        slot: usize,
        length: u32,
        limit: u32,
    },
    InvalidTriggerTiming {
        slot: usize,
        detail: String,
    },
    TooManyLegs {
        slot: usize,
        count: usize,
        limit: usize,
    },
    ZeroTotalWeight {
        slot: usize,
    },
    WeightExceeded {
        slot: usize,
        weight: u32,
        limit: u32,
    },
    WeightOverflow {
        slot: usize,
    },
    InvalidJumpTarget {
        from_slot: usize,
        target_slot: usize,
    },
    InvalidConsecutiveLimit {
        slot: usize,
    },
    InvalidLimits {
        detail: String,
    },
    InvalidRolloutSteps {
        requested: usize,
        limit: usize,
    },
    InvalidTargetWeight {
        target: u32,
    },
    SlotNotFound {
        slot: usize,
    },
    NoEligibleCandidate {
        slot: usize,
    },
}

impl fmt::Display for ProbChainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChain => write!(f, "后续动作概率链为空，至少需要一个片段节点"),
            Self::TooManyNodes { count, limit } => {
                write!(f, "片段节点数量 {} 超出上限 {}", count, limit)
            }
            Self::StartSlotMissing { slot } => {
                write!(f, "起始槽位 {} 不存在于概率链节点表中", slot)
            }
            Self::DuplicateSlot { slot } => {
                write!(f, "存在重复的槽位编号 {}", slot)
            }
            Self::EmptyLabel { slot } => {
                write!(f, "槽位 {} 的片段标签不能为空", slot)
            }
            Self::InvalidClipLength {
                slot,
                length,
                limit,
            } => {
                write!(
                    f,
                    "槽位 {} 的片段长度 {}（十六分音符）非法，需在 1..={} 范围内",
                    slot, length, limit
                )
            }
            Self::InvalidTriggerTiming { slot, detail } => {
                write!(f, "槽位 {} 的触发时机配置无效：{}", slot, detail)
            }
            Self::TooManyLegs { slot, count, limit } => {
                write!(
                    f,
                    "槽位 {} 的后续动作分支数量 {} 超出上限 {}",
                    slot, count, limit
                )
            }
            Self::ZeroTotalWeight { slot } => {
                write!(f, "槽位 {} 的后续动作总权重必须大于零", slot)
            }
            Self::WeightExceeded {
                slot,
                weight,
                limit,
            } => {
                write!(f, "槽位 {} 的分支权重 {} 超出上限 {}", slot, weight, limit)
            }
            Self::WeightOverflow { slot } => {
                write!(f, "槽位 {} 的分支权重求和发生整数溢出", slot)
            }
            Self::InvalidJumpTarget {
                from_slot,
                target_slot,
            } => {
                write!(
                    f,
                    "槽位 {} 指向不存在的跳转目标槽位 {}",
                    from_slot, target_slot
                )
            }
            Self::InvalidConsecutiveLimit { slot } => {
                write!(f, "槽位 {} 的最大连续访问次数必须大于零", slot)
            }
            Self::InvalidLimits { detail } => {
                write!(f, "概率链限制参数非法：{}", detail)
            }
            Self::InvalidRolloutSteps { requested, limit } => {
                write!(f, "推演步数 {} 非法，需在 1..={} 范围内", requested, limit)
            }
            Self::InvalidTargetWeight { target } => {
                write!(f, "重平衡目标总权重 {} 必须大于零", target)
            }
            Self::SlotNotFound { slot } => {
                write!(f, "未找到槽位 {}", slot)
            }
            Self::NoEligibleCandidate { slot } => {
                write!(f, "槽位 {} 在当前冷却与重复限制下无可用后续动作", slot)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionEdge {
    pub from_slot: usize,
    pub to_slot: Option<usize>,
    pub action: FollowActionKind,
    pub probability: f64,
    pub raw_weight: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionMatrixReport {
    pub edges_by_slot: BTreeMap<usize, Vec<TransitionEdge>>,
    pub total_edges: usize,
    pub absorbing_slots: BTreeSet<usize>,
    pub reachable_slots: BTreeSet<usize>,
    pub unreachable_slots: BTreeSet<usize>,
    pub stationary_distribution: BTreeMap<usize, f64>,
    pub has_dead_end: bool,
    pub has_probability_drift: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    pub fn from_seed(seed: u64) -> Self {
        let initial = if seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            seed
        };
        Self { state: initial }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
        self.state = x;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }

    pub fn next_unit_f64(&mut self) -> f64 {
        let top = self.next_u64() >> 11;
        (top as f64) * (1.0 / ((1u64 << 53) as f64))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChainSimulationStep {
    pub step_index: usize,
    pub from_slot: usize,
    pub selected_action: FollowActionKind,
    pub to_slot: Option<usize>,
    pub trigger_sixteenth: u64,
    pub cooldown_blocked_count: usize,
    pub visit_count_after: u32,
    pub drawn_roll: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChainSimulationReport {
    pub start_slot: usize,
    pub seed: u64,
    pub steps: Vec<ChainSimulationStep>,
    pub stopped_early: bool,
    pub stop_reason: Option<String>,
    pub visit_histogram: BTreeMap<usize, u32>,
    pub total_elapsed_sixteenths: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowActionChainSpec {
    pub nodes: BTreeMap<usize, FollowActionNode>,
    pub limits: ProbChainLimits,
    pub start_slot: usize,
}

impl FollowActionChainSpec {
    pub fn from_nodes(
        node_list: Vec<FollowActionNode>,
        start_slot: usize,
        limits: ProbChainLimits,
    ) -> Result<Self, ProbChainError> {
        let mut nodes = BTreeMap::new();
        for node in node_list {
            let slot = node.slot_index;
            if nodes.contains_key(&slot) {
                return Err(ProbChainError::DuplicateSlot { slot });
            }
            nodes.insert(slot, node);
        }
        let spec = Self {
            nodes,
            limits,
            start_slot,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), ProbChainError> {
        if self.limits.max_nodes == 0
            || self.limits.max_legs_per_node == 0
            || self.limits.max_weight == 0
            || self.limits.max_rollout_steps == 0
            || self.limits.max_clip_length_sixteenths == 0
            || !self.limits.min_probability_epsilon.is_finite()
            || self.limits.min_probability_epsilon <= 0.0
        {
            return Err(ProbChainError::InvalidLimits {
                detail: String::from("所有上限与误差阈值必须为有限正数"),
            });
        }
        if self.nodes.is_empty() {
            return Err(ProbChainError::EmptyChain);
        }
        if self.nodes.len() > self.limits.max_nodes {
            return Err(ProbChainError::TooManyNodes {
                count: self.nodes.len(),
                limit: self.limits.max_nodes,
            });
        }
        if !self.nodes.contains_key(&self.start_slot) {
            return Err(ProbChainError::StartSlotMissing {
                slot: self.start_slot,
            });
        }

        for (&slot, node) in &self.nodes {
            if node.slot_index != slot {
                return Err(ProbChainError::DuplicateSlot { slot });
            }
            if node.label.trim().is_empty() {
                return Err(ProbChainError::EmptyLabel { slot });
            }
            if node.clip_length_sixteenths == 0
                || node.clip_length_sixteenths > self.limits.max_clip_length_sixteenths
            {
                return Err(ProbChainError::InvalidClipLength {
                    slot,
                    length: node.clip_length_sixteenths,
                    limit: self.limits.max_clip_length_sixteenths,
                });
            }
            if node.max_consecutive_visits == 0 {
                return Err(ProbChainError::InvalidConsecutiveLimit { slot });
            }
            let _ = self.compute_trigger_sixteenths(node)?;
            if node.legs.len() > self.limits.max_legs_per_node {
                return Err(ProbChainError::TooManyLegs {
                    slot,
                    count: node.legs.len(),
                    limit: self.limits.max_legs_per_node,
                });
            }
            if node.legs.is_empty() {
                continue;
            }
            let mut total_weight: u32 = 0;
            for leg in &node.legs {
                if leg.chance_weight > self.limits.max_weight {
                    return Err(ProbChainError::WeightExceeded {
                        slot,
                        weight: leg.chance_weight,
                        limit: self.limits.max_weight,
                    });
                }
                total_weight = total_weight
                    .checked_add(leg.chance_weight)
                    .ok_or(ProbChainError::WeightOverflow { slot })?;
                if let FollowActionKind::JumpToSlot(target_slot) = leg.action {
                    if !self.nodes.contains_key(&target_slot) {
                        return Err(ProbChainError::InvalidJumpTarget {
                            from_slot: slot,
                            target_slot,
                        });
                    }
                }
            }
            if total_weight == 0 {
                return Err(ProbChainError::ZeroTotalWeight { slot });
            }
        }
        Ok(())
    }

    pub fn compute_trigger_sixteenths(
        &self,
        node: &FollowActionNode,
    ) -> Result<u32, ProbChainError> {
        let slot = node.slot_index;
        match node.trigger_mode {
            ChainTriggerMode::LinkedToClipLength => Ok(node.clip_length_sixteenths),
            ChainTriggerMode::AfterBarsBeats {
                bars,
                beats,
                sixteenths,
            } => {
                let bar_part =
                    bars.checked_mul(16)
                        .ok_or_else(|| ProbChainError::InvalidTriggerTiming {
                            slot,
                            detail: String::from("小节换算十六分音符溢出"),
                        })?;
                let beat_part =
                    beats
                        .checked_mul(4)
                        .ok_or_else(|| ProbChainError::InvalidTriggerTiming {
                            slot,
                            detail: String::from("拍数换算十六分音符溢出"),
                        })?;
                let total = bar_part
                    .checked_add(beat_part)
                    .and_then(|v| v.checked_add(sixteenths))
                    .ok_or_else(|| ProbChainError::InvalidTriggerTiming {
                        slot,
                        detail: String::from("触发偏移总长度溢出"),
                    })?;
                if total == 0 || total > self.limits.max_clip_length_sixteenths {
                    return Err(ProbChainError::InvalidTriggerTiming {
                        slot,
                        detail: format!(
                            "触发偏移 {} 超出允许范围 1..={}",
                            total, self.limits.max_clip_length_sixteenths
                        ),
                    });
                }
                Ok(total)
            }
            ChainTriggerMode::OnQuantizedBoundary { grid_sixteenths } => {
                if grid_sixteenths == 0
                    || grid_sixteenths > self.limits.max_clip_length_sixteenths
                    || !grid_sixteenths.is_power_of_two()
                {
                    return Err(ProbChainError::InvalidTriggerTiming {
                        slot,
                        detail: format!("量化网格 {} 必须为上限内的 2 的幂", grid_sixteenths),
                    });
                }
                let rem = node.clip_length_sixteenths % grid_sixteenths;
                let aligned = if rem == 0 {
                    node.clip_length_sixteenths
                } else {
                    node.clip_length_sixteenths
                        .checked_add(grid_sixteenths - rem)
                        .ok_or_else(|| ProbChainError::InvalidTriggerTiming {
                            slot,
                            detail: String::from("量化对齐长度溢出"),
                        })?
                };
                Ok(aligned)
            }
        }
    }

    fn expand_action_targets(
        &self,
        current_slot: usize,
        action: FollowActionKind,
    ) -> Vec<Option<usize>> {
        let ordered: Vec<usize> = self.nodes.keys().copied().collect();
        let pos = ordered.iter().position(|&s| s == current_slot);
        match action {
            FollowActionKind::None | FollowActionKind::Stop => vec![None],
            FollowActionKind::PlayAgain => vec![Some(current_slot)],
            FollowActionKind::First => match ordered.first() {
                Some(&first) => vec![Some(first)],
                None => vec![None],
            },
            FollowActionKind::Last => match ordered.last() {
                Some(&last) => vec![Some(last)],
                None => vec![None],
            },
            FollowActionKind::Previous => match pos {
                Some(idx) if idx > 0 => vec![Some(ordered[idx - 1])],
                _ => vec![None],
            },
            FollowActionKind::Next => match pos {
                Some(idx) if idx + 1 < ordered.len() => vec![Some(ordered[idx + 1])],
                _ => vec![None],
            },
            FollowActionKind::Any => ordered.into_iter().map(Some).collect(),
            FollowActionKind::Other => {
                let others: Vec<Option<usize>> = ordered
                    .into_iter()
                    .filter(|&s| s != current_slot)
                    .map(Some)
                    .collect();
                if others.is_empty() {
                    vec![None]
                } else {
                    others
                }
            }
            FollowActionKind::JumpToSlot(target) => {
                if self.nodes.contains_key(&target) {
                    vec![Some(target)]
                } else {
                    vec![None]
                }
            }
        }
    }

    pub fn resolve_slot_candidates(
        &self,
        slot: usize,
    ) -> Result<Vec<TransitionEdge>, ProbChainError> {
        let node = self
            .nodes
            .get(&slot)
            .ok_or(ProbChainError::SlotNotFound { slot })?;
        if node.legs.is_empty() {
            return Ok(Vec::new());
        }
        let mut total_weight: f64 = 0.0;
        for leg in &node.legs {
            total_weight += leg.chance_weight as f64;
        }
        if total_weight <= 0.0 {
            return Err(ProbChainError::ZeroTotalWeight { slot });
        }

        let mut edges = Vec::new();
        for leg in &node.legs {
            if leg.chance_weight == 0 {
                continue;
            }
            let leg_prob = (leg.chance_weight as f64) / total_weight;
            let targets = self.expand_action_targets(slot, leg.action);
            let split_prob = leg_prob / (targets.len() as f64);
            for to_slot in targets {
                edges.push(TransitionEdge {
                    from_slot: slot,
                    to_slot,
                    action: leg.action,
                    probability: split_prob,
                    raw_weight: leg.chance_weight,
                });
            }
        }
        Ok(edges)
    }

    pub fn analyze_chain(&self) -> Result<TransitionMatrixReport, ProbChainError> {
        self.validate()?;
        let mut edges_by_slot: BTreeMap<usize, Vec<TransitionEdge>> = BTreeMap::new();
        let mut absorbing_slots = BTreeSet::new();
        let mut total_edges = 0usize;
        let mut has_probability_drift = false;

        for &slot in self.nodes.keys() {
            let edges = self.resolve_slot_candidates(slot)?;
            total_edges += edges.len();
            if edges.is_empty() {
                absorbing_slots.insert(slot);
            } else {
                let mut sum = 0.0;
                let mut all_stop = true;
                for edge in &edges {
                    sum += edge.probability;
                    if edge.to_slot.is_some() {
                        all_stop = false;
                    }
                }
                if (sum - 1.0).abs() > self.limits.min_probability_epsilon {
                    has_probability_drift = true;
                }
                if all_stop {
                    absorbing_slots.insert(slot);
                }
            }
            edges_by_slot.insert(slot, edges);
        }

        let mut reachable_slots = BTreeSet::new();
        let mut queue = VecDeque::new();
        reachable_slots.insert(self.start_slot);
        queue.push_back(self.start_slot);
        while let Some(current) = queue.pop_front() {
            if let Some(edges) = edges_by_slot.get(&current) {
                for edge in edges {
                    if let Some(next_slot) = edge.to_slot {
                        if reachable_slots.insert(next_slot) {
                            queue.push_back(next_slot);
                        }
                    }
                }
            }
        }

        let mut unreachable_slots = BTreeSet::new();
        for &slot in self.nodes.keys() {
            if !reachable_slots.contains(&slot) {
                unreachable_slots.insert(slot);
            }
        }

        let mut stationary_distribution: BTreeMap<usize, f64> = BTreeMap::new();
        let count = self.nodes.len() as f64;
        for &slot in self.nodes.keys() {
            stationary_distribution.insert(slot, 1.0 / count);
        }

        for _ in 0..STATIONARY_ITERATIONS {
            let mut next_dist: BTreeMap<usize, f64> = BTreeMap::new();
            for &slot in self.nodes.keys() {
                next_dist.insert(slot, 0.0);
            }
            for (&slot, &mass) in &stationary_distribution {
                if let Some(edges) = edges_by_slot.get(&slot) {
                    if edges.is_empty() {
                        if let Some(entry) = next_dist.get_mut(&slot) {
                            *entry += mass;
                        }
                    } else {
                        let mut active_prob_sum = 0.0;
                        for edge in edges {
                            if edge.to_slot.is_some() {
                                active_prob_sum += edge.probability;
                            }
                        }
                        if active_prob_sum <= 0.0 {
                            if let Some(entry) = next_dist.get_mut(&slot) {
                                *entry += mass;
                            }
                        } else {
                            for edge in edges {
                                if let Some(target) = edge.to_slot {
                                    if let Some(entry) = next_dist.get_mut(&target) {
                                        *entry += mass * (edge.probability / active_prob_sum);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            let total_mass: f64 = next_dist.values().copied().sum();
            if total_mass > 0.0 {
                for value in next_dist.values_mut() {
                    *value /= total_mass;
                }
            }
            stationary_distribution = next_dist;
        }

        let has_dead_end = absorbing_slots.iter().any(|s| reachable_slots.contains(s));
        Ok(TransitionMatrixReport {
            edges_by_slot,
            total_edges,
            absorbing_slots,
            reachable_slots,
            unreachable_slots,
            stationary_distribution,
            has_dead_end,
            has_probability_drift,
        })
    }

    pub fn simulate(
        &self,
        seed: u64,
        requested_steps: usize,
    ) -> Result<ChainSimulationReport, ProbChainError> {
        self.validate()?;
        if requested_steps == 0 || requested_steps > self.limits.max_rollout_steps {
            return Err(ProbChainError::InvalidRolloutSteps {
                requested: requested_steps,
                limit: self.limits.max_rollout_steps,
            });
        }

        let mut rng = DeterministicRng::from_seed(seed);
        let mut current_slot = self.start_slot;
        let mut elapsed: u64 = 0;
        let mut visit_histogram: BTreeMap<usize, u32> = BTreeMap::new();
        visit_histogram.insert(current_slot, 1);
        let mut consecutive_visits: u32 = 1;
        let mut last_fired_cycle: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        let mut steps = Vec::with_capacity(requested_steps);
        let mut stopped_early = false;
        let mut stop_reason = None;

        for step_index in 0..requested_steps {
            let node = match self.nodes.get(&current_slot) {
                Some(n) => n,
                None => return Err(ProbChainError::SlotNotFound { slot: current_slot }),
            };
            let trigger_len = self.compute_trigger_sixteenths(node)? as u64;
            elapsed = elapsed.saturating_add(trigger_len);

            if node.legs.is_empty() {
                stopped_early = true;
                stop_reason = Some(format!("槽位 {} 无后续动作分支，触发停止", current_slot));
                break;
            }

            let mut eligible: Vec<(usize, &FollowActionLeg, Vec<Option<usize>>)> = Vec::new();
            let mut cooldown_blocked_count = 0usize;

            for (leg_idx, leg) in node.legs.iter().enumerate() {
                if leg.chance_weight == 0 {
                    continue;
                }
                if let Some(&last_step) = last_fired_cycle.get(&(current_slot, leg_idx)) {
                    if step_index.saturating_sub(last_step) < (leg.cooldown_cycles as usize) {
                        cooldown_blocked_count += 1;
                        continue;
                    }
                }
                let mut targets = self.expand_action_targets(current_slot, leg.action);
                if !leg.allow_repeat || consecutive_visits >= node.max_consecutive_visits {
                    let filtered: Vec<Option<usize>> = targets
                        .iter()
                        .copied()
                        .filter(|t| *t != Some(current_slot))
                        .collect();
                    if !filtered.is_empty() {
                        targets = filtered;
                    } else if leg.action == FollowActionKind::PlayAgain {
                        cooldown_blocked_count += 1;
                        continue;
                    }
                }
                eligible.push((leg_idx, leg, targets));
            }

            if eligible.is_empty() {
                return Err(ProbChainError::NoEligibleCandidate { slot: current_slot });
            }

            let mut total_weight: u64 = 0;
            for (_, leg, _) in &eligible {
                total_weight += leg.chance_weight as u64;
            }
            let drawn_roll = rng.next_unit_f64();
            let mut cursor = drawn_roll * (total_weight as f64);
            let mut chosen_pos = eligible.len() - 1;
            for (i, (_, leg, _)) in eligible.iter().enumerate() {
                let w = leg.chance_weight as f64;
                if cursor < w {
                    chosen_pos = i;
                    break;
                }
                cursor -= w;
            }

            let (chosen_leg_idx, chosen_leg, chosen_targets) = &eligible[chosen_pos];
            last_fired_cycle.insert((current_slot, *chosen_leg_idx), step_index);
            let target_idx = if chosen_targets.len() == 1 {
                0
            } else {
                (rng.next_u64() as usize) % chosen_targets.len()
            };
            let to_slot = chosen_targets[target_idx];

            let visit_count_after = match to_slot {
                Some(next_slot) => {
                    let entry = visit_histogram.entry(next_slot).or_insert(0);
                    *entry += 1;
                    *entry
                }
                None => 0,
            };

            steps.push(ChainSimulationStep {
                step_index,
                from_slot: current_slot,
                selected_action: chosen_leg.action,
                to_slot,
                trigger_sixteenth: elapsed,
                cooldown_blocked_count,
                visit_count_after,
                drawn_roll,
            });

            match to_slot {
                Some(next_slot) => {
                    if next_slot == current_slot {
                        consecutive_visits += 1;
                    } else {
                        current_slot = next_slot;
                        consecutive_visits = 1;
                    }
                }
                None => {
                    stopped_early = true;
                    stop_reason = Some(format!(
                        "第 {} 步执行动作「{}」，概率链自然终止",
                        step_index + 1,
                        chosen_leg.action.label_zh()
                    ));
                    break;
                }
            }
        }

        Ok(ChainSimulationReport {
            start_slot: self.start_slot,
            seed,
            steps,
            stopped_early,
            stop_reason,
            visit_histogram,
            total_elapsed_sixteenths: elapsed,
        })
    }

    pub fn rebalance_weights(
        &mut self,
        slot: usize,
        target_total_weight: u32,
    ) -> Result<Vec<u32>, ProbChainError> {
        if target_total_weight == 0 {
            return Err(ProbChainError::InvalidTargetWeight {
                target: target_total_weight,
            });
        }
        let node = self
            .nodes
            .get_mut(&slot)
            .ok_or(ProbChainError::SlotNotFound { slot })?;
        if node.legs.is_empty() {
            return Err(ProbChainError::ZeroTotalWeight { slot });
        }
        let current_sum: u64 = node.legs.iter().map(|l| l.chance_weight as u64).sum();
        if current_sum == 0 {
            return Err(ProbChainError::ZeroTotalWeight { slot });
        }

        let mut floors: Vec<u32> = Vec::with_capacity(node.legs.len());
        let mut remainders: Vec<(usize, u64)> = Vec::with_capacity(node.legs.len());
        let mut assigned: u64 = 0;

        for (idx, leg) in node.legs.iter().enumerate() {
            let numerator = (leg.chance_weight as u64) * (target_total_weight as u64);
            let floor_val = numerator / current_sum;
            let rem_val = numerator % current_sum;
            floors.push(floor_val as u32);
            remainders.push((idx, rem_val));
            assigned += floor_val;
        }

        let leftover = (target_total_weight as u64).saturating_sub(assigned) as usize;
        remainders.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        for i in 0..leftover {
            if let Some((idx, _)) = remainders.get(i) {
                floors[*idx] = floors[*idx].saturating_add(1);
            }
        }

        for (idx, new_weight) in floors.iter().copied().enumerate() {
            if new_weight > self.limits.max_weight {
                return Err(ProbChainError::WeightExceeded {
                    slot,
                    weight: new_weight,
                    limit: self.limits.max_weight,
                });
            }
            node.legs[idx].chance_weight = new_weight;
        }
        Ok(floors)
    }

    pub fn export_summary_text(&self) -> Result<String, ProbChainError> {
        let report = self.analyze_chain()?;
        let mut lines = Vec::new();
        lines.push(format!(
            "后续动作概率链摘要：共 {} 个槽位，起始槽位 {}，转移边 {} 条",
            self.nodes.len(),
            self.start_slot,
            report.total_edges
        ));
        lines.push(format!(
            "可达槽位：{}，不可达槽位：{}，吸收槽位：{}",
            report.reachable_slots.len(),
            report.unreachable_slots.len(),
            report.absorbing_slots.len()
        ));
        for (&slot, node) in &self.nodes {
            let group_text = match &node.scene_group {
                Some(g) => g.as_str(),
                None => "默认场景组",
            };
            let prob = match report.stationary_distribution.get(&slot) {
                Some(&v) => v,
                None => 0.0,
            };
            lines.push(format!(
                "槽位 {} [{}]（{}）：分支 {} 个，稳态权重 {:.4}",
                slot,
                node.label,
                group_text,
                node.legs.len(),
                prob
            ));
        }
        Ok(lines.join("\n"))
    }
}

#[cfg(test)]
mod tests;
