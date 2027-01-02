use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const OVERLOAD_SELECTOR_FOURCC: u32 = 0x6F766572;
const DEFAULT_DEBOUNCE_WINDOW_US: u64 = 15_000;
const DEFAULT_BURST_WINDOW_US: u64 = 1_000_000;
const DEFAULT_RECOVERY_QUIET_US: u64 = 3_000_000;
const DEFAULT_MAX_HISTORY_LEN: usize = 128;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 8_192;
const MAX_DEBOUNCE_WINDOW_US: u64 = 10_000_000;
const MAX_BURST_WINDOW_US: u64 = 60_000_000;
const MAX_RECOVERY_QUIET_US: u64 = 300_000_000;
const MAX_HISTORY_CAPACITY: usize = 4_096;
const DEFAULT_SEVERE_OVERRUN_PERMILLE: u32 = 1_500;
const DEFAULT_SOFT_BYPASS_THRESHOLD: u32 = 2;
const DEFAULT_REDUCE_POLYPHONY_THRESHOLD: u32 = 4;
const DEFAULT_RAISE_BUFFER_HINT_THRESHOLD: u32 = 7;
const DEFAULT_EMERGENCY_MUTE_THRESHOLD: u32 = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverloadSpecError {
    InvalidDeviceId,
    InvalidSampleRate(u32),
    InvalidBufferFrames(u32),
    InvalidDebounceWindow(u64),
    InvalidBurstWindow(u64),
    InvalidRecoveryWindow(u64),
    InvalidThresholdOrder,
    InvalidPropertySelector(u32),
    InvalidTimestampRegression { previous_us: u64, current_us: u64 },
    InvalidCycleBudget,
    InvalidHistoryCapacity(usize),
    InvalidSevereOverrunRatio(u32),
    DeviceMismatch { expected: String, actual: String },
    UnknownDevice(String),
}

impl fmt::Display for OverloadSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDeviceId => write!(f, "CoreAudio 设备标识不能为空且不可仅包含空白字符"),
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率无效，必须在 1 至 {MAX_SAMPLE_RATE_HZ} Hz 之间：{rate}"
                )
            }
            Self::InvalidBufferFrames(frames) => write!(
                f,
                "缓冲帧数无效，必须在 {MIN_BUFFER_FRAMES} 至 {MAX_BUFFER_FRAMES} 之间：{frames}"
            ),
            Self::InvalidDebounceWindow(window_us) => write!(
                f,
                "防抖时间窗口无效，必须在 1 至 {MAX_DEBOUNCE_WINDOW_US} 微秒之间：{window_us}"
            ),
            Self::InvalidBurstWindow(window_us) => write!(
                f,
                "突发统计窗口无效，必须不小于防抖窗口且不超过 {MAX_BURST_WINDOW_US} 微秒：{window_us}"
            ),
            Self::InvalidRecoveryWindow(window_us) => write!(
                f,
                "恢复静默窗口无效，必须在 1 至 {MAX_RECOVERY_QUIET_US} 微秒之间：{window_us}"
            ),
            Self::InvalidThresholdOrder => {
                write!(f, "分级降载触发阈值必须大于 0 且严格递增")
            }
            Self::InvalidPropertySelector(selector) => write!(
                f,
                "CoreAudio 属性选择器不是 kAudioDeviceProcessorOverload：0x{selector:08X}"
            ),
            Self::InvalidTimestampRegression {
                previous_us,
                current_us,
            } => write!(
                f,
                "过载事件时间戳出现回退：上一事件 {previous_us} 微秒，当前事件 {current_us} 微秒"
            ),
            Self::InvalidCycleBudget => write!(f, "音频回调周期预算无效，必须大于 0 微秒"),
            Self::InvalidHistoryCapacity(cap) => {
                write!(
                    f,
                    "历史记录容量无效，必须在 1 至 {MAX_HISTORY_CAPACITY} 之间：{cap}"
                )
            }
            Self::InvalidSevereOverrunRatio(ratio) => {
                write!(f, "严重超预算倍率阈值无效，必须不低于 1000 千分比：{ratio}")
            }
            Self::DeviceMismatch { expected, actual } => {
                write!(f, "设备标识不匹配：预期 {expected}，实际 {actual}")
            }
            Self::UnknownDevice(device_id) => write!(f, "未注册的 CoreAudio 设备：{device_id}"),
        }
    }
}

