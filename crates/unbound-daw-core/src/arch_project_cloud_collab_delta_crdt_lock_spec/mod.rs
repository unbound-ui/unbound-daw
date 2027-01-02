use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS_64: u64 = 0xcbf29ce484222325;
const FNV_PRIME_64: u64 = 0x00000100000001b3;
const MAX_FIELD_NAME_BYTES: usize = 128;
const MAX_TAG_NAME_BYTES: usize = 64;
const MAX_REASON_BYTES: usize = 256;
const MAX_AUDIT_ENTRIES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PeerId(pub u64);

impl PeerId {
    pub fn new(raw: u64) -> Result<Self, CollabSpecError> {
        if raw == 0 {
            return Err(CollabSpecError::InvalidPeerId);
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionId(pub u64);

impl SessionId {
    pub fn new(raw: u64) -> Result<Self, CollabSpecError> {
        if raw == 0 {
            return Err(CollabSpecError::InvalidSessionId);
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LockFencingToken(pub u64);

impl LockFencingToken {
    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OpId {
    pub lamport: u64,
    pub peer: PeerId,
    pub seq: u64,
}

impl OpId {
    pub fn new(lamport: u64, peer: PeerId, seq: u64) -> Result<Self, CollabSpecError> {
        if peer.raw() == 0 {
            return Err(CollabSpecError::InvalidPeerId);
        }
        if lamport == 0 || seq == 0 {
            return Err(CollabSpecError::InvalidOpId);
        }
        Ok(Self { lamport, peer, seq })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CausalityOrder {
    Equal,
    HappensBefore,
    HappensAfter,
    Concurrent,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VectorClock {
    entries: BTreeMap<PeerId, u64>,
}

impl VectorClock {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn get(&self, peer: PeerId) -> u64 {
        self.entries.get(&peer).copied().value_or_zero()
    }

    pub fn set(&mut self, peer: PeerId, seq: u64) -> Result<(), CollabSpecError> {
        if peer.raw() == 0 {
            return Err(CollabSpecError::InvalidPeerId);
        }
        if seq == 0 {
            self.entries.remove(&peer);
        } else {
            self.entries.insert(peer, seq);
        }
        Ok(())
    }

    pub fn increment(&mut self, peer: PeerId) -> Result<u64, CollabSpecError> {
        if peer.raw() == 0 {
            return Err(CollabSpecError::InvalidPeerId);
        }
        let current = self.get(peer);
        let next = current
            .checked_add(1)
            .ok_or(CollabSpecError::ClockOverflow)?;
        self.entries.insert(peer, next);
        Ok(next)
    }

    pub fn merge(&mut self, other: &VectorClock) {
        for (&peer, &other_seq) in &other.entries {
            let entry = self.entries.entry(peer).or_insert(0);
            if other_seq > *entry {
                *entry = other_seq;
            }
        }
    }

    pub fn entries(&self) -> &BTreeMap<PeerId, u64> {
        &self.entries
    }

    pub fn compare_causality(&self, other: &VectorClock) -> CausalityOrder {
        let mut all_peers = BTreeSet::new();
        for &p in self.entries.keys() {
            all_peers.insert(p);
        }
        for &p in other.entries.keys() {
            all_peers.insert(p);
        }
        let mut less = false;
        let mut greater = false;
        for peer in all_peers {
            let a = self.get(peer);
            let b = other.get(peer);
            match a.cmp(&b) {
                Ordering::Less => less = true,
                Ordering::Greater => greater = true,
                Ordering::Equal => {}
            }
        }
        match (less, greater) {
            (false, false) => CausalityOrder::Equal,
            (true, false) => CausalityOrder::HappensBefore,
            (false, true) => CausalityOrder::HappensAfter,
            (true, true) => CausalityOrder::Concurrent,
        }
    }

    pub fn dominates(&self, other: &VectorClock) -> bool {
        matches!(
            self.compare_causality(other),
            CausalityOrder::Equal | CausalityOrder::HappensAfter
        )
    }

    pub fn is_concurrent_with(&self, other: &VectorClock) -> bool {
        self.compare_causality(other) == CausalityOrder::Concurrent
    }

    pub fn is_causally_ready_for(&self, op_peer: PeerId, op_clock: &VectorClock) -> bool {
        for (&peer, &needed) in &op_clock.entries {
            let local_seq = self.get(peer);
            if peer == op_peer {
                if needed > local_seq.saturating_add(1) {
                    return false;
                }
            } else if needed > local_seq {
                return false;
            }
        }
        true
    }
}

trait OptionU64Ext {
    fn value_or_zero(self) -> u64;
}

impl OptionU64Ext for Option<u64> {
    fn value_or_zero(self) -> u64 {
        match self {
            Some(v) => v,
            None => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntityKey {
    ProjectMeta,
    Track(u64),
    Clip { track_id: u64, clip_id: u64 },
    AutomationLane { track_id: u64, param_id: u64 },
    PluginSlot { track_id: u64, slot_index: u16 },
    RoutingBus(u64),
    Marker(u64),
}

impl EntityKey {
    pub fn parent(self) -> Option<EntityKey> {
        match self {
            EntityKey::ProjectMeta => None,
            EntityKey::Track(_) | EntityKey::RoutingBus(_) | EntityKey::Marker(_) => {
                Some(EntityKey::ProjectMeta)
            }
            EntityKey::Clip { track_id, .. }
            | EntityKey::AutomationLane { track_id, .. }
            | EntityKey::PluginSlot { track_id, .. } => Some(EntityKey::Track(track_id)),
        }
    }

    pub fn ancestors(self) -> Vec<EntityKey> {
        let mut out = Vec::new();
        let mut cur = self.parent();
        while let Some(p) = cur {
            out.push(p);
            cur = p.parent();
        }
        out
    }

    pub fn is_ancestor_of(self, other: EntityKey) -> bool {
        let mut cur = other.parent();
        while let Some(p) = cur {
            if p == self {
                return true;
            }
            cur = p.parent();
        }
        false
    }

    pub fn overlaps_scope(self, other: EntityKey) -> bool {
        self == other || self.is_ancestor_of(other) || other.is_ancestor_of(self)
    }

    fn feed_hash(self, hasher: &mut Fnv1a64) {
        match self {
            EntityKey::ProjectMeta => hasher.write_u8(1),
            EntityKey::Track(tid) => {
                hasher.write_u8(2);
                hasher.write_u64(tid);
            }
            EntityKey::Clip { track_id, clip_id } => {
                hasher.write_u8(3);
                hasher.write_u64(track_id);
                hasher.write_u64(clip_id);
            }
            EntityKey::AutomationLane { track_id, param_id } => {
                hasher.write_u8(4);
                hasher.write_u64(track_id);
                hasher.write_u64(param_id);
            }
            EntityKey::PluginSlot {
                track_id,
                slot_index,
            } => {
                hasher.write_u8(5);
                hasher.write_u64(track_id);
                hasher.write_u64(u64::from(slot_index));
            }
            EntityKey::RoutingBus(bid) => {
                hasher.write_u8(6);
                hasher.write_u64(bid);
            }
            EntityKey::Marker(mid) => {
                hasher.write_u8(7);
                hasher.write_u64(mid);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LockMode {
    SharedRead,
    IntentWrite,
    ExclusiveWrite,
    RecordingExclusive,
}

impl LockMode {
    pub fn is_exclusive(self) -> bool {
        matches!(
            self,
            LockMode::ExclusiveWrite | LockMode::RecordingExclusive
        )
    }

    pub fn priority(self) -> u8 {
        match self {
            LockMode::SharedRead => 1,
            LockMode::IntentWrite => 2,
            LockMode::ExclusiveWrite => 3,
            LockMode::RecordingExclusive => 4,
        }
    }

    pub fn compatible_same_entity(self, other: LockMode) -> bool {
        match (self, other) {
            (LockMode::SharedRead, LockMode::SharedRead) => true,
            (LockMode::SharedRead, LockMode::IntentWrite) => true,
            (LockMode::IntentWrite, LockMode::SharedRead) => true,
            (LockMode::IntentWrite, LockMode::IntentWrite) => true,
            _ => false,
        }
    }

    pub fn compatible_ancestor_child(ancestor_mode: LockMode, child_mode: LockMode) -> bool {
        if ancestor_mode.is_exclusive() {
            return false;
        }
        match (ancestor_mode, child_mode) {
            (LockMode::SharedRead, LockMode::SharedRead) => true,
            (LockMode::IntentWrite, _) => true,
            (LockMode::SharedRead, _) => false,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockLease {
    pub lease_id: u64,
    pub target: EntityKey,
    pub holder: PeerId,
    pub mode: LockMode,
    pub fencing_token: LockFencingToken,
    pub acquired_ms: u64,
    pub heartbeat_ms: u64,
    pub expires_ms: u64,
    pub renew_count: u32,
    pub reason: String,
}

impl LockLease {
    pub fn is_expired(&self, now_ms: u64) -> bool {
        now_ms >= self.expires_ms
    }

    pub fn remaining_ms(&self, now_ms: u64) -> u64 {
        self.expires_ms.saturating_sub(now_ms)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockPolicy {
    pub min_ttl_ms: u64,
    pub default_ttl_ms: u64,
    pub max_ttl_ms: u64,
    pub max_leases_per_peer: usize,
    pub max_renewals: u32,
    pub steal_grace_ms: u64,
    pub allow_recording_preempt: bool,
    pub require_fencing_token: bool,
}

impl Default for LockPolicy {
    fn default() -> Self {
        Self {
            min_ttl_ms: 1_000,
            default_ttl_ms: 15_000,
            max_ttl_ms: 120_000,
            max_leases_per_peer: 64,
            max_renewals: 32,
            steal_grace_ms: 2_000,
            allow_recording_preempt: true,
            require_fencing_token: true,
        }
    }
}

impl LockPolicy {
    pub fn validate(&self) -> Result<(), CollabSpecError> {
        if self.min_ttl_ms == 0
            || self.default_ttl_ms < self.min_ttl_ms
            || self.max_ttl_ms < self.default_ttl_ms
        {
            return Err(CollabSpecError::InvalidLockPolicy);
        }
        if self.max_leases_per_peer == 0 {
            return Err(CollabSpecError::InvalidLockPolicy);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockAcquireRequest {
    pub target: EntityKey,
    pub holder: PeerId,
    pub mode: LockMode,
    pub ttl_ms: Option<u64>,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockEvictionSummary {
    pub evicted_lease_ids: Vec<u64>,
    pub affected_peers: BTreeSet<PeerId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LockWaitGraph {
    waiting_edges: BTreeMap<PeerId, BTreeSet<PeerId>>,
}

impl LockWaitGraph {
    pub fn new() -> Self {
        Self {
            waiting_edges: BTreeMap::new(),
        }
    }

    pub fn add_wait(&mut self, waiter: PeerId, holder: PeerId) -> Result<(), CollabSpecError> {
        if waiter.raw() == 0 || holder.raw() == 0 {
            return Err(CollabSpecError::InvalidPeerId);
        }
        if waiter == holder {
            return Err(CollabSpecError::DeadlockDetected { waiter, holder });
        }
        if self.can_reach(holder, waiter) {
            return Err(CollabSpecError::DeadlockDetected { waiter, holder });
        }
        self.waiting_edges.entry(waiter).or_default().insert(holder);
        Ok(())
    }

    pub fn clear_waiter(&mut self, waiter: PeerId) {
        self.waiting_edges.remove(&waiter);
    }

    pub fn clear_holder(&mut self, holder: PeerId) {
        let mut empty_keys = Vec::new();
        for (&waiter, holders) in &mut self.waiting_edges {
            holders.remove(&holder);
            if holders.is_empty() {
                empty_keys.push(waiter);
            }
        }
        for key in empty_keys {
            self.waiting_edges.remove(&key);
        }
    }

    pub fn can_reach(&self, start: PeerId, goal: PeerId) -> bool {
        let mut visited = BTreeSet::new();
        let mut stack = Vec::new();
        stack.push(start);
        while let Some(node) = stack.pop() {
            if node == goal {
                return true;
            }
            if !visited.insert(node) {
                continue;
            }
            if let Some(neighbors) = self.waiting_edges.get(&node) {
                for &next in neighbors {
                    if !visited.contains(&next) {
                        stack.push(next);
                    }
                }
            }
        }
        false
    }

    pub fn waiting_count(&self) -> usize {
        self.waiting_edges.values().map(BTreeSet::len).sum()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockManager {
    policy: LockPolicy,
    leases: BTreeMap<u64, LockLease>,
    by_entity: BTreeMap<EntityKey, BTreeSet<u64>>,
    by_peer: BTreeMap<PeerId, BTreeSet<u64>>,
    min_fencing_by_entity: BTreeMap<EntityKey, u64>,
    wait_graph: LockWaitGraph,
    next_lease_id: u64,
    next_fencing_token: u64,
}

impl LockManager {
    pub fn new(policy: LockPolicy) -> Result<Self, CollabSpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            leases: BTreeMap::new(),
            by_entity: BTreeMap::new(),
            by_peer: BTreeMap::new(),
            min_fencing_by_entity: BTreeMap::new(),
            wait_graph: LockWaitGraph::new(),
            next_lease_id: 1,
            next_fencing_token: 1,
        })
    }

    pub fn policy(&self) -> &LockPolicy {
        &self.policy
    }

    pub fn active_lease_count(&self) -> usize {
        self.leases.len()
    }

    pub fn lease(&self, lease_id: u64) -> Option<&LockLease> {
        self.leases.get(&lease_id)
    }

    pub fn leases_for_entity(&self, target: EntityKey) -> Vec<LockLease> {
        let mut out = Vec::new();
        if let Some(ids) = self.by_entity.get(&target) {
            for id in ids {
                if let Some(lease) = self.leases.get(id) {
                    out.push(lease.clone());
                }
            }
        }
        out
    }

    pub fn leases_for_peer(&self, peer: PeerId) -> Vec<LockLease> {
        let mut out = Vec::new();
        if let Some(ids) = self.by_peer.get(&peer) {
            for id in ids {
                if let Some(lease) = self.leases.get(id) {
                    out.push(lease.clone());
                }
            }
        }
        out
    }

    pub fn wait_graph(&self) -> &LockWaitGraph {
        &self.wait_graph
    }

    pub fn evict_expired(&mut self, now_ms: u64) -> LockEvictionSummary {
        let mut expired_ids = Vec::new();
        for (&id, lease) in &self.leases {
            if lease.is_expired(now_ms) {
                expired_ids.push(id);
            }
        }
        let mut affected_peers = BTreeSet::new();
        for id in &expired_ids {
            if let Some(removed) = self.remove_lease_internal(*id) {
                affected_peers.insert(removed.holder);
                self.bump_min_fencing(removed.target, removed.fencing_token.raw());
                self.wait_graph.clear_holder(removed.holder);
            }
        }
        LockEvictionSummary {
            evicted_lease_ids: expired_ids,
            affected_peers,
        }
    }

    pub fn acquire(
        &mut self,
        req: LockAcquireRequest,
        now_ms: u64,
    ) -> Result<LockLease, CollabSpecError> {
        if req.holder.raw() == 0 {
            return Err(CollabSpecError::InvalidPeerId);
        }
        if req.reason.len() > MAX_REASON_BYTES {
            return Err(CollabSpecError::ReasonTooLong {
                max_bytes: MAX_REASON_BYTES,
            });
        }
        let ttl = match req.ttl_ms {
            Some(v) => v,
            None => self.policy.default_ttl_ms,
        };
        if ttl < self.policy.min_ttl_ms || ttl > self.policy.max_ttl_ms {
            return Err(CollabSpecError::InvalidTtlMs {
                ttl_ms: ttl,
                min_ms: self.policy.min_ttl_ms,
                max_ms: self.policy.max_ttl_ms,
            });
        }

        let _ = self.evict_expired(now_ms);

        let existing_same = self.find_peer_lease_on_entity(req.holder, req.target);
        if existing_same.is_none() {
            let current_count = self.by_peer.get(&req.holder).map_or(0, BTreeSet::len);
            if current_count >= self.policy.max_leases_per_peer {
                return Err(CollabSpecError::PeerLeaseQuotaExceeded {
                    peer: req.holder,
                    limit: self.policy.max_leases_per_peer,
                });
            }
        }

        let mut preempt_ids = Vec::new();
        let mut blocking_holder: Option<(PeerId, LockMode, EntityKey)> = None;

        for lease in self.leases.values() {
            if lease.holder == req.holder {
                continue;
            }
            if !Self::has_scope_conflict(lease.target, lease.mode, req.target, req.mode) {
                continue;
            }
            let can_preempt = self.policy.allow_recording_preempt
                && req.mode == LockMode::RecordingExclusive
                && lease.mode != LockMode::RecordingExclusive;
            if can_preempt {
                preempt_ids.push(lease.lease_id);
            } else {
                blocking_holder = Some((lease.holder, lease.mode, lease.target));
                break;
            }
        }

        if let Some((holder, mode, target)) = blocking_holder {
            self.wait_graph.add_wait(req.holder, holder)?;
            return Err(CollabSpecError::LockConflict {
                target,
                holder,
                holder_mode: mode,
                requested_mode: req.mode,
            });
        }

        for pid in preempt_ids {
            if let Some(preempted) = self.remove_lease_internal(pid) {
                self.bump_min_fencing(preempted.target, preempted.fencing_token.raw());
                self.wait_graph.clear_holder(preempted.holder);
            }
        }

        self.wait_graph.clear_waiter(req.holder);

        if let Some(existing_id) = existing_same {
            let new_token = self.allocate_fencing_token()?;
            let expires_ms = now_ms
                .checked_add(ttl)
                .ok_or(CollabSpecError::TimestampOverflow)?;
            if let Some(lease) = self.leases.get_mut(&existing_id) {
                if req.mode.priority() > lease.mode.priority() {
                    lease.mode = req.mode;
                }
                lease.fencing_token = new_token;
                lease.heartbeat_ms = now_ms;
                lease.expires_ms = expires_ms;
                if !req.reason.is_empty() {
                    lease.reason = req.reason;
                }
                let updated = lease.clone();
                self.bump_min_fencing(updated.target, updated.fencing_token.raw());
                return Ok(updated);
            }
        }

        let lease_id = self.allocate_lease_id()?;
        let token = self.allocate_fencing_token()?;
        let expires_ms = now_ms
            .checked_add(ttl)
            .ok_or(CollabSpecError::TimestampOverflow)?;

        let lease = LockLease {
            lease_id,
            target: req.target,
            holder: req.holder,
            mode: req.mode,
            fencing_token: token,
            acquired_ms: now_ms,
            heartbeat_ms: now_ms,
            expires_ms,
            renew_count: 0,
            reason: req.reason,
        };

        self.leases.insert(lease_id, lease.clone());
        self.by_entity
            .entry(req.target)
            .or_default()
            .insert(lease_id);
        self.by_peer.entry(req.holder).or_default().insert(lease_id);
        self.bump_min_fencing(req.target, token.raw());

        Ok(lease)
    }

    pub fn renew(
        &mut self,
        lease_id: u64,
        holder: PeerId,
        ttl_ms: Option<u64>,
        now_ms: u64,
    ) -> Result<LockLease, CollabSpecError> {
        let ttl = match ttl_ms {
            Some(v) => v,
            None => self.policy.default_ttl_ms,
        };
        if ttl < self.policy.min_ttl_ms || ttl > self.policy.max_ttl_ms {
            return Err(CollabSpecError::InvalidTtlMs {
                ttl_ms: ttl,
                min_ms: self.policy.min_ttl_ms,
                max_ms: self.policy.max_ttl_ms,
            });
        }
        let max_renewals = self.policy.max_renewals;
        let lease = self
            .leases
            .get_mut(&lease_id)
            .ok_or(CollabSpecError::LockNotFound { lease_id })?;
        if lease.holder != holder {
            return Err(CollabSpecError::LockNotOwned {
                lease_id,
                owner: lease.holder,
                requester: holder,
            });
        }
        if lease.is_expired(now_ms) {
            let target = lease.target;
            let token_raw = lease.fencing_token.raw();
            let _ = self.remove_lease_internal(lease_id);
            self.bump_min_fencing(target, token_raw);
            return Err(CollabSpecError::LockExpired { lease_id });
        }
        if lease.renew_count >= max_renewals {
            return Err(CollabSpecError::RenewLimitExceeded {
                lease_id,
                limit: max_renewals,
            });
        }
        let expires_ms = now_ms
            .checked_add(ttl)
            .ok_or(CollabSpecError::TimestampOverflow)?;
        lease.heartbeat_ms = now_ms;
        lease.expires_ms = expires_ms;
        lease.renew_count = lease.renew_count.saturating_add(1);
        Ok(lease.clone())
    }

    pub fn release(&mut self, lease_id: u64, holder: PeerId) -> Result<LockLease, CollabSpecError> {
        let existing = self
            .leases
            .get(&lease_id)
            .ok_or(CollabSpecError::LockNotFound { lease_id })?;
        if existing.holder != holder {
            return Err(CollabSpecError::LockNotOwned {
                lease_id,
                owner: existing.holder,
                requester: holder,
            });
        }
        let removed = self
            .remove_lease_internal(lease_id)
            .ok_or(CollabSpecError::LockNotFound { lease_id })?;
        self.wait_graph.clear_holder(holder);
        Ok(removed)
    }

    pub fn release_all_for_peer(&mut self, peer: PeerId) -> Vec<LockLease> {
        let ids: Vec<u64> = match self.by_peer.get(&peer) {
            Some(s) => s.iter().copied().collect(),
            None => Vec::new(),
        };
        let mut released = Vec::new();
        for id in ids {
            if let Some(lease) = self.remove_lease_internal(id) {
                released.push(lease);
            }
        }
        self.wait_graph.clear_holder(peer);
        self.wait_graph.clear_waiter(peer);
        released
    }

    pub fn force_steal_stale(
        &mut self,
        target: EntityKey,
        new_holder: PeerId,
        mode: LockMode,
        now_ms: u64,
        reason: String,
    ) -> Result<LockLease, CollabSpecError> {
        let grace = self.policy.steal_grace_ms;
        let mut stale_ids = Vec::new();
        for lease in self.leases.values() {
            if lease.holder == new_holder {
                continue;
            }
            if !Self::has_scope_conflict(lease.target, lease.mode, target, mode) {
                continue;
            }
            let stealable_at = lease.expires_ms.saturating_add(grace);
            if now_ms >= stealable_at {
                stale_ids.push(lease.lease_id);
            } else {
                return Err(CollabSpecError::StealGraceNotElapsed {
                    lease_id: lease.lease_id,
                    ready_at_ms: stealable_at,
                    now_ms,
                });
            }
        }
        for id in stale_ids {
            if let Some(removed) = self.remove_lease_internal(id) {
                self.bump_min_fencing(removed.target, removed.fencing_token.raw());
                self.wait_graph.clear_holder(removed.holder);
            }
        }
        self.acquire(
            LockAcquireRequest {
                target,
                holder: new_holder,
                mode,
                ttl_ms: None,
                reason,
            },
            now_ms,
        )
    }

    pub fn verify_write_authorization(
        &self,
        peer: PeerId,
        target: EntityKey,
        token: Option<LockFencingToken>,
        now_ms: u64,
    ) -> Result<(), CollabSpecError> {
        let min_required = self.min_fencing_for_scope(target);
        if let Some(tok) = token
            && tok.raw() < min_required
        {
            return Err(CollabSpecError::StaleFencingToken {
                target,
                provided: tok.raw(),
                min_required,
            });
        }
        for lease in self.leases.values() {
            if lease.is_expired(now_ms) {
                continue;
            }
            if lease.holder != peer
                && Self::has_scope_conflict(
                    lease.target,
                    lease.mode,
                    target,
                    LockMode::ExclusiveWrite,
                )
            {
                return Err(CollabSpecError::LockConflict {
                    target: lease.target,
                    holder: lease.holder,
                    holder_mode: lease.mode,
                    requested_mode: LockMode::ExclusiveWrite,
                });
            }
        }
        if self.policy.require_fencing_token {
            let tok = token.ok_or(CollabSpecError::MissingFencingToken { target })?;
            let owns_covering = self.leases.values().any(|lease| {
                !lease.is_expired(now_ms)
                    && lease.holder == peer
                    && (lease.target == target || lease.target.is_ancestor_of(target))
                    && lease.mode != LockMode::SharedRead
                    && lease.fencing_token == tok
            });
            if !owns_covering {
                return Err(CollabSpecError::StaleFencingToken {
                    target,
                    provided: tok.raw(),
                    min_required,
                });
            }
        }
        Ok(())
    }

    pub fn min_fencing_for_scope(&self, target: EntityKey) -> u64 {
        let mut min_tok = self
            .min_fencing_by_entity
            .get(&target)
            .copied()
            .value_or_zero();
        for anc in target.ancestors() {
            let anc_tok = self
                .min_fencing_by_entity
                .get(&anc)
                .copied()
                .value_or_zero();
            if anc_tok > min_tok {
                min_tok = anc_tok;
            }
        }
        min_tok
    }

    pub fn has_scope_conflict(
        existing_target: EntityKey,
        existing_mode: LockMode,
        requested_target: EntityKey,
        requested_mode: LockMode,
    ) -> bool {
        if existing_target == requested_target {
            return !existing_mode.compatible_same_entity(requested_mode);
        }
        if existing_target.is_ancestor_of(requested_target) {
            return !LockMode::compatible_ancestor_child(existing_mode, requested_mode);
        }
        if requested_target.is_ancestor_of(existing_target) {
            return !LockMode::compatible_ancestor_child(requested_mode, existing_mode);
        }
        false
    }

    pub fn verify_index_invariants(&self) -> Result<(), CollabSpecError> {
        let mut entity_total = 0usize;
        for (entity, ids) in &self.by_entity {
            for id in ids {
                let lease = self
                    .leases
                    .get(id)
                    .ok_or(CollabSpecError::InvariantViolation {
                        detail: String::from("实体锁索引指向不存在的租约编号"),
                    })?;
                if lease.target != *entity {
                    return Err(CollabSpecError::InvariantViolation {
                        detail: String::from("实体锁索引与租约目标实体不一致"),
                    });
                }
                entity_total += 1;
            }
        }
        if entity_total != self.leases.len() {
            return Err(CollabSpecError::InvariantViolation {
                detail: String::from("实体锁索引总数与活跃租约数不匹配"),
            });
        }
        let mut peer_total = 0usize;
        for (peer, ids) in &self.by_peer {
            for id in ids {
                let lease = self
                    .leases
                    .get(id)
                    .ok_or(CollabSpecError::InvariantViolation {
                        detail: String::from("协作者锁索引指向不存在的租约编号"),
                    })?;
                if lease.holder != *peer {
                    return Err(CollabSpecError::InvariantViolation {
                        detail: String::from("协作者锁索引与租约持有者不一致"),
                    });
                }
                peer_total += 1;
            }
        }
        if peer_total != self.leases.len() {
            return Err(CollabSpecError::InvariantViolation {
                detail: String::from("协作者锁索引总数与活跃租约数不匹配"),
            });
        }
        Ok(())
    }

    fn find_peer_lease_on_entity(&self, peer: PeerId, target: EntityKey) -> Option<u64> {
        let ids = self.by_entity.get(&target)?;
        for &id in ids {
            if let Some(lease) = self.leases.get(&id)
                && lease.holder == peer
            {
                return Some(id);
            }
        }
        None
    }

    fn remove_lease_internal(&mut self, lease_id: u64) -> Option<LockLease> {
        let lease = self.leases.remove(&lease_id)?;
        if let Some(ids) = self.by_entity.get_mut(&lease.target) {
            ids.remove(&lease_id);
            if ids.is_empty() {
                self.by_entity.remove(&lease.target);
            }
        }
        if let Some(ids) = self.by_peer.get_mut(&lease.holder) {
            ids.remove(&lease_id);
            if ids.is_empty() {
                self.by_peer.remove(&lease.holder);
            }
        }
        Some(lease)
    }

    fn bump_min_fencing(&mut self, target: EntityKey, token_raw: u64) {
        let entry = self.min_fencing_by_entity.entry(target).or_insert(0);
        if token_raw > *entry {
            *entry = token_raw;
        }
    }

    fn allocate_lease_id(&mut self) -> Result<u64, CollabSpecError> {
        let id = self.next_lease_id;
        self.next_lease_id = self
            .next_lease_id
            .checked_add(1)
            .ok_or(CollabSpecError::ClockOverflow)?;
        Ok(id)
    }

    fn allocate_fencing_token(&mut self) -> Result<LockFencingToken, CollabSpecError> {
        let tok = self.next_fencing_token;
        self.next_fencing_token = self
            .next_fencing_token
            .checked_add(1)
            .ok_or(CollabSpecError::ClockOverflow)?;
        Ok(LockFencingToken(tok))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldValue {
    Int(i64),
    FixedMicros(i64),
    Bool(bool),
    Text(String),
    RangeTicks {
        start_tick: u64,
        duration_ticks: u64,
    },
    Tombstone,
}

impl FieldValue {
    fn feed_hash(&self, hasher: &mut Fnv1a64) {
        match self {
            FieldValue::Int(v) => {
                hasher.write_u8(1);
                hasher.write_i64(*v);
            }
            FieldValue::FixedMicros(v) => {
                hasher.write_u8(2);
                hasher.write_i64(*v);
            }
            FieldValue::Bool(b) => {
                hasher.write_u8(3);
                hasher.write_u8(u8::from(*b));
            }
            FieldValue::Text(s) => {
                hasher.write_u8(4);
                hasher.write_str(s);
            }
            FieldValue::RangeTicks {
                start_tick,
                duration_ticks,
            } => {
                hasher.write_u8(5);
                hasher.write_u64(*start_tick);
                hasher.write_u64(*duration_ticks);
            }
            FieldValue::Tombstone => {
                hasher.write_u8(6);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LwwRegister {
    pub value: FieldValue,
    pub op_id: OpId,
    pub deleted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeltaOpKind {
    SetField {
        entity: EntityKey,
        field: String,
        value: FieldValue,
    },
    RemoveField {
        entity: EntityKey,
        field: String,
    },
    AddTag {
        entity: EntityKey,
        tag: String,
    },
    RemoveTag {
        entity: EntityKey,
        tag: String,
        observed_ops: BTreeSet<OpId>,
    },
    MoveClipRange {
        track_id: u64,
        clip_id: u64,
        start_tick: u64,
        duration_ticks: u64,
    },
    AdjustNumericDelta {
        entity: EntityKey,
        field: String,
        delta_micros: i64,
    },
    DeleteEntity {
        entity: EntityKey,
    },
}

impl DeltaOpKind {
    pub fn target_entity(&self) -> EntityKey {
        match self {
            DeltaOpKind::SetField { entity, .. }
            | DeltaOpKind::RemoveField { entity, .. }
            | DeltaOpKind::AddTag { entity, .. }
            | DeltaOpKind::RemoveTag { entity, .. }
            | DeltaOpKind::AdjustNumericDelta { entity, .. }
            | DeltaOpKind::DeleteEntity { entity } => *entity,
            DeltaOpKind::MoveClipRange {
                track_id, clip_id, ..
            } => EntityKey::Clip {
                track_id: *track_id,
                clip_id: *clip_id,
            },
        }
    }

    pub fn validate(&self) -> Result<(), CollabSpecError> {
        match self {
            DeltaOpKind::SetField { field, .. }
            | DeltaOpKind::RemoveField { field, .. }
            | DeltaOpKind::AdjustNumericDelta { field, .. } => {
                if field.is_empty() || field.len() > MAX_FIELD_NAME_BYTES {
                    return Err(CollabSpecError::InvalidFieldName {
                        max_bytes: MAX_FIELD_NAME_BYTES,
                    });
                }
            }
            DeltaOpKind::AddTag { tag, .. } | DeltaOpKind::RemoveTag { tag, .. } => {
                if tag.is_empty() || tag.len() > MAX_TAG_NAME_BYTES {
                    return Err(CollabSpecError::InvalidTagName {
                        max_bytes: MAX_TAG_NAME_BYTES,
                    });
                }
            }
            DeltaOpKind::MoveClipRange { duration_ticks, .. } => {
                if *duration_ticks == 0 {
                    return Err(CollabSpecError::InvalidClipDuration);
                }
            }
            DeltaOpKind::DeleteEntity { .. } => {}
        }
        Ok(())
    }

    fn feed_hash(&self, hasher: &mut Fnv1a64) {
        match self {
            DeltaOpKind::SetField {
                entity,
                field,
                value,
            } => {
                hasher.write_u8(1);
                entity.feed_hash(hasher);
                hasher.write_str(field);
                value.feed_hash(hasher);
            }
            DeltaOpKind::RemoveField { entity, field } => {
                hasher.write_u8(2);
                entity.feed_hash(hasher);
                hasher.write_str(field);
            }
            DeltaOpKind::AddTag { entity, tag } => {
                hasher.write_u8(3);
                entity.feed_hash(hasher);
                hasher.write_str(tag);
            }
            DeltaOpKind::RemoveTag {
                entity,
                tag,
                observed_ops,
            } => {
                hasher.write_u8(4);
                entity.feed_hash(hasher);
                hasher.write_str(tag);
                hasher.write_u64(observed_ops.len() as u64);
                for op in observed_ops {
                    hasher.write_op_id(*op);
                }
            }
            DeltaOpKind::MoveClipRange {
                track_id,
                clip_id,
                start_tick,
                duration_ticks,
            } => {
                hasher.write_u8(5);
                hasher.write_u64(*track_id);
                hasher.write_u64(*clip_id);
                hasher.write_u64(*start_tick);
                hasher.write_u64(*duration_ticks);
            }
            DeltaOpKind::AdjustNumericDelta {
                entity,
                field,
                delta_micros,
            } => {
                hasher.write_u8(6);
                entity.feed_hash(hasher);
                hasher.write_str(field);
                hasher.write_i64(*delta_micros);
            }
            DeltaOpKind::DeleteEntity { entity } => {
                hasher.write_u8(7);
                entity.feed_hash(hasher);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeltaOp {
    pub op_id: OpId,
    pub causal_clock: VectorClock,
    pub fencing_token: Option<LockFencingToken>,
    pub timestamp_ms: u64,
    pub kind: DeltaOpKind,
}

impl DeltaOp {
    fn feed_hash(&self, hasher: &mut Fnv1a64) {
        hasher.write_op_id(self.op_id);
        hasher.write_u64(self.causal_clock.entries.len() as u64);
        for (&peer, &seq) in &self.causal_clock.entries {
            hasher.write_u64(peer.raw());
            hasher.write_u64(seq);
        }
        match self.fencing_token {
            Some(tok) => {
                hasher.write_u8(1);
                hasher.write_u64(tok.raw());
            }
            None => hasher.write_u8(0),
        }
        hasher.write_u64(self.timestamp_ms);
        self.kind.feed_hash(hasher);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeltaBatch {
    pub batch_id: u64,
    pub sender: PeerId,
    pub base_clock: VectorClock,
    pub ops: Vec<DeltaOp>,
    pub checksum_fnv64: u64,
}

impl DeltaBatch {
    pub fn build(
        batch_id: u64,
        sender: PeerId,
        base_clock: VectorClock,
        ops: Vec<DeltaOp>,
    ) -> Result<Self, CollabSpecError> {
        if sender.raw() == 0 {
            return Err(CollabSpecError::InvalidPeerId);
        }
        let mut batch = Self {
            batch_id,
            sender,
            base_clock,
            ops,
            checksum_fnv64: 0,
        };
        batch.checksum_fnv64 = batch.compute_checksum();
        Ok(batch)
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write_u64(self.batch_id);
        hasher.write_u64(self.sender.raw());
        hasher.write_u64(self.base_clock.entries.len() as u64);
        for (&peer, &seq) in &self.base_clock.entries {
            hasher.write_u64(peer.raw());
            hasher.write_u64(seq);
        }
        hasher.write_u64(self.ops.len() as u64);
        for op in &self.ops {
            op.feed_hash(&mut hasher);
        }
        hasher.finish()
    }

    pub fn verify_integrity(&self) -> Result<(), CollabSpecError> {
        let computed = self.compute_checksum();
        if computed != self.checksum_fnv64 {
            return Err(CollabSpecError::BatchChecksumMismatch {
                batch_id: self.batch_id,
                recorded: self.checksum_fnv64,
                computed,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictKind {
    ConcurrentFieldOverwrite,
    ClipTimeOverlap,
    DeleteVsUpdate,
    StaleFencingToken,
    LockViolation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictResolution {
    AcceptedRemote,
    KeptLocal,
    MergedAdditive,
    ForkedTakeCopy,
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergePolicy {
    LwwDeterministic,
    PreferHigherPriorityPeer,
    KeepBothAsTakeFork,
    RejectOnConflict,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictRecord {
    pub conflict_id: u64,
    pub entity: EntityKey,
    pub field: Option<String>,
    pub kind: ConflictKind,
    pub local_op: Option<OpId>,
    pub remote_op: OpId,
    pub resolution: ConflictResolution,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergeOutcome {
    pub applied_ops: usize,
    pub deduplicated_ops: usize,
    pub buffered_causal_ops: usize,
    pub rejected_ops: usize,
    pub conflicts: Vec<ConflictRecord>,
    pub state_digest_fnv64: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditEntry {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub peer: PeerId,
    pub action: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvariantReport {
    pub active_leases: usize,
    pub applied_op_count: usize,
    pub buffered_op_count: usize,
    pub register_count: usize,
    pub conflict_count: usize,
    pub state_digest_fnv64: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollabManifest {
    pub session_id: SessionId,
    pub peer_id: PeerId,
    pub created_ms: u64,
    pub vector_clock: VectorClock,
    pub active_lease_count: usize,
    pub applied_op_count: usize,
    pub buffered_op_count: usize,
    pub conflict_count: usize,
    pub state_digest_fnv64: u64,
    pub manifest_checksum_fnv64: u64,
}

impl CollabManifest {
    pub fn compute_checksum(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write_u64(self.session_id.raw());
        hasher.write_u64(self.peer_id.raw());
        hasher.write_u64(self.created_ms);
        hasher.write_u64(self.vector_clock.entries.len() as u64);
        for (&peer, &seq) in &self.vector_clock.entries {
            hasher.write_u64(peer.raw());
            hasher.write_u64(seq);
        }
        hasher.write_u64(self.active_lease_count as u64);
        hasher.write_u64(self.applied_op_count as u64);
        hasher.write_u64(self.buffered_op_count as u64);
        hasher.write_u64(self.conflict_count as u64);
        hasher.write_u64(self.state_digest_fnv64);
        hasher.finish()
    }

    pub fn verify_integrity(&self) -> Result<(), CollabSpecError> {
        let computed = self.compute_checksum();
        if computed != self.manifest_checksum_fnv64 {
            return Err(CollabSpecError::ManifestIntegrityMismatch {
                recorded: self.manifest_checksum_fnv64,
                computed,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipPlacement {
    pub track_id: u64,
    pub clip_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub op_id: OpId,
}

impl ClipPlacement {
    pub fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.duration_ticks)
    }

    pub fn overlaps(&self, other: &ClipPlacement) -> bool {
        if self.track_id != other.track_id || self.clip_id == other.clip_id {
            return false;
        }
        self.start_tick < other.end_tick() && other.start_tick < self.end_tick()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollabProjectReplica {
    session_id: SessionId,
    local_peer: PeerId,
    clock: VectorClock,
    lamport: u64,
    local_seq: u64,
    lock_manager: LockManager,
    merge_policy: MergePolicy,
    peer_priorities: BTreeMap<PeerId, u32>,
    registers: BTreeMap<(EntityKey, String), LwwRegister>,
    or_tags: BTreeMap<(EntityKey, String), BTreeSet<OpId>>,
    pn_counters: BTreeMap<(EntityKey, String), BTreeMap<PeerId, i64>>,
    tombstones: BTreeMap<EntityKey, OpId>,
    clip_placements: BTreeMap<(u64, u64), ClipPlacement>,
    take_forks: BTreeMap<(u64, u64), Vec<ClipPlacement>>,
    applied_ops: BTreeSet<OpId>,
    causal_buffer: BTreeMap<OpId, DeltaOp>,
    op_log: Vec<DeltaOp>,
    conflicts: Vec<ConflictRecord>,
    next_conflict_id: u64,
    audit_log: Vec<AuditEntry>,
    next_audit_seq: u64,
}

impl CollabProjectReplica {
    pub fn new(
        session_id: SessionId,
        local_peer: PeerId,
        lock_policy: LockPolicy,
        merge_policy: MergePolicy,
    ) -> Result<Self, CollabSpecError> {
        if session_id.raw() == 0 {
            return Err(CollabSpecError::InvalidSessionId);
        }
        if local_peer.raw() == 0 {
            return Err(CollabSpecError::InvalidPeerId);
        }
        let lock_manager = LockManager::new(lock_policy)?;
        Ok(Self {
            session_id,
            local_peer,
            clock: VectorClock::new(),
            lamport: 0,
            local_seq: 0,
            lock_manager,
            merge_policy,
            peer_priorities: BTreeMap::new(),
            registers: BTreeMap::new(),
            or_tags: BTreeMap::new(),
            pn_counters: BTreeMap::new(),
            tombstones: BTreeMap::new(),
            clip_placements: BTreeMap::new(),
            take_forks: BTreeMap::new(),
            applied_ops: BTreeSet::new(),
            causal_buffer: BTreeMap::new(),
            op_log: Vec::new(),
            conflicts: Vec::new(),
            next_conflict_id: 1,
            audit_log: Vec::new(),
            next_audit_seq: 1,
        })
    }

    pub fn session_id(&self) -> SessionId {
        self.session_id
    }

    pub fn local_peer(&self) -> PeerId {
        self.local_peer
    }

    pub fn clock(&self) -> &VectorClock {
        &self.clock
    }

    pub fn lock_manager(&self) -> &LockManager {
        &self.lock_manager
    }

    pub fn lock_manager_mut(&mut self) -> &mut LockManager {
        &mut self.lock_manager
    }

    pub fn merge_policy(&self) -> MergePolicy {
        self.merge_policy
    }

    pub fn set_merge_policy(&mut self, policy: MergePolicy) {
        self.merge_policy = policy;
    }

    pub fn set_peer_priority(
        &mut self,
        peer: PeerId,
        priority: u32,
    ) -> Result<(), CollabSpecError> {
        if peer.raw() == 0 {
            return Err(CollabSpecError::InvalidPeerId);
        }
        self.peer_priorities.insert(peer, priority);
        Ok(())
    }

    pub fn get_field(&self, entity: EntityKey, field: &str) -> Option<&FieldValue> {
        if self.tombstones.contains_key(&entity) {
            return None;
        }
        let reg = self.registers.get(&(entity, String::from(field)))?;
        if reg.deleted { None } else { Some(&reg.value) }
    }

    pub fn has_tag(&self, entity: EntityKey, tag: &str) -> bool {
        if self.tombstones.contains_key(&entity) {
            return false;
        }
        self.or_tags
            .get(&(entity, String::from(tag)))
            .is_some_and(|ops| !ops.is_empty())
    }

    pub fn observed_tag_ops(&self, entity: EntityKey, tag: &str) -> BTreeSet<OpId> {
        match self.or_tags.get(&(entity, String::from(tag))) {
            Some(s) => s.clone(),
            None => BTreeSet::new(),
        }
    }

    pub fn numeric_delta_total(&self, entity: EntityKey, field: &str) -> i64 {
        if self.tombstones.contains_key(&entity) {
            return 0;
        }
        match self.pn_counters.get(&(entity, String::from(field))) {
            Some(per_peer) => per_peer
                .values()
                .fold(0i64, |acc, &v| acc.saturating_add(v)),
            None => 0,
        }
    }

    pub fn is_entity_deleted(&self, entity: EntityKey) -> bool {
        self.tombstones.contains_key(&entity)
    }

    pub fn clip_placement(&self, track_id: u64, clip_id: u64) -> Option<&ClipPlacement> {
        self.clip_placements.get(&(track_id, clip_id))
    }

    pub fn take_forks_for(&self, track_id: u64, clip_id: u64) -> &[ClipPlacement] {
        match self.take_forks.get(&(track_id, clip_id)) {
            Some(v) => v.as_slice(),
            None => &[],
        }
    }

    pub fn buffered_op_count(&self) -> usize {
        self.causal_buffer.len()
    }

    pub fn conflicts(&self) -> &[ConflictRecord] {
        &self.conflicts
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    pub fn submit_local_op(
        &mut self,
        kind: DeltaOpKind,
        fencing_token: Option<LockFencingToken>,
        now_ms: u64,
    ) -> Result<DeltaOp, CollabSpecError> {
        kind.validate()?;
        let target = kind.target_entity();
        if self.tombstones.contains_key(&target) {
            return Err(CollabSpecError::EntityAlreadyDeleted { entity: target });
        }
        self.lock_manager.verify_write_authorization(
            self.local_peer,
            target,
            fencing_token,
            now_ms,
        )?;

        let next_lamport = self
            .lamport
            .checked_add(1)
            .ok_or(CollabSpecError::ClockOverflow)?;
        let next_seq = self
            .local_seq
            .checked_add(1)
            .ok_or(CollabSpecError::ClockOverflow)?;
        let mut op_clock = self.clock.clone();
        let _ = op_clock.increment(self.local_peer)?;

        let op_id = OpId::new(next_lamport, self.local_peer, next_seq)?;
        let op = DeltaOp {
            op_id,
            causal_clock: op_clock,
            fencing_token,
            timestamp_ms: now_ms,
            kind,
        };

        self.lamport = next_lamport;
        self.local_seq = next_seq;
        self.clock.merge(&op.causal_clock);

        let mut step_conflicts = Vec::new();
        let applied = self.apply_op_core(&op, false, &mut step_conflicts)?;
        if !applied {
            return Err(CollabSpecError::MergeConflictRejected { entity: target });
        }
        self.applied_ops.insert(op.op_id);
        self.op_log.push(op.clone());
        self.record_audit(now_ms, self.local_peer, String::from("提交本地增量操作"));
        Ok(op)
    }

    pub fn export_delta_since(
        &self,
        remote_clock: &VectorClock,
        batch_id: u64,
    ) -> Result<DeltaBatch, CollabSpecError> {
        let mut delta_ops = Vec::new();
        for op in &self.op_log {
            let remote_seen = remote_clock.get(op.op_id.peer);
            let op_peer_seq = op.causal_clock.get(op.op_id.peer);
            if op_peer_seq > remote_seen {
                delta_ops.push(op.clone());
            }
        }
        DeltaBatch::build(batch_id, self.local_peer, remote_clock.clone(), delta_ops)
    }

    pub fn apply_remote_batch(
        &mut self,
        batch: &DeltaBatch,
        now_ms: u64,
    ) -> Result<MergeOutcome, CollabSpecError> {
        batch.verify_integrity()?;
        if batch.ops.is_empty() {
            return Err(CollabSpecError::EmptyDeltaBatch {
                batch_id: batch.batch_id,
            });
        }

        let mut applied_ops = 0usize;
        let mut deduplicated_ops = 0usize;
        let mut buffered_causal_ops = 0usize;
        let mut rejected_ops = 0usize;
        let mut batch_conflicts = Vec::new();

        for op in &batch.ops {
            op.kind.validate()?;
            if self.applied_ops.contains(&op.op_id) {
                deduplicated_ops += 1;
                continue;
            }
            if !self
                .clock
                .is_causally_ready_for(op.op_id.peer, &op.causal_clock)
            {
                self.causal_buffer.insert(op.op_id, op.clone());
                buffered_causal_ops += 1;
                continue;
            }
            if self.check_remote_fencing_stale(op, &mut batch_conflicts) {
                rejected_ops += 1;
                continue;
            }
            if self.apply_op_core(op, true, &mut batch_conflicts)? {
                self.applied_ops.insert(op.op_id);
                self.clock.merge(&op.causal_clock);
                if op.op_id.lamport > self.lamport {
                    self.lamport = op.op_id.lamport;
                }
                self.op_log.push(op.clone());
                applied_ops += 1;
            } else {
                rejected_ops += 1;
            }
        }

        let drained = self.drain_causal_buffer(&mut batch_conflicts)?;
        applied_ops += drained.0;
        rejected_ops += drained.1;

        self.record_audit(now_ms, batch.sender, String::from("合入远端增量批次"));

        Ok(MergeOutcome {
            applied_ops,
            deduplicated_ops,
            buffered_causal_ops,
            rejected_ops,
            conflicts: batch_conflicts,
            state_digest_fnv64: self.state_digest_fnv64(),
        })
    }

    pub fn state_digest_fnv64(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write_u64(self.registers.len() as u64);
        for ((entity, field), reg) in &self.registers {
            entity.feed_hash(&mut hasher);
            hasher.write_str(field);
            reg.value.feed_hash(&mut hasher);
            hasher.write_op_id(reg.op_id);
            hasher.write_u8(u8::from(reg.deleted));
        }
        hasher.write_u64(self.or_tags.len() as u64);
        for ((entity, tag), ops) in &self.or_tags {
            if ops.is_empty() {
                continue;
            }
            entity.feed_hash(&mut hasher);
            hasher.write_str(tag);
            hasher.write_u64(ops.len() as u64);
            for op in ops {
                hasher.write_op_id(*op);
            }
        }
        hasher.write_u64(self.pn_counters.len() as u64);
        for ((entity, field), per_peer) in &self.pn_counters {
            entity.feed_hash(&mut hasher);
            hasher.write_str(field);
            hasher.write_u64(per_peer.len() as u64);
            for (&peer, &delta) in per_peer {
                hasher.write_u64(peer.raw());
                hasher.write_i64(delta);
            }
        }
        hasher.write_u64(self.tombstones.len() as u64);
        for (entity, op_id) in &self.tombstones {
            entity.feed_hash(&mut hasher);
            hasher.write_op_id(*op_id);
        }
        hasher.write_u64(self.clip_placements.len() as u64);
        for ((tid, cid), placement) in &self.clip_placements {
            hasher.write_u64(*tid);
            hasher.write_u64(*cid);
            hasher.write_u64(placement.start_tick);
            hasher.write_u64(placement.duration_ticks);
            hasher.write_op_id(placement.op_id);
        }
        hasher.finish()
    }

    pub fn verify_invariants(&self) -> Result<InvariantReport, CollabSpecError> {
        self.lock_manager.verify_index_invariants()?;
        for op in self.causal_buffer.keys() {
            if self.applied_ops.contains(op) {
                return Err(CollabSpecError::InvariantViolation {
                    detail: String::from("因果暂存队列包含已应用的操作编号"),
                });
            }
        }
        for op in &self.op_log {
            if !self.applied_ops.contains(&op.op_id) {
                return Err(CollabSpecError::InvariantViolation {
                    detail: String::from("操作日志包含未登记在已应用集合中的记录"),
                });
            }
        }
        Ok(InvariantReport {
            active_leases: self.lock_manager.active_lease_count(),
            applied_op_count: self.applied_ops.len(),
            buffered_op_count: self.causal_buffer.len(),
            register_count: self.registers.len(),
            conflict_count: self.conflicts.len(),
            state_digest_fnv64: self.state_digest_fnv64(),
        })
    }

    pub fn export_manifest(&self, now_ms: u64) -> CollabManifest {
        let mut manifest = CollabManifest {
            session_id: self.session_id,
            peer_id: self.local_peer,
            created_ms: now_ms,
            vector_clock: self.clock.clone(),
            active_lease_count: self.lock_manager.active_lease_count(),
            applied_op_count: self.applied_ops.len(),
            buffered_op_count: self.causal_buffer.len(),
            conflict_count: self.conflicts.len(),
            state_digest_fnv64: self.state_digest_fnv64(),
            manifest_checksum_fnv64: 0,
        };
        manifest.manifest_checksum_fnv64 = manifest.compute_checksum();
        manifest
    }

    fn drain_causal_buffer(
        &mut self,
        conflicts_out: &mut Vec<ConflictRecord>,
    ) -> Result<(usize, usize), CollabSpecError> {
        let mut total_applied = 0usize;
        let mut total_rejected = 0usize;
        loop {
            let mut ready_ids = Vec::new();
            for (&op_id, op) in &self.causal_buffer {
                if self
                    .clock
                    .is_causally_ready_for(op.op_id.peer, &op.causal_clock)
                {
                    ready_ids.push(op_id);
                }
            }
            if ready_ids.is_empty() {
                break;
            }
            for op_id in ready_ids {
                if let Some(op) = self.causal_buffer.remove(&op_id) {
                    if self.applied_ops.contains(&op.op_id) {
                        continue;
                    }
                    if self.check_remote_fencing_stale(&op, conflicts_out) {
                        total_rejected += 1;
                        continue;
                    }
                    if self.apply_op_core(&op, true, conflicts_out)? {
                        self.applied_ops.insert(op.op_id);
                        self.clock.merge(&op.causal_clock);
                        if op.op_id.lamport > self.lamport {
                            self.lamport = op.op_id.lamport;
                        }
                        self.op_log.push(op);
                        total_applied += 1;
                    } else {
                        total_rejected += 1;
                    }
                }
            }
        }
        Ok((total_applied, total_rejected))
    }

    fn check_remote_fencing_stale(
        &mut self,
        op: &DeltaOp,
        conflicts_out: &mut Vec<ConflictRecord>,
    ) -> bool {
        let target = op.kind.target_entity();
        let min_req = self.lock_manager.min_fencing_for_scope(target);
        if let Some(tok) = op.fencing_token
            && tok.raw() < min_req
        {
            let rec = self.push_conflict(
                target,
                None,
                ConflictKind::StaleFencingToken,
                None,
                op.op_id,
                ConflictResolution::Rejected,
                String::from("远端增量携带过期隔离令牌，已拒绝合入"),
            );
            conflicts_out.push(rec);
            return true;
        }
        false
    }

    fn apply_op_core(
        &mut self,
        op: &DeltaOp,
        is_remote: bool,
        conflicts_out: &mut Vec<ConflictRecord>,
    ) -> Result<bool, CollabSpecError> {
        let target = op.kind.target_entity();
        if let Some(&del_op) = self.tombstones.get(&target)
            && !matches!(op.kind, DeltaOpKind::DeleteEntity { .. })
        {
            let rec = self.push_conflict(
                target,
                None,
                ConflictKind::DeleteVsUpdate,
                Some(del_op),
                op.op_id,
                ConflictResolution::KeptLocal,
                String::from("目标实体已标记墓碑删除，忽略并发更新"),
            );
            conflicts_out.push(rec);
            return Ok(false);
        }

        match &op.kind {
            DeltaOpKind::SetField {
                entity,
                field,
                value,
            } => self.merge_lww_field(
                *entity,
                field,
                value.clone(),
                false,
                op.op_id,
                is_remote,
                conflicts_out,
            ),
            DeltaOpKind::RemoveField { entity, field } => self.merge_lww_field(
                *entity,
                field,
                FieldValue::Tombstone,
                true,
                op.op_id,
                is_remote,
                conflicts_out,
            ),
            DeltaOpKind::AddTag { entity, tag } => {
                self.or_tags
                    .entry((*entity, tag.clone()))
                    .or_default()
                    .insert(op.op_id);
                Ok(true)
            }
            DeltaOpKind::RemoveTag {
                entity,
                tag,
                observed_ops,
            } => {
                if let Some(existing) = self.or_tags.get_mut(&(*entity, tag.clone())) {
                    for obs in observed_ops {
                        existing.remove(obs);
                    }
                    if existing.is_empty() {
                        self.or_tags.remove(&(*entity, tag.clone()));
                    }
                }
                Ok(true)
            }
            DeltaOpKind::AdjustNumericDelta {
                entity,
                field,
                delta_micros,
            } => {
                let per_peer = self
                    .pn_counters
                    .entry((*entity, field.clone()))
                    .or_default();
                let entry = per_peer.entry(op.op_id.peer).or_insert(0);
                *entry = entry.saturating_add(*delta_micros);
                Ok(true)
            }
            DeltaOpKind::MoveClipRange {
                track_id,
                clip_id,
                start_tick,
                duration_ticks,
            } => self.merge_clip_move(
                *track_id,
                *clip_id,
                *start_tick,
                *duration_ticks,
                op.op_id,
                is_remote,
                conflicts_out,
            ),
            DeltaOpKind::DeleteEntity { entity } => {
                let should_update = match self.tombstones.get(entity) {
                    Some(&existing) => op.op_id > existing,
                    None => true,
                };
                if should_update {
                    self.tombstones.insert(*entity, op.op_id);
                }
                Ok(true)
            }
        }
    }

    fn merge_lww_field(
        &mut self,
        entity: EntityKey,
        field: &str,
        value: FieldValue,
        deleted: bool,
        incoming_op: OpId,
        is_remote: bool,
        conflicts_out: &mut Vec<ConflictRecord>,
    ) -> Result<bool, CollabSpecError> {
        let key = (entity, String::from(field));
        let existing_op = self.registers.get(&key).map(|r| r.op_id);
        let Some(prev_op) = existing_op else {
            self.registers.insert(
                key,
                LwwRegister {
                    value,
                    op_id: incoming_op,
                    deleted,
                },
            );
            return Ok(true);
        };

        let is_concurrent_diff_peer = is_remote && prev_op.peer != incoming_op.peer;
        let incoming_wins = self.decide_winner(prev_op, incoming_op);

        if is_concurrent_diff_peer {
            if self.merge_policy == MergePolicy::RejectOnConflict {
                let rec = self.push_conflict(
                    entity,
                    Some(String::from(field)),
                    ConflictKind::ConcurrentFieldOverwrite,
                    Some(prev_op),
                    incoming_op,
                    ConflictResolution::Rejected,
                    String::from("严格冲突策略下拒绝并发字段覆盖"),
                );
                conflicts_out.push(rec);
                return Ok(false);
            }
            let resolution = if incoming_wins {
                ConflictResolution::AcceptedRemote
            } else {
                ConflictResolution::KeptLocal
            };
            let rec = self.push_conflict(
                entity,
                Some(String::from(field)),
                ConflictKind::ConcurrentFieldOverwrite,
                Some(prev_op),
                incoming_op,
                resolution,
                String::from("检测到并发字段改写，已按合入策略完成仲裁"),
            );
            conflicts_out.push(rec);
        }

        if incoming_wins {
            self.registers.insert(
                key,
                LwwRegister {
                    value,
                    op_id: incoming_op,
                    deleted,
                },
            );
        }
        Ok(true)
    }

    #[allow(clippy::too_many_arguments)]
    fn merge_clip_move(
        &mut self,
        track_id: u64,
        clip_id: u64,
        start_tick: u64,
        duration_ticks: u64,
        incoming_op: OpId,
        is_remote: bool,
        conflicts_out: &mut Vec<ConflictRecord>,
    ) -> Result<bool, CollabSpecError> {
        let candidate = ClipPlacement {
            track_id,
            clip_id,
            start_tick,
            duration_ticks,
            op_id: incoming_op,
        };

        let overlapping: Option<ClipPlacement> = self
            .clip_placements
            .values()
            .find(|other| other.overlaps(&candidate))
            .cloned();

        if let Some(other) = overlapping {
            match self.merge_policy {
                MergePolicy::RejectOnConflict => {
                    let rec = self.push_conflict(
                        EntityKey::Clip { track_id, clip_id },
                        None,
                        ConflictKind::ClipTimeOverlap,
                        Some(other.op_id),
                        incoming_op,
                        ConflictResolution::Rejected,
                        String::from("同轨片段时间区间重叠，严格策略拒绝合入"),
                    );
                    conflicts_out.push(rec);
                    return Ok(false);
                }
                MergePolicy::KeepBothAsTakeFork => {
                    self.take_forks
                        .entry((track_id, clip_id))
                        .or_default()
                        .push(candidate);
                    let rec = self.push_conflict(
                        EntityKey::Clip { track_id, clip_id },
                        None,
                        ConflictKind::ClipTimeOverlap,
                        Some(other.op_id),
                        incoming_op,
                        ConflictResolution::ForkedTakeCopy,
                        String::from("同轨片段时间区间重叠，已自动分叉为备选 Take 副本"),
                    );
                    conflicts_out.push(rec);
                    return Ok(true);
                }
                MergePolicy::LwwDeterministic | MergePolicy::PreferHigherPriorityPeer => {
                    let incoming_wins = self.decide_winner(other.op_id, incoming_op);
                    if is_remote {
                        let res = if incoming_wins {
                            ConflictResolution::AcceptedRemote
                        } else {
                            ConflictResolution::KeptLocal
                        };
                        let rec = self.push_conflict(
                            EntityKey::Clip { track_id, clip_id },
                            None,
                            ConflictKind::ClipTimeOverlap,
                            Some(other.op_id),
                            incoming_op,
                            res,
                            String::from("同轨片段时间区间重叠，已按确定性仲裁保留胜出者"),
                        );
                        conflicts_out.push(rec);
                    }
                    if !incoming_wins {
                        return Ok(true);
                    }
                }
            }
        }

        let replace = match self.clip_placements.get(&(track_id, clip_id)) {
            Some(existing) => self.decide_winner(existing.op_id, incoming_op),
            None => true,
        };
        if replace {
            self.clip_placements.insert((track_id, clip_id), candidate);
        }
        Ok(true)
    }

    fn decide_winner(&self, current: OpId, incoming: OpId) -> bool {
        match self.merge_policy {
            MergePolicy::PreferHigherPriorityPeer => {
                let p_cur = self
                    .peer_priorities
                    .get(&current.peer)
                    .copied()
                    .value_or_zero_u32();
                let p_inc = self
                    .peer_priorities
                    .get(&incoming.peer)
                    .copied()
                    .value_or_zero_u32();
                match p_inc.cmp(&p_cur) {
                    Ordering::Greater => true,
                    Ordering::Less => false,
                    Ordering::Equal => incoming > current,
                }
            }
            MergePolicy::LwwDeterministic
            | MergePolicy::KeepBothAsTakeFork
            | MergePolicy::RejectOnConflict => incoming > current,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_conflict(
        &mut self,
        entity: EntityKey,
        field: Option<String>,
        kind: ConflictKind,
        local_op: Option<OpId>,
        remote_op: OpId,
        resolution: ConflictResolution,
        detail: String,
    ) -> ConflictRecord {
        let id = self.next_conflict_id;
        self.next_conflict_id = self.next_conflict_id.saturating_add(1);
        let rec = ConflictRecord {
            conflict_id: id,
            entity,
            field,
            kind,
            local_op,
            remote_op,
            resolution,
            detail,
        };
        self.conflicts.push(rec.clone());
        rec
    }

    fn record_audit(&mut self, timestamp_ms: u64, peer: PeerId, action: String) {
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            self.audit_log.remove(0);
        }
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(AuditEntry {
            seq,
            timestamp_ms,
            peer,
            action,
        });
    }
}

trait OptionU32Ext {
    fn value_or_zero_u32(self) -> u32;
}

impl OptionU32Ext for Option<u32> {
    fn value_or_zero_u32(self) -> u32 {
        match self {
            Some(v) => v,
            None => 0,
        }
    }
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS_64,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.state ^= u64::from(b);
            self.state = self.state.wrapping_mul(FNV_PRIME_64);
        }
    }

    fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_i64(&mut self, v: i64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_str(&mut self, s: &str) {
        self.write_u64(s.len() as u64);
        self.write_bytes(s.as_bytes());
    }

    fn write_op_id(&mut self, op: OpId) {
        self.write_u64(op.lamport);
        self.write_u64(op.peer.raw());
        self.write_u64(op.seq);
    }

    fn finish(self) -> u64 {
        self.state
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CollabSpecError {
    InvalidPeerId,
    InvalidSessionId,
    InvalidOpId,
    ClockOverflow,
    TimestampOverflow,
    InvalidLockPolicy,
    ReasonTooLong {
        max_bytes: usize,
    },
    InvalidTtlMs {
        ttl_ms: u64,
        min_ms: u64,
        max_ms: u64,
    },
    PeerLeaseQuotaExceeded {
        peer: PeerId,
        limit: usize,
    },
    LockConflict {
        target: EntityKey,
        holder: PeerId,
        holder_mode: LockMode,
        requested_mode: LockMode,
    },
    LockNotFound {
        lease_id: u64,
    },
    LockNotOwned {
        lease_id: u64,
        owner: PeerId,
        requester: PeerId,
    },
    LockExpired {
        lease_id: u64,
    },
    RenewLimitExceeded {
        lease_id: u64,
        limit: u32,
    },
    StealGraceNotElapsed {
        lease_id: u64,
        ready_at_ms: u64,
        now_ms: u64,
    },
    DeadlockDetected {
        waiter: PeerId,
        holder: PeerId,
    },
    MissingFencingToken {
        target: EntityKey,
    },
    StaleFencingToken {
        target: EntityKey,
        provided: u64,
        min_required: u64,
    },
    InvalidFieldName {
        max_bytes: usize,
    },
    InvalidTagName {
        max_bytes: usize,
    },
    InvalidClipDuration,
    EntityAlreadyDeleted {
        entity: EntityKey,
    },
    EmptyDeltaBatch {
        batch_id: u64,
    },
    BatchChecksumMismatch {
        batch_id: u64,
        recorded: u64,
        computed: u64,
    },
    MergeConflictRejected {
        entity: EntityKey,
    },
    ManifestIntegrityMismatch {
        recorded: u64,
        computed: u64,
    },
    InvariantViolation {
        detail: String,
    },
}

impl fmt::Display for CollabSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CollabSpecError::InvalidPeerId => write!(f, "协作者节点标识无效：不能为零"),
            CollabSpecError::InvalidSessionId => write!(f, "协同会话标识无效：不能为零"),
            CollabSpecError::InvalidOpId => write!(f, "增量操作标识无效：逻辑时钟或序号不能为零"),
            CollabSpecError::ClockOverflow => write!(f, "逻辑时钟或单调序号发生整数溢出"),
            CollabSpecError::TimestampOverflow => write!(f, "租约到期时间戳计算发生整数溢出"),
            CollabSpecError::InvalidLockPolicy => {
                write!(f, "锁租约策略参数非法：超时区间或配额配置不满足单调约束")
            }
            CollabSpecError::ReasonTooLong { max_bytes } => {
                write!(f, "锁申请原因长度超出上限（最大 {max_bytes} 字节）")
            }
            CollabSpecError::InvalidTtlMs {
                ttl_ms,
                min_ms,
                max_ms,
            } => write!(
                f,
                "租约时长 {ttl_ms} 毫秒超出允许范围 [{min_ms}, {max_ms}] 毫秒"
            ),
            CollabSpecError::PeerLeaseQuotaExceeded { peer, limit } => {
                write!(f, "协作者 {} 持有的活跃锁数量已达上限 {limit}", peer.raw())
            }
            CollabSpecError::LockConflict {
                target,
                holder,
                holder_mode,
                requested_mode,
            } => write!(
                f,
                "目标实体 {target:?} 存在锁冲突：当前由协作者 {} 持有 {holder_mode:?}，无法授予 {requested_mode:?}",
                holder.raw()
            ),
            CollabSpecError::LockNotFound { lease_id } => {
                write!(f, "未找到编号为 {lease_id} 的锁租约")
            }
            CollabSpecError::LockNotOwned {
                lease_id,
                owner,
                requester,
            } => write!(
                f,
                "锁租约 {lease_id} 归属于协作者 {}，拒绝协作者 {} 的越权操作",
                owner.raw(),
                requester.raw()
            ),
            CollabSpecError::LockExpired { lease_id } => {
                write!(f, "锁租约 {lease_id} 已过期并自动回收")
            }
            CollabSpecError::RenewLimitExceeded { lease_id, limit } => {
                write!(f, "锁租约 {lease_id} 续期次数已达上限 {limit}")
            }
            CollabSpecError::StealGraceNotElapsed {
                lease_id,
                ready_at_ms,
                now_ms,
            } => write!(
                f,
                "锁租约 {lease_id} 抢占宽限期尚未结束：当前 {now_ms} 毫秒，最早可抢占时刻 {ready_at_ms} 毫秒"
            ),
            CollabSpecError::DeadlockDetected { waiter, holder } => write!(
                f,
                "检测到锁等待环路死锁：协作者 {} 等待协作者 {} 将形成循环依赖",
                waiter.raw(),
                holder.raw()
            ),
            CollabSpecError::MissingFencingToken { target } => {
                write!(f, "写入目标实体 {target:?} 缺少必需的隔离令牌")
            }
            CollabSpecError::StaleFencingToken {
                target,
                provided,
                min_required,
            } => write!(
                f,
                "目标实体 {target:?} 的隔离令牌 {provided} 已过期，最低有效令牌为 {min_required}"
            ),
            CollabSpecError::InvalidFieldName { max_bytes } => {
                write!(f, "字段名称为空或超过最大长度 {max_bytes} 字节")
            }
            CollabSpecError::InvalidTagName { max_bytes } => {
                write!(f, "标签名称为空或超过最大长度 {max_bytes} 字节")
            }
            CollabSpecError::InvalidClipDuration => write!(f, "片段时值必须大于零个音乐刻度"),
            CollabSpecError::EntityAlreadyDeleted { entity } => {
                write!(f, "目标实体 {entity:?} 已被墓碑删除，禁止继续写入")
            }
            CollabSpecError::EmptyDeltaBatch { batch_id } => {
                write!(f, "增量批次 {batch_id} 不包含任何操作")
            }
            CollabSpecError::BatchChecksumMismatch {
                batch_id,
                recorded,
                computed,
            } => write!(
                f,
                "增量批次 {batch_id} 校验和不匹配：记录值 {recorded:#018x}，实算值 {computed:#018x}"
            ),
            CollabSpecError::MergeConflictRejected { entity } => {
                write!(f, "目标实体 {entity:?} 合入冲突被当前严格策略拒绝")
            }
            CollabSpecError::ManifestIntegrityMismatch { recorded, computed } => write!(
                f,
                "协同状态清单校验和不匹配：记录值 {recorded:#018x}，实算值 {computed:#018x}"
            ),
            CollabSpecError::InvariantViolation { detail } => {
                write!(f, "协同状态不变量校验失败：{detail}")
            }
        }
    }
}

impl std::error::Error for CollabSpecError {}

#[cfg(test)]
mod tests;
