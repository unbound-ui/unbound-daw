use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MachineRole {
    Primary,
    Backup,
}

impl MachineRole {
    pub const fn opposite(self) -> Self {
        match self {
            Self::Primary => Self::Backup,
            Self::Backup => Self::Primary,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Primary => "主机",
            Self::Backup => "备机",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeHealth {
    Healthy,
    Degraded,
    TimedOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncState {
    Locked,
    Drifting,
    OutOfSync,
    FailedOver,
    FailbackPending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    EqualPower,
    Linear,
    CosineHalf,
}

impl CrossfadeCurve {
    pub fn evaluate_gains(self, progress: f64) -> (f64, f64) {
        let t = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::EqualPower => {
                let angle = t * std::f64::consts::FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::Linear => (1.0 - t, t),
            Self::CosineHalf => {
                let fade_in = 0.5 * (1.0 - (t * std::f64::consts::PI).cos());
                (1.0 - fade_in, fade_in)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditEventKind {
    HeartbeatRecovered,
    HeartbeatWarning,
    HeartbeatTimeout,
    DriftWithinLimit,
    DriftExceeded,
    FailoverTriggered,
    FailbackRequested,
    FailbackConfirmed,
    FailbackCancelled,
    FailbackBlocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncSpecError {
    InvalidHeartbeatConfig,
    InvalidDriftThreshold,
    InvalidFadeBudget,
    InvalidSampleRate,
    InvalidAuditCapacity,
    NonFiniteMetric,
    ClockRegression,
    PrimaryAlreadyActive,
    BackupNotHealthy,
    DriftTooLargeForFailback,
    FailbackNotRequested,
    ConfirmationTokenMismatch,
    ConfirmationExpired,
    HoldWindowNotElapsed,
}

impl SyncSpecError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidHeartbeatConfig => "心跳配置无效：间隔与超时次数阈值必须有效递增",
            Self::InvalidDriftThreshold => "漂移阈值无效：告警阈值与最大阈值必须为正且顺序合理",
            Self::InvalidFadeBudget => "淡化窗预算无效：时长边界或切换总延迟预算不满足约束",
            Self::InvalidSampleRate => "采样率无效：仅支持正整数采样率",
            Self::InvalidAuditCapacity => "审计日志容量无效：最大记录条数必须大于零",
            Self::NonFiniteMetric => "同步指标无效：检测到非有限浮点数值",
            Self::ClockRegression => "时钟异常：观测时间戳不得早于上一次记录时间",
            Self::PrimaryAlreadyActive => "回切被拒绝：当前已处于主机运行状态",
            Self::BackupNotHealthy => "无法执行切换：备机心跳不健康或已超时",
            Self::DriftTooLargeForFailback => "回切被拦截：主备相位或时间码漂移尚未收敛",
            Self::FailbackNotRequested => "回切确认无效：当前没有待确认的人工回切请求",
            Self::ConfirmationTokenMismatch => "回切确认失败：确认令牌不匹配，已阻止误跳",
            Self::ConfirmationExpired => "回切确认失败：确认窗口已过期，请重新发起申请",
            Self::HoldWindowNotElapsed => "回切被拦截：主机健康稳定保持时间尚未达标",
        }
    }
}

impl fmt::Display for SyncSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl std::error::Error for SyncSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeartbeatConfig {
    pub interval_ms: u64,
    pub warn_miss_count: u32,
    pub timeout_miss_count: u32,
}

impl HeartbeatConfig {
    pub fn validate(&self) -> Result<(), SyncSpecError> {
        if self.interval_ms == 0
            || self.warn_miss_count == 0
            || self.timeout_miss_count <= self.warn_miss_count
        {
            return Err(SyncSpecError::InvalidHeartbeatConfig);
        }
        Ok(())
    }

    pub const fn warn_after_ms(&self) -> u64 {
        self.interval_ms.saturating_mul(self.warn_miss_count as u64)
    }

    pub const fn timeout_after_ms(&self) -> u64 {
        self.interval_ms
            .saturating_mul(self.timeout_miss_count as u64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftThresholds {
    pub warn_phase_deg: f64,
    pub max_phase_deg: f64,
    pub warn_timecode_ms: f64,
    pub max_timecode_ms: f64,
    pub max_sample_offset: u64,
}

impl DriftThresholds {
    pub fn validate(&self) -> Result<(), SyncSpecError> {
        if !self.warn_phase_deg.is_finite()
            || !self.max_phase_deg.is_finite()
            || !self.warn_timecode_ms.is_finite()
            || !self.max_timecode_ms.is_finite()
        {
            return Err(SyncSpecError::NonFiniteMetric);
        }
        if self.warn_phase_deg <= 0.0
            || self.max_phase_deg < self.warn_phase_deg
            || self.max_phase_deg > 180.0
            || self.warn_timecode_ms <= 0.0
            || self.max_timecode_ms < self.warn_timecode_ms
            || self.max_sample_offset == 0
        {
            return Err(SyncSpecError::InvalidDriftThreshold);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeWindowBudget {
    pub sample_rate_hz: u32,
    pub min_fade_ms: f64,
    pub target_fade_ms: f64,
    pub max_fade_ms: f64,
    pub curve: CrossfadeCurve,
    pub max_switch_latency_ms: f64,
}

impl FadeWindowBudget {
    pub fn validate(&self) -> Result<(), SyncSpecError> {
        if self.sample_rate_hz == 0 {
            return Err(SyncSpecError::InvalidSampleRate);
        }
        if !self.min_fade_ms.is_finite()
            || !self.target_fade_ms.is_finite()
            || !self.max_fade_ms.is_finite()
            || !self.max_switch_latency_ms.is_finite()
        {
            return Err(SyncSpecError::NonFiniteMetric);
        }
        if self.min_fade_ms <= 0.0
            || self.target_fade_ms < self.min_fade_ms
            || self.max_fade_ms < self.target_fade_ms
            || self.max_switch_latency_ms < self.min_fade_ms
        {
            return Err(SyncSpecError::InvalidFadeBudget);
        }
        Ok(())
    }

    fn ms_to_samples(&self, duration_ms: f64) -> u64 {
        let samples = duration_ms * f64::from(self.sample_rate_hz) / 1000.0;
        if !samples.is_finite() || samples <= 0.0 {
            0
        } else {
            samples.round() as u64
        }
    }

    pub fn min_samples(&self) -> u64 {
        self.ms_to_samples(self.min_fade_ms)
    }

    pub fn target_samples(&self) -> u64 {
        self.ms_to_samples(self.target_fade_ms)
    }

    pub fn max_samples(&self) -> u64 {
        self.ms_to_samples(self.max_fade_ms)
    }

    pub fn fits_latency_budget(&self, detect_latency_ms: f64) -> bool {
        detect_latency_ms.is_finite()
            && detect_latency_ms >= 0.0
            && detect_latency_ms + self.target_fade_ms <= self.max_switch_latency_ms
    }

    pub fn compute_fade_plan(&self, available_ms: f64) -> Result<FadePlan, SyncSpecError> {
        self.validate()?;
        if !available_ms.is_finite() {
            return Err(SyncSpecError::NonFiniteMetric);
        }
        if available_ms < self.min_fade_ms {
            return Err(SyncSpecError::InvalidFadeBudget);
        }
        let upper = self.max_fade_ms.min(self.max_switch_latency_ms);
        let chosen_ms = available_ms.clamp(self.min_fade_ms, upper);
        let effective_ms = chosen_ms.min(self.target_fade_ms.max(self.min_fade_ms));
        Ok(FadePlan {
            duration_ms: effective_ms,
            duration_samples: self.ms_to_samples(effective_ms),
            curve: self.curve,
            zero_crossing_aligned: true,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadePlan {
    pub duration_ms: f64,
    pub duration_samples: u64,
    pub curve: CrossfadeCurve,
    pub zero_crossing_aligned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FailbackGuardConfig {
    pub confirm_window_ms: u64,
    pub min_healthy_hold_ms: u64,
    pub require_drift_lock: bool,
}

impl FailbackGuardConfig {
    pub fn validate(&self) -> Result<(), SyncSpecError> {
        if self.confirm_window_ms == 0 || self.min_healthy_hold_ms == 0 {
            return Err(SyncSpecError::InvalidHeartbeatConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyncSpecConfig {
    pub heartbeat: HeartbeatConfig,
    pub drift: DriftThresholds,
    pub fade_budget: FadeWindowBudget,
    pub failback: FailbackGuardConfig,
    pub max_audit_entries: usize,
}

impl SyncSpecConfig {
    pub const fn default_commercial() -> Self {
        Self {
            heartbeat: HeartbeatConfig {
                interval_ms: 10,
                warn_miss_count: 2,
                timeout_miss_count: 5,
            },
            drift: DriftThresholds {
                warn_phase_deg: 5.0,
                max_phase_deg: 15.0,
                warn_timecode_ms: 0.5,
                max_timecode_ms: 2.0,
                max_sample_offset: 96,
            },
            fade_budget: FadeWindowBudget {
                sample_rate_hz: 48_000,
                min_fade_ms: 2.0,
                target_fade_ms: 10.0,
                max_fade_ms: 50.0,
                curve: CrossfadeCurve::EqualPower,
                max_switch_latency_ms: 100.0,
            },
            failback: FailbackGuardConfig {
                confirm_window_ms: 5_000,
                min_healthy_hold_ms: 3_000,
                require_drift_lock: true,
            },
            max_audit_entries: 128,
        }
    }

    pub fn validate(&self) -> Result<(), SyncSpecError> {
        self.heartbeat.validate()?;
        self.drift.validate()?;
        self.fade_budget.validate()?;
        self.failback.validate()?;
        if self.max_audit_entries == 0 {
            return Err(SyncSpecError::InvalidAuditCapacity);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftSample {
    pub timestamp_ms: u64,
    pub phase_error_deg: f64,
    pub timecode_error_ms: f64,
    pub sample_offset: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftAssessment {
    pub within_warn: bool,
    pub within_limit: bool,
    pub phase_error_deg: f64,
    pub timecode_error_ms: f64,
    pub sample_offset: u64,
    pub summary_zh: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailbackRequest {
    pub token: u64,
    pub requested_at_ms: u64,
    pub expires_at_ms: u64,
    pub operator_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub active_role: MachineRole,
    pub kind: AuditEventKind,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditLog {
    entries: Vec<AuditEntry>,
    max_entries: usize,
    next_seq: u64,
    dropped_count: u64,
}

impl AuditLog {
    pub fn new(max_entries: usize) -> Result<Self, SyncSpecError> {
        if max_entries == 0 {
            return Err(SyncSpecError::InvalidAuditCapacity);
        }
        Ok(Self {
            entries: Vec::new(),
            max_entries,
            next_seq: 1,
            dropped_count: 0,
        })
    }

    pub fn push(
        &mut self,
        timestamp_ms: u64,
        active_role: MachineRole,
        kind: AuditEventKind,
        detail_zh: impl Into<String>,
    ) {
        if self.entries.len() >= self.max_entries {
            self.entries.remove(0);
            self.dropped_count = self.dropped_count.saturating_add(1);
        }
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.entries.push(AuditEntry {
            seq,
            timestamp_ms,
            active_role,
            kind,
            detail_zh: detail_zh.into(),
        });
    }

    pub fn entries(&self) -> &[AuditEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub const fn dropped_count(&self) -> u64 {
        self.dropped_count
    }

    pub fn last(&self) -> Option<&AuditEntry> {
        self.entries.last()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncStatusSnapshot {
    pub active_role: MachineRole,
    pub primary_health: NodeHealth,
    pub backup_health: NodeHealth,
    pub sync_state: SyncState,
    pub failover_count: u64,
    pub failback_count: u64,
    pub last_drift_ok: bool,
    pub has_pending_failback: bool,
}

#[derive(Debug, Clone)]
pub struct LiveBackupSyncController {
    config: SyncSpecConfig,
    active_role: MachineRole,
    last_clock_ms: u64,
    primary_last_hb_ms: u64,
    backup_last_hb_ms: u64,
    primary_healthy_since_ms: Option<u64>,
    primary_health: NodeHealth,
    backup_health: NodeHealth,
    sync_state: SyncState,
    last_drift_ok: bool,
    pending_failback: Option<FailbackRequest>,
    next_token: u64,
    failover_count: u64,
    failback_count: u64,
    audit_log: AuditLog,
}

impl LiveBackupSyncController {
    pub fn new(config: SyncSpecConfig, start_ms: u64) -> Result<Self, SyncSpecError> {
        config.validate()?;
        let audit_log = AuditLog::new(config.max_audit_entries)?;
        Ok(Self {
            config,
            active_role: MachineRole::Primary,
            last_clock_ms: start_ms,
            primary_last_hb_ms: start_ms,
            backup_last_hb_ms: start_ms,
            primary_healthy_since_ms: Some(start_ms),
            primary_health: NodeHealth::Healthy,
            backup_health: NodeHealth::Healthy,
            sync_state: SyncState::Locked,
            last_drift_ok: true,
            pending_failback: None,
            next_token: 1,
            failover_count: 0,
            failback_count: 0,
            audit_log,
        })
    }

    fn advance_clock(&mut self, now_ms: u64) -> Result<(), SyncSpecError> {
        if now_ms < self.last_clock_ms {
            return Err(SyncSpecError::ClockRegression);
        }
        self.last_clock_ms = now_ms;
        Ok(())
    }

    fn classify_health(&self, last_hb_ms: u64, now_ms: u64) -> NodeHealth {
        let elapsed = now_ms.saturating_sub(last_hb_ms);
        if elapsed >= self.config.heartbeat.timeout_after_ms() {
            NodeHealth::TimedOut
        } else if elapsed >= self.config.heartbeat.warn_after_ms() {
            NodeHealth::Degraded
        } else {
            NodeHealth::Healthy
        }
    }

    pub fn record_heartbeat(
        &mut self,
        role: MachineRole,
        now_ms: u64,
    ) -> Result<NodeHealth, SyncSpecError> {
        self.advance_clock(now_ms)?;
        let prev = match role {
            MachineRole::Primary => {
                self.primary_last_hb_ms = now_ms;
                let old = self.primary_health;
                self.primary_health = NodeHealth::Healthy;
                if old != NodeHealth::Healthy {
                    self.primary_healthy_since_ms = Some(now_ms);
                } else if self.primary_healthy_since_ms.is_none() {
                    self.primary_healthy_since_ms = Some(now_ms);
                }
                old
            }
            MachineRole::Backup => {
                self.backup_last_hb_ms = now_ms;
                let old = self.backup_health;
                self.backup_health = NodeHealth::Healthy;
                old
            }
        };
        if prev != NodeHealth::Healthy {
            let detail = format!("{}心跳已恢复正常", role.label_zh());
            self.audit_log.push(
                now_ms,
                self.active_role,
                AuditEventKind::HeartbeatRecovered,
                detail,
            );
        }
        Ok(NodeHealth::Healthy)
    }

    pub fn evaluate_health(
        &mut self,
        now_ms: u64,
    ) -> Result<(NodeHealth, NodeHealth), SyncSpecError> {
        self.advance_clock(now_ms)?;
        let new_primary = self.classify_health(self.primary_last_hb_ms, now_ms);
        let new_backup = self.classify_health(self.backup_last_hb_ms, now_ms);

        if new_primary != self.primary_health {
            match new_primary {
                NodeHealth::Degraded => {
                    self.primary_healthy_since_ms = None;
                    self.audit_log.push(
                        now_ms,
                        self.active_role,
                        AuditEventKind::HeartbeatWarning,
                        "主机心跳出现抖动告警",
                    );
                }
                NodeHealth::TimedOut => {
                    self.primary_healthy_since_ms = None;
                    self.audit_log.push(
                        now_ms,
                        self.active_role,
                        AuditEventKind::HeartbeatTimeout,
                        "主机心跳超时失联",
                    );
                }
                NodeHealth::Healthy => {
                    self.primary_healthy_since_ms = Some(now_ms);
                }
            }
            self.primary_health = new_primary;
        }

        if new_backup != self.backup_health {
            match new_backup {
                NodeHealth::Degraded => {
                    self.audit_log.push(
                        now_ms,
                        self.active_role,
                        AuditEventKind::HeartbeatWarning,
                        "备机心跳出现抖动告警",
                    );
                }
                NodeHealth::TimedOut => {
                    self.audit_log.push(
                        now_ms,
                        self.active_role,
                        AuditEventKind::HeartbeatTimeout,
                        "备机心跳超时失联",
                    );
                }
                NodeHealth::Healthy => {}
            }
            self.backup_health = new_backup;
        }

        Ok((self.primary_health, self.backup_health))
    }

    pub fn validate_drift(
        &mut self,
        sample: DriftSample,
    ) -> Result<DriftAssessment, SyncSpecError> {
        self.advance_clock(sample.timestamp_ms)?;
        if !sample.phase_error_deg.is_finite() || !sample.timecode_error_ms.is_finite() {
            return Err(SyncSpecError::NonFiniteMetric);
        }
        let abs_phase = sample.phase_error_deg.abs();
        let abs_tc = sample.timecode_error_ms.abs();
        let within_warn = abs_phase <= self.config.drift.warn_phase_deg
            && abs_tc <= self.config.drift.warn_timecode_ms
            && sample.sample_offset <= self.config.drift.max_sample_offset;
        let within_limit = abs_phase <= self.config.drift.max_phase_deg
            && abs_tc <= self.config.drift.max_timecode_ms
            && sample.sample_offset <= self.config.drift.max_sample_offset;

        self.last_drift_ok = within_limit;
        let summary_zh = if within_warn {
            "主备相位与时间码锁定正常"
        } else if within_limit {
            "主备漂移处于告警区间，需持续关注"
        } else {
            "主备漂移超出安全阈值"
        };

        if within_limit {
            if self.active_role == MachineRole::Primary {
                self.sync_state = if within_warn {
                    SyncState::Locked
                } else {
                    SyncState::Drifting
                };
            }
            self.audit_log.push(
                sample.timestamp_ms,
                self.active_role,
                AuditEventKind::DriftWithinLimit,
                summary_zh,
            );
        } else {
            if self.active_role == MachineRole::Primary {
                self.sync_state = SyncState::OutOfSync;
            }
            let detail = format!(
                "相位偏差 {:.2} 度，时间码偏差 {:.3} 毫秒，采样偏移 {}",
                abs_phase, abs_tc, sample.sample_offset
            );
            self.audit_log.push(
                sample.timestamp_ms,
                self.active_role,
                AuditEventKind::DriftExceeded,
                detail,
            );
        }

        Ok(DriftAssessment {
            within_warn,
            within_limit,
            phase_error_deg: abs_phase,
            timecode_error_ms: abs_tc,
            sample_offset: sample.sample_offset,
            summary_zh,
        })
    }

    pub fn evaluate_failover(&mut self, now_ms: u64) -> Result<Option<FadePlan>, SyncSpecError> {
        let (primary_health, backup_health) = self.evaluate_health(now_ms)?;
        if self.active_role != MachineRole::Primary {
            return Ok(None);
        }
        if primary_health != NodeHealth::TimedOut {
            return Ok(None);
        }
        if backup_health != NodeHealth::Healthy {
            return Err(SyncSpecError::BackupNotHealthy);
        }
        let plan = self
            .config
            .fade_budget
            .compute_fade_plan(self.config.fade_budget.target_fade_ms)?;
        self.active_role = MachineRole::Backup;
        self.sync_state = SyncState::FailedOver;
        self.pending_failback = None;
        self.failover_count = self.failover_count.saturating_add(1);
        let detail = format!(
            "检测到主机超时，已无爆音切换至备机，淡化窗 {:.2} 毫秒（{} 采样）",
            plan.duration_ms, plan.duration_samples
        );
        self.audit_log.push(
            now_ms,
            self.active_role,
            AuditEventKind::FailoverTriggered,
            detail,
        );
        Ok(Some(plan))
    }

    pub fn request_failback(
        &mut self,
        now_ms: u64,
        operator_id: &str,
    ) -> Result<FailbackRequest, SyncSpecError> {
        self.evaluate_health(now_ms)?;
        if self.active_role == MachineRole::Primary {
            return Err(SyncSpecError::PrimaryAlreadyActive);
        }
        if self.primary_health != NodeHealth::Healthy {
            self.audit_log.push(
                now_ms,
                self.active_role,
                AuditEventKind::FailbackBlocked,
                "人工回切申请被拦截：主机尚未恢复健康",
            );
            return Err(SyncSpecError::HoldWindowNotElapsed);
        }
        let held_ms = self
            .primary_healthy_since_ms
            .map_or(0, |since| now_ms.saturating_sub(since));
        if held_ms < self.config.failback.min_healthy_hold_ms {
            self.audit_log.push(
                now_ms,
                self.active_role,
                AuditEventKind::FailbackBlocked,
                "人工回切申请被拦截：主机健康稳定时长未达标",
            );
            return Err(SyncSpecError::HoldWindowNotElapsed);
        }
        if self.config.failback.require_drift_lock && !self.last_drift_ok {
            self.audit_log.push(
                now_ms,
                self.active_role,
                AuditEventKind::FailbackBlocked,
                "人工回切申请被拦截：漂移尚未锁定在阈值内",
            );
            return Err(SyncSpecError::DriftTooLargeForFailback);
        }

        let token = self.next_token;
        self.next_token = self.next_token.saturating_add(1);
        let request = FailbackRequest {
            token,
            requested_at_ms: now_ms,
            expires_at_ms: now_ms.saturating_add(self.config.failback.confirm_window_ms),
            operator_id: operator_id.to_owned(),
        };
        self.pending_failback = Some(request.clone());
        self.sync_state = SyncState::FailbackPending;
        let detail = format!("操作员 {} 发起人工回切待确认请求", operator_id);
        self.audit_log.push(
            now_ms,
            self.active_role,
            AuditEventKind::FailbackRequested,
            detail,
        );
        Ok(request)
    }

    pub fn cancel_failback(&mut self, now_ms: u64, operator_id: &str) -> Result<(), SyncSpecError> {
        self.advance_clock(now_ms)?;
        if self.pending_failback.take().is_none() {
            return Err(SyncSpecError::FailbackNotRequested);
        }
        self.sync_state = SyncState::FailedOver;
        let detail = format!("操作员 {} 已取消待确认的人工回切", operator_id);
        self.audit_log.push(
            now_ms,
            self.active_role,
            AuditEventKind::FailbackCancelled,
            detail,
        );
        Ok(())
    }

    pub fn confirm_failback(
        &mut self,
        now_ms: u64,
        token: u64,
        operator_id: &str,
    ) -> Result<FadePlan, SyncSpecError> {
        self.evaluate_health(now_ms)?;
        let Some(req) = self.pending_failback.clone() else {
            return Err(SyncSpecError::FailbackNotRequested);
        };
        if now_ms > req.expires_at_ms {
            self.pending_failback = None;
            self.sync_state = SyncState::FailedOver;
            self.audit_log.push(
                now_ms,
                self.active_role,
                AuditEventKind::FailbackBlocked,
                "人工回切确认超时失效，保持备机运行",
            );
            return Err(SyncSpecError::ConfirmationExpired);
        }
        if req.token != token {
            self.audit_log.push(
                now_ms,
                self.active_role,
                AuditEventKind::FailbackBlocked,
                "人工回切确认令牌不匹配，已阻止误跳",
            );
            return Err(SyncSpecError::ConfirmationTokenMismatch);
        }
        if self.primary_health != NodeHealth::Healthy {
            self.pending_failback = None;
            self.sync_state = SyncState::FailedOver;
            self.audit_log.push(
                now_ms,
                self.active_role,
                AuditEventKind::FailbackBlocked,
                "人工回切执行前主机再次异常，已阻止切换",
            );
            return Err(SyncSpecError::HoldWindowNotElapsed);
        }
        if self.config.failback.require_drift_lock && !self.last_drift_ok {
            self.pending_failback = None;
            self.sync_state = SyncState::FailedOver;
            self.audit_log.push(
                now_ms,
                self.active_role,
                AuditEventKind::FailbackBlocked,
                "人工回切执行前检测到漂移超限，已阻止切换",
            );
            return Err(SyncSpecError::DriftTooLargeForFailback);
        }

        let plan = self
            .config
            .fade_budget
            .compute_fade_plan(self.config.fade_budget.target_fade_ms)?;
        self.pending_failback = None;
        self.active_role = MachineRole::Primary;
        self.sync_state = SyncState::Locked;
        self.failback_count = self.failback_count.saturating_add(1);
        let detail = format!(
            "操作员 {} 确认回切至主机，淡化窗 {:.2} 毫秒（{} 采样）",
            operator_id, plan.duration_ms, plan.duration_samples
        );
        self.audit_log.push(
            now_ms,
            self.active_role,
            AuditEventKind::FailbackConfirmed,
            detail,
        );
        Ok(plan)
    }

    pub const fn snapshot(&self) -> SyncStatusSnapshot {
        SyncStatusSnapshot {
            active_role: self.active_role,
            primary_health: self.primary_health,
            backup_health: self.backup_health,
            sync_state: self.sync_state,
            failover_count: self.failover_count,
            failback_count: self.failback_count,
            last_drift_ok: self.last_drift_ok,
            has_pending_failback: self.pending_failback.is_some(),
        }
    }

    pub const fn audit_log(&self) -> &AuditLog {
        &self.audit_log
    }
}

#[cfg(test)]
mod tests;
