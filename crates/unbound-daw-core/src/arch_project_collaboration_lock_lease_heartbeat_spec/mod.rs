use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FencingToken(u64);

impl FencingToken {
    pub fn value(self) -> u64 {
        self.0
    }

    pub fn is_newer_than(self, other: Self) -> bool {
        self.0 > other.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LeaseId(u64);

impl LeaseId {
    pub fn value(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LeaseScope {
    Project,
    Track(u64),
}

impl LeaseScope {
    pub fn conflicts_with(self, other: Self) -> bool {
        match (self, other) {
            (Self::Project, _) | (_, Self::Project) => true,
            (Self::Track(left), Self::Track(right)) => left == right,
        }
    }

    pub fn label_zh(self) -> String {
        match self {
            Self::Project => String::from("工程级独占租约"),
            Self::Track(track_id) => format!("轨道级租约({})", track_id),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeasePhase {
    Active,
    Quarantined,
    Expired,
}

impl LeasePhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "生效中",
            Self::Quarantined => "脑裂隔离宽限中",
            Self::Expired => "已过期",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeasePolicy {
    pub min_ttl_ms: u64,
    pub default_ttl_ms: u64,
    pub max_ttl_ms: u64,
    pub grace_period_ms: u64,
    pub max_clock_skew_ms: u64,
    pub max_holder_id_len: usize,
    pub max_isolation_events: usize,
}

impl Default for LeasePolicy {
    fn default() -> Self {
        Self {
            min_ttl_ms: 1_000,
            default_ttl_ms: 10_000,
            max_ttl_ms: 60_000,
            grace_period_ms: 2_000,
            max_clock_skew_ms: 500,
            max_holder_id_len: 128,
            max_isolation_events: 1_024,
        }
    }
}

impl LeasePolicy {
    pub fn validate(&self) -> Result<(), LeaseError> {
        if self.min_ttl_ms == 0 {
            return Err(LeaseError::InvalidPolicy {
                reason: "最小租约时长必须大于零毫秒",
            });
        }
        if self.max_ttl_ms < self.min_ttl_ms {
            return Err(LeaseError::InvalidPolicy {
                reason: "最大租约时长不能小于最小租约时长",
            });
        }
        if self.default_ttl_ms < self.min_ttl_ms || self.default_ttl_ms > self.max_ttl_ms {
            return Err(LeaseError::InvalidPolicy {
                reason: "默认租约时长必须落在最小与最大范围之间",
            });
        }
        if self.max_holder_id_len == 0 {
            return Err(LeaseError::InvalidPolicy {
                reason: "持有者标识最大长度必须大于零",
            });
        }
        if self.max_isolation_events == 0 {
            return Err(LeaseError::InvalidPolicy {
                reason: "隔离审计事件容量必须大于零",
            });
        }
        Ok(())
    }

    pub fn resolve_ttl(&self, requested_ttl_ms: Option<u64>) -> Result<u64, LeaseError> {
        let ttl = requested_ttl_ms.unwrap_or(self.default_ttl_ms);
        if ttl < self.min_ttl_ms || ttl > self.max_ttl_ms {
            return Err(LeaseError::InvalidTtl {
                requested_ms: ttl,
                min_ms: self.min_ttl_ms,
                max_ms: self.max_ttl_ms,
            });
        }
        Ok(ttl)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeaseError {
    InvalidPolicy {
        reason: &'static str,
    },
    InvalidHolderId {
        reason: &'static str,
    },
    InvalidTtl {
        requested_ms: u64,
        min_ms: u64,
        max_ms: u64,
    },
    ClockRegression {
        observed_ms: u64,
        last_ms: u64,
        max_skew_ms: u64,
    },
    TokenExhausted,
    LeaseIdExhausted,
    ScopeConflict {
        requested: LeaseScope,
        existing: LeaseScope,
        holder_id: String,
        active_token: FencingToken,
        phase: LeasePhase,
    },
    DuplicateLease {
        scope: LeaseScope,
        holder_id: String,
        active_token: FencingToken,
    },
    LeaseNotFound {
        scope: LeaseScope,
    },
    HolderMismatch {
        scope: LeaseScope,
        owner_id: String,
        caller_id: String,
    },
    StaleFencingToken {
        scope: LeaseScope,
        caller_id: String,
        provided: FencingToken,
        required: FencingToken,
    },
    LeaseInQuarantine {
        scope: LeaseScope,
        holder_id: String,
        quarantine_until_ms: u64,
        now_ms: u64,
    },
    LeaseExpired {
        scope: LeaseScope,
        holder_id: String,
        expired_at_ms: u64,
        now_ms: u64,
    },
    TakeoverNotEligible {
        scope: LeaseScope,
        holder_id: String,
        phase: LeasePhase,
        quarantine_until_ms: u64,
        now_ms: u64,
    },
    WriterIsolated {
        scope: LeaseScope,
        caller_id: String,
        token: FencingToken,
    },
}

impl fmt::Display for LeaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy { reason } => write!(formatter, "租约策略非法: {}", reason),
            Self::InvalidHolderId { reason } => write!(formatter, "持有者标识非法: {}", reason),
            Self::InvalidTtl {
                requested_ms,
                min_ms,
                max_ms,
            } => write!(
                formatter,
                "请求租约时长 {} 毫秒超出允许范围 [{}, {}] 毫秒",
                requested_ms, min_ms, max_ms
            ),
            Self::ClockRegression {
                observed_ms,
                last_ms,
                max_skew_ms,
            } => write!(
                formatter,
                "检测到时钟回退: 当前 {} 毫秒，高水位 {} 毫秒，最大容忍偏差 {} 毫秒",
                observed_ms, last_ms, max_skew_ms
            ),
            Self::TokenExhausted => write!(formatter, "单调隔离令牌空间已耗尽"),
            Self::LeaseIdExhausted => write!(formatter, "租约标识空间已耗尽"),
            Self::ScopeConflict {
                requested,
                existing,
                holder_id,
                active_token,
                phase,
            } => write!(
                formatter,
                "租约作用域冲突: 请求{}与持有者 {} 的{}(令牌 {}，状态:{})互斥",
                requested.label_zh(),
                holder_id,
                existing.label_zh(),
                active_token.value(),
                phase.label_zh()
            ),
            Self::DuplicateLease {
                scope,
                holder_id,
                active_token,
            } => write!(
                formatter,
                "持有者 {} 已持有{}(令牌 {})，请改用心跳续期",
                holder_id,
                scope.label_zh(),
                active_token.value()
            ),
            Self::LeaseNotFound { scope } => {
                write!(formatter, "未找到{}的活动记录", scope.label_zh())
            }
            Self::HolderMismatch {
                scope,
                owner_id,
                caller_id,
            } => write!(
                formatter,
                "{}当前归属持有者 {}，拒绝来自 {} 的操作",
                scope.label_zh(),
                owner_id,
                caller_id
            ),
            Self::StaleFencingToken {
                scope,
                caller_id,
                provided,
                required,
            } => write!(
                formatter,
                "拒绝陈旧写者 {} 操作{}: 提交令牌 {}，当前至少需要令牌 {}",
                caller_id,
                scope.label_zh(),
                provided.value(),
                required.value()
            ),
            Self::LeaseInQuarantine {
                scope,
                holder_id,
                quarantine_until_ms,
                now_ms,
            } => write!(
                formatter,
                "持有者 {} 的{}处于脑裂隔离宽限期(当前 {} 毫秒，隔离结束 {} 毫秒)",
                holder_id,
                scope.label_zh(),
                now_ms,
                quarantine_until_ms
            ),
            Self::LeaseExpired {
                scope,
                holder_id,
                expired_at_ms,
                now_ms,
            } => write!(
                formatter,
                "持有者 {} 的{}已于 {} 毫秒过期(当前 {} 毫秒)",
                holder_id,
                scope.label_zh(),
                expired_at_ms,
                now_ms
            ),
            Self::TakeoverNotEligible {
                scope,
                holder_id,
                phase,
                quarantine_until_ms,
                now_ms,
            } => write!(
                formatter,
                "{}尚不可接管: 持有者 {} 当前状态为{}，需等待至 {} 毫秒(当前 {} 毫秒)",
                scope.label_zh(),
                holder_id,
                phase.label_zh(),
                quarantine_until_ms,
                now_ms
            ),
            Self::WriterIsolated {
                scope,
                caller_id,
                token,
            } => write!(
                formatter,
                "写者 {} 及其令牌 {} 在{}上已被隔离拒绝",
                caller_id,
                token.value(),
                scope.label_zh()
            ),
        }
    }
}

impl std::error::Error for LeaseError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaseRecord {
    pub lease_id: LeaseId,
    pub scope: LeaseScope,
    pub holder_id: String,
    pub token: FencingToken,
    pub granted_at_ms: u64,
    pub last_heartbeat_ms: u64,
    pub expires_at_ms: u64,
    pub quarantine_until_ms: u64,
    pub renew_count: u64,
    pub manually_quarantined: bool,
}

impl LeaseRecord {
    pub fn phase_at(&self, now_ms: u64) -> LeasePhase {
        if now_ms >= self.quarantine_until_ms {
            LeasePhase::Expired
        } else if self.manually_quarantined || now_ms >= self.expires_at_ms {
            LeasePhase::Quarantined
        } else {
            LeasePhase::Active
        }
    }

    pub fn remaining_ttl_ms(&self, now_ms: u64) -> u64 {
        if self.manually_quarantined || now_ms >= self.expires_at_ms {
            0
        } else {
            self.expires_at_ms.saturating_sub(now_ms)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeartbeatReceipt {
    pub lease_id: LeaseId,
    pub scope: LeaseScope,
    pub holder_id: String,
    pub token: FencingToken,
    pub renewed_at_ms: u64,
    pub expires_at_ms: u64,
    pub quarantine_until_ms: u64,
    pub renew_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeoverReceipt {
    pub new_lease: LeaseRecord,
    pub previous_holder_id: String,
    pub previous_token: FencingToken,
    pub taken_over_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WritePermit {
    pub scope: LeaseScope,
    pub holder_id: String,
    pub token: FencingToken,
    pub verified_at_ms: u64,
    pub expires_at_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsolationReason {
    ExpiredTakeover,
    LeaseReleased,
    ManualQuarantine,
    StaleWriteRejected,
    StaleHeartbeatRejected,
    ExpiredReaped,
}

impl IsolationReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExpiredTakeover => "过期接管隔离旧持有者",
            Self::LeaseReleased => "主动释放后失效旧令牌",
            Self::ManualQuarantine => "人工脑裂隔离",
            Self::StaleWriteRejected => "拦截陈旧写请求",
            Self::StaleHeartbeatRejected => "拦截陈旧心跳续期",
            Self::ExpiredReaped => "清扫过期租约并隔离",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsolationEvent {
    pub event_seq: u64,
    pub scope: LeaseScope,
    pub holder_id: String,
    pub token: FencingToken,
    pub reason: IsolationReason,
    pub at_ms: u64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaseAuditSnapshot {
    pub active_count: usize,
    pub quarantined_count: usize,
    pub expired_count: usize,
    pub next_token_preview: u64,
    pub isolated_token_count: usize,
    pub isolation_event_count: usize,
    pub rejected_write_count: u64,
    pub last_observed_ms: u64,
}

#[derive(Debug, Clone)]
pub struct CollaborationLeaseCoordinator {
    policy: LeasePolicy,
    next_token: u64,
    next_lease_id: u64,
    next_event_seq: u64,
    last_observed_ms: u64,
    rejected_write_count: u64,
    leases: BTreeMap<LeaseScope, LeaseRecord>,
    scope_token_floor: BTreeMap<LeaseScope, FencingToken>,
    isolated_tokens: BTreeSet<FencingToken>,
    isolation_events: Vec<IsolationEvent>,
}

impl CollaborationLeaseCoordinator {
    pub fn new(policy: LeasePolicy) -> Result<Self, LeaseError> {
        policy.validate()?;
        Ok(Self {
            policy,
            next_token: 1,
            next_lease_id: 1,
            next_event_seq: 1,
            last_observed_ms: 0,
            rejected_write_count: 0,
            leases: BTreeMap::new(),
            scope_token_floor: BTreeMap::new(),
            isolated_tokens: BTreeSet::new(),
            isolation_events: Vec::new(),
        })
    }

    pub fn policy(&self) -> &LeasePolicy {
        &self.policy
    }

    pub fn active_leases(&self) -> Vec<&LeaseRecord> {
        self.leases.values().collect()
    }

    pub fn lease_for(&self, scope: LeaseScope) -> Option<&LeaseRecord> {
        self.leases.get(&scope)
    }

    pub fn scope_floor_token(&self, scope: LeaseScope) -> Option<FencingToken> {
        self.scope_token_floor.get(&scope).copied()
    }

    pub fn is_token_isolated(&self, token: FencingToken) -> bool {
        self.isolated_tokens.contains(&token)
    }

    pub fn isolation_events(&self) -> &[IsolationEvent] {
        &self.isolation_events
    }

    pub fn audit_snapshot(&self, now_ms: u64) -> LeaseAuditSnapshot {
        let mut active_count = 0usize;
        let mut quarantined_count = 0usize;
        let mut expired_count = 0usize;
        for record in self.leases.values() {
            match record.phase_at(now_ms) {
                LeasePhase::Active => active_count = active_count.saturating_add(1),
                LeasePhase::Quarantined => quarantined_count = quarantined_count.saturating_add(1),
                LeasePhase::Expired => expired_count = expired_count.saturating_add(1),
            }
        }
        LeaseAuditSnapshot {
            active_count,
            quarantined_count,
            expired_count,
            next_token_preview: self.next_token,
            isolated_token_count: self.isolated_tokens.len(),
            isolation_event_count: self.isolation_events.len(),
            rejected_write_count: self.rejected_write_count,
            last_observed_ms: self.last_observed_ms,
        }
    }

    pub fn acquire_lease(
        &mut self,
        scope: LeaseScope,
        holder_id: &str,
        now_ms: u64,
        requested_ttl_ms: Option<u64>,
    ) -> Result<LeaseRecord, LeaseError> {
        let normalized_holder = self.validate_holder(holder_id)?;
        let ttl_ms = self.policy.resolve_ttl(requested_ttl_ms)?;
        self.advance_clock(now_ms)?;
        let mut expired_scopes = Vec::new();
        for (existing_scope, existing) in &self.leases {
            if !scope.conflicts_with(*existing_scope) {
                continue;
            }
            let phase = existing.phase_at(now_ms);
            match phase {
                LeasePhase::Expired => expired_scopes.push(*existing_scope),
                LeasePhase::Active
                    if *existing_scope == scope && existing.holder_id == normalized_holder =>
                {
                    return Err(LeaseError::DuplicateLease {
                        scope,
                        holder_id: normalized_holder,
                        active_token: existing.token,
                    });
                }
                LeasePhase::Active | LeasePhase::Quarantined => {
                    return Err(LeaseError::ScopeConflict {
                        requested: scope,
                        existing: *existing_scope,
                        holder_id: existing.holder_id.clone(),
                        active_token: existing.token,
                        phase,
                    });
                }
            }
        }
        for expired_scope in expired_scopes {
            self.retire_expired_scope(expired_scope, now_ms, IsolationReason::ExpiredReaped);
        }
        let record = self.mint_lease(scope, normalized_holder, now_ms, ttl_ms)?;
        self.leases.insert(scope, record.clone());
        Ok(record)
    }

    pub fn renew_lease(
        &mut self,
        scope: LeaseScope,
        holder_id: &str,
        token: FencingToken,
        now_ms: u64,
        requested_ttl_ms: Option<u64>,
    ) -> Result<HeartbeatReceipt, LeaseError> {
        let normalized_holder = self.validate_holder(holder_id)?;
        let ttl_ms = self.policy.resolve_ttl(requested_ttl_ms)?;
        self.advance_clock(now_ms)?;
        if self.isolated_tokens.contains(&token) {
            self.record_isolation(
                scope,
                &normalized_holder,
                token,
                IsolationReason::StaleHeartbeatRejected,
                now_ms,
                String::from("该令牌已被列入隔离集合"),
            );
            return Err(LeaseError::WriterIsolated {
                scope,
                caller_id: normalized_holder,
                token,
            });
        }
        let floor = self.scope_token_floor.get(&scope).copied();
        let Some(existing) = self.leases.get(&scope).cloned() else {
            if let Some(required) = floor
                && token.value() <= required.value()
            {
                self.record_isolation(
                    scope,
                    &normalized_holder,
                    token,
                    IsolationReason::StaleHeartbeatRejected,
                    now_ms,
                    String::from("租约已释放或过期，旧令牌续期被拒"),
                );
                return Err(LeaseError::StaleFencingToken {
                    scope,
                    caller_id: normalized_holder,
                    provided: token,
                    required: FencingToken(required.value().saturating_add(1)),
                });
            }
            return Err(LeaseError::LeaseNotFound { scope });
        };
        if token != existing.token {
            self.record_isolation(
                scope,
                &normalized_holder,
                token,
                IsolationReason::StaleHeartbeatRejected,
                now_ms,
                format!(
                    "期望令牌 {}，收到令牌 {}",
                    existing.token.value(),
                    token.value()
                ),
            );
            return Err(LeaseError::StaleFencingToken {
                scope,
                caller_id: normalized_holder,
                provided: token,
                required: existing.token,
            });
        }
        if existing.holder_id != normalized_holder {
            return Err(LeaseError::HolderMismatch {
                scope,
                owner_id: existing.holder_id,
                caller_id: normalized_holder,
            });
        }
        match existing.phase_at(now_ms) {
            LeasePhase::Quarantined => {
                return Err(LeaseError::LeaseInQuarantine {
                    scope,
                    holder_id: existing.holder_id,
                    quarantine_until_ms: existing.quarantine_until_ms,
                    now_ms,
                });
            }
            LeasePhase::Expired => {
                self.retire_expired_scope(scope, now_ms, IsolationReason::ExpiredReaped);
                return Err(LeaseError::LeaseExpired {
                    scope,
                    holder_id: existing.holder_id,
                    expired_at_ms: existing.expires_at_ms,
                    now_ms,
                });
            }
            LeasePhase::Active => {}
        }
        let expires_at_ms = now_ms.saturating_add(ttl_ms);
        let quarantine_until_ms = expires_at_ms.saturating_add(self.policy.grace_period_ms);
        let mut updated = existing;
        updated.last_heartbeat_ms = now_ms;
        updated.expires_at_ms = expires_at_ms;
        updated.quarantine_until_ms = quarantine_until_ms;
        updated.renew_count = updated.renew_count.saturating_add(1);
        let receipt = HeartbeatReceipt {
            lease_id: updated.lease_id,
            scope: updated.scope,
            holder_id: updated.holder_id.clone(),
            token: updated.token,
            renewed_at_ms: now_ms,
            expires_at_ms,
            quarantine_until_ms,
            renew_count: updated.renew_count,
        };
        self.leases.insert(scope, updated);
        Ok(receipt)
    }

    pub fn takeover_lease(
        &mut self,
        scope: LeaseScope,
        new_holder_id: &str,
        now_ms: u64,
        requested_ttl_ms: Option<u64>,
    ) -> Result<TakeoverReceipt, LeaseError> {
        let normalized_holder = self.validate_holder(new_holder_id)?;
        let ttl_ms = self.policy.resolve_ttl(requested_ttl_ms)?;
        self.advance_clock(now_ms)?;
        for (existing_scope, existing) in &self.leases {
            if !scope.conflicts_with(*existing_scope) || *existing_scope == scope {
                continue;
            }
            let phase = existing.phase_at(now_ms);
            if phase != LeasePhase::Expired {
                return Err(LeaseError::ScopeConflict {
                    requested: scope,
                    existing: *existing_scope,
                    holder_id: existing.holder_id.clone(),
                    active_token: existing.token,
                    phase,
                });
            }
        }
        let Some(previous) = self.leases.get(&scope).cloned() else {
            return Err(LeaseError::LeaseNotFound { scope });
        };
        let phase = previous.phase_at(now_ms);
        if phase != LeasePhase::Expired {
            return Err(LeaseError::TakeoverNotEligible {
                scope,
                holder_id: previous.holder_id,
                phase,
                quarantine_until_ms: previous.quarantine_until_ms,
                now_ms,
            });
        }
        let conflicting_expired: Vec<LeaseScope> = self
            .leases
            .keys()
            .copied()
            .filter(|existing_scope| {
                *existing_scope != scope && scope.conflicts_with(*existing_scope)
            })
            .collect();
        for expired_scope in conflicting_expired {
            self.retire_expired_scope(expired_scope, now_ms, IsolationReason::ExpiredReaped);
        }
        self.isolated_tokens.insert(previous.token);
        self.raise_scope_floor(scope, previous.token);
        self.record_isolation(
            scope,
            &previous.holder_id,
            previous.token,
            IsolationReason::ExpiredTakeover,
            now_ms,
            format!("已被新持有者 {} 接管", normalized_holder),
        );
        let new_lease = self.mint_lease(scope, normalized_holder, now_ms, ttl_ms)?;
        self.leases.insert(scope, new_lease.clone());
        Ok(TakeoverReceipt {
            new_lease,
            previous_holder_id: previous.holder_id,
            previous_token: previous.token,
            taken_over_at_ms: now_ms,
        })
    }

    pub fn validate_write(
        &mut self,
        scope: LeaseScope,
        holder_id: &str,
        token: FencingToken,
        now_ms: u64,
    ) -> Result<WritePermit, LeaseError> {
        let normalized_holder = self.validate_holder(holder_id)?;
        self.advance_clock(now_ms)?;
        if self.isolated_tokens.contains(&token) {
            self.rejected_write_count = self.rejected_write_count.saturating_add(1);
            self.record_isolation(
                scope,
                &normalized_holder,
                token,
                IsolationReason::StaleWriteRejected,
                now_ms,
                String::from("写请求携带已隔离令牌"),
            );
            return Err(LeaseError::WriterIsolated {
                scope,
                caller_id: normalized_holder,
                token,
            });
        }
        let Some(existing) = self.leases.get(&scope).cloned() else {
            if let Some(floor) = self.scope_token_floor.get(&scope).copied()
                && token.value() <= floor.value()
            {
                self.rejected_write_count = self.rejected_write_count.saturating_add(1);
                self.record_isolation(
                    scope,
                    &normalized_holder,
                    token,
                    IsolationReason::StaleWriteRejected,
                    now_ms,
                    String::from("租约已失效，旧写者被隔离"),
                );
                return Err(LeaseError::StaleFencingToken {
                    scope,
                    caller_id: normalized_holder,
                    provided: token,
                    required: FencingToken(floor.value().saturating_add(1)),
                });
            }
            return Err(LeaseError::LeaseNotFound { scope });
        };
        if token != existing.token {
            self.rejected_write_count = self.rejected_write_count.saturating_add(1);
            self.record_isolation(
                scope,
                &normalized_holder,
                token,
                IsolationReason::StaleWriteRejected,
                now_ms,
                format!(
                    "写者令牌 {} 落后于活动令牌 {}",
                    token.value(),
                    existing.token.value()
                ),
            );
            return Err(LeaseError::StaleFencingToken {
                scope,
                caller_id: normalized_holder,
                provided: token,
                required: existing.token,
            });
        }
        if existing.holder_id != normalized_holder {
            self.rejected_write_count = self.rejected_write_count.saturating_add(1);
            return Err(LeaseError::HolderMismatch {
                scope,
                owner_id: existing.holder_id,
                caller_id: normalized_holder,
            });
        }
        match existing.phase_at(now_ms) {
            LeasePhase::Quarantined => {
                self.rejected_write_count = self.rejected_write_count.saturating_add(1);
                Err(LeaseError::LeaseInQuarantine {
                    scope,
                    holder_id: existing.holder_id,
                    quarantine_until_ms: existing.quarantine_until_ms,
                    now_ms,
                })
            }
            LeasePhase::Expired => {
                self.rejected_write_count = self.rejected_write_count.saturating_add(1);
                self.retire_expired_scope(scope, now_ms, IsolationReason::ExpiredReaped);
                Err(LeaseError::LeaseExpired {
                    scope,
                    holder_id: existing.holder_id,
                    expired_at_ms: existing.expires_at_ms,
                    now_ms,
                })
            }
            LeasePhase::Active => Ok(WritePermit {
                scope,
                holder_id: normalized_holder,
                token,
                verified_at_ms: now_ms,
                expires_at_ms: existing.expires_at_ms,
            }),
        }
    }

    pub fn release_lease(
        &mut self,
        scope: LeaseScope,
        holder_id: &str,
        token: FencingToken,
        now_ms: u64,
    ) -> Result<LeaseRecord, LeaseError> {
        let normalized_holder = self.validate_holder(holder_id)?;
        self.advance_clock(now_ms)?;
        let Some(existing) = self.leases.get(&scope).cloned() else {
            return Err(LeaseError::LeaseNotFound { scope });
        };
        if token != existing.token {
            return Err(LeaseError::StaleFencingToken {
                scope,
                caller_id: normalized_holder,
                provided: token,
                required: existing.token,
            });
        }
        if existing.holder_id != normalized_holder {
            return Err(LeaseError::HolderMismatch {
                scope,
                owner_id: existing.holder_id,
                caller_id: normalized_holder,
            });
        }
        self.leases.remove(&scope);
        self.isolated_tokens.insert(existing.token);
        self.raise_scope_floor(scope, existing.token);
        self.record_isolation(
            scope,
            &existing.holder_id,
            existing.token,
            IsolationReason::LeaseReleased,
            now_ms,
            String::from("持有者主动释放租约并注销令牌"),
        );
        Ok(existing)
    }

    pub fn quarantine_holder(
        &mut self,
        holder_id: &str,
        now_ms: u64,
        reason: &str,
    ) -> Result<Vec<LeaseRecord>, LeaseError> {
        let normalized_holder = self.validate_holder(holder_id)?;
        self.advance_clock(now_ms)?;
        let target_scopes: Vec<LeaseScope> = self
            .leases
            .iter()
            .filter_map(|(scope, record)| {
                if record.holder_id == normalized_holder {
                    Some(*scope)
                } else {
                    None
                }
            })
            .collect();
        let detail = if reason.trim().is_empty() {
            String::from("检测到疑似脑裂分区")
        } else {
            reason.trim().to_string()
        };
        let mut quarantined = Vec::new();
        for scope in target_scopes {
            if let Some(record) = self.leases.get_mut(&scope) {
                record.manually_quarantined = true;
                record.expires_at_ms = record.expires_at_ms.min(now_ms);
                let snapshot = record.clone();
                self.isolated_tokens.insert(snapshot.token);
                self.raise_scope_floor(scope, snapshot.token);
                self.record_isolation(
                    scope,
                    &snapshot.holder_id,
                    snapshot.token,
                    IsolationReason::ManualQuarantine,
                    now_ms,
                    detail.clone(),
                );
                quarantined.push(snapshot);
            }
        }
        Ok(quarantined)
    }

    pub fn reap_expired(&mut self, now_ms: u64) -> Result<Vec<LeaseRecord>, LeaseError> {
        self.advance_clock(now_ms)?;
        let expired_scopes: Vec<LeaseScope> = self
            .leases
            .iter()
            .filter_map(|(scope, record)| {
                if record.phase_at(now_ms) == LeasePhase::Expired {
                    Some(*scope)
                } else {
                    None
                }
            })
            .collect();
        let mut reaped = Vec::new();
        for scope in expired_scopes {
            if let Some(record) =
                self.retire_expired_scope(scope, now_ms, IsolationReason::ExpiredReaped)
            {
                reaped.push(record);
            }
        }
        Ok(reaped)
    }

    fn validate_holder(&self, holder_id: &str) -> Result<String, LeaseError> {
        let trimmed = holder_id.trim();
        if trimmed.is_empty() {
            return Err(LeaseError::InvalidHolderId {
                reason: "持有者标识不能为空白",
            });
        }
        if trimmed.len() > self.policy.max_holder_id_len {
            return Err(LeaseError::InvalidHolderId {
                reason: "持有者标识超过最大允许长度",
            });
        }
        Ok(trimmed.to_string())
    }

    fn advance_clock(&mut self, now_ms: u64) -> Result<(), LeaseError> {
        if now_ms < self.last_observed_ms {
            let rollback = self.last_observed_ms.saturating_sub(now_ms);
            if rollback > self.policy.max_clock_skew_ms {
                return Err(LeaseError::ClockRegression {
                    observed_ms: now_ms,
                    last_ms: self.last_observed_ms,
                    max_skew_ms: self.policy.max_clock_skew_ms,
                });
            }
            return Ok(());
        }
        self.last_observed_ms = now_ms;
        Ok(())
    }

    fn mint_lease(
        &mut self,
        scope: LeaseScope,
        holder_id: String,
        now_ms: u64,
        ttl_ms: u64,
    ) -> Result<LeaseRecord, LeaseError> {
        if self.next_token == u64::MAX {
            return Err(LeaseError::TokenExhausted);
        }
        if self.next_lease_id == u64::MAX {
            return Err(LeaseError::LeaseIdExhausted);
        }
        let token = FencingToken(self.next_token);
        let lease_id = LeaseId(self.next_lease_id);
        self.next_token = self.next_token.saturating_add(1);
        self.next_lease_id = self.next_lease_id.saturating_add(1);
        let expires_at_ms = now_ms.saturating_add(ttl_ms);
        let quarantine_until_ms = expires_at_ms.saturating_add(self.policy.grace_period_ms);
        self.raise_scope_floor(scope, token);
        Ok(LeaseRecord {
            lease_id,
            scope,
            holder_id,
            token,
            granted_at_ms: now_ms,
            last_heartbeat_ms: now_ms,
            expires_at_ms,
            quarantine_until_ms,
            renew_count: 0,
            manually_quarantined: false,
        })
    }

    fn raise_scope_floor(&mut self, scope: LeaseScope, token: FencingToken) {
        let entry = self.scope_token_floor.entry(scope).or_insert(token);
        if token.value() > entry.value() {
            *entry = token;
        }
    }

    fn retire_expired_scope(
        &mut self,
        scope: LeaseScope,
        now_ms: u64,
        reason: IsolationReason,
    ) -> Option<LeaseRecord> {
        let record = self.leases.remove(&scope)?;
        self.isolated_tokens.insert(record.token);
        self.raise_scope_floor(scope, record.token);
        self.record_isolation(
            scope,
            &record.holder_id,
            record.token,
            reason,
            now_ms,
            format!("租约于 {} 毫秒进入隔离终态", record.quarantine_until_ms),
        );
        Some(record)
    }

    fn record_isolation(
        &mut self,
        scope: LeaseScope,
        holder_id: &str,
        token: FencingToken,
        reason: IsolationReason,
        at_ms: u64,
        detail: String,
    ) {
        if self.isolation_events.len() >= self.policy.max_isolation_events {
            self.isolation_events.remove(0);
        }
        let seq = self.next_event_seq;
        self.next_event_seq = self.next_event_seq.saturating_add(1);
        self.isolation_events.push(IsolationEvent {
            event_seq: seq,
            scope,
            holder_id: holder_id.to_string(),
            token,
            reason,
            at_ms,
            detail,
        });
    }
}

#[cfg(test)]
mod tests;
