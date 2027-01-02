use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemNodeKind {
    AudioTrack,
    InstrumentTrack,
    GroupBus,
    AuxSendBus,
    MasterBus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FreezeState {
    Live,
    Freezing,
    Frozen,
    Stale,
    Unfreezing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DepEdgeKind {
    Route,
    PreFaderSend,
    PostFaderSend,
    Sidechain,
    VcaLink,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CacheAudioFormat {
    Pcm24,
    Float32,
    Float64,
}

impl CacheAudioFormat {
    pub fn bytes_per_sample(self) -> u64 {
        match self {
            Self::Pcm24 => 3,
            Self::Float32 => 4,
            Self::Float64 => 8,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StemNodeSpec {
    pub id: String,
    pub label: String,
    pub kind: StemNodeKind,
    pub channel_count: u16,
    pub plugin_fingerprint: u64,
    pub source_revision: u64,
    pub state: FreezeState,
    pub cpu_cost_units: u32,
    pub duration_samples: u64,
    pub tail_samples: u64,
    pub sample_rate_hz: u32,
    pub cache_format: CacheAudioFormat,
}

impl StemNodeSpec {
    pub fn estimated_cache_bytes(&self) -> u64 {
        estimate_pcm_bytes(
            self.duration_samples,
            self.tail_samples,
            self.channel_count,
            self.cache_format,
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DepEdge {
    pub from: String,
    pub to: String,
    pub kind: DepEdgeKind,
    pub gain_db_tenths: i32,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskCacheEntry {
    pub node_id: String,
    pub cache_key: String,
    pub digest_fnv64: u64,
    pub size_bytes: u64,
    pub frame_count: u64,
    pub channel_count: u16,
    pub sample_rate_hz: u32,
    pub format: CacheAudioFormat,
    pub created_tick: u64,
    pub last_access_tick: u64,
    pub pinned: bool,
    pub verified: bool,
    pub depends_on_keys: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskCachePolicy {
    pub max_total_bytes: u64,
    pub soft_limit_bytes: u64,
    pub max_entry_count: usize,
    pub verify_checksum_on_read: bool,
    pub protect_active_frozen: bool,
    pub evict_stale_first: bool,
}

impl Default for DiskCachePolicy {
    fn default() -> Self {
        Self {
            max_total_bytes: 2 * 1024 * 1024 * 1024,
            soft_limit_bytes: 1536 * 1024 * 1024,
            max_entry_count: 512,
            verify_checksum_on_read: true,
            protect_active_frozen: true,
            evict_stale_first: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreezePlanStep {
    pub node_id: String,
    pub cache_key: String,
    pub estimated_bytes: u64,
    pub cpu_saved_units: u32,
    pub already_frozen: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreezePlan {
    pub target_id: String,
    pub steps: Vec<FreezePlanStep>,
    pub total_estimated_bytes: u64,
    pub total_cpu_saved_units: u32,
    pub required_eviction_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnfreezePlan {
    pub target_id: String,
    pub ordered_nodes: Vec<String>,
    pub stale_or_removed_keys: Vec<String>,
    pub restored_cpu_units: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnfreezeReport {
    pub target_id: String,
    pub unfrozen_nodes: Vec<String>,
    pub removed_cache_keys: Vec<String>,
    pub marked_stale_keys: Vec<String>,
    pub freed_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvictionReport {
    pub evicted_node_ids: Vec<String>,
    pub evicted_cache_keys: Vec<String>,
    pub freed_bytes: u64,
    pub remaining_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreezeGraphHealth {
    pub node_count: usize,
    pub edge_count: usize,
    pub live_count: usize,
    pub frozen_count: usize,
    pub stale_count: usize,
    pub transient_count: usize,
    pub cache_entry_count: usize,
    pub total_cache_bytes: u64,
    pub stale_cache_bytes: u64,
    pub utilization_bps: u32,
    pub saved_cpu_units: u32,
    pub orphan_cache_keys: Vec<String>,
    pub missing_cache_nodes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FreezeDepError {
    EmptyNodeId,
    DuplicateNode(String),
    NodeNotFound(String),
    SelfDependency(String),
    DuplicateEdge {
        from: String,
        to: String,
        kind: DepEdgeKind,
    },
    EdgeNotFound {
        from: String,
        to: String,
        kind: DepEdgeKind,
    },
    CycleDetected {
        from: String,
        to: String,
    },
    InvalidChannelCount(u16),
    InvalidSampleRate(u32),
    InvalidDuration,
    InvalidCacheLimit,
    InvalidStateTransition {
        node_id: String,
        from: FreezeState,
        to: FreezeState,
    },
    UpstreamNotFrozen {
        node_id: String,
        upstream_id: String,
    },
    DownstreamBlocked {
        node_id: String,
        downstream_ids: Vec<String>,
    },
    CacheEntryNotFound(String),
    CacheChecksumMismatch {
        node_id: String,
        expected: u64,
        observed: u64,
    },
    CacheQuotaExceeded {
        required_bytes: u64,
        available_bytes: u64,
    },
    CacheEntryPinned(String),
}

impl fmt::Display for FreezeDepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNodeId => write!(f, "节点标识不能为空"),
            Self::DuplicateNode(id) => write!(f, "分轨或总线节点已存在：{id}"),
            Self::NodeNotFound(id) => write!(f, "未找到分轨或总线节点：{id}"),
            Self::SelfDependency(id) => write!(f, "不允许节点建立自环依赖：{id}"),
            Self::DuplicateEdge { from, to, kind } => {
                write!(f, "依赖边已存在：{from} -> {to}（{kind:?}）")
            }
            Self::EdgeNotFound { from, to, kind } => {
                write!(f, "未找到依赖边：{from} -> {to}（{kind:?}）")
            }
            Self::CycleDetected { from, to } => {
                write!(f, "检测到循环依赖，拒绝添加边：{from} -> {to}")
            }
            Self::InvalidChannelCount(ch) => write!(f, "通道数无效：{ch}，必须大于 0"),
            Self::InvalidSampleRate(sr) => write!(f, "采样率无效：{sr} Hz，必须大于 0"),
            Self::InvalidDuration => write!(f, "采样时长无效，冻结时长必须大于 0"),
            Self::InvalidCacheLimit => write!(f, "磁盘缓存策略上限无效"),
            Self::InvalidStateTransition { node_id, from, to } => {
                write!(f, "节点 {node_id} 状态迁移非法：{from:?} -> {to:?}")
            }
            Self::UpstreamNotFrozen {
                node_id,
                upstream_id,
            } => write!(f, "节点 {node_id} 的上游节点 {upstream_id} 尚未冻结"),
            Self::DownstreamBlocked {
                node_id,
                downstream_ids,
            } => write!(
                f,
                "节点 {node_id} 被已冻结的下游节点阻塞，需先解冻或启用级联：{downstream_ids:?}"
            ),
            Self::CacheEntryNotFound(id) => write!(f, "未找到节点的磁盘缓存记录：{id}"),
            Self::CacheChecksumMismatch {
                node_id,
                expected,
                observed,
            } => write!(
                f,
                "节点 {node_id} 的缓存校验和不匹配：期望 {expected:#x}，实测 {observed:#x}"
            ),
            Self::CacheQuotaExceeded {
                required_bytes,
                available_bytes,
            } => write!(
                f,
                "磁盘缓存配额不足：需要 {required_bytes} 字节，可用 {available_bytes} 字节"
            ),
            Self::CacheEntryPinned(id) => write!(f, "节点 {id} 的磁盘缓存已锁定，无法回收"),
        }
    }
}

impl std::error::Error for FreezeDepError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StemBusFreezeGraph {
    nodes: BTreeMap<String, StemNodeSpec>,
    edges: BTreeSet<DepEdge>,
    cache: BTreeMap<String, DiskCacheEntry>,
    policy: DiskCachePolicy,
}

impl StemBusFreezeGraph {
    pub fn new(policy: DiskCachePolicy) -> Result<Self, FreezeDepError> {
        if policy.max_total_bytes == 0
            || policy.soft_limit_bytes > policy.max_total_bytes
            || policy.max_entry_count == 0
        {
            return Err(FreezeDepError::InvalidCacheLimit);
        }
        Ok(Self {
            nodes: BTreeMap::new(),
            edges: BTreeSet::new(),
            cache: BTreeMap::new(),
            policy,
        })
    }

    pub fn policy(&self) -> &DiskCachePolicy {
        &self.policy
    }

    pub fn node(&self, node_id: &str) -> Option<&StemNodeSpec> {
        self.nodes.get(node_id)
    }

    pub fn cache_entry(&self, node_id: &str) -> Option<&DiskCacheEntry> {
        self.cache.get(node_id)
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn total_cache_bytes(&self) -> u64 {
        self.cache
            .values()
            .fold(0u64, |acc, entry| acc.saturating_add(entry.size_bytes))
    }

    pub fn add_node(&mut self, spec: StemNodeSpec) -> Result<(), FreezeDepError> {
        if spec.id.trim().is_empty() {
            return Err(FreezeDepError::EmptyNodeId);
        }
        if spec.channel_count == 0 {
            return Err(FreezeDepError::InvalidChannelCount(spec.channel_count));
        }
        if spec.sample_rate_hz == 0 {
            return Err(FreezeDepError::InvalidSampleRate(spec.sample_rate_hz));
        }
        if spec.duration_samples == 0 {
            return Err(FreezeDepError::InvalidDuration);
        }
        if self.nodes.contains_key(&spec.id) {
            return Err(FreezeDepError::DuplicateNode(spec.id));
        }
        self.nodes.insert(spec.id.clone(), spec);
        Ok(())
    }

    pub fn remove_node(&mut self, node_id: &str) -> Result<StemNodeSpec, FreezeDepError> {
        if !self.nodes.contains_key(node_id) {
            return Err(FreezeDepError::NodeNotFound(node_id.to_owned()));
        }
        if let Some(entry) = self.cache.get(node_id)
            && entry.pinned
        {
            return Err(FreezeDepError::CacheEntryPinned(node_id.to_owned()));
        }
        self.edges
            .retain(|edge| edge.from != node_id && edge.to != node_id);
        self.cache.remove(node_id);
        self.nodes
            .remove(node_id)
            .ok_or_else(|| FreezeDepError::NodeNotFound(node_id.to_owned()))
    }

    pub fn add_edge(&mut self, edge: DepEdge) -> Result<(), FreezeDepError> {
        if !self.nodes.contains_key(&edge.from) {
            return Err(FreezeDepError::NodeNotFound(edge.from));
        }
        if !self.nodes.contains_key(&edge.to) {
            return Err(FreezeDepError::NodeNotFound(edge.to));
        }
        if edge.from == edge.to {
            return Err(FreezeDepError::SelfDependency(edge.from));
        }
        let dup = self.edges.iter().any(|existing| {
            existing.from == edge.from && existing.to == edge.to && existing.kind == edge.kind
        });
        if dup {
            return Err(FreezeDepError::DuplicateEdge {
                from: edge.from,
                to: edge.to,
                kind: edge.kind,
            });
        }
        if self.can_reach(&edge.to, &edge.from) {
            return Err(FreezeDepError::CycleDetected {
                from: edge.from,
                to: edge.to,
            });
        }
        self.edges.insert(edge);
        Ok(())
    }

    pub fn remove_edge(
        &mut self,
        from: &str,
        to: &str,
        kind: DepEdgeKind,
    ) -> Result<(), FreezeDepError> {
        let target = self
            .edges
            .iter()
            .find(|edge| edge.from == from && edge.to == to && edge.kind == kind)
            .cloned();
        match target {
            Some(edge) => {
                self.edges.remove(&edge);
                Ok(())
            }
            None => Err(FreezeDepError::EdgeNotFound {
                from: from.to_owned(),
                to: to.to_owned(),
                kind,
            }),
        }
    }

    pub fn topological_order(&self) -> Result<Vec<String>, FreezeDepError> {
        let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for id in self.nodes.keys() {
            indegree.insert(id.clone(), 0);
            adjacency.insert(id.clone(), BTreeSet::new());
        }
        for edge in &self.edges {
            if !edge.active {
                continue;
            }
            let set = adjacency.entry(edge.from.clone()).or_default();
            if set.insert(edge.to.clone()) {
                let deg = indegree.entry(edge.to.clone()).or_insert(0);
                *deg = deg.saturating_add(1);
            }
        }
        let mut ready: BTreeSet<String> = indegree
            .iter()
            .filter_map(|(id, deg)| if *deg == 0 { Some(id.clone()) } else { None })
            .collect();
        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(current) = ready.pop_first() {
            if let Some(next_nodes) = adjacency.get(&current) {
                for next in next_nodes {
                    if let Some(deg) = indegree.get_mut(next) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.insert(next.clone());
                        }
                    }
                }
            }
            order.push(current);
        }
        if order.len() != self.nodes.len() {
            let fallback = self.nodes.keys().next().cloned().unwrap_or_default();
            return Err(FreezeDepError::CycleDetected {
                from: fallback.clone(),
                to: fallback,
            });
        }
        Ok(order)
    }

    pub fn upstream_closure(&self, node_id: &str) -> Result<BTreeSet<String>, FreezeDepError> {
        if !self.nodes.contains_key(node_id) {
            return Err(FreezeDepError::NodeNotFound(node_id.to_owned()));
        }
        let mut visited = BTreeSet::new();
        let mut stack = vec![node_id.to_owned()];
        while let Some(cur) = stack.pop() {
            for edge in &self.edges {
                if edge.active && edge.to == cur && visited.insert(edge.from.clone()) {
                    stack.push(edge.from.clone());
                }
            }
        }
        Ok(visited)
    }

    pub fn downstream_closure(&self, node_id: &str) -> Result<BTreeSet<String>, FreezeDepError> {
        if !self.nodes.contains_key(node_id) {
            return Err(FreezeDepError::NodeNotFound(node_id.to_owned()));
        }
        let mut visited = BTreeSet::new();
        let mut stack = vec![node_id.to_owned()];
        while let Some(cur) = stack.pop() {
            for edge in &self.edges {
                if edge.active && edge.from == cur && visited.insert(edge.to.clone()) {
                    stack.push(edge.to.clone());
                }
            }
        }
        Ok(visited)
    }

    pub fn compute_cache_key(&self, node_id: &str) -> Result<String, FreezeDepError> {
        let node = self
            .nodes
            .get(node_id)
            .ok_or_else(|| FreezeDepError::NodeNotFound(node_id.to_owned()))?;
        let topo = self.topological_order()?;
        let upstream = self.upstream_closure(node_id)?;
        let mut hashes: BTreeMap<String, u64> = BTreeMap::new();
        for id in topo {
            if id != node_id && !upstream.contains(&id) {
                continue;
            }
            let Some(spec) = self.nodes.get(&id) else {
                continue;
            };
            let mut h = FNV_OFFSET_BASIS;
            h = hash_bytes(h, spec.id.as_bytes());
            h = hash_u64(h, spec.kind as u64);
            h = hash_u64(h, u64::from(spec.channel_count));
            h = hash_u64(h, spec.plugin_fingerprint);
            h = hash_u64(h, spec.source_revision);
            h = hash_u64(h, spec.duration_samples);
            h = hash_u64(h, spec.tail_samples);
            h = hash_u64(h, u64::from(spec.sample_rate_hz));
            h = hash_u64(h, spec.cache_format as u64);
            for edge in &self.edges {
                if edge.active && edge.to == id {
                    h = hash_bytes(h, edge.from.as_bytes());
                    h = hash_u64(h, edge.kind as u64);
                    h = hash_u64(h, edge.gain_db_tenths as u32 as u64);
                    if let Some(up_hash) = hashes.get(&edge.from) {
                        h = hash_u64(h, *up_hash);
                    }
                }
            }
            hashes.insert(id, h);
        }
        let final_hash = hashes.get(node_id).copied().unwrap_or(FNV_OFFSET_BASIS);
        Ok(format!(
            "stem-{}-r{}-{:016x}",
            node.id, node.source_revision, final_hash
        ))
    }

    pub fn plan_freeze(
        &self,
        target_id: &str,
        include_upstream: bool,
    ) -> Result<FreezePlan, FreezeDepError> {
        if !self.nodes.contains_key(target_id) {
            return Err(FreezeDepError::NodeNotFound(target_id.to_owned()));
        }
        let topo = self.topological_order()?;
        let upstream = self.upstream_closure(target_id)?;
        let mut required_set = BTreeSet::new();
        required_set.insert(target_id.to_owned());
        if include_upstream {
            required_set.extend(upstream.iter().cloned());
        } else {
            for up_id in &upstream {
                if let Some(up_node) = self.nodes.get(up_id)
                    && up_node.state != FreezeState::Frozen
                {
                    return Err(FreezeDepError::UpstreamNotFrozen {
                        node_id: target_id.to_owned(),
                        upstream_id: up_id.clone(),
                    });
                }
            }
        }
        let mut steps = Vec::new();
        let mut total_estimated_bytes = 0u64;
        let mut total_cpu_saved_units = 0u32;
        for id in topo {
            if !required_set.contains(&id) {
                continue;
            }
            let Some(spec) = self.nodes.get(&id) else {
                continue;
            };
            let cache_key = self.compute_cache_key(&id)?;
            let already_frozen = spec.state == FreezeState::Frozen
                && self
                    .cache
                    .get(&id)
                    .is_some_and(|entry| entry.cache_key == cache_key);
            let estimated_bytes = if already_frozen {
                0
            } else {
                spec.estimated_cache_bytes()
            };
            let cpu_saved_units = if already_frozen {
                0
            } else {
                spec.cpu_cost_units
            };
            total_estimated_bytes = total_estimated_bytes.saturating_add(estimated_bytes);
            total_cpu_saved_units = total_cpu_saved_units.saturating_add(cpu_saved_units);
            steps.push(FreezePlanStep {
                node_id: id,
                cache_key,
                estimated_bytes,
                cpu_saved_units,
                already_frozen,
            });
        }
        let projected = self
            .total_cache_bytes()
            .saturating_add(total_estimated_bytes);
        let required_eviction_bytes = projected.saturating_sub(self.policy.max_total_bytes);
        Ok(FreezePlan {
            target_id: target_id.to_owned(),
            steps,
            total_estimated_bytes,
            total_cpu_saved_units,
            required_eviction_bytes,
        })
    }

    pub fn plan_unfreeze(
        &self,
        target_id: &str,
        cascade_downstream: bool,
    ) -> Result<UnfreezePlan, FreezeDepError> {
        if !self.nodes.contains_key(target_id) {
            return Err(FreezeDepError::NodeNotFound(target_id.to_owned()));
        }
        let downstream = self.downstream_closure(target_id)?;
        let frozen_downstream: Vec<String> = downstream
            .iter()
            .filter(|id| {
                self.nodes.get(*id).is_some_and(|n| {
                    n.state == FreezeState::Frozen || n.state == FreezeState::Stale
                })
            })
            .cloned()
            .collect();
        if !cascade_downstream && !frozen_downstream.is_empty() {
            return Err(FreezeDepError::DownstreamBlocked {
                node_id: target_id.to_owned(),
                downstream_ids: frozen_downstream,
            });
        }
        let mut target_set = BTreeSet::new();
        target_set.insert(target_id.to_owned());
        if cascade_downstream {
            target_set.extend(frozen_downstream);
        }
        let mut topo = self.topological_order()?;
        topo.reverse();
        let mut ordered_nodes = Vec::new();
        let mut stale_or_removed_keys = Vec::new();
        let mut restored_cpu_units = 0u32;
        for id in topo {
            if !target_set.contains(&id) {
                continue;
            }
            if let Some(spec) = self.nodes.get(&id)
                && (spec.state == FreezeState::Frozen || spec.state == FreezeState::Stale)
            {
                restored_cpu_units = restored_cpu_units.saturating_add(spec.cpu_cost_units);
            }
            if let Some(entry) = self.cache.get(&id) {
                stale_or_removed_keys.push(entry.cache_key.clone());
            }
            ordered_nodes.push(id);
        }
        Ok(UnfreezePlan {
            target_id: target_id.to_owned(),
            ordered_nodes,
            stale_or_removed_keys,
            restored_cpu_units,
        })
    }

    pub fn begin_freeze(&mut self, node_id: &str) -> Result<(), FreezeDepError> {
        let state = self
            .nodes
            .get(node_id)
            .ok_or_else(|| FreezeDepError::NodeNotFound(node_id.to_owned()))?
            .state;
        if !matches!(state, FreezeState::Live | FreezeState::Stale) {
            return Err(FreezeDepError::InvalidStateTransition {
                node_id: node_id.to_owned(),
                from: state,
                to: FreezeState::Freezing,
            });
        }
        if let Some(node) = self.nodes.get_mut(node_id) {
            node.state = FreezeState::Freezing;
        }
        Ok(())
    }

    pub fn commit_freeze(
        &mut self,
        node_id: &str,
        tick: u64,
        size_bytes: u64,
        digest_fnv64: u64,
    ) -> Result<DiskCacheEntry, FreezeDepError> {
        let current_state = self
            .nodes
            .get(node_id)
            .ok_or_else(|| FreezeDepError::NodeNotFound(node_id.to_owned()))?
            .state;
        if !matches!(
            current_state,
            FreezeState::Live | FreezeState::Stale | FreezeState::Freezing
        ) {
            return Err(FreezeDepError::InvalidStateTransition {
                node_id: node_id.to_owned(),
                from: current_state,
                to: FreezeState::Frozen,
            });
        }
        let prev_size = self.cache.get(node_id).map_or(0, |e| e.size_bytes);
        let projected = self
            .total_cache_bytes()
            .saturating_sub(prev_size)
            .saturating_add(size_bytes);
        if projected > self.policy.max_total_bytes {
            let available_bytes = self
                .policy
                .max_total_bytes
                .saturating_sub(self.total_cache_bytes().saturating_sub(prev_size));
            return Err(FreezeDepError::CacheQuotaExceeded {
                required_bytes: size_bytes,
                available_bytes,
            });
        }
        if !self.cache.contains_key(node_id) && self.cache.len() >= self.policy.max_entry_count {
            return Err(FreezeDepError::CacheQuotaExceeded {
                required_bytes: size_bytes,
                available_bytes: 0,
            });
        }
        let cache_key = self.compute_cache_key(node_id)?;
        let upstream = self.upstream_closure(node_id)?;
        let depends_on_keys: BTreeSet<String> = upstream
            .iter()
            .filter_map(|id| self.cache.get(id).map(|entry| entry.cache_key.clone()))
            .collect();
        let node = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| FreezeDepError::NodeNotFound(node_id.to_owned()))?;
        node.state = FreezeState::Frozen;
        let entry = DiskCacheEntry {
            node_id: node_id.to_owned(),
            cache_key,
            digest_fnv64,
            size_bytes,
            frame_count: node.duration_samples.saturating_add(node.tail_samples),
            channel_count: node.channel_count,
            sample_rate_hz: node.sample_rate_hz,
            format: node.cache_format,
            created_tick: tick,
            last_access_tick: tick,
            pinned: false,
            verified: true,
            depends_on_keys,
        };
        self.cache.insert(node_id.to_owned(), entry.clone());
        Ok(entry)
    }

    pub fn set_cache_pinned(&mut self, node_id: &str, pinned: bool) -> Result<(), FreezeDepError> {
        let entry = self
            .cache
            .get_mut(node_id)
            .ok_or_else(|| FreezeDepError::CacheEntryNotFound(node_id.to_owned()))?;
        entry.pinned = pinned;
        Ok(())
    }

    pub fn mark_source_changed(
        &mut self,
        node_id: &str,
        new_source_revision: u64,
        new_plugin_fingerprint: u64,
    ) -> Result<BTreeSet<String>, FreezeDepError> {
        let downstream = self.downstream_closure(node_id)?;
        let node = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| FreezeDepError::NodeNotFound(node_id.to_owned()))?;
        node.source_revision = new_source_revision;
        node.plugin_fingerprint = new_plugin_fingerprint;
        let mut invalidated = BTreeSet::new();
        if node.state == FreezeState::Frozen {
            node.state = FreezeState::Stale;
            invalidated.insert(node_id.to_owned());
        }
        for down_id in downstream {
            if let Some(down_node) = self.nodes.get_mut(&down_id)
                && down_node.state == FreezeState::Frozen
            {
                down_node.state = FreezeState::Stale;
                invalidated.insert(down_id);
            }
        }
        Ok(invalidated)
    }

    pub fn unfreeze_node(
        &mut self,
        node_id: &str,
        cascade_downstream: bool,
        remove_cache: bool,
    ) -> Result<UnfreezeReport, FreezeDepError> {
        let plan = self.plan_unfreeze(node_id, cascade_downstream)?;
        let mut removed_cache_keys = Vec::new();
        let mut marked_stale_keys = Vec::new();
        let mut freed_bytes = 0u64;
        for id in &plan.ordered_nodes {
            if remove_cache
                && let Some(entry) = self.cache.get(id)
                && entry.pinned
            {
                return Err(FreezeDepError::CacheEntryPinned(id.clone()));
            }
        }
        for id in &plan.ordered_nodes {
            if let Some(node) = self.nodes.get_mut(id) {
                node.state = FreezeState::Live;
            }
            if remove_cache {
                if let Some(entry) = self.cache.remove(id) {
                    freed_bytes = freed_bytes.saturating_add(entry.size_bytes);
                    removed_cache_keys.push(entry.cache_key);
                }
            } else if let Some(entry) = self.cache.get_mut(id) {
                entry.verified = false;
                marked_stale_keys.push(entry.cache_key.clone());
            }
        }
        Ok(UnfreezeReport {
            target_id: node_id.to_owned(),
            unfrozen_nodes: plan.ordered_nodes,
            removed_cache_keys,
            marked_stale_keys,
            freed_bytes,
        })
    }

    pub fn verify_cache_entry(
        &self,
        node_id: &str,
        observed_digest_fnv64: u64,
    ) -> Result<bool, FreezeDepError> {
        let entry = self
            .cache
            .get(node_id)
            .ok_or_else(|| FreezeDepError::CacheEntryNotFound(node_id.to_owned()))?;
        if !self.policy.verify_checksum_on_read {
            return Ok(true);
        }
        if entry.digest_fnv64 != observed_digest_fnv64 {
            return Err(FreezeDepError::CacheChecksumMismatch {
                node_id: node_id.to_owned(),
                expected: entry.digest_fnv64,
                observed: observed_digest_fnv64,
            });
        }
        Ok(true)
    }

    pub fn touch_cache_entry(&mut self, node_id: &str, tick: u64) -> Result<(), FreezeDepError> {
        let entry = self
            .cache
            .get_mut(node_id)
            .ok_or_else(|| FreezeDepError::CacheEntryNotFound(node_id.to_owned()))?;
        if tick > entry.last_access_tick {
            entry.last_access_tick = tick;
        }
        Ok(())
    }

    pub fn evict_to_fit(&mut self, required_bytes: u64) -> Result<EvictionReport, FreezeDepError> {
        if required_bytes > self.policy.max_total_bytes {
            return Err(FreezeDepError::CacheQuotaExceeded {
                required_bytes,
                available_bytes: self.policy.max_total_bytes,
            });
        }
        let target_used = self.policy.max_total_bytes.saturating_sub(required_bytes);
        let mut evicted_node_ids = Vec::new();
        let mut evicted_cache_keys = Vec::new();
        let mut freed_bytes = 0u64;
        while self.total_cache_bytes() > target_used {
            let mut candidates: Vec<(u8, u64, String)> = Vec::new();
            for (node_id, entry) in &self.cache {
                if entry.pinned {
                    continue;
                }
                let node_state = self.nodes.get(node_id).map(|n| n.state);
                let is_active_frozen = node_state == Some(FreezeState::Frozen);
                if self.policy.protect_active_frozen && is_active_frozen {
                    continue;
                }
                let priority = if self.policy.evict_stale_first {
                    match node_state {
                        None | Some(FreezeState::Live) => 0,
                        Some(FreezeState::Stale) => 1,
                        Some(FreezeState::Freezing) | Some(FreezeState::Unfreezing) => 2,
                        Some(FreezeState::Frozen) => 3,
                    }
                } else {
                    0
                };
                candidates.push((priority, entry.last_access_tick, node_id.clone()));
            }
            candidates.sort();
            let Some((_, _, chosen_id)) = candidates.into_iter().next() else {
                let available_bytes = self
                    .policy
                    .max_total_bytes
                    .saturating_sub(self.total_cache_bytes());
                return Err(FreezeDepError::CacheQuotaExceeded {
                    required_bytes,
                    available_bytes,
                });
            };
            if let Some(removed) = self.cache.remove(&chosen_id) {
                freed_bytes = freed_bytes.saturating_add(removed.size_bytes);
                evicted_node_ids.push(chosen_id.clone());
                evicted_cache_keys.push(removed.cache_key);
                if let Some(node) = self.nodes.get_mut(&chosen_id)
                    && matches!(node.state, FreezeState::Frozen | FreezeState::Stale)
                {
                    node.state = FreezeState::Live;
                }
            }
        }
        Ok(EvictionReport {
            evicted_node_ids,
            evicted_cache_keys,
            freed_bytes,
            remaining_bytes: self.total_cache_bytes(),
        })
    }

    pub fn audit_health(&self) -> FreezeGraphHealth {
        let mut live_count = 0usize;
        let mut frozen_count = 0usize;
        let mut stale_count = 0usize;
        let mut transient_count = 0usize;
        let mut saved_cpu_units = 0u32;
        let mut missing_cache_nodes = Vec::new();
        for (id, node) in &self.nodes {
            match node.state {
                FreezeState::Live => live_count = live_count.saturating_add(1),
                FreezeState::Frozen => {
                    frozen_count = frozen_count.saturating_add(1);
                    saved_cpu_units = saved_cpu_units.saturating_add(node.cpu_cost_units);
                    if !self.cache.contains_key(id) {
                        missing_cache_nodes.push(id.clone());
                    }
                }
                FreezeState::Stale => {
                    stale_count = stale_count.saturating_add(1);
                    if !self.cache.contains_key(id) {
                        missing_cache_nodes.push(id.clone());
                    }
                }
                FreezeState::Freezing | FreezeState::Unfreezing => {
                    transient_count = transient_count.saturating_add(1);
                }
            }
        }
        let mut total_cache_bytes = 0u64;
        let mut stale_cache_bytes = 0u64;
        let mut orphan_cache_keys = Vec::new();
        for (id, entry) in &self.cache {
            total_cache_bytes = total_cache_bytes.saturating_add(entry.size_bytes);
            match self.nodes.get(id).map(|n| n.state) {
                None => {
                    orphan_cache_keys.push(entry.cache_key.clone());
                    stale_cache_bytes = stale_cache_bytes.saturating_add(entry.size_bytes);
                }
                Some(FreezeState::Stale) | Some(FreezeState::Live) => {
                    stale_cache_bytes = stale_cache_bytes.saturating_add(entry.size_bytes);
                }
                Some(_) => {}
            }
        }
        let utilization_bps = if self.policy.max_total_bytes == 0 {
            0
        } else {
            let scaled = u128::from(total_cache_bytes).saturating_mul(10_000)
                / u128::from(self.policy.max_total_bytes);
            scaled.min(10_000) as u32
        };
        FreezeGraphHealth {
            node_count: self.nodes.len(),
            edge_count: self.edges.len(),
            live_count,
            frozen_count,
            stale_count,
            transient_count,
            cache_entry_count: self.cache.len(),
            total_cache_bytes,
            stale_cache_bytes,
            utilization_bps,
            saved_cpu_units,
            orphan_cache_keys,
            missing_cache_nodes,
        }
    }

    pub fn snapshot_digest(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        for (id, node) in &self.nodes {
            h = hash_bytes(h, id.as_bytes());
            h = hash_u64(h, node.kind as u64);
            h = hash_u64(h, node.state as u64);
            h = hash_u64(h, node.source_revision);
            h = hash_u64(h, node.plugin_fingerprint);
        }
        for edge in &self.edges {
            h = hash_bytes(h, edge.from.as_bytes());
            h = hash_bytes(h, edge.to.as_bytes());
            h = hash_u64(h, edge.kind as u64);
            h = hash_u64(h, u64::from(edge.active));
        }
        for (id, entry) in &self.cache {
            h = hash_bytes(h, id.as_bytes());
            h = hash_bytes(h, entry.cache_key.as_bytes());
            h = hash_u64(h, entry.digest_fnv64);
            h = hash_u64(h, entry.size_bytes);
            h = hash_u64(h, u64::from(entry.pinned));
        }
        h
    }

    fn can_reach(&self, start: &str, goal: &str) -> bool {
        if start == goal {
            return true;
        }
        let mut visited = BTreeSet::new();
        let mut stack = vec![start.to_owned()];
        while let Some(cur) = stack.pop() {
            if cur == goal {
                return true;
            }
            for edge in &self.edges {
                if edge.from == cur && visited.insert(edge.to.clone()) {
                    stack.push(edge.to.clone());
                }
            }
        }
        false
    }
}

pub fn estimate_pcm_bytes(
    duration_samples: u64,
    tail_samples: u64,
    channel_count: u16,
    format: CacheAudioFormat,
) -> u64 {
    let frames = duration_samples.saturating_add(tail_samples);
    frames
        .saturating_mul(u64::from(channel_count))
        .saturating_mul(format.bytes_per_sample())
}

fn hash_bytes(mut state: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        state ^= u64::from(b);
        state = state.wrapping_mul(FNV_PRIME);
    }
    state
}

fn hash_u64(state: u64, value: u64) -> u64 {
    hash_bytes(state, &value.to_le_bytes())
}

#[cfg(test)]
mod tests;