impl Error for OverloadSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CoreAudioScope {
    Global,
    Input,
    Output,
    PlayThrough,
}

impl CoreAudioScope {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Global => "全局",
            Self::Input => "输入",
            Self::Output => "输出",
            Self::PlayThrough => "直通",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LoadShedLevel {
    Normal,
    SoftBypass,
    ReducePolyphony,
    RaiseBufferHint,
    EmergencyMuteTail,
}

impl LoadShedLevel {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::SoftBypass => 1,
            Self::ReducePolyphony => 2,
            Self::RaiseBufferHint => 3,
            Self::EmergencyMuteTail => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::SoftBypass => "轻度旁路",
            Self::ReducePolyphony => "限制复音",
            Self::RaiseBufferHint => "建议增大缓冲",
            Self::EmergencyMuteTail => "紧急静音保护",
        }
    }

    pub fn step_up(self) -> Self {
        match self {
            Self::Normal => Self::SoftBypass,
            Self::SoftBypass => Self::ReducePolyphony,
            Self::ReducePolyphony => Self::RaiseBufferHint,
            Self::RaiseBufferHint | Self::EmergencyMuteTail => Self::EmergencyMuteTail,
        }
    }

    pub fn step_down(self) -> Self {
        match self {
            Self::Normal | Self::SoftBypass => Self::Normal,
            Self::ReducePolyphony => Self::SoftBypass,
            Self::RaiseBufferHint => Self::ReducePolyphony,
            Self::EmergencyMuteTail => Self::RaiseBufferHint,
        }
    }

    pub fn recommended_actions(self) -> Vec<LoadShedAction> {
        match self {
            Self::Normal => Vec::new(),
            Self::SoftBypass => vec![
                LoadShedAction::DisableMeterSmoothing,
                LoadShedAction::SuspendOfflineAnalyzer,
            ],
            Self::ReducePolyphony => vec![
                LoadShedAction::DisableMeterSmoothing,
                LoadShedAction::SuspendOfflineAnalyzer,
                LoadShedAction::BypassNonEssentialReverb,
                LoadShedAction::CapVoicePolyphony,
            ],
            Self::RaiseBufferHint => vec![
                LoadShedAction::DisableMeterSmoothing,
                LoadShedAction::SuspendOfflineAnalyzer,
                LoadShedAction::BypassNonEssentialReverb,
                LoadShedAction::CapVoicePolyphony,
                LoadShedAction::SuggestLargerBufferFrames,
                LoadShedAction::NotifyUserToast,
            ],
            Self::EmergencyMuteTail => vec![
                LoadShedAction::DisableMeterSmoothing,
                LoadShedAction::SuspendOfflineAnalyzer,
                LoadShedAction::BypassNonEssentialReverb,
                LoadShedAction::CapVoicePolyphony,
                LoadShedAction::SuggestLargerBufferFrames,
                LoadShedAction::ProtectOutputSoftMute,
                LoadShedAction::NotifyUserToast,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LoadShedAction {
    DisableMeterSmoothing,
    SuspendOfflineAnalyzer,
    BypassNonEssentialReverb,
    CapVoicePolyphony,
    SuggestLargerBufferFrames,
    ProtectOutputSoftMute,
    NotifyUserToast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebounceDecision {
    AcceptedFirst,
    AcceptedAfterWindow,
    AcceptedSevereEscalation,
    SuppressedWithinWindow,
}

impl DebounceDecision {
    pub fn is_accepted(self) -> bool {
        matches!(
            self,
            Self::AcceptedFirst | Self::AcceptedAfterWindow | Self::AcceptedSevereEscalation
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverloadNotification {
    pub device_id: String,
    pub selector: u32,
    pub scope: CoreAudioScope,
    pub timestamp_us: u64,
    pub callback_duration_us: u64,
    pub cycle_budget_us: u64,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub active_track_count: u32,
    pub active_plugin_count: u32,
}

impl OverloadNotification {
    pub fn validate(&self) -> Result<(), OverloadSpecError> {
        validate_device_id(&self.device_id)?;
        if !is_overload_selector(self.selector) {
            return Err(OverloadSpecError::InvalidPropertySelector(self.selector));
        }
        validate_sample_rate(self.sample_rate_hz)?;
        validate_buffer_frames(self.buffer_frames)?;
        if self.cycle_budget_us == 0 {
            return Err(OverloadSpecError::InvalidCycleBudget);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebounceConfig {
    pub debounce_window_us: u64,
    pub burst_window_us: u64,
    pub recovery_quiet_us: u64,
    pub soft_bypass_threshold: u32,
    pub reduce_polyphony_threshold: u32,
    pub raise_buffer_hint_threshold: u32,
    pub emergency_mute_threshold: u32,
    pub max_history_len: usize,
    pub min_severe_overrun_ratio_permille: u32,
}

impl DebounceConfig {
    pub fn default_realtime() -> Self {
        Self {
            debounce_window_us: DEFAULT_DEBOUNCE_WINDOW_US,
            burst_window_us: DEFAULT_BURST_WINDOW_US,
            recovery_quiet_us: DEFAULT_RECOVERY_QUIET_US,
            soft_bypass_threshold: DEFAULT_SOFT_BYPASS_THRESHOLD,
            reduce_polyphony_threshold: DEFAULT_REDUCE_POLYPHONY_THRESHOLD,
            raise_buffer_hint_threshold: DEFAULT_RAISE_BUFFER_HINT_THRESHOLD,
            emergency_mute_threshold: DEFAULT_EMERGENCY_MUTE_THRESHOLD,
            max_history_len: DEFAULT_MAX_HISTORY_LEN,
            min_severe_overrun_ratio_permille: DEFAULT_SEVERE_OVERRUN_PERMILLE,
        }
    }

    pub fn expected_selector() -> u32 {
        OVERLOAD_SELECTOR_FOURCC
    }

    pub fn validate(&self) -> Result<(), OverloadSpecError> {
        if self.debounce_window_us == 0 || self.debounce_window_us > MAX_DEBOUNCE_WINDOW_US {
            return Err(OverloadSpecError::InvalidDebounceWindow(
                self.debounce_window_us,
            ));
        }
        if self.burst_window_us < self.debounce_window_us
            || self.burst_window_us > MAX_BURST_WINDOW_US
        {
            return Err(OverloadSpecError::InvalidBurstWindow(self.burst_window_us));
        }
        if self.recovery_quiet_us == 0 || self.recovery_quiet_us > MAX_RECOVERY_QUIET_US {
            return Err(OverloadSpecError::InvalidRecoveryWindow(
                self.recovery_quiet_us,
            ));
        }
        if self.soft_bypass_threshold == 0
            || self.soft_bypass_threshold >= self.reduce_polyphony_threshold
            || self.reduce_polyphony_threshold >= self.raise_buffer_hint_threshold
            || self.raise_buffer_hint_threshold >= self.emergency_mute_threshold
        {
            return Err(OverloadSpecError::InvalidThresholdOrder);
        }
        if self.max_history_len == 0 || self.max_history_len > MAX_HISTORY_CAPACITY {
            return Err(OverloadSpecError::InvalidHistoryCapacity(
                self.max_history_len,
            ));
        }
        if self.min_severe_overrun_ratio_permille < 1_000 {
            return Err(OverloadSpecError::InvalidSevereOverrunRatio(
                self.min_severe_overrun_ratio_permille,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverloadRecord {
    pub timestamp_us: u64,
    pub scope: CoreAudioScope,
    pub overrun_ratio_permille: u32,
    pub decision: DebounceDecision,
    pub resulting_level: LoadShedLevel,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScopeStatistics {
    pub raw_events: u64,
    pub accepted_events: u64,
    pub suppressed_events: u64,
    pub severe_escalations: u64,
    pub max_overrun_ratio_permille: u32,
    pub last_timestamp_us: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverloadEvaluation {
    pub decision: DebounceDecision,
    pub overrun_ratio_permille: u32,
    pub previous_level: LoadShedLevel,
    pub current_level: LoadShedLevel,
    pub escalated: bool,
    pub burst_count: u32,
    pub recommended_actions: Vec<LoadShedAction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryOutcome {
    pub previous_level: LoadShedLevel,
    pub current_level: LoadShedLevel,
    pub stepped_down: bool,
    pub quiet_elapsed_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceOverloadSummary {
    pub device_id: String,
    pub current_level: LoadShedLevel,
    pub total_raw_events: u64,
    pub total_accepted_events: u64,
    pub total_suppressed_events: u64,
    pub total_severe_escalations: u64,
    pub active_burst_count: u32,
    pub peak_overrun_ratio_permille: u32,
    pub suppression_ratio_permille: u32,
    pub recovery_steps: u64,
    pub scope_breakdown: BTreeMap<CoreAudioScope, ScopeStatistics>,
    pub recent_history_len: usize,
}

#[derive(Debug, Clone)]
pub struct CoreAudioOverloadTracker {
    config: DebounceConfig,
    device_id: String,
    current_level: LoadShedLevel,
    last_raw_timestamp_us: Option<u64>,
    last_accepted_timestamp_us: Option<u64>,
    last_recovery_timestamp_us: Option<u64>,
    accepted_window_timestamps: VecDeque<u64>,
    history: VecDeque<OverloadRecord>,
    scope_stats: BTreeMap<CoreAudioScope, ScopeStatistics>,
    total_raw_events: u64,
    total_accepted_events: u64,
    total_suppressed_events: u64,
    total_severe_escalations: u64,
    peak_overrun_ratio_permille: u32,
    recovery_steps: u64,
}

impl CoreAudioOverloadTracker {
    pub fn new(
        device_id: impl Into<String>,
        config: DebounceConfig,
    ) -> Result<Self, OverloadSpecError> {
        let device_id = device_id.into();
        validate_device_id(&device_id)?;
        config.validate()?;
        Ok(Self {
            config,
            device_id,
            current_level: LoadShedLevel::Normal,
            last_raw_timestamp_us: None,
            last_accepted_timestamp_us: None,
            last_recovery_timestamp_us: None,
            accepted_window_timestamps: VecDeque::new(),
            history: VecDeque::new(),
            scope_stats: BTreeMap::new(),
            total_raw_events: 0,
            total_accepted_events: 0,
            total_suppressed_events: 0,
            total_severe_escalations: 0,
            peak_overrun_ratio_permille: 0,
            recovery_steps: 0,
        })
    }

    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    pub fn config(&self) -> &DebounceConfig {
        &self.config
    }

    pub fn current_level(&self) -> LoadShedLevel {
        self.current_level
    }

    pub fn recent_history(&self) -> &VecDeque<OverloadRecord> {
        &self.history
    }

    pub fn ingest(
        &mut self,
        notification: &OverloadNotification,
    ) -> Result<OverloadEvaluation, OverloadSpecError> {
        notification.validate()?;
        if notification.device_id != self.device_id {
            return Err(OverloadSpecError::DeviceMismatch {
                expected: self.device_id.clone(),
                actual: notification.device_id.clone(),
            });
        }
        if let Some(prev) = self.last_raw_timestamp_us
            && notification.timestamp_us < prev
        {
            return Err(OverloadSpecError::InvalidTimestampRegression {
                previous_us: prev,
                current_us: notification.timestamp_us,
            });
        }

        let overrun_ratio_permille = compute_overrun_ratio_permille(
            notification.callback_duration_us,
            notification.cycle_budget_us,
        )?;
        self.last_raw_timestamp_us = Some(notification.timestamp_us);
        self.prune_burst_window(notification.timestamp_us);

        let decision = match self.last_accepted_timestamp_us {
            None => DebounceDecision::AcceptedFirst,
            Some(last_accepted) => {
                let elapsed = notification.timestamp_us.saturating_sub(last_accepted);
                if elapsed >= self.config.debounce_window_us {
                    DebounceDecision::AcceptedAfterWindow
                } else if overrun_ratio_permille >= self.config.min_severe_overrun_ratio_permille {
                    DebounceDecision::AcceptedSevereEscalation
                } else {
                    DebounceDecision::SuppressedWithinWindow
                }
            }
        };

        let previous_level = self.current_level;
        self.total_raw_events = self.total_raw_events.saturating_add(1);
        if overrun_ratio_permille > self.peak_overrun_ratio_permille {
            self.peak_overrun_ratio_permille = overrun_ratio_permille;
        }

        let scope_entry = self.scope_stats.entry(notification.scope).or_default();
        scope_entry.raw_events = scope_entry.raw_events.saturating_add(1);
        scope_entry.last_timestamp_us = Some(notification.timestamp_us);
        if overrun_ratio_permille > scope_entry.max_overrun_ratio_permille {
            scope_entry.max_overrun_ratio_permille = overrun_ratio_permille;
        }

        if decision.is_accepted() {
            self.total_accepted_events = self.total_accepted_events.saturating_add(1);
            self.last_accepted_timestamp_us = Some(notification.timestamp_us);
            self.last_recovery_timestamp_us = None;
            self.accepted_window_timestamps
                .push_back(notification.timestamp_us);
            scope_entry.accepted_events = scope_entry.accepted_events.saturating_add(1);
            if decision == DebounceDecision::AcceptedSevereEscalation {
                self.total_severe_escalations = self.total_severe_escalations.saturating_add(1);
                scope_entry.severe_escalations = scope_entry.severe_escalations.saturating_add(1);
            }

            let burst_count =
                u32::try_from(self.accepted_window_timestamps.len()).unwrap_or(u32::MAX);
            let evaluated_level = evaluate_level_for_burst(burst_count, &self.config);
            if evaluated_level > self.current_level {
                self.current_level = evaluated_level;
            } else if decision == DebounceDecision::AcceptedSevereEscalation {
                self.current_level = self.current_level.step_up();
            }
        } else {
            self.total_suppressed_events = self.total_suppressed_events.saturating_add(1);
            scope_entry.suppressed_events = scope_entry.suppressed_events.saturating_add(1);
        }

        let burst_count = u32::try_from(self.accepted_window_timestamps.len()).unwrap_or(u32::MAX);
        let escalated = self.current_level > previous_level;

        if self.history.len() == self.config.max_history_len {
            self.history.pop_front();
        }
        self.history.push_back(OverloadRecord {
            timestamp_us: notification.timestamp_us,
            scope: notification.scope,
            overrun_ratio_permille,
            decision,
            resulting_level: self.current_level,
        });

        Ok(OverloadEvaluation {
            decision,
            overrun_ratio_permille,
            previous_level,
            current_level: self.current_level,
            escalated,
            burst_count,
            recommended_actions: self.current_level.recommended_actions(),
        })
    }

    pub fn poll_recovery(&mut self, now_us: u64) -> Result<RecoveryOutcome, OverloadSpecError> {
        if let Some(prev) = self.last_raw_timestamp_us
            && now_us < prev
        {
            return Err(OverloadSpecError::InvalidTimestampRegression {
                previous_us: prev,
                current_us: now_us,
            });
        }
        self.prune_burst_window(now_us);

        let previous_level = self.current_level;
        if previous_level == LoadShedLevel::Normal {
            return Ok(RecoveryOutcome {
                previous_level,
                current_level: previous_level,
                stepped_down: false,
                quiet_elapsed_us: 0,
            });
        }

        let anchor = self
            .last_recovery_timestamp_us
            .or(self.last_accepted_timestamp_us)
            .unwrap_or(now_us);
        if now_us < anchor {
            return Err(OverloadSpecError::InvalidTimestampRegression {
                previous_us: anchor,
                current_us: now_us,
            });
        }
        let quiet_elapsed_us = now_us.saturating_sub(anchor);
        if quiet_elapsed_us >= self.config.recovery_quiet_us {
            self.current_level = previous_level.step_down();
            self.last_recovery_timestamp_us = Some(now_us);
            self.recovery_steps = self.recovery_steps.saturating_add(1);
            Ok(RecoveryOutcome {
                previous_level,
                current_level: self.current_level,
                stepped_down: true,
                quiet_elapsed_us,
            })
        } else {
            Ok(RecoveryOutcome {
                previous_level,
                current_level: previous_level,
                stepped_down: false,
                quiet_elapsed_us,
            })
        }
    }

    pub fn summary(&self) -> DeviceOverloadSummary {
        let suppression_ratio_permille = if self.total_raw_events == 0 {
            0
        } else {
            let scaled = self
                .total_suppressed_events
                .saturating_mul(1_000)
                .checked_div(self.total_raw_events)
                .unwrap_or(0);
            u32::try_from(scaled).unwrap_or(1_000)
        };
        DeviceOverloadSummary {
            device_id: self.device_id.clone(),
            current_level: self.current_level,
            total_raw_events: self.total_raw_events,
            total_accepted_events: self.total_accepted_events,
            total_suppressed_events: self.total_suppressed_events,
            total_severe_escalations: self.total_severe_escalations,
            active_burst_count: u32::try_from(self.accepted_window_timestamps.len())
                .unwrap_or(u32::MAX),
            peak_overrun_ratio_permille: self.peak_overrun_ratio_permille,
            suppression_ratio_permille,
            recovery_steps: self.recovery_steps,
            scope_breakdown: self.scope_stats.clone(),
            recent_history_len: self.history.len(),
        }
    }

    pub fn reset_stats(&mut self) {
        self.current_level = LoadShedLevel::Normal;
        self.last_raw_timestamp_us = None;
        self.last_accepted_timestamp_us = None;
        self.last_recovery_timestamp_us = None;
        self.accepted_window_timestamps.clear();
        self.history.clear();
        self.scope_stats.clear();
        self.total_raw_events = 0;
        self.total_accepted_events = 0;
        self.total_suppressed_events = 0;
        self.total_severe_escalations = 0;
        self.peak_overrun_ratio_permille = 0;
        self.recovery_steps = 0;
    }

    fn prune_burst_window(&mut self, now_us: u64) {
        let cutoff = now_us.saturating_sub(self.config.burst_window_us);
        while let Some(&front) = self.accepted_window_timestamps.front() {
            if front < cutoff {
                self.accepted_window_timestamps.pop_front();
            } else {
                break;
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct OverloadRegistry {
    default_config: DebounceConfig,
    trackers: BTreeMap<String, CoreAudioOverloadTracker>,
}

impl OverloadRegistry {
    pub fn new(default_config: DebounceConfig) -> Result<Self, OverloadSpecError> {
        default_config.validate()?;
        Ok(Self {
            default_config,
            trackers: BTreeMap::new(),
        })
    }

    pub fn register_device(
        &mut self,
        device_id: impl Into<String>,
    ) -> Result<(), OverloadSpecError> {
        let device_id = device_id.into();
        if self.trackers.contains_key(&device_id) {
            return Ok(());
        }
        let tracker =
            CoreAudioOverloadTracker::new(device_id.clone(), self.default_config.clone())?;
        self.trackers.insert(device_id, tracker);
        Ok(())
    }

    pub fn ingest(
        &mut self,
        notification: &OverloadNotification,
    ) -> Result<OverloadEvaluation, OverloadSpecError> {
        notification.validate()?;
        let tracker = self
            .trackers
            .get_mut(&notification.device_id)
            .ok_or_else(|| OverloadSpecError::UnknownDevice(notification.device_id.clone()))?;
        tracker.ingest(notification)
    }

    pub fn poll_all_recoveries(
        &mut self,
        now_us: u64,
    ) -> Result<BTreeMap<String, RecoveryOutcome>, OverloadSpecError> {
        let mut outcomes = BTreeMap::new();
        for (device_id, tracker) in &mut self.trackers {
            let outcome = tracker.poll_recovery(now_us)?;
            outcomes.insert(device_id.clone(), outcome);
        }
        Ok(outcomes)
    }

    pub fn device_summary(&self, device_id: &str) -> Option<DeviceOverloadSummary> {
        self.trackers
            .get(device_id)
            .map(CoreAudioOverloadTracker::summary)
    }

    pub fn all_summaries(&self) -> BTreeMap<String, DeviceOverloadSummary> {
        self.trackers
            .iter()
            .map(|(id, tracker)| (id.clone(), tracker.summary()))
            .collect()
    }

    pub fn worst_level(&self) -> LoadShedLevel {
        self.trackers
            .values()
            .map(CoreAudioOverloadTracker::current_level)
            .max()
            .unwrap_or(LoadShedLevel::Normal)
    }

    pub fn device_ids(&self) -> BTreeSet<String> {
        self.trackers.keys().cloned().collect()
    }
}

pub fn is_overload_selector(selector: u32) -> bool {
    selector == OVERLOAD_SELECTOR_FOURCC
}

pub fn compute_cycle_budget_us(
    sample_rate_hz: u32,
    buffer_frames: u32,
) -> Result<u64, OverloadSpecError> {
    validate_sample_rate(sample_rate_hz)?;
    validate_buffer_frames(buffer_frames)?;
    let numer = u64::from(buffer_frames).saturating_mul(1_000_000);
    let denom = u64::from(sample_rate_hz);
    Ok(numer / denom)
}

pub fn compute_overrun_ratio_permille(
    duration_us: u64,
    budget_us: u64,
) -> Result<u32, OverloadSpecError> {
    if budget_us == 0 {
        return Err(OverloadSpecError::InvalidCycleBudget);
    }
    let ratio = u128::from(duration_us)
        .saturating_mul(1_000)
        .checked_div(u128::from(budget_us))
        .unwrap_or(u128::from(u32::MAX));
    Ok(u32::try_from(ratio).unwrap_or(u32::MAX))
}

pub fn evaluate_level_for_burst(burst_count: u32, config: &DebounceConfig) -> LoadShedLevel {
    if burst_count >= config.emergency_mute_threshold {
        LoadShedLevel::EmergencyMuteTail
    } else if burst_count >= config.raise_buffer_hint_threshold {
        LoadShedLevel::RaiseBufferHint
    } else if burst_count >= config.reduce_polyphony_threshold {
        LoadShedLevel::ReducePolyphony
    } else if burst_count >= config.soft_bypass_threshold {
        LoadShedLevel::SoftBypass
    } else {
        LoadShedLevel::Normal
    }
}

pub fn recommended_buffer_frames_step(current_frames: u32, level: LoadShedLevel) -> u32 {
    let clamped = current_frames.clamp(MIN_BUFFER_FRAMES, MAX_BUFFER_FRAMES);
    match level {
        LoadShedLevel::Normal | LoadShedLevel::SoftBypass => clamped,
        LoadShedLevel::ReducePolyphony => clamped.saturating_mul(2).min(MAX_BUFFER_FRAMES),
        LoadShedLevel::RaiseBufferHint | LoadShedLevel::EmergencyMuteTail => {
            clamped.saturating_mul(4).min(MAX_BUFFER_FRAMES)
        }
    }
}

fn validate_device_id(device_id: &str) -> Result<(), OverloadSpecError> {
    if device_id.trim().is_empty() {
        return Err(OverloadSpecError::InvalidDeviceId);
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), OverloadSpecError> {
    if sample_rate_hz == 0 || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(OverloadSpecError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

fn validate_buffer_frames(buffer_frames: u32) -> Result<(), OverloadSpecError> {
    if !(MIN_BUFFER_FRAMES..=MAX_BUFFER_FRAMES).contains(&buffer_frames) {
        return Err(OverloadSpecError::InvalidBufferFrames(buffer_frames));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
