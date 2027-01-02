use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuScope {
    Global,
    Input,
    Output,
    Group,
    Part,
    Note,
    Layer,
    LayerItem,
}

impl AuScope {
    pub fn as_code(self) -> u32 {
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
pub enum AuPropertyId {
    Latency,
    TailTime,
    StreamFormat,
    ParameterList,
    ParameterInfo,
    PresetList,
    PresentPreset,
    FactoryPresets,
    BypassEffect,
    ElementCount,
    MaximumFramesPerSlice,
    SupportedNumChannels,
    Custom(u32),
}

impl AuPropertyId {
    pub fn requires_latency_recompute(self) -> bool {
        matches!(
            self,
            Self::Latency | Self::StreamFormat | Self::BypassEffect
        )
    }

    pub fn is_ui_bound(self) -> bool {
        matches!(
            self,
            Self::ParameterList
                | Self::ParameterInfo
                | Self::PresetList
                | Self::PresentPreset
                | Self::FactoryPresets
        )
    }

    pub fn raw_id(self) -> u32 {
        match self {
            Self::Latency => 23,
            Self::TailTime => 20,
            Self::StreamFormat => 8,
            Self::ParameterList => 3,
            Self::ParameterInfo => 4,
            Self::PresetList => 11,
            Self::PresentPreset => 36,
            Self::FactoryPresets => 24,
            Self::BypassEffect => 21,
            Self::ElementCount => 11_001,
            Self::MaximumFramesPerSlice => 14,
            Self::SupportedNumChannels => 13,
            Self::Custom(id) => id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DispatchThread {
    AudioRenderThread,
    MainUiThread,
    WorkerRecomputeThread,
    HostCallbackThread,
}

impl DispatchThread {
    pub fn is_realtime(self) -> bool {
        matches!(self, Self::AudioRenderThread)
    }

    pub fn allows_heap_allocation(self) -> bool {
        !self.is_realtime()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ListenerKey {
    pub unit_instance_id: u64,
    pub property_id: AuPropertyId,
    pub scope: AuScope,
    pub element: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenerRegistration {
    pub id: u64,
    pub key: ListenerKey,
    pub callback_tag: String,
    pub preferred_thread: DispatchThread,
    pub coalesce_window_ms: u32,
    pub enabled: bool,
    pub registered_seq: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PropertyChangeEvent {
    pub seq: u64,
    pub unit_instance_id: u64,
    pub property_id: AuPropertyId,
    pub scope: AuScope,
    pub element: u32,
    pub source_thread: DispatchThread,
    pub timestamp_us: u64,
    pub payload_version: u64,
    pub reported_latency_seconds: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecomputePlan {
    pub unit_instance_id: u64,
    pub property_id: AuPropertyId,
    pub previous_latency_samples: u32,
    pub new_latency_samples: u32,
    pub delta_samples: i64,
    pub sample_rate_hz: u32,
    pub requires_pdc_rebuild: bool,
    pub requires_graph_mute_fade: bool,
    pub target_thread: DispatchThread,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedDispatch {
    pub listener_id: u64,
    pub event_seq: u64,
    pub unit_instance_id: u64,
    pub property_id: AuPropertyId,
    pub scope: AuScope,
    pub element: u32,
    pub target_thread: DispatchThread,
    pub coalesced_count: u64,
    pub deadline_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngestOutcome {
    pub enqueued_dispatches: usize,
    pub coalesced_dispatches: usize,
    pub rerouted_from_realtime: usize,
    pub recompute_plan: Option<RecomputePlan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenerAuditSnapshot {
    pub total_listeners: usize,
    pub active_listeners: usize,
    pub tracked_units: usize,
    pub pending_dispatches: usize,
    pub total_ingested_events: u64,
    pub total_coalesced_events: u64,
    pub total_rerouted_events: u64,
    pub max_cached_latency_samples: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuPropertyListenerPolicy {
    pub max_listeners_per_unit: usize,
    pub max_pending_events: usize,
    pub max_coalesce_window_ms: u32,
    pub min_latency_delta_samples: u32,
    pub mute_fade_threshold_samples: u32,
    pub max_latency_seconds: f64,
    pub require_main_thread_for_ui_properties: bool,
}

impl AuPropertyListenerPolicy {
    pub fn recommended() -> Self {
        Self {
            max_listeners_per_unit: 64,
            max_pending_events: 1024,
            max_coalesce_window_ms: 250,
            min_latency_delta_samples: 1,
            mute_fade_threshold_samples: 64,
            max_latency_seconds: 10.0,
            require_main_thread_for_ui_properties: true,
        }
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if self.max_listeners_per_unit == 0 {
            return Err(SpecError::InvalidPolicy(
                "单实例最大监听器数量必须大于零".to_string(),
            ));
        }
        if self.max_pending_events == 0 {
            return Err(SpecError::InvalidPolicy(
                "待派发事件队列容量必须大于零".to_string(),
            ));
        }
        if self.max_coalesce_window_ms > 5_000 {
            return Err(SpecError::InvalidCoalesceWindow {
                actual_ms: self.max_coalesce_window_ms,
                limit_ms: 5_000,
            });
        }
        if !self.max_latency_seconds.is_finite() || self.max_latency_seconds <= 0.0 {
            return Err(SpecError::InvalidLatencyValue(
                "最大延迟上限必须为正有限浮点数".to_string(),
            ));
        }
        if self.mute_fade_threshold_samples == 0 {
            return Err(SpecError::InvalidPolicy(
                "淡入淡出静音阈值必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    InvalidPolicy(String),
    InvalidUnitId,
    InvalidCallbackTag,
    InvalidSampleRate {
        actual_hz: u32,
    },
    InvalidLatencyValue(String),
    InvalidCoalesceWindow {
        actual_ms: u32,
        limit_ms: u32,
    },
    RealtimeDispatchForbidden {
        property_raw_id: u32,
    },
    DuplicateListener {
        listener_id: u64,
    },
    ListenerNotFound {
        listener_id: u64,
    },
    UnitCapacityExceeded {
        unit_instance_id: u64,
        limit: usize,
    },
    QueueOverflow {
        limit: usize,
    },
    EventSequenceRegression {
        unit_instance_id: u64,
        expected_after: u64,
        actual: u64,
    },
    StalePayloadVersion {
        unit_instance_id: u64,
        property_raw_id: u32,
        expected_at_least: u64,
        actual: u64,
    },
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "监听器策略无效：{msg}"),
            Self::InvalidUnitId => write!(f, "插件实例编号必须大于零"),
            Self::InvalidCallbackTag => write!(f, "回调标识不能为空或包含空白"),
            Self::InvalidSampleRate { actual_hz } => {
                write!(f, "采样率超出有效范围：{actual_hz} 赫兹")
            }
            Self::InvalidLatencyValue(msg) => write!(f, "延迟数值非法：{msg}"),
            Self::InvalidCoalesceWindow {
                actual_ms,
                limit_ms,
            } => write!(
                f,
                "事件合并窗口 {actual_ms} 毫秒超过策略上限 {limit_ms} 毫秒"
            ),
            Self::RealtimeDispatchForbidden { property_raw_id } => {
                write!(f, "属性 {property_raw_id} 禁止直接在实时音频渲染线程上派发")
            }
            Self::DuplicateListener { listener_id } => {
                write!(f, "监听器回调已重复注册，现有编号为 {listener_id}")
            }
            Self::ListenerNotFound { listener_id } => {
                write!(f, "未找到编号为 {listener_id} 的监听器")
            }
            Self::UnitCapacityExceeded {
                unit_instance_id,
                limit,
            } => write!(
                f,
                "插件实例 {unit_instance_id} 的监听器数量已达上限 {limit}"
            ),
            Self::QueueOverflow { limit } => {
                write!(f, "线程安全派发队列已满，上限为 {limit}")
            }
            Self::EventSequenceRegression {
                unit_instance_id,
                expected_after,
                actual,
            } => write!(
                f,
                "插件实例 {unit_instance_id} 的事件序号回退：实际 {actual}，必须大于 {expected_after}"
            ),
            Self::StalePayloadVersion {
                unit_instance_id,
                property_raw_id,
                expected_at_least,
                actual,
            } => write!(
                f,
                "插件实例 {unit_instance_id} 属性 {property_raw_id} 的载荷版本过期：实际 {actual}，期望不小于 {expected_at_least}"
            ),
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Debug, Clone)]
pub struct AuPropertyListenerRegistry {
    policy: AuPropertyListenerPolicy,
    next_listener_id: u64,
    next_registration_seq: u64,
    listeners_by_id: BTreeMap<u64, ListenerRegistration>,
    listener_ids_by_key: BTreeMap<ListenerKey, BTreeSet<u64>>,
    listener_ids_by_unit: BTreeMap<u64, BTreeSet<u64>>,
    last_event_seq_by_unit: BTreeMap<u64, u64>,
    last_payload_version: BTreeMap<ListenerKey, u64>,
    cached_latency_samples: BTreeMap<u64, u32>,
    pending_by_listener: BTreeMap<u64, QueuedDispatch>,
    total_ingested_events: u64,
    total_coalesced_events: u64,
    total_rerouted_events: u64,
}

impl AuPropertyListenerRegistry {
    pub fn new(policy: AuPropertyListenerPolicy) -> Result<Self, SpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            next_listener_id: 1,
            next_registration_seq: 1,
            listeners_by_id: BTreeMap::new(),
            listener_ids_by_key: BTreeMap::new(),
            listener_ids_by_unit: BTreeMap::new(),
            last_event_seq_by_unit: BTreeMap::new(),
            last_payload_version: BTreeMap::new(),
            cached_latency_samples: BTreeMap::new(),
            pending_by_listener: BTreeMap::new(),
            total_ingested_events: 0,
            total_coalesced_events: 0,
            total_rerouted_events: 0,
        })
    }

    pub fn policy(&self) -> &AuPropertyListenerPolicy {
        &self.policy
    }

    pub fn register(
        &mut self,
        unit_instance_id: u64,
        property_id: AuPropertyId,
        scope: AuScope,
        element: u32,
        callback_tag: &str,
        preferred_thread: DispatchThread,
        coalesce_window_ms: u32,
    ) -> Result<u64, SpecError> {
        if unit_instance_id == 0 {
            return Err(SpecError::InvalidUnitId);
        }
        let trimmed = callback_tag.trim();
        if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
            return Err(SpecError::InvalidCallbackTag);
        }
        if coalesce_window_ms > self.policy.max_coalesce_window_ms {
            return Err(SpecError::InvalidCoalesceWindow {
                actual_ms: coalesce_window_ms,
                limit_ms: self.policy.max_coalesce_window_ms,
            });
        }
        if preferred_thread.is_realtime() {
            return Err(SpecError::RealtimeDispatchForbidden {
                property_raw_id: property_id.raw_id(),
            });
        }
        let key = ListenerKey {
            unit_instance_id,
            property_id,
            scope,
            element,
        };
        if let Some(existing_ids) = self.listener_ids_by_key.get(&key) {
            for existing_id in existing_ids {
                if let Some(existing) = self.listeners_by_id.get(existing_id)
                    && existing.callback_tag == trimmed
                {
                    return Err(SpecError::DuplicateListener {
                        listener_id: *existing_id,
                    });
                }
            }
        }
        let current_unit_count = self
            .listener_ids_by_unit
            .get(&unit_instance_id)
            .map_or(0, BTreeSet::len);
        if current_unit_count >= self.policy.max_listeners_per_unit {
            return Err(SpecError::UnitCapacityExceeded {
                unit_instance_id,
                limit: self.policy.max_listeners_per_unit,
            });
        }

        let resolved_thread =
            if self.policy.require_main_thread_for_ui_properties && property_id.is_ui_bound() {
                DispatchThread::MainUiThread
            } else {
                preferred_thread
            };

        let id = self.next_listener_id;
        self.next_listener_id = self.next_listener_id.saturating_add(1);
        let registered_seq = self.next_registration_seq;
        self.next_registration_seq = self.next_registration_seq.saturating_add(1);

        let registration = ListenerRegistration {
            id,
            key: key.clone(),
            callback_tag: trimmed.to_string(),
            preferred_thread: resolved_thread,
            coalesce_window_ms,
            enabled: true,
            registered_seq,
        };

        self.listeners_by_id.insert(id, registration);
        self.listener_ids_by_key.entry(key).or_default().insert(id);
        self.listener_ids_by_unit
            .entry(unit_instance_id)
            .or_default()
            .insert(id);
        Ok(id)
    }

    pub fn unregister(&mut self, listener_id: u64) -> Result<ListenerRegistration, SpecError> {
        let removed = self
            .listeners_by_id
            .remove(&listener_id)
            .ok_or(SpecError::ListenerNotFound { listener_id })?;

        if let Some(ids) = self.listener_ids_by_key.get_mut(&removed.key) {
            ids.remove(&listener_id);
            if ids.is_empty() {
                self.listener_ids_by_key.remove(&removed.key);
            }
        }
        if let Some(ids) = self
            .listener_ids_by_unit
            .get_mut(&removed.key.unit_instance_id)
        {
            ids.remove(&listener_id);
            if ids.is_empty() {
                self.listener_ids_by_unit
                    .remove(&removed.key.unit_instance_id);
            }
        }
        self.pending_by_listener.remove(&listener_id);
        Ok(removed)
    }

    pub fn set_listener_enabled(
        &mut self,
        listener_id: u64,
        enabled: bool,
    ) -> Result<(), SpecError> {
        let entry = self
            .listeners_by_id
            .get_mut(&listener_id)
            .ok_or(SpecError::ListenerNotFound { listener_id })?;
        entry.enabled = enabled;
        if !enabled {
            self.pending_by_listener.remove(&listener_id);
        }
        Ok(())
    }

    pub fn get_listener(&self, listener_id: u64) -> Option<&ListenerRegistration> {
        self.listeners_by_id.get(&listener_id)
    }

    pub fn listeners_for(&self, key: &ListenerKey) -> Vec<&ListenerRegistration> {
        let mut out = Vec::new();
        if let Some(ids) = self.listener_ids_by_key.get(key) {
            for id in ids {
                if let Some(reg) = self.listeners_by_id.get(id) {
                    out.push(reg);
                }
            }
        }
        out
    }

    pub fn recalculate_latency(
        &mut self,
        unit_instance_id: u64,
        property_id: AuPropertyId,
        reported_latency_seconds: f64,
        sample_rate_hz: f64,
    ) -> Result<RecomputePlan, SpecError> {
        if unit_instance_id == 0 {
            return Err(SpecError::InvalidUnitId);
        }
        if !sample_rate_hz.is_finite() || !(8_000.0..=384_000.0).contains(&sample_rate_hz) {
            let actual_hz = if sample_rate_hz.is_finite() && sample_rate_hz >= 0.0 {
                sample_rate_hz.round() as u32
            } else {
                0
            };
            return Err(SpecError::InvalidSampleRate { actual_hz });
        }
        if !reported_latency_seconds.is_finite() || reported_latency_seconds < 0.0 {
            return Err(SpecError::InvalidLatencyValue(
                "延迟秒数必须为非负有限浮点数".to_string(),
            ));
        }
        if reported_latency_seconds > self.policy.max_latency_seconds {
            return Err(SpecError::InvalidLatencyValue(
                "延迟秒数超过策略允许的最大值".to_string(),
            ));
        }

        let new_latency_samples = (reported_latency_seconds * sample_rate_hz).round() as u32;
        let previous_latency_samples = self
            .cached_latency_samples
            .get(&unit_instance_id)
            .copied()
            .unwrap_or(0);
        let delta_samples = i64::from(new_latency_samples) - i64::from(previous_latency_samples);
        let abs_delta = delta_samples.unsigned_abs() as u32;

        self.cached_latency_samples
            .insert(unit_instance_id, new_latency_samples);

        Ok(RecomputePlan {
            unit_instance_id,
            property_id,
            previous_latency_samples,
            new_latency_samples,
            delta_samples,
            sample_rate_hz: sample_rate_hz.round() as u32,
            requires_pdc_rebuild: abs_delta >= self.policy.min_latency_delta_samples,
            requires_graph_mute_fade: abs_delta >= self.policy.mute_fade_threshold_samples,
            target_thread: DispatchThread::WorkerRecomputeThread,
        })
    }

    pub fn ingest_event(
        &mut self,
        event: PropertyChangeEvent,
        sample_rate_hz: f64,
    ) -> Result<IngestOutcome, SpecError> {
        if event.unit_instance_id == 0 {
            return Err(SpecError::InvalidUnitId);
        }
        if let Some(last_seq) = self.last_event_seq_by_unit.get(&event.unit_instance_id)
            && event.seq <= *last_seq
        {
            return Err(SpecError::EventSequenceRegression {
                unit_instance_id: event.unit_instance_id,
                expected_after: *last_seq,
                actual: event.seq,
            });
        }

        let key = ListenerKey {
            unit_instance_id: event.unit_instance_id,
            property_id: event.property_id,
            scope: event.scope,
            element: event.element,
        };
        if let Some(last_ver) = self.last_payload_version.get(&key)
            && event.payload_version < *last_ver
        {
            return Err(SpecError::StalePayloadVersion {
                unit_instance_id: event.unit_instance_id,
                property_raw_id: event.property_id.raw_id(),
                expected_at_least: *last_ver,
                actual: event.payload_version,
            });
        }

        let recompute_plan = if let Some(latency_secs) = event.reported_latency_seconds {
            if event.property_id.requires_latency_recompute() {
                Some(self.recalculate_latency(
                    event.unit_instance_id,
                    event.property_id,
                    latency_secs,
                    sample_rate_hz,
                )?)
            } else {
                None
            }
        } else {
            None
        };

        self.last_event_seq_by_unit
            .insert(event.unit_instance_id, event.seq);
        self.last_payload_version
            .insert(key.clone(), event.payload_version);
        self.total_ingested_events = self.total_ingested_events.saturating_add(1);

        let matching_ids: Vec<u64> = self
            .listener_ids_by_key
            .get(&key)
            .map(|ids| ids.iter().copied().collect())
            .unwrap_or_default();

        let mut enqueued_dispatches = 0usize;
        let mut coalesced_dispatches = 0usize;
        let mut rerouted_from_realtime = 0usize;

        for listener_id in matching_ids {
            let Some(reg) = self.listeners_by_id.get(&listener_id) else {
                continue;
            };
            if !reg.enabled {
                continue;
            }

            let target_thread = if event.source_thread.is_realtime() {
                rerouted_from_realtime = rerouted_from_realtime.saturating_add(1);
                self.total_rerouted_events = self.total_rerouted_events.saturating_add(1);
                if reg.key.property_id.is_ui_bound() {
                    DispatchThread::MainUiThread
                } else {
                    reg.preferred_thread
                }
            } else {
                reg.preferred_thread
            };

            let window_us = u64::from(reg.coalesce_window_ms).saturating_mul(1_000);
            let deadline_us = event.timestamp_us.saturating_add(window_us);

            if let Some(existing) = self.pending_by_listener.get_mut(&listener_id) {
                existing.event_seq = event.seq;
                existing.target_thread = target_thread;
                existing.coalesced_count = existing.coalesced_count.saturating_add(1);
                existing.deadline_us = existing.deadline_us.min(deadline_us);
                coalesced_dispatches = coalesced_dispatches.saturating_add(1);
                self.total_coalesced_events = self.total_coalesced_events.saturating_add(1);
            } else {
                if self.pending_by_listener.len() >= self.policy.max_pending_events {
                    return Err(SpecError::QueueOverflow {
                        limit: self.policy.max_pending_events,
                    });
                }
                self.pending_by_listener.insert(
                    listener_id,
                    QueuedDispatch {
                        listener_id,
                        event_seq: event.seq,
                        unit_instance_id: event.unit_instance_id,
                        property_id: event.property_id,
                        scope: event.scope,
                        element: event.element,
                        target_thread,
                        coalesced_count: 1,
                        deadline_us,
                    },
                );
                enqueued_dispatches = enqueued_dispatches.saturating_add(1);
            }
        }

        Ok(IngestOutcome {
            enqueued_dispatches,
            coalesced_dispatches,
            rerouted_from_realtime,
            recompute_plan,
        })
    }

    pub fn drain_dispatch_for_thread(
        &mut self,
        thread: DispatchThread,
        now_us: u64,
    ) -> Vec<QueuedDispatch> {
        let ready_ids: Vec<u64> = self
            .pending_by_listener
            .iter()
            .filter(|(_, item)| item.target_thread == thread && item.deadline_us <= now_us)
            .map(|(id, _)| *id)
            .collect();

        let mut drained = Vec::with_capacity(ready_ids.len());
        for id in ready_ids {
            if let Some(item) = self.pending_by_listener.remove(&id) {
                drained.push(item);
            }
        }
        drained
    }

    pub fn cached_latency_samples(&self, unit_instance_id: u64) -> Option<u32> {
        self.cached_latency_samples.get(&unit_instance_id).copied()
    }

    pub fn audit_snapshot(&self) -> ListenerAuditSnapshot {
        let active_listeners = self
            .listeners_by_id
            .values()
            .filter(|reg| reg.enabled)
            .count();
        let max_cached_latency_samples = self
            .cached_latency_samples
            .values()
            .copied()
            .max()
            .unwrap_or(0);
        ListenerAuditSnapshot {
            total_listeners: self.listeners_by_id.len(),
            active_listeners,
            tracked_units: self.listener_ids_by_unit.len(),
            pending_dispatches: self.pending_by_listener.len(),
            total_ingested_events: self.total_ingested_events,
            total_coalesced_events: self.total_coalesced_events,
            total_rerouted_events: self.total_rerouted_events,
            max_cached_latency_samples,
        }
    }
}

#[cfg(test)]
mod tests;
