use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum TouchOscError {
    EmptyClientId,
    DuplicateClient { client_id: String },
    ClientNotFound { client_id: String },
    EmptyPageName,
    EmptyAddress,
    InvalidAddressPrefix { address: String },
    InvalidFrameRate { fps: u32 },
    InvalidDeadband { value: f64 },
    InvalidEchoWindow { window_ms: u64 },
    InvalidBatchLimit { limit: usize },
    InvalidQueueCapacity { capacity: usize },
    InvalidFloatValue { address: String },
    NonMonotonicTimestamp { previous_ms: u64, current_ms: u64 },
    ControlNotRegistered { address: String },
    DuplicateControl { address: String },
    QueueFull { client_id: String, capacity: usize },
}

impl fmt::Display for TouchOscError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClientId => write!(f, "客户端标识不能为空"),
            Self::DuplicateClient { client_id } => {
                write!(f, "客户端会话已存在：{client_id}")
            }
            Self::ClientNotFound { client_id } => {
                write!(f, "未找到客户端会话：{client_id}")
            }
            Self::EmptyPageName => write!(f, "页面名称不能为空"),
            Self::EmptyAddress => write!(f, "控件地址不能为空"),
            Self::InvalidAddressPrefix { address } => {
                write!(f, "控件地址必须以斜杠开头：{address}")
            }
            Self::InvalidFrameRate { fps } => {
                write!(f, "帧率上限必须大于零：{fps}")
            }
            Self::InvalidDeadband { value } => {
                write!(f, "浮点死区阈值必须为有限非负数：{value}")
            }
            Self::InvalidEchoWindow { window_ms } => {
                write!(f, "回声抑制窗口必须大于零毫秒：{window_ms}")
            }
            Self::InvalidBatchLimit { limit } => {
                write!(f, "切页同步每帧批次上限必须大于零：{limit}")
            }
            Self::InvalidQueueCapacity { capacity } => {
                write!(f, "切页快照队列容量上限必须大于零：{capacity}")
            }
            Self::InvalidFloatValue { address } => {
                write!(f, "控件数值必须为有限浮点数：{address}")
            }
            Self::NonMonotonicTimestamp {
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "时间戳必须单调不减：上一时刻 {previous_ms}，当前 {current_ms}"
                )
            }
            Self::ControlNotRegistered { address } => {
                write!(f, "未注册的控件地址：{address}")
            }
            Self::DuplicateControl { address } => {
                write!(f, "控件地址重复注册：{address}")
            }
            Self::QueueFull {
                client_id,
                capacity,
            } => {
                write!(f, "客户端快照同步队列已满：{client_id}（上限 {capacity}）")
            }
        }
    }
}

impl std::error::Error for TouchOscError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TouchOscFeedbackConfig {
    max_fps: u32,
    default_deadband: f64,
    echo_window_ms: u64,
    snapshot_batch_limit: usize,
    max_pending_snapshot_items: usize,
}

impl TouchOscFeedbackConfig {
    pub fn new(
        max_fps: u32,
        default_deadband: f64,
        echo_window_ms: u64,
        snapshot_batch_limit: usize,
        max_pending_snapshot_items: usize,
    ) -> Result<Self, TouchOscError> {
        if max_fps == 0 {
            return Err(TouchOscError::InvalidFrameRate { fps: max_fps });
        }
        if !default_deadband.is_finite() || default_deadband < 0.0 {
            return Err(TouchOscError::InvalidDeadband {
                value: default_deadband,
            });
        }
        if echo_window_ms == 0 {
            return Err(TouchOscError::InvalidEchoWindow {
                window_ms: echo_window_ms,
            });
        }
        if snapshot_batch_limit == 0 {
            return Err(TouchOscError::InvalidBatchLimit {
                limit: snapshot_batch_limit,
            });
        }
        if max_pending_snapshot_items == 0 {
            return Err(TouchOscError::InvalidQueueCapacity {
                capacity: max_pending_snapshot_items,
            });
        }
        Ok(Self {
            max_fps,
            default_deadband,
            echo_window_ms,
            snapshot_batch_limit,
            max_pending_snapshot_items,
        })
    }

    pub fn balanced() -> Self {
        Self {
            max_fps: 30,
            default_deadband: 0.001,
            echo_window_ms: 80,
            snapshot_batch_limit: 16,
            max_pending_snapshot_items: 256,
        }
    }

