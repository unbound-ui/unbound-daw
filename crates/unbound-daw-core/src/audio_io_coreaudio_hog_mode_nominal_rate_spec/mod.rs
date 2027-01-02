use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CoreAudioDeviceId(u32);

impl CoreAudioDeviceId {
    pub fn new(raw_id: u32) -> Self {
        Self(raw_id)
    }

    pub fn raw(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CoreAudioProcessId(i32);

impl CoreAudioProcessId {
    pub fn new(raw_pid: i32) -> Self {
        Self(raw_pid)
    }

    pub fn unowned() -> Self {
        Self(-1)
    }

    pub fn raw(self) -> i32 {
        self.0
    }

    pub fn is_unowned(self) -> bool {
        self.0 < 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HogModeOwnership {
    Shared,
    OwnedBySelf { pid: i32 },
    OwnedByOther { pid: i32 },
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HogModeRequestPolicy {
    StrictExclusive,
    PreferExclusiveFallbackShared,
    SharedOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateNegotiationPolicy {
    ExactOrFail,
    PreferExactFallbackNearest,
    KeepCurrentOnConflict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NominalRateRange {
    min_hz: u32,
    max_hz: u32,
    discrete_rates_hz: BTreeSet<u32>,
}

impl NominalRateRange {
    pub fn new_continuous(min_hz: u32, max_hz: u32) -> Result<Self, CoreAudioSpecError> {
        if min_hz == 0 || max_hz == 0 || min_hz > max_hz {
            return Err(CoreAudioSpecError::InvalidRateRange { min_hz, max_hz });
        }
        Ok(Self {
            min_hz,
            max_hz,
            discrete_rates_hz: BTreeSet::new(),
        })
    }

    pub fn new_discrete(rates_hz: BTreeSet<u32>) -> Result<Self, CoreAudioSpecError> {
        if rates_hz.is_empty() {
            return Err(CoreAudioSpecError::EmptySupportedRates);
        }
        let mut min_hz = u32::MAX;
        let mut max_hz = 0_u32;
        for rate in &rates_hz {
            if *rate == 0 {
                return Err(CoreAudioSpecError::InvalidSampleRate { rate_hz: 0 });
            }
            if *rate < min_hz {
                min_hz = *rate;
            }
            if *rate > max_hz {
                max_hz = *rate;
            }
        }
        Ok(Self {
            min_hz,
            max_hz,
            discrete_rates_hz: rates_hz,
        })
    }

    pub fn min_hz(&self) -> u32 {
        self.min_hz
    }

    pub fn max_hz(&self) -> u32 {
        self.max_hz
    }

    pub fn discrete_rates_hz(&self) -> &BTreeSet<u32> {
        &self.discrete_rates_hz
    }

    pub fn is_discrete(&self) -> bool {
        !self.discrete_rates_hz.is_empty()
    }

    pub fn supports(&self, rate_hz: u32) -> bool {
        if rate_hz == 0 {
            return false;
        }
        if self.is_discrete() {
            return self.discrete_rates_hz.contains(&rate_hz);
        }
        rate_hz >= self.min_hz && rate_hz <= self.max_hz
    }

    pub fn nearest_supported(&self, target_hz: u32) -> Option<u32> {
        if target_hz == 0 {
            return None;
        }
        if !self.is_discrete() {
            return Some(target_hz.clamp(self.min_hz, self.max_hz));
        }
        let mut best: Option<(u32, u32)> = None;
        for candidate in &self.discrete_rates_hz {
            let distance = candidate.abs_diff(target_hz);
            match best {
                None => best = Some((distance, *candidate)),
                Some((best_dist, best_rate)) => {
                    if distance < best_dist || (distance == best_dist && *candidate > best_rate) {
                        best = Some((distance, *candidate));
                    }
                }
            }
        }
        best.map(|(_, rate)| rate)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreAudioFallbackReason {
    PermissionDenied,
    HogOwnedByAnotherProcess { owner_pid: i32 },
    PropertyUnsupported,
    RequestedRateUnsupported { requested_hz: u32 },
    DeviceBusy,
    RateChangeTimeout,
    DeviceDisconnected,
    UnknownOsStatus { code: i32 },
}

impl fmt::Display for CoreAudioFallbackReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PermissionDenied => write!(f, "系统拒绝独占或采样率修改权限"),
            Self::HogOwnedByAnotherProcess { owner_pid } => {
                write!(f, "独占模式已被其他进程持有，进程编号为 {owner_pid}")
            }
            Self::PropertyUnsupported => write!(f, "设备不支持该 CoreAudio 属性"),
            Self::RequestedRateUnsupported { requested_hz } => {
                write!(f, "设备不支持请求的标称采样率 {requested_hz} Hz")
            }
            Self::DeviceBusy => write!(f, "音频设备正忙，无法完成当前协商"),
            Self::RateChangeTimeout => write!(f, "标称采样率切换等待超时"),
            Self::DeviceDisconnected => write!(f, "音频设备已断开连接"),
            Self::UnknownOsStatus { code } => write!(f, "未知的 CoreAudio 状态码 {code}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreAudioState {
    Idle,
    Probing,
    RequestingHogMode,
    HogModeAcquired {
        owner_pid: i32,
    },
    SharedFallbackActive {
        reason: CoreAudioFallbackReason,
    },
    NegotiatingRate {
        target_hz: u32,
        attempt: u8,
    },
    Ready {
        effective_rate_hz: u32,
        hog_mode: bool,
        fallback_reason: Option<CoreAudioFallbackReason>,
    },
    ReleasingHogMode,
    Released,
    Faulted {
        reason: CoreAudioFallbackReason,
    },
}

impl fmt::Display for CoreAudioState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Idle => write!(f, "空闲"),
            Self::Probing => write!(f, "探测中"),
            Self::RequestingHogMode => write!(f, "申请独占模式"),
            Self::HogModeAcquired { owner_pid } => {
                write!(f, "已获取独占模式（进程 {owner_pid}）")
            }
            Self::SharedFallbackActive { reason } => write!(f, "共享回退激活（{reason}）"),
            Self::NegotiatingRate { target_hz, attempt } => {
                write!(f, "采样率协商中（{target_hz} Hz，第 {attempt} 次）")
            }
            Self::Ready {
                effective_rate_hz,
                hog_mode,
                ..
            } => {
                let mode_text = if *hog_mode { "独占" } else { "共享" };
                write!(f, "就绪（{effective_rate_hz} Hz，{mode_text}模式）")
            }
            Self::ReleasingHogMode => write!(f, "释放独占模式中"),
            Self::Released => write!(f, "已释放"),
            Self::Faulted { reason } => write!(f, "故障（{reason}）"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreAudioSpecError {
    InvalidProcessId {
        pid: i32,
    },
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidRateRange {
        min_hz: u32,
        max_hz: u32,
    },
    EmptySupportedRates,
    InvalidTransition {
        from: CoreAudioState,
        event: String,
    },
    HogModeDenied {
        reason: CoreAudioFallbackReason,
    },
    RateNegotiationFailed {
        requested_hz: u32,
        reason: CoreAudioFallbackReason,
    },
    DeviceMissing {
        device_id: u32,
    },
    AlreadyReleased,
}

impl fmt::Display for CoreAudioSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidProcessId { pid } => write!(f, "无效的进程编号 {pid}，必须大于 0"),
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "无效的采样率 {rate_hz} Hz，必须大于 0")
            }
            Self::InvalidRateRange { min_hz, max_hz } => {
                write!(f, "无效的采样率范围：{min_hz} Hz 至 {max_hz} Hz")
            }
            Self::EmptySupportedRates => write!(f, "设备支持的标称采样率列表不能为空"),
            Self::InvalidTransition { from, event } => {
                write!(f, "非法状态转移：无法从状态“{from}”处理事件“{event}”")
            }
            Self::HogModeDenied { reason } => write!(f, "独占模式申请失败：{reason}"),
            Self::RateNegotiationFailed {
                requested_hz,
                reason,
            } => write!(f, "采样率 {requested_hz} Hz 协商失败：{reason}"),
            Self::DeviceMissing { device_id } => write!(f, "未找到编号为 {device_id} 的音频设备"),
            Self::AlreadyReleased => write!(f, "独占会话已释放，无法继续操作"),
        }
    }
}

impl Error for CoreAudioSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreAudioTransitionEvent {
    BeginProbe,
    ProbeSucceeded {
        current_rate_hz: u32,
        hog_owner_pid: i32,
    },
    ProbeFailed {
        reason: CoreAudioFallbackReason,
    },
    HogModeGranted {
        owner_pid: i32,
    },
    HogModeRejected {
        reason: CoreAudioFallbackReason,
    },
    RateChanged {
        actual_hz: u32,
    },
    RateChangeRejected {
        reason: CoreAudioFallbackReason,
    },
    RateChangeTimedOut,
    DeviceLost,
    BeginRelease,
    ReleaseCompleted,
    ReleaseFailed {
        reason: CoreAudioFallbackReason,
    },
    Reset,
}

impl CoreAudioTransitionEvent {
    pub fn label(&self) -> &'static str {
        match self {
            Self::BeginProbe => "开始探测",
            Self::ProbeSucceeded { .. } => "探测成功",
            Self::ProbeFailed { .. } => "探测失败",
            Self::HogModeGranted { .. } => "独占模式已授予",
            Self::HogModeRejected { .. } => "独占模式被拒绝",
            Self::RateChanged { .. } => "标称采样率已切换",
            Self::RateChangeRejected { .. } => "标称采样率切换被拒绝",
            Self::RateChangeTimedOut => "标称采样率切换超时",
            Self::DeviceLost => "设备断开",
            Self::BeginRelease => "开始释放",
            Self::ReleaseCompleted => "释放完成",
            Self::ReleaseFailed { .. } => "释放失败",
            Self::Reset => "重置状态机",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreAudioTransitionRecord {
    pub step_index: usize,
    pub from: CoreAudioState,
    pub to: CoreAudioState,
    pub event: CoreAudioTransitionEvent,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreAudioNegotiationConfig {
    pub self_pid: i32,
    pub device_id: u32,
    pub requested_rate_hz: u32,
    pub current_rate_hz: u32,
    pub supported_ranges: Vec<NominalRateRange>,
    pub hog_policy: HogModeRequestPolicy,
    pub rate_policy: RateNegotiationPolicy,
    pub max_rate_retries: u8,
    pub hog_permission_granted: bool,
    pub rate_change_permission_granted: bool,
    pub initial_hog_owner_pid: i32,
}

impl CoreAudioNegotiationConfig {
    pub fn validate(&self) -> Result<(), CoreAudioSpecError> {
        if self.self_pid <= 0 {
            return Err(CoreAudioSpecError::InvalidProcessId { pid: self.self_pid });
        }
        if self.requested_rate_hz == 0 {
            return Err(CoreAudioSpecError::InvalidSampleRate {
                rate_hz: self.requested_rate_hz,
            });
        }
        if self.current_rate_hz == 0 {
            return Err(CoreAudioSpecError::InvalidSampleRate {
                rate_hz: self.current_rate_hz,
            });
        }
        if self.supported_ranges.is_empty() {
            return Err(CoreAudioSpecError::EmptySupportedRates);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreAudioNegotiationReport {
    pub device_id: u32,
    pub self_pid: i32,
    pub final_state: CoreAudioState,
    pub effective_rate_hz: Option<u32>,
    pub hog_mode_active: bool,
    pub fallback_reasons: Vec<CoreAudioFallbackReason>,
    pub history: Vec<CoreAudioTransitionRecord>,
    pub diagnostics: BTreeMap<String, String>,
}

pub fn classify_os_status(code: i32) -> Option<CoreAudioFallbackReason> {
    match code {
        0 => None,
        -50 | 0x2170_6572 => Some(CoreAudioFallbackReason::PermissionDenied),
        0x7768_6f3f => Some(CoreAudioFallbackReason::PropertyUnsupported),
        0x2164_6174 => Some(CoreAudioFallbackReason::RequestedRateUnsupported { requested_hz: 0 }),
        0x6275_7379 | -536870185 => Some(CoreAudioFallbackReason::DeviceBusy),
        -60 => Some(CoreAudioFallbackReason::RateChangeTimeout),
        0x2164_6576 => Some(CoreAudioFallbackReason::DeviceDisconnected),
        other => Some(CoreAudioFallbackReason::UnknownOsStatus { code: other }),
    }
}

pub struct CoreAudioHogModeStateMachine {
    config: CoreAudioNegotiationConfig,
    state: CoreAudioState,
    effective_rate_hz: Option<u32>,
    hog_mode_active: bool,
    fallback_reasons: Vec<CoreAudioFallbackReason>,
    history: Vec<CoreAudioTransitionRecord>,
    rate_attempts: u8,
    diagnostics: BTreeMap<String, String>,
}

impl CoreAudioHogModeStateMachine {
    pub fn new(config: CoreAudioNegotiationConfig) -> Result<Self, CoreAudioSpecError> {
        config.validate()?;
        let mut diagnostics = BTreeMap::new();
        diagnostics.insert("设备编号".to_string(), config.device_id.to_string());
        diagnostics.insert("当前进程".to_string(), config.self_pid.to_string());
        diagnostics.insert(
            "请求采样率".to_string(),
            format!("{} Hz", config.requested_rate_hz),
        );
        Ok(Self {
            config,
            state: CoreAudioState::Idle,
            effective_rate_hz: None,
            hog_mode_active: false,
            fallback_reasons: Vec::new(),
            history: Vec::new(),
            rate_attempts: 0,
            diagnostics,
        })
    }

    pub fn config(&self) -> &CoreAudioNegotiationConfig {
        &self.config
    }

    pub fn state(&self) -> &CoreAudioState {
        &self.state
    }

    pub fn hog_mode_active(&self) -> bool {
        self.hog_mode_active
    }

    pub fn effective_rate_hz(&self) -> Option<u32> {
        self.effective_rate_hz
    }

    pub fn hog_ownership(&self, owner_pid: i32) -> HogModeOwnership {
        if owner_pid == -1 {
            HogModeOwnership::Shared
        } else if owner_pid == self.config.self_pid {
            HogModeOwnership::OwnedBySelf { pid: owner_pid }
        } else if owner_pid > 0 {
            HogModeOwnership::OwnedByOther { pid: owner_pid }
        } else {
            HogModeOwnership::Unknown
        }
    }

    pub fn has_hog_mode_conflict(&self, owner_pid: i32) -> bool {
        matches!(
            self.hog_ownership(owner_pid),
            HogModeOwnership::OwnedByOther { .. }
        )
    }

    pub fn should_release_on_drop(&self) -> bool {
        self.hog_mode_active
    }

    pub fn supports_rate(&self, rate_hz: u32) -> bool {
        self.config
            .supported_ranges
            .iter()
            .any(|range| range.supports(rate_hz))
    }

    pub fn select_candidate_rate(
        &self,
        requested_hz: u32,
        current_hz: u32,
    ) -> Result<(u32, Option<CoreAudioFallbackReason>), CoreAudioSpecError> {
        if requested_hz == 0 {
            return Err(CoreAudioSpecError::InvalidSampleRate {
                rate_hz: requested_hz,
            });
        }
        if self.supports_rate(requested_hz) {
            return Ok((requested_hz, None));
        }

        let unsupported = CoreAudioFallbackReason::RequestedRateUnsupported { requested_hz };

        match self.config.rate_policy {
            RateNegotiationPolicy::ExactOrFail => Err(CoreAudioSpecError::RateNegotiationFailed {
                requested_hz,
                reason: unsupported,
            }),
            RateNegotiationPolicy::KeepCurrentOnConflict => {
                if self.supports_rate(current_hz) {
                    Ok((current_hz, Some(unsupported)))
                } else {
                    Err(CoreAudioSpecError::RateNegotiationFailed {
                        requested_hz,
                        reason: unsupported,
                    })
                }
            }
            RateNegotiationPolicy::PreferExactFallbackNearest => {
                let mut best: Option<(u32, u32)> = None;
                for range in &self.config.supported_ranges {
                    if let Some(candidate) = range.nearest_supported(requested_hz) {
                        let dist = candidate.abs_diff(requested_hz);
                        match best {
                            None => best = Some((dist, candidate)),
                            Some((best_dist, best_rate)) => {
                                if dist < best_dist || (dist == best_dist && candidate > best_rate)
                                {
                                    best = Some((dist, candidate));
                                }
                            }
                        }
                    }
                }
                match best {
                    Some((_, rate)) => Ok((rate, Some(unsupported))),
                    None => Err(CoreAudioSpecError::RateNegotiationFailed {
                        requested_hz,
                        reason: unsupported,
                    }),
                }
            }
        }
    }

    fn record_transition(
        &mut self,
        from: CoreAudioState,
        to: CoreAudioState,
        event: CoreAudioTransitionEvent,
        note: String,
    ) {
        let step_index = self.history.len();
        self.state = to.clone();
        self.history.push(CoreAudioTransitionRecord {
            step_index,
            from,
            to,
            event,
            note,
        });
    }

    pub fn apply(
        &mut self,
        event: CoreAudioTransitionEvent,
    ) -> Result<CoreAudioState, CoreAudioSpecError> {
        let from = self.state.clone();
        if matches!(event, CoreAudioTransitionEvent::Reset) {
            self.effective_rate_hz = None;
            self.hog_mode_active = false;
            self.rate_attempts = 0;
            self.fallback_reasons.clear();
            let to = CoreAudioState::Idle;
            self.record_transition(from, to.clone(), event, "状态机已重置为空闲".to_string());
            return Ok(to);
        }

        if matches!(event, CoreAudioTransitionEvent::DeviceLost) {
            let reason = CoreAudioFallbackReason::DeviceDisconnected;
            self.hog_mode_active = false;
            self.fallback_reasons.push(reason.clone());
            let to = CoreAudioState::Faulted { reason };
            self.record_transition(from, to.clone(), event, "检测到设备断开连接".to_string());
            return Ok(to);
        }

        let event_view = event.clone();
        match (&from, &event_view) {
            (CoreAudioState::Idle, CoreAudioTransitionEvent::BeginProbe) => {
                let to = CoreAudioState::Probing;
                self.record_transition(
                    from,
                    to.clone(),
                    event,
                    "开始探测设备独占状态与采样率".to_string(),
                );
                Ok(to)
            }
            (
                CoreAudioState::Probing,
                CoreAudioTransitionEvent::ProbeSucceeded {
                    current_rate_hz,
                    hog_owner_pid,
                },
            ) => {
                self.diagnostics
                    .insert("探测采样率".to_string(), format!("{current_rate_hz} Hz"));
                self.diagnostics
                    .insert("独占持有进程".to_string(), hog_owner_pid.to_string());
                match self.config.hog_policy {
                    HogModeRequestPolicy::SharedOnly => {
                        let to = CoreAudioState::NegotiatingRate {
                            target_hz: self.config.requested_rate_hz,
                            attempt: 1,
                        };
                        self.rate_attempts = 1;
                        self.record_transition(
                            from,
                            to.clone(),
                            event,
                            "策略为仅共享模式，跳过独占申请".to_string(),
                        );
                        Ok(to)
                    }
                    HogModeRequestPolicy::StrictExclusive
                    | HogModeRequestPolicy::PreferExclusiveFallbackShared => {
                        let to = CoreAudioState::RequestingHogMode;
                        self.record_transition(
                            from,
                            to.clone(),
                            event,
                            "探测完成，准备申请独占模式".to_string(),
                        );
                        Ok(to)
                    }
                }
            }
            (CoreAudioState::Probing, CoreAudioTransitionEvent::ProbeFailed { reason }) => {
                self.fallback_reasons.push(reason.clone());
                let to = CoreAudioState::Faulted {
                    reason: reason.clone(),
                };
                self.record_transition(from, to.clone(), event, format!("设备探测失败：{reason}"));
                Ok(to)
            }
            (
                CoreAudioState::RequestingHogMode,
                CoreAudioTransitionEvent::HogModeGranted { owner_pid },
            ) => {
                self.hog_mode_active = true;
                self.diagnostics
                    .insert("独占状态".to_string(), format!("已持有（{owner_pid}）"));
                let to = CoreAudioState::HogModeAcquired {
                    owner_pid: *owner_pid,
                };
                self.record_transition(
                    from,
                    to.clone(),
                    event,
                    format!("独占模式已授予，持有进程 {owner_pid}"),
                );
                Ok(to)
            }
            (
                CoreAudioState::RequestingHogMode,
                CoreAudioTransitionEvent::HogModeRejected { reason },
            ) => {
                self.hog_mode_active = false;
                self.fallback_reasons.push(reason.clone());
                match self.config.hog_policy {
                    HogModeRequestPolicy::StrictExclusive => {
                        let to = CoreAudioState::Faulted {
                            reason: reason.clone(),
                        };
                        self.record_transition(
                            from,
                            to.clone(),
                            event,
                            format!("严格独占模式下拒绝回退：{reason}"),
                        );
                        Err(CoreAudioSpecError::HogModeDenied {
                            reason: reason.clone(),
                        })
                    }
                    HogModeRequestPolicy::PreferExclusiveFallbackShared => {
                        let to = CoreAudioState::SharedFallbackActive {
                            reason: reason.clone(),
                        };
                        self.record_transition(
                            from,
                            to.clone(),
                            event,
                            format!("独占申请被拒，已回退共享模式：{reason}"),
                        );
                        Ok(to)
                    }
                    HogModeRequestPolicy::SharedOnly => {
                        Err(CoreAudioSpecError::InvalidTransition {
                            from,
                            event: event.label().to_string(),
                        })
                    }
                }
            }
            (
                CoreAudioState::HogModeAcquired { .. },
                CoreAudioTransitionEvent::RateChanged { actual_hz },
            )
            | (
                CoreAudioState::SharedFallbackActive { .. },
                CoreAudioTransitionEvent::RateChanged { actual_hz },
            )
            | (
                CoreAudioState::NegotiatingRate { .. },
                CoreAudioTransitionEvent::RateChanged { actual_hz },
            ) => {
                if *actual_hz == 0 {
                    return Err(CoreAudioSpecError::InvalidSampleRate { rate_hz: 0 });
                }
                self.effective_rate_hz = Some(*actual_hz);
                self.diagnostics
                    .insert("生效采样率".to_string(), format!("{actual_hz} Hz"));
                let fallback_reason = self.fallback_reasons.last().cloned();
                let to = CoreAudioState::Ready {
                    effective_rate_hz: *actual_hz,
                    hog_mode: self.hog_mode_active,
                    fallback_reason,
                };
                self.record_transition(
                    from,
                    to.clone(),
                    event,
                    format!("标称采样率已切换为 {actual_hz} Hz"),
                );
                Ok(to)
            }
            (
                CoreAudioState::HogModeAcquired { .. },
                CoreAudioTransitionEvent::RateChangeRejected { reason },
            )
            | (
                CoreAudioState::SharedFallbackActive { .. },
                CoreAudioTransitionEvent::RateChangeRejected { reason },
            )
            | (
                CoreAudioState::NegotiatingRate { .. },
                CoreAudioTransitionEvent::RateChangeRejected { reason },
            ) => {
                self.fallback_reasons.push(reason.clone());
                if matches!(self.config.rate_policy, RateNegotiationPolicy::ExactOrFail) {
                    let to = CoreAudioState::Faulted {
                        reason: reason.clone(),
                    };
                    self.record_transition(
                        from,
                        to.clone(),
                        event,
                        format!("采样率切换被拒且不允许回退：{reason}"),
                    );
                    return Err(CoreAudioSpecError::RateNegotiationFailed {
                        requested_hz: self.config.requested_rate_hz,
                        reason: reason.clone(),
                    });
                }
                let fallback_rate = self.config.current_rate_hz;
                self.effective_rate_hz = Some(fallback_rate);
                let to = CoreAudioState::Ready {
                    effective_rate_hz: fallback_rate,
                    hog_mode: self.hog_mode_active,
                    fallback_reason: Some(reason.clone()),
                };
                self.record_transition(
                    from,
                    to.clone(),
                    event,
                    format!("采样率切换被拒，保持当前采样率 {fallback_rate} Hz"),
                );
                Ok(to)
            }
            (
                CoreAudioState::NegotiatingRate { target_hz, attempt },
                CoreAudioTransitionEvent::RateChangeTimedOut,
            ) => {
                let reason = CoreAudioFallbackReason::RateChangeTimeout;
                self.fallback_reasons.push(reason.clone());
                if *attempt < self.config.max_rate_retries {
                    let next_attempt = attempt.saturating_add(1);
                    self.rate_attempts = next_attempt;
                    let to = CoreAudioState::NegotiatingRate {
                        target_hz: *target_hz,
                        attempt: next_attempt,
                    };
                    self.record_transition(
                        from,
                        to.clone(),
                        event,
                        format!("采样率切换超时，准备第 {next_attempt} 次重试"),
                    );
                    Ok(to)
                } else {
                    let to = CoreAudioState::Faulted { reason };
                    self.record_transition(
                        from,
                        to.clone(),
                        event,
                        "采样率切换重试次数已耗尽".to_string(),
                    );
                    Ok(to)
                }
            }
            (CoreAudioState::Ready { .. }, CoreAudioTransitionEvent::BeginRelease)
            | (CoreAudioState::HogModeAcquired { .. }, CoreAudioTransitionEvent::BeginRelease)
            | (
                CoreAudioState::SharedFallbackActive { .. },
                CoreAudioTransitionEvent::BeginRelease,
            )
            | (CoreAudioState::Faulted { .. }, CoreAudioTransitionEvent::BeginRelease) => {
                let to = CoreAudioState::ReleasingHogMode;
                self.record_transition(
                    from,
                    to.clone(),
                    event,
                    "开始释放独占会话与设备资源".to_string(),
                );
                Ok(to)
            }
            (CoreAudioState::ReleasingHogMode, CoreAudioTransitionEvent::ReleaseCompleted) => {
                self.hog_mode_active = false;
                let to = CoreAudioState::Released;
                self.record_transition(from, to.clone(), event, "独占模式已安全释放".to_string());
                Ok(to)
            }
            (
                CoreAudioState::ReleasingHogMode,
                CoreAudioTransitionEvent::ReleaseFailed { reason },
            ) => {
                self.fallback_reasons.push(reason.clone());
                let to = CoreAudioState::Faulted {
                    reason: reason.clone(),
                };
                self.record_transition(
                    from,
                    to.clone(),
                    event,
                    format!("释放独占模式失败：{reason}"),
                );
                Ok(to)
            }
            (CoreAudioState::Released, _) => Err(CoreAudioSpecError::AlreadyReleased),
            _ => Err(CoreAudioSpecError::InvalidTransition {
                from,
                event: event.label().to_string(),
            }),
        }
    }

    pub fn run_default_negotiation(
        &mut self,
    ) -> Result<CoreAudioNegotiationReport, CoreAudioSpecError> {
        self.apply(CoreAudioTransitionEvent::BeginProbe)?;
        let current_rate = self.config.current_rate_hz;
        let initial_owner = self.config.initial_hog_owner_pid;
        self.apply(CoreAudioTransitionEvent::ProbeSucceeded {
            current_rate_hz: current_rate,
            hog_owner_pid: initial_owner,
        })?;

        if matches!(self.state, CoreAudioState::RequestingHogMode) {
            if !self.config.hog_permission_granted {
                self.apply(CoreAudioTransitionEvent::HogModeRejected {
                    reason: CoreAudioFallbackReason::PermissionDenied,
                })?;
            } else if self.has_hog_mode_conflict(initial_owner) {
                self.apply(CoreAudioTransitionEvent::HogModeRejected {
                    reason: CoreAudioFallbackReason::HogOwnedByAnotherProcess {
                        owner_pid: initial_owner,
                    },
                })?;
            } else {
                self.apply(CoreAudioTransitionEvent::HogModeGranted {
                    owner_pid: self.config.self_pid,
                })?;
            }
        }

        if !self.config.rate_change_permission_granted {
            let reason = CoreAudioFallbackReason::PermissionDenied;
            self.apply(CoreAudioTransitionEvent::RateChangeRejected { reason })?;
            return Ok(self.report());
        }

        let (target_rate, rate_fallback) =
            self.select_candidate_rate(self.config.requested_rate_hz, current_rate)?;
        if let Some(reason) = rate_fallback {
            self.fallback_reasons.push(reason);
        }
        self.apply(CoreAudioTransitionEvent::RateChanged {
            actual_hz: target_rate,
        })?;

        Ok(self.report())
    }

    pub fn release(&mut self) -> Result<CoreAudioNegotiationReport, CoreAudioSpecError> {
        self.apply(CoreAudioTransitionEvent::BeginRelease)?;
        self.apply(CoreAudioTransitionEvent::ReleaseCompleted)?;
        Ok(self.report())
    }

    pub fn report(&self) -> CoreAudioNegotiationReport {
        CoreAudioNegotiationReport {
            device_id: self.config.device_id,
            self_pid: self.config.self_pid,
            final_state: self.state.clone(),
            effective_rate_hz: self.effective_rate_hz,
            hog_mode_active: self.hog_mode_active,
            fallback_reasons: self.fallback_reasons.clone(),
            history: self.history.clone(),
            diagnostics: self.diagnostics.clone(),
        }
    }
}

#[derive(Debug, Default)]
pub struct CoreAudioDeviceRegistry {
    devices: BTreeMap<u32, CoreAudioNegotiationConfig>,
    active_hog_owners: BTreeMap<u32, i32>,
}

impl CoreAudioDeviceRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(
        &mut self,
        config: CoreAudioNegotiationConfig,
    ) -> Result<(), CoreAudioSpecError> {
        config.validate()?;
        let device_id = config.device_id;
        let owner = config.initial_hog_owner_pid;
        if owner > 0 {
            self.active_hog_owners.insert(device_id, owner);
        } else {
            self.active_hog_owners.remove(&device_id);
        }
        self.devices.insert(device_id, config);
        Ok(())
    }

    pub fn unregister(&mut self, device_id: u32) -> Option<CoreAudioNegotiationConfig> {
        self.active_hog_owners.remove(&device_id);
        self.devices.remove(&device_id)
    }

    pub fn owner_of(&self, device_id: u32) -> i32 {
        self.active_hog_owners
            .get(&device_id)
            .copied()
            .unwrap_or(-1)
    }

    pub fn claim_hog_mode(&mut self, device_id: u32, pid: i32) -> Result<(), CoreAudioSpecError> {
        if pid <= 0 {
            return Err(CoreAudioSpecError::InvalidProcessId { pid });
        }
        if !self.devices.contains_key(&device_id) {
            return Err(CoreAudioSpecError::DeviceMissing { device_id });
        }
        let current_owner = self.owner_of(device_id);
        if current_owner > 0 && current_owner != pid {
            return Err(CoreAudioSpecError::HogModeDenied {
                reason: CoreAudioFallbackReason::HogOwnedByAnotherProcess {
                    owner_pid: current_owner,
                },
            });
        }
        self.active_hog_owners.insert(device_id, pid);
        Ok(())
    }

    pub fn release_hog_mode(&mut self, device_id: u32, pid: i32) -> Result<(), CoreAudioSpecError> {
        if !self.devices.contains_key(&device_id) {
            return Err(CoreAudioSpecError::DeviceMissing { device_id });
        }
        let current_owner = self.owner_of(device_id);
        if current_owner == pid {
            self.active_hog_owners.remove(&device_id);
        } else if current_owner > 0 {
            return Err(CoreAudioSpecError::HogModeDenied {
                reason: CoreAudioFallbackReason::HogOwnedByAnotherProcess {
                    owner_pid: current_owner,
                },
            });
        }
        Ok(())
    }

    pub fn negotiate_device(
        &mut self,
        device_id: u32,
    ) -> Result<CoreAudioNegotiationReport, CoreAudioSpecError> {
        let mut config = self
            .devices
            .get(&device_id)
            .cloned()
            .ok_or(CoreAudioSpecError::DeviceMissing { device_id })?;
        config.initial_hog_owner_pid = self.owner_of(device_id);
        let mut machine = CoreAudioHogModeStateMachine::new(config)?;
        let report = machine.run_default_negotiation()?;
        if report.hog_mode_active {
            self.active_hog_owners.insert(device_id, report.self_pid);
        }
        Ok(report)
    }

    pub fn device_count(&self) -> usize {
        self.devices.len()
    }
}

#[cfg(test)]
mod tests;
