use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIDI_CHANNEL_COUNT: usize = 16;
const MIDI_MAX_CHANNEL: u8 = 15;
const MIDI_MAX_DATA_BYTE: u8 = 127;
const ALL_CHANNELS_MASK: u16 = 0xFFFF;
const DEFAULT_MAX_HOPS: u8 = 2;
const DEFAULT_ECHO_WINDOW_US: u64 = 25_000;
const DEFAULT_STORM_WINDOW_US: u64 = 100_000;
const DEFAULT_MAX_EVENTS_PER_WINDOW: u32 = 256;
const DEFAULT_MAX_ECHO_HITS_BEFORE_TRIP: u32 = 8;
const DEFAULT_COOLDOWN_US: u64 = 1_000_000;
const DEFAULT_HALF_OPEN_PROBE_LIMIT: u32 = 16;
const MAX_POLICY_HOPS: u8 = 16;
const MIN_WINDOW_US: u64 = 1_000;
const MAX_WINDOW_US: u64 = 10_000_000;
const MIN_COOLDOWN_US: u64 = 10_000;
const CC_SUSTAIN_PEDAL: u8 = 64;
const CC_ALL_SOUND_OFF: u8 = 120;
const CC_ALL_NOTES_OFF: u8 = 123;
const MAX_TRACKED_ECHO_KEYS: usize = 4_096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiPortId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannelMask(u16);

impl MidiChannelMask {
    pub fn all() -> Self {
        Self(ALL_CHANNELS_MASK)
    }

    pub fn none() -> Self {
        Self(0)
    }

    pub fn from_raw(bits: u16) -> Self {
        Self(bits)
    }

    pub fn from_channels(channels: &[u8]) -> Result<Self, MidiThruGuardError> {
        let mut bits = 0_u16;
        for &channel in channels {
            if channel > MIDI_MAX_CHANNEL {
                return Err(MidiThruGuardError::InvalidChannel { channel });
            }
            bits |= 1_u16 << channel;
        }
        Ok(Self(bits))
    }