    pub fn max_fps(&self) -> u32 {
        self.max_fps
    }

    pub fn default_deadband(&self) -> f64 {
        self.default_deadband
    }

    pub fn echo_window_ms(&self) -> u64 {
        self.echo_window_ms
    }

    pub fn snapshot_batch_limit(&self) -> usize {
        self.snapshot_batch_limit
    }

    pub fn max_pending_snapshot_items(&self) -> usize {
        self.max_pending_snapshot_items
    }

    pub fn min_frame_interval_ms(&self) -> u64 {
        1000u64.div_ceil(u64::from(self.max_fps))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscControlSpec {
    pub address: String,
    pub page: String,
    pub deadband: Option<f64>,
    pub force_discrete: bool,
}

impl OscControlSpec {
    pub fn new(
        address: String,
        page: String,
        deadband: Option<f64>,
        force_discrete: bool,
    ) -> Result<Self, TouchOscError> {
        validate_address(&address)?;
        validate_page(&page)?;
        if let Some(value) = deadband
            && (!value.is_finite() || value < 0.0)
        {
            return Err(TouchOscError::InvalidDeadband { value });
        }
        Ok(Self {
            address,
            page,
            deadband,
            force_discrete,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ControlValue {
    Float(f64),
    Int(i64),
    Toggle(bool),
    Text(String),
}

impl ControlValue {
    pub fn validate(&self, address: &str) -> Result<(), TouchOscError> {
        if let Self::Float(v) = self
            && !v.is_finite()
        {
            return Err(TouchOscError::InvalidFloatValue {
                address: address.to_string(),
            });
        }
        Ok(())
    }

    pub fn exceeds_deadband(&self, previous: &Self, deadband: f64) -> bool {
        match (self, previous) {
            (Self::Float(curr), Self::Float(prev)) => (curr - prev).abs() > deadband,
            (Self::Int(curr), Self::Int(prev)) => curr != prev,
            (Self::Toggle(curr), Self::Toggle(prev)) => curr != prev,
            (Self::Text(curr), Self::Text(prev)) => curr != prev,
            _ => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackReason {
    DeltaUpdate,
    PageSnapshot,
    EchoReleaseSync,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutboundFeedback {
    pub client_id: String,
    pub page: String,
    pub address: String,
    pub value: ControlValue,
    pub timestamp_ms: u64,
    pub reason: FeedbackReason,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeedbackStats {
    pub sent_delta: u64,
    pub sent_snapshot: u64,
    pub sent_echo_release: u64,
    pub filtered_by_page: u64,
    pub suppressed_by_echo: u64,
    pub suppressed_by_deadband: u64,
    pub throttled_by_rate_limit: u64,
    pub queued_snapshots: u64,
}

#[derive(Debug, Clone)]
struct EchoLock {
    expires_at_ms: u64,
    active_touch: bool,
}

#[derive(Debug, Clone)]
struct SnapshotEntry {
    address: String,
    page: String,
}

#[derive(Debug, Clone)]
struct ClientSession {
    active_pages: BTreeSet<String>,
    last_sent_values: BTreeMap<String, ControlValue>,
    last_sent_at_ms: BTreeMap<String, u64>,
    echo_locks: BTreeMap<String, EchoLock>,
    snapshot_queue: VecDeque<SnapshotEntry>,
    snapshot_dedup: BTreeSet<String>,
}

impl ClientSession {
    fn new(active_pages: BTreeSet<String>) -> Self {
        Self {
            active_pages,
            last_sent_values: BTreeMap::new(),
            last_sent_at_ms: BTreeMap::new(),
            echo_locks: BTreeMap::new(),
            snapshot_queue: VecDeque::new(),
            snapshot_dedup: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TouchOscFeedbackEngine {
    config: TouchOscFeedbackConfig,
    controls: BTreeMap<String, OscControlSpec>,
    page_controls: BTreeMap<String, BTreeSet<String>>,
    authoritative_values: BTreeMap<String, ControlValue>,
    clients: BTreeMap<String, ClientSession>,
    last_timestamp_ms: Option<u64>,
    stats: FeedbackStats,
}

impl TouchOscFeedbackEngine {
    pub fn new(config: TouchOscFeedbackConfig) -> Self {
        Self {
            config,
            controls: BTreeMap::new(),
            page_controls: BTreeMap::new(),
            authoritative_values: BTreeMap::new(),
            clients: BTreeMap::new(),
            last_timestamp_ms: None,
            stats: FeedbackStats::default(),
        }
    }

    pub fn config(&self) -> &TouchOscFeedbackConfig {
        &self.config
    }

    pub fn stats(&self) -> &FeedbackStats {
        &self.stats
    }

    pub fn client_count(&self) -> usize {
        self.clients.len()
    }

    pub fn control_count(&self) -> usize {
        self.controls.len()
    }

    pub fn authoritative_value(&self, address: &str) -> Option<&ControlValue> {
        self.authoritative_values.get(address)
    }

    pub fn client_active_pages(&self, client_id: &str) -> Result<&BTreeSet<String>, TouchOscError> {
        self.clients
            .get(client_id)
            .map(|session| &session.active_pages)
            .ok_or_else(|| TouchOscError::ClientNotFound {
                client_id: client_id.to_string(),
            })
    }

    pub fn pending_snapshot_len(&self, client_id: &str) -> Result<usize, TouchOscError> {
        self.clients
            .get(client_id)
            .map(|session| session.snapshot_queue.len())
            .ok_or_else(|| TouchOscError::ClientNotFound {
                client_id: client_id.to_string(),
            })
    }

    pub fn register_control(
        &mut self,
        spec: OscControlSpec,
        initial: ControlValue,
    ) -> Result<(), TouchOscError> {
        validate_address(&spec.address)?;
        validate_page(&spec.page)?;
        initial.validate(&spec.address)?;
        if self.controls.contains_key(&spec.address) {
            return Err(TouchOscError::DuplicateControl {
                address: spec.address,
            });
        }
        let address = spec.address.clone();
        let page = spec.page.clone();
        self.controls.insert(address.clone(), spec);
        self.page_controls
            .entry(page)
            .or_default()
            .insert(address.clone());
        self.authoritative_values.insert(address, initial);
        Ok(())
    }

    pub fn register_client(
        &mut self,
        client_id: &str,
        initial_pages: BTreeSet<String>,
    ) -> Result<usize, TouchOscError> {
        validate_client_id(client_id)?;
        for page in &initial_pages {
            validate_page(page)?;
        }
        if self.clients.contains_key(client_id) {
            return Err(TouchOscError::DuplicateClient {
                client_id: client_id.to_string(),
            });
        }
        let mut session = ClientSession::new(initial_pages.clone());
        let enqueued = enqueue_pages_for_session(
            client_id,
            &mut session,
            &self.page_controls,
            initial_pages.iter(),
            self.config.max_pending_snapshot_items,
        )?;
        self.clients.insert(client_id.to_string(), session);
        self.stats.queued_snapshots = self.stats.queued_snapshots.saturating_add(enqueued as u64);
        Ok(enqueued)
    }

    pub fn unregister_client(&mut self, client_id: &str) -> Result<(), TouchOscError> {
        if self.clients.remove(client_id).is_none() {
            return Err(TouchOscError::ClientNotFound {
                client_id: client_id.to_string(),
            });
        }
        Ok(())
    }

    pub fn set_client_pages(
        &mut self,
        client_id: &str,
        pages: BTreeSet<String>,
        now_ms: u64,
    ) -> Result<usize, TouchOscError> {
        self.advance_timestamp(now_ms)?;
        for page in &pages {
            validate_page(page)?;
        }
        let session =
            self.clients
                .get_mut(client_id)
                .ok_or_else(|| TouchOscError::ClientNotFound {
                    client_id: client_id.to_string(),
                })?;

        let added_pages: BTreeSet<String> =
            pages.difference(&session.active_pages).cloned().collect();

        session.snapshot_queue.retain(|entry| {
            if pages.contains(&entry.page) {
                true
            } else {
                session.snapshot_dedup.remove(&entry.address);
                false
            }
        });

        session.active_pages = pages;

        let enqueued = enqueue_pages_for_session(
            client_id,
            session,
            &self.page_controls,
            added_pages.iter(),
            self.config.max_pending_snapshot_items,
        )?;
        self.stats.queued_snapshots = self.stats.queued_snapshots.saturating_add(enqueued as u64);
        Ok(enqueued)
    }

    pub fn receive_client_input(
        &mut self,
        client_id: &str,
        address: &str,
        value: ControlValue,
        now_ms: u64,
        is_touch_end: bool,
    ) -> Result<(), TouchOscError> {
        self.advance_timestamp(now_ms)?;
        if !self.controls.contains_key(address) {
            return Err(TouchOscError::ControlNotRegistered {
                address: address.to_string(),
            });
        }
        value.validate(address)?;
        let session =
            self.clients
                .get_mut(client_id)
                .ok_or_else(|| TouchOscError::ClientNotFound {
                    client_id: client_id.to_string(),
                })?;

        let expires_at_ms = now_ms.saturating_add(self.config.echo_window_ms);
        session.echo_locks.insert(
            address.to_string(),
            EchoLock {
                expires_at_ms,
                active_touch: !is_touch_end,
            },
        );
        session
            .last_sent_values
            .insert(address.to_string(), value.clone());
        self.authoritative_values.insert(address.to_string(), value);
        Ok(())
    }

    pub fn publish_host_state(
        &mut self,
        address: &str,
        value: ControlValue,
        now_ms: u64,
    ) -> Result<Vec<OutboundFeedback>, TouchOscError> {
        self.advance_timestamp(now_ms)?;
        let spec = self
            .controls
            .get(address)
            .ok_or_else(|| TouchOscError::ControlNotRegistered {
                address: address.to_string(),
            })?
            .clone();
        value.validate(address)?;
        self.authoritative_values
            .insert(address.to_string(), value.clone());

        let effective_deadband = if spec.force_discrete {
            0.0
        } else {
            spec.deadband.unwrap_or(self.config.default_deadband)
        };
        let min_interval_ms = self.config.min_frame_interval_ms();
        let mut outbound = Vec::new();

        for (client_id, session) in &mut self.clients {
            if !session.active_pages.contains(&spec.page) {
                self.stats.filtered_by_page = self.stats.filtered_by_page.saturating_add(1);
                continue;
            }

            if let Some(lock) = session.echo_locks.get(address) {
                if lock.active_touch || now_ms < lock.expires_at_ms {
                    self.stats.suppressed_by_echo = self.stats.suppressed_by_echo.saturating_add(1);
                    continue;
                }
                session.echo_locks.remove(address);
            }

            if let Some(prev) = session.last_sent_values.get(address)
                && !value.exceeds_deadband(prev, effective_deadband)
            {
                self.stats.suppressed_by_deadband =
                    self.stats.suppressed_by_deadband.saturating_add(1);
                continue;
            }

            if let Some(last_ms) = session.last_sent_at_ms.get(address)
                && now_ms.saturating_sub(*last_ms) < min_interval_ms
            {
                self.stats.throttled_by_rate_limit =
                    self.stats.throttled_by_rate_limit.saturating_add(1);
                continue;
            }

            session
                .last_sent_values
                .insert(address.to_string(), value.clone());
            session.last_sent_at_ms.insert(address.to_string(), now_ms);
            self.stats.sent_delta = self.stats.sent_delta.saturating_add(1);
            outbound.push(OutboundFeedback {
                client_id: client_id.clone(),
                page: spec.page.clone(),
                address: address.to_string(),
                value: value.clone(),
                timestamp_ms: now_ms,
                reason: FeedbackReason::DeltaUpdate,
            });
        }

        Ok(outbound)
    }

    pub fn flush_echo_expired(
        &mut self,
        now_ms: u64,
    ) -> Result<Vec<OutboundFeedback>, TouchOscError> {
        self.advance_timestamp(now_ms)?;
        let mut outbound = Vec::new();

        for (client_id, session) in &mut self.clients {
            let expired_addresses: Vec<String> = session
                .echo_locks
                .iter()
                .filter_map(|(addr, lock)| {
                    if !lock.active_touch && now_ms >= lock.expires_at_ms {
                        Some(addr.clone())
                    } else {
                        None
                    }
                })
                .collect();

            for address in expired_addresses {
                session.echo_locks.remove(&address);
                let Some(spec) = self.controls.get(&address) else {
                    continue;
                };
                if !session.active_pages.contains(&spec.page) {
                    continue;
                }
                let Some(auth_value) = self.authoritative_values.get(&address) else {
                    continue;
                };
                let effective_deadband = if spec.force_discrete {
                    0.0
                } else {
                    spec.deadband.unwrap_or(self.config.default_deadband)
                };
                let needs_sync = match session.last_sent_values.get(&address) {
                    Some(prev) => auth_value.exceeds_deadband(prev, effective_deadband),
                    None => true,
                };
                if needs_sync {
                    session
                        .last_sent_values
                        .insert(address.clone(), auth_value.clone());
                    session.last_sent_at_ms.insert(address.clone(), now_ms);
                    self.stats.sent_echo_release = self.stats.sent_echo_release.saturating_add(1);
                    outbound.push(OutboundFeedback {
                        client_id: client_id.clone(),
                        page: spec.page.clone(),
                        address,
                        value: auth_value.clone(),
                        timestamp_ms: now_ms,
                        reason: FeedbackReason::EchoReleaseSync,
                    });
                }
            }
        }

        Ok(outbound)
    }

    pub fn drain_snapshot_queue(
        &mut self,
        now_ms: u64,
    ) -> Result<Vec<OutboundFeedback>, TouchOscError> {
        self.advance_timestamp(now_ms)?;
        let batch_limit = self.config.snapshot_batch_limit;
        let mut outbound = Vec::new();

        for (client_id, session) in &mut self.clients {
            let mut sent_for_client = 0usize;
            while sent_for_client < batch_limit {
                let Some(entry) = session.snapshot_queue.pop_front() else {
                    break;
                };
                session.snapshot_dedup.remove(&entry.address);
                if !session.active_pages.contains(&entry.page) {
                    continue;
                }
                let Some(value) = self.authoritative_values.get(&entry.address) else {
                    continue;
                };
                session
                    .last_sent_values
                    .insert(entry.address.clone(), value.clone());
                session
                    .last_sent_at_ms
                    .insert(entry.address.clone(), now_ms);
                self.stats.sent_snapshot = self.stats.sent_snapshot.saturating_add(1);
                sent_for_client += 1;
                outbound.push(OutboundFeedback {
                    client_id: client_id.clone(),
                    page: entry.page,
                    address: entry.address,
                    value: value.clone(),
                    timestamp_ms: now_ms,
                    reason: FeedbackReason::PageSnapshot,
                });
            }
        }

        Ok(outbound)
    }

    fn advance_timestamp(&mut self, now_ms: u64) -> Result<(), TouchOscError> {
        if let Some(previous_ms) = self.last_timestamp_ms
            && now_ms < previous_ms
        {
            return Err(TouchOscError::NonMonotonicTimestamp {
                previous_ms,
                current_ms: now_ms,
            });
        }
        self.last_timestamp_ms = Some(now_ms);
        Ok(())
    }
}

fn validate_client_id(client_id: &str) -> Result<(), TouchOscError> {
    if client_id.trim().is_empty() {
        return Err(TouchOscError::EmptyClientId);
    }
    Ok(())
}

fn validate_page(page: &str) -> Result<(), TouchOscError> {
    if page.trim().is_empty() {
        return Err(TouchOscError::EmptyPageName);
    }
    Ok(())
}

fn validate_address(address: &str) -> Result<(), TouchOscError> {
    if address.trim().is_empty() {
        return Err(TouchOscError::EmptyAddress);
    }
    if !address.starts_with('/') {
        return Err(TouchOscError::InvalidAddressPrefix {
            address: address.to_string(),
        });
    }
    Ok(())
}

fn enqueue_pages_for_session<'a>(
    client_id: &str,
    session: &mut ClientSession,
    page_controls: &BTreeMap<String, BTreeSet<String>>,
    pages: impl Iterator<Item = &'a String>,
    capacity: usize,
) -> Result<usize, TouchOscError> {
    let mut enqueued = 0usize;
    for page in pages {
        let Some(addresses) = page_controls.get(page) else {
            continue;
        };
        for address in addresses {
            if session.snapshot_dedup.contains(address) {
                continue;
            }
            if session.snapshot_queue.len() >= capacity {
                return Err(TouchOscError::QueueFull {
                    client_id: client_id.to_string(),
                    capacity,
                });
            }
            session.snapshot_dedup.insert(address.clone());
            session.snapshot_queue.push_back(SnapshotEntry {
                address: address.clone(),
                page: page.clone(),
            });
            enqueued += 1;
        }
    }
    Ok(enqueued)
}

#[cfg(test)]
mod tests;
