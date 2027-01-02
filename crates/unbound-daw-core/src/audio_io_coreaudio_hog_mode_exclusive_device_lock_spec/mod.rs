use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HogSpecError {
    InvalidPid(u32),
    InvalidDeviceId,
    InvalidSampleRate(u32),
    InvalidBufferFrames(u32),
    InvalidStateTransition {
        from: HogLockState,
        to: HogLockState,
        reason: String,
    },
    PidOwnershipMismatch {
        expected: u32,
        actual: u32,
    },
    AlreadyLockedByExternal {
        owner_pid: u32,
    },
    DeviceNotAttached {
        device_id: String,
    },
    ReacquireQueueFull {
        capacity: usize,
    },
    RetryBudgetExhausted {
        device_id: String,
        attempts: u32,
    },
    SampleRateUnsupported {
        requested: u32,
    },
    StaleLockEpoch {
        current: u64,
        provided: u64,
    },
    EmptyTelemetry,
    InvalidConfig {
        field: String,
        reason: String,
    },
}

impl fmt::Display for HogSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPid(pid) => write!(f, "无效的进程标识：{}（必须大于 0）", pid),
            Self::InvalidDeviceId => write!(f, "音频设备标识不能为空或全为空白字符"),
            Self::InvalidSampleRate(rate) => {
                write!(f, "无效的采样率：{} Hz（必须大于 0）", rate)
            }
            Self::InvalidBufferFrames(frames) => {
                write!(f, "无效的缓冲帧数：{}（必须大于 0）", frames)
            }
            Self::InvalidStateTransition { from, to, reason } => write!(
                f,
                "非法 Hog 锁状态迁移：{} -> {}（原因：{}）",
                from.label(),
                to.label(),
                reason
            ),
            Self::PidOwnershipMismatch { expected, actual } => write!(
                f,
                "Hog 锁归属进程不匹配：预期 PID {}，实际 PID {}",
                expected, actual
            ),
            Self::AlreadyLockedByExternal { owner_pid } => {
                write!(f, "设备已被外部进程 PID {} 独占锁定", owner_pid)
            }
            Self::DeviceNotAttached { device_id } => {
                write!(f, "目标音频设备未连接：{}", device_id)
            }
            Self::ReacquireQueueFull { capacity } => {
                write!(f, "重新接管队列已满，最大容量 {}", capacity)
            }
            Self::RetryBudgetExhausted {
                device_id,
                attempts,
            } => write!(
                f,
                "设备 {} 重新接管重试次数耗尽（已尝试 {} 次）",
                device_id, attempts
            ),
            Self::SampleRateUnsupported { requested } => {
                write!(f, "设备不支持请求的采样率：{} Hz", requested)
            }
            Self::StaleLockEpoch { current, provided } => write!(
                f,
                "锁纪元已过期：当前纪元 {}，传入纪元 {}",
                current, provided
            ),
            Self::EmptyTelemetry => write!(f, "无可用延迟与丢帧遥测样本，无法输出诊断报告"),
            Self::InvalidConfig { field, reason } => {
                write!(f, "配置项 {} 无效：{}", field, reason)
            }
        }
    }
}

impl std::error::Error for HogSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HogLockState {
    Released,
    Acquiring,
    Locked,
    Preempted,
    Releasing,
    Suspended,
    Disconnected,
    FallbackShared,
}

