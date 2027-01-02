use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct InstanceIdentity {
    pub instance_id: String,
    pub host_name: String,
    pub process_id: u32,
    pub session_label: String,
}

impl InstanceIdentity {
    pub fn new(
        instance_id: impl Into<String>,
        host_name: impl Into<String>,
        process_id: u32,
        session_label: impl Into<String>,
    ) -> Result<Self, LockLeaseError> {
        let instance_id = instance_id.into().trim().to_string();
        let host_name = host_name.into().trim().to_string();
        let session_label = session_label.into().trim().to_string();
        if instance_id.is_empty() {
            return Err(LockLeaseError::InvalidInput {
                field: "实例标识".to_string(),
                reason: "不能为空".to_string(),
            });
        }
        if host_name.is_empty() {
            return Err(LockLeaseError::InvalidInput {
                field: "主机名称".to_string(),
                reason: "不能为空".to_string(),
            });
        }
        if process_id == 0 {
            return Err(LockLeaseError::InvalidInput {
                field: "进程编号".to_string(),
                reason: "必须大于零".to_string(),
            });
        }
        if session_label.is_empty() {
            return Err(LockLeaseError::InvalidInput {
                field: "会话标签".to_string(),
                reason: "不能为空".to_string(),
            });
        }
        Ok(Self {
            instance_id,
            host_name,
            process_id,
            session_label,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProjectTarget {
    pub project_id: String,
    pub lockfile_path: String,
}

impl ProjectTarget {
    pub fn new(
        project_id: impl Into<String>,
        lockfile_path: impl Into<String>,
    ) -> Result<Self, LockLeaseError> {
        let project_id = project_id.into().trim().to_string();
        let lockfile_path = lockfile_path.into().trim().to_string();
        if project_id.is_empty() {
            return Err(LockLeaseError::InvalidInput {
                field: "工程标识".to_string(),
                reason: "不能为空".to_string(),
            });
        }
        if lockfile_path.is_empty() {
            return Err(LockLeaseError::InvalidInput {
                field: "锁文件路径".to_string(),
                reason: "不能为空".to_string(),
            });
        }
        Ok(Self {
            project_id,
            lockfile_path,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LeaseToken {
    pub lease_id: u64,
    pub fencing_epoch: u64,
    pub project_id: String,
    pub holder_instance_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeaseMode {
    ExclusiveReadWrite,
    ReadOnlySnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeaseHealthState {
    Active,
    GracePeriod,
    Expired,
    Revoked,
    Released,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ZombieTakeoverPolicy {
    Forbidden,
    AfterGraceExpired,
    AfterGraceAndDeadProcess,
    AllowForceOverride,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProcessLivenessHint {
    Alive,
    NotFound,
    UnknownRemoteHost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DegradationReason {
    ActiveWriterConflict,
    ExplicitReadOnlyRequest,
    ZombiePolicyBlocked,
    WriterDemoted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcquireIntent {
    ExclusiveStrict,
    ExclusiveOrReadOnlyFallback,
    ReadOnlySnapshot,
    PreemptZombie {
        liveness_hint: ProcessLivenessHint,
        fallback_to_read_only: bool,
    },
    ForceOverride {
        operator_reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeasePolicy {
    pub lease_ttl_ms: u64,
    pub heartbeat_interval_ms: u64,
    pub expiry_grace_ms: u64,
    pub zombie_takeover_policy: ZombieTakeoverPolicy,
    pub allow_read_only_fallback: bool,
    pub max_read_only_snapshots: usize,
    pub max_audit_entries: usize,
}

impl LeasePolicy {
    pub fn standard_daw() -> Self {
        Self {
            lease_ttl_ms: 30_000,
            heartbeat_interval_ms: 10_000,
            expiry_grace_ms: 5_000,
            zombie_takeover_policy: ZombieTakeoverPolicy::AfterGraceAndDeadProcess,
            allow_read_only_fallback: true,
            max_read_only_snapshots: 8,
            max_audit_entries: 128,
        }
    }

    pub fn validate(&self) -> Result<(), LockLeaseError> {
        if self.lease_ttl_ms == 0 {
            return Err(LockLeaseError::InvalidPolicy {
                reason: "租约生存时长必须大于零毫秒".to_string(),
            });
        }
        if self.heartbeat_interval_ms == 0 {
            return Err(LockLeaseError::InvalidPolicy {
                reason: "心跳续期间隔必须大于零毫秒".to_string(),
            });
        }
        if self.heartbeat_interval_ms >= self.lease_ttl_ms {
            return Err(LockLeaseError::InvalidPolicy {
                reason: "心跳续期间隔必须严格小于租约生存时长".to_string(),
            });
        }
        if self.max_read_only_snapshots == 0 {
            return Err(LockLeaseError::InvalidPolicy {
                reason: "只读快照并发上限必须至少为一项".to_string(),
            });
        }
        if self.max_audit_entries == 0 {
            return Err(LockLeaseError::InvalidPolicy {
                reason: "冲突审计保留条数上限必须至少为一条".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExclusiveLeaseRecord {
    pub token: LeaseToken,
    pub holder: InstanceIdentity,
    pub acquired_at_ms: u64,
    pub last_heartbeat_ms: u64,
    pub expires_at_ms: u64,
    pub renewal_count: u64,
}

impl ExclusiveLeaseRecord {
    pub fn evaluate_health(&self, now_ms: u64, expiry_grace_ms: u64) -> LeaseHealthState {
        if now_ms < self.expires_at_ms {
            LeaseHealthState::Active
        } else {
            let hard_deadline = self.expires_at_ms.saturating_add(expiry_grace_ms);
            if now_ms < hard_deadline {
                LeaseHealthState::GracePeriod
            } else {
                LeaseHealthState::Expired
            }
        }
    }

    pub fn remaining_ttl_ms(&self, now_ms: u64) -> u64 {
        self.expires_at_ms.saturating_sub(now_ms)
    }

    pub fn stale_duration_ms(&self, now_ms: u64) -> u64 {
        now_ms.saturating_sub(self.expires_at_ms)
    }

    pub fn to_manifest(&self, lockfile_path: &str) -> BTreeMap<String, String> {
        let mut fields = BTreeMap::new();
        fields.insert("schema_version".to_string(), "1".to_string());
        fields.insert("project_id".to_string(), self.token.project_id.clone());
        fields.insert("lockfile_path".to_string(), lockfile_path.to_string());
        fields.insert("lease_id".to_string(), self.token.lease_id.to_string());
        fields.insert(
            "fencing_epoch".to_string(),
            self.token.fencing_epoch.to_string(),
        );
        fields.insert(
            "holder_instance_id".to_string(),
            self.holder.instance_id.clone(),
        );
        fields.insert(
            "holder_host_name".to_string(),
            self.holder.host_name.clone(),
        );
        fields.insert(
            "holder_process_id".to_string(),
            self.holder.process_id.to_string(),
        );
        fields.insert(
            "holder_session_label".to_string(),
            self.holder.session_label.clone(),
        );
        fields.insert(
            "acquired_at_ms".to_string(),
            self.acquired_at_ms.to_string(),
        );
        fields.insert(
            "last_heartbeat_ms".to_string(),
            self.last_heartbeat_ms.to_string(),
        );
        fields.insert("expires_at_ms".to_string(), self.expires_at_ms.to_string());
        fields.insert("renewal_count".to_string(), self.renewal_count.to_string());
        fields
    }

    pub fn from_manifest(
        fields: &BTreeMap<String, String>,
    ) -> Result<(Self, String), LockLeaseError> {
        let version = require_manifest_field(fields, "schema_version")?;
        if version != "1" {
            return Err(LockLeaseError::CorruptedManifest {
                reason: format!("不支持的锁文件清单版本：{}", version),
            });
        }
        let project_id = require_manifest_field(fields, "project_id")?;
        let lockfile_path = require_manifest_field(fields, "lockfile_path")?;
        let lease_id = parse_manifest_u64(fields, "lease_id")?;
        let fencing_epoch = parse_manifest_u64(fields, "fencing_epoch")?;
        let holder_instance_id = require_manifest_field(fields, "holder_instance_id")?;
        let holder_host_name = require_manifest_field(fields, "holder_host_name")?;
        let holder_process_id = parse_manifest_u32(fields, "holder_process_id")?;
        let holder_session_label = require_manifest_field(fields, "holder_session_label")?;
        let acquired_at_ms = parse_manifest_u64(fields, "acquired_at_ms")?;
        let last_heartbeat_ms = parse_manifest_u64(fields, "last_heartbeat_ms")?;
        let expires_at_ms = parse_manifest_u64(fields, "expires_at_ms")?;
        let renewal_count = parse_manifest_u64(fields, "renewal_count")?;

        if lease_id == 0 || fencing_epoch == 0 {
            return Err(LockLeaseError::CorruptedManifest {
                reason: "锁文件清单中的租约编号与栅栏纪元必须大于零".to_string(),
            });
        }
        if last_heartbeat_ms < acquired_at_ms || expires_at_ms <= last_heartbeat_ms {
            return Err(LockLeaseError::CorruptedManifest {
                reason: "锁文件清单中的单调时间戳顺序无效".to_string(),
            });
        }

        let holder = InstanceIdentity::new(
            holder_instance_id.clone(),
            holder_host_name,
            holder_process_id,
            holder_session_label,
        )?;
        let target = ProjectTarget::new(project_id.clone(), lockfile_path)?;
        let record = Self {
            token: LeaseToken {
                lease_id,
                fencing_epoch,
                project_id: target.project_id,
                holder_instance_id,
            },
            holder,
            acquired_at_ms,
            last_heartbeat_ms,
            expires_at_ms,
            renewal_count,
        };
        Ok((record, target.lockfile_path))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadOnlySnapshotSession {
    pub snapshot_id: u64,
    pub project_id: String,
    pub instance: InstanceIdentity,
    pub attached_at_ms: u64,
    pub observed_fencing_epoch: u64,
    pub reason: DegradationReason,
    pub forked_copy_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcquireOutcome {
    GrantedExclusive {
        record: ExclusiveLeaseRecord,
        preempted_previous_holder: Option<String>,
    },
    DegradedReadOnly {
        snapshot: ReadOnlySnapshotSession,
        active_holder: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenewalReceipt {
    pub token: LeaseToken,
    pub last_heartbeat_ms: u64,
    pub expires_at_ms: u64,
    pub next_recommended_heartbeat_ms: u64,
    pub renewal_count: u64,
    pub recovered_from_grace_period: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditEventKind {
    LeaseAcquired,
    HeartbeatRenewed,
    LeaseReleased,
    ConflictRejected,
    DegradedToReadOnly,
    SnapshotDetached,
    SnapshotPromoted,
    WriterDemoted,
    ZombieTakeover,
    ForceOverrideTakeover,
    WriteFenceRejected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictAuditEntry {
    pub sequence_id: u64,
    pub timestamp_ms: u64,
    pub project_id: String,
    pub actor_instance_id: String,
    pub kind: AuditEventKind,
    pub fencing_epoch: u64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectLockDiagnostic {
    pub project_id: String,
    pub lockfile_path: String,
    pub current_fencing_epoch: u64,
    pub exclusive_holder_id: Option<String>,
    pub exclusive_state: LeaseHealthState,
    pub remaining_ttl_ms: u64,
    pub stale_duration_ms: u64,
    pub read_only_instances: BTreeSet<String>,
    pub conflict_count: u64,
    pub takeover_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockLeaseError {
    InvalidInput {
        field: String,
        reason: String,
    },
    InvalidPolicy {
        reason: String,
    },
    ClockRegression {
        last_observed_ms: u64,
        provided_ms: u64,
    },
    ProjectNotRegistered {
        project_id: String,
    },
    ActiveLeaseConflict {
        project_id: String,
        holder_instance_id: String,
        state: LeaseHealthState,
        remaining_ttl_ms: u64,
    },
    ZombieTakeoverDenied {
        project_id: String,
        reason: String,
    },
    ReadOnlyFallbackDisabled {
        project_id: String,
    },
    ReadOnlyCapacityExceeded {
        project_id: String,
        limit: usize,
    },
    SnapshotNotFound {
        project_id: String,
        instance_id: String,
    },
    NoActiveExclusiveLease {
        project_id: String,
    },
    StaleFencingEpoch {
        project_id: String,
        expected_epoch: u64,
        provided_epoch: u64,
    },
    LeaseIdentityMismatch {
        project_id: String,
        reason: String,
    },
    LeaseHardExpired {
        project_id: String,
        expired_at_ms: u64,
        now_ms: u64,
    },
    CorruptedManifest {
        reason: String,
    },
}

impl fmt::Display for LockLeaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput { field, reason } => {
                write!(f, "参数校验失败（{}）：{}", field, reason)
            }
            Self::InvalidPolicy { reason } => {
                write!(f, "租约策略配置无效：{}", reason)
            }
            Self::ClockRegression {
                last_observed_ms,
                provided_ms,
            } => {
                write!(
                    f,
                    "检测到单调时钟回退：上次观测时间为 {} 毫秒，当前传入为 {} 毫秒",
                    last_observed_ms, provided_ms
                )
            }
            Self::ProjectNotRegistered { project_id } => {
                write!(f, "未找到工程锁槽位记录：{}", project_id)
            }
            Self::ActiveLeaseConflict {
                project_id,
                holder_instance_id,
                state,
                remaining_ttl_ms,
            } => {
                write!(
                    f,
                    "工程 {} 存在活跃独占租约冲突，当前持有实例为 {}（状态：{}，剩余生存时长 {} 毫秒）",
                    project_id,
                    holder_instance_id,
                    health_state_label(*state),
                    remaining_ttl_ms
                )
            }
            Self::ZombieTakeoverDenied { project_id, reason } => {
                write!(f, "工程 {} 拒绝执行僵尸锁抢占：{}", project_id, reason)
            }
            Self::ReadOnlyFallbackDisabled { project_id } => {
                write!(f, "工程 {} 当前策略已禁用只读快照降级模式", project_id)
            }
            Self::ReadOnlyCapacityExceeded { project_id, limit } => {
                write!(
                    f,
                    "工程 {} 的只读快照并发实例数已达上限（{}）",
                    project_id, limit
                )
            }
            Self::SnapshotNotFound {
                project_id,
                instance_id,
            } => {
                write!(
                    f,
                    "工程 {} 中不存在实例 {} 对应的只读快照会话",
                    project_id, instance_id
                )
            }
            Self::NoActiveExclusiveLease { project_id } => {
                write!(f, "工程 {} 当前没有活跃的独占读写租约", project_id)
            }
            Self::StaleFencingEpoch {
                project_id,
                expected_epoch,
                provided_epoch,
            } => {
                write!(
                    f,
                    "工程 {} 租约栅栏纪元已过期：当前有效纪元为 {}，请求携带纪元为 {}",
                    project_id, expected_epoch, provided_epoch
                )
            }
            Self::LeaseIdentityMismatch { project_id, reason } => {
                write!(f, "工程 {} 租约身份校验失败：{}", project_id, reason)
            }
            Self::LeaseHardExpired {
                project_id,
                expired_at_ms,
                now_ms,
            } => {
                write!(
                    f,
                    "工程 {} 租约已超过宽限硬过期截止时间（到期 {} 毫秒，当前 {} 毫秒）",
                    project_id, expired_at_ms, now_ms
                )
            }
            Self::CorruptedManifest { reason } => {
                write!(f, "锁文件清单解析失败：{}", reason)
            }
        }
    }
}

impl std::error::Error for LockLeaseError {}

struct ProjectLockSlot {
    target: ProjectTarget,
    fencing_epoch: u64,
    exclusive: Option<ExclusiveLeaseRecord>,
    last_terminal_state: LeaseHealthState,
    snapshots: BTreeMap<String, ReadOnlySnapshotSession>,
    conflict_count: u64,
    takeover_count: u64,
}

pub struct ProjectLockLeaseCoordinator {
    policy: LeasePolicy,
    last_observed_ms: u64,
    next_lease_id: u64,
    next_snapshot_id: u64,
    next_audit_seq: u64,
    slots: BTreeMap<String, ProjectLockSlot>,
    audit_log: Vec<ConflictAuditEntry>,
}

impl ProjectLockLeaseCoordinator {
    pub fn new(policy: LeasePolicy) -> Result<Self, LockLeaseError> {
        policy.validate()?;
        Ok(Self {
            policy,
            last_observed_ms: 0,
            next_lease_id: 1,
            next_snapshot_id: 1,
            next_audit_seq: 1,
            slots: BTreeMap::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn policy(&self) -> &LeasePolicy {
        &self.policy
    }

    pub fn last_observed_ms(&self) -> u64 {
        self.last_observed_ms
    }

    pub fn audit_entries(&self) -> &[ConflictAuditEntry] {
        &self.audit_log
    }

    pub fn audit_entries_for_project(&self, project_id: &str) -> Vec<ConflictAuditEntry> {
        self.audit_log
            .iter()
            .filter(|entry| entry.project_id == project_id)
            .cloned()
            .collect()
    }

    pub fn acquire(
        &mut self,
        target: ProjectTarget,
        requester: InstanceIdentity,
        intent: AcquireIntent,
        now_ms: u64,
    ) -> Result<AcquireOutcome, LockLeaseError> {
        self.advance_clock(now_ms)?;
        let project_id = target.project_id.clone();
        self.ensure_slot(target);

        match intent {
            AcquireIntent::ReadOnlySnapshot => {
                let (active_holder, snapshot) = self.attach_read_only_snapshot(
                    &project_id,
                    requester,
                    DegradationReason::ExplicitReadOnlyRequest,
                    now_ms,
                )?;
                Ok(AcquireOutcome::DegradedReadOnly {
                    snapshot,
                    active_holder,
                })
            }
            AcquireIntent::ExclusiveStrict => {
                self.acquire_exclusive_inner(&project_id, requester, false, None, None, now_ms)
            }
            AcquireIntent::ExclusiveOrReadOnlyFallback => {
                self.acquire_exclusive_inner(&project_id, requester, true, None, None, now_ms)
            }
            AcquireIntent::PreemptZombie {
                liveness_hint,
                fallback_to_read_only,
            } => self.acquire_exclusive_inner(
                &project_id,
                requester,
                fallback_to_read_only,
                Some(liveness_hint),
                None,
                now_ms,
            ),
            AcquireIntent::ForceOverride { operator_reason } => {
                let trimmed = operator_reason.trim().to_string();
                if trimmed.is_empty() {
                    return Err(LockLeaseError::InvalidInput {
                        field: "强制抢占原因".to_string(),
                        reason: "不能为空".to_string(),
                    });
                }
                self.acquire_exclusive_inner(
                    &project_id,
                    requester,
                    false,
                    None,
                    Some(trimmed),
                    now_ms,
                )
            }
        }
    }

    pub fn renew_heartbeat(
        &mut self,
        token: &LeaseToken,
        now_ms: u64,
    ) -> Result<RenewalReceipt, LockLeaseError> {
        self.advance_clock(now_ms)?;
        let policy = self.policy.clone();

        let (receipt, audit_detail, actor_id, epoch) = {
            let slot = self.slots.get_mut(&token.project_id).ok_or_else(|| {
                LockLeaseError::ProjectNotRegistered {
                    project_id: token.project_id.clone(),
                }
            })?;

            let Some(record) = slot.exclusive.as_mut() else {
                return Err(LockLeaseError::NoActiveExclusiveLease {
                    project_id: token.project_id.clone(),
                });
            };

            validate_token_against_record(&token.project_id, token, record, slot.fencing_epoch)?;

            let health = record.evaluate_health(now_ms, policy.expiry_grace_ms);
            if health == LeaseHealthState::Expired {
                return Err(LockLeaseError::LeaseHardExpired {
                    project_id: token.project_id.clone(),
                    expired_at_ms: record.expires_at_ms.saturating_add(policy.expiry_grace_ms),
                    now_ms,
                });
            }

            let recovered_from_grace_period = health == LeaseHealthState::GracePeriod;
            record.last_heartbeat_ms = now_ms;
            record.expires_at_ms = now_ms.saturating_add(policy.lease_ttl_ms);
            record.renewal_count = record.renewal_count.saturating_add(1);

            let receipt = RenewalReceipt {
                token: record.token.clone(),
                last_heartbeat_ms: record.last_heartbeat_ms,
                expires_at_ms: record.expires_at_ms,
                next_recommended_heartbeat_ms: now_ms.saturating_add(policy.heartbeat_interval_ms),
                renewal_count: record.renewal_count,
                recovered_from_grace_period,
            };

            let detail = if recovered_from_grace_period {
                format!(
                    "实例 {} 在宽限期内完成心跳续期（第 {} 次），新过期时间 {} 毫秒",
                    record.holder.instance_id, record.renewal_count, record.expires_at_ms
                )
            } else {
                format!(
                    "实例 {} 完成常规心跳续期（第 {} 次），新过期时间 {} 毫秒",
                    record.holder.instance_id, record.renewal_count, record.expires_at_ms
                )
            };

            (
                receipt,
                detail,
                record.holder.instance_id.clone(),
                record.token.fencing_epoch,
            )
        };

        self.push_audit(
            now_ms,
            &token.project_id,
            &actor_id,
            AuditEventKind::HeartbeatRenewed,
            epoch,
            audit_detail,
        );

        Ok(receipt)
    }

    pub fn verify_write_fence(
        &mut self,
        token: &LeaseToken,
        now_ms: u64,
    ) -> Result<LeaseHealthState, LockLeaseError> {
        self.advance_clock(now_ms)?;
        let expiry_grace_ms = self.policy.expiry_grace_ms;

        let check_result: Result<LeaseHealthState, (LockLeaseError, u64, String)> = {
            let Some(slot) = self.slots.get(&token.project_id) else {
                return Err(LockLeaseError::ProjectNotRegistered {
                    project_id: token.project_id.clone(),
                });
            };
            let current_epoch = slot.fencing_epoch;
            match slot.exclusive.as_ref() {
                None => Err((
                    LockLeaseError::NoActiveExclusiveLease {
                        project_id: token.project_id.clone(),
                    },
                    current_epoch,
                    format!(
                        "实例 {} 写入栅栏校验失败：当前无活跃独占租约",
                        token.holder_instance_id
                    ),
                )),
                Some(record) => {
                    if let Err(err) = validate_token_against_record(
                        &token.project_id,
                        token,
                        record,
                        current_epoch,
                    ) {
                        let detail =
                            format!("实例 {} 写入栅栏被拦截：{}", token.holder_instance_id, err);
                        Err((err, current_epoch, detail))
                    } else {
                        let health = record.evaluate_health(now_ms, expiry_grace_ms);
                        if health == LeaseHealthState::Expired {
                            let err = LockLeaseError::LeaseHardExpired {
                                project_id: token.project_id.clone(),
                                expired_at_ms: record.expires_at_ms.saturating_add(expiry_grace_ms),
                                now_ms,
                            };
                            let detail = format!(
                                "实例 {} 写入栅栏被拦截：租约已超过硬过期时间",
                                token.holder_instance_id
                            );
                            Err((err, current_epoch, detail))
                        } else {
                            Ok(health)
                        }
                    }
                }
            }
        };

        match check_result {
            Ok(health) => Ok(health),
            Err((err, current_epoch, detail)) => {
                if let Some(slot) = self.slots.get_mut(&token.project_id) {
                    slot.conflict_count = slot.conflict_count.saturating_add(1);
                }
                self.push_audit(
                    now_ms,
                    &token.project_id,
                    &token.holder_instance_id,
                    AuditEventKind::WriteFenceRejected,
                    current_epoch,
                    detail,
                );
                Err(err)
            }
        }
    }

    pub fn release_exclusive(
        &mut self,
        token: &LeaseToken,
        now_ms: u64,
    ) -> Result<(), LockLeaseError> {
        self.advance_clock(now_ms)?;
        let (actor_id, epoch) = {
            let slot = self.slots.get_mut(&token.project_id).ok_or_else(|| {
                LockLeaseError::ProjectNotRegistered {
                    project_id: token.project_id.clone(),
                }
            })?;
            let Some(record) = slot.exclusive.as_ref() else {
                return Err(LockLeaseError::NoActiveExclusiveLease {
                    project_id: token.project_id.clone(),
                });
            };
            validate_token_against_record(&token.project_id, token, record, slot.fencing_epoch)?;
            let actor = record.holder.instance_id.clone();
            let epoch = record.token.fencing_epoch;
            slot.exclusive = None;
            slot.last_terminal_state = LeaseHealthState::Released;
            (actor, epoch)
        };

        self.push_audit(
            now_ms,
            &token.project_id,
            &actor_id,
            AuditEventKind::LeaseReleased,
            epoch,
            format!("实例 {} 主动释放工程独占读写租约", actor_id),
        );
        Ok(())
    }

    pub fn demote_writer_to_read_only(
        &mut self,
        token: &LeaseToken,
        now_ms: u64,
    ) -> Result<ReadOnlySnapshotSession, LockLeaseError> {
        self.advance_clock(now_ms)?;
        let holder = {
            let slot = self.slots.get_mut(&token.project_id).ok_or_else(|| {
                LockLeaseError::ProjectNotRegistered {
                    project_id: token.project_id.clone(),
                }
            })?;
            let Some(record) = slot.exclusive.as_ref() else {
                return Err(LockLeaseError::NoActiveExclusiveLease {
                    project_id: token.project_id.clone(),
                });
            };
            validate_token_against_record(&token.project_id, token, record, slot.fencing_epoch)?;
            if slot.snapshots.len() >= self.policy.max_read_only_snapshots
                && !slot.snapshots.contains_key(&record.holder.instance_id)
            {
                return Err(LockLeaseError::ReadOnlyCapacityExceeded {
                    project_id: token.project_id.clone(),
                    limit: self.policy.max_read_only_snapshots,
                });
            }
            let holder = record.holder.clone();
            slot.exclusive = None;
            slot.last_terminal_state = LeaseHealthState::Released;
            holder
        };

        let (_, snapshot) = self.attach_read_only_snapshot(
            &token.project_id,
            holder.clone(),
            DegradationReason::WriterDemoted,
            now_ms,
        )?;

        self.push_audit(
            now_ms,
            &token.project_id,
            &holder.instance_id,
            AuditEventKind::WriterDemoted,
            snapshot.observed_fencing_epoch,
            format!(
                "原写入实例 {} 主动降级为只读快照会话（快照编号 {}）",
                holder.instance_id, snapshot.snapshot_id
            ),
        );
        Ok(snapshot)
    }

    pub fn attach_forked_copy_path(
        &mut self,
        project_id: &str,
        instance_id: &str,
        forked_copy_path: impl Into<String>,
    ) -> Result<ReadOnlySnapshotSession, LockLeaseError> {
        let copy_path = forked_copy_path.into().trim().to_string();
        if copy_path.is_empty() {
            return Err(LockLeaseError::InvalidInput {
                field: "另存副本路径".to_string(),
                reason: "不能为空".to_string(),
            });
        }
        let slot =
            self.slots
                .get_mut(project_id)
                .ok_or_else(|| LockLeaseError::ProjectNotRegistered {
                    project_id: project_id.to_string(),
                })?;
        let session = slot.snapshots.get_mut(instance_id).ok_or_else(|| {
            LockLeaseError::SnapshotNotFound {
                project_id: project_id.to_string(),
                instance_id: instance_id.to_string(),
            }
        })?;
        session.forked_copy_path = Some(copy_path);
        Ok(session.clone())
    }

    pub fn detach_read_only_snapshot(
        &mut self,
        project_id: &str,
        instance_id: &str,
        now_ms: u64,
    ) -> Result<ReadOnlySnapshotSession, LockLeaseError> {
        self.advance_clock(now_ms)?;
        let (removed, epoch) = {
            let slot = self.slots.get_mut(project_id).ok_or_else(|| {
                LockLeaseError::ProjectNotRegistered {
                    project_id: project_id.to_string(),
                }
            })?;
            let removed = slot.snapshots.remove(instance_id).ok_or_else(|| {
                LockLeaseError::SnapshotNotFound {
                    project_id: project_id.to_string(),
                    instance_id: instance_id.to_string(),
                }
            })?;
            (removed, slot.fencing_epoch)
        };

        self.push_audit(
            now_ms,
            project_id,
            instance_id,
            AuditEventKind::SnapshotDetached,
            epoch,
            format!(
                "实例 {} 退出只读快照模式（快照编号 {}）",
                instance_id, removed.snapshot_id
            ),
        );
        Ok(removed)
    }

    pub fn promote_snapshot_to_exclusive(
        &mut self,
        project_id: &str,
        instance_id: &str,
        liveness_hint: Option<ProcessLivenessHint>,
        now_ms: u64,
    ) -> Result<ExclusiveLeaseRecord, LockLeaseError> {
        self.advance_clock(now_ms)?;
        let instance = {
            let slot =
                self.slots
                    .get(project_id)
                    .ok_or_else(|| LockLeaseError::ProjectNotRegistered {
                        project_id: project_id.to_string(),
                    })?;
            let session = slot.snapshots.get(instance_id).ok_or_else(|| {
                LockLeaseError::SnapshotNotFound {
                    project_id: project_id.to_string(),
                    instance_id: instance_id.to_string(),
                }
            })?;
            session.instance.clone()
        };

        let outcome =
            self.acquire_exclusive_inner(project_id, instance, false, liveness_hint, None, now_ms)?;
        match outcome {
            AcquireOutcome::GrantedExclusive { record, .. } => {
                if let Some(slot) = self.slots.get_mut(project_id) {
                    slot.snapshots.remove(instance_id);
                }
                self.push_audit(
                    now_ms,
                    project_id,
                    instance_id,
                    AuditEventKind::SnapshotPromoted,
                    record.token.fencing_epoch,
                    format!(
                        "只读快照实例 {} 成功升级为独占读写租约（纪元 {}）",
                        instance_id, record.token.fencing_epoch
                    ),
                );
                Ok(record)
            }
            AcquireOutcome::DegradedReadOnly { .. } => Err(LockLeaseError::ActiveLeaseConflict {
                project_id: project_id.to_string(),
                holder_instance_id: instance_id.to_string(),
                state: LeaseHealthState::Active,
                remaining_ttl_ms: 0,
            }),
        }
    }

    pub fn diagnose_project(
        &self,
        project_id: &str,
        now_ms: u64,
    ) -> Result<ProjectLockDiagnostic, LockLeaseError> {
        if now_ms < self.last_observed_ms {
            return Err(LockLeaseError::ClockRegression {
                last_observed_ms: self.last_observed_ms,
                provided_ms: now_ms,
            });
        }
        let slot =
            self.slots
                .get(project_id)
                .ok_or_else(|| LockLeaseError::ProjectNotRegistered {
                    project_id: project_id.to_string(),
                })?;
        let (exclusive_holder_id, exclusive_state, remaining_ttl_ms, stale_duration_ms) =
            match slot.exclusive.as_ref() {
                Some(record) => (
                    Some(record.holder.instance_id.clone()),
                    record.evaluate_health(now_ms, self.policy.expiry_grace_ms),
                    record.remaining_ttl_ms(now_ms),
                    record.stale_duration_ms(now_ms),
                ),
                None => (None, slot.last_terminal_state, 0, 0),
            };
        let read_only_instances: BTreeSet<String> = slot.snapshots.keys().cloned().collect();
        Ok(ProjectLockDiagnostic {
            project_id: slot.target.project_id.clone(),
            lockfile_path: slot.target.lockfile_path.clone(),
            current_fencing_epoch: slot.fencing_epoch,
            exclusive_holder_id,
            exclusive_state,
            remaining_ttl_ms,
            stale_duration_ms,
            read_only_instances,
            conflict_count: slot.conflict_count,
            takeover_count: slot.takeover_count,
        })
    }

    pub fn export_active_manifest(
        &self,
        project_id: &str,
    ) -> Result<BTreeMap<String, String>, LockLeaseError> {
        let slot =
            self.slots
                .get(project_id)
                .ok_or_else(|| LockLeaseError::ProjectNotRegistered {
                    project_id: project_id.to_string(),
                })?;
        let Some(record) = slot.exclusive.as_ref() else {
            return Err(LockLeaseError::NoActiveExclusiveLease {
                project_id: project_id.to_string(),
            });
        };
        Ok(record.to_manifest(&slot.target.lockfile_path))
    }

    pub fn import_observed_manifest(
        &mut self,
        fields: &BTreeMap<String, String>,
        now_ms: u64,
    ) -> Result<ExclusiveLeaseRecord, LockLeaseError> {
        self.advance_clock(now_ms)?;
        let (record, lockfile_path) = ExclusiveLeaseRecord::from_manifest(fields)?;
        let target = ProjectTarget::new(record.token.project_id.clone(), lockfile_path)?;
        let project_id = target.project_id.clone();
        self.ensure_slot(target);
        if let Some(slot) = self.slots.get_mut(&project_id) {
            if record.token.fencing_epoch > slot.fencing_epoch {
                slot.fencing_epoch = record.token.fencing_epoch;
            }
            slot.exclusive = Some(record.clone());
            slot.last_terminal_state = record.evaluate_health(now_ms, self.policy.expiry_grace_ms);
        }
        if record.token.lease_id >= self.next_lease_id {
            self.next_lease_id = record.token.lease_id.saturating_add(1);
        }
        Ok(record)
    }

    fn acquire_exclusive_inner(
        &mut self,
        project_id: &str,
        requester: InstanceIdentity,
        fallback_to_read_only: bool,
        liveness_hint: Option<ProcessLivenessHint>,
        force_override_reason: Option<String>,
        now_ms: u64,
    ) -> Result<AcquireOutcome, LockLeaseError> {
        let existing_summary = self.slots.get(project_id).and_then(|slot| {
            slot.exclusive.as_ref().map(|record| {
                (
                    record.holder.instance_id.clone(),
                    record.holder.host_name.clone(),
                    record.evaluate_health(now_ms, self.policy.expiry_grace_ms),
                    record.remaining_ttl_ms(now_ms),
                    record.stale_duration_ms(now_ms),
                    slot.fencing_epoch,
                )
            })
        });

        let Some((
            holder_id,
            holder_host,
            health,
            remaining_ttl_ms,
            stale_duration_ms,
            current_epoch,
        )) = existing_summary
        else {
            let record = self.install_exclusive_lease(project_id, requester, now_ms, false);
            self.push_audit(
                now_ms,
                project_id,
                &record.holder.instance_id,
                AuditEventKind::LeaseAcquired,
                record.token.fencing_epoch,
                format!(
                    "实例 {} 获取工程独占读写租约（纪元 {}，过期时间 {} 毫秒）",
                    record.holder.instance_id, record.token.fencing_epoch, record.expires_at_ms
                ),
            );
            return Ok(AcquireOutcome::GrantedExclusive {
                record,
                preempted_previous_holder: None,
            });
        };

        if holder_id == requester.instance_id {
            let token_opt = self
                .slots
                .get(project_id)
                .and_then(|slot| slot.exclusive.as_ref())
                .map(|record| record.token.clone());
            if let Some(token) = token_opt {
                if health != LeaseHealthState::Expired {
                    self.renew_heartbeat(&token, now_ms)?;
                    if let Some(record) = self
                        .slots
                        .get(project_id)
                        .and_then(|slot| slot.exclusive.clone())
                    {
                        return Ok(AcquireOutcome::GrantedExclusive {
                            record,
                            preempted_previous_holder: None,
                        });
                    }
                }
            }
        }

        if let Some(reason) = force_override_reason {
            if self.policy.zombie_takeover_policy != ZombieTakeoverPolicy::AllowForceOverride {
                self.record_conflict(
                    project_id,
                    &requester.instance_id,
                    current_epoch,
                    now_ms,
                    format!(
                        "实例 {} 请求强制抢占但当前策略未开启允许强制覆盖",
                        requester.instance_id
                    ),
                );
                return Err(LockLeaseError::ZombieTakeoverDenied {
                    project_id: project_id.to_string(),
                    reason: "当前租约策略未允许运维强制覆盖抢占".to_string(),
                });
            }
            let record = self.install_exclusive_lease(project_id, requester, now_ms, true);
            self.push_audit(
                now_ms,
                project_id,
                &record.holder.instance_id,
                AuditEventKind::ForceOverrideTakeover,
                record.token.fencing_epoch,
                format!(
                    "实例 {} 执行强制覆盖抢占原持有者 {}（新纪元 {}，原因：{}）",
                    record.holder.instance_id, holder_id, record.token.fencing_epoch, reason
                ),
            );
            return Ok(AcquireOutcome::GrantedExclusive {
                record,
                preempted_previous_holder: Some(holder_id),
            });
        }

        if health == LeaseHealthState::Expired {
            match self.check_zombie_takeover_eligibility(
                &holder_host,
                &requester.host_name,
                liveness_hint,
            ) {
                Ok(()) => {
                    let record = self.install_exclusive_lease(project_id, requester, now_ms, true);
                    self.push_audit(
                        now_ms,
                        project_id,
                        &record.holder.instance_id,
                        AuditEventKind::ZombieTakeover,
                        record.token.fencing_epoch,
                        format!(
                            "实例 {} 抢占失活僵尸锁（原持有者 {}，超时 {} 毫秒，新纪元 {}）",
                            record.holder.instance_id,
                            holder_id,
                            stale_duration_ms,
                            record.token.fencing_epoch
                        ),
                    );
                    return Ok(AcquireOutcome::GrantedExclusive {
                        record,
                        preempted_previous_holder: Some(holder_id),
                    });
                }
                Err(deny_reason) => {
                    self.record_conflict(
                        project_id,
                        &requester.instance_id,
                        current_epoch,
                        now_ms,
                        format!(
                            "实例 {} 抢占僵尸锁被拒绝：{}",
                            requester.instance_id, deny_reason
                        ),
                    );
                    if fallback_to_read_only {
                        let (active_holder, snapshot) = self.attach_read_only_snapshot(
                            project_id,
                            requester,
                            DegradationReason::ZombiePolicyBlocked,
                            now_ms,
                        )?;
                        return Ok(AcquireOutcome::DegradedReadOnly {
                            snapshot,
                            active_holder,
                        });
                    }
                    return Err(LockLeaseError::ZombieTakeoverDenied {
                        project_id: project_id.to_string(),
                        reason: deny_reason,
                    });
                }
            }
        }

        self.record_conflict(
            project_id,
            &requester.instance_id,
            current_epoch,
            now_ms,
            format!(
                "实例 {} 请求独占锁与活跃持有者 {} 冲突（状态：{}，剩余 {} 毫秒）",
                requester.instance_id,
                holder_id,
                health_state_label(health),
                remaining_ttl_ms
            ),
        );

        if fallback_to_read_only {
            let (active_holder, snapshot) = self.attach_read_only_snapshot(
                project_id,
                requester,
                DegradationReason::ActiveWriterConflict,
                now_ms,
            )?;
            return Ok(AcquireOutcome::DegradedReadOnly {
                snapshot,
                active_holder,
            });
        }

        Err(LockLeaseError::ActiveLeaseConflict {
            project_id: project_id.to_string(),
            holder_instance_id: holder_id,
            state: health,
            remaining_ttl_ms,
        })
    }

    fn check_zombie_takeover_eligibility(
        &self,
        holder_host: &str,
        requester_host: &str,
        liveness_hint: Option<ProcessLivenessHint>,
    ) -> Result<(), String> {
        match self.policy.zombie_takeover_policy {
            ZombieTakeoverPolicy::Forbidden => {
                Err("策略禁止自动抢占过期僵尸锁，请切换至只读快照模式".to_string())
            }
            ZombieTakeoverPolicy::AfterGraceExpired | ZombieTakeoverPolicy::AllowForceOverride => {
                Ok(())
            }
            ZombieTakeoverPolicy::AfterGraceAndDeadProcess => match liveness_hint {
                Some(ProcessLivenessHint::NotFound) => Ok(()),
                Some(ProcessLivenessHint::UnknownRemoteHost) if holder_host != requester_host => {
                    Ok(())
                }
                Some(ProcessLivenessHint::Alive) => {
                    Err("检测到原持有进程仍在运行，拒绝执行僵尸锁抢占".to_string())
                }
                Some(ProcessLivenessHint::UnknownRemoteHost) => {
                    Err("同主机实例必须提供明确的进程存活探测结果后方可抢占".to_string())
                }
                None => Err("缺少原持有进程存活探测结果，需显式触发僵尸锁抢占流程".to_string()),
            },
        }
    }

    fn install_exclusive_lease(
        &mut self,
        project_id: &str,
        holder: InstanceIdentity,
        now_ms: u64,
        is_takeover: bool,
    ) -> ExclusiveLeaseRecord {
        let lease_id = self.next_lease_id;
        self.next_lease_id = self.next_lease_id.saturating_add(1);
        let ttl = self.policy.lease_ttl_ms;

        let mut fencing_epoch = 1;
        if let Some(slot) = self.slots.get_mut(project_id) {
            slot.fencing_epoch = slot.fencing_epoch.saturating_add(1);
            fencing_epoch = slot.fencing_epoch;
            if is_takeover {
                slot.takeover_count = slot.takeover_count.saturating_add(1);
                slot.last_terminal_state = LeaseHealthState::Revoked;
            }
            let record = ExclusiveLeaseRecord {
                token: LeaseToken {
                    lease_id,
                    fencing_epoch,
                    project_id: project_id.to_string(),
                    holder_instance_id: holder.instance_id.clone(),
                },
                holder,
                acquired_at_ms: now_ms,
                last_heartbeat_ms: now_ms,
                expires_at_ms: now_ms.saturating_add(ttl),
                renewal_count: 0,
            };
            slot.exclusive = Some(record.clone());
            return record;
        }

        ExclusiveLeaseRecord {
            token: LeaseToken {
                lease_id,
                fencing_epoch,
                project_id: project_id.to_string(),
                holder_instance_id: holder.instance_id.clone(),
            },
            holder,
            acquired_at_ms: now_ms,
            last_heartbeat_ms: now_ms,
            expires_at_ms: now_ms.saturating_add(ttl),
            renewal_count: 0,
        }
    }

    fn attach_read_only_snapshot(
        &mut self,
        project_id: &str,
        instance: InstanceIdentity,
        reason: DegradationReason,
        now_ms: u64,
    ) -> Result<(Option<String>, ReadOnlySnapshotSession), LockLeaseError> {
        if !self.policy.allow_read_only_fallback
            && reason != DegradationReason::ExplicitReadOnlyRequest
            && reason != DegradationReason::WriterDemoted
        {
            return Err(LockLeaseError::ReadOnlyFallbackDisabled {
                project_id: project_id.to_string(),
            });
        }

        let snapshot_id = self.next_snapshot_id;
        let max_snapshots = self.policy.max_read_only_snapshots;

        let (active_holder, snapshot, epoch) = {
            let slot = self.slots.get_mut(project_id).ok_or_else(|| {
                LockLeaseError::ProjectNotRegistered {
                    project_id: project_id.to_string(),
                }
            })?;

            if let Some(existing) = slot.snapshots.get(&instance.instance_id) {
                let active_holder = slot
                    .exclusive
                    .as_ref()
                    .map(|record| record.holder.instance_id.clone());
                return Ok((active_holder, existing.clone()));
            }

            if slot.snapshots.len() >= max_snapshots {
                return Err(LockLeaseError::ReadOnlyCapacityExceeded {
                    project_id: project_id.to_string(),
                    limit: max_snapshots,
                });
            }

            let session = ReadOnlySnapshotSession {
                snapshot_id,
                project_id: project_id.to_string(),
                instance: instance.clone(),
                attached_at_ms: now_ms,
                observed_fencing_epoch: slot.fencing_epoch,
                reason,
                forked_copy_path: None,
            };
            slot.snapshots
                .insert(instance.instance_id.clone(), session.clone());
            let active_holder = slot
                .exclusive
                .as_ref()
                .map(|record| record.holder.instance_id.clone());
            (active_holder, session, slot.fencing_epoch)
        };

        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        self.push_audit(
            now_ms,
            project_id,
            &instance.instance_id,
            AuditEventKind::DegradedToReadOnly,
            epoch,
            format!(
                "实例 {} 进入只读快照模式（快照编号 {}，原因：{}）",
                instance.instance_id,
                snapshot.snapshot_id,
                degradation_reason_label(reason)
            ),
        );
        Ok((active_holder, snapshot))
    }

    fn ensure_slot(&mut self, target: ProjectTarget) {
        let project_id = target.project_id.clone();
        self.slots
            .entry(project_id)
            .or_insert_with(|| ProjectLockSlot {
                target,
                fencing_epoch: 0,
                exclusive: None,
                last_terminal_state: LeaseHealthState::Released,
                snapshots: BTreeMap::new(),
                conflict_count: 0,
                takeover_count: 0,
            });
    }

    fn advance_clock(&mut self, now_ms: u64) -> Result<(), LockLeaseError> {
        if now_ms < self.last_observed_ms {
            return Err(LockLeaseError::ClockRegression {
                last_observed_ms: self.last_observed_ms,
                provided_ms: now_ms,
            });
        }
        self.last_observed_ms = now_ms;
        Ok(())
    }

    fn record_conflict(
        &mut self,
        project_id: &str,
        actor_instance_id: &str,
        fencing_epoch: u64,
        now_ms: u64,
        detail: String,
    ) {
        if let Some(slot) = self.slots.get_mut(project_id) {
            slot.conflict_count = slot.conflict_count.saturating_add(1);
        }
        self.push_audit(
            now_ms,
            project_id,
            actor_instance_id,
            AuditEventKind::ConflictRejected,
            fencing_epoch,
            detail,
        );
    }

    fn push_audit(
        &mut self,
        timestamp_ms: u64,
        project_id: &str,
        actor_instance_id: &str,
        kind: AuditEventKind,
        fencing_epoch: u64,
        detail: String,
    ) {
        let sequence_id = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(ConflictAuditEntry {
            sequence_id,
            timestamp_ms,
            project_id: project_id.to_string(),
            actor_instance_id: actor_instance_id.to_string(),
            kind,
            fencing_epoch,
            detail,
        });
        if self.audit_log.len() > self.policy.max_audit_entries {
            let overflow = self.audit_log.len() - self.policy.max_audit_entries;
            self.audit_log.drain(0..overflow);
        }
    }
}

fn validate_token_against_record(
    project_id: &str,
    token: &LeaseToken,
    record: &ExclusiveLeaseRecord,
    current_epoch: u64,
) -> Result<(), LockLeaseError> {
    if token.fencing_epoch != current_epoch || token.fencing_epoch != record.token.fencing_epoch {
        return Err(LockLeaseError::StaleFencingEpoch {
            project_id: project_id.to_string(),
            expected_epoch: current_epoch,
            provided_epoch: token.fencing_epoch,
        });
    }
    if token.lease_id != record.token.lease_id {
        return Err(LockLeaseError::LeaseIdentityMismatch {
            project_id: project_id.to_string(),
            reason: "租约编号与当前持有记录不一致".to_string(),
        });
    }
    if token.holder_instance_id != record.token.holder_instance_id {
        return Err(LockLeaseError::LeaseIdentityMismatch {
            project_id: project_id.to_string(),
            reason: "租约持有实例标识与当前记录不匹配".to_string(),
        });
    }
    Ok(())
}

fn require_manifest_field(
    fields: &BTreeMap<String, String>,
    key: &str,
) -> Result<String, LockLeaseError> {
    let Some(value) = fields.get(key) else {
        return Err(LockLeaseError::CorruptedManifest {
            reason: format!("缺少必填锁文件字段：{}", key),
        });
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(LockLeaseError::CorruptedManifest {
            reason: format!("锁文件字段值为空：{}", key),
        });
    }
    Ok(trimmed.to_string())
}

fn parse_manifest_u64(fields: &BTreeMap<String, String>, key: &str) -> Result<u64, LockLeaseError> {
    let raw = require_manifest_field(fields, key)?;
    raw.parse::<u64>()
        .map_err(|_| LockLeaseError::CorruptedManifest {
            reason: format!("锁文件字段数值格式无效：{}", key),
        })
}

fn parse_manifest_u32(fields: &BTreeMap<String, String>, key: &str) -> Result<u32, LockLeaseError> {
    let raw = require_manifest_field(fields, key)?;
    raw.parse::<u32>()
        .map_err(|_| LockLeaseError::CorruptedManifest {
            reason: format!("锁文件字段整数格式无效：{}", key),
        })
}

fn health_state_label(state: LeaseHealthState) -> &'static str {
    match state {
        LeaseHealthState::Active => "活跃持有",
        LeaseHealthState::GracePeriod => "宽限期预警",
        LeaseHealthState::Expired => "已过期失活",
        LeaseHealthState::Revoked => "已被抢占吊销",
        LeaseHealthState::Released => "已释放",
    }
}

fn degradation_reason_label(reason: DegradationReason) -> &'static str {
    match reason {
        DegradationReason::ActiveWriterConflict => "存在活跃写入实例冲突",
        DegradationReason::ExplicitReadOnlyRequest => "用户显式请求只读打开",
        DegradationReason::ZombiePolicyBlocked => "僵尸锁抢占策略拦截",
        DegradationReason::WriterDemoted => "原写入实例主动降级",
    }
}

#[cfg(test)]
mod tests;
