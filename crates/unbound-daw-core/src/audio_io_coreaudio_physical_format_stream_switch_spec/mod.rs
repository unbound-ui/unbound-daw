use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatError {
    InvalidNominalRate(u32),
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    InvalidBytesPerFrame {
        expected: u32,
        actual: u32,
    },
    InvalidRateRange {
        min_hz: u32,
        max_hz: u32,
    },
    InvalidPolicy(String),
    DuplicateStream(u32),
    StreamNotFound(u32),
    DuplicateListener(u32),
    ListenerNotFound(u32),
    ListenerSuspended(u32),
    NoCompatibleFormat {
        stream_id: u32,
        rate_hz: u32,
    },
    HogModeConflict {
        owner_pid: u32,
        requester_pid: u32,
    },
    InvalidPhase {
        action: String,
        current: SwitchPhase,
    },
    SettleTimeout {
        elapsed_ms: u32,
        limit_ms: u32,
    },
    HardwareRateMismatch {
        expected_hz: u32,
        actual_hz: u32,
    },
    AppliedFormatMismatch {
        stream_id: u32,
    },
    ActivePlanMissing,
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNominalRate(rate) => {
                write!(f, "设备标称采样率无效：{rate} Hz")
            }
            Self::InvalidSampleRate(rate) => {
                write!(f, "物理格式采样率无效：{rate} Hz")
            }
            Self::InvalidChannelCount(ch) => {
                write!(f, "声道数无效：{ch}")
            }
            Self::InvalidBytesPerFrame { expected, actual } => {
                write!(f, "每帧字节数不匹配：期望 {expected}，实际 {actual}")
            }
            Self::InvalidRateRange { min_hz, max_hz } => {
                write!(f, "采样率范围无效：{min_hz}..={max_hz} Hz")
            }
            Self::InvalidPolicy(msg) => {
                write!(f, "协商策略无效：{msg}")
            }
            Self::DuplicateStream(id) => {
                write!(f, "音频流已存在：{id}")
            }
            Self::StreamNotFound(id) => {
                write!(f, "未找到音频流：{id}")
            }
            Self::DuplicateListener(id) => {
                write!(f, "属性监听器已存在：{id}")
            }
            Self::ListenerNotFound(id) => {
                write!(f, "未找到属性监听器：{id}")
            }
            Self::ListenerSuspended(id) => {
                write!(f, "属性监听器处于暂停状态，无法投递通知：{id}")
            }
            Self::NoCompatibleFormat { stream_id, rate_hz } => {
                write!(
                    f,
                    "音频流 {stream_id} 不支持目标采样率 {rate_hz} Hz 的物理格式"
                )
            }
            Self::HogModeConflict {
                owner_pid,
                requester_pid,
            } => {
                write!(
                    f,
                    "独占模式已被进程 {owner_pid} 持有，进程 {requester_pid} 无法抢占"
                )
            }
            Self::InvalidPhase { action, current } => {
                write!(f, "当前阶段 {current:?} 不允许执行操作：{action}")
            }
            Self::SettleTimeout {
                elapsed_ms,
                limit_ms,
            } => {
                write!(
                    f,
                    "硬件采样率稳定超时：{elapsed_ms} ms 超过上限 {limit_ms} ms"
                )
            }
            Self::HardwareRateMismatch {
                expected_hz,
                actual_hz,
            } => {
                write!(
                    f,
                    "硬件采样率未按预期生效：期望 {expected_hz} Hz，实际 {actual_hz} Hz"
                )
            }
            Self::AppliedFormatMismatch { stream_id } => {
                write!(f, "音频流 {stream_id} 实际生效的物理格式与协商计划不一致")
            }
            Self::ActivePlanMissing => {
                write!(f, "当前不存在活跃的采样率切换计划")
            }
        }
    }
}

impl Error for FormatError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleFormatKind {
    Int16,
    Int24,
    Int32,
    Float32,
    Float64,
}

