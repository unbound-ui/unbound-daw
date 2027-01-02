use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuPropertyId {
    StreamFormat,
    ParameterList,
    ParameterInfo,
    PresentPreset,
    Latency,
    TailTime,
    BypassEffect,
    ParameterValue,
    FactoryPresets,
    CocoaUiInfo,
    Custom(u32),
}

impl AuPropertyId {
    pub fn raw_code(self) -> u32 {
        match self {
            Self::StreamFormat => 8,
            Self::ParameterList => 3,
            Self::ParameterInfo => 4,
            Self::PresentPreset => 36,
            Self::Latency => 12,
            Self::TailTime => 20,
            Self::BypassEffect => 21,
            Self::ParameterValue => 35,
            Self::FactoryPresets => 24,
            Self::CocoaUiInfo => 31,
            Self::Custom(code) => code,
        }
    }

    pub fn from_raw_code(code: u32) -> Self {
        match code {
            3 => Self::ParameterList,
            4 => Self::ParameterInfo,
            8 => Self::StreamFormat,
            12 => Self::Latency,
            20 => Self::TailTime,
            21 => Self::BypassEffect,
            24 => Self::FactoryPresets,
            31 => Self::CocoaUiInfo,
            35 => Self::ParameterValue,
            36 => Self::PresentPreset,
            other => Self::Custom(other),
        }
    }