    pub fn bits(self) -> u16 {
        self.0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn allows(self, channel: u8) -> bool {
        if channel > MIDI_MAX_CHANNEL {
            return false;
        }
        (self.0 & (1_u16 << channel)) != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiMessageKind {
    NoteOn,
    NoteOff,
    PolyPressure,
    ControlChange,
    ProgramChange,
    ChannelPressure,
    PitchBend,
    SysEx,
    SystemRealtime,
}

impl MidiMessageKind {
    pub fn is_channel_voice(self) -> bool {
        !matches!(self, Self::SysEx | Self::SystemRealtime)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiThruMessage {
    pub source_port: MidiPortId,
    pub target_port: MidiPortId,
    pub channel: u8,
    pub kind: MidiMessageKind,
    pub data1: u8,
    pub data2: u8,
    pub timestamp_us: u64,
    pub hop_count: u8,
    pub origin_tag: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MessageCategoryFilter {
    pub allow_notes: bool,
    pub allow_control_change: bool,
    pub allow_program_change: bool,
    pub allow_pressure: bool,
    pub allow_pitch_bend: bool,
    pub allow_sysex: bool,
    pub allow_system_realtime: bool,
}

impl Default for MessageCategoryFilter {
    fn default() -> Self {
        Self {
            allow_notes: true,
            allow_control_change: true,
            allow_program_change: true,
            allow_pressure: true,
            allow_pitch_bend: true,
            allow_sysex: false,
            allow_system_realtime: false,
        }
    }
}

impl MessageCategoryFilter {
    pub fn allows(self, kind: MidiMessageKind) -> bool {
        match kind {
            MidiMessageKind::NoteOn | MidiMessageKind::NoteOff => self.allow_notes,
            MidiMessageKind::ControlChange => self.allow_control_change,
            MidiMessageKind::ProgramChange => self.allow_program_change,
            MidiMessageKind::PolyPressure | MidiMessageKind::ChannelPressure => self.allow_pressure,
            MidiMessageKind::PitchBend => self.allow_pitch_bend,
            MidiMessageKind::SysEx => self.allow_sysex,
            MidiMessageKind::SystemRealtime => self.allow_system_realtime,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelRemapMode {
    PassThrough,
    ForceChannel { target_channel: u8 },
    RemapTable { map: [u8; MIDI_CHANNEL_COUNT] },
}

impl ChannelRemapMode {
    pub fn apply(self, channel: u8) -> Result<u8, MidiThruGuardError> {
        if channel > MIDI_MAX_CHANNEL {
            return Err(MidiThruGuardError::InvalidChannel { channel });
        }
        match self {
            Self::PassThrough => Ok(channel),
            Self::ForceChannel { target_channel } => {
                if target_channel > MIDI_MAX_CHANNEL {
                    return Err(MidiThruGuardError::InvalidChannel {
                        channel: target_channel,
                    });
                }
                Ok(target_channel)
            }
            Self::RemapTable { map } => {
                let mapped = map[usize::from(channel)];
                if mapped > MIDI_MAX_CHANNEL {
                    return Err(MidiThruGuardError::InvalidChannel { channel: mapped });
                }
                Ok(mapped)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiThruRouteRule {
    pub route_id: u32,
    pub source_port: MidiPortId,
    pub target_port: MidiPortId,
    pub channel_mask: MidiChannelMask,
    pub category_filter: MessageCategoryFilter,
    pub remap_mode: ChannelRemapMode,
    pub enabled: bool,
    pub block_self_port_loop: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopGuardPolicy {
    pub max_hops: u8,
    pub echo_window_us: u64,
    pub storm_window_us: u64,
    pub max_events_per_window: u32,
    pub max_echo_hits_before_trip: u32,
    pub cooldown_us: u64,
    pub half_open_probe_limit: u32,
}

impl Default for LoopGuardPolicy {
    fn default() -> Self {
        Self {
            max_hops: DEFAULT_MAX_HOPS,
            echo_window_us: DEFAULT_ECHO_WINDOW_US,
            storm_window_us: DEFAULT_STORM_WINDOW_US,
            max_events_per_window: DEFAULT_MAX_EVENTS_PER_WINDOW,
            max_echo_hits_before_trip: DEFAULT_MAX_ECHO_HITS_BEFORE_TRIP,
            cooldown_us: DEFAULT_COOLDOWN_US,
            half_open_probe_limit: DEFAULT_HALF_OPEN_PROBE_LIMIT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TripReason {
    SelfPortLoop,
    HopLimitExceeded,
    EchoSignatureBurst,
    RateStormExceeded,
    ManualPanic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakerState {
    Closed,
    Open {
        tripped_at_us: u64,
        reason: TripReason,
    },
    HalfOpen {
        probe_since_us: u64,
        clean_events: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterDropReason {
    NoMatchingRoute,
    RouteDisabled,
    ChannelBlocked,
    CategoryBlocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopDropReason {
    SelfPortFeedback,
    HopCountExceeded,
    DuplicateEchoSignature,
    RateStormLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThruDecision {
    Forward {
        route_id: u32,
        target_port: MidiPortId,
        output_channel: u8,
        next_hop_count: u8,
        assigned_origin_tag: u64,
    },
    DroppedFiltered {
        route_id: u32,
        reason: FilterDropReason,
    },
    DroppedLoopGuard {
        route_id: u32,
        reason: LoopDropReason,
    },
    DroppedBreakerOpen {
        route_id: u32,
        state: BreakerState,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PanicAction {
    pub port: MidiPortId,
    pub channel: u8,
    pub control_number: u8,
    pub value: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThruGuardStats {
    pub total_received: u64,
    pub total_forwarded: u64,
    pub dropped_filtered: u64,
    pub dropped_self_loop: u64,
    pub dropped_hop_limit: u64,
    pub dropped_echo: u64,
    pub dropped_rate_storm: u64,
    pub dropped_breaker_open: u64,
    pub breaker_trips: u64,
    pub breaker_recoveries: u64,
    pub panic_all_notes_off_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiThruGuardError {
    InvalidChannel { channel: u8 },
    InvalidDataByte { field: &'static str, value: u8 },
    DuplicateRouteId { route_id: u32 },
    InvalidPolicy { detail: &'static str },
    RouteNotFound { route_id: u32 },
    ChannelMaskEmpty { route_id: u32 },
    ClockRegression { previous_us: u64, current_us: u64 },
}

impl fmt::Display for MidiThruGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道编号越界：{channel}（合法范围为 0..=15）")
            }
            Self::InvalidDataByte { field, value } => {
                write!(
                    f,
                    "MIDI 数据字节越界：{field}={value}（合法范围为 0..=127）"
                )
            }
            Self::DuplicateRouteId { route_id } => {
                write!(f, "软直通路由编号重复：{route_id}")
            }
            Self::InvalidPolicy { detail } => {
                write!(f, "回环熔断策略无效：{detail}")
            }
            Self::RouteNotFound { route_id } => {
                write!(f, "未找到软直通路由：{route_id}")
            }
            Self::ChannelMaskEmpty { route_id } => {
                write!(
                    f,
                    "软直通路由 {route_id} 的通道掩码为空，至少需要启用一个通道"
                )
            }
            Self::ClockRegression {
                previous_us,
                current_us,
            } => {
                write!(
                    f,
                    "时间戳发生回退：上一事件 {previous_us} 微秒，当前事件 {current_us} 微秒"
                )
            }
        }
    }
}

impl Error for MidiThruGuardError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct EchoKey {
    route_id: u32,
    source_port: u32,
    target_port: u32,
    channel: u8,
    kind_code: u8,
    data1: u8,
    data2: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RouteRuntimeState {
    breaker: BreakerState,
    window_start_us: u64,
    window_event_count: u32,
    consecutive_echo_hits: u32,
}

impl RouteRuntimeState {
    fn initial() -> Self {
        Self {
            breaker: BreakerState::Closed,
            window_start_us: 0,
            window_event_count: 0,
            consecutive_echo_hits: 0,
        }
    }
}

pub fn validate_policy(policy: &LoopGuardPolicy) -> Result<(), MidiThruGuardError> {
    if policy.max_hops == 0 || policy.max_hops > MAX_POLICY_HOPS {
        return Err(MidiThruGuardError::InvalidPolicy {
            detail: "最大跳数必须在 1..=16 范围内",
        });
    }
    if policy.echo_window_us < MIN_WINDOW_US || policy.echo_window_us > MAX_WINDOW_US {
        return Err(MidiThruGuardError::InvalidPolicy {
            detail: "回声去重窗口必须在 1000..=10000000 微秒范围内",
        });
    }
    if policy.storm_window_us < MIN_WINDOW_US || policy.storm_window_us > MAX_WINDOW_US {
        return Err(MidiThruGuardError::InvalidPolicy {
            detail: "风暴统计窗口必须在 1000..=10000000 微秒范围内",
        });
    }
    if policy.max_events_per_window == 0 {
        return Err(MidiThruGuardError::InvalidPolicy {
            detail: "单窗口事件上限必须大于 0",
        });
    }
    if policy.max_echo_hits_before_trip == 0 {
        return Err(MidiThruGuardError::InvalidPolicy {
            detail: "回声熔断阈值必须大于 0",
        });
    }
    if policy.cooldown_us < MIN_COOLDOWN_US {
        return Err(MidiThruGuardError::InvalidPolicy {
            detail: "熔断冷却时间不能低于 10000 微秒",
        });
    }
    if policy.half_open_probe_limit == 0 {
        return Err(MidiThruGuardError::InvalidPolicy {
            detail: "半开探测恢复阈值必须大于 0",
        });
    }
    Ok(())
}

pub fn validate_route(rule: &MidiThruRouteRule) -> Result<(), MidiThruGuardError> {
    if rule.channel_mask.is_empty() {
        return Err(MidiThruGuardError::ChannelMaskEmpty {
            route_id: rule.route_id,
        });
    }
    match rule.remap_mode {
        ChannelRemapMode::PassThrough => Ok(()),
        ChannelRemapMode::ForceChannel { target_channel } => {
            if target_channel > MIDI_MAX_CHANNEL {
                return Err(MidiThruGuardError::InvalidChannel {
                    channel: target_channel,
                });
            }
            Ok(())
        }
        ChannelRemapMode::RemapTable { map } => {
            for mapped in map {
                if mapped > MIDI_MAX_CHANNEL {
                    return Err(MidiThruGuardError::InvalidChannel { channel: mapped });
                }
            }
            Ok(())
        }
    }
}

pub fn validate_message(msg: &MidiThruMessage) -> Result<(), MidiThruGuardError> {
    if msg.kind.is_channel_voice() && msg.channel > MIDI_MAX_CHANNEL {
        return Err(MidiThruGuardError::InvalidChannel {
            channel: msg.channel,
        });
    }
    if msg.data1 > MIDI_MAX_DATA_BYTE {
        return Err(MidiThruGuardError::InvalidDataByte {
            field: "data1",
            value: msg.data1,
        });
    }
    if msg.data2 > MIDI_MAX_DATA_BYTE {
        return Err(MidiThruGuardError::InvalidDataByte {
            field: "data2",
            value: msg.data2,
        });
    }
    Ok(())
}

fn kind_to_code(kind: MidiMessageKind) -> u8 {
    match kind {
        MidiMessageKind::NoteOn => 1,
        MidiMessageKind::NoteOff => 2,
        MidiMessageKind::PolyPressure => 3,
        MidiMessageKind::ControlChange => 4,
        MidiMessageKind::ProgramChange => 5,
        MidiMessageKind::ChannelPressure => 6,
        MidiMessageKind::PitchBend => 7,
        MidiMessageKind::SysEx => 8,
        MidiMessageKind::SystemRealtime => 9,
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn build_channel_reset_actions(port: MidiPortId, mask: MidiChannelMask) -> Vec<PanicAction> {
    let mut actions = Vec::new();
    for ch in 0..=MIDI_MAX_CHANNEL {
        if mask.allows(ch) {
            actions.push(PanicAction {
                port,
                channel: ch,
                control_number: CC_SUSTAIN_PEDAL,
                value: 0,
            });
            actions.push(PanicAction {
                port,
                channel: ch,
                control_number: CC_ALL_NOTES_OFF,
                value: 0,
            });
            actions.push(PanicAction {
                port,
                channel: ch,
                control_number: CC_ALL_SOUND_OFF,
                value: 0,
            });
        }
    }
    actions
}

pub struct MidiThruGuardEngine {
    policy: LoopGuardPolicy,
    routes: BTreeMap<u32, MidiThruRouteRule>,
    runtime: BTreeMap<u32, RouteRuntimeState>,
    echo_seen_us: BTreeMap<EchoKey, u64>,
    issued_origin_tags: BTreeSet<u64>,
    last_timestamp_us: Option<u64>,
    seq: u64,
    stats: ThruGuardStats,
}

impl MidiThruGuardEngine {
    pub fn new(policy: LoopGuardPolicy) -> Result<Self, MidiThruGuardError> {
        validate_policy(&policy)?;
        Ok(Self {
            policy,
            routes: BTreeMap::new(),
            runtime: BTreeMap::new(),
            echo_seen_us: BTreeMap::new(),
            issued_origin_tags: BTreeSet::new(),
            last_timestamp_us: None,
            seq: 0,
            stats: ThruGuardStats::default(),
        })
    }

    pub fn policy(&self) -> LoopGuardPolicy {
        self.policy
    }

    pub fn route_count(&self) -> usize {
        self.routes.len()
    }

    pub fn stats(&self) -> &ThruGuardStats {
        &self.stats
    }

    pub fn add_route(&mut self, rule: MidiThruRouteRule) -> Result<(), MidiThruGuardError> {
        validate_route(&rule)?;
        if self.routes.contains_key(&rule.route_id) {
            return Err(MidiThruGuardError::DuplicateRouteId {
                route_id: rule.route_id,
            });
        }
        self.routes.insert(rule.route_id, rule);
        self.runtime
            .insert(rule.route_id, RouteRuntimeState::initial());
        Ok(())
    }

    pub fn set_route_enabled(
        &mut self,
        route_id: u32,
        enabled: bool,
    ) -> Result<(), MidiThruGuardError> {
        let Some(rule) = self.routes.get_mut(&route_id) else {
            return Err(MidiThruGuardError::RouteNotFound { route_id });
        };
        rule.enabled = enabled;
        Ok(())
    }

    pub fn remove_route(&mut self, route_id: u32) -> Result<MidiThruRouteRule, MidiThruGuardError> {
        let Some(rule) = self.routes.remove(&route_id) else {
            return Err(MidiThruGuardError::RouteNotFound { route_id });
        };
        self.runtime.remove(&route_id);
        self.echo_seen_us.retain(|key, _| key.route_id != route_id);
        Ok(rule)
    }

    pub fn breaker_state(&self, route_id: u32) -> Result<BreakerState, MidiThruGuardError> {
        let Some(state) = self.runtime.get(&route_id) else {
            return Err(MidiThruGuardError::RouteNotFound { route_id });
        };
        Ok(state.breaker)
    }

    pub fn reset_breaker(&mut self, route_id: u32, now_us: u64) -> Result<(), MidiThruGuardError> {
        let Some(state) = self.runtime.get_mut(&route_id) else {
            return Err(MidiThruGuardError::RouteNotFound { route_id });
        };
        let was_tripped = !matches!(state.breaker, BreakerState::Closed);
        state.breaker = BreakerState::Closed;
        state.window_start_us = now_us;
        state.window_event_count = 0;
        state.consecutive_echo_hits = 0;
        self.echo_seen_us.retain(|key, _| key.route_id != route_id);
        if was_tripped {
            self.stats.breaker_recoveries = self.stats.breaker_recoveries.saturating_add(1);
        }
        Ok(())
    }

    pub fn trigger_manual_panic(&mut self, now_us: u64) -> Vec<PanicAction> {
        let mut actions = BTreeSet::new();
        for (&route_id, rule) in &self.routes {
            if let Some(state) = self.runtime.get_mut(&route_id) {
                if !matches!(state.breaker, BreakerState::Open { .. }) {
                    self.stats.breaker_trips = self.stats.breaker_trips.saturating_add(1);
                }
                state.breaker = BreakerState::Open {
                    tripped_at_us: now_us,
                    reason: TripReason::ManualPanic,
                };
                state.window_event_count = 0;
                state.consecutive_echo_hits = 0;
            }
            if rule.enabled {
                for action in build_channel_reset_actions(rule.target_port, rule.channel_mask) {
                    actions.insert(action);
                }
            }
        }
        self.stats.panic_all_notes_off_count =
            self.stats.panic_all_notes_off_count.saturating_add(1);
        actions.into_iter().collect()
    }

    pub fn drain_recovery_panic_actions(
        &self,
        route_id: u32,
    ) -> Result<Vec<PanicAction>, MidiThruGuardError> {
        let Some(rule) = self.routes.get(&route_id) else {
            return Err(MidiThruGuardError::RouteNotFound { route_id });
        };
        Ok(build_channel_reset_actions(
            rule.target_port,
            rule.channel_mask,
        ))
    }

    pub fn process_message(
        &mut self,
        msg: &MidiThruMessage,
    ) -> Result<Vec<ThruDecision>, MidiThruGuardError> {
        validate_message(msg)?;
        if let Some(previous_us) = self.last_timestamp_us
            && msg.timestamp_us < previous_us
        {
            return Err(MidiThruGuardError::ClockRegression {
                previous_us,
                current_us: msg.timestamp_us,
            });
        }
        self.last_timestamp_us = Some(msg.timestamp_us);
        self.stats.total_received = self.stats.total_received.saturating_add(1);
        self.prune_echo_cache(msg.timestamp_us);

        let matching_ids: Vec<u32> = self
            .routes
            .iter()
            .filter(|(_, rule)| rule.source_port == msg.source_port)
            .map(|(&route_id, _)| route_id)
            .collect();

        if matching_ids.is_empty() {
            self.stats.dropped_filtered = self.stats.dropped_filtered.saturating_add(1);
            return Ok(vec![ThruDecision::DroppedFiltered {
                route_id: 0,
                reason: FilterDropReason::NoMatchingRoute,
            }]);
        }

        let mut decisions = Vec::with_capacity(matching_ids.len());
        for route_id in matching_ids {
            let decision = self.evaluate_route(route_id, msg)?;
            decisions.push(decision);
        }
        Ok(decisions)
    }

    fn evaluate_route(
        &mut self,
        route_id: u32,
        msg: &MidiThruMessage,
    ) -> Result<ThruDecision, MidiThruGuardError> {
        let Some(rule) = self.routes.get(&route_id).copied() else {
            return Err(MidiThruGuardError::RouteNotFound { route_id });
        };

        if !rule.enabled {
            self.stats.dropped_filtered = self.stats.dropped_filtered.saturating_add(1);
            return Ok(ThruDecision::DroppedFiltered {
                route_id,
                reason: FilterDropReason::RouteDisabled,
            });
        }

        let is_channel_voice = msg.kind.is_channel_voice();
        if is_channel_voice && !rule.channel_mask.allows(msg.channel) {
            self.stats.dropped_filtered = self.stats.dropped_filtered.saturating_add(1);
            return Ok(ThruDecision::DroppedFiltered {
                route_id,
                reason: FilterDropReason::ChannelBlocked,
            });
        }

        if !rule.category_filter.allows(msg.kind) {
            self.stats.dropped_filtered = self.stats.dropped_filtered.saturating_add(1);
            return Ok(ThruDecision::DroppedFiltered {
                route_id,
                reason: FilterDropReason::CategoryBlocked,
            });
        }

        let current_breaker = match self.runtime.get(&route_id) {
            Some(state) => state.breaker,
            None => BreakerState::Closed,
        };

        match current_breaker {
            BreakerState::Open {
                tripped_at_us,
                reason,
            } => {
                if reason == TripReason::ManualPanic
                    || msg.timestamp_us.saturating_sub(tripped_at_us) < self.policy.cooldown_us
                {
                    self.stats.dropped_breaker_open =
                        self.stats.dropped_breaker_open.saturating_add(1);
                    return Ok(ThruDecision::DroppedBreakerOpen {
                        route_id,
                        state: current_breaker,
                    });
                }
                if let Some(state) = self.runtime.get_mut(&route_id) {
                    state.breaker = BreakerState::HalfOpen {
                        probe_since_us: msg.timestamp_us,
                        clean_events: 0,
                    };
                    state.window_start_us = msg.timestamp_us;
                    state.window_event_count = 0;
                    state.consecutive_echo_hits = 0;
                }
            }
            BreakerState::Closed | BreakerState::HalfOpen { .. } => {}
        }

        if rule.block_self_port_loop
            && (rule.source_port == rule.target_port || msg.target_port == msg.source_port)
        {
            self.trip_route(route_id, msg.timestamp_us, TripReason::SelfPortLoop);
            self.stats.dropped_self_loop = self.stats.dropped_self_loop.saturating_add(1);
            return Ok(ThruDecision::DroppedLoopGuard {
                route_id,
                reason: LoopDropReason::SelfPortFeedback,
            });
        }

        if msg.hop_count >= self.policy.max_hops {
            self.trip_route(route_id, msg.timestamp_us, TripReason::HopLimitExceeded);
            self.stats.dropped_hop_limit = self.stats.dropped_hop_limit.saturating_add(1);
            return Ok(ThruDecision::DroppedLoopGuard {
                route_id,
                reason: LoopDropReason::HopCountExceeded,
            });
        }

        let origin_is_looped =
            msg.origin_tag != 0 && self.issued_origin_tags.contains(&msg.origin_tag);
        let echo_key = EchoKey {
            route_id,
            source_port: msg.source_port.0,
            target_port: rule.target_port.0,
            channel: msg.channel,
            kind_code: kind_to_code(msg.kind),
            data1: msg.data1,
            data2: msg.data2,
        };
        let duplicate_echo = self.echo_seen_us.get(&echo_key).is_some_and(|&seen_at| {
            msg.timestamp_us.saturating_sub(seen_at) <= self.policy.echo_window_us
        });

        if origin_is_looped || duplicate_echo {
            self.stats.dropped_echo = self.stats.dropped_echo.saturating_add(1);
            let should_trip = if let Some(state) = self.runtime.get_mut(&route_id) {
                state.consecutive_echo_hits = state.consecutive_echo_hits.saturating_add(1);
                state.consecutive_echo_hits >= self.policy.max_echo_hits_before_trip
                    || matches!(state.breaker, BreakerState::HalfOpen { .. })
            } else {
                false
            };
            if should_trip {
                self.trip_route(route_id, msg.timestamp_us, TripReason::EchoSignatureBurst);
            }
            return Ok(ThruDecision::DroppedLoopGuard {
                route_id,
                reason: LoopDropReason::DuplicateEchoSignature,
            });
        }

        let rate_exceeded = if let Some(state) = self.runtime.get_mut(&route_id) {
            if state.window_start_us == 0
                || msg.timestamp_us.saturating_sub(state.window_start_us)
                    >= self.policy.storm_window_us
            {
                state.window_start_us = msg.timestamp_us;
                state.window_event_count = 1;
                false
            } else {
                state.window_event_count = state.window_event_count.saturating_add(1);
                state.window_event_count > self.policy.max_events_per_window
            }
        } else {
            false
        };

        if rate_exceeded {
            self.trip_route(route_id, msg.timestamp_us, TripReason::RateStormExceeded);
            self.stats.dropped_rate_storm = self.stats.dropped_rate_storm.saturating_add(1);
            return Ok(ThruDecision::DroppedLoopGuard {
                route_id,
                reason: LoopDropReason::RateStormLimit,
            });
        }

        let output_channel = if is_channel_voice {
            rule.remap_mode.apply(msg.channel)?
        } else {
            0
        };

        self.record_echo_key(echo_key, msg.timestamp_us);
        let assigned_origin_tag = self.issue_origin_tag(route_id, msg.timestamp_us, rule);

        if let Some(state) = self.runtime.get_mut(&route_id) {
            state.consecutive_echo_hits = 0;
            if let BreakerState::HalfOpen {
                probe_since_us,
                clean_events,
            } = state.breaker
            {
                let next_clean = clean_events.saturating_add(1);
                if next_clean >= self.policy.half_open_probe_limit {
                    state.breaker = BreakerState::Closed;
                    self.stats.breaker_recoveries = self.stats.breaker_recoveries.saturating_add(1);
                } else {
                    state.breaker = BreakerState::HalfOpen {
                        probe_since_us,
                        clean_events: next_clean,
                    };
                }
            }
        }

        self.stats.total_forwarded = self.stats.total_forwarded.saturating_add(1);
        Ok(ThruDecision::Forward {
            route_id,
            target_port: rule.target_port,
            output_channel,
            next_hop_count: msg.hop_count.saturating_add(1),
            assigned_origin_tag,
        })
    }

    fn trip_route(&mut self, route_id: u32, now_us: u64, reason: TripReason) {
        if let Some(state) = self.runtime.get_mut(&route_id) {
            if !matches!(state.breaker, BreakerState::Open { .. }) {
                self.stats.breaker_trips = self.stats.breaker_trips.saturating_add(1);
            }
            state.breaker = BreakerState::Open {
                tripped_at_us: now_us,
                reason,
            };
            state.window_event_count = 0;
            state.consecutive_echo_hits = 0;
        }
    }

    fn prune_echo_cache(&mut self, now_us: u64) {
        let echo_window = self.policy.echo_window_us;
        self.echo_seen_us
            .retain(|_, seen_at| now_us.saturating_sub(*seen_at) <= echo_window);
    }

    fn record_echo_key(&mut self, key: EchoKey, timestamp_us: u64) {
        if self.echo_seen_us.len() >= MAX_TRACKED_ECHO_KEYS
            && let Some(oldest_key) = self.echo_seen_us.keys().next().copied()
        {
            self.echo_seen_us.remove(&oldest_key);
        }
        self.echo_seen_us.insert(key, timestamp_us);
    }

    fn issue_origin_tag(
        &mut self,
        route_id: u32,
        timestamp_us: u64,
        rule: MidiThruRouteRule,
    ) -> u64 {
        self.seq = self.seq.saturating_add(1);
        let seed = (u64::from(route_id) << 32)
            ^ u64::from(rule.source_port.0)
            ^ (u64::from(rule.target_port.0) << 16)
            ^ timestamp_us
            ^ self.seq;
        let tag = splitmix64(seed) | 1;
        if self.issued_origin_tags.len() >= MAX_TRACKED_ECHO_KEYS
            && let Some(&oldest_tag) = self.issued_origin_tags.iter().next()
        {
            self.issued_origin_tags.remove(&oldest_tag);
        }
        self.issued_origin_tags.insert(tag);
        tag
    }
}

#[cfg(test)]
mod tests;
