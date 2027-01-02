use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReplicaId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OpId {
    pub replica: ReplicaId,
    pub seq: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LogicalTimestamp {
    pub lamport: u64,
    pub replica: ReplicaId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DawDomain {
    ProjectMeta,
    TrackGraph,
    ClipTimeline,
    AutomationCurve,
    MixerRouting,
    PluginState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FieldKey {
    pub entity: EntityId,
    pub domain: DawDomain,
    pub field_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldValue {
    Bool(bool),
    Int(i64),
    MicroUnits(i64),
    Text(String),
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrdtOperation {
    pub id: OpId,
    pub ts: LogicalTimestamp,
    pub key: FieldKey,
    pub value: FieldValue,
    pub deps: BTreeSet<OpId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeqRange {
    pub replica: ReplicaId,
    pub start_inclusive: u64,
    pub end_inclusive: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VersionVector {
    entries: BTreeMap<ReplicaId, u64>,
}

impl VersionVector {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn get(&self, replica: ReplicaId) -> u64 {
        match self.entries.get(&replica) {
            Some(seq) => *seq,
            None => 0,
        }
    }

    pub fn observe(&mut self, replica: ReplicaId, seq: u64) -> Result<(), CrdtSyncError> {
        if replica.0 == 0 {
            return Err(CrdtSyncError::InvalidReplicaId);
        }
        let current = self.get(replica);
        if seq > current {
            self.entries.insert(replica, seq);
        }
        Ok(())
    }

    pub fn next_seq(&mut self, replica: ReplicaId) -> Result<u64, CrdtSyncError> {
        if replica.0 == 0 {
            return Err(CrdtSyncError::InvalidReplicaId);
        }
        let current = self.get(replica);
        let next = current
            .checked_add(1)
            .ok_or(CrdtSyncError::ArithmeticOverflow)?;
        self.entries.insert(replica, next);
        Ok(next)
    }

    pub fn dominates(&self, other: &VersionVector) -> bool {
        for (replica, other_seq) in &other.entries {
            if self.get(*replica) < *other_seq {
                return false;
            }
        }
        true
    }

    pub fn merge_from(&mut self, other: &VersionVector) {
        for (replica, other_seq) in &other.entries {
            let current = self.get(*replica);
            if *other_seq > current {
                self.entries.insert(*replica, *other_seq);
            }
        }
    }

    pub fn diff_missing_ranges(&self, peer: &VersionVector) -> Vec<SeqRange> {
        let mut ranges = Vec::new();
        for (replica, peer_seq) in &peer.entries {
            let local_seq = self.get(*replica);
            if *peer_seq > local_seq {
                if let Some(start) = local_seq.checked_add(1) {
                    ranges.push(SeqRange {
                        replica: *replica,
                        start_inclusive: start,
                        end_inclusive: *peer_seq,
                    });
                }
            }
        }
        ranges
    }

    pub fn entries(&self) -> &BTreeMap<ReplicaId, u64> {
        &self.entries
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaPacket {
    pub origin: ReplicaId,
    pub base_vector: VersionVector,
    pub ops: Vec<CrdtOperation>,
    pub checksum: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictStrategy {
    LastWriterWins,
    CausalBarrier,
    AdditiveBias,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictResolutionRecord {
    pub key: FieldKey,
    pub winner: OpId,
    pub loser: OpId,
    pub strategy: ConflictStrategy,
    pub tie_broken_by_replica: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaSyncSpecConfig {
    pub max_ops_per_packet: usize,
    pub max_text_bytes: usize,
    pub max_deps_per_op: usize,
    pub max_pending_buffer: usize,
    pub max_clock_skew_ahead: u64,
    pub require_checksum: bool,
}

impl DeltaSyncSpecConfig {
    pub fn default_daw_spec() -> Self {
        Self {
            max_ops_per_packet: 512,
            max_text_bytes: 4096,
            max_deps_per_op: 64,
            max_pending_buffer: 1024,
            max_clock_skew_ahead: 10_000,
            require_checksum: true,
        }
    }

    pub fn validate(&self) -> Result<(), CrdtSyncError> {
        if self.max_ops_per_packet == 0 {
            return Err(CrdtSyncError::InvalidConfig(String::from(
                "单包最大操作数必须大于零",
            )));
        }
        if self.max_text_bytes == 0 {
            return Err(CrdtSyncError::InvalidConfig(String::from(
                "文本字段最大字节数必须大于零",
            )));
        }
        if self.max_deps_per_op == 0 {
            return Err(CrdtSyncError::InvalidConfig(String::from(
                "单操作最大因果依赖数必须大于零",
            )));
        }
        if self.max_pending_buffer == 0 {
            return Err(CrdtSyncError::InvalidConfig(String::from(
                "待决因果缓冲区容量必须大于零",
            )));
        }
        if self.max_clock_skew_ahead == 0 {
            return Err(CrdtSyncError::InvalidConfig(String::from(
                "逻辑时钟最大超前容差必须大于零",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrdtSyncError {
    InvalidConfig(String),
    InvalidReplicaId,
    InvalidSequence,
    EmptyPacket,
    PacketTooLarge {
        count: usize,
        max: usize,
    },
    TextTooLong {
        len: usize,
        max: usize,
    },
    TooManyDependencies {
        count: usize,
        max: usize,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    ClockSkewExceeded {
        incoming: u64,
        local: u64,
        max_ahead: u64,
    },
    PendingBufferOverflow {
        count: usize,
        max: usize,
    },
    DuplicateOperation(OpId),
    DomainConflictStrategyMissing(DawDomain),
    ArithmeticOverflow,
}

impl fmt::Display for CrdtSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CrdtSyncError::InvalidConfig(msg) => write!(f, "同步规范配置无效：{}", msg),
            CrdtSyncError::InvalidReplicaId => write!(f, "副本标识不能为零"),
            CrdtSyncError::InvalidSequence => write!(f, "操作序号必须大于零"),
            CrdtSyncError::EmptyPacket => write!(f, "增量同步包不能为空"),
            CrdtSyncError::PacketTooLarge { count, max } => {
                write!(f, "增量同步包操作数 {} 超过上限 {}", count, max)
            }
            CrdtSyncError::TextTooLong { len, max } => {
                write!(f, "文本字段字节数 {} 超过上限 {}", len, max)
            }
            CrdtSyncError::TooManyDependencies { count, max } => {
                write!(f, "操作因果依赖数 {} 超过上限 {}", count, max)
            }
            CrdtSyncError::ChecksumMismatch { expected, actual } => {
                write!(f, "增量包校验和不匹配：期望 {}，实际 {}", expected, actual)
            }
            CrdtSyncError::ClockSkewExceeded {
                incoming,
                local,
                max_ahead,
            } => write!(
                f,
                "逻辑时钟超前过多：远端 {}，本地 {}，最大允许超前 {}",
                incoming, local, max_ahead
            ),
            CrdtSyncError::PendingBufferOverflow { count, max } => {
                write!(f, "待决因果缓冲区已满：当前 {}，上限 {}", count, max)
            }
            CrdtSyncError::DuplicateOperation(id) => {
                write!(f, "检测到重复操作：副本 {} 序号 {}", id.replica.0, id.seq)
            }
            CrdtSyncError::DomainConflictStrategyMissing(domain) => {
                write!(f, "域 {:?} 缺少冲突合并策略", domain)
            }
            CrdtSyncError::ArithmeticOverflow => write!(f, "逻辑时钟或序号算术溢出"),
        }
    }
}

impl std::error::Error for CrdtSyncError {}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RegisterEntry {
    id: OpId,
    ts: LogicalTimestamp,
    value: FieldValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngestReport {
    pub applied: usize,
    pub duplicates: usize,
    pub buffered: usize,
    pub resolved_conflicts: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvergenceReport {
    pub converged: bool,
    pub digest_set: BTreeSet<u64>,
    pub divergent_keys: BTreeSet<FieldKey>,
}

#[derive(Debug, Clone)]
pub struct CrdtReplicaState {
    replica_id: ReplicaId,
    clock: u64,
    vector: VersionVector,
    seen_ops: BTreeSet<OpId>,
    registers: BTreeMap<FieldKey, RegisterEntry>,
    pending_causal: BTreeMap<OpId, CrdtOperation>,
    conflicts: Vec<ConflictResolutionRecord>,
    domain_strategies: BTreeMap<DawDomain, ConflictStrategy>,
    config: DeltaSyncSpecConfig,
}

impl CrdtReplicaState {
    pub fn new(replica_id: ReplicaId, config: DeltaSyncSpecConfig) -> Result<Self, CrdtSyncError> {
        if replica_id.0 == 0 {
            return Err(CrdtSyncError::InvalidReplicaId);
        }
        config.validate()?;
        let mut domain_strategies = BTreeMap::new();
        domain_strategies.insert(DawDomain::ProjectMeta, ConflictStrategy::LastWriterWins);
        domain_strategies.insert(DawDomain::TrackGraph, ConflictStrategy::CausalBarrier);
        domain_strategies.insert(DawDomain::ClipTimeline, ConflictStrategy::LastWriterWins);
        domain_strategies.insert(DawDomain::AutomationCurve, ConflictStrategy::AdditiveBias);
        domain_strategies.insert(DawDomain::MixerRouting, ConflictStrategy::CausalBarrier);
        domain_strategies.insert(DawDomain::PluginState, ConflictStrategy::LastWriterWins);
        Ok(Self {
            replica_id,
            clock: 0,
            vector: VersionVector::new(),
            seen_ops: BTreeSet::new(),
            registers: BTreeMap::new(),
            pending_causal: BTreeMap::new(),
            conflicts: Vec::new(),
            domain_strategies,
            config,
        })
    }

    pub fn replica_id(&self) -> ReplicaId {
        self.replica_id
    }

    pub fn clock(&self) -> u64 {
        self.clock
    }

    pub fn version_vector(&self) -> &VersionVector {
        &self.vector
    }

    pub fn conflict_log(&self) -> &[ConflictResolutionRecord] {
        &self.conflicts
    }

    pub fn pending_count(&self) -> usize {
        self.pending_causal.len()
    }

    pub fn read_value(&self, key: &FieldKey) -> Option<&FieldValue> {
        self.registers.get(key).map(|entry| &entry.value)
    }

    pub fn local_write(
        &mut self,
        key: FieldKey,
        value: FieldValue,
        deps: BTreeSet<OpId>,
    ) -> Result<CrdtOperation, CrdtSyncError> {
        self.validate_value(&value)?;
        if deps.len() > self.config.max_deps_per_op {
            return Err(CrdtSyncError::TooManyDependencies {
                count: deps.len(),
                max: self.config.max_deps_per_op,
            });
        }
        let next_clock = self
            .clock
            .checked_add(1)
            .ok_or(CrdtSyncError::ArithmeticOverflow)?;
        let seq = self.vector.next_seq(self.replica_id)?;
        let op = CrdtOperation {
            id: OpId {
                replica: self.replica_id,
                seq,
            },
            ts: LogicalTimestamp {
                lamport: next_clock,
                replica: self.replica_id,
            },
            key,
            value,
            deps,
        };
        if self.seen_ops.contains(&op.id) {
            return Err(CrdtSyncError::DuplicateOperation(op.id));
        }
        self.clock = next_clock;
        self.apply_single_op(&op)?;
        Ok(op)
    }

    pub fn build_delta_packet(
        &self,
        peer_vector: &VersionVector,
        history: &[CrdtOperation],
    ) -> Result<DeltaPacket, CrdtSyncError> {
        let mut selected = Vec::new();
        for op in history {
            if op.id.replica.0 == 0 {
                return Err(CrdtSyncError::InvalidReplicaId);
            }
            if op.id.seq == 0 {
                return Err(CrdtSyncError::InvalidSequence);
            }
            if op.id.seq > peer_vector.get(op.id.replica) {
                selected.push(op.clone());
            }
        }
        if selected.is_empty() {
            return Err(CrdtSyncError::EmptyPacket);
        }
        if selected.len() > self.config.max_ops_per_packet {
            return Err(CrdtSyncError::PacketTooLarge {
                count: selected.len(),
                max: self.config.max_ops_per_packet,
            });
        }
        selected.sort_by_key(|op| (op.ts, op.id));
        let checksum = compute_packet_checksum(self.replica_id, peer_vector, &selected);
        Ok(DeltaPacket {
            origin: self.replica_id,
            base_vector: peer_vector.clone(),
            ops: selected,
            checksum,
        })
    }

    pub fn ingest_delta(&mut self, packet: &DeltaPacket) -> Result<IngestReport, CrdtSyncError> {
        if packet.origin.0 == 0 {
            return Err(CrdtSyncError::InvalidReplicaId);
        }
        if packet.ops.is_empty() {
            return Err(CrdtSyncError::EmptyPacket);
        }
        if packet.ops.len() > self.config.max_ops_per_packet {
            return Err(CrdtSyncError::PacketTooLarge {
                count: packet.ops.len(),
                max: self.config.max_ops_per_packet,
            });
        }
        if self.config.require_checksum {
            let expected = compute_packet_checksum(packet.origin, &packet.base_vector, &packet.ops);
            if expected != packet.checksum {
                return Err(CrdtSyncError::ChecksumMismatch {
                    expected,
                    actual: packet.checksum,
                });
            }
        }

        let mut report = IngestReport {
            applied: 0,
            duplicates: 0,
            buffered: 0,
            resolved_conflicts: 0,
        };
        let conflicts_before = self.conflicts.len();

        for op in &packet.ops {
            if op.id.replica.0 == 0 {
                return Err(CrdtSyncError::InvalidReplicaId);
            }
            if op.id.seq == 0 {
                return Err(CrdtSyncError::InvalidSequence);
            }
            self.validate_value(&op.value)?;
            if op.deps.len() > self.config.max_deps_per_op {
                return Err(CrdtSyncError::TooManyDependencies {
                    count: op.deps.len(),
                    max: self.config.max_deps_per_op,
                });
            }
            let max_allowed = self
                .clock
                .checked_add(self.config.max_clock_skew_ahead)
                .ok_or(CrdtSyncError::ArithmeticOverflow)?;
            if op.ts.lamport > max_allowed {
                return Err(CrdtSyncError::ClockSkewExceeded {
                    incoming: op.ts.lamport,
                    local: self.clock,
                    max_ahead: self.config.max_clock_skew_ahead,
                });
            }

            if self.seen_ops.contains(&op.id) || self.pending_causal.contains_key(&op.id) {
                report.duplicates += 1;
                continue;
            }

            if self.deps_satisfied(&op.deps) {
                self.apply_single_op(op)?;
                report.applied += 1;
            } else {
                if self.pending_causal.len() >= self.config.max_pending_buffer {
                    return Err(CrdtSyncError::PendingBufferOverflow {
                        count: self.pending_causal.len(),
                        max: self.config.max_pending_buffer,
                    });
                }
                self.pending_causal.insert(op.id, op.clone());
                report.buffered += 1;
            }
        }

        report.applied += self.flush_pending()?;
        report.resolved_conflicts = self.conflicts.len().saturating_sub(conflicts_before);
        Ok(report)
    }

    pub fn flush_pending(&mut self) -> Result<usize, CrdtSyncError> {
        let mut applied_total = 0;
        loop {
            let ready_ids: Vec<OpId> = self
                .pending_causal
                .iter()
                .filter(|(_, op)| self.deps_satisfied(&op.deps))
                .map(|(id, _)| *id)
                .collect();
            if ready_ids.is_empty() {
                break;
            }
            for id in ready_ids {
                if let Some(op) = self.pending_causal.remove(&id) {
                    if !self.seen_ops.contains(&op.id) {
                        self.apply_single_op(&op)?;
                        applied_total += 1;
                    }
                }
            }
        }
        Ok(applied_total)
    }

    pub fn compute_state_digest(&self) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        for (key, entry) in &self.registers {
            h = fnv_u64(h, key.entity.0);
            h = fnv_u64(h, domain_tag(key.domain));
            h = fnv_u64(h, u64::from(key.field_id));
            h = fnv_u64(h, entry.ts.lamport);
            h = fnv_u64(h, entry.ts.replica.0);
            h = fnv_value(h, &entry.value);
        }
        h
    }

    fn deps_satisfied(&self, deps: &BTreeSet<OpId>) -> bool {
        deps.iter().all(|dep| self.seen_ops.contains(dep))
    }

    fn validate_value(&self, value: &FieldValue) -> Result<(), CrdtSyncError> {
        if let FieldValue::Text(text) = value {
            if text.len() > self.config.max_text_bytes {
                return Err(CrdtSyncError::TextTooLong {
                    len: text.len(),
                    max: self.config.max_text_bytes,
                });
            }
        }
        Ok(())
    }

    fn apply_single_op(&mut self, op: &CrdtOperation) -> Result<(), CrdtSyncError> {
        let strategy = match self.domain_strategies.get(&op.key.domain) {
            Some(s) => *s,
            None => {
                return Err(CrdtSyncError::DomainConflictStrategyMissing(op.key.domain));
            }
        };

        self.seen_ops.insert(op.id);
        self.vector.observe(op.id.replica, op.id.seq)?;
        if op.ts.lamport > self.clock {
            self.clock = op.ts.lamport;
        }

        let incoming = RegisterEntry {
            id: op.id,
            ts: op.ts,
            value: op.value.clone(),
        };

        match self.registers.get(&op.key).cloned() {
            None => {
                self.registers.insert(op.key, incoming);
            }
            Some(existing) => {
                if strategy == ConflictStrategy::AdditiveBias {
                    if let (FieldValue::MicroUnits(a), FieldValue::MicroUnits(b)) =
                        (&existing.value, &incoming.value)
                    {
                        let summed = a.saturating_add(*b);
                        let (winner_ts, winner_id, loser_id, tie_broken) =
                            if incoming.ts > existing.ts {
                                (
                                    incoming.ts,
                                    incoming.id,
                                    existing.id,
                                    incoming.ts.lamport == existing.ts.lamport,
                                )
                            } else {
                                (
                                    existing.ts,
                                    existing.id,
                                    incoming.id,
                                    incoming.ts.lamport == existing.ts.lamport,
                                )
                            };
                        self.registers.insert(
                            op.key,
                            RegisterEntry {
                                id: winner_id,
                                ts: winner_ts,
                                value: FieldValue::MicroUnits(summed),
                            },
                        );
                        self.conflicts.push(ConflictResolutionRecord {
                            key: op.key,
                            winner: winner_id,
                            loser: loser_id,
                            strategy,
                            tie_broken_by_replica: tie_broken,
                        });
                        return Ok(());
                    }
                }

                let tie_broken = incoming.ts.lamport == existing.ts.lamport;
                if incoming.ts > existing.ts {
                    self.conflicts.push(ConflictResolutionRecord {
                        key: op.key,
                        winner: incoming.id,
                        loser: existing.id,
                        strategy,
                        tie_broken_by_replica: tie_broken,
                    });
                    self.registers.insert(op.key, incoming);
                } else {
                    self.conflicts.push(ConflictResolutionRecord {
                        key: op.key,
                        winner: existing.id,
                        loser: incoming.id,
                        strategy,
                        tie_broken_by_replica: tie_broken,
                    });
                }
            }
        }
        Ok(())
    }
}

pub fn verify_convergence(replicas: &[&CrdtReplicaState]) -> ConvergenceReport {
    let mut digest_set = BTreeSet::new();
    let mut all_keys = BTreeSet::new();
    for replica in replicas {
        digest_set.insert(replica.compute_state_digest());
        for key in replica.registers.keys() {
            all_keys.insert(*key);
        }
    }
    let mut divergent_keys = BTreeSet::new();
    if replicas.len() > 1 {
        for key in all_keys {
            let baseline = replicas[0].read_value(&key);
            for replica in &replicas[1..] {
                if replica.read_value(&key) != baseline {
                    divergent_keys.insert(key);
                    break;
                }
            }
        }
    }
    let converged = digest_set.len() <= 1 && divergent_keys.is_empty();
    ConvergenceReport {
        converged,
        digest_set,
        divergent_keys,
    }
}

pub fn compute_packet_checksum(
    origin: ReplicaId,
    base_vector: &VersionVector,
    ops: &[CrdtOperation],
) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    h = fnv_u64(h, origin.0);
    for (replica, seq) in base_vector.entries() {
        h = fnv_u64(h, replica.0);
        h = fnv_u64(h, *seq);
    }
    for op in ops {
        h = fnv_u64(h, op.id.replica.0);
        h = fnv_u64(h, op.id.seq);
        h = fnv_u64(h, op.ts.lamport);
        h = fnv_u64(h, op.ts.replica.0);
        h = fnv_u64(h, op.key.entity.0);
        h = fnv_u64(h, domain_tag(op.key.domain));
        h = fnv_u64(h, u64::from(op.key.field_id));
        h = fnv_value(h, &op.value);
        for dep in &op.deps {
            h = fnv_u64(h, dep.replica.0);
            h = fnv_u64(h, dep.seq);
        }
    }
    h
}

fn domain_tag(domain: DawDomain) -> u64 {
    match domain {
        DawDomain::ProjectMeta => 1,
        DawDomain::TrackGraph => 2,
        DawDomain::ClipTimeline => 3,
        DawDomain::AutomationCurve => 4,
        DawDomain::MixerRouting => 5,
        DawDomain::PluginState => 6,
    }
}

fn fnv_u64(mut h: u64, v: u64) -> u64 {
    for b in v.to_le_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3u64);
    }
    h
}

fn fnv_bytes(mut h: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3u64);
    }
    h
}

fn fnv_value(mut h: u64, value: &FieldValue) -> u64 {
    match value {
        FieldValue::Bool(b) => {
            h = fnv_u64(h, 1);
            fnv_u64(h, u64::from(*b))
        }
        FieldValue::Int(i) => {
            h = fnv_u64(h, 2);
            fnv_u64(h, *i as u64)
        }
        FieldValue::MicroUnits(m) => {
            h = fnv_u64(h, 3);
            fnv_u64(h, *m as u64)
        }
        FieldValue::Text(s) => {
            h = fnv_u64(h, 4);
            h = fnv_u64(h, s.len() as u64);
            fnv_bytes(h, s.as_bytes())
        }
        FieldValue::Removed => fnv_u64(h, 5),
    }
}

#[cfg(test)]
mod tests;
