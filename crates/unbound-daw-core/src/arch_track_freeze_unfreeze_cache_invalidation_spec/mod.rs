use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MAX_SIDECHAIN_DEPTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CacheArtifactId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CacheFingerprint(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FreezeState {
    Live,
    Freezing,
    Frozen,
    Stale,
    Unfreezing,
    Orphaned,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum FreezeCacheError {
    InvalidSampleRate(u32),
    InvalidBitDepth(u16),
    InvalidChannelCount(u16),
    InvalidBlockSize(u32),
    TrackNotRegistered(TrackId),
    ArtifactNotFound(CacheArtifactId),
    ArtifactAlreadyExists(CacheArtifactId),
    SidechainSelfLoop(TrackId),
    SidechainCycleDetected(TrackId),
    SidechainDepthExceeded {
        track_id: TrackId,
        limit: usize,
    },
    InvalidStateTransition {
        track_id: TrackId,
        from: FreezeState,
        to: FreezeState,
    },
    EmptyTrackInput(TrackId),
    ZeroSizeArtifact(CacheArtifactId),
    InvalidQuotaPolicy {
        soft_limit: u64,
        hard_limit: u64,
    },
    ArtifactPinned(CacheArtifactId),
    ArtifactInFlight(CacheArtifactId),
}

impl fmt::Display for FreezeCacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率无效：{rate} Hz，必须为大于零的合理值")
            }
            Self::InvalidBitDepth(bits) => write!(f, "位深无效：{bits} bit，仅支持 16/24/32/64"),
            Self::InvalidChannelCount(ch) => write!(f, "声道数无效：{ch}，必须大于零且不超过 64"),
            Self::InvalidBlockSize(size) => write!(f, "块大小无效：{size}，必须大于零"),
            Self::TrackNotRegistered(id) => write!(f, "轨道未注册：{}", id.0),
            Self::ArtifactNotFound(id) => write!(f, "缓存产物不存在：{}", id.0),
            Self::ArtifactAlreadyExists(id) => write!(f, "缓存产物标识已存在：{}", id.0),
            Self::SidechainSelfLoop(id) => write!(f, "检测到侧链自环依赖：轨道 {}", id.0),
            Self::SidechainCycleDetected(id) => write!(f, "检测到侧链循环依赖，涉及轨道 {}", id.0),
            Self::SidechainDepthExceeded { track_id, limit } => {
                write!(f, "轨道 {} 的侧链依赖深度超过上限 {limit}", track_id.0)
            }
            Self::InvalidStateTransition { track_id, from, to } => {
                write!(f, "轨道 {} 状态转换非法：{from:?} -> {to:?}", track_id.0)
            }
            Self::EmptyTrackInput(id) => write!(f, "轨道 {} 缺少渲染输入快照", id.0),
            Self::ZeroSizeArtifact(id) => write!(f, "缓存产物 {} 的磁盘字节数不能为零", id.0),
            Self::InvalidQuotaPolicy {
                soft_limit,
                hard_limit,
            } => {
                write!(
                    f,
                    "磁盘配额策略非法：软上限 {soft_limit} 大于硬上限 {hard_limit}"
                )
            }
            Self::ArtifactPinned(id) => write!(f, "缓存产物 {} 已被锁定，禁止回收", id.0),
            Self::ArtifactInFlight(id) => {
                write!(f, "缓存产物 {} 正在冻结或解冻过程中，禁止回收", id.0)
            }
        }
    }
}

impl Error for FreezeCacheError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioFormatSpec {
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub channels: u16,
    pub block_size: u32,
    pub tail_samples: u64,
}