impl SampleFormatKind {
    pub fn bit_depth(self) -> u16 {
        match self {
            Self::Int16 => 16,
            Self::Int24 => 24,
            Self::Int32 | Self::Float32 => 32,
            Self::Float64 => 64,
        }
    }

    pub fn bytes_per_sample(self) -> u32 {
        match self {
            Self::Int16 => 2,
            Self::Int24 => 3,
            Self::Int32 | Self::Float32 => 4,
            Self::Float64 => 8,
        }
    }

    pub fn is_float(self) -> bool {
        matches!(self, Self::Float32 | Self::Float64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StreamDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhysicalFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub format_kind: SampleFormatKind,
    pub interleaved: bool,
    pub bytes_per_frame: u32,
    pub mixable: bool,
}

impl PhysicalFormat {
    pub fn new(
        sample_rate_hz: u32,
        channels: u16,
        format_kind: SampleFormatKind,
        interleaved: bool,
        mixable: bool,
    ) -> Result<Self, FormatError> {
        if !is_valid_sample_rate(sample_rate_hz) {
            return Err(FormatError::InvalidSampleRate(sample_rate_hz));
        }
        if channels == 0 {
            return Err(FormatError::InvalidChannelCount(channels));
        }
        let bytes_per_frame = if interleaved {
            u32::from(channels) * format_kind.bytes_per_sample()
        } else {
            format_kind.bytes_per_sample()
        };
        Ok(Self {
            sample_rate_hz,
            channels,
            format_kind,
            interleaved,
            bytes_per_frame,
            mixable,
        })
    }

    pub fn validate(&self) -> Result<(), FormatError> {
        if !is_valid_sample_rate(self.sample_rate_hz) {
            return Err(FormatError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.channels == 0 {
            return Err(FormatError::InvalidChannelCount(self.channels));
        }
        let expected = if self.interleaved {
            u32::from(self.channels) * self.format_kind.bytes_per_sample()
        } else {
            self.format_kind.bytes_per_sample()
        };
        if self.bytes_per_frame != expected {
            return Err(FormatError::InvalidBytesPerFrame {
                expected,
                actual: self.bytes_per_frame,
            });
        }
        Ok(())
    }

    pub fn is_exclusive_candidate(&self) -> bool {
        !self.mixable
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateRange {
    pub min_hz: u32,
    pub max_hz: u32,
}

impl RateRange {
    pub fn new(min_hz: u32, max_hz: u32) -> Result<Self, FormatError> {
        if !is_valid_sample_rate(min_hz) || !is_valid_sample_rate(max_hz) || min_hz > max_hz {
            return Err(FormatError::InvalidRateRange { min_hz, max_hz });
        }
        Ok(Self { min_hz, max_hz })
    }

    pub fn contains(self, rate_hz: u32) -> bool {
        rate_hz >= self.min_hz && rate_hz <= self.max_hz
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamDescriptor {
    pub stream_id: u32,
    pub direction: StreamDirection,
    pub starting_channel: u32,
    pub current_format: PhysicalFormat,
    pub available_formats: Vec<PhysicalFormat>,
    pub available_ranges: Vec<RateRange>,
    pub exclusive_owner_pid: Option<u32>,
}

impl StreamDescriptor {
    pub fn validate(&self) -> Result<(), FormatError> {
        self.current_format.validate()?;
        for fmt_item in &self.available_formats {
            fmt_item.validate()?;
        }
        for range in &self.available_ranges {
            if !is_valid_sample_rate(range.min_hz)
                || !is_valid_sample_rate(range.max_hz)
                || range.min_hz > range.max_hz
            {
                return Err(FormatError::InvalidRateRange {
                    min_hz: range.min_hz,
                    max_hz: range.max_hz,
                });
            }
        }
        Ok(())
    }

    pub fn supports_range_rate(&self, rate_hz: u32) -> bool {
        if self.available_ranges.is_empty() {
            return true;
        }
        self.available_ranges.iter().any(|r| r.contains(rate_hz))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiationPolicy {
    pub prefer_non_mixable_exclusive: bool,
    pub prefer_highest_bit_depth: bool,
    pub allow_rate_fallback: bool,
    pub fallback_rates_hz: Vec<u32>,
    pub settle_timeout_ms: u32,
    pub max_retries: u32,
    pub restore_listeners_on_abort: bool,
    pub require_virtual_format_sync: bool,
}

impl Default for NegotiationPolicy {
    fn default() -> Self {
        Self {
            prefer_non_mixable_exclusive: true,
            prefer_highest_bit_depth: true,
            allow_rate_fallback: false,
            fallback_rates_hz: vec![48_000, 44_100],
            settle_timeout_ms: 500,
            max_retries: 2,
            restore_listeners_on_abort: true,
            require_virtual_format_sync: true,
        }
    }
}

impl NegotiationPolicy {
    pub fn validate(&self) -> Result<(), FormatError> {
        if self.settle_timeout_ms == 0 {
            return Err(FormatError::InvalidPolicy(
                "硬件稳定超时时间必须大于 0 毫秒".to_owned(),
            ));
        }
        for &rate in &self.fallback_rates_hz {
            if !is_valid_sample_rate(rate) {
                return Err(FormatError::InvalidSampleRate(rate));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ListenerScope {
    NominalSampleRate,
    PhysicalFormat,
    VirtualFormat,
    AvailablePhysicalFormats,
    HogModeOwner,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyListener {
    pub listener_id: u32,
    pub stream_id: Option<u32>,
    pub scope: ListenerScope,
    pub active: bool,
    pub paused_epoch: Option<u64>,
    pub notification_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchPhase {
    Idle,
    Planned,
    ListenersSuspended,
    HogModeAcquired,
    ApplyingPhysicalFormat,
    AwaitingHardwareSettle,
    ListenersRestored,
    Committed,
    RolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchAction {
    pub epoch: u64,
    pub phase: SwitchPhase,
    pub stream_id: Option<u32>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchPlan {
    pub plan_epoch: u64,
    pub requested_rate_hz: u32,
    pub resolved_rate_hz: u32,
    pub stream_targets: BTreeMap<u32, PhysicalFormat>,
    pub suspended_listener_ids: BTreeSet<u32>,
    pub requires_hog_mode: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchSummary {
    pub plan_epoch: u64,
    pub phase: SwitchPhase,
    pub requested_rate_hz: u32,
    pub applied_rate_hz: u32,
    pub updated_streams: usize,
    pub active_listeners: usize,
    pub restored_listeners: usize,
    pub retries_used: u32,
    pub action_count: usize,
}

#[derive(Debug, Clone)]
pub struct CoreAudioSwitchCoordinator {
    host_pid: u32,
    policy: NegotiationPolicy,
    device_nominal_rate_hz: u32,
    hog_owner_pid: Option<u32>,
    streams: BTreeMap<u32, StreamDescriptor>,
    previous_formats: BTreeMap<u32, PhysicalFormat>,
    previous_nominal_rate_hz: u32,
    applied_streams: BTreeSet<u32>,
    listeners: BTreeMap<u32, PropertyListener>,
    restored_listener_ids: BTreeSet<u32>,
    active_plan: Option<SwitchPlan>,
    phase: SwitchPhase,
    current_epoch: u64,
    retries_used: u32,
    audit_log: Vec<SwitchAction>,
}

impl CoreAudioSwitchCoordinator {
    pub fn new(
        host_pid: u32,
        initial_nominal_rate_hz: u32,
        policy: NegotiationPolicy,
    ) -> Result<Self, FormatError> {
        if host_pid == 0 {
            return Err(FormatError::InvalidPolicy(
                "宿主进程编号必须大于 0".to_owned(),
            ));
        }
        if !is_valid_sample_rate(initial_nominal_rate_hz) {
            return Err(FormatError::InvalidNominalRate(initial_nominal_rate_hz));
        }
        policy.validate()?;
        Ok(Self {
            host_pid,
            policy,
            device_nominal_rate_hz: initial_nominal_rate_hz,
            hog_owner_pid: None,
            streams: BTreeMap::new(),
            previous_formats: BTreeMap::new(),
            previous_nominal_rate_hz: initial_nominal_rate_hz,
            applied_streams: BTreeSet::new(),
            listeners: BTreeMap::new(),
            restored_listener_ids: BTreeSet::new(),
            active_plan: None,
            phase: SwitchPhase::Idle,
            current_epoch: 0,
            retries_used: 0,
            audit_log: Vec::new(),
        })
    }

    pub fn register_stream(&mut self, stream: StreamDescriptor) -> Result<(), FormatError> {
        stream.validate()?;
        if self.streams.contains_key(&stream.stream_id) {
            return Err(FormatError::DuplicateStream(stream.stream_id));
        }
        if let Some(owner) = stream.exclusive_owner_pid
            && owner != self.host_pid
        {
            return Err(FormatError::HogModeConflict {
                owner_pid: owner,
                requester_pid: self.host_pid,
            });
        }
        self.streams.insert(stream.stream_id, stream);
        Ok(())
    }

    pub fn register_listener(
        &mut self,
        listener_id: u32,
        stream_id: Option<u32>,
        scope: ListenerScope,
    ) -> Result<(), FormatError> {
        if self.listeners.contains_key(&listener_id) {
            return Err(FormatError::DuplicateListener(listener_id));
        }
        if let Some(sid) = stream_id
            && !self.streams.contains_key(&sid)
        {
            return Err(FormatError::StreamNotFound(sid));
        }
        self.listeners.insert(
            listener_id,
            PropertyListener {
                listener_id,
                stream_id,
                scope,
                active: true,
                paused_epoch: None,
                notification_count: 0,
            },
        );
        Ok(())
    }

    pub fn set_external_hog_owner(&mut self, owner_pid: Option<u32>) {
        self.hog_owner_pid = owner_pid;
    }

    pub fn phase(&self) -> SwitchPhase {
        self.phase
    }

    pub fn device_nominal_rate_hz(&self) -> u32 {
        self.device_nominal_rate_hz
    }

    pub fn hog_owner_pid(&self) -> Option<u32> {
        self.hog_owner_pid
    }

    pub fn stream(&self, stream_id: u32) -> Option<&StreamDescriptor> {
        self.streams.get(&stream_id)
    }

    pub fn listener(&self, listener_id: u32) -> Option<&PropertyListener> {
        self.listeners.get(&listener_id)
    }

    pub fn audit_log(&self) -> &[SwitchAction] {
        &self.audit_log
    }

    pub fn negotiate_plan(&self, requested_rate_hz: u32) -> Result<SwitchPlan, FormatError> {
        if !is_valid_sample_rate(requested_rate_hz) {
            return Err(FormatError::InvalidSampleRate(requested_rate_hz));
        }
        let mut candidate_rates = vec![requested_rate_hz];
        if self.policy.allow_rate_fallback {
            for &rate in &self.policy.fallback_rates_hz {
                if rate != requested_rate_hz && !candidate_rates.contains(&rate) {
                    candidate_rates.push(rate);
                }
            }
        }
        for candidate_rate in candidate_rates {
            if let Some(targets) = self.try_resolve_all_streams(candidate_rate) {
                let requires_hog_mode = targets.values().any(|fmt_item| !fmt_item.mixable);
                return Ok(SwitchPlan {
                    plan_epoch: self.current_epoch + 1,
                    requested_rate_hz,
                    resolved_rate_hz: candidate_rate,
                    stream_targets: targets,
                    suspended_listener_ids: BTreeSet::new(),
                    requires_hog_mode,
                });
            }
        }
        if let Some((&stream_id, _)) = self
            .streams
            .iter()
            .find(|(_, desc)| select_best_format(desc, requested_rate_hz, &self.policy).is_none())
        {
            return Err(FormatError::NoCompatibleFormat {
                stream_id,
                rate_hz: requested_rate_hz,
            });
        }
        Err(FormatError::InvalidPolicy(
            "当前无可用音频流参与采样率协商".to_owned(),
        ))
    }

    pub fn begin_switch(&mut self, requested_rate_hz: u32) -> Result<SwitchPlan, FormatError> {
        if !matches!(
            self.phase,
            SwitchPhase::Idle | SwitchPhase::Committed | SwitchPhase::RolledBack
        ) {
            return Err(FormatError::InvalidPhase {
                action: "启动切换协商".to_owned(),
                current: self.phase,
            });
        }
        let plan = self.negotiate_plan(requested_rate_hz)?;
        self.current_epoch = plan.plan_epoch;
        self.previous_nominal_rate_hz = self.device_nominal_rate_hz;
        self.previous_formats.clear();
        for (&sid, desc) in &self.streams {
            self.previous_formats
                .insert(sid, desc.current_format.clone());
        }
        self.applied_streams.clear();
        self.restored_listener_ids.clear();
        self.retries_used = 0;
        self.active_plan = Some(plan.clone());
        self.phase = SwitchPhase::Planned;
        self.record_action(
            None,
            format!(
                "已生成物理格式切换计划：请求 {} Hz，协商 {} Hz",
                plan.requested_rate_hz, plan.resolved_rate_hz
            ),
        );
        Ok(plan)
    }

    pub fn suspend_listeners(&mut self) -> Result<Vec<u32>, FormatError> {
        if self.phase != SwitchPhase::Planned {
            return Err(FormatError::InvalidPhase {
                action: "暂停活跃监听器".to_owned(),
                current: self.phase,
            });
        }
        let epoch = self.current_epoch;
        let mut paused = Vec::new();
        for (&lid, listener) in &mut self.listeners {
            if listener.active {
                listener.active = false;
                listener.paused_epoch = Some(epoch);
                paused.push(lid);
            }
        }
        if let Some(plan) = &mut self.active_plan {
            plan.suspended_listener_ids = paused.iter().copied().collect();
        }
        self.phase = SwitchPhase::ListenersSuspended;
        self.record_action(None, format!("已暂停 {} 个活跃属性监听器", paused.len()));
        Ok(paused)
    }

    pub fn acquire_hog_mode(&mut self) -> Result<(), FormatError> {
        if self.phase != SwitchPhase::ListenersSuspended {
            return Err(FormatError::InvalidPhase {
                action: "获取独占模式".to_owned(),
                current: self.phase,
            });
        }
        if let Some(owner) = self.hog_owner_pid
            && owner != self.host_pid
        {
            return Err(FormatError::HogModeConflict {
                owner_pid: owner,
                requester_pid: self.host_pid,
            });
        }
        self.hog_owner_pid = Some(self.host_pid);
        for desc in self.streams.values_mut() {
            desc.exclusive_owner_pid = Some(self.host_pid);
        }
        self.phase = SwitchPhase::HogModeAcquired;
        self.record_action(None, format!("已由进程 {} 获取设备独占模式", self.host_pid));
        Ok(())
    }

    pub fn apply_physical_format(
        &mut self,
        stream_id: u32,
        applied_format: PhysicalFormat,
    ) -> Result<(), FormatError> {
        if !matches!(
            self.phase,
            SwitchPhase::HogModeAcquired | SwitchPhase::ApplyingPhysicalFormat
        ) {
            return Err(FormatError::InvalidPhase {
                action: "应用物理格式".to_owned(),
                current: self.phase,
            });
        }
        applied_format.validate()?;
        let target = self
            .active_plan
            .as_ref()
            .ok_or(FormatError::ActivePlanMissing)?
            .stream_targets
            .get(&stream_id)
            .ok_or(FormatError::StreamNotFound(stream_id))?
            .clone();
        if target != applied_format {
            return Err(FormatError::AppliedFormatMismatch { stream_id });
        }
        let desc = self
            .streams
            .get_mut(&stream_id)
            .ok_or(FormatError::StreamNotFound(stream_id))?;
        desc.current_format = applied_format;
        self.applied_streams.insert(stream_id);
        let total = self
            .active_plan
            .as_ref()
            .map_or(0, |p| p.stream_targets.len());
        if self.applied_streams.len() == total {
            self.phase = SwitchPhase::AwaitingHardwareSettle;
        } else {
            self.phase = SwitchPhase::ApplyingPhysicalFormat;
        }
        self.record_action(
            Some(stream_id),
            format!(
                "已应用音频流 {stream_id} 物理格式：{} Hz / {} bit",
                target.sample_rate_hz,
                target.format_kind.bit_depth()
            ),
        );
        Ok(())
    }

    pub fn confirm_hardware_settle(
        &mut self,
        elapsed_ms: u32,
        hardware_rate_hz: u32,
    ) -> Result<bool, FormatError> {
        if self.phase != SwitchPhase::AwaitingHardwareSettle {
            return Err(FormatError::InvalidPhase {
                action: "确认硬件采样率稳定".to_owned(),
                current: self.phase,
            });
        }
        let expected_rate = self
            .active_plan
            .as_ref()
            .ok_or(FormatError::ActivePlanMissing)?
            .resolved_rate_hz;
        if elapsed_ms > self.policy.settle_timeout_ms {
            if self.retries_used < self.policy.max_retries {
                self.retries_used += 1;
                self.record_action(
                    None,
                    format!(
                        "硬件稳定超时（{elapsed_ms} ms），执行第 {} 次重试等待",
                        self.retries_used
                    ),
                );
                return Ok(false);
            }
            return Err(FormatError::SettleTimeout {
                elapsed_ms,
                limit_ms: self.policy.settle_timeout_ms,
            });
        }
        if hardware_rate_hz != expected_rate {
            if self.retries_used < self.policy.max_retries {
                self.retries_used += 1;
                self.record_action(
                    None,
                    format!(
                        "硬件采样率暂为 {hardware_rate_hz} Hz，期望 {expected_rate} Hz，执行第 {} 次重试确认",
                        self.retries_used
                    ),
                );
                return Ok(false);
            }
            return Err(FormatError::HardwareRateMismatch {
                expected_hz: expected_rate,
                actual_hz: hardware_rate_hz,
            });
        }
        self.device_nominal_rate_hz = hardware_rate_hz;
        self.record_action(
            None,
            format!("硬件采样率已稳定在 {hardware_rate_hz} Hz（耗时 {elapsed_ms} ms）"),
        );
        Ok(true)
    }

    pub fn restore_active_listeners(&mut self) -> Result<usize, FormatError> {
        if self.phase != SwitchPhase::AwaitingHardwareSettle {
            return Err(FormatError::InvalidPhase {
                action: "恢复活跃监听器".to_owned(),
                current: self.phase,
            });
        }
        let suspended = self
            .active_plan
            .as_ref()
            .ok_or(FormatError::ActivePlanMissing)?
            .suspended_listener_ids
            .clone();
        let mut restored = 0usize;
        for lid in suspended {
            if let Some(listener) = self.listeners.get_mut(&lid) {
                listener.active = true;
                listener.paused_epoch = None;
                self.restored_listener_ids.insert(lid);
                restored += 1;
            }
        }
        self.phase = SwitchPhase::ListenersRestored;
        self.record_action(None, format!("已恢复 {restored} 个活跃属性监听器"));
        Ok(restored)
    }

    pub fn commit(&mut self) -> Result<SwitchSummary, FormatError> {
        if self.phase != SwitchPhase::ListenersRestored {
            return Err(FormatError::InvalidPhase {
                action: "提交切换事务".to_owned(),
                current: self.phase,
            });
        }
        self.phase = SwitchPhase::Committed;
        self.record_action(
            None,
            format!(
                "采样率物理格式切换已提交：{} Hz",
                self.device_nominal_rate_hz
            ),
        );
        Ok(self.summary())
    }

    pub fn rollback(&mut self, reason: &str) -> Result<SwitchSummary, FormatError> {
        if matches!(
            self.phase,
            SwitchPhase::Idle | SwitchPhase::Committed | SwitchPhase::RolledBack
        ) {
            return Err(FormatError::InvalidPhase {
                action: "回滚切换事务".to_owned(),
                current: self.phase,
            });
        }
        for (&sid, prev_fmt) in &self.previous_formats {
            if let Some(desc) = self.streams.get_mut(&sid) {
                desc.current_format = prev_fmt.clone();
                desc.exclusive_owner_pid = None;
            }
        }
        self.device_nominal_rate_hz = self.previous_nominal_rate_hz;
        if self.hog_owner_pid == Some(self.host_pid) {
            self.hog_owner_pid = None;
        }
        if self.policy.restore_listeners_on_abort
            && let Some(plan) = &self.active_plan
        {
            for &lid in &plan.suspended_listener_ids {
                if let Some(listener) = self.listeners.get_mut(&lid) {
                    listener.active = true;
                    listener.paused_epoch = None;
                    self.restored_listener_ids.insert(lid);
                }
            }
        }
        self.phase = SwitchPhase::RolledBack;
        self.record_action(None, format!("切换事务已回滚：{reason}"));
        Ok(self.summary())
    }

    pub fn deliver_property_notification(&mut self, listener_id: u32) -> Result<(), FormatError> {
        let listener = self
            .listeners
            .get_mut(&listener_id)
            .ok_or(FormatError::ListenerNotFound(listener_id))?;
        if !listener.active {
            return Err(FormatError::ListenerSuspended(listener_id));
        }
        listener.notification_count += 1;
        Ok(())
    }

    pub fn summary(&self) -> SwitchSummary {
        let requested_rate_hz = self
            .active_plan
            .as_ref()
            .map_or(self.device_nominal_rate_hz, |p| p.requested_rate_hz);
        let active_listeners = self.listeners.values().filter(|l| l.active).count();
        SwitchSummary {
            plan_epoch: self.current_epoch,
            phase: self.phase,
            requested_rate_hz,
            applied_rate_hz: self.device_nominal_rate_hz,
            updated_streams: self.applied_streams.len(),
            active_listeners,
            restored_listeners: self.restored_listener_ids.len(),
            retries_used: self.retries_used,
            action_count: self.audit_log.len(),
        }
    }

    fn try_resolve_all_streams(&self, rate_hz: u32) -> Option<BTreeMap<u32, PhysicalFormat>> {
        if self.streams.is_empty() {
            return None;
        }
        let mut targets = BTreeMap::new();
        for (&sid, desc) in &self.streams {
            let best = select_best_format(desc, rate_hz, &self.policy)?;
            targets.insert(sid, best);
        }
        Some(targets)
    }

    fn record_action(&mut self, stream_id: Option<u32>, detail: String) {
        self.audit_log.push(SwitchAction {
            epoch: self.current_epoch,
            phase: self.phase,
            stream_id,
            detail,
        });
    }
}

fn is_valid_sample_rate(rate_hz: u32) -> bool {
    (8_000..=768_000).contains(&rate_hz)
}

fn format_score(fmt_item: &PhysicalFormat, policy: &NegotiationPolicy) -> u64 {
    let mut score = 0u64;
    if policy.prefer_non_mixable_exclusive && !fmt_item.mixable {
        score += 10_000;
    }
    if policy.prefer_highest_bit_depth {
        score += u64::from(fmt_item.format_kind.bit_depth()) * 10;
    }
    if fmt_item.format_kind.is_float() {
        score += 5;
    }
    if !fmt_item.interleaved {
        score += 2;
    }
    score
}

fn select_best_format(
    desc: &StreamDescriptor,
    rate_hz: u32,
    policy: &NegotiationPolicy,
) -> Option<PhysicalFormat> {
    if !desc.supports_range_rate(rate_hz) {
        return None;
    }
    desc.available_formats
        .iter()
        .filter(|fmt_item| fmt_item.sample_rate_hz == rate_hz)
        .max_by_key(|fmt_item| format_score(fmt_item, policy))
        .cloned()
}

#[cfg(test)]
mod tests;