    pub fn default_priority(self) -> PropertyPriority {
        match self {
            Self::StreamFormat | Self::ParameterList | Self::Latency => PropertyPriority::Critical,
            Self::ParameterInfo
            | Self::PresentPreset
            | Self::BypassEffect
            | Self::FactoryPresets
            | Self::CocoaUiInfo => PropertyPriority::Normal,
            Self::TailTime | Self::ParameterValue | Self::Custom(_) => PropertyPriority::Low,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StreamFormat => "音频流格式",
            Self::ParameterList => "参数列表",
            Self::ParameterInfo => "参数信息",
            Self::PresentPreset => "当前预设",
            Self::Latency => "处理延迟",
            Self::TailTime => "尾音时长",
            Self::BypassEffect => "旁路状态",
            Self::ParameterValue => "参数数值",
            Self::FactoryPresets => "出厂预设表",
            Self::CocoaUiInfo => "界面视图信息",
            Self::Custom(_) => "自定义属性",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuPropertyScope {
    Global,
    Input,
    Output,
    Group,
    Part,
    Note,
    Layer,
    LayerItem,
}

impl AuPropertyScope {
    pub fn raw_scope(self) -> u32 {
        match self {
            Self::Global => 0,
            Self::Input => 1,
            Self::Output => 2,
            Self::Group => 3,
            Self::Part => 4,
            Self::Note => 5,
            Self::Layer => 6,
            Self::LayerItem => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AuPropertyKey {
    pub property_id: AuPropertyId,
    pub scope: AuPropertyScope,
    pub element: u32,
}

impl AuPropertyKey {
    pub fn new(property_id: AuPropertyId, scope: AuPropertyScope, element: u32) -> Self {
        Self {
            property_id,
            scope,
            element,
        }
    }

    pub fn global(property_id: AuPropertyId) -> Self {
        Self::new(property_id, AuPropertyScope::Global, 0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CallbackThreadContext {
    AudioRenderThread,
    MainUiThread,
    BackgroundWorker,
    Unknown,
}

impl CallbackThreadContext {
    pub fn is_realtime(self) -> bool {
        matches!(self, Self::AudioRenderThread)
    }

    pub fn is_main(self) -> bool {
        matches!(self, Self::MainUiThread)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DispatchPolicy {
    MainThreadDeferred,
    CoalesceLatestOnly,
    ImmediateIfMainElseDefer,
    DropOnAudioThread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PropertyPriority {
    Low = 0,
    Normal = 1,
    Critical = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListenerLifecycleState {
    Unregistered,
    Active,
    Paused,
    Detaching,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThrottleConfig {
    pub min_interval_us: u64,
    pub max_coalesce_window_us: u64,
    pub max_pending_events: usize,
    pub max_batch_per_tick: usize,
    pub burst_threshold: u32,
}

impl Default for ThrottleConfig {
    fn default() -> Self {
        Self {
            min_interval_us: 16_000,
            max_coalesce_window_us: 100_000,
            max_pending_events: 128,
            max_batch_per_tick: 16,
            burst_threshold: 8,
        }
    }
}

impl ThrottleConfig {
    pub fn validate(&self) -> Result<(), AuPropertyListenerError> {
        if self.min_interval_us == 0 {
            return Err(AuPropertyListenerError::InvalidConfig(
                "最小节流间隔必须大于 0 微秒".to_string(),
            ));
        }
        if self.max_coalesce_window_us < self.min_interval_us {
            return Err(AuPropertyListenerError::InvalidConfig(
                "最大合并窗口不能小于最小节流间隔".to_string(),
            ));
        }
        if self.max_pending_events == 0 {
            return Err(AuPropertyListenerError::InvalidConfig(
                "待派发队列上限必须大于 0".to_string(),
            ));
        }
        if self.max_batch_per_tick == 0 {
            return Err(AuPropertyListenerError::InvalidConfig(
                "主线程单帧派发批量必须大于 0".to_string(),
            ));
        }
        if self.max_batch_per_tick > self.max_pending_events {
            return Err(AuPropertyListenerError::InvalidConfig(
                "单帧派发批量不能大于待派发队列上限".to_string(),
            ));
        }
        if self.burst_threshold < 2 {
            return Err(AuPropertyListenerError::InvalidConfig(
                "突发风暴告警阈值必须至少为 2".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertySubscription {
    pub key: AuPropertyKey,
    pub priority: PropertyPriority,
    pub policy: DispatchPolicy,
    pub state: ListenerLifecycleState,
    pub revision: u64,
    pub min_interval_override_us: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyNotificationEvent {
    pub key: AuPropertyKey,
    pub source_thread: CallbackThreadContext,
    pub timestamp_us: u64,
    pub sequence: u64,
    pub value_hint: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntakeOutcome {
    EnqueuedNew,
    Coalesced,
    DispatchNowOnMain,
    DroppedQueueFull,
    DroppedPolicy,
    IgnoredPaused,
    IgnoredUnregistered,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchedNotification {
    pub key: AuPropertyKey,
    pub priority: PropertyPriority,
    pub first_timestamp_us: u64,
    pub last_timestamp_us: u64,
    pub hit_count: u32,
    pub source_thread: CallbackThreadContext,
    pub forced_by_max_window: bool,
    pub dispatched_at_us: u64,
    pub revision: u64,
    pub last_value_hint: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrainReport {
    pub dispatched: Vec<DispatchedNotification>,
    pub deferred_by_throttle: usize,
    pub deferred_by_batch_cap: usize,
    pub remaining_pending: usize,
    pub storm_keys: BTreeSet<AuPropertyKey>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PropertyListenerStats {
    pub total_received: u64,
    pub total_coalesced: u64,
    pub total_dispatched: u64,
    pub total_immediate_main: u64,
    pub total_dropped_full: u64,
    pub total_dropped_policy: u64,
    pub total_ignored: u64,
    pub max_observed_burst: u32,
    pub active_subscriptions: usize,
    pub pending_keys: usize,
    pub per_property_dispatched: BTreeMap<AuPropertyKey, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuPropertyListenerError {
    InvalidConfig(String),
    AlreadyRegistered(AuPropertyKey),
    NotRegistered(AuPropertyKey),
    InvalidStateTransition {
        key: AuPropertyKey,
        from: ListenerLifecycleState,
        to: ListenerLifecycleState,
    },
    TimestampRegression {
        previous_us: u64,
        incoming_us: u64,
    },
}

impl fmt::Display for AuPropertyListenerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "属性监听器节流配置无效：{}", msg),
            Self::AlreadyRegistered(key) => write!(
                f,
                "属性监听器已存在，禁止重复注册：{}（作用域 {}，元素 {}）",
                key.property_id.label_zh(),
                key.scope.raw_scope(),
                key.element
            ),
            Self::NotRegistered(key) => write!(
                f,
                "未找到已注册的属性监听器：{}（作用域 {}，元素 {}）",
                key.property_id.label_zh(),
                key.scope.raw_scope(),
                key.element
            ),
            Self::InvalidStateTransition { key, from, to } => write!(
                f,
                "属性监听器状态转换非法：{} 不允许从 {:?} 切换至 {:?}",
                key.property_id.label_zh(),
                from,
                to
            ),
            Self::TimestampRegression {
                previous_us,
                incoming_us,
            } => write!(
                f,
                "属性变更时间戳发生回退：上一时刻 {} 微秒，当前输入 {} 微秒",
                previous_us, incoming_us
            ),
        }
    }
}

impl std::error::Error for AuPropertyListenerError {}

#[derive(Debug, Clone)]
struct PendingSlot {
    key: AuPropertyKey,
    priority: PropertyPriority,
    first_timestamp_us: u64,
    last_timestamp_us: u64,
    hit_count: u32,
    source_thread: CallbackThreadContext,
    revision: u64,
    last_value_hint: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct AuPropertyListenerRegistry {
    config: ThrottleConfig,
    subscriptions: BTreeMap<AuPropertyKey, PropertySubscription>,
    pending: BTreeMap<AuPropertyKey, PendingSlot>,
    last_dispatched_us: BTreeMap<AuPropertyKey, u64>,
    last_seen_timestamp_us: Option<u64>,
    next_revision: u64,
    stats: PropertyListenerStats,
}

impl AuPropertyListenerRegistry {
    pub fn new(config: ThrottleConfig) -> Result<Self, AuPropertyListenerError> {
        config.validate()?;
        Ok(Self {
            config,
            subscriptions: BTreeMap::new(),
            pending: BTreeMap::new(),
            last_dispatched_us: BTreeMap::new(),
            last_seen_timestamp_us: None,
            next_revision: 1,
            stats: PropertyListenerStats::default(),
        })
    }

    pub fn config(&self) -> &ThrottleConfig {
        &self.config
    }

    pub fn register_listener(
        &mut self,
        key: AuPropertyKey,
        policy: DispatchPolicy,
        priority_override: Option<PropertyPriority>,
        min_interval_override_us: Option<u64>,
    ) -> Result<u64, AuPropertyListenerError> {
        if let Some(existing) = self.subscriptions.get(&key)
            && matches!(
                existing.state,
                ListenerLifecycleState::Active | ListenerLifecycleState::Paused
            )
        {
            return Err(AuPropertyListenerError::AlreadyRegistered(key));
        }

        if let Some(interval) = min_interval_override_us {
            if interval == 0 {
                return Err(AuPropertyListenerError::InvalidConfig(
                    "单属性自定义最小节流间隔必须大于 0 微秒".to_string(),
                ));
            }
            if interval > self.config.max_coalesce_window_us {
                return Err(AuPropertyListenerError::InvalidConfig(
                    "单属性自定义最小节流间隔不能大于全局最大合并窗口".to_string(),
                ));
            }
        }

        let revision = self.next_revision;
        self.next_revision = self.next_revision.saturating_add(1);
        let priority = priority_override.unwrap_or_else(|| key.property_id.default_priority());

        let subscription = PropertySubscription {
            key,
            priority,
            policy,
            state: ListenerLifecycleState::Active,
            revision,
            min_interval_override_us,
        };
        self.subscriptions.insert(key, subscription);
        self.refresh_gauge_stats();
        Ok(revision)
    }

    pub fn pause_listener(&mut self, key: AuPropertyKey) -> Result<(), AuPropertyListenerError> {
        let sub = self
            .subscriptions
            .get_mut(&key)
            .ok_or(AuPropertyListenerError::NotRegistered(key))?;
        if sub.state != ListenerLifecycleState::Active {
            return Err(AuPropertyListenerError::InvalidStateTransition {
                key,
                from: sub.state,
                to: ListenerLifecycleState::Paused,
            });
        }
        sub.state = ListenerLifecycleState::Paused;
        self.refresh_gauge_stats();
        Ok(())
    }

    pub fn resume_listener(&mut self, key: AuPropertyKey) -> Result<(), AuPropertyListenerError> {
        let sub = self
            .subscriptions
            .get_mut(&key)
            .ok_or(AuPropertyListenerError::NotRegistered(key))?;
        if sub.state != ListenerLifecycleState::Paused {
            return Err(AuPropertyListenerError::InvalidStateTransition {
                key,
                from: sub.state,
                to: ListenerLifecycleState::Active,
            });
        }
        sub.state = ListenerLifecycleState::Active;
        self.refresh_gauge_stats();
        Ok(())
    }

    pub fn unregister_listener(
        &mut self,
        key: AuPropertyKey,
    ) -> Result<(), AuPropertyListenerError> {
        let sub = self
            .subscriptions
            .get_mut(&key)
            .ok_or(AuPropertyListenerError::NotRegistered(key))?;
        if matches!(
            sub.state,
            ListenerLifecycleState::Removed | ListenerLifecycleState::Unregistered
        ) {
            return Err(AuPropertyListenerError::NotRegistered(key));
        }
        sub.state = ListenerLifecycleState::Detaching;
        self.pending.remove(&key);
        self.last_dispatched_us.remove(&key);
        sub.state = ListenerLifecycleState::Removed;
        self.refresh_gauge_stats();
        Ok(())
    }

    pub fn detach_all(&mut self) {
        for sub in self.subscriptions.values_mut() {
            if matches!(
                sub.state,
                ListenerLifecycleState::Active | ListenerLifecycleState::Paused
            ) {
                sub.state = ListenerLifecycleState::Detaching;
                sub.state = ListenerLifecycleState::Removed;
            }
        }
        self.pending.clear();
        self.last_dispatched_us.clear();
        self.refresh_gauge_stats();
    }

    pub fn subscription(&self, key: AuPropertyKey) -> Option<&PropertySubscription> {
        self.subscriptions.get(&key)
    }

    pub fn ingest_event(
        &mut self,
        event: PropertyNotificationEvent,
    ) -> Result<IntakeOutcome, AuPropertyListenerError> {
        if let Some(prev) = self.last_seen_timestamp_us
            && event.timestamp_us < prev
        {
            return Err(AuPropertyListenerError::TimestampRegression {
                previous_us: prev,
                incoming_us: event.timestamp_us,
            });
        }
        self.last_seen_timestamp_us = Some(event.timestamp_us);
        self.stats.total_received = self.stats.total_received.saturating_add(1);

        let Some(sub) = self.subscriptions.get(&event.key).cloned() else {
            self.stats.total_ignored = self.stats.total_ignored.saturating_add(1);
            return Ok(IntakeOutcome::IgnoredUnregistered);
        };

        match sub.state {
            ListenerLifecycleState::Paused => {
                self.stats.total_ignored = self.stats.total_ignored.saturating_add(1);
                return Ok(IntakeOutcome::IgnoredPaused);
            }
            ListenerLifecycleState::Active => {}
            ListenerLifecycleState::Unregistered
            | ListenerLifecycleState::Detaching
            | ListenerLifecycleState::Removed => {
                self.stats.total_ignored = self.stats.total_ignored.saturating_add(1);
                return Ok(IntakeOutcome::IgnoredUnregistered);
            }
        }

        if sub.policy == DispatchPolicy::DropOnAudioThread && event.source_thread.is_realtime() {
            self.stats.total_dropped_policy = self.stats.total_dropped_policy.saturating_add(1);
            return Ok(IntakeOutcome::DroppedPolicy);
        }

        if sub.policy == DispatchPolicy::ImmediateIfMainElseDefer && event.source_thread.is_main() {
            self.pending.remove(&event.key);
            self.last_dispatched_us
                .insert(event.key, event.timestamp_us);
            self.stats.total_dispatched = self.stats.total_dispatched.saturating_add(1);
            self.stats.total_immediate_main = self.stats.total_immediate_main.saturating_add(1);
            let counter = self
                .stats
                .per_property_dispatched
                .entry(event.key)
                .or_insert(0);
            *counter = counter.saturating_add(1);
            self.refresh_gauge_stats();
            return Ok(IntakeOutcome::DispatchNowOnMain);
        }

        if let Some(slot) = self.pending.get_mut(&event.key) {
            slot.last_timestamp_us = event.timestamp_us;
            slot.hit_count = slot.hit_count.saturating_add(1);
            slot.source_thread = event.source_thread;
            slot.revision = sub.revision;
            if event.value_hint.is_some() || sub.policy == DispatchPolicy::CoalesceLatestOnly {
                slot.last_value_hint = event.value_hint;
            }
            self.stats.total_coalesced = self.stats.total_coalesced.saturating_add(1);
            if slot.hit_count > self.stats.max_observed_burst {
                self.stats.max_observed_burst = slot.hit_count;
            }
            self.refresh_gauge_stats();
            return Ok(IntakeOutcome::Coalesced);
        }

        if self.pending.len() >= self.config.max_pending_events {
            self.stats.total_dropped_full = self.stats.total_dropped_full.saturating_add(1);
            return Ok(IntakeOutcome::DroppedQueueFull);
        }

        let slot = PendingSlot {
            key: event.key,
            priority: sub.priority,
            first_timestamp_us: event.timestamp_us,
            last_timestamp_us: event.timestamp_us,
            hit_count: 1,
            source_thread: event.source_thread,
            revision: sub.revision,
            last_value_hint: event.value_hint,
        };
        if slot.hit_count > self.stats.max_observed_burst {
            self.stats.max_observed_burst = slot.hit_count;
        }
        self.pending.insert(event.key, slot);
        self.refresh_gauge_stats();
        Ok(IntakeOutcome::EnqueuedNew)
    }

    pub fn drain_main_thread(
        &mut self,
        now_us: u64,
        caller_thread: CallbackThreadContext,
    ) -> Result<DrainReport, AuPropertyListenerError> {
        if !caller_thread.is_main() {
            return Err(AuPropertyListenerError::InvalidConfig(
                "仅允许在主 UI 线程执行属性变更派发排空".to_string(),
            ));
        }
        if let Some(prev) = self.last_seen_timestamp_us
            && now_us < prev
        {
            return Err(AuPropertyListenerError::TimestampRegression {
                previous_us: prev,
                incoming_us: now_us,
            });
        }
        self.last_seen_timestamp_us = Some(now_us);

        let mut ready: Vec<(PendingSlot, bool)> = Vec::new();
        let mut deferred_by_throttle: usize = 0;
        let mut storm_keys: BTreeSet<AuPropertyKey> = BTreeSet::new();

        for slot in self.pending.values() {
            let Some(sub) = self.subscriptions.get(&slot.key) else {
                continue;
            };
            if sub.state != ListenerLifecycleState::Active {
                continue;
            }
            if slot.hit_count >= self.config.burst_threshold {
                storm_keys.insert(slot.key);
            }
            let min_interval = sub
                .min_interval_override_us
                .unwrap_or(self.config.min_interval_us);
            let forced_by_max_window = now_us.saturating_sub(slot.first_timestamp_us)
                >= self.config.max_coalesce_window_us;
            let interval_elapsed = match self.last_dispatched_us.get(&slot.key) {
                Some(last_us) => now_us.saturating_sub(*last_us) >= min_interval,
                None => true,
            };

            if interval_elapsed || forced_by_max_window {
                ready.push((slot.clone(), forced_by_max_window));
            } else {
                deferred_by_throttle = deferred_by_throttle.saturating_add(1);
            }
        }

        ready.sort_by(|(a, _), (b, _)| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| a.first_timestamp_us.cmp(&b.first_timestamp_us))
                .then_with(|| a.key.cmp(&b.key))
        });

        let total_ready = ready.len();
        let take_count = total_ready.min(self.config.max_batch_per_tick);
        let deferred_by_batch_cap = total_ready.saturating_sub(take_count);

        let mut dispatched: Vec<DispatchedNotification> = Vec::with_capacity(take_count);
        for (slot, forced_by_max_window) in ready.into_iter().take(take_count) {
            self.pending.remove(&slot.key);
            self.last_dispatched_us.insert(slot.key, now_us);
            self.stats.total_dispatched = self.stats.total_dispatched.saturating_add(1);
            let counter = self
                .stats
                .per_property_dispatched
                .entry(slot.key)
                .or_insert(0);
            *counter = counter.saturating_add(1);
            dispatched.push(DispatchedNotification {
                key: slot.key,
                priority: slot.priority,
                first_timestamp_us: slot.first_timestamp_us,
                last_timestamp_us: slot.last_timestamp_us,
                hit_count: slot.hit_count,
                source_thread: slot.source_thread,
                forced_by_max_window,
                dispatched_at_us: now_us,
                revision: slot.revision,
                last_value_hint: slot.last_value_hint,
            });
        }

        self.refresh_gauge_stats();
        Ok(DrainReport {
            dispatched,
            deferred_by_throttle,
            deferred_by_batch_cap,
            remaining_pending: self.pending.len(),
            storm_keys,
        })
    }

    pub fn stats(&self) -> &PropertyListenerStats {
        &self.stats
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    fn refresh_gauge_stats(&mut self) {
        self.stats.active_subscriptions = self
            .subscriptions
            .values()
            .filter(|sub| sub.state == ListenerLifecycleState::Active)
            .count();
        self.stats.pending_keys = self.pending.len();
    }
}

#[cfg(test)]
mod tests;