impl HogLockState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Released => "已释放",
            Self::Acquiring => "申请中",
            Self::Locked => "独占已锁定",
            Self::Preempted => "已被抢占",
            Self::Releasing => "释放中",
            Self::Suspended => "休眠挂起",
            Self::Disconnected => "设备已断开",
            Self::FallbackShared => "回退共享模式",
        }
    }

    pub fn is_exclusive(self) -> bool {
        self == Self::Locked
    }

    pub fn can_transition_to(self, target: Self) -> bool {
        if self == target {
            return true;
        }
        match self {
            Self::Released => matches!(
                target,
                Self::Acquiring | Self::FallbackShared | Self::Disconnected | Self::Suspended
            ),
            Self::Acquiring => matches!(
                target,
                Self::Locked
                    | Self::Preempted
                    | Self::FallbackShared
                    | Self::Released
                    | Self::Disconnected
                    | Self::Suspended
            ),
            Self::Locked => matches!(
                target,
                Self::Releasing
                    | Self::Preempted
                    | Self::FallbackShared
                    | Self::Suspended
                    | Self::Disconnected
            ),
            Self::Preempted => matches!(
                target,
                Self::Acquiring
                    | Self::FallbackShared
                    | Self::Released
                    | Self::Suspended
                    | Self::Disconnected
            ),
            Self::Releasing => matches!(target, Self::Released | Self::Disconnected),
            Self::Suspended => matches!(
                target,
                Self::Acquiring | Self::FallbackShared | Self::Released | Self::Disconnected
            ),
            Self::Disconnected => matches!(target, Self::Released | Self::Acquiring),
            Self::FallbackShared => matches!(
                target,
                Self::Acquiring | Self::Released | Self::Suspended | Self::Disconnected
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HogLockLease {
    pub device_id: String,
    pub owner_pid: u32,
    pub lock_epoch: u64,
    pub acquired_at_ms: u64,
    pub locked_sample_rate_hz: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HogLockTransition {
    pub from: HogLockState,
    pub to: HogLockState,
    pub lock_epoch: u64,
    pub timestamp_ms: u64,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct HogLockMachine {
    device_id: String,
    host_pid: u32,
    state: HogLockState,
    lock_epoch: u64,
    active_lease: Option<HogLockLease>,
    external_owner_pid: Option<u32>,
    history: Vec<HogLockTransition>,
    max_history: usize,
}

impl HogLockMachine {
    pub fn new(device_id: impl Into<String>, host_pid: u32) -> Result<Self, HogSpecError> {
        let id = device_id.into();
        if id.trim().is_empty() {
            return Err(HogSpecError::InvalidDeviceId);
        }
        if host_pid == 0 {
            return Err(HogSpecError::InvalidPid(host_pid));
        }
        Ok(Self {
            device_id: id,
            host_pid,
            state: HogLockState::Released,
            lock_epoch: 0,
            active_lease: None,
            external_owner_pid: None,
            history: Vec::new(),
            max_history: 64,
        })
    }

    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    pub fn host_pid(&self) -> u32 {
        self.host_pid
    }

    pub fn state(&self) -> HogLockState {
        self.state
    }

    pub fn lock_epoch(&self) -> u64 {
        self.lock_epoch
    }

    pub fn active_lease(&self) -> Option<&HogLockLease> {
        self.active_lease.as_ref()
    }

    pub fn external_owner_pid(&self) -> Option<u32> {
        self.external_owner_pid
    }

    pub fn history(&self) -> &[HogLockTransition] {
        &self.history
    }

    pub fn begin_acquire(
        &mut self,
        timestamp_ms: u64,
        external_pid: Option<u32>,
    ) -> Result<u64, HogSpecError> {
        if let Some(pid) = external_pid {
            if pid == 0 {
                return Err(HogSpecError::InvalidPid(pid));
            }
            if pid != self.host_pid {
                self.external_owner_pid = Some(pid);
                return Err(HogSpecError::AlreadyLockedByExternal { owner_pid: pid });
            }
        }
        self.transition_to(HogLockState::Acquiring, timestamp_ms, "发起独占 Hog 锁申请")?;
        self.lock_epoch = self.lock_epoch.saturating_add(1);
        Ok(self.lock_epoch)
    }

    pub fn confirm_locked(
        &mut self,
        owner_pid: u32,
        expected_epoch: u64,
        sample_rate_hz: Option<u32>,
        timestamp_ms: u64,
    ) -> Result<HogLockLease, HogSpecError> {
        if owner_pid != self.host_pid {
            return Err(HogSpecError::PidOwnershipMismatch {
                expected: self.host_pid,
                actual: owner_pid,
            });
        }
        if expected_epoch != self.lock_epoch {
            return Err(HogSpecError::StaleLockEpoch {
                current: self.lock_epoch,
                provided: expected_epoch,
            });
        }
        if let Some(rate) = sample_rate_hz
            && rate == 0
        {
            return Err(HogSpecError::InvalidSampleRate(rate));
        }
        self.transition_to(
            HogLockState::Locked,
            timestamp_ms,
            "成功取得 CoreAudio Hog 独占锁",
        )?;
        let lease = HogLockLease {
            device_id: self.device_id.clone(),
            owner_pid,
            lock_epoch: self.lock_epoch,
            acquired_at_ms: timestamp_ms,
            locked_sample_rate_hz: sample_rate_hz,
        };
        self.external_owner_pid = None;
        self.active_lease = Some(lease.clone());
        Ok(lease)
    }

    pub fn begin_release(&mut self, owner_pid: u32, timestamp_ms: u64) -> Result<(), HogSpecError> {
        if owner_pid != self.host_pid {
            return Err(HogSpecError::PidOwnershipMismatch {
                expected: self.host_pid,
                actual: owner_pid,
            });
        }
        self.transition_to(HogLockState::Releasing, timestamp_ms, "开始释放 Hog 独占锁")
    }

    pub fn finish_release(&mut self, timestamp_ms: u64) -> Result<(), HogSpecError> {
        self.transition_to(HogLockState::Released, timestamp_ms, "已释放 Hog 独占锁")?;
        self.active_lease = None;
        self.external_owner_pid = None;
        Ok(())
    }

    pub fn record_preemption(
        &mut self,
        external_pid: u32,
        timestamp_ms: u64,
        reason: impl Into<String>,
    ) -> Result<(), HogSpecError> {
        if external_pid == 0 {
            return Err(HogSpecError::InvalidPid(external_pid));
        }
        let detail = reason.into();
        self.transition_to(HogLockState::Preempted, timestamp_ms, detail)?;
        self.active_lease = None;
        self.external_owner_pid = Some(external_pid);
        Ok(())
    }

    pub fn enter_fallback_shared(
        &mut self,
        timestamp_ms: u64,
        reason: impl Into<String>,
    ) -> Result<(), HogSpecError> {
        let detail = reason.into();
        self.transition_to(HogLockState::FallbackShared, timestamp_ms, detail)?;
        self.active_lease = None;
        Ok(())
    }

    pub fn mark_suspended(&mut self, timestamp_ms: u64) -> Result<(), HogSpecError> {
        self.transition_to(
            HogLockState::Suspended,
            timestamp_ms,
            "系统进入休眠，挂起独占锁",
        )?;
        self.active_lease = None;
        Ok(())
    }

    pub fn mark_disconnected(&mut self, timestamp_ms: u64) -> Result<(), HogSpecError> {
        self.transition_to(
            HogLockState::Disconnected,
            timestamp_ms,
            "音频设备已拔出或断开",
        )?;
        self.active_lease = None;
        self.external_owner_pid = None;
        Ok(())
    }

    pub fn mark_reattached(&mut self, timestamp_ms: u64) -> Result<(), HogSpecError> {
        self.transition_to(
            HogLockState::Released,
            timestamp_ms,
            "设备重新接入，恢复待接管状态",
        )?;
        self.active_lease = None;
        Ok(())
    }

    fn transition_to(
        &mut self,
        target: HogLockState,
        timestamp_ms: u64,
        reason: impl Into<String>,
    ) -> Result<(), HogSpecError> {
        let detail = reason.into();
        if !self.state.can_transition_to(target) {
            return Err(HogSpecError::InvalidStateTransition {
                from: self.state,
                to: target,
                reason: detail,
            });
        }
        let record = HogLockTransition {
            from: self.state,
            to: target,
            lock_epoch: self.lock_epoch,
            timestamp_ms,
            reason: detail,
        };
        self.state = target;
        if self.history.len() >= self.max_history {
            self.history.remove(0);
        }
        self.history.push(record);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioClientKind {
    DawHost,
    SystemAlert,
    MediaPlayer,
    VoiceCall,
    ScreenRecorder,
    VirtualRouter,
    UnknownExternal,
}

impl AudioClientKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::DawHost => "宿主 DAW",
            Self::SystemAlert => "系统提示音",
            Self::MediaPlayer => "媒体播放器",
            Self::VoiceCall => "语音通话",
            Self::ScreenRecorder => "录屏捕获",
            Self::VirtualRouter => "虚拟路由",
            Self::UnknownExternal => "未知外部进程",
        }
    }

    pub fn priority_rank(self) -> u8 {
        match self {
            Self::DawHost => 100,
            Self::VoiceCall => 90,
            Self::ScreenRecorder => 60,
            Self::VirtualRouter => 50,
            Self::MediaPlayer => 40,
            Self::UnknownExternal => 30,
            Self::SystemAlert => 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompetingProcess {
    pub pid: u32,
    pub process_name: String,
    pub kind: AudioClientKind,
    pub requests_exclusive: bool,
    pub requested_sample_rate_hz: Option<u32>,
    pub detected_at_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreemptionSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreemptionPolicy {
    RejectOnConflict,
    AllowSystemAlertBypass,
    AutoReclaimAfterGrace,
    FallbackToShared,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MitigationAction {
    KeepExclusive,
    IgnoreNonBlocking,
    QueueReclaim,
    DeferToShared,
    YieldToVoiceCall,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreemptionConflict {
    pub process: CompetingProcess,
    pub severity: PreemptionSeverity,
    pub action: MitigationAction,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct PreemptionDetector {
    host_pid: u32,
    policy: PreemptionPolicy,
    active_processes: BTreeMap<u32, CompetingProcess>,
    suppressed_alert_pids: BTreeSet<u32>,
}

impl PreemptionDetector {
    pub fn new(host_pid: u32, policy: PreemptionPolicy) -> Result<Self, HogSpecError> {
        if host_pid == 0 {
            return Err(HogSpecError::InvalidPid(host_pid));
        }
        Ok(Self {
            host_pid,
            policy,
            active_processes: BTreeMap::new(),
            suppressed_alert_pids: BTreeSet::new(),
        })
    }

    pub fn policy(&self) -> PreemptionPolicy {
        self.policy
    }

    pub fn set_policy(&mut self, policy: PreemptionPolicy) {
        self.policy = policy;
    }

    pub fn active_count(&self) -> usize {
        self.active_processes.len()
    }

    pub fn suppressed_alert_pids(&self) -> &BTreeSet<u32> {
        &self.suppressed_alert_pids
    }

    pub fn register_process(
        &mut self,
        proc_info: CompetingProcess,
        lock_state: HogLockState,
        locked_sample_rate_hz: Option<u32>,
    ) -> Result<Option<PreemptionConflict>, HogSpecError> {
        if proc_info.pid == 0 {
            return Err(HogSpecError::InvalidPid(proc_info.pid));
        }
        if proc_info.pid == self.host_pid {
            return Ok(None);
        }
        let pid = proc_info.pid;
        self.active_processes.insert(pid, proc_info.clone());

        let rate_mismatch = match (locked_sample_rate_hz, proc_info.requested_sample_rate_hz) {
            (Some(locked), Some(req)) => locked != req,
            _ => false,
        };

        if !lock_state.is_exclusive() && !proc_info.requests_exclusive && !rate_mismatch {
            return Ok(None);
        }

        let (severity, action, message) = match proc_info.kind {
            AudioClientKind::SystemAlert => {
                if self.policy == PreemptionPolicy::AllowSystemAlertBypass {
                    (
                        PreemptionSeverity::Info,
                        MitigationAction::IgnoreNonBlocking,
                        format!(
                            "检测到系统提示音进程 {}（PID {}），策略允许旁路不中断独占会话",
                            proc_info.process_name, pid
                        ),
                    )
                } else {
                    self.suppressed_alert_pids.insert(pid);
                    (
                        PreemptionSeverity::Warning,
                        MitigationAction::KeepExclusive,
                        format!(
                            "检测到系统提示音进程 {}（PID {}）请求输出，已抑制以保护 Hog 独占模式",
                            proc_info.process_name, pid
                        ),
                    )
                }
            }
            AudioClientKind::VoiceCall => {
                let action = match self.policy {
                    PreemptionPolicy::RejectOnConflict => MitigationAction::KeepExclusive,
                    _ => MitigationAction::YieldToVoiceCall,
                };
                (
                    PreemptionSeverity::Critical,
                    action,
                    format!(
                        "检测到高优先级语音通话进程 {}（PID {}）抢占设备",
                        proc_info.process_name, pid
                    ),
                )
            }
            _ => {
                if proc_info.requests_exclusive || rate_mismatch {
                    let action = match self.policy {
                        PreemptionPolicy::RejectOnConflict => MitigationAction::KeepExclusive,
                        PreemptionPolicy::AutoReclaimAfterGrace => MitigationAction::QueueReclaim,
                        PreemptionPolicy::FallbackToShared => MitigationAction::DeferToShared,
                        PreemptionPolicy::AllowSystemAlertBypass => MitigationAction::QueueReclaim,
                    };
                    (
                        PreemptionSeverity::Critical,
                        action,
                        format!(
                            "检测到外部进程 {}（PID {}，类型：{}）发生独占或采样率抢占冲突",
                            proc_info.process_name,
                            pid,
                            proc_info.kind.label()
                        ),
                    )
                } else {
                    (
                        PreemptionSeverity::Warning,
                        MitigationAction::KeepExclusive,
                        format!(
                            "检测到共享音频客户端 {}（PID {}）尝试访问已独占设备",
                            proc_info.process_name, pid
                        ),
                    )
                }
            }
        };

        Ok(Some(PreemptionConflict {
            process: proc_info,
            severity,
            action,
            message,
        }))
    }

    pub fn remove_process(&mut self, pid: u32) -> Option<CompetingProcess> {
        self.suppressed_alert_pids.remove(&pid);
        self.active_processes.remove(&pid)
    }

    pub fn clear(&mut self) {
        self.active_processes.clear();
        self.suppressed_alert_pids.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleRatePolicy {
    StrictLock,
    PreferExactElseNearest,
    FallbackSharedOnMismatch,
    AdaptiveMatchActiveClient,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleRatePlan {
    pub requested_hz: u32,
    pub device_current_hz: u32,
    pub supported_rates_hz: BTreeSet<u32>,
    pub external_client_hz: Option<u32>,
    pub drift_tolerance_ppm: u32,
    pub measured_drift_ppm: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SampleRateDecision {
    LockedExact {
        rate_hz: u32,
        reconfigured: bool,
        reason: String,
    },
    LockedNearest {
        rate_hz: u32,
        requested_hz: u32,
        reason: String,
    },
    FallbackShared {
        shared_rate_hz: u32,
        reason: String,
    },
    Rejected {
        reason: String,
    },
}

#[derive(Debug, Clone)]
pub struct SampleRateNegotiator {
    policy: SampleRatePolicy,
}

impl SampleRateNegotiator {
    pub fn new(policy: SampleRatePolicy) -> Self {
        Self { policy }
    }

    pub fn policy(&self) -> SampleRatePolicy {
        self.policy
    }

    pub fn negotiate(&self, plan: &SampleRatePlan) -> Result<SampleRateDecision, HogSpecError> {
        if plan.requested_hz == 0 {
            return Err(HogSpecError::InvalidSampleRate(plan.requested_hz));
        }
        if plan.device_current_hz == 0 {
            return Err(HogSpecError::InvalidSampleRate(plan.device_current_hz));
        }
        if plan.supported_rates_hz.is_empty() {
            return Err(HogSpecError::SampleRateUnsupported {
                requested: plan.requested_hz,
            });
        }

        if plan.measured_drift_ppm > plan.drift_tolerance_ppm {
            return match self.policy {
                SampleRatePolicy::FallbackSharedOnMismatch => {
                    Ok(SampleRateDecision::FallbackShared {
                        shared_rate_hz: plan.device_current_hz,
                        reason: format!(
                            "时钟漂移 {} ppm 超过容忍阈值 {} ppm，回退共享模式",
                            plan.measured_drift_ppm, plan.drift_tolerance_ppm
                        ),
                    })
                }
                _ => Ok(SampleRateDecision::Rejected {
                    reason: format!(
                        "时钟漂移 {} ppm 超过容忍阈值 {} ppm，拒绝强制锁定采样率",
                        plan.measured_drift_ppm, plan.drift_tolerance_ppm
                    ),
                }),
            };
        }

        let exact_supported = plan.supported_rates_hz.contains(&plan.requested_hz);
        if self.policy == SampleRatePolicy::AdaptiveMatchActiveClient
            && let Some(ext_hz) = plan.external_client_hz
            && ext_hz != plan.requested_hz
            && plan.supported_rates_hz.contains(&ext_hz)
        {
            return Ok(SampleRateDecision::LockedNearest {
                rate_hz: ext_hz,
                requested_hz: plan.requested_hz,
                reason: format!(
                    "自适应对齐外部活跃客户端采样率 {} Hz（原请求 {} Hz）",
                    ext_hz, plan.requested_hz
                ),
            });
        }

        if exact_supported {
            return Ok(SampleRateDecision::LockedExact {
                rate_hz: plan.requested_hz,
                reconfigured: plan.device_current_hz != plan.requested_hz,
                reason: if plan.device_current_hz == plan.requested_hz {
                    format!("设备已运行在目标采样率 {} Hz，直接锁定", plan.requested_hz)
                } else {
                    format!(
                        "强制将设备采样率从 {} Hz 切换并锁定至 {} Hz",
                        plan.device_current_hz, plan.requested_hz
                    )
                },
            });
        }

        match self.policy {
            SampleRatePolicy::StrictLock => Ok(SampleRateDecision::Rejected {
                reason: format!(
                    "严格锁定策略拒绝不支持的目标采样率 {} Hz",
                    plan.requested_hz
                ),
            }),
            SampleRatePolicy::FallbackSharedOnMismatch => Ok(SampleRateDecision::FallbackShared {
                shared_rate_hz: plan.device_current_hz,
                reason: format!(
                    "设备不支持目标采样率 {} Hz，回退共享采样率 {} Hz",
                    plan.requested_hz, plan.device_current_hz
                ),
            }),
            SampleRatePolicy::PreferExactElseNearest
            | SampleRatePolicy::AdaptiveMatchActiveClient => {
                let nearest = nearest_supported_rate(&plan.supported_rates_hz, plan.requested_hz);
                match nearest {
                    Some(rate_hz) => Ok(SampleRateDecision::LockedNearest {
                        rate_hz,
                        requested_hz: plan.requested_hz,
                        reason: format!(
                            "设备不支持 {} Hz，选择最接近的支持采样率 {} Hz",
                            plan.requested_hz, rate_hz
                        ),
                    }),
                    None => Err(HogSpecError::SampleRateUnsupported {
                        requested: plan.requested_hz,
                    }),
                }
            }
        }
    }
}

fn nearest_supported_rate(supported: &BTreeSet<u32>, requested: u32) -> Option<u32> {
    let mut best: Option<(u32, u32)> = None;
    for &candidate in supported {
        let diff = candidate.abs_diff(requested);
        match best {
            None => best = Some((diff, candidate)),
            Some((best_diff, best_rate)) => {
                if diff < best_diff || (diff == best_diff && candidate > best_rate) {
                    best = Some((diff, candidate));
                }
            }
        }
    }
    best.map(|(_, rate)| rate)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LifecycleEventKind {
    DeviceUnplugged,
    DeviceReattached,
    SystemWillSleep,
    SystemDidWake,
    DeviceRouteChanged,
    ExternalProcessExited,
}

impl LifecycleEventKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::DeviceUnplugged => "设备拔出",
            Self::DeviceReattached => "设备重新接入",
            Self::SystemWillSleep => "系统即将休眠",
            Self::SystemDidWake => "系统已唤醒",
            Self::DeviceRouteChanged => "音频路由变更",
            Self::ExternalProcessExited => "外部抢占进程已退出",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifecycleEvent {
    pub kind: LifecycleEventKind,
    pub device_id: String,
    pub timestamp_ms: u64,
    pub event_epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReacquireEntry {
    pub seq_id: u64,
    pub device_id: String,
    pub trigger: LifecycleEventKind,
    pub ready_at_ms: u64,
    pub attempts: u32,
    pub max_attempts: u32,
    pub event_epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReacquireOutcome {
    Enqueued {
        seq_id: u64,
        ready_at_ms: u64,
    },
    ReadyToAcquire(ReacquireEntry),
    Rescheduled {
        seq_id: u64,
        next_ready_at_ms: u64,
        attempts: u32,
    },
    SkippedStale {
        event_epoch: u64,
        latest_epoch: u64,
    },
    Exhausted {
        device_id: String,
        attempts: u32,
    },
}

#[derive(Debug, Clone)]
pub struct ReacquireQueue {
    capacity: usize,
    base_backoff_ms: u64,
    max_backoff_ms: u64,
    max_attempts: u32,
    next_seq_id: u64,
    entries: BTreeMap<u64, ReacquireEntry>,
    device_latest_epoch: BTreeMap<String, u64>,
    attached_devices: BTreeSet<String>,
}

impl ReacquireQueue {
    pub fn new(
        capacity: usize,
        base_backoff_ms: u64,
        max_backoff_ms: u64,
        max_attempts: u32,
    ) -> Result<Self, HogSpecError> {
        if capacity == 0 {
            return Err(HogSpecError::InvalidConfig {
                field: String::from("capacity"),
                reason: String::from("重新接管队列容量必须大于 0"),
            });
        }
        if base_backoff_ms == 0 || max_backoff_ms < base_backoff_ms {
            return Err(HogSpecError::InvalidConfig {
                field: String::from("backoff_ms"),
                reason: String::from("退避时间配置非法，需满足 0 < base <= max"),
            });
        }
        if max_attempts == 0 {
            return Err(HogSpecError::InvalidConfig {
                field: String::from("max_attempts"),
                reason: String::from("最大重试次数必须大于 0"),
            });
        }
        Ok(Self {
            capacity,
            base_backoff_ms,
            max_backoff_ms,
            max_attempts,
            next_seq_id: 1,
            entries: BTreeMap::new(),
            device_latest_epoch: BTreeMap::new(),
            attached_devices: BTreeSet::new(),
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn is_device_attached(&self, device_id: &str) -> bool {
        self.attached_devices.contains(device_id)
    }

    pub fn handle_event(
        &mut self,
        event: LifecycleEvent,
    ) -> Result<Option<ReacquireOutcome>, HogSpecError> {
        if event.device_id.trim().is_empty() {
            return Err(HogSpecError::InvalidDeviceId);
        }
        if let Some(&latest) = self.device_latest_epoch.get(&event.device_id)
            && event.event_epoch < latest
        {
            return Ok(Some(ReacquireOutcome::SkippedStale {
                event_epoch: event.event_epoch,
                latest_epoch: latest,
            }));
        }
        self.device_latest_epoch
            .insert(event.device_id.clone(), event.event_epoch);

        match event.kind {
            LifecycleEventKind::DeviceUnplugged | LifecycleEventKind::SystemWillSleep => {
                self.attached_devices.remove(&event.device_id);
                self.entries
                    .retain(|_, item| item.device_id != event.device_id);
                Ok(None)
            }
            LifecycleEventKind::DeviceReattached
            | LifecycleEventKind::SystemDidWake
            | LifecycleEventKind::DeviceRouteChanged
            | LifecycleEventKind::ExternalProcessExited => {
                self.attached_devices.insert(event.device_id.clone());
                let outcome = self.enqueue_device(
                    event.device_id,
                    event.kind,
                    event.timestamp_ms,
                    event.event_epoch,
                )?;
                Ok(Some(outcome))
            }
        }
    }

    pub fn pop_ready(&mut self, now_ms: u64) -> Option<ReacquireEntry> {
        let mut target_seq: Option<u64> = None;
        for (&seq_id, entry) in &self.entries {
            if entry.ready_at_ms <= now_ms && self.attached_devices.contains(&entry.device_id) {
                target_seq = Some(seq_id);
                break;
            }
        }
        target_seq.and_then(|seq| self.entries.remove(&seq))
    }

    pub fn report_attempt_failed(
        &mut self,
        mut entry: ReacquireEntry,
        now_ms: u64,
    ) -> ReacquireOutcome {
        entry.attempts = entry.attempts.saturating_add(1);
        if entry.attempts >= entry.max_attempts {
            return ReacquireOutcome::Exhausted {
                device_id: entry.device_id,
                attempts: entry.attempts,
            };
        }
        let delay = self.compute_backoff_ms(entry.attempts);
        entry.ready_at_ms = now_ms.saturating_add(delay);
        let seq_id = entry.seq_id;
        let next_ready = entry.ready_at_ms;
        let attempts = entry.attempts;
        self.entries.insert(seq_id, entry);
        ReacquireOutcome::Rescheduled {
            seq_id,
            next_ready_at_ms: next_ready,
            attempts,
        }
    }

    fn enqueue_device(
        &mut self,
        device_id: String,
        trigger: LifecycleEventKind,
        now_ms: u64,
        event_epoch: u64,
    ) -> Result<ReacquireOutcome, HogSpecError> {
        self.entries.retain(|_, item| item.device_id != device_id);
        if self.entries.len() >= self.capacity {
            return Err(HogSpecError::ReacquireQueueFull {
                capacity: self.capacity,
            });
        }
        let seq_id = self.next_seq_id;
        self.next_seq_id = self.next_seq_id.saturating_add(1);
        let ready_at_ms = now_ms.saturating_add(self.base_backoff_ms);
        let entry = ReacquireEntry {
            seq_id,
            device_id,
            trigger,
            ready_at_ms,
            attempts: 0,
            max_attempts: self.max_attempts,
            event_epoch,
        };
        self.entries.insert(seq_id, entry);
        Ok(ReacquireOutcome::Enqueued {
            seq_id,
            ready_at_ms,
        })
    }

    fn compute_backoff_ms(&self, attempt: u32) -> u64 {
        let shift = attempt.min(16);
        let factor = match 1_u64.checked_shl(shift) {
            Some(v) => v,
            None => u64::MAX,
        };
        self.base_backoff_ms
            .saturating_mul(factor)
            .min(self.max_backoff_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetrySample {
    pub timestamp_ms: u64,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub callback_latency_us: u32,
    pub jitter_us: u32,
    pub dropped_frames: u32,
    pub is_exclusive: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatencyBudget {
    pub max_p99_ratio_percent: u32,
    pub max_jitter_us: u32,
    pub max_dropout_events: u32,
}

impl Default for LatencyBudget {
    fn default() -> Self {
        Self {
            max_p99_ratio_percent: 85,
            max_jitter_us: 250,
            max_dropout_events: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HealthGrade {
    Optimal,
    Degraded,
    Critical,
}

impl HealthGrade {
    pub fn label(self) -> &'static str {
        match self {
            Self::Optimal => "健康",
            Self::Degraded => "轻度劣化",
            Self::Critical => "严重告警",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticReport {
    pub sample_count: usize,
    pub buffer_period_us: u32,
    pub min_latency_us: u32,
    pub avg_latency_us: u32,
    pub p95_latency_us: u32,
    pub p99_latency_us: u32,
    pub max_latency_us: u32,
    pub max_jitter_us: u32,
    pub total_dropped_frames: u64,
    pub dropout_event_count: u32,
    pub preemption_count: u32,
    pub fallback_count: u32,
    pub grade: HealthGrade,
    pub summary: String,
    pub recommendations: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DiagnosticCollector {
    budget: LatencyBudget,
    samples: Vec<TelemetrySample>,
    max_samples: usize,
    preemption_count: u32,
    fallback_count: u32,
}

impl DiagnosticCollector {
    pub fn new(budget: LatencyBudget, max_samples: usize) -> Result<Self, HogSpecError> {
        if max_samples == 0 {
            return Err(HogSpecError::InvalidConfig {
                field: String::from("max_samples"),
                reason: String::from("遥测样本上限必须大于 0"),
            });
        }
        Ok(Self {
            budget,
            samples: Vec::new(),
            max_samples,
            preemption_count: 0,
            fallback_count: 0,
        })
    }

    pub fn record_sample(&mut self, sample: TelemetrySample) -> Result<(), HogSpecError> {
        if sample.sample_rate_hz == 0 {
            return Err(HogSpecError::InvalidSampleRate(sample.sample_rate_hz));
        }
        if sample.buffer_frames == 0 {
            return Err(HogSpecError::InvalidBufferFrames(sample.buffer_frames));
        }
        if self.samples.len() >= self.max_samples {
            self.samples.remove(0);
        }
        self.samples.push(sample);
        Ok(())
    }

    pub fn record_preemption(&mut self) {
        self.preemption_count = self.preemption_count.saturating_add(1);
    }

    pub fn record_fallback(&mut self) {
        self.fallback_count = self.fallback_count.saturating_add(1);
    }

    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }

    pub fn build_report(&self) -> Result<DiagnosticReport, HogSpecError> {
        let last = self.samples.last().ok_or(HogSpecError::EmptyTelemetry)?;
        let buffer_period_us = compute_buffer_period_us(last.sample_rate_hz, last.buffer_frames);

        let mut latencies: Vec<u32> = self.samples.iter().map(|s| s.callback_latency_us).collect();
        latencies.sort_unstable();

        let count = latencies.len();
        let min_latency_us = latencies[0];
        let max_latency_us = latencies[count - 1];
        let sum: u64 = latencies.iter().map(|&v| u64::from(v)).sum();
        let avg_latency_us = (sum / count as u64) as u32;
        let p95_latency_us = percentile_sorted(&latencies, 95);
        let p99_latency_us = percentile_sorted(&latencies, 99);

        let mut max_jitter_us = 0_u32;
        let mut total_dropped_frames = 0_u64;
        let mut dropout_event_count = 0_u32;
        for sample in &self.samples {
            if sample.jitter_us > max_jitter_us {
                max_jitter_us = sample.jitter_us;
            }
            if sample.dropped_frames > 0 {
                total_dropped_frames =
                    total_dropped_frames.saturating_add(u64::from(sample.dropped_frames));
                dropout_event_count = dropout_event_count.saturating_add(1);
            }
        }

        let p99_threshold_us = (u64::from(buffer_period_us)
            * u64::from(self.budget.max_p99_ratio_percent)
            / 100) as u32;

        let mut recommendations = Vec::new();
        let mut grade = HealthGrade::Optimal;

        if dropout_event_count > self.budget.max_dropout_events {
            grade = HealthGrade::Critical;
            recommendations.push(String::from(
                "检测到音频丢帧，建议适当增大缓冲帧数或检查后台抢占进程",
            ));
        }
        if p99_latency_us > buffer_period_us {
            grade = HealthGrade::Critical;
            recommendations.push(String::from(
                "P99 回调耗时已超过缓冲周期硬截止时间，存在严重 xrun 风险",
            ));
        } else if p99_latency_us > p99_threshold_us {
            if grade < HealthGrade::Degraded {
                grade = HealthGrade::Degraded;
            }
            recommendations.push(String::from(
                "P99 回调耗时逼近缓冲周期阈值，建议降低单块 DSP 负载或启用更大缓冲",
            ));
        }
        if max_jitter_us > self.budget.max_jitter_us {
            if grade < HealthGrade::Degraded {
                grade = HealthGrade::Degraded;
            }
            recommendations.push(String::from(
                "时钟抖动超过预算阈值，建议检查设备时钟源与 USB/雷电链路稳定性",
            ));
        }
        if self.preemption_count > 0 {
            if grade < HealthGrade::Degraded {
                grade = HealthGrade::Degraded;
            }
            recommendations.push(String::from(
                "会话期间发生外部抢占事件，建议排查高优先级系统或通话客户端",
            ));
        }
        if self.fallback_count > 0 {
            if grade < HealthGrade::Degraded {
                grade = HealthGrade::Degraded;
            }
            recommendations.push(String::from(
                "会话曾回退至共享模式，建议确认目标采样率与硬件原生支持一致",
            ));
        }

        let summary = format!(
            "状态：{}｜样本 {}｜P99 {}μs / 周期 {}μs｜丢帧 {} 帧（{} 次）｜抢占 {} 次｜回退 {} 次",
            grade.label(),
            count,
            p99_latency_us,
            buffer_period_us,
            total_dropped_frames,
            dropout_event_count,
            self.preemption_count,
            self.fallback_count
        );

        Ok(DiagnosticReport {
            sample_count: count,
            buffer_period_us,
            min_latency_us,
            avg_latency_us,
            p95_latency_us,
            p99_latency_us,
            max_latency_us,
            max_jitter_us,
            total_dropped_frames,
            dropout_event_count,
            preemption_count: self.preemption_count,
            fallback_count: self.fallback_count,
            grade,
            summary,
            recommendations,
        })
    }
}

fn compute_buffer_period_us(sample_rate_hz: u32, buffer_frames: u32) -> u32 {
    if sample_rate_hz == 0 {
        return 0;
    }
    ((u64::from(buffer_frames) * 1_000_000) / u64::from(sample_rate_hz)) as u32
}

fn percentile_sorted(sorted: &[u32], pct: usize) -> u32 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = (sorted.len().saturating_sub(1) * pct + 50) / 100;
    sorted[idx.min(sorted.len() - 1)]
}

#[derive(Debug, Clone)]
pub struct CoreAudioHogSpecConfig {
    pub device_id: String,
    pub host_pid: u32,
    pub preemption_policy: PreemptionPolicy,
    pub sample_rate_policy: SampleRatePolicy,
    pub queue_capacity: usize,
    pub base_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub max_attempts: u32,
    pub latency_budget: LatencyBudget,
    pub max_telemetry_samples: usize,
}

#[derive(Debug, Clone)]
pub struct CoreAudioHogController {
    pub lock: HogLockMachine,
    pub detector: PreemptionDetector,
    pub negotiator: SampleRateNegotiator,
    pub reacquire_queue: ReacquireQueue,
    pub diagnostics: DiagnosticCollector,
}

impl CoreAudioHogController {
    pub fn new(config: CoreAudioHogSpecConfig) -> Result<Self, HogSpecError> {
        let lock = HogLockMachine::new(config.device_id, config.host_pid)?;
        let detector = PreemptionDetector::new(config.host_pid, config.preemption_policy)?;
        let negotiator = SampleRateNegotiator::new(config.sample_rate_policy);
        let reacquire_queue = ReacquireQueue::new(
            config.queue_capacity,
            config.base_backoff_ms,
            config.max_backoff_ms,
            config.max_attempts,
        )?;
        let diagnostics =
            DiagnosticCollector::new(config.latency_budget, config.max_telemetry_samples)?;
        Ok(Self {
            lock,
            detector,
            negotiator,
            reacquire_queue,
            diagnostics,
        })
    }

    pub fn acquire_with_rate_plan(
        &mut self,
        plan: &SampleRatePlan,
        external_pid: Option<u32>,
        timestamp_ms: u64,
    ) -> Result<SampleRateDecision, HogSpecError> {
        let decision = self.negotiator.negotiate(plan)?;
        match &decision {
            SampleRateDecision::LockedExact { rate_hz, .. }
            | SampleRateDecision::LockedNearest { rate_hz, .. } => {
                let epoch = self.lock.begin_acquire(timestamp_ms, external_pid)?;
                let _ = self.lock.confirm_locked(
                    self.lock.host_pid(),
                    epoch,
                    Some(*rate_hz),
                    timestamp_ms,
                )?;
            }
            SampleRateDecision::FallbackShared { reason, .. } => {
                self.lock
                    .enter_fallback_shared(timestamp_ms, reason.clone())?;
                self.diagnostics.record_fallback();
            }
            SampleRateDecision::Rejected { .. } => {}
        }
        Ok(decision)
    }

    pub fn handle_external_process(
        &mut self,
        proc_info: CompetingProcess,
        timestamp_ms: u64,
    ) -> Result<Option<PreemptionConflict>, HogSpecError> {
        let locked_rate = self
            .lock
            .active_lease()
            .and_then(|lease| lease.locked_sample_rate_hz);
        let conflict =
            self.detector
                .register_process(proc_info.clone(), self.lock.state(), locked_rate)?;
        if let Some(ref item) = conflict {
            match item.action {
                MitigationAction::YieldToVoiceCall => {
                    self.lock.record_preemption(
                        proc_info.pid,
                        timestamp_ms,
                        item.message.clone(),
                    )?;
                    self.diagnostics.record_preemption();
                }
                MitigationAction::DeferToShared => {
                    self.lock
                        .enter_fallback_shared(timestamp_ms, item.message.clone())?;
                    self.diagnostics.record_preemption();
                    self.diagnostics.record_fallback();
                }
                MitigationAction::QueueReclaim => {
                    self.lock.record_preemption(
                        proc_info.pid,
                        timestamp_ms,
                        item.message.clone(),
                    )?;
                    self.diagnostics.record_preemption();
                    let event = LifecycleEvent {
                        kind: LifecycleEventKind::ExternalProcessExited,
                        device_id: self.lock.device_id().to_string(),
                        timestamp_ms,
                        event_epoch: self.lock.lock_epoch(),
                    };
                    let _ = self.reacquire_queue.handle_event(event)?;
                }
                MitigationAction::KeepExclusive | MitigationAction::IgnoreNonBlocking => {}
            }
        }
        Ok(conflict)
    }

    pub fn handle_lifecycle_event(
        &mut self,
        event: LifecycleEvent,
    ) -> Result<Option<ReacquireOutcome>, HogSpecError> {
        match event.kind {
            LifecycleEventKind::DeviceUnplugged => {
                self.lock.mark_disconnected(event.timestamp_ms)?;
            }
            LifecycleEventKind::SystemWillSleep => {
                self.lock.mark_suspended(event.timestamp_ms)?;
            }
            LifecycleEventKind::DeviceReattached => {
                if self.lock.state() == HogLockState::Disconnected {
                    self.lock.mark_reattached(event.timestamp_ms)?;
                }
            }
            LifecycleEventKind::SystemDidWake
            | LifecycleEventKind::DeviceRouteChanged
            | LifecycleEventKind::ExternalProcessExited => {}
        }
        self.reacquire_queue.handle_event(event)
    }
}

#[cfg(test)]
mod tests;