impl AudioFormatSpec {
    pub fn validate(&self) -> Result<(), FreezeCacheError> {
        if self.sample_rate_hz == 0 || self.sample_rate_hz > 768_000 {
            return Err(FreezeCacheError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !matches!(self.bit_depth, 16 | 24 | 32 | 64) {
            return Err(FreezeCacheError::InvalidBitDepth(self.bit_depth));
        }
        if self.channels == 0 || self.channels > 64 {
            return Err(FreezeCacheError::InvalidChannelCount(self.channels));
        }
        if self.block_size == 0 {
            return Err(FreezeCacheError::InvalidBlockSize(self.block_size));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSnapshot {
    pub plugin_id: PluginId,
    pub version_tag: String,
    pub bypassed: bool,
    pub preset_hash: u64,
    pub parameters: BTreeMap<u32, i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSnapshot {
    pub clip_id: ClipId,
    pub start_sample: u64,
    pub duration_samples: u64,
    pub gain_milli_db: i32,
    pub muted: bool,
    pub source_hash: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AutomationPoint {
    pub sample_pos: u64,
    pub param_id: u32,
    pub value_scaled: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SidechainEdge {
    pub source_track: TrackId,
    pub target_track: TrackId,
    pub target_plugin: PluginId,
    pub bus_channel_offset: u16,
    pub pre_fader: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackRenderInput {
    pub track_id: TrackId,
    pub format: AudioFormatSpec,
    pub clips: Vec<ClipSnapshot>,
    pub plugins: Vec<PluginSnapshot>,
    pub automation: Vec<AutomationPoint>,
    pub routing_send_digest: u64,
    pub freeze_boundary_sample: u64,
    pub tail_policy_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum InvalidationReason {
    FormatChanged,
    ClipContentChanged,
    PluginChainChanged,
    AutomationChanged,
    SidechainUpstreamChanged(TrackId),
    SidechainTopologyChanged,
    BoundaryChanged,
    MissingArtifact,
    ChecksumMismatch,
    ByteSizeMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidationReport {
    pub track_id: TrackId,
    pub previous_fingerprint: Option<CacheFingerprint>,
    pub next_fingerprint: CacheFingerprint,
    pub reasons: BTreeSet<InvalidationReason>,
    pub upstream_sources: BTreeSet<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheArtifactRecord {
    pub artifact_id: CacheArtifactId,
    pub track_id: TrackId,
    pub fingerprint: CacheFingerprint,
    pub byte_size: u64,
    pub created_tick: u64,
    pub last_access_tick: u64,
    pub format: AudioFormatSpec,
    pub ref_count: u32,
    pub pinned: bool,
    pub state: FreezeState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskQuotaPolicy {
    pub soft_limit_bytes: u64,
    pub hard_limit_bytes: u64,
    pub orphan_grace_ticks: u64,
    pub max_retained_stale_per_track: usize,
    pub keep_latest_frozen_always: bool,
}

impl DiskQuotaPolicy {
    pub fn validate(&self) -> Result<(), FreezeCacheError> {
        if self.soft_limit_bytes > self.hard_limit_bytes {
            return Err(FreezeCacheError::InvalidQuotaPolicy {
                soft_limit: self.soft_limit_bytes,
                hard_limit: self.hard_limit_bytes,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReclamationAction {
    Keep,
    EvictOrphan,
    EvictStale,
    EvictLruFrozen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReclamationDecision {
    pub artifact_id: CacheArtifactId,
    pub track_id: TrackId,
    pub action: ReclamationAction,
    pub reclaimed_bytes: u64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReclamationPlan {
    pub total_bytes_before: u64,
    pub total_bytes_after: u64,
    pub reclaimed_bytes: u64,
    pub decisions: Vec<ReclamationDecision>,
    pub meets_soft_limit: bool,
    pub meets_hard_limit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheStatsSnapshot {
    pub total_artifacts: usize,
    pub frozen_tracks: usize,
    pub stale_tracks: usize,
    pub orphan_artifacts: usize,
    pub pinned_artifacts: usize,
    pub total_bytes: u64,
    pub reclaimable_bytes: u64,
}

struct FingerprintHasher {
    state: u64,
}

impl FingerprintHasher {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= u64::from(*byte);
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_tag(&mut self, tag: u8) {
        self.write_bytes(&[tag]);
    }

    fn write_u16(&mut self, value: u16) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_i32(&mut self, value: i32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_i64(&mut self, value: i64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_bool(&mut self, value: bool) {
        self.write_tag(if value { 1 } else { 0 });
    }

    fn write_str(&mut self, value: &str) {
        let len = value.len() as u64;
        self.write_u64(len);
        self.write_bytes(value.as_bytes());
    }

    fn finish(self) -> CacheFingerprint {
        CacheFingerprint(self.state)
    }
}

pub fn compute_track_local_fingerprint(
    input: &TrackRenderInput,
) -> Result<CacheFingerprint, FreezeCacheError> {
    input.format.validate()?;
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag(0x10);
    hasher.write_u64(input.track_id.0);
    hasher.write_tag(0x11);
    hasher.write_u32(input.format.sample_rate_hz);
    hasher.write_u16(input.format.bit_depth);
    hasher.write_u16(input.format.channels);
    hasher.write_u32(input.format.block_size);
    hasher.write_u64(input.format.tail_samples);
    hasher.write_tag(0x12);
    hasher.write_u64(input.routing_send_digest);
    hasher.write_u64(input.freeze_boundary_sample);
    hasher.write_u32(input.tail_policy_ms);

    let mut sorted_clips = input.clips.clone();
    sorted_clips.sort_by_key(|c| (c.start_sample, c.clip_id));
    hasher.write_tag(0x20);
    hasher.write_u64(sorted_clips.len() as u64);
    for clip in &sorted_clips {
        hasher.write_u64(clip.clip_id.0);
        hasher.write_u64(clip.start_sample);
        hasher.write_u64(clip.duration_samples);
        hasher.write_i32(clip.gain_milli_db);
        hasher.write_bool(clip.muted);
        hasher.write_u64(clip.source_hash);
    }

    hasher.write_tag(0x30);
    hasher.write_u64(input.plugins.len() as u64);
    for plugin in &input.plugins {
        hasher.write_u64(plugin.plugin_id.0);
        hasher.write_str(&plugin.version_tag);
        hasher.write_bool(plugin.bypassed);
        hasher.write_u64(plugin.preset_hash);
        hasher.write_u64(plugin.parameters.len() as u64);
        for (param_id, val) in &plugin.parameters {
            hasher.write_u32(*param_id);
            hasher.write_i64(*val);
        }
    }

    let mut sorted_auto = input.automation.clone();
    sorted_auto.sort();
    hasher.write_tag(0x40);
    hasher.write_u64(sorted_auto.len() as u64);
    for point in &sorted_auto {
        hasher.write_u64(point.sample_pos);
        hasher.write_u32(point.param_id);
        hasher.write_i64(point.value_scaled);
    }

    Ok(hasher.finish())
}

#[derive(Debug, Clone, Default)]
pub struct SidechainDependencyGraph {
    edges: BTreeSet<SidechainEdge>,
    incoming: BTreeMap<TrackId, BTreeSet<TrackId>>,
    outgoing: BTreeMap<TrackId, BTreeSet<TrackId>>,
}

impl SidechainDependencyGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_edge(&mut self, edge: SidechainEdge) -> Result<(), FreezeCacheError> {
        if edge.source_track == edge.target_track {
            return Err(FreezeCacheError::SidechainSelfLoop(edge.source_track));
        }
        let mut candidate = self.clone();
        candidate.edges.insert(edge.clone());
        candidate
            .incoming
            .entry(edge.target_track)
            .or_default()
            .insert(edge.source_track);
        candidate
            .outgoing
            .entry(edge.source_track)
            .or_default()
            .insert(edge.target_track);
        candidate.validate_acyclic(edge.target_track)?;
        *self = candidate;
        Ok(())
    }

    pub fn remove_edge(&mut self, edge: &SidechainEdge) -> bool {
        if !self.edges.remove(edge) {
            return false;
        }
        let still_linked = self
            .edges
            .iter()
            .any(|e| e.source_track == edge.source_track && e.target_track == edge.target_track);
        if !still_linked {
            if let Some(set) = self.incoming.get_mut(&edge.target_track) {
                set.remove(&edge.source_track);
                if set.is_empty() {
                    self.incoming.remove(&edge.target_track);
                }
            }
            if let Some(set) = self.outgoing.get_mut(&edge.source_track) {
                set.remove(&edge.target_track);
                if set.is_empty() {
                    self.outgoing.remove(&edge.source_track);
                }
            }
        }
        true
    }

    pub fn edges_for_target(&self, target_track: TrackId) -> Vec<SidechainEdge> {
        self.edges
            .iter()
            .filter(|e| e.target_track == target_track)
            .cloned()
            .collect()
    }

    pub fn upstream_closure(&self, track_id: TrackId) -> BTreeSet<TrackId> {
        let mut visited = BTreeSet::new();
        let mut queue = VecDeque::new();
        if let Some(parents) = self.incoming.get(&track_id) {
            for parent in parents {
                if visited.insert(*parent) {
                    queue.push_back(*parent);
                }
            }
        }
        while let Some(current) = queue.pop_front() {
            if let Some(parents) = self.incoming.get(&current) {
                for parent in parents {
                    if visited.insert(*parent) {
                        queue.push_back(*parent);
                    }
                }
            }
        }
        visited
    }

    pub fn downstream_closure(&self, dirty_tracks: &BTreeSet<TrackId>) -> BTreeSet<TrackId> {
        let mut visited = BTreeSet::new();
        let mut queue = VecDeque::new();
        for track in dirty_tracks {
            if visited.insert(*track) {
                queue.push_back(*track);
            }
        }
        while let Some(current) = queue.pop_front() {
            if let Some(children) = self.outgoing.get(&current) {
                for child in children {
                    if visited.insert(*child) {
                        queue.push_back(*child);
                    }
                }
            }
        }
        visited
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    fn validate_acyclic(&self, start: TrackId) -> Result<(), FreezeCacheError> {
        let mut visiting = BTreeSet::new();
        let mut visited = BTreeSet::new();
        self.dfs_check(start, 0, &mut visiting, &mut visited)
    }

    fn dfs_check(
        &self,
        node: TrackId,
        depth: usize,
        visiting: &mut BTreeSet<TrackId>,
        visited: &mut BTreeSet<TrackId>,
    ) -> Result<(), FreezeCacheError> {
        if depth > MAX_SIDECHAIN_DEPTH {
            return Err(FreezeCacheError::SidechainDepthExceeded {
                track_id: node,
                limit: MAX_SIDECHAIN_DEPTH,
            });
        }
        if visiting.contains(&node) {
            return Err(FreezeCacheError::SidechainCycleDetected(node));
        }
        if visited.contains(&node) {
            return Ok(());
        }
        visiting.insert(node);
        if let Some(parents) = self.incoming.get(&node) {
            for parent in parents {
                self.dfs_check(*parent, depth + 1, visiting, visited)?;
            }
        }
        visiting.remove(&node);
        visited.insert(node);
        Ok(())
    }
}

pub fn compute_effective_fingerprint(
    target: TrackId,
    inputs: &BTreeMap<TrackId, TrackRenderInput>,
    graph: &SidechainDependencyGraph,
) -> Result<CacheFingerprint, FreezeCacheError> {
    let mut memo = BTreeMap::new();
    let mut visiting = BTreeSet::new();
    compute_effective_recursive(target, 0, inputs, graph, &mut memo, &mut visiting)
}

fn compute_effective_recursive(
    track_id: TrackId,
    depth: usize,
    inputs: &BTreeMap<TrackId, TrackRenderInput>,
    graph: &SidechainDependencyGraph,
    memo: &mut BTreeMap<TrackId, CacheFingerprint>,
    visiting: &mut BTreeSet<TrackId>,
) -> Result<CacheFingerprint, FreezeCacheError> {
    if depth > MAX_SIDECHAIN_DEPTH {
        return Err(FreezeCacheError::SidechainDepthExceeded {
            track_id,
            limit: MAX_SIDECHAIN_DEPTH,
        });
    }
    if let Some(cached) = memo.get(&track_id) {
        return Ok(*cached);
    }
    if !visiting.insert(track_id) {
        return Err(FreezeCacheError::SidechainCycleDetected(track_id));
    }
    let input = inputs
        .get(&track_id)
        .ok_or(FreezeCacheError::EmptyTrackInput(track_id))?;
    let local_fp = compute_track_local_fingerprint(input)?;

    let mut hasher = FingerprintHasher::new();
    hasher.write_tag(0x50);
    hasher.write_u64(track_id.0);
    hasher.write_u64(local_fp.0);

    let edges = graph.edges_for_target(track_id);
    hasher.write_tag(0x51);
    hasher.write_u64(edges.len() as u64);
    for edge in edges {
        let upstream_fp = compute_effective_recursive(
            edge.source_track,
            depth + 1,
            inputs,
            graph,
            memo,
            visiting,
        )?;
        hasher.write_u64(edge.source_track.0);
        hasher.write_u64(edge.target_plugin.0);
        hasher.write_u16(edge.bus_channel_offset);
        hasher.write_bool(edge.pre_fader);
        hasher.write_u64(upstream_fp.0);
    }

    visiting.remove(&track_id);
    let combined = hasher.finish();
    memo.insert(track_id, combined);
    Ok(combined)
}

pub fn verify_artifact_integrity(
    record: &CacheArtifactRecord,
    target_fingerprint: CacheFingerprint,
    actual_byte_size: u64,
) -> Result<(), BTreeSet<InvalidationReason>> {
    let mut reasons = BTreeSet::new();
    if record.fingerprint != target_fingerprint {
        reasons.insert(InvalidationReason::ChecksumMismatch);
    }
    if record.byte_size != actual_byte_size {
        reasons.insert(InvalidationReason::ByteSizeMismatch);
    }
    if reasons.is_empty() {
        Ok(())
    } else {
        Err(reasons)
    }
}

pub fn diff_render_inputs(
    previous: &TrackRenderInput,
    next: &TrackRenderInput,
) -> BTreeSet<InvalidationReason> {
    let mut reasons = BTreeSet::new();
    if previous.format != next.format {
        reasons.insert(InvalidationReason::FormatChanged);
    }
    if previous.clips != next.clips {
        reasons.insert(InvalidationReason::ClipContentChanged);
    }
    if previous.plugins != next.plugins {
        reasons.insert(InvalidationReason::PluginChainChanged);
    }
    if previous.automation != next.automation {
        reasons.insert(InvalidationReason::AutomationChanged);
    }
    if previous.freeze_boundary_sample != next.freeze_boundary_sample
        || previous.tail_policy_ms != next.tail_policy_ms
        || previous.routing_send_digest != next.routing_send_digest
    {
        reasons.insert(InvalidationReason::BoundaryChanged);
    }
    reasons
}

#[derive(Debug, Clone, Default)]
pub struct FreezeCacheRegistry {
    track_states: BTreeMap<TrackId, FreezeState>,
    track_inputs: BTreeMap<TrackId, TrackRenderInput>,
    active_artifact: BTreeMap<TrackId, CacheArtifactId>,
    artifacts: BTreeMap<CacheArtifactId, CacheArtifactRecord>,
    graph: SidechainDependencyGraph,
}

impl FreezeCacheRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn upsert_track_input(&mut self, input: TrackRenderInput) -> Result<(), FreezeCacheError> {
        input.format.validate()?;
        let track_id = input.track_id;
        self.track_states
            .entry(track_id)
            .or_insert(FreezeState::Live);
        self.track_inputs.insert(track_id, input);
        Ok(())
    }

    pub fn add_sidechain_edge(&mut self, edge: SidechainEdge) -> Result<(), FreezeCacheError> {
        if !self.track_inputs.contains_key(&edge.source_track) {
            return Err(FreezeCacheError::TrackNotRegistered(edge.source_track));
        }
        if !self.track_inputs.contains_key(&edge.target_track) {
            return Err(FreezeCacheError::TrackNotRegistered(edge.target_track));
        }
        self.graph.add_edge(edge)
    }

    pub fn remove_sidechain_edge(&mut self, edge: &SidechainEdge) -> bool {
        self.graph.remove_edge(edge)
    }

    pub fn track_state(&self, track_id: TrackId) -> Option<FreezeState> {
        self.track_states.get(&track_id).copied()
    }

    pub fn active_artifact_for(&self, track_id: TrackId) -> Option<&CacheArtifactRecord> {
        let id = self.active_artifact.get(&track_id)?;
        self.artifacts.get(id)
    }

    pub fn artifact(&self, artifact_id: CacheArtifactId) -> Option<&CacheArtifactRecord> {
        self.artifacts.get(&artifact_id)
    }

    pub fn graph(&self) -> &SidechainDependencyGraph {
        &self.graph
    }

    pub fn freeze_track(
        &mut self,
        track_id: TrackId,
        artifact_id: CacheArtifactId,
        byte_size: u64,
        now_tick: u64,
    ) -> Result<CacheFingerprint, FreezeCacheError> {
        if byte_size == 0 {
            return Err(FreezeCacheError::ZeroSizeArtifact(artifact_id));
        }
        if self.artifacts.contains_key(&artifact_id) {
            return Err(FreezeCacheError::ArtifactAlreadyExists(artifact_id));
        }
        let input = self
            .track_inputs
            .get(&track_id)
            .ok_or(FreezeCacheError::TrackNotRegistered(track_id))?
            .clone();
        let current_state = match self.track_states.get(&track_id).copied() {
            Some(state) => state,
            None => FreezeState::Live,
        };
        if matches!(
            current_state,
            FreezeState::Freezing | FreezeState::Unfreezing
        ) {
            return Err(FreezeCacheError::InvalidStateTransition {
                track_id,
                from: current_state,
                to: FreezeState::Frozen,
            });
        }

        let fingerprint = compute_effective_fingerprint(track_id, &self.track_inputs, &self.graph)?;

        if let Some(old_id) = self.active_artifact.insert(track_id, artifact_id) {
            if let Some(old_record) = self.artifacts.get_mut(&old_id) {
                old_record.ref_count = old_record.ref_count.saturating_sub(1);
                if old_record.ref_count == 0 {
                    old_record.state = FreezeState::Stale;
                }
                old_record.last_access_tick = now_tick;
            }
        }

        let record = CacheArtifactRecord {
            artifact_id,
            track_id,
            fingerprint,
            byte_size,
            created_tick: now_tick,
            last_access_tick: now_tick,
            format: input.format,
            ref_count: 1,
            pinned: false,
            state: FreezeState::Frozen,
        };
        self.artifacts.insert(artifact_id, record);
        self.track_states.insert(track_id, FreezeState::Frozen);
        Ok(fingerprint)
    }

    pub fn unfreeze_track(
        &mut self,
        track_id: TrackId,
        now_tick: u64,
    ) -> Result<Option<CacheArtifactId>, FreezeCacheError> {
        let state = self
            .track_states
            .get(&track_id)
            .copied()
            .ok_or(FreezeCacheError::TrackNotRegistered(track_id))?;
        if matches!(state, FreezeState::Freezing | FreezeState::Unfreezing) {
            return Err(FreezeCacheError::InvalidStateTransition {
                track_id,
                from: state,
                to: FreezeState::Live,
            });
        }
        let released = self.active_artifact.remove(&track_id);
        if let Some(artifact_id) = released {
            if let Some(record) = self.artifacts.get_mut(&artifact_id) {
                record.ref_count = record.ref_count.saturating_sub(1);
                if record.ref_count == 0 {
                    record.state = FreezeState::Orphaned;
                }
                record.last_access_tick = now_tick;
            }
        }
        self.track_states.insert(track_id, FreezeState::Live);
        Ok(released)
    }

    pub fn pin_artifact(&mut self, artifact_id: CacheArtifactId) -> Result<(), FreezeCacheError> {
        let record = self
            .artifacts
            .get_mut(&artifact_id)
            .ok_or(FreezeCacheError::ArtifactNotFound(artifact_id))?;
        record.pinned = true;
        Ok(())
    }

    pub fn unpin_artifact(&mut self, artifact_id: CacheArtifactId) -> Result<(), FreezeCacheError> {
        let record = self
            .artifacts
            .get_mut(&artifact_id)
            .ok_or(FreezeCacheError::ArtifactNotFound(artifact_id))?;
        record.pinned = false;
        Ok(())
    }

    pub fn touch_artifact(
        &mut self,
        artifact_id: CacheArtifactId,
        now_tick: u64,
    ) -> Result<(), FreezeCacheError> {
        let record = self
            .artifacts
            .get_mut(&artifact_id)
            .ok_or(FreezeCacheError::ArtifactNotFound(artifact_id))?;
        if now_tick > record.last_access_tick {
            record.last_access_tick = now_tick;
        }
        Ok(())
    }

    pub fn evaluate_track_staleness(
        &mut self,
        track_id: TrackId,
    ) -> Result<Option<InvalidationReport>, FreezeCacheError> {
        if !self.track_inputs.contains_key(&track_id) {
            return Err(FreezeCacheError::TrackNotRegistered(track_id));
        }
        let next_fp = compute_effective_fingerprint(track_id, &self.track_inputs, &self.graph)?;
        let Some(active_id) = self.active_artifact.get(&track_id).copied() else {
            return Ok(None);
        };
        let Some(record) = self.artifacts.get_mut(&active_id) else {
            self.track_states.insert(track_id, FreezeState::Stale);
            let mut reasons = BTreeSet::new();
            reasons.insert(InvalidationReason::MissingArtifact);
            return Ok(Some(InvalidationReport {
                track_id,
                previous_fingerprint: None,
                next_fingerprint: next_fp,
                reasons,
                upstream_sources: self.graph.upstream_closure(track_id),
            }));
        };
        if record.fingerprint == next_fp {
            return Ok(None);
        }
        let prev_fp = record.fingerprint;
        record.state = FreezeState::Stale;
        self.track_states.insert(track_id, FreezeState::Stale);
        let upstream = self.graph.upstream_closure(track_id);
        let mut reasons = BTreeSet::new();
        if upstream.is_empty() {
            reasons.insert(InvalidationReason::ChecksumMismatch);
        } else {
            for src in &upstream {
                reasons.insert(InvalidationReason::SidechainUpstreamChanged(*src));
            }
        }
        Ok(Some(InvalidationReport {
            track_id,
            previous_fingerprint: Some(prev_fp),
            next_fingerprint: next_fp,
            reasons,
            upstream_sources: upstream,
        }))
    }

    pub fn propagate_invalidation(
        &mut self,
        dirty_tracks: &BTreeSet<TrackId>,
    ) -> Result<BTreeMap<TrackId, InvalidationReport>, FreezeCacheError> {
        let affected = self.graph.downstream_closure(dirty_tracks);
        let mut reports = BTreeMap::new();
        for track_id in affected {
            if !self.track_inputs.contains_key(&track_id) {
                continue;
            }
            let Some(active_id) = self.active_artifact.get(&track_id).copied() else {
                continue;
            };
            let next_fp = compute_effective_fingerprint(track_id, &self.track_inputs, &self.graph)?;
            let Some(record) = self.artifacts.get_mut(&active_id) else {
                continue;
            };
            if record.fingerprint == next_fp && !dirty_tracks.contains(&track_id) {
                continue;
            }
            let prev_fp = record.fingerprint;
            record.state = FreezeState::Stale;
            self.track_states.insert(track_id, FreezeState::Stale);
            let upstream = self.graph.upstream_closure(track_id);
            let mut reasons = BTreeSet::new();
            let mut matched_upstream = false;
            for dirty in dirty_tracks {
                if upstream.contains(dirty) {
                    reasons.insert(InvalidationReason::SidechainUpstreamChanged(*dirty));
                    matched_upstream = true;
                }
            }
            if !matched_upstream {
                reasons.insert(InvalidationReason::ChecksumMismatch);
            }
            reports.insert(
                track_id,
                InvalidationReport {
                    track_id,
                    previous_fingerprint: Some(prev_fp),
                    next_fingerprint: next_fp,
                    reasons,
                    upstream_sources: upstream,
                },
            );
        }
        Ok(reports)
    }

    pub fn plan_disk_reclamation(
        &self,
        policy: &DiskQuotaPolicy,
        now_tick: u64,
    ) -> Result<ReclamationPlan, FreezeCacheError> {
        policy.validate()?;
        let total_bytes_before: u64 = self.artifacts.values().map(|r| r.byte_size).sum();
        let mut remaining_bytes = total_bytes_before;
        let mut chosen: BTreeMap<CacheArtifactId, ReclamationDecision> = BTreeMap::new();

        let mut orphans: Vec<&CacheArtifactRecord> = self
            .artifacts
            .values()
            .filter(|r| {
                r.state == FreezeState::Orphaned
                    && !r.pinned
                    && now_tick.saturating_sub(r.last_access_tick) >= policy.orphan_grace_ticks
            })
            .collect();
        orphans.sort_by_key(|r| (r.last_access_tick, r.artifact_id));
        for record in orphans {
            remaining_bytes = remaining_bytes.saturating_sub(record.byte_size);
            chosen.insert(
                record.artifact_id,
                ReclamationDecision {
                    artifact_id: record.artifact_id,
                    track_id: record.track_id,
                    action: ReclamationAction::EvictOrphan,
                    reclaimed_bytes: record.byte_size,
                    reason: String::from("孤立缓存已超过宽限期"),
                },
            );
        }

        let mut stale_by_track: BTreeMap<TrackId, Vec<&CacheArtifactRecord>> = BTreeMap::new();
        for record in self.artifacts.values() {
            if record.state == FreezeState::Stale
                && !record.pinned
                && !chosen.contains_key(&record.artifact_id)
            {
                stale_by_track
                    .entry(record.track_id)
                    .or_default()
                    .push(record);
            }
        }
        for records in stale_by_track.values_mut() {
            records.sort_by_key(|r| (r.last_access_tick, r.artifact_id));
            if records.len() > policy.max_retained_stale_per_track {
                let drop_count = records.len() - policy.max_retained_stale_per_track;
                for record in records.iter().take(drop_count) {
                    remaining_bytes = remaining_bytes.saturating_sub(record.byte_size);
                    chosen.insert(
                        record.artifact_id,
                        ReclamationDecision {
                            artifact_id: record.artifact_id,
                            track_id: record.track_id,
                            action: ReclamationAction::EvictStale,
                            reclaimed_bytes: record.byte_size,
                            reason: String::from("超出单轨道失效缓存保留数量上限"),
                        },
                    );
                }
            }
        }

        if remaining_bytes > policy.soft_limit_bytes {
            let mut rest_stale: Vec<&CacheArtifactRecord> = self
                .artifacts
                .values()
                .filter(|r| {
                    r.state == FreezeState::Stale
                        && !r.pinned
                        && !chosen.contains_key(&r.artifact_id)
                })
                .collect();
            rest_stale.sort_by_key(|r| (r.last_access_tick, r.artifact_id));
            for record in rest_stale {
                if remaining_bytes <= policy.soft_limit_bytes {
                    break;
                }
                remaining_bytes = remaining_bytes.saturating_sub(record.byte_size);
                chosen.insert(
                    record.artifact_id,
                    ReclamationDecision {
                        artifact_id: record.artifact_id,
                        track_id: record.track_id,
                        action: ReclamationAction::EvictStale,
                        reclaimed_bytes: record.byte_size,
                        reason: String::from("超过磁盘软上限，优先回收失效缓存"),
                    },
                );
            }
        }

        if remaining_bytes > policy.hard_limit_bytes && !policy.keep_latest_frozen_always {
            let mut frozen: Vec<&CacheArtifactRecord> = self
                .artifacts
                .values()
                .filter(|r| {
                    r.state == FreezeState::Frozen
                        && !r.pinned
                        && !chosen.contains_key(&r.artifact_id)
                })
                .collect();
            frozen.sort_by_key(|r| (r.last_access_tick, r.artifact_id));
            for record in frozen {
                if remaining_bytes <= policy.hard_limit_bytes {
                    break;
                }
                remaining_bytes = remaining_bytes.saturating_sub(record.byte_size);
                chosen.insert(
                    record.artifact_id,
                    ReclamationDecision {
                        artifact_id: record.artifact_id,
                        track_id: record.track_id,
                        action: ReclamationAction::EvictLruFrozen,
                        reclaimed_bytes: record.byte_size,
                        reason: String::from("超过磁盘硬上限，按 LRU 回收冻结缓存"),
                    },
                );
            }
        }

        let mut decisions = Vec::with_capacity(self.artifacts.len());
        for record in self.artifacts.values() {
            if let Some(decision) = chosen.remove(&record.artifact_id) {
                decisions.push(decision);
            } else {
                decisions.push(ReclamationDecision {
                    artifact_id: record.artifact_id,
                    track_id: record.track_id,
                    action: ReclamationAction::Keep,
                    reclaimed_bytes: 0,
                    reason: if record.pinned {
                        String::from("缓存已锁定，予以保留")
                    } else {
                        String::from("未触发回收条件，予以保留")
                    },
                });
            }
        }

        let reclaimed_bytes = total_bytes_before.saturating_sub(remaining_bytes);
        Ok(ReclamationPlan {
            total_bytes_before,
            total_bytes_after: remaining_bytes,
            reclaimed_bytes,
            decisions,
            meets_soft_limit: remaining_bytes <= policy.soft_limit_bytes,
            meets_hard_limit: remaining_bytes <= policy.hard_limit_bytes,
        })
    }

    pub fn apply_reclamation_plan(
        &mut self,
        plan: &ReclamationPlan,
    ) -> Result<u64, FreezeCacheError> {
        let mut reclaimed = 0u64;
        for decision in &plan.decisions {
            if decision.action == ReclamationAction::Keep {
                continue;
            }
            let record = self
                .artifacts
                .get(&decision.artifact_id)
                .ok_or(FreezeCacheError::ArtifactNotFound(decision.artifact_id))?;
            if record.pinned {
                return Err(FreezeCacheError::ArtifactPinned(decision.artifact_id));
            }
            if matches!(
                record.state,
                FreezeState::Freezing | FreezeState::Unfreezing
            ) {
                return Err(FreezeCacheError::ArtifactInFlight(decision.artifact_id));
            }
        }
        for decision in &plan.decisions {
            if decision.action == ReclamationAction::Keep {
                continue;
            }
            if let Some(removed) = self.artifacts.remove(&decision.artifact_id) {
                reclaimed = reclaimed.saturating_add(removed.byte_size);
                if self.active_artifact.get(&removed.track_id) == Some(&removed.artifact_id) {
                    self.active_artifact.remove(&removed.track_id);
                    self.track_states
                        .insert(removed.track_id, FreezeState::Live);
                }
            }
        }
        Ok(reclaimed)
    }

    pub fn stats_snapshot(&self) -> CacheStatsSnapshot {
        let mut frozen_tracks = 0usize;
        let mut stale_tracks = 0usize;
        for state in self.track_states.values() {
            match state {
                FreezeState::Frozen => frozen_tracks += 1,
                FreezeState::Stale => stale_tracks += 1,
                _ => {}
            }
        }
        let mut orphan_artifacts = 0usize;
        let mut pinned_artifacts = 0usize;
        let mut total_bytes = 0u64;
        let mut reclaimable_bytes = 0u64;
        for record in self.artifacts.values() {
            total_bytes = total_bytes.saturating_add(record.byte_size);
            if record.state == FreezeState::Orphaned {
                orphan_artifacts += 1;
            }
            if record.pinned {
                pinned_artifacts += 1;
            } else if matches!(record.state, FreezeState::Orphaned | FreezeState::Stale) {
                reclaimable_bytes = reclaimable_bytes.saturating_add(record.byte_size);
            }
        }
        CacheStatsSnapshot {
            total_artifacts: self.artifacts.len(),
            frozen_tracks,
            stale_tracks,
            orphan_artifacts,
            pinned_artifacts,
            total_bytes,
            reclaimable_bytes,
        }
    }
}

#[cfg(test)]
mod tests;
