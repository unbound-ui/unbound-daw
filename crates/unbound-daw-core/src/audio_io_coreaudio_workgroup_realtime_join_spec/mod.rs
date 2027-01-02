use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_AUX_WORKERS_DEFAULT: usize = 16;
const MIN_IO_FRAMES: u32 = 16;
const MAX_IO_FRAMES: u32 = 4096;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_DEADLINE_SLACK_RATIO_BPS: u32 = 9_500;
const NANOS_PER_SEC: u64 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WorkgroupThreadRole {
    PrimaryIoCallback,
    AuxDspWorker,
    AuxSynthVoiceWorker,
    AuxMeteringBridge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WorkgroupMembershipState {
    Detached,
    Joining,
    Joined,
    RefreshRequired,
    Left,
    Faulted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TokenRefreshReason {
    InitialAttach,
    DeviceRouteChanged,
    SampleRateChanged,
    BufferFramesChanged,
    WorkgroupPortRotated,
    ManualRecovery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SyncBarrierMode {
    LockFreeEpoch,
    DeadlineBoundedSpin,
    WorkgroupIntervalAligned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CoreAudioWorkgroupError {
    InvalidSampleRate { rate_hz: u32 },
    InvalidBufferFrames { frames: u32 },
    InvalidWorkerLimit { limit: usize },
    InvalidDeadlineBudget { compute_ns: u64, period_ns: u64 },
    InvalidTokenEpoch { expected: u64, actual: u64 },
    InvalidWorkgroupPort,
    EmptyWorkerId,
    DuplicateWorkerId,
    WorkerLimitReached { limit: usize },
    WorkerNotFound,
    WorkerAlreadyJoined,
    WorkerNotJoined,
    TokenRefreshRequired,
    StaleTokenSequence,
    BarrierTimeoutExceeded { elapsed_ns: u64, budget_ns: u64 },
    PrimaryCallbackCannotBeRemovedFirst,
    WorkgroupInactive,
    MismatchDeviceEpoch { expected: u64, actual: u64 },
}

impl fmt::Display for CoreAudioWorkgroupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "采样率超出允许范围：{rate_hz} Hz")
            }
            Self::InvalidBufferFrames { frames } => {
                write!(f, "缓冲帧数无效：{frames} 帧")
            }
            Self::InvalidWorkerLimit { limit } => {
                write!(f, "辅助渲染线程上限无效：{limit}")
            }
            Self::InvalidDeadlineBudget {
                compute_ns,
                period_ns,
            } => {
                write!(
                    f,
                    "计算时间预算超出周期上限：{compute_ns} ns / {period_ns} ns"
                )
            }
            Self::InvalidTokenEpoch { expected, actual } => {
                write!(f, "工作组令牌纪元不匹配：期望 {expected}，实际 {actual}")
            }
            Self::InvalidWorkgroupPort => write!(f, "工作组端口标识无效"),
            Self::EmptyWorkerId => write!(f, "工作线程标识不能为空"),
            Self::DuplicateWorkerId => write!(f, "工作线程标识已存在"),
            Self::WorkerLimitReached { limit } => {
                write!(f, "辅助渲染线程数量已达上限：{limit}")
            }
            Self::WorkerNotFound => write!(f, "未找到指定工作线程"),
            Self::WorkerAlreadyJoined => write!(f, "工作线程已加入实时工作组"),
            Self::WorkerNotJoined => write!(f, "工作线程尚未加入实时工作组"),
            Self::TokenRefreshRequired => write!(f, "工作组令牌已失效，须先执行刷新"),
            Self::StaleTokenSequence => write!(f, "检测到过期的工作组令牌序列号"),
            Self::BarrierTimeoutExceeded {
                elapsed_ns,
                budget_ns,
            } => {
                write!(f, "辅助线程同步屏障超时：{elapsed_ns} ns > {budget_ns} ns")
            }
            Self::PrimaryCallbackCannotBeRemovedFirst => {
                write!(f, "仍存在活跃辅助线程，禁止先移除主音频回调线程")
            }
            Self::WorkgroupInactive => write!(f, "当前实时音频工作组未处于激活状态"),
            Self::MismatchDeviceEpoch { expected, actual } => {
                write!(f, "音频设备纪元不一致：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl std::error::Error for CoreAudioWorkgroupError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkgroupConfig {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub max_aux_workers: usize,
    pub barrier_mode: SyncBarrierMode,
    pub deadline_slack_ratio_bps: u32,
    pub max_spin_budget_ns: u64,
}

impl WorkgroupConfig {
    pub fn validate(&self) -> Result<(), CoreAudioWorkgroupError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(CoreAudioWorkgroupError::InvalidSampleRate {
                rate_hz: self.sample_rate_hz,
            });
        }
        if !(MIN_IO_FRAMES..=MAX_IO_FRAMES).contains(&self.buffer_frames) {
            return Err(CoreAudioWorkgroupError::InvalidBufferFrames {
                frames: self.buffer_frames,
            });
        }
        if self.max_aux_workers == 0 || self.max_aux_workers > MAX_AUX_WORKERS_DEFAULT * 4 {
            return Err(CoreAudioWorkgroupError::InvalidWorkerLimit {
                limit: self.max_aux_workers,
            });
        }
        if self.deadline_slack_ratio_bps == 0
            || self.deadline_slack_ratio_bps > MAX_DEADLINE_SLACK_RATIO_BPS
        {
            let period_ns = self.period_ns();
            return Err(CoreAudioWorkgroupError::InvalidDeadlineBudget {
                compute_ns: period_ns,
                period_ns,
            });
        }
        let period_ns = self.period_ns();
        let compute_budget = self.compute_budget_ns();
        if compute_budget == 0 || compute_budget >= period_ns {
            return Err(CoreAudioWorkgroupError::InvalidDeadlineBudget {
                compute_ns: compute_budget,
                period_ns,
            });
        }
        if self.max_spin_budget_ns > compute_budget {
            return Err(CoreAudioWorkgroupError::InvalidDeadlineBudget {
                compute_ns: self.max_spin_budget_ns,
                period_ns: compute_budget,
            });
        }
        Ok(())
    }

    pub fn period_ns(&self) -> u64 {
        let num = u64::from(self.buffer_frames).saturating_mul(NANOS_PER_SEC);
        let den = u64::from(self.sample_rate_hz.max(1));
        num / den
    }

    pub fn compute_budget_ns(&self) -> u64 {
        let period = self.period_ns();
        period.saturating_mul(u64::from(self.deadline_slack_ratio_bps)) / 10_000
    }
}

impl Default for WorkgroupConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            buffer_frames: 128,
            max_aux_workers: 8,
            barrier_mode: SyncBarrierMode::WorkgroupIntervalAligned,
            deadline_slack_ratio_bps: 8_000,
            max_spin_budget_ns: 250_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkgroupJoinToken {
    pub port_id: u64,
    pub device_epoch: u64,
    pub token_epoch: u64,
    pub sequence: u64,
    pub valid: bool,
}

impl WorkgroupJoinToken {
    pub fn matches_active(&self, port_id: u64, device_epoch: u64, token_epoch: u64) -> bool {
        self.valid
            && self.port_id == port_id
            && self.device_epoch == device_epoch
            && self.token_epoch == token_epoch
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkgroupWorkerEntry {
    pub worker_id: String,
    pub role: WorkgroupThreadRole,
    pub state: WorkgroupMembershipState,
    pub active_token: Option<WorkgroupJoinToken>,
    pub joined_cycles: u64,
    pub refresh_count: u64,
    pub missed_deadlines: u64,
    pub last_elapsed_ns: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshEvent {
    pub sequence: u64,
    pub reason: TokenRefreshReason,
    pub old_device_epoch: u64,
    pub new_device_epoch: u64,
    pub old_port_id: u64,
    pub new_port_id: u64,
    pub affected_workers: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkgroupCycleReport {
    pub cycle_index: u64,
    pub period_ns: u64,
    pub budget_ns: u64,
    pub max_worker_elapsed_ns: u64,
    pub synced_workers: usize,
    pub deadline_missed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkgroupSnapshot {
    pub active: bool,
    pub port_id: u64,
    pub device_epoch: u64,
    pub token_epoch: u64,
    pub next_sequence: u64,
    pub cycle_index: u64,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub total_workers: usize,
    pub joined_workers: usize,
    pub refresh_required_workers: usize,
    pub missed_deadline_total: u64,
    pub refresh_history_len: usize,
}

#[derive(Debug, Clone)]
pub struct CoreAudioWorkgroupCoordinator {
    config: WorkgroupConfig,
    active: bool,
    port_id: u64,
    device_epoch: u64,
    token_epoch: u64,
    next_sequence: u64,
    cycle_index: u64,
    missed_deadline_total: u64,
    workers: BTreeMap<String, WorkgroupWorkerEntry>,
    refresh_history: Vec<RefreshEvent>,
    ready_in_cycle: BTreeSet<String>,
}

impl CoreAudioWorkgroupCoordinator {
    pub fn new(config: WorkgroupConfig, port_id: u64) -> Result<Self, CoreAudioWorkgroupError> {
        config.validate()?;
        if port_id == 0 {
            return Err(CoreAudioWorkgroupError::InvalidWorkgroupPort);
        }
        Ok(Self {
            config,
            active: true,
            port_id,
            device_epoch: 1,
            token_epoch: 1,
            next_sequence: 1,
            cycle_index: 0,
            missed_deadline_total: 0,
            workers: BTreeMap::new(),
            refresh_history: Vec::new(),
            ready_in_cycle: BTreeSet::new(),
        })
    }

    pub fn config(&self) -> WorkgroupConfig {
        self.config
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn port_id(&self) -> u64 {
        self.port_id
    }

    pub fn device_epoch(&self) -> u64 {
        self.device_epoch
    }

    pub fn token_epoch(&self) -> u64 {
        self.token_epoch
    }

    pub fn register_worker(
        &mut self,
        worker_id: &str,
        role: WorkgroupThreadRole,
    ) -> Result<(), CoreAudioWorkgroupError> {
        if !self.active {
            return Err(CoreAudioWorkgroupError::WorkgroupInactive);
        }
        let trimmed = worker_id.trim();
        if trimmed.is_empty() {
            return Err(CoreAudioWorkgroupError::EmptyWorkerId);
        }
        if self.workers.contains_key(trimmed) {
            return Err(CoreAudioWorkgroupError::DuplicateWorkerId);
        }
        if role != WorkgroupThreadRole::PrimaryIoCallback {
            let aux_count = self
                .workers
                .values()
                .filter(|entry| entry.role != WorkgroupThreadRole::PrimaryIoCallback)
                .count();
            if aux_count >= self.config.max_aux_workers {
                return Err(CoreAudioWorkgroupError::WorkerLimitReached {
                    limit: self.config.max_aux_workers,
                });
            }
        }
        self.workers.insert(
            trimmed.to_owned(),
            WorkgroupWorkerEntry {
                worker_id: trimmed.to_owned(),
                role,
                state: WorkgroupMembershipState::Detached,
                active_token: None,
                joined_cycles: 0,
                refresh_count: 0,
                missed_deadlines: 0,
                last_elapsed_ns: 0,
            },
        );
        Ok(())
    }

    pub fn join_worker(
        &mut self,
        worker_id: &str,
    ) -> Result<WorkgroupJoinToken, CoreAudioWorkgroupError> {
        if !self.active {
            return Err(CoreAudioWorkgroupError::WorkgroupInactive);
        }
        let trimmed = worker_id.trim();
        let entry = self
            .workers
            .get_mut(trimmed)
            .ok_or(CoreAudioWorkgroupError::WorkerNotFound)?;
        if entry.state == WorkgroupMembershipState::Joined {
            return Err(CoreAudioWorkgroupError::WorkerAlreadyJoined);
        }
        entry.state = WorkgroupMembershipState::Joining;
        let token = WorkgroupJoinToken {
            port_id: self.port_id,
            device_epoch: self.device_epoch,
            token_epoch: self.token_epoch,
            sequence: self.next_sequence,
            valid: true,
        };
        self.next_sequence = self.next_sequence.saturating_add(1);
        entry.active_token = Some(token);
        entry.state = WorkgroupMembershipState::Joined;
        Ok(token)
    }

    pub fn leave_worker(
        &mut self,
        worker_id: &str,
        token: WorkgroupJoinToken,
    ) -> Result<(), CoreAudioWorkgroupError> {
        let trimmed = worker_id.trim();
        let is_primary = self
            .workers
            .get(trimmed)
            .ok_or(CoreAudioWorkgroupError::WorkerNotFound)?
            .role
            == WorkgroupThreadRole::PrimaryIoCallback;
        if is_primary {
            let active_aux = self.workers.values().any(|w| {
                w.role != WorkgroupThreadRole::PrimaryIoCallback
                    && (w.state == WorkgroupMembershipState::Joined
                        || w.state == WorkgroupMembershipState::RefreshRequired)
            });
            if active_aux {
                return Err(CoreAudioWorkgroupError::PrimaryCallbackCannotBeRemovedFirst);
            }
        }
        let entry = self
            .workers
            .get_mut(trimmed)
            .ok_or(CoreAudioWorkgroupError::WorkerNotFound)?;
        let current = entry
            .active_token
            .ok_or(CoreAudioWorkgroupError::WorkerNotJoined)?;
        if current.sequence != token.sequence {
            return Err(CoreAudioWorkgroupError::StaleTokenSequence);
        }
        if current.token_epoch != token.token_epoch {
            return Err(CoreAudioWorkgroupError::InvalidTokenEpoch {
                expected: current.token_epoch,
                actual: token.token_epoch,
            });
        }
        entry.active_token = None;
        entry.state = WorkgroupMembershipState::Left;
        self.ready_in_cycle.remove(trimmed);
        Ok(())
    }

    pub fn trigger_token_refresh(
        &mut self,
        reason: TokenRefreshReason,
        new_port_id: u64,
        new_sample_rate_hz: u32,
        new_buffer_frames: u32,
    ) -> Result<RefreshEvent, CoreAudioWorkgroupError> {
        if !self.active {
            return Err(CoreAudioWorkgroupError::WorkgroupInactive);
        }
        if new_port_id == 0 {
            return Err(CoreAudioWorkgroupError::InvalidWorkgroupPort);
        }
        let mut updated_cfg = self.config;
        updated_cfg.sample_rate_hz = new_sample_rate_hz;
        updated_cfg.buffer_frames = new_buffer_frames;
        updated_cfg.validate()?;

        let old_device_epoch = self.device_epoch;
        let old_port_id = self.port_id;
        self.port_id = new_port_id;
        self.config = updated_cfg;
        self.device_epoch = self.device_epoch.saturating_add(1);
        self.token_epoch = self.token_epoch.saturating_add(1);
        self.ready_in_cycle.clear();

        let mut affected = 0usize;
        for entry in self.workers.values_mut() {
            if entry.state == WorkgroupMembershipState::Joined
                || entry.state == WorkgroupMembershipState::RefreshRequired
            {
                if let Some(tok) = entry.active_token.as_mut() {
                    tok.valid = false;
                }
                entry.state = WorkgroupMembershipState::RefreshRequired;
                affected = affected.saturating_add(1);
            }
        }

        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        let event = RefreshEvent {
            sequence: seq,
            reason,
            old_device_epoch,
            new_device_epoch: self.device_epoch,
            old_port_id,
            new_port_id,
            affected_workers: affected,
        };
        self.refresh_history.push(event.clone());
        Ok(event)
    }

    pub fn refresh_worker_token(
        &mut self,
        worker_id: &str,
        previous_token: WorkgroupJoinToken,
    ) -> Result<WorkgroupJoinToken, CoreAudioWorkgroupError> {
        if !self.active {
            return Err(CoreAudioWorkgroupError::WorkgroupInactive);
        }
        let trimmed = worker_id.trim();
        let entry = self
            .workers
            .get_mut(trimmed)
            .ok_or(CoreAudioWorkgroupError::WorkerNotFound)?;
        if entry.state != WorkgroupMembershipState::RefreshRequired
            && entry.state != WorkgroupMembershipState::Joined
        {
            return Err(CoreAudioWorkgroupError::WorkerNotJoined);
        }
        let stored = entry
            .active_token
            .ok_or(CoreAudioWorkgroupError::WorkerNotJoined)?;
        if stored.sequence != previous_token.sequence {
            return Err(CoreAudioWorkgroupError::StaleTokenSequence);
        }
        let new_token = WorkgroupJoinToken {
            port_id: self.port_id,
            device_epoch: self.device_epoch,
            token_epoch: self.token_epoch,
            sequence: self.next_sequence,
            valid: true,
        };
        self.next_sequence = self.next_sequence.saturating_add(1);
        entry.active_token = Some(new_token);
        entry.state = WorkgroupMembershipState::Joined;
        entry.refresh_count = entry.refresh_count.saturating_add(1);
        Ok(new_token)
    }

    pub fn mark_worker_cycle_ready(
        &mut self,
        worker_id: &str,
        token: WorkgroupJoinToken,
        elapsed_ns: u64,
    ) -> Result<(), CoreAudioWorkgroupError> {
        if !self.active {
            return Err(CoreAudioWorkgroupError::WorkgroupInactive);
        }
        let trimmed = worker_id.trim();
        let budget_ns = self.config.compute_budget_ns();
        let entry = self
            .workers
            .get_mut(trimmed)
            .ok_or(CoreAudioWorkgroupError::WorkerNotFound)?;
        if entry.state == WorkgroupMembershipState::RefreshRequired {
            return Err(CoreAudioWorkgroupError::TokenRefreshRequired);
        }
        if entry.state != WorkgroupMembershipState::Joined {
            return Err(CoreAudioWorkgroupError::WorkerNotJoined);
        }
        if token.device_epoch != self.device_epoch {
            return Err(CoreAudioWorkgroupError::MismatchDeviceEpoch {
                expected: self.device_epoch,
                actual: token.device_epoch,
            });
        }
        if !token.matches_active(self.port_id, self.device_epoch, self.token_epoch) {
            return Err(CoreAudioWorkgroupError::InvalidTokenEpoch {
                expected: self.token_epoch,
                actual: token.token_epoch,
            });
        }
        let stored = entry
            .active_token
            .ok_or(CoreAudioWorkgroupError::WorkerNotJoined)?;
        if stored.sequence != token.sequence {
            return Err(CoreAudioWorkgroupError::StaleTokenSequence);
        }
        entry.last_elapsed_ns = elapsed_ns;
        entry.joined_cycles = entry.joined_cycles.saturating_add(1);
        if elapsed_ns > budget_ns {
            entry.missed_deadlines = entry.missed_deadlines.saturating_add(1);
            self.missed_deadline_total = self.missed_deadline_total.saturating_add(1);
            return Err(CoreAudioWorkgroupError::BarrierTimeoutExceeded {
                elapsed_ns,
                budget_ns,
            });
        }
        self.ready_in_cycle.insert(trimmed.to_owned());
        Ok(())
    }

    pub fn finalize_cycle(&mut self) -> Result<WorkgroupCycleReport, CoreAudioWorkgroupError> {
        if !self.active {
            return Err(CoreAudioWorkgroupError::WorkgroupInactive);
        }
        let refresh_pending = self
            .workers
            .values()
            .any(|w| w.state == WorkgroupMembershipState::RefreshRequired);
        if refresh_pending {
            return Err(CoreAudioWorkgroupError::TokenRefreshRequired);
        }
        let period_ns = self.config.period_ns();
        let budget_ns = self.config.compute_budget_ns();
        let mut max_elapsed = 0u64;
        let mut missed = false;
        let joined_count = self
            .workers
            .values()
            .filter(|w| w.state == WorkgroupMembershipState::Joined)
            .count();
        for w in self.workers.values() {
            if w.state == WorkgroupMembershipState::Joined {
                if w.last_elapsed_ns > max_elapsed {
                    max_elapsed = w.last_elapsed_ns;
                }
                if w.last_elapsed_ns > budget_ns {
                    missed = true;
                }
            }
        }
        if self.ready_in_cycle.len() < joined_count {
            missed = true;
        }
        self.cycle_index = self.cycle_index.saturating_add(1);
        let synced_workers = self.ready_in_cycle.len();
        self.ready_in_cycle.clear();
        Ok(WorkgroupCycleReport {
            cycle_index: self.cycle_index,
            period_ns,
            budget_ns,
            max_worker_elapsed_ns: max_elapsed,
            synced_workers,
            deadline_missed: missed,
        })
    }

    pub fn shutdown(&mut self) {
        for entry in self.workers.values_mut() {
            if let Some(tok) = entry.active_token.as_mut() {
                tok.valid = false;
            }
            entry.active_token = None;
            if entry.state != WorkgroupMembershipState::Detached {
                entry.state = WorkgroupMembershipState::Left;
            }
        }
        self.ready_in_cycle.clear();
        self.active = false;
    }

    pub fn worker_entry(&self, worker_id: &str) -> Option<&WorkgroupWorkerEntry> {
        self.workers.get(worker_id.trim())
    }

    pub fn refresh_history(&self) -> &[RefreshEvent] {
        &self.refresh_history
    }

    pub fn snapshot(&self) -> WorkgroupSnapshot {
        let mut joined = 0usize;
        let mut pending = 0usize;
        for entry in self.workers.values() {
            match entry.state {
                WorkgroupMembershipState::Joined => joined = joined.saturating_add(1),
                WorkgroupMembershipState::RefreshRequired => pending = pending.saturating_add(1),
                _ => {}
            }
        }
        WorkgroupSnapshot {
            active: self.active,
            port_id: self.port_id,
            device_epoch: self.device_epoch,
            token_epoch: self.token_epoch,
            next_sequence: self.next_sequence,
            cycle_index: self.cycle_index,
            sample_rate_hz: self.config.sample_rate_hz,
            buffer_frames: self.config.buffer_frames,
            total_workers: self.workers.len(),
            joined_workers: joined,
            refresh_required_workers: pending,
            missed_deadline_total: self.missed_deadline_total,
            refresh_history_len: self.refresh_history.len(),
        }
    }
}

#[cfg(test)]
mod tests;
